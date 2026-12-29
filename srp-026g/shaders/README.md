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
| `sm_4_0/night_vision.ps`, `night_vision.sh` | exe patch 630's night vision (docs/notes/night_vision.md): drawn in place of the post blend, from the linear scene and the G-buffer; written new. `pack`: the content pack `night-vision` for `release/content.tsv` |
| `sm_4_0/aberration.ps`, `overdose_pack.py` | the last post-process pass (aberration, sharpen, grain) as 0.26g draws it, and exe patch 94's overdose while `aberration_parameters.w` carries it; `overdose_pack.py <stock resources.db> <new pack folder>` builds the pack `overdose-view` (the four permutations with the aberration and, from version 2, the two with the sharpen alone). The sharpen has a floor there: where 0.26g's went below zero under its root (a pixel under about half of its surroundings, drawn black) it keeps `colour^2 / sharpen_amount` (renderer-026g.md 10.3). |
| `grass_edges_pack.py` | the pack `grass-edges`: the 48 installed `gbuffer_pass.ps` programs of the grass's vertex type that test the alpha, with four more reads of the alpha where the texture is magnified, so a blade's outline up close is a straight line and not the bilinear filter's scallops (renderer-026g.md 3.6). Instructions added to the installed programs (`scripts/weapon-decal-uv/shaders.py`): `tools/dev python3 srp-026g/shaders/grass_edges_pack.py <stock resources.db> <london-v042 pack folder> <new pack folder>`. |
| `sm_4_0/ssdo.ps`, `sm_4_0/ssao_filter_upsample.ps`, `ssao_filter_pack.py` | Directional occlusion reads full-precision depth at the centre of each sampled texel. The 3 × 3 upsample filter below post-process High keeps the centre SSDO tap when all nine neighbours are too close. A sky pixel (the far plane's depth) takes no taps in the first and the centre tap alone in the second, with and without SSDO (renderer-026g.md 5.6). Build `ssao-filter` with `tools/dev python3 srp-026g/shaders/ssao_filter_pack.py <stock resources.db> <new pack folder>`. |
| `sm_4_0/temporal_antialiasing.ps`, `taa_pack.py` | The temporal resolve of TAA, SMAA T2x and the 0.11 weathers' maps (exe patch 451; renderer-026g.md 10.1). Build with `tools/dev python3 srp-026g/shaders/taa_pack.py <stock resources.db> <new pack folder>`. |
| `sm_4_0/glass_composite.ps`, `stock/sm_4_0/ssr_stencil_mask.ps`, `stock/sm_4_0/volume_fog.ps`, `stock/sm_4_0/apply_distortion.ps`, `stock/sm_4_0/resolve_particles_{copy,mask2}.ps`, `sm_4_0/resolve_particles.ps`, `glass_layer_pack.py` | the pack `glass-layer` (#4569), with exe patch 447: the 996 installed one-layer glass programs of the G-buffer (`gbuffer_pass.ps` and its specular-aa twin `gbuffer_spec_aa.ps`, 498 each, as olta-coverage, srgb-albedo and specular-aa leave them) split by a mode in place of the screen row. The mode is the x of texel (0, 0) of a `Texture2D` at pixel slot 125, declared in the code alone: the reflection, which the engine builds its texture table from, and the signatures stay as they were, and the exe binds the texture on the device context (nothing bound reads 0). `see_through = 0.025 < alpha && alpha < 0.975` is the program's own test. Mode 0, the opaque pass: discard where see-through, albedo alpha 1. A mode above 0.75, the layer's draw: discard where not, albedo alpha the texture's; and of the see-through texels keep one sheet a pixel, the nearest by view depth: discard where `SV_Position.w > n + (2.5e-4 + n * 2^-20)` (`n` at slot 123, an R32_FLOAT target holding the least w of the pixel's see-through texels) or `SV_Position.z > o + 3e-8` (`o` at slot 122, the opaque depth). A mode from 0 up to 0.75, the depth draw that fills slot 123's target under MIN blending: the see-through texels kept, w written to all four components of the albedo target. So the sheet a pixel shows is chosen by a float depth with a tolerance of its own (0.25 mm and 2^-20 of the distance: sheets within it are one plane, and the last drawn stays), not by the 24-bit depth's rounding. Twenty-two instructions take the place of olta-coverage's `movc` and the row test's seven, in two temporaries of their own, and the albedo colour's `mov` becomes a `movc` with the same source; the builder shows nothing reads the row test's components afterwards; the position's declaration and its row of the input signature read all four components where they read y; no constant or other instruction changes, and an alpha test's discard stays before it. Both programs of the one-layer resolve (`olta_blend.ps`, the game's) become `glass_composite.ps`, which the exe draws through the resolve's effect, each texture loaded at the pixel itself, in the form the texel at slot 125 says. Two fills make and lay the glass, after the stages ran over it. The first (above 0.75): with `s` the alpha of the albedo as the sheets' own draw left it (slot 122, copied before the decals), `a` the albedo's alpha now (`t_diffuse`; a decal on the glass is over it) and `L` the lit glass (`t_frame_color`), `0.025 < s && s < 0.975 ? (a * L, a) : 0`. The second (above 0.375): that (slot 124), which the exe blends ONE, INV_SRC_ALPHA over the frame. A fill before the sheets (above 0) is 1, of which the exe writes the albedo's alpha alone, so that no other pixel can pass for glass. With 0 there, `t_frame_color` as it is. It is compiled twice: its reflection is the build without the exe's three textures (`/D REFLECTION=1`): the game's two textures at the game's slots, and neither the game's sampler nor its constant buffer, which a program that loads texels and reads no constant does not use; its varyings are the game's. The reflection's stencil mark (`ssr_stencil_mask.ps`, technique 1 of the composition's `effect_ssr`, the game's program on the game's path and on patch 440's) is the game's source with `/D SRP_GLASS_LAYER=1`: where the mode at slot 125 is not 0 it discards a pixel whose albedo alpha (the albedo target at slot 124, loaded at `SV_Position`) is not a see-through texel's, so the layer's run marks and traces the glass alone. The game's seven instructions follow the twelve new ones token for token (the builder checks it, and that the source without the define is the installed program); the reflection is the game's, and the input signature differs in the position's two components read. What is drawn after the water is drawn twice, once behind the panes and once before them (glass-layer.md, "The draws after the layer"): the forward, particle and distortion families of the builder's `UNDER` (17,676 programs; those that write black alone are left) begin with a test of their fragment. With the rule at slot 122 (`(before, behind, uncovered, bound)`), the pane's view depth `n` at 123 and its opacity at 124's alpha: `behind = SV_Position.w > n + (2.5e-4 + n * 2^-20)`, and discard where `bound != 0` and the rule's component for the fragment's place is 0. The rest of the program is unchanged, instruction for instruction; no constant is added and the reflection is the program's; the position's declaration and signature row read x, y and w. `offscreen_particle_lighting.ps` reads the rule's second texel; bound there, it is being drawn at the scene's size, and every read of the position's x and y takes half of it. Five programs are their installed sources with `/D SRP_GLASS_LAYER=1`, each checked to build the installed program without it: the volume fog (`volume_fog.ps`) is the fog behind the pane, then the fog before it (`1 - f = (1 - before) * (1 - behind)`, the same integral cut at the pane); `resolve_particles_copy.ps` and `resolve_particles.ps` give a pane's pixel its texel of the full-size lit particles (slot 125), and `resolve_particles_mask2.ps` does not mark it; `apply_distortion.ps` bends the panes' pixels before they are laid, then the frame, reading the room (slot 123) where its offset ends on a pane nearer than the haze there (the mask of that haze at slot 125). Build with `tools/dev python3 srp-026g/shaders/glass_layer_pack.py <stock resources.db> <base patches folder> <content packs folder> <new pack folder>` (the base patches of `release/content.tsv`, `~/.cache/skhid-release/patches`: patch 14 holds 510 `forward_base.ps` programs). |
| `god_rays_pack.py` | The live `god_rays.ps` (three-maps-021-lighting's, a falloff for each weather marker) with its reads of the mask only where the falloff leaves something of them, by its bytecode. Build with `tools/dev python3 srp-026g/shaders/god_rays_pack.py <three-maps-021-lighting pack folder> <new pack folder>`. |
| `unmarked_pack.py`, `unmarked.py` | `three-maps-021-lighting`'s atmosphere on geometry, sky and clouds, which ask for 18 weather markers on every pixel, with one test ahead of them: a weather without a marker goes straight to the game's own instructions, which stay token for token. `unmarked.py` also serves `post_blend_pack.py`. Build with `tools/dev python3 srp-026g/shaders/unmarked_pack.py <three-maps-021-lighting pack folder> <new pack folder>`. |
| `sm_4_0/present.ps`, `present_pack.py` | Present the 3D scene at window resolution before the HUD. Build with `tools/dev python3 srp-026g/shaders/present_pack.py <stock resources.db> <new pack folder>`. |
| `water_light_pack.py` | exe patch 635's water in a mission's light: every `forward_water` program again with `srp_water_light`, edited in its bytecode and shown by the disassembler to differ by three multiplications. Build the pack `water-light` with `python srp-026g/shaders/water_light_pack.py <stock resources.db> <new pack folder>`. |
| `sm_4_0/hiz_copy_scene_depth.ps`, `sm_4_0/hiz_downsample_depth.ps`, `sm_4_0/hiz_fill_culling_results_buffer.ps`, `hiz_pack.py` | the hi-Z occlusion with exe patch 392 (renderer-026g.md 5.7): the depth levels (R16G16B16A16_FLOAT with the patch) keep the nearest depth and how far apart neighbouring depths are beside the farthest, and the test keeps the shipped one for the camera the depth was drawn with and says of a hidden bound how far the camera may step, toward each quadrant its occluders may come from, with it still hidden. Written over the game's programs (the test's shipped part rewritten from its blob); build the pack `hiz-travel` with `tools/dev python3 srp-026g/shaders/hiz_pack.py <stock resources.db> <new pack folder>`. |
| `sm_4_0/sun_shadow.ps`, `sun_pack.py` | the sun's shadow on the screen, all 32 permutations (renderer-026g.md 4.6): a tent filter of whole texels in place of the game's turned Poisson disc, and a cascade's rim mixed with the next cascade (exe patch 341). Written over the game's program; build the pack `sun-shadow` with `tools/dev python3 srp-026g/shaders/sun_pack.py <stock resources.db> <new pack folder>` (`/D SRP_SHOW=1` or `2` after them for a local look at the cascades or the rims). |
| `stock/sm_4_0/complex_post_process_blend.ps` and the headers beside it, `post_blend_pack.py` | the post blend (tone curve, grading, vignette; renderer-026g.md 10), the game's own source: it rebuilds the 12 shipped programs byte for byte. With `/D SRP_VIGNETTE_BRANCH=1` the vignette is jumped over while its power is 0: the pack `post-blend` (below). |
| `stock/sm_4_0/bloom_combine.ps`, `bloom_combine_pack.py`, `bloom_combine_proof.py` | the bloom combine (renderer-026g.md 10, step 3), the game's own source: it rebuilds the 2 shipped programs byte for byte. With `/D SRP_BLOOM_NO_ARRAY=1` the six-level program picks its levels by comparison, without indexable temps: the pack `bloom-combine` (below). |
| `stock/sm_4_0/subsurface_scattering.ps` and the headers it includes (`parallel_light.h`, `brdf.h`, `material.h`, the vertex input headers), `skin_scattering_pack.py`, `skin_scattering_proof.py` | the skin's screen-space scattering, the game's own source: it rebuilds the 34 shipped programs byte for byte. With `/D SRP_CONST_SKIN_TABLE=1` its 16 Poisson directions are constants: the pack `skin-scattering` (below). |
| `sm_4_0/filmic_curve.h`, `sm_4_0/filmic_colour.h`, `sm_4_0/filmic_histogram.ps`, `filmic_meter_pack.py`, `filmic_colour_proof.py` | Tone mapping on Filmic: the pack `filmic-meter`, compiled from the post blend above with `/D SRP_FILMIC=1`, and what its curve does to colour (below). Build with `tools/dev python3 srp-026g/shaders/filmic_meter_pack.py <three-maps-021-lighting pack folder> <new pack folder>`. |
| `stock/sm_4_0/apply_distortion.ps`, `distortion_pack.py` | the distortion's apply (slot 19), the game's own source: it rebuilds the shipped program byte for byte. With `/D SRP_BEHIND_ONLY=1` a pixel whose offset ends on something in front of the distortion (the held gun) takes the longest that ends behind it of the offset turned a quarter either way on the screen, turned round, and half and a quarter of it either way, where the stock program drew it unbent: the pack `distortion-behind` (below). |
| `stock/sm_4_0/vertex_base.vs`, `vertex_base_z_shifted.vs`, `vertex_base_unwrap.vs`, `vertex_base_bake_decal_occlusion.vs`, `vertex_base_shadow_batched.vs`, `vertex_base_offscreen_particle_lighting.vs`, `forward_sky.vs` and the vertex input headers, `skinned_vertex_pack.py`, `skinned_vertex_proof.py` | the vertex programs of every mesh kind, the game's own source: they rebuild the 735 shipped programs byte for byte. With `/D SRP_CONST_BONE_TABLES=1` the skinned ones read their bone tables from a constant buffer: the pack `skinned-vertex` (below). |

## Reference build

The reference build reconstructs all 286 shipped 0.26g families in `stock/sm_4_0/`. All
14,745 DXBC containers match byte for byte, including signatures, reflection, instructions,
statistics and checksums. The include records in the game resource are outside this comparison.
This is reconstructed source. Different HLSL can generate the same bytecode.

| How the match was obtained | Permutations |
|---|---:|
| Directly from the pinned fxc | 14,635 |
| After nine explicit SM4 instruction schedules in seven families | 110 |

Run `tools/check shader-recovery` or
`tools/dev python3 srp-026g/shaders/recover.py verify <stock resources.db>`. The verifier
uses the archive's names and masks to select compiler defines and compares each complete
result with the corresponding program. A cold run compiles every key. The compiler cache
is shared between worktrees and keyed by the compiler, options, source and includes.

[The family table](families.tsv) records **direct compiler** results. `recover.py check`,
`vary` and `tables` also report direct results. Only `verify` applies
[the explicit schedules](stock_schedule.py). These preserve register choices, instruction
order and some arithmetic that fxc otherwise rearranges. They are confined to the reference
comparison. Pack builders use their own checks against what 0.26g actually mounts.

See [the recovery notes](recovery-notes.md) for reproduction commands, the per-family derivations
and the 0.21d comparison overlay. The overlay supplies reference material for 0.26g.
The [shader survey](../docs/notes/shaders-026g.md) maps the families to frame stages
and identifies where installed programs differ from stock.

## Grenade smoke close to the camera

The pack `smoke-near@2` adds a single program, `grenade_smoke_near.ps`.
Build it in a new directory from the listed `glass-layer@2` pack. With
`SKHID_PACKS_DIR` pointing to the release packs, the commands are

```sh
tools/dev python3 srp-026g/shaders/smoke_near_pack.py "$SKHID_PACKS_DIR/glass-layer-2" "$SKHID_PACKS_DIR/smoke-near-2"
tools/check smoke-near
```

The check can run on its own with the pack already present. It rebuilds
the program in a temporary directory, compares it with the installed pack
and checks the manifest hash. The input is the `forward_base.ps` sprite
permutation from revision 116 with the glass test and weather handling
already in place. The only instruction operand changed is the multiplier
of view depth for the camera fade. At 1 m the factor rises from 0.253
to 0.946. The 3.99 slope of the scene-depth fade stays the same.

`grenade-smoke-order-1.json` selects that program through patch 221 for
the grey and green grenade materials. The check applies the edit to the
result of `lit-smoke-1.json` and verifies both emitter sets, the two
shader overrides and every other field in the materials. See the
[renderer notes](../docs/notes/renderer-026g.md#grenades-in-shadow-and-in-front-of-anomaly-smoke).

## Lit particle frame blending

```
tools/dev python3 srp-026g/shaders/lit_subuv_pack.py <stock db> <forward-effects pack> <new pack folder>
```

The live `offscreen_particle_lighting.ps` mask in 0.26g comes from `forward-effects@1`.
Of its 17,280 keys, 1,152 request sub-UVs with vertex type 8. The 64 with no material
texture need no change. Of all 1,152, only 288 still use a program found in the stock
archive. The builder therefore starts from the actual installed DXBC and binds each
replacement to the SHA-256 of that resource. Run `tools/check lit-subuv` to rebuild it.

`render_subuv_sprites` (0x1674B0) loads the two frame indices at 0x1675DD and
0x1675F6. It gets a fractional weight at 0x16773F, recomputing it from lifetime for
method 3 at 0x167759..0x1677EB. Each vertex receives the weight and second atlas UV
in `blend_tc` (0x1642A3..0x1642C2). The vertex shader passes it through to TEXCOORD8.
As in `material.h`'s unlit `blend_subuv_sample`, x is the weight and yz the second UV.

For base colour, packed normal and transparency, keep each texture's sampler, channels
and first lookup. Carry any UV distortion across to the next cell. Compute its gradients
before branching and fetch the second texel only for a nonzero saturated weight. Blend
before reconstructing the normal and before lighting, opacity and fog. At zero weight
the first sample passes through without arithmetic. The cost is three more temporaries,
gradients and up to three additional texture reads at a fractional frame.

The mounted content audit found five lit LinearSmooth actions, four splash billboards
in `particles/fx/material_hits/blod` and the emitter in `particles/fx/material_hits/plastic`.
The ordinary smoke grenade does not request this mode. Check those material hits in motion
at low and high particle quality, especially atlas borders and cutout transparency.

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
it, and each shadowed 0.21 body (currently edited as 0.21d bytecode) gets the same test around its shadow
lookup, at the instructions the builder pins by the body's hash. The builder writes a program only
when `light_skip_proof.py` shows it equal to the installed one: both run symbolically, every path;
with the test true the same expressions, with it false the old outputs with each `0 * factor`
taken as the 0, the factor finite and not negative whatever its inputs. See
[renderer-026g.md 4.4](../docs/notes/renderer-026g.md#44-the-light-shaders-point_light_accumulatorps-spot_light_accumulatorps).

## Eye adaptation

```
tools/dev python3 srp-026g/shaders/eye_adaptation_pack.py <three-maps-021-lighting folder> <new pack folder>
```

This one-pixel shader replaces the installed eye program on every map. Preserve
the six scene profiles in `three-maps-021-lighting@29` when updating the source.
The builder pins the input program. Run `tools/check eye-adaptation` and
`tools/check eye-clock` for the shader and its time input. See
[the frame clock](../docs/notes/renderer-026g.md#eye-adaptation-and-frame-time-4281).

## The post blend (`stock/sm_4_0/`, `post_blend_pack.py`)

Compile a stock source as it is to compare it to the shipped program. A Skhid change goes
behind a define in the same file to keep one source for both builds. Every post blend
permutation matches stock directly with the define off.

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

### A single luminance read

`luminance_load_pack.py <lighting pack> <post-blend pack> <output>` builds
`luminance-load` over the two listed inputs. The renderer creates target 60 as a
1×1 RGBA32F texture (0x163ad7..0x163ae8). Read the one texel at mip zero with
`ld` before testing the marker in `cb1[18].w`. The same value used to come
from a filtered centre sample in each of 7 or 28 alternatives. Only one
alternative runs for a given pixel. The two bokeh programs have a single
sample and keep its location.

The marker tests use `r2.x` and the four local vignettes use `r1.zw` as
scratch. The mean in `r1.x` survives both until the original `max` reads it.
The builder checks those paths and keeps every curve, binding and signature.
It is not listed: `post-blend@3` (one marker question ahead of the curves) replaces the same
twelve programs, and this pack was built over `post-blend@2`. It needs a version built over
the listed one.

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
(the static meshes in another layout: `STATIC_MESH_VERTEX_INPUT_SHADOW_BATCHED`). The offscreen particle
lighting family adds 480 keys, with separate light and quality slots, and `forward_sky.vs`
another 15. All 735 shipped permutations of the seven rebuild byte for byte. Only types 3 to 6
change with the switch. In particular the 64 lighting overrides in `three-maps-021-lighting@29`
are types 7 and 8. The 132 additional keys have just four distinct programs, shared with the
skinned mesh path. No count of real draws using those keys is available.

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

The outputs are the same, shown twice for each of the pack's 180 programs against the one it replaces:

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
  tag. All 180 pairs write the same bits. A table value changed by one unit in the last place is found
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
| `vertex_base_offscreen_particle_lighting.vs` (128 skinned programs), `forward_sky.vs` (4) | the stock ones, with the tables | the stock include records with the DXBC compiled with the define |
| `vertex_base_z_shifted.vs` under the keys with displacement (4 skinned programs) | `forward-effects`' (0.44a5's bytecode) | no: no source |

```
tools/dev python3 srp-026g/shaders/skinned_vertex_pack.py <stock resources.db> <weapon-decal-uv pack folder> <new pack folder>
```

compiles the seven sources as stock, stops unless all 735 programs are the shipped bytecode, then
builds the pack `skinned-vertex` (`tools/check skinned-vertex` does both, compares with the listed
pack and runs the pairs). Its operations name `weapon-decal-uv`'s programs by hash: a version of that
pack that changes them stops `release/build` until this pack is built again over it, as a new
version.

## The bloom combine (`stock/sm_4_0/bloom_combine.ps`, `bloom_combine_pack.py`)

The six-level program (`CONFIG_TDIFFUSE=1`) reads the lens dirt as a position over the six bloom
levels and averages three blends of neighbouring levels (at the position, one below, one above). It
keeps the levels in a local array read at computed indices, through a helper that takes the array by
value: the shipped bytecode stores the six texture reads into three indexable temps (18 stores) and
reads them back six times, 24 of its 53 instructions on every pixel.

With `/D SRP_BLOOM_NO_ARRAY=1` a level is picked by comparison: one `ieq` of the index with 1 to 4 and
five `movc` for each of the four indices. The bytecode has no indexable temp: 53 instructions still
(24 `ieq` and `movc` for the 24 array ones), 11 temps for 6. The picture is the same:

- the seven texture reads are the shipped ones: the same texture, sampler and coordinates, the levels
  at level 0, the lens dirt with the pixel's gradients; neither program has flow control;
- the position, the four indices (`round_ni`, `max` 0, `min` 5, `ftoi`), the fraction, the three
  blends (`add`, `mad`), the two sums and the `mul` by 1/3 are the same instructions on the same
  operands in the same order (the define also swaps the sum's first two terms in the source: fxc then
  gives each `add` its operands as the shipped program has them);
- an index is `ftoi(min(max(x, 0), 5))`: 0 to 5 whatever the lens dirt holds (`max` gives 0 for a
  NaN), so the shipped program never reads outside its arrays, and the comparison picks the element
  the indexed read picks.

`bloom_combine_proof.py <old blob> <new blob>` shows it from the two bytecodes: it runs both
symbolically and, for each of the 6^4 values of the four indices, needs the outputs to be the same
expressions. The builder writes no program it cannot show.

| Permutation | Live program | In the pack |
|---|---|---|
| six levels and the lens dirt (`_____1...`), the one the captured frames draw | the stock one | the stock include records with the DXBC compiled with the define |
| three fixed levels (`_____0...`) | the stock one | no: it has no array, and the define does not change its bytecode |

Vostok Radar Station (v0.11)'s weathers draw 0.11e's combine instead (`v011w/bloom_combine.ps`, exe
patch 350): five levels added, no array, not changed here.

```
tools/dev python3 srp-026g/shaders/bloom_combine_pack.py <stock resources.db> <new pack folder>
```

compiles the source as stock, stops unless both programs are the shipped bytecode, then builds the
pack `bloom-combine` (`tools/check bloom-combine` does both and compares with the listed pack).

## The skin's scattering (`stock/sm_4_0/subsurface_scattering.ps`, `skin_scattering_pack.py`)

The composition stage draws, after its own full-screen pass, every visible model surface whose material's
`g_stage` effect sets `use_subsurface_scattering` (skin) once more with this family, over the
lit frame: `stage_composition::execute` (0x1A8170) calls `gather_subsurface_scattering_models` (0x1A78D0,
which keeps the surfaces whose material effects have the byte at +2 set) and `render_models` (0x1A7950)
on every frame the stage runs, under no graphics setting of its own. A pixel takes 16 Poisson directions
at three radii: 240 texture reads in a `[loop]` of 16 turns, 246 to 248 in all.

The table of directions is `static float2`, not `const`, and the loop reads it by its counter, so fxc
keeps it in an indexable temp: every pixel stores the 16 directions before the loop and copies one out
each turn. With `/D SRP_CONST_SKIN_TABLE=1` it is `static const`: the same 32 floats in the program's
immediate constant buffer, nothing stored, each read an operand of the product that used it.
Instructions run a pixel: 1911 to 1928 before, 1879 to 1896 after (16 stores and 16 copies fewer of
about 1900; the texture reads are the cost and do not change).

No pack and no patch replaces the family: the stock programs are the live ones.

| Programs | In the pack |
|---|---|
| 30: every vertex type but 12 | the stock include records with the DXBC compiled with the define |
| 4: vertex type 12 (the post-process quad; no skin is drawn with it), each map switch | no: as shipped (below) |

The picture is the same, shown three times for each of the pack's 30 programs against the stock one:

- **The lists** (`skin_scattering_proof.py`). Without the old program's 16 stores and the `mov` that
  reads the temp, both are the same operations in the same order: fxc moved nothing. The table is read
  only in the two products that scale it (by 0.8 and 0.16, and by 0.08), `mul r, table, literal` now
  `mul r, literal, icb[i]`. In 25 programs every other instruction is the same tokens; in 5 (vertex
  types 0, 1, 10, 13 and 14 with the thickness map and no mask) fxc numbered registers differently in
  54 instructions (`r4` and `r5` change places in the loop).
- **The values** (`skin_scattering_proof.py`). Both are run from their bytecode, symbolically. The loop's
  counter starts at a literal 0 and meets only literals (`iadd 1`, `ige 16`), so the run takes its 16
  turns and every read of the table has a known index, 0 to 15: never outside the table (where an
  indexable temp's read is undefined and a constant buffer's is 0: the Direct3D 11.3 functional
  specification, 7.3 and 7.5). A read is the entry's 32 bits, the
  old program's from the literal it stored, the new one's from the constant buffer's row; the stored
  table is those rows bit for bit. Every output component is then the same expression, with one thing
  taken as equal: a product with its operands in the other order. The texture reads are the same list
  in the same order: the same texture, sampler, coordinates and level in the same turn, none with
  screen derivatives inside the loop. The reflection, signatures and the other declarations are the same
  bytes. The builder writes no program without both comparisons.
- **The draw** (`tools/checks/skin_scattering.c`). Both draw the same six frames into a 96 x 96 float
  target: random vertex attributes, constants and nine textures with their mips; a depth texture with
  bands where neighbouring texels are within 0.01, within 5 and further apart (the three cases of the
  tap's depth test); view depths far, near and negative; point then trilinear samplers. Twice: on Wine's
  Direct3D 11 over OpenGL (llvmpipe), and on the DXVK players' games load with the Vulkan renderer
  (the pinned 32-bit DLLs) over Vulkan (lavapipe). 30 pairs, 6,635,520 floats, the same bits on both.
  A table value changed by one unit in the last place is reported by both (tried by hand, entry 15).

The four programs of vertex type 12 are left as shipped. Their taps' scale is a constant there, and fxc
multiplies the table by `screen_res.zw` first, then by a literal (6.4, 1.28, 0.64). The two comparisons
above accept them, and DXVK draws the same bits with both (all 34 pairs, by hand, with the release's
64-bit build). Wine's OpenGL path does not: about 7,000 of a frame's 36,864 floats differ with the
trilinear sampler, none with the point one. The GLSL Wine writes carries no `precise` on these
statements; the old program's table is literals in it and the new one's an array of uniforms, so only
the old program gives Mesa two constants to fold in `(direction * screen_res) * 6.4` (read in the
GLSL; Mesa's compiler was not looked into). The new program's output is the one near DXVK's there (263
floats of a frame apart, the old one 6,928; with the point sampler both 275). A device that keeps the
bytecode's order of operations draws the same with both; one that regroups products may not, so those
four stay. In the other 30 the table meets literals only: that product is the same float whether a
compiler folds it or a pixel computes it.

```
tools/dev python3 srp-026g/shaders/skin_scattering_pack.py <stock resources.db> <new pack folder>
```

compiles the source as stock, stops unless all 34 programs are the shipped bytecode, then builds the
pack `skin-scattering` (`tools/check skin-scattering` does that, compares with the listed pack and
draws the pairs).
## The distortion's apply (`stock/sm_4_0/apply_distortion.ps`, `distortion_pack.py`)

Slot 19 reads the frame through the offsets the distortion surfaces wrote in slot 3, each scaled by
the distortion mask (1 where a distortion surface passed the depth test) read at the offset's end.
A pixel beside something in front of the distortion, whose offset ends on it, is drawn unbent: round
the held gun, aimed at an anomaly, a band of sharp scene as wide as the offset with the gun's edges
(#4496; `../docs/notes/renderer-026g.md` 9.2). With `/D SRP_BEHIND_ONLY=1` such a pixel takes the
longest, each scaled by the mask at its own end, of: the offset turned a quarter either way on the
screen, turned round, and half and a quarter of it either way; of equal ones the first. The turned
ones run along the edge of what is in front, so the band shows the scene beside it; turned round
alone, it showed what lies farther out, a darker halo beside a rock on Fort. A pixel whose own offset
is 0 (the gun, anything else in front, the world outside the distortion) is read where it is, as
before; the reticle is drawn after the pass (patch 386).

```
tools/dev python3 srp-026g/shaders/distortion_pack.py <stock resources.db> <new pack folder>
```

compiles the source as stock, stops unless it is the shipped bytecode, then builds the pack
`distortion-behind`: the stock include records with the DXBC compiled with the define
(`tools/check distortion-behind` does both and compares with the listed pack).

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

## Sharing the calculation across eighteen weather profiles

`weather_share_pack.py` builds `weather-share` from the listed lighting, forward
fog, forward effects, point light faces and light skip folders (in that order)
and a new output folder. It works on the programs after the other adapters
so their markers, early exits and native fallbacks are all present. Run
`tools/check weather-share` to rebuild from that stack and compare every file.

All 18 markers are finite numbers below −32000. One comparison skips the
lookup for ordinary scenes. Keep the first profile in its original place,
then split the remaining 17 by their median at each step. Even the last
candidate must compare equal. This bounds the search without accepting
nearby values, including non-integral ones.

Forward fog compares into the profile register's W component. On a hit, a
move supplies the profile's colour and positive infinity in W. On a miss,
the last comparison leaves W zero. Select the shared fog calculation or
the native block by that same component. For local lights the shared
calculation still returns before the native code.

The builder requires eighteen token-identical bodies in each input program.
It interprets the emitted selector at every comparison boundary, in each
open interval including both exterior ones, and at NaN. It verifies the
scratch value and colour against the old marker table. This removes
25,986,664 bytes from 1,144 distinct forward programs and 849,312 from
12 distinct light programs, counting uncompressed bytecode once per input
program. It updates instruction, temporary and texture counters. Other
compiler estimates in STAT remain the estimates the original adapters
preserved.
## Skipping inactive water shadow maps

With `SRP_SKIP_OUTSIDE_WATER_SHADOWS`, test each projected receiver before sampling the map. A miss supplies 1. The four factors are still multiplied from cascade 0 through 3 in that order. `SampleCmpLevelZero` needs no implicit derivatives, so a lane can skip its reads even when its neighbour samples. This retains the existing multiplication of two penumbras in an overlap.

`water_shadow_pack.py --pack water-skip <stock resources.db> <lighting pack> <new directory>` builds `water-skip`. It first compares every quality-3 program with the shipped DXBC. Shading quality 0 and the separate water family for 0.69 scenes stay as installed.

For the eight static-mesh programs, the lighting adapter replaces the final 56 instructions before the return. The builder checks the native prefix against the installed one and requires the new compile to have the identical 57-instruction suffix. Keep the four registers reserved by the adapter, the original weather selector and both fog paths, including the native fallback. Run `tools/check water-skip` to rebuild and compare all 60 resources.
### Rain on sheltered water (#4376)

`water_shadow_pack.py --pack water-rain <stock resources.db> <three-maps-021-lighting folder> --under <water-skip folder> <out>`
builds `water-rain@2` for the 60 shading-quality-3 programs, over `water-skip@1`: compiled with
both defines. In
`forward_water.ps`, `SRP_WATER_SKIP_SHELTER` tests the projected point before
reading the rain shadow map. Points on the border still sample. Only a
positive rain contribution reads the ring volume. Both kinds of sample
use explicit level zero so the branches need no neighbouring derivatives.

The eight installed static programs keep the lighting pack's fog selection.
The builder checks the native fog code, scratch registers, input and output
signatures and reflection before replacing any of them. Run
`tools/check water-rain` to rebuild from the two pinned inputs.
This proposal overlaps the water shadow alternatives in #4322. Rebuild
one combined pack if choosing both changes.
### Dropping the secondary terrain detail (#4320)

`terrain_detail_pack.py <stock resources.db> <out>` builds
`terrain-detail@1` from all 60 stock permutations with
`SRP_TERRAIN_SINGLE_DETAIL=1`. Run `tools/check terrain-detail`. Each
program loses exactly one sample. Height textures, when used, move down
one slot. They still bind by name. When there are no heights the base
sampler goes away as well.

This can change stored bytes. The eleven stock material instances with
`texture_detail_1` have an empty string. The terrain effect passes it to
`set_texture` at 0x1E5159, where the empty name selects `editor/default`
at 0x3D98F9. The contribution therefore need not be zero. The first map's
green also sets smoothness and specular scale. Inspect both albedo and
surface parameters when comparing. On the averaging blend, two texels
can average to an exact half-step, so even a very small term can shift
many pixels by one step.
### Steep parallax on opaque surfaces (#4319)

`parallax_near_pack.py <stock resources.db> <v021d-vertex-blend-parallax folder> <out>`
builds `parallax-near@1` with `SRP_NEAR_PARALLAX=1`. Run
`tools/check parallax-near`. Of the 136 quality-3 parallax programs, 20
use the post-process layout with a constant zero view position. Of the
other 116, 48 can discard a pixel. Leave those 68 programs as shipped.
The pack changes the remaining 68, including eight with the earlier
linear blend override.

At view z >= 20 m the stock shader drops the result. Move the entire
march inside that test. Use a loop with the same 25-step cap and
the original UV gradients for every height read. This changes filtering
nearby. The compiler can sink derivatives inside the distance branch, so
test the widths for finiteness in the condition and check the emitted
program. The decal layout has constant UVs and needs no derivative
instructions.

Changing the height LOD can change the lookup in a cutout's alpha
texture. An initial build including the cutouts changed four coverage
decisions in 147,456 close-up test pixels on a GPU. The builder excludes
both cutout techniques and checks for discard instructions.
### Local lights at the edge of their range (#4282)

`light_range_pack.py <stock resources.db> <the folders of its LAYERS> <out>`
builds `light-range@2`, over light-direction (see "Packs built over packs"). Run `tools/check light-range`. The point, spot,
plane spot, box and capsule programs compute
`x = 1 - min(distance² / range², 1)` from the closest point on the
shape. Where x is zero, keep that zero. Where x is positive, compute
`x^light_attenuation_power` without the 0.001 floor. Branch before
the logarithm so a zero power is well-defined at the boundary too.

The builder matches just that SM4 expression in every installed body.
There are 19 per point and spot program including the native fallback
and one per program for the other three shapes. The cone, face test,
shadow and SSDO code stay in place. Now that fully attenuated light
contributes exactly zero, the existing skip can bypass more samples.
### Rain resolve (#4312)

`rain_composition_pack.py <stock resources.db> <three-maps-021-lighting folder> <srgb-albedo folder> <out>`
builds `rain-composition@2` for the 64 composition programs, over srgb-albedo. Run
`tools/check rain-composition`.

The Fresnel value comes from an RGBA8 UNORM channel. At its largest,
`330 * Fresnel - 500` is still -170. The saturated value is therefore
zero, as is its product with the gloss mask. The builder checks the
five instructions ending in `lerp(0.1, 1, wet)` and replaces them with
the constant 0.1. Retain the multiply by five and the final shadow
interpolation in the same order. The four programs adapted by the
lighting pack still use 0.70 under cover with marker 32919, 0.85 otherwise.
### Static mesh detail and normal masks (#4311)

`static_detail_pack.py <stock resources.db> <v021d-vertex-blend folder> <v021d-vertex-alpha folder> <out>`
builds `static-detail@1` with `SRP_STATIC_DETAIL_UV=1`. Run
`tools/check static-detail`. In the G-buffer, a static vertex now supplies
the mesh UV to the detail texture, which applies `ditail_texture_tile`,
and to the normal blend mask, which uses that UV directly.

The 36 colour and 24 normal-mask permutations do not overlap. On 40
programs with material selectors, the only native changes are one sample
and, for colour, one multiply. Check those exact instruction boundaries
and put the change inside the installed program. Its extra vertex blend
and painted-alpha cases, vertex declarations and scratch space stay in
place. The detail tile's reflection entry now reports it as used.

In the stock database, the material switches are `use_tditail_diffuse`
and `use_alphablended_normal` in the G-buffer effect. 20 and five static
materials set them respectively. Eight of the first set and all five of
the second are named in model settings. Inspect the School basement,
fruit tree leaves, birch and willow bark with this change. A uniform
alpha in the mask still gives a uniform blend.
## Share the composition view direction (#4276)

`composition_view_pack.py <stock resources.db> <three-maps-021-lighting folder> <out>`
builds `composition-view`. `tools/check composition-view` rebuilds and compares it.
Of the 64 composition keys, this changes the 16 with the sun and the final
specular tint, including all four from the weather pack.

The tint needs the direction even on shadowed pixels. Its register is free
after the sun visibility read. Compute the direction there and let the sun use
its negative. Keep the reciprocal length for the older profiles' fused
half-vector calculation. The native sun previously used a division by the
length, with 1e-5 as its minimum. Apply the same guard to the squared length
before the reciprocal square root. Positive scene depths exceed the guard.
Expect rounding differences, especially at narrow highlights. No sampler,
constant or temporary is added. Rebuild together with any other composition
edits before selecting both.
## Point and spot light direction (#4276)

`light_direction_pack.py <three-maps-021-lighting folder> <light-skip folder> <out>`
builds `light-direction`. `tools/check light-direction` rebuilds and compares it.
The 12 point programs with a shadow or SSDO and all 16 spot programs use
`SRP_SHARE_DIRECTION` in the native 0.26g path. The earlier weather programs,
the point face test and the skip of reads for unlit pixels stay in place.

The compiler already shares the normalized direction between the SSDO and
shadow offset. Use the same reciprocal square root and multiply in the BRDF
and its negative for the spotlight cone. This saves two to three instructions
for a point and five to seven for a spot. It changes rounding, so check narrow
lights and highlights before selecting it. The builder checks the old native
body and the interface of the replacement before changing the tail.
## Forward opacity (#4323)

`forward_alpha_pack.py <v021d-forward-fog folder> <out>` builds `forward-alpha`.
`tools/check forward-alpha` rebuilds and compares it. In 840 programs of
`forward_lighting.ps`, take the saturated vertex alpha directly. Leave the
soft edge, transparency and fog factors as they are. Vertex input 12
already had a constant term, so those 60 stock programs stay as they are.

This removes the second Fresnel calculation weighted by 0.000001, after
the light colour is complete. It saves 18 or 19 instructions. The builder
matches the opacity multiply-add separately from the BRDF guards that use
the same number. It marks all components written by the removed expression
as undefined and checks the rest of each program through all 19 fog paths.
The source RGB stays the same. Expect occasional rounding differences on
an HDR target that uses source alpha in its blend.
## Stable sun shadows on forward-lit surfaces (#4321)

`forward_shadow_pack.py <stock resources.db> <v021d-forward-fog folder> <out>`
builds `forward-shadow`. `tools/check forward-shadow` rebuilds and compares it.
Shadows High and Ultra use the four comparison taps of qualities 0 and 1
at the corresponding scale. The centre follows the projected position
without rotating a single offset by a hash of the coordinate. The cascade
order, receiver offset and choices for the other lights stay as they are.

For each of 450 keys the builder compiles `forward_lighting.ps` as shipped
and with `SRP_STATIC_FORWARD_PCF`. The two results have to match the high
and corresponding lower quality programs exactly. The installed lower
quality program then provides the ready-made combination with the same
weather profiles for 420 keys. The builder checks the interface and keeps
each destination's own include records.
## Lit particle shadows (#4321)

`particle_shadow_pack.py <forward-effects-1> <lit-subuv-2> <out>` produces `particle-shadow@2`
from the installed extended particle programs (lit-subuv's where it replaces them). At High and Ultra, keep
the projection centred on the receiver in all three cascades. Use a
fixed square of comparisons in the first two, with the corresponding
lower-quality offsets in texels, and the original single comparison in
the third. Leave local light sampling alone.

`tools/check particle-shadow` rebuilds all 540 changed keys. In a moving
view check the width of a shadow on translucent debris and the change
between cascades. This pack also writes keys used by the lit SubUV trial.
Rebuild the two together before selecting both.
## Normal decode (#4275)

`normal_decode_pack.py <stock resources.db> <the folders of its LAYERS> <out>`
produces `normal-decode@3` from the installed deferred programs: every pack
before it that changes them, in release/content.tsv's order
(tools/checks/normal_decode.sh passes them).
`tools/check normal-decode` checks the result.

The Lambert reconstruction has unit length up to float rounding **inside**
the encoding disc. For example, at (0,0) its squared length is 17. On
the rim, rounding a valid pair into RG16F can also put it outside. Use
the uncorrected normal where 1 >= z, the original normalize and clamp
otherwise. The test is written that way round for NaN: a NaN fails every
comparison, so a NaN normal takes the original path, whose clamps make it
-1s, as the stock programs draw it (@1 tested z > 1, which sent NaN down the
unclamped path: in the game, map 81's lamp-lit shade under the tanks came
out about half a level brighter than the release). The 1,050 complete
sequences include each weather arm and each of four reads in skin
scattering. Exclude shorter forms without the final clamp and SSDO's split
normalization. Rebase other changes to the same programs together.

## Specular AA (#4288)

`specular_aa_pack.py <stock resources.db> <folders in LAYERS order> <out>`
produces `specular-aa@4`. Its two new families use the original masks and
the final programs of fifteen overlays (srgb-albedo's among them: the normal
is o1). New files omit source include records.
The ordinary families stay in place. After material overrides patch 438
uses the switchable versions for both shader request and pass creation.
Apply changes `srp_specular_aa` for the next view without loading a
different program. The default is off.

The compiler's final full-precision normal and material writes are each
unconditional. Keep the normal and material y for the derivative filter.
Every other output, input signature and existing resource slot stays as
it was. 1,888 constant-normal keys use their exact original DXBC. The
other 7,230 have two extra temporaries and 20 extra instructions. A new
16-byte constant buffer in the next free slot holds the scalar
`srp_gloss_filter`. The draw-uniform branch skips the derivatives and
copies the original material channel when disabled. In the enabled case
the floor is identical to version 1. The filter adds a binding and an
extra move and branch even to draws where the player leaves it off.
The aggregate DXBC size for all 9,118 keys is 47,440,392 bytes, up
1,417,924 from version 1. The 1,738 distinct programs account for
9,877,220 bytes, up 261,036. These are bytecode sizes on disk.
The buffer's reflection rows sit where fxc writes them. The game reads
them through D3DReflect, and Wine's faults on tables appended after the
compiler's name (version 2, never listed, did that).
`tools/check specular-aa` rebuilds all 9,118 keys and both mask entries.
A change to either underlying family needs a rebuild of this pack too.

`wet_gloss_pack.py <stock resources.db> <v021d-renderer pack folder> <out>`
produces `wet-gloss@1`: the two wet-pass programs (`wet_surface.ps` and
the 0.21 maps' `wet_surface_v021d.ps`) with a roughness floor from the
normals of neighbouring pixels behind the same `srp_gloss_filter` buffer
(#4466; renderer-026g.md, "The wet pass"). Each gains five reads of the
normal target at texel offsets, five temporaries and 58 instructions, 54
of them inside the branch; the wet roughness goes to a temporary and the
branch's other arm writes it as it was. A pack that replaces
`wet_surface.ps` (a draft does) needs this one rebuilt over its program.
`tools/check wet-gloss` rebuilds both.

## Wide bloom (#4289)

`tools/dev python3 srp-026g/shaders/wide_bloom_pack.py <new folder>`
builds `wide-bloom@1`. Its five new SM4 families are only requested
with the startup switch enabled. The existing gather, blur and
combine shaders stay in the archive. See renderer-026g.md section 10
for the draw order and the flare and lens mask gates.

At odd dimensions, a reduction can sample exactly at a texel centre.
A pattern with only even/even and odd/odd offsets then misses single
lights on the other two parities. The diamond in `wide_bloom.ps`
puts a quarter of its weight on each of the four parities. The
first level reweights by luminance, bounded to 15/16 through 1.
Each filter normalizes its weights. That preserves a uniform input.
An isolated bright pixel can still lose energy, particularly with odd
sizes, half-float stores and lens dirt.
## The motion pass's programs (#4532)

`tools/dev python3 srp-026g/shaders/motion_vectors_pack.py <stock resources.db> <v021d-renderer pack folder> <london-v042 pack folder> <new pack folder>`
builds `motion-vectors@2` for exe patch 450 (renderer-026g.md 10.1, "The motion data"). From the
game's own sources with `/D SRP_MOTION_DATA=1`: the `vertex_base.vs` programs that move a mesh by
the time (grass; statics with `wind_motion` 1 or 2 or a displacement sequence) and the 0.21 maps'
grass program give one more output, the position at the frame before's time and wind in the frame
before's view; `motion_vectors_accumulation.ps` writes the change of uv, the surface's class and
its previous view depth, and gets the programs of the statics' wind and displacement switches,
which the game never compiled. Each replaced program must compile to the installed bytecode
without the define, and a vertex program must be the same bytecode at every level of detail of its
material: the motion pass draws with the G-buffer's program and tests the frame's depth for
equality. London's 0.42 wind programs (`wind_motion` 3, the pack `london-v042`) have no source
here: `motion_vectors_042.py` appends their own position instructions a second time, on the frame
before's wind and time, and proves that this gives the program's own position when the two frames
are one. The instanced one is left as it is.

## The baked shade's programs (patch 446)

Four packs, in the order of `release/content.tsv` ([baked-ao.md](../docs/notes/baked-ao.md) says what each does):

```
tools/dev python3 srp-026g/shaders/surface_id_pack.py <stock resources.db> <content packs folder> <new pack folder>
tools/dev python3 srp-026g/shaders/two_sides_pack.py <stock resources.db> <content packs folder> <new pack folder>
tools/dev python3 srp-026g/shaders/lamp_shadow_pack.py <the packs of the lights' chain, in order, to weather-share> <new pack folder>
tools/dev python3 srp-026g/shaders/baked_ao_pack.py <new pack folder>
```

`surface-id` edits every G-buffer program as the packs before it leave them, `two-sides` the probes' and the ambient
lights', `lamp-shadow` (patch 495, renderer-026g.md 4.4) the point and spot lights': a new version of a pack under
one needs it built again, and the builder says so (its digest of the inputs, or the composer's `base_sha256`).
`surface_id_over_game.py` and `two_sides.py` make the same files over what a game folder mounts, for a local overlay.

## SMAA 1x and SMAA T2x (#4294)

`tools/dev python3 srp-026g/shaders/smaa_pack.py <new folder>`
builds `smaa@8` for the AA choices SMAA 1x and SMAA T2x: @7 without @4's rule for glass on
alternate rows, which the glass layer (#4569) ended. See renderer-026g.md section
10 for the three passes and their targets. SMAA T2x's second sample is the
temporal resolve's (`temporal-aa`). `smaa.nix` pins the
[reference library and its license](https://github.com/iryoku/smaa/tree/71c806a838bdd7d517df19192a20f0c61b3ca29d)
and the two table headers. The builder expands the area and search
tables into 160×560 and 64×16 linear BGRA8 textures with one level.
Their data uses 362,496 bytes before headers and options.

The edges pass approximates display luma with a square root and applies
local contrast adaptation. It explicitly clears non-edges. A step is an
edge from 0.1, or from 0.01 where the view depth (the position target)
says the geometry breaks between the two texels; such an outline skips
the adaptation (#4494, versions 2 and 3). The reference Ultra preset
supplies the horizontal, vertical and diagonal searches and corner
handling. `s_rtlinear` clamps with linear filtering. `s_linear`
wraps here. The last pass reads weights and unblended texels with
integer loads to avoid rounding an untouched R11G11B10 channel on a
linear read. Blend in linear light before the existing gamma pass.
## FXAA pre-sharpen (#4400)

`tools/dev python3 srp-026g/shaders/fxaa_pre_sharpen_pack.py <stock resources.db> <new folder>`
builds `fxaa-pre-sharpen@1` for the one stock key. FXAA first writes
generic0 (rt 55). At 0x1B2D3D the first sharpening technique reads 55
into generic1 (56), the same size (0x1631C8..0x163212).
`fill_surface2` draws a full quad with the target viewport at the
origin. Its vertex shader passes UV through. Each sample centre sits
half a texel from either boundary. All eight offsets of 0.15 texels
therefore pick the centre again with the point sampler
`s_accumulator` (0x15793A..0x1579AB).

The two gradients cancel. The blur uses four corners, four sides at
double weight and the centre four times. Its total coefficient is
16 × 0.083125. Keep the existing net gain of 1.0699 and the sign
of zero from the final subtraction. The second sharpening and gamma
pass still reads 56. This reduction depends on full-size targets and
point sampling. Revisit it if either changes.
## FXAA at screen edges (#4402)

`tools/dev python3 srp-026g/shaders/fxaa_edge_pack.py <stock resources.db> <new folder>`
builds `fxaa-edge@1` from the recovered FXAA input. At 0x1D5AD3
the shader reads generic1 with `s_base`. That sampler wraps across
both axes. Use `s_rtlinear` to clamp the neighbourhood and the search
to the displayed image. Both filters are linear at the only level of
the frame texture. The builder checks every bytecode chunk except the
reflection table, which names the new sampler. The original source
tree stays available for stock verification.
## Opaque reflection misses on High in revision 116 (#4404)

`tools/dev python3 srp-026g/shaders/ssr_hits_pack.py <stock resources.db> <new folder>`
builds `ssr-hits@1` from the two recovered shaders. `tools/check ssr-hits` rebuilds and
compares both programs. The stock compiler warnings in the common headers still apply.

`stage_composition::process_ssr_and_compose_result` (0x1A7E80, called at 0x1A87B3)
uses the effect at +34h. Its techniques 1, 0, 2 and 3 set the stencil from the
grazing-angle mask, draw the reflection and R8 confidence to targets 35 and 37,
blend it into generic1 and add the specular layers to generic0. This runs when
`use_ssr` passes, including Lighting High. Slot 14 draws water separately.

The stock trace accepts its projected endpoint after an early screen exit or
24 unsuccessful steps. Reject both and the case where the ray still covers the
source pixel. Fade hits near the bottom edge too. Premultiply the colour by the
R8 confidence before the linear filter and use the same sampler and coordinates
on the confidence for its denominator. A missed centre returns zero alpha after
the derivatives, preserving the existing specular layer. The 16-tap filter now
has an extra confidence read per tap on a hit. It skips the loop on a miss.

Synthetic floor and ceiling tests on three backends, with an empty sky or a
wall at 14 m, exercised the mask, trace and filter at three sizes including
193 × 131. In the empty scenes no eligible receiver retained a reflection.
This keeps the one-metre depth tolerance, coarse steps, stencil and material
response of the existing effect. The standard path below supersedes these two programs.

## Local highlights and standard reflections on Lighting High

Build the three programs with

```sh
tools/dev python3 srp-026g/shaders/smooth_reflections_pack.py --high-lighting "$SKHID_PACKS_DIR/high-lighting-1"
```

Patch 440 loads `high_light_trace` and `high_light_resolve` for standard
reflections. The trace takes 24 steps and uses the same projection to
reconstruct the receiver and project the ray, including the frame's
subpixel offset. A hit fades near its source and the thickness limit.
The filter reads the receiver's G-buffer normal. It weighs eight neighbours
per ring by depth and normal agreement. At a fractional radius it blends
the two filtered rings. The centre always contributes and an isolated
hit has reduced influence. A centre miss preserves the probe.

Both reflection modes finish with `high_light_compose`. When reflections
are active the engine collects local highlights separately. Scale those
by the material's specular intensity (`t_parameters.w`) exactly once.
The existing probe and sun layer already includes the material response.

`tools/check smooth-reflections` rebuilds both packs and exercises the
compiled shaders on software D3D11. It includes a bright local light over
five specular strengths, a reflected column under the eight TAA offsets
and zero offset, an empty scene, a foreground edge and a lone hit.
`tools/check smooth-reflections-draw` checks that both compiler paths
bind surface parameters only where required and preserve the stencil
and blending of the final draw.

## Smooth reflections on Lighting High (#4292)

`tools/dev python3 srp-026g/shaders/smooth_reflections_pack.py <new folder>`
builds `smooth-reflections@5`. The two sources produce five new SM4 families.
`tools/check smooth-reflections` rebuilds all five, checks the manifest,
and runs the two reduction programs, the mask and the trace on a software
D3D11 device. It checks edge blockers at 191×1079 and traces a smooth
floor with and without a wall and with a narrow post beside the ray.
Patch 440 builds both choices at startup. The mask selects the set for
one render of one view. Apply changes the next mask without a restart.
`tools/check smooth-reflections-draw` covers the native effect, including a
legacy Lighting Ultra config with no override. See renderer-026g.md §6.1
for targets, order and limits. With the option off, Lighting High uses
the standard trace and filter described above.
For #4455 test the actual formats as well as a float reference. Feed
the first pass R32F depths in the range 0.05–1,500 m, including values
immediately below and above half-float boundaries. Try both R11G11B10
and RGBA16F at half size. At every cell the sum of red and green
must equal the smallest source depth rounded down to FP16. Only red is
nonzero after the half-size pass. A zero input stays zero.

For the travel limit, use a smooth horizontal floor 1.6 m below the eye
and a wall at view depth 14 m. At projection scale Y = 1, row centre
`y + 0.5` on the floor should reflect the wall at
`height - (y + 0.5) + height * 1.6 / 14`. Use a 128-pixel-wide strip
with square pixels and count hits on the middle column for masked rays
with at least three pixels of travel. At heights 720, 1080 and 2160 the
six reductions give 317/317, 477/477 and 955/955 on WineD3D, software
DXVK and RTX 3060 Ti DXVK. The first three reductions alone gave 212 of
477 at 1080 and 209 of 955 at 2160. Also try odd heights, a four-pixel
post in front of the wall and a floor without the wall. A ray that misses
must leave the existing specular layer intact.

For #4458 repeat the wall test at full width. At 1919×1079 the last
64-pixel column of cells starts at x = 1792 and ends at x = 1918,
inclusive. Put a nearer occluder in the last column, last row and final
corner in turn. At every level compare the minimum to the source region
extending all the way to the edge. Also test 1632×918 and 1286×724, the
two scaled sizes for 1920×1080.

For #4460 place a vertical post at depth 0.75 m in column 110. The
wall should still reflect on the floor in columns 64 through 95. These
rays run parallel to the post. They share its 64-pixel cell but stay
in the other 32-pixel child. At 191×1079 with the 64-visit limit,
check all 15,232 eligible rays in the strip. Version 4 lost 3,488.

## Temporal reconstruction below native resolution (#4293)

Patch 451 replaced this pass: below 100 % the mid-frame resolve (`temporal-aa`, renderer-026g.md
§10.1) gathers the samples, and the exe no longer asks for `temporal_upscale.ps`. The pack is still
listed and builds as below.

`tools/dev python3 srp-026g/shaders/temporal_upscale_pack.py <output>`
builds `temporal-upscale@4`. Its one shader uses the projection, object flags,
depth encoding and jitter sequence in `sm_4_0/temporal_antialiasing.ps`.
Review those two shaders together when the temporal AA contract changes.

`tools/check temporal-upscale` compares the rebuilt pack with the pinned one.

## Filmic tone mapping and histogram exposure (#4295)

`tools/dev python3 srp-026g/shaders/filmic_meter_pack.py <three-maps-021-lighting-29> <output>`
builds `filmic-meter@4`. Its new blend family carries a shader mask for the
twelve post quality and DOF keys. The three weather families and the meter
have one key each. It generates `filmic_profiles.h` only in the build
directory from two pinned inputs in the lighting pack. Recheck those inputs
and the meter markers together on a lighting update.

`tools/check filmic-meter` compares the rebuilt pack and its manifest.
`tools/check filmic-meter-draw` exercises both compiler paths, including
the two weather variants, and live changes partway through a frame (#4483).
`tools/check post-blend` covers the default 0.26g program. The new curve
is compiled only with `SRP_FILMIC`. See renderer-026g.md §10.

### Shader Model 5 on feature level 11 (#4287)

`shader_models.pair(four, five)` takes the raw compiled DXBC for a pixel or vertex
program (4.0, 5.0). Put its return value after the usual game include records.
The result is a working SM4 binary with a private chunk containing the optional
SM5 version. Leave unpaired programs and include records alone. Patch 500 selects
the alternative, when eligible, before shader sharing. See renderer-026g.md §12.

The builder checks the two container checksums, stages, signatures, named resources,
slots, constant buffers and flat variable layouts. Constant structs and initializers
are outside its supported subset. Run `tools/check shader-model` for the installed
selector. Each pack using this format also needs a check that rebuilds both programs
and verifies the pinned files. Compare actual renders for that particular change.
A matching interface can produce different pixels.

## Pair markers for glass in the G-buffer (#4415)

```
tools/dev python3 srp-026g/shaders/olta_coverage_pack.py <stock resources.db> <packs> <new directory>
tools/check olta-coverage
tools/check olta-clear
```

Use `olta-coverage@1` with patch 426. The builder checks the names and
bytes of 9,088 installed keys, including material edits since stock. Of
the 498 glass variants, 222 come from stock, 132 from the vertex alpha
pack, 126 from London and 18 from weapon decals. Each uses the result
of its existing two comparisons to choose albedo alpha. Replace the
final move with a conditional move while that result is still live.
The instruction and temporary counts stay the same. In the 30 fallback
variants, compile the recovered source with `SRP_OLTA_COVERAGE` to
keep the same middle grey with opaque alpha. See renderer-026g.md §9.3
and the coverage experiment at the end of that file.

## Hardware sRGB albedo trial (#4280)

`srgb-albedo@3` goes with executable patch 427. Install them together,
after `olta-coverage@1`. The first two geometry outputs change places. The decals' programs stay the
game's: a decal blends into the texels as they are stored, through a view of its own. The resource numbers
and shader bindings still name the same textures. Keep this trial separate
from other replacements of G-buffer, composition and skin programs until
the selected changes have been combined and checked again.

```sh
tools/dev python3 srp-026g/shaders/srgb_albedo_pack.py "$SKHID_STOCK_DB" "$SKHID_PACKS_DIR" "$SKHID_PACKS_DIR/srgb-albedo-3"
tools/check srgb-albedo
tools/check srgb-views
```

The builder reconstructs the inputs in manifest order, checks their
combined SHA-256 and keeps the original include records. It changes only
the RGB transfer and output slots in the installed SM4 material,
composition and skin programs. Each converted writer saves three instructions
and each reader four or five. It compiles the special cases from the recovered
HLSL with `SRP_SRGB_ALBEDO`. Terrain mixes encoded layers before converting
back to linear for the store. Its smoothness and specular calculations
still use the original inputs. The no-material fallback keeps mid-grey.
The diffuse debug view shows the encoded value.

The GPU measurements include the clear on both sides. Some pairs run a little slower.
The main decision is how the new shadow colours look in motion.
See [the renderer notes](../docs/notes/renderer-026g.md#hardware-srgb-albedo-trial-patch-427).
## Lit particle upsample (#4426)

`particle-upsample@1` replaces only `resolve_particles.ps`, the
depth-aware leg of the half-size particle resolve. Rebuild with
`tools/dev python3 srp-026g/shaders/particle_upsample_pack.py <stock-db> <new-folder>`.
No changes to the stencil mask, the ordinary copy or the emitter draws.

Stock indexes four weight vectors and four lists of offsets by
`3 - quadrant`. On an even/even pixel, it reads centre, above, above
left and left with weights 1, 3, 3 and 9 sixteenths. Bilinear weights
in that order are 9, 3, 1 and 3. An out-of-bounds load can also read
zero for both depth and colour.

The half targets 57 and 58 use max(1, floor(full / 2)) per axis
(0x163150..0x1631AE and 0x1637BB..0x1637EE). In texel centres,
`uv * floor(full / 2) = (SV_Position.xy - uv * (full & 1)) / 2`.
Use the fractional area of each tap, clamp before loading and
keep the original 1 / (0.5 + depth difference) and 0.04 fallback.
On a constant-depth footprint, the existing copy's linear sampler
does the interpolation directly. All three textures, both sampler
slots and the transmittance convention stay the same.

An offscreen 0.26g post-process quad at nine sizes from 1×1 to 128×64,
six patterns each, checked 111,558 pixels per backend. Against the
ordinary copy for flat or distant surfaces and an independent four-tap
reference elsewhere, peak absolute channel error fell from 0.9375
to below 0.000003 on WineD3D, software DXVK and a 3060 Ti. Isolated
GPU timestamps on the 3060 Ti, 21 paired batches of 15 draws over
flat, stepped, varying and distant depths, 720p and 1080p, measured
12–28% less time. These full-screen draws have no stencil rejection.
Check the transition at depth edges in motion in a game.
## Per-draw local light energy (#4276)

`light_products_pack.py <stock> <the folders of its LAYERS> <new directory>`
builds `light-products@2` for patch 434. The first row of the deferred light's globals
becomes a float4, `srp_light_energy`. RGB holds the light color multiplied by intensity.
W holds the reciprocal squared range as supplied to this draw. The shader multiplies
distance squared by W and uses RGB for both the diffuse and specular results.

The input includes the current map profiles, light skips and point face mask. Each of the
32 point and spot programs changes in 19 places. The 17 other programs change once each.
The same calculations stay in the forward, probe and particle passes. The range floor and
shadow offsets also stay the same. Rebuild together with other edits to the accumulators.

Run `tools/check light-products` for the file and manifest comparison and
`tools/check forward-effects` for the installed constant writes. Keep the executable and
this pack together. An earlier client cannot set the new host.
### Shadow texel offsets (local lights, patch 435)

`shadow_steps_pack.py` takes the stock DB and the packs of its LAYERS (to light-range).
It changes 24 programs in `shadow-steps@2`. Rebuild it with any other changes to these
same accumulators. It requires the matching executable.

The new float4 uses bytes 16–31 of the globals buffer. No active input overlaps it.
One texel, minus one texel, twelve texels and twenty-four texels are enough for
both kernels and both versions of the normal offset. The four-tap kernel adds the
signed steps directly. Each pair of the sixteen taps takes one multiply-add with
the original Poisson offsets. The width is a power of two, so the intermediate
multiplications are exact for the stored offsets. The same taps, comparison
sampler, bias values and transparency remain.

The builder checks the old operands and counts in each path. The installed STAT
describes the native path alone, so the count reduction there is for one path.
`tools/check shadow-steps` rebuilds and compares the files. `tools/check forward-effects`
checks the executable's bindings.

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

## Packs built over packs

Where several packs change one program, each later pack is built over the
earlier ones' output, in release/content.tsv's order, with `requires` on them
(vostok-port layers a replace only over a pack it requires, and checks each
`base_sha256` against the file under it). The builders read their inputs that
way (`point_light_pack.installed_programs`, `gbuffer_inputs.installed`):

- particles: forward-effects, lit-subuv, particle-shadow
- water: water-skip, water-rain (both defines)
- forward lighting: v021d-forward-fog, forward-shadow, forward-alpha, weather-share
- local lights: three-maps-021-lighting, point-light-faces, light-skip,
  light-direction, light-range, shadow-steps, light-products, normal-decode,
  weather-share
- G-buffer: the material packs, skin-scattering, terrain-detail, parallax-near,
  static-detail, olta-coverage, srgb-albedo, then specular-aa's twins of
  those programs, grass-edges (the grass programs and their twins) and
  glass-layer (the one-layer glass programs and their twins)
- forward, particles and distortion after the glass layer: glass-layer over particle-upsample's,
  distortion-behind's, weather-share's, forward-effects',
  forward-shadow's, lit-subuv's, particle-shadow's, v011e-radar-fog's, v021d-goo-fog's and london-v042's
  programs (and patch 14's and the game's)
- one-layer resolve: glass-layer (over the game's two programs)
- composition: composition-v044a, v011e-radar-composition, srgb-albedo,
  rain-composition, composition-view, normal-decode
- normal-decode also over sun-shadow, ssr-hits and wet-gloss

A change to one of them rebuilds the packs after it on the same programs.
