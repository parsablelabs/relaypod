use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::sync::watch as tokio_watch;
use tokio::task::JoinHandle;
use tracing::{error, info, warn};

use super::{
    default_config_candidates, resolve_config_path, resolve_runtime_plans, watch_single_target,
    RuntimeOptions, SessionStore,
};

const MAX_RECENT_LOGS: usize = 80;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TargetPhase {
    Connecting,
    Connected,
    Working { channel: String },
    Blocked { channel: String },
    Reconnecting,
    Stopped,
    Error { message: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RuntimeTargetState {
    pub token_name: String,
    pub identity_id: Option<String>,
    pub handle: Option<String>,
    pub runner: Option<String>,
    pub harness: Option<String>,
    pub phase: TargetPhase,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct RuntimeSnapshot {
    pub workspace_id: Option<String>,
    pub running: bool,
    pub config_path: Option<PathBuf>,
    pub targets: Vec<RuntimeTargetState>,
    pub last_error: Option<String>,
    pub recent_logs: Vec<String>,
}

impl RuntimeSnapshot {
    pub fn connected_count(&self) -> usize {
        self.targets
            .iter()
            .filter(|t| {
                matches!(
                    t.phase,
                    TargetPhase::Connected
                        | TargetPhase::Working { .. }
                        | TargetPhase::Blocked { .. }
                )
            })
            .count()
    }

    pub fn working_count(&self) -> usize {
        self.targets
            .iter()
            .filter(|t| matches!(t.phase, TargetPhase::Working { .. }))
            .count()
    }

    pub fn blocked_count(&self) -> usize {
        self.targets
            .iter()
            .filter(|t| matches!(t.phase, TargetPhase::Blocked { .. }))
            .count()
    }

    pub fn error_count(&self) -> usize {
        self.targets
            .iter()
            .filter(|t| matches!(t.phase, TargetPhase::Error { .. }))
            .count()
    }

    pub fn token_name_for_identity(&self, identity_id: &str) -> Option<&str> {
        self.targets
            .iter()
            .find(|t| t.identity_id.as_deref() == Some(identity_id))
            .map(|t| t.token_name.as_str())
    }
}

struct SharedState {
    snapshot: RuntimeSnapshot,
    logs: VecDeque<String>,
}

type SnapshotCallback = Arc<dyn Fn(RuntimeSnapshot) + Send + Sync>;

#[derive(Clone)]
pub(crate) struct WatcherReporter {
    state: Arc<Mutex<SharedState>>,
    on_update: SnapshotCallback,
}

impl WatcherReporter {
    fn new(
        workspace_id: Option<String>,
        config_path: Option<PathBuf>,
        token_names: Vec<String>,
        on_update: SnapshotCallback,
    ) -> Self {
        let targets = token_names
            .into_iter()
            .map(|token_name| RuntimeTargetState {
                token_name,
                identity_id: None,
                handle: None,
                runner: None,
                harness: None,
                phase: TargetPhase::Connecting,
            })
            .collect();
        let snapshot = RuntimeSnapshot {
            workspace_id,
            running: true,
            config_path,
            targets,
            last_error: None,
            recent_logs: Vec::new(),
        };
        Self {
            state: Arc::new(Mutex::new(SharedState {
                snapshot,
                logs: VecDeque::with_capacity(MAX_RECENT_LOGS),
            })),
            on_update,
        }
    }

    fn emit(&self) {
        let snap = {
            let mut guard = self.state.lock().expect("watcher state lock poisoned");
            guard.snapshot.recent_logs = guard.logs.iter().cloned().collect();
            guard.snapshot.clone()
        };
        (self.on_update)(snap);
    }

    pub(crate) fn push_log(&self, line: String) {
        {
            let mut guard = self.state.lock().expect("watcher state lock poisoned");
            if guard.logs.len() >= MAX_RECENT_LOGS {
                guard.logs.pop_front();
            }
            guard.logs.push_back(line);
        }
        self.emit();
    }

    pub(crate) fn update_target_meta(
        &self,
        token_name: &str,
        identity_id: Option<String>,
        handle: Option<String>,
        runner: Option<String>,
        harness: Option<String>,
    ) {
        {
            let mut guard = self.state.lock().expect("watcher state lock poisoned");
            if let Some(t) = guard
                .snapshot
                .targets
                .iter_mut()
                .find(|t| t.token_name == token_name)
            {
                if identity_id.is_some() {
                    t.identity_id = identity_id;
                }
                if handle.is_some() {
                    t.handle = handle;
                }
                t.runner = runner;
                t.harness = harness;
            }
        }
        self.emit();
    }

    pub(crate) fn set_target_phase(&self, token_name: &str, phase: TargetPhase) {
        {
            let mut guard = self.state.lock().expect("watcher state lock poisoned");
            if let Some(t) = guard
                .snapshot
                .targets
                .iter_mut()
                .find(|t| t.token_name == token_name)
            {
                t.phase = phase;
            }
        }
        self.emit();
    }

    pub(crate) fn set_target_ws_live(&self, token_name: &str, live: bool) {
        {
            let mut guard = self.state.lock().expect("watcher state lock poisoned");
            if let Some(t) = guard
                .snapshot
                .targets
                .iter_mut()
                .find(|t| t.token_name == token_name)
            {
                if live {
                    if !matches!(
                        t.phase,
                        TargetPhase::Working { .. } | TargetPhase::Blocked { .. }
                    ) {
                        t.phase = TargetPhase::Connected;
                    }
                } else {
                    t.phase = TargetPhase::Reconnecting;
                }
            }
        }
        self.emit();
    }

    pub(crate) fn snapshot(&self) -> RuntimeSnapshot {
        let mut guard = self.state.lock().expect("runtime state lock poisoned");
        guard.snapshot.recent_logs = guard.logs.iter().cloned().collect();
        guard.snapshot.clone()
    }
}

struct RunningTarget {
    shutdown_tx: tokio_watch::Sender<bool>,
    cancel_turn_tx: tokio_watch::Sender<u64>,
    task: JoinHandle<()>,
}

/// Manages the lifecycle of embedded Agent Runtime tasks for a single workspace inside a Tokio runtime.
pub struct RuntimeSupervisor {
    on_update: SnapshotCallback,
    targets: BTreeMap<String, RunningTarget>,
    reporter: Option<WatcherReporter>,
    sessions: Option<SessionStore>,
    last_snapshot: RuntimeSnapshot,
}

impl RuntimeSupervisor {
    pub fn new<F>(on_update: F) -> Self
    where
        F: Fn(RuntimeSnapshot) + Send + Sync + 'static,
    {
        Self {
            on_update: Arc::new(on_update),
            targets: BTreeMap::new(),
            reporter: None,
            sessions: None,
            last_snapshot: RuntimeSnapshot::default(),
        }
    }

    pub fn set_session_store(&mut self, sessions: SessionStore) {
        self.sessions = Some(sessions);
    }

    pub fn snapshot(&self) -> RuntimeSnapshot {
        self.reporter
            .as_ref()
            .map(|r| r.snapshot())
            .unwrap_or_else(|| self.last_snapshot.clone())
    }

    fn abort_all_targets(&mut self) {
        for (_, running) in std::mem::take(&mut self.targets) {
            let _ = running.shutdown_tx.send(true);
            running.task.abort();
        }
    }

    pub fn stop(&mut self) {
        self.abort_all_targets();
        let mut snap = self
            .reporter
            .take()
            .map(|r| r.snapshot())
            .unwrap_or_else(|| self.last_snapshot.clone());
        snap.running = false;
        snap.targets.clear();
        snap.last_error = None;
        if !snap.recent_logs.is_empty() {
            if snap.recent_logs.len() >= MAX_RECENT_LOGS {
                snap.recent_logs.remove(0);
            }
            snap.recent_logs.push("Agent Runtime stopped".to_string());
        }
        self.last_snapshot = snap.clone();
        (self.on_update)(snap);
    }

    /// Cancels the currently active turn for a single agent target by `token_name`
    /// (or matching handle/identity_id) while keeping the agent connected and online
    /// for future mentions.
    pub fn stop_target(&mut self, token_name_or_handle: &str) -> bool {
        let resolved_key = if self.targets.contains_key(token_name_or_handle) {
            Some(token_name_or_handle.to_string())
        } else {
            self.reporter.as_ref().and_then(|r| {
                r.snapshot()
                    .targets
                    .into_iter()
                    .find(|t| {
                        t.token_name == token_name_or_handle
                            || t.handle.as_deref() == Some(token_name_or_handle)
                            || t.identity_id.as_deref() == Some(token_name_or_handle)
                    })
                    .map(|t| t.token_name)
            })
        };

        let Some(key) = resolved_key else {
            return false;
        };
        let Some(running) = self.targets.get(&key) else {
            return false;
        };
        running
            .cancel_turn_tx
            .send_modify(|gen| *gen = gen.wrapping_add(1));

        if let Some(ref reporter) = self.reporter {
            reporter.push_log(format!("[{key}] stop requested by user"));
            self.last_snapshot = reporter.snapshot();
        }
        true
    }

    /// Starts (or cleanly reloads) the Agent Runtime for `workspace_id` configured in `config.yaml`.
    /// Missing config files or empty `runtime.agent_tokens` maps leave the runtime idle without error.
    pub fn start_or_reload(
        &mut self,
        workspace_id: Option<String>,
        url_override: Option<String>,
        config_path: Option<PathBuf>,
    ) {
        self.abort_all_targets();
        let prior_logs = self
            .reporter
            .take()
            .map(|r| r.snapshot().recent_logs)
            .unwrap_or_else(|| self.last_snapshot.recent_logs.clone());

        let resolved_path = match resolve_config_path(config_path.as_deref()) {
            Ok(Some(path)) => Some(path),
            Ok(None) => {
                let default_path = default_config_candidates().into_iter().next();
                let snap = RuntimeSnapshot {
                    workspace_id,
                    running: false,
                    config_path: default_path,
                    targets: Vec::new(),
                    last_error: None,
                    recent_logs: prior_logs,
                };
                self.last_snapshot = snap.clone();
                (self.on_update)(snap);
                return;
            }
            Err(err) => {
                let mut logs = prior_logs;
                error!(target: "relaypod_diagnostics", workspace = ?workspace_id, "Failed to resolve runtime configuration");
                push_capped(&mut logs, format!("Config error: {err}"));
                let snap = RuntimeSnapshot {
                    workspace_id,
                    running: false,
                    config_path,
                    targets: Vec::new(),
                    last_error: Some(err.to_string()),
                    recent_logs: logs,
                };
                self.last_snapshot = snap.clone();
                (self.on_update)(snap);
                return;
            }
        };

        let opts = RuntimeOptions {
            default_url: url_override,
            default_token: None,
            config_path: resolved_path.clone(),
            workspace_id: workspace_id.clone(),
            all_workspaces: false,
            handle_filter: None,
            exec_override: None,
            cwd_override: None,
            auto_ack_override: None,
            no_drain: false,
        };

        let mut plans = match resolve_runtime_plans(&opts) {
            Ok(plans) => plans,
            Err(err) => {
                let mut logs = prior_logs;
                error!(target: "relaypod_diagnostics", workspace = ?workspace_id, "Failed to load runtime configuration");
                push_capped(&mut logs, format!("Failed to load runtime config: {err}"));
                let snap = RuntimeSnapshot {
                    workspace_id,
                    running: false,
                    config_path: resolved_path,
                    targets: Vec::new(),
                    last_error: Some(err.to_string()),
                    recent_logs: logs,
                };
                self.last_snapshot = snap.clone();
                (self.on_update)(snap);
                return;
            }
        };

        let Some(plan) = plans.pop() else {
            let snap = RuntimeSnapshot {
                workspace_id,
                running: false,
                config_path: resolved_path,
                targets: Vec::new(),
                last_error: None,
                recent_logs: prior_logs,
            };
            self.last_snapshot = snap.clone();
            (self.on_update)(snap);
            return;
        };

        if plan.targets.is_empty() {
            let snap = RuntimeSnapshot {
                workspace_id: Some(plan.workspace_id),
                running: false,
                config_path: resolved_path,
                targets: Vec::new(),
                last_error: None,
                recent_logs: prior_logs,
            };
            self.last_snapshot = snap.clone();
            (self.on_update)(snap);
            return;
        }

        let token_names: Vec<String> = plan.targets.iter().map(|t| t.label.clone()).collect();
        let reporter = WatcherReporter::new(
            Some(plan.workspace_id.clone()),
            resolved_path,
            token_names,
            Arc::clone(&self.on_update),
        );
        {
            let mut guard = reporter.state.lock().expect("runtime state lock poisoned");
            for line in prior_logs {
                if guard.logs.len() >= MAX_RECENT_LOGS {
                    guard.logs.pop_front();
                }
                guard.logs.push_back(line);
            }
        }
        reporter.push_log(format!(
            "Starting Agent Runtime for workspace '{}' ({} agent(s))",
            plan.workspace_id,
            plan.targets.len()
        ));

        let sessions = self
            .sessions
            .clone()
            .unwrap_or_else(|| SessionStore::load_in(&plan.data_dir));
        self.sessions = Some(sessions.clone());
        let worktrees = plan.worktrees.clone();
        worktrees.reconcile();
        let channel_projects = plan.channel_projects.clone();

        info!(
            target: "relaypod_diagnostics",
            workspace = %plan.workspace_id,
            targets = plan.targets.len(),
            "Starting embedded RelayPod Agent Runtime"
        );

        let mut running_targets = BTreeMap::new();
        for target in plan.targets {
            let (shutdown_tx, shutdown_rx) = tokio_watch::channel(false);
            let (cancel_turn_tx, cancel_turn_rx) = tokio_watch::channel(0u64);
            let sessions_clone = sessions.clone();
            let worktrees_clone = worktrees.clone();
            let channel_projects_clone = channel_projects.clone();
            let default_workspace = plan.default_workspace.clone();
            let rep_clone = reporter.clone();
            let workspace_id = plan.workspace_id.clone();
            let label = target.label.clone();
            let key = label.clone();
            let task = tokio::spawn(async move {
                if let Err(err) = watch_single_target(
                    target,
                    sessions_clone,
                    worktrees_clone,
                    channel_projects_clone,
                    default_workspace,
                    Some(rep_clone.clone()),
                    shutdown_rx,
                    cancel_turn_rx,
                )
                .await
                {
                    let msg = format!("{err:#}");
                    error!(target: "relaypod_diagnostics", workspace = %workspace_id, agent = %label, "Agent runtime task exited with an error");
                    error!(target = %label, error = %msg, "embedded agent runtime exited with error");
                    rep_clone.set_target_phase(&label, TargetPhase::Error { message: msg.clone() });
                    rep_clone.push_log(format!("[{label}] error: {msg}"));
                }
            });
            running_targets.insert(
                key,
                RunningTarget {
                    shutdown_tx,
                    cancel_turn_tx,
                    task,
                },
            );
        }

        self.targets = running_targets;
        self.last_snapshot = reporter.snapshot();
        self.reporter = Some(reporter);
    }
}

impl Drop for RuntimeSupervisor {
    fn drop(&mut self) {
        self.abort_all_targets();
    }
}

/// Manages concurrent `RuntimeSupervisor` instances keyed by `workspace_id`.
pub struct MultiWorkspaceRuntimeManager {
    on_update: Arc<dyn Fn(String, RuntimeSnapshot) + Send + Sync>,
    supervisors: BTreeMap<String, RuntimeSupervisor>,
    session_stores: BTreeMap<String, SessionStore>,
}

impl MultiWorkspaceRuntimeManager {
    pub fn new<F>(on_update: F) -> Self
    where
        F: Fn(String, RuntimeSnapshot) + Send + Sync + 'static,
    {
        Self {
            on_update: Arc::new(on_update),
            supervisors: BTreeMap::new(),
            session_stores: BTreeMap::new(),
        }
    }

    /// Returns the shared `SessionStore` for a workspace, creating it if needed so
    /// the desktop host and live runtime watchers share the same in-memory state.
    pub fn session_store(&mut self, workspace_id: &str, data_dir: &std::path::Path) -> SessionStore {
        let store = self
            .session_stores
            .entry(workspace_id.to_string())
            .or_insert_with(|| SessionStore::load_in(data_dir))
            .clone();
        if let Some(sup) = self.supervisors.get_mut(workspace_id) {
            sup.set_session_store(store.clone());
        }
        store
    }

    pub fn start_or_reload(
        &mut self,
        workspace_id: &str,
        url_override: Option<String>,
        config_path: Option<PathBuf>,
    ) {
        let on_update = Arc::clone(&self.on_update);
        let ws_key = workspace_id.to_string();
        let existing_store = self.session_stores.get(&ws_key).cloned();
        let sup = self.supervisors.entry(ws_key.clone()).or_insert_with(|| {
            let ws_for_cb = ws_key.clone();
            RuntimeSupervisor::new(move |snap| on_update(ws_for_cb.clone(), snap))
        });
        if let Some(store) = existing_store {
            sup.set_session_store(store);
        }
        sup.start_or_reload(Some(workspace_id.to_string()), url_override, config_path);
        if let Some(store) = sup.sessions.clone() {
            self.session_stores.insert(ws_key, store);
        }
    }

    pub fn stop(&mut self, workspace_id: &str) {
        if let Some(sup) = self.supervisors.get_mut(workspace_id) {
            sup.stop();
        }
    }

    pub fn stop_target(&mut self, workspace_id: &str, token_name_or_handle: &str) -> bool {
        self.supervisors
            .get_mut(workspace_id)
            .is_some_and(|sup| sup.stop_target(token_name_or_handle))
    }

    pub fn stop_all(&mut self) {
        for sup in self.supervisors.values_mut() {
            sup.stop();
        }
    }

    pub fn snapshots(&self) -> BTreeMap<String, RuntimeSnapshot> {
        self.supervisors
            .iter()
            .map(|(k, v)| (k.clone(), v.snapshot()))
            .collect()
    }
}

fn push_capped(logs: &mut Vec<String>, line: String) {
    if logs.len() >= MAX_RECENT_LOGS {
        let excess = logs.len() + 1 - MAX_RECENT_LOGS;
        logs.drain(..excess);
    }
    logs.push(line);
}

/// Returns an enriched `PATH` suitable for spawning CLI tools (`claude`, `codex`, etc.)
/// even when RelayPod is launched as a GUI app bundle (macOS Finder/Spotlight) with a minimal `PATH`.
pub fn resolved_subprocess_path() -> Option<&'static str> {
    static PATH_CACHE: OnceLock<Option<String>> = OnceLock::new();
    PATH_CACHE.get_or_init(compute_subprocess_path).as_deref()
}

/// Resolves a bare executable name (e.g. `"claude"`, `"codex"`) against [`resolved_subprocess_path`]
/// so `Command::new(...)` finds user-installed tools even when the parent process's `PATH` is minimal.
pub(crate) fn resolve_program(program: &str) -> PathBuf {
    let candidate = PathBuf::from(program);
    if candidate.is_absolute() || program.contains(std::path::MAIN_SEPARATOR) {
        return candidate;
    }

    if let Some(search_path) = resolved_subprocess_path() {
        for dir in std::env::split_paths(search_path) {
            let full = dir.join(program);
            if is_executable_file(&full) {
                return full;
            }
        }
    }

    candidate
}

#[cfg(unix)]
fn is_executable_file(path: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable_file(path: &std::path::Path) -> bool {
    path.is_file()
}

fn compute_subprocess_path() -> Option<String> {
    let current = std::env::var("PATH").unwrap_or_default();
    let mut dirs: Vec<PathBuf> = std::env::split_paths(&current)
        .filter(|p| !p.as_os_str().is_empty())
        .collect();

    // When launched outside a terminal (e.g. macOS `.app` bundle), probe the user's login shell
    // once so version managers (nvm, volta, mise, pyenv, cargo, homebrew) are on PATH.
    #[cfg(unix)]
    if std::env::var_os("TERM").is_none() {
        if let Some(shell_path) = probe_login_shell_path() {
            for dir in std::env::split_paths(&shell_path) {
                if !dir.as_os_str().is_empty() && !dirs.contains(&dir) {
                    dirs.push(dir);
                }
            }
        }
    }

    // Ensure common user/package-manager bin directories and the directory next to our own binary
    // are always searchable when they exist on disk.
    let mut fallbacks: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            fallbacks.push(parent.to_path_buf());
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let h = PathBuf::from(home);
        fallbacks.push(h.join(".local").join("bin"));
        fallbacks.push(h.join(".cargo").join("bin"));
        fallbacks.push(h.join(".bun").join("bin"));
        fallbacks.push(h.join(".volta").join("bin"));
        fallbacks.push(h.join("bin"));
    }
    #[cfg(unix)]
    {
        fallbacks.push(PathBuf::from("/opt/homebrew/bin"));
        fallbacks.push(PathBuf::from("/opt/homebrew/sbin"));
        fallbacks.push(PathBuf::from("/usr/local/bin"));
    }

    for dir in fallbacks {
        if dir.is_dir() && !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }

    std::env::join_paths(dirs)
        .ok()
        .and_then(|os| os.into_string().ok())
}

#[cfg(unix)]
fn probe_login_shell_path() -> Option<String> {
    use std::io::Read;
    use std::process::{Command, Stdio};

    let shell = std::env::var("SHELL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "/bin/zsh".to_string());

    let mut child = match Command::new(&shell)
        .args(["-lc", r#"printf '%s' "$PATH""#])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(err) => {
            warn!(shell = %shell, error = %err, "failed to spawn login shell for PATH discovery");
            return None;
        }
    };

    let deadline = Instant::now() + Duration::from_millis(1500);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    return None;
                }
                let mut buf = String::new();
                if let Some(mut stdout) = child.stdout.take() {
                    let _ = stdout.read_to_string(&mut buf);
                }
                let trimmed = buf.trim();
                return (!trimmed.is_empty()).then(|| trimmed.to_string());
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    warn!(shell = %shell, "timed out probing login shell PATH");
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => return None,
        }
    }
}
