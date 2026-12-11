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
- **The render thread's share:** the second less its four waits (in Present, for the GPU, patch 255's
  limiter, `frame_limit::waited`, and for the logic thread's frame), by the clock. Not its CPU time: the
  GPU wait spins, yields and sleeps by turns and Present blocks, so CPU time less the waits under-reads
  (the review of #3211: "render 0-10 %" with 60 % blocked in Present) and CPU time alone over-reads.
  What the clock's share says is the time the render thread spent on the frame itself (and another
  program on its core).
- **The wait for the logic thread's frame** (patch 286; until then inside the render share, so a game
  limited by its simulation read as "render thread": `private/perf-live-20261209`):
  `one_way_render_channel::render_process_commands` (0x21340; engine_world::tick calls it with its wait
  argument 1, 0x13D78 and 0x13D8D) finds no command of the next frame in, then spins SwitchToThread and
  Sleep(0) 64 times and waits on the channel's event (16 ms at a time) until the logic thread pushes them
  (0x2135D..0x2139C). `render_channel.wait` (0x2135D, before its test of the wait argument) to
  `render_channel.waited` (0x213A1, the join after the wait) is that wait. Two QueryPerformanceCounter a
  wait on the render thread; nothing when the commands are in.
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
  (30 %), the game thread (85 %), the render thread's wait for the game thread (30 %) and the render
  thread (85 %), the one most over its threshold → GPU; for Present: under DXVK "GPU or vertical sync",
  with the game's vsync "vertical sync", else "a frame limit or vsync outside the game"; game thread
  (both of its rules); render thread; else none.
- **The game thread's frame and its rollbacks** (patch 286): the logic thread counts its match frames
  (`player_icons.update_start`) and each rollback its move takes (`world_core.rollback`, 0x2D2FE3 in
  game_world_core::move: the rollback point before the world's time and the target, the kept item about
  to be loaded at 0x2D2FF0, the load whose return is 0x2D2FF5; the every-frame restore's load is
  another call, 0x2D357A). A rollback's re-run ticks are the grid ticks the world had played after the
  kept item (`perf_readout::rerun_ticks`: (the world's time on the 50 ms grid less the item's) / 50); a
  load of the newest kept item (0 ticks) is the move's every-frame restore, not a rollback. Every mover
  passes there: game_world::tick's (0x1F7C37), on_idle's (0x27D08D) and the replay reader's (0x1EDF6A);
  patch 74's pacing (rollback-pacing.md), which hides the point from a move, makes that move none. The
  render thread takes both totals at each second's close, as it takes the logic thread's CPU time: the
  game thread's CPU ms a frame is the second's CPU time over its frames. A rollback costs one lock and a
  division on the logic thread.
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
  line (`srp_perf 2`, the match id, the maps_dict id (map, weather and mode), the exe's revision, the
  renderer, the resolution, preset and graphics settings (`aa`, `ao`, `shadows`, `textures`, `geometry`,
  `decorations`, each the options menu's word or `?`), the start), the columns' names, then a row a second of
  small numbers, tab-separated: fps, frame time in tenths of a ms, worst frame ms, render %, game %, GPU
  wait %, in Present %, video memory MiB (0 unknown), the limit's letter (C frame rate limit, M video
  memory, G GPU, D GPU or vsync (DXVK), V vsync, O a frame limit or vsync outside the game, T game thread,
  R render thread, N none) and `!` after it for a drop, then (version 2) the players present (the
  core's places in the match, bots too, as the game thread's frame that writes the row finds them; `?`
  unknown), the render thread's wait for the game thread %, the game thread's CPU time a frame in tenths
  of a ms (`?` with no game frame), the second's rollbacks and re-run ticks, its frames over 33 ms, and
  `J` for a second of the join (`-` played). Plain text, so the collect script's filter passes it and a
  player can read it; about 45 bytes a second (a 15-minute match about 40 KB); its times line up with
  `srp_patches.log`'s by the start in its header and its row number.
- **Kept:** 100 matches at most (2.5-3 MB on disk at 15 minutes each). Skhid-collect-logs.cmd takes them
  as it takes the run logs (`srp_perf<run>.log` in its pattern), into the ZIP it makes (.NET's ZipFile,
  Optimal, else Windows' tar), newest first under its 40 MB cap: the 100 kept are about 0.9 MB of the
  ZIP. Linux and macOS have no collect script (Skhid.sh and Skhid.command point at the crash ZIPs); there
  the files are in `game/logs` beside the logs.
- **The summary** (client report kind 6, `srp_validate::perf_report`, version 2): cumulative, told once
  a minute while the match's link is up (`game.tick`, a minute of the tick count after the recording's
  start or the last minute) and once more at the match's close, each moment its own carrier key (minute
  1 to 254, ended), so the server keeps the newest. 111 bytes, every field bounded and refused whole
  when any is not (`docs` in `perf_report.rs`; the table below). Version 1 (revisions 86 to 91) is
  refused: the server ships with the exe that sends version 2 and an older game cannot play on it (one
  supported client).
