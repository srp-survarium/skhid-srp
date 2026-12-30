# The scene: what has to be read to draw a map, and how it lies in memory

First round, 2026-12-23: reading and design, no code. Topic of `renderer/AGENTS.md` layer `scene`.
Second round, 2026-12-24: the solid part of `Map` (3.2) is the crate `renderer/scene`. What building it corrected is in the text;
`renderer/map-table` prints the numbers marked "built" for any map.

How to read it:

- An address is in the 0.26g executable (image base 10000h). "note N" is a section of `docs/notes/renderer-026g.md`.
- A number without a source is a count from the game's data: stock `resources.db` and the 89 patches of the local
  full build (up to 199, so more than players have). Rudnya 0.69 is pack `rudnya-069d@14` laid over it: that map left
  the game on 2026-12-12 (`release/content.tsv`, `drop` rows).
- Maps: Vector `level_07`, London 0.32 `v032a_level_09`, Radar Station `level_03`, Rudnya 0.69 `v069d_level_01`,
  each `day_4`. "Largest of all" is over the `day_4` (else the first) variant of 34 projects: 29 levels and 5 lobby scenes.
- Readers: `ao-bake` and `ao-grid` are on the branch of the baked occlusion, not yet on `main`.

## In short

1. The data is small and still. The largest map has 2,206 placed models, 2,139 surfaces, 90.5 MiB of geometry. No model
   placed by a map moves by itself, but for wind and particles. What a frame reads for culling is 57 KB.
2. Textures are the weight: 629 to 1,032 MiB a map with all mips, against the 256 MiB the game allows itself today.
3. The file's own bytes suit WebGPU. Vertices, u16 indices, BC1 and BC3 blocks go to the card as they are.
4. Four crates, two scripts and resource-porter each know parts of these formats, and most kinds have no reader at all. One
   crate, `game-files`, should define each format once.
5. The same surface is placed 1.9 (Rudnya) to 3.6 times (Vector) on the average, and the game draws each placement by itself.
   With an instance table, the 3,414 solid surfaces of Vector's most detailed level are 921 draws (built).

## 1. Every kind of data

"Left" is the work to a typed reader that a renderer can use. S: the format is known, one type and its parser. M: many keys, and
some meaning still to be read in the exe. L: a part of its own.

| Kind | File | Read today by | Read by nobody of ours | Left |
|---|---|---|---|---|
| Placement | `projects/<level>/<variant>/client_project`, `render_visuals[]`: `lib_name`, `position`, `rotation`, `scale` | `ao-bake/src/scene.rs:960` `Scene::load`; `mapdata/src/project.rs:763` `MapData::from_config` (collision objects, not visuals) | `sectors` | S |
| Still models | `models/<lib>.model/settings`; `render/<surface>/export_properties`; `render/<surface>/converted_model` | `scene.rs:586` `load_model`, `:463` `parse_mesh`, `:719` `bounding_box` | tangent, binormal, the colour's RGB, `lod_switching`, `material_settings_1..6` | S |
| Skinned models | `models/<lib>.skinned_model/...` the same, and `skeleton`, `bind_pose` | `scene.rs:849` `skinned_triangles` (positions and one bone, for rigid movers); resource-porter `v069d_skinned.rs`, `skeleton_animation.rs` | normals, weights and UVs as a renderer needs them | S |
| Terrain | A still model with vertex blending. The own effect `g_stage_terrain` (7 textures, 2 constants, note 3.4) is in 29 materials and on none of the four maps; the 0.11 Radar Station has it | as still models | the terrain effect's texture set | S |
| Trees | Still models: `wind_motion` 1, 2 or 3 (852 materials), alpha test, translucency (267). No SpeedTree file is in the archive | as still models; `use_ttranslucency` in `scene.rs:303` `material_of` | the wind's parameters | S |
| Grass | `.veg` beside the project: chunk 0x58 positions, 0x59 normals (float3 each); 0x4D, 0x4E for the editor. Layers in the client object `vegetation` | `scripts/foliage-volumes/foliage_volumes.py`; bots `grass.rs` (a derived file); `resources-db/src/checked.rs:271` walks its files | the placement as the game makes it (section 1.1) | S |
| Decals | client object `decal`; material with stage `decals` (209 materials) | `game-files` `decals.rs` | nothing | done |
| Particles, effects | client object `particle`; `particles/<name>.particle`, 451 files | nobody | all: 3,303 emitters, 23 kinds of action | L |
| Water | material effect `forward_default_simpe_water` (29 materials) on a still model | `ao-bake` leaves it out as not solid | all | M |
| Glass, other blended | stage `forward` (`forward_default` 525 materials, `blend_mode` 0 to 3) | as above | all | M |
| Sky, clouds | client object `environment`: `sky_clouds_*`, `stratosphere_*`; textures 4096x1024 BC3. The dome is code (0x1D1C60) | `game-files` `weather.rs` | 0.21d's, in 64 projects of ports | done |
| Fog, weather, wind, grading, bloom | the same object, 77 to 113 keys a map, 113 distinct on the four; `volume_fog` objects | the same: fog, grading, tone curve, sharpening | bloom, exposure, wind, rain, `volume_fog` | M |
| Sun | `environment`: `sun_position_azimut`, `sun_angle`, `sun_color`, `sun_intensity`, `sun_size`, `sun_shadow_*` | the same: where it stands and its light | `sun_shadow_*` | S |
| Lamps | client object `light` (0x291720, 0x34F940, 0x1BD7F0) | nobody | all | S |
| Breakable lamps | our key `srp_lamps`: intact and broken visuals, loose pieces, by index; lights, ambient lights, particles and probes by place | `game-files` `lamps.rs`; `ao-bake` (which visuals change); the patch in the game, whose code defines the table | the pieces' motion, from outside | done |
| Battery stations | `temporary_render_visuals`, and lights, particles, sounds, wires and moving things with `is_temporary`; a `victory_item_spawn_points` entry names those that are its own | `game-files` `stations.rs` | `temporary_collision_objects`, not the renderer's | done |
| Probes | client object `environment_probe` (0x28F3B0); cube `<texture>.dds` and `<texture>_diffuse.dds` | `game-files` `probes.rs`, `texture.rs` | nothing | done |
| Ambient lights | client object `ambient_light` (0x2907A0, 0x181EB0) | `game-files` `ambient_lights.rs` | nothing | done |
| Ambient volumes | the pass exists (0x182220, note 5.2). No project of the 66 surveyed has an object of that kind | - | nothing to read | - |
| Wires | client object `wire_set` (0x293E90) | nobody | all | S |
| Materials | `material_instances/<name>.material`, 6,735 files, all parsed in the count | `scene.rs:303` `material_of`, `:228` `paint_of` (about ten keys) | the other keys: 178 of `g_stage_default` alone | M (the `materials` note) |
| Textures | `textures/<name>.dds`; `.options` is the build's recipe, not needed | `ao-bake/src/dds.rs`: one mip, decoded on the processor | all mips as blocks, cube, volume, the sRGB byte | S |
| Poses | from outside. Clips: `animations/*.b-spline` with `.bones_names`, 2,546 each; `.skeleton` 88 | resource-porter `skeleton_animation.rs`; `resources-db/src/clips.rs:23` (length only) | not the renderer's | - |
| Weapons, modules | skinned models `models/weapons/...` (2,241 of 3,023). Which module sits where: `crates/weapon-modules`, `weapon-kit` | the kit crates, not the meshes | the meshes, as skinned models | S |
| Camouflage, decals on people | baked at run time into textures from `_aoac` masks and layers (`weapon-camo.md`, `baked-textures.md`) | nobody | the baking pass | M |
| Baked shade | `baked_ao/<project>.aogrid`, `.aosurf`, `movers.shapes`, `.aobundle` | `crates/ao-grid` (`lib.rs`, `surface.rs`, `movers.rs`) | nothing | done |

