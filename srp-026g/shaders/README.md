# 0.26g shader sources

HLSL sources of shipped 0.26g shaders, rewritten from the shipped bytecode, and the tools to compile
them into blobs the game loads. The game cannot compile HLSL: it reads the DXBC blobs in
`resources.db` (`shaders/sm_4_0/<family>.<ps|vs>/<permutation>`). What the shaders do and how the
frame uses them: [renderer-026g.md](../docs/notes/renderer-026g.md), sections 4, 12 and 13.

| File | What |
|---|---|
| `sm_4_0/point_light_accumulator.ps` | the point light's deferred accumulator, all 16 permutations |
| `sm_4_0/spot_light_accumulator.ps` | the spot light's, all 16 permutations |
| `sm_4_0/obb_light_accumulator.ps`, `sm_4_0/plane_spot_light_accumulator.ps` | the box light's and the plane spot's, all 8 permutations of each (shadow quality, shadowed) |
| `light_skip_pack.py`, `light_skip_proof.py` | the pack `light-skip`: the four families' programs with `/D SRP_SKIP_UNLIT=1`, each shown from its bytecode to draw what the installed one draws (below) |
| `sm_4_0/pcss.h` | soft shadows (PCSS) for both, compiled in only with `/D PCSS=1` |
| `fxc.sh` | the compiler, fxc under Wine |
| `fxc.nix` | fetches and unpacks that compiler from Microsoft's installer |
| `lights.sh` | `check`: rebuild and compare with the shipped blobs; `build`: blobs for a resources patch |
| `v011w/`, `v011w.sh` | 0.11e's atmosphere programs from source, for the 0.11 weathers (below) |
| `sm_4_0/ssao_contact.ps` | exe patch 240's ambient occlusion: 0.69d's contact occlusion (ssao_generate.ps) in 0.26g's SSAO pass, `/D SAMPLES=8` or `16`; written new, not rebuilt from a 0.26g blob |
| `ao.sh` | `pack`: the content pack `ao-contact` (`ssao_contact.ps` and `ssao_contact_hq.ps`, new families) for `release/content.tsv` |
| `sm_4_0/aberration.ps`, `overdose_pack.py` | the last post-process pass (aberration, sharpen, grain) as 0.26g draws it, and exe patch 94's overdose while `aberration_parameters.w` carries it; `overdose_pack.py <stock resources.db> <new pack folder>` builds the pack `overdose-view` (the four permutations with the aberration). |
| `sm_4_0/ssdo.ps`, `sm_4_0/ssao_filter_upsample.ps`, `ssao_filter_pack.py` | Directional occlusion reads full-precision depth at the centre of each sampled texel. The 3 × 3 upsample filter below post-process High keeps the centre SSDO tap when all nine neighbours are too close. A sky pixel (the far plane's depth) takes no taps in the first and the centre tap alone in the second, with and without SSDO (renderer-026g.md 5.6). Build `ssao-filter` with `tools/dev python3 srp-026g/shaders/ssao_filter_pack.py <stock resources.db> <new pack folder>`. |
| `sm_4_0/temporal_antialiasing.ps`, `taa_pack.py` | TAA history resolve and spatial fallback. Build with `tools/dev python3 srp-026g/shaders/taa_pack.py <stock resources.db> <new pack folder>`. |
| `sm_4_0/present.ps`, `present_pack.py` | Present the 3D scene at window resolution before the HUD. Build with `tools/dev python3 srp-026g/shaders/present_pack.py <stock resources.db> <new pack folder>`. |
| `sm_4_0/hiz_copy_scene_depth.ps`, `sm_4_0/hiz_downsample_depth.ps`, `sm_4_0/hiz_fill_culling_results_buffer.ps`, `hiz_pack.py` | the hi-Z occlusion with exe patch 392 (renderer-026g.md 5.7): the depth levels (R16G16B16A16_FLOAT with the patch) keep the nearest depth and how far apart neighbouring depths are beside the farthest, and the test keeps the shipped one for the camera the depth was drawn with and says of a hidden bound how far the camera may step, toward each quadrant its occluders may come from, with it still hidden. Written over the game's programs (the test's shipped part rewritten from its blob); build the pack `hiz-travel` with `tools/dev python3 srp-026g/shaders/hiz_pack.py <stock resources.db> <new pack folder>`. |
| `sm_4_0/sun_shadow.ps`, `sun_pack.py` | the sun's shadow on the screen, all 32 permutations (renderer-026g.md 4.6): a tent filter of whole texels in place of the game's turned Poisson disc, and a cascade's rim mixed with the next cascade (exe patch 341). Written over the game's program; build the pack `sun-shadow` with `tools/dev python3 srp-026g/shaders/sun_pack.py <stock resources.db> <new pack folder>` (`/D SRP_SHOW=1` or `2` after them for a local look at the cascades or the rims). |
| `stock/sm_4_0/complex_post_process_blend.ps` and the headers beside it, `post_blend_pack.py` | the post blend (tone curve, grading, vignette; renderer-026g.md 10), the game's own source: it rebuilds the 12 shipped programs byte for byte. With `/D SRP_VIGNETTE_BRANCH=1` the vignette is jumped over while its power is 0: the pack `post-blend` (below). |
| `stock/sm_4_0/vertex_base.vs`, `vertex_base_z_shifted.vs`, `vertex_base_unwrap.vs`, `vertex_base_bake_decal_occlusion.vs`, `vertex_base_shadow_batched.vs` and the vertex input headers, `skinned_vertex_pack.py`, `skinned_vertex_proof.py` | the vertex programs of every mesh kind, the game's own source: they rebuild the 240 shipped programs byte for byte. With `/D SRP_CONST_BONE_TABLES=1` the skinned ones read their bone tables from a constant buffer: the pack `skinned-vertex` (below). |

