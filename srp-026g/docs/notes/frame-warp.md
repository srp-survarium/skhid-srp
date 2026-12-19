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
| Show thread | 420 | `frame_warp/show.rs`, `vostok/frame_show.rs` | turn at present |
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
- A thread presents at the display's rate on the game's device (the immediate context under
  `ID3D10Multithread` protection, its state saved and put back around each picture): newest
  totals, matrix, world, HUD, Present, record.
- The game's own Present is replaced by publishing the layers.

### Click split (patch 421, later stage)

- For a press found in the stream: the picture shown at the click is the last record whose
  Present had returned before the press's sequence number. The input made for the frame is cut:
  a turn up to that picture's shown look, stamped one millisecond before the press; the press,
  stamped at its own time; the rest of the turn after it.
- **Why** (proven on 1,606 recorded matches, `weapon_fire.md` "Which eye a shot reads"): a
  bullet reads the eye of the step boundary before its millisecond. The press's own turn is not
  in it (a player's press: slope -0.06 ± 0.03 where +1 would be in it); the turn of an input
  before it is, a frame 1 to 9 ms before the press too (-0.08 ± 0.01 where -1 would be out).
  Today the press frame's whole turn rides in the press: the first bullet misses the turn of the
  frame it was clicked in.
- **The recipe** (run: `check_click_split_026g.py`, `tools/check click-split`: the game's
  `change_input` 0x1FAB50, `snap_inputs` 0x2D2E10 and `synchronize` 0x27E6D0 in the original and
  the build, four stack alignments, every message sent replayed into a second world core as the
  relay handler 0x27C280 takes it):
  1. The press's time P is the click's millisecond, but never on the 50 ms grid: there a press
     is not precise and merges with the turn piece a millisecond before into one node, the shown
     turn back in the press (run: so); on the grid, P + 1. With a turn piece, P - 1 is after the
     frame before's own input (a piece at the time of an own node makes two nodes at one time,
     one of them sent): P is at least that input's time + 2. Every piece's time is in (the frame
     before, the frame].
  2. In time order: the turn up to the shown look at P - 1 (none when it is zero); the press at P
     with the frame's keys and no turn; the rest of the frame's turn at the frame's time with the
     frame's keys. Their halves come from the stream's running totals through `look.rs`, so the
     pieces add up to the frame's turn as the stream has it.
  3. Each piece through `change_local_input` 0x1EEDE0 (`change_input`, from network 0) and, after
     each piece before the frame's time, `snap_inputs` 0x2D2E10 at the piece's time (ESI the core,
     EDI the time), as a frame of its own at that time would; the frame's own `move` snaps at its
     time. Made one after another without those snaps, three of the run's cases lose a node: the
     frame before's input still waiting in the tick before (the press flags the turn piece
     precise, which clears the waiting mark core+18FCCh, so the older node is never snapped onto
     its tick and never sent), and the rest of the turn behind a precise press while an older node
     waits (the snap moves the older one and stops at the press, whose tick is ahead; a precise
     node marks nothing after it). The local world plays a node nobody else has: a desync.
  4. A piece at or before the last world loaded from the network (core+18FD4h) is refused by
     `change_input` (6, no node, nothing sent: run), and the game makes no own input while the
     frame's time is under the network client's +18h (one past its newest own input's event, set
     by 0xE5; `game_world::tick` 0x1F78B5). A turn piece not over both is not made, its turn goes
     into the press; a press not over both is made at the frame's time with the whole turn, as
     today (refused, the FIRE would be lost).
  5. The pieces replace the game's one call at 0x1F7923; `input_changed` 0x1F64C0 still decides
     whether the frame makes an input at all, and the last-sent fields +340h/+344h are written
     after as today (0x1F793E, 0x1F7944: the frame's turn and keys).
  6. What goes out, run: the turn piece as 0xDD at P - 1 (the press makes the node before it in
     its tick precise; 0xDC when P - 1 is on the grid), the press as 0xDD, the rest as 0xDC on its
     next grid tick. The other world core holds the local node list node for node in every case
     the recipe allows; nothing a match computes is made differently from inputs a fast enough
     frame rate makes today.
  - Input timing: the press is stamped at the click's millisecond (P, today the frame's time, up
    to a frame later), the turn piece one before it; the rest of the turn lands on its grid tick as
    any off-grid turn does today.
