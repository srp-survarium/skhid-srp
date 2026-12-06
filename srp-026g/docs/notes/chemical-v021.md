# Chemical Plant v0.21

The sixth 0.21d map (`level_04`), ported the way School, the Fort and Rudnya
were ([three-maps-v021.md](three-maps-v021.md)), in all three weathers.

| Weather | Protective device | Team Deathmatch | Project |
| --- | --- | --- | --- |
| day | 266 | 267 | `v021d_level_04/day_2`, `day_4` |
| rain | 268 | 269 | `v021d_level_04/rain_2`, `rain_4` |
| evening | 270 | 271 | `v021d_level_04/evening_2`, `evening_4` |

Map number 31 (`st_level_31_name`, `st_srp_map_chemical_plant_v021`: the native
name with " (v0.21)"); the lobby draws it with native Chemical Plant's renders
(`RoomsLook.RENDER_LEVEL`) and its loading screens (5 day, 10 rain, 11 evening).
Ids over 255 need exe patch 154.

## The packs

- `maps-021d-chemical@3`, resource-porter `tools/content/chemical_021d.sh`
  (branch `port/v021d-chemical`): donor geometry, local lights, probe volumes
  and cubemaps with native material schemas; native level_04's ammo crates at
  its spots, set on 0.21d's floor (3 cm). 151 shared `ported/v021d` paths keep
  the live bytes (`chemical_021d.keep-live.txt` says why).
- Rain and evening are four projects of their own pack, `maps-021d-chemical-weathers@3`, made from
  the authored day source by the same builder
  ([the weather README](../../scripts/v021d-weather/README.md)). 0.21d's rain
  has two hanging lamps its day has not; `v021d-weather-geometry-1.json` adds
  them with their breakable fixtures, as School's rain.
