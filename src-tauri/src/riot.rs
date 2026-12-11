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

/// Starts the Riot Client, and the game if one is given.
///
/// `--launch-product` alone isn't enough after a switch: the client reads it
/// before it has finished signing in with the restored session and just shows
/// the game's page. So we also wait for the client's local API to report a
/// signed-in session and ask it to start the game from there.
pub fn launch(game: Option<Game>) -> Result<(), String> {
    let exe = client_path()
        .ok_or("Couldn't find RiotClientServices.exe. Is the Riot Client installed?")?;
    let mut cmd = Command::new(exe);
    if let Some(g) = game {
        cmd.arg(format!("--launch-product={}", g.product()))
            .arg("--launch-patchline=live");
    }
    cmd.spawn()
        .map_err(|e| format!("Couldn't start the Riot Client: {e}"))?;
    if let Some(g) = game {
        thread::spawn(move || local_api::launch_when_ready(g.product()));
    }
    Ok(())
}

/// The Riot Client's local HTTPS API, found through its lockfile.
mod local_api {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use std::{
        path::PathBuf,
        thread,
        time::{Duration, Instant},
    };
    use ureq::{Agent, tls::TlsConfig};

    struct Api {
        agent: Agent,
        base: String,
        auth: String,
    }

    fn lockfile() -> PathBuf {
        PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default())
            .join(r"Riot Games\Riot Client\Config\lockfile")
    }

    impl Api {
        /// Lockfile format: `name:pid:port:password:protocol`.
        fn connect() -> Option<Api> {
            let text = std::fs::read_to_string(lockfile()).ok()?;
            let parts: Vec<&str> = text.trim().split(':').collect();
            let (port, password) = (parts.get(2)?, parts.get(3)?);
            let agent: Agent = Agent::config_builder()
                // The client serves a self-signed certificate on localhost.
                .tls_config(TlsConfig::builder().disable_verification(true).build())
                .timeout_global(Some(Duration::from_secs(5)))
                .http_status_as_error(false)
                .build()
                .into();
            Some(Api {
                agent,
                base: format!("https://127.0.0.1:{port}"),
                auth: format!("Basic {}", STANDARD.encode(format!("riot:{password}"))),
            })
        }

        fn get(&self, path: &str) -> Option<(u16, String)> {
            let mut res = self
                .agent
                .get(format!("{}{path}", self.base))
                .header("Authorization", &self.auth)
                .call()
                .ok()?;
            let status = res.status().as_u16();
            Some((status, res.body_mut().read_to_string().unwrap_or_default()))
        }

        fn post(&self, path: &str) -> Option<u16> {
            self.agent
                .post(format!("{}{path}", self.base))
                .header("Authorization", &self.auth)
                .send_empty()
                .ok()
                .map(|r| r.status().as_u16())
        }

        fn signed_in(&self) -> bool {
            self.get("/rso-auth/v1/authorization")
                .is_some_and(|(s, _)| s == 200)
        }

        /// The game (or the League client) is already starting or running.
        fn game_session(&self, product: &str) -> bool {
            self.get("/product-session/v1/external-sessions")
                .filter(|(s, _)| *s == 200)
                .and_then(|(_, b)| serde_json::from_str::<serde_json::Value>(&b).ok())
                .and_then(|v| v.as_object().cloned())
                .is_some_and(|m| {
                    m.values()
                        .any(|s| s.get("productId").and_then(|p| p.as_str()) == Some(product))
                })
        }
    }

    pub fn launch_when_ready(product: &str) {
        let deadline = Instant::now() + Duration::from_secs(120);
        let mut signed_in_at: Option<Instant> = None;
        while Instant::now() < deadline {
            thread::sleep(Duration::from_secs(1));
            // Re-read every time: the old lockfile can linger until the new client writes its own.
            let Some(api) = Api::connect() else { continue };
            if !api.signed_in() {
                continue;
            }
            // Give `--launch-product` a moment in case it starts the game on its own.
            let since = *signed_in_at.get_or_insert_with(Instant::now);
            if since.elapsed() < Duration::from_secs(3) {
                continue;
            }
            if api.game_session(product) {
                return;
            }
            let path = format!("/product-launcher/v1/products/{product}/patchlines/live");
            if api.post(&path).is_some_and(|s| (200..300).contains(&s)) {
                return;
            }
        }
    }
}
