# Demos of odd rendering ideas for anomalies (patch 900)

To look at on one's own machine: nothing of it is released, the match server knows nothing of it, there is
no pull request. Each demo is an issue and a branch on top of `demo/anomaly-zone`, which holds what they
share: a ball-shaped zone in the world, two console commands, and a way for shader programs to know the zone.

| Issue | Demo | Branch |
|---|---|---|
| #5076 | late light | `demo/anomaly-late-light` |
| #5077 | a spot that eats light | `demo/anomaly-dark-lamp` |
| #5078 | a field that spreads through rooms | `demo/anomaly-room-field` |
| #5079 | glowing fog that flows | `demo/anomaly-flowing-glow` |
| #5080 | a view that crumbles when one turns | `demo/anomaly-crumbling-view` |
| #5081 | bent space | `demo/anomaly-bent-space` |

## The commands

Small letters or all capitals (the console looks a command's name up byte for byte; the words after it
may be in any case).

```
srp_demo_zone here 8          the zone's middle is the eye's place, its radius 8 m (0.5 to 200, 8 when left out)
srp_demo_zone at 1 2.5 -3 8   the same at a place of the world, as the command `where` prints it
srp_demo show 0.5             what it does and how strongly (0.05 to 10, 1 when left out); a zone here when there is none
srp_demo off                  both away
```

Each answers with what is on; either name alone only says it. A zone stays at its place in the world until it is
put elsewhere or taken away, in the next match too. Its amount goes from 0 at the edge to the strength
over the outer quarter of the radius, smoothly, so nothing pops as one walks in.

`show` is the base's own demo: surfaces in the zone are tinted, with a line each metre from the middle.
`crumble` is this branch's (below).

## The crumbling view (#5080)

`srp_demo crumble [strength]`. Inside the zone the picture is not made at once: a turn or a run crumbles the old
view into grains while the new one comes in grain by grain, and whoever holds still sees clearly when every grain has had
its turn. The deeper in the zone, the longer that takes: 0.6 s in the middle at strength 1, in proportion to the strength
(`srp_demo crumble 3`: 1.8 s), nothing at the edge.

- **How.** The picture as shown is kept. Each frame the next grains of a fixed order get what the finished picture
  shows now (`crumble_keep.ps`), all others stay; then the kept picture is shown (`crumble.ps`). The order is a tile of
  64 x 64 made by void and cluster (`crumble_order.py`): the grains of any stretch of it lie evenly, with no pattern. A frame
  takes as long a stretch as the time since the one before asks for, so the renewal takes the same time at every frame rate and
  each grain is renewed exactly once in it. In `demo_zone/crumble.rs`.
- **The grains** are 4 pixels wide at 2560x1440, 3 at 1920x1080. Of one pixel, a turn looked blurred instead of
  crumbled. At rest every pixel is the game's own.
