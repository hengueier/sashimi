use std::path::{Path, PathBuf};

use cluster_buddy_core::ssh_config::{self, SshConfigEntry};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use super::CommandError;
use crate::AppState;

/// Parsed contents of the user's OpenSSH client config.
#[derive(Debug, Serialize)]
pub struct SshConfigPreview {
    pub path: String,
    pub entries: Vec<SshConfigEntry>,
}

#[tauri::command]
pub fn read_ssh_config(app: AppHandle) -> Result<SshConfigPreview, CommandError> {
    let home = app.path().home_dir()?;
    let path = home.join(".ssh").join("config");
    let entries = match ssh_config::parse_file(&path, &home) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(err) => return Err(err.into()),
    };

    Ok(SshConfigPreview {
        path: path.display().to_string(),
        entries,
    })
}

#[tauri::command]
pub fn export_ssh_config(state: State<'_, AppState>) -> Result<String, CommandError> {
    let hosts = state.inventory.list_hosts()?;
    Ok(ssh_config::render(&hosts))
}

#[tauri::command]
pub fn save_ssh_config_export(
    app: AppHandle,
    content: String,
    path: String,
) -> Result<String, CommandError> {
    let target = resolve_path(&app, &path)?;
    write_private_file(&target, &content)?;
    Ok(target.display().to_string())
}

fn resolve_path(app: &AppHandle, path: &str) -> Result<PathBuf, CommandError> {
    let home = app.path().home_dir()?;
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(CommandError::new("informe um caminho para salvar"));
    }

    let expanded = if trimmed == "~" {
        home.clone()
    } else if let Some(rest) = trimmed.strip_prefix("~/") {
        home.join(rest)
    } else {
        PathBuf::from(trimmed)
    };

    Ok(if expanded.is_absolute() {
        expanded
    } else {
        home.join(expanded)
    })
}

fn write_private_file(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    // Write to a sibling temp file, restrict permissions, then rename atomically.
    let temp = path.with_extension("tmp-cluster-buddy");
    std::fs::write(&temp, content)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&temp)?.permissions();
        perms.set_mode(0o600);
        std::fs::set_permissions(&temp, perms)?;
    }

    std::fs::rename(&temp, path)
}
