# Demos of odd rendering ideas for anomalies (patch 900)

To look at on one's own machine: nothing of it is released, the match server knows nothing of it, there is
no pull request. Each demo is an issue and a branch on top of `demo/anomaly-zone`, which holds what they
share: a ball-shaped zone in the world, two console commands, and a way for shader programs to know the zone.

| Issue | Demo | Branch |
|---|---|---|
| #5076 | late light | `demo/anomaly-late-light` |
| #5077 | a spot that eats light: `srp_demo dark`, below | `demo/anomaly-dark-lamp` |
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

## `dark`: a spot that eats light (#5077)

```
srp_demo_zone here 8     where it is and how far it reaches (metres), then step back
srp_demo dark 1          its strength: 0.5 dims, 1 blackens what is near, 3 a room
```

A lamp whose light is taken away. What faces the spot gets darker the nearer it is, to black; it falls off as a
lamp's light does, to nothing at the zone's radius. Lamps, torches, muzzle flashes, the ambient light and the sun are all
taken, a bright light holding out longer than a dim one. What a wall, a stair or a fence hides from the spot keeps
its light, so a fence draws its wires in light on a black floor. In its middle the air itself is dark.

How it is made, all in the exe (no content pack):

- `vostok/demo_lamp.rs`: a point light of the engine's own in the scene's light database (`world::add_light` 0x1189C0, on
  the render thread, after a frame's stages), at the zone's middle with its radius as the range, black, with `static_shadows`. The
  engine draws its six shadow maps (256 texels) from every caster, doors and people too, keeps them, and draws
  a face again only when something in it has moved. So it is a shadow map of its own, by the game's own code; the two
  programs read the six maps.
- `dark.ps`, after the composition (stage 11: every light summed, no fog yet, before the temporal resolve):
  `light / (1 + dark * (LEVEL / light)^HOLD)`, with `dark` the strength, a lamp's falloff, the angle and the shadow maps. It never comes
  to zero, let alone under it. Once more for see-through glass, in the glass layer's own run (patch 447).
- `dark_air.ps`, after the fog volumes (stage 21: glass, water and particles drawn): 12 steps through a ball of a fifth of the
  radius, each asking the shadow maps, so the dark air does not show through a wall.

What is wrong with it:

- Glowing things (bulbs, screens), water, smoke and sparks keep their light; only the dark air covers them. Broken glass
  on a black floor keeps a little shine. The eye adapts to the dark, so the rest of the room gets a little brighter.
- In full sun it is weaker than in a room: strength 1 blackens some 2 m there, 3 is a good start.
- Put inside a thing (a car's body, a wall) it is shut in and does nothing.
- 256 texels a face: past some 5 m a shadow's edge is soft over 10 cm or so, and wires come and go in it.
- The maps are not there for the first frame or two after the spot is put or moved: it comes in at once then.
- Reflections (High lighting) are traced before the light is taken, so a dark floor may mirror a lit wall. Not looked at.
- The engine still draws the black lamp's own light, as costly as any shadowed lamp's, for nothing. What the whole
  costs a frame is not measured.
- Light left behind a person or a door between it and the spot follows from how it is made; not seen in a game yet.

Tried, headless, at 1280x720: Vector Laboratory by day (a red-lit corridor, a lamp-lit hall, a corridor with the spot outside
its wall, broken glass), Vostok Radar Station 0.11 by day outdoors and in the evening under a lamp; near, far, from inside;
strengths 0.5, 1 and 3; no anti-aliasing and TAA, render scales 67, 100 and 150 %, the lowest shadow quality. With the
spot behind a wall the far wall and the floor differ from the picture without it by 0.35 and 0.46 of 255 on average, two
pictures without it by 0.35. Each command puts the lamp in the scene once (a line in the log), and after
`srp_demo off` the picture is the one before. No one has played with it.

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
- The picture at `render.flash_ui` is after tone and gamma: light taken away there is a tint, not less light. `Painting::of_light`
  draws over the frame's linear light instead, at a stage's end (`glass_layer.stage_done`; `dark` is the example).
- One zone, one demo at a time.
