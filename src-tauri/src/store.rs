//! Saved accounts (one folder per account) and app settings.

use crate::{
    fsx, locks,
    riot::Game,
    session::{self, Identity, SESSION_FILE},
};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// Where games started by the client keep status files while they run. Not part
/// of the sign-in, and a leftover one could make a dead game look alive.
const RUNTIME_DIR: &str = "Sessions";

/// Copies a session folder over another one (see `fsx::replace_dir`).
pub fn copy_session(from: &Path, to: &Path) -> io::Result<()> {
    fsx::replace_dir(Some(from), to, Some(SESSION_FILE), &[RUNTIME_DIR])
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub puuid: String,
    pub riot_id: String,
    pub label: String,
    #[serde(default)]
    pub saved_at: u64,
    #[serde(default)]
    pub last_used: u64,
    #[serde(default)]
    pub game: Option<Game>,
    #[serde(default)]
    pub remember_game: bool,
    /// Riot signed this account out; its saved session no longer works.
    #[serde(default)]
    pub expired: bool,
}

impl Account {
    /// Notes a launch. Opening only the Riot Client says nothing about which
    /// game the account usually plays, so the remembered one stays.
    pub fn launched(&mut self, game: Option<Game>, now: u64) {
        self.last_used = now;
        if self.remember_game && game.is_some() {
            self.game = game;
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default)]
    pub keep_open: bool,
    /// The one-time import from the PowerShell switcher has been tried, so a
    /// user who later removes every account doesn't get them re-imported.
    #[serde(default)]
    pub legacy_imported: bool,
    /// Random per-install salt for `redact::id`, generated on first run.
    #[serde(default)]
    pub install_salt: Option<String>,
}

pub struct Paths {
    /// The Riot Client's live session folder.
    pub riot_data: PathBuf,
    pub profiles: PathBuf,
    pub settings: PathBuf,
    /// Record of the switch in progress (see `journal`).
    pub journal: PathBuf,
    /// Removed accounts kept for a while (`profiles/.trash`).
    pub trash: PathBuf,
}

/// A removed account waiting in the trash. `id` is its trash folder name.
#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Trashed {
    pub id: String,
    pub puuid: String,
    pub riot_id: String,
    pub label: String,
    pub removed_at: u64,
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

/// How long a removed account stays in the trash before `purge_trash` deletes it.
pub const TRASH_KEEP_MS: u64 = 7 * 24 * 60 * 60 * 1000;

/// Prefix of the `restore` error when the account was saved again since it
/// was removed; the page strips it and asks whether to replace that copy.
pub const ALREADY_SAVED: &str = "ALREADY_SAVED:";

/// Folders under `profiles` that are never accounts: the trash and other dot
/// folders, trash entries (`<puuid>@<ms>`) and half-finished swaps.
fn is_account_dir_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.contains(['@', '/', '\\'])
        && !name.contains(".swap-")
}

/// Splits a trash folder name `<puuid>@<ms>`.
fn parse_trash_id(id: &str) -> Option<(&str, u64)> {
    let (puuid, ms) = id.rsplit_once('@')?;
    if !is_account_dir_name(puuid) {
        return None;
    }
    Some((puuid, ms.parse().ok()?))
}

impl Paths {
    fn dir(&self, puuid: &str) -> PathBuf {
        self.profiles.join(puuid)
    }

    pub fn snapshot(&self, puuid: &str) -> PathBuf {
        self.dir(puuid).join("Data")
    }

    pub fn account(&self, puuid: &str) -> Option<Account> {
        read_json(&self.dir(puuid).join("meta.json"))
    }

