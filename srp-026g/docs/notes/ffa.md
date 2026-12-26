# Free for all (mode 8)

The owner (2026-11-01): "I only want plain FFA": everyone for themselves, normal respawns, the most
kills wins, no elimination phases (not 0.31's "The Last Stand"). His rules of that day and of
2026-11-11, when it was ported onto main and finished:

- 10 points a kill (the normal kill score), nothing lost on death.
- The first to 30 kills ends the match, or the timer does (15:00).
- Spawn protection 2 s ("3 seconds sounds too long, it should be 1.5 or 2 MAX").
  Since 2026-11-14 0.5 s on every map (the owner: "let's change it to 0.5 everywhere"):
  `ffa-protection-ms-1.json`, last of the Free for All lists but `ffa-rudnya-picks-1.json` and
  `ffa-cover-maps-1.json` (whose new points copy a point it gave the 500 ms), sets each team-2 point's
  `invulnerability_time` 2 -> 0 and adds `invulnerability_time_ms` 500, which the client hook of
  revision 57 reads before the whole seconds (`stalker-ffa.md`, "Millisecond protection"), as
  Training Camp has had since `training-camp-arena-1.json`. The lists above it still write 2 s;
  `scripts/ffa-mode/make_protection_ms_edits.py` addresses the points by index, so it is made
  again (from a build of the rows above it) when a list adds or removes a Free for All point.
- Safe respawns across the map. On 2026-11-12 the owner revised the earlier
  farthest-point preference because it kept sending players to corners: all
  safe points now enter the choice, including the middle; distance ranks only
  the fallback when no point is safe.
- The results screen and the Tab list keep the game's two columns, filled as one ranking.
- No player limit of its own (2026-11-13: "shouldn't have limit at all", "it should be room limit",
  "up to 20 ppl"): a match takes its room's members, as a match of two teams does.

## Rules

- **Mode 8, "Free for all"** (`st_mode_08_name`, `st_mode_08_description`; 6 is Blackout, 7 is
  kept for Scarcity, PR #1083). `maps::RuleMode::FreeForAll`, `maps::GameMode::FreeForAll`; its
  lobby number is 8 too.
- **Configs** `gameplay/game_modes/ffa/level_0X_<weather>_8.options` (content edit `ffa-1`, in a
  folder of their own as Blackout's): copies of Team Deathmatch's (mode 4) as every list before
  leaves them, with:
  - `mode.mode` 8 and rules 93, 91, 94 (time, respawn, kd): no rule of its own. TDM's rule 90 has
    arrays of two teams.
  - TDM's timings (15:00, 20 s countdown) and respawn time. Checked (the owner, 2026-11-14:
    "respans in ffa should be as long as in tdm", "i think now they are longer then needed?"):
    the same wait as TDM's on every map. The 33 configs of mode 8 have `respawn_time` 8, as their
    33 TDM configs, in the players' files of rev58. The respawn rule's death handler (0x316AA0)
    sets every team's delay alike: `respawn_time` × (1 + modifier 60, the radio's -0.2) × the
    rule's +118h (1.0, set by its constructor 0x316700 only), rounded up to the 50 ms grid, so
    8 s, or 6.4 s with a radio. Nothing a free-for-all has adds to it: patch 142 only moves a due
    player into the tick's first vector and gives him a point at that tick (the game's 50 ms
    retry for a player left without one never comes), its 0.5 s protection starts at the spawn,
    and the server sets no respawn time (`maps::MapMode::respawn_time` is read, not used).
  - **Its own project** (the owner, 2026-11-13: "TDM is good, nothing should change about it"):
    `projects/<map>/<weather>_8/client_project`, a copy of the TDM map's `<weather>_4` as every list
    before leaves it (content edit `ffa-projects-1`, right before `ffa-1`). The FFA lists edit the
    copies only; `no-ammo-crates-1` points each config's `map_name` at its copy. TDM's projects are
    exactly what they would be without Free for All. The minimap and the loading picture are the
    level's (the file's `project_name`), so a copy shows them as TDM does.
  - `mode/parameters/kills_to_win` 30. The server reads it from the config (`maps::MapMode`); a
    retune is an edit-list change. No `max_players`, as TDM's configs (0.26g's have none; it was
    10, for the server only, until 2026-11-13).
- **Sides:** each player is his own side, team 4 + his roster place (`srp_validate::own_side`,
  `maps::free_for_all_team`).
  - The match server gives it, to late joiners and its own bots too, and squad 0
    (`registry::own_side`). The lobby's two sides are only the seating.
  - The game reads 2 as "neutral" and 3 as "none", so those are never given.
  - No squads in the match: squad mates are opponents. The lobby squad itself stays.
  - Every other player is an enemy wherever the game compares teams: names, markers, minimap,
    kill feed, kills, assists, spotting.
  - **Voice for all** (the owner, 2026-11-13: "in FFA I would enable voice chat for all"; until
    then nobody heard anyone): every player hears every other of the match, by the team modes'
    rule of near and far (until 2026-11-16 plain in the world under 10 m, the radio from it
    or dead; voice-chat.md). The game decides it from the options' free-for-all entry (patch 66's
    `channel`, by patch 142's `free_for_all::running`): everyone a mate. The relay sends every
    match whole since 2026-11-15, when opponents near became heard in the team modes too (it
    decided by the mode until then, `registry::VoiceChannel::of`). The Tab menu's voice mute and the
    talking list take every player (in Blackout the list still only on Tab). Since 2026-11-16
    there are two keys (voice-chat.md, "Two keys"): the radio's reaches every player of a
    free-for-all at any distance (`registry::RadioChannel::Match`), the nearby voice's those near (12 m since 2026-11-16).
    Since 2026-12-07 a third, "Talk to all" (voice-chat.md, "A key to all"), does here what the
    radio's does: the whole match at any distance.
  - **No team chat** (the owner, 2026-11-12: "i'd rather it didn't have team chat"); the chat
    goes by these sides, never by the seating:
    - The HUD offers no team tab ("The player's screens", below).
    - The server delivers none. A team channel's line (6 or 7; a changed game can still send
      one) reaches the players on the sender's side of the match (the lobby's `play::Side`, what
      `Core::side_played` answers): in a free-for-all the sender alone.
    - The match's channel ("All") reaches every player of the match, as in any mode.
    - The squad channel is the lobby squad's, whatever its members play: squad mates read each
      other's squad lines while they are opponents here, and the HUD keeps a squad's tab. Not
      decided otherwise.
  - The options a client is sent say so twice, and each check wants both or neither
    (`static_info::check_team`, `srp_validate::messages::options` in the client too): every
    place's team its own side, and srp's entry tag 3 with the kills that win (u16).
- **Kills decide everything:**
  - The native kd rule counts the first kill reaching `kills_to_win`, including its victim's
    death, then ignores further death events. It also ignores events at or after the exact
    time limit. The counters themselves serialize the terminal standing: rollback, late join
    and replay restore it with the world, without a process-local winner flag.
  - The server ends the match when a trusted snapshot's kd rule shows a player with
    `kills_to_win` kills (`rules::ffa_finished`), after the usual end delay, or at the time limit.
    The first terminal trusted snapshot owns its results throughout that delay.
  - The winners are everyone with the most kills, at least one (`rewards::Winners::MostKills`).
    Ties share the win.
  - The results screen and the Tab list rank by kills, then score, then fewer deaths, then place.
  - The score itself is the game's, as in every mode: 10 a kill, 5 an assist. Team Deathmatch's
    three times a kill is mode 4's alone.
- **Pay:** as TDM: the score's pay and win bonus. Tied leaders each earn a win. With two or more
  humans in the match, repeated kills of one opponent are held to the limit of every mode
  (`kill_cap.md`), since 2026-12-22.
  No team-balance rating change. (Its Elo gain for the winners went with the
  rating, 2026-12-08.)
- **Players:** as many as a match of two teams of the same room: its members who can play (an open
  room's 8 a side, 16; a private room's 10 a side, 20), late joiners while a side has room
  (`play::late_rule`), and never more than a match's 20 places (`match_msgs::MAX_PLAYERS`, the
  match server's create and join), sides 4 to 23. No limit of its own. No minimum: two
  play a duel, and a private room's owner may start alone.

## Spawns (the free-for-all exe patch)

A match's first spawn and every respawn go through the same respawn tick, so both are these.

- **Points:** only the map's team-2 points: 0.31a2's mode-6 points, added to each map's own
  project, the copy of TDM's (`scripts/ffa-mode`). The teams' points the copy keeps are never a
  free-for-all's.
- **Choice,** for each player due at a tick, in the tick's order:
  - every point that passes the game's clear test (no other player within its
    enemy radius: 20 m on every map), and has no point already assigned
    at this tick inside that radius, enters the pool in map order;
  - closer when few ("Closer when few", below): the pool, nearest to a living player first (from
    30 m), is cut to its nearest max(3, ceil(pool x players / 10)); a match of 10 players or more, or one
    with nobody living, keeps the whole pool in map order, without favouring greater distance;
  - a wrapping u32 integer mix of match milliseconds and player place picks
    the pool index. Mixing before modulo avoids locking regular respawns
    to a subset of points. It needs no persistent random state;
  - with no safe point, choose among the five best-separated points from the
    nearest living player or spawn already assigned at this tick, using the
    same mix. Equal ranks keep map order; smaller maps use all their points;
  - neither offers the player's last two points ("Never the last two", below).
- **Closer when few** (the owner, 2026-11-15: "I want when there are not many people for spawns to
  be closer"): with 2-4 players on a map of 50-70 points the whole pool put them far apart, running
  round an empty map.
  - What stays: the clear test (20 m), the tick's separation, the last two, the crowded fallback,
    the turn (no unsynchronized randomness).
  - Order: the pool's points by the squared distance to the nearest living player (any other: in a
    free-for-all every one is an enemy), nearest first, equal ones by the point's index; the
    points 30 m away or more before the nearer ones (the owner, 2026-11-23, of "still 20 m away":
    "change it to 30m"), these the farthest first, so a 20-30 m point only when too few are 30 m
    away. The clear test and the maps' radius stay 20 m, and a full match is as before.
  - How many: the nearest max(3, ceil(pool x players / 10)), at most the pool; players are the
    places in the match (the world core's active places, `[rule+134h]+18FD8h`: the core the
    respawn tick asks each place's player of, world state, so every game, late joiner and replay
    counts alike). 2 players on a pool of 50: the nearest 10; 4: 20; 8: 40; 10 or more: all.
  - All of them (10 players or more), or nobody living (the match's start, or everyone dead at
    once): the whole pool in map order, the very point of before.
  - Tuned offline (mine; a sketch, not in the repo) on the team-2 points of a rev-61 content
    build: the others alive, each within 15 m of a random spawn; the median distance from a
    respawn to the nearest living enemy, before -> now (of the 20 m order, before the 30 m one):

    | Map (points) | 2 players | 4 | 8 | 16 |
    |---|---|---|---|---|
    | Rudnya (60) | 81 -> 36 m | 49 -> 32 | 35 -> 32 | 28 (same) |
    | Training Camp (47) | 36 -> 24 | 27 -> 23 | 23 -> 22.5 | 21 (same) |
    | Vostok (75) | 58 -> 29 | 40 -> 27 | 31.5 -> 29 | 28 (same) |
    | Experimental Pool (28) | 40 -> 25 | 28 -> 23.5 | 23 -> 22.7 | 15 (same) |

    Divisor 12 (the first try): two players at 23-34 m; 8: 24-39 m, but no change from 8 players
    on. 10, chosen: two players at 24-36 m (the small dense maps at the 20 m radius's edge), a
    little closer up to 9, no change from 10 on. The minimum of 3 does not bind on these maps
    (their pools are larger); it keeps a choice when few points are clear.
  - Release impact: a simulation change of patch 142, Free for All only (simulation_changes.tsv
    `next`); no world-format change. Offline only (Rust tests, the Unicorn check); not played. To
    try in a game: a Free for All of two players, respawns near the other one (just past 30 m).
- **Never the last two** (the owner, 2026-11-15: "players never repeat their last 2 spawns"): a
  player's respawn point is never one of the two points he last spawned at.
  - When: every spawn of a free-for-all, the first included; the clear pool and the crowded
    fallback alike: the pool leaves them out, the fallback is the five best-separated less them.
  - Who: each player by his own last two, a point by its index in the map's team-2 group.
    Players spawning at the same tick each by his own.
  - Fallback: only when that leaves no point at all (a map of one or two points) may one of
    them be taken; there they are offered again as before.
  - Starts empty: at a player's first spawn of the match. A place entered (a new player in it,
    or one back after leaving) starts empty too: the respawn rule's on_player_entered_match, at
    the same tick in every game.
  - Late joiners: the history is the world's, 40 bytes after the respawn rule's own (each place
    its latest point and the one before; snapshot_rules.md §2.3), so a late joiner, a resync and
    a rollback load it with the rest and choose as the others. Nothing the game kept named the
    point (client_patch.md, "Free for all (patch 142)"). The server and the game's world check
    read the 40 bytes; a free-for-all world without them is refused.
  - Replays: the worlds a replay holds (its chunk 3, replay_watch.md) carry it too, so a replay
    chooses as the match did. Replays recorded before it are refused (simulation_changes.tsv
    `next`).
  - Release impact: a simulation and world-format change of patch 142, Free for All only: the
    exe and the match server (srp-validate) of the same release. Team Deathmatch and every other
    mode: bytes and choices unchanged. Offline only (tests, the Unicorn check); not played. To try
    in a game: a Free for All with one or two players, many respawns (the suicide key), never at
    either of the last two points.
- **Deterministic:** the same synchronized inputs give clients, late joiners
  and replays the same result. TDM retains the game's selection.
