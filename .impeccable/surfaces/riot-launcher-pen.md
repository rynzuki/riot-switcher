---
version: 1
slug: "riot-launcher-pen"
primary_target: "riot-launcher.pen"
related_targets: []
---

# Surface: Riot Switcher desktop app (all screens in riot-launcher.pen)

Mode: Operate. Audience: multi-account Riot players on Windows, switching right before queueing. Job: pick account and game, switch, play. Constraints: dark only, 1120x720 window, no password claims, not Riot-branded.

## Direction contract

- THESIS: A Raycast-grade dark utility: one obvious action, every switch states exactly what it will do. Refuses the generic shadcn template (glow tiles, pill badges, purple, Inter, grey-on-grey).
- OWN-WORLD: Graphite neutrals in two layers (content #101012, sidebar #141416, raised #1A1A1D), hairline borders #26262A, one signal red #D13F44 only for the primary action, selection and toggles; Onest at a 12/13/14/16/20/24 scale; flat game rows with a tinted icon square per game.
- STORY: See who is signed in, pick an account, pick a game, read the switch summary, press Switch & play (or Enter), watch four steps complete.
- FIRST VIEWPORT: Title bar; 272px sidebar of account rows with status; main column with account header, game picker, remember toggle; a full-width action footer carrying the switch summary, Riot Client only, and the primary button with its Enter key hint.
- FORM: canon (category standard), seed:7720c080afa19631, canon chosen on decision page.
- FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
