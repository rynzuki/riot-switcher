# LinkedIn post

Attach `linkedin.png` (1200×627) or `../media/switching.png`. Put the repo link in the first comment if you want
LinkedIn to show the post to more people; links in the body get less reach.

---

I built a small Windows app that solved an annoyance I had every day: switching between Riot Games accounts.

If you play League of Legends or VALORANT on more than one account, switching means signing out, typing a password,
waiting for the launcher, and clicking through to the game. Riot Switcher makes it one click: pick the account, pick
the game, press Enter.

It never stores a password. It keeps each account's own "Stay signed in" session on your PC and swaps the right one in
while the launcher is closed.

The parts I enjoyed engineering:

🔒 Crash-safe file swaps. The session folder is copied and checked, then put in place with atomic renames. If anything
fails, including a file locked by another process, the old one goes back untouched.

🪪 No network calls for identity. The signed-in account is read by decoding a JWT the launcher already keeps on disk.

🎯 Launching straight into the game. The launcher's own flag fires too early after a swap, so the app talks to its local
API, waits until the sign-in completes, and starts the game from there.

🚀 One-command releases. A tag push builds the installer in GitHub Actions, signs it, and installed copies update
themselves, with release notes generated from the commit history.

Built with Rust, Tauri 2 and Svelte 5. Open source under GPL-3.0, so it stays free.

Code and download: https://github.com/rynzuki/riot-switcher

#Rust #Tauri #Svelte #OpenSource #SideProject #DesktopApps

---

## Shorter version

Shipped a side project: Riot Switcher, a Windows app that switches between Riot Games accounts and launches League,
VALORANT or TFT in one click, without ever storing a password.

Under the hood: Rust + Tauri 2 + Svelte 5, crash-safe atomic file swaps, the launcher's local API for direct game
launch, and signed auto-updates shipped from a single git tag.

https://github.com/rynzuki/riot-switcher

#Rust #Tauri #OpenSource
