# Vector Laboratory (v0.25) and Cologne (v0.25)

The two maps as build 0.25c drew them, each a map of its own beside the live one (the owner, 2026-12-11: "we can
have old version of vector laboratory too, which has different shaders (0.22 I think?) maybe same for cologne";
"0.23 and 0.25 are interested for their general look"). 0.25c (build 1550, October 2014) is the earliest archived
build with either map: 0.22 and 0.24 are archived nowhere, 0.23h names the maps but has no projects of them.
Packs `vector-v025` and `cologne-v025`, made by resource-porter's `build-survarium-near-map` from 0.25c's own
projects (`ports/survarium-025c-vector-to-026g.json`, `ports/survarium-025c-cologne-to-026g.json`), and 0.25c's
atmosphere programs in `three-maps-021-lighting@29`.

| | Vector Laboratory (v0.25) | Cologne (v0.25) |
| --- | --- | --- |
| level (`match_making_params.map_id`) | 34, `st_level_34_name`, `st_srp_map_vector_v025` | 35, `st_level_35_name`, `st_srp_map_cologne_v025` |
| projects | `v025c_level_07/{day,evening,rain}_<mode>` | `v025c_level_08/{day,evening,prerain}_<mode>` |
| maps_dict | day 711-720, evening 721-730, rain 731-740 | day 741-750, evening 751-760, prerain 761-770 |
| loading pictures, lobby tiles | the live map's (18-20; `LIKE 34 Level7`) | the live map's (21, 23, 25; `LIKE 35 Level8`) |

Each weather's block of ten: +0 Protective device (`_2`), +1 its charging stations (`_3`), +2 Team Deathmatch
(`_4`), +3 Research (`_5`), +4 Blackout (on `_2`), +5 Free for All (`_8`), +6 Freeze Tag (on `_4`), +7 Artifact
Hunt (`_ah`), +8 Catch the Artifact and +9 Arms Race (on `_8`): every mode the live map has. Build `v025c`
(`maps.rs` `Build::V025`, shown between the v0.21 and v0.32 maps).

## What is 0.25c's and what is the live map's

- **0.25c's:** each weather's environment (sun, sky, fog, colour grading, clouds), its lights (Vector: 27 against
  live's 16), probes, props and their placement, the level's render models where 0.25c's differ, materials whose
  values differ (34 on Vector: vehicles, metal columns, stucco, ...), vegetation layers. Every scene is 0.25c's
  own project of that weather (`day_2`/`day_3`, `evening_*`, `rain_*`/`prerain_*`); the modes 0.25c did not have
  are made on its `_2` project.
- **The live map's (`gameplay_from`):** every mode's server objects (team spawns, battery spawners, containers,
  charging stations), the client objects of `logic/` (spawn and safe zones, resupply, the anomaly and its
  artefact places), what each mode's project has over the live Team Deathmatch project (Research's stations,
  Free for All's roofs and points, Artifact Hunt's boxes: `gameplay_base`), the invisible walls (`editor/`) and the
  collision of the level's own buildings (`level/07/`, `level/08/`: live's collision and walker collision of a
  building both builds place; 0.25c-only buildings keep 0.25c's). The configs are the live maps' configs of each
  mode with the new level, weather, project and name.
- **The exe:** no code. Read from both executables (0.25c's `survarium.exe`, BCJ-decoded): the environment is
  parsed into the same structure at the same offsets, colours raised to 2.2 in both, the sun constant is
  colour x `sun_intensity` in both, the atmosphere lookup and the probes' multipliers are uploaded alike. So
  0.25c's numbers go in as they are. One row differs: `set_static_frame_parameters` (0.26g 0x149EC0, 0.25c
  0xFA70F) writes `atmosphere_parameters3` as (mie_far, 1/height_falloff, 0, 0) in 0.25c and (mie_near,
  mie_far, 1/falloff_height, base_height) in 0.26g, and 0.26g renamed two settings (0.25c `mie_fog_falloff`,
  `mie_fog_height_falloff` are 0.26g's `mie_fog_sun_color_falloff`, `mie_fog_falloff_height`: same offsets,
  same constants). The port renames them (`environment_renames`).

