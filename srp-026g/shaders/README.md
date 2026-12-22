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

## Horizon AO (patch 240, #4291)

`tools/dev python3 srp-026g/shaders/horizon_ao_pack.py <new folder>`
builds `horizon-ao@14` from `sm_4_0/horizon_ao.ps`,
`sm_4_0/horizon_filter.ps` and `sm_4_0/horizon_temporal.ps`. Each has a
scalar version and a `_bent` version with the second color target. All
six are new families.
`tools/check horizon-ao` compares the files and manifest. `tools/check
ao-contact` exercises both effect compilation rounds and target lifetimes.

Turn on Horizon AO in Graphics and restart. Try Ambient occlusion High,
Ultra with and without SSDO, then Low and Off. Compare a flat wall at a
steep angle, a corner, a doorway in sunlight and a fence in motion.
`docs/notes/renderer-026g.md` 5.6 describes the scene gates and resolve.

For the edge case in #4451, draw either filter at 1919×10 with R32F
depth 4 except for depth 12 in the last column. Use a 959×5 R8 visibility
texture set to 255 except for zero in its last column. The depth of tap
958 comes from column 1917. No tap covers depth 12, so column 1918 must
stay white. Repeat at 1920×10 with 960×5 visibility. Now tap 959 uses
column 1919 and the last column must be black. Repeat with axes swapped.
The directional output on unsupported depth is neutral (0.5, 0.5, 0.5, 0).

