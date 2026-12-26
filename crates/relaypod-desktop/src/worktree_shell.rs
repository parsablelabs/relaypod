use crate::{load_workspace_entry, DesktopHost};
use relaypod_core::{TerminalSessionSummary, WsClientMessage};
use relaypod_runtime::WorktreeManager;
use serde::Deserialize;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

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
    let shells = host.worktree_shells.lock().map_err(|e| e.to_string())?;
    let wt = mgr
        .find_by_id_or_thread(&worktree_id)
        .filter(|wt| wt.id == worktree_id && wt.worktree_path.is_dir())
        .ok_or_else(|| "The managed worktree no longer exists.".to_string())?;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let session = shells.open_shell(
        terminal_id(&wt.id),
        channel_id,
        wt.thread_id,
        wt.worktree_path.to_string_lossy().into_owned(),
        tx,
    )?;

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
    let shells = host.worktree_shells.lock().map_err(|e| e.to_string())?;
    match operation {
        ShellIo::Buffer => shells.queue_buffer_snapshot(&terminal_id)?,
        ShellIo::Input { data_base64 } => shells.write_input_base64(&terminal_id, &data_base64)?,
        ShellIo::Resize { cols, rows } => shells.resize(&terminal_id, cols, rows)?,
        ShellIo::Close => {
            if shells.has_session(&terminal_id) {
                shells.take_for_switch_to_chat(&terminal_id)?;
            }
        }
    }
    Ok(())
}