### 1.1 Facts settled in this round

- **sRGB is a byte in the file, and it counts.** A texture file is the DDS and one more byte (all 16,335 flat BC files
  have exactly one; 12 probe cubes of `ported/v069d_lobby` have none, and the game takes their last texel's byte for it). `on_texture_loaded_res_impl` reads it (0x3BD25F) and drops it from the size (0x3BD273). It chooses the
  view's format: 0x3D0A80 gives BC1 47h or 48h, BC2 4Ah or 4Bh, BC3 4Dh or 4Eh, the second being `_SRGB`; a pooled
  texture has both views and 0x3BD508..0x3BD52D takes one. The option that could switch it off (key 0xAA58F0) is on by
  default: the program sets it to "1" at its start (0x85A9F2, string 0x9DB51C). No command line is needed.
- **The placement of grass can be computed exactly.** `grass_world::initialize` (0x160A90) makes, for each tuft, the
  model, the turn and the scale from three generators (0x2247B24, 0x2247B28, 0x2247B30), each `x = x * 8088405h + 1`,
  value `(x * 100000h >> 32) / 2^20`. The world's constructor sets them to 0 (0x15F974..0x15F986), so each match
  has the same grass. Layer byte +8 turns the tuft to the face's normal, +9 gives the random turn, +0Ch the scale's
  range. The turn's generator runs only for layers that have it, the other two for every tuft; so the layers' order
  matters.
- **A surface without a material is drawn in one grey.** The cook asks for `nomaterial` where the name is empty (0x124758), no archive
  has it, and the surface keeps no material ("material not loaded", 0x1253DB). `get_material_effects` (0x158870) then hands out the engine's
  own: 0.5 in all three targets of the G-buffer, both sides, with a shadow (0x14EA60, 0x1BFD10). The same happens to **every** surface
  of a model whose `material_settings` has another count of entries than the model has surfaces, or lacks one's name (0x123A74..0x123ACC,
  "Incompatible model settings"). In the files that players have (patches to 114) 14 of the 4,707 models that the 292 projects place have such a surface:

  | Seen | Model | Projects |
  |---|---|---|
  | the hills behind the plant, flat grey | `level/04/terrrain_back`: its settings name `initialshadinggroup` where the surface is `walk_`. The Chemical Plant | 18 |
  | the plate of a railway switch and the board of a signal | `ported/v011e/props/railroad/railroad_switch_01`, `railroad_traffic_lights_01`. The 0.11 Chemical Plant | 12 |
  | a part of an empty green lamp | `ported/v021d/props/light/green_lamp_empty`. The 0.21 Chemical Plant | 12 |
  | a burnt beam, from its second level on | `ported/v021d/level/03/arsenal`. The 0.21 Vostok | 10 |
  | four piles of logs in the camp fires | `ported/v010b/ported/cs/training_camp/training_camp_002`. Training Camp | 4 |
  | nothing, 14 to 40 m under the ground | the borders of `level_02` and `level_04`, their 0.21 ports and the 0.11 ones of `level_03` and `level_04` | 93 |
  | nothing, in no level | `level/01/house_2` and its port, a handrail | 30 |

  The change "Every placed model's surface has a material" (`missing-textures.md`, not released) gives each of them the material its authors meant or the one
  beside it. It leaves out only models that no project places.
- **What `is_temporary` marks is not on the map until a battery station needs it.** The project's start passes over such objects (0x285587). When a match of
  the battery mode is ready, `match_time_vi_spawn_rule` goes through the stations it has drawn and puts in what each names: models as `render_<name>` from
  `temporary_render_visuals`, and wires, particles, sounds, lights and moving things (0x2669A0). At its end it takes them away (0x2670D0). 45 of the 292 projects have
  stations, 126 in all. 111 name 3 to 39 things and the project has every one; the other 15, in projects of other modes, name things of which the project has none. 15 models and 12 particles
  that no station names are never seen. Nothing else was found that puts temporary objects in: the project has a function for all at once (0x285620), and no call of it.
- **630 of the 28,379 ambient lights are switched off** (`enabled`), and every frame leaves them out (0x1B7210). No event switches one on, so they are not in the scene.
- **Mesh files have more chunks than the game reads.** Kind 3 is vertices, 4 is indices, and 0x16EA30 asks for these two
  only. Of all 38,464, 4,619 also have 6Eh and 72h, 2,229 6Eh and 71h, 17 6Eh, 16 6Eh to 71h: figures of the port tools' source builds. A reader
  skips them by name, not as "unknown".
- **The layout is stated in the data.** `export_properties.type` and the stride agree in all 2,500 sampled: 0 is 28 bytes,
  2 is 32, 44 is 36, 45 is 40, 46 is 44, 47 is 48. So the type is parsed into an enum and the stride is checked against it.
- **A model's variant is in its name.** `render_model_cook::translate_query` reads the number behind a `[` (0x1232A6..0x1232DC, to byte
  +125h) and the cook then asks for `material_settings_<n>` instead of `material_settings` (0x12399A..0x1239B4). 137 models have such
  tables. A placement asks for one in `visual_name`, and that is the model it gets: the game takes `lib_name` only where there is no
  `visual_name` (0x22C611..0x22C640). London 0.32 `day_4` has 168 such placements, all placements of the archive 4,755 of 301,258; Vector,
  the Radar Station and Rudnya 0.69 none. So a model's id is made of its path and this number.
- **A level's surfaces are a list or a table.** Of a table the game takes the keys (0x124CE3..0x124CFA). `level/01/background/back_chaes`
  and `back_buildings` have one: their surface is `chaessg`, 14 and 12 triangles.
- `is_terrain` and `excluded_surfaces` in `settings` do not occur as strings in the exe: the game does not read them.
- A probe's cube is the key `texture` only (0x28F48D). With that key no probe of any map lacks its file. 44, 29, 30 and 10
  textures are named by a switch that is off, and missing: a reader must ask for a texture only when its switch is on.
