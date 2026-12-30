# From 14,745 compiled programs to a few WGSL sources

2026-12-23, read and counted. 2026-12-24: the sources of steps 1, 2a and 2b are written (`renderer/shaders`) and held to the shipped programs (6.4), and a viewer draws still maps with them (frame.md 10.1). What is not settled is in section 9.

How to read it:

- `RN 3.2` is a section of `renderer-026g.md`. `HL` is the README of the recovered HLSL (`srp-026g/shaders/README.md` on `feat/shader-sources`).
- A bare address is in the 0.26g executable, image base 0x10000. `frame.md`, `scene.md`, `proof.md` are this folder's.
- wgpu and naga: **31.0.1** (2026-12-04), read from its tagged source on GitHub. Lines are of that tag. WGSL: the specification's source, `wgsl/index.bs`, of today.
- "Stock" is the shipped archive. "Live" is what players mount, patches up to 111. Rudnya 0.69 is no longer live; it is counted from its pack.
- The counts come from small Python scripts over the archive, the materials, models and projects. They are not in the repository.

## In short

- The archive holds one file for each combination of switches somebody could ask for. 14,745 files are **4,151** different programs in 286 families.
- The rule from a material to its files is known. It rebuilds the archive's own list for the G-buffer to the last file: 5,918 of 5,918.
- With it: everything we ship, Rudnya 0.69 included, asks for **827** files of 22 material families at the highest quality. The stock archive has 13,135 for them. One map asks for 173 to 242.
- For the G-buffer all content together uses **143** sets of switches. A map uses 31 to 52.
- Nearly all of them differ by "is there a texture". That is data: a neutral texture and a neutral number give the same arithmetic. What stays a pipeline is
  cut-out or not, one side or two, the kind of vertex, a second blended layer, parallax.
- That leaves **27 to 48 pipelines for the surfaces of a map**, 72 to 75 with every weapon, outfit and particle a player can bring, 101 for all 30 maps at once.
- Of the 178 fields of a G-buffer material the game never reads 51. Its programs ignore another 12 values that the game does send.
- No shipped program needs more than WebGPU gives, except one geometry shader, four typed buffers and three samplers with a border.
- naga reads no HLSL. The sources are written by hand from the recovered HLSL. The danger is not the formulas but `saturate`, `min`, `max` on NaN: naga writes the SPIR-V forms that leave it open.
- Each program is proved against the shipped bytes by a small interpreter of their 78 kinds of instruction, on the processor, without the game and without Direct3D.

## 1. What is there, and what is reached

### 1.1 A file

`shaders/sm_4_0/<family>.<stage>/<key>`. The key has one place for each switch, 67 of them. A place the family does not know is `_` (`shaders/masks`). The engine fills it in
`fill_shader_configuration_macros` (0x3C9B80). One place, the kind of vertex, takes two characters from 10 on, so some keys have 68.

All are shader model 4.0, compiled by fxc 9.29 with row-major matrices (HL).

### 1.2 From a material to its files

The archive is the product of four things:

1. the sets of switches that the 2,341 stock materials name;
2. the kinds of vertex: always 0, 1, 10, 12, 13, 14; also 2 with `with_static_vertex_color_meshes`, 3 to 6 with `with_skeletal_meshes`, 7 to 9 with `with_particles`, 11 with `with_vegetation`
   (`query_effects`, 0x135C20). Forward, distortion, decal, water and particle families get all 15;
3. the quality levels the family knows;
4. the techniques of the effect: for the G-buffer three (loop ends at 0x1E0859).

**Proof.** The rule was written down from the compile functions and run over the stock materials. Files it names, of files that exist:

| Family | | Family | | Family | |
|---|---|---|---|---|---|
| `gbuffer_pass` | 5,918 of 5,918 | `decal_base` | 135 of 135 | `distortion_base` | 60 of 60 |
| `offscreen_particle_lighting` | 4,320 of 4,320 | `forward_water` | 120 of 120 | `vertex_base_shadow` | 80 of 80 |
| `forward_lighting` | 900 of 900 | `depth_accumulate` | 144 of 144 | `forward_base` | 480 of 495 |
| `forward_probe_lighting` | 225 of 225 | `gbuffer_emissive_pass` | 142 of 142 | `vertex_base` | 138 of 153 |

The files left over belong to effects without a material (terrain, debug, `gbuffer_nomaterial`). No file that the rule names is missing from the stock archive.

The rules that are easy to get wrong:

| Switch | Set by |
|---|---|
| `TSPECULAR_COLOR` | `use_tspecular_intensity` |
| `VERTEX_BLENDED_NORMAL` | the field, and technique 1 only (0x1DE176) |
| `VERTEX_BLENDED_TILED_MASK` | the field, and a technique other than 0 |
| `ALPHA_TEST_CONSIDER_VERTEX_BLEND` | the field, and technique 1 (0x1DE1F4..0x1DE1FF) |
| `USE_DIFFUSE_MASKED_COLOR_BY_HUE` | masked, and not `use_constant_mask_color` (0x1DE474..0x1DE49C) |
| `EMISSIVE` of the emission pass | 0 without `use_emissive`, 2 with a map, 1 without |
| `LOD_INDEX` 0, 1, 2 | the full program; a cheap one; the full one with `USE_INSTANCING` (0x1DDE0B, 0x1DDE13) |

The cheap one leaves out normal map, parallax, details, sequence and blended normals. It is chosen only at shading quality 0, for small things on the screen (0x17740B..0x1774BB).

### 1.3 By group

"Programs" counts families one by one: 4,356. Some families share a program.

| Group | Families | Files | Programs | What became of it |
|---|---:|---:|---:|---|
| G-buffer and its passes | 13 | 6,669 | 1,307 | `surface` |
| Particles | 10 | 4,852 | 695 | `see_through` |
| Forward and glass, distortion | 16 | 1,828 | 1,419 | `see_through`, `distort` |
| Decals, outfits baked into textures | 10 | 346 | 279 | `decal`, `outfit` |
| Water, rain, reflections on the screen | 19 | 167 | 101 | `see_through`, `wet`; screen reflections: frame.md 5.4 |
| Lights and the sun | 20 | 160 | 70 | `light` |
| Shadow maps | 4 | 124 | 40 | `surface`, depth only |
| Ambient, probes, occlusion | 33 | 92 | 74 | `ambient` |
| Terrain | 1 | 60 | 34 | `terrain` |
| Sky and air | 21 | 57 | 49 | `sky`, `fog` |
| Post effects, copies, interface | 106 | 161 | 151 | section 2.5 |
| Editor and debug | 29 | 168 | 100 | not taken |
| Light propagation volumes | 4 | 61 | 37 | not taken: the stage is null (RN 1) |

Forward programs are many because each kind of vertex has its own list of inputs; the code after that is the same.

### 1.4 By map

Highest quality, without the cheap technique. "Files / programs".

| Family | Vector | London 0.32 | Radar Station | Rudnya 0.69 | Weapons, outfits, items | Particles |
|---|---:|---:|---:|---:|---:|---:|
| `gbuffer_pass`, both techniques | 120 / 52 | 98 / 56 | 82 / 36 | 80 / 33 | 110 / 29 | 4 / 2 |
| `vertex_base` | 14 / 11 | 20 / 17 | 12 / 9 | 16 / 12 | 24 / 16 | 4 / 2 |
| `vertex_base_shadow` | 14 / 11 | 20 / 15 | 12 / 9 | 16 / 12 | 24 / 12 | 4 / 2 |
| `depth_accumulate` | 20 / 5 | 28 / 11 | 18 / 5 | 22 / 6 | 38 / 5 | 4 / 2 |
| `z_only` | 11 / 5 | 14 / 10 | 10 / 5 | 11 / 6 | 21 / 5 | 2 / 2 |
| `gbuffer_emissive_pass` | 2 / 2 | 2 / 2 | 1 / 1 | 1 / 1 | 11 / 7 | - |
| `forward_base` | 5 / 5 | 12 / 12 | 5 / 5 | 2 / 2 | 14 / 14 | 28 / 28 |
| `forward_lighting`, `_probe_` | 4 / 4 | 2 / 2 | - | - | 22 / 20 | - |
| `offscreen_particle_lighting` | - | 4 / 4 | 8 / 8 | - | - | 48 / 48 |
| `forward_water`, `_local_reflections` | 2 / 2 | - | 2 / 2 | 2 / 2 | - | - |
| `decal_base` | 1 / 1 | 5 / 5 | 3 / 3 | 2 / 2 | - | - |
| the other nine | 22 | 37 | 20 | 21 | 50 | 14 |
| **All files** | **215** | **242** | **173** | **173** | **314** | **108** |

The G-buffer again, by what matters for a new design:

