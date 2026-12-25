use anyhow::{anyhow, Context, Result};
use relaypod_core::Store;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const DEFAULT_MAX_CONSECUTIVE_AGENT_TURNS: usize = 6;
pub const DEFAULT_SERVER_HOST: &str = "127.0.0.1";
pub const DEFAULT_SERVER_PORT: u16 = 8787;
pub const DEFAULT_SERVER_URL: &str = "http://127.0.0.1:8787";
pub const DEFAULT_DATA_DIR: &str = "~/.local/share/relaypod";
pub const DEFAULT_LOCAL_WORKSPACE_ID: &str = "default";
pub const DEFAULT_LOCAL_WORKSPACE_NAME: &str = "Local";
pub const DEFAULT_TEAM_NORMS_FILENAME: &str = "team-norms.md";
pub const DEFAULT_AGENT_INSTRUCTIONS_FILENAME: &str = "agent-instructions.md";
pub const RUNTIME_INFO_FILENAME: &str = "runtime.json";

/// Starter server-side team norms seeded to each local workspace and standalone server.
pub const DEFAULT_TEAM_NORMS_MD: &str = include_str!("../../../config/team-norms.md");
/// Starter client-side agent instructions seeded to each local workspace.
pub const DEFAULT_AGENT_INSTRUCTIONS_MD: &str =
    include_str!("../../../config/agent-instructions.example.md");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunnerKind {
    #[default]
    Exec,
}

impl RunnerKind {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "exec" | "direct" => Some(Self::Exec),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentType {
    Codex,
    Claude,
    /// Additional agent harness kinds (e.g. `gemini`, `pi`, `agy`).
    Other(String),
}

impl AgentType {
    pub fn parse(s: &str) -> Option<Self> {
        let normalized = s.trim().to_lowercase();
        if normalized.is_empty() {
            return None;
        }
        match normalized.as_str() {
            "codex" => Some(Self::Codex),
            "claude" | "claude-code" => Some(Self::Claude),
            other
                if other.chars().all(|c| {
                    c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_'
                }) =>
            {
                Some(Self::Other(other.to_string()))
            }
            _ => None,
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
            Self::Other(kind) => kind.as_str(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceKind {
    Local,
    Remote,
}

pub const DEFAULT_WORKTREE_BRANCH_PREFIX: &str = "rp/";
pub const DEFAULT_WORKTREE_AUTO_PRUNE_DAYS: u32 = 7;

/// Per-workspace Git worktree settings persisted under `runtime.worktrees` in `config.yaml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorktreeSettings {
    /// Custom root directory for managed worktrees (supports `~` expansion).
    /// When omitted or empty, defaults to `<workspace_data_dir>/worktrees`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktrees_dir: Option<String>,
    /// Branch prefix for managed worktree branches (defaults to `rp/`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch_prefix: Option<String>,
    /// Whether to automatically prune clean, merged worktrees after `auto_prune_after_days`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_prune_merged: Option<bool>,
    /// Idle age threshold (in days) before merged worktrees are eligible for auto-pruning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_prune_after_days: Option<u32>,
}

impl WorktreeSettings {
    pub fn is_empty(&self) -> bool {
        self.worktrees_dir.is_none()
            && self.branch_prefix.is_none()
            && self.auto_prune_merged.is_none()
            && self.auto_prune_after_days.is_none()
    }

    pub fn resolved_branch_prefix(&self) -> String {
        let raw = self
            .branch_prefix
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT_WORKTREE_BRANCH_PREFIX);
        if raw.ends_with('/') {
            raw.to_string()
        } else {
            format!("{raw}/")
        }
    }

    pub fn resolved_auto_prune_merged(&self) -> bool {
        self.auto_prune_merged.unwrap_or(false)
    }

    pub fn resolved_auto_prune_after_days(&self) -> u32 {
        self.auto_prune_after_days
            .unwrap_or(DEFAULT_WORKTREE_AUTO_PRUNE_DAYS)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceRuntimeConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub global_max_sessions: Option<usize>,
    #[serde(
        default = "default_max_consecutive_agent_turns",
        skip_serializing_if = "Option::is_none"
    )]
    pub max_consecutive_agent_turns: Option<usize>,
    #[serde(default)]
    pub agent_tokens: BTreeMap<String, String>,
    /// Per-channel local project / working directory mapping (`channel_id -> path`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub channel_projects: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "WorktreeSettings::is_empty")]
    pub worktrees: WorktreeSettings,
}

fn default_true() -> bool {
    true
}

fn default_max_consecutive_agent_turns() -> Option<usize> {
    Some(DEFAULT_MAX_CONSECUTIVE_AGENT_TURNS)
}

impl Default for WorkspaceRuntimeConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            global_max_sessions: Some(10),
            max_consecutive_agent_turns: Some(DEFAULT_MAX_CONSECUTIVE_AGENT_TURNS),
            agent_tokens: BTreeMap::new(),
            channel_projects: BTreeMap::new(),
            worktrees: WorktreeSettings::default(),
        }
    }
}

