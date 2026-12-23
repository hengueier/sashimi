use std::path::PathBuf;

use base64::prelude::{Engine as _, BASE64_STANDARD};
use sashimi_core::keys::{self, LocalSshKey};
use tauri::{AppHandle, Manager, State};

use super::{remote, CommandError};
use crate::AppState;

fn ssh_dir(app: &AppHandle) -> Result<PathBuf, CommandError> {
    Ok(app.path().home_dir()?.join(".ssh"))
}

/// Lists the keys available in `~/.ssh`.
#[tauri::command]
pub fn list_ssh_keys(app: AppHandle) -> Result<Vec<LocalSshKey>, CommandError> {
    Ok(keys::list_keys(&ssh_dir(&app)?)?)
}

/// Generates a new ed25519 key pair in `~/.ssh`.
#[tauri::command]
pub fn generate_ssh_key(
    app: AppHandle,
    name: String,
    comment: String,
) -> Result<LocalSshKey, CommandError> {
    Ok(keys::generate_key(&ssh_dir(&app)?, &name, &comment)?)
}

/// Appends a public key to the host's `authorized_keys` (idempotent).
#[tauri::command]
pub async fn install_public_key(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
    public_key: String,
) -> Result<(), CommandError> {
    let public_key = keys::normalize_public_key(&public_key)?;
    let host = state.inventory.get_host(&host_id)?;
    let encoded = BASE64_STANDARD.encode(public_key.as_bytes());

    let script = format!(
        r###"key=$(echo '{encoded}' | base64 -d)
mkdir -p "$HOME/.ssh"
chmod 700 "$HOME/.ssh"
touch "$HOME/.ssh/authorized_keys"
chmod 600 "$HOME/.ssh/authorized_keys"
if ! grep -qxF "$key" "$HOME/.ssh/authorized_keys"; then
  printf '%s\n' "$key" >> "$HOME/.ssh/authorized_keys"
fi
"###
    );

    let output = remote::run(&app, &host, &script, None).await?;
    if output.exit_code != Some(0) {
        let detail = if output.stderr.trim().is_empty() {
            output.stdout
        } else {
            output.stderr
        };
        return Err(CommandError::new(format!(
            "falha ao instalar chave: {}",
            detail.trim()
        )));
    }
    Ok(())
}
