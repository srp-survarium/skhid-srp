# Hairline slots in the maps' roofs, and the pack that closes them

## What was seen

Vector Laboratory, under the store hall's roof: rows of bright one-pixel dashes along the beams that jump about when
the camera turns. At a render scale of 150 % there are fewer, not none. After the first pack: a long line of sky along
the same hall's eaves.

They are real openings of the meshes. The roof (`level/07/storage`, surface `metal_bare_s`) is flat sheets at one height,
28.0357 m, that end 3 to 81 mm apart; behind the slot there is only sky. From 20 m a 35 mm slot seen at that angle is a
quarter of a pixel high, so a pixel's one sample meets it on every few pixels: dashes, others with every jitter and
every turn. The model stands at the origin with 32-bit places: no rounding, no wrong level of detail. The files are the
stock `resources.db`'s, so every release has them.

The eaves are the second kind. The sheets lie on the edge beams (`metal_radio_04_rust_vc`, top at 28.007 to 28.021 m):
they overlap the flange by 30 mm in plan, with 14 to 28 mm of air between, and behind is only sky.

## Finding them: `map-slots`

`cargo run --release -p ao-bake --bin map-slots -- --game <game folder> [--project level_07/day_4]` (`slots.rs`) lists
every slot of a map with a verdict, the most seen first:

- a **border** is an edge only one triangle of its placed model has, corners being the same where their places are;
- a **slot** is a border with another one facing it within 100 mm, of the same model or of another placed one;
- or a border and the nearest face of another piece within 100 mm: straight **over** (or under) the border, up to 80 mm
  behind it, or in front of it where the sheet ends **short** of it. The column `how` says which of the three it is;
- it is listed if from it a place where a player's eye can be is in sight one way and the open sky the other. The column
  `pixels` is the slot's size to those eyes (1440 rows), averaged over the directions looked in and summed along it: an
  order, not a measurement of the picture;
- **fault**: one model, one material, parallel within 2 degrees, facing within 30, both pieces 20 times as deep as the
  slot is wide. **meant**: a piece narrower than that (slats, trims), or plants. **unsure**: the rest, to be looked at.
  Over or short of another piece it is a **fault** when, along at least 90 % of the border, that piece is of the same
  placed model, faces the border within 30 degrees and has a back (a beam, a wall). A single sheet there says nothing:
  the dome's plates are a double shell round its ribs. Two placed models are always **unsure**.
  Where the texture is cut away behind the border the piece ends inside its mesh, and there is no slot.

It does not see a slot between two closed bodies, nor one against something other than the sky. A fault is a reason to
look, not a proof: the dome's plates that hang 12 to 62 mm off its ribs are listed as one.

## Closing them: the pack `closed-seams`

`scripts/closed-seams/make_pack.py` makes it from the stock files; its header says how a border moves. Closed: the metal
roofs of `storage`, `storage_roof`, `manufactory`, `srp_base_a_frame` and `centre_lab_out`, skylights' feet included, in
every level of detail. Since version 3 a border that lies on a beam has a rim folded down onto it, in those five and in
`base_v_centerlab` (near level only: the far one has no beams there). Sheets that lay over each other in one plane now mostly end on one line too.

Checked by calculation, not in a game's picture:

| | before | after |
|---|---|---|
| Vector, `map-slots`' fault and unsure rows between these roofs' sheets and skylights | 15 rows, 245.7 m | 1 row, 1.3 m (a pane inside a skylight of `srp_base_a_frame`, not a joint) |
| Vector, `map-slots`' fault rows of these roofs over a beam (version 2, version 3) | 95.8 m | 0.8 m (0.7 m of it under a skylight of the store hall) |
| the same, unsure rows | 19.8 m | 5.5 m (borders askew to the beam, and corners) |
| store hall, narrow openings straight down (2 mm grid) | 4.78 m² | 0.0009 m² (corners of the great holes) |
| sheets lying in one plane over each other, five models | 0.74 m² | 0.42 m² |

Of the added strips the texture goes on, so the texture of a sheet shifts at its border by as much as that moves. The
collision is not touched: it is another file, and the store hall's has nothing at the roof's height.

Left open on purpose: the great holes, rust holes, broken panes, manufactory's sheets 80 mm over its concrete columns;
between the sheets of `base_v_centerlab`'s roof, a patchwork at two dozen heights, though `map-slots` calls it a fault.

## Shadows

Read in the exe, not tried: the sun's and the lamps' shadow passes draw the surfaces that
`static_render_model_instance::get_surfaces` (0x16F390) hands out, the same records as the camera's, at the camera's
level of detail (0x16EEC0; `r_shadow_last_lod`, off, would take the next). Both levels are closed, so the light goes with
the picture. For the sun the call is followed to it (0x1750C0, 0x150560); for the lamps (0x190980, 0x1908B0) the records
have the same shape, and that their list comes from there is likely.

A baked occlusion of these projects made before the pack still loads (roof metal is cut out by alpha and has no texels, so
no triangle count is compared). A bake made with version 2 stays good for version 3: of 55,482 random places on solid
surfaces that see sky, 256 rays each, 18 see over 1 % more or less of it, the ones looked at on the beams' tops under
the sheets. One made before version 2 was baked with the slots' light.
