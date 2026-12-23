use sashimi_core::inventory::AuditEvent;
use tauri::State;

use super::CommandError;
use crate::AppState;

/// Returns the most recent audit events, newest first.
#[tauri::command]
pub fn list_audit_events(
    state: State<'_, AppState>,
    limit: u32,
) -> Result<Vec<AuditEvent>, CommandError> {
    Ok(state.inventory.list_audit_events(limit)?)
}
