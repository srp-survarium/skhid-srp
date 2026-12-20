# The smoke grenade's cloud: what it is, how it reaches the pixel, why it hides unevenly

The owner (2026-12-20): "do we see why smoke grenade fog is so inconsistent", "at different
angles/between different surfaces/other smokes", "it is sometimes clearly visible through". A cloud
that one player sees through and another does not is a fairness problem, not only a look.

Sources: the players' files (the base and patches 97 to 109; the stock `resources.db` for what
changed), the exe (SHA-256 `ac33d993...3bf153`, names from `tools/re-kit/v026g/`), the recovered
shader sources (`srp-026g/shaders/stock/sm_4_0/`) and fxc's listing of the blobs players have, the
0.10b engine source for structure (always checked in 0.26g). Tags as in the notes' README: PROVEN
(read at the address or in the data given), LIKELY, GUESS. Numbers marked "model" come from a model
of the cloud (section 3.0); nothing here was seen in a game.

## 1. What the cloud is made of

**The item.** The game has one smoke grenade, `gameplay/items/weapons/smoke_grenade.options`
(`st_rdgm_name`, the RDG-M): `particle_explosion` = `fx/explosions/smoke_grenade`, fuse 4000 ms, no
damage. Toxic Smoke (441) plays `fx/explosions/smoke_grenade_toxic` instead (pack `toxic-smoke@1`:
the same system value for value, its two smoke materials with a green `constant_emissive`); Dense
Smoke (402) pauses the played instance for rank x 2.9 s (patch 180; technical-skills.md). PROVEN.

