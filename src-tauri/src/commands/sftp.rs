use sashimi_core::sftp::{self, RemoteDir};
use tauri::{AppHandle, State};

use super::{
    ssh::{build_auth, build_target},
    CommandError,
};
use crate::AppState;

/// Lists a directory on the host (`~` is the login user's home).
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

/// Reads a remote text file.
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

/// Overwrites a remote text file.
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
