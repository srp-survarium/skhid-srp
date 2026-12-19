# Frame warp: turning at the display's rate, shots from the shown view

Issue #3864. This note is the feature's specification: the rules, the pieces and what each
piece promises the others. Each piece's own facts (addresses, measurements) go in its section as it
is built; a status line per piece says implemented, tested, played, released.

## Goal

- The game draws frames at its own rate. A thread that only shows pictures runs at the display's
  rate: each picture is the last finished frame turned to the newest mouse reading, with the gun,
  hands and HUD laid over unturned.
- Every player gains, at any frame rate: the mouse reading on screen is about a millisecond old
  (plus the display's own delay) in place of one to three frames, also with a frame limit or
  vsync on, where the reading is oldest today.
- A player whose frame rate is under the display's (30 frames a second, or 100 on a 240 Hz
  display) turns as smoothly as the display allows; a player whose frame rate jumps keeps an even
  cadence of turning.
- A click shoots where the picture on screen at the click showed.

## Rules

- **Drawn is hit.** The shown view is never a prediction of the simulated view: the simulation is
  made to take exactly the turn that was shown at the click. No generated frames, no movement warp,
  no predicted camera.
- **Off is untouched.** Everything is behind one switch, `SKHID_FRAME_WARP=on` in the game's
  environment, read once at start. Off (the default): no hook of this feature is installed, the
  mouse is read as patch 271 reads it, nothing is logged. The switch is the owner's handle while it
  is being tested; before a release it becomes a Settings option or is removed.
- **Input timing is gameplay.** Any change of when a mouse move or a click reaches the simulation
  or the screen is named in the piece's section with its size.
- **Nothing a match computes changes.** Clicks and turns stay the same input messages, read and
  voted as today. No `simulation_changes.tsv` row, no world format change. A piece that cannot
  hold this stops and says so.
- **Only first person.** The warp runs in handler mode 0 with a live player and no cursor on
  screen; in every other view (dead, spectator, replay, third person, warmup orbit, lobby, menus)
  pictures are shown unturned.
- Rust as AGENTS.md says: states as enums, raw memory and Windows calls only in `vostok`, logic
  modules `#![forbid(unsafe_code)]`.

## Pieces

Patch numbers are reserved here for this branch only; a clash with main is renumbered at the merge.

| Piece | Patch | Module | Depends on |
|---|---|---|---|
| Mouse stream | 419 | `mouse_stream.rs`, `vostok/mouse_stream.rs` | - |
| Turn and picture maths | - | `frame_warp/look.rs`, `frame_warp/homography.rs` | - |
| Warp shader | - | `shaders/sm_4_0/present.ps` (pack `render-scale`) | - |
| Turn at the present stage | 420 | `frame_warp.rs`, `vostok/frame_warp.rs` | stream, maths, shader |
| Show thread | 420 | `frame_warp/show.rs`, `vostok/frame_show.rs`, `vostok/context.rs` (our device context) | turn at present |
| Click split | 421 | `frame_warp/split.rs` | stream, show records |
| Measure | 422 | `frame_warp_stats.rs`, `frame_warp_stats/measure.rs`, `vostok/frame_warp_stats.rs` | - |
| Margin, effects, markers | 420 | - | show thread |
| Gun layer | 420 | - | show thread |

### Mouse stream (patch 419)

- A thread of its own owns the raw-input window (patch 271's registration moves to it while the
  switch is on) and blocks in the message wait. Each `WM_INPUT` becomes events appended in arrival
  order, each stamped with the performance counter: a move (counts x, y), a wheel step, a button
  edge (which, down or up).
- Every event has a sequence number (`Seq`, a `u64` newtype counting from the stream's start).
  The stream keeps running totals of x and y counts, so "the turn between two sequence numbers" is
  a subtraction.
- Readers (any thread): the newest sequence number with its totals; the events between two
  sequence numbers, in order; whether a range has been overwritten (the ring is finite: a reader
  that fell behind is told, and treats the lost range as one summed move with no clicks).
- The logic thread's poll (patch 271's `on_poll`) reads the stream instead of its own inbox: the
  state it hands the game is what patch 271 hands today (summed move, wheel, held buttons), so the
  rest of the game is unchanged. A press and release inside one poll is no longer lost: the poll
  reports the press, the next poll the release.
