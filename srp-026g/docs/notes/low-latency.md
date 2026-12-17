# Reduce input lag with DirectX 11 (patch 349)

The owner, 2026-12-10: "0.69 had option to reduce input delay in the engine, we only have this for
dxvk". Our "Reduce input lag" (`srp_dxvk_low_latency`, then in the Vulkan options' panel) gave DXVK its
`dxvk.latencySleep` and nothing else; players on the default DirectX 11 renderer had no such option.
This note says what retail 0.69d0's option does, what 0.26g does in the same place, and what patch
349 changes.

## Retail 0.69d0: "Minimize input lag"

Read from the retail x64 exe (`tools/re-kit/v069d/identity.json`, MD5 6f77752e...), statically; the
addresses are that exe's (`tools/re-kit/v069d/functions.tsv`).

- **The setting:** the console variable `minimaze_input_lag` (spelled so), a bool at 0x20F43E3B4,
  off by default (zero-initialized; its constructor 0x2000766B0 links the console object 0x200AB1990
  into the console list). The Settings option 0x17 (0x200254867) finds it by that name. Its texts:
  `st_minimize_input_lag_option` "Minimize input lag", `st_minimize_input_lag_option_hint`
  "Minimizes input and network lags. May cause lower frame rate." (the 0.69d0 English dictionary).
- **Its readers:** two, both in the engine's logic thread, and nothing else: 0x2000FE639 (the
  test 0x2000FE630) and its inline copy 0x2000FE78D (the logic step 0x2000FE740). No render, D3D11 or
  DXGI code reads it.
- **What they test:** 0.69d0's render is two threads: a frontend that builds a frame's commands and
  counts its frames (0x20F440204, after it enqueues the end-of-frame command, 0x2004753E1), and a
  render device thread that runs them on D3D11, the Present among them, and counts its frames when
  it reaches that command (0x20F440104, 0x20043F54A). The logic must wait while its frame id
  (+0xE3C) is past the frontend's count, or past the device's count plus 1 with the option off,
  plus 0 with it on:

  ```
  must_wait = logic_frame > frontend_frames
           || logic_frame > device_frames + (minimaze_input_lag ? 0 : 1)
  ```

  So with the option the logic ticks frame N+1 (and reads the mouse and the keyboard for it) only
  once the device thread has ended frame N, its Present returned, instead of while it still draws N.
- **The wait:** event-driven, the same with the option on or off: the logic flags a waiter
  (0x20F43E3B0), tests again, and its scheduler waits on an event (0x20B51B3B8) that the device
  thread sets at its end of a frame when the flag is up (0x20043F59E), as does the frontend
  (0x200475427).
- **What it does not do:** no SetMaximumFrameLatency (the exe holds no IDXGIDevice1 or IDXGIDevice
  IID), no GPU event query, no flush before Present (`d3d_flush` is a debug key of its own that
  clears and flushes the context after Present, 0x20044039D, unrelated to the option), no change of
  where the input is read.

## Stock 0.26g

- **The logic's lead:** the code is 0.10b's `engine_world::logic` (the decompiled 0.10b source,
  `engine/sources/engine_world_logic.cpp`, the same tests and loop): engine_world::logic (0x1A390) ticks (logic_tick 0x1A030: the game's tick,
  which polls the mouse and the keyboard at its start, `game::tick` 0x1EC890, raw-mouse.md), then
  waits while its frame id (engine world +2ECh) is past the render's frames ended plus 1 (0x1A404 and
  again in the wait 0x1A593). The render's count (render world +160h's engine world +28h) goes up when
  the render thread runs the logic's end-of-frame command (render::world::end_frame_logic 0x1F190,
  0x1F1B3), which the logic queues after the frame's draw, the Present included (the 0.10b source's
  order: `game::renderer::end_frame` queues `end_frame_logic` behind the draw). One render thread
  does both 0.69d0's frontend and device work, so 0.26g's plus 1 is 0.69d0's "off": the logic ticks
  frame N+1 while the render draws N. No such variable, string or code is in 0.26g: the option came
  later.
- **The wait:** a poll: no apc call to run, Sleep(1) (0x1A55D), then the test again. Sleep(1) lasts
  1 ms only under a 1 ms timer resolution; nothing in the stock exe asks for one (no winmm import; patch
  255 asks for it only while a frame rate limit runs).
