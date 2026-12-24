# Bullet throughput during sustained fire

The baseline is `6a6ed693a`. It already includes the SSE2 mesh-node expansion and the earlier broadphase traversal-stack optimization. All timings in this investigation are local. The server recordings, test replay, native instrumentation and benchmark drivers are in the main checkout under `private/bullet-throughput-20261130/`.

## How many bullets the game processes

On 27,299 recorded uploads, the median snapshot contained no bullets in flight. The 90th, 95th and 99th percentiles were 12, 18 and 36. The maximum was 99. The three recorded firefights had 13, 17 and 14 occupied places and peaks of 15, 19 and 22 bullets. Snapshot counts exclude bullets that hit and disappear between uploads.

The manager owns 192 bullet objects, each 140 bytes, and an ordered array of pointers to its active objects. Emitting when full evicts the first bullet. The stock parallel-dispatch path starts at 256, beyond that capacity. Tick order matters because bullets can share a material random-number generator, hit the same player and enqueue deferred effects.

The game's manager advances flight at 50 ms boundaries. Precise fire inputs can split the rest of the world tick between those boundaries. In 86 recorded input streams, off-grid times added 114,355 steps to 1,275,572 nominal intervals. Only 5.23% of intervals were split and the 99th percentile had two extra steps. Synchronized and staggered bursts exercise different amounts of whole-world work.

## Where the time went

During the archived `full1` firefight, the simulation thread had 682 stack samples containing the bullet manager's tick and 634 containing bullet collision. Of the collision samples, 385 passed through the compound-shape ray traversal. That traversal still allocated and initialized an array of 128 node pointers per query. Samples show where execution spent time and do not give call counts.

The same capture contained 28 manager restore samples, ten manager save samples and four emission samples. Serialization rose from 0.79 µs at eight records to 9.66 µs at 99 in a native writer benchmark. Every captured snapshot kept unique bullet IDs in ascending order.

## Changes in the candidate

| Work | Native measurement | Correctness check |
| --- | --- | --- |
| Patch 263 (since replaced by patch 495) computes three-component velocity and position with SSE2. | On 930 engine-captured bullet states, the final version took 24.85 → 19.15 TSC ticks for position and 19.49 → 17.95 for velocity. The complete bullet tick with a no-hit collision stub took 695.80 → 630.62 ticks. | All 930 updated 140-byte records matched. Its check compared the stock and patched routines across floating-point modes, overlapping output and page boundaries. |
| Patch 264 (since replaced by patch 472) starts the compound-shape ray traversal with space for 128 pointers in its own invocation. | For eleven captured ray/box inputs on constructed trees, the complete walker used 69% fewer ticks on one node, 43% fewer on 31 nodes and 6.8% fewer on 1,023 nodes. The common path avoids a heap allocation and free. | Its check covered nested callbacks, multiple heap growths, a relocated image and ordered callback results. |
| Subtick hit testing borrows the active roster once per ray. | On mixed moving and stationary players away from the ray, the compiled hook used 827 → 561 ticks with four active players, 1,163 → 949 with ten, and 1,995 → 1,721 with twenty. | `tools/check subtick-hits` covers slot reuse, restored worlds, departures and equal-distance hit ordering. |
| Hit-marker history updates one entry per hit. | A clear hit took 1,270 → 364 ticks. A wall pierce, hit and suppressed marker took 2,099 → 721 ticks. The local stack frame shrank from 6,172 to 28 bytes. | `tools/check hit-marker-walls` covers rings wrapping at 128 entries, rollback duplicates, pending clear hits and collector reset. |
| Ragdoll hit processing reads ammunition and impact speed when the segment actually reaches a player or corpse. | The compiled ray-hook chain used 329 → 304 ticks on an empty ray and 456 → 441 ticks on a miss with a corpse present. | The complete ragdoll harness passed 111 checks. Its dual-hit case retains the living player's hit and the corpse effects once each when the segment is repeated. |

## Synchronized and staggered fire

The private replay uses fifteen real roster kits and ordinary game entry and spawning. It alternates two-second bursts aimed upward or toward the ground. In synchronized bursts all players press fire together. In staggered bursts the places press it 3 ms apart. Each of the first four bursts produced 331 distinct discharge records. Fourteen players sustained automatic fire at median intervals of 59–113 ms, or 531–1,017 rounds/minute. The fifteenth fired once. The ammo emitted one projectile per discharge. Subsequent bursts had less ammunition.

The diagnostic pair matched the ordered bullet-state digests at all 961 grid times from 36 through 84 seconds, all 2,018 distinct discharge records and all 5,792 non-null contact records' count and point/fraction digest. The smoke recording reached 74 bullets in flight, and the formal baseline reached 65.

| Replay run, in execution order | Manager p95 / p99 | Displayed frame p95 / p99 | Median host CPU / GPU load |
| --- | ---: | ---: | ---: |
| A1 baseline, with state fingerprints | 765 / 968 µs | 32.57 / 67.21 ms | 19.4% / 38% |
| B1 candidate, with state fingerprints | 769 / 969 µs | 34.87 / 77.58 ms | 17.7% / 23% |
| B2 candidate, lower-overhead probe | 853 / 1,041 µs | 34.86 / 63.57 ms | 38.1% / 26% |
| A2 baseline, lower-overhead probe | 753 / 941 µs | 30.51 / 60.80 ms | 22.8% / 25% |

