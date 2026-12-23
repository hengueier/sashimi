use tauri::State;
use zeroize::Zeroizing;

use super::CommandError;
use crate::AppState;

const KEYRING_SERVICE: &str = "dev.sashimi.desktop";

#[tauri::command]
pub fn set_sudo_password(
    state: State<'_, AppState>,
    id: String,
    password: String,
) -> Result<(), CommandError> {
    store_secret(state.inner(), &id, "sudo", password)
}

#[tauri::command]
pub fn clear_sudo_password(state: State<'_, AppState>, id: String) -> Result<(), CommandError> {
    clear_secret(state.inner(), &id, "sudo")
}

#[tauri::command]
pub fn has_sudo_password(state: State<'_, AppState>, id: String) -> Result<bool, CommandError> {
    has_secret(state.inner(), &id, "sudo")
}

#[tauri::command]
pub fn set_ssh_password(
    state: State<'_, AppState>,
    id: String,
    password: String,
) -> Result<(), CommandError> {
    store_secret(state.inner(), &id, "ssh", password)
}

#[tauri::command]
pub fn clear_ssh_password(state: State<'_, AppState>, id: String) -> Result<(), CommandError> {
    clear_secret(state.inner(), &id, "ssh")
}

#[tauri::command]
pub fn has_ssh_password(state: State<'_, AppState>, id: String) -> Result<bool, CommandError> {
    has_secret(state.inner(), &id, "ssh")
}

pub(crate) fn sudo_password(host_id: &str) -> Result<Zeroizing<String>, CommandError> {
    read_secret(host_id, "sudo", "senha de sudo")
}

pub(crate) fn ssh_password(host_id: &str) -> Result<Zeroizing<String>, CommandError> {
    read_secret(host_id, "ssh", "senha SSH")
}

fn host_entry(host_id: &str, kind: &str) -> Result<keyring::Entry, CommandError> {
    keyring::Entry::new(KEYRING_SERVICE, &format!("{host_id}:{kind}"))
        .map_err(|err| CommandError::new(format!("keyring indisponível: {err}")))
}

fn store_secret(
    state: &AppState,
    id: &str,
    kind: &str,
    secret: String,
) -> Result<(), CommandError> {
    state.inventory.get_host(id)?;
    let secret = Zeroizing::new(secret);
    host_entry(id, kind)?
        .set_password(secret.as_str())
        .map_err(|err| CommandError::new(format!("falha ao gravar no keyring: {err}")))
}

fn clear_secret(state: &AppState, id: &str, kind: &str) -> Result<(), CommandError> {
    state.inventory.get_host(id)?;
    match host_entry(id, kind)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(err) => Err(CommandError::new(format!(
            "falha ao remover do keyring: {err}"
        ))),
    }
}

fn has_secret(state: &AppState, id: &str, kind: &str) -> Result<bool, CommandError> {
    state.inventory.get_host(id)?;
    match host_entry(id, kind)?.get_password().map(Zeroizing::new) {
        Ok(_) => Ok(true),
        Err(keyring::Error::NoEntry) => Ok(false),
        Err(err) => Err(CommandError::new(format!(
            "falha ao ler do keyring: {err}"
        ))),
    }
}

fn read_secret(host_id: &str, kind: &str, label: &str) -> Result<Zeroizing<String>, CommandError> {
    match host_entry(host_id, kind)?.get_password().map(Zeroizing::new) {
        Ok(secret) => Ok(secret),
        Err(keyring::Error::NoEntry) => Err(CommandError::new(format!(
            "{label} não configurada para esta máquina"
        ))),
        Err(err) => Err(CommandError::new(format!(
            "falha ao ler do keyring: {err}"
        ))),
    }
}
