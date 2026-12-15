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