**The play.** The blast (`0x248720`) plays the grenade's instance (`+21Ch`, `scene_renderer::
play_particle_system` 0x22660) with a matrix built by 0x573C0 from the position at `+200h` alone:
identity rotation. So the cloud is upright and fixed to the world's axes whatever the grenade's
orientation, at the point the grenade came to rest. PROVEN.

**The system** (`particles/fx/explosions/smoke_grenade.particle`, stock bytes `a69dc7d3...`, never
replaced; one LOD, so no distance LOD; every emitter world-space, one loop, no velocity action, so
every card stays where it was born):

```
emitter      cards  born    life    size (m, uniform)  where (relative to the blast point)       material
smoke_centr    5    0 s     25 s    3.06 .. 5.92       sphere R 1 at y 0.5                     smoke_grenade_no_light
smoke         50    0.2 s   29 s    3.62 .. 6.57       cylinder R 8, height 2, at y 1.5        smoke_grenade_no_light
smoke_spon     1    0 s     0.46 s  0.2 -> 20 over life                                          smoke_spone_no_light
flash          1    0 s     short   (additive flash and a point light)                           flash
```

Each card's vertex alpha (ColorLife over its life): `smoke` 0 -> 1 by 6.5 % (full 2.1 s after the
blast), 1 until 60.4 % (17.7 s), then linearly to 0 at 29.2 s; `smoke_centr` full from 0.6 s, fading
16.4 s to 25 s. Rotation random, turning at -0.05..+0.06 turns a second. PROVEN (the file).

**Where the cards are.** The cylinder (`particle_domain_complex::generate` 0x370B10, case 6 at
0x3710F4, as 0.10b): a direction normalised from a random point of the square [-1,1]^2, then x and z
each scaled by its own random radius `8 - rand(0, 8)`, the height uniform. The radius is uniform, not
its square, so the centres crowd the middle: 15 % within 2 m of the axis, 46 % within 4 m, 79 % within
6 m; and 60 % lie within 22.5 degrees of a world axis (the square's normalised directions and the two
radii). PROVEN (code), shares from the model.

**The card.** A square parallel to the screen: render_sprites (0x1669D0) builds each card on the CPU;
the basis (0x1649F0) jumps on the screen alignment (`+16Ch`, table 0x1669B0): "Square" and
"Rectangle" (this file's) share 0x16681E, the view's right and up turned by the card's rotation, the
normal the view axis; `LockAxisFlags` is read only by "to axis". Corners at +-size/2 (0x166BAD). A
card is skipped when its alpha is 0.001 or less (0x166AE7; 0x1647E0 counts them). A per-particle
distance fade exists (0x1648C0: fade in over `+108h..+10Ch`, out over `+110h..+114h` of the eye's
distance) but its fields default to 0 (`set_defaults` 0x35A4A5..0x35A4BE) and no action of this file
sets them: no fade by distance. PROVEN.

**The material** (`material_instances/fx/explosions/smoke_grenade_no_light`, stock bytes):
`forward_default` (`effect_fstage_default_materials::compile` 0x1D8F40: `forward_base.ps` over
`vertex_base_z_shifted.vs`), forward stage only, no lighting stage, `blend_mode` 1, two-sided, soft
edges, the transparency and emissive maps `fx/lighted_smoke/smoke1`, uv distortion 0.15, no
view-angle fade (`use_angle_depended_attenuation` false). Blend mode 1 in `compile_begin` (0x1CD0B0,
table 0x1CD36C, case 0x1CD226): SRC_ALPHA / INV_SRC_ALPHA, depth test LESS_EQUAL, no depth write
(LIKELY for the field names, by mode 0's opaque values). `constant_emissive` 0.48 is raised to 2.2 when
read (0x1BFCB0, the 2.2 at 0x9CBF3C, called at 0x1D955A): 0.199. PROVEN.

**The texture** (`smoke1.dds`, DXT5 256 x 256, sRGB): alpha at most 0.83, 0.71 at the centre, about
0.6 out to half the radius, 0.16 at 0.7 of it, nothing past 0.8; 0.23 over the whole card. So one
card passes about 30 % at its middle and covers well only its inner half. Its colour, decoded, is a
grey of linear luminance 0.73 where the alpha is: the card's colour in the frame is about
0.199 x 0.73 = 0.14, whatever lights the scene. PROVEN (decoded).

**The program players draw it with.** The key of `forward_base.ps` (masked by `shaders/masks`:
TNORMAL 1, EMISSIVE 2, TTRANSPARENCY 1, VERTEX_INPUT_TYPE 7, USE_SOFT_EDGES 1, the rest 0) is
`______1________2_010__7________0_0__________0_0_1__000_0________0__`, and its two older spellings.
Players have `forward-effects@1`'s blob there (40,624 bytes; the same bytes `v021d-forward-fog@5`
put under the stock key): the stock program (14,200 bytes) with 0.21's fog for the 0.21 scenes,
chosen by the scene marker in `atmosphere_parameters3.w`; its alpha path is the stock one instruction
for instruction (fxc listings of both). The vertex program (`vertex_base_z_shifted.vs`, type 7) is
stock. Neither family's mask holds a `GLOBAL_*` macro, so no graphics option selects another program.
PROVEN.

## 2. From a card to the pixel

Each step and what it does to the cloud's opacity along a line of sight:

1. **Simulation.** The particle world (0x35AE10, as 0.10b) ticks every playing instance, seen or not,
   with the frame's time capped at 1/15 s (0x13D1CD..0x13D21D). Its budget is 50,000 particles
   (`+1B0h`, 0x35A59C) shared by all systems, and it shrinks every emitter in proportion only past
   it; a cloud is 57. The emitter's own cap is 100. Every random draw is one process-wide generator
   nobody seeds (thrown_and_placed.md, 0xAA48F8): each game places, sizes and turns the 55 cards
   differently. Opacity: none removed; the arrangement differs per player. PROVEN.
2. **Bounds.** Each emitter's box grows by each card's centre +- half its size (0x36015A..). PROVEN.
3. **Visibility.** Frustum against that box, then the hi-Z test of the sphere around it, culled
   as stock (patch 392 covers model surfaces only): an answer a frame or more old, about a camera one or
   more passes back, and for an emitter coming into view the answer at the index it had when last in
   view, another object's (renderer-026g.md 5.7; `get_results_and_prepare_bounds_particles` 0x1B84C0
   stores it at `+188h`, `is_occluded` 0x164500). Opacity: the whole cloud can be missing for a few
   frames when it comes into view. PROVEN (code), not measured for particles.
4. **Sort.** `filter_and_sort_particles` (0x1B6F60) sorts the emitters (not the cards) by the squared
   distance from the eye to the box's centre moved toward the eye by half its half-extent along the
   view; the insertion pass (0x1B95D0) puts the larger first: far to near. Cards inside an emitter are
   never sorted for this path (`sort_particles` 0x16A530 is called only by the G-buffer's particles
   and the lit ones, 0x178093 and 0x1964D1); with one grey, the order inside a cloud changes nothing.
   PROVEN.
5. **The two lists** (`stage_particles::execute` 0x14C220, slot 20). An emitter whose material has a
   particle-lighting effect (material effects `+68h`, the one `accumulate_particle_lighting` applies at
   0x19734B) is lit: drawn earlier into the offscreen target 57 and composited here in one pass
   (0x14C63E..0x14C75A: `resolve_particles_mask2`, `_copy`, `resolve_particles`). The unlit ones are
   split by the loop 0x14C536..0x14C58A, which walks the sorted list **from the nearest**: those
   nearer than the nearest lit emitter into list A, the rest into list B, each pushed in the order
   walked. Then: list B (0x14C631), the lit composite, list A (0x14C801). So unlit emitters are drawn
   **near to far**, and an unlit emitter farther than any lit one is drawn **under** every lit
   particle. Opacity: see 3.3. PROVEN (instructions read).
6. **The pixel** (`forward_base.ps`, the live blob), into generic0 (HDR, over blending, depth test
   against the scene's depth, no depth write):
   ```
   a   = texture.a(uv distorted) x vertex alpha
       x saturate((scene depth - card depth) x 3.99)     soft edge: 0 behind geometry, over 25 cm
       x (1 - exp(-card depth))^3                        near fade: 0.25 at 1 m, 0.65 at 2 m, 0.86 at 3 m
       x (1 - fog.a)                                     fog at the card's place
   rgb = lerp(0.14 grey x texture, fog colour, fog.a)
   ```
   Card depth is the view depth (the card faces the screen). PROVEN (fxc listing, both programs).
7. **After.** Volume fog (slot 21), the first person (slot 22), the post-process. Nothing there reads
   the cloud's depth (it writes none). PROVEN (renderer-026g.md 1, 9.2).

## 3. The symptom, part by part

### 3.0 How opaque the cloud is (model)

The model: the file's emitters and timeline, the exe's cylinder and sphere, the texture's alpha,
screen-facing cards, the soft edge and the near fade of step 6, flat ground at the blast point; a line
of sight's transmittance T is the product of (1 - a) over the cards it crosses in front of the
target. 1,500 random clouds stand for 1,500 players' games. In the full phase (2 s to 18 s):

```
line of sight (eye 20 m out, 1.6 m high)        cards crossed   median T     players with T > 0.1 / > 0.3
level, through the middle, chest                27              1e-10        0 / 0
level, 4 m off the middle                                       < 0.004      0 / 0
level, 6 m off                                  5.9             0.010        11 % / 3 %
level, 7 m off                                                  0.072        42 % / 17 %
level, 8 m off (the cylinder's edge)                            0.36         85 % / 57 %
through the middle, 3.5 m high                                  0.018        15 % / 3 %
straight down onto the middle (from 30 m)       4.5             0.055        P(T > 0.2) 20 %
50 degrees down onto the middle                                 0.024        P(T > 0.2) 10 %
30 degrees down onto the far edge                               0.080        46 % / 17 %
```

So through its core, at a level look, the cloud is opaque many times over for every player; what is
seen through it comes from its thin parts (the outer 2 to 3 m, its top, its first and last seconds,
seen from above), from distance fog, and from what is drawn over it (3.3).

Its time (level, through the middle): T 0.03 at 0.4 s, under 0.002 from 0.7 s to 24 s, 0.024 at 26 s,
0.15 at 27.5 s, 0.47 at 28.5 s.

### 3.1 At different angles

- **The cloud is a flat disc.** Centres 0.5 to 2.5 m above the blast point over 16 m, cards up to
  6.6 m: a level look crosses some 27 cards, a look from above 4 to 5 (table). From a roof or a
  hillside at 50 degrees down, one game in ten sees a player at the middle through T > 0.2; at 30
  degrees down, half of them see the far edge through T > 0.1. The same holds over its top (3.5 m):
  a head or a raised gun there shows. PROVEN (the file's domain), numbers model.
- **It is squarer along the world's axes.** Seen along a world axis, 7 m off the middle, median T
  0.072; along a diagonal, 0.154. Minor. PROVEN (0x3710F4), numbers model.
- **Not causes:** the cards always face the screen (no edge-on fade: the program's REFLECTION is 0);
  the order of the cards inside a cloud does not change its opacity (one colour, over blending).

### 3.2 Between different surfaces

- **The cloud is a fixed grey, unlit.** Its colour is 0.14 in the frame's linear light whatever
  lights the scene (section 1). Over a background of light L, a target's contrast through the cloud
  keeps the share `T L / (T L + (1 - T) 0.14)` of what it has without it:
  ```
  T \ behind it      sky (~1.5)   sunlit wall (~0.5)   shaded wall (~0.1)   dark room (~0.02)
  0.01               0.10         0.03                 0.01                 0.00
  0.05               0.35         0.16                 0.04                 0.01
  0.10               0.54         0.28                 0.07                 0.02
  0.30               0.82         0.60                 0.23                 0.06
  ```
  So where the cloud is thin (its rim, top, last seconds, seen from above), a player against the sky
  or a sunlit wall keeps a third to half of its contrast and shows as a dark shape, and the same
  player against a shaded wall vanishes. The formula and the 0.14 are PROVEN; the backgrounds' light
  is a GUESS (sun intensity 2 on level_01's day, `brdf.h`'s diffuse has no 1/pi; the tone curve
  then compresses the bright end) and needs a capture (section 5).
- **Behind see-through glass the cloud is drawn on every other row.** OLTA glass (renderer-026g.md 9.3)
  writes its depth on odd rows and discards its pixels on even ones; slot 19 resolves the two rows;
  the cloud is drawn after it (slot 20, `force_pre_distortion` false) and depth-tested, so behind a
  window it lands only on the rows the glass gave up: at most half its cover. Through a window
  everything behind the cloud shows at half strength or more. PROVEN (code order and the depth
  test), not seen.
- **The world's geometry does not shape it.** The 16 m disc is placed with no test against walls,
  floors or slopes: with the blast 1 m from a wall, a third of the centres are behind it (0.5 m: 39 %,
  2 m: 24 %, 4 m: 11 %); those cards are hidden from the open side by the depth test and drawn on
  the far side of a thin wall, in the room behind it. Cards reach 2.8 m below the blast point and
  5.8 m above, through floors and ceilings. PROVEN (domain, depth test), shares model.
- **Not causes:** the soft edge fades only the 25 cm in front of a surface; the sky's depth is the far
  plane (renderer-026g.md 10.1), so the cloud is whole against it.

### 3.3 Other smokes, and what else is drawn with it

- **Two grey clouds** cross: their transmittances multiply, more opaque, never less. With a green
  (Toxic) cloud the colours mix in the wrong order (below). PROVEN.
- **Unlit effects behind a cloud are drawn over it.** The unlit emitters are drawn near to far (step
  5), and nothing writes depth, so an emitter whose sort point lies behind the cloud's (the cloud's
  point is about a quarter of its width in front of its middle) is blended after it: a muzzle flash
  (`forward_fire_fresnel`, additive), hit sparks (`fx/hits/mini_spark`, additive), artefact and
  anomaly effects of a player inside or behind the cloud are drawn at full strength in front of it,
  where the right order gives them T. PROVEN (code), not seen.
- **Lit particles are laid over the cloud whenever one of them is nearer.** If any lit emitter sorts
  nearer than the cloud, the cloud goes to list B, before the lit composite, and every lit particle
  on screen is laid over it, those behind it too (the composite tests the scene's depth only). Lit in
  the live content: the muzzle smoke of nearly every gun (`fx/weapons/small_smoke`, `shotgun_smoke`,
  `rot_smok_fre`), the dust and blood of bullet hits (`fx/material_hits/` concrete, ground, foliage,
  asphalt, plastic, water, blod: `fx/hits/debris_*`, `blood_splash`, `torus_smoke`, `foam`), the frag
  grenade's smoke (`grenade_smoke`, `static_trail`), the maps' dust, fume and anomaly smokes. So while
  a player fires (their own muzzle smoke a metre away), the dust and blood of their hits on someone behind
  the cloud, and that player's muzzle smoke, show on top of it; a frag's smoke near the cloud shows in
  front of it or behind it depending on which sorts nearer. PROVEN (code; materials from the content).

### 3.4 Sometimes clearly visible through

**For everyone at the same place:** the cloud's thin parts (its outer 2 to 3 m, above 3 m, its first
0.6 s and its last 3 s), a look from above, the window rows (3.2), the effects drawn over it (3.3),
a thin part against the sky (3.2).

**Between players**, at the same moment:

- **Each game's cloud is its own.** The rim is where it differs: 7 m from the middle at chest height
  the median T is 0.07, but 17 % of games see T > 0.3 there; 6 m off, 11 % see T > 0.1 where most see
  0.01. A player at the rim can be hidden on one screen and plain on another. PROVEN (unseeded
  generator), numbers model.
- **Inside the rim one sees out better than one is seen.** The near fade removes the cards within a
  metre or two of the eye. 3 m inside the edge, looking out: median T 0.60; seen from 20 m outside
  at that same place: 0.145. 2 m inside: 0.91 against 0.38. In the middle both are opaque. PROVEN
  (program), numbers model.
- **Distance.** The program multiplies each card's alpha by `1 - fog.a` and also turns its colour to
  the fog's, though what is behind the cloud is fogged too: the far player's cloud is thinner. The
  fog's alpha (the weathers' `mie_fog_*` and `rayleigh_fog_*`, as `atmosphere_parameters0..3` take
  them, LIKELY mapping): level_01 day 0.04 at 50 m, 0.14 at 100 m, 0.23 at 150 m; its rain 0.07, 0.18,
  0.30; level_03 rain 0.13 and level_05 evening 0.10 at 100 m. At the rim (6 m off, chest): median T
  0.010 near, 0.021 at fog 0.1, 0.040 at 0.2, 0.069 at 0.3; games with T > 0.1: 11, 16, 23, 36 %. A
  player 150 m away in the rain sees the rim four to seven times clearer than one at 20 m. PROVEN
  (program), numbers model.
- **Firing** puts the shooter's own lit muzzle smoke nearest, so for them lit particles behind the
  cloud are drawn over it (3.3).
- **Peeking** a corner beyond which a cloud stands: the cloud can be culled for a few frames (step 3).
- **Joining late:** a game that joins after the blast never plays the cloud (technical-skills.md).
- A game that drops below 15 frames a second runs the cloud's clock slower (step 1): its fade comes
  late. Minor.

**Settings.** No graphics option changes how the cloud is drawn: its programs are keyed by no option
(section 1, PROVEN); the budget is a constant and the cloud has one LOD and no fade (PROVEN); the
console variables `max_particles` and `particle_lod` (registered at 0x851681 and 0x8516E1) have no
other reference to their values, 0xA799D0 and 0x1F1D9CC (LIKELY unused); Particles quality keys only
`offscreen_particle_lighting` and its vertex program, the lit particles' lighting per vertex or per
pixel (PROVEN, `shaders/masks`); occlusion culling's Fast and Accurate cull particles alike (patch 392
covers model surfaces only). Render scale, resolution and anti-aliasing enter none of the alphas
(LIKELY; TAA can smear the cloud in motion, not thin it). So the thinnest cloud a player gets is not
chosen in the menu: it is from far away in fog, from above, from just inside its rim, through a
window, or while firing, against the sky.

## 4. What a consistent smoke needs

"Fair" removes a difference between players or a see-through that only some situations get; "even"
makes the cloud itself evenly opaque. None of it is built.

```
mechanism and issue                    kind   smallest change                                         cost; what it changes in the look
unlit effects drawn over it #4326      fair   exe: build lists A and B far to near (reverse the       none; flashes, sparks and glows behind a cloud
                                              walk at 0x14C536, or draw each list from its end)       are dimmed by it as they should be