- **What is switched on can be missing too, in the files that players have.** `map-table all` over an installed game
  (patches to 114, 2026-12-24) makes a map of 167 of the 292 projects and refuses 125 by the first fault it finds:

  | Asked for by | Not there | Projects |
  |---|---|---|
  | the borders `level/02/level_02_border`, `level/04/level_border` and their 0.21 and 0.11 ports; 0.21's `level/03/arsenal`; `training_camp_002` | a material: a surface's `material_name` is empty, and the game asks for `nomaterial` (0x124751..0x124766) | 87 |
  | `fx/level_5_anomaly/uran_crystals` | its roughness `uran_smap` | 18 |
  | 0.11's `vehicle/common` | its roughness `vehicles_spec` | 20 |

  Two more need no refusal. `tiled/trash/debrisstone_s` and its 0.21 port (46 projects, Vector among them) lack the heights
  `terrain/debrisstone_bump`: the relief is off, and the builder's list says so. The Fresnel `metal_column_05_fmap` goes from 0.04
  to 0.04, so no texture changes it, and none is asked for.
  The local build's data has all of this mended and builds all 292, but those content changes are not released. Its files for the
  heights and for `uran_smap` are the game's own stand-in, a ramp of 16 x 16 texels (0x3BC710), which our relief then follows as the
  game's does. That is a picture nobody made: see open 7.

## 2. Real amounts

| | Vector | London 0.32 | Radar St. | Rudnya 0.69 | Largest of all |
|---|---|---|---|---|---|
| Placed models | 2,206 | 2,104 | 870 | 730 | 2,206 |
| ...non-uniform scale | 45 | 530 | 10 | 257 | |
| ...mirrored, or with a scale of 0 | 0 | 0 | 0 | 0 | 0 of 292 projects |
| Distinct models, by name and set of materials | 325 | 483 | 198 | 285 | 500 |
| ...placed once | 113 | 326 | 102 | 184 | |
| ...with a second level of detail | 120 | 355 | 132 | 217 | |
| Surfaces, all levels | 1,407 | 2,139 | 1,112 | 1,093 | 2,139 |
| Placed surfaces, level 0 | 3,445 | 3,194 | 1,428 | 1,513 | 3,445 |
| Placed surfaces, level 1 / 2 | 1,600 / 471 | 2,250 / 1,023 | 968 / 589 | 1,222 / 504 | |
| Distinct surfaces, level 0, by model and set of materials | 947 | 1,192 | 611 | 785 | |
| Triangles placed, level 0 | 2,721,229 | 3,492,568 | 1,832,140 | 1,335,024 | 3,492,568 |
| Triangles distinct, level 0 | 1,033,864 | 2,278,226 | 853,189 | 727,180 | 2,278,226 |
| Vertices, 28-byte layout | 1,561,462 | 2,647,453 | 1,202,890 | 628,775 | |
| Vertices, 32-byte layout (colour) | 389,282 | 133,216 | 249,398 | 395,958 | |
| Indices (u16) | 3,947,295 | 8,235,951 | 3,582,354 | 2,648,094 | 8,235,951 |
| Geometry, MiB | 61.1 | 90.5 | 46.6 | 33.9 | 90.5 |
| Largest surface: vertices / triangles | 30,584 / 16,373 | 35,001 / 40,686 | 30,808 / 21,876 | 23,196 / 15,632 | 35,003 / 45,991 |
| Level 0 surfaces of 128 triangles or fewer | 248 | 326 | 162 | 189 | |
| Materials (models, decals, grass) | 230 | 316 | 231 | 277 | 323 |
| ...distinct sets of switches | 133 | 104 | 102 | 54 | 133 |
| Textures switched on | 520 | 702 | 565 | 572 | |
| ...all mips, MiB | 688.5 | 1,032.0 | 629.2 | 755.8 | |
| ...mips up to 1024 / 512, MiB | 442 / 118 | 545 / 157 | 451 / 134 | 480 / 129 | |
| ...mips up to 64, MiB | 1.9 | 2.5 | 2.1 | 2.1 | |
| Lamps: point / spot | 15 / 1 | 6 / 32 | 0 / 16 | 0 / 0 | 38 |
| Probes / their cubes / MiB | 73 / 71 / 35.7 | 166 / 157 / 16.3 | 36 / 35 / 13.3 | 70 / 70 / 35.1 | 166 |
| Ambient lights | 64 | 221 | 122 | 288 | 288 |
| Decals / their materials | 2 / 1 | 270 / 44 | 86 / 35 | 16 / 7 | 270 |
| Particle placements / systems | 11 / 1 | 183 / 34 | 31 / 8 | 3 / 1 | 183 |
| Grass layers / tufts | 9 / 7,379 | 3 / 24,421 | 11 / 90,879 | 12 / 28,548 | 15 / 120,000 |
| Wire sets / points | 0 | 16 / 192 | 0 | 5 / 110 | 16 / 462 |
| Volume fogs | 0 | 0 | 0 | 1 | 2 |
| Placed skinned effects | 0 | 23 | 0 | 0 | 23 |

120,000 tufts are on two converted 0.10b maps; of the maps players know, the Radar Station's 90,879 is the most.

Check of the count: 2,206 placed models and 2.72 M triangles on Vector are also what `baked-ao.md` has.

**What of it is in the map (built).** Only surfaces with a solid stage, and each file's bytes once:

| | Vector | London 0.32 | Radar St. | Rudnya 0.69 |
|---|---|---|---|---|
| Placed surfaces, level 0, solid | 3,414 | 3,161 | 1,381 | 1,480 |
| ...their triangles | 2,718,245 | 3,476,676 | 1,821,676 | 1,327,962 |
| ...their draws | 921 | 1,164 | 577 | 756 |
| Shown at level 1 / 2 | 2,806 / 2,745 | 2,844 / 2,752 | 1,241 / 1,100 | 1,439 / 1,170 |
| Rows and draws of the whole list | 5,475 / 1,366 | 6,314 / 2,106 | 2,922 / 1,061 | 2,172 / 1,064 |
| Meshes | 1,333 | 1,989 | 1,050 | 1,032 |
| Vertices / with a colour | 1,948,031 / 389,282 | 2,766,319 / 121,529 | 1,436,056 / 249,398 | 1,019,175 / 393,314 |
| Indices | 3,939,516 | 8,192,601 | 3,538,200 | 2,627,076 |
| Materials | 222 | 258 | 188 | 262 |
| Textures / classes | 500 / 17 | 630 / 17 | 492 / 15 | 542 / 19 |
| Keys and facings: pipelines a pass | 10 | 10 | 7 | 10 |
| All columns, MiB | 61.3 | 90.2 | 46.2 | 33.9 |

Why these are not the numbers above:

- The 31, 33, 47 and 33 other placed surfaces of level 0 are see-through (glass, water, cones, glow). They and their materials and textures
  are not in the map; decals' and grass' materials and textures are not either.
- Textures that no program of `shaders` reads yet (a tint's mask, a relief's heights, a pattern, ...) are not in the map either: up to 10 a
  map. What asks for them is counted as not drawn, by placed surface: on Vector 613 with a pattern of holes, 37 with a detail colour, 31
  with a rim, 12 with a tint, 1 with a relief, 1,326 with wind.
