mod commands;

use cluster_buddy_core::Inventory;
use tauri::Manager;

/// Shared state available to IPC commands.
pub struct AppState {
    pub inventory: Inventory,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let inventory = Inventory::open(data_dir.join("cluster-buddy.db"))?;
            app.manage(AppState { inventory });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::inventory::list_hosts,
            commands::inventory::get_host,
            commands::inventory::create_host,
            commands::inventory::update_host,
            commands::inventory::delete_host,
            commands::inventory::delete_hosts,
            commands::ssh::check_host,
            commands::ssh_config::read_ssh_config,
            commands::ssh_config::export_ssh_config,
            commands::ssh_config::save_ssh_config_export,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
