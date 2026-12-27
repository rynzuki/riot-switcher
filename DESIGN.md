# Design

Source of truth: `riot-launcher.pen`, page **Redesign** (the old screens on Page 1 are kept as reference). Direction: the category standard at Raycast-level craft. A dark Windows utility with one obvious action, where every switch states exactly what it will do.

## Color (dark only)

| Token | Value | Role |
|---|---|---|
| `bg` | `#101012` | Content area, inputs |
| `side` | `#141416` | Sidebar, title bar, action bar (second neutral layer) |
| `raised` | `#1A1A1D` | Rows, dialogs, secondary buttons |
| `hover` | `#232327` | Selected/hover row, chips, tracks |
| `border` / `border-strong` | `#26262A` / `#34343A` | Hairlines / control and dialog borders |
| `text` / `text-2` / `text-3` | `#F2F2F3` / `#A6A6AD` / `#8A8A92` | Primary / secondary / tertiary. All clear 4.5:1 on their grounds |
| `accent` | `#D13F44` | Only for the primary action, the selected game (border + radio), toggles and progress. White text on it is 4.7:1 |
| `accent-text` | `#FF7A7E` | Accent as text or icon on dark (spinners, app icon) |
| `ok` / `warn` | `#3DD68C` / `#F5B544` | Signed in, up to date / session expired, switch blocked |

Account avatars use a tinted circle (hue at ~15% alpha) with initials in the hue: teal, blue, amber or pink. Game icon squares use the same treatment: LoL gold, VALORANT red, TFT teal. No purple, no gradients, no glows.

## Type

Onest (Google Fonts, self-host via `@fontsource-variable/onest`), replacing Inter. Cascadia Mono (ships with Windows) is used only for file paths and version numbers.
Scale: 12 (metadata, minimum), 13 (helper text), 14 (body, controls), 16 (section heading), 18 (dialog title), 24 (account name), 26 (first-run title). Weights 400/500/600.

## Shape and depth

Radius: 6 (buttons, inputs), 8 (sidebar rows, icon squares), 10 (rows, groups, alerts), 12 (dialogs, window). Only dialogs have a shadow: `0 16px 48px #00000099` over a `#000000A6` scrim.

## Components

- **Filter field** (40px, 8px radius, hairline border, no shadow): search icon centred over the avatar column, text starting at the name column, a quiet `/` key hint aligned with the row status.
- **Account row** (48px): avatar, label and Riot ID, trailing status (dot and text). Selected uses a `hover` fill, never a side stripe.
- **Game option** (60px row, stacked list): icon square, name and modes, radio. Selected uses a 1.5px accent border and a filled radio, with no fill tint. A game that isn't installed swaps its modes for a neutral dot and "Not installed"; the row stays selectable and isn't dimmed.
- **Action bar** (80px footer, `side` layer): the route "From → To · Game" on one line (a second line, with a warning dot, only when the switch is blocked: session expired, no Riot Client, or a game that isn't installed), "Riot Client only" (secondary), and "Switch & play" (primary) with an Enter hint. While switching it becomes a progress panel: title, "Step n of 4", a 4px track and four step chips (done / current / to do).
- **Buttons**: primary (accent), secondary (raised + strong border), ghost. 36px tall, 16px lucide icons.
- **Dialog**: title, description, content, and right-aligned footer buttons in the order ghost, secondary, primary.
- **Settings**: one bordered group with divided rows, not a stack of cards.
- **Alerts**: full border plus a 6% tint of the state color, with a leading icon and a recovery action.

## Rules

- Accent never decorates: version chips, update cards and step rows stay neutral.
- When the app is busy, everything except the progress dims to 60%.
- Copy names the exact effect of an action. Passwords are never mentioned as stored.
