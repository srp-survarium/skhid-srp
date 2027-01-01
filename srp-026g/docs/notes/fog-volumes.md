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
vertex program (a box, its far sides, so the eye may be inside).

The fog is kept by depth (`fog_volume.h`). The view is cut into cells of 16 pixels a side and, along the depth,
into 64 slices: the first ends 0.3 m before the eye, each next one 1.1 times as far (the 63rd at 110 m), the last
has all that is behind. The slices lie in one picture, a cell a pixel: the 32 near ones (to 5.8 m) one below the
other, the far ones beside them (320 x 2880 at 2560 x 1440). It is made once a frame of the render, the near
slices and then the far ones, and of each only what the volumes' boxes are in: the cells across the screen they
lie between and the slices of their depths (`Region`). The third pass reads no other.

1. `fog_volume.ps`, over a box around the eye: the fog of each cell's part of each slice by itself, its light and
   what it lets through. It is read at three places one behind the other, the sun six times for each: eighteen
   reads at places of their own, which fill a part of the screen two cells wide evenly. A cell's part of a
   slice that no box is in is nothing. Nor is a far slice behind near ones that let nothing through: it comes
   evenly as they let 8 to 16 % through, so where it begins is no edge.
2. `fog_volume_sum.ps`, three draws between that picture and a second one: each lays before a slice the three of
   its part that lie 1, 2, 3 times 1, 4, 16 slices before it, as the draw before left them, so after the last a
   slice has the fog from the eye to its far end. The first of the far slices has the near ones' sum in it.
3. `fog_volume_apply.ps` over `$user$generic0`, over the volumes' box: a pixel reads the two slices its own depth
   lies between, each as the four cells around it, and takes the fog up to its depth (within a slice the fog is
   taken to be even). Where a pane (glass-layer.md) or a grenade's cloud cuts its ray it takes the fog between
   the cut and its depth, or up to the cut, from the same slices.

So a blade of grass in the fog and the wall behind it take their fog from the same sum, each at its own depth,
and no pixel asks whose fog it may take. Until 2027-01-01 the fog was walked once a pixel of half the screen's
size, up to that pixel's own surface, and a pixel took the fog of the half-size pixels around it where their
depths let it; where they did not (every blade of grass, every twig and wire, every edge near the eye) it walked
its own ray once or took a part of a neighbour's. Played with it, with TAA and without: grass in sunlit fog was
outlines and specks that crawled as the eye moved, the border of sun and shade by a wagon was steps, and the
whole fog had a grid.

In the glass layer's run a viewport as large as a halving of the scene's is kept to the part of the screen the
panes are in (`confine`, glass_layer.rs). The slices' picture is as large as one, so its draws set their own
rectangle (`Drawing::picture`): kept to the panes' part it was black wherever a pane was in view.

At a place (`fog_volume.ps`): the swirls (`textures/engine/fog_volume_shape`, a 64 x 64 x 64 volume of two noise
fields that repeats, one bilinear read for all eight corners, the way between two voxels a smooth step), which
take the fog apart where it thins out, the small ones only where the places along a ray are closer to each other
than a small swirl is wide (the larger of them whole within 4 m of the eye and their mean from 8 m on, the finest
within 2.3 m and from 4.6 m on: places farther apart read a noise of them); the sun, by the nearest cascade that
has the place; what
of the light the fog has let come that far, by the depth in it and one more read toward the sun, or upward in
the shade; the probe's light, the mean of its four sides (`t_probe_cubemap_diffuse`). It is brighter toward the
sun, and thinner in the two metres before the eye. What a pixel's fog lets through is nothing below 8 %.

The sun's reads of a cell's part of a slice are spread over two cells because a pixel mixes the cells around it:
a shadow's edge evened out over less showed as notches a cell apart along it, and over two cells with each
place's reads around that place (not all of them spread evenly) as beads along a thin shadow. The slices are thin
near the eye (twenty in the first two metres) for the same reads: with the first slice a metre deep, the shadows
of the grass around the eye lay across the fog as dark streaks.

The probe is the smallest that has the middle of all the volume can reach. The lit particles' own choice
(0x1964F6..0x1965BB) is another: `calc_attenuation` (0x1C3150) puts a point through a box probe's world matrix
in place of its inverse, so on a map with box probes a particle gets the first box of the list, wherever it is,
and boxes of one radius are listed by a hash of their addresses. On this map those have multipliers from 1 to
11.4: the cards' shade changed from one start of the game to the next.

No history and no noise of time: nothing ghosts, and the same view is the same picture.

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
lies until its last card is gone, and while one is in view the third pass draws twice, each ray cut at the
middle of the nearest cloud on it (10 m around, 6 m high: `smoke_pattern.rs`; `fog_side`): what is behind after
slot 19 (`glass_layer.stage_done`), over the clouds' boxes, so that the smoke is drawn over it, the rest at slot
21. Both read the frame's one sum of slices. Other particles are not split.

`shaders/fog_volume_pack.py` builds the programs and the swirls.

## Chemical Plant v0.11

