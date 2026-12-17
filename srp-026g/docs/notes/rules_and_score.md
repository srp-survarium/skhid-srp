# The rules of a match and the score in the 0.26g client: spawns, protection, modes, statistics, spotting

Read in the executable (virtual addresses, image base 0x10000; names in `tools/re-kit/v026g`) and the game data.
PROVEN where an address is given, unless said otherwise. Counted on the saved worlds and final statistics of
recorded matches read with the repository's own parser: 949 recordings of one live set and 446 of a later one; a bot
is a place whose account id is 0; their bots ran the code released then (revisions 40 to 50). Every client computes
these rules in the lockstep; the server only relays entries and inputs and ends the match. See also `static_info.md`,
`modes_maps.md`, `snapshot_rules.md`, `results.md`, `spotting.md`, `damage_model.md`, `thrown_and_placed.md`.

## The respawn (`player_respawn_rule_core`, tick 0x316820)

- **When**: at a death (`on_event` 0x316AA0), if the victim's team may still respawn, the body's respawn time is
  now + floor(`respawn_time` x 1000 x max(0, 1 + the dying kit's modifier 60) + 0.5), rounded up to the 50 ms tick.
  `respawn_time` is the mode's: 10 s in the battery modes and Research, 8 s in Team Deathmatch; a kit with the radio
  has modifier 60 at -0.2. Counted: the delay fits 102,103 of 102,159 deaths of the first set and 48,962 of 49,164 of
  the second; the others were shorter by about a quarter: **two backpacks carry a built-in respawn bonus**
  (`scavenger_back_7` -0.25, `bm_back_9` -0.20, as item default modifications; the terms add to the radio's). With
  every kit item's bonus summed the delay fits 102,149 of 102,159 and 49,156 of 49,164.
- **Who is placed**: at the tick whose time equals a body's respawn time; a body left without a free point is tried
  again 50 ms later.
- **Where** (`select_respawn_points` 0x3171D0): the team's points whose zone checkers are empty and that have no
  body nearer than `ally_check_radius` (a mate) or `enemy_check_radius` (an enemy); shuffled by the rule's own
  generator (x 0x08088405 + 1; its seed is 0 at a match's start, moves only at these shuffles and is saved in every
  world), sorted by `priority`; the queued places take the first ones in place order. **There is no rule of distance
  to the enemy beyond the radius** (0.8 and 1.2 m on the stock maps; 20 to 60 m on one ported Team Deathmatch map).
  Counted: the draw replayed from a world's seed gives the point used in 49,250 of 49,256 clean cases; bodies spawn
  as near an enemy as the average point of their team (a mean 83.2 m against 83.2).
  - The steps, read 2026-12-17 (teams 0 and 1; a free-for-all's own sides are patch 142's): for each point of the team's
    group in map order (0x317216..0x317278) its two zone checkers (`players_checker`, +28h allies, +2Ch enemies) are
    updated (vtable+30h, 0x2F43A0: the objects inside the point's `ally_zones` or `enemy_zones` collision geometries of
    the checker's team counted into +20h) and a count not 0 refuses the point; then the clear test (0x2F4800): no body
    of the tick's living vector (every place's player in the world, +33Fh, the dead too, but the ones due at this tick)
    nearer in 3D, from his feet (+43Ch), than `ally_check_radius` (+30h, a mate) or `enemy_check_radius` (+34h); a key
    the point lacks is 0, which refuses nothing (0x2F4444). The kept points are shuffled (0x3175C0), sorted by priority
    (+18h, the highest first; 0x3177A0, 0x317930), and the due players take the first ones, each point once (0x317334).
    The tick builds the living vector once and selects team 0, spawns its due, then selects team 1 (0x31693C..0x316A02):
    team 1's select does not see team 0's bodies of the same tick.
  - The live maps' points (game data of revision 100): the stock maps and the v0.21 and STALKER ports 0.8 / 1.2 m and
    empty zones; London (v0.42) 0.349 m for both; London (v0.32) 1.0 / 1.5 m for team 0 and 0.5 / 0.5 m for team 1; the
    v0.11 ports (Vostok Radar Station, Chemical Plant) no radius, a zone each instead (a 0.72 x 2 x 0.85 m box on the
    point for the allies, the base's box for the enemies; their counts do rise in live worlds). Two points at one place:
    Artifact Hunt's level_05 (team 1: one pair) and level_08 (team 1: five pairs), every weather; STALKER's training
    camp (Team Deathmatch, Freeze Tag) gives both teams the same 47 places. Every other pair of a team's points is 1.0 m
    apart or more (1.15 m on the stock maps).
  - **A point is not given with a body on it** (exe patch 414, `spawn_clearance`; the owner, 2026-12-17: "I am not sure
    how spawn points for tdm/batteries/research are now chosen but teammates can sometimes spawn one inside another").
    Before the clear test a point with a body of the living vector, of either team, less than 1 m away on the ground and
    2 m in height (two bodies of 0.38 m radius touch at 0.76 m; the body is 1.8 m tall) is refused as the clear test
    refuses one, whatever its radii; at the take, a candidate that near a point taken before at the same select is left.
    A due player with no point waits for the next tick (50 ms) and tries again, the game's own rule when no point is
    free: every point taken, nobody is placed until one is clear, and nothing goes inside a body. The draw, the order
    and the saved state are the game's. Still possible: team 1's select at the tick team 0 spawned at the same place
    (the training camp's shared points); a body that walks into a fresh one after the spawn.
  - What the recordings show (1,767 recorded matches, live ones of 2026-11-03..12-12 and local tests to 12-16, read with
    the match server's recording reader; a spawn's point known where the body's first world, within 1 s, puts it within
    0.15 m of a point of its team): of 124,959 such spawns none was given with a body standing still (the same place in
    the worlds before and after) less than 0.76 m from the point. In 698 (0.56 %; Team Deathmatch 558 of 80,322,
    batteries 131 of 37,543, Research 5 of 3,471, timed batteries 3 of 3,045) another body (a mate in 697) was inside
    the new one while it still stood on its point: 656 with a bot, and the other body, placed between the worlds around
    the spawn, 0.8 m or more from the point at the spawn in 504 of 521: it walked in after the spawn. One on London
    (v0.42) matches the radius: two players 0.15 m apart on one point 0.75 s after the second's spawn, the first spawned
    0.7 s before (2026-12-11, Team Deathmatch).
- A spawn takes the kit chosen for the next life, resets the body and the damage model, and sets the protection.
- **The stations of the timed battery mode** (`match_time_vi_spawn_rule`, read 2026-12-11; the code:
  `mapdata::stations`, the stand-in's rule `bots/tests/standin_timed.rs`):
  - The rule's generator (`m_spawner_random`, +0x140) starts at the options' match id (the constructor 0x3139DF reads
    it from the world, where `match_options::deserialize` put it). A step is x 0x08088405 + 1; a draw below `n` is the
    high half of the step times `n`.
  - At the rule's cook (0x2F3D4E) `spawn_points_count` stations are put in play (3; 2 on level_08), one a round
    (0x315250): `r` drawn below the weights (`spawners_weight`) of the stations not in play yet, then those stations
    walked in the project's order, `r` not above a station's weight putting it in play, else dropping by it.
  - The batteries' places, at the same cook: the spawners (`attached_objects.spawners`) of the stations in play, station
    after station, each in its own order (0x314D50), shuffled (0x3175C0: one step and a swap for each place from the
    second); then walked again and again from the start (slot 20, 0x315130), taking a spawner not taken yet whose
    station, counted with it, leaves the stations in play at most 2 apart (0x315090), until each battery has one.
  - The tick (0x3148A0): at the start the first is due one period on; at each instant `(variation - start + now) %
    period == 0` the due time is drawn again as `now` plus a number below twice the variation; at the due time battery
    `k` comes at its place and the due time moves on a period. So battery `k` comes `k` periods (60 s) after the start,
    give or take the variation (10 s), whatever came before; then `st_on_spawn_victory_item` goes to everyone, with no
    place.
  - What a player sees: the stations in play have their props switched on and are the minimap's station icons from the
    match's start (`on_match_ready` 0x315450, `fill_match_hud_state` 0x315F70, `update_minimap_objects` 0x238CC9);
    the others have no icon (their props, LIKELY, are not in the world). The world carries the generator but not which
    stations are in play: each game draws them.
  - Checked on live recordings (`crates/mapdata/tests/station_draw_recordings.rs`, `srp-station-draw`): 313 of 313
    Timed matches of levels 1-8 (2026-10-16..11-12; 111 on the day maps, each day map 6 to 25), every weather the
    stock projects have: the first world's generator is the one after the draw and the shuffle from the options'
    match id in every match, and 2,989 of 2,989 batteries seen lying in the world of their spawn lay at the spawner
    the draw gives them. Not covered: London and the ported 0.69 maps (no Player vs Bots there).

## Spawn protection (the damage model's invulnerability end and attenuation)

- Two sources and no other: **the spawn point** (now + `invulnerability_time`, 6 s on every point, no fade;
  0x316E72) and **a team's base zone** in the battery modes (`effect_zone_core` 0x31ACA0): every tick a body of the
  zone's team is inside it, the end is set to now + the zone's duration with its fade, OVERWRITING the point's end.
  The stock maps' zones: 2 s + a 2 s fade (one map 3 s fade; two maps 3 s and no fade). Team Deathmatch has no zone.
- So in the battery modes a body is protected while in its base and for 2 to 3 s (and a fade) after leaving it, which
  can be SHORTER than the point's 6 s. Counted: the zone set the end in 23,594 lives of a battery mode against 547
  with the point's plain 6 s; in Team Deathmatch 81,054 lives show exactly spawn + 6 s.
- **Nothing ends it early**: not firing, not moving. Fully protected, a hit does nothing at all (`hit_impl`
  0x2D9BBE); during the fade the damage is scaled. **A protected body deals full damage** (39 of 21,522 kills by
  played bodies and 85 of 25,258 by bots in Team Deathmatch were made within 6 s of the killer's spawn). **It is not
  shown to players**: nothing draws it. No death falls within the 6 s in Team Deathmatch (0 of 72,165).

## The modes

Team Deathmatch: a death costs the victim's team a ticket unless a mate made the kill (a suicide costs one,
0x31614E); with no tickets the team's respawn flag is cleared and a death sets no respawn time (0x316B04). The
battery modes' and Research's points are in `modes_maps.md` and `snapshot_rules.md`. The clients compute a rule's
completion and winner; nothing in the client reads it: the server ends the match.

## The statistics (the handler's events; every increment site read)

| event | what counts it |
|---|---|
| 0 kill | a kill of an enemy (0x2F5084) |
| 1 assist | at a kill: every OTHER body of the killer's team whose share of the victim's damage from that team is 10 % or more (0x2F56A0). No time window: the victim's received damage is cleared only at his death and when his pain pool is full again |
| 2 death, 3 suicide, 4 team kill | every death; killer = victim; killer a mate |
| 5 | an artefact taken from an anomaly |
| 6, 17, 18, 24, 26 | a battery's delivery: the shares by carried distance; a solo delivery; stolen and brought home |
| 7 cure, 14 silent kill | **never counted** (the medkit's call goes to an empty handler) |
| 8 rescue | only after a TRAP's hit: the killed enemy's last trap hit was on a mate now alive under half body health, within 2 s (6 in both sets) |
| 9 revenge, 10 | the victim killed someone within 2 s before; the victim carried a battery |
| 13 melee, 15 headshot, 25 grenade | by the killing hit |
| 19 found | **the first spot of a battery in its life** (0x334B22): the only way to it |
| 20, 21 | a battery put into a container; a trap's hit on an enemy |
| 22, 23 | bullets fired; a bullet's hit on an enemy |

The score is the events x the match's weights. The scoreboard in a match adds each event as it happens and so runs
over the recomputed sum where a weight is not whole (6,001 of 18,720 final records); a world's load recomputes it,
and the results use the recomputed form.

## Spotting

One press (input bit 28) casts a 100 m ray from the eye. **An enemy** hit is marked for 10,000 ms (0x2DC0B0) for
the spotter's team (his name and map mark through walls and smoke); it pays no event. **A battery** can be spotted
by anyone; its first spotter in its life gets event 19. Traps are not spottable. No cooldown (patch 38).

## Counted: bots against the others (first set; the second in brackets)

| | played bodies, Team Deathmatch | bots, Team Deathmatch | played bodies, battery mode | bots, battery mode |
|---|---|---|---|---|
| kills | 32,161 (9,091) | 37,226 (12,289) | 9,357 (6,385) | 14,114 (9,243) |
| **team kills** | 547 (216) | **11,892 (3,999)** | 229 (87) | **2,603 (1,744)** |
| suicides | 105 (28) | 689 (174) | 47 (28) | 269 (120) |
| assists | 2,911 (973) | 29,485 (9,334) | 1,061 (806) | 8,454 (5,448) |
| batteries found, a 100 records | | | 28 (19) | 16 (15) |

## Against the bots

- The bots press the spot key only at an enemy, and again only after 15 s: a mark lasts 10 s, so it is off for 5 s
  of every 15; they never spot a battery (event 19).
- `plays/station.rs` waits only at the stations in play (the minimap's, by the game's draw; every station on map data
  before version 9), and times the wait from the rule's next mark (start + period x (batteries so far + 1), give or
  take the variation), not from the rule's due time, which no HUD shows.
- `tactics.rs`'s spawn area of 20 m is a guess: protection is the point's 6 s and, in the battery modes, the base
  zone's own shape (in the players' resources.db only).
- The same as the client: the respawn flags, tickets and points read from the world, the kit choice for the next
  life, the results' score.

## Not read

The original game's weight of a team kill; 18 respawn delays off in kits with no respawn item. (Settled: a
body's respawn-disabled flag is never set in a match: only the constructor writes it, and the player class's
toggle 0x1F2990 passes the request to the network client without storing it.)
