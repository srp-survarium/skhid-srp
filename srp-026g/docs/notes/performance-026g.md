# 0.26g performance investigation, 2026-11-30

The baseline is `3dcc065f2`, after revision 76. It includes the earlier animation domain search, Bullet broadphase stack reuse, model-tree SIMD culling, texture streaming and shader-constant changes. The measurements below cover the indicated work units on the development machine.

## Changes and measurements

| Work unit | Before → after | How it was measured |
| --- | --- | --- |
| Evaluate a bone's nine animation channels | 288 → 219 median TSC ticks | Native i386 evaluator on 59 cooked clips and 45 sample times. An ordered two-knot channel with current interval zero goes straight to the stock cubic. In a separate sample of three replays, 171 of 233 mapped domain-search samples were in two-knot channels. |
| Traverse a quantized triangle mesh | 79.82M → 50.89M median TSC ticks per batch | Whole i386 walker over 24 game mesh assets with generated trees and 3,072 constructed casts, eight passes per batch. Patch 262 expands the two XYZ corners with SSE2. All batches produced the same 75,368 callbacks and order hash. |
| Sweep a controller's shape against one mesh triangle (processTriangle with its time of impact) | 12,264 → 10,959 median TSC ticks | Native i386, the built exe's image at its own addresses, its call at 0xB876D toggled; 9,600 controller-like sweeps from 300 random floor points of each stock map 01 to 08 against the 68,039 walker-mesh triangles their boxes meet (78 % under an identity basis), 12 batches a build on a reserved core of a Ryzen 9 5900X; the same 9,424 hits. Patch 403 skips calculateVelocity, the triangle's angular motion disc and integrateTransform's rotation when all four bases are the identity's. |
| The same, with patch 404 too | 12,812 → 9,774 median TSC ticks; closest-point queries 83,878 → 70,856 | The same harness and sweeps in another session (each session's own original baseline). Patch 404 stops a triangle's conservative advancement once lambda is past the callback's hitFraction or its result callback's closest fraction, and makes no query at all when neither allows a hit at 0; the query count is Unicorn's on the same sweeps. The same 9,424 hits. |
| Activate a held weapon at a world load (set_weapon_locators and the unsubscribe's compact_callbacks, patch 408) | 29,421 → 1,954 instructions a set_weapon_locators call; 4,507 → 1,557 a compaction of 9 channels and 12 subscriptions | Unicorn instruction counts, the built exe's own functions against the patch's on the same inputs: the 465 skinned weapon models of a content build (36 to 143 locators), and a player's channels at weapon::activate's unsubscribe (4 to 12 channels: 1,745 → 607 to 6,685 → 2,375). Every `rep movsd` iteration counts. The same records and buffer bytes on 1,500 made-up models and 400 channel sets. Frame time unmeasured. |
| Post a living player's bones to the renderer | 804 → 391 median TSC ticks for a stock rig, 1,681 → 818 for an extended rig | Native hook with renderer submission stubbed, 500,000 calls per trial. Checking the rig before copying avoids reading the stock rig's 4,416-byte palette. The extended rig copies directly into the outgoing palette. The living player also skips the corpse-state lock. |
| Parse one world frame | 4.399 → 2.255 µs on x86-64, 6.256 → 3.466 µs on i686 | CPU time over 501 captured worlds, 100 passes per trial, with alternating builds. The animation reader advances past fixed-width fields together and examines just the float exponent while consuming the full value. On 259,233 original and mutated inputs both parsers returned identical slot and section extents or identical refusals. |
| Answer a bot's obstruction query | 322 → 132 ms on School, 418 → 150 ms on London, 197 → 100 ms on Mamayev Kurgan | Medians for 40,000 generated floor-to-floor rays per geometry. Shot clearance, cover and battery use stop at the first blocking triangle. All 120,000 Boolean answers matched. |
| Generate and assign the plays for one team of ten bots | TDM generation 62.96 → 52.50 µs, assignment 3.80 → 1.92 µs. Batteries generation 1,933.16 → 1,902.18 µs, assignment 18.13 → 9.99 µs. | Three paired runs per map. The commander borrows the configured play tuning and uses the same ranked candidates for assignment and trace output. In separate traced fixtures, both builds produced byte-identical decisions across 476 JSON records and 28,121 input and note lines. |
| Construct 12 pairs of corner and Tab minimaps | 1,606 → 1 ms | Five Ruffle runs per version using the rebuilt HUD. The first Rudnya map selection moved from 2 to 5 ms. Both views share the selected image, and Tab computes the crop when requested. |
| Update 20 players 250 times with the corner minimap hidden | 27 → below 1 ms with Tab closed, 47 → 25 ms with Tab open | Ruffle timed the entire batch. With the corner visible and Tab closed the same workload took 25 → 24 ms. Each hidden map retains enough state to catch up when shown. |
| Report the playback position 2,000 times with the standard empty marker list | 46.5 → 12.5 ms with slider validation every second report | Ten Ruffle samples per build in A/B/B/A order. With no intermediate validation the same calls took 45 → 6 ms. Under arbitrary seeks with 32 markers they took 196.5 → 168 ms. The timer covers the movie, excluding the native GFx call. |

World framing is one part of the upload check. With a validation context and 110 accepted snapshots from a different capture, the complete validator took 7.95 → 7.28 µs on the host and 12.59 → 11.71 µs on i686. Individual i686 timing ranges overlapped. The full server corpus check produced byte-identical logs for the baseline and candidate on 134 recordings with the same game data. Each accepted 23,179 uploads, refused 4,100 and could not check 20. The corpus check remains red.

A separate direct comparison on all 27,299 uploads and 16 mutations of each matched all 464,083 frame results, including error offsets. The native and host world checks agreed on 5,688 sampled worlds and their mutations in all 16 chunks of `world-drift`. The check skipped writing a cache entry because its inputs changed during the run. The world-frame crate passed its 21 tests and Clippy.

The animation check passed 63,008 original-versus-patched cases. In the clip benchmark, all 1,318,680 channel evaluations produced identical output bits and interval choices. The mesh check passed 12,288 comparisons, including guarded page boundaries and floating-point status. Run them with `tools/check animation-math` and `tools/check mesh-ray-bounds`.

The full ragdoll Unicorn check covered living players, detached headwear, rollback and respawn. The patch crate passed 702 Rust tests with three ignored. Its Clippy check stopped at the existing modulo expression in `hold_keys.rs:96`. Both server crate checks passed, including Clippy. The minimap behavior passed `tools/check artefact-hunt-hud` and both HUD harnesses also passed on the movies extracted from the local test mount. Private reproduction drivers and detailed timings are under `private/perf-hotspots-2026-11-30/` in the main checkout.

## Replay profile

The native comparison uses the same 20-place Cologne replay (m4424, seed 2408839916) at 1280×720 on a GeForce RTX 3060 Ti. Both executables identify as local revision 76. Their resource layers are identical. The two changed Flash movies have a separate test mount so their cost can be measured independently of the executable changes.

The baseline placed 162 of 1,157 simulation-thread samples outside the Wine wait library in the replay position update through the GFx movie invoke. Another 21 went through the play-state update. This is a playback-specific cost. The movie now stores the new position on receipt and updates the thumb when CLIK next validates it. The native invocation count is unchanged. `tools/check replay-controls-ui` passed for playback, keyboard seeks, mouse drags, marker replacement and button state. The wider `font-glyphs` check reported the same five missing font ranges as an earlier run, across the HUD and lobby movies.

On the rendering thread, 5,164 of 7,558 wall-clock samples included `res_render_output::present`, and 5,062 of those ended in Wine's `ntdll`. The renderer's event-query wait appeared in 215 samples. Only one resolved stack included `thread_pool::wait_for_task_list`. These counts describe where the thread was sampled. Use measured thread CPU time and frame times when evaluating a scheduling change.

The four native runs shared replay time 45.087–72.132 s. The map collision checksum (695949), match start tick (26350) and four observed player-death events matched in all four. This replay did not record a simulation hash at every tick.

| Run in execution order | Median frame | 99th percentile | Simulation-thread CPU over 27.045 s | Median system CPU / GPU load |
| --- | ---: | ---: | ---: | ---: |
| Baseline A1 | 25.003 ms | 32.924 ms | 3.635 s | 47.8% / 82% |
| Candidate B1 | 21.403 ms | 27.039 ms | 3.609 s | 43.9% / 38% |
| Candidate B2 | 23.057 ms | 34.833 ms | 3.552 s | 32.7% / 37% |
| Baseline A2 | 23.626 ms | 30.663 ms | 3.604 s | 38.4% / 37% |

In the reverse-order pair with equal median GPU load, the candidate's median frame was 2.4% shorter, its 99th-percentile frame was 13.6% longer and simulation-thread CPU was 1.4% lower. Background CPU load varied, and the two pairs moved in opposite directions at the 99th percentile. These runs do not establish a repeatable frame-time gain.

A fifth run used the candidate executable with both updated movies mounted. It played past 164 s and reproduced the same map checksum, start tick and four death events. In the common 24.474 s window, simulation-thread CPU was 2.871 s with the movies and 3.294 and 3.210 s for the two runs of the same executable with the original movies. Median GPU load was 38% in all three. Median system CPU load was lower during the movie run (29.0% versus 44.8% and 33.1%). Its median frame was 23.343 ms and its 99th-percentile frame was 28.777 ms. There was one combined-movie run.

## What to investigate next

1. **Battery-mode bot decisions.** Generating the team's candidates still took 1.90 ms per batch on the measured battery fixture, compared with 10 µs to assign them. Measure each play inside `plays::candidates` to identify which computations account for the difference between modes. Use the same paired match inputs to verify role choices and trace order.
2. **Parallel player drawing.** The separate `perf/parallel` experiment measured 4.14 → 3.65 ms of logic-thread CPU per frame in one pair. Repeat on the current executable with the same players, draw phases and world hashes. Check shared submission and corpse-state ownership before widening task dispatch. The join accounted for 1.94% of one earlier wall-sample run. Most of that run's other waits were frame pacing.
3. **Moved-model selection.** Measure the fraction of visible objects accepted by the moved-only callback. The two `scene::select_models` sites install the callback at 0x150220, which reads the moved byte first. A sparse list would also have to maintain order across insertion, erasure, mirror rebuilding and frame-end clearing. Other callers of the generic callback method can request every visible model.
4. **GPU post-processing.** Isolate the two `copy_image.ps` draws before replacing either of them. In the 1,720-frame high-settings trace, the two labels had median segment times of 0.138 and 0.048 ms at variable GPU clocks. Trace source, destination, format, gamma and later consumers on the target GPU. A separate check of six archived captures found that all 10,900 bloom-combine draws used the permutation that reads six bloom levels.

Two smaller CPU experiments had low returns. On 571 Rudnya model boxes and 131 camera poses, inheriting a group's frustum planes increased median query time from 3.16 to 3.67 µs. Testing for rejection after each pair of planes saved 0.45 µs per query, about 2.7 µs at six queries per frame. Replacing the screen-factor phase's integer division by five helped a small hot array and slowed the 16,384-model case. The complete serial driver occupied 0.19–0.30% of the main thread's wall samples in three archived runs.

## Revision 78 follow-up, 2026-12-01

Baseline `a7a7ad300`, distributed executable SHA-256 `361d7a920a3dd0b39979e1cf35fddb90eed153ebce9f1cc52d2c26c54c38a82a`, HUD from content patch 77. The candidate changes the HUD and the render thread's pending texture removal loop.

| Work unit | Revision 78 | Candidate |
| --- | ---: | ---: |
| 250 visible corner-map updates with 20 players, Tab closed | 44.5 ms | 36 ms |
| 250 Tab-map updates with 20 players, corner map hidden | 48.5 ms | 34.5 ms |
| One absent texture owner, scene writes / median TSC ticks | 10,423 / 269,985 | 2 / 224,174 |
| One present texture owner, scene writes / median TSC ticks | 10,445 / 184,706 | 46 / 126,424 |
| Eight texture owners, scene writes / median TSC ticks | 82,514 / 572,535 | 1,206 / 465,486 |

The minimap icons retain their carry and reveal marks and look up the frozen glyph only on a state change. Four interleaved Ruffle trials per movie timed local-player and roster updates together. The visible corner saved 0.034 ms per update and the Tab map saved 0.056 ms. Both movies measured 0–1 ms per batch with both maps hidden.

A texture removal now changes only the links needed to unlink matching instances. Unaffected records retain their order, including when there are consecutive matches. The i386 fixture used the linked executable code on the same core, ten alternating trials with 220 timed calls per trial, across 1,000 texture lists. Unicorn compared the full synthetic scene after each workload. The scene bytes matched in all three. Removal requests are event-driven, so the cost per call depends on the scene and the number of pending owners.

The existing `texture-streaming` Unicorn harness now runs through `tools/check`. It matched the stock game's memory in all eight removal scenes and traps any write to the texture lists or records when the queued owner is absent. The `artefact-hunt-hud` and `freeze-names` checks passed. The patch crate passed 700 tests with three ignored. Clippy stopped at the previously recorded `hold_keys.rs:96` warning.

### GPU frame tails

The earlier RTX 3060 Ti captures also show where GPU timestamp intervals expanded during long frames. In two high-settings captures (1,720 and 889 frames), the shadow-mask Hi-Z copy averaged 0.057 and 0.152 ms in the middle fifth of frames ranked by summed intervals. In the slowest 1% it averaged 1.53 and 1.04 ms. The G-buffer pixel-shader intervals rose from 0.75 to 7.03 ms in the first capture and from 0.98 to 1.56 ms in the second. GPU clocks and submission gaps varied. These are candidates for a controlled capture of the depth readback and G-buffer submission.

### CPU samples from revision 78

Three separate captures sampled the released executable during match 4424, from the 34.550 s resync to the 74.550 s resync. The arena symbols were rebuilt from the baseline commit and matched the released arena byte for byte. Of 2,192, 2,056 and 2,127 render-thread wall samples respectively, 20, 16 and 24 landed in the frame-end model-tree moved-flag clearing hook. The pending texture removal hook accounted for 10, 14 and 3. This locates the removal work in an actual match. The model-tree clearing pass was the most frequently sampled arena routine on that thread in all three captures.

### Displayed frame times

Match 4424 ran headless at 1280×720 on a Ryzen 9 5900X restricted to four physical cores, with an RTX 3060 Ti, Wine/DXVK, VSync off and `-dump_hashes` enabled in every run. MangoHud logged each frame. The interval starts at the engine's first hash for match time 35.000 s and ends at 80.000 s, after the map loaded and the match started. The displayed-frame runs used no stack sampling. CPU and GPU load varied between runs. The MangoHud filename gives the start time with one-second precision.

| Run in execution order | Player drawing | Frames | Median | 95th percentile | 99th percentile |
| --- | --- | ---: | ---: | ---: | ---: |
| Released A1 | Serial, stock config | 2,007 | 21.920 ms | 26.258 ms | 29.524 ms |
| Candidate C1 | Serial¹ | 2,003 | 21.858 ms | 26.342 ms | 30.586 ms |
| Candidate B1 | Serial | 1,730 | 22.112 ms | 36.528 ms | 90.331 ms |
| Candidate B2 | Serial | 1,662 | 27.775 ms | 32.535 ms | 35.977 ms |
| Candidate C2 | Parallel | 1,857 | 22.608 ms | 31.556 ms | 35.550 ms |
| Released A2 | Serial | 1,585 | 28.024 ms | 30.721 ms | 37.440 ms |
| Candidate C3 | Parallel | 1,492 | 28.541 ms | 31.711 ms | 42.413 ms |

¹ The first attempt to enable parallel drawing through `user.cfg` left the live engine byte at zero. C2 and C3 used a private overlay whose `startup.cfg` differed from the mounted baseline only in the value of `mt_player_draw`. An in-process read confirmed one during both matches and zero in C1, B1, B2 and A2.

All six comparisons against A1 matched on all 895 common 50 ms simulation ticks in the measured window. The released build's own median varied by 6.10 ms. The candidate with serial drawing overlapped that range, with one run reaching 90.331 ms at the 99th percentile. Parallel drawing also produced mixed results. This replay establishes no repeatable reduction in displayed frame time and gives no reason to enable parallel drawing by default. Validation covered replay and automated HUD behavior. Human play and visual validation of parallel drawing were outside this pass.

Private drivers, frame logs and detailed results are under `private/frame-pass-rev78/` in the main checkout (`replay-results.txt`, `summary.py`, `hud-bench.sh`, `stream-bench.py`, `gpu-stages.py`, `hotspots.py`). Candidate executable SHA-256 `f83e7d141614dcf24e21d41bb374d07cd726525a0f20a5da30916ae2d92bfd74`.

## Small engine optimizations, 2026-12-01

Baseline `1538ecd3c` includes the minimap and texture-list changes above. This pass covers visibility queries, footstep playback and shader constants. Both builds used the same HUD and serial player drawing.

| Work unit | Previous pass | This pass |
| --- | ---: | ---: |
| Visibility query, 571 Rudnya model boxes and 131 camera poses | 2.358 µs | 2.258 µs |
| Deepest stack write in a normal visibility query | 133,432 bytes | 1,752 bytes |
| Played footstep event, sound emission stubbed | 169.8 ns | 106.3 ns |
| Suppressed duplicate footstep event | 159.4 ns | 90.9 ns |
| Set an unchanged four-byte shader constant | 17.16 TSC ticks | 7.62 TSC ticks |
| Set an unchanged 1,024-byte shader constant | 163.41 TSC ticks | 143.34 TSC ticks |
| Check a 1,024-byte constant buffer, already uploaded and identical | 151.37 TSC ticks | 132.39 TSC ticks |
| Check and refresh the CPU copy of that buffer, differing at the first byte | 174.47 TSC ticks | 65.04 TSC ticks |

Visibility now tests whole groups and visits only blocks inside accepted groups. A stale group's bounds are rebuilt when the query reaches it. Keeping the optional stock-versus-mirror comparison in a separate function eliminates its stack probes in ordinary queries. All 15,685 model results matched the previous build in the same order. A separate stock-versus-patched case covered 556 visible models delivered through three callback batches.

Footstep processing updates the matching source in place. A new source uses the first empty slot or the same oldest slot when full. On a suppressed duplicate, the linked handler's memory writes including its stack fell from 5,507 to 343 bytes. The shader setter skips stores to equal data and handles short constants without saving the SIMD registers. The uploader finds the first differing chunk or tail byte and copies the remaining bytes once. The existing GPU Map policy is preserved. The 150-draw fixture still made 268 Maps and produced identical GPU contents after each update. Additional cases cover overlapping four-byte inputs, the first upload of an all-zero buffer and a change in the final partial chunk.

The visibility and sound timings are medians of twelve interleaved trials of the linked i386 routines on core 9. The timed loop used the game's model tree with the test engine calls stubbed. Each query trial visited all 131 poses 100 times. Shader timings used the actual assembled routines, 500,000 calls per trial with the D3D upload stubbed. An experimental block-wise loop for clearing model movement flags reduced the number of instructions but measured 0.585 → 0.627 µs on 571 stationary models. The final build retains the previous loop. Its corresponding measurement was 0.615 → 0.648 µs despite identical instruction counts.

The `constant-upload`, `footsteps` and `model-culling` checks passed. The patch crate passed 700 tests with three ignored. Clippy stopped at the pre-existing warning in `hold_keys.rs:96`. The microbenchmarks and per-run results are in `private/frame-pass-rev78/small-bench/` in the main checkout.

The same 35–80 s window of match 4424 ran twice per executable using the headless configuration above. The previous pass measured 21.870 and 23.379 ms median, with 99th percentiles of 32.198 and 36.531 ms. The final candidate measured 23.352 and 22.826 ms median, with 99th percentiles of 35.320 and 35.901 ms. Each comparison against the first control matched on all 895 common simulation hashes. Neither median nor tail frame time improved consistently. These results cover a recorded match on one system. The executable tested was SHA-256 `f320a5d92ab4c68e6d453a6146cf7ea55eef2274440e579634176672fdd53736`.

## Compound convex sweep allocation, 2026-12-01

On Cologne match 4424, a previous 40.060-second capture attributed 86,491 of 106,982 Bullet allocation calls to the 256-byte pending-node array in the compound sweep. Timing the initial allocation and final free alone gave 0.0099 and 0.0132 ms per displayed frame on two runs. Patch 268 moves those 64 slots into each invocation's frame. Trees that exceed 64 pending nodes grow on the heap.

The native instruction-level comparison matched 2,113 ordered child callbacks across 171 cases. Every invocation saved one allocation. The corpus included unaligned query boxes, missed subtrees, depths across the 64- and 128-slot boundaries and callbacks that ran two further sweeps. The stock and patched runs preserved the calling convention and balanced all heap allocations and frees.

A native i386 fixture timed the linked walker on six constructed trees with 11 query boxes taken from an earlier collision capture. Each batch ran 2,200 sweeps with a counting leaf callback and i386 glibc aligned allocations. The table gives median TSC ticks per sweep across 32 batches per build, alternating the build order. The callback count and order hash agreed in every batch.

| Tree nodes | Control | Local stack |
| ---: | ---: | ---: |
| 1 | 89.5 | 44.5 |
| 7 | 113.5 | 76.6 |
| 31 | 345.3 | 296.1 |
| 127 | 1,129.3 | 1,071.0 |
| 511 | 4,588.2 | 4,540.7 |
| 1,023 | 9,519.5 | 9,563.7 |

Two control and two candidate replays ran with serial drawing in control–candidate–candidate–control order. Over the same 35–80 s window, median/p99 displayed frame times were 22.853/32.518 and 23.859/34.521 ms for the control, 23.811/31.551 and 22.885/34.200 ms for the candidate. All 895 common simulation hashes matched in every comparison with the first control. Run-to-run frame variation exceeded the earlier estimate of direct allocation cost. Local revision 78 build SHA-256 values were `d72583cfafa0a8cee58ff2fca61b807d625072e0ee3b4061420f96227f285226` (control) and `ea8fc31740f4602ea392293764e7ff2a9ea2108a9c6fb5d050b5fa98cc9f065c` (candidate). The capture inputs and timings are in the main checkout's `private/frame-pass-rev78/sweep-bench/`.

## Allocation requests and the ready-texture queue, 2026-12-01

The first allocation capture used the final executable from the preceding pass (SHA-256 `f320a5d92ab4c68e6d453a6146cf7ea55eef2274440e579634176672fdd53736`). In match replay 4424, serial drawing, the first and last Scroll Lock snapshots spanned 40.327 seconds around replay times 34.550 and 74.550. Subtracting each call site's cumulative counters gives the traffic below. Bytes count allocator chunk sizes, including overhead. Live blocks are the difference between the two snapshots.

| 0.26g return site | Requests | Chunk bytes | Change in live blocks |
| --- | ---: | ---: | ---: |
| Sound, Ogg malloc and calloc, 0x65EB6 and 0x65EE4 | 186,509 | 67,003,872 | +1,194 |
| Global multithreaded, Bullet allocator, 0x74433 | 97,210 | 23,502,144 | +7 |
| Global multithreaded, mutable buffer realloc, 0x7AC04 | 18,492 | 129,542,624 | 0 |

**World history.** The six initial allocations in `world_sections_026g.asm` request 41,984 bytes per item. With eight bytes of allocator overhead per block, 3,082 items account for the observed 129,542,624 bytes exactly. The replay runs with `-dump_hashes`, which is relevant to the number of history items. An older local match captured around 120 buffer allocations a second over 65.319 seconds, compared with 459 here. A realloc request with a null old pointer allocates fresh storage. The profiler measures the size of that allocation.

A private caller counter independently observed 19,668 buffer allocations in 40.011 seconds. Every one began with a null old pointer and came through return address 0xA436DF1, the engine-function thunk whose only caller in this build is the history constructor. Together they requested exactly 137,623,552 payload bytes, or 3,278 sets of six buffers. This count excludes allocator overhead.

The shared `world-frame::Frame` parser read 25,387 captured bodies from the world-drift input list. The largest bullets, statistics, objects, physics, rules and effects sections were 4,513, 2,948, 1,857, 0, 1,905 and 87 bytes respectively. All fit their corresponding inline capacities of 9,216, 3,072, 8,192, 16,384, 2,048 and 3,072 bytes. This makes first-use heap growth a candidate to test. Patch 98 also has an oversized fixture with 300 bullets, so a change must retain the grow path, preserve existing bytes and free only heap-backed storage. The corpus describes serialized snapshots. Measuring temporary peaks during construction requires an in-process counter.

**Sound.** In the 0.10b tree at `2abd75e36`, `sound/sources/ogg_utils.cpp` calls `ov_pcm_seek` before each decode. The bundled Vorbis implementation seeks to a page and makes the decoder ready before returning to sample decoding. The 0.26g executable issues the same unconditional call at 0x660DF and reads the resulting cursor at 0x661F8. In three independent revision 78 profiles, exact seek instructions or the seek return address on a bounded EBP chain appeared in 7 of 3,980 samples from the thread with the decoder. The corresponding read return appeared in 48. A threaded audio saving needs a separate measurement before attributing it to the displayed frame.

In an offline comparison with host libvorbisfile 1.3.7, 120 reads of 44,100 bytes per clip included sequential reads, seeks to sample 71, rewinds and short reads at end of file. Reusing the current position produced the same byte count, PCM contents and final sample position on every read of the lobby background and school door. For six interleaved trials, median process CPU time per 120 reads was 74.4 → 60.0 ms and 74.2 → 65.1 ms respectively. The game uses its own decoder build.

A second in-game experiment counted 831 of 842 requests at the current cursor in a control replay. A conservative private variant skipped 544 of 829 seeks by additionally requiring a nonzero sample and a fully initialized decoder. All 795 common 50-ms simulation hashes matched. The Ogg malloc and calloc counters totaled 194,400 requests in the 39.826-second control and 193,862 in the 40.080-second variant. The 538-request difference is smaller than the variation between controls. Identical hashes cover simulation only. The offline PCM comparison above used the host library.

Following the allocation wrappers one more level on a separate 40.060-second replay gave 192,374 Ogg requests. The Vorbis setup-header reader `vorbis_staticbook_unpack` allocated 27,000 codebook structures at 0x684DE and 27,000 codeword-length arrays at 0x68634. The latter accounted for 18,692,888 chunk bytes. In `res0_look`, 43,264 small allocations at 0x6CEC7 built individual rows of the residue decode map. Together those three sites account for 97,264 allocation requests. Packing a lookup's rows into contiguous storage is one candidate. Sharing a stream's immutable setup would also require independent decode and seek state for each active voice.

**Physics.** In that capture 86,491 of 106,982 requests traced to direct Bullet allocation sites came from a single instruction at 0xA5939. Each compound-shape convex sweep reserves a 64-pointer work stack (256 bytes) when it enters the `btDbvt::collideTV` specialization at 0xA58F0. Its leaf calls `VolumeTester::Process` at 0xA2C30. The initial reserve accounted for 24,919,592 of 25,973,752 tracked Bullet chunk bytes. The local-stack optimization in patch 264 covers the separate compound ray walk at 0xA54A0. The proposed change for this volume query is a per-call 64-entry stack with the existing heap growth on overflow. Ordered callbacks, nested queries, deep trees and a native timing pair are the relevant checks.

**Texture streaming.** The 0.10b source in `render/engine/sources/scene.cpp` erases the first ready entry for each texture it consumes. In 0.26g, 0x154C0A erases that first 292-byte entry. At 0x1566B4–0x1566F4 the engine releases and copies each successor in order. It also searches the outstanding requests at 0x154BA2. Draining a backlog of N ready textures with no arrivals shifts N(N−1)/2 entries. The normal four-entry/time limit at 0x154A9B bounds work in one call. A scene flag at 0x154A92 bypasses both limits.

Three baseline render-thread profiles had zero direct instruction samples in the ready consumer, its erase loop, the request search or the ready-entry copy over 6,375 samples in that match window. That limited sampling misses short bursts. A separate counter build observed 275 ready entries consumed and 839 successor moves in 39.983 seconds. From game start the queue reached 153 entries, so loading and warm play have quite different costs. Batched erasure would need to preserve entry order, resource releases, callbacks that may append entries, and the time budget.

The registration path has a second quadratic case. In the 0.10b source, each material texture looks through the scene's existing texture records before inserting a missing one. In the measured executable the gather call at 0x1550E3 still searches that vector, four 328-byte records at a time (0x156A80). A miss falls through to the append at 0x155217. Registering N distinct textures in an empty scene takes N(N−1)/2 comparisons. The three warm render traces contained zero direct samples in this lookup, so its cold-load cost is still unmeasured.

**Frame cost.** With the heap profiler switched off, a private build timed the six history-constructor allocations and the initial allocation and final free of the compound sweep stack. Two replays covered 1,541 and 1,396 displayed frames in the same 40-second segment. The timings use serialized TSC reads, calibrated against wall time during each run (3.693 GHz). Each figure is the sum of elapsed call times divided by the number of displayed frames.

| Timed calls | First run | Second run |
| --- | ---: | ---: |
| History constructor allocations | 0.0027 ms/frame | 0.0040 ms/frame |
| Sweep stack allocation and free combined | 0.0099 ms/frame | 0.0132 ms/frame |

The timing includes the measurement instructions. It covers the allocator calls themselves and excludes later use of the storage, cache effects and history destruction. Frame-time benefit would need a separate control/optimized comparison. In this replay a per-call stack is a modest physics optimization. Changing history storage ownership has a small direct allocation-time return despite its high traffic.

Local capture inputs and analysis are in `private/frame-pass-rev78/` in the main checkout. The allocation capture is `runs/alloc-audit/srp_memory_profile.txt`. `alloc-study/` contains the checked-address counter probe, timed readout and corpus analysis. The corrected per-caller trace is in `alloc-owner/`, the allocator-wrapper trace in `alloc-deep/`, and the two timed runs in `alloc-timing/report.txt`.

## Timing texture removal and Vorbis setup during replay loading and play

The earlier queue counter's first 14.33 seconds after the collision-world checksum and before the first full resync contained 348 ready-queue removals and 26,699 successor moves. One 251-ms sampling interval contained 35 removals and 4,305 moves. During 39.73 seconds of warm play the same counter recorded 275 removals and 839 moves, with at most 120 moves in one interval. The 292-byte entries carry resource references that the copy and release paths update.

A separate local revision 78 build of main `fa98325bb` timed four full calls with the allocation profiler off. Two replays used match 4424, serial drawing and a private Wine prefix. Each invocation preserved its inputs and calling convention, measured serialized TSC elapsed time, and updated per-routine totals and a maximum. Counters were read every 250 ms. The warm window is replay time 35–75 s. Dividing by presented frames describes the amount of work over that window. Audio may run on another thread, and elapsed time includes any preemption inside a call.

| Measured work | First replay | Second replay |
| --- | ---: | ---: |
| Ready erasure, 348 calls after collision load until the first resync | 26.50 ms total | 43.33 ms total |
| Longest single ready erasure in that interval | 3.59 ms | 3.71 ms |
| Texture registration search over that interval | 1.14 ms across 10,914 calls | 1.08 ms across 10,578 calls |
| Ready erasure during warm play | 0.0132 ms/displayed frame | 0.0183 ms/displayed frame |
| Longest single ready erasure during warm play | 5.38 ms | 5.08 ms |
| Vorbis codebook unpack during warm play | 0.0196 ms/displayed frame | 0.0171 ms/displayed frame |
| Vorbis residue lookup setup during warm play | 0.00065 ms/displayed frame | 0.00060 ms/displayed frame |

The slowest erasures occurred 71.3 and 70.6 seconds after the collision-world checksum, measured to within the 250-ms snapshot interval. These timers cover the full erase, including successor movement, reference count changes and destruction. The warm windows contained 1,574 and 1,598 displayed frames. The first timing replay shared a preceding resync with the control for 787 of 895 comparable ticks and matched all 787. The second matched all 895. The separate physics candidate and control matched all 895 in each comparison.

A third diagnostic recorded each erase's successor count and timed the movement loop (0x1566AC through 0x1566F6) within the full erase. During the first 14.5 seconds of replay, 348 erases moved 16,177 successors. The loop took 21.93 of 24.01 ms. In warm play, 295 erases moved 1,086 successors and the loop took 14.58 of 14.72 ms. The longest early erase took 3.39 ms with only two successors. The three longest warm erases took 2.27, 2.21 and 2.08 ms with 15, five and four successors. All 895 common simulation hashes matched the control. The loop releases references and copy-constructs each successor. Queue length alone is a poor predictor of the slowest calls. A FIFO prototype should preserve release order and measure where destruction happens after the change. The texture registration search had a smaller measured cost on this map.

Diagnostic build sources, readouts and the per-call samples are in the main checkout's `private/frame-pass-rev78/sweep-load-timing/`, `sweep-texture-phases/` and corresponding `runs/` folders.

## Engine startup CPU frequency measurement, 2026-12-11

At launch, `vostok::timing::initialize` (0xE57A0) records the performance-counter frequency in thread-local storage, then polls the counter and RDTSC for one second to print the processor's MHz. The stored TSC frequency at 0x1F1D648 has two direct read references in the executable, both in the MHz log calculation. The startup change sets the sampling deadline to the starting counter plus one tick and one thirty-second of its frequency, using 64-bit arithmetic. The engine still divides by the actual elapsed counter ticks. Other timers retain the original counter frequency.

In a local Wine run starting original 0.26 School, the interval from the resource-directory log to the CPU-frequency log was 1,041 ms with the original deadline. Two candidate launches took 60 and 32 ms. All three printed 3,693 MHz. The endpoints cover extra startup work and scheduling around the sample. The matched control restored the original deadline instructions in the same linked executable. The native `startup-clock` check exercises the original and new deadlines, low-word carry, a frequency above 32 bits and preservation of the timer inputs.

## The players' overlap check, 2026-12-12 (patch 371)

After each physics step, `bullet_physics_world::tick` (0x75550) moves two enemy players who walked into each other back to where they stood before it. Its loop (0x75714 to 0x7588C) runs over every pair of the dynamics world's character controllers. For each pair it built both feet transforms (`get_transform` 0x7F5C0 twice, `from_bullet` 0x74620 four times), tested the overlap (`characters_overlap` 0x75340: four translation matrices, four affine products, `segments_closer_than` 0x3E300), and only then compared the teams (+2C781h). A pair of one team, or one that does not overlap now, changes nothing.

Patch 371 (`overlap_pairs_026g.asm`, a jump at the loop body's first instruction, 0x75744) reads both controllers first. A pair with equal team bytes goes to the loop's step. So does a pair whose positions (+B0h) are over 2 m apart: the squared distance, in floats, over 4.0. Any other pair runs the original body unchanged, so a pair moved back is still read moved by the later pairs.

Why a far pair cannot overlap. The overlap test is two segments closer than 0.76 m (twice the static capsule's radius 0.38, 0xA264460), each from the feet 0.12 m both ways along the body's up. The feet are the position less half the capsule's height along y (0xA7DC00, never written: its 177 references in the exe are loads), 0.9 m standing and 0.55 m crouched (`setup_shape_dim` 0x7F100). A controller's basis is a quaternion's rotation (`set_transform` 0x7F6D0 through `getRotation` and `setRotation` 0x72A50; `setup_crouch_state` 0x7F1A0 keeps it), so no entry is over 1 (to rounding) and a segment's end is at most 0.21 m from the feet. Positions 2 m apart leave the feet at least 1.65 m and the segments at least 1.23 m apart. The largest distance at which the original finds an overlap is 1.35 m. `segments_closer_than` answers true only for two points it computed on the segments within 0.76 m, whatever its branch, and a NaN there compares false. A NaN in the patch's own distance takes the original body. The bound holds while two players' capsules differ in height by under 1.6 m.

The functions skipped write only their own stack, except `characters_overlap`'s two guarded statics (0xA264450 to 0xA26445C, guard 0xA2644B0), which nothing else reads: they are now made at the first pair that reaches the test.

The `overlap-pairs` check runs the original loop and the patched one in Unicorn, from the static capsule's set-up to the loop's end, on 18,080 made-up ticks (49,320 pairs: two players at set distances from 0 to 50 m in eight directions, crowds of up to 16 in one room, NaN, infinite and largest-float positions, with and without FTZ/DAZ). Every controller byte, the kept feet and the order of the AABB updates are the same; every pair of two teams the original found overlapping reached the patched body; the patched exe ran the body for 12,990 pairs. A bound of 1.3 m instead of 2 m fails it. Not run in a game; no replay hashes compared.

## Vorbis decode codewords on School

The 0.26 client produces a Huffman code, reverses its significant bits, then reverses all 32 bits to sort the decoder table. The two reversals produce the original code shifted left by 32 minus its length. Writing that value as the tree is built removes the second pass over lengths and the reversal in the sort's pointer setup. The only direct call to `_make_words` (0x67CAA) comes from `vorbis_book_init_decode` at 0x681FE. Its checks for over- and under-populated trees still run, including the exception for a single used entry.

A 32-bit native harness decoded 32 ambience clips from the original School's `sounds/single/scapes/level_02` in the base resources.db. All 54,126,808 PCM bytes matched. In twelve alternating trials on a Ryzen 9 5900X, opening 160 streams, reading the first block and closing each took a median 122.95 to 115.78 ms of thread CPU. The 6,080 codebook setup calls inside each batch took 67.06 to 59.88 ms. The candidate saved a median 41.6 µs per stream, with a saving in every paired batch. The benchmark runs the game's i386 codebook constructor, with allocation, sorting, memset and unquantization supplied by the same host adapters on each side. Audio output and match frame times were outside the measurement. Raw pairs and sources are in `private/perf-simd-20261211/audio-books/`.

A second comparison used the linked revision 94 test build and the stock executable with libvorbis 1.3.7 on i386, adapting its static length array to the game's 32-bit entries. Both decoded the same 54,126,808 bytes (SHA-256 `c25c729e0b88f27659c5c61624cdaca0010ee4d1b4105549e24b28dabd37bb53`). After one warm-up pair, 12 alternating pairs on CPU 11 each opened, read the first block and closed 320 streams per build. Median thread CPU fell from 157.43 to 146.44 ms. Every pair improved, with a median paired saving of 34.4 µs per open. This measures the cost of opening streams, independent of how often the game does so.

## Screen factor at the end of the projection loop (#3675)

At 0x1590AA the two arguments on the stack are the larger box extent
(already a float) and exactly 1.0f. Load the first one straight into ST0.
Patch 40 still multiplies it by 100 and applies the camera scale. The
original caller still removes both arguments. No other power call changes.

A native i386 sweep called the original exe's 0x3A9B0 with each bit pattern
from 0x00000000 through 0x7FFFFFFF and exponent 1. It compared the float
bits after the x87 multiplication by 100 against loading the input and
multiplying by 100. With CW 0x007F and MXCSR 0x9FC0, the bits matched for
all inputs with the CRT flag at 0xA2B40B8 both clear and set. Negative
zero, negative infinity and a negative NaN matched too. The harness gave
the CRT a private thread data block for error reporting. The comparison
covers the result, not CRT error state. The Unicorn check exercises the
whole function with the call restored and with the new instructions,
including zoom and the wider camera's second multiplication.

On a Ryzen 9 5900X the linked 0x158D80 took 209.6 → 181.2 ns per surface
with the SSE2 path and 233.3 → 181.2 ns with the x87 path. Those are median
thread CPU times for 12 alternating pairs per path on one logical CPU,
each traversing 1,024 synthetic boxes 512 times at camera scale 1. Every
pair improved and all final factors matched. Frame time also depends on
how many surfaces need an update.

## Screen factors spread over five frames (#3674, patch 398)

The 11-30 experiment above replaced only the loop's division by five: the
loop's own cost. This change is about which frame the refreshes land on.
`scene::calculate_screen_factors` (0x150270) refreshes a model's factors one
frame in five by a byte of the model (`+25Ch`, 0 from the constructor at
0x159287; no other code reads or writes it). Models that come into the scene
on the same frame share a phase, so the level's models refresh together. In
the rev87 MangoHud logs at 5 and 16 players one frame in five was about
0.9 ms longer, and the frame-time autocorrelation peaked at lags 5 and 10
only (#3674).

The serial loop now treats the byte as a countdown. 0 means a new model: it
is refreshed at once, as before, and takes a phase from its place in the
list (5, 4, 3, 2, 1). A model at 1 is refreshed and goes back to 5; 2 to 5
count down. A model is refreshed on its first frame, again within five
frames, then every fifth frame; a level's models are spread over the five
frames. The original also refreshed twice in a row when the byte wrapped at
256; the new loop does not. The task path behind
`r_screen_factors_calculation_with_tasks` (off by default) is unchanged.
`check_screen_factor_phases_026g.py` runs the function in Unicorn for 300
frames over a list of about 200 models that grows at its end and shrinks in
the middle. With the original, one frame in five refreshes 203 models and
the other four refresh 0 to 7. With the build, every frame refreshes a fifth
of the list to within 1.4 models, plus the models new on that frame. No
frame-time run with the change.

## Hardware counters in the 16-player replay (#3708, 2026-12-13)

Investigate the render thread first in this scene. In the first 45-second
interval it ran for almost the entire window. The logic thread ran about
half as long and median GPU utilization was 38–41%. Keeping the game on one
CCD nearly eliminated remote cache fills but did not increase frame count in
that run. Leave CPU placement to the scheduler pending repeated comparisons.

The same revision 87 recording, client built from `18c178a17a`, game data
and 800×600 configuration ran headless under Wine and NVIDIA DXVK on a
Ryzen 9 5900X. The host reports two separate 32 MiB L3 caches. FR0 takes
key frames with no forced rollback. FR150 varies the forced rollback up to
150 ms. The third run used FR0 with `taskset -c 0-5,12-17` for the whole
game. Samples of the logic and render threads stayed on that CCD.

The table gives **render / logic** for each pair. A row is comparable
across runs at the same match time. Each event group gets its own 45 s
window. The time column gives the start in seconds on the replay clock.

| Start | Quantity | FR0 | FR150 | FR0 on one CCD |
| ---: | --- | ---: | ---: | ---: |
| 400 | Frames | 7,431 | 7,088 | 7,336 |
| 400 | Scheduled seconds | 44.91 / 22.22 | 44.59 / 21.84 | 44.94 / 21.44 |
| 400 | Median GPU utilization | 41% | 38% | 40% |
| 400 | Branch mispredictions | 0.85% / 2.44% | 0.84% / 2.43% | 0.82% / 2.44% |
| 400 | Million cycles per net tick | 222.1 / 95.5 | 218.6 / 94.3 | 222.6 / 92.9 |
| 448 | Frames | 7,341 | 6,382 | 7,153 |
| 448 | Remote cache demand fills per frame | 2,016 / 725 | 1,836 / 908 | 0.27 / 0.53 |
| 448 | Local memory demand fills per frame | 5,681 / 4,566 | 13,751 / 9,543 | 5,376 / 6,057 |
| 496 | L2 data TLB misses per frame | 62,102 / 8,400 | 65,385 / 8,729 | 77,499 / 7,850 |
| 544 | Thousand x87 instructions per frame | 313 / 283 | 314 / 304 | 314 / 281 |
| 544 | Million SSE instructions per frame | 7.87 / 4.62 | 8.33 / 4.88 | 8.39 / 4.61 |
| 592 | Million SSE/AVX operations per frame | 4.52 / 2.43 | 4.67 / 2.63 | 4.70 / 2.46 |

These are single observations. The change in memory fills affects both
threads. The runs do not isolate the cost of rollback or the benefit of
pinning. Full I/O pressure exceeded 10% at three FR0 and four FR150
one-second samples during the TLB group. Treat those counts as exploratory.

### Reproducing the counter comparison

- Find the main thread by its render samples and identify the simulation
  thread independently in the controller sweeps and the animation update.
  Use per-process user-mode cycle samples at 4,999 Hz for six seconds.
  Restrict subsequent collection to those two thread IDs.
- Use `perf stat` with at most five grouped user-mode events per thread.
  The watchdog leaves five usable counters. Require 100% counter coverage.
  At 400 s count cycles, instructions, retired branches, mispredictions and
  indirect mispredictions. At 448 s count cycles and the four sources of
  `ls_dmnd_fills_from_sys` (L2, local cache, remote cache and local memory).
  At 496 s count `ls_l1_d_tlb_miss.all` and sum the 4K, 2M, 1G and coalesced
  L2 misses. At 544 s count cycles, L2 read-block requests, store-to-load
  stalls and `ex_ret_mmx_fp_instr` x87 and SSE instructions. At 592 s count
  cycles, instructions and `fp_ret_sse_avx_ops.all`.
- Anchor elapsed time to the engine's full resync lines. Divide by the
  number of displayed frames from MangoHud timestamps or by the match time
  advanced in 50 ms steps. The latter counts net ticks only. A replay may
  evaluate additional ticks. Frame boundaries are approximate at each end.
- Sample one retired branch misprediction in 2,000 and one local memory
  fill in 200 per thread at 750–795 s. In both unpinned runs the leading
  in-client branch sample was at `0x13C09C` near the surface sort predicate
  on render and at `dbvt_ray_test_internal.pop+0xC` on logic. Event samples
  can land after the actual operation. Use these sites to choose benchmarks.
- This kernel rejected per-thread `ibs_op//u`. No system-wide tracing was
  enabled. The counters cannot assign individual cache lines or pages to
  player objects, controllers or history entries. That part of #3708
  remains open.

### Animation clone size

In a separate private diagnostic build, record EBX immediately after the
copy at `0x3A6D5A`. The source descriptor at ECX on entry to `0x3A6D20`
holds a pointer to the start of the allocation and the exact byte count.
`clone_tree` at `0x392420` reads that count from four bytes before the tree.
The call returns at `0x392460`. Separate capture and restore by the return
address of the outer call. Null trees return before the copy.

| 16 players, FR0 for 45 s | Copies | Bytes copied | Median bytes | p95 | Maximum |
| --- | ---: | ---: | ---: | ---: | ---: |
| Capture, return at `0x395AC7` | 14,320 | 59,189,824 | 4,300 | 6,868 | 12,992 |
| Restore, return at `0x395BDF` | 105,840 | 434,750,888 | 4,300 | 6,772 | 12,992 |

This sample used a 45-second clock starting 390 seconds after the first
observed clone or broadphase query, within the recording's 16-player
interval. The first 300,000 copies of a separate FR150 run in the earlier
12-player section had median sizes of 4,260 bytes on capture and 3,740 on
restore. Use those as a check on the range only. They cover a different
part of the match. The copy has variable length. Multiplying the reserved
buffer size by the number of players would overstate the actual bytes
copied. Neither the size logger nor query recording was enabled for the
hardware counter runs.

## The resources thread woken for what it is to create (patch 402, #3719)

The resources thread and the cooker sleep on an event between their turns, up to 300 ms
(engine_world::resources_thread 0x1BD10 waits what is left of 300 ms at 0x1BE2A,
engine_world::cooker_thread 0x1BE60 300 ms at 0x1BEA0). #3719 read the lobby's measurement
(patch 300, `lobby-dress.md`) as "a queued query does not wake them". The exe says otherwise,
with one exception (read 2026-12-17 against the 0.10b sources, `resources_manager*.cpp`):

- Every other hand-off of the resources manager to these threads sets the event:
  query_resources_impl after it pushed new queries (0x102275), push_to_translate_query
  (0x1025F0), on_query_finished (0xF8910), on_created_resource (0x103140), the decompressed
  files (0x1032F0), the files to save, the fs tasks, and the allocation and delete lists
  through wakeup_thread_by_id_if_needed (0xF84D0). The cooker's own lists (the files to
  decompress 0xF0C0C, the cooker's branch of add_resource_to_create 0x1030FD) always wake it.
- add_resource_to_create (0x1030C0), which every query whose data is ready goes through
  (send_to_create_resource 0x108E60), puts a query whose cook creates on another thread than
  the cooker on that thread's thread_local_data `to_create_resource` (+60h) and wakes no one
  (0x103118). The resources thread is the creation thread of textures, binary configs,
  skeletons and collision (their cooks in the 0.10b sources). It sends many of them to create
  from its own turn after it has dispatched that list (resources_thread_tick 0xF93E0:
  dispatch_callbacks at 0xF9708, then the allocation lists 0xF9713 and
  dispatch_decompressed_resources 0xF9750), or another thread does. Each waited for the
  thread's next turn, up to 300 ms, before its creation began. A compressed file goes
  read, decompressed by the cooker (which wakes the resources thread), dispatched, then this
  wait; a join chains several such files (the kit's configs, the models' textures).

Patch 402 (`cook_wake_026g.asm`, at 0x103125): the push, then that thread woken by the engine's
own wakeup_thread_by_id_if_needed (the resources thread's event; nothing for the main thread or
another, which dispatches its lists every frame). The cooker's branch is the game's.

- An idle match sends nothing to create, so nothing more is woken: the resources thread turns
  every 300 ms as before, its turn doing the same fixed work. While resources are made it turns
  once more after each send (an event set while it is busy ends its next wait at once; several
  sets before that wait are one). No retry loop goes through add_resource_to_create: a query is
  sent to create once (a requery, and the out-of-memory requery, go through push_new_query,
  unchanged).
- The cooker needs nothing: what is queued for it wakes it.
- The main thread: what the resources thread creates now ends as its data comes in instead of
  together at the next turn, so the queries' callbacks reach the main thread's dispatch (three a
  frame) spread over frames rather than in one. The model cooks and bakes after them keep their
  own budgets (patches 121, 277). Not measured.
- Patch 300's lobby hurry (both threads' waits 2 ms while the lobby's character is cooked) came
  before this was found, and is kept. The waits it removed match this one; with patch 402 it may
  no longer be needed: `SKHID_LOBBY_TIMING=on`'s click-to-shown times with and without it would
  tell (626 and 643 ms with it, 1592 and 1362 ms before).

Check: `tools/check cook-wake` (Unicorn, the original's and the patched add_resource_to_create
for a cook of the resources thread, of another thread and of the cooker: the same lists, the
resources thread's event set after the push for its own). The join latency (#3719 asks for the
time from `Prepare` to the INSTALLED ack in a match with joins) is not measured.

## The emission pass's surface test (patch 385), 2026-12-17

`stage_forward::render_opaque_models` (0x1AB5A0) walks every opaque surface of the frame
(scene view +84ACh, filled by `renderer::fill_opaque_models` 0x13BED0 from the camera list),
not only those that emit: it tests the emission after its material lookup. Patch 385 (revision
95) runs it twice a frame and decided at the top of its loop which pass draws each surface with
a Rust lohook, so every opaque surface entered Rust twice a frame, each entry with pushfd,
pushad, fxsave and their restores. The test is now NASM (`first_person_emission_026g.asm`,
two byte tests and the pass byte, every register kept).

Unicorn, a made-up list of 1000 surfaces (12 first-person), each stubbed call counted as one
instruction (`check_first_person_emission_026g.py` with main's build as the second exe):

| Instructions an entry | World's pass | First person's pass |
| --- | ---: | ---: |
| Original (one call, no patch 385) | 22.3 | - |
| Rust lohook (revision 95 to 100) | 73.1 (52.1 in the arena, with an fxsave and an fxrstor) | 60.2 (55.0) |
| NASM | 36.0 (15.0 in the arena) | 18.3 (13.0) |

Both builds draw the same surfaces with the same calls in the same order, with the same
registers and flags at every exit of the loop and the same memory after. The list's size in a
frame was not counted; the per-surface entries of patches 44 and 213 measured in the 16-player
replay (#3613, #3678) put it at several hundred to about 1500. No frame time was measured.

## The lohook entry's machine save, 2026-12-17

Every Rust lohook (794 sites) and the 13 entries our own code calls saved the floating-point machine with `fxsave` and loaded it back with `fxrstor`, 512
bytes each way, and left through a `ret` to an address it had stored, which the processor's
return prediction misses. Two search lanes of 2026-12-17 measured the entry at 77 ns around an
empty handler, 59 of them `fxsave` and `fxrstor` (`private/perf-search-20261217/`). The entry now
keeps the floating-point state a handler can change, exactly (`rust_patches.md`, "What a lohook
entry keeps"), by one save and one restore routine all entries call, and leaves every Flow by a
direct jump. 790 sites have the light save; 4 keep the full one: `gun.melee_falloff_user`, where
an x87 value is live (its `fld1` before the site; `battery_hit.toml` says so too), and three whose
way on calls `memcpy` or `memmove`, whose jump tables the walk does not read.

Native i686, Ryzen 9 5900X pinned (`~/.cache/skhid-heavy/run --measure`), the entries as
`hooks_026g.py` generates them before and after around a stub handler, a 5-byte span, medians of
15 trials of 2 million entries, TSC ticks an entry (3.7 GHz):

| Entry | Before | After |
| --- | ---: | ---: |
| An empty handler, Continue (the x87 stack empty) | 288 | 60 |
| An empty handler, Skip | 286 | 59 |
| The handler stores an x87 value (`fld1`, `fstp`) | 287 | 60 |
| The handler changes the x87 status word (`fnclex`): `fldenv` back | 326 | 181 |
| An x87 value live at the site (the full save) | 286 | 271 |
| A site `x87_room` cannot clear (the full save) | - | 256 |
| No hook (the span alone) | 6 | 6 |

So 78 ns an entry before, 16 after (an earlier run of the same: 299 and 62 ticks). Sources and
results: `private/perf-search-20261217/hook-entry/` in the main checkout (`entry_cases.py`).

What the light save costs beyond saving nothing (the same bench, shared routines): the x87
status word kept exactly (its `fnstsw` at the exit and the compare) 9 ticks, MXCSR loaded back
whole 7, the TOP test that picks the save 8. The routines' call and return cost under a tick
against the same instructions inline (77.8 against 76.6 ticks in an earlier form), and the
inline copy would have cost some 120 bytes a site.

Bytes: a plain entry is 76 bytes and its span (86 before), one with an exit 94 (96), an
`entry` 54 (67); the routines 191 bytes once. `patches.code` is 5,888 bytes smaller: the arena
has 23,332 bytes left where main (69e13a123e) has 15,140.

How often: the lane's count from the code, about 2,400 full-save entries a frame in a full live
match at 100 fps (within a factor of two; not counted in a game), makes about 0.15 ms a frame
on this processor, on the logic and render threads both. Not measured in a game: the
Performance readout's logic- and render-thread times in the same replay, the build before
against this one.

## Render models, particle updates and animation tracks, 2026-12-20

The client is 32-bit. A 32-bit ID costs the same space as a pointer. Use
an index where it lets the next operation walk adjacent data. Leave the
engine in charge of the lifetime of models, emitters and managed resources.

### Model movement

The render thread owns the model tree. `vostok/models_tree.rs` maps each
native object to its current dense slot in a single lookup. The slot is
private to that mirror. A move can reinsert the object, an erase fills
the gap with the last object, and the next query can reorder everything
along a Morton curve. The movement bit follows the object in each case.

Each 32-slot group has one movement word. Only the bound member at
`0x150220` can skip stationary lanes. Other callbacks still receive
every matching object. Frame end visits the set bits to clear the
native bytes, including objects outside the view. Bounds are rebuilt
from the same four-lane rows used by the per-object tests. Reversed,
infinite or unordered corners require those individual tests.

The first candidate (`5cd890d545`) still called `buffer_vector::push_back`
for each result. A normal visibility query on 4,000 models cost 6.82%
more CPU time in the median pair, even though six such queries, a
moved-only query and the clear together cost 8.60% less in a still
scene. The revised vector query writes directly into the unused tail
of the caller's buffer and sets its end once. The Unicorn check starts
with three existing entries, checks an exact fit against the generic
callback's order, then asks a full buffer for an empty answer. With
one slot too few the mirror returns to the original query with the old
end and intact guards. The test stops there, before the game's assert.

In a local run with `SKHID_CULLING_CHECK=1` the object-list query
returns the game's answer and compares the mirror. The callback query
uses the mirror. At frame end the check reads all the native movement
flags before the sparse clear. The totals cover complete 2,000-query
batches in the lobby, on map 61 and back in the lobby.

| Private match | Queries | Objects on each side | Frame ends | Set flags / checked | Differences |
|---|---:|---:|---:|---:|---:|
| Earlier build with scalar group bounds, solo | 24,000 | 4,123,357 | 2,765 | 14,732 / 1,159,835 | 0 |
| Revision 111 candidate with SSE bounds, before the buffer change, 6v6 | 20,000 | 3,457,399 | 2,303 | 32,243 / 973,032 | 0 |

In the 6v6 sample 3.31% of flags were set. With diagnostics off, the
frame-end clear would touch 32,243 native objects for those 973,032
slots. It still reads one contiguous movement word per group.

The second run used the released content patch, local server data and
11 bots. The client entered play after the countdown, received movement,
fire, reload and grenade controls, then left the match early and returned
to the lobby. The server recorded 45 complete world uploads. The headless
client reported polling delays on this shared host. These runs check
behaviour and give no measure of frame time.

After changing the result buffer, a second private match on map 61
ran with the check off so the renderer used the mirror's vector answers.
It had one client and 11 bots. The server recorded 17 inputs, none
refused, and no unreadable upload. The client left by choice about
30 seconds after the countdown. The test stopped the server and client.

### Particle actions

The installed archives contained 405 effects with 2,902 enabled emitter
configurations. Of these, 1,044 cap the particle count at one. 1,244
use a trail, initial size, animated source and colour over lifetime.
The 1,658 enabled billboard emitters split between 835 with sub-UVs and
823 without. These counts describe the files. How many times each runs
depends on the scene.

The action list is fixed while an emitter runs. Two short lists on the
tick's stack preserve the order of update and light callbacks. Check
visibility on each call. The billboard's `UseSubUV` comes from the
template. When zero, its update jumps straight to the return at
`0x368C5F`. The test executes that path in the original game and
checks the same action address with the setting off, on and off again.
Keep the game's walks for an emitter that overflows either list.

The Unicorn check exercised 20,000 emitters. All 129,600 active updates
had the same order, arguments and final state. The original also made
370,885 empty calls and 3,297 disabled billboard calls. The check covers
visibility changes between calls and independent overflows in both walks.

### Animation and loading

In `vostok-rs` at `f12e15b`, `crates/assets/src/animation.rs` separates
`Rig::tracks` from mixing and evaluates each span as a cubic in `Curve::at`.
0.26g already resolves names into a bone-to-track table. Patch 296 uses
that table and packs the track, layer, frame and weight of each contributing
state into a 16-byte record for the current bone. The records die with
the call. They require no cache invalidation when a clip is released.

`vostok-rs` change `918c8bc` also builds object transforms in one pass
when parents precede their children. That saves a second pose buffer
there. The native callers at `0x3B27B7`, `0x3B2906` and `0x3B29BB`
include a branch walk, a single chain and local transforms. They can
request just part of the rig. Keep those walks and share the sampling
code at their common local-matrix call.

Keep the native mixer and branch traversal. The Rust viewer's `Clip` keeps
six channels and its mixer can supply the local rest pose for a missing
base layer. The game also samples scale, uses the identity for an empty
layer, sets an overweight flag and shares this math with hit models. For
a two-knot channel the interval is known, but its value can still vary.
Use the original frame minus the first knot even outside the interval.
The game's rounding points and operand order matter.

The still-curve shortcut in `Clip::filtered` (`03a8a7b`) saves a filtering
pass. The native clip constructor at `0x3B4F40` has no such pass. It does
count the same spans three times during construction. The channel builder
at `0x3B3250` writes the first count in the channel header. Advancing by
20 bytes per stored domain also gives the start of the next bone and,
finally, the event data. Sizing and construction share the counter at
`0x3B3050`. Five source knots need one comparison. Longer curves use
four lanes for adjacent knot differences, followed by up to three
scalar comparisons. Both count gaps equal to the threshold and unordered
comparisons, as the coefficient builder does at `0x3B32B2`.

The cubic-spline cook registers for resource class `0x30` at
`0x3AACDD`. Its vtable at `0xA2470C` leads to the size pass at
`0x3AACF0`, creation at `0x3AAD00` and destruction at `0x3AAD90`.
Creation pins the storage, builds the CRC-sorted name table while
retaining the original track indices, then writes tracks and events.
It calls `finish_query_impl` while the pin is live. The Unicorn test
observes that call in place of the resource manager, then checks the
pin and reference counts after returning and after the destroy method.
Across eight clips with 84 bones the size pass counted 756 channels
on each side. The constructors made 2,268 and 756 calls respectively.
The output matched to the end of the last track or event.

The local revision 110 archives (base 96 and patches 97 through 110)
contained 2,546 B-spline clips, 130,218 bone tracks and 1,171,962 channels.
1,016,466 channels had five source knots and two baked knots. All nine
had two baked knots on 64,975 tracks. The released patch 111 changed
no B-spline clip or particle effect.
Over one load of this set, including sizing, the number of domain
counts drops from 4,687,848 to 2,343,924.

The native i386 comparison loaded both linked executables and ran the
cook on every clip. The inputs combined the original curves, bone names
and events with test resource nodes, binary config tables and a stand-in
for query completion. 2,112 clips have events, 7,161 channels in all.
Both builds produced the same sizes, sorted names, indices, channel data
and events, and the same MXCSR, pins and reference counts. Of 255,271,849
output bytes the comparison excluded 6,959,621 bytes of uninitialised
padding after the NULs in the 64-byte bone names. Guard bytes beyond
the allocation were unchanged.

The sampler test compared six- and nine-channel samples at nine times
per track, alternating MXCSR 0x1F80 and 0x9FC0. All 2,343,924 samples
matched, including the SSE status flags.

The same tracks drove 781,308 complete local bone transforms. Six
combinations of state counts, layers, masks and scale used synthetic
bone indices and weights, with more than one distinct clip contributing
to 488,122 of the transforms. The 76 output bytes, overweight flag and
MXCSR matched each time. The separate Unicorn test covers non-identity
bone mappings and cases where no state contributes.

### Test builds

The local control is tag `026g-rev111` (`1c4791de25`). Both sides used
`tools/test-build 111` with the exe target. The control's arena matches
the tag. Reinstating just its required content bits 97–111 in memory
and updating the PE checksum reproduces the recorded without-server
executable hash. Neither test build requires those files to start.
The installed data and native fixtures stay in the private setup at
`private/dense-client-dec20/`.

The i386 scene test used 4,000 models over 300 metres. Visible counts
and ordered callback hashes matched in four cameras and four shadow
views with 0, 32, 256 and 4,000 models moved. The emitter tests compared
40-tick particle snapshots with both stub updates and a mix of real
and stub updates. The in-game comparison is separate.

### Paired CPU measurements

Two sessions (A and B) compared the same revision 111 control with the
client that fills the result buffer directly. The i386 drivers ran on
logical CPU 11 of a Ryzen 9 5900X in the measurement queue. They
alternated which executable went first and measured warmed work with
`CLOCK_THREAD_CPUTIME_ID`. Each arrow gives two separate medians,
control → candidate. The percentage is the median of the savings
within each pair, so its value can differ from the ratio of the two
medians. Absolute times varied on this shared machine.

Both runs sized and built all 2,546 clips in archive order in batches
of up to 64. Timed work included the CRC-sorted names, track
construction, events and managed-resource pins. The driver read the
inputs and allocated storage before timing. The 116–119 ms saved is
for one pass over the whole set in memory. It does not measure disk
I/O, decompression or joining a match.

| Animation load | A (ms) | A saved | B (ms) | B saved | Faster pairs |
|---|---:|---:|---:|---:|---:|
| All clips with names and events | 425.02 → 309.43 | 27.67% | 455.47 → 336.66 | 25.70% | 30/30 |

The matrix rows cover the same 130,218 bone tracks in both sessions.
They include setting up the clip pointers and time for each batch.
Session A also timed the sampler alone on a smaller set of 64 clips.
Its individual median times rose despite small paired savings (8/15
and 9/15 faster pairs). Session B repeated this across the full set,
with 45 sample times per track spread across 15 pairs. Only the
full-set measurements appear here.

| Per bone | A (ns) | A saved | B (ns) | B saved | Faster pairs |
|---|---:|---:|---:|---:|---:|
| Sample 6 channels | — | — | 63.16 → 60.32 | 3.91% | 12/15 |
| Sample 9 channels | — | — | 59.95 → 55.02 | 7.93% | 15/15 |
| One state | 223.54 → 219.43 | 1.81% | 227.23 → 221.18 | 2.21% | 29/30 |
| Three states, two layers | 652.10 → 622.70 | 3.96% | 661.81 → 634.84 | 3.90% | 30/30 |
| Eight states, mask for a third | 591.04 → 565.63 | 4.93% | 601.02 → 568.42 | 5.61% | 30/30 |
| Eight states, all | 1496.30 → 1407.52 | 5.83% | 1537.42 → 1430.90 | 6.65% | 30/30 |
| One state with scale | 334.79 → 328.83 | 2.03% | 341.69 → 334.93 | 1.89% | 26/30 |
| Twenty states, mask for a third | 1735.93 → 1652.89 | 4.98% | 1791.06 → 1696.58 | 4.56% | 30/30 |

The particle driver used the action order, coordinate space and particle
limits of ten installed emitters with synthetic particles. It supplied
an identity transform before the action scan, ran native billboard
and colour updates with test inputs and used stand-ins for other
actions and the renderer. Each trial covered about 50,000 particle
updates per case, including the cost of building the action batches
each tick. The game has other work and a different mix of effects.

| Emitter and particle count | A (ns/particle) | A saved | B (ns/particle) | B saved | Faster pairs |
|---|---:|---:|---:|---:|---:|
| Frozen 15 right hand × 1 | 103.09 → 90.50 | 13.10% | 99.28 → 91.74 | 9.02% | 31/34 |
| Forest right hand × 6 | 88.35 → 67.48 | 21.98% | 86.14 → 69.69 | 17.87% | 34/34 |
| Forest rays × 100 | 57.01 → 37.73 | 33.27% | 53.91 → 36.68 | 30.24% | 33/34 |
| AK idle muzzle × 100 | 52.91 → 38.05 | 30.53% | 49.17 → 36.79 | 19.73% | 33/34 |
| AK distortion × 100 | 81.48 → 65.53 | 22.55% | 81.32 → 65.87 | 20.44% | 32/34 |
| AK anim smoke × 10 | 71.61 → 67.30 | 11.68% | 70.67 → 66.76 | 8.80% | 29/34 |
| Concrete sparks × 15 | 26.48 → 24.40 | 14.90% | 28.24 → 23.88 | 15.84% | 29/34 |
| Smoke grenade × 100 | 73.61 → 61.62 | 11.72% | 66.50 → 54.69 | 12.87% | 30/34 |
| Grenade flash × 100 | 79.73 → 66.11 | 14.00% | 68.72 → 64.07 | 6.96% | 29/34 |
| Human onix × 100 | 92.13 → 72.35 | 21.59% | 86.37 → 69.65 | 18.91% | 33/34 |

The scene driver used the game's tree and `select_models` with a
stand-in for drawing surfaces. The combined workload has two camera
queries, four shadow queries, one moved-only query and the frame-end
clear. With 32 moves the saving was about a quarter in each session.
With every object moving, the separate moved-only query and the
move/query/clear sequence were close to even. Sparse movement is what
makes the mask pay for itself.

| 4,000 models | A (µs) | A saved | B (µs) | B saved | Faster pairs |
|---|---:|---:|---:|---:|---:|
| Ordinary visibility | 36.012 → 32.340 | 10.58% | 22.398 → 20.697 | 7.81% | 24/30 |
| Moved query, stationary | 32.746 → 0.575 | 98.27% | 22.192 → 0.315 | 98.50% | 30/30 |
| Clear, stationary | 9.939 → 0.211 | 97.98% | 7.065 → 0.102 | 98.56% | 30/30 |
| Moved query, all moved | 50.580 → 49.657 | 2.00% | 32.889 → 32.715 | -0.54% | 18/30 |
| 32 moves, moved query, clear | 65.081 → 12.398 | 80.92% | 42.988 → 8.243 | 80.89% | 30/30 |
| 256 moves, moved query, clear | 159.184 → 83.322 | 47.82% | 109.990 → 59.019 | 46.12% | 30/30 |
| 4,000 moves, moved query, clear | 2137.296 → 2075.890 | 2.36% | 1700.299 → 1706.968 | 0.15% | 19/30 |
| Six ordinary, one moved, clear | 247.439 → 200.103 | 24.25% | 164.517 → 127.286 | 22.70% | 29/30 |
| Same with 32 moves | 283.686 → 210.886 | 24.08% | 184.908 → 133.915 | 24.29% | 30/30 |
| Same with 256 moves | 370.656 → 288.227 | 25.20% | 244.154 → 198.477 | 21.79% | 29/30 |

### Replay check

The private 6v6 recording on map 61 (mode 2) converted to 87.3 s with
34 input events and nine keyframes. The comparison takes the last
`-dump_hashes` value of each 50 ms tick, excluding the keyframes the
game loads. These two pairs predate the result-buffer change. The
initial pair had 1,737 such ticks on both sides. All
1,530 after the 10,450 ms keyframe agreed. The 207 at 100–10,400 ms
differed, before play began at 20,450 ms.

The unmodified client reproduced **both** opening sequences. Five
fresh `SKHID_WORLD_DUMP` runs (three control, two candidate) saved 228
worlds each through 11,500 ms. For each of the two sequences, a
control and candidate produced all 228 worlds byte for byte. Across
sequences the only difference was one byte at statistics offset 1,067.
This is the low byte of [`m_active_in_match_players_mask`](snapshot_rules.md#3-the-statistics-blob)
after 20 player records of 40 bytes, 10 battery records of 26 and
seven tail bytes. It was 0 or 31 in **both** builds. Mode 2 leaves
that field uninitialised. This work leaves the field, its writer and
the world parser unchanged.

A second full replay pair swapped the starting values. Each build
reproduced the other build's entire first sequence of 1,737 non-keyframe
hashes. These runs also saved the world bodies. Among 1,738 ticks saved
by both, including the 52,900 ms keyframe, 1,531 were byte-identical.
The 207 opening worlds again differed only in that one byte. Six other
keyframes were saved by the candidate alone.

### Texture ownership

Between connection and first synchronisation in the 6v6 run the game
logged 102 camouflage/decal cook completions in 704 ms. The median
reported bake was 2,680.552 ms. These are overlapping requests. Adding
the times would overstate the delay. Patch 121 can have several bakes
waiting for readback when a dispatch completes them.

The earlier FIFO experiment (`0fd05fcd46`, this note on
`perf/ready-texture-fifo`) removed all 8,128 successor moves when draining
128 entries. Neither replay pair improved warm p99. In the two instrumented
FIFO runs the managed release at `0x153746` accounted for 97.8% and 99.7%
of warm removal time, including any waits.

At `0x11450` the last reference can enter `0xE01B0`. Unregistering at
`0xE02A0` can still find the resource reclaimed. On success destruction
can run the cook at `0xFAE40`. The resources thread frees directly at
`0xFB710`, while another thread queues the resource at `0xFBF10` and
signals the resources thread. The clip change leaves this protocol and
the texture queue intact. Distinguishing unregister time, cook time and
queue contention would need timers within that last release.