lit particles over it #4327            fair   exe: composite the lit particles before list B,         none; a lit effect in front of a cloud (own muzzle
                                              or content: make the cloud lit (below)                  smoke) is then drawn under it
fog thins it with distance #4328       fair   shader pack: drop `a *= 1 - fog.a` in the cloud's       none; distant particles stay as opaque as near ones,
                                              forward_base keys (all particle keys for one look)      their colour still turns to the fog's
per-game arrangement #4329             fair   content: a cloud of single-card emitters at fixed       ~55 draws a cloud instead of 4; every game the same
                                              places, sizes and turns; or exe: seed the generator     cloud; with the sort fixed it sorts per card
                                              per cloud from the grenade and its blast tick
near fade, inside vs outside #4330     fair   shader pack: a near fade of a few decimetres            none; cards close to the eye show inside the cloud
                                              (e.g. (1 - exp(-4 z))^3) in the cloud's key
glass rows #4331                       fair   exe: resolve OLTA after slot 20, or glass as forward    an exe change of slot 19's order; or #4297
                                              transparency (#4297)
hi-Z culls it late #4332               fair   exe: store particle emitters' answers as visible        draws a hidden cloud's cards (depth-rejected)
                                              (as patch 190 does for probes)
late joiners get none #4333            fair   exe: play the clouds of the last 29 s at their age      an exe change at the joiner's first world
                                              (particle_world::set_particle_system_time 0x35B9F0,
                                              inferred name: check first)
fixed grey, unlit #4334                even   content: draw it with a lit material (the stock         the offscreen lit path: lower resolution with a depth-
                                              `fx/explosions/smoke_grenade`, particle_lighting; a     aware upsample, lit per vertex at Particles Low and
                                              green copy for Toxic)                                   Medium, per pixel at High; a GPU cost to measure
