#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use relaypod_client::{
    add_remote_workspace, create_local_workspace, ensure_default_local_workspace,
    remove_runtime_agent_token, remove_workspace, set_active_workspace, upsert_runtime_agent_token,
    RelayPodConfig, RuntimeEndpointInfo, WorkspaceEntry, WorkspaceKind,
};
use relaypod_core::Store;
use relaypod_runtime::{
    detect_installed_harnesses, focus_herdr_pane, HarnessStatus, MultiWorkspaceRuntimeManager,
    RuntimeSnapshot,
};
use relaypod_server::{serve_embedded, EmbeddedServerHandle};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::State;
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
        Some(host.ensure_local_server_running(ws).await?)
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
async fn host_stop_runtime(
    host: State<'_, Arc<DesktopHost>>,
    workspace_id: String,
) -> Result<(), String> {
    let mut mgr = host
        .runtime_manager
        .lock()
        .map_err(|_| "runtime manager lock poisoned".to_string())?;
    mgr.stop(&workspace_id);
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

#[tauri::command]
async fn host_detect_installed_harnesses() -> Result<Vec<HarnessStatus>, String> {
    Ok(detect_installed_harnesses())
}

#[tauri::command]
async fn host_focus_herdr_pane(pane_id: String) -> Result<(), String> {
    focus_herdr_pane(&pane_id).await.map_err(|e| e.to_string())
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                "relaypod_desktop=info,relaypod_server=info,relaypod_runtime=info".into()
            }),
        )
        .init();

    let host = Arc::new(DesktopHost::new());
    let host_for_setup = Arc::clone(&host);

    tauri::Builder::default()
        .manage(host)
        .setup(move |_app| {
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
            host_stop_runtime,
            host_stop_runtime_agent,
            host_detect_installed_harnesses,
            host_focus_herdr_pane,
        ])
        .run(tauri::generate_context!())
        .expect("error while running RelayPod desktop application");
}
