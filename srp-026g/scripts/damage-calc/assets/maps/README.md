# Top-down map images for the 0.26g damage calculator

One orthographic top-down render per map (1536 x 1536 px, webp, 0.10-0.18 m/px).
Each image covers exactly the square frame the in-game HUD minimap uses.
`maps.json` gives the pixel-to-world transform, the maps_dict ids and a 64 x 64
elevation grid for every map.

| key | name | m/px | maps_dict ids |
|---|---|---|---|
| level_01 | Rudnya | 0.1693 | 61-66, 117-119 |
| level_02 | School | 0.1432 | 67-72, 120-122 |
| level_03 | Vostok Radar Station | 0.1302 | 73-78, 123-125 |
| level_04 | Chemical Plant | 0.1497 | 79-84, 126-128 |
| level_05 | Tarakanovsky Fort | 0.1172 | 85-90, 129-131 |
| level_06 | Mamayev Kurgan | 0.1302 | 91-96, 132-134 |
| level_07 | Vector Laboratory | 0.1302 | 97-102, 135-137 |
| level_08 | Cologne | 0.1198 | 103-106, 109, 110, 138-140 |
| v021d_level_03 | Vostok Radar Station (v0.21) | 0.1302 | 166, 152 (ported, live since revision 20) |
| v021d_level_06 | Mamayev Kurgan (v0.21) | 0.1302 | 175, 153 (ported, live since revision 20) |
| v021d_level_01 | Rudnya (v0.21) | 0.1693 | 260, 261 (ported, pack maps-021d-rudnya@4) |
| v021d_level_02 | School (v0.21) | 0.1432 | 174, 176 (ported, pack maps-021d-school-fort@4) |
| v021d_level_05 | Tarakanovsky Fort (v0.21) | 0.1172 | 177, 178 (ported, pack maps-021d-school-fort@4) |
| v021d_level_04 | Chemical Plant (v0.21) | 0.1497 | 266, 267 (ported, pack maps-021d-chemical@1) |
| level_09 | London | 0.1823 | 181-183 (skhid patch 14) |
| v011e_level_03 | Vostok Radar Station (v0.11-skhid) | 0.1302 | 208, 209 (ported, patch 22) |
| v011e_level_04 | Chemical Plant (v0.11) | 0.1823 | 206, 207 (ported, patch 22) |
| v011w_level_03 | Vostok Radar Station (v0.11), day | 0.1302 | 286, 287 (pack v011e-radar-weather@10, 0.11e's own day; v011e_level_03's image) |
| v011w_level_03_evn | Vostok Radar Station (v0.11), evening | 0.1302 | 272, 273 (pack v011e-radar-weather@10; v011e_level_03's image) |
| v011w_level_03_rain | Vostok Radar Station (v0.11), rain | 0.1302 | 274, 275 (pack v011e-radar-weather@10; v011e_level_03's image) |
| v069d_level_01 | Rudnya (v0.69) | 0.1693 | 204, 216, 217 (ported, patch 40) |
| v069d_level_03 | Vostok Radar Station (v0.69) | 0.1302 | 258, 259 (ported, pack vostok-069d@6, patch 75) |
| v069d_level_02 | School (v0.69) | 0.1432 | 256, 299, 257 (ported, pack school-069d@9) |
| v069d_level_08 | Cologne (v0.69) | 0.1198 | 544, 545, 543 (ported, pack cologne-069d@3) |
| v010b_cs_mp_bath | Experimental Pool | 0.0952 | 42 (STALKER port, patch 57; Free for All) |
| v010b_cs_mp_military_1 | Military Warehouses | 0.1843 | 43 (STALKER port, patch 57; Free for All) |
| v010b_cs_training_camp | Training Camp | 0.1038 | 44 (STALKER port, patch 57; Free for All) |
| v010b_cs_mp_firestation | Fire Station | 0.0952 | 39 (STALKER port, pack stalker-maps-2@2; Free for All) |
| v010b_soc_ug_station | Station | 0.1811 | 31 (STALKER port, pack stalker-maps@7; Free for All since 2026-11-21) |
| v032a_level_09 | London (v0.32) | 0.1823 | 181-183, 276-281 (0.32a4 port, pack london-v032@1, in place of level_09) |
| v044a_level_09 | London (v0.42) | 0.1823 | 290-298 (0.44a5 port, pack london-v042@1) |

All weathers and modes of a level share one image. The mode projects differ only
in mode props such as battery racks, containers and charging stations; the
layout is the same.

## Using the transform

Pixel `(px, py)`: (0,0) is the top-left corner of the image, and pixel centres are at +0.5.

    x = posX - size + px * mpp        z = posY + size - py * mpp        mpp = 2*size / 1536

`maps.json` stores this as `pixel_to_world_affine` `[a,b,c,d,e,f]`, with
`x = a*px + b*py + c` and `z = d*px + e*py + f`. Image right is +x and image up
is +z. Distance in metres is `hypot(dx, dz)`. To get the slant distance, add
`dy` from `elevation.heights`: the rows run north (z_max) to south and the
columns run west to east. The grid holds terrain heights, so it does not give
floor heights inside buildings. If the image is displayed scaled, convert the
click position back to the 1536 px image first.

## How the transform was derived

- hud.swf (retail build 2777) defines the frames. The class
  `survarium.controls.Minimap` has a `_minimapProps[project_name] = {size, posX, posY}`
  entry per map, and `setProps` and `updatePlayerPos` place the player at
  `((x - posX + size), (posY - z + size)) * bitmap_width / (2*size)`. The
  engine passes the player position as (x, -z).
- The `levelmap_min/max` values in the level_01/02/04/05 client_projects describe
  the same frames.
- The images are rendered straight into those frames. Each one is a top-down
  z-buffer render of every LOD0 render model in `projects/<level>/day_2/client_project`,
  taken from the pristine `resources.db`. Textures use mip-mapped bilinear
  sampling with vertex-blend layers and alpha test. Shading is Lambert lighting
  from the height map plus cast shadows from a north-west sun.
- Because the render rasterizes world coordinates directly, the scale is exact
  by construction.
- On the native maps, the native minimap's play-area outline is drawn in yellow,
  and ground outside it is dimmed (`minimap_area.py`). The 0.26g bitmaps are
  clear outside the play area (alpha > 0.15); London's fades out in a vignette
  around a more opaque play area (alpha > 0.4); the 0.11e bitmaps are opaque
  with a blurred edge, and their play area is what their drawn light outline
  encloses.
- London (patch 14) and the 0.11e ports (patch 22) have their own minimaps and
  frames in the patch-22 hud.swf (`_minimapProps` / `_levels` keyed by their
  project_name), and their renders use those frames. Their geometry is read
  with the released patches mounted over the 0.26g db (`extract_level.py --patch`).
- The ported 0.21d maps were made with the donor's project_name (`level_01` ... `level_06`), so the game
  showed them on the native levels' HUD bitmaps and frames, and their renders are in those frames. They
  have no outline, because the native bitmaps show the 0.26g layout. Their geometry comes from their
  content packs, with the 0.26g db supplying the rest.
- Rudnya's, School's and Chemical Plant's bitmaps and frames are 0.21d's byte for byte. 0.26g redrew
  Vostok's, the Fort's and Mamayev's for its reworked maps (1.4 %, 31 % and 23 % of the pixels differ) and
  framed the Fort's anew (posX -10 in 0.21d's hud.swf, -1.096 in 0.26g's): under their own frames both
  Fort bitmaps show the same world, and the importer places the 0.21d maps exactly where 0.26's are
  (layout offset 0), so the places were right and the pictures another build's. Since
  `v021d-minimaps-1` those three ports are `v021d_level_03`, `_05`, `_06` by project_name and the HUD
  has 0.21d's own bitmaps and frames for them (`srp-026g/flash/hud`); their renders here stay in the
  native frames they were made in (`world_bounds`), which the Maps tab reads apart from the minimap's.
- The STALKER ports played in Free for All (pack stalker-maps@6, patch 57) have
  their own minimaps and frames in hud.swf, by project_name (`cs_mp_bath`,
  `cs_mp_military_1`, `cs_training_camp`). They have no day_2: their renders are
  of Free for All's own project, `day_8`, the one played, with every listed
  patch over the db. Their bitmaps are clear outside the play area, as the 0.26g
  ones (`minimap_area.kind_of`: alpha).

## Verification

Results are stored in `maps.json -> maps.<key>.verification` and in `check_<key>.json`.

1. **Placed objects (`check_<key>.png`).** The check images plot every object
   from the day_2, day_3 and day_4 projects: respawn points (team 0 cyan,
   team 1 red), battery containers (yellow squares), battery spawners (green)
   and charging stations (magenta). There are 1,869 points across the 13 maps.
   - None of them falls outside its image. They land inside barracks, hangars,
     the bridge and the fort, where you would expect them.
   - Height test: an object must not stand more than 0.5 m above all rendered
     geometry at its pixel.
     - Real transform: 0-2 objects fail per map. Level_04 has 10, and all 10 are
       mode-3 spawners and charging stations or a container standing on mode
       props, which are not in the day_2 render.
     - Deliberately wrong transform, as a control: 4-106 fail per map with z
       mirrored, and 4-44 with a 5 m shift. (London, v011e_level_03 and
       v011e_level_04: 0 fail; controls 52/7/12 mirrored, 9/1/13 shifted.)
     - The STALKER ports (the respawn points of `day_8`: 48, 48 and 53): 0
       fail; controls 14/11/9 mirrored, 12/12/5 shifted. Station (120): 0 fail;
       controls 11 mirrored, 3 shifted.
2. **Native minimap alignment (`align_<key>`).** The developers' own minimap
   bitmaps were compared with the render's building mask while searching scale
   0.95-1.05 and shift ±8 m.
   - The best fit is scale 1.000 ± 0.005 with a shift of 1 m or less on level_01,
     02, 03, 04, 06 and 07.
   - On level_05 (fort) and level_08 (Cologne bridge) the mask metric is weak
     (trench lines, bridge steel), so the best fit landed at the edge of the
     search range. A visual overlay of the native bitmap on the render matches
     the outlines exactly.
   - London and the 0.11e maps: best scale 1.015, 0.995 and 1.005 with shifts of
     0.5, 1.1 and 1.5 m. Their bitmaps are painted rather than block masks, so
     the metric is weaker; a side-by-side of bitmap and render matches.
   - The STALKER ports: Experimental Pool and Military Warehouses fit best at
     scale 1.000 with a shift of 0.5 m (one step of the search). Training Camp
     is a crater with no building blocks: the mask metric is weak and its best
     fit landed at the edge of the search range. Their bitmaps are renders too,
     so the three were also compared as pictures: the bitmap's edges against
     the render's (gradient of the luminance, inside the bitmap's drawn area),
     over the same search. The best fit is scale 1.000 (Training Camp: 1.000
     and 1.005 alike) with a shift of 0.2 m or less, under one bitmap pixel
     (0.29 to 0.55 m); 5 m off, the correlation falls from 0.67-0.74 to 0.30 or
     less.
3. **Measured distance.** The long south building of level_03 measures:
   - 50.05 m from the model vertices,
   - 49.2 m on the render,
   - 49.2 m on the native minimap (0.39 m/px).

## Regenerating

Scripts are in `tools/`. Their working copies are in `../maps-work/`. Run them
with a Python that has pillow, numpy and scipy, for example
`nix build --impure --expr 'with import <nixpkgs>{}; python3.withPackages(p:[p.pillow p.numpy p.scipy])'`.
Always use `python3 -I`.

    DB=/home/sheep/games/Survarium-0.26g-original/Survarium/game/resources.db
    DBGRAB=<skhid-srp>/tools/re-kit/common/dbgrab/target/release/dbgrab
    W=<scratch>/maps-work                       # tools copied here; outputs in $W/out
    # 1. native minimap bitmaps (FFDec export of flash_movies/hud.swf images) -> <scratch>/ex/hud/images
    # 2. raw projects for the check overlays
    $DBGRAB $DB get projects/level_0 $W/db
    # 3. render inputs per level (LOD0 models, materials, diffuse textures as <=256 px PNG; ~60-80 MB each)
    for l in 01 02 03 04 05 06 07 08; do python3 -I extract_level.py $DBGRAB $DB level_$l/day_2 $W/lv/level_$l; done
    PACK=/mnt/hdd/Projects/release-20/packs/maps-021d-7/files
    for l in 03 06; do python3 -I extract_level.py $DBGRAB $DB v021d_level_$l/day_2 $W/lv/v021d_level_$l $PACK; done
    # Rudnya v0.21: the composed content patch includes its School/Fort dependency and the live shared files.
    # Native Rudnya's frame (project_name level_01; layout offset 0). $CONTENT_PATCH comes from release/build-content.
    python3 -I extract_level.py $DBGRAB $DB v021d_level_01/day_2 $W/lv/v021d_level_01 $ALL --patch "$CONTENT_PATCH"
    # School and Tarakanovsky Fort v0.21 (pack maps-021d-school-fort@4): the pack, and the live patches for the
    # ported/v021d files it shares with patch 20
    for l in 02 05; do python3 -I extract_level.py $DBGRAB $DB v021d_level_$l/day_2 $W/lv/v021d_level_$l <packs>/maps-021d-school-fort-4/files $ALL; done
    # Chemical Plant v0.21 (pack maps-021d-chemical@1) the same way: native Chemical Plant's frame (project_name level_04)
    python3 -I extract_level.py $DBGRAB $DB v021d_level_04/day_2 $W/lv/v021d_level_04 <packs>/maps-021d-chemical-1/files $ALL
    # the maps a released patch added (London: patch 14; the 0.11e ports: patch 22) are read with the
    # released patches mounted over the db, as the game does (the highest patch with a file wins)
    PATCHES=$(for n in 12 14 17 19 20 21 22; do printf ' --patch %s' <patches>/resources.db.patch_$n; done)
    for k in level_09 v011e_level_03 v011e_level_04; do python3 -I extract_level.py $DBGRAB $DB $k/day_2 $W/lv/$k $PATCHES; done
    # their raw client_projects (day_2/3/4 as the patches give them) go to $W/db like the stock ones
    # Rudnya (v0.69), from its pack (rudnya-069d) over the db; native Rudnya's frame, minimap and play area
    python3 -I extract_level.py $DBGRAB $DB v069d_level_01/day_2 $W/lv/v069d_level_01 <packs>/rudnya-069d-3/files
    # Vostok Radar Station (v0.69), released in patch 75: every listed patch over the db; native Vostok's
    # frame, minimap and play area; its day_2 and day_4 client_projects (the pack's) go to $W/db; then
    # build_all.py --only, make_json.py --only and play_area.py on it alone, merged into maps.json
    python3 -I extract_level.py $DBGRAB $DB v069d_level_03/day_2 $W/lv/v069d_level_03 $ALL
    # School (v0.69) and Cologne (v0.69) (packs school-069d@9, cologne-069d@3, before their release): a quick
    # build of the manifest (release/build-content <rev> --slow) as the patch after $ALL; native School's
    # and Cologne's frames, minimaps and play areas; their day_2/3/4 client_projects to $W/db; then
    # build_all.py --only, make_json.py --only and play_area.py on them alone, merged into maps.json.
    # Overlay check: School 520 objects, 0 outside, 2 floating (controls 171 mirrored, 82 shifted);
    # Cologne 229, 0 outside, 0 floating (controls 4, 13)
    for k in v069d_level_02 v069d_level_08; do python3 -I extract_level.py $DBGRAB $DB $k/day_2 $W/lv/$k $ALL --patch "$CONTENT_PATCH"; done
    # the STALKER ports played in Free for All (patch 57): that mode's own project, every patch of
    # release/patches.tsv over the db; day_8's raw client_project of each goes to $W/db
    ALL=$(grep -v '^#' <skhid-srp>/release/patches.tsv | cut -f1 | while read n; do printf ' --patch %s' <patches>/$n; done)
    for k in v010b_cs_mp_bath v010b_cs_mp_military_1 v010b_cs_training_camp; do python3 -I extract_level.py $DBGRAB $DB $k/day_8 $W/lv/$k $ALL; done
    # Fire Station (pack stalker-maps-2) the same way, their patch (not yet listed) after $ALL; their bitmaps are FFDec's names in that hud.swf
    # Station the same way (a quick build of its branch as the patch after $ALL); make_json.py --only
    # and play_area.py on it alone, merged into maps.json (its other maps' bitmaps have other FFDec ids in that hud.swf)
    # London (v0.32) (pack london-v032@1): its pack's files over every listed patch; London's bitmap and frame
    python3 -I extract_level.py $DBGRAB $DB v032a_level_09/day_2 $W/lv/v032a_level_09 <packs>/london-v032-1/files $ALL
    # London (v0.42) (pack london-v042@1): its pack's files over every listed patch; its bitmap is the hud
    # movie's source bitmaps/minimap_v044a_level_09.png (0.44a5's own) in London's frame
    python3 -I extract_level.py $DBGRAB $DB v044a_level_09/day_2 $W/lv/v044a_level_09 <packs>/london-v042-1/files $ALL
    # (extract_level.py before 2026-10-19 lost every surface whose name ends in "_", e.g. level_08's moss
    # and ground cover, level_03's terrain_all; all 13 maps were re-rendered with the fix)
    # 4. render + shade + check + webp (~1 min per map)
    python3 -I build_all.py $W <scratch>/maps --hud-images <scratch>/ex/hud/images --rerender
    # 5. checks against the native minimaps, then maps.json
    python3 -I align_check.py $W/out level_03 <hud-images>/976_minimap_base_minimap_base.png 100 $W/out/align_level_03.json   # per native map
    python3 -I measure_building.py level_03 100 14 -42.196 <hud-images>/976_minimap_base_minimap_base.png -28 -73 > $W/out/measure_level_03.json
    python3 -I make_json.py $W <scratch>/maps <skhid-srp>/srp-026g/crates/survarium/src/v026g/maps/table.rs
    # or, to add or redo some maps in an existing maps.json (the patch-added ones need no table.rs):
    python3 -I make_json.py $W <dir with maps.json> - --only level_09 v011e_level_03 v011e_level_04
    python3 -I play_area.py <dir with maps.json>/maps.json <hud-images>   # the play-area crops (the released hud.swf's bitmaps)

The rasterizer was copied from the playable-map-pack's `render_minimap.py`.

## Limits

- Roofs are rendered as roofs, as in a satellite photo, and trees hide some ground.
  Indoor-heavy maps such as level_07 (Vector Laboratory) show the lab's roofs,
  much like the native minimap's dark blocks.
- The elevation grid holds terrain heights only, so floors inside or on top of
  buildings are not in it. The STALKER ports have no terrain model: their grid
  is the top solid surface (no foliage), so a roof counts as ground there.
- The ported maps that are not live (194-201) are not included, nor the STALKER
  ports that are not played (Repair Depot, Depository) or held (Dark Valley,
  Vehicle Station, Sports Center).
