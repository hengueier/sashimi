use base64::prelude::{Engine as _, BASE64_STANDARD};
use serde::Serialize;
use tauri::{AppHandle, State};

use super::{
    remote,
    sudo::{ensure_success, run_sudo, run_sudo_script},
    CommandError,
};
use crate::AppState;

/// A one-off command scheduled on the host through a systemd timer.
#[derive(Debug, Clone, Serialize)]
pub struct RemoteJob {
    pub id: String,
    pub name: String,
    pub command: String,
    pub calendar: String,
    pub active: bool,
    pub next_run: Option<String>,
    pub last_result: Option<String>,
}

/// Lists the scheduled jobs of a host.
#[tauri::command]
pub async fn list_remote_jobs(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
) -> Result<Vec<RemoteJob>, CommandError> {
    let host = state.inventory.get_host(&host_id)?;
    let output = remote::run(&app, &host, LIST_JOBS_SCRIPT, None).await?;
    Ok(parse_jobs(&output.stdout))
}

/// Schedules a one-off command. `run_at` is a Unix timestamp (seconds).
#[tauri::command]
pub async fn create_remote_job(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
    name: String,
    command: String,
    run_at: i64,
) -> Result<String, CommandError> {
    if command.trim().is_empty() {
        return Err(CommandError::new("comando vazio"));
    }
    let now = now_secs();
    if run_at <= now + 30 {
        return Err(CommandError::new("agende para pelo menos 30 segundos no futuro"));
    }
    if run_at > now + 10 * 365 * 24 * 3600 {
        return Err(CommandError::new("data muito distante"));
    }

    let host = state.inventory.get_host(&host_id)?;
    if !valid_account_name(&host.username) {
        return Err(CommandError::new("usuário SSH inválido para agendamento"));
    }

    let job_id = uuid::Uuid::new_v4().to_string();
    let name = sanitize_name(&name);
    let script = create_job_script(&job_id, &host.username, &name, &command, run_at);
    run_sudo_script(&app, &host, &script).await?;

    state.inventory.record_audit_event(
        "schedule-job",
        &format!("{job_id}@{}", host.hostname),
        Some(&format!("host={} run_at={run_at}", host.label)),
    )?;

    Ok(job_id)
}

/// Cancels a scheduled job and removes its units.
#[tauri::command]
pub async fn cancel_remote_job(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
    job_id: String,
) -> Result<(), CommandError> {
    if !valid_job_id(&job_id) {
        return Err(CommandError::new("id de job inválido"));
    }
    let host = state.inventory.get_host(&host_id)?;
    run_sudo_script(&app, &host, &cancel_job_script(&job_id, &host.username)).await?;

    state.inventory.record_audit_event(
        "cancel-job",
        &format!("{job_id}@{}", host.hostname),
        Some(&format!("host={}", host.label)),
    )?;

    Ok(())
}

/// Runs a scheduled job immediately.
#[tauri::command]
pub async fn run_remote_job_now(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
    job_id: String,
) -> Result<(), CommandError> {
    if !valid_job_id(&job_id) {
        return Err(CommandError::new("id de job inválido"));
    }
    let host = state.inventory.get_host(&host_id)?;
    let output = run_sudo(
        &app,
        &host,
        &format!("systemctl start cluster-buddy-job-{job_id}.service"),
    )
    .await?;
    ensure_success(output)
}

/// Returns the recent journal output of a scheduled job.
#[tauri::command]
pub async fn remote_job_logs(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
    job_id: String,
) -> Result<String, CommandError> {
    if !valid_job_id(&job_id) {
        return Err(CommandError::new("id de job inválido"));
    }
    let host = state.inventory.get_host(&host_id)?;
    let output = run_sudo(
        &app,
        &host,
        &format!("journalctl -u cluster-buddy-job-{job_id}.service --no-pager -n 200"),
    )
    .await?;

    let mut logs = output.stdout;
    if !output.stderr.trim().is_empty() {
        if !logs.is_empty() {
            logs.push('\n');
        }
        logs.push_str(&output.stderr);
    }
    Ok(logs)
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn valid_job_id(id: &str) -> bool {
    (8..=64).contains(&id.len())
        && id
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
}

fn valid_account_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && !name.starts_with('-')
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '-'))
}