- 45, 119, 17 and 32 mesh files have the bytes of another file.
- "Shown" counts a model without surfaces at a level by those of the level before, which the game draws then
  (3.2); the table above counts what a level names itself.
- London's models were counted without their sets of materials: there are 11 more with them.
- Rudnya's two surfaces more (34 vertices, 26 triangles) were missing in the first count, which had not read the map's own pack for
  them. The rows of vertices, triangles and bytes above are still without them.

The most of each over all 292 projects: 2,280 placed models, 512 models, 2,078 meshes, 285 materials, 668 textures, 2,185 draws, 6,600
rows, 94.3 MiB; over 29 maps, 11 keys and facings.

**Proof.** `map-table` goes over the project a second time, plainly: placed model, level, each surface the level names, its material, its
mesh, with no table in between. On all four maps the triangles of the draw list are the same ones as often at each level: material, order of
the corners, and each corner's place in the world, basis, UV and colour to the bit.

**Textures by format.** All 26,114 files of the archive: BC1 10,047 flat and 2 cubes; BC3 6,288 flat, 9,737 cubes, 1
volume; 32-bit raw 15 flat and 23 volumes; 8-bit raw 1 flat. No BC2, BC4, BC5, BC6H or BC7. Every flat BC file is a
power of two on both sides except two under `environment_probes/`, and all are multiples of 4. The mips of the four maps'
textures stop at 4x4. All 32-bit raw files are BGRA. The largest file is 22.4 MB (raw 4096x1024 with 9 mips, three skies).

**Textures by class** (format, size, mips; sRGB is a view and not a class, section 6):

| | Vector | London 0.32 | Radar St. | Rudnya 0.69 |
|---|---|---|---|---|
| Classes | 18 | 22 | 19 | 20 |
| Largest: BC1 1024², textures | 208 | 232 | 217 | 238 |
| Next: BC3 1024² | 151 | 143 | 159 | 153 |
| Most classes in one material | 4 | 5 | 5 | 5 |
| Distinct sets of classes over the materials | 40 | 48 | 40 | 44 |
| Most textures in one material | 8 | 8 | 8 | 8 |

So a texture array a class is possible within WebGPU (256 layers), and materials fall into 40 to 48 binding groups
and not 230 to 316. It is close: 238 of 256 for the map alone, before players' things. The first version binds by material instead (frame.md 10.1).

**Skinned models:**

| | Models | Surfaces, median / most | Vertices, median / most |
|---|---|---|---|
| Pieces of a character | 477 | 1 / 5 | 1,988 / 7,414 |
| Ported pieces | 287 | 1 / 5 | 1,235 / 57,315 |
| Weapons with 0.69's bodies (`remodel_069`) | 552 | 3 / 11 | 5,451 / 30,576 |

A skeleton has 80 matrix slots (note 2.2). In a match of 20 with all kits made, 30 to 60 skins existed and the whole
vertex pool held 58 to 92 MiB (`client_patch.md`, the table of patch 164). How many are drawn at once was not counted.

## 3. The scene in memory

### 3.1 Principles

- **A thing is an index.** `StillId`, `MovableId`, `ModelId`, `MeshId` (the triangles of a surface), `MaterialId`, `TextureId`,
  `ClassId`, `LightId`, `AmbientLightId`, `ParticlesId`, `ProbeId`, `DecalId`, `TuftId`; `LampId` is a thing that breaks, with light or
  without, and `PieceId` what flies off it. Only a table gives an id, and only of a row it has, so no event can name a thing that is not there. Each is a newtype of `u16` or `u32`. The largest map
  has 2,271 stills and 2,054 meshes, so `u16` is enough for all but `TuftId`. The builder refuses a map that does not fit, by name.
  There is no id for "one surface of one level of a model": what a draw needs of it is its mesh and its material, and either
  is shared by surfaces of other models.
- `StillId` is the index in the project's `render_visuals`. The baked shade and `srp_lamps` name visuals by the same index.
- **Three owners by how often they change:** `Map` (written at loading, then only read), `Changing` (written on an event),
  `Frame<'frame>` (written each frame, from an arena). A pass gets `&Map` and `&Changing`; only the events' function
  gets `&mut Changing`.
- **The draw list is made at loading,** not in a frame: one row for each placed solid surface, sorted by what costs most to change:
  the material's `SurfaceKey`, facing, material, mesh, levels. A run of rows alike in all of these is a group, one instanced draw. A frame gives each
  model that it sees a level, goes through the groups forwards, and keeps the rows whose model has one of the group's levels. At level
  0 that is 3,414 rows in 921 draws on Vector, 3,161 in 1,164 on London (built). The game
  itself instances only grass (0x1CCD06). WebGPU has first-instance in direct draws; in indirect ones it is an optional feature.
