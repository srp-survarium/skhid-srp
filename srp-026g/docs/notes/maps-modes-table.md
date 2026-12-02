# Maps and modes: one source

The owner, 2026-12-02 ("let's", of an audit of every place maps and modes were listed by hand): a new
map or mode is a data change only. What the lobby, the hud, the server and the site show of a map or a
mode is read from one table each, which the game data is made from; nothing lists them in code.

## The rules

- **What a match is** stays the game data's own: `maps_dict` and each `gameplay/game_modes/` config
  (its mode, level, weather, project, loading picture, icon). srp derives its maps from them
  (`survarium::v026g::maps`); a new config is played as soon as the data has it.
- **What the menus show of it** is a table of `scripts/content-edit` that the content patch writes
  into `gameplay/srp/` (a list table: `content_edit.py` STATS with `list`, each row an entry of the
  config). The movies are built with the same file (`movie.json` `data`: the class's `KEYS` is the
  table's first column in its order, each other column an object by it), so the movie and the data a
  release ships cannot part. srp reads the game data's and stops at start when something it can send
  has no row (`srp-check-game-data` runs the same at a release). The site reads the file.
- A table never names a code path: a column is a value (a dictionary key, a colour, a bitmap class).
  What a mode *does* (its rules, a twist's arms, the hud's notices) is code, and a new one is a code
  change; listing it is not.

## Modes: `lobby-modes.tsv`

A row per number srp tells the lobby (a plain mode's is its configs' `mode.mode`; Blackout's 6 and a
twist's are srp's), in the create window's and the stats' order: `name` (its dictionary key), `art`
(the bitmap class of an icon frame the original movie lacks), `plays` (a twist's base mode), `colour`
(the vote card's tag), `icon` (its loading-screen frame, `ui.icon`; a plain mode's is its configs').
Written into `gameplay/srp/lobby_modes.options`.

| reader | what it takes |
| --- | --- |
| lobby `RoomsText.modeName`, `RoomsLook.modeColour` | name, colour |
| lobby `RoomsCreate.poolModes` | the order (a pool mode without a row after the rest: still toggled) |
| lobby `SrvGameModeIcons` | art by icon frame; a twist's icon over its base mode's |
| lobby Player vs Bots (`MatchMakingSettings`) | each mode by its own name (was the game's "battery charge" for every mode but TDM and FFA) |
| srp (`lobby_modes`) | each mode it can send has a row (start); the stats' order (`web-server` `mode_rank`) |
| site (`released-game/game_maps.py`) | the modes a playable config may be (the rows without `plays`) |

A new mode: its configs (or a twist's code), its dictionary key in the twelve languages, its row. A
new icon: its bitmap (`flash/lobby_menu/bitmaps/<class>.png` and its class) and the row's `art`.

Stays in code, and why:

- `GameMode` / `RuleMode` / `LobbyMode` (srp) and `constants/GameMode.as`: what each mode does.
- The hud's mode notices (`ModeIntroText`, `ModeNotice`): srp's `ModeNotice`, exe patch and hud
  timing per notice are behaviour; a mode without a notice needs nothing there.
- The site's own words for the stats (`launcher::lobby_mode_name`): the owner's rule that the stats
  never hang on the game data (2026-11-26); a test holds them to the dictionaries' texts of the
  table's keys.

## The build's type allowlist

`release/build_content.py` `TYPE_ALLOWLIST` names a project with its mode as a pattern
(`projects/v021d_level_01/day_*/client_project`): a mode's copy of a map's project (Free for All's
`_8`, Artifact Hunt's `_ah`, a new mode's) takes its source's allowance without a row of its own.
