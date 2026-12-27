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
    if let Ok(text) = std::fs::read_to_string(installs)
        && let Ok(json) = serde_json::from_str::<serde_json::Value>(&text)
    {
        for key in ["rc_default", "rc_live"] {
            if let Some(p) = json.get(key).and_then(|v| v.as_str()).map(PathBuf::from)
                && p.exists()
            {
                return Some(p);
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

/// A Riot or League client the user would notice closing. Unlike
/// `riot_running`, a leftover crash handler on its own doesn't count.
pub fn client_open() -> bool {
    processes().is_ok_and(|s| {
        s.processes().values().any(|p| {
            let name = p.name();
            is_riot(name)
                && !name
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .contains("crashhandler")
        })
    })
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

/// The client says someone is signed in. False when it can't be asked.
pub fn signed_in() -> bool {
    local_api::signed_in()
}

fn client_running() -> bool {
    processes().is_ok_and(|s| {
        s.processes()
            .values()
            .any(|p| p.name().eq_ignore_ascii_case("RiotClientServices.exe"))
    })
}

/// Closes every Riot process and waits until they're gone so their file
/// handles on the session folder are released.
///
/// The client is first asked to quit through its local API, which lets it
/// write its own files cleanly; anything still running after that (or when the
/// client doesn't take the request) is force-closed as before. The polite
/// attempt never turns into an error of its own.
pub fn stop_all() -> Result<(), String> {
    if !processes()?.processes().values().any(|p| is_riot(p.name())) {
        return Ok(());
    }
    let started = Instant::now();
    match local_api::quit() {
        Some(path) => {
            let deadline = Instant::now() + Duration::from_secs(10);
            while client_running() && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(250));
            }
            log::info!(
                "Riot Client accepted {path}; {} after {} ms",
                if client_running() {
                    "still running"
                } else {
                    "exited"
                },
                started.elapsed().as_millis()
            );
        }
        None => log::info!("Graceful quit unsupported, force-closing Riot"),
    }

    let sys = processes()?;
    let mut killed = 0;
    for p in sys.processes().values().filter(|p| is_riot(p.name())) {
        p.kill();
        killed += 1;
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
    // Handles can outlive the process by a moment.
    thread::sleep(Duration::from_millis(700));
    log::info!(
        "Riot closed after {} ms ({killed} process(es) force-closed)",
        started.elapsed().as_millis()
    );
    Ok(())
}

/// What launch tracking saw, reported through `launch`'s callback.
pub enum LaunchStatus {
    /// The client reports a signed-in session; `puuid` is who, when it could tell.
    SignedIn {
        puuid: Option<String>,
    },
    GameStarting,
    TimedOut,
    /// The client answered the game launch request with this HTTP status.
    LaunchRefused(u16),
}

/// Receives launch tracking results.
pub type Report = Box<dyn Fn(LaunchStatus) + Send>;
/// Says whether this launch is still the latest one; tracking stops silently
/// once it returns false.
pub type StillCurrent = Box<dyn Fn() -> bool + Send>;

/// Starts the Riot Client, and the game if one is given.
///
/// `--launch-product` alone isn't enough after a switch: the client reads it
/// before it has finished signing in with the restored session and just shows
/// the game's page. So we also wait for the client's local API to report a
/// signed-in session and ask it to start the game from there.
///
/// With `report`, the same wait also tells the caller who signed in and
/// whether the game started (tracked without a game too, until sign-in).
/// `still_current` lets a newer launch take over: once it returns false,
/// nothing more is posted to the client or reported.
pub fn launch(
    game: Option<Game>,
    report: Option<Report>,
    still_current: Option<StillCurrent>,
) -> Result<(), String> {
    let exe = client_path()
        .ok_or("Couldn't find RiotClientServices.exe. Is the Riot Client installed?")?;
    let mut cmd = Command::new(exe);
    if let Some(g) = game {
        cmd.arg(format!("--launch-product={}", g.product()))
            .arg("--launch-patchline=live");
    }
    cmd.spawn()
        .map_err(|e| format!("Couldn't start the Riot Client: {e}"))?;
    if game.is_some() || report.is_some() {
        let product = game.map(Game::product);
        thread::spawn(move || local_api::track(product, report, still_current));
    }
    Ok(())
}

/// The Riot Client's local HTTPS API, found through its lockfile.
mod local_api {
    use super::{LaunchStatus, Report, StillCurrent};
    use crate::redact;
    use base64::{Engine, engine::general_purpose::STANDARD};
    use serde_json::Value;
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

    pub fn signed_in() -> bool {
        Api::connect().is_some_and(|api| api.signed_in())
    }

    /// Endpoints that ask the client to quit, newest first. Which one exists
    /// depends on the client version.
    const QUIT_PATHS: &[&str] = &[
        "/process-control/v1/process/quit",
        "/riot-client-lifecycle/v1/quit",
    ];

    /// Asks a running client to quit. Returns the endpoint that accepted.
    pub fn quit() -> Option<&'static str> {
        let api = Api::connect()?;
        QUIT_PATHS
            .iter()
            .copied()
            .find(|p| api.post(p).is_some_and(|s| (200..300).contains(&s)))
    }

    /// Non-2xx answers to the game launch request before we call it refused.
    /// A client that is still settling after sign-in can refuse once or twice.
    const REFUSALS: u32 = 5;

    /// Waits for sign-in, reports who it is, then makes sure the game starts.
    pub fn track(
        product: Option<&str>,
        report: Option<Report>,
        still_current: Option<StillCurrent>,
    ) {
        let current = || still_current.as_ref().is_none_or(|f| f());
        let send = |status: LaunchStatus| {
            if let Some(r) = &report
                && current()
            {
                r(status);
            }
        };
        let started = Instant::now();
        let deadline = started + Duration::from_secs(120);
        let mut signed_in_at: Option<Instant> = None;
        let mut refusals = 0;
        while Instant::now() < deadline {
            thread::sleep(Duration::from_secs(1));
            if !current() {
                log::info!("Launch tracking stopped: a newer launch took over");
                return;
            }
            // Re-read every time: the old lockfile can linger until the new client writes its own.
            let Some(api) = Api::connect() else { continue };
            if !api.signed_in() {
                continue;
            }
            let since = match signed_in_at {
                Some(t) => t,
                None => {
                    let now = Instant::now();
                    signed_in_at = Some(now);
                    let puuid = api.puuid(&current);
                    if !current() {
                        return;
                    }
                    log::info!(
                        "Signed in after {} ms as {}",
                        started.elapsed().as_millis(),
                        puuid
                            .as_deref()
                            .map_or_else(|| "unknown".into(), redact::id)
                    );
                    send(LaunchStatus::SignedIn { puuid });
                    now
                }
            };
            let Some(product) = product else { return };
            // Give `--launch-product` a moment in case it starts the game on its own.
            if since.elapsed() < Duration::from_secs(3) {
                continue;
            }
            if api.game_session(product) {
                log::info!(
                    "Game session found after {} ms",
                    started.elapsed().as_millis()
                );
                send(LaunchStatus::GameStarting);
                return;
            }
            if !current() {
                return;
            }
            let path = format!("/product-launcher/v1/products/{product}/patchlines/live");
            match api.post(&path) {
                Some(s) if (200..300).contains(&s) => {
                    log::info!(
                        "Game launch accepted after {} ms",
                        started.elapsed().as_millis()
                    );
                    send(LaunchStatus::GameStarting);
                    return;
                }
                Some(s) => {
                    refusals += 1;
                    log::info!("Game launch request answered {s} ({refusals}/{REFUSALS})");
                    if refusals >= REFUSALS {
                        send(LaunchStatus::LaunchRefused(s));
                        return;
                    }
                }
                None => {}
            }
        }
        log::info!("Launch tracking timed out after 120 s");
        send(LaunchStatus::TimedOut);
    }

    impl Api {
        /// Who the client signed in as. The userinfo endpoint can lag the
        /// authorization by a moment, so it is retried for up to 5 s before
        /// falling back to the entitlements token.
        fn puuid(&self, current: &dyn Fn() -> bool) -> Option<String> {
            let until = Instant::now() + Duration::from_secs(5);
            loop {
                if let Some(sub) = self
                    .get("/rso-auth/v1/authorization/userinfo")
                    .filter(|(s, _)| *s == 200)
                    .and_then(|(_, b)| parse_userinfo(&b))
                {
                    return Some(sub);
                }
                if Instant::now() >= until || !current() {
                    break;
                }
                thread::sleep(Duration::from_millis(500));
            }
            self.get("/entitlements/v1/token")
                .filter(|(s, _)| *s == 200)
                .and_then(|(_, b)| parse_entitlements(&b))
        }
    }

    /// `{ "userInfo": "<json string>" }` → its `sub`. The inner object sent
    /// as is (not as a string) is accepted too, in case a client does that.
    pub(super) fn parse_userinfo(body: &str) -> Option<String> {
        let v: Value = serde_json::from_str(body).ok()?;
        let inner = match v.get("userInfo")? {
            Value::String(s) => serde_json::from_str(s).ok()?,
            other => other.clone(),
        };
        non_empty(inner.get("sub")?)
    }

    /// `{ "subject": "<puuid>", ... }` from `/entitlements/v1/token`.
    pub(super) fn parse_entitlements(body: &str) -> Option<String> {
        let v: Value = serde_json::from_str(body).ok()?;
        non_empty(v.get("subject")?)
    }

    fn non_empty(v: &Value) -> Option<String> {
        v.as_str().filter(|s| !s.is_empty()).map(str::to_string)
    }
}

#[cfg(test)]
mod tests {
    use super::local_api::{parse_entitlements, parse_userinfo};

    #[test]
    fn reads_puuid_from_userinfo() {
        let body =
            r#"{"userInfo":"{\"sub\":\"abc-123\",\"acct\":{\"game_name\":\"P\"}}","username":"x"}"#;
        assert_eq!(parse_userinfo(body).as_deref(), Some("abc-123"));
        let object = r#"{"userInfo":{"sub":"abc-123"}}"#;
        assert_eq!(parse_userinfo(object).as_deref(), Some("abc-123"));
        for bad in [
            "",
            "not json",
            "{}",
            r#"{"userInfo":"not json"}"#,
            r#"{"userInfo":"{\"sub\":\"\"}"}"#,
            r#"{"userInfo":"{\"sub\":5}"}"#,
        ] {
            assert_eq!(parse_userinfo(bad), None, "{bad}");
        }
    }

    #[test]
    fn reads_puuid_from_entitlements() {
        let body =
            r#"{"accessToken":"t","entitlements":[],"issuer":"i","subject":"abc-123","token":"e"}"#;
        assert_eq!(parse_entitlements(body).as_deref(), Some("abc-123"));
        assert_eq!(parse_entitlements(r#"{"subject":""}"#), None);
        assert_eq!(parse_entitlements("{}"), None);
        assert_eq!(parse_entitlements("<html>"), None);
    }
}
