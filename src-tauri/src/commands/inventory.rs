use cluster_buddy_core::{Host, HostInput};
use tauri::State;

use super::CommandError;
use crate::AppState;

#[tauri::command]
pub fn list_hosts(state: State<'_, AppState>) -> Result<Vec<Host>, CommandError> {
    Ok(state.inventory.list_hosts()?)
}

#[tauri::command]
pub fn get_host(state: State<'_, AppState>, id: String) -> Result<Host, CommandError> {
    Ok(state.inventory.get_host(&id)?)
}

#[tauri::command]
pub fn create_host(state: State<'_, AppState>, input: HostInput) -> Result<Host, CommandError> {
    Ok(state.inventory.create_host(input)?)
}

#[tauri::command]
pub fn update_host(
    state: State<'_, AppState>,
    id: String,
    input: HostInput,
) -> Result<Host, CommandError> {
    Ok(state.inventory.update_host(&id, input)?)
}

#[tauri::command]
pub fn delete_host(state: State<'_, AppState>, id: String) -> Result<(), CommandError> {
    Ok(state.inventory.delete_host(&id)?)
}

#[tauri::command]
pub fn delete_hosts(state: State<'_, AppState>, ids: Vec<String>) -> Result<usize, CommandError> {
    Ok(state.inventory.delete_hosts(&ids)?)
}