- While the switch is on the logic thread owns no window, as in the stock game. Revisions 85 and
  86 broke Shift and Caps Lock by leaving a window's queue unread on that thread
  (raw-mouse.md); with no window there the rule does not apply, but that is inferred, not shown:
  it needs a run on Windows.
- Everything else patch 271 does (the pin and confine, mouse alone, focus loss, level changes,
  its log lines) keeps working with the window on the other thread.

### Turn and picture maths

- `look.rs`: the turn a run of counts makes, exactly as `on_mouse_move` (0x240200) computes it
  with patch 112: the sensitivity and fov factor, the pitch factor of each patch 112 mode, the
  invert, the half-float conversion with the game's rounding (0xF65A0), the pitch limit. One pure
  function from (counts, the factors read at a poll) to the two half-floats an input carries, and
  one from (look, halves) to the next look. The poll's handler and the warp both call it: one
  source of the number.
- `homography.rs`: from the frame's projection (symmetric; vertical angle, aspect), the frame's
  look and a shown look, the 3x3 matrix that maps an output pixel to the frame's pixel. Yaw turns
  about the world's up, pitch about the view's right. The pitch the game draws goes through the
  head's clip, so a turned picture can differ from the simulated view: the measure piece reports
  that difference; this module states its assumption in one place.

### Warp shader

- `present.ps` gains: the matrix, a switch value (identity means today's output, bit for bit), the
  frame's depth as a second texture.
- A pixel whose depth is in the first person's slice (0 to 0.12 of the range, `foreground_begin`
  0x13E010) is kept where it is. Other pixels are fetched through the matrix. A fetch that lands
  on a first-person pixel, or outside the frame, takes the nearest world pixel further along the
  turn (a short walk, bounded).
- The render-scale resampling keeps working with the warp.

### Turn at the present stage (patch 420)

- The logic thread sends with each frame's draw command what the frame was drawn from: the stream
  sequence number its poll read up to, the look, the factors `look.rs` needs, the projection's
  vertical angle and aspect, and whether the view may be turned (the "only first person" rule).
- The render thread, at the screen image's draw (0x1BD320, after its pass is applied), reads the
  stream's newest totals, computes the shown look with `look.rs`, sets the matrix and binds the
  depth. It records for the picture: the frame's sequence number, the sequence number used, the
  shown look as halves, and after Present returns, the stream's sequence number then.
- This alone removes the frame's own age from turning (one picture per frame).

### Show thread (patch 420, later stage)

- The finished frame is kept as layers the game no longer writes: the world (with the mask), the
  HUD drawn into its own layer.
- The game is given a device context of our own in place of Direct3D's (the pointer the engine
  keeps at device +180h, and the one handed to Scaleform): every call the game makes passes
  through it to the real context. So the current state is known exactly at every call (no
  reading back, nothing to put back by guesswork), and no second thread touches Direct3D: no
  lock.
- Step one: the calls are passed on as they come, on the render thread, and at each one the
  context asks whether a picture is due. A due picture is drawn there and then: newest totals,
  matrix, world, HUD, Present, record; then the state the game had is set again from what the
  context knows. The render thread's own waits (for the logic's commands, the GPU sync, the
  frame limit) wake for a due picture.
- Step two, if step one's pictures come late while the render thread works without calling
  Direct3D: the context records the frame's calls and a device thread plays them and shows the
  pictures between them, as retail 0.69d splits its render in two threads. That also takes the
  driver's time off the render thread.
- The game's own Present is replaced by publishing the layers.

### Click split (patch 421, later stage)

- For a press found in the stream: the picture shown at the click is the last record whose
  Present had returned before the press's sequence number. The input made for the frame is cut:
  a turn up to that picture's shown look, stamped one millisecond before the press; the press,
  stamped at its own time; the rest of the turn after it.
