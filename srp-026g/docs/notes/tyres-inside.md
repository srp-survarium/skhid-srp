# The insides of the tyres: rubber, not black (pack tyres-inside)

The owner (2026-12-27), at the pile of tyres in Rudnya's yard: the inside of a tyre is black.

- **The mesh is whole.** Each tyre of `props/cover/tyres_*` (nine models, in their `ported/v021d` copies too) is a closed
  body with a real cavity: two rings of faces from the opening (0.22 to 0.31 m from the axis) to the middle of the tread
  (0.39 to 0.48 m), facing the hole, in both levels of detail. PROVEN (the meshes: no open edge).
- **The paint is black.** Those faces take their colour from one upright strip of `textures/props/covers/tyres.dds`
  (x 502 to 566, y 143 to 512 of 1024), painted 22 of 255; the outsides are about 70. That gives back 0.5 % of the light where the
  outside gives 6 %, a twelfth. The strip's gloss is 0 and its normal map flat. Nothing else reads it: of the 3365 materials
  placed on the maps (Team Deathmatch, day) two name the texture, both the tyres', and of their outer faces 10 cm2 reach
  into the strip. PROVEN.
- **The shade is the lesser part.** The baked share of the ambient light inside the tyres at the yard's camera is 0.39 on
  average, outside 0.84: a half. That is right for a hole, and stays.

The fix, `scripts/tyres-inside/make_pack.py`: the strip's black pixels get the plain rubber beside the big tyre's tread, of
the same texture (73 of 255, 6.6 % of the light), turned upright. The bead's edge beside the strip stays. DXT1 and the mips
as before; only blocks with painted pixels are encoded again.

Where: Rudnya, School, Chemical Plant, Tarakanovsky Fort, Mamayev Kurgan and Cologne, and the 0.21 versions of the first
five.

**The bakes.** What a surface gives back is part of a bake, so to `ao-bake --check` every tyre is another model with this
texture (9 of Rudnya's 714), and those maps are to be baked with it. The game itself compares the triangles' count
alone: with an older bake it draws the tyres with the shade they had.

Not this fault: the 0.11 maps' tyres (`ported/v011e`) are other models, open shells drawn from both sides, with one paint
inside and outside.
