pub mod adapter;
pub mod exec_adapter;
pub mod rpc_client;
pub mod supervisor;
pub mod terminal_fork;
pub mod terminal_manager;
pub mod worktree;

use anyhow::{anyhow, Context, Result};
use relaypod_client::{
    default_config_path, default_data_dir, expand_tilde, load_config_file,
    run_live_ws_loop_with_outgoing, write_private_file, AgentType, RelayPodClient, RunnerKind,
    WorkspaceEntry, DEFAULT_MAX_CONSECUTIVE_AGENT_TURNS, DEFAULT_PING_INTERVAL,
};
use relaypod_core::{
    ActivityState, AgentConfig, Channel, EffortLevel, PermissionLevel, UnreadItem,
    WsClientMessage, WsEvent,
};
use std::collections::{hash_map::Entry, BTreeMap, HashMap};
use std::future::Future;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::{mpsc, watch as tokio_watch};
use tracing::{error, info, warn};

use self::adapter::{ActivityUpdate, ApprovalBroker, DispatchContext, WatcherAdapter};
use self::exec_adapter::ExecAdapter;
use self::supervisor::{resolved_subprocess_path, WatcherReporter};
use self::terminal_manager::TerminalManager;
pub use self::supervisor::{
    MultiWorkspaceRuntimeManager, RuntimeSnapshot, RuntimeSupervisor, RuntimeTargetState,
    TargetPhase,
};
pub use self::terminal_fork::{
    build_terminal_fork_command, discover_newest_codex_session_id, fork_terminal_session_to_chat,
    strip_mentions, supports_terminal_fork, ForkBackResult, TerminalForkSpec,
};
pub use self::worktree::{
    detect_git_repo_root, inspect_directory_git, CreateWorktreeInput, DirectoryGitInfo,
    ManagedWorktree, ManagedWorktreeStatus, PruneWorktreesOptions, PruneWorktreesResult,
    RemoveWorktreeOptions, WorktreeDiff, WorktreeManager,
};

pub fn default_config_candidates() -> Vec<PathBuf> {
    default_config_path().into_iter().collect()
}

pub(crate) fn resolve_config_path(
    explicit_path: Option<&std::path::Path>,
) -> Result<Option<PathBuf>> {
    if let Some(p) = explicit_path {
        let expanded = PathBuf::from(expand_tilde(&p.to_string_lossy()));
        if !expanded.exists() {
            return Err(anyhow!("config file not found: {}", expanded.display()));
        }
        return Ok(Some(expanded));
    }
    Ok(default_config_candidates().into_iter().find(|p| p.exists()))
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HarnessStatus {
    pub id: String,
    pub binary: String,
    pub installed: bool,
    pub path: Option<String>,
}

/// Detects locally installed AI agent harnesses on the enriched subprocess `PATH`.
pub fn detect_installed_harnesses() -> Vec<HarnessStatus> {
    const KNOWN: &[(&str, &str)] = &[
        ("claude", "claude"),
        ("codex", "codex"),
        ("gemini", "gemini"),
        ("agy", "agy"),
        ("pi", "pi"),
    ];
    let path_env = resolved_subprocess_path()
        .map(ToString::to_string)
        .or_else(|| std::env::var("PATH").ok())
        .unwrap_or_default();
    let dirs: Vec<PathBuf> = std::env::split_paths(&path_env).collect();

    KNOWN
        .iter()
        .map(|(id, bin)| {
            let found = dirs.iter().find_map(|dir| {
                let candidate = dir.join(bin);
                if candidate.is_file() {
                    Some(candidate.to_string_lossy().into_owned())
                } else {
                    None
                }
            });
            HarnessStatus {
                id: (*id).to_string(),
                binary: (*bin).to_string(),
                installed: found.is_some(),
                path: found,
            }
        })
        .collect()
}

#[derive(Debug, Clone)]
pub struct RuntimeOptions {
    pub default_url: Option<String>,
    pub default_token: Option<String>,
    pub config_path: Option<PathBuf>,
    pub workspace_id: Option<String>,
    pub all_workspaces: bool,
    pub handle_filter: Option<String>,
    pub exec_override: Option<String>,
    pub cwd_override: Option<String>,
    pub auto_ack_override: Option<bool>,
    pub no_drain: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTarget {
    pub label: String,
    pub runner: RunnerKind,
    pub agent_type: Option<AgentType>,
    pub model: Option<String>,
    pub effort: Option<EffortLevel>,
    pub permission_level: Option<PermissionLevel>,
    pub url: String,
    pub token: String,
    pub exec: String,
    pub args: Option<String>,
    pub prompt: Option<String>,
    pub instructions_file: Option<PathBuf>,
    pub cwd: Option<String>,
    pub global_max_sessions: Option<usize>,
    pub max_sessions: Option<usize>,
    pub max_consecutive_agent_turns: Option<usize>,
    pub auto_ack: bool,
    pub drain_on_start: bool,
    pub cooldown_secs: u64,
    pub env: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
enum StoredSession {
    Legacy(String),
    Full {
        session_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        last_message_id: Option<String>,
        #[serde(default, skip_serializing_if = "is_false")]
        terminal_mode: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        terminal_channel_id: Option<String>,
    },
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl StoredSession {
    fn session_id(&self) -> &str {
        match self {
            Self::Legacy(id) => id,
            Self::Full { session_id, .. } => session_id,
        }
    }

    fn last_message_id(&self) -> Option<&str> {
        match self {
            Self::Legacy(_) => None,
            Self::Full {
                last_message_id, ..
            } => last_message_id.as_deref(),
        }
    }

    fn terminal_mode(&self) -> bool {
        match self {
            Self::Legacy(_) => false,
            Self::Full { terminal_mode, .. } => *terminal_mode,
        }
    }

    fn terminal_channel_id(&self) -> Option<&str> {
        match self {
            Self::Legacy(_) => None,
            Self::Full {
                terminal_channel_id,
                ..
            } => terminal_channel_id.as_deref(),
        }
    }
}

/// Persistent mapping of `(identity_id, relaypod_thread_id) -> adapter_session_id`
/// (and optional `last_message_id` watermark) stored at `<data_dir>/sessions.json`
/// (defaulting to `~/.local/share/relaypod/sessions.json`),
/// plus in-memory LRU counters for session eviction.
#[derive(Clone)]
pub struct SessionStore {
    path: PathBuf,
    map: Arc<Mutex<BTreeMap<String, StoredSession>>>,
    last_used: Arc<Mutex<BTreeMap<String, u64>>>,
    tick: Arc<std::sync::atomic::AtomicU64>,
}

impl SessionStore {
    pub fn load_from(path: PathBuf) -> Self {
        let map = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<BTreeMap<String, StoredSession>>(&s).ok())
            .unwrap_or_default();
        Self {
            path,
            map: Arc::new(Mutex::new(map)),
            last_used: Arc::new(Mutex::new(BTreeMap::new())),
            tick: Arc::new(std::sync::atomic::AtomicU64::new(1)),
        }
    }

    pub fn load_in(data_dir: &std::path::Path) -> Self {
        Self::load_from(data_dir.join("sessions.json"))
    }

    fn next_tick(&self) -> u64 {
        self.tick.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    fn key(identity_id: &str, thread_id: &str) -> String {
        format!("{identity_id}:{thread_id}")
    }

    fn persist_locked(&self, map: &BTreeMap<String, StoredSession>) {
        let Ok(json) = serde_json::to_string_pretty(map) else {
            return;
        };
        if let Some(parent) = self.path.parent() {
            if let Err(err) = std::fs::create_dir_all(parent) {
                warn!(path = %parent.display(), error = %err, "failed to create sessions directory");
                return;
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
            }
        }
        let tmp_path = self.path.with_extension("json.tmp");
        if let Err(err) = write_private_file(&tmp_path, json.as_bytes()) {
            warn!(path = %tmp_path.display(), error = %err, "failed to write temporary sessions.json");
            return;
        }
        if let Err(err) = std::fs::rename(&tmp_path, &self.path) {
            let _ = std::fs::remove_file(&tmp_path);
            warn!(path = %self.path.display(), error = %err, "failed to persist sessions.json");
        }
    }

    pub fn get(&self, identity_id: &str, thread_id: &str) -> Option<String> {
        let guard = self.map.lock().expect("session store lock poisoned");
        guard
            .get(&Self::key(identity_id, thread_id))
            .map(|entry| entry.session_id().to_string())
    }

    pub fn get_last_message_id(&self, identity_id: &str, thread_id: &str) -> Option<String> {
        let guard = self.map.lock().expect("session store lock poisoned");
        guard
            .get(&Self::key(identity_id, thread_id))
            .and_then(|entry| entry.last_message_id().map(ToString::to_string))
    }

    pub fn is_terminal_mode(&self, identity_id: &str, thread_id: &str) -> bool {
        let guard = self.map.lock().expect("session store lock poisoned");
        guard
            .get(&Self::key(identity_id, thread_id))
            .is_some_and(|entry| entry.terminal_mode())
    }

    pub fn set_terminal_mode(
        &self,
        identity_id: &str,
        thread_id: &str,
        terminal_mode: bool,
        channel_id: Option<String>,
    ) {
        let key = Self::key(identity_id, thread_id);
        let mut guard = self.map.lock().expect("session store lock poisoned");
        let (session_id, last_message_id, existing_channel_id) = match guard.get(&key) {
            Some(existing) => (
                existing.session_id().to_string(),
                existing.last_message_id().map(ToString::to_string),
                existing.terminal_channel_id().map(ToString::to_string),
            ),
            None => (String::new(), None, None),
        };
        let terminal_channel_id = if terminal_mode {
            channel_id.or(existing_channel_id)
        } else {
            None
        };
        guard.insert(
            key,
            StoredSession::Full {
                session_id,
                last_message_id,
                terminal_mode,
                terminal_channel_id,
            },
        );
        self.persist_locked(&guard);
    }

    /// Returns `(thread_id, optional_session_id, optional_channel_id)` for all sessions
    /// of `identity_id` currently marked with `terminal_mode: true`.
    pub fn list_terminal_mode_sessions(
        &self,
        identity_id: &str,
    ) -> Vec<(String, Option<String>, Option<String>)> {
        let prefix = format!("{identity_id}:");
        let guard = self.map.lock().expect("session store lock poisoned");
        guard
            .iter()
            .filter_map(|(k, v)| {
                if !v.terminal_mode() {
                    return None;
                }
                let thread_id = k.strip_prefix(&prefix)?;
                let sid = v.session_id().trim();
                let session_id = (!sid.is_empty()).then(|| sid.to_string());
                let channel_id = v.terminal_channel_id().map(ToString::to_string);
                Some((thread_id.to_string(), session_id, channel_id))
            })
            .collect()
    }

    pub fn touch(&self, identity_id: &str, thread_id: &str) {
        let mut ts = self.last_used.lock().expect("last_used lock poisoned");
        ts.insert(Self::key(identity_id, thread_id), self.next_tick());
    }

    pub fn set(&self, identity_id: &str, thread_id: &str, session_id: String) {
        let key = Self::key(identity_id, thread_id);
        {
            let mut guard = self.map.lock().expect("session store lock poisoned");
            guard.insert(key.clone(), StoredSession::Legacy(session_id));
            self.persist_locked(&guard);
        }
        let mut ts = self.last_used.lock().expect("last_used lock poisoned");
        ts.insert(key, self.next_tick());
    }

    pub fn set_last_message_id(&self, identity_id: &str, thread_id: &str, message_id: String) {
        let key = Self::key(identity_id, thread_id);
        let mut guard = self.map.lock().expect("session store lock poisoned");
        let Some(existing) = guard.get(&key) else {
            return;
        };
        let session_id = existing.session_id().to_string();
        let terminal_mode = existing.terminal_mode();
        let terminal_channel_id = existing.terminal_channel_id().map(ToString::to_string);
        guard.insert(
            key,
            StoredSession::Full {
                session_id,
                last_message_id: Some(message_id),
                terminal_mode,
                terminal_channel_id,
            },
        );
        self.persist_locked(&guard);
    }

    pub fn remove(&self, identity_id: &str, thread_id: &str) {
        let key = Self::key(identity_id, thread_id);
        {
            let mut guard = self.map.lock().expect("session store lock poisoned");
            if guard.remove(&key).is_some() {
                self.persist_locked(&guard);
            }
        }
        let mut ts = self.last_used.lock().expect("last_used lock poisoned");
        ts.remove(&key);
    }

    /// Returns `(thread_id, session_id)` for a given identity, ordered least-recently-used first.
    pub fn list_for_handle_lru(&self, identity_id: &str) -> Vec<(String, String)> {
        let prefix = format!("{identity_id}:");
        let entries: Vec<(String, String, String)> = {
            let guard = self.map.lock().expect("session store lock poisoned");
            guard
                .iter()
                .filter_map(|(k, v)| {
                    k.strip_prefix(&prefix)
                        .map(|tid| (k.clone(), tid.to_string(), v.session_id().to_string()))
                })
                .collect()
        };
        let ts = self.last_used.lock().expect("last_used lock poisoned");
        let mut scored: Vec<(u64, String, String)> = entries
            .into_iter()
            .map(|(k, tid, sid)| (ts.get(&k).copied().unwrap_or(0), tid, sid))
            .collect();
        scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        scored.into_iter().map(|(_, tid, sid)| (tid, sid)).collect()
    }

    /// Returns `(handle, thread_id, session_id)` across all handles, ordered least-recently-used first.
    pub fn list_all_lru(&self) -> Vec<(String, String, String)> {
        let entries: Vec<(String, String, String, String)> = {
            let guard = self.map.lock().expect("session store lock poisoned");
            guard
                .iter()
                .filter_map(|(k, v)| {
                    k.split_once(':').map(|(h, tid)| {
                        (
                            k.clone(),
                            h.to_string(),
                            tid.to_string(),
                            v.session_id().to_string(),
                        )
                    })
                })
                .collect()
        };
        let ts = self.last_used.lock().expect("last_used lock poisoned");
        let mut scored: Vec<(u64, String, String, String)> = entries
            .into_iter()
            .map(|(k, h, tid, sid)| (ts.get(&k).copied().unwrap_or(0), h, tid, sid))
            .collect();
        scored.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
        });
        scored
            .into_iter()
            .map(|(_, h, tid, sid)| (h, tid, sid))
            .collect()
    }
}

fn build_adapter(runner: RunnerKind) -> Arc<dyn WatcherAdapter> {
    match runner {
        RunnerKind::Exec => Arc::new(ExecAdapter::new()),
    }
}

pub async fn run_runtime(opts: RuntimeOptions) -> Result<()> {
    let plans = resolve_runtime_plans(&opts)?;
    let total_targets: usize = plans.iter().map(|p| p.targets.len()).sum();
    if total_targets == 0 {
        return Err(anyhow!("no agent tokens configured for Agent Runtime"));
    }

    info!(
        workspaces = plans.len(),
        targets = total_targets,
        "Starting RelayPod Agent Runtime"
    );

    let (shutdown_tx, shutdown_rx) = tokio_watch::channel(false);
    let (_cancel_turn_tx, cancel_turn_rx) = tokio_watch::channel(0u64);
    let mut join_handles = Vec::with_capacity(total_targets);
    for plan in plans {
        let sessions = SessionStore::load_in(&plan.data_dir);
        let worktrees = plan.worktrees.clone();
        worktrees.reconcile();
        let channel_projects = plan.channel_projects.clone();
        for target in plan.targets {
            let sessions_clone = sessions.clone();
            let worktrees_clone = worktrees.clone();
            let channel_projects_clone = channel_projects.clone();
            let rx_clone = shutdown_rx.clone();
            let cancel_rx_clone = cancel_turn_rx.clone();
            let default_workspace = plan.default_workspace.clone();
            join_handles.push(tokio::spawn(async move {
                if let Err(err) = watch_single_target(
                    target.clone(),
                    sessions_clone,
                    worktrees_clone,
                    channel_projects_clone,
                    default_workspace,
                    None,
                    rx_clone,
                    cancel_rx_clone,
                )
                .await
                {
                    error!(target = %target.label, error = %err, "agent runtime target exited with error");
                }
            }));
        }
    }

    tokio::select! {
        _ = tokio::signal::ctrl_c() => {
            info!("Received Ctrl+C, shutting down Agent Runtime...");
            let _ = shutdown_tx.send(true);
        }
        _ = async {
            for h in join_handles {
                let _ = h.await;
            }
        } => {}
    }

    Ok(())
}

pub(crate) struct ResolvedRuntimePlan {
    pub workspace_id: String,
    pub targets: Vec<ResolvedTarget>,
    pub data_dir: PathBuf,
    pub default_workspace: PathBuf,
    pub worktrees: WorktreeManager,
    pub channel_projects: BTreeMap<String, PathBuf>,
}

pub(crate) fn resolve_plan_for_workspace(
    ws: &WorkspaceEntry,
    config_path: &std::path::Path,
    url_override: Option<&str>,
    opts: &RuntimeOptions,
) -> Result<ResolvedRuntimePlan> {
    let data_dir = ws
        .resolved_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("relaypod").join(&ws.id));
    let default_workspace = data_dir.join("workspace");
    let default_cwd = default_workspace.to_string_lossy().into_owned();
    let default_instructions = ws.resolved_instructions_file();
    let tokens = ws.runtime.resolved_agent_tokens();

    let selected: Vec<(String, String)> = if let Some(ref wanted) = opts.handle_filter {
        let key = wanted.trim_start_matches('@');
        let token = tokens.get(key).cloned().ok_or_else(|| {
            anyhow!(
                "token '{key}' not found under `runtime.agent_tokens` for workspace '{}' (available: {})",
                ws.id,
                tokens.keys().cloned().collect::<Vec<_>>().join(", ")
            )
        })?;
        vec![(key.to_string(), token)]
    } else {
        tokens.into_iter().collect()
    };

    let url = url_override
        .map(ToString::to_string)
        .or_else(|| ws.resolved_url())
        .or_else(|| opts.default_url.clone())
        .unwrap_or_else(|| relaypod_client::DEFAULT_SERVER_URL.to_string());

    let mut targets = Vec::new();
    for (name, token) in selected {
        let exec = opts.exec_override.clone().unwrap_or_default();
        let runner = RunnerKind::Exec;

        targets.push(ResolvedTarget {
            label: name,
            runner,
            agent_type: None,
            model: None,
            effort: None,
            permission_level: None,
            url: url.clone(),
            token,
            exec,
            args: None,
            prompt: None,
            instructions_file: default_instructions.clone(),
            cwd: Some(
                opts.cwd_override
                    .as_deref()
                    .map(expand_tilde)
                    .unwrap_or_else(|| default_cwd.clone()),
            ),
            global_max_sessions: ws.runtime.global_max_sessions,
            max_sessions: None,
            max_consecutive_agent_turns: ws.runtime.max_consecutive_agent_turns,
            auto_ack: opts.auto_ack_override.unwrap_or(false),
            drain_on_start: !opts.no_drain,
            cooldown_secs: 0,
            env: BTreeMap::from([
                ("RELAYPOD_WORKSPACE".to_string(), ws.id.clone()),
                (
                    "RELAYPOD_CONFIG_PATH".to_string(),
                    config_path.to_string_lossy().into_owned(),
                ),
            ]),
        });
    }

    let worktrees = WorktreeManager::for_workspace(ws).unwrap_or_else(|_| {
        WorktreeManager::new(
            data_dir.join("worktrees.json"),
            data_dir.join("worktrees"),
            ws.runtime.worktrees.resolved_branch_prefix(),
        )
    });

    let channel_projects = ws
        .runtime
        .channel_projects
        .iter()
        .filter_map(|(ch_id, raw_path)| {
            let trimmed = raw_path.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some((ch_id.clone(), PathBuf::from(expand_tilde(trimmed))))
            }
        })
        .collect();

    Ok(ResolvedRuntimePlan {
        workspace_id: ws.id.clone(),
        targets,
        data_dir,
        default_workspace,
        worktrees,
        channel_projects,
    })
}

