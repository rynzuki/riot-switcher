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
        if !self.accounts().is_empty() {
            return;
        }
        let Ok(appdata) = std::env::var("APPDATA") else {
            return;
        };
        let legacy = PathBuf::from(appdata).join(r"RiotSwitcher\profiles");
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
