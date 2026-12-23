# Baked ambient occlusion (patch 446)

The large-scale shade of a map (room corners, under ceilings and ledges, behind furniture) comes from the
map's whole static geometry, baked into a grid, the same from every view (#4567). The screen-space passes
of `renderer-026g.md` 5.6 read only the depth image, one surface a pixel: what is off the screen or
behind something nearer is not in it, so their shade changes as the camera moves (#4521, #4562). With a
grid they keep contact scale only.

Tags as in the notes' README: PROVEN (read at the address or in the file given), OBSERVED (seen in a
headless capture), LIKELY, GUESS.

## 1. The geometry

A map's static geometry is its project's `render_visuals[]`
(`projects/<level>/<weather>_<mode>/client_project`): `lib_name`, `position`, `rotation`, `scale`, placed
as `world = (local * scale) * Rx·Ry·Rz + position` (row vectors, the placement the collision is checked
by in `collision_world.md` 5). A model is `models/<lib_name>.model`: `settings` names the surfaces of its
most detailed level (`lod_hierrarchy.LOD0.surfaces`) and their materials
(`material_settings.<surface>.material_name`), `render/<surface>/converted_model` is the mesh (chunk 3 the
vertices, 28 or 32 bytes each, the position first, the texture coordinate's two half floats at 24; chunk
4 the `u16` indices). PROVEN (`crates/ao-bake/src/scene.rs`; 2206 placed models and 2.72 M triangles on
`level_07/day_4`, 1291 and 2.16 M on `v011w_level_03/day_8`).

Not the collision (`collision_objects[]`, what `crates/mapdata` loads): it holds what is never drawn
(clip walls, the bots' and bullets' blockers) and lacks what has no collision, so it is not what the eye
sees. It is as detailed where both exist (a shelf is seven boxes).

What the bake leaves out, by what it is:

- a surface whose material has no `g_stage` (glass and the other blended materials): light passes, and
  panes break. 2984 and 15,163 triangles on the two maps;
- skinned meshes (48 bytes a vertex): they move;
- everything that is no render visual: players, items, grass, particles, artefact containers.

No render visual of the shipped maps moves. A breakable fixture is two visuals at one place, whole and broken, each with
its own texels (section 6.6).

**Where the game draws a surface** is what the bake takes it for (`bvh::Skin`, one test for every ray), by its
G-buffer material (`g_stage.effect`), as `gbuffer_pass.ps` discards:

| The material | A ray passes where |
|---|---|
| no alpha test, `vertex_blend_technique` 0 or 1 | nowhere |
| `use_alpha_test` | the diffuse alpha is under `alpha_ref` |
| `use_olta` (panes in the G-buffer) | the diffuse alpha is under 0.975 |
| technique 2, no alpha test | `w < 0.4` |
| technique 2, alpha test | `w * alpha < alpha_ref` |
| technique 1, alpha test, `alpha_test_consider_vertex_blend` | `1 + (alpha - 1) * w < alpha_ref` |

