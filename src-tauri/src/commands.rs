//! Commands the frontend calls. Blocking work runs off the main thread
//! (`async` attribute) so the window stays responsive.

use crate::{
    fsx,
    riot::{self, Game},
    session::{Identity, SESSION_FILE},
    store::{Account, Paths, Settings, now_ms},
};
use serde::Serialize;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, State};

pub struct AppState {
    pub paths: Arc<Paths>,
    /// Held for the whole of a switch so two can't overlap.
    pub busy: Mutex<()>,
    /// Bumped whenever Switcher itself swaps or clears the Riot session, so a
    /// sign-out watcher from an earlier switch knows the change wasn't Riot's.
    pub session_gen: Arc<AtomicU64>,
}

impl AppState {
    fn next_session(&self) -> u64 {
        self.session_gen.fetch_add(1, Ordering::SeqCst) + 1
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    accounts: Vec<Account>,
    current: Option<Identity>,
    riot_running: bool,
    running_game: Option<&'static str>,
    client_path: Option<String>,
    profiles_dir: String,
    settings: Settings,
}

/// Prefix the frontend recognises to offer "close the game and continue".
const GAME_RUNNING: &str = "GAME_RUNNING:";

fn progress(app: &AppHandle, step: u8) {
    let _ = app.emit("switch-progress", step);
}

fn check_game(force: bool) -> Result<(), String> {
    match riot::running_game() {
        Some(g) if !force => Err(format!("{GAME_RUNNING}{g}")),
        _ => Ok(()),
    }
}

#[tauri::command(async)]
pub fn get_state(st: State<'_, AppState>) -> Snapshot {
    let p = &st.paths;
    Snapshot {
        accounts: p.accounts(),
        current: p.current(),
        riot_running: riot::riot_running(),
        running_game: riot::running_game(),
        client_path: riot::client_path().map(|p| p.display().to_string()),
        profiles_dir: p.profiles.display().to_string(),
        settings: p.settings(),
    }
}

#[tauri::command(async)]
pub fn save_current(
    st: State<'_, AppState>,
    label: Option<String>,
) -> Result<Option<Account>, String> {
    st.paths.save_current(true, label)
}

/// Steps emitted as `switch-progress`: 0 close Riot, 1 save current session,
/// 2 load the target's session, 3 start the game.
#[tauri::command(async)]
pub fn switch_account(
    app: AppHandle,
    st: State<'_, AppState>,
    puuid: String,
    game: Option<Game>,
    save_current: bool,
    force: bool,
) -> Result<(), String> {
    let _busy = st
        .busy
        .try_lock()
        .map_err(|_| "A switch is already running.")?;
    let p = &st.paths;
    let mut target = p
        .account(&puuid)
        .ok_or("That account isn't saved anymore.")?;
    if target.expired {
        return Err(format!(
            "{} needs to be signed in again first.",
            target.label
        ));
    }

    let already_signed_in = p.current().is_some_and(|c| c.puuid == puuid);
    let mut generation = None;
    if !already_signed_in {
        check_game(force)?;
        generation = Some(st.next_session());
        progress(&app, 0);
        riot::stop_all()?;
        progress(&app, 1);
        p.save_current(save_current, None)?;
        progress(&app, 2);
        fsx::replace_dir(Some(&p.snapshot(&puuid)), &p.riot_data, Some(SESSION_FILE))
            .map_err(|e| format!("Couldn't load the saved session: {e}"))?;
    }
    progress(&app, 3);
    riot::launch(game)?;

    target.last_used = now_ms();
    if target.remember_game {
        target.game = game;
    }
    p.write(&target)?;
    if let Some(generation) = generation {
        watch_for_sign_out(app, &st, generation, puuid);
    }
    Ok(())
}

/// After a switch, watch the session file for a while. If the Riot Client
/// throws the saved session away (Riot signed the account out), mark the
/// account as expired so the UI can ask for a fresh sign-in. Stops as soon as
/// Switcher changes the session itself (another switch, adding an account).
fn watch_for_sign_out(app: AppHandle, st: &AppState, generation: u64, puuid: String) {
    let (paths, session_gen) = (st.paths.clone(), st.session_gen.clone());
    let superseded = move || session_gen.load(Ordering::SeqCst) != generation;
    thread::spawn(move || {
        let end = Instant::now() + Duration::from_secs(90);
        let mut misses = 0;
        while Instant::now() < end {
            thread::sleep(Duration::from_secs(3));
            if superseded() {
                return;
            }
            match paths.current() {
                Some(id) if id.puuid == puuid => misses = 0,
                Some(_) => return,
                // Two misses in a row so a half-written file doesn't count.
                None => {
                    misses += 1;
                    if misses >= 2 {
                        // Re-check: Switcher may have cleared it during the last sleep.
                        if superseded() {
                            return;
                        }
                        if let Some(mut acc) = paths.account(&puuid) {
                            acc.expired = true;
                            let _ = paths.write(&acc);
                        }
                        let _ = app.emit("account-expired", &puuid);
                        return;
                    }
                }
            }
        }
    });
}

/// Closes Riot and reopens it at the sign-in screen with an empty session.
#[tauri::command(async)]
pub fn begin_add_account(
    st: State<'_, AppState>,
    save_current: bool,
    force: bool,
) -> Result<(), String> {
    let _busy = st
        .busy
        .try_lock()
        .map_err(|_| "A switch is already running.")?;
    let p = &st.paths;
    check_game(force)?;
    st.next_session();
    riot::stop_all()?;
    p.save_current(save_current, None)?;
    fsx::replace_dir(None, &p.riot_data, None)
        .map_err(|e| format!("Couldn't clear the session: {e}"))?;
    riot::launch(None)
}

/// Reopens the Riot Client without touching the session (e.g. the user closed it while adding).
#[tauri::command(async)]
pub fn open_riot_client() -> Result<(), String> {
    riot::launch(None)
}

#[tauri::command(async)]
pub fn rename_account(st: State<'_, AppState>, puuid: String, label: String) -> Result<(), String> {
    let mut acc = st.paths.account(&puuid).ok_or("Account not found.")?;
    let label = label.trim();
    if !label.is_empty() {
        acc.label = label.to_string();
    }
    st.paths.write(&acc)
}

#[tauri::command(async)]
pub fn set_account_game(
    st: State<'_, AppState>,
    puuid: String,
    game: Option<Game>,
    remember: bool,
) -> Result<(), String> {
    let mut acc = st.paths.account(&puuid).ok_or("Account not found.")?;
    acc.remember_game = remember;
    acc.game = if remember { game } else { None };
    st.paths.write(&acc)
}

#[tauri::command(async)]
pub fn remove_account(st: State<'_, AppState>, puuid: String) -> Result<(), String> {
    st.paths.remove(&puuid)
}

#[tauri::command(async)]
pub fn set_settings(st: State<'_, AppState>, settings: Settings) -> Result<(), String> {
    st.paths.write_settings(&settings)
}

#[tauri::command(async)]
pub fn open_profiles_folder(st: State<'_, AppState>) -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg(&st.paths.profiles)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
