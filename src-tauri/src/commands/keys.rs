use std::path::PathBuf;

use base64::prelude::{Engine as _, BASE64_STANDARD};
use sashimi_core::{
    keys::{self, LocalSshKey},
    ssh::{self, ConnectionCheck, SshAuth},
};
use tauri::{AppHandle, Manager, State};

use super::{
    remote,
    ssh::{build_target, expand_path},
    CommandError,
};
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

/// Deletes a local key pair, refusing when a host still references it.
#[tauri::command]
pub fn delete_ssh_key(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> Result<(), CommandError> {
    if !keys::is_valid_key_name(&name) {
        return Err(CommandError::new("nome de chave inválido"));
    }

    let dir = ssh_dir(&app)?;
    let private_path = dir.join(&name);
    let in_use: Vec<String> = state
        .inventory
        .list_hosts()?
        .into_iter()
        .filter(|host| {
            host.identity_files
                .iter()
                .any(|path| expand_path(&app, path) == private_path)
        })
        .map(|host| host.label)
        .collect();

    if !in_use.is_empty() {
        return Err(CommandError::new(format!(
            "chave em uso por: {}",
            in_use.join(", ")
        )));
    }

    Ok(keys::delete_key(&dir, &name)?)
}

/// Checks connectivity to a host using one specific local key.
#[tauri::command]
pub async fn test_key_on_host(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
    key_name: String,
) -> Result<ConnectionCheck, CommandError> {
    if !keys::is_valid_key_name(&key_name) {
        return Err(CommandError::new("nome de chave inválido"));
    }

    let host = state.inventory.get_host(&host_id)?;
    let path = ssh_dir(&app)?.join(&key_name);
    if !path.exists() {
        return Err(CommandError::new("chave não encontrada em ~/.ssh"));
    }

    let auth = SshAuth::KeyFiles {
        paths: vec![path],
        passphrase: None,
    };
    let target = build_target(&host);

    let check = ssh::check_connection(&target, &auth).await?;
    state
        .inventory
        .record_connection(&host_id, &check.host_key_fingerprint)?;
    Ok(check)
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