| | Vector | London 0.32 | Radar St. | Rudnya 0.69 | All 30 maps | Everything |
|---|---:|---:|---:|---:|---:|---:|
| Materials | 232 | 263 | 195 | 288 | 3,591 | 4,888 |
| Files (first technique) | 60 | 49 | 41 | 40 | 176 | 213 |
| Different sets of switches | 52 | 41 | 39 | 31 | 138 | 143 |

### 1.5 What the reached ones differ by

How many of the 4,888 G-buffer materials have it:

| Texture there or not | | Another shape of the program | |
|---|---:|---|---:|
| normal | 4,751 | two sides | 1,505 |
| roughness | 4,680 | wind (vertex) | 804 |
| Fresnel | 1,754 | alpha test | 779 |
| detail normal | 1,500 | second layer by vertex colour | 752 |
| tiled mask of the second layer | 700 | parallax | 57 |
| normal of the second layer | 581 | half-transparent by pattern (OLTA) | 41 |
| translucency | 225 | mask with a colour / with a hue | 35 / 6 |
| specular intensity | 73 | velvet rim (`FUZZINESS`) | 117 |
| detail colour | 11 | normal blended by a texture's alpha | 13 |
| | | scrolling, skin, waves | 3, 3, 1 |

Not used by any drawn G-buffer material: `SEQUENCE`, displacement.

Switches in the key that change **no** program (pairs of files that differ only there, all equal): `LOD_INDEX` 342, `WIND_MOTION` 1,026 and `USE_DISPLACEMENT` 12 in the G-buffer's pixel program;
`WIND_MOTION` in `depth_accumulate`, `z_only`; `ALPHA_TEST` in `depth_accumulate_batched`; `SHADOWMAP_QUALITY` in `composition`. Shading quality changes the G-buffer only through parallax, which exists at level 3 alone.

### 1.6 Never drawn, and added by us

- Made at start and never drawn: the LPV family, the 14 `editor_*` families and most of the other debug ones, `rain.ps`'s first technique. Making is not drawing: the engine compiles every technique of an effect.
- Our own packs and patches added **64 families, 232 files**, for maps that keep an older build's look: `composition_v011w` and `_v044a` (64 each), `complex_post_process_blend_v011w_*`,
  probe programs, cones, two waters, goo. They come in through a material's `srp_pixel_shader` (patch 221) and per-map settings. Section 8 has the question.
- 22,086 more files are new keys of stock families, 17,280 of them particle lighting.

### 1.7 Checked on a real install

One install's shader cache after nine days of play lists the programs it made: 1,344. Of these 1,089 are found in the archives. G-buffer pixel programs: 232.
So the engine made 232 where all content needs 143 sets of switches and, in this design, 26 pipelines.

## 2. The few programs behind

### 2.1 Three places for a switch

| | When | Why |
|---|---|---|
| **Data**, a number or a texture in the material's record | the program does the same steps and only the inputs differ | rule 15: a kind that differs only in parameters is a row |
| **Constant** of a pipeline (`override` in WGSL) | one source, but the step costs much or forbids something: `discard`, a loop | unused code is gone after specialisation. The pipeline is another one |
| **Another pipeline** by its state | the card's fixed part differs: vertex layout, cull side, blend, targets | no way around |

A branch on a number in the record is a fourth way. It is allowed only where the number is the same for the whole draw. WGSL's rule for derivatives counts what is read from a uniform buffer as uniform, a
value from the vertex stage not (`index.bs`:13572). naga does not check it (`DISABLE_UNIFORMITY_REQ_FOR_FRAGMENT_STAGE`, `valid/analyzer.rs`:21), a browser refuses the shader. So: no `textureSample` under such a branch at all. Then it does
not matter later whether the row is chosen by a binding or by an index.

### 2.2 The switches

| Group | Data | Pipeline constant | Another pipeline |
|---|---|---|---|
| **G-buffer** | all "texture there or not"; mask colour and hue; velvet; scrolling; detail; OLTA's texture | `CUT` (alpha test, second layer's cut, OLTA), `LAYERS` 1 or 2, `PARALLAX`, `RARE` | vertex kind, cull side |
| Thin pass, shadows | the cut's threshold | `CUT` | vertex kind, cull side |
| Vertex stage | kind of wind and its numbers | - | world, skinned, grass, particle, trail, decal box, wire |
| Terrain | tiles, layers that have a height map, blend mode | - | one |
| Decals | all of it: normal mask, Fresnel, smoothness, specular mask | - | one |
| Emission | colour, map, flicker, scroll | - | none: written by the G-buffer pass (frame.md 3.2) |
| Unlit see-through | emission or not, transparency map, sequence, distortion of uv, fade by angle | `SOFT` (reads depth) | blend mode, vertex kind, cull side |
| Lit see-through | as solid surfaces | `SOFT` | the same |
| Lit particles | normal map, distortion, fade by angle | - | the same |
| Distortion, light cone, water, sky | all | - | one each and cull side |
| Lights | kind of lamp, its shadow or none | - | one: lamps are rows |
| Sun, ambient, probes | shape of the probe, its flags | - | one each |
| Post effects | strengths | quality of blur and god rays | one each |

- **Skinned meshes** have four vertex kinds, for 4, 3, 2 and 1 bones (48, 44, 40, 36 bytes). Their pixel programs are the same bytes. One layout with four weights replaces them; the loader fills in zero weights.
- **Static meshes** have two: 28 bytes, and 32 with a colour. One layout for both costs 4 bytes a vertex: 6.2 MiB on Vector, 10.7 on London, 4.8 on the Radar Station, 3.1 on Rudnya. It saves 9 to 13 pipelines a map. scene.md
  keeps the colour as a stream of its own (3.2); then models without one need a second layout and the counts are the ones in brackets below.
- `RARE` holds what 14 materials use: the normal blended by a texture's alpha and the normal waves. They alone would push the textures over 16.

### 2.3 Neutral values

With these a material without a thing goes through the full program and gets the same number, not nearly the same:

| Missing | Neutral | Why it is exact |
|---|---|---|
| base colour | white | `c * 1` |
| roughness, Fresnel | range 0, any texture | the program computes `from + range * t` |
| specular intensity | from 1, range 0 | `(1 + 0 * t) * s` |
| translucency | black | read as it is |
| detail normal | scale 0 | adds 0 |
| detail colour | **0.5 exactly** | `t * 2`. 8 bits have no 0.5; the texture is `rgba16float` |
| mask, hue, mask colour | matrix = identity, mask black | `lerp(c, c, 0)`. A mask colour is the diagonal matrix, a hue the full one, so both kinds are one |
| velvet | saturation 0, multiplier 1, power 2 | `lerp(c, c, f)`. Power must be over 1: under it the program takes another way |
| scrolling | speed 0 | |
| OLTA | alpha 1 | the test asks for 0.025 to 0.975 |
| normal map | x and y **0.5 exactly**, `rgba16float` | gives (0, 0, 1). The one case that is not bit-equal: the shipped program without a normal map does not normalise the vertex normal, ours does. 137 of 4,888 materials |

The price is reading a texture of one texel where the old program read none. A G-buffer material of the four maps names 3.8 to 4.2 textures on average (emission, masks and OLTA not counted); the full program reads 11. What that costs is **not measured** (section 9). If it matters, a
`HAS_FRESNEL`-like constant is added for the most used sets; the record does not change.

There is a second reason. With switches as programs, a material nobody foresaw asks for a file that does not exist, and the game stops. That happened: `missing-textures.md`, Tarakanovsky Fort in rain, 2026-12-10.

### 2.4 Pipelines a map

Counted from the materials of each map's surfaces, with the split above. In brackets: static meshes with and without colour kept apart.

| | Vector | London 0.32 | Radar St. | Rudnya 0.69 | All 30 maps and everything |
|---|---:|---:|---:|---:|---:|
| G-buffer | 10 (14) | 16 (17) | 10 (13) | 10 (13) | 26 |
| Thin pass | 5 (9) | 9 (13) | 5 (9) | 6 (10) | 14 |
| Shadows | 5 (9) | 8 (12) | 5 (9) | 6 (10) | 14 |
| Motion of skinned things | - | 2 | - | - | 4 |
| Emission, if it stays a pass | 2 | 2 | 1 | 1 | 7 |
| Unlit see-through | 3 (4) | 5 | 3 | 2 | 13 |
| Lit see-through, lit particles | 2 | 2 | 2 | - | 7 |
| Distortion | 2 | 2 | 1 | - | 4 |
| Decals, water, cones, skin, terrain, other | 3 | 2 | 3 | 2 | 12 |
| **Sum** | **32 (45)** | **48 (57)** | **30 (41)** | **27 (38)** | **101** |
| with every weapon, outfit, item and particle | 75 | 75 | 75 | 72 | |

