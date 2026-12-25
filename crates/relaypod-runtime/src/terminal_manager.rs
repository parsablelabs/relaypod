use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use relaypod_core::{EffortLevel, TerminalSessionSummary, WsClientMessage};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
use tokio::sync::mpsc;
use tracing::{info, warn};

use crate::supervisor::resolved_subprocess_path;
use crate::terminal_fork::build_terminal_fork_command;

const MAX_BUFFER_BYTES: usize = 128 * 1024;

#[derive(Debug, Clone)]
pub struct RuntimeTerminalMeta {
    pub summary: TerminalSessionSummary,
    pub cwd: String,
    pub model: Option<String>,
    pub source_session_id: Option<String>,
    pub terminal_session_id: Option<String>,
}

struct RunningTerminal {
    meta: RuntimeTerminalMeta,
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    buffer: Arc<Mutex<Vec<u8>>>,
    spawned_at: SystemTime,
}

/// Manages live PTY terminal sessions hosted by `relaypod-runtime` and streamed
/// over the agent's WebSocket connection to `relaypod-server`.
#[derive(Default)]
pub struct TerminalManager {
    sessions: Arc<Mutex<BTreeMap<String, RunningTerminal>>>,
}

impl TerminalManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn has_session(&self, terminal_id: &str) -> bool {
        self.sessions
            .lock()
            .expect("terminal manager lock poisoned")
            .contains_key(terminal_id)
    }

    pub fn list_summaries(&self) -> Vec<TerminalSessionSummary> {
        self.sessions
            .lock()
            .expect("terminal manager lock poisoned")
            .values()
            .map(|t| t.meta.summary.clone())
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn open_or_attach(
        &self,
        terminal_id: String,
        identity_id: String,
        handle: String,
        channel_id: String,
        thread_id: String,
        harness: String,
        cwd: String,
        model: Option<String>,
        effort: Option<EffortLevel>,
        extra_args: Option<String>,
        source_session_id: Option<String>,
        cols: u16,
        rows: u16,
        ws_out_tx: mpsc::UnboundedSender<WsClientMessage>,
    ) -> Result<(TerminalSessionSummary, Option<String>), String> {
        // If a live terminal already exists for this terminal_id, return it + current buffer.
        // If an exited terminal exists for this terminal_id, carry forward its latest session ID
        // so the respawned PTY resumes where the previous terminal left off.
        let prior_session_id = {
            let guard = self.sessions.lock().expect("terminal manager lock poisoned");
            if let Some(existing) = guard.get(&terminal_id) {
                if existing.meta.summary.alive {
                    let buf = existing
                        .buffer
                        .lock()
                        .expect("terminal buffer lock poisoned");
                    let b64 = if buf.is_empty() {
                        None
                    } else {
                        Some(BASE64.encode(&*buf))
                    };
                    return Ok((existing.meta.summary.clone(), b64));
                }
                existing
                    .meta
                    .terminal_session_id
                    .clone()
                    .or_else(|| {
                        if existing.meta.summary.harness.eq_ignore_ascii_case("codex") {
                            crate::terminal_fork::discover_newest_codex_session_id(
                                existing.spawned_at,
                                existing.meta.source_session_id.as_deref(),
                            )
                        } else {
                            None
                        }
                    })
                    .or_else(|| existing.meta.source_session_id.clone())
            } else {
                None
            }
        };
        let effective_source_session_id = prior_session_id.or(source_session_id);

        let spec = build_terminal_fork_command(
            &harness,
            effective_source_session_id.as_deref(),
            &cwd,
            model.as_deref(),
            effort,
            extra_args.as_deref(),
        )
        .map_err(|e| e.to_string())?;

        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: rows.max(10),
                cols: cols.max(40),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("failed to open PTY: {e}"))?;

        let mut cmd = CommandBuilder::new(&spec.program);
        cmd.args(&spec.args);
        cmd.cwd(&cwd);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        if let Some(path) = resolved_subprocess_path() {
            cmd.env("PATH", path);
        }

        let spawned_at = SystemTime::now();
        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("failed to spawn `{}` in PTY: {e}", spec.program))?;
        drop(pair.slave);

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| format!("failed to clone PTY reader: {e}"))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|e| format!("failed to take PTY writer: {e}"))?;

        let summary = TerminalSessionSummary {
            terminal_id: terminal_id.clone(),
            identity_id,
            handle: handle.clone(),
            channel_id,
            thread_id,
            harness,
            alive: true,
        };

        let meta = RuntimeTerminalMeta {
            summary: summary.clone(),
            cwd,
            model,
            source_session_id: effective_source_session_id,
            terminal_session_id: spec.terminal_session_id,
        };

        let buffer = Arc::new(Mutex::new(Vec::<u8>::new()));
        let running = RunningTerminal {
            meta,
            master: pair.master,
            writer,
            child,
            buffer: Arc::clone(&buffer),
            spawned_at,
        };

        {
            let mut guard = self.sessions.lock().expect("terminal manager lock poisoned");
            guard.insert(terminal_id.clone(), running);
        }

        info!(
            terminal_id = %terminal_id,
            handle = %handle,
            program = %spec.program,
            "Spawned interactive PTY session in relaypod-runtime"
        );

        let sessions_ref = Arc::clone(&self.sessions);
        let tid_for_thread = terminal_id.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            loop {
                match reader.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => {
                        let bytes = &chunk[..n];
                        {
                            let mut buf = buffer.lock().expect("terminal buffer lock poisoned");
                            buf.extend_from_slice(bytes);
                            if buf.len() > MAX_BUFFER_BYTES {
                                let overflow = buf.len() - MAX_BUFFER_BYTES;
                                buf.drain(..overflow);
                            }
                        }
                        let _ = ws_out_tx.send(WsClientMessage::TerminalOutput {
                            terminal_id: tid_for_thread.clone(),
                            data_base64: BASE64.encode(bytes),
                        });
                    }
                    Err(err) => {
                        warn!(
                            terminal_id = %tid_for_thread,
                            error = %err,
                            "PTY reader exited with error"
                        );
                        break;
                    }
                }
            }

            let updated_summary = {
                let mut guard = sessions_ref.lock().expect("terminal manager lock poisoned");
                if let Some(term) = guard.get_mut(&tid_for_thread) {
                    term.meta.summary.alive = false;
                    Some(term.meta.summary.clone())
                } else {
                    None
                }
            };
            if let Some(session) = updated_summary {
                let _ = ws_out_tx.send(WsClientMessage::TerminalState {
                    session,
                    active: true,
                });
            }
        });

        Ok((summary, None))
    }

    pub fn read_buffer_base64(&self, terminal_id: &str) -> Result<String, String> {
        let buffer = {
            let guard = self.sessions.lock().expect("terminal manager lock poisoned");
            let term = guard
                .get(terminal_id)
                .ok_or_else(|| format!("terminal session '{terminal_id}' not found"))?;
            Arc::clone(&term.buffer)
        };
        let bytes = buffer.lock().expect("terminal buffer lock poisoned");
        Ok(BASE64.encode(&*bytes))
    }

    pub fn write_input_base64(&self, terminal_id: &str, data_base64: &str) -> Result<(), String> {
        let bytes = BASE64
            .decode(data_base64.as_bytes())
            .map_err(|e| format!("invalid base64 terminal input: {e}"))?;
        let mut guard = self.sessions.lock().expect("terminal manager lock poisoned");
        let term = guard
            .get_mut(terminal_id)
            .ok_or_else(|| format!("terminal session '{terminal_id}' not found"))?;
        term.writer
            .write_all(&bytes)
            .and_then(|_| term.writer.flush())
            .map_err(|e| format!("failed to write to PTY: {e}"))
    }

    pub fn resize(&self, terminal_id: &str, cols: u16, rows: u16) -> Result<(), String> {
        let guard = self.sessions.lock().expect("terminal manager lock poisoned");
        let term = guard
            .get(terminal_id)
            .ok_or_else(|| format!("terminal session '{terminal_id}' not found"))?;
        term.master
            .resize(PtySize {
                rows: rows.max(4),
                cols: cols.max(20),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("failed to resize PTY: {e}"))
    }

    pub fn take_for_switch_to_chat(
        &self,
        terminal_id: &str,
    ) -> Result<(RuntimeTerminalMeta, SystemTime), String> {
        let mut removed = {
            let mut guard = self.sessions.lock().expect("terminal manager lock poisoned");
            guard
                .remove(terminal_id)
                .ok_or_else(|| format!("terminal session '{terminal_id}' not found"))?
        };
        let _ = removed.child.kill();
        Ok((removed.meta, removed.spawned_at))
    }

    pub fn kill_all(&self) {
        let all: Vec<RunningTerminal> = {
            let mut guard = self.sessions.lock().expect("terminal manager lock poisoned");
            std::mem::take(&mut *guard).into_values().collect()
        };
        for mut term in all {
            let _ = term.child.kill();
        }
    }
}