- **Protection:** 2 s on every team-2 point (`PROTECTION` in `scripts/ffa-mode/make_edits.py`;
  the exe reads the key as whole seconds). TDM's own points keep theirs (`maps.tsv`
  `spawn_protection_s`, teams 0 and 1 only).
- **No ammo crates** (the owner, 2026-11-12/13: "there should just be no ammo crates", "then noone
  can resupply"): content edit `no-ammo-crates-1` removes every ammo crate (its resupply zones,
  decal, collision and models) from the free-for-all's own projects. Team Deathmatch keeps its
  crates. No exe rule. The ammo a player has is his kit's at the spawn, and what he picks up.
- **Checked against 0.26g's collision** (`scripts/ffa-mode/check-points`,
  `scripts/ffa-mode/checked.tsv`): each 0.31 point is kept, nudged to the ground (under 0.43 m) or
  dropped (ground over 0.5 m off, body blocked, or no reachable floor).
- **Where a spawn may stand** (the owner, 2026-11-14: "there should be a rule that spawns are inside
  buildings or close to two walls or some cover", "and none at the perimeter"; his picks on
  Rudnya, `private/spawn-examples/rudnya-2026-11-14.tsv`, from the `where` lines of his game log,
  "see how most of them usually have cover"). check-points' `cover` module is the rule (its
  `cover` binary measures a map's spawns, given points and its floors); on the bullet collision
  (what stops shots and sight) round the spawn's feet:
  - cover, any of three: a roof (collision straight up within 6 m of the feet); a corner (two
    walls within 2.5 m, at 1.6 m up, what hides a standing player, their faces 60° or more
    apart); a side (collision within 2.5 m at 0.9 m up, what hides a crouching player, over an
    arc of 75° or more);
  - past the perimeter band: deeper than 10 % of the deepest point's depth in the walkable area
    (to_center's measure, below; on Rudnya 6.6 m of 66.5 m). The move to the centre's 30 % band
    holds 16 of the picks.
  - Calibrated on the first 46 picks: 44 have cover (39 and 40, on a flat roof, have nothing
    within 2.5 m); 44 are past the band (21, 1 m from the outline, and 25, 6.2 m, are not). Of a
    sample of Rudnya's walkable floors (one in 4 m in plan and 3 m in height, 2,618) 36 % have
    cover; open ground has none. His 10 later picks (47-56) all hold both parts. The owner: "it is
    fine that not all hold".
  - Every Free for All map's spawns as main had them on 2026-11-14 (the same in each weather),
    cover / past the band / both, of all: Rudnya 10 / 16 / 5 of 28 (before its picks, below),
    School 9 / 15 / 6 of 26, Vostok 17 / 15 / 10 of 24, Chemical Plant 19 / 19 / 9 of 30,
    Tarakanovsky Fort 19 / 15 / 12 of 24, Mamayev Kurgan 12 / 17 / 6 of 25, Vector Laboratory
    25 / 20 / 16 of 29, Cologne 19 / 20 / 16 of 23, London 20 / 26 / 15 of 32, Experimental Pool
    15 / 17 / 9 of 24, Military Warehouses 11 / 19 / 6 of 24, Training Camp 9 / 26 / 9 of 26 (its
    area measured from every spawn of the project, the fence's outside too), Vostok v0.11
    16 / 15 / 10 of 22, Chemical Plant v0.11 11 / 14 / 3 of 22, Vostok v0.21 13 / 15 / 7 of 22,
    Mamayev v0.21 11 / 19 / 8 of 22, Rudnya v0.69 13 / 16 / 7 of 22.
- **No spacing between spawns** (the owner, 2026-11-14, of the 12 m the tools kept between solo
  spawns: "we don't need this rules at all", "spawns can be as close as possible, the only thing that
  matters is whether people can spawn close to each other"). Points may stand as close together as
  they like: no spawn tool or check refuses or drops a point for being near another. Where a tool
  chooses among candidates (to_center, central, ported, the STALKER maps' ffa-points, a roof spawn's
  place) it still takes the farthest from those it has first, with no minimum. What keeps players
  apart is the respawn's own choice ("Choice", above: a point with a living enemy, or a point given
  at the same tick, within its enemy radius, 20 m, is not chosen; patch 142's crate `ffa-spawn`
  measures the same-tick one in 3D), which stays as it is. The lists made before (the 0.31 points'
  move to the centre, London's, the ports', the STALKER maps') were made 12 m apart (Training Camp
  8 m in 3D) and stay as they are.
- **Rudnya at the owner's picks** (2026-11-14: "I can give you many examples with ~where"; "for
  49, 8, 10 and 42 we need spawn points on top of those builings (roofs)", "those are silly spawn
  points usually unreachable, but they make sense in general"). Content edit `ffa-rudnya-picks-1`,
  from `scripts/ffa-mode/rudnya-picks.tsv`, made by check-points' `picks` (its doc is the rule) and
  `make_picks_edits.py`, in level_01's three `<weather>_8` projects:
  - All 56 of his places, each put on its ground by the spawn check (0 to 16 cm), however near one
    another. 2 m from harmful zones, but 45, 1.49 m from the swamp anomaly's damage zone (the owner:
    "45 can stay too"; `picks --harmful-ok 45`, the one exception). Facing as he faced: the
    rotation's y is minus the `where` yaw (`where` turns +z towards +x, the engine's rotation_y
    the other way; `mapdata::math::heading`). 52 of the 56 hold the rule (21 and 25 are in the
    band, 39 and 40 have no cover).
  - The first 28 take the places of point_ids 43-70 (position and rotation only), 28 are new points
    71-98; new points copy the first solo spawn (20 m exclusion, 500 ms protection, no zones).
  - Roof spawns 99-102, on the roofs of the buildings at picks 49, 8, 10 and 42: the roof nearest the
    pick (open-sky floors of a walk grid of every floor round it, joined by walking, 2.2 m or more
    over the pick), a floor 1 m from its edges sloping under 20° (35° where it has none: the
    pitched roofs), body clear, a way down by the walk model (drops of 5 m at most) to a floor
    players walk, of those the farthest in plan from every other spawn; facing the longest view.
    The building at 18 ("similar for 18 building") has none: its roof, 8 m over 18's floor, has no
    way down within 5 m drops, and its lower roofs no flat, clear floor.
  - 28 -> 60 points. After `ffa-protection-ms-1`, before `ffa-cover-maps-1`.
  - Checked (2026-11-14): `release/build-content 59`, a quick build (patch sha256 `72f2a0a6...`,
    server data `c7ebbddd...`): the 60 points read back as rudnya-picks.tsv has them in all three
    weathers, the other 30 Free for All projects' spawns as before; the released map test passes
    on its server data. Offline only: not played, not released.
  - Review renders: `private/renders/ffa-spawn-cover/` of the main checkout.
- **Experimental Pool at the owner's picks** (2026-11-14, the same session as Rudnya's: 28 `where`
  places, `private/spawn-examples/pool-2026-11-14.tsv`). Content edit `ffa-pool-picks-1`, from
  `scripts/ffa-mode/pool-picks.tsv` (`picks --as-stood 12 --project v010b_cs_mp_bath/day_8`, no
  roofs asked) and `make_picks_edits.py pool`, in its own project only; Pool's point ids count anew
  in each team (team 2: 0-47 after `ffa-cover-maps-1`):
  - All 28 of his places (the owner, of the picks the checks dropped: "keep all my positions"),
    on their ground (pick 28 lowered 7 cm), facing as he faced, in the places of point_ids 0-27
    (position and rotation only); 27 hold the rule (20 has no cover). The 20 left over, 28-47, go:
    48 -> 28 points. After `ffa-cover-maps-1`.
  - Pick 12 (9.461 9.658 26.795) stays where he stood (`picks --as-stood`): the check's collision
    has no floor under its centre (he stood, eye 1.45 m over his feet) but one 0.83 m below, where
    a body meets collision 0.31 m from its axis at 0.65 m: most likely he stood on the edge of
    something 0.83 m high beside the point.
- **School at the owner's picks** (2026-11-14, the same session: 49 `where` places,
  `private/spawn-examples/school-2026-11-14.tsv`). Content edit `ffa-school-picks-1`, from
  `scripts/ffa-mode/school-picks.tsv` (`picks --harmful-ok 7,8,15,45,46,48,49 --as-stood 17
  --project level_02/<weather>_8` for day, evening and rain) and `make_picks_edits.py school`, in
  its three own projects:
  - All 49 of his places ("keep all my positions"), on their ground, facing as he faced, in the
    places of point_ids 30-78 (position and rotation only); 48 hold the rule (39 has no cover). The
    3 left over, 79-81, go: 52 -> 49 points. After `ffa-cover-maps-1`.
  - The owner's against the checks, the same in the three weathers: 7 and 8 (1.92 and 1.27 m from
    `stalactite_radiation`), 15 (1.15 m from `fruit_toxic_cloud_lvl4`), 45, 46, 48 and 49 (inside
    `fruit_toxic_cloud_lvl5`, the low corners), kept by `--harmful-ok` as Rudnya's 45; and 17 where
    he stood (as Pool's 12: no floor under its centre but one 0.87 m below, there collision 0.20 m
    from the body's axis at 0.65 m).
- **Vostok at the owner's picks** (2026-11-14, the same session: 73 `where` places,
  `private/spawn-examples/vostok-2026-11-14.tsv`; "also for vostok also all"). Content edit
  `ffa-vostok-picks-1`, from `scripts/ffa-mode/vostok-picks.tsv` (`picks --project
  level_03/<weather>_8` for day, evening and rain; no pick needed `--harmful-ok` or `--as-stood`)
  and `make_picks_edits.py vostok`, in its three own projects:
  - All 73 on their ground (0 to 37 cm), facing as he faced, however near another (21 and 63, 29
    and 45 are under 1 m apart): the first 48 in the places of point_ids 22-69 (position and
    rotation only), 25 new points 70-94, copies of the first solo spawn (20 m exclusion, 500 ms
    protection, no zones). After `ffa-cover-maps-1` and the other picks lists.
  - A roof spawn, 95, on the long building at pick 13 (the owner: "set one spawn on top of the
    building where 13 is"; `picks --roofs 13 --stranded-ok 13`): at -61.943 13.519 -19.574, its
    floor 3.5 m over 13's, 10.9 m from it in plan, flat (1°), facing the longest view. The roof
    has no way down within the walk model's 5 m drops and is not reached on foot: placed anyway,
    as he asked (`--stranded-ok` takes the nearest roof with a flat, clear floor without one).
  - A roof spawn, 96, on the checkpoint (the owner, 2026-11-15, standing in it on v0.21 at
    24.563 0.912 30.789: "we want the spawn on top of the building those coords have", "to all
    vostok maps"; `picks --roof-at`, a roof spawn at a place that is no pick): on its slab at
    21.938 5.64 28.664, facing the longest view, down by the porch or a 4.9 m drop. It stands on
    the collision of "Vostok's roofs" below. 48 -> 75 points.
  - 58 hold the rule; 2, 3, 23 and 38 have no cover, 21, 22, 58-63 and 68-70 are in the perimeter
    band (5.7 m): kept as his.
- **Vostok's picks on its ports** (the owner, 2026-11-14: "all of my spawns most likely can be
  reused on 0.11 and 0.21 maps"). Both ports share native Vostok's world coordinates: the site's
  maps.json gives the three the same bounds (v0.11's minimap 0.23 m off in x only), and the picks
  land where they did: v0.21 68 of 71 at the native height (the rest within 12 cm), v0.11 63 of
  71 (within 33 cm). He did not stand on the ports, so `--as-stood` does not apply there; `picks
  --shift 1.5` moves a pick the checks drop to the nearest place within 1.5 m that passes them,
  else it stays out (none found one). Each in its port's own `day_8` project:
  - v0.21 (`ffa-vostok-v021-picks-1`, `v021d_level_03/day_8`): 71 of 73, the first 44 in point_ids
    22-65, 27 new 66-92; 67 and 68 out (inside the rust anomaly's `gas_damage_zone` there). The
    roof spawn at 13, 93, lands on the same roof, on it as drawn (13.45; before the roofs' list on
    the ceiling plane at 13.2), here with a way down on foot; the checkpoint's roof spawn, 94,
    where native Vostok's is. 44 -> 73 points.
  - v0.11 (`ffa-vostok-v011-picks-1`, `v011e_level_03/day_8`): 71 of 73, the first 44 in point_ids
    28-71, 27 new 72-98; 71 and 72 out (no floor players reach within 1.5 m). The roof spawn at
    13, 99, with no way down within 5 m drops as native Vostok's (`--stranded-ok 13`; before the
    roofs' list the check found only the border box's top, 140 m up: of roofs as near, the lower
    is taken first); the checkpoint's roof spawn, 100, where native Vostok's is. 44 -> 73 points.
- **Rudnya's picks on Rudnya (v0.69)** (the owner, 2026-11-27: "can rudnya 69 use the same ffa
  spots as 26?", "note that geometry might have changed a bit"). Content edit
  `ffa-rudnya-v069-picks-1`, from `scripts/ffa-mode/rudnya-v069-picks.tsv` (`picks --shift 1.5
  --roofs 49,8,10,42 --harmful-ok 45 --roof-place ...` on `v069d_level_01/day_8`, map 169) and
  `make_picks_edits.py rudnya-v069`, in its own project only; after `ffa-cover-maps-1`, whose 44
  points it replaces.
  - The frame is native Rudnya's, with no offset or rotation: the 84 collision models placed once in
    both Team Deathmatch projects stand at the same place (0.000 m), the first collision under a
    4 m grid over native's play area is within 10 cm at 3,386 of 3,458 samples (the rest are props
    and roofs that 0.69d changed), and 32 of native's 43 Team Deathmatch spawns have a 0.69d spawn
    within 10 cm (the 43 stand within 13 cm of 0.69d's ground).
  - All 56 picks pass the checks there, none moved in plan (`--shift` found nothing to do): 51 at
    native's height, 1, 6, 23 and 38 up 5, 3, 19 and 8 cm, 13 down 1 cm; 45 1.49 m from the swamp
    anomaly as on native (`--harmful-ok 45`). The first 44 take point_ids 405-448 (position and
    rotation only), 12 new 449-460. 53 hold the cover rule (native 52: 25 is past the band here).
  - The four roof spawns, 461-464, stay at native Rudnya's places (`--roof-place <pick>=<x,y,z>`:
    the place on its ground, body clear, 2 m from harmful zones, a way down, the roof search's flat
    floor not asked): 49 on its roof 10 cm under native's stored height (native's is the walk
    grid's cell, 9.7 cm over its collision), 8, 10 and 42 at native's height within 6 cm, down by
    drops of 2.6, 1.8 and 2.7 m. The roof search alone (`--roofs` without `--roof-place`) keeps 49
    and 42 but puts 8 0.56 m in from its roof's edge, and 10 on the rock outcrop west of its
    building: 0.69d's roof there is a broken one sloping over 20 degrees with a 1.8 m step 1.5 m
    off (a hole or its edge), where native's lower part was a walk away.
  - Pictures of the moved picks and both places of roofs 8 and 10 (capture.py, map 169):
    `/mnt/toshiba/skhid-captures/rudnya-v069-ffa-2026-11-27/`.
- **Vostok's roofs** (the owner, 2026-11-15: "note that roof doesn't have collision so we want to
  add it", "we also added one spawn on top of another roof which doesn't have good collision too",
  "to all vostok maps"). Content edit `ffa-vostok-roofs-1` (`scripts/ffa-mode/
  make_vostok_roofs_edits.py`), before the three Vostok picks lists, in Free for All's own
  projects only: boxes of 0.26g's unit walker primitive (`editor/walker_collision`, scaled by its
  half extents; cgroup 2, cmask 4), their tops on the roofs as the models' LOD0 meshes draw them.
  - The checkpoint (`kpp`, one model at one place on the three maps): its walker mesh had no roof,
    its bullet mesh has one, so a player spawned there fell to its floor. Three boxes: the slab
    (5.64), the lower east part (5.0) and the porch's slope west of the slab (4.27 to 4.75). The
    east part's rafters (0.3 m wide, 0.56 m high) stay walked through.
  - The long building (`hospital`), v0.21 and v0.11: their walker mesh has the top floor's ceiling
    plane (13.21, the roof is drawn at 13.45) in two strips and nothing between or beyond them, so
    a player stood 0.24 m in the roof and fell through it off a strip. Three boxes cover what
    native Vostok's walker roof covers, but the part broken round the tree; native's is right.
  - Only where a roof is drawn (the owner, 2026-11-15: "only collission where there is roof").
    v0.11's fence behind the checkpoint ends at the roof's height (5.6), where native Vostok and
    v0.21 have their boundary plane to 13.2; it gets no wall.
