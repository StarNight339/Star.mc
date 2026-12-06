mod accounts;
mod auth;
mod cleanup;
mod commands;
mod crash;
mod curseforge;
mod download;
mod error;
mod images;
mod install;
mod instance;
mod java;
mod launch;
mod loaders;
mod modpack;
mod modrinth;
mod mojang;
mod paths;
mod projects;
mod progress;
mod rules;
mod secure;
mod server;
mod settings;
mod worlds;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // ต้องมาก่อน plugin อื่น: เปิด launcher ซ้ำ → ดึงหน้าต่างเดิมขึ้นมาแทน
        // (สองตัวพร้อมกันจะแย่งกันเขียน instances/accounts และเปิดเกมซ้อนกันได้)
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        // จำขนาด/ตำแหน่งหน้าต่างไว้เปิดครั้งหน้า
        .plugin(tauri_plugin_window_state::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        // อัปเดต launcher เอง: อ่าน latest.json จาก GitHub Releases แล้วตรวจลายเซ็นก่อนติดตั้ง
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(commands::AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::list_versions,
            commands::list_loader_versions,
            commands::list_instances,
            commands::create_instance,
            commands::update_instance,
            commands::duplicate_instance,
            commands::delete_instance,
            commands::pick_modpack_file,
            commands::import_modpack,
            commands::sync_instance,
            commands::list_export_entries,
            commands::pick_export_path,
            commands::export_modpack,
            commands::list_worlds,
            commands::list_backups,
            commands::backup_world,
            commands::restore_backup,
            commands::delete_backup,
            commands::open_backups_folder,
            commands::scan_cleanup,
            commands::run_cleanup,
            commands::open_instance_folder,
            commands::open_data_folder,
            commands::get_settings,
            commands::save_settings,
            commands::pick_image,
            commands::set_background,
            commands::clear_background,
            commands::set_instance_icon,
            commands::clear_instance_icon,
            commands::system_info,
            commands::detect_javas,
            commands::check_java,
            commands::launch_instance,
            commands::stop_game,
            commands::search_mods,
            commands::list_mods,
            commands::install_mod,
            commands::project_detail,
            commands::project_versions,
            commands::project_readme,
            commands::curseforge_available,
            commands::search_modpacks,
            commands::install_modpack,
            commands::update_mod,
            commands::update_all_mods,
            commands::set_mod_enabled,
            commands::remove_mod,
            commands::ping_server,
            commands::list_accounts,
            commands::login_microsoft,
            commands::cancel_login,
            commands::remove_account,
            commands::set_active_account,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
