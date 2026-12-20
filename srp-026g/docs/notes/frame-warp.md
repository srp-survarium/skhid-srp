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
| Turn at the present stage | 420 | `frame_warp.rs`, `frame_warp/shown.rs`, `by_frame.rs`, `vostok/frame_warp.rs` | stream, maths, shader |
| Our device context | 423 | `device_context.rs`, `vostok/device_context.rs`, `d3d11_context_026g.tsv` | stream (its switch) |
| Layers | 420 | `frame_warp/layers.rs`, `vostok/frame_layers.rs`, `shaders/sm_4_0/frame_layer.vs`, `.ps` | turn at present, our device context |
| Aimed optics | 420, 386 | `frame_warp/glass.rs`, `vostok/frame_glass.rs`, `scope_reticle.rs`, `shaders/sm_4_0/frame_glass.ps` | turn at present, our device context |
| Pictures between frames | 420 (255, 275, 83) | `frame_warp/show.rs`, `vostok/frame_show.rs`, `shaders/sm_4_0/frame_picture.vs`, `frame_limit.rs`, `borderless.rs` (the flip model), `hud_options.rs` (the presentation at the start) | turn at present, our device context, layers, stream |
| Click split | 421 | `frame_split.rs`, `frame_warp/split.rs`, `vostok/frame_split.rs` | stream, show records |
| Measure | 422 | `frame_warp_stats.rs`, `frame_warp_stats/measure.rs`, `vostok/frame_warp_stats.rs` | - |
| Margin | 424 | `frame_margin.rs`, `frame_warp/margin.rs`, `vostok/frame_margin.rs`, `hud_options/render_size.rs`, `present.ps` (pack `render-scale@5`) | turn at present, pictures between frames |
| Effects, markers | 420 | - | pictures between frames |
| Gun layer | 425 | `frame_gun.rs`, `vostok/frame_gun.rs`, `vostok/frame_late.rs` (step 2), `frame_warp/layers.rs` (`Behind`), `vostok/frame_layers.rs` (`WorldLayer`), `shaders/sm_4_0/frame_world.vs`, `present.ps` (pack `render-scale@6`) | layers, aimed optics, pictures between frames |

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

**Status: implemented, compiled and linked (the exe of this branch: `mouse_stream` 1619 bytes of
code, `raw_mouse` 4297; the arena at 98.4 % of its limit, 66,724 bytes left), unit-tested (9 tests,
`cargo test -p patches mouse_stream`: the order of a packet's events, the edges' alternation, the
totals' wrap, a reader behind the ring, a press and release in one poll, letting go, a pointer's
places, the stamps in milliseconds, and a reader on another thread while 200,000 packets are
written, lapped some 40 times a run, never seeing a mark or an event of two writes). Not run in a
game: not under Wine, not on Windows. Patch 271's Unicorn check (`tools/check raw-mouse`) not run
on this change.**

What was built:

- **The switch.** `mouse_stream::frame_warp(thread) -> FrameWarp { Off, On }`: `SKHID_FRAME_WARP`
  read once, at the first ask (patch 271's first mouse hook), kept for the run. Every piece asks
  here. Off: nothing below runs (no thread, no window, no pages, no line); patch 271's code path is
  its own, behind one enum (`raw_mouse::Feed::Inbox`), and the off game does one more
  GetEnvironmentVariableA at the mouse's first hook.
- **The start** (`mouse_stream::start`, `vostok::mouse_stream::start`): at patch 271's first mouse
  hook (on_activate, set_exclusive or the poll, whichever the engine calls first), after
  `SKHID_MOUSE=directinput` and user32's functions are checked as before. It makes a
  manual-reset event, starts the thread (CreateThread, the generated `ThreadProc` entry
  `mouse_stream_worker`) and waits for the event: the thread raises itself to
  THREAD_PRIORITY_TIME_CRITICAL, commits the ring's pages (VirtualAlloc, 4096 slots, about 112 KiB,
  never given back), makes the "Message" window under HWND_MESSAGE (patch 271's
  `User32::message_window`, now shared) and registers the mouse for it with flags 0, as patch 271
  registers its inbox. One line either way: `mouse stream: started (SKHID_FRAME_WARP=on): thread
  <id> owns the mouse's raw input window and takes each packet as it comes`, or `mouse stream: not
  started: <why>` (a function missing, CreateEventA, CreateThread, no pages, no window, the
  registration refused, each with its error number), then patch 271's `raw_mouse: the mouse stream
  did not start: the mouse is DirectInput's`. With `SKHID_MOUSE=directinput`, or user32 lacking a
  function, the stream is not started and only patch 271's line says why.
- **The thread** waits in GetMessageW (no window, no range: its whole queue; never a spin, never a
  timer). A WM_INPUT of its window is stamped (QueryPerformanceCounter right after GetMessageW
  returns), read (GetRawInputData), freed (DefWindowProcA: patch 271's `User32::input`, which its
  inbox now uses too) and appended by the stream's one `Writer`. GetMessageW 0 or -1 ends the wait
  (nothing posts a WM_QUIT): the stream is `Ended`, and patch 271's next poll makes the mouse
  DirectInput's (`raw_mouse: the mouse stream's thread ended its wait: the mouse is
  DirectInput's`), as its poll on another thread does. No teardown: the thread, its window and
  the registration live as long as the process (patch 271's inbox did too); ExitProcess ends them.
- **A packet's events**, in this order: the move (the counts the report sums came before it), then
  each button's edges in DirectInput's order, then the wheel. A button is pressed only while up and
  let go only while held, so the edges alternate (a lost report would break that) and a release
  in the same packet as its press wins, as patch 271's `Buttons::after`. A packet of zero
  movement makes no move event. Absolute pointers keep patch 271's treatment: the pixels between
  two places, the first place nothing, a relative packet between them a new first place; patch
  271's letting go (`Pending::NONE`) is `Reader::forget_place` here (an atomic count of asks the
  writer reads at its next packet).
- **Sharing: atomics, the writer never waits.** A spin lock was the first version and is wrong
  here: the thread runs time-critical, so on one core it would spin on a preempted reader of normal
  priority that cannot run (until Windows' starvation boost, seconds), and on any machine a reader
  preempted in its copy would hold the mouse up. So the writer and its readers share only
  atomics (`mouse_stream::Shared`, a static of 68 bytes, and the slots' pages): the newest
  mark is a seqlock (a version odd while written; a reader reads again when it changed), each
  slot is written after the writer has claimed its event (`claimed`, before a release fence), and
  a reader that copied a slot checks after an acquire fence that no write had begun over it; the
  events up to `published` are written before any mark that counts them is seen. No `unsafe`, no
  lock on the way of a packet; `vostok::mouse_stream`'s `Lock` holds only where the stream is
  (off, starting, running, refused, ended), which its thread changes at its start and its end. A
  reader can only spin while the writer is inside a write of a mark (eleven words, at
  time-critical priority; not measured). The version is a `u32`: a read of two writes would pass
  only with 2^31 marks written during it (three days of a mouse of 8000 Hz).

The API the next pieces use (stable; `crate::mouse_stream` for the types and the reader,
`vostok::mouse_stream` for the running stream):

- `Seq`: an event's number, `u64`, the first event 1, the stream's start 0; ordered (`Ord`), never
  wraps; `get()`, `since(earlier) -> u64`.
- `Counts { x, y }`: the mouse's counts, a move or the running totals. Totals wrap at `i32`;
  `later.since(earlier)` is the move between them (wrapping subtraction, the wrap defined there
  alone), exact while the move fits an `i32`.
- `Mark`: the stream as of a moment, made only by the stream: `seq()`, `stamp()` (when the stream
  was last brought up to date: its last packet's stamp, the stream's start before any),
  `counts()` (the totals), `moved_since(earlier) -> Counts` (the turn between two marks is this
  subtraction), `held()`. It also carries the wheel's, each button's edges' and the packets'
  totals, which only patch 271's poll reads (`mouse_stream::Polling`).
- `vostok::mouse_stream::newest(thread) -> Option<Mark>`: None unless the stream runs (patch
  271's poll asks this way: None, its wait ended, makes the mouse DirectInput's).
- `vostok::mouse_stream::reader(thread) -> Option<Reader>`: once the stream has started (and after
  its wait ended); None off or refused. A `Reader` is `Copy` and works on any thread with no
  `Thread` and no lock: take it once in a hook and keep it (the pictures between frames).
- `Reader::newest() -> Mark`.
- `Reader::events(from: Mark, to: Mark)`: an iterator of `Step`s, in order:
  `Step::Event(Event { seq, stamp, counts /* totals after it */, kind })`, `kind` one of
  `Kind::Move(Counts)`, `Kind::Button(Button, Edge::{Down, Up})`, `Kind::Wheel(i32)`; or
  `Step::Lost { moved, through }` for the events after the last step through `through` that the
  ring (`SIZE` = 4096: half a second of a mouse of 8000 Hz, four of one of 1000 Hz) no longer
  holds, or that the writer overwrote while they were copied: `moved` is their summed move, their
  clicks and wheel steps are not known. A range lost whole is one `Lost` and nothing after it.
  Copied 32 events at a time.
- `raw_mouse::polled_to(thread) -> Option<Mark>`: the stream's mark the last poll read up to (handed
  the game, or let go of: level changes, focus messages, a poll with another window in front);
  None while the mouse is not the stream's. What a frame drawn after that poll was made from.
- `Stamp`: QueryPerformanceCounter's ticks (`ticks()`, `Stamp::now(thread)`); `later.since(earlier)
  -> Span` (0 when not later); `span.milliseconds(rate)`, `span.microseconds(rate)` (whole, at most
  `u32::MAX`), `Rate::now(thread)` (QueryPerformanceFrequency). No 64-bit division in the arena:
  these use `clock::divide`.

Patch 271's poll with the stream (`mouse_stream::Polling`): it takes the stream's newest mark
where it took the inbox's packets, and hands the game the difference of the totals since its last
hand: the move, the wheel, and the buttons held now. So nothing it hands depends on the ring: a
poll after a stall of any length has every move and click (the inbox's queue held 10,000
messages). The rest of patch 271 runs as before on the same values: the packets' count for its
lines and its silence check, the buttons raw input reported (held now, not counting a press
already let go) for its comparison with the system's and for asking the clicks alone, letting go
at a level change, a focus message and a poll with another window in front (the buttons held then
are not the game's until pressed again, as the device's state began anew at an Acquire).

Input timing (with the switch on; off, nothing changes):

- A press and its release between two polls: the inbox's sum lost the click (neither reached the
  game); now the press reaches the game at the first poll and the release one poll later (one
  logic frame: 16 to 33 ms at 60 to 30 frames a second). More than one click between two polls is
  still one.
- A release and a press again between two polls of a button held: held throughout, as the inbox's
  sum (not split: it would put a gap of a poll into an automatic burst for a switch's bounce).
- A packet the system had queued a few microseconds before a poll and the stream's thread had not
  yet taken comes at the next poll; the inbox took it at that poll. The thread wakes for each
  packet at the time-critical priority; how late it can be on a loaded machine is not measured.
- Letting go at a focus message keeps what came after the last poll's take, as the inbox's queue
  did; an absolute pointer's next place moves nothing from the let-go on (the inbox: from the next
  packet taken).
- With the game on one core (the logic on the main thread) the stream works: the main thread's
  pump takes only its own windows' messages, and the stream's window is another thread's. So there
  the mouse is raw input's with the switch on, where patch 271 alone leaves it DirectInput's.

While on, the logic thread owns no window (nor does the main thread own the stream's), as in the
stock game, whose polling thread typed capitals. The revisions 85 and 86 rule (raw-mouse.md, "That
read of the queue must stay") was about the thread that owns the inbox and runs the engine's text
input; with the inbox on the stream's thread, which reads its whole queue, and no text input
there, the rule has nothing to hold. That is inferred from the stock game and the rule's cause,
**not shown: Shift and Caps Lock in the login, the password and the chat need a run on
Windows** (Wine updates the key state at GetKeyState itself and never showed the fault).

Also not known on Windows (none of it run): that raw input is delivered to a message-only window of
a thread that is neither the foreground window's nor the logic's (Wine's tests have the "same
process" case with another thread's window; patch 271's inbox was already such a window, the
logic thread's); that RegisterRawInputDevices from the logic and the main threads for a third
thread's window is taken (patch 271 already re-registers from the main thread at WM_KILLFOCUS);
RIDEV_NOLEGACY | RIDEV_CAPTUREMOUSE for it (as unknown as for the inbox); what the time-critical
thread costs on one core.

### Turn and picture maths

Status: implemented and tested (unit tests; the exe's own routines run in Unicorn, bit for bit);
nothing calls it yet; not played, not released.

- `frame_warp/look.rs`: the turn a run of counts makes, exactly as `on_mouse_move` (0x240200)
  computes it with patch 112, and the look the simulation makes of it. `frame_warp/half.rs`: the
  game's half floats. Both pure (`#![forbid(unsafe_code)]`). The pitch's step is patch 112's own
  `mouse_pitch::Pitch::step` (one source); the rest of on_mouse_move's arithmetic is `look::turn`,
  which patch 112's handler can take later in place of the game's.
  - `Counts { x, y }` (the poll's two ints); `Turn { yaw: Half, pitch: Half }` (the input's two
    halves; less yaw is to the right, more pitch is up); `Factors { sensitivity, fov_factor,
    invert: Invert, pitch: mouse_pitch::Pitch, view: vostok::mouse::View }` (what the poll reads:
    `mouse_sensitivity` 0xA74AEC, the handler's +94h, the byte 0x1F1D9D3, `Pitch::now`, the view
    by the handler's mode and the look pitch's side: `View::of` in `vostok/mouse.rs`, open to
    `vostok` since patch 420); `Look { yaw (+490h), pitch (+48Ch), climb: Climb }`, `Climb::Rested(+478h)` while the
    recoil calculator's last shot (+470h) is -1, else `Climb::Kicked(+478h)`.
  - `turn(counts, &factors) -> Turn`; `Turn::moved` (the same from other halves than 0);
    `Turn::merge(first, second)` (two inputs in one node); `apply(look, turn) -> Look`;
    `Look::view_pitch()`; `view_angles(look) -> ViewAngles { yaw, pitch }` (radians, f64; the
    pitch the elevation, up more).
- What the exe does (read 2026-12-19, the first four run in Unicorn):
  - s = (fov factor x sensitivity) x 0.1 (0x24026C..0x24027C); the invert is 1 (0xA70884) or -1
    (0xA2D778) by the byte; the pitch's step is patch 112's (stock: h / w x s, 0x2402E9), times
    the invert (0x2402FB) and 3/pi (0xA2DAC4, 0x240301). Each half becomes `half(float(half) -
    ((counts x 1/180) x pi) x step)` (0xA2D7E8, 0x9CC970; 0x24031D..0x240374 the yaw, ..0x2403D1
    the pitch), single precision in that order. `on_before_processing` (0x241090) zeroes both
    halves before each poll (`on_after_processing` 0x241170 too while +35Dh is clear). Mode 4
    returns at once; mode 3 (the warmup's orbit) differs only by patch 112's factor. Not
    modelled: the input journal's playback (journal_usage 2, 0x24025A) and the keyboard's look
    actions (process_first_person_mode 0x241250).
  - The halves are Mike Acton's branch-free half.c as compiled: `float_to_half` 0xF65A0 rounds by
    adding mantissa bit 12 (ties away from zero), shifts a denormal after that rounding by a count
    of which the CPU takes five bits (so floats of 2^-56 up to 2^-46 give the halves of 2^-24 up
    to 2^-14, and again 32 exponents lower), gives an exponent of 31 with the mantissa for 65536
    up to 131072 (70000 is 7C46h) and infinity from 131072; `half_to_float`
    0xF66D0; `half_add` 0xF67B0 (three guard bits rounded half up, an infinity or NaN of the larger
    exponent gives infinity, an exact cancellation +0); the leading-zero counts 0xF64C0 and 0xF6520.
  - `player_input_state::merge` (0x2C5B60) adds two inputs' turns through `half2::add` (0x2C6640)
    as `half_add(second, first)` per half: a cut input that the game merges back is not its
    whole's half (the click split piece's concern).
  - `base_player::apply_rotation` (0x2D8AD0, from 0x2D89A4: +32Ch the yaw half, +32Eh the pitch's)
    adds the yaw's float to +490h with no clamp; the pitch's goes through fld/fstp to the held
    weapon core's vtable +0Ch, `apply_look_pitch` 0x2E0FB0: when the last shot (+470h) is not -1,
    the turn is down (or not a number) and the climb is above 0, the climb gives min(-d, climb)
    (the climb less it, d plus it), so the view moves by the whole turn and the look pitch by the
    rest; then +48Ch is clamped to -1..1 (not a number: 1). `look_pitch` 0x2E0F60 is
    clamp(+48Ch + +478h, -1, 1), the climb always added. Rows: `abi.tsv`.
- The proof: `client-patches/check_frame_warp_look_026g.py <original exe> --write
  rust/patches/src/frame_warp/look_exe.tsv` runs the exe's routines in Unicorn 2.1.4 (34 s) and
  writes an FNV-1a digest of each set's outputs; `cargo test -p patches frame_warp` makes the same
  inputs and compares. All seven sets are equal:
  - `float_to_half`: every value of a float's top 20 bits with four low parts (4 Mi; the low 12
    bits reach the result only as "the mantissa is 0", so every case of its code), 1 Mi random;
  - `half_to_float`: all 65536;
  - `half_add`: every half beside 64 edge values (zero, denormals, the normal range's ends,
    infinity, NaNs, both signs) on either side, 8 Mi pairs, and 4 Mi random pairs (not all 2^32);
  - `on_mouse_move` from 0x240200 to the wheel's store 0x2403E7 on a made-up handler, the halves
    read back: 16 Ki random moves (counts of four sizes up to the int's range, sensitivities and fov
    factors over their ranges by bit pattern, the invert, a third with halves before the move not
    0) locked (patch 112's 0.5625: the original at a 1920 x 1080 window, whose h / w is exactly
    it), and 16 Ki unlocked, the step given at 0x2402E9 as patch 112's lohook gives it (made by the
    script in single precision as `Pitch::step` makes it; `check_mouse_pitch_026g.py` covers the
    lohook writing `Pitch::step`).
  - A one-ulp change of the 1/180 constant, or the half add's denormal fix left out, fails four of
    the seven sets. `apply_rotation`, `apply_look_pitch` and `look_pitch` are modelled from their
    code (unit tests), not run.
- `frame_warp/homography.rs`: `Projection::of_scales(m00, m11)` (the renderer context's
  projection, +4F58h) or `Projection::of_fov(vertical, aspect)`; `warp(projection, crop,
  frame: ViewAngles, shown: ViewAngles) -> Warp`, the 3x3 matrix from an output pixel's texture
  coordinates (u, v, 1) to the frame's homogeneous ones (K_frame Rframe Rshown^T K^-1; K_frame the
  projection widened by the margin's `crop`, "The margin"); the same two views give
  `Warp::Unturned`; `Warp::constant(crop) -> [f32; 12]` is the shader's constant.
  In texture coordinates the matrix is the same at every render scale. Tests: the identity; a yaw
  moves the centre by focal x tan(angle); two turns compose; a world direction lands where the
  projection puts it; behind the eye is nowhere.
  - The conventions, from the exe: `create_perspective_projection` (0xEEE30) is PerspectiveFovLH
    (x right, y up, z ahead; m00 = m11 / aspect, m11 = 1 / tan(vertical / 2)); texture v runs
    down; a body is `create_rotation_y` of its yaw (0x15AE50, rows (cos, 0, sin), (0, 1, 0),
    (-sin, 0, cos)) and on_mouse_move subtracts a move to the right, so less yaw turns right;
    `update_inverted_view` (0x2422B0) takes the eye's transform as it is in modes 0 and 4. A
    view's rotation is Rx(pitch) Ry(yaw).
  - **The one assumption** (stated in the module): the eye turns about itself by the look angles
    alone, 60 degrees a unit up and 67.5 down. The game's eye is bone Item of the look clip, which
    also moves with the pitch (and the posed stock clips sit 0.24 degrees off at the middle), and
    animations may roll it; the projection's jitter is left out. The measure piece reports the
    difference.

### Warp shader

Status: implemented and tested (`tools/check temporal-aa`, Wine D3D11 on llvmpipe); the pack
`render-scale@4` built (`present_pack.py`, its row in `release/content.tsv`); no exe sets its
inputs yet; not played, not released.

- `present.ps` gains two inputs, both by name, and no switch of its own:
  - `srp_frame_warp`, a `row_major float3x4` in a constant buffer of its own
    (`srp_frame_warp_constants`, b0): 48 bytes, row i = (H[i][0], H[i][1], H[i][2], w_i), w the margin's origin since `@5` ("The
    margin"; 0 before), what
    `Warp::constant()` returns. A new buffer name because `create_constant_buffer` (0x3BFEC0)
    shares a buffer between programs by name and size and makes a new one zeroed (0x3DDFB6): a
    `$Globals` of 48 bytes could hold another program's values. `parse_constant_buffer`
    (0x3D79D0) takes a float3x4 of rows (type 130h, 48 bytes written by `set_ps_constant`); it
    refuses a float3x3 (four columns only), and writes an array's first element only.
  - `t_srp_frame_depth` (t1), the frame's depth-stencil through its R24 view.
- Off: never set (0, a third row of zeros) or the identity draws today's picture: that path is
  render-scale@3's own instructions (fxc's listing of both, compared modulo register names: the
  resolve's 3 native and 492 cubic instructions the same), and the check draws @3 and @4 from the
  same inputs byte for byte at 100%, 125% and 150%. Any other value turns the picture.