- **Target: at most 64 for a map alone, 128 with everything a player can bring.** Over that the loader reports which material asked for what. This is a check, not a limit of WebGPU.
- To these come the passes over the whole picture: about one pipeline each, the list is frame.md 4.1. They do not depend on the map.
- All are made while the map loads (rule 19). The set is a function of the map's materials and the settings, so it is known before the first one is built.
- Not in the count: wires (`wire_set` objects, vertex kind 13; Vector has them) and tracers. One more layout each.

### 2.5 The sources

| Source | Entry points | In place of |
|---|---|---|
| `lib/number` | D3D's `saturate`, `min`, `max`, `lerp` (4.3) | - |
| `lib/space` | view, world and clip; normal and colour encodings | `common*.h`, `gbuffer.h`, `gamma_correction.h` |
| `lib/light` | the one light function, attenuation, shadow filter | `light*.h` |
| `surface` | vertex: world, skinned, grass; fragment: thin, shadow, materials | G-buffer and its passes, shadow maps |
| `terrain` | fragment | `terrain_gbuffer_pass` |
| `decal` | box, fragment | `decal_base`, `deferred_decal` |
| `ambient`, `direct` | whole picture | ambient, probes, occlusion; lights and the sun |
| `sky`, `lib/fog` | whole picture: air, two layers of clouds, fog over the solids; the fog is a function that others call | sky and air |
| `see_through` | vertex: world, skinned, sprite, trail; fragment: unlit, lit, water, cone | forward and glass, particles, water |
| `distort`, `wet`, `rain` | | distortion, wet surfaces, rain |
| `finish`, `bloom`, `meter`, `blur`, `edges`, `resolve`, `present` | whole picture | post effects, copies |
| `cull` | compute | `hiz_*` |
| `outfit` | baking of camouflage and patches into a texture, block compression | `bake_decal_*`, `block_compression_*` |

23 files. Which passes exist is frame.md's to say; this table only says where a shipped family goes.

## 3. Material records

### 3.1 Units and spaces

- **Colours in materials are authored for the screen and raised to 2.2 by the compile function** (0x1BFCB0, `pow(c, 2.2)`; called at 0x1DF1D1, 0x1E011B, 0x1E0D19; written out at 0x1DFA1C, decals 0x1E36D8, terrain
  0x1E5594, water 0x1E61AB, sky 0x1DB882). Multipliers come after and are not raised. In Rust: `Authored` to `LinearRgb`, one function.
- **Textures** say themselves whether they are sRGB: the last byte of the file (scene.md 1.1). It does not follow from their use. Of the four maps' G-buffer materials: base colour 855 sRGB and 2 not; roughness 46 and 771; Fresnel 5 and 169;
  translucency 8 and 26; masks 2 and 222; normals 1 and 822. The view follows the file, never the slot.
- A normal map has x in alpha and y in green, y pointing down (`psf_normal.h`). Its z is computed.
- Roughness and Fresnel are read from **green**, specular intensity, translucency and masks from **red**, OLTA from **alpha**.
- Scrolling is in uv a second; sequences in turns of the whole atlas a second; angles in degrees; wind bending has no unit, the program multiplies it by 3 and by the wind.

### 3.2 The G-buffer material

`g_stage_default`: 5,974 materials, each with nearly all of 178 fields. Range: least and most in the data. Default: what the compile function takes when the field is missing, where it was read.

