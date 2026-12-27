//! Commands the frontend calls. Blocking work runs off the main thread
//! (`async` attribute) so the window stays responsive.

use crate::{
    compat::{self, Check},
    fsx,
    journal::{self, Journal},
    redact,
    riot::{self, Game, LaunchStatus},
    session::{Identity, SESSION_FILE},
    store::{self, Account, Paths, Settings, Trashed, now_ms},
};
use serde::Serialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, State, UserAttentionType};

pub struct AppState {
    pub paths: Arc<Paths>,
    /// Held for the whole of a switch (and any other change to the saved
    /// accounts) so two can't overlap.
    pub busy: Mutex<()>,
    /// Bumped whenever Switcher itself swaps or clears the Riot session, so a
    /// sign-out watcher from an earlier switch knows the change wasn't Riot's.
    pub session_gen: Arc<AtomicU64>,
    /// A switch a crash interrupted that the user has to settle (see `journal`).
    pub interrupted: Mutex<Option<Journal>>,
    /// Results of the session file format canary.
    pub compat: Arc<Mutex<CompatState>>,
}

impl AppState {
    pub fn new(paths: Paths, interrupted: Option<Journal>) -> Self {
        AppState {
            paths: Arc::new(paths),
            busy: Mutex::new(()),
            session_gen: Default::default(),
            interrupted: Mutex::new(interrupted),
            compat: Default::default(),
        }
    }

    fn next_session(&self) -> u64 {
        self.session_gen.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// Forgets the interrupted switch and its record on disk.
    fn clear_interrupted(&self) {
        if let Ok(mut i) = self.interrupted.lock()
            && i.take().is_some()
        {
            journal::finish(&self.paths.journal);
        }
    }
}

/// Consecutive canary results. One odd file can be a client caught mid-write,
/// so the page only hears about it after `WARN_AFTER` failures in a row.
#[derive(Default, Debug)]
pub struct CompatState {
    failures: u32,
    reason: Option<&'static str>,
    checks: u32,
}

impl CompatState {
    const WARN_AFTER: u32 = 2;

    fn record(&mut self, result: Check) {
        match result {
            // Says nothing about the format, so it doesn't end a streak either.
            Check::NotJudged => return,
            Check::Failed(r) => {
                self.failures += 1;
                self.reason = Some(r);
            }
            Check::Passed => {
                self.failures = 0;
                self.reason = None;
            }
        }
        self.checks += 1;
    }

    fn warning(&self) -> Option<String> {
        self.reason
            .filter(|_| self.failures >= Self::WARN_AFTER)
            .map(str::to_string)
    }

