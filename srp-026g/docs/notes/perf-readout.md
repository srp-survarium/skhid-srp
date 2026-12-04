# The performance readout (exe patch 285)

The owner, 2026-12-04: players report FPS drops; "I want ppl to know to tell me what this causes so
they can enable some settings to monitor GPU/CPU usage".

## For players

Settings → Graphics → "Performance readout" (under the quality rows) → Apply; it shows at once, no restart. In a
match, under the FPS and ping line:

```
143 FPS, 7.0 ms, worst frame 21 ms
CPU: render 48%, game 63%
Waiting: GPU 31%, Present 2%
Video memory: 2.9/4.0 GB
Limit: GPU
Worst in 60 s: 38 FPS, frame 85 ms
Limit: CPU (game thread)
[graph: the last 60 seconds]
```

- **FPS, ms, worst frame:** the second's frame rate, its mean frame time and its longest frame (a
  hitch shows here even when the FPS looks fine).
- **CPU: render, game:** how busy the game's two main threads were, of the second: the render thread
  (draws the frame: the second less its waits) and the game thread (the match's simulation, the hud:
  its CPU time). This game is limited by one of them long before the whole CPU is busy, so these, not
  the CPU's total, say whether the CPU is the limit.
- **Waiting: GPU, Present:** how long the render thread waited for the GPU to finish the frame
  before, and how long it was held in the swap chain's Present (the vertical sync; a frame limit of
  the driver, of an overlay such as RivaTuner, of a variable-refresh monitor; under DXVK the GPU too).
- **Video memory:** used by the game, of its budget (Windows 10 and later, and DXVK).
- **Limit:** which of these limits the frame rate, in words: the frame rate limit (Settings), video
  memory full, the GPU, vertical sync, "a frame limit or vsync outside the game" (held in Present with
  the game's own vsync off), "GPU or vertical sync" (held in Present under DXVK), the CPU's game
  thread, the CPU's render thread, or none found (then the time goes elsewhere: another program, a
  disk, a hitch).
- **Worst in 60 s** and the **graph** (the owner, 2026-12-04: "it should also show history, right?"): a
  drop lasts a second or two and the picture is taken after it, so the worst second of the last minute
  is named in the same words, and the graph shows the minute: a bar a second, its height the second's
  worst frame on a fixed scale (lines at 16.7 ms and 33.3 ms, i.e. 60 and 30 FPS; a bar over 50 ms is
  clamped, a white cap on it), its colour the second's limit: blue the GPU (and video memory, and DXVK's
  Present), orange the CPU (game or render thread), grey neither (none, a frame limit, vsync). The history starts at
  each match (the hud is made again) and when the setting is turned on.