- A turned pixel: its own frame pixel's depth below 0.12 (the first person, `foreground_begin`
  0x13E010: the viewport's greatest depth renderer +A8h = 0.12 and its own near 0.03 and far 40
  while `r_foreground_pass` is set: a saved console bool, 1 by default, a user.cfg line can clear)
  stays as the frame drew it. Else the fetch point is the matrix's, clamped to the frame's
  outermost texel centres; on world it is resolved as today (the native sample, or the 5x5 cubic
  above 100%, the footprint the output's); on the first person (world never drawn behind the gun,
  or an edge the gun reaches) a walk along the turn (output pixel to fetch point, continued)
  doubles from 2 to 512 frame pixels and halves four times towards the first world pixel, then
  the same backwards; that texel is taken as it is (no filter across the gun's edge). Nothing
  found: the pixel's own frame pixel. The walk costs up to 26 depth loads, only there.
- The depth to bind: with render scale off the render output's depth-stencil texture (backend
  +29A0h, its +D8h: what `gbuffer.depth_texture` reads), with it on render_size's `DepthTarget`
  (the scene's own, `DepthTarget::texture()`). Both R24G8_TYPELESS with the first person below
  0.12 at every quality setting. Neither is bound as a depth-stencil during the pass:
  `stage_screen_image::execute` clears the next flush's m_zb (+299Ch) at 0x1BD3B5. The linear
  depth (rt 9) has the first person too (copy_depth_rt runs after the G-buffer's foreground,
  0x177CFA) but in the world's near and far: its test would need the world's near; not used.
- Patch 420 sets both (its section): the host `srp_frame_warp` registered as patch 341 does
  (`render_stage::register_host`), set after the screen image's `apply_pass` at `screen.warp`
  (0x1BD3D4, added), and the depth by name there. The depth view's format, the texture cache
  after Scaleform and the scopes' reticles are settled in that section.
- Not known: that the game binds a constant buffer of a new name (read in the code, not run).

### Turn at the present stage (patch 420)

**Status: implemented, compiled and linked (the exe of this branch: `frame_warp` 5412 bytes of
code; the arena at 99.4 % of its limit, 25,764 bytes left, 12,288 fewer than feat/frame-warp
before it (38,052: patch 422's fifth histogram of 4 KiB is part of that); ARENA_LIMIT unchanged), unit-tested
(`cargo test -p patches frame_warp`, 34 tests with the maths', and `by_frame`, 3: the pairing by
the frame's number and its wrap, no move since the poll is the frame as drawn, the counts since
the poll and only they turn it, the picture on screen at a press, a picture whose Present never
returned, the ring's oldest going, a turned picture's reading timed to its own Present). Not run
in a game: not under Wine, not on Windows; nothing of it seen on screen.**

One picture a frame: the frame is shown turned by the mouse's movement since its own poll. This
alone takes the frame's age out of turning (the game's lead of a frame and its draw); the
display-rate pictures are "Pictures between frames".

**The switch and the sites.** At `memory.arenas_ready` (order 7, after patch 422's 6) the handler
asks `mouse_stream::frame_warp`, read once (the first ask, since the vsync piece patch 83's start
at `memory.allocate_arenas`, for the presentation it gives DXVK before the device: the same one
GetEnvironmentVariableA patch 271's first hook made before). Off, that is all: the four sites
below are installed on demand and keep the game's bytes. On, they are written there, where only
the main thread runs the game's code (`vostok::memory_profile::at_start`, as patch 422's), and the
log says `frame warp: on (SKHID_FRAME_WARP=on): each first-person picture turned at the present
stage to the newest mouse reading` (or `frame warp: SKHID_FRAME_WARP=on, no picture turned:` and
why). Sites (`sites_026g.tsv`; bytes read, relocations and branch targets checked in the exe):

| Site | VA | Thread | What |
|---|---|---|---|
| `game.draw` | 0x1ECD22 | logic | game::tick before its one draw_scene (0x1ECD57): after the poll, the world's tick (its move, its players' mt_draw, update_camera, camera_director::apply) and the network client's. 6 bytes, `mov ecx,[ebx+539Ch]`, EBX the game |
| `screen_image.constructed` | 0x1BD2AD | the renderer's constructor's | stage_screen_image's constructor at its end (from renderer::renderer 0x13AB51, which registers its own hosts): the host registered there |
| `screen.warp` | 0x1BD3D4 | render | the shader piece's proposed row: after technique 0's apply_pass, EAX the backend |
| `renderer.present_kept` | 0x13DD59 | render | renderer::render's Present returned neither DEVICE_REMOVED nor DEVICE_RESET (`cmp eax,887A0020h`): patch 422's `renderer.present_ok` (0x13DD52) is installed on demand, and such a site cannot be shared, so the next instruction is this site |

**The logic thread: what a frame is drawn from** (`frame_warp::on_draw`,
`vostok::frame_warp::Draw`). At `game.draw` the frame is the engine world's frames ticked (+2ECh)
plus one (`by_frame::ticking`), and one `FrameView` is read from the game's memory, on the thread
that writes all of it (the world's tick has returned): `Turnable(Sight { mark, look, factors,
projection })` or `Fixed(why)`, the first that holds of:

- `NotInMatch`: the game world (game +18h) not the active scene (+D4h), or no network client;
- `Replay`: the client a replay_network_client (its vtable);
- `NotFirstPerson`: the world's handler (+4D58h) absent or its mode (+358h) not 0;
- `NoPlayer`, `Dead`: no local player (client +4), or not alive (+33Ch);
- `NotOnPlayer`: the player's camera handler (+F470h) not the world's;
- `Cursor`: `raw_mouse::MatchView` says a match cursor is shown (the hud's, the menu's);
- `NoForeground`: `r_foreground_pass` (0xA71BC6) 0;
- `HeldItem`: the held item's (+128h) look methods (its vtable's +8, +0Ch) neither
  weapon_core's (0x2E0F60, 0x2E0FB0) nor active_object's (0x3035F0, 0x303600): the only two pairs
  in the exe (every reference of the four functions: two weapon vtables, five others);
- `Projection`: the world's projection (+4Ch, `camera_projection`) has no m00 and m11 a picture has;
- `NoStream`: `raw_mouse::polled_to` none (the mouse is not the stream's).

Aimed through an optic is turnable (until the "Aimed optics" piece it was `Scoped`, a fixed view).
One more reason is the render thread's, at the screen image: `Glass(why)`, the frame's first-person
glass or marks were met and not made first person ("Aimed optics").

Then: the mark is `polled_to` (the poll of this tick read up to it); the look is the player's yaw
(+490h), look pitch (+48Ch) and, for a weapon, the recoil calculator's climb (+478h) with its
rested state (the last shot +470h -1), for any other held item `Climb::Rested(0)` (its look methods
add no climb: active_object's `look_pitch` is `[[ecx+8]+48Ch]`, its `apply_look_pitch` the clamp
alone); the projection m00 and m11 of +4Ch (what apply_camera copied from the director this
frame, or the frame before when no world tick ran: the frame is drawn from it either way); the
factors `mouse_sensitivity` (0xA74AEC), the handler's fov factor (+94h), `mouse_invertion`
(0x1F1D9D3), patch 112's `Pitch::now`, `View::of(mode, look pitch)` (now visible in `vostok`).
**Decision (the spec said "as the poll read them"):** they are read at the draw, after the world's
tick, which is what the next poll reads: update_camera writes +94h during the tick (0x1F351B, the
aim's zoom), after this frame's poll, and the counts the picture shows are the ones the next poll
hands the game. They differ from the frame's poll's only while the aim zooms in or out.

The look is the one the camera was built from: the poll runs at game::tick's start (0x1ECB67), the
world's tick (0x1ECBE1) takes the local input (game_world::tick 0x1F7923 to change_input,
client_patch.md's 0.26g change_input; `apply_rotation` in its move: turning_and_jumps.md, the yaw
follows the input at once) and then draws its players (mt_draw in its loop, 0x1F7DCE: update_camera
and camera_director::apply), all before `game.draw` on the same thread; read from the code and the
notes, not traced through a frame. A frame under a millisecond after the last runs no world tick
(client_patch.md, the jumpy weapon): its camera is the last tick's, and the picture is turned from
that look by the counts after this frame's poll; whether the game drops that poll's turn or
carries it to the next tick is not read (at worst a picture short by the counts of under a
millisecond, at over 1000 frames a second).

**The pairing** (`by_frame.rs`, the one mechanism for a value of frame n, shared with patch 422).
`ByFrame<T>`: four slots by the frame's number, a value taken only by its own frame
(`put`, `update`, `take`), with `ticking(frames ticked)` for the logic's frame and `drawing(thread)`
for the render's (patch 349's last ended frame plus one). Patch 422's polls moved to it (their
`Poll` lost its own frame field and slot arithmetic). The logic's views wait in a `vostok::Lock`
until the render takes its frame's; a frame the logic never drew (no game::tick) finds none and is
shown as drawn. The draw_scene command's spare bytes were not used (patch 161 uses +14h and the
rest is not proven free).

**The render thread: the turn** (`frame_warp::on_screen`, `vostok::frame_warp::Screen`). At
`screen.warp`, for the frame `by_frame::drawing`, its view taken; with a turnable view the stream's
`Reader` (taken once, kept) gives the newest mark, and the picture is `Sight::turned`:
`turn(newest.moved_since(mark), factors)`, `apply(look, turn)` and `warp(projection,
view_angles(look), view_angles(shown))`; its `constant()` goes to `srp_frame_warp`
(`engine_set_ps_constant`, the screen image's program applied) and the scene's depth to
`t_srp_frame_depth` (`engine_ps_texture_set` on the backend's pixel textures, then +6Dh, as the
stage does for t_base). Every other frame (a fixed view, no view for the frame: the lobby, loading
screens, the first frames; or no depth) gets `Warp::Unturned` (the identity's rows and the crop),
which present.ps draws as today (with a margin, the frame's middle). No
lock on this path but the pairing's and the record's (spin locks of a few stores); the stream is
read by its seqlock alone. The host is registered at `screen_image.constructed` (no host: the log
says `frame warp: no host srp_frame_warp: every picture as drawn`, and nothing is set).

**The depth.** With render scale off the render output's depth-stencil texture (backend +29A0h,
its +D8h, `res_render_output.depth_texture`), with it on render scale's `DepthTarget::texture()`
(`hud_options::scene_depth`, the render thread's; a scaled frame whose target were another
thread's would get none and be shown as drawn). Both are R24G8_TYPELESS textures (the output's:
update_depth_stencil_buffer 0x3D0040, bind flags depth-stencil and shader resource; render
scale's: create_render_target with the depth-stencil usage), and their res_texture's view is made
by create_shader_resource_view (0x3D0B80): R24_UNORM_X8_TYPELESS (2Eh for 2Ch, 0x3D0C5F), a
Texture2D of its one mip, the view copy_depth_rt samples the same textures through (0x177CEE;
render scale's `gbuffer.depth_texture`, patch 83). The flush of the screen image's draw binds the targets
(OMSetRenderTargets, 0x3C8D93) before the pixel textures (0x3C91B0) and its depth-stencil is none
(+299Ch cleared at 0x1BD3B5), so the view binds.

**The texture cache after Scaleform** (read, not run). Nothing is unbound after the draw: none is
needed. The pixel textures are a list per program; a set_overwrite puts the handler on a copy of
its own (0x3D6A26), which is never a program's list, so the next apply of any program, the same
one included, makes its own list current again (res_xs<ps_data>::apply 0x3DAFE6) and every slot of
it is bound by the next flush (textures_handler<1>::apply 0x3D5C90: each view of the changed range
bound with PSSetShaderResources, none compared with what the device holds). The game sets t_base
on the same pass the same way every frame, so the screen image's list is always made current
again, and `t_srp_frame_depth` is bound anew each frame whatever Scaleform did. When Scaleform binds
the output's depth-stencil as its target after the draw (100 %), Direct3D 11 takes the view off
the pixel slot itself (a debug-layer warning only), as it does today for every depth the game
samples and binds as a target later (the engine never unbinds a pixel texture). At 125 and 150 %
the view of render scale's depth stays on its slot until a stage binds another there or the next
frame binds that depth as its target (the same forced unbinding).

**Scopes.** Until the "Aimed optics" piece a client weapon with an optic (+1808h) and its aim
(+5FCh) above 0 was shown as drawn (`Fixed::Scoped`): its reticle writes no depth (the forward
compile, 0x1D913E) and would turn with the world. That piece makes the first person's forward
surfaces first person where they hide or outshine the world, and removed the case; its section has
what is drawn while aimed and what keeps each.

**Screenshots and captures** (patch 152 at `render.flash_ui`, F12 without the interface, and at
the Present, F11; `capture.rs` at `render.flash_ui`) read the back buffer after the screen image's
draw: they save the turned picture, as it was shown. A headless capture moves no mouse: its
pictures are turned by nothing.

**The record of each picture** (`frame_warp/shown.rs`, `#![forbid(unsafe_code)]`, behind a lock in
`frame_warp.rs`). A ring of the last 64 pictures (a click is looked up to a frame later: 64 hold 178 ms of pictures at 360 Hz): the frame, `Showing::Unturned` or
`Showing::Turned { mark, turn, look }` (the mark used, the turn as the two halves, the shown look),
and `Presented::Waiting` until `renderer.present_kept` fills `Returned { newest }`, the stream's
newest event then. The click piece asks `frame_warp::on_screen_at(thread, press)`: the last picture
whose Present had returned before the press's event (its `newest` older than the press). A picture
whose Present never returned (the device lost) is never on screen; a frame number before the
render's first ended frame draws no record.

**The measure** (patch 422 with both switches). The screen image's draw tells the measure the stamp
of the newest mark a picture showed when the stream has an event after the frame's poll (a still
mouse sends no packets: its newest is as old as the stillness and says nothing of the warp), and
the measure times it to that picture's Present called: one more line after each report, only with
`SKHID_FRAME_WARP=on` (the report's line is near its 512 bytes):

```
frame warp stats: <n> pictures turned to a mouse event after their frame's poll; that reading to
Present called <mean> us (median <m>, p99 <p>, worst <w>)
```

(one line in the log.) That number against the report's "poll to Present called" is the warp's
gain: the reading's age at the Present, from a frame or more down to the present stage's draw and
Scaleform's.

**The log lines.** `frame warp: the pictures turned` and `frame warp: the pictures as drawn: <why>`
when the frames' views change between the two (at most 500 a run, then `frame warp: no more lines
of the views`); `frame warp: the first turned picture, to the
stream's event <n>; the depth the render output's|render scale's, taken` (or `not taken (no
t_srp_frame_depth in present.ps: is the pack render-scale@5 in this game?)`: ps_texture_set found
no such name in the screen image's program).

**Input timing and the match.** Nothing of when a move or a click reaches the simulation changes:
the poll, the input and the step are the game's; only the picture is turned. No
`simulation_changes.tsv` row, no world format change.

**Not known** (none of it run): that Direct3D and DXVK draw the screen image with the depth bound
as planned and present.ps sees the first person below 0.12 there; that the stage's constructor is
always reached after `memory.arenas_ready` (it is in renderer::renderer, made with the device, after
the engine world); that patch 349's frame numbering pairs every frame (a render frame that draws a
logic frame's commands with another's end); how the picture looks when turned (the edges, the gun's
side: the margin and gun layer pieces); the forward surfaces above; the measure's numbers.

**The first game run.**

- The test build must have the pack `render-scale@6` since the gun layer (`@5` since the margin, `@4`
  before it: present.ps with the warp's inputs; built by `srp-026g/shaders/present_pack.py`, its folder
  `$SKHID_PACKS_DIR/render-scale-6`): `tools/test-patch <setup> $SKHID_PACKS_DIR/render-scale-6 --exe
  <name>` with this branch's tree, or a test build whose
  content has it. Without it the log says `... not taken (no t_srp_frame_depth in present.ps ...)`
  and nothing turns.
- The game's environment: `SKHID_FRAME_WARP=on` (the warp and the mouse stream) and
  `SKHID_FRAME_WARP_STATS=1` (the measure). Windows: `set SKHID_FRAME_WARP=on`, `set
  SKHID_FRAME_WARP_STATS=1`, then `Skhid.bat` in the same window; local clients: `SKHID_FRAME_WARP=on
  SKHID_FRAME_WARP_STATS=1 nix shell nixpkgs#python3 -c python3 srp-026g/scripts/local-clients/run.py
  ...`.
- `srp_patches.<date>.log`: `frame warp: on (SKHID_FRAME_WARP=on): ...`, `mouse stream: started`,
  `raw_mouse: the mouse is read from raw input`, then in a match `frame warp: the pictures turned`,
  `frame warp: the first turned picture, ...; the depth ..., taken`, and every 1000 frames patch
  422's report and its `... pictures turned to a mouse event after their frame's poll; that reading
  to Present called ...` (expected: well under a frame, against the report's poll to Present
  called of one to three frames). Aiming through an optic: no line (it turns; "Aimed optics").
- On screen: in the first person, a turn feels as if the frame rate were the same but the view
  follows the hand sooner; the gun, hands and HUD stay as drawn; beside the gun and at the screen's
  edges the turn uncovers world not drawn (stretched, the margin and gun layer pieces). Wrong
  signs: the world moving against the mouse, a jump at every frame, the gun or the reticle swimming
  with the world, a black or frozen picture. Compare render scale 100 % and 125 %; aim through an
  optic ("Aimed optics" says what to look at); `r_foreground_pass 0` in the console makes every
  picture as drawn.

### Pictures between frames (patch 420)

**Status: implemented, compiled and linked (the exe of this branch, revision byte 110 for the test:
`frame_warp` 17,182 bytes of code, 10,046 before; `mouse_stream` 2,479, 1,619 before; present.ps's
39,144 bytes and the vertex shader's 692 among the arena's constants; the arena at 98.5 % of its
limit 0x420000, 66,564 bytes left, 65,680 fewer than the layers left; ARENA_LIMIT unchanged),
unit-tested (`cargo test -p patches frame_warp frame_limit`: the decision with each condition alone,
the trigger and its cell, the schedule, the pictures at the display's rate while the mouse moves,
the show's transitions, a window's report, the limit's step at the screen image), the programs'
bytes checked against their sources (`frame_picture.sh check`, the row `frame-picture-shaders`).
Run once (the first feel test, Wine and DXVK, below): the pictures did not run (58 in 1000 frames).
The cascade it showed fixed, the wait for the logic taken from its start, the waits' asks and the
stats made to show where the render thread is; the simulated timeline tested; built and linked
again (with the click split and the aimed optics merged: the arena at 99.0 %, 41,924 bytes left);
not run again. Then (branch feat/frame-warp-present, 2026-12-20) the vsync limit's step one ("How
every Present is shown": every Present at sync interval 0, Vertical sync how it is shown), the
schedule's one rule ("The schedule": never two Presents nearer than an interval, the frame's own
counted) and the display's exact rate: implemented, compiled and linked (`frame_warp` 24,292 bytes
of code, 23,077 at the margin's build; `hud_options` 13,916, `borderless` 3,137, `frame_limit`
1,230; the arena at 96.5 % of its limit 0x440000, 156,612 bytes left), unit-tested (`cargo test -p
patches frame_warp::show frame_limit borderless hud_options`: 60 tests, the simulated timelines of
30 and 40 frames a second on 60, 75, 144 and 240 Hz, a late frame and no limit among them); not
run in a game. Then the frames at their slot ("Frames at their slot"): implemented, compiled and
linked (`frame_warp` 27,561 bytes of code, `borderless` 3,038, `frame_limit` 1,230; the arena at
96.6 %, 152,516 bytes left), unit-tested (`cargo test -p patches frame_warp frame_limit borderless
hud_options`: 131 tests, the timelines at once against at their slot, 60 on 75 and 144 too, a
frame rate crossing the display's), patch 275's Unicorn check passed (`tools/check borderless`,
the warp off); patch 83's (`tools/check hud-options`) stops at a failure older than this branch
(its "configs.start opens no file" expectation against patch 389's read of `SKHID_OFFLINE` there,
the same in runs of other trees on 2026-12-17 and 18) before it reaches the start; not run in a
game.**

Between two frames of the game, whenever the mouse has moved since the reading on screen and the
display can show another picture, the newest published frame is shown again: its picture before
the warp turned to the stream's newest reading by the frame's own maths (`Sight::turned`, the
function the frame's own picture is turned by), the first person kept, the multiply and HUD layers
laid over, Present at sync interval 0. A game of 30 frames a second on a 144 Hz display turns at
144 pictures a second, each frame's first showing one of them ("Frames at their slot"); the world, the gun and the HUD
move at the game's rate. With Vertical sync on too: every Present goes at sync interval 0 while the
pictures run, and Vertical sync is how it is shown ("How every Present is shown").

No second thread touches Direct3D: a picture is drawn on the render thread, the device's, through
the real context (patch 423's `Real`), wherever the render thread is when one is due: at the game's
draw calls (the check point) or in its waits. The game's state a picture changes is saved first and
set again before its Present (`Real::save`); no reference to the back buffer is kept (its view is
read from the output's +D0h at each picture).

**The decision** (`frame_warp/show.rs`, `decide(pace, ask, gpu) -> Verdict`, pure, unit-tested).
`Ask` is the moment's inputs, read once: the clock, who asks (the render thread or another), the
layers' moment, the published frame (`Frame::None | Fixed | Turned { frame, sight }`: turned only
when its record's view is turnable and its own picture was turned), the stream's newest mark, the
window (shown, minimised, or its back buffer no longer the layers' size), the coming frame's
screen image by patch 255's schedule (`frame_limit::next_step`: None with no limit). `Pace` is the
display's interval, the last Present (when it returned, and what it showed: turned to a mark,
unturned, or a Present not of renderer::render's), the moment the next picture is counted from and
the last frames' tails ("The schedule"). In this order:

1. another thread: `Skip(Other)`;
2. no layers, or `InTail` (from the screen image's draw to the frame's Present's return): `Skip`;
3. no frame, or the published frame not turned: `Skip(NoFrame | Fixed)`;
4. the last Present a loading screen's (any Present of the game's swap chain outside a frame's
   tail): `Skip(Elsewhere)` until the next frame is published;
5. the window minimised or resized: `Skip`;
6. (a) the mouse not moved since the reading on screen (the totals' difference zero: a click alone
   is no move): `Skip(Still)`; not while a frame is held for its slot ("Frames at their slot"):
   its first showing goes whatever the mouse does;
7. (b) the schedule's moment not come (`Pace::next`): `NotYet { at, why }`, `why` an interval since
   the last Present's moment (`NotYet`) or the frame's own Present near (`FrameNear`);
8. the GPU not done with every Present's commands (asked last: a GetData): `Skip(GpuBusy)`, or
   with a frame held `NotYet { at: now + 1 ms, why: GpuBusy }` (the schedule published again for
   that moment: nothing else would show it);
9. else `Draw { frame, sight, shown, due }`, `due` the moment the picture stands for.

Vertical sync refuses nothing since the vsync piece (below): with it on, every Present goes at sync
interval 0 too.

**The schedule: never more Presents than the display shows** (`Pace::next`, one rule, pure,
unit-tested on simulated timelines). Before it a picture went one interval after the last Present
of anything, and the frame's own Present came whenever its tail ended: at 30 frames a second on 75
Hz the frame, a picture 13.3 ms after it, another at 26.7 ms and the frame's next Present 6.7 ms
after that, 90 Presents a second on a display of 75 (under mailbox one wasted picture a frame,
under FIFO a queue). The rule now, no two Presents' moments nearer than an interval, the frame's own
counted (and, since "Frames at their slot", with the frames slower than the display, the frame's
own first showing one of the slots, so only the first rule below holds there):

- each picture stands for a moment (its slot): one interval after the last Present's moment (a
  frame's Present returned, or the last picture's moment), so the pictures keep the display's
  cadence and do not drift by their own lateness. A picture asked up to a millisecond after its slot
  stands for the slot (the stream's thread wakes in whole milliseconds); one asked later stands for
  its own moment, and the next is an interval after it;
- the frame's own Present is expected at its screen image's moment by patch 255's schedule (the
  limiter's next step) plus its tail, the longest of the last four frames' (from the screen image
  after the wait to the Present's return, measured in `Pace`). A picture whose moment is less than
  an interval before that is not drawn (`FrameNear`): its slot is the frame's. Less 1/16 of an
  interval: room for the display's and the frames' clocks' small difference (30 frames a second on
  59.94 Hz leave 16.65 ms for an interval of 16.68) and the tail's jitter; so the Presents a second
  can pass the display's rate by at most 1/15, only for frame rates within that of the display's
  over a whole number;
- a late frame leaves no hole but its own: when its screen image's moment passes and it has not
  come (the render thread still between frames), the pictures go on an interval apart; its Present,
  when it comes, may then be nearer than an interval to the picture before it (the one pair a late
  frame makes);
- with no limit (no `SKHID_FRAME_WARP_LIMIT`, the Settings' limit off, Vertical sync off) the
  frame's Present is not known, and only an interval since the last Present's moment holds: the
  frame's Present may come nearer to a picture, and the Presents a second may pass the display's
  (30 frames of 33.3 ms on 75 Hz: two pictures a frame, 90 a second, as before). Path: Vertical
  sync or a limit (the frames then have a schedule), or step two of the vsync limit (a presenting
  thread that owns the display's cadence).

What it gives with every frame presented at once (`cargo test -p patches frame_warp::show`, the
timelines of `show.rs`' tests: the stream's packets every millisecond, its armed wake in whole
milliseconds, the frames held by `frame_limit::step` at their screen images, a tail of 1.5 ms, a
picture 0.3 ms on the render thread; a short scene of 5 ms, the render thread in the limit's wait,
and a long one, in its draw calls; the rule still holds as it is for frames presented at once, and
"Frames at their slot" gives the same timelines with the frames held):

| Frames a second | Display | Presents a second | Pictures a frame | Shortest gap | Longest gap before a picture | Longest before a frame |
|---|---|---|---|---|---|---|
| 30 | 60 Hz (16.67 ms) | 60.0 | 1 | 15.4 ms | 17.9 ms | 16.2 ms |
| 30 | 75 Hz (13.33 ms) | 60.0 | 1 | 13.8 ms | 14.6 ms | 19.6 ms |
| 30 | 144 Hz (6.94 ms) | 120.0 | 3 | 6.0 ms | 8.2 ms | 12.2 ms |
| 30 | 240 Hz (4.17 ms) | 240.0 | 7 (6.98) | 2.9 ms (3.3 with the long scene) | 5.5 ms | 3.9 ms |
| 40 | 60 Hz | 40.0 | 0 | 25.0 ms | - | 25.0 ms |
| 40 | 75 Hz | 40.0 | 0 | 25.0 ms | - | 25.0 ms |
| 40 | 144 Hz | 120.0 | 2 | 7.0 ms | 7.8 ms | 10.2 ms |
| 40 | 240 Hz | 240.0 | 5 | 3.2 ms | 5.0 ms | 3.2 ms |

(390 frames each after the first 10; the short and the long scene the same but for 30 on 240.) The
tests hold, for each: Presents a second at most the display's (as the simulation's whole-microsecond
interval has it: 30 frames of 33,333 us on 240 Hz make 240.002 against its 240.04), no gap shorter
than an interval less 1/16 of it, the render thread's lateness (a millisecond and 75 us) and a
picture's 0.3 ms, no gap ending at a picture longer than an interval and those, none ending at a
frame's Present of two intervals. At an even ratio a picture fills each interval the frames leave
(30 on 60: one; 30 on 240: seven); in between, the interval before the frame's Present has no new
picture (40 on 60 and 40 on 75: the frames alone, 40 Presents a second, a gap of 1.5 and 1.9
intervals; 30 on 75: one picture, 60 a second): two pictures there would be nearer than an interval
to each other or to the frame. The shortest gaps under an interval are a picture asked up to a
millisecond after its slot, and at 240 Hz the last picture before the frame's Present, its slot an
interval less 1/16 before it (2.9 ms there). A frame of 50 ms in the 33.3 ms schedule (every 20th,
30 on 75 Hz): 61.6 Presents a second, the shortest gap 5.6 ms (each late frame's Present after the
picture before it, the only gaps under an interval), the longest before a picture 19.0 ms (the slot
the late frame was to take, then the pictures again from its screen image's moment). No limit
(frames of 33.3 ms on 75 Hz): 88.4 Presents a second, two pictures a frame, the shortest gap 6.0 ms
(the frame's Present after the second picture), as before the rule.

**Frames at their slot** (`show::FrameShowing`, `Pace::finished`; what the spec's first draft meant
by "the game's own Present is replaced by publishing the layers"). With every frame presented at
once its Present lands off the display's grid and takes a slot on each side: 40 frames a second on
60 or 75 Hz got no picture at all, 30 on 75 got 60 Presents of 75. Now, while the pictures run and
the game draws slower than the display, a finished frame is published as before but not
presented: its first showing is the schedule's next slot, a picture of it turned to the newest
reading then, as any picture. So every Present, a frame's first showing included, is an interval
after the last.

- **Which frames** (one pure rule at each frame's tail end, `on_game_present`, `Pace::finished`):
  the frames' interval, the median of the last eight tail ends (a slow frame or a pause among them
  moves it not), against the display's interval (`FrameShowing::next`): at their slot once the
  frames come 1/16 of an interval slower than the display, at once again at 1/64 of it (the
  hysteresis: a game near the display's rate does not change at every frame). And only a frame a
  picture can show: the pictures running, its own picture turned, the window at the layers' size,
  the screen's last Present a turned one; any other frame goes at once, and the showing with it
  (the next frame takes its slot again by the rate's rule). So at once, as before: a game at or
  above the display's rate (Vertical sync's hold at its rate; a game faster than the display, tearing
  allowed: every frame at once), the lobby, the menus and a fixed view, the loading screens'
  Presents (never a frame's), the first frame after a resize (the layers made again, none
  published), the layers lost, `SKHID_FRAME_WARP_PICTURES=off`, the first eight frames.
- **How a frame is held**: the chain's member at `render_output.present` (order 7) decides; a member
  of ours at `render_output.swap_present` (0x3CF905, order 0, before patch 275's, now order 1)
  skips the swap chain's Present of a held frame: the real context flushed (ID3D11DeviceContext::Flush,
  what the Present would have done: its commands reach the GPU, so the event query ended before it
  completes and the picture that shows the frame is not refused for a busy GPU forever), EAX S_OK,
  the exit `presented` 0x3CF910. renderer::render then goes on as after any Present.
- **Everything that hangs on the game's Present** happens once a frame, at the frame's tail end (its
  Present called) as before: patch 83's window check, 125's window report, 152's F11 screenshot
  (the back buffer holds the whole composed frame then), 255's step (at the screen image with the
  pictures), 285's stamps, 422's stamps (its "Present called" and "returned" are the held frame's
  tail end), the GPU's query ended; `renderer.presented`, `present_ok`, `present_kept`; the
  r_gpu_sync query's End after the Present, as before. The layers publish the frame at
  `present_kept` (from then on the moment is "between frames": no picture of the frame before can
  follow, every picture is of the new one, and the first one is its showing); `presented` takes it
  as held (`PaceEvent::Held`): the schedule armed for its slot whatever the mouse
  (`Armed::Frame { due }`: the stream's thread raises at `due` with or without a move, told at once
  by the render thread's message), and its record in the shown ring left unreturned (never on
  screen: the click split finds the picture that was on screen; the picture showing the frame has
  its own record). Patch 349's pairing counts `end_frame_logic`, not the Present, and the render
  thread does not wait (below): the logic's lead and the frames' numbers are as before.
- **The render thread does not wait for the slot.** It returns at once and the next check point
  shows the frame: a draw call of the next frame's scene, the wait for the logic or the limit's wait
  (all woken by the stream's raise at the slot). A wait at the frame's end (a wakeable wait of at
  most an interval) would add up to an interval to every render-thread-bound frame: at 30 frames a
  second on 75 Hz a 33 ms frame up to 46.7 ms, 40 on the mean wait: 30 down to about 25 a second; the limiter's schedule
  could absorb it only when the frames are held by it, and a game that is render-thread-bound is
  exactly the one the pictures are for. So the showing's moment is the check point's: the stats'
  "drawn after due" (a millisecond or two in the waits in the first feel test, up to the scene's
  longest stretch without a draw call at draw calls) and the GPU's condition (a held frame is shown
  once the GPU has done it: asked again each millisecond).
- **A slot in the frame's tail.** No picture can be drawn from the limit's last spin before the
  screen image (1 ms, 2 with Sleep) to the frame's publishing; a slot that falls there is the frame's
  first showing at the publishing, and stands for its slot (the schedule kept): the gap before it up
  to an interval, the spin and the tail, the next that much shorter. Path: the limiter placing the
  screen images between two slots (with the frames at their slot the grid is known), or step two.
- **A frame never shown**: one held and replaced before its slot came, by the next frame (held or
  at once) or a loading screen's Present: only when the next frame ends within an interval of it (a
  game speeding up past the display, before the median says so). Counted (the stats' seventh line);
  nothing pairs on a held frame's own Present (its shown-ring record stays unreturned, patch 422
  pairs by the frame's number at `present_ok`, which it reaches).
- **The price**: the world's content (everything the frame drew: other players, animations, the
  gun) reaches the screen up to an interval later than at once, plus the check point's lateness;
  the turn none (the showing is turned at the slot to the newest reading). The most, by the display:
  16.7 ms at 60 Hz, 13.3 at 75, 6.9 at 144, 4.2 at 240; the mean, about half of it where the
  frames' and the display's rates are not whole multiples, and near nothing where they are (the
  frame then ends just before a slot each time: 30 on 60 or 240, 40 on 240). The table below.

The timelines again (the same simulation, 390 frames each after the first 10, a short scene and a
long one), at once (the rule before) against at their slot, the world's age at its first showing
from the frame's screen image (at once its tail, 1.5 ms):

| Frames a second | Display | At once: Presents a second | At their slot: Presents a second | Longest gap | Held, never shown | Wait for the slot, mean / worst | World's age at its first showing, mean / worst |
|---|---|---|---|---|---|---|---|
| 30 | 60 Hz | 60.0 | 60.0 | 17.1-17.5 ms | 389, 0 | 0.34 / 0.35 ms | 1.8 / 1.9 ms |
| 30 | 75 Hz | 60.0 | 75.0 | 14.3 ms | 389, 0 | 3.9 / 7.9 ms | 5.4 / 9.4 ms |
| 30 | 144 Hz | 120.0 | 144.0 | 8.8-9.6 ms | 389, 0 | 1.6-2.1 / 4.6-5.5 ms | 3.1-3.6 / 6.1-7.0 ms |
| 30 | 240 Hz | 240.0 | 240.0 | 6.1 ms | 389, 0 | 0.34 / 0.35 ms | 1.8 / 1.9 ms |
| 40 | 60 Hz | 40.0 | 60.0 | 17.2 ms | 389, 0 | 4.6 / 8.8 ms | 6.1 / 10.3 ms |
| 40 | 75 Hz | 40.0 | 75.0 | 14.6-16.6 ms | 389, 0 | 3.9-5.1 / 10.8 ms | 5.4-6.6 / 12.3 ms |
| 40 | 144 Hz | 120.0 | 144.0 | 8.6-9.6 ms | 389, 0 | 1.2-2.1 / 3.8-4.8 ms | 2.7-3.6 / 5.3-6.3 ms |
| 40 | 240 Hz | 240.0 | 240.0 | 5.6-5.8 ms | 389, 0 | 0.35 / 0.35 ms | 1.9 / 1.9 ms |
| 60 | 75 Hz | 60.0 | 75.0 | 14.3 ms | 389, 0 | 5.9 / 11.4 ms | 7.4 / 12.9 ms |
| 60 | 144 Hz | 120.0 | 144.0 | 8.5-9.9 ms | 389, 0 | 1.6-2.2 / 4.7-5.5 ms | 3.1-3.7 / 6.2-7.0 ms |

The tests hold: the display's Presents a second within a hundredth whenever the mouse moves (it
always does in the simulation), no gap longer than an interval, the render thread's lateness (a
millisecond and 75 us), a picture's 0.3 ms and, where a slot fell in the limit's spin or the tail,
those (1 ms and 1.5 ms); no frame never shown; every frame after the first ones at its slot; no
wait over an interval and the lateness. 60 frames a second on 60 Hz (the frames at the display's
rate) and 100 on 75: every frame at once. A frame rate crossing the display's (no limit, 50 frames a
second, 100, 50 again, on 75 Hz): three changes of showing (at their slot, at once, at their slot),
one frame never shown (the last of the 50, replaced 10 ms later by the first of the 100, before its
slot), each frame's first showing after its tail's end and before the next frame's, none shown
twice.

**The trigger** (an event, no poll, no timer thread). The render thread publishes after each
Present the schedule the stream's thread needs, `Armed::Closed` or `Armed::Open { shown, due }`
(the reading on screen and the schedule's next moment, `Pace::next`, the frame's own Present
counted: open only after a turned Present of a turnable frame), or `Armed::Frame { due }` (a frame
held for its slot: due at `due` whatever the mouse does), in three atomics (`ArmedCell`: no lock, no spin;
a read across a write makes one wrong hint, never a picture). The stream's thread (patch 419), after
each read of its queue, asks `trigger(newest, now)`: a move since `shown` at or past `due`
raises the device context's byte and sets the show's event (an auto-reset one) at once; before
`due` it arms its own wait's timeout for `due`; else nothing. Its wait became
MsgWaitForMultipleObjectsEx (no handles, QS_ALLINPUT, MWMO_INPUTAVAILABLE, the timeout in whole
milliseconds rounded up) and PeekMessageW (PM_REMOVE) until the queue is empty, in place of
GetMessageW: the same queue read whole, each packet stamped as it is taken, a WM_QUIT or a failed
wait ending it as before. After a Present that leaves a move newer than its reading (it came
during the picture or the frame's tail), the render thread posts the stream's thread a message of
its own (WM_APP + 420h) so it looks again and arms. So the last move of a turn is shown one
interval after the last picture, not at the next frame. The schedule is closed while no picture can
be drawn or one is being presented: from a frame's screen image (after the limit's wait) to its
Present's return (the tail), and from a picture's draw to its Present's return; so the stream's
thread never raises on a schedule the render thread has already moved on from (the first feel
test's cascade, below).

**Where pictures are drawn:**

- **At the game's draw calls** (`show::on_due`, from patch 423's `on_due`): on the render thread
  the byte is lowered first, then a picture asked for; `NotYet` leaves the byte low and posts the
  stream's thread its message, so it arms for the moment and raises the byte then (no draw call
  asks again before it: the first build raised the byte again at `NotYet`, and every draw call
  of the frame asked, 56 a frame in the first feel test). On another thread (a bake's) the byte
  is left raised and counted.
- **In the wait for the logic's commands** (`render_channel.wait`, 0x2135D, patch 286's site with a
  member of ours after its stamp (orders 0 and 1, ours gated by `Pictures`), exit `waited`
  0x213A1, the join the wait argument 0 jumps to from there). While the pictures run, and the wait
  argument (ESP's +14h) is set, the whole wait is ours, from its start: in place of its 64 yields
  (SwitchToThread, Sleep(0) when it ran nothing: on a busy machine tens of milliseconds with no
  wake for a picture) and its threading::event::wait 0xED210 of 16 ms. The same wait: a poll of the
  channel's event (event::wait polls it [0A7A978h] times, 5; one here), then WaitForMultipleObjects
  on the channel's event and the show's, any, until 16 ms from the wait's start; the producer sets
  the event whenever it pushes into an empty queue (owner_push_back 0x1F2EF..0x1F2FB), which is what
  both the yields' test and the game's wait wait for; the task pool told before each blocking call and after it as event::wait
  tells it (`on_current_thread_locks` 0x10D250 / `unlocks` 0x10D300, EDI the pool [0A86730h], when
  [0A86734h] is set and `current_thread_index` 0xE3BC0 is not -1: new engine rows and re-kit ABI
  rows). At the show's event, or at the moment a picture said it will be due, a picture is asked
  for and the wait goes on to the same end. The game's own wake-up is unchanged: the channel's
  event is the first handle, so it wins when both are set, and is reset exactly as by the game's
  WaitForSingleObject (an auto-reset event by the wait it satisfies; neither wait resets a
  manual-reset one); the timeout ends 16 ms after the wait began, as the game's; the only change
  is a picture under way when the commands come, which delays the return by the rest of that
  picture (its time on the render thread, measured below), and the yields' busy test replaced by
  the event (commands that come during the first moments are taken at the event's wake, not at a
  yield's return). render_process_commands' result is the game's (the join's registers are the
  site's, as the wait argument 0's jump leaves them).
- **In the frame limit's wait, now at the screen image** (`show::before_screen_image`, the first
  thing of patch 420's `screen.warp`). Patch 255's wait right before the swap chain's Present is
  inside the frame's tail: the back buffer holds the composed frame, so no picture can go there,
  and a frame limit of 30 would show 30 pictures. While the pictures run, a frame's step of the
  same schedule (`frame_limit::step_at_screen_image`, `Stepped::AtScreenImage`) is taken at its
  screen image, between two frames; its Present takes none (`Stepped::at_present`); a Present with
  no screen image before it (a loading screen's) steps at the Present as before. The wait is patch
  255's Sleeper (its high-resolution timer, else Sleep at 1 ms) woken by the show's event too
  (`Sleeper::sleep_until_woken`: WaitForMultipleObjects on the timer and the event, the timer set
  at each turn for that turn's moment: the next asked one or the system part's end, so a signal left
  on it, or one that comes early, only makes a turn more); pictures are
  drawn only in its system part, never in the last 1 ms (2 ms with Sleep) it spins to the moment.
  Both waits ask for a picture only at the show's event or once the moment a picture named has
  come (`show::asks`: a system timeout that answers early waits again for the rest).
  What changes for the game's frame: its Present follows the frame's tail at once (Scaleform, the
  layers, F11) instead of the limit's moment: later by the tail's time, the cadence the
  schedule's; and its own turn reads the mouse after the wait, so the frame on screen is no older
  for the limit (Input timing: the frame's picture's reading up to a limit's period newer). The
  limiter's time in `frame_limit::waited` (patch 285) leaves the pictures' own time out.
- **The r_gpu_sync wait after the Present** (event_query::wait 0x3CF4B0, GetData in a loop) is not
  woken. It waits for the query ended after the frame before; the frame just presented is still the
  GPU's then, and a picture's Present would wait for it (DXVK) or queue behind it (Windows) and show
  a reading older than one drawn once the GPU is done, which the GPU's condition refuses. The first
  picture worth drawing comes after this wait, at the next frame's draw calls or in the waits
  above. (GetData is not a `due` slot of patch 423's table.)
**How every Present is shown** (the vsync limit's step one; `show::Presentation`, one enum). A
blocking vsync Present cannot be woken: before this piece, with the game's Vertical sync on, no
picture was drawn. Now, while the pictures run (from patch 420's start to a stand-down), every
Present of the game's swap chain goes at sync interval 0: the frame's own (`render_output.present`,
the chain's last member sets EAX, the interval present chose at 0x3CF8E0..0x3CF8F9, to 0 right
before `push eax` 0x3CF90C; +E8h keeps the game's own, which patch 285's readout reads), a loading
screen's, and every picture's. Vertical sync then chooses how a Present is shown, not whether it
waits, decided once at the start (patch 83's, before the device: user.cfg's `r_vsync`, the
renderer, DXVK's Tear-free; `Presentation::of`):

| Vertical sync (user.cfg at the start) | Renderer | `Presentation` | DXVK given | Windows' DXGI | The game's frames |
|---|---|---|---|---|---|
| on | any | `Vsync`: tear-free | `dxvk.tearFree = True` (mailbox at interval 0) | patch 275's flip model, no tearing flag (the compositor shows whole pictures, the newest replacing a queued one) | held to the display's rate by patch 255, as vsync held them, unless a lower limit is set |
| off | DXVK with "Tear-free with vsync off" | `TearFree` | `dxvk.tearFree = True` | - | free (the limit's) |
| off | other | `Tearing`: tearing allowed | no `dxvk.tearFree` (immediate at interval 0) | the flip model, DXGI_PRESENT_ALLOW_TEARING where it was made with it | free (the limit's) |

- **DXVK.** Patch 83's DXVK gets `dxvk.tearFree` in `DXVK_CONFIG` (`VulkanOptions::given`, the
  `dxvk: SKHID_FRAME_WARP=on: ...` line says it); a DXVK the game did not load (a Wine prefix's,
  every Linux player's and the local test clients') gets `dxvk.tearFree = True` added to the
  process's `DXVK_CONFIG` (the player's own kept before it) at the same start, when the
  presentation is tear-free (`dxvk: SKHID_FRAME_WARP=on with Vertical sync: DXVK_CONFIG "..."`);
  on Windows' own Direct3D nobody reads it. DXVK's rule (`dxvk.tearFree` True: MAILBOX at interval 0,
  FIFO where the surface has no mailbox; Auto: IMMEDIATE, else MAILBOX, else FIFO; at interval 1
  FIFO): a surface with no mailbox makes every Present wait for the display (the stats' "a
  picture's time on the render thread" near an interval says it).
- **Windows' DXGI.** Patch 275's flip-model swap chain (two buffers, FLIP_DISCARD) is made in every
  run with the pictures, not only a borderless one started fullscreen: in a borderless run with
  tearing where the system has it (a start in a window too), in an exclusive run without
  ALLOW_TEARING (DXGI refuses DXGI_PRESENT_ALLOW_TEARING in exclusive fullscreen, so the flag never
  goes there). Each Present at interval 0 has the tearing flag only with `Tearing` and a swap chain
  made with it; after each, the backend's slot 0 marked changed (patch 275's rebind). The engine's
  bit-blit swap chain (one buffer, DISCARD) is made only where the flip model is refused (Windows
  before 10).
- **What changes for a player who had exclusive fullscreen** (the warp on, Windows' DXGI): the same
  exclusive fullscreen (the engine's SetFullscreenState at the start, at Settings and after Alt+Tab,
  its minimize at a focus loss: patch 275's window hooks act only in a borderless run), on a
  flip-model swap chain of two buffers in place of the bit-blit one (one more back buffer of the
  window's size: 14.7 MB at 2560 x 1440), every Present at interval 0 without the tearing flag,
  the back buffer bound again after each, ResizeBuffers with the swap chain's own buffer count (2)
  and flags (0).
- **Not known, needs a Windows run:** what a flip-model Present at interval 0 without the tearing
  flag does in exclusive fullscreen. Read, not run: IDXGISwapChain::Present documents interval 0
  as "the presentation occurs immediately, there is no synchronization", and an exclusive
  fullscreen has no compositor to wait for a refresh, so it LIKELY tears. The outcomes: whole
  pictures, the newest replacing a queued one (as in a window): exclusive fullscreen is as good as
  borderless; tearing (a tear line in a turn with Vertical sync on), or a Present that waits for
  the display (the stats' "a picture's time on the render thread" near an interval): the warp needs
  borderless on Direct3D 11 (path: the warp's runs take patch 275's borderless window for their
  fullscreen). The stats' line `presented tear-free, ...` states what was asked, not what DXGI
  did; PresentMon's presentation mode does.
- **Not in a run:** a change of Vertical sync in Settings applies at the next start while
  `SKHID_FRAME_WARP=on` (DXVK takes its present mode's preference once, at its device; the line at
  the start says so). Path: on Windows' DXGI the flag could follow the setting at each Present;
  under DXVK a change needs its device made again, a restart.
- What a player with vsync gets: the pictures between frames (as with vsync off), each shown whole
  at the display's next refresh, never waiting in Present; the frames held to the display's rate
  by patch 255's timer in place of the display's blocking Present (the same rate, a free-running
  phase: a frame at 59.9 against 60 shows one picture twice in some seconds, as any limit without
  vsync). With a variable-refresh display, `Tearing` (vsync off) is the setting that lets each
  picture show when it comes.

**Never** a picture inside the frame's tail, on another thread, of a fixed view, after a loading
screen's Present until the next frame, while the window is minimised or resized, or after the
device was lost (the layers stand down and publish nothing; a picture's Present that fails stands
the pictures down; the Presents then go at the game's own interval again). The show is one enum,
`Show<K> { Off, Unmade, Running { kit, pace, tally }, Lost(Lost) }` (K the kit, `ThreadBound<Kit>`),
its transition `Show::step(event)` total over `Started`, `Made`, `Refused`, `Failed`, `Pace(..)`.

**The display's interval** (`vostok::frame_show::display_changed`). MonitorFromWindow (the game's
window, MONITOR_DEFAULTTONEAREST), GetMonitorInfoA (MONITORINFOEXA: the device's name),
EnumDisplaySettingsW (that name, ENUM_CURRENT_SETTINGS): dmDisplayFrequency, the current mode's whole
Hz (59 for a 59.94 Hz mode); then the exact rate of the same mode where the system's display
configuration has it: QueryDisplayConfig (QDC_ONLY_ACTIVE_PATHS, at most 16 paths and 32 modes), the
path whose source's GDI name (DisplayConfigGetDeviceInfo, DISPLAYCONFIG_SOURCE_DEVICE_NAME) is the
monitor's, its target mode's vertical sync frequency (DISPLAYCONFIG_VIDEO_SIGNAL_INFO's vSyncFreq,
e.g. 60000/1001), else the path's refreshRate; taken only within a hertz of the whole one (`Rate::exact`:
another path's rate is not taken), else the whole one; 0 or 1 (the hardware's default) is not told:
60. Read at every Present of the game's while the pictures may run, done again when the window's
monitor or the back buffer's size changed (a move to another monitor, a resolution or fullscreen
change); a refresh rate changed in the system at the same size and monitor is seen at the next such
change (not watched). The interval is 1 s over the rate: exact where read (16.683 ms at 59.94 Hz);
the whole number is 1.6 % long for a 59.94 Hz mode (a refresh in about 60 without a new picture),
never short. Wine (its source, master, 2026-12-20): QueryDisplayConfig answers the current mode's
dmDisplayFrequency over 1, the path's refreshRate and the target mode's vSyncFreq alike (win32u
`sysparams.c`, `set_path_target_info`, `set_mode_target_info`), and its Wayland driver makes
dmDisplayFrequency the output's millihertz rounded to the nearest hertz (winewayland `display.c`,
`populate_devmode`: `(refresh + 500) / 1000`). So under Wine the rate is a whole number, the line
says `60.000 Hz (QueryDisplayConfig's)` for a 59.94 Hz output: the interval 0.1 % short, one
Present more than the display shows in about 17 s (under mailbox a picture replaced; under FIFO a
wait of a refresh then). With a variable refresh rate the mode's rate is the most the display allows, so the
pictures come at most at that rate and each is shown when it comes (interval 0 within the range).

**A picture** (`vostok/frame_show.rs`, `Kit::draw`, then `present`):

- the state saved; the back buffer's view (+D0h) the one target, no depth-stencil, the viewport the
  layers' HUD size, our rasterizer state (solid, no culling, no scissor), no input layout, a
  triangle list, our vertex shader (`shaders/sm_4_0/frame_picture.vs`: a triangle over the target
  by SV_VertexID with TEXCOORD0, present.ps's input as the screen image's quad gives it), no
  geometry shader, our pixel shader: `shaders/sm_4_0/present.ps` itself, compiled a second time by
  `shaders/frame_picture.sh` with the pack's compiler and flags (`/Zpr /O3 ps_4_0`, the bytes the
  pack's: 39,144; t0 the picture, t1 its depth, s0, b0), our constant buffer (48 bytes, the warp's
  rows, UpdateSubresource), s_accumulator's sampler as register_samplers makes it (0x157937:
  MIN_MAG_MIP_POINT, CLAMP), t0 and t1 the published set's picture and depth, no blending; one
  draw of 3 vertices;
