# The light of a room: its probe's box, and the colour its probe keeps

The owner, 2026-12-24, on Vostok Radar Station (v0.11), evening (`v011w_level_03_evn/evening_4`): "the room is lit
wrongly", "the furthest wall is just somehow bright" (the locker room, eye -41.57 1.996 -66.03), "purple bricks" (the
hall beside it, eye -33.29 1.998 -75.12). Two faults of the environment probes, both in 0.11e's own files: its project
has the same boxes, and its cubes the same few steps. Nothing here is played yet.

## A box that ends before its wall

A room's light is its probe's, inside the probe's box (`map-probes.md`, `baked-light.md`). The box has a soft edge inside
its sides (`probe_side_width`, one width for all six). A wall that stands in the edge, or behind it, takes the rest of
its light from the probe below, and that is mostly the outdoor one.

- The locker room is `environment_probe(3)`: x -52.453 to -39.797, edge 0.5. Its far wall stands at x -52.31, 14 cm from
  the side, so 81 % of its light is the outdoor probe's: luminance 0.229 against 0.028 on the walls beside it, 8 times.
- On the other side the box reaches through the wall into the hall. The hall's bricks (x -40.14) have 77 % of their light
  from the locker room's probe, not from the hall's own, `environment_probe(6)`.

What of a probe can be changed for that: `position` and `scale` (the box), `probe_side_width`, `radius` (only the order
the probes are drawn in). `clip_by_normal` is not read by 0.26g (the exe has no such string). `smart_attenuation` belongs
to 0.26g's own probe programs; a v0.11 weather is drawn by 0.11e's, which have none.

### Finding them

`room-walls` (`crates/ao-bake/src/bin`) sends rays from the middle of each box straight to its six faces, one every
0.2 m, and compares the light of the surface each meets with what the room's probe would give it. A light is wrong when
it is 1.25 times the room's or more, or the room's 1.25 times it. Over every project of the game (2026-12-24): 472 rooms
on 21 versions of maps have 1 m² or more of it, 308 have over 10 m² that is too bright.

### Moving them

`room-boxes` (the same folder) works on the surfaces about each box:

- Whose a surface is: 48 looks from it, up to 10 m. The room is the box that gives those places half of their light or
  more, or where none does, the box with the most. Two rooms that see it alike (a door) may both light it. A surface
  that sees open sky, or a space that no box is for, should have the outdoor light or what it has now. What lies inside
  of a wall counts for nothing.
- What light it should have: that room's probe alone, as it is stored. No brightness is chosen here.
- The six sides and the edge go where the least is wrong. A side ends in the middle of the wall's thickness; the edge is
  the widest that is as good as the best, down to 0.2 m. In an open door it is a step on the floor, so it is kept wide.
- The boxes are moved from the last drawn down, for a box counts only where those over it leave it a share.
- A move is made when it mends 5 m2 or more and spoils at most a twentieth of what it mends, with every other move made.
  All others stay as they were: there one box cannot follow the walls, and the walls do not say where it should end.

