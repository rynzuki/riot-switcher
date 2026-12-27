//! Finding, closing and starting the Riot Client and its games.

use crate::session::find_value;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};
use sysinfo::{ProcessesToUpdate, System};

/// What a Riot program is to the user. All of them are closed before a swap,
/// because each can hold files in the session folder.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Role {
    /// A window the user would notice closing.
    Client,
    /// A game, by the name to ask about before closing it.
    Game(&'static str),
    /// Starters and crash handlers; nobody would miss them.
    Helper,
}

/// Only names no other vendor uses. TFT and VALORANT also bring along an
/// `EpicWebHelper.exe` and TFT a `crashpad_handler.exe`, but so do other
/// programs, so those must never be closed by name.
const PROCS: &[(&str, Role)] = &[
    ("RiotClientServices.exe", Role::Client),
    ("Riot Client.exe", Role::Client),
    ("RiotClientUx.exe", Role::Client),
    ("RiotClientUxRender.exe", Role::Client),
    ("RiotClientCrashHandler.exe", Role::Helper),
    ("LeagueClient.exe", Role::Client),
    ("LeagueClientUx.exe", Role::Client),
    ("LeagueClientUxRender.exe", Role::Client),
    ("LeagueCrashHandler.exe", Role::Helper),
    ("LeagueCrashHandler64.exe", Role::Helper),
    ("League of Legends.exe", Role::Game("League of Legends")),
    ("VALORANT.exe", Role::Helper),
    ("VALORANT-Win64-Shipping.exe", Role::Game("VALORANT")),
    ("TFTClient.exe", Role::Helper),
    (
        "TFTClient-Win64-Shipping.exe",
        Role::Game("Teamfight Tactics"),
    ),
];

fn role(name: &OsStr) -> Option<Role> {
    PROCS
        .iter()
        .find(|(exe, _)| name.eq_ignore_ascii_case(exe))
        .map(|(_, role)| *role)
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Game {
    League,
    Valorant,
    Tft,
}

impl Game {
    const ALL: [Game; 3] = [Game::League, Game::Valorant, Game::Tft];

    /// Riot's product id. Never stored: saved files keep the names above.
    pub fn product(self) -> &'static str {
        match self {
            Game::League => "league_of_legends",
            Game::Valorant => "valorant",
            Game::Tft => "teamfighttactics",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Game::League => "League of Legends",
            Game::Valorant => "VALORANT",
            Game::Tft => "Teamfight Tactics",
        }
    }

    /// The program directly in the game's install folder.
    fn exe(self) -> &'static str {
        match self {
            Game::League => "LeagueClient.exe",
            Game::Valorant => "VALORANT.exe",
            Game::Tft => "TFTClient.exe",
        }
    }
}

