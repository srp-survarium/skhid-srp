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

No render visual of the shipped maps moves. A breakable lamp is two visuals at one place (whole and
broken), both far smaller than a cell.

An alpha-tested surface (`g_stage.effect.use_alpha_test`) occludes where the game draws it: a ray that
meets one reads its diffuse texture's alpha (`texture_diffuse`, DXT1, DXT3 or DXT5, at the mip level of
at most 256 texels) at the hit and passes where it is under the material's `alpha_ref`. They are 44 % and
52 % of the two maps' triangles (every material of the 0.11 port has the test on), so they cannot be
left out; a texture whose every alpha passes makes its surfaces plain solids.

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

## 4. The game (patch 446, `baked_ao.rs`)

- **Asked.** `project.insert` of a match's project (the lobby's scenes are no map) asks the resources
  for the grid of `loaded_map`'s name as raw data (class 3, `vostok::resources::query_data`; the way
  patch 161 reads its modules table). The callback, on the game's thread, copies the packed bytes into
  memory of the multithreaded allocator (2.7 to 3 MB) and parses them (`ao_grid::Grid::parse` walks every
  layer once, so unpacking cannot fail later).
- **Made.** At the next `ambient.occlusion_applied` the render thread makes an R8 3D texture of the
  grid's size (`ID3D11Device::CreateTexture3D`, a new `com` row; the engine makes its own 16³ colour
  table the same way, 0x3BEBB0, and Direct3D 10.0 hardware holds 2048 a side) and sends 2 MiB of layers
  a frame with `UpdateSubresource`, each unpacked into one layer's bytes: the process never holds the
  grid whole. Then the file's bytes and the layer's are freed.
- **Read.** `ambient.occlusion_applied` (0x182579) is inside
  `stage_ambient_lighting::apply_ssao_and_height_based_ambient` (0x182530; `renderer-026g.md` 5.5),
  after its pass is applied and before its fill over `accum_diffuse`: the one place every occlusion
  level, the occlusion switched off and the 0.11 maps' own pass go through. The patch binds the
  texture's view at the pixel shader's slot 40 and writes two constants, `baked_ao_scale` (1 / the
  grid's size, and how far out along the normal it is read) and `baked_ao_offset` (-corner / size, and
  what the occlusion target holds for "open": 1, or 102/255 on a 0.11 weather's scene). The pack
  `baked-ao` replaces the pass's two programs (`shaders/sm_4_0/apply_ssao_and_hba.ps`): the pixel's
  place in the world from `$user$position` and `m_V2W`, one filtered read of the grid three quarters of a
  cell out along the G-buffer's normal, faded out over the last 2 m inside the box. `apply_ssao.textures`
  and `apply_ssao.textures_hba` bind the depth (which the game binds for technique 1 only) and the normal
  at the effect's compile.
- **The slot.** A program's textures are a list by slot with room for 64
  (`res_texture_list::res_texture_list` 0x3D8880: 100h bytes inline, resized to the program's slots): a
  program that names slot 125 stopped the game at the effect's compile (`buffer_vector<intrusive_ptr<
  res_texture>>::resize`, buffer overflow; OBSERVED 2026-12-22). The game's handler sends only its
  list's non-zero entries (`README.md`, "The pixel program's textures sent in runs of slots"), so slot
  40, which the pass's list leaves empty, keeps the view the patch bound.
- **Out along the normal.** Read at the surface itself, the filter mixes in the cells behind it: the
  closed inside of a locker made its door 24 % darker all over (the median of on / off at the Radar
  Station's lockers, 0.76; 0.90 with the read moved out). OBSERVED.
- **With the screen-space passes.** The pass returns the darker of the grid and the screen-space
  occlusion, never their product: a corner both see is shaded once. While a grid shades the scene,
  `ssao.parameters` (patch 240) sends every screen-space program half its radius (Horizon AO 0.31 m
  instead of 0.625 m on `level_07`): what is nearer than a cell, and what moves. What that costs: things
  thinner than a cell (trusses, cage bars, a barrel's foot) lose the part of their screen-space shade
  that lay past the shorter reach, and the grid cannot hold them. On the Radar Station's three test
  views the brightest hundredth of the pixels against the picture without a grid is 1.36 to 1.40 times
  as bright, where two captures of the same picture differ by 1.19 to 1.22 (the frame's grain); in the
  ratio pictures they are such things and the lines along creases. `srp_baked_ao wide` keeps the whole
  radius, the grid as a floor under the screen-space shade (1.16 to 1.20, the grain's), for the owner to
  compare. OBSERVED.
- **Without a grid** (no file for the map, a file this build does not read, the switch off, another
  scene drawn): the constants are zero and the program returns the screen-space value. OBSERVED: the
  Radar Station's three views with the switch off against the same exe without the pack, mean luma
  33.78 / 33.78, 40.15 / 40.14, 41.42 / 41.42, the pixels' differences the frame's own grain.
- **What it does not touch.** The sun, the local lights and their shadows; the directional occlusion
  they read (`ssdo_result`); the probes' specular, which reads the screen-space target inside
  `environment_probe_lighting.ps`.

The console's `srp_baked_ao` says what the loaded map has (`baked ao: on; the map's grid is loaded, 777
x 101 x 314 cells of 0.25 m, 23 MiB of video memory; shading this frame`); `srp_baked_ao off`,
`srp_baked_ao on` and `srp_baked_ao wide` switch from the next frame. The log has a line when a grid's
file comes, when its texture is whole, and when a map has none. A map with no grid costs one line of
the game's own log a load ("cook of ... failed": the file asked for is not there).

## 5. Costs

| | `level_07` | `v011w_level_03/day_4` |
|---|---|---|
| file in `resources.db` | 2.8 MB | 3.0 MB |
| video memory (R8) | 23.6 MiB | 45.5 MiB |
| the process, while loading | the file's bytes and one layer (77 KiB) | 3.0 MB and 74 KiB |
| the process, after | nothing | nothing |
| a frame | two more reads a pixel (the normal, the grid) in a pass that already runs | the same |

Measured headless (Wine, DXVK, an RTX 3060 Ti, 1280 x 720, the Radar Station): the game's video memory
by `nvidia-smi` 1885 MiB with the grid against 1837 MiB without (+48); its resident memory 1530 MB
against 1534 MB (no difference to the run's own ±25 MB). Not measured on Windows: whether the driver
takes address space of the 32-bit process for the texture.

## 6. Not done

- The probes' specular does not read the grid (32 programs).
- BC4 would halve the video memory and let the Radar Station keep 0.25 m cells; four channels would hold
  the open direction.
- The Graphics option (the console command switches it for now).
- A grid for every project: the bake is run by hand, and the pack `baked-ao-grids` holds what was baked
  (`level_07`'s 18 projects, `v011w_level_03`'s `day_4` and `day_8`), from the test build's layers, not
  yet from the release's.
- The patch's Unicorn check (`check_baked_ao_026g.py`, which its command's vtable names).