What to send (the owner's text for Discord):

> **EN** FPS drops? Help me find why:
> 1. Settings → Graphics → tick "Performance readout" → Apply.
> 2. Play a match. When the FPS drops, press F11: a screenshot with the readout goes to the game's
>    `screenshots` folder.
> 3. Send me that screenshot.

> **UK** Падає FPS? Допоможіть знайти причину:
> 1. Налаштування → Графіка → увімкніть «Показник продуктивності» → Застосувати.
> 2. Зіграйте матч. Коли FPS падає, натисніть F11: знімок екрана з показником з'явиться в теці
>    `screenshots` гри.
> 3. Надішліть мені цей знімок.

> **RU** Падает FPS? Помогите найти причину:
> 1. Настройки → Графика → включите «Показатели производительности» → Применить.
> 2. Сыграйте матч. Когда FPS падает, нажмите F11: снимок экрана с показателями появится в папке
>    `screenshots` игры.
> 3. Пришлите мне этот снимок.

## How it measures

Every number is of one second, on the render thread, closed at the first Present a second after the
last close.

- **Frames** (`render_output.present`, chain order 5: after patch 255's wait and patch 152's
  screenshot): the count, the longest time from one Present to the next, the Present's sync interval
  (`res_render_output.sync_interval`, +E8h, present writes it right before: 1 with r_vsync). A frame a
  screenshot was saved in (patch 152 counts its saves, `screenshot::saves`; F11 pauses the render
  thread 20-190 ms or more to write the PNG) is left out with its time: not a frame of the second, not
  its worst, not in its wall time; the log says how many were left out.
- **In Present** (`renderer.presented`, 0x13DD4B, right after renderer::render's call 0x13DD46 of
  res_render_output::present): from the Present's moment to here. With r_gpu_sync on the CPU is at most
  a frame ahead of the GPU, so DXGI's Present rarely waits for the GPU; what holds it is the vertical
  sync or something outside the game (a driver's forced vsync or frame limit, RivaTuner's limiter, a
  variable-refresh cap). DXVK's Present waits for the frame before (its frame latency 1), so there the
  GPU's time is in Present too.
- **The wait for the GPU** (`renderer.frame_synced`, 0x13DE5F): from Present's return to here.
  renderer::render, with r_gpu_sync on (its byte 0xA71BF7, 1 by default; 0.10b `renderer.cpp`), waits
  for the event query it issued after the frame before (event_query::wait 0x3CF4B0 at 0x13DE1F: in
  get_query_data 0x3BB400, GetData again and again, after each a SwitchToThread (0x870120) and, when that
  ran nothing, a Sleep(0) (0x87011C)) and issues a new one. The wait is how much longer the GPU took for
  that frame than the render thread for this one. 0x13DE5F is the join of the sync's on and off paths.
  Frames presented elsewhere (the loading screen, is_ready_for_render 0x13CA02/0x13CB73,
  flush_hw_commands 0x117EDF) add no wait.
- **The render thread's share:** the second less its three waits (in Present, for the GPU, patch 255's
  limiter, `frame_limit::waited`), by the clock. Not its CPU time: the GPU wait spins, yields and
  sleeps by turns and Present blocks, so CPU time less the waits under-reads (the review of #3211:
  "render 0-10 %" with 60 % blocked in Present) and CPU time alone over-reads. What the clock's share
  says is the time the render thread spent on the frame itself, including what it waited for
  otherwise (the logic thread's frame, another program on its core).
- **The game thread's share:** its CPU time (GetThreadTimes, kernel + user, 100 ns), opened once
  (OpenThread, THREAD_QUERY_LIMITED_INFORMATION) by the id it gives at its first match frame with the
  setting on (`player_icons.update_start`). It waits for the render with Sleep(1) when it is a frame
  ahead (0.10b `engine_world_logic.cpp`): no CPU time. Windows samples thread times at the scheduler's
  tick (15.6 ms): over a second about ±2 %, and a thread that sleeps and wakes within ticks can be
  counted high or low. Under Wine GetThreadTimes of another thread reads the kernel's figures
  (`/proc`); if a Wine build answers zeros, "game 0 %" is that, not an idle thread (not seen, not run).
- **Video memory:** the swap chain's device as an IDXGIDevice, its adapter, that as an IDXGIAdapter3
  (found once at the first Present with the setting on, kept), QueryVideoMemoryInfo(node 0, local):
  CurrentUsage of Budget. None before Windows 10 (no IDXGIAdapter3): the line leaves it out. The budget
  is Windows' own or DXVK's (Vulkan's memory budget: its factory answers IDXGIVkMonitorInfo) and
  measured; Wine's wined3d guesses one from its table of GPUs, so there the numbers show but the verdict
  never says "video memory".
- **The limit** (`perf_readout::Readout::of`, unit-tested): the frame rate within 5 % of the running
  frame rate limit (patch 255's, or DXVK's of the start) → frame rate limit; else video memory used at
  95 % of a measured budget → video memory; else, of the GPU wait (threshold 30 %), the time in Present
  (30 %), the game thread (85 %) and the render thread (85 %), the one most over its threshold → GPU;
  for Present: under DXVK "GPU or vertical sync", with the game's vsync "vertical sync", else "a frame
  limit or vsync outside the game"; game thread; render thread; else none.
- **The setting** (`main_menu.swf`, `Settings.placePerfReadout`): a checkbox of the Graphics tab's right
  column, a row under its last quality row (the distance detail); the quality rows' step is 28 now (the
  timeline's 30 left no room above the window's bottom; `SrpDistanceDetail.ROW_STEP`). The Gameplay tab's
  columns have no free row (the left one's next row would end under the window's bottom: the harness
  measured it). Saved as patch 83's other checkboxes (`srp_perf_readout on|off` in user.cfg).
- **The hud** (`hud.swf`, `PerfReadout`, under `gameInfo` in the stage layer, hidden with the
  interface by F9): the logic thread's `root.srp_perf_readout(fps, frame time in tenths of a ms,
  worst ms, render %, game %, GPU wait %, in Present %, limit[, video memory MiB, budget MiB])` once for each new
  second (each second still kept, up to 8, after a logic thread that stalled over a second: the drop's
  own second is not skipped), nothing (it hides and forgets its seconds) when the setting goes off. The
  movie keeps the last 60 seconds in three fixed vectors and draws the graph with the drawing API at
  each second only. A run of seconds (the setting on to off) has its own number, so a hud is never
  told by comparing a second's number with one of an earlier run. Texts `st_srp_hud_perf_*`, the setting's
  label `st_srp_perf_readout_option`, in every dictionary.
- **The log:** one readout in ten (every 10 s) goes to `srp_patches.log` as `perf readout: ...`, so a
  crash report or a sent log carries it too, and every drop at once as `perf drop: ...` with its
  numbers and limit. A drop: a second whose worst frame is at least twice the median worst frame of the
  last 60 seconds and 8 ms over it (at 300 FPS 3 ms against 7 ms is no drop), judged once 10 seconds
  are known.

## Cost

Off: each of the four hooks reads the setting's byte and returns (the render thread's new
`renderer.presented` and `renderer.frame_synced` entries are two more machine saves a frame). On: three
QueryPerformanceCounter a frame on the render thread; once a second a GetThreadTimes, one QueryVideoMemoryInfo, a sort of 60
numbers (the drop's median) and one hud call, which redraws the text and 60 bars.
Nothing walks the engine's statistics (r_show_detailed_statistics and patch 137's texture sum stay off).

## Limits

- **Not a GPU load %.** The readout says how long the game waited for the GPU, which is what limits
  its frame rate; a GPU busy with another program, or a laptop's GPU clocked down, shows as the same
  wait. The real percent (Task Manager's) is the PDH counters `\GPU Engine(pid_*_engtype_3D)\Utilization
  Percentage` or D3DKMTQueryStatistics, Windows-only, not under Wine, not built.
- Under DXVK the GPU's time and the vertical sync are both in Present ("GPU or vertical sync").
  DXVK's own limiter given by `DXVK_FRAME_RATE` (not the Settings' limit) reads as that wait too.
- The quality rows at a step of 28: the Settings window is one movie scaled as a whole, so the rows
  keep their places against each other at every interface scale; the harness ran it at 1280x720.

## Into the reports the game sends

Not built. The memory report (patch 126, `memory-report.md`) goes to the server at a match
connection's first world and at the match's end. The same readout, summed over the match (the
seconds by limit, the frame rate's median and its 1 % low, the worst frame, the video memory's peak)
would be a report kind of its own: a kind in `srp_validate::report` and its parse on the server (a
log line, as kind 5's system info), sent at the match's end with the memory report, and counted
whether the setting is on or not (the counting is cheap; the hud stays the setting's). The server
must ship with the exe (an old server refuses a kind it does not know).
