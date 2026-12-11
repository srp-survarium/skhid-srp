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
- **Off:** the game's own code: the same tests, the same Sleep. The render's SetEvent runs only once
  the event exists (the setting was on once in this run).
- **Not a match's computation:** the simulation steps by its own clock; only when the logic ticks
  against the render changes. No simulation_changes row.
- `srp_patches.log`: `low latency: on: ...` at the first logic frame with it on, `low latency: off:
  ...` when it goes off again. `SKHID_LOW_LATENCY_STATS=1` (diagnostics, off by default): every 1000
  logic frames how far the logic was ahead of the render after its tick (frames ticked the render had
  not ended: 0, 1, 2, more).

## Checked, measured, not done

- `tools/check low-latency` (`check_low_latency_026g.py`, Unicorn): the two tests, the poll and the
  render's end of a frame run in the built exe beside the original (README, patch 349).
- The headless runs: below.
- Not run on Windows: under Wine the DirectX 11 path is DXVK, so DXGI's own queue and the native
  driver were not seen. The Windows path was made correct by reading: the patch makes no D3D11 or
  DXGI call; it changes the engine's own threads, which are the same with either renderer.
- Not done, a possible next step: DXGI's own queue of up to three frames (Windows' DirectX 11 only)
  would shrink with IDXGIDevice1::SetMaximumFrameLatency(1) on the game's device. 0.69d0 does not do
  it, so this patch does not.
