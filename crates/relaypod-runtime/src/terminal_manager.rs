use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use relaypod_core::{EffortLevel, TerminalSessionSummary, WsClientMessage};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
use tokio::sync::mpsc;
use tracing::{info, warn};

use crate::shell_prompt::{
    build_worktree_shell_launch, resolve_default_shell, EnvOp, ShellInitDir, ShellLaunch,
};
use crate::supervisor::resolved_subprocess_path;
use crate::terminal_fork::build_terminal_fork_command;

const MAX_BUFFER_BYTES: usize = 128 * 1024;

struct PtyCommandSpec {
    program: String,
    args: Vec<String>,
    env_ops: Vec<EnvOp>,
    terminal_session_id: Option<String>,
    init_dir: Option<ShellInitDir>,
}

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
    output: mpsc::UnboundedSender<WsClientMessage>,
    init_dir: Option<ShellInitDir>,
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
        self.open(
            terminal_id,
            identity_id,
            handle,
            channel_id,
            thread_id,
            harness.clone(),
            cwd,
            model.clone(),
            source_session_id,
            cols,
            rows,
            ws_out_tx,
            |source_session_id, cwd| {
                let spec = build_terminal_fork_command(
                    &harness,
                    source_session_id,
                    cwd,
                    model.as_deref(),
                    effort,
                    extra_args.as_deref(),
                )
                .map_err(|err| err.to_string())?;
                Ok(PtyCommandSpec {
                    program: spec.program,
                    args: spec.args,
                    env_ops: Vec::new(),
                    terminal_session_id: spec.terminal_session_id,
                    init_dir: None,
                })
            },
        )
    }

    pub fn open_shell(
        &self,
        terminal_id: String,
        channel_id: String,
        thread_id: String,
        cwd: String,
        output: mpsc::UnboundedSender<WsClientMessage>,
    ) -> Result<TerminalSessionSummary, String> {
        let program = resolve_default_shell();
        let orig_zdotdir = std::env::var("ZDOTDIR").ok();
        self.open_shell_with_launch(terminal_id, channel_id, thread_id, cwd, output, move || {
            build_worktree_shell_launch(program, orig_zdotdir.as_deref())
        })
    }

    fn open_shell_with_launch(
        &self,
        terminal_id: String,
        channel_id: String,
        thread_id: String,
        cwd: String,
        output: mpsc::UnboundedSender<WsClientMessage>,
        build_launch: impl FnOnce() -> Result<ShellLaunch, String>,
    ) -> Result<TerminalSessionSummary, String> {
        let (session, _) = self.open(
            terminal_id,
            String::new(),
            "Worktree".into(),
            channel_id,
            thread_id,
            "shell".into(),
            cwd,
            None,
            None,
            100,
            28,
            output,
            |_, _| {
                let launch = build_launch()?;
                Ok(PtyCommandSpec {
                    program: launch.program,
                    args: launch.args,
                    env_ops: launch.env_ops,
                    terminal_session_id: None,
                    init_dir: launch.init_dir,
                })
            },
        )?;
        Ok(session)
    }

    pub fn is_alive(&self, terminal_id: &str) -> bool {
        self.sessions
            .lock()
            .expect("terminal manager lock poisoned")
            .get(terminal_id)
            .is_some_and(|session| session.meta.summary.alive)
    }

    #[allow(clippy::too_many_arguments)]
    fn open(
        &self,
        terminal_id: String,
        identity_id: String,
        handle: String,
        channel_id: String,
        thread_id: String,
        harness: String,
        cwd: String,
        model: Option<String>,
        source_session_id: Option<String>,
        cols: u16,
        rows: u16,
        ws_out_tx: mpsc::UnboundedSender<WsClientMessage>,
        build_command: impl FnOnce(Option<&str>, &str) -> Result<PtyCommandSpec, String>,
    ) -> Result<(TerminalSessionSummary, Option<String>), String> {
        // If a live terminal already exists for this terminal_id, return it + current buffer.
        // If an exited terminal exists for this terminal_id, carry forward its latest session ID
        // so the respawned PTY resumes where the previous terminal left off.
        let prior_session_id = {
            let guard = self
                .sessions
                .lock()
                .expect("terminal manager lock poisoned");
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

        let spec = build_command(effective_source_session_id.as_deref(), &cwd)?;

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
        for op in &spec.env_ops {
            match op {
                EnvOp::Set { key, value } => cmd.env(key, value),
                EnvOp::Remove { key } => cmd.env_remove(key),
            }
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
            output: ws_out_tx.clone(),
            init_dir: spec.init_dir,
        };

        {
            let mut guard = self
                .sessions
                .lock()
                .expect("terminal manager lock poisoned");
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
                            let _ = ws_out_tx.send(WsClientMessage::TerminalOutput {
                                terminal_id: tid_for_thread.clone(),
                                data_base64: BASE64.encode(bytes),
                            });
                        }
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
                if let Some(term) = guard
                    .get_mut(&tid_for_thread)
                    .filter(|term| Arc::ptr_eq(&term.buffer, &buffer))
                {
                    let _ = term.child.try_wait();
                    term.meta.summary.alive = false;
                    term.init_dir = None;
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

    /// Queues the snapshot in order with the live output for the local terminal panel.
    pub fn queue_buffer_snapshot(&self, terminal_id: &str) -> Result<(), String> {
        let guard = self
            .sessions
            .lock()
            .expect("terminal manager lock poisoned");
        let term = guard
            .get(terminal_id)
            .ok_or_else(|| format!("terminal session '{terminal_id}' not found"))?;
        let buffer = term.buffer.lock().expect("terminal buffer lock poisoned");
        term.output
            .send(WsClientMessage::TerminalBufferSnapshot {
                terminal_id: terminal_id.to_string(),
                subscriber_id: String::new(),
                data_base64: BASE64.encode(&*buffer),
            })
            .map_err(|e| e.to_string())
    }

    pub fn read_buffer_base64(&self, terminal_id: &str) -> Result<String, String> {
        let buffer = {
            let guard = self
                .sessions
                .lock()
                .expect("terminal manager lock poisoned");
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
        let mut guard = self
            .sessions
            .lock()
            .expect("terminal manager lock poisoned");
        let term = guard
            .get_mut(terminal_id)
            .ok_or_else(|| format!("terminal session '{terminal_id}' not found"))?;
        term.writer
            .write_all(&bytes)
            .and_then(|_| term.writer.flush())
            .map_err(|e| format!("failed to write to PTY: {e}"))
    }

    pub fn resize(&self, terminal_id: &str, cols: u16, rows: u16) -> Result<(), String> {
        let guard = self
            .sessions
            .lock()
            .expect("terminal manager lock poisoned");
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
            let mut guard = self
                .sessions
                .lock()
                .expect("terminal manager lock poisoned");
            guard
                .remove(terminal_id)
                .ok_or_else(|| format!("terminal session '{terminal_id}' not found"))?
        };
        terminate(&mut *removed.child);
        Ok((removed.meta, removed.spawned_at))
    }

    pub fn kill_all(&self) {
        let all: Vec<RunningTerminal> = {
            let mut guard = self
                .sessions
                .lock()
                .expect("terminal manager lock poisoned");
            std::mem::take(&mut *guard).into_values().collect()
        };
        for mut term in all {
            terminate(&mut *term.child);
        }
    }
}

fn terminate(child: &mut dyn portable_pty::Child) {
    match child.kill() {
        Ok(()) => {
            let _ = child.wait();
        }
        Err(_) => {
            // A child that already exited may no longer accept signals.
            let _ = child.try_wait();
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::Duration;

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(prefix: &str) -> Self {
            let path = std::env::temp_dir().join(format!("{prefix}-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn init_git_branch(dir: &Path, branch: &str) {
        let status = Command::new("git")
            .args(["init", "-q"])
            .current_dir(dir)
            .status()
            .expect("git init should run");
        assert!(status.success(), "git init failed");
        let status = Command::new("git")
            .args(["symbolic-ref", "HEAD", &format!("refs/heads/{branch}")])
            .current_dir(dir)
            .status()
            .expect("git symbolic-ref should run");
        assert!(status.success(), "git symbolic-ref failed");
    }

    async fn wait_for_shell_output(
        manager: &TerminalManager,
        terminal_id: &str,
        rx: &mut mpsc::UnboundedReceiver<WsClientMessage>,
    ) -> String {
        let output = tokio::time::timeout(Duration::from_secs(5), async {
            while let Some(event) = rx.recv().await {
                if matches!(event, WsClientMessage::TerminalState { .. }) {
                    return manager.read_buffer_base64(terminal_id).unwrap();
                }
            }
            panic!("shell disconnected without an exit event");
        })
        .await;
        let decoded = BASE64.decode(output.expect("shell did not exit")).unwrap();
        String::from_utf8_lossy(&decoded).into_owned()
    }

    #[tokio::test]
    async fn worktree_shell_starts_in_requested_directory_and_replays_output() {
        let cwd = std::fs::canonicalize(std::env::temp_dir()).unwrap();
        let manager = TerminalManager::new();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let session = manager
            .open_shell(
                "worktree:test".into(),
                "channel".into(),
                "thread".into(),
                cwd.to_string_lossy().into_owned(),
                tx,
            )
            .unwrap();
        manager
            .write_input_base64(&session.terminal_id, &BASE64.encode(b"pwd; exit\n"))
            .unwrap();

        let output = wait_for_shell_output(&manager, &session.terminal_id, &mut rx).await;
        manager.kill_all();
        assert!(output.contains(cwd.to_str().unwrap()));
    }

    #[tokio::test]
    async fn zsh_worktree_shell_omits_path_keeps_branch_and_loads_user_rc() {
        if !Path::new("/bin/zsh").is_file() {
            return;
        }
        let root = TestDir::new("rp-zsh-prompt");
        let home = root.path().join("home");
        let worktree = root
            .path()
            .join("worktrees")
            .join("relaypod")
            .join("01maqjma-very-long-worktree-slug");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&worktree).unwrap();
        init_git_branch(&worktree, "rp/01maqjma/short-prompt-test");

        std::fs::write(
            home.join(".zshrc"),
            "\
export RP_USER_RC_LOADED=yes
__user_precmd() { PROMPT='%n@%m %~ %# '; RPROMPT='%~'; }
autoload -Uz add-zsh-hook
add-zsh-hook precmd __user_precmd
PROMPT='%n@%m %~ %# '
",
        )
        .unwrap();

        let manager = TerminalManager::new();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut init_dir_path = None;
        let session = manager
            .open_shell_with_launch(
                "worktree:zsh-test".into(),
                "channel".into(),
                "thread".into(),
                worktree.to_string_lossy().into_owned(),
                tx,
                || {
                    let mut launch = build_worktree_shell_launch("/bin/zsh".into(), None)?;
                    init_dir_path = launch.init_dir.as_ref().map(|d| d.path().to_path_buf());
                    launch.env_ops.push(EnvOp::Set {
                        key: "HOME".into(),
                        value: home.to_string_lossy().into_owned(),
                    });
                    Ok(launch)
                },
            )
            .unwrap();

        let init_dir_path = init_dir_path.expect("zsh should create an init dir");
        let expected_histfile = home.join(".zsh_history");
        manager
            .write_input_base64(
                &session.terminal_id,
                &BASE64.encode(
                    b"false\nprintf 'STATUS=%d RC=%s ZDOT=%s\\nHIST=%s\\n' \"$?\" \"$RP_USER_RC_LOADED\" \"${ZDOTDIR:-unset}\" \"${HISTFILE:-unset}\"; exit\n",
                ),
            )
            .unwrap();

        let output = wait_for_shell_output(&manager, &session.terminal_id, &mut rx).await;
        assert!(
            output.contains("(rp/01maqjma/short-prompt-test)"),
            "expected branch in zsh prompt, got:\n{output}"
        );
        assert!(
            !output.contains("01maqjma-very-long-worktree-slug"),
            "zsh prompt must omit the worktree path, got:\n{output}"
        );
        assert!(
            output.contains("STATUS=1 RC=yes ZDOT=unset"),
            "expected exit status preservation, user .zshrc load, and restored ZDOTDIR, got:\n{output}"
        );
        assert!(
            !output.contains(&format!("HIST={}", init_dir_path.display())),
            "HISTFILE must not point into the temporary wrapper dir, got:\n{output}"
        );
        #[cfg(target_os = "macos")]
        {
            assert!(
                output.contains(&format!("HIST={}", expected_histfile.display())),
                "expected macOS default HISTFILE to point to user home, got:\n{output}"
            );
            assert!(
                expected_histfile.is_file(),
                "expected zsh to persist history to {} after wrapper cleanup",
                expected_histfile.display()
            );
        }
        #[cfg(not(target_os = "macos"))]
        let _ = expected_histfile;
        assert!(
            !init_dir_path.exists(),
            "zsh init dir should be cleaned up once the shell exits"
        );
        manager.kill_all();
    }

    #[tokio::test]
    async fn bash_worktree_shell_omits_path_keeps_branch_and_loads_user_rc() {
        if !Path::new("/bin/bash").is_file() {
            return;
        }
        let root = TestDir::new("rp-bash-prompt");
        let home = root.path().join("home");
        let worktree = root
            .path()
            .join("worktrees")
            .join("relaypod")
            .join("01maqjma-very-long-bash-slug");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&worktree).unwrap();
        init_git_branch(&worktree, "rp/01maqjma/bash-prompt-test");

        std::fs::write(
            home.join(".bashrc"),
            "export RP_BASH_RC_LOADED=yes\nPROMPT_COMMAND='true;'\nPS1='\\u@\\h \\w \\$ '\n",
        )
        .unwrap();

        let manager = TerminalManager::new();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut init_dir_path = None;
        let session = manager
            .open_shell_with_launch(
                "worktree:bash-test".into(),
                "channel".into(),
                "thread".into(),
                worktree.to_string_lossy().into_owned(),
                tx,
                || {
                    let mut launch = build_worktree_shell_launch("/bin/bash".into(), None)?;
                    init_dir_path = launch.init_dir.as_ref().map(|d| d.path().to_path_buf());
                    launch.env_ops.push(EnvOp::Set {
                        key: "HOME".into(),
                        value: home.to_string_lossy().into_owned(),
                    });
                    Ok(launch)
                },
            )
            .unwrap();

        let init_dir_path = init_dir_path.expect("bash should create an init dir");
        manager
            .write_input_base64(
                &session.terminal_id,
                &BASE64.encode(
                    b"false\nprintf 'STATUS=%d RC=%s\\n' \"$?\" \"$RP_BASH_RC_LOADED\"; exit\n",
                ),
            )
            .unwrap();

        let output = wait_for_shell_output(&manager, &session.terminal_id, &mut rx).await;
        assert!(
            output.contains("(rp/01maqjma/bash-prompt-test)"),
            "expected branch in bash prompt, got:\n{output}"
        );
        assert!(
            !output.contains("01maqjma-very-long-bash-slug"),
            "bash prompt must omit the worktree path, got:\n{output}"
        );
        assert!(
            output.contains("STATUS=1 RC=yes"),
            "expected exit status preservation and user .bashrc load, got:\n{output}"
        );
        assert!(
            !init_dir_path.exists(),
            "bash init dir should be cleaned up once the shell exits"
        );
        manager.kill_all();
    }
}