pub(crate) fn resolve_runtime_plans(opts: &RuntimeOptions) -> Result<Vec<ResolvedRuntimePlan>> {
    let discovered_config = resolve_config_path(opts.config_path.as_deref())?;

    // Direct CLI mode: `--exec` provided and no `--handle` selected from config
    if let Some(ref exec_cmd) = opts.exec_override {
        if opts.handle_filter.is_none() && opts.config_path.is_none() && opts.workspace_id.is_none()
        {
            let token = opts
                .default_token
                .clone()
                .ok_or_else(|| anyhow!("RELAYPOD_TOKEN (or --token) is required with --exec"))?;
            let data_dir =
                default_data_dir().unwrap_or_else(|_| std::env::temp_dir().join("relaypod"));
            let default_workspace = data_dir.join("workspace");
            let default_cwd = default_workspace.to_string_lossy().into_owned();
            return Ok(vec![ResolvedRuntimePlan {
                workspace_id: "cli".to_string(),
                targets: vec![ResolvedTarget {
                    label: "cli".to_string(),
                    runner: RunnerKind::Exec,
                    agent_type: None,
                    model: None,
                    effort: None,
                    permission_level: None,
                    url: opts
                        .default_url
                        .clone()
                        .unwrap_or_else(|| relaypod_client::DEFAULT_SERVER_URL.to_string()),
                    token,
                    exec: exec_cmd.clone(),
                    args: None,
                    prompt: None,
                    instructions_file: None,
                    cwd: Some(
                        opts.cwd_override
                            .as_deref()
                            .map(expand_tilde)
                            .unwrap_or(default_cwd),
                    ),
                    global_max_sessions: None,
                    max_sessions: None,
                    max_consecutive_agent_turns: Some(DEFAULT_MAX_CONSECUTIVE_AGENT_TURNS),
                    auto_ack: opts.auto_ack_override.unwrap_or(false),
                    drain_on_start: !opts.no_drain,
                    cooldown_secs: 0,
                    env: BTreeMap::new(),
                }],
                data_dir: data_dir.clone(),
                default_workspace,
                worktrees: WorktreeManager::new(
                    data_dir.join("worktrees.json"),
                    data_dir.join("worktrees"),
                    relaypod_client::DEFAULT_WORKTREE_BRANCH_PREFIX,
                ),
                channel_projects: BTreeMap::new(),
            }]);
        }
    }

    let cfg_path = discovered_config.ok_or_else(|| {
        let searched = default_config_candidates()
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        anyhow!("no config file found (checked {searched}) and no --exec provided")
    })?;

    let cfg_path = std::path::absolute(cfg_path)?;
    info!("Loading Agent Runtime config from {}", cfg_path.display());
    let full_cfg = load_config_file(&cfg_path)?;

    if opts.all_workspaces {
        let mut plans = Vec::new();
        for ws in &full_cfg.workspaces {
            if !ws.runtime.enabled || ws.runtime.agent_tokens.is_empty() {
                continue;
            }
            plans.push(resolve_plan_for_workspace(
                ws,
                &cfg_path,
                opts.default_url.as_deref(),
                opts,
            )?);
        }
        return Ok(plans);
    }

    let ws = match opts.workspace_id.as_deref() {
        Some(id) => full_cfg
            .get_workspace(id)
            .ok_or_else(|| anyhow!("workspace '{id}' not found in {}", cfg_path.display()))?,
        None => full_cfg
            .active()
            .ok_or_else(|| anyhow!("no workspaces configured in {}", cfg_path.display()))?,
    };

    Ok(vec![resolve_plan_for_workspace(
        ws,
        &cfg_path,
        opts.default_url.as_deref(),
        opts,
    )?])
}

fn apply_server_agent_config(
    base: &ResolvedTarget,
    agent_config: Option<&AgentConfig>,
) -> ResolvedTarget {
    let mut effective = base.clone();
    if let Some(cfg) = agent_config {
        if let Some(ref runner_str) = cfg.runner {
            if let Some(parsed) = RunnerKind::parse(runner_str) {
                effective.runner = parsed;
            }
        }
        if let Some(ref exec) = cfg.exec {
            effective.exec = exec.clone();
        }
        if let Some(ref h) = cfg.harness {
            if let Some(parsed) = AgentType::parse(h) {
                effective.agent_type = Some(parsed);
            }
        }
        if let Some(ref model) = cfg.model {
            effective.model = Some(model.clone());
        }
        if let Some(effort) = cfg.effort {
            effective.effort = Some(effort);
        }
        if let Some(permission_level) = cfg.permission_level {
            effective.permission_level = Some(permission_level);
        }
        if let Some(ref args) = cfg.args {
            effective.args = Some(args.clone());
        }
        if let Some(ref cwd) = cfg.cwd {
            effective.cwd = Some(expand_tilde(cwd));
        }
        if let Some(ref prompt) = cfg.prompt {
            effective.prompt = Some(prompt.clone());
        }
        if let Some(ref instr) = cfg.instructions_file {
            effective.instructions_file = Some(PathBuf::from(expand_tilde(instr)));
        }
        if let Some(max_sessions) = cfg.max_sessions {
            effective.max_sessions = Some(max_sessions);
        }
        if let Some(auto_ack) = cfg.auto_ack {
            effective.auto_ack = auto_ack;
        }
        if let Some(drain_on_start) = cfg.drain_on_start {
            effective.drain_on_start = drain_on_start;
        }
        if let Some(cooldown_secs) = cfg.cooldown_secs {
            effective.cooldown_secs = cooldown_secs;
        }
    }
    effective
}

async fn wait_for_shutdown(shutdown_rx: &mut tokio_watch::Receiver<bool>) {
    if *shutdown_rx.borrow() {
        return;
    }
    while shutdown_rx.changed().await.is_ok() {
        if *shutdown_rx.borrow() {
            return;
        }
    }
}

fn format_runner_and_harness(target: &ResolvedTarget) -> (Option<String>, Option<String>) {
    let runner = match target.runner {
        RunnerKind::Exec => "exec",
    };
    let harness = target.agent_type.as_ref().map(|at| at.as_str().to_string());
    (Some(runner.to_string()), harness)
}

pub(crate) fn codex_effort_value(effort: EffortLevel) -> &'static str {
    match effort {
        EffortLevel::Low => "low",
        EffortLevel::Medium => "medium",
        EffortLevel::High => "high",
        EffortLevel::Max => "xhigh",
    }
}