- the published set's multiply layer (when something multiplied) and HUD copy laid over by the
  layers' own draw (`Made::lay`, which the frame's lay-over now calls too);
- the GPU's event query ended; the state set again;
- the record in the shown ring as a frame's own (`Showing::Turned { mark, turn, look }` of the
  newest mark), the Present (IDXGISwapChain at +CCh, sync interval 0, DXGI_PRESENT_ALLOW_TEARING
  with the `Tearing` presentation where patch 275's flip-model swap chain was made with it
  (`borderless::picture_present`); after it the backend's slot 0 marked changed,
  as patch 275 does after a flip Present, which leaves the back buffer unbound: patch 275's and
  Windows 11's own for a windowed game), the record's return with the stream's newest Seq then; the
  schedule published; a failed Present (bit 31: removed, reset) stands the pictures down.

A picture's Present is not the game's: patch 255 does not limit it, patch 285 and 422 count no
frame for it, F11 and the capture tool see none (they read the back buffer in a frame's tail, where
no picture is). The r_gpu_sync query's End still follows the game's Present (a picture is never
between them: the tail, and the wait after it, have none).

**DXVK** paces every Present it is given, a picture's too: with `SKHID_FRAME_WARP=on` it is given
neither `dxvk.maxFrameRate` nor `dxvk.latencySleep` (`VulkanOptions::given`, one log line), and
patch 255 limits the game's frames under DXVK too (`own_frame_limit`); `dxvk.tearFree` it is given
whenever the presentation is tear-free (above). The Settings' "Reduce input lag" still sets the
engine's lead (patch 349).

**What DXVK did in the first feel test** (its log, the local client's standard error: the Wine
prefix's DXVK 2.7.1, not the 3.1.1 we ship; NVIDIA 620.85 with VK_EXT_swapchain_maintenance1 and
VK_EXT_surface_maintenance1): one `Presenter: Actual swapchain properties` in the run's 41 minutes,
at its making, `Present mode: VK_PRESENT_MODE_FIFO_KHR (dynamic: yes)`, and none again: the Vulkan
swap chain was never made again, though the pictures presented at interval 0 (vsync off). DXVK
prints a present mode only when it makes its swap chain; with dynamic present modes it switches the
mode per Present without a line. So either the surface had neither IMMEDIATE nor MAILBOX (every
Present FIFO), or each Present at interval 0 switched to IMMEDIATE (its rule with Tear-free Auto)
without a new swap chain; which, the log does not tell (no Present waited: a frame's Present called
to returned 0.03 to 0.25 ms in the windows' means, a picture's whole time on the render thread 62
and 81 us mean in the two windows with pictures, 1.07 ms the worst; but at those rates FIFO would
not wait either). The spec's guess, a swap chain made again at each change of the interval, is not
what this DXVK did. Why FIFO at the making is not settled either: the first Present's interval
(renderer::render passes the scene's flag, +9B769Fh of the scene, which `scene::scene` takes from its
caller at 0x14FA65: a scene asking for vsync is possible, not read which) or DXVK's own default
before its first Present's interval. A run shows the mode again whenever DXVK makes its swap chain
again: after Alt+Tab or a resize; MAILBOX there, with Vertical sync on, is the tear-free mode at
work, FIFO there a surface without a mailbox.

**The GPU's condition, and what a picture costs.** On the GPU a picture is one draw of present.ps at
the output's size (a texel a pixel at 100 %, the 5x5 cubic above; on the first person's edge the
walk's up to 26 depth loads), up to two blends of layers of the output's size, a Present. When the
GPU is the limit, Windows' DirectX 11 queues up to 3 Presents (a Present blocks once 3 are queued)
and DXVK's frame latency of 1 makes a Present wait for the one before on the GPU: a picture would
then hold the render thread in its Present for the frame's GPU time, or put a picture between the
game's queued frames. So the query ended before every Present (the game's at its chain's last
member, `render_output.present` order 7; a picture's before its own) is asked with
D3D11_ASYNC_GETDATA_DONOTFLUSH before a picture is drawn: one is drawn only when the GPU has done
every Present, so its Present never waits behind a frame and never queues ahead of the game's next
frame. A GPU-bound game therefore gets few pictures; each still costs the GPU its draw (it goes
between the next frame's draws), so under a GPU limit the frame rate falls by about the pictures'
GPU time a frame: not measured, and no cap beyond this condition (the stats' pictures a second
against frames a second, run with and without the switch, say whether one is needed). On the render
thread a picture costs the state's save and set (some 30 context calls each way), some 20 calls,
a GetData, an UpdateSubresource and the Present: measured by the stats below.

**The stats** (with `SKHID_FRAME_WARP_STATS=1` too; every 1000 of the game's frames, beside patch
422's lines; six lines, each under the log's 512 bytes):

```
frame warp pictures: <n> frames in <ms> ms (<f> a second) and <p> pictures between them (<q> a
second): <d> at draw calls, <c> in the wait for the logic, <l> in the frame limit's; a picture's
mouse reading to its Present called <mean> us (median <m>, p99 <p>, worst <w>); a picture's time on
the render thread <...>
frame warp pictures: drawn after due at draw calls <...>, in the wait for the logic <...>, in the
frame limit's <...>
frame warp pictures: not drawn: the mouse still <n>, not yet due <n>, the frame's own Present near
<n>, in the frame's tail <n>, the GPU busy <n>, another thread <n>, the view fixed <n>, no frame <n>,
a loading screen <n>, minimised <n>, resized <n>, no layers <n>
frame warp pictures: asks not drawn at draw calls <n> not yet, <n> refused; in the wait for the
logic <n> not yet, <n> refused; in the frame limit's <n> not yet, <n> refused; the stream's thread
raised <n>, armed <n>, raised at its armed moment <n>, looked again <n>
frame warp pictures: waits for the logic <n> (<ms> ms; woken <n> by the show, <n> at a due moment),
the frame limit's <n> (<ms> ms; woken <n>, <n>; <n> ended before a picture was due); a frame's
Present to its next screen image <...>, the limit's wait <...>, the screen image to its Present <...>
frame warp pictures: presented <how>, every Present at sync interval 0; <n> Presents in all (<p> a
second) on a display of <hz> Hz; the shortest gap between two <g> us, <u> under one interval (<i> us)
frame warp pictures: frames shown <at their slot | at once> (their median <f> us apart, the display's
interval <i> us); at once <n>, at their slot <n>, waited <...>, never shown <n>
```

(one line each in the log; wrapped here.) "Due" is the later of the picture's moment (the schedule's
slot) and the first move after the reading on screen (the stream's ring); the spans are in 0.1 ms
bins to 25.6 ms, the worst exact. "Not drawn" counts each ask that did not draw (a check point, a
wake), and the fourth line splits them by place ("not yet" there counts both kinds of waiting for the
schedule); "the frame's own Present near" are the asks whose slot the frame's Present took (about
one a frame where the frames leave no whole interval before their Present). The fourth and fifth
lines say where the render thread was: the stream's thread's raises (each a byte raised and the
event set), its arms and those that fired, its looks at the render thread's message; each wait's
count, time and wakes ("ended before a picture was due": a wait that ended before the schedule's
next moment at its start, so none could be drawn in it); a frame's parts: from its Present's return
to the next screen image (the scene: draw calls, the wait for the logic, any other work), the
limit's wait, the tail. The sixth says how the Presents went: the presentation (`tear-free, the
frames held to the display's rate (Vertical sync)`, `tear-free (DXVK's Tear-free with vsync off)`,
`tearing allowed (Vertical sync off)`), every Present of the window (the frames', the pictures', a
loading screen's) at its call, a second against the display's rate (three decimals when exact), the
shortest gap from one Present's call to the next and how many gaps were under one interval (a late
frame's pair; a picture asked within the schedule's millisecond of slack after its slot, or the
1/16 of an interval a picture may come nearer the frame's Present, make gaps a little under one; with
the frames at their slot, a slot in the limit's spin or the frame's tail the gap after it). Held
frames' showings are pictures there, and a held frame's own Present is none. The seventh says how
the game's own frames reached the screen: the showing now and the frames' interval it is decided
from (`not yet measured` before eight), the window's frames presented at once, those shown at
their slot with their wait (a held frame's tail end to the Present that first showed it), and those
never shown (held and replaced before their slot).

**The second step's number.** A device thread that plays the frame's recorded calls (the spec's
step two) is needed if pictures come late where the render thread works without a draw call or a
wait of ours: in the frame's tail (Scaleform, the layers) and in long stretches of CPU work between
draws. That shows as pictures a second clearly under the display's rate while the mouse turns
steadily and the GPU is idle (say under 90 %: 130 at 144 Hz), with "drawn after due at draw calls"
p99 over one interval (6.9 ms at 144 Hz) or "in the frame's tail" a large share of the asks. Pictures
on time in the waits and at draw calls (p99 a millisecond or two) mean step one suffices.

**Sites and rows.** `render_channel.wait` given its exit `waited` and its holds (EDI the channel,
ESP the frame) (sites_026g.tsv); `vostok::render::render_channel` `event_handle` +88h,
`vostok::render::render_commands_frame` `wait` +14h, `vostok::tasks::image` `pool_slot` 0xA86730
with `pool` and `running` (fields_026g.tsv); engine rows `engine_device_create_buffer`, `_sampler_state`, `_query`,
`engine_context_end`, `engine_context_get_data`, `engine_wait_for_multiple_objects`,
`engine_post_thread_message_w`, `engine_monitor_from_window`, `engine_get_display_config_buffer_sizes`,
`engine_query_display_config`, `engine_display_config_get_device_info` (dynamic), `engine_current_thread_index`
0xE3BC0, `engine_pool_thread_locks` 0x10D250, `engine_pool_thread_unlocks` 0x10D300; re-kit ABI
rows of the last two (abi.tsv, abi_inputs.tsv). frame_warp.toml: `on_logic_wait`
(`render_channel.wait`'s chain, order 1 after patch 286's 0), `on_game_present` (the Present's
chain, order 7) and `on_frame_swap` (`render_output.swap_present`, order 0 before patch 275's 1, its
exit `presented`), all gated by `Pictures`: off until the switch's start, off again when the
pictures stand down; patch 286's member returns the site's exit type now (it never takes the exit).
`engine_context_flush` (ID3D11DeviceContext+0x1BC, already a row) for a held frame; `layers::presenting`
the frame under way's record.

**The log.** `frame warp: pictures between frames: ready (...)` at the first published frame (or
`frame warp: no pictures between frames:` and why: a creation refused with its HRESULT, an export
missing, a picture's Present failed); `frame warp: every Present at sync interval 0 while the pictures
run, <how> (user.cfg's Vertical sync at the start and the renderer: ...)` at the start; `frame warp:
pictures paced to the display's <hz> Hz (QueryDisplayConfig's | EnumDisplaySettingsW's, whole),
<device>: at most one Present each <us> us` at each change of the display; `frame limit: <n> a
second before each Present (...) (SKHID_FRAME_WARP_LIMIT)`, or with Vertical sync `frame limit: one
frame each display interval, <us> us, before each Present (...) (Vertical sync with the frame warp's
pictures: ...)`; under DXVK `dxvk: SKHID_FRAME_WARP=on: DXVK paces no Present ...; every Present at
sync interval 0, dxvk.tearFree (its mailbox) | no dxvk.tearFree: <how>`, with a DXVK the game did not
load and a tear-free presentation `dxvk: SKHID_FRAME_WARP=on with Vertical sync: DXVK_CONFIG "..."`;
on Windows' DXGI patch 275's `swap chain (the frame warp's pictures, an exclusive run): flip-model swap
chain, 2 buffers, FLIP_DISCARD, no tearing flag` or `borderless: flip-model swap chain, ...`; with
`SKHID_FRAME_WARP_PICTURES=off` `frame warp: SKHID_FRAME_WARP_PICTURES=off: no pictures between
frames, each frame's own turn alone` (the A/B of the feel test: the limit's wait at the Present, the
game's own sync interval, the engine's swap chain in an exclusive run).

**The feel test** (a game run arranged with the owner):

- The build: this branch's exe with the pack `render-scale@6` (`@5` before the gun layer, `@4` before the margin; the frame's own turn needs it, and
  pictures need a turned frame): as "The first game run" above.