- **Mamayev Kurgan v0.21 at the owner's picks** (2026-11-15: 66 `where` places,
  `private/spawn-examples/mamayev021-2026-11-14.tsv`; "just mine for all maps"). Content edit
  `ffa-mamayev-v021-picks-1`, from `scripts/ffa-mode/mamayev-v021-picks.tsv` (`picks --harmful-ok
  20,21,57 --project v021d_level_06/day_8`) and `make_picks_edits.py mamayev-v021`, in its own
  project only (native Mamayev's untouched):
  - All 66 on their ground (0 to 21 cm), facing as he faced, however near another (34 and 35 are
    0.48 m apart): the first 44 in point_ids 20-63 (position and rotation only), 22 new 64-85,
    copies of the first solo spawn (20 m exclusion, 500 ms protection, no zones). 44 -> 66 points:
    only his.
  - The owner's against the checks: 20 and 21, 1.45 and 1.62 m from `acid_soft_damage_zone`, and
    57, 0.04 m from `fire_soft_damage(1)`. 41 hold the rule; 25 have no cover or stand in the
    perimeter band, kept as his.
- **Mamayev Kurgan at the owner's picks** (2026-11-15: 68 `where` places on day_8,
  `private/spawn-examples/mamayev026-2026-11-15.tsv`). Content edit `ffa-mamayev-picks-1`, from
  `scripts/ffa-mode/mamayev-picks.tsv` (`picks --harmful-ok 17,30,31,55,57 --project
  level_06/<weather>_8` for day, evening and rain) and `make_picks_edits.py mamayev`, in its three
  own projects:
  - All 68 on their ground (0 to 41 cm), facing as he faced: the first 50 in point_ids 30-79
    (position and rotation only), 18 new 80-97, copies of the first solo spawn. 50 -> 68 points:
    only his.
  - The owner's against the checks: 17, 30 and 31, 1.01, 1.77 and 0.17 m from `fire_soft_damage`,
    and 55 and 57, inside and 1.44 m from `frogs_damage_zone`. 35 hold the rule; 33 have no cover
    or stand in the perimeter band, kept as his.
  - Six more (2026-11-16, on evening_8 once the tunnel roof opened, `level06-tunnel-top.md`:
    `private/spawn-examples/mamayev026-tunnel-2026-11-16.tsv`): content edit
    `ffa-mamayev-tunnel-picks-1`, after `level06-tunnel-top-1`, from
    `scripts/ffa-mode/mamayev-tunnel-picks.tsv` (`picks --as-stood 3 --project
    level_06/<weather>_8`, its moved rows: the places, not their point ids), new points 98-103
    after 97, copies of point 30. One on the west hill, three on the roof, two at the west edge;
    all on their ground and 2 m from harmful zones but 3, kept as he stood over a seam of the roof
    (the floor the check finds is 2.93 m below); all fail the cover rule, kept as his. 68 -> 74
    points.
- **Training Camp at the owner's picks** (2026-11-15: 47 `where` places on day_8, "i also set
  spawns", `private/spawn-examples/training-camp-2026-11-15.tsv`). Content edit
  `ffa-training-camp-picks-1`, from `scripts/ffa-mode/training-camp-picks.tsv` (`picks --as-stood
  13,25,26,27,28,44,45,46,47 --project v010b_cs_training_camp/day_8`) and `make_picks_edits.py
  training-camp`, in its own project only, after `training-camp-arena-1`, `ffa-cover-maps-1` and
  `training-camp-fires-1`:
  - All 47 facing as he faced, in point_ids 0-46 (position and rotation only); 47-51 go. 52 -> 47
    points: only his, none of the planner's raised places or the cover rule's (`stalker-ffa.md`).
  - All on raised floors, 4.8 to 28.5 m up (the base's ground is at about -1 m): none on the
    ground. 38 on their floor (0 to 20 cm). The owner's against the checks: 13, 25-28 and 44-47
    where he stood, on the middle island under the hub (25, 26, 27, 44, 45, 46) and three small islands
    (13, 28, 47), floors the walk model (1.3 m jumps, 5 m drops) does not reach from the other
    spawns, so no way down is checked there. Every one body clear, 2 m from the bonfires' fire
    zones and inside the fence (the nearest 4.1 m from it); 37 hold the rule, 10 have no cover,
    kept as his.
- **Points nobody can leave** (2026-12-22). Content edit `ffa-no-way-off-1`, last of the lists, takes two solo
  spawns out; the others keep their point ids, places and order:
  - Training Camp's 12 at (-0.42, 17.61, -8.18), 47 -> 46 points: a closed island. Flown with the
    port of the client's body from its 216 edge floors (22,464 walks off, and three kinds of jump),
    nothing comes to rest on the nearest floor that leads on, (5.0, 13.8, -13.4). The softest landings
    are 7.1 m down at 11.3 to 11.8 m/s: badly hurt (falls hurt from 9.9 m/s and kill from 12.2). The
    ground is 16.5 m down. Eleven walks came down nearly unhurt after grazing a steep face: chance,
    not a way.
  - Vostok's 95 at (-61.94, 13.52, -19.57) in day, evening and rain, 75 -> 74 points: the
    `hospital` model's own walls for bodies (walker collision, nothing drawn) stand 7.6 m over the
    roof all round it, the part broken round the tree included. None of 278,712 walks and jumps from
    its 480 edge floors gets off.
  - Every other solo spawn of the ten maps the bots played then (levels 1-8 by day, Experimental Pool, Training Camp) has a way
    to the ground its map's spawns share, on the bots' own grid. Vostok v0.11's roof spawn, 99, stands on the same
    building's roof; it was not flown and stays.
- **London at the owner's picks** (2026-11-16: 50 `where` places on day_8,
  `private/spawn-examples/london-2026-11-16.tsv`). Content edit `ffa-london-picks-1`, from
  `scripts/ffa-mode/london-picks.tsv` (`picks --project level_09/day_8`) and `make_picks_edits.py
  london`, in its own project only, after `ffa-center-1`, `ffa-london-underpass-1` and
  `ffa-cover-maps-1`:
  - All 50 facing as he faced, in point_ids 20-69 (position and rotation only); 70-83 go. 64 -> 50
    points: only his, none of the centre move's, the underpass list's or the cover rule's left.
  - 19 on the rotunda's second storey (14.06; 1-14, 43-47), 20 on the street and mounds (5.7 to
    11.0; 15-28, 40-42, 48-50) and 11 in the underpass (0.58 to 1.27; 29-39); none on the third
    storey.
  - Every one on its ground (0 to 9 cm: 15, 21, 31, 40 and 48 lowered), body clear, 2 m from
    harmful zones, and every one holds the spawn rule: no override needed.
- **Fire Station at the owner's picks** (2026-11-16: 42 `where` places on day_8,
  `private/spawn-examples/fire-station-2026-11-16.tsv`). Content edit `ffa-fire-station-picks-1`,
  from `scripts/ffa-mode/fire-station-picks.tsv` (`picks --project v010b_cs_mp_firestation/day_8`)
  and `make_picks_edits.py fire-station`, in its own project only, after `ffa-stalker-2`:
  - All 42 facing as he faced, in point_ids 0-41 (position and rotation only); 42-47 go. 48 -> 42
    points: only his, none of the spawn rule's left.
  - Every one on its ground (0 to 22 cm: 6, 9 and 24 lowered), body clear and 2 m from harmful
    zones; 39 hold the spawn rule, 18, 31 and 34 have no cover, kept as his. 16 and 28 stand
    0.35 m apart, both kept.
  - 2026-11-27, nine more (43-51;
    `private/spawn-examples/fire-station-2026-11-27.tsv`: the 42 and the 9, as the list is made
    again from the projects the rows above it leave): the list retuned, 42-47 his 43-48 in the
    points the list removed before, 49-51 new points 48-50 (copies of point 0: 20 m exclusion,
    500 ms protection; named `ffa_fire_station_<id>`, the team named with the id: the STALKER
    maps count point ids anew in each team). 48 -> 51 points. All nine on their ground where he
    stood, body clear, 2 m from harmful zones; 44, 46 and 48 have no cover, kept as his. 43 stands
    2.2 m from 6 (0.8 m lower, facing within 3 degrees of it) and 45 2.4 m from 30 (facing within
    1 degree): near, both kept as every pick; the others 4.5 m or more from any spawn.
- **London (v0.32) at the owner's picks more** (2026-11-27: 26 `where` places on
  `v032a_level_09/day_8`, `private/spawn-examples/london-v032-2026-11-27.tsv`). Content edit
  `ffa-london-v032-picks-1`, from `scripts/ffa-mode/london-v032-picks.tsv` (`picks --add --shift
  1.5 --project v032a_level_09/day_8`, on the project as players have it) and `make_picks_edits.py
  london-v032` (its `Map` `adds`), after `ffa-london-v032-1`, which makes the project; Free for
  All has only that weather (map 163):
  - All 26 facing as he faced, as new points 70-95 after the 50 there (`--add`: those stay as
    they are), copies of point 20 (20 m exclusion, 500 ms protection, its int ally radius 1, as
    the 50). 50 -> 76 points, within the respawn's 128 (exe patch 142).
  - Every one on its ground (0 to 12 cm: 13 lowered), body clear, 2 m from harmful zones; 24
    0.75 m off his place (his has no floor the walk grid reaches from the other spawns; `--shift`
    found the nearest that does, at his height). 19 of them hold the spawn rule; 6, 10, 16, 17, 22
    and 24 stand in the perimeter band and 19 has no cover, kept as his. Each 4.1 m or more from
    any other spawn and 14.7 m or more from the 50 there: places the 50 left empty.
- **Chemical Plant at the owner's picks** (2026-11-16: 97 `where` places on day_8,
  `private/spawn-examples/chemical-plant-2026-11-16.txt`). Content edit
  `ffa-chemical-plant-picks-1`, from `scripts/ffa-mode/chemical-plant-picks.tsv` (`picks --project
  level_04/<weather>_8` for day, evening and rain; no pick needed `--harmful-ok` or `--as-stood`)
  and `make_picks_edits.py chemical-plant`, in its three own projects, after `ffa-center-1` and
  `ffa-cover-maps-1`:
  - All 97 facing as he faced: the first 60 in point_ids 75-134 (position and rotation only), 37
    new 135-171, copies of the first solo spawn (20 m exclusion, 500 ms protection, no zones).
    60 -> 97 points: only his, none of the centre move's or the cover rule's left.
  - Every one on its ground (0 to 14 cm: 26, 28, 44, 56, 84, 87 and 97 lowered), body clear and
    2 m from harmful zones, the same in the three weathers; 1.5 to 12.7 m up.
  - 52 hold the spawn rule; kept as his: 17, 18, 23, 25, 26, 41, 82, 83, 84 and 93 have no cover,
    1, 2, 4, 5, 7-12, 19-21, 54, 56-58, 62-65, 68, 69, 73, 76, 77, 79, 86 and 97 stand in the
    perimeter band (6.1 m), 24, 66, 67 and 70-72 both. 89 and 91 are 0.2 m apart in plan, on
    floors 4 m apart.
