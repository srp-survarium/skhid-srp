# The 0.26g shaders: a map, and what could be better

What every shipped 0.26g shader family computes, where the frame draws it and what its source state is
(part 1), what reading the programs turned up that could cost less or look better (part 2; the exact
savings that are "small perf and nothing else", and the first round's ten to look at first, come before
both), and visual improvements that could be offered as options (part 3). Nothing here changes a shader. How the frame uses the passes is
[renderer-026g.md](renderer-026g.md); the sources, the compiler and the recovery harness are
[`shaders/README.md`](../../shaders/README.md); this note does not repeat them.

This survey records the state on 2026-12-19. Some proposals have since been implemented.
Check the current content manifest and the [reference build](../../shaders/README.md#reference-build)
before using the counts below to choose a change.

The survey used the following sources.

- the stock `resources.db` (0.26g, 14,745 blobs under `shaders/sm_4_0/`), read with `recover.py`'s
  `Db` and `Blob` (dbgrab): per blob the SHA-256 of its DXBC, its include records, and its RDEF (bound
  resources, used constants), OSGN and STAT chunks (instruction and texture-instruction counts, as fxc's
  "approximately N instruction slots"). Families whose blobs share a DXBC compile to the same program;
  a macro is **dead** in a family when every pair of its permutations that differ only in that macro has
  the same DXBC (the count after `;` is how many such groups there were);
- fxc's disassembly of single blobs (`recover.py listing`) for the programs quoted in part 2;
- `stock/sm_4_0/` (84 families recovered byte-identical) and `sm_4_0/` (the light accumulators rebuilt
  from their blobs, and Skhid's own programs);
- the measurements already in [performance-026g.md](performance-026g.md), renderer-026g.md sections 11
  and 13, and [high-end-rendering.md](high-end-rendering.md). Nothing was measured for this note.

Tags as in renderer-026g.md: PROVEN (read in the bytecode or the source given), LIKELY, GUESS.

## Small perf and nothing else

An exact finding is on this list only if all of these hold:
- it is shader-only, or a one-condition exe change;
- the picture stays bit-identical, by an argument that can be proven at the bytecode level;
- it reaches the live programs without splicing into a pack we have no source for;
- it touches few programs.

An entry that changes the last bits (a normalize removed, work moved from the pixel to the vertex or
the CPU) is not on it. Each entry says what to prove. (2026-12-19, second round.)

1. **#4277, the SSDO's half-resolution position pass that no program reads (A9).** It is still drawn
   with SSDO on. One condition in patch 240's existing hook (`ssao.decode_position` 0x17D92B): skip
   always. *Prove:* no live blob declares `t_frame_position_downsampled`, the stock and every pack's
   `ssdo.ps` and SSAO programs included (the reflection of each), so no program can read the target.
   **Done: PR #4313, merged into `release/next`.**
2. **#4309, the skinned vertex programs' bone table (N1).** `bone_weights.h`'s two tables become
   `static const`: an immediate constant buffer in place of a 160-entry indexable temp rebuilt for
   every skinned vertex.
   - *Prove:* the rebuilt listings differ from the shipped ones only in the table's declaration and
     its 8 reads, and the icb's 160 literals are bit-equal to the shipped `mov x0[i]` ones. Every other
     instruction must be the same opcode on the same operands in the same dependency order; if fxc
     reschedules, compare the outputs on a GPU.
   - *Reaches:* stock `vertex_base.vs` for the characters (types 3 to 5) and the skinned keys of five
     variant families. Type 6 (weapons) through `weapon-decal-uv@54`'s builder, rebuilt over the new
     blobs (source here).
   - **Draft PR #4315, awaiting the owner's word:** 48 programs, a 4-bone vertex from 329 to 162
     instructions. The tables are rebuilt at every level of detail, not
     only at LOD 0; and `vertex_base_offscreen_particle_lighting.vs` has 128 affected skinned programs
     (its source is now recovered, so the change reaches it).
3. **#4310, the bloom combine's three indexable copies (N2).** One program (the six-level one every
   draw uses): select the two levels by comparison instead of copying the array three times into
   indexable temps. *Prove:* the same `lower`, `upper`, `frac` and `lerp` instructions on the
   selected values, and every lens-dirt value checked on a GPU against the shipped blob.
   **Draft PR #4314:** the instruction count stayed 53 to 53. It is held for a GPU timing, and is
   off this list until one shows a gain.

4. **#4324, the skin scattering's 16-direction table (third round).** `subsurface_scattering.ps`
   declares `static float2 poisson_disk[16]` without `const` and reads it in a `[loop]`, so every pixel
   of the pass stores the table into an indexable temp first (16 entries, all 31 programs).
   `static const` makes it a constant buffer.
   - *Prove:* as #4309: the listings differ only in the table and its reads, and the 16 literals are
     bit-equal.
   - *Reaches:* the stock programs; no pack replaces the family.

Third round (2026-12-20, the families recovered since: the whole G-buffer pass, the particle lighting,
the forward families, decals, skin scattering): **one new entry qualifies, #4324 above.**
- The heaviest families' live programs are mostly generated by resource-porter: `forward_lighting.ps`
  840 of 900 are `v021d-forward-fog@5`'s; the particle lighting is `forward-effects@1`'s; the water's
  surfaces' shading-3 programs are `three-maps-021-lighting@29`'s.
- What reaches stock programs is near-exact, not bit-identical: #4319 (the parallax march beyond
  20 m: derivatives at the 20 m line), #4320 (the terrain's 0.00001 texture read: a byte can move).
- #4322's branch per cascade is exact, but the water surfaces' live programs are the lighting pack's.
- #4323 (the forward Fresnel term) is near-exact and mostly in the fog pack's programs.
- #4321 changes the picture.

Not on the list, and why:
- #4270 (the exposure per pixel): the live blend programs are `three-maps-021-lighting@29`'s, whose
  per-map tone curves are generated by resource-porter.
- #4275 (the normal's normalize): many programs, and the last bits change.
- #4276 (small per-pixel work): last bits, several families, the fog's live program is
  `v011e-radar-fog@20`'s.
- #4272 (the AO directions): the program is drawn on no live map.
- #4312 (the rain's dead term): exact only if fxc keeps the final `lerp`, rain frames only, not worth
  a pack on its own.

Done already and merged into `release/next`:
- #4271, the vignette branch: PR #4300, `post-blend@1`;
- #4273, the lights' reads where they add nothing: PR #4303, `light-skip@1`;
- #4278, the sky's AO taps in the SSDO and its filter: PR #4305, `ssao-filter@3`; the silhouette part
  was not done, because it flickers;
- #4274, identical programs sharing one object: PR #4304, an exe patch.

## The ten to look at first (the first round)

Ranked by what a reader would gain from looking: a wrong picture before a saving, a saving on a pass
every player draws every frame before one in a rare pass, shader-only before exe work. Not a
recommendation to do any of them; part 2 gives each with its evidence, and its first section the
rules that decide whether a change is admissible at all.

1. **C1, probes that should not touch diffuse write the albedo into it.** #4285. Already done:
   `london-probes@2` replaces those 16 programs on every map, and only London has such probes
   (second round).
2. **A9, the SSDO's half-resolution position pass has no reader any more.** #4277. Patch 240 still draws it
   whenever SSDO is on, but `ssao-filter@2`'s `ssdo.ps` reads the full-resolution depth; the same pass
   was measured at 0.05 ms of an 11.3 ms frame. A one-condition change of an existing hook.
3. **A1, the post blend computes the exposure per pixel.** #4270. Not small: the live blend is the lighting pack's. 16 of its 58 instruction slots (one of six
   texture reads) are the same for every pixel of the frame; the pass runs on every pixel every frame at
   every setting.
4. **A2, the vignette is computed on every pixel and thrown away.** #4271. Done: PR #4300. 11 more of those 58 slots, on every
   match map (their power is 0); a uniform branch, shader-only.
5. **B1, ambient occlusion is computed for the sky.** #4278. Done for the SSDO and its filter: PR #4305; the stock AO programs are not drawn. The two most expensive full-screen programs (769
   and 650 slots, 99 and 39 reads a pixel) run on sky pixels too; the sky's share is free work and its
   value leaks into silhouettes.
6. **A3, the AO directions are turned into view space per pixel.** #4272. Moot: not drawn since patch 240. 96 of the 769 slots of the AO quality
   2/3 program are the same for the whole frame.
7. **A4 + C2, the OLTA resolve runs every frame.** #3652. Two full-screen passes whose output equals their input
   wherever no OLTA glass is on the screen, and whose test reads stale alpha where nothing was drawn.
8. **A5, the local lights take their shadow taps where the light cannot reach.** #4273. Done: PR #4303. 4 or 16 compare reads
   on surfaces facing away from the light, where both outputs are 0; the lights are one of the two
   largest measured GPU costs (515 us of a 2.25 ms frame, renderer 11).
9. **A6, two thirds of the shader bytes are duplicates and include records.** #4274. Part done: PR #4304. 258 MiB stored for 33 MiB
   of distinct programs; matters for the download and, if the engine creates one shader object per
   name, for the 32-bit address space (not measured).
10. **B2, the exposure follows the arithmetic mean of luminance.** #4279. `gather_log_luminance` takes no log, so
    a few bright pixels set the exposure of the whole frame; a design choice to look at, not a fix.

Count: 9 entries of kind (a), 7 of kind (b), 3 of kind (c).

## 1. The map

### 1.1 Where the bytes are

```
                                   blobs     bytes
stored (records + DXBC)           14,745     270,727,540   (258.2 MiB)
  include records (264 B each)                187,454,364   (69 %)
  DXBC                                         83,273,176
distinct DXBC                      4,356      35,030,456   (29.5 % of the blobs, 42 % of the DXBC)
families with one program            214      (of 286; 72 have permutations)
```

Three families hold most of it: `offscreen_particle_lighting.ps` (4,320 blobs, 124.9 MB stored, 46 % of
all shader bytes; each blob carries 85 include records, 28.9 KB a blob for 6.4 KB of DXBC; 617
distinct programs), `gbuffer_pass.ps` (5,918 blobs, 66.6 MB stored, 1,062 distinct) and
`forward_lighting.ps` (900 blobs, 36.3 MB stored, 708 distinct). PROVEN (counts of the stock db).

### 1.2 The shared headers

Every program includes `common.h` (or part of its chain); the include records say who includes what
(the second column: families, the third: blobs). Recovered (in `stock/sm_4_0/`, proven by the families
that read them, README "Recovered") or named only by the records:

| Header | Families | What it defines | State |
|---|---:|---|---|
| `common.h` | 250 | includes the five below; the old `FXPS`/`FXVS` technique macros | recovered |
| `common_defines.h` | 272 | `UNROLL`, `BRANCH` (by `GLOBAL_USE_LOOP_UNROLLING`, `GLOBAL_USE_BRANCHING`: neither is in 0.26g's macro list, so both are empty), `LOOP`, `FLATTEN`; the vertex input type numbers 0..17; decal types | recovered |
| `common_iostructs.h` | 254 | the stage structs (`v2p_post_process`, `v2p_TL`, `v_static`, ...) | recovered |
| `common_samplers.h` | 274 | the shared samplers (`s_position`, `s_normal`, `s_accumulator`, `s_material1`, `s_linear`, `s_base`, `s_shmap`, ...) and G-buffer textures (`t_position`, `t_normal`, `t_diffuse`, ...) | recovered |
| `common_cbuffers.h` | 278 | `dynamic_transforms` (m_WVP, m_WV, m_W), `material_parameters`, `static_globals` (m_P, m_VP, m_V, m_V2W, screen_res, atmosphere 0..3, near_far_invn_invf, eye, sun, cascaded_shadow_map_pixel_size, scene_time) | recovered |
| `common_functions.h` | 278 | the 2.5 SSAO packing, `desaturate`, HDR packs, `get_random_value` (the hash of the stock sun-shadow turn, renderer 4.6), Beckmann (unused by 0.26g's lights), unpack helpers, `get_texcoord`, distortion pack | recovered |
| `gamma_correction.h` | 130 | the sRGB-like curve, 2.4 with no linear segment, and its `gamma_correction_factor` form | recovered |
| `gbuffer.h` | 116 | G-buffer read/write; 0.26g's path is linear depth in `t_position.x` and the Lambert azimuthal normal (renderer 3.5) | recovered |
| `debug.h` | 130 | `ABS_TO_REMOVE_WARNING` (abs unless `MASTER_GOLD`) | recovered |
| `luminance.h`, `dof_functions.h`, `light.h`, `atmospheric_scattering_common.h` | 17, 9, 23, 15 | luminance weights 0.2125/0.7154/0.0721 and 256² pixels; DOF blurriness; the light PS input; the fog's Cornette-Shanks phase | recovered (as far as their families read them) |
| `material.h`, `vertex_input.h`, `vsf_tangent_space_transform.h`, `*_vertex_input.h` (static, skeleton 1-4 bones, particle, beamtrail, decal, wires, grass, null, user, postprocess), `wind.h`, `bone_weights.h`, `psf_tc_modifiers.h` | 46-56 | the material pipeline: one vertex input per `CONFIG_VERTEX_INPUT_TYPE`, the material parameters struct | recovered (README, "The vertex inputs"; `bone_weights.h` and `wind.h` too) |
| `light_accumulator.h`, `light_ps_helper.h`, `colored_light.h`, `brdf.h`, `ssdo_common.h`, `positional_light.h`, `point_light.h`, `spot_light.h`, `spot_shadow.h`, `shadow_quality.h`, `directional_light.h`, `parallel_light.h`, `light_functions.h`, the five other light shapes | 3-24 | the deferred and forward light code (the BRDF of renderer 4.4) | recovered (README, "The lights, the ambient and the shadows") |
| `psf_normal.h`, `psf_*` (alpha test, emissive, fresnel, translucent, specular, parallax, detail, reflection), `common_material.h`, `common_samplers_material.h` | 1-18 | material pixel functions of the G-buffer and forward families | `psf_normal.h`, `psf_parallax.h`, `psf_parallax_terrain.h`, `psf_emissive.h`, `psf_tc_modifiers.h`, `common_material.h`, `common_samplers_material.h` recovered (README, "The G-buffer"); the forward ones not |
| `fog_common.h`, `shadow.h`, `distortion_common.h`, `filters.h`, `blur_common.h`, `sharpen_common.h`, `log_luv_color_space.h`, `offscreen_lighting_common.h`, `forward_probe_common.h`, `bake_decal_common.h`, `block_compression_common.h`, `fxaa.h`, `v2p_common.h`, `static_mesh_vertex_input_lpv.h`, `static_mesh_vertex_input_shadow_batched.h` | 1-11 | per subsystem | `fog_common.h`, `shadow.h`, `filters.h`, `fxaa.h`, `log_luv_color_space.h`, `v2p_common.h` and the two static-mesh layouts recovered; `blur_common.h` close; the distortion, sharpen, offscreen-lighting, forward-probe, bake and block-compression headers not |

### 1.3 The permutations

A permutation's name has one slot per macro of the engine's 67 (`recover.py registry`): five option
globals, then 62 configuration macros; a slot holds the macro's value when `shaders/masks` lists the
macro for the family, `_` otherwise (README, "The harness"). The db holds the names the engine compiled,
not the product of the macros' ranges: `gbuffer_pass.ps` has 5,918 names. A frame selects by:

- **the globals**, from the graphics options (`options` macro writer 0x3CD320): `GLOBAL_SHADING_QUALITY`
  and `GLOBAL_LIGHTING_QUALITY` are 0 or 3 (the writer turns 1..3 into 3), `GLOBAL_PARTICLE_QUALITY` 0
  or 2, `GLOBAL_SHADOWMAP_QUALITY` and `GLOBAL_POST_PROCESS_QUALITY` 0..3. One set is in use at a time,
  so a global multiplies the stored blobs, not what one session loads;
- **the configuration macros**, per material, light or effect: textures present (`TDIFFUSE`, `TNORMAL`,
  `TFRESNEL`, `TROUGHNESS`, ...), the vertex input type (0..14), alpha test, LOD index, wind, instancing,
  and the macros the stages reuse with their own meaning (`TNORMAL` = SSDO in the light shaders,
  `TDIFFUSE` = the sun in the composition, renderer 4.4, 6.1).

**Macros that change nothing.** PROVEN (DXBC equal in every group of the count given):

| Family | Dead macros (values; groups compared) |
|---|---|
| `gbuffer_pass.ps` | `LOD_INDEX` (0,1,2; 342), `WIND_MOTION` (0..3; 702), `USE_DISPLACEMENT` (0,1; 12): the shader LOD does not change the G-buffer program, wind and displacement are the vertex program's |
| `composition.ps` | `GLOBAL_SHADOWMAP_QUALITY` (0..3; 16): 64 blobs, 12 programs |
| `gbuffer_emissive_pass.ps`, `z_only.ps` | `WIND_MOTION` (41, 23) |
| `depth_accumulate.ps` | `USE_INSTANCING` (72), `WIND_MOTION` (46) |
| `depth_accumulate_batched.ps` | `ALPHA_TEST` (32), `USE_INSTANCING` (1), `WIND_MOTION` (23): 73 blobs, 9 programs |
| `gbuffer_nomaterial_pass.ps`, `editor_accumulate_overdraw.ps`, `vertex_base_shadow_batched.vs` | `USE_INSTANCING` (15, 15, 2); the overdraw view also `LOD_INDEX` (30) |
| `fill_reflective_shadow_map.ps` | `TDIFFUSE` (15) |
| `atmosphere_clouds.ps` | `SEQUENCE` (4) |
| `probe_brdf.ps` | `GLOBAL_LIGHTING_QUALITY` (1) |
| `instance_test.ps`, `instance_test2.ps` | `SHADOWED_LIGHT` (1 each) |

Values that compile the same (the other values differ, or were never compiled together):

| Family | Same program for |
|---|---|
| `point_light_accumulator.ps`, `spot_light_accumulator.ps`, `plane_spot_light_accumulator.ps`, `obb_light_accumulator.ps` | `GLOBAL_SHADOWMAP_QUALITY` 0 = 1 and 2 = 3 (4 or 16 taps; unshadowed: all four the same): 16 blobs, 6 programs |
| `complex_post_process_blend.ps` | `GLOBAL_POST_PROCESS_QUALITY` 0 = 1, and 2 = 3 without bokeh; the bokeh macros only at 3: 12 blobs, 4 programs |
| `motion_blur.ps` | `GLOBAL_POST_PROCESS_QUALITY` 0 = 1 = 2 (renderer 10.2) |
| `vertex_base_offscreen_particle_lighting.vs` | `GLOBAL_SHADOWMAP_QUALITY` 1 = 2 |
| `forward_base.ps` | `EMISSIVE` 0 = 1 |
| `vertex_base.vs`, `vertex_base_shadow.vs` | `WIND_MOTION` 0 = 3 (and 2 = 3 in the batched shadow VS) |
| most material families | `VERTEX_INPUT_TYPE` 3 = 4 = 5 = 6 (the four particle inputs) |

### 1.4 The families, by stage

Columns: blobs (`Perms`), distinct programs, instruction slots and texture reads (range over the
distinct programs, from STAT), the source state (`stock`: recovered byte-identical in `stock/sm_4_0/`;
`rebuilt`: `sm_4_0/` compiles to the shipped instructions; `ours`: Skhid's own program in `sm_4_0/`
replacing it; `-`: none, bytecode only), and what it is. The renderer-026g.md section is given where one
reads it. What the frame does not draw (editor, bakes, LPV) is listed for completeness. Rows with several
families share one line.

The source column records the 2026-12-19 survey. At that point 14,505 permutations
matched from source. Files marked `close` now sit in `stock/sm_4_0/` too. See
[the reference build](../../shaders/README.md#reference-build) for current totals and
[the recovery notes](../../shaders/recovery-notes.md) for per-family details.

**The live program is often not the stock one.** The "Live" column names the packs of
`release/content.tsv` (branch `release/next`, 2026-12-19) that replace blobs of the family, and how many;
`stock` means no pack replaces any. A replaced blob is what players draw, on every map, with or without
a guard inside it:
- `three-maps-021-lighting@29` (made by resource-porter, no source here) carries the stock body behind
  its guards for the maps it does not light;
- `light-skip@1`, `post-blend@1`, `point-light-faces@1` are spliced over it.

Exe patches choose other families on top:
- patch 240 keeps `ssao_hemisphere_optimized.ps` for SSAO and selects 0.11e's program on its
  marked scenes. Baked AO and Baked DO use patch 446's resolve. When running a screen search at
  those higher settings, only a negative or NaN radius selects `ssao_hemisphere_stable_radius.ps`
  over `ssao_contact_hq` on a 0.26g scene.
- patch 178 draws `composition_v044a.ps` on the ported Londons;
- patch 130 draws the `_v021d` vertex and wet-surface programs on the ported 0.21 maps;
- patch 350 draws the `_v011w` families on the 0.11 weathers.

Before a change to a family, find its live program here and in those patches.

#### Geometry and materials (slots 1, 15, depth passes)

| Families | Perms | Distinct | Instr | Reads | Source | Live (packs replacing blobs) | What |
|---|---:|---:|---:|---:|---|---|---|
| `debug_modify_gbuffer.ps`, `debug_modify_gbuffer.vs` | 2 | 2 | 2-3 | 0 | stock | stock | debug: a constant colour over the G-buffer |
| `depth_accumulate.ps`, `depth_accumulate_batched.ps`, `z_only.ps` | 310 | 60 | 2-6 | 0-1 | stock | depth_accumulate.ps v021d-vertex-alpha@1 (78) | depth-only draws: shadow-map casters (alpha-tested ones read t_base), and the depth prepass (technique 9) |
| `fill_view_space_depth.ps`, `geometry_depth_pass.ps` | 15 | 12 | 2-7 | 0 | stock | stock | linear view depth of a mesh (geometry_depth_pass) / a constant (fill_view_space_depth); users not read |
| `gbuffer_emissive_pass.ps` | 142 | 63 | 2-17 | 0-2 | stock | stock | emission, added ONE/ONE onto generic0 by the forward stage (technique 6); flicker; renderer 3.3, 6.2 |
| `gbuffer_nomaterial_pass.ps` | 30 | 11 | 4 | 0 | stock | stock | G-buffer of a surface with no material: constant outputs, albedo.a 0.5 (renderer 9.3) |
| `gbuffer_pass.ps` | 5918 | 1062 | 12-434 | 0-55 | stock | v021d-vertex-blend@4 (500) v021d-vertex-alpha@1 (1364) v021d-vertex-blend-parallax@1 (20) weapon-decal-uv@54 (184) | G-buffer of every opaque material: normal, albedo (sRGB-like encode), surface parameters (Fresnel, smoothness, translucency, specular scale); OLTA stipple; renderer 3.2, 3.5, 9.3 |
| `motion_vectors_accumulation.ps` | 51 | 23 | 2-23 | 0-1 | stock | stock | object motion vectors of moved and skinned surfaces into $user$object_motion_vectors; renderer 10.1 |
| `terrain_gbuffer_pass.ps` | 60 | 34 | 52-339 | 7-19 | stock | stock | terrain G-buffer: four layers by a mask, two detail textures, smoothness and specular scale from the colour; renderer 3.4 |
| `vertex_base.vs` | 153 | 29 | 10-329 | 0 | stock | weapon-decal-uv@54 (7) | the vertex program of every mesh kind (static, skinned 1-4 bones, particles, decals, grass, SpeedTree, wires; wind, instancing, displacement); renderer 2.2 |
| `vertex_base_bake_decal_occlusion.vs`, `vertex_base_lpv.vs`, `vertex_base_offscreen_particle_lighting.vs`, `vertex_base_unwrap.vs`, `vertex_base_z_shifted.vs` | 540 | 94 | 10-332 | 0-5 | stock | vertex_base_offscreen_particle_lighting.vs three-maps-021-lighting@29 (64); vertex_base_unwrap.vs weapon-decal-uv@54 (1) | vertex_base variants: depth pushed back (z_shifted), drawn in UV space (unwrap, for bakes), LPV injection, bake occlusion, particle lighting |
| `vertex_base_shadow.vs`, `vertex_base_shadow_batched.vs` | 122 | 38 | 10-329 | 0 | stock | stock | vertex_base for the shadow maps (and their batched variant) |

#### Decals (slot 2)

| Families | Perms | Distinct | Instr | Reads | Source | Live (packs replacing blobs) | What |
|---|---:|---:|---:|---:|---|---|---|
| `decal_base.ps` | 135 | 99 | 91-118 | 3-6 | stock | stock | mesh decals into the three G-buffer targets (slot 2): base, normal map and mask, Fresnel, smoothness, specular mask, angle fade; renderer 9.1 |
| `deferred_decal.ps`, `deferred_decal.vs` | 9 | 9 | 7-104 | 0-6 | stock | stock | box (deferred) decals: the G-buffer position through world_to_decal, then as decal_base; renderer 9.1 |

#### Bakes made on the GPU (items, textures)

| Families | Perms | Distinct | Instr | Reads | Source | Live (packs replacing blobs) | What |
|---|---:|---:|---:|---:|---|---|---|
| `bake_decal_accumulate.ps`, `bake_decal_border_padding.ps`, `bake_decal_border_padding.vs`, `bake_decal_composition.ps`, `bake_decal_occlusion.ps` | 172 | 141 | 2-124 | 0-15 | stock | bake_decal_composition.ps weapon-decal-uv@54 (8) | camouflage and decal bake of item textures (baked-textures.md): accumulate decals, compose camouflage, occlusion, pad borders |
| `block_compression.vs`, `block_compression_bc1.ps`, `block_compression_bc3.ps`, `block_compression_bc3nm.ps`, `block_compression_box_filter.ps`, `block_compression_kaiser_filter.ps` | 6 | 6 | 2-764 | 0-17 | stock | stock | block compression of baked textures on the GPU (BC1, BC3, BC3 normal map), and its two prefilters (box, Kaiser; both a plain copy) |
| `fill_vertex_color.ps` | 3 | 2 | 7-9 | 0-1 | stock | stock | vertex colour fill (a constant or t_base) |

#### Shadows (slots 0, 9)

| Families | Perms | Distinct | Instr | Reads | Source | Live (packs replacing blobs) | What |
|---|---:|---:|---:|---:|---|---|---|
| `accum_mask.vs`, `accum_sun_mask.ps`, `light.vs` | 3 | 3 | 2-12 | 0 | stock | stock | light-volume stencil masks (accum_mask, light.vs: volume transforms; accum_sun_mask writes 1) |
| `copy_shadow_map.ps` | 1 | 1 | 6 | 1 | stock | stock | scroll of a cached cascade: writes SV_Depth from the cache moved by cascade_offset (4.5) |
| `shadow_mask.ps`, `shadow_mask.vs` | 2 | 2 | 2-10 | 0 | stock | stock | stencil-only cuboid of a cascade (slot 9); the PS writes 0 |
| `sun_shadow.ps` | 32 | 26 | 64-201 | 4-35 | stock, ours | sun-shadow@1 (32) | the sun's cascade on the screen, one program a cascade (4.6); Skhid's pack sun-shadow replaces it |

#### Ambient occlusion (slot 5)

| Families | Perms | Distinct | Instr | Reads | Source | Live (packs replacing blobs) | What |
|---|---:|---:|---:|---:|---|---|---|
| `apply_ssao_and_hba.ps` | 2 | 2 | 4-19 | 1-2 | stock | stock | multiplies accum_diffuse by SSAO, and by the height-based ambient (5.5) |
| `decode_position.ps`, `ssao_downsample_depth.ps`, `ssao_downsample_depth_and_normals.ps` | 3 | 3 | 8-37 | 1-2 | stock | stock | half-resolution depth (and normals) for SSAO / SSDO; decode_position: linear depth to rt 1 position |
| `fill_sky_ao_map.ps`, `filter_fog_ambient_occlusion.ps`, `sky_ambient_occlusion.ps` | 3 | 3 | 18-70 | 2-3 | close; stock | stock | sky occlusion from a top-down depth map (created, not drawn by the 0.26g stage, renderer 5) |
| `ssao_filter4x4.ps`, `ssao_filter_upsample.ps`, `ssao_filter_upsample_temporal.ps`, `temporal_mask.ps` | 7 | 7 | 2-110 | 1-16 | stock; stock, ours | ssao_filter_upsample.ps ssao-filter@3 (2) | SSAO/SSDO filters: 3x3 depth-weighted upsample, temporal upsample with history, 4x4 box, history validity mask |
| `ssao_hemisphere_optimized.ps` | 1 | 1 | 397 | 35 | stock | three-maps-021-lighting@29 (1) | SSAO at AO quality 1: 32 screen-space taps, ratio test (renderer 5.6) |
| `ssao_hemisphere_stable_radius.ps` | 1 | 1 | 769 | 99 | close | stock | SSAO at AO quality 2, 3: 32 world-fixed directions x 3 distances = 96 taps (renderer 5.6) |
| `ssdo.ps` | 1 | 1 | 650 | 39 | stock, ours | ssao-filter@3 (1) | screen-space directional occlusion (AO quality 3 + r_ssdo): 32 taps, direction + occlusion; replaced by ssao-filter@2 |

#### Ambient light (slot 6)

| Families | Perms | Distinct | Instr | Reads | Source | Live (packs replacing blobs) | What |
|---|---:|---:|---:|---:|---|---|---|
| `ambient_light.ps` | 24 | 15 | 18-65 | 1-2 | stock | three-maps-021-lighting@29 (8) | ambient lights into accum_ambient_lights (lerp) or accum_diffuse (add): sphere, box, dot_normal, smart attenuation (5.4) |
| `ambient_light.vs`, `ambient_volume.vs`, `sky_ambient_occlusion.vs`, `skylight.vs` | 4 | 4 | 9-32 | 0 | stock | stock | light-volume vertex programs of the ambient passes (m_WVP, screen texcoord) |
| `ambient_volume.ps` | 1 | 1 | 2 | 0 | stock | stock | ambient volume: a constant multiplier inside a box (5.2) |
| `apply_ambient_lights.ps` | 1 | 1 | 8 | 2 | stock | stock | applies accum_ambient_lights to accum_diffuse / accum_specular (multiply blend, 5.4) |
| `environment_probe_index.ps`, `environment_probe_preview.ps`, `environment_probe_preview.vs`, `environment_probe_preview_diffuse.ps`, `environment_probe_preview_null.ps` | 5 | 5 | 2-29 | 0-2 | stock | stock | probe index / preview programs (editor) |
| `environment_probe_lighting.ps` | 32 | 24 | 73-144 | 7-13 | stock, ours | london-probes@2 (20) | environment probes: sphere or box falloff, RGBM diffuse cube, specular cube by roughness, env BRDF, blend between two probe sets (5.3) |
| `fill_environment_probe_face_cone.ps`, `fill_environment_probe_face_diffuse.ps`, `fill_environment_probe_face_mirror.ps` | 3 | 3 | 10-89 | 1 | close; stock | stock | probe cube filtering: GGX-cone prefilter by roughness, diffuse convolution, mirror copy (run when probes are made) |
| `fill_reflective_shadow_map.ps`, `fill_reflective_shadow_map_backed.ps`, `fill_reflective_shadow_map_position.ps` | 46 | 23 | 3-12 | 0 | stock | stock | reflective shadow maps for LPV (slot 8 is null: not drawn in 0.26g) |
| `probe_brdf.ps`, `probe_brdf.vs` | 3 | 2 | 3-36 | 0-3 | stock | stock | environment BRDF lookup table (engine/env_brdf) made on the GPU |
| `skylight.ps` | 1 | 1 | 3 | 0 | stock | stock | flat skylight value over accum_diffuse, normally off (5.1) |

#### Local lights (slot 7)

| Families | Perms | Distinct | Instr | Reads | Source | Live (packs replacing blobs) | What |
|---|---:|---:|---:|---:|---|---|---|
| `capsule_light_accumulator.ps`, `obb_light_accumulator.ps`, `plane_spot_light_accumulator.ps` | 17 | 7 | 106-190 | 3-19 | stock | obb_light_accumulator.ps light-skip@1 (4); plane_spot_light_accumulator.ps light-skip@1 (4) | other local light shapes: plane spot, oriented box, capsule (users in the 0.26g maps not counted) |
| `instance_test.ps`, `instance_test.vs`, `instance_test2.ps`, `instance_test2.vs` | 6 | 4 | 4-98 | 0-3 | stock | stock | instanced light test programs |
| `point_light_accumulator.ps` | 16 | 6 | 93-181 | 3-20 | stock, ours | three-maps-021-lighting@29 (16) point-light-faces@1 (8) light-skip@1 (12) | point light into accum_diffuse / specular: GGX, Schlick, Smith; 4 or 16 compare taps; SSDO (4.4); Skhid source sm_4_0/ |
| `spot_light_accumulator.ps` | 16 | 6 | 108-198 | 3-20 | stock, ours | three-maps-021-lighting@29 (16) light-skip@1 (12) | spot light, as the point light with the cone (4.4); Skhid source sm_4_0/ |

#### Composition (slot 11)

| Families | Perms | Distinct | Instr | Reads | Source | Live (packs replacing blobs) | What |
|---|---:|---:|---:|---:|---|---|---|
| `composition.ps` | 64 | 12 | 72-197 | 10-12 | stock | three-maps-021-lighting@29 (4) | composition: albedo x (ambient + local + sun diffuse) + specular scale x specular; the sun lit here (shadow, translucency, SSDO, rain shadow); 6.1 |
| `downsample_irradiance_texture.ps`, `fix_irradiance_texture.ps` | 2 | 2 | 3-31 | 1-2 | stock | stock | skin irradiance texture: fill holes, downsample, blur |
| `subsurface_scattering.ps` | 34 | 31 | 210-231 | 21-23 | stock | stock | screen-space subsurface scattering of skin (organic materials), reads lighting, thickness and mask |

#### Sky and atmosphere (slots 10, 12, 13, 21)

| Families | Perms | Distinct | Instr | Reads | Source | Live (packs replacing blobs) | What |
|---|---:|---:|---:|---:|---|---|---|
| `atmosphere.ps`, `atmosphere.vs`, `atmosphere_clouds.ps`, `atmosphere_clouds.vs`, `atmosphere_clouds_lighting.ps`, `atmosphere_sun_moon.ps`, `atmosphere_sun_moon.vs` | 15 | 10 | 7-107 | 0-6 | stock | atmosphere.ps three-maps-021-lighting@29 (1); atmosphere_clouds.ps three-maps-021-lighting@29 (8); atmosphere_clouds_lighting.ps three-maps-021-lighting@29 (2) | the dome from the tables (8); clouds and their lighting; sun and moon sprites |
| `atmospheric_scattering_on_geometry_add.ps`, `atmospheric_scattering_on_geometry_mul.ps`, `atmospheric_scattering_on_geometry_temporary.ps` | 3 | 3 | 7-67 | 1-3 | stock | atmospheric_scattering_on_geometry_add.ps v011e-radar-fog@20 (1); atmospheric_scattering_on_geometry_temporary.ps three-maps-021-lighting@29 (1) | geometry fog, slot 12: the multiply and additive passes and the lerp pass the stage draws (6.2) |
| `forward_sky.ps`, `forward_sky.vs`, `sky_sphere.ps`, `sky_sphere.vs` | 32 | 29 | 3-329 | 0-3 | stock | stock | sky sphere (writes 0 in 0.26g) and the forward sky multiply (8) |
| `god_rays.ps`, `god_rays_apply.ps`, `god_rays_mask.ps` | 6 | 6 | 4-72 | 1-4 | stock | god_rays.ps three-maps-021-lighting@29 (4) | god rays: sky mask near the sun, radial rays at half resolution, apply (8) |
| `make_mie_rayleigh_texture.ps` | 1 | 1 | 101 | 0 | stock | three-maps-021-lighting@29 (1) | Mie and Rayleigh tables (256x128, two targets), made when the scene or sun changes (8) |
| `volume_fog.ps`, `volume_fog.vs` | 2 | 2 | 17-79 | 0-4 | stock | stock | local fog volumes, exponential, lerp toward the fog colour (slot 21) |

#### Reflections, water, rain (slots 4, 14, 17)

| Families | Perms | Distinct | Instr | Reads | Source | Live (packs replacing blobs) | What |
|---|---:|---:|---:|---:|---|---|---|
| `forward_water.ps`, `forward_water_local_reflections.ps` | 150 | 84 | 89-395 | 2-32 | stock | forward_water.ps three-maps-021-lighting@29 (8) | water: shadowed by the cascades, foam, puddle rings, local reflections, probe, refraction of the copied frame (7) |
| `rain.ps`, `rain.vs`, `rain_sprite_drops.ps`, `rain_sprite_drops.vs`, `wet_surface.ps`, `wet_surface_copy.ps`, `wet_surface_write_normal.ps` | 7 | 7 | 3-173 | 0-12 | close; stock | stock | rain: wet surfaces before lighting (slot 4), sprite drops (slot 17); rain.ps is technique 0, never applied (9.2) |
| `reflection_mask.ps`, `ssr_apply.ps`, `ssr_compose_result.ps`, `ssr_mask.ps`, `ssr_mask_env_probes_apply.ps`, `ssr_mirror_reflection.ps`, `ssr_stencil_mask.ps` | 7 | 7 | 4-121 | 1-7 | stock | stock | screen-space reflections for water: mask, mirror march, stencil mask, apply with the env BRDF, compose with local lights specular |

#### Forward, particles, distortion, OLTA (slots 3, 15, 18-20)

| Families | Perms | Distinct | Instr | Reads | Source | Live (packs replacing blobs) | What |
|---|---:|---:|---:|---:|---|---|---|
| `apply_distortion.ps`, `apply_distortion_copy_result.ps`, `distortion_base.ps`, `distortion_panner.ps` | 92 | 73 | 2-48 | 0-3 | stock | stock | distortion accumulation (slot 3) and its apply onto generic0 (slot 19); apply technique 1 copies generic1 back |
| `forward_base.ps`, `forward_base_fire_subuv.ps`, `forward_base_subuv.ps` | 570 | 423 | 4-125 | 1-7 | stock | forward_base.ps v021d-forward-fog@5 (854) | unlit forward materials: base, emissive, transparency, UV distortion, soft edges, fog; fire and sub-UV particles |
| `forward_fake_translucency.ps`, `forward_sphere_projection.ps`, `forward_view_angle_dependent.ps`, `forward_volume_cone_base.ps`, `forward_volume_sphere_base.ps` | 82 | 67 | 3-61 | 0-3 | stock | stock | special forward effects: fake translucency, sphere projection, view-angle-dependent glow, light-cone and sphere volumes |
| `forward_lighting.ps` | 900 | 708 | 254-495 | 5-22 | stock | v021d-forward-fog@5 (840) | forward lighting of transparent and special materials: sun with the cascades, local light kinds, probes, fog; 900 permutations |
| `forward_probe_lighting.ps` | 225 | 180 | 148-203 | 4-9 | stock | v021d-forward-fog@5 (210) | forward probe-lit materials (and particles lit by probes) |
| `grass_trample.ps`, `particle_selected.ps`, `tracer.ps` | 3 | 3 | 2-3 | 0-1 | stock | stock | bullet tracer debug colour; grass trample stamp; particle selection colour |
| `offscreen_particle_lighting.ps` | 4320 | 617 | 2-892 | 0-70 | stock 4086/4320 | stock | particle lighting into rt 57 (lights, cascades, probes; up to 892 instructions), then resolved onto the frame |
| `olta_blend.ps` | 2 | 2 | 22-69 | 4-22 | stock | stock | one-layer transparency resolve, every frame (9.3) |
| `resolve_particles.ps`, `resolve_particles3.ps`, `resolve_particles_4x_to_2x.ps`, `resolve_particles_copy.ps`, `resolve_particles_mask.ps`, `resolve_particles_mask2.ps` | 6 | 6 | 3-80 | 1-9 | close; stock | stock | resolves of the off-screen particle lighting (masks, 4x to 2x, copy) |

#### Post-process (slot 23)

| Families | Perms | Distinct | Instr | Reads | Source | Live (packs replacing blobs) | What |
|---|---:|---:|---:|---:|---|---|---|
| `aberration.ps`, `post_process_post_sharpen.ps`, `post_process_pre_sharpen.ps` | 10 | 10 | 4-47 | 1-9 | stock; stock, ours | aberration.ps overdose-view@1 (4) | sharpen and the gamma encode (post), pre-sharpen; aberration + grain; Skhid replaces aberration (overdose-view) |
| `blend.ps`, `copy.ps`, `copy_depth_rt.ps`, `copy_image.ps`, `copy_image_simple.ps`, `mask_far_plane.ps`, `pick_lighting_luminace.ps`, `post_process_downsample_frame.ps`, `post_process_downsample_frame_blur.ps`, `present.ps`, `present_2rt.ps` | 11 | 11 | 2-52 | 0-25 | stock; stock, ours | present.ps render-scale@3 (1) | copies: the gamma-encoding screen copy (two draws a frame), plain copies, present, frame downsamples |
| `bloom_combine.ps`, `blur_horizontally.ps`, `blur_vertically.ps`, `channel_blur.ps`, `channel_blur_desaturate.ps`, `downsample.ps`, `downsample_no_filtration.ps`, `gather_bloom.ps`, `lens_flares.ps` | 40 | 40 | 2-53 | 1-7 | stock | stock | bloom: bright-pass gather (4 taps), downsample, separable blurs (16 kernels, 8 depth-aware), channel blur, combine (6 levels + lens dirt), lens flares |
| `color_grading_lut_blending.gs`, `color_grading_lut_blending.ps`, `color_grading_lut_blending.vs` | 3 | 3 | 3-13 | 0-1 | stock | stock | 3D colour-grading LUT blend (geometry shader to the LUT slices) |
| `complex_post_process_blend.ps` | 12 | 4 | 47-106 | 5-7 | stock | three-maps-021-lighting@29 (10) post-blend@1 (6) | the post blend: bloom, god rays, exposure, tone curve, blue shift, LUT, vignette; bokeh DOF variants (10) |
| `eye_adaptation.ps`, `eye_adaptation_copy.ps` | 2 | 2 | 2-7 | 1-2 | stock | eye_adaptation.ps three-maps-021-lighting@29 (1) | eye adaptation: lerp of the 1x1 luminance toward this frame by adaptation_factor; and its copy |
| `gather_exp_luminance.ps`, `gather_log_luminance.ps`, `gather_luminance.ps`, `gather_luminance_count.ps`, `gather_luminance_histogram.ps`, `gather_luminance_histogram_downsample_scene_color.ps`, `gather_luminance_in_range.ps` | 7 | 7 | 3-33 | 1-16 | stock | gather_exp_luminance.ps three-maps-021-lighting@29 (1); gather_log_luminance.ps three-maps-021-lighting@29 (1); gather_luminance.ps three-maps-021-lighting@29 (1) | luminance: per-pixel L + 0.001, 2x2 reductions (sum, min, max), count / range variants, histogram helpers (10) |
| `mlaa_blending_weight_calculation.ps`, `mlaa_color_edge_detection.ps`, `mlaa_neighborhood_blending.ps`, `post_process_fxaa.ps`, `post_process_sraa.ps`, `temporal_antialiasing.ps` | 6 | 6 | 18-363 | 5-32 | stock; stock, ours | temporal_antialiasing.ps temporal-aa@21 (1) | anti-aliasing: FXAA, MLAA (edges, weights, blend), SRAA, the stock TAA (Skhid replaces it: pack temporal-aa) |
| `motion_blur.ps`, `motion_blur_apply.ps`, `radial_motion_blur.ps`, `radial_motion_blur_apply.ps` | 7 | 5 | 2-134 | 1-20 | stock | stock | motion blur (1 to 3 passes) and its apply; radial blur and its apply (10.2) |
| `post_process0.vs` | 1 | 1 | 9 | 0 | stock | stock | post-process vertex program with an eye ray (users not read) |

#### Hi-Z occlusion (visibility)

| Families | Perms | Distinct | Instr | Reads | Source | Live (packs replacing blobs) | What |
|---|---:|---:|---:|---:|---|---|---|
| `hiz_copy_scene_depth.ps`, `hiz_copy_to_lockable_rt.ps`, `hiz_debug_color.ps`, `hiz_depth.ps`, `hiz_depth.vs`, `hiz_downsample_depth.ps`, `hiz_fill_culling_results_buffer.ps`, `hiz_fill_culling_results_buffer.vs`, `hiz_merge_mip.ps` | 9 | 9 | 2-173 | 0-12 | stock; stock, ours | hiz_copy_scene_depth.ps hiz-travel@3 (1); hiz_downsample_depth.ps hiz-travel@3 (1); hiz_fill_culling_results_buffer.ps hiz-travel@3 (1) | hi-Z occlusion: scene depth copy, mip chain (max), mesh depth, culling results; Skhid replaces three (patch 392) |

#### UI, editor and debug

| Families | Perms | Distinct | Instr | Reads | Source | Live (packs replacing blobs) | What |
|---|---:|---:|---:|---:|---|---|---|
| `color.ps`, `color.vs`, `color_cover.ps`, `color_cover.vs`, `color_doted.ps`, `color_fixed.ps`, `color_top.vs`, `color_wireframe.ps`, `dumb.ps`, `dumb.vs`, `editor_accumulate_overdraw.ps`, `editor_apply_wireframe.ps`, `editor_geometry_complexity.ps`, `editor_selection.ps`, `editor_shader_complexity.ps`, `editor_show_cascaded_shadow_map_depth.ps`, `editor_show_cascaded_shadow_map_depth.vs`, `editor_show_lpv_geometry.ps`, `editor_show_overdraw.ps`, `editor_show_shadow_geometry.ps`, `editor_texture_density.ps`, `editor_texture_mip_level.ps`, `editor_vertex_alpha.ps`, `editor_wireframe_accumulation.ps`, `ghost.ps`, `sa_quad.vs`, `sky_sphere_preview.ps`, `stub_notransform_2pos.vs`, `stub_notransform_t.vs`, `system_line.ps`, `system_line.vs`, `system_line_top.vs`, `test.vs`, `view_mode.ps` | 171 | 104 | 2-195 | 0-16 | stock | stock | debug and editor drawing: lines, colours, overdraw, complexity, wireframe, view modes, probe and cascade views |
| `ui.ps`, `ui_fill.ps`, `ui_font.ps` | 3 | 3 | 2-4 | 0-1 | stock | stock | Scaleform and the engine UI: textured, fill, font |

Pass-through vertex shaders (41, 3 instructions each: position and one UV unchanged): `aberration.vs`, `apply_ambient_lights.vs`, `apply_distortion.vs`, `apply_ssao.vs`, `atmospheric_scattering_on_geometry.vs`, `blur.vs`, `blur_irradiance_texture.vs`, `composition.vs`, `copy_image.vs`, `copy_shadow_map.vs`, `downsample.vs`, `eye_adaptation.vs`, `fill_environment_probe_face.vs`, `fill_sky_ao_map.vs`, `fill_vertex_color.vs`, `filter_fog_ambient_occlusion.vs`, `gather_bloom.vs`, `gather_luminance.vs`, `gather_luminance2.vs`, `god_rays.vs`, `grass_trample.vs`, `hiz_copy_scene_depth.vs`, `hiz_downsample_depth.vs`, `hiz_merge_mip.vs`, `lens_flares.vs`, `make_mie_rayleigh_texture.vs`, `mask_far_plane.vs`, `motion_blur.vs`, `olta.vs`, `pick_lighting_luminace.vs`, `post_process_downsample_frame.vs`, `post_process_fxaa.vs`, `post_process_mlaa.vs`, `post_process_sharpen.vs`, `post_process_sraa.vs`, `reflection_mask.vs`, `ssao_downsample_depth_and_normals.vs`, `ssr.vs`, `sun_shadow.vs`, `temporal_antialiasing.vs`, `wet_surface.vs`.

Packs that add keys rather than replace them change the live program too: `forward-effects@1` (with exe patch 169) gives `forward_base.ps` (1,110), `offscreen_particle_lighting.ps` (17,280) and `vertex_base_z_shifted.vs` (15) wider keys, so their live programs are its blobs: players' programs under the wider keys, and 0.44a5's or 0.32a4's bytecode for some keys; `london-v042@7` adds 0.44a5's for the ported Londons.

## 2. What could be better

### 2.1 What makes a change admissible here

A reader should judge every entry below against these, as the project does:

1. **What is drawn is what is hit.** Nothing may move bodies or the gun on the screen relative to the
   simulation (no reprojection of characters, no shift of the first person).
2. **No new shimmer.** The image must not start to change between frames while the player moves; a
   change of *when* something refreshes (every other frame, temporal reuse, a cache) needs the owner's
   look in motion before it counts.
3. **Address space.** The game is a 32-bit process near its limit; anything that keeps more in the
   process (blobs, shader objects, CPU copies) counts against it.
4. **D3D11 and DXVK the same.** A change must behave the same on both renderers.
5. **The weakest players first.** A saving on Low and Medium settings, at 1280x720 on an old GPU, weighs
   more than one at Ultra.

Kinds: **(a)** exact: the same picture (to float rounding), less work; **(b)** changes the picture;
**(c)** a bug. Cost: only what the notes measured; everything else is "not measured". A change of a
shader ships as a content pack of blobs (README); a change of what the engine binds, uploads or draws is
an exe patch.

### 2.2 (a) Exact changes

**A1. The post blend's exposure is per pixel.** (#4270) Live program: `three-maps-021-lighting@29`'s 10 blend programs (and `post-blend@1` over 6), on every map; not a stock edit. `complex_post_process_blend.ps`, every permutation
(listing of `__3____________________00___...`, instructions 7 to 22): `sample t_frame_luminance at
(0.5, 0.5)`, then `max`, `add`, `log`, `mad`, `mul`, `div`, `add`, `div` (the key `1.03 - 0.1 / (2 +
log10(L + 1))` over L), `max`, `log`, `mul`, `exp` (`pow(key / L, 0.2)`), and `min`, `mad`, `div` (the
curve's `4.5 / (10 min(Lb, 2) + 1)`): 16 of 58 slots, two scalars the same for every pixel. **Why:** the
pass runs at full resolution on every frame (renderer 10, step 5), at every post-process quality. **The
change:** `eye_adaptation.ps` (1x1, already reading and writing the adapted luminance) also writes the
two scalars, in `.w` and one more channel, and the blend reads them with the luminance it already reads.
Exact when the luminance target keeps 32-bit floats (its format was not read; a 16-bit target rounds the
scalars, a change below what the 8-bit output shows). **Cost/risk:** two programs of a pack; the
eye-adaptation copy (`eye_adaptation_copy.ps`) must carry the channels too; the 0.11 weathers' adapted
blends (patch 350, `v011w/`) have their own key and would need the same. Gain not measured. PROVEN
(bytecode).

**A2. The vignette is computed and discarded.** (#4271) Done: PR #4300 (`post-blend@1`). Same program, the last 11 slots before the output:
`add`, `dp2`, `add`, `log`, `add`, `mul`, `exp`, `min`, `mul` compute `min(pow(1 - |uv - 0.5|^2, w + 1),
1)` and `lt` / `movc` keep it only when `image_grain_parameters.w > 0.1`. fxc flattened the test. **Why:**
`w` is 0 in all 249 stock environments and on every match map since `no-vignette-1.json` (renderer 10,
"The vignette is a shade fixed to the screen"): every pixel computes it and throws it away. **The
change:** a `[branch]` on the uniform (one `if_nz` around the block), or a permutation without it.
**Cost/risk:** none to the picture; a uniform branch costs one instruction on every GPU. Gain not
measured (11 of 58 slots of a full-screen pass). PROVEN.

**A3. The AO's 32 world directions are turned per pixel.** (#4272) Moot: since patch 240 this program is drawn on no live map (no live environment has `ao_radius` below 0; #4272's comment). `ssao_hemisphere_stable_radius.ps` (AO
quality 2 and 3): 96 `dp3 rN, cb1[8..10], l(kernel vector)` of its 769 slots, the 32 fixed directions
through `m_V`'s three rows (renderer 5.6: "32 directions fixed in the world"). **Why:** the same 96
results for every pixel of the frame; this is the most expensive program of the AO stage (99 texture
reads, half resolution). **The change:** the 32 view-space directions as a constant array uploaded once
a frame (an exe change: a new constant host filled from `m_V`), the shader reading them. **Cost/risk:**
same values to float rounding (the CPU's dot products in another order); a cbuffer of 32 float4.
`ssao_hemisphere_optimized.ps` (quality 1) scales its 32 screen-space vectors by `ao_radius` per pixel,
the same kind of work, smaller. This is the SSAO choice on 0.26g scenes. Gain not measured. PROVEN.

**A4. The OLTA resolve and its copy back run every frame.** (#3652, closed as not planned on 2026-12-13) Slot 19 (`stage_apply_distortion::execute`
0x1AE3B0, renderer 9.3): `olta_blend.ps` draws generic0 into generic1 over the whole screen, then
`apply_distortion` technique 1 copies generic1 back, whenever both effects exist. The `_3` program
already branches: a pixel whose albedo.a is 1 here and one row down reads three texels and returns the
frame (listing, the final `mov o0, r2`). **Why:** two full-screen passes (an HDR read, two albedo reads,
an HDR write, then an HDR read and write) in every frame, at every setting, whatever is on the screen;
OLTA materials are a short list of glass (renderer 9.3, "Live OLTA materials"). **The change:** skip both
draws in a frame whose G-buffer drew no `use_olta` surface (the G-buffer stage knows; an exe patch), or
draw the resolve under a stencil bit the OLTA materials set. **Cost/risk:** exact where the resolve's
test is right; where C2 acts (the sky, the row above it) the picture changes, which is C2's fix. Gain not
measured. PROVEN (code as read in renderer 9.3, bytecode).

**A5. Shadow taps where the light cannot reach.** (#4273) Done: PR #4303 (`light-skip@1`). `point_light_accumulator.ps` and
`spot_light_accumulator.ps`, the shadowed permutations (the stock sources on `feat/shader-sources-lights`:
`brdf.h` 49-50, the accumulators 48-56): the diffuse term is `saturate(n_dot_l (1 - F))` and the
specular term ends `* n_dot_l`, so both are 0 where `n_dot_l` is 0; the BRDF is taken first and the
shadow after it, unconditionally; the shadow lookup (normal offset, `m_V2W`, `view_to_light_matrix`, 4 or 16 `sample_c_lz`) and the
SSDO read run there all the same. **Why:** the local lights are the largest measured part of the frame
(515 us of 2.25 ms in the Basement capture; the 57 shadowed draws 182 us at shadow quality 1, 355 at 2,
renderer 11). **The change:** `[branch] if (n_dot_l > 0)` around the SSDO and shadow work. The plane spot, OBB and capsule
accumulators take the same path. **Cost/risk:**
exact (the result is 0 on both sides of the branch; NaN inputs aside); divergence at the terminator costs
some of the gain on a GPU; how much of a light's volume faces away from it was not counted. Gain not
measured. PROVEN (source and bytecode).

**A6. Duplicate programs and include records.** (#4274) Part (i) done: PR #4304 (an exe patch: one shader object per distinct DXBC of a family). Section 1.1: 14,745 blobs, 4,356 distinct programs;
187 MB of the 271 MB are include records (the files fxc opened, 264 bytes each, `offscreen_particle_lighting.ps`
85 a blob). **Why:** the download (258 MiB of shaders), and in a session every material permutation the
engine names is loaded and created on its own: where several names share one DXBC (`gbuffer_pass.ps`'s
dead `WIND_MOTION` and `LOD_INDEX`, `depth_accumulate.ps`'s `USE_INSTANCING`) the engine may hold several
copies of one program. DXVK finds an existing shader module by the bytecode's hash; a native D3D11 driver
keeps what it keeps in the process. Whether the engine itself shares hardware shaders between names, and
whether it keeps the blob after creating the shader, was not read. **The change:** (i) the engine creates
one shader object per distinct DXBC (an exe patch at shader creation); (ii) blobs without include
records, if the loader only skips them (not read: what reads them); (iii) the dead macros of 1.3 out of
`shaders/masks`, so the engine names fewer permutations (a content change of the masks and every blob
name of those families). **Cost/risk:** (ii) and (iii) change many files of the db and the patches'
rule that a replacement blob keeps the stock records (README, "Building blobs"); (i) is the only one with
a runtime effect. Address space not measured. PROVEN (counts).

**A7. The G-buffer normal is normalized twice.** (#4275) Every deferred reader (composition, the light
accumulators, probes, ambient lights, SSAO and SSDO, sun shadow; the `gbuffer.h` decode and the inline
copies): the Lambert azimuthal decode `(e sqrt(1 - f/4), f/2 - 1)` is a unit vector by construction, and
each program follows it with `dp3`, `rsq`, `mul` and a clamp to [-1, 1] (`max`, `min`): 5 slots a read.
**Why:** small (3 % of a light accumulator, under 1 % of the HDAO program), but in every lighting
pass.
**The change:** drop the normalize and the clamp (in `gbuffer.h` and `light_ps_helper.h`'s
`get_view_space_normal`, the one copy the light families share). **Cost/risk:**
the values differ in the last bits (the encode is R16G16_FLOAT, so `f` is not exactly the encoded one);
near-exact rather than exact. PROVEN (bytecode).

**A8. Small per-draw and per-frame work in per-pixel code.** (#4276) Each a few slots, listed so they are not
found again: the light accumulators compute `light_color * light_intensity` (`light_ps_helper.h`
`get_light_accumulator`), `light_range^2` and `24 / shadow_map_size` per pixel and normalize the light
vector three times (`to_light / sqrt` in `point_light.h`, then `normalize(to_light)` for SSDO and for the
shadow offset in the accumulator and `local_light_shadow_offset`);
the sun composition normalizes the view vector inside the sun branch and again after it
(listing of `___3010______0...`). (a), PROVEN, gains not measured.

The additive fog entry originally listed here applies only to the unused stock program.
Its two sun normalizations in HLSL and the Mie lookup at (0.92, 0.5) give no such saving in
the installed program. See B6.

**A9. The SSDO's position pass has lost its reader.** (#4277) See the original performance shortlist. The AO stage's first pass, `decode_position.ps`
into `$user$frame_position_downsampled` (render target 1, RGBA16F, half resolution), is read only by a
program that declares `t_frame_position_downsampled`: of the stock programs only `ssdo.ps` does
(client-patches README, patch 240, "The stage's first pass is drawn only for a frame that reads it",
#3651), so patch 240 skips the pass unless `options::use_ssdo` is true. Skhid's `ssdo.ps` in
`ssao-filter@2` (`sm_4_0/ssdo.ps`, in `release/content.tsv`) declares `t_normal`, `t_random_rotates` and
`t_position` (the full-resolution depth, patch 343) and not the downsampled position. With that pack no
program reads target 1 in any frame, and the pass is still drawn whenever SSDO is on (AO quality 3 with
`r_ssdo`, the Ultra preset). **The change:** `ssao.decode_position` (0x17D92B) skips the pass always.
**Cost/risk:** exact; the pass was measured at 0.05 ms of an 11.3 ms GPU frame (RTX 3060 Ti, 1080p High,
the patch's own note); patch 240's Unicorn check covers the step with and without `r_ssdo`. Risk: a
program that declares the texture again would read a stale target; the check would have to say no
program declares it. PROVEN (the declarations of the shipped and the pack's programs, the hook's
condition as the README reads it).

### 2.3 (b) Changes of the picture

**B1. Ambient occlusion is computed for the sky.** (#4278) The original SSAO choice still takes these samples.
The contact programs already returned after one read on the sky. The SSDO and its filter were done in PR #4305
(`ssao-filter@3`). The silhouette change flickered and was left out. `ssao_hemisphere_optimized.ps`,
`ssao_hemisphere_stable_radius.ps` and `ssdo.ps` have no dynamic flow control (STAT: 0) and no test of the
centre depth: every half-resolution pixel takes all 32, 96 or 32 taps, the sky's too. **Why:** these are
the largest programs drawn full screen (397, 769, 650 slots; 35, 99, 39 reads); the sky is a large part
of an outdoor view. Its AO is used nowhere (the composition writes only geometry pixels), but the upsample
(`ssao_filter_upsample.ps`, 3x3 depth-weighted) gives a farther tap full weight (renderer 5.6:
`1 - saturate((z - z_s) / (0.01 z_s))` is 1 for `z_s > z`), so the sky's values reach the geometry at its
silhouettes. **The change:** `[branch]` on the centre depth at the far plane, writing 1 (no occlusion)
and the SSDO's neutral value. **Cost/risk:** a coherent branch; the silhouettes against the sky change
(to no occlusion from the sky, which is what it should be); TAA and the temporal AO filter see the same
change every frame, so no new shimmer is expected, but it is a change at edges and needs a look. The
depth value of a sky pixel in `t_position` (cleared value) was not read. Gain not measured (no AO
timing exists). PROVEN (bytecode), LIKELY (the edge effect).

**B2. The exposure follows the arithmetic mean.** (#4279) Live programs: the three luminance passes are `three-maps-021-lighting@29`'s (0.69d's metering behind marker 33001, the stock body elsewhere). `gather_log_luminance.ps` (stock, recovered: 0.10b's
file as it is) writes `dot(clamp(c, 0, 1e6), weights) + 0.001` with no `log`; `gather_luminance.ps` sums
2x2 and `gather_exp_luminance.ps` takes the last sum over 65,536 with no `exp`. So the adapted luminance
is the mean of linear luminance over a 256x256 grid (if the first level is 256 x 256; its size and how
the frame is reduced to it were not read): a lamp or a patch of sky moves the exposure of the whole frame
far more than a log mean would. **The change:** a log in the first pass and an exp after the last (the
names' intent), or a clamp of the input. **Cost/risk:** changes the exposure of every scene and every
tuned weather; the tone curve's key (A1) was tuned on this mean. An owner's look. PROVEN (bytecode);
GUESS that a log mean was meant (the names).

**B3. Albedo through a hardware sRGB view.** (#4280) `gamma_correction.h`: the G-buffer stores albedo with
`pow(x, 1/2.4) * 1.055 - 0.055` and every reader decodes `pow((x + 0.055) / 1.055, 2.4)` (composition
listing: `add`, `mul`, `log`, `mul`, `exp`, 5 slots for 3 channels; the encode in every `gbuffer_pass`
permutation). Without the sRGB curve's linear segment the encode sends every linear value under 0.00083
to 0 and the decode gives black 0.00083. **The change:** create albedo (rt 13) `R8G8B8A8_TYPELESS`, write
and read it through `_UNORM_SRGB` views, drop the curve from the programs. **Cost/risk:** an exe change of
the target and its views; values under about 0.04 change (the standard segment); decals blend into albedo
(renderer 9.1) and would blend in linear light, which changes their look; the probes' `affect_diffuse=0`
read (C1) and OLTA's alpha are unaffected. The renderer notes already list the decode as the
composition's (renderer 3.2). Gain not measured. PROVEN (bytecode), the decal effect LIKELY.

**B4. Eye adaptation depends on the frame rate.** (#4281) Live program: `three-maps-021-lighting@29`'s; the change proposed is the CPU's constant, so it reaches every map. `eye_adaptation.ps`: `L = max(prev + (cur - prev) *
adaptation_factor, 0)` with `adaptation_factor = dt / T`, dt clamped to [0, 1/30] (renderer 10, step 2).
Below 30 fps the adaptation runs slower in real time (the weakest players see the slowest adaptation);
with T under 1/30 s the factor exceeds 1 and the luminance overshoots. **The change:** `1 - exp(-dt / T)`
(computed on the CPU, the shader unchanged), which stays in [0, 1] for any dt. **Cost/risk:** small, at
low frame rates only; which environments set a short T was not read. PROVEN (bytecode); LIKELY (that the
factor is dt / T, renderer 10).

**B5. The local light's floor leaks past its range.** (#4282) Live programs: point and spot are `three-maps-021-lighting@29`'s with `point-light-faces@1` and `light-skip@1` over them (0.21 bodies on the 0.21 maps); obb and plane spot `light-skip@1` over the stock ones. The light accumulators' attenuation
(`point_light.h` `point_light_impl`, shared by every local light shape)
`pow(max(1 - min(d^2 / R^2, 1), 0.001), p)` never reaches 0: past the range it is 0.001^p, until the
volume ends at 1.05 R (point) where it stops at once. For p = 1 that is a step of 0.1 % of the light at
the volume's edge, seen only for a strong light in the dark. **The change:** a floor of 0 with a guard
for the base 0 (fxc compiles `pow` as `exp(p log x)`, and `p = 0` with `x = 0` gives `0 * -inf`, NaN;
the 0.001 floor is what avoids it now). **Cost/risk:** the light ends at its range; a light tuned with
the floor dims slightly near its edge. PROVEN (source).

**B6. What the Rayleigh table stores.** (#4283, #4276) Keep the present lookups. The shared
table is indexed by direction. Changing the distance mapping to use every column would
drive distant fog through the horizon and below it.

In `make_mie_rayleigh_texture.ps`, both the [native](../../shaders/stock/sm_4_0/make_mie_rayleigh_texture.ps)
and the [0.11 weather](../../shaders/v011w/make_mie_rayleigh_texture.ps) variants subtract
0.5 from the pixel centre and integrate a ray from the camera to the outer atmosphere.
For integer column x and row y, the polar angle from +Y is x × 0.0068444284 radians
(0 to 100 degrees) and the azimuth is y × 0.02473695 (0 to 180 degrees).
The horizon falls between columns 229 and 230. All 19 arms of the installed
`three-maps-021-lighting@29` table program use those steps.

| Reader | Coordinates |
|---|---|
| Sky dome | The mesh covers the same polar and mirrored azimuth ranges. Its UVs interpolate between cell centres on a 16 by 8 grid. The native Rayleigh lookup caps u at 0.87. Mie reads the dome UV directly. See [renderer §8](renderer-026g.md). |
| Ordinary 0.26g geometry, technique 5 | `atmospheric_scattering_on_geometry_temporary.ps` calls [calculate_fog](../../shaders/stock/sm_4_0/fog_common.h). Both coordinates are min(distance / 1300, 0.8). The native arm of the installed program retains this lookup. The 18 earlier weather arms return before it. |
| Additive geometry, technique 4 | u = atan(min(distance, 350) × 0.002) and v = 0.5 − 0.5 × direction.y. This selects a colour ramp ending around column 156, about 61 degrees from the zenith. Both the unused stock source and [the installed replacement](../../shaders/v011w/atmospheric_scattering_on_geometry_add.ps) use this mapping. |

Only [patch 350's two-pass fog](v011-weather.md) selects technique 4. See
`client-patches/check_v011w_render_026g.py` for the draw paths. Its additive program
comes from `v011e-radar-fog@20`. Its compiled code normalizes the sun once and reads
Mie at (saturate(atan(distance × 0.00001)), v). The fixed Mie sample in stock is gone.

As a check, draw the installed table maker into two 256 by 128 RGBA16F targets,
with the native arm, sun (0, 1, 0), and all four scattering parameters set to one.
The Rayleigh red values on row 64 at columns 156, 204, 222, 230, 240 and 255 were
0.07745, 0.19495, 0.44922, 0.73828, 0.29810 and 0, rounded to five places, on
WineD3D, software DXVK and RTX 3060 Ti DXVK. This synthetic input shows why a
rescale changes the shape and brightness of the fog. It does not establish
the artists' intent or the values for a particular weather.

**B7. The half-resolution depth is an average across edges.** (#4284) Corrected: the AO drawn (patch 240's contact programs) does not use this depth for its taps; the live readers are the upsample filters (`ssao-filter@3`'s and the stock temporal one), which weigh the taps by it (#4284's comment). `ssao_downsample_depth.ps` (recovered on
`feat/shader-sources-post`; LIKELY the program of `renderer::downsample` into
`$user$frame_depth_downsampled`, renderer 5.6) writes the mean of nine reads at -0.25, 0 and +0.25 of a
full-resolution texel around the half-resolution pixel, so where a near and a far surface meet, the
half-resolution depth is a depth of neither. The stock SSAO programs take their taps from it, and the
upsample filters (`ssao_filter_upsample.ps`, stock and `ssao-filter`'s) weigh every tap by how close this
depth is to the full-resolution one: at silhouettes the weights are taken against a surface that does
not exist. `ssao_downsample_depth_and_normals.ps` (25 depth and 25 normal reads, averaged) does the
same with normals; which pass draws it was not read (patch 240's notes name `decode_position.ps` as the
program of target 1, where renderer 5.6 says "downsample depth+normals"). **The change:** the nearest (or the farthest) of the
2 x 2 full-resolution depths, or one of them by a fixed pattern, instead of their mean. **Cost/risk:**
changes the AO along every silhouette; with a fixed choice the half-resolution depth keeps its place
from frame to frame, an average does too, so no new shimmer is expected, but edges need a look. The
filter of `s_position` (point or linear, which decides what the 0 offsets read) was not read. PROVEN
(source), LIKELY (which pass draws it).

### 2.4 (c) Bugs

**C1. Probes with `affect_diffuse` 0 write the albedo into the ambient diffuse.** (#4285) Already done: `london-probes@2` replaces these 16 programs on every map; only London has such probes.
`environment_probe_lighting.ps`, the 16 permutations with `CONFIG_TDIFFUSE=0` (e.g.
`___3_0____________________00___0_________0___...`): `o0.xyz = t_diffuse.Sample(s_base, uv)`,
`o0.w = o1.w = the probe's falloff alpha`. The compiler binds `$user$albedo` to `t_diffuse` (0x18A4AA)
and all 16 probe effects blend both targets SRC_ALPHA / INV_SRC_ALPHA (renderer 5.3). So inside such a
probe `accum_diffuse` becomes `lerp(accum_diffuse, albedo_encoded, a)`, and the composition multiplies
it by the decoded albedo again: the surface is lit by its own gamma-encoded colour instead of keeping
the ambient it had. A probe that does not affect diffuse should leave `accum_diffuse` as it is.
**The change:** in those 16 programs, `o0 = 0` (alpha 0 makes the blend keep the target): shader-only, a
pack of 16 blobs. **Cost/risk:** changes the look wherever such a probe is (which maps
have probes with `affect_diffuse` 0 was not counted: the probe objects' properties in the maps).
PROVEN (bytecode, binding and blend as renderer 5.3 reads them), LIKELY that it is unintended.

**C2. The OLTA resolve reads stale alpha where nothing was drawn.** (#3652) Renderer 9.3, "The carrier is not
reset": the G-buffer stage clears no target, so where no geometry was drawn (the sky) albedo.a holds what
the previous frame's post-process last wrote there; `olta_blend.ps` takes `albedo.a < 1` one row down as
an OLTA layer, and the sky and the geometry row just above it get the 9-tap blur of the other layer's
rows (the `_3` program) every frame. Thin things against the sky (wires, antennas, branches) are the
pixels it reaches. Whether it acts depends on the alpha the last post-process program wrote into the
target that the TAA path copies into albedo (`CopyResource(albedo, present)` 0x1B2EAE): the stock
aberration, sharpen and TAA write 0; Skhid's packs changed some of these (`render-scale@3` writes opaque
alpha after the history copy, high-end-rendering.md). **The change:** clear albedo.a to 1 before the
G-buffer (one clear a frame), or stencil the resolve to geometry and treat a sky neighbour as opaque.
**Cost/risk:** one clear; the picture changes only where the bug acts. Not seen in a game: a capture
with the owner's settings would say whether it acts today. #3652 reads it differently: a traced frame
showed `stage_gbuffer::clear_surfaces` (0x177850) clearing the three G-buffer targets with one of two
colours (all zero, or one with a single 1), which renderer 9.3 says does not happen; which colour the
albedo gets was not followed, and it decides whether the sky's alpha is 0 here. PROVEN (code and
bytecode), not OBSERVED; the clear is open.

**C3. The stock TAA ghosts and blurs** (no issue: the stock program is no longer drawn) (`temporal_antialiasing.ps`, stock, recovered): no clamp of the
history to the current neighbourhood, a fixed 0.5 blend, history dropped at any motion over 1 % of the
screen. Skhid's `temporal-aa` pack replaces it (renderer 10.1); listed so the stock program is not taken
as a base. PROVEN (source).

### 2.5 Second round: the families recovered since (2026-12-19)

The stock tree of `feat/shader-sources` at 1fa95554ce (231 programs, most of `gbuffer_pass.ps`, the vertex
inputs, the lights, ambient, probes, composition, post-process, atmosphere, fog, Hi-Z, SSR masks and
particle resolves) was read for the same kinds of findings, with the live program of each (1.4). What
was found:

**N1. The skinned vertex programs rebuild a 160-entry table per vertex** (#4309). *Kind: exact,
shader-only; small perf and nothing else.*
- `bone_weights.h` declares its two 80-entry tables `static float`, so fxc keeps them in an indexable
  temp. The shipped STAT: temp array 160, 168 array instructions, of 329, 303 and 277 slots for the 4,
  3 and 2 bone types.
- Every vertex of every skinned mesh stores all 160 values, then reads 8 of them for its `TEXCOORD7`:
  at every level of detail, as the draft #4315 found (the first reading said LOD 0 only).
- `static const` makes them an immediate constant buffer, the same 8 reads.
- Live: stock `vertex_base.vs` for the characters; the weapons (type 6) through `weapon-decal-uv@54`'s
  splice; five variant families' skinned keys, the particle lighting's vertex program with 128 of them.
  Draft PR #4315.
- The same pattern, not yet provable for want of an identical source: `resolve_particles.ps` (close,
  20 per pixel), `resolve_particles3.ps` and `subsurface_scattering.ps` (16 per pixel, all 31
  programs), neither recovered.

**N2. The bloom combine copies its six levels three times into indexable temps** (#4310). *Kind:
exact, shader-only; small perf and nothing else.*
- `bloom_combine.ps`'s six-level program calls a helper three times that takes `levels[6]` by value
  and indexes it: temp array 18, 24 array instructions, of 53 slots.
- A selection by comparison gives the same values to the same `lerp`.
- Live: stock, except on the 0.11 weathers (`bloom_combine_v011w.ps`). Draft PR #4314 kept 53
  instructions; held for a GPU timing.

**N3. Static meshes read their detail map and alpha-blended normal mask at uv 0** (#4311). *Kind:
bug; the fix alters the picture.*
- `static_mesh_vertex_input.h` never sets `parameters.detail_tc` (every other vertex type sets it to
  the uv).
- So `CONFIG_TDETAIL` tints a static mesh by one texel of its detail map times 2, and
  `CONFIG_TALPHABLENDED_NORMAL`'s mask is one value per mesh: 33 and 11 of the 1,062 programs.
- Which live materials it reaches was not counted. 36 permutations have it on a static mesh: 12 are
  stock-live, 24 belong to the 0.21 ports' packs (`v021d-vertex-blend@4`, `v021d-vertex-alpha@1`).

**N4. The rain's wet-surface term in the composition can never be non-zero** (#4312). *Kind: bug, a
term that cannot trigger; leaving it is today's picture.*
- `saturate(parameters.x*330 - 500)` needs a Fresnel above 1.515 on an 8-bit UNORM channel.
- The rain's diffuse factor is always `lerp(0.85, 0.5, shadow)`, and the up-to-5x brightening of wet
  smooth surfaces never happens.
- Live: stock for 60 of 64 keys; the 4 sun keys without SSR and SSDO are `three-maps-021-lighting@29`'s.

Read and found nothing to file:
- the probes' two-mip specular: needed, since RGBM must be decoded before the mip blend;
- the temporal AO upsample's weights: the floor of the weight sum can trigger on far taps;
- the terrain's per-layer `[branch]`es, and the lens flares, motion blur, sharpen, FXAA and copy
  passes: no exact saving;
- `copy_image.ps` (two draws a frame, 0.138 and 0.048 ms): its sample and its curve are all it does.

### 2.6 Third round: the G-buffer pass whole, the particle and forward lighting, decals (2026-12-20)

**Duplicates explained.** The full sources show why 5,918 `gbuffer_pass.ps` blobs are 1,062 programs.
- Its pixel shader reads nothing of `LOD_INDEX`, `WIND_MOTION`, `USE_DISPLACEMENT`, `USE_INSTANCING` or
  `USE_SUBUV`, which are the vertex program's. Without them, 2,744 names are left, each one program.
- The four skinned vertex types share their pixel program: 2,540.
- `GLOBAL_SHADING_QUALITY` reaches only the steep parallax, so every other program is the same at
  shading 0 and 3.
- In `offscreen_particle_lighting.ps`, 1,872 of the 4,320 permutations are `return 0` (particle
  quality 0 for the non-particle vertex types), and `USE_SUBUV` is read by nothing: its `TEXCOORD8`
  is unread, so a lit sub-UV particle's lighting ignores its second frame.

All of this costs disk, not run time: #4304 already shares identical programs in a session.

**T1. The steep parallax march runs beyond 20 m and is dropped** (#4319). *Kind: near-exact.*
- `gbuffer_pass.ps` at shading 3 marches 10 to 40 height reads, then applies the result only nearer
  than 20 m.
- Moving the march into the branch is exact for the far pixels. Near pixels in a quad with far ones
  would get undefined derivatives, unless the branch is taken per quad.
- Live: 102 of the 136 steep-parallax permutations stock; 34 the 0.21 ports' packs'.

**T2. The terrain reads its second detail texture and weights it by 0.00001** (#4320). *Kind:
near-exact.*
- One texture read per terrain pixel for at most 0.00001 of an 8-bit colour.
- Live: all 60 stock.
- Not bit-identical: a stored byte moves where the term crosses a rounding step.

**T3. Forward-lit surfaces and lit particles take the sun's shadow from a hashed, turned tap at
Shadows High and Ultra** (#4321). *Kind: alters the picture.*
- `forward_lighting.ps` takes one Poisson tap turned by the stock sun shadow's hash.
- The particle lighting turns a 16- or 4-tap disc the same way.
- Both draw grain anew at every step of the eye, which `sun-shadow` removed from opaque surfaces.
  The lower qualities' four fixed taps are steady.
- Live: `v021d-forward-fog@5` (420 of 450) and `forward-effects@1`.

**T4. The water samples and multiplies every cascade** (#4322). *Kind: exact for the cost, a bug for
the picture.*
- `forward_water.ps` at shading 3 projects into all four cascades and multiplies each one's shadow,
  with no branch.
- A branch per cascade is exact (`SampleCmpLevelZero` needs no derivatives). Where cascades overlap,
  the product squares the penumbra.
- Live: the water surfaces' 8 programs are `three-maps-021-lighting@29`'s; 52 other keys stock.

**T5. Forward lighting computes a Fresnel term per pixel and weights it by 0.000001** (#4323).
*Kind: near-exact.*
- `get_fresnel_factor` (two normalizations, a fifth power) feeds only
  `saturate(color.a - f * 0.000001)`.
- Live: `v021d-forward-fog@5` (840 of 900).

Read and found nothing to file:
- `decal_base.ps` (all 135 stock): the decal's clip and fades are what it does;
- `deferred_decal.ps`, the decal bakes, `forward_base.ps`, `forward_probe_lighting.ps`, the distortion
  families, the volumes, `forward_sky`, the depth and motion passes;
- the particle resolves' local arrays (`resolve_particles_4x_to_2x.ps`, `resolve_particles3.ps`): they
  hold computed values indexed by the pixel's corner, so they are not constant tables.

**T6. The skin scattering rebuilds its table per pixel** (#4324). *Kind: exact, shader-only; small
perf and nothing else.* See the list at the top.

### 2.7 What a compaction could trim

The owner (2026-12-20): at the next compaction, "I'd much rather we trimmed all fat". The base's
compaction (`client/updater/logic/src/compact.rs`) already writes files of one size and CRC-32 once.
The game's own archive does so for 2,099 places of its shaders.

What keeps identical programs from being identical files is the 264-byte include records each blob
carries (their paths and times differ). The engine only reads their count to skip them
(`converted_shader_loaded` 0x3DC950, #4274). So:

| Step | What it saves (players' base, #4274's counts) | Needs |
|---|---|---|
| shader files rewritten with 0 records | 573 MB of records; every program shared by several names becomes one file, stored once: 306 MB of DXBC to about 90 MB | the compaction (or a step before it) writing count 0; the release's read-back check as now; the "keep the stock records" rule of `shaders/README.md` dropped for the base |
| the dead macros out of `shaders/masks` (1.3) | the names only (the files are shared after the first step) | every blob of those families renamed, and the masks file; no gain once the first step is done |
| never-drawn families (LPV, sky AO, the stock SSAO after patch 240, rain's technique 0, the editor views) | about 1.2 MB | not worth it: created effects still compile their programs, so a missing file can fail at creation |

The first step is the whole of the fat in the shaders, and it needs no exe change. Comment on #4274.

### 2.8 Not judged without a measurement

- The GPU time of each full-screen pass: only the G-buffer (0.75 / 0.98 ms, two captures), the local
  lights (515 us, 182 / 355 us shadowed), the two `copy_image.ps` draws (0.138 and 0.048 ms) and Skhid's
  TAA (0.995 ms) have numbers. The AO stage, the composition, the post blend, FXAA, motion blur, the
  OLTA pair and the particle lighting have none; every gain above is in instruction slots and reads, not
  in time.
- Whether the duplicate permutations cost address space (A6): what the engine keeps per hardware shader
  and whether a native driver shares identical bytecode.
- The sizes of the luminance targets (B2) and the format of the adapted-luminance target (A1).
- How much of a typical view is sky (B1) and how much of a light's volume faces away from it (A5).

## 3. Visual improvements that could be options

What would make the picture better and could be offered as a Settings option, or as a higher step of an
existing quality row, so that players with the GPU for it can turn it on and everyone else keeps
today's picture. This part draws on three sources:

- the stock renderer's cheap paths (parts 1 and 2);
- what later builds of the game draw (3.2);
- what rendering has learned since 2013-2015 that fits this deferred Direct3D 11 renderer (3.3).

Each entry is one candidate. It is proposed as an option, off (or at today's look) by default.

### 3.1 What decides an option here

The rules of 2.1 hold. An option adds two more:

6. **A clear improvement for whoever turns it on** (the owner: no option that looks bad, and graphics-options.md's
   "we shouldn't have options which make the game look bad"). "Different" is not enough. An option that
   is unstable in motion (shimmer, crawling, ghosting) is not admissible, however good it looks
   standing still.
7. **The look may differ between players; what they can see may not** (#4192, "Fairness"). Darkness in
   corners, fog density, shadow coverage and the size of distant players decide visibility. An option
   must not hide anything from the player who turns it on, and must not reveal to that player
   anything that others cannot see. It must also not make turning it off the better choice in a fight.

Already there, so not proposed again; mentioned only as context:

- shipped: the accumulating TAA (`temporal-aa`); the sun's tent filter with blended cascades (`sun-shadow`,
  patch 341); 0.69d's contact occlusion (`ao-contact`, patch 240); R32F depth (patch 343); 16x anisotropy
  (patch 348); the render scale 100/125/150 % (`render-scale`); the DXVK renderer; occlusion culling Fast
  or Accurate;
- decided: soft local shadows (PCSS, renderer 13), built but parked; whole-frame ray tracing, dropped
  (the maps' light is static), with a limited hardware form as #4192; DLSS as #4191.
- The old-builds study of 2026-12-17 found 0.11's TAA, motion blur and bokeh never cut (stock 0.26g has
  them), and 0.11's clouds and LPV never drawn for players. Not proposed.

### 3.2 What a later build draws that 0.26g does not

0.69d's archive (`resources.01.db` and others inside `Survarium.zip`) has 123 shader families
whose names 0.26g lacks. Most are 0.26g's passes under new names, or editor views. The families that
draw something 0.26g does not:

| 0.69d families | What (from the names, and what resource-porter read of them) | In 0.26g |
|---|---|---|
| `ssao_prepare_depth`, `ssao_generate`, `ssao_blur`, `ssao_apply`, `downsample_occlusion_depth` | contact occlusion faded with distance (renderer 5.6) | ported: `ao-contact` |
| `ssr_ray_cast`, `ssr_blur`, `downsample_ssr_depth` | screen-space reflections cast by ray in a depth pyramid, then blurred | SSR only for water materials (renderer 7, 9.2): V5 |
| `downsample_for_bloom`, `upsample_for_bloom`, `directional_bloom_blur`, `directional_bloom_apply` | a bloom built down and back up, and a directional (streak) bloom | a 4-tap gather and blur chain (renderer 10, step 3): V2 |
| `bloom_light_shafts_downsample`, `_blur`, `_apply` | light shafts from the bloom's bright pass; "0.26g has no program for" them (resource-porter, `survarium-069d-to-026.md`) | god rays from a sky mask (renderer 8) |
| `tone_mapping` (24), `sample_luminance`, `downsample_luminance` | exposure `1 / (1.2 * 2^EV)`, EV from the metered luminance clamped per environment; Unreal's white balance; grading in AP1; the curve `x^a / (x^d b + c)` (resource-porter, same note) | the exponential curve of the post blend: V9 |
| `calculate_atmospheric_transmittance`, `_single_scattering`, `_multiple_scattering`, `_scattering_density`, `_direct_irradiance`, `_indirect_irradiance` | a precomputed atmosphere (transmittance, single and multiple scattering, irradiance tables) | 256x128 Mie and Rayleigh tables (renderer 8); not proposed, below |
| `cloud_shadows` | moving cloud shadows on the ground | none; not proposed (rule 7: moving shade over players) |
| `upscale_particles_bilateral`, `downsample_particle_depth` | particles drawn small and upscaled along depth edges | `resolve_particles*` (not read); not proposed until read |
| `compose_global_probe_lighting`, `_local_`, `_detail_`, `create_probe_mask` | probe light in three layers | one probe blend (renderer 5.3) |
| `depth_of_field_composition`, `view_mode_scope_exposure_mask` | DOF and a separate exposure inside scopes | bokeh DOF exists (0.26g) |
| `view_mode_metalness`, `g_stage_default` | a metalness material model | Fresnel and roughness, no metalness (renderer 3.2) |

The blobs were not disassembled for this note: the database has to be taken out of the 13 GB
archive, and that job waited for memory on a busy machine. The table's second column is what the names
and resource-porter's notes say; each V entry that rests on a 0.69d program says so.

### 3.3 Candidates

Numbered V1.. in the order of 3.4. Each entry: what the player sees, what it needs, its cost, the risks
against the rules, what it depends on that is missing here, and how sure I am it would look better.

**V1. Specular antialiasing: roughness from the normal's variation on the screen.** (#4288) *The player sees:*
highlights on bumpy and glossy surfaces seen far or at a slant stay steady while moving: wet ground in
rain, metal, polished floors, weapon metal at a distance. Today these sparkle and crawl pixel by pixel.
The geometry stays sharp.
*What it does:* where the G-buffer normal changes fast from pixel to pixel, the smoothness is lowered
enough that the highlight covers the change instead of flickering on and off. This is Kaplanyan and
Hoffman's normal-variance filtering (2016), here applied to the deferred normal.
*Needs:* either
- a pass of ours after the decals (slot 2) that reads the normal target's 2x2 neighbourhood and writes
  a smoothness cap into `surface_parameters.y`, blend op MIN with write mask G (no copy of the target
  is needed; an exe patch at a stage site, our device context or a stage hook); or
- the same in `gbuffer_pass.ps`'s write, shader-only, once that family is recovered (5,918 blobs).

*Cost:* one full-screen pass, five normal reads; not measured.
*Risks:* the reduction itself aliases where the variation is a single pixel wide. Take the variation
over 2x2 and clamp the cap so that a flat surface is left alone.
*Rules:* no change to what is drawn or hit; less shimmer by design (rule 2).
*How sure:* LIKELY better. The technique exists to remove exactly this flicker. It was not seen here,
and the gain depends on how glossy the maps' materials are.

**V2. A wide bloom built down and back up.** (#4289) *The player sees:* the glow round lamps, fires, muzzle
flashes, the sun's glints on metal and windows stays steady as they move across the screen, instead of
pulsing. The falloff is wider and softer.
*Why:* today `gather_bloom.ps` takes 4 taps into a quarter-resolution target. A highlight smaller than
the footprint is caught or missed depending on where it falls, so small lights blink in motion. A
13-tap downsample with a weighted average at the first level (Jimenez, 2014, Call of Duty: Advanced
Warfare) and a tent upsample keep the energy of every pixel. 0.69d's `downsample_for_bloom` /
`upsample_for_bloom` pair is that kind of chain (not disassembled).
*Needs:* an exe patch for the chain's passes (the six bloom levels, rt 40 to 51, RGBA16F, can be reused),
and our programs.
*Cost:* comparable to today's chain (the same levels); not measured.
*Risks:* bloom's look changes on maps tuned with `bloom_intensity`; keep the strength's meaning.
*Rules:* rule 2 is the point.
*How sure:* LIKELY better in motion. Standing still it looks wider, which a tune can bring back.

**V3. Contact shadows for the sun.** (#4290) *The player sees:* small objects, character's feet and hands, the gun
on a table, fence posts and grass bases get a short dark contact on the side away from the sun. The
cascades miss these past a few metres: a cascade texel is 1 to 23 cm (renderer 4.6).
*Needs:*
- a pass of ours after slot 9 that marches 8 to 16 steps from each pixel toward the sun through the
  R32F depth, in screen space, with a thickness threshold and a fade by distance;
- its result multiplied into `sun_shadow_and_scattering.x` (blend DEST_COLOR on R);
- an exe patch for the pass's site.

*Cost:* 8 to 16 depth reads per geometry pixel, at full or half resolution; not measured.
*Risks:*
- With a fixed step pattern (no noise) the shadow's end steps across slanted surfaces, and the steps
  move as the camera moves: rule 2. Steps must be fine enough, or the march must end with a refinement
  between the last two steps.
- Depth has no thickness: a thin pole casts a contact shadow as long as the march allows.
- Rule 7: the shadows reach a few centimetres to decimetres, too short to hide a player.

*Depends on:* nothing missing.
*How sure:* LIKELY better where it is short; uncertain on foliage.

**V4. Ambient occlusion by horizons, with bent normals (GTAO class), filtered in space only.** (#4291) *The
player sees:* corners, contact under objects and the inside of doorways darkened by how much sky the
point sees, without the stock HDAO's self-occlusion stripes on flat walls (renderer 5.6). The bent
normal also gives local lights and the sun a directional occlusion, in place of SSDO's 650-slot pass.
*Needs:*
- a new program in the AO pass, in patch 240's way (a technique of its own, selected by the hook that
  selects `ao-contact`): half resolution, 2 slices x 8 steps;
- a filter over its noise period (a 4x4 interleaved pattern and a 4x4 depth-aware blur). No temporal
  history, because a history ghosts on moving characters (rule 2, and the owner's rule on moving
  players).

*Cost:* around the stock HDAO's 99 reads, less than SSDO's pass; not measured.
*Risks:*
- A screen-fixed noise pattern crawls over the world unless the filter removes it whole. The 4x4 box
  over a period-4 pattern does, the same arithmetic as renderer 5.6's stripes.
- Rule 7: AO darkens corners. The AO row already offers Off, so this adds no new kind of difference.

*Depends on:* nothing missing.
*How sure:* LIKELY better than the stock HDAO and SSDO. Against `ao-contact` the gain is the bent
normal and the cosine weighting, smaller; needs a look.

**V5. Screen-space reflections for every glossy surface, cast against the depth pyramid.** (#4292) *The player
sees:* wet streets in rain, puddles, polished floors and glass reflect what is on the screen. Today
only water materials do (renderer 7, 9.2).
*Needs:*
- an exe patch: the SSR stage takes surfaces by smoothness, not only water;
- a ray-cast pass in a depth pyramid (the hi-Z levels exist, patch 392; 0.69d's `ssr_ray_cast` /
  `ssr_blur` / `downsample_ssr_depth` are the reference, not disassembled);
- a fallback to the probe where the ray leaves the screen.

*Cost:* high: a march per glossy pixel, at half resolution in 0.69d; not measured.
*Risks:*
- The gun, the hands and a player in front of a reflector hide what they cover from the reflection,
  and that hole moves with them. The usual fade does not remove it, it only softens it.
- A deterministic march (no noise, no history) is stable but shows its steps on rough surfaces: keep
  SSR to smooth ones.
- Rule 7: reflections show what is on the screen only.

*How sure:* better on rain maps if limited to smooth surfaces. The moving holes need the owner's look.

**V6. Shader Model 5 programs where the device has feature level 11_0.** (#4287) *An enabler, not a picture of
its own.*
- `res_xs_hw<ps_data>::create_hw_shader` (0x3DF1B0) hands the blob straight to
  `ID3D11Device::CreatePixelShader` (device +3Ch, the call at 0x3DF20E) and reflects it with
  `D3DReflect` (0x3DF22C, D3DCompiler_43) afterwards. Nothing reads the bytecode's version before.
- The device is created asking for feature levels 11_0, 10_1, 10_0, 9_3, 9_2, 9_1 (0x3BB164..0x3BB18C).
- So a ps_5_0 blob loads on an 11_0 device. On 10_x hardware its creation fails and takes the error
  path at 0x3DF29D, so feature-level-10 players must keep a ps_4_0 blob.
- Hence: an exe patch that looks a family up under a second name (`<family>_sm5`) when the device's
  feature level (+124h) is 11_0 or more, the stock name otherwise.

*What it opens:*
- `GatherCmpRed`: four shadow compares in one read, so today's 16 bilinear compare reads for a tent
  become fewer, or the same reads give a wider tent;
- `Gather` of any channel (depth pyramids, AO and bloom filters);
- `ddx_fine` / `ddy_fine`: PCSS's exact receiver plane, which ps_4_0's coarse derivatives made blocky
  (renderer 13);
- compute shaders for our own passes: the histogram exposure of V9, a separable AO filter in group
  memory.

June 2010 fxc compiles ps_5_0 and cs_5_0.
*Cost:* none by itself.
*Risks:* two programs per family to keep in step. Rule 4: both renderers support SM5.
*How sure:* PROVEN for the load path (read in the exe); not tried.

**V7. Temporal upscaling below 100 % render scale.** (#4293) *The player sees:* more frames on a weak GPU, at a
picture close to native. This is the one candidate that helps the players with the weakest PCs.
*Needs:* the render scale's lower steps (67 to 85 %), with `temporal-aa`'s history doing the upscale
(FSR 2's design: jitter, motion vectors, a lanczos-like gather of the history), our programs, and an
exe patch for the steps.
*Depends on:* motion vectors for everything that moves.
- Skinned and moved models write theirs only while the motion pass runs, which it does with TAA
  (renderer 10.1).
- Particles, the first person's optics and the interface drawn into the scene have none (#4191, "What
  is open").

*Risks:*
- Rule 1 and the owner's rule on moving players: a reconstruction that lags or smears moving
  characters is not admissible.
- The history must be rejected on disocclusion, as `temporal-aa` does.
- Rule 7: a lower internal resolution makes distant players fewer pixels; that is the player's own
  trade, as a lower screen resolution is today.

*Cost:* below native by the pixel count; the reconstruction around 1 ms (Skhid's TAA resolve 0.995 ms,
renderer 10.1).
*How sure:* uncertain at 67 %; plausible at 85 %. DLSS (#4191) is the same idea for RTX on DXVK; this
one would run on any GPU without the helper process.

**V8. SMAA in place of the stock MLAA.** (#4294) *The player sees:* edges smoothed without FXAA's blur of the
texture detail, for players who keep TAA off.
*Needs:* stock 0.26g has MLAA (`mlaa_color_edge_detection`, `mlaa_blending_weight_calculation` with
`t_area`, `mlaa_neighborhood_blending`). SMAA 1x (Jimenez et al., 2012) is MLAA's three passes made
better (luma edges with local contrast adaptation, diagonal and corner patterns, an area texture and a
search texture), so its programs can take MLAA's three places: shader programs and two textures
(content). Whether the menu offers MLAA (`r_antialiasing_method`) was not read; if not, an exe or menu
change.
*Cost:* three full-screen passes, as MLAA; not measured.
*Risks:* a single-frame method: thin railings, wires and grass still crawl in motion, as with FXAA
(graphics-options.md). Rule 2 is no worse than FXAA, and no better.
*How sure:* LIKELY better than FXAA standing still; not a fix for crawling.

**V9. A filmic tone curve and a histogram exposure.** (#4295) *The player sees:* bright colours keep their hue
(fire, lamps, a red flag in the sun) instead of going toward white along each channel. The exposure no
longer swings when a lamp or a patch of sky enters the view.
*Needs:*
- a tone block in the post blend (shader-only): a curve of the kind 0.69d uses
  (`x^a / (x^d b + c)`), or AgX or ACES, applied to luminance with the hue kept;
- the exposure from a luminance histogram that drops the brightest and darkest few percent. The
  stock has unused histogram programs (`gather_luminance_histogram*`, `gather_luminance_in_range`,
  `gather_luminance_count`; how they would be drawn was not read), or a compute pass (V6). This is
  #4279's question taken further.

*Cost:* small; not measured.
*Risks:*
- Every map's and weather's look changes, and they were tuned on the stock curve (v011-weather.md,
  the 0.69 ports' exposure profiles).
- Rule 7: exposure decides what is visible in dark corners; a histogram that ignores highlights lifts
  shade.

*How sure:* different rather than surely better. An option to look at with the owner on several maps;
lowest of the shader-only ones.

**V10. HDR output.** (#4296) *The player sees*, on an HDR monitor: highlights (the sun, lamps, fire, muzzle
flashes) brighter than paper white while the scene keeps its exposure; deep shade keeps its detail.
*Needs:*
- an exe patch: the swap chain in RGBA16F (scRGB) or R10G10B10A2 with the HDR10 colour space, the
  DXGI flip model;
- the tone curve's output in nits to the display's peak (from DXGI's output description);
- Scaleform's interface composed at a paper-white level;
- our present program.

*Cost:* low on the GPU.
*Risks:*
- Rule 4: Windows' Direct3D 11 supports it; under DXVK it needs `DXVK_HDR` and a compositor that
  passes HDR (gamescope or an HDR-capable Wayland desktop). Both renderers can reach it, by different
  roads.
- The screenshots (F11/F12, patch 152) need a tone-mapped copy.

*How sure:* better on HDR screens when the paper white is right; a large piece of work for the share of
players with such screens.

**V11. Glass lit in the forward pass instead of the one-row stipple.** (#4297) *The player sees:* windows,
lamp glass and flasks at full resolution, two panes in a row both visible. Today OLTA halves the
vertical resolution of glass and what is behind it, and keeps one layer (renderer 9.3).
*Needs:* the OLTA materials (renderer 9.3, "Live OLTA materials", about 20) moved to a forward effect
(content), lit by `forward_lighting.ps`'s sun, local lights and probes, sorted back to front.
*Cost:* forward lighting of glass pixels (forward_lighting is 254 to 495 slots); not measured.
*Risks:* the glass's look changes (lit like a transparent surface rather than a deferred one).
Rule 7: glass hides nothing more.
*How sure:* uncertain; one material to try first.

**Not proposed:**
- a froxel volumetric fog: needs temporal reprojection to be stable at a usable resolution (rule 2) and
  compute;
- 0.69d's precomputed atmosphere: every weather's look, tuned, would change for a different, not surely
  better, sky;
- cloud shadows: rule 7;
- 0.69d's light shafts and directional bloom: looks, not improvements;
- a wider tent for local light shadows: the stock 16-tap disc is not turned and is stable, and PCSS was
  parked;
- contrast-adaptive sharpening after TAA: more contrast brings out noise in motion
  (high-end-rendering.md, the render-scale trial: +14.6 % neighbour contrast);
- parallax occlusion mapping: few steps alias at grazing angles in motion;
- skin subsurface scattering: 0.26g draws it already (`subsurface_scattering.ps`, renderer 11).

### 3.4 Which to try first

1. **V1** (#4288) (specular antialiasing): it serves the project's own rule against shimmer, costs one small
   pass, needs no recovered family, and is the standard fix for the flicker players see most in rain.
2. **V2** (#4289) (bloom chain): blinking lights in motion are the same kind of fault, and 0.69d already went
   this way.
3. **V3** (#4290) (sun contact shadows): visible on every outdoor map, cheap, no history needed.
4. **V4** (#4291) (horizon AO with bent normals): improves both AO and SSDO at High and Ultra, in patch 240's
   existing way.
5. **V6** (#4287) (SM5 path): small, opens cheaper filters for V2 to V4 and the sun's shadows; nothing to see by
   itself.
6. **V7** (#4293) (upscaling below 100 %): the only one for the weakest players; risky on moving characters.
7. **V5** (#4292) (SSR): best on rain maps, costly, with the gun's moving hole.
8. **V8** (#4294) (SMAA), **V9** (#4295) (tone curve), **V10** (#4296) (HDR), **V11** (#4297) (glass): narrower or a matter of taste.

### 3.5 Not judged without seeing it in the game

Every V entry's look in motion: none was built or captured. In particular:
- whether V1's cap leaves flat glossy surfaces alone;
- V3's step pattern on slanted ground while walking;
- V4's residual noise after the filter;
- V5's holes behind the gun;
- V7 at 67 % on a moving player;
- V9's look on the tuned weathers;
- the GPU cost of each (no GPU timing was taken).
