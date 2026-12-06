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

## Collected (exe patch 286, launcher patch 18)

The owner, 2026-12-05: "would be cool if the launcher had measure performance tick or setting which
users could tick to collect their perf data"; "be sure collect logs scripts take those measurements too
and that they are compacted".

- **The switch:** the launcher's settings gear, back at its own place in the top bar (right of the
  window's title, left of minimize), opens a menu of one row, "Measure performance (sent to the
  server)" (the launcher's five languages), ticked while user.cfg says `srp_perf_collect on`; a pick
  writes the line the other way. Off by default. Ticking it is the player's consent to send the summary:
  the row says so. The game reads the line as patch 83's other settings (it is one of them; no row in the
  game's Settings). Separate from the readout: ticked with the readout off, nothing is drawn.
  The gear and not a third box: the bottom panel holds two rows (Allow torrent, Relay); a third would end
  under the panel. The launcher is the original one, patched; its Rust rewrite is not done.
- **Measured:** patch 285's seconds (measured while either switch is on), whole matches.
- **The file** (`game\logs\srp_perf.<the match's start>.log`, a file a match, made at the match's
  options read; the oldest of the kind deleted past 100 files or 500 MiB, as the run logs): a header
  line (`srp_perf 1`, the match id, the maps_dict id (map, weather and mode), the exe's revision, the
  renderer, the resolution, preset and graphics settings (`aa`, `ao`, `shadows`, `textures`, `geometry`,
  `decorations`, each the options menu's word or `?`), the start), the columns' names, then a row a second of
  small numbers, tab-separated: fps, frame time in tenths of a ms, worst frame ms, render %, game %, GPU
  wait %, in Present %, video memory MiB (0 unknown), the limit's letter (C frame rate limit, M video
  memory, G GPU, D GPU or vsync (DXVK), V vsync, O a frame limit or vsync outside the game, T game thread,
  R render thread, N none) and `!` after it for a drop. Plain text, so the collect script's filter
  passes it and a player can read it; about 29 bytes a second (a 15-minute match about 26 KB, about 9 KB in
  the ZIP, measured on a made-up match of varied rows); its times line up with `srp_patches.log`'s by the start in its
  header and its row number.
- **Kept:** 100 matches at most (2.5-3 MB on disk at 15 minutes each). Skhid-collect-logs.cmd takes them
  as it takes the run logs (`srp_perf<run>.log` in its pattern), into the ZIP it makes (.NET's ZipFile,
  Optimal, else Windows' tar), newest first under its 40 MB cap: the 100 kept are about 0.9 MB of the
  ZIP. Linux and macOS have no collect script (Skhid.sh and Skhid.command point at the crash ZIPs); there
  the files are in `game/logs` beside the logs.
- **The summary** (client report kind 6, `srp_validate::perf_report`, sent once at the match's close
  while the link is up, after the other reports): 36 bytes, every field bounded and refused whole when
  any is not: format version (1), the exe's revision, renderer (DirectX 11 or Vulkan), preset (0..10 or
  unknown), seconds (1..4 h), fps median and 1 % low (the second at the 1st percentile, low <= median <=
  2000), worst frame (<= 60 s), seconds by limit (frame limit (the Settings', vsync, outside), video
  memory, GPU (and DXVK's Present), CPU game, CPU render, none; adding up to the seconds), drops (<= the
  seconds), resolution (320..16384 a side, or unknown), then six graphics settings of a byte each (FFh
  unknown, another value outside its set refused): anti-aliasing (off, FXAA, 2xTAA: 0..2), ambient
  occlusion (off, SSAO, HBAO, SSDO: 0..3), shadows (low..ultra: 0..3), textures (low..high: 0..2),
  geometry (medium, high: 0..1), decorations (the grass; low..high: 0..2). No hardware: the PC stats
  report has it, joined by the account and match.
- **Where the settings come from:** the render options (`[0x2260498]`), as the game runs with them, read
  once at the match's options read: menu Apply, the console and user.cfg all write the same
  render_cc_u32 (`register_console_commands` 0x3CD870). Each value is the options menu's index (the
  list options' initialize, 0x261130, takes the cvar's low byte as the index): `r_antialiasing_method`
  +F0h (stage_postprocess::execute 0x1B22F1: 1 FXAA, 2 TAA), `r_ambient_occlusion_quality` +ECh,
  `r_shadow_quality` +9Ch, `r_texture_quality` +C8h, `r_geometry_quality` +D4h, `r_decorations_quality`
  +F4h; the preset `r_graphics_quality` +F8h and the resolution `r_resolution_x` +FCh, `_y` +100h. The
  menu's lists (0x262864..0x262BF0): their labels and counts give each set. The console takes 0..100 for
  most of them; a value the menu does not set is reported unknown. The other menu settings that could
  explain a limit, each a byte read the same way and not sent: lighting (+D8h, SSR from 2), shading
  (+E8h), post-process (+DCh), particles (+E0h), motion blur (+E4h), anisotropic filtering (+CCh). 0.26g
  has no render scale and no view distance setting (geometry and decorations are its distance details;
  the grass's two LOD distances are floats).
- **The server** logs one line a summary in `logs/perf.log` (target `perf`): `<name> (account <id>),
  match <id>, revision <n>, <dx11|vulkan> <W>x<H>, preset <n>, aa <w> ao <w> shadows <w> textures <w>
  geometry <w> decorations <w>, <s> s, fps median <n> low <n>, worst <ms>
  ms, limit cap <s> memory <s> gpu <s> game <s> render <s> none <s>, drops <n>`; a release's are its
  revision's lines. Nothing in the db, nothing a player sees. A table and an admin page row would take a
  db table (account, match, revision, the numbers), its insert where the line is written, and a page
  that groups by revision: not built.
- **The game's log:** the summary's line too (`perf collect: match ...`), told or not.
- The exe and the server ship together (an old server refuses kind 6's carrier as unknown); the launcher
  in the same ZIP.

## Sent: the record (client report kind 7)

The owner, 2026-12-05: "send the whole per-second record of each measured match to the server too, not
only the summary, so we can see when in a match drops happened and what limited each second".

- **The path:** the client reports' E0 carrier (`srp_validate::report`), as the memory report sends
  its parts at the match's end: a new kind, 7 (`srp_validate::perf_record`), in parts. Chosen because
  it is the one way the game already sends the server something of its own, with the server's own
  names for who sent it (the connection's account and match), resent until acked, deduplicated by
  part. The other paths: the crash reporter uploads nothing (the player sends the ZIP on Discord), and
  the executable upload is a request-driven transfer during the match. An HTTPS upload from the game
  would be new code (WinHTTP in the arena, a web endpoint, an account token) for the same bytes.
- **When:** at the match's close (`match_recovery.close`, after the summary), only when the summary
  went (the same consent: the launcher's tick; the same link). The match's simulation is over then;
  the cost is encoding the rows and up to 134 packet sends, all at once or none (the pool must have
  room for them and the 16 it keeps free: `Connection::tell`). Nothing waits for a later moment.
- **The seconds** are kept for it beside the file: 14 bytes a second in 64 KiB of pages of their own
  (VirtualAlloc, `memory_profile::reserve`), taken at the options read, given back with the
  recording; none to be had: no record, the summary still goes.
- **The format** (`perf_record.rs`): part 0 has a 16-byte head (version 1, revision, renderer, preset,
  resolution, the six settings, the seconds), then each part a row count and rows of 13 bytes: fps
  (2000 or more sent as 2000), frame time in tenths of a ms (6.5 s or more as 65535), worst frame ms
  (a minute or more as 60000), render, game, GPU wait and in-Present % (0..100), video memory MiB (0
  unknown), the limit (0..8) and 80h for a drop. Part 0 holds 34 seconds, the others 35, every one but
  the last full, so the seconds give the parts. At most 4680 seconds (78 minutes: a longer match's
  record is its first 78 minutes) in 134 carriers: 60 856 bytes of head and rows, 64 KB on the wire.
  A 15-minute match is 26 carriers, about 12 KB.
- **The server** (`match-server` `perf_records.rs`): each part is parsed as it comes, every field in
  its bound and the part's row count its place's (a value outside refuses the carrier); the parts are
  assembled per connection; the whole record is refused when the parts disagree on their count, the
  rows are not the head's seconds, or the seconds are more than the match has run plus 60 s. It is
  stored as text, the game file's columns: `<SRP_PERF_RECORD_DIR>/<YYYY-MM-DD>/match<id>_account<n>.tsv`
  (default `<SRP_LOG_DIR>/perf-records`: on the live host in its data volume beside perf.log; `off`
  for none), every name the server's own; a file at most 190 KB
  (41 bytes a row at most), never overwritten; an account at most 2 MB a day; the folder the last 30
  days (`SRP_PERF_RECORD_DAYS`) and 1000 MB (`SRP_PERF_RECORD_MAX_MB`) at most, the oldest day folder
  deleted first (never today's: then the record is not stored). One line in `logs/perf.log` for each:
  `<name> (account <id>), match <id>: performance record of <s> s, <n> drops, stored as <path>`, or
  `refused: <why>`, or `not stored: <why>`. Nothing in the db.
- **Old and new:** an old game never sends kind 7: the new server works with it as before. An old
  server cannot parse kind 7: alone in its datagram the carrier is a chunk whose offset is past its total
  to it, logged at debug and ignored; joined with other messages its transport cannot find its length
  (`udp-transport` `carrier_len`) and misreads the datagram. So the exe and the server ship together,
  as kind 6 did.
- **Not done:** played (no local match was run with it); the burst of carriers at the close has not
  been watched on a real link (the memory report's few parts go the same way).