| Fields | Range | Default | Becomes | Read by |
|---|---|---|---|---|
| `use_tdiffuse`, `texture_diffuse`; `constant_diffuse` | 0..4 | - | `t_base`; colour, linear | materials pass; alpha also in every pass with a cut |
| `use_alpha_test`, `alpha_ref` | -21,215..0.8 | 0.25 (0x1DEE03) | threshold on alpha, after the multiplication | G-buffer, `z_only`, `depth_accumulate`, emission, motion |
| `use_troughness`, `texture_roughness`, `constant_roughness_min`, `_max` or `constant_roughness` | -0.16..1 | - | `from + range * green` | G-buffer, forward light |
| `use_tfresnel`, `texture_fresnel`, `constant_fresnel_min`, `_max` or `constant_fresnel` | 0..1 | - | the same; reflectance straight on | G-buffer, forward light |
| `constant_specular_color`, `_multiplier` | 0..1, 0..3 | - | only the red of colour x multiplier | G-buffer, forward light |
| `use_tspecular_intensity`, `texture_specular_intensity`, `constant_specular_intensity_min`, `_max` | -0.04..7 | - | `from + range * red` | G-buffer |
| `use_nmap`, `texture_normal` | | | `t_normal` | G-buffer, forward light |
| `use_detail_nmap`, `texture_detail_normal`, `scale_detail_normal`, `tile_detail_normal` | 0.1..10; 0.1..20,000 | 1, 1 (0x1DFD31) | added to x and y, times `(1 - roughness)²` | G-buffer |
| `use_tditail_diffuse`, `texture_ditail_diffuse`, `constant_ditail_texture_tile` | 1..20 | - | colour x 2 x red. **Static meshes read it at uv (0, 0)**, one texel for the whole surface (`static_mesh_vertex_input.h`:145, #4311) | G-buffer |
| `use_ttranslucency`, `texture_translucency` | | | red, as it is | G-buffer |
| `vertex_blend_technique` | 0, 1, 2 | - | one layer; a second one; the surface cut where the weight is under 0.4 | G-buffer |
| `texture_vertex_blended_diffuse`, `_normal`, `constant_vertex_blended_falloff`, `_strength`, `_textures_tile` | 0.5..20; -3.4e7..15; 0.6..16 | - | `saturate(pow(abs(w), (1 - mask)² * falloff) * strength)` | G-buffer |
| `use_tiled_vertex_blended_mask`, `texture_…_tiled_mask`, `constant_tiled_mask_uv_scale`, `_rotation` | 0.5..30; 0..100 degrees | - | scale, sine, cosine | G-buffer |
| `use_masked_diffuse_color`, `use_diffuse_color_mask_texture`, `use_constant_mask_color`, `constant_diffuse_color_mask_color`, `constant_diffuse_masked_hue` | 0.008..1; 0..0.3 | - | a 3x3 matrix (the hue is an angle in turns of π) and a mask | G-buffer |
| `use_fuzziness`, `fuzziness_saturation`, `_multiplier`, `_power` | 0..1; 0.76..20; 0.5..6 | - | rim; with power up to 1 it pulses with time | G-buffer |
| `use_uv_scrolling`, `all_maps_scroll_*`, `normal_map_scroll_*` | 0..1 | - | uv a second | G-buffer |
| `use_parallax`, `texture_bump`, `constant_parallax_scale` | 1..2 | - | up to 25 steps nearer than 20 m | G-buffer, shading quality 3 only |
| `use_olta`, `texture_transparency` | | | alpha | G-buffer |
| `use_alphablended_normal`, `texture_alphablended_normal`, `_diffuse`; `use_normal_waves`, `normal_waves_*` | | | the `RARE` pipeline | G-buffer |
| `use_emissive`, `use_emissive_map`, `texture_emissive`, `constant_emissive`, `_multiplier`, `emissive_map_scroll_*` | 0..1.23; 0..500 | - | linear colour x multiplier | emission |
| `use_emissive_flickering`, `constant_emissive_flickering_frequency`, `_intensity` | 0.1..30 Hz; 0.5..5 | - | `(sin(2π f t) / 2 + 1) * intensity` | emission |
| `wind_motion`, `detailed_bend_parameters_*`, `wind_scale` | 0..3; 0..100, 0..44, 0..44; 0.01..1 | -; -; 1 | kind and strength; `wind_scale` only in the batched shadow program | vertex programs |
| `use_subsurface_scattering`, `texture_sss_mask`, `texture_thickness` and their switches | | | the skin pass (0x136821, 0x1E14E5) | `subsurface_scattering` |
| `two_sided`, `is_cast_shadow`, `with_*`, `draw_to_gbuffer` | | | state, not shader (`query_effects`) | - |

### 3.3 Shipped and never used

**Sent to the card, read by no G-buffer program:** `t_cubemap`, `t_cubemap_mask`, `reflection_power`, `min_reflection_angle`, `specular_color_multiplier`, `packed_variation_mask_parameters`, `variation_color`,
`t_variation_mask`, `solid_material_params` (so `constant_translucency` too), `t_grass_motion_mask`, `constant_tile_uv`, `t_frame_luminance`. So the switches `use_reflection` (3 materials), `use_variation_mask` (4),
`use_grass_fresnel_effect` (70), `is_anisotropic_material` (319), `use_vertex_alpha_test` (124), `use_indirect_specular` (4) change nothing in the picture:
no G-buffer family has a place for them in its key.

**Not even read, 51 of 178.** For 44 the executable does not contain the name at all; 7 are asked for only by the skin and organic effects, which no material uses:

> `TODO_remove_this_value`, `alpha_cutoff_angle_start`, `alpha_cutoff_power`, `alpha_model_parameter`, `anisotropic_direction_texture`, `constant_diffuse_attenuation_color`, `_multiplier`,
> `constant_diffuse_power`, `constant_fresnel_color`, `_intensity`, `_power`, `constant_roughness_v_direction`, `constant_specular_power`, `_max`, `_min`, `constant_vertex_blended_factor`, `_tiling`, `dark_border`,
> `light_border`, `fresnel_at_0_degree`, `fresnel_material_type`, `max_diffuse_map_alpha`, `max_roughness`, `min_roughness`, `parallax_u_scale`, `_v_scale`, `parallax_u_scrolling_speed`, `_v_`, `texture_alpha_influence`,
> `texture_alpha_multiply_vertex_alpha`, `texture_diffuse_power`, `texture_fresnel_at_0_degree`, `texture_specular_power`, `texture_vertex_blended_mask`, `_specular`, `use_alphablended_diffuse`,
> `use_angle_dependant_alpha_test`, `use_bound_normals`, `use_diffuse_as_specular`, `use_diffuse_attenuation`, `use_fresnel`, `use_fresnel_at_0_degree_texture`, `use_fresnel_material_type`,
> `use_tdiffuse_power`, `use_tspecular_power`, `use_up_directional_normals`, `use_vertex_blended_diffuse`, `_mask`, `_specular`, `_textures`, and our own `srp_grass_v021d`, which patches read

Some are set as if they did something: `use_vertex_blended_textures` in 804 materials, `use_tspecular_power` in 795, `use_diffuse_as_specular` in 184. The parser knows these names and drops them. A name it does not know is an error.

### 3.4 The other stages

| Effect (materials) | Read | Never read |
|---|---|---|
| `forward_default` (527), unlit | `constant_emissive` 0..2 and multiplier 0..100, `texture_emissive`, `texture_transparency`, `constant_transparency` 0..3, sequence (columns, rows, first, speed), uv distortion (texture, tile 0.05..5, strength 0.003..1, two directions), `attenuation_power` 0.4..7,000 with `use_angle_depended_attenuation`, `use_soft_edges` | 12, most for scrolling and tiling the maps, from newer builds: the executable has none of the names. Our patches read some |
| `lighting_default` (78), lit glass | as a solid surface: diffuse, normal, roughness, Fresnel, transparency 0.1..3, sequence, soft edges | 17. `use_tspecular_inensity` is asked for with the spelling mistake, no material has it: the specular map is never on |
| `particle_lighting` (58) | diffuse, normal, transparency 0.1..5, uv distortion, `fresnel_attenuation`, soft edges | 15: Fresnel, roughness, specular |
| `forward_fire_fresnel` (56) | emission x 1..7, transparency 0.1..4, distortion, soft edges | - |
| `forward_default_subuv` (17) | emission, transparency 0.5..20.6 | - |
| `forward_volume_cone_base` (16) | `constant_volume_color`, `attenuation_scale` 0.1..13, `uv_tile`, `move_direction`, transparency | - (`cull_mode` is state, 0x1CD0C7); ours: `srp_cone_v011w` |
| `distortion_default` (76), `_panner` (26) | texture, `distortion_scale` 0..50, fade by angle 1..15, sequence | - |
| `decals_default` (215) | diffuse, `diffuse_alpha`, normal and its mask, `normal_multiplier` -1.3..5, Fresnel, smoothness and specular mask as number or texture, `blend_with_geometry_normals` | 7: the `_alpha` ones and `smoothness_interpolation` |
| `forward_default_simpe_water` (29) | `water_fog_color`, `wave_fog_density` 0.17..5, `foam_intensity` 0..1, `soft_intersection_factor` 0.1..1 | `wave_power`, `texture_reflection`, `use_local_reflections`, `use_ttransparency` |
| `sky_sphere_default` (10), `forward_sky` (9) | texture, rotation -30..90 degrees, `sky_fog_power`, `sky_fog_up_limit`; colour and multiplier 0..50 | - |
| `g_stage_terrain` (29) | mask, 4 diffuse, 4 normals, 4 heights, 2 details, 4 + 2 tiles 1..500, blend mode; always 4 layers | 9: specular ones |
| `forward_default_view_angle_dependent` (7) | emission, transparency, `attenuation_power` 0..20 | - |

Terrain materials are on none of the four maps. 15 other maps draw them, 13 of these are ports of older builds.

### 3.5 What the parser will meet

- 28 alpha-tested materials have `alpha_ref` around -21,000: from the 0.21 ports, all `ported/v021d/…`. They cut nothing. 221 have a blend strength of -3.4e7. `saturate` makes it 0: they show the second layer alone. Both are finite, both draw the same today.
  They are kept as they are and named in the load's report; mending the files is a content change.
- **A switch is on and the name is empty:** the game binds `editor/default`, a real 256x256 texture (0x3D98F9). On the four maps it happens where it shows for 2 detail normals (Vector), 3 translucencies (London), 1 Fresnel (Radar Station) and 2 tiled masks. The parser gives them that texture.
- **The name is there and the file is not:** one on the four maps (`terrain/debrisstone_bump`, Vector). `missing-textures.md` has the list for all content, scene.md 1.1 what our loader makes of it. See open 4.
- **A range from a number to the same number** (`metal_column_05`'s Fresnel, 0.04 to 0.04) is that number, and its texture is not asked for.

### 3.6 The record

The parsed material is `game_files::Material` (`crates/game-files/src/material.rs`), where a texture exists only while its switch is on. What the real files say otherwise than this note first had it:

- **A material has several stages,** not one: a lens has three effects. So it is a struct of optional stages (`solid`, `decal`, `lit`, `forward`, `distortion`, `wires`), at least one of them there, and not one `Stage`. This crate takes the
  `Surface` of the stage `solid`.
- **`wind_motion` 3** is a fourth kind, in 5 materials (open 5).
- **Of the missing defaults only four are ever needed:** `alpha_ref`, the detail normal's scale and tile, `wind_scale`.
- The two cuts are apart because the data combines them: of 5,974 materials 36 have an alpha test and OLTA, 50 an alpha test and technique 2. None has OLTA and technique 2.

The crate `shaders` has the types of what a surface is drawn with. `scene` makes them from a `Surface` (`scene::material`), keeps them and nothing else of a material, and names what is not drawn. Each of its four functions has an answer
for every surface; only a colour that is no light (a negative share, or no number) is refused, by the material's name:

| | Function | |
|---|---|---|
| The pipeline's key | `key` | `SurfaceKey`: `Form` x `Sides`. `Form` is one enum of the seven combinations of layers and cuts that a program exists for, so an impossible one cannot be written |
| The numbers | `numbers` | `SurfaceRow`, below |
| The textures | `textures` | by slot a file or none, which is the slot's neutral texture of one texel (2.3). A range from a number to the same number needs no texture |
| What no source draws yet | `undrawn` | a list of `Part`s, counted by map: tint, OLTA, detail colour, rim, drift, relief, blended normal, waves, sequence, displacement, wind, skin |

```rust
struct SurfaceRow {                   // 112 bytes
    base: LinearRgb,            alpha_cut: f32,
    emission: LinearRgb,        flicker_hertz: f32,
    roughness: FromRange,       fresnel: FromRange,        // vec2 each: from, range
    specular: FromRange,        specular_scale: f32, flicker_intensity: f32,
    detail_scale: f32, detail_tile: f32, second_tile: f32, second_normal: f32,
    weight_falloff: f32, weight_strength: f32, mask: Mask, unused: Unused,
    mask_place: Turned,                                    // vec4: a matrix of two numbers, and an offset
}
```

- **It has only what a source reads,** through step 2b. Fields for later would be numbers that nothing checks. Step 2c adds, with its sources: three rows of the tint's matrix with the rim's three numbers beside them, two drifts of uv for
  the normal and all else and one for the emission, the relief's scale, the detail colour's tile, and three numbers for the waves; step 12 the wind's kind and four numbers. That makes 224 bytes, within the step of 256 for moving offsets.
- **Two neutral values need a number of their own,** which 2.3 did not have. A second layer without a normal map keeps the first layer's normal: a flat map in its place would blend towards the vertex normal (`second_normal` is 0). And the
  weight is sharpened by the tiled mask or else by the base's alpha, which no texture can stand for (`mask`).
- **The details of a normal need a normal map.** The shipped program has them inside that branch, so without the map their scale is 0.
- **The tiled mask's place is four numbers,** made in 64 bits from the scale and the angle and rounded once: `(u x - v y, u y + v x) + (z, w)`. The game takes 1/2 off, turns, adds it again and scales, in the shader. Ours are fewer steps
  there and end nearer to the exact place (6.4).
- **The alpha of the base colour is not in it:** the G-buffer's program starts from `float4(solid_color_specular.rgb, 1)`, and the compile function writes 0 there (0x1DFA80). A file's alpha reaches `fill_vertex_color.ps` alone.
- `smoothness_multiplier` is not in it. The game sets it to the weather's wetness at shading quality 0 and to 1 at all others (0x177575..0x1775B7).
- Textures: base, normal, roughness, Fresnel, specular, detail normal, translucency, emission, second base and normal, mask: 11 now. Step 2c adds the detail colour, the tint's mask, OLTA and parallax: **15 of 16.**
- The textures are bound by material, one bind group each (frame.md 10.1). As arrays by class (scene.md 2) the row would get a layer for each slot and the bindings drop to 5.

**For step 2c, read in the compile function (0x1DDD50) and not yet held to a program:**

| Constant | Value |
|---|---|
| `constant_diffuse_mask_color` | the colour raised to 2.2 |
| `hue_matrix_component_x`, `_y`, `_z` (0x1DF03C..0x1DF1A7) | a = hue x π; v = (cos a, 1 - cos a - sin a, 1 - cos a + sin a); n = v at length 1, or (0, 0, 1). x = (n.x, n.y, n.z), y = (n.z, n.x, n.y), z = (n.y, n.z, n.x). Used as `mul(colour, float3x3(x, y, z))` |
| `fuzziness_parameters` | saturation, multiplier, power |
| `detailed_bending_parameters` (0x1DF6C1) | frequency, leaf, branch |

### 3.7 One definition for both sides (rule 13)

- The Rust type is the source. `shared! { struct .. }` writes the WGSL `struct` from it and refuses to compile where Rust or WGSL's rules for uniform buffers would leave a hole or lay a field elsewhere. Padding is a named field. Each struct
  states its size. A closed set of numbers is `choice! { enum .. }`, which also gives WGSL's constants.
- **A plain `macro_rules!`, no macro crate and no build step.** A procedural macro would allow the spelling `#[shared]`, for a second crate with `syn` and `quote`, and could check no more: size and offset are known to the compiler and not to
  it. A build step that reads a list would make the list the source and the Rust type a generated file.
- Values go to the card as words, through the same macro. So no crate needs `unsafe`, or a derive that writes it.
- The WGSL files never write a `struct` for a buffer, a `@group`, a `@binding`, a vertex attribute's or a target's location, or an `override`. All are declared from Rust: a group, a pass's vertex streams and its targets are one list each, from
  which the crate `gpu` also takes the layout. `surface::source()` is the whole text.
- naga reads every source in a test, without a card and with no optional capability, and its own layout of each struct is held to Rust's.
- Spaces are in names on the WGSL side, for WGSL has no newtypes: `_own`, `_view`, `_world`, `_clip`, `_linear`, `_encoded`. On the Rust side they are types.

## 4. The way over

### 4.1 By hand, from the recovered HLSL

- **naga has no HLSL reader.** Front ends: `glsl`, `spv`, `wgsl` (`front/mod.rs`:9-16). HLSL is only written, for Direct3D 12.
- **An automatic chain exists on paper:** DXBC to SPIR-V by vkd3d-shader (RN 12), SPIR-V to WGSL by naga. Its result has no names, no loops as written, one file for each of the 143 sets, and stops at the four
  families with typed buffers: naga's images are 1D, 2D, 3D and cube (`ir/mod.rs`:692). It cannot give "a small set of sources", which is the point.
- **The recovered HLSL** is as good as the original source: 14,505 of 14,745 files compile back to the same bytes (HL). It has names, includes and one text for each family. The other 240, to be read with care:
  234 of `offscreen_particle_lighting`'s 4,320, 1 of `terrain_gbuffer_pass`'s 60, and five single ones: `ssao_hemisphere_stable_radius`, `filter_fog_ambient_occlusion`, `resolve_particles`, `rain_sprite_drops.vs`,
  `fill_environment_probe_face_diffuse`.

**Proposal: by hand, family by family, and the shipped bytes as the judge.** A machine translation is used nowhere in the renderer. It may serve as the reference side of a proof (section 6).

### 4.2 Rules for the hand

1. One HLSL function becomes one WGSL function with the same steps in the same order. Making it better comes later, in its own change, against the same proof.
2. A `#if` becomes data, an `override` or nothing, by section 2.2. The proof runs every set of switches that our content reaches.
3. What a quality level switches off stays a setting only if frame.md keeps the setting.

### 4.3 Arithmetic

| Matter | In the shipped programs | In WGSL and naga 31.0.1 | Rule for us |
|---|---|---|---|
| **NaN in `saturate`** | 6,930 `mul_sat`, 4,164 `dp3_sat`, 3,406 `mov_sat`, 1,627 `div_sat`, 1,065 `mad_sat`. Direct3D: NaN becomes 0 | `saturate` and `clamp` become `FClamp` (`back/spv/block.rs`:1418, 1475), undefined for NaN | Our own `saturate_d3d` where a NaN can come (below) |
| **NaN in `min`, `max`** | 12,631 and 22,717. Direct3D: the other operand | `FMin`, `FMax` (`block.rs`:1403, 1409), undefined for NaN | the same |
| **Infinity and NaN at all** | normal values | "Implementations may assume that overflows, infinities and NaNs will not be present" (Finite Math Assumption) | A formula must not make one. `x / 0` and `inverseSqrt(0)` get their guard as a number: `max(d, tiny)`, with the value the original reaches in the end |
| **Order of operations** | none of the 4,151 programs carries the flag that lets a driver reorder | naga writes no `NoContraction`; `a * b + c` may be fused | The limit has to allow it (6.3). Nothing may depend on two passes computing the same position bit for bit, except through `@invariant` |
| `mad` | 65,120 | `fma` in WGSL may or may not be fused; naga: `Fma` in SPIR-V, `mad` in HLSL, `fma` in Metal | write `a * b + c` |
| `lerp` | `x + s * (y - x)` | `mix` is `x * (1 - s) + y * s` | our own `lerp`. With `s = 0` both give x; with x = y only ours is exact |
| `pow` | `exp2(y * log2(x))` as three instructions | defined the same way | `pow`. Its base must be over 0; the shipped sources guard with `abs` and `max` |
| Division, `sqrt` | | division within 2.5 units of the last place; `sqrt` through `inverseSqrt`, 2 units | limits, not tricks |
| **Matrices** | row-major, `mul(M, v)` is one dot product a row | columns only | `float4x3` of the shipped blocks is `mat3x4<f32>`, 48 bytes, and `mul(M, v)` is written `v * M`. Same bytes, same dot products, nothing transposed |
| Half floats | none: model 4 computes in 32 bits | `f16` is optional | not used |
| Very small numbers | flushed to 0 | may be flushed; WebAssembly's processor side does not (plan, 8) | no test compares below 1.2e-38 |
| Integer from float | NaN gives 0 | undefined value | guard before the conversion |

### 4.4 Textures

- **No mip bias anywhere.** All 19 samplers are made in `register_samplers` (0x157730) with bias 0. One program biases by itself: `reflection_mask.ps`.
- Samplers in use: `s_anisotropic` 8x, repeat. `s_base`, `s_linear`, `s_normal`, `s_detail` linear, repeat. `s_material1` linear, clamped. `s_rtlinear` the same without blending mips. `s_position`, `s_accumulator` point, clamped. `s_nofilter` point, repeat.
  `s_shmap` (between mips point) and `s_shmap_local` (linear): compare "less or equal", clamped. Three with a border: section 5. `s_base_hud`, `s_diffuse`, `s_material`, `s_border` are named by no program.
- `s_anisotropic` reads base, normal, roughness and Fresnel; `s_base` reads specular intensity and height, `s_linear` translucency, OLTA and masks. The new sources keep that until a "Differences" row says otherwise.
- `sample_c_lz` (16,246 times) is `textureSampleCompareLevel`.
- **`textureLoad` outside the texture** gives 0 in Direct3D and one of several values in WGSL. The seven families that use it clamp first.
- `SV_Position.w` is w in HLSL and 1/w in WGSL. No shipped pixel program reads z or w of it, so nothing is hidden there. New code must know.
- sRGB decoding, the mean of texels and anisotropy belong to the card and are not equal from one maker to the next. They stay outside the proof of formulas (6.2).

## 5. What WebGPU does not have, and what these programs use

Checked over all 4,356. Limits are the defaults of wgpu-types 31.0.1 (`limits.rs`, `defaults()`), which are WebGPU's.

| Needed | Where | Way |
|---|---|---|
| **Geometry shader** | one: `color_grading_lut_blending.gs`, to write each slice of a 16³ table | a pass for each slice with `depth_slice` of the colour attachment. On the web it works from 31.0.0 (#10693). Or one compute pass |
| **Typed buffers** `Buffer<float4>` | `offscreen_particle_lighting.ps`, `vertex_base_offscreen_particle_lighting.vs` (lights), `vertex_base.vs`, `vertex_base_shadow.vs` (instances) | storage buffer, or uniform buffer as frame.md 2.1 wants |
| **Border colour** | `s_prev_z` 0 (`temporal_mask.ps`), `s_hiz_oc` 2,000 (`hiz_fill_culling_results_buffer.ps`), `s_copy_shadow_map` 1 (`copy_shadow_map.ps`) | a test of the coordinate in the shader. `ADDRESS_MODE_CLAMP_TO_BORDER` is native only. All three passes are replaced in frame.md |
| **Depth from the pixel program** | `copy_shadow_map.ps` only | `@builtin(frag_depth)`; the pass falls away with sun tiles |
| **Copy into a compressed texture** | outfits: the program writes blocks as whole numbers, then a copy (`block_compression_*`) | the copy goes through a buffer: a texture copy between formats is refused unless they differ only in sRGB (`wgpu-core/src/command/transfer.rs`:1565) |
| **Gradient under a condition** | `bake_decal_composition.ps` (58 of 116 programs), `god_rays.ps` (4), `complex_post_process_blend.ps` (1), `view_mode.ps` | `textureSampleLevel`, or `textureSampleGrad` with the gradient taken before |
| Parallax | not in the list: fxc unrolled the loop, 50 to 55 samples in 54 programs, each step at its own mip | the same 25 steps without leaving early, or the gradient of the first coordinate for all. The second is cheaper and is a "Differences" row |
| Sampling after `discard` | 435 of the 1,062 G-buffer programs | the same in WGSL: the pixel goes on as a helper |
| `noperspective` | 36 families | `@interpolate(linear)`. In WebGPU's core; not on WebGL2 (`DownlevelFlags::LINEAR_INTERPOLATION`, 31.0.0) |

Not a problem, with the largest use:

| | Most used | Allowed |
|---|---|---|
| Textures a stage | 15 (`forward_water.ps`, `terrain_gbuffer_pass.ps`); 12 (`bake_decal_composition`); 8 (`gbuffer_pass`) | 16 |
| Samplers a stage | 6 | 16 |
| Uniform block | 5,120 bytes, the bones: 80, now and before | 64 KiB |
| Between the stages | 10 | 16 (`max_inter_stage_shader_variables`; the old count by components is gone) |
| Colour targets | 4 | 8, and 32 bytes a sample |
| Texture arrays, several samples, clip distances, wave operations, conservative depth, 64 bits | none | |

- **Depth clamping:** not used. Every rasterizer state starts with `DepthClipEnable` 1 (`state_descriptor::reset`, 0x3E2DC0). No instruction addresses that field, or the depth bias, in the effect compiler's copy (+5033Ch),
  and the two helpers that take its pointer do not write them (0x3E2E40, 0x3E2EA0). So WebGPU's default is right and `depth-clip-control` is not needed.
- **Formats.** `rg11b10ufloat` as a target and `float32-filterable` are optional features, `r16unorm` is native only. The first two need no request: frame.md uses `rgba16float` and reads its `r32float` without a filter.
- **Features to ask for:** `texture-compression-bc`, and `primitive-index` (frame.md 2.1). Nothing for shaders beyond that.
- **Small numbers for a draw** (`var<immediate>`): in 31.0.1 a web and native feature, but its text says browsers will have it "in the future", and the default size is 0. Not used; a moving offset does it.
- 16-bit integers (`SHADER_I16`) are native only, 16-bit floats (`shader-f16`) optional. Not used.

## 6. A proof for each program

### 6.1 What we have

| | Does | Lacks |
|---|---|---|
| `shaders/recover.py` | compiles recovered HLSL with the game's fxc and compares the bytes | our sources are not HLSL |
| `bloom_combine_proof.py`, `skin_scattering_proof.py`, `light_skip_proof.py`, `skinned_vertex_proof.py` | read the instructions of two compiled programs and compare them as expressions | the same; one program each |
| the off-screen Direct3D 11 runner (proof.md 1.3) | runs the shipped program on given inputs | needs a Direct3D device |

### 6.2 The proposal: read the shipped program and run it on the processor

The shipped set uses few kinds of instruction: 78, saturating forms and data blocks counted. A program that runs them is small, and it knows Direct3D's rules exactly: NaN in `saturate`, in `min`, in conversions.

- **Reference side:** `renderer/programs`, a Rust crate for tests only. It parses the shipped file into typed instructions (the reader that the four scripts share is the start) and runs one pixel or vertex. It keeps four pixels together for derivatives.
- **Our side:** the WGSL entry point, wrapped into a compute pass that reads inputs from a buffer and writes 32-bit results. It runs through wgpu on a processor driver (lavapipe) every day, and on real cards before a release.
- **Textures** are not sampled by a card on either side. Both sides get the same answers from a list: call n of this pixel returned this value. That takes makers' filters out of it. The coordinates, mip and offset that each side asked for are compared too.
- **The interpreter itself is checked** against the Direct3D 11 runner, once for each kind of instruction and once for each family. Then the daily proof needs no Direct3D.
- **It also finds the NaNs.** It notes every instruction whose result was NaN or infinite, for each input. Only at those places do our sources use the guarded forms of 4.3.

This agrees with proof.md 1.3 in inputs and limit. It changes only who plays the original.

### 6.3 Inputs and limits, set before any result

| Inputs | Why |
|---|---|
| 1. The four maps' real material rows, with 64 pixels each from recorded stages | what players see |
| 2. Each argument at its ends and beside them: 0, 1, -1, least and most of section 3.2 | cuts, divisions |
| 3. 4,096 random ones for each set of switches, from a fixed seed | the rest |
| 4. Inputs that break things: zero normals, zero alpha, w near 0, strength -3.4e7 | NaN |

| Result | Limit | Why this one |
|---|---|---|
| Formulas, as 32-bit floats | 0.1 % or 1e-6, whichever is more | proof.md 1.3 |
| What lands in a target | half a step of its format, before rounding | then a rounded value differs by one step at most |
| Cut or kept (`discard`) | equal, except where the tested value is within 1e-6 of the threshold; those are listed | a hole is not "nearly" |
| Coordinates asked for | 1/1024 of a texel at the largest mip | under what a filter resolves |
| Clip position | 1/256 of a pixel on 2560x1440, 1e-6 in depth | cards place vertices on a grid of 1/256 |
| Neutral values (2.3) | bit-equal inside the interpreter, for all but the missing normal map | the claim is "the same number" |

- **For the G-buffer:** each of the 143 sets runs the shipped program of its own key against our one program with that material's row. That proves the switches and the neutral values together.
- **It must be able to fail** (proof.md 9). Five faults are planted and must be found: green read as red in roughness, `mix` in place of `lerp` with an infinite operand, a transposed matrix, the alpha test on the second layer's alpha, the tiled mask
  turned the other way.
- **The limits do not move after a result.** A difference over one is either a fault or gets listed in 6.4 with its cause and with a bound that is counted from the two programs' steps, never from what came out. The proof ends with 0 only if
  nothing else is over a limit and nothing listed is over its bound.
- When a program is meant to differ, the proof is run against the function before the change, and the change gets its row in "Differences".

### 6.4 What it says, for steps 1, 2a and 2b

`renderer/shader-proof`, run by hand: it needs the shipped programs, a game folder and lavapipe, and refuses any driver that is not the processor's. The same inputs every time.

- **Inputs as made, not as 6.3 has them.** There are no recorded stages yet, so row 1 is every material of the live game's content with made-up vertices and texels. Of 5,808 materials with a surface 5,451 are drawn whole; the other 357 ask for something
  of step 2c or 12 and are left out by name. That is 150 shipped programs, 6,394 pairs of a material and a kind of vertex, 2,170,496 pixels. A fifth
  kind of input is there for a listed cause: a dark first layer that covers a bright second one all but for a trace.
- **The reference is the stock archive.** Releases added 3,156 programs to these four families for ports; some follow the look of an older build and are none. 18 materials, all of ports, have no stock program and are **not proven**.
- **Two switches do nothing in a pixel program** and not all their values were compiled: `WIND_MOTION`, and `ALPHA_TEST_CONSIDER_VERTEX_BLEND` without an alpha test. The proof takes the value that exists.

| Compared | Numbers | Beyond the limit | Listed | ...at most, of the bound |
|---|---|---|---|---|
| Clip position, motion, normal, tangent, binormal, uv, alpha of 65,536 vertices, kinds 1 and 2 | 1.2 million | 0 | | |
| Cut or kept: materials' pass, and `z_only` against the thin pass | 2,170,496 and 573,376 | 0 | | |
| Smoothness, Fresnel, translucency, specular intensity, emission | 1.9 million each, emission 632,160 | 0 | | |
| Base colour as stored | 5,845,212 | 0 | 2, by up to 1.6 limits | 0.11 |
| Normal as stored, put into the shipped encoding | 3,896,808 | 0 | 134, by up to 55 limits | 0.30 |
| Places asked of textures | 18,236,672 | 0 | 360,210, by up to 48 limits | 0.54 |
| Sampler, times read, what only ours reads | 20 million | 0 | | |
| Neutral values: 183 pairs of shipped programs, with a texture and without | 529,408 | 0, bit-equal | | |

**So the proof ends with 0.** The listed differences (`shader-proof/src/listed.rs`). A step here is one rounding to 24 bits, 2^-24 of the number:

- **Places on a tiled mask.** A place is a sum of products as large as the uv times the scale, up to some 160 repeats from the origin, and the limit of 1/1024 of a texel does not grow with it. Bound: the steps on each term, times the
  term. Ours has four on the products and two on the offset; the shipped order has six, two, and four more on the angle.
  **Ours is the nearer one to the place that the author's scale and angle name:** 1.02 limits off in the mean and 20.5 at most, the shipped 1.78 and 39.3. So most of what is listed is the shipped program's own error, which our first order of the sum
  shared (22,193 of 12.3 million were over the limit then). 0.02 of a texel at most.
- **Normals straight away from the eye.** The shipped encoding divides by `sqrt(8 - 8 z)`, which goes to 0 there, and a step of z is as large as what is left of `1 - z`. Bound: the angle between the direction that the encoding gives back for our normal and the
  farthest of those for the same normal with each number moved by all the steps that both programs take (16, or 26 between two layers). All 134 lie within 13.6 degrees of straight away, where nothing is seen. They are 2.3 degrees apart at most with these inputs, and were 8.4 with others: the bound itself grows without end towards that direction. Our own encoding has no such place.
- **Colour of a bright layer under a dark one.** `b + w (a - b)`: where the dark first layer covers all but a thousandth of the bright second one, two numbers near 1 nearly cancel and their roundings are left. Near a light of 0.0008 the stored
  colour is about 0, its limit the smallest, and the encoding makes a step of light 27 times as large. Bound: the steps of the mix and what WGSL allows `log2` and `exp2` in the weight, through the encoding. It is 1.6e-6 of a colour whose step in the
  target is 3.9e-3. (The encoding itself subtracts nothing that matters here, as this note had it before.)

What a card may do otherwise by Direct3D's own documents is not counted as beyond: a clip position in 8 % of the vertices, 69,866 places, 34,094 numbers of emission, 682 of normals, 6 of colours, 87 cuts.

**The planted faults,** as numbers beyond the limit with the fault and without it:

| Fault | Found by |
|---|---|
| Roughness from red | smoothness 917,067 and 0; normals 324,793 and 0, for the details of a normal fade with roughness |
| `mix` in place of `lerp` | base colour 91,325 and 0 |
| Alpha test on the second layer | cut 128,520 and 0; cut of `z_only` 123,502 and 0 |
| Tiled mask turned the other way | places 957,919 and 0 |
| Projection transposed | clip depth, w and motion all, and 0 |

**NaNs.** The shipped programs make them in 1,544 of the quads at the ends of their arguments (0 times infinity in the weight of two layers) and with most broken inputs. Ours gives a number at each.

Not proven: a card. Filters, mips and sRGB are the card's (6.2), and another driver may fuse and reorder otherwise.

### 6.5 What it says, for steps 3 and 4

The same program and the same rules. The inputs: all 209 materials of decals on made-up surfaces, and the weather of every project that is read, 43 different ones, of both kinds. The programs are those that players have: 0.26g's stock ones, and
the released ones for the maps with 0.11e's sky and for London, Rudnya and the shooting range, whose tone curve a release changed.

| Compared | Numbers | Beyond | Limit | Worst, share of it |
|---|---|---|---|---|
| Decals: in the box or not, painted or not, cover, colour, parameters | 191,744 pixels, 94,826 of them painted | 0 | equal; 0.1 %, or 1e-6 where that is more | 0.04 |
| Decals: places in textures, samplers | 731,844 | 0 | 1/1024 of a texel | 0.05 |
| Decals: normal, turned into the shipped one | 189,652 | 0 | 0.1 %, or 1e-6 | 0.98 |
| The table of air and haze | 31,488 | 0 | 1 % | 0.93 |
| Sky without clouds, 5,504 directions | 16,512 | 0 | 0.1 %, and what 2e-5 of a radian changes | 0.33 |
| Clouds: places, seam, samplers, mips of the normal map | 112,912 | 0 | the same angle | 0.23 |
| Sky with both layers of clouds | 16,512 | 0 | as without | 0.43 |
| Fog: what it leaves and what it adds | 22,016 | 0 | 0.1 %, and the steps of a float at the place | 0.18 |
| Tone curve, dark turned blue, encoding, darker edges | 55,728 | 0 | half a step of 10 bits | 0.001 |
| Place in the cube of colours, sampler | 74,304 | 0 | the same half step; equal | 0.82 |
| Sharpening; the player's gamma | 24,576 | 0 | 1e-4; a quarter of that half step | 0.004 |

- **The limit of the table** is the shipped program's own: it adds ten to twenty steps to a place 6,357 km from the ground's middle, where a 32-bit float has steps of half a metre. That is 4 m, 0.4 % of the haze's density, once sent and once taken. Ours is worked out in 64 bits at loading.
- **The limit of the sky was corrected once.** The angle comes from `atan2`, which lavapipe has to 2e-5 of a radian. That was first allowed near the sun only; three numbers at the horizon were over by up to 4.3 limits, as the haze is steep there. Now the shipped program is run at both ends of that
  angle, and what it changes there is added.
- **What it found in ours:** the light that the eye is used to was held within its bounds after it had been raised to 0.001 and not before (70 numbers). Mended.
- **A second witness, for the whole renderer.** The shipped programs were run by another interpreter than `programs` too, at exact angles in place of the dome's corners, and compared with what `Light` holds after a real frame on lavapipe: Vector by day (400
  directions), in the evening (47) and in rain (46). Limit: 0.1 %, half a step of a 16-bit float, and what 1.5 of 255 steps of the texture decoder change. None is beyond, the worst has 0.48 of its limit; the median is off by 0.06, 0.08 and 0.23 %. With the camera
  turned by 90 degrees 374 of the 400 are beyond. This holds what `shader-proof` does not see: the ray of a pixel, the bindings, the formats.

| Planted fault | Numbers beyond, where it shows most; 0 without the fault |
|---|---|
| The picture upside down | places: 243,937 |
| Painted behind the box | painted: 5,765 |
| Fades from where it is cut | covers: 176,573 |
| What covers the colour covers the parameters | covers: 84,280 |
| Roughness in place of its opposite | parameters: 94,817 |
| The flat normal under a bumped one | normal, as shipped: 83,432 |
| A normal on the far side of the octahedron's seam | blends between: 3,279 |
| The clouds turned by a quarter | places: 23,236 |
| The sky upside down | with its clouds: 15,988 |
| The glow opposite the sun | air, haze and glow: 13,927 |
| Fog in kilometres | with its clouds: 13,017 |
| Dust as dense above as below | with its clouds: 1,899 |
| The clouds behind the stratosphere | with its clouds: 3,763 |
| The other table | air, haze and glow: 15,267 |
| A row of the table farther | air, haze and glow: 14,739 |
| A seam across the clouds' normals | steps of normals: 226 |
| Gamma twice | in the cube: 40,436 |
| 0.11e's colours with 0.26g's gamma | in the cube: 5,177 |
| The dark turned blue before the curve | in the cube: 28,503 |
| The cube read from edge to edge | in the cube: 55,510 |
| The darker edges on encoded colours | encoded: 3,819 |
| No lens | in the cube: 927 |
| Sharpened by encoded colours | sharpened: 4,445 |
| Around the next pixel | sharpened: 7,449 |
| The player's gamma on a colour with its toe | gamma: 6,127 |

### 6.6 What it says, for step 5

The same program and rules, with the rows of real maps: the four by day, then 210 more projects whose probes or ambient lights differ. Each light is asked alone at places in it, at its edge and just past it, on four surfaces each; then all of a map together. For that the shipped
programs draw every light of the map in the game's order and are blended as its passes are, and ours finds them by its cells. A cube gives both sides the same smooth colours by direction, mip and number, so a wrong axis, mip or cube is another colour.

| Compared | Four maps | 210 others | Beyond | Limit | Worst, share of it |
|---|---:|---:|---:|---|---:|
| A cell names each light that reaches a place, against a search over all | 524,288 | 860,160 | 0 | none missing | |
| A probe's share | 87,112 | 422,832 | 0 | 1.1e-5, and what the place changes | 0.11 |
| A probe's diffuse light; its mirrored light | 258,996; 261,240 | 1,260,336; 1,268,412 | 0 | 0.1 % or 1e-6, and the same | 0.02 |
| An ambient light's share | 71,248 | 422,228 | 0 | as a probe's | 0.06 |
| An ambient light's colour | 213,744 | 1,266,684 | 0 | 0.1 % or 1e-6 | 0.0002 |
| All of a map together: diffuse; mirrored | 100,704 each | 568,368 each | 0 | the sum of what each may be off, blended | 0.03 |
| What the surface sends to the eye | 201,408 | 1,113,072 | 0 | 0.1 %, and that sum | 0.02 |

- **What the place changes:** the shipped programs find a place from the depth, by matrices of 24 bits. The bound is five roundings of the place and of the light's middle, and four of the normal. Ours is asked at both ends of each, and what that changes is added. It is known before any result.
- **The numbers that the game gives its programs** are worked out here from the project's file, a second time and apart from `scene`. They are held to 54 shares that the exe's own code gave for 8 lights of a map, turned boxes among them: 0 beyond, the worst 0.03 of 1e-4.
- **Kinds that no map has.** No probe of 0.69d is a ball or has its gradient. So the proof also runs Rudnya with its 62 probes in tiers made one of each kind, on both sides: 0 beyond.
- **What it found in ours:** a wide ball probe with a narrow side was lit in all the map past its fade. The game lights its rim and nothing past the radius (frame.md 10.4). Mended.
- **What it found in itself:** the reference turned boxes the wrong way round, so 9 of the exe's 54 shares were beyond and thousands of the lights in turned boxes. `scene` had them right.
- **Not compared:** what a cube's texels give (the card's filter), the game's flat-faced balls, its sums in 8 bits, the mip of `_diffuse` by neighbours, all rows of the plan; and the occlusion, which is 1 on both sides (0.11e's programs get the 0.4 that theirs has in the open).