- `three-maps-021-lighting@8` carries the three profiles (markers -32287 day,
  -32289 rain, -32291 evening); `v021d-forward-fog@5` guards them too. Both are
  the five maps' `@7` and `@4` with nothing but Chemical Plant's guard branches
  added to every program (128 and 1904 files; compared instruction by
  instruction after taking the three markers' branches out).
- `v021d-renderer-2.json`: exe patch 130's keys, as `v021d-renderer-1.json`
  gives the other five maps (the six client projects, `flora/grass_l04`, the
  two `water_l04_*` materials).
- `v021d-goo-fog@1` and `v021d-chemical-goo-fog-1.json`: the anomaly's liquid fogged once, not
  three times as 0.21d draws it (the last section: the one place the map leaves 0.21d's picture,
  by the owner's choice).

`release/content.tsv` applies `v021d-chemical-environment-1.json` (the shader
marker, cloud coordinates, the original engine's black/white height-ambient
defaults), 19 breakable lamps a day project in `breakable-lamps-1.json`, and
the map's rows in `maps.tsv`, `modes.tsv`, the music, vegetation and Keeper
lists. The 0.21 ambient and particle-light rule of exe patch `ambient_021`
takes every level 1 to 6.

## Importer rules

0.21d's anomaly smoke (`fx/level_4_anomaly/green_smoke`, `radial_smoke`,
`smoke_sample`) is a forward particle; 0.26's material of the same path is a
lit one. A same-path native material is the template only when it has each
donor render stage that carries visibility; otherwise the donor material is
converted like one 0.26 does not have and stays 0.21's.

A converted material takes the donor's numbers whatever kind the template
stores them as (0.21d writes `constant_transparency` 0.25 where the template
holds the integer 1; the converter used to skip such a value and keep the
template's), and a template with every one of the donor's switches wins over a
nearer name with one switch off (resource-porter `material_conversion.rs`).
Before, `green_smoke` was made from `level_4_anomaly/bugs` with its emissive map
on, so its glow had to be turned off (`v021d-chemical-materials-1.json`, now
gone): no green glow at all. It is now made from `level_2_anomaly/smoke`, the
same switches as 0.21d's, and is 0.21d's material value for value. In
`maps-021d-chemical@3` four materials change (the three smokes and
`trash_concrete_alpha_vc`) and two decals become 0.21d's instead of 0.26's
(`decals_fire_bullet_damage` glows at 1 for 0.26's 4.5, `puddle_rust`); the
rest take 0.26's finish as before, and four files shared with the released maps
keep their live bytes (`chemical_021d.keep-live.txt`). The converter alone
changes 87 of the six maps' 293 materials (gloss and fresnel mostly); the
released packs keep their bytes until they are rebuilt.
`radial_smoke` still draws its 8x4 frame sheet whole: no 0.26
material has its switches with the frame sequence on, so the sequence stays off.

A particle effect 0.26 also ships under the same path stays 0.26's (its
retunes are kept, as a material's finish is), unless 0.26 redesigned it: its
copy lacks one of the donor's emitters, or one of the materials the donor's
names is drawn by another render stage in 0.26. Then the donor's effect is
imported (resource-porter `survarium_026.rs`, `particle_emitters`,
`material_stages`). 0.21d's anomaly glows: its `green_smoke`, `radial_smoke`
and `smoke_sample` are forward emissive particles (green_smoke's emissive
0.63, 0.70, 0.52), which 0.26 made lit ones (`particle_lighting`), and 0.26's
`radial_smoke` lost its second emitter. The material rule above kept 0.21d's
materials, but the native `spori`, `spori_mini` and `radial_smoke` named
0.26's, so `maps-021d-chemical@1` drew no green haze over the toxic moss (held
150 s: 0.21d shows it the whole time, 15-30% of the frame strongly green, the
port never). `maps-021d-chemical@2` imports the three effects under
`particles/ported/v021d/fx/level_4_anomaly/`. Of the 16 particles the six 0.21
maps take from 0.26 by name, the rule matches exactly these three (and
`fx/material_hits/foliage`, which no project names), so the five released maps
do not change; the other 13 differ from 0.21d in values only.

A particle material's transparency texture keeps 0.26's file where the
full-size image is the same (the anomaly's `bug` and `spori`, the candle
light): 0.21's small mips raise alpha, and 0.26's particle pass would draw
pale squares with them (the reason `v021d-particle-alpha` was dropped).

## Comparison with 0.21d (2026-11-18)

Generated poses a set (interiors, roofs, lights, horizon, ground, mode objects,
spawns, four sun views), 0.21d shot once and kept, the port on a quick build
with lighting@7, both at the rig's 0.21 quality settings. Static render
geometry: 51.1 MiB (Protective device) and 51.0 MiB (Team Deathmatch) in every
weather, of the pool's 88.

| Set | Pairs | Flagged | Serious |
| --- | --- | --- | --- |
| day | 96 | 4 | 3 |
| rain | 93 | 13 | 8 |
| evening | 96 | 8 | 5 |

All six projects load with no missing shader. The day sun views match 0.21d's.
What that comparison left open, and where it stands (2026-11-19, the completion pass over released
revision 66: day pack `@3`, weather pack `@3`; candidate views a weather, all six projects and
Fort's and Mamayev's rain loaded headless with no debug break):

- **Rain: the anomaly's liquid was pale white** (`battery_3`, `roof_1_out`): fixed by the
  original forward fog (`v021d-forward-fog@5`): difference from 0.21d 40.9 -> 11.2 and
  28.3 -> 6.1 (9.6 and 6.1 on `@3`).
- **Sunlight indoors** (day `in_18_wall`, evening `in_03_near`): 0.21d's own stale shadow map,
  not the port. Shot in a fresh 0.21d session (one camera a session, kept apart from the
  references), both rooms are unlit as in the port: difference 5.7 and 2.5 there, against
  22.0 and 31.6 between the kept shot and the fresh one. The kept shots were taken after the
  capture route, which leaves 0.21d's sun shadow map stale (as on School's gym wall).
  With 20 s to settle and one camera a session on both sides: 6.3 and 2.8 apart.
- **Anomaly haze**: a port bug, fixed (the particle and material rules above). It is not an
  active state: held 150 s, 0.21d shows it all the time. Share of the frame strongly green
  over the moss, 0.21d / first build / `@3`: rain 30 / 4 / 31% (`horizon_edge_s`), 15 / 7 / 17%
  (`damage_zone_0`); evening 16 / 9 / 17%. The red spores are 0.21d's effect and material;
  how many a frame holds varies (0.4 to 1 times 0.21d's in the views).
- **Mean difference from 0.21d** over the ten-odd views a weather, first build -> `@3`:
  day 13.6 -> 13.3, rain 18.2 -> 9.5, evening 14.1 -> 11.9.
- **Roof metal** (day `in_31_near`): 11.8 from 0.21d on `@3` (20.6 first; 5.8 to 11.8 between runs).
- **Water** (`in_32_wall`, every weather) still differs: 0.21d's water mirrors a bright
  sky and the pillars, the port's neither, at the rig's settings and the owner's. The two
  water programs do the same arithmetic (the reflection cube times 0.25, mixed with the
  screen-space reflection by its alpha); what differs is what the engine binds to them, so
  it is a renderer difference shared by every ported map's water, not a content fix. It is not eye
  adaptation: with 20 s to settle on both sides the views stay 13.3, 7.2 and 12.8 apart.
- `radial_smoke` plays no frame sequence (see the importer rules): the one open content
  difference; no 0.26 material draws its switches with the sequence on.

## The anomaly's liquid pales with distance in rain (2026-12-06)

The owner, 2026-12-06, in rain (`v021d_level_04/rain_ah`, eye -6.08 3.49 18.39, looking along +x):
"blue anomalous goo at a distance starts to look white". The heap 5 m away is teal, the one by the
two round tanks 30 to 35 m away almost white. **0.21d draws the same picture**, and so does native
0.26g on its own Chemical Plant: the port was faithful. The owner chose to leave 0.21d's picture
for this one material ("this one is good", of the liquid fogged once); what ships is at the end.

- **The same view in three builds** (0.21d shot with the kept rig at that eye and direction; the
  port headless on released revision 86 at the owner's settings; native 0.26g's rain project at the
  same place). The far heap, the near heap and the sky above the tanks, sRGB:

  | Build | far heap | near heap | sky |
  | --- | --- | --- | --- |
  | 0.21d | 112 128 136 | 32 52 50 | 176 180 187 |
  | the port | 101 116 123 | 38 48 37 | 160 164 171 |
  | native 0.26g | 86 115 122 | 22 45 49 | 172 189 199 |

  The far heap is 0.63 to 0.73 of its sky in 0.21d and in the port alike. Native 0.26g's heap pales
  as much but towards blue (its fog colour is a blue table, 0.21's rain fog a neutral grey 0.867):
  why it reads as white on the 0.21 map only.
- **What it is.** The liquid is `anomaly/new_material` (`moss.model`, `moss3.model`: Chemical Plant
  only), value for value the same material in 0.21d, 0.26g and the port, its texture the same image
  with the same mips. It is a see-through surface drawn in three passes: the glow
  (`forward_base.ps`, the texture times 0.2, alpha-blended), then the probe light
  (`forward_probe_lighting.ps`) and each light's own (`forward_lighting.ps`) added over it. Every
  one of those programs ends with the fog: the colour mixed towards the fog colour by the fog
  amount, the alpha times what is left. So the fog colour is laid on three times, over a surface
  that is dark by itself. 0.21d's own three programs end the same way, and 0.26g's; the forward
  fog pack keeps that tail and takes only 0.21d's colour and amount.
- **Why rain.** Rain's fog is the nearest and its sun the weakest: fog amount at 35 m 6.4 %
  (13 % at 60 m; `rayleigh_fog_far_distance` 200) against 1.7 % by day (521) and 2.2 % in the
  evening (425), with a sun of 0.16 against 3 and 1.12. By day and in the evening the same three
  layers are there and do not show.
- **What it is not** (each a one-file overlay on the live files, the same two cameras):
  - a LOD: both heaps are LOD0 (distance switching at 100 and 70 m), and LOD1 names the same
    material;
  - the texture: 0.21d's file, the same picture and alpha as 0.26g's in every mip;
  - the glow: with `constant_emissive_multiplier` 0 the near heap loses its green (41 -> 29) and
    the far one stays (108 -> 102);
  - a highlight: with `constant_specular_color` 0 the far heap is 89 103 106 for 92 108 115;
  - the quality settings: the owner's and the rig's give the same heap;
  - a program left with 0.26g's fog: with rain's fog colour made 11 times stronger in red in the
    base programs, green in the probe programs and blue in the light programs, the far heap rises
    by 70, 62 and 63: all three passes run 0.21's block and add about a third each.
- **What ships: the liquid alone, fogged once.** Its material names program families of its own
  (`srp_pixel_shader`, exe patch 221, `client_patch.md` 3.116) for two of its three passes: the
  glow (`forward_base` -> `forward_base_goo_v021d`) and the probe light (`forward_probe_lighting`
  -> `forward_probe_lighting_goo_v021d`), `v021d-chemical-goo-fog-1.json`. The pack
  `v021d-goo-fog@1` (`scripts/v021d-weather/make_goo_fog.py`, from `v021d-forward-fog@5`'s
  files, both pinned) holds them: the two programs those passes ran, with the fog colour 0 in
  Chemical Plant's three scenes, one program a family (`shaders/masks` lists no define for
  them). Both passes are still dimmed by the fog; the light pass keeps its fog colour, so the
  colour is laid on once (once more where a lamp's light reaches the liquid, as before).
  - The owner's view, headless, from the patch `release/build-content` makes of the manifest (it
    holds the material and the two programs): the far heap 101 116 123 -> 65 85 93 in rain and
    61 89 110 -> 45 71 86 in the evening, the near heap as it was. By day, the same three files
    as an overlay: 83 138 157 -> 72 124 136 (day's fog is blue).
  - Nothing else names the two families, and no other file differs: every other see-through
    surface is drawn as 0.21d draws it.
  - A key names one family a stage, so the lighting stage's two passes cannot both be named, and
    the light pass's family would need a program a shadow quality: a mask row added for one
    (`GLOBAL_SHADOWMAP_QUALITY`) was not taken, the game stopped with "cannot find shader".
    Hence the probe pass, not the light pass, is the one renamed.
- **Not taken: every see-through lit surface** (the light programs of the fog pack adding no fog
  colour in all eighteen 0.21 scenes; the owner: "i worry other surfaces would look wrong"). It
  took the far heap a third of the way (82 100 108) and reached the six other such materials of
  the 0.21 maps (`vehicle/azlk_glasses`, `vehicle/interior_fwd`, `vehicle/vaz_2106_glass` on
  Rudnya and School, `decals/decal_spider_web_outdoor` on the Fort and Mamayev Kurgan,
  `props/light/light_emitters_glass_emissive` on Chemical Plant and the Fort,
  `props/kitchen/bottle_fwd` on School) and what players carry that the same programs draw
  (mask and helmet glass, scope lenses, item glass: about sixty native materials). Measured in
  rain as an overlay: a UAZ's windows at 25 m 39 46 51 -> 36 43 48, a car's at 12 m and the
  Fort's cobwebs within the difference of two runs.
