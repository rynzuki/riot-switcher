<p align="center">
  <img src="docs/media/banner.png" alt="Riot Switcher: one click from account to in-game" width="100%">
</p>

<p align="center">
  <a href="https://github.com/rynzuki/riot-switcher/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/rynzuki/riot-switcher?style=flat-square&color=D13F44&label=release"></a>
  <a href="https://github.com/rynzuki/riot-switcher/actions/workflows/test.yml?query=branch%3Amain"><img alt="Tests" src="https://img.shields.io/github/actions/workflow/status/rynzuki/riot-switcher/test.yml?branch=main&style=flat-square&label=tests"></a>
  <a href="https://github.com/rynzuki/riot-switcher/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/rynzuki/riot-switcher/total?style=flat-square&color=26262A"></a>
  <img alt="Windows" src="https://img.shields.io/badge/platform-Windows-26262A?style=flat-square">
  <img alt="Rust + Tauri 2 + Svelte 5" src="https://img.shields.io/badge/Rust%20·%20Tauri%202%20·%20Svelte%205-26262A?style=flat-square">
  <a href="LICENSE"><img alt="GPL-3.0 license" src="https://img.shields.io/badge/license-GPL--3.0-26262A?style=flat-square"></a>
</p>

<p align="center">
  <b>Switch between Riot accounts and launch League of Legends, VALORANT or TFT in one click.</b><br>
  No passwords stored. No Riot Client home-screen detour.
</p>

<p align="center">
  <a href="https://github.com/rynzuki/riot-switcher/releases/latest"><b>Download for Windows</b></a>
  ·
  <a href="#how-it-works">How it works</a>
  ·
  <a href="#engineering-notes">Engineering notes</a>
</p>

---

If you play on more than one Riot account (a main, an alt, a region or duo account), switching means signing out,
typing a password, waiting for the Riot Client, then clicking through to the game. Riot Switcher turns that into one
click: pick the account, pick the game, press <kbd>Enter</kbd>.

<p align="center">
  <img src="docs/media/switch.png" alt="Riot Switcher: Alt selected, VALORANT chosen, the action bar shows 'Main → Alt · VALORANT'" width="88%">
</p>

## Features

- **One-click switch & play.** Closes the Riot Client, saves the current account's session, signs in as the target
  and starts the game, skipping the Riot Client home screen.
- **No passwords, ever.** Switcher only keeps each account's own Riot Client "Stay signed in" session, on your PC.
- **Says what it will do before it does it.** The action bar spells out the route ("Main → Alt · VALORANT") and every
  step, and a switch shows live progress.
- **Remembers a game per account.** Your VALORANT account opens VALORANT, your League account opens League.
- **Safe around running games.** Asks before closing a game that's still running, and offers to save an unsaved
  signed-in account before switching away from it.
- **Notices expired sessions.** If Riot signs an account out, Switcher flags it and asks you to sign in once more.
- **Updates itself.** Signed updates from GitHub Releases, with a what's-new dialog.

<p align="center">
  <img src="docs/media/switching.png" alt="A switch in progress: step 3 of 4, signing in as Alt" width="88%">
</p>

## How it works

The Riot Client keeps a signed-in session in `%LOCALAPPDATA%\Riot Games\Riot Client\Data` when you tick
"Stay signed in". Switcher keeps one copy of that folder per account and swaps the right one in while the client is
closed.

```mermaid
sequenceDiagram
    autonumber
    participant U as You
    participant S as Switcher
    participant R as Riot Client
    U->>S: Switch & play (Alt, VALORANT)
    S->>R: Close every Riot process, wait for file handles to be released
    S->>S: Save Main's session folder
    S->>S: Atomically swap in Alt's session folder
    S->>R: Start RiotClientServices --launch-product=valorant
    S->>R: Poll the local API until signed in, then launch the game
    R-->>U: VALORANT starts as Alt
```

## Engineering notes

A few things that were more interesting than they look:

- **Crash-safe folder swaps.** The session folder is never half-written. The new session is copied next to the target
  and checked, then put in place with two renames, which are atomic on one volume and fail while another process holds
  a file. Any error puts the old folder back, and an interrupted swap is repaired on the next start
  ([`fsx.rs`](src-tauri/src/fsx.rs), with tests for locked files and interrupted swaps).
- **Identity without the network.** The signed-in Riot ID is read by decoding the payload of the `id_token` JWT in the
  client's session file. Nothing is verified or sent anywhere ([`session.rs`](src-tauri/src/session.rs)).
- **Launching straight into the game.** `--launch-product` alone isn't enough after a swap: the client reads it before
  it has finished signing in and only shows the game's page. Switcher finds the client's local HTTPS API through its
  lockfile, waits until it reports a signed-in session, and asks it to start the game unless it already has
  ([`riot.rs`](src-tauri/src/riot.rs)).
- **Expired-session detection.** After a switch a background watcher checks the session file for 90 seconds. If the
  client throws it away, the account is flagged and the UI asks for a fresh sign-in. A generation counter stops stale
  watchers from misfiring after the next switch ([`commands.rs`](src-tauri/src/commands.rs)).
- **Signed releases from a tag.** `pnpm release 0.3.0` bumps three manifests, tags and pushes. GitHub Actions builds
  the NSIS installer, signs the update and publishes `latest.json`. Commit subjects since the previous tag become the
  notes in the in-app update dialog.

### Stack

| Layer | Tech |
|---|---|
| Desktop shell | [Tauri 2](https://tauri.app) (Rust), NSIS per-user installer, signed auto-updater |
| Backend | Rust: `sysinfo` for processes, `ureq` for the Riot Client's local API |
| UI | SvelteKit + Svelte 5 runes, Tailwind CSS 4, shadcn-svelte / bits-ui, Lucide icons |
| CI/CD | GitHub Actions + `tauri-action`, release notes from git history |

## Install

Download `Riot Switcher_x.y.z_x64-setup.exe` from the [latest release](https://github.com/rynzuki/riot-switcher/releases/latest).
It installs for the current user (no admin needed) and updates itself: when a new release is out, Switcher offers to
install it on start. You can also check in Settings.

Windows SmartScreen may warn on first install because the installer isn't code-signed. Click "More info", then "Run anyway".

## Develop

Needs Node 26 (via fnm, see `.node-version`), pnpm, Rust and the Tauri prerequisites.

```sh
pnpm install
pnpm tauri dev
```

Rust tests: `cargo test --manifest-path src-tauri/Cargo.toml`.

## Release

```sh
pnpm release 0.2.0
```

This sets the version in `package.json`, `tauri.conf.json` and `Cargo.toml`, commits, tags `v0.2.0` and pushes. The
`Release` workflow then builds the installer, signs the update with the `TAURI_SIGNING_PRIVATE_KEY` secret and publishes
it with a `latest.json`, which installed copies check for updates.

The signing key lives outside the repo in `~/.tauri/riot-switcher.key` (password in `riot-switcher.key.password`).
Back both up: without them, installed copies can't accept new updates.

## Disclaimer

Riot Switcher isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone
officially involved in producing or managing Riot Games properties. Riot Games and all associated properties are
trademarks or registered trademarks of Riot Games, Inc.

Riot Switcher is an unofficial tool that works with the Riot Client's saved sign-in. Saved sessions stay on your PC.
Don't use it to share accounts: Riot's Terms of Service forbid that. Use it at your own discretion.

## License

[GPL-3.0](LICENSE). You can use, change and share Riot Switcher freely. If you share a modified version, it has to stay open
source under the same license.
