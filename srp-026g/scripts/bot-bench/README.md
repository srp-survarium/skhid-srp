# bot-bench

Portable local A/B bench kit for Player vs Bots (`v026g::bots::tests::real_bot_cost`).

- `offered.env`: portable preset for the 16 offered PvB maps (levels 1–8 in Batteries mode 2 and
  Team Deathmatch mode 4, 8v8, 180 s, 20–150 ms ping). Contains no machine-specific paths.
- `run-ab.sh`: runs paired Arm A vs Arm B matches across the offered maps and seeds, verifies 0
  failed matches and grid-cache reuse, optionally runs a clean uncontended `JOBS=4` 16-map CPU
  check (`CPU_CHECK=1`), and scores the folder with `ab-read.py`.
- `ab-read.py`: read-only scorecard reader computing paired deltas, z-scores, `PASS`/`WARN`/`FAIL`
  verdict, CPU and poll-max tripwires (`<= 50 ms/s`, `30,000 us` spike limit), stuck-spot
  lockout/loop checks, tactical/camper/raid summary, and clean CPU summary.
- `lone_read.py`: the part of `ab-read.py` for lone play (Free for All, its twists, Catch the Battery, Arms Race): every
  limit with the number measured beside it. See "Lone play" below.
- `open_fire_read.py`: how the bots of each arm open fire at men that leaves hide, by the share hidden, beside live people.
- `test_ab_read.py`, `test_lone_read.py`, `test_open_fire_read.py`, `test_run_ab.py` (Linux: run-ab.sh with a stand-in for the test binary): unit
  tests (`python3 -m unittest discover -s srp-026g/scripts/bot-bench -p 'test_*.py'`, registered as `tools/check bot-bench`).
- `cells-ffa.env` (`CELLS=...`): lone play's cells.
- `cells-catch-holder.env`, `cells-catch-spots.env`: Catch the Artifact with a stand-in who takes the artefact to a corner and stays there, at the
  corner his own rule picks or at four recorded ones; `holder_read.py` reads what came of his holds, in a bench log and in the live server's.
- The bots have the live server's settings: `bot-routes.json` beside the maps (`SRP_BOT_ROUTES=off` plays without), and the skill of each tier, which
  is the build's own default.
- `cells-digest-smoke.env`, `cells-digest-checkpoint.env` (`CELLS=...`): the refactor gate's digest runs, with Timed
  batteries (mode 3), Research (mode 5) and Faction Wars cells; `FINGERPRINT=1` writes each match's per-tick fingerprint
  (`SRP_BENCH_FINGERPRINT`) and `REQUIRE_IDENTICAL=1` fails the run unless every cell decided the same in both arms.
- `cells-digest-lone.env` (`CELLS=...`): the same digest run for the lone modes (Free for All, its twists, Catch the
  Artifact, Arms Race), each match to its end, with the stand-in human's duels moving the difficulty dial. A change of
  one mode's play names the others in `MODES`: they must stay as they were.
- `MODES=factions`: a Faction Wars cell is the Batteries map with `SRP_BENCH_FACTION_WARS=on`: the bots are armed by the
  server's own draw and arming of the two factions, and its log says which (`faction wars: tier ...`). It is there for
  digests: the stand-in's bullets, armour and stamina still go by the role kits, so its win rates mean nothing. Identical
  digests are not proof enough for a change of the arming: a changed fall scale, technical skill, trap habit or shared
  reserve left four of these cells as they were. The golden of `tests/kits/faction_arms.rs` sees each of them. Both arms
  must have the setting; a build without it fails the cell (`MODES="batt tdm timed research"` leaves the cells out).
- `digest-compare.py`: the per-cell comparison of the decision digests and fingerprints, naming a differing cell's
  first differing tick (`test_digest_compare.py`).
- `baseline.md`: current pre-release rev-78 baseline numbers for comparison, and the limits of lone play with their reasons.