    fn describe(&self) -> String {
        match (self.checks, self.reason) {
            (0, _) => "not checked yet".into(),
            (n, None) => format!("ok ({n} check(s))"),
            (n, Some(r)) => format!("{} failure(s) in a row, {n} check(s): {r}", self.failures),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    accounts: Vec<Account>,
    current: Option<Identity>,
    riot_running: bool,
    /// A client the user would notice closing (see `riot::Running`).
    client_open: bool,
    running_games: Vec<&'static str>,
    not_installed: Vec<Game>,
    client_path: Option<String>,
    profiles_dir: String,
    settings: Settings,
    /// Removed accounts still in the trash, newest first.
    trash: Vec<Trashed>,
    /// A switch that didn't finish and needs the user to choose what to do.
    interrupted: Option<Journal>,
    /// Shown once the session file format looks changed twice in a row.
    compat_warning: Option<String>,
}

/// Emitted as `launch-status` while a launch is tracked. `run` is the session
/// generation `switch_account` returned, so the page can ignore stale runs.
/// `status`: "signed-in" | "game-starting" | "needs-update" | "needs-player" |
/// "wrong-account" | "timed-out" | "launch-refused".
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LaunchEvent {
    pub run: u64,
    pub puuid: String,
    pub game: Option<Game>,
    pub status: &'static str,
    pub actual_puuid: Option<String>,
    pub http_status: Option<u16>,
}

/// Prefix the frontend recognises to offer "close the game and continue",
/// followed by the names of the running games, separated by `|`.
const GAME_RUNNING: &str = "GAME_RUNNING:";

/// Prefix the frontend recognises to offer "close the Riot Client and continue"
/// when no game is running but the client is open.
const CLIENT_RUNNING: &str = "CLIENT_RUNNING:";

/// Shown when a switch or another change to the saved accounts is running.
const BUSY: &str = "Switcher is busy, try again in a moment.";

fn progress(app: &AppHandle, step: u8) {
    let _ = app.emit("switch-progress", step);
}

fn check_game(force: bool) -> Result<(), String> {
    let games = riot::running().games;
    if force || games.is_empty() {
        return Ok(());
    }
    Err(format!("{GAME_RUNNING}{}", games.join("|")))
}

#[tauri::command(async)]
pub fn get_state(st: State<'_, AppState>) -> Snapshot {
    let p = &st.paths;
    let running = riot::running();
    Snapshot {
        accounts: p.accounts(),
        current: p.current(),
        riot_running: running.any,
        client_open: running.client,
        running_games: running.games,
        not_installed: riot::not_installed(),
        client_path: riot::client_path().map(|p| p.display().to_string()),
        profiles_dir: p.profiles.display().to_string(),
        settings: p.settings(),
        trash: p.trash(),
        interrupted: st.interrupted.lock().ok().and_then(|i| i.clone()),
        compat_warning: st.compat.lock().ok().and_then(|c| c.warning()),
    }
}

#[tauri::command(async)]
pub fn save_current(
    st: State<'_, AppState>,
    label: Option<String>,
) -> Result<Option<Account>, String> {
    let _busy = st.busy.try_lock().map_err(|_| BUSY)?;
    st.paths.save_current(true, label)
}

/// Clears the switch journal when dropped, so every way out of a switch,
/// error or success, leaves no record behind. Only a crash does.
struct JournalGuard<'a>(&'a Path);

impl Drop for JournalGuard<'_> {
    fn drop(&mut self) {
        journal::finish(self.0);
    }
}

/// Steps emitted as `switch-progress`: 0 close Riot, 1 save current session,
/// 2 load the target's session, 3 start the game. Returns the session
/// generation of this launch, which tags its `launch-status` events.
#[tauri::command(async)]
pub fn switch_account(
    app: AppHandle,
    st: State<'_, AppState>,
    puuid: String,
    game: Option<Game>,
    save_current: bool,
    force: bool,
) -> Result<u64, String> {
    let _busy = st.busy.try_lock().map_err(|_| BUSY)?;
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
    // Before anything is closed or swapped for a game that can't start.
    if let Some(g) = game.filter(|g| riot::not_installed().contains(g)) {
        return Err(format!(
            "{} isn't installed. Get it in the Riot Client first.",
            g.name()
        ));
    }

    let current = p.current();
    let already_signed_in = current.as_ref().is_some_and(|c| c.puuid == puuid);
    if !already_signed_in {
        check_game(force)?;
    }
    // Every launch gets its own generation, even without a swap, so events
    // from an earlier launch can be told apart from this one's.
    let generation = st.next_session();
    let product = game.map_or("the client only", Game::product);
    let _journal = if already_signed_in {
        log::info!("Launching {} again, {product}", redact::id(&puuid));
        None
    } else {
        log::info!("Switching to {}, {product}", redact::id(&puuid));
        let from_label = current.as_ref().map(|c| {
            p.account(&c.puuid)
                .map_or_else(|| c.riot_id.clone(), |a| a.label)
        });
        // This switch replaces whatever an earlier crash left to decide.
        st.clear_interrupted();
        let record = Journal {
            from: current.map(|c| c.puuid),
            from_label,
            to: puuid.clone(),
            to_label: target.label.clone(),
            game,
            step: 0,
            started_at: now_ms(),
        };
        journal::begin(&p.journal, &record)
            .map_err(|e| format!("Couldn't start the switch: {e}"))?;
        Some(JournalGuard(&p.journal))
    };
    if !already_signed_in {
        progress(&app, 0);
        riot::stop_all()?;
        journal::step(&p.journal, 1);
        progress(&app, 1);
        p.save_current(save_current, None)?;
        journal::step(&p.journal, 2);
        progress(&app, 2);
        store::copy_session(&p.snapshot(&puuid), &p.riot_data)
            .map_err(|e| format!("Couldn't load the saved session: {e}"))?;
        journal::step(&p.journal, 3);
    }
    progress(&app, 3);
    let tracker = Tracker {
        app: app.clone(),
        paths: p.clone(),
        session_gen: st.session_gen.clone(),
        compat: st.compat.clone(),
        run: generation,
        puuid: puuid.clone(),
        game,
    };
    let still_current = tracker.still_current();
    riot::launch(
        game,
        Some(Box::new(move |s| tracker.report(s))),
        Some(Box::new(still_current)),
    )?;

    target.launched(game, now_ms());
    // The switch itself worked; a stale "last used" isn't worth failing it.
    if let Err(e) = p.write(&target) {
        log::warn!(
            "Couldn't update the account after switching: {}",
            redact::scrub(&e, &[])
        );
    }
    // The new generation stops any earlier watcher, so this launch takes over.
    watch_for_sign_out(app, &st, generation, puuid);
    Ok(generation)
}

/// How long after an unidentified sign-in the session file is trusted to say who it is.
const FILE_IDENTITY_DELAY: Duration = Duration::from_secs(5);
/// How long after sign-in the compat canary judges the session file, and how
/// long after a failure it looks again. Two failures in one launch are enough
/// to warn, since many people only launch once before closing Switcher.
const COMPAT_DELAY: Duration = Duration::from_secs(15);

/// Maps a tracking result to the event's `status`, `actualPuuid` and
/// `httpStatus`. `file_puuid` is asked only when the client didn't say who
/// signed in; it returns who the session file names (after a short wait).
fn event_fields(
    status: LaunchStatus,
    target: &str,
    file_puuid: impl FnOnce() -> Option<String>,
) -> (&'static str, Option<String>, Option<u16>) {
    match status {
        LaunchStatus::SignedIn { puuid } => match puuid.or_else(file_puuid) {
            Some(actual) if actual != target => ("wrong-account", Some(actual), None),
            actual => ("signed-in", actual, None),
        },
        LaunchStatus::GameStarting => ("game-starting", None, None),
        LaunchStatus::NeedsUpdate => ("needs-update", None, None),
        LaunchStatus::NeedsPlayer => ("needs-player", None, None),
        LaunchStatus::TimedOut => ("timed-out", None, None),
        LaunchStatus::LaunchRefused(s) => ("launch-refused", None, Some(s)),
    }
}

/// Everything launch tracking needs to report one run to the page.
struct Tracker {
    app: AppHandle,
    paths: Arc<Paths>,
    session_gen: Arc<AtomicU64>,
    compat: Arc<Mutex<CompatState>>,
    run: u64,
    puuid: String,
    game: Option<Game>,
}

impl Tracker {
    fn still_current(&self) -> impl Fn() -> bool + Send + 'static {
        let (session_gen, run) = (self.session_gen.clone(), self.run);
        move || session_gen.load(Ordering::SeqCst) == run
    }

