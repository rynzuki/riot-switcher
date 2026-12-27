# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

(Tauri 2 desktop app for Windows; the UI is a SvelteKit web view in a fixed ~1120×720 window with a custom title bar.)

## Users

Players on Windows who own several Riot accounts (main, alts, region or duo accounts) and switch between them a few times a day, typically right before queueing, in a dim room at a gaming PC.

## Product Purpose

Switch between saved Riot accounts in one click and launch straight into League of Legends, VALORANT or Teamfight Tactics. Success means going from "I want to play on account X" to being in the game with no password typing and no Riot Client home-screen detour.

## Positioning

It never stores passwords. Each account's Riot Client "Stay signed in" session is saved on this PC, and switching swaps the saved session in while the Riot Client is closed.

## Operating Context

Used alongside the Riot Client and the games themselves. A switch closes the Riot Client (and asks before closing a running game), saves the outgoing account's session, swaps in the target session and starts the chosen game or only the Riot Client.

## Capabilities and Constraints

- Saved accounts: Riot ID, editable label, saved-at and last-used times, an optional remembered game, and an expired-session flag.
- Add account: signs in through the Riot Client with "Stay signed in", then saves the session.
- Switch & play, or switch to the Riot Client only; prompt to save an unsaved signed-in account before switching.
- Keyboard flow: type to filter accounts, ArrowUp/Down to move, Ctrl+1..9 to pick the nth visible account, Enter to play, Escape to clear.
- Launch outcome: after a switch the progress panel and toasts report signed in, game starting, needs an update, needs something from the player first, refused, wrong account (Riot signed in someone else) or not confirmed within 2 minutes.
- Switcher only starts games that are ready. It never waits for an update or starts a game afterwards; that belongs to the Riot Client and the player.
- A game that isn't installed says so on its row and blocks Play. "Riot Client only" still works.
- The Riot Client is asked to quit through its local API before anything is force-closed.
- Remove keeps an account in Recently removed for 7 days (Undo toast, Restore or Delete now in Settings); Delete permanently skips that.
- Interrupted switches are settled at the next start from the live state; a banner (Finish switch, Back to the previous account, Dismiss) appears only when the user has to choose.
- When another program holds a file in the session folder, errors name it.
- A second launch focuses the running window.
- Session expiry: the account must be signed in again.
- A compatibility warning appears only after repeated signs that a Riot Client update changed the session format.
- Auto-updates from GitHub releases: an update card, a what's-new dialog, an installing state and an update row in Settings.
- Settings include keeping the app open after launch, opening the profiles folder, Recently removed, and a Diagnostics row that copies a scrubbed local report to the clipboard. Nothing is uploaded.
- Games: `league`, `valorant`, `tft`. Each is its own Riot product; TFT left the League client on 4 November 2026.

## Brand Commitments

- Name: "Switcher". Riot's fan-project rules forbid its trademarks in the name, so "Riot" is used only to describe what it works with.
- Dark mode only (confirmed by user).
- Not affiliated with Riot Games; must not imitate Riot's own branding.

## Evidence on Hand

No testimonials, usage numbers or press. Don't invent any.

## Product Principles

1. One click from intent to in-game; the primary action is always obvious.
2. Say exactly what a switch will do before it does it (which session is saved, which account and game start).
3. Trust through honesty about sessions: never imply passwords are stored.
4. Get out of the way: it's a utility people open for seconds.

## Design Preference (confirmed 2026-12-11)

The user picked the category standard on purpose: a clean dark desktop utility executed at full craft, with Raycast as the quality bar. Convention is the commitment; no themed costume.
