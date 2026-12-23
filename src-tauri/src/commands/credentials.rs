use tauri::State;
use zeroize::Zeroizing;

use super::CommandError;
use crate::AppState;

const KEYRING_SERVICE: &str = "dev.clusterbuddy.desktop";

fn sudo_entry(host_id: &str) -> Result<keyring::Entry, CommandError> {
    keyring::Entry::new(KEYRING_SERVICE, &format!("{host_id}:sudo"))
        .map_err(|err| CommandError::new(format!("keyring indisponível: {err}")))
}

/// Stores the sudo password for a host in the OS keyring.
#[tauri::command]
pub fn set_sudo_password(
    state: State<'_, AppState>,
    id: String,
    password: String,
) -> Result<(), CommandError> {
    state.inventory.get_host(&id)?;
    let password = Zeroizing::new(password);
    sudo_entry(&id)?
        .set_password(password.as_str())
        .map_err(|err| CommandError::new(format!("falha ao gravar no keyring: {err}")))
}

/// Removes the stored sudo password for a host.
#[tauri::command]
pub fn clear_sudo_password(state: State<'_, AppState>, id: String) -> Result<(), CommandError> {
    state.inventory.get_host(&id)?;
    match sudo_entry(&id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(err) => Err(CommandError::new(format!(
            "falha ao remover do keyring: {err}"
        ))),
    }
}

/// Reports whether a sudo password is stored for the host, without exposing it.
#[tauri::command]
pub fn has_sudo_password(state: State<'_, AppState>, id: String) -> Result<bool, CommandError> {
    state.inventory.get_host(&id)?;
    match sudo_entry(&id)?.get_password().map(Zeroizing::new) {
        Ok(_) => Ok(true),
        Err(keyring::Error::NoEntry) => Ok(false),
        Err(err) => Err(CommandError::new(format!(
            "falha ao ler do keyring: {err}"
        ))),
    }
}

/// Retrieves the sudo password for privileged operations.
pub(crate) fn sudo_password(host_id: &str) -> Result<Zeroizing<String>, CommandError> {
    match sudo_entry(host_id)?.get_password().map(Zeroizing::new) {
        Ok(password) => Ok(password),
        Err(keyring::Error::NoEntry) => Err(CommandError::new(
            "senha de sudo não configurada para esta máquina",
        )),
        Err(err) => Err(CommandError::new(format!(
            "falha ao ler do keyring: {err}"
        ))),
    }
}
