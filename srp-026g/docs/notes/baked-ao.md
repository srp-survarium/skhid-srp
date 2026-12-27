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
(`projects/<level>/<weather>_<mode>/client_project`): `visual_name` or, without it, `lib_name` (0x22C611), `position`, `rotation`, `scale`, placed
as `world = (local * scale) * Rx·Ry·Rz + position` (row vectors, the placement the collision is checked
by in `collision_world.md` 5). A model is `models/<name>.model`: `settings` names the surfaces of its
most detailed level (`lod_hierrarchy.LOD0.surfaces`, a list or a table's keys) and their materials
(`material_settings.<surface>.material_name`; `material_settings_<n>` for a name that ends in `[<n>]`, 0x1232A6), `render/<surface>/converted_model` is the mesh (chunk 3 the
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
| `use_alpha_test` | the diffuse alpha is under `alpha_ref` (0.25 where the material names none, 0x1DEE03) |
| `use_olta` (panes in the G-buffer) | the alpha of `texture_transparency` is under 0.975 |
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

A texture with no name is the game's own `editor/default` (0x3D98F9): so the tiled mask of `flora/flora_korni_vc` on Vector.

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
  nearest face. One within `--full` closes its direction, one at `--reach` or farther leaves it open, a smooth step
  between; section 6.4 has what a closed one gives. A cell on a flat surface has half its directions closed by that surface and is lit in full,
  so the value is twice the open share, at most 1: the share of the ambient light a surface there
  receives. A wall meeting a floor leaves a quarter open, 0.5 and what the two give each other.
- **Cells inside solids.** A cell most of whose rays meet faces from inside has no meaning of its own,
  and the texture's filter mixes it into the surface beside it: it takes the mean of the cells with a
  meaning around it, three cells deep. The models' winding is the same throughout (the most meshes'
  enclosed volume says which way faces out).
- **For whom a face is there**: section 6.4, "Eyes".
- **Time**: section 6.4, "The card". A layer picture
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
| a baked map with "Shade" on Original (`srp_baked_ao off`) | the game's own levels | nothing |
| a baked map whose files are still being read (Ambient occlusion switched on in the match; a load waits, 6.3) | full light | nothing |
| a baked map, whole | the bake's | nothing |
| the same with a file missing or refused, the surface of other models, the two of different bakes, the render device's or the memory's refusal, or a G-buffer program without the record | full light | a red line: the map, the part, why |

Nothing of the screen's stands in for the bake. Two faults take less than the map: a drawn model that is not the
baked one has the record `ABSENT` on all its surfaces, which is full light, and without the movers' shapes the
things that are not in the bake cast nothing. Each is a red line too (one for each kind of fault: the first model).
`srp_baked_ao_status` says them again. The lines are `Fault::write`'s; the log has them as well.

**The player's choice** is Extra effects' "Shade": Baked (the default) or Original, saved as `srp_shade
baked|original` (`graphics-options.md`). The owner, 2026-12-27: "why not have original AO too in the game with its
flaws", "but who want can have it". (The menu had no row for the bake from 2026-12-23 until then.) It switches from
the next frame. `srp_baked_ao off` and `on`, in the console, set the same choice, to compare; the game's next save of
user.cfg writes it. `srp_baked_ao` itself was a saved setting before: the command is registered only after user.cfg
ran, so an old file's line does nothing (the log says "unknown command"), and the next save leaves it out.
Original is the map's program of patch 240 (renderer-026g.md 5.6): the contact occlusion players have had since
revision 76, 0.11e's on the 0.11 weathers, and 0.26g's own only where `ao_radius` is below 0. With it the bake still
loads and stays in video memory.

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

In that build the console's `srp_baked_ao` also took `strength <n>`,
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
  sphere) and a directed volume at twice the cell (the mean open direction; since format 4 also the open share by the
  faces alone, section 6.4). A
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
  two axes and the open share by the faces alone (section 6.4). Ring points take the value where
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
  alone).

### 6.3 The files and the game side, as built (2026-12-22; linked into an exe, not yet run)

- **Files** (`ao_grid::surface`): a placed model's block (its surfaces' triangle records, its charts'
  and tiles' records counted from 0, its four images: the received share BC4, the blocked directions
  BC5, the open share by the faces alone BC4, the received share's tint BC6H); bundles of blocks of about 4 MiB named by their content
  (`baked_ao/store/<id>.aobundle`); a project's index (`baked_ao/<project>.aosurf`: the bundles, and
  for each block its render visual and that visual's position, its bundle and offset, its images'
  places in the pages, its record counts). `ao-bake --texels <spacing> --out <folder>` writes them;
  a block already in the folder's store is not written again.
- **Not among the occluders:** the render visuals the breakable fixtures' patch shows, hides or moves
  (`srp_lamps` in the project: 752 of Vector's 2206, 114 of the Radar Station's 1290) do not occlude: they go when
  they break. Until format 3 they had no texels either; section 6.6 has what they have now.
- **Loading** (`baked_ao.rs` `Texels`, `vostok/baked_surface.rs`): the index is asked with the grids
  when the game asks for the match's project (`game_world.load`, 0x1F8CA0: a live match's, a late
  join's and a replay's). `render.frame_ended` (the render thread, after every frame, the loading
  screen's too) makes three texture arrays of 4096² pages and three buffers, and feeds the blocks of the bundles that came; `game.tick` asks for the
  next ones. While the map loads four bundles are asked for or in the process's memory at a time and
  a frame sends all that came; with the setting switched on in a match, one and 2 MiB a frame. At
  `project.insert` the project's render visuals are checked against the index (count, each block's
  position, bit for bit).