flat disc, thin rim and top #4335      even   content: a taller domain, more cards at the rim         more overdraw
ignores geometry #4336                 even   exe: drop or move cards born inside the world           an exe change of the domain's spawn; or content:
                                              (a ray from the blast point at spawn)                   a smaller disc
```

Order of effect for players: the cloud's core is opaque already, so what is seen through it there
comes from what is drawn over it or not drawn (#4326, #4327, #4331, #4332, #4333: exe changes, small
but for the glass and the late join). Fixing those leaves the cloud's own thin parts; #4328, #4330
and #4329 make those the same for every player (two shader-pack changes and a content cloud); #4334,
#4335 and #4336 make the cloud even.

## 5. What only the game can settle

All need a thrown smoke, so a test the owner arranges (two local games side by side for the
per-player ones; `capture.md` for still poses once a cloud stands):

1. A player behind a cloud firing: is their muzzle flash drawn over it (3.3)?
2. Firing into a cloud with someone behind it: do the dust and blood show on top while firing and
   not otherwise (3.3)?
3. The same cloud from 20 m and from 120 m on a rain weather, at the rim (3.4).
4. A cloud seen through a window (3.2).
5. Stepping out past a corner with a cloud beyond, frame by frame (step 3).
6. A player at the rim seen against the sky and against a shaded wall; the frame's HDR values behind
   it (generic0) to replace the GUESS of 3.2.
7. Two games at the same spot: is the rim different (3.4)? From inside the rim and from outside (3.4).

## Issues

Filed 2026-12-20, one per cause (section 4's rows):

- #4326 unlit effects behind a cloud drawn over it (lists drawn near to far)
- #4327 lit particles laid over a cloud whenever one sorts nearer
- #4328 fog multiplies the cloud's alpha over a fogged background
- #4329 each game places the cards differently (unseeded generator)
- #4330 the near fade: inside the rim one sees out better than one is seen
- #4331 behind see-through glass, every other row
- #4332 hi-Z culls a cloud for frames as it comes into view
- #4333 late joiners never see a standing cloud
- #4334 a fixed unlit grey: thin parts show players against the sky
- #4335 a flat 16 m disc: thin from above, at its top and rim
- #4336 the cards ignore walls and floors