For an isolated rail at the edge (#4453), use a 128×128 target, both
projection scales 1, AO strength 1 and ao_radius 1. Set the encoded normal
to (0.5, 0.5), the depth in column 127 to 4 m, columns 0–124 to 3.65 m
and the gap to sky depth (1,498 m). Repeat with projection scales 0.5
at 256×256, shifting the rail and the end of the nearer surface by 64
pixels and filling the extra space to the right with sky. The same view
rays now have a valid sky neighbour. Compare the middle 96 pixels of
the original rail against their counterparts in the padded view. The
half-size visibility should match and the R8 resolve should agree within
one code. Transpose the scene for the lower edge.

For glass over a floor (#4473): one-layer glass is written on odd rows
only, and the half-size pass reads odd rows only. The rows next to a
glass receiver show what is behind it, so a difference to either gives
a false slope. Down a screen column 1/z of a plane is a straight line at
any distance, pitch, field of view and render scale, and a sheet e above
a floor seen from a height h is off the floor's line by e/h of its 1/z,
whatever the distance. The receiver is on another layer than its
adjacent rows when it is off their line by more than 0.002 % of its
1/z, and either the rows two away continue its own line, or each of
them is on the receiver's layer or on the adjacent rows' line (all
within a quarter of that offset). Such a receiver takes its stored
normal, as an isolated rail does. A plane is on the line. A crease or a
smooth curve leaves the rows two away off both lines, and so does an
ordinary silhouette. The horizontal difference, horizon taps, spatial
filter and material are unchanged.

One-layer glass in Horizon AO (#4528, `horizon-ao@14`). level_07's
debris glass is three sheets of `tiled/window/glass` laid over each
other, 18, 24 and 26 mm over the hall's tiled floor (10 mm in places)
and 34 to 42 mm over the lower floor beside it.

- **The line** (`horizon_filter.ps`, and the same taps in
  `horizon_temporal.ps`). The resolve weighs its 16 half-size taps by
  how near their depth is to the pixel's, within 0.025 + 0.015 z, and a
  pixel with no tap in that took no shade at all (visibility 1). The
  taps are the odd rows. The floor seen through the glass is on even
  rows and e·z/h deeper than every glass row beside it; only the row
  three up comes back within reach, where three rows of the floor's
  slope make the difference up. Under the sheets 34 to 42 mm over the
  lower floor that is beyond 6 m of view depth at 1440 rows and beyond
  8 m at render scale 125: nearer, the floor under the shards had no
  shade, beyond it the glass's, on a line square to the view that
  walked with the eye. Every tap now keeps a weight of 0.0001, so such
  a pixel takes the mean of the taps around it; a tap at the pixel's
  depth outweighs the others ten thousand times as before. In the model
  below, with every receiver's visibility set to 0.6 (a shaded place),
  17 to 62 % of the floor's pixels under the three sheets had
  visibility 1 from 2 to 6 m at 1440 rows (22 to 81 % from 2 to 8 m at
  render scale 125) and under 1 % beyond; with the least weight none
  has, at any depth to 20 m. The cost: a pixel of a thing too thin to
  hold a tap of its own (a wire, a blade of grass off the odd rows and
  columns, with nothing of its depth within four pixels) takes the
  shade of what is behind it where it took none.
- **Its normal.** A row two away on another sheet is on neither line,
  so such a receiver was left to `tangent`'s rule for an isolated pixel,
  which asks 1 % of the depth to the nearer adjacent row: a sheet e
  over the floor seen from h has that only to (e - h/100)·F, 4.4 m for
  the 18 mm sheet from a standing eye at 1440 rows (5.5 m at render
  scale 125, none at all for a sheet under h/100). Past that line of
  equal view depth, which walks with the eye, the receiver took the
  slope from the glass to the floor under it. `layered()` now also takes
  a receiver that is off the adjacent rows' line by more than 0.2 % of
  its 1/z (no plane is: the depth's steps are far finer), with each row
  two away over that line on its side by up to three times as much. A
  crease, a curve and a silhouette put a row two away on the other side.
- **What occludes.** The search read the depth on every row, so down a
  line of taps the glass (odd rows) and the floor under it (even rows)
  alternated: a sheet two fingers over a floor shaded the floor beside
  and under it like a slab, by which rows the taps fell on. It now takes
  what occludes, the thin probe and the edge's continuation from even
  rows alone (`evenRow`): one-layer glass is not in the search, and the
  receivers (odd rows, the glass with its stored normal) see what is
  behind it. The cost: a thing one row high on an odd row occludes
  nothing until it is on an even one; a pane of glass shades nothing at
  its foot.

In a model of this source (numpy; the material's cut-out and opacity
textures, the three sheets, a 24-bit depth, 2560×1440, the eye 1.41 m
over the floor), `horizon-ao@11` with the first rule alone leaves no
receiver of the glass to the depth from 2 to 11 m, and after the filter
the glass has 0.96 to 1.00 of its light, the floor seen through it 0.86
to 0.99 and the floor between the shards 0.70 to 0.99, changing from one
half metre of view depth to the next. With both, all three are 0.995 to
1.000 from 1.5 to 20 m over either floor. Not drawn by a game yet.

`horizon-ao@4` took the rows two away only at a depth extremum and
within one percent of the depth. Two rows of a floor differ by about
2z/(hF) of z, F the focal length in pixels, so that held only to about
0.005hF (8 m at 1440p, 5.5 m with TAA at render scale 67). The receiver
stays an extremum to about eF (20 m and 13 m), and in between the glass
was black.

To reproduce, use a 192×128 target and projection scales 2260/192 and
2260/128. Set the encoded normal to (0.5, 0.5) and AO strength and radius
to 1. For zero-based integer row `y`, fill R32F depth with

```
down = 0.248 + sqrt(1 - 0.248^2) * (y + 0.5 - 64) / 1130
z = (1.396 - (y % 2) * 0.0174) / down
```

This models a sheet 17.4 mm above the floor, seen at a shallow angle.
The middle 96×64 resolved visibility should be white, and directional
alpha zero. Repeat with 0.03 to 0.9 in place of 0.248 (the floor from
46 m to under the feet), with gaps of 6 and 2 mm, and with 757 in place
of 1130 and two thirds of both scales (TAA at render scale 67): white
each time. Repeat with no gap as the solid floor control. In the 0.26g
client try `level_07/rain_ah` from (60.843, 22.184, −15.874), yaw
305.4°, pitch −15.9°, with TAA at render scale 67: the debris on the
floor just beyond the partition's lower frame, 7 m away. Step 2 m
closer and 3 m back, and compare at native size, where the band starts
farther away. Compare with the intact door panes.

The first person (#4508): the gun and the hands are drawn at their own
projection into the front of the depth range (`foreground_begin`
0x13E010: near 0.03, far 40, the viewport's greatest depth renderer
+A8h = 0.12). `copy_depth_rt.ps` turns that into view depth with the
world's near plane n (`near_far_invn_invf.x`, 0.05 m times the zoom):
n / (1 - 0.12 (1 - n / f)), at most 1.14 n. To the search a held gun
was an object 5 cm from the eye, within the map's radius (1.25 m on
`level_04` and `level_07`) of any surface nearer than that: a near wall
darkened beside the gun as it moved. `horizon-ao@6` takes no sample
nearer than 1.25 n as an occluder of a receiver beyond it; the first
person still occludes itself. Nothing else changes; the filter is the
same program.

The reach (#4508, the owner's 2026-12-21 "shadows still randomly appear
when I move"): up to `horizon-ao@6` the search took the map's
`ao_radius` as its radius in metres (1.25 m on `level_04` and
`level_07`), four times the release's contact reach (a quarter of it,
times z / (z + 1)). A blocker that far from a receiver is often one the
view does not show whole: the depth target holds only its front, the
thin probe reads one pixel beside it, and a step moves it across what
is behind. On `level_07/day_5` at (73.696, 25.730, -32.395) the corridor
wall beside a door arch darkened and cleared as the eye stepped 6 cm a
frame. `horizon-ao@7` searches half the radius (0.625 m there). To see
it, stand there with Horizon AO on and step sideways: the wall right of
the arch no longer shades and clears from frame to frame. What it gives up: the
shade from geometry 0.6 to 1.25 m away, such as a 0.4 m slot behind
crates (`level_04/evening_2` at (-38.085, 4.004, 27.965)), which is now
lighter than the release's contact line.

The edge of the view (#4521, the owner's 2026-12-22 "at the corners of
the screen shadows still disappear" and "as I move corner shadows change
at some angles"): up to `horizon-ao@7` a tap past the edge of the view
read zero and counted nothing, and the thin probe beyond a blocker read
zero there and took the blocker for a rail, so 85 % of its shade went
while the blocker was still in view. The probe also judged by depth: a
wall or pilaster seen at a slant recedes behind its edge, and its corner
shade came and went with the angle. `horizon-ao@8` stops the taps and the
probe at the last pixel of the view on their line, and calls a blocker
thin only where the surface beyond it is lower over the receiver's plane
or more than twice the radius from its edge; behind the first person the
blocker is taken whole. To see it, stand at map 340 (`v021d_level_05`)
eye (-22.368, 9.710, 18.661), yaw 197.8, pitch -6.5 and turn right: the
shade where the left pilaster meets the wall stays as it reaches the left
edge. What it cannot do: a blocker that has left the view (a ceiling
above the frame) or is behind the gun is not in the depth target, and its
shade still goes, now only once it has left. Thin beams that cross the
edge of the frame take a little more shade there than in its middle.

Kept from earlier frames (#4521, the owner's "I've been asking to fix that
for weeks"): a screen-space search cannot see a blocker that has left the
view or is behind the gun. With temporal filtering on (r_ssao_use_temporal_filtering
and post-processing High), patch 240 compiles a sixth technique on each
filter effect, `horizon_temporal(_bent).ps`, with the game's temporal
technique's binding list, and applies it in place of technique 3. The
game's history targets (rt 23, 25, 27, 30; made with the others at startup)
and its copies carry it: the visibility, the share of the search the
output saw (in the count target), the view depth and the directional
target. The resolve works out, from the depth and the place, the share of
the receiver's search that falls inside the view (eight directions, both
ways, the taps at (k + jitter) / 8 squared of the reach, by the search's
falloff); in the middle it is whole and the frame's own value goes out,
so nothing there comes from history. Where it is lower than the share
stored with last frame's reprojected value (bilinear, by view depth within
2 cm + 1 %), the earlier shade is kept as far as the missing share could
hold it; kept whole, its share goes on, so a still view holds it; kept in
part, the share falls and the rest goes in a few frames. A darker frame
there is followed half way a frame. Without temporal filtering the
spatial technique 4 stays.

The view past its edge (#4521, the owner's 2026-12-22 "where the corner
and screen ends the shadow doesn't cover left part", "this vertical cut on
a shadow is what slides"): a corner that leaves the view shades the
surface beside it from its part beyond the frame, which the depth target
does not hold. Up to `horizon-ao@9` that shade stopped on a line through
the point where the corner left the view, and the point slid along the
corner as the camera moved; history keeps only what an earlier frame saw.
`horizon-ao@10` reads past the edge what the edge shows, continued: the
1/z of a plane is affine on the screen, and corners are mostly two flat
surfaces meeting in a line. A tap of a search line past the edge takes
the surface the edge shows in its own column (row, at a side edge),
continued straight out by the flatter of the two slopes over its last
three rows, or where nearer, a surface seen two reaches to either side
along the edge (its slopes the flatter of two each way), continued over
it: at a corner leaving the top, the ceiling beside the exit point over
the wall. A surface more than 1 % nearer than what the edge shows in the
tap's column stands in front of it and is not continued there, so a box
crossing the bottom edge is not continued over the floor beside it. The
thin probe reads past the edge the same way. A line builds this only when
one of its taps or its probe falls past the edge; elsewhere the search
reads as before. The share of the search the temporal resolve counts as
seen is still the share in view: an earlier frame that saw the rest is
kept over the guess where it was darker. It costs a line that leaves the
view ten more depth reads, and each read past the edge three for one: in
rooms 1 to 6 m deep 15 to 28 % of the lines, 24 to 45 % more reads
of the search (not measured on a GPU). In a CPU model of the search and
spatial filter (rooms of planes and boxes at 3200×1800, against the same
search reading depth beyond the frame), wall–ceiling and wall–floor
corners leaving the top and bottom at 18 to 58° lost up to 0.29 to 0.41
of visibility beside the exit point and now lose none; a pillar crossing
the top lost 0.23, now 0.008 (0.016 too dark at its front edge). What it
gives up: something that ends just past the edge is continued: a 0.2 ×
0.3 m beam under a ceiling that ends 2 cm past the top leaves 0.019 too
much shade in the top rows beside it (0.006 at 10 cm, 0.002 at 20 cm). A
surface the edge does not show within two reaches (a ceiling corner just
above a level view, as on London) is not known; its shade goes as the
corner leaves, in a few frames with the history, as before. To see it,
stand where a corner leaves the top of the view (map 287
`v011w_level_03_4`, the lit brick wall where it meets the plaster, or map
340 at the pose above and pitch up) and strafe or turn: the shade beside
the corner reaches past the exit point to the side and no longer ends on
a vertical line that slides.

`horizon-ao@10` failed in the game (the owner, 2026-12-22: "now even the
wall itself changes lighting as I move", "not just corners"). The depth
comes from the 24-bit depth buffer (D24S8, `copy_depth_rt.ps`), so 1/z
comes in steps of 2^-24 (1/n - 1/f); @10's slopes from neighbouring
pixels carried a step per pixel, and the surfaces to the side were
carried two reaches and more: on a flat wall they stood a little in front
of it past the edge and shaded it, differently at every step and turn
(in the model with that depth: up to 0.16 on a lone wall 6 m away, 0 with
@9). `horizon-ao@11` takes every slope over 8 pixels, the flatter of two,
uses a surface to the side only where it is flat over them, and only
where it is nearer than the tap's own column by more than the depth steps
its slopes carry that far: a flat wall continues into itself. Not yet
played.