- The first bullet of a press reads the eye of the step boundary before the press's input
  (weapon_fire.md; to be proven by a run before this piece is built), which is why the turn goes
  in an input of its own just before.

### Measure (patch 422)

Status: implemented (the exe builds and links; the statistics' unit tests pass: `cargo test -p
patches frame_warp_stats`). Not tested in the game, not played, not released.

How old the mouse reading is when its frame reaches the screen, measured in this game for the first
time. A diagnostic, never players': only measures.

**The switch.** `SKHID_FRAME_WARP_STATS=1` in the game's environment, read once at the process's start
(`memory.arenas_ready`, order 6: only the main thread runs the game's code then). Any other value, or
none: its three sites keep the game's bytes (installed on demand, as patch 292's), its member of the
Present's chain is gated off (that chain's entry is there for patches 83 to 285 anyway; it skips this
member on one byte), nothing is logged. With it, nothing about the game's timing or input changes:
each stamp is a QueryPerformanceCounter and one short lock (the measure's own; the poll's is taken
while the game holds the mouse's spin lock, for well under a microsecond), and every 1000 frames the
render thread sums 4 histograms of 2048 bins and writes one line. Nothing a match computes changes.

**Running it.**

- Windows, in a `cmd` in the game's folder: `set SKHID_FRAME_WARP_STATS=1`, then `Skhid.bat` in the
  same window.
- Linux: `SKHID_FRAME_WARP_STATS=1 ./Skhid.sh launcher` (Wine passes the variable to the game). Local
  clients: `run.py` passes its own environment on, so `SKHID_FRAME_WARP_STATS=1 nix shell
  nixpkgs#python3 -c python3 srp-026g/scripts/local-clients/run.py ...`.
- The run's `game\logs\srp_patches.<date>.log` says `frame warp stats: on (SKHID_FRAME_WARP_STATS=1)`
  first (or `nothing measured:` and why: its sites refused), then a line every 1000 frames, in the
  lobby and in matches alike.

**What is stamped.** The performance counter at four places:

| Stamp | Site | Thread | The instant |
|---|---|---|---|
| poll | `mouse.polled` 0x3B96E9 | logic | mouse::execute with the state read and copied into the mouse (0x3B9610 returned), before its lock's release: after patch 271's read of the raw input (`mouse.poll`) and patches 202's and 316's handlers (`mouse.read`, orders 0 and 1). Reached only by a poll that read (DirectInput's GetDeviceState, its retry after an Acquire, or patch 271's read). Also the buttons: the mouse's +10h (held now, a bit each) against +20h (the poll before's, copied aside at the poll's start) |
| Present called | `render_output.present` 0x3CF8FF, order 6 | render | the last of that chain, after patch 255's frame-limit wait (order 4), patch 152's screenshot (3) and patch 285's stamp (5); then only `mov esi,[esi+0CCh]` and the swap chain's Present (or, borderless, patch 275's flip Present at 0x3CF905). Every Present of the game's swap chain, the loading screen's too |
| Present returned | `renderer.present_ok` 0x13DD52 | render | renderer::render after its res_render_output::present returned anything but DXGI_ERROR_DEVICE_REMOVED; after patch 285's `renderer.presented` (0x13DD4B) |
| GPU waited | `renderer.gpu_waited` 0x13DE24 | render | renderer::render with r_gpu_sync (1 by default) right after event_query::wait returned: the query ended after the frame before's Present is done, so the GPU has done that frame. Not reached with r_gpu_sync 0 |

**The pairing** is pace.rs's (patch 349): the frame the logic ticks as n is the one the render ends as
n. The poll runs inside game::tick, before logic_tick adds one to the engine world's frames ticked
(+2ECh, 0x1A104), so a poll is for frame ticked + 1. The render runs a frame's commands in order, its
draw (renderer::render, its Present) before end_frame_logic counts the frame ended (0x1F1B3), so a
Present is for the frame after the render's last ended one, which patch 349 records at
`render.frame_ended` (`low_latency::last_ended`). The logic is at most two frames past the render's
count, so the polls wait in four slots by their number; a Present takes its frame's poll and checks
its number. A frame counts when renderer::render's Present returned (a loading screen's Present,
called elsewhere, is replaced by the next one called before any returned).

**The line**, every 1000 frames, in microseconds (median and 99th percentile: the upper edge of their
0.1 ms bin, at most the worst):

```
frame warp stats: 1000 frames; poll to Present called <mean> us (median <m>, p99 <p>, worst <w>),
to Present returned <...>, to the GPU done (at most; <n> frames) <...>; a picture up <...>;
clicks <n>, poll to Present called <mean> us (worst <w>); frames with no poll <n>
```

(one line in the log; wrapped here. `none` for a number with nothing measured, `no click` for no
click.)

- **poll to Present called:** from the poll's stamp to its frame's Present called. It holds the rest
  of the logic's tick after the poll, the logic's wait for the render (the lead of one frame: the tick
  may end a whole render frame before the render takes its commands; patch 349's setting or
  `SKHID_LOGIC_JUST_IN_TIME` shorten it), the render's wait for the commands, its draw, and patch 255's
  frame-limit wait.
- **poll to Present returned:** the same and the time in Present: the vertical sync, a full queue
  (on native DirectX 11 Present blocks once 3 frames are queued), DXVK's frame latency of 1 (it waits
  for the frame before on the GPU), a driver's or an overlay's limiter.