    /// Sleeps `d` in short steps; false once a newer launch took over.
    fn wait(&self, d: Duration) -> bool {
        let current = self.still_current();
        let end = Instant::now() + d;
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            if !current() {
                return false;
            }
            thread::sleep(left.min(Duration::from_millis(250)));
        }
        current()
    }

    /// Runs on the tracking thread. The file fallback blocks it for a few
    /// seconds, which keeps the events in order (sign-in before game start).
    fn report(&self, status: LaunchStatus) {
        let (status, actual_puuid, http_status) = event_fields(status, &self.puuid, || {
            if !self.wait(FILE_IDENTITY_DELAY) {
                return None;
            }
            self.paths.current().map(|c| c.puuid)
        });
        if !(self.still_current())() {
            return;
        }
        log::info!("Launch of {}: {status}", redact::id(&self.puuid));
        let _ = self.app.emit(
            "launch-status",
            LaunchEvent {
                run: self.run,
                puuid: self.puuid.clone(),
                game: self.game,
                status,
                actual_puuid,
                http_status,
            },
        );
        match status {
            "signed-in" => self.schedule_compat_check(),
            "game-starting" => {}
            // Everything else needs the user.
            _ => self.ask_for_attention(),
        }
    }

    /// Flashes the taskbar button when the user isn't looking at Switcher.
    fn ask_for_attention(&self) {
        let Some(w) = self.app.get_webview_window("main") else {
            return;
        };
        if w.is_minimized().unwrap_or(false) || !w.is_focused().unwrap_or(true) {
            let _ = w.request_user_attention(Some(UserAttentionType::Informational));
        }
    }

    /// A while after sign-in, checks that the session file still looks like
    /// what Switcher can swap. A failure is checked once more, in case the
    /// client was just writing the file.
    fn schedule_compat_check(&self) {
        let (paths, compat, current) = (
            self.paths.clone(),
            self.compat.clone(),
            self.still_current(),
        );
        thread::spawn(move || {
            for _ in 0..CompatState::WARN_AFTER {
                thread::sleep(COMPAT_DELAY);
                if !current() {
                    return;
                }
                let result = match fs::read_to_string(paths.riot_data.join(SESSION_FILE)) {
                    Ok(text) => compat::check(&text),
                    // No file yet can't be judged; leave the streak as it is.
                    Err(e) if e.kind() == io::ErrorKind::NotFound => return,
                    Err(_) => Check::Failed("The Riot session file can't be read."),
                };
                match result {
                    Check::Passed => log::info!("Session file check passed"),
                    Check::NotJudged => log::info!("Session file check skipped: signed out"),
                    Check::Failed(r) => log::warn!("Session file check failed: {r}"),
                }
                if let Ok(mut c) = compat.lock() {
                    c.record(result);
                }
                if !matches!(result, Check::Failed(_)) {
                    return;
                }
            }
        });
    }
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
                // Still there but unreadable isn't a sign-out. The session file
                // check looks into that.
                None if !paths.signed_out() => misses = 0,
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
                        log::info!("{} was signed out by Riot", redact::id(&puuid));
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
    close_client: bool,
) -> Result<(), String> {
    let _busy = st.busy.try_lock().map_err(|_| BUSY)?;
    let p = &st.paths;
    check_game(force)?;
    // Adding closes the client and signs it out, so an open client gets a
    // question of its own. Agreeing to close a game covers the client too.
    if !force && !close_client && riot::running().client {
        return Err(CLIENT_RUNNING.to_string());
    }
    st.next_session();
    log::info!("Adding an account");
    riot::stop_all()?;
    p.save_current(save_current, None)?;
    fsx::replace_dir(None, &p.riot_data, None, &[])
        .map_err(|e| format!("Couldn't clear the session: {e}"))?;
    // The live session is a fresh one now; an older interrupted switch no
    // longer describes it.
    st.clear_interrupted();
    riot::launch(None, None, None)
}

