# The insides of the tyres (pack tyres-inside)

The owner (2026-12-27), at the pile of tyres in Rudnya's yard: the inside of a tyre is black. With the paint mended the same
day: the insides are modelled badly.

## What was there

- **The paint was black.** The insides take their colour from one upright strip of `textures/props/covers/tyres.dds`
  (x 502 to 566, y 143 to 512 of 1024), painted 22 of 255; the outsides are about 70. That gives back 0.5 % of the light where
  the outside gives 6 %, a twelfth. The strip's gloss is 0 and its normal map flat. Of the 3365 materials placed on the maps
  (Team Deathmatch, day) two name the texture, both the tyres'; the strip colours the tyres' insides and the barrels of the
  big tyres' wheel rims, nothing else. PROVEN.
- **The shade is the lesser part.** The baked share of the ambient light inside the tyres at the yard's camera is 0.39 on
  average, outside 0.84: a half. That is right for a hole, and stays.
- **The shape was two cones.** Each open tyre is a closed body; its inside went straight from the holes to the middle of the
  tread, and the holes have 13, 18 or 22 corners. PROVEN.
- **Four tyres in all.** The nine models `props/cover/tyres_*` are made of exact copies (moved, turned, some scaled) of the
  single ones, and their `ported/v021d` copies have the same meshes to the byte: `s1` (216 triangles), `s2` (338), `b2` (312),
  and `b1`, a tyre on a wheel rim, which has a barrel where the others are open. PROVEN.

## The fix: `scripts/tyres-inside/make_pack.py`

- **The texture.** The strip's black pixels get the plain rubber beside the big tyre's tread, of the same texture (73 of 255,
  6.6 % of the light), turned upright. The bead's edge beside the strip stays. DXT1 and the mips as before; only blocks with
  painted pixels are encoded again.
- **The meshes** (`inside.py`, version 2), in the most detailed level of the open tyres:
  - a hole has twice its corners. The new ones lie on the circle through the old ones and on the sidewall's own triangles, so
    the outside is where it was;
  - from the hole's edge a turned shape: the bead, its underside, the hollow behind the sidewall (11 mm of rubber and more)
    and behind the tread. Smooth normals. The texture goes round the tyre there and back, so there is no seam;
  - about twice the triangles: `s1` 216 to 540, `s2` 338 to 572, `b2` 312 to 708, the largest pile (`cover_e`) 4140 to 8424.
- **As they were:** the places and sizes, the tyres on rims, the lesser level of detail, the collision
  (`collision/exported_primitives`). `hq_collision`, a copy of the old mesh, is not the game's (`stalker-maps.md`).

Where: Rudnya, School, Chemical Plant, Tarakanovsky Fort, Mamayev Kurgan and Cologne, and the 0.21 versions of the first
five.

**The bakes.** Those maps are to be baked with the pack in place. The game takes a model with another count of triangles for
another model than the baked one and draws it with no shade, and says so in red in the console; `ao-bake --check` names it.

Not touched: the 0.11 maps' tyres (`ported/v011e`) are other models, open shells drawn from both sides, with one paint inside
and outside.