- **The loading screen stays until the bake is whole** (2026-12-23; the owner: "for a first few seconds
  AO didn't load fully and the picture changes, I wonder whther this can happen before loading"). It
  goes down inside the end of the level's own query (on_project_loaded 0x1F8650, on_match_ready
  0x27AA20, set_game_project 0x1F83D0). `resources.query_ready` knows that query by its callback (the
  word 0x9FC054) and, while a file of the bake is on its way or being made a texture, puts it back at
  the end of its thread's finished queries (`vostok::dispatch::Level`): the next dispatch finds it
  again, the others end as always. No time limit: each file asked is answered, a missing one too, and
  a refused file, texture or device is a fault, so the wait ends (the red line, full light as before).
  With Ambient occlusion Off, on a map never baked and at the engine's last dispatch nothing waits. To
  the match it is a load that takes longer: the link is served, 0xDA goes when the level ends, and the
  server lets others in without it after its 30 s (`LOADING_GRACE`, `late_join.rs`). The log says how
  long a level waited: "baked_ao: the level waited for its bake, ms".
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

### 6.4 How a level is baked (2026-12-23)

`ao-bake --game <folder> --project <a> --project <b> ... --texels 0.05 --games <file> --out <folder>` bakes a level's
projects in one run.

**The card.** The rays are traced by the graphics card (`card.rs`, `look.comp`: Vulkan ray queries). A card without them
is refused; nothing else stands in for it. The rule itself is said once more, plainly, ray by ray on the processor
(`look.rs`, `Plain`): the tests hold the card to it, and nothing else uses it.

- **Structures.** The faces are laid out by kind (one-sided or two-sided; those a ray stops at, those it asks the program
  about), each kind sorted by place and cut into runs of 65,536. A run is a structure of its own, a few milliseconds to build.
- **Points.** A lane of the card has a point of its own. A point looked at for its eyes (below) has a group of 32 lanes, which
  find the eyes and share the directions: such a point follows thousands of rays, and one lane took up to 0.2 s for them.
- **Beside a game.** While one of the games named in `--games` runs (`games.rs`: a name a line, `*` for any end, `!` for one that
  does not count) the card gets one piece at a time, as many points as took 5 ms by the last piece's time, and rests after each as
  long as it took. The queue is one for computing alone, at the lowest priority.
- **The same bytes.** Two bakes of `level_07/day_4` on an RTX 3060 Ti gave the same files, one with 6 threads and in part beside
  a game, one with 12 and none. What a point sees hangs on nothing but the point, and threads' results are put in order. Another
  card or driver may build its structures otherwise, and then choose another of two faces at one place.
  *Without `--light` the light's code leaves no trace:* a program without it (`wip/bake-plain`) and today's give the same files of
  `v011w_level_03_evn/evening_4`, and of `level_07/day_4` all but two of 34 million colour texels, 0.1 % apart: one rounding step.
- **Time.** With 6 threads and the card to itself, whole and with the colour: `level_07/day_4` 166 s (the processor's rays before:
  19.6 min), `v011w_level_03_evn/evening_4` 192 s.

**One box.** The projects of a run share the box that holds each one's, so their lattices are the same. Projects that are
the same in all a bake is made of (`Scene::digested`: faces, normals, what they give back, cutting maps, placed models, spawn points) are baked once and their files copied. Nothing is taken over from one
project to a different one.

**A bake and its game data.** That digest is in both files. `ao-bake --game <folder> --check <files>` (`check.rs`) names the
bakes that are not whole (a file or a bundle missing, damaged, or of another format than this build's) and those made of other
data than the game folder's, and of these each model that is another now (its digest is in the index beside its block): it
would be drawn with no occlusion. `pack.py` refuses such a pack.

**Every map, at a release.** `ao-bake --game <folder> --check-game` asks the same of the bakes the game data itself holds, and
that each map version a player can enter has one: the projects of the server's own table of the maps (`maps::played_projects`,
the shooting range's too). The lobby's scenes are none of them: the game draws those without the bake. It also wants
`movers.shapes`, the two resolve programs and the triangle's record in every G-buffer program. Each fault names the map
version, and the runs that mend them are printed, one a level. `release/check-bakes` runs it on the data players will have;
`release.sh` does so in its preflight, and `release/precheck` (`tools/check baked-maps`) on the content of the tree. Projects
with the same placed models, fixtures and spawn points have one scene, loaded once.
*What it does not see:* the resolve program carries no format number, so that it reads this build's format is on the pack
baked-ao; and a bake with the map's own light (`--light`) does not name the lamps it was made with.

**Eyes** (`eyes.rs`, `look.rs`). The nearest face along a direction closes it. The game draws a one-sided face to the eyes
on its front only, so what is nearest need not be what is seen: a pillar's top a centimetre under a ceiling is drawn to no
one below. Where the first face along one of a point's directions is one that an eye looks through somewhere, the point is
looked at for the eyes that see it: a face is there for an eye unless the eye looks through it at that place, and the
point's values are the means over its eyes. That is about 6 % of Vector's points and 3 % of the Radar Station's. Every
other point has what the nearest faces say. Eyes can be in the 0.25 m cells that a flood from the spawn points reaches.

**The footprint** (`texels.rs`). A texel is read by the 5 cm filter, so one point under a leaf would darken the open floor
around it. Where a face lies within √2 texels, a texel is the mean of its own point and four a quarter of a texel off, each
as much as the filter takes of it there and as much as it is open. With nothing open it has no value and its neighbours'
is taken.

**What a closed direction gives** (`look.rs`, `paint.rs`; the owner's report of 2026-12-23: many places darker than
before). A face that closes a direction is lit too and gives a part of that light back. Black, it darkened corners more than
it should. So a closed direction gives the light on the face it meets times what that face gives back: the mean of its
colour in the G-buffer, linear, and for a leaf also what its translucency lets through. A cut-out's colour is averaged by opacity from its 1024-texel level (`Picture::by_opacity`): the
texture's own small levels mix in what is cut away (Vector's roots had 0.74 of their colour, its moss 0.90, five more 0.94 to
0.99). The light on that face is asked for in the same way, `--bounces` times (2). No constant is
in it. A texture that is not read gives nothing back; the bake lists those. On Vector the faces give back 0.12 of the
light, on the Radar Station 0.09, by area.

