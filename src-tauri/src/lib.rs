mod accounts;
mod auth;
mod commands;
mod download;
mod error;
mod install;
mod instance;
mod java;
mod launch;
mod loaders;
mod mojang;
mod paths;
mod progress;
mod rules;
mod secure;
mod settings;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(commands::AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::list_versions,
            commands::list_loader_versions,
            commands::list_instances,
            commands::create_instance,
            commands::update_instance,
            commands::delete_instance,
            commands::open_instance_folder,
            commands::open_data_folder,
            commands::get_settings,
            commands::save_settings,
            commands::system_info,
            commands::detect_javas,
            commands::check_java,
            commands::launch_instance,
            commands::list_accounts,
            commands::login_microsoft,
            commands::cancel_login,
            commands::remove_account,
            commands::set_active_account,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