| Planted fault | Numbers beyond, where it shows most; 0 without the fault |
|---|---|
| The probes of a cell in the opposite order | all, mirrored: 10,752 |
| The ambient lights of a cell in the opposite order | all, diffuse: 203 |
| One cell of fifty without its last light | the search: 306 |
| The edge of a probe's box outside it | a probe's mirrored light: 6,186; the search: 5,224 |
| A cube's smaller mips where its largest is looked for | a probe's mirrored light: 33,898 |
| As many mips as the file has | the same: 29,352 |
| A mip too far | the same: 24,164 |
| The next cube | a probe's diffuse light: 36,654 |
| Two axes of a probe's box swapped | all, mirrored: 5,392 |
| Two axes of an ambient light's box swapped | all, diffuse: 571 |
| Light from behind in front | a probe's diffuse light: 32,663 |
| Rays that leave a room without its walls | a probe's mirrored light: 3,826 |
| A surface's own way in a box that is no cube | all, diffuse: 42 |
| Every ambient light on what is mirrored too | all, mirrored: 323 |
| What is added turned with the rest | all, diffuse: 1,550 |
| Probes that only mirror give diffuse light | all, diffuse: 204 |
| Lights that an event took away | all, diffuse: 1,505 |
| No change with the height | all, diffuse: 2,220 |
| A surface's albedo as the file has it | to the eye: 30,122 |
| Roughness where the Fresnel is | to the eye: 26,120 |
| The probes of a tier one over another | to the eye: 90 |
| 0.69d's gradient upside down | all, mirrored: 889 |
| 0.11e's sky over its probes | all, diffuse: 624 |

