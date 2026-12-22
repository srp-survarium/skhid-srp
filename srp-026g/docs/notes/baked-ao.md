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

## 4. The game (patch 446, `baked_ao.rs`): as built 2026-12-22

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
   target 21 (visibility) and target 29 (the blocked direction, as Horizon AO encodes it: rgb
   0.5 + 0.08 x strength x the blocked direction in the tangent plane, a 0.16 x strength x the occluded
   share; `horizon_ao.ps`), and the apply pass goes back to the game's program.
2. **The bake's second and third values**: the mean blocked direction (for target 29) and the sky's
   visibility (unlimited reach, for the skylight and the probes' diffuse), in a grid of half the
   resolution beside each openness grid.
3. **Contact scale**: per texel on the static surfaces (a second UV set a model, an atlas rectangle a
   placement, the bake at each texel with the surface's own normal). The grids stay for what has no
   texels: moving things read them at their place. Chosen over a finer grid level, which at 8 to 10 cm
   cannot hold a door jamb's strip as a line (75 to 96 MiB a map for a soft version).
4. **Moving things** cast no shade yet. The stitch: the baked visibility B at every pixel, times a
   search D over the depth image that counts only samples whose class (target 18, #4579) is a moving
   one; the occluder sets are disjoint, so nothing is counted twice. D reads a moving thing's visible
   surface only.
5. Every project rebaked in the final format (33 grids of the two test maps exist in the first format,
   baked with one-layer glass as a wall).

Not measured on Windows: whether the driver takes address space of the 32-bit process for the
textures. The Graphics option row and the patch's Unicorn check (`check_baked_ao_026g.py`) are not
written.

### 5.1 The stage's flow, for the resolve (read 2026-12-22, `stage_ambient_occlusion::execute` 0x17D880)

What the resolve's path has to pass, from the disassembly (not built):

- 0x17D8CD `ssao.enabled`: the scene view's switch; with BL 0 the stage clears its targets (0x17E05D).
- 0x17D92B `ssao.decode_position`: exit `downsample` (0x17D987) skips the half-resolution position.
- 0x17D9B6 `use_ssdo` into EBX (0 scalar, 1 directional), kept at [esp+24h]; the separate SSDO draw
  0x17D9C6..0x17DA15 (`ssao.directional`, exit `end`).
- 0x17DA1A..0x17DAC1 the search: technique (0x17DA44, `ssao.technique`), apply_pass 0x17DA4A,
  `ao_parameters` (0x17DA8B) and the eye ray (the stage's hosts +3Ch and +40h), then the stage's fill
  0x17D260 into target 20 (get_rt 14h; its second argument the vacant holder patch 240 fills with
  target 28). A site at 0x17DA1A (`mov eax,[ebp+4]` / `mov edi,[eax+4170h]`, 9 bytes, no relocation)
  with an exit to 0x17DAC6 would pass over the whole search with its profile marks (0x5044B9 at
  0x17DA2D, 0x5044C9 at 0x17DAC1) balanced; ESI is 0 at both ends (xor at 0x17D894, again at
  0x17DAA7), EDI is loaded anew at 0x17DAEF.
- 0x17DB20: `r_ssao_use_filtering` (opt+12Eh) off jumps to 0x17DD28, past the filters: the resolve
  must be drawn there too.
- 0x17DB2D..: the temporal flag [esp+14h]; not zero takes the temporal mask (0x17DB44), zero the
  spatial filter at 0x17DBBD (`ssao.spatial`, the effect at stage +20h + 4 x EBX), which draws into
  target 21 and, directional, 29.