- **The swap chain** (`initialize_swap_chain` 0x3CF6C0, its desc filled at 0x3CF574..0x3CF5ED):
  BufferCount 1, DXGI_SWAP_EFFECT_DISCARD, windowed at creation, no flags, R8G8B8A8_UNORM; the window
  association DXGI_MWA_NO_ALT_ENTER and NO_WINDOW_CHANGES. `present` 0x3CF7F0: Present(sync interval
  1 with Vertical sync, else 0; flags 0) at 0x3CF90E. No IDXGIDevice1::SetMaximumFrameLatency, so
  DXGI's default maximum frame latency, 3, holds: Present returns at once while fewer than three
  frames are queued for the GPU. No query, no Flush.

### The DirectX 11 path's delay, as far as the code shows it

From the moment the logic reads the input for frame N to the moment that frame's Present returns,
then to the screen. T is a frame's time (16.7 ms at 60 fps, 6.9 ms at 144 fps).

| Step | Stock 0.26g | With patch 349 |
|---|---|---|
| The logic's lead: frame N's commands wait for the render to end frame N-1 | up to 1 frame (16.7 ms at 60, 6.9 ms at 144), less the tick's own time | none: the tick starts when the render ended N-1 |
| The render draws N and calls Present | its CPU time | the same |
| DXGI's queue (Windows' DirectX 11, the default maximum latency 3) when the GPU is the slower | up to 3 frames (50 ms at 60, 20.8 ms at 144) | the same: 0.69d0 does not touch it |
| The GPU's frame, then the scan-out (vsync: the next vertical blank) | 1 frame and more | the same |

Under DXVK (every Linux run, and Vulkan/DXVK on Windows) DXVK caps the frame latency at the buffer
count, 1 (dxvk-option.md, "Frame latency is already 1"): its queue row is up to 1 frame. The logic's
lead row is the same with either renderer: it is the engine's, before any D3D call.

The cost by the code: with the lead none the logic and the render no longer overlap, so when the CPU
limits the frame rate a frame takes the tick's time plus the render's instead of the longer of the
two; when the GPU limits it (Present blocking on a full queue) the logic's tick runs while the GPU
works and costs little. Plus one SetEvent a frame on the render thread and a wait on the logic
thread where Sleep(1) was.

## Patch 349

- **One setting, both renderers:** `srp_dxvk_low_latency on|off` in user.cfg (patch 83's console
  variable, "Reduce input lag", a checkbox row of the Graphics tab's right column under "Performance
  readout" with either renderer since 2026-12-11, dxvk-option.md; the name kept, as `srp_dxvk_frame_limit` kept its
  name when the frame rate limit went to both renderers). Read at every logic frame: Apply takes
  effect at the next frame. With DXVK it also still gives DXVK `dxvk.latencySleep` at the next start,
  as before; the two add up, as DXVK's latency sleep assumes the game reads its input after Present
  returns, which the engine then does.
- **The lead:** `engine.logic_lead` (0x1A404) and `engine.logic_lead_again` (0x1A593) let the
  logic's test allow no frame (the register the game adds one to set one lower, the ids wrapping as
  the game's): 0.69d0's option exactly, 0.26g's render thread being 0.69d0's device thread.
