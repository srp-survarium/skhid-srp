# Demos of odd rendering ideas for anomalies (patch 900)

To look at on one's own machine: nothing of it is released, the match server knows nothing of it, there is
no pull request. The first six demos each have a branch on top of `demo/anomaly-zone`, which holds what they
share: a ball-shaped zone in the world, the console command, and a way for shader programs to know the zone. `demo/anomaly-all`
puts those six in one game. This branch, `demo/anomaly-optics`, adds [six rendering experiments](anomaly-optics.md)
to the same selector. One runs at a time.

| Issue | Demo | Command | Its own branch |
|---|---|---|---|
| #5080 | a view that crumbles when one turns | `srp_demo crumble` | `demo/anomaly-crumbling-view` |
| #5077 | a spot that eats light | `srp_demo dark` | `demo/anomaly-dark-lamp` |
| #5081 | bent space | `srp_demo bent`, `deep`, `bent-away` | `demo/anomaly-bent-space` |
| #5076 | late light | `srp_demo late [ghost]` | `demo/anomaly-late-light` |
| #5079 | glowing fog that flows | `srp_demo fog` | `demo/anomaly-flowing-glow` |
| #5078 | a field that spreads through rooms (`room-field.md`) | `srp_demo field [open\|shut]` | `demo/anomaly-room-field` |

After `field`, `srp_demo next` now visits the following six before `show`. They work with a zone on any map.

| Command | What to look for |
|---|---|
| `srp_demo orbit` | Three moving negative lights absorb different colours. Look back at the pale wake. |
| `srp_demo transit` | Direct and reflected pulses arrive by different paths. |
| `srp_demo chladni` | Powder settles along the room’s standing waves. Try `chladni 2` to retune. |
| `srp_demo slice` | A changing section through a four-dimensional crystal. |
| `srp_demo radon` | A camera reconstructs the scene from a rotating scan. Turn, then wait. |
| `srp_demo fresnel` | Near and far edges produce interference fringes. |

## The commands

Small letters or all capitals (the console looks a command's name up byte for byte; the words after it
may be in any case).

```
srp_demo                 the list, and what is on; a word it does not know gives the list too
srp_demo next            the next one of the list, after the last the first
srp_demo dark 2          one of them, maybe with a strength (0.05 to 10, 1 when left out); late and field have a word of
                         their own too, before or after it: late 2 ghost, field shut
srp_demo here 8          the zone here, 8 m each way (0.5 to 200, 8 when left out)
srp_demo at 1 2.5 -3 8   the same at a place of the world, as the command `where` prints it
srp_demo off             all of it away
```

`srp_demo_zone` takes the same words. Each line answers with what is on and how to look at it.

- **Where the zone is.** A demo picked with no zone put is where one stands then, the next one where one stands when that is
  picked. A strength or a word more leaves it there; the very same line again moves it to where one is. A zone put with
  `here` or `at` stays for every demo after it, in the next match too, until it is put elsewhere or taken away.
- **In front of one.** `bent` and `deep` are looked at from outside their middle, so of a zone put "here" they have it before
  one, along the way one looked: `bent` at 0.6 of the radius, `deep` at the whole of it, so it begins at one's feet.
  The six [optics demos](anomaly-optics.md) put the centre three quarters of the radius in front of you.
- **Fog and field** have a place of their own in Vector Laboratory, and ask no zone. On other maps they draw nothing.
- **From one to the next.** What a demo has on the card goes when another is picked, the shadow lamp stays
  only if the new demo uses it at the same place and range, and the field's file is let go. People seen late catch up in the next moments instead of jumping.

A zone's amount goes from 0 at the edge to the strength over the outer quarter of the radius, smoothly, so nothing pops
as one walks in. `show` is the base's own demo: surfaces in the zone are tinted, with a line each metre from the middle.

## How it works

- `client-patches/rust/patches/src/demo_zone.rs`: the commands, the state, the demos' list, the zone's numbers; each demo's
  own in `demo_zone/`.
- `client-patches/rust/patches/src/vostok/demo_zone.rs`: Direct3D (a buffer, programs, textures, draws).
- `shaders/sm_4_0/demo/`: the programs and shared headers; `shaders/demo.sh build` compiles them into
  `demo_zone/*.dxbc`, which the exe carries. No game content is needed but the room field's file.

On the render thread, in each frame:

1. `gbuffer.targets_set`, before the frame's surfaces are drawn: the zone's buffer is filled and bound at the pixel
   shaders' slot `t127`. Every pixel program after it can read it: lamps, composition, fog, water.
2. `glass_layer.stage_done`: a stage of the frame is done. The dark spot, fog, Orbit, Transit and Chladni
   draw into the frame's light here.
3. `render.flash_ui`: the frame is finished on the back buffer, at the window's size, with anti-aliasing, tone and
   gamma, and no screen display is drawn yet. The buffer is filled again without the jitter, and the demo's program
   draws over the picture. The game's own state of the device is put back afterwards.

