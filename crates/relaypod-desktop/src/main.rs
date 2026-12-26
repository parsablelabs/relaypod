#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod diagnostics;
mod external_url;
mod worktree_shell;

use relaypod_client::{
    add_remote_workspace, create_local_workspace, ensure_default_local_workspace, expand_tilde,
    remove_runtime_agent_token, remove_workspace, set_active_workspace, set_channel_project,
    update_workspace_worktree_settings, upsert_runtime_agent_token, RelayPodConfig,
    RuntimeEndpointInfo, WorkspaceEntry, WorkspaceKind, WorktreeSettings,
};
use relaypod_core::Store;
use relaypod_runtime::{
    detect_installed_harnesses, inspect_directory_git, CreateWorktreeInput, DirectoryGitInfo,
    HarnessStatus, ManagedWorktree, ManagedWorktreeStatus, MultiWorkspaceRuntimeManager,
    PruneWorktreesOptions, PruneWorktreesResult, RemoveWorktreeOptions, RuntimeSnapshot,
    WorktreeDiff, WorktreeManager,
};
use relaypod_server::{serve_embedded, EmbeddedServerHandle};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::{Manager, State};
use tracing::{info, warn};

#[derive(Debug, Clone, Serialize)]
struct WorkspaceSummaryDto {
    id: String,
    name: String,
    kind: WorkspaceKind,
    url: Option<String>,
    token: Option<String>,
    runtime_enabled: bool,
    watched_agent_count: usize,
}

#[derive(Debug, Clone, Serialize)]
struct WorkspaceListDto {
    active_workspace: String,
    workspaces: Vec<WorkspaceSummaryDto>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateLocalWorkspaceInput {
    name: String,
    id: Option<String>,
    admin_handle: Option<String>,
    port: Option<u16>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AddRemoteWorkspaceInput {
    name: String,
    url: String,
    token: String,
    id: Option<String>,
}

struct RunningLocalServer {
    handle: Option<EmbeddedServerHandle>,
    runtime_info_path: PathBuf,
}

impl Drop for RunningLocalServer {
    fn drop(&mut self) {
        RuntimeEndpointInfo::remove(&self.runtime_info_path);
    }
}

struct DesktopHost {
    local_servers: tokio::sync::Mutex<BTreeMap<String, RunningLocalServer>>,
    runtime_manager: Mutex<MultiWorkspaceRuntimeManager>,
    worktree_shells: Mutex<worktree_shell::WorktreeShells>,
}

impl Drop for DesktopHost {
    fn drop(&mut self) {
        if let Ok(shells) = self.worktree_shells.get_mut() {
            shells.kill_all();
        }
    }
}

impl DesktopHost {
    fn new() -> Self {
        let manager = MultiWorkspaceRuntimeManager::new(|ws_id, snap| {
            info!(
                workspace = %ws_id,
                running = snap.running,
                targets = snap.targets.len(),
                "Agent Runtime snapshot updated"
            );
        });
        Self {
            local_servers: tokio::sync::Mutex::new(BTreeMap::new()),
            runtime_manager: Mutex::new(manager),
            worktree_shells: Mutex::default(),
        }
    }

    async fn ensure_local_server_running(&self, ws: &WorkspaceEntry) -> Result<String, String> {
        if ws.kind != WorkspaceKind::Local {
            return ws
                .resolved_url()
                .ok_or_else(|| format!("remote workspace '{}' has no URL", ws.id));
        }

        let mut servers = self.local_servers.lock().await;
        if let Some(existing) = servers.get(&ws.id) {
            if let Some(ref handle) = existing.handle {
                return Ok(handle.url.clone());
            }
        }

        let db_path = ws.db_path().map_err(|e| e.to_string())?;
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let store = Arc::new(Store::open(&db_path).map_err(|e| e.to_string())?);
        let admin_handles: Vec<String> = ws.admin_handle.iter().cloned().collect();
        let norms_path = ws.team_norms_path().ok().filter(|p| p.exists());

        let bind_port = ws.port.unwrap_or(0);
        let bind_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), bind_port);
        let handle = serve_embedded(bind_addr, store, admin_handles, norms_path)
            .await
            .map_err(|e| format!("failed to start local workspace '{}': {e}", ws.id))?;
        let url = handle.url.clone();

        let runtime_info_path = ws.runtime_info_path().map_err(|e| e.to_string())?;
        let info = RuntimeEndpointInfo {
            workspace_id: ws.id.clone(),
            url: url.clone(),
            pid: std::process::id(),
        };
        if let Err(err) = info.write(&runtime_info_path) {
            warn!(workspace = %ws.id, error = %err, "failed to write runtime.json");
        }

        servers.insert(
            ws.id.clone(),
            RunningLocalServer {
                handle: Some(handle),
                runtime_info_path,
            },
        );
        Ok(url)
    }

