# Vostok Radar Station (v0.69)

0.69d's Vostok Radar Station (its `level_03`, day) as a map of its own beside 0.26g's Vostok, in
content pack `vostok-069d@4`. The owner's asks: "let's do them" (2026-11-16, with School, Rudnya v0.21
and Cologne); on 2026-11-22: port it properly, as Rudnya (v0.69) was, "rebuild and check". Made by
the same 0.69d rules as Rudnya (v0.69) @4 (`rudnya-069d.md`), with no per-map tuning.

| maps_dict id | level (`map_id`) | project | mode | loading id | HUD key |
| ---: | ---: | --- | --- | ---: | --- |
| 259 | 28 | `v069d_level_03/day_4` | 4 (team deathmatch) | 2 | `level_03` |
| 258 | 28 | `v069d_level_03/day_2` | 2 (Protective device) | 2 | `level_03` |

- Ids over a byte (exe patch 154). 256-257, 260-263 and level 27 were taken or claimed for the other
  ports of 2026-11-16; 258-259 and level 28 were free on main, in every published patch and in every
  pack of `private/content-packs` on 2026-11-22.
- Names: `st_level_28_name` and `st_srp_map_vostok_v069`, the native name with " (v0.69)" in each of
  the twelve languages. The lobby draws level 28 with native Vostok's pictures
  (`flash/data/levels.tsv`: 28 `Level3`) and its loading screen (2); the HUD draws native Vostok's
  minimap (the same layout). The loading theme is level_03's (`music-1`).
- Blackout (551, `blackout/v069d_level_03_day_2.options`) and Free for All (552, its own project
  `v069d_level_03/day_8` at 73 of native Vostok's 75 Free for All spawns; `ffa.md`, "Maps") since
  `v069d-school-cologne-modes-1`. Freeze Tag (map 452) and Artifact Hunt (352, level 03's
  points and bases; the copy drops team2 respawn_point(147), which a box stands on) came with
  School (v0.69)'s (451, 351) in one run of `scripts/mode-maps/make.py` (pack
  `artefact-hunt-maps@4`).

## After the owner's first game (2026-11-22: "it is fine")

- "remove ammo crates and make them like in Rudnya": ammo only at the bases, as Rudnya (v0.69)'s
  `rudnya-ammo-1`: `vostok-v069-ammo-1.json`, made by `scripts/base-ammo/make.py` (each team's base
  is the crate nearest its spawns and refills that team alone; every other crate goes whole, its
  zones, decal, collision geometry, models and their collision). 0.69d's two mid-map crates
  (`logic/resupply/new_resupply/1`, `/2`) are gone; `logic/resupply/team1` is team 0's base,
  `team2` team 1's.
- "return the gaseous smoke anomaly in the bunker": native Vostok's rust anomaly came over whole
  but for its smoke, ten particles of its own folder (`fx/smoke*`: `fx/level_3_anomaly/rust_smoke`
  and `rust_smoke_dark`); `map.native_objects` takes them too. 0.69d's ground under them is within
  0.1 m of native's at nine of the ten.
- "make lamps breakable for Vostok": `breakable-lamps-vostok-v069-1.json`, by
  `scripts/breakable-lamps/make_edits.py`, which now reads a 0.69d port's render visuals by
  `lib_name` (they have no `visual_name`) and its `v069d_<map>/` fixtures: 4 lamps in Team
  Deathmatch (two with their light), 7 in Protective device (its native battery props' three).
  No 0.69d room probe holds a lamp: no probe or fill light goes out with one.
- Both lists run right after `rudnya-ammo-1`, before the Keeper (its counts stay: the smoke adds
  ten objects, the ammo list takes ten).

## @3 (2026-11-27): the rules Rudnya (v0.69) reached

Rebuilt from `port/vostok-v069` with `feat/rudnya-069d` merged in, nothing tuned for Vostok; the
manifest takes Rudnya's template keys (smoothness-map templates, a blend template per technique and
tiled-mask switch, `vertex_blend_alpha_test_technique2_tiled_mask`). What changed against @2:
- the sun colour written to 1/2.2 (0.26g raises it to 2.2 on load);
- the exposure key for 0.26g's curve as it computes it (1 - 2^(-X)): 0.1232, was 0.0854, in
  `three-maps-021-lighting@17`'s 33003 profile;
