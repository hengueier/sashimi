mod commands;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use cluster_buddy_core::Inventory;
use tauri::Manager;
use tokio::sync::watch;

/// Shared state available to IPC commands.
pub struct AppState {
    pub inventory: Inventory,
    /// Cancellation senders for command runs in progress, keyed by run id.
    pub runs: Arc<Mutex<HashMap<String, watch::Sender<bool>>>>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let inventory = Inventory::open(data_dir.join("cluster-buddy.db"))?;
            app.manage(AppState {
                inventory,
                runs: Arc::new(Mutex::new(HashMap::new())),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::inventory::list_hosts,
            commands::inventory::get_host,
            commands::inventory::create_host,
            commands::inventory::update_host,
            commands::inventory::delete_host,
            commands::inventory::delete_hosts,
            commands::credentials::set_sudo_password,
            commands::credentials::clear_sudo_password,
            commands::credentials::has_sudo_password,
            commands::users::list_system_users,
            commands::sudo::set_user_sudo,
            commands::sudo::grant_timed_sudo,
            commands::sudo::cancel_timed_sudo,
            commands::sudo::list_timed_sudo,
            commands::scheduler::list_remote_jobs,
            commands::scheduler::create_remote_job,
            commands::scheduler::cancel_remote_job,
            commands::scheduler::run_remote_job_now,
            commands::scheduler::remote_job_logs,
            commands::ssh::check_host,
            commands::runner::start_command_run,
            commands::runner::cancel_command_run,
            commands::ssh_config::read_ssh_config,
            commands::ssh_config::export_ssh_config,
            commands::ssh_config::save_ssh_config_export,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
