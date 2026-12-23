use std::path::PathBuf;

use cluster_buddy_core::{
    inventory::AuthMethod,
    ssh::{self, ConnectionCheck, SshAuth, SshTarget},
};
use tauri::{AppHandle, Manager, State};

use super::CommandError;
use crate::AppState;

/// Checks SSH connectivity for one host, pinning its host key on first contact.
#[tauri::command]
pub async fn check_host(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<ConnectionCheck, CommandError> {
    let host = state.inventory.get_host(&id)?;

    let auth = match host.auth_method {
        AuthMethod::Key => {
            let paths: Vec<PathBuf> = host
                .identity_files
                .iter()
                .map(|path| expand_path(&app, path))
                .collect();
            if paths.is_empty() {
                SshAuth::Agent
            } else {
                SshAuth::KeyFiles {
                    paths,
                    passphrase: None,
                }
            }
        }
        AuthMethod::Password => {
            return Err(CommandError::new(
                "autenticação por senha ainda não configurada",
            ))
        }
    };

    let target = SshTarget {
        hostname: &host.hostname,
        port: host.port,
        username: &host.username,
        known_host_fingerprint: host.host_key_fingerprint.as_deref(),
    };

    let check = ssh::check_connection(&target, &auth).await?;
    state
        .inventory
        .record_connection(&id, &check.host_key_fingerprint)?;
    Ok(check)
}

fn expand_path(app: &AppHandle, path: &str) -> PathBuf {
    let trimmed = path.trim();
    if trimmed == "~" {
        if let Ok(home) = app.path().home_dir() {
            return home;
        }
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        if let Ok(home) = app.path().home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(trimmed)
}