impl WorkspaceRuntimeConfig {
    pub fn default_for_kind(kind: WorkspaceKind) -> Self {
        Self {
            enabled: kind == WorkspaceKind::Local,
            global_max_sessions: Some(10),
            max_consecutive_agent_turns: Some(DEFAULT_MAX_CONSECUTIVE_AGENT_TURNS),
            agent_tokens: BTreeMap::new(),
            channel_projects: BTreeMap::new(),
            worktrees: WorktreeSettings::default(),
        }
    }

    /// Returns agent tokens with `${ENV_VAR}` placeholders expanded.
    pub fn resolved_agent_tokens(&self) -> BTreeMap<String, String> {
        self.agent_tokens
            .iter()
            .map(|(k, v)| (k.clone(), expand_env_vars(v)))
            .filter(|(_, v)| !v.is_empty())
            .collect()
    }
}

/// A single local or remote RelayPod workspace entry in `~/.config/relaypod/config.yaml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceEntry {
    pub id: String,
    pub name: String,
    pub kind: WorkspaceKind,
    /// Remote server URL (required when `kind == Remote`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Optional fixed loopback port for a local workspace (defaults to ephemeral `0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    /// Optional base data directory override for a local workspace.
    /// Defaults to `~/.local/share/relaypod/workspaces/<id>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_dir: Option<String>,
    /// Optional default local agent instructions file override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions_file: Option<String>,
    /// Optional human bearer token (supports `${ENV_VAR}` expansion; `RELAYPOD_TOKEN` overrides).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    /// Human admin handle for local workspaces (used by embedded `relaypod-server`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admin_handle: Option<String>,
    /// Per-workspace Agent Runtime settings and local agent tokens.
    #[serde(default)]
    pub runtime: WorkspaceRuntimeConfig,
}

impl WorkspaceEntry {
    /// Resolves the workspace's data directory (for SQLite DB, `sessions.json`, `runtime.json`, `workspace/`).
    pub fn resolved_data_dir(&self) -> Result<PathBuf> {
        if let Some(ref custom) = self.data_dir {
            let trimmed = custom.trim();
            if !trimmed.is_empty() {
                return Ok(PathBuf::from(expand_tilde(trimmed)));
            }
        }
        default_local_workspace_dir(&self.id)
    }

    pub fn db_path(&self) -> Result<PathBuf> {
        Ok(self.resolved_data_dir()?.join("relaypod.db"))
    }

    pub fn team_norms_path(&self) -> Result<PathBuf> {
        Ok(self.resolved_data_dir()?.join(DEFAULT_TEAM_NORMS_FILENAME))
    }

    pub fn default_agent_workspace_dir(&self) -> Result<PathBuf> {
        Ok(self.resolved_data_dir()?.join("workspace"))
    }

    pub fn default_worktrees_dir(&self) -> Result<PathBuf> {
        Ok(self.resolved_data_dir()?.join("worktrees"))
    }

    pub fn resolved_worktrees_dir(&self) -> Result<PathBuf> {
        if let Some(ref custom) = self.runtime.worktrees.worktrees_dir {
            let trimmed = custom.trim();
            if !trimmed.is_empty() {
                return Ok(PathBuf::from(expand_tilde(trimmed)));
            }
        }
        self.default_worktrees_dir()
    }

    pub fn worktrees_registry_path(&self) -> Result<PathBuf> {
        Ok(self.resolved_data_dir()?.join("worktrees.json"))
    }

    pub fn runtime_info_path(&self) -> Result<PathBuf> {
        Ok(self.resolved_data_dir()?.join(RUNTIME_INFO_FILENAME))
    }

    pub fn resolved_instructions_file(&self) -> Option<PathBuf> {
        if let Some(ref custom) = self.instructions_file {
            let trimmed = custom.trim();
            if !trimmed.is_empty() {
                return Some(PathBuf::from(expand_tilde(trimmed)));
            }
        }
        if self.kind == WorkspaceKind::Local {
            self.resolved_data_dir()
                .ok()
                .map(|d| d.join(DEFAULT_AGENT_INSTRUCTIONS_FILENAME))
        } else {
            None
        }
    }

