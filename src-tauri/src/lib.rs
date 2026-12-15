mod commands;
mod fsx;
mod riot;
mod session;
mod store;

use commands::AppState;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};
use store::Paths;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let local = std::env::var("LOCALAPPDATA").map(PathBuf::from)?;
            let paths = Paths {
                riot_data: local.join(r"Riot Games\Riot Client\Data"),
                profiles: data_dir.join("profiles"),
                settings: data_dir.join("settings.json"),
            };
            std::fs::create_dir_all(&paths.profiles)?;
            paths.repair();
            paths.import_legacy();
            app.manage(AppState {
                paths: Arc::new(paths),
                busy: Mutex::new(()),
                session_gen: Default::default(),
            });
            // Refresh the signed-in account's saved copy while Riot is closed.
            // Copying the session folder is slow, so keep it off the startup path;
            // holding `busy` keeps a switch from racing it.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let st = handle.state::<AppState>();
                let Ok(_busy) = st.busy.lock() else { return };
                if !riot::riot_running() {
                    let _ = st.paths.save_current(false, None);
                }
            });
            // The page shows the window after its first paint; this is only a
            // fallback in case the frontend never gets that far.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(3));
                if let Some(w) = handle.get_webview_window("main") {
                    if !w.is_visible().unwrap_or(true) {
                        let _ = w.show();
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::save_current,
            commands::switch_account,
            commands::begin_add_account,
            commands::open_riot_client,
            commands::rename_account,
            commands::set_account_game,
            commands::remove_account,
            commands::set_settings,
            commands::open_profiles_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
