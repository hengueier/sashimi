use cluster_buddy_core::{inventory::Host, system_users};
use tauri::{AppHandle, State};

use super::{
    credentials::sudo_password,
    remote::{self, RemoteOutput},
    CommandError,
};
use crate::AppState;

/// Grants or revokes sudo (Debian `sudo` group) for a user on a host.
#[tauri::command]
pub async fn set_user_sudo(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
    username: String,
    enabled: bool,
) -> Result<(), CommandError> {
    if !system_users::is_valid_username(&username) {
        return Err(CommandError::new("nome de usuário inválido"));
    }
    let host = state.inventory.get_host(&host_id)?;

    let flag = if enabled { "-a" } else { "-d" };
    let command = format!("gpasswd {flag} {username} sudo");
    let output = run_sudo(&app, &host, &command).await?;

    if output.exit_code != Some(0) {
        let detail = if output.stderr.trim().is_empty() {
            output.stdout
        } else {
            output.stderr
        };
        return Err(CommandError::new(format!(
            "gpasswd falhou: {}",
            detail.trim()
        )));
    }

    let action = if enabled { "grant-sudo" } else { "revoke-sudo" };
    state.inventory.record_audit_event(
        action,
        &format!("{username}@{}", host.hostname),
        Some(&format!("host={}", host.label)),
    )?;

    Ok(())
}

/// Runs a command with the host's stored sudo password over stdin.
pub(crate) async fn run_sudo(
    app: &AppHandle,
    host: &Host,
    command: &str,
) -> Result<RemoteOutput, CommandError> {
    let password = sudo_password(&host.id)?;
    let stdin = remote::sudo_stdin(password.as_str());
    let full_command = format!("sudo -S -p '' -- {command}");
    remote::run(app, host, &full_command, Some(stdin.as_slice())).await
}