    pub fn resolved_token(&self) -> Option<String> {
        self.token
            .as_deref()
            .map(expand_env_vars)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    /// Resolves the HTTP base URL for this workspace.
    ///
    /// - For `Remote`: returns the configured `url` (expanding `${ENV_VAR}`).
    /// - For `Local`: checks `runtime.json` for a live embedded server first, then falls back
    ///   to `http://127.0.0.1:<port>` if a fixed port is configured.
    pub fn resolved_url(&self) -> Option<String> {
        match self.kind {
            WorkspaceKind::Remote => self
                .url
                .as_deref()
                .map(expand_env_vars)
                .map(|s| s.trim().trim_end_matches('/').to_string())
                .filter(|s| !s.is_empty()),
            WorkspaceKind::Local => {
                if let Ok(info_path) = self.runtime_info_path() {
                    if let Some(info) = RuntimeEndpointInfo::read_live(&info_path) {
                        return Some(info.url);
                    }
                }
                self.port.map(|p| format!("http://127.0.0.1:{p}"))
            }
        }
    }
}

/// Clean-slate multi-workspace client configuration stored at `~/.config/relaypod/config.yaml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayPodConfig {
    pub active_workspace: String,
    #[serde(default)]
    pub workspaces: Vec<WorkspaceEntry>,
}

impl Default for RelayPodConfig {
    fn default() -> Self {
        Self {
            active_workspace: DEFAULT_LOCAL_WORKSPACE_ID.to_string(),
            workspaces: Vec::new(),
        }
    }
}

impl RelayPodConfig {
    pub fn get_workspace(&self, id: &str) -> Option<&WorkspaceEntry> {
        self.workspaces.iter().find(|w| w.id == id)
    }

    pub fn get_workspace_mut(&mut self, id: &str) -> Option<&mut WorkspaceEntry> {
        self.workspaces.iter_mut().find(|w| w.id == id)
    }

    pub fn active(&self) -> Option<&WorkspaceEntry> {
        self.get_workspace(&self.active_workspace)
            .or_else(|| self.workspaces.first())
    }
}

/// Ephemeral runtime endpoint written to `<workspace_dir>/runtime.json` while an embedded
/// local `relaypod-server` is running so the CLI and MCP can discover its loopback port.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeEndpointInfo {
    pub workspace_id: String,
    pub url: String,
    pub pid: u32,
}

impl RuntimeEndpointInfo {
    pub fn write(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        write_private_file(path, json.as_bytes())
            .with_context(|| format!("failed to write {}", path.display()))?;
        Ok(())
    }

    pub fn read_live(path: &Path) -> Option<Self> {
        let raw = std::fs::read_to_string(path).ok()?;
        let info: Self = serde_json::from_str(&raw).ok()?;
        if is_pid_alive(info.pid) {
            Some(info)
        } else {
            let _ = std::fs::remove_file(path);
            None
        }
    }

    pub fn remove(path: &Path) {
        let _ = std::fs::remove_file(path);
    }
}

fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    if pid == std::process::id() {
        return true;
    }
    #[cfg(unix)]
    {
        // Use `kill -0 <pid>` via std::process::Command? Even lighter: check `/proc/<pid>` on Linux
        // or run `kill -0` on Unix without adding libc dependency.
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// Standalone server configuration stored at `~/.config/relaypod/server.yaml` (used by `relaypod serve`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerConfig {
    #[serde(default = "default_server_host")]
    pub host: String,
    #[serde(default = "default_server_port")]
    pub port: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub db: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions_file: Option<String>,
    #[serde(default)]
    pub admin_handles: Vec<String>,
}

fn default_server_host() -> String {
    DEFAULT_SERVER_HOST.to_string()
}

fn default_server_port() -> u16 {
    DEFAULT_SERVER_PORT
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: DEFAULT_SERVER_HOST.to_string(),
            port: DEFAULT_SERVER_PORT,
            db: None,
            instructions_file: None,
            admin_handles: Vec::new(),
        }
    }
}

impl ServerConfig {
    pub fn bind_addr(&self) -> Result<std::net::SocketAddr> {
        let ip: std::net::IpAddr = self
            .host
            .parse()
            .with_context(|| format!("invalid server host IP `{}` in server.yaml", self.host))?;
        Ok(std::net::SocketAddr::new(ip, self.port))
    }
}