- The environment: `SKHID_FRAME_WARP=on`, `SKHID_FRAME_WARP_STATS=1`, and to emulate a slow PC
  `SKHID_FRAME_WARP_LIMIT=30` (or 40): patch 255 then holds the game's frames to 30 a second
  (the Settings' list has no 30), under DXVK too. Windows: `set` each in the `cmd` that starts
  `Skhid.bat`; local clients: the three before `run.py`. Vertical sync either way since the vsync
  piece (a run of each: below). The A/B: the same run with `SKHID_FRAME_WARP_PICTURES=off` added
  (the log says it): each frame's own turn alone at the same 30, the limit's wait at the Present as
  without the warp, the game's own sync interval.
- The log: `frame warp: on`, `frame layers: ready`, `frame warp: pictures between frames: ready`,
  `frame warp: pictures paced to the display's 144 Hz`, `frame limit: 30 a second ...
  (SKHID_FRAME_WARP_LIMIT)`, then every 1000 frames (33 s at 30) the seven `frame warp pictures:`
  lines: expected while turning, frames 30 a second and, the frames at their slot, the display's
  Presents a second (75 at 75 Hz, 144 at 144: each frame's first showing one of them; `in the frame
  limit's` most of the pictures if the limit holds the frames, `in the wait for the logic` if the
  logic does), the reading to Present a
  millisecond or two, a picture's time on the render thread under a millisecond, `drawn after due`
  a millisecond or two, `the GPU busy` few; the fourth line's "not yet" of the order of the
  pictures (not 56 a frame), the stream's raises about the pictures' count; the fifth line's waits
  adding up with the frame's parts to the frame (33 ms), "ended before a picture was due" few;
  the sixth line's Presents a second the display's (75 at 30 on 75 Hz; 60 and 90 were the rules
  before), the shortest gap near an interval (13 ms at 75 Hz), few gaps under one; the seventh's
  `frames shown at their slot (their median 33333 us apart, the display's interval 13333 us)`, at
  once a handful (the first frames after each loading screen), at their slot nearly a thousand,
  waited a mean of about 4 ms and at most an interval and a millisecond or two, never shown none
  (a few when the frame rate rises past the display's). A picture's time on the render thread far
  over a millisecond is a FIFO present mode holding it.
- **The frames at their slot, on screen**: at 30 or 40 frames a second the turn as smooth as with
  pictures between every two frames (no refresh without a new picture while turning); walking,
  other players and the gun's animations a little later than before (up to an interval: 13 ms at 75
  Hz) and as even; nothing jumping back at a frame's first showing (it is turned to the newest
  reading like the pictures around it). Wrong signs: a stutter once a frame (a frame's showing
  late: the seventh line's "waited" worst far over an interval, or "drawn after due" large), the
  world showing the frame before after a new one (a picture of an older frame), frames dropped
  (never shown many while the frame rate is steady), a frozen picture with the mouse still (a held
  frame not shown: its showing waits for no move).
- **The two presentations** (one run each, Vertical sync set in Settings and the game restarted:
  the presentation is the start's):
  - Vertical sync off: the start's line `frame warp: every Present at sync interval 0 while the
    pictures run, tearing allowed (Vertical sync off) ...`; the sixth line `presented tearing
    allowed ...`. A Wine prefix's DXVK: no `dxvk: SKHID_FRAME_WARP=on with Vertical sync` line, DXVK
    presents IMMEDIATE at interval 0 (tear lines in a fast turn are this mode's, not a fault).
  - Vertical sync on: the start's line `... tear-free, the frames held to the display's rate
    (Vertical sync) ...`, `dxvk: SKHID_FRAME_WARP=on with Vertical sync: DXVK_CONFIG "dxvk.tearFree =
    True"` (a prefix's DXVK) or `dxvk: SKHID_FRAME_WARP=on: ...dxvk.tearFree (its mailbox)...` (the
    game's DXVK), `frame limit: one frame each display interval, 13333 us ...` (with no
    `SKHID_FRAME_WARP_LIMIT`; with 30 the limit's `30 a second` line, the lower rate), pictures as
    with vsync off (before: none), the sixth line `presented tear-free, the frames held to the
    display's rate (Vertical sync) ...`. In DXVK's log after an Alt+Tab or a resize `Present mode:
    VK_PRESENT_MODE_MAILBOX_KHR` (FIFO there: no mailbox on that surface, and "a picture's time on
    the render thread" near an interval). On screen: no tear line in a fast turn, the turn as smooth
    as with vsync off; without `SKHID_FRAME_WARP_LIMIT` the frames at the display's rate as stock
    vsync held them (the first line's frames a second the display's, the HUD's FPS too).
  - On Windows' own Direct3D 11: `swap chain (the frame warp's pictures, an exclusive run):
    flip-model swap chain, 2 buffers, FLIP_DISCARD, no tearing flag` in a run without Borderless,
    `borderless: flip-model swap chain, ..., tearing allowed` with it; then in exclusive fullscreen
    with Vertical sync on, whether a fast turn tears (the "Not known" of "How every Present is
    shown": tearing there means the warp needs borderless on Direct3D 11), against the same in
    borderless and in a window; Alt+Tab out and back, a resolution change, as without the warp.
- Smooth: turning in the first person follows the hand at the display's rate, as at 144 frames,
  while walking, other players and animations step at 30; the HUD and the gun steady. Broken: the
  view jumping back at each frame (a frame shown with an older turn than the pictures before it),
  the world shaking or doubling, the HUD flickering or missing on some pictures, black or old
  pictures over a loading screen, the frame rate falling with the switch on (compare `30 a second`
  against the frames a second), a hitch when turning starts or stops, pictures over the lobby or a
  menu (a fixed view must show none).

**The first feel test (2026-12-19, Wine and DXVK, 2560 x 1440, the display read as 75 Hz,
`SKHID_FRAME_WARP_LIMIT=30`, vsync off).** The owner: "a lot of artifacts on sides and input still
feels delayed". The pictures almost never happened: in a window of 1000 frames (33.4 s, the mouse
moving in 877 of them) 58 pictures (3 at draw calls, 7 in the wait for the logic, 48 in the limit's
wait), against "not yet due" 55,839 asks (56 a frame) and "in the frame's tail" 1,113 (one a frame).

- What the code did (read; the counts fit it). The schedule the stream's thread raises by was left
  open through the frame's tail: the last Present before the tail was a frame's or a picture's
  more than an interval earlier, so each packet in the tail raised the byte and set the event.
  The tail's draw calls refused it (`InTail`, lowered: one a frame), and the last raise of the tail
  outlived the Present: at the next frame's first draw call the byte was up and the picture not
  due (the frame had just been presented), and `NotYet` raised the byte again at every draw call
  of the scene up to the screen image's draw (`InTail` again): 56 asks a frame, every one a lock
  and the published frame's borrow. That is the cascade; it drew nothing and it is fixed (the
  schedule closed in the tail and during a picture's Present; `NotYet` at a draw call leaves the
  byte low and tells the stream's thread to arm).
- What the counts say of the render thread: the cascade ran to the screen image in nearly every
  frame without reaching the moment a picture was due (13.3 ms after the frame's Present), so the
  scene was done before it; yet the limit's wait, which should have spanned that moment (the frame
  33.3 ms, its tail about 1.4 ms by patch 422's frames' own readings), drew a picture in 5 % of the
  frames, each on time (0.25 ms after due). So in most frames the render thread was not in that
  wait at the moment: either the limit did not hold the frames there (the frames came at 30 a
  second on their own, the machine busy: the render thread then waits for the logic, where its 64
  yields came before the wait the pictures could wake, which was not ours), or something blocked
  between the scene and the screen image. The code alone does not settle which; the simulation of
  this module's rules (below) with the render thread where the build put it draws two pictures a
  frame. The next run's new lines settle it: the waits' counts, times and wakes, the frame's parts.
  The wait for the logic is now ours from its start, yields included.
- The simulated timeline (`show.rs`' tests: the decision, the trigger, the schedule and the waits'
  asks, the stream's packets every millisecond and its armed wake in whole milliseconds, 30 frames
  a second, a 75 Hz display, a picture 0.3 ms): with a 5 ms scene 1,998 pictures in 1000 frames,
  all in the limit's wait, no ask "not yet", 1,998 raises; with an 18 ms scene 999 at draw calls
  and 999 in the limit's wait, 999 asks "not yet" (the event the draw call's raise left, met once by
  the limit's wait), no ask at a draw call before one is due. Two a frame, not 1,500 in 1000 frames
  (the display's 75 less the frames' 30): a picture goes once an interval has passed since the last
  Present, and the frame's own Present comes 6.7 ms after the second; the display shows 75 of the
  90 Presents a second. Under a FIFO present mode that is a queue. Since fixed: "The schedule"
  (one picture a frame there, 60 Presents a second); DXVK's mode in that run: "What DXVK did in the
  first feel test".
- The sides. The frame's own picture is turned by the mouse's whole movement from its poll to its
  screen image: patch 422's poll to Present called 65 ms less the 1.4 ms tail, 64 ms (the logic's
  lead of a frame, and since the pictures the limit's wait before the turn too, where it was after
  it). At the default vertical field of view of 65 degrees (97 across, a focal length of 1,130 px at
  2560 wide) a turn of 90 degrees a second is 5.7 degrees in 64 ms: 232 px of the side never drawn;
  180 a second, 11.4 degrees: 425 px. The pictures show the frame longer, up to the next frame's
  Present (97 ms): 8.7 and 17.5 degrees, 338 and 599 px, then the next frame narrows it again. The
  width is the frame's view's age: "Reduce input lag" (patch 349's lead none) takes a frame off it
  (half the width at 30 a second); the margin piece (a wider frame) is what fills it.
- The frames' own reading's p99 of 57 ms (median 1.4): the stat times the newest packet when the
  stream has one after the frame's poll; a mouse that slowed or stopped early in the 64 ms leaves its
  newest packet that old with nothing newer. It is the stillness, not a reading held up; the median
  is the tail's length.
- "Input still feels delayed": with the pictures not running, turning showed 30 times a second, each
  frame's turn 1.4 ms old at its Present but held for 33 ms; the world, the gun and the HUD 65 ms
  old (two frames at 30); and a FIFO Present waits for the display's refresh.

**Not known** (none of it run): that the device context's check point is entered often enough in a
frame (draws between long CPU stretches); the lateness of the stream's armed wake (whole
milliseconds) on Windows; that WaitForMultipleObjects on the channel's event behaves as the
game's wait for the logic thread's producer (read: an event; its reset kind not read); the picture's
GPU time; which present mode DXVK takes at interval 0 on the test's surface (its rule read, the
mode not printed: "What DXVK did in the first feel test"); a flip-model Present at interval 0 in
exclusive fullscreen ("How every Present is shown"); the exact refresh rate's source on Windows
(QueryDisplayConfig, not run; Wine's is whole hertz by its source); for the frames at their slot,
that a frame's Present not made (the context flushed instead) leaves nothing behind in DXVK or DXGI
(DXVK's frame latency counts its Presents, of which the pictures are; an overlay that draws at
Present, Steam's or a capture's, sees the pictures' Presents only, every one a whole picture) and
how late the check points show a held frame on a real machine (the seventh line's "waited");
what the game's frame
looks like when its Present follows the tail rather than the limit's moment (cadence, read only).

### Layers (patch 420)

**Status: implemented, compiled and linked (the exe of this branch: `frame_warp` 10,046 bytes of
code, 5,412 before; `device_context` 3,672; the arena at 96.9 % of its limit 0x420000, 132,244
bytes left; ARENA_LIMIT unchanged), unit-tested (`cargo test -p patches frame_warp device_context
frame_layers`: five tests of the tail's transitions, three of the Direct3D descs and the memory
count), the shaders' bytes checked against their sources (`srp-026g/shaders/frame_layer.sh check`).
Not run in a game: not under Wine, not on Windows; nothing of it seen on screen.**

Each frame is kept as layers the game no longer writes, and the frame's own picture is composed
from them: the same picture as without them (the differences below), frame for frame. Nothing
draws between the frames here: that is "Pictures between frames".

**What is kept.** Two sets, used in turn: a frame is built in one while the newest published frame
is the other's, so no published layer is written while it may be read. A set is:

- the frame's picture before the warp: rt 52's texture, the screen image's argument (copied at
  `screen.warp`, after patch 420's turn is set; the screen image still draws the back buffer as
  before);
- its depth: the output's D24S8 at 100 %, render scale's `DepthTarget` at 125 and 150 % (the same
  `SceneDepth` patch 420 binds), copied at the same site, before render_flash_ui clears it
  (0x13CFC7) and the post-interface pass does again (0x13DC20);
- a copy of the HUD layer (below), made before the Present;
- a multiply layer (below), drawn into during the frame.

Each copy's texture is made of its source's own desc (size, format, mips, samples, bindings; no
CPU access, nothing shared), so CopyResource takes it whole. A source of several samples or array
layers is not kept (none is). The shape (the HUD's desc and both sources') is compared at each
screen image: another (a resize, a scale) makes everything again and drops the published frame.

**The HUD layer.** An RGBA8 target of ours of the back buffer's size and format (the output's
swap-chain desc, +90h, +94h, +A0h: 1Ch from its constructor), cleared to (0, 0, 0, 0) at the
screen image. The interface and the post-interface draws go into it, by two redirects:

- the backend's slot 0 (+298Ch, changed byte +71h) at `flash_ui.flush`: render_flash_ui's flush at
  0x13CFCE binds it with the output's depth-stencil, and Scaleform's BeginScene (0x2B0850) takes
  what is bound (OMGetRenderTargets at 0x2B08D7);
- Scaleform's stack[0], which PopRenderTarget (0x2B35F0) binds after every filter (and layer) and
  BeginScene does not: the HAL's render-target stack (HAL +1E8h, its size +1ECh, entries of 2F0h)
  -> entry +0 the RenderTarget -> +10h its RenderTargetData -> +10h the view, +14h the
  depth-stencil view, one reference each the data's. PrepareForReset (0x2B0760, from set_size at
  0x119B45) releases both and writes 0; RestoreAfterReset (0x2B07D0, from on_reset_device
  0x2AF201) stores what is bound then (set_size's flush at 0x119BB3 binds the output's back buffer
  view and depth-stencil). It calls no createDefaultRenderBuffer: only InitHAL does. At
  `flash_ui.flush` (Scaleform outside its display) the data's view is made the HUD layer's when it
  is another (one reference given to the data, AddRef, its old one released), the depth-stencil
  left (the masks' stencil, the same as without layers): so it is written once when the layers
  are made, and again after each resize's RestoreAfterReset or a change between frames with and
  without layers; a frame with nothing to keep (no screen image: the login) points it back at the
  back buffer's view (the output's +D0h), as the engine had it;
- the post-interface pass's base target (+29D0h) at `render.post_ui`: backend::reset (0x13DB57)
  and setup_render_output_window (0x13DBE3) set it to the back buffer again just before, and
  reset_render_targets (0x13DBFC) copies it into slot 0 for the editor's selections and the debug
  lines and triangles (system_renderer, 0x13DC36..0x13DD0B), still drawn over the interface.

Before the Present (`render.layers_over`) the backend's base target and slot 0 are the back
buffer's view again (slot 0 marked changed), as the stock frame leaves them.

**Blend modes.** Scaleform's D3D1x table (createBlendStates 0x2B2380 from 0xADC940: 18 entries of
{op, source, destination, source alpha, destination alpha}; entries 18 to 35 the same with
SRC_ALPHA made ONE for a premultiplied source; the 37th writes no colour, for the masks):

| Mode | Colour | Alpha | Over a transparent layer |
|---|---|---|---|
| None, Normal, Layer, Difference, Invert, Overlay, HardLight (0..2, 7, 10, 13, 14) | SRC_ALPHA / INV_SRC_ALPHA | ONE / INV_SRC_ALPHA | exact: premultiplied colour and coverage |
| Multiply (3) | DEST_COLOR / ZERO | DEST_ALPHA / ZERO | nothing (0 x anything) |
| Screen (4) | as Normal | as Normal | exact |
| Lighten (5), Darken (6) | MAX, MIN | MAX, MIN | wrong |
| Add (8) | SRC_ALPHA / ONE | ZERO / ONE | exact: colour added, coverage kept |
| Subtract (9) | REV_SUBTRACT SRC_ALPHA / ONE | ZERO / ONE | wrong |
| Alpha, Erase (11, 12) | ZERO / ZERO | ONE / ONE | wrong |
| Overwrite, OverwriteAll (15, 16) | ONE / ZERO | ZERO / ONE, ONE / ZERO | wrong |
| FullAdditive (17) | ONE / ONE | ONE / ONE | wrong |

What the shipped movies use: every PlaceObject3 of the eight movies' timelines (the originals of
`srp-026g/flash/*/movie.json`, `cursor` and `debug_animations` taken from resources.db) and every
`blendMode` of the ActionScript trees: the hud Multiply 8 times (sprites 386, 462 four times, 754,
890, 940) and Add once (386), and `HUD.as` sets Multiply on BLOOD_EFFECT and BLOOD_DRIP1..3 (they
lie in `effectContainer`, the lowest child of the hud's stage, under its root); the lobby Add 14
times; the main menu Add once and Overlay once (Normal's state); player_icons Layer once; login,
replay, cursor and debug none. Filters: drop shadows everywhere (hud 67, lobby 423, main menu 51,
login 14, replay 7), glows (hud 6, lobby 9). So the modes drawn are Normal's state, Add and
Multiply.

The design: Normal and Add go into the HUD layer as they are (premultiplied over a transparent
layer: laid over with ONE / INV_SRC_ALPHA, the frame is the same as drawing them on the back
buffer, by induction over the draws; an Add keeps the coverage and adds the colour, which commutes
with that). Multiply goes into the set's multiply layer, cleared to white (only when something
multiplied on it since its last clear): at `scaleform.blend_mode` (applyBlendModeImpl 0x2B2880
before its OMSetBlendState), a Multiply while the HUD layer is bound binds the multiply layer with
the same depth-stencil, and the next other mode the HUD layer again, each only when the other one
is what is bound (so never inside a filter's or a layer's own target). Laid over: first the
multiply layer (colour ZERO / SRC_COLOR, alpha ZERO / SRC_ALPHA: the back buffer's colour and
alpha times its own, as Multiply did on it), then the HUD layer. The HAL's table is not changed.

What stays different:

- Rounding: the HUD layer holds premultiplied colour in 8 bits, so a partly transparent HUD
  pixel can be a level off (rarely two) from blending each draw on the back buffer.
- Order: a Normal or Add draw made before a Multiply draw and under it is not multiplied by it
  (it lies in the HUD layer, which is laid over after). In the hud the multiplied effects are the
  lowest of its stage; what can lie under them is another movie drawn earlier in the same frame
  (the order of the scene view's movies, +1DD30h, is not read) and the effects sorted under the
  blood in `effectContainer` (the grenade's flash, by the priority the game gives each).
- Saturation: Add content summed past white in the HUD layer, under a translucent element drawn
  after it, comes out brighter by the back buffer's share (clamped at white).
- A Multiply draw inside a filter's target or a layer's (none in the shipped movies) is composed
  where Scaleform puts it; a Multiply composed from such a target after its PopRenderTarget goes
  to the multiply layer only if applyBlendModeImpl runs after the pop (not read).
- Lighten, Darken, Subtract, Alpha, Erase, Overwrite and FullAdditive would be wrong; no shipped
  movie uses them.
- A draw that sets its blend state without applyBlendModeImpl (clearSolidRectangle 0x2B2190, a
  movie's background of an alpha over 0) while the multiply layer is bound goes into it; the
  multiply layer is bound only from a Multiply until the next other mode.
- The post-interface draws (debug lines, triangles, the editor's selections) are opaque or
  alpha-blended in the stock engine (not read): one drawn with blending off and an alpha under 1
  would come out partly transparent.

**The laying over** is our own code through the real context (`device_context::real`, patch 423's
`Real` in a hook on the render thread), not the engine's effects: a triangle over the target by
SV_VertexID (`shaders/sm_4_0/frame_layer.vs`), the layer's texel under each pixel
(`frame_layer.ps`, Texture2D.Load: no sampler), a rasterizer state of ours (solid, no culling, no
scissor), two blend states, no input layout, no geometry shader, the back buffer's view alone
bound (no depth-stencil: no depth or stencil test), the viewport its size. The game's state is
saved first and set again after (`Real::save`, which now keeps the geometry shader too). The
shaders' bytecode is in the exe: `frame_layer.sh build` compiles the sources with the game's
compiler and flags (`fxc.sh`, `/Zpr /O3`, vs_4_0 and ps_4_0) into
`client-patches/rust/patches/src/frame_warp/frame_layer.{vs,ps}.dxbc` (624 and 560 bytes), which
the crate takes with `include_bytes!` (so the arena's cache keys on them); `frame_layer.sh check`
(`tools/check frame-layer-shaders`) compiles them again and compares byte for byte. No patch
carried bytecode before; loading it from resources.db would need the engine's resource queries and
a content patch for an exe change.

**What reads the back buffer** gets what it got: patch 152's F12 and the capture tool at
`render.flash_ui` the scene without the interface (nothing is redirected before
`flash_ui.flush`); F11 at `render_output.present` everything (laid over at `render.layers_over`,
before present is called). The other Presents (renderer::is_ready_for_render's 0x13CA02 and
0x13CB73, flush_hw_commands' 0x117EDF) are outside a frame's tail: nothing is laid over there.
Patch 275's flip model: the back buffer's view is bound explicitly for the laying over each frame,
and slot 0 is marked changed after it (patch 275 marks it after the Present too). A resize: we
hold no reference to the back buffer (only the HAL's data holds one of our HUD layer's view, which
PrepareForReset releases), so ResizeBuffers is not held up; our textures follow the output's size
at the next screen image. Fullscreen switches and Alt+Tab are resizes or nothing to us. The device
removed: a frame whose Present never returned asks GetDeviceRemovedReason at the next screen
image; removed, the layers stand down.

**The published frame** (`frame_warp::layers`, for the pictures between frames):

- `with_published(thread, |frame: Option<Published>| ...)`: the newest frame whose Present
  returned, borrowed for the closure (the layers' lock held: no frame is built into its set
  meanwhile; do not ask `moment` inside). `Published::picture()`, `depth()`, `hud()` (shader views,
  `Child<'_, ShaderResourceView>`, to bind with `Real`), `multiply() -> Option<..>` (None when
  nothing multiplied: lay it under the HUD with ZERO / SRC_COLOR, alpha ZERO / SRC_ALPHA),
  `record() -> Record { frame, view: Option<FrameView>, showing: Showing }` (the warp's inputs:
  the frame's `Sight` or why it is fixed, and how its own picture was turned). None before the
  first frame, after the layers were made again, and while they are not ready.
- `moment(thread) -> Option<Moment>`: `BetweenFrames` (from a Present's return to the next screen
  image: the back buffer is free) or `InTail` (from the screen image's draw to the Present's
  return).
- The frame being built is not reachable.

**The layers' life**, one enum (`layers::Life`): `Off` (the switch off: no site written),
`Waiting` (on, nothing made: the first screen image makes it), `Ready(made, frames)`, `Lost(why)`
(the device context not ours, the device refused a layer with its HRESULT, the device removed):
stood down, every picture drawn as without layers (slot 0 left alone, Scaleform's stack[0] pointed
back at the back buffer at its next interface). The frame's tail is one transition function
(`Frames::step`: the screen image, the interface, a blend mode, the post-interface pass, the
laying over, the Present returned), its stage `Between`, `Tail { set, record, hud }` or
`Presenting(kept)`; a Present that never returned leaves its frame unpublished, built again in the
same set.

**Sites** (`sites_026g.tsv`, all installed on demand with patch 420's, the switch on):

| Site | VA | What |
|---|---|---|
| `screen.warp` | 0x1BD3D4 | patch 420's; now holds the stage's frame ([EBP+8] the picture): the picture and depth kept |
| `flash_ui.flush` | 0x13CF83 | render_flash_ui past its early exits, before its depth-stencil and flush: `mov ecx,[eax+29D4h]` |
| `scaleform.blend_mode` | 0x2B290A | applyBlendModeImpl before its OMSetBlendState: `mov eax,[esi+0F9D4h]`, EBX the mode |
| `render.post_ui` | 0x13DBE8 | after the post-interface setup_render_output_window: `mov edx,[ebx+1D4h]` |
| `render.layers_over` | 0x13DD3F | before renderer::render's present: `mov eax,[edx+30ACh]` / `push ecx` |
| `renderer.present_kept` | 0x13DD59 | patch 420's: the frame published |

None has a relocation under it or a branch into it.

**Memory.** Nine textures of four bytes a texel (RGBA8, D24S8): the HUD layer, and in each set a
picture, a depth, a HUD copy and a multiply layer. All video memory, created with no CPU access:
LIKELY none of the process's address space (on native Direct3D 11 a texture without CPU access is
GPU memory; under DXVK it depends on the memory type its allocator gives an image, not read in its
source); not measured.

| Output, scale | Video memory |
|---|---|
| 1920 x 1080, 100 % | 74.6 MB (71 MiB) |
| 2560 x 1440, 100 % | 132.7 MB (127 MiB) |
| 1920 x 1080, 125 % (the scene 2400 x 1350) | 93.3 MB (89 MiB) |
| 2560 x 1440, 125 % (3200 x 1800) | 165.9 MB (158 MiB) |

Per frame on the GPU: two copies at the scene's size, a clear, a full-screen draw, a copy at the
output's (and, with something multiplied, a clear and one more draw). Not measured.

**The log.** `frame layers: ready: the HUD <w>x<h>, the picture <w>x<h>, the depth <w>x<h>; 9
textures, <n> MiB of video memory` at the first frame (`made again` after a change of shape);
`frame layers: stood down, every picture drawn as without them: <why>`; `frame layers: a frame
drawn as without them (<why>); said once` for a frame with nothing to keep.

**What only a run shows** (`SKHID_FRAME_WARP=on`, both renderers, render scale 100 % and 125 %):

- The log's `frame layers: ready: ...` once, the sizes right (the HUD the window's, the picture and
  depth the scene's), and no `stood down` line.
- The login and the lobby (menus with drop shadows and glows: a filter returns to stack[0]), the
  lobby's Add effects, the main menu: as without the switch. A wrong stack[0] shows as a menu cut
  where a filtered element is drawn (half of it on the back buffer, half in the layer, the later
  ones over the earlier).
- A match's HUD and its masked panels (stencil), the crosshair, the kill feed, chat; damage: the
  blood overlays (BLOOD_EFFECT, the drips) darken the world as before, the HUD over them not
  darkened; a grenade's flash while bloody (the order case above).
- F11 (with the interface) and F12 (without) as before; the capture tool's pictures.
- A resize (Settings), Alt+Tab in exclusive fullscreen and in borderless (patch 275's flip
  model), a change of render scale and restart: the HUD sharp and placed, the log's `made again`
  after a size change; the exit without a crash report.
- Frame rate as without the switch (the copies and the draw); the HUD's colours as before (the
  rounding is a level at most, not visible).

### Aimed optics (patches 420, 386)

**Status: implemented, compiled and linked (the exe of this branch, 2026-12-19: the arena at 97.0 %
of its limit 0x420000, 128,148 bytes left, 4,096 fewer than the layers' 132,244 with the shader's
684; ARENA_LIMIT unchanged), unit-tested (`cargo test -p patches`: patch 386's choices with the warp
off and on, a frame's glass its own, the depth writer's desc). Not run in a game: not under Wine,
not on Windows; nothing of it seen on screen.**

Aimed through an optic was shown as drawn (`Fixed::Scoped`): exactly while a player aims and shoots
the warp was off. The reason: the reticle marks are forward surfaces, and the forward compile
(`effect_fstage_default_materials::compile` 0x1D8F40) sets the depth test LESS_EQUAL and no depth
write (0x1D913E, over what compile_begin set by the blend mode), so the depth under a mark is the
world's and present.ps turns the mark with the world, away from the point the shot goes to. This
piece makes every first-person forward surface first person where it hides or outshines the world,
and removes `Scoped`.

**What is drawn while aimed** (read 2026-12-19: the live aimed models of every scope item's
`data/aimed_model`, their `material_settings`, each material's stages and switches, the lens maps'
alpha decoded; the forward compile's blend states from compile_begin's switch 0x1CD1D2:
`blend_mode` 0 opaque, 1 SRC_ALPHA / INV_SRC_ALPHA, 2 SRC_ALPHA / ONE, 3 ZERO / SRC_COLOR, 4 ONE /
ONE reverse-subtracted, every one with alpha ONE / ZERO, depth written only by 0 and never by a
forward surface). "Before" is patch 420 before this piece, aimed frames counted as turned (they were
shown as drawn).

| Surface | Material, kind | Depth | Before | Right? | Now |
|---|---|---|---|---|---|
| Housing, eyepiece, rails, the guns' own optics' bodies | G-buffer (`complex`) | first person | kept | right | kept |
| Magnified grid and numbers (`scope_aimgrid_s`) | `weapons/loc2/scope_aimgrid`, G-buffer, black (`scope-grid-1.json`; `weapons/modules/scopes/scope_aimgrid` before it is G-buffer too) | first person | kept | right | kept |
| Magnified centre dot (`scope_reddot_s`) | `weapons/loc2/scope_reddot`, forward, blend 1, transparency 1 (opaque), red x 2; patch 386 mark | none | turned | wrong | kept |
| Magnified lens (`scope_lense_1p_s`) | `weapons/loc2/scope_lense_1p`, `forward_lens`: its forward stage blends black by its map's alpha (0 in a disc, 1 outside it, a soft edge of about 3 % of the map), by the view's angle (`forward_default_view_angle_dependent`); a lit stage (additive specular); a distortion stage of scale 0 | none | turned: the dark ring slides against the eyepiece | wrong (ring), right (window) | ring kept, window turned |
| Collimator dot or ring (`collimator_glowing_dot_s`, the second sights' too) | `weapons/modules_069/collimator_glowing_dot_red`, forward, blend 1, transparency 0.3, red x 20 (4.8 of light added); mark | none | turned | wrong | kept |
| Chosen reticle (patch 396's appended material on the pattern quad) | `weapons/reticles_069/reticle`, forward, blend 2 (added), the atlas as emission and alpha, its multiplier 0.88 to 5; mark | none | turned | wrong | kept where its light is 0.25 or more |
| The guns' own EOTech 552 and Walther (items 2206, 2207) emitters | `weapons/attach/eotech_552/eotech_552_emissive` (transparency 0.2, x 10), `walther_comp2/walther_comp2_emissive` (0.2, x 15), forward blend 1; no patch 386 marks (drawn in the normal forward passes) | none | turned | wrong | kept |
| Their glass | `eotech_552_glass`, `walther_comp2_glass`: forward blend 1, transparency 0.1 times the map, emission map x 15 | none | turned | wrong where it shows a marking | kept where it moves the cover by half |
| 0.26g's own scopes (304 PSO-1, 69 Leupold, 362 1P69) lens | `weapons/pso_1_lens` (`forward_lighting_no_distort`), `leupold_lens_aim`, `1p_69_giperon_lens_aim` (`forward_lens`): black by a map whose lens part is a clear window in an opaque surround (alpha read) | none | turned: the surround slides | wrong | surround kept, window turned |
| Their reticle | not in the lens map (its alpha and colour are the window): one of the aimed model's G-buffer surfaces (LIKELY, not seen) | first person | kept | right | kept |
| Collimators' aimed glass | none: the pack leaves the first-person lens out of every collimator's aimed model | - | - | - | - |
| Metro items 2151, 2152's own models | glass `weapons/metro/*_glass_glass`, forward blend 1, transparency 0.14; body G-buffer; no emitter among their materials | none | turned | right (see-through) | turned (moves the cover by 0.14) |
| The magnified view (the world at the zoom, 16.25 degrees at x4) | the scene | world | turned | right | turned |
| Iron sights | the gun's G-buffer geometry | first person | kept | right | kept |
| Muzzle flash, smoke | particles (not render_forward_models) | none | turned | wrong (the gun layer's) | turned |

Patch 386's redraw (the marks drawn once, after bloom, on a steady projection, their footprints in
the TAA's `frame_index` bits) is unchanged: the marks reach the frame as before, and the footprints
are that redraw's, so the antialiasing treats as marks the places it treats as marks today.

**The design as built.** The marks stay in the frame and become first person, as the gun they are
mounted on, in place of going into the HUD layer:

- Patch 386's late foreground pass notes the frame's first first-person forward surface
  (`frame_warp::glass::met`). At its post-process site (`postprocess.reticle` 0x1B29D3 after bloom,
  or `postprocess.reticle_plain` 0x1B172E), after its own redraw of the marks, it calls
  execute_foreground once more (`Pass::Glass`): every surface the late pass draws (the marks, the
  lenses, the glass; patch 396's pattern only while submitted, as in the frame) goes into the
  *cover* (`frame_glass::Made`): an R11G11B10_FLOAT target of the scene's depth-stencil's size,
  cleared to grey 0.5. Each surface draws with its own shaders and blend state and the scene's
  depth test, so the housing in front clips it exactly as in the frame. The redirect is the
  backend's slot 0 (+298Ch, its changed byte +71h) written at each surface (`forward.reticle`),
  which the draw's flush binds with execute_foreground's depth-stencil (the base one, +29D4h:
  render scale's own at 125 and 150 %, the output's at 100 %, 0x1AB805); the engine's view is put
  back after.
- Then a pass of ours (`frame_glass.ps`, through patch 423's real context, the game's state saved
  and set again): one triangle over the scene's depth-stencil, no render target, depth ALWAYS and
  written, stencil off; a pixel whose cover moved from the grey by half or more (any channel)
  passes, and the triangle's depth, 0, is written there. A black alpha blend moves the grey by its
  alpha, an emitter by twice its light: a black overlay of alpha 0.5 or more and light of 0.25 or
  more added are kept, see-through glass is not.
- present.ps is unchanged: those pixels are below 0.12, kept as drawn; the world around them turns,
  and a world pixel whose turned place falls on one takes the nearest world further along the turn
  (its walk). The layers copy the depth at the screen image, after it, so the published frame (the
  show thread's pictures) keeps them the same way.
- Off (no `SKHID_FRAME_WARP=on`): `glass::wanted` is false, patch 386 decides every surface as
  before (the test `without_the_warp_the_marks_are_drawn_once_after_bloom`), no cover, no pass.

Why not the HUD layer: the marks are drawn into the HDR frame before the tone curve and are clipped
by the housing through the scene's depth. In the HUD layer (the back buffer's size and 8-bit
format) a mark would need the frame's whole post-process again (exposure from the adapted
luminance, each map's tone curve and grading, patch 350's 0.11e curves among them, the sharpen),
the scene's depth at another size than the layer at 125 and 150 % (Direct3D binds a depth-stencil
only with targets of its size), blend states of ours for a premultiplied layer, and a redirect
inside execute_foreground; and over a turned world its light would still be composed after the
tone curve, not before (a bright sky behind a red dot differs). The lens's ring, the guns' own
emitters and the 0.26g scopes' surrounds would need the same. Kept in the frame, every mark looks
exactly as today, by construction.

**What a player sees, with the warp on, aimed** (against the warp off):

- With the mouse still since the frame's poll, the picture is today's (the warp is the identity).
- Turning: the world through the optic follows the newest reading; the housing, the lens's ring,
  the grid, the dots and the reticles stay where the frame drew them (at the screen's centre at
  rest).
- Inside a mark's own kept pixels the world behind it is the frame's: the 70 % a collimator dot
  lets through before the tone curve (in practice hidden by its light), what an added pattern's
  core lies over. A dot is 2 to 4 pixels, a ring its band.
- Beside a mark the world is stretched by the mark's width along the turn (present.ps's walk); with the gun
  layer's step 1 on (`SKHID_FRAME_WARP_GUN_LAYER=on`) the world the frame drew behind it ("The gun layer").
- The lens ring's soft inner edge where its alpha is under 0.5 (about half of a gradient some 20
  pixels wide at 1080p) turns with the world: during a flick part of the vignette's gradient is
  shown from where the frame had it.
- The lens's lit stage (a specular glint on the glass, drawn by stage_lights' foreground pass, not
  into the cover) and a pattern's faint halo (light under 0.25) turn with the world.
- Muzzle flash and smoke are particles, turned as before.

**Still shown as drawn** (`Fixed::Glass(why)`, decided by the render thread at the screen image; the
record the layers publish says it too, so the show thread does not turn the frame either): a
turnable frame whose first-person forward surfaces were met by the late pass and not made first
person: `NotCovered` (the post-process reached neither marks site after the late pass met them),
`NoCover` (patch 423's context not ours, or the device refused the cover or a shader or state),
`NoDepth` (no base depth-stencil view, or one of another size than the cover just made). A frame
whose late pass met no forward first-person surface is turned as before.

**The mark and the shot** (read; no run). The bullets leave from the eye (`Item`) along the
camera's forward, so they go to the picture's centre (weapon_scopes.md: "bullets land at the screen
centre whatever the scope shows", seen in a local game); nothing of a scope enters the shot. A
mark lies on the optic's eye line and the game moves the gun until the eye sits on the camera
(`calculate_aim_alignment` 0x244D40, the eye's record the optic's own `aim` in the gun's aimed idle
pose, attachments-scopes.md "The reticle's centre"): at rest the mark is at the centre, every
projection used being centred (the marks' redraw clears the jitter).

- At rest: mark and shot coincide, with or without the warp, for every optic kind (collimator dots
  and rings, second sights by their own eye, magnified dots and grids, the 0.26g scopes): computed
  within 0.0003 mrad of the eye's line through the aimed idle clip for 1,221 fits, seen within 0.5 px
  of the centre in games. One exception that exists today: the Elcan Specter DR, 1.89 mrad off (3.6
  px at x4 at 1280 x 720) on every gun, a property of its model.
- With the warp: the turned picture's centre shows the world along the shown look's forward (the
  warp is K R_frame R_shown^T K^-1 about the eye), and the click piece makes the shot take the shown
  turn, so the world under the mark is where the shot goes. Approximate by the warp's one
  assumption (the eye turns about itself; the game's eye also moves with the look pitch: parallax
  for near things only, not measured) and by the shot's origin being the eye of the step before the
  press (up to a frame of walking and sway from the picture's: the click split's section).
- Without the warp (today): the mark marks the picture's centre, and the shot goes to the centre of
  the camera of the input the press rides in (the click split's section): off the mark by the turn
  made since that picture's frame while the mouse moves.
- In both: while the gun's clips move the optic against the eye (the kick of a shot, patch 172:
  the L85A2's ACOG dot lifts 22 to 25 px for 4 to 8 frames, the SVD's eyepiece 30 to 34 px; the aim
  coming in), the mark leaves the centre and the shot does not: a mismatch that exists today and is
  not this piece's.

**Cost** (not measured). Per frame with a first-person forward surface and the warp on: one more
execute_foreground (the forward list copied, both groups walked, the first person's forward
surfaces drawn into the cover), a clear and one full-screen triangle at the scene's size. Video
memory: the cover, four bytes a texel at the scene's size: 8.3 MB at 1920 x 1080, 13.0 MB at 125 %
of it (2400 x 1350), 14.7 MB at 2560 x 1440. Two engine rows (`engine_device_create_depth_stencil_state`
ID3D11Device+0x54, `engine_view_get_resource` ID3D11View+0x1C).

**The log.** `frame glass: ready: the cover <w>x<h>; the first person's glass and marks kept where
they hide or outshine the world` at the first glass pass (`the cover made again, ...` after a change
of size); `frame glass: stood down, every picture with a first-person glass or mark as drawn: <why>`;
on the render thread, when it changes (at most 100 a run): `frame warp: the pictures as drawn: a
first-person glass or mark not kept, <why>` and `frame warp: the first person's glass and marks
kept again, the pictures turned`.

**Built.** The exe of this branch compiles and links (the status line's numbers; link_026g's count
of the Rust patches' own code: `frame_warp` 9,009 bytes, `scope_reticle` 4,356); `frame_layer.sh
build` makes `frame_glass.ps.dxbc` (684 bytes) with the game's compiler, and the layers' two blobs
came out byte for byte as committed.

**Not known** (read, not run): that no pass after the marks sites reads the scene's depth-stencil
as a texture (a depth-of-field variant of the complex blend would see the kept glass at depth 0;
the TAA and the motion blur read the linear depth, rt 9, made before); that the forward programs
draw into the cover as into the frame (the blend takes their alpha; the cover has none to keep);
the glass pass draws on the marks' steady projection, so the lens's coverage is up to half a pixel
off the frame's jittered lens; how the cover's threshold looks on each lens (the 0.5 is chosen, not
fitted).

**What only a run shows** (`SKHID_FRAME_WARP=on` beside a run without it, render scale 100 % and
125 %, the pack `render-scale@5`, `@4` before the margin):

- The log's `frame glass: ready: the cover ...` once, its size the scene's (the window's at 100 %,
  1.25 times it at 125 %), and no `stood down` or `not kept` line.
- Each optic kind aimed: a collimator dot (Cobra, Aimpoint), the EOTech's ring (shop 552 and XPS2),
  a chosen reticle pattern (patch 396), a second sight (a DeltaPoint on an angled rail), a magnified
  scope (ACOG TA01, PSO-1, Leupold Mk4: grid, centre dot, lens ring), a gun's own optic (HK416's
  EOTech 552, Kriss's Walther, the SVD's own PSO-1), iron sights. For each: a slow turn and a flick,
  against a bright sky and in a dark room. Right: the world turns smoothly through the glass while
  every mark, the grid, the ring and the housing stay put; the dot's colour and brightness as with
  the warp off. Wrong: a mark or the lens ring sliding with the world, a hole or a frozen patch of
  world around a dot, a black or grey disc over the view (the cover's grey reaching the picture),
  the whole view through a scope not turning (its glass counted as hiding the world).
- At rest the picture with the warp on is the picture with it off (screenshots side by side).
- The frame rate aimed, against the warp on at the hip and the warp off.

### Our device context (patch 423)

The pictures' first step, built: the game holds an immediate context of ours, and every call
it makes on Direct3D's context goes through our code, with no hook at any call site. Nothing is
drawn yet.

**What it is.** A COM object of one word, its vtable (a constant in `patches.code`), generated by
hooks_026g.py (`device_context_text`) from `client-patches/d3d11_context_026g.tsv`:
ID3D11DeviceContext's 115 slots in d3d11.h's order (IUnknown 3, ID3D11DeviceChild 4, the
context's own 108; the order checked against Wine 11's `d3d11.h`), each with what its thunk does.

- `pass`: `mov eax,[DEVICE_CONTEXT_REAL]` / `mov [esp+4],eax` / `mov eax,[eax]` /
  `jmp [eax+slot*4]`: `this` becomes the real context and the real method returns to the caller.
  Every method is stdcall with `this` the first stack word, so no signature is needed.
- `due` (every Draw* and Dispatch*): first `test byte [DEVICE_CONTEXT_DUE],1` / `jnz`; set, the
  slot is pushed and the check point called (`device_context_check`: the stack aligned for Rust,
  `hook_device_context_due(slot)`), then the same four instructions. Which slots test is the
  table's column, nothing else.
- `ours` (QueryInterface alone): a stdcall entry into `vostok::device_context::query_interface`:
  the real context's answer, with our object in place of the real one for IUnknown,
  ID3D11DeviceChild and ID3D11DeviceContext. Any other interface (ID3D11DeviceContext1 and later,
  ID3D11Multithread, ID3DUserDefinedAnnotation, DXVK's own) is the real context's: our vtable has
  ID3D11DeviceContext's slots only, so ours must never be handed out as a later interface. Nobody
  asks: the exe holds none of those IIDs (searched: ID3D11DeviceContext and its versions 1 to 4,
  ID3D10Multithread/ID3D11Multithread, ID3DUserDefinedAnnotation, ID3D11Device and Device1, DXVK's
  ID3D11VkExtContext; of the Direct3D IIDs searched only ID3D11Texture2D's, 0xA287BC, and
  IDXGIFactory's, 0x9E992C, are there), Scaleform's HAL is the exe's, and our patches query only
  DXGI objects (`vostok/display.rs`, `vostok/perf.rs`).
- AddRef and Release are passed on: the count is the real context's. Ours is a constant, never
  freed; the real one goes when its last reference does, as without us (the engine never releases
  it: `device::destroy` 0x3BB380 calls ClearState on it and releases the device; Scaleform's HAL
  AddRefs it at InitHAL 0x2B0430 and releases it at its shutdown, ShutdownHAL in Scaleform's
  source).
- The engine library's ID3D11DeviceContext rows (`engine_026g.tsv`, `com`) are checked against
  the same table: engine_026g.py refuses a row whose symbol is not `engine_context_<the method in
  snake case>` or whose slot is not the method's.
- The proof of the slot order: `cargo test -p patches device_context` checks the 115 slots, the
  table's offsets against 16 of the exe's own calls read at their sites by what the code around
  them does (AddRef +4 0x2B0430, Draw +34h 0x1BD57D, DrawIndexedInstanced +50h 0x3C92D5, Map +38h
  0x3D0FBB, Unmap +3Ch 0x12EF79, IASetPrimitiveTopology +60h 0x2B08ED, GetData +74h 0x3BB41E,
  OMSetDepthStencilState +90h 0x2B0907, RSSetViewports +B0h 0x11C11A, CopyResource +BCh
  0x16F7FE, UpdateSubresource +C0h 0x3BDC6B, ClearRenderTargetView +C8h 0x3C8866,
  ClearDepthStencilView +D4h 0x13C95B, OMGetRenderTargets +164h 0x2B08DD, ClearState +1B8h
  0x3BB390, Flush +1BCh 0x12EEEF), and every engine row's offset.

**Where it is put.** With `SKHID_FRAME_WARP=on` (patch 419's switch, `mouse_stream::frame_warp`,
read once) the start chain's member (`memory.arenas_ready`, order 7) writes the site
`device.created` (0x3BB368, installed on demand). That is `device::create` (0x3BB0F0) right after
D3D11CreateDevice (0x3BB289) wrote the device's +17Ch, +180h and +124h and the game checked the
first two (0x3BB343..0x3BB35D): EDI the device. The handler binds the real context to its thread,
stores it for the thunks, then writes ours into +180h. Off, the site keeps the game's bytes and the
game holds Direct3D's context exactly as before; the start member reads the switch and returns.
The same code serves DXVK (patch 83 binds the delayed d3d11 import to DXVK's DLL before the
device: the context D3D11CreateDevice gives is DXVK's, and ours passes calls to it).

**Who takes the context, and who can still reach the real one.**

- The device is made once (`device::device` 0x3B9F40, from render::world::world 0x1EF90, from
  create_render 0x18800 at 0x188BF, from the engine's render initialization 0x13C40, called at
  0x15593), and nothing reads +180h before the site but D3D11CreateDevice itself and the game's
  non-zero check. The thread: LIKELY the main thread, which then runs engine_world::run (0.10b
  makes the render world in engine_world::initialize_render, on it); a run's log line checks it
  (below).
- 191 places load `[2260478h]` and read its +180h at their call (others read +180h of a device
  they were given, as get_query_data 0x3BB400); none stores it outside its own frame, and the only
  ones that pass it on are the two Scaleform calls below. Every reader gets ours.
- Scaleform: the render window's constructor (0x1199EC..0x119A36, after the device) passes the
  device and `[device]+180h` to the flash renderer (0x2AEFF0, its HAL made and InitHAL called with
  them) and again to its reset (0x2AF180; also 0x119BBD). InitHAL (0x2B03C0) keeps the one given
  (HAL +F9D4h) and asks the device's GetImmediateContext (+A0h, 0x2B03F7) only when given none,
  which the game never does (`HALInitParams` +1Ch, 0x2AF048). So the HAL, its shader manager,
  cache and texture manager hold ours. Patch 216's `vostok/scaleform_filter.rs` calls through the
  HAL's copy: ours too.
- Our patches (`bake_gpu.rs`, `back_buffer.rs`, `shadow_cache.rs`, `render_stage.rs`,
  `memory.rs`, `texture_apply_026g.asm`) read +180h at each use: ours.
- ID3D11Device::GetImmediateContext gives the real one. In the exe only Scaleform's fallback above
  calls it (the other `+A0h` calls are thiscall virtuals of the game's classes). D3DX11 (the exe
  imports D3DX11GetImageInfoFromMemory and D3DX11CreateTextureFromMemory, which takes the device,
  0x3BE1F7): Wine's builtin d3dx11_43 has no `+A0h` call at all; Microsoft's d3dx11_43 (Windows)
  is not read. If it takes the immediate context inside texture creation, those calls go to the
  real context behind ours: they pass no check point, which harms nothing (the state is still the
  context's own, read when a picture is drawn). D3DCompiler_43 (D3DReflect, D3DCreateBlob) takes
  no device. So no device wrapper is needed.
- Inside Direct3D: a swap chain's Present, and DXVK's own objects, use their internal pointers.

**The threads inside a context method** (read, not measured):

- The render thread is the main thread: it runs engine_world::run (the window's messages, then
  engine_world::tick: the resources' dispatch and the render world's tick, 0.10b
  `engine_world_win.cpp`, `engine_world.cpp`; client_patch.md, "the game's main thread runs the
  render"), LIKELY made the device (above), and is Scaleform's render thread (the flash renderer
  passes GetCurrentThreadId, 0x2AF02F, as the HAL's RenderThreadId; its texture manager defers
  other threads' texture work to it). The frame's stages, Scaleform's display, patch 152's
  screenshots and our render-stage patches call the context there.
- The camouflage and decal bakes (process_compression 0x12EC40, render_bake, backend::reset from
  0x12E96E; patch 121's `bake_gpu.rs`) draw, copy, map and flush on the thread that runs the bake's
  callbacks: patch 121 measured it not to be the frame thread (baked-textures.md, 2026-11-09);
  while a match is shown it now paces bakes on the frame thread, and others (the lobby, a load)
  run where they come.
- Texture loads: the texture cook's creation thread is the resources thread (the cook's +10h is
  -4, use_resource_manager_thread_id, at 0x3CD02D, read by add_resource_to_create 0x1030CF), but
  its create_resource (0x3DD320) makes no Direct3D call. The context calls are in the query's
  callbacks (resource_manager::on_texture_loaded_res_impl 0x3BD120: UpdateSubresource at
  0x3BD779, 0x3BDAE1, 0x3BDC6B; on_texture_loaded 0x3BDEB0: D3DX11CreateTextureFromMemory), on the
  thread that dispatches them: the main thread's dispatch (three a frame) or another's. Which
  other threads do is not established.
- No lock of the engine's is taken around those calls (no `threading::mutex::lock` 0xE0A60 or
  `simple_lock::lock` 0x110B0 in 0x12C000..0x131000 or 0x3BD030..0x3BE7F0), and Direct3D 11's
  immediate context is not free-threaded (DXVK locks it only with ID3D10Multithread protection
  on). Two threads in it at once would be the stock game's race; whether it happens is not known.
- So: a picture may be drawn only on the render thread. The real context is bound to the thread
  that made the device (`ThreadBound`): on any other the check point gets `Caller::Other` and no
  context at all.

**The check point** (`vostok::device_context`, for the pictures between frames):

- `raise_due(&Thread)` sets the byte: the next Draw*/Dispatch* of any thread enters the check
  point, which calls `patches::device_context::on_due(&DueCall)` before the method is passed on.
  `DueCall`: `method()` (`ContextMethod`, the generated slots), `thread()`, `caller()` (an enum:
  `Render(Real)` on the render thread, `Other(ThreadId)` elsewhere), `lower()` (the byte cleared).
  One check point at a time: one entered while another is under way (a re-entry, or another
  thread's) is skipped. The real context is called directly (engine rows), never through ours, so
  a picture's own calls enter no check point.
- `Real<'t>`: the real context on the render thread inside the game's call: OMGet/SetRenderTargets
  (8 views and the depth view), RSGet/SetViewports (16), VS/PS Get/SetShader (no class instances:
  shader model 4), IA input layout, topology, vertex buffer 0, OM blend (state, factor, mask) and
  depth-stencil (state, reference), RS state, the pixel shader's resources, samplers and constant
  buffers 0 and 1, Draw. A Get's objects are `Held<Kind>` (released when dropped), a Set takes
  `Child<Kind>` (borrowed from a holder).
- `Real::save()` asks the context for all of it now (each object AddRef'd); the `SavedState`
  dropped sets everything back, the pixel shader's resources before the render targets (D3D's
  hazard rules unbind a view bound both ways: the game's state has none, so this order restores it
  exactly), and releases. A picture binds its render target before its shader resources, and
  changes nothing else (the index buffer, the scissor rectangles, the other stages and slots).
- In this piece nothing raises the byte and `on_due` does nothing.
- Since the layers (patch 420): `device_context::real(thread)` gives a hook on the render thread
  the same `Real` (the layers draw and copy at sites of the frame's tail, between two of the
  game's context calls); `Real` also gets and sets the geometry shader (the engine has programs
  with one), clears a render target and copies a resource, and `SavedState` keeps the geometry
  shader too.

**Cost.** A `pass` call: the caller's indirect call lands in our thunk, then 4 instructions (3
loads, a store) and an indirect jump. A `due` call: 2 more (a byte test, a branch not taken).
How many context calls a frame makes is in no note; the lobby frame of renderer-026g.md section 11
had 1150 draws (RenderDoc's 1161 actions), and each draw comes with its state calls. Not measured.

**What only a run shows** (with `SKHID_FRAME_WARP=on`, under Windows' Direct3D 11 and under DXVK):

- `srp_patches.log`: `device context: ours 0x........ in place of Direct3D's 0x........
  (SKHID_FRAME_WARP=on); the device made on thread 0x....`, once, near the start. Without the
  switch, no such line.
- The game exactly as without it: the login and lobby (Scaleform), a match (world, HUD, menus,
  the loading screen), a joining player's camouflage and decals (the bakes), F11/F12 screenshots,
  Alt+Tab and a resolution change (Scaleform's reset), the exit without a crash report (ClearState
  at device::destroy goes through ours). Frame rate as without (perf readout).
- If patch 121 logs `thread X ticks no frames (the frame thread Y)`, Y should be the device's
  thread of the line above: the render thread is the one that made the device.

Status: implemented; the exe builds and links (2026-12-19), `cargo test -p patches device_context`
passes (5 tests); not run in the game, not played, not released.

### Click split (patch 421)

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

**Status: implemented, compiled and linked (the exe of this branch: `frame_split` 7,511 bytes of
code; the arena at 96.8 % of 0x420000, 140,308 bytes left), unit-tested (`cargo test -p patches
frame_warp::split`, 22 tests), its pieces run under Unicorn (`tools/check click-split`: the recipe's
224 cases, the clock on 1,500 drawn timers, 312 checks of the cut's own 12 frames, in the original
and the build). Not run in a game, not played, not released.**

What was built (`frame_warp/split.rs` pure, `frame_split.rs` the hook, `vostok/frame_split.rs`
the game's side):

- **The site.** `frame_split.input`, game_world::tick at 0x1F7903 (after 0x248F00 read the record,
  before `mov ecx,[ebp+0Ch]` / `mov edx,[ebx+4D4Ch]` and the call at 0x1F7923; EBX the world, EDI
  the record, EBP the tick's frame; no branch into its 9 bytes), its one exit `skip` past the call
  (0x1F7928, the stack as at the site). Installed on demand by the start member (memory.arenas_ready,
  order 10) only with `SKHID_FRAME_WARP=on`; off, the game's bytes. Reached only when the game makes
  the frame's input at all (input_changed, the player alive, no long frame, the client's +18h).
- **Every frame's cost**: the record's keys and the handler's last sent (+344h), one test (FIRE rose:
  `split::rises`). Only then: the poll's range of the stream (`raw_mouse::polled_range`: the marks
  the poll's last hand was between, kept by `Polling` since this piece), the frame (`OwnInput::held`:
  the frame's time, the frame before's (game+5854h), the core's grid origin (+18FBCh), last world
  loaded (+18FD4h), the client's first own time (+18h), the newest node of the local place's list
  and its keys, the local player's yaw, look pitch and climb, the poll's factors, the clock), the
  stream's events of that range, the binder (only once a press is the frame's), the picture record.
- **The fire buttons** are the binder's: each mouse button's key (151h + its number) asked of the
  game's binder as the player's handler asks (`get_binded_action`, kind 1), fire (26h) without a
  toggle. A press is the first down edge of one of them in the poll's events.
- **The clock.** A press's millisecond is its stamp through the game's clock as the frame found it
  (game+52D8h, `GameClock::ms_at`: 0x147110's ticks, base + ftol((min(now, end) - start) x extra)
  + ftol((now - start) x rate), x 1000 / the thread's frequency, the low word). Exact: the exe's
  0x1EEA90 on 1,500 drawn timers in Unicorn (QueryPerformanceCounter answering the counter) gives
  the ms `clock_exe.tsv` holds, which the unit test compares with `ms_at` (the rate 1 and the
  corrections' 0.3 over under 2^28 ticks, and any rate over under 2^23, make the same product at the
  x87's 53 and 64 bits). A press before the clock's last set (a 0xE5 or 0xE7 after it) has no
  millisecond of this clock: as today.
- **The cut** (`split::cut`, one function, total; its result `Cut::AsMade(why)` or `Cut::Split`):
  the counts from the simulation's mark (the poll's `from`) to the cut and from the cut to the poll's
  `to`. None before it: no turn piece. None after it: no rest, the turn piece is the frame's own turn
  exactly. Else the turn piece's yaw is the difference of the picture's look and the simulation's
  (`nearest`: the half whose single-precision sum comes nearest, among half(difference) and its two
  neighbours each side), its pitch the counts' turn (look.rs's on_mouse_move); the rest takes the
  look after the turn piece to where the frame's own input ends it today (yaw by `nearest`, pitch the
  frame's pitch less the piece's). The press carries no turn; the frame's keys.
- **The times** (`place`): the press at its millisecond clamped into (the frame before, the frame]:
  at least a millisecond after the frame before's time, two with a turn piece; on the grid (the
  core's), a millisecond later, or, at the frame's own time, one earlier; the turn piece a
  millisecond before it. A turn piece at or before the last world loaded or before the first own
  time goes into the press (`dropped`); a press there, on the grid with no millisecond beside it,
  in a frame of a millisecond, or at the frame's time with no turn piece, is the input as made.
- **The pieces made** (the glue): each piece before the frame's time through change_local_input
  (`engine_change_local_input`, 0x1EEDE0: a record of the game's layout, the place's word copied
  from the game's, an out word, the world's match, from network 0, precise 0), then
  `engine_snap_inputs` (0x2D2E10) at its time; then the rest as the game's own call (the record's
  turn set, the game writes its time and calls), or, with nothing after a press before the frame's
  time, `skip`. A press at the frame's time is the game's own call with the rest's turn. The
  last-sent fields are written after as today (the frame's whole turn and keys).
- **The rule switch.** `SKHID_FRAME_WARP_CLICK=hand` (read once at the start, its line says which):
  every cut at the press's place in the stream. Default: at the picture on screen at the press
  (`frame_warp::on_screen_at`), at the press's place where no record says (none presented before it,
  or an unturned one: aimed through an optic, not first person).
- **The counters**, a third line after patch 422's report (with both switches on):

  ```
  frame warp stats: presses cut <n> (at the picture <p>, at the press <h> by the switch, <x> with
  no picture, <u> unturned), <s> with no input more, <e> inputs more; turned back <b> (mean <m> urad,
  worst <w> urad); the turn in the press <r> at the last world, <f> before the first own time; as
  today: the clock set <c>, at the frame <a>, on the grid <g>, at the last world <l>, before the
  first own time <o>; not cut: the turn not the counts' <t>, fire held in the list <k>, no fire
  button down <d>, lost <z>
  ```

  (one line.) A turn back's size is the larger of its yaw and its view pitch (a unit 60 degrees up,
  67.5 down).