    async fn reload_runtime_if_running(&self, ws: &WorkspaceEntry) {
        let should_reload = self
            .runtime_manager
            .lock()
            .ok()
            .and_then(|mgr| mgr.snapshots().get(&ws.id).map(|s| s.running))
            .unwrap_or(false);
        if should_reload {
            let url = if ws.kind == WorkspaceKind::Local {
                self.ensure_local_server_running(ws).await.ok()
            } else {
                ws.resolved_url()
            };
            if let Ok(mut mgr) = self.runtime_manager.lock() {
                mgr.start_or_reload(&ws.id, url, None);
            }
        }
    }

    async fn stop_local_server(&self, workspace_id: &str) {
        let removed = {
            let mut servers = self.local_servers.lock().await;
            servers.remove(workspace_id)
        };
        if let Some(mut running) = removed {
            RuntimeEndpointInfo::remove(&running.runtime_info_path);
            if let Some(handle) = running.handle.take() {
                handle.shutdown().await;
            }
        }
    }

    async fn build_workspace_list(&self, cfg: &RelayPodConfig) -> WorkspaceListDto {
        let servers = self.local_servers.lock().await;
        let workspaces = cfg
            .workspaces
            .iter()
            .map(|ws| {
                let url = match ws.kind {
                    WorkspaceKind::Local => servers
                        .get(&ws.id)
                        .and_then(|s| s.handle.as_ref().map(|h| h.url.clone()))
                        .or_else(|| ws.resolved_url()),
                    WorkspaceKind::Remote => ws.resolved_url(),
                };
                WorkspaceSummaryDto {
                    id: ws.id.clone(),
                    name: ws.name.clone(),
                    kind: ws.kind,
                    url,
                    token: ws.resolved_token(),
                    runtime_enabled: ws.runtime.enabled,
                    watched_agent_count: ws.runtime.agent_tokens.len(),
                }
            })
            .collect();

        WorkspaceListDto {
            active_workspace: cfg.active_workspace.clone(),
            workspaces,
        }
    }

    async fn bootstrap_on_launch(&self) {
        let (_, cfg, created) = match ensure_default_local_workspace(None, None, None) {
            Ok(res) => res,
            Err(err) => {
                warn!(target: "relaypod_diagnostics", "Failed to initialize workspace configuration on launch");
                warn!(error = %err, "failed to initialize default local workspace");
                return;
            }
        };
        if created {
            info!("Initialized default local RelayPod workspace on first launch");
        }

        // Start embedded server for active local workspace + any local workspace with runtime enabled
        for ws in &cfg.workspaces {
            let should_start_server = ws.kind == WorkspaceKind::Local
                && (ws.id == cfg.active_workspace
                    || (ws.runtime.enabled && !ws.runtime.agent_tokens.is_empty()));
            let url = if should_start_server {
                match self.ensure_local_server_running(ws).await {
                    Ok(url) => Some(url),
                    Err(err) => {
                        warn!(target: "relaypod_diagnostics", workspace = %ws.id, "Failed to start embedded local server on launch");
                        warn!(workspace = %ws.id, error = %err, "failed to start embedded local server");
                        None
                    }
                }
            } else {
                ws.resolved_url()
            };

            if ws.runtime.enabled && !ws.runtime.agent_tokens.is_empty() {
                if let Ok(mut mgr) = self.runtime_manager.lock() {
                    mgr.start_or_reload(&ws.id, url, None);
                }
            }
        }
    }
}

#[tauri::command]
async fn host_list_workspaces(
    host: State<'_, Arc<DesktopHost>>,
) -> Result<WorkspaceListDto, String> {
    let (_, cfg, _) =
        ensure_default_local_workspace(None, None, None).map_err(|e| e.to_string())?;
    if let Some(active) = cfg.active() {
        if active.kind == WorkspaceKind::Local {
            let _ = host.ensure_local_server_running(active).await;
        }
    }
    Ok(host.build_workspace_list(&cfg).await)
}

