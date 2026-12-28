# The lights a bake reads from a map

`crates/ao-bake/src/lights.rs` reads every light of a project as 0.26g draws it, `probes.rs` its environment probes. The
formulas' places in the exe and the programs are in their comments; `map-lights --game <folder> [--project <project>]
[--each] [--at x,y,z,nx,ny,nz] [--sky x,y,z,height]` prints them. `sky.rs` gives the sky's light along a direction.

**Units.** What a light program adds to the diffuse accumulator, linear. A surface sends back albedo times it: no program
divides by π.

**The order of a point's light.** Black (0x13C777), on 0.11e's weathers their skylight; the probes, widest `radius` first,
each mixed over the rest by its alpha; the ambient lights that tint, then those that add; the height's factor and the shade;
the lamps; the sun in the composition. On 0.11e's weathers the sun and the rest are added as square roots (`Sum`).

**A lamp's end.** In our builds' point and spot programs the light is 0 from the range on. The game's own programs keep
0.001 of the base there, up to 5 % beyond the range; the module follows ours.

**Checked.** The sm_4 code of the mounted programs, run step by step on the processor with the constants the exe sends, against
the module: the ambient sum at 400 points of Vector `level_07/day_4` and 400 of `v011w_level_03_evn/evening_4`, half of them in a
probe's edge (2026-12-24, no difference reaches 0.01 %), and the unshadowed lamps at 341 places in reach (2026-12-23, none 0.1 %).

**How far a probe and an ambient light reach.** R is `radius`, w `probe_side_width` or `side_width`, d the distance from its place,
s(a, b, x) the smoothstep. The game adds one chance of 0 to 0.1 m a light to R wherever it stands.

| | drawn as | its share of a point |
|---|---|---|
| ball probe (`geometry` 0) | the ball of 180 triangles, **of radius R** | 1 - s(R - w - 0.05, 0.98 R, d) |
| box probe | the box of its object's matrix, half lengths h | product over the axes of 1 - s(abs(h - w), h, abs(x)); `smart_attenuation`: `Volume::alpha` |
| ambient light, ball | the ball of radius R | (1 - min(1, (d / 0.98 R)^2))^`attenuation_power`, by `Facing` |
| ambient light, box | the box of its object's matrix | the box probe's with w / h, by its normal: `Shape::share` |

- **A ball's soft edge is drawn, all of it.** Its last 2 % lie under the flat faces of the mesh, where the share is under 0.02. A side wider than the
  radius only means that the light falls off from the middle on: it is drawn too (Vector's `door(6)`: R 3.1, w 3.7).
- *A fault this had until 2026-12-24.* The ball was taken for one of radius R - w, so its light was cut off hard where the fade begins, and a
  probe with w over R for empty. The reason was [esp+54h] at 0x180BE6: three arguments lie on the stack there, so it is the outer radius
  (`tools/re-kit/v026g/abi_inputs.tsv`). It touched only what reads the lights (`--light`): 34 of Vector's probes and 7 of the Radar's evening.
- *What says so now.* `client-patches/check_light_shapes_026g.py` runs the exe's own code from an object's fields to the draw (`insert`, `set_properties`, the
  loop) for four probes and five ambient lights of the two maps and reads the mesh's matrix and the programs' constants. The game's
  programs, run on those constants, make the shares in `crates/ao-bake/testdata/light-shapes.tsv`, which
  `a_light_reaches_as_far_as_the_exe_and_its_programs_have_it` holds the module to. The check of the whole sum gave the programs constants and a mesh by our own
  reading until then, so it could not see the fault.
- *Not from the exe's run:* the way from an object's `rotation` to its matrix (`load_transform`, 0x2A61F0) is read; the models stand by the same one.
- The module leaves an ambient ball's mesh out: at most 0.02 of the light too much, in the last 3 % of its radius.

**What the probes' cubes hold.**

- The game makes them of its own picture: `fill_environment_probe_face_mirror.ps` stores the frame, and
  `fill_environment_probe_face_diffuse.ps` adds that picture up over the half sphere, by the cosine.
- On Vector the picture is albedo times the lamps' and the sun's direct light in the game's units: a fit of the cubes to this
  module's light, traced with shadows, gives the lamps a factor of 0.66 to 0.90 and the sun 0.76 to 1.13; where neither
  shines, light of 0.2 to 0.46 is left. A room with a coloured lamp and no window keeps the lamp's colour in every weather.
- On 0.11e's Radar the rooms with a lamp are warm and the ones without bluish. The factor is not settled there: its editor's
  picture was cut off at white.
- The level is the authors': each probe has a `diffuse_multiplier` (0.15 to 2.5 on Vector, 0.3 to 27.8 on the Radar).

- They are taken at the object's `position`, the one place the file has: each cube against the map as traced from there and from beside it
  (2026-12-24, albedo and direct light, 6 x 16 x 16 directions) correlates by 0.66 in the mean of Vector's 73 and 0.64 of the Radar's 36, half a metre
  beside it by 0.52 and 0.58, 1.5 m beside by 0.32 and 0.44. About ten on each map fit better beside it: moved after their picture was taken.

So bounced light laid over the probes would count the lamps and the sun twice, and what the cubes hold of them cannot be
subtracted, for its level is a matter of taste. How the probes' light is spread anew by the traced light: "Joined to the probes", below.

**The sky** (`sky.rs`, `Sky::at`).

- What it is: the two scattering tables (`make_mie_rayleigh_texture.ps`), the dome that reads them (`atmosphere.ps`), the
  layer of clouds over it (`atmosphere_clouds.ps`; `sky_clouds_blend_mode` 0 multiplies the sky by it, else it goes over by
  its alpha). It is drawn into the same target as the lit surfaces, so its units are theirs. It is drawn where the stencil is
  0; the composition and the fog over distance only where it is not (0x1D28FA). Rain, particles, local fog volumes and the
  screen's own effects (god rays) go over it and are not in here.
- The domes' corners, texture places and tangent frames are the exe's (0x1D1C60, 0x1D0810), compared with what its
  constructors make. The clouds' texture is stored by the sRGB curve (the last byte of its `.dds`), the normals and the
  probes' cubes are not.
- Checked 2026-12-23 against the mounted programs run step by step: Vector `level_07/day_4` at 400 directions, no difference
  over 0.05 %; at 60 each its `evening_4` (dust) and `rain_4` (lit clouds without normals) and the Radar's
  `v011w_level_03_evn/evening_4` and `v011w_level_03/day_4`, none over 0.03 %. The Radar's `rain_4` is read, not compared.
- The sky's light on level ground, at scene time 0:

  | weather | red | green | blue |
  |---|---|---|---|
  | Vector `day_4` | 0.257 | 0.377 | 0.516 |
  | Vector `evening_4` | 0.422 | 0.295 | 0.257 |
  | Vector `rain_4` | 0.119 | 0.176 | 0.213 |
  | Radar `v011w_level_03/day_4` | 0.366 | 0.416 | 0.482 |
  | Radar `v011w_level_03_evn/evening_4` | 0.245 | 0.292 | 0.323 |
  | Radar `v011w_level_03_rain/rain_4` | 0.219 | 0.229 | 0.224 |

- The moment: the clouds turn, on Vector once in 1000 s. The module has them at `scene_time` 0. The probes' cubes show them
  there too (found to about 0.5 s). Over a turn the sky's light on level ground goes from 0.24/0.35/0.49 to 0.28/0.40/0.53;
  it is 0.26/0.38/0.52 at 0 and in the mean.
- 0.11e's weathers: patch 350 draws the tables and the dome with 0.11e's programs when the project's `srp_renderer_v011w`
  has `inscatter_distance`, the clouds when it has `clouds_color`; the module goes by the same keys. The tables take 20 steps
  of 50 for 10 of 16, and go by `atmosphere_rayleighSun_multiplier` where 0.26g sends `sun_intensity`. The glow around the
  sun has the haze's colour, not the sun's. The clouds have no light and no fog of their own and thin out to the horizon. The
  composition writes albedo times light, linear, into the target the sky is drawn into: the units are the same here too.
- The dust before the clouds (`mie_fog_*`, `calculate_fog`): over `mie_fog_base_height` it thins by the eye's height, by e
  every `mie_fog_falloff_height` metres. A bake has no eye: `Sky::at` takes the height of the point that gets the light.
  Vector's weathers do not name the falloff, and the constructor's is 1 m: under the base the height changes nothing, a few
  metres over it the dust is gone. On Vector's evening that is worth 3 % in red and 5 % in blue on level ground, between 75 m
  and 82 m; nothing on the map is placed over 67 m, so one sky does for all of it.
- The sun's disc is drawn when `sun_moon_texture` is there and `use_sun` is on (0x1A46AA); the sky's stage does not read
  `use_sun_moon_texture`.
- Clouds whose texture has no name or no file are not drawn: the request ends with an error and no stand-in (0x3E1672), the
  environment keeps nothing (0x259C38) and the layer is left out (0x1A4DE6). `lobby_scene/hangar_046` is such a project, its
  sky is the bare dome. The module takes an empty name so; a name without its file fails.
- Lit clouds without a normal map have a program of their own, with a normal of 0: half the sun, 0.7 of the skylight.
- Not read yet, the project fails with the setting's name: the stratosphere, the sun's disc, another build's look.

**The probes' cubes do not hold the live sky.** Vector's sharp cubes are the same programs' picture in the same scale, with
another sun:

- The scale is 1. The clear sky goes with the tables' number to the power 1.4, the skylight on the clouds with the number
  itself; both give 5, with no factor left (skylight alone: 5.03, 5.00, 4.97 in red, green and blue).
- The live frame has 3 there (`sun_intensity`). The sun's colour in the cubes, from the glow and from the lit clouds, is
  about 5.1/3.1/1.5, the live one 2.86/2.14/1.45. So the cubes' sky lights level ground 1.8 times as much as the live one.
- Why is open. Either the project had `sun_intensity` 5 and a redder `sun_color` when they were made, or the editor went by
  0.23h's rule, whose exe feeds the tables with `atmosphere_rayleighSun_multiplier` (0x125706 there), 5 in this project.
- With those numbers the module's arithmetic gives the cubes back where a ray from the probe leaves the map, over 30 degrees
  from the sun: half of the texels within 3.3 % in red, 1.2 % in green and 1 % in blue. Nearer the sun the cubes are redder
  (median 12 %), most likely the god rays.
- The cubes' smaller levels are blurred for rough reflections: they mix the sky with what stands before it. Only the largest
  shows a direction.

**Not read, or not in it.**

- The directional occlusion the lamps' and the sun's programs add at quality 3 (it reads the screen).
- The light through leaves and grass from behind.
- Fresnel by the eye: 0.11e's sun and probes, 0.21d's lamps. The module gives what is seen straight on.
- The 0 to 0.1 m the game adds to a probe's and an ambient light's radius by its address in memory: which of two probes of one
  radius lies on top changes from game to game (#4636). The bake takes them as proposed there: the larger box or ball below, the smaller
  on top, and of two alike the one that comes first in the project below (`Probe::over`). Vector's day has 15 such pairs, the Radar
  Station's evening 21.
- The lights of particles, anomalies and glowing materials.
- 0.69d's probe tiers and its facing in an ambient light's power: such a project fails with the object's name.

## The map's own light in a bake

**`ao-bake --light`** (#4617; no map ships with it) bakes the map's own light into the coarse pages. A coarse texel's rays
are also followed over any distance: at each face they meet, the lamps' and the sun's light on it with its shadow and the ambient
lights' that add, times what the face gives back, `--light-faces` faces after one another, and the sky's light where a ray leaves the
map. The coarse page then holds in the tint's place what that makes of the game's ambient light, one page a weather. Direct light
stays the game's. It lies over the finished bake of the same models and distances without it, which `--over` names.

- **The near shade once** (`texels::Light`). The light of a coarse point has lost what stands near it, and the fine share, which
  multiplies it in the game, takes that away once more. So the page holds the light over the received share *of the same points*:
  a near face is in both and goes out. A floor under an even sky with a red wall and a slab 10 cm over it beside that, each fine
  point traced by itself, against the page times the fine share, sums over the floor (`a_near_face_takes_the_light_away_once`): at the
  corner 0.99, under and around the slab 1.02 to 1.04, both 1.00 to 1.01. Without the division 0.84, 0.65 to 0.67 and 0.78. At
  the slab's sharp edge one texel can be off by 0.11: 20 cm points do not follow it.
- **Ambient lights that add are lamps of a kind** (`Lights::placed`). Their authors put light where they wanted it, and a room may have no
  other: Vector's day has 33 of them, 0.22 of all its ambient light. So they stay where they are and are not spread. A place has
  of them what the near faces leave open (`Read::open`), not the received share: what those faces give back of them
  is in the traced light, for each face a ray meets is lit by them too, with the open share the finished bake has there. The received share would
  count the near bounce twice (0.4 % of Vector's light). The ones that tint change the probes' light alone and go with it (they take it to 0.98).
  The card has them as shapes and one change with the height (`CardPlaced`, `CardHeight`; `placed_on` in `look.comp`).
- **0.11's sum** (`shine.rs`, `Over`). A 0.11 weather adds the sun and the rest of a place's light by their square roots, so a
  sunlit wall is brighter than the two together. The face a ray meets gives back what the sun and the lamps make of the game's
  ambient light on it: sum(lamps + A k, sun) - A k. A is `Lights::ambient` on the side the sun shines on, one a face (the square of
  the mean root over places 2 m apart, at most 36), and k the shade on it at the very place the ray meets.
  - *The shade* (`Shade`) is that of a finished bake without the map's light, which `--over` names and which has to be of the same
    models and distances: k is the received share times its tint there, read through the bake's own tables as the pixel
    program reads them (`verify.rs`, `Model::read`; `shade` in `look.comp`), so a face gives back the game's own sum. The share is in the
    fine pages alone: the coarse ones hold what the faces leave open without what they give back (the ambient lights' k), and the tint. A ray that
    has met a face knows the face and the place: the face's record leads to its chart, and the place along the chart's axes is the
    place in it. On the card that takes the tables, the share's packed blocks and the tint's texels, 271 MB for the Radar
    Station's evening, and A with the records 34 more; reading the bake and reckoning A takes 3 s on two threads. The shade is read only
    where the sun shines.
  - *No bounce twice.* The probes' pictures in A hold bounced light, so A k itself is taken off again: the rays go on and bring that
    light. What is left of A is only how much brighter it makes the sun, 2 sqrt(sun (lamps + A k)). In the shade, by lamps alone and
    in a plain sum (all of 0.26g's weathers) A changes nothing. What the ambient lights add of A k is given back beside that. A hall with a hole in its
    roof (`the_ambient_light_is_in_what_the_sun_gives_and_not_counted_itself`): the shade gets nothing of A, and what comes to
    the ceiling over three faces is more by exactly what a sunlit place is. A sunlit corner of a floor and a red wall, where a
    little over half of A comes (`a_sunlit_corner_gives_back_the_games_own_sum_with_its_shade`): what a ray brings from it is the
    game's own sum within 0.5 %, by the plain rule and on the card, where A with no shade gives 1.3 times too much.
  - *Where it is off.* The bake it lies over has the even light's tint, the one that is made has the traced light in its place: k is
    the finished bake's. For `alone` A stands for the traced light that will be in its place.
  - *How much.* A is much: the Radar Station's sun is weak beside its ambient light. On its evening a sunlit place has 0.12 of the sun
    and 0.36 of A (green, the middle of 340,000 places, one to 2 m2), and gives back 4.5 times what the sun alone would (3.6 to 6.4
    for eight tenths of them), 4.3 times in all; `v011w_level_03/day_4` 3.0 times, by the faces' middles. The shade is little there: what
    stands near a place mostly takes the sun from it too, so k is over 0.96 at nine tenths of the sunlit places. With no shade 3 %
    of them would give back over 1.05 times too much, 1.2 % over 1.1 and 0.07 % over 1.3.
- **What it does to a map** (`spread`, over b1's bake; about 25,000 places an eye sees by the plain rule, one to 4 m2; the ambient light as
  drawn over b1's):

  | | Vector `level_07/day_4` | Radar Station `v011w_level_03_evn/evening_4` |
  |---|---|---|
  | darkest hundredth and tenth, at most | 0.61, 0.80 | 0.70, 0.85 |
  | middle place | 0.97 | 0.99 |
  | brightest tenth and hundredth, at least | 1.26, 2.33 | 1.24, 1.77 |
  | under 0.2 | none | none |
  | places that see no sky, all together | 0.97 | 0.97 |
  | all light; of the places under 0.15 in b1 | 1.00; 0.98 | 1.00; 1.03 |
  | of the probes' light, from nowhere | 0.40 | 0.69 |

  The finished bake of Vector, read as the game does at the same places: 0.61, 0.80, 0.97, 1.20, 1.83, and 0.95 where no sky is seen. Its texels are
  20 cm wide, so the brightest hundredth is less bright than at single points. The Radar's: 0.71, 0.86, 0.99, 1.23, 1.69 and 0.97.
  Traced again at every fourth pixel of the 18 views, each view as a whole is within 0.02 of its file; off by over a quarter are 1.8 % of the
  pixels on Vector and 1.2 % on the Radar: small lit patches a texel blurs, and the dark bands below.
  Two faces after one another give 0.997 of the light three do, one gives 0.97, and four change nothing.
- **One sky a map.** 0.26g's clouds are seen through dust that thins over `mie_fog_base_height`, so the sky is another for a
  place over that. `Shine::of` refuses a map with a face over it. None has: Vector's faces end at 38 m and its evening's sky changes over 75 m, and 0.11's clouds have no dust.
- **Projects with no light of their own yet.** 94 of 292 have another build's sky, marked by its `mie_fog_base_height`, which `Sky::load`
  refuses: all of `v021d_level_01` to `_06`, `v032a_level_09`, `v044a_level_09` and `v069d_shooting_range`. 10 more place things over the
  height where their sky changes, by the placements' own heights: `level_06/rain_*` (six; 50 m, a thing at 51) and `lobby_scene/{camp_069,
  chapel,day,stk2_bunker}` (0 m). A face can be higher than its model's place, so there may be more. Only `--light` asks for a sky.
- **Joined to the probes** (`join.rs`). The probes' pictures have all the map's lights in them, at a level the authors chose for each
  (above): traced light added to them would count those twice. So what a probe gives in all stays, and is split.
  With M the probe's light on all it lights, shaded as in the bake under this one, and T the traced light there by the probe's shares, both in the
  game's units (`Given`, `Means::split`), and both by themselves for its places inside and outside (`Sums`):
  1. Each place has the smaller of the traced light t and the authors' m: t times the largest factor up to 1 at which no colour is over m.
  2. Of what is over it, all places have the same part k: 1 where T is no more than M in any colour, so a place has t whole; else as much
     as M leaves, 0 at the least.
  3. What is left up to M comes from nowhere, each colour by itself, as a part of m, with the tint and the share the bake under this one has there.

  What lies under the probes (0.11's skylight) is treated as one more.
  - A probe gives as much as before in all, in every colour. A room lit evenly stays as it was, where two probes overlap too, and nothing jumps
    (`a_floor_lit_evenly_keeps_the_games_light_where_two_probes_overlap`, `each_probe_gives_as_much_as_before_and_nothing_jumps`).
  - A map with no light of its own gets its texels as without `--light`, byte for byte (`a_near_face_takes_the_light_away_once`,
    `with_no_light_of_its_own_a_map_is_as_without_this`). For this the light from nowhere takes the whole received share and not
    the open one: no ray carries it, so nothing else would bring what near faces give back of it.
  - *Why not all of M spread by T* (the first form, c T / m of each source). A probe often covers several rooms, and its picture says the authors
    wanted them all at that level, while its lamp stands in one corner. All spread by the lamp, the corner is too bright and the rest black: on the
    Radar Station's evening 5.7 % of the places fell under 0.05 of the game's light and 11.6 % under 0.2, a middle one of 0.00 to
    0.06 in four places looked at (-56 9 -13, -25 7 -18, -18 8 24, -22 29 -13; now 0.77 to 0.89). There T / M is 0.15 to 0.29, and 0.31 for the box
    over the whole map: no real light there explains the authors' level. On Vector T / M is 0.59 at the middle of the light, and 22 of 55 probes
    have T over M, with 8 % of the light.
  - *Why the smaller first.* A probe over many rooms has T over M by the sun in a few of them. Cut by one M / T, the others would lose light their
    authors gave them for a window elsewhere: Vector's `indoor(15)` has T / M 4.96, and its room with the shelves (85 25 -33) was at 0.75 of b1, though
    the rays alone bring it 0.034 and the authors gave 0.022. Now it is at 0.99 (`a_room_gets_no_less_for_the_sun_in_another_of_its_probe`). 26 of
    Vector's 73 probes have T over M in a colour, 1 of the Radar's 36. At T = M and under it the rule is the split alone
    (`at_the_authors_sum_and_under_it_the_traced_light_is_whole`).
  - *Why inside and outside by themselves.* A probe over a room is often over its roof and the yard as well. With one sum for both the sky on the roof
    pays for the probe's level, and the room below loses it: the Radar's indoor ball (-21.7 5.9 -13, radius 21.8) had T / M 0.65 for what
    faces up, half of it on a seventh of the surface, its roof at 10.7 m, and the floors of its rooms fell to 0.40 to 0.45 of b1 with next to
    no traced light anywhere in them. Of all places that see no sky, 0.87 of the light was left on the Radar and 0.85 on Vector; now 0.97 on both
    (`a_room_under_a_sunlit_roof_keeps_its_light`). A place is outside by the share of its directions that reach the sky, wholly from a tenth on
    (`Comes::OUTSIDE`), so nothing jumps at a door.
  - *Tried on paper and worse: the traced light at the picture's own place* in place of a sum over places (P there, A the probe's light there, A - P from
    nowhere everywhere). The place is known (above), but it says little of the probe's others. Places without sky under 0.8 of b1,
    though the places of the probe that they see do not explain it: Radar 34 %, Vector 22 %; with one sum 30 % and 23 %; with two 7 % and 6 %.
  - **The next step, if the owner wants the real light** (decided 2026-12-24: not before, and then before any further bake). Two things:
    1. *Sums for each room.* Between two rooms of one probe a lamp in one still takes from the other, up to the probe's T / M inside. Without the
       step the Radar's consoles (-23 8 -27) and the wall with its two windows (-27 8 -33) lose 8 to 10 % for no reason: the views have 0.87 and 0.89 of b1, by
       their own rooms alone those places would keep 0.97 and 0.96, and no lamp is in either. So the Radar's bake is not shown. Vector's lockers (-12 18 -31) keep 0.88, by
       their own room 0.94. Of all places without sky 7 % on the Radar and 6 % on Vector are under 0.8 with nothing in their own room to explain it.
       *The rule:* M and T for each place over the places of the probe that it sees, in place of all of them; the rest as now. On paper, with up to
       the 500 nearest, places without sky keep 0.98 (Radar) and 0.96 (Vector) in all, for 0.97 on both now: the sum hardly moves, but no room pays for another.
       *Its cost:* at most 500 rays for each counted point, 150 million on the Radar, against some 256 and more for each of its 24 million coarse texels; and a
       texel has to take the sums of the points it sees, blended, or the light jumps where the seen ones change (not worked out: doors are where it will
       show). Then b3 of both maps anew (687 and 866 s). Nothing in the game changes. b4 and the bakes without `--light` stay.
    2. *Dark bands at the foot of walls.* Many walls go on under their floor, and a coarse texel there sees no light. Read between it and the
       one above, the wall's lowest centimetres are too dark. That is most of the bands on the Radar, where 76 % of their pixels are on such a wall (33 % of the
       other foot pixels), and at most half of Vector's (50 % and 29 %); the rest was not looked into. Against the light traced at the pixel, wall pixels up to 6 cm over a floor in the 18 views:

       | | under 0.8 of the right light | under 0.6 | strips of 10 cm of wall with a band | its height, 50 and 90 % | its darkest, middle |
       |---|---|---|---|---|---|
       | Radar b3 | 18 % | 9 % | 18 % | 9 cm, 15 cm | 0.60 |
       | Vector b3 | 7.5 % | 0.7 % | 14 % | 3 cm, 10 cm | 0.73 |
       | b1, either | 1.5 % | 0.1 % | | | |

       On the Radar `lamp` (-19 7 -13), `window`, `consoles` (-23 7 -27) and `door` have it, a quarter to a third of the lowest 10 cm; `windows` and `one-lamp` do not. At ceilings
       it is 1 to 3 %. b1 has next to none: its shade is in texels of 5 cm, and its colour has no brightness. (Its direction and its open share
       are coarse too and were not looked at there.)
       *Ways to end it:*
       - *The texel asks which side it is on.* One that no eye sees, and that a face cuts off from a neighbour an eye does see, takes that neighbour's light
         (`fill` does this already for texels inside a solid). Eight rays of 20 to 28 cm for each coarse texel, 3 % more than its 256 first rays, so under half a
         minute of the Radar's 866 s (calculated, not measured); nothing in the game, the file or the video memory. b3 and b4 anew. This is the one to build;
         it ends the bands of walls that go on under the floor, not the others.
       - *Finer texels.* Of 10 cm for the light alone they take 101 MB more on the Radar, 333 of the 268 the bound allows, and the band is half as high, not
         gone. At walls alone they need rectangles of their own: another file format and another program in the game.
  - *One factor for all colours* in the smaller of the two keeps the hue of a coloured lamp; the smaller colour by colour would pull it
    to the probe's (`a_coloured_lamp_keeps_its_hue_and_the_probe_its_own`). It also keeps the sum of the smaller ones under M in every colour, so step 3 closes to M
    exactly.
  - *Open: the sun in the probes.* How strong the sun was in the pictures is not known for the Radar Station (Vector's: 0.76 to 1.13 of the live
    one), and `diffuse_multiplier` is taste. Were the traced light 1.7 times as strong, the darkest tenth outside on Vector would go from
    0.60 to 0.36, inside from 0.72 to 0.70, and no place would be under 0.05. So the shade outside may be too light, never too dark.
- **M and T** are of the points an eye sees, one to half a square metre, and apart by the six ways a surface can face: a probe gives a floor
  another light than a ceiling, and so does the traced light. A probe nothing was counted of stays as it is.
  `alone` holds the traced light and the ambient lights that add over all of the ambient light the game draws there, no probe.
- The bake prints how much the game's light is changed at the middle point and at the ends, and the places where it is changed most.
- **False lines.** A probe's light can end on a line, and a coarse texel is 20 cm wide: read half way between four texels, a factor over a
  sharp edge is off. It shows as a bright line beside a dark one along the border, at the game's own hard edge.
  - *How many* (18 views of the pictures, at the worst place between texels). The Radar Station: 0.01 % of the pixels off by over a tenth. Before its ball
    probes were drawn with their soft edge (above) it was 1.56 %, 7.5 % in `window`. Vector: 0.17 %, at the edges of box probes that
    stand in a wall or a door frame.
  - *Vector's finished file* has less: against the light traced at the pixel itself, 8 to 11 % of the pixels where the game's light steps over 1.5 times
    (0.36 % of all) are off by over a quarter, and 3 to 4 % where it hardly steps, by the texel's width alone. So about 0.02 % of the pixels are the lines'. A texel
    with no surface at its place takes its neighbours' value (`fill`), which the paper count leaves out: at the 1,076 pixels it marks it has 1.30 in the
    middle, the file 0.93. Of today's rule none are found on Vector in the same way (3 to 5 % where the light steps hard, 4 % where it hardly does),
    and at most 0.02 % on the Radar.
  - **Decided 2026-12-24, not to be built: no say for a texel behind a wall.** What is left is a floor or a wall that goes on behind another
    wall: its texel there holds the next room's light. (At the foot of a wall it is another matter, and worse: the next step above.) The mend would be a few rays a coarse texel at the bake: one that a wall cuts off from its
    neighbours takes their value, at no cost in the game. Its limit: under a wall of less than two texels (40 cm) both rooms read the same
    texel, and it cannot help. It is not worth 0.02 %.
- **Next, if the lines show (not built): the light itself, in place of the game's.** The coarse page holds that light
  and not its ratio to the game's, and nothing is multiplied over an edge.
  - *The pass.* One full-screen draw at the end of the ambient stage, after the shade is multiplied in (renderer-026g.md 5, after
    step 6) and before the lamps: at a pixel with a record it writes the stored light of the side seen times its share, and that of the other side
    times its share and the translucency, over what `accum_diffuse` has (blend ONE, SRC_ALPHA; elsewhere black and alpha 1).
    The two targets of the resolve hold those six numbers as they are. The page's format, the file and the video memory stay.
    Reflections (`accum_specular`) stay the game's.
  - *What it takes away.* The game reads its ambient light by the pixel's own normal, a texel has one normal: the relief of
    normal maps would be gone from the ambient light. How much that is: where players are, a pixel's normal 20 degrees off its
    face's changes the light at most 1.05 times at the middle point and 1.24 at nine tenths of them on Vector's day, 1.34 and 2.07 on the
    Radar Station's evening, where the probes are more one-sided.
  - *Where the relief can come from.* The blocked direction (BC5, there already) says from where light is closed off, not from where it comes:
    it costs nothing and gives relief only where something stands near. The direction most of the traced light comes from, by the same rays
    and so for no more tracing: a BC5 page more, 16.8 MB a coarse page, 34 MB on either map (Vector 227 MB, the Radar Station 266 of the
    268 the bound allows). Or the game's own: the stored light times its ambient light by the pixel's normal over the same by the
    surface's, which takes the probes' programs twice a pixel and keeps a (smaller) step at a probe's border.
  - *What else changes.* Tints and the height's factor are in the stored light, so an ambient box's edge of 10 cm becomes one of 20. A probe
    that the game exchanges when its lamp breaks (4 on the Radar Station's evening, none on Vector's day) no longer changes the still
    surfaces. Moving things and grass keep the game's light, and its jumps.
- **Lamps that break** are in the light, as in a new game, and stay in it: their part would need a page of its own.
- **The screen's targets** take 16 bytes a pixel, 59 MB at 2560 x 1440. R11G11B10F for the seen side's light (4), RGBA8 for the
  other side's over it (4) and R8G8 for the two shares (2) would be 37 MB, with a target always bound (0 is black there).
