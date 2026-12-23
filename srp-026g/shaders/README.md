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
| `god_rays_pack.py` | The live `god_rays.ps` (three-maps-021-lighting's, a falloff for each weather marker) with its reads of the mask only where the falloff leaves something of them, by its bytecode. Build with `tools/dev python3 srp-026g/shaders/god_rays_pack.py <three-maps-021-lighting pack folder> <new pack folder>`. |
| `unmarked_pack.py`, `unmarked.py` | `three-maps-021-lighting`'s atmosphere on geometry, sky and clouds, which ask for 18 weather markers on every pixel, with one test ahead of them: a weather without a marker goes straight to the game's own instructions, which stay token for token. `unmarked.py` also serves `post_blend_pack.py`. Build with `tools/dev python3 srp-026g/shaders/unmarked_pack.py <three-maps-021-lighting pack folder> <new pack folder>`. |
| `sm_4_0/present.ps`, `present_pack.py` | Present the 3D scene at window resolution before the HUD. Build with `tools/dev python3 srp-026g/shaders/present_pack.py <stock resources.db> <new pack folder>`. |
| `sm_4_0/hiz_copy_scene_depth.ps`, `sm_4_0/hiz_downsample_depth.ps`, `sm_4_0/hiz_fill_culling_results_buffer.ps`, `hiz_pack.py` | the hi-Z occlusion with exe patch 392 (renderer-026g.md 5.7): the depth levels (R16G16B16A16_FLOAT with the patch) keep the nearest depth and how far apart neighbouring depths are beside the farthest, and the test keeps the shipped one for the camera the depth was drawn with and says of a hidden bound how far the camera may step, toward each quadrant its occluders may come from, with it still hidden. Written over the game's programs (the test's shipped part rewritten from its blob); build the pack `hiz-travel` with `tools/dev python3 srp-026g/shaders/hiz_pack.py <stock resources.db> <new pack folder>`. |
| `sm_4_0/sun_shadow.ps`, `sun_pack.py` | the sun's shadow on the screen, all 32 permutations (renderer-026g.md 4.6): a tent filter of whole texels in place of the game's turned Poisson disc, and a cascade's rim mixed with the next cascade (exe patch 341). Written over the game's program; build the pack `sun-shadow` with `tools/dev python3 srp-026g/shaders/sun_pack.py <stock resources.db> <new pack folder>` (`/D SRP_SHOW=1` or `2` after them for a local look at the cascades or the rims). |
| `stock/sm_4_0/complex_post_process_blend.ps` and the headers beside it, `post_blend_pack.py` | the post blend (tone curve, grading, vignette; renderer-026g.md 10), the game's own source: it rebuilds the 12 shipped programs byte for byte. With `/D SRP_VIGNETTE_BRANCH=1` the vignette is jumped over while its power is 0: the pack `post-blend` (below). |
| `sm_4_0/filmic_curve.h`, `sm_4_0/filmic_colour.h`, `sm_4_0/filmic_histogram.ps`, `filmic_meter_pack.py`, `filmic_colour_proof.py` | Tone mapping on Filmic: the pack `filmic-meter`, compiled from the post blend above with `/D SRP_FILMIC=1`, and what its curve does to colour (below). Build with `tools/dev python3 srp-026g/shaders/filmic_meter_pack.py <three-maps-021-lighting pack folder> <new pack folder>`. |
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

The lighting pack's program asks for each map's marker (`atmosphere_parameters3.w`) in turn on every
pixel, and has the game's own curve in the last `else`. Every marker is further than 32000 from 0, so
the pack asks that once, first: without a marker the game's curve is taken at once. With one the program
is as before, after one test more.

Which program draws the blend, and what the pack changes:

| Permutation | Live program | In the pack |
|---|---|---|
| quality 0 and 1 (six keys) | `three-maps-021-lighting`'s; no vignette | that program with the game's curve first |
| quality 2 (three keys, one program), quality 3 without bokeh | `three-maps-021-lighting`'s: the stock program with a tone curve per map marker, the stock one last | that program with its end, after the grading table's read, taken from the compile with the define, and the game's curve first |
| quality 3 with the bokeh depth of field, without and with its image | the stock ones | the stock include records with the DXBC compiled with the define |

Vostok Radar Station (v0.11)'s weathers draw 0.11e's blend instead (`v011w/`, exe patch 350): another
family with a vignette of its own, not changed here.

```
tools/dev python3 srp-026g/shaders/post_blend_pack.py <stock resources.db> <three-maps-021-lighting pack folder> <new pack folder>
```

compiles the source as stock, stops unless all 12 programs are the shipped bytecode, then builds the
pack `post-blend` (`tools/check post-blend` does both and compares with the listed pack). Its
operations name the lighting pack's programs by hash. When those programs change, rebuild
`post-blend` over the listed lighting pack as a new version. `post-blend@2` and later keep the shooting
range exposure profile (marker 33021) in all ten variants that use the lighting pack. The two
quality 3 bokeh variants still use the stock programs.

## Filmic's colour (`sm_4_0/filmic_curve.h`, `filmic_colour_proof.py`)

Classic runs `f(x) = 1 - exp(-c x^1.2)` on red, green and blue apart. Its gain on a channel, `f(x) / x`, grows from
black up to `c x^1.2 = 0.3542` (level 149 of a grey) and falls past it. So in shade and middle tones a bright
channel draws away from a dark one, up to the ratio's 1.2 power, and past level 149 the shoulder washes colour out.
Filmic is for the second part: it puts the brightness alone through its curve. But filmic-meter@1 kept the light's own
ratios everywhere, so it lost the first part too: 0.84 to 0.94 of Classic's colour strength at the same brightness
up to level 100, warm colours 2 to 8 degrees toward yellow in the dark. The owner called the picture dusty.

Since filmic-meter@3 (@4 has the same blend) the colour is `f(min(x, t)) * max(1, x / t)` per channel, brought to
Filmic's brightness, with `t` the light where the gain is highest. There the curve's tangent runs through black, so
the function goes on along it: no seam, no level to choose, no strength to set. A colour whose channels are all short
of `t` is Classic's, one whose channels are all past it is as before (lamps keep their colour), and the brightness of a
grey is as before.

The 0.11 weathers (the maps named "(v0.11)") have no Filmic blend: each has a filmic curve of its own already, and
draws it under either choice. There the option changes the exposure meter alone, at most 5 levels of brightness
([v011-weather.md](../docs/notes/v011-weather.md), "Filmic tone mapping on these weathers").

`filmic_colour_proof.py <content packs directory> <filmic-meter pack folder>` runs the packed programs, Classic's and
filmic-meter@1's on a grid of colours and light, prints strength, hue and brightness by level and fails on a jump, a
reversal or a colour that is not as said here. It also shows that the 0.11 weathers' program draws the curve of each
weather's own numbers (`tools/check filmic-meter`); `tools/check filmic-meter-draw` shows that the exe picks it.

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
