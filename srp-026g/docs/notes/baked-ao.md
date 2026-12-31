# Baked ambient occlusion (patch 446)

The large-scale shade of a map (room corners, under ceilings and ledges, behind furniture) comes from the
map's whole static geometry, baked once, the same from every view (#4567). The screen-space passes of
`renderer-026g.md` 5.6 read only the depth image, one surface a pixel: what is off the screen or behind something nearer
is not in it, so their shade changes as the camera moves (#4521, #4562). On a baked map none of them is drawn.

What stands still has texels of its own, 5 cm wide where players are (section 6). What moves, and grass, reads two grids at its
place (section 3) and casts by its own shape (section 7). A map has all of its bake or none: nothing fades or falls back inside one.

Tags as in the notes' README: PROVEN (read at the address or in the file given), OBSERVED (seen in a
headless capture), LIKELY, GUESS.

## 1. The geometry

A map's static geometry is its project's `render_visuals[]`
(`projects/<level>/<weather>_<mode>/client_project`): `visual_name` or, without it, `lib_name` (0x22C611), `position`, `rotation`, `scale`, placed
as `world = (local * scale) * Rx·Ry·Rz + position` (row vectors, the placement the collision is checked
by in `collision_world.md` 5). A model is `models/<name>.model`: `settings` names the surfaces of its
levels of detail (`lod_hierrarchy.LOD0.surfaces`, a list or a table's keys) and their materials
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

**How the game draws a surface is data** (`crates/surface-data`, a file a level, `<level>.surfaces`). `ao-bake` opens no
material and no texture. A tool, `renderer/surface-maker`, runs the game's own compiled programs on the processor and writes down what they
say of every surface of every model that the level's projects place:

- **From which sides it is drawn** (the material's `two_sided`, 0x135F9B: the G-buffer stage's, over the other stages'), whether it casts a
  shadow of the sun (`is_cast_shadow`, 0x12665E), and whether light comes through it (`use_ttranslucency`).
- **Where it has holes.** One form holds every cut: at most two pictures (a channel of a texture each, and how it lies on the surface's
  coordinate), and for each pair of their values the painted weights between which the surface is there, and the share of a ray's light it
  stops there. The painted weight is the vertex colour's alpha (byte 31 of a 32-byte vertex); a mesh of 28-byte vertices has none and gives its
  texture coordinate's u. `surface-maker/src/cut.rs` finds it by asking: it gives the program textures of one value each, sees which
  of them change what it draws, where it reads them, and at which weight it begins and ends. Then it holds the cut to the program at mixes
  that found nothing out before. A program that this form cannot hold ends the tool with the material's name.
- **What leaves each triangle** of the light on it: the share given back and the share let through, their tint, the mirror's
  reflectance, gloss and strength, and the light given off. The bake uses the first three. They are the mean over places all over the triangle, of the
  textures themselves: the smaller copies in the files were made of encoded colours and are 5 to 7 % darker, some a third.
- **The files it was made from**, with their checksums. The bake ends when one of them is another now, and when a surface is not in the data.

What is still our reading of the executable, and not the game's own word, is in `surface-maker/src/program.rs`: how a material's fields choose
among the shipped programs and what they send them (0x1DDD50, the ground's 0x1E47C0). A material that no file has, and settings that do not name
their model's surfaces, are drawn in one grey (0x123A74), and so is the data.

A pane stops a part of the light. A ray either meets it or not, for as many of a point's directions as it stops of the light, by a number that
the direction and the face have together (`bvh.rs`, `Ray::Light`); so nothing about the rays changes, and two panes behind one another each take
their share. An eye looks through whatever does not stop all.

**Paint is not there from behind** (`bvh.rs`, `Sides::Paint`). Dirt, litter, moss, grass and stains are sheets of their own that lie 1 to 5 cm
over what they are painted on, some 25 cm and more. Light that starts under one would stop at its back, and the ground beside each patch would
be dark, which nothing true is. The artists say themselves which sheets are no things of their own: they are drawn from one side, and their
material casts no shadow. So no light that comes from behind stops at them; from the front they are what one sees and give back their own colour, and
an eye that looks at them sees them. A cover that is one (London's walls with holes, hanging moss, rotten bark, ivy, a camouflage net) casts a
shadow or is drawn from both sides, and stays.

What it does, at 400,128 places a map as players' eyes meet them, against the full rule at the very place (both bakes by the settings of
section 6.4):

| | places under paint | their light: true, before, now | all places off by over 0.25, before and now |
|---|---|---|---|
| Rudnya (v0.21) | 13.6 % | 0.980, 0.852, 0.980 | 2.96 %, 0.22 % |
| Vector | 6.4 % | 0.918, 0.817, 0.919 | 1.89 %, 0.39 % |
| Tarakanovsky Fort (v0.21) | 0.5 % | 0.914, 0.844, 0.916 | 0.21 %, 0.16 % |

"True" is by this same rule, so it says that the bake holds it, not that it is right. What is left is leaves, whose texels are coarser than they
are. Where a sheet of dirt is the ground itself, with nothing under it, a plant's foot below it counts as in the light (a pond of Rudnya
(v0.21), 9 places of the 400,128). To take every one-sided surface for open from behind was tried and is wrong: it lost shade
that is true at 0.1 to 0.2 % of what players see.

A texture with no name is the game's own `editor/default` (0x3D98F9): so the tiled mask of `flora/flora_korni_vc` on Vector.

## 2. Making a bake

In this order, with one `<game folder>` for all: the `resources.db` and the `resources.db.patch_<n>` that players will have.

```
surface-maker --game <game folder> --out <surfaces> <level>...               how the game draws each surface (srp-026g/renderer)
ao-bake --game <game folder> --surfaces <surfaces> --games <file> --project level_07/day_4 --project level_07/evening_4 ...
        --texels 0.05 --full 0.25 --reach 1 --contact 0.25 --out <bakes>     the bake (srp-026g/crates/ao-bake)
release/pack-bakes --game <game folder> <bakes>...                           one pack a map and its row in release/content.tsv
```

- `--db <resources.db> --patch <patch> ...` in place of `--game` names the layers themselves. Without `--out` `ao-bake` only says what it would bake.
- **`release/pack-bakes`** runs `bake-share` (one shared set a map), holds it to the models (`ao-bake --check`) and makes the next version of
  the map's pack, `bakes-<map>@<n>`. It takes folders and archives of them, and what the map has now and the bakes do not: one map version baked again is
  enough. A released pack is read from players' archives, so its folder is needed no more. Weathers that are levels of their own (`v011w_level_03_evn`, `_rain`) are in their map's pack, which then takes 129 MB, not 295 in three. The release's patch has the
  maps whose row is new, so a player downloads no other: 11 to 109 MB a map.
- **The surface data** is asked for by everything that loads a scene, the checks too. It is about 1.7 GB for all maps and takes 2 to 9 minutes a
  level on eight threads. It names the files it was made from: when one of them is another, `ao-bake` stops and says which, and that
  level's data are made again.
- **The spacing** is 5 cm. A level that would take more than 256 MiB of video memory is refused before the first ray, and all of its projects then
  get the next centimetre: 6 cm for both Chemical Plants (`level_04`, `v021d_level_04`), 7 for `v044a_level_09`, 8 for `v032a_level_09`.
- **Time**, on an RTX 3060 Ti: 4 to 7 minutes a scene for most maps, 11 to 13 for the Fort and London.
- **Projects with one scene are baked once.** Weathers mostly have one, modes do not: they place other crates and other batteries.
  The 273 projects a match can be made on are 156 scenes.

**When a map or its models change.** No release runs this by itself since revision 118 (the owner, 2026-12-30: it was for the release that
brought the bakes); run it after a change to a map, to a model on one, or to a bake (`tools/check baked-maps`).
`release/check-bakes` runs `ao-bake --check-game --surfaces <surfaces>` over the data players will have: each map version a player can
enter (the server's own table of the maps, `maps::played_projects`, the shooting range's too) has a whole bake of this
geometry and of this build's format; there is `movers.shapes`, both resolve programs, and the triangle's record in every G-buffer
program. The lobby's scenes are none of them: the game draws those without a bake. Each fault names the map version, and the
runs that mend them are printed. The surface data have to be of the same content: `$SRP_SURFACE_DATA`, or
`~/.cache/skhid-release/surfaces`.
*What it does not see:* the resolve program carries no format number, so that it reads this build's format is on the pack baked-ao; the
contact shade's reach is in no file; and a bake with the map's own light (`--light`, [baked-light.md](baked-light.md)) does not name its lamps.

**One box and one set of eyes a level.** A level's projects share the box that holds each one's, and each is baked for the players of every
mode played on the level, by the spawn points of them all (`Resources::played`). Where two modes have the same models a bake then has the
same values. The box: along x and z the middle nine tenths of the placed models' positions and every spawn point, widened by 8 m; in height
what the faces reach inside that, at most 12 m under the lowest spawn point and 30 m over the highest. A map's models reach far past
where anyone walks (the 0.11 Radar Station's from -463 to 440 m).

A face that stops a part of the light has a number (section 1, panes) made of where it lies (`bvh.rs`, `number_of`), not of its place in
the scene's list: a mode with one more crate had other light by every leaf after it.

## 3. The files (`crates/ao-grid`)

**The grids**, `baked_ao/<level>/<weather>_<mode>.aogrid` (format 4), for what has no texels: a near one over the level's box in cells of
half a metre and a far one over every face the map has. Each has an open volume, the light over the whole sphere about a cell, and a
directed one at twice the cell, the mean direction light comes from and the share the faces alone leave open. A surface of normal n
receives `open + 2 * dot(mean, n)`. The layers are run-length packed, each on its own: 1.6 MB for Vector. A cell inside a solid has no meaning
of its own and takes the mean of those around it, three cells deep.

**The texels**, `ao_grid::surface`. Its unit is a **block**, a placed model's: its triangles' records, its charts' and tiles' records counted
from 0, and its images packed for themselves (the received share BC4, the blocked directions BC5, the open share by the faces alone BC4, the
received share's tint BC6H). Blocks lie in **bundles** of about 4 MiB, each a packed file (below) named by the digest of its bytes
(`baked_ao/store/<id>.aobundle`, format 7). A project's **index** (`baked_ao/<project>.aosurf`, format 8) lists its placed models' blocks: the render visual and its position, the
bundle and the place in it, where the images go in the pages, the digest of the model, and the block's changes.

**What a map's scenes share.** A merged floor is one block of 10 MB, and a crate beside it in another mode makes it another. So each map has one shared
set of blocks, and a scene's index has its **changes**: for a model whose stored block is nearly its own, the runs of bytes that differ, laid over
the stored ones by exclusive or. The id in the block's header is among them. `bake-share` makes this from finished bakes without baking: of
the blocks a model has at one place in all the scenes it stores the one from which the others differ least, and another one whole only where its
changes would be over half of it. Then it reads all back as the game does and holds each block to the bytes that went in.
Three scenes of Vector (`day_4`, `day_8`, `day_2`) with their grids: 304 MB when each keeps its own blocks, 155 with changes,
of which the changes are 1.8. The grids are not shared: 1.6 MB a scene here, up to 4.3.

**A later bake of a map** (`bake-share --keep <what players have>`): a bundle in which every block is still wanted goes out byte for byte, and its
blocks are taken before nearer ones as those that are stored; the other blocks go into bundles of their own. So a player downloads what changed:
the evening of the 0.11 Radar Station, added to its day and rain, is 16.6 MB, and was 66.5 when every bundle after the first new block was filled anew. One
with a block nobody wants any more goes whole, and what is left of it is stored again.

**Packed** (`ao_grid::packed`, `ao-bake`'s `packing`). A bundle lies on the disk in pieces of 512 KiB, each packed alone as a raw LZMA2 stream
with a CRC-32 of its bytes beside it: 1.59 GB of bundles for 25 maps instead of 4.10, on the disk and as a download. Alone, so that several are unpacked at once and one
takes some 6 ms; as one stream a bundle would be 2 % smaller. The name and the length an index has are the file's as it lies; where a block
starts and what the changes are laid over is counted in the unpacked bundle. `bake-share` makes these of any finished bake, those of
the formats before too, without baking.
Why not the archive's own compression: `resources.db` can hold PPMd files, which the cooker thread unpacks (0xF0C05, 0x1031A0), but at 4 to 6 MB a
second, on the one thread that makes the models too: 15 to 25 s more for a map, and larger than LZMA2 (measured outside the game, the exe's own code on
eight bundles of eight maps: PPMd 37 %, LZMA2 33 %, 80 MB a second on one thread).

The bake's digest of the scene is in the index and in the grids; `--check` holds both to the game data and names each model that is another now.

## 4. The game (patch 446, `baked_ao.rs`, `vostok/baked_surface.rs`)

| The scene | Its occlusion | The console, once a map load |
|---|---|---|
| no match's map (the lobby) | the game's own | nothing |
| a map with neither `.aogrid` nor `.aosurf` | the game's own levels | a red line: never baked |
| a baked map with Ambient occlusion on SSAO, or `srp_baked_ao off` | the game's own | nothing |
| a baked map whose files are still being read (Ambient occlusion raised to Baked AO or Baked DO in the match; a load waits, below) | full light | nothing |
| a baked map, whole | the bake's | nothing |
| the same with a file missing or refused, the surface of other models, the two of different bakes, the render device's or the memory's refusal, or a G-buffer program without the record | full light | a red line: the map, the part, why |

Nothing of the screen's stands in for the bake. Two faults take less than the map: a drawn model that is not the
baked one has the record `ABSENT` on all its surfaces, which is full light, and without the movers' shapes the
things that are not in the bake cast nothing. Each is a red line too (one for each kind of fault: the first model).
`srp_baked_ao_status` says them again. The lines are `Fault::write`'s; the log has them as well.

**Who gets it** (the owner, 2026-12-27: "some AO use it and some not", "the one that isn't using it is the original"):
the Ambient occlusion setting's Baked AO and Baked DO, `r_ambient_occlusion_quality` 2 and 3 (`ssao::takes_bake`). With
SSAO, 1, the screen's is drawn on every map and nothing of a bake is asked for, waited for or kept, as with Off
(`graphics-options.md`, "What the names mean"). `srp_baked_ao off` and `on`, in the console, switch from the next frame, to compare. The switch is on at
every start and never saved. It was a saved setting before: the command is registered only after user.cfg ran, so
an old file's line does nothing (the log says "unknown command"), and the next save leaves it out.

- **Loading** (`baked_ao.rs` `Texels`, `vostok/baked_surface.rs`): the index is asked with the grids
  when the game asks for the match's project (`game_world.load`, 0x1F8CA0: a live match's, a late
  join's and a replay's). `render.frame_ended` (the render thread, after every frame, the loading
  screen's too) makes three texture arrays of 4096² pages and three buffers, and feeds the blocks of the bundles that are unpacked; `game.tick` asks for the
  next ones. While the map loads four bundles are asked for or in the process's memory at a time and
  a frame sends all that is unpacked; with the setting switched on in a match, one and 2 MiB a frame. At
  `project.insert` the project's render visuals are checked against the index (count, each block's
  position, bit for bit).
- **Unpacking** (`bake_unpack.rs`, `vostok/unpacking.rs`) is on up to three threads of the patch's own, started for the pieces that came and gone when
  none is left, below the game's threads in priority; no frame waits for one. They call the exe's `Lzma2Decode` (0x3EE810), which the match's packets go
  through too: it keeps nothing outside the call (its structure on the stack, 28 KiB from the allocator it is given), so the two share nothing. A bundle's file
  is let go when the bundle is whole. Unpacked, and not yet being fed, are 32 MiB at most, or one bundle that alone is larger (48 MB is the largest); before
  the files were packed four of any size were held. Broken streams (18,000: bits, runs, cut, noise) between guard pages never made the decoder
  leave its input or output; some come out at full length with other bytes, which the CRC finds.
  The decoder ends when the output is full, one byte before the stream's end mark: how much it read says nothing (`check_lzma2_decode_026g.py`).
  OBSERVED, hidden starts, three each with plain and packed bundles, all files in the machine's memory (so without what a smaller file saves of a slow
  disk), a 12-core CPU at work on a bake too: the level waited for its bake 0 to 146 ms plain and 386 to 481 ms packed on Vector, 0 to 119 and 538 to
  1085 ms on London (v0.32), of loads of 3 to 9 s either way; the pictures as near each other as two of one kind.
- **The loading screen stays until the bake is whole** (2026-12-23; the owner: "for a first few seconds
  AO didn't load fully and the picture changes, I wonder whther this can happen before loading"). It
  goes down inside the end of the level's own query (on_project_loaded 0x1F8650, on_match_ready
  0x27AA20, set_game_project 0x1F83D0). `resources.query_ready` knows that query by its callback (the
  word 0x9FC054) and, while a file of the bake is on its way or being made a texture, puts it back at
  the end of its thread's finished queries (`vostok::dispatch::Level`): the next dispatch finds it
  again, the others end as always. No time limit: each file asked is answered, a missing one too, and
  a refused file, texture or device is a fault, so the wait ends (the red line, full light as before).
  With Ambient occlusion Off or on SSAO, on a map never baked and at the engine's last dispatch nothing waits. To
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
- **A block's changes** are laid over the bundle's bytes in memory when the block's turn comes and laid once more after it was sent, which takes them
  away: the bundle is as it came, for another visual of the same block. Nothing else is asked for or copied. Refused, each with the red line and
  full light: a bundle that is cut, or a piece of which does not unpack to the bytes of its CRC; one that is missing (its name is its content's digest, so an older or newer one is missing too); an index of another format than
  the exe's, in either direction; changes the index does not hold, that end inside a run or reach past the bundle. The block is checked after its
  changes as any other.
- **A map is whole or absent:** `frame` answers `Baked` only with the grids ready, the surface ready and this
  frame's G-buffer recorded; on a baked map anything less is `Absent`, full light (the table above).

**The grids in the game.** The callback copies the packed bytes and walks every layer once, so unpacking cannot fail later. The render thread makes
3D textures and sends 2 MiB of layers a frame; then the bytes are freed. A program reads them three quarters of a cell out along the
G-buffer's normal and passes into the far grid over the last 4 m before the near one's faces: read at the surface itself, the filter
mixes in the cells behind it (the closed inside of a locker made its door 24 % darker, OBSERVED).

**The slots.** A program's textures are a list by slot with room for 64 (`res_texture_list::res_texture_list` 0x3D8880): a program that names slot 125
stopped the game at the effect's compile (OBSERVED). The game's handler sends only its list's non-zero entries, so a slot the
pass's list leaves empty keeps the view the patch bound.

## 5. The occlusion stage's flow (`stage_ambient_occlusion::execute` 0x17D880)

On a baked frame the stage's one draw is the resolve (`ao_contact.rs`, `Frame::Baked`: the spatial filter's technique 4,
`baked_ao_resolve.ps`), into target 21 and with SSDO into 29. Sites: `ssao.filtering`, `ssao.filter_applied` (constants and the volumes' views at
t40..t43), `ssao_filter_*.textures` (`t_normal`), `ssao.search`. What its way passes:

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

## 6. The texels of what stands still

### 6.1 Charts, tiles, pages (`charts.rs`)

A triangle belongs to the axis its normal leans to most; its texels are the map's lattice points of that axis under it (`(index + 0.5) * spacing` on the
other two coordinates), so nothing is unwrapped. A chart is a placed surface's edge-connected triangles of one axis and side over
distinct points. The map is cut in tiles of 128 finest squares; a tile's level (its spacing doubled a level) comes from its distance to
the level's box: finest within `step` (8 m), then doubling at 3, 7, 15... steps. Each tile has a fine rectangle and a coarse one two levels up. A
less detailed model level's tile reads the detailed level's texels where it lies on it (`Tile::from`).

Fine: the received share over the surface's shaded normal. Coarse: the blocked directions' mean along the chart's two axes, the open share by the faces
alone, the tint. A ring point takes the value where the plane continues onto a surface, else the chart's nearest point; points inside solids
take their neighbours'.

**Video memory.** At most 256 MiB for a map's surface (`MOST_MEMORY`); `blocks::pages` refuses more before the first ray. A block's images are a power of
two wide, so blocks fill a page's columns with no gap (`blocks::in_pages`). Vector takes 193 MB (10 fine pages, 2 coarse), the 0.11 Radar Station 232
(14 and 2). A coarse page is 42 MB, 17 of them the tint's. The grids add 9 MB on Vector, the targets of the sides and their light 16 bytes a
pixel (59 MB at 2560x1440).

### 6.2 The pixel's lookup

The G-buffer pass writes, for each pixel, the record of the triangle it shows into a fourth target (R32_UINT, the patch's own): `chart + 1`, 0 for a
draw without texels, all bits turned when the triangle's front is seen (6.6). Every G-buffer pixel program gets `SV_PrimitiveID`, an output
`SV_Target3` and one `ld` of a buffer at t126 before its `ret` (`shaders/surface_id_pack.py`: 18,266 programs of five families). The exe binds,
for each draw of `stage_gbuffer::render_models`, the window of the map's triangle records that belongs to the drawn surface
(`gbuffer.bake_coordinates` 0x1777E6 has the surface instance; the draw is `render_indexed(count, 0, 0)`, so the triangle's number is
its index in the mesh), and nothing for any other draw. The resolve reads the chart's record (axis, tiles), the tile's (level, the rectangles'
places) and the pages.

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

### 6.4 How a texel is baked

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
  *Without `--light` the light's code leaves no trace:* a program without it and this one give the same files of
  `v011w_level_03_evn/evening_4`, and of `level_07/day_4` all but two of 34 million colour texels, 0.1 % apart: one rounding step.

**Eyes** (`eyes.rs`, `look.rs`). The nearest face along a direction closes it. The game draws a one-sided face to the eyes
on its front only, so what is nearest need not be what is seen: a pillar's top a centimetre under a ceiling is drawn to no
one below. Where the first face along one of a point's directions is one that an eye looks through somewhere, the point is
looked at for the eyes that see it: a face is there for an eye unless the eye looks through it at that place, and the
point's values are the means over its eyes. That is about 6 % of Vector's points and 3 % of the Radar Station's. Every
other point has what the nearest faces say. Eyes can be in the 0.25 m cells that a flood from the spawn points reaches.

Which faces are looked through is asked first, by 64 directions from places 0.25 m apart on every one-sided face. A search for an eye
starts 0.25 m out and ends where it leaves the box the eyes' cells fill, so a place farther than that outside the box finds none and
is not asked (`Eyes::near`, with 0.5 m for the rounding; what is baked stays the same). London 0.32 has a ground of 4.4 by 4.1 km
round a box of 186 by 127 m: its places alone took 16 GB, and its bake could not be made.

**A place seen through a narrow gap** (2026-12-27; `look.rs`, `Way::eyes`, `Way::about`). The eyes that see a point are looked
for along directions: its own 256 and 8,192 more, until there are 64 eyes. When those find some but fewer, up to 4,096
more go out close about the directions that found one. Each of the point's 256 directions then asks 16 of the eyes, the
next ones in turn, so all of them count alike and more of them cost no more rays.

What decides it, on random places that an eye sees, against 131,072 directions and up to 512 eyes a place ("a false jump": two
places 5 cm apart on one flat face differ by over 0.1 more than they do in truth):

| | `level_08`: off by over 0.1 | a false jump | Vector: off by over 0.1 | a false jump |
|---|---|---|---|---|
| its own 256 directions, 16 eyes (until 2026-12-27) | 4.19 % | 1.96 % | 0.38 % | 4.50 % |
| 8,192 more, 16 eyes | 1.09 % | 0.86 % | 0.04 % | 1.81 % |
| 8,192 more, 64 eyes | 0.51 % | 0.80 % | 0.02 % | 1.81 % |
| 65,536 more, 128 eyes | 0.00 % | 0.15 % | 0.02 % | 0.20 % |

- **The jumps hang on the directions, not on the eyes.** Those left are at places that under 0.1 % of the directions lead to
  an eye from. A player hardly meets them: of what random eyes look at in random ways, false jumps were 0.018 % on `level_08`,
  0.021 % on Vector and 0.058 % on `level_05`; with 8,192 more directions 0.003, 0.002 and 0.006 %, with 65,536 0.002,
  0.001 and 0.002 %.
- **The error hangs on the eyes too.** On `level_05`, where a fifth of the faces are looked through, 16 eyes left 0.035 % of what a
  player looks at off by over 0.1, 64 eyes 0.004 %.
- **A slit of centimetres is no limit of what the bake knows.** Through one 4 cm wide 0.11 to 0.16 % of the directions lead to an eye:
  8,448 find 7 to 16. Each of those eyes sees only some centimetres of the ceiling behind it and says 0.03 to 0.98 of a place that is
  0.63 to 0.72 to all of them, so the means of so few differed by up to 0.16 between places 1 cm apart. 65,536 directions
  cure it, at three and a half times the texels' whole time (`level_08`, every 8th tile: 138 s for 40 s). But the few that found one
  say where the slit is. The directions about them are spread over it as evenly as the first were over everything, each counted
  for one of those it is near, and there are enough eyes again. The test holds places 1 cm apart to 0.1
  (`eyes.rs`, `what_few_eyes_see_is_seen_as_beside_it`).
- **The order they are tried in.** The search ends when it has enough, so its first directions have to be spread evenly too. Each now
  comes the golden section of all of them after the one before. By the step before that, 7,919, the first 2,048 of 8,192 left
  holes 35 times as wide as even ones.

**The footprint** (`texels.rs`). A texel is read by the 5 cm filter, so one point under a leaf would darken the open floor
around it. Where a face lies within √2 texels, a texel is the mean of its own point and four a quarter of a texel off, each
as much as the filter takes of it there and as much as it is open. With nothing open it has no value and its neighbours'
is taken.

**What a closed direction gives** (`look.rs`, `paint.rs`). A face that closes a direction is lit too and gives a part of that light back; black, it darkened
corners more than it should. So a closed direction gives the light on the face it meets times what that face gives back: the game's own colour for
it (section 1), and for a leaf also what comes through. The light on that face is asked for in the same way, `--bounces` times (2). No constant is in it.

**The contact shade** (`--contact`, metres; `look.rs`, `Way::contact`; 0.25 for the maps, 0 without it). A place has less than its true light
by the mean, over its directions, of how near a face closes each: 1 at a touch, 0 from `--contact` on. A floor under a board 5 cm over it
keeps 0.36 of its light, 0.96 under one 20 cm over it. This is no light's work and darker than true, chosen for the picture (the
owner, 2026-12-27: "we are fine with departing by making picture better"): it holds together what meets in a corner. It is multiplied into the
texels' received share, the colour's tint stays, and the grids do not have it, so a thing that moves is not darkened by it.

**What the lights read.** A face stops a lamp's own light whatever it gives back of the light around it. So the coarse pages and the grids hold the open
share by the faces alone as well, and the lights' direction term is bounded by that (`baked_ao_resolve.ps`, `clear`).

**The colour of what the faces give back.** The bake follows a red, green and blue beside the brightness,
by the faces' own textures (`Gives::tint`). The brightness is reckoned as before. The coarse pages hold the colour alone, the received share's red, green and blue for a brightness of 1: it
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
730 points of Vector without plants and backgrounds, light followed over two faces, by the distances:

| | mean | darker half | under 0.1 |
|---|---|---|---|
| 1 to 2 m | 0.559 | 0.300 | 8.0 % |
| 0.5 to 2 m | 0.590 | 0.335 | 6.9 % |
| 0.5 to 1 m | 0.657 | 0.408 | 5.1 % |
| 0.25 to 1 m | 0.683 | 0.444 | 3.7 % |

The maps are baked by the last line.

**What the bake does not know.** It takes the light around as even: it knows the faces and their colours, not the lamps' and the sun's light on them, and the
distance stands in for the difference. The eyes are where a player's can be: inside walls and under the map the bake says nothing true.
`--light` bakes the map's own light too; no map ships with it ([baked-light.md](baked-light.md)).

**Tools.** `--sample <n>` bakes every n-th tile and writes the raw values, to time and compare builds; `bake-compare <folder> <folder> <project>` says how far apart
two finished bakes are, and `census` how far each is from rays.

**Reuse between modes.** Give the first bake `--keep <cache>`. It writes one `.aokept` per distinct scene,
named after the first project with that geometry. For example, with the same game, surfaces, games file and
bake settings on both commands, append these arguments to the two runs of `ao-bake`.

```
--out bakes --project level_07/day_4 --keep cache
--out bakes --project level_07/day_8 --project level_07/rain_8 --from cache/level_07-day_4.aokept
```

With `--from`, the baker matches placed models by their geometry, surface properties and normals. It bakes
new models and checks the rest tile by tile. A changed occluder, a change in which faces an eye sees through,
or a change in the cells available to eyes can change a tile. The first run keeps conservative bounds on the
paths of the rays, including how far they went looking for eyes in each direction. Where a ray could meet two
faces at the same distance, changing even distant geometry can make the card pick the other face. The baker
checks the affected texels again. The last bounce only uses the distance.
Earlier bounces can also ignore a tie when both faces have the same orientation, visibility flag and
lighting inputs down to the last bit. The baker always computes both grids for the new scene.

A single tie on a large floor used to cost the whole tile. If the geometry and all visibility
bounds pass, the baker can keep the unaffected fine texels of a one-sided tile. It recomputes
every footprint that includes a tied sample, all the coarse texels and every missing value.
The cache holds full precision before filling in those missing values, so changes to neighbouring
texels are included before rounding. Small or two-sided tiles and uncertain border probes still
cost the whole tile. A run that writes a new cache computes all the paths on a partially reused tile.

With three or more threads the scene's triangle tree, visibility cells and surface charts are
prepared together. Long rows of samples on triangles that extend past the play area are clipped
to the cell volume, using the same sample coordinates as a full scan. Up to four threads mark
walls, floors, ceilings and cutouts in separate copies of the cells. Combining those four bits
per cell before the flood makes the result independent of which thread draws which triangle.

On the card, one pass finds the first 64 visible eyes in search order and writes the count and
positions to a device buffer. The shading pass reads them after a compute barrier. This lets
the long search run without the lighting pass's registers or shared reduction storage.

Even on a tile that needs another bake, a point can skip an expensive search for a visible eye.
The first bake records unsuccessful searches with the exact point, normals, ray settings and
distances. A match is safe only when no removed face could uncover a blocked ray and no new eye
could lie along a ray. The light rays still run, including any tie between faces. When writing a
new cache, the baker searches again to record the paths through the current scene.

When a point required a second search through a narrow opening, the cache can also hold the resulting
shade. Such a result must have no ambiguous hit. Reuse additionally requires that no reachable eye
cell or face changed along any successful path, that the nearby faces see those eyes as before and
that no change reaches the light rays, including their bounces. The cache uses the greatest distance
in any direction for each of these tests.

On cards with 32-lane subgroups and ballot support, one vote gives all the lanes the ordered hits
of a batch of directions. Other cards count them with a shared mask. Both take the same directions
in the same order. Only bakes with lamps need the shader that computes the map’s own light.

Keep the cache outside the pack. It is an intermediate file, often larger than the finished bake. The next
run needs the same build, kind of graphics card, driver, settings and level box. If those change, start with
`--keep` again. Both switches work together to use one cache and make the next. Neither applies to
`--light` or `--sample`. A project with exactly the same geometry as another in one run already shares
its bake, so give those projects to the same command.

**Stopping during a scene.** Add `--checkpoint <folder>` to a surface bake to save each finished
batch of tiles. After an interruption, repeat the same command. The baker checks the saved batches,
discards a short final write and computes the missing tiles. It still has to prepare the scene and
compute both grids. A command with several scenes will start the already finished scenes again.
Leave them out when restarting, keeping the same level box and the same first project for the
interrupted scene.

The `.aoturns` file belongs in scratch space outside the pack. Only one baker can use it at a time.
It is removed once the scene's outputs are written. A damaged batch or a change to the scene, tile
order, settings, build, card or driver stops the bake. Use a fresh folder to start over. This works
with `--keep` and `--from`, and is unavailable for `--sample` or `--light`.

### 6.5 Facts from the code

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

### 6.6 Leaves, fences, panes, fixtures: a share for each side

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

**Ambient occlusion Off and SSAO** keep nothing of a map's bake in memory; Baked AO and Baked DO ask for the files again. The console's
`srp_baked_ao off` keeps them, to compare.

## 7. What is not in the bake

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
  `baked_ao/movers.shapes` (the pack `mover-shapes`) holds them for every model of the game data (773 KB; 5,684 models, 21,324
  boxes; made in 4 minutes), found by a key of the model's bounds and its surfaces' triangle counts, which the game's model holds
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

**Who receives and casts,** by the pixel's record (target slot 3, section 6.2):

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
