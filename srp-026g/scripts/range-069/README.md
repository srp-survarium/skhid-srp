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
  `v0.10b`, then the donor's minimap and loading picture (`ui.py`) and the check that the edit list
  is made of `donor.json`. It prints the sha256 of `pack.json` for the pack's row of
  `release/content.tsv`. The pack draws no texture from the earlier 0.69d packs (`--shared-pack`),
  unlike those packs among themselves: Rudnya, Vostok, School and Cologne (v0.69) are retired and
  `release/content.tsv`'s `drop` rows leave their textures out of players' `resources.db`. Built
  with them it named 97 textures (155.7 MiB) in 62 of its materials that no archive of the players has.
- `built.py`: the pack's built project against the keys the game's patches read at its root. The
  converter adds every root key of its template that the donor lacks as an empty table; over the
  players' base (the local form's target) the template, Vostok's day, carries our `srp_lamps` and
  `srp_sound_environments`, so the range's project got both empty. The lamp patch refuses an
  `srp_lamps` without its version and rows with a panic: the game crashed while loading the range
  (2026-12-19). The sound zones' reader only leaves them off. The range has neither, so `build.sh`
  takes the empty ones out of the pack's project (`built.py strip`, a filled one is refused) and
  the pack's project must carry no `srp_*` root key (`built.py check`; `test_built.py` in the
  `range-edits` check). The edit lists come after it: `range-desk-1.json` (`make_desk.py`) gives
  the project its `srp_range_desk`, which only the weapon desk reads. An edit list cannot do it: `remove_key` refuses a key no file has, and the
  release form, over the stock db, never has them.
- `ui.py`: the HUD minimap (0.69d's frame, centre (-38, 4), half-extents 100 x 90 m, its height padded
  to 100 m for 0.26g's square frame; `Minimap.as`) and the loading picture; `flash/lobby_menu/map_tiles.py`
  makes its rooms tile.
- `donor.json`: the donor project's `server_objects` that the range needs: its nine respawn points (the
  keys read here) and its eight patrol graphs whole, every number as the donor's type.
- `make_desk.py` -> `content-edit/range-desk-1.json` (after `range-069-1.json`): the weapon desk
  (`docs/notes/shooting-range-desk.md`), the middle office table in front of the spawn
  (`render_visuals[229]`, `office_table_01`, top centre (-42.489, 1.966, -0.296)) as the project's
  `srp_range_desk`, with two display guns (AK-74M and Remington 870), and its prompt's text in the hud's strings.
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
- `artefacts.py` -> `content-edit/range-artefacts-1.json` (after `range-069-1.json`): every artefact
  kind on the two adjacent office tables, three per table, with a separate use sphere for each.
  This clears the old boxes, their collision and the ammunition on top. The steel box over Coil
  shares a render cluster with three boxes elsewhere. The edit keeps those three as individual
  stock props at the original transforms and leaves both working resupply boxes alone
  (`docs/notes/shooting-range.md` 10a). `--prove <mapdata>` checks the spots against the range's
  collision (`mapdata-dump --project v069d_shooting_range/day_4`); `--check` is the `range-artefacts` check.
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
rooms' votes would offer the range as a Team Deathmatch map if `maps::playable()` did not leave out the
map whose data has stations (`docs/notes/shooting-range.md`).

## The release pack, as built on 2026-12-19

Built by `build.sh` with resource-porter `v0.10b` at 5e45513 (#149):

- 1706 files, 268,438,475 bytes, and the dictionary row; `pack.json` sha256
  `896cd78690f3680be01fea742f9cfb99222637c2ab515f01c5e2c4575e9c7e73`.
- 89 client objects before the edit lists (43 ambient lights, 16 probe objects with the map-wide
  sphere, 12 decals, 7 sounds, 4 lights, 2 particles, 2 resupply zones, the environment, the grass,
  one collision box): the count the Keeper's list would pin.
- The nine respawn points, every other server object and the collision as the local pack has them
  (465 collision objects, each in the same place with the same mesh).
- Static geometry 11.5 MiB of the 88 MB vertex pool. 111 render models, 11 of them 0.26g's; 156
  textures drawn from 0.26g's own files; every model and texture named is in the pack or in the
  players' archives.
- Occlusion: 0.69d's environment has no `ssao_intensity` and no `ssao_radius`, and 0.69d then draws
  with its engine's defaults, 4 and 0.5 (`tools/re-kit/v069d`, `set_defaults` 0x20017bd50 and
  `resolve` 0x20017c520): `ao_saturation` 1, `ao_radius` 0.5 for exe patch 240.
- Exposure: marker 33021 (`mie_fog_base_height`), EV 4 to 12.8, floor 0.000234, ceiling 0.104167, key
  0.5985, vignette 0.15, eye adaptation 0.1 s toward light and 0.5 s toward darkness. The exe's
  probe tiers (patch 203) take any whole marker from 33000 up, so no exe change.

The version is 2: no manifest ever listed a `range-069`, and the sha256 of the row, not the number,
tells this pack from the local one.

## Still to do

- **The manifest** lists both packs: `range-069@2` and `three-maps-021-lighting@29`, built from resource-porter
  `v0.10b` at 5e45513 (#149: `ao_fields` takes the engine's occlusion defaults for an environment without the
  keys, and the range's `exposure_profiles` row). The range must not ship without that lighting version: 0.26g's
  own tone block meters a scene in 0.69d's light scale and draws it about ten times too bright. The release needs
  both pack folders beside its others (`SKHID_PACKS_DIR`).
- **The local pack** (`build.sh --local-unshared`) is a stand-in for tests only: built over the
  players' base instead of the stock db and lit by the template (native probes: Vostok's sky, fog,
  post-process and its ambient occlusion values, not 0.69d's), so it looks otherwise than the
  release pack. What it showed (2026-12-19, with the edit list over it): the nine points keep the
  donor's names and order (index = `point_id`), the converter leaves out every anomaly, damage zone
  and artefact container (no damage zone in the project).
- In the game: the map against 0.69d's, the targets hurt from their first step, a target in every
  station through a long session, the HUD's clock with 24 hours, the patrol graphs' table loaded.
