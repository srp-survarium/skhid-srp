# Fog volumes (exe patch 590)

Heavy fog and smoke drawn once a screen pixel instead of as particles. Made for the fog that grows
along the tracks of Chemical Plant v0.11: 100 emitters, 10,000 lit smoke cards, 4 to 12 ms of GPU a
frame and most of the render thread's time.

Status, 2027-01-01: draws in the game, headless, on Chemical Plant v0.11 (day, evening, rain; every stage on,
the stages at their own times, a replay that starts at 203 s, and a local match against the server's bots with
their smoke grenades, live and as its replay). Not played by a person, not run on Windows.

## Where they are

A table `srp_fog_volumes` at a project's root, a volume a key:

| Key | |
| --- | --- |
| `extinction` | the part of the light the fog takes, a metre, where it is whole |
| `whole_to` | the height it is whole up to; from there it thins out to its box's top |
| `edge` | the metres it thins out over at the box's sides |
| `sun`, `shade` | what it scatters of the sun's light, and of the light of the probe it stands in |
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
not take these away. `effect_exponential_volume_fog` compiles three more techniques with the engine's own
vertex program (a box, its far sides, so the eye may be inside). One draw each for all volumes in view, over
the box around them:

1. `fog_volume.ps` into two targets of half the size: the fog's light and what it lets through, and the
   depths its ray ends at. A half-size pixel takes the nearest of its four depths, the next one the
   farthest. The sixty-four pixels of an 8 x 8 begin their walk at sixty-four places of a first step, the four
   of a 2 x 2 next to each other in it: pixels the GPU draws together walk alike (with those four far apart the
   pass took a tenth to a third longer). A ray that is in no box (it ends before them, or passes them by) is kept
   as one that ends at the eye: it is right for no pixel, and the next two passes leave it out.
2. `fog_volume_smooth.ps`, half size, drawn twice: the mean of eight in a row, then of eight such in a column,
   of the ones that are right for the pixel: the fog between their two ends would not show. A pixel with fewer
   than two of them in its row or its column (a wire's) is marked and not used: one walk's fog differs from the
   next one's with the place it began at. Where none of the eight met any fog the mean is none, and their depths
   are not read.
3. `fog_volume_apply.ps` over `$user$generic0`: the four half-size pixels around, by the same rule: read as one
   where all four are right, else those of them that are. Where none is right and the pixel's ray ends in fog
   that one of the four went on through (a wire before a wall), it takes that one's fog up to its own end, the
   fog taken to thicken evenly from where the ray enters the boxes to where the other's ends. Where there is none
   of those either (a gap between near things), and where a pane (glass-layer.md) splits the ray, the pixel
   walks its own. One whose ray ends before the boxes has no fog and is left as it is.

What a ray lets through is kept as nothing below 8 % (below), so "right" counts a ray that ended in thick fog
as one that let 8 % through: a wire a metre into the fog is not given the fog of the wall behind it. (It was,
and a wire showed as a row of dots: the pixels that walked their own ray.)

The ray (`fog_volume.h`) is clipped to the boxes and walked in steps from 0.7 m that grow by a half, and ends
where 8 % is let through. At a step: the swirls (`textures/engine/fog_volume_shape`, a 64 x 64 x 64 volume of
two noise fields that repeats, one bilinear read for all eight corners), which take the fog apart where it thins
out, the small ones going as less shows (a switch there drew blocks); the sun by one or two reads of the nearest
cascade that has the step's middle, half a step apart, at sixty-four places of their halves for the sixty-four
neighbours (at the same two places of a step, a shaft of sun narrower than a later step fell between the reads
of all of them or of none: bands); what of the light the fog has let come that far, by the depth in it and one
more read toward the sun, or upward in the shade; the probe's light, the mean of its four sides
(`t_probe_cubemap_diffuse`). It is brighter toward the sun, and thinner in the two metres before the eye.

The probe is the smallest that has the middle of all the volume can reach. The lit particles' own choice
(0x1964F6..0x1965BB) is another: `calc_attenuation` (0x1C3150) puts a point through a box probe's world matrix
in place of its inverse, so on a map with box probes a particle gets the first box of the list, wherever it is,
and boxes of one radius are listed by a hash of their addresses. On this map those have multipliers from 1 to
11.4: the cards' shade changed from one start of the game to the next.

A walk reads the sun at a few places of its ray, so a shadow's edge near the eye is sharp in each walk and lies
elsewhere in the next one: the mean of the neighbours has as many steps across that edge as there are neighbours.
With sixteen of them in a 4 x 4 the edge of a shaft of sun was a stair of blocks 8 to 16 pixels of the screen; with
sixty-four it is a slope. (Reading a disc of the sun's map in place of one point of it changed nothing: the
stairs are not the map's texels.)

No history and no noise of time: nothing ghosts.

**Particles before the fog.** Slot 21 comes after the particles (slot 20), so the fog lies over every particle
on its rays, also over a muzzle flash or sparks before it (seen: a fire above the fog was all but gone). The
particle stage draws its unlit emitters as two lists around the lit ones' resolve (`stage_particles::execute`
0x14C220). At its partition (`particles.partitioned`, after patch 429) the unlit emitters that are before the
fog leave the two lists and are drawn after the fog, by the stage's own draw (`render_particle_entries`
0x14BFD0; `fog_volumes.rs` `on_partition`, `particle_draw.rs`). An emitter is before the fog while the fog
between the eye and the middle of its box lets more than half through (the walk without its swirls). One that
a lit emitter before the fog is nearer than stays in its list: lit particles (a grenade's smoke) are resolved
in one piece inside the stage, and a flash behind smoke must stay under the smoke.

So an unlit particle is whole or under all the fog of its ray, nothing between: one in the fog's first half
metre or so shows whole, a deeper one not at all (as before). Lit particles before the fog (dust, steam) still
have the fog over them, but for a grenade's smoke:

**Smoke grenades.** Slot 21 comes after the particles (slot 20), so fog behind a grenade's smoke would be laid
over the smoke. Seen in the game: dark holes in the cloud where the fog is behind it, and whoever stands between
the two shows as a bright shape in them, through smoke that hides them. So `smoke_card.rs` keeps where each cloud
lies until its last card is gone, and while one is in view the three passes draw twice, each ray split at the
middle of the nearest cloud on it (10 m around, 6 m high: `smoke_pattern.rs`; `fog_side`): what is behind after
slot 19 (`glass_layer.stage_done`), so that the smoke is drawn over it, the rest at slot 21. Other particles are
not split. The side behind is drawn over the clouds' boxes alone: there is none of it on a ray that meets no
cloud. (The third pass alone drew twice at first, every pixel of a split ray walking its own: one walk a pixel,
not evened out, is a cut through the swirls, and the fog before the smoke ended in a hard curly shape.)

**Whose fog a pixel takes.** "Right" is asked of each half-size pixel's own two depths (where its ray ends, and
where its fog changes no more), never of two pixels' depths read as one. Seen in a match: twigs over fog with a
grenade's smoke behind it had bright rims, the smoke unfogged around each twig. Two causes. A ray that ends
before it enters the boxes (a twig over the fog) was kept as fog that changes no more from the eye on, which is
right for every pixel; it is right for none (step 1). And a twig's depths read as one with the
ground's behind thick fog are those of fog that ended before a surface, which again is right for every pixel,
so the twig's none went into the mean of the pixels around it.