**Where the players' programs come from:** the archives of the released patches, by name and key, as for 6.5. For this step 48 more: `environment_probe_lighting.ps` 8, `environment_probe_tier_falloff_*.ps` 6, `ambient_light.ps` 24, `apply_ssao_and_hba.ps` 2, `composition.ps`, and one each of
`apply_ambient_lights.ps`, `environment_probe_box_v011w.ps`, `environment_probe_sphere_v011w.ps`, `skylight_v011w.ps`, `skylight.vs`, `composition_v011w.ps`, `composition_v044a.ps`.

## 7. Order

The order of frame.md 10. What each step needs from here:

| Step there | Sources | Shipped programs to hold them to | Materials that need it, of the four maps |
|---|---|---|---|
| 1 depth and surface (**done**) | `lib/number`, `lib/space`, `surface`: world vertex, thin | `vertex_base` 1 and 2, `z_only`, `depth_accumulate` | all |
| 2a base (**done**) | `surface`: colour, normal, roughness, Fresnel, specular | `gbuffer_pass`, sets without cut and second layer | most |
| 2b (**done**) | cut-out and two sides; second layer; detail normal; translucency; emission | the rest of the 143 sets but the next line | Vector has 75 with a second layer or its cut |
| 2c | tint, rim, scrolling, detail colour, OLTA, parallax, `RARE` | the last sets | few |
| 3 | `decal` | `decal_base`, 5 programs | London 45, Radar Station 35 |
| 4 | `finish`, `sky`, `fog` | tone curve and grading, sky, scattering | - |
| 5 (**done**) | `ambient`, `lib/ambient`, `lib/cells` | probes, ambient lights, the last sum | - |
| 6, 7 | `lib/light`, `direct` | `sun_shadow`; lamps: 6 point and 6 spot programs, box, plane, capsule | - |
| 9 | `see_through`: unlit, lit, water | `forward_base` 12 on London; `forward_lighting`; `forward_water` | |
| 12 | `surface`: skinned, grass, wind | `vertex_base` 3 to 6, 11, `WIND_MOTION` | weapons, outfits |
| 14 | `see_through`: sprites, trails; `distort`, `rain` | `offscreen_particle_lighting`, 48 | - |
| later | `terrain`, `outfit` | `terrain_gbuffer_pass` (10 sets), `bake_decal_*` | none; 15 other maps |