A material's colour (`Effect::paint`, `Paint::at`; the exe's compiles 0x1DDD50 and, for the ground, 0x1E47C0):

- `constant_diffuse` to the power 2.2 (0x1DFA08) times the diffuse texture. The byte after a texture's picture says whether it is
  stored by the sRGB curve (0x3BD25F): the ground's layers and a bed are not.
- `use_masked_diffuse_color`: where the red of its mask says, that times `constant_diffuse_color_mask_color`, or with its hue turned by
  `constant_diffuse_masked_hue` half turns (0x1DF03C).
- `vertex_blend_technique` 1: always a second texture, repeated `constant_vertex_blended_textures_tile` times as often, where `w` is small.
- The ground: four layers by its mask, and over them a detail texture, by `terrain_blend_mode` 0 half of each, by 1 as an overlay (under a
  half it darkens, over it lightens). All 19 grounds with a detail texture have 1.

Until 2026-12-23 the bake read some of this otherwise. Each now agrees with the crate that reads the files for the renderer
(`game-files`, read apart from this one), surface by surface and material by material, on Vector, both Radar Stations, London 0.32 and
Rudnya. What that changed on `day_4` (evening for 0.11's Radar Station), by the area of its most detailed faces:

| | gives back before (red, green, blue) | now | area changed by over 0.02 | the most of it |
|---|---|---|---|---|
| Vector | 0.133 0.126 0.100 | 0.132 0.125 0.099 | 1 % | factory windows, 1097 m2: 15 % open before, 92 % now |
| Radar Station 0.11 | 0.085 0.088 0.056 | 0.091 0.091 0.061 | 16 % | bark and needles lighter, the ground 0.17 to 0.14, glass open |
| Radar Station | 0.088 0.095 0.059 | 0.082 0.088 0.053 | 11 % | a black material taken for white, 42,643 m2 |
| London 0.32 | 0.159 0.128 0.095 | the same | 0.3 % | vines of another variant 0.054 to 0.083 |
| Rudnya | 0.077 0.080 0.055 | 0.088 0.091 0.066 | 7 % | a background of 59,708 m2 that was missing |

Samples of `day_4` with the colours as read before that, 256 directions a point, the processor's rays (Vector without plants, backgrounds and laboratory
cupboards 730 points, its cupboards 726, vines 284; the Radar Station without plants, terrain and backgrounds 821):

| | black: mean, darker half, under 0.1 | one face | two | three |
|---|---|---|---|---|
| Vector | 0.529, 0.258, 11.6 % | 0.558, 0.298, 8.1 % | 0.559, 0.300, 8.0 % | 0.559, 0.300, 8.0 % |
| its laboratory's cupboards | 0.360, 0.147, 19.7 % | 0.401, 0.193, 15.3 % | 0.403, 0.196, 15.0 % | 0.403, 0.196, 15.0 % |
| its vines | 0.277, 0.048, 46.5 % | 0.291, 0.060, 42.3 % | 0.292, 0.061, 40.9 % | 0.292, 0.061, 40.9 % |
| the Radar Station | 0.561, 0.302, 7.9 % | 0.588, 0.338, 6.6 % | 0.589, 0.340, 6.5 % | |

**What the lights read.** A face stops a lamp's own light whatever it gives back of the light around it. So the coarse
pages and the grids hold the open share by the faces alone as well, and the lights' direction term is bounded by that
(`baked_ao_resolve.ps`, `clear`). It has the place of the sky's share, which nothing read. Formats: grids 4, surface 6.

**The colour of what the faces give back** (surface format 6). The bake follows a red, green and blue beside the brightness,
by the faces' own textures (`Gives::tint`). The brightness is reckoned as before, so the share of the target is to the byte
that of format 5. The coarse pages hold the colour alone, the received share's red, green and blue for a brightness of 1: it
changes slowly, and the fine share has the edges. Of the light on Vector's surfaces 98 % has a red of 0.96 to 1.13 and a blue of
0.75 to 1.02; on the Radar Station's evening 0.99 to 1.18 and 0.75 to 1.00.

- **BC6H** (`bc6h.rs`, half floats, one of the four modes of one line of colours a block), a byte a texel: 16.8 MB a coarse page. A
  card below feature level 11 has no such texture: the map's bake is `Refused::Device`, a red line and full light.