`w = saturate(pow(|v|, (1 - mask)^2 * falloff) * strength)`: `v` is the vertex colour's alpha (byte 31 of a 32-byte
vertex; a mesh of 28-byte vertices has none and gives its texture coordinate's u), `mask` the red of
`texture_vertex_blended_tiled_mask` at the coordinate turned about (0.5, 0.5) by `constant_tiled_mask_uv_rotation`
DEGREES (0x1DF849: times 1/180, times pi) and scaled by `constant_tiled_mask_uv_scale`, or the diffuse alpha without a
tiled mask. PROVEN (the exe's effect compile 0x1DDD50, the recovered program). Textures are read at the mip level of at
most 256 texels. Until 2026-12-23 technique 2 was not known here: litter, dirt and moss sheets (16 materials on Vector's
`day_4`, none on Radar 0.11's) were whole sheets, and the floor under the parts the game cuts away was black. Such a
sheet, like every other still surface, has texels of its own (section 6.6).

Not decided: `flora/flora_korni_vc` (one surface on Vector) asks for a tiled mask and names none; the bake uses the
diffuse alpha there. The bake prints it as a texture it could not read.

Which side is drawn is the material's `two_sided` (0x135F9B: the G-buffer stage's, over the other stages'): section 2.

## 2. The bake (`crates/ao-bake`)

```
ao-bake --game <game folder>                              the projects it holds
ao-bake --game <game folder> --project level_07/day_4     what it would bake
ao-bake --game <game folder> --project ... --out <folder> <folder>/baked_ao/<project>.aogrid
ao-bake --db <resources.db> --patch <patch> ... --project ... --out <folder>
```

`--game` mounts `resources.db` and every `resources.db.patch_<n>` in their numbers' order, as the game
does; `--db`/`--patch` name the layers themselves (a release's content build: the base and the manifest's
patches). Projects of one geometry and box (a map's weathers) are baked once.

- **The box.** Along x and z the middle nine tenths of the placed models' positions and every spawn
  point, widened by 8 m; in height what the faces reach inside that box, at most 12 m under the lowest
  spawn point and 30 m over the highest. A map's models reach far past where anyone walks (the 0.11
  Radar Station's from -463 to 440 m).
- **The cell** is 0.25 m, larger by centimetres until the grid is within `--budget-mib` (48) of video
  memory: 0.25 m on `level_07` (777 x 101 x 315, 23.6 MiB), 0.29 and 0.31 m on `v011w_level_03`'s `day_4`
  and `day_8` (635 x 119 x 631 and 594 x 135 x 591, 45 MiB).
- **A cell's value.** From its centre, 256 directions spread evenly over the sphere each look for the
  nearest face. One within 1 m closes its direction, one at 2 m or farther leaves it open, a smooth step
  between. A cell on a flat surface has half its directions closed by that surface and is lit in full,
  so the value is twice the open share, at most 1: the share of the ambient light a surface there
  receives. A wall meeting a floor leaves a quarter open, 0.5.
- **Cells inside solids.** A cell most of whose rays meet faces from inside has no meaning of its own,
  and the texture's filter mixes it into the surface beside it: it takes the mean of the cells with a
  meaning around it, three cells deep. The models' winding is the same throughout (the most meshes'
  enclosed volume says which way faces out).
- **For whom a face is there** (`eyes.rs`). A one-sided face is drawn to the eyes on its front only. A pillar's top a
  centimetre under a ceiling faces the ceiling: seen from below the game draws the ceiling through it, so it must not
  close it. A room's wall faces the floor beside it in the same way and must. So each point is looked at for the eyes that
  see it: a face closes a direction for an eye unless that eye looks through the face at that very place (it is on the
  undrawn side, with nothing drawn between). The point's value is the mean over up to 16 of its eyes. Its eyes are the
  ends of its own rays, which pass what is not drawn to someone beyond; an eye can be in the 0.25 m cells that a flood
  from the spawn points reaches (0.25 m clear of faces to the sides, never more than 8 m over a floor), 1.06 m (a
  crouched player's eye) to 3 m over a floor, to a cell. What is over a room's ceiling has not the room's floor: the
  void under a roof has eyes only where it has a floor and the height. Where no face around a point can be looked through (all but about a twentieth of the texels) this is the
  nearest face's value, and the beams' stands unchanged. What a tile keeps for the next project is the value before this
  step: where eyes can be is each project's own.
- **Time.** 93 s for `level_07` (2.7 M triangles, 24.7 M cells, 13.7 M of them near geometry) and
  190 to 220 s for a `v011w_level_03` project on a 24-thread Ryzen 9 5900X. A layer picture
  (`--picture-y <height>`) shows a bake without the game.

## 3. The file (`crates/ao-grid`)

`baked_ao/<level>/<weather>_<mode>.aogrid` in `resources.db`: a 64-byte header (the cells along x, y, z,
the lowest corner, the cell's side, the reach, the geometry's digest) and the layers, z = 0 first, each
run-length packed on its own. Most of a map is open air: `level_07`'s 23.6 M cells are a 2.8 MB file, a
`v011w_level_03` project's 47 M cells 2.7 to 3.0 MB. A file is named by its project; the patch writer
stores files of the same bytes once, so a map's weathers cost one grid.

Projects differ by mode (other props, other spawn points and so another box): `level_07`'s 18 projects
are 6 grids, `v011w_level_03`'s 15 projects 15.

### What a frame draws (`baked_ao::occlusion`, 2026-12-23)

| The scene | Its occlusion | The console, once a map load |
|---|---|---|
| no match's map (the lobby) | the game's own | nothing |
| a map with neither `.aogrid` nor `.aosurf` | the game's own levels | a red line: never baked |
| a baked map with `srp_baked_ao off` | the game's own levels | nothing |
| a baked map whose files are still being read | full light | nothing |
| a baked map, whole | the bake's | nothing |
| the same with a file missing or refused, the surface of other models, the two of different bakes, the render device's or the memory's refusal, or a G-buffer program without the record | full light | a red line: the map, the part, why |

Nothing of the screen's stands in for the bake. Two faults take less than the map: a drawn model that is not the
baked one has the record `ABSENT` on all its surfaces, which is full light, and without the movers' shapes the
things that are not in the bake cast nothing. Each is a red line too (one for each kind of fault: the first model).
`srp_baked_ao_status` says them again. The Settings' row shows a line for a map without a bake, or with a faulty
one, and its switch is off while it does. The lines are `Fault::write`'s; the log has them as well.

## 4. The game (patch 446, `baked_ao.rs`): as built 2026-12-22, before the resolve of section 5

The rule it is built to (the owner, 2026-12-22): on a map with baked data, no occlusion comes from the
screen: "I would expect on to be only". A map has complete baked data or the feature is off for that
map as a whole; nothing fades or falls back inside a map; nothing is guessed.

- **Asked.** `project.insert` of a match's project (the lobby's scenes are no map) asks the resources
  for `baked_ao/<loaded map's name>.aogrid` as raw data (class 3, `vostok::resources::query_data`). The
  callback, on the game's thread, copies the packed bytes into memory of the multithreaded allocator
  and parses them (`ao_grid::Map::parse` walks every layer once, so unpacking cannot fail later).
- **Made.** At the next `ambient.occlusion_applied` the render thread makes an R8 3D texture of each
  grid (`ID3D11Device::CreateTexture3D`, a `com` row) and sends 2 MiB of layers a frame with
  `UpdateSubresource`, each unpacked into one layer's bytes. Then the file's bytes are freed.
- **Read.** `ambient.occlusion_applied` (0x182579) is inside
  `stage_ambient_lighting::apply_ssao_and_height_based_ambient` (0x182530; `renderer-026g.md` 5.5),
  after its pass is applied and before its fill over `accum_diffuse`. The patch binds the grids' views
  at the pixel shader's slots 40 and 41 and writes the pass's constants; the pack `baked-ao` replaces
  the pass's two programs (`shaders/sm_4_0/apply_ssao_and_hba.ps`): the pixel's place in the world from
  `$user$position` and `m_V2W`, a read of the near grid three quarters of a cell out along the
  G-buffer's normal, passing into the far grid over the last 4 m before the near grid's faces.
  `apply_ssao.textures` and `apply_ssao.textures_hba` bind the depth and the normal at the compile.
- **The slot.** A program's textures are a list by slot with room for 64
  (`res_texture_list::res_texture_list` 0x3D8880): a program that names slot 125 stopped the game at
  the effect's compile (OBSERVED). The game's handler sends only its list's non-zero entries, so a slot
  the pass's list leaves empty keeps the view the patch bound.
- **Out along the normal.** Read at the surface itself, the filter mixes in the cells behind it: the
  closed inside of a locker made its door 24 % darker (median of on / off 0.76; 0.90 with the read moved
  out). OBSERVED.
- **No screen-space occlusion.** `ssao.enabled` (0x17D8CD, the occlusion stage's test of the scene
  view's switch): while a grid shades the scene the stage takes its own "occlusion off" way
  (clear_surfaces, none of its programs drawn). The site is reached only with the Ambient occlusion
  setting not Off, and only then does the ambient pass read the grids: Off means off (OBSERVED: mean
  luma equal to no occlusion at all in four views).
- **A map without grids**, or `srp_baked_ao off`: the constants are zero, the program returns the
  screen-space value and the stage runs as it did, for the whole map.

The console's `srp_baked_ao` says what the loaded map has; `off` and `on` switch; `strength <n>` sets
the exponent of the grids' value (1: where today's occlusion shades over a tenth, the grid's factor is
0.64 to 0.78 against today's 0.61 to 0.73 on the Radar Station; the least-squares exponent is 0.95).

Measured (headless, Wine, DXVK, an RTX 3060 Ti): the Radar Station's near grid 45.5 MiB (`nvidia-smi`
+48 MiB for the game), Vector's 23.6 MiB; a patch of wall at the screen's middle has the same factor
with its surroundings in view and zoomed out of view (0.771 and 0.768; 0.902 and 0.904).

## 5. Known wrong in what is built (#4580), and the plan

What the build of 2026-12-22 does not do yet, in the order it is being done:

1. **The grid enters only in the apply pass**, so the occlusion's other readers get the cleared
   "open": the probes' specular (`environment_probe_lighting.ps`), the lights' direction term at Ultra
   (target 29). The bake becomes the occlusion stage's own output: a resolve in the stage writes
   target 21 (visibility) and target 29 (the blocked direction, rgb
   0.5 + 0.08 x strength x the blocked direction in the tangent plane, a 0.16 x strength x the occluded
   share), and the apply pass goes back to the game's program.
2. **The bake's second and third values**: the mean blocked direction (for target 29) and the sky's
   visibility (unlimited reach, for the skylight and the probes' diffuse), in a grid of half the
   resolution beside each openness grid.
3. **Contact scale**: per texel on the static surfaces (a second UV set a model, an atlas rectangle a
   placement, the bake at each texel with the surface's own normal). The grids stay for what has no
   texels: moving things read them at their place. Chosen over a finer grid level, which at 8 to 10 cm
   cannot hold a door jamb's strip as a line (75 to 96 MiB a map for a soft version).
4. **Moving things** cast no shade yet: built since, section 7.

### 5.1 The stage's flow, for the resolve (read 2026-12-22, `stage_ambient_occlusion::execute` 0x17D880)

What the resolve's path has to pass, from the disassembly (not built):

- 0x17D8CD `ssao.enabled`: the scene view's switch; with BL 0 the stage clears its targets (0x17E05D).
- 0x17D92B `ssao.decode_position`: exit `downsample` (0x17D987) skips the half-resolution position.
- 0x17D9B6 `use_ssdo` into EBX (0 scalar, 1 directional), kept at [esp+24h]; the separate SSDO draw
  0x17D9C6..0x17DA15 (`ssao.directional`, exit `end`).
- 0x17DA1A..0x17DAC1 the search: technique (0x17DA44, `ssao.technique`), apply_pass 0x17DA4A,
  `ao_parameters` (0x17DA8B) and the eye ray (the stage's hosts +3Ch and +40h), then the stage's fill
  0x17D260 into target 20 (get_rt 14h; its second argument a vacant holder). A site at 0x17DA1A (`mov eax,[ebp+4]` / `mov edi,[eax+4170h]`, 9 bytes, no relocation)
  with an exit to 0x17DAC6 (`ssao.search`; a baked frame takes it) passes over the whole search with its profile marks (0x5044B9 at
  0x17DA2D, 0x5044C9 at 0x17DAC1) balanced; ESI is 0 at both ends (xor at 0x17D894, again at
  0x17DAA7), EDI is loaded anew at 0x17DAEF.
- 0x17DB20: `r_ssao_use_filtering` (opt+12Eh) off jumps to 0x17DD28, past the filters: the resolve
  must be drawn there too.
- 0x17DB2D..: the temporal flag [esp+14h]; not zero takes the temporal mask (0x17DB44), zero the
  spatial filter at 0x17DBBD (`ssao.spatial`, the effect at stage +20h + 4 x EBX), which draws into
  target 21 and, directional, 29.

## 6. The per-texel carrier: design and state (2026-12-22, in work)

Decided by the owner's rules (no fallbacks, nothing guessed) and the coordinator: static surfaces get
texels of their own; the grids stay for what has none (moving things, grass, blended glass), read at
the thing's place. What follows is what is built, what is designed and not built, and what was read
in the exe for it. Sections 3 to 5 above describe the grids alone and are older than this.

### 6.1 Built in `ao-bake` (tests pass; nothing of it is read by the game yet)

- **The grid file is format 3** (`ao-grid`): each grid has an open volume (the open share of the
  sphere) and a directed volume at twice the cell (the mean open direction, the sky's share). A
  surface of normal n receives `open + 2 * dot(mean, n)`.
- **The stage draw.** Patch 240 has a baked frame (`ao_contact.rs`, `Frame::Baked`): the spatial
  filter's technique 4 (`baked_ao_resolve.ps`, compiled by an added round of each filter effect) is
  the stage's one draw, into target 21 and with SSDO into 29. Sites:
  `ssao.filtering` (the filter path at any
  r_ssao_use_filtering), `ssao.filter_applied` (constants and the volumes' views at t40..t43),
  `ssao_filter_*.textures` (`t_normal`), and patch 240's own. Headless on map 287: loads, draws, the
  same wall patch 0.621 wide and 0.619 zoomed.
- **Charts** (`charts.rs`): a triangle belongs to the axis its normal leans to most; its texels are
  the map's lattice points of that axis under it (`(index + 0.5) * spacing` on the other two
  coordinates), so nothing is unwrapped. A chart is a placed surface's edge-connected triangles of
  one axis and side over distinct points. The map is cut in tiles of 128 finest squares; a tile's
  level (its spacing doubled per level) comes from its distance to the play box: finest within
  `step` (8 m), then doubling at 3, 7, 15... steps. Each tile has a fine rectangle and a coarse one
  two levels up. A less detailed model level's tile reads the detailed level's texels where it lies
  on it (`Tile::from`).
- **Values** (`texels.rs`): fine, the cosine-weighted open share over the surface's shaded normal
  (256 directions, the grids' distance rule); coarse, the blocked directions' mean along the chart's
  two axes and the share of upward directions that reach the sky. Ring points take the value where
  the plane continues onto a surface, else the chart's nearest point; points inside solids take
  their neighbours'.
- **Counts at 5 cm** (`ao-bake --charts 0.05`): Vector `level_07/day_4` 493 k charts, 566 k tiles,
  84 M fine texels in 6 pages of 4096² (48 MiB as BC4), 9.6 M coarse in 1 page; Radar Station
  `v011w_level_03/day_4` 331 k charts, 415 k tiles, 123 M fine in 8 pages (64 MiB), 11.7 M coarse.
  155 k and 94 k tiles read a detailed level's texels (27 M and 30 M texels saved).

### 6.2 Designed, not built

- **The pixel's lookup.** The G-buffer pass writes, for each pixel, the record of the triangle it
  shows into a fourth target (R32_UINT, the patch's own): `chart + 1`, 0 for a draw without texels, all bits
  turned when the triangle's front is seen (section 6.6).
  Every G-buffer pixel program gets `SV_PrimitiveID`, an output `SV_Target3` and one `ld` of a
  buffer at t126 before its `ret` (`shaders/surface_id_pack.py`: 18,266 programs of five families
  edited and checked offline, none refused; agreed order with the glass split on #4569). The exe
  binds, for each draw of `stage_gbuffer::render_models`, the window of the map's triangle records
  that belongs to the drawn surface (`gbuffer.bake_coordinates` 0x1777E6 has the surface instance;
  the draw is `render_indexed(count, 0, 0)`, so the triangle's number is its index in the mesh), and
  nothing for any other draw. The resolve reads the chart's record (axis, tiles), the tile's record
  (level, the rectangles' places in the pages) and the pages.
- **Records.** Triangle: u32. Chart: 4 x u32 (one tile: its places inline; more: the tile table's
  origin, size and first record). Tile: 4 x u32 (fine place and level, fine rectangle, coarse place,
  coarse rectangle).
- **Storage.** A level's projects share nearly all placements (Vector 2204 of 2204 to 2271; Radar
  Station day 1286 of about 1290, evening and rain about 1225 of them). So the unit is a placed
  model's block (its rectangles packed in images of its own, its records block-relative), addressed
  by content and kept in bundles of a few MiB shared by the level's projects; a project's file lists
  its placed models' blocks and where each goes in the pages. The game loads a bundle at a time and
  never holds the pages in its own memory.
- **Matching a drawn surface to the bake.** The project's render visuals are an array in the file's
  order (`simple_game_project` +1E8h, +1ECh; stride 48h; `render_visual` +44h its model holder,
  whose +108h is the render reference). A static instance's surface records (+298h, 64h each, count
  +294h) are its original's surfaces in order (`assign_original` 0x16ED80: record k's +38h is
  `original->surfaces[k]`, original +12Ch); the original's LOD table (+128h) is four counts and, at
  +4, +8, +0Ch, the lists of record indices of LOD 0, 1, 2 (`get_surfaces` 0x16F472..0x16F486). The
  bake names a surface by (visual, LOD, place in the LOD's list); the game checks each one's triangle
  count against the file's; a model that differs has no occlusion (`ABSENT`).
- **No instancing.** `backend::render_indexed_instanced` (0x3C9260) has one caller (0x1CCD06, the
  grass); `r_instancing` has no reader.
- **Not read yet:** the grass's G-buffer effect; which passes besides `render_models` draw with the
  G-buffer's targets bound (decals rebind; the forward `draw_to_gbuffer` decals bind target 13
  alone); the sky's readers.

### 6.3 The files and the game side, as built (2026-12-22; linked into an exe, not yet run)

- **Files** (`ao_grid::surface`): a placed model's block (its surfaces' triangle records, its charts'
  and tiles' records counted from 0, its three images: the received share BC4, the blocked directions
  BC5, the sky BC4); bundles of blocks of about 4 MiB named by their content
  (`baked_ao/store/<id>.aobundle`); a project's index (`baked_ao/<project>.aosurf`: the bundles, and
  for each block its render visual and that visual's position, its bundle and offset, its images'
  places in the pages, its record counts). `ao-bake --texels <spacing> --out <folder>` writes them;
  a block already in the folder's store is not written again.
- **Not among the occluders:** the render visuals the breakable fixtures' patch shows, hides or moves
  (`srp_lamps` in the project: 752 of Vector's 2206, 114 of the Radar Station's 1290) do not occlude: they go when
  they break. Until format 3 they had no texels either; section 6.6 has what they have now.
- **Loading** (`baked_ao.rs` `Texels`, `vostok/baked_surface.rs`): the index is asked with the grids
  at `project.insert`; `gbuffer.targets_set` (the render thread, every frame the G-buffer stage
  draws) checks the project's render visuals against it (count, each block's position, bit for bit),
  makes two texture arrays of 4096² pages (the sky's share, which nothing reads yet, is not sent) and three buffers, and feeds an arrived bundle's blocks,
  2 MiB a frame; `game.tick` asks for the next bundle. One bundle is in the process's memory at a
  time.
- **Drawing.** At `gbuffer.targets_set`, while the map's grids and surface are whole and its scene
  is the one drawn, the patch's R32_UINT target (of the G-buffer's size, cleared to 0) becomes the
  backend's fourth target. `gbuffer.draw` (0x1777F4, every surface `render_models` draws) runs
  `baked_draw_026g.asm`: a table of surface instance to view, two entries a slot; a hit binds the
  view at t126 unless it is the bound one, a miss calls the handler, which finds the instance's
  render visual (the project's visual whose model holder's render instance it is), checks the model
  (each baked surface's place in its level's list is a record of as many triangles) and enters the
  record's view (that of `BAKED` for an occluder without texels, of `MOVER` for what is not in the bake).
  While the first person's models are drawn the table is unpublished and every one of them writes
  `FIRST_PERSON`. `gbuffer.models_drawn` empties the slot. A model that enters the scene
  (`model.added`) has its records' entries forgotten: it may have a freed model's addresses.
- **The resolve** reads the id target at t44 and the tables and pages at t45..t48; a pixel with a
  record takes its values from the pages, any other from the grids. Its place is by the frame's own projection,
  jitter and all. Where the depth's precision puts it a hair past its triangle's last tile, the tile across that
  line is read (the nearest line's, the other axis's, both).
- **A map is whole or absent:** `frame` answers `Baked` only with the grids ready, the surface ready and this
  frame's G-buffer recorded; on a baked map anything less is `Absent`, full light (the table before section 4).

### 6.4 How the rays are cast, and a level's projects in one run (2026-12-23)

`ao-bake --game <folder> --project <a> --project <b> ... --texels 0.05 --out <folder>` bakes a level's
projects one after another.

**Beams** (`beam.rs`). Texels of one 8 by 8 block whose normals are alike cast their rays together: for each
of the 256 directions up to 64 rays walk a tree of eight children a node, AVX2 testing a node's eight boxes
at once against the space the whole beam sweeps. At a leaf each ray is tested by itself, by the scalar
walk's own operations (`bvh.rs`), so its nearest distance is the same to the bit (a test compares the two).
Before its directions a block finds the parts of the tree within reach and over its plane; with none it is
open. A ray that met a face within 2 m is not cast again for the sky. The grids' cells go by eights.

Of two faces at the very same distance (a sheet's two sides) the one towards the ray counts. Before, the walk's
order chose, and it decides whether a point is inside a solid.

Against the bake before (Vector `day_4`, whole map): 13,637 of 91.0 M texels of the received share differ,
5,869 by more than 16 of 255, the most 213, mean 0.003; of the blocked parts and the sky under 0.01 % each.
Those looked at in three models lie buried against other geometry, where the two rules for equal distances
part.

**From project to project** (`reuse.rs`):

- **One box.** The projects of a run share the box that holds each one's (the play box: where the finest
  lattice is, and the near grid's volume), so their lattices are the same.
- **Order.** Each project follows the one whose faces differ least from its own.
- **A tile** of a placed model the project before had too is traced again only when a face that differs is
  within reach of it. Else its values are kept; of its sky, only the rays that met a face that is gone, or
  meet a new one, are cast again (each ray's outcome is kept). With no difference at all nothing is cast.
- **Between runs.** `--past <file>` keeps the last project's rays for the next run. It takes over only what
  has the same box: the same projects, or `--box`. It is written after every project that traced
  something. It names the sources it came from: `build.rs` makes a digest of the crate's `src/*.rs`
  (`ao-bake --rule` prints it), and a file of any other is refused. Nothing is to be raised by hand.
- **Before the first ray** every project of the run is charted and `blocks::pages` checks its blocks, pages and
  video memory. A project over the bounds ends the run there.
- **Grids**: a grid of the same geometry and layout as a project before is written again without a bake.
- **The pack.** `crates/ao-bake/pack.py <pack folder> <version>` writes the manifest over what a run with
  `--out <pack folder>/files` left (one pack for the two levels, `baked-ao-maps`).
- **Threads.** A third of the machine's by default (`--threads`); run it at the lowest priority.

**The look for the eyes** (`eyes.rs`, `Views::look`) is a second pass over the tiles, with its own share done
in the progress lines. A block's points look together, by beams, to the bit as each alone (a test compares the
two): which of them have a face somebody looks through before them, their eyes, and what each eye leaves
closed. What it finds is kept with the tile, with the box of the
eyes found. It is taken over (`Baker::stands`) when no face within reach of the tile changed or became one that is
(or is not) looked through, and along every ray that looks for an eye an eye or a hiding face comes before the first
thing that changed, a face or a block of eye cells (`Views::stand`). By a face that is looked through, no change
may lie between the tile and its eyes either. A bake after another project equals one after none, to the byte: a test,
and samples of both levels.

The proof found two faults, both mended 2026-12-23. A texel beside a chart took its place on the nearest triangle by
bringing the weights inside, which on a long sliver (21 m by 0.1 m) is metres along it: such texels had the shade of
another place, and a change by that place was not within reach of their tile. It now takes the triangle's nearest place.
And of two faces at one place under such a texel the first in the scene's tree counted, which is another tree in
the next project; now the one towards the ray does.

**Buried points.** A point takes its neighbours' value when most of its rays end on the back of a face within
1 m, or it is under 5 % open, *and* no eye sees it along any of its rays. The sides of the faces around it do not
say it: the back of a leaf's card is no solid, and a shut box of two-sided faces is one. Grid cells go by the
same rule. Measured on the samples of Vector and the Radar Station (every 200th and 600th tile):

| | Vector | Radar |
|---|---|---|
| texels called buried by the rays alone | 23.9 % | 9.3 % |
| of them seen by an eye: now their own value | 12 % | 17 % |
| what the neighbours' value was off for those seen by 8 rays or more, mean of 255 | 71 one-sided, 48 two-sided | 60, 38 |
| texels closed all round that no eye sees, over 16 lighter than their own value | 2.3 % | 0.7 % |
| of these with an eye at 2,048 rays in place of 256 | 13 % (over 8 rays: 0.9 %) | 10 % (1.3 %) |

**A texel stands for what eyes see of it.** The rule above alone darkened open floor beside litter (the owner's report of
2026-12-23, `quick-vector3` against the first bake of format 4): a floor point under a leaf that one grazing ray joins to an
eye kept its own dark value, and the 5 cm filter spread it as a round spot over the floor around, where rays cast at each pixel show none.
Under a flat thing up to 5 cm over the floor eyes have 12 % of a point's directions, beside it 58 %.
So where a face lies within two texels of a texel (`Baker::near`), its value is the mean over the points of its
filter footprint: four a texel, a quarter texel to either side of each centre (`Baker::between`), and the texel's own, which
lies on the surface itself. Each is weighted by the filter's
share of the texel there and by the number of its rays on which an eye sees it (`Sight::seen`; the directions go by
their cosine, so that number is the part of the views of the surface). A footprint with no seen point gives no value and the texel is filled from its
neighbours. The same goes for the blocked part and the sky. Each of the five lots has a fifth of the rays, turned from the
others, so a texel costs what it did. The points were half a texel apart at first: a leaf as wide as a texel then covers all of them or has them on its edge. Without the own point the side of a cable (1.9 cm high) had one point, 0.7 mm over the floor, and was black where it is 0.4 open.
What this cannot show is a shade narrower than a texel: the sliver beside a leaf 1 cm over the floor is as wide as the leaf is high.
Vector's floor within 20 cm of a flat thing (65,847 points, weighted by the part of their directions on which an eye sees them), against rays:

| | `quick-vector3` | without the footprints | with them |
|---|---|---|---|
| mean error | 0.030 | 0.031 | 0.025 |
| too dark by more than 0.15 | 1.03 % | 4.34 % | 1.12 % |
| too dark by more than 0.3 | 0.06 % | 1.69 % | 0.04 % |
| too light by more than 0.15 | 4.04 % | 1.22 % | 2.31 % |

**Eyes in hollow things.** A cell that holds a drawn place of a cut face (leaves, wires, a drum of a cut
material) has no eye, and the flood does not go through it. Unlike a wall it keeps no cell beside it free. The
cells fall by 3 % on Vector and 2 % on Radar, the faces looked through by half and by a quarter.

**Less detailed levels.** Their rays pass the backs of faces nearer than two texels, for the sky as well (until
2026-12-23 only within reach, so the sky of such a texel was shut by the very face it had passed). Passing
two-sided faces from either side was tried and is worse: the mean distance of a model's two-sided texels from
its detailed level's grows from 0.100 to 0.135 on Vector and from 0.088 to 0.102 on Radar.

`--sample <n>` bakes every n-th tile and writes the raw values, to time and compare builds; `bake-compare
<folder> <folder> <project>` says how far apart two finished bakes are.

The owner's scope (2026-12-22): Vector Laboratory (`level_07`, 18 projects: six geometries, its weathers
are the same) and the 0.11 Vostok Radar Station (`v011w_level_03`, `_evn`, `_rain`: 15 projects) only.

### 6.5 What was open, from the code (2026-12-22)

- **A drawn model and its placement.** `Surface::of_project` compares the project's render visuals with
  the index: their count and each block's position, bit for bit. `resolve` then takes the visual whose
  model holder's render instance is the drawn instance, and checks every baked surface's place in its
  level's list and its triangle count. Another count or position of the visuals refuses the map's surface as a
  whole; another model is absent alone (`ABSENT`).
- **`SV_PrimitiveID` past a geometry shader.** The case does not exist. `res_effect::apply_pass`
  (0x3D7230) always sets the three stages (vertex 0x3DB270, geometry 0x3DB050, pixel 0x3DAF80), so a pass
  without a geometry shader runs with none; the only geometry program of the game data and the packs is
  `color_grading_lut_blending.gs`, which is no G-buffer pass. PROVEN.
- **Every permutation writes the record.** `surface_id_pack.py` edits and checks each of the 18,266
  programs of the five families as the packs before it leave them, and writes nothing if one is refused.
  Run whole before the glass split (#4569) was in the manifest: none refused. The split changes 996 of
  them: those were edited and checked again, none refused, 6 read back by fxc. The pack over the split's
  programs is still to be built.

### 6.6 Leaves, fences, panes, fixtures: a share for each side (2026-12-23, format 4; built and unit-tested, not yet drawn in a game)

**What was wrong.** Single leaves of the ivy at Vector's (41.8, 22.4, -2.9) were almost black beside lit ones. Two causes:

1. A masked card had no texels and read the half-metre grids along its normal. Such a cell's eight corners and its
   mean direction know nothing of a leaf 5 cm away. Over the surface an eye can see from 1 m or more (hidden area,
   22 % of Vector's and 11 % of the Radar Station's, is not counted), mean error against rays cast at the point:

   | | Vector | Radar |
   |---|---|---|
   | leaves | 0.211 | 0.113 |
   | other cut-out, two-sided (fences) | 0.204 | 0.178 |
   | cut-out, one-sided | 0.121 | 0.121 |
   | solid, two-sided | 0.142 | 0.145 |
   | blended, two-sided | 0.170 | |
   | fixtures | 0.290 | 0.234 |
   | blended glass (the game gives it no occlusion) | 0.120 | 0.085 |
   | grass | 0.068 | 0.048 |

2. The game lights a leaf from both sides, `D(n) + D(-n) * translucency` (0x180980), and
   `apply_ssao_and_hba.ps` then multiplies the sum by one value, the seen side's. The black leaves are seen from below: that side is
   open for 0.01 to 0.23, their other one for 0.36 to 0.96. So the light through the leaf was taken away by what closes the
   side it does not come from. Exact values alone do not mend that.

**Texels.** Every still surface has them. One drawn from both sides has a rectangle for each side, the back's right
below the front's (`BOTH` in its triangles' records). A value for each vertex or card was tried: 0.340 mean error on fences,
whose cards are metres long.

**Which side is seen.** The G-buffer programs write the record with all bits turned where the triangle's front is
seen (`SV_IsFrontFace`; pack `surface-id` 2). The game's own programs turn a two-sided normal by the same register. No channel
of the G-buffer is used. The exe takes a program for good only if its last instruction is that `xor`
(`writes_record`), so the pack's first version is refused in red.

**Two shares.** The stage's target 21 holds A', the more open side's share. A target of the patch's own (R8G8, read at t51)
holds 1 - Af/A' for the seen side and 1 - Ab/A' for the other. An empty slot reads 0: both sides A'. `shaders/two_sides.py` gives each
part of the light its own share in the programs that add the parts: 48 of the probes', 12 of the added ambient lights'
(`t51` must stay free in them). A 0.11 weather's ambient light has the seen side alone, so there target 21 is the seen side's and
t51 zero. The directional occlusion is the seen side's. The game's fill sets its targets itself (0x11D950, by 0x11B650), so the second one
is given as the fill's own third argument, at `ssao.spatial_targets` (0x17DCEE).

**What closes light among leaves.** A leaf ends a ray, like any other face, where its texture is not cut away.
What leaves a leaf's far side is its colour times its translucency times the light that falls on it, and that light has itself been shaded
by the leaves before. Passing a ray by the translucency alone counts the light as white and unshaded. The numbers (mean share received; part
of the surface under 0.05):

| | the leaf ends the ray | passes by translucency | by translucency times colour |
|---|---|---|---|
| Vector, leaves | 0.252; 26.3 % | 0.486; 0.6 % | 0.258; 24.5 % |
| the ivy's view | 0.342; 6.1 % | 0.456; 0.1 % | 0.345; 5.5 % |
| Vector, ground by leaves | 0.527; 15.1 % | 0.601; 7.2 % | 0.529; 14.9 % |
| Radar, leaves | 0.665 | 0.724 | 0.669 |
| Radar, ground by leaves | 0.897 | 0.901 | 0.897 |

With the colour, passing light changes a leaf by 0.006 on the mean, so the plain rule stays. Some leaves deep in a bush are dark by it, and are.

**Panes** in the G-buffer (`use_olta`) have texels. The glass layer draws them in a run of its own, which writes their records too
(`baked_ao::record_panes`), into targets of its own where that run is of another size than the frame.
**Blended glass** gets no occlusion from the game's programs and reads none.

**Fixtures.** Whole and broken are two visuals of two models, so each has its own texels and nothing of the whole one stays on what
stands after it breaks. They do not close light for others (it would stay when they break); their own faces do close it for
themselves (error 0.189 without, 0.030 with). They cast by the mover's shape, and their record says `APART`: they do not take the movers'
shade, or a fixture would be shaded by its own box. Loose pieces are movers.

**Grass** still reads the grids at its place. They do not change with time, so it cannot flicker, whatever the wind does.
Exact data for it would be a value at each blade's root, which is a point of the ground: the ground's own texel there. Not built.

**Ambient occlusion Off** keeps nothing of a map's bake in memory; Low, Medium and High ask for the files again. The console's
`srp_baked_ao off` keeps them, to compare.

**The final bakes** (2026-12-23, `level_07/day_4` in 19 min and `v011w_level_03/day_4` in 32 min, 14 threads, up to 7 GB of
memory). On disk 125 and 185 MB. Against rays at the point:

- Still surfaces that read the grids before: mean error 0.172 before and 0.049 after on Vector (22,276 points), 0.110 and 0.034 on
  Radar (17,881); too dark by more than 0.25 4.8 % and 0.4 % on Vector, 3.6 % and 0.1 % on Radar; too light by more than 0.1
  35.3 % and 10.7 %, 22.1 % and 5.5 %. Breakable fixtures on Vector are better on the mean (0.290, 0.091) but too dark by more
  than 0.25 at 2.9 % of their points, 1.0 % before.
- Surfaces that had texels already, where an eye sees them: newly too dark by more than 0.3 at 21 of 136,164 points on Vector
  (8 of them on `brick_02_s` of `centre_lab_out`) and at none of 42,684 on Radar.

**Video memory.** At most 256 MiB for a map's surface (`MOST_MEMORY`); `blocks::pages` refuses more before the first ray.
A block's images are a power of two wide, so blocks fill a page's columns with no gap (`blocks::in_pages`; rows of
square images left half of every page empty).
Vector 143 MB (10 fine pages, 2 coarse; its other projects up to 145), the Radar Station 182 MB (14 and 2; up to 184), each with its
record tables. Vector's two grids add 5 MB, the second target two bytes a pixel (7 MB at 2560x1440).
`day_4` of the other maps by `--charts 0.05`: 26 to 214 MB, `v021d_level_04` 255 MB. Two are over the bound (256 MiB, 268 MB) and
are not baked: London, `v032a_level_09` 326 MB (27 and 3 pages) and `v044a_level_09` 293 MB (24 and 3). Two ways for them: a
bound of 384 MiB, or a coarser finest texel. Shorter coarse pages are the first thing to try.

## 7. What is not in the bake (compiled and linked 2026-12-23; not yet run in the game)

A player, a corpse, an item, a prop, a door, a breakable lamp has no part in the bake. It casts by its own shape and
pose: the shade on a point is a function of that shape and pose and of the point's place and normal, never of the
view. A mover behind the camera or behind a wall casts as one in sight does. The occlusion stage's search is not
drawn in a baked frame (`ssao.search`).

**The shapes** are stand-ins for the meshes, not the meshes:

- A person: 16 capsules (a radius at each end) on 16 bones, one set for every outfit
  (`ao_grid::movers::PERSON`), fitted by `scripts/mover-shapes/{pose,fit_person}.py` to samples of every outfit's
  mesh. Off the mesh by 10 (feet) to 36 mm (pelvis) rms. Backpacks are not in it. All playable outfits
  share the first 69 bones and their order (475 of 476 models; the other is the stock `base_character_full`).
  A player is one skeleton instance of up to 20 parts, so one set each.
- Any other model: 1 to 6 oriented boxes fitted to its mesh by `ao-bake`'s `mover-shapes`, each following the bone
  that moves its triangles, each with the share of the rays through it that the mesh stops (`solid`).
  `baked_ao/movers.shapes` holds them for every model of the game data (769 KB; 5,648 models, 21,208
  boxes), found by a key of the model's bounds and its surfaces' triangle counts, which the game's model holds
  too. **It is built again when a release changes or adds a model**; a model it lacks casts nothing and is named by its key
  in the log.

**The closed forms** (`shaders/sm_4_0/baked_ao_shapes.h`, `ao_bake::movers`): the cosine-weighted share of the half
sphere that a box closes is its polygon's clipped at the horizon (Lambert's formula), exact; a capsule's is that of
the hull of its two end balls' discs, near exact. Each is multiplied by the bake's rule of distance (full to 1 m,
none from 2 m) at the part's nearest point.

**Counted once:**

- One body: o = (sum of (share x near x solid)^1.35)^(1/1.35). 1 would add parts that hide each other, infinity
  take the largest. Fitted to counted rays of posed people: mean error 0.003 to 0.008, against 0.012 to 0.048 for
  the largest alone and 0.018 to 0.065 for the sum.
- With the bake: the map leaves the share `open` with a mean blocked direction B. Of a body in direction d it still
  loses o x saturate(open - 4 B.d), at most `open`: a body in front of what the wall already closes adds nothing.
- Several bodies: one after another, each takes its share of what is left. Two that cover the same directions
  count too much, by at most the product of the two shares.

**Who receives and casts,** by the pixel's record (target slot 3, section 6.3):

| Pixel | Takes the shade of | Casts |
|---|---|---|
| the map, read from its texels | every mover, each side of a leaf its own | in the bake |
| a fixture, read from its texels | nothing | its shape |
| the map without texels (`BAKED`) | nothing | in the bake |
| a person (its own record) | its own body | its shape |
| item, prop (`MOVER`) | nothing | its shape |
| grass, particles (0) | nothing | nothing |
| glass pane in the G-buffer (its own run), read from its texels | every mover | in the bake |
| hands and held weapon (`FIRST_PERSON`) | nothing | nothing |

A mover is not tested against the walls, so its shade goes only where the bake itself knows what a wall closes: on a surface's own
texels ("Through a thin wall", below). What reads the grids takes none, but a person takes its own body's: no wall is between a
body and itself.

**Its own body, exactly.** A person's draws write a record of their own, `FIRST_PERSON` less the person's number (1 to 64), in place of
`MOVER`: the G-buffer program reads it from the buffer bound for that model instance (`Movers::window`). The list gives the capsules made
from the same instance the same number, and the program compares the two; nothing is judged by distance. A person keeps its number while it is
in the scene (`ao_grid::casting::Bodies`); it is free once a whole list went by without it, and the draws' table forgets every view when it
passes to another. A 65th person in a scene has `MOVER`'s record and takes no shade. A point inside a capsule (cloth
outside the fit) is taken on the capsule's surface.

**Pose and list** (`vostok/movers.rs`). The scene's models are the vector at scene+9B358Ch (`add_model` 0x14FE60,
`remove_model` 0x14FF60, render thread), whether or not the view has them. World matrix instance+14Ch, palette
skeleton+229Ch (inverse bind x bone, 0x15A590): what this frame's G-buffer was drawn with, ragdolls too. The logic makes no bones
for a player whose model no view drew the frame before (`player::mt_draw` 0x247513, its model's instance+110h), and which
players' shade a frame shows is not known when it decides: the frame's camera is set by the camera player's own mt_draw
(0x24754A.. update_camera 0x1F3480), a task beside the others' (`game_world::tick` 0x1F7C90..0x1F7D7F). So every person of the
scene is marked seen every frame, and has every frame's pose. Only its first frame in the scene has none before it. The
cost is the pose of the players no view has: at most what the game does when all of them are in view.

Each frame the list goes into a 512-wide RGBA32F texture at t50 (256 KB, doubled when full): a head for each 64 x 64
pixel tile, then the bodies. It is made in the frame's own run and read there and in the glass layer's. **The cull is safe:** a body is left out of a tile only where its whole share is
provably under 1/512: each part's is at most (r/d)^2, and nothing past 2 m counts. So no tile edge or reach edge can
step by one of 255.
A thing without bones keeps the ball it is culled by from frame to frame (`ao_grid::casting::Still`), under its key and its
world matrix, which are all the ball is made of: one that moved, was broken, scaled or replaced has another matrix or key and is
built anew. A still thing off the screen then costs one test (752 made-up things of four boxes, 640 off the screen: 200 us a
list before, 51 us now, measured on the host).

**Errors, by `mover-check`** (2048 rays a point, the same rule of distance; share of the half sphere, 0 to 1):

| | mean | 95 % | worst |
|---|---|---|---|
| box 0.5 m on a floor | 0.0006 | 0.0021 | 0.005 |
| capsule standing on a floor | 0.0024 | 0.0078 | 0.009 |
| capsule 2 cm off a wall | 0.0011 | 0.0028 | 0.009 |
| capsule 60 cm off a wall | 0.0021 | 0.0045 | 0.006 |
| posed people's meshes, the floor | 0.0031 | 0.0114 | 0.386, under a foot |
| the same, a wall 10 cm off | 0.0078 | 0.0374 | 0.155 |
| the same, a wall 80 cm off | 0.0042 | 0.0185 | 0.032 |
| the same, on the body itself | 0.098 | 0.375 | |

Items against their own mesh, mean error on the floor within 25 cm: rifle 0.009, electric box 0.025, tube lamp 0.013,
cage lamp 0.015, trap 0.006. Touching under them 0.05 to 0.15. The worst found is the battery, a hollow frame of 2.2 x 2.4 x
0.8 m: 0.043 beside it and 0.26 under it, too dark.

The compiled program run outside the game over a list `ao_grid::casting` packed gives the Rust formula to 6e-5; 1,227
instructions, 1,263 executed at a median pixel of that crowded list and 5,298 at the worst. Not timed on a GPU. (Measured before the rule of who receives, which only skips work.)
That rule was run too, on a software D3D11 device, a pixel of each record: the texels take a person and a box, person 5 its own body alone,
every other record nothing, and nothing in the glass layer's run.

**What a hidden player's shade shows.** A standing person takes about 4 % of a floor's ambient light at 1 m, 1.5 % at
1.5 m, nothing at 2 m; sunlight and lamps are not touched. It is there on the visible side of a corner, as a real
one is. The reach is the bake's (`ao-bake`'s distances, in the map's index).

**Through a thin wall** (the proper form: #4591). The formula does not know that a wall stands between. `mover-check --walls`: a person beside a 4 cm
wall of a room 3 m high, and what is taken on the wall's other side, in percent of the whole ambient light; a real person takes
nothing there. Most (mean over the surface within 1.5 m):

| On the far side | 5 cm from the wall | 40 cm | 1 m |
|---|---|---|---|
| the wall's own other face | 0 | 0 | 0 |
| the map's texels: floor | 0.3 (0.1) | 0.1 | 0 |
| ceiling | 0.1 | 0 | 0 |
| facing along the wall | 0.9 (0.1) | 0.2 | 0 |
| facing the wall | 1.1 (0.2) | 0.4 | 0 |
| another person, an item, a prop, grass, a particle, a pane, the map without texels | none | none | none |

The last row is a rule, not the formula: by the formula alone they would take up to 15.7 % (facing the wall, 5 cm; 7.9 at 40 cm). They read
the grids, whose half-metre cells mix both sides of a wall. The price is that these take no shade of a mover on their own side either: a
person who stands beside another, or in grass, leaves none on them. No finer reading of the grids closes it, and neither does the first-order form of what they hold
(open + 3 mean.d): it takes away half the shade of a person who stands on open floor. The proper form tests whether the map lies between the body and the point. A ray a body
to the map's collision pops at a door's edge; a distance map around each body (as a point lamp's shadow) does not, but needs the map's
still triangles within 2 m in a list the program can draw, which the game does not keep outside its own models' batches. It would be a
file or pass of its own: the baked grids and texels stay as they are.

**Without a bake** a map has the game's own occlusion (patch 240's choice), whole, movers with it. In a game without
`movers.shapes` people and things cast nothing on a baked map, and the console says it in red.

The sky's share is baked and has no reader yet: the skylight and the probes' diffuse take the received
share as they took the screen's.