Input timing (with the switch on; off, nothing changes):

- **A press is made at its own millisecond** (the click's stamp on the game's clock) in place of the
  frame's time: earlier by the time from the click to the frame's time read, up to a frame and the
  poll's lead (0 to 33 ms at 30 frames a second, 0 to 7 at 144). A click after the frame's time was
  read and before its poll stays at the frame's time. Never within a millisecond of the frame
  before's (two with a turn piece), never on the grid (a millisecond off).
- **The frame's other keys go with the press**, at its millisecond: the press carries the frame's
  keys (the recipe's), so a key that changed in the same frame changes up to a frame earlier.
- **The turn the picture showed is a millisecond before the press**, in an input of its own (keys:
  those last sent); the rest of the frame's turn stays at the frame's time. When the picture's
  reading is older than the simulation's, the turn piece turns back to it and the rest forward
  again: the simulation's look between the two is the picture's, not the hand's.
- **Inputs per press**: at most 2 more than today (the turn piece, the rest), none when nothing moved
  around the cut (the common case: a still mouse costs nothing, the press alone at its millisecond).
  Nodes and the limits: the "cost" paragraph above.
- Nothing a match computes changes in kind: the same 0xDC and 0xDD of the same inputs, read and voted
  as today, the other game's list the local one's (Unicorn). No `simulation_changes.tsv` row.

How exact: the turn piece is the picture's look bit for bit when the picture is the frame before's
turned (its turn is the counts' since the simulation's mark: the same halves). Else, the worst error
of the yaw is half a half's spacing at the turn (at most 2^-11 of it: 1.5e-5 rad, 0.0009 degrees,
for a turn back of 3 degrees, 30 counts at sensitivity 1) and half a single's spacing at the yaw
(6e-8 rad below 2 rad, 1.9e-6 below 64; the yaw is never wrapped); the unit test holds every case of
200,000 drawn to that bound. The pitch is the counts' turn, which the view moves by whatever the
climb (the picture's own pitch differs from it by the frames' halves since its frame and the climb's
move since). The frame ends at today's end up to 2^-11 of the rest's turn.

