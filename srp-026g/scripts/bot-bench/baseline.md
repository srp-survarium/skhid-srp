# Pre-release Player-vs-Bots Bench Baseline (rev-78)

> **Status:** Pre-release rev-78 baseline measured on `feat/bots-tiers-combined` tip `dde43cca9`
> (merge of PR #3034, code identical to `24734e8f1`, paired against prior tip `8a93f26e5` on
> 2026-12-01, following runtime nav batches PR #3029, PR #3030, and PR #3034).

## Bench configuration

- **Preset:** `srp-026g/scripts/bot-bench/offered.env` (`16` offered day maps: levels 1–8 in
  Batteries mode 2 and Team Deathmatch mode 4, `SRP_BENCH_SIDES=8`, `SRP_BENCH_SECONDS=180`,
  `SRP_BENCH_BATTERIES=10`, `SRP_BENCH_USE_LINE=1`, `SRP_BENCH_SPREAD=1`, `SRP_BENCH_PING=20-150`)
- **Pairs:** 96 pairs (192 matches: 16 offered maps × seeds `7 8 9 10 11 12`)
- **Game data & assets:** rev-78 `server-game-data.db`, 16 `.mapdata` files, `bot-foliage.json`,
  `bot-grass.json`, and format-2 `bot-routes.json`

## Release-gate summary (`dde43cca9` / `24734e8f1`)

| Gate | Requirement | Measured | Status |
|---|---|---|---|
| Failed matches | `0` | `0` | PASS |
| Paired A/B verdict (`ab-read.py`) | `PASS` | `PASS` (70/96 identical decisions vs `8a93f26e5`, 0 warnings/fails) | PASS |
| `zone deaths` | `0` | `0` | PASS |
| Stuck-spot verdict | `SPREAD` (no `LOCKOUT` / `LOOP`) | `SPREAD` (0 locked spots >= 30 s) | PASS |
| Paired A/B CPU delta | `CPU-OK` (`<= +3%`) | `-0.3%` (`56.16 -> 56.00 ms/s` under `JOBS=16`) | PASS |
| Clean uncontended `JOBS=4` 16-map mean | `<= 50.0 ms/s` | `49.36 ms/s` (max map `67.4 ms/s`) | PASS |
| Clean uncontended `JOBS=4` worst poll | `<= 30.0 ms` | `37.5 ms` (Chemical Plant TDM; standing item) | STANDING |

## Key 96-pair A/B totals (`dde43cca9` / `24734e8f1`)

| Metric | 96-pair total |
|---|---:|
| `kills` | `3751` |
| `delivered` | `339` |
| `carriers killed` | `111` |
| `zone deaths` | `0` |
| `team kills` | `11` |
| `deaths dry` | `1` |
| `stuck` (routes tally) | `748` |
| `stuck cases` (owner detector) | `442` |
| `stuck s` | `4773.0` |
| `stuck spots 2+` | `54` |
| `no way` | `7905` |
| `failed searches` | `3639` |
| `floors expanded` | `602,441,048` |
| `jump presses` | `881` |
| `jumps failed` | `96` (`10.90%`) |
| `gap takes` / `gap takes failed` | `776` / `88` (`11.34%`) |
| `steals (owner tally)` | `8` |
| `raids started` / `raid stole` | `257` / `4` |
| `held-line entries fatal` | `631` |
| `collect in_killer_lane` | `29` |

## Clean uncontended `JOBS=4` 16-map CPU check (seed 7, `dde43cca9` / `24734e8f1`)

| Map | Batteries (`day_2`) ms/s | Batteries p99 / max poll | TDM (`day_4`) ms/s | TDM p99 / max poll |
|---|---:|---:|---:|---:|
| Rudnya (`m1`) | `50.9` | `4.6 / 30.0 ms` | `36.8` | `3.3 / 19.2 ms` |
| School (`m2`) | `45.7` | `4.7 / 31.7 ms` | `35.0` | `3.4 / 15.4 ms` |
| Vostok Radar Station (`m3`) | `58.9` | `4.5 / 31.1 ms` | `40.9` | `3.8 / 18.5 ms` |
| Chemical Plant (`m4`) | `45.6` | `4.3 / 35.4 ms` | `58.7` | `4.2 / 37.5 ms` |
| Tarakanovsky Fort (`m5`) | `49.5` | `4.4 / 27.5 ms` | `44.1` | `3.9 / 17.4 ms` |
| Mamayev Kurgan (`m6`) | `67.4` | `5.7 / 29.7 ms` | `66.1` | `6.0 / 21.5 ms` |
| Vector Laboratory (`m7`) | `52.6` | `4.7 / 23.9 ms` | `30.4` | `2.7 / 12.1 ms` |
| Cologne (`m8`) | `64.5` | `5.2 / 22.3 ms` | `42.7` | `4.1 / 20.6 ms` |
| **16-map mean / worst** | **`49.36 ms/s` mean** | **`67.4 ms/s` worst map** | **`37.5 ms` worst poll** | **`16` maps** |