- **Why the summary never came from a match played to its end** (revisions 86 to 91; PROVEN in the
  exe): a carrier only queues a packet on the match link (match_client vtable +1Ch, 0x27A2A0: the
  queued byte +4 set, the packet in the pool's queue); the queue goes to the network thread at the
  frame's send (network_client::send_match_messages 0x27CBF0, vtable +20h at 0x27CF4A, 0x27A2C0:
  match_client::send_queued_packets 0x379760) or when close_current_match sends its own 0xE0 for
  reason 2 (the player's leave, 0x27A828..0x27A865). The match's result is the 0xEA of the local place:
  its handler calls close_current_match(3) (0x27C774), which goes straight to on_finish_match
  (0x27A80C), which disconnects the match link in the same call (0x1F96F0: its +40h's +24h is connected,
  +08h disconnect = match_client::disconnect 0x379230, a command to the network thread). No frame's send
  comes between: the report queued at the close hook was dropped with the link. `Connection::live`
  (`match_connection_state <= 2`) was never the cause: that word only ever holds 0, 1 or 2 (its writers
  0x219BC0, 0x21C07C, 0x27A348, 0x27A38D, 0x27B53D). Early leaves (reason 2) flushed it; a lost link
  (reasons 1, 5) dropped it too. The same held for every close-time report (patch 75's `ended` input
  report: 4 of 49 places present at a result live). Now packet_recovery's last close hook (order 11)
  hands the queue to the link (`Connection::flush`: vtable +20h with the game timer's ms, as reason 2
  does) before the close's own end of the match; the send and the disconnect reach the network thread
  as commands in that order. The minute summaries need no flush (the frame's send takes them) and keep
  a match whose close is lost (a crash, a lost link) to its last minute.
- **The join** (kept out of every played number): the seconds before the match's first world is in
  (`world_load.loaded`; a resync's later load starts no join) and the 10 after it
  (`perf_report::JOIN_TAIL_SECONDS`: the players' textures and the weapons' camo bake then; every short
  stint's worst frame measured live was there). A replay's world is in at its start: its first 10
  seconds. The join's seconds and worst frame are sent apart.

  | field | what | bounds |
  |---|---|---|
  | moment | the minute (1..254) or the close | refused: the loaded moment |
  | revision, renderer, preset, resolution, six settings | as version 1 | as version 1 |
  | join seconds, join worst ms | the join | seconds with the played <= 4 h; worst <= 60 s |
  | played seconds | the seconds after the join | 0 (nothing played yet: every field below 0) or 1..4 h |
  | fps median, 1 % low, worst frame, seconds by limit, drops | of the played seconds, as version 1 | as version 1 |
  | frames, frames over 33, 50, 100 ms | of the played seconds | ordered; <= 2000, 31, 20, 10 a second |
  | 5 x (seconds, fps median) | the played seconds by players present: 1-4, 5-8, 9-12, 13-16, 17-20 (the core's places, bots too; a second with none or unknown in none) | seconds sum <= played; median <= 2000, 0 with no second |
  | game thread CPU ms a frame, median and p90 | of the seconds with a game frame, tenths | p90 >= median, <= 1000 ms; FFFFh both: unknown |
  | render thread's wait for the game thread, mean (median) and p90 | % of each second | <= 100 |
  | rollbacks a second, mean and worst minute | tenths; minutes of played seconds, the last partial | <= 2000 a second (one a frame at the fps bound) |
  | re-run ticks a second, mean and worst minute | tenths | <= 3000 a second |
  | capped seconds by render-busy share, by GPU-wait share | 5 bins of 20 % each, over the frame limit's seconds (Settings, vsync, outside) | each sums to the capped seconds |

  The game clamps a value past its bound to the bound ("at least"), so a summary is never refused for
  it; the histograms (fps, game ms, waits) are exact below 128, 4 wide to 384 and 32 wide to 2432.
  No hardware: the PC stats report has it, joined by the account and match.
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
- **The server** keeps a connection's newest summary (the close over any minute, a later minute over
  an earlier one) and logs it once, when the connection's peer goes (its match over, its place taken
  again), as one line in `logs/perf.log` (target `perf`, `client_report::Kept`): `<name> (account
  <id>), match <id>, <ended|minute n>, revision <n>, <dx11|vulkan> <W>x<H>, preset <n>, aa <w> ao <w>
  shadows <w> textures <w> geometry <w> decorations <w>, join <s> s worst <ms> ms, played <s> s, fps
  median <n> low <n>, worst <ms> ms, limit cap <s> memory <s> gpu <s> game <s> render <s> none <s>,
  drops <n>, frames <n> over33 <n> over50 <n> over100 <n>, players 1-4 <s> s <fps> fps, ..., game frame
  ms median <x> p90 <x>, render waits for game mean <n>% p90 <n>%, rollbacks/s mean <x> worst minute
  <x>, re-run ticks/s mean <x> worst minute <x>, capped render <b>/<b>/<b>/<b>/<b> gpu ...`; a release's
  are its revision's lines. `release/perf-table <perf.log> [--compare OLD NEW] [--hits <hits.log>]`
  reads them into tables by revision, account and players present (the private copies stay where
  they are). Nothing in the db, nothing a player sees. A table and an admin page row would take a
  db table (account, match, revision, the numbers), its insert where the line is written, and a page
  that groups by revision: not built.
- **The game's log:** the close's summary's line too (`perf collect: match ...`, one line a players'
  bucket, `hit registration: ...`), told or not; a minute's summaries the link could not take (a
  replay's: it has no link and no close; a link gone) are logged the same way each minute, and a
  recording no close ended is logged at the match's end or its scene's (`game_world.finish`,
  `game_world.deactivate`). Untold summaries are logged with both carriers in hex (`perf collect:
  carrier ...`), which the server's parse reads as it would from the link.
- The exe and the server ship together (the server refuses version 1 and an older server kind 8);
  the launcher in the same ZIP.

## Hit registration (patch 286, client report kind 8)

For the coming "confirmed view" trial (private trial design, W5): per match and player, as the
player's game saw it, sent as the performance summary is (the same opt-in, a minute and the close,
`srp_validate::hit_report`, `hit_registration.rs`), logged by the server as one line a connection in
`logs/hits.log` (target `hits`): `<name> (account <id>), match <id>, <moment>, shots <n>, markers <n>,
confirmed <n>, markers without a confirmed hit <n>, confirmed without a marker <n>, markers unsettled
<n>, kills <n>, deaths <n>, both died <n>, trial none` (version 2 of the report; version 1, revisions
91 and 92, had no kills).

- **Shots:** the player's bullets `emit_bullet` makes (`bullet.emitted`, 0x3228A8, the bullet's
  shooter +8's place), one a fire time (+5Ch as the constructor wrote it): a shotgun's pellets are one
  shot; a re-simulated tick emits the same shot again at the same time. The player is the network
  client's local player (in a replay the watched one), as each frame's move finds it.
- **A hit:** a bullet's hit into its shooter's collector (`damage_collector.hit`, patch 167's site:
  player::generate_hit_event), by victim and time; made again by a re-simulation, the same.
- **Markers shown:** patch 167's draw of the changed collector (`damage_collector.draw`) when it did not
  keep it quiet (a hit through a wall) and the collector has a victim: the game's
  `root.crosshair_enemy_hit` call (the movie's own "Kill marker only" or "Hidden" are the player's
  choice and not counted apart). A marker shows the hits of its victim and time.
- **Hits confirmed:** the world's hit events (type 2, made by hit_impl at 0x2DA06A with skip horizon
  1) of the player on another, as the hud's walker hands them sealed (`hud.world_event_hit`, 0x23B615 in
  on_world_event, its sealed argument): in the world past the event horizon (500 ms), the one the
  server hashes and no late input can change. The walker hands a type-2 event every frame while
  unsealed and once sealed (the hud's last time moves to a sealed event's).
