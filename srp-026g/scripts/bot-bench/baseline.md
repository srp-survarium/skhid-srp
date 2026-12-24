# Pre-release Player-vs-Bots Bench Baseline (rev-80 synced)

> **Status:** Pre-release rev-80 synced baseline measured on `feat/bots-tiers-combined` tip `e858f7661`
> (merge of PR #3074 `cacc36a7e`, paired against Stage 1 rev-80 `main` sync tip `b9434375f` / PR #3073
> on 2026-12-02, following PR #3062 runtime nav/tactics fixes, PR #3072 thin-obstacle drop clearance &
> `mark_pockets` slip-exterior fix with 16/16 memo-rebuilt grids, PR #3073 `origin/main` rev-80 sync
> with `crates/recoil` port, and PR #3074 rev-80 `ON_AXIS` `+0.22 m` hitbox alignment & nested
> `gun-sounds-069d@3` `shot_reach.tsv` refresh).

## Bench configuration

- **Preset:** `srp-026g/scripts/bot-bench/offered.env` (`16` offered day maps: levels 1–8 in
  Batteries mode 2 and Team Deathmatch mode 4, `SRP_BENCH_SIDES=8`, `SRP_BENCH_SECONDS=180`,
  `SRP_BENCH_BATTERIES=10`, `SRP_BENCH_USE_LINE=1`, `SRP_BENCH_SPREAD=1`, `SRP_BENCH_PING=20-150`)
