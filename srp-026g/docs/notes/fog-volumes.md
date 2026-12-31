# Fog volumes (exe patch 590)

Heavy fog and smoke drawn once a screen pixel instead of as particles. Made for the fog that grows
along the tracks of Chemical Plant v0.11: 100 emitters, 10,000 lit smoke cards, 4 to 12 ms of GPU a
frame and most of the render thread's time.

Status, 2026-12-31: draws in the game (headless, a replay on Chemical Plant v0.11, day, every stage on).
Not played. Evening, rain, glass in front of the fog and the growth in real time are not looked at yet.

## Where they are

A table `srp_fog_volumes` at a project's root, a volume a key:

| Key | |
| --- | --- |
| `extinction` | the part of the light the fog takes, a metre, where it is whole |
| `whole_to` | the height it is whole up to; from there it thins out to its box's top |
| `edge` | the metres it thins out over at the box's sides |
| `sun`, `shade` | what it scatters of the sun's light, and its light in the shade |
| `swirl`, `drift` | the metres its swirls repeat after, and how fast they move (m/s) |
| `box` | `low` and `high`, two corners: a volume that is always there |
| `stages`, `seconds` | in place of `box`: a list of `zone` (a damage zone's full name), `low`, `high` |

A volume has a box or stages, one of the two; at most 8 volumes a project and 32 stages a volume. The
table is parsed once, at the project's insertion (`fog_volumes.rs`, `Volume::parse`); one that is wrong
stops the game there.

**Growth.** A volume with stages reaches as far as its zones are on: `generic_anomaly_core` puts a stage's
zone into the world when the stage's state begins (`damage_zone` +124h), so the anomaly alone says when.
The next stage's part comes in `seconds`: the first thickens in its box, each later one moves the box on
to its own. A jump of more than one stage, a stage gone, or a map just met is a late join or a seek:
there at once. No time is kept beside the zones'. Read on the game's thread at `game.frame_end`, handed
to the render thread under a lock. Presentation only.

## How they are drawn

`stage_volume_fog::execute` (slot 21, 0x1AEB50), before its own tests: `r_enabled_volume_fog_stage` does
not take these away. `effect_exponential_volume_fog` compiles two more techniques with the engine's own
vertex program (a box, its far sides, so the eye may be inside):

1. `fog_volume.ps` into two targets of half the size: the fog's light and what it lets through, and the
   depths its ray ends at. A half-size pixel takes the nearest of its four depths, the next one the
   farthest.
2. `fog_volume_apply.ps` over `$user$generic0`: the four half-size pixels around, those that are right for this
   pixel (the fog between their ends would not show). Where there is none, or a pane splits the ray
   (glass-layer.md), the pixel walks its own ray.

One draw each for all volumes in view, over the box around them. The ray (`fog_volume.h`) is clipped to
the boxes and walked in steps from 0.35 m that grow by a fifth, at most 20, and ends where 3 % is let
through. At a step: the swirls (`textures/engine/fog_volume_shape`, a 64 x 64 x 64 volume of two noise
fields that repeats, one bilinear read for all eight corners), which take the fog apart where it thins
out; the sun by two reads of its cascades; what of it the fog has let come that far, by the depth in it
and one more read toward the sun; the light in the shade. It is brighter toward the sun, and thinner in
the 8 m before the eye.

No history and no noise of time: nothing ghosts. The first step's length differs between four neighbours,
which the second pass mixes.

`shaders/fog_volume_pack.py` builds the programs and the swirls.

## Known

- Particles are drawn before slot 21 (as for the engine's own fog boxes): fog behind a grenade's smoke is
  laid over it.
- The fog's light in the shade is the table's, not the map's probes'.
- Local lamps do not light it.
