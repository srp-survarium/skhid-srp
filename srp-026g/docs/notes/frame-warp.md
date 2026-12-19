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

- Mouse stream (patch 419): implemented, compiled, unit-tested; not played, not run on Windows
  (its section).
- The rest: not built yet.
