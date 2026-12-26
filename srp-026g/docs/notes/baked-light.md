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
subtracted, for its level is a matter of taste. How the probes' light is spread anew by the traced light: baked-ao.md, "Joined to the probes".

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