fn sanitize_name(name: &str) -> String {
    let sanitized: String = name
        .chars()
        .filter(|ch| !ch.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(80)
        .collect();
    if sanitized.is_empty() {
        "job".to_string()
    } else {
        sanitized
    }
}

fn create_job_script(id: &str, user: &str, name: &str, command: &str, epoch: i64) -> String {
    let command_b64 = BASE64_STANDARD.encode(command.as_bytes());
    let name_b64 = BASE64_STANDARD.encode(name.as_bytes());

    format!(
        r###"set -e
id='{id}'
epoch={epoch}
user='{user}'
admin_home=$(getent passwd "$user" | cut -d: -f6)
dir="$admin_home/.local/share/cluster-buddy/jobs"
install -d -o "$user" -g "$user" -m 700 "$dir"
printf '#!/bin/bash\n' > "$dir/$id.sh"
echo '{command_b64}' | base64 -d >> "$dir/$id.sh"
chown "$user:$user" "$dir/$id.sh"
chmod 700 "$dir/$id.sh"
name=$(echo '{name_b64}' | base64 -d | tr -d '\r\n' | head -c 80)
calendar=$(date -d "@$epoch" '+%Y-%m-%d %H:%M:%S')
cat > "/etc/systemd/system/cluster-buddy-job-$id.service" <<EOF
[Unit]
Description=Cluster Buddy job: $name

[Service]
Type=oneshot
User=$user
ExecStart=/bin/bash $dir/$id.sh
EOF
cat > "/etc/systemd/system/cluster-buddy-job-$id.timer" <<EOF
[Unit]
Description=Cluster Buddy timer: $name

[Timer]
OnCalendar=$calendar
Persistent=true
Unit=cluster-buddy-job-$id.service

[Install]
WantedBy=timers.target
EOF
systemctl daemon-reload
systemctl enable "cluster-buddy-job-$id.timer"
systemctl start "cluster-buddy-job-$id.timer"
"###
    )
}

fn cancel_job_script(id: &str, user: &str) -> String {
    format!(
        r###"id='{id}'
user='{user}'
admin_home=$(getent passwd "$user" | cut -d: -f6)
systemctl disable --now "cluster-buddy-job-$id.timer" || true
systemctl stop "cluster-buddy-job-$id.service" || true
rm -f "/etc/systemd/system/cluster-buddy-job-$id.service" "/etc/systemd/system/cluster-buddy-job-$id.timer" "$admin_home/.local/share/cluster-buddy/jobs/$id.sh"
systemctl daemon-reload
"###
    )
}

const LIST_JOBS_SCRIPT: &str = r###"
shopt -s nullglob
for timer in /etc/systemd/system/cluster-buddy-job-*.timer; do
  unit=$(basename "$timer")
  id=${unit#cluster-buddy-job-}
  id=${id%.timer}
  service="/etc/systemd/system/cluster-buddy-job-$id.service"
  script="$HOME/.local/share/cluster-buddy/jobs/$id.sh"
  echo "## $id"
  if [ -f "$service" ]; then
    sed -n 's/^Description=Cluster Buddy job: //p' "$service" | head -n1 | sed 's/^/name=/'
  fi
  sed -n 's/^OnCalendar=//p' "$timer" | head -n1 | sed 's/^/calendar=/'
  echo "active=$(systemctl is-active "cluster-buddy-job-$id.timer" 2>/dev/null || true)"
  echo "next=$(systemctl show "cluster-buddy-job-$id.timer" -p NextElapseUSecRealtime --value 2>/dev/null || true)"
  echo "result=$(systemctl show "cluster-buddy-job-$id.service" -p Result --value 2>/dev/null || true)"
  if [ -f "$script" ]; then
    echo "command=$(sed '1d' "$script" | head -c 4000 | base64 -w0)"
  fi
done
"###;

fn parse_jobs(output: &str) -> Vec<RemoteJob> {
    let mut jobs = Vec::new();
    let mut current: Option<RemoteJob> = None;

    for line in output.lines() {
        if let Some(id) = line.strip_prefix("## ") {
            if let Some(job) = current.take() {
                jobs.push(job);
            }
            current = Some(RemoteJob {
                id: id.trim().to_string(),
                name: String::new(),
                command: String::new(),
                calendar: String::new(),
                active: false,
                next_run: None,
                last_result: None,
            });
        } else if let Some(job) = current.as_mut() {
            if let Some(value) = line.strip_prefix("name=") {
                job.name = value.to_string();
            } else if let Some(value) = line.strip_prefix("calendar=") {
                job.calendar = value.to_string();
            } else if let Some(value) = line.strip_prefix("active=") {
                job.active = value.trim() == "active";
            } else if let Some(value) = line.strip_prefix("next=") {
                let value = value.trim();
                if !value.is_empty() {
                    job.next_run = Some(value.to_string());
                }
            } else if let Some(value) = line.strip_prefix("result=") {
                let value = value.trim();
                if !value.is_empty() {
                    job.last_result = Some(value.to_string());
                }
            } else if let Some(value) = line.strip_prefix("command=") {
                job.command = BASE64_STANDARD
                    .decode(value.trim())
                    .map(|bytes| String::from_utf8_lossy(&bytes).to_string())
                    .unwrap_or_default();
            }
        }
    }

    if let Some(job) = current {
        jobs.push(job);
    }
    jobs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_job_listing() {
        let command = BASE64_STANDARD.encode(b"uptime && df -h");
        let output = format!(
            "## job-1\nname=backup diário\ncalendar=2026-12-23 18:00:00\nactive=active\nnext=Wed 2026-12-23 18:00:00 -03\nresult=success\ncommand={command}\n"
        );

        let jobs = parse_jobs(&output);

        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].id, "job-1");
        assert_eq!(jobs[0].name, "backup diário");
        assert!(jobs[0].active);
        assert_eq!(jobs[0].command, "uptime && df -h");
        assert_eq!(jobs[0].last_result.as_deref(), Some("success"));
    }

    #[test]
    fn sanitizes_names_and_validates_ids() {
        assert_eq!(sanitize_name("  meu job\nmalicioso  "), "meu jobmalicioso");
        assert_eq!(sanitize_name("   "), "job");
        assert!(valid_job_id("550e8400-e29b-41d4-a716-446655440000"));
        assert!(!valid_job_id("../../etc/passwd"));
        assert!(valid_account_name("debian"));
        assert!(!valid_account_name("debian;rm"));
    }

    #[test]
    fn create_script_embeds_command_safely() {
        let script = create_job_script("abc-123", "debian", "teste", "echo 'oi'; reboot", 1_800_000_000);

        let encoded = BASE64_STANDARD.encode(b"echo 'oi'; reboot");
        assert!(script.contains(&encoded));
        assert!(!script.contains("reboot\n"));
        assert!(script.contains("Persistent=true"));
        assert!(script.contains("User=$user"));
        assert!(script.contains("install -d -o \"$user\""));
    }
}
