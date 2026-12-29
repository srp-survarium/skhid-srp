# Bot maps, local server setup, and A/B benching

This guide covers the complete local pipeline for Player vs Bots (PvB) in `srp-026g`: building
`server-game-data.db`, dumping `.mapdata` geometry, generating the leaves and grass files and optional
human-routes tables, prebuilding bot grids/sight trees/tactics, running paired local A/B benches,
and verifying the pre-release bot gate.

All game assets (`resources.db`, patches, `.mapdata`, `bot-leaves.bin`, `bot-grass.json`,
`bot-routes.json`, and `built/` caches) are proprietary game data or player recordings and **must
stay outside git**. Keep them in a local data directory (referred to below as `$BOT_DATA`).

## 1. Prerequisites and toolchain

- **Rust toolchain:** `srp-026g/rust-toolchain.toml` pins `nightly-2026-08-15` (matching
  `srp-026g/flake.nix`). Nightly is required for `#![feature(core_float_math)]` in `crates/ragdoll`
  and the client patches, and pinned for the LLVM enum-tag miscompile fix (`rust-lang/rust#159035`).
  - With Nix: `nix develop ./srp-026g` (provides Rust, OpenSSL, Python 3, pkg-config).
  - Without Nix: `rustup` reads `srp-026g/rust-toolchain.toml` automatically when you run `cargo`
    inside `srp-026g/`; install OpenSSL dev headers and Python 3.10+.
- **Verify the toolchain guard** after any toolchain update:
  ```bash
  cd srp-026g
  cargo test --release -p mapdata --test toolchain_enum_tags
  ```
- **Game files:** your own copy of stock Survarium 0.26g `resources.db` (build 2777) and any
  `resources.db.patch_<n>` files listed in `release/patches.tsv`.

Choose a local workspace folder for generated bot artifacts (outside the git checkout):

```bash
export BOT_DATA=/path/to/local-bot-data
mkdir -p "$BOT_DATA/mapdata"
```

## 2. Build `server-game-data.db`

The server reads all item, skill, weapon, mode, and map tables from `server-game-data.db`. Build
`srp-game-data` and `srp-check-game-data`, then assemble the database from stock `resources.db` plus
the active patches in ascending revision order:

```bash
cd srp-026g
cargo build --release -p resources-db --bin srp-game-data
cargo build --release -p srp --bin srp-check-game-data

./target/release/srp-game-data build \
  --db /path/to/resources.db \
  --patch /path/to/resources.db.patch_14=https://example.invalid/resources.db.patch_14 \
  --out "$BOT_DATA/server-game-data.db"

./target/release/srp-check-game-data "$BOT_DATA/server-game-data.db"
```

Pass one `--patch <file>=<url>` flag per patch in ascending order (for release builds with
`release.env`, `release/build-server-db --out "$BOT_DATA/server-game-data.db"` fetches and builds
directly from `release/patches.tsv`).

## 3. Dump `.mapdata` geometry

`mapdata-dump` extracts collision meshes, bullet materials, spawns, battery containers, and
anomalies from `resources.db` (and any map-modifying patches in mount order).

These 16 projects are the team bench's: the day of all 8 levels in Batteries (`day_2`, mode 2) and Team
Deathmatch (`day_4`, mode 4). Every project the offered maps need is a first name of a line of
`crates/session/src/v026g/bot-projects.tsv`; what is offered is `session::v026g::pvb::BOT_PLAYS`. Lone play
(Free for All and its versions) is on projects of its own, `day_8` of the levels, `v010b_cs_mp_bath/day_8` and
`v010b_cs_training_camp/day_8`, dumped the same way. So are Artifact Hunt's, `day_ah` of the 8 levels.

| Level | Real map name | Projects |
|---|---|---|
| `level_01` | Rudnya | `level_01/day_2`, `level_01/day_4` |
| `level_02` | School | `level_02/day_2`, `level_02/day_4` |
| `level_03` | Vostok Radar Station | `level_03/day_2`, `level_03/day_4` |
| `level_04` | Chemical Plant | `level_04/day_2`, `level_04/day_4` |
| `level_05` | Tarakanovsky Fort | `level_05/day_2`, `level_05/day_4` |
| `level_06` | Mamayev Kurgan | `level_06/day_2`, `level_06/day_4` |
| `level_07` | Vector Laboratory | `level_07/day_2`, `level_07/day_4` |
| `level_08` | Cologne | `level_08/day_2`, `level_08/day_4` |