A probe with `smart_attenuation` (nearly all of London's) has another edge and is not moved.

`scripts/room-light/boxes.tsv` is its output for one project of each set of boxes; `make_edits.py` writes
`content-edit/room-boxes-1.json` from it for every weather and mode that has the same box. A broken lamp's stand-in
(`_lamp_off`) gets its probe's new box, 1 cm higher as before: the game shows the probe while the lamp is whole and the
stand-in while it is broken, and the lamp table finds both by their places, so those move too.

### What it gives

81 of the 475 boxes it looked at move (26 sets of boxes, one weather of each); the wrong light about those goes from
19,436 to 2,230 m2 (the table's `wrong m2`). `room-walls` was run again over the moved maps with the edits and the new
cubes laid over the game's files, 84 projects that stand for all their weathers and modes: two rooms were worse in one weather
(`environment_probe(8)` of level_01, `global(13)` of level_03) and were taken out again (their verdict in the table).

Vostok Radar Station (v0.11), mean of the probe light over each face, luminance, without lamps and sun:

| | evening | day | rain |
|---|---|---|---|
| locker room, far wall | 0.227 -> 0.043 | 0.219 -> 0.089 | 0.086 -> 0.032 |
| locker room, -z side wall | 0.028 -> 0.031 | 0.056 -> 0.059 | 0.025 -> 0.021 |
| locker room, +z side wall | 0.036 -> 0.032 | 0.222 -> 0.206 | 0.042 -> 0.038 |
| locker room, wall to the hall | 0.044 -> 0.044 | 0.114 -> 0.122 | 0.032 -> 0.032 |
| locker room, floor | 0.072 -> 0.068 | 0.154 -> 0.137 | 0.047 -> 0.043 |
| locker room, ceiling | 0.049 -> 0.052 | 0.069 -> 0.097 | 0.027 -> 0.035 |
| the hall's bricks | 0.048 -> 0.059 | 0.098 -> 0.089 | 0.038 -> 0.038 |

The table is with the moved boxes and the new cubes. The evening's bricks: r g b 0.050 0.045 0.067 -> 0.066 0.057 0.053. The
screenshot's 27 28 49 becomes 34 33 42 by 0.11e's own curve and grading table, and 37 34 48 with the boxes alone (computed,
not drawn).

Left as they are, the worst first (m2 wrong; the table has all): London's `gerkin_cylinder` (44,854 on v0.42, 42,206 on
v0.32), `gerkin_cylinder_top` (25,822 and 23,031) and `bkg_building_box_all_floor_low_32` (3,613 and 3,388), level_02
`outdoor_1` 2,529, Chemical Plant (v0.21) `environment_probe(1)` 2,400, Chemical Plant (v0.11) `environment_probe(5)` 1,316 and
`(6)` 1,250, School (v0.21) `school` 1,293, level_04 `environment_probe(15)` 1,205. There the best box spoils more than a
twentieth of what it mends.

With the new cubes alone three unmoved boxes of the Radar Station read worse (`(14)` and `(17)` in the evening, `(20)` in
rain): their own light was stored wrong before, and the fault of their boxes is measured against it.

## The few steps of a dark room's cube

A probe's picture is stored as c / a in DXT5, with 31, 63 and 31 steps of c. The light goes by its power (2 on 0.26g's
weathers, 2.2 on v0.11's), times `diffuse_multiplier`. The locker room's cube holds values of 2 to 5 of 31 and a multiplier
of 9.3: one step is a third of the light, and red, green and blue are rounded each by itself. That is a hue by chance.

Which file the light is read from:

- 0.26g's weathers: `<texture>_diffuse.dds`. It is `fill_environment_probe_face_diffuse.ps` over the sharp cube's first
  level. On 39 pairs of Vector Laboratory (level_07) that program's rule gives the stored cube back: the ratio is 1.02 in
  the median, 0.99 to 1.05 over all, and one texel is off by 4 %.
- The v0.11 weathers (`srp_renderer_v011w`, `inscatter_distance`: Vostok Radar Station and Chemical Plant v0.11): the
  sharp cube, `<texture>.dds`, at its coarsest level, by eight looks (`shaders/v011w/environment_probe.h`). `_diffuse.dds`
  is not read there. Each level is the mean of two by two texels of the one before, as stored: in all 148 cubes the ratio
  is 0.999 to 1.002 in the mean of each group.

The alpha has 256 steps, and a colour some steps higher over an alpha below 1 is the same light, said finely. That is
how the game reads these files, in the compiled programs players have (`resources.db`), by their disassembly:

- `environment_probe_box_v011w.ps`, instructions 94 to 98: `sample_l r8 ... t4`, `div r6.xyw, r8.xyxz, r8.wwww`, then the
  power 2.2; 143 to 153 the same for reflections.
- `environment_probe_lighting.ps`, all 32 permutations: each look into a cube is squared and divided by the alpha squared.
- `forward_probe_lighting.ps`, 88 to 92 (light) and 100 to 110 (reflections), and `offscreen_particle_lighting.ps`, 167 to
  169: `mul r, r, r`, `div ... wwww`, times 0.25.
- `fill_environment_probe_face_diffuse.ps`, 45 to 47, which made the stored cubes.

The game's own files rely on it: 552 of its 3,943 `_diffuse.dds` in use have an alpha below 1, down to 0.478. So a cube is made again by its own rule into the same file, with the same size and the same
multiplier; nothing that shares it (a broken lamp's stand-in, another mode, the lobby) needs an edit.
`scripts/room-light/make_pack.py` does it (pack `probe-cubes`):

- 120 sharp cubes of the v0.11 weathers: the coarsest level, 96 bytes of a file. The light was off by 10 % in the median
  and 27 % at worst over all directions; after it 3 % and 10 %.
- 41 `_diffuse.dds` whose brightest value has fewer than 8 of 31 steps: 9 % and 24 %, after it 1 % and 8 %. The others
  are right within 4 to 6 %, which is what the block compression costs.

A `_diffuse.dds` that is not of its sharp cube (the 0.69 shooting range's, the bunker lobby's, those of the retired
v0.11-skhid Radar Station) is left as it is. So are 28 sharp cubes with an alpha below 1 already: they hold a sky, light
over 1, and their files do not tell whether a level is the mean of c / a or of c and a apart.

## What was not touched

- The evening's colour grading (`ported/v011w/color_grading/evn`) turns a dark grey blue: that is 0.11e's look, and the
  owner's to decide.
- 0.11e's dark desaturation (`dark_desaturation_limit`) does nothing to the bricks: they are too bright for it.
- The shade bakes (`ao-bake`) read no probe, so they stay right. `ao-bake --light` does read the boxes: a map whose boxes
  move needs that one made again.
