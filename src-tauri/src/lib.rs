mod commands;
mod device_key;
mod state;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        // Signed automatic updates from GitHub Releases (see docs/UPDATES.md).
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            // %APPDATA%\com.lexyfolio.app on Windows: private to the Windows user.
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            app.manage(state::AppState::new(dir));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_status,
            commands::create_vault,
            commands::unlock,
            commands::unlock_with_recovery,
            commands::lock,
            commands::change_pin,
            commands::export_backup,
            commands::restore_backup,
            commands::data_folder,
            commands::get_profile,
            commands::set_profile_name,
            commands::get_overview,
            commands::get_history,
            commands::list_categories,
            commands::add_category,
            commands::create_account,
            commands::update_account,
            commands::delete_account,
            commands::list_assets,
            commands::upsert_asset,
            commands::add_transaction,
            commands::delete_transaction,
            commands::list_transactions,
            commands::get_positions,
            commands::set_price,
            commands::refresh_prices,
            commands::search_coins,
            commands::get_auto_update,
            commands::set_auto_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running LexyFolio");
}