Build and dump all 16:

```bash
cd srp-026g
cargo build --release -p mapdata --bin mapdata-dump

PROJECTS=()
for n in 01 02 03 04 05 06 07 08; do
  PROJECTS+=(--project "level_${n}/day_2" --project "level_${n}/day_4")
done

./target/release/mapdata-dump \
  --db /path/to/resources.db \
  --out "$BOT_DATA/mapdata" \
  "${PROJECTS[@]}"
```

If any release patch modifies level geometry or server objects (for example, `v011e-vostok-anomalies`
or map-layout patches), pass those patches in mount order with repeatable `--patch <file>` flags.

## 4. Generate `bot-leaves.bin` and `bot-grass.json`

Leaves and tall grass are not in the bullet mesh, so bots would see through them. Generate both files
with `scripts/foliage-volumes/foliage_volumes.py` (the leaves need numpy, and about 2 minutes for all maps):

```bash
cd srp-026g
python3 -I scripts/foliage-volumes/foliage_volumes.py \
  ./target/release/srp-game-data \
  /path/to/resources.db \
  "$BOT_DATA/mapdata/bot-leaves.bin"

python3 -I scripts/foliage-volumes/foliage_volumes.py --grass \
  ./target/release/srp-game-data \
  /path/to/resources.db \
  "$BOT_DATA/mapdata/bot-grass.json"
```

When placed inside `SRP_MAPDATA_DIR` with those filenames, `srp` loads them automatically (override
with `SRP_BOT_LEAVES` / `SRP_BOT_GRASS`, or set to `off` to disable). Without `bot-leaves.bin` no map is
offered against bots. See
`scripts/foliage-volumes/README.md` for details.

## 5. Generate optional `bot-routes.json`

`bot-routes.json` (format 2) supplies human flanking routes and high-ground perches for play 17
(`bots/routes.rs`). **Bots run without it** (falling back to roaming toward enemy exits), so this
step is optional for local development. A bench of the team modes needs it, for the live server has it:
`run-ab.sh` stops without it unless it is told to (`SRP_BOT_ROUTES=off`).

If you have `.srprec` match recordings, extract per-match tables with `srp-rec-table` and build a
format-2 table with `scripts/bot-routes/extract_routes.py`:

```bash
cd srp-026g
cargo build --release -p match-server --bin srp-rec-table

mkdir -p "$BOT_DATA/rec-tables"
for rec in /path/to/recordings/*.srprec; do
  name=$(basename "$rec" .srprec)
  SRP_GAME_DATA="$BOT_DATA/server-game-data.db" \
    ./target/release/srp-rec-table "$rec" "$BOT_DATA/rec-tables/$name"
done

python3 -I scripts/bot-routes/extract_routes.py \
  "$BOT_DATA/rec-tables"/* \
  --out "$BOT_DATA/mapdata/bot-routes.json"
```

See `scripts/bot-routes/README.md` for the full JSON schema, perch extraction (`perches.py`), and
grid-verified walked-floor refinement (`walked_floors.py`).

## 6. Prebuild bot maps and run `srp` locally

Each offered map needs three prebuilt files in `<SRP_MAPDATA_DIR>/built/` (`grid-*.bin`,
`sight-*.bin`, `tactics-*.bin`), keyed by the map file, `crates/mapdata` rules, and the fastest
bot's walk cap in `SRP_GAME_DATA`.

Build them ahead of time with `srp-build-maps`:

```bash
cd srp-026g
cargo build --release -p match-server --bin srp-build-maps

SRP_GAME_DATA="$BOT_DATA/server-game-data.db" \
  ./target/release/srp-build-maps \
  "$BOT_DATA/mapdata" \
  "$BOT_DATA/mapdata/built"
```

To print the exact filenames `srp` expects without building:

```bash
SRP_GAME_DATA="$BOT_DATA/server-game-data.db" \
  ./target/release/srp-build-maps --files "$BOT_DATA/mapdata"
```

### Shared cache of built maps (optional)

`srp-build-maps` can fetch grids and sight trees that another machine already built, and upload the ones it builds,
instead of building every map from scratch. It is off by default: with `SRP_MAP_CACHE` unset, a build reads and writes
no cache and never contacts a server.