- **Settling:** a marker settles once the world is sealed past its time: each frame's
  `game_world.after_move` settles against the sealed time the frame before had (the walker runs after
  the move, 0x1F7FCF), so its hits were handed if they were sealed. Confirmed when one of its hits was;
  else a marker with no confirmed hit (a hit a late input took back: what the trial's rewind changes).
  A sealed hit no marker showed is a confirmed hit with no marker (a hit first made by a re-simulation,
  one through a wall). Markers not settled at the report's moment are told as such.
- **Kills, deaths, both died:** the world's kill events (type 0, generate_killed_event 0x2DA3A8) of the
  player on another and of another on the player, as the hud's walker hands them (`kill_feed.line`,
  on_player_killed's start: a kill event comes only sealed), before patch 281's handler of the site. A
  death within 100 ms of the player's own kill of his killer, either first, is "both died": the trades,
  which matches that play the confirmed-view trial are compared with the others on. A kill with no
  killer (a zone) or of oneself is neither.
- **The trial block:** a tag and a length (a byte: up to 255 bytes) after the counts. Tag 0 (none, no
  bytes) in every match that does not play the confirmed-view trial. Tag 1 in a match that plays it:
  exe patch 324's counters (`srp_validate::hit_report::confirmed`, 254 bytes; what they are:
  `confirmed-view-trial.md`, "What the trial counts"), the line then ends `trial confirmed-view, seconds
  by age ..., shown jump ..., ...` (`client_report.rs`, `trial_words`). A block its parse refuses (a
  count over its most, counts that disagree) refuses the whole report. `release/perf-table <perf.log>
  --hits <hits.log>` reads the lines into tables.
- **Limits:** a recent window (64 shots, 64 hits, 32 markers, 8 kills and 8 deaths kept): a marker pushed out unsettled is
  settled by what it had; bots' hits count when the player is the shooter; another player's hit on the
  player is not counted (his own game counts it). Not played; the replay run showed it counting
  (private notes).
