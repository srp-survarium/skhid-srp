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
- `test_ab_read.py`: unit tests (`python3 -m unittest discover -s srp-026g/scripts/bot-bench -p 'test_*.py'`,
  registered as `tools/check bot-bench`).
- `cells-digest-smoke.env`, `cells-digest-checkpoint.env` (`CELLS=...`): the refactor gate's digest runs, with Timed
  batteries (mode 3), Research (mode 5) and Faction Wars cells; `FINGERPRINT=1` writes each match's per-tick fingerprint
  (`SRP_BENCH_FINGERPRINT`) and `REQUIRE_IDENTICAL=1` fails the run unless every cell decided the same in both arms.
- `MODES=factions`: a Faction Wars cell is the Batteries map with `SRP_BENCH_FACTION_WARS=on`: the bots are armed by the
  server's own draw and arming of the two factions, and its log says which (`faction wars: tier ...`). It is there for
  digests: the stand-in's bullets, armour and stamina still go by the role kits, so its win rates mean nothing. Identical
  digests are not proof enough for a change of the arming: a changed fall scale, technical skill, trap habit or shared
  reserve left four of these cells as they were. The golden of `tests/kits.rs` (`faction_arms`) sees each of them. Both arms
  must have the setting; a build without it fails the cell (`MODES="batt tdm timed research"` leaves the cells out).
- `digest-compare.py`: the per-cell comparison of the decision digests and fingerprints, naming a differing cell's
  first differing tick (`test_digest_compare.py`).
- `baseline.md`: current pre-release rev-78 baseline numbers for comparison.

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

Score an existing run folder (pass `--strict` to exit 1 on `FAIL`, `deaths dry > 0`,
`zone deaths > 0`, `LOCKOUT`, or `LOOP`):

```bash
python3 srp-026g/scripts/bot-bench/ab-read.py /path/to/ab-out --strict
```

See `srp-026g/docs/BOT-MAPS-AND-BENCH.md` for the full local data setup and release-gate checklist.
