use crate::{load_workspace_entry, DesktopHost};
use relaypod_core::{TerminalSessionSummary, WsClientMessage};
use relaypod_runtime::{terminal_manager::TerminalManager, WorktreeManager};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

#[derive(Default)]
pub(crate) struct WorktreeShells {
    pub terminals: TerminalManager,
    workspaces: HashMap<String, String>,
}

impl WorktreeShells {
    pub fn close(&mut self, terminal_id: &str) -> Result<(), String> {
        if self.terminals.has_session(terminal_id) {
            self.terminals.take_for_switch_to_chat(terminal_id)?;
        }
        self.workspaces.remove(terminal_id);
        Ok(())
    }

    pub fn kill_all(&mut self) {
        self.terminals.kill_all();
        self.workspaces.clear();
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorktreeShellSummary {
    workspace_id: String,
    session: TerminalSessionSummary,
}

#[tauri::command]
pub(crate) fn host_list_worktree_shells(
    host: State<'_, Arc<DesktopHost>>,
) -> Result<Vec<WorktreeShellSummary>, String> {
    let shells = host.worktree_shells.lock().map_err(|e| e.to_string())?;
    Ok(shells
        .terminals
        .list_summaries()
        .into_iter()
        .filter_map(|session| {
            let workspace_id = shells.workspaces.get(&session.terminal_id)?.clone();
            Some(WorktreeShellSummary {
                workspace_id,
                session,
            })
        })
        .collect())
}

pub(crate) fn terminal_id(worktree_id: &str) -> String {
    format!("worktree:{worktree_id}")
}

#[tauri::command]
pub(crate) async fn host_open_worktree_shell(
    host: State<'_, Arc<DesktopHost>>,
    app: AppHandle,
    workspace_id: String,
    worktree_id: String,
    channel_id: String,
) -> Result<TerminalSessionSummary, String> {
    let ws = load_workspace_entry(&workspace_id)?;
    let mgr = WorktreeManager::for_workspace(&ws).map_err(|e| e.to_string())?;
    let mut shells = host.worktree_shells.lock().map_err(|e| e.to_string())?;
    let wt = mgr
        .find_by_id_or_thread(&worktree_id)
        .filter(|wt| wt.id == worktree_id && wt.worktree_path.is_dir())
        .ok_or_else(|| "The managed worktree no longer exists.".to_string())?;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let session = shells.terminals.open_shell(
        terminal_id(&wt.id),
        channel_id,
        wt.thread_id,
        wt.worktree_path.to_string_lossy().into_owned(),
        tx,
    )?;
    shells
        .workspaces
        .insert(session.terminal_id.clone(), workspace_id);

    tauri::async_runtime::spawn(async move {
        while let Some(event) = rx.recv().await {
            match event {
                WsClientMessage::TerminalOutput {
                    terminal_id,
                    data_base64,
                } => {
                    let _ = app.emit("worktree-shell-output", (terminal_id, data_base64, false));
                }
                WsClientMessage::TerminalBufferSnapshot {
                    terminal_id,
                    data_base64,
                    ..
                } => {
                    let _ = app.emit("worktree-shell-output", (terminal_id, data_base64, true));
                }
                WsClientMessage::TerminalState { session, .. } => {
                    let _ = app.emit("worktree-shell-state", session);
                }
                _ => {}
            }
        }
    });
    Ok(session)
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum ShellIo {
    Buffer,
    Input { data_base64: String },
    Resize { cols: u16, rows: u16 },
    Close,
}

#[tauri::command]
pub(crate) async fn host_worktree_shell_io(
    host: State<'_, Arc<DesktopHost>>,
    terminal_id: String,
    operation: ShellIo,
) -> Result<(), String> {
    let mut shells = host.worktree_shells.lock().map_err(|e| e.to_string())?;
    match operation {
        ShellIo::Buffer => shells.terminals.queue_buffer_snapshot(&terminal_id)?,
        ShellIo::Input { data_base64 } => shells
            .terminals
            .write_input_base64(&terminal_id, &data_base64)?,
        ShellIo::Resize { cols, rows } => shells.terminals.resize(&terminal_id, cols, rows)?,
        ShellIo::Close => shells.close(&terminal_id)?,
    }
    Ok(())
}
