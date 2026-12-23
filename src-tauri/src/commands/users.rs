use cluster_buddy_core::system_users::{self, SystemUser};
use serde::Serialize;
use tauri::{AppHandle, State};

use super::{credentials::sudo_password, remote, CommandError};
use crate::AppState;

/// Users of a host plus the reason sudo status may be missing.
#[derive(Debug, Serialize)]
pub struct SystemUsersReport {
    pub users: Vec<SystemUser>,
    pub sudo_status_error: Option<String>,
}

const SUDO_STATUS_SCRIPT: &str = r###"for u in $(getent passwd | awk -F: '$3 >= 1000 && $7 !~ /(nologin|false)$/ {print $1}'); do
  echo "## $u"
  sudo -l -U "$u" 2>&1 || true
done"###;

/// Lists human users of the host and whether each one can use sudo.
#[tauri::command]
pub async fn list_system_users(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<SystemUsersReport, CommandError> {
    let host = state.inventory.get_host(&id)?;

    let base = remote::run(
        &app,
        &host,
        "getent passwd; echo '@@GROUP'; getent group",
        None,
    )
    .await?;
    let (passwd, group) = base
        .stdout
        .split_once("@@GROUP")
        .unwrap_or((&base.stdout, ""));
    let mut users = system_users::parse_users(passwd, group);

    let mut sudo_status_error = None;
    match sudo_password(&host.id) {
        Ok(password) => {
            let command = format!(
                "sudo -S -p '' bash -c {}",
                remote::shell_single_quote(SUDO_STATUS_SCRIPT)
            );
            let stdin = remote::sudo_stdin(password.as_str());
            match remote::run(&app, &host, &command, Some(stdin.as_slice())).await {
                Ok(output) => system_users::apply_sudo_status(&mut users, &output.stdout),
                Err(err) => sudo_status_error = Some(err.message),
            }
        }
        Err(err) => sudo_status_error = Some(err.message),
    }

    Ok(SystemUsersReport {
        users,
        sudo_status_error,
    })
}
