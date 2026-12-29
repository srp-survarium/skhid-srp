# STALKER maps (team deathmatch)

Six STALKER multiplayer maps as one content pack, `stalker-maps@4`, the owner's
pick of 2026-10-24 on the map spot planner. Team deathmatch only (mode 4).
Where the work stands and how to continue: `stalker-maps-handoff.md`.
FFA points and mode-8 configs for Pool, Military Warehouses and Training Camp:
`stalker-ffa.md` (depends on the current FFA runtime; not released).

## Close Combat (Call of Pripyat)

`close-combat@1` imports the original PC multiplayer level `mp_close_combat`.
The GOG 2.1.0.17 installation includes the level, shared resources and patch.
Its `mp/mp_close_combat.db` has SHA-256
`ff61cb563f151d0140ca903be77006a456b4beddc47aa5c92e6c24aaffb79200`,
identical to the standalone multiplayer patch. Set `COP` to the installation
and run resource-porter's `scripts/stalker-tdm/port-map.sh cop-mp_close_combat`
with the same build environment as the other STALKER packs.

Map 250 offers Free for All on level 34, `v010b_cop_close_combat/day_8`.
The edit copies Fire Station's mode rules and seeds the project with its
12 original Deathmatch starts. The final spawn edit applies the other
STALKER maps' cover rule: one source start passed,
seven were in the perimeter band and four lacked cover. The fit moved those
eleven and added 38, selecting from 691 candidates. The 50-point layout
uses IDs 0–49 from `to_cover --times 5` on the original project, with
candidate 50 replacing point 34 after the independent walker check. Of the 50 final
starts, 36 have side cover, eight have overhead cover and six have corner
cover. They keep the 20 m enemy exclusion and 500 ms spawn protection. The room tile and loading picture
44 use the level's own intro art. The HUD uses the walkable-area minimap.
The porter's source project retains 26 and 19 team starts. Source rpoint 47
has no standing floor in the converted collision and was omitted.

The porter emitted 117,225 render triangles and 72,730 solid collision
triangles, added the bush collision and seven interior light probes. Since
`close-combat@2` every step among a bush's leaves rustles ("Bushes rustle",
"Every step among the leaves"). Its
initial reachability check found 4,010 m² accessible on foot. It also reported nine drop-in pockets of 4.9–20.2 m²
without a return route under its movement model. No solo start is in one.

Both Close Combat projects use the 0.69d sound profiles. The same
`room-acoustics/imported.py` fit used for Fire Station found 51 covered
regions from Close Combat's original CFORM and mounted collision. The
day_4 and day_8 collision exports are byte-identical. Their 109 acoustic
meshes select 14 profiles, including Rudnya's outdoor ambience. The
`close-combat-acoustics-1.json` edit runs after the Free for All copy.

## Ways off the arenas (closed 2026-12-23)

The S.T.A.L.K.E.R. maps' arenas end at invisible walls: single sheets without
thickness, 8 to 11 m high. A body that jumps along such a sheet can pass it at
a corner, or where a fence panel crosses it. The bots' walk grid found the
places: ground that the spawn points lead to and that lies outside the walls.

| map | place | passed by |
|---|---|---|
| Close Combat | north-west corner (-426.3, -316.3) to (-423.3, -315.8) | a sprinting jump from (-423.5, 0.0, -316.3); no way back |
| Station | north-west corner (51.4, -69.6) | a sprinting jump |
| Station | south wall (194.5, -159.7) | a sprinting jump from behind the fence panel |
| Station | north-east wall (223.4, 32.0) | a sprinting jump |
| Station | north wall of the east yard (266, -26.3) | a sprinting jump past the end of the panel |
| Station | east wall (289.2, -82.3) | a sprinting jump past the end of the panel |

`ffa-stalker-walls-1.json` puts boxes that stop bodies only (cgroup 2,
cmask 4) behind the sheets there, in the two Free for All projects alone: one
on Close Combat, eight on Station. Each has its near face 2 cm outside its
sheet, so nobody in the arena meets it, and bullets and grenades pass as
before. A ninth box on Station stands inside the arena: it fills the concrete
ring at (221.1, -12.5, -63.9), 1.77 m across and 1.89 m deep, where whoever
jumped in had no way out for the rest of the match. Its top is level with the
ring's. Fire Station and Military Warehouses have no such place. A new map of
this kind needs the same look.

## Military Warehouses retired (the owner, 2026-12-26)

"Let's make it so military warehouses are not anywhere, it is gone, just files are left."
`content-edit/military-warehouses-retired-1.json` writes srp's key `mode.srp_retired = true` into the map's four
configs: Free for All (maps_dict 43), Catch the Artifact (631), Arms Race (681) and the held Team Deathmatch (211,
out of the dictionary since 2026-11-12: "Free for All only, for now", below), so that an end of that hold does not
bring the map back. The server reads the key as `maps::MapMode::retired`; the game does not read it.

- **Nowhere:** `MapMode::is_playable` is false, and what offers a map or makes a match asks that
  (`maps::playable`, `MatchMap::of`): the votes, the create window's list, Player vs Bots and its fall-back, the
  offline server, plain Play, the site's Maps and Modes pages, the boards and the calculator
  (`scripts/released-game/game_maps.py`, `listed`), the lobby movie's table (`maps::lobby_maps`).
  `SRP_MATCH_MAPS` and `SRP_ROOMS_EXTRA_MAPS` cannot bring it back.
- **The dictionary rows stay,** unlike the held Team Deathmatch rows, for the matches played on them:
  - the site's match history names a match's map by its row (without one: "—", no picture);
  - the game finds a match's map by its row, a replay's too, and replays made before may still be watched;
  - the ids stay taken.
- **What was played on it:** a match's page and a player's history keep the map's name and picture, with no link to
  the Maps page. The boards by map leave it out; its matches still count in their mode's. Recordings read as before
  (`MatchMap::recorded`: replays, the world check over the corpus, the history backfill), so a replay is refused only
  by its revision, as any.
- **What still names it:** a Player vs Bots choice of 43 is refused as any map not offered. A create window's kept
  settings load without it (`rooms.md`). An offline match against bots played on it before the update and sent after
  it is refused (`offline::Refusal::NotABotMap`): it pays nothing.
- **The files stay:** the project, models, textures, pictures and minimap, with no `drop` row, and the bots' files
  (`release/bot-data.tsv`, `bot-projects.tsv`). The server keeps those in `/bot-data` (`pvb::kept_projects`), for the
  offline updater deletes from a player's folder what the list no longer has.

To play it again: a list after this one that sets the key to `false`.

## Free for All only, for now (the owner, 2026-11-12)