- **The hands and what they hold stay clear**: they are taken from the picture of the frame, by their depth. The
  screen displays are drawn afterwards. What the first person draws without depth (an optic's lens and its marks, a muzzle flash)
  crumbles with the world.
- **Brightness.** No blend and no light of its own: a grain only ever shows a picture the game made, and a grain changes at most
  1.7 times a second at strength 1. Worked out on the 60 pictures of a turn of 90 degrees at 60 a second: the whole
  picture's biggest jump from frame to frame is 0.0009 of white, 0.0044 without the demo; in blocks of 32 pixels 0.04, 0.66
  without. Two white frames put into the turn, as a flash: 0.027 instead of 0.94. Nearer the edge, renewed in 0.2 s: 0.08.
- **Tried**, headless, at 1280x720 on Vector Laboratory by day: the turn crumbles, a standstill clears, and once clear the picture
  differs from the one with the demo off in 0.06 % of the pixels by more than 8 of 255. Not tried: a match played by hand,
  the edge walked through, hands and a weapon in the picture (no headless picture had any), the cost of a frame (two
  draws over the whole picture and a copy of it).
- **Order and paper.** Rendering without frames is Bishop and others' (1994); [Adaptive Frameless
  Rendering](https://www.arxiv.org/abs/2510.15876) sends the new samples where the picture changes, to hide the grains. Here they are the
  point, so the order is even and knows nothing of the picture.

## How it works

- `client-patches/rust/patches/src/demo_zone.rs`: the commands, the state, the demos' list, the zone's numbers.
- `client-patches/rust/patches/src/vostok/demo_zone.rs`: Direct3D (a buffer, programs, textures, draws).
- `shaders/sm_4_0/demo/`: the programs and the two headers; `shaders/demo.sh build` compiles them into
  `demo_zone/*.dxbc`, which the exe carries. No game content is needed.

Twice a frame, on the render thread:

1. `gbuffer.targets_set`, before the frame's surfaces are drawn: the zone's buffer is filled and bound at the pixel
   shaders' slot `t127`. Every pixel program after it can read it: lamps, composition, fog, water.
2. `render.flash_ui`: the frame is finished on the back buffer, at the window's size, with anti-aliasing, tone and
   gamma, and no screen display is drawn yet. The buffer is filled again without the jitter, and the demo's program
   draws over the picture. The game's own state of the device is put back afterwards.

**Off costs nothing.** With no demo on, both handlers are skipped by a byte test (`gate = "State"`) in hook
entries that release/next has at these two places anyway; there is no buffer, texture or program on the card, and
nothing is bound. After `srp_demo off` the next frame lets go of everything and shuts the gate. A program of the
engine that reads the zone finds nothing at the slot then, which reads as 0: an amount of 0 everywhere.

## A demo on top

Branch from `demo/anomaly-zone`, call the program `<name>` (what one types after `srp_demo`).

1. **The program**: `shaders/sm_4_0/demo/<name>.ps`; copy `show.ps`. `#include "picture.h"` gives
   - `t_picture` (what the screen shows: display values, not light), `depth_at(uv)` (view depth, metres),
     `s_linear`, and `t2` to `t7` for textures of your own;
   - from `zone.h`: `demo_world(uv, depth)` the place in the world of a pixel, `demo_seen(world)` the way back
     (uv and view depth), `demo_ray(uv)` the line of sight, `demo_eye()`;
   - `demo_amount(world)` how much of the zone there is at a place (0 to the strength), `demo_eye_amount()` the same
     where the eye is, `demo_centre()`, `demo_radius()`, `demo_strength()`, `demo_time()`, `demo_step()`, `demo_frame()`;
   - `demo_hands()`: a pixel up to this depth is the first person's hands and weapon; from `demo_sky()` on it is sky;
   - `demo_own()`: four numbers of your own (`Showing::own` in Rust).

   Then `srp-026g/shaders/demo.sh build` (seconds), and commit the `.dxbc` with it.
2. **The Rust**: in `demo_zone.rs` a variant of `Demo`, its place in `Demo::ALL`, and what the compiler then asks
   for: its name, its program, its arm in `Showing::paint`. One draw over the picture is
   `painting.draw(program, Onto::Picture, &[])`. For more than one draw, or a picture kept from frame to frame: keep
   `Layer`s and `Program`s in `Showing` (made on first use, gone with the demo), draw `Onto::Layer(&layer)`, and pass the
   layers a draw reads as its last argument. A program must not read the layer it draws onto.
3. **The command** is there: `srp_demo <name> [strength]`. Add the name to `DEMOS` in `check_demo_zone_026g.py`.

A demo of a stage in the middle of the frame (a lamp that takes light away, a fog that is lit) reads the zone in the
engine's own programs. It needs a content pack with the changed program, and two things in it:

- `#include "demo/zone.h"`, and the amount at the pixel's place. In `point_light_accumulator.ps` and
  `spot_light_accumulator.ps`, before the result, this takes a lamp's light away in the zone (tried in a game:
  the lamp's light on the floor goes, its neighbours' stays):

  ```hlsl
  light *= saturate( 1 - demo_amount( mul( m_V2W, float4( position, 1.0f ) ).xyz ) );
  ```

  `m_V2W` (view to world) and `position` are the engine's there; `demo_world` is for the finished picture.
- The engine lays a program's textures out by its reflection and stops at a slot over 63, so the blob must not name
  `t127`: compile the source a second time without the include and put that blob's `RDEF` chunk into the first one.
  `shaders/taa_pack.py` does exactly this (`REFLECTION`).

A demo that changes the match's drawing on the game's side (late light) asks `STATE.read(thread)` what is on; a zone put
"here" has its place from the next drawn frame on.

## Build, check, pictures

```sh
tools/test-build 116 <folder> exe                    # the exe
tools/check demo-zone                                # the commands and the gate, in Unicorn
srp-026g/shaders/demo.sh check                       # the committed programs are their sources'
```

`scripts/capture/capture.py` takes pictures off the screen: a pose's own `user_cfg` may hold the two commands, for example
`{"srp_demo": "show 1", "srp_demo_zone": "at 58.4 20.8 -14.9 8"}`; `srp_demo` runs first. They stay for the poses after it,
until one has `{"srp_demo": "off"}`. Use `at` there: `here` is still the pose before's place when a pose begins. A `burst` with a `turn` saves every frame of a turn.

Tried, headless, at 1280x720 on Vector Laboratory by day and Vostok Radar Station 0.11 in the evening: the zone's lines are
at the right metres on walls, floor and window frames from two sides; walking in and out is not tried in a game by hand.
With no demo on, an exe with the base against one of release/next without it, four pictures of each of two views: no two
pictures of this game are the same (the grain moves), so the difference is measured. Two starts of the
same exe differ in 79 to 82 % of the pixels by 0.51 to 0.62 of 255 on average, the two exes in 79 to 83 % by 0.50 to 0.67.

## Limits

- What is drawn without writing depth (glass, an optic's lens and its marks, smoke, sparks, muzzle flash) is in the
  picture but not in the depth: a pixel's place in the world is that of the surface behind it.
- The picture at `render.flash_ui` is after tone and gamma: light taken away there is a tint, not less light.
- One zone, one demo at a time.
