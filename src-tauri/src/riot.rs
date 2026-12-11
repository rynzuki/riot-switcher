//! Finding, closing and starting the Riot Client and its games.

use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    process::Command,
    thread,
    time::{Duration, Instant},
};
use sysinfo::{ProcessesToUpdate, System};

const RIOT_PROCS: &[&str] = &[
    "RiotClientServices.exe",
    "Riot Client.exe",
    "RiotClientUx.exe",
    "RiotClientUxRender.exe",
    "RiotClientCrashHandler.exe",
    "LeagueClient.exe",
    "LeagueClientUx.exe",
    "LeagueClientUxRender.exe",
    "LeagueCrashHandler.exe",
    "LeagueCrashHandler64.exe",
    "League of Legends.exe",
    "VALORANT.exe",
    "VALORANT-Win64-Shipping.exe",
];

const GAME_PROCS: &[(&str, &str)] = &[
    ("League of Legends.exe", "League of Legends"),
    ("VALORANT-Win64-Shipping.exe", "VALORANT"),
];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Game {
    League,
    Valorant,
    Tft,
}

impl Game {
    /// TFT lives inside the League client, so it launches the same product.
    fn product(self) -> &'static str {
        match self {
            Game::League | Game::Tft => "league_of_legends",
            Game::Valorant => "valorant",
        }
    }
}

pub fn client_path() -> Option<PathBuf> {
    let installs =
        PathBuf::from(std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".into()))
            .join(r"Riot Games\RiotClientInstalls.json");
    if let Ok(text) = std::fs::read_to_string(installs) {
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) {
            for key in ["rc_default", "rc_live"] {
                if let Some(p) = json.get(key).and_then(|v| v.as_str()).map(PathBuf::from) {
                    if p.exists() {
                        return Some(p);
                    }
                }
            }
        }
    }
    let fallback = PathBuf::from(r"C:\Riot Games\Riot Client\RiotClientServices.exe");
    fallback.exists().then_some(fallback)
}

fn processes() -> Result<System, String> {
    let mut sys = System::new().map_err(|e| format!("Couldn't list running programs: {e}"))?;
    sys.refresh_processes(ProcessesToUpdate::All, true);
    Ok(sys)
}

fn is_riot(name: &std::ffi::OsStr) -> bool {
    RIOT_PROCS.iter().any(|p| name.eq_ignore_ascii_case(p))
}

pub fn riot_running() -> bool {
    processes().is_ok_and(|s| s.processes().values().any(|p| is_riot(p.name())))
}

/// Display name of a game that is running right now, if any.
pub fn running_game() -> Option<&'static str> {
    let sys = processes().ok()?;
    GAME_PROCS.iter().find_map(|(exe, name)| {
        sys.processes()
            .values()
            .any(|p| p.name().eq_ignore_ascii_case(exe))
            .then_some(*name)
    })
}

/// Force-closes every Riot process and waits until they're gone so their
/// file handles on the session folder are released.
pub fn stop_all() -> Result<(), String> {
    let sys = processes()?;
    let mut any = false;
    for p in sys.processes().values().filter(|p| is_riot(p.name())) {
        p.kill();
        any = true;
    }
    if !any {
        return Ok(());
    }
    let deadline = Instant::now() + Duration::from_secs(15);
    while riot_running() {
        if Instant::now() > deadline {
            return Err(
                "Riot didn't close within 15 seconds. Close it manually and try again.".into(),
            );
        }
        thread::sleep(Duration::from_millis(300));
    }
    thread::sleep(Duration::from_millis(700));
    Ok(())
}

pub fn launch(game: Option<Game>) -> Result<(), String> {
    let exe = client_path()
        .ok_or("Couldn't find RiotClientServices.exe. Is the Riot Client installed?")?;
    let mut cmd = Command::new(exe);
    if let Some(g) = game {
        cmd.arg(format!("--launch-product={}", g.product()))
            .arg("--launch-patchline=live");
    }
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Couldn't start the Riot Client: {e}"))
}