Decisions the recipe did not settle:

- The turn piece's pitch is the counts' turn, not the look pitch's difference: a downward turn the
  climb takes moves the view, not the look pitch, so a look-pitch target would lose it, and a
  view-pitch target would fold the recoil's move since the picture's frame into the turn (a turn
  piece for a still mouse). The yaw's look difference is taken only within 1/64 of the counts' turn
  and a milliradian of it; else (a spawn, a world loaded, the zoom changed the factors since the
  picture's frame) the counts' turn.
- No counts between the simulation's mark and the cut: no turn piece, whatever the looks (the climb).
- "The previous frame's input time" is the frame before's time (game+5854h): every own input so far
  is at or before it.
- The press's millisecond on the grid at the frame's own time: one earlier (one later is past the
  frame).
- FIRE's rise is the frame's keys against those last sent (+344h); a newest node that holds FIRE (a
  release merged into it) is not cut: change_input would not make the press precise.
- A range of the poll's events lost before the press: not cut (an earlier press may be in it).
- A frame whose turn is not the one the poll's counts make (look.rs's on_mouse_move, bit for bit
  the exe's) is not cut: something else made it (the warmup's orbit takes the turn, the input
  journal), and the stream does not say where it came from.
- An unturned picture is the hand's cut (the press's place), as briefed; the picture's own look
  would be the simulation's mark (no turn piece).
- The site is before the call, not the call: the game's own call stays for the rest (and for a
  press at the frame's time), and is skipped when nothing follows a press made before.

What only a game run can show (with `SKHID_FRAME_WARP=on` and `SKHID_FRAME_WARP_STATS=1`):

- The start line `frame warp: a press of fire cut at the picture on screen at it ...`, and the
  stats' third line: presses cut, most of them with no input more while the mouse is still; turned
  back counts and sizes (a frame's turn or less); the fallbacks near 0.
- No resync and no hash mismatch after clicks (the server's log, `sync_log`), in matches with other
  players and bots; the press's 0xDD at its millisecond in a recording (`srp-rec-table`), the turn
  piece a millisecond before it.
- Shots: a flick and a click in the same frame, at 30 and at 144 frames a second, should leave where
  the crosshair was on screen; with `SKHID_FRAME_WARP_CLICK=hand`, where the hand was at the click.
  Wrong signs: a first shot off by the frame's turn (the cut not made: the counters), a shot going
  the other way (a sign), a click lost (no shot), a double shot.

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
its number (`by_frame.rs`, since patch 420 the one pairing of both pieces). A frame counts when renderer::render's Present returned (a loading screen's Present,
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
- The age of the reading a turned picture used: with the warp on, its own line after the report
  (patch 420's section, "The measure").

### The margin (patches 424, 420, 83, 161)

**Status: implemented, compiled and linked (the exe of this branch, revision byte 110 for the test:
`frame_margin` 1,105 bytes of code, `frame_warp` 23,077; present.ps's 40,052 bytes among the
arena's constants; the arena at 99.2 % of its limit 0x420000, 33,732 bytes left, about 8,200 fewer
than before the margin; ARENA_LIMIT unchanged), unit-tested (`cargo test -p patches frame_warp
frame_margin render_size attachments::view`, 91 tests: the setting's text, the margins' sizes,
the middle at the picture's density, no margin the same bits, the extents back to the picture's,
the warp with a margin, the lens), the shader drawn (`tools/check temporal-aa`, the identical
middle below). Not run in a game: not under Wine, not on Windows; nothing of it seen on screen.**

The first feel test's sides: a turn brings in picture that was never drawn, 232 px at 2560 wide
for a turn of 90 degrees a second at the frame's Present, 338 px just before the next frame (425
and 599 at 180 degrees a second), and present.ps stretched the frame's edge pixel into it. Now the
frame is drawn wider and taller than the picture shown, the picture is its middle, and a turn
shows picture that was drawn as far as the margin reaches; the stretch begins only past it.

**The geometry.** The picture shown is W_s x H_s pixels (render scale's scene: the output at 100
%, 1.25 or 1.5 times it). The frame is W_f = W_s + 2 m_x by H_f = H_s + 2 m_y, whole pixels a
side, and its projection is the picture's with m00 / s_x and m11 / s_y, s_x = W_f / W_s, s_y =
H_f / H_s (per axis, from the sizes; not the asked percent). A direction of tangent t lands at
frame pixel W_f / 2 (1 + m00 t / s_x) = m_x + W_s / 2 (1 + m00 t): the picture's pixel plus the
margin. So every pixel of the middle is sampled on the same ray as without the margin, at the same
density, and the jitter too (push_jittering sets p[8] = 2 jx / W_f from the scene's size, the same
jx pixels). The frame's middle is the picture without the margin; what differs in it is what reads
beyond the picture's edges or the frame as one screen ("What changes in the picture").

- The margin a side is half the percent of the picture's side, to the nearest multiple of 24
  pixels (`frame_warp/margin.rs`): so the half, quarter and eighth sized targets (SSAO, SSDO,
  bloom), SSDO's rotations (a period of 8 pixels, `ssdo.ps`) and patch 240's contact occlusion (its
  period of 3, `ssao_contact.ps`) sample the middle on the grid they sample it on without one. A
  frame past 8192 pixels a side (the device's limit, as render scale's) is drawn without the margin
  (a line says so).

  | Output (100 %) | 15 % | 25 % |
  |---|---|---|
  | 1920 x 1080 | 2208 x 1224 (144, 72 a side; s 1.150, 1.133) | 2400 x 1368 (240, 144; 1.250, 1.267) |
  | 2560 x 1440 | 2944 x 1680 (192, 120; 1.150, 1.167) | 3184 x 1824 (312, 192; 1.244, 1.267) |

  At 125 % of 1080p the picture is 2400 x 1350 and a 25 % frame 3024 x 1686.
- How far it reaches: at 2560 wide, 65 degrees vertical, 25 %: the frame's half tangent across is
  1.4086 against the picture's 1.1326, 54.6 degrees from the centre against 48.6: a turn of up to
  6.0 degrees is all drawn at the picture's edge (90 degrees a second for 67 ms), and at 15 % 3.9
  degrees. The first test's 5.7 degrees at the frame's Present fit in 25 %; the 8.7 degrees before
  the next frame and the turns at 180 degrees a second still stretch past it, by the rest.

**The proof of the identical middle** (`tools/check temporal-aa`, Wine's D3D11 on llvmpipe,
render-scale@5 against @3 and @4, all byte for byte):

- with no margin (the constant's w 0, every frame of a game without the margin) a warp never set
  and the identity draw @3's picture at 100 %, 125 % and 150 % (the check before the margin, kept),
  and three turns (a shift, a shift with a lift, a small turn with perspective), over a frame with
  first-person bands, draw @4's picture at all three: a game without the margin is the game before;
- with a margin, no turn: the frame's middle drawn by @5 is what @3 draws of the middle alone: at
  100 % for every pixel whatever the margin holds (two shapes, an even and an uneven margin); at
  125 % and 150 % for every pixel whose resolve (5 x 5) stays in the middle when the margin is
  random, and for every pixel when the margin holds the middle's edge repeated (what @3's clamp
  reads there);
- with a margin, turned 3 frame pixels (within the 8 of the test's margin) every pixel shows the
  margin's texel (none stretched); 12 pixels, the last 4 columns stretch at the frame's edge; the
  first person kept, a fetch onto it walking past it, in frame space.

**Where the projection is widened.** The logic builds the camera's projection (`fov_projection`,
slot 0 of the camera vtables at 0x242900, 0xEEE30) and apply_camera (0x23DDD0) copies it into the
scene's +4Ch and hands it to `scene_renderer::set_projection_matrix` (0x21B50, its one caller),
which pushes a render command, the render world's `set_projection_matrix` (0x118300): on the render
thread it copies the 16 floats into its scene view's +42Ch, which `set_scene_view` (0x149A90, its
one reader) gives `set_p` (0x14A6F0) for the frame. Patch 424's `projection.arrived` (0x118319,
after that copy: pop edi / pop esi / ret 8, replayed whole) divides +42Ch's m00 and m11 by the
frame's widening (`margin::Crop::narrow`, the frame's sizes as render scale made them): everything
the render thread derives from it is the frame's, and the logic's +4Ch stays the picture's. Not in
`fov_projection` (logic readers need the picture's) and not in set_p (shadow stages, foreground_begin
and push_jittering call it with their own matrices). A frame drawn before the first targets of the
run (a loading screen's) or the first after a resize takes the factors of the targets before: one
frame.

**Every reader, its verdict** (read in the exe; "consistent": right as it is for a wider frame and
its targets):

| Reader | Reads | Verdict |
|---|---|---|
| `base_game_scene::point_to_screen` 0x23DEC0 (name tags, player and object icons, traps, the lobby's player region) | the logic's +4Ch | the picture's, placed in the picture shown: unchanged |
| patch 420's `Sight` (game.draw) | the logic's +4Ch | the picture's; the warp widens it by the frame's record's crop (below) |
| `set_projection_matrix`'s logic frustum (scene_renderer +0Ch) | - | never made (+0Ch is 0 from the constructor, 0x21941): nothing on the logic side culls |
| set_p's products: p, its transpose, p inverse, vp (+4F58h, +4F98h, +4FD8h, +5098h) | +42Ch | the frame's: consistent |
| near and far (+4144h..+4150h, 0x14A890) | p inverse | independent of m00, m11: unchanged |
| `update_eye_rays` 0x14AA50 | p inverse | one corner unprojected and mirrored: right for a symmetric frame; the deferred passes' eye rays consistent |
| frustum culling 0x1B74D0, portals 0x1C5F20, grass culling 0x16051A, the grass shadows' patches 0x17568E, distortion 0x17B54E, volume fog 0x1AEBE2 | vp | the frame's frustum: more drawn (the cost below) |
| the Hi-Z manager's copies (0x1D7DE1), its test | v, p, vp, the frame's depth of the frame before | consistent (a bound partly off the frame is visible, patch 392's rule) |
| `foreground_begin` 0x13E010 | p, near and far replaced | the frame's first person, cropped the picture's: consistent |
| patch 161/218's lens (`weapon_view.foreground`, `Focal::diagonal`) | an absolute focal length | wrong as it was (the gun s times larger after the crop): `Focal::in_frame` divides it by s_y, the world's aspect then gives the x term over s_x: as without the margin |
| patch 386's marks (`render_stage::centre_foreground`, `Footprint`) | p[8], p[9] cleared; the mark's sphere through the foreground's vp and focal | the frame's, centred (symmetric): consistent; the footprints are in the frame's uv, which the TAA reads |
| `push_jittering` 0x1BE4A0 | sets p[8], p[9] = 2 jx / W, 2 jy / H, the scene's size (render.scene_dimensions: the frame's) | the same jitter in pixels: consistent |
| `select_lod` 0x16EEC0 (type 1) | vp | was a lower LOD (extents 1/s): folded (below) |
| `grass_patch_select_model_lod` 0x1CC470 (its screen measure, 0x1CC7F7) | vp | was a lower grass model LOD: folded |
| `calculate_screen_factor` 0x158D80 (shader LOD 0x158D20 / 0x177449, the sun's casters 0x176340, spot shadow casters 0x190E49, rain occluders 0x17C7ED, LPV) | the context's p (one caller, 0x1B6B99) | was 1/s: folded |
| the sun's cascades, `calculate_matrices` 0x174240 | the view-space eye rays (+53A8h..), first cascade; later cascades from rays it stored | their sizes and texel density are fixed (+10Ch, x sqrt 2 + 300), but their placement follows the rays (0x1716B0): with the frame's corners each cascade's reach came about 3 % nearer (34.9 -> 33.9 m, 89.6 -> 86.7 m, the shadow's end 276 -> 269 m, LIKELY): the rays' x and y over the widening (`cascades.ray`, 0x174499): placed as without the margin; a margin pixel past a cascade takes the next one |
| `r_csm_cull_shadow_outside_frustum` (0x1F1D9A5, 0x1740D0) | the camera's frustum | off (its default 0); on, more casters kept for the margin |
| local lights' shadow maps | their config's size; a caster's screen factor | folded with the factor: unchanged |
| texture streaming, `process_streaming` 0x154020 -> `calculate_needed_texture_mip_levels` 0x1C8640 | the scene's width and height alone, with a fixed field of view (max(1.7 W, 3.12 H) r / sqrt(d^2 - r^2), 0x1C886E..0x1C88C5) | would want every mip log2(1.25) = 0.32 of a level finer (memory, and address space under DXVK): given the picture's size (`render.streaming_size`, 0x13D443): the wanted mips as without the margin; it is per object, so the margin's are streamed |
| particles (`check_lods` 0x35A8E0) | distance | unchanged |
| skeletons (`object_skeleton_visual::tick` 0x2929D0), `player::mt_draw`'s cull (+110h, the render's seen) | - / the render's visibility | the margin's players are seen and animated: a cost |
| renderer::render's post-interface pass (set_scene_view 0x13DB90: the editor's selections and system lines over the interface, 0x13DC36..0x13DD0B) | +42Ch | the frame's projection on the output-sized back buffer: drawn 1/s smaller about the centre; nothing of it is drawn in play (debug lines of patches go into the frame at `render.debug_lines`: cropped as the frame) |
| programs that project with m_P (patch 240's contact occlusion, SSDO, the lights, the probes) | the frame's p and the frame's targets | consistent |
| the layers' kept picture and depth, the aimed optics' cover | the scene's size | the frame's: consistent; the HUD layer is the output's |
| F11/F12, the capture tool, patch 176's poses | the back buffer after the screen image; the pose's aspect from the logic's projection | the cropped picture, as before |

**LOD and screen factors, exactly the picture's.** All three measures are differences of a box's
corners on screen: NDC x = m00 x / z + p[8] (a symmetric projection: w = z), so an extent is
linear in m00 (p[8], the jitter, cancels), and the frame's is the picture's over s_x (y: s_y).
Patch 424 takes each measure's two extents where the game is about to subtract them, does the same
single-precision subtraction, multiplies by s_x and s_y in double and rounds once, and skips the
game's subtraction (`frame_margin::measure`): select_lod at 0x16F28C (`lod.extents`: xmm0 and xmm1
less the minima at [esp+18h], [esp+1Ch]), the grass's at 0x1CC7F7 (xmm4 - xmm3, xmm0 - xmm5), the
screen factor at 0x15907F (xmm3 - xmm2, xmm1 - xmm4). Then the game's own: the larger, x 0.5 or x
100, patch 40's k (0x16F2A4, 0x1590AF; k stays the logic's, the picture's angle), the
thresholds. The numbers: the unit test `the_extents_come_back_to_the_shown_projections` (an extent
through the narrowed terms, times the widening, is the picture's within 2 units in the last place);
the Kamaz box that goes out at 113.7 m at 65 degrees (patch 40's check) goes out at 113.7 m with
the fold and at 91.4 m without it (s_x 1.244 at 1440p 25 %); a London model at 40 % of the
picture keeps LOD 0 to the same distance. A selection is folded only when it was given the camera's
view-projection, the render context's own +5098h (kept each frame at `render.streaming_size`):
the camera's selections (frustum_culling 0x1B790D and 0x1B7930), the sun cascades' casters, which
take the camera's LOD (prepare_visibile_objects passes the context's vp, 0x17512D), distortion and
debug; rain's occluders bring their own (0x17C710) and are not. Exact for a box with a corner
inside the picture on each axis; a box wholly outside it (in the margin, or a caster beyond the
screen) is measured unclamped where the game clamped its corners at the screen's edge (the loops'
starts of 1 and -1), so such a caster's shadow can take a finer LOD than without the margin.

**The sizes** (`hud_options/render_size.rs`). The scene's shape is render scale's factor and the
margin (`Shape`); render scale's machinery makes every frame target at the shape's size
(`render_window.targets_size`), its own depth-stencil (`DepthTarget`), the stages' viewport
(`render.output_set`), the linear depth's copy (`gbuffer.depth_texture`), the scene's size for the
jitter (`render.scene_dimensions`) and the present stage's viewport (`render.present_stage`); with
a margin they are installed at 100 % too. The frame's state is one enum (`Frame::Native |
Requested(Shape) | Unavailable(Shape) | Drawn(Shape, Crop, depth)`), the crop (`margin::Crop::Whole
| Middle { shown, origin }`) what everything else asks (`hud_options::scene_crop`).

**Video memory.** Every target `create_targets` (0x162DA0) makes is sized max(1, W >> k) from the
scene's size; summed by their formats (read there and in `rt_index_to_name`'s table; the sum at
2560 x 1440 is the game's own count, 364 MiB, `new_rt` 0x1629C3), with SSR on and the light
scattering at half: 107.1 bytes a scene pixel stock, 113.1 in this build (patch 343's R32 position,
the signed motion vectors' RGBA16F), the scene's depth-stencil included. The frame warp's own at the
scene's size: the two sets' picture and depth copies and the aimed optics' cover, 20 bytes. With a
margin the scene's depth is render scale's own and the output's stays (Scaleform's: 4 bytes an
output pixel). The Hi-Z levels are 512 x 256 whatever the scene (options +B8h, +BCh); the
luminance chain, the scattering tables, the shadow maps and the HUD layers do not follow it.

| Output | Scene, margin | The frame's targets (113.1 B) | With the warp's own (133.1 B) | More than without a margin |
|---|---|---|---|---|
| 1920 x 1080 | 1920 x 1080, none | 223.7 MiB | 263.2 MiB | - |
| 1920 x 1080 | 2208 x 1224, 15 % | 291.5 MiB | 343.0 MiB | +87.7 MiB |
| 1920 x 1080 | 2400 x 1368, 25 % | 354.1 MiB | 416.7 MiB | +161.4 MiB |
| 2560 x 1440 | 2560 x 1440, none | 397.6 MiB | 467.9 MiB | - |
| 2560 x 1440 | 2944 x 1680, 15 % | 533.5 MiB | 627.8 MiB | +174.0 MiB |
| 2560 x 1440 | 3184 x 1824, 25 % | 626.4 MiB | 737.2 MiB | +283.4 MiB |

(Without SSR 4 bytes a pixel less.) All of it is device memory the engine and patch 424's render
scale make without CPU access (create_render_target's default usage, the layers' own descs: no
CPU access): LIKELY none of the process's address space under DXVK (a device-local image with no
host access is not mapped into the process), not measured. What would have cost more (device memory, and
the uploads' staging, which DXVK maps) is the texture streamer wanting finer mips for a wider
scene: given the picture's size, it wants none more.


**The turn and the crop are one mapping** (`homography::warp(projection, crop, frame, shown)`):
an output pixel's uv through the picture's projection to a direction, turned, through the frame's
projection (the picture's widened by the crop) to the frame's uv. The same two views are
`Warp::Unturned` (no float identity through a divide). The constant: rows' xyz the matrix (the
identity for Unturned), the first two rows' w the crop's origin in frame texels (0 without a
margin, which is what every frame before the margin set). present.ps (`render-scale@5`):

- unturned (never set, or the identity): `present(uv, shown, origin)`: at 100 % a point sample at
  the centre of the output pixel's own texel, (floor(uv x shown) + origin + 0.5) / frame (with no
  margin uv as it is, a select: the instructions before the margin); above it the resolve of the
  middle, its centre `uv x shown` as before and its texels offset by the origin and clamped at the
  frame's edges; shown = the frame's size less twice the origin, the footprint ddx(uv) x shown;
- turned: the output pixel's own frame pixel `(uv x shown + origin) / frame` (with no margin its
  uv as it is, a select: a frame without a margin turns exactly as before); first person there:
  the picture's own pixel as unturned; else the matrix's fetch, clamped at the frame's outermost
  texels (the margin's outer edge), the walk past the first person in frame space as before. One
  call of the resolve in the turned path, as before (the program 40,052 bytes, 39,144 before).

The frame's record (`layers::Record::crop`) carries the crop it was drawn with, and the pictures
between frames turn the published frame by it (the same program, `frame_picture.sh`'s
`present.ps.dxbc`, the same 48 bytes).

**The setting.** `SKHID_FRAME_WARP_MARGIN=<percent>`, 0 to 50 (a `%` after it is taken), read once
at patch 420's start (memory.arenas_ready, before the device: the scene's size cannot change in a
running game); unset, 25 while `SKHID_FRAME_WARP=on`. 0: no site of patch 424 is written and
render scale's are as without the warp. Off (`SKHID_FRAME_WARP` not on): nothing of it runs. The
log: `frame warp margin: 25 % (SKHID_FRAME_WARP_MARGIN): the frame drawn 3184x1824, the picture
shown its middle 2560x1440 from 312, 192 (the projection widened by the frame over the picture on
each axis), output 2560x1440` at each making of the targets; `frame warp margin: none ...` and why
(0, not a percent, a site refused); `frame warp margin: the frame would pass 8192 pixels a side:
drawn without the margin, ...`. Patch 424's sites (`frame_margin.toml`, all installed on demand at
the start with a margin; `sites_026g.tsv`): `projection.arrived` 0x118319, `render.streaming_size`
0x13D443, `lod.extents` 0x16F28C, `grass_lod.extents` 0x1CC7F7, `screen_factor.extents` 0x15907F,
`cascades.ray` 0x174499; none has a branch into it.

**The draw calls.** The frame's frustum: at 65 degrees and 16:9, 97.1 degrees across, 1.658 sr;
25 % at 1440p 109.4 degrees across, 2.151 sr (x 1.30), 15 % 105.0, 1.972 sr (x 1.19). Things spread
over the horizon scale with the angle across (+13 % and +8 %), things all round with the solid angle
(+30 % and +19 %): the models, their shadow casters for the camera's LOD, grass patches, decals,
lights and probes in the margin are culled in and drawn, each with its draw calls and its share
of the visibility and Hi-Z work, on the render thread a slow PC pays it on. Every full-screen pass
works s_x s_y times the pixels: 1.58 at 25 %, 1.30 to 1.34 at 15 % (the table). Not measured.

**What changes in the picture** (none of it measured):

- Better: the TAA and motion blur find history and neighbours beyond the picture's edge (no edge
  rejection there); patch 240's contact occlusion and SSDO read real depth past the edge (the
  lighter band at the edges goes); SSR finds what is just past the edge; bloom and god rays take
  the light of a bright thing or the sun just past the edge (as a wider screen would).
- Different: the eye adaptation measures the whole frame, a view 1.2 to 1.3 times wider: the
  exposure follows what is in the margin too; the vignette (off on match maps, on in some lobby
  environments) and the aberration (patch 94's overdose, an environment's) are centred on the frame
  and reach the frame's edge, so they are weaker at the picture's edge (their radius 1 / s); lens
  dirt, laid over the frame's uv, is magnified by s; the dithers keyed on the frame's pixel and not
  periodic (the local lights' PCSS rotation, interleaved gradient noise) take other values in the
  middle; the sun's shadows past a cascade's reach in the margin.
- The same: the gun, the hands, the reticle and the marks (the lens folded, the marks centred), name
  tags and markers (the logic's projection), LODs, shader LODs, shadow casters and grass at the
  picture's edge (the folds), the cascades' reach (placed by the picture's frustum), the textures'
  mips (the streamer's size), screenshots.

**The test** (a game run arranged with the owner; this branch's exe with the pack `render-scale@5`,
`tools/test-patch <setup> $SKHID_PACKS_DIR/render-scale-5 --exe <name>`; `SKHID_FRAME_WARP=on`
`SKHID_FRAME_WARP_STATS=1`, `SKHID_FRAME_WARP_LIMIT=30` as the feel test):

- Runs of `SKHID_FRAME_WARP_MARGIN=0`, `15` and `25` (Windows: `set`, then `Skhid.bat` in the same
  window). The log's `frame warp margin:` line with the sizes, and `frame warp: the first turned
  picture ...; the depth the scene's own ..., taken`.