## The compiler

Every 0.26g blob's RDEF names `Microsoft (R) HLSL Shader Compiler 9.29.952.3111`: fxc.exe and
D3DCompiler_43.dll of the June 2010 DirectX SDK, flags `/Zpr /O3 /T ps_4_0 /E main`. Nothing of
the SDK is in this repository. `fxc.nix` takes it from Microsoft's own installer, pinned by hash:

```
url     https://download.microsoft.com/download/A/E/7/AE743F1F-632B-4809-87A9-AA1BB3458E31/DXSDK_Jun10.exe
sha256  705271dc83bfee54d9b94e028426e288d5f070784b7446d164f48ecfbb2a02cb  (SRI cFJx3IO/7lTZuU4ChCbiiNXwcHhLdEbRZPSOz7sqAss=)
fxc.exe             0e81a142e52f2852a6e4fa438c8617a4b230d92c306d42a24d5a5d4ea6c73a7b
D3DCompiler_43.dll  2f23182ec6f4889397ac4bf03d62536136c5bdba825c7d2c4ef08c827f3a8a1c
```

`nix build -f srp-026g/shaders/fxc.nix` builds it (the vostok flake's `dxsdk-shader-compiler` is
the same derivation); `fxc.sh` does so itself when `DXSDK_SHADER_COMPILER` is unset. fxc runs
under Wine with the native DLL beside it; Wine's builtin d3dcompiler is a different compiler and
must not be used.

## Checking the sources

```
lights.sh check <stock resources.db>
```

compiles all 48 permutations and compares them with the shipped DXBC. Expected, and the exit
status checks it: 16 of 16 point, 16 of 16 spot, 8 of 8 obb and 8 of 8 plane spot byte-identical
(container, checksum and all).
The SSDO result's direction is decoded on its own (`ssdo.xyz = ssdo.xyz*2 - 1`): decoded with a
`float4` multiply-add of all four channels, fxc schedules one `mov r4.w, l(1.000000)` one
instruction later in the four permutations with SSDO and shadows (B = 1, C = 1).