## Quick start

Compare two checkouts (builds both release `--lib` test binaries automatically):

```bash
SRP_MAPDATA_DIR=/path/to/mapdata \
SRP_GAME_DATA=/path/to/server-game-data.db \
SRP_BENCH_GRID_CACHE=/path/to/bench-grid-cache \
SRC_A=/path/to/baseline/srp-026g \
SRC_B=/path/to/candidate/srp-026g \
JOBS=8 \
CPU_CHECK=1 \
OUT_DIR=/path/to/ab-out \
  bash srp-026g/scripts/bot-bench/run-ab.sh
```

Or reuse prebuilt `match-server` `--lib --release` binaries (`BIN_A` / `BIN_B`), or run a
tuning-only A/B on a single binary:

```bash
SRP_MAPDATA_DIR=/path/to/mapdata \
SRP_GAME_DATA=/path/to/server-game-data.db \
SRP_BENCH_GRID_CACHE=/path/to/bench-grid-cache \
BIN_A=/path/to/match_server-test-bin \
SRP_BENCH_TUNING_B='{"combat":{"crouch_aim":true}}' \
JOBS=8 \
OUT_DIR=/path/to/ab-tuning \
  bash srp-026g/scripts/bot-bench/run-ab.sh
```

Every bench run starts from the bots' defaults with one rule off: the skill that follows the score (`skill.score`: better bots for
the side behind, weaker aim for the side ahead). It works against whichever arm leads, so it would hide a difference between two
arms. A run that is about that rule, or about how whole matches end, turns it on for both teams: `SRP_BENCH_SCORE_SKILL=on`.

Score an existing run folder (pass `--strict` to exit 1 on `FAIL`, `deaths dry > 0`,
`zone deaths > 0`, `LOCKOUT`, or `LOOP`):

```bash
python3 srp-026g/scripts/bot-bench/ab-read.py /path/to/ab-out --strict
```

## Artifact Hunt

