use std::{
    path::Path,
    time::{Duration, Instant},
};

use sashimi_core::sftp::{self, RemoteDir};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use super::{
    ssh::{build_auth, build_target},
    CommandError,
};
use crate::AppState;

const TRANSFER_EVENT: &str = "sftp-transfer";
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TransferEvent {
    transfer_id: String,
    direction: &'static str,
    transferred: u64,
    total: u64,
}

#[tauri::command]
pub async fn list_remote_dir(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
    path: String,
) -> Result<RemoteDir, CommandError> {
    let host = state.inventory.get_host(&host_id)?;
    let auth = build_auth(&app, &host)?;
    let target = build_target(&host);
    Ok(sftp::list_dir(&target, &auth, &path).await?)
}

#[tauri::command]
pub async fn read_remote_file(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
    path: String,
) -> Result<String, CommandError> {
    let host = state.inventory.get_host(&host_id)?;
    let auth = build_auth(&app, &host)?;
    let target = build_target(&host);
    Ok(sftp::read_file(&target, &auth, &path).await?)
}

#[tauri::command]
pub async fn write_remote_file(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
    path: String,
    content: String,
) -> Result<(), CommandError> {
    let host = state.inventory.get_host(&host_id)?;
    let auth = build_auth(&app, &host)?;
    let target = build_target(&host);
    Ok(sftp::write_file(&target, &auth, &path, &content).await?)
}

#[tauri::command]
pub async fn create_remote_file(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
    parent_path: String,
    name: String,
) -> Result<String, CommandError> {
    let host = state.inventory.get_host(&host_id)?;
    let auth = build_auth(&app, &host)?;
    let target = build_target(&host);
    Ok(sftp::create_file(&target, &auth, &parent_path, &name).await?)
}

#[tauri::command]
pub async fn create_remote_dir(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
    parent_path: String,
    name: String,
) -> Result<String, CommandError> {
    let host = state.inventory.get_host(&host_id)?;
    let auth = build_auth(&app, &host)?;
    let target = build_target(&host);
    Ok(sftp::create_dir(&target, &auth, &parent_path, &name).await?)
}

#[tauri::command]
pub async fn rename_remote_path(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
    path: String,
    new_name: String,
) -> Result<String, CommandError> {
    let host = state.inventory.get_host(&host_id)?;
    let auth = build_auth(&app, &host)?;
    let target = build_target(&host);
    Ok(sftp::rename_path(&target, &auth, &path, &new_name).await?)
}

#[tauri::command]
pub async fn delete_remote_path(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
    path: String,
) -> Result<(), CommandError> {
    let host = state.inventory.get_host(&host_id)?;
    let auth = build_auth(&app, &host)?;
    let target = build_target(&host);
    Ok(sftp::delete_path(&target, &auth, &path).await?)
}

#[tauri::command]
pub async fn upload_remote_file(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
    local_path: String,
    remote_dir: String,
    transfer_id: String,
) -> Result<String, CommandError> {
    let host = state.inventory.get_host(&host_id)?;
    let auth = build_auth(&app, &host)?;
    let target = build_target(&host);
    let progress = transfer_reporter(app, transfer_id, "upload");
    Ok(sftp::upload_file(
        &target,
        &auth,
        &remote_dir,
        Path::new(&local_path),
        progress,
    )
    .await?)
}

#[tauri::command]
pub async fn download_remote_file(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
    remote_path: String,
    local_path: String,
    transfer_id: String,
) -> Result<u64, CommandError> {
    let host = state.inventory.get_host(&host_id)?;
    let auth = build_auth(&app, &host)?;
    let target = build_target(&host);
    let progress = transfer_reporter(app, transfer_id, "download");
    Ok(sftp::download_file(
        &target,
        &auth,
        &remote_path,
        Path::new(&local_path),
        progress,
    )
    .await?)
}

fn transfer_reporter(
    app: AppHandle,
    transfer_id: String,
    direction: &'static str,
) -> impl FnMut(u64, u64) + Send {
    let mut last_emit = Instant::now();
    let mut first = true;
    move |transferred, total| {
        let should_emit = first || transferred >= total || last_emit.elapsed() >= PROGRESS_INTERVAL;
        if !should_emit {
            return;
        }
        first = false;
        last_emit = Instant::now();
        let _ = app.emit(
            TRANSFER_EVENT,
            TransferEvent {
                transfer_id: transfer_id.clone(),
                direction,
                transferred,
                total,
            },
        );
    }
}