Each row covers the same continuous 48 seconds (960 grid intervals) in the native game. The separate runs do not demonstrate a repeatable overall manager or displayed-frame gain. They used the first candidate (SHA-256 `078d8eef8f89e41f8279c7bda9d49ef2ba43403bf52d83c1f66cf3e94c9994df`) at the preferred image base. The final executable embeds the projectile constants so they survive PE rebasing (SHA-256 `977f23bc3e15b211bf70a4aac2663228634d3a5ad5bb3c1148b825a56a066130`). Across two disjoint image bases, 32,768 calls matched stock outputs, aliases, return flags, preserved registers and floating-point state.

The manager occupied 187–244 ms of elapsed time across each 48-second replay window. One call in B2 took 43.81 ms at game time 49.550 s, with fifteen live bullets and eleven contacts. The same call took 0.46, 0.28 and 0.45 ms in the other three runs. The elapsed timer includes time when the simulation thread is off CPU. These captures cannot identify what held up that particular call.

A staggered trigger boundary exposed a separate playback cost. In the baseline at 42.050 s, the replay executed 126 atomic world steps at sixteen distinct end times. They consumed 57.47 ms in total. The last increasing sequence through the fifteen required endpoints took 7.80 ms. Repeated visits to prior endpoints accounted for the rest. The single on-grid bullet-manager call took 0.677 ms, with eighteen bullets and 33 contacts. This accumulated world work spans multiple presented frames.

The replay reader advances the world to its previous record time before processing each input record. That can re-evaluate a growing prefix of off-grid inputs. The live network receiver queues inputs and the game advances the world from its regular update. In three recorded live firefights covering 47,392 intervals, the 99th percentile was three distinct endpoints and the maximum was six, measured at the server.

## Live match with twelve automatic weapons

Two loopback matches ran the baseline and the final candidate on the same map and revision-76 content. Each had a native game client and twelve protocol clients with AEK-919Ks. The native client observed all twelve guns discharging within 100 ms. Across eight matched 800 ms firing windows, each gun fired 64 times at a median 750 RPM. The two runs matched on in-flight counts and contact counts at every one of the 128 firing ticks, with peaks of 38 bullets and totals of 1,023 contacts. Each firing window had an equally long quiet comparison window.

| Native client timing, p50 / p95 / p99 | Baseline firing | Candidate firing | Baseline quiet | Candidate quiet |
| --- | ---: | ---: | ---: | ---: |
| Bullet manager per 50 ms grid, ms | 0.634 / 1.010 / 1.138 | 0.598 / 0.958 / 1.115 | <0.001 / 0.063 / 0.077 | <0.001 / 0.060 / 0.075 |
| All world steps per grid, ms | 1.897 / 2.549 / 2.861 | 1.844 / 2.476 / 2.692 | 1.068 / 1.436 / 1.502 | 1.080 / 1.469 / 1.575 |
| Displayed frame, ms | 22.70 / 30.48 / 31.99 | 23.11 / 29.44 / 30.18 | 22.62 / 26.23 / 33.84 | 21.91 / 30.96 / 32.36 |

The manager ran once per firing grid in both matches. The median grid contained three world steps and the 99th percentile had four. Each of the sixteen trigger-onset grids contained two to four distinct step endpoints, visited once each. The candidate manager took less elapsed time on 82 of 128 matched ticks, with a median paired reduction of 14.4 µs. Seven of eight bursts had a lower median manager time. Each version ran once, and quiet-frame p95 varied by 4.7 ms between matches. The frame measurements do not establish a repeatable change in displayed frame time.

## Controlled comparison of projectile motion and compound traversal

Two additional native replays alternated stock and final patch 263/264 routines on adjacent 50 ms ticks and reversed the assignment on the second run. The rest of the final executable stayed the same. Both paths processed the same 162 firing ticks, covering 52,269 position evaluations, 7,977 velocity evaluations and 12,169 compound traversals per path. The two runs and the original baseline agreed on all 1,324 distinct shots and on occupancy, ordered motion and impact fingerprints at all 481 sampled endpoints.

Across 80 balanced pairs of adjacent ticks, the optimized routines reduced median paired elapsed manager time by 2.87% (95% block-bootstrap interval, 0.36–4.50%). Measured simulation-thread CPU time fell by 2.81% across 79 valid pairs (0.28–4.27%). The intervals describe the four bursts on this map. Pooled manager p95 fell from 925 to 916 µs and p99 rose from 967 to 1,060 µs. At the earlier 43.81 ms outlier's game time, the same 15 bullets and eleven contacts took 0.398 and 0.420 ms with the two paths. The cause of that outlier remains unresolved.

## Experiments that did not justify a patch

- Replacing ordered compaction with a four-pointer scan preserved all 49,572 comparison cases. At 22 bullets it saved 17 TSC ticks when all survived and cost three extra when three stopped. A baseline manager tick starting with 22 bullets took a median 467,532 ticks in the stress recording. Empty ticks already skip compaction altogether.
- Avoiding an atomic empty probe in the deferred queue saved about 43 TSC ticks to drain eight callbacks, while preserving the original pop and callback order. Only four sampled main-thread stacks in the archived firefight contained the tracer queue's return address.
- Sorting and dispatching the world delegates accounted for 0.023% and 0.048% of logic-thread instruction samples in two firefight recordings. The original input boundaries also determine player physics and subtick hit positions.