/// While adding: someone signed in without ticking "Stay signed in". The client
/// then writes nothing about the account to its session file, so only asking
/// it tells this apart from nobody having signed in yet.
#[tauri::command(async)]
pub fn sign_in_not_kept(st: State<'_, AppState>) -> bool {
    st.paths.signed_out() && riot::signed_in()
}

/// Reopens the Riot Client without touching the session (e.g. the user closed it while adding).
#[tauri::command(async)]
pub fn open_riot_client() -> Result<(), String> {
    riot::launch(None, None, None)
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

/// Moves the account to Recently removed, or deletes it with `permanent`.
#[tauri::command(async)]
pub fn remove_account(
    st: State<'_, AppState>,
    puuid: String,
    permanent: bool,
) -> Result<(), String> {
    let _busy = st.busy.try_lock().map_err(|_| BUSY)?;
    st.paths.remove_with(&puuid, permanent)?;
    log::info!(
        "Removed {}{}",
        redact::id(&puuid),
        if permanent { " permanently" } else { "" }
    );
    Ok(())
}

/// Puts a removed account back. Fails with `store::ALREADY_SAVED` when the
/// account was saved again since, unless `replace`.
#[tauri::command(async)]
pub fn restore_account(
    st: State<'_, AppState>,
    id: String,
    replace: bool,
) -> Result<Account, String> {
    let _busy = st.busy.try_lock().map_err(|_| BUSY)?;
    let acc = st.paths.restore(&id, replace)?;
    log::info!("Restored {}", redact::id(&acc.puuid));
    Ok(acc)
}

#[tauri::command(async)]
pub fn delete_trashed(st: State<'_, AppState>, id: String) -> Result<(), String> {
    let _busy = st.busy.try_lock().map_err(|_| BUSY)?;
    st.paths.delete_now(&id)
}

/// The user chose to leave an interrupted switch as it is.
#[tauri::command(async)]
pub fn dismiss_interrupted(st: State<'_, AppState>) {
    st.clear_interrupted();
}

#[tauri::command(async)]
pub fn set_settings(st: State<'_, AppState>, settings: Settings) -> Result<(), String> {
    // The page only knows the user-facing settings; keep the internal ones.
    let stored = st.paths.settings();
    st.paths.write_settings(&Settings {
        legacy_imported: stored.legacy_imported,
        install_salt: stored.install_salt,
        ..settings
    })
}

#[tauri::command(async)]
pub fn open_profiles_folder(st: State<'_, AppState>) -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg(&st.paths.profiles)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Lines of the log the report includes.
const REPORT_LINES: usize = 200;
/// Log file name, as set up in `lib.rs`.
pub const LOG_NAME: &str = "switcher";

/// The last `n` lines of `current`, topped up from the end of `previous`
/// (the rotated file) when the current one is short.
fn tail_lines<'a>(current: &'a str, previous: Option<&'a str>, n: usize) -> Vec<&'a str> {
    let take_last = |text: &'a str, k: usize| {
        let lines: Vec<&str> = text.lines().collect();
        lines[lines.len().saturating_sub(k)..].to_vec()
    };
    let mut out = take_last(current, n);
    if out.len() < n
        && let Some(prev) = previous
    {
        let mut earlier = take_last(prev, n - out.len());
        earlier.append(&mut out);
        out = earlier;
    }
    out
}

/// The newest rotated log (`switcher_<date>.log`) in `dir`.
fn rotated_log(dir: &Path) -> Option<PathBuf> {
    let prefix = format!("{LOG_NAME}_");
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_str()
                .is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".log"))
        })
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        .map(|e| e.path())
}