`shaders/fog_volume_pack.py` builds the programs and the swirls.

## Chemical Plant v0.11

`content-edit/chemical-v011-fog-volume-1.json`: in the 12 projects the 25 `fog_zone`s of
`logic/fill/track_anomaly/stage_01..25` lose their `idle_particle` and `effect_zones` (the cards), and the
table's one volume grows by them. Extinction 1.2 a metre, whole up to y 3.7 (the ground is at 2.2) and gone at 7.4.
`shade` is set for each weather, to the colour the cards had there: their light came from another probe than
the one the fog stands in (above).

How much of a vending machine's fine structure comes through, against no fog at all, by where it stands (a
standing eye at y 3.9, a crouching one at 3.3; the mean of four moments):

| | 3 m | 5 m | 8 m | 12 m | 20 m |
| --- | ---: | ---: | ---: | ---: | ---: |
| standing, cards | 6.5 % | 1.4 % | 1.1 % | 0.2 % | 1.1 % |
| standing, volume | 0.8 % | 0.2 % | 0.7 % | 0 | 1.1 % |
| crouching, cards | 11 % | 4.7 % | 0 | 0.1 % | 0 |
| crouching, volume | 1.8 % | 0.1 % | 0.2 % | 0 | 0 |

From the walkway and from a hopper's roof the volume lets through as much as the cards or less. At the lowest
settings it is the same: no setting reaches these passes.

GPU at 2560x1440 on an RTX 3060 Ti: 0.56 to 0.73 ms in six views of the fog (the mean of two runs); the cards
took 4.4 to 12.2 ms. Of that, 0.08 to 0.12 ms is the evening out (two draws; one draw of a 4 x 4 took 0.04 to
0.06) and 0.15 to 0.22 ms the third pass. With a grenade's cloud in view (a match's replay, one run): 0.64 to
0.97 ms in five views, and 1.4 ms with the eye in the cloud and in the fog, where both sides cover the screen.

What is drawn follows the boxes, not the fog in them. A map without the table draws nothing and keeps no
target; so does a map whose volumes have no stage on yet, and a view that has no box in it (all of a box's
corners beyond one side of the view). Otherwise each pass is drawn over the box's far sides, so over all the
screen while the eye is in the box. Measured as above, the mean of two runs:

| | ms |
| --- | ---: |
| the eye 2.5 m before the box, looking away | 0 (no draw) |
| the fog in a corner of the screen, from outside | 0.06 |
| the box 7 m before the eye, all of it behind a wall | 0.20 |
| the eye in the box, 0.5 m from its side, looking out of it | 0.30 |

The last two are what the passes cost over a screen of pixels that have no fog: every half-size pixel reads
its four depths and finds its ray ends before the box (0.05 ms), the evening out finds none (0.02 to 0.04),
and the last pass reads its four half-size pixels (0.12). In the last one every ray crosses the half metre of
the box's rim, where the fog is nothing or a wisp, and is walked (0.14). Before the rays in no box were left
out these took 0.27 and 0.34 ms. To have them cost nothing the draws would have to know the scene's depth
before they run (a depth test for the last pass needs the effect's states; the half size has no depth), or, for
the rim, fog too thin to see would have to be no fog: a change of its look.

## Known

- Local lamps do not light the fog.
- All volumes of a frame have the light of the first one's probe.
- An unlit particle in the fog is whole or hidden, a lit one before the fog has the fog over it (above).
- The fog of a wire or a branch the half size missed is an estimate (step 3 above): in the thin rim of a box it
  can be a little too much.
