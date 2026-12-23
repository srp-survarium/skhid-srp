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
| `terrain/debrisstone_bump` | `tiled/trash/debrisstone_s` and its v0.21 port (levels 5, 6, 7), parallax on | no build from 0.11 to 0.69 has it | missing-textures-1.json: parallax off |
| `tiled/metal/metal_column_05_fmap` | the v0.11 and v0.21 ports of `metal_column_05` (pipes, factories), texture fresnel on | no build up to 0.26 has it (0.21d's material named `_spec` there) | missing-textures-1.json: texture fresnel off, as stock 0.26g's; their fresnel min and max are both 0.04, so no map could change it |
| `fx/level_05_anomaly/uran_crystals/uran_smap` | `fx/level_5_anomaly/uran_crystals` (level 5) and its v0.21 port | 0.26's art pass named it, never shipped it | stock: roughness map off (constant 0.8); v0.21: 0.21d's own `diffuse_small_smap` of its `diffuse_small` (the port's, byte for byte), pack missing-textures@2 |
| `item/main_for_boxes_fresnel` | `item/main_for_boxes_alpha` (supply boxes) | 0.23h's name; 0.26 renamed it `main_for_boxes_fmap` (the boxes' other material) | pointed at `_fmap` |
| `tiled/concrete/concrete_greenwall_spec` | the v0.21 port of `concrete_greenwall_dirt_vc` (level 5's base_a), roughness | no build has it; the set's roughness map is `_smap`, which its sibling materials use | pointed at `concrete_greenwall_smap` |
| `vehicle/common/vehicles_spec` | the v0.11 port of `vehicle/common` (tyre covers, v0.11 levels 3 and 4), roughness | not in any build (0.11's set: the diffuse, `_fmap`, `_nmap`) | roughness map off (constant 0.5) |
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