/// A plain-text report for support: versions, what Switcher sees and the end
/// of the log. Every label, Riot ID, puuid, token and user path is scrubbed.
/// Nothing is sent anywhere; the page copies it to the clipboard.
#[tauri::command(async)]
pub fn diagnostics_report(app: AppHandle, st: State<'_, AppState>) -> String {
    let p = &st.paths;
    let accounts = p.accounts();
    let trash = p.trash();
    let expired = accounts.iter().filter(|a| a.expired).count();
    let compat = st
        .compat
        .lock()
        .map_or_else(|_| "unknown".into(), |c| c.describe());
    let interrupted = st
        .interrupted
        .lock()
        .ok()
        .and_then(|i| i.as_ref().map(|j| j.step));

    let mut out = String::new();
    let mut line = |s: String| {
        out.push_str(&s);
        out.push('\n');
    };
    line(format!("Switcher {}", app.package_info().version));
    line(format!(
        "Windows: {}",
        sysinfo::System::long_os_version().unwrap_or_else(|_| "unknown".into())
    ));
    line(format!(
        "Riot Client found: {}",
        riot::client_path().is_some()
    ));
    let running = riot::running();
    let or_none = |names: Vec<&str>| match names.is_empty() {
        true => "none".to_string(),
        false => names.join(", "),
    };
    line(format!("Riot running: {}", running.any));
    line(format!("Games running: {}", or_none(running.games)));
    line(format!(
        "Games not installed: {}",
        or_none(riot::not_installed().into_iter().map(Game::name).collect())
    ));
    line(format!(
        "Accounts: {} ({expired} need signing in again), recently removed: {}",
        accounts.len(),
        trash.len()
    ));
    line(format!("Signed in now: {}", p.current().is_some()));
    line(format!(
        "Interrupted switch: {}",
        interrupted.map_or_else(|| "none".into(), |s| format!("stopped at step {s}"))
    ));
    line(format!("Session file check: {compat}"));
    line(String::new());
    line(format!("Last {REPORT_LINES} log lines:"));
    match app.path().app_log_dir() {
        Ok(dir) => {
            let current =
                fs::read_to_string(dir.join(format!("{LOG_NAME}.log"))).unwrap_or_default();
            let previous = rotated_log(&dir).and_then(|f| fs::read_to_string(f).ok());
            for l in tail_lines(&current, previous.as_deref(), REPORT_LINES) {
                line(l.to_string());
            }
        }
        Err(_) => line("(log folder not found)".into()),
    }

    let known: Vec<&str> = accounts
        .iter()
        .flat_map(|a| [a.label.as_str(), a.riot_id.as_str()])
        .chain(
            trash
                .iter()
                .flat_map(|t| [t.label.as_str(), t.riot_id.as_str()]),
        )
        .collect();
    redact::scrub(&out, &known)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(s: LaunchStatus) -> (&'static str, Option<String>, Option<u16>) {
        event_fields(s, "me", || panic!("file asked without need"))
    }

    #[test]
    fn maps_tracking_results_to_event_status() {
        assert_eq!(
            fields(LaunchStatus::SignedIn {
                puuid: Some("me".into())
            }),
            ("signed-in", Some("me".into()), None)
        );
        assert_eq!(
            fields(LaunchStatus::SignedIn {
                puuid: Some("other".into())
            }),
            ("wrong-account", Some("other".into()), None)
        );
        assert_eq!(
            fields(LaunchStatus::GameStarting),
            ("game-starting", None, None)
        );
        assert_eq!(fields(LaunchStatus::TimedOut), ("timed-out", None, None));
        assert_eq!(
            fields(LaunchStatus::LaunchRefused(409)),
            ("launch-refused", None, Some(409))
        );
        assert_eq!(
            fields(LaunchStatus::NeedsUpdate),
            ("needs-update", None, None)
        );
        assert_eq!(
            fields(LaunchStatus::NeedsPlayer),
            ("needs-player", None, None)
        );
    }

    #[test]
    fn unknown_sign_in_falls_back_to_the_session_file() {
        let unknown = || LaunchStatus::SignedIn { puuid: None };
        assert_eq!(
            event_fields(unknown(), "me", || Some("me".into())),
            ("signed-in", Some("me".into()), None)
        );
        assert_eq!(
            event_fields(unknown(), "me", || Some("other".into())),
            ("wrong-account", Some("other".into()), None)
        );
        // Can't tell at all: don't cry wolf.
        assert_eq!(
            event_fields(unknown(), "me", || None),
            ("signed-in", None, None)
        );
    }

    #[test]
    fn compat_warns_after_two_failures_in_a_row() {
        let mut c = CompatState::default();
        assert_eq!(c.describe(), "not checked yet");
        c.record(Check::NotJudged);
        assert_eq!(c.describe(), "not checked yet");
        c.record(Check::Failed("changed"));
        assert_eq!(c.warning(), None);
        c.record(Check::Passed);
        c.record(Check::Failed("changed"));
        assert_eq!(c.warning(), None);
        // Being signed out in between neither counts nor clears the streak.
        c.record(Check::NotJudged);
        assert_eq!(c.warning(), None);
        c.record(Check::Failed("changed"));
        assert_eq!(c.warning().as_deref(), Some("changed"));
        assert!(c.describe().contains("2 failure(s)"));
        c.record(Check::Passed);
        assert_eq!(c.warning(), None);
        assert!(c.describe().starts_with("ok"));
    }

    #[test]
    fn report_tail_tops_up_from_the_rotated_log() {
        assert_eq!(tail_lines("a\nb\nc\n", None, 2), ["b", "c"]);
        assert_eq!(tail_lines("c\nd", Some("a\nb"), 3), ["b", "c", "d"]);
        assert_eq!(tail_lines("a\nb\nc", Some("x"), 3), ["a", "b", "c"]);
        assert_eq!(tail_lines("", Some("x\ny"), 5), ["x", "y"]);
        assert!(tail_lines("", None, 5).is_empty());
    }
}