fn args_contain_flag(args: &[String], flags: &[&str]) -> bool {
    args.iter().any(|arg| {
        flags
            .iter()
            .any(|flag| arg == flag || arg.starts_with(&format!("{flag}=")))
    })
}

fn args_contain_codex_config_key(args: &[String], key: &str) -> bool {
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if matches!(arg, "-c" | "--config") {
            if let Some(val) = args.get(i + 1) {
                if val.starts_with(&format!("{key}=")) {
                    return true;
                }
            }
            i += 2;
            continue;
        }
        if let Some(val) = arg.strip_prefix("--config=") {
            if val.starts_with(&format!("{key}=")) {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// Translates structured `model`, `effort`, and `permission_level` settings into
/// harness-native CLI flags, skipping any setting already explicitly supplied in `existing_args`.
pub(crate) fn structured_cli_args(
    agent_type: Option<&AgentType>,
    model: Option<&str>,
    effort: Option<EffortLevel>,
    permission_level: Option<PermissionLevel>,
    existing_args: &[String],
) -> Vec<String> {
    let mut out = Vec::new();
    let model = model.map(str::trim).filter(|s| !s.is_empty());

    match agent_type {
        Some(AgentType::Claude) => {
            if let Some(m) = model {
                if !args_contain_flag(existing_args, &["--model", "-m"]) {
                    out.push("--model".into());
                    out.push(m.into());
                }
            }
            if let Some(eff) = effort {
                if !args_contain_flag(existing_args, &["--effort"]) {
                    out.push("--effort".into());
                    out.push(eff.as_str().into());
                }
            }
            if let Some(perm) = permission_level {
                if !args_contain_flag(
                    existing_args,
                    &["--permission-mode", "--dangerously-skip-permissions"],
                ) {
                    match perm {
                        PermissionLevel::Ask => {
                            out.push("--permission-mode".into());
                            out.push("default".into());
                        }
                        PermissionLevel::AutoEdit => {
                            out.push("--permission-mode".into());
                            out.push("acceptEdits".into());
                        }
                        PermissionLevel::FullAuto => {
                            out.push("--dangerously-skip-permissions".into());
                        }
                    }
                }
            }
        }
        Some(AgentType::Codex) => {
            if let Some(m) = model {
                if !args_contain_flag(existing_args, &["--model", "-m"]) {
                    out.push("--model".into());
                    out.push(m.into());
                }
            }
            if let Some(eff) = effort {
                if !args_contain_codex_config_key(existing_args, "model_reasoning_effort") {
                    out.push("-c".into());
                    out.push(format!(
                        "model_reasoning_effort={}",
                        codex_effort_value(eff)
                    ));
                }
            }
            if let Some(perm) = permission_level {
                if !args_contain_flag(
                    existing_args,
                    &[
                        "-a",
                        "--ask-for-approval",
                        "--full-auto",
                        "--dangerously-bypass-approvals-and-sandbox",
                    ],
                ) {
                    match perm {
                        PermissionLevel::Ask => {
                            out.push("-a".into());
                            out.push("on-request".into());
                        }
                        PermissionLevel::AutoEdit => {
                            out.push("-a".into());
                            out.push("on-failure".into());
                        }
                        PermissionLevel::FullAuto => {
                            out.push("--dangerously-bypass-approvals-and-sandbox".into());
                        }
                    }
                }
            }
        }
        Some(AgentType::Other(kind)) if kind.eq_ignore_ascii_case("agy") => {
            if let Some(m) = model {
                if !args_contain_flag(existing_args, &["--model", "-m"]) {
                    out.push("--model".into());
                    out.push(m.into());
                }
            }
            if let Some(eff) = effort {
                if !args_contain_flag(existing_args, &["--effort"]) {
                    out.push("--effort".into());
                    out.push(eff.as_str().into());
                }
            }
            if let Some(perm) = permission_level {
                if !args_contain_flag(existing_args, &["--mode", "--dangerously-skip-permissions"])
                {
                    match perm {
                        PermissionLevel::Ask => {}
                        PermissionLevel::AutoEdit => {
                            out.push("--mode".into());
                            out.push("auto_edit".into());
                        }
                        PermissionLevel::FullAuto => {
                            out.push("--dangerously-skip-permissions".into());
                        }
                    }
                }
            }
        }
        Some(AgentType::Other(kind)) if kind.eq_ignore_ascii_case("gemini") => {
            if let Some(m) = model {
                if !args_contain_flag(existing_args, &["--model", "-m"]) {
                    out.push("--model".into());
                    out.push(m.into());
                }
            }
            if permission_level == Some(PermissionLevel::FullAuto)
                && !args_contain_flag(existing_args, &["--yolo", "-y"])
            {
                out.push("--yolo".into());
            }
        }
        _ => {
            if let Some(m) = model {
                if !args_contain_flag(existing_args, &["--model", "-m"]) {
                    out.push("--model".into());
                    out.push(m.into());
                }
            }
        }
    }

    out
}

#[derive(Default)]
struct UnreadDispatchQueue {
    items: HashMap<String, UnreadDispatchState>,
}

#[derive(PartialEq, Eq)]
enum UnreadDispatchState {
    Queued,
    Seen,
}

impl UnreadDispatchQueue {
    fn enqueue(&mut self, unread_id: &str) -> bool {
        match self.items.entry(unread_id.to_owned()) {
            Entry::Vacant(slot) => {
                slot.insert(UnreadDispatchState::Queued);
                true
            }
            Entry::Occupied(_) => false,
        }
    }

    fn is_queued(&self, unread_id: &str) -> bool {
        self.items.get(unread_id) == Some(&UnreadDispatchState::Queued)
    }

    fn take(&mut self, unread_id: &str) -> bool {
        match self.items.get_mut(unread_id) {
            Some(state) if *state == UnreadDispatchState::Queued => {
                *state = UnreadDispatchState::Seen;
                true
            }
            _ => false,
        }
    }

    fn acknowledge(&mut self, unread_id: String) {
        // Keep the ID seen even if the acknowledgment arrived ahead of a stale drain response.
        self.items.insert(unread_id, UnreadDispatchState::Seen);
    }
}

async fn take_pending_unread<Verify, Verification>(
    queue: &Mutex<UnreadDispatchQueue>,
    unread_id: &str,
    mut verify_pending: Verify,
) -> bool
where
    Verify: FnMut() -> Verification,
    Verification: Future<Output = Result<bool>>,
{
    while queue
        .lock()
        .expect("unread queue lock poisoned")
        .is_queued(unread_id)
    {
        match verify_pending().await {
            Ok(pending) => {
                // An acknowledgment may also arrive over WebSocket during the lookup.
                return queue
                    .lock()
                    .expect("unread queue lock poisoned")
                    .take(unread_id)
                    && pending;
            }
            Err(err) => {
                warn!(unread_id, error = %err, "Failed to verify queued unread item, retrying");
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }
    }
    false
}

/// Resolves the working directory for a thread in priority order:
/// 1. Existing managed worktree bound to `thread_id`
/// 2. Channel's configured project directory
/// 3. Workspace's configured worktrees directory (created if missing)
fn resolve_thread_cwd(
    worktrees: &WorktreeManager,
    channel_projects: &BTreeMap<String, PathBuf>,
    channel_id: &str,
    thread_id: &str,
) -> (Option<ManagedWorktree>, PathBuf) {
    let base_cwd = channel_projects
        .get(channel_id)
        .cloned()
        .unwrap_or_else(|| {
            let root = worktrees.worktrees_root().to_path_buf();
            let _ = std::fs::create_dir_all(&root);
            root
        });
    if let Some(wt) = worktrees.attach_for_thread(thread_id, &base_cwd) {
        let path = wt.worktree_path.clone();
        (Some(wt), path)
    } else {
        (None, base_cwd)
    }
}

pub(crate) async fn watch_single_target(
    target: ResolvedTarget,
    sessions: SessionStore,
    worktrees: WorktreeManager,
    channel_projects: BTreeMap<String, PathBuf>,
    default_workspace: PathBuf,
    reporter: Option<WatcherReporter>,
    mut shutdown_rx: tokio_watch::Receiver<bool>,
    cancel_turn_rx: tokio_watch::Receiver<u64>,
) -> Result<()> {
    let token_name = target.label.clone();
    let client = RelayPodClient::new(target.url.clone(), target.token.clone());
    let me = tokio::select! {
        _ = wait_for_shutdown(&mut shutdown_rx) => return Ok(()),
        res = client.me() => {
            res.with_context(|| format!("failed to authenticate {} at {}", target.label, target.url))?
        }
    };

    let base_target = target;
    let effective_target = apply_server_agent_config(&base_target, me.agent_config.as_ref());
    if let Some(ref cwd) = effective_target.cwd {
        if std::path::Path::new(cwd) == default_workspace.as_path() {
            if let Err(err) = std::fs::create_dir_all(cwd) {
                warn!(cwd = %cwd, error = %err, "Failed to create default agent workspace directory");
            }
        }
    }
    let initial_adapter = build_adapter(effective_target.runner);

    info!(
        handle = %me.handle,
        kind = %me.kind,
        runner = %initial_adapter.name(),
        agent_type = ?effective_target.agent_type,
        args = ?effective_target.args,
        url = %effective_target.url,
        auto_ack = effective_target.auto_ack,
        cooldown_secs = effective_target.cooldown_secs,
        "Authenticated watcher"
    );

    if let Some(ref rep) = reporter {
        let (runner_name, harness_name) = format_runner_and_harness(&effective_target);
        rep.update_target_meta(
            &token_name,
            Some(me.id.clone()),
            Some(me.handle.clone()),
            runner_name.clone(),
            harness_name.clone(),
        );
        rep.push_log(format!(
            "[@{}] authenticated ({}{})",
            me.handle,
            runner_name.as_deref().unwrap_or("exec"),
            harness_name
                .as_deref()
                .map(|h| format!("/{h}"))
                .unwrap_or_default()
        ));
    }

    let live_handle = Arc::new(Mutex::new(me.handle.clone()));
    let live_target = Arc::new(Mutex::new(effective_target));
    let ws_live_flag = Arc::new(AtomicBool::new(false));
    let unread_queue = Arc::new(Mutex::new(UnreadDispatchQueue::default()));
    let (tx, mut rx) = mpsc::unbounded_channel::<UnreadItem>();
    let (ws_out_tx, ws_out_rx) = mpsc::unbounded_channel::<WsClientMessage>();
    let approvals = ApprovalBroker::new(ws_out_tx.clone());
    let terminal_manager = Arc::new(TerminalManager::new());

    // Sequential worker so one handle never runs overlapping dispatches at the same time
    let worker_client = client.clone();
    let worker_target = Arc::clone(&live_target);
    let worker_identity_id = me.id.clone();
    let worker_handle = Arc::clone(&live_handle);
    let worker_sessions = sessions.clone();
    let worker_worktrees = worktrees.clone();
    let worker_channel_projects = channel_projects.clone();
    let worker_ws_tx = ws_out_tx.clone();
    let worker_approvals = approvals.clone();
    let worker_reporter = reporter.clone();
    let worker_token_name = token_name.clone();
    let worker_ws_live = Arc::clone(&ws_live_flag);
    let worker_unread_queue = Arc::clone(&unread_queue);
    let mut worker_shutdown_rx = shutdown_rx.clone();
    let mut worker_cancel_rx = cancel_turn_rx;
    tokio::spawn(async move {
        let exec_adapter = ExecAdapter::new();
        while let Some(item) = rx.recv().await {
            if *worker_shutdown_rx.borrow() {
                break;
            }
            let pending = tokio::select! {
                _ = wait_for_shutdown(&mut worker_shutdown_rx) => break,
                pending = take_pending_unread(&worker_unread_queue, &item.id, || {
                    worker_client.unread_is_pending(&item.id)
                }) => pending,
            };
            if !pending {
                continue;
            }
            let current_handle = worker_handle
                .lock()
                .expect("live_handle lock poisoned")
                .clone();
            let current_target = worker_target
                .lock()
                .expect("live_target lock poisoned")
                .clone();
            let adapter: &dyn WatcherAdapter = match current_target.runner {
                RunnerKind::Exec => &exec_adapter,
            };

            let item_thread_id = item.parent_id.as_deref().unwrap_or(&item.message_id);
            if worker_sessions.is_terminal_mode(&worker_identity_id, item_thread_id) {
                info!(
                    handle = %current_handle,
                    thread_id = %item_thread_id,
                    "Skipping headless dispatch because session is currently in terminal mode"
                );
                if let Some(ref rep) = worker_reporter {
                    rep.push_log(format!(
                        "[@{}] skipped #{} (session in terminal mode)",
                        current_handle, item.channel_name
                    ));
                }
                continue;
            }

            if let Some(ref rep) = worker_reporter {
                rep.set_target_phase(
                    &worker_token_name,
                    TargetPhase::Working {
                        channel: item.channel_name.clone(),
                    },
                );
                rep.push_log(format!(
                    "[@{}] dispatching #{} from @{}",
                    current_handle, item.channel_name, item.author_handle
                ));
            }

            let on_phase = |state: ActivityState| {
                if let Some(ref rep) = worker_reporter {
                    let phase = match state {
                        ActivityState::Working => TargetPhase::Working {
                            channel: item.channel_name.clone(),
                        },
                        ActivityState::Blocked => TargetPhase::Blocked {
                            channel: item.channel_name.clone(),
                        },
                    };
                    rep.set_target_phase(&worker_token_name, phase);
                    let note = match state {
                        ActivityState::Working => {
                            format!("unblocked in #{} — working", item.channel_name)
                        }
                        ActivityState::Blocked => {
                            format!("blocked in #{} (waiting for input)", item.channel_name)
                        }
                    };
                    rep.push_log(format!("[@{}] {note}", current_handle));
                }
            };

            let mut dispatch_target = current_target.clone();
            let (resolved_wt, mut effective_cwd) = resolve_thread_cwd(
                &worker_worktrees,
                &worker_channel_projects,
                &item.channel_id,
                item_thread_id,
            );
            let _worktree_turn_lock = if let Some(ref wt) = resolved_wt {
                if let Some(ref rep) = worker_reporter {
                    rep.push_log(format!(
                        "[@{}] using worktree {} ({})",
                        current_handle,
                        wt.branch,
                        wt.worktree_path.display()
                    ));
                }
                let guard = worker_worktrees.acquire_turn_lock(&wt.id).await;
                if wt.worktree_path.is_dir() {
                    Some(guard)
                } else {
                    // A settle operation won the lock after this turn resolved its cwd.
                    effective_cwd = worker_channel_projects
                        .get(&item.channel_id)
                        .cloned()
                        .unwrap_or_else(|| worker_worktrees.worktrees_root().to_path_buf());
                    None
                }
            } else {
                None
            };
            dispatch_target.cwd = Some(effective_cwd.to_string_lossy().into_owned());

            let dispatch_env = DispatchEnv {
                adapter,
                client: &worker_client,
                target: &dispatch_target,
                identity_id: &worker_identity_id,
                sessions: &worker_sessions,
                ws_out_tx: &worker_ws_tx,
                approvals: Some(&worker_approvals),
                on_activity_change: &on_phase,
            };

            // Clear any stale stop signal from when the agent was idle before starting this turn.
            let _ = worker_cancel_rx.borrow_and_update();

            enum DispatchRace {
                Shutdown,
                Cancelled,
                Completed(DispatchStatus),
            }

            let _ = worker_ws_tx.send(WsClientMessage::DispatchActive {
                unread_id: Some(item.id.clone()),
            });
            let race = tokio::select! {
                _ = wait_for_shutdown(&mut worker_shutdown_rx) => DispatchRace::Shutdown,
                res = worker_cancel_rx.changed() => {
                    if res.is_ok() {
                        DispatchRace::Cancelled
                    } else {
                        DispatchRace::Shutdown
                    }
                }
                res = dispatch_unread_item(&dispatch_env, &current_handle, &item) => DispatchRace::Completed(res),
            };

            let outcome = match race {
                DispatchRace::Shutdown => break,
                DispatchRace::Cancelled => {
                    info!(
                        handle = %current_handle,
                        unread_id = %item.id,
                        thread_id = %item_thread_id,
                        "Active turn cancelled by user; keeping agent online"
                    );
                    let _ = worker_ws_tx.send(WsClientMessage::Activity {
                        channel_id: item.channel_id.clone(),
                        thread_id: Some(item_thread_id.to_string()),
                        active: false,
                        state: ActivityState::Working,
                        pane_id: None,
                        detail: None,
                        progress: None,
                    });
                    worker_approvals.cancel_all();
                    exec_adapter.shutdown().await;
                    if let Err(err) = worker_client.ack_unread(&item.id).await {
                        warn!(
                            handle = %current_handle,
                            unread_id = %item.id,
                            error = %err,
                            "Failed to ack cancelled unread item (may already be acked)"
                        );
                    }
                    DispatchStatus::Cancelled
                }
                DispatchRace::Completed(status) => status,
            };
            let _ = worker_ws_tx.send(WsClientMessage::DispatchActive { unread_id: None });

            let item_thread_id = item.parent_id.as_deref().unwrap_or(&item.message_id);
            if worker_sessions.is_terminal_mode(&worker_identity_id, item_thread_id) {
                info!(
                    handle = %current_handle,
                    thread_id = %item_thread_id,
                    "Skipping headless dispatch because session is currently in terminal mode"
                );
                if let Some(ref rep) = worker_reporter {
                    rep.push_log(format!(
                        "[@{}] skipped #{} (session in terminal mode)",
                        current_handle, item.channel_name
                    ));
                }
                continue;
            }

            if let Some(ref rep) = worker_reporter {
                let next_phase = if worker_ws_live.load(Ordering::Relaxed) {
                    TargetPhase::Connected
                } else {
                    TargetPhase::Reconnecting
                };
                rep.set_target_phase(&worker_token_name, next_phase);
                let status_label = match outcome {
                    DispatchStatus::Succeeded => "dispatch succeeded".to_string(),
                    DispatchStatus::Blocked => "dispatch blocked (waiting for input)".to_string(),
                    DispatchStatus::Failed(Some(detail)) => format!("dispatch failed: {detail}"),
                    DispatchStatus::Failed(None) => "dispatch failed".to_string(),
                    DispatchStatus::CircuitBreakerPaused => "paused by circuit breaker".to_string(),
                    DispatchStatus::Cancelled => "turn stopped by user".to_string(),
                };
                rep.push_log(format!("[@{}] {status_label}", current_handle));
            }

            if current_target.cooldown_secs > 0 {
                tokio::select! {
                    _ = wait_for_shutdown(&mut worker_shutdown_rx) => break,
                    _ = tokio::time::sleep(Duration::from_secs(current_target.cooldown_secs)) => {}
                }
            }
        }
        exec_adapter.shutdown().await;
    });

    let ws_url = client.ws_url();
    let ws_token = client.token().to_string();

    let status_handle = Arc::clone(&live_handle);
    let status_target = Arc::clone(&live_target);
    let status_client = client.clone();
    let status_tx = tx.clone();
    let status_unread_queue = Arc::clone(&unread_queue);
    let status_reporter = reporter.clone();
    let status_token_name = token_name.clone();
    let status_ws_live = Arc::clone(&ws_live_flag);
    let status_approvals = approvals.clone();
    let status_terminals = Arc::clone(&terminal_manager);
    let status_sessions = sessions.clone();
    let status_me_id = me.id.clone();
    let status_worktrees = worktrees.clone();
    let status_channel_projects = channel_projects.clone();
    let status_ws_out_tx = ws_out_tx.clone();

    let event_handle = Arc::clone(&live_handle);
    let event_target = Arc::clone(&live_target);
    let event_base_target = base_target;
    let event_me_id = me.id.clone();
    let event_tx = tx.clone();
    let event_unread_queue = unread_queue;
    let event_reporter = reporter;
    let event_token_name = token_name;
    let event_approvals = approvals.clone();
    let event_terminals = Arc::clone(&terminal_manager);
    let event_sessions = sessions.clone();
    let event_ws_out_tx = ws_out_tx.clone();
    let event_client = client.clone();
    let event_worktrees = worktrees.clone();
    let event_channel_projects = channel_projects.clone();

    tokio::select! {
        _ = wait_for_shutdown(&mut shutdown_rx) => {}
        _ = run_live_ws_loop_with_outgoing(
            ws_url,
            ws_token,
            DEFAULT_PING_INTERVAL,
            ws_out_rx,
            move |live| {
                status_ws_live.store(live, Ordering::Relaxed);
                let h = status_handle
                    .lock()
                    .expect("live_handle lock poisoned")
                    .clone();
                let drain_on_start = status_target
                    .lock()
                    .expect("live_target lock poisoned")
                    .drain_on_start;
                if let Some(ref rep) = status_reporter {
                    rep.set_target_ws_live(&status_token_name, live);
                }
                if live {
                    info!(handle = %h, "WebSocket connected (live pings active) — waiting for unread events");
                    if let Some(ref rep) = status_reporter {
                        rep.push_log(format!("[@{h}] connected"));
                    }
                    // Re-announce any active terminal sessions hosted by this runtime after reconnect.
                    for session in status_terminals.list_summaries() {
                        let _ = status_ws_out_tx.send(WsClientMessage::TerminalState {
                            session,
                            active: true,
                        });
                    }
                    // Restore any persisted `terminal_mode: true` sessions that are not yet open
                    // (e.g. after app/runtime restart) so their PTYs re-open and stay visible in the UI.
                    let persisted_terminals =
                        status_sessions.list_terminal_mode_sessions(&status_me_id);
                    if !persisted_terminals.is_empty() {
                        let restore_terminals = Arc::clone(&status_terminals);
                        let restore_sessions = status_sessions.clone();
                        let restore_client = status_client.clone();
                        let restore_ws_out = status_ws_out_tx.clone();
                        let restore_me_id = status_me_id.clone();
                        let restore_handle = h.clone();
                        let restore_target = status_target
                            .lock()
                            .expect("live_target lock poisoned")
                            .clone();
                        let restore_worktrees = status_worktrees.clone();
                        let restore_channel_projects = status_channel_projects.clone();
                        tokio::spawn(async move {
                            let harness = restore_target
                                .agent_type
                                .as_ref()
                                .map(|at| at.as_str().to_string())
                                .unwrap_or_default();
                            for (thread_id, existing_sid, maybe_channel_id) in persisted_terminals {
                                let terminal_id = format!("{restore_me_id}:{thread_id}");
                                if restore_terminals.has_session(&terminal_id) {
                                    continue;
                                }
                                let channel_id = match maybe_channel_id {
                                    Some(cid) => cid,
                                    None => match restore_client.get_thread(&thread_id).await {
                                        Ok(thread) => {
                                            let cid = thread.parent.channel_id;
                                            restore_sessions.set_terminal_mode(
                                                &restore_me_id,
                                                &thread_id,
                                                true,
                                                Some(cid.clone()),
                                            );
                                            cid
                                        }
                                        Err(err) => {
                                            warn!(
                                                handle = %restore_handle,
                                                thread_id = %thread_id,
                                                error = %err,
                                                "Failed to resolve channel for persisted terminal session; skipping restore"
                                            );
                                            continue;
                                        }
                                    },
                                };
                                let (_, resolved_cwd) = resolve_thread_cwd(
                                    &restore_worktrees,
                                    &restore_channel_projects,
                                    &channel_id,
                                    &thread_id,
                                );
                                let cwd = resolved_cwd.to_string_lossy().into_owned();
                                match restore_terminals.open_or_attach(
                                    terminal_id.clone(),
                                    restore_me_id.clone(),
                                    restore_handle.clone(),
                                    channel_id.clone(),
                                    thread_id.clone(),
                                    harness.clone(),
                                    cwd.clone(),
                                    restore_target.model.clone(),
                                    restore_target.effort,
                                    restore_target.args.clone(),
                                    existing_sid,
                                    100,
                                    28,
                                    restore_ws_out.clone(),
                                ) {
                                    Ok((session, _)) => {
                                        info!(
                                            handle = %restore_handle,
                                            terminal_id = %terminal_id,
                                            "Restored persisted terminal_mode session on startup"
                                        );
                                        let _ = restore_ws_out.send(WsClientMessage::TerminalState {
                                            session,
                                            active: true,
                                        });
                                    }
                                    Err(err) => {
                                        warn!(
                                            handle = %restore_handle,
                                            terminal_id = %terminal_id,
                                            error = %err,
                                            "Failed to auto-reopen terminal session on startup; announcing inactive indicator"
                                        );
                                        let _ = restore_ws_out.send(WsClientMessage::TerminalState {
                                            session: relaypod_core::TerminalSessionSummary {
                                                terminal_id,
                                                identity_id: restore_me_id.clone(),
                                                handle: restore_handle.clone(),
                                                channel_id,
                                                thread_id,
                                                harness: harness.clone(),
                                                alive: false,
                                            },
                                            active: true,
                                        });
                                    }
                                }
                            }
                        });
                    }
                    if drain_on_start {
                        let c = status_client.clone();
                        let tx = status_tx.clone();
                        let unread_queue = Arc::clone(&status_unread_queue);
                        tokio::spawn(async move {
                            match c.list_unread().await {
                                Ok(items) => {
                                    let mut queue = unread_queue.lock().expect("unread queue lock poisoned");
                                    for item in items {
                                        if queue.enqueue(&item.id) {
                                            let _ = tx.send(item);
                                        }
                                    }
                                }
                                Err(err) => {
                                    warn!(handle = %h, error = %err, "failed to drain unread queue");
                                }
                            }
                        });
                    }
                } else {
                    status_approvals.cancel_all();
                    warn!(handle = %h, "WebSocket disconnected — reconnecting...");
                    if let Some(ref rep) = status_reporter {
                        rep.push_log(format!("[@{h}] disconnected — reconnecting..."));
                    }
                }
            },
            move |ev| match ev {
                WsEvent::IdentityUpdated(updated) if updated.id == event_me_id => {
                    {
                        let mut guard = event_handle.lock().expect("live_handle lock poisoned");
                        if *guard != updated.handle {
                            info!(
                                old_handle = %*guard,
                                new_handle = %updated.handle,
                                "Watcher identity renamed"
                            );
                            *guard = updated.handle.clone();
                        }
                    }
                    let next_target =
                        apply_server_agent_config(&event_base_target, updated.agent_config.as_ref());
                    let mut tguard = event_target.lock().expect("live_target lock poisoned");
                    let changed = *tguard != next_target;
                    if changed {
                        info!(
                            handle = %updated.handle,
                            runner = ?next_target.runner,
                            agent_type = ?next_target.agent_type,
                            args = ?next_target.args,
                            cooldown_secs = next_target.cooldown_secs,
                            "Reloaded agent config from server (applies to new sessions)"
                        );
                        *tguard = next_target.clone();
                    }
                    if let Some(ref rep) = event_reporter {
                        let (runner_name, harness_name) = format_runner_and_harness(&next_target);
                        rep.update_target_meta(
                            &event_token_name,
                            None,
                            Some(updated.handle.clone()),
                            runner_name,
                            harness_name,
                        );
                        if changed {
                            rep.push_log(format!("[@{}] reloaded agent config", updated.handle));
                        }
                    }
                }
                WsEvent::UnreadCreated(item) if item.identity_id == event_me_id => {
                    let is_new = event_unread_queue
                        .lock()
                        .expect("unread queue lock poisoned")
                        .enqueue(&item.id);
                    if is_new {
                        let h = event_handle
                            .lock()
                            .expect("live_handle lock poisoned")
                            .clone();
                        info!(
                            handle = %h,
                            unread_id = %item.id,
                            channel = %item.channel_name,
                            author = %item.author_handle,
                            "New unread item received"
                        );
                        let _ = event_tx.send(item);
                    }
                }
                WsEvent::UnreadAcked { unread_id, identity_id } if identity_id == event_me_id => {
                    event_unread_queue
                        .lock()
                        .expect("unread queue lock poisoned")
                        .acknowledge(unread_id);
                }
                WsEvent::ApprovalResolved {
                    request_id,
                    identity_id,
                    decision,
                    ..
                } if identity_id == event_me_id => {
                    event_approvals.resolve(&request_id, decision);
                }
                WsEvent::TerminalOpenRequested {
                    terminal_id,
                    channel_id,
                    thread_id,
                    subscriber_id,
                    cols,
                    rows,
                } => {
                    let current_handle = event_handle
                        .lock()
                        .expect("live_handle lock poisoned")
                        .clone();
                    let current_target = event_target
                        .lock()
                        .expect("live_target lock poisoned")
                        .clone();
                    let harness = current_target
                        .agent_type
                        .as_ref()
                        .map(|at| at.as_str().to_string())
                        .unwrap_or_default();
                    let (_, resolved_cwd) = resolve_thread_cwd(
                        &event_worktrees,
                        &event_channel_projects,
                        &channel_id,
                        &thread_id,
                    );
                    let cwd = resolved_cwd.to_string_lossy().into_owned();
                    let existing_sid = event_sessions
                        .get(&event_me_id, &thread_id)
                        .filter(|s| !s.trim().is_empty());

                    match event_terminals.open_or_attach(
                        terminal_id.clone(),
                        event_me_id.clone(),
                        current_handle,
                        channel_id.clone(),
                        thread_id.clone(),
                        harness,
                        cwd,
                        current_target.model.clone(),
                        current_target.effort,
                        current_target.args.clone(),
                        existing_sid,
                        cols,
                        rows,
                        event_ws_out_tx.clone(),
                    ) {
                        Ok((session, maybe_buf)) => {
                            event_sessions.set_terminal_mode(
                                &event_me_id,
                                &thread_id,
                                true,
                                Some(channel_id),
                            );
                            let _ = event_ws_out_tx.send(WsClientMessage::TerminalState {
                                session,
                                active: true,
                            });
                            if let Some(data_base64) = maybe_buf {
                                let _ = event_ws_out_tx.send(
                                    WsClientMessage::TerminalBufferSnapshot {
                                        terminal_id,
                                        subscriber_id,
                                        data_base64,
                                    },
                                );
                            }
                        }
                        Err(err) => {
                            let _ = event_ws_out_tx.send(WsClientMessage::TerminalError {
                                terminal_id,
                                subscriber_id: Some(subscriber_id),
                                message: err,
                            });
                        }
                    }
                }
                WsEvent::TerminalAttachRequested {
                    terminal_id,
                    subscriber_id,
                } => {
                    if let Ok(data_base64) = event_terminals.read_buffer_base64(&terminal_id) {
                        let _ = event_ws_out_tx.send(WsClientMessage::TerminalBufferSnapshot {
                            terminal_id,
                            subscriber_id,
                            data_base64,
                        });
                    }
                }
                WsEvent::TerminalInput {
                    terminal_id,
                    data_base64,
                } => {
                    let _ = event_terminals.write_input_base64(&terminal_id, &data_base64);
                }
                WsEvent::TerminalResize {
                    terminal_id,
                    cols,
                    rows,
                } => {
                    let _ = event_terminals.resize(&terminal_id, cols, rows);
                }
                WsEvent::TerminalSwitchToChatRequested { terminal_id } => {
                    let terminals_clone = Arc::clone(&event_terminals);
                    let sessions_clone = event_sessions.clone();
                    let client_clone = event_client.clone();
                    let ws_out_clone = event_ws_out_tx.clone();
                    let me_id_clone = event_me_id.clone();
                    tokio::spawn(async move {
                        let Ok((meta, spawned_at)) =
                            terminals_clone.take_for_switch_to_chat(&terminal_id)
                        else {
                            return;
                        };
                        let resolved_s2 = meta.terminal_session_id.clone().or_else(|| {
                            if meta.summary.harness.eq_ignore_ascii_case("codex") {
                                discover_newest_codex_session_id(
                                    spawned_at,
                                    meta.source_session_id.as_deref(),
                                )
                            } else {
                                None
                            }
                        });

                        let summary_text = if let Some(ref s2) = resolved_s2 {
                            match fork_terminal_session_to_chat(
                                &meta.summary.harness,
                                s2,
                                &meta.cwd,
                                meta.model.as_deref(),
                            )
                            .await
                            {
                                Ok(res) => {
                                    if !res.new_session_id.is_empty() {
                                        sessions_clone.set(
                                            &me_id_clone,
                                            &meta.summary.thread_id,
                                            res.new_session_id,
                                        );
                                    }
                                    res.summary
                                }
                                Err(err) => {
                                    warn!(
                                        terminal_id = %terminal_id,
                                        error = %err,
                                        "Failed to fork terminal session back to chat; falling back to plain handoff"
                                    );
                                    sessions_clone.set(
                                        &me_id_clone,
                                        &meta.summary.thread_id,
                                        s2.clone(),
                                    );
                                    "Switched session back from terminal to chat mode.".to_string()
                                }
                            }
                        } else {
                            "Switched session back from terminal to chat mode.".to_string()
                        };

                        sessions_clone.set_terminal_mode(
                            &me_id_clone,
                            &meta.summary.thread_id,
                            false,
                            None,
                        );

                        let body = format!("*[Terminal → Chat summary]*\n\n{summary_text}");
                        if let Err(err) = client_clone
                            .post_message(
                                &meta.summary.channel_id,
                                body,
                                Some(meta.summary.thread_id.clone()),
                            )
                            .await
                        {
                            warn!(error = %err, "Failed to post terminal delta summary");
                        }

                        let _ = ws_out_clone.send(WsClientMessage::TerminalState {
                            session: meta.summary,
                            active: false,
                        });
                    });
                }
                _ => {}
            },
        ) => {}
    }

    terminal_manager.kill_all();
    approvals.cancel_all();
    Ok(())
}

const CIRCUIT_BREAKER_MARKER: &str = "Paused automatic agent collaboration";

/// Analyze a thread up to and including `current_message_id`:
/// - `consecutive_agent_turns`: count of trailing consecutive agent-authored messages
///   (resetting whenever a human posts in the thread).
/// - `last_human`: handle of the most recent human author in the thread (if any).
/// - `already_paused`: whether the latest message in the thread is already a circuit-breaker notice.
pub(crate) fn analyze_agent_turns(
    thread: &relaypod_core::ThreadView,
    current_message_id: &str,
) -> (usize, Option<String>, bool) {
    let mut msgs: Vec<&relaypod_core::Message> = Vec::with_capacity(1 + thread.replies.len());
    msgs.push(&thread.parent);
    msgs.extend(thread.replies.iter());

    let already_paused = msgs
        .last()
        .map(|m| m.body.contains(CIRCUIT_BREAKER_MARKER))
        .unwrap_or(false);

    let cutoff = msgs
        .iter()
        .position(|m| m.id == current_message_id)
        .map(|idx| idx + 1)
        .unwrap_or(msgs.len());
    let relevant = &msgs[..cutoff];

    let mut consecutive_agent_turns = 0usize;
    for msg in relevant.iter().rev() {
        if msg.author_kind == relaypod_core::IdentityKind::Agent {
            consecutive_agent_turns += 1;
        } else {
            break;
        }
    }

    let last_human = relevant
        .iter()
        .rev()
        .find(|m| m.author_kind == relaypod_core::IdentityKind::Human)
        .map(|m| m.author_handle.clone());

    (consecutive_agent_turns, last_human, already_paused)
}

struct DispatchEnv<'a> {
    adapter: &'a dyn WatcherAdapter,
    client: &'a RelayPodClient,
    target: &'a ResolvedTarget,
    identity_id: &'a str,
    sessions: &'a SessionStore,
    ws_out_tx: &'a mpsc::UnboundedSender<WsClientMessage>,
    approvals: Option<&'a ApprovalBroker>,
    on_activity_change: &'a (dyn Fn(ActivityState) + Send + Sync),
}

enum DispatchStatus {
    Succeeded,
    Blocked,
    Failed(Option<String>),
    CircuitBreakerPaused,
    Cancelled,
}

async fn dispatch_unread_item(
    env: &DispatchEnv<'_>,
    handle: &str,
    item: &UnreadItem,
) -> DispatchStatus {
    let adapter = env.adapter;
    let client = env.client;
    let target = env.target;
    let identity_id = env.identity_id;
    let sessions = env.sessions;
    let ws_out_tx = env.ws_out_tx;
    let thread_id = item
        .parent_id
        .clone()
        .unwrap_or_else(|| item.message_id.clone());

    if let Some(limit) = target.max_consecutive_agent_turns {
        if item.parent_id.is_some() {
            match client.get_thread(&thread_id).await {
                Ok(thread) => {
                    let (turns, last_human, already_paused) =
                        analyze_agent_turns(&thread, &item.message_id);
                    if turns >= limit {
                        warn!(
                            handle = %handle,
                            thread_id = %thread_id,
                            unread_id = %item.id,
                            consecutive_agent_turns = turns,
                            limit = limit,
                            "Circuit breaker tripped: pausing automatic agent dispatch in thread"
                        );
                        if !already_paused {
                            let notice = match last_human {
                                Some(ref human) => format!(
                                    "@{human} {CIRCUIT_BREAKER_MARKER} after {turns} consecutive agent turns in this thread (limit: {limit}). Mention an agent to continue."
                                ),
                                None => format!(
                                    "{CIRCUIT_BREAKER_MARKER} after {turns} consecutive agent turns in this thread (limit: {limit}). Mention an agent to continue."
                                ),
                            };
                            if let Err(err) = client
                                .post_message(&item.channel_id, notice, Some(thread_id.clone()))
                                .await
                            {
                                warn!(
                                    handle = %handle,
                                    thread_id = %thread_id,
                                    error = %err,
                                    "Failed to post circuit-breaker pause notice"
                                );
                            }
                        }
                        if let Err(err) = client.ack_unread(&item.id).await {
                            warn!(
                                handle = %handle,
                                unread_id = %item.id,
                                error = %err,
                                "Failed to ack unread item after circuit breaker tripped"
                            );
                        }
                        return DispatchStatus::CircuitBreakerPaused;
                    }
                }
                Err(err) => {
                    warn!(
                        handle = %handle,
                        thread_id = %thread_id,
                        error = %err,
                        "Failed to inspect thread for circuit breaker; proceeding with dispatch"
                    );
                }
            }
        }
    }

    let _ = ws_out_tx.send(WsClientMessage::Activity {
        channel_id: item.channel_id.clone(),
        thread_id: Some(thread_id.clone()),
        active: true,
        state: ActivityState::Working,
        pane_id: None,
        detail: None,
        progress: None,
    });

    let progress_aware = adapter.progress_aware(target);
    let last_activity_state = Mutex::new(ActivityState::Working);
    let on_activity = |update: ActivityUpdate| {
        let (detail, progress) = if update.state == ActivityState::Working && !progress_aware {
            (None, None)
        } else {
            (update.detail, update.progress)
        };
        let _ = ws_out_tx.send(WsClientMessage::Activity {
            channel_id: item.channel_id.clone(),
            thread_id: Some(thread_id.clone()),
            active: true,
            state: update.state,
            pane_id: update.pane_id,
            detail,
            progress,
        });
        let mut prev = last_activity_state
            .lock()
            .expect("activity state lock poisoned");
        if *prev != update.state {
            *prev = update.state;
            (env.on_activity_change)(update.state);
        }
    };

    let ctx = DispatchContext {
        client,
        target,
        identity_id,
        handle,
        item,
        thread_id: &thread_id,
        sessions,
        on_activity: &on_activity,
        approvals: env.approvals,
    };

    let outcome = adapter.dispatch(ctx).await;

    let _ = ws_out_tx.send(WsClientMessage::Activity {
        channel_id: item.channel_id.clone(),
        thread_id: Some(thread_id.clone()),
        active: false,
        state: ActivityState::Working,
        pane_id: None,
        detail: None,
        progress: None,
    });

    if outcome.succeeded {
        info!(
            handle = %handle,
            adapter = %adapter.name(),
            unread_id = %item.id,
            "Watcher dispatch succeeded"
        );
        if target.auto_ack && outcome.allow_auto_ack {
            match client.ack_unread(&item.id).await {
                Ok(()) => {
                    info!(handle = %handle, unread_id = %item.id, "Auto-acked unread item")
                }
                Err(err) => warn!(
                    handle = %handle,
                    unread_id = %item.id,
                    error = %err,
                    "Auto-ack failed (item may already be acked by the agent)"
                ),
            }
        }
        if outcome.allow_auto_ack {
            DispatchStatus::Succeeded
        } else {
            DispatchStatus::Blocked
        }
    } else {
        DispatchStatus::Failed(outcome.detail)
    }
}

pub(crate) fn common_env_pairs(
    target: &ResolvedTarget,
    handle: &str,
    item: &UnreadItem,
    thread_id: &str,
    existing_session: Option<&str>,
) -> Vec<(String, String)> {
    let mut pairs = vec![
        ("RELAYPOD_URL".into(), target.url.clone()),
        ("RELAYPOD_TOKEN".into(), target.token.clone()),
        ("RELAYPOD_HANDLE".into(), handle.to_string()),
        ("RELAYPOD_UNREAD_ID".into(), item.id.clone()),
        ("RELAYPOD_MESSAGE_ID".into(), item.message_id.clone()),
        ("RELAYPOD_THREAD_ID".into(), thread_id.to_string()),
        ("RELAYPOD_CHANNEL_ID".into(), item.channel_id.clone()),
        ("RELAYPOD_CHANNEL".into(), item.channel_name.clone()),
        ("RELAYPOD_AUTHOR".into(), item.author_handle.clone()),
        ("RELAYPOD_REASON".into(), item.reason.to_string()),
        ("RELAYPOD_BODY".into(), item.body.clone()),
    ];
    if let Some(sid) = existing_session {
        pairs.push(("RELAYPOD_SESSION_ID".into(), sid.to_string()));
    }
    for (k, v) in &target.env {
        pairs.push((k.clone(), v.clone()));
    }
    pairs
}

pub(crate) fn apply_common_env(
    cmd: &mut Command,
    target: &ResolvedTarget,
    handle: &str,
    item: &UnreadItem,
    thread_id: &str,
    existing_session: Option<&str>,
) {
    if let Some(ref cwd) = target.cwd {
        cmd.current_dir(cwd);
    }
    if let Some(path) = resolved_subprocess_path() {
        cmd.env("PATH", path);
    }
    for (k, v) in common_env_pairs(target, handle, item, thread_id, existing_session) {
        cmd.env(k, v);
    }
}

/// Checks whether the server currently has non-empty shared instructions configured
/// (via `server.yaml` `instructions_file`).
pub(crate) async fn server_has_instructions(client: &RelayPodClient) -> bool {
    match client.get_instructions().await {
        Ok(resp) => resp
            .instructions
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty()),
        Err(err) => {
            warn!(
                error = %err,
                "Failed to check server instructions; continuing without server instructions directive"
            );
            false
        }
    }
}

/// Builds the single-line, `@`-free turn-1 instructions directive.
///
/// Server instructions (from `server.yaml` `instructions_file`) are fetched via RelayPod MCP
/// `get_instructions`. Per-agent `instructions_file` is additive and read after server instructions.
pub(crate) fn format_turn1_instructions_directive(
    has_server_instructions: bool,
    agent_instructions_file: Option<&std::path::Path>,
) -> String {
    let agent_path = agent_instructions_file
        .map(|p| {
            p.display()
                .to_string()
                .replace(['\r', '\n'], " ")
                .replace('@', "")
                .trim()
                .to_string()
        })
        .filter(|p| !p.is_empty());

    match (has_server_instructions, agent_path) {
        (true, Some(path)) => format!(
            "First call RelayPod MCP get_instructions to read the server team instructions, then also read your agent instructions file at {path} (both apply additively). "
        ),
        (true, None) => {
            "First call RelayPod MCP get_instructions to read the server team instructions. "
                .to_string()
        }
        (false, Some(path)) => format!("First read your instructions file at {path}. "),
        (false, None) => String::new(),
    }
}

pub(crate) async fn build_agent_prompt_with_context(
    ctx: &DispatchContext<'_>,
    is_resume: bool,
) -> String {
    build_agent_prompt_with_fetchers(
        ctx.target,
        ctx.handle,
        ctx.item,
        ctx.thread_id,
        is_resume,
        || ctx.client.list_channels_including_archived(),
        || ctx.client.get_thread(ctx.thread_id),
        || async { server_has_instructions(ctx.client).await },
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn build_agent_prompt_with_fetchers<FC, FCFut, FT, FTFut, FI, FIFut>(
    target: &ResolvedTarget,
    handle: &str,
    item: &UnreadItem,
    thread_id: &str,
    is_resume: bool,
    fetch_channels: FC,
    fetch_thread: FT,
    fetch_has_server_instructions: FI,
) -> String
where
    FC: FnOnce() -> FCFut,
    FCFut: std::future::Future<Output = Result<Vec<Channel>>>,
    FT: FnOnce() -> FTFut,
    FTFut: std::future::Future<Output = Result<relaypod_core::ThreadView>>,
    FI: FnOnce() -> FIFut,
    FIFut: std::future::Future<Output = bool>,
{
    let needs_channel = !is_resume;
    let needs_prior_thread = !is_resume && item.parent_id.is_some();
    let needs_server_instructions = !is_resume;

    let resolve_channel = |res: Result<Vec<Channel>>| match res {
        Ok(channels) => channels.into_iter().find(|ch| ch.id == item.channel_id),
        Err(err) => {
            warn!(
                handle = %handle,
                channel_id = %item.channel_id,
                error = %err,
                "Failed to fetch channel context for new session; continuing without channel description"
            );
            None
        }
    };
    let resolve_thread = |res: Result<relaypod_core::ThreadView>| match res {
        Ok(thread) => format_prior_thread_context(&thread, &item.message_id),
        Err(err) => {
            warn!(
                handle = %handle,
                thread_id = %thread_id,
                error = %err,
                "Failed to fetch prior thread context for new session; continuing with single message"
            );
            None
        }
    };

    let ch_fut = async {
        if needs_channel {
            resolve_channel(fetch_channels().await)
        } else {
            None
        }
    };
    let th_fut = async {
        if needs_prior_thread {
            resolve_thread(fetch_thread().await)
        } else {
            None
        }
    };
    let instr_fut = async {
        if needs_server_instructions {
            fetch_has_server_instructions().await
        } else {
            false
        }
    };

    let (channel_info, prior_thread, has_server_instructions) =
        tokio::join!(ch_fut, th_fut, instr_fut);

    build_agent_prompt(
        target,
        handle,
        item,
        thread_id,
        is_resume,
        channel_info.as_ref(),
        prior_thread.as_deref(),
        has_server_instructions,
    )
}

pub(crate) fn format_channel_context(item: &UnreadItem, channel: Option<&Channel>) -> String {
    let channel_name = channel
        .map(|ch| ch.name.as_str())
        .unwrap_or(item.channel_name.as_str());
    let description = channel
        .map(|ch| ch.description.trim())
        .filter(|desc| !desc.is_empty());

    match description {
        Some(desc) => format!("Channel: #{channel_name}\nChannel description: {desc}"),
        None => format!("Channel: #{channel_name}"),
    }
}

pub(crate) fn format_prior_thread_context(
    thread: &relaypod_core::ThreadView,
    current_message_id: &str,
) -> Option<String> {
    if thread.parent.id == current_message_id {
        return None;
    }
    let mut lines = vec![format!(
        "@{} (thread root): {}",
        thread.parent.author_handle, thread.parent.body
    )];
    for reply in &thread.replies {
        if reply.id == current_message_id {
            break;
        }
        lines.push(format!("@{}: {}", reply.author_handle, reply.body));
    }
    Some(lines.join("\n\n"))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_agent_prompt(
    target: &ResolvedTarget,
    handle: &str,
    item: &UnreadItem,
    thread_id: &str,
    is_resume: bool,
    channel_info: Option<&Channel>,
    prior_thread_context: Option<&str>,
    has_server_instructions: bool,
) -> String {
    let channel_name = channel_info
        .map(|ch| ch.name.as_str())
        .unwrap_or(item.channel_name.as_str());
    let channel_description = channel_info.map(|ch| ch.description.trim()).unwrap_or("");

    let reply = format_reply_instructions(channel_name, thread_id, &item.id);
    let mention_guidance = "Other agents only wake up when explicitly @mentioned by their exact @handle. If asked to talk to, involve, or check on another person or agent by name (even without `@` or possibly misspelled), call RelayPod MCP `list_identities` to find the closest matching `@handle` and check their `online`/`busy` status, then `@mention` that exact handle in your message (and note if they are offline).";
    let base = if is_resume {
        format!(
            "Follow-up reply for @{} in RelayPod channel #{} (thread {}, unread {}) from @{}:\n\n{}\n\n{reply} Use RelayPod MCP tools. {mention_guidance}",
            handle, channel_name, thread_id, item.id, item.author_handle, item.body
        )
    } else {
        let channel_context = format_channel_context(item, channel_info);
        if let Some(history) = prior_thread_context {
            format!(
                "You are @{}.\n\n{}\n\nPrior messages in RelayPod channel #{} (thread {}):\n\n{}\n\n---\n\nLatest message (unread {}) from @{}:\n\n{}\n\n{reply} Use RelayPod MCP tools. {mention_guidance} Omit agent @mentions when no further agent action is needed.",
                handle, channel_context, channel_name, thread_id, history, item.id, item.author_handle, item.body
            )
        } else {
            format!(
                "You are @{}.\n\n{}\n\nNew RelayPod message in #{} (thread {}, unread {}) from @{}:\n\n{}\n\nIf you need prior context, call RelayPod MCP `read_thread` on `{thread_id}`. {reply} Use RelayPod MCP tools. {mention_guidance} Omit agent @mentions when no further agent action is needed.",
                handle, channel_context, channel_name, thread_id, item.id, item.author_handle, item.body
            )
        }
    };

    if !is_resume {
        let mut sections = Vec::new();
        let directive = format_turn1_instructions_directive(
            has_server_instructions,
            target.instructions_file.as_deref(),
        );
        if !directive.is_empty() {
            sections.push(directive.trim_end().to_string());
        }
        if let Some(custom) = target
            .prompt
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let rendered = render_exec_template(
                custom,
                handle,
                item,
                thread_id,
                channel_name,
                channel_description,
            );
            sections.push(format!(
                "Custom agent instructions (additive to team norms and agent-instructions.md):\n{rendered}"
            ));
        }
        if !sections.is_empty() {
            sections.push(base);
            return sections.join("\n\n");
        }
    }

    base
}

fn format_reply_instructions(channel: &str, thread_id: &str, unread_id: &str) -> String {
    format!(
        "Reply in-thread using RelayPod MCP post_message (channel=\"{channel}\", parent_id=\"{thread_id}\"). Include ack_unread_id=\"{unread_id}\" on the reply that handles this message. A successful post with that ID acknowledges the item. Omit the ID from progress updates. Ask for clarification or other user input in-thread via post_message, and include the ID when handing the next step to the requester."
    )
}

pub(crate) fn split_shell_words(s: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut chars = s.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            '\\' if in_double => {
                if let Some(next) = chars.next() {
                    cur.push(next);
                }
            }
            c if c.is_whitespace() && !in_single && !in_double => {
                if !cur.is_empty() {
                    words.push(std::mem::take(&mut cur));
                }
            }
            other => cur.push(other),
        }
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    words
}

pub(crate) fn shell_escape_posix(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Renders a template for `sh -c` execution, POSIX single-quote escaping all substituted fields
/// to prevent shell command injection via message bodies or metadata.
pub(crate) fn render_shell_exec_template(
    template: &str,
    handle: &str,
    item: &UnreadItem,
    thread_id: &str,
) -> String {
    template
        .replace("{{handle}}", &shell_escape_posix(handle))
        .replace("{{unread_id}}", &shell_escape_posix(&item.id))
        .replace("{{message_id}}", &shell_escape_posix(&item.message_id))
        .replace("{{thread_id}}", &shell_escape_posix(thread_id))
        .replace("{{channel_id}}", &shell_escape_posix(&item.channel_id))
        .replace("{{channel}}", &shell_escape_posix(&item.channel_name))
        .replace("{{author}}", &shell_escape_posix(&item.author_handle))
        .replace("{{reason}}", &shell_escape_posix(&item.reason.to_string()))
        .replace("{{body}}", &shell_escape_posix(&item.body))
}

pub(crate) fn render_exec_template(
    template: &str,
    handle: &str,
    item: &UnreadItem,
    thread_id: &str,
    channel_name: &str,
    channel_description: &str,
) -> String {
    template
        .replace("{{handle}}", handle)
        .replace("{{unread_id}}", &item.id)
        .replace("{{message_id}}", &item.message_id)
        .replace("{{thread_id}}", thread_id)
        .replace("{{channel_id}}", &item.channel_id)
        .replace("{{channel}}", channel_name)
        .replace("{{channel_description}}", channel_description)
        .replace("{{author}}", &item.author_handle)
        .replace("{{reason}}", &item.reason.to_string())
        .replace("{{body}}", &item.body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watcher_skips_acked_items_and_deduplicates_dispatches() {
        let mut queue = UnreadDispatchQueue::default();
        assert!(queue.enqueue("queued"));
        queue.acknowledge("queued".into());
        assert!(!queue.take("queued"));

        queue.acknowledge("stale-drain".into());
        assert!(!queue.enqueue("stale-drain"));

        assert!(queue.enqueue("other"));
        assert!(!queue.enqueue("other"));
        assert!(queue.take("other"));
        assert!(!queue.take("other"));
    }

    #[tokio::test]
    async fn watcher_skips_queued_ack_missed_during_disconnect() {
        let store = relaypod_core::Store::open_in_memory().unwrap();
        let human = store.bootstrap("alice").unwrap().unwrap();
        let agent = store
            .create_identity(relaypod_core::CreateIdentityRequest {
                handle: "bot".into(),
                kind: relaypod_core::IdentityKind::Agent,
                owner_id: Some(human.identity.id.clone()),
                agent_config: None,
            })
            .unwrap();
        let identity_id = &agent.identity.id;
        let post = |body| {
            store
                .post_message("general", &human.identity, body, None)
                .unwrap()
        };
        let running = post("@bot first task").created_unread.remove(0).id;
        let queued = post("@bot second task");
        let queued_id = &queued.created_unread[0].id;

        let queue = Mutex::new(UnreadDispatchQueue::default());
        let (tx, mut rx) = mpsc::unbounded_channel();
        let enqueue = |id: &str| {
            if queue.lock().unwrap().enqueue(id) {
                tx.send(id.to_owned()).unwrap();
            }
        };
        let take_pending = async |id: &str| {
            take_pending_unread(&queue, id, || async {
                Ok(!store
                    .list_unread_matching(identity_id, Some(id))?
                    .is_empty())
            })
            .await
        };

        enqueue(&running);
        enqueue(queued_id);
        let active = rx.try_recv().unwrap();
        assert_eq!(active, running);
        assert!(take_pending(&active).await);

        // The connection drops while the first dispatch is active. The reply
        // acknowledges the queued item without delivering its WebSocket event.
        store
            .post_message_with_ack(
                "general",
                &agent.identity,
                "Handled from another session",
                Some(queued.message.id),
                Some(queued_id),
            )
            .unwrap();
        let new_id = post("@bot third task").created_unread.remove(0).id;

        // Reconnect and drain. The stale item is still in the local channel.
        for item in store.list_unread(identity_id).unwrap() {
            enqueue(&item.id);
        }
        let stale = rx.try_recv().unwrap();
        assert_eq!(&stale, queued_id);
        assert!(queue.lock().unwrap().is_queued(&stale));

        // The first dispatch finishes and frees the worker for the next item.
        assert!(!take_pending(&stale).await);
        let new_item = rx.try_recv().unwrap();
        assert_eq!(new_item, new_id);
        assert!(take_pending(&new_item).await);
        assert!(rx.try_recv().is_err());
    }

    #[tokio::test]
    async fn watcher_honors_ack_received_during_pending_check() {
        let queue = Mutex::new(UnreadDispatchQueue::default());
        let unread_id = "queued";
        assert!(queue.lock().unwrap().enqueue(unread_id));
        assert!(
            !take_pending_unread(&queue, unread_id, || async {
                queue.lock().unwrap().acknowledge(unread_id.into());
                Ok(true)
            })
            .await
        );
    }

    #[test]
    fn session_store_persists_last_message_id_and_loads_legacy_entries() {
        let dir =
            std::env::temp_dir().join(format!("relaypod-session-watermark-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sessions.json");

        // Pre-populate with legacy string-only format.
        std::fs::write(&path, r#"{"id1:t1": "sess-1"}"#).unwrap();

        let store = SessionStore::load_from(path.clone());
        assert_eq!(store.get("id1", "t1").as_deref(), Some("sess-1"));
        assert_eq!(store.get_last_message_id("id1", "t1"), None);

        store.set_last_message_id("id1", "t1", "m2".into());
        assert_eq!(store.get("id1", "t1").as_deref(), Some("sess-1"));
        assert_eq!(
            store.get_last_message_id("id1", "t1").as_deref(),
            Some("m2")
        );

        // Reload from disk and verify both session ID and watermark persisted.
        let reloaded = SessionStore::load_from(path.clone());
        assert_eq!(reloaded.get("id1", "t1").as_deref(), Some("sess-1"));
        assert_eq!(
            reloaded.get_last_message_id("id1", "t1").as_deref(),
            Some("m2")
        );

        // Starting a fresh session clears the old watermark.
        reloaded.set("id1", "t1", "sess-2".into());
        assert_eq!(reloaded.get("id1", "t1").as_deref(), Some("sess-2"));
        assert_eq!(reloaded.get_last_message_id("id1", "t1"), None);

        // Persisting terminal_mode stores channel_id and lists active terminal_mode sessions.
        reloaded.set_terminal_mode("id1", "t1", true, Some("ch1".into()));
        let persisted_again = SessionStore::load_from(path.clone());
        assert!(persisted_again.is_terminal_mode("id1", "t1"));
        assert_eq!(
            persisted_again.list_terminal_mode_sessions("id1"),
            vec![("t1".into(), Some("sess-2".into()), Some("ch1".into()))]
        );
        persisted_again.set_terminal_mode("id1", "t1", false, None);
        assert!(!persisted_again.is_terminal_mode("id1", "t1"));
        assert!(persisted_again
            .list_terminal_mode_sessions("id1")
            .is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn splits_shell_words_with_quotes() {
        assert_eq!(
            split_shell_words(r#"--full-auto -m "gpt-5" --skip-git-repo-check"#),
            vec!["--full-auto", "-m", "gpt-5", "--skip-git-repo-check"]
        );
    }

    #[test]
    fn shell_exec_template_escapes_untrusted_body() {
        let item = UnreadItem {
            id: "u1".into(),
            identity_id: "a1".into(),
            message_id: "m1".into(),
            channel_id: "c1".into(),
            channel_name: "general".into(),
            parent_id: None,
            author_handle: "alice".into(),
            body: "hi'; rm -rf / #".into(),
            reason: relaypod_core::UnreadReason::Mention,
            acked_at: None,
            created_at: 0,
        };
        let rendered = render_shell_exec_template("echo {{body}}", "codex", &item, "m1");
        assert_eq!(rendered, "echo 'hi'\\''; rm -rf / #'");
    }

    #[test]
    fn session_store_orders_by_lru_and_removes() {
        let tmp = std::env::temp_dir().join(format!(
            "relaypod-sessions-lru-test-{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&tmp);
        let store = SessionStore::load_from(tmp.clone());

        store.set("codex", "t1", "sess-1".into());
        store.set("codex", "t2", "sess-2".into());
        store.set("codex", "t3", "sess-3".into());
        // Touch t1 so t2 becomes the oldest (LRU)
        store.touch("codex", "t1");

        let order: Vec<String> = store
            .list_for_handle_lru("codex")
            .into_iter()
            .map(|(tid, _)| tid)
            .collect();
        assert_eq!(order, vec!["t2", "t3", "t1"]);

        store.remove("codex", "t2");
        assert!(store.get("codex", "t2").is_none());
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn formats_prior_thread_context_up_to_current_message() {
        let mk_msg =
            |id: &str, author: &str, body: &str, parent: Option<&str>| relaypod_core::Message {
                id: id.into(),
                channel_id: "c1".into(),
                parent_id: parent.map(ToString::to_string),
                author_id: author.into(),
                author_handle: author.into(),
                author_kind: relaypod_core::IdentityKind::Human,
                body: body.into(),
                created_at: 0,
                reply_count: 0,
            };
        let thread = relaypod_core::ThreadView {
            parent: mk_msg("m1", "alice", "Let's fix issue #4", None),
            replies: vec![
                mk_msg("m2", "codex-local", "Working on it", Some("m1")),
                mk_msg("m3", "alice", "@claude can you review?", Some("m1")),
            ],
        };

        let ctx = format_prior_thread_context(&thread, "m3").expect("should have prior history");
        assert!(ctx.contains("@alice (thread root): Let's fix issue #4"));
        assert!(ctx.contains("@codex-local: Working on it"));
        assert!(!ctx.contains("@claude can you review?"));

        // Top-level message itself has no prior context
        assert_eq!(format_prior_thread_context(&thread, "m1"), None);
    }

    #[test]
    fn analyzes_consecutive_agent_turns_and_human_resets() {
        let mk_msg = |id: &str, author: &str, kind: relaypod_core::IdentityKind, body: &str| {
            relaypod_core::Message {
                id: id.into(),
                channel_id: "c1".into(),
                parent_id: if id == "m1" { None } else { Some("m1".into()) },
                author_id: author.into(),
                author_handle: author.into(),
                author_kind: kind,
                body: body.into(),
                created_at: 0,
                reply_count: 0,
            }
        };
        let thread = relaypod_core::ThreadView {
            parent: mk_msg("m1", "alice", relaypod_core::IdentityKind::Human, "go"),
            replies: vec![
                mk_msg("m2", "agy", relaypod_core::IdentityKind::Agent, "opened PR"),
                mk_msg("m3", "codex", relaypod_core::IdentityKind::Agent, "nit 1"),
                mk_msg("m4", "agy", relaypod_core::IdentityKind::Agent, "fixed 1"),
                mk_msg(
                    "m5",
                    "alice",
                    relaypod_core::IdentityKind::Human,
                    "keep going",
                ),
                mk_msg("m6", "codex", relaypod_core::IdentityKind::Agent, "nit 2"),
                mk_msg("m7", "agy", relaypod_core::IdentityKind::Agent, "fixed 2"),
            ],
        };

        // At m4: 3 consecutive agent turns since m1
        assert_eq!(
            analyze_agent_turns(&thread, "m4"),
            (3, Some("alice".into()), false)
        );
        // At m5 (human): resets to 0
        assert_eq!(
            analyze_agent_turns(&thread, "m5"),
            (0, Some("alice".into()), false)
        );
        // At m7: 2 consecutive agent turns since m5
        assert_eq!(
            analyze_agent_turns(&thread, "m7"),
            (2, Some("alice".into()), false)
        );

        let mut paused_thread = thread;
        paused_thread.replies.push(mk_msg(
            "m8",
            "codex",
            relaypod_core::IdentityKind::Agent,
            "@alice Paused automatic agent collaboration after 6 consecutive agent turns",
        ));
        let (_, _, already_paused) = analyze_agent_turns(&paused_thread, "m7");
        assert!(already_paused);
    }

    fn sample_target(prompt: Option<&str>) -> ResolvedTarget {
        ResolvedTarget {
            label: "codex".into(),
            runner: RunnerKind::Exec,
            agent_type: Some(AgentType::Codex),
            model: None,
            effort: None,
            permission_level: None,
            url: "http://127.0.0.1:8787".into(),
            token: "rp_test".into(),
            exec: String::new(),
            args: None,
            prompt: prompt.map(ToString::to_string),
            instructions_file: None,
            cwd: None,
            global_max_sessions: None,
            max_sessions: None,
            max_consecutive_agent_turns: None,
            auto_ack: false,
            drain_on_start: true,
            cooldown_secs: 0,
            env: BTreeMap::new(),
        }
    }

    fn sample_unread_item(parent_id: Option<&str>) -> UnreadItem {
        UnreadItem {
            id: "u1".into(),
            identity_id: "a1".into(),
            message_id: "m2".into(),
            channel_id: "c1".into(),
            channel_name: "backend".into(),
            parent_id: parent_id.map(ToString::to_string),
            author_handle: "alice".into(),
            body: "@codex please review the auth flow".into(),
            reason: relaypod_core::UnreadReason::Mention,
            acked_at: None,
            created_at: 0,
        }
    }

    fn sample_channel(name: &str, description: &str) -> Channel {
        Channel {
            id: "c1".into(),
            name: name.into(),
            description: description.into(),
            created_at: 0,
            created_by: Some("h1".into()),
            archived: false,
            archived_at: None,
        }
    }

    #[test]
    fn new_session_prompt_includes_channel_name_and_description() {
        let target = sample_target(None);
        let item = sample_unread_item(None);
        let channel = sample_channel("backend", "  API & auth service (repo: ~/projects/api)  ");

        let prompt = build_agent_prompt(
            &target,
            "codex",
            &item,
            "m2",
            false,
            Some(&channel),
            None,
            false,
        );
        assert!(prompt.contains(
            "Channel: #backend\nChannel description: API & auth service (repo: ~/projects/api)"
        ));
        assert!(
            prompt.contains("New RelayPod message in #backend (thread m2, unread u1) from @alice:")
        );
        assert!(prompt.contains("@codex please review the auth flow"));

        let prompt_with_history = build_agent_prompt(
            &target,
            "codex",
            &item,
            "m1",
            false,
            Some(&channel),
            Some("@alice (thread root): Let's audit auth"),
            false,
        );
        assert!(prompt_with_history.contains(
            "Channel: #backend\nChannel description: API & auth service (repo: ~/projects/api)"
        ));
        assert!(prompt_with_history
            .contains("Prior messages in RelayPod channel #backend (thread m1):"));
        assert!(prompt_with_history.contains("@alice (thread root): Let's audit auth"));
        assert!(prompt_with_history.contains("Latest message (unread u1) from @alice:"));
        assert!(prompt_with_history.contains("Include ack_unread_id=\"u1\""));
        assert!(prompt.contains("list_identities"));
        assert!(prompt_with_history.contains("list_identities"));
    }

    #[test]
    fn new_session_prompt_layers_server_and_agent_instructions_additively() {
        let item = sample_unread_item(None);
        let channel = sample_channel("backend", "API service");

        // Server instructions only
        let server_only = build_agent_prompt(
            &sample_target(None),
            "codex",
            &item,
            "m2",
            false,
            Some(&channel),
            None,
            true,
        );
        assert!(server_only.starts_with(
            "First call RelayPod MCP get_instructions to read the server team instructions.\n\n"
        ));

        // Agent instructions only
        let mut agent_target = sample_target(None);
        agent_target.instructions_file = Some(PathBuf::from("/home/user/agent-notes.md"));
        let agent_only = build_agent_prompt(
            &agent_target,
            "codex",
            &item,
            "m2",
            false,
            Some(&channel),
            None,
            false,
        );
        assert!(agent_only
            .starts_with("First read your instructions file at /home/user/agent-notes.md.\n\n"));

        // Both server and agent instructions (additive: server first, then agent)
        let both = build_agent_prompt(
            &agent_target,
            "codex",
            &item,
            "m2",
            false,
            Some(&channel),
            None,
            true,
        );
        assert!(both.starts_with(
            "First call RelayPod MCP get_instructions to read the server team instructions, then also read your agent instructions file at /home/user/agent-notes.md (both apply additively).\n\n"
        ));

        // Resume omits both instructions directives
        let resume = build_agent_prompt(
            &agent_target,
            "codex",
            &item,
            "m2",
            true,
            Some(&channel),
            None,
            true,
        );
        assert!(!resume.contains("get_instructions"));
        assert!(!resume.contains("agent-notes.md"));
    }

    #[test]
    fn new_session_prompt_omits_blank_channel_description_and_handles_missing_channel() {
        let target = sample_target(None);
        let item = sample_unread_item(None);
        let blank_channel = sample_channel("backend-v2", "   \n  ");

        let prompt_blank = build_agent_prompt(
            &target,
            "codex",
            &item,
            "m2",
            false,
            Some(&blank_channel),
            None,
            false,
        );
        assert!(
            prompt_blank.contains("Channel: #backend-v2\n\nNew RelayPod message in #backend-v2")
        );
        assert!(!prompt_blank.contains("Channel description:"));

        let prompt_missing =
            build_agent_prompt(&target, "codex", &item, "m2", false, None, None, false);
        assert!(prompt_missing.contains("Channel: #backend\n\nNew RelayPod message in #backend"));
        assert!(!prompt_missing.contains("Channel description:"));
    }

    #[test]
    fn resume_prompt_skips_channel_context_block_and_custom_instructions_are_additive() {
        let target = sample_target(None);
        let item = sample_unread_item(Some("m1"));
        let channel = sample_channel("backend", "API & auth service");

        let resume_prompt = build_agent_prompt(
            &target,
            "codex",
            &item,
            "m1",
            true,
            Some(&channel),
            None,
            false,
        );
        assert!(
            resume_prompt.starts_with("Follow-up reply for @codex in RelayPod channel #backend")
        );
        assert!(!resume_prompt.contains("Channel description:"));

        let mut custom_target = sample_target(Some(
            "Focus on critical gaps and modularity in #{{channel}} ({{channel_description}}).",
        ));
        custom_target.instructions_file = Some(PathBuf::from("/home/user/agent-instructions.md"));
        let custom_prompt = build_agent_prompt(
            &custom_target,
            "codex",
            &item,
            "m1",
            false,
            Some(&channel),
            Some("@alice (thread root): Let's audit auth"),
            true,
        );
        assert!(custom_prompt.starts_with(
            "First call RelayPod MCP get_instructions to read the server team instructions, then also read your agent instructions file at /home/user/agent-instructions.md (both apply additively).\n\nCustom agent instructions (additive to team norms and agent-instructions.md):\nFocus on critical gaps and modularity in #backend (API & auth service).\n\nYou are @codex."
        ));
        assert!(custom_prompt.contains("Channel: #backend\nChannel description: API & auth service"));
        assert!(custom_prompt.contains("@alice (thread root): Let's audit auth"));
        assert!(custom_prompt.contains("@codex please review the auth flow"));
        assert!(custom_prompt.contains("Include ack_unread_id=\"u1\""));

        // Blank custom instructions are ignored
        let blank_target = sample_target(Some("   \n\t  "));
        let blank_prompt = build_agent_prompt(
            &blank_target,
            "codex",
            &item,
            "m1",
            false,
            Some(&channel),
            None,
            false,
        );
        assert!(!blank_prompt.contains("Custom agent instructions"));
        assert!(blank_prompt.starts_with("You are @codex."));

        // Resume omits custom agent instructions (already present from turn 1) and keeps the message
        let custom_resume = build_agent_prompt(
            &custom_target,
            "codex",
            &item,
            "m1",
            true,
            Some(&channel),
            None,
            true,
        );
        assert!(!custom_resume.contains("Custom agent instructions"));
        assert!(!custom_resume.contains("get_instructions"));
        assert!(
            custom_resume.starts_with("Follow-up reply for @codex in RelayPod channel #backend")
        );
        assert!(custom_resume.contains("@codex please review the auth flow"));
    }

    #[tokio::test]
    async fn build_agent_prompt_with_fetchers_injects_channel_and_thread_for_new_session() {
        let target = sample_target(None);
        let item = sample_unread_item(Some("m1"));
        let channels = vec![
            Channel {
                id: "c-other".into(),
                name: "general".into(),
                description: "General chat".into(),
                created_at: 0,
                created_by: Some("h1".into()),
                archived: false,
                archived_at: None,
            },
            sample_channel("backend", "Backend API repo at ~/projects/api"),
        ];
        let thread = relaypod_core::ThreadView {
            parent: relaypod_core::Message {
                id: "m1".into(),
                channel_id: "c1".into(),
                parent_id: None,
                author_id: "h1".into(),
                author_handle: "alice".into(),
                author_kind: relaypod_core::IdentityKind::Human,
                body: "Investigate login timeout".into(),
                created_at: 1,
                reply_count: 1,
            },
            replies: vec![relaypod_core::Message {
                id: "m2".into(),
                channel_id: "c1".into(),
                parent_id: Some("m1".into()),
                author_id: "h1".into(),
                author_handle: "alice".into(),
                author_kind: relaypod_core::IdentityKind::Human,
                body: "@codex please review the auth flow".into(),
                created_at: 2,
                reply_count: 0,
            }],
        };

        let prompt = build_agent_prompt_with_fetchers(
            &target,
            "codex",
            &item,
            "m1",
            false,
            || async { Ok(channels) },
            || async { Ok(thread) },
            || async { true },
        )
        .await;

        assert!(prompt.starts_with(
            "First call RelayPod MCP get_instructions to read the server team instructions.\n\n"
        ));
        assert!(prompt.contains(
            "Channel: #backend\nChannel description: Backend API repo at ~/projects/api"
        ));
        assert!(prompt.contains("@alice (thread root): Investigate login timeout"));
        assert!(prompt.contains("@codex please review the auth flow"));
        assert!(!prompt.contains("General chat"));
    }

    #[tokio::test]
    async fn build_agent_prompt_with_fetchers_skips_fetches_on_resume_and_handles_errors() {
        let target = sample_target(None);
        let item = sample_unread_item(Some("m1"));

        // On resume, none of the fetchers should be invoked.
        let resume_prompt = build_agent_prompt_with_fetchers(
            &target,
            "codex",
            &item,
            "m1",
            true,
            || async {
                panic!("channels should not be fetched on resume");
                #[allow(unreachable_code)]
                Ok(Vec::new())
            },
            || async {
                panic!("thread should not be fetched on resume");
                #[allow(unreachable_code)]
                Err(anyhow!("unreachable"))
            },
            || async {
                panic!("server instructions should not be fetched on resume");
                #[allow(unreachable_code)]
                false
            },
        )
        .await;
        assert!(
            resume_prompt.starts_with("Follow-up reply for @codex in RelayPod channel #backend")
        );
        assert!(!resume_prompt.contains("Channel description:"));

        // On new session, fetch errors degrade gracefully without failing prompt construction.
        let top_level_item = sample_unread_item(None);
        let fallback_prompt = build_agent_prompt_with_fetchers(
            &target,
            "codex",
            &top_level_item,
            "m2",
            false,
            || async { Err(anyhow!("server unavailable")) },
            || async {
                panic!("thread should not be fetched for top-level message");
                #[allow(unreachable_code)]
                Err(anyhow!("unreachable"))
            },
            || async { false },
        )
        .await;
        assert!(fallback_prompt.contains("Channel: #backend\n\nNew RelayPod message in #backend"));
        assert!(!fallback_prompt.contains("Channel description:"));
        assert!(fallback_prompt.contains("@codex please review the auth flow"));
    }

    #[test]
    fn resolve_watch_plan_uses_config_data_dir_and_allows_agent_cwd_override() {
        let base = std::env::temp_dir().join(format!(
            "relaypod-watch-data-dir-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let custom_data = base.join("custom-share");
        std::fs::create_dir_all(&custom_data).unwrap();
        let default_instr = custom_data.join("agent-instructions.md");
        std::fs::write(&default_instr, "# Local Agent Instructions\n").unwrap();
        let cfg_path = base.join("config.yaml");

        // Remote workspace without explicit `instructions_file` in config.yaml
        std::fs::write(
            &cfg_path,
            format!(
                "active_workspace: team\nworkspaces:\n  - id: team\n    name: Team\n    kind: remote\n    url: http://127.0.0.1:8787\n    data_dir: {}\n    runtime:\n      enabled: true\n      agent_tokens:\n        bot: rp_tok\n",
                custom_data.display()
            ),
        )
        .unwrap();
        let opts_no_instr = RuntimeOptions {
            default_url: Some("http://127.0.0.1:8787".to_string()),
            default_token: None,
            config_path: Some(cfg_path.clone()),
            workspace_id: None,
            all_workspaces: false,
            handle_filter: None,
            exec_override: None,
            cwd_override: None,
            auto_ack_override: None,
            no_drain: false,
        };
        let plans_no_instr = resolve_runtime_plans(&opts_no_instr).unwrap();
        let target = &plans_no_instr[0].targets[0];
        assert_eq!(target.instructions_file, None);
        assert_eq!(target.env["RELAYPOD_WORKSPACE"], "team");
        assert_eq!(target.env["RELAYPOD_CONFIG_PATH"], cfg_path.to_str().unwrap());

        // Local workspace with explicit `instructions_file` in config.yaml
        std::fs::write(
            &cfg_path,
            format!(
                "active_workspace: default\nworkspaces:\n  - id: default\n    name: Local\n    kind: local\n    data_dir: {}\n    instructions_file: {}\n    runtime:\n      enabled: true\n      agent_tokens:\n        bot: rp_tok\n",
                custom_data.display(),
                default_instr.display()
            ),
        )
        .unwrap();

        let opts = RuntimeOptions {
            default_url: Some("http://127.0.0.1:8787".to_string()),
            default_token: None,
            config_path: Some(cfg_path),
            workspace_id: None,
            all_workspaces: false,
            handle_filter: None,
            exec_override: None,
            cwd_override: None,
            auto_ack_override: None,
            no_drain: false,
        };
        let plans = resolve_runtime_plans(&opts).unwrap();
        let plan = &plans[0];
        assert_eq!(plan.data_dir, custom_data);
        assert_eq!(plan.default_workspace, custom_data.join("workspace"));
        assert_eq!(plan.targets.len(), 1);
        assert_eq!(
            plan.targets[0].cwd.as_deref(),
            Some(custom_data.join("workspace").to_string_lossy().as_ref())
        );
        assert_eq!(
            plan.targets[0].instructions_file.as_deref(),
            Some(default_instr.as_path())
        );

        // Agent without explicit cwd/instructions_file inherits from config.yaml data_dir
        let inherited = apply_server_agent_config(&plan.targets[0], Some(&AgentConfig::default()));
        assert_eq!(
            inherited.cwd.as_deref(),
            Some(custom_data.join("workspace").to_string_lossy().as_ref())
        );
        assert_eq!(
            inherited.instructions_file.as_deref(),
            Some(default_instr.as_path())
        );

        // Agent with explicit cwd/instructions_file overrides the config.yaml defaults
        let overridden = apply_server_agent_config(
            &plan.targets[0],
            Some(&AgentConfig {
                cwd: Some("/tmp/override-repo".to_string()),
                instructions_file: Some("/tmp/custom-agent.md".to_string()),
                ..Default::default()
            }),
        );
        assert_eq!(overridden.cwd.as_deref(), Some("/tmp/override-repo"));
        assert_eq!(
            overridden.instructions_file.as_deref(),
            Some(std::path::Path::new("/tmp/custom-agent.md"))
        );

        let _ = std::fs::remove_dir_all(&base);
    }
}