- The edges in a turn: at 0 the sides stretch as in the first test; at 15 the stretch begins later
  and narrower, at 25 a turn of up to about 6 degrees within a frame shows no stretch at all
  (turning steadily at 90 degrees a second at 30 frames a second). Flicks still stretch past the
  margin.
- The still picture exactly as without the margin: screenshots (F12) with the mouse still at 0 and
  at 25, the same place: the gun, hands, the reticle of a collimator and of a scope aimed, name tags
  and the markers over players, LODs at a distance (a Kamaz or UAZ at 80 to 120 m, London's
  buildings), shadows and grass at the picture's edges, the sun's shadow's far end, textures'
  sharpness. Expected different: the exposure where a bright thing is just off the picture, bloom
  near the edges, the lobby's vignette.
- The frame rate: the stats' frames a second at 0, 15 and 25 with the limit off
  (`SKHID_FRAME_WARP_LIMIT` unset, the Settings' limit off): GPU-bound, about 1 / 1.3 and 1 / 1.6
  of the frames at 0; on a CPU-bound place the visibility's draw calls.
- Wrong signs: the picture zoomed out (the pack is @4: no crop) or in, the gun larger or smaller
  than at 0, a mark off the centre, name tags off their heads, a black or stretched band at an edge
  with the mouse still, shadows popping at a distance, blurrier textures.

**Not known** (read, not run): that Direct3D and DXVK make every target at the frame's size as
render scale's (render scale's machinery, run at 125 and 150 %, at 100 % with a margin never);
the frame rate's cost; how the exposure and bloom change look in play; a lens dirt map's look;
that no shader of the game's own (the stock post-process, the forward and particle programs)
assumes the picture's angle other than through its constants (the repo's are read; the stock
blobs not); the cascade placement's 3 % (from the code, not drawn).

### The gun layer (patch 420)

**Status: designed (2026-12-20, from the exe read statically; nothing of it run). Step 1 below:
see its own status line.**

The problem. A turned picture slides the world behind the gun, the hands and the sights, which
stay where they were drawn. What the turn uncovers beside them was never shaded: the frame holds
first-person pixels there. present.ps fills that strip by walking past the first person along the
turn to the nearest world pixel: a stretch beside the gun on every turn, as wide as the turn made
during the frame's age (tens to hundreds of pixels at 30 frames a second, "The first feel test").
The goal: the world complete behind the first person, the first person in a layer of its own, the
picture the world turned with that layer laid over unturned.

#### How the first person is drawn today

What makes a surface first person: its model's foreground byte (render model +114h, written by the
game's thread: `weapon::set_foreground` 0x243D40 for the gun, its optic's idle and aimed models;
the first-person view switch, 0x1F38AF and 0x1F38DD, `scene_renderer::set_model_foreground`
0x252A0 for two of the player's models, LIKELY the arms) or the surface's own +63h
(`engine::world::set_model_foreground_by_id` 0x1187D0). Every renderer reader of the two
(0x1773E6, 0x192DC4, 0x1AB415, 0x1ACE85, 0x1B18D5; the model copy 0x14AF09 and the constructor
0x157E7A aside) is a draw list's filter; the visibility, the shadow casters and the particles read
neither. `foreground_begin` (0x13E010, gated by `r_foreground_pass` 0xA71BC6) sets the viewport's
greatest depth to renderer +A8h (0.12, `set_viewports` 0x11C080), copies the context's projection
(+4F58h: the world's, the jitter in it), sets its depth terms for near +A0h (0.03) and far +A4h
(40) (patch 161/219's weapon-view scale at `weapon_view.foreground` 0x13E0C2), pushes it on the
context's stack (+498Ch, 0x141F70) and makes it current (`set_p` 0x14A6F0); `foreground_end`
(0x13E120) pops it and puts the viewport back. Its callers are the whole list of first-person
passes: 0x177C9E, 0x1930AF, 0x193112, 0x1932D7, 0x1AB87C, 0x1ABB17, 0x1ABD91, 0x1AD63C, 0x1B1DF6.
PROVEN (instructions read, every call of both found).

| Pass (slot) | The first person | What of the world it touches |
|---|---|---|
| Visibility (before the stages) | in the camera's list like any surface (0x1B790D); its hi-Z answers kept visible (patch 213) | the hi-Z tests the world's surfaces against the frame before's rt 9, which holds the first person: a surface wholly behind the gun from the eye is culled (it is hidden in the picture) |
| Sun cascades (0) | casters are the scene's surfaces with mask 2 in a cascade's frustum (0x17515E): nothing tests +114h or +63h, so a first-person surface casts where its category bit 1 is set (the model's data, not read) at its true place (the eye's) | its shadow, if cast, falls on the world as any caster's |
| G-buffer (1, 0x177A20) | drawn first: `foreground_begin`, `render_models(fg 1)` 0x177CAE, `foreground_end`; then grass, the G-buffer particles, the world `render_models(fg 0)` 0x177CD2 | the world's fragments behind it fail the depth test: every G-buffer target and the depth hold only the first person there |
| Linear depth (1, 0x177CDE..0x177D2C, `copy_depth_rt.ps`) | its depth 0..0.12 linearised with the world's near and far: z = n f / (f - d (f - n)), so every first-person pixel lies between n and 1.136 n (n the world's near), a thin shell just past the world's near plane, for every pass after | - |
| Decals (2), pre-rain (4) | a decal box reaching the shell paints it; rain wets it as it wets what is at the eye | - |
| Distortion accumulation (3) | its depth hides what distorts behind it | - |
| AO (5: SSAO, SSDO, patch 240's contact) | reads rt 9 and rt 10 (5.6): the gun's own relief, squashed into the shell, occludes itself; world samples lie 8 times or more deeper, nothing by the ratio tests (SSDO: within its 0.5 m falloff only when a wall is within about half a metre of the eye) | the world beside its silhouette sees its depth: a faint darkening at the edge |
| Ambient (6) | the probes, ambient volumes and ambient lights whose volume holds the shell (the eye) light it; SSAO applied | - |
| Local lights (7) | the lights whose volume holds the eye light it, each with its shadow map (rendered just before its draw, one map per size shared, `render_light` 0x1949B0) | it casts into those maps where flagged |
| Sun shadow mask (9) | cascade 0 at the shell: in shade where the eye is | - |
| Sky (10), composition (11) | composed as any geometry pixel (stencil != 0) | - |
| Atmosphere on geometry (12) | fogged by the shell's distance (about n: nothing to see) | the god rays' mask (rt 9) sees it as geometry: the gun occludes the sun's rays |
| Forward sky (13, 0x1ABAFB) | world group 1 (material +0Ch set), then the first person's group 1 (0x1ABB17..0x1ABB2F) | - |
| SSR, water (14) | world water, then the first person's (0x1AD63C..0x1AD653; none known) | SSR's rays can hit its depth |
| Forward (15) | the emission of every opaque surface (patch 385: the first person's after `foreground_begin`), world group 0, then the first person's group 0 (0x1ABDA0) | its glow beside it before patch 385 |
| Forward lighting (16) | not drawn (`render_forward_lighting` with fg 0) | - |
| Rain (17), particles (18, 20) | every particle at the world's projection (`render_particle_entries` 0x14BFD0 reads no foreground): muzzle flash and smoke are such particles, emitted at the fire point (+620h) or a bone, depth-tested (LIKELY: the forward compile's LESS_EQUAL), so never over a first-person pixel; the flash is beside the gun on screen only where the world's projection puts the muzzle (at a weapon angle of its own, not quite at the drawn muzzle) | their light (particle lights, 0x14F200) lights the world and the shell |
| Distortion, OLTA (19), volume fog (21) | over its pixels where they reach | the distortion near its edge can sample it |
| Foreground (22, 0x1AF360) | `stage_forward::execute_foreground` (0x1AB750): both first-person groups again (every first-person forward surface is drawn twice a frame, once in 13 or 15, once here), then `stage_lights::execute_foreground` (0x192C70): the first person's forward lighting | - |
| Post-process (23) | motion vectors: the world's, then the first person's at the front of the depth range with no motion (patch 215); the luminance's mean counts its pixels; bloom from everything; patch 386's marks after bloom; TAA holds it (patch 215, temporal-aa@17); motion blur leaves it | its bright parts (emission, the flash) bloom onto the world |
| Screen image | present.ps: below 0.12 kept, the rest turned | - |

So nothing behind the first person is ever drawn: no G-buffer, no light, no colour. Only a pass
that draws the world's G-buffer without it, and lights it, makes that world.

Other ways the engine draws things into targets of their own: none for the first person. The
lobby's weapon is a model of the one scene (its player's held item, `client_patch.md` 3.30); game
icons are baked; `game::tick` draws one scene a frame (0x1ECD57). The picture-in-picture draft
(#2540) renders a second view, a whole frame with its own cascades: for the gun that frame would
hold no world, so no world's shadow or light blocked by it. Not a fit.

#### The designs

**(a) The first person as a frame of its own.** The world's passes run without the first person;
the first person's own passes then run into targets of its own (G-buffer, accumulators, colour)
and go through a post-process of their own. Exposure can be shared (one value a frame), the LUT
and the curve too; the layer's antialiasing cannot be the frame's: TAA works on the composed
picture (its history, its neighbourhood clamps at the gun's edge, patch 215's held pixels), and
a gun with no TAA shows its jitter (the foreground's projection carries the frame's, half a pixel
a frame) and aliased edges. Every lighting stage twice, every post pass for the layer: the
picture with the mouse still is not today's at the gun's edges and in its antialiasing. Rejected.

**(b) The late first person** (the recommendation). One post-process, on the frame composed as
today; the world complete before the first person is added.

1. The G-buffer draws the world alone (the first person's `render_models` at 0x177CAE left out);
   every world pass up to slot 21 runs as today and shades the world behind the gun. The first
   person's early forward draws (13, 15), its emission (15) and its water (14) move after it.
2. At slot 22's start the frame's colour (generic0) is the complete world: copied, the *world
   picture*.
3. The late first person, on a depth-stencil of its own (as built: the scene's depth copied, its
   stencil cleared): its G-buffer drawn into the frame's G-buffer targets (the world's values
   there are spent), its linear depth, then the deferred stages again over that depth-stencil (2
   decals, 4 pre-rain, 6 ambient, 7 local lights, 9 sun shadow mask, 11 composition): every one of
   them already tests its own stencil and depth, so with only the first person marked they shade
   only its pixels, as in a frame whose scene is the first person. The composition writes
   generic0 there, over the world.
   Only the lights, probes, ambient lights and volumes whose volume can hold the shell are given
   to the second pass (the visible lists swapped for the pass): a light that cannot reach it
   draws nothing on its pixels anyway, and every shadowed light given again renders its map
   again. AO is not run again: the world's pass computes it once over the world with the first
   person (below), which is today's AO everywhere.
4. The first person's depth merged into the scene's depth-stencil and rt 9 made again from it:
   what the post-process, the marks and the glass cover read is today's.
5. Slot 22 (the first person's forward surfaces), the post-process: as today, on the frame as
   today.
6. The world picture post-processed with the frame's own programs (below) into the frame's
   world layer, kept with the frame in the layers' set; present.ps takes it at every
   first-person fetch point. The walk goes.

What the world's pass needs of the first person, kept exact:

- AO: today's is computed over the G-buffer with the first person in it. The world's AO stage
  gets a normal target and a linear depth with the first person drawn in (copies of rt 10 and of
  the depth, the first person's G-buffer drawn into them, rt 9's fill of that depth), the views
  of rt 10 and rt 9 swapped for that stage (the engine's objects keep their views at +14h and
  +1B4h: what every bind reads at each apply). Its histories stay today's.
- The god rays' mask (slots 10 and 12): rt 9 with the first person, the same swap.
- The hi-Z (the next frame's visibility copies rt 9): the world's own rt 9, so that what is behind
  the gun is drawn (W is complete); a copy kept and swapped there.

**(b') The first person lit forward** (the `forward_lighting` family: three lights with the sun's
cascades) instead of the second deferred pass: no SSAO, SSDO, probes' blend or a fourth light;
the gun would look otherwise with the mouse still. Rejected.

#### The world picture's post-process

The frame's post (10) on C, today's, untouched. The world picture W, HDR, needs the frame's own
tone: its exposure (one value a frame), its bloom, its god rays, its LUT, its grain and vignette,
its gamma. The way that is exact for every programme of it (0.26g's, patch 350's 0.11e, the DOF
variants): draw the frame's own programs a second time with W in place of the frame. Right after
the complex blend's draw (`stage_postprocess::execute` 0x1B2C74: generic0 into generic1, the
program, its constants and every other texture still bound) the same pixel program is drawn once
more into a target of ours with W's view in the slot that holds generic0's; right after the final
encode (0x1B2E48: copy_rewrite's `copy_image.ps` or the sharpen's second technique, into rt 52)
the same, its input W's toned picture, its output W's layer (an RGBA8 target of the scene's size).
Our vertex shader for both: a triangle over the target with SV_Position then TEXCOORD0, the
inputs every one of those programs declares (the stock and the 0.11e sources read: complex blend,
copy_image, sharpen). Not done for W: FXAA, TAA and motion blur, the aberration's last pass: in a
turn the strip is the frame's world without its antialiasing (its jitter, half a pixel a frame)
and unblurred where C's world is blurred. The way to those: the step 4 below.

#### What it changes in the picture with the mouse still

Nothing at a pixel the first person does not cover but:

- the world's surfaces drawn behind the gun that the hi-Z culled before (hidden by the gun: no
  picture change, a cost);
- SSR's rays no longer hit the gun (water reflects the world behind it), the distortion near its
  edge samples the world, OLTA's row beside it reads the world's row: one to a few pixels at its
  edge, and only where those meet it;
- the first person's early forward draws come after rain, particles, distortion and volume fog
  where those lie behind its glass (today they are drawn over the glass's first draw and under
  its second): visible only where such an effect lies behind a lens or glass.

On the first person's pixels: everything as today (its G-buffer, its depth and rt 9, AO from the
world's pass with it, the lights and probes that reach it, the sun at the shell, the composition,
its emission and forward surfaces, the post-process, TAA), but its fog (atmosphere on geometry and
volume fog, at the shell's distance: under a level of 255), a decal or rain modification made
before its G-buffer is drawn (both run again for it), and the god rays drawn over it (they are
the frame's, over C, as today).

#### The layer, its depth and its transparency

- The world needs no depth of its own: the turned world is fetched from W at first-person fetch
  points and from the frame elsewhere; the first person is the frame's pixels below 0.12 (the
  mask as today), laid over unturned. Its coverage is that mask: an antialiased edge pixel is
  kept as the frame drew it (its world part included, one pixel).
- The aimed optics' cover stays: it is what makes a mark, a lens ring or an emitter first person
  (depth 0); W then is the world behind it. See-through glass (not covered) turns with the world
  as today.
- First-person particles (the flash): in step 3, drawn after W into C only, made first person by
  the cover's rule (light or alpha over the threshold). Which emitters are the first person's: an
  emitter whose parent (`render_particle_emitter_instance::parent_ptr` 0x164120) or bone matrix
  (`particle_engine::get_bone_matrix` 0x14F3C0) is a first-person model's; not read further.
  Their lights stay particle lights (they light the world as today).
- Shadows: the cascades and the local maps are drawn as today, the first person's casters in them
  (it shades the world as today); the first person receives the sun's mask and the lights' maps
  at the shell, as today.

#### Costs

- GPU: the first person's G-buffer drawn three times (the AO copies, the late pass; a handful of
  surfaces), two full copies (rt 10 and the depth) and one fill for the AO's inputs, a copy of
  generic0, the second deferred pass over the first person's pixels only (the full-screen fills
  early-reject by stencil elsewhere), the shadow maps of the lights given to it again, the depth
  merge and a fill, two full-screen programs for W. Not measured.
- Render thread: the late pass's draws: the first person's G-buffer, a mask and two draws for each
  light, probe and ambient light that reaches the eye (a few) and for each of a shadowed point
  light's faces, those maps' casters, the sun's cascade 0, the composition; the copies and fills.
  On a slow PC a few hundred draws while standing in a shadowed point light's range, tens
  otherwise. Not measured.
- Video memory (device memory, no CPU access: LIKELY none of the 32-bit process's address space):
  per scene pixel the first person's depth-stencil 4 bytes, the AO's normal and depth 8, W 4, its
  toned picture 4, its layer in each set 8: 28 bytes, 155 MiB at 3184 x 1824 (2560 x 1440 with
  the margin), 55 MiB at 1920 x 1080 without one. W could be the first person's screen box alone
  (a later saving).

#### The order of building, each step leaving the game working

1. **The world picture and its post; the first person's forward surfaces after it.** W copied at
   slot 22's start; the first person's early forward draws (slots 13 and 15) moved to that point,
   after the copy (`execute_foreground` called once more there: each first-person forward
   surface still drawn twice); W's post (the frame's complex blend and encode drawn again); its
   layer kept in the layers' set and given to present.ps (`t_srp_frame_world`, render-scale@6) and
   to the pictures between frames. present.ps takes W where the fetch point is the cover's (depth
   0: marks, lens rings, emitters) and still walks past the G-buffer's first person. The stretch
   beside a mark goes; the pipeline of W is the one step 2 needs.
2. **The late first person** (b's points 1, 3, 4; the AO and god-ray swaps; the hi-Z's copy):
   W valid behind every first-person pixel; present.ps takes W at every first-person fetch; the
   walk retired.
3. **First-person particles in the layer.**
4. **W antialiased and blurred as the frame**: a TAA history of its own for W (the frame's
   motion and depth), the motion blur's pass drawn again for it.

#### Step 1 as built (patch 425)

**Status: implemented, compiled and linked (the exe of this branch, revision byte 110 for the test:
`frame_gun` 5,140 bytes of code, `frame_warp` 24,191; the arena at 96.5 % of its limit 0x440000,
156,468 bytes left), unit-tested (`cargo test -p patches -- frame_gun frame_warp::layers frame_layers
device_context`, 16 tests: the world picture's three steps in order for one frame, the upcoming set
is the screen image's and never the published one, `Behind` in the rows' last word, the world layers'
memory), the shaders compiled with the game's fxc and flags (`frame_layer.sh build`: frame_world.vs
692 bytes, the three blobs before it unchanged; `frame_picture.sh build`: present.ps 40,636 bytes,
40,052 before), the pack `render-scale@6` built (`present_pack.py`; its program byte for byte the
exe's copy; its row in `release/content.tsv`), the offline draw run (`tools/check temporal-aa`,
below), `tools/check render-scale`, `frame-layer-shaders`, `frame-picture-shaders` pass. Not run in a
game: not under Wine, not on Windows.**

**The offline draw** (`tools/check temporal-aa`, Wine's D3D11 on llvmpipe, `temporal_aa.c`'s
`check_gun_clear_as_v5` and `check_gun_world`), over a frame with first-person bands (depth 0.05)
and a cover's columns (depth 0):

- with row 2's w clear, `@6` draws `@5`'s picture byte for byte: 121,540 pixels, no margin and a
  margin of 8 and 4 texels, a warp never set, the identity and three turns (a shift right, one left
  with a lift, a small turn with perspective), at 100 %, 125 % and 150 %, a world picture bound at t2
  and not;
- with it set and a world picture bound, a turn of three frame pixels (no margin at 100 %, 125 %,
  150 %, a margin at 100 %): a world pixel whose fetch lands on the cover takes the world picture's
  texel there (467 pixels with w 1), on any first-person pixel with w 2 (897), every other pixel is
  what w clear draws (the first person kept, a fetch, a walk past the deferred first person).

The checks before it (@3's picture never set and at the identity, @4's turns without a margin, the
margin's middle and its turns) pass on @6 as on @5.

**With an older pack** (render-scale@5 or before in the game, this exe):

- `SKHID_FRAME_WARP_GUN_LAYER` off (or unset): nothing of patch 425 is written or run, the layers
  have no world layer, row 2's w is 0; the frame's own picture is @5's, and the pictures between
  frames are drawn by the exe's copy of present.ps (@6's source) with w 0, which is @5's picture byte
  for byte (the offline draw above). What feat/frame-warp draws before this piece.
