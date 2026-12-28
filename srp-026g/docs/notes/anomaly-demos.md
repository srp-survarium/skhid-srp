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
srp_demo late 2 ghost         the same for the late light, with marks where people really are
srp_demo off                  both away
```

Each answers with what is on; either name alone only says it. A zone stays at its place in the world until it is
put elsewhere or taken away, in the next match too. Its amount goes from 0 at the edge to the strength
over the outer quarter of the radius, smoothly, so nothing pops as one walks in.

`show` is the base's own demo: surfaces in the zone are tinted, with a line each metre from the middle.
`late` is this branch's (below).

## The late light (#5076)

`srp_demo late [strength] [ghost]`. In the zone light is slow: everybody in it is seen where they stood a moment ago, the
further away the longer ago. Who stands still looks as always; who runs is ahead of their own picture, by a metre at a
fifth of a second and 5 m/s. Shots count where the person really is, not where the picture is.

- **How late.** The way of the light inside the zone over its speed, which is such that the zone's whole width takes 0.5 s at strength 1
  (a zone of 8 m: 32 m/s), 1 s at strength 2. An eye outside sees late into the zone as well, by the part of the way that
  is inside; who is outside is seen as they are. Never over 1 s, and never slower than 12 m/s.
- **The edge.** A person d metres inside the zone is at most d / 10 s late, so the picture comes back to the present at the edge. With
  that, 0.38 s is the most in a zone of 8 m at strength 1, 0.44 s in one of 20 m. Whatever the zone or the eye does (it
  is put around somebody, one is moved elsewhere), a picture falls behind by at most 0.75 s a second and catches up by at most 1.5: it
  slows down and hurries, and never jumps or runs backwards. `srp_demo off` ends it at once.
- **How.** `client-patches/rust/patches/src/demo_zone/late.rs`, at three places of `player::mt_draw`, once every other patch has posed
  the body: the bones, in the world, are kept each 25 ms for a second (270 KB a person, while they are seen late), and the
  bones about to be drawn become those of the moment seen, blended between the two kept beside it. The held item is drawn at
  the hand's bone after that, so it goes along; its own bones (a bolt, a magazine) are kept too. At the end the model is given
  the place where the person was, because the renderer looks there whether it can be seen.
- **Only what is drawn** is written: mt_draw's own arrays and the renderer's copy of the model's place. The player's transform, the match's state,
  its hit models and everything sent stay as they are, so the match server and other games see no difference.
- **Late:** the body with its headwear, its shadow, the gun or battery in its hands with the parts on it, an artefact held up, a death and the fall
  after it. **At once:** the name tag, sounds, bullets and what they hit, a muzzle flash (at the late gun, but now), the gun that
  is dropped at a death, a helmet shot off, thrown things, and which weapon is in the hands: after a switch the new one is
  drawn in the hands of a moment ago. The player the camera is on, and with them their shadow, is never late.
- **`ghost`** is a help for looking at the demo: a faint outline where a person seen late really is, hidden by what stands
  before it, and a thin line where the zone ends.
- **Tried**, headless, on the 0.69 shooting range with made-up replays: one person runs to and fro at 3.4 m/s, dies and is
  spawned again, another sprints. At strengths 1 to 3 the picture runs behind the outline, turns after it, falls after it and
  meets it again when the person stands; across the edge of a zone the two part and join without a jump; gun and shadow are
  with the picture; who has gone behind a fence or off the screen is still seen beside it for the moment they are late. The
  tests in `late.rs` hold the drawn place to 4 mm of where a runner was, at 20 to 300 frames a second.
- **Not tried:** a match played by hand or against bots, more than two people at a time, a shot fired or a battery or artefact
  carried in the zone, the cost of a frame. Seen once: at a respawn the body was missing for one picture; whether it is
  without the demo too was not looked at.
- **Paper.** [Delayed-Light Rendering for Superluminal Objects](https://arxiv.org/abs/2609.16180) shows a thing faster than its light in several places
  at once. Nobody here is faster than theirs, so there is always one picture.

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

A demo that changes the match's drawing on the game's side asks `STATE.read(thread)` what is on, as the late light does; a zone put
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
