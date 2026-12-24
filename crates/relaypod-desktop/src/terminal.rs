use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use relaypod_core::EffortLevel;
use relaypod_runtime::build_terminal_fork_command;
use relaypod_runtime::supervisor::resolved_subprocess_path;
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
use tauri::Emitter;
use tracing::{info, warn};

const MAX_BUFFER_BYTES: usize = 128 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct TerminalSessionInfo {
    pub terminal_id: String,
    pub workspace_id: String,
    pub channel_id: String,
    pub thread_id: String,
    pub identity_id: String,
    pub handle: String,
    pub harness: String,
    pub cwd: String,
    pub model: Option<String>,
    pub source_session_id: Option<String>,
    pub terminal_session_id: Option<String>,
    pub alive: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TerminalOutputEvent {
    terminal_id: String,
    data_base64: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TerminalExitEvent {
    terminal_id: String,
}

struct RunningTerminal {
    info: TerminalSessionInfo,
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    buffer: Arc<Mutex<Vec<u8>>>,
    spawned_at: SystemTime,
}

pub struct TerminalManager {
    sessions: Arc<Mutex<BTreeMap<String, RunningTerminal>>>,
}

impl Default for TerminalManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TerminalManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }

    pub fn make_terminal_id(workspace_id: &str, identity_id: &str, thread_id: &str) -> String {
        format!("{workspace_id}:{identity_id}:{thread_id}")
    }

    pub fn list(&self, workspace_id: &str) -> Vec<TerminalSessionInfo> {
        let guard = self.sessions.lock().expect("terminal manager lock poisoned");
        guard
            .values()
            .filter(|t| t.info.workspace_id == workspace_id)
            .map(|t| t.info.clone())
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn fork_from_chat(
        &self,
        app: tauri::AppHandle,
        workspace_id: String,
        channel_id: String,
        thread_id: String,
        identity_id: String,
        handle: String,
        harness: String,
        cwd: String,
        model: Option<String>,
        effort: Option<EffortLevel>,
        extra_args: Option<String>,
        source_session_id: Option<String>,
        cols: u16,
        rows: u16,
    ) -> Result<TerminalSessionInfo, String> {
        let terminal_id = Self::make_terminal_id(&workspace_id, &identity_id, &thread_id);

        // If a live terminal already exists for this (workspace, agent, thread), return it.
        {
            let guard = self.sessions.lock().expect("terminal manager lock poisoned");
            if let Some(existing) = guard.get(&terminal_id) {
                if existing.info.alive {
                    return Ok(existing.info.clone());
                }
            }
        }

        let spec = build_terminal_fork_command(
            &harness,
            source_session_id.as_deref(),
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

        let info = TerminalSessionInfo {
            terminal_id: terminal_id.clone(),
            workspace_id,
            channel_id,
            thread_id,
            identity_id,
            handle: handle.clone(),
            harness,
            cwd,
            model,
            source_session_id,
            terminal_session_id: spec.terminal_session_id,
            alive: true,
        };

        let buffer = Arc::new(Mutex::new(Vec::<u8>::new()));
        let running = RunningTerminal {
            info: info.clone(),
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
            "Spawned interactive terminal session forked from chat"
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
                        let _ = app.emit(
                            "terminal-output",
                            TerminalOutputEvent {
                                terminal_id: tid_for_thread.clone(),
                                data_base64: BASE64.encode(bytes),
                            },
                        );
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

            {
                let mut guard = sessions_ref.lock().expect("terminal manager lock poisoned");
                if let Some(term) = guard.get_mut(&tid_for_thread) {
                    term.info.alive = false;
                }
            }
            let _ = app.emit(
                "terminal-exit",
                TerminalExitEvent {
                    terminal_id: tid_for_thread,
                },
            );
        });

        Ok(info)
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

    pub fn write_input(&self, terminal_id: &str, data: &[u8]) -> Result<(), String> {
        let mut guard = self.sessions.lock().expect("terminal manager lock poisoned");
        let term = guard
            .get_mut(terminal_id)
            .ok_or_else(|| format!("terminal session '{terminal_id}' not found"))?;
        term.writer
            .write_all(data)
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

    /// Removes and terminates a terminal session, returning its metadata and spawn timestamp
    /// so the caller can fork it back into chat mode.
    pub fn take_for_switch_to_chat(
        &self,
        terminal_id: &str,
    ) -> Result<(TerminalSessionInfo, SystemTime), String> {
        let mut removed = {
            let mut guard = self.sessions.lock().expect("terminal manager lock poisoned");
            guard
                .remove(terminal_id)
                .ok_or_else(|| format!("terminal session '{terminal_id}' not found"))?
        };
        let _ = removed.child.kill();
        Ok((removed.info, removed.spawned_at))
    }
}
