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
srp_demo fog                  the glowing fog, at its own place in Vector Laboratory; the strength is how bright it is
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

The fog has two more: `glass_layer.stage_done`, its draws in the middle of the frame, and `game_world.after_move`, on the
game's thread, where the players' feet are read.

**Off costs nothing.** With no demo on, the handlers are skipped by a byte test (`gate = "State"`) in hook
entries that release/next has at these places anyway; there is no buffer, texture or program on the card, and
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
   for: its name, whether it is at home on one map only, and its `Work`. One program over the picture is
   `Work::Picture`. For more than one draw, or a picture kept from frame to frame: a variant of `Work` of its own with
   its `Layer`s and `Program`s (made on first use, gone with the demo), drawn `Onto::Layer(&layer)`; the layers a
   draw reads are its last argument. A program must not read the layer it draws onto. A layer may be filled from
   the processor instead (`Layer::fill`).
3. **The command** is there: `srp_demo <name> [strength]`. Add the name to `DEMOS` in `check_demo_zone_026g.py`.

A demo may draw in the middle of the frame (`Painting::within`, at `glass_layer.stage_done`): into the light on the
surfaces after the lamps' (`Part::Light`) or into the lit world before the tone (`Part::Scene`). What it returns is
added to what is there times its alpha. The fog does both.

A demo that changes a stage in the middle of the frame (a lamp that takes light away) reads the zone in the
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

## The fog

`srp_demo fog` (#5079). Vector Laboratory, any weather and mode: the hall with the boilers in the east, at the head of the
stair down to the cellar (source around 59.6 20.8 -25.2). It pours down three short flights, falls over the low wall beside
them, fills the tunnel under the hall (floor at 15.0) and thins out towards the crater in the west; in the hall it stays within about
11 m. `srp_demo off` and `srp_demo fog` start it again; another strength does not. On other maps nothing is drawn.

**How it flows** (`demo_zone/fog.rs`). The paper moves fog and light through a volume of cells and takes seconds a frame. A
heavy thin fog needs no volume: each place of the floor has one number, how deep the fog on it is, and it runs downhill as
shallow water does. Places are 20 cm squares on two storeys (9,711: the hall, and what is under it). The light goes
from place to place too, so it turns corners with the fog and stops at a wall.

- 60 steps a second whatever the frame rate; a frame over 0.1 s slows the fog instead. No step carries more than
  there is, so it cannot blow up. Tested at 24 and 144 frames a second: the same amount of fog within 1 %.
- On the processor: simpler than on the card, tested without a game, and the same on every machine for the same bodies
  (only additions, multiplications and square roots), which a match would need.
- The source breathes; what flows in and what fades balance after about half a minute at some 60 m3.
- A body (every living player's feet, and who looks) pushes the fog aside in 0.6 m; the push fades over about 2.4 s.
- Under 0.75 m deep it fades slowly, over that fast: below a waist nearly everywhere.

**The floor** (`demo_zone/fog_floor.bin`, 78 KB) is the map's own collision: `scripts/demo-fog/make_floor.py` lays
`mapdata-dump`'s file of `level_07/day_4` out in cells and finds the ways between them. A railing's bars let the fog
through, walls and boilers do not. Another place is another box and source at the head of that script, and the ends of
the box in `fog.rs`.

**How it is drawn** (`shaders/sm_4_0/demo/fog_*.ps`): the fog's top with billows that go along with the flow, four texels a cell;
its light on floors, walls and people into the frame's own light, so their colours and the tone are the game's; the fog
itself after the smoke, summed along each line of sight at half size and laid over by depth. It hides at most 74 % of what is
behind it.

**Cost**, RTX 3060 Ti, the programs alone by the card's own timestamps, from five places: 1.1 to 1.3 ms a frame at
2560x1440 (the fog 0.5 to 0.7, laying it over 0.2, its light 0.2, the top and glow 0.15), 0.7 to 0.8 at 1920x1080. A step
on the processor is 0.25 to 0.3 ms in a 64-bit build of the module alone, 60 a second on the drawing thread; not
measured in the game. The exe is 1 MB bigger.

**What is wrong with it**

- It has one height at a place: no swirls, no fog that rises. What falls over an edge is a guess at a veil.
- Floors are 20 cm squares: the fog lies in steps on a stair, and thin things (chairs, cables, debris) do not stop it.
- Its light has no shadows and knows no direction but up and down.
- Glass before the fog is drawn under it.
- Every game has its own fog: two players do not see the same shape. The flow itself could be made the same for all (above),
  if every game gave it the same bodies at the same steps.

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
