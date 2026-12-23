use cluster_buddy_core::{inventory::Host, system_users};
use serde::Serialize;
use tauri::{AppHandle, State};

use super::{
    credentials::sudo_password,
    remote::{self, RemoteOutput},
    CommandError,
};
use crate::AppState;

const MAX_MINUTES: u32 = 43_200; // 30 days
const GPASSWD: &str = "/usr/bin/gpasswd";

/// A sudo grant that expires through a systemd timer on the host.
#[derive(Debug, Clone, Serialize)]
pub struct TimedSudoGrant {
    pub username: String,
    pub active: bool,
    pub remaining_seconds: i64,
    pub expires_at: Option<String>,
}

/// Grants or revokes sudo (Debian `sudo` group) for a user on a host.
#[tauri::command]
pub async fn set_user_sudo(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
    username: String,
    enabled: bool,
) -> Result<(), CommandError> {
    require_valid_username(&username)?;
    let host = state.inventory.get_host(&host_id)?;

    run_sudo_script(&app, &host, &set_sudo_script(&username, enabled)).await?;

    let action = if enabled { "grant-sudo" } else { "revoke-sudo" };
    state.inventory.record_audit_event(
        action,
        &format!("{username}@{}", host.hostname),
        Some(&format!("host={}", host.label)),
    )?;

    Ok(())
}

/// Grants sudo now and schedules its revocation with a persistent timer.
#[tauri::command]
pub async fn grant_timed_sudo(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
    username: String,
    minutes: u32,
) -> Result<(), CommandError> {
    require_valid_username(&username)?;
    if minutes == 0 || minutes > MAX_MINUTES {
        return Err(CommandError::new(format!(
            "duração deve ser entre 1 e {MAX_MINUTES} minutos"
        )));
    }
    let host = state.inventory.get_host(&host_id)?;

    run_sudo_script(&app, &host, &grant_timed_script(&username, minutes)).await?;

    state.inventory.record_audit_event(
        "grant-timed-sudo",
        &format!("{username}@{}", host.hostname),
        Some(&format!("host={} minutes={minutes}", host.label)),
    )?;

    Ok(())
}

/// Cancels a pending timed grant and revokes sudo immediately.
#[tauri::command]
pub async fn cancel_timed_sudo(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
    username: String,
) -> Result<(), CommandError> {
    require_valid_username(&username)?;
    let host = state.inventory.get_host(&host_id)?;

    run_sudo_script(&app, &host, &cancel_timed_script(&username)).await?;

    state.inventory.record_audit_event(
        "revoke-timed-sudo",
        &format!("{username}@{}", host.hostname),
        Some(&format!("host={}", host.label)),
    )?;

    Ok(())
}

/// Lists the timed sudo grants configured on the host.
#[tauri::command]
pub async fn list_timed_sudo(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
) -> Result<Vec<TimedSudoGrant>, CommandError> {
    let host = state.inventory.get_host(&host_id)?;
    let output = remote::run(&app, &host, LIST_TIMED_SCRIPT, None).await?;
    Ok(parse_timed_grants(&output.stdout))
}

fn require_valid_username(username: &str) -> Result<(), CommandError> {
    if system_users::is_valid_username(username) {
        Ok(())
    } else {
        Err(CommandError::new("nome de usuário inválido"))
    }
}

/// Runs a shell script as root through the host's stored sudo password.
pub(crate) async fn run_sudo_script(
    app: &AppHandle,
    host: &Host,
    script: &str,
) -> Result<(), CommandError> {
    let command = format!("bash -c {}", remote::shell_single_quote(script));
    let output = run_sudo(app, host, &command).await?;
    ensure_success(output)
}