/// Riot's machine-wide folder, with its list of installs.
fn riot_program_data() -> PathBuf {
    PathBuf::from(std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".into()))
        .join("Riot Games")
}

fn installs(dir: &Path) -> Option<serde_json::Value> {
    let text = fs::read_to_string(dir.join("RiotClientInstalls.json")).ok()?;
    serde_json::from_str(&text).ok()
}

/// Games that certainly can't be started because they aren't on this PC.
pub fn not_installed() -> Vec<Game> {
    let dir = riot_program_data();
    let installs = installs(&dir);
    Game::ALL
        .into_iter()
        .filter(|g| !maybe_installed(&dir, installs.as_ref(), *g))
        .collect()
}

/// False only when both of Riot's records were readable and neither leads to
/// the game's program: a wrong "not installed" would lock someone out of their
/// game, a wrong "installed" only means the Riot Client says so instead.
fn maybe_installed(dir: &Path, installs: Option<&serde_json::Value>, game: Game) -> bool {
    let has_exe = |folder: &str| Path::new(folder).join(game.exe()).is_file();
    let id = format!("{}.live", game.product());
    let settings = dir
        .join("Metadata")
        .join(&id)
        .join(format!("{id}.product_settings.yaml"));
    match fs::read_to_string(settings) {
        Ok(text) => match find_value(&text, "product_install_full_path:") {
            Some(folder) if !has_exe(folder) => {}
            _ => return true,
        },
        // The folder alone also exists for games that were never installed.
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(_) => return true,
    }
    match installs
        .and_then(|v| v.get("associated_client"))
        .and_then(|v| v.as_object())
    {
        Some(folders) => folders.keys().any(|f| has_exe(f)),
        None => true,
    }
}

pub fn client_path() -> Option<PathBuf> {
    if let Some(json) = installs(&riot_program_data()) {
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

/// Which of Riot's programs are open right now.
#[derive(Debug, Default, PartialEq)]
pub struct Running {
    /// Anything of Riot's, including leftover crash handlers.
    pub any: bool,
    /// A Riot or League client the user would notice closing.
    pub client: bool,
    /// Display names of every running game.
    pub games: Vec<&'static str>,
}

pub fn running() -> Running {
    processes().map_or_else(
        |_| Running::default(),
        |s| summarize(s.processes().values().map(|p| p.name())),
    )
}

fn summarize<'a>(names: impl Iterator<Item = &'a OsStr>) -> Running {
    let mut r = Running::default();
    for role in names.filter_map(role) {
        r.any = true;
        match role {
            Role::Client => r.client = true,
            Role::Game(name) if !r.games.contains(&name) => r.games.push(name),
            _ => {}
        }
    }
    r.games.sort_unstable();
    r
}

/// "A", "A and B" or "A, B and C".
fn list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The error for programs that are still open after being closed.
fn still_open<'a>(names: impl Iterator<Item = &'a OsStr>) -> String {
    let mut left: Vec<String> = names
        .map(|n| match role(n) {
            Some(Role::Game(game)) => game.to_string(),
            _ => n.to_string_lossy().into_owned(),
        })
        .collect();
    left.sort_unstable();
    left.dedup();
    format!(
        "{} didn't close within 15 seconds. Close {} manually and try again.",
        list(&left),
        if left.len() == 1 { "it" } else { "them" }
    )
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
    if !summarize(processes()?.processes().values().map(|p| p.name())).any {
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

    // Looked up again on every round: a starter can still open its game while
    // the rest is closing.
    let mut killed = HashSet::new();
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let sys = processes()?;
        let left: Vec<_> = sys
            .processes()
            .values()
            .filter(|p| role(p.name()).is_some())
            .collect();
        if left.is_empty() {
            break;
        }
        if Instant::now() > deadline {
            return Err(still_open(left.iter().map(|p| p.name())));
        }
        for p in left {
            if killed.insert(p.pid()) {
                p.kill();
            }
        }
        thread::sleep(Duration::from_millis(300));
    }
    // Handles can outlive the process by a moment.
    thread::sleep(Duration::from_millis(700));
    log::info!(
        "Riot closed after {} ms ({} process(es) force-closed)",
        started.elapsed().as_millis(),
        killed.len()
    );
    Ok(())
}

/// What launch tracking saw, reported through `launch`'s callback.
#[derive(Debug, PartialEq)]
pub enum LaunchStatus {
    /// The client reports a signed-in session; `puuid` is who, when it could tell.
    SignedIn {
        puuid: Option<String>,
    },
    GameStarting,
    /// The game isn't up to date. Riot's client takes the update from here;
    /// Switcher only starts games that are ready.
    NeedsUpdate,
    /// The player has to do something in the Riot Client first, such as
    /// accepting new terms.
    NeedsPlayer,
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
/// `--launch-product` alone isn't enough: the client only opens the game's page
/// with it. So we also wait for the client's local API to report a signed-in
/// session and ask it to start the game from there.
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
    use super::{LaunchStatus, Report, StillCurrent, launch_request::*};
    use crate::redact;
    use base64::{Engine, engine::general_purpose::STANDARD};
    use serde_json::Value;
    use std::{
        path::PathBuf,
        thread,
        time::{Duration, Instant},
    };
    use ureq::{Agent, tls::TlsConfig};

    pub(super) struct Api {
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
            Some(Api::new(parts.get(2)?, parts.get(3)?))
        }

        pub(super) fn new(port: &str, password: &str) -> Api {
            let agent: Agent = Agent::config_builder()
                // The client serves a self-signed certificate on localhost.
                .tls_config(TlsConfig::builder().disable_verification(true).build())
                .timeout_global(Some(Duration::from_secs(5)))
                .http_status_as_error(false)
                .build()
                .into();
            Api {
                agent,
                base: format!("https://127.0.0.1:{port}"),
                auth: format!("Basic {}", STANDARD.encode(format!("riot:{password}"))),
            }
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

        /// Asks the client to start a game. It usually answers only once the
        /// game is up, which takes up to 18 s, hence the long limit.
        pub(super) fn start_game(&self, product: &str) -> Answer {
            let sent = self
                .agent
                .post(format!(
                    "{}/product-launcher/v1/products/{product}/patchlines/live",
                    self.base
                ))
                .header("Authorization", &self.auth)
                .config()
                .timeout_global(Some(Duration::from_secs(60)))
                .build()
                .send_empty();
            let mut res = match sent {
                Ok(res) => res,
                Err(e) => return no_answer(&e),
            };
            let status = res.status().as_u16();
            let header = res
                .headers()
                .get("x-riot-error-code")
                .and_then(|v| v.to_str().ok())
                .map(str::to_string);
            let error = header
                .or_else(|| error_in(&res.body_mut().read_to_string().ok()?))
                .filter(|name| is_error_name(name));
            // Only these two: an answer can hold tokens.
            log::info!(
                "Launch request for {product} answered {status} ({})",
                error.as_deref().unwrap_or("no error name")
            );
            Answer::Status(status)
        }

        fn signed_in(&self) -> bool {
            self.get("/rso-auth/v1/authorization")
                .is_some_and(|(s, _)| s == 200)
        }

        /// The game (or the League client) is already starting or running.
        fn game_session(&self, product: &str) -> bool {
            self.get("/product-session/v1/external-sessions")
                .is_some_and(|(s, b)| s == 200 && has_session(&b, product))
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
        let mut request = Request::default();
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
            // Give `--launch-product` a moment in case it starts the game on its
            // own. It doesn't at the moment, but Riot can change that remotely.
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
            if !request.may_send() || !current() {
                continue;
            }
            if let Some(status) = request.answered(api.start_game(product)) {
                log::info!("Launch settled after {} ms", started.elapsed().as_millis());
                send(status);
                return;
            }
        }
        // An unanswered request can use up the rest of the time on its own.
        if let Some(p) = product
            && Api::connect().is_some_and(|a| a.game_session(p))
        {
            log::info!("Game session found at the last look");
            send(LaunchStatus::GameStarting);
            return;
        }
        log::info!("Launch tracking timed out after 120 s");
        send(LaunchStatus::TimedOut);
    }

    /// Only running out of time means the client may be starting the game. Every
    /// other failure is a client that isn't there or went away, for instance
    /// because it restarts itself.
    pub(super) fn no_answer(e: &ureq::Error) -> Answer {
        match e {
            ureq::Error::Timeout(_) => Answer::Silent,
            _ => Answer::Lost,
        }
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

/// Decides what the client's answers to a launch request mean. Kept apart from
/// the requests themselves so it can be tested without a Riot Client.
mod launch_request {
    use super::LaunchStatus;
    use serde_json::Value;

    pub enum Answer {
        Status(u16),
        /// Sent, but no answer came in time. The client may well be starting the
        /// game.
        Silent,
        /// The client wasn't listening or dropped the connection. Asking again is
        /// safe: a game that is starting after all answers 423.
        Lost,
    }

    /// Answers that are neither a yes nor a clear reason before we call it
    /// refused. A client that is still settling after sign-in can refuse once or
    /// twice.
    const REFUSALS: u32 = 5;

    #[derive(Default)]
    pub struct Request {
        refusals: u32,
        silent: bool,
    }

    impl Request {
        /// Never twice after a request that may have worked: a second one makes
        /// the client pull a running game to the front.
        pub fn may_send(&self) -> bool {
            !self.silent
        }

        /// The outcome to report, or `None` to keep watching.
        pub fn answered(&mut self, answer: Answer) -> Option<LaunchStatus> {
            match answer {
                // 423: already starting or running.
                Answer::Status(200..=299 | 423) => Some(LaunchStatus::GameStarting),
                Answer::Status(424) => Some(LaunchStatus::NeedsUpdate),
                // Compatibility mode, age, terms, account link, region, Riot ID. The
                // codes around these (launching switched off by Riot, unsupported
                // PC) are nothing the player can settle.
                Answer::Status(422 | 463..=467) => Some(LaunchStatus::NeedsPlayer),
                Answer::Status(s) => {
                    self.refusals += 1;
                    (self.refusals >= REFUSALS).then_some(LaunchStatus::LaunchRefused(s))
                }
                Answer::Silent => {
                    log::info!("Launch request got no answer, watching for the game instead");
                    self.silent = true;
                    None
                }
                Answer::Lost => None,
            }
        }
    }

    /// Whether `/product-session/v1/external-sessions` lists the live version of
    /// a game. A test client (PBE) shares the product id but isn't what we start.
    pub fn has_session(body: &str, product: &str) -> bool {
        let is = |session: &Value, key: &str, expected: &str| {
            session.get(key).and_then(Value::as_str) == Some(expected)
        };
        serde_json::from_str::<Value>(body)
            .ok()
            .and_then(|v| v.as_object().cloned())
            .is_some_and(|sessions| {
                sessions.values().any(|s| {
                    is(s, "productId", product)
                        && (s.get("patchlineId").is_none_or(Value::is_null)
                            || is(s, "patchlineId", "live"))
                })
            })
    }

    /// Riot's name for an error, from the body of an answer.
    pub fn error_in(body: &str) -> Option<String> {
        let v: Value = serde_json::from_str(body).ok()?;
        v.get("errorCode")?.as_str().map(str::to_string)
    }

    /// Error names are short words such as `already_launched`. Anything else
    /// stays out of the log.
    pub fn is_error_name(name: &str) -> bool {
        (1..=60).contains(&name.len())
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    }
}

#[cfg(test)]
mod tests {
    use super::launch_request::*;
    use super::local_api::{Api, no_answer, parse_entitlements, parse_userinfo};
    use super::*;

    fn summary(names: &[&str]) -> Running {
        summarize(names.iter().map(OsStr::new))
    }

    #[test]
    fn tells_clients_games_and_helpers_apart() {
        assert_eq!(summary(&["explorer.exe"]), Running::default());
        // Other vendors ship these too, so they must not count as Riot's.
        assert!(!summary(&["crashpad_handler.exe", "EpicWebHelper.exe"]).any);

        let helpers = summary(&["LeagueCrashHandler64.exe", "TFTClient.exe"]);
        assert!(helpers.any && !helpers.client && helpers.games.is_empty());

        let client = summary(&["riotclientservices.EXE"]);
        assert!(client.any && client.client && client.games.is_empty());

        let tft = summary(&["TFTClient.exe", "TFTClient-Win64-Shipping.exe"]);
        assert!(tft.any && !tft.client);
        assert_eq!(tft.games, ["Teamfight Tactics"]);
    }

    #[test]
    fn names_every_running_game_once() {
        let r = summary(&[
            "VALORANT-Win64-Shipping.exe",
            "TFTClient-Win64-Shipping.exe",
            "TFTClient-Win64-Shipping.exe",
            "RiotClientServices.exe",
        ]);
        assert_eq!(r.games, ["Teamfight Tactics", "VALORANT"]);
    }

    #[test]
    fn games_match_their_running_names() {
        for game in Game::ALL {
            assert!(
                PROCS
                    .iter()
                    .any(|(_, role)| *role == Role::Game(game.name())),
                "{game:?} is never noticed while it runs"
            );
        }
    }

    #[test]
    fn says_what_did_not_close() {
        let left = |names: &[&str]| still_open(names.iter().map(OsStr::new));
        assert_eq!(
            left(&["TFTClient-Win64-Shipping.exe"]),
            "Teamfight Tactics didn't close within 15 seconds. Close it manually and try again."
        );
        assert_eq!(
            left(&[
                "VALORANT-Win64-Shipping.exe",
                "RiotClientServices.exe",
                "RiotClientServices.exe"
            ]),
            "RiotClientServices.exe and VALORANT didn't close within 15 seconds. Close them manually and try again."
        );
    }

    #[test]
    fn each_game_starts_its_own_product() {
        assert_eq!(
            Game::ALL.map(Game::product),
            ["league_of_legends", "valorant", "teamfighttactics"]
        );
    }

    fn answer(status: u16) -> Option<LaunchStatus> {
        Request::default().answered(Answer::Status(status))
    }

    #[test]
    fn launch_answers_with_a_clear_meaning_settle_at_once() {
        for s in [200, 204, 423] {
            assert_eq!(answer(s), Some(LaunchStatus::GameStarting), "{s}");
        }
        assert_eq!(answer(424), Some(LaunchStatus::NeedsUpdate));
        for s in [422, 463, 467] {
            assert_eq!(answer(s), Some(LaunchStatus::NeedsPlayer), "{s}");
        }
    }

    #[test]
    fn other_answers_are_refused_after_a_few_tries() {
        for s in [404, 409, 425, 460, 462, 468, 500, 520] {
            let mut r = Request::default();
            for _ in 0..4 {
                assert_eq!(r.answered(Answer::Status(s)), None, "{s}");
                assert!(r.may_send());
            }
            assert_eq!(
                r.answered(Answer::Status(s)),
                Some(LaunchStatus::LaunchRefused(s))
            );
        }
        // A client that was only busy still starts the game.
        let mut r = Request::default();
        assert_eq!(r.answered(Answer::Status(409)), None);
        assert_eq!(
            r.answered(Answer::Status(200)),
            Some(LaunchStatus::GameStarting)
        );
    }

    #[test]
    fn never_asks_again_after_an_unanswered_request() {
        let mut r = Request::default();
        assert_eq!(r.answered(Answer::Lost), None);
        assert!(r.may_send(), "a client that went away can be asked again");
        assert_eq!(r.answered(Answer::Silent), None);
        assert!(!r.may_send());
    }

    #[test]
    fn only_a_timeout_counts_as_unanswered() {
        assert!(matches!(
            no_answer(&ureq::Error::Timeout(ureq::Timeout::Global)),
            Answer::Silent
        ));
        for kind in [
            io::ErrorKind::ConnectionRefused,
            io::ErrorKind::ConnectionReset,
            io::ErrorKind::UnexpectedEof,
        ] {
            assert!(matches!(
                no_answer(&ureq::Error::Io(kind.into())),
                Answer::Lost
            ));
        }
    }

    #[test]
    fn a_closed_client_can_be_asked_again() {
        // A port that was free a moment ago, with nobody listening.
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .unwrap()
            .port();
        let answer = Api::new(&port.to_string(), "x").start_game("valorant");
        assert!(matches!(answer, Answer::Lost));
    }

    #[test]
    fn finds_only_the_live_session_of_the_same_game() {
        let one = |product: &str, patchline: &str| {
            format!(
                r#"{{"host_app":{{"productId":"riot_client","patchlineId":""}},"x":{{"productId":"{product}","patchlineId":{patchline},"phase":"Idle"}}}}"#
            )
        };
        let tft = "teamfighttactics";
        assert!(has_session(&one(tft, r#""live""#), tft));
        assert!(has_session(&one(tft, "null"), tft));
        assert!(has_session(
            r#"{"x":{"productId":"teamfighttactics"}}"#,
            tft
        ));
        assert!(!has_session(&one(tft, r#""pbe""#), tft));
        assert!(!has_session(&one("league_of_legends", r#""live""#), tft));
        for bad in ["", "{}", "[]", "not json", r#"{"x":null}"#] {
            assert!(!has_session(bad, tft), "{bad}");
        }
    }

    #[test]
    fn only_error_names_reach_the_log() {
        let body = r#"{"errorCode":"already_launched","httpStatus":423,"message":"secret"}"#;
        assert_eq!(error_in(body).as_deref(), Some("already_launched"));
        assert_eq!(error_in("{}"), None);
        assert_eq!(error_in("<html>"), None);
        assert!(is_error_name("launch_failed_product_not_up_to_date"));
        for bad in ["", "eyJhbGciOi.J9", "a b", &"a".repeat(61)] {
            assert!(!is_error_name(bad), "{bad}");
        }
    }

    #[test]
    fn a_game_is_missing_only_when_both_records_say_so() {
        let root =
            std::env::temp_dir().join(format!("riot-switcher-installs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let meta = root.join("Metadata").join("teamfighttactics.live");
        let settings = meta.join("teamfighttactics.live.product_settings.yaml");
        let game = root.join("TFT").join("Live");
        fs::create_dir_all(&meta).unwrap();
        fs::create_dir_all(&game).unwrap();
        let path = |p: &Path| p.to_string_lossy().replace('\\', "/");
        let list = |folder: &str| serde_json::json!({ "associated_client": { folder: "x" } });
        let empty = serde_json::json!({ "associated_client": {} });
        let found =
            |installs: Option<&serde_json::Value>| maybe_installed(&root, installs, Game::Tft);

        // A metadata folder without settings: never installed.
        assert!(!found(Some(&empty)));
        // The second record can't be read, so there's no telling.
        assert!(found(None));
        assert!(found(Some(&serde_json::json!({}))));

        // Settings that lead nowhere, then to the game.
        fs::write(
            &settings,
            format!("product_install_full_path: \"{}\"\n", path(&game)),
        )
        .unwrap();
        assert!(!found(Some(&empty)));
        fs::write(game.join("TFTClient.exe"), "").unwrap();
        assert!(found(Some(&empty)));
        assert!(!maybe_installed(&root, Some(&empty), Game::Valorant));

        // Settings without a folder say nothing either way.
        fs::write(&settings, "locale: en_US\n").unwrap();
        assert!(found(Some(&empty)));

        // Riot's install list alone is enough.
        fs::remove_file(&settings).unwrap();
        assert!(found(Some(&list(&format!("{}/", path(&game))))));
        assert!(!found(Some(&list(&path(&root)))));
        fs::remove_dir_all(&root).unwrap();
    }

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
