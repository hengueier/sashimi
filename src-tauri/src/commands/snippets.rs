use sashimi_core::inventory::{Snippet, SnippetInput};
use tauri::State;

use super::CommandError;
use crate::AppState;

#[tauri::command]
pub fn list_snippets(state: State<'_, AppState>) -> Result<Vec<Snippet>, CommandError> {
    Ok(state.inventory.list_snippets()?)
}

#[tauri::command]
pub fn create_snippet(
    state: State<'_, AppState>,
    input: SnippetInput,
) -> Result<Snippet, CommandError> {
    Ok(state.inventory.create_snippet(input)?)
}

#[tauri::command]
pub fn update_snippet(
    state: State<'_, AppState>,
    id: String,
    input: SnippetInput,
) -> Result<Snippet, CommandError> {
    Ok(state.inventory.update_snippet(&id, input)?)
}

#[tauri::command]
pub fn delete_snippet(state: State<'_, AppState>, id: String) -> Result<(), CommandError> {
    Ok(state.inventory.delete_snippet(&id)?)
}
