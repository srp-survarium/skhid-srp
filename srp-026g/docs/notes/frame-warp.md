# Frame warp: turning at the display's rate, shots from the shown view

Issue #3864. This note is the feature's specification: the rules, the pieces and what each
piece promises the others. Each piece's own facts (addresses, measurements) go in its section as it
is built; a status line per piece says implemented, tested, played, released.

## Goal

- The game draws frames at its own rate. A thread that only shows pictures runs at the display's
  rate: each picture is the last finished frame turned to the newest mouse reading, with the gun,
  hands and HUD laid over unturned.
- A player at 30 frames a second turns as smoothly as the display allows; a player whose frame
  rate jumps keeps an even cadence of turning.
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
| Measure | 422 | `frame_warp_stats.rs` | - |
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

- With `SKHID_FRAME_WARP_STATS=1` (alone it changes nothing): per thousand frames, in
  `srp_patches.log`, the time from the mouse poll to the Present of the frame that used it
  (mean, worst), and with the warp on the age of the mouse reading each picture used.

## What a player gets, and does not

- Turning is as smooth as the display. Walking, other players, animations, recoil kicks and the
  zoom still step at the game's frame rate.
- Beside the gun, a turn uncovers world that was never drawn: stretched until the gun layer.
- At the screen's edges, the same: stretched until the margin.
- The target on screen is as old as today at that frame rate; the shot's direction is exact.
- Muzzle flash, recoil and the hit marker arrive at the game's frame rate.
- Automatic fire: shots after the first carry the mouse movement of up to one step.

## Status

Nothing built yet.
