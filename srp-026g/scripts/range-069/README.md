# The 0.69d shooting range

0.69d's shooting range (`projects/shooting_range/test/client_project`) as a 0.26g map of its own, the
place of the shooting range feature: the player alone on team 0, eight targets on team 1 that stand,
crouch and walk where 0.69d's practice bots did. The match server drives the targets; this folder
makes the map.

| what | value |
|---|---|
| `maps_dict` id | 251 (250 is Close Combat's Free for All) |
| level (`match_making_params.map_id`) | 21 |
| loading picture (`ui.loading_screen_id`) | 37 (`flash/lobby_menu/pictures/Level_shooting_range.jpg`) |
| project | `v069d_shooting_range/day_4`, `project_name` (the HUD's minimap key) `level_21` |
| mode config | `gameplay/game_modes/v069d_shooting_range_day_4.options`, Team Deathmatch |
| name | `st_level_21_name` (the twelve dictionaries) |
| pack | `range-069@2` (`port.json`, `build.sh`) |

## The files

- `port.json`: the converter's manifest (resource-porter `build-survarium-069d-map`), in the shape of
  the other 0.69d maps (Cologne's material templates and game materials, the donor's own probes,
  0.26g's textures where 0.69d kept the same image). The template is native Vostok's day project,
  which has the point light the range needs. Its `level` is `level_21`, not the donor's `shooting_range`: the
  converter writes it as the project's `project_name` (the HUD's minimap key) and numbers the scene's
  exposure marker by it (`mie_fog_base_height` 33000 + 21), which a name without a number refuses. The scene keeps the donor's nine respawn points (the
  converter puts each donor point on the template's), its target models, collision and its resupply
  zone; the converter leaves out 0.69d's anomalies and damage zones (one toxic zone stood 1.6 m from
  a target's point), artefacts and the patrol graphs.
- `build.sh`: the pack, from the 0.69d volumes and stock 0.26g with vostok-port of resource-porter's
  `v0.10b`, drawing shared textures from the earlier 0.69d packs (`--shared-pack`), then the
  donor's minimap and loading picture (`ui.py`) and the check that the edit list is made of
  `donor.json`. It prints the sha256 of `pack.json` for the pack's row of `release/content.tsv`.
- `built.py`: the pack's built project against the keys the game's patches read at its root. The
  converter adds every root key of its template that the donor lacks as an empty table; over the
  players' base (the local form's target) the template, Vostok's day, carries our `srp_lamps` and
  `srp_sound_environments`, so the range's project got both empty. The lamp patch refuses an
  `srp_lamps` without its version and rows with a panic: the game crashed while loading the range
  (2026-12-19). The sound zones' reader only leaves them off. The range has neither, so `build.sh`
  takes the empty ones out of the pack's project (`built.py strip`, a filled one is refused) and
  the project must carry no `srp_*` root key (`built.py check`; `test_built.py` in the
  `range-edits` check). An edit list cannot do it: `remove_key` refuses a key no file has, and the
  release form, over the stock db, never has them.
- `ui.py`: the HUD minimap (0.69d's frame, centre (-38, 4), half-extents 100 x 90 m, its height padded
  to 100 m for 0.26g's square frame; `Minimap.as`) and the loading picture; `flash/lobby_menu/map_tiles.py`
  makes its rooms tile.
- `donor.json`: the donor project's `server_objects` that the range needs: its nine respawn points (the
  keys read here) and its eight patrol graphs whole, every number as the donor's type.
- `make_edits.py` -> `content-edit/range-069-1.json` (after `artefact-keeper-1.json` in
  `release/content.tsv`):
  - the stations: six posts (a patrol vertex with an endless wait, two of them crouched) and two
    walking loops of four vertices; each station's team-1 point stands on it;
  - the six posts' points take the stock 0.8 m ally radius and priority 2, the two loop starts
    priority 1 and 0.8 m too: the game takes the free point of the highest priority first
    (`select_respawn_points`, `docs/notes/rules_and_score.md`), so a free post is always filled first;
  - each loop start has an ally zone over its loop's path (a collision_geometry box as the v0.11 ports'
    points have theirs, 1.5 m round the loop's vertices, 4 m high from the floor): the point is free
    only while no target is on the loop. Loop B's box is straight. Loop A's is turned along the loop
    (0.5847 rad about the up axis, the engine's rotation_y): a straight box would hold post v1 and its
    point, and loop A's start would never be free. Every other station's point and vertex is 1.8 m
    or more outside each box (3.2 m at the nearest);
  - `server_objects/patrol_graphs`: the donor's eight graphs as 0.69d has them (`guid`, `team_id`,
    `patrol_path_full_name`, `vertices` with `position` and `ignore_capturable_zone`, `edges` with
    `p0`, `p1`, `body_state`, `movement_type`, `selection_weight`, `max_distance`,
    `min_aim_time_in_ms`, `max_aim_time_in_ms`). The match server finds the range by them (the map
    whose data has stations). The game looks up the `server_objects` tables its rules read by name
    (`respawn_points`, `victory_items_containers`, `victory_item_spawners`); the live v0.11 ports
    carry two tables it never reads (`damage_zones`, `team_base_points`, both empty);
  - Keeper of the Artifacts' hidden anomaly, as `artefact-keeper-1.json` gives every other map (its
    `make_edit.py`'s anomaly): that list pins each project's count of client objects, which only the
    pack's build gives; once the pack is listed the range can move into it.
- `RangeHarness.as`, `check.sh`: the `range-ui` check (Ruffle): the minimap and its frame in the hud
  movie, the loading picture, its tile and the name in every language in the lobby movie.

The mode's numbers are `content-edit/modes.tsv`'s row (no countdown, 3 s respawn, 9999 tickets, a
match time of 86 400 s: 0 would end a 0.26g match at its first tick) and `maps.tsv`'s (no spawn
protection on any point, the resupply zone refills in 1 s). Every point has no enemy radius (the
donor's 0).

## Not offered anywhere

The range is for the shooting range alone. It is in no list of bot maps (`release/bot-data.tsv`) and
needs no bot map data. The lobby offers every playable map of a mode it plays: its pools
(`servers/lobby-server/src/v026g/mod.rs` `map_pool`, `maps::playable()`), so rooms, Play and the
rooms' votes would offer the range as a Team Deathmatch map unless the lobby leaves out the map whose
data has stations. That belongs to the lobby's side of the feature.

## Still to do

- **The converter, upstream.** resource-porter `v0.10b` (cce9496) refuses this donor for a donor-lit
  scene: "the donor environment's ssao_intensity". 0.69d's shooting range has no `ssao_intensity` or
  `ssao_radius` in its environment (every other key the converter reads is there). `later.rs`
  `ao_fields` must take 0.69d's own values for an environment without them, where it now requires
  both; those two defaults must first be read in the 0.69d exe (the environment's loader), not guessed.
- **The release-form pack** is `build.sh` as it is: the stock resources.db (`c74078be...`), the shared
  0.69d packs (`rudnya-069d-14`, `vostok-069d-10`, `school-069d-13`, `cologne-069d-7`) and the fixed
  converter. Then its row, `pack range-069@2 <sha256 of pack.json> ...`, after `cologne-069d`'s in
  `release/content.tsv`, and its `built` and `shares` rows in `release/pack-sources.tsv`. The row is
  not in the manifest yet: only that build gives its sha256, and until it is there a content build of
  this tree stops at the range's rows.
- **The exposure**: a row of the lighting pack's `exposure_profiles` (resource-porter's
  `three-maps-021-lighting`), marker 33021 (`mie_fog_base_height` 33000 + level 21), as every donor-lit
  0.69d map has.
- **The local pack** (`build.sh --local-unshared`) is a stand-in for tests only: built over the
  players' base instead of the stock db, without the shared packs (every texture its own: 239 MiB),
  and lit by the template (native probes: Vostok's sky, fog, post-process and its ambient occlusion
  values, not 0.69d's), so it looks otherwise than the release pack will. What it showed (2026-12-19,
  with the edit list over it): the nine points keep the donor's names and order (index = `point_id`),
  the converter leaves out every anomaly, damage zone and artefact container (no damage zone in the
  project), 13 models reused from 0.26g and 95 imported, 161 textures drawn from 0.26g's own files.
- In the game: the map against 0.69d's, the targets hurt from their first step, a target in every
  station through a long session, the HUD's clock with 24 hours, the patrol graphs' table loaded.