- A map more is a row of `MAPS` in `make_picks_edits.py`, its picks TSV and its content row.
- **Half the perimeter spawns in the centre** (the owner, 2026-11-13: "I would remove half spawns
  on perimeter", "almost on all maps", "and put them in the center"; he approved the reviewed
  proposal for all 16 maps below; Training Camp has its own, `stalker-ffa.md`). Content edit
  `ffa-center-1`, from `scripts/ffa-mode/center.tsv`, made by check-points' `to_center` (its doc
  is the rule) and `make_center_edits.py`:
  - The walkable area: the reachable standing floor of the map's walk grid, on a 2 m raster,
    closed by a cell and its holes filled. A point's depth is its distance from that outline.
  - Perimeter: a solo spawn within 30 % of the deepest point's depth. Taken in angle order round
    the area's centroid, every other one moves (the phase leaving the smaller largest gap).
  - Centre: at least 50 % of that depth, joined to the deepest point. Where it cannot take them
    all at 12 m, 5 % wider at a time: Tarakanovsky Fort 45 %, Vector Laboratory 40 %, Experimental
    Pool 35 % (its middle already had 9 spawns).
  - Each moved spawn keeps its point id, name, radius and protection; only its position and
    rotation (`[0, yaw, 0]`) change, to a place with the same checks as London's central points:
    reachable standing floor, clear body, harmful zones 2 m away, a walkable 6 m facing, 12 m from
    every other solo spawn (the nearest new one is 12.2 m away, on the Pool). Spawn counts are
    unchanged.
  - Moved (of the perimeter's): Rudnya 14/28, School 11/23, Vostok 9/18, Chemical Plant 14/28,
    Fort 9/19, Mamayev 11/22, Vector Laboratory 11/22, Cologne 7/15, London 8/16, Vostok v0.21 8/16,
    Mamayev v0.21 6/12, Vostok v0.11 7/15, Chemical Plant v0.11 9/18, Rudnya v0.69 10/20,
    Experimental Pool 7/15, Military Warehouses 7/14: 148 a map's worth; levels 1-8 the same in
    their three weathers (same points and geometry), 320 moved entries.
  - Cologne is a bridge: its centre is the bridge's middle lanes, not the middle of its length.
  - London's rotunda (the owner, 2026-11-13: "london shouldn't have spawns on the third floor"): the
    move had put ids 38 and 39 on its third storey (floor at 17.92; in the walk grid reached only by
    a jump from the second, and left by a drop). `to_center --below 14.5`, on the projects with the
    move applied, re-places only the solo spawns above that height, in the centre and not above it:
    both stand on the second storey (14.06) now, about 2 m in plan from where they were. Its levels:
    the underpass (0.7, a basement), the ground (the street at 6, mounds to 10 at its closed drum,
    no floor slab at 6 or 10), the second storey (14.06, the donor's four points; walked onto from
    the mounds) and the third (17.92, no spawn). No other London spawn is above a second storey
    (id 41 is on one, 9.56 over 6.33). Review renders: `private/renders/london-ffa-floors/`.
  - The free for all's own `<weather>_8` projects only; Team Deathmatch's are not named.
  - Review renders (before/after per map): `private/renders/ffa-spawns-to-center/` of the main
    checkout.
- **Every map by the spawn rule, twice the spawns** (the owner, 2026-11-14, on his Rudnya picks: "I
  want you to ... try this on other maps"; then "let's make other maps have x2 spawns too"): content
  edit `ffa-cover-maps-1`, from `scripts/ffa-mode/cover-maps.tsv`, made by check-points' `to_cover
  --times 2` (its doc is the rule) and `make_cover_edits.py`, on every Free for All map but Rudnya
  (its own, from his picks), over the projects as every list before it leaves them; the last Free
  for All list (its new points copy the 500 ms of `ffa-protection-ms-1`, which addresses points by
  index):
  - A spawn stays where it is when it passes `cover` (above) and the spawn checks of the centre move
    (standing floor, body clear, harmful zones 2 m away), however near another spawn (the owner,
    2026-11-14: "spawns can be as close as possible, the only thing that matters is whether people
    can spawn close to each other": the respawn's 20 m enemy exclusion keeps players apart). Its
    facing: its own when a walkable 6 m and 8 m of view are ahead, else turned to a new spawn's. On
    London none stands above 14.5 (its rotunda's third storey).
  - Each other one keeps its point id, name, radii and protection and moves to a place that passes
    the same; new team-2 points that pass it make the count twice what it was: point ids after the
    project's highest (the STALKER maps' teams each count theirs from 0), copies of its first solo
    spawn (20 m exclusion, 500 ms protection, no team zones), named `ffa_cover_<point id>`. The
    places: the reachable standing floors past the band, one a 2 m cell and 2 m of height, facing
    the walkable heading that sees farthest (to 20 m), into the area on a tie; chosen one at a time,
    each the place that brings the inner area (past the band) nearest to a spawn in all, so it has
    places to spawn everywhere; no distance is kept.
  - Training Camp: its 26 stay exactly as they are (the owner's arena; 8 pass the rule, 14 have no
    cover and 4 are in the band, measured on the fenced area); 26 new ones on the ground inside its
    fence (`training-fence.tsv`; a floor under 1 m: its raised floors have their own rules, a way
    down and no roofs, catwalks or the hub's platform, which `to_cover` does not check), its area
    and band measured inside the fence.
  - The walk grid is seeded by the spawns and its box holds them all, so the map is measured again
    with the spawns where they moved or were added, and changed again, until every one stays and
    none is added (2 or 3 rounds).
  - Before -> after (kept / turned of them / moved / added): School 26 -> 52 (4 / 1 / 22 / 26),
    Vostok 24 -> 48 (10 / 2 / 14 / 24), Chemical Plant 30 -> 60 (9 / 3 / 21 / 30), Fort 24 -> 48
    (12 / 1 / 12 / 24), Mamayev 25 -> 50 (4 / 1 / 21 / 25), Vector Laboratory 29 -> 58
    (15 / 3 / 14 / 29), Cologne 23 -> 46 (16 / 7 / 7 / 23), London 32 -> 64 (15 / 5 / 17 / 32),
    Vostok v0.21 22 -> 44 (7 / 0 / 15 / 22), Mamayev v0.21 22 -> 44 (8 / 0 / 14 / 22), Chemical
    Plant v0.11 22 -> 44 (3 / 0 / 19 / 22), Vostok v0.11 22 -> 44 (10 / 0 / 12 / 22), Rudnya v0.69
    22 -> 44 (7 / 2 / 15 / 22), Experimental Pool 24 -> 48 (9 / 0 / 15 / 24), Military Warehouses
    24 -> 48 (6 / 0 / 18 / 24), Training Camp 26 -> 52 (26 / 0 / 0 / 26): every map its double, no
    shortfall (the smallest, Training Camp's ground inside the fence, had 308 places that pass).
    397 -> 794 a map's worth; levels 2-8 the same in their three weathers (same points and
    geometry): 519 changed and 759 new entries. The moved ones were in the band (108), had no
    cover (121) or a harmful zone within 2 m (7).
  - Only the free for all's own `<weather>_8` projects; Team Deathmatch's are not named.
  - Checked (2026-11-14): `to_cover` on a quick build of revision 59 with the list keeps every solo
    spawn of the 30 projects as it is, in one round (Training Camp's 26 new ones all pass); every
    solo spawn has 20 m exclusion and 500 ms; the released map test passes on its server data with
    the doubled counts. Offline: not seen in the game, not played.
  - Review renders (before/after per map, a contact sheet): `private/renders/ffa-spawn-cover-maps/`
    of the main checkout.
- **Crowding** (2026-11-13, an offline model of the built projects, not play): one player respawns
  while the N - 1 others live, standing either on random solo points (A) or anywhere in the box
  around them (B); the share of respawns with no safe point (the fallback), N = 16 / 20:
  Cologne (level_08, 23 points in 165 x 38 m) A 7 % / 19 %, B 1 % / 7 %; Experimental Pool
  (v010b_cs_mp_bath, 81 x 73 m) A 1 % / 4 %, B 2 % / 9 %; Training Camp B 0.3 % / 2 %; Tarakanovsky
  Fort (level_05) and Mamayev v0.21 under 1 % at 20; every other map 0. At 10 every map was under
  0.2 %. Same-tick respawns and the dead are left out (both ways). Training Camp's figure is
  for its crater arena of revision 58 (29 points); the fenced one (26 points in 73 x 67 m, 24
  of them on its raised floors) is modelled in `stalker-ffa.md`, "The spawns".

## Maps

30 configs: levels 1-8 in their three weathers, London (day), and all five ported day maps. Only maps whose project has
team-2 points: a mode-8 config without them stops the server (`maps::MapMode::from_config`).

| Level | Weathers | Solo points (kept / donor, or authored) |
|---|---|---|
| level_01 Rudnya | day, evening, rain | the owner's 56 picks + 4 on roofs = 60 |
| level_02 School | day, evening, rain | 25 / 25, and the project's own one |
| level_03 Vostok Radar Station | day, evening, rain | 24 / 24 |
| level_04 Chemical Plant | day, evening, rain | 30 / 33 |
| level_05 Tarakanovsky Fort | day, evening, rain | 24 / 24 |
| level_06 Mamayev Kurgan | day, evening, rain | 25 / 26 |
| level_07 Vector Laboratory | day, evening, rain | 29 / 30 |
| level_08 Cologne | day, evening, prerain | 23 / 24 |
| level_09 London | day | 22 / 27 + 6 authored central points + 4 in the underpass = 32 |
| v021d_level_03 Vostok Radar Station | day | 22 authored |
| v021d_level_06 Mamayev Kurgan | day | 22 authored |
| v011e_level_04 Chemical Plant | day | 22 authored |
| v011e_level_03 Vostok Radar Station | day | 22 authored |
| v069d_level_01 Rudnya | day | 22 authored (60 of native Rudnya's since ffa-rudnya-v069-picks-1) |
| v044a_level_09 London (v0.42) | day, rain, evening | the owner's 20 picks (ffa-london-v042-1) |
| v021d_level_01 Rudnya (v0.21) | day, rain, evening | the owner's 40 picks (ffa-rudnya-v021-1) |
| v021d_level_04 Chemical Plant (v0.21) | day, rain, evening | the owner's 41 picks (ffa-chemical-plant-v021-1) |
| v069d_level_02 School (v0.69) | day | the owner's 49 native School picks (v069d-school-cologne-modes-1) |
| v069d_level_08 Cologne (v0.69) | day | native Cologne's 46 (v069d-school-cologne-modes-1) |
| v069d_level_03 Vostok Radar Station (v0.69) | day | 73 of native Vostok's 75 (v069d-school-cologne-modes-1) |

- `maps_dict` ids 46-60 and 154-163 retain their meanings; the five ports use
  164, 165, 167, 168 and 169 in table order. IDs 166/175 already belong to ports.
- `ffa-ported-1.json` follows `ffa-1.json`, cloning each port's final day TDM config
  and adding only team-2 points. These ports have no other TDM weather variant.
- The FFA projects are new files (33, one per FFA config's map); TDM's are unchanged.
- London (v0.42) (2026-11-27, `ffa-london-v042-1`, `make_port_ffa_edits.py london-v042`; `london-v042.md`,
  "Free for All"): maps_dict 503-505 (day, rain, evening), its configs and `<weather>_8` copies made
  by its own list as `ffa-stalker-3` makes Station's (mode 8, rules 93, 91, 94, 30 kills, icon 5, no
  ammo crates), the manifest's last row on its files; the owner's 20 picks as its points.
- Rudnya (v0.21) and Chemical Plant (v0.21) (2026-11-27, `ffa-rudnya-v021-1`, `ffa-chemical-plant-v021-1`,
  `make_port_ffa_edits.py rudnya-v021` and `chemical-plant-v021`), as London (v0.42): maps_dict 506-508
  and 509-511 (day, rain, evening), the next past London's, in no dictionary, list or `ids.tsv`.
  - His places: 40 on Rudnya's `evening_4` (map 265), 41 on Chemical Plant's `evening_2` (map 270).
    `picks --add --shift 1` on the three `<weather>_4` projects each gives the same rows in every
    weather, and Chemical Plant's `evening_2` the same as its `_4`s: one ground, one frame.
  - The new points copy the first team point without its base zones (the v0.21 ports' team points
    have them; each zone shape is taken out of the copy, as `ffa-ported-1` does).
  - Rudnya: each on its ground (0 to 49 cm: 1 0.49 m, where he stood over the floor; 16, 19, 30, 36
    lowered less), 17 and 29 0.25 m off his places (17: the walk grid does not reach it; 29: the
    ground 1.62 m under it), body clear, 2 m from harmful zones; 28 hold the spawn rule, 10, 26 and 40
    have no cover, 9 stand in the perimeter band, all kept. 5 and 6 are 1.42 m apart, both kept.
  - Chemical Plant: each on its ground (28 lowered 9 cm), body clear, 2 m from harmful zones; 19 hold
    the spawn rule, 2, 12 and 38 have no cover, 19 stand in the perimeter band, all kept; the nearest
    two 3.7 m apart.
- School (v0.69) and Cologne (v0.69) (2026-11-29, `v069d-school-cologne-modes-1`, `make_v069_modes.py`,
  with their Blackout), as London (v0.42) and by Rudnya (v0.69)'s rule (the owner, 2026-11-27: "can
  rudnya 69 use the same ffa spots as 26?"; each port is in its native map's world frame): maps_dict
  548 (School) and 550 (Cologne), the next past Cologne (v0.69)'s 543-546 with the two Blackouts 547
  and 549, in no dictionary, list, branch or open PR; their own projects `v069d_level_0{2,8}/day_8`,
  copies of the Team Deathmatch projects without their two base crates (Cologne's
  `logic/resupply/ammo_decal`, on team 0's crate but outside its folder, goes with it), the configs
  as London (v0.42)'s; the native map's Free for All spawns as team-2 points after the teams' (0.69d's
  own: School 377, Cologne 133 with ids 2-134), `picks --add --shift 1.5` on the Team Deathmatch
  project (`school-v069-ffa-picks.tsv`, `cologne-v069-ffa-picks.tsv`):
  - School: the owner's 49 picks of native School (`school-2026-11-14.tsv`, its `--harmful-ok` as
    native School's); all 49 kept on school-069d@13, 12 nudged onto the port's floor, 17 0.25 m off his
    place, 48 holding the spawn rule. (On school-069d@9, 3, 7, 28 and 29, in the building at x -5 to
    -13, z 78-82, had no floor the port's walk grid reached; on @13 they have.)
  - Cologne: native Cologne has no picks of the owner's; its live Free for All points (level_08/day_8's
    46 team-2 points as every row leaves them, `make_v069_modes.py --native-points`) all kept, 4
    nudged, all 46 holding the spawn rule.
  - The team points stay: the free-for-all's choice is of the team-2 group alone (patch 142, the first
    128).
- Vostok Radar Station (v0.69) (2026-11-29, the owner's yes the same day) by the same list and rule:
  maps_dict 552 (Free for All, `v069d_level_03/day_8`) with its Blackout 551; native Vostok's live
  Free for All points (level_03/day_8's 75 team-2 points: the owner's Vostok picks and its roof
  spawns), `picks --add` with no `--shift` (the owner: a point with no floor is dropped, not moved;
  `vostok-v069-ffa-picks.tsv`): 73 kept, 11 nudged onto the port's floor, 56 holding the spawn rule.
  Dropped: 37 at (-18.46, 23.46, -16.83) (the ground 0.58 m below it on the port) and 75 at
  (21.94, 5.64, 28.66) (4.41 m below: the checkpoint's roof slab, to which `ffa-vostok-roofs-1`
  gives native Vostok a walker collision, has none on the port: no list adds one there).

London also has six additional central spawns requested on 2026-11-12, recorded
in `scripts/ffa-mode/london-center.tsv`. The `central` authoring binary checks
actual London geometry within X [-35, 40], Z [-30, 30], with the same body,
hazard and facing checks as the ports, and at least 12 m horizontal spacing
from all 22 existing solo spawns and the other additions. `make_london_edits.py`
emits `ffa-london-center-1.json`, applied after `ffa-1.json`; existing points
and IDs remain unchanged. That made 28 solo spawns (32 with the underpass's, below).

Validation (2026-11-12): geometry generation checked 918 safe candidates on
278,660 navigation floors, followed by visual review of the floor/point plot.
The selected additions are at least 18.79 m from any existing or other new
solo point. `tools/check ffa-maps` passed (3 Rust tests, 6 Python tests, clean
Clippy; key `54c17651e96a`). Applying the source edit preserved all 42 existing
London records; original-executable relocation and zone lookup passed for all
48 final records, and native respawn loading passed for all 28 solo points.
The combined manifest quick build completed successfully; its packed London
project is byte-identical to the native-tested output. Local test patch SHA256:
`493042b814ae008661d83c84ee83733ceb8c88010cfb39491ce8069be0c07f53`;
server data SHA256:
`faa4629559db6c1a66de953b83a559ca61a50a15511026a409a125be91d389e3`.
This is geometry and native-loader validation, not an in-game playtest.
Installed this combined package into the isolated `local-clients-ffa` setup
and restarted FfaOne/FfaTwo/FfaThree. The server reports 30 playable maps and
all three processes are running; no central-spawn gameplay claim is made.
Nothing was released and the release revision is unchanged.

London's underpass (the owner, 2026-11-14: "put more points in basement there"; it had two, ids
21 and 24) has four more, ids 48-51: `scripts/ffa-mode/london-underpass.tsv`, made by
`central --region underpass` on the projects as every list before its own leaves them (28 solo
spawns), and `make_london_edits.py --region underpass` emits `ffa-london-underpass-1.json`, after
`ffa-center-1.json`.
- The underpass: the walk grid's floors whose ceiling is under the street (6 m): its floor at 0.7
  under the roundabout's plate at 4.73.
- The same body, hazard and facing checks, the facing along it: its 6 m ahead is the underpass's
  floor, and nothing is within 20 m in front.
- 12 m in 3D from every solo spawn and each other: in plan the rotunda's second storey (13 m up)
  and the street (5 m up) cover the whole underpass. The nearest spawn to a new one is 14.1 m
  away; the underpass takes six at most at 12 m.
- London has 32 solo spawns. Review renders: `private/renders/london-ffa-floors/`.

The ported layouts are explicit source in `scripts/ffa-mode/ported.tsv`, made by the
`ported` binary of `scripts/ffa-mode/check-points` and emitted by
`make_ported_edits.py`. It selects 22 points per project from reachable standing
navigation floors, using the same walker collision/body checks as the imported
0.31 points. Each point stays at least 2 m from harmful zone shapes, at least
12 m from another solo point, and faces a standing, walkable 6 m path using the
engine's yaw convention. Candidates remain within 12 m horizontally and 5 m
vertically of the established spawn footprint: the corresponding 0.26 FFA
layout, including Rudnya, so the newer map gets points across its play area
rather than only around its two team bases.
The target map's geometry, not the footprint's donor geometry, decides safety.
Mamayev fits 22 points at that spacing; the checks are not relaxed to add more.

The generated solo records have empty ally/enemy collision zones, including
older ports whose team spawns contain base zones. Their original team spawns
are unchanged. Missing radius fields in v0.11 are added to solo records only.
All map/config/point data reaches the server through the generated game data;
there is no runtime map table in code. These layouts have geometry validation
and spatial review; they still need multiplayer playtesting for balance.

## Where it is played

- **Rooms:** a mode of the pool, as Research is: in every room's default pool, a mode tick of the
  create window.
  - **The "FFA-only" room** (the owner, 2026-12-01): the lobby's own open room, always there,
    max level 15, whose pool is the free-for-all maps alone; entered by Join, never by Play
    (`rooms.md`, "The lobby's own room").
  - **A mode of the general pool, on one card at the most** (the owner, 2026-11-22: "all columns
    should draw from a general pool", "there can only be one ffa (or none)", "first choose ffa,
    then its version"): every vote, public or private, draws each card's mode alike among the
    pool's modes no card shows, Free for All one of them, on any card; then its map, then its
    weather (`rooms.md`, "Each card is drawn from pools"), and on a free-for-all card of an open
    room its twist (below). From 2026-11-12 to then it was always the third card ("ffa should be
    a third pane always"); before, each free-for-all was one more entry the cards were drawn
    from alike, and Blackout had the third card, 2026-11-02.
    - One free-for-all card or none, plain or of any twist: Free for All comes on a second card
      only when the pool has no other mode left (a private pool of free-for-alls alone).
    - Its map alike among the pool's free-for-all maps (the owner, 2026-11-15: "make 3 new
      stalker maps 3 times as likely in FFA", "the pick should be first map, then weather"):
      Experimental Pool, Military Warehouses and Training Camp (one weather each) come as often
      as a levels 1-8 map (three). Military Warehouses comes in no open room since 2026-12-26
      ("Twists", below).
    - A room with bots keeps only maps with a bots' map file in its pool, a free-for-all's too
      ("With the server's bots", below).
    - The card can be there whatever the room's size and members: the match seats every member
      who can play, as below. Nothing is offered that a room cannot start.
    - Named in one place with Blackout, `session::v026g::rooms::ONE_CARD_AT_MOST` (`Rooms::draw`).
  - A room's free-for-all seats every member who can play, as a match of two teams: a room holds
    20 at the most, the most a match has, so nobody waits for the next match (until 2026-11-13 it
    seated 10, the others first next time). A late joiner comes in as into a match of two teams.
  - A squad of the room plays it each on his own. A squad alone in an open room waits for a third
    as before any match: the vote does not begin for it, whatever the cards.
  - A room with bots fills one to its own size ("With the server's bots", below).
  - The pool of a create names 256 entries at the most (16 pieces of 16 bits, `lobby::rooms`
    `POOL_BITS`; 160 before): the live data has 167 playable maps with the free-for-alls. The
    lobby movie and the server change together.
  - A room's match with a minimum waits for a player of each side before it starts; a
    free-for-all's for its players alone (`game/start.rs`).
- **Not in plain Play** (a clan match, the old queue): those are matches of two teams.
- **With the server's bots** (since 2026-12-22; until then no room with bots and no Player vs Bots match had one):
  - Where: Player vs Bots, a private room with bots (a PIN or none) and a public room's bot cards. The one list is
    `session::v026g::pvb::BOT_PLAYS`, a row a version (`What::Lone`: the plain mode, each twist, Catch the Battery, Arms
    Race) and where it is offered: all seven everywhere.
  - Maps: those whose solo project the bots have a map of (`bot-projects.tsv`): levels 1 to 8 in their three weathers
    (the day's files serve all) and the six S.T.A.L.K.E.R. ports. A kit twist, Catch the Battery and Arms Race are
    played on the same project, so a map has all its versions or none, but for what the map itself has: Close Combat has
    no Catch the Battery and no Arms Race, and what an open room plays on a map (`srp_twists_only`) holds for the bots
    everywhere: Racket alone on Station, never the plain mode on Military Warehouses.
  - Every version from every one of these places, for each equipment bracket, is made by two tests run by hand on a release's game
    data (the tests' own has no map of Catch the Battery or Arms Race): the lobby's `rooms_tests::every_version` and the
    match server's `on_a_releases_data_server_bots_play_every_version`. Each names its command.
  - A card draws its version as in an open room, by the same shares, in a private room with bots too: only a private room of
    players alone plays every free-for-all plain. In Player vs Bots the player picks the version.
  - Size: players in all, not a side: 8 or 10 (`pvb/ffa_sizes`, `pvb/ffa_default_size` in the rooms' config). A room fills to the
    default one whatever its own size (`rooms.md`, "With bots"); in Player vs Bots the player picks it. Game data without
    these two keys offers no free-for-all with bots.
  - Every other living place, bot or human, is a bot's target. A bot has no mates and hears no callouts; what it knows is its own.
  - In Roulette and Pistols everyone has the same kits, and a bot draws one of them for every life (`Bots::with_twist`). Its first
    life is in the first kit, as everyone's who chose none.
    - Pistols: the first kit for 65 lives in 100, the second for 35 (`kit.pistols_shares`). They are the players' (MEASURED: 326
      lives in the 3 recorded matches with two kits of one gun each, December 2026).
    - Roulette: 69, 21 and 10 (`kit.roulette_shares`). An ESTIMATE: they are those of all 12 recorded matches where everyone had
      the same guns, 828 lives, and in 7 of these, 413 lives, the kits were the players' own (Saloon's). Two matches at the most
      are Roulette's, 89 lives, 78 of them in the first kit of one match.
- A live server with `SRP_MATCH_MODES` set must name 8 for it to be played.
- **The site's live table** shows a free-for-all's players in all, not "N v N".

## Twists

A free-for-all card of the rooms' vote may be a twist of the mode (the owner, 2026-11-14: "implement
FFA variation, which replaces all sniper rifles and all silent weapons with ak-12"): the same map,
rules, spawns, pay and results, every kit's guns changed by the server.

- **No maps of their own.** The match options' map id is one byte (`static_info.md`) and the owner
  keeps the free ids for maps ("there should be enough map slots", "we will add more maps in the
  future"): a twist is no `maps_dict` row, no config, no content. `survarium::v026g::twist::Played`
  is what a match plays: a map, and on a free-for-all's a twist or none (no other mode's map can
  hold one).
- **Where:** in the server's rooms (Play's, the open ones) alone, each free-for-all card of a
  vote (any card; all three in a pool of free-for-alls alone) draws its twist after its map,
  by its share (`twist::SHARES`, `twist::draw`, armed for the room). **Since 2026-12-26** (the owner,
  of Arms Race's 20 %: "it should be 35%"; "catch the arti also 35%") Arms Race 35 %, Catch the
  Battery 35 %, and the others the 30 % left, in the proportions they had: plain 7.5, Racket 7.5,
  Roulette 7.5, Pistols 2.5, the Saloons 2.5 and 2.5. A map or a room that has not all of them deals
  the rest by the same shares. Before, since 2026-12-02 (the owner,
  of Catch the Battery: "it should be ffa: catch the battery", "it has more or less the same %
  other common ffa modes have"; the numbers mine) plain 20, Racket 20, Roulette 20, Catch the
  Battery 20, Pistols 10, the Saloons 5 and 5; since Arms Race (`arms-race.md`, 2026-12-03, the owner's
  numbers) plain 15, Racket 15, Roulette 15, Catch the Battery 20, Arms Race 20, Pistols 5 ("we can
  make pistols 5%"), the Saloons 5 and 5. What each is (the shares here are those before Arms Race):
  - plain Free for all 20 % (25 from 2026-11-27, the owner, of Pistols: "take 5% from roulette and
    5% from FFA normal"; 30 from 2026-11-22, 50 and 40 before Roulette), **Racket** 20 % (30
    before 2026-12-02);
  - **Roulette** 20 % (`ffa-roulette.md`; 25 from 2026-11-27, 30 from 2026-11-22): a level band
    the room allows and one hand of three kits of it, every player's;
  - **Catch the Battery** 20 % since 2026-12-02 (`catch-the-battery.md`), "FFA: Catch the Battery":
    no twist of the kits but its own mode, map and rules: the card plays the Catch the Battery map
    of its level and weather (mode 19, `twist::Played::catch_the_battery`), found in the game data;
    a Free for All map without one never draws it;
  - **Pistols** 10 % since 2026-11-27 (`ffa-pistols.md`; the owner: "it should be 10% of FFA
    cards"): a band of 0-5 or 6-10 (an 11-15 room plays one of them), two kits of it, a pistol each, every player's, the third
    kit not loaded;
  - **Cowboy**, "Saloon" in the lobby, 10 % since 2026-11-22 (20 % from 2026-11-15, the owner: "let's make saloon 20% with
    two variations (no need to name them)"; 10 % before, 2026-11-14: "cowboy version should be
    rare with only 10% chance"), in two variations (the owner, 2026-11-14: "saloon should have
    two variations with winchesters and colts or just with colts"), the Winchester and Colt 5 %
    (the owner, 2026-11-22: "winchester should become 5% again on FFA"; 15 from 2026-11-15)
    and the Colt alone 5 % (the owner, 2026-11-15, once each had its own name: "and now since
    those are two modes, simple saloon can stay at 5, and new one get 15"; half and half before,
    my pick, `twist::Armed`): every kit a Winchester 1894 and a Colt Python, or a Colt Python alone
    (`ffa-cowboy.md`). The card draws its variation with its twist and names it (the owner,
    2026-11-15: "let's make Sallon (winchester) variation, and make it visible in names", "this
    is easier, since we already have Saloon (Colt), so people know what they get and can vote
    based on this"): "FFA: Saloon (Winchester)" and "FFA: Saloon" (the Colt alone).

  Won, the card's match plays its twist.
- **No two free-for-all cards of a vote play the same** (the owner, 2026-12-01: "same "twist" should
  never repeat, every single FFA should be different"; `twist::deal`, `rooms.md`, "A free-for-all
  card's twist"): the plain mode, each twist and Catch the Battery once a vote (`twist::Version`),
  Saloon of either variation one, Roulette of any band one. The lobby's own room ("FFA-only")
  has every version once instead, the two Saloons each, in the wiki's order (the owner, 2026-12-08;
  `twist::deal_each`, `rooms.md`, "The lobby's own room").
- **Military Warehouses: never by chance** (the owner, 2026-12-26: "let's also remove military
  warhouses from any ffa maps chances to be rolled"): srp's key `mode.srp_open_rooms = false` in its
  Free for All config (maps_dict 43; `content-edit/ffa-warehouses-private-1.json`), which the server
  reads as `maps::MapMode::in_open_rooms` (absent: `true`); the game does not read it. Another map
  takes it by the same key, whatever its mode.
  - No open room's pool holds such a map (`session::v026g::rooms::Door::pool_of`, for every room
    made): the level rooms' PvP and bot rows, the rooms Play makes, and the lobby's own FFA-only. Catch
    the Battery and Arms Race go with it: their cards are drawn on the Free for All map.
  - It stays where a player chooses it: a private room, with bots or without, and Player vs Bots. The
    create window lists it, ticked as any map, so a private room made with every map ticked still has
    it among those its own vote draws from.
  - What it plays there is as below: plain in a private room of players alone, a twist with bots.
- **Military Warehouses: a twist only** (the owner, 2026-11-22: "military warehouses should not be
  playable on general ffa, only ffa: racket and other variants"). A property of the map's data, not
  of the code: srp's key `mode.srp_twists_only = true` in its Free for All config
  (`ffa/v010b_cs_mp_military_1_day_8.options`, maps_dict 43; `content-edit/ffa-twists-only-1.json`),
  which the server reads as `maps::MapMode::twists_only` (refused on a config of another mode); the
  game does not read it. Another map takes it by the same key.
  - A card draws its map first, as any (`rooms.md`, "Each card is drawn from pools"), then its
    twist: on such a map the plain share is taken out and the others keep theirs, Catch the
    Battery's too (my pick: "other variants"; it has its own map of Military Warehouses), so
    Racket, Roulette and Catch the Battery 25 % each, Pistols 12.5 % (their band one the room
    allows), each Saloon 6.25 % (`twist::draw`; Racket 40 %, Roulette 33.3 %, Pistols 13.3 %, each
    Saloon 6.7 % before Catch the Battery; Racket 42.9 %, Roulette 42.9 %, each Saloon 7.1 % before
    Pistols; Racket 80 % and each Saloon 10 % before Roulette). My pick of the two orders: the map
    comes as often as any free-for-all map, always twisted; drawing the twist first would have left
    it out of half the free-for-all cards (the plain ones), and every other map's twist shares stay
    as they are. Of all free-for-all cards, plain falls from 20 % to about 19.4 % (one map in 33).
  - A private room's free-for-all is plain (below), and it holds such a map as any other and plays
    it plain (the owner, 2026-11-27: "this is because we removed FFA from them, which is fine for
    pub lobbies, not for private ones"; from 2026-11-22 to then the create window did not list it
    and a private room's pool left it out). Plain Play and clan matches play no free-for-all.
- **Station: Racket only** (the owner, 2026-11-27: "make it racket only"). The same key with a twist's
  name: `mode.srp_twists_only = "racket"` in its Free for All config (`ffa/v010b_soc_ug_station_day_8.options`,
  maps_dict 31; `content-edit/ffa-station-racket-1.json`). The server reads the key as
  `twist::OpenPlay` (`maps::MapMode::open_play`): absent or `false` `Any` (plain or any twist, by the
  shares), `true` `Twisted` (any twist or Catch the Battery: Military Warehouses), a name `Only`
  that twist (`"racket"`, `"saloon"`; not `"roulette"` nor `"pistols"`, which a room that allows no
  band could not deal; no name for Catch the Battery).
  - An open room's card on it is always FFA: Racket (its gun the room's, `racket::Gun::of_room`): the
    draw keeps Racket's share alone. A private room plays it plain, as every free-for-all there.
  - The vote shows it as any card: the pool the movie is sent lists every entry (#2756), and its
    picture is Station's (`MapRenders.tsv` ONE 19, `Level_soc_ug_station`).
- **Not in private rooms of players alone** (one with bots deals versions since 2026-12-22, above; the
  owner, 2026-11-15: "we can also remove from private lobbies FFA: Saloon and FFA: Racket"; they were ticks of the create window from 2026-11-14, "they are not
  present in private room creations"): a private room's free-for-all card is always plain Free for
  all (`rooms::Rooms::deal` by the room's door), and the create window has no twist tick: the pool
  offered (`room_pool`) has each free-for-all map once, mode 8. A create window saved with the
  twist ticks loads as before: modes no longer offered are left out (`room_settings`). Catch the
  Battery too: its maps are in the pool the movie is sent only as entries a card shows (`offered`
  0), in no create window.
- **Names** (the owner, 2026-11-14: "they shoud be FFA: Saloon — and FFA: Racket"): "FFA: " and one
  word, in every language (the owner's: Racket, Движ; mine for the others):
  `st_srp_mode_racket` FFA: Racket, Движ, Двіж (uk, be), Raban, Radau, Rambajz, Galama, Zsivaj,
  Meteli. `st_srp_mode_cowboy` (mine) FFA: Saloon, Салун (ru, uk, be), Saloon (pl, de, cs, hu),
  Salun, Saluuna: a saloon brawl, everyone against everyone (the owner, 2026-11-14, of an earlier
  "Showdown" / "Дуэль": "duel usually means 1vs1"). `st_srp_mode_cowboy_winchester` (since
  2026-11-15) its Saloon word and its Winchester in parentheses: FFA: Saloon (Winchester), Салун
  (Винчестер), Салун (Вінчестер) (uk), Салун (Вінчэстар) (be), Saloon (Winchester) (pl, de, cs,
  hu), Salun (Winchester), Saluuna (Winchester) (the game's own words for the Winchester: its
  item's and its ammunition's).
  `st_srp_mode_roulette_low`, `_mid`, `_high` FFA: Roulette, the band not shown (Рулетка in ru, uk,
  be; `ffa-roulette.md` has every language). `st_srp_mode_pistols` FFA: Pistols, the game's own word
  of the shop's pistols filter (`st_filter_pistol`) in each language (`ffa-pistols.md`).
  `st_srp_mode_catch_the_battery` FFA: Catch the Battery (`catch-the-battery.md`, "Names", every
  language), its loading screen's `st_mode_19_name` the same, its config's own.
  The lobby's mode numbers 9 Racket, 10 Saloon (the Colt alone), 11 Saloon (Winchester), 14,
  15, 16 Roulette by its band, 18 Pistols (17 is the unmerged Instagib branch's) and 19 Catch the
  Battery (its own maps' mode)
  (`Armed::lobby_number`: the twist as it arms; 7 is Scarcity's; the two Saloons' tags one
  colour): a card's tag and colour, the room's banner of its match (`lobby.md`, rooms' `C` and `L`
  rows), the log's "mode". The game's own screens (loading, results, the HUD) say Free for all:
  they read the map's config.
- **Mode icons** (the owner's picks, 2026-11-22; until then all four showed Team Deathmatch's skull):
  the loading screen shows the lobby movie's `SrvGameModeIcons` frame `ui.icon` + 1. Free for
  All's configs have `ui.icon` 5, frame 6 (a bone skull with a bullet hole; content edit
  `ffa-icon-1`, after every list that makes a Free for All config). A twist has no config: while
  the room's match plays one (the room state's `L` row in the match's phase, its lobby mode), the
  loading screen shows its own frame for Free for All's (`SrvGameModeIcons.forTwist`): 7 Racket
  (crossed AK-12s), 8 Saloon (a cowboy hat), 9 Saloon (Winchester) (the hat over a Winchester), 10
  Roulette (two dice), 11 Pistols (two TT-33s crossed, `ffa-pistols.md`). The bitmaps are
  `flash/lobby_menu/bitmaps/GameModeIcon*.png`, 61 x 56.
  - From the loading screen's first frame (the owner, 2026-11-22: never the skull first): when a
    room's match is made the lobby server marks the room in it and sends each of its players the
    room's state, its `L` row this match's mode, before it sends them to the match
    (`room_send_to_match`), so the movie knows the twist (`LobbyGameLoad.twist`) before the game
    opens the loading screen and calls `set_mm_level`. Later states (the 2 s poll) keep it; out of
    a room, or a room not in its match, it is none.
  - A match against bots is a room's too since the lobby's own Player vs Bots menu went (`rooms.md`,
    "With bots"): its icon comes the same way.
- **The kits:** the server owns what spawns: the static info's profiles, which every game cooks
  each life from. The match server arms every profile it gives (the first players', each late
  joiner's) before the Keeper's draw; the clients, late joiners and replays get the armed ones.
  The accounts keep their own guns; the lobby's checks of a kit (a weapon and its ammo, the max
  level) are of the account's kit.
- **Racket** (`survarium::v026g::racket`):
  - Replaced: every sniper rifle (dictionary category 13: Mosin, TOZ-122, Winchester, Remington
    700, SV-98, VSS, VSK-94, SVD, SVU, VSSK, their premium and golden copies) and every gun whose
    shot the others hear as the AS Val's muffled `weapons/val_m` (`states.fire.sounds.third_view`):
    the Val, the MP7 with its silencer and its Legend, the ported Kriss Vector. Loud: the SR-3M,
    the 9A-91, the MSBS (shots of their own).
  - And every assault rifle, SMG and machine gun that fires no automatic mode (the owner,
    2026-11-22: Racket's guns "should just be proper automatic weapons"; "remove g3sg from it and
    replace with ak12", "check that socom is not available too"): its `parameters.fire_queue_types`
    has no -1 (`item_params::ItemParams::automatic`, `racket::AUTOMATIC_CLASSES`), the G3SG/1 and
    the SOCOM 16 among them. Shotguns and pistols stay as they are. Racket's own two guns must fire
    automatic, or srp refuses to start (`racket::check`).
  - The gun, by the room's level (`racket::Gun::of_room`, the room's max level when its card is
    dealt, carried in the match's `twist::Armed::Racket`; the owner, 2026-11-15: "also racket on
    lvl10 room should not give AK-12 and instead AK74N with 7N10 ammo and eotech collimator"): a
    level-10 room's `ak_74n` with `ammo_5.45x39_7n10`, a level-15 room's `ak_12` with
    `ammo_6.5x39` (as a room of any level would). A whole one, the replaced gun's instance id, in
    every kit and slot that held it (the second slot takes it: assault rifles fit slot 10), with
    the EOTech 552 sight on it and no other modification or upgrade (the owner, 2026-11-14: "also
    for ak-12, people should have eotech collimator set on replaced weapons"). The sight is the
    shop's `shop_scope_eotech_552`, on the gun when the game data's modules table fits it to the gun
    (`Modules::kind`, in `racket::Arms::of`): the gun's one scope
    record in slot 3, packed as an owned scope's (`weapon_scopes.md`, `weapon-kit.md`), its item
    id none of the profile's (an owned scope is in no kit either). Nobody needs to own one.
    Without that fit in the data the gun goes bare; nothing refuses such data (the owner,
    2026-11-14: "since it is just enforced the behvaiour", "not correctness").
  - Its ammo, the simplest way (the owner, 2026-11-14: "make it the simplest way"): in each kit
    that held a replaced gun, every ammo slot whose ammo none of the kit's guns fires now is
    emptied, and the kit has a magazine of the gun's ammo (each a clip of 30, one bag,
    `item_params`) for every ammo bag the ammo it keeps leaves free
    (the owner, 2026-11-14: "everyone gets only one mag in racket? for ak-12?", "it should be
    number of ammo slots in their inventory"; until then every kit had 60). The kit's bags are the
    lobby's (`loadouts::KitLayout`): the player's 3, plus the `ammo_bags_modifier` of its worn
    items' modifications (their defaults and their own) and its skills' (modifier 16); the ammo it
    keeps takes a clip's `required_bags` for every clip it holds, the last one begun. That ammo
    goes in the first slot emptied or else its first empty ammo slot. A kit that already holds
    the gun's own ammo (7N10, 6.5x39) keeps it; one holding only other ammo the gun fires (7N6M
    beside the AK-74N) still gets its clips of the gun's own (the owner, 2026-11-15, of the clean
    review's finding: "let's quickly fix that"); one with no
    ammo slot or no bag free has the gun's magazine alone. (A sniper's kit of three bags: 90
    rounds. A Val beside an SR-3M on one SP-6: the SR-3M keeps the SP-6, the AK-12 has the bags it
    leaves.)
  - That ammo is one new stack every such kit holds. Its store is the largest kit's amount 1000
    times (`twist::STORE_LIVES`; my pick, the simplest: one stack, which lasts every kit's lives
    at least as long): a spawn takes each slot's count out of a stack's store and a dead
    player keeps only the store (`snapshot_rules.md` §7.3), so a kit's worth would last one life
    (found in review, 2026-11-14). An item no kit holds any more (the ammo that left) leaves the
    table: a profile grows by that one stack at the most, and only where an item two kits shared
    stays for the other.
  - Nothing else changes: armour, pockets, artefacts, skills, a loud gun and its ammo.
  - srp refuses to start on data without `ak_12` or `ak_74n`, or without its ammo, one it fires
    (`compatible`) that every ammo slot takes, with a clip.
- **Pay:** as any free-for-all. No ammunition is charged: every round is every account's
  ([ammo.md](ammo.md), 2026-12-17; until then the ammo the twist gave, Racket's `ammo_6.5x39`
  or `ammo_5.45x39_7n10` and Saloon's `.30-30` and `.357m`, was excluded from the charge).
  - The kit's items' bonuses pay as the account's kit has them: a premium or golden gun a twist
    replaced still pays its bonus (the owner, 2026-11-14: "fine").
- **Not yet:** the website's "matches now" tab and the rooms list say Free for all for a twisted
  match; nothing in the match tells the twist (no introduction line).

## The player's screens

- **Top bar (hud):** the match timer only, without opposing bars, team counters or alive-player
  counters (owner, 2026-11-12). It uses the existing timer's frame; `FfaProgress` keeps its team
  controls hidden, including after native `set_ffa_progress` / `set_game_progress` callbacks.
- **Messages (the exe patch):** at the start "Free for all. First to 30 kills wins"
  (`st_start_match_welcome_message_8`, the number the match's); at the end (the target reached,
  or no time left) victory to who has the most kills, defeat to the others
  (`st_finish_match_mode_08_winner_message`, `..._loser_message`).
- **Loading screen:** the mode's name and `st_mode_08_description`.
- **Tab list (hud):** one list ordered by kills descending, then score descending, fewer deaths,
  and roster place. Fill the left column's ten rows before continuing on the right. Score updates
  reorder the whole list, moving players across the column boundary and preserving local-player
  selection. Names have no ranking-number prefixes. Team names/totals stay hidden. The optional
  "Hide player scores" setting retains its alphabetical names-only view.
- **Results screen (lobby):** the same kill-sorted list as Tab: ten rows on the
  left, then overflow right, plain names without rank prefixes, no team names
  or totals. Updates rebuild the whole ordering and selection can cross columns.
  The native results ABI still accepts only teams 0/1, so the server transports
  ranking halves using those two values (`rewards::ffa_columns`) and constructs
  the reader's win/defeat (`rewards::ffa_screen`); Flash ignores those transport
  groups when laying out the FFA list.

- **Chat (hud):** no team tab. It opens on "All" (the match's channel), and the tab key goes
  among what is left: "All", and a squad's tab for a squad's member.
  - Where the channel is chosen (PROVEN, 0.26g exe): the movie's open tab alone.
    - At each match's start the game gives the hud movie the same tabs in every mode
      (`chat_handler::set_mode` 0x209430, from `game_world::on_activate` 0x1F93C5): the team's
      (id 4, sent on 6, or 7 when the lobby seat's team is not 0: `lobby_client+1E57ACh`,
      0x209593), then the match's (id 3, sent on 5), then a squad's (id 0, sent on 8).
    - The chat key and Enter open it with no channel named (`game_world::on_keyboard_action`
      0x25CD6B..0x25CD83, `chat_handler::focus` 0x209B30, `root.focus_chat`). There is no
      team-chat key.
    - The tab key asks the movie for its next tab (`root.next_tab`, with Shift
      `root.previous_tab`, 0x2088BB..0x208911).
    - A line goes out on the channel the movie's `send_function` names: its open tab's
      `channel_to_send` (`chat_handler::on_message_typed` 0x2089D0).
  - So the movie decides, and the exe is not changed. `HUD.set_game_type` tells the chat at each
    match whether its mode has a team (`GameChat.teamChannel`, beside the Tab list's `ranked`).
    Without one the chat keeps a tab that sends on a team channel out of the tabs it offers
    (`Chat.offers`, `_given` the game's tabs and `_data.tabs` the offered ones), whichever of
    the mode and the tabs is told first. The first tab offered is the open one: the team's in a
    match of two teams, as before; here "All".
  - A match of two teams after it has the team's tab back, first: the chat is cleared at each
    match (`HUD.reset`), and the mode is told again.
- **Rooms list (lobby):** the members of a room playing a free-for-all are shown in the match
  (gold) with no side, as those of every mode since 2026-11-13 (`rooms.md`).

## Why two sides are the limit (PROVEN, 2026-11-01, 0.26g exe)

- **Respawn tick** 0x316820 (vtable 0xA16084 +50h):
  - It batches the players who are due into **two** stack vectors (`alloca(18h)`), the vector index
    being the player's team (0x3168C8). Team 2 or more writes past them, onto the stack.
  - It then calls select (+54h, 0x3171D0) for teams 0 and 1 only. Select indexes the point groups
    (+188h/+194h, three groups: team 0, team 1, team 2) by team.
- **TDM rule:** `m_team_tickets[2]` at +110h (0x31612C, 0x31617D) and the alive counts `[2]` at
  +11Ch (0x316234) are indexed by the victim's team. FFA's configs leave the rule out.
- **Statistics:** `m_team_victory_items[2]` +31D8h is indexed by team (0x2F5590). This is batteries
  only.
- **Resupply:** a zone serves its own team or team 2 (0x2F808F, 0x2F80CF): alone, a free-for-all
  player (4 + place) would be served by a zone of team 2 and by one numbered as his side. Its
  maps have no zones ("No ammo crates" above), so the exe is left as it is there.
- **Special team values:** team 2 is "neutral" for names (0x1F2B4B), resupply (0x2F8097) and the
  minimap (0x239B3C). The HUD turns local team 3 into 0 (0x234975).
- **Equality only (works with any value):** kd kills (0x32384F), the statistics' enemy events
  (0x2F548A, 0x2F590B, 0x2F596B), spotting (0x2DC0D8), HUD allies (0x234FF5), kill feed (0x237EBD)
  and quests (0x2A342B). These 86 reads of `player_profile+45ECh` were all checked.
- **Results screen:** a row's team indexes a two-byte count (0x29B682, results.md §6): 0 or 1 only.

## Minor picks (mine)

- Kills, not score, decide the end, the winner and the ranking, so the top row is the winner.
- No player minimum (0.31's mode had 3).
- No FFA-only card filter: a free-for-all card is offered in a room of any size.


## Review fixes, 2026-11-12

- Native late-join profiles accept 0/1 or the engine's bounded solo identities 4..23;
  admission requires a solo identity to equal 4 + its place and squad 0. Neutral/none
  and out-of-range values remain invalid. The decoder and complete native
  prepare/query/install/ACK lifecycle have FFA regression fixtures.
- The HUD reads the match wrapper's live options roster each frame (the exact object
  the installer updates, even with a stale separate client options object), including
  after native late-join installation and when a replay watches the new player. It reads the actual time
  rule against the completed simulation time, not the truncated displayed seconds.
- The kill-event hook freezes native KD records at the goal/deadline; their native
  deserialize restores play before the terminal event and the winner after it.
  The match server separately retains its first terminal trusted result during close.
- **Implemented and tested under Nix:** `cargo test` in `client-patches/rust`:
  295 passed, 2 ignored; `cargo clippy --all-targets -- -D warnings`: clean.
  `tools/check cargo:match-server`: 632 unit tests passed (19 ignored), its
  integration test passed, Clippy clean. The new server test deliberately
  submits a later trusted world with another player leading during a 30-second
  closing delay; the original terminal counters, result tick and scores remain.
- **Native emulation passed:** `check_free_for_all_026g.py` and the full
  `check_late_join_026g.py` against the original 0.26g executable. This includes
  the native profile decoder, prepare/query/install/ACK/cleanup, zero displayed
  seconds with 999/1 ms still playable, the live roster with a deliberately stale
  separate client options object, native death events and KD deserialize before
  and after the winning event. `tools/check hud-options` also passed on the final
  tree. Generated engine/hook checks and `late_join_026g.py --check-bin` passed.
- **Lifecycle sanitizers passed:** `test_late_join_runtime_026g.c` with
  AddressSanitizer and UBSan. `ASAN_OPTIONS=detect_leaks=0` is needed in this
  ptrace environment; LeakSanitizer itself cannot run here. The fixture's own
  allocation/reference balance assertions passed, including rejected solo
  identities and squads.
- **Broader check remains red:** `tools/check --base MERGE_HEAD` passed the
  affected Rust crates and reused the passing content build. The same review
  failures remain: localization harness missing Calibri's `∞` glyph;
  world-check (44,137 checked: 22,397 passed, 21,740 refused, 72 not checked);
  world-drift aborting its initial native fixture at `0xA4CCFD` with an unmapped
  read, before comparing sampled worlds. Existing recordings include incompatible
  respawn layouts; no parser constraint was weakened to accept them.
- **Not played or released:** no real-client FFA match was run for these fixes;
  native emulation is not a playtest. The pending simulation-change row records
  the new terminal-counter behavior; the release revision remains untouched.
  Final arena SHA-256: `991a3b545d21e9063bd44084ff1b62a02d7c6414728bff41b364c527c4cc06af`.
  Late-join payload SHA-256: `c53353e7ff3d88ad06edc04b4d943880b0604a426d1d4ac100347ccf7f440c00`.


## Real-client loading crash, 2026-11-12

The three-client test reached the lobby. FfaOne and FfaThree then crashed loading
Chemical Plant (`level_04_8`, map 55), at local times 16:40:04 and 16:40:16.
Both dumps fault at `binary_config_value::operator[]` 0xF6BC2, called by
`respawn_point_core::load` at 0x2F46AF for `ally_zones/collision_geometries`.
This is a content pointer-corruption bug, independently of the earlier fullscreen
Vulkan swapchain failures (the local clients were restarted at 1280x720 windowed).

`content_edit.copied_table` copied a spawn's outer records but shared unchanged
nested table records. Chemical Plant's original point and its 30 FFA copies thus
shared both zone records (file offsets 0x31A88 and 0x31AA0). Native relocation
0xF6D00 visits and changes each reachable record in place without deduplication.
The `collision_geometries` name offset 541625 was relocated 31 times:

- FfaOne: config base 0x8405AF48, `(541625 + 31 * base) mod 2^32 = 0xFCB87D71`.
- FfaThree: config base 0x84036E40, the same calculation gives 0xFC729D79.

Those are the exact invalid read addresses in the two dumps. The copier now
recursively gives every named/indexed table its own records, including unchanged
subtrees. Immutable string/vector payloads may still be shared. No client-code
workaround or gameplay-rule change is needed for this crash.

Validation:

- `tools/check content-edit`: all 67 tests passed (key `a65c3317395b`). The new
  spawn-zone regression fails with the original copier, and checks unique record
  ownership plus native-style in-place relocation of nested named/indexed tables.
- Unicorn running the original executable's relocation function reproduced the
  two corrupted records in the crashing project's bytes.
- `release/build-content 56` completed as a **local quick build**, from the
  manifest. Patch SHA256: `0439578bd64d38bd24034894fea713af805a0209166d23e02f1fa9ed5a7cdbb4`;
  server data SHA256: `08775f2c79d712500af0b2295b9d6da825609d6810a9ef1b72e8f32ee67800b7`.
  No release revision was changed and nothing was released.
- Extracted all 25 FFA projects from that built patch. Native 0xF6D00 relocation
  and 0xF6B10 zone-key lookup passed for all 1,527 spawn points. Full native
  `respawn_point_core::load` 0x2F4580 returned for all 646 FFA additions, preserving
  their point IDs, solo-spawn group, priority, positions and 2,000 ms protection.
- At 16:58 local time, the local server and FfaOne/FfaTwo/FfaThree were relaunched
  with those exact rebuilt content/data files. All three processes and game windows
  remained running at 1280x720, with successful swapchain creation. At 16:59:22,
  FfaOne and FfaTwo both loaded School FFA (map 49, match 0x205B42E4), entered and
  synchronized successfully; the server accepted its initial world (2,078 bytes,
  50 ms, CRC 8F0E993A) and started the countdown. This verifies actual match loading
  after the fix; a completed real-client match remains to be verified.


## HUD feedback, 2026-11-12

The owner's screenshot `~/screenshots/2026-11-12-17-01-39.png` showed three players split
2/1 across the columns with duplicate `1.` prefixes. At the owner's request, the Tab list
now fills the left column before overflowing right, shows plain names, and re-sorts by
kills across both columns. FFA's top HUD retains only the match timer.

The changed movie was built and `scripts/ffa-lists/check.sh` passed both Ruffle harnesses
on CPU rendering. Cases cover 1/3/4/10/11/20 players, equal kills with score/death/place
ordering, updates moving players in both directions across the column boundary, selected
player movement, offline rows, names-only mode and return to TDM. Timer-only checks cover
initialization, subsequent native score callbacks, end-of-match values and return to TDM.
Rendered three-player, eleven-player and timer screenshots were inspected. The lobby
results harness also passed; its two-column results layout is unchanged by this UI fix.

## Five ported maps, 2026-11-12

The five additional day variants add 110 authored solo points (22 per map).
The generator checked 767/208/763/818/1089 safe candidates respectively on
Vostok v0.21, Mamayev v0.21, Chemical Plant v0.11, Vostok v0.11 and Rudnya
v0.69. Final minimum spacing is 12.369 m on Mamayev and 21.6–21.8 m on the
other four. Floor plots were reviewed; Rudnya uses the corresponding base
FFA footprint so points cover the map instead of clustering at its team bases.

Validation completed:

- `tools/check ffa-maps`: two Rust selection/spacing tests, three Python
  generated-content tests, and the authoring tool's Clippy pass.
- The survarium FFA fixture test and affected crate Clippy pass. The real-content
  test passes on both built server databases: all 30 variants, the five new IDs
  with 22 solo points each, matching TDM projects, rules, 30 kills and 10 players.
- The official manifest edit stage writes 11 files with zero unexpected
  differences. All 519 original ported-map team records compare unchanged.
- Original client 0xF6D00 relocation and required zone lookup pass on all five
  generated projects (629 total respawn records, zero invalid relocated pointers).
  Full native 0x2F4580 loading passes on all 110 additions, including position,
  ID, group and the 2,000 ms protection value.

`release/build-content 56 --out /mnt/hdd/Projects/ffa-build/ported-maps/content`
completed successfully from the full pre-London manifest, including the HUD edits.
It produced 76 files, 114,010,662 bytes, with patch SHA256
`82918523f3bae25e717f04db9654ecf0f0b507e85ebc8e66bf8aee94c8fcb317` and
server-data SHA256
`c551d9f94983064a2c5fa00357dc28bd5253b4244935a049fd6cb6dbd3bfb3d6`.
This is a quick build for local tests: the pack was read back, but `--full`'s
post-patch whole-manifest comparison and item-table build were not requested.

The five projects extracted from that patch, and from the final combined
London patch `493042b814ae008661d83c84ee83733ceb8c88010cfb39491ce8069be0c07f53`,
are byte-identical to the native-tested outputs. The same compiled real-content
test also passes on the combined server data
`faa4629559db6c1a66de953b83a559ca61a50a15511026a409a125be91d389e3`.
Logs, final floor plots and the exact pre-London manifest are in
`/mnt/hdd/Projects/ffa-build/ported-maps/`.

These are content, geometry and native-loading checks. The new ported layouts
have not been multiplayer playtested or released.

## Spawn selection bias, 2026-11-12

The owner observed corner-heavy spawning on every map and requested a shared
selection fix. The previous selector ranked safe points by distance and kept
only the three farthest; adding central points could not make them competitive.
The selector now admits every point passing the existing native safety test and
same-tick separation check, in map order, then selects using a deterministic
wrapping u32 mix of match milliseconds and player place. The distance ranking
is used only when no safe point exists. Mixing before modulo also removes the
short fixed rotation caused by periodic respawns and `(time / 50 + 7 * place)`.
No safety radius, spawn protection, content placement or TDM behavior changed.

Validation under `nix develop ./srp-026g`:

- `cargo test --locked` in `client-patches/rust`: 296 passed, 2 ignored;
  `cargo clippy --locked --all-targets -- -D warnings`: clean.
- Host regressions exercise all 64 candidates on an empty world, the nearest
  safe point formerly excluded, regular 5/10/15-second respawns, simultaneous
  separation, zero/one/two safe choices, crowded fallback and clock wrap.
- `check_free_for_all_026g.py` passed against the original executable with the
  rebuilt arena. In 500 periodic respawns, the safe middle was selected 96
  times and the four corners 105/90/110/99 times. All 300 generated match
  cases agreed with the independent model; native safety, TDM routing and
  the existing FFA lifecycle tests passed.
- `link_026g.py --write` refreshed the arena lock; arena SHA256:
  `ba2f6f9a49fad7bcc4941f3718d832baf80ad9c37ca7e861e74a3aa548fd95d8`.
- Evidence: `/mnt/hdd/Projects/ffa-build/selection-fix/{rust,native}.log`.
  The existing `next` simulation row records the changed selection behavior.

Implemented and host/native-tested; not installed into the running games,
not played and not released. Per the owner's instruction, no games were stopped
or restarted for this change and the local executable/content setup is untouched.


## Final balance and results corrections, 2026-11-12

The owner requested a 15–20 m maximum spawn exclusion distance; the final
`ffa-radius-1.json` retune sets all 765 solo spawns across 30 projects to
20 m. It follows all placement edits, including the six London additions,
and covers School's three original solo points (50 m). The 693 other changed
points were 30 m; Cologne's 69 were already 20 m. Team spawn properties,
positions and protection remain untouched. The source generator is
`scripts/ffa-mode/make_radius_edits.py`; the placement TSVs retain their
original donor/authoring evidence and this final retune owns the live radius.

The end-of-match screenshot still showed rank prefixes and a half/half split
because the previous correction only changed the HUD list. The lobby list
now follows the same plain-name, left-first, kill-sorted behavior. Its Ruffle
regressions cover 1/3/4/10/11/20 players, ties, unordered incoming rows, updates
across columns, selection, offline state and unchanged TDM layout.

The rating (and with it this rule) was removed on 2026-12-08. The owner selected winner-only rating gains with no losses. FFA's previous
team-only rating gate returned zero for everyone. A finished winner now gets
the normal Elo win calculation using their own rating against the average
of the other participants who actually entered. Other players get zero.
All tied leaders can win; there is no award without an opponent, a trusted
result or a completed winning participation. Existing private/bot exclusions
and the unchanged team-balance rating remain in force.

The crowded-map fallback now mixes among the five points with greatest nearest-player
separation (or all points on a smaller map). The rank includes points assigned
earlier in the same tick and breaks equal-distance ties by map order. It does
not always pick the farthest point, nor include every unsafe point on a large
map. The all-safe pool and its 20 m exclusion remain unchanged.

## Integration on current main, 2026-11-12

The FFA-only delta was transferred into a clean checkout of `ec63bb36e51c`.
Main's replay-controls patch already owns number 140, so FFA is patch 142;
engine bindings, hook entries and the arena lock were regenerated together.
The released revision remains 56; this feature does not assign a release.

The final crowded fallback chooses among up to five best-separated points.
Host regressions cover periodic respawns, ties, small maps and empty maps.
Against the native game, 500 crowded respawns visited those five points
96/105/90/110/99 times, with zero visits to the five excluded nearer points.
The 20 m boundary, all-safe selection, 300 generated cases, native KD
completion, late-installed roster, replay and UI lifecycle checks passed.

Validation of this integrated native/UI tree:

- Rust client: 318 tests passed, 2 ignored; Clippy with `-D warnings` clean.
- Native FFA, late-join and world roundtrip checks passed. The roundtrip
  loaded/saved every fixture in fresh A, fresh B and resync without drift.
- Ruffle FFA results and HUD harnesses passed; results include score-only
  tie updates, plain names, ten-left overflow and cross-column selection.
  Room and player-menu harnesses passed. All use a private CPU-only display.
- Arena SHA256: `4c047b8ca7d1dc649214269d838789dd6f2635d8eb3aa7e02744c3af2938a7a3`.
- Integrated lobby movie SHA256:
  `4e33d25933eea69c0ebdb3184ee25479309c779d29c54d22ee14de4231099443`.
- Broader localization harness: existing failure, Calibri lacks `∞` in
  `st_srp_inv_pocket_units_whole`. Reproduced with main's own unchanged movie
  (`5fe7f664b968abbd2dcb63f51aaa5cc460775711c433076e915f7c4a8f87d512`)
  and main's own harness. The key and embedded fonts are unchanged by FFA.

These final corrections have not been installed into, or played in, the
owner's running games. No game process was stopped or restarted and no
release or deployment was performed.

The main integration also preserves Research map 249 by advancing the FFA
dictionary append guards one entry. The base FFA and ported recipes were
regenerated from the builder's exact input folders and all operations matched.
The final radius recipe reproduced byte-for-byte from the composed 30-project
prefix (Cologne already has 20 m, so its inputs come from the base FFA stage).

The broader `hud-options` check fails at its `configs.start` registration
expectation on both this tree and clean main `ec63bb36e51c`, tested in a
separate detached checkout. FFA's own native checks, generated ABI/arena
checks, renderer/detail check and replay-file checks pass. The registered
`ffa-native` and `ffa-ui` checks both pass.

The server end-to-end suite initially passed eight tests and timed out in
`a_new_login_joins_a_running_match_through_the_lobby_and_receives_results`
waiting for newcomer input, with no lobby or match protocol faults. The exact
test passed in isolation on the unchanged code (92.49 s). This is recorded
as a timing-sensitive test result, not evidence that a gameplay fault was fixed.

The final project probe loaded 2,162 spawn records, including all 765 solo
records, through the native binary-config relocator and spawn loader without
invalid pointers. All solo exclusion radii read back as 20 m, including
School's three original integer-valued records.

Composing with main's restored Vostok electrical anomalies exposed one unsafe
v0.11 solo point (`ffa_ported_12`, point 40). Its authored position moved
3.26 m to `[-38.503, 5.99284, -22.748001]`, facing yaw `2.3561945`.
The replacement has reachable standing floor, body clearance, at least 12 m
from other solo points and 2 m from harmful zones; the complete six-metre
exit remains walkable and clear of those zones. The composed-project geometry
probe passes all 22 solo points on each of the two Vostok ports. The source
TSV and content recipe carry the same correction.

Current-main integration also includes the weapon requests and the shared
artefact-skill fix through `1823f0fd5`. The regenerated combined arena SHA256
is `be3392cafe51318a4d32f124c72c83f5a3f04988e7870484fa33f96420ecc527`.

The manifest-built local test archive completed successfully (105 files,
141,585,705 bytes; SHA256
`c392265045ac16437b6b3571831ed899141e4d6274ae9870fc38472223e04b3b`).
Its server-data SHA256 is
`05d95ce1532e62b64a319bcd65c7cef79ef8630dc55d99125afe6e8afdb75561`.
The archive was read back by the builder. All 30 extracted projects exactly
match the independently verified final project trees; all 765 solo spawns
have 20 m exclusion and two seconds of protection and pass native loading.
The actual archive also passes both Vostok geometry checks and the strict
composed preservation check, including Research map 249. The ignored
real-data test `the_released_free_for_alls_play_on_their_tdm_projects` (now `..._own_projects`)
passes against this server data. These are local quick-build artifacts;
they do not reserve or publish a revision.

The refreshed server end-to-end run passes all nine match tests. A separate
password-reset web test failed its zero packet-order-drop assertion under
load (WebBob: 40 drops); the exact test passes unchanged in isolation
(10.24 s). Neither intermittent test result is described as a gameplay fix.

The final server/end-to-end checks pass after integrating main through
`9f7d31bde`, including the previously intermittent password-reset test.
Some passing results were not cached: the check runner captured its input
snapshot before that integration, although these server checks ran after it.
Native FFA/late-join/roundtrip and main's artefact-skill checks pass in the
combined arena; client Rust remains 318 passed, two ignored, with clean Clippy.

The generic corpus check uses the candidate's data for every recording, which
is incompatible with pre-FFA TDM projects: the native respawn cook saves all
three teams' points, including the newly added solo points. With candidate
data it checks 44,218 worlds (22,690 pass, 21,528 are refused). This is not
resolved by changing the parser. Comparing the same complete 103-recording
corpus with its recorded content proves all 44,218 worlds valid: 44,117 worlds
from revisions through 56 pass with the released revision-56 data; the 101
revision-57 local Vostok worlds pass with the composed current data. There are
no omitted worlds in that revision-matched comparison. The simulation-change
entry remains necessary so old replays are refused when the content ships.

The earlier three-player School FFA recording `205B42E4` also passes the final
server validator and data: all 140 worlds, zero refusals or omissions. Three
sampled worlds pass the native/host drift comparison in explicit mode 8 with
56 respawn points: 54 checks including mutated copies, zero differences.
Explicit context matters: the generic raw-dump inference can also interpret
these rule bytes as mode 2 with 47 points. This diagnostic uses the match's
actual FFA context instead. These recorded worlds predate the final selection
and UI corrections; they establish format compatibility, not a fresh playtest
of those corrections. No running client was changed or stopped.

The complete native/host drift run passes all 1,029 sampled worlds (928 live
samples plus all 101 local worlds), including mutated copies, with zero failed
chunks. Main's subsequent executable-reporting and calculator changes through
`e2ac60362` are also integrated. The resulting arena SHA256 is
`5ade738f2b827b71d2ea27f727777b586138308514187fa5f160ebe94b976b34`;
the content archive and server-data hashes above are unchanged.

The final registered FFA map and Ruffle UI checks pass. On the latest combined
main, match-server and srp-validate tests/Clippy pass, and client Rust passes
319 tests (two ignored) with clean Clippy. The registered Vostok layout check
passed archive preservation but its bare Cargo geometry stage lacked `cc`;
rerunning that exact stage under `nix develop` against the same archive passes
all 45 battery support/pickup checks and access to all three Research stations.
The full runner therefore reports four nonzero checks: the two reproduced
baseline harness failures, the documented historical-content corpus mismatch,
and that resolved Vostok environment failure. None was hidden by relaxing a
validator, altering the archive, or deleting a test.

The final combined arena also passes both registered native suites:
`executable-report-native` (99.0 s, `b72e22547cd3`) and `ffa-native`
(243.1 s, `6fc5c9897ae6`), including FFA, late joining and world round trips.