- **Pairs:** 96 pairs (192 matches: 16 offered maps × seeds `7 8 9 10 11 12`)
- **Grid cache:** `SRC_GRID = 285f8cdcd1167ac717a9dd4e918e5ba7`, `SRC_SIGHT = 4f075cbe1a0a62abfea7d89c5bbc86bd`
  (`0` grids rebuilt across PR #3073 and PR #3074)
- **Game data & assets:** 16 format-8 `.mapdata` files, `bot-foliage.json`, `bot-grass.json`, and
  format-2 `bot-routes.json` (bench parity verified against `server-game-data-rev78.db`; rev-80
  `server-game-data-rev80.db` adds patch 79 + patch 80 content with unchanged map geometry)

## Release-gate summary (`e858f7661` / `cacc36a7e`)

| Gate | Requirement | Measured | Status |
|---|---|---|---|
| Failed matches | `0` | `0` | PASS |
| Paired A/B verdict (`ab-read.py`) | `PASS` | `PASS` (0 warnings/fails vs `b9434375f`; `stuck s -17.9% z=-2.4`, `no way -40.2% z=-2.0`) | PASS |
| `zone deaths` | `0` | `0` | PASS |
| Stuck-spot verdict | `SPREAD` (no `LOCKOUT` / `LOOP`) | `SPREAD` (0 locked spots >= 30 s) | PASS |
| Paired A/B CPU delta | `CPU-OK` (`<= +3%`) | `+0.1%` (`51.97 -> 52.04 ms/s`, low-priority E-cores `JOBS=6`) | PASS |
| Clean uncontended `JOBS=4` 16-map mean | `<= 50.0 ms/s` | `45.52 ms/s` (measured on `b9434375f`, max map `76.2 ms/s`; `cacc36a7e` `+0.1%` CPU-neutral) | PASS |
| Clean uncontended `JOBS=4` worst poll | `<= 30.0 ms` | `26.9 ms` (Mamayev Kurgan Batteries; **16/16 maps `<= 26.9 ms`**) | PASS |

## Key 96-pair A/B totals (`e858f7661` / `cacc36a7e`)

| Metric | 96-pair total |
|---|---:|
| `kills` | `3794` |
| `delivered` | `359` |
| `carriers killed` | `135` |
| `zone deaths` | `0` |
| `team kills` | `9` |
| `deaths dry` | `0` |
| `stuck` (routes tally) | `695` |
| `stuck cases` (owner detector) | `403` |
| `stuck s` | `4427.0` |
| `stuck spots 2+` | `49` |
| `no way` | `5487` |
| `failed searches` | `3119` |
| `floors expanded` | `564,783,595` |
| `jump presses` | `955` |
| `jumps failed` | `112` (`11.73%`) |
| `gap takes` / `gap takes failed` | `784` / `98` (`12.50%`) |
| `steals (owner tally)` | `17` |
| `raids started` / `raid stole` | `282` / `8` |
| `held-line entries fatal` | `636` |
| `collect in_killer_lane` | `27` |
| `camper_runs_3` / `camper_run_kills` | `124` / `404` |

## Clean uncontended `JOBS=4` 16-map CPU check (seed 7, `b9434375f`; `cacc36a7e` `+0.1%` neutral)

| Map | Batteries (`day_2`) ms/s | Batteries p99 / max poll | TDM (`day_4`) ms/s | TDM p99 / max poll |
|---|---:|---:|---:|---:|
| Rudnya (`m1`) | `50.1` | `4.3 / 18.3 ms` | `34.6` | `3.1 / 14.8 ms` |
| School (`m2`) | `44.9` | `4.1 / 23.3 ms` | `33.9` | `3.4 / 16.8 ms` |
| Vostok Radar Station (`m3`) | `54.1` | `4.6 / 24.8 ms` | `33.5` | `3.2 / 14.4 ms` |
| Chemical Plant (`m4`) | `46.0` | `4.3 / 26.7 ms` | `38.0` | `3.5 / 14.5 ms` |
| Tarakanovsky Fort (`m5`) | `45.8` | `4.1 / 22.0 ms` | `44.3` | `4.0 / 15.5 ms` |
| Mamayev Kurgan (`m6`) | `76.2` | `6.3 / 26.9 ms` | `57.3` | `5.4 / 13.1 ms` |
| Vector Laboratory (`m7`) | `45.9` | `4.4 / 23.4 ms` | `32.0` | `2.8 / 9.7 ms` |
| Cologne (`m8`) | `49.8` | `4.7 / 21.7 ms` | `41.9` | `3.8 / 15.4 ms` |
| **16-map mean / worst** | **`45.52 ms/s` mean** | **`76.2 ms/s` worst map** | **`26.9 ms` worst poll** | **`16` maps** |

# Lone play: Free for All, its twists, Catch the Battery, Arms Race

The limits were written before the first run (2026-12-22) and are read by `ab-read.py` (`lone_read.py`, `GATES`; a test holds this
table and that one together). A run that misses one is a failed gate. **GUESS** marks a number with no measurement behind it; it is
still a limit. To change one: write the new number and its reason here, before the next run, never after the run that missed it.

A *room* below is a version, a map and a size, its seeds pooled. *Short cells* are 240 s; *end cells* run to the rule's end or 15:00.
OFF and ON are the change's two sides. **Rooms** is a run of rooms of one arm each, as a live room is; **mixed** is a run of rooms
with both arms by place (`ARMS=by-place`).

| gate | limit | mark | run | read over | why this number |
|---|---|---|---|---|---|
| mixed room, pace | at least 0.98 | | mixed | ON's kills a place-minute over OFF's, short cells, all maps | the limits of the bots' route plan: -0.02 in all |
| mixed room, worst map's pace | at least 0.90 | | mixed | the same by map, both sizes together | the same plan: -0.10 on a map |
| room against room, pace | 0.90 to 1.10 | | rooms | the same between arm B's rooms and arm A's; not read when the change's aim is pace (`CHANGE=pace`) | a live room has one arm: it must stay the same game |
| room against room, time to the goal | 0.90 to 1.10 | | rooms | end cells, mean length; a match the clock ends counts with its whole length; not read with `CHANGE=pace` | the same |
| zone deaths | 0 | | both | all cells, zones hurting (`SRP_BENCH_ZONE_DAMAGE=1`) | the team gate's |
| lockouts and loops | 0 | | rooms | all cells: `verdict stuck: SPREAD`, `verdict no way` no `LOOP`: what one match of ON has over OFF's, no more | the team gate's |
| CPU, clean mean of a size | at most 50 ms/s | | rooms, `CPU_CHECK=1` | mean over the maps, for rooms of 8 and of 10 apart; every map and size of the run must tell its cost | the team gate's: the match thread is the same one |
| CPU, worst clean poll | at most 30000 us | | rooms, `CPU_CHECK=1` | thread CPU, any map and size | the team gate's |
| commander passes a poll | at most 2 | | rooms | the most in any match | the lone commander's rule |
| memory of the side states | at most 8 MB | GUESS | rooms | rooms of 10 at the match's end | an estimate said tens of KB to a few MB |
| searches under way | at most 2 | | rooms | the most in any match | the search lanes' rule |
| memory of the offline program | at most 1500 MB | | `--offline-peak-mb` | peak of a 10-place offline match on the largest new map | a 32-bit program has 2 GB; a quarter kept free |
| bots without a play | 0 | | both | times a living bot had no play past one commander pass | the solo loop's rule |
| traps near a spawn | 0 | | both, not `race` | traps laid within the lone clear radius of a spawn point; Arms Race has no traps | the trap rule |
| stranded lives | 0 | | both | lives of 10 s or more that never stand on a floor with a way back to the map's main area, every offered map; how far they walk says nothing (a cut-off roof can be 463 m2) | a bot that cannot get to the match is no player in it |
| spawns with no way off | 0 | | both | lives that begin on such a floor, however short, every offered map | no spawn point without a way off is accepted |
| lives given up in a match | at most 1 | GUESS | rooms | the most in any match, all cells: lives a bot gave up after 30 s of getting nowhere (`self_kill: nowhere` in the log says where and what failed) | each is a spot of the map or a fault of the walk to look at |
| matches with a life given up | at most 5 % | GUESS | rooms | of all cells; fewer than 20 matches count as 20 | none in 28 whole matches of the first build with the rule; before it 4 bodies in 132 matches stood fast for 90 s |
| lives ended in 10 s | at most 19 % | | rooms | of the deaths, short cells, all maps | the humans' highest group: rooms of 7-9 (18.6 %) |
| deaths out of rounds | at most 2 % | GUESS | rooms | of a room's deaths, the worst room | above it a dry bot needs a play of its own |
| knows of no enemy | at most 25 % | GUESS | rooms, not `catch` | of the living time, the worst map: has sensed none in the last 20 s; in `catch` the carrier's dot is known to all | humans' lives are 24-38 s, their fights at 15 m |
| three on one | at most 10 % | GUESS | rooms | of a room's kills, those with three or more bots firing at the victim in his last 2 s; the worst room | no pile on one fight |
| three on one, ON less OFF | at most 0 % | | rooms, `CHANGE=piling` | the same share, all rooms, ON's less OFF's | the two rules against piling must not add to it |
| the human's share of shots | 0.70 to 1.50 | GUESS | rooms with the stand-in human | the bots' shots at him over an even share (one of each bot's others) | the code's even hand only: the stand-in is a bot |
| the human's share of traps | 0.70 to 1.50 | GUESS | rooms with the stand-in human | catches in the bots' traps, the placer's own left out | the same |
| the dial in its band | at least 80 % | GUESS | `SRP_BENCH_HUMAN_DIAL=on` | runs in which a look of the dial reads its window (the K/D; in `catch` the best bot's held time over the best human's) inside the band by 300 s | 8 of 10 runs |
| the dial out of its bracket | 0 | GUESS | `SRP_BENCH_HUMAN_DIAL=on` | polls with a skill outside the tier's bracket | the bracket is a clamp |
| the artefact lies | at most 30 % | GUESS | rooms, `catch` | of the play time, short cells | Grab |
| from lying to taken | at most 20 s | GUESS | rooms, `catch` | median, short cells | Grab |
| a carrier's hold | at least 10 s | GUESS | rooms, `catch` | median of a take, short cells | Evade |
| a carrier's hold, ON over OFF | at least 1.15 | GUESS | both, `catch`, `CHANGE=evade` | the same median, ON's over OFF's | Evade |
| matches the hold ends | at least 25 % | GUESS | rooms, `catch` | of the end cells: ended by 180 s of holding, not the clock | the mode's own end |
| he dies once in | at most 25 s | | rooms, `HOLDER` | the time he held the artefact over his deaths meanwhile | people's holders: 20 s |
| his hold, mean | at most 22 s | | rooms, `HOLDER` | all his holds, the match's end cutting one off | people: 18 s |
| of it in holds of 30 s and more | at most 60 % | | rooms, `HOLDER` | of the time he held it | people: 47 % |
| his share of the holding | at most 40 % | | rooms, `HOLDER` | his held time over everyone's | people: 30 to 46 % for the best of a match |
| matches he wins by the hold | at most 34 % | | rooms, `HOLDER` | of the end cells | one in three; people's full rooms ended by the hold in two of three, by the best of eight to eleven |
| the first of them | at least 400 s | | rooms, `HOLDER` | the shortest match he won so; none won is a pass | people: 625 and 670 s |
| others' deaths at his door for each of his | at most 1.20 | | rooms, `HOLDER` | within 15 m of him, one world in 5 s, as the people's were read | people: 0.8 |
| who came to him, ended by him | at most 40 % | GUESS | rooms, `HOLDER` | of the lives seen for 2 s in his hold that came within 10 m on his floor | a man who comes ready wins half his duels or more |
| his kills he hit first | at most 60 % | GUESS | rooms, `HOLDER` | of his kills while he held it | the same |
| grenades at his place, a minute | at least 1.00 | GUESS | rooms, `HOLDER` | a bot's grenade thrown at a place within 8 m of him, over the time he held it | a man in a corner is a grenade's mark |
| in the ring round him, on his floor | at least 40 % | | rooms, `HOLDER` | of the others seen 10 to 20 m from him, one world in 5 s | people: 43 % |
| lies and is offered to nobody, a match | at most 0 s | | rooms, `HOLDER` | time the artefact lay with a bot within 30 m and Grab offered to no bot, in spells of 10 s and more | the bots take it wherever a person can |
| lies after his hold | at most 10 s | | rooms, `HOLDER` | median | people: 10 s |
| a bot holder dies once in | at least 20 s | | rooms, `HOLDER`, `CHANGE=hold` | as for him, of the bots' holds | people's holders: 20 s |
| the others' deaths a minute each | 1.70 to 2.40 | | rooms, `HOLDER` | while anybody holds it, one world in 5 s | people 2.1, the bots of the four live matches 2.0: it is not to move |
| the holder no person, off level | at most 2 spreads | | rooms, `HOLDER_AS_BOT=B`, `CHANGE=mark` | how far apart the arms are in the first, the seventh and the eighth of these limits: the farthest, in standard errors of the difference | nothing may read who is a person |
| matches at the battery rung | at least 25 % | GUESS | rooms, `race` | of the end cells: a body on the battery rung before 15:00 | 30 own-gun kills at 1.1 a place-minute is near the clock |
| of those, ended by a strike | at least 50 % | GUESS | rooms, `race` | of the end cells at the battery rung, ten or more | Strike |
| strikes landed | at least 20 % | GUESS | rooms, `race` | of the strikes pressed, ten or more, end cells. One wins the match, so this is at most five swings for each match won | Strike |
| A/A, off level | at most 2 spreads | | both, `CHANGE=aa` | how far the pace of two equal arms is from 1 | two equal arms must read level |
| A/A, worst map's spread | at most 5 % | | both, `CHANGE=aa` | the standard error of a map's pace ratio, from match to match | the seeds a cell are chosen so |

Each version is read alone, against all of these but the other modes' own; so a twist must meet the plain game's, with one difference:
**a twist's pace is a `SIGN`, not a gate** (the first four lines). The stand-in's bullets go by the tier's role kit of a gun, or by a plain
one where no role has it, and a twist deals about 50 guns that no role has: its pace says how the bots move and shoot, not how strong the
gun is. What decides for a twist are the zeros, the shares and the CPU.

**A holder who stays** (`HOLDER`, `cells-catch-holder.env`, 2026-12-23). The bots' own holder runs about the map with the artefact and is dead
in 13 s, so rooms of bots alone, or with a stand-in who plays as a bot, never show a man who takes it to a corner and stays there. In four live
matches such a man won each time, in 262 to 488 s. These rows are read in cells whose place 0 is him, and there alone; the mode's
other rows are of the bots among themselves and are read in cells without him. Most of the limits are from three full matches between people,
read by the same yardstick; the GUESSES are said so. His numbers against the bots of 2026-12-23 stand beside the arms' in the reader's own
table (`holder_read.py`, which also reads them from the live server's match-end line).

What the stand-in is worth against the bots of 2026-12-23, by 48 matches of these cells and 72 of the four recorded spots, the difficulty dial on. Beside
the live numbers is what four matches can say of them, nine times in ten:

  | | live | the cells | the four spots |
  |---|---|---|---|
  | he dies once in | 51 s (35 to 91) | 43 | 46 |
  | his hold, mean | 40 s (28 to 56) | 36 | 38 |
  | of it in holds of 30 s and more | 91 % (79 to 97) | 79 | 83 |
  | his share of the holding | 74 % (67 to 82) | **37** | **41** |
  | matches he wins by the hold | 4 of 4, in 460 s (median) | 62 %, in 489 s | 69 %, in 624 s |
  | others' deaths at his door for each of his | 2.6 (1.6 to 4.6) | 2.3 | 2.2 |
  | who came to him, ended by him | 60 % (47 to 73) | 46 | 47 |
  | his kills he hit first | 86 % (76 to 97) | 72 | 69 |
  | of his staying, a living bot within 12 m on his floor | 20 % (16, 18, 21, 25) | 28 | 20 |

- Judge a change by how long he lives, how long he holds, the long holds, the matches he wins and the deaths at his door: all five fail their limits
  against these bots, as they should. At his spot he is the live player: he dies there 1.0 times a minute (0.7) and kills from 3, 6 and 10 m
  (5, 6 and 12, quartiles).
- **His share is too low**, and at its limit already: no judge of a change. He takes the artefact after 30 % of the bots' holds, the live player did
  after 12 of 22; and about a third of what the live player held he had from takes that no bot was offered.
- **Who hit first** reads low in the bench for everyone: the bots who hold it hit first in 65 % of their kills, bots live in 80 %. Live it is
  flattered: a world shows a living body's hits of the last half second only, a dead one's all, so the killer looks less hit than he was.
- Two runs of 24 matches with nothing changed had 41 and 50 % for his share: read a change over 48 and more, and fix the seeds and the rule before.
- **The dial** (`SRP_BENCH_HUMAN_DIAL=on`, set in the cells). Without it the bench takes him for a bot. A dial that goes by kills then stands still, at
  0.75; one that goes by the held time sees no person hold and takes the bots down to 0.30 within eight minutes. Before a long run of a change of the
  dial read its notes in one match ("the room's skill ... -> ...").

What the settings of a run do to the limits:
- **The routes** (`bot-routes.json`). The team gate's numbers above were recorded with them (its header names the file), and the live server has them.
  The team runs of the Free for All release left them out, in both arms: every one from 2026-12-22 05:22Z to 2026-12-23 00:17Z (the gates of its
  parts, the whole branch against main, Research and Batteries by themselves, the 16-room CPU run). The script's help said it took the file by
  itself, and it did not; it does now. What those runs said of one arm against the other stands, for bots without routes; their counts are not to
  be set beside a run with them. Untouched: all team runs up to 2026-12-18 and the decision digests of that release, which name the file. The file
  has no route of a lone mode, so lone play's runs and limits stand as they are.
- **The hit model** (`SRP_BENCH_HIT_MODEL`). Every limit above but those of the holder was recorded with it unset: a shot hits within 0.45 m of the
  chest. `on` is the game's: the player's hit shapes, the bullet's flight, the bot's own error of place. In Catch the Artifact on School and
  levels 7 and 8, highest tier, the bots off the hold died 2.43 times a living minute with it unset, 2.05 with it on, and 1.92 in the live
  matches there; of these, from beyond 20 m 0.95, 0.67 and 0.40 times. So with it unset a run's fights are too many and too
  far. The holder's cells have it on. No other limit has been read with it: a run that sets it is not to be read against them.
- **The skill of the tiers.** The admin page's numbers are the build's own defaults since 2026-12-22 (`SkillTuning`): 0.5 for the lowest tier, 0.6, 0.75.
  A run says nothing of them and moves no limit.

What the table leaves to the reader's rules:
- A number the log does not have is `NOT-MEASURED`. A share with an even part of under 10 events, a share of under 10 strikes or matches
  at the rung, and traps where none was laid are `TOO-FEW`. Neither is a pass: the verdict is `INCOMPLETE`.
- The zeros are read in both kinds of run. Every other limit on how the bots play is read in rooms, for a live room has one arm.
- An A/A run plays arm B on other seeds (`SEED_OFFSET_B`): with the same seeds the two arms decide the same and the spread is 0 by
  construction. A map's spread is what the limit of 0.90 on a map stands on, so it, and not that of all maps together, sets the seeds.
- Eight seeds in both sizes, for every change (2026-12-22, an estimate from 20 rooms with two seeds each, before the A/A run): one seed's
  ratio of two rooms has a spread of 6.7 %, of a mixed room's halves 15.7 %; with 8 seeds a map's is 1.7 % and 3.9 %, all maps' 0.5 % and
  1.2 %. A change that does nothing then misses either limit of the mixed room in about 1 run of 20.
- An A/A run has one build in both arms, so every limit that compares no arms is read over both.
- No limit: the stuck spots of the ON arm itself, a map's matches together. `lockouts and loops` cannot see a spot that both arms have, or
  one that holds many bots for a few seconds each, and on the first builds no arm is what players have. A limit is written from the A/A run.
- No limit: a match's length and the kills by role, printed by map and size beside the humans' band. The default size is chosen from them.

# Artifact Hunt

The limits were written on 23 and 24 December 2026, before the first match; one that was set anew after it says by what. They are read by
`hunt_read.py` (a test holds this table and its own together). **Must hold**: the run fails by it. A miss of another line is printed and is a
decision. To change a limit: write the new number and its reason here before the next run, never after the run that missed it.

*People* are the players of the 14 recorded matches of 10 to 13 December 2026: 195 minutes, 520 living players at an appearance, 177 carries. The
reader was held against them: read by it, their matches have 42 % past the middle, 12 % at their base, 14 s to the first take, 46 % of the
carries delivered. **GUESS**: no measurement stands behind the number.

A value is the mean of the matches, each match's own first; with *all* in the last column, all cases of the run together. The longest cut round
is the longest of them all.

The cells are a live match's (`cells-hunt.env`): the game's hits, zones that hurt, and the skill that follows the score on, for the side behind
gets better bots by it and that is in how matches end. A head-to-head is played without that rule.

| line | limit | must hold | why this number |
|---|---|---|---|
| keys and turns a bot is given in a round's fade and countdown | at most 0 | yes | the mode's rule: nobody acts till the round begins. The bench's game applies them, so that a bot that does not wait is seen |
| matches won with five deliveries | - |  | people 6 of 14. The skill that follows the score holds equal sides together, so few of them get to five: 18 % by the calculation below, 33 % without that rule |
| matches that the side behind at half time wins | at most 33 % |  | the skill that follows the score helps the side behind on purpose. The limit is the upper end of the 28 to 33 % that a calculation round by round gives equal sides; 22 % without that rule. 142 matches had 31 %, with 4 points of chance either way; 45 matches have 7 |
| matches that come to sudden death | at most 35 % | yes | the match's pace; people 3 of 14, and sides of equal bots are level more often: GUESS |
| matches that end in a draw | at most 10 % |  | people 1 of 14: GUESS |
| a round, from its start to its delivery | at most 196 s | yes | the match's pace; people's slowest match, by the median of its rounds |
| the longest round that a match's end cut | - |  | of all matches together; such a round is not in the line before. People's longest took 313 s |
| artefacts delivered in 10 minutes | at least 2.5 |  | people 4.0: GUESS |
| at the appearance: bots past the middle | 30 % to 50 % |  | people 40 %: the margin a GUESS |
| at the appearance: bots within 20 m of their base | at most 19 % |  | people 13 %, 7 to 19 over the matches |
| at the appearance: bots on the ground of a point | 35 % to 65 % |  | the ground is 25 m across (`objective::GROUND_M`); people stand a median 23 m from the nearest: the margin a GUESS |
| the wait from 20 s on: a bot's time in stays of 15 s within 6 m | at most 25 % |  | people 17 %: the margin a GUESS |
| the wait: deaths in a minute that a bot lives | 0.45 to 1 |  | people 0.68: the margin a GUESS. Not by everybody's minute, living or dead: of the people not all were in their match to its end |
| from the appearance to the first take | 9.5 s to 16.6 s |  | the middle half of people's matches |
| it lies and is offered to no bot of a side that has one near | at most 0 s | yes | the fault that Catch the Artifact had. `bots/holds.rs` counts it: near is 30 m. As there, only times of 10 s and more: under that it is a side between two asks, after the one it sent has died |
| it lies and zones keep every bot near from it | - |  | told apart from the line before: a bot goes into no zone that it does not bear in what it wears, so where the artefact lies deep in one the lowest level of the bots leaves it |
| artefacts nobody takes | at most 5 % |  | of those a bot could have had: people 2 of 85, the margin a GUESS |
| artefacts that zones put out of every bot's reach | - |  | no bot was ever offered it, for its suit bears no way there or none home: it leaves such a one, as a player of sense does |
| takers dead within 10 s | at most 39 % |  | the middle half of people's matches, 25 to 39 % |
| until a dropped one is taken again | at most 10 s |  | people 4 s by an enemy, 9 s by a mate |
| bots' carries that end in a delivery | 33 % to 62 % | yes | people's lowest and highest match; how many hunt a carrier is set by it |
| bots' carries longer than two minutes, a match | at most 0 | yes | the one that the match's end cut too: a bot that never lets go of it stops the match, and is in no other line. People's longest of 177 took 67 s |
| bots' deliveries through a zone that hurt the carrier, a match | - |  | the ways home on levels 1, 3, 4 and 5 lead through some |
| bots a zone killed with it, a match | - |  | a carrier goes only where his suit bears the way |
| 5 s after a far take: an enemy nearer to the taker's base than he is | at least 60 % |  | bots cut a carrier off as well as they can, at every level; people 39 %. Far is more than 45 m from the taker's base: GUESS |
| carries with an enemy at the base while its carrier is far off | at most 5 % |  | nobody waits in the other side's base: within 20 m of it, its carrier more than 40 m from it; people 6 % |
| carries with two of the bots sent to cut him off side by side | at most 10 % |  | within 6 m for 5 s: they are sent to posts apart. Not while he stays or is late, when they are sent to him: GUESS |
| mates ahead of a bot that carries it | at least 0.5 |  | of his four or more living, within 30 m: people 0.6 to 0.7 |
| carries with the carrier stuck for 5 s | at most 2 % | yes | he means to walk and stays within a metre: GUESS |
| a bot's way with it over the straight line | - |  | people 1.2 |
| where a carrier falls: the nearest enemy behind him | - |  | people 24 m |
| lives ended within 10 s of a wave | at most 15 % |  | people 7 to 12 % in Free for All: GUESS |
| from a wave to its last bot's first step | at most 1 s |  | a side's bots share the searches of a poll: GUESS |
| bots' traps by a base or by a point | at most 0 | yes | the bots' rule: none within 20 m of a base's box (`objective::BASE_KEEP_M`) or 5 m of a point, over the ground, less the 0.7 m that one may land beside the place chosen for it |
| matches that end in a draw, begun level near the end | at most 25 % | yes | the limit on draws over the limit on sudden deaths, by matches begun at 2:2 with 30 s to go |
| he dies with it once in | at most 25 s | yes | the model holder, *all*: people 20 s in Catch the Artifact |
| matches his side wins by the clock while he has it | at most 10 % | yes | keeping it must not win: GUESS |
| his speed with it | 2.5 m/s to 3.1 m/s | yes | the model carrier's check, without which the run says nothing: people 2.7 to 2.8 |
| his way with it over the straight line | at most 1.3 | yes | the same: people 1.1 to 1.2 |
| his steps with it that he stands | at most 5 % | yes | the same, *all*: steps of 5 s under 0.4 m/s; people 1 % |
| his steps with it that he shoots in | 5 % to 12 % | yes | the same, *all*: people 8 % |
| his carries that end in a delivery, bots of 13-15 | 15 % to 62 % |  | *all*. The floor is 33 % against the lowest level, 25 % against a middle one: people 44 % between themselves; the floors a GUESS |
| his deaths a minute | 0.5 to 1.3 |  | people 0.6 to 1.3 by the phase of a round |
| rounds won by the side that has the change | at least 60 % | yes | *all*: a head-to-head, the bots sent to cut the carrier off on one side alone: GUESS |

Read with `ab-read.py` on the same cells, by the team gate's limits: `verdict stuck: SPREAD`, `zone deaths`, `deaths dry`, the worst poll. The
load is held to the Batteries cells of the same maps in the same run, alone on the machine.