## The look: 0.25c's atmosphere programs

0.25c draws like 0.26g in all but the sky (a gradient from the horizon colour to the sun colour toward the sun),
the haze on geometry (from the camera out, density falling with the camera's height, tinted twice) and the same
haze in the clouds and their lighting pass. `three-maps-021-lighting@29` runs 0.25c's own program of those four
families (12 programs: `atmosphere.ps`, `atmospheric_scattering_on_geometry_temporary.ps`, 8
`atmosphere_clouds.ps`, 2 `atmosphere_clouds_lighting.ps`) ahead of every other branch on a scene whose
`mie_fog_base_height` is **-1** (both maps' every weather; resource-porter `weather_fog_021/twin_025c.rs`): the
declarations, inputs, outputs and bindings are the same in both builds (checked per program), 0.25c's reads of
`atmosphere_parameters3` .x/.y are moved to 0.26g's .y/.z, and the constants it reads are marked used. Every other
scene runs the program exactly as @28 (@28 is reproduced byte for byte by the same builder).

The marker is -1 rather than a value far from any height because 0.26g's forward fog (water, glass, particles)
still draws these scenes: it reads the base height as one (`min(exp(-(eye_y - base) f), 1)`), where 0.25c's has
none (`exp(-eye_y f)`); at -1 the two differ by `exp(-f)` (0.95 on Vector's day). No live scene has -1.

Not 0.25c's on these maps: the forward fog's shape on transparent surfaces (0.26g's with 0.25c's values),
probe and water lighting programs (each build its own; 0.26g's draw), and the vegetation's foliage
translucency (0.26g's). The 0.25c programs of those families differ from 0.26g's mostly by 0.26g's abs()
guards; they were not ported.

## Files players already have

A file the stock db, a published patch or main's content has byte for byte is not shipped again: textures (also
the same image in another encoding), materials, models (same mesh, collision and settings) and environment probe
cubemaps (a probe whose cubemap files players have at the donor's path keeps that path). What differs goes in under
`ported/v025c`. A later edit of such a shared file changes these maps too.

## The rest of a live map's features

- Breakable lamps (`breakable-lamps-v025-1.json`, `scripts/breakable-lamps/make_edits.py`): every mode's project
  (the Free for All and Artifact Hunt projects too: the packs build them, they are not later copies of
  Team Deathmatch's). Vector 54 fixtures with all 27 of 0.25c's lights (0.25c lights a tube lamp twice, from
  between its three tubes: the tubes of one housing are twins, and the nearer one takes such a light) and the
  red alarms' glows; Cologne 3 lamps. `ported/v025c/` is among the ports' prefixes.
- The Keeper of the Artifacts' pool (`artefact-keeper-1.json`): every v0.25 project.
- Every pinned maps_dict count after the packs +60 (`artefact-hunt-1`, `blackout-mode-1`, `ffa-1`, `ffa-ported-1`,
  `v011e-vostok-modes-1`, `v021d-school-fort-modes-1`, `artefact-hunt/make_pack.py`'s `MAPS_DICT_COUNT`).
- `mode-maps/ids.tsv` has the Freeze Tag, Artifact Hunt, Catch the Artifact and Arms Race ids, so `make.py` gives
  them to no other map.
- Not carried: the live Vector's breakable glass (`vector-windows`, `lab-capsule-glass`, `lab-jars`): those packs
  split players' models, and where 0.25c's model of a building or prop differs the map draws 0.25c's own, whole.

## Checked

- Headless (main's exe, this branch's quick content build): every project the packs add loaded at least once, and
  each weather at ten views beside the live map. The game logs show no missing shader; the one texture not found
  is the live Vector's own (`terrain/debrisstone_bump`). The loads found 0.25c's masked chemical barrels' mask
  missing: the material names it in `use_diffuse_color_mask_texture`, which the importer now follows.
- Not checked against 0.25c itself: its build was not run. What is 0.25c's is read from its files.
- Not 0.25c's: the forward fog of transparent surfaces, water and lit particles (0.26g's programs with 0.25c's values:
  0.25c's water programs bind other material constants and its particle vertex fog indexes constants relatively),
  the probe and water lighting programs, the foliage translucency.