| Variable | Meaning |
|---|---|
| `SRP_MAP_CACHE=on` | this PC's folder `~/.cache/srp-map-cache`, then the shared store: the folder `/srv/srp-map-cache` on the host the ssh alias `srp-map-cache` names (needs `HOME`) |
| `SRP_MAP_CACHE=dir:<folder>,ssh:<host>:<folder>` | the same, spelled out (tiers are read in order; also `share:<folder>`, `s3:<endpoint>/<bucket>`) |
| `SRP_MAP_CACHE_PUSH=on` | also upload what this build made to the shared store (trusted builders only): `on` or `1`; `off`, `0` or unset only reads it |
| `SRP_MAP_CACHE_PUSH_MEMO=on` | with `SRP_MAP_CACHE_PUSH=on`: also upload grids built with the grid job memo taking results unchecked (`SRP_GRID_MEMO=use`, or `verify=` below 1). Off by default: such grids are stored on this PC only (`stored here only`); `write-only` and `verify=1` builds upload as usual |
| `SRP_MAP_CACHE_WRITER=<name>` | the name written into claims and use lists (default: this machine's host name) |
| `SRP_MAP_CACHE_SSH=<program>` | the ssh program to run (default: `ssh`) |
| `SRP_MAP_CACHE_S3_KEYS`, `SRP_MAP_CACHE_S3_REGION`, `SRP_MAP_CACHE_CURL` | `s3:` tiers only: the keys file (`<key id>:<secret>`), the signing region (default `auto`), the curl to run |

A malformed setting (an unknown tier, another `SRP_MAP_CACHE_PUSH` or `SRP_MAP_CACHE_PUSH_MEMO` value,
`SRP_MAP_CACHE_PUSH_MEMO=on` without `SRP_MAP_CACHE_PUSH=on`, `on` without `HOME`) stops the build before
anything is built. If the host cannot be reached, it is reported once and not called again in that run; the build
builds what it would have fetched.

The ssh store needs a `Host srp-map-cache` entry in `~/.ssh/config` that reaches the host without a prompt
(`docs/notes/bot_map_cache.md` §5 has a template). This PC's own folder is always written: fetched files are copied
into it, so the next build here reads them locally.

A build that only fetches:

```bash
SRP_MAP_CACHE=on \
SRP_GAME_DATA="$BOT_DATA/server-game-data.db" \
  ./target/release/srp-build-maps "$BOT_DATA/mapdata" "$BOT_DATA/mapdata/built"
```

A build that also uploads what it built:

```bash
SRP_MAP_CACHE=on SRP_MAP_CACHE_PUSH=on \
SRP_GAME_DATA="$BOT_DATA/server-game-data.db" \
  ./target/release/srp-build-maps "$BOT_DATA/mapdata" "$BOT_DATA/mapdata/built"
```

Either way the build prints one `cache` line per file (fetched from which tier, or stored). The design, the checks on
every fetched file, eviction (`srp-map-cache gc`) and the release commands (`put-release`, `fetch-release`) are in
`docs/notes/bot_map_cache.md`.

For a release checkout with `release.env` configured, `release/build-bot-maps` automates building
all 16 offered maps and updating `release/bot-data.tsv`.

Run `srp` locally with PvB enabled:

```bash
SRP_GAME_DATA="$BOT_DATA/server-game-data.db" \
SRP_MAPDATA_DIR="$BOT_DATA/mapdata" \
SRP_PVB=on \
  cargo run --release -p srp
```

For quick local iteration on a single map without prebuilding all 16, you may pass
`SRP_BOT_MAPS_BUILD_AT_LOAD=on` (local servers only; never enable on production hosts).

## 7. Run paired local A/B benches and CPU checks

The portable bench kit lives in `srp-026g/scripts/bot-bench/`. It runs paired Arm A (baseline) vs
Arm B (candidate) matches through `real_bot_cost` using common random numbers across the 16 offered
maps and scores every navigation, combat, tactical, stuck-spot, and CPU tripwire.

1. Build or point at the release `--lib` test binaries for Arm A and Arm B (or pass `SRC_A` /
   `SRC_B` and let `run-ab.sh` compile them).
2. Run a 96-pair A/B bench (16 maps x 6 seeds = 192 matches) plus the uncontended `JOBS=4` 16-map
   CPU check:

```bash
SRP_MAPDATA_DIR="$BOT_DATA/mapdata" \
SRP_GAME_DATA="$BOT_DATA/server-game-data.db" \
SRP_BENCH_GRID_CACHE="$BOT_DATA/bench-grid-cache" \
SRC_A=/path/to/baseline-checkout/srp-026g \
SRC_B=/path/to/candidate-checkout/srp-026g \
JOBS=8 \
CPU_CHECK=1 \
OUT_DIR="$BOT_DATA/ab-my-change" \
  bash srp-026g/scripts/bot-bench/run-ab.sh
```

To score an existing bench folder again:

```bash
python3 srp-026g/scripts/bot-bench/ab-read.py "$BOT_DATA/ab-my-change"
```

See `srp-026g/scripts/bot-bench/README.md` for tuning-only A/B runs (`SRP_BENCH_TUNING_B`),
event-trace capture (`EVENTS=1`), and all environment overrides.

### Lone play (Free for All, its twists, Catch the Battery, Arms Race)

These have cells and limits of their own: `CELLS=cells-ffa.env`, read against `baseline.md`, "Lone play". The settings of the
bench they go by (all in `bots/tests/settings.rs`):

| setting | what |
|---|---|
| `SRP_BENCH_MAPS=<level>/8`, `/19`, `/20` | Free for All, Catch the Battery, Arms Race; all three on the level's `_8` project (`level_<nn>_day_8.mapdata`, `v010b_cs_mp_bath_day_8`, `v010b_cs_training_camp_day_8`) |
| `SRP_BENCH_PLACES` | the players in all; a lone match does not read `SRP_BENCH_SIDES` |
| `SRP_BENCH_ARMS` | unset: a room of one arm. `by-place`, `by-place-swapped`: both arms in one room, crew 0 by `SRP_BENCH_TUNING`, crew 1 by `SRP_BENCH_SIDE1_TUNING` |
| `SRP_BENCH_SECONDS=match` | the mode's own time limit; a lone match also ends at its goal |
| `SRP_BENCH_TWIST` | the kits of a twist, dealt by the server's own arming |
| `SRP_BENCH_RACE_KILLS` | an Arms Race begins with so many ladder kills made by everyone (30 is the battery's rung): a short cell of its end |

`run-ab.sh` sets them from its own words (`MODES`, `PLACES`, `ARMS`, `LENGTHS`). The bench's grid cache needs the `_8` projects'
grids: a cold one is built in the first cell that needs it, which takes up to an hour.

## 8. Pre-release bot-gate checklist

As required by `AGENTS.md` ("Bot safety and release gate"), any release touching bot-impacting
code or data is **BLOCKED** until every item below passes:

1. **Unit, feature, and toolchain checks** (`tools/check` rows):
   - `tools/check cargo:client-body cargo:mapdata cargo:match-server`
   - `tools/check match-server-features` (`--features client-test` and `--features jump-test`)
   - `tools/check toolchain-enum-tags` (release-mode LLVM enum-tag guard)
   - `tools/check bot-routes bot-bench`
   - `tools/check bot-skills-live` against the release `server-game-data.db`
2. **Paired 96-pair A/B bench and clean `JOBS=4` CPU check** compared against
   `srp-026g/scripts/bot-bench/baseline.md`:
   - `0` failed matches
   - `verdict: PASS`
   - `deaths dry == 0` and `zone deaths == 0`
   - `CPU-OK`: clean `JOBS=4` 16-map mean `<= 50 ms/s`, no new thread-CPU poll spike regression
     above `30,000 us`
   - `verdict stuck: SPREAD` (no `LOCKOUT` or `LOOP` regression)
   - For a change that lone play sees (its plays, `bots/objective.rs`, spawns, kits, the dial): also the lone cells
     (`CELLS=cells-ffa.env`), `verdict lone <version>: PASS` for each version the change reaches
3. **Prebuilt bot maps and manifest**:
   - Whenever `server-game-data.db`, `crates/mapdata/`, or any `grid_key` input changed, run
     `release/build-bot-maps` and commit `release/bot-data.tsv`.
   - `release/build-server` writes down which built files each offered map needs with the release's
     `server-game-data.db`, and `release/publish` names each map that would lack one before the go.