pub fn default_config_dir() -> Result<PathBuf> {
    let home = std::env::var("HOME")
        .map_err(|_| anyhow!("HOME environment variable is not set; pass --config <path>"))?;
    Ok(PathBuf::from(home).join(".config").join("relaypod"))
}

pub fn default_data_dir() -> Result<PathBuf> {
    let home = std::env::var("HOME")
        .map_err(|_| anyhow!("HOME environment variable is not set; pass --db <path>"))?;
    Ok(PathBuf::from(home)
        .join(".local")
        .join("share")
        .join("relaypod"))
}

pub fn default_workspaces_dir() -> Result<PathBuf> {
    Ok(default_data_dir()?.join("workspaces"))
}

pub fn default_local_workspace_dir(workspace_id: &str) -> Result<PathBuf> {
    Ok(default_workspaces_dir()?.join(workspace_id))
}

pub fn default_db_path() -> Result<PathBuf> {
    Ok(default_data_dir()?.join("relaypod.db"))
}

pub fn default_config_path() -> Result<PathBuf> {
    Ok(default_config_dir()?.join("config.yaml"))
}

pub fn default_server_config_path() -> Result<PathBuf> {
    Ok(default_config_dir()?.join("server.yaml"))
}

pub fn expand_tilde(path: &str) -> String {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Ok(home) = std::env::var("HOME") {
            return format!("{home}/{rest}");
        }
    } else if path == "~" {
        if let Ok(home) = std::env::var("HOME") {
            return home;
        }
    }
    path.to_string()
}

pub fn expand_env_vars(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '$' && i + 1 < chars.len() && chars[i + 1] == '{' {
            if let Some(rel_end) = chars[i + 2..].iter().position(|&c| c == '}') {
                let end = i + 2 + rel_end;
                let var_name: String = chars[i + 2..end].iter().collect();
                if !var_name.is_empty()
                    && var_name
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_')
                {
                    if let Ok(val) = std::env::var(&var_name) {
                        out.push_str(&val);
                    }
                    i = end + 1;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

pub fn normalize_workspace_id(raw: &str) -> Result<String> {
    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in raw.trim().to_lowercase().chars() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
            slug.push(ch);
            prev_dash = false;
        } else if (ch == '-' || ch == '_' || ch.is_whitespace()) && !slug.is_empty() && !prev_dash {
            slug.push('-');
            prev_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        return Err(anyhow!("workspace id/name cannot be empty"));
    }
    if slug.len() > 64 {
        slug.truncate(64);
    }
    Ok(slug)
}

pub fn default_human_handle() -> String {
    for var in ["USER", "USERNAME"] {
        if let Ok(val) = std::env::var(var) {
            let normalized = relaypod_core::auth::normalize_handle(&val);
            if !normalized.is_empty() {
                return normalized;
            }
        }
    }
    "me".to_string()
}

pub fn write_private_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

pub fn load_config_file(path: &Path) -> Result<RelayPodConfig> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read config file {}", path.display()))?;
    let cfg: RelayPodConfig = serde_yaml::from_str(&raw)
        .with_context(|| format!("failed to parse config file {}", path.display()))?;
    Ok(cfg)
}

pub fn save_config_file(path: &Path, cfg: &RelayPodConfig) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let yaml = serde_yaml::to_string(cfg).context("failed to serialize config.yaml")?;
    let tmp = path.with_extension("yaml.tmp");
    write_private_file(&tmp, yaml.as_bytes())
        .with_context(|| format!("failed to write temporary config {}", tmp.display()))?;
    std::fs::rename(&tmp, path)
        .with_context(|| format!("failed to save config {}", path.display()))?;
    Ok(())
}

pub fn load_optional_config(
    explicit_path: Option<&Path>,
) -> Result<Option<(PathBuf, RelayPodConfig)>> {
    let path = match explicit_path {
        Some(p) => {
            let expanded = PathBuf::from(expand_tilde(&p.to_string_lossy()));
            if !expanded.exists() {
                return Err(anyhow!("config file not found: {}", expanded.display()));
            }
            Some(expanded)
        }
        None => default_config_path().ok().filter(|p| p.exists()),
    };
    match path {
        Some(p) => Ok(Some((p.clone(), load_config_file(&p)?))),
        None => Ok(None),
    }
}

pub fn load_server_config_file(path: &Path) -> Result<ServerConfig> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read server config file {}", path.display()))?;
    let mut cfg: ServerConfig = serde_yaml::from_str(&raw)
        .with_context(|| format!("failed to parse server config file {}", path.display()))?;
    cfg.host = expand_env_vars(&cfg.host);
    cfg.db = cfg.db.map(|d| expand_env_vars(&d));
    cfg.instructions_file = cfg.instructions_file.map(|p| expand_env_vars(&p));
    cfg.admin_handles = cfg
        .admin_handles
        .into_iter()
        .map(|h| relaypod_core::auth::normalize_handle(&expand_env_vars(&h)))
        .filter(|h| !h.is_empty())
        .collect();
    Ok(cfg)
}

