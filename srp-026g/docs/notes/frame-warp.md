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
  `Thread` and no lock: take it once in a hook and keep it (the show thread).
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
    by the handler's mode and the look pitch's side; `View::of` is private in `vostok/mouse.rs`
    today); `Look { yaw (+490h), pitch (+48Ch), climb: Climb }`, `Climb::Rested(+478h)` while the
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
  projection, +4F58h) or `Projection::of_fov(vertical, aspect)`; `warp(projection, frame:
  ViewAngles, shown: ViewAngles) -> Warp`, the 3x3 matrix from an output pixel's texture
  coordinates (u, v, 1) to the frame's homogeneous ones (K Rframe Rshown^T K^-1); the same two
  views give `Warp::IDENTITY` exactly; `Warp::constant() -> [f32; 12]` is the shader's constant.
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
    (`srp_frame_warp_constants`, b0): 48 bytes, row i = (H[i][0], H[i][1], H[i][2], 0), what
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
- The hook (patch 420's, not built): register the host `srp_frame_warp` as patch 341 does
  (`render_stage::register_host`), and each frame, after the screen image's `apply_pass`, set it
  (`engine_set_ps_constant(host, backend, rows)`: the host is written only while its stamp is the
  applied program's) and the depth (`engine_ps_texture_set(backend.ps_textures(),
  "t_srp_frame_depth", texture)`, then `ps_textures_changed` 1, as 0x1BD3EE does for t_base).
  The proposed site, not added:

  ```
  screen.warp	0x1BD3D4	lohook	-	6	-	backend=EAX:vostok::render::backend	stage_screen_image::execute after technique 0's apply_pass (call 0x3D7230 at 0x1BD3CA; mov eax,[2260490h] at 0x1BD3CF), before t_base is set by name (0x1BD3E5): mov ecx,[ebp+8] / push ecx / mov esi,eax (no relocation, no branch in: the relocations are 0x1BD3D0 and 0x1BD3DB); EAX the backend, EDI the stage, [EBP+8] the frame's texture
  ```
- Not known: that the game binds a constant buffer of a new name (read in the code, not run);
  the depth view's format at the present stage (that copy_depth_rt samples the same texture);
  whether Scaleform's binding of the output's depth-stencil after the pass leaves the engine's
  texture cache naming an unbound view (the hook may set the name back after the draw); whether a
  scope's glass and reticle, drawn forward in the first person, write depth (if not, they are
  fetched as the world behind them: the gun layer's concern).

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

- Measure (patch 422): implemented; builds and links, unit-tested; not run in the game.
- Mouse stream (patch 419): implemented, compiled, unit-tested; not played, not run on Windows
  (its section).
- Turn and picture maths, warp shader: implemented and tested (sections above); nothing calls
  them yet; not played, not released.
- The rest: not built.