- the terrain overlays drawn as blends cut by their masked weight (technique 2 with a tiled mask and
  no second texture): 4 materials (`terrain_tiled/l_03_alfa_buter/ground_vc`, `trash_dirt_vc`,
  `tiled/trash/debrisstone_alpha_vc`, `trash_brick_vc`), drawn whole to their mesh borders before;
- 19 alpha-tested two-sided materials on a template that draws their smoothness map, and one blend on
  its own technique's template (`metal_solanka_metal_rust_02_vc`).
- Vostok 0.69d has no local probes (layer 1), no gradient boxes and no cylinder lights: exe patch 203's
  tiers, the gradient and the cylinder change nothing here. Object counts are @2's.

@4 (the owner's game of 2026-11-27: "the crates around have white smears from the ammunition
crate"): decals at 0.69d's own size where it is fractional (resource-porter #104). The template's
integer `decal_width`/`decal_height` (2) had stayed: the resupply cases' bullet icons
(`editor_decals_bullet_for_box_base`, 0.25 m in 0.69d and in native Vostok) were drawn 2 m,
projected down the case's sides and onto the crates beside it. 6 decals in each mode; only the
two projects change against @3.

## @10 (2026-11-29): the one 0.69d pipeline

The owner, 2026-11-29: one pipeline for the 0.69d maps ("we rebuild and fix" Rudnya and Vostok).
@10 is built from resource-porter `port/069d` (d316ebd, `release/pack-sources.tsv`) with the same
manifest and inputs as @6, nothing tuned for Vostok; @7 is another build's test folder in
`private/content-packs` and 8 the AO test folder's number, neither listed, so they are skipped
(@8 and @9, built from 50b75fb and aba015f, were never listed; @10 differs from them only by the AO row below; Vostok has no layer 1 or 2 probe, so #139 changes nothing). What differs from @6, each by its rule:

| files | rule (resource-porter) |
|---|---|
| 26 model settings: the walker surfaces (`walker_col_s`) of 18 models (the outer fence parts, `pipes_cistern`, `off_building_debris_03`; 52 faces in 16 of them by the build's count) `ground_not_walkable` -> `ground`, 1 model's 80 faces `mud_walkable` -> `mud`, the 7 anomaly and grey trees (4 780 faces) `wood_tree_no_walk` -> `ground_not_walkable` | #124/#125: a donor game material lands on the 0.26g one that walks the same (0.69d's `ground_not_walkable` and `mud_walkable` are ground by slope, 0.26g's never and always ground; 0.69d's `wood_tree_no_walk` never ground). **A simulation change** (`simulation_changes.tsv`'s `next` row). |
| both projects: 12 more fill lights (133 -> 145 ambient lights in day_4), which moves every later object's index | #111 9a2e6e5: a light 0.69d fades out with the camera's distance is left out only farther than its fade from the box around every spawn (was: from every spawn) |
| `sounds/collections/scapes/level_02/glass_knock` and its 7 sounds (21 files); one more sound emitter a project | #79 3c3c2fc: each emitter's sound in the form its `resource_id` names (a collection with its items) |
| the clusters (46 -> 37; 138 files added, 210 gone) and the projects' `render_visuals` (795 -> 950 in day_4) | #112 8f7a52b: the 9 clusters that swayed (`grass_l03_alt`, `bush_small`) are their models' own instances again; none sways now |
| 2 grass materials (no translucency) and the grass layers' scales | #115 ded2a34: grass as large as 0.69d draws it, without 0.26g's unshadowed translucency |
| the projects' `bloom_intensity` 1 -> 0.05 and `god_rays_intensity` 0.65 -> 0 | #118 a8aea09, 32e8105 |
| `color_grading/day.dds` | #118/#120 a32d27d: 0.69d's white balance (6500 K, tint -0.09); and the exposure key for its white-clipped curve (a = d = 1.4), 0.3102 (was 0.1232: #113 84cc9b9's white at 0.96 of the top and #118 ab595bd's key whose texture draws 0.69d's grey nearest; three-maps-021-lighting@23's 33003 row) |
| the projects' `ao_radius` 1.25 -> 1 (`ao_saturation` 1) | #127 e0e5aac: 0.69d's own `ssao_radius` and `ssao_intensity` / 4, which exe patch 240's contact program draws in 0.69d's terms |
| 125 textures (250 files, 144.6 MiB) gone; 110 materials name `v069d_rudnya/...` for them | #126: a texture rudnya-069d@14 ships byte for byte with the same options is drawn from its file; the pack `requires` rudnya-069d |

Not changed on Vostok: 0.26's terrain effect and the second-layer normal map (#117, #113: no such
material) and the donor water (#116: `water/water_l04_shallow` stays 0.26's material of that
name). 361 MB of files (516).

The breakable lamps (`breakable-lamps-vostok-v069-1.json`), and on Rudnya the skeleton's cap and
the kitchen things (`skeleton-cap-1.json`, `kitchen-ware-1.json`), bind render visuals by index,
which the unmerged clusters move. Their indices are rebound visual by visual: each bound index of
the final projects a build of main makes (rudnya-069d@11, vostok-069d@6) names a visual (its model,
position, rotation and scale), found exactly once in this build's final projects, whose index it
takes (22 indices on Vostok; 36 and 78 on Rudnya); nothing else of a row changes, and
build-content's lamp check passes.

## What 0.69d changed against 0.26g's Vostok

A new checkpoint (kpp1), the outer and inner fences re-cut, terrain water, debris round the
officers' building, 183 more plants and 34 more cover props. Static geometry: 45.4 MiB (team
deathmatch), 47.5 MiB (Protective device) of the 88 MB pool; native maps 43-48.

## The conversion (resource-porter `port/vostok-v069`)

`ports/survarium-069d-vostok-to-026g.json` is Rudnya's manifest for level_03: the native
`level_03/day_4` template (the same coordinates), the donor's team-deathmatch spawns
(`logic/modes/team-deathmatch/`, 154: team 0 70, team 1 84), native Vostok's anomalies
(`logic/anomaly/`, `map.native_objects`) in both modes, and native Vostok's battery layout as map 258
(`map.modes`: its 28 spawns, 50 battery spawners, 2 containers and their props).

The rules, as Rudnya @4's:

- light: the donor's 7 probe volumes with their own cubemaps and SH, the largest also as the
  map-wide sphere; its ambient lights as 0.26g ambient lights (113 adding, 20 darkening; the ones it
  fades out farther than every spawn left out); its sun (0.85 at 38 degrees, through its atmosphere);
- exposure: 0.69d's range EV 10 to 12 as exposure profile 33003 of `three-maps-021-lighting@19`
  (floor 0.026042, ceiling 0.104167, key 0.1232), metered as 0.69d meters, and the scene's own colour
  grading texture from its grading and curve; and 0.69d's vignette (`vignette_intensity` 0.12, k 1.2:
  the light times `1 / (1 + (k (u - 0.5))^2 + (k (v - 0.5))^2)^2` before the curve), lighting @19;
- materials by the two builds' shading (gloss, Fresnel 0.04, metal maps made texel by texel). New for
  Vostok: a material with no metalness map and a constant metalness above 0.1 is a metal surface too,
  its maps made with that value in every texel (the barbed wire, `tiled/metal/metal_egoza`, 0.7); at
  0.1 or less it stays a dielectric, as before;
- the donor's 6 sound emitters (5 sounds); its one emitter of a sound neither build ships left out.
- Vostok 0.69d has no `sun_tint`, no particle effects and a plain terrain material.

What 0.26g cannot draw is left out with a note, as on Rudnya: detail normals (36 materials), parallax
(6), fuzziness and UV sequences (2 each); 0.69d's sky and height fog (the sky and distance fog are
native Vostok's).