`content-edit/chemical-v011-fog-volume-1.json`: in the 12 projects the 25 `fog_zone`s of
`logic/fill/track_anomaly/stage_01..25` lose their `idle_particle` and `effect_zones` (the cards), and the
table's one volume grows by them. Extinction 1.2 a metre, whole up to y 3.7 (the ground is at 2.2) and gone at 7.4.
`shade` is set for each weather, to the colour the cards had there: their light came from another probe than
the one the fog stands in (above).

How much of a vending machine's fine structure comes through, against no fog at all, by where it stands (a
standing eye at y 3.9, a crouching one at 3.3; the mean of four moments; measured on 2026-12-31, when the fog was
walked at half the screen's size, and not again: the fog itself is the same):

| | 3 m | 5 m | 8 m | 12 m | 20 m |
| --- | ---: | ---: | ---: | ---: | ---: |
| standing, cards | 6.5 % | 1.4 % | 1.1 % | 0.2 % | 1.1 % |
| standing, volume | 0.8 % | 0.2 % | 0.7 % | 0 | 1.1 % |
| crouching, cards | 11 % | 4.7 % | 0 | 0.1 % | 0 |
| crouching, volume | 1.8 % | 0.1 % | 0.2 % | 0 | 0 |

From the walkway and from a hopper's roof the volume let through as much as the cards or less (measured the same
day). At the lowest settings it is the same: no setting reaches these passes.

### What it costs

GPU time by timestamp queries at 2560x1440 on an RTX 3060 Ti, every stage grown, at the highest settings with
TAA, ambient occlusion and motion blur (those of the play of 2027-01-01). One run each; two runs of one build
differ by up to 0.07 ms in a view. Without anti-aliasing the passes cost the same (0.34 to 0.59 ms in these
views, walked at half size 0.53 to 0.72). The cards took 4.4 to 12.2 ms in the first six views (without
anti-aliasing, 2026-12-31).

| view | walked at half size, ms | by depth, ms |
| --- | ---: | ---: |
| along the tracks from the moss (a pane in view) | 0.69 | 0.48 |
| from the walkway | 0.58 | 0.33 |
| inside the fog | 0.64 | 0.47 |
| standing on the tracks | 0.60 | 0.48 |
| between a wagon and the wall | 0.76 | 0.57 |
| from above | 0.59 | 0.35 |
| grass in sunlit fog and in its shade, seven views | 0.49 to 0.70 | 0.46 to 0.53 |

Of it the first pass is 0.18 to 0.39 ms, the sum's six draws 0.07 to 0.08 and the third pass 0.07 to 0.11.

The whole frame, in runs without the queries: a test build (not in the tree) whose volume is there for six
seconds and gone for six, all through one run, so that both are measured under the same load of the machine.
Grown, in two views inside the fog: 0.3 ms a frame (99 fps without, 96 with; the median of twelve pairs, which
go from -0.5 to +1.1 ms with the machine's load). While it grows, from the first stage on, with a build whose
first pass was 0.1 ms dearer: 0.45 ms (103 and 98 fps). The build walked at half size, the same way: 0.6 ms grown
(94 and 87 fps), and nothing to tell from the machine's own ups and downs while it grows. In the second the first
stage comes one frame is long in both (70 to 145 ms): the first draw with the fog's programs and targets.

With a grenade's cloud in view (a match's replay, one run): 0.19 to 0.58 ms in six views, walked at half size
0.34 to 1.11; the second side of the clouds costs the third pass alone.

What is made follows the boxes, not the fog in them. A map without the table draws nothing and keeps no
target; so does a map whose volumes have no stage on yet, and a view that has no box in it (all of a box's
corners beyond one side of the view). Otherwise the slices are made for the cells across the screen the boxes lie
between and for the slices of their depths, and the third pass is drawn over the boxes' far sides, so over all the
screen while the eye is in a box.

| | walked at half size, ms | by depth, ms |
| --- | ---: | ---: |
| the eye 2.5 m before the box, looking away | 0 (no draw) | 0 (no draw) |
| the fog in a corner of the screen, from outside (two views) | 0.06, 0.08 | 0.15, 0.09 |
| the box 7 m before the eye, all of it behind a wall | 0.21 | 0.20 |
| the eye in the box, 0.5 m from its side, looking out of it | 0.32 | 0.15 |

Behind a wall the slices are made all the same: they do not know the scene's depth (a cell's farthest depth would
have to be found first, a pass over the screen of its own). In the first corner view most of what the boxes
cover of the screen is behind houses.

## Known

- Local lamps do not light the fog.
- All volumes of a frame have the light of the first one's probe.
- An unlit particle in the fog is whole or hidden, a lit one before the fog has the fog over it (above).
- A cell is 16 pixels: the border of sun and shade in the fog is soft over about two cells, and a shadow
  thinner than a cell is a soft band, a little uneven along its length.
- From 8 m on the fog has its large swirls alone: seen from above or from far, its rim is rounder than it is
  near the eye.
- In the second a map's first stage comes, one frame takes 70 to 145 ms: the first draw with the fog's programs
  and targets.