- **A surface has a set of levels, not one.** Levels name the same surface again (186 of Rudnya's 285 models do), and a level without
  surfaces is drawn as the one before it. One row with a set of levels says both, so a frame has no rule for it: 5,475 rows on Vector for the
  8,965 placed surfaces that its three levels show.

### 3.2 Still: `Map`

Bytes for Vector / London 0.32, the two largest. Built, in `renderer/scene`:

| Column | Element | Bytes each | Count | Bytes | Read by |
|---|---|---|---|---|---|
| `stills.boxes` | centre and half size in the world, six `f32` columns | 24 | 2,206 / 2,104 | 52 K / 49 K | culling: camera, sun cascades, lamps' shadows |
| `stills.models` | `ModelId` | 2 | same | 4 K / 4 K | choice of level |
| `rules` | a model's rule of levels | 16 | 325 / 483 | 5 K / 8 K | choice of level |
| `stills.world` (card) | 3x4 matrix | 48 | 2,206 / 2,104 | 103 K / 99 K | vertex stage: depth, G-buffer, shadows, forward |
| `draws.groups` | first row, rows, mesh, material, levels, facing, whether the mesh has colours, whether it casts | 16 | 1,366 / 2,106 | 21 K / 33 K | every geometry pass |
| `draws.rows` | `StillId` | 2 | 5,475 / 6,314 | 11 K / 12 K | every geometry pass |
| `geometry.meshes` | first index, index count, first vertex, vertex count | 16 | 1,333 / 1,989 | 21 K / 31 K | every geometry pass |
| `materials.keys` | `SurfaceKey` of `shaders` | 2 | 222 / 258 | 0.4 K / 0.5 K | making the pipelines and the draw list, at loading |
| `materials.numbers` (card) | `SurfaceRow` of `shaders`, as it lies on the card (shaders.md 3.6) | 112 | same | 24 K / 28 K | G-buffer, cuts |
| `materials.textures` | by slot a `TextureId` or none | 44 | same | 10 K / 11 K | making the bindings, at loading |
| `materials.casts` | whether it casts | 1 | same | 0.2 K / 0.3 K | making the draw list |
| `textures` | class, sRGB | 4 | 500 / 630 | 2 K / 2 K | loading, choice of mips |
| `classes` | format, size, mips | 16 | 17 / 17 | 0.3 K | loading |
| `names` | paths of models, meshes, materials and textures | - | all | cold | errors, the debug view |
| Positions (card) | `f32` x 3 | 12 | 1.95 M / 2.77 M | 22.3 M / 31.7 M | depth, shadows, all others |
| Normal, tangent, binormal, UV (card) | 3 x `unorm8x4`, `float16x2` | 16 | same | 29.7 M / 42.2 M | G-buffer, forward; shadows of cut-out surfaces for the UV |
| Colour (card) | `unorm8x4` | 4 | 389 K / 122 K | 1.5 M / 0.5 M | blended materials |
| Indices (card) | `u16` | 2 | 3.94 M / 8.19 M | 7.5 M / 15.6 M | all |
| `ambient.row` (card) | `AmbientRow`: what holds for all of the map | 160 | 1 | 160 | ambient pass |
| `ambient.probes` (card) | `ProbeRow`: axes, reach, cube, by whose formulas | 128 | 73 / 166 | 9 K / 21 K | ambient pass, forward |
| `ambient.ambient_lights` (card) | `AmbientLightRow`: axes, reach, colour, what it does | 128 | 63 / 221 | 8 K / 28 K | ambient pass, forward |
| `ambient.cells` (card) | where a cell's list begins and how many of each kind it has, 8 bytes; a light's row, 4 | | 30 K and 66 K / 136 K and 168 K | 495 K / 1.7 M | all light |
| `ambient.cubes` | the files, and their places in the two arrays | - | 71 / 157 | cold | loading |

Not built yet. The builder counts what a project has of them, by kind, in a list beside the map:

| Column | Element | Bytes each | Count | Bytes | Read by |
|---|---|---|---|---|---|
| `meshes.texel_density` | `f32`, today 0x1C83B0 at load | 4 | 1,333 / 1,989 | 5 K / 8 K | choice of mips |
| `textures.place` | archive, offset, size: the host's, as `scene` knows no archive | 16 | 508 / 640 | 8 K / 10 K | streaming only |
| `lights` (card) | place, direction, colour, range, cone, shadow | 64 to 96 | 16 / 38 | 4 K at most | lamps, their shadows |
| `decals` (card) | inverse box matrix, material, priority | 64 | 2 / 270 | 17 K at most | decal pass |
| `tufts` (card) | place 12, normal 4, turn and scale 4, model and layer 4 | 24 | 7,379 / 24,421 | 173 K / 572 K; Radar St. 2.1 M | grass |
| `tuft_patches` | box and tuft range of a 16 m patch (0x160470) | 32 | by map | | grass culling |

The sizes of lamp and decal rows are of their fields as the exe reads them, padded to 16; the `lights` note
sets the final ones.

- **Hot for the processor** is `boxes` and `models`: 26 bytes a still, 57 KB on Vector, several stills a step with `std::simd`.
- **The boxes hold their vertices, and the files' do not.** The game's box of a model is the model's own joined with those of its surfaces
  (0x1582C0, 0x158630); its middle and outline choose the level (0x16EEC0). The files round them: most meshes stick out by up to
  0.5 mm, `level/07/storage_roof` by 16 mm. Ours is the same box, grown by the vertices and by the rounding of the matrix. So a level can change up to
  that much earlier or later than in the game. The wind is not in the box.
- **Which vertices have a colour.** Those of meshes with one come first, so the colour is a stream only they need, or can be filled up to one
  for all. Filled up it is not yet right: without a colour the game's program takes a second layer's weight from the UV's x (0x1DE124,
  `static_mesh_vertex_input.h`), and `wind_motion` 1 sways where it would bend. That is 3 placed surfaces on Vector
  (`flora/bark_fruit_2_vc` twice, `decals/decal_leaking_alfa_s`), and 18 to 20 surfaces of Vector, the Radar Station and Rudnya that sway. So the group says whether its mesh has a colour, and the
  program must ask.
- **Positions apart from the rest.** A depth or shadow pass then reads 12 bytes a vertex and not 28. The file has them
  together. The split is made when the map is prepared (section 5) and costs nothing at loading.
- **All three basis vectors stay.** The game keeps tangent and binormal as authored and does not rebuild one from the others
  (note 2.2). Packing them would be a difference with a row of its own. The same for smaller positions: 8 bytes instead of 12 would
  save 7.4 MiB on Vector and 10.6 on London, for cracks to be ruled out first. Not proposed now.
- One vertex and one index buffer for a map: 90.5 MiB at most in all, under WebGPU's 256 MiB a buffer and 128 MiB a
  storage binding. Indices stay `u16`: no surface has more than 35,003 vertices.
- Mirrored placements turn the winding (`baked-ao.md` 1). WebGPU has the front face in the pipeline, so it is a part of the sort key.
  No project of the 292 has one. The game likely draws such a model inside out: the state that culls is made once a
  technique (0x3DA4A4, 0x3BF150, 0x3C1B70) and bound with it alone (0x3D727B, 0x3D77A0), and nothing was found that picks it by the placement.

The rule of the levels of detail, as an enum and not three numbers with a type (0x16EEC0, `fov_lod.md`):

```rust
enum LevelRule {
    Distance([Metres; 3]),        // lod_switching.type 0
    ShareOfScreen([Share; 3]),    // lod_switching.type 1
}
```

The numbers are the model's own, or with `default_params` the game's (0x16EF08, table 0xA7A808): 20 / 40 / 240 metres, 0.4 / 0.2 / 0.001 of the
screen. Of 1,482 sampled still models with the key, 997 use the defaults. A missing third number is 240 metres or 0.001
(0x124F99..0x124FB3). A distance is held to the first number first (0x16F2E7..0x16F312), a share to the third first (0x16F2AC..0x16F2D2). That matters for
`level/06/ground_1_3`, whose numbers are 50, 200 and 0.001 m: it has two levels, to 50 and to 200. A level with no surfaces is replaced by the next more
detailed one (0x16F3E6..0x16F40D).

**Past the third number the game leaves it to chance.** The level is 3 there, and 0x16F3E6 reads its count of surfaces from a byte that
nobody writes: the cook writes three counts (0x124E50..0x125044) into memory that is not cleared (0xE4F90, 0x101330). Is the byte 0, the
model is drawn for ever as its last level with surfaces; is it not, the model goes out at that number (0x16F46A). Memory never used before
is 0; a piece that was used and freed has the top byte of a pointer there. So a model can stay on one player's screen and go out on
another's, from one load to the next, and never changes during a match. It shows only with "Distance detail" at Normal, which the preset
Minimal sets, or High: at Maximum, which every other preset and a new profile have, `detail_model` answers level 0 at any distance
(`graphics-options.md`). Proposed: a model never goes out, and past its second number it stays its last level.
A model whose first level names no surface would be drawn with all of its surfaces at any distance (0x16F413..0x16F462). No project places one.

**Decals and weather,** built:

