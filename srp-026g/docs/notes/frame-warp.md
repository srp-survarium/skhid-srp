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

- Turn and picture maths, warp shader: implemented and tested (sections above); nothing calls
  them yet; not played, not released.
- The rest: not built.
