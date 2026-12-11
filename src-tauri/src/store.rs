//! Saved accounts (one folder per account) and app settings.

use crate::{
    fsx,
    riot::Game,
    session::{self, Identity, SESSION_FILE},
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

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

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default)]
    pub keep_open: bool,
}

pub struct Paths {
    /// The Riot Client's live session folder.
    pub riot_data: PathBuf,
    pub profiles: PathBuf,
    pub settings: PathBuf,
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

    pub fn accounts(&self) -> Vec<Account> {
        let mut list: Vec<Account> = fs::read_dir(&self.profiles)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| read_json(&e.path().join("meta.json")))
            .collect();
        list.sort_by_key(|a| a.label.to_lowercase());
        list
    }

    pub fn write(&self, acc: &Account) -> Result<(), String> {
        let dir = self.dir(&acc.puuid);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let json = serde_json::to_string_pretty(acc).map_err(|e| e.to_string())?;
        fs::write(dir.join("meta.json"), json).map_err(|e| e.to_string())
    }

    pub fn remove(&self, puuid: &str) -> Result<(), String> {
        let dir = self.dir(puuid);
        if dir.exists() {
            fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn settings(&self) -> Settings {
        read_json(&self.settings).unwrap_or_default()
    }

    pub fn write_settings(&self, s: &Settings) -> Result<(), String> {
        fs::write(
            &self.settings,
            serde_json::to_string_pretty(s).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())
    }

    pub fn current(&self) -> Option<Identity> {
        session::read_identity(&self.riot_data)
    }

    /// Copies the live session into its account folder. Riot rotates its
    /// tokens, so this keeps the saved copy working. With `create`, an
    /// account that isn't saved yet gets added (named `label` or its Riot ID).
    pub fn save_current(
        &self,
        create: bool,
        label: Option<String>,
    ) -> Result<Option<Account>, String> {
        let Some(id) = self.current() else {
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
        fsx::replace_dir(
            Some(&self.riot_data),
            &self.snapshot(&id.puuid),
            Some(SESSION_FILE),
        )
        .map_err(|e| format!("Couldn't save the session: {e}"))?;
        if let Some(l) = label
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
        {
            acc.label = l;
        }
        acc.riot_id = id.riot_id;
        acc.saved_at = now_ms();
        acc.expired = false;
        self.write(&acc)?;
        Ok(Some(acc))
    }

    pub fn repair(&self) {
        fsx::repair_interrupted(&self.riot_data);
        for acc in self.accounts() {
            fsx::repair_interrupted(&self.snapshot(&acc.puuid));
        }
    }

    /// One-time import of accounts saved by the earlier PowerShell switcher
    /// (%APPDATA%\RiotSwitcher\profiles). The old folder is left untouched.
    pub fn import_legacy(&self) {
        if let Ok(appdata) = std::env::var("APPDATA") {
            self.import_legacy_from(&PathBuf::from(appdata).join(r"RiotSwitcher\profiles"));
        }
    }

    fn import_legacy_from(&self, legacy: &Path) {
        if !self.accounts().is_empty() {
            return;
        }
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
            if puuid.is_empty() || !data.join(SESSION_FILE).exists() {
                continue;
            }
            if fsx::replace_dir(Some(&data), &self.snapshot(&puuid), Some(SESSION_FILE)).is_ok() {
                let _ = self.write(&Account {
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
            format!("psl:\n    authorization:\n        riot-client:\n            id_token: \"{token}\"\nriot-login:\n    persist: true\n"),
        )
        .unwrap();
        fs::write(dir.join("Sessions").join("owner"), puuid).unwrap();
    }

    fn owner(dir: &Path) -> String {
        fs::read_to_string(dir.join("Sessions").join("owner")).unwrap()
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
        s.paths.write(&old).unwrap();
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
            fsx::replace_dir(Some(&p.snapshot(to)), &p.riot_data, Some(SESSION_FILE)).unwrap();
            assert_eq!(p.current().unwrap().puuid, to);
            assert_eq!(owner(&p.riot_data), to);
            assert_eq!(owner(&p.snapshot(from)), from);
            assert_eq!(owner(&p.snapshot(to)), to);
        }
    }

    #[test]
    fn accounts_round_trip_sorted_by_label() {
        let s = sandbox("round-trip");
        s.paths.write(&account("puuid-b", "bravo")).unwrap();
        s.paths.write(&account("puuid-a", "Alpha")).unwrap();
        let list = s.paths.accounts();
        let labels: Vec<_> = list.iter().map(|a| a.label.as_str()).collect();
        assert_eq!(labels, ["Alpha", "bravo"]);
        assert_eq!(list[0].game, Some(Game::Valorant));
        assert!(list[0].remember_game);

        s.paths.remove("puuid-a").unwrap();
        assert_eq!(s.paths.accounts().len(), 1);
        assert!(s.paths.remove("puuid-a").is_ok(), "removing twice is fine");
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
            .write_settings(&Settings { keep_open: true })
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
        s.paths.write(&account("puuid-z", "Existing")).unwrap();
        s.paths.import_legacy_from(&legacy);
        assert_eq!(s.paths.accounts().len(), 1);
    }
}
