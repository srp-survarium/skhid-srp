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

`room-boxes` finds each surface's room by sight (the box whose inside sees it, and no other does) and moves a box's six
sides and its edge to where the least is wrong. A change to any surface that is not the room's counts against the move.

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

The alpha has 256 steps and is 1 in nearly every file. A colour a step or two higher over an alpha below 1 is the same
light, said finely. So a cube is made again by its own rule into the same file, with the same size and the same
multiplier; nothing that shares it (a broken lamp's stand-in, another mode, the lobby) needs an edit.
`scripts/room-light/make_pack.py` does it (pack `probe-cubes`):

- the sharp cubes of the v0.11 weathers: the coarsest level, 96 bytes of a file. The light was off by 9 % in the median
  and 44 % at worst over all directions; after it 3 % and 10 %.
- a `_diffuse.dds` whose brightest value has fewer than 8 of 31 steps. The others are right within 4 to 6 %, which is
  what the block compression costs.

A `_diffuse.dds` that is not of its sharp cube (the 0.69 shooting range's, the bunker lobby's, those of the retired
v0.11-skhid Radar Station) is left as it is.

## What was not touched

- The evening's colour grading (`ported/v011w/color_grading/evn`) turns a dark grey blue: that is 0.11e's look, and the
  owner's to decide.
- 0.11e's dark desaturation (`dark_desaturation_limit`) does nothing to the bricks: they are too bright for it.
- The shade bakes (`ao-bake`) read no probe, so they stay right. `ao-bake --light` does read the boxes: a map whose boxes
  move needs that one made again.