- **poll to the GPU done (at most):** from the poll to the next frame's GPU wait returning
  (renderer::render waits after its own Present for the query it ended after the frame before's):
  the GPU had drawn the frame, its Present's work included, by then, or earlier when the wait found
  the query done.
  Counted only with r_gpu_sync on, and only for a frame followed by renderer::render's next Present.
  The sync's join (`renderer.frame_synced`, 0x13DE5F) is not a stamp: after a frame's own Present
  it ends the wait for the frame before's GPU work, so it says nothing of this frame's.
- **a picture up:** from a Present called to the next renderer::render Present called: how long that
  picture stays the newest one handed to the display, so how long a mouse move drawn in it is on
  screen (shifted by the queue). A gap of a second or more (a load, the game put away) is left out.
  Its mean is the frame time.
- **clicks:** a poll at which a button went down (held now, up at the poll before: the game's own two
  states of them), from that poll to its frame's Present called. A press and release between two polls
  is not seen (as the game does not see it).
- **frames with no poll:** frames presented whose tick polled no mouse (a tick without game::tick, an
  inactive input world).

**What none of them include:**

- The age of the movement inside a poll: a poll hands the sum of the moves since the poll before
  (patch 271's raw input, or DirectInput's state), so its oldest count is up to one more frame older;
  the mouse's own report interval (1 ms at 1000 Hz).
- On native DirectX 11, the frames queued ahead of this one after its Present returned (DXGI's maximum
  frame latency, 3: a Present that returns at once leaves its frame behind up to two others), but for
  what the GPU number sees of it.
- The GPU after the last stamp it is seen by (without r_gpu_sync: all of it), the composition
  (DWM in a window), the wait for the vertical blank, the scan-out and the display's own processing.
- With the warp on (not built), the age of the reading each picture used: patch 420's records.

## What a player gets, and does not

- Turning is as smooth as the display. Walking, other players, animations, recoil kicks and the
  zoom still step at the game's frame rate.
- Beside the gun, a turn uncovers world that was never drawn: stretched until the gun layer.
- At the screen's edges, the same: stretched until the margin.
- The target on screen is as old as today at that frame rate; the shot's direction is exact.
- Muzzle flash, recoil and the hit marker arrive at the game's frame rate.
- Automatic fire: shots after the first carry the mouse movement of up to one step.

## Status

- Measure (patch 422): implemented on `feat/frame-warp-measure`; builds and links, unit-tested; not
  run in the game.
- Everything else: nothing built yet.