- `SKHID_FRAME_WARP_GUN_LAYER=on`: the first frame with a world picture binds it by name; @5's
  program has no `t_srp_frame_world` (ps_texture_set answers 0: the handler is the program's own
  list after each apply_pass, so a 0 is a name the program's reflection lacks), so the frame's w is
  0 (its own picture walks as @5 does) and `frame_gun::refuse` stands the gun layer down for the run
  with one line, `frame warp gun layer: off: the screen image's present.ps has no t_srp_frame_world
  (is the pack render-scale@6 in this game?); ...`. From the next frame the gate is off (the early
  first-person draws where the game draws them), slot 22's start draws none more, no world picture
  is made, and the layers are made again once without world layers (their `made again` line; the
  published frame dropped for that frame). Never a world picture where the program cannot take it:
  the depth-mask path.

Behind `SKHID_FRAME_WARP=on` and its own `SKHID_FRAME_WARP_GUN_LAYER=on` (read at patch 420's start;
any other value, or none: patch 425's three sites keep the game's bytes, its member of patch 386's
site is gated off, the layers have no world layer, everything as before). Modules: `frame_gun.rs`
(the logic), `vostok/frame_gun.rs` (the sites' views, the world picture's targets, the re-draw),
`frame_warp/layers.rs` and `vostok/frame_layers.rs` (the world layer of each set, the record's
`Behind`), `shaders/sm_4_0/frame_world.vs`, present.ps (`render-scale@6`).

Per frame, on the render thread:

- **The early first-person forward draws skipped**: patch 425's member of `forward.reticle`
  (0x1AB433, order 1 after patch 386's on_surface; gated) skips every first-person surface of the
  early passes (`render_stage::foreground`: render_forward_models' return 0x1ABB2C, slot 13, or
  0x1ABDA5, slot 15) by the site's exit (0x1AB570, the next surface). The world groups, patch 385's
  first-person emission and slot 22's own draws are untouched.
- **`foreground.start`** (0x1AF372, stage_foreground::execute after its marker, ESI the stage; 9
  bytes, no branch into them): generic0 (the render target table's +22FCh, the renderer context's
  +119Ch, slot 15's +4) copied into the *world picture*, a texture of ours of its desc; then slot 15's
  `execute_foreground` (0x1AB750) once more: the first person's forward surfaces, both groups, the
  draw each had in slot 13 or 15; slot 22's own call draws them again next, as before. Patch 386
  takes both calls as its late pass (their return addresses), so the marks are skipped in both and
  drawn once after bloom, the glass noted, as before.
- **`postprocess.blended`** (0x1B2C7E, right after the complex blend's draw into generic1, 6
  bytes): the blend's pixel program drawn once more by our triangle (`frame_world.vs`: SV_Position,
  TEXCOORD0) into the world picture's *toned picture* (a texture of generic1's desc), every pixel
  slot that holds generic0's view (res_texture +1B4h) given the world picture's; its constants,
  samplers, the luminance, bloom, god rays, LUT and grain textures as the engine bound them for the
  frame. The game's state saved and set again (`Real::save`; the slots past 0 and 1 by hand).
- **`postprocess.encoded`** (0x1B2E52, right after the frame's encode into rt 52: copy_rewrite's
  `copy_image.ps` or the sharpen's second technique, 8 bytes): that program drawn once more, its
  generic0 or generic1 slot the toned picture, into the *world layer* of the set the frame's screen
  image will keep (`Frames::upcoming`, never the published one): an RGBA8 render target of the
  engine's (`create_render_target`, a colour target), the picture's size.
- **The screen image** (patch 420's `on_screen`): when the three steps were made for this frame
  (`frame_gun::world_of`: each step only after the one before for the same frame), the layers bind
  that set's world layer as `t_srp_frame_world` (by name, as the depth) and record where it holds
  the world (`Record::behind`: `Glass`; `Nothing` without it, for layers made at that frame, or a
  program without the name: `render-scale@5`), which goes into the warp's row 2 w (1 or 0).
- **present.ps** (`render-scale@6`): a turned pixel whose fetch point is first person takes the
  world picture's texel there when row 2's w is 2, or 1 and the scene's depth there is the cover's
  0 (a mark, a lens ring, an emitter); else the walk as before. The pictures between frames bind the
  published set's world layer at t2 and the record's `behind` in their rows (`Kit::draw`); the
  exe's own copy of present.ps (`frame_picture.sh build`) is the same source.

What it changes with the mouse still: no pixel of present.ps's unturned path (row 2's w is read
only in the turned one). In the frame: each first-person forward surface's first draw comes after
slots 14 to 21 instead of in 13 or 15, so world forward surfaces, rain, particles, distortion and
volume fog that lie behind a first-person glass or lens are no longer drawn over its first draw
(they are under both draws now). Nothing else of the frame changes (the world picture and its post
are draws of ours into targets of ours).

What a turn shows: beside a collimator's dot or ring, a reticle, a lens ring or an emitter the world
as the frame drew it behind them, post-processed as the frame but without its FXAA, TAA, motion blur
and aberration (a few pixels a mark: their jitter and aliasing). Beside the G-buffer first person
(the gun, the hands, a housing) the walk as before (step 2). A mark lying over the housing (the
cover keeps it where it passes the housing's depth) has the housing in the world picture: a sliver
of it beside the mark in a turn, until step 2.

Not drawn: the world picture with the post-process off (`execute_disabled`: no complex blend, no
encode; the frames walk). The shape of the targets is generic0's and generic1's at slot 22 (made
again at a change, with a line).

Costs (not measured). GPU per frame: a copy of generic0, two full-screen draws at the scene's size
(the complex blend and the encode again), the moved early draws (as many as before). Render
thread: two re-draws (some 40 context calls each with the save and the setting back). Video memory
(device memory, no CPU access): the world picture 4 bytes a scene pixel, its toned picture 4, a world
layer in each set 8: 16 bytes, 89 MiB at 3184 x 1824 (2560 x 1440 with the margin of 25 %), 32 MiB
at 1920 x 1080 without one. The arena: the patch's code and present.ps's 584 bytes more.

The log: `frame warp gun layer: on (SKHID_FRAME_WARP_GUN_LAYER=on): ...` at the start (or `none
...` and why: a site refused); `frame warp gun layer: ready: the world picture <w>x<h> and its toned
picture` at the first frame (`made again` after a change); `frame warp gun layer: no world
picture, the turns walk past the first person: <why>` (the device refused a target); the layers'
`frame layers: ready: ...; 11 textures, ...` (9 without the gun layer).

What only a game run shows (`SKHID_FRAME_WARP=on SKHID_FRAME_WARP_GUN_LAYER=on`, the pack
`render-scale@6`, beside a run without the second switch):

- The log's three lines, no `no world picture` line.
- Aimed through a collimator (Cobra, Aimpoint, an EOTech's ring), a magnified scope (PSO-1, ACOG,
  Leupold: the lens ring), a chosen reticle pattern, the HK416's own EOTech: a slow turn and a
  flick against a bright sky and a dark room. Right: the world beside the dot, the ring and the
  lens's dark band is the world's, not stretched; the dot, the ring and the band stay put. Wrong: a
  frozen patch or a copy of the mark beside it, a black, grey or HDR-bright patch (the post drawn
  wrong), colours there unlike the world around (exposure, LUT, gamma), the whole view through a
  scope frozen.
- At rest, aimed and at the hip: screenshots (F12) with and without the second switch, the same
  place: the same picture, but where rain, smoke or a fire's particles lie behind a scope's lens or
  glass (they are under its first draw now).
- The frame rate with and without the second switch (the two re-draws and the copy).

Not known (read, not run): that the complex blend and the encode drawn by our triangle read the same
uv as the engine's quad (fill_surface's corners 0 and 1 at the target's edges, read in its code,
not drawn); that no variant of the complex blend (patch 350's, DOF) reads its frame from a slot the
re-draw misses (any slot holding generic0's view is replaced); DXVK's and Windows' treatment of
the engine's views left bound (the same as the layers').

#### Step 2: the late first person, its answers and its plan

**Status: built (2026-12-20), behind `SKHID_FRAME_WARP_GUN_LAYER=on`: compiled, its unit tests and
the exe's link pass (`frame_gun` 10,192 bytes of code; the arena at 96.7 % of 0x440000, 148,276
bytes left); never run. Patch 425's `gbuffer.first_person` and `renderer.stage` hooks,
`vostok/frame_late.rs`.**

The open questions of step 1, answered (read in the exe, none run):

- **How a stage runs.** `renderer::execute_stages` (0x13BCA0) walks the renderer's stage vector
  (+150h..+154h; EBX the place, ESI the stage, EDI the renderer at 0x13BE15) and calls each
  non-null stage's vtable +4 with ECX the stage; each tests its own enable byte and effects inside.
  So a stage is run again by that same call, and which slot is running is (EBX - [EDI+150h]) / 4 at
  0x13BE15 (`renderer.stage`, a site before the call: 7 bytes, `mov edx,[esi]` / `mov eax,[edx+4]` /
  `mov ecx,esi`; the one branch to it, 0x13BDE6, lands on its first byte).
- **The lights.** `stage_lights::execute` (0x193360, slot 7) binds RT0 `accum_diffuse` (rt 31) and
  RT1 `accum_local_lights_specular` (rt 7, with SSR) or `accum_specular` (34) with the base
  depth-stencil, then for each light of the scene view's visible list (+14CDCh..+14CE0h) not
  disabled (+2A9h) and not hi-Z-occluded without a refresh (+270h, +2A8h) calls
  `render_light(stage, light)` (0x1949B0, stdcall, `ret 8`) and clears +2A8h after. render_light
  makes the light's shadow map(s) just before its draws (one map a size, shared: a light drawn again
  makes its map again unless its maps are cached, `static_shadows`), then the mask and the two
  accumulator techniques (0x194E50..0x194F6A: both always drawn). The pass calls render_light itself
  for the lights it gives (the targets bound as execute binds them, and as execute does first,
  0x193415, `set_w` of the identity; only while execute itself draws lights: the stage's enable
  byte +0Ch, its vtable +24h, and the render option +110h): +2A8h is not touched (the world's run
  cleared it), so nothing of the next frame changes.
- **Which lights, probes and ambient lights reach the first person.** Its pixels lie, for every
  lighting pass, on the shell z in [n, 1.136 n] along the eye rays (the linearised depth of the
  range 0 to 0.12): within r = 1.136 n sqrt(1 + 1/m00^2 + 1/m11^2) of the eye (the frame's
  projection; about 0.2 m at a near of 0.1 and the margin's corners). A point light whose
  `range x sqrt 3` (its six faces' pyramids reach the cube's corners; the unshadowed sphere is
  range x 1.05), or a spot whose `range / max(cos(penumbra / 2), 0.1)` (the cone's bounding sphere),
  is farther than r + 0.05 m from the eye has no volume over the shell: it adds to a first-person
  pixel at most its attenuation's floor, `0.001^power` of its light, through the technique drawn
  where the volume's back faces are behind the pixel (LIKELY: the stencil states of the light mask
  and accumulators not read through). Those lights are left out (each shadowed one given would
  draw its maps again). The probes, ambient volumes and ambient lights are all given (their alpha
  falls to 0 outside their volume: exact), the lists as the frame has them: a mask and two draws
  each over the first person's pixels; a later step filters them by the same bound if the draws
  cost.
- **Who clears the accumulators.** `renderer::perform_surfaces_clearing` (0x13C660, at the frame's
  start): rt 31, rt 34 and (with SSR) rt 7 to 0 (`color_rgba(0, 0, 0, 0)`, 0x13C766..0x13C789), then
  rt 57, generic1, generic0 and the depth-stencil. The pass clears 31, 34 and 7 the same way before
  its ambient stage; rt 32 and 33 (the ambient lights') are the ambient stage's own clears; rt 8
  (the sun's mask) the shadow mask stage's.
- **The other stages run again.** Ambient (slot 6, 0x1826F0): skylight (off), the SSR mask fill
  into rt 36 (spent after slot 14), volumes (+1BD18h), probes (+16CF4h), ambient lights (+1CD24h),
  SSAO and HBA applied: nothing kept between frames. Shadow mask (9): the cascades' stencil volumes
  and passes into rt 8 over the bound depth-stencil; the cascades' maps are the frame's (slot 0, not
  run again). Composition (11): generic0 and (SSR) generic1 where the stencil is not 0: on the pass's
  depth-stencil only the first person's pixels. Decals (2): its copy of rt 10 into rt 11, its boxes
  over the G-buffer by stencil. Pre-rain (4, 0x17CA20): with rain, the rain's shadow map again
  (`render_rain_shadow_map` 0x17C2F0: a cost, the same map), technique 2's copy into rt 12 and
  the wetness (technique 0) into rt 15 and rt 10 by stencil; generic0 untouched. None holds a
  history. The AO's results the ambient and the composition read (rt 21, rt 29, the stage's own)
  are written by slot 5 alone, so slot 22 reads the frame's.
- **The hooks inside the stages run again.** `pre_rain.wet_gate` and `wet_apply` (the 0.21d
  maps' render), `ambient.skylight_*` (0.11 weather), `env_probes.*` (patch 203's tiers: its machine runs
  from a loop's first probe to its last, and a second loop is a run of its own),
  `composition.technique` and `constants` (0.44a's), `shadow_mask.cascade_constants` (patch 341),
  `gbuffer.bake_coordinates` (camouflage) and `weapon_view.foreground` (inside foreground_begin,
  already called nine times a frame): each reads its scene or its call's own registers and keeps
  nothing from one call to the next, so a second call a frame does what the first does.
- **The views' swap.** An engine texture's shader view is its res_texture +1B4h, read by
  `textures_handler<>::fill_changes_buffer` (0x3D6B5E) at every flush of a slot the program's apply
  made current: a view written there before a stage runs is the one every program of that stage
  samples, and the old one written back after. Who reads rt 9 (linear depth) and rt 10 (normal) in
  the stages swapped: slot 5 (AO): decode_position, the SSAO programs, SSDO, patch 240's contact
  ones, the filters, by name; slot 10 (the sky's atmosphere): only `god_rays_mask.ps` reads
  `t_position` (atmosphere.ps and god_rays.ps read none; with patch 223 slot 12 draws the god rays'
  apply alone), so rt 9's view swapped for slot 10 is the mask's; slot 12's fog reads rt 9 unswapped
  (the world's distances). The hi-Z (the next frame's `process_culling` copies rt 9 at the
  visibility, before the stages): rt 9 itself stays the world's own all frame (only its view is
  swapped), so the next frame's hi-Z tests the world alone.
- **The stencil after slot 22.** No pass after slot 21 tests it: the forward compile
  (0x1D8F40..) and the motion vectors' effect (0x1D55C3..) set no stencil (no `set_stencil` call
  there); the post-process's fills bind no depth-stencil. So the first person's depth merged back
  (below) is enough; the scene's stencil after it holds the first person's marks alone, which
  nothing reads.
- **One renderer a frame.** The late step is kept for the frame being drawn (`by_frame`), as
  step 1's world picture is: a second renderer running the stages in one frame (none today) would
  need its own.

**The plan as built** (per frame, render thread; the sites in `sites_026g.tsv`):

1. **Slot 1** (`gbuffer.first_person`, 0x177CA3, the fg `render_models`'s pushes; exit 0x177CB3
   past its call): the first person's surfaces of the frame's sorted list (render_models' list,
   [ebp-28h], those with +114h or +63h) kept (its other argument, [ebp-4], is a count of draws); its
   draw skipped. The world's G-buffer, its linear depth (rt 9) and everything after see the world
   alone.
2. **Before slot 2** (`renderer.stage`): the AO's inputs. rt 10 copied into N', the scene's depth
   into D' (an R24G8 depth-stencil target of the engine's), and the first person's G-buffer drawn
   into them (N' as slot 0, nothing in 1 and 2, D' the base depth-stencil, `foreground_begin`,
   `render_models(list, draws, 0, 1)`, `foreground_end`): N' and D' are today's normals and
   depth (the world drawn first and the first person after with LESS, against today's first person
   first and the world after: the same nearest, up to ties). P' = copy_depth_rt of D' (the G-buffer
   stage's own fill, 0x177CDE..0x177D2C, its `t_depth_render_target` D'): today's rt 9.
3. **Slot 5** (before it, after it at slot 6's start): rt 9's and rt 10's views are P''s and N''s:
   the AO is today's everywhere, its histories too.
4. **Slot 10** (before it, after it at slot 11's start): rt 9's view is P''s: the god rays' mask
   sees the first person as today.
5. **Slot 15**: patch 385's first-person emission is not drawn there (it would glow over the world
   at no first-person depth); the pass draws it.
6. **Slot 22's start** (`foreground.start`, step 1's): the world picture copied (step 1); then the
   late first person:
   - the scene's depth-stencil as it is now (the world's G-buffer and its forward opaque surfaces
     of slots 13 and 15) copied into the first person's own, its stencil cleared to 0, and that
     the base depth-stencil (backend +29D4h and +299Ch, which every stage binds and sets back);
     rt 9's view P''s (the first person's linear depth where it is: P' is today's rt 9);
   - its G-buffer into rt 10, 13, 15 as slot 1 binds them (the world's values there are spent),
     with LESS against the world: where a world surface is nearer, it stays hidden, as today, and
     only its drawn pixels are marked in the stencil;
   - rt 31, 34 and 7 cleared to 0; slots 2 and 4 run again; slot 6; the lights that reach the eye
     (render_light, the targets as slot 7 binds them); slot 9; slot 11 (generic0 at the first
     person's pixels); patch 385's first-person emission (render_opaque_models in its first-person
     pass, foreground_begin and foreground_end around it: it binds generic0 and the base
     depth-stencil itself);
   - the depth-stencils back, the first person's copied into the scene's: today's depth (the world
     with its forward surfaces and the first person in it); rt 9's view stays P''s through slots
     22 and 23;
   - step 1's early first-person forward draws, then slot 22 as today.
7. **The screen image** (patch 420's `on_screen`, first thing): rt 9's view the engine's again (rt 9
   itself still the world's); the world picture holds the world behind every first-person pixel:
   row 2's w 2 (`Behind::Everything`, only for a frame whose late pass ran), present.ps never walks.

Where a step cannot be taken the frame is drawn as today, never without its first person: the
targets are made (and made again at a new scene size) before slot 1 commits, and slot 1 skips the
draw only with them and a list of its surfaces (at most 256; more, and the frame draws it as
today); a target the device refuses is said once and the late pass is off for the run. If slot 2's
inputs could not be made the pass makes them at slot 22 (that frame's AO and god rays then saw the
world alone).

**The test of step 2.** With the mouse still, the composed picture is today's but for these, each
with why and how large:

- the first person's fog (atmosphere on geometry, slot 12, and the volume fog, 21: its pixels are
  composed after them): the lerp toward the fog by the alpha of the shell's distance, about n
  (under a level of 255);
- world forward surfaces that write no depth (glass, rain drops, particles) nearer the eye than
  the first person (within about 1.14 n): today drawn over it, now under it (none expected; the
  opaque ones hide it as today, their depth is in its test);
- the distortion and OLTA beside its edge (they sampled its colour, now the world's), SSR's water
  rays (they could hit its depth): one to a few pixels where those meet it;
- each light that does not reach the eye: at most `0.001^power` of its light on the first
  person's pixels (above);
- the first person's forward surfaces' first draws after rain, particles, distortion and fog
  behind its glass (step 1);
- the world's surfaces behind the gun that the hi-Z culled are drawn (hidden by the gun: a cost and
  no change; the world picture is then whole there).

Offline, the repo can draw only present.ps (tools/check temporal-aa: w 2 takes the world picture at
every first-person fetch, proven with step 1's check); the frame's passes are the game's own
programs run again, which only a game run compares (F12 with and without the switch).

#### Step 3: the first person's particles in the layer (designed, not built)

The muzzle flash and what else a weapon emits are particles (slots 18 and 20,
`render_particle_entries` 0x14BFD0, at the world's projection, depth-tested, no depth written). They
are in W and turn with the world, and the screen image's first person (its depth below 0.12)
does not hold them: in a turn the flash is smeared off the gun.

**What tells a first-person particle from a world one.** Two things, both of the emitter:

- it follows a first-person model every frame: attached to one of its bones (the particle library
  asks `particle_engine::get_bone_matrix` 0x14F3C0, `ret 0Ch`, whose second argument is the model's
  reference: [ref]+108h its render model instance, whose +114h is the byte render_models' first
  person filter tests), or given it as its parent (`render_particle_emitter_instance::parent_ptr`,
  +15Ch, the constructor's third argument stored at 0x1643E2; what that object is was not read);
- its particles live in its space (they move with it: the flash, the glow) rather than being left in
  the world where they were born (smoke, sparks, a shell's trail: the world's, though born at the
  muzzle, since they stay where they are when the view turns).

A particle is the first person's when both hold. To read before building: which of the two
attachments the weapons' effects use (the fire point +620h and the effects' configs), and the
library's flag for an emitter's space.

**The draw.** At slots 18 and 20 those emitters' entries are left out of the walk (kept as step 2
keeps the surfaces) and drawn at slot 22 after the late first person, as they are drawn today (the
world's projection, the scene's depth with the first person in it, their own blends): W holds none
of them, the composed frame holds them as today. A second draw of each into a transmittance target
T (R8 or, for a multiplying blend, RGB; cleared to 1, the late first person's pixels 0 by its
stencil) with the blend dest × (1 − source alpha) for an "over" particle and none for an additive
one: T(x) is how much of the world shows through the layer at x.

**The screen image.** With the frame F, W and T, a turn's picture at x is
F(x) + T(x) (W(fetch) − W(x)): the world pixel F = W gives W(fetch); the gun, T = 0, gives F; an over
particle of alpha a gives its own light plus (1 − a) of the turned world; an additive one its light
plus the turned world. No mask, no walk. This is exact for light that adds (the frame before its
post-process); F and W are the encoded pictures, so where 0 < T or a particle's light is not 0 the
tone curve's bend over the particle's light is the error (the flash: a few frames, bright). The
exact path keeps the layer in the frame's light (its own HDR target and T before the post-process)
and has present.ps apply the frame's encode to F's layer over the turned W. Which one: read the
final encode's program (what present.ps would have to repeat: the tone curve, the grading); if it
is a function of the pixel alone the exact path is the one built.

**With the mouse still** the picture is today's but for the first-person particles drawn after the
distortion and the volume fog (slots 19, 21) instead of before (the fog's alpha over a metre, and no
distortion is known to sit behind the flash).

## What a player gets, and does not

- Turning is as smooth as the display. Walking, other players, animations, recoil kicks and the
  zoom still step at the game's frame rate.
- With Vertical sync on too: the pictures, each whole (tear-free), no Present waiting for the
  display; the frames held to the display's rate by a timer, not by the display's refresh.
- A new picture at every refresh while turning, as many Presents as the display shows: a game
  slower than its display has each frame first shown at the display's next slot (turned then), its
  world's content up to an interval later than at once (16.7 ms at 60 Hz, 13.3 at 75, 6.9 at 144,
  4.2 at 240 at the most; about half of it on the mean, near nothing where the rates are whole
  multiples). A game at or above its display's rate presents each frame at once, as before.
- Beside the gun, a turn uncovers world that was never drawn: stretched without the gun layer; with
  its switch (step 2) the world as the frame drew it behind every first-person pixel.
- At the screen's edges a turn shows the margin, drawn; past it (a turn of over about 6 degrees
  within a frame at the default 25 %) stretched.
- The target on screen is as old as today at that frame rate; the shot leaves with the turn shown at
  the click (its origin is the eye a millisecond before the press, up to a frame from the picture's).
- Muzzle flash, recoil and the hit marker arrive at the game's frame rate.
- Automatic fire: a shot after the first leaves with the turn of the newest input before it
  (proven, `weapon_fire.md`): the mouse movement after that input's frame is not in it.

## Limits, and the path that removes each

A limit stays only while it has a path here (the owner, 2026-12-19: no compromises unless a thing
cannot be done, or it can be done later by a clear path).

- **Vertical sync: pictures, but on a free-running cadence.** The cause that refused them (a
  picture's Present at sync interval 1 blocks the render thread for up to a refresh; at interval 0
  between interval-1 frames the present mode alternates) is gone.
  - Step one, built (not run: "How every Present is shown"): with the pictures every Present, a
    frame's and a picture's, goes at interval 0, and Vertical sync chooses how: tear-free without
    waiting (DXVK's mailbox, `dxvk.tearFree`, given our DXVK and a Wine prefix's; on Windows'
    DirectX 11 patch 275's flip-model swap chain, now made in every run with the pictures, without
    the tearing flag) or tearing allowed. The frames are held to the display's rate by patch 255,
    as vsync held them, unless a lower limit is set; the display's rate exact where Windows' display
    configuration gives it. What is left of it: what exclusive fullscreen does with a flip-model
    Present at interval 0 (a Windows run decides whether the warp needs borderless there; path,
    if it does: the warp's runs take patch 275's borderless window for their fullscreen); a DXVK
    surface without a mailbox (FIFO: every Present waits a refresh; the stats show it; path: step
    two); Vertical sync changed in Settings applies at the next start (DXVK takes its mode's
    preference at its device; path: on Windows' DXGI the flag per Present, under DXVK a restart).
  - Never more Presents than the display shows, built (not run: "The schedule"): no two Presents'
    moments nearer than an interval, the frame's own counted (patch 255's schedule says when it
    comes). Its hole (where the frame rate is not the display's over a whole number, the interval
    before each frame's Present had no new picture: 40 frames a second on 60 or 75 Hz the frames
    alone, 30 on 75 60 Presents of 75) and the no-limit case (the frame's Present not known, nearer
    than an interval to a picture) are done by slot-aligned frames, built (not run: "Frames at
    their slot"): a game slower than its display shows each frame at the next slot, every Present
    an interval after the last, the display's Presents a second. Its price stays by its nature:
    the world's content up to an interval later at its first showing (16.7 ms at 60 Hz to 4.2 at
    240, about half on the mean), the turn none. What is left of it: a phase of our own, not the
    display's (a picture lands anywhere in a refresh; mailbox shows it at the next); a slot in a
    frame's tail or the limit's last spin shown at the tail's end, up to 2.5 ms late (path: the
    limiter placing the screen images between slots, the grid being known); a game at or above
    its display's rate presents its frames at once as before (it needs no pictures to fill the
    display). A presenting thread (step two) remains the path only for a blocking vsync (a surface
    without a mailbox: every Present waits a refresh) and a busy render thread (no check point when
    a slot comes: its lateness).
  - Step two (with the device thread of "Our device context", or the helper process): the
    thread that presents waits for the display itself, once a refresh, and turns the picture
    to the mouse a millisecond or two before each: one picture a refresh exactly, tear-free, and
    the game's render thread never waits; the frame's own picture is one of them (the newest
    published frame at that refresh), so no refresh is the frame's alone. The display's phase
    comes from DwmGetCompositionTimingInfo on Windows; under Wine from the Present's own return.
- **Few pictures when the GPU is the limit** (a picture is drawn only when the GPU has finished
  every Present). Path: the helper process, whose device the system schedules beside the
  game's; and before it the stats' count of refusals for a busy GPU, to know how many players
  it concerns.
- **The strip beside the gun.** Path: the gun layer ("The gun layer": the world drawn and lit
  without the first person, the first person lit after it, the world picture post-processed with
  the frame's own programs), in four steps.
- **Stretched edges past the margin; the margin's cost.** The margin (its section) draws the frame
  wider by a fixed percent for the whole run, at full quality, also outside matches. Each of these
  is a piece of its own:
  - *A margin drawn at lower quality* (the owner's "foviated"). On Direct3D 11 the rasterized passes
    (the G-buffer, forward, particles, the first person) run at one rate over a target; what can
    run cheaper in the margin is what is drawn per pixel over the screen: the lights' accumulation
    (each light's volume or quad), the ambient and probe passes, SSAO and SSDO, SSR, the volume fog,
    the sun's shadow mask, the post-process. Path: a stencil bit for the margin written once after
    the G-buffer (a quad of the margin's frame), and those passes drawn with a stencil test that
    shades one pixel of each 2 x 2 in the margin (the TAA's history and a cheap fill pass complete
    it), or skipped there for the costliest (SSR: the margin shows the unreflected surface). Per
    stage, its draw's depth-stencil state (`state_descriptor`, 0x3E2EA0) and the stencil reference:
    a site a pass. The rasterized passes at a lower rate need variable-rate shading: Vulkan's
    `VK_KHR_fragment_shading_rate` attachment (a rate per 16 x 16 tile: 2 x 2 or 4 x 4 in the
    margin, 1 x 1 in the middle) bound by DXVK for every pass of the frame; Direct3D 11 has none
    (NVAPI's VRS is NVIDIA's and Windows' alone). That is a DXVK change of ours (its D3D11 context
    binding a rate image for the frame's targets' size) and a way to name the frame's targets to
    it: DXVK's source not read for it yet.
  - *A margin placed toward the turn.* The frame keeps its size (the targets are made once); the
    picture's window in it moves, the projection off centre by a lens shift (p[8], p[9]). What
    assumes a centred projection: `update_eye_rays` (one corner unprojected, the other three
    mirrored: four corners each unprojected), `push_jittering` (sets p[8], p[9] to the jitter: the
    shift added after it, 0x1BE643), patch 386's `centre_foreground` (clears p[8], p[9]: keep the
    shift, clear the jitter), the cascades' rays (mirrored corners), present.ps's crop (the origin
    from the left and top only, the right and bottom as much again: both origins in the constant),
    `margin::Crop` and the warp (a shifted frame projection), the vignette and aberration (centred
    on the frame). The folds are unaffected (extents do not see a shift). Which way to shift is the
    turn's of the frame's poll: the logic knows it at game.draw, the render applies it at
    `projection.arrived`.
  - *A margin sized from the frame's age and the mouse's speed.* The strip needed is the turn
    during the frame's age (patch 422's poll to Present, the stats' turned reading). The targets
    cannot change size per frame (render scale's set_size makes them all again, a hitch and the
    layers made again), so: targets of the largest margin, and each frame drawn into the part it
    needs (a viewport of the used frame at `render.output_set`, the scene's size the used frame's at
    `render.scene_dimensions`, the crop and widening the frame's own, in its record). Every
    full-screen pass reads its screen size from its targets' size (`screen_res` constants, the
    targets' own uv) and would need the used frame's: a site per pass, not read. Before that, the
    stats tell which fixed percent covers a player's turns (the strip past the margin, counted).
  - *No margin outside matches.* The targets are made at the run's start for the margin; the lobby
    and menus pay it. Path: render scale's `Requested` state changed at a match's load and at its
    end, and the targets made again then by the engine's own forced set_size
    (`render_size::remake_targets`, as render scale's first frame), behind the loading screen; the
    layers are made again on the shape's change (they already are). Not built: the site at the
    load and the end.

## Status

- Measure (patch 422): implemented; builds and links, unit-tested; not run in the game. With the
  warp on, a second line of the turned pictures' reading (patch 420).
- Turn at the present stage (patch 420): implemented, compiled and linked, unit-tested; not run in
  a game, not played, not released (its section). Aimed through an optic is turned since "Aimed
  optics".
- Mouse stream (patch 419): implemented, compiled, unit-tested; not played, not run on Windows
  (its section).
- Our device context (patch 423): implemented; the exe builds and links, unit-tested; not run
  in the game (its section says what a run must show).
- Layers (patch 420): implemented, compiled and linked, unit-tested; the frame composed from
  them; not run in a game, not played, not released (its section says what a run must show).
- Aimed optics (patches 420, 386): implemented, compiled and linked, unit-tested; not run in a
  game, not played, not released (its section says what a run must show).
- Turn and picture maths, warp shader: implemented and tested (sections above); patch 420 calls
  them; not played, not released.
- Pictures between frames (patch 420): implemented, compiled and linked, unit-tested; run once
  (the first feel test: the pictures did not run, the cause it showed fixed, see its section);
  not played, not released. With Vertical sync too (every Present at sync interval 0), never more
  Presents than the display shows, the display's exact rate, the frames at their slot (each
  frame's first showing the display's next slot): implemented, compiled and linked, unit-tested;
  not run (its section).
- Click split (patch 421): implemented, compiled and linked, unit-tested, its pieces run under
  Unicorn in the original and the build (`tools/check click-split`); not run in a game, not
  played, not released (its section). What a bullet reads is shown on recorded matches (`tools/check
  shot-eye`).
- The margin (patches 424, 420, 83, 161): implemented, compiled and linked, unit-tested, the shader drawn offline; not run in a game, not played, not released (its section).
- The gun layer (patch 425): designed (its section: the late first person, four steps); behind
  `SKHID_FRAME_WARP_GUN_LAYER=on`, step 1 (the world picture behind the first person's glass and marks)
  implemented, compiled and linked, unit-tested, its shader drawn offline (render-scale@6, `tools/check
  temporal-aa`); step 2 (the late first person) implemented, compiled and linked, unit-tested; neither run in
  a game, played or released. Step 3 designed (its section), step 4 not built.
- The rest: not built.
