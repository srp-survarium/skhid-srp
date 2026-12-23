# The lights a bake reads from a map

`crates/ao-bake/src/lights.rs` reads every light of a project as 0.26g draws it, `probes.rs` its environment probes. The
formulas' places in the exe and the programs are in their comments; `map-lights --game <folder> [--project <project>]
[--each] [--at x,y,z,nx,ny,nz]` prints them.

**Units.** What a light program adds to the diffuse accumulator, linear. A surface sends back albedo times it: no program
divides by π.

**The order of a point's light.** Black (0x13C777), on 0.11e's weathers their skylight; the probes, widest `radius` first,
each mixed over the rest by its alpha; the ambient lights that tint, then those that add; the height's factor and the shade;
the lamps; the sun in the composition. On 0.11e's weathers the sun and the rest are added as square roots (`Sum`).

**Checked.** The sm_4 code of the mounted programs, run step by step on the processor with the constants the exe sends, against
the module (2026-12-23): the ambient sum at 400 points of Vector `level_07/day_4` and 400 of `v011w_level_03_evn/evening_4`,
half of them in a probe's edge, and the unshadowed lamps at 341 places in reach. No difference reaches 0.1 %.

**What the probes' cubes hold.**

- The game makes them of its own picture: `fill_environment_probe_face_mirror.ps` stores the frame, and
  `fill_environment_probe_face_diffuse.ps` adds that picture up over the half sphere, by the cosine.
- On Vector the picture is albedo times the lamps' and the sun's direct light in the game's units: a fit of the cubes to this
  module's light, traced with shadows, gives the lamps a factor of 0.66 to 0.90 and the sun 0.76 to 1.13; where neither
  shines, light of 0.2 to 0.46 is left. A room with a coloured lamp and no window keeps the lamp's colour in every weather.
- On 0.11e's Radar the rooms with a lamp are warm and the ones without bluish. The factor is not settled there: its editor's
  picture was cut off at white.
- The level is the authors': each probe has a `diffuse_multiplier` (0.15 to 2.5 on Vector, 0.3 to 27.8 on the Radar).

So bounced light laid over the probes would count the lamps and the sun twice, and what the cubes hold of them cannot be
subtracted, for its level is a matter of taste. It can be spread anew: the probes' light times the traced light at the point
over its mean on the surface the probe lights, the means mixed by the probes' shares (`AmbientAt::probes`). A room lit evenly
keeps its brightness.

**Not read, or not in it.**

- The directional occlusion the lamps' and the sun's programs add at quality 3 (it reads the screen).
- The light through leaves and grass from behind.
- Fresnel by the eye: 0.11e's sun and probes, 0.21d's lamps. The module gives what is seen straight on.
- The 0 to 0.1 m the game adds to a probe's and an ambient light's radius by its address in memory: which of two probes of one
  radius lies on top changes from game to game.
- The lights of particles, anomalies and glowing materials.
- 0.69d's probe tiers and its facing in an ambient light's power: such a project fails with the object's name.
