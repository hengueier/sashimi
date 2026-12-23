use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
};

use cluster_buddy_core::{
    inventory::Host,
    ssh::{self, CommandStream},
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::{watch, Semaphore};

use super::{ssh::build_auth, CommandError};
use crate::AppState;

const RUN_EVENT: &str = "command-run";
const MAX_CONCURRENT_HOSTS: usize = 4;
const MAX_OUTPUT_BYTES: usize = 512 * 1024;

/// Events emitted while a command run progresses.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum RunEvent {
    Started {
        run_id: String,
        total: usize,
    },
    HostStarted {
        run_id: String,
        host_id: String,
        label: String,
    },
    HostOutput {
        run_id: String,
        host_id: String,
        stream: StreamKind,
        chunk: String,
    },
    HostFinished {
        run_id: String,
        host_id: String,
        exit_code: Option<u32>,
        duration_ms: u64,
        error: Option<String>,
    },
    Finished {
        run_id: String,
    },
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum StreamKind {
    Stdout,
    Stderr,
}

/// Starts a command run in the background and returns its id immediately.
/// Progress is delivered through the `command-run` event.
#[tauri::command]
pub fn start_command_run(
    app: AppHandle,
    state: State<'_, AppState>,
    run_id: String,
    host_ids: Vec<String>,
    command: String,
) -> Result<String, CommandError> {
    if run_id.trim().is_empty() {
        return Err(CommandError::new("run id vazio"));
    }
    if command.trim().is_empty() {
        return Err(CommandError::new("comando vazio"));
    }

    let hosts: Vec<Host> = host_ids
        .iter()
        .map(|id| state.inventory.get_host(id))
        .collect::<Result<_, _>>()?;
    if hosts.is_empty() {
        return Err(CommandError::new("selecione ao menos uma máquina"));
    }

    let (cancel_tx, cancel_rx) = watch::channel(false);
    {
        let mut runs = state
            .runs
            .lock()
            .map_err(|_| CommandError::new("lock envenenado"))?;
        if runs.contains_key(&run_id) {
            return Err(CommandError::new("execução já em andamento"));
        }
        runs.insert(run_id.clone(), cancel_tx);
    }

    let runs = Arc::clone(&state.runs);
    let run_id_for_task = run_id.clone();
    tauri::async_runtime::spawn(async move {
        execute_run(app, hosts, command, run_id_for_task, cancel_rx, runs).await;
    });

    Ok(run_id)
}

/// Requests cancellation of a running command run.
#[tauri::command]
pub fn cancel_command_run(
    state: State<'_, AppState>,
    run_id: String,
) -> Result<(), CommandError> {
    let runs = state
        .runs
        .lock()
        .map_err(|_| CommandError::new("lock envenenado"))?;
    if let Some(sender) = runs.get(&run_id) {
        let _ = sender.send(true);
    }
    Ok(())
}

async fn execute_run(
    app: AppHandle,
    hosts: Vec<Host>,
    command: String,
    run_id: String,
    cancel: watch::Receiver<bool>,
    runs: Arc<Mutex<HashMap<String, watch::Sender<bool>>>>,
) {
    let total = hosts.len();
    emit(
        &app,
        RunEvent::Started {
            run_id: run_id.clone(),
            total,
        },
    );

    let semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT_HOSTS));
    let mut tasks = Vec::with_capacity(total);
    for host in hosts {
        let app = app.clone();
        let run_id = run_id.clone();
        let command = command.clone();
        let cancel = cancel.clone();
        let semaphore = Arc::clone(&semaphore);
        tasks.push(tauri::async_runtime::spawn(async move {
            let Ok(_permit) = semaphore.acquire().await else {
                return;
            };
            run_on_host(app, run_id, host, command, cancel).await;
        }));
    }

    for task in tasks {
        let _ = task.await;
    }

    emit(
        &app,
        RunEvent::Finished {
            run_id: run_id.clone(),
        },
    );
    if let Ok(mut runs) = runs.lock() {
        runs.remove(&run_id);
    }
}

async fn run_on_host(
    app: AppHandle,
    run_id: String,
    host: Host,
    command: String,
    mut cancel: watch::Receiver<bool>,
) {
    emit(
        &app,
        RunEvent::HostStarted {
            run_id: run_id.clone(),
            host_id: host.id.clone(),
            label: host.label.clone(),
        },
    );

    let auth = match build_auth(&app, &host) {
        Ok(auth) => auth,
        Err(err) => {
            finish(&app, &run_id, &host.id, None, 0, Some(err.message));
            return;
        }
    };
    let target = super::ssh::build_target(&host);

    let emitted = Arc::new(AtomicUsize::new(0));
    let truncated = Arc::new(AtomicBool::new(false));
    let app_for_chunks = app.clone();
    let run_id_for_chunks = run_id.clone();
    let host_id_for_chunks = host.id.clone();
    let emitted_for_chunks = Arc::clone(&emitted);
    let truncated_for_chunks = Arc::clone(&truncated);

    let result = ssh::exec_command_streaming(
        &target,
        &auth,
        &command,
        None,
        &mut cancel,
        move |stream, data| {
            let already = emitted_for_chunks.fetch_add(data.len(), Ordering::Relaxed);
            if already >= MAX_OUTPUT_BYTES {
                truncated_for_chunks.store(true, Ordering::Relaxed);
                return;
            }
            let slice = &data[..data.len().min(MAX_OUTPUT_BYTES - already)];
            emit(
                &app_for_chunks,
                RunEvent::HostOutput {
                    run_id: run_id_for_chunks.clone(),
                    host_id: host_id_for_chunks.clone(),
                    stream: match stream {
                        CommandStream::Stdout => StreamKind::Stdout,
                        CommandStream::Stderr => StreamKind::Stderr,
                    },
                    chunk: String::from_utf8_lossy(slice).to_string(),
                },
            );
        },
    )
    .await;

    match result {
        Ok(result) => {
            if truncated.load(Ordering::Relaxed) {
                emit(
                    &app,
                    RunEvent::HostOutput {
                        run_id: run_id.clone(),
                        host_id: host.id.clone(),
                        stream: StreamKind::Stderr,
                        chunk: "\n[saída truncada]\n".to_string(),
                    },
                );
            }
            finish(
                &app,
                &run_id,
                &host.id,
                result.exit_code,
                result.duration_ms,
                None,
            );
        }
        Err(err) => finish(&app, &run_id, &host.id, None, 0, Some(err.to_string())),
    }
}

fn finish(
    app: &AppHandle,
    run_id: &str,
    host_id: &str,
    exit_code: Option<u32>,
    duration_ms: u64,
    error: Option<String>,
) {
    emit(
        app,
        RunEvent::HostFinished {
            run_id: run_id.to_string(),
            host_id: host_id.to_string(),
            exit_code,
            duration_ms,
            error,
        },
    );
}

fn emit(app: &AppHandle, event: RunEvent) {
    let _ = app.emit(RUN_EVENT, event);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_events_serialize_with_camel_case_fields() {
        let event = RunEvent::HostOutput {
            run_id: "run-1".into(),
            host_id: "host-1".into(),
            stream: StreamKind::Stdout,
            chunk: "ok".into(),
        };

        let json = serde_json::to_value(&event).unwrap();

        assert_eq!(json["type"], "hostOutput");
        assert_eq!(json["runId"], "run-1");
        assert_eq!(json["hostId"], "host-1");
        assert_eq!(json["stream"], "stdout");
    }
}
