# Riot Switcher

A small Windows app that switches between Riot accounts and launches League of Legends, VALORANT or TFT directly.

It never stores passwords. Each account's Riot Client "Stay signed in" session is saved, and switching swaps the
saved session in while the Riot Client is closed.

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

## Release

```sh
pnpm release 0.2.0
```

This sets the version in `package.json`, `tauri.conf.json` and `Cargo.toml`, commits, tags `v0.2.0` and pushes. The
`Release` workflow then builds the installer, signs the update with the `TAURI_SIGNING_PRIVATE_KEY` secret and publishes
it with a `latest.json`, which installed copies check for updates.

The signing key lives outside the repo in `~/.tauri/riot-switcher.key` (password in `riot-switcher.key.password`).
Back both up: without them, installed copies can't accept new updates.