`MODES=hunt` (or `CELLS=cells-hunt.env`, which sets the maps, the game's hits and zones that hurt) plays whole matches of Artifact Hunt by the
rule's own crate. `hunt_read.py` reads them against the limits of `baseline.md`, "Artifact Hunt"; `ab-read.py` reads the same cells for stuck
bots, zone deaths and cost. The map data folder needs the `level_<nn>_day_ah.mapdata` files. What the bots do is read from one program on two
sets of seeds: arm B plays the seeds of arm A and `SEED_OFFSET_B` more (1 if unset).

```bash
# The mode as a whole, at one level of the bots (SRP_BENCH_TIER: 4-5 the lowest, 13-15 the highest) and one size of a side.
CELLS=cells-hunt.env SRP_BENCH_TIER=13-15 SIDES=8 SEEDS=201 BIN_A=... OUT_DIR=... bash srp-026g/scripts/bot-bench/run-ab.sh
# How matches end: every match begins at 2:2 with 30 s to go.
CELLS=cells-hunt.env SRP_BENCH_HUNT_START=2,2,870 SEEDS="241 242 243" SEED_OFFSET_B=10 ... bash srp-026g/scripts/bot-bench/run-ab.sh
# A person who carries the artefact home as people do, against one level of the bots.
CELLS=cells-hunt.env SRP_BENCH_HUMAN=0 SRP_BENCH_HUMAN_PLAY=carrier SRP_BENCH_TIER=4-5 SEEDS=221 ... bash srp-026g/scripts/bot-bench/run-ab.sh
# A person who keeps the artefact on the side that leads by a round, five minutes to go, his mates leaving it to him: in a corner, or on the move.
CELLS=cells-hunt.env HOLDER=0 SRP_BENCH_CAMPER_KEEPS=moving SRP_BENCH_TIER=13-15 SEEDS=231 ... bash srp-026g/scripts/bot-bench/run-ab.sh
# A play on one side alone, by the rounds that side wins; the arms change its side.
CELLS=cells-hunt.env SRP_BENCH_ONE_SIDE=on SRP_BENCH_TUNING_A=... SRP_BENCH_SIDE1_TUNING_B=... H2H_TESTED=A=0,B=1 ... \
  bash srp-026g/scripts/bot-bench/run-ab.sh
# A run that missed a limit is played once more on other seeds, and both are read together.
python3 srp-026g/scripts/bot-bench/hunt_read.py /path/to/first /path/to/again
```

## Lone play

`MODES` takes `ffa`, the twists `racket`, `cowboy`, `roulette` and `pistols`, `catch` and `race`. They are runs of their own: a
folder has team cells or lone cells, and each version is read against the limits of `baseline.md`, "Lone play". A cell is
`<version><places>[end]-m<map>-s<seed>`: `ffa10-m3-s7` is 240 s of Free for All in a room of 10, `catch8end-m6-s1` a match to
its end. `CELLS=cells-ffa.env` sets the maps, sizes, seeds and lengths; settings before the call win over it. The map data
folder needs the `_8` projects' `.mapdata` files.

A change is read twice, with the change behind a tuning switch (here `x.y`) or in a build of its own (`BIN_B`, rooms only):

```bash
# Rooms of one arm, as a live room is: every limit but the mixed room's two. CHANGE says what a limit depends on
# (`ab-read.py --help`): a change that is meant to make the game faster is not held to the old pace.
CELLS=cells-ffa.env CPU_CHECK=1 CHANGE="pace" SRP_BENCH_TUNING_A='{"x":{"y":false}}' BIN_A=... OUT_DIR=... \
  bash srp-026g/scripts/bot-bench/run-ab.sh
# Both arms in every room: the change's own strength, ON's kills against OFF's in the same matches. TUNING_A is OFF
# (crew 0), TUNING_B is ON (crew 1); the crews change places between a seed's logs A and B.
CELLS=cells-ffa.env ARMS=by-place SRP_BENCH_TUNING_A='{"x":{"y":false}}' SRP_BENCH_TUNING_B='{"x":{"y":true}}' BIN_A=... OUT_DIR=... \
  bash srp-026g/scripts/bot-bench/run-ab.sh
```

How many seeds a cell needs is measured, not chosen: an A/A run (`CHANGE=aa SEED_OFFSET_B=100`, either kind) prints the spread
of a map's pace and the seeds that bring it under 5 %. Arm B plays other seeds in it, because equal arms on equal seeds decide
the same.

The dial has a run of its own, with a stand-in human whose skill the dial does not move:

```bash
CELLS=cells-ffa.env LENGTHS=end END_MAPS=3 PLACES=10 END_SEEDS="1 2 3 4 5 6 7 8 9 10" CHANGE=aa SEED_OFFSET_B=100 \
  SRP_BENCH_HUMAN=0 SRP_BENCH_HUMAN_PLAY=hunter SRP_BENCH_HUMAN_DIAL=on BIN_A=... OUT_DIR=... bash srp-026g/scripts/bot-bench/run-ab.sh
```

Verdicts: `PASS`; `FAIL` (a limit missed, or a log missing or not of its cell); `INCOMPLETE` (nothing missed, but a number the
limits need was `NOT-MEASURED` in the logs or stands on `TOO-FEW` events). The report ends with what is no limit: kills a
place-minute, the length of a match and the kills by role, by map and size.

In lone cells zones hurt (`SRP_BENCH_ZONE_DAMAGE=1`) and stuck episodes are told (`SRP_BENCH_STUCK_EPISODES=1`), so `zone deaths`
and `verdict stuck` have something to see. `offered.env` sets neither: in a team run both are 0 whatever the bots do, unless the
caller sets the two (`run-ab.sh` passes them to both arms).

See `srp-026g/docs/BOT-MAPS-AND-BENCH.md` for the full local data setup and release-gate checklist.