- **The wait:** `engine.logic_wait_poll` (0x1A4FF, the wait's try of an apc call; with none queued, and the
  setting on, it goes to the test again, 0x1A582, past the poll's Sleep: the call 0x1A55D carries a base
  relocation, which no hook may cover): in place of Sleep(1), a
  wait of at most 1 ms on an auto-reset event (CreateEventA, made at the first such wait) that
  `render.frame_ended` (0x1F1B6, right after end_frame_logic's count went up, on the render thread)
  sets. 0.69d0 waits on an event its render sets in the same way; 0.26g's poll would add up to a poll
  period (1 ms at a 1 ms timer resolution, up to 15.6 ms at Windows' default) to every frame once the
  logic waits for the render each frame. An event that came while the logic did not wait ends the
  next wait at once, which then tests again: no end of a frame is missed. Windows refusing the event:
  one line, then the game's Sleep.
- **Off:** the game's own tests and Sleep, as revision 100's; each tick started just in time (below)
  only with `SKHID_LOGIC_JUST_IN_TIME=on`. The render's SetEvent runs only once the event exists (the
  setting was on once in this run).
- **Not a match's computation:** the simulation steps by its own clock; only when the logic ticks
  against the render changes. No simulation_changes row.
- `srp_patches.log`: `low latency: on: ...` at the first logic frame with it on, `low latency: off:
  ...` when it goes off again. `SKHID_LOW_LATENCY_STATS=1` (diagnostics, off by default): every 1000
  logic frames how far the logic was ahead of the render after its tick (frames ticked the render had
  not ended: 0, 1, 2, more), and the timing of "Just in time" below; by itself it changes nothing.

## Just in time: the setting off, when asked for

Issue #3648 proposed waking the logic's wait on the render's end of a frame (the event above) with the
setting off too. Alone that makes the input older: the tick starts sooner after the render's end of
the frame before and then waits longer for the render. The owner, 2026-12-17: wake on the event but
start the tick just in time, like DXVK's latency sleep. It is off by default: the game waits as
revision 100's. The owner, 2026-12-17, after it was merged: "gameplay inputs should be very carefully
touched, everything there can affect gameplay feel"; a timing model is not enough to make an
input-timing change the default before he has played it. `SKHID_LOGIC_JUST_IN_TIME=on` in the game's
environment turns it on, with the setting off (no Settings row; any other value, or none, is off).

**The stock wait, with the lead of one frame** (engine_world::logic 0x1A390): tick n+1 may start once
the render has ended n-1 (0x1A404, then 0x1A593 each turn), and its input is read at its start
(`input_world::tick` from `game::tick`, 0x1ECB67). Each turn of the wait (0x1A41F..0x1A5AA) runs the
logic's callbacks inline (the sound user +2C8h, the network world +2C4h, the render channel's processed
items 0x173D0), the game's `on_waiting_for_render` (vtable +0Ch, 0x1EDDE0), one apc call if one is queued
(0x1A4FF), else the task pool's `on_current_thread_locks` (0x10D250), Sleep(1) (0x1A55D) and
`on_current_thread_unlocks` (0x10D300), then the test. The game sets a 1 ms timer itself
(`timeBeginPeriod(1)` at 0xE57B1), so a turn is 1 to 2 ms on Windows, about 1 ms under Wine. The render
takes n+1's commands when it has ended n (end_frame_logic's count, 0x1F1B3, after the draw and its
Present). With R the render's frame and L the tick, R longer than L (the headless runs at 5, 12 and 16
players: R 5.4 to 8.3 ms, L 1.6 to 4.0; any PC the GPU, vsync or a frame limit holds), tick n+1's
commands are ready about R - L before the render takes them: its input is that much older on screen.