- **In the game.** The resolve reads it at t53 and writes 1 - the seen side's three colours into a target of the patch
  (RGBA16F, given as the fill's fourth), and 1 - the other side's over them into its fourth channel and the last two of the sides'
  target: an empty slot reads 0, the game's own light. The programs of the ambient light read both at t51 and t52
  (`two_sides.py`). `apply_ssao_and_hba.ps` multiplies all of the ambient light by target 21, so it also multiplies by the seen
  side's colour: the probes', the added lights' and a 0.11 weather's alike. A probe's light through a leaf gets the other side's
  over the seen one's before that. Reflections, lamps and the sun do not read it.
- **White as before:** what reads the grids (a thing that moves, grass, the first person). The grids have no colour.

**The map's own light** (`--light`, #4617; the lamps, the sun and the probes by `lights.rs`, baked-light.md). A coarse texel's rays
are also followed over any distance: at each face they meet, the lamps' and the sun's light on it with its shadow and the ambient
lights' that add, times what the face gives back, `--light-faces` faces after one another, and the sky's light where a ray leaves the
map. The coarse page then holds in the tint's place what that makes of the game's ambient light, one page a weather. Direct light
stays the game's. It lies over the finished bake of the same models and distances without it, which `--over` names.

- **The near shade once** (`texels::Light`). The light of a coarse point has lost what stands near it, and the fine share, which
  multiplies it in the game, takes that away once more. So the page holds the light over the received share *of the same points*:
  a near face is in both and goes out. A floor under an even sky with a red wall and a slab 10 cm over it beside that, each fine
  point traced by itself, against the page times the fine share, sums over the floor (`a_near_face_takes_the_light_away_once`): at the
  corner 0.99, under and around the slab 1.02 to 1.04, both 1.00 to 1.01. Without the division 0.84, 0.65 to 0.67 and 0.78. At
  the slab's sharp edge one texel can be off by 0.11: 20 cm points do not follow it.
- **Ambient lights that add are lamps of a kind** (`Lights::placed`). Their authors put light where they wanted it, and a room may have no
  other: Vector's day has 33 of them, 0.22 of all its ambient light. So they stay where they are and are not spread. A place has
  of them what the near faces leave open (`Read::open`), not the received share: what those faces give back of them
  is in the traced light, for each face a ray meets is lit by them too, with the open share the finished bake has there. The received share would
  count the near bounce twice (0.4 % of Vector's light). The ones that tint change the probes' light alone and go with it (they take it to 0.98).
  The card has them as shapes and one change with the height (`CardPlaced`, `CardHeight`; `placed_on` in `look.comp`).
- **0.11's sum** (`shine.rs`, `Over`). A 0.11 weather adds the sun and the rest of a place's light by their square roots, so a
  sunlit wall is brighter than the two together. The face a ray meets gives back what the sun and the lamps make of the game's
  ambient light on it: sum(lamps + A k, sun) - A k. A is `Lights::ambient` on the side the sun shines on, one a face (the square of
  the mean root over places 2 m apart, at most 36), and k the shade on it at the very place the ray meets.
  - *The shade* (`Shade`) is that of a finished bake without the map's light, which `--over` names and which has to be of the same
    models and distances: k is the received share times its tint there, read through the bake's own tables as the pixel
    program reads them (`verify.rs`, `Model::read`; `shade` in `look.comp`), so a face gives back the game's own sum. The share is in the
    fine pages alone: the coarse ones hold what the faces leave open without what they give back (the ambient lights' k), and the tint. A ray that
    has met a face knows the face and the place: the face's record leads to its chart, and the place along the chart's axes is the
    place in it. On the card that takes the tables, the share's packed blocks and the tint's texels, 271 MB for the Radar
    Station's evening, and A with the records 34 more; reading the bake and reckoning A takes 3 s on two threads. The shade is read only
    where the sun shines.
  - *No bounce twice.* The probes' pictures in A hold bounced light, so A k itself is taken off again: the rays go on and bring that
    light. What is left of A is only how much brighter it makes the sun, 2 sqrt(sun (lamps + A k)). In the shade, by lamps alone and
    in a plain sum (all of 0.26g's weathers) A changes nothing. What the ambient lights add of A k is given back beside that. A hall with a hole in its
    roof (`the_ambient_light_is_in_what_the_sun_gives_and_not_counted_itself`): the shade gets nothing of A, and what comes to
    the ceiling over three faces is more by exactly what a sunlit place is. A sunlit corner of a floor and a red wall, where a
    little over half of A comes (`a_sunlit_corner_gives_back_the_games_own_sum_with_its_shade`): what a ray brings from it is the
    game's own sum within 0.5 %, by the plain rule and on the card, where A with no shade gives 1.3 times too much.
  - *Where it is off.* The bake it lies over has the even light's tint, the one that is made has the traced light in its place: k is
    the finished bake's. For `alone` A stands for the traced light that will be in its place.
  - *How much.* A is much: the Radar Station's sun is weak beside its ambient light. On its evening a sunlit place has 0.12 of the sun
    and 0.36 of A (green, the middle of 340,000 places, one to 2 m2), and gives back 4.5 times what the sun alone would (3.6 to 6.4
    for eight tenths of them), 4.3 times in all; `v011w_level_03/day_4` 3.0 times, by the faces' middles. The shade is little there: what
    stands near a place mostly takes the sun from it too, so k is over 0.96 at nine tenths of the sunlit places. With no shade 3 %
    of them would give back over 1.05 times too much, 1.2 % over 1.1 and 0.07 % over 1.3.
- **What it does to a map** (`spread`, over b1's bake; about 25,000 places an eye sees by the plain rule, one to 4 m2; the ambient light as
  drawn over b1's):

  | | Vector `level_07/day_4` | Radar Station `v011w_level_03_evn/evening_4` |
  |---|---|---|
  | darkest hundredth and tenth, at most | 0.61, 0.80 | 0.70, 0.85 |
  | middle place | 0.97 | 0.99 |
  | brightest tenth and hundredth, at least | 1.26, 2.33 | 1.24, 1.77 |
  | under 0.2 | none | none |
  | places that see no sky, all together | 0.97 | 0.97 |
  | all light; of the places under 0.15 in b1 | 1.00; 0.98 | 1.00; 1.03 |
  | of the probes' light, from nowhere | 0.40 | 0.69 |

  The finished bake of Vector, read as the game does at the same places: 0.61, 0.80, 0.97, 1.20, 1.83, and 0.95 where no sky is seen. Its texels are
  20 cm wide, so the brightest hundredth is less bright than at single points. The Radar's: 0.71, 0.86, 0.99, 1.23, 1.69 and 0.97.
  Traced again at every fourth pixel of the 18 views, each view as a whole is within 0.02 of its file; off by over a quarter are 1.8 % of the
  pixels on Vector and 1.2 % on the Radar: small lit patches a texel blurs, and the dark bands below.
  Two faces after one another give 0.997 of the light three do, one gives 0.97, and four change nothing.
- **One sky a map.** 0.26g's clouds are seen through dust that thins over `mie_fog_base_height`, so the sky is another for a
  place over that. `Shine::of` refuses a map with a face over it. None has: Vector's faces end at 38 m and its evening's sky changes over 75 m, and 0.11's clouds have no dust.
- **Projects with no light of their own yet.** 94 of 292 have another build's sky, marked by its `mie_fog_base_height`, which `Sky::load`
  refuses: all of `v021d_level_01` to `_06`, `v032a_level_09`, `v044a_level_09` and `v069d_shooting_range`. 10 more place things over the
  height where their sky changes, by the placements' own heights: `level_06/rain_*` (six; 50 m, a thing at 51) and `lobby_scene/{camp_069,
  chapel,day,stk2_bunker}` (0 m). A face can be higher than its model's place, so there may be more. Only `--light` asks for a sky.
- **Joined to the probes** (`join.rs`). The probes' pictures have all the map's lights in them, at a level the authors chose for each
  (baked-light.md): traced light added to them would count those twice. So what a probe gives in all stays, and is split.
  With M the probe's light on all it lights, shaded as in the bake under this one, and T the traced light there by the probe's shares, both in the
  game's units (`Given`, `Means::split`), and both by themselves for its places inside and outside (`Sums`):
  1. Each place has the smaller of the traced light t and the authors' m: t times the largest factor up to 1 at which no colour is over m.
  2. Of what is over it, all places have the same part k: 1 where T is no more than M in any colour, so a place has t whole; else as much
     as M leaves, 0 at the least.
  3. What is left up to M comes from nowhere, each colour by itself, as a part of m, with the tint and the share the bake under this one has there.

  What lies under the probes (0.11's skylight) is treated as one more.
  - A probe gives as much as before in all, in every colour. A room lit evenly stays as it was, where two probes overlap too, and nothing jumps
    (`a_floor_lit_evenly_keeps_the_games_light_where_two_probes_overlap`, `each_probe_gives_as_much_as_before_and_nothing_jumps`).
  - A map with no light of its own gets its texels as without `--light`, byte for byte (`a_near_face_takes_the_light_away_once`,
    `with_no_light_of_its_own_a_map_is_as_without_this`). For this the light from nowhere takes the whole received share and not
    the open one: no ray carries it, so nothing else would bring what near faces give back of it.
  - *Why not all of M spread by T* (the first form, c T / m of each source). A probe often covers several rooms, and its picture says the authors
    wanted them all at that level, while its lamp stands in one corner. All spread by the lamp, the corner is too bright and the rest black: on the
    Radar Station's evening 5.7 % of the places fell under 0.05 of the game's light and 11.6 % under 0.2, a middle one of 0.00 to
    0.06 in four places looked at (-56 9 -13, -25 7 -18, -18 8 24, -22 29 -13; now 0.77 to 0.89). There T / M is 0.15 to 0.29, and 0.31 for the box
    over the whole map: no real light there explains the authors' level. On Vector T / M is 0.59 at the middle of the light, and 22 of 55 probes
    have T over M, with 8 % of the light.
  - *Why the smaller first.* A probe over many rooms has T over M by the sun in a few of them. Cut by one M / T, the others would lose light their
    authors gave them for a window elsewhere: Vector's `indoor(15)` has T / M 4.96, and its room with the shelves (85 25 -33) was at 0.75 of b1, though
    the rays alone bring it 0.034 and the authors gave 0.022. Now it is at 0.99 (`a_room_gets_no_less_for_the_sun_in_another_of_its_probe`). 26 of
    Vector's 73 probes have T over M in a colour, 1 of the Radar's 36. At T = M and under it the rule is the split alone
    (`at_the_authors_sum_and_under_it_the_traced_light_is_whole`).
  - *Why inside and outside by themselves.* A probe over a room is often over its roof and the yard as well. With one sum for both the sky on the roof
    pays for the probe's level, and the room below loses it: the Radar's indoor ball (-21.7 5.9 -13, radius 21.8) had T / M 0.65 for what
    faces up, half of it on a seventh of the surface, its roof at 10.7 m, and the floors of its rooms fell to 0.40 to 0.45 of b1 with next to
    no traced light anywhere in them. Of all places that see no sky, 0.87 of the light was left on the Radar and 0.85 on Vector; now 0.97 on both
    (`a_room_under_a_sunlit_roof_keeps_its_light`). A place is outside by the share of its directions that reach the sky, wholly from a tenth on
    (`Comes::OUTSIDE`), so nothing jumps at a door.
  - *Tried on paper and worse: the traced light at the picture's own place* in place of a sum over places (P there, A the probe's light there, A - P from
    nowhere everywhere). The place is known (baked-light.md), but it says little of the probe's others. Places without sky under 0.8 of b1,
    though the places of the probe that they see do not explain it: Radar 34 %, Vector 22 %; with one sum 30 % and 23 %; with two 7 % and 6 %.
  - **The next step, if the owner wants the real light** (decided 2026-12-24: not before, and then before any further bake). Two things:
    1. *Sums for each room.* Between two rooms of one probe a lamp in one still takes from the other, up to the probe's T / M inside. Without the
       step the Radar's consoles (-23 8 -27) and the wall with its two windows (-27 8 -33) lose 8 to 10 % for no reason: the views have 0.87 and 0.89 of b1, by
       their own rooms alone those places would keep 0.97 and 0.96, and no lamp is in either. So the Radar's bake is not shown. Vector's lockers (-12 18 -31) keep 0.88, by
       their own room 0.94. Of all places without sky 7 % on the Radar and 6 % on Vector are under 0.8 with nothing in their own room to explain it.
       *The rule:* M and T for each place over the places of the probe that it sees, in place of all of them; the rest as now. On paper, with up to
       the 500 nearest, places without sky keep 0.98 (Radar) and 0.96 (Vector) in all, for 0.97 on both now: the sum hardly moves, but no room pays for another.
       *Its cost:* at most 500 rays for each counted point, 150 million on the Radar, against some 256 and more for each of its 24 million coarse texels; and a
       texel has to take the sums of the points it sees, blended, or the light jumps where the seen ones change (not worked out: doors are where it will
       show). Then b3 of both maps anew (687 and 866 s). Nothing in the game changes. b4 and the bakes without `--light` stay.
    2. *Dark bands at the foot of walls.* Many walls go on under their floor, and a coarse texel there sees no light. Read between it and the
       one above, the wall's lowest centimetres are too dark. That is most of the bands on the Radar, where 76 % of their pixels are on such a wall (33 % of the
       other foot pixels), and at most half of Vector's (50 % and 29 %); the rest was not looked into. Against the light traced at the pixel, wall pixels up to 6 cm over a floor in the 18 views:

       | | under 0.8 of the right light | under 0.6 | strips of 10 cm of wall with a band | its height, 50 and 90 % | its darkest, middle |
       |---|---|---|---|---|---|
       | Radar b3 | 18 % | 9 % | 18 % | 9 cm, 15 cm | 0.60 |
       | Vector b3 | 7.5 % | 0.7 % | 14 % | 3 cm, 10 cm | 0.73 |
       | b1, either | 1.5 % | 0.1 % | | | |

       On the Radar `lamp` (-19 7 -13), `window`, `consoles` (-23 7 -27) and `door` have it, a quarter to a third of the lowest 10 cm; `windows` and `one-lamp` do not. At ceilings
       it is 1 to 3 %. b1 has next to none: its shade is in texels of 5 cm, and its colour has no brightness. (Its direction and its open share
       are coarse too and were not looked at there.)
       *Ways to end it:*
       - *The texel asks which side it is on.* One that no eye sees, and that a face cuts off from a neighbour an eye does see, takes that neighbour's light
         (`fill` does this already for texels inside a solid). Eight rays of 20 to 28 cm for each coarse texel, 3 % more than its 256 first rays, so under half a
         minute of the Radar's 866 s (calculated, not measured); nothing in the game, the file or the video memory. b3 and b4 anew. This is the one to build;
         it ends the bands of walls that go on under the floor, not the others.
       - *Finer texels.* Of 10 cm for the light alone they take 101 MB more on the Radar, 333 of the 268 the bound allows, and the band is half as high, not
         gone. At walls alone they need rectangles of their own: another file format and another program in the game.
  - *One factor for all colours* in the smaller of the two keeps the hue of a coloured lamp; the smaller colour by colour would pull it
    to the probe's (`a_coloured_lamp_keeps_its_hue_and_the_probe_its_own`). It also keeps the sum of the smaller ones under M in every colour, so step 3 closes to M
    exactly.
  - *Open: the sun in the probes.* How strong the sun was in the pictures is not known for the Radar Station (Vector's: 0.76 to 1.13 of the live
    one), and `diffuse_multiplier` is taste. Were the traced light 1.7 times as strong, the darkest tenth outside on Vector would go from
    0.60 to 0.36, inside from 0.72 to 0.70, and no place would be under 0.05. So the shade outside may be too light, never too dark.
- **M and T** are of the points an eye sees, one to half a square metre, and apart by the six ways a surface can face: a probe gives a floor
  another light than a ceiling, and so does the traced light. A probe nothing was counted of stays as it is.
  `alone` holds the traced light and the ambient lights that add over all of the ambient light the game draws there, no probe.
- The bake prints how much the game's light is changed at the middle point and at the ends, and the places where it is changed most.
- **False lines.** A probe's light can end on a line, and a coarse texel is 20 cm wide: read half way between four texels, a factor over a
  sharp edge is off. It shows as a bright line beside a dark one along the border, at the game's own hard edge.
  - *How many* (18 views of the pictures, at the worst place between texels). The Radar Station: 0.01 % of the pixels off by over a tenth. Before its ball
    probes were drawn with their soft edge (baked-light.md) it was 1.56 %, 7.5 % in `window`. Vector: 0.17 %, at the edges of box probes that
    stand in a wall or a door frame.
  - *Vector's finished file* has less: against the light traced at the pixel itself, 8 to 11 % of the pixels where the game's light steps over 1.5 times
    (0.36 % of all) are off by over a quarter, and 3 to 4 % where it hardly steps, by the texel's width alone. So about 0.02 % of the pixels are the lines'. A texel
    with no surface at its place takes its neighbours' value (`fill`), which the paper count leaves out: at the 1,076 pixels it marks it has 1.30 in the
    middle, the file 0.93. Of today's rule none are found on Vector in the same way (3 to 5 % where the light steps hard, 4 % where it hardly does),
    and at most 0.02 % on the Radar.
  - **Decided 2026-12-24, not to be built: no say for a texel behind a wall.** What is left is a floor or a wall that goes on behind another
    wall: its texel there holds the next room's light. (At the foot of a wall it is another matter, and worse: the next step above.) The mend would be a few rays a coarse texel at the bake: one that a wall cuts off from its
    neighbours takes their value, at no cost in the game. Its limit: under a wall of less than two texels (40 cm) both rooms read the same
    texel, and it cannot help. It is not worth 0.02 %.
- **Next, if the lines show (not built): the light itself, in place of the game's.** The coarse page holds that light
  and not its ratio to the game's, and nothing is multiplied over an edge.
  - *The pass.* One full-screen draw at the end of the ambient stage, after the shade is multiplied in (renderer-026g.md 5, after
    step 6) and before the lamps: at a pixel with a record it writes the stored light of the side seen times its share, and that of the other side
    times its share and the translucency, over what `accum_diffuse` has (blend ONE, SRC_ALPHA; elsewhere black and alpha 1).
    The two targets of the resolve hold those six numbers as they are. The page's format, the file and the video memory stay.
    Reflections (`accum_specular`) stay the game's.
  - *What it takes away.* The game reads its ambient light by the pixel's own normal, a texel has one normal: the relief of
    normal maps would be gone from the ambient light. How much that is: where players are, a pixel's normal 20 degrees off its
    face's changes the light at most 1.05 times at the middle point and 1.24 at nine tenths of them on Vector's day, 1.34 and 2.07 on the
    Radar Station's evening, where the probes are more one-sided.
  - *Where the relief can come from.* The blocked direction (BC5, there already) says from where light is closed off, not from where it comes:
    it costs nothing and gives relief only where something stands near. The direction most of the traced light comes from, by the same rays
    and so for no more tracing: a BC5 page more, 16.8 MB a coarse page, 34 MB on either map (Vector 227 MB, the Radar Station 266 of the
    268 the bound allows). Or the game's own: the stored light times its ambient light by the pixel's normal over the same by the
    surface's, which takes the probes' programs twice a pixel and keeps a (smaller) step at a probe's border.
  - *What else changes.* Tints and the height's factor are in the stored light, so an ambient box's edge of 10 cm becomes one of 20. A probe
    that the game exchanges when its lamp breaks (4 on the Radar Station's evening, none on Vector's day) no longer changes the still
    surfaces. Moving things and grass keep the game's light, and its jumps.
- **Lamps that break** are in the light, as in a new game, and stay in it: their part would need a page of its own.
- **The screen's targets** take 16 bytes a pixel, 59 MB at 2560 x 1440. R11G11B10F for the seen side's light (4), RGBA8 for the
  other side's over it (4) and R8G8 for the two shares (2) would be 37 MB, with a target always bound (0 is black there).

**The distance** (`--full`, `--reach`). A face within `full` closes its direction and one from `reach` on leaves it open.
1 and 2 m were a guess. What the game's own occlusion comes to, from its programs (r_ambient_occlusion_quality 2 and 3) and
each environment's `ao_radius`, 90 degrees across, in metres to the side, median and nine tenths of the samples:

| `ao_radius` | 0.26g at 2 m | 3 m | 5 m | 10 m | 0.11 at 2 m | 3 m | 5 m | 10 m |
|---|---|---|---|---|---|---|---|---|
| 1 (Vector's rain, the Radar Station's evening) | 0.10, 0.32 | 0.15, 0.49 | 0.24, 0.80 | 0.48, 1.61 | 0.14, 0.31 | 0.17, 0.35 | 0.21, 0.44 | 0.31, 0.66 |
| 1.25 (Vector's day and evening) | 0.12, 0.39 | 0.18, 0.60 | 0.29, 0.97 | 0.60, 1.95 | 0.19, 0.41 | 0.22, 0.47 | 0.27, 0.59 | 0.41, 0.89 |
| 1.5 (the Radar Station's day and rain) | 0.15, 0.48 | 0.22, 0.72 | 0.36, 1.19 | 0.73, 2.40 | 0.24, 0.53 | 0.28, 0.61 | 0.35, 0.77 | 0.52, 1.15 |

In 0.26g an occluder counts half at 5 % of the pixel's depth in front of it (0.26 m at 5 m), a quarter at 10 %. Of the 292
projects 274 have an `ao_radius` from 1 to 1.5. So the game's own reach is some 0.3 to 1 m where a player looks at things.
Vector's sample of the table above, two faces, by the distances:

| | mean | darker half | under 0.1 |
|---|---|---|---|
| 1 to 2 m | 0.559 | 0.300 | 8.0 % |
| 0.5 to 2 m | 0.590 | 0.335 | 6.9 % |
| 0.5 to 1 m | 0.657 | 0.408 | 5.1 % |
| 0.25 to 1 m | 0.683 | 0.444 | 3.7 % |

**What the bake does not know.** The ambient light of a room is what its own walls throw back. A wall 1.5 m off that is lit
as the rest of the room closes nothing, and one in a cupboard gives only its colour times the little that comes there. The
bake knows the faces and their colours, not the lamps' and the sun's light on them: it takes the light around as even, and
the distance stands in for the difference. To bake it, each face hit would need the light it gets: the project's lamps
(place, colour, reach, cone, shadows) and sun, traced from the hit, and the environment probes' light to divide by, as
the shade is a share of theirs. That is a bake a weather, not a geometry, and lamps that break or switch would be in it.

**How far off it is.** What the game reads at random seen points, against 1,024 rays there for the eyes that see them
(399,733 points of Vector `level_07/day_4`, 242,074 of the Radar Station's `v011w_level_03/day_4`; share of the light, 0 to 1;
closed directions taken as black):

| | Vector: mean error | darker by over 0.25 | lighter by over 0.25 | Radar: mean error | darker | lighter |
|---|---|---|---|---|---|---|
| the nearest face only, one point a texel | 0.0556 | 3.07 % | 3.78 % | 0.0075 | 0.010 % | 0.432 % |
| the nearest face only, footprints | 0.0425 | 3.04 % | 1.24 % | 0.0062 | 0.001 % | 0.222 % |
| faces looked through close nothing | 0.0259 | 0.021 % | 2.72 % | 0.0089 | 0.001 % | 0.241 % |
| eyes at every point, a rule for buried ones (until 2026-12-23) | 0.0183 | 0.019 % | 1.336 % | 0.0063 | 0.002 % | 0.223 % |
| **the rule above** | 0.0179 | 0.021 % | 1.265 % | 0.0062 | 0.001 % | 0.223 % |

These are of the processor's rays, before the card.

**What no camera of the game sees right.** The eyes are where a player's can be. Of the texels a free camera sees, 0.28 % on
Vector and 0.02 % on the Radar Station would differ by more than 0.05 for it. Inside walls and under the map the bake says
nothing true: no eye is there.

**The pack.** `crates/ao-bake/pack.py <pack folder> <version> maps <game folder>` writes the manifest over what a run with
`--out <pack folder>/files` left.

`--sample <n>` bakes every n-th tile and writes the raw values, to time and compare builds; `bake-compare
<folder> <folder> <project>` says how far apart two finished bakes are, and `census` how far each is from rays.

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
  them: those were edited and checked again, none refused, 6 read back by fxc. `surface-id@3` is the pack over
  the split's programs (`surface-id@2` was a local overlay's files, made by `surface_id_over_game.py`: the pack
  composer refuses it).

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

**Two shares.** The stage's target 21 holds A', the more open side's share. A target of the patch's own (its first two channels, read at t51)
holds 1 - Af/A' for the seen side and 1 - Ab/A' for the other. An empty slot reads 0: both sides A'. `shaders/two_sides.py` gives each
part of the light its own share in the programs that add the parts (the pack `two-sides`, `shaders/two_sides_pack.py`): 48 of the probes', 12 of the added ambient lights'
(`t51` and `t52` must stay free in them). A 0.11 weather's ambient light has the seen side alone, so there target 21 is the seen side's and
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

More leaves in a row change nothing: the mean light of 33,958 leaf points of Vector is 0.437 with no face giving light back, 0.454
with one, 0.455 with two and with eight.

**Against a full trace** (2026-12-23, 4,989 leaf points at the pixels of three views of Vector; the darker half of the leaves by the
pictures; the ambient light on both sides as the game adds them, 1 = nothing taken; 8 faces, an even sky):

| what is left | the rule, 0.25 to 1 m | traced, what is within 1 m | traced, all, over the same sky at the probes' places |
|---|---|---|---|
| a bush by a wall | 0.54 | 0.47 | 0.47 |
| ivy | 0.50 | 0.41 | 0.23 |
| trees before a house | 0.65 | 0.58 | 0.45 |

So the rule takes less than a trace does. On the ivy most is taken by its own leaves 10 to 50 cm off, 0.03 by those in a leaf's own
plane and 0.07 by the wall and the ground. A third of the light the game gives a leaf comes through it, from a side its plant closes
for two thirds. The texels say the same as the points (0.52 and 0.50 on the ivy).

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
`srp_baked_ao off`, and "Shade" on Original, keep them.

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
Vector 193 MB (10 fine pages, 2 coarse), the Radar Station 232 MB (14 and 2), each with its record tables. Vector's two grids
add 5 MB, the targets of the sides and their light 16 bytes a pixel (59 MB at 2560x1440). `day_4` of the other maps by
`--charts 0.05`: 60 to 264 MB (`level_04`), but three over the bound (268 MB), which are not baked: `v021d_level_04` 330 MB (22
and 3 pages), London, `v044a_level_09` 368 MB (24 and 3) and `v032a_level_09` 402 MB (27 and 3). A coarse page takes 42 MB, 17 of
them the tint's. What is left for London: a higher bound, or a coarser finest texel.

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
- A hanging wire (`object_wire`: 16 on the 0.11 Radar, up to 33 on level_01) is a model the game makes itself, in no
  file. It casts nothing: it is 3 to 7 cm across, and takes 1.5 to 3.5 % of the light 1 m under it.

**The closed forms** (`shaders/sm_4_0/baked_ao_shapes.h`, `ao_bake::movers`): the cosine-weighted share of the half
sphere that a box closes is its polygon's clipped at the horizon (Lambert's formula), exact; a capsule's is that of
the hull of its two end balls' discs, near exact. Each is multiplied by the bake's rule of distance (full to 1 m,
none from 2 m) at the part's nearest point.
A surface drawn from both sides takes it for each in one walk of the list: the directions a part closes are the same
from both, only the half sphere over the surface is another.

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

The skylight and the probes' diffuse take the received share as they took the screen's.