**Before step 1:** the interpreter with the instructions of step 1 and 2a, and `#[shared]`. Both are needed by everything after and cannot be added cheaply later.

**For a viewer of still maps with light:** steps 1, 2a, 2b, 4 to 7. That is `surface`, `lib/*`, `ambient`, `direct`, `sky`, `fog`, `finish`: about ten sources, and no particle, bone or water.

## 8. For the plan

**Decisions** (proposed)

1. WGSL is written by hand from the recovered HLSL. No translated code in the renderer.
2. A switch is data unless it is cut, layers, parallax, rare, vertex kind, side or blend.
3. The proof's reference is the shipped file, run by our interpreter; Direct3D checks the interpreter.
4. The material parser knows every field. Dead ones by name, unknown ones are errors.
5. Target: 64 pipelines a map, 128 with everything.

**Differences:** accepted for the new renderer on 2026-12-24 and in the plan's table, part 6. Not among them are the two below, which are the owner's.

**For the owner**

1. **Maps that keep an older build's look** use 64 families of programs of ours (1.6). Recommended: the first version draws every map with the one set of sources. Afterwards each old look is held beside it, and what is only other numbers
   becomes a row of the map's settings. Nothing is copied as a second set of programs.
2. **Parallax** (stones, bricks: 57 materials, 0 to 5 on a map). Today only the highest shading quality has it. Recommended: keep it, always on, since it is part of the authors' picture; drop it only if it is measured to cost.

## 9. Open

| | What | Would be settled by |
|---|---|---|
| 1 | What reading 11 textures costs where the old program read 4 | step 2b on a quiet machine: the full program against one made for the set |
| 3 | The proof on recorded stages, and once on each maker's card | the recorder; the off-screen runner |
| 4 | Whether the game binds its default when the file is missing. The default is a ramp of 16 x 16 texels, red 16 x, green 16 y, blue 0, alpha 255 (0x3BC710) | `on_texture_loaded` 0x3BDEB0 and the callers of `get_default_texture` 0x3BC7B0 |
| 5 | How `wind_motion` 3 and the colour of a mesh choose between swaying and bending in each pass | `static_mesh_vertex_input*.h` against the shadow programs: the batched one uses `wind_scale`, the others do not |
| 6 | Which old-look families are only other numbers | comparing each of the 64 with its 0.26g sister |
| 7 | How much memory skinned meshes gain with one layout | vertex counts by kind over outfits and weapons |
| 8 | The programs that are not recovered to the byte (4.1): do they compute the same | the interpreter, HLSL's compiled form against the shipped one |
| 9 | Textures bound by material or by class | the `gpu` note |
