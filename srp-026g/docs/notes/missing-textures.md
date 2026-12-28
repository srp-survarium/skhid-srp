# Missing textures

**2026-12-10, after the release 91 test:** the six material switches this work turned off
(`use_parallax` on the two `debrisstone_s`, `use_tfresnel` on the two ported `metal_column_05`,
`use_troughness` on `fx/level_5_anomaly/uran_crystals` and `ported/v011e/vehicle/common`) are back
as they were. A material with a switch off asks for another `gbuffer_pass.ps` program, and the game
data does not have every one: Tarakanovsky Fort in rain (map 60) asked for
`gbuffer_pass.ps/_3___1100_00100_00____11_____0__0_00000____00100____000__________0__`, which no
archive has, and the game crashed reading the null result
(`shader_binary_source_cook::converted_shader_loaded`, exe+0x3CCA6D; the name is in the crash dump:
"cannot find shader ..."). So the four textures those materials name (`debrisstone_bump`,
`metal_column_05_fmap`, `uran_smap`, `vehicles_spec`) are missing again, each a "not found" line and
no more, as on revision 90. A switch may be turned off only for a material whose resulting program
is shown to exist; the rows below that say "off" for these six are history.

**2026-12-22, Vostok Radar Station (v0.11)'s red lines** (each load of `v011w_level_03`): all four go,
two textures pointed at existing ones and one surface given a material; no switch changed (the same
programs).

- What 0.26g draws for a texture that did not load: the res_texture load_texture made keeps no view
  (res_texture::res_texture 0x3D08F0 zeroes +1B4h; effect_cook::on_textures_ready 0x3E0060 only
  logs the failure), and textures_handler<>::fill_changes_buffer (0x3D6B10) binds
  get_default_texture (0x3BC7B0) in its place: create_default_texture (0x3BC710), 16x16
  R8G8B8A8_UNORM, one mip, texel (x, y) = (16x, 16y, 0, 255). 0.21d does the same (re-kit v021d
  0x2681A5). 0.11e has no default: its fill_changes_buffer (0x12EE60) writes the null view and its
  apply (0x7326F0) sends it, so it sampled zero.
- `tiled/metal/metal_column_05_fmap`: the v0.11 and v0.21 ports' `metal_column_05` (the name is 0.26g
  stock's, whose switch is off). 0.11e's and 0.21d's own materials sample `metal_column_05_spec`
  there, the map each port binds as its roughness map: missing-textures-1.json points the fresnel
  map at it (`tiled/metal/metal_column_05_spec`, `ported/v021d/tiled/metal/metal_column_05_spec`).
  Fresnel min and max are both 0.04, and the program adds (max - min) x the map's green
  (effect_gstage_default_materials::compile 0x1DDD50, at 0x1E02BE..0x1E03C6; `gbuffer_pass.ps`):
  the same picture.
- `vehicle/common/vehicles_spec`: the roughness map of `ported/v011e/vehicle/common` (the tyre covers'
  rubber, `tyres_cover_d` and `_e`, 7 on Vostok). No build has it. Today it is the default's green
  0.35 to 0.47 over the covers' atlas rows (v 0.375 to 0.498): a sheen. missing-textures-1.json
  points it at `ported/v011e/srp/null`, the port's all-zero texture (resource-porter adbb9d7's rule for
  a texture neither build has): zero, what 0.11e sampled; matte rubber, as 0.26g's own tyres
  (`props/covers/tyres_smap`, green 0.02 on average). The look changes to 0.11e's.
- The other two lines are one surface: `ported/v011e/level/03/level_border`'s `backsg` names no
  material (0.11e's model too), so render_model_cook::query_materail_effects (0x124758) asks for
  `nomaterial`. It is a slab 14 m under the ground (y -14.5), drawn with the engine's fallback (below,
  "Missing materials"); v011e-level-border-1.json gives it its mesh's own texture's material,
  `ported/v011e/terrain/03_background_mountains` (the same scene's background mountains: same vertex
  layout, same program). Nothing seen changes.
