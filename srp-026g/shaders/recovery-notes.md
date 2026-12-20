# Reconstructing the 0.26g shader sources

These are the experiments behind [the reference build](README.md#reference-build). The observations
are in the order they were made. Counts in earlier experiments describe those intermediate sources.
Use [families.tsv](families.tsv) for current compiler results and `tools/check shader-recovery`
for the complete comparison. The 0.21d overlay is a donor for 0.26g lighting and a reference for
comparing shader behaviour. It is never required to verify 0.26g.

## Particle clamps

The June 2010 compiler sometimes folds the upper bound of a nonnegative quotient into a
saturating divide. The decision also affects the edge fade, and changes with the constants in
the inlined function, even when later optimization removes them. Searching across clamp forms,
the spelling of the square, the redundant material fill and local initializers gave a combination
for each of the 130 affected permutations. `offscreen_pixel_clamp.h` selects those forms by the
material and quality macros already passed to the pixel program. The vertex program keeps its
own formulation. Compiling all 4,320 pixel variants gives 4,216 direct matches, including these
130. The remaining 104 differ in placement of temporaries for two scrolled normal samples.

## Scheduled code

The final comparison checks bytes, including literal bits and the container checksum. Printed
assembly rounds its literals. A listing diff missed a one-ULP difference in each of the rain
phase (π) and probe normalization (2π). Both constants now have enough significant digits in
HLSL. Simply counting opcodes or comparing printed listings would miss errors like these.

`stock_schedule.py` takes the compiler output alone. The following nine SHDR inputs are pinned
by SHA-256. A changed input receives no transformation and the independent full comparison
fails if it differs from stock. No stock instruction stream or expected output enters this step.

| HLSL | Keys | Difference resolved in SM4 |
|---|---:|---|
| `offscreen_particle_lighting.ps` | 104 | Three register assignments for distortion. Keep the two normal lengths in separate lanes. |
| `filter_fog_ambient_occlusion.ps` | 1 | Pack both coordinates together in the inner loop. |
| `fill_environment_probe_face_diffuse.ps` | 1 | Place each loop counter beside its sum and accumulate the colour before the count. |
| `ssao_hemisphere_stable_radius.ps` | 1 | Issue the last direction's far tap before computing the expected depths. |
| `resolve_particles.ps` | 1 | Evaluate `3 - quadrant` once before shifting it for the offset table. |
| `rain_sprite_drops.vs` | 1 | Preserve the shipped multiplication order of the fall and offset. Reassociation can change rounding. |
| `terrain_gbuffer_pass.ps` | 1 | Pack three parallax results in y,z,x and initialize the last layer in one move. Preserve the compiler's NaNs for this degenerate input. |

The probe, terrain and particle resolve schedules also account for differences in the compiler's
STAT counters. The pack scripts do not rely on these schedules. A new pack must check the
actual program it replaces. For a scheduled family, testing its direct compiler result alone
does not establish that it draws the stock picture.

## Recovery commands and observations

**What source exists.** No build ships source text: every `resources.db` from 0.10b to 0.26e holds
bytecode only (`shaders/sm_4_0/` and `shaders/masks`), and the 0.69d archives too. The only blobs with
source inside are seven `/Zi` blobs of 0.1.1a (SDBG chunks: `god_rays.ps` and six
`complex_post_process_blend.ps`), already mined by vostok. The source trees are therefore
vostok's `v0.10b` branch (`resources/sources/shaders/sm_4_0`, GPL-3.0, github.com/srp-survarium/vostok):
GSC's 2010 source drop brought to 0.10b's ship state, all 3,402 0.10b blobs byte-proven
(`docs/shaders.md` there); `v011w/` (0.10b with 0.11e's edits, for the 0.11 weathers); and `sm_4_0/`.
Every 0.26g family's bytecode was also compared with each older build's: 0.26e ships 14,605 of 0.26g's
14,745 permutations, 0.23h 3,982, 0.21d 2,672, 0.20e 789, 0.1.1e 266 and 0.10b 263 (column
`same_bytecode_in`). The include records show 0.26g's shared headers rewritten in 2013-12..2015-01, after
0.23h: the source to start from is 0.10b's, edited.

**The harness** (`tools/dev python3 srp-026g/shaders/recover.py ...`, its header has the details):

```
recover.py perms   <db> <family>               permutations, their /D, signatures, include records in order
recover.py listing <db> <family> [<perm>]      fxc's disassembly of a shipped blob (reflection included)
recover.py check   <db> <family> <source>      compile every permutation and compare; --perm, --define,
                                               --diffs N: the first N disassembly diffs
recover.py inventory <db> <out> label=dir ...  every family against each tree's file of its name
recover.py builds  <db> <other db> ...         per family, the permutations whose bytecode others ship
recover.py headers <db> [<other db> ...]       each included file's versions (mtimes) and families
recover.py registry <db>                       the macro of every slot of the permutation names
recover.py verify  <db>                         check the full 0.26g build, including schedules
recover.py tables  <db> [--build 0.21d=<db> ...] [--vostok <dir>]
recover.py vary    <db> <family> <template> [--tree <dir>] [--as <file>] [--perm P ...]
                                               every combination of the template's //[[ a //|| b //]] blocks,
                                               ranked: identical permutations, then listing lines apart
```

It needs only the db's path (and dbgrab, as `lights.sh`): the permutation name of a blob is one slot per
macro of the engine's macro list, the value where `shaders/masks` lists the macro for the family, `_`
elsewhere. The lists are read from the exes (0.26g `fill_shader_configuration_macros` 0x3C9B80 after
five option globals; 0.21d's from its PDB's exe; 0.10b's from vostok) and the db picks the one that
agrees with every slot its own names fix and parses all of them: 0.26g (67 slots, 14,745 names),
0.21d (67, 19,236), and 0.10b; 0.20e, 0.23h and 0.26e parse with the 0.21d or 0.26g list. fxc runs are
cached by their inputs (`~/.cache/skhid-shader-recover`, kilobytes a run) and run four at a time.

**Verdicts.** `identical`: byte for byte. `close`: same declarations, signatures and reflection, same
opcodes, another order or other operands (scheduling, operand order); not a pass. `differs`: anything
else, with the first differing lines of the two listings. In the inventory `near` is a family whose
sample differs but keeps its instruction counts within 10 % on average, `far` beyond, `error` a source
that does not compile with the build's macros (inventory compiles at most 64 permutations a family,
spread over its names, `of 64` in the cell).

**The tables are written by `recover.py tables`, never by hand** (after a family is recovered, run it
and commit the tables with the source):

```
recover.py tables <0.26g db> --vostok <v0.10b>/resources/sources/shaders/sm_4_0 \
    --build 0.26e=<db> --build 0.23h=<db> --build 0.21d=<db> --build 0.20e=<db> --build 0.1.1e=<db>
```

(`/mnt/toshiba/surv-resources/<build>/resources.db` here, 0.1.1e's in `app/`; a minute with the fxc
cache warm; 0.10b's db is no longer here, its counts stay as the first inventory found them). A build
whose db is not given keeps its counts from the table as it was, and so does
`source_0.10b` without `--vostok`; it prints what it kept and the summary of the `stock` column.

**families.tsv** (0.26g): `stock` the recovered state (`stock/sm_4_0/`, every permutation compiled),
`source_0.10b` and `source_0.11e` (`v011w/`) each tree's file compiled as it is (64 permutations at most),
`source_repo` (`replacement` where `sm_4_0/` has Skhid's own program of the family's name: not stock,
not compiled), `closest_source` (the tree whose file compiles closest: state, then instruction-count
distance), `same_bytecode_in` (the builds that ship the same bytecode for that many permutations),
`frame` (the sections of `../docs/notes/renderer-026g.md` naming the family) and `cost` (only what the
notes measured: the one column written by hand, which the command keeps). 286 families, 14,745 permutations; the
0.10b file of the family's name compiled as it is:

```
                  families   permutations
identical             79           79      (one-permutation utilities)
near                  54          698
far                   58        1,747
error                  3        6,819      gbuffer_pass and forward_lighting use 0.10b macros 0.26g dropped
no 0.10b source       92        5,402      composition, ambient_light, sun_shadow, offscreen particles, ...
recovered (stock/)   279       10,360      families with every permutation identical directly from fxc
partial                 7        4,385      4,275 identical directly, 110 after explicit scheduling
```

**families-021d.tsv** (0.21d, 288 families, 19,236 permutations): the section "0.21d" below says its
columns. The `same_bytecode_in_0.26g` column counts earlier keys whose exact program appears in the later family.

### The recipe, family by family

1. `perms` the family: the include records list, in order, every file fxc opened, so they give the
   headers and their `#include` order; their mtimes date each file (one mtime is one version: a family
   whose permutations show two mtimes of a header was compiled at two times, its permutations may need
   two versions).
2. Copy the 0.10b file (and any header `stock/` lacks) into `stock/sm_4_0/` and `check` it. Read the
   diff: reflection first (`$Globals` and cbuffer members in declaration order, resource and sampler
   slots in declaration order of the used ones), then signatures (semantic spelling and case are kept,
   every struct member takes a slot), then code.
3. A difference shared with other families belongs in a header: fix it there and rerun the inventory
   of `stock/` (`recover.py inventory <db> <out> stock=srp-026g/shaders/stock/sm_4_0`, seconds with the
   cache) so nothing recovered breaks.
4. When the instructions match and only their order or operands differ, move statements before rewriting
   expressions, then try operand orders; vostok's `docs/shaders.md` lists fxc 9.29's habits. Many
   spellings at once: write the variants as files beside the header copies and run them through
   `recover.Fxc(4).map` with `recover.verdict` (the fog's mie term below took 60 at once, 16 s).
5. A family is recovered when `check` says `N/N identical`. Commit the file and the header edits; a
   header edit is proven only for the families that read it.

### Recovered

The shared headers, from 0.10b's: `common.h` no longer includes `common_policies.h` (no 0.26g record
lists it); `common_cbuffers.h` has 0.26g's `static_globals` (the light shaders' layout, with
`near_far_invn_invf` in it, so `gbuffer.h` loses its loose one) and 0.26g's six-member
`material_parameters` (as `gbuffer_pass.ps`'s reflection shows); `gamma_correction.h` is 0.26g's sRGB-like
curve (2.4, `* 1.055 - 0.055` out, `(x + 0.055) / 1.055` in; the decode as composition reads it, not yet
proven by a recovered family). The rest of the copied headers are 0.10b's, proven only as far as the
families above read them.

| Family | Permutations | From 0.10b | Time |
|---|---|---|---|
| 79 utilities (`families.tsv`) | 1 each | as they are, with the 0.26g headers | minutes |
| `fix_irradiance_texture.ps` | 1 | 0.26g passes no `GLOBAL_ORGANIC_IRRADIANCE_TEXTURE_SIZE`: defined in the file (1024) | minutes |
| `copy_image.ps` (two draws a frame) | 1 | the gamma curve; its input is `SV_POSITION` + `TEXCOORD0` (the post-process passes left `v2p_TL`, which keeps `COLOR`) | 20 min, the first |
| `atmospheric_scattering_on_geometry_mul.ps` (fog) | 1 | the 0.26g `static_globals`; includes `atmospheric_scattering_common.h` | 10 min |
| `temporal_antialiasing.ps` (stock resolve) | 1 | object motion weighs the screen motion by its `.z`, and a second read of it (`s_linear`) at the reprojected point keeps the object's motion where an object was | 5 min |
| `atmospheric_scattering_on_geometry_add.ps` (fog) | 1 | the mie table read at (0.92, 0.5) times the scattered red, 50 and a Cornette-Shanks phase (g = -0.995, at most 1000), and 0.11e's fade over the first quarter; tables bound mie first | 45 min: the last two instructions were fxc moving `* 50` into the `mad` until the mie term was written before its phase |
| `vertex_base.vs` | 153 | the vertex input headers below; the program itself is `fill_output_vertex` | the group |
| `depth_accumulate.ps` | 144 | includes `common.h`, `material.h`, `vertex_input.h` (the records' order); the alpha test reads `get_material_parameters(input).tc` | minutes |
| `z_only.ps` | 93 | as `depth_accumulate.ps`, `t_base` through `s_anisotropic` with `CONFIG_TDIFFUSE`, alpha 0 without | minutes |
| `vertex_base_shadow.vs`, `vertex_base_lpv.vs`, `vertex_base_shadow_batched.vs` | 80, 15, 42 | `vertex_base.vs` with a switch for the headers (below) | minutes |
| the editor views: `editor_accumulate_overdraw`, `_selection`, `_geometry_complexity`, `_shader_complexity`, `_texture_mip_level`, `_wireframe_accumulation`, `_texture_density`, `_vertex_alpha`, `_apply_wireframe` | 60, 14 each, 1 | 0.10b's bodies over `material.h` and `vertex_input.h`; their own uniforms after the includes, `selection_color` before; texture density's bands centre on 256² texels (65536, over to 4128768, under to 61440) | an hour |
| `fill_reflective_shadow_map_position.ps` | 1 | now over `vertex_input.h` with the LPV layout, as its records show | minutes |
| `fill_reflective_shadow_map.ps` | 30 | 0.26g writes zeros to its three targets | minutes |
| `editor_show_lpv_geometry.ps` | 1 | the LPV layout's colour, sRGB-encoded | minutes |
| `gbuffer_nomaterial_pass.ps` | 30 | every target 0.5 | minutes |
| `gbuffer_pass.ps` | 5,918 | the section below | days |
| `terrain_gbuffer_pass.ps` | 59 of 60 | the section below | hours |
| `fill_reflective_shadow_map_backed.ps` | 15 | the light, normal and position of a baked light (the G-buffer section) | minutes |
| `vertex_base_unwrap.vs`, `vertex_base_z_shifted.vs`, `vertex_base_bake_decal_occlusion.vs` | 15 each | `vertex_base.vs` then: the statics and skinned placed at their uv (`frac`, x twice, `* 2 - 1`, y flipped, z 0.1) with the uv kept; the clip depth past 50 pulled in by 0.0002; the statics and skinned through `local_to_occlusion` (after an unused `decal_transform`) | minutes |
| `gbuffer_emissive_pass.ps` | 142 | the alpha test samples `t_base` through `s_anisotropic`; the flicker `(sin(f * t * 2 * 3.14159265) * 0.5 + 1) * amplitude` when `.z > 0.5` (`6.283185f` is not the shipped float); `CONFIG_EMISSIVE` 2 samples `t_emission` (`psf_emissive.h`) at the uv scrolled by `uv_scrolling_parameters1`; the emission times the vertex colour's alpha (`parameters.color.a`: particles, beam trails, grass, coloured statics) | 30 min |

### The vertex inputs (`vertex_input.h` and the 13 headers it picks)

56 families and 14,243 permutations include `material.h`, `vsf_tangent_space_transform.h` and `vertex_input.h`,
which picks one header per `CONFIG_VERTEX_INPUT_TYPE` (the records show which): 0 `null_mesh`, 1 and 2
`static_mesh` (2: with vertex colour), 3 to 6 `skeleton_{4,3,2,1}_bones_mesh`, 7 and 8 `particle` (8: sub-UV),
9 `particle_beamtrail`, 10 `decal`, 11 `grassmesh`, 12 `postprocess`, 13 `wires`, 14 `user`
(`common_defines.h` names them; 0.10b's own numbering there was older than its ship). Each header has the
vertex shader's `vertex_input_struct`, `vertex_output_struct` and `fill_output_vertex`, and the pixel shaders'
`get_material_parameters`; `vertex_base.vs` is every vertex type's program (all 153 identical), so the
output structures and the vertex code are proven; `get_material_parameters` only as far as the recovered
pixel shaders read it (the G-buffer section lists what). What 0.26g changed from 0.10b's headers:

- `static_mesh`: every element of the input and output is a `float4` (output: the basis rows with `w` 0,
  world and view position with `w` 1, the clip position twice, `tc` with `zw` 0, and for type 2 the colour and
  its alpha alone); instancing reads the world matrix from `Buffer<float4> s_buffer : register(vs, t0)` at
  `buffer_offset + 4 * SV_InstanceID` (the `vs` profile binding: the pixel shaders that include the header
  keep `t0` free); `CONFIG_WIND_MOTION` 1 or 2 is `wind.h`'s sway, but 1 with vertex colours is its detailed
  bending (triangle waves weighted by the colour); `CONFIG_USE_DISPLACEMENT` moves the vertex along its
  normal by a frame-blended sequence of `t_displacement` (its three `displacement_sequence_*`
  uniforms are declared whatever the define: `$Globals` lists them) (`psf_tc_modifiers.h`'s sequence, with
  `+ num_images` inside its `frac`) and adds the same height to the normal's `z` (as shipped).
- `vsf_tangent_space_transform.h` normalizes the world-view rotation's columns (scale does not reach the
  basis), and has an overload taking that matrix (instancing: `m_V` times the instance's rotation).
- `skeleton_N_bones`: their own files (no shared one), with `skeleton_bones` and `skeleton_bones_prev`; the
  normal is skinned at every LOD, tangent and binormal and the previous position only at LOD 0 (LOD 1 and 2
  pass the current skinned position as the previous one); `bone_weights.h`'s two 80-entry tables are
  `static float` (not `const`: fxc then keeps them in indexable temps, as shipped) and the output's
  `TEXCOORD7` is their blend by the vertex's weights, one component at a time.
- Other layouts of the static meshes: a family defines `STATIC_MESH_VERTEX_INPUT_LPV` (position, normal,
  colour: `static_mesh_vertex_input_lpv.h`) or `STATIC_MESH_VERTEX_INPUT_SHADOW_BATCHED` (world-space batches
  with the local position for the wind) before `vertex_input.h`, which then opens that header (the records
  of `vertex_base_lpv.vs`, `vertex_base_shadow_batched.vs`, `fill_reflective_shadow_map_*.ps` and the editor's
  shadow and LPV views); `SKELETON_MESH_POSITION_ONLY` (`vertex_base_shadow.vs`, `vertex_base_lpv.vs`) keeps
  the skinned meshes' output layout but writes only the positions (basis and bone weights 0). The macro
  names are ours; what each switch selects is proven.
- `particle`: the billboard is built on the CPU; the vertex carries position, colour, uv, size, the basis.
- `grassmesh`: scale in `GrassColor.w * 10`, the instance rotation packed in `WorldTransform0..2` (`* 2 - 1`)
  with `WorldPosition`, a sway bent down by its own length; no column normalization; a loose
  `patch_parameters` (`$Globals` shows it); the pixel shaders' normal is the basis' third column normalized
  (no 0.26g family reads the `NORMAL` output).
- `decal`: a distance fade in `TEXCOORD1` (`saturate(distance * near_far_invn_invf.w * 1.7)`);
  `particle_beamtrail` and `wires` transform by `m_VP` after `m_W`.
- `common_cbuffers.h` gains `deferred_material_parameters` (22 members, between `dynamic_transforms` and
  `material_parameters`: the cbuffer slots of the wind and G-buffer programs follow declaration order), where
  0.26g keeps `alpha_ref_parameter`, the wind, displacement and vertex-blend constants.

### The G-buffer (`gbuffer_pass.ps`, `terrain_gbuffer_pass.ps`)

`gbuffer_pass.ps` (5,918 permutations, all identical) is written over 0.26g's headers, as its records list
them: `common_material.h` (`common.h` with `common_samplers_material.h`), `gamma_correction.h`,
`psf_normal.h` (ours opens `gbuffer.h`; 0.26g's opens nothing, the program opens `gbuffer.h` next: no byte
depends on it), `material.h`, `vertex_input.h`, `psf_parallax.h`.

- `common_samplers_material.h` takes `common_samplers.h`'s place (its guard): the material passes bind
  their textures in one order (`recover.py`'s reflection over all 5,918: `t_height_map`, `t_normal_waves` <
  `t_base` < `t_vertex_blended_diffuse` < `t_vertex_blended_tiled_mask` < `t_detail`, `t_diffuse_color_mask`
  < `t_specular_intensity` < `t_roughness` < `t_fresnel` < `t_detail_normal` < `t_normal` <
  `t_alphablended_normal`, `t_translucency`, `t_transparency` < `t_alphablended_diffuse` <
  `t_vertex_blended_normal`; samplers `s_linear` < `s_anisotropic` < `s_base`, `s_detail`). `$Globals`: the
  three `displacement_sequence_*` (the static header) < `constant_parallax_scale` (`psf_parallax.h`) <
  `apply_sequence_to_normals_only`.
- The program's order is what the shipped schedule needs (fxc keeps independent statement groups in source
  order, and a `[branch]` cuts the program into blocks): the uv (scrolling, the frame sequence); the face; the
  normal without a map; the basis' flips; the steep parallax; the albedo; the masked colour; the vertex
  blend's mask, uv, blended colour and weight; the blend; the detail map; the alpha test; the specular; the
  roughness, then the fresnel; the alpha-blended normal; the normal map or the normal waves; the alpha-blended
  and the blended normals' lerps; the smoothness and the gloss; fuzziness; the translucency; OLTA's test last.
  Surface parameters before the normal map are what the detail normal reads; the smoothness after it.
- The normal: without a map `normal = parameters.normal; normal *= face;` (the basis' third column, not
  normalized; the wires' `(0, 0, 1)`, the grass' normalized), before the flips: fxc then shares the flipped
  third column with it (the steep parallax's statics need that). With a map, normal waves, the alpha-blended
  normal, the blended normal or the steep parallax, the basis' third column is flipped by the face
  (`tangent_to_viewspace[i].z *= face`, three statements); `psf_tnormal` (`.wy * 2 - 1`, `z = sqrt(max(1 -
  dot, 0))`, `y` negated, normalized, through `s_anisotropic`) goes through it and the result is normalized;
  the detail normal adds `(d.x, -d.y, 0) * (1 - roughness)²` (`d` from `t_detail_normal` at `tc *
  detail_normal_parameters.zw`, times `.xy`) before the basis; normal waves (no map) sum three scrolled reads
  of `t_normal_waves`, normalized, times `normal_waves_parameters.y`; the alpha-blended normal (with or without
  a map) lerps from `t_alphablended_normal`'s by `t_alphablended_diffuse.a` (`s_detail`, at `detail_tc`).
  `gbuffer.h`'s `gbuffer_pack_normal`: `xy / max(sqrt(8 - 8 z), 1e-7) + 0.5`. The face sign is
  `front_face ? 1 : -1` (int literals: a float ternary or `face * normal` reverse the multiply's operands).
- The albedo is a `float4` (`solid_color_specular.rgb` with alpha 1, times `t_base`); the alpha test clips its
  `.a` (1 without a diffuse map); `CONFIG_TDETAIL` multiplies by `t_detail.x * 2` at `detail_tc *
  ditail_texture_tile`: the static, skinned and null meshes leave `detail_tc` at 0 (their read is at uv 0, as
  shipped: #4311), the wires carry their uv; the masked colour lerps to `colour * constant_diffuse_mask_color`
  (or the hue matrix) by `t_diffuse_color_mask.x` (`s_linear`); fuzziness (velvet, a `[branch]` on
  `fuzziness_parameters.z <= 1`) needs its `gloss` as a local before the rim term and the pulse's two factors
  as locals multiplied `wave2 * wave` after the fuzz colour; encoded `convert_from_linear_space`.
- Surface parameters: fresnel `sfrp.x + sfrp.y * t_fresnel.g`, smoothness `(1 - roughness) *
  smoothness_multiplier` (roughness `sfrp.z + sfrp.w * t_roughness.g`), translucency `t_translucency.x`
  (`s_linear`), specular `specular_color_parameter.x` (with `TSPECULAR_COLOR` times
  `specular_intensity_ranges.x + .y * t_specular_intensity.x`, through `s_base`).
- Vertex blending: the weight `saturate(pow(|vertex_blend|, (1 - mask)² * vbp.x) * vbp.y)`, the mask the
  tiled mask (`psf_rotate_tc` by `vertex_blend_tiled_mask_parameters.yz` as sine and cosine, times `.x`), else
  the albedo's alpha. Technique 1 lerps the albedo from the blended material's colour (at `tc * vbp.z`, read
  before the weight) and the normal with `VERTEX_BLENDED_NORMAL` (with or without a normal map), and with
  `ALPHA_TEST_CONSIDER_VERTEX_BLEND` the alpha test reads `lerp(1, alpha, weight)`; technique 2 clips at
  `weight - 0.4`, or with the alpha test clips `weight * alpha` alone. The statics without vertex colours take
  their blend weight from the uv's x (`parameters.vertex_blend = input.tc.x`: the shipped blended materials
  read `v7.x`).
- UV scrolling: the normal map by `uv_scrolling_parameters0.xy`, the other maps by `.zw`. The frame
  sequence: a frame of `sequence_parameters.xy` at time `sequence_parameters.w * scene_time`, its uv inset by
  `sequence_parameters.z / 1024` inside the sequence's function, after the frame size's reciprocal (the decal
  and post-process types, whose uv is 0, show the order); the normal map reads it, the other maps
  `lerp(sequence, tc, apply_sequence_to_normals_only)`.
- OLTA (one-layer transparency): the half-transparent texels (0.025 < `t_transparency.w` < 0.975) of even
  rows are discarded by `[branch] if (...) clip(-1)` after everything else: an `if` with `discard` is the same
  instruction, but fxc hoists its test above the independent work (vostok's `docs/shaders.md` records it).
- The steep parallax at shading quality 3: the eye ray `normalize(mul(transpose(basis), -view position))`
  (the flipped basis), `1 / lerp(40, 10, eye.z)` a step, the offset `eye.xy * -0.026` times `clamp(1 -
  eye.z, 0.5, 1)`, at most 25 steps of `t_height_map.x * constant_parallax_scale` (`s_base`, an `[unroll(25)]`
  loop stepping while the height is below the ray), the intersection of the last two in a `[branch]` nearer than 20 m (no
  fade); it moves every map's uv, the normal map's too. At quality 0 the define reads nothing.
- How the 1,848 permutations that were not identical at 4,070 fell (each counted once, in the first row
  that matches its defines):

| Waited on | close | differ | what it took |
|---|---|---|---|
| the steep parallax at quality 3 | 0 | 136 | written (above) |
| OLTA | 274 | 80 | the stipple test last as `[branch] if (...) clip(-1)`; the roughness before the fresnel, the specular before both, the alpha test after the albedo |
| the vertex blend with the alpha test | 0 | 548 | the alpha test's alpha: `lerp(1, a, weight)` with `ALPHA_TEST_CONSIDER_VERTEX_BLEND`, `weight * a` (no 0.4 clip) with technique 2; the mask is the base's alpha without a tiled mask |
| the vertex blend with the masked colour | 0 | 196 | the masked colour before the blend weight |
| the blended normal without a normal map | 0 | 112 | the basis flipped for it, its lerp outside the normal map's block; with the alpha-blended normal, that one too |
| the vertex blend with fuzziness | 10 | 28 | the blended colour read before the weight |
| fuzziness, no vertex blend | 224 | 136 | the order above: the surface parameters before the normal map, the smoothness after it, the plain normal first |
| the alpha test without a diffuse map | 0 | 36 | it clips the albedo's alpha of 1 |
| the grass (type 11) without a normal map | 0 | 26 | the grass header's normal: its basis' third column, normalized |
| the beam trails (type 9) without a normal map | 0 | 10 | the beam-trail header's normal: `m_V` times the vertex normal (used in particle lighting) |
| the wires (type 13) with the detail map | 0 | 24 | the detail map's uv `detail_tc * ditail_texture_tile` |
| the frame sequence on the decal and post-process types | 8 | 0 | the inset inside the sequence's function |

- `terrain_gbuffer_pass.ps` (60: 59 identical, 1 differs): the layers read only where the raw mask is above
  0.001 (a `[branch]` each, `SampleGrad` with the gradients taken before the first branch), the mask
  normalized by its sum, the detail pair (`* 0.5 + colour * 0.5`, or the overlay with `TERRAIN_BLEND_MODE`),
  albedo `abs(colour)` (no encode), surface parameters `(0.04, (1 - g) * 1.4, 0, 2 - pow(linear g * 1.5,
  1.9))` with the albedo and the smoothness written before the normal; normal maps per layer (`SampleGrad`,
  normalized through the basis, the sum by the mask normalized); without, the normalized basis column
  (`mul(tangent_to_viewspace, (0, 0, 1))`: the wires' basis, not their `(0, 0, 1)`). The steep parallax at
  shading quality 3 (`psf_parallax_terrain.h`'s `parallax_layer`, per layer after the uv's tiling): the uv's
  own gradients, then in a `[branch]` nearer than 200 m the eye ray `normalize(mul(transpose(basis), -view
  position))`, `1 / lerp(24, 10, eye.z)` a step, the offset `eye.xy * -0.039` times `clamp(1 - eye.z, 0.5,
  1)`, a `[loop]` of `SampleGrad` heights (`s_base`, no scale) and the intersection, faded by
  `smoothstep(200, 8, view z)`. Layer 0 always has it; `USED_TERRAIN_HEIGHT_MASK` has a bit for each other
  layer with a height map, 4 the second, 2 the third, 1 the fourth (`effect_gstage_terrain_materials::compile`
  0x1E49DF..0x1E4A04 sets it from `use_height_map_1..3`). What differs: the post-process vertex type with
  mask 3 (`_3____1___1_0___10____12______430_0_____________1___0_0_____________`), whose program fxc folds to
  NaN constants: the same instructions, the three layers' `1 - amount` in other lanes (`r0.y`, `r0.z`, `r0.x`
  where ours has `r0.x`, `r0.y`, `r0.z`); tried the near test passed in or inside, `[branch]` or plain, the
  gradients' statements, the fade's place and product order, `step * delta` against `delta * step`, the
  intersection's two differences in either order, the result returned from the branch; then (`recover.py
  vary`) seven spellings of the offset (`delta*((1 - amount)*fade)`, `(1 - amount)*fade*delta`, a named
  offset, `lerp(0, delta, ...)`, per component): all compile to the same program on this vertex type; the
  layers' calls in other orders (only the blob's order keeps its loops' order) and the parallax returning its
  offset to `main`. With every input constant the three `1 - amount` are one vector multiply, and fxc puts
  layer 0, 2 and 3 in lanes y, z, x in the blob where ours gets x, y, z: the order of that packing, decided
  by something of the program other than these statements.
- `fill_reflective_shadow_map_backed.ps` (15 of 15): the baked lights' reflective shadow map over
  `material.h`, `vertex_input.h` (the LPV layout), `gamma_correction.h` and `light_ps_helper.h` (`$Globals`:
  `colored_light.h`'s `light_color`, `light_intensity`, then its own two factors): the light `light_color *
  colour * light_intensity` (the colour only the statics' LPV colour, 1 on every other type), the material
  normal normalized, the position.
- The light passes’ G-buffer reads (`light_ps_helper.h`) are the read side of the same encoding; they
  could move into `gbuffer.h` beside `gbuffer_pack_normal` once a family that needs both is recovered.
- For the forward families and the particles: `get_material_parameters` is proven for
  `tc`, `normal` (statics and skinned: the third basis column; grass: that normalized; beam trails: `m_V`
  times the vertex normal), `tangent_to_viewspace` (statics, skinned, wires, grass), `color` (coloured
  statics, particles, the LPV statics), `vertex_blend` (statics), `world_view_position` (statics for
  fuzziness; the null, static, decal, post-process, wires and user types for the parallax), `detail_tc` (0 for
  the statics, skinned and null meshes; the wires' uv); the rest is 0.10b's and unproven.
  `vertex_base_offscreen_particle_lighting.vs` needs the lights stack (`light_ps_helper.h` and the light
  headers) over the particle header.

### The lights, the ambient and the shadows

The deferred lights, the composition (the sun is lit there), the ambient stage, the probes and their
bake, the sun's shadow and the masks: 41 families, 235 permutations, all byte-identical. They include
the light headers the include records name, written for 0.26g: `light_ps_helper.h` (the lights' view of
the G-buffer: linear depth along the eye ray, the normal of `t_normal.xy`, fresnel and roughness in
`t_parameters.xy`; the accumulator, linear and unpacked, without the influence factors), `brdf.h` (GGX:
Schlick on v.h for the specular and on n.l for the diffuse, Schlick-Smith with k = roughness/2,
alpha = roughness^6/2 + roughness/10, the distribution at most 1000), `point_light.h` (the radial
attenuation and the shadow's normal offset), `spot_light.h`, `spot_shadow.h` (the local shadow map, its
constants and kernels), `shadow_quality.h` (the kernel by `GLOBAL_SHADOWMAP_QUALITY`), `ssdo_common.h`
(`t_ssdo_result`, its decode and a light's occlusion), `shadow.h` (only the cascade matrices),
`parallel_light.h`, `capsule_light.h`, `obb_light.h`, `plane_spot_light.h`; `colored_light.h`,
`light_accumulator.h`, `positional_light.h`, `directional_light.h` and `light_functions.h` are 0.10b's as
they are. The headers' text is a reconstruction: the include records fix which file holds a declaration
(their order is the reflection's), the bytes fix nothing of their shape. `common_samplers.h` declares the
G-buffer's `t_normal`, `t_diffuse`, `t_parameters`, `t_position` in that order (every 0.26g family that
reads two of them binds them so; the 84 above stay identical).

| Family | Permutations | Source | What it took |
|---|---|---|---|
| `point_light_accumulator.ps`, `spot_light_accumulator.ps` | 16 + 16 | `sm_4_0/` (12 + 12), on the headers | the SSDO direction decoded on its own (`ssdo.xyz*2 - 1`) |
| `capsule_light_accumulator.ps`, `obb_light_accumulator.ps`, `plane_spot_light_accumulator.ps` | 1 + 8 + 8 | `point_light_impl` from 0.10b's nearest points | first try; the obb and plane spot shadows take no depth bias and no normal offset |
| `light.vs`, `accum_mask.vs`, `shadow_mask.vs` | 1 each | a volume past the far plane flattened onto it, 5 m short | |
| `composition.ps` | 64 | 0.10b's `resolve_lighting.ps` with the sun (GGX, `$user$sun_shadow_and_scattering`, SSDO), the light through thin surfaces, the albedo's specular tint at lighting quality 3, the SSR target, the rain | the accumulations read after the sun's sums, the rain's shadow computed before its wetness and spelled `if outside 1 else taps`, the light through thin surfaces a `[branch]` |
| `ambient_light.ps` | 24 | sphere and box, plain, dot_normal and smart attenuation (renderer-026g.md 5.4) | the box's fade is `smoothstep(1 - side, 1, min(|p|, 1))`: written out by hand fxc emits `div_sat` and a negated `mad` |
| `environment_probe_lighting.ps` | 32 | `sm_4_0/`'s box program (6 of 8), the sphere and the box's smart attenuation | the SSAO read raw and scaled where the specular takes it; `color_parameters.x*diffuse` (the other order is vectorised with the SSAO's scale) |
| `sun_shadow.ps` | 32 | the game's program of the 2026-11-29 prototype (20 of 32) | at quality 0 and 1 the compared depth before the taps' places, each depth tap its own local |
| `ssdo.ps` | 1 | the game's (the program `sm_4_0/ssdo.ps` replaces) | the listing's `0.152688` and `0.017631` are 4.886/32 and 0.56418/32: compare the SHDR words when a listing matches |
| `ambient_volume.ps`, `apply_ambient_lights.ps`, `apply_ssao_and_hba.ps` (2), `skylight.ps`, `sky_ambient_occlusion.ps`, `probe_brdf.ps` (2) | 8 | | `skylight.ps` writes `skylight_parameters0` |
| `environment_probe_index.ps`, `environment_probe_preview.ps`, `.vs`, `_diffuse.ps`, `_null.ps`, `fill_environment_probe_face_cone.ps`, `_mirror.ps` | 7 | the editor's previews and the probes' bake (RGBM: sqrt of the colour over its brightest channel, at least 1) | the previews' `0.000002` is 0.25 * 0.00001; the cone's 32 directions from the blob's table |
| `shadow_mask.ps`, `mask_far_plane.ps`, `copy_shadow_map.ps`, `editor_show_cascaded_shadow_map_depth.ps`, `editor_show_shadow_geometry.ps` | 5 | | the editor's clip spelled `clip(c ? -1 : 1)` (vostok's: an `if` discard hoists its test) |
| `ambient_light.vs`, `composition.vs`, `apply_ambient_lights.vs`, `apply_ssao.vs`, `sun_shadow.vs`, `copy_shadow_map.vs`, `mask_far_plane.vs`, `probe_brdf.vs`, `filter_fog_ambient_occlusion.vs`, `editor_show_cascaded_shadow_map_depth.vs` | 10 | the pass-through and `ambient_volume.vs` | |

### The post-process, SSAO, the atmosphere and fog

The frame's screen passes from the SSAO to the screen image, and the small utilities: 82 families, 120
permutations, all byte-identical (and `ssdo.ps`, recovered with the lights too); 4 more are close and 1
differs (below). Headers: `gbuffer.h`'s
`gbuffer_read_rt_normal` is 0.26g's decode (`sqrt(|1 - f/4|)`, `z` negated, normalized and clamped to
[-1, 1]: the SSAO, SSDO and SRAA read it; `light_ps_helper.h` has the same in its own function);
`fog_common.h` is new (the height and distance fog over a view vector, lit toward a direction, with the
scattering table's colour: the screen pass and the clouds share it); `filters.h`, `fxaa.h` and
`log_luv_color_space.h` are 0.10b's as they are. `atmosphere.ps` includes `atmospheric_scattering_common.h`
and `fog_common.h` as its records list them.

| Family | Permutations | Source | What it took |
|---|---|---|---|
| `complex_post_process_blend.ps` | 12 | 0.10b's file, the 0.26g tone mapper written from the blobs | the frame blended with `bloom_combine` by `bloom_parameters.x` and the god rays added; exposure `(1.03 - 2/((2 + log10(L + 1)) 20))/L` raised to 0.2; `c^1.2` through `1 - exp2(-c 4.5/(10 min(L, 2) + 1.000001))`; the blueshift; the LUT between the encode and decode; from quality 2 the vignette, a plain `if (image_grain_parameters.w > 0.1)` that fxc flattens (computed on every pixel); at quality 3 the bokeh gather. The 9 permutations of the 13:08 headers and the 3 of the 16:17 ones rebuild from the same headers. The curve's divisor named before `pow(c, 1.2)`; the vignette's product as `v*c` inside the `if` |
| `aberration.ps` | 8 | the game's program (`sm_4_0/aberration.ps` is Skhid's over it) | `CONFIG_TDIFFUSE` aberration, `CONFIG_TNORMAL` sharpen, `CONFIG_USE_IMAGE_GRAIN` grain; first try |
| `bloom_combine.ps` | 2 | | six levels: three neighbouring levels picked by the lens dirt, a helper taking the level array by value (the blob's three indexable copies) |
| `gather_bloom.ps`, `downsample.ps`, `downsample_no_filtration.ps`, `lens_flares.ps` | 4 | | the four taps at `uv.xyxy + downsample_parameters`; the flares' halo and six ghosts in the 4x bloom, the dirt `(1 - sin(pi x) sin(pi y))/2` written `edge*0.5*dirt` |
| `god_rays.ps`, `god_rays_mask.ps`, `god_rays_apply.ps` | 4 + 1 + 1 | 0.10b's | 33, 50, 75, 100 steps by quality; no pack; quality 3 reads `t_sun_rays` at the ray's angle (the three reads before their sum); the mask's `if` with its `else` |
| `motion_blur.ps`, `motion_blur_apply.ps`, `radial_motion_blur.ps`, `radial_motion_blur_apply.ps` | 4 + 3 | 0.10b's | nine taps at every quality, the depth test at quality 3; the radial alpha computed before its taps |
| `post_process_sraa.ps` | 1 | written from the blob (0.10b's was a copy) | the 2 x 2 block's 3 x 3 weights by `exp(-max(1 - n.n_i, 1000 |z_i - z|))`; `abs(i - x - 1) <= 1 && abs(j - y - 1) <= 1` in that order |
| `post_process_post_sharpen.ps`, `post_process_pre_sharpen.ps`, `post_process_fxaa.ps`, the MLAA pair, `temporal_mask.ps` | 6 | 0.10b's | `gamma_correction_factor` for the encode; the records list `sharpen_common.h`, whose content nothing in the bytecode shows |
| `color_grading_lut_blending.vs/.gs/.ps`, `channel_blur.ps`, `channel_blur_desaturate.ps`, `copy.ps`, `blend.ps`, `copy_image_simple.ps`, `post_process0.vs` | 9 | | one triangle per LUT slice (the slice in `POSITION.w`) |
| `ssao_hemisphere_optimized.ps` | 1 | written from the blob | 32 kernel vectors in four-sample groups; `ao = term + ao` (`ao +=` fuses the earlier group) and `dot(1, ao)` |
| `ssao_filter4x4.ps`, `ssao_filter_upsample.ps`, `ssao_filter_upsample_temporal.ps` | 2 each | 0.10b's, the SSDO targets with `CONFIG_TNORMAL` | the upsample is `sm_4_0/`'s with the stock SSDO divide; the temporal one weighs `1/(|z - z_i| + 0.1)` |
| `decode_position.ps`, `ssao_downsample_depth.ps`, `ssao_downsample_depth_and_normals.ps`, `hiz_copy_scene_depth.ps`, `hiz_fill_culling_results_buffer.ps` | 5 | | the hi-Z grid in a `bool` helper that returns from its loops, its depth read through an early-return helper (the blob's `if_nz`/`if_z` pairs), `i*dx + dx` |
| `atmosphere.ps`, `.vs`, `atmosphere_clouds.ps` (8), `.vs`, `atmosphere_clouds_lighting.ps` (2), `make_mie_rayleigh_texture.ps`, `sky_sphere.ps`, `.vs`, `atmospheric_scattering_on_geometry_temporary.ps`, `volume_fog.ps` | 18 | 0.10b's where it has them | the clouds: their normal decoded before the fog, the view-to-sun term before the diffuse; the fog's statement order is the clouds' (the screen pass is identical in every order tried); the tables' 10 steps of 0.1 and 16 of 1/16; the sky sphere writes zeros |
| `apply_distortion.ps`, the luminance passes (3), `copy_depth_rt.ps`, `color.vs`, `instance_test2.vs`, `color_cover.ps/.vs`, `reflection_mask.ps`, `rain.vs`, `system_line.ps`, `fill_vertex_color.ps` (3) | 15 | 0.10b's, mostly | the distortion offset scaled by `t_distortion_mask` |
| the SSR masks (`ssr_mask`, `_stencil_mask`, `_mask_env_probes_apply`, `_compose_result`), the particles' resolves (`_copy`, `_mask`, `_mask2`, `_4x_to_2x`), `wet_surface_copy.ps`, `wet_surface_write_normal.ps`, the block compression filters | 12 | written from the blobs | the stencil's `[branch]`ed discard; the 4x-to-2x offsets in a local table; the wet normal through `gbuffer_pack_normal` |
| 8 pass-through vertex shaders (`blur`, `copy_image`, `gather_bloom`, `downsample`, `ssr`, `wet_surface`, `block_compression`, `bake_decal_border_padding`) | 8 | `post_process_downsample_frame.vs` | |

Earlier partial matches (the sources now live in `stock/sm_4_0/`):

- `ssao_hemisphere_stable_radius.ps` (1): the last of its 32 iterations schedules its three samples'
  coordinates in another order (16 lines): ours computes the expected depth `1 + z*(0.005, 0.01, 0.02)`
  first and frees the ray's `z`, the blob keeps it until after the 0.02 tap. Tried: the samples' order, a
  `float3` constructor, the radii as a table or a loop, the expected depth as its own statement before or
  after the samples, six endings; then 31 iterations and the last written apart, the body as a helper
  called 32 times, `[unroll(32)]`, a `while`, the 0.02 tap first, the expected depth and the accumulation
  in other operand orders; a third round in [the earlier attempts](#earlier-attempts-on-the-five-single-programs).
- `filter_fog_ambient_occlusion.ps` (1): the inner loop's break test in `r1.w` where the blob has `r2.x`
  (10 lines; the blob never uses `r1.w`). Tried the loops' counters, attributes and order, the offset's
  spelling, the depth read after the loops; then `< 2` bounds, `[loop]` on one or both loops,
  `squared_length`, the sample inline in it, `2*sample`; a third round in [the earlier attempts](#earlier-attempts-on-the-five-single-programs).
- `resolve_particles.ps` (1, the particles' bilateral upsample): differs by 8 listing lines; the corner's
  `3 - (y + x)` is folded otherwise by fxc in every spelling tried ([the earlier attempts](#earlier-attempts-on-the-five-single-programs) lists them; of a
  third round only `index ^ 3` keeps the blob's shape, with `xor` for its `iadd`).

The blur pair (`blur_horizontally.ps`, `blur_vertically.ps`, close before) is identical now: next section.

The vertex-input families of the group (`motion_vectors_accumulation.ps`, `fill_view_space_depth.ps`,
`tracer.ps`, `forward_sky`) are in the forward section below, `particle_selected.ps` in the particles'; the
rest of the group is in the next section.

### The small rest: reflections, rain, the debug views, decals, particles' resolve

Families of 1 to 8 permutations that build on no material header. Byte-identical:

| Family | Permutations | Source | What it took |
|---|---|---|---|
| `ssr_apply.ps` | 1 | written from the blob | the reflection blurred over the 16-tap Poisson disc, turned by `get_random_value`'s angle (`sincos`), along the surface's tangent (`cross` of the derivatives' normal and the eye ray), weighted `min(1/(abs(dz)/4 + 0.001), 1)`, times the probe BRDF's `A^2 (f0 - 0.04) + B^2`; the eye ray's divide after the depth read and `eye_ray*depth`, `direction*(r*r*10)*screen_res.zw`, `color/weights*specular` |
| `ssr_mirror_reflection.ps` | 1 | written from the blob | the march's 24 steps at `(i + 1)*step + start` (a counter incremented first keeps another count of moves in `STAT`), returning `{uv, valid}` from a helper (valid on both returns: the end point's projection when nothing is hit), the facing test first in the branch |
| `view_mode.ps` | 1 | 0.10b's `gbuffer_to_screen.ps` | first try: the surface parameters' channels of `t_parameters`, the accumulations no longer unpacked, the emissive view black |
| `wet_surface.ps` | 1 | 0.10b's `wet_sufrace_normal_modify.ps` reworked | the rain shadow's four taps summed in one expression (1 outside the map); the mask inside the wetness; `pow(w, 4)*saturate(n.y)*0.25` with `to_up` after it; the puddle rings at the world's xz, their phase in z; `float2 ring_scale = slope*2` right after the slope and `rings = float3(ring_scale, 5)*rings` (the constant 5 is placed there); the second flow's normal named and the perturbation summed after the distance fade; the roughness written to its target before the strength's last factors |
| `rain.ps` | 1 | 0.10b's | first try: four shadow taps without the average (its 1/4 in the 0.125), no rain outside the shadow map, and where 0.10b read `t_diffuse_lighting` constants: the colour `brightness/16 + (10.125, 13.5, 13.5)`, the alpha three times the drops' |
| `rain_sprite_drops.ps` | 1 | written from the blob | first try (the shadow as in `rain.ps`, averaged) |
| `bake_decal_border_padding.ps` | 1 | written from the blob | an empty texel of the selected target takes all four targets of the first filled texel of the 5 x 5 around it; the neighbours' alpha through a local with an `else 0`. `bake_decal_common.h` is new (the records' name): it holds only the targets' indices, and the decal bake's other families include it too |
| `olta_blend.ps` | 2 | 0.10b's | the mask in `t_diffuse.w`; below shading quality 1 the blur is the frame itself (the texel, or the one below it) |
| `resolve_particles3.ps` | 1 | written from the blob | the quarter-resolution upsample: four taps 8 texels apart about the pixel's quadrant, weighed by its bilinear row and `1/(abs(dz) + 0.1)`; the tables as local arrays, the steps one `float4` (`res.zwzw*(4, 4, -4, -4)`), the colours an initializer list, the alpha's `1 - a` in a loop of its own |
| `instance_test.ps`, `instance_test2.ps` | 2 + 2 | 0.10b's | the first without the normal's z flip (0.26g's decode has it); the second over 0.26g's `brdf()` with `t_parameters`' fresnel and roughness, the light's colour linear |
| `deferred_decal.vs`, `debug_modify_gbuffer.vs`, `debug_modify_gbuffer.ps` | 3 | | first try; the decal's vertex shader declares its own `dynamic_transforms` (the records list no header) |
| `blur_horizontally.ps`, `blur_vertically.ps` | 16 + 16 | earlier trial, the surface half respelled | the blur along the surface (`CONFIG_TNORMAL`) spelled as `ssr_apply.ps` is: the eye ray's divide after the depth read, the view ray from the eye, the tangent `cross(normal, -view)` before the facing, the parameter read after the facing's square, `reach*normalize(direction)`; `blur_common.h`'s helper returns the tangent |
| `block_compression_bc1.ps`, `_bc3.ps`, `_bc3nm.ps` | 3 | written from the blobs | the runtime block compressors over `block_compression_common.h` (new, the records' name): BC1 end points from the colour box (`c0 = swap ? min : max` as floats: the blob's in-place `itof`), each texel's index from its projection on the diagonal (thresholds 1/6, 1/2, 5/6); BC3's alpha by van Waveren's integer thresholds ("Real-Time DXT Compression", 2006; `[unroll]` reads, an `int` index); BC3nm after van Waveren and Castaño's "Real-Time Normal Map DXT Compression" (2008), green and alpha in the inset box, first try |

Earlier partial matches, after three rounds each: `rain_sprite_drops.vs` (the fall's two products), `fill_environment_probe_face_diffuse.ps`
(the lights' bake residual: the middle loop's count in `r2.w` where the blob has `r3.w`; tried again: the
direction's components per loop level as floats, a `float3` or a `float4`, the count before or after the sum).
`deferred_decal.ps` is identical now (next section).

### The decals, their bake and the skin's scattering

The decals laid over the G-buffer (renderer-026g.md 9.1), the bake that paints camouflage and decals into a
surface's textures (`weapon-camo.md`), and the subsurface scattering of skin: 6 families, 347 permutations,
all byte-identical.

| Family | Permutations | Source | What it took |
|---|---|---|---|
| `decal_base.ps` | 135 | 0.10b's (vostok's, 30 of 30 there) | 0.26g's targets (normal, albedo, surface parameters in that order); the G-buffer normal as `gbuffer.h` decodes it (no `z` flip); the box's back face `z <= 0`; the maps `t_normal_map`, `t_smoothness` (`CONFIG_TROUGHNESS`), `t_specular_mask` (`CONFIG_TTRANSPARENCY`), `t_normal_mask` (`CONFIG_TDETAIL_NORMAL`) declared after the includes, `t_fresnel` `common_samplers.h`'s; the constants `constant_smoothness`, `constant_fresnel`, `constant_specular_mask` before `blend_with_geometry_normals`; the albedo's alpha `a*diffuse_alpha*scattered`; the normal packed `gbuffer_pack_normal(normal*alpha)` with the normal mask's alpha (else the scattered alpha alone, the coverage then the albedo's), the roughness read before the fresnel; `psf_reflection.h` 0.10b's as it is (the records list it, nothing calls it) |
| `deferred_decal.ps` | 8 | earlier trial, the basis respelled | the basis as `decal_base.ps` spells it, `binormal = -cross(tangent, normal)`, `tangent = cross(binormal, normal)`: with it fxc keeps the first cross product in the blob's rotated lanes |
| `bake_decal_composition.ps` | 140 | written from the blobs | the surface's four maps at its uv (`get_material_parameters`), the camouflage by `_aoac` where any of `camouflage_texture_use_flags` is set and `use_ao_texture`: its smoothness and its weave (`psf_tnormal` of both, the weave's `x, y` and the surface normal times its `z`, back to `* (0.5, -0.5) + 0.5`) lerped by `1 - aoac.g`, the albedo too, then the decal's albedo, the overlay by `aoac.b`, `* aoac.r`; the decals' normal (half its alpha), fresnel and smoothness after; the targets `.bgra`, the albedo decoded unless `use_compression`, the normal's `x` 0 unless `use_compression == 1`. The flags one `bool4` (its lanes reused by the inner tests); the decal's albedo a helper called in the three arms; the normal map's `.wy` read into a `float2` and the target built after the decal's normal (built earlier, fxc copies the read on every path) |
| `bake_decal_accumulate.ps` | 15 | written from the blobs | a decal's four maps where its projection (`decal_transform`) covers the uv (all 0 outside, a `return`), weighted by a 5 x 5 comparison of the occlusion bake (`[loop]`s, `0.6/width` apart, 0.01 nearer, nothing outside its depth range: an `if` per tap) times `decal_texture_use_flags` and the decal's alpha (`alpha*weight.x`); the albedo encoded right after its read |
| `bake_decal_occlusion.ps` | 15 | | the occlusion bake's colour: 0 |
| `subsurface_scattering.ps` | 34 | written from the blobs (0.10b's is another program) | over `parallel_light.h`: at the centre the sun's specular (`brdf()`, the roughness saturated after the view direction) times `t_sun_shadow_and_scattering.x`, plus `t_specular_lighting`; 16 Poisson directions (a `static float2` table: the blob's indexable temps) at radii 0.8, 0.16 and 0.08 over `max(view z * 0.333, 0.125)`, each tap the sun's diffuse at the tap's normal and fresnel (`brdf().diffuse`) times `sun_color` and the tap's shadow, plus `t_diffuse_lighting`, the tap 0.5 lit when more than 5 m off the centre's depth and pulled back to the centre beyond 0.01; the albedo times the sum over 16 (`scattered *= albedo`, the sixteenth late); `CONFIG_USE_THICKNESS_MAP` adds `pow(saturate(-v.l), 4) * thickness * sun_light_parameters.w * shadow * (0.2, 0.006, 0.002)`, `CONFIG_USE_SUBSURFACE_SCATTERING_MASK_MAP` the alpha `mask * 0.75`. The three radii as scalar chains written stage by stage (the three uv, the three diffuse terms, the three depth reads, each depth test, the three pulls, the three light reads): fxc keeps that order |

Headers: `psf_reflection.h` (0.10b's). `common_samplers.h`'s `t_roughness` and `t_fresnel` after `t_base` (the
forward group's lines) are the decals' slots too; `bake_decal_common.h` stays the four indices.

### The particles' offscreen lighting (`offscreen_particle_lighting.ps`, its vertex shader)

The particles drawn into the offscreen lighting target (renderer-026g.md 9.2), and `particle_selected.ps`:

| Family | Permutations | Source |
|---|---|---|
| `vertex_base_offscreen_particle_lighting.vs` | 480 of 480 | every vertex type's `fill_output_vertex`; the particles' header adds the outputs below |
| `offscreen_particle_lighting.ps` | 4,216 of 4,320 | 104 further matches with the explicit schedules |
| `particle_selected.ps` | 1 of 1 | 0.10b's |

No 0.10b file has these names: the pixel shader is a fork of 0.26g's `forward_lighting.ps` (the same
include records up to `psf_fresnel.h`, without `psf_alpha_test.h` and `psf_detail.h`, with
`distortion_common.h`; `light_local_to_world` before `light_ps_helper.h` as in 0.10b's), the lighting written
from the blobs. The define slots:

- `GLOBAL_PARTICLE_QUALITY` 0 or 2: lit per vertex (the vertex shader's `TEXCOORD6`) or per pixel. At 0 the
  other vertex types' pixel shader returns 0 (1,872 permutations).
- `CONFIG_LIGHT_TYPE` 0 to 3: the number of lights, five `float4` each in `light_parameters_buffer`
  (`Buffer<float4>`): position (view space) and range; direction and attenuation power; colour and the spot's
  penumbra cosine; umbra cosine, `1/(umbra - penumbra)`, falloff, intensity; the kind in the fifth's `.y` (0
  point, 1 spot, 4 the sun, any other: unshadowed, no attenuation). The pixel shader's loop is unrolled, the
  vertex shader's is a loop from 2 lights.
- `GLOBAL_SHADOWMAP_QUALITY` 0 to 3: the sun's cascade filter, the map 512, 1024, 1024, 2048 texels wide: per
  vertex 3 x 3 taps `3/size` apart; per pixel four taps `1.44/size` (the second cascade `2.88/size`) at 0 and 1,
  0.10b's turned Poisson disc (16 taps, 4 at twice the radius in the second cascade, `0.6/size`) at 2 and 3;
  the third cascade one tap 0.0001 nearer, the fourth unshadowed. The vertex shader gives the cascade
  (`nointerpolation TEXCOORD7.w`, the first test a `[branch]`, the rest flattened); the pixel's point moves by
  `max(size)*0.02*frac(three get_random_value)` before its projection.
- `CONFIG_TDIFFUSE` (`t_base`), `CONFIG_TNORMAL` (the normal map through the basis, else the basis' third
  column normalized), `CONFIG_VARIATION_MASK` (0.26g: the uv distorted by `t_uv_distortion` read twice,
  scrolled by `uv_distortion_movement`'s halves), `CONFIG_TALPHABLENDED_DIFFUSE` (0.26g: the alpha times
  `min(|n.v|, 1)^3`, faded toward an edge-on view), `CONFIG_USE_SUBUV` (type 8 only; its `TEXCOORD8` unread),
  `CONFIG_TTRANSPARENCY` always 1.

The light: per vertex the wrapped diffuse `x(1 - (1 - x)^5)`, `x = saturate((l.n + 1)/4)`, times the
attenuation, and the light through the particle `max(n.(c - l), 0)/4`; per pixel `max(4 n.(p - l), 0.5)` times
the attenuation and `1 - transparency`; the probe's diffuse light (RGBM, `probe_parameters1.x`,
`ambient_light_particle_multiplier`) times 0.25 on both. The alpha is soft against `t_position` (3 x 3 taps,
`saturate((z_i - z)*3.99)`, a ninth). The fog is the vertex shader's `calculate_fog` of the particle's centre
(`TEXCOORD5` of the vertex, named `view_direction` in the header), lerped over the colour.

Headers: `offscreen_lighting_common.h` (new), `distortion_common.h` (new: a function; the family declares its
texture and constants after `vertex_input.h`, as its `$Globals` order needs), `forward_probe_common.h` (new,
only its includes: nothing of it is in the bytecode), `sphere_light.h` (0.26g declares no
`light_sphere_radius`), 0.10b's `psf_translucent.h`, `psf_tspecular_intensity.h`, `psf_tspecular_power.h`
(`min_roughness`, `max_roughness`), `psf_tdiffuse_power.h`, `psf_make_tangent_transform.h`, `psf_fresnel.h` as
they are. Changed: `common_samplers.h` declares `t_transparency` before `t_position` (every family binding
both has it there: `forward_lighting`, `forward_probe_lighting`, `forward_base`); `particle_vertex_input.h`
has the offscreen outputs when `offscreen_lighting_common.h` came first, and assigns the clip position
after the copies (the vertex shader's schedule); the beam trail's `parameters.normal` is `m_V` times its
vertex normal (this family's fade reads it; `gbuffer_pass.ps`'s type 9 gains 10 identical). The pixel shader
defines `colored_light.h`'s guard and declares `light_color`, `light_intensity` `static`: its `$Globals` lack
them where the vertex shader's and `forward_lighting.ps`'s have them.

Earlier differences, before the clamp search and the scheduling step:

- The uv distortion (`CONFIG_VARIATION_MASK`) of the particles (types 7 and 8), 104 permutations: the same
  instructions, the first normal's length in another register (`dp3 r1.x` where ours keeps `r0.w`), then the
  second sample's register. The two scrolled coordinates as two `float2` (not one `float4`) made the other
  vertex types identical (`recover.py vary`, 72 combinations: the decode as `psf_tnormal`, inline with
  `normalize` or `rsqrt`, the sum as one expression, locals or `+=`, four forms of the scale and add); also
  tried by hand: the distortion before or after the screen coordinate, inline in `main`, through
  `parameters.tc`. Which they are: 96 at particle quality 0 (every type 7 and 8 permutation with the
  distortion and without `CONFIG_TALPHABLENDED_DIFFUSE`; with the fade all are identical) and 8 at quality 2.
  The blob never computes the first normal's length and its `rsq` in one register (`dp3 r0.w` then `rsq
  r1.x`, or `dp3 r1.x` then `rsq r0.w`), ours does (`r0.w` twice), as the blob does with the fade. Tried
  since (`recover.py vary`): the normal computed before the quality split (read nowhere at quality 0), `if
  (CONFIG_...)` in place of `#if` for the distortion, the albedo and the fade, `fill_material_parameters`
  present or not, the distortion written back to `parameters.tc`, the screen coordinate before or after it:
  none changes these registers.
- fxc's late fold of `min(x, 1)` into `_sat` (`div_sat` in the attenuation, `mov_sat |x|` in the fade): in the
  shipped blobs it fires in 130 of the 1,620 lit permutations and not in the rest, and the whole program
  decides it, not the expression: comments do not change it, unread code does (`fill_material_parameters`
  moved it), the attenuation's spelling (`saturate`, `min`, `clamp`, through `squared_length`) does not.
  The source now spells the attenuation `min` for every vertex type (`offscreen_attenuation`, the vertex
  shader's; the particles' `saturate` of before folded in 12 blobs that do not): fxc folds it in none, so the
  130 that differ are exactly the blob's folds. Where they are (particle quality 2, lights 1 to 3; the blob
  folds both minima of a program or neither): 44, 44, 42 of 540 by the number of lights; by vertex type 4 of
  108 for the statics, skinned and wires, 16 the coloured statics, 17 each particle type, 20 the beam
  trails, 8 the decal type, 16 the grass, 12 the post-process type, none for the null and user types; 106
  with `CONFIG_TNORMAL`; at every shadow quality alike except on the particles (their only shadow-dependent
  code), and no rule of the defines separates them (the statics fold with the diffuse, normal and fade
  maps, one light and the distortion, and not with any one of those changed). Tried on samples of 12 and
  61 lit permutations (`recover.py vary`): `min`, `saturate` or the two split by type, with and without
  `fill_material_parameters`, an unread `psf_make_tangent_transform` of the basis, `if (CONFIG_...)` in
  place of `#if` for the distortion, the albedo, the normal map and the fade (the same 61 programs: code
  under a constant `if` is dropped before it counts): `min` everywhere was the best (the 12 above), no
  combination folded where the blob does without unfolding elsewhere. What fixes it is in the parts of the
  original this source does not have: code fxc compiles and drops later (results computed and not read, as
  `fill_material_parameters`' projection), whose presence switches the fold program by program.
  ("The residue" below has the rule: the original has a `saturate` or a clamp there, and fxc decides
  between `_sat` and `min` once for a program from all its unoptimized statements.)
- (Since identical: the grass (type 11) fade reads the normalized basis column, which the grass header's
  `parameters.normal` now is; it was `normalize(input.normal)`, an input no 0.26g family reads. That made 48
  more of this family identical, and `gbuffer_pass.ps`'s grass 54 of 54.)


### The forward passes, the distortion, the depth and motion passes

The forward surfaces (renderer-026g.md 6.2, 7, 8 and 9.2) and the small passes over the vertex inputs. All
over 0.26g's `material.h` and `vertex_input.h` (the records list them, no family keeps 0.10b's inline
dispatch):

| Family | Permutations | Source | What it took |
|---|---|---|---|
| `forward_base.ps` | 495 | 0.10b's reworked | the fog of `fog_common.h` over every surface but the forward decals (`CONFIG_DECAL_TYPE` 1: the decal rejected as `(1, 1, 1, 0)` where it lies 0.3 off the depth beyond 30 m, a select); `CONFIG_TNORMAL` is the uv distortion (`distortion_common.h`'s `distort_uv`, the family declaring its constants); the sequence with a border; soft edges with a near fade `pow(1 - exp(-z), 3)`; `CONFIG_REFLECTION` fades by `min(|n.v|, 1)^p`, applied after the decal's select; no particle lighting; the distortion before the sequence |
| `forward_lighting.ps` | 900 | 0.10b's structure over the light headers | one light a draw: `point_light_impl`, `spot_light_impl`, the parallel light with its roughness saturated after the view direction (fxc then turns the geometry's saturate into `min`); the sun's four cascades in four maps (`t_cascaded_shadow_map0..3`, the inside test and the taps each projecting again), four taps 0.9/1280 (q0) or 0.45/1280 (q1) apart, one turned Poisson tap at q2 and q3; the alpha's `saturate(color.a - F*1e-6)` toward the light; the fog. The shadow's place `position + normal/64`. The spot arm sets the shadow to 1 again (its value already): every other spelling of the light factors' and the shadow's state tried flips one register allocation somewhere in the 900 (`recover.py vary` over 32, then 8 over a sample) |
| `forward_probe_lighting.ps` | 225 | 0.10b's | without the distance attenuation; the normal to world space; the probes' RGBM (`c*c`, over `w`, a quarter); the diffuse cube at mip 0; the albedo's alpha on the diffuse; `light_dot_normal*view_dot_normal` |
| `forward_water.ps` | 120 | written from the blobs | three scrolled reads of the wave map (one lerped to flat by two sines of the time); the probe's and the local reflections (by `pow(1 - a, 12)`); the refracted frame fogged toward the water's colour by `exp2(-15 fade w + 2)`; the fresnel times `saturate(soft (n.v + 5))`; the foam lit by `sqrt(t_diffuse_lighting)`; at shading quality 3 the rain (a four-tap shadow 1/256 apart, the puddle rings bending the normal by `(0.5, 2.5)`) and the sun's GGX specular (f0 0.02, roughness toward 0.1 at the soft edge, at most 1) under the product of all four cascades. The schedule fixed the order: the depth fade first, the fresnel before the probe read, the lighting and foam after the sun |
| `forward_water_local_reflections.ps` | 30 | written from the blob | the reflected view ray marched over 50 m (10 steps, 20 at shading quality 3), the frame colour where it hits or at the end, nothing where the doubled ray leaves the screen or the surface faces the eye, faded toward the screen's sides and bottom |
| `distortion_base.ps` | 60 | 0.10b's | the particles' map turned into view space, the vertex alpha; `CONFIG_TNORMAL` fades by the angle to the view: the `(1, -1)` flip named before the fade's `if` (both arms share it) keeps the blob's vector multiply |
| `distortion_panner.ps` | 30 | 0.10b's | the flat map (within 1/64) zeroed in a select before the flip (its zero arm is the blob's `(0, -0)`); the fade uses the face-signed normal |
| `forward_base_subuv.ps`, `forward_base_fire_subuv.ps` | 30 + 45 | 0.10b's | no particle lighting in the first; the fire's colour times its alpha, `pow(min(|n.v|, 1), 3)`, the soft edges, the uv distortion |
| `forward_volume_cone_base.ps`, `forward_volume_sphere_base.ps` | 30 + 15 | 0.10b's | the cone's falloff less 0.1, a tenth of the colour's alpha named first; the sphere's alpha times `clamp(solid_transparency, 0, 0.00001)`, ten over the depth |
| `forward_sphere_projection.ps`, `forward_view_angle_dependent.ps`, `forward_fake_translucency.ps` | 15 + 15 + 7 | from the blobs; 0.10b's; from the blobs | the projection's bone-weight fade (an exponent helper per weight); `t_emissive_color`; the translucency's ramp colour a `float4` |
| `forward_sky.ps`, `.vs`, `tracer.ps`, `motion_vectors_accumulation.ps`, `depth_accumulate_batched.ps`, `geometry_depth_pass.ps`, `fill_view_space_depth.ps` | 15 + 15 + 1 + 51 + 73 + 14 + 1 | 0.10b's, `vertex_base.vs` | the velocity no longer doubled, 1 in `.z`; the batched depth writes 0 even alpha-tested; the shadow-batched layout |

Headers: `forward_material_fixes.h` (new, ours: no record names it) holds what `psf_tc_modifiers.h` lacks:
`psf_calculate_sequence_tc` with a border (the uv inset by `sequence_parameters.z/1024`, no `frac`, computed
after the frame's size: with a constant uv fxc keeps that order), for the five forward families with
`CONFIG_SEQUENCE`; the grass normal they read is `grassmesh_vertex_input.h`'s now. `forward_lighting.ps` alone
still calls `fix_material_normal` there (the grass normal set again, a no-op elsewhere): without that call
fxc allocates the registers of 4 of its 900 permutations otherwise, and no spelling of the light state tried
(32 by `recover.py vary`, then 3 over all 900) gives the 900 without it. `common_samplers.h` declares `t_roughness`, `t_fresnel` after `t_base` and
`t_translucency` before `t_diffuse` (with the particle group's `t_transparency`): the forward families' slots.
0.10b's `psf_alpha_test.h` and `psf_detail.h` as they are (the records list them). No light header changed.

## 0.21d (`stock-021d/`, `families-021d.tsv`)

Only 0.26g is targeted here. The earlier archive contains 288 families and 19,236 permutations.
Its macro list (`recover.py` ORDERS) has `CONFIG_TDIFFUSE_POWER`, `CONFIG_VERTEX_BLENDED_DIFFUSE`
and `CONFIG_VERTEX_BLENDED_MASK` where 0.26g has `CONFIG_VERTEX_BLENDED_TECHNIQUE`, `_TILED_MASK`
and `CONFIG_ALPHA_TEST_CONSIDER_VERTEX_BLEND`.

**The overlay.** 0.21d lies between 0.10b and 0.26g, and most of its files are 0.26g's. `stock-021d/sm_4_0/`
holds only the files whose 0.21d text differs from `stock/sm_4_0/`'s: a header of another version, or a
program's own file. A 0.21d compile is the overlay copied over `stock/sm_4_0/` (one folder, the
overlay's files taking precedence), so a file the two builds share exists once, in `stock/`:

```
recover.py check <0.21d db> <family> stock-021d/sm_4_0/<family> --over stock/sm_4_0
recover.py vary  <0.21d db> <family> <template> --tree stock-021d/sm_4_0 --over stock/sm_4_0 [--as <file>]
recover.py inventory <0.21d db> <out> 021d=stock-021d/sm_4_0:stock/sm_4_0
```

Missing overlay files fall back to `stock/`. This is a partial reconstruction. Confirm
a donor key with the harness before using it. A match for one family proves only the paths
through the headers that it uses.

**Which files differ.** The include records date every file each blob was compiled from, and the two
builds' records of the same file are 3,600 s apart (the build machines' clocks): a file whose 0.21d mtime
is its 0.26g mtime less an hour is the same version. That holds for `common.h`, `common_iostructs.h`,
`common_samplers.h`, `common_material.h`, the null, user, decal, wires, post-process, beam-trail and
skinned vertex headers, `bone_weights.h`, `wind.h`, `light.h`, `light_accumulator.h`, `positional_light.h`,
`directional_light.h`, `light_functions.h`, `capsule_light.h`, `obb_light.h`, `sphere_light.h`,
`shadow_quality.h`, `filters.h`, `luminance.h`, `dof_functions.h`, `log_luv_color_space.h`, `fxaa.h`,
`sharpen_common.h`, `bake_decal_common.h`, `forward_probe_common.h`, `psf_parallax_terrain.h`,
`static_mesh_vertex_input_shadow_batched.h` and the `psf_*` headers but `psf_normal.h`, `psf_parallax.h` and
`psf_tc_modifiers.h`. Every other header 0.21d includes is another version: `common_cbuffers.h`,
`common_functions.h`, `common_defines.h`, `gamma_correction.h`, `debug.h`, `gbuffer.h`, `material.h`,
`vertex_input.h`, `vsf_tangent_space_transform.h`, the static, grass and particle vertex headers,
`static_mesh_vertex_input_lpv.h`, `fog_common.h`, `atmospheric_scattering_common.h`, `distortion_common.h`,
`colored_light.h`, `light_ps_helper.h`, `brdf.h`, `point_light.h`, `spot_light.h`, `spot_shadow.h`,
`parallel_light.h`, `plane_spot_light.h`, `shadow.h` (two versions in 0.21d), `offscreen_lighting_common.h`,
`common_samplers_material.h`, `block_compression_common.h`; `static_mesh_vertex_input_shadow.h` is 0.21d's
only (0.26g has none). Another version need not compile otherwise; the overlay gets one only when a
family shows it does.

**families-021d.tsv** (`recover.py tables` with `--build 0.21d=<db>`): `stock_0.21d` the overlay over
`stock/` (the 0.21d recovered state), `file` where the family's program is (`overlay`, `stock`, `none`),
`stock_0.26g` `stock/` as it is, `source_0.10b` vostok's 0.10b file as it is, then `same_bytecode_in_0.26g`
and `same_bytecode_in`. Every cell compiles 64 permutations at most, spread over the names, and all of them
when those 64 are identical: `identical` is every permutation.

### Recovered for 0.21d

| Family | Permutations | Overlay files | What it took |
|---|---|---|---|
| the families `stock/` gives as it is (the table's `stock_0.26g`) | 1 to 8 each | none | nothing: their 0.21d bytecode is 0.26g's, or the same source compiles to both |
| `vertex_base.vs` | 153 of 153 | `common_cbuffers.h`, `static_mesh_vertex_input.h`, `grassmesh_vertex_input.h` | the cbuffers' 0.21d layout; the statics pass the whole `TEXCOORD0` and the blend weight in every lane; the grass gust (below). The particles' 8 are close (below) |
| `gbuffer_pass.ps` | 5,954 of 5,958 | `gbuffer_pass.ps`, `gbuffer.h`, `gamma_correction.h`, `common_samplers_material.h`, `particle_vertex_input.h`, `fog_common.h` | 0.21d's vertex blend and vertex alpha test (below), the velvet's view vector `normalize(-view position)`, the normal packed without the `max(…, 1e-7)`, the colour encoded without the `abs`, the statics' detail uv their uv |
| `point_light_accumulator.ps`, `spot_light_accumulator.ps` | 18 + 18 | `brdf.h`, `point_light.h`, `light_ps_helper.h`, `shadow_quality.h`, the two programs | **the 0.21 light bodies** (below) |
| `capsule_light_accumulator.ps`, `obb_light_accumulator.ps`, `plane_spot_light_accumulator.ps` | 2 + 18 + 18 | the three programs | 0.26g's with 0.21d's uv `TEXCOORD0.xy/.w`, over the light headers above |
| `sun_shadow.ps` | 40 | the program | below |
| `composition.ps` | 34 | the program, `gamma_correction.h` (the decode without the abs too) | below |
| `complex_post_process_blend.ps` | 15 | the program | below |
| `apply_decal.vs`, `gather_luminance_count.ps`, `image_space_reflections.vs`, `rain_resolve.ps`, `.vs`, `ssao_filter4x4.ps`, `ssao_filter4x4_1.ps`, `wet_sufrace.vs` | 1 each | vostok's 0.10b files as they are | identical in the merged tree too |
| `atmospheric_scattering_on_geometry_temporary.ps` | 1 | the program | the two-argument fog, the uv `SV_POSITION.xy*screen_res.zw`, `s_eye_ray_corner` a `float4` |
| `forward_base.ps`, `forward_probe_lighting.ps` | 435 + 390 | the programs (0.26g's calling the two-argument fog; the probe's Beckmann roughness without the abs), `fog_common.h` | the fog below |
| `forward_lighting.ps` | 1,559 of 1,560 | the program | **0.21d's direct light** (below) |
| `forward_water.ps` | 120 of 120 | the program | 0.26g's with 0.21d's waves, rain, sun and fog (below) |
| `atmosphere_clouds.ps` | 4 of 4 | the program | written from the blobs: the three mips of the map tinted by `sky_clouds_parameters0`, lerped to the horizon colour `sky_clouds_parameters3` by `min(pow(1 - saturate((1 - 2 tc.y)/p1.y), p1.x), 1)`, with `CONFIG_TNORMAL` plus `pow(saturate(dot(normalize(view_direction), sun)), 2)*5*pow(1 - alpha, 3)`; no normal map, no fog, no ambient (its records list no `fog_common.h`), the input four `TEXCOORD`s |
| `vertex_base_offscreen_particle_lighting.vs` | 960 of 960 | `offscreen_lighting_common.h`, `particle_vertex_input.h` | the particles' offscreen outputs (below) |
| `depth_accumulate.ps`, `vertex_base_shadow.vs` | 146 + 80 | the programs, `static_mesh_vertex_input_shadow.h` (new), `vertex_input.h` | 0.21d's depth layout of the statics (below) |
| `gbuffer_emissive_pass.ps` | 79 of 79 | the program | the emission alone: 0.26g's `* parameters.color.a` is not there |
| `offscreen_particle_lighting.ps` | 7,448 of 7,680 | the program (and the vertex shader's headers) | **the particles' pixel shader** (below) |
| `bake_decal_composition.ps` | 58 of 132 | the program | below ("The decal bake") |
| `terrain_gbuffer_pass.ps` | 59 of 60 | the program | the albedo without the abs; the 60th is 0.26g's NaN-folded post-process permutation, as there |
| `environment_probe_lighting.ps` | 16 of 16 | the program | written from the blobs: the sphere the probe's position from `m_W`'s translation, nothing (both targets 0, an early `return`) where `t_probe_indices` names another probe and the pixel is inside 1/1.05 of the inner radius, the fade `1 - smoothstep(inner_radius, light_range*0.98, d)`; the box 0.26g's fade with its three factors `max(…, 0)` and, with `CONFIG_LOD_INDEX`, 0.26g's smart attenuation (the local normal computed right after the normal); the diffuse cube toward the normal plus away from it times `parameters.z`, a quarter each; the specular cube at `trunc(lerp(m², m, n.v)*num_mips)`, `m = 5(1 - sqrt(2/(roughness + 2)))`, lerped toward the diffuse cube at the reflection by `pow(roughness, 3)`, both times `saturate(t_probe_brdf.x)` read at the pixel; at lighting quality 3 two mips by `frac`; the box writes its diffuse first (its own `main`) |
| `subsurface_scattering.ps` | 30 of 30 | the program | written from the blobs: the centre's `brdf()` of the sun (`-normalize(position)`, roughness `parameters.y`), each of 16 Poisson taps at radii 2, 1, 0.2 over `max(view z/3, 1/8)` the tap's light plus its sun shadow times `(diffuse + 0.125)*0.333`, pulled back past 0.01 of depth; `surface.w*(max(specular light, 0) + shadow*specular*0.5)` added; alpha 0.75 |
| `distortion_base.ps`, `forward_volume_sphere_base.ps`, `forward_sphere_projection.ps` | 45 + 15 + 15 | the programs | the fade's view `normalize(position - m_V*eye)`; the sphere's alpha times `solid_transparency` unclamped; the bone weights raised without the abs |
| `ambient_light.ps`, `apply_ssao_and_hba.ps`, `view_mode.ps` | 24 + 2 + 1 | the programs | the box's fade unsaturated; the SSAO 2.5 times; the albedo view without the abs and the SSAO view without the half |
| `vertex_base_unwrap.vs`, `vertex_base_bake_decal_occlusion.vs`, `editor_texture_density.ps` | 15 + 15 + 14 | the programs | the uv without `frac`; every mesh's own local position (unskinned) through `local_to_occlusion`; the bands about 512² texels (262144, over to 4194304, under to 16384) |
| `god_rays.ps`, `motion_blur.ps`, `god_rays_mask.ps` | 5 + 5 + 1 | the programs | 0.21d's quality -1 is read as unsigned by the preprocessor: the qualities tested by `==` (quality 3's code at 3 only); the god rays' sun at `-sun_direction_parameter`, 0.10b's `exp(-20 d^p)`; the mask (0.10b's) in x alone |
| `blur_horizontally.ps`, `blur_vertically.ps`, `blur_accumulate.ps`, `blur_downsample.ps`, `blur_add.ps`, `blur_add_first.ps` | 8 + 8 + 8 + 1 + 1 + 1 | the programs | 0.10b's over 0.21d's input (`SV_POSITION`, the uv, no colour); `blur_add` a stub (0), `blur_add_first` the level at half |
| `apply_decal_diffuse_write.ps`, `apply_decal_normals_blend.ps`, `apply_decal_normals_write.ps`, `image_space_reflections.ps`, `fill_environment_probe_face.ps`, `wet_sufrace_copy.ps`, `wet_sufrace_write_normal.ps` | 1 each | the programs | stubs (0) for the first two; the two decal results copied; 0.10b's reflections with 0.21d's normal and the mask from `t_parameters.y`; 0.26g's mirror face and wet-surface copies under 0.21d's names |
| `copy_image.ps`, `gather_luminance_in_range.ps`, `post_process_post_sharpen.ps`, `atmospheric_scattering_on_geometry_add.ps`, `make_mie_rayleigh_texture.ps`, `ssr_mask.ps`, `hiz_fill_culling_results_buffer.ps` | 1 each | the programs | `v2p_TL` (with `COLOR`) for the first two; the fixed encode (no `gamma_correction_factor`); the rayleigh table bound first; `atmosphere_parameters` and green's terms -1.48806 and 1.4211347; `(1 - n.v)^7`; this frame's `m_V`, `m_VP`, `m_P` |
| `ssao_filter_upsample.ps`, `ssao_filter_upsample_temporal.ps`, `olta_blend.ps`, `bloom_combine.ps` | 1 + 1 + 2 + 1 | the programs | 0.10b's as it is; the temporal one over the accumulator's ao and depth (`.xy`), the count in the result's `.y`, two targets; no blur at any shading quality; the three levels packed as RGBM over 32 (`m = ceil(saturate((r + g + b)/32 + 1/255)*255)`, `rsqrt(x)*x` for the root) |
| `post_process_sraa.ps`, `bake_decal_border_padding.ps`, `ssr_apply.ps`, `ssao_accumulation_hq.ps` | 1 each | the programs | written from the blobs: no resolve yet, the frame encoded; an empty texel (the diffuse's alpha 0) takes the four targets of the first filled one of the 21 x 21 three texels apart (no `texture_type_index`); the reflections' eight mips at `roughness^4*7`, two lerped, times `t_probe_brdf.x`; 0.11e's hemisphere with `[loop]`s (three rings of eight), its frame the projected normal's axis normalized three times (`normalize(axis.zxy)`, `.yzx`, itself: fxc keeps the three), the rotation from `t_random_rotates - 0.5` (its squares before the off-diagonal), the distance stepped by 25/24 after the frame's sum, the seen depth from `t_frame_depth_downsampled` read before the expected one, the saturated occlusion before the in-front test |
| `atmosphere.ps`, `atmosphere_clouds.vs`, `block_compression_bc1.ps`, `block_compression_bc3.ps` | 1 each | the programs, `block_compression_common.h` | written from the blob: the fog's sun colour through a mie phase over `sqrt(|denominator|)`, five times, plus the rayleigh table by its phase and the mie table, in [0, 3]; no tangent frame; the 565 quantization by signed division (`bc3nm` stays identical); BC3's alpha end points over 255 as floats |

**The 0.21 light bodies** (`point_light_accumulator.ps`, `spot_light_accumulator.ps`, all 36 0.21d
permutations byte-identical): the programs the `three-maps-021-lighting` pack carries as 0.21d bytecode,
now with their source. Their uv is `TEXCOORD0.xy/TEXCOORD0.w` (0.26g's `SV_Position.xy*screen_res.zw`), no
SSDO; `brdf.h` is 0.26g's GGX distribution (alpha = roughness^6/2 + roughness/10, no clamp) with Schlick's
fresnel on v.h for both terms (the diffuse `saturate(max(n.l, 0)*(1 - F))`), the geometry of the view only
with Beckmann's k (`m = pow(2/((1 - roughness)*255 + 2) - 0.00778, 0.48)`, `k = sqrt(m*m*2/pi)`, the same
power as `forward_probe_lighting.ps`), the specular `saturate(n.l F G D 1.2/(4 v.h))`; pi is `3.1415926f`
(the shipped 1/pi and 2/pi are that float's, one ulp above `3.14159265f`'s); the view direction
`normalize(-position)`; the accumulators unclamped. The shadows: no depth bias, the receiver moved
`normal*24/size` (the spot `*12`), 0.26g's kernels; GLOBAL_SHADOWMAP_QUALITY -1 (shading quality 3 with
the shadow quality off, 0.21d only) takes the four taps, so `shadow_quality.h` names 2 and 3 (fxc reads
the -1 as unsigned). The statement order of `brdf()` is the shadowed programs' schedule: `m` first, n.v
before n.l, `m*m` after n.h², k just before the geometry.

The G-buffer in 0.21d's macros: `CONFIG_VERTEX_BLENDED_DIFFUSE` blends `t_vertex_blended_diffuse` (through
`s_base`, at the surface's uv) in by `w = 1 - parameters.vertex_blend` (the coloured statics' vertex alpha,
the plain statics' uv x, 0 elsewhere); `CONFIG_VERTEX_BLENDED_MASK` sharpens it to `pow(saturate(pow(w, vbp.y)*
lerp(diffuse.a, 1, w)*(vbp.x + 1)), vbp.x)`; the blend is of all four channels with the blended colour's
alpha the base map's (`diffuse.a`, a local of its own: with `color.a` fxc folds the alpha's difference
to 0), the weight and the blended read before the albedo's multiply; `CONFIG_VERTEX_BLENDED_NORMAL` lerps
the normal to the blended map's. `common_samplers_material.h` binds `t_alphablended_diffuse` and
`t_vertex_blended_normal` before `t_translucency` (no tiled mask in 0.21d). What differs: the 4 wires
permutations (type 13) with the masked blend and the blended normal but no normal map, where fxc packs
the face-signed constant normal into other lanes than the blob's (one instruction more). `CONFIG_ALPHA_TEST` with `CONFIG_VERTEX_ALPHA_TEST` clips `(a*pow(v,
vatp.x*0.7) + 0.2 + pow(v, vatp.y*7))*lerp(1, saturate(a*3), vatp.z) - 0.4` (v the vertex blend value, a
the albedo's alpha), without it `a - alpha_ref_parameter`; the vertex alpha test alone does nothing here.

The grass (`grassmesh_vertex_input.h`): 0.26g's sway is 0.21d's bend `dist*pow(cos((object z*0.81 +
time)*frequency), 2)*0.5` plus a gust: two `get_random_value` of the instance's world xz (`*0.1` the height
scale `(r*0.5 + 0.5)*2`, `*100` + 0.25 the gust's speed and amplitude), `|cos(g*500*z + g*f*t)|*(sin(g*f*t*16
+ g*500*x) + 0.75)*h*len*(g*wind.z)*0.5` along the wind, the offset's y `-(2 (r*0.5 + 0.5))*|offset.xz|`.

The particles (`particle_vertex_input.h`): 0.21d builds the billboard in the vertex shader (0.10b's code
with `locked_no_rotate_axis_index`, nine locked axes, the align-by-direction cases 6 to 8 and below 6 over a
basis of the particle's direction, the camera-facing case from `eye_position`), and every particle vertex
carries its centre's fog in `TEXCOORD5` (`fog_common.h`'s 0.21d `calculate_fog(view, to_sun)`: the
scattering colour `atmosphere_parameters0.xyz`, no table, a linear distance fog `(d - atm2.w)/atm3.x` with
`exp(-atm3.y*eye y)` and the height term `(1 - exp(-k))/k`, the colour times 0.2). Proven by
`gbuffer_pass.ps`'s particle types (the output layout) and `vertex_base.vs`'s 8 particle permutations (the
billboard and the fog).

The sun's shadow (`sun_shadow.ps`, 40 of 40): 0.26g's program without the filter radius, the depth bias
uniform and the normal blend; the receiver moves `N*reach*16/map size`, the four taps 0.6 texels out (a
loop over the kernel: written out tap by tap fxc puts the depth in another lane) against `z - 0.0001`, the
Poisson disc turned by the world position projected by `sun_fixed_matrix` (not the shadow position), the
clouds without the 0.2; quality -1 is quality 0 (four taps, the 512 map). The two versions the records
show (2014-04-18 and -21) compile to the same programs.

The composition (`composition.ps`, 34 of 34): 0.26g's resolve with 0.21d's `brdf()` (the roughness
unscaled, the view `-normalize(position)`), the light through thin surfaces `light*max(n.l, 0)*thin*t +
light*t*0.005` in a `[branch]`, without the light from above; no rain, no reflections' target, no SSDO; the
specular tint at lighting quality 3 is off at shadow quality -1; the light sum `translucency +
sun_diffuse + accumulated`.

The post blend (`complex_post_process_blend.ps`, 15 of 15): the bloom `(a*a)*(c*c*4)` lerped in, the
lens flares added after the light scattering, the curve `1 - exp(-c^1.2*3/(10 min(max(L, 0), 0.9) +
1.000001))`, the vignette unclamped, the bokeh's samples no blurrier than the pixel where they are
nearer (`lerp(r, r_pixel, (half)(z_pixel < z && r_pixel < r))`), the input the post-process passes'
`v2p_TL` (with `COLOR`); quality -1 is quality 0.

**The 0.21d fog** (`fog_common.h`'s `calculate_fog(view, to_sun)`, the same in the particles' vertex
shader and the forward passes' pixel shaders): the height term and its test read the view vector's `y`
(not the direction's); the scattered amount `atm0.w*s` is named after the scattering and the colour is
built in three statements, `color = fog*lerp(atm2.xyz, sun_color*atm1.z, sun); color +=
atm0.xyz*amount; color *= 0.2` (written as one sum, in any order or grouping, `mad()` included, fxc fuses
the scattered product into the multiply-add where the blobs fuse the fog's). `brdf.h`'s `pi` is
3.14159265f (the probe lighting multiplies by it); 0.21d's `brdf()` divides by 3.1415926f, whose 1/pi and
2/pi the lights' blobs carry.

**The live forward fog pack** (`v021d-forward-fog@5`: 840 `forward_lighting.ps` programs and some of
`forward_base.ps` and `forward_probe_lighting.ps`), built by resource-porter's
`weather_fog_021/forward_glass.rs` and `examples/forward-fog-021-pack.rs`: it keeps each native 0.26g program
(lighting and transparency) and transplants the fog block (its instructions 10 to 55) of one pinned 0.21d
program, `forward_base.ps/______0________2__010__3...`, into fresh registers behind the 18 scene markers;
three pinned pairs for vehicle glass take theirs from 0.21d `forward_base.ps`, `forward_probe_lighting.ps`
and `forward_lighting.ps` programs. Every input of the transplant is now compiled from source here: the
fog donor and the base and probe glass donors are among the 0.21d permutations identical above (the
pinned files are the shipped 0.21d blobs, whose DXBC these sources rebuild byte for byte), and the native programs are `stock/`'s (`forward_lighting.ps` 900 of 900,
`forward_base.ps` 495 of 495, `forward_probe_lighting.ps` 225 of 225), and the direct-light glass donor,
`forward_lighting.ps/_0__111_0___001__000___1___0____0_0_____________0__0_0_____________`, is among 0.21d's
`forward_lighting.ps` 1,559 (below). As for the lights, the transplant itself (the block in fresh registers
behind the markers) is a splice, not one compile's output.

**0.21d's direct light** (`forward_lighting.ps`, 1,559 of 1,560): 0.26g's program (one light a draw, the
`light_type` chain of point, spot and parallel) over 0.21d's light headers (`brdf()`, `point_light_impl`,
the light's colour as given), the two-argument fog, no `CONFIG_SEQUENCE`, no `fix_material_normal`; the
parallel light's view `-normalize(position)` and its roughness unsaturated, the alpha's fresnel over
`normalize(-position)`. The sun's cascades are 0.10b's shape: the four projections first, the Poisson
tap's seed the last cascade's projection `mul(m_shadow3, p).xy` (not divided, not the cascade's own),
then the `if` chain with the sampler projecting again (`cascade_tc` in the taps: the post-process type,
whose position is constant, recomputes them as shipped); the taps `1.5/1280` over `q + 1` (over `q - 1`
from quality 2) apart against `z - 0.0001`. What differs: the decal type with the diffuse map,
transparency and soft edges at shadow quality 0 (`_0__010_0___000__001___10___0____0_0_____________1__0_0_____________`),
where the blob folds the point light's `min(d/r², 1)` into `div_sat` (the residue's rule below:
`saturate` in `point_light.h` folds in 5 of 87 sampled programs where `min` misses this one only).

**The water** (`forward_water.ps`, 120 of 120): its records open `psf_tc_modifiers.h` and end with
`fog_common.h`. The waves are three reads at `|world xz|*0.01` scaled by `s*100`, `s*2` and `s*10`, `s = 2 -
depth fade`, scrolled by `t*0.005`, `-t*0.005` and `-t*(-0.0025, 0.00375)`, summed `w1*0.133 + w2*0.3133`
and then `+= w3*0.1333` (the third read after the first sum), times 0.2 into the normal; the rain's rings at
every shading quality; the sun's specular at shading quality 3 with roughness 0.1 (0.21d's `brdf()`, no
`t_parameters`); the refraction offset over the depth without the `max`, `pow(1 - local.a, 12)` and `soft*pow(view.y,
0.4)` without the abs; the cascades as `forward_lighting.ps`'s (their Poisson seed `tc3.xy`).

**The particles' offscreen outputs** (`vertex_base_offscreen_particle_lighting.vs`, 960 of 960):
`particle_vertex_input.h` gets the lighting (`TEXCOORD6`, particle quality 0) or the view position and
cascade (`TEXCOORD7`) after its fog when `offscreen_lighting_common.h` came first, both of the particle's
centre (`input.position`) and the billboard's normal. 0.21d's `offscreen_lighting_common.h` is 0.26g's but
for: the diffuse is `brdf()`'s (`saturate(n.l (1 - pow5(1 - v.h)))`, f0 0) over the wrapped `max((n.l +
1)/4, 0)`, the view `normalize(-p)` (the sun's `-normalize(p)`); the spot's attenuation by
`positional_light.h`'s `light_attenuation_power` (the point's by the buffer's); past the cascades the
cascade is 0; the vertex's 3 x 3 taps against `z - 0.0001` (fxc keeps their loops).

**The depth layout of the statics** (`depth_accumulate.ps`, `vertex_base_shadow.vs`): their records open
`static_mesh_vertex_input_shadow.h`, 0.21d's only, for types 1 and 2: position, `TEXCOORD0`, `NORMAL` and
type 2's `COLOR` in (the last two unread), the world position and the whole `TEXCOORD0` out, the base wind
for `CONFIG_WIND_MOTION` 2 and for 1 without colours (no detailed bending), no displacement. The two
programs define `STATIC_MESH_VERTEX_INPUT_SHADOW` (our name) and `vertex_input.h` picks the header.

**The decal bake** (`bake_decal_composition.ps`, 58 of 132, every permutation without `CONFIG_TNORMAL`):
0.26g's program at the surface's uv (no `viewport_size_scale`), `t_aoac` encoded as the colours are, the
fresnel and the smoothness the maps' `float4`s (their alpha the map's, 0 under a decal, the camouflage's
smoothness lerped in all four channels), the normal kept in the map's layout (`float4`, x in `.w`, y in
`.y`), the decal's normal by its whole alpha, the normal target `(x, y, 0, 0)` with the compression and
`(0, y, 0, x)` without. What differs, the 74 with the normal map: the blob keeps the camouflage normal's
sum and the decal's normal in their own lanes and swizzles at the lerp into the map's layout (`add r1.yz,
-r0.yyxy, ...`, `mad r0.xy, w, r1.zyzz, r0.xyxx`), and selects the target's x and w as one two-lane `movc`
after a `mov r2.x, r0.y` in both arms of the decal's `if`; ours lets fxc carry the swizzle into the sums
and three instructions go. Tried (`recover.py vary`): the normal as a `float2 .wy` or `.yw`, read whole
then swizzled, a `float4` filled by `.wy`; the camouflage's lerp per component, as a `float4`, named; the
target as two selects, one select of two `float4`s, an `if`, a swap of a copy: none moves the lanes.

**The particles' pixel shader** (`offscreen_particle_lighting.ps`, 7,448 of 7,680; 3,328 before, the
permutations that ship 0.26g's bytecode: particle quality 0 on every vertex type but the particles, the
constant 0). 0.26g's program with `colored_light.h`'s two uniforms declared (0.26g hides them) and 0.21d's
per-pixel light, from the blobs: the lights' loop is not unrolled (a `for` without `[unroll]`: fxc unrolls
one light and from two hoists the loop's invariants, the sun's three cascade taps among them), each light
`shadow*(color*intensity*diffuse + max(n.normalize(p - l), 0)*0.25*color*intensity*attenuation*(1 -
transparency))`; the diffuse `brdf()`'s (Schlick on v.h, f0 0) over `n.l` wrapped by the opacity,
`max((n.l + w)/(1 + w)^2, 0)` with `w = 1 - t^2` computed in the loop after the light's read; the point's
and the spot's diffuse only where the attenuation is at least 0.00001, a `[branch]`, with `diffuse *=
attenuation` after it; the point arm computes the light direction and the view before the attenuation and
its kind test is a `[branch]` too (without it fxc sinks the two vectors into the inner branch), the spot
arm computes them inside and attenuates by `positional_light.h`'s `light_attenuation_power`; the sun's
pixel shadow one tap of the cascade it is in (the three projections and the three inside tests first, then
the `if` chain), the particles' one tap of their vertex's cascade (no jitter, no filter). What differs:
the 192 particles at particle quality 0 with the distortion and without the fade, and 16 at quality 2, as
0.26g's 104 do (the first normal's `rsq` held; six spellings of 0.21d's distortion, the coordinates as one
`float4` among them, change nothing); 24 one-light programs (8 grass, 16 particles) where the blob folds
the attenuation's `min` into `div_sat` (the residue's rule below).

Tried once each, no change: the wires' 4 `gbuffer_pass.ps` permutations (the blended normal's lerp as
`lerp`, `a + (b - a)*w`, a `.xxx` weight, inline).


For 0.21d comparisons use the direct results in [families-021d.tsv](families-021d.tsv).
The overlays describe donor code only. Their omissions are outside the 0.26g reference build.

## Earlier compiler experiments on 240 mismatches

These notes predate the clamp search above. At that point 234 cases were in
`offscreen_particle_lighting.ps`, one in terrain and five were single programs. The examples below
use fxc 9.29 and the same flags as the full build.

**How fxc turns a clamp to [0, 1] into `_sat` or `min` (toys).** With `d = dot( v, v )`, `r` a loaded
float and nothing else in the program:

| Source | Emitted |
|---|---|
| `saturate( d/( r*r ) )`, `saturate( d*d )`, `saturate( d )`, `saturate( sqrt( d ) )` | `div_sat`, `mul_sat`, `dp3_sat`, `sqrt_sat` |
| `saturate( abs( x ) )`, `min( abs( x ), 1 )` | `min r, \|x\|, l(1)` |
| `saturate( exp( x ) )`, `clamp( exp( x ), 0, 1 )` | `exp`, `min r, r, l(1)` |
| `min( d/( r*r ), 1 )`, `min( 1, d/( r*r ) )`, `min( d*d, 1 )`, `min( sqrt( d ), 1 )` | the instruction, then `min`: never `_sat` |
| `clamp( d/( r*r ), 0, 1 )` | `div`, `min r, r, l(1)` |
| `clamp( x, 0, 1 )`, `min( max( x, 0 ), 1 )`, `max( min( x, 1 ), 0 )`, `min( saturate( x ), 1 )` with `x` of unknown sign | `mov_sat` |
| `abs( d )`, `abs( d/( r*r ) )`, `abs( 1 - saturate( … ) )` | the `abs` is dropped |

A `saturate` or a clamp is a lower bound and an upper bound, and two rules meet on them: A, the pair
becomes `_sat` on the instruction that makes the value; B, the lower bound is dropped where fxc knows the
value is not negative (a self dot product, a square, their quotient, `abs`, `exp`), which leaves `min`. A
written `min( x, 1 )` never becomes `_sat`. Which of A and B a `saturate` of such a quotient gets is not
fixed by the expression. The same toy (`pow( max( 1 - saturate( d/( r*r ) ), 0.001 ), p )`, with
`sqrt( d )` and two inputs in the result) gives `div_sat`; it gives `div` and `min` once the program
also has, anywhere: a literal 0 in the result's constructor, a variable set to 0 and added to
(`m = 0.f; m += x`), `x*0.f`, `lerp( 0.f, y, x )`, a dot product with a vector that has a 0 lane, or
`SampleLevel( s, uv, 0 )` (with level 1: `div_sat`). It stays `div_sat` with `max( x, 0.f )`, a comparison
with 0, another `saturate`, `x - 0.f`, `0.f + x`, or a loop's sum that starts at 0. Dead statements
count too, but only those that set a constant: with k dead `float dead = 0.f;` at the top, k from 0 to
71, the toy is `div_sat` or `min` by k with no period (`min` at 6, 7, 19, 21, 24 to 28, 35, 36, …); the
same k of `int dead = 0;` give the same row, `= 1.f` and `= 3.f` give one other row between them, a
`float2` and a `float4` each another; renaming the variables changes nothing, and neither `float dead;`
nor `float dead = p.x;` (a dead copy of an input) ever changes the choice; the same dead statements in
the middle of the function or after the `saturate` give two more rows. Over k from 0 to 399 the row has
runs of up to 36 alike and no period (58 % `div_sat`). The toy with zeros in its result stays `min` for
all k. So the choice is one decision for the whole program, taken from every
constant the unoptimized program sets or folds, dead ones included, by their number, their width and
whether they are zero: what the statements between them compute does not enter.

**The 130 folds (`offscreen_particle_lighting.ps`).** The shipped programs are rule A in 130 lit programs
and rule B in the other 1,490, for the attenuation and for the edge-on fade together (a program has every
one of them as `_sat`, the fade's as `mov_sat |x|`, or every one as `min`): the original has a `saturate`
or a clamp there, as 0.10b's text has (`pow( max( abs( 1.f - saturate( square_distance/square(
light_range ) ) ), 0.001f ), light_attenuation_power )`, `point_light.h`), not `min`. The deferred point
and spot lights (16 + 16) are identical with `min`, with `saturate` and with `clamp` in `point_light.h`:
their `min` is fxc's rule B. In this family's pixel shader the three differ:

- `min` in `offscreen_attenuation` and in the fade (the source as it is): `min` in every program, the
  1,490 right.
- `saturate` in both, or `clamp( …, 0.f, 1.f )` in both: the mixture. Of the 2,160 quality-2
  permutations 1,766 have the shipped choice with `saturate` (44 of the 130 folds, 308 folds that are
  not shipped) and 1,766 with `clamp` and `fill_material_parameters` left out (40 and 304); 0.10b's
  whole expression (`abs`, `square()`) gives 50 of the 130 on a sample with twice the false folds. A
  fifth of the lit programs fold where a twelfth are shipped folded, and the ones in common are no more
  than chance gives. The vertex shader stays identical with `clamp` in the shared header (72 of 72 lit
  ones sampled).
- Which rule wins is decided once for a whole program, by its statements before optimization. With
  `clamp`, 0 to 71 dead `float dead = 0.f;` at the top of `main` give three watched programs 22, 18 and 12
  folds of the 72 cases, scattered, with no period; `= 0.f` and `= 1.f` differ; a `float4`, an `int`, a
  statement inside `offscreen_attenuation`, a constant added to a live expression, another literal in
  one: each changes the choice in some program. It is the same with `saturate`, and with both soft-edge
  loops unrolled (no loop left in the program).
- What does not change it, in every case tried: comments and blank lines, a function that is never
  called, an unused struct or typedef, a renamed local, added parentheses, a declaration without a value
  (`float dead;`), an empty statement, a statement just before the `return`, dead statements without a
  literal (0 to 11 of `float dead = position.x;` or of `float3 dead = position*parameters.tc.x;`, where
  as many of `float dead = position.x*2.f;` do change it: only the literals count), the length of the file's
  path, extra `/D`, Wine's heap checking (`WINEDEBUG=warn+heap`). An unused `static` global does change
  it. `CONFIG_TDIFFUSE` (a live sample and a multiply in the place of a constant) usually does not, in
  the shipped set as in ours: the shipped folds come in pairs over it.
- The shipped set is regular where the programs are the same: the four skinned types and the wires fold
  in one program each, the same one (2 lights with the diffuse and normal maps, the distortion and the
  fade), the plain statics in one (the same with 1 light), the null and user types in none, the two
  particle types in the same 17. Ours is as regular (the skinned types alike, the null and user types
  alike) with other programs, and more of them: 3 to 11 of a type's 27 where the shipped have 0 to 5.
- A program that folds cannot be cut down: line-wise delta reduction of a preprocessed folding program
  (1,240 lines) stops near 230, with `main` whole, because every removal redraws the choice.

So the fold is not a spelling to find: it is a function of every literal constant of the unoptimized
`main` and of everything inlined into it, in their places (the zeros and ones a program sets and never
reads among them: each vertex type's `clear_material_parameters` and `get_material_parameters`, the
lights' `shadow = 1.f`, the sums' `= 0.f`), which the bytecode does not record; the code between the
literals does not enter. The source keeps `min` (1,490 of the
1,620 lit programs right; `saturate` or `clamp` lowers the count by 264 at quality 2). What would settle it:
the original text of this family's `main` and of the headers it inlines; the shipped set of 130 is then
the test, since a source that differs anywhere matches it no better than chance.

Short of the text, what is left to search is small and can be tested a part at a time: only where the
source sets constants (`saturate` in both places; then each choice of the kind `float shadow = 1.f`
before the kinds' `if` or in each arm, the sums started at 0 or by their first term, the normal without
a map as `mul( basis, float3( 0, 0, 1 ) )` or as the column, `fill_material_parameters` and each type's
`clear_material_parameters`, which copy a struct whose members are constants). A vertex type is its own
test, since its programs read no other type's header: the null and user types must fold in none of their
27 programs each (a wrong candidate does so once in some 400 tries at a fifth folding), the plain
statics, the skinned types and the wires in exactly one named program each. A first pass of that
search, 32 candidates over `saturate` (with or without `fill_material_parameters`; `attenuation` and
`shadow` set to 1 before the kinds' `if` or in its arms; the normal by `mul` or as the column; the
attenuation as above or as 0.10b's expression with `abs` and `square()`; the kinds compared with `int`
or `float` literals), gives the null type 2 to 13 folds of its 27: none is the original.

**Register choices: what the shipped allocation implies.** fxc's allocator, as the toys show it: an
instruction's result takes the lowest free components (a vector's lanes all in one register, reserved
as a unit when its first lane is written, even when the lanes are written at different loop levels); an
operand that is read for the last time frees its components for that same instruction's result. A
shipped program that passes over a free component therefore had something in it when the registers
were given out. Dead statements do not do that: 40 variants with dead assignments change nothing in
`filter_fog_ambient_occlusion.ps`, 32 in `rain_sprite_drops.vs` and in
`fill_environment_probe_face_diffuse.ps`, 24 in `ssao_hemisphere_stable_radius.ps` (unlike the fold
above, these choices do not move with the unoptimized text).

- The 104 (`offscreen_particle_lighting.ps`, types 7 and 8 with the distortion and without the fade). Two
  shapes. Without a diffuse map at quality 0 (`dp3 r0.w` then `rsq r1.x`, the second sample in `r3`, the
  second normal's scratch in `r0.w` again): this is, register for register on those instructions, what
  fxc gives when the first normal's squared length is read once more before the second sample (a toy
  edit: `tc1 += d1`); read at the end of the function instead, the second normal's scratch moves to
  `r1.y`. So the length is held from its `rsq` to just before the second normal's `dp2`. With a diffuse
  map, and in the 8 at quality 2 (`dp3` into the register the first coordinates left, `r1.x` or `r4.x`,
  then `rsq r0.w`): there `r0.w` is taken while the `dp3` is placed and free one instruction later; the
  toy edit does not give this shape. With the fade the shipped programs reuse the register as ours do,
  so what holds it is not in the distortion's own text, which is the same there. STAT is equal in all
  104 (no instruction or move more in the shipped ones).
- `terrain_gbuffer_pass.ps`, the post-process type with height mask 3. The shipped lanes y, z, x follow
  from one held component: `r0.x` is taken from the instruction after layer 0's last height sample
  until layer 3's loop ends (layer 2's coordinates go to `r0.zw` and layer 3's whole state to `r1`, its
  last coordinates then to `r0.xw`), and each result takes the lowest component free at its time. The
  loop's coordinates are one two-lane unit and (height, bound) another. STAT differs here: the shipped
  program has 185 instructions and a move count of 65, ours 186 and 70, and five other shapes of
  `parallax_layer` (an `inout` coordinate, the loop run on the coordinate itself, the offset returned,
  height and bound as one `float2`, the fade computed first) all give 186 and 70.
- `fill_environment_probe_face_diffuse.ps`. The shipped program reserves `r2.w` beside the direction's
  three lanes from the outer loop on (the count's copy goes to `r3.w`, everything after it one
  component later), and adds the count after the sum's `mad`. STAT's move count is 38 against our 39
  (14 listed in both): the original has one copy fewer. 72 structures (the direction's lanes as floats,
  as a `float3` filled per level or built in the inner loop; the flip as a reassignment, a second
  variable or an `if`; the weight named or not; the count before or after; the sample named or not)
  all give 39; a four-lane direction (`float4( x*0.1f, dy, dz, 0 )` normalized whole, its `w` as the
  level of detail, or assigned outside the loops) is narrowed to three before the registers are given
  out; with the sum a `float4` whose `w` counts, fxc holds the constant 1 in a register for the loop.
- `filter_fog_ambient_occlusion.ps`. `r1.w` is never used by the shipped program: something held it over
  the inner loop, after the row counter's start (`r1.z`). Not a dead counter or accumulator carried by
  the loop (six forms), not a constant held in a variable (the step, the radius, the count: eight), not
  `color`, the sum's term or the coordinate declared outside the loops (eight), not a wider coordinate
  (`float3`, `float4` with the level of detail: six): fxc removes each before the registers are given.
- `ssao_hemisphere_stable_radius.ps`. In the shipped program the last iteration is scheduled like the
  other 31; ours frees the registers of the normal, the random vector and the radius there and fxc
  reorders. If any one of the three is read once more after the loop (written to `o0.y` in a test) the
  last iteration comes out as shipped: with the radius the listing is the shipped one but for the
  result's two `mov`. No form found keeps one of them needed without leaving an instruction: a product
  with 0 or an unread value (nine forms), an output written and overwritten (six), the next ray computed at the end of
  the body with one trip cut (three), the loop counted down, as a `while`, with a `break`, or to 33
  with the body under `i < 32`, the radius multiplied into `xy` and `z` apart (six). STAT is equal.
- `resolve_particles.ps`. fxc knows the range of the index: `abs( index - 3 )` becomes `3 - index` (as,
  by their distance, `( 3 - index ) & 3` and `( 3 - index ) % 4` do), which is then pushed into the select
  (`movc -2`, `ine`) whenever the index has no other reader; with a second live reader the select stays but the shift is
  still distributed (`ineg`, `ishl`, `+ 12`). The shipped `iadd l(3), -x` followed by `ishl` is neither:
  the corner reached the table's index as a value fxc did not see through. A table `{ 3, 2, 1, 0 }`
  read at the index stays a table (as `resolve_particles3.ps` has its `{ 0, 1, 2, 3 }`); the offsets as
  `int4x2[4]` or as a struct of four behave as the array does; the quadrant from two `if`s is the
  select again; 80 variants with dead assignments change registers at most.
- `rain_sprite_drops.vs`: nothing new but that dead assignments do not move the constant (32 variants).

**STAT as a second reading of a blob.** The STAT chunk's move count is larger than the `mov` lines of
the listing (`resolve_particles.ps`: 14 counted, 13 listed; the probe bake: 38 counted, 14 listed): it
counts moves the listing no longer shows. Where a `close` program's STAT differs from the shipped one
(the terrain permutation, the probe bake) the two sources differ by such a move, not only by a
register; where it is equal (the 104, the SSAO, the fog filter, the rain) they do not.

## Earlier attempts on the five single programs

| File | State |
|---|---|
| `ssao_hemisphere_stable_radius.ps` | close: the last of its 32 iterations orders three sample coordinates differently (README: what was tried, three rounds; the third by `recover.py vary`: the three depths as scalars, one `float3` constructor, inside a `[branch] if (true)`, or subtracted from the expected depth one at a time, the 0.02 tap first: all 17 lines apart but the last, 635) |
| `filter_fog_ambient_occlusion.ps` | close: one register choice in the inner loop (README: what was tried, three rounds; the third by `recover.py vary`: the sample and its square in a helper, the offset as a `float2` filled per loop level, the counters as one `int2`: all the same 11 lines) |
| `resolve_particles.ps` | differs by 8 listing lines (was 27): the offsets as a 4 x 4 table and the quadrant's `odd ? int2(1, 2) : 0` summed `y + x` match; the corner `3 - sum` is either pushed into the select (`movc -2`, `ine`) when named, or distributed over the table's `*4` (`ineg`, `+12`) when written in the index. Tried: a named corner before, after or inside the loop, `uint`, `& 3`, `max`, `clamp`, `3 - y - x`, `-=`, a dot, 1-D tables with `*4` or `<< 2`; then (`recover.py vary`) `uint` arithmetic, `3u - (uint)`, `-index + 3`, `3 + -index`, `3 - min(index, 3)`, the select of `(-1, -2)` plus 3, the corner's row copied to a local array, the weights' row read before the loop: only `index ^ 3` keeps the blob's shape (the corner once, `ishl` by 2, the table at `+1..+3`), with `xor` in place of the blob's `iadd 3, -x` and the weights' product operands swapped (5 lines) |
| `rain_sprite_drops.vs` | close: the drops' fall `v*50*phase - v*(w + 1)*25`; the blob keeps `(w + 1)*25` and `v*50` as their own products, every spelling tried either sinks a constant to the end of its chain or scales `v*50` by `(w + 1)*0.5`. Third round (`recover.py vary`, 24 spellings): with `fall = v*50` named and read twice (`fall*phase - fall*((w + 1)*0.5)`) fxc keeps `fall` and the scalar first (9 lines: `(w + 1)*0.5` times `fall` where the blob has `(w + 1)*25` times `v`); reading `v` in the second term (`v*((w + 1)*25)`) gives the blob's scalar but fxc then turns `fall*phase` into `(phase*v)*50` (23 lines) |
| `fill_environment_probe_face_diffuse.ps` | close (written again from the blob; from the listing): the middle loop's count in `r2.w` where the blob has `r3.w` (50 listing lines). Tried: the direction's components per loop level as floats, as a `float3` or a `float4` filled per level, `rsqrt` written out; the count before or after the sum, the sum and count as one `float4` (and the earlier list in the README's lights section); third round (`recover.py vary`): the counters declared before the sums, the count declared first, the counters declared outside their loops, pre-increments, the count incremented after the sum or as `count++`: none nearer |

## Source inputs to the 0.26g lighting and forward fog adapters

The companion [resource-porter change](https://github.com/srp-survarium/resource-porter/pull/150)
adds an input mode to `lighting-021-pack` and `forward-fog-021-pack`. The two
generators still apply the existing profile joins and check the archive
fingerprints. Stock resources provide their include records. Each DXBC used
by an adapter comes from the source build below. The separate probe tier
programs use their existing sources in resource-porter and borrow only the
header of a stock file.

```sh
tools/dev python3 srp-026g/shaders/lighting_inputs.py "$stock" "$donor" "$new_dir"
tools/check lighting-inputs
```

The stock and donor archives supply the two permutation registries. The default
list in `lighting-inputs.tsv` covers the inputs to `three-maps-021-lighting@29`
and `v021d-forward-fog@5`. Give the generators `--compiled-shaders "$new_dir"`
before their usual arguments. A missing file or even a one-byte difference from
the expected program stops the generator.

For those versions use the lighting profile in resource-porter at 5e45513,
without extra layers, and `srp-026g/scripts/v021d-weather/forward-fog-profiles.json`
with the historical fog stack. Its exact manifest is available through
`git show 02567449ff:release/patches.tsv`. Using the current patch stack would
feed the adapted shaders back to the generator. Compare the output folders
against the lighting adapter @29 and fog pack @5 with `diff -r`, including
`source-archives.json`, `left-native.json` and both `pack.json` files.

The lighting output at this point is an intermediate. Build the final pack with
`tools/dev python3 srp-026g/shaders/lighting_pack.py "$stock" "$adapter" "$out"`.
The same @29 adapter can also be generated by the recorded resource-porter commit
5e45513 using the archived programs. Both routes give the same files. In @30 this
single build replaces the original sequence of @29, `point-light-faces@1`,
`light-skip@1` and `post-blend@2`. For a new set of profiles, update the two
input digests together after comparing a source rebuild with the generator output.
Only the finished version goes in `release/content.tsv`.

The 5,510 shader reads across those builds reduce to 1,432 distinct DXBCs.
Of these 1,395 come from the stock 0.26g tree, 25 more from the donor overlay,
and 12 from the 15 scrolling keys in patch 14. Most of the extra paths in
that archive are aliases. The scrolling programs have their own source in
`patch-14/sm_4_0`. Client patch 28 supplies `scene_slomo` and two independent
velocities to them. They distort both frames of a sub-UV particle and scroll
emission and transparency separately.

When either input stack changes, run both generators with
`--record-shader-inputs FILE` on a fresh output and keep the two TSVs separate.
Pass them after `"$new_dir"` above to select programs by actual path and
digest. The exporter only writes matching builds and fails on a missing
digest. For the check, compare the planned set with the record of both runs
(`cut -f1 "$lighting_tsv" "$fog_tsv" | LC_ALL=C sort -u | sha256sum`) before
updating the source list and expected set. The digest covers complete DXBCs
and is independent of path aliases and read order.