pub fn load_optional_server_config(
    explicit_path: Option<&Path>,
) -> Result<Option<(PathBuf, ServerConfig)>> {
    let path = match explicit_path {
        Some(p) => {
            let expanded = PathBuf::from(expand_tilde(&p.to_string_lossy()));
            if !expanded.exists() {
                return Err(anyhow!(
                    "server config file not found: {}",
                    expanded.display()
                ));
            }
            Some(expanded)
        }
        None => default_server_config_path().ok().filter(|p| p.exists()),
    };
    match path {
        Some(p) => Ok(Some((p.clone(), load_server_config_file(&p)?))),
        None => Ok(None),
    }
}

pub fn ensure_default_server_config(admin_handle: Option<&str>) -> Result<(PathBuf, bool)> {
    let path = default_server_config_path()?;
    if path.exists() {
        return Ok((path, false));
    }
    let data_dir = default_data_dir()?;
    std::fs::create_dir_all(&data_dir)?;
    let norms_path = data_dir.join(DEFAULT_TEAM_NORMS_FILENAME);
    if !norms_path.exists() {
        std::fs::write(&norms_path, DEFAULT_TEAM_NORMS_MD)?;
    }
    let admin = admin_handle
        .map(relaypod_core::auth::normalize_handle)
        .filter(|h| !h.is_empty())
        .unwrap_or_else(default_human_handle);
    let cfg = ServerConfig {
        host: DEFAULT_SERVER_HOST.to_string(),
        port: DEFAULT_SERVER_PORT,
        db: None,
        instructions_file: Some(format!("{DEFAULT_DATA_DIR}/{DEFAULT_TEAM_NORMS_FILENAME}")),
        admin_handles: vec![admin],
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let yaml = serde_yaml::to_string(&cfg)?;
    write_private_file(&path, yaml.as_bytes())?;
    Ok((path, true))
}

fn initialize_local_workspace_dir(ws_dir: &Path, admin_handle: &str) -> Result<Option<String>> {
    std::fs::create_dir_all(ws_dir)?;
    std::fs::create_dir_all(ws_dir.join("workspace"))?;

    let norms_path = ws_dir.join(DEFAULT_TEAM_NORMS_FILENAME);
    if !norms_path.exists() {
        std::fs::write(&norms_path, DEFAULT_TEAM_NORMS_MD)?;
    }
    let instr_path = ws_dir.join(DEFAULT_AGENT_INSTRUCTIONS_FILENAME);
    if !instr_path.exists() {
        std::fs::write(&instr_path, DEFAULT_AGENT_INSTRUCTIONS_MD)?;
    }

    let db_path = ws_dir.join("relaypod.db");
    let store = Store::open(&db_path)?;
    let token = store.bootstrap(admin_handle)?.map(|created| created.token);
    Ok(token)
}

/// Ensures `~/.config/relaypod/config.yaml` exists with an initialized `default` local workspace.
/// Returns `(config_path, config, created_default)`.
pub fn ensure_default_local_workspace(
    config_path: Option<&Path>,
    workspaces_root: Option<&Path>,
    admin_handle: Option<&str>,
) -> Result<(PathBuf, RelayPodConfig, bool)> {
    let cfg_path = match config_path {
        Some(p) => PathBuf::from(expand_tilde(&p.to_string_lossy())),
        None => default_config_path()?,
    };

    if cfg_path.exists() {
        let cfg = load_config_file(&cfg_path)?;
        if !cfg.workspaces.is_empty() {
            return Ok((cfg_path, cfg, false));
        }
    }

    let root = match workspaces_root {
        Some(r) => r.to_path_buf(),
        None => default_workspaces_dir()?,
    };
    let ws_dir = root.join(DEFAULT_LOCAL_WORKSPACE_ID);
    let admin = admin_handle
        .map(relaypod_core::auth::normalize_handle)
        .filter(|h| !h.is_empty())
        .unwrap_or_else(default_human_handle);

    let token = initialize_local_workspace_dir(&ws_dir, &admin)?;
    let data_dir_override = workspaces_root.map(|_| ws_dir.to_string_lossy().into_owned());

    let entry = WorkspaceEntry {
        id: DEFAULT_LOCAL_WORKSPACE_ID.to_string(),
        name: DEFAULT_LOCAL_WORKSPACE_NAME.to_string(),
        kind: WorkspaceKind::Local,
        url: None,
        port: None,
        data_dir: data_dir_override,
        instructions_file: None,
        token,
        admin_handle: Some(admin),
        runtime: WorkspaceRuntimeConfig::default_for_kind(WorkspaceKind::Local),
    };

    let cfg = RelayPodConfig {
        active_workspace: DEFAULT_LOCAL_WORKSPACE_ID.to_string(),
        workspaces: vec![entry],
    };
    save_config_file(&cfg_path, &cfg)?;
    Ok((cfg_path, cfg, true))
}

/// Creates a new isolated local workspace, bootstraps its SQLite DB and starter files,
/// and saves it to `config.yaml`.
pub fn create_local_workspace(
    config_path: Option<&Path>,
    workspaces_root: Option<&Path>,
    name: &str,
    explicit_id: Option<&str>,
    admin_handle: Option<&str>,
    port: Option<u16>,
) -> Result<(WorkspaceEntry, RelayPodConfig)> {
    let (cfg_path, mut cfg, _) =
        ensure_default_local_workspace(config_path, workspaces_root, admin_handle)?;

    let id = normalize_workspace_id(explicit_id.unwrap_or(name))?;
    if cfg.get_workspace(&id).is_some() {
        return Err(anyhow!("workspace '{id}' already exists"));
    }

    let root = match workspaces_root {
        Some(r) => r.to_path_buf(),
        None => default_workspaces_dir()?,
    };
    let ws_dir = root.join(&id);
    let admin = admin_handle
        .map(relaypod_core::auth::normalize_handle)
        .filter(|h| !h.is_empty())
        .unwrap_or_else(default_human_handle);

    let token = initialize_local_workspace_dir(&ws_dir, &admin)?;
    let data_dir_override = workspaces_root.map(|_| ws_dir.to_string_lossy().into_owned());

    let display_name = name.trim();
    let entry = WorkspaceEntry {
        id: id.clone(),
        name: if display_name.is_empty() {
            id.clone()
        } else {
            display_name.to_string()
        },
        kind: WorkspaceKind::Local,
        url: None,
        port,
        data_dir: data_dir_override,
        instructions_file: None,
        token,
        admin_handle: Some(admin),
        runtime: WorkspaceRuntimeConfig::default_for_kind(WorkspaceKind::Local),
    };

    cfg.workspaces.push(entry.clone());
    save_config_file(&cfg_path, &cfg)?;
    Ok((entry, cfg))
}

/// Adds a remote workspace (requiring a remote server URL and bearer token) to `config.yaml`.
pub fn add_remote_workspace(
    config_path: Option<&Path>,
    name: &str,
    url: &str,
    token: &str,
    explicit_id: Option<&str>,
) -> Result<(WorkspaceEntry, RelayPodConfig)> {
    let trimmed_url = url.trim().trim_end_matches('/');
    if !trimmed_url.starts_with("http://") && !trimmed_url.starts_with("https://") {
        return Err(anyhow!(
            "remote workspace url must start with http:// or https://"
        ));
    }
    let trimmed_token = token.trim();
    if trimmed_token.is_empty() {
        return Err(anyhow!("remote workspace token cannot be empty"));
    }

    let (cfg_path, mut cfg, _) = ensure_default_local_workspace(config_path, None, None)?;
    let id = normalize_workspace_id(explicit_id.unwrap_or(name))?;
    if cfg.get_workspace(&id).is_some() {
        return Err(anyhow!("workspace '{id}' already exists"));
    }

    let display_name = name.trim();
    let entry = WorkspaceEntry {
        id: id.clone(),
        name: if display_name.is_empty() {
            id.clone()
        } else {
            display_name.to_string()
        },
        kind: WorkspaceKind::Remote,
        url: Some(trimmed_url.to_string()),
        port: None,
        data_dir: None,
        instructions_file: None,
        token: Some(trimmed_token.to_string()),
        admin_handle: None,
        runtime: WorkspaceRuntimeConfig::default_for_kind(WorkspaceKind::Remote),
    };

    cfg.workspaces.push(entry.clone());
    save_config_file(&cfg_path, &cfg)?;
    Ok((entry, cfg))
}

/// Sets `active_workspace` in `config.yaml`.
pub fn set_active_workspace(
    config_path: Option<&Path>,
    workspace_id: &str,
) -> Result<RelayPodConfig> {
    let cfg_path = match config_path {
        Some(p) => PathBuf::from(expand_tilde(&p.to_string_lossy())),
        None => default_config_path()?,
    };
    let mut cfg = load_config_file(&cfg_path)?;
    if cfg.get_workspace(workspace_id).is_none() {
        return Err(anyhow!("workspace '{workspace_id}' not found"));
    }
    cfg.active_workspace = workspace_id.to_string();
    save_config_file(&cfg_path, &cfg)?;
    Ok(cfg)
}

/// Removes a workspace entry from `config.yaml` (does not delete local SQLite data on disk unless requested).
pub fn remove_workspace(
    config_path: Option<&Path>,
    workspace_id: &str,
    delete_local_data: bool,
) -> Result<RelayPodConfig> {
    let cfg_path = match config_path {
        Some(p) => PathBuf::from(expand_tilde(&p.to_string_lossy())),
        None => default_config_path()?,
    };
    let mut cfg = load_config_file(&cfg_path)?;
    let pos = cfg
        .workspaces
        .iter()
        .position(|w| w.id == workspace_id)
        .ok_or_else(|| anyhow!("workspace '{workspace_id}' not found"))?;
    let removed = cfg.workspaces.remove(pos);
    if cfg.active_workspace == workspace_id {
        cfg.active_workspace = cfg
            .workspaces
            .first()
            .map(|w| w.id.clone())
            .unwrap_or_default();
    }
    save_config_file(&cfg_path, &cfg)?;

    if delete_local_data && removed.kind == WorkspaceKind::Local {
        if let Ok(dir) = removed.resolved_data_dir() {
            if dir.exists() {
                let _ = std::fs::remove_dir_all(&dir);
            }
        }
    }
    Ok(cfg)
}

/// Inserts or updates a local agent token under `runtime.agent_tokens` for `workspace_id`.
pub fn upsert_runtime_agent_token(
    config_path: Option<&Path>,
    workspace_id: Option<&str>,
    token_name: &str,
    token: &str,
) -> Result<PathBuf> {
    let (cfg_path, mut cfg, _) = ensure_default_local_workspace(config_path, None, None)?;
    let target_id = workspace_id
        .map(ToString::to_string)
        .unwrap_or_else(|| cfg.active_workspace.clone());
    let ws = cfg.get_workspace_mut(&target_id).ok_or_else(|| {
        anyhow!(
            "workspace '{target_id}' not found in {}",
            cfg_path.display()
        )
    })?;
    ws.runtime
        .agent_tokens
        .insert(token_name.to_string(), token.to_string());
    save_config_file(&cfg_path, &cfg)?;
    Ok(cfg_path)
}

/// Updates `runtime.worktrees` settings for `workspace_id` and persists `config.yaml`.
pub fn update_workspace_worktree_settings(
    config_path: Option<&Path>,
    workspace_id: Option<&str>,
    settings: WorktreeSettings,
) -> Result<WorkspaceEntry> {
    let (cfg_path, mut cfg, _) = ensure_default_local_workspace(config_path, None, None)?;
    let target_id = workspace_id
        .map(ToString::to_string)
        .unwrap_or_else(|| cfg.active_workspace.clone());
    let ws = cfg.get_workspace_mut(&target_id).ok_or_else(|| {
        anyhow!(
            "workspace '{target_id}' not found in {}",
            cfg_path.display()
        )
    })?;
    // Normalize empty strings to None so defaults take over cleanly.
    let normalized = WorktreeSettings {
        worktrees_dir: settings
            .worktrees_dir
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        branch_prefix: settings
            .branch_prefix
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        auto_prune_merged: settings.auto_prune_merged,
        auto_prune_after_days: settings.auto_prune_after_days,
    };
    ws.runtime.worktrees = normalized;
    let updated = ws.clone();
    save_config_file(&cfg_path, &cfg)?;
    Ok(updated)
}

/// Sets or clears the local project working directory mapped to `channel_id` for `workspace_id`.
pub fn set_channel_project(
    config_path: Option<&Path>,
    workspace_id: Option<&str>,
    channel_id: &str,
    project_path: Option<&str>,
) -> Result<WorkspaceEntry> {
    let (cfg_path, mut cfg, _) = ensure_default_local_workspace(config_path, None, None)?;
    let target_id = workspace_id
        .map(ToString::to_string)
        .unwrap_or_else(|| cfg.active_workspace.clone());
    let ws = cfg.get_workspace_mut(&target_id).ok_or_else(|| {
        anyhow!(
            "workspace '{target_id}' not found in {}",
            cfg_path.display()
        )
    })?;

    match project_path.map(str::trim).filter(|s| !s.is_empty()) {
        Some(path) => {
            ws.runtime
                .channel_projects
                .insert(channel_id.to_string(), path.to_string());
        }
        None => {
            ws.runtime.channel_projects.remove(channel_id);
        }
    }

    let updated = ws.clone();
    save_config_file(&cfg_path, &cfg)?;
    Ok(updated)
}

/// Removes a local agent token from `runtime.agent_tokens` for `workspace_id`.
pub fn remove_runtime_agent_token(
    config_path: Option<&Path>,
    workspace_id: Option<&str>,
    token_name: &str,
) -> Result<bool> {
    let cfg_path = match config_path {
        Some(p) => PathBuf::from(expand_tilde(&p.to_string_lossy())),
        None => default_config_path()?,
    };
    if !cfg_path.exists() {
        return Ok(false);
    }
    let mut cfg = load_config_file(&cfg_path)?;
    let target_id = workspace_id
        .map(ToString::to_string)
        .unwrap_or_else(|| cfg.active_workspace.clone());
    let Some(ws) = cfg.get_workspace_mut(&target_id) else {
        return Ok(false);
    };
    let removed = ws.runtime.agent_tokens.remove(token_name).is_some();
    if removed {
        save_config_file(&cfg_path, &cfg)?;
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "relaypod-config-test-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn auto_creates_default_and_isolated_local_and_remote_workspaces() {
        let base = temp_dir("multi");
        let cfg_path = base.join("config.yaml");
        let ws_root = base.join("workspaces");

        let (_, cfg, created) =
            ensure_default_local_workspace(Some(&cfg_path), Some(&ws_root), Some("alice")).unwrap();
        assert!(created);
        assert_eq!(cfg.active_workspace, "default");
        assert_eq!(cfg.workspaces.len(), 1);
        assert_eq!(cfg.workspaces[0].kind, WorkspaceKind::Local);
        assert!(cfg.workspaces[0]
            .token
            .as_deref()
            .unwrap()
            .starts_with("rp_"));
        assert!(ws_root.join("default/relaypod.db").exists());
        assert!(ws_root.join("default/workspace").is_dir());

        // Calling again is idempotent
        let (_, cfg2, created2) =
            ensure_default_local_workspace(Some(&cfg_path), Some(&ws_root), Some("alice")).unwrap();
        assert!(!created2);
        assert_eq!(cfg2.workspaces.len(), 1);

        // Create second isolated local workspace
        let (ws_b, cfg3) = create_local_workspace(
            Some(&cfg_path),
            Some(&ws_root),
            "Project B",
            None,
            Some("alice"),
            Some(9876),
        )
        .unwrap();
        assert_eq!(ws_b.id, "project-b");
        assert_eq!(ws_b.port, Some(9876));
        assert_eq!(
            ws_b.resolved_url().as_deref(),
            Some("http://127.0.0.1:9876")
        );
        assert!(ws_root.join("project-b/relaypod.db").exists());
        assert_eq!(cfg3.workspaces.len(), 2);

        // Add remote workspace
        let (ws_rem, cfg4) = add_remote_workspace(
            Some(&cfg_path),
            "Team Server",
            "https://relay.example.com/",
            "rp_remote_tok",
            None,
        )
        .unwrap();
        assert_eq!(ws_rem.id, "team-server");
        assert_eq!(ws_rem.kind, WorkspaceKind::Remote);
        assert_eq!(
            ws_rem.resolved_url().as_deref(),
            Some("https://relay.example.com")
        );
        assert!(!ws_rem.runtime.enabled);
        assert_eq!(cfg4.workspaces.len(), 3);

        // Upsert runtime agent token on remote workspace
        upsert_runtime_agent_token(
            Some(&cfg_path),
            Some("team-server"),
            "mbp-codex",
            "rp_agent",
        )
        .unwrap();
        let reloaded = load_config_file(&cfg_path).unwrap();
        assert_eq!(
            reloaded
                .get_workspace("team-server")
                .unwrap()
                .runtime
                .agent_tokens
                .get("mbp-codex")
                .map(String::as_str),
            Some("rp_agent")
        );

        let _ = std::fs::remove_dir_all(&base);
    }
}