`lights.sh` reads the shipped blobs with `tools/re-kit/common/dbgrab` (build it with cargo; it needs
`tools/vostok-resources-db`, see `docs/RE-TOOLKIT.md`), or `DBGRAB=<path>`.

## Building blobs

```
lights.sh build <stock resources.db> <out dir>              # stock
lights.sh build <stock resources.db> <out dir> --pcss       # soft shadows
lights.sh build ... --pcss /D PCSS_LIGHT_RADIUS=0.15f       # with an option of pcss.h
```

write `<out dir>/shaders/sm_4_0/<family>.ps/<permutation>`: the shipped blob's include records with
the new DXBC. That folder is what `release/build-patch` packs into a resources patch for a local test.

The point and spot variants above are local builds. The manifest's `point-light-faces` pack
starts with the programs in the `three-maps-021-lighting` version listed in `release/content.tsv`.
The builders for `point-light-faces`, `light-skip` and `post-blend` check each input pack's
`pack.json` against its listed SHA-256 before compiling. Rebuild `point-light-faces` with
`tools/dev python3 srp-026g/shaders/point_light_pack.py <lighting pack folder> <new pack folder>`.
The builder compiles the `SRP_POINT_FACE` test with and without SSDO and inserts it before the
map selection in all eight shadowed point-light programs. This preserves the 0.21 lighting and
the native fallback. See [the stencil measurements](../docs/notes/renderer-026g.md#point-light-face-overlap).

`light-skip` goes over both. With `/D SRP_SKIP_UNLIT=1` the four sources take the SSDO read and the
shadow lookup inside `[branch] if ( diffuse != 0.0f || specular != 0.0f )`: the SSDO factor
(0.5^6 to 1.5^6) and the shadow (0 to 1) leave a term that is exactly 0 as it is, so the picture is
the same and a surface facing away from the light, or outside a spot's cone, costs no shadow taps.
Rebuild it with `tools/dev python3 srp-026g/shaders/light_skip_pack.py <stock resources.db>
<lighting pack folder> <point-light-faces pack folder> <new pack folder>`: 32 programs (12 point and
12 spot, shadowed or with SSDO; 4 obb and 4 plane spot, shadowed). In an installed point or spot
program the 0.26g body, which must be the source's without the switch, is replaced by the one with
it, and each shadowed 0.21 body (0.21d's bytecode: no source) gets the same test around its shadow
lookup, at the instructions the builder pins by the body's hash. The builder writes a program only
when `light_skip_proof.py` shows it equal to the installed one: both run symbolically, every path;
with the test true the same expressions, with it false the old outputs with each `0 * factor`
taken as the 0, the factor finite and not negative whatever its inputs. See
[renderer-026g.md 4.4](../docs/notes/renderer-026g.md#44-the-light-shaders-point_light_accumulatorps-spot_light_accumulatorps).

## The post blend (`stock/sm_4_0/`, `post_blend_pack.py`)

`stock/sm_4_0/` holds shipped programs' own sources: a file there, compiled as it is with the headers
beside it, is the shipped bytecode of every permutation of its family, container checksum and all.
A change of Skhid's to such a program goes behind a define in that file, so the file stays the
stock source and the pack's program has no copy of it. `complex_post_process_blend.ps` is the first.

The shipped program computes the vignette on every pixel and keeps it with a `movc` only while
`image_grain_parameters.w` (the environment's `vignette_effect_power`) is above 0.1: fxc flattened
the `if`. The power is 0 on every match map (`no-vignette-1.json`). With `/D SRP_VIGNETTE_BRANCH=1`
the `if` is a `[branch]`: one `if_nz` around the block's nine instructions (a `log` and an `exp`
among them; no texture read), the `movc` a `mov`. The picture is the same for every power: at or
below 0.1 the `movc` took the colour without the vignette; above it the same nine instructions run
on the same values, after one `if_nz` more (the lobby, whose power is 3).

Which program draws the blend, and what the pack changes:

| Permutation | Live program | In the pack |
|---|---|---|
| quality 0 and 1 (six keys) | `three-maps-021-lighting`'s; no vignette | no |
| quality 2 (three keys, one program), quality 3 without bokeh | `three-maps-021-lighting`'s: the stock program with a tone curve per map marker, the stock one last | that program with its end, after the grading table's read, taken from the compile with the define |
| quality 3 with the bokeh depth of field, without and with its image | the stock ones | the stock include records with the DXBC compiled with the define |

Vostok Radar Station (v0.11)'s weathers draw 0.11e's blend instead (`v011w/`, exe patch 350): another
family with a vignette of its own, not changed here.

```
tools/dev python3 srp-026g/shaders/post_blend_pack.py <stock resources.db> <three-maps-021-lighting pack folder> <new pack folder>
```

compiles the source as stock, stops unless all 12 programs are the shipped bytecode, then builds the
pack `post-blend` (`tools/check post-blend` does both and compares with the listed pack). Its
operations name the lighting pack's programs by hash. When those programs change, rebuild
`post-blend` over the listed lighting pack as a new version. `post-blend@2` keeps the shooting
range exposure profile (marker 33021) in all four variants that use the lighting pack. The two
quality 3 bokeh variants still use the stock programs.

## The skinned vertex programs (`stock/sm_4_0/vertex_base*.vs`, `skinned_vertex_pack.py`)

`vertex_base.vs` is the vertex program of every mesh kind: `vertex_input.h` picks one header by
`CONFIG_VERTEX_INPUT_TYPE` (0 `null_mesh`, 1 and 2 `static_mesh`, 3 to 6 `skeleton_{4,3,2,1}_bones_mesh`,
7 and 8 `particle`, 9 `particle_beamtrail`, 10 `decal`, 11 `grassmesh`, 12 `postprocess`, 13 `wires`,
14 `user`), each with the input and output structures and `fill_output_vertex`. Four more families are
the same program with a change: `vertex_base_z_shifted.vs` (the clip depth past 50 pulled in by 0.0002),
`vertex_base_unwrap.vs` (the mesh laid out on its uv, for bakes into its texture),
`vertex_base_bake_decal_occlusion.vs` (seen from a decal's projection) and `vertex_base_shadow_batched.vs`
(the static meshes in another layout: `STATIC_MESH_VERTEX_INPUT_SHADOW_BATCHED`). All 240 shipped
permutations of the five rebuild byte for byte. `vertex_input.h` also names
`static_mesh_vertex_input_lpv.h`, the layout of families whose sources are not here yet.

The skinned headers write `TEXCOORD7`: two values per bone, from `bone_weights.h`'s two 80-entry tables,
blended by the vertex's bone weights. The tables are `static float`, not `const`, and fxc keeps them in
two indexable temps: every vertex of a skinned mesh, at every level of detail, stores all 160 values
and then reads two per bone. With `/D SRP_CONST_BONE_TABLES=1` they are `static const`: the same 160
floats in the program's immediate constant buffer, nothing stored, each read an operand of the
instruction that used it.

| Vertex type | Instructions a vertex, shipped | With the define |
|---|---|---|
| 3, four bones (LOD 0; LOD 1 and 2) | 329; 276 | 162; 109 |
| 4, three bones | 303; 262 | 138; 97 |
| 5, two bones | 277; 248 | 114; 85 |
| 6, one bone, as `weapon-decal-uv` draws it | 259; 245 | 98; 84 |

(`vertex_base.vs`; the programs have no branch. The other families differ by a few instructions.)

The outputs are the same, shown twice for each of the pack's 48 programs against the one it replaces:

- `skinned_vertex_proof.py` runs both from their bytecode, symbolically. The reflection, both
  signatures and every declaration but the tables' are the same bytes, and every output component is
  the same expression: the same operations on the same inputs and constants, the table reads the same
  tables (the 160 floats bit for bit, the stored literals against the constant buffer's rows) at the
  same indices. One thing is taken as equal: a product with its operands in the other order, which the
  four- and three-bone programs have once per table (`table * weight` became `weight * table`). The
  builder writes no program without it.
- `tools/checks/skinned_vertex.c` runs both on a software Direct3D 11 device (Wine's, on llvmpipe)
  with the same 4096 vertices and constants and captures every output with stream output: bone
  indices at both ends of the tables (0 and 79) and between, weights of one bone, even shares, shares
  that sum to 1 and weights that do not (some negative), vertices with and without `weapon-decal-uv`'s
  tag. All 48 pairs write the same bits. A table value changed by one unit in the last place is found
  (tried by hand on entries 1 and 79).

Immediate constant buffers are not new to the game (the stock `ssao_filter_upsample.ps`, `ao-contact`'s
and the temporal resolve's programs have one); these are its first vertex programs with one.

A bone index of 80 or more reads outside the tables, as it reads outside the 80 bone matrices (zeros):
there Direct3D leaves the old program's read of its temp undefined and gives the new one's read 0 (the
Direct3D 11.3 functional specification, 7.3 and 7.5). Not covered by either proof.

Which program is live, and what the pack changes:

| Programs | Live program | In the pack |
|---|---|---|
| types 3 to 5 of the five families (36) and type 6 of `vertex_base_z_shifted`, `vertex_base_bake_decal_occlusion`, `vertex_base_shadow_batched` (4) | the stock ones | the stock include records with the DXBC compiled with the define |
| type 6 of `vertex_base.vs` (7) and of `vertex_base_unwrap.vs` (1): the weapons | `weapon-decal-uv`'s: its splice of the stock program (`../scripts/weapon-decal-uv/shaders.py`: the atlas coordinates in `TEXCOORD15`, the unwrap in the atlas), which the builder checks | the same splice of the program compiled with the define |
| `vertex_base_shadow.vs`, `vertex_base_lpv.vs`, the other vertex types | no table in them | no |
| `vertex_base_offscreen_particle_lighting.vs` (128 skinned programs), `forward_sky.vs` (4) | the stock ones, with the tables | no: their sources are not recovered |
| `vertex_base_z_shifted.vs` under the keys with displacement (4 skinned programs) | `forward-effects`' (0.44a5's bytecode) | no: no source |

```
tools/dev python3 srp-026g/shaders/skinned_vertex_pack.py <stock resources.db> <weapon-decal-uv pack folder> <new pack folder>
```

compiles the five sources as stock, stops unless all 240 programs are the shipped bytecode, then
builds the pack `skinned-vertex` (`tools/check skinned-vertex` does both, compares with the listed
pack and runs the pairs). Its operations name `weapon-decal-uv`'s programs by hash: a version of that
pack that changes them stops `release/build-content` until this pack is built again over it, as a new
version.

## 0.11e's atmosphere programs (`v011w/`, `v011w.sh`)

`v011w/composition_v011w.ps` adapts the 0.11e light resolve to the 0.26g G-buffer and shadow texture.
`../scripts/v011-weather/make_composition_pack.py` emits this family at all stock composition keys.
The shader mask and files ship together. The 0.26g adapters for composition, environment probes,
ambient occlusion, bloom, lens flares, motion blur, temporal AA, aberration and the three post variants use the target
engine's bindings. `ssao_accumulation_low` is 0.11e's depth comparison with 16 taps (ambient occlusion quality 1; shipped in
pack v011e-radar-fog@20, drawn by no exe since patch 240 draws `ssao_accumulation_hq` at quality 1 too);
`ssao_accumulation_hq` is the program 0.11e draws at quality 2 and 3, written from its blob (no source survives).
`god_rays` is 0.11e's god rays at post-process quality 3, written from its blob for 0.26g's inputs only (its
falloff exp(-20 d^p), 0.26g's pre-squared `engine/sun_rays`, a linear result).
The target gather keeps the eight highlights from the original's two-output draw. A separate
sum shader replaces the five additive draws. The lens shader includes the local halo and
six ghosts found in the 0.11e bytecode. The original source
comparison below covers the donor programs. Use `../scripts/v011-weather/views.json` and `compare.py` to measure the adapted resolve.

The 0.11 weathers' programs (`../docs/notes/v011-weather.md`). `v011w/` is vostok's 0.10b shader
sources (`resources/sources/shaders/sm_4_0`, vostok commit 2abd75e36, GPL-3.0 as this repository): the
four atmosphere programs, the post blend and the headers they include, with 0.11e's changes (the additive
fog's near fade, the scattering tables' atmosphere; the post's exposure key, shoulder add-back, dark
desaturation after the tone curve, light scattering in the bloom's place, grading at every quality,
vignette from quality 2, bokeh at quality 3 only) and a switch `TARGET_026G` for 0.26g's constant layout;
and the rain's wet pass, `wet_sufrace_normal_modify.ps` (0.10b's as it is), whose `TARGET_026G` form reads and
writes the roughness in 0.26g's surface parameters (exe patch 130's 0.11 twin of effect_wet_surface).

```
v011w.sh check <0.11e resources.db>               # 50 donor variants including 24 post blends, 4 SSAO and 2 translucency qualities
v011w.sh build <0.26g stock resources.db> <out> [--twin] [program ...]   # for 0.26g (pack v011e-radar-fog)
```

For 0.26g, `TARGET_026G=1` declares 0.26g's `static_globals` (as `sm_4_0/point_light_accumulator.ps`),
drops the per-program `near_far_invn_invf` (0.26g has it there) and declares the tables in 0.26g's order;
the engine finds every other constant and texture by name.

## Temporal reconstruction below native resolution (#4293)

`tools/dev python3 srp-026g/shaders/temporal_upscale_pack.py <output>`
builds `temporal-upscale@4`. Its one shader uses the projection, object flags,
depth encoding and jitter sequence in `sm_4_0/temporal_antialiasing.ps`.
Review those two shaders together when the temporal AA contract changes.

`tools/check temporal-upscale` compares the rebuilt pack with the pinned one.
`tools/check temporal-upscale-draw` runs startup, the render-window hooks,
effect compilation, projection jitter, history, motion blur, final draw and
fallback in Unicorn. See `docs/notes/renderer-026g.md` §10.1 for the choices
and their test limits.

### Fast, unmarked edges (#4448)

Version 2 uses the four corner colours already read in each frame. If
their mean differences point in opposite directions, a moving strip can
have replaced one edge with the other while preserving the local mean.
An isolated peak or trough in the old frame can give the same false
match. Both tests increase the weight of the new frame. Gradients that
point in the same direction weaken the peak test to retain fixed detail.
This operates only on changed pixels without an object motion marker.
The compiler reports 615 instructions (up from 577), still 27 temporary
registers and the same texture operations.

To reproduce the narrow-strip failure, shade a 64×44 scene into 97×65
RGBA8. Set depth to four, velocities to zero, background to 18/255 and
strip colour to 237/255. Use the eight projection phases twice. On frame
`f` (starting at zero), show a 3.12 display-pixel-wide vertical strip
centred at `0.15 * 97 + 3.5 * f`. After the first cycle, measure absolute
error more than 1.8 pixels behind the strip. On RTX 3060 Ti DXVK the
largest residual went from 206/255 to zero. A wider sweep of 234 speeds,
widths and phases per axis at 67% still found peaks of 112 horizontally
and 110 vertically, down from 207 and 208. The number of sampled pixels
above 60/255 across those sweeps fell from 34 to five. At 85% neither
version left such distant trails in this sweep. Over the same frames
the 67% static checkerboard retained its 12.77/255 frame-to-frame RMS.
The slower four-pixel strip lost its trail but its RMS against subpixel
coverage rose from 17.60 to 18.17. Faint or equal-luminance edges can
still evade the test. Review both moving particles and foliage in motion.

### Equal-brightness edges (#4464)

Version 3 compares the gradient and the old peak with the current
neighbourhood in each colour channel. Use the strongest response to
choose a single refresh weight for all three channels. At almost the
same luma, (237, 18, 18) on (18, 107, 134) had previously passed both
tests. The shader still uses 27 temporary registers and the same samples.
The compiler reports 616 instructions.

`tools/check temporal-upscale` runs the strip above in grey and again in
these colours on a software D3D11 device. It checks the trail, the strip
centre, the RMS error against pixel coverage and the depth stamp at both
scales. In the 67% case the peak red residue fell from 207/255 to zero.
At 85% neither version left a distant trail, but version 2 could still
blur the strip itself.

On an RTX 3060 Ti the same 234-case sweep per axis with these colours
reduced the number of sampled pixels with a trail above 60/255 from 34
to five at 67%. Fixed rails retained their frame-to-frame RMS. The
largest increase across nine stationary checkerboards was from 14.001
to 14.063 levels. Fainter changes can still leave trails. In the moving
strip test with (175, 57, 38) over (29, 32, 80) the peak fell from 138
to 95 levels at 67%.

A replay check repeated the draw with the same live inputs, including
the same history, on separate targets. At 1920×1080, the version 2 and
3 outputs agreed in 216 rainy samples at 67% and 218 at 85%. At 67% in
the evening, four pixels changed over 224 samples, by up to 17 levels.
No marked geometry or depth stamps changed. The repeated live draw
matched the game's output in all 658 samples. This isolates the decision
in one frame. It cannot measure the differences that accumulate between
playthroughs. Seek footage with fast, saturated effects before adopting
these two corrections.

### Still depth edges (#4512)

Grass, a fence or a floor seen at a slant puts a depth step under nearly
every sample. Version 3 took each for a silhouette: it reconstructed and
bounded the sample from its own surface's taps alone, dropped history
stamped with the other side's depth and took at least 0.55 of the frame.
The jitter picks a side each frame, so a still blade's outline was the
side of the frame, stair-stepped, and changed on every frame.

Version 4 reprojects the 3×3's nearest and farthest depth with the camera
alone. While they land within half a pixel of each other and no object
vector is in the 3×3 (a still or turning camera; the wind writes no
motion), the edge is settled: it is reconstructed and bounded from all
nine taps, keeps a history tap while the depth that tap saw is still in
the 3×3 (a blade the wind took away is not), and has no floor. A settled
pixel, and any flat one of the world, reads its history through native
TAA's cubic where all four taps are its own and in motion takes what
native TAA takes of a frame (at least 0.35 once it moved half a pixel,
where version 3 took up to 0.70). Where the sides part, walking past a
near edge, or an object is there, nothing changed. The compiler reports
941 instruction slots (from 616), 32 temporaries, 34 loads and 10
samples (from 25 and 5); the new loads and samples run only at depth
edges and settled pixels. Not timed.

Headless bursts at the owner's three grass views on `level_04/evening_2`,
2560×1440, the scene clock stepped a frame time (#4503): the share of
grass pixels changing by more than 24/255 from one frame to the next fell
from 8–15 % to 0.06–0.13 % with the camera still (native TAA 0.03–0.12 %)
and in a 4°/s turn from 6.6–12.7 % to 0.4–1.6 % at 60 frames a second
and from 7.4–15.6 % to 1.2–5.1 % at 30 (native TAA 0.1–0.8 % and
0.6–3.2 %). Pixels more than 24/255 off the frame with anti-aliasing off,
2 px or more from its outlines (what a history left behind), fell from
0.02–0.05 % of the grass to 0.004–0.010 %.