- `Map::decals()`: one row a decal in the order in which they are painted (`draw_priority`, then the file), with its box as a matrix, and one row and its textures a look, which decals share. Vector has 2, London 266 (and 4 without a depth), the Radar Station 86, Rudnya 16. A decal
  that cannot be drawn has a name in the list of what is missing: without a box (116 in 29 of 292 projects), on people or glass only (72 in 18), or with a material without a stage for decals (`level_01`'s `moss_2`, in 18).
- `Map::weather()`: the `environment` object as one row of numbers in the shader's units, a table of 256 angles, three textures, the last picture's row and its cube. Exactly one a project, else an error.
- Of the 292 projects 201 have 0.26g's sky, 27 0.11e's (`srp_renderer_v011w`), and **64 0.21d's, refused as `SkyOf021d`**: they carry keys that 0.26g never reads (`mie_fog_height_falloff`, `rayleigh_fog_color`), and their numbers mean something else.
  54 have a stratosphere, 7 no grading texture. They hold 43 different weathers besides those of 0.21d.

### 3.3 On an event: `Changing`

Built, in `renderer/scene`:

| Column | Element | Bytes for Vector | Written when | Read by |
|---|---|---|---|---|
| `broken` | bit a lamp | 24 | a lamp breaks, or is whole again | which pieces are loose |
| `there.stills` | bit a still | 280 | the same event: the intact visual off, the broken one on; and a station comes into play or goes | culling |
| `there.lights` | bit a light | 8 | the same | lamps |
| `there.ambient_lights` | bit an ambient light | 8 | a lamp breaks, where the glow is an ambient light of its own (`breakable_lamps.md`) | ambient pass |
| `there.particles` | bit an emitter | 8 | a lamp: a torch's flame; a station | particles |
| `there.moving`, `there.wires` | bit a thing | 0 | a station | moving things, wires |
| `there.probes` | bit a probe | 16 | a lamp: the room's probe off, its stand-in without the lamp's light on | ambient pass |
| `pieces` | matrix and box of a loose piece | 72 each, 378 | a lamp: to where it breaks off; then each step of its flight | culling, vertex stage |

Not built, as nothing needs it yet: `movables`, dense rows of model and box, written when a thing is dropped or picked up and when a player joins or dies.

- 752 of Vector's 2,206 visuals belong to its 180 breakable lamps (`baked-ao.md` 6.1). They stand still while they are shown, so they stay
  in `stills`. A loose piece has its model and its first place there, and is itself never shown as a still.
- **548 of these 752 are hidden when a match begins:** 170 broken halves and 378 shards. London has 9, the Radar Station 25, Rudnya none. All are
  in `Map`, and `Changing::at_first` hides them, and so all that waits for a station: 35 models on `level_01/day_3`. So Vector begins with 2,866 surfaces of its 3,414 at level 0, in 800 draws, and 2.09 M triangles.
- **A piece is not a movable.** The table names every piece, so it has a fixed row and an id of the map; a movable comes and goes, and its id needs
  a generation. So no event can move a piece that does not exist, and no event allocates.
- **Proof.** `map-table` reads the project's tables a second time, plainly: for a set of broken lamps and of stations in play it writes down every visual, object and
  piece that is there, without a state. That is held to `Changing` at first, after each lamp or station alone has changed, after it is back, after all have
  changed, and after all are back: 17,350 states over the 292 projects, none different. The triangles of what is there are added up from the files and held to the
  draw list, on the four maps and `level_01/day_3`.
- **A station is in play when the match says so.** `Changing::at_first` has none; the host sends `Station(StationId, InPlay)` for each that the match has drawn
  (the rule's bytes +1DCh, by the same number). So a map of the battery mode without a match shows no station, as the game does.
- **A probe has no share, but a stand-in.** The first draft had an `f32` a probe for the lamp's part of its light. The data does it with two
  probes at one place, one with the lamp and one without (`breakable_lamps.md`): bits are enough.
- **A lamp can become whole again.** A match goes back over its last moments when a message comes late (`breakable_lamps.md`), so the event says which it is now, `Lamp(LampId,
  Condition)`, and not that it broke. A piece's flight is `Piece(PieceId, WorldFromOwn)`. A piece that flies off a whole lamp is an error.
- The maps' data has no door and no other kind of moving object. A new kind of moving thing is a movable.
- One event is one enum value, one function applies it. The baked shade and the shadow caches listen to the same event.
- A `MovableId` is an index with a generation, so an id of a thing that is gone is an error and not another thing.

### 3.4 Each frame: `Frame<'frame>`

| Column | Element | Bytes | Written by | Read by |
|---|---|---|---|---|
| `movables.world`, and the last frame's | 3x4 matrix, twice | 96 a movable | the host, from the game's poses | vertex stage, motion vectors |
| `palettes`, and the last frame's | 80 matrices of 48 bytes, twice | 7,680 a skeleton | the host | vertex stage |
| `visible` | bit a row of `draws.rows`, one line a view | 832 a view (6,314 rows, whole cache lines) | culling | the pass of that view |
| `instances` | `u16` or `u32` a visible draw | 26 K at most a view | culling | vertex stage |
| particles | by emitter | from their note | simulation | particle passes |
| lamps' flicker | `f32` a lamp | 152 | host | lamps |

- The game may leave a palette from an earlier frame in place (note 2.2, 0x24754F..0x247592). The host has to state it: a
  pose is `Fresh` or `Kept`, and `Kept` has no motion.
- Each view's rows start on their own cache line (64 bytes), so views can be culled on different threads.
- Capacities at loading: draws and stills from the map, movables and skeletons from the match's bound. That bound is open 4.

## 4. One reader for all

### 4.1 What there is

| Code | Reads | Used by |
|---|---|---|
| `crates/resources-db` | the archive, the overlay of patches; `checked.rs` walks project, grass, models, materials, textures | server, tools |
| `crates/binary-config-parser` | the config format, into a tree with an owned `String` a key and value | nearly all |
| `crates/mapdata`: `resources.rs` (119 lines), `config.rs`, `library.rs:367` `chunk`, `:382` `face_surfaces`, `project.rs` | its own `Resources` over `resources-db`, collision meshes, the project's objects | bots, server |
| `crates/ao-bake`: `scene.rs:43` `Resources`, models, meshes, materials; `dds.rs` | a second `Resources` over the same, what a bake needs | the bake |
| `scripts/foliage-volumes`, `scripts/content-edit` | `.veg`, configs, in Python | the bots' data, content |
| resource-porter (own repository): `archive.rs`, `binary_config.rs`, `material_conversion.rs`, `skeleton_animation.rs`, `dds_cube.rs`, `dds_bc3.rs` | archive and configs again, other builds' formats | packs |

### 4.2 Proposal: `crates/game-files`

One crate that knows 0.26g's formats and nothing else. No GPU, no file system, no thread, `#![forbid(unsafe_code)]`, builds for
WebAssembly. Not under `renderer/`: the server, the bots and the bake use it too. `renderer/scene` builds the columns of
section 3 from it.

```rust
/// Where bytes come from. The host opens files; this crate never does.
pub trait Files {
    fn stamp(&self, path: &Path) -> Option<Stamp>;                         // size and checksum of the archive's table
    fn read<'b>(&mut self, path: &Path, into: &'b mut Vec<u8>) -> Result<&'b [u8], ReadError>;
}

// One function a format. Each borrows from the bytes and returns a whole value or an error with file and field.
impl<'bytes> Project<'bytes>  { pub fn parse(path: &Path, bytes: &'bytes [u8]) -> Result<Self, ParseError>; }
impl<'bytes> Model<'bytes>    { pub fn parse(..) }     // settings: levels, rule, materials of its surfaces
impl<'bytes> Mesh<'bytes>     { pub fn parse(..) }     // enum of the six layouts, indices proven in range
impl<'bytes> Material<'bytes> { pub fn parse(..) }     // stages as enums, a texture only where its switch is on
impl<'bytes> Texture<'bytes>  { pub fn parse(..) }     // format, shape, sRGB, the range of each mip
impl<'bytes> Grass<'bytes>    { pub fn parse(..) }
impl Particles, Skeleton, Clip, Collision ...
```

- That is the whole API: `Files`, a type and a `parse` a format, one `ParseError` with file, field and fault for all formats. `Config` stays inside: past the crate
  nobody sees a key as a string.
- The config reader works in place. The format allows it: a value is 24 bytes with offsets into the same file. Text is
  windows-1251, so it is borrowed where it is ASCII and converted where not.
- A number may be stored as int or float for the same key (seen in the materials). The reader takes both, in one place.
- An unknown object kind, effect, stage or key is an error with its name (rule 8). The key lists above are the first closed set. Known
  and unused keys are listed as such, so that a count of "read" against "in the file" is a test over the whole archive.

### 4.3 What moves

| Step | From | To | What proves it |
|---|---|---|---|
| 1 | `binary-config-parser` reading (its writer stays) | `game-files::config`, borrowed | the same tree for every config of the archive |
| 2 | `mapdata::resources`, `ao-bake::Resources`, `checked::Files` | one `Files` for `resources_db::Overlay` | the same paths and bytes |
| 3 | `ao-bake`: `parse_mesh`, `skinned_triangles`, `triangle_count`, `bounding_box`, settings, material keys, `dds.rs` | `mesh`, `model`, `material`, `texture` | the bake's scene digest is unchanged on every map |
| 4 | `checked.rs`' own walk | the same types | the same list of files |
| 5 | `mapdata`: `chunk`, `face_surfaces`, the project's objects | `collision`, `project` | `MapData::to_bytes` is the same for every map |
| 6 | `foliage_volumes.py`'s `.veg` | `grass` | the same volumes |
| 7 | resource-porter | takes the crate for 0.26g's side, keeps other builds' formats | its packs byte for byte |

- Interpretation stays with its user: what is an occluder in `ao-bake`, what a bot can walk on in `mapdata`. Only the format moves.
- Step 5 needs care. The bots' grids are named by a digest of `mapdata`'s own source (`crates/mapdata-srchash`), and a change
  there can ask for a rebuild of all bot maps. The digest follows only what a grid's build reaches, and reading the project is meant to be outside it. Run its
  `--diff` before the step; do the step alone.
- The renderer needs steps 1 to 3 only. They come first; 4 to 7 can follow one at a time.

## 5. Loading

### 5.1 What a load reads today's way

| | Vector | London 0.32 | Radar St. |
|---|---|---|---|
| Configs: project, settings, export properties, materials | 2,294 files, 6.3 MiB | 3,400, 9.4 MiB | 1,742, 6.0 MiB |
| Geometry | 1,413 files, 61.6 MiB | 2,140, 94.2 MiB | 1,114, 46.9 MiB |
| Textures named by the materials | 556 files, 729 MiB | 744, 1,099 MiB | 590, 652 MiB |
| Probes | 142 files, 35.7 MiB | 314, 16.3 MiB | 70, 13.3 MiB |
| Files in all | 4,405 | 6,598 | 3,516 |
| Reads when neighbours in the archive are joined | 731 | 835 | 707 |
| ...and gaps up to 64 KiB are read over | 447 | 366 | 460 |

So textures are 88 to 91 % of the bytes. Configs and geometry are 53 to 104 MiB, but 2,900 to 5,500 of the files.
Rudnya 0.69 was read from loose files, so it has no row of joined reads: 3,755 files, 840 MiB.

Files in the archive are not aligned: 99,051 of 222,067 in `resources.db` start at an odd byte. Nothing in it can be used in place as
`f32` or `u32`; every byte is copied once at least. The aim is: once.

### 5.2 The path of a texture

1. The table gives archive, offset, size. `Texture::parse` needs the first 128 bytes and the last one.
2. The host reads the file straight into mapped staging memory. This is the only copy by the processor.
3. The card copies mip by mip into the texture. The mips lie in the file as WebGPU wants them: rows without gaps, largest first.
   WebGPU wants rows of a multiple of 256 bytes, which holds for BC1 from 128 texels, BC3 and raw from 64; the 128-byte header keeps the
   blocks at a legal offset. The smaller mips are 1.9 to
   2.5 MiB of a whole map (up to 64) and are laid out anew by the processor.

Mips are ordered largest first, so the small ones are the file's end: one read of the tail gives a texture that can be drawn. A map
can start with all tails (2.5 MiB) and bring the rest by need. The game streams too (0x154FA0, textures of five mips or more).

### 5.3 The prepared map

All but the textures becomes one block of bytes, by one function:

`prepare(files, level) -> Prepared` : sections, each aligned to 256 bytes, little-endian, no pointers, only ids and offsets.

| Section | Vector | London 0.32 | Radar St. | Rudnya 0.69 |
|---|---|---|---|---|
| Positions | 22.3 MiB | 31.8 | 16.6 | 11.7 |
| Basis and UV | 29.8 | 42.4 | 22.2 | 15.6 |
| Colour | 1.5 | 0.5 | 1.0 | 1.5 |
| Indices | 7.5 | 15.7 | 6.8 | 5.1 |
| Tufts | 0.2 | 0.6 | 2.1 | 0.7 |
| Columns of section 3.2, without materials' rows | under 0.4 | under 0.4 | under 0.4 | under 0.4 |
| Texture places, pipeline list | under 0.1 | under 0.1 | under 0.1 | under 0.1 |

- **Textures are not in it.** They are blocks already, and a copy would cost up to 1 GiB a map. It holds their places in the archives.
- **One file a level, not a variant.** The variants of a level share nearly all: Vector's 18 variants use 357 models, `day_4` alone 325; the
  Radar Station 236 and 198. Geometry, parts, models, materials a level; placement, lamps, probes, grass, sky a variant.
- **On disk**, geometry of every variant: 5 to 96 MiB a level, 1.2 GiB for all 28 levels and the lobby in the archives of this data, 0.8 GiB if a
  surface that several levels use is stored once.
- **Freshness:** the file holds its format's version and the stamp (size, checksum) of every file it was made from. The archive's table
  has both, so the test reads no content. Any difference: it is made again. It is a cache and never a second source.
- **What it saves:** 2,900 to 5,500 small files and their parsing become one read of 34 to 91 MiB that goes to the card as it is. How many
  seconds that is, was not measured (open 1). So the first version calls `prepare` at every load and writes nothing. The file
  comes when a measurement asks for it; the bytes are the same.
- **The pipelines** of a map follow from its materials: 54 to 133 distinct sets of switches on the four maps, before passes are counted. The list is a
  section, so the host builds them while textures load.
- A tool runs `prepare` over every map and variant at a release. There the limits are checked (rules 19 and 25), not at a player's.

### 5.4 In the 32-bit game

Known: with a world in and the old renderer running, 1,061 to 1,095 MiB of address space were free (patch 164's table, Wine and DXVK). A match's video budget for textures is 256 MiB
(`texture_pool.rs:81`).

| Data | Way | Address space |
|---|---|---|
| Archives (`resources.db` alone is larger than 4 GiB) | never mapped whole; plain reads | 0 |
| Prepared map | read in pieces into the staging ring; no view needed | 0 beyond the ring |
| Geometry | staging ring to the card; no copy kept | 0 |
| Textures | staging ring to the card; no copy kept | 0 |
| Staging ring | fixed, 16 MiB. The largest texture of the four maps is 5.6 MB (clouds). A larger mip goes in bands of rows: the raw skies have one of 16 MiB | 16 MiB |
| Columns of section 3 | plain memory | under 1 MiB, Radar Station 3 |

- The 64-bit program may map the prepared file whole; the format allows both.
- What stays on the card is all with a budget: geometry up to 90.5 MiB, probes up to 35.7, textures by the setting. All mips up to 512 are
  118 to 157 MiB, up to 1024 are 442 to 545. So the 256 MiB of today are met with 512 everywhere and larger ones by need.
  What a place reads, and what each way costs: frame.md 10.3.
- When the new renderer is chosen, the old one must not load its textures and buffers as well. That is the boundary's task; the numbers here hold only then.
- wgpu's own use of address space in a 32-bit process is not known (open 2).

## 6. Texture formats

| Shipped | wgpu / WebGPU | Without BC |
|---|---|---|
| BC1, BC3 flat, all mips | `Bc1RgbaUnorm`, `Bc3RgbaUnorm`, each with `Srgb`; feature `texture-compression-bc` | see below |
| BC3 cubes (probes: 256 to 16, diffuse 16) | the same feature | see below |
| BC3 volume, 1 file (`engine/`, 1 MiB) | needs `texture-compression-bc-sliced-3d` | decode it when prepared, for both: 4 times the size |
| Raw 32-bit flat and volume (grading 16³ with 3 mips) | `Bgra8Unorm`, always there | same |
| Raw 8-bit, 1 file (`ui/`) | `R8Unorm`, always there | same |

- **sRGB:** the texture is made in the plain format with the sRGB one as a second view format. So one array holds both, and the material picks the view.
- **Is BC there?** WebGPU promises one of two: BC, or both ETC2 and ASTC. The game itself has nothing but BC1 and BC3,
  so each card it runs on has them, and wgpu 27 always offers the feature on D3D12 (`wgpu-hal/src/dx12/adapter.rs:371`). So for the program: BC is required, and its absence is an error with a clear text, not a second path (rule 2).
- **For the browser on phones and tablets** the blocks have to be changed to ASTC or ETC2 when the map is prepared, by a tool, into a set of
  their own. Decoding to raw instead is 8 times the size for BC1 and 4 for BC3: 1,032 MiB of London would be more than 4 GiB. Not before the browser build is
  begun; nothing in the design depends on it, because `Texture` names its format by an enum.
- No new compression of what the game ships: BC1 and BC3 stay bit for bit.
- The alpha of a probe's cube is a divisor (`(c²).rgb / (c²).a`, note 5.3). Filtering happens on the encoded values, in the game as in
  WebGPU. The new renderer keeps that, or has a row.

WebGPU limits that matter here, defaults: texture side 8,192; array layers 256; 16 sampled textures a stage; 4 bind groups; 256 MiB a buffer; 128 MiB a storage
binding; 8 storage buffers a stage. The largest texture of the archive is 4,096.

## 7. The first map viewer, in order

A marked reader exists and has only to move (section 4.3).

| | Step | Needs | Reader |
|---|---|---|---|
| 1 | Grey geometry, one level of detail, a free camera | archive, config, project, settings, meshes | exists |
| 2 | Diffuse texture, sRGB, alpha test, two sides | material's basic keys, DDS mips as blocks | material keys exist; mips new, small |
| 3 | G-buffer: normal, gloss, fresnel, detail normal, vertex blend | the G-buffer's keys, colour, basis | weights exist; the rest new |
| 4 | Levels of detail, culling, instancing | boxes, `lod_switching` | boxes exist |
| 5 | Sun, its shadow, sky colour, exposure, grading | `environment` | new |
| 6 | Probes, ambient lights | two object kinds, cubes | new, small |
| 7 | Baked shade | `baked_ao/` | exists (`ao-grid`) |
| 8 | Lamps and their shadows | `light` | new, small |
| 9 | Grass, wind | `.veg`, layers, placement of 1.1 | new, small |
| 10 | Decals, wires | two object kinds | new, small |
| 11 | Glass, water, sky dome, fog | forward effects | new |
| 12 | Particles | `.particle` | new, large |
| 13 | A posed character with a gun | skinned mesh, skeleton, a pose | exists in resource-porter |

Steps 1 to 4 can be compared with the old picture's depth, normal and albedo stages, before any light is right. That is the first
point at which a comparison says something. Vector first (most placements), London second (most geometry, 530 odd scales), Radar Station for grass.

## 8. Open

| | Question | What settles it |
|---|---|---|
| 1 | How long the parts of a load take: reading, parsing, upload | a timed run of `prepare` over the four maps on a quiet machine, cold and warm |
| 2 | Address space wgpu and its driver take in a 32-bit process, on D3D12 and Vulkan | a 32-bit test program that uploads London, `VirtualQuery` before and after |
| 3 | Whether the owner takes two of the plan's rows: a model that never goes out, and no grey where a material is missing | the owner |
| 4 | Most skeletons, movables and particles alive in a match | a counter in the game over some recorded matches |
| 5 | Where a surface's flags "drawn" and "casts a sun shadow" (record +44h) come from in the data | their writers, from `on_materials_loaded` 0x1242B0 on |
| 6 | Settled: clouds and stratosphere are read and drawn (frame.md 10.2). No project names a picture of the sun or the moon | - |
| 7 | What players' files lack (1.1): 125 projects are no map until the content is released, and a relief that follows the game's stand-in is nobody's picture | the owner's word: release the mended content, and leave the stand-in heights out of it or not |
| 8 | Whether a mirrored model is inside out in the game (3.2) | one placed in a test map; no map needs it |

## 9. Rows for "Differences"

Moved to the plan with the first picture: models past their last distance (3.2), and what is refused instead of drawn grey (1.1).