**The patch** (`low_latency/pace.rs`, one enum of the logic's phase and one transition, `Pacer::step`):

- *The hold.* At a test where the render has ended the frame before and the game would let the tick
  go, the test is made to wait (its register two under the frames ticked, so the compare after the
  game's `inc` fails) until the first test at or after the release. The wait's turns are the game's own,
  unchanged: the callbacks, `on_waiting_for_render`, the apc call or the pool's locks, Sleep(1) and
  unlocks. No sleep of its own.
- *The release:* the render's end of the frame before, plus the shortest of the render's last 16
  frames, less the longest tick, 1 ms (DXVK's `latencyTolerance`) and the longest turn (the test after
  the last held turn may come a turn later). The render's frame is its own: from one end of a frame to
  the next, less the time the tick's commands came after the end before (its wait for them, at most).
  The longest tick and turn fade by 1/256 at each new one (half in 177: 1.2 s at 144 fps, 3 s at 60):
  a rollback's re-run ticks (`netcode_port_069.md` 4: 70 to 128 a second in 12 to 17 player matches),
  a cooked model or a hud's slow frame keeps the holds short for seconds, not for 16 frames. So a hold
  is shorter than one render frame, and with the logic as long as the render there is none.
- *Never held:* with no history (fewer than 16 ticks, turns and render frames measured since the run's
  start or a stall), the setting on (its lead none), without `SKHID_LOGIC_JUST_IN_TIME=on`, when the render has
  already ended the logic's last frame (it waits now), and when the render's end of the frame before has
  not been told yet.
- *Late:* a held tick that ends after the render ended the frame before it (the render waited for it):
  the next 16 frames are not held, the fading longest tick kept and raised by it.
- *A stall:* a tick, a turn or a render frame of 100 ms or more (a load, a pause, a window put away):
  everything measured is forgotten (no history again).
- *What the render tells:* at its end of a frame (`render.frame_ended`, 0x1F1B6) its count (render world
  +160h's +28h, in EAX there: `vostok::render::frame_count`) and the performance counter, under a lock.
  The costs: a QueryPerformanceCounter and a lock a frame on the render thread, and one of each at
  every test on the logic thread (a test a turn).

The frame limit (patch 255) and vsync are inside the render's frame, so with them the hold is
long, and a late tick is taken up by their wait. The lobby is paced the same way. Nothing a match
computes changes: the simulation steps by its own clock (as with the setting).

**The model** (`scripts/logic-pace/model.py`: the recurrence above, the pacer ported line for line;
60,000 frames a case, the stock and the new run on the same render frames and ticks; Windows'
turns 1.05 to 2.05 ms, Wine's 1.05 to 1.15). The ticks: steady and jittered at the headless runs' R and
L, and two live traces: revision 33's (`netcode_port_069.md` 4: a step 0.7 ms, a load 0.47, a partial
step 0.85, other work 1.13, 60.7 rollbacks a second with its histogram of re-run steps, rare 20 to 37 ms
ticks; its simulation p50/p90/p99 2.09/4.00/6.65 ms against the measured 2.27/3.87/6.71) and 16
places' (`confirmed-view-trial.md`: a partial step 1.6, a whole tick 3.0, a re-run tick 2.1, a load
0.79, 49 rollbacks a second). The render: its own frame lognormal (sigma 0.11, the shape of
`performance-026g.md`'s displayed frame times) and drifting; the GPU's frame with `r_gpu_sync`; patch
255's limiter. The input's age is from the tick's start to the render's end of its frame:

| Ticks | Render | Frame, p99 (stock = new) | Input age on screen, Windows | Wine |
|---|---|---|---|---|
| steady L 1.6 | its own 5.4 | 5.40, 5.40 | 10.00 → 9.15 | 10.25 → 8.58 |
| steady L 2.99 | its own 6.06 | 6.06, 6.06 | 11.32 → 11.20 | 11.57 → 10.63 |
| steady L 4.0 | its own 8.3 | 8.30, 8.30 | 15.80 → 14.45 | 16.05 → 13.88 |
| jittered L 1.6 | its own 5.4 | 5.41, 8.26 | 10.02 → 9.89 | 10.28 → 9.77 |
| jittered L 4.0 | its own 8.3 | 8.32, 12.64 | 15.84 → 15.69 | 16.09 → 15.69 |
| live, revision 33 | its own 6.06 or 8.3 | 6.20, 9.64; 8.36, 12.72 | 11.53 → 11.53; 15.89 → 15.89 | 11.73 → 11.73; 16.13 → 16.11 |
| live, revision 33 | its own 16 (a slow PC) | 16.03, 24.33 | 31.26 → 29.45 | 31.51 → 29.13 |
| live, revision 33 | GPU 12, its own 4 | 12.07, 18.38 | 23.34 → 22.99 | 23.59 → 22.97 |
| live, revision 33 | limit 60 fps, its own 6 | 16.67, 16.67 | 32.53 → 28.01 | 32.78 → 27.71 |
| live, 16 places | any of these | as the stock's | as the stock's (±0.1) | as the stock's (±0.1) |

The mean and the 99th percentile frame are the stock's in every case (the largest change +0.02 %).
Frames more than 1 ms longer than the stock's same frame: at most 9 in 10,000 (the slow PC with
revision 33's ticks; 3 with the 60 fps limit, 5 with 16 places on the slow PC, under 4 elsewhere), each
where one of the trace's rare 20 to 37 ms ticks came during a hold: that frame longer by up to the
hold (the worst frame 50.6 → 52.0 ms on the slow PC, 39.9 → 44.5 with the limit). An input at a random moment reaches the
screen sooner by the same as the age. With 16 places the rollbacks' ticks leave no room in any render:
nothing is held there.

Constructed worst cases (the render's own frame 16 ms and steady, no limit or GPU wait to take a late
tick up; Windows' turns):

| Case | Frames >1 ms longer than the stock's | The most |
|---|---|---|
| 1 ms ticks, then one of 14 ms | 1 | 11 ms (that frame 27 ms) |
| 1 ms ticks, every 17th, 34th or 60th 9 ms (past a 16-frame window) | 0 | 0.9 ms |
| 1 ms ticks, every 250th 9 ms | 40 in 10,000 | 4.6 ms |
| 1 ms ticks, every 1000th 9 ms | 10 in 10,000 | 6.8 ms |
| the render from 16.7 to 6 ms a frame at once (a limit turned off) | 1 | 2.6 ms, no frame longer than 16.7 |
| one turn of 8 ms in a hold (the logic thread not run) | 1 | 2.4 ms |

A tick far longer than any of the last seconds is the one thing it cannot see: its frame is longer by
up to the hold, once, and the stock's frame was not. The mean frame rate does not fall in any of them.

**In the game** (needs a run; on Windows above all, where the turn is 1 to 2 ms):

- One run shows both ways: `set SKHID_LOGIC_JUST_IN_TIME=on` and `set SKHID_LOW_LATENCY_STATS=1` in
  the `cmd` that then starts `Skhid.bat` (Linux: `SKHID_LOGIC_JUST_IN_TIME=on SKHID_LOW_LATENCY_STATS=1
  ./Skhid-local.sh launcher`), the setting off, a match of a few minutes. The log's first line of the
  patch's says `an A/B run, not normal play`. The windows of 1000 logic frames take the stock wait and
  the just-in-time start by turns (the stats alone change nothing: an A/B run needs both variables, so
  stats asked for another reason never move a tick);
  `srp_patches.<date>.log` says for each `low latency: 1000 ticks (lead one, the stock wait)` or `(lead
  one, just in time)`, then the logic's lead, `<n> frames of <us> us` (the render's mean frame),
  `the tick in <us> us after the frame before ended` (the render's wait for the tick, at most), `input to
  its frame's end <us> us (worst <us>)` and `held <n>, late <n>`. Compare the two kinds of line: the
  frame the same, the input's age lower, `late` a few in 1000 at most.
- The feel, and the readout's view: a plain run with `set SKHID_LOGIC_JUST_IN_TIME=on` (the log says
  `SKHID_LOGIC_JUST_IN_TIME=on: ... start just in time`) against one without, each with "Measure
  performance" (patch 286) or the F11 readout: the frame rate, its worst frames and "waits for game"
  (patch 286's direct measure of the render's wait for the logic) the same.

**Not done:** an exact end of the hold. The test after the last held turn comes up to a turn later, so
the hold ends a turn early; patch 255's Sleeper (a high-resolution timer) for the last turn would add
0.2 to 1.2 ms in the model on Windows, but it would have to take the pool's locks and unlocks around
it in the hook (the Sleep's call carries a base relocation). The render's wait in the stats is the
tick's lateness against the render's end of the frame before, an upper bound; the readout's is the
direct one.

## Checked, measured, not done

- `tools/check low-latency` (`check_low_latency_026g.py`, Unicorn): the two tests, the poll and the
  render's end of a frame run in the built exe beside the original (README, patch 349); since the
  just-in-time start also the two threads' tests and ends of frames in turn on a clock the check sets
  (step 6): without `SKHID_LOGIC_JUST_IN_TIME` (the default) every test the original exe's at the same
  test; with it on never a test that lets the logic go where the original's waits, ticks held once
  measured and each in before the render ends the frame before it, the lead none's with the setting on.
- `cargo test -p patches low_latency`: the pacing's transitions (no hold without history, the hold
  shorter than a render frame and in before the render wants the tick, a late tick backing off at once,
  a returning spike late once, a stall forgetting, the stock path and the setting on never held; the
  stock wait without the variable, stats or not, and the A/B run said first).
- The headless runs: below.
- Not run on Windows: under Wine the DirectX 11 path is DXVK, so DXGI's own queue and the native
  driver were not seen. The Windows path was made correct by reading: the patch makes no D3D11 or
  DXGI call; it changes the engine's own threads, which are the same with either renderer.
- Not done, a possible next step: DXGI's own queue of up to three frames (Windows' DirectX 11 only)
  would shrink with IDXGIDevice1::SetMaximumFrameLatency(1) on the game's device. 0.69d0 does not do
  it, so this patch does not.