#[tauri::command]
async fn host_create_local_workspace(
    host: State<'_, Arc<DesktopHost>>,
    input: CreateLocalWorkspaceInput,
) -> Result<WorkspaceSummaryDto, String> {
    let (ws, _) = create_local_workspace(
        None,
        None,
        &input.name,
        input.id.as_deref(),
        input.admin_handle.as_deref(),
        input.port,
    )
    .map_err(|e| e.to_string())?;
    let url = host.ensure_local_server_running(&ws).await?;
    let token = ws.resolved_token();
    let watched_agent_count = ws.runtime.agent_tokens.len();
    Ok(WorkspaceSummaryDto {
        id: ws.id,
        name: ws.name,
        kind: ws.kind,
        url: Some(url),
        token,
        runtime_enabled: ws.runtime.enabled,
        watched_agent_count,
    })
}

#[tauri::command]
async fn host_add_remote_workspace(
    input: AddRemoteWorkspaceInput,
) -> Result<WorkspaceSummaryDto, String> {
    let (ws, _) = add_remote_workspace(
        None,
        &input.name,
        &input.url,
        &input.token,
        input.id.as_deref(),
    )
    .map_err(|e| e.to_string())?;
    let url = ws.resolved_url();
    let token = ws.resolved_token();
    let watched_agent_count = ws.runtime.agent_tokens.len();
    Ok(WorkspaceSummaryDto {
        id: ws.id,
        name: ws.name,
        kind: ws.kind,
        url,
        token,
        runtime_enabled: ws.runtime.enabled,
        watched_agent_count,
    })
}

#[tauri::command]
async fn host_set_active_workspace(
    host: State<'_, Arc<DesktopHost>>,
    workspace_id: String,
) -> Result<WorkspaceListDto, String> {
    let cfg = set_active_workspace(None, &workspace_id).map_err(|e| e.to_string())?;
    if let Some(ws) = cfg.get_workspace(&workspace_id) {
        if ws.kind == WorkspaceKind::Local {
            host.ensure_local_server_running(ws).await?;
        }
    }
    Ok(host.build_workspace_list(&cfg).await)
}

#[tauri::command]
async fn host_remove_workspace(
    host: State<'_, Arc<DesktopHost>>,
    workspace_id: String,
    delete_local_data: bool,
) -> Result<WorkspaceListDto, String> {
    if let Ok(mut mgr) = host.runtime_manager.lock() {
        mgr.stop(&workspace_id);
    }
    host.stop_local_server(&workspace_id).await;
    let cfg =
        remove_workspace(None, &workspace_id, delete_local_data).map_err(|e| e.to_string())?;
    Ok(host.build_workspace_list(&cfg).await)
}