"New stalker maps should only have FFA", "no TDM yet": players get Free for All
on Experimental Pool, Military Warehouses and Training Camp (maps_dict 42-44)
and no Team Deathmatch on any of the six. `content-edit/stalker-tdm-hold-1.json`
takes the six TDM rows (210-215) out of `maps_dict`, so neither srp nor the game
has them as maps: no room pool or create window, vote card, Play, clan match,
Player vs Bots, room with bots or Maps tab can list them (each lists the
dictionary's playable rows; a room saved with them is fitted without them).
Station has Free for All since 2026-11-21 (31, `stalker-ffa.md`); Repair Depot
and Depository have no FFA and are not played. Dark Valley, Vehicle Station,
Fire Station and Sports Center (pack `stalker-maps-2`, below) are played in
Free for All only too.

Training Camp is the exception since 2026-11-22 (the owner: "add tdm and freeze tag on stk2
training camp"): its Team Deathmatch row 212 is back, after the team maps' lists, with Freeze Tag's
450 (`training-camp-teams-1.json`), both on `day_teams`, a copy of Free for All's fenced `day_8`
whose 47 points are every team's (`stalker-ffa.md`, "Team Deathmatch and Freeze Tag at the Free
for All points"). The boundary and the outside stash below are no more in the way: `day_teams` has
the wall and no stashes.

Both modes play it as `day_tdm` since the next release (`training-camp-project-1.json`, a copy of
`day_teams` as the list above leaves it). The client cuts a project name (a mode config's
`match_making_params/map_name`) to 31 characters: `v010b_cs_training_camp/day_teams` is 32, so
the client looked for `day_team`, found no project config and crashed loading the map
(`project_cooker_simple::create_game_objects` 0x22C11E, a read of 0x108: map 212's first match,
2026-11-22, both players). `day_teams` stays as players have it, named by no config.
`release/build_content.py` refuses a mode config whose project name is over 31 characters. Where the
client cuts it is not found yet: the cooker's own buffers hold 260 characters, and the full name
is in memory beside the cut copies.

Everything else stays: the six TDM configs, the projects with both teams'
spawns and stashes, their `modes.tsv`/`maps.tsv` rows, names, pictures and
minimaps; the FFA configs are copies on the same projects. Ids 210-215 stay
these configs' and are given to nothing else.

**To offer Team Deathmatch on them later:** delete `stalker-tdm-hold-1.json` and
its row of `release/content.tsv`. The list must stay the last that edits
`maps_dict` (a list that appends rows goes above it). Before that:

- The six maps need their top-down renders for the Maps tab
  (`scripts/damage-calc/assets/maps`), or `release/build-site` stops.
- Training Camp's Team Deathmatch project (`day_4`) has no walker wall:
  `training-camp-arena-1.json` walls Free for All's own `day_8` only, at the
  base's fence (`stalker-ffa.md`). Its teams' spawns are at the north and
  south gateways and its west stash pair (team 0's `stash2`, team 1's
  `stash5`, at about (-20.0, -9.6) and (-20.8, -9.8)) is 11 m outside the
  fence: Team Deathmatch there needs its own boundary first.
- Bots: their map files are of Free for All's projects alone (`day_8`, `player_bots.md`, "Shared bot maps").

| maps_dict id | level (`map_id`) | project / HUD key | map | source | loading id |
| ---: | ---: | --- | --- | --- | ---: |
| 210 | 14 | `cs_mp_bath` | Experimental Pool · Бассейн | Clear Sky `mp_bath` | 30 |
| 211 | 15 | `cs_mp_military_1` | Military Warehouses | Clear Sky `mp_military_1` | 31 |
| 212 | 16 | `cs_training_camp` | Training Camp | Clear Sky `mp_training_camp` + summer meadow | 32 |
| 213 | 17 | `cs_mp_rembasa` | Repair Depot | Clear Sky `mp_rembasa` | 33 |
| 214 | 18 | `soc_ug_station` | Station | community SoC map `mp_{UG}station` | 34 |
| 215 | 19 | `soc_ug_depository` | Depository | community SoC map `mp_{UG}depository` | 35 |

- Ids: 210-215 are free in the live data (stock, patches, research-mode@3's
  145-149 and 184-203, the v0.11e maps' 206-209); the earlier local package's
  197-201 are Research's live rows, so these maps do not use them.
- Levels 14-19: the lobby names them (`RoomsText.LEVELS`, `BottomPanel`) and draws
  their room tiles with their loading picture (`RoomsLook.RENDER_ONE`).
- Names: English from the map; the other languages are translations to check.
  The game's texts are Windows-1251, so a German or Polish name with letters
  outside it takes the English one in the localization (the lobby's own tables
  keep them).
- Clear Sky's versions are the most complete: mp_bath 255,461 collision faces and
  145 rpoints with TDM teams (SoC: 228,998 and 15; CoP: 198,348 and 149);
  mp_military_1 497,056 and 170 (SoC: 383,577 and 103; a CoP version exists only
  in an untrusted patch archive). Station and Depository are community SoC 1.0006
  maps (`.xdb0`, xrLC 14, DM/TDM/AH); neither the archives nor the level files
  name an author or credit.
- Station's loading picture and room tile: a frame of the game (2026-11-21, when
  it got Free for All; before, it showed its minimap's render; Depository's still
  does), headless at 2560 x 1440, highest settings, hfov 100, cut by
  `ui_images.py`: Station `platform-low2` (209.8, -10.6, -64) yaw 0.4 pitch 0.9,
  eye level on the tracks south of the station between the wagons and the
  platform (Depository's, for when it is offered: `se-high` (70, 30, -40) -45 /
  -12.2, the train, the vaulted warehouses and the middle buildings from the
  south-east). The shots, the harness
  and the poses are in `/mnt/hdd/Projects/stalker-ffa-previews/` (`plan.py`
  sketches a pose over the site render's height map before the game is run);
  the before/after pairs in `private/renders/stalker-ffa-previews/`.

## Four more maps: stalker-maps-2 (the owner, 2026-11-14)

"Port four STALKER multiplayer maps", Free for All only, Clear Sky's versions:
pack `stalker-maps-2@2` and content edit `ffa-stalker-2.json`. **Fire Station
alone ships** (the owner, 2026-11-16: "let's merge only single map for now
which is fire station"): Dark Valley, Vehicle Station and Sports Center are
held, in the porter (`maps.json` `hold`: not built into the pack) and here
(no dictionary rows, project copies, Keeper pools, loading pictures, HUD
minimaps or site maps; their FFA points stay in `ffa-spawns-2.tsv`, held by
`make_ffa_edits.py`'s `SECOND.held`, their names in the localization and their
ids theirs). To offer one: its rows back as Fire Station has them. The
numbers below are the four maps' build. Built after the
released `stalker-maps@6`, which they do not change: `release/build-content 60`
(a quick build, `/mnt/hdd/Projects/stalker-maps-026/content-maps2-d`) makes
4,855 new files, the four maps' (their namespaces `ported/cs/<map>`,
projects, configs, ramp models and probes, and the four default probe
textures `textures/ported/v010b/environment_probes/environment_probe*`), and
changes no file of the six maps; the 15 files that differ are the hud and
lobby movies, `gameplay/db_static_dictionaries` and the eleven localization
files. The pack leaves out the 44 v0.100b template files (`textures/` and
`material_instances/ported/v010b/{tiled,flora,sky,...}`) players have from
`stalker-maps@6` byte for byte (resource-porter `leave_out_live.py`; a file
that would differ stops the build), so it needs that pack beside it.

| Free for All / TDM maps_dict | level / loading id | project / HUD key | map (en, uk, ru, de, pl) | source |
| ---: | ---: | --- | --- | --- |
| 37 / 33 | 21 / 37 | `cs_mp_darkvalley` | Dark Valley · Темна долина · Тёмная долина · Dunkles Tal · Dolina Mroku | Clear Sky `mp_darkvalley` |
| 38 / 34 | 22 / 38 | `cs_mp_atp` | Vehicle Station · АТП · АТП · Parkplatz · Dworzec autobusowy | Clear Sky `mp_atp` |
| 39 / 35 | 23 / 39 | `cs_mp_firestation` | Fire Station · Пожежна станція · Пожарная станция · Feuerwehrwache · Remiza | Clear Sky `mp_firestation` |
| 40 / 36 | 24 / 40 | `cs_mp_sport_center` | Sports Center · Спортивний центр · Спортивный центр · Sportzentrum · Centrum sportowe | Clear Sky `mp_sport_center` |

- Ids: maps_dict holds a byte; 33-40 were free in the live data, every pack
  and every branch's edit lists (stock has 11 and 45, test levels; Free for
  All 42-60, Blackout 219-248, 249 Vostok's Research; the v0.11 weather
  branch claims 250-251, the 0.21d porter branches 170-177; Repair Depot's
  Free for All takes 41, PR #1856). Levels 21-24 and loading pictures 37-40
  follow the six maps' 15-20 and 31-36.
- Names: English as Clear Sky's own string table names them
  (`ui_st_mp.xml`, `st_mp_mapdesc.xml`: "Sports center", "Fire station",
  "Vehicle station", "Dark Valley"); Russian, German and Polish as Clear Sky
  has them (its Russian "Споривный центр" is a typo, written Спортивный),
  Ukrainian translated; the other languages take the English one, as the
  six maps' do. In every localization TSV (`st_<project>_name`,
  `st_srp_map_<project>`).
- The four Team Deathmatch rows (33-36) are taken out of the dictionary by
  `stalker-tdm-hold-1.json` with the six; their configs, projects (each
  level's own TDM rpoints of teams 1 and 2 that stand on the ground walked
  to without a ladder: 15+15, 14+14, 32+32, 10+10) and `modes.tsv` /
  `maps.tsv` rows stay. They have no ammo stashes: Team Deathmatch on them
  needs them first.
- Fire Station's dictionary row comes before `blackout-mode-1`,
  `v011e-vostok-modes-1`, `ffa-1` and `ffa-ported-1`, whose append counts
  shift by 1 (as `stalker-maps@6`'s six did by 6); `artefact-keeper-1` gives
  its TDM project its Keeper pool (Free for All's copy takes it);
  `simulation_changes.tsv` has the `next` row.
- Grass: X-Ray's detail objects at the level's density (0.3 m) on Dark
  Valley (142,346 placed), Vehicle Station (71,179) and Fire Station
  (384,112); Sports Center's level has none. The client cooks a map's grass on
  the resource thread with 16 bytes of stack an instance
  (`grass_cook::on_layers_loaded` 0x12A820, `_chkstk` from 0x12AC7E), and
  patch 128 gives that thread 2 MiB (`THREAD_STACKS`, 0xE37BA): with 142,346
  and 147,551 tufts the rev59 client died loading Dark Valley and Fire Station
  (`STACK_OVERFLOW`, 3 of 3; reports in
  `/mnt/hdd/Projects/stalker-maps-026/previews-maps2/crashes/`). @2 thinned
  them by hand (`density` 0.5 and 1.0: 55,959 and 49,767); since @3 the
  importer thins every map to 120,000 ("One pipeline", below): Dark Valley and
  Fire Station 120,000 each.
- Static render geometry (`geometry.py`): Dark Valley 16.3 MiB, Vehicle
  Station 22.9, Fire Station 11.8, Sports Center 9.2 (native maps 43-48,
  the vertex pool 88 MB). Collision 194,093, 312,969, 190,097 and 88,835
  triangles.

### Ways up (0.26g cannot climb)

Measured on the Clear Sky levels from their respawns and checked on the
built maps (resource-porter `tools/stalker-tdm/check_reach.py`: walking,
crouching, 1.3 m jumps onto a floor's edge, drops to 4.6 m; a ladder joins
nothing; and `check_ladder_ramps.py` for each ramp's foot, middle and top).
Every ramp and plank is a walker ramp of `maps.json` (planks drawn, walker
collision only), every prop a native 0.26g model with its own collision and
walker collision.

- **Dark Valley:** ladders clmbl#0 and #1 (9.1 → 13.0) were the only ways
  onto the main block's roof (11.93, 688 m²). Now from each wing's roof
  (9.05): planks from a slab of the roof edge fallen onto the wing (0.53 m
  up) to the top of the main block's parapet (12.91; 31.5°), a step of 1 m
  down onto the roof and up again (since `stalker-maps-2@4`; the owner,
  2026-11-16: "there is no need for horizontal and roof planks", "only the
  outside one is important": the plank deck on the parapet and the planks
  down onto the roof are gone), with rubble and broken slabs round them in
  Experimental Pool's cave-in style. They are 3.5 m north of the ladders,
  which stay: over the parapet south of z −220 a pipe runs 1.1 m up. Both
  ladder tops are walked; the roof has no dead end (`check_reach.py`: the
  same walked floors, spawns and dead ends with and without the deck).
- **Sports Center:** the earlier package's routes (`soc-cs-dm-to-026g.json`,
  map 200) as they were: plank ramps out of the basin, up to the galleries
  (`stand_ramp`, 39.4°) and over the steep steel stairs, crates and planks up
  through the widened third-floor hatches (the ladders there cut away). All
  eight ladder tops are walked: the upper level (2,824 m² on the source) is
  played. Since `stalker-maps-2@4` the hatches' sides are closed: a cut
  through something solid gets caps on the box's faces (the porter's
  `cuts.rs`, every cut of every map; drawn and in the collision). Before,
  the 0.7 m slab was open at its cut sides and the rooms beside the shafts
  showed through them (the owner, 2026-11-16, "holes in textures").
- **Fire Station:** the earlier package's west roof ramp (34°) and the planks
  over clmbl#0 reach the main building's roof (743 m²); clmbl#3's top is
  walked too. Both are drawn as planks since `stalker-maps-2@5`: up to @4 the
  west ramp (`roof_west_ramp`, by clmbl#1) had no `planks` in the porter's
  `maps.json`, so it was walked but not drawn (the owner, 2026-11-22: "one of
  them is invisible", "even though it has collision"). The slabs over the rungs
  of clmbl#2, #7 and #9 stay; the tower, the 97 m² roof and the two ~100 m²
  roofs stay out of reach.
- **Vehicle Station:** its four ladder areas (79-333 m²) stay out of reach;
  no spawn stands on them (one the spawn rule kept on clmbl#4's roof is left
  out, below). Its puddles (Clear Sky `effects\wallmarkmult`, 6 patches)
  are decals since `stalker-maps-2@4`, lifted 3 cm like every decal: as an
  additive effect on the ground they flickered in stripes (the owner,
  2026-11-16).

Dead ends left (`check_reach.py`, none made by the added ways up unless
said): Dark Valley's south hall under the main block (188 m² at y 1.05),
dropped into from its gallery (5.2) and closed to the atrium by a glazed
partition at z −227.05; Fire Station's yard pocket at (−24.9, 4.7, −11.0)
(15 m²) and one at (1.6, 4.9, −13.3) (6.5 m²); Vehicle Station's 1.6 m² pit
at (135.8, −6.4, −6.2). On Sports Center's upper level the checker flags the
1.8 m hollow between the corner blocks' second-floor ceiling (9.8) and the
third floor (11.61), entered on its grid at the slab's edge (51 and 44 m²),
and a 1.7 × 8.5 m strip at 10.2 behind the tribune's top seats, 1.8 m below
(−75.3, 12.0, −35.8): not seen in the game. Reports and pictures:
`/mnt/hdd/Projects/stalker-maps-026/out-maps2/checks/`.

### Free for All

`ffa-stalker-2.json` (`scripts/stalker-maps/make_ffa_edits.py --second`):
each map's TDM config copied as mode 8 on its own project (`day_8`, copied
by `ffa-projects-1`, 37 projects now), rules 93/91/94, 30 kills, its
maps_dict row; the points of `ffa-spawns-2.tsv`, 20 m enemy exclusion,
500 ms protection (`invulnerability_time` 0 and `invulnerability_time_ms`),
as main's lists give the other maps. No ammo crates (none in these
projects). The points: the STALKER planner's 24 (`ffa-points`, its play
areas the minimaps' frames) made twice as many by the spawn rule
(check-points' `to_cover --times 2`; `ffa.md`): 48 a map, Vehicle Station
47 (its point 14 stood on the roof only clmbl#4 reaches and is left out,
`EXCLUDED_2`). Run on that build, `to_cover --times 1` keeps all 191 as
they are, and the released Free for All maps test passes on its server data.
Fire Station's 48 are replaced by the owner's 51 picks (`ffa-fire-station-picks-1`,
`ffa.md`; 42 on 2026-11-16, 9 more on 2026-11-27).

```sh
stalker-ffa-points <layers> --project v010b_cs_mp_<map>/day_4 ... --plots P > planned.tsv
make_ffa_edits.py --second --table planned.tsv <empty cover table>; make_ffa_edits.py --second --planned ...
release/build-content 60   # the planner's points in day_8
to_cover <layers> --times 2 --project v010b_cs_mp_<map>/day_8@<play area> ... > cover.tsv
make_ffa_edits.py --second --table planned.tsv cover.tsv; make_ffa_edits.py --second --pack <stalker-maps-2-1> --dictionary <dict>
```

`--dictionary` is the live dictionary with the pack's four TDM rows
appended (the manifest's state before the list).

### Not done for them yet

- What the six maps' later lists gave the played three (stock day grain, the
  0.11e sun, `ao_saturation` 1, matte grass, the bushes' rustle) the four
  have from the port since `stalker-maps-2@4` ("One pipeline", below).
- Loading pictures: frames of the game, headless at 2560 x 1440, highest
  settings, hfov 100 (Dark Valley `sw-high` (200, 28, -262) yaw 55.2 pitch
  -15.7; Vehicle Station `e-high` (196, 18, -27) -90 / -20.7; Fire Station
  `nw-high` (-72, 26, 66) 128.9 / -12.8, the hose tower in the middle; all
  high overviews: the eye-level tries were blocked); Sports Center
  `hall-ne-low` (-37, 1.7, -20) yaw -142.5 pitch 0.5, eye level in the gym
  hall (the owner, 2026-11-15: "fix the Sports Center loading picture"; it
  had the minimap's preview). The shots, contact sheets, the before/after
  sheet (`sheets/sport_center-before-after.jpg`) and the harness are in
  `/mnt/hdd/Projects/stalker-maps-026/previews-maps2/`.
- A flat surface in Dark Valley's north and north-east yards, knee to eye
  high, is drawn plain white in those frames (`n-yard`, `ne-yard`): not
  looked into.
- Seen in the game: nothing yet (not played, not released). Bots have no
  map data for them, so no match against bots is offered there.

## Spawns and ammo stashes

From the map spot planner (its `spots` list, Claude's proposals the owner has
not edited yet): 12 spawns a team, and per team one safe stash and one in each
contested middle area. A spawn is registered for its own team only; a stash is
the native level_03 team-deathmatch `resupply_zone` of that team (the zone, its
collision box, the ammo decal and the `item/quest/container_closed` container)
moved so the container stands on the planned spot. The owner edits the spots on
the planner; the pack is then built again from the new list.

Every spot stands on the converted collision (checked in the built maps against
the floor under each one) and on ground a walker reaches without a ladder. That
check moved one Repair Depot stash 0.7 m onto solid floor and dropped one
Training Camp pair (its floor under the tower is not walkable in the build); the
planner has the same.

### Experimental Pool: the owner's rules (2026-10-26)

Experimental Pool no longer uses the planner's proposal. Its spots in
`ports/stalker-tdm/spots.json` follow these rules:

- Every spawn is on the second floor, 12 per team. Team 1 (server team 0) has 5
  in the south-west block and 7 in the south block (y 8.6-9.0). Team 2 (server
  team 1) has 6 in the north-west block and 6 in the north block (y 8.5).
- No spawn sees an enemy spawn. Each spawn is at least 0.9 m from a wall, has
  at least 3.8 m of headroom and is indoors. The enemy's second floor is at
  least 25 m away on foot.
- Roof sight lines were kept as few as the blocks allow. The south block's
  north windows face the north roofs across the pool, so 9 of team 1's spawns
  are in sight of some roof, about 320 m² of roof in all. Only 1 of team 2's
  is, from 9 m² of roof.
- Each team has one stash, outside on the grass behind its spawns:
  - Team 1's is south of the south blocks at (-14.88, 4.26, -13.62), 32 m on
    average from its spawns.
  - Team 2's is north of the yard at (-22.88, 4.18, 48.88), 81 m on average.
    The north blocks have no way out to the north except through the sunken
    passage, so team 2 walks about 50 m further. A stair from the north
    gallery down to the yard would even this out; it is not built.
- The hatch room under ladder clmbl#8 (south block, x -12.3..-4.5,
  z -8.7..-4.5) has no spawns. It holds team 1's way up to the roof. Team 2
  already has one: the table and planks in the north block's broken east
  end.

### Experimental Pool: team 1's way to the roof (the owner's pick, 2026-10-27)

The roof over the east half of the hatch room has caved in. The geometry is
listed under `cs-mp_bath` in resource-porter's `ports/stalker-tdm/maps.json`
(commit 823b2fe). **It is in no released pack**: `stalker-maps@6` was built
without it, and since `stalker-maps@7` it is that map's `held` geometry, which
`make_spec.py` does not pass to the importer (moving its three lists up a level
builds it).

- Five cut boxes take the roof slab out (y 13.14-13.62 only, so the walls
  stay). Together they give the hole a ragged edge.
- On and over the rim: broken slabs with rebar, and a roof slab hanging into
  the hole.
- On the floor: rubble round the ladder foot, broken slabs and a fallen slab
  leaning on the rubble.
- A 1.2 m plank ramp (28.7 deg) runs from a fallen slab (0.53 m up) over the
  wreckage onto the roof.
- Ladder clmbl#8 stays in the opening.
- Every piece is a native 0.26g model (`props/garbage/concrete_wreck*`,
  `concrete_wrecks`, `props/cover/concrete_tray_01`) with its own collision
  and walker collision. A tilted piece takes the prop's new `rotation`.
- Checked on the built map:
  - both doors reach the roof with a 0.6 m step, 50 deg and 1.8 m headroom;
  - no spot in the room or on its roof is a dead end;
  - the room's doors stay clear.

## One pipeline (the owner, 2026-11-15)

"All of that should have the same single default pipeline", "a generic single
pass for all maps": the look fixes of #1793, the bushes of #1798, the terrain
relief fix and a grass size rule are what the port gives every map it builds,
and no step names a map. `stalker-maps@7` and `stalker-maps-2@4` are built so
(resource-porter `content/stalker-look-defaults`); the edit lists
`stalker-maps-sun-1`, `stalker-grass-matte-1`, `stalker-maps-ao-1`,
`stalker-bushes-1`, the pack `stalker-bushes@2` and its script are gone, and
`ported-maps-grain-1` keeps only the v0.11e maps' projects.

| default | where | what |
| --- | --- | --- |
| film grain | importer, every early map (`transfer_environment`) | 0.02 at update frequency 1, stock day |
| sun | the same | god rays 0.2 at attenuation 3.0, lens flares x0.7 (0.11e's day weather) |
| ambient occlusion | the same | `ao_saturation` 1 |
| gloss | importer, every early material (`matte_colour_gloss`) | a material whose colour texture is its gloss map and drives it: gloss 0.04 at both ends of the range (stock `flora/grass_l03_alt`'s average) |
| grass size | importer, every map it writes (`grass.rs`) | at most 120,000 instances of a map's whole vegetation, thinned evenly through the layers |
| terrain relief | `build-soc-map` (resource-porter d92d7cc) | the THM detail scale, terrain normal strength, no unrelated template height map |
| no mirror | `tools/playable-map-pack/gloss_check.py`, every build | stops a build with a ported material over gloss 0.3 but the glass template's |
| grass check | `release/build-content` | stops a patch where a map players get has more than 120,000 instances |
| bushes | `tools/stalker-tdm/bushes.py`, every map of a pack | a foliage_deciduous collision object (cgroup 8, cmask 20h): since `close-combat@2` a floor 0.5 m above the level's wherever the walker is within 0.38 m of a leaf drawn within 1.2 m above a floor, before it those leaves themselves; more than 64,801 triangles split into models |

- Grass: the client cooks a map's whole vegetation on one 2 MiB thread with
  16 bytes of stack an instance (`grass_cook::on_layers_loaded` 0x12A820,
  re-kit #2072): about 130,000 overflow it. Every map over 120,000 is thinned
  (instance g of n stays when g x 120,000 / n steps). `release/build-content`
  checks every map players will have, whatever made it (a pack, a base row:
  the v0.11e, 0.21d and 0.69d ports too), and stops at one over 120,000.
  With `stalker-maps@7` and `stalker-maps-2@4`
  (`tools/playable-map-pack/grass_counts.py` over the stock db, patches 12-60
  and the new patch): Experimental Pool, Dark Valley and Fire Station 120,000
  (125,844, 142,346 and 384,112 placed), level_03 90,879, v021d level_03
  90,799, Military Warehouses 77,721, Vehicle Station 71,179, level_06 69,626,
  v021d level_06 62,489, Training Camp 50,283, level_08 32,195, Rudnya 0.69
  28,548, the rest under 25,100.
- Gloss: of the ported materials only those whose gloss map is their colour
  texture, and drives their gloss, come out mirror-like: X-Ray grass
  (Experimental Pool, Military Warehouses, Dark Valley, Vehicle Station, Fire
  Station), Training Camp's meadow (its wildflowers and the v0.10b grass
  models `level/03/flora/gra_green_01`, whose `flora/grass_l03_alt` copy had
  0.3..1 x its colour, gloss 0.57 on average) and the unused v0.10b
  `flora/poplar_leaves_02` copy. X-Ray specular maps as gloss maps (the
  concrete) average about 0.01 (`concrete_01_spec` 0.007): matte. The ported
  leaves take the poplar template's map over 0..1, 0.26 (stock 0.26g's own
  poplar 0.34). The untextured bark materials use their constant, as stock's
  do. Glass's map is its colour too, but 1 at both ends of its range: the rule
  leaves a constant range alone. The 19 "translucent" materials (X-Ray's
  alpha-blended shaders, the `tiled/window/glass` template, gloss 1) are
  windows and the metal fences, grates, barbed wire, beds and a wagon, and
  one camouflage net on Station: left as they are. resource-porter's
  `tools/playable-map-pack/gloss_check.py`, run by `build-pack.sh` on every
  build, lists them and stops a build where any other material is over 0.3.
- Dark Valley's white planes in `n-yard` and `ne-yard` (2026-11-14 captures)
  are the level seen from under it, not a glossy floor: those poses stand at
  y 1.7, where the collision's top is 10.17 and 4.91 (`ne-yard`'s concrete
  platform, and the terrain under it, `shader_0166` / `shader_0020`, terrain
  materials without a gloss map). The same pose 1.7 m over that floor
  (`ne-yard-ground`, 6.6) shows the platform's concrete as it should
  (`private/renders/stalker-ground/`). The floor `shader_0119`
  (`floor_dirty_gr`, gloss map `concrete_01_spec`, 0..1) has gloss 0.007.
- Station and Depository are built again from their level folders too: the
  community downloads (`mp_station.rar`, `mp_depository.zip`, X-Ray `.xdb0`
  archives) unpacked give exactly the files of resource-porter's
  `ports/stalker-tdm/sources/dl-mp_*.sha256`.

## The old builds' post-process (the owner, 2026-11-13/14)

The environments of the maps ported from v0.10b and v0.11e (these six, Vostok
v0.11, Chemical Plant v0.11) keep their source build's post-process values,
which 0.26g draws its own way. Three edit lists set seven of them, in every
mode's copy of the projects they name. Since `stalker-maps@7` and
`stalker-maps-2@4` the port makes these values for every map it builds and the
lists are gone but for the v0.11e maps' grain ("One pipeline", below); the
table is what they did:

| value | the ports | stock day maps | now | list |
| --- | --- | --- | --- | --- |
| `image_grain_intensity`, `image_grain_update_frequency` | 0.08, 2 | 0.02, 1 | 0.02, 1 on all 16 projects | `ported-maps-grain-1.json` |
| `god_rays_intensity`, `god_rays_attenuation` | 1.0, 1.0 (the six STALKER maps) | 0.65, 2.6 (level_03) | 0.2, 3.0 on Military Warehouses, Experimental Pool and Training Camp | `stalker-maps-sun-1.json` |
| `lens_flares_multiplier` | 2 (the six) | 1 | 0.7 on the same three | the same |
| `ao_saturation` | 2 (the six) | 1 to 1.29 (level_03: 1) | 1 on the six's nine projects | `stalker-maps-ao-1.json` |

- Grain ("always noisy in the distance", "on almost all ported maps"): 0.26g
  adds it last, noise x colour^0.6 x intensity (`aberration.ps`), so it shows on
  the sky and the haze. The v0.21d and v0.69d ports have stock grain. Seen in
  the game (2026-11-14, captured frames before and after, the owner's
  settings): the sky's grain is stock's.
- The sun (on Military Warehouses: "you cannot look at that direction at
  all"; on Experimental Pool and Training Camp, the same weather: "fix them
  too"): a ray's strength is intensity x (1 - screen distance to the
  sun)^attenuation x the far pixels (`t_position.x` of 300 or more: the sky)
  between the pixel and the sun (`god_rays.ps`, `god_rays_mask.ps`); times the
  ray colour, it is added before the tone curve. Half a screen height above or
  below an open sun that is 0.23 with the ports' values, 0.05 on stock
  level_03 and 0.01 on Vostok v0.11, which has this same day weather (sun 38.0
  degrees up, azimuth 219.7, intensity 1.29) with rays 0.2 at 3.0 and flares
  x0.7. The three maps have Vostok v0.11's three values, each in its Team
  Deathmatch project and Free for All's copy. Seen in the game on Military
  Warehouses (2026-11-14, captured frames): toward the sun the rays washed
  the frame orange; with these values the sun has a halo and the sky and the
  buildings stay visible. Experimental Pool and Training Camp were not
  captured.
- Ambient occlusion ("on fence there are black stripes", "often those happen
  for some reason with this engine"; gone with `r_ambient_occlusion_quality 0`
  in the owner's game): the stripes are the occlusion's own sample pattern on
  a far flat wall, screen-aligned and about 6 pixels apart (Military
  Warehouses' east fence from (59.8, -8.9, 1.7): solid, facing away from the
  sun, no such lines in its textures). `ao_saturation` is an exponent in both
  occlusion shaders: (1 - occluded)^(2 x `ao_saturation`) x 1.1 at
  `r_ambient_occlusion_quality` 1 (`ssao_hemisphere_optimized.ps`), (1 -
  occluded)^(3 x `ao_saturation`) x 1.2 at 2 and 3
  (`ssao_hemisphere_stable_radius.ps`). The ports had 2, stock maps have 1 to
  1.29: at quality 1 an occlusion of 0.2 left 0.45 of the ambient light where
  level_03 leaves 0.70. The six maps have 1 now; the pattern itself is the
  engine's and stays at stock strength. Not proven in the game: a still
  captured frame shows the stripes neither before nor after (the occlusion's
  temporal filter settles), so whether stock strength hides them in play is
  the owner's to see. Their `ao_radius` 1.5 is a stock value
  (level_02 day; stock maps have 1 to 1.5) and stays. Vostok v0.11 (1.5) and
  Chemical Plant v0.11 (1.3) are above stock too and are not changed.
- Not changed by the lists: Repair Depot, Station and Depository, not played,
  kept rays 1.0 at 1.0 and flares x2 (the port gives them Vostok v0.11's since
  `stalker-maps@7`). All eight maps keep the old builds' vignette
  (`vignette_effect_power` 1, stock 0) and far depth of field
  (`use_bokeh_dof`, focus 100 m, region 50 m; stock day maps do not use it).

## Grass

Experimental Pool and Military Warehouses have the grass of their Clear Sky
levels (`level.details`), converted by the porter's recipe option
`detail_objects` (resource-porter `docs/soc-map-porting.md`, "Grass: detail
objects"). It is X-Ray's own grass: its models, its `build_details` texture,
and the positions X-Ray draws, at the same density and spread for each model,
on the collision floor. It is drawn by 0.26g's grass system (16 m patches,
`r_grass_lod1/2_distance`, the 100 m cull, `r_decorations_quality`), like
Training Camp's meadow.

| map | tufts | models | triangles LOD 0 / 1 | patches (draws per pass) | biggest patch |
| --- | ---: | ---: | --- | ---: | ---: |
| Experimental Pool | 125,844 | 13 | 1.08 M / 0.61 M | 263 | 809 tufts, 14,564 vertices |
| Military Warehouses | 77,721 | 14 | 0.61 M / 0.36 M | 295 | 536 tufts, 9,233 vertices |
| Training Camp (meadow) | 50,283 | 9 | 0.50 M / 0.10 M | 120 | 1,084 tufts, 32,520 vertices |
| native level_03 (most grass) | 90,879 | | | | |

- About 23,000 and 22,000 of them are within 20 m of the spots; the rest
  cover the levels' outer hills, which the grass system culls past 100 m.
- Normals are X-Ray's own detail normals (outward from the tuft's foot and
  mostly up); the cards' face normals left the tufts black under a high sun.
- Not carried over: X-Ray's per-slot sun, sky and colour terms (0.26g's grass
  has one colour per instance, fixed in the engine); 0.26g's own shadows
  light it.
- Matte (the owner, 2026-11-14: "grass which is too glossy";
  `stalker-grass-matte-1.json`, the port's `look` since `stalker-maps@7`): the two maps' grass material
  (`ported/cs/<map>/details`) is stock `flora/grass_l03_alt` with the grass's
  colour texture as its roughness map, `constant_roughness_min` 0.3, max 1.
  A material's "roughness" is its gloss in 0.26g (stock glass 0.7 to 1, cloth
  and skin 0.1, `flora/grass` 0.01): `gbuffer_pass.ps` writes 1 - (min +
  range x the map's green), and the sun's highlight in `composition.ps` takes
  that as its GGX roughness (alpha = 0.5 s^6 + 0.1 s). Stock's own map is near
  black, gloss 0.04: a broad highlight of about 0.04 x the sun. The colour
  texture gives 0.46: a sharp one of about 3 x the sun, and with every normal
  up a whole patch took the sun's colour where the player looked toward the
  sun and down. Both ends of the range are 0.04 now, stock's average. Seen in
  the game on Military Warehouses (2026-11-14, captured frames at the owner's
  two places and settings): the sun-coloured patches are gone, the grass keeps
  its colour. Training Camp's meadow grass (`ported/v010b/flora/grass_l03_alt`,
  also 0.3 over its colour texture) is not changed.
- The other four maps take the same option. Repair Depot's level has
  349,153 tufts at the same density (thin it with `density`); Training Camp
  has its meadow already; Station and Depository need their level folders
  again.

## Bushes rustle (the owner, 2026-11-14)

"Bushes should have rustling sound just like on normal survarium maps": walking
through a bush of a ported map was silent. Pack `stalker-bushes@2` and
`content-edit/stalker-bushes-1.json` gave Experimental Pool, Military Warehouses
and Training Camp the foliage step of stock's bushes; since `stalker-maps@7` and
`stalker-maps-2@4` the port gives every map its bushes, the same bytes for
these three ("One pipeline", below). Built and read back
(below); **not heard in the game yet**.

### What rustles in stock 0.26g (the exe and the data, read statically)

- A step is the walk animation's sound event (`crouch_steps.md`):
  `player_equipment_sound_effect::on_foot_step` 0x2A6520 ->
  `step_manager::on_step` 0x248AD0 (a landing too, 0x23FBE0). `on_step` casts
  one ray from 1 m above the foot straight down, 2 m long, with filter group
  30h and mask 8 (0x248AED..0x248B58, `ray_test` 0x75E20). The closest hit's
  triangle gives a game material (`bt_static_rigid_body::get_triangle_material`
  0x3570A0); the pair of the foot's material and it (0x306D50) gives the sound.
  Nothing else plays a pair of a foot material: `material_pair`'s other seven
  callers are the bullet's four and the thrown things' marks (0x248160,
  0x248720, 0x248980). PROVEN.
- An object is tried by a ray when its group has a bit of the ray's mask and
  its mask a bit of the ray's group (`needsCollision` 0x75BD0). PROVEN.
- The physics world's level is the project's `collision_objects` and nothing
  else: `project_cooker_simple::create_game_objects` 0x22C010 asks for each
  entry's `lib_name` as a collision resource with its `cgroup` and `cmask`
  (`static_collision::insert` 0x2F8850 adds the body with them), and for each
  `render_visuals` entry as a drawn model only. The exe has no `hq_collision`
  string: a model's `hq_collision` is not the game's (an editor's mesh).
  PROVEN.
- A triangle's material: `collision_shape_cook` (0x82590, 0x829E0) reads
  `<lib_name>/vertices`, `indices`, `face_data` and the model's `settings`; a
  face's name in `face_data`'s dictionary names
  `game_material_settings/<name>/game_material_id`. PROVEN.
- The sounds: `game_materials/material.pairs` gives foliage_deciduous (44)
  `material/foliage_2/step/foliage_2_step` for the walker's own steps
  (actor_local, 42), `..._m` and `..._sprint_m` for the others' (actor 10,
  actor_sprint 53), the crouched ones of `crouch-steps-1`; **the walker's own
  sprint and landing (actor_local_sprint, 56: every boot's
  `sprint_1st_view_material_id` and `jump_1st_view_material_id`) have none**:
  sprinting through a bush, he hears no step of his own for the steps that
  meet a leaf, in stock too; the others hear his. These collections are named
  by nothing but the pairs (the stock db's bytes).
- Which bushes: of the 808 stock collision meshes, five bushes have faces of
  foliage_deciduous, their whole `collision`: `models/flora/vine/bush_big`,
  `bush_low`, `bush_wide`, `bush_corner_in`, `bush_corner_out` (768 to 1,642
  triangles; cgroup 8, cmask 16), each with a smaller `walker_collision`
  inside. Tarakanovsky Fort has 147 of them and Vector 319: a walker goes into
  their leaves and the ray meets a leaf before the ground (of 3,040 standing
  places sampled at the Fort's vine bushes, 235). The free-standing bushes
  (`flora/bush_s_*`: School 82, Chemical Plant 5; `flora/fruit_2/yablo_kust_*`:
  Rudnya 71, the Fort 43) are render visuals with no collision object: silent
  in stock, as the ported ones were. Vector's `level/07/base_v_born_place` has
  1,848 foliage faces of its own, and one fir (`flora/elka_green_05`) is
  foliage_coniferous.
- Why the ports were silent: resource-porter drops X-Ray's passable collision
  triangles (`materials\bush`, `bush_sux`; `src/soc/build.rs`): 3,328 on
  Experimental Pool, 8,373 on Military Warehouses, 866 on Training Camp.

### What the pack is

`scripts/stalker-bushes/make_pack.py` (its docstring has the rule; now
resource-porter's `tools/stalker-tdm/bushes.py`) made, from
`stalker-maps@6`'s own files (its `pack.json` and each map's inputs pinned by
sha256), one model a map, `models/srp/<level>_bushes`: `settings` and a
`collision` mesh alone, every triangle of game material foliage_deciduous (44).

- Its triangles are the leaves the map draws: the level chunks' surfaces of
  foliage material (`flora`) with a branch or needle texture
  (`trees_vetkagreen1/3/5`, `trees_vetkabig`, `trees_vetkasux2`, `trees_sosna`,
  `trees_sosna_sux`, `trees_dub`, `trees_elka`), a leaf's two drawn sides once.
- Every other drawn surface is on a list of what is not leaves: bark, stumps
  and Training Camp's planks (`wood_collect`), the four other kinds of
  material, one surface drawn with no material. A surface on no list stops the
  script with its name.
- Only what a step can meet: a triangle is kept when a point of it is at most
  1.2 m above a floor of the level's collision (the ray starts 1 m above the
  foot), and is cut off 1.2 m above the highest such floor. A floor faces up
  (the level's ground has its normal up in every triangle) and is no tree's
  wood: the port gives X-Ray's trunks, branches and planks one game material,
  wood_silent, and a branch's top would keep the crown over it (846 leaves on
  Experimental Pool); leaves over a plank floor are kept only where another
  floor is in reach. The leaves over a walker's head and the crowns are not
  in it.
- X-Ray's own bush triangles would be the truer set (the level's `level.cform`);
  Clear Sky is not installed on this machine any more, so the drawn leaves are
  used.

| map | leaves drawn | within a step of a floor | triangles | where a step rustles |
| --- | ---: | ---: | ---: | ---: |
| Experimental Pool | 20,666 | 5,059 | 6,945 | about 630 m² |
| Military Warehouses | 50,271 | 20,503 | 28,772 | about 3,900 m² |
| Training Camp | 4,212 | 2,011 | 2,704 | about 340 m² |

The last column: standing places of a 1 m grid over the level's collision
where the step's ray meets a leaf first. That is roughly two thirds of the
ground where leaves are within a walker's height: the other steps there sound
of the ground, as at the Fort's bushes.

`@1` (never released) took a triangle for a floor by the size of its normal's
y alone: undersides counted and branches' tops did, and leaves high in the
crowns were kept (9,098, 31,833 and 3,242 triangles).

### Where it stands in the project, and who meets it

`stalker-bushes-1.json` added (the port's `bushes.py` adds) the model as one collision object of each map's
Team Deathmatch project (`day_4`), after the level's own chunks, before
`ffa-projects-1` in `release/content.tsv`: Free for All's project is a copy
and has it too. Each entry says one file must take it (`expected_files`, new
in `content_edit.py`: an `add_entry` whose anchor is gone was passed over):
the build stops at a project the object cannot be placed in, it cannot leave
the bushes out silently. **cgroup 8, cmask 32**, a pair no object of the game
had (every project's are 2/4, 8/16 and 10/20):

| who asks | its group / mask | meets the bushes |
| --- | --- | --- |
| a step (`on_step` 0x248B58) | 30h / 8 | yes: the foliage step |
| a bullet (`check_collision` 0x32D625) | 10h / 48h | no |
| a blast's rays, the lobby's and the warm-up's cameras | 10h / 8 | no |
| a grenade's body, a battery's | 818h / 8, 0A18h / 418h | no (each side's group must have a bit of the other's mask, 0xB3EDC) |
| a walker's body, the foot placing, carried things | 824h / 3, 24h / 2 | no |
| the use ray (`detect_usable_object`) | 114h / 8Ah | no |
| a trap being placed (0x3064D2, 0x3066E5) | 404h / 202h, 414h / 20Ah | no |
| a spot (`apply_new_input` 0x2D87EB) | 0FFFFh / 80Ah | yes, as a hittable thing that is not walkable: the ray goes on |
| a dead body and its dropped gun (the ragdoll patch's level ray) | 414h / 20Ah | no: they fall through the leaves (it was 434h; `ragdoll.md` section 19) |

The rows are every call of the physics world's ray test, ray query and
penetration test in the game's code whose filter is pushed as a number, the
bodies the notes know, and the patches' own rays. A requester that takes its
filter from elsewhere would not be in it; none was found.

- Bullets, grenades and blasts pass as before: no foliage hit effect either
  (the Fort's bushes have one, and turn each bullet through them by up to the
  round's `pierce_dispersion_angle`, `try_pierce` 0x32D960; cmask 16 would do
  the same here, with a grenade bouncing off the leaves).
- A spot's walk stops once it has met both something hittable (8) and
  something walkable (2). The level's chunks are both (10) and stop it as
  before. A sight line through a bush's lowest 1.2 m that also crosses
  walker-only collision (on these maps Training Camp's alone: its crater
  boundary in Free for All, its bonfires' walker meshes) now stops there,
  where it went on: the one thing a match computes otherwise, hence the words
  in `simulation_changes.tsv`.
- The mesh is inside the level's collision box, so the physics world's box
  (which the level's groups 8 and 2 make) is the same.
- The ragdoll patch's level ray had bit 20h through the foot placing's group
  24h, and a body and its gun would have come to rest on the leaves. Its
  group is 414h now (`LEVEL_GROUP`, `rust/patches/src/ragdoll.rs`): of every
  group and mask in the live data, the bushes' are the one pair that 434h met
  and 414h does not (`ragdoll.md` section 19).

### Every step among the leaves (`close-combat@2`, the owner, 2026-12-14)

"On closed combat map not all bushes rustle." Up to `close-combat@1` the model
was the leaves themselves, and a step's ray is a vertical line: it meets a leaf
card only where the card lies across it. Close Combat's 18 big bushes
(`trees_vetkagreen1`, 4.4 to 9.4 m across) are a few dozen cards of up to
15 m², most within 4° of upright: at the standing places inside X-Ray's own
outlines of them (its `level.cform` triangles of `materials\bush`, which the
converter drops; two nested outlines a bush), 0.25 m apart, the ray met a leaf
at 30 % (16 to 57 % an outline). The other bushes, of smaller cards more of
which lie across, met it at 92 %.

The model is now a floor in the leaves: the squares of a 0.5 m grid whose
middles are within 0.38 m (the character controller's capsule radius) of a leaf
drawn at most 1.2 m above a floor, each flat 0.5 m above the floor under its
middle and facing up. The ray, from 1 m above the foot, meets it before the
ground wherever the walker stands among the leaves: 96 % of the places in the
big bushes' outlines (87 to 100 % an outline), 100 % in the others'. The same
leaves, game material and object (cgroup 8, cmask 20h): 18,420 triangles in one
model (9,210 squares, 2,302 m²), where @1 had 6,747. Close Combat has no
walker-only collision, so no spot goes otherwise.

`close-combat@2` is @1's folder with that model made by resource-porter
`bushes.py` (#147, 5294a63) over @1's own level, in place of @1's under the same
name: its `pack.json` differs in the version, its files in the bushes'
collision alone. Call of Pripyat's installation, which `port-map.sh` reads, is
not on this machine any more; a build from it makes the same model. The packs
built before (`stalker-maps@7`, `stalker-maps-2@5`) keep the leaves themselves.

### Not done

- The walker's own sprint and landing on leaves are silent (stock's pair,
  above): a `collision_sound` for pair 56/44 in `material.pairs` would give
  them one, on the Fort's and Vector's bushes too.
- Bot map data and the site's renders do not read it.

Made by the port since `stalker-maps@7` / `stalker-maps-2@4` ("One pipeline",
below): resource-porter `tools/stalker-tdm/bushes.py`, which `build-pack.sh` runs
on every map it imports, is `scripts/stalker-bushes/make_pack.py` (gone) moved
there, reading the imported map instead of a released pack.

## Training Camp's campfires burn (the owner, 2026-11-15)

"Also fire (there are 2 or 3 on the map) should do damage too". Training Camp
has four bonfires (`props/light/bonefire_01_on`, each with its `bonfire`
particle, light and sound): three on the ground floors of its three round
towers, at (11.23, 24.72), (9.27, -14.32) and (45.93, 2.25), and one on the
roof of the building at the middle, y 16.7 over (18.5, 6.0). They burnt
nobody: the port has no damage zone. The picture:
`private/renders/training-camp-fires/` in the main checkout (offline render).

`training-camp-fires-1.json` (`scripts/stalker-maps/make_training_fires.py`,
from the stock `projects/level_05/day_4/client_project` and the pack's TDM
project) appends to both projects, `day_4` and `day_8`, 0.26g's own fire over
the same bonfire model: level_05's `logic/fire_damage/fire_collision` (a
`collision_geometry` of spheres, one 0.16 m over each bonfire) and
`logic/fire_damage/fire_damage_zone` naming it (`damage_type` fire, `max_hit`
0.1 to both hips and both feet every 500 ms, not continuous, its curves),
every key and type as the stock's. One change: the sphere is 0.8 m, the
stock's 0.5 m. The bonfire's walker sphere (0.38 m) holds a body (0.38 m)
0.76 m from the fire's middle, so the stock sphere is touched only right at
it; at 0.8 m a body against the logs (0.5 m) or on them burns, and one a step
(0.6 m) from them, its middle 1.5 m away, does not.

The world saves one damage zone more (`maps.rs` `world_objects` counts it from
the project: 5 bytes, before the Keeper's anomaly in `day_8`), so it is a
`next` simulation change. No spawn is near: the nearest Free for All point
(team 2, id 42) is 3.9 m from a sphere at its feet, chest or head (the spawn
tools keep 2 m), the nearest Team Deathmatch point 5.2 m.

## Ladders

0.26g cannot climb. Every ladder stays as the source has it: no ramp, lid or
blocker is added and nothing is removed, so whatever only a tall ladder reaches
stays out of reach for now (the owner decides later). There are no low ladders
(every rise is 2.9 m or more). "Needed" means the ladder is the only way to an
area; the rest are joined on foot, lead to a few square metres, or have no floor
at an end. Position is the ladder's x, z; heights are its foot and top (y).

**Experimental Pool** (9): needed: clmbl#0 (17.67, −6.57; 4.4 → 13.7 m),
clmbl#5 (−13.98, 29.92; 8.8 → 13.4), clmbl#6 (−38.52, 26.0; 4.4 → 13.3),
clmbl#8 (−4.96, −7.54; 9.0 → 13.4), each the only way up to the upper floors and
roofs (1,507 m², 15 source spawns); clmbl#4 (20.83, 36.36; 4.4 → 7.6) to a 62 m²
area. Not needed: clmbl#1, #2, #3 (joined on foot), #7 (a 15 m² spot).

**Military Warehouses** (14): needed: clmbl#0 (71.68, −58.67; −8.9 → −0.5) and
clmbl#1 (13.19, −58.58; −8.9 → −0.6), the only ways up to a 675 m² area with 2
source spawns; clmbl#2 (−77.12, 39.04; −11.3 → −7.8) to a 503 m² area. Not needed:
#4-#9 (joined on foot or a 0 m² landing), #3, #10-#13 (no floor at an end).

**Training Camp** (1): clmbl#0 (21.75, 3.22; 16.6 → 20.2) to a 22 m² walkway with
one source spawn. The earlier package's slab over its rungs is not kept.

**Repair Depot** (2): clmbl#0 (−4.76, −33.8; 0.5 → 15.9) to an 18 m² ledge and
clmbl#1 (42.07, 18.87; 4.4 → 7.6) to a 15 m² ledge, no spawns: neither matters.
The earlier package's slabs are not kept.

**Station** (6): needed: clmbl#0 (131.36, −6.76; −12.2 → −8.5) 65 m²,
clmbl#1 (157.52, −8.09; −12.0 → −8.3) 49 m², clmbl#2 (118.0, −38.71; −12.4 → −8.0)
97 m², clmbl#5 (231.72, 23.85; −12.5 → −8.5) 314 m² with 2 source spawns. Not
needed: #3 (a 4 m² spot), #4 (26 m²).

**Depository** (6): needed: clmbl#1 (22.92, −16.14; 13.4 → 16.9) 35 m²,
clmbl#2 and #3 (4.63, 43.75 / −8.09, 33.39; 13.2 → 19.7) 173 m², clmbl#4
(15.6, −1.9; 13.5 → 17.9) 251 m² with 4 source spawns, clmbl#5 (17.48, 12.7;
18.0 → 21.4) 170 m². Not needed: #0 (no floor at its top).

## How it is built (resource-porter branch `stalker-maps-026`)

```
scripts/stalker-tdm/port-map.sh MAP [LEVEL_FOLDER [TEXTURES_FOLDER]]   # one map's v0.100b bundle, then the pack
scripts/stalker-tdm/build-pack.sh [--version N]                       # every map: donor, spec, 0.26g, pack, minimaps
```

- `port-map.sh` converts a level with `build-soc-map` (recipes
  `ports/cs-mp_bath-to-0100b.json`, `cs-mp_military_1-…`, `cs-training_camp-…`
  with the meadow addon, `cs-mp_rembasa-…`, `soc-ug-mp_station-…`,
  `soc-ug-mp_depository-…`), from the installed game or from a level folder read
  over the game's archives (a `base` + `overlay` source the porter opens as one),
  and writes every source file's sha256 (`sources/MAP.sha256`) so a re-export can
  be compared.
- `build-pack.sh` composes the six bundles into one v0.100b donor, matches every
  converted material to its template, writes the spec from
  `ports/stalker-tdm/maps.json` (ids, names, loading ids, probes) and
  `ports/stalker-tdm/spots.json` (the planner's spots), imports the maps into
  0.26g (`build-survarium-maps-026`, which now takes spawns by team, ammo stashes,
  the level number, a loading id and names by language) and makes the pack with
  `pack from-bundle`, checked over every live patch. One pack: the maps share
  converted textures and materials.
- Nothing in the steps is edited by hand: a level the owner changes in the SDK
  goes through the same commands.

### Re-exporting a map from the SDK

| map | SDK | files the porter reads back |
| --- | --- | --- |
| Experimental Pool, Military Warehouses, Training Camp, Repair Depot | the Clear Sky SDK (the CS level format) | `level`, `level.geom`, `level.cform`, `level.game`, `level.spawn`, and the level's own `terrain\*.dds` |
| Station, Depository | Shadow of Chernobyl SDK 0.4 (xrLC 14, SoC 1.0006) | the same, and the map's own `textures\` (terrain, intro and map pictures) |

The rest (shaders, materials, shared textures) comes from the installed game.
The spawns do not come from the level: they are the planner's.

## In this branch

- `srp-026g/flash/lobby_menu`: levels 14-19 in the rooms' and matches' name
  tables, their room tiles (`RENDER_ONE`), their loading pictures
  (`LobbyMenu._load_images` 30-35, classes `Level_<project>`).
- `srp-026g/flash/hud`: their minimaps (`Minimap._levels`, `_minimapProps`,
  classes `minimap_<project>`). Training Camp's ground runs to the level's
  edge (400 x 400 m), so the renderer's default cut it 45 m around the TDM
  spawns (a figure-8). Its minimap is framed on the crater wall of revisions
  57-58 + 15 m and shows all the ground there, fading out inside the Tab
  map's 460 px (the owner's pick, 2026-11-13): `render_minimap.py --map 212
  --frame-outline srp-026g/scripts/stalker-maps/training-arena.tsv`
  (resource-porter `fix/training-camp-minimap`). Free for All's wall has since
  moved in to the base's fence (`stalker-ffa.md`); the frame has not: the
  fenced base is 73 x 67 m of the frame's 159 m, its middle 9 m east of the
  frame's. Free for All's three trucks in the fence's gateways are drawn
  since 2026-11-15 (the owner: "training camp map doesn't show new trucks
  we added"): the renderer still reads Team Deathmatch's `day_4` (Free for
  All's `day_8` also has the walker wall, which would cut the meadow off)
  and adds the trucks, drawn and solid, from `training-trucks.tsv` and the
  pack `training-camp-truck@1`: `... --place srp/training_camp_truck
  srp-026g/scripts/stalker-maps/training-trucks.tsv --models
  <packs>/training-camp-truck-1/files` (resource-porter
  `fix/training-camp-minimap-trucks`, on the stalker-maps@6 overlay). The
  level's own photo still sets the exposure, so the bitmap differs from the
  earlier one only at the three trucks (1,303 pixels); the frame is the same.
  Repair Depot's south edge has the same 45 m circles; it is not played.
- `tools/actionscript` adds a bitmap the original movie lacks from the tree's
  `bitmaps/<class>.png` (lossless) or `.jpg`; `srp-026g/scripts/stalker-maps/ui_images.py`
  writes them from the porter's minimap render and a loading picture.
- Loading pictures and room tiles: Experimental Pool, Military Warehouses and
  Training Camp are frames of the game itself, captured on 2026-11-14 (the
  owner: "rerender preview images, since they are low quality and don't have
  grass"): a headless game at 2560 x 1440, every graphics setting at its
  highest, a fixed camera of 100 degrees across, the maps as PR #1793 leaves
  them (the grass, stock film grain and ambient occlusion). The earlier
  pictures were 1920 x 1080 frames from before the maps had grass, with the
  old builds' grain. Camera (x, eye height y, z; yaw 0 looks +z, 90 looks +x;
  pitch up):

  | map | pose | position | yaw | pitch |
  | --- | --- | --- | ---: | ---: |
  | Experimental Pool | `poolside-se` | (4, 6.5, 4) | -60 | -4 |
  | Military Warehouses | `road-tower` | (-8, -5.5, -8) | 3 | -2 |
  | Training Camp | `base-se2` | (62, 19, -50) | -47 | -7 |

  The frame is scaled to cover 1920 x 798 and its middle band kept, as
  `ui_images.py` cuts it; the existing classes serve both loading screens and
  room tiles. Repair Depot still uses the earlier package's in-game shot; the
  two underground maps still use top-down placeholders.
- `release/content.tsv`: the pack row `stalker-maps@4`. @3 has the grass
  with flat-lying normals (black tufts under a high sun); @2 also has the
  planner's spots on Experimental Pool; @1 has no grass.

## Still to do before a release

- An in-game test of each map (local game): spawns, stashes, minimap frame,
  loading picture, names.
- The site: a top-down render per project in the calculator's maps
  (`scripts/damage-calc/assets/maps`, README) before `release/build-site`, or the
  Maps tab build stops. The three played in Free for All have theirs (of
  `day_8`); Repair Depot, Station and Depository need one before they are
  played.
- Bots: `mapdata-dump` for the new maps (`docs/notes/player_bots_mapdata.md`).
- The live pools: `SRP_MATCH_MAPS` / `SRP_ROOMS_EXTRA_MAPS` say whether the maps
  are in the match pool or rooms only.