- **What the bullet then has**: the yaw of the picture shown at the click. Its origin and the
  bone's sway are those of the step at P - 1, not of the picture's frame (the picture is the frame
  before, turned): up to a frame of walking and sway apart. Not measured: only a game run (the
  measure piece) can compare the bullet's matrix with the picture's.
- **The cost** (from the code, no run). Per press the cut makes at most one node more than today:
  the turn piece when no node of the frame before is in the press's tick (otherwise it merges into
  it); the rest is the tick's own node. Today a press makes 1 or 2 nodes beyond its tick's one
  (the press, and the node before it kept precise), a release the same: 2 to 4 a click; cut, 3 to
  5. Against the limits:
  - The server (game.rs `ring_fill`): while a resynced game's world is on its way, the most
    relayed inputs any one player has after its snapshot S. At 26 by the match clock
    (`INPUT_RING_SAFE`) the world is done again from a fresh snapshot; an acked one at more than
    27 by the clock less two ways (`INPUT_RING`); three times at most (`SLOW_LOADS_REDONE`), then
    taken. The world is 500 to 1,000 ms old when it arrives (`RESYNC_WORLD_MIN_AGE_MS`,
    `RESYNC_WORLD_MAX_AGE_MS`), loaded by S + 1,200 (`RESYNC_LOAD_BY_MS`). In that second a player
    who moves the mouse makes 20 grid nodes, which leaves 6: today 2 to 3 clicks in that second
    set it off (2 to 4 nodes each), cut 2 (3 to 5 each). So the cut moves this limit by under a
    click: two clicks a second already redo a resync's world today, and only while some game
    resyncs. Nothing is refused for it.
  - That limit is the stock game's ring of 27. Since patch 318 (revision 91) a game keeps 128
    nodes a place and 512 input events: in the 1.2 s of a load, 24 grid nodes leave 104 a place
    (about 20 clicks cut, 17 a second), and 512 events less 24 grid times leave about 120 clicks
    over the match (a click's press and release, and the nodes before them, about 4 times). A
    rollback replays at most 550 ms: 11 grid nodes and its clicks, far under 128. So the server's
    27 could be the client's 128 (and the match's events counted against 512): a server change of
    its own.
  - No rate limit: the server drops or moves only late inputs (time + 250 ms at or before its
    clock, `place`); the cut's pieces are stamped up to a frame earlier than today's one input,
    so a 30 fps frame spends 33 of those 250 ms.
- Status: the eye proven on recordings; the inputs run under Unicorn; nothing built, nothing
  played.

### Measure (patch 422)

- With `SKHID_FRAME_WARP_STATS=1` (alone it changes nothing): per thousand frames, in
  `srp_patches.log`, the time from the mouse poll to the Present of the frame that used it
  (mean, worst), and with the warp on the age of the mouse reading each picture used.

## What a player gets, and does not

- Turning is as smooth as the display. Walking, other players, animations, recoil kicks and the
  zoom still step at the game's frame rate.
- Beside the gun, a turn uncovers world that was never drawn: stretched until the gun layer.
- At the screen's edges, the same: stretched until the margin.
- The target on screen is as old as today at that frame rate; the shot leaves with the turn shown at
  the click (its origin is the eye a millisecond before the press, up to a frame from the picture's).
- Muzzle flash, recoil and the hit marker arrive at the game's frame rate.
- Automatic fire: a shot after the first leaves with the turn of the newest input before it
  (proven, `weapon_fire.md`): the mouse movement after that input's frame is not in it.

## Status

Nothing built yet. Click split (2026-12-19): what a bullet reads proven on recorded matches
(`tools/check shot-eye`), the cut's inputs run under Unicorn (`tools/check click-split`).