#[tauri::command]
async fn host_upsert_runtime_agent_token(
    workspace_id: String,
    token_name: String,
    token: String,
) -> Result<(), String> {
    upsert_runtime_agent_token(None, Some(&workspace_id), &token_name, &token)
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn host_remove_runtime_agent_token(
    workspace_id: String,
    token_name: String,
) -> Result<(), String> {
    remove_runtime_agent_token(None, Some(&workspace_id), &token_name)
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn host_get_runtime_snapshots(
    host: State<'_, Arc<DesktopHost>>,
) -> Result<BTreeMap<String, RuntimeSnapshot>, String> {
    let mgr = host
        .runtime_manager
        .lock()
        .map_err(|_| "runtime manager lock poisoned".to_string())?;
    Ok(mgr.snapshots())
}

#[tauri::command]
async fn host_start_or_reload_runtime(
    host: State<'_, Arc<DesktopHost>>,
    workspace_id: String,
) -> Result<(), String> {
    let (_, cfg, _) =
        ensure_default_local_workspace(None, None, None).map_err(|e| e.to_string())?;
    let ws = cfg
        .get_workspace(&workspace_id)
        .ok_or_else(|| format!("workspace '{workspace_id}' not found"))?;
    let url = if ws.kind == WorkspaceKind::Local {
        Some(host.ensure_local_server_running(ws).await.inspect_err(|_| {
            warn!(target: "relaypod_diagnostics", workspace = %workspace_id, "Failed to start embedded local server for runtime");
        })?)
    } else {
        ws.resolved_url()
    };
    let mut mgr = host
        .runtime_manager
        .lock()
        .map_err(|_| "runtime manager lock poisoned".to_string())?;
    mgr.start_or_reload(&workspace_id, url, None);
    Ok(())
}

#[tauri::command]
async fn host_stop_runtime_agent(
    host: State<'_, Arc<DesktopHost>>,
    workspace_id: String,
    token_name: String,
) -> Result<bool, String> {
    let mut mgr = host
        .runtime_manager
        .lock()
        .map_err(|_| "runtime manager lock poisoned".to_string())?;
    Ok(mgr.stop_target(&workspace_id, &token_name))
}

#[derive(Debug, Clone, Serialize)]
struct WorktreeSettingsDto {
    worktrees_dir: Option<String>,
    default_worktrees_dir: String,
    resolved_worktrees_dir: String,
    branch_prefix: String,
    auto_prune_merged: bool,
    auto_prune_after_days: u32,
}

impl WorktreeSettingsDto {
    fn from_workspace(ws: &WorkspaceEntry) -> Result<Self, String> {
        let default_dir = ws
            .default_worktrees_dir()
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .into_owned();
        let resolved_dir = ws
            .resolved_worktrees_dir()
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .into_owned();
        Ok(Self {
            worktrees_dir: ws.runtime.worktrees.worktrees_dir.clone(),
            default_worktrees_dir: default_dir,
            resolved_worktrees_dir: resolved_dir,
            branch_prefix: ws.runtime.worktrees.resolved_branch_prefix(),
            auto_prune_merged: ws.runtime.worktrees.resolved_auto_prune_merged(),
            auto_prune_after_days: ws.runtime.worktrees.resolved_auto_prune_after_days(),
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateWorktreeSettingsInput {
    worktrees_dir: Option<String>,
    branch_prefix: Option<String>,
    auto_prune_merged: Option<bool>,
    auto_prune_after_days: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateWorktreeDtoInput {
    thread_id: String,
    repo_path: Option<String>,
    branch: Option<String>,
    base_ref: Option<String>,
    slug: Option<String>,
    carry_changes: Option<bool>,
}

fn load_workspace_entry(workspace_id: &str) -> Result<WorkspaceEntry, String> {
    let (_, cfg, _) =
        ensure_default_local_workspace(None, None, None).map_err(|e| e.to_string())?;
    cfg.get_workspace(workspace_id)
        .cloned()
        .ok_or_else(|| format!("workspace '{workspace_id}' not found"))
}

#[tauri::command]
async fn host_detect_installed_harnesses() -> Result<Vec<HarnessStatus>, String> {
    Ok(detect_installed_harnesses())
}

#[tauri::command]
async fn host_get_worktree_settings(workspace_id: String) -> Result<WorktreeSettingsDto, String> {
    let ws = load_workspace_entry(&workspace_id)?;
    WorktreeSettingsDto::from_workspace(&ws)
}

#[tauri::command]
async fn host_update_worktree_settings(
    host: State<'_, Arc<DesktopHost>>,
    workspace_id: String,
    input: UpdateWorktreeSettingsInput,
) -> Result<WorktreeSettingsDto, String> {
    let settings = WorktreeSettings {
        worktrees_dir: input.worktrees_dir,
        branch_prefix: input.branch_prefix,
        auto_prune_merged: input.auto_prune_merged,
        auto_prune_after_days: input.auto_prune_after_days,
    };
    let updated = update_workspace_worktree_settings(None, Some(&workspace_id), settings)
        .map_err(|e| e.to_string())?;
    host.reload_runtime_if_running(&updated).await;
    WorktreeSettingsDto::from_workspace(&updated)
}

#[tauri::command]
async fn host_list_worktrees(workspace_id: String) -> Result<Vec<ManagedWorktreeStatus>, String> {
    let ws = load_workspace_entry(&workspace_id)?;
    let mgr = WorktreeManager::for_workspace(&ws).map_err(|e| e.to_string())?;
    Ok(mgr.list_statuses())
}

#[tauri::command]
async fn host_create_worktree(
    workspace_id: String,
    input: CreateWorktreeDtoInput,
) -> Result<ManagedWorktree, String> {
    let ws = load_workspace_entry(&workspace_id)?;
    let mgr = WorktreeManager::for_workspace(&ws).map_err(|e| e.to_string())?;
    let repo_path = match input.repo_path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => PathBuf::from(expand_tilde(raw)),
        None => ws
            .default_agent_workspace_dir()
            .map_err(|e| e.to_string())?,
    };
    let req = CreateWorktreeInput {
        thread_id: input.thread_id,
        repo_path,
        created_by_handle: ws
            .admin_handle
            .clone()
            .unwrap_or_else(|| "human".to_string()),
        branch: input.branch,
        base_ref: input.base_ref,
        slug: input.slug,
    };
    if input.carry_changes.unwrap_or(false) {
        mgr.handoff(req, true).map_err(|e| e.to_string())
    } else {
        mgr.create(req).map_err(|e| e.to_string())
    }
}

#[tauri::command]
async fn host_get_worktree_diff(
    workspace_id: String,
    id_or_thread: String,
) -> Result<WorktreeDiff, String> {
    let ws = load_workspace_entry(&workspace_id)?;
    let mgr = WorktreeManager::for_workspace(&ws).map_err(|e| e.to_string())?;
    mgr.diff(&id_or_thread).map_err(|e| e.to_string())
}

#[tauri::command]
async fn host_remove_worktree(
    host: State<'_, Arc<DesktopHost>>,
    workspace_id: String,
    id_or_thread: String,
    force: bool,
    delete_branch: bool,
) -> Result<ManagedWorktree, String> {
    let ws = load_workspace_entry(&workspace_id)?;
    let mgr = WorktreeManager::for_workspace(&ws).map_err(|e| e.to_string())?;
    let mut shells = host.worktree_shells.lock().map_err(|e| e.to_string())?;
    let wt = mgr
        .find_by_id_or_thread(&id_or_thread)
        .ok_or_else(|| format!("Worktree '{id_or_thread}' not found"))?;
    let terminal_id = worktree_shell::terminal_id(&wt.id);
    if shells.terminals.is_alive(&terminal_id) {
        return Err("Close the worktree terminal before removing the worktree.".into());
    }
    let removed = mgr.remove(
        &wt.id,
        RemoveWorktreeOptions {
            force,
            delete_branch,
        },
    )
    .map_err(|e| e.to_string())?;
    shells.close(&terminal_id)?;
    Ok(removed)
}

#[tauri::command]
async fn host_prune_worktrees(
    host: State<'_, Arc<DesktopHost>>,
    workspace_id: String,
    merged_only: bool,
    older_than_days: u32,
) -> Result<PruneWorktreesResult, String> {
    let ws = load_workspace_entry(&workspace_id)?;
    let mgr = WorktreeManager::for_workspace(&ws).map_err(|e| e.to_string())?;
    let mut shells = host.worktree_shells.lock().map_err(|e| e.to_string())?;
    let result = mgr
        .prune_where(
            PruneWorktreesOptions {
                merged_only,
                older_than_days,
            },
            |wt| !shells.terminals.is_alive(&worktree_shell::terminal_id(&wt.id)),
        )
        .map_err(|e| e.to_string())?;
    for id in &result.removed_ids {
        shells.close(&worktree_shell::terminal_id(id))?;
    }
    Ok(result)
}

#[tauri::command]
async fn host_open_worktree_in(path: String, target: String) -> Result<(), String> {
    let path = path.trim();
    if path.is_empty() {
        return Err("path cannot be empty".to_string());
    }
    open_folder_in(Path::new(path), &target)
}

#[tauri::command]
fn host_open_logs_folder(app: tauri::AppHandle) -> Result<(), String> {
    let path = app.path().app_log_dir().map_err(|err| err.to_string())?;
    std::fs::create_dir_all(&path).map_err(|err| err.to_string())?;
    open_folder_in(&path, "default")
}

fn open_folder_in(path: &Path, target: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let mut cmd = std::process::Command::new("open");
        match target {
            "terminal" => {
                cmd.args(["-a", "Terminal"]).arg(path);
            }
            "editor" => {
                // Prefer VS Code / Cursor if installed, otherwise default app
                if std::process::Command::new("code")
                    .arg(path)
                    .spawn()
                    .is_ok()
                {
                    return Ok(());
                }
                cmd.arg(path);
            }
            _ => {
                cmd.arg(path);
            }
        }
        cmd.spawn().map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        let _ = target;
        std::process::Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(target_os = "windows")]
    {
        let _ = target;
        std::process::Command::new("explorer")
            .arg(path)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[tauri::command]
async fn host_get_channel_projects(
    workspace_id: String,
) -> Result<BTreeMap<String, String>, String> {
    let ws = load_workspace_entry(&workspace_id)?;
    Ok(ws.runtime.channel_projects)
}

#[tauri::command]
async fn host_set_channel_project(
    host: State<'_, Arc<DesktopHost>>,
    workspace_id: String,
    channel_id: String,
    project_path: Option<String>,
) -> Result<BTreeMap<String, String>, String> {
    let updated = set_channel_project(None, Some(&workspace_id), &channel_id, project_path.as_deref())
        .map_err(|e| e.to_string())?;
    host.reload_runtime_if_running(&updated).await;
    Ok(updated.runtime.channel_projects)
}

#[tauri::command]
async fn host_inspect_directory_git(path: String) -> Result<DirectoryGitInfo, String> {
    let expanded = PathBuf::from(expand_tilde(path.trim()));
    Ok(inspect_directory_git(&expanded))
}

#[tauri::command]
async fn host_pick_directory(default_path: Option<String>) -> Result<Option<String>, String> {
    #[cfg(target_os = "macos")]
    {
        let script = match default_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(p) => {
                let expanded = expand_tilde(p).replace('"', "\\\"");
                format!(
                    "try\nPOSIX path of (choose folder with prompt \"Choose RelayPod Worktrees Directory\" default location (POSIX file \"{expanded}\"))\non error\nPOSIX path of (choose folder with prompt \"Choose RelayPod Worktrees Directory\")\nend try"
                )
            }
            None => "POSIX path of (choose folder with prompt \"Choose RelayPod Worktrees Directory\")".to_string(),
        };
        let output = std::process::Command::new("osascript")
            .args(["-e", &script])
            .output()
            .map_err(|e| e.to_string())?;
        if !output.status.success() {
            // User cancelled dialog
            return Ok(None);
        }
        let chosen = String::from_utf8_lossy(&output.stdout)
            .trim()
            .trim_end_matches('/')
            .to_string();
        if chosen.is_empty() {
            Ok(None)
        } else {
            Ok(Some(chosen))
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = default_path;
        Ok(None)
    }
}

fn main() {
    let host = Arc::new(DesktopHost::new());
    let host_for_setup = Arc::clone(&host);

    tauri::Builder::default()
        .manage(host)
        .plugin(
            tauri::plugin::Builder::<tauri::Wry, ()>::new("external-nav-guard")
                .on_navigation(|_webview, url| {
                    if external_url::is_internal_webview_url(url) {
                        return true;
                    }
                    if matches!(url.scheme(), "http" | "https") {
                        let target = url.as_str().to_owned();
                        tauri::async_runtime::spawn_blocking(move || {
                            if let Err(err) = external_url::open_external_url_blocking(&target) {
                                warn!(url = %target, error = %err, "failed to open intercepted external URL");
                            }
                        });
                    }
                    false
                })
                .build(),
        )
        .setup(move |app| {
            let log_dir = app.path().app_log_dir().map_err(|err| err.to_string());
            diagnostics::init(log_dir.as_deref().map_err(String::as_str));
            info!(target: "relaypod_diagnostics", "Starting RelayPod Desktop");
            let h = Arc::clone(&host_for_setup);
            tauri::async_runtime::spawn(async move {
                h.bootstrap_on_launch().await;
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            host_list_workspaces,
            host_create_local_workspace,
            host_add_remote_workspace,
            host_set_active_workspace,
            host_remove_workspace,
            host_upsert_runtime_agent_token,
            host_remove_runtime_agent_token,
            host_get_runtime_snapshots,
            host_start_or_reload_runtime,
            host_open_logs_folder,
            external_url::host_open_external_url,
            host_stop_runtime_agent,
            host_detect_installed_harnesses,
            host_get_worktree_settings,
            host_update_worktree_settings,
            host_list_worktrees,
            host_create_worktree,
            host_get_worktree_diff,
            host_remove_worktree,
            host_prune_worktrees,
            host_open_worktree_in,
            worktree_shell::host_list_worktree_shells,
            worktree_shell::host_open_worktree_shell,
            worktree_shell::host_worktree_shell_io,
            host_get_channel_projects,
            host_set_channel_project,
            host_inspect_directory_git,
            host_pick_directory,
        ])
        .build(tauri::generate_context!())
        .expect("error while building RelayPod desktop application")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                if let Ok(mut shells) = app.state::<Arc<DesktopHost>>().worktree_shells.lock() {
                    shells.kill_all();
                }
            }
        });
}