    /// Names of the folders under `profiles` that may hold an account.
    fn account_dirs(&self) -> Vec<String> {
        fs::read_dir(&self.profiles)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| is_account_dir_name(n))
            .collect()
    }

    /// Saved accounts, sorted by label. Read-only: folders without a valid
    /// meta.json are left alone here (`recover_meta` deals with them).
    pub fn accounts(&self) -> Vec<Account> {
        let mut list: Vec<Account> = self
            .account_dirs()
            .iter()
            .filter_map(|n| self.account(n))
            .collect();
        list.sort_by_key(|a| a.label.to_lowercase());
        list
    }

    /// Updates a saved account's meta.json. Refuses when the account folder
    /// is gone, so a late write (say, the sign-out watcher) can't bring back
    /// an account the user just removed.
    pub fn write(&self, acc: &Account) -> Result<(), String> {
        self.write_meta(acc, false)
    }

    /// Like `write`, but makes the account folder when it's missing.
    pub fn create_account(&self, acc: &Account) -> Result<(), String> {
        self.write_meta(acc, true)
    }

    fn write_meta(&self, acc: &Account, create: bool) -> Result<(), String> {
        if !is_account_dir_name(&acc.puuid) {
            return Err("That doesn't look like a Riot account.".into());
        }
        let dir = self.dir(&acc.puuid);
        if !dir.is_dir() {
            if !create {
                return Err("That account isn't saved anymore.".into());
            }
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(acc).map_err(|e| e.to_string())?;
        fsx::write_atomic(&dir.join("meta.json"), json.as_bytes())
            .map_err(|e| format!("Couldn't save the account details: {e}"))
    }

    /// Moves the account to the trash, where it stays for `TRASH_KEEP_MS`.
    pub fn remove(&self, puuid: &str) -> Result<(), String> {
        self.remove_with(puuid, false)
    }

    /// Removes an account: to the trash, or straight away with `permanent`.
    /// Removing an account that isn't there is fine.
    pub fn remove_with(&self, puuid: &str, permanent: bool) -> Result<(), String> {
        if !is_account_dir_name(puuid) {
            return Err("Account not found.".into());
        }
        let dir = self.dir(puuid);
        if !dir.exists() {
            return Ok(());
        }
        if permanent {
            return fs::remove_dir_all(&dir)
                .map_err(|_| format!("Couldn't delete the account. {}", locks::describe(&dir)));
        }
        fs::create_dir_all(&self.trash).map_err(|e| e.to_string())?;
        // Two removals of one account in the same millisecond still get their own folder.
        let mut ms = now_ms();
        while self.trash.join(format!("{puuid}@{ms}")).exists() {
            ms += 1;
        }
        fsx::rename_retry(&dir, &self.trash.join(format!("{puuid}@{ms}")))
            .map_err(|_| format!("Couldn't remove the account. {}", locks::describe(&dir)))
    }

    /// The trash folder for `id`, if `id` names one.
    fn trash_entry(&self, id: &str) -> Option<PathBuf> {
        parse_trash_id(id)?;
        Some(self.trash.join(id))
    }

    /// Removed accounts still in the trash, most recently removed first.
    pub fn trash(&self) -> Vec<Trashed> {
        let mut list: Vec<Trashed> = fs::read_dir(&self.trash)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let id = e.file_name().into_string().ok()?;
                let (puuid, removed_at) = parse_trash_id(&id)?;
                let acc: Account = read_json(&e.path().join("meta.json"))?;
                Some(Trashed {
                    puuid: puuid.to_string(),
                    riot_id: acc.riot_id,
                    label: acc.label,
                    removed_at,
                    id,
                })
            })
            .collect();
        list.sort_by_key(|t| std::cmp::Reverse(t.removed_at));
        list
    }

    /// Deletes a trashed account for good. Already gone is fine.
    pub fn delete_now(&self, id: &str) -> Result<(), String> {
        let dir = self
            .trash_entry(id)
            .ok_or("That account isn't in Recently removed.")?;
        if !dir.exists() {
            return Ok(());
        }
        fs::remove_dir_all(&dir)
            .map_err(|_| format!("Couldn't delete the account. {}", locks::describe(&dir)))
    }

    /// Puts a trashed account back. If the same account was saved again in
    /// the meantime this fails with `ALREADY_SAVED` unless `replace`, which
    /// sends the current copy to the trash first (so it can be undone too).
    pub fn restore(&self, id: &str, replace: bool) -> Result<Account, String> {
        const GONE: &str = "That account isn't in Recently removed anymore.";
        let src = self.trash_entry(id).ok_or(GONE)?;
        let (puuid, _) = parse_trash_id(id).ok_or(GONE)?;
        let acc: Account = read_json(&src.join("meta.json")).ok_or(GONE)?;
        if acc.puuid != puuid {
            return Err(GONE.into());
        }
        let dest = self.dir(puuid);
        if dest.exists() {
            if !replace {
                let name = self.account(puuid).map_or(acc.label.clone(), |a| a.label);
                return Err(format!("{ALREADY_SAVED}{name} is already saved."));
            }
            self.remove(puuid)?;
        }
        fsx::rename_retry(&src, &dest)
            .map_err(|_| format!("Couldn't restore the account. {}", locks::describe(&src)))?;
        Ok(acc)
    }

    /// Deletes trashed accounts removed more than `keep_ms` before `now`.
    /// Best effort: a locked entry is retried on the next start.
    pub fn purge_trash(&self, now: u64, keep_ms: u64) {
        for entry in fs::read_dir(&self.trash).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let Some((_, removed_at)) = name.to_str().and_then(parse_trash_id) else {
                continue;
            };
            if now.saturating_sub(removed_at) > keep_ms {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }

    fn trash_is_empty(&self) -> bool {
        fs::read_dir(&self.trash).map_or(true, |mut d| d.next().is_none())
    }

    pub fn settings(&self) -> Settings {
        read_json(&self.settings).unwrap_or_default()
    }

    pub fn write_settings(&self, s: &Settings) -> Result<(), String> {
        let json = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
        fsx::write_atomic(&self.settings, json.as_bytes())
            .map_err(|e| format!("Couldn't save the settings: {e}"))
    }

    pub fn current(&self) -> Option<Identity> {
        session::read_identity(&self.riot_data)
    }

    /// The live session was thrown away. A file that is there but can't be read
    /// (in use, or a format Switcher doesn't know) doesn't count.
    pub fn signed_out(&self) -> bool {
        match fs::read_to_string(self.riot_data.join(SESSION_FILE)) {
            Ok(text) => session::signed_out(&text),
            Err(e) => e.kind() == io::ErrorKind::NotFound,
        }
    }

    /// Copies the live session into its account folder. Riot rotates its
    /// tokens, so this keeps the saved copy working. With `create`, an
    /// account that isn't saved yet gets added (named `label` or its Riot ID).
    pub fn save_current(
        &self,
        create: bool,
        label: Option<String>,
    ) -> Result<Option<Account>, String> {
        // "Nobody is signed in" and "can't look right now" must not be mixed up:
        // the caller goes on to replace the live session, saved or not.
        let id = match fsx::read_retry(&self.riot_data.join(SESSION_FILE)) {
            Ok(text) => session::parse_identity(&text),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::InvalidData
                ) =>
            {
                None
            }
            Err(e) => return Err(format!("Couldn't save the session: {e}")),
        };
        let Some(id) = id else {
            return Ok(None);
        };
        let mut acc = match self.account(&id.puuid) {
            Some(a) => a,
            None if create => Account {
                puuid: id.puuid.clone(),
                riot_id: id.riot_id.clone(),
                label: id.riot_id.clone(),
                saved_at: 0,
                last_used: 0,
                game: None,
                remember_game: false,
                expired: false,
            },
            None => return Ok(None),
        };
        copy_session(&self.riot_data, &self.snapshot(&id.puuid))
            .map_err(|e| format!("Couldn't save the session: {e}"))?;
        // The copy is slow; a rename or game choice saved meanwhile wins over
        // the meta read before it.
        if let Some(fresh) = self.account(&id.puuid) {
            acc = fresh;
        }
        if let Some(l) = label
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
        {
            acc.label = l;
        }
        acc.riot_id = id.riot_id;
        acc.saved_at = now_ms();
        acc.expired = false;
        if create {
            self.create_account(&acc)?;
        } else {
            self.write(&acc)?;
        }
        Ok(Some(acc))
    }

    /// Finishes swaps a crash interrupted, in the live folder and in every
    /// account folder (including ones whose meta.json is missing, so
    /// `recover_meta` sees their session), and drops stale meta temp files.
    pub fn repair(&self) {
        fsx::repair_interrupted(&self.riot_data);
        for name in self.account_dirs() {
            let dir = self.dir(&name);
            fsx::repair_interrupted(&dir.join("Data"));
            let tmp = dir.join("meta.json.tmp");
            if tmp.is_file() {
                let _ = fs::remove_file(tmp);
            }
        }
    }

    /// Rebuilds meta.json for account folders that have a saved session but
    /// lost their meta (crash mid-write, older version). Only trusts a folder
    /// named after the account its session belongs to. A broken meta.json is
    /// kept as `meta.json.corrupt`. Returns the Riot IDs it brought back.
    pub fn recover_meta(&self) -> Vec<String> {
        let mut recovered = Vec::new();
        for name in self.account_dirs() {
            let dir = self.dir(&name);
            let meta = dir.join("meta.json");
            // Read twice so a write landing right now isn't mistaken for damage.
            if self.account(&name).is_some() || self.account(&name).is_some() {
                continue;
            }
            let Some(id) = fs::read_to_string(dir.join("Data").join(SESSION_FILE))
                .ok()
                .and_then(|t| session::parse_identity(&t))
            else {
                continue;
            };
            if id.puuid != name {
                continue;
            }
            if meta.exists() {
                let corrupt = dir.join("meta.json.corrupt");
                let _ = fs::remove_file(&corrupt);
                if fs::rename(&meta, &corrupt).is_err() {
                    continue;
                }
            }
            let acc = Account {
                puuid: id.puuid,
                riot_id: id.riot_id.clone(),
                label: id.riot_id.clone(),
                saved_at: now_ms(),
                last_used: 0,
                game: None,
                remember_game: false,
                expired: false,
            };
            if self.create_account(&acc).is_ok() {
                recovered.push(id.riot_id);
            }
        }
        recovered
    }

    /// One-time import of accounts saved by the earlier PowerShell switcher
    /// (%APPDATA%\RiotSwitcher\profiles). The old folder is left untouched.
    pub fn import_legacy(&self) {
        if let Ok(appdata) = std::env::var("APPDATA") {
            self.import_legacy_from(&PathBuf::from(appdata).join(r"RiotSwitcher\profiles"));
        }
    }

    /// Runs at most once per install: after the first attempt (or straight
    /// away for someone who already has accounts or trash) the flag is set,
    /// so removing every account never brings the old ones back.
    fn import_legacy_from(&self, legacy: &Path) {
        let mut settings = self.settings();
        if settings.legacy_imported {
            return;
        }
        if self.accounts().is_empty() && self.trash_is_empty() {
            self.copy_legacy(legacy);
        }
        settings.legacy_imported = true;
        let _ = self.write_settings(&settings);
    }

    fn copy_legacy(&self, legacy: &Path) {
        for entry in fs::read_dir(legacy).into_iter().flatten().flatten() {
            let Some(meta) = read_json::<serde_json::Value>(&entry.path().join("meta.json")) else {
                continue;
            };
            let s = |k: &str| {
                meta.get(k)
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string()
            };
            let puuid = s("Puuid");
            let data = entry.path().join("Data");
            if !is_account_dir_name(&puuid) || !data.join(SESSION_FILE).exists() {
                continue;
            }
            if copy_session(&data, &self.snapshot(&puuid)).is_ok() {
                let _ = self.create_account(&Account {
                    riot_id: s("RiotId"),
                    label: s("Label"),
                    puuid,
                    saved_at: now_ms(),
                    last_used: 0,
                    game: None,
                    remember_game: false,
                    expired: false,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

    /// A fresh `Paths` under the temp dir; the folder is removed on drop.
    struct Sandbox {
        root: PathBuf,
        paths: Paths,
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn sandbox(name: &str) -> Sandbox {
        let root =
            std::env::temp_dir().join(format!("riot-switcher-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let paths = Paths {
            riot_data: root.join("RiotData"),
            profiles: root.join("profiles"),
            settings: root.join("settings.json"),
            journal: root.join("journal.json"),
            trash: root.join("profiles").join(".trash"),
        };
        Sandbox { root, paths }
    }

    /// Puts a Riot Client session for `puuid` in `dir`, plus a marker file
    /// so tests can tell whose session ended up where.
    fn sign_in(dir: &Path, puuid: &str, name: &str) {
        let claims =
            format!(r#"{{"sub":"{puuid}","acct":{{"game_name":"{name}","tag_line":"EUW"}}}}"#);
        let token = format!("eyJhbGciOiJub25lIn0.{}.sig", URL_SAFE_NO_PAD.encode(claims));
        let _ = fs::remove_dir_all(dir);
        fs::create_dir_all(dir.join("Sessions")).unwrap();
        fs::write(
            dir.join(SESSION_FILE),
            format!("psl:\n    authorization:\n        riot-client:\n            id_token: \"{token}\"\n            refresh_token: \"r\"\n"),
        )
        .unwrap();
        fs::write(dir.join("owner"), puuid).unwrap();
        fs::write(dir.join("Sessions").join("heartbeat.json"), puuid).unwrap();
    }

    fn owner(dir: &Path) -> String {
        fs::read_to_string(dir.join("owner")).unwrap()
    }

    fn account(puuid: &str, label: &str) -> Account {
        Account {
            puuid: puuid.into(),
            riot_id: format!("{label}#EUW"),
            label: label.into(),
            saved_at: 1,
            last_used: 2,
            game: Some(Game::Valorant),
            remember_game: true,
            expired: false,
        }
    }

    #[test]
    fn save_current_without_session_does_nothing() {
        let s = sandbox("no-session");
        assert!(s.paths.save_current(true, None).unwrap().is_none());
        assert!(s.paths.accounts().is_empty());
    }

    /// A virus scanner holding the session file must not make a switch throw
    /// the session away unsaved.
    #[test]
    fn save_current_waits_for_a_held_file_and_says_so_if_it_stays_held() {
        use std::os::windows::fs::OpenOptionsExt;
        let s = sandbox("held");
        sign_in(&s.paths.riot_data, "puuid-a", "Alpha");
        let hold = || {
            fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(s.paths.riot_data.join(SESSION_FILE))
                .unwrap()
        };
        let brief = hold();
        let release = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            drop(brief);
        });
        assert!(s.paths.save_current(true, None).unwrap().is_some());
        release.join().unwrap();

        let held = hold();
        let err = s.paths.save_current(true, None).unwrap_err();
        drop(held);
        assert!(err.contains("session folder"), "{err}");
    }

    #[test]
    fn save_current_skips_unknown_account_unless_creating() {
        let s = sandbox("skip-unknown");
        sign_in(&s.paths.riot_data, "puuid-a", "Alpha");
        assert!(s.paths.save_current(false, None).unwrap().is_none());
        assert!(s.paths.accounts().is_empty());
        assert!(!s.paths.snapshot("puuid-a").exists());
    }

    #[test]
    fn save_current_creates_account_with_riot_id_for_blank_label() {
        let s = sandbox("create");
        sign_in(&s.paths.riot_data, "puuid-a", "Alpha");
        let acc = s
            .paths
            .save_current(true, Some("   ".into()))
            .unwrap()
            .unwrap();
        assert_eq!(acc.label, "Alpha#EUW");
        assert_eq!(acc.riot_id, "Alpha#EUW");
        assert!(acc.saved_at > 0);
        assert_eq!(owner(&s.paths.snapshot("puuid-a")), "puuid-a");
        assert_eq!(s.paths.accounts().len(), 1);
    }

    #[test]
    fn save_current_trims_label_and_clears_expired() {
        let s = sandbox("refresh");
        let mut old = account("puuid-a", "Main");
        old.riot_id = "OldName#EUW".into();
        old.expired = true;
        s.paths.create_account(&old).unwrap();
        sign_in(&s.paths.riot_data, "puuid-a", "Alpha");

        let acc = s
            .paths
            .save_current(false, Some("  Smurf ".into()))
            .unwrap()
            .unwrap();
        assert_eq!(acc.label, "Smurf");
        assert_eq!(acc.riot_id, "Alpha#EUW");
        assert!(!acc.expired);
        assert_eq!(acc.game, Some(Game::Valorant), "keeps the remembered game");
        let stored = s.paths.account("puuid-a").unwrap();
        assert_eq!(stored.label, "Smurf");
        assert!(!stored.expired);
    }

    /// The file side of `switch_account`: save the live session, load the
    /// target's snapshot. Going A → B → A must give every account its own
    /// session back and never let one snapshot overwrite another.
    #[test]
    fn switching_back_and_forth_keeps_each_session() {
        let s = sandbox("switch");
        let p = &s.paths;
        sign_in(&p.riot_data, "puuid-b", "Bravo");
        p.save_current(true, None).unwrap();
        sign_in(&p.riot_data, "puuid-a", "Alpha");
        p.save_current(true, None).unwrap();

        for (from, to) in [
            ("puuid-a", "puuid-b"),
            ("puuid-b", "puuid-a"),
            ("puuid-a", "puuid-b"),
        ] {
            p.save_current(false, None).unwrap();
            copy_session(&p.snapshot(to), &p.riot_data).unwrap();
            assert_eq!(p.current().unwrap().puuid, to);
            assert_eq!(owner(&p.riot_data), to);
            assert_eq!(owner(&p.snapshot(from)), from);
            assert_eq!(owner(&p.snapshot(to)), to);
        }
    }

    /// Running games keep status files in the session folder. They stay out of
    /// saved copies, and out of the live folder when an older copy has them.
    #[test]
    fn status_files_of_running_games_are_never_copied() {
        let s = sandbox("runtime-dir");
        let p = &s.paths;
        sign_in(&p.riot_data, "puuid-a", "Alpha");
        p.save_current(true, None).unwrap();
        assert_eq!(owner(&p.snapshot("puuid-a")), "puuid-a");
        assert!(!p.snapshot("puuid-a").join(RUNTIME_DIR).exists());

        // A copy saved by 0.4.3 or earlier.
        sign_in(&p.snapshot("puuid-b"), "puuid-b", "Bravo");
        copy_session(&p.snapshot("puuid-b"), &p.riot_data).unwrap();
        assert_eq!(p.current().unwrap().puuid, "puuid-b");
        assert!(!p.riot_data.join(RUNTIME_DIR).exists());
    }

    #[test]
    fn signed_out_needs_a_missing_or_cleared_session() {
        let s = sandbox("signed-out");
        let p = &s.paths;
        let file = p.riot_data.join(SESSION_FILE);
        assert!(p.signed_out(), "no file");
        sign_in(&p.riot_data, "puuid-a", "Alpha");
        assert!(!p.signed_out());
        fs::write(
            &file,
            "psl:\n    authorization:\n        riot-client: null\n",
        )
        .unwrap();
        assert!(p.signed_out(), "cleared by the client");
        fs::write(
            &file,
            "psl:\n    authorization:\n        riot-client:\n            v2: x\n",
        )
        .unwrap();
        assert!(!p.signed_out(), "a format Switcher doesn't know");
        assert!(p.current().is_none());
    }

    #[test]
    fn opening_only_the_client_keeps_the_remembered_game() {
        let mut acc = account("puuid-a", "Alpha");
        acc.launched(None, 5);
        assert_eq!((acc.game, acc.last_used), (Some(Game::Valorant), 5));
        acc.launched(Some(Game::Tft), 6);
        assert_eq!((acc.game, acc.last_used), (Some(Game::Tft), 6));
        acc.remember_game = false;
        acc.launched(Some(Game::League), 7);
        assert_eq!(acc.game, Some(Game::Tft), "not asked to remember");
    }

    /// The stored game must never change its spelling: older versions drop an
    /// account whose game they don't know.
    #[test]
    fn stored_games_keep_their_names() {
        for (game, name) in [
            (Game::League, "\"league\""),
            (Game::Valorant, "\"valorant\""),
            (Game::Tft, "\"tft\""),
        ] {
            assert_eq!(serde_json::to_string(&game).unwrap(), name);
            assert_eq!(serde_json::from_str::<Game>(name).unwrap(), game);
        }
    }

    #[test]
    fn accounts_round_trip_sorted_by_label() {
        let s = sandbox("round-trip");
        s.paths
            .create_account(&account("puuid-b", "bravo"))
            .unwrap();
        s.paths
            .create_account(&account("puuid-a", "Alpha"))
            .unwrap();
        let list = s.paths.accounts();
        let labels: Vec<_> = list.iter().map(|a| a.label.as_str()).collect();
        assert_eq!(labels, ["Alpha", "bravo"]);
        assert_eq!(list[0].game, Some(Game::Valorant));
        assert!(list[0].remember_game);

        s.paths.remove("puuid-a").unwrap();
        assert_eq!(s.paths.accounts().len(), 1);
        assert_eq!(s.paths.trash().len(), 1, "removed accounts go to the trash");
        assert!(s.paths.remove("puuid-a").is_ok(), "removing twice is fine");
        assert_eq!(s.paths.trash().len(), 1);
    }

    #[test]
    fn accounts_skips_trash_swap_and_broken_folders() {
        let s = sandbox("skip-rules");
        let p = &s.paths;
        p.create_account(&account("puuid-a", "Alpha")).unwrap();
        for name in [".trash", "puuid-b@123", "puuid-c.swap-old", "puuid-d"] {
            let dir = p.profiles.join(name);
            fs::create_dir_all(&dir).unwrap();
            let meta = serde_json::to_string(&account("puuid-x", name)).unwrap();
            let meta = if name == "puuid-d" { "{ broken" } else { &meta };
            fs::write(dir.join("meta.json"), meta).unwrap();
        }
        let labels: Vec<_> = p.accounts().into_iter().map(|a| a.label).collect();
        assert_eq!(labels, ["Alpha"]);
        assert!(
            p.profiles.join("puuid-d").join("meta.json").exists(),
            "listing never changes anything"
        );
    }

    #[test]
    fn write_refuses_missing_account_but_create_makes_it() {
        let s = sandbox("write-missing");
        let acc = account("puuid-a", "Alpha");
        assert_eq!(
            s.paths.write(&acc).unwrap_err(),
            "That account isn't saved anymore."
        );
        assert!(!s.paths.profiles.join("puuid-a").exists());
        s.paths.create_account(&acc).unwrap();
        s.paths.write(&acc).unwrap();
        assert_eq!(s.paths.accounts().len(), 1);
        assert!(s.paths.create_account(&account("../evil", "x")).is_err());
        assert!(s.paths.create_account(&account("a@1", "x")).is_err());
    }

    #[test]
    fn failed_meta_write_keeps_old_file() {
        let s = sandbox("atomic-meta");
        let p = &s.paths;
        p.create_account(&account("puuid-a", "Alpha")).unwrap();
        // A folder where the temp file goes makes the write fail early.
        let tmp = p.profiles.join("puuid-a").join("meta.json.tmp");
        fs::create_dir_all(tmp.join("blocker")).unwrap();
        assert!(p.write(&account("puuid-a", "Changed")).is_err());
        assert_eq!(p.account("puuid-a").unwrap().label, "Alpha");

        fs::create_dir_all(s.root.join("settings.json.tmp").join("blocker")).unwrap();
        assert!(p.write_settings(&Settings::default()).is_err());
        assert!(!p.settings().keep_open);
    }

    #[test]
    fn repair_restores_swap_in_folders_without_meta_and_drops_tmp() {
        let s = sandbox("repair");
        let dir = s.paths.profiles.join("puuid-a");
        sign_in(&dir.join("Data.swap-old"), "puuid-a", "Alpha");
        fs::write(dir.join("meta.json.tmp"), "half").unwrap();
        s.paths.repair();
        assert_eq!(owner(&dir.join("Data")), "puuid-a");
        assert!(!dir.join("meta.json.tmp").exists());
    }

    #[test]
    fn recovers_missing_and_corrupt_meta() {
        let s = sandbox("recover");
        let p = &s.paths;
        sign_in(&p.snapshot("puuid-a"), "puuid-a", "Alpha");
        sign_in(&p.snapshot("puuid-b"), "puuid-b", "Bravo");
        fs::write(p.profiles.join("puuid-b").join("meta.json"), "{ broken").unwrap();
        p.create_account(&account("puuid-c", "Kept")).unwrap();
        sign_in(&p.snapshot("puuid-c"), "puuid-c", "Charlie");

        let mut got = p.recover_meta();
        got.sort();
        assert_eq!(got, ["Alpha#EUW", "Bravo#EUW"]);
        let a = p.account("puuid-a").unwrap();
        assert_eq!(
            (a.label.as_str(), a.riot_id.as_str()),
            ("Alpha#EUW", "Alpha#EUW")
        );
        assert_eq!(
            fs::read_to_string(p.profiles.join("puuid-b").join("meta.json.corrupt")).unwrap(),
            "{ broken"
        );
        assert_eq!(
            p.account("puuid-c").unwrap().label,
            "Kept",
            "valid meta untouched"
        );
        assert!(p.recover_meta().is_empty(), "nothing left to recover");
    }

    #[test]
    fn recovery_ignores_mismatched_trash_and_swap_folders() {
        let s = sandbox("recover-skip");
        let p = &s.paths;
        sign_in(
            &p.profiles.join("wrong-name").join("Data"),
            "puuid-a",
            "Alpha",
        );
        sign_in(
            &p.profiles.join("puuid-b@123").join("Data"),
            "puuid-b",
            "Bravo",
        );
        sign_in(
            &p.profiles.join("puuid-c.swap-old").join("Data"),
            "puuid-c.swap-old",
            "C",
        );
        sign_in(
            &p.trash.join("puuid-d@123").join("Data"),
            "puuid-d",
            "Delta",
        );
        assert!(p.recover_meta().is_empty());
        assert!(p.accounts().is_empty());
        assert!(!p.profiles.join("wrong-name").join("meta.json").exists());
    }

    #[test]
    fn trash_round_trip_and_delete_now() {
        let s = sandbox("trash");
        let p = &s.paths;
        p.create_account(&account("puuid-a", "Alpha")).unwrap();
        sign_in(&p.snapshot("puuid-a"), "puuid-a", "Alpha");
        p.remove("puuid-a").unwrap();
        assert!(p.accounts().is_empty());
        assert!(
            p.write(&account("puuid-a", "Late")).is_err(),
            "a late write can't bring it back"
        );

        let t = p.trash();
        assert_eq!(t.len(), 1);
        assert_eq!(
            (t[0].puuid.as_str(), t[0].label.as_str()),
            ("puuid-a", "Alpha")
        );
        assert_eq!(t[0].riot_id, "Alpha#EUW");
        assert!(t[0].id.starts_with("puuid-a@"));

        let acc = p.restore(&t[0].id, false).unwrap();
        assert_eq!(acc.label, "Alpha");
        assert_eq!(owner(&p.snapshot("puuid-a")), "puuid-a");
        assert!(p.trash().is_empty());

        p.remove_with("puuid-a", false).unwrap();
        let id = p.trash()[0].id.clone();
        p.delete_now(&id).unwrap();
        assert!(p.trash().is_empty() && p.accounts().is_empty());
        assert!(p.delete_now(&id).is_ok(), "deleting twice is fine");
        assert!(p.delete_now("../puuid-a@1").is_err());
        assert!(p.restore(&id, false).is_err());

        p.create_account(&account("puuid-b", "Bravo")).unwrap();
        p.remove_with("puuid-b", true).unwrap();
        assert!(p.trash().is_empty(), "permanent removal skips the trash");
        assert!(!p.profiles.join("puuid-b").exists());
    }

    #[test]
    fn restore_conflict_needs_replace() {
        let s = sandbox("restore-conflict");
        let p = &s.paths;
        p.create_account(&account("puuid-a", "Old")).unwrap();
        p.remove("puuid-a").unwrap();
        let old_id = p.trash()[0].id.clone();
        p.create_account(&account("puuid-a", "New")).unwrap();

        let err = p.restore(&old_id, false).unwrap_err();
        assert!(err.starts_with(ALREADY_SAVED), "{err}");
        assert_eq!(p.account("puuid-a").unwrap().label, "New");

        assert_eq!(p.restore(&old_id, true).unwrap().label, "Old");
        assert_eq!(p.account("puuid-a").unwrap().label, "Old");
        let t = p.trash();
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].label, "New", "the replaced copy went to the trash");
    }

    #[test]
    fn purge_trash_deletes_only_old_entries() {
        let s = sandbox("purge");
        let p = &s.paths;
        let now = 100 * TRASH_KEEP_MS;
        for (id, label) in [
            (format!("puuid-a@{}", now - TRASH_KEEP_MS - 1), "Old"),
            (format!("puuid-b@{}", now - 1000), "Recent"),
        ] {
            let dir = p.trash.join(id);
            fs::create_dir_all(&dir).unwrap();
            let puuid = dir
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .split('@')
                .next()
                .unwrap();
            fs::write(
                dir.join("meta.json"),
                serde_json::to_string(&account(puuid, label)).unwrap(),
            )
            .unwrap();
        }
        fs::create_dir_all(p.trash.join("not-an-entry")).unwrap();
        p.purge_trash(now, TRASH_KEEP_MS);
        let labels: Vec<_> = p.trash().into_iter().map(|t| t.label).collect();
        assert_eq!(labels, ["Recent"]);
        assert!(p.trash.join("not-an-entry").exists());
    }

    /// meta.json written by an older version (no newer fields, BOM from
    /// PowerShell) must still load, or the account vanishes from the list.
    #[test]
    fn reads_old_meta_json_without_newer_fields() {
        let s = sandbox("old-meta");
        let dir = s.paths.profiles.join("puuid-a");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("meta.json"),
            "\u{feff}{\"puuid\":\"puuid-a\",\"riotId\":\"Alpha#EUW\",\"label\":\"Main\"}",
        )
        .unwrap();
        let acc = s.paths.account("puuid-a").unwrap();
        assert_eq!(acc.label, "Main");
        assert_eq!(
            (acc.game, acc.remember_game, acc.expired),
            (None, false, false)
        );
    }

    #[test]
    fn settings_default_when_missing_and_round_trip() {
        let s = sandbox("settings");
        assert!(!s.paths.settings().keep_open);
        s.paths
            .write_settings(&Settings {
                keep_open: true,
                ..Default::default()
            })
            .unwrap();
        assert!(s.paths.settings().keep_open);
    }

    fn legacy_profile(legacy: &Path, folder: &str, meta: &str, with_session: bool) {
        let data = legacy.join(folder).join("Data");
        fs::create_dir_all(&data).unwrap();
        fs::write(legacy.join(folder).join("meta.json"), meta).unwrap();
        if with_session {
            fs::write(data.join(SESSION_FILE), "session").unwrap();
        }
    }

    #[test]
    fn imports_valid_legacy_profiles_only() {
        let s = sandbox("legacy");
        let legacy = s.root.join("legacy");
        legacy_profile(
            &legacy,
            "good",
            r#"{"Puuid":"puuid-a","RiotId":"Alpha#EUW","Label":"Main"}"#,
            true,
        );
        legacy_profile(&legacy, "no-puuid", r#"{"RiotId":"X#1","Label":"X"}"#, true);
        legacy_profile(
            &legacy,
            "no-session",
            r#"{"Puuid":"puuid-c","Label":"C"}"#,
            false,
        );
        legacy_profile(&legacy, "broken", "not json", true);

        s.paths.import_legacy_from(&legacy);
        let list = s.paths.accounts();
        assert_eq!(list.len(), 1);
        assert_eq!(
            (list[0].puuid.as_str(), list[0].label.as_str()),
            ("puuid-a", "Main")
        );
        assert!(s.paths.snapshot("puuid-a").join(SESSION_FILE).exists());
        assert!(
            legacy.join("good").join("Data").join(SESSION_FILE).exists(),
            "legacy folder untouched"
        );
    }

    #[test]
    fn legacy_import_skipped_when_accounts_exist() {
        let s = sandbox("legacy-skip");
        let legacy = s.root.join("legacy");
        legacy_profile(
            &legacy,
            "good",
            r#"{"Puuid":"puuid-a","Label":"Main"}"#,
            true,
        );
        s.paths
            .create_account(&account("puuid-z", "Existing"))
            .unwrap();
        s.paths.import_legacy_from(&legacy);
        assert_eq!(s.paths.accounts().len(), 1);
        assert!(
            s.paths.settings().legacy_imported,
            "existing users get the flag too"
        );
    }

    #[test]
    fn legacy_import_runs_once() {
        let s = sandbox("legacy-once");
        let legacy = s.root.join("legacy");
        legacy_profile(
            &legacy,
            "good",
            r#"{"Puuid":"puuid-a","Label":"Main"}"#,
            true,
        );
        s.paths
            .write_settings(&Settings {
                keep_open: true,
                ..Default::default()
            })
            .unwrap();
        s.paths.import_legacy_from(&legacy);
        let settings = s.paths.settings();
        assert!(settings.legacy_imported && settings.keep_open);
        assert_eq!(s.paths.accounts().len(), 1);

        s.paths.remove_with("puuid-a", true).unwrap();
        s.paths.import_legacy_from(&legacy);
        assert!(
            s.paths.accounts().is_empty(),
            "not re-imported after removal"
        );
    }

    #[test]
    fn legacy_import_skipped_when_trash_has_accounts() {
        let s = sandbox("legacy-trash");
        let legacy = s.root.join("legacy");
        legacy_profile(
            &legacy,
            "good",
            r#"{"Puuid":"puuid-a","Label":"Main"}"#,
            true,
        );
        s.paths.create_account(&account("puuid-z", "Gone")).unwrap();
        s.paths.remove("puuid-z").unwrap();
        s.paths.import_legacy_from(&legacy);
        assert!(s.paths.accounts().is_empty());
        assert!(s.paths.settings().legacy_imported);
    }
}