What is on is asked once, in 1., and holds for the frame. On the game's side: `player::mt_draw`'s three places for the late
light, `game_world.after_move` for the fog (where the players' feet are), `game.tick` for the field's file.

**Off costs nothing.** With no demo on, the handlers are skipped by a byte test (`gate = "State"`) in hook
entries that release/next has at these places anyway; there is no buffer, texture or program on the card, and
nothing is bound. After `srp_demo off` the next frame lets go of everything and shuts the gate. A program of the
engine that reads the zone finds nothing at the slot then, which reads as 0: an amount of 0 everywhere.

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

## A spot that eats light (#5077)

`srp_demo dark`, then step back. Its strength: 0.5 dims, 1 blackens what is near, 3 a room; the zone's radius is how far it reaches.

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

## Bent space (#5081)

```
srp_demo bent            lines of sight bend to the middle, as light does by a heavy thing
srp_demo deep            what is in front of one gets two to three times as long: best down a corridor
srp_demo bent-away       the first the other way round: what is behind is seen small and wide
```

A strength from 0.3 to 2 is of use for `bent` and `bent-away`; over 3 most of the zone shows what the picture does not hold.

**How long `deep` is.** It adds some 5 m for each metre of the radius at strength 1, whatever is behind, in two seconds, so that
one sees it begin. Seen from the zone's edge, the end of a corridor of 15, 20 and 30 m looks 3.3, 2.8 and 2.2 times as far in a zone
of 8 m, 2.5, 2.1 and 1.7 times in one of 5 m. That is in the middle of the view: farther out it is less, because a longer corridor
shows walls that are beside the picture, and those there are not. So what is seen at `u` (0 the middle, 1 the
picture's edge) is read at `k u / (1 + (k - 1) u)` for something `k` times as far: all of it has room, in its order. Straight
lines beside the middle bow a little for it. As one walks in, the corridor gets back to its real length.
The first version added 2 m a metre and came in over 0.8 of the picture's height from its edge: 1.2 times for a
view of 30 m, 1.1 half way up, which nobody noticed. It stretches along the way one looks when it begins and when the zone is
put elsewhere: level, or up and down for a steep look.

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

## The fog (#5079)

`srp_demo fog`. Vector Laboratory, any weather and mode: the hall with the boilers in the east, at the head of the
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

## A demo on top

1. **The program**: `shaders/sm_4_0/demo/<name>.ps`; copy `show.ps`. `#include "picture.h"` gives
   - `t_picture` (what the screen shows: display values, not light), `depth_at(uv)` (view depth, metres),
     `s_linear`, and `t2` to `t9` for textures of your own;
   - from `zone.h`: `demo_world(uv, depth)` the place in the world of a pixel, `demo_seen(world)` the way back
     (uv and view depth), `demo_ray(uv)` the line of sight, `demo_eye()`;
   - `demo_amount(world)` how much of the zone there is at a place (0 to the strength), `demo_eye_amount()` the same
     where the eye is, `demo_centre()`, `demo_radius()`, `demo_strength()`, `demo_time()`, `demo_step()`, `demo_frame()`;
   - `demo_hands()`: a pixel up to this depth is the first person's hands and weapon; from `demo_sky()` on it is sky;
   - `demo_own()`: four numbers of your own, and 20 rows more after them (`Art::own` in Rust).

   Then `srp-026g/shaders/demo.sh build`, and commit the `.dxbc` with it.
2. **The Rust**: in `demo_zone.rs` a variant of `Demo`, its place in `Demo::ALL`, and what the compiler then asks for: its name
   and its line of the list, where it is, its variant of `Art` (programs and layers, made on first use, gone with the demo)
   and its arm in `Showing::finish`. One draw over the picture is `painting.draw(program, Onto::Picture, &[])`. For more
   than one, or a picture kept from frame to frame, draw `Onto::Layer(&layer)` and pass what a draw reads as its last
   argument (`&[layer.view()]`); a program must not read the layer it draws onto. A layer may be filled from the
   processor instead (`Layer::fill`).
3. **In the middle of the frame** (`on_stage_done`): `Painting::of_light` draws over the frame's light, `Painting::within`
   adds to it (the draw's colour, and what is there times its alpha).
4. **The command** is there. Add its line to `LIST` in `check_demo_zone_026g.py`.

A demo that changes one of the engine's own programs reads the zone there. It needs a content pack with the changed program, and two things in it:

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

A demo that changes the match's drawing on the game's side (late light) asks `STATE.read(thread).shown()` what is on; a zone put
"here" has its place from the next drawn frame on.

## Build, check, pictures

```sh
tools/test-build 116 <folder> exe                    # the exe
tools/check demo-zone                                # the commands and the gate, in Unicorn
cargo test -p patches --lib demo_                    # under client-patches/rust, as rust_patches.md says
srp-026g/shaders/demo.sh check                       # the committed programs are their sources'
```

`scripts/capture/capture.py` takes pictures off the screen: a pose's own `user_cfg` may hold the two commands, for example
`{"srp_demo": "show 1", "srp_demo_zone": "at 58.4 20.8 -14.9 8"}`; `srp_demo` runs first. They stay for the poses after it,
until one has `{"srp_demo": "off"}`. Use `at` there: `here` is still the pose before's place when a pose begins. A `burst` with a `turn` saves every frame of a turn.

The six in one game, headless at 1280x720 on Vector Laboratory by day with the map's baked occlusion: `srp_demo next` from the first to
the last and round, each as on its own branch, the late light on people who run through a room. After `srp_demo off` the plain
pictures of four places are those from before by 0.4 to 0.8 of 255 on average, as near as two plain ones in a row (0.8). Not tried: a
match played by hand, several people in it.

The base alone, tried, headless, at 1280x720 on Vector Laboratory by day and Vostok Radar Station 0.11 in the evening: the zone's lines are
at the right metres on walls, floor and window frames from two sides; walking in and out is not tried in a game by hand.
With no demo on, an exe with the base against one of release/next without it, four pictures of each of two views: no two
pictures of this game are the same (the grain moves), so the difference is measured. Two starts of the
same exe differ in 79 to 82 % of the pixels by 0.51 to 0.62 of 255 on average, the two exes in 79 to 83 % by 0.50 to 0.67.

## Limits

- What is drawn without writing depth (glass, an optic's lens and its marks, smoke, sparks, muzzle flash) is in the
  picture but not in the depth: a pixel's place in the world is that of the surface behind it.
- The picture at `render.flash_ui` is after tone and gamma: light taken away there is a tint, not less light.
- One zone, one demo at a time.