/// Fails when a remote command did not exit successfully.
pub(crate) fn ensure_success(output: RemoteOutput) -> Result<(), CommandError> {
    if output.exit_code != Some(0) {
        let detail = if output.stderr.trim().is_empty() {
            output.stdout
        } else {
            output.stderr
        };
        return Err(CommandError::new(format!(
            "operação falhou: {}",
            detail.trim()
        )));
    }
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

fn set_sudo_script(user: &str, enabled: bool) -> String {
    let flag = if enabled { "-a" } else { "-d" };
    let ignore_failure = if enabled { "" } else { " || true" };
    format!(
        r#"user='{user}'
unit="cluster-buddy-sudo-revoke-$user.timer"
if [ -f "/etc/systemd/system/$unit" ]; then
  systemctl disable --now "$unit" || true
  rm -f "/etc/systemd/system/$unit" "/etc/systemd/system/cluster-buddy-sudo-revoke-$user.service"
  systemctl daemon-reload
fi
gpasswd {flag} "$user" sudo{ignore_failure}
"#
    )
}

fn grant_timed_script(user: &str, minutes: u32) -> String {
    format!(
        r#"set -e
user='{user}'
minutes={minutes}
service="/etc/systemd/system/cluster-buddy-sudo-revoke-$user.service"
timer="/etc/systemd/system/cluster-buddy-sudo-revoke-$user.timer"
expiry=$(date -d "+$minutes minutes" '+%Y-%m-%d %H:%M:%S')
cat > "$service" <<EOF
[Unit]
Description=Cluster Buddy: revogar sudo temporario de $user

[Service]
Type=oneshot
ExecStart={GPASSWD} -d $user sudo
EOF
cat > "$timer" <<EOF
[Unit]
Description=Cluster Buddy: expiracao do sudo de $user

[Timer]
OnCalendar=$expiry
Persistent=true
Unit=cluster-buddy-sudo-revoke-$user.service

[Install]
WantedBy=timers.target
EOF
gpasswd -a "$user" sudo
systemctl daemon-reload
systemctl enable "cluster-buddy-sudo-revoke-$user.timer"
systemctl restart "cluster-buddy-sudo-revoke-$user.timer"
"#
    )
}

fn cancel_timed_script(user: &str) -> String {
    format!(
        r#"user='{user}'
unit="cluster-buddy-sudo-revoke-$user.timer"
if [ -f "/etc/systemd/system/$unit" ]; then
  systemctl disable --now "$unit" || true
  rm -f "/etc/systemd/system/$unit" "/etc/systemd/system/cluster-buddy-sudo-revoke-$user.service"
  systemctl daemon-reload
fi
gpasswd -d "$user" sudo || true
"#
    )
}

const LIST_TIMED_SCRIPT: &str = r###"
shopt -s nullglob
for timer in /etc/systemd/system/cluster-buddy-sudo-revoke-*.timer; do
  unit=$(basename "$timer")
  user=${unit#cluster-buddy-sudo-revoke-}
  user=${user%.timer}
  active=$(systemctl is-active "$unit" 2>/dev/null || true)
  next=$(systemctl show "$unit" -p NextElapseUSecRealtime --value 2>/dev/null || true)
  remaining=0
  if [ -n "$next" ]; then
    target=$(date -d "$next" +%s 2>/dev/null || echo 0)
    now=$(date +%s)
    remaining=$((target - now))
    if [ "$remaining" -lt 0 ]; then remaining=0; fi
  fi
  echo "## $user"
  echo "active=$active"
  echo "remaining=$remaining"
  echo "expires=$next"
done
"###;

fn parse_timed_grants(output: &str) -> Vec<TimedSudoGrant> {
    let mut grants = Vec::new();
    let mut current: Option<TimedSudoGrant> = None;

    for line in output.lines() {
        if let Some(name) = line.strip_prefix("## ") {
            if let Some(grant) = current.take() {
                grants.push(grant);
            }
            current = Some(TimedSudoGrant {
                username: name.trim().to_string(),
                active: false,
                remaining_seconds: 0,
                expires_at: None,
            });
        } else if let Some(grant) = current.as_mut() {
            if let Some(value) = line.strip_prefix("active=") {
                grant.active = value.trim() == "active";
            } else if let Some(value) = line.strip_prefix("remaining=") {
                grant.remaining_seconds = value.trim().parse().unwrap_or(0);
            } else if let Some(value) = line.strip_prefix("expires=") {
                let value = value.trim();
                if !value.is_empty() {
                    grant.expires_at = Some(value.to_string());
                }
            }
        }
    }

    if let Some(grant) = current {
        grants.push(grant);
    }
    grants
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_timed_grants() {
        let output = "## debian\nactive=active\nremaining=3600\nexpires=Wed 2026-12-23 18:00:00 -03\n## web\nactive=inactive\nremaining=0\nexpires=\n";

        let grants = parse_timed_grants(output);

        assert_eq!(grants.len(), 2);
        assert_eq!(grants[0].username, "debian");
        assert!(grants[0].active);
        assert_eq!(grants[0].remaining_seconds, 3600);
        assert_eq!(
            grants[0].expires_at.as_deref(),
            Some("Wed 2026-12-23 18:00:00 -03")
        );
        assert!(!grants[1].active);
        assert_eq!(grants[1].expires_at, None);
    }

    #[test]
    fn grant_script_uses_persistent_timer() {
        let script = grant_timed_script("debian", 60);

        assert!(script.contains("user='debian'"));
        assert!(script.contains("minutes=60"));
        assert!(script.contains("ExecStart=/usr/bin/gpasswd -d $user sudo"));
        assert!(script.contains("Persistent=true"));
        assert!(script.contains("gpasswd -a \"$user\" sudo"));
    }

    #[test]
    fn manual_toggle_cleans_up_timer() {
        let script = set_sudo_script("web", true);

        assert!(script.contains("cluster-buddy-sudo-revoke-$user.timer"));
        assert!(script.contains("gpasswd -a \"$user\" sudo"));
    }
}
