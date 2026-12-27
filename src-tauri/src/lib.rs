mod commands;
mod compat;
mod fsx;
mod journal;
mod locks;
mod redact;
mod riot;
mod session;
mod store;

use commands::AppState;
use log::LevelFilter;
use std::{
    hash::{BuildHasher, Hasher},
    path::PathBuf,
};
use store::Paths;
use tauri::Manager;
use tauri_plugin_log::{RotationStrategy, Target, TargetKind};

/// A random per-install salt for `redact::id`, as 16 hex digits. Std's
/// `RandomState` is seeded randomly per process; time and pid are mixed in
/// for good measure.
fn new_salt() -> String {
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default(),
    );
    h.write_u32(std::process::id());
    format!("{:016x}", h.finish())
}

/// Loads the install salt, creating it on first run, and hands it to `redact`.
fn apply_salt(paths: &Paths) {
    let mut settings = paths.settings();
    let salt = match settings.install_salt.clone() {
        Some(s) => s,
        None => {
            let s = new_salt();
            settings.install_salt = Some(s.clone());
            if let Err(e) = paths.write_settings(&settings) {
                log::warn!("Couldn't save the install salt: {}", redact::scrub(&e, &[]));
            }
            s
        }
    };
    redact::set_salt(&salt);
}

fn log_plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    let mut builder = tauri_plugin_log::Builder::new()
        .clear_targets()
        .target(Target::new(TargetKind::LogDir {
            file_name: Some(commands::LOG_NAME.into()),
        }))
        .max_file_size(1_000_000)
        .rotation_strategy(RotationStrategy::KeepSome(1))
        .level(LevelFilter::Info);
    for noisy in ["ureq", "rustls", "tao", "tauri", "hyper", "tungstenite"] {
        builder = builder.level_for(noisy, LevelFilter::Warn);
    }
    if cfg!(debug_assertions) {
        builder = builder.target(Target::new(TargetKind::Stdout));
    }
    builder.build()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // First, so a second launch hands over before anything else starts.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(log_plugin())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            log::info!("Switcher {} starting", app.package_info().version);
            let data_dir = app.path().app_data_dir()?;
            let local = std::env::var("LOCALAPPDATA").map(PathBuf::from)?;
            let paths = Paths {
                riot_data: local.join(r"Riot Games\Riot Client\Data"),
                profiles: data_dir.join("profiles"),
                settings: data_dir.join("settings.json"),
                journal: data_dir.join("journal.json"),
                trash: data_dir.join("profiles").join(".trash"),
            };
            std::fs::create_dir_all(&paths.profiles)?;
            apply_salt(&paths);
            // Before anything can start Riot, so it can't recreate `Data` first.
            paths.repair();
            let recovered = paths.recover_meta();
            if !recovered.is_empty() {
                log::warn!(
                    "Rebuilt missing details for {} saved account(s)",
                    recovered.len()
                );
            }
            paths.import_legacy();
            paths.purge_trash(store::now_ms(), store::TRASH_KEEP_MS);

            // A journal left behind means a switch was cut off. When the live
            // session is either end of it there is nothing to decide.
            let interrupted = journal::load(&paths.journal).and_then(|j| {
                let current = paths.current().map(|c| c.puuid);
                if j.settled(current.as_deref()) {
                    log::info!("Cleared a switch journal left at step {}", j.step);
                    journal::finish(&paths.journal);
                    None
                } else {
                    log::warn!("A switch was interrupted at step {}", j.step);
                    Some(j)
                }
            });
            log::info!(
                "{} saved account(s), {} recently removed",
                paths.accounts().len(),
                paths.trash().len()
            );
            app.manage(AppState::new(paths, interrupted));
            // Refresh the signed-in account's saved copy while Riot is closed.
            // Copying the session folder is slow, so keep it off the startup path;
            // holding `busy` keeps a switch from racing it.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let st = handle.state::<AppState>();
                let Ok(_busy) = st.busy.lock() else { return };
                if !riot::riot_running()
                    && let Err(e) = st.paths.save_current(false, None)
                {
                    log::warn!(
                        "Couldn't refresh the saved session at startup: {}",
                        redact::scrub(&e, &[])
                    );
                }
            });
            // The page shows the window after its first paint; this is only a
            // fallback in case the frontend never gets that far.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(3));
                if let Some(w) = handle.get_webview_window("main")
                    && !w.is_visible().unwrap_or(true)
                {
                    let _ = w.show();
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::save_current,
            commands::switch_account,
            commands::begin_add_account,
            commands::sign_in_not_kept,
            commands::open_riot_client,
            commands::rename_account,
            commands::set_account_game,
            commands::remove_account,
            commands::restore_account,
            commands::delete_trashed,
            commands::dismiss_interrupted,
            commands::diagnostics_report,
            commands::set_settings,
            commands::open_profiles_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