- `terrain/debrisstone_bump` (stock `tiled/trash/debrisstone_s`: Vector Laboratory's
  `level/07/centre_lab`, level 5; and its v0.21 port; parallax on) and
  `fx/level_05_anomaly/uran_crystals/uran_smap` (stock level 5's uranium crystals, roughness): every
  build that names them draws the default gradient there, and no build has a file for either. Pack
  `unshipped-textures@1` (`scripts/missing-textures/make_unshipped.py`) is that default texture
  itself at both paths (16x16, one mip, in `engine/ssao_rotate`'s uncompressed layout and with its
  options): the picture stays as it is and the lines go. The steep parallax of `gbuffer_pass.ps`
  (shading quality 3, within 20 m) walks down from 1 until the map's red is above the ray, so a flat
  height map of red 255 would be "no relief"; a map drawn for the stone or the crystals would be a
  new look. Either is a change of the picture, the owner's to pick.
- Checked in the game, headless (`capture.py`, the exe with patch 174's lines of 2026-12-22): a load of
  Vostok Radar Station (v0.11), map 286, of Vector Laboratory, map 97, and of level 5, map 85, each
  wrote no error line with these files, and its lines without them (four, one and two). The
  pictures were not compared.

The owner (2026-10-25): "we should fix those", the game logs' `cook of '<texture>' [class 5]
failed` and `Texture <texture> not found`. #466 did it then and was closed on 2026-12-10, half
of it obsolete; this is what revision 90's data and the owner's logs of 2026-12-08..10 (30 games:
65 "not found", 5999 failed cooks of own camouflage textures, 1105 of `user_data/streamed_textures`)
show. Visual only: no simulation change.

## How the list was made

A static scan of what players mount (resources.db and every patch to 90), not only the logs:

- every material a model's default material set (`material_settings`, not `_1`), a project, a
  particle or an item config names, and each texture parameter its switch samples
  (`texture_bump` by `use_parallax`, `texture_roughness` by `use_troughness`, `texture_fresnel` by
  `use_tfresnel`, ...); the legacy `texture_specular_power` / `_intensity` and the forward,
  decal, water and terrain parameters as #466 found them (never logged);
- the baker's own names: for each armour part that bakes (`camo_available` or `decal_available`,
  and the 23 own camouflages' `_prem` models), `<diffuse>_camo`, `_camo_nmap`, `_camo_smap`;
- each candidate against 1586 game logs since 2026-10-20 (the owner's and local runs).

## What was missing, and the fix

| texture | who asks | cause | fix |
|---|---|---|---|
| `terrain/debrisstone_bump` | `tiled/trash/debrisstone_s` and its v0.21 port (levels 5, 6, 7), parallax on | no build from 0.11 to 0.69 has it | (12-10: parallax off, reverted) 12-22: pack unshipped-textures@1, the default texture the game draws there, at its path |
| `tiled/metal/metal_column_05_fmap` | the v0.11 and v0.21 ports of `metal_column_05` (pipes, factories), texture fresnel on | no build up to 0.26 has it (0.21d's material named `_spec` there) | (12-10: texture fresnel off, reverted) 12-22: missing-textures-1.json points it at the `metal_column_05_spec` 0.11e and 0.21d sample there; fresnel min and max are both 0.04, so no map changes it |
| `fx/level_05_anomaly/uran_crystals/uran_smap` | `fx/level_5_anomaly/uran_crystals` (level 5) and its v0.21 port | 0.26's art pass named it, never shipped it | stock: (12-10: roughness map off, reverted) 12-22: pack unshipped-textures@1, the default texture the game draws there, at its path; v0.21: 0.21d's own `diffuse_small_smap` of its `diffuse_small` (the port's, byte for byte), pack missing-textures@2 |
| `item/main_for_boxes_fresnel` | `item/main_for_boxes_alpha` (supply boxes) | 0.23h's name; 0.26 renamed it `main_for_boxes_fmap` (the boxes' other material) | pointed at `_fmap` |
| `tiled/concrete/concrete_greenwall_spec` | the v0.21 port of `concrete_greenwall_dirt_vc` (level 5's base_a), roughness | no build has it; the set's roughness map is `_smap`, which its sibling materials use | pointed at `concrete_greenwall_smap` |
| `vehicle/common/vehicles_spec` | the v0.11 port of `vehicle/common` (tyre covers, v0.11 levels 3 and 4), roughness | not in any build (0.11's set: the diffuse, `_fmap`, `_nmap`) | (12-10: roughness map off, reverted) 12-22: missing-textures-1.json points it at `ported/v011e/srp/null` (0.11e's null view: matte) |
| `weapons/vepr12/vepr_attach_nmap` | `weapons/vepr12_attach` (the old Vepr-12 models' magazine) | a typo: base patch 19 shipped `vepr12_attach_nmap` | pointed at it (static only: not in the logs, the gun draws its remodel) |
| `<diffuse>_camo`, `_camo_nmap`, `_camo_smap` of 27 armour parts (77 textures): the 16 `_prem` looks, the STK2 bandit's, loner's and Novice's jackets and trousers, the Duty and Freedom exoskeleton bodies, Black Market 5's jacket (all three) and trousers (`_camo_nmap`), `black_market_anom_07_torso` (`_camo`) | the camouflage baker (0x12E124): a part that bakes with no camouflage asks for its own default layer, in every bake (the lobby, each player of a match) | the layer is optional and these parts have none; a placeholder could not be neutral (the bake lerps a tile ×4 through the `_aoac` mask) | the exe (`weapon_camo`, client_patch.md 3.41): the baker asks for an own texture only when the game data has it |

## The armour parts (group 2)

- **When it asks.** profile_skin_visual_cook sets a part's bake flag from `camo_available` (or a
  decal). Each of its d, n and s bakes with no camouflage name asks for `<diffuse>` + `_camo`,
  `_camo_nmap` or `_camo_smap` and the `_aoac` (0x12E124..0x12E1F7). A missing one fails and its
  result is skipped (0x12E632); the type bakes the decals alone, or nothing, and the part stays
  as its model draws it. The player sees the part's own textures (and decals): with the fix,
  the same.
- **Why not textures.** The STK2 outfits and the exoskeletons have no layer in any build (their
  donor's look, the owner's pick). 0.44a5 and 0.69 have one for the `_prem` and the three stock
  parts (12 of 0.44a5's 16 `_prem` diffuses are ours byte for byte, its `_aoac` masks other bytes (three compared: the same picture); it lacks
  two `_camo` and the scavenger sniper's trousers' whole layer; 0.69's diffuses are redrawn): baking it puts a
  leather or cloth tile and its relief over the cloth, the look of every stock part, but a change
  of the looks the owner picked on 2026-12-07. Not done; a look decision.
- **The fix.** `bake_cache`'s start reads each archive's file table (resources.db's 10 MB too) and
  keeps the keys of `textures/**/*_camo{,_nmap,_fmap,_smap}.dds` (409 in revision 90's data);
  `weapon_camo` gives a character's bake whose own texture is not among them no camouflage layer
  (0x12E25A; until 2026-12-23 `mask_only` still asked for its `_aoac`), the bake's bytes as before,
  and patch 497 asks for no bake of a plain part that has none of the three. Not read (an archive not
  read, a folder link under `textures`, more than 2048): every one asked for, as before.

## `user_data/streamed_textures/...` (group 3): not missing textures

`cook of 'user_data/streamed_textures/<bake>.dds' [class 5] failed` is the bake cache (patch 70)
reading a baked texture that is listed and whose file is not there. They come in the games
whose saves fell behind (`srp_patches.log`: "used, not saved: N saves not written yet hold ~125
MB", at most a line a second; 11 of the 13 games since 2026-12-04 with such failures logged it,
948 failures in the game of 12-09 20:49): process_compression lists a bake at once (0x132640) while its save is written later; a
query of that path meanwhile reads a file that is not written yet, fails, and the model made then
lacks that texture (`srpw1_9b26038c3d527a22d`: failed from 20:50:33, written 20:51). A real fault
of the bake cache, not of the data: left for its own change (`baked-textures.md`).

## Listed, not changed

- `tiled/stucco/stucco_ikona` (level_01's church icons, vertex-blended): 108 level_01 games, no line.
- `flora_2/saksaul_tile_bump`: live since patch 69.
- Not proven sampled (no line in 1586 games): `anomaly_stump_opacity` (emissive),
  `decal_stained_004` (variation mask), a level_05 probe as `texture_cubemap`, `stalaktits` and its
  `_nmap`, `fx/hits/water_splash` and `smoke_sorce_nmap` (particles), `blackout/lobby/wp_locker`
  and `weapons/attach/acog/acog` (lighting_default), the v0.21 level_01 border's
  `test/renaissance_heavy_10._torso`; the forward, water and terrain parameters #466 listed.
- Alternative material sets (`material_settings_1`: the kamaz, azlk, ford models): never drawn.

## Missing materials (2026-12-22)

The owner's live logs (100 games) and a static scan of every model the offered projects place:
render surfaces whose settings name no material, one no archive has, or settings that do not match
the model's surfaces. missing-materials-1.json fixes every one an offered map places; each surface
takes a material that a surface of the same vertex type (and stride) already draws on that map, so
no other program is asked for.

- **What an empty material does.** render_model_cook::query_materail_effects (0x124758) asks for
  `nomaterial` in its place; no archive has it ("material not loaded: nomaterial", then
  finish_model_creation's "material not loaded for <model>/render : <surface>", 0x1253DB). The
  surface is made without material effects, and render_surface::get_material_effects (0x158870)
  then hands out the engine's own per-vertex-type fallback (material::initialize_nomaterial_material
  0x14EA60, `gbuffer_nomaterial_pass.ps`: every G-buffer target 0.5): a flat mid-grey surface, drawn
  wherever its LOD is. An empty name is not "invisible".
- **Settings that do not match.** on_model_settings_loaded (0x123850) takes the settings only when
  `material_settings` has exactly the render surfaces' names (0x123A43..0x123ACC), else "Incompatible
  model settings" and no surface gets a material. arrange_surfaces_by_lod (0x1249C0) skips a LOD
  name no surface has ("Incorrect model LOD settings", 0x124D07); a surface no LOD names is never
  drawn, though its material is still asked for (house_2's).

| model (maps) | surface | what it is | today | now |
|---|---|---|---|---|
| `level/02/level_02_border`, its v0.21 port (School) | `initialshadinggroup` | the border's stand-in render mesh (the border is its walker collision), a 5 m slab at y -33, 40 m under the lowest surface; every build alike | grey, unseen | `generic/underground_black_mat` (v0.21: `ported/v021d/...`), as `school_underground` |
| `level/04/level_border`, its v0.21 port (Chemical Plant) | `donotwalkhere_sg` | a 2 m collision box exported into the render model, y -34, 30 m under the ground | grey, unseen | the same underground material |
| `ported/v011e/level/04/level_border` (Chemical Plant v0.11) | `anomaly_moss_base_sg` | stand-in at y -39, its mesh textured `anomaly_moss` | grey, unseen | `ported/v011e/anomaly/anomaly_moss`, as the map's moss models |
| `level/01/house_2`, its v0.21 port | `coll_wood_silent_s` | a 1.4 m handrail piece on the balcony posts, shading group named for its collision material, in no LOD list since 0.21d (0.20e has no such surface) | not drawn | `tiled/wood/wood_planks_10` (the posts'), still in no LOD |
| `level/04/terrrain_back` (stock Chemical Plant) | `asaaasg`, `walk_` | the background hills, and a ground plane under the plant; 0.26 renamed the second surface walk_ (0.21d's `initialshadinggroup`, the same bytes) and left the settings | the hills grey; walk_ not drawn | the key is walk_ (`generic/underground_black_mat`, as 0.21d's) and LOD0 lists `asaaasg` alone: the hills draw with their settings' `terrain/04_base_final` (the map's terrain draws with it), walk_ stays undrawn as in 0.26g |
| `ported/v011e/props/railroad/railroad_switch_01`, `railroad_traffic_lights_01` (Chemical Plant v0.11) | `checker1024x1024_s` | the switch's sign plate and the signal's board, which 0.11e's artist textured with a desktop checker; no other build has the models | grey | the props' own `ported/v011e/tiled/metal/metal_column_02` |
| `ported/v021d/props/light/green_lamp_empty` (Chemical Plant v0.21) | `lamp_lights_s` | names `props/light/lamp_greenhouse_clone`, which 0.21d never shipped (0.11e's, emissive, is the only one) | grey | `ported/v021d/props/light/lamp_lights`, the material of the texture its mesh names, as 0.26 gave its own green_lamp_empty |
| `ported/v021d/level/03/arsenal` (Vostok v0.21) | `lod1_metal_column_03_burned_s_vc` | the far version of a burned beam, no material in 0.21d too | grey at LOD1 | its LOD0 surface's `ported/v021d/tiled/stucco/stucco_cement_burned_vc` |
| `ported/v010b/ported/cs/training_camp/training_camp_002` (Training Camp) | `shader_0004_part_000` | the four X-Ray campfire log piles; the converter emptied their material to hide them under its native bonfires (resource-porter `campfire.rs`) | grey | their own `ported/v010b/ported/cs/training_camp/shader_0004` (every switch as the map's shader_0002, 3, 5, 6) |
| School v0.21 rain projects (decals) | `ported/v021d/decals/block_decal_rain` | the port named it and never made it | the decals without their material | made as the port made `block_decal`: 0.26g's `decals/block_decal_rain` (value for value 0.21d's) with 0.21d's `ported/v021d/decal/block_decal_smap` |

Not placed by an offered map, left as they are: `srp/training_camp_border` (training-camp-arena-1's
copy of level 4's border) and `ported/v010b/srp/cs_mp_firestation_ramps`, both `donotwalkhere_sg`
without a material; `v069d_rudnya/srp_cluster/*` (Rudnya v0.69, retired: no project places it).
If the X-Ray campfire logs should not draw at all, as the converter meant, that takes them out of
LOD0 (a model with no drawn surface, untried) or the visual out of the Training Camp projects.
