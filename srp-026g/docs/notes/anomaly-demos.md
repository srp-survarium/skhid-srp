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

## Bent space (#5081)

```
srp_demo_zone here 5     then step back a few metres and look at the place
srp_demo bent            lines of sight bend to the middle, as light does by a heavy thing
srp_demo bent-away       they bend away from it: what is behind is seen small and wide
srp_demo deep            the zone is three times as long as it is: a corridor or a room is seen much farther away
```

A strength from 0.3 to 2 is of use for each; over 3 most of the zone shows what the picture does not hold. `deep` stretches
along the way one looks when it begins and when the zone is put elsewhere: level, or up and down for a steep look. In the very middle, where
`here` puts one, nothing is bent.

`shaders/sm_4_0/demo/bent.ps` follows each pixel's line of sight in steps through the ball, then straight on, compares it
with the picture's depth at each, halves the last step where it meets a surface, and reads the finished picture there. The game's own
distortion (renderer-026g.md 9.2) shifts a pixel by an offset painted on a surface, a few pixels, whatever stands behind it.
Here the place in the world decides: things in the zone, behind it and beside it move each by its own distance, the
picture changes as one walks round it, and `bent` shows a ring, with the whole scene turned round in it.

- **What the picture does not hold**: a line that leaves the view, or ends behind a nearer thing, takes the colours at its last place
  in the picture, far out of focus (`bent_soft.ps`): beside a thing's edge those of what is behind it. Of the zone's pixels
  that was 1 to 11 % from outside it and 0 to 15 % from its edge and inside, in School's corridor and Vector's yard. It
  reads as mist beside the edges of near things. In the ring of `bent` it is plain to see: smooth fans where the ground, the
  sky or a wall beside the view should be.
- **The zone's edge**: outside every pixel is the picture's own, and the bend begins with no slope, so no edge shows.
- **From inside**: the bend gets less towards the middle and is none in it. `bent-away` and `deep` would lead the lines at
  the picture's edge out of it, so from near by they come in from that edge on: there a place's bend changes a little as one turns.
- **The first person and the screen displays** are not bent, and the soft colours take nothing from the hands or the weapon.
- **Specks** beside leaves and grass, where one line slips past and the next does not, are held to the range of the pixels
  round them (`bent_show.ps`). Edges in the zone have no anti-aliasing.
- Bullets, sound and the crosshair are straight: what one sees through the zone is not where one hits.
- Glass, smoke and fire have no depth, so they are bent as the surface behind them.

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
