# Pre-release Player-vs-Bots Bench Baseline (rev-78)

> **Status:** Pre-release rev-78 baseline measured on `feat/bots-tiers-combined` tip `6cff482a8`
> (merge of PR #3051, code identical to `523b25a1a`, paired against prior tip `082e8815f` on
> 2026-12-02, following PR #3042 CPU headroom, PR #3043 squad breakthroughs & 4v4 scaling,
> PR #3045 runtime nav & loop fixes, PR #3047 utility/audio-rush/suppression, PR #3048 fair
> pacing & `0.60 -> 0.75` readiness, PR #3049 runtime position drift fixes, and PR #3051 runtime
> battery pickup fixes).

## Bench configuration

- **Preset:** `srp-026g/scripts/bot-bench/offered.env` (`16` offered day maps: levels 1–8 in
  Batteries mode 2 and Team Deathmatch mode 4, `SRP_BENCH_SIDES=8`, `SRP_BENCH_SECONDS=180`,
  `SRP_BENCH_BATTERIES=10`, `SRP_BENCH_USE_LINE=1`, `SRP_BENCH_SPREAD=1`, `SRP_BENCH_PING=20-150`)
- **Pairs:** 96 pairs (192 matches: 16 offered maps × seeds `7 8 9 10 11 12`)
- **Game data & assets:** rev-78 `server-game-data.db`, 16 `.mapdata` files, `bot-foliage.json`,
  `bot-grass.json`, and format-2 `bot-routes.json`

## Release-gate summary (`6cff482a8` / `523b25a1a`)

| Gate | Requirement | Measured | Status |
|---|---|---|---|
| Failed matches | `0` | `0` | PASS |
| Paired A/B verdict (`ab-read.py`) | `PASS` | `PASS` (0 warnings/fails vs `082e8815f`; `delivered +5.4% z=+2.34`) | PASS |
| `zone deaths` | `0` | `0` | PASS |
| Stuck-spot verdict | `SPREAD` (no `LOCKOUT` / `LOOP`) | `SPREAD` (0 locked spots >= 30 s) | PASS |
| Paired A/B CPU delta | `CPU-OK` (`<= +3%`) | `-0.6%` (`55.4 -> 55.1 ms/s` under `JOBS=16`) | PASS |
| Clean uncontended `JOBS=4` 16-map mean | `<= 50.0 ms/s` | `49.15 ms/s` (max map `80.4 ms/s`, worst commander poll `17.8 ms`) | PASS |
| Clean uncontended `JOBS=4` worst poll | `<= 30.0 ms` | `33.1 ms` (Chemical Plant Batteries; 15/16 maps `<= 25.1 ms`) | STANDING |

## Key 96-pair A/B totals (`6cff482a8` / `523b25a1a`)

| Metric | 96-pair total |
|---|---:|
| `kills` | `3817` |
| `delivered` | `369` |
| `carriers killed` | `121` |
| `zone deaths` | `0` |
| `team kills` | `11` |
| `deaths dry` | `1` |
| `stuck` (routes tally) | `847` |
| `stuck cases` (owner detector) | `460` |
| `stuck s` | `5250.0` |
| `stuck spots 2+` | `64` |
| `no way` | `8257` |
| `failed searches` | `3958` |
| `floors expanded` | `581,631,049` |
| `jump presses` | `925` |
| `jumps failed` | `127` (`13.73%`) |
| `gap takes` / `gap takes failed` | `797` / `108` (`13.55%`) |
| `steals (owner tally)` | `27` |
| `raids started` / `raid stole` | `318` / `13` |
| `held-line entries fatal` | `708` |
| `collect in_killer_lane` | `29` |
| `camper_runs_3` / `camper_run_kills` | `106` / `343` |

## Clean uncontended `JOBS=4` 16-map CPU check (seed 7, `6cff482a8` / `523b25a1a`)

| Map | Batteries (`day_2`) ms/s | Batteries p99 / max poll | TDM (`day_4`) ms/s | TDM p99 / max poll |
|---|---:|---:|---:|---:|
| Rudnya (`m1`) | `46.4` | `4.2 / 23.8 ms` | `39.1` | `3.6 / 17.1 ms` |
| School (`m2`) | `62.2` | `5.2 / 25.1 ms` | `39.3` | `3.5 / 17.8 ms` |
| Vostok Radar Station (`m3`) | `49.0` | `4.5 / 25.1 ms` | `38.3` | `3.6 / 14.2 ms` |
| Chemical Plant (`m4`) | `50.2` | `4.4 / 33.1 ms` | `38.3` | `3.8 / 16.8 ms` |
| Tarakanovsky Fort (`m5`) | `48.1` | `4.5 / 19.3 ms` | `42.9` | `3.8 / 11.4 ms` |
| Mamayev Kurgan (`m6`) | `80.4` | `6.4 / 23.9 ms` | `61.5` | `5.7 / 17.6 ms` |
| Vector Laboratory (`m7`) | `47.4` | `4.4 / 20.6 ms` | `35.1` | `3.1 / 14.5 ms` |
| Cologne (`m8`) | `64.3` | `6.3 / 19.4 ms` | `43.9` | `4.0 / 14.3 ms` |
| **16-map mean / worst** | **`49.15 ms/s` mean** | **`80.4 ms/s` worst map** | **`33.1 ms` worst poll** | **`16` maps** |
