# The 0.26g renderer

What the 0.26g client draws, in which order and from which data: the frame's passes, the lights
and their shadows, the ambient and probe light, emission, the post-process; enough for an offline
lighting bake (light maps, or light baked into textures) to reproduce the game's own materials and
lights, and for replacing the light shaders (soft shadows, section 13). It is not about the
camouflage and decal bakes of [baked-textures.md](baked-textures.md), which bake G-buffer textures
for painted items.

Sources: the executable (SHA-256 `ac33d993...3bf153`, names from `tools/re-kit/v026g/`); the
shipped shaders (fxc's disassembly of the DXBC, and recompiled from source, section 12); a real
frame captured with RenderDoc through DXVK (section 11); the 0.10b source
(`~/Projects/survarium/vostok`, branch v0.10b, engine and shader sources) for intent, always
checked against 0.26g; and an abandoned real-time raytracing attempt (2026-10-27), which ran parts
of the executable under Unicorn and the shipped shaders on a GPU with D3D11. Tags as in the notes'
README: PROVEN (read at the address or in the shader given, or the shipped shader executed),
OBSERVED (seen in the captured frame), LIKELY, GUESS.

Shaders are in `resources.db` under `shaders/sm_4_0/<family>.<ps|vs>/<permutation>`
(`tools/re-kit/common/dbgrab`). A blob is a u32 count, that many 264-byte dependency records, then
the DXBC. The 0.10b shader sources are an older generation than the 0.26g blobs (section 14); the
bytecode is the reference. Every family, its permutations and source state, and the shader findings:
[shaders-026g.md](shaders-026g.md). Render options are the struct at `[0x2260498]` ("opt+X"); console names
from `options::register_console_commands` (0x3CD870), defaults from `options::set_default_values`
(0x3CD4D0). Blend states are the arguments of `state_descriptor::set_alpha_blend` (0x3E2EA0).

## 1. The frame

`renderer::render` (0x13D010) stores the scene in the renderer context at +416Ch (0x13D210), the
scene view at +4170h (what the stages read as the view), and the renderer's float clock (+2E4h) at
context+4140h (0x13D257), which is the `scene_time` shader constant (registered at
0x1498A6..0x1498EB). PROVEN.

`renderer::execute_stages` (0x13BCA0, renderer in EDI) runs a 27-slot stage vector (+150h/+154h)
in slot order, each non-null stage through its vtable+4 (0x13BE15). The constructor (0x139B40)
resizes it to 27 null slots (`cmp esi,1Bh`) and fills 23. Visibility, debug, view mode and screen
image are separate renderer members (+1E8h, +1E4h, +1E0h, +1DCh), not slots. Each stage tests its
own enable byte (opt+109h..+11Eh), all set to the same default (0x3CD54D..0x3CD5CB, LIKELY 1).
Classes, constructors and slots PROVEN; the names in the last column are the 0.21d PDB's
`enum_render_stage_type` with `clouds` removed (27 values, matching every class): LIKELY.

```
slot class (constructor, arg)               assigned  enable    0.21d name
  0  stage_shadow_direct (0x172330)         0x13A526  opt+109h  sun_shadows_accumulate
  1  stage_gbuffer (0x176BD0)               0x13A560  opt+10Ah  gbuffer
  2  stage_decals_accumulate (0x1784B0)     0x13A59B  opt+10Bh  decals_accumulate
  3  stage_accumulate_distortion (inline,   0x13A5E1  opt+10Ch  accumulate_distortion
     execute 0x17B4F0)
  4  stage_pre_rain (0x17B9D0)              0x13A61C  opt+10Dh  pre_rain_normal_modify
  5  stage_ambient_occlusion (0x17CEC0)     0x13A657  opt+10Eh  ambient_occlusion (SSAO, SSDO)
  6  stage_ambient_lighting (0x17F4F0)      0x13A691  opt+10Fh  ambient_lighting
  7  stage_lights, 0 (0x18EE40)             0x13A6CC  -         deferred_lighting
  8  null                                   -         -         light_propagation_volumes
  9  stage_shadow_mask (0x1A1180)           0x13A706  opt+111h  shadow_mask (the sun's)
 10  stage_atmosphere, 0 (0x1A39D0)         0x13A741  opt+115h  scattering tables + sky dome
 11  stage_composition (0x1A7280)           0x13A77C  opt+112h  composition (+ the sun)
 12  stage_atmosphere, 1                    0x13A7B8  opt+116h  atmosphere_on_geometry (fog)
 13  stage_forward, 1 (0x1AAB30)            0x13A7F5  opt+117h  forward_sky
 14  stage_screen_space_reflections         0x13A830  opt+113h  SSR, water
     (0x1AC870)
 15  stage_forward, 0                       0x13A86C  opt+114h  forward: opaque emission
 16  stage_lights, 1                        0x13A8A8  -         forward lighting
 17  stage_rain (0x1AD830)                  0x13A8E3  opt+118h  rain
 18  stage_particles, 0 (0x14BA90)          0x13A91F  opt+11Ah  particles_pre_distortion
 19  stage_apply_distortion (inline,        0x13A986  opt+11Ch  apply_distortion
     execute 0x1AE3B0)
 20  stage_particles, 1                     0x13A9C3  opt+11Ah  particles
 21  stage_volume_fog (0x1AE760)            0x13A9FE  opt+11Bh  volume_fog
 22  stage_foreground (inline,              0x13AA44  -         first-person models
     execute 0x1AF360)
 23  stage_postprocess (0x1AFD40)           0x13AA7E  opt+11Eh  post_process
 24..26  null                               -         -         debug_post_process, debug, shadow
```

Further runtime gates: SSAO/SSDO need `r_ambient_occlusion_quality` (opt+ECh) != 0 and
scene_view+284h (0x17D8BC); SSR needs opt+134h and `r_lighting_quality` (opt+D8h) >= 2
(`options::use_ssr` 0x3CD460); SSDO needs `r_ambient_occlusion_quality` = 3 and `r_ssdo`
(opt+106h) (`options::use_ssdo` 0x3CD440). PROVEN.

The data flow, one frame (light is linear HDR until the post-process):

```
gbuffer (1) -> normal, albedo, surface_parameters, position (linear depth), depth/stencil
  + decals (2) edit those three targets
  + sun shadow map (0) -> shadow_mask (9) -> sun_shadow_and_scattering
SSAO/SSDO (5) -> ssao_accumulator_full_x, ssdo_result
ambient (6):  accum_diffuse/specular  <- ambient volumes (x), probes (lerp), ambient lights (x / +),
                                         then SSAO (x, ambient diffuse only)
lights (7):   accum_diffuse/specular  += every visible point / spot light
composition (11): generic0 = albedo * (accum_diffuse + sun diffuse) + spec scale * (accum_specular
                  + sun specular)                           geometry pixels only (stencil)
atmosphere (10, 12), forward sky (13), SSR + water (14) -> generic0
forward (15): generic0 += emission                          ONE/ONE
rain (17), particles (18, 20), distortion (19), volume fog (21), first-person (22)
postprocess (23): luminance -> eye adaptation -> bloom -> tone curve, LUT, vignette -> AA
                  -> sharpen + gamma -> present
```

### 1.1 Render targets

`renderer_context::get_rt` (0x11C1D0) reads descriptor `index * A0h + 98h` of the target table at
context+119Ch. Names come from `rt_index_to_name` (0x162550, jump table 0x16272C). Formats from
`create_targets` (0x162DA0); HDR is 26 R11G11B10_FLOAT when the device feature level (+124h) is at
least 10_0 (0xA000), else 10 RGBA16_FLOAT (0x1631BE). PROVEN, and Unicorn-run.

```
index  name                          format
   9   $user$position                54 R16_FLOAT     linear view depth (41 R32_FLOAT with patch 343)
  10   $user$normal                  34 R16G16_FLOAT          G-buffer slot 0
  11   $user$normal_copy             (decals read it)
  13   $user$albedo                  28 R8G8B8A8_UNORM        G-buffer slot 1
  15   $user$surface_parameters      28 R8G8B8A8_UNORM        G-buffer slot 2
  20   $user$ssao_accumulator        R8, half resolution
  21   $user$ssao_accumulator_full_x R8, full
  28   $user$ssdo_accumulator        RGBA8, half
  29   $user$ssdo_result             RGBA8, full (t_ssdo_result)
  31   $user$accum_diffuse           HDR
  32   $user$accum_ambient_lights    RGBA8 (ambient lights, cleared to 1)
  33   $user$accum_ambient_lights_specular_mask  R8
  34   $user$accum_specular          HDR
   7   $user$accum_local_lights_specular  HDR   (local lights' specular when SSR is on)
   8   $user$sun_shadow_and_scattering    49 R8G8_UNORM
  39   $user$bloom_combine; 40..51 bloom levels, RGBA16_FLOAT
  52   $user$present                 RGBA8
  55   $user$generic0                HDR   composed scene colour
  56   $user$generic1                HDR   copy of generic0 for water; scratch of SSR, OLTA, post
  71   $user$mie_scattering          10 RGBA16_FLOAT, 256x128
  72   $user$rayleigh_scattering     10 RGBA16_FLOAT, 256x128
```

`stage_gbuffer::execute` binds 10, 13, 15 to RTV slots 0/1/2 and clears slot 3 (0x177BEE). The
formats of 9, 20..33 and 39..52: 0x163460..0x16373D (PROVEN). The shadow maps are separate
(section 4.3).

The position target's 11 bits (patch 343). Every stage after the G-buffer rebuilds its points from
target 9, made by `new_rt` (0x1629A0) with the format pushed at 0x163561. As R16_FLOAT its steps
are 2 mm from 2 m, 4 mm from 4 m, 8 mm from 8 m. Anything that takes a slope from neighbouring
texels sees them: patch 240's contact occlusion (5.6) rebuilds its normal and its sample angles
from them, and on a wall seen at a slant it drew occlusion in bands along the lines of equal view
depth, curved by the texel grid into arcs, which cross the wall as the camera turns (map 500's
corridor, the owner's spot 4, 2026-12-09: the change of the same wall points between two looks 6
degrees apart, blurred, mean 0.475 and 99th percentile 2.94 of 255; with the occlusion off 0.106 and
0.38). Patch 343 makes it R32_FLOAT (41), and `bytes_per_pixel`'s table (0x162910) gives 41 four
bytes (its 5 jumped through the jump table's missing sixth entry). 2 bytes a pixel more of video
memory (7 MiB at 2560x1440, the game's own count 364 -> 371 MiB); LIKELY none of the process's address
space (a render target is device memory; not measured on Windows). The bands: OBSERVED (headless
captures; `private/renders/image-stability/shade/`).

## 2. Geometry

### 2.1 Scene membership

The scene's every model is a pointer vector at scene+9B358Ch/+9B3590h: `engine::world::add_model`
(0x118430) appends through 0x14FE60/0x1525E0, `remove_model` (0x118540, through
`scene::remove_model` 0x14FF60) erases, `renderer::render` walks it (0x13D363). The camera's draw
lists are separate; a bake wants this vector, not what is visible. The world functions take
pointers to handles whose first DWORD is the scene / model (ABI in re-kit). PROVEN.

The scene's lights are at scene+9B7670h (section 4).

A static model instance (vtable 0x9F2B24) keeps its world matrix at +14Ch (16 floats, row vectors),
its surface records at +298h (64h bytes each, count byte +294h) for **all** LODs. The original
resource's LOD table (+128h through instance+290h) has three counts and three u8 index lists;
LOD 0 is the most detailed. A record's +38h is the render surface, +3Ch the model owner, +44h its
category flags: bit 0 drawn for the camera, bit 1 cast sun shadows (camera `select_models` mask 1
at 0x1B790D, sun shadow mask 2 at 0x17515E). A static explicit-LOD query tests bit 0 only
(0x16F4D5). A skeleton instance (vtable 0x9F0F24) has its records at +62D4h, count +62D0h. PROVEN.

### 2.2 Vertex layouts

Static (`static_render_surface::load` 0x16EA30; declarations 0x9CBFD0 / 0x9CC060): stride 28, or
32 when surface+48h is 4. u16 indices; vertex count +10h, index count +14h; `res_geometry` at +4
(+4 vertex buffer, +8 index buffer, +0Ch stride; each buffer's ID3D11Buffer at its +8). PROVEN.

The static loader keeps an array of float3 positions and float2 UVs on
the stack while it calculates the streaming factor. At 0x16EBE4 it takes
20 bytes per vertex. The call at 0x16EC6E to
`calculate_streaming_texture_factor` (0x1C83B0) takes another four bytes
per triangle at 0x1C83D1. Both call `_alloca_probe_16` (0x424CA0) which
aligns the new address then jumps to `_chkstk` (0x429F20). PROVEN.

A London test load faulted at 0x429F47 inside the second allocation.
Its largest surface had 43,565 vertices and 77,428 triangles, requiring
1,181,012 bytes for those two arrays. Budget both arrays together when
splitting surfaces. The 16-bit vertex indices can fit even when the thread
stack cannot.

```
offset  element      format
   0    POSITION     R32G32B32_FLOAT
  12    NORMAL       R8G8B8A8_UNORM
  16    TANGENT      R8G8B8A8_UNORM
  20    BINORMAL     R8G8B8A8_UNORM
  24    TEXCOORD     R16G16_FLOAT
  28    COLOR        R8G8B8A8_UNORM   (32-byte layout only)
```

The basic `vertex_base` VS (3584 bytes, SHA-256 `9d6621e5...97ce1a`) reads each basis vector as
`.zyx * 2 - 1` (the bytes are z, y, x; the fourth byte unused), keeps tangent and binormal as
authored (no cross product, no per-vertex normalization: lengths survive interpolation), and
transforms them by the world-view matrix with its columns normalized. UV is passed unmodified.
PROVEN (bytecode run on a GPU against a CPU decoder, 135 basis components under rotation,
non-uniform scale, reflection and shear).

Skinned, four bones (`skeleton_mesh_gpu_skinning_4weights::load` 0x1CD400, declaration 0xA7A6D8,
stride 48, u16 indices): PROVEN.

```
offset  element       format
   0    POSITION      R32G32B32_FLOAT
  12    BLENDINDICES  R8G8B8A8_UINT
  16    BLENDWEIGHT   R32G32B32_FLOAT   fourth weight = 1 - x - y - z, not clamped
  28    NORMAL        R8G8B8A8_UNORM
  32    TANGENT       R8G8B8A8_UNORM
  36    BINORMAL      R8G8B8A8_UNORM
  40    TEXCOORD      R32G32_FLOAT
```

Its VS (`vertex_base` type 3, SHA-256 `c80f0404...9eb10c`, 80 matrix slots) normalizes each
blended T/B/N before the world-view transform, unlike the static VS. It writes T/B/N to output
registers 0..2 (the static VS uses 1..3), so the static G-buffer pixel shaders do not pair with it.
The palettes: `update_render_matrices` (0x15A590) keeps current, previous and alternate vectors at
instance +229Ch, +290h, +42A8h, each entry `transpose(inverse bind * pose)` (inverse bind at
original+140h); `set_constants` (0x15A520) uploads current and previous, or only the alternate.
A cached palette is the last one computed, not necessarily this frame's: `mt_draw` can skip the
bone update for a culled or item-less player (0x24754F..0x247592). PROVEN.

Terrain draws with the static `vertex_base` VS and layout; only its pixel shader differs
(section 3.4). LIKELY (one basic permutation checked).

## 3. Materials

### 3.1 Finding a surface's shaders and constants

`render_surface::get_material_effects` (0x158870, surface in EAX): the material instance at
surface+1Ch and the variant key surface+48h select a record (+21Ch array, +220h count, 94h bytes
each, key at +24h; an unknown key gives the first) through 0x16B070. With no instance, or the
default-material switch (byte 0x1F1D991, the console's use_one_material) on, the key maps through 0x34D7D0 into the table at
0x1E1B7BC. The material effects' G-buffer effect is +2Ch; its techniques are a pointer vector at
effect +5624h/+5628h, a technique's passes at +8/+0Ch, a pass's VS +8, GS +0Ch, PS +10h;
`res_effect::apply_pass` always takes the first pass (0x3D724E). The G-buffer draw uses technique
0 (plus a quality bit, 0x1774B9); the depth prepass technique 9. PROVEN.

A pixel shader's constants are a table at PS+8: 18h-byte records (+0 class, float4 = 10h; +2
array count; +8 source pointer; +0Ch size; +10h the shared host, its name at host+20h, scalar
type at +30h). Read a material's value from the record's own source (+8), never from the host,
which holds whatever was drawn last. Its textures are bound by name: the hardware shader's
reflected descriptors at hardware+8F8h (54h bytes: name inline at +0Ch, bind point +4Ch) index the
material's texture list at PS+0Ch (pointers at +4); a `res_texture` has its ID3D11Resource at
+1ACh and its SRV at +1B4h. The shader family name is a pooled string at hardware+5D10h (text at
+10h). Unused reflected constants get no record (USED flag, 0x3D7A68). PROVEN.

### 3.2 G-buffer parameters (`gbuffer_pass.ps`)

Read in six shipped permutations (constant, textured, alpha-tested, roughness/Fresnel maps), and
for skinned materials in seven more run on a GPU. PROVEN for those permutations; the database
holds 5918 `gbuffer_pass.ps` blobs in 886 instruction variants.

| Input | Meaning |
|---|---|
| `solid_color_specular` (float4, offset 0) | linear multiplier of the base texture RGB; no extra 2.2 (the later source has one) |
| `specular_fresnel_roughness_parameters` (float4) | x, y: Fresnel offset and scale; z, w: roughness offset and scale |
| `t_roughness` | roughness = z + w * texture.**g** |
| `t_fresnel` | Fresnel = x + y * texture.**g** (green, not red) |
| `smoothness_multiplier` (offset 256) | written smoothness = (1 - roughness) * multiplier |
| `alpha_ref_parameter` (offset 248) | discard when base alpha is below it (alpha-tested variants) |
| `specular_color_parameter.x` (offset 64) | the specular scale, written to surface_parameters.w |
| `t_normal` | x = 2a - 1, y = 2g - 1, z = sqrt(max(1 - x^2 - y^2, 0)), normal (x, -y, z) normalized; only N is flipped on back faces |

Fresnel and roughness are separate parameters; there is no metallic. surface_parameters is
(Fresnel, smoothness, ?, specular scale). The `.z` channel was not read. GUESS: unused by these
variants.

**The specular scale.** The composition shader (`native-composition-small`, SHA-256
`d118f01f...a1f430`, rain off) is

```
diffuse = pow((abs(t_diffuse.rgb) + 0.055) / 1.055, 2.4)
out.rgb = diffuse * max(t_diffuse_accumulation.rgb, 0)  * debug_multipliers.x
        + t_parameters.w * max(t_specular_accumulation.rgb, 0) * debug_multipliers.y
out.a   = 0
```

with `t_diffuse` the albedo target and `t_parameters` the surface parameters (or their copy,
target 12 `$user$parameters_copy`; LIKELY), so the fourth channel scales all accumulated specular
light. An earlier reading called it scattering; that was wrong. Albedo is stored gamma-encoded and
decoded here. PROVEN (36 GPU cases of this permutation; the rain branch not checked).

**Wetness.** At draw time `stage_gbuffer::render_models` overrides the material's
`smoothness_multiplier` (stage host +40h) with scene_view+2DCh, or with 1.0 when render option
[0x2260498]+E8h is nonzero (0x177575..0x1775B7). The compiled value is not what is drawn. PROVEN for
the code; LIKELY that +2DCh is the weather's wetness.

The G-buffer compiler (`effect_gstage_default_materials::compile` 0x1DDD50) also binds
`uv_scrolling_parameters0/1` (0x1E10E1, 0x1E10F0): animated UVs exist; their use was not read.

**Specular antialiasing (#4288, patch 438).** The name of the material
constant is misleading if applied to the stored channel. The native sun
and local light programs use the green byte directly as roughness r
(after the sun's roughness multiplier). Their GGX alpha is 0.1 r + 0.5 r⁶.
The probe program picks coarser cube levels for larger r as well. A
front-facing sun test on the native composition shader at a multiplier
of one widened the half-peak angle from 0.8° at 32/255 to 3.1° at 152/255.
Thus the filter raises a **floor** on this value. A cap would sharpen the
highlights.

The material and terrain compilers both call compile_begin (0x1DE6E7,
0x1E4A65). After material overrides, for both shader request and effect
creation, patch 438 selects gbuffer_spec_aa or terrain_gbuffer_spec_aa.
The renderer context registers srp_gloss_filter just after scene_time at
0x149919. As with the time binding, register_constant_binding (0x3BCCC0)
keeps the float's address. The name holder lasts through that call and
the float lives for the process. The menu publishes the new choice on
Apply. At the view counter increment (0x13D2E4), the render thread
copies the latest choice to the float. Already loaded and newly loaded
materials therefore use one choice throughout the view.

With the switch enabled, the programs compute both derivatives of the
Lambert-decoded normal before quantization, on a 2×2 pixel quad of the
same primitive. The floor is min(0.55, 3.75 times the root sum of squares
of the derivatives). A constant normal has no effect. The filter leaves
coverage, position, albedo, normal and the other three material channels
alone. It cannot cover changes made later by decals. It needs no new
target or history. Test wet brick and moving weapon metal before
selecting. See `shaders/specular_aa_pack.py`.

**The wet pass (#4466).** In rain `wet_surface.ps` (the 0.21 maps' twin
`wet_surface_v021d.ps` of patch 130 the same way) reads the roughness r
of `parameters_copy` and writes over it:

```
wetness = saturate(w * rain_shadow * rain_density) * N.y     N the world normal; w = 1 where N.y > 0, else 1 - r
0.26g:  r' = 1 - saturate((1 - r) * (1 + 9 wetness) + 0.2 rain_shadow)
0.21:   r' = 1 - saturate((1 - r + 0.1 rain_shadow) * (1 + 20 wetness * rain_density))
```

A surface facing up under open sky (wetness 1) leaves it at 0, a mirror
of the sky: in 0.21's program whatever r was, in 0.26g's for any r up to
0.92, so for every floor the filter above writes. PROVEN (both programs'
bytecode). The top of a wet pipe is then a line of sky along it, about a
fifth of the pipe's height. Measured on a rail of School v0.21 in rain
(2560x1440, vertical field of view 80, the camera stepped an eighth of a
pixel up at a time, no temporal antialiasing; the row's luma of 255 over
a background of 77):

| The rail | Before | With the filter |
|---|---|---|
| 1.2 pixels thick (40 m) | 86 to 151 (lit in two steps of eight) | 85 to 91 |
| 4 pixels | 85 to 158 | 85 to 94 |
| 7 pixels | 132 to 158 | 86 to 100 |
| 16 pixels | 141 to 152 | 113 to 130 |

The release draws the same: 85 to 156 with FXAA or no antialiasing; its
TAA holds the far rail at 83 to 88 at rest.

The pack `wet-gloss` adds a filter to both programs behind the same
`srp_gloss_filter`. From the normal target as it was before the rain
(the pass reads its copy), with l, r, u, b the pixel's neighbours:

```
across = max(|N - N.l|, |N - N.r|),  down = max(|N - N.u|, |N - N.b|)     0 for a neighbour off the screen
r'     = max(r', min(0.55, 0.9 * sqrt(across^2 + down^2)))
```

It is the slope the filter above measures inside a primitive, taken
between pixels, so it also sees a thing thinner than a pixel and the
turn of a pipe a few pixels thick. A flat wet floor has none and keeps
r' = 0. The gain is lower than 3.75: the wet highlight is the probes'
reflection of the whole sky, which a roughness of 0.4 already dims by
most (the probe program's mip and its BRDF table both take r; the rail
7 pixels thick above); 0.9
reaches the cap where one pixel's normals span the 35 degrees of a
pipe's sky line. At 3.75 a pipe 16 pixels thick had no line left (84 to
98). The row just inside a silhouette always has a far neighbour, so a
pipe's line starts one row down, and shows from about ten pixels of
thickness. On the same map's day nothing is wet and neither filter
changes the rail: its sunlit top comes and goes as plain coverage (113
to 163 over 107), which only TAA steadies. See `shaders/wet_gloss_pack.py`.

### 3.3 Emission (`gbuffer_emissive_pass.ps`)

Drawn by forward mode 0 (slot 15) with **technique 6** of the G-buffer effect, only when the
material-effects byte +0 is set (0x1AB6C1..0x1AB6E8). Its blend is RGB ONE/ONE ADD, alpha ONE/ZERO
(set at 0x1E11D4, `set_alpha_blend` 0x3E2EA0), so it adds to the composed colour. PROVEN.

Three shipped programs, run on a GPU (60 cases): PROVEN.

- dark: writes 0;
- constant: `solid_emission_color.rgb` (the compiler multiplied it by the configured intensity,
  0x1E0D1E..0x1E0D71; no gamma);
- textured: that colour times `t_emission.rgb` at the vertex UV; texture alpha ignored.

Flicker: `emissive_flickering_parameters = (frequency, amplitude, enabled, unused)`, default
(0, 1, 0, 0) (0x1E10FF..0x1E1123) unless `use_emissive_flickering`. When enabled > 0.5 the
colour is multiplied by `(1 + 0.5 * sin(frequency * scene_time * 2 * pi)) * amplitude`, else by 1.
`scene_time` is context+4140h (section 1). For a static bake, take the factor's mean (amplitude)
or its value at a chosen time. Output alpha is 0.

### 3.4 Terrain (`terrain_gbuffer_pass.ps`)

One basic static permutation (SHA-256 `69e4aa23...1b93f2`), run on a GPU (48 draws, all three
targets): seven textures and two constants, nothing else.

- `texture_mask`; `texture_diffuse_0..3`; `texture_detail_0`, `texture_detail_1`;
  `constant_tiles` (float4, one tiling per layer), `constant_detail_tiles` (x, y used).
- A layer counts when its raw mask value is above 0.001; weights are the mask divided by the sum
  of all four channels.
- colour = 0.5 * weighted diffuse + 0.5 * (detail0 + 0.00001 * detail1).
- surface_parameters = (0.04, (1 - colour.g) * 1.4, 0,
  2 - pow(1.5 * pow((abs(colour.g) + 0.055) / 1.055, 2.4), 1.9)), before the UNORM target clamps.

So terrain's smoothness and specular scale come per texel from its colour's green. PROVEN for
this permutation; normal-mapped and parallax terrain, and a zero mask sum, were not read.
Emission is separate from these seven layers: a terrain material's effect has the same technique-6
emission pass and material-effects flag as any other. LIKELY (read from the material graph, not
drawn).

### 3.5 G-buffer encoding

```
rt 10 normal              R16G16_FLOAT  view-space normal, spheremap encode
rt 13 albedo              RGBA8_UNORM   srgb_encode(colour) (3.2), a = 1
rt 15 surface_parameters  RGBA8_UNORM   x Fresnel, y smoothness, z translucency, w spec scale
rt 9  position            R16_FLOAT     linear view depth; P = depth * (eye ray) (R32_FLOAT, patch 343)
```

Encode (gbuffer_pass.ps, e.g. ce740883, 3368 bytes): n normalized view space,
enc = n.xy / sqrt(8 - 8 n.z) + 0.5. Decode (probe, composition, ambient shaders):
e = enc*4 - 2, f = dot(e,e), n = (e * sqrt(1 - f/4), f/2 - 1) (exact inverse; singular at
n.z = +1). Position is rebuilt as t_position.x * (s_eye_ray_corner.xy * (1 - 2uv) / .z, 1) and
taken to world space with m_V2W. surface_parameters.z multiplies the probe back-face irradiance
(N reversed) and the composition translucency term, so it is a translucency / back-light
weight (writes 0 in the plain variants). PROVEN (bytecode; formats 0x1632C5..0x16356A).
Stencil: geometry pixels have a non-zero stencil (composition, apply_ambient_lights and decals
test != 0 / a mask); bit 40h is the scratch bit the light-volume masks invert. LIKELY (states
read, the G-buffer's stencil write value not read). Depth-buffer format: not read.

### 3.6 The grass's outline (`gbuffer_pass.ps`, vertex type 11; #4474)

The owner, 2026-12-21, in a test build with SMAA: "all grass is not straight close up and at a
distance when it moves it shimmers" (map 100, `level_07/evening_3`, the grass west of the warehouse).

**What a blade is.** Grass is cards: `models/flora2/grass_green*.model`'s render meshes are 238 to
656 bytes, and every outline on the screen is the texture's alpha, never a mesh edge. The material
(`flora_2/grass_base`): `alpha_ref` 0.15, `two_sided`, the diffuse `textures/flora_2/grass_base.dds`
(2048 x 2048 DXT5, an atlas of tufts and branches). Its alpha is all but binary: 2.6 % of its texels
are between 0.02 and 0.98. The program (48 of the 60 installed for the vertex type test the alpha):
`sample a, tc, t_base, s_anisotropic; add a, a, -alpha_ref; lt; discard`. PROVEN (the material's
config, the blobs).

**Up close** a texel covers several pixels (three at a metre, six to ten at half a metre), and the
outline is the bilinear filter's 0.15 level of a staircase of texels: a scallop a texel long on every
slanted edge. Simulated from the texture, the outline is 0.26 to 0.32 texel off a smooth line on
average and 0.56 to 0.75 at the 95th percentile (3 and 4 pixels a texel); the level 0.5 would halve
that, but thin every blade by 0.35 texel a side. No anti-aliasing takes it out: it is the shape, not
its sampling.

**The pack `grass-edges`** (`srp-026g/shaders/grass_edges_pack.py`) puts four more reads before the
test in those 48 programs. Texels a pixel, f, is the longer of the two screen derivatives of the uv
times the texture's size (`resinfo`); m = saturate(2 (1 - f)) is 0 from one texel a pixel on and 1
from half a texel a pixel. While m > 0 the alpha is read at the largest level at the uv +- 0.5 m
texel on both diagonals, and the test takes their mean less 0.5 e |e| m, e = 0.5 - alpha_ref: the four
reads are the staircase through a filter three texels wide, whose level lines are straight, and
alpha_ref + 0.5 e |e| (0.211 for 0.15) is the level a straight edge of a binary texture has there
where one read has alpha_ref, so a blade keeps its width. From the texture: 0.10 to 0.12 texel off a
smooth line on average, 0.25 to 0.33 at the 95th percentile; the area drawn 1 % more; 0.6 % of what
was drawn no longer is, nowhere more than half a texel inside the old outline (the lump at a tip),
and nothing more than 0.7 texel outside it. Grass that is not magnified (m = 0) takes the old read and
the old test: nothing changes at a distance (the patch's count of 10.3 with the pack alone: 1.24 %,
1.28 % without, the wind's difference) or in the shadow pass (its own programs). Every other
instruction and the reflection of each program stay: the programs are the installed ones with
instructions added (`weapon-decal-uv/shaders.py`), not a build from source, which this family has
none of in the repository.

In the game (headless, 2560 x 1440, SMAA, the test build; the same blades half a metre away, 9
pictures each): a blade's two outlines were 0.59 and 0.78 pixel off a quadratic fitted over each 41
rows at the median, and are 0.42 and 0.59; its width 45.7 and 45.6 pixels. The pictures say more than
the number: `private/renders/shader-review/grass/`. Not measured: the GPU's time (four reads of one
texture more for each magnified grass pixel, a `resinfo` and two derivatives for every one).

**What the pack does not change.** Without a temporal filter a patch at 5 to 20 m changes by more
than 24 of 255 in 3 to 7 % of its pixels from one picture to the next 0.3 s later (wind alone; the
released exe and the test build, anti-aliasing off and SMAA alike): a blade there is thinner than a
pixel and the test is yes or no. The temporal anti-aliasing brings it to 0.25 %. With it, close blades
moving in the wind have speckled outlines and leave dotted trails instead (the released exe too; the
black among the speckles was the sharpen's, 10.3). LIKELY the cause: grass writes no motion
(`accumulate_motion_vectors`' two lists hold the skinned and the moved models, 10.1; the resources
do hold three `motion_vectors_accumulation.ps` programs for the vertex type, and no draw of them
was looked for), so the filter takes a blade's edge for a still one of the world. Open. The shadow a
blade casts keeps the old outline too (the shadow pass's own programs).

## 4. Lights

### 4.1 The sun

The current environment is inline at scene_view+118h: sun azimuth +40h and altitude +44h
(degrees), intensity +48h, linear RGB +4Ch. `environment_sun_direction` (0x34E020, environment in
EAX, output in ESI) returns the normalized direction the light travels:

```
d = (cos(az) * cos(alt), -sin(alt), sin(az) * cos(alt))      toward the sun = -d
```

`stage_lights::render_model_sun_lighting` (0x1918C0) uploads `sun_color` = RGB * intensity, no
gamma, no clamp (0x191FE3..0x192063), and places the light at `d * -1000` (0x19191F..0x1919DF).
PROVEN (instructions read; the angle conversion was Unicorn-run in the attempt). The later source
differs.

### 4.2 Point and spot lights

Every light of the scene, visible or not, is in the database at scene+9B7670h: (light pointer,
id) pairs of 8 bytes, sorted by id (`lights_db::add_light` 0x1BDE20). Authored lights
(`engine::world::add_light` 0x1189C0) and particle lights (0x14F200) both go there. A type-4
light (the sun) is not stored; its id goes to +2010h. PROVEN, Unicorn-run.

Light record (written by `fill_light` 0x1BD7F0 and `set_color_and_intensity` 0x1C9E40, read by
`render_light` 0x1949B0): PROVEN.

```
+204h  colour RGB, linear (packed bytes / 255, then pow 2.2)
+210h  intensity (apart from the colour)
+214h  position
+220h  umbra (full cone angle, radians)
+224h  direction
+23Ch  penumbra (full cone angle, radians)
+24Ch  spot falloff power
+25Ch  attenuation power
+260h  range
+264h  shadow transparency (from props +84h)
+2A9h  enabled (0: not drawn, 0x193504; +2A8h is a separate refresh flag)
+33Ch, +340h  diffuse / specular influence factors (unused by every shipped light shader)
+35Ch  flags: low nibble type (0 point, 1 spot); bit 5 casts shadows
+360h..+365h  point light faces +X, -X, +Y, -Y, +Z, -Z that may cast shadows
```

Radiance = colour * intensity. The shipped unshadowed point and spot shaders (point SHA-256
`b4264c8e...e73b827`, spot `d6bf8cd8...0097fc`):

```
attenuation = pow(max(1 - min(dist^2 / R^2, 1), 0.001), attenuation_power)
R = range                          (point)
R = range / sin(penumbra / 2)      (spot)
spot cone, c = cos of the angle to the axis:
  c >= cos(umbra / 2)                  -> 1
  c <  cos(penumbra / 2)               -> 0
  else pow((c - cos(penumbra/2)) / max(cos(umbra/2) - cos(penumbra/2), 0.0001), falloff)
```

The drawn volume is a sphere of radius range * 1.05 for a point light (0x1CB4BE) and a cone of
axial length range for a spot (`light::xform_calc` 0x1CAFB0). PROVEN (disassembly; the attempt's
renderer matched these curves numerically, not against the original pixel shader on a GPU).

Shadows: a light casts them when flags bit 5 is set and, for a point light, one of its face bytes
(`light::is_cast_shadows` 0x1C9DC0; a quality option can turn them off first: +271h, +26Ch,
[0x2260498]+9Ch). The shadowed shaders compute `saturate(visibility + shadow_transparency)`; the
filter is in [lobby-packs-046-069.md](lobby-packs-046-069.md), "What softens a shadow in 0.26g".
All 32 point/spot pixel shaders ignore `lighting_model`, `is_shadower` and the two influence
factors. PROVEN.

### 4.3 How the local lights are drawn

`stage_lights::execute` (0x193360), slot 7, PROVEN:

- Targets (0x193420..0x193484): RTV 0 `accum_diffuse` (31); RTV 1 `accum_local_lights_specular` (7)
  when `options::use_ssr` (0x3CD460) is on, else `accum_specular` (34). With SSR the local lights'
  specular is kept apart from the sun's and the probes'.
- The lights drawn are the scene view's visible-light vector (scene_view+14CDCh, filled by
  `stage_visibility`), in that vector's order. A light is skipped when it is disabled (+2A9h), or
  when the hi-Z occlusion option ([0x2260498]+12Dh) is on and the light is occluded (+270h) and
  not waiting for a refresh (+2A8h, cleared after the draw). Everything else goes to
  `render_light` (0x1949B0). There is no light count limit in this loop.
- Lights add up in the targets (one draw per light, or per face, blended ONE/ONE: OBSERVED in the
  capture, section 11).

**Volumes.** As in 0.10b (`stage_lights.cpp`, `render_light`): each light first marks its screen
area with a stencil-only draw of its volume (technique "mask local light"), then draws the
accumulator twice (techniques 0 and 1, the two stencil cases). Volume geometry: a sphere for an
unshadowed point (radius range * 1.05), a pyramid for a spot and for each face of a shadowed
point. LIKELY for 0.26g (the 0.10b code, the same geometry constructors 0x18EA20 / 0x18EB20 /
0x18ED30 in 0.26g); the draw sequence is OBSERVED in section 11.

**Point lights with shadows** (`render_shadowed_light`, 0x193630): six faces, each a 90 degree
pyramid. For a face whose byte (+360h..+365h) says it casts, the face's shadow map is rendered
(`render_to_hw_shadowmap` 0x190980) and the face is lit with the shadowed shader at once; a face
that does not cast is lit with the unshadowed shader. The face projection is
`create_perspective_projection(pi/2, 1, 0.025, range)` (0xEEE30; fov 0x9DA944 = 1.5708, near
0xA7A7A0 = 0.025): PROVEN. 0.26g adds a frustum test before the map is rendered (0x193AFA..0x193C3C;
a face whose test returns 2 skips its map): LIKELY a face outside the view.

**Spot lights**: one map, `create_perspective_projection(cone angle, 1, range/1000, range)`
(`make_spot_light_shadowmap` 0x190370: the near plane is the range by 0x91A8F0 = 0.001, at 0x1903A9). PROVEN, and
the same in 0.10b and 0.11e.

**Shadow maps** (`stage_lights` constructor, 0x18EF86..0x18F0CE): five shared depth targets,
format 53 `R16_TYPELESS` (a D16 depth buffer), 1024, 512, 256, 128 and 64 texels square
(`$user$shadow_map_size_1024` .. `_64`), created whatever the options. One map per size, reused:
every light (and every point face) re-renders its map just before its lighting draw, so nothing is
kept between lights or frames (unless a light has `static_shadows`). `shadow_map_size_index`
picks the size. PROVEN.
Patch 495 makes them `R32_TYPELESS` (drawn as D32_FLOAT, read as R32_FLOAT), the kept maps of a
`static_shadows` lamp (0x1C97D0, 0x1C9A40) too: D16's step at depth z is z^2 / (near * 65536), 4.5 cm at
5.5 m for a spot of range 10.3, 1.5 cm at 5 m for a point light's face.
They come from the render targets' pool, whose rows for them are of that format too
(`allocate_rt_pool` 0x11AAE0: 200 maps of 256, one each of 1024 to 64; some 55 MB in place of the 28 MB of
D16). A size or a format the pool has none of is logged as "out of rt pool" in red and made apart. A lamp's
kept maps go back when it is destroyed (0x1C9660), when they are made again at another size (0x1C9A40).

**Kept faces** (a light with `static_shadows`, +271h: the particle light's `StaticShadows`, as the
ported Fort's torches have). PROVEN (disassembly; each face's draws, casters and left-out casters
logged in a game on the ported Fort, 2026-12-21):

- The faces' maps are the light's own, made once at 256 texels (128 when the 64-bit size at
  [0x2260478]+1B0h is 1 GiB or less; 0x193771..0x193813, 0x1C9A40, whatever `shadow_map_size_index`
  says), each with a "draw me" byte (+272h..+277h) set.
- A light is made waiting for its first draw (+2A8h, the constructor 0x1C93B2): the first frame it is
  in the view's light list it is drawn even when the hi-Z calls it occluded, each face that passes
  the frustum test with every caster, and the flag is cleared (`stage_lights::execute` 0x19351F). A
  face outside the view then is drawn later, as any other draw.
- Afterwards `render_to_hw_shadowmap` draws a face again only while the camera is within the range
  + 1 m (+26Ch, `light::update_for_view` 0x1C9C00) and the shadow quality is above the lowest: when
  a moved caster the hi-Z does not call occluded is in the face (`has_models_for_shadow_pass`
  0x1908B0 over `select_models`' moved-only list) or the count of that list is not the face's last
  (+290h). The first draw stores the count of all its casters there, so the first frame the camera
  is that near, each face in view is drawn once more.
- The position `select_models` gets (EBP, scene view +54A4h) is the face's own eye by then, the
  light's: the detail levels of a face's casters do not depend on the camera.
- Any draw but the first left out every caster whose last hi-Z answer was "occluded" (0x190E5B..
  0x190E71; the surface's +61h is the answer of the last time it was in the camera's list, however
  long ago). So the second draw of a face, on coming near the light, dropped what the camera had
  last seen hidden and did not look at then: the torch's own pole, seen last through a wall and
  walked past (6 of the down face's 19 casters in the logged game, the pole among them). Its shadow
  was gone from every view until a player moved inside the light with the pole in sight, and then
  stayed: the picture a face kept depended on where the camera had been (the owner, 2026-12-21: a
  torch's shadow "appears only if you move close", "and never disappears after"). Patch 436
  (`kept_shadow_casters`, `light_shadow.caster_occluded` 0x190E6A) draws every caster into a kept
  face; a face drawn every frame keeps the game's test.
- Every face, kept or not, also leaves out a caster whose screen factor for the camera (+58h) is
  under the light's `min_screen_factor_for_shadow_casting` (+368h; 0x190E4E..0x190E59): its shadow
  comes in as the camera comes near, and a kept face holds the casters of the camera's distance at
  its draw. Distance detail decides it since patch 19's `detail_light_shadow_threshold`: Maximum
  keeps every caster, as 0.21d (`client_patch.md`, "Local lights' shadows"). PROVEN (disassembly).

**Samplers** (`register_samplers` 0x157730): `s_shmap_local` = filter 95h
`COMPARISON_MIN_MAG_MIP_LINEAR` (a bilinear 2x2 compare per tap), address CLAMP; `s_shmap`
(the sun's) = 94h `COMPARISON_MIN_MAG_LINEAR_MIP_POINT`. PROVEN for the filters (0x157DD1, 0x157CD3),
LIKELY for the address mode (EDI = 3 set at 0x15786D); the capture confirms (section 11).

### 4.4 The light shaders (`point_light_accumulator.ps`, `spot_light_accumulator.ps`)

16 permutations each, `____A_B___________________C`: **A** = the shadow quality
(`r_shadow_quality` 0..3), **B** = SSDO (`options::use_ssdo`: `r_ambient_occlusion_quality` 3 and `r_ssdo`), **C** = shadowed. A only matters when C = 1. PROVEN
(32 blobs disassembled, and recompiled from source, section 12).

Inputs: `$Globals` (cb0) `light_color`, `light_intensity`, `light_diffuse_influence_factor`,
`light_specular_influence_factor`, `lighting_model`, `view_to_light_matrix` (world -> light clip),
`shadow_z_bias`, `shadow_transparency`, `shadow_map_size`, `is_shadower`, then for a spot
`light_direction` and the cone cosines, then `s_eye_ray_corner`; `static_globals` (cb1, m_V2W and
screen_res used); `positional_lights_constants` (cb2: `light_position` (view space),
`light_attenuation_power`, `light_range`). Textures t0 `t_normal`, t1 `t_parameters`,
t2 `t_position` (linear view depth in .x), t3 `shadowmap_texture`, t4 `t_ssdo_result`. The two
influence factors, `lighting_model` and `is_shadower` are declared but unused. PROVEN.

Per pixel (PROVEN, from the bytecode; names are ours):

```
tc       = SV_Position.xy * screen_res.zw
P        = depth(tc) * eye_ray(tc)                         view space
N        = decode(t_normal.xy)                              Lambert azimuthal, z negated, clamped
f0, r    = t_parameters.x, t_parameters.y                   Fresnel at 0 deg, roughness
L, V, H  = normalize(light_position - P), normalize(-P), normalize(L + V)
att      = pow(max(1 - min(|light_position - P|^2 / light_range^2, 1), 0.001), light_attenuation_power)
diffuse  = saturate(NdotL * (1 - F(NdotL))) * att           F(x) = f0 + (1 - f0) (1 - x)^5
a        = 0.5 r^6 + 0.1 r;   D = min(a^2 / (pi ((NdotH a^2 - NdotH) NdotH + 1)^2), 1000)
k        = r / 2;  G = saturate(min(1 / (4 max(NdotL NdotV, 1e-6)), 1) * G1(NdotL) G1(NdotV))
           G1(x) = x / (x (1 - k) + k)
specular = NdotL * D * F(VdotH) * G * att
spot:      both * cone(c), c = dot(normalize(P - light_position), light_direction)  (section 4.2)
SSDO (B):  diffuse *= (0.5 + saturate(0.5 - 0.5 (dot(L, s.xyz) + s.w)))^6,  s = t_ssdo.rgba * (2,2,2,1) - (1,1,1,0)
shadow (C): see below; diffuse *= s, specular *= s  (spot: diffuse only where diffuse >= 0)
out0     = light_color * light_intensity * diffuse          accum_diffuse
out1     = light_color * light_intensity * max(specular, 0) accum (local lights) specular
```

So a light's diffuse is GGX-era: Lambert with a Schlick energy split, a GGX distribution with a
remapped roughness, Smith-Schlick visibility. The 0.10b shader (Beckmann, one packed
`sqrt(x/8)` target, `convert_to_linear_space` of the colour in the shader) is a different
generation: 0.26g writes linear light to two targets and the colour arrives linear from the CPU.
SSDO darkens a light's diffuse by the screen-space directional occlusion towards the light (it can
also brighten: the factor runs from 1/64 to about 11). PROVEN.

**The shadow lookup** (C = 1):

```
Pw     = m_V2W * (P + normalize(0.75 N + L) * 24 / shadow_map_size)     normal offset, view->world
p      = view_to_light_matrix * Pw;  p.xyz /= p.w
d      = p.z - shadow_z_bias
if 0 <= d <= 1:
  tc   = p.xy * (0.5, -0.5) + 0.5
  A 0,1: 4 taps at (+-1, +-1) / shadow_map_size       (each SampleCmpLevelZero is a bilinear 2x2)
  A 2,3: 16 taps, the 0.10b Poisson disc / shadow_map_size
  s    = saturate(mean + shadow_transparency)
else s = 1
```

The kernel is one texel wide whatever the light, its distance or its size; the edge's width on a
surface is one shadow-map texel there. Softness exists only as `shadow_map_size_index` (a coarser
texel) and as `shadow_transparency`. The normal offset is 24 / `shadow_map_size` metres
(9 cm for a 256 map, 2.3 cm for 1024): it detaches contact shadows a little. PROVEN.

**The lookup's start** (pack `lamp-shadow`, over the programs with patch 435's `srp_shadow_steps`; the 0.21
bodies, which start N * 12 / size (spot) or 24 / size (point) metres off and take no `shadow_z_bias`, too):

```
Pw   = m_V2W * (P + N h),   h = 2 texels * (|N.X| + |N.Y| + 0.4)
texel = 2 w tan(half the map's angle) / shadow_map_size,   w = P's depth along the lamp's axis, X, Y the map's axes
```

A tap compares texels up to 2 away (1 of the disc, 1 of its bilinear 2x2). Over the surface's own plane those
texels' depths differ from P's by up to 2 texels * (|N.X| + |N.Y|) / N.Z, which a start lifted by h without the
0.4 clears exactly: 0 for a surface facing the lamp, never more than the filter needs at a grazing one. The 0.4 is
for a normal map that turns N towards the lamp (sqrt(2) sin 16 degrees). The stock start is a constant, most of it
towards the lamp: 9.4 cm for a 256 map, through a duct's sheet-metal top, so its wall is lit where the lamp
does not reach. Nothing in it depends on the view.

Reckoned on the processor (branch `wip/duct-teeth-tool`, `ao-bake`'s `lamp-leaks`: the maps drawn from the level 0
triangles, 40 points a square metre; "by itself" is a lit surface striped by its own texels), stock -> patch 495
and the pack:

| | light in a lamp's full shade | a lit surface darkened by itself |
|---|---|---|
| Vector, level_07/day_4, 14 lamps | 73.1 -> 46.2 m2 | 0.22 -> 0.17 m2 |
| Vostok Radar 0.11, day_4, 18 lamps | 693 -> 685 m2 | 0.00 -> 0.00 m2 |
| level_04/day_4, 19 lamps | 37.2 -> 45.4 m2 | 81.2 -> 0.20 m2 |

What is left on the first and the last is the filter's own width, 2 texels past a caster's edge. Radar's is its data:

**A record's `z_bias`** is taken from the compared depth. 0.26g gives the program the whole of it (`light+350h` to
`stage_lights+21Ch`, 0x190536 and 0x19055D; a point's at 0x1937B8). 0.11e and 0.10b give it a tenth
(`render_to_hw_shadowmap`, 0.11e's 0x61CEC1). PROVEN. The depth is a perspective one, so at `z` metres from a lamp
of range `r` a bias `b` reaches about `b * 1000 z^2 / r` metres past a caster: 0.001 at 5 m of a 10.7 m lamp is
2.3 m, more than most rooms' floors and walls are apart, and what is lit behind a ceiling ends in a hard line where
the reach does. A map taken from a build before the change needs a tenth of its records' values.

Vostok Radar 0.11 has 0.001 on 13 lamps, as 0.11e; `v011w-lamp-bias-1.json` makes it 0.0001. Reckoned as above
with the pack, all with maps of 256 texels:

| | record's 0.001 | 0.0001 | 0 |
|---|---|---|---|
| light in a lamp's full shade, day_4 | 685 m2 | 173 m2 | 74 m2 |
| evening_4 | 725 m2 | 199 m2 | 83 m2 |
| rain_4 | 694 m2 | 179 m2 | 78 m2 |
| of evening's: over 25 cm behind the caster | 603 m2 | 99 m2 | 26 m2 |
| a lit surface darkened by itself, evening_4 | 0.0 m2 | 0.0 m2 | 1.9 m2 |

What 0.0001 leaves over the last column is the reach 0.11e's own value has: 86 m2 of evening's 199 are
`spot_light(16)`, 10 m over its ground, where that is 1 m.
Native Vostok (level_03) has 0.001 on 12 lamps, 13 in rain (1020 and 1165 m2; 135 with a tenth). Its v0.21 port has
it on 11, but the 0.21 bodies do not read it. Level 04, the lobby and the shooting range have 0.0001 on one, one and
three lamps that cast (35, 4 and 10 m2, of which the filter's own are 11, 1 and 5).
`lamp-bias-1.json` gives these four a tenth too (the owner, 2026-12-24): level_03 1020 to 135 m2, rain 1165 to 137, level_04's lamp 35 to 13,
the range's 10 to 5, the lobby's 4 to 1. For level_03 the reason is 0.11e's code, as above (where its records come from is not traced);
for the other three a tenth is chosen by these areas. Lit surfaces darkened by themselves: at most 0.1 m2 more on each with the pack.
Level_04's lamp gets 7.3 m2 of stripes with the released lookup: its edit ships with the pack lamp-shadow and patch 495 or not at all.

**Where a light adds nothing** (pack `light-skip`, `SRP_SKIP_UNLIT` in the sources): both terms are
exactly 0 before the SSDO factor and the shadow wherever NdotL is 0 (the diffuse term is
`saturate(NdotL ...)` and the specular one ends `* NdotL`) or a spot's cone factor is 0, and stay 0
through both: the SSDO factor is the sixth power of a value in 0.5..1.5, the shadow is a saturated
value or 1. The programs of the pack take the SSDO read and the shadow lookup (the normal offset, the
two matrices, the 4 or 16 taps) only where `diffuse != 0 || specular != 0`: the same instructions on
the same values where either is not 0 (a NaN compares not equal and takes them), and where both are 0
the 0 the lookup would have been multiplied into. The attenuation's floor of 0.001 keeps the terms
from being 0 beyond the range, so those pixels still take the reads. All of it is level-zero reads
(`sample_l`, `sample_c_lz`): no gradients inside the branch. The obb and plane spot programs
(`saturate(mean + shadow_transparency)` with no bias and no normal offset) get the same test, and so
does the shadow lookup of each shadowed 0.21 body of the lighting pack's programs. Not measured in
the game.

#### Point light face overlap

OBSERVED on revision 98, classic lobby, 2560×1440, shadow quality 3, Wine and DXVK on a
GeForce RTX 3060 Ti. Staying still through loading sometimes produced a bright flash. In a TAA
run the same floor sample near (2072, 1360) had the following median values. The last column
is the green component of `accum_diffuse` after both draws of the second face.

| Frames | Stencil after the −X mask | Before −X | After −X | After −Y |
|---|---|---:|---:|---:|
| 385 ordinary | 0x81 | 0.057 | 0.057 | 0.744 |
| 3 bright | 0x7e | 0.057 | 0.730 | 1.398 |

The light position, face transform and floor depth matched the same jitter phase eight frames
earlier. The −X back-face draw added the lamp once and −Y added it again. The jump preceded
exposure and TAA. It also occurred with FXAA and with ambient occlusion off. The cause of the
intermittent stencil result is still unknown.

`point-light-faces` checks the surface position before the normal offset. Rotate the vector from
the lamp to the surface from view to world space. Row 3 of `view_to_light_matrix` supplies the
signed face axis. Its dot product must reach the vector's largest absolute component within
`2 * view_depth / render_height` to leave rasterized edges to the stencil. At the sampled floor
point the vector was approximately (−0.19, −2.74, 0.80), well inside −Y. Returning black outside
the face leaves the stencil updates intact. The test precedes both the 0.21 weather selection and
the native fallback. Unshadowed spheres and spots keep their original programs.

For a repeatable comparison in the local client, a temporary D3D11 trace reversed the depth
comparison for just this lamp's −X mask for eight frames out of 32. It restored the state
before the accumulator draw. With the released shader the incorrect stencil led to a second
contribution on all 34 affected frames. With the new programs the sampled diffuse value was
unchanged across the −X draws on all 56 affected frames at FXAA / 150% and 56 at TAA / 100%.
The −Y face continued to light the floor. The trace is outside the game and the pack.

With ordinary masks, no frame exceeded its run's median scene luminance by 8% across 421
lit lobby frames at TAA / 100%, 378 at FXAA / 150% and 294 at FXAA / 150% with AO and SSDO
off. The same held in an empty map 129 replay at (49.50, 10.10, 21.80) looking along
(0.07, 0.55, 0.90), vertical FOV 65°. The new program ran on all 380 measured frames there.

### 4.5 The sun's cascades and their cache (`stage_shadow_direct::execute` 0x172E30)

Four cascades (`m_num_shadow_cascades`, options +C4h), each a light-space orthographic map placed
around the eye (`calculate_matrices` 0x174240, from renderer context +54A4h, the eye `set_v`
writes: its view at stage+806F8h + 40h x i, its projection at +807F8h, the camera's view at
+808F8h, view x projection at context +52A8h). Three cull rules choose a cascade's casters
(`prepare_visibile_objects` 0x1750C0, into the list at +400F4h + 800Ch x i): the scene's models
with mask 2 (sun shadows) in the cascade's frustum; with `r_csm_cull_min_screen_factor` (0xA71A37,
on) a surface whose screen factor (+58h, `scene::calculate_screen_factors` 0x150270 for every model
each frame) is under the cascade's threshold (options +68h.. x a quality factor); with
`r_csm_cull_in_previous_cascade` (0xA71A36, on) one the nearer cascade holds whole (0x173FC0, its
box and the box moved along the sun); `r_csm_cull_shadow_outside_frustum` (0x1F1D9A5) a third
(0x1740D0). Each entry keeps whether it crosses the cascade's edge (`test_inexact` 3; 1 inside, 2
outside). PROVEN (instructions read). Patch 399 asks 0x173FC0 once for each run of surfaces of one
model and transform, the answer the same (it reads of a surface only those two).

**The cache (`r_use_csm_scrolling`, 0xA71ACF, on).** A cascade keeps the depth of its static
casters from frame to frame. Two maps a cascade: the cache (+80C0Ch + 4 x i) and the frame's map
(+80BFCh). Each frame:

```
O      = the world origin through this frame's view x projection, in texture space (+80C1Ch)
map    = copy_shadow_map(cache) moved by O(last kept) - O                  (+80C4Ch the last kept)
casters this frame (C, +400F4h) against the frame before's (D, +60124h):
  dynamic (B, +200C4h): a skinned or moving model (+115h), material kinds 8/10h/20h/40h,
                        a material with +5 in cascade 0 (0x172BF0)
  static, drawn into map (A, +94h): new to the cascade, or across its edge the frame before
  static, not drawn: in D and inside it the frame before: the scroll is to have kept it
A is drawn (stage_shadow_direct_static) when the count of C differs from D's, when the cascade
  was flushed, or when O moved 0.001 or more in any axis (0x173F10); else not
cache  = map (CopyResource from D3D 10.1 with r_csm_depth_stencil_copy, else copy_shadow_map)
B drawn into map (stage_shadow_direct_dynamic); D = C; O(last kept) = O
```

The split of C (0x173250..0x1732D9) searches D for each static caster with `find` (0x1762E0), a walk
from D's start to the first caster of the same surface: the cached casters times D's length a frame.
Patch 326 (`shadow_caster_find`) does the split with a table of D's first caster by surface, which
gives the same answer for every caster (client_patch.md 3.142). It also keeps the material's part
of 0x172BF0's answer (wind_motion, a skinned vertex type) in the caster's byte +5 at the push into
C (0x17556B) and reads only the model's movable byte and use_one_material at the split: a
material's records are not written after the model is made; those two are, by game code and the
console, at any moment.

Between the scroll and A each cache is cleared (ClearDepthStencilView 0x173733, when byte 0xA6F845
is set), which the CopyResource copy-back then overwrites whole. The scroll is a draw writing
depth (`copy_shadow_map.ps`: the cache at the pixel's place plus the scroll, less its depth
change); with a scroll of 0 it writes every texel as it reads it: the map was byte for byte the
cache after it in all 15 528 cascade-frames with a scroll of 0 (4000 frames of a 16-player replay) (a d3d11 proxy copied both
after each scroll draw, 2026-11-29). OBSERVED. Patch 230 (`shadow_cache_kept`) makes such a
cascade's map with CopyResource and, when no static caster is drawn into it that frame, neither
clears nor copies back its cache, which already holds the map.

`flush_cascade_cache` (0x172CE0, EDI the stage, ESI the cascade) clears both maps, the four lists
and both offsets and marks the cascade flushed (+80C7Ch + i), so every caster of the next pass is
new and drawn. The stage flushes every cascade each frame while its byte +2Ch is set (`cache_reset`):
from its constructor and whenever the renderer says the scene changed or the sun did (renderer
+18h, +19h: `prepare_scene_to_render` 0x13C9A0, `scene_view::need_recalc_atmosphere` 0x15E350),
for 100 frames (its count +2Dh). The list of changed boxes it also flushes by (scene +120148h) is
never filled in 0.26g: a model that moves or appears does not flush the cascade it is in.
PROVEN (instructions read).

**What a camera cut does (OBSERVED, School (v0.69), 2026-11-28).** The ground at terrain_06
(-54.2, 18.25, 110.86) is shaded in 0.69d and in a capture that starts there or walks there (1 m
steps from the gym, 42 m away: RGB 75,72,68 over the ground); it is sunlit (113,100,79, the
building's band of shade kept) after the camera jumped there from the gym, and stays so, through
more jumps back and forth, until the camera has been far enough away (80 m) and comes back. From
terrain_06 and back again: jumps of 30 and 35 m along +x keep the shade, 40, 42, 45 and 50 m lose
it, 60 and 70 m keep it; +z 42 m loses it, -x and -z 20 to 60 m and +x 10 and 25 m keep it; a
180-degree turn keeps it. `r_use_csm_scrolling off` keeps it after the gym's jump;
`r_csm_cull_in_previous_cascade off` and `r_csm_cull_min_screen_factor off` do not. So a caster that
a cascade holds before and after a jump of that size, inside it both times, is neither drawn again
nor carried over by the scroll; which step loses it (the copy's offset, its depth range) is not
read. A player meets it after any cut of the eye of that size: a respawn, the death camera, a
spectator's switch to another player. Patch 222 (`sun_shadow_cut`, site
`shadow_direct.cascades_placed` 0x172FBF) sets the stage's own reset for one frame (+2Ch 1, +2Dh
101: flushed that frame, cached again from the next) when the eye moved over 2 m since the frame
before.

### 4.6 The sun's shadow on the screen (`stage_shadow_mask::execute` 0x1A1910, `sun_shadow.ps`)

Slot 9 turns the cascades into `$user$sun_shadow_and_scattering` (R8G8: x the lit part, y how thin
the shade is, for the light through leaves), which the composition reads.

**The cascades** are four squares of 10, 30, 75 and 240 m (`sun_cascade` +10Ch, depth bias +110h:
0.00005, 0.0001, 0.0005, 0.001; logged in a game, 2026-11-29), three at `r_shadow_quality` 0 (a
second list, 8CCh after the first). Each is an orthographic map along the sun, 512 texels a side at
quality 0, 1024 at 1 and 2, 2048 at 3 (`sun_shadow_map_size` 0x3CF260): a texel of 1, 2.9, 7.3 and
23 cm at 1024. `calculate_matrices` (0x174240) places a square ahead of the view, its back edges
through the view's near corners (the next one's through the points where the view leaves the one
before), and moves it in steps of 4 texels: the squares do not turn, so a caster's texels are the same
from frame to frame, and an edge of shade stands still while the eye moves (OBSERVED 2026-11-29: a
still camera, the cascades placed around an eye walking 6 m, the same edge in every picture).

**One cascade a pixel.** The stage first draws each cascade's volume (the cuboid of its view x
projection, context +52A8h + 40h x i) into the stencil, the last cascade first, with a reference
of its own (1, 2, 4, 8): a pixel keeps the nearest cascade that holds it. Then a full-screen
`sun_shadow` pass a cascade, the last first, over its own pixels: its map (`t_cascaded_shadow_map`,
context +5298h + 4 x i), `view_to_shadow` (context +5198h + 40h x i, transposed), `z_bias`,
`eye_ray_corner`, `sun_direction_parameter`, `shadow_filter_radius` (1 at quality 0 and 1, else the
scene view's +178h, at least 1: LIKELY the environment's `sun_shadow_filter_radius`) and `cascade_index` (a
float no shipped program reads). Past the last cascade the target keeps its clear (1, 0: lit).

**The game's filter is a program a cascade** (`sun_shadow.ps`, permutation `____AB…C`: A the quality,
B sky shadows, C the cascade; rebuilt from the 32 blobs on branch `render/shadow-transitions`, 20 of
them to the shipped instructions and the other 12 to the same operations in another order):

```
place   = view_to_shadow x (P + N' x reach x cascaded_shadow_map_pixel_size x 16)
            reach = (2 + 6 (1.5 - |N' . sun|)) x max(depth x 0.02, 0.25);  N' = normalize(0.75 N - sun) in cascades 0, 1
quality 0, 1   4 compare taps at place +- (0.36, 0.18, 0.09, 0.09) texel by cascade
quality 2, 3   16, 8, 2, 1 compare taps by cascade, a Poisson disc of 2.4, 1.2, 0.6, 0.6 texels
               x shadow_filter_radius around place + 0.6 texel, turned by an angle hashed from the place
               in the map: frac(2^((fmod(x, 0.25) + 3) 3.204) x 2^((fmod(y, 0.25) + 3) 2.833)) - 0.5 rad
y              1 - saturate((depth in the map of the plain place - the taps' mean depth - 0.001) x 666.7) ^ 0.11
```

The hash's product is 3e5 to 8e5: its angle goes round about a thousand times a texel, so it is new
for any change of the place, and a pixel's place changes with any move of the eye (the pixel then
looks at another point). The disc is about the same size in the world in every cascade, drawn with
fewer taps the farther the cascade: smooth with 16 taps to 10 m, a dither of 8, 2 and 1 taps past it,
and the dither is drawn anew at every step. OBSERVED (Rudnya day, map 600, the ruined house 45 m away,
quality 2, 2026-12-09): a 3 cm step of the eye changes the house's wall in its tree's dappled shade
pixel by pixel, the same pose 0.3 s later does not. Where two cascades meet the texel and the filter
change at a line, and the line moves with every step and turn. 0.69d's `shadow_mask.ps` has no turned
disc: one compare tap, or a tent of 3 or 5 texels from 4 or 9 bilinear taps, the same in every
cascade, still a cuboid a cascade (`cascade_cuboid.vs`).

**Ours** (`srp-026g/shaders/sm_4_0/sun_shadow.ps`, pack `sun-shadow`, with exe patch 341): the same
place, the same y, no turn. The filter is a tent of whole texels from bilinear compare taps (7, 5, 3
and 3 texels by cascade at quality 2 and 3, 16, 9, 4 and 4 reads; 3 texels, 4 reads, at 0 and 1),
weighted by the place's own fraction of a texel, so it is a smooth function of the point in the world
and the same picture from any eye. In the last fifth of the way from the eye's place in a cascade's
map to its far edge the pixel is drawn from that cascade and the next one, mixed by a smoothstep
(patch 341 gives the pass the next cascade's map, matrix and bias); the next cascade's own last 5 %
leaves the place to this one; the last cascade fades into the light. The game's 0.6-texel shift of
the disc (a different distance in each cascade) is gone.

**Optional sun contact shadows** (#4290). The stage already binds the full resolution linear
depth, eye ray, normal and sun direction. Patch 341 sets `contact_shadow_parameters.x` on
every cascade including the last. Zero (the default) bypasses the search. With 0.25 the shader
projects a 25 cm ray towards the sun. It follows at most eight texels along its longer screen
axis, interpolating reciprocal depth and blending two neighbouring hit tests at each step.
The blocker must be above the tangent plane and close to the ray. A 6 to 12 cm thickness fade
limits shadowing from unrelated foreground objects. Contacts fade out between 12 and 24 m.
This takes at most a quarter of the remaining light after clouds and cascade blending. It
leaves the second channel unchanged and needs no additional target or history. Off-screen
blockers are unavailable. Check thin fences, steep slopes and moving grass in both renderers.

**The casters** a cascade leaves out by size on the screen (`prepare_visibile_objects` 0x1750C0,
`r_csm_cull_min_screen_factor`, on): a surface of a model whose +116h is set, its screen factor
(+58h) under the cascade's `r_shadow_cascade_<i>_max_screen_factor` (options +68h..+74h: 3, one not read,
7, 9 from the options' constructor 0x3CD817) times 1, 0.85, 0.75 or 0.5 by options +E8h. A static
caster is drawn into a cascade's cache with the LOD it has then (`get_surfaces` 0x16F390 picks the
camera's; `r_shadow_last_lod`, off, would take a coarser one) and keeps it until it leaves the
cascade. Distance detail High and Maximum change both (client-patches README, "Distance detail option":
at Maximum every caster in every cascade, grass shadows at every distance).

## 5. Ambient and indirect light (`stage_ambient_lighting::execute` 0x1826F0)

Order in a frame (0x182766..0x1828BA), all after the G-buffer and SSAO, before slot 7 (lights):

```
1 render_skylight            only if stage+E4h != 0 (constructor sets 0, 0x17F58D)
2 ssr_mask (fill, rt 36)     only if use_ssr
3 render_ambient_volumes     multiply accum_diffuse
4 render_environment_probes  lerp into accum_diffuse + accum_specular
5 render_ambient_lights      multiply (intensity <= 1) / add (intensity > 1)
6 apply_ssao_and_height_based_ambient   multiply accum_diffuse
```

So everything the ambient stage writes is in accum_diffuse (rt 31) / accum_specular (rt 34)
before any point/spot light is added. SSAO and height-based ambient multiply only that ambient
diffuse; they do not touch accum_specular and do not touch later light accumulation. PROVEN.
Who clears accum_diffuse in a normal frame was not read (stage_lights::clear_surfaces 0x192A30
clears it only on its not-ready path, to pow(0.125, 0.5) grey).

LPV: slot 8 is null and the composition binds `$user$lpv_accumulation` only as a name
(0x1A9496); no LPV pass runs. Sky AO: `effect_sky_ambient_occlusion` (stage+5Ch) and
`effect_filter_fog_ambient_occlusion` (+DCh) are created but not used by the 0.26g execute.
PROVEN for the execute path; the shaders exist (`sky_ambient_occlusion.ps` 74837bae...c58951).

### 5.1 Skylight (0x182440)

Technique 1 of `effect_skylight` filled over accum_diffuse; `skylight.ps` (7ef4a1f4...423971)
writes the constant `skylight_parameters0` = (m, m, m, 0), m = stage+E0h (1.0 from the
constructor), alpha 1. It is a flat replacement value, not sky lighting; 0.10b computed a
six-direction sky colour here. Normally off (stage+E4h = 0; the writer was not found). PROVEN.

### 5.2 Ambient volumes (0x182220)

Boxes from scene_view+1BD18h; per volume the light-mask pass then `effect_ambient_volume`
(0x1CF650) techniques 0/1 on the unit box: blend RGB ZERO / SRC_COLOR (multiply), stencil as for
probes; `ambient_volume.ps` (8d79c087...d5b7c6) outputs the constant `ambient_volume_multiplier`.
So a volume multiplies accum_diffuse inside the box, hard-edged; drawn before the probes, it is
overwritten wherever a probe has alpha 1. PROVEN.

### 5.3 Environment probes (0x180980)

Data. `object_environment_probe::load` (0x28F3B0) reads `radius`, `diffuse_multiplier`,
`specular_multiplier`, `enabled`, `texture`, `texture_blend_to`, `geometry` (default 0),
`probe_side_width` (default 0.5, 0x927A44), `smart_attenuation` (default 0), `affect_diffuse`
(default 1), `face_average_color_0..5`. `insert` (0x28FFD0) builds the render properties: outer
transform = the object transform, inner transform = the same with each axis length reduced by
side_width (0x2903BA..0x290417), radius, inner radius = radius - side_width. The render probe
(`set_properties` 0x1C36F0 copies properties to probe+4) has: +234h outer transform, +274h inner
transform, +314h location, +320h radius, +324h radius - side_width, +328h/+32Ch diffuse/specular
multiplier, +33Ah smart_attenuation, +33Bh affect_diffuse, +33Ch geometry (0 sphere, 1 box),
+35Ch mip count, +36Ch..+378h cubemaps (specular, diffuse, and their blend_to pair). PROVEN.

Draw, per visible probe (list scene_view+16CF4h, already sorted, (c) below): the light mask
(`effect_light_mask`, back faces, depth LESS_EQUAL, stencil INVERT on depth fail) on the probe
volume, then techniques 0 and 1 (front faces depth-tested / back faces untested, each stencil
EQUAL on bit 40h, INVERT on pass) of one of 16 effects at stage+14h + 4*idx,
idx = 8*geometry + 4*smart_attenuation + 2*blending + affect_diffuse (0x180F38..0x181109), the
class `effect_environment_probe_lighting<geometry, smart_attenuation, blend, affect_diffuse>`
(RTTI). Volume: sphere = du_sphere (540 indices) scaled by probe+324h (radius - side_width) at
the location; box = unit cube with the outer transform +234h (0x180BD2..0x180CD4). Blend for all
16 (0x18A3D5): RGB SRC_ALPHA / INV_SRC_ALPHA, alpha ZERO/ZERO, write mask RGB, both RT0
accum_diffuse and RT1 accum_specular. Constants (0x18137B..0x181609): `light_range` =
0.98 * radius, `inner_radius` = (radius - side_width) - 0.05, `probe_location`, `num_mips`,
`color_parameters` = (diffuse_mult * scene_view+290h, specular_mult * scene_view+294h)
(`environment_probes_diffuse/specular_intensity_multiplier`), `outer_cube_side_sizes` /
`inner_cube_side_sizes` = row lengths of the outer / inner transform, `world_to_outer_probe`,
`world_to_inner_probe`, `probe_index`, `probes_blend_factor` (scene+126154h; blend_to used when
0 < f < 0.999, the blend_to textures alone when f >= 0.999). PROVEN.

Shader `environment_probe_lighting.ps`, 32 permutations; its mask (`shaders/masks`):
CONFIG_ENV_PROBE_GEOMETRY_TYPE, CONFIG_LOD_INDEX, CONFIG_TALPHABLENDED_DIFFUSE, CONFIG_TDIFFUSE,
GLOBAL_LIGHTING_QUALITY, CONFIG_SHADOWED_LIGHT; path digits: pos 3 GLOBAL_LIGHTING_QUALITY (0 or
3: the db holds both sets of 16, and the quality setting picks one at every compile; the 3 set
interpolates two specular mips, the 0 set takes the nearest one), pos 5 TDIFFUSE = affect_diffuse,
pos 27 TALPHABLENDED_DIFFUSE = blend (pos 26 CONFIG_SHADOWED_LIGHT, always 0), pos 31 LOD_INDEX =
smart_attenuation, pos 41 ENV_PROBE_GEOMETRY_TYPE (macro bits from the config setter around
0x3D936B; effect configs 0x18A310.. set exactly these bits; corrected 2026-11-23, earlier this
said "pos 3 lighting model, 0 in all 16 effects"). The box programs (geometry 1, LOD_INDEX 0) are
reconstructed as HLSL in `srp-026g/shaders/sm_4_0/environment_probe_lighting.ps` (`probes.sh
check`: 6 of the 8 byte-identical, the other two one mul's operands apart). Read:

```
sphere alpha  (91f1723c...47c5df)  t = sat((|P - probe_location| - inner_radius)
                                           / (light_range - inner_radius))
                                   a = 1 - t*t*(3 - 2t)
box alpha     (bfb081af...06f6fa)  p = world_to_outer_probe * P   (unit cube, |p| <= 1)
                                   t_i = sat((outer_i*|p_i| - inner_i) / (outer_i - inner_i))
                                   a = prod_i (1 - t_i*t_i*(3 - 2 t_i))
box, smart_attenuation (e7f0b41b...9d27f1): the same falloff, combined with a term from the
                                   normal in probe space (a face-facing test against the
                                   outer/inner box), a^0.75 mix; not modelled further
diffuse, affect_diffuse=1 (aafc071e...021caa):
   rgb = 0.25*(RGBM(cube_diffuse(N)) + RGBM(cube_diffuse(-N)) * surface_parameters.z)
         * color_parameters.x * (1 - surface_parameters.x)
         RGBM(c) = (c*c).rgb / (c*c).a  (cubemap texels squared, then divided by alpha)
diffuse, affect_diffuse=0 (91f1723c): rgb = t_diffuse = $user$albedo (the gamma-encoded albedo
         itself, bound by the compiler 0x18A4AA), so the probe pulls accum_diffuse toward albedo
specular: R = reflect(V, N); mip = round((num_mips - 1) * sqrt(sat(N.V)) * smoothness?)
         rgb = 0.25*RGBM(cube(R, mip)) * (F0' * brdf.x^2 + brdf.y^2) * color_parameters.y * SSAO
         with F0' = surface_parameters.x - 0.04, brdf = t_probe_brdf (engine/env_brdf)
         at (N.V, smoothness)
out0.a = out1.a = a
```

N is the G-buffer normal (section 3.5) turned to world space with `m_V2W`. SSAO multiplies only the
probe specular inside this shader. PROVEN (bytecode; the specular mip expression read as
`sqrt(sat(dot)) * params.y * (num_mips-1)`, rounded).

**(a) What sphere probes need.** The code path is complete for geometry 0: sphere mask and volume,
sphere shaders, a sphere collision object of the full radius for culling (0x1C3A36..0x1C3AF7).
But the drawn sphere has radius `radius - probe_side_width` (side width defaults to 0.5), while
the shader fades from `radius - side_width - 0.05` to `0.98 * radius`: everything past the drawn
sphere is clipped, so a sphere probe is lit fully inside `radius - side_width - 0.05` and ends
within 5 cm of the mesh, effectively hard-edged; with radius <= side_width it draws nothing, and
for 0.02*radius > side_width + 0.05 (radius > ~27.5 m at the default) the fade range turns
negative. A sphere probe also needs `texture` (and for diffuse `affect_diffuse` and a diffuse
cubemap). PROVEN for the arithmetic; why the STK2 sphere probe "did nothing" was not reproduced
(GUESS: radius at or below the side width, or a box probe of the same or larger radius drawn
over it, (c)).

**(b) Box probe edges.** A box probe is NOT hard-edged: it fades with a smoothstep per axis from the
inner box (half-extent - probe_side_width) to the outer box face, product over the three axes;
the default band is 0.5 m. side_width 0 makes outer = inner (division by zero, hard edge).
PROVEN. The hard-edged boxes seen in the lobbies are ambient LIGHTS (5.4): their default
side_width is 0.1 m.

**(c) Overlap and order.** `stage_visibility::execute_stage` sorts the visible probes
(0x1B6B54/0x1B6B63, STLport introsort + final insertion sort) with `sort_by_size_predicate`
`a->+320h > b->+320h` (0x1BA0C7): largest authored `radius` first. +320h is the `radius`
property only; a box's volume comes from its transform, so for a box the radius is only this sort
key. Each probe then lerps over the result so far with its alpha (SRC_ALPHA / INV_SRC_ALPHA, for
diffuse and specular alike): the last drawn (smallest radius) replaces where its alpha is 1,
blends in its fade band, nothing adds. Ties: STLport sorts ranges of up to 16 elements
(`cmp eax,40h` = 16 pointers, 0x1B93A1) by insertion sort only, which is stable, so equal radii
keep the order of the visible list built by the culling query
(`get_results_and_prepare_bounds_env_probes` 0x1B8190); above 16 visible probes introsort makes
ties unstable. PROVEN for the sort and blend; that the culling order changes between runs is the
lobby observation (LIKELY: query results from the spatial tree / asynchronous occlusion).
Differs from 0.10b: 0.10b sorted inside the ambient stage; same predicate and same lerp blend.

### 5.4 Ambient lights (0x181EB0, per-list body 0x181660)

Properties (`object_ambient_light::load` 0x2907A0): `radius`, `enabled`, `color` (packed,
ABGR: red in the low byte, green in bits 8..15, blue in bits 16..23, extracted
at 0x29094F..0x2909BC; linearized with pow 2.2 at insert 0x2909C0), `intensity` (clamped >= 0), `attenuation_power`,
`dot_normal`, `affect_specular` (default 0), `geometry` (0 sphere, 1 box), `side_width`
(default 0.1, 0x921948), `smart_attenuation`. Render light: +44h location, +50h colour, +5Ch
intensity, +60h radius, +64h attenuation power (its bits as the object has them: 0x290856, set_properties 0x1C4745, cb0[12].w at 0x181AEF), +68h side width, +6Ch geometry, +71h dot_normal,
+72h smart_attenuation, +73h affect_specular. PROVEN.

The visible list (scene_view+1CD24h), sorted by radius, widest first (0x1B7210, 0x1B9790), is split by
intensity (0x1858E0): lights with intensity <= 1
form list A, > 1 list B. Effects: 24 at stage+64h, `effect_ambient_light<n, affect_specular,
geometry, mode>` with n = 0 plain, 1 dot_normal, 2 smart_attenuation (idx at 0x1819B1..0x181A12).

```
list A (mode 0): RT0 accum_ambient_lights (rt 32, RGBA8, cleared to 1),
                 RT1 accum_ambient_lights_specular_mask (rt 33, R8, cleared to 0)
                 blend SRC_ALPHA / INV_SRC_ALPHA (0x1859F5): lerp toward colour*intensity
                 then apply_ambient_lights (0x182081, fill, blend ZERO / SRC_COLOR = multiply,
                 stencil != 0):
                   accum_diffuse  *= A
                   accum_specular *= 1 + mask * (A - 1)   (mask = 1 only with affect_specular)
list B (mode 1): RT0 accum_diffuse only, blend SRC_ALPHA / ONE (0x187EBC): adds
                   colour * (intensity - 1) * alpha
```

Shapes (`ambient_light.ps`): sphere alpha = pow(1 - min(d^2 / (0.98 R)^2, 1), power)
(ea3c3173...0cd002); dot_normal multiplies by max(N.L, 0) (2f6e4518...349527); smart
attenuation mixes 0.5*(1 - wrapped N.L) (60e479ff...fc8852). Box (5441d195...551476):
p = view_to_local * P, per axis t_i = sat((min(|p_i|,1) - (1 - s_i)) / s_i) with
s_i = `local_side_width` = side_width / half-extent_i (0x181D07..0x181D3D), alpha =
1 - sat(1 - prod_i(1 - smoothstep(t_i))) = prod_i(...). So a box ambient light fades over
side_width metres inside each face: 0.1 m by default, which reads as a hard edge; raise
side_width for a soft edge. Power is not used by boxes. PROVEN.
An ambient light with intensity <= 1 therefore darkens / tints (multiplies) the ambient computed
so far (probes, volumes), one with intensity > 1 adds light; neither touches point/spot/sun light.

### 5.5 SSAO and height-based ambient applied (0x182530)

`effect_apply_ssao` technique (scene_view+298h != 0 selects HBA), fill over accum_diffuse only,
blend ZERO / SRC_COLOR (multiply). `apply_ssao_and_hba.ps` technique 0 (c6ca3565...929c88):
out = ssao_accumulator_full_x.r; technique 1 (d0e93b6b...865015): out = ssao *
lerp(hba_low_color, hba_high_color, pow(sat((worldY - p.x)/(p.y - p.x)), p.z)), with
hba_parameters = scene_view+29Ch.., low = +2ACh.., high = +2BCh... PROVEN.

For Vostok 0.11e, the skylight and probes supply the 2.5 scale for diffuse. The multiply
above applies the R8 visibility exactly once. Specular uses `saturate(2.5 * visibility)^5`
inside each probe. The game still owns the history and its upsample.

### 5.6 SSAO and SSDO (`stage_ambient_occlusion::execute` 0x17D880)

Runs when the stage is enabled, opt+ECh `r_ambient_occlusion_quality` != 0 and scene_view+284h.
Otherwise `clear_surfaces` (0x17D530) clears ssao_accumulator_full_x (rt 21) with red = 1 (so
the SSAO multiplies are neutral), ssao_accumulator (rt 20) and ssdo_result (rt 29); the exact
ssdo_result clear colour (two clears at 0x17D78C and 0x17D846) was not resolved. Passes:

```
downsample depth+normals    effect +18h -> rt 1 frame_position_downsampled (RGBA16F, half);
                            patch 240: only for a frame with a pass that declares it (below)
                            renderer::downsample position -> rt 0 frame_depth_downsampled (R16F)
SSDO (use_ssdo 0x3CD440:    ssdo.ps (25c645d7...e0db4b) -> rt 28 ssdo_accumulator (RGBA8, half)
 quality == 3 && r_ssdo)
SSAO                        technique 1 ssao_hemisphere_stable_radius.ps (d929aea7...73b16c) when
                            quality >= 2, else ssao_hemisphere_optimized.ps (4028bc60...251397)
                            -> rt 20 ssao_accumulator (R8, half)
filter (r_ssao_use_filtering opt+12Eh; temporal with r_ssao_use_temporal_filtering opt+12Fh and
        r_post_process_quality 3, 0x17D908 and 0x17D57B: below High never temporal):
  temporal_mask -> rt 22
  ssao_filter_upsample_temporal.ps (ca308f72...eabf0c, SSDO variant):
      RT0 rt 21 ssao_accumulator_full_x (R8, full), RT1 rt 24 counts, RT2 rt 26 z,
      RT3 rt 29 ssdo_result (RGBA8, full)
  or ssao_filter_upsample.ps (e60b078c...b00fc6): RT0 rt 21, RT1 rt 29
copies for the next frame: 21->23, 24->25, 26->27, (SSDO) 29->30
```

**Half depth.** The nine samples in `ssao_downsample_depth.ps`, mentioned in the source comment of
`ao-contact@4`, are in the second technique of
`effect_ssao_downsample_position_and_normal` (0x1CEBD3). The AO stage uses another path.
At 0x17D987..0x17D9AC, including after patch 240 skips the position draw, it requests
texture 9 and target 0 and calls `renderer::downsample` with 1. This byte selects technique 1
at 0x141719. The renderer's effect at +2D0h is made at 0x139F48 by 0x142520 with the vtable
0x9EFA60, whose +8 is `effect_downsample::compile` (0x139660). Its technique 1 uses
`downsample.ps` (0x139782), with `t_base` set by 0x141746 and the four offsets built at
0x14178D..0x141812. They are (+½, +½), (−½, −½), (+½, −½) and (−½, +½) in input texels.
`s_accumulator` uses the same point-and-clamp state as `s_position` (0x15795B..0x1579B1).

On a scene marked for 0.11e, patch 240 selects technique 4 at quality 1 or 5 at 2 and 3, both
0.11e's hemisphere program (ssao_accumulation_hq, which 0.11e's stage draws at 2 and 3; its ring
program at quality 1 left a band under the ceiling that slid with the camera, `v011-weather.md`). Both use the full depth and the original rotation sampler.
At 0x17D70B and 0x17D7C4, offset DB8h is rt 21 (98h + 21 × A0h, see 0x11C1D0).
Both paths meet at 0x17D860 after packing the clear colour. The 0.11e neutral red is
102/255, which decodes to exactly 1. This includes the disabled path. No other clear
changes. The 0.11e profiles use their authored AO radius and saturation.

0.26g offers rt 1 as `t_frame_position_downsampled` to both SSAO techniques and the SSDO pass
(0x1CE6F3, 0x1CE88C, 0x1CEA3A), and to nothing else: no other code takes entry 1 of the target
table or names the target. `effect_compiler::set_texture` (0x3D98B0) binds it to a pass only when
the pass's vertex, geometry or pixel shader declares that name (`use_texture` 0x3E31E0). Of the
players' programs only the stock ssdo.ps declares it; patch 240's contact programs, 0.11e's and
ssao-filter's ssdo.ps (@2, @3) reconstruct positions from full-resolution depth. Patch 240 asks
the same `use_texture` of the compiled passes each frame (`ssao.decode_position` 0x17D92B): the
first pass is drawn only when a shader of an SSAO technique declares the texture, or one of the
SSDO pass in a frame with SSDO. With the players' files that is no frame (#4277; the client
patches' README, patch 240, has the list). PROVEN (code, the blobs' reflection), not played.

PROVEN (targets 0x17DB99..0x17DD88, formats 0x163460..0x16373D). SSAO multiplies: the ambient
diffuse (5.5) and the probe specular (5.3); nothing else. `t_ssdo_result` (rt 29, full resolution
RGBA8, a direction in rgb (x2-1) and occlusion in a) is read by the composition sun term (6.1)
and by the point and spot light shaders (4.4). Only with `r_ambient_occlusion_quality` = 3 and
`r_ssdo`. Both options are user graphics settings (`st_options_ssao`, `st_options_ssdo` strings).

**The SSDO program and magnified views (#4214).** The native shader forms the geometric
normal from the cross product of two differences of neighbours in rt 1. It averages this with
the shading normal. Of 32 directions to other points in rt 1, each with a dot product of at
least 0.25 contributes its direction and weight, with a quadratic falloff to zero at 0.5 m.
The sun and local lights use the result raised to the sixth power (§4.4). At 16 m a step in
rt 1's half-float depth is 15.625 mm. At 10.833° vertical FOV and 1440 lines a pixel spans
2.11 mm there. Seen through a scope, a sloping wall could occlude itself in stripes of equal
view depth or darken all over except beside a foreground object.

`ssao-filter@2` keeps the kernel and weights and changes the source of all 37 positions.
`effect_ssdo::compile` offers `$user$position` as `t_position` at 0x1CEA29. The replacement
[`ssdo.ps`](../../shaders/sm_4_0/ssdo.ps) uses patch 343's R32F depth at the centre of each
sampled texel with the current projection. The half-resolution output and both filters are
unchanged. Both shaders read 39 texture samples. The compiled instruction count increases
from 650 to 978 (fxc, ps_4_0). The effect runs at AO quality 3 with r_ssdo enabled.

Headless map 73 captures at 2560×1440, vertical FOV 10.833°, shadow and post-processing 3,
TAA and temporal AO on, with and without SSDO (2026-12-17). The weapon was absent in all
three runs. On the flat wall patches below, mean absolute luma difference from SSDO off
(0–255, Rec. 709 coefficients on displayed RGB) fell as follows.

| Eye, yaw, pitch | Wall rectangle [left, top, right, bottom) | v101 | ssao-filter@2 |
|---|---|---:|---:|
| (46.378, 2.062, 28.549), 273.4°, 1.4° | above the crate [157, 630, 341, 839) | 13.60 | 1.61 |
| (24.407, 1.815, 11.907), 327.6°, 2.2° | above the truck [40, 471, 590, 708) | 43.70 | 2.98 |

**The SSAO programs** (fxc `/dumpbin` of the stock blobs, 2026-11-29). `ao_parameters` (cb0) is
(`ao_saturation`, `ao_radius`, -, -) of the environment. PROVEN (bytecode).

```
ssao_hemisphere_optimized.ps (quality 1), per half-resolution pixel:
  N    = G-buffer normal, through m_P's rows (y negated): the hemisphere in (uv, depth ratio) space
  rnd  = textures/engine/ssao_rotate.dds (4 x 4 RGBA8) at uv * screen_res / 8: one tile per 8 pixels
  for 32 fixed kernel vectors k (|k| up to 0.054, mean 0.023):
    k'   = reflect(ao_radius * k, 3 (rnd - 0.5));  s = sign(dot(N', k'))
    z_s  = frame_depth_downsampled(uv + s k'.xy)        an offset in SCREEN space
    x    = 25 ((1 + 2 s k'.z) - z_s / z)               a depth RATIO test
    occ += saturate(x) * saturate(1.5 / x)
  out  = (1 - occ / 32)^(2 ao_saturation) * 1.1
ssao_hemisphere_stable_radius.ps (2, 3): 32 directions fixed in the world (m_V), each at three
  screen distances (0.005, 0.01, 0.02 x 20 ao_radius x (0.5 + rnd.x / 2)), 96 samples, the same
  ratio test (x 58.3); out = (1 - sum / 96)^(3 ao_saturation) * 1.2
ssao_filter_upsample.ps: 3 x 3 taps at half resolution, depth-weighted (1 - saturate((z - z_s) /
  (0.01 z_s))), bilinear to full resolution; ao = the centre tap if sum(ao w) == sum(w), else
  sum(ao w) / max(sum(w), 0.001); ssdo = sum(ssdo w) / max(sum(w), 0.001)
ssao_filter_upsample_temporal.ps: the same taps weighted 1 / (|z - z_s| + 0.1), never 0, then the
  history reprojected through prev_view
```

A full-resolution pixel nearer than none of its nine taps (behind them all by 1 % of their depth:
the ground in a gap of grass, a far wall past a rail) weighs them all 0. The occlusion then takes the
centre tap; the stock SSDO took 0 / 0.001 = 0, s = (-1,-1,-1, 0) in the sun's and the lights'
factor (0.5 + saturate(0.5 - 0.5 (dot(to_light, s.xyz) + s.w)))^6: 1/64 to 11.4 times the light by where
the light is in the view. With SSDO (AO quality 3 and r_ssdo) below post-process High, white
half-resolution specks in every gap of the grass (the owner, 2026-12-14, Chemical Plant (v0.21): "low
postprocessing quality breaks grass", Low and Medium, not High). PROVEN (bytecode). The pack
`ssao-filter` (`../../shaders/sm_4_0/ssao_filter_upsample.ps`) gives the SSDO the centre tap
there too, and sum(ssdo w) / sum(w) wherever a tap counts.

**The sky in the pass (#4278).** The position target holds the far plane's distance on the sky:
`copy_depth_rt.ps` turns the depth buffer into view depth, n f / (f - n) / (f / (f - n) - d), which
at the cleared depth 1 is f (`near_far_invn_invf.y`) to the rounding of f / (f - n) beside 1 (1498.0
for 0.05 and 1500 m, within 0.15 % for the planes tried). The stages after this one take the same
constant for the far plane (`light.vs`, `accum_mask.vs`, `shadow_mask.vs`). No program reads the
pass's result on the sky: the composition reads every target at its own pixel (`composition.ps`,
`ssdo_common.h`) and draws under stencil != 0 (6.1). PROVEN (bytecode, sources).

```
what a sky pixel costs
ssao_contact, ssao_contact_hq    one read, then 1: the fade's branch, from 48.5 m on
ssdo.ps (ssao-filter@3)          one read, then (0.5, 0.5, 0.5, 0), what the taps give when none counts:
                                 from 0.9 f on, 24 of 984 instructions, 1 of 39 reads
ssao_filter_upsample.ps (@3)     the centre tap, from 0.9 f on: 2 or 3 reads for 19 or 28, with and
                                 without SSDO
ssao_hemisphere_*.ps, ssao_accumulation_hq_v011w.ps, ssao_filter_upsample_temporal.ps
                                 every tap (the stock programs and 0.11e's, unchanged)
```

@2's and @3's blobs and the stock filter, drawn on a software D3D11 device (Wine, llvmpipe) over a
depth buffer with a roof, bars 1 to 6 pixels wide, hills at 400, 1340 and 1360 m and the sky, at
fields of view of 60 and 10.833 degrees, moved in eighths of a pixel (20 frames of 160 x 120): the
same bytes on every pixel that is not sky (228,392 in each of the filter's three outputs) and in the
whole half-resolution SSDO, whose old program already wrote (0.5, 0.5, 0.5, 0) on the sky; the
filtered SSDO differs on 3,267 of 155,608 sky pixels, all within 4 pixels of a surface. With the
sky's depth and the surfaces' 0.4 % apart either way no pixel changes sides of the test. OBSERVED.

At a silhouette against the sky the two filters differ, and neither changed. The temporal one
weighs a tap 1 / (|z - z_s| + 0.1): a sky tap counts under a thousandth of a tap on the pixel's
own surface. `ssao_filter_upsample.ps` weighs every farther tap 1, so the sky's value (no
occlusion, from the contact programs and the SSDO) is averaged into the last two or three pixels
of a surface, as a far wall's is. The tap's depth cannot take it out: the half-resolution depth
is the mean of four reads (`downsample.ps`, stock), the occlusion beside it
is one pixel's, and a tap is four such texels mixed, so its depth does not say which of them hold
the sky's value. In a model of the pass (occlusion 0.5 on the surface, 1 on the sky, the surface
moved in sixteenths of a pixel) weights lowered by how far a tap's depth lies toward the far
plane took over 90 % of the sky's share off a straight edge, none off a bar 1 or 2 pixels wide
(every tap there is part sky), and on bars 3 and 4 pixels wide the value's step from one
sixteenth to the next grew from 14 to 73 and from 11 to 51 of 255 (99th percentile): a branch
against the sky would flicker where it is steady now. Taking it out needs the filter to know which texels hold the sky's value: the
occlusion programs deciding sky on the half-resolution depth, and the filter reading its sixteen
texels' own depths (16 more reads in the pass drawn at the lowest post-process settings).

What follows from it, for every map: the kernel's reach is a share of the screen, 0.108 x
`ao_radius` x the depth in metres at its longest (90 degree field of view), so a far object casts a
wide ring; a flat surface seen at a slant changes depth across any screen offset, so it occludes
itself, in the rotation texture's 4 x 4 pattern (period 8 screen pixels); a 3 x 3 box over a period-4
signal keeps a third of it (the frequency response (1 + 2 cos(pi/2)) / 3 at its fundamental, -1/3
at its half period): the stripes of `stalker-maps.md`, "Ambient occlusion", at any strength (a
smaller `ao_radius` or `ao_saturation` only lowers their contrast). Nothing fades it with distance.
0.69d's program (`ssao_generate.ps`, resource-porter `docs/survarium-069d-to-026.md`, "Ambient
occlusion") is another kind: samples within about 0.3 x `ssao_radius` metres, counted by their angle
to the normal less 0.25 (a flat surface occludes nothing), faded out from 20 to 50 m.

### 5.7 The hi-Z occlusion answers (`stage_visibility::execute_stage` 0x1B6A10)

With the hi-Z option on (render options +12Dh), each frame first asks for the last query's
results (`quary_and_get_results_if_ready` 0x1D7E30: the staging copy mapped into [stage+1Ch], a
byte per bound, 0 occluded; AL 0 while not ready), then frustum-culls (0x1B74D0). Only in a frame
whose results came in, `occlusion_culling` (0x1B79A0) runs the `get_results_and_prepare_bounds_*`
of every kind in view (models, lights, grass, decals, ambient lights, environment probes, ambient
volumes, particles, portals): each object stores the result at the index it had in the last query
(light +2ACh -> +270h at 0x1B7C2B, ambient light +9Ch -> +A4h at 0x1B8043, probe +37Ch -> +384h at
0x1B81E3; -1, never queried, stores 0), takes the next index of the query sent now (one counter for
every kind) and adds its bound: the sphere around its world box. `process_culling` (0x1D73C0)
then copies the scene depth, which at stage_visibility is still the frame before's, downsamples
it, tests the bounds and copies the results for a later frame. In a frame without results the
stored answers stay. PROVEN (instructions read).

So an answer is acted on a frame or more after its query, against a depth a frame older still:
while the camera moves, objects in sight are called occluded, and one back in view reads, once,
the result at the index it had when last in view, another object's. Patch 189's log (a
diagnostic, `SKHID_LIGHT_SET_LOG`, on the branch `diag/light-set-log`, not merged) of four
minutes in London (v0.42, 2026-11-22): per frame on average 64 probes in view, 24 of them left out;
75 ambient lights, 39 left out; 17 lights, 11 left out. 5,080 drops of a probe or ambient light,
1,269 of them back within a frame (20 ms); 552 of a light, 77 within a frame. A probe left out lets
the one under it light its surfaces; an ambient light left out takes its light away.

Patch 190 (`light_occlusion`) stores every probe's and ambient light's answer as visible: drawn
hidden, it costs its draws (the light mask and two techniques, 5.3, 5.4) over its volume's
screen area at most. A point or spot light is stored occluded only after four occluded answers
in a row: a hidden one would render its shadow map.

**Model surfaces, the first person's too.** `frustum_culling` puts every surface instance in the
camera's frustum into the camera's list (scene view +44A0h, `scene::select_models` 0x150560 with
mask 1, at 0x1B790D); nothing there tells a first-person surface from the world's. In a frame
with results, `get_results_and_prepare_bounds_models` (0x1B7A70) stores each surface's answer at
its +61h (0x1B7AB7, 1 occluded; never queried, +40h -1, stores 0), takes the next index into +40h
and adds the sphere around its render surface's box (+38h, box at +20h) under its world matrix
(+50h). `filter_and_sort_models` (0x1B7360) then removes every surface with +61h set while the
option is on (its remove_if 0x1B8F10, 0x1B8F41), before the list is copied to the forward list
(+C4B8h, which `stage_forward::execute_foreground` 0x1AB82C also draws the first person from) and
the G-buffer's; `stage_visibility::execute_stage` marks the models of the surfaces kept as seen
this frame (their +110h, 0x1B6AA0), which `player::mt_draw` reads for its cull. So a first-person
surface is tested like a wall: its sphere projected with the world's camera, against the world's
linear depth of a frame before. PROVEN (instructions read).

The test (`hiz_fill_culling_results_buffer.ps`, the 0.26g blob): `$user$position` (linear view
depth) with each texel the maximum of its 3x3 (`hiz_copy_scene_depth.ps`), then 2x2 maxima down
the mips (`hiz_downsample_depth.ps`); a sphere in front of the near plane takes the mip
ceil(log2(its projected size)), four samples at the corners of its projected square (a 4x4 grid
from mip 4 on, visible past mip 8), and is occluded when their maximum is below its nearest view
depth. 0.10b's shader called a sphere occluded only when the depth was more than 20 m nearer
(`depth + 20.f < nearest`); 0.26g dropped the 20 m. PROVEN (both shaders' code). A first-person
surface is 0.05 to 1 m away, drawn over whatever the world has in front of it; a collimator's dot
is a disk 0.66 mm across (`collimator_glowing_dot_s` of the 0.69d0 collimators, its box 0.33 mm
around), the smallest sphere the query has, at the screen's centre, and its own housing (another
surface, another answer) stays when it goes. A test from the depth of a frame before, read a
frame or more late at an index that is another object's whenever the surface was out of the last
query (re-added when an aimed optic comes in, the `+40h` of its last time in view), can only
lose it.

Patch 213 (`first_person_occlusion`) stores every first-person surface's answer as visible (its
model's foreground byte +114h, or its own +63h: what `render_forward_models` 0x1AB412 and
`stage_lights::execute_foreground` 0x192DC4 draw in the first-person pass); a world surface keeps
its answer. The first person is a handful of surfaces, drawn every frame they are in the frustum.

**Which camera the test uses.** `hw_hiz_occlusion_manager::render_model_bounds` (0x1D7AA0)
draws the bounds with the view, projection and view-projection it kept at its last call
(manager +10Ch, +14Ch, +18Ch: set as constants at 0x1D7D5F..0x1D7DBC, then the context's
+4E18h, +4F58h, +5098h copied there at 0x1D7DE1..0x1D7E19; its first call, +E4h set, copies the
current ones first, 0x1D7D0F..0x1D7D58). It runs only at a pass, so stock that is the camera of
the last pass. The depth it tests is copied at this pass (`copy_scene_depth`, at
stage_visibility, before this frame's G-buffer): the frame before's. The two are the same view
only while every frame is a pass. A pass runs only on a frame whose no-wait map of the results
succeeded (`quary_and_get_results_if_ready` 0x1D7E30, the map at 0x3D0FCC with
D3D11_MAP_FLAG_DO_NOT_WAIT); when the GPU is behind, passes are frames apart and the query at
pass n projects the bounds with camera n-k onto frame n-1's depth: a turn or a step in between
moves the occluders under the bounds, and after a respawn or camera cut the camera is the old
place's. The answer is about a view, and only for a surface that was in it: one that came into
view is tested where it was off that screen. A pass gives the camera list's surfaces their
indices in list order from 0 (models first, the counter zeroed at 0x1B79D7), so a surface's
index is its place in the list. The list holds at most 4096 surfaces (scene_view's constructor
0x15DF7B..0x15DF92: 4000h bytes of pointers). PROVEN (instructions read).
Measured (2026-12-14, a diagnostic build counting the frames between passes; this machine's
RTX 3060 Ti under Wine and DXVK, the owner's settings at 2560x1440, his place on map 129, the
frames run free with no picture read back, about 9 a second with the GPU shared with other
games): of 150 passes in 300 frames, 148 came two frames
after the pass before and 2 one frame after. So in play the results come every other frame, and
stock the test drew the bounds with the camera of two frames back on the frame before's depth.
A capture burst reads each frame back (the GPU done before the next), so there every frame is a
pass. A local build that skipped every other pass (results every second frame, as measured),
on a burst turning at 540 degrees a second at his place: with the stock camera the tunnel's far
end wall was left out in frames 8 to 10 (0.05, 0.08 and 0.14 % of the frame's pixels off the
hi-Z-off run, the wall at frame 10), with the camera kept the frame's it was drawn (0.01, 0.02,
0.00 %).

Patch 392 (`model_occlusion`) leaves a world surface out only on an answer of its own, from a
test of a view it was in. Turning at level_05's tunnel corner (map 129, 2560x1440, the owner's
settings, a capture burst at 180 degrees a second), revision 97 left out the tunnel's far end
wall for two frames and a floor plank for one, which the same exe with the hi-Z off drew (the
option byte +12Dh stored 0 by `options::set_default_values`, 0x3CD6A4): a surface coming into
view kept the occluded answer it had when last in view, then read another's answer at its old
index, then the answer of a test where it was off screen. The patch keeps the places of the last
pass (the surface at each index, and whether its query tested a view it was in) while their
surfaces stay in the camera's list (`hiz.camera_list`, every frame after the culling); a surface
in the list without a place is drawn. At a pass (`hiz.models_pass`, occlusion_culling's start)
a surface whose place is not its own one, tested in view, gets +40h -1: the pass stores it
visible, as a surface never queried. A surface is so drawn for its first two passes in view and
left out from the third on an occluded answer. Measured on the same burst, each frame against
the hi-Z-off run on the same camera (pixels of the frame's left 1000 columns whose luma differs
by more than 24 of 255; grass moving in the wind is the rest): frames 8 and 9 differed by 0.71 %
and 0.31 % with revision 97, 0.57 % and 0.33 % with revision 96 (its own content), 0.03 % and
0.02 % with the patch, as every other frame (0.00 to 0.03 %). Walking and strafing round the
same corner, with no turn, left nothing out in either build. Those bursts read each frame back,
so every frame was a pass; with passes frames apart the stock camera above is another view's,
and the patch keeps the manager's three matrices the frame's every frame (`hiz.camera_list`,
`occlusion::keep_depth_camera`): the next pass tests the depth with the camera it was drawn
with. A pass's places are 4096, as the list (32 KiB).

**Stepping out past a corner (revision 100).** The owner, 2026-12-17, School of 0.21d (map 174,
eye 38.549 17.783 142.165, yaw 181.4): "when i pick this corner those items are not visible for a
frame". An answer of its own is still about the camera of the depth it tested, and is used from the
pass that reads it to the next: with passes every second frame, three and four frames after that
camera. A turn changes nothing of what hides what; a step does. Measured (capture bursts at his
place, 1280x720, his settings, `SKHID_HIZ=log,pass2`: a pass only every second frame whose results
came in, as in play; against the same camera path with `SKHID_HIZ=log,off`, the hi-Z off; pixels
whose 5x5-blurred luma differs by more than 8 of 255, in blobs of 20 or more): strafing right out
past the corner at 3 m/s and 75 frames a second, the main build left the corridor's mattress, bar,
ball and crate out in frames 9 to 12 (339, 174 to 186, 192 and 183 pixels at the far end of the
corridor), at 5.3 m/s in frames 6 to 8 (259 to 465); the camera was 120 to 160 mm (282 mm
sprinting) from the answers' camera. Nothing else differed but a fire's flames.

The rule (patch 392 with pack `hiz-travel`). A step D (in the view of the answer's camera) moves an
occluder at view depth zo across a bound's point at depth zs and screen tan s by
(D.z s - D.x)(1/(zo - D.z) - 1/(zs - D.z)) in x (and so in y): toward one side, the more the nearer
the occluder. So a bound stays hidden after the step if what covered it, and as far again toward
the side its occluders come from, is all nearer than it, and no jump of depth there opens into a
gap (an edge in front passing off what the depth does not hold: School's corner wall passing off
the corridor's far end). The depth levels keep, beside the farthest (x, as stock), the nearest
depth (y) and the largest jump in 1/depth between neighbouring samples (z, below); exe patch 392 makes them R16G16B16A16_FLOAT (the four format pushes of the
manager's constructor, 0x1D6C3D, 0x1D6D79, 0x1D6DC4, 0x1D6E8D; bytes_per_pixel gives 10 eight
bytes). The test (`hiz_fill_culling_results_buffer.ps`) keeps the shipped test for the depth's
own camera, calls a bound whose square is partly off that screen visible (a turn brings what is
off it in), and for a hidden bound writes, for each quadrant its occluders may come from, the
farthest of 0.075, 0.15 and 0.35 m of step it holds for (pack hiz-travel@1 and @2: 0.2, 0.4 and 0.8; 2 bits each; 255 visible; a bound hidden for the depth's camera alone in every quadrant is 254, which reads so: pack hiz-travel@1 wrote 255 for it, so that build drew such bounds even standing still). Patch 392 reads the
byte at the pass, keeps the camera of each query's depth (the frame's eye, +54A4h, and view,
+4E18h), and each frame (and at the pass, for what it stores) takes the camera's step from the
answers' camera in that camera's view: the side its occluders come from, from the step and the
bound's place, and how far (`model_occlusion::holds`). A world surface is left out only while its
answer holds for that. Every other kind's bound is stored as stock (occluded when hidden from the
depth's camera), so lights, grass, decals, particles and portals cull as before.

Measured with the rule (same bursts): the corridor's things drawn in every frame, walking and
sprinting.

The render thread's cost (2026-12-17, a local build timing visibility's start, 0x1B6A10, to the
stages' end, render.debug_lines 0x13D9C1, and each hook of the rule; the GPU's not measured: headless
frames are the dummy X driver's present). 2560x1440, his settings, a pass every second frame;
standing still (30 frames) and sprinting ahead at 5.3 m/s, 75 frames a second (88 frames). "total"
is the median of the render thread's frame (a busy machine: it varies by up to 1 ms from run to run,
mostly in the stages), "rule" the mean a frame of the rule's own hooks (`hiz.models_pass`,
`hiz.camera_list`), drawn the median of surfaces drawn of those in view:

```
                               still                        sprint
                               total  rule   drawn           total  rule   drawn
School, his corridor
  main before #4142            3.41   0.02    225/1225       3.55   0.03    225/1195
  main with #4142              3.88   0.44    273/1225       5.32   0.60   1092/1195
  the hooks made cheaper       3.54   0.11    273/1225       5.34   0.24   1092/1195
London (v0.42), (40, 14, 20) yaw 180, over the town
  main before #4142            5.87   0.02    871/1312       5.86   0.03    818/1231
  main with #4142              5.81   0.29    901/1312       5.94   0.36   1174/1231
  the hooks made cheaper       6.72   0.12    901/1312       7.25   0.19   1174/1231
```

Where #4142's own cost went (pass frames and every frame measured apart): a pass took 0.63 ms
(School) and 0.51 (London) against 0.015 before it, and every frame's hook 0.23 and 0.12 ms against
0.017. Most of it was the bound's key (`BoundKey`), made of every surface's box and matrix three times
a pass and of every hidden surface's each frame: a byte-wise 64-bit FNV (a 64-bit multiply a byte on
this i686 code) over two memory blocks a surface that the frame had not touched. Now the key is
made once a pass (a 32 KiB array on the stack), of the render surface's address (its box is its for
its life) and the matrix, with 32-bit multiplies a word; the step's maths is skipped for no step.
A pass 0.10 and 0.15 ms, a frame 0.08 and 0.07: the rule's hooks 0.09 to 0.10 ms a frame over
before standing still, 0.17 to 0.21 sprinting. #4142 measured its "main" with its own exe and
the shipped shaders (its hooks included); against main before it, sprinting at School it costs
1.8 ms, of which 1.3 the stages drawing 870 more surfaces: what the rule draws, not overhead.

Why moving kept so little hidden, and what pack hiz-travel@3 changes (2026-12-17). A local build of
the test writing for each quadrant why the 0.2 m step failed (sprinting, 44 passes) found 25 %
(School) and 28 % (London) of the models' hidden bounds holding in some quadrant, a quadrant failing
on the gap check in 70 to 74 %, and on the grown square leaving the screen in 0 to 4 %. That check
read how far apart the depths of a texel and its neighbours were, so a wall or floor seen at a slant
counted as an edge. Two changes, the rule otherwise as before:

- The gap is the largest jump. A surface seen at a slant is one occluder: a step moves it whole and
  opens no gap in it. Over a plane 1/depth is affine in the screen's place, so it fits the plane
  through a 3 x 3 grid's middle and its central differences exactly (the copy takes two grids: the
  pixels round the texel's middle, and the middles of the texel and its eight neighbours). A jump
  of J between any two neighbouring samples leaves a sample at least J/2 off that plane (along a row
  through the middle the misfit at its ends is half the second difference, which the jump makes J;
  a corner sample alone is J off), so twice the largest misfit is at least J; so is the spread of
  all the samples, the old measure, and z is the smaller of the two, with 1 % for its 16-bit store.
  A jump between two texels' grids lies in one of them, and the levels keep the largest. So z is at
  least every jump the old z was, which is what a step can open, and no larger than the old z.
- The levels. An answer is used three or four frames after its camera (a pass every second frame),
  so its step is a speed times four frames at most: 0.075, 0.15 and 0.35 m keep a 5.3 m/s sprint
  within the first from 283 frames a second, the second from 141, the third from 61 (a 3.7 m/s
  walk from 200, 100 and 43). Slower, or a fall, steps past the last and the bound is drawn, as one
  past 0.8 m was. The byte's coding is the same (2 bits a quadrant, 254, 255); the exe reads the new
  metres (`Level`), and exe and pack ship together.

Nothing the rule drew before is left out now: a bound held for a level is still one whose square,
grown by what its occluders can move for that step, is covered by nearer depth with no jump that the
step opens into a pixel's gap; the jumps counted are at least the ones counted before at every
sample, and the CPU still compares the camera's real step with the level, so a smaller level only
adds what holds for smaller steps. Measured: the owner's corner (bursts at 1280x720, a pass every
second frame, against the hi-Z off): nothing at the corridor's things in any frame, walking or
sprinting (the corner's own edge and a fire's flames differ, as before). Sprinting ahead, his
settings, 2560x1440, a pass every second frame:

```
                               0.2 m holds   drawn while sprinting      held at the pass's step
                               (any quad.)    75 fps        300 fps       75 fps     300 fps
School   hiz-travel@2 (main)       25 %      1094/1195     1103/1218       14 %       13 %
         hiz-travel@3              47 %      1003/1195      632/1218       24 %       62 %
London   hiz-travel@2 (main)       28 %      1174/1231     1195/1283       15 %       21 %
         hiz-travel@3              28 %      1161/1231     1092/1283       18 %       46 %
```

London over the town keeps failing on the gap check in 70 % of a quadrant's tests at 0.2 m: there
the jumps are real (roofs and walls in front of farther ones). The render thread's frame (medians, a
busy machine): School still 4.56 -> 4.20 ms, sprint 5.53 -> 5.37; London still 6.48 -> 6.20, sprint
6.15 -> 6.33; sprinting at 300 frames a second, School 6.56 -> 6.14, London 6.37 -> 6.83; the rule's
hooks 0.10 to 0.30 ms a frame in both.

Things that move on their own. An answer is also about the bound its query tested, at the place it had
in that pass's frame: get_results_and_prepare_bounds_models makes it from the surface's render
surface's box (+38h, its +20h) under the surface's world matrix (+50h), 0x1B7AC2..0x1B7B8B (the box
transformed by 0xF1FD0, then its centre and half diagonal). A thing that has moved since is not
what the answer is about. So each place keeps what its tested bound was made of (`BoundKey`: its
render surface and the 16 matrix floats, bit for bit through a 64-bit hash), and a world surface is
left out only while its bound now is the one tested; at a pass an answer about another bound is
stored visible. The static world's bounds are bit-identical frame to frame. A player's surfaces are
in the camera's list too, and the seen loop that follows the hook (0x1B6A90..0x1B6ABB) marks a model
seen (+110h, which player::mt_draw reads for its cull) from the same +61h the filter reads, so the
body and its animation follow this one rule: a body stepping out from cover is drawn the frame it
moves (or turns), a body moving behind a wall is always drawn, a body standing still is left out
as before. A skinned surface's box does not follow the pose: skeleton_render_model_instance::update
(0x15A4F0) only calls each mesh's update (vtable +14h, 0x75AF0, `ret 4`; 0.10b's rebuilt the
render surface's box from the bones there), and the pose grows the instance's own box (+62B8h,
update_render_matrices 0x15A590) instead, which the hi-Z does not read. So a crouched body's tested
bound is the mesh's whole box (its standing height) under its matrix: standing up behind low cover
is inside what was tested, and a change of pose alone neither redraws a body nor needs to.

The camera-step rule is a Graphics option (graphics-options.md, "Occlusion culling"): Accurate, the
default, as above; Fast leaves a hidden answer of its own holding whatever the step, as revision 100
did (`model_occlusion::holds_at`). The other two rules stay in both: an answer of its own about a
view it was in, about the bound now there.

The diagnostics: `SKHID_HIZ` (comma separated) `log` a line a frame (the list, what it leaves out,
the step, the frame's time, a pass's answers), `pass2`, `off`, `travelNNN` (NNN mm added to every
step, to the right).

## 6. Composition and emission

### 6.1 Composition (`stage_composition::execute` 0x1A8170)

Effect = one of 8 at stage+10h + 4*(idx-4), idx = ssdo + 2*ssr + 4*sun + 4 (0x1A8548..0x1A85B0),
`effect_composition<sun, ssr, ssdo>`; sun = environment (scene_view+118h) byte +3Ch, ssr =
use_ssr, ssdo = use_ssdo. Target RT0 generic0 (rt 55), RT1 generic1 when SSR (0x1A870B), no
blend, stencil != 0 (geometry pixels only, the sky dome of slot 10 survives). Light constants:
`light_direction` = sun direction in view space, `light_color` = environment colour * intensity
(+4Ch, +48h) (0x1A81ED..0x1A82B7). PROVEN.

Shader `composition.ps`, digits: pos 5 = sun (TDIFFUSE bit), pos 6 = SSR (second output),
pos 13 = SSDO. The sun=0 variant is section 3.2's `d118f01f...a1f430`. The sun=1 variants
(e.g. 9ff86ad6...be337a, with SSDO 1f97890d...3f38a1) compute the deferred SUN here:

```
albedo = srgb_decode(t_diffuse)
if sun_shadow_and_scattering.x > 0:            (shadow from slot 9)
   sun_diff = light_color * shadow * (1 - F_schlick(N.L))  * ssdo_factor
   sun_spec = light_color * shadow * GGX-like(N, L, V, rough = params.y * roughness_multiplier)
if params.z > 0.001: translucency = params.z * light_color * (max(N.L,0)*shadow.y + 0.02)
                                    + an up-facing term (eye_direction.y)
out.rgb = albedo * debug.x * (sun_diff + translucency + max(accum_diffuse, 0))
        + params.w * debug.y * (sun_spec + max(accum_specular, 0))
(rain: albedo darkened by a rain-shadow-map term when use_rain > 0.5)
out.a = 0
```

ssdo_factor = (1.5 - 0.5*sat(dot(-L, ssdo.xyz*2-1)*0.5+0.5 ...))^6-style term from t_ssdo_result
(multiplies only the sun diffuse). PROVEN (bytecode); which sun variant a normal frame uses
depends on the environment flag (LIKELY on for outdoor maps). So the sun is lit here,
not in `stage_lights`.

#### Opaque screen-space reflections (High, patch 440)

At 0x1A87B3 the SSR arm calls `process_ssr_and_compose_result` (0x1A7E80).
This exists in stock 0.26g. Water in slot 14 has its own effect. The ambient
stage first writes a grazing mask at 0x18283E. Composition applies techniques
1, 0, 2 and 3 of its +34h effect. They put the mask in stencil, trace from
generic0 into ssr_result and ssr_validation_mask (rt 35 and 37), blend into
generic1 and add the specular layers to generic0. The local lights' specular
stays separate in rt 7. The stage still owns the original four techniques.

On Medium, composition multiplies the local lights' contribution in rt 34
by the receiving material's specular colour. On High, revision 116 added
rt 7 at full strength in `ssr_compose_result`. A light could flash even on
a surface with zero specular intensity. The final pass now also binds
`$user$surface_parameters` at 0x1D32CA. `high_light_compose` scales rt 7
by its alpha and leaves the already shaded generic1 unchanged. This applies
to either choice of the separate Reflections switch.

With Reflections off, `high_light_trace` uses the inverse of the jittered
projection for its origin. Reprojecting a reflection in a horizontal plane
then preserves its screen column at every TAA offset. The old filter took
the cross product of adjacent positions, so one pixel on another object
could change the receiver's normal. `high_light_resolve` uses the stored
normal, scales by the material's specular intensity and limits the blend
to the smaller of centre confidence and weighted neighbourhood confidence.
The [shader tests](../../shaders/README.md#local-highlights-and-standard-reflections-on-lighting-high)
exercise these cases.

With Reflections on, the mask effect selects its alternate technique 2.
The composition effect appends six depth reductions (4 through 9) and the
smooth trace and resolve (10 and 11). The reductions skip the final pass's
bindings, stencil and blend. The first uses the half-size bright pixels
target (rt 38 at 0x163679). The others use the 4× through 64× bloom
targets (rt 40–44). Bloom fills them later. The visibility pyramid in
§5.7 is one frame old and optional, so this pass builds its own.

At 0x182838, the mask latches the last applied choice, scene view and frame
counter. The smooth mask uses roughness, facing and specular strength.
For that same view and frame the hook at 0x1A7E92 builds the six levels
of nearest depth. The next writes at 0x1A7FC8 and 0x1A8044 pick
trace and resolve together. The resolve consumes the choice. A new mask
supersedes a skipped composition. A different view, missed mask or stale
frame gets the standard path. With the switch off there are no reductions.

Nearest depths have to be conservative. A value rounded away from the
eye could hide a blocker. An excessive bias towards the eye prevents the
march from skipping empty space. The first reduction truncates the
minimum positive R32F view depth to ten fraction bits (#4455). Red at
half size has only six on R11G11B10F, so store the leading six there and
the difference in green. The difference is at most 15 units of the last
retained bit, representable in another R11. Both parts also fit the
RGBA16F fallback. The trace and the next reduction add them. Later
RGBA16F levels take the minimum of exact half floats and write zero
in green. No per-level safety factor is needed.

The trace stays at the original full resolution, masked in stencil. Each
step compares both endpoint depths of a projected segment to the nearest
depth in the current cell. It advances across empty cells or refines to
one texel, up to 64 visits and 36 m. With cells no larger than eight
pixels even a straight ray could visit at most 512 pixels, less once
it has to refine. The coarsest level now uses 64-pixel cells. When a
dimension is odd, the final cell also covers the unpaired row or column
(#4458). At level L the last cell starts at (number of cells − 1) × 2^L
and ends at the original image boundary. This rule holds independently
on both axes. It lets a ray follow the right or bottom edge without
spending visits on tiles that do not exist.

After descending into a blocked cell, remember its exit along the ray
if the depth at that exit already prevents a skip (#4460). Every
remaining segment through that cell shares the endpoint. Ascending
back to it before the exit would just pay for another descent. A nearer
child may itself require subdivision, in which case remember that
child instead. Forgetting the older exit can only cost another test.
When the entry alone prevents the skip, retry normally. For a ray
heading towards the eye, the next entry can be in front of the surface.

An unresolved interval, a foreground blocker or an off-screen endpoint
gives no reflection. A hit attenuates towards all four edges. The
resolve uses the probe BRDF,
with a fixed 3×3 blur weighted by roughness, depth, normals and confidence.
The zero-alpha case keeps the specular layer. Forward glass cannot act as
an opaque receiver. It does not write these G-buffer attributes.

`tools/check smooth-reflections-draw` runs startup, both effect compilation
modes and the scratch draws in Unicorn. Test the analytic scene in the
shader README as well as a replay with bloom and reflections enabled
together. Check real map materials in motion, in particular holes behind
the gun and the cost of dense rain scenes.

### 6.2 Emission

Forward mode 0 (slot 15, `stage_forward::execute` 0x1AB900, enabled by opt+114h) first copies
generic0 into generic1 (0x1ABA64..0x1ABAAD), then binds RT0 = generic0 (rt 55) only
(0x1ABB54) with the scene depth buffer, and draws opaque models with G-buffer technique 6.
The emissive pass state (0x1E0C83..0x1E0C97): depth test on, LESS_EQUAL, no depth write;
blend RGB ONE / ONE ADD (0x1E11D4). generic0 at that point holds the composition (6.1), the sky
dome (slot 10), atmosphere-on-geometry (slot 12) and SSR/water (slot 14). Hence

```
final_pre_post = albedo_lin * (ambient + local lights + sun_diffuse) + params.w * specular
                 (then atmosphere-on-geometry lerp, slot 12)
               + emission                                   (slot 15, added)
```

and a surface with non-black albedo AND emission gets both its live lighting and the emission.
PROVEN. After emission: atmosphere-on-geometry has already run (slot 12, technique 5
`atmospheric_scattering_on_geometry_temporary` 39af78c0...fbd68a, lerp SRC_ALPHA /
INV_SRC_ALPHA toward the in-scattered colour, 0x1D29BA), so distance fog does NOT attenuate
emission; SSR ran before (slot 14), so emission is not in local reflections. What does act on
emission afterwards: rain (17), particles (18, 20), apply_distortion (19: re-samples generic0
through `t_distortion`, 9f9e44c1...07e472), volume fog (21: `volume_fog.ps` beb18918...70138e,
lerp SRC_ALPHA / INV_SRC_ALPHA toward the fog colour, 0x1D44EA, local fog volumes only), and
the post-process (section 10: bloom, eye adaptation, tone curve, LUT). PROVEN. Nothing multiplies emission
by albedo or by light.

**The first person.** The surfaces are the G-buffer's list (scene view +84ACh, the first person's
with the world's: every surface of the camera's list whose material has a G-buffer effect, in its
order, `renderer::fill_opaque_models` 0x13BED0; the loop tests the emission after its material
lookup, so it runs for each of them), drawn by `render_opaque_models` (0x1AB5A0, its one caller 0x1ABD78) before the
stage's `foreground_begin` (0x1ABD91): a first-person surface's emission at the world's projection
and depth range, where its G-buffer (0x177C9E..0x177CB6) and its forward models (0x1ABD91..0x1ABDA8)
are drawn at the first person's own (the weapon view's angle, the depth 0 to renderer +0A8h). Nothing
in the loop tests the foreground byte (+3Ch's +114h, +63h), which the forward models' does
(0x1AB412). So a held gun's glow came out where the world's projection puts the gun, under its own
pixels (their depth is the front of the range) and over the world beside them; with the weapon
angle equal to the world's (an optic of its own, or `uro_fov` 65) it lay under the gun whole and
nothing showed. PROVEN (instructions read; seen in a game, `client_patch.md` 3.147). Patch 385
draws the world's surfaces in the stage's call and the first person's after its
`foreground_begin`.

## 7. Water

A material whose effect id is exactly `forward_default_simpe_water` gets material-effects byte +7
(0x136B7C..0x136B8C); only such surfaces take part in the SSR stage's local reflections
(`reflection_surface_rejected` 0x1ACB30 also needs an effect at +64h). The water compiler
(0x1E5FE0) uses `forward_water` for technique 0 and `forward_water_local_reflections` for
technique 1; **both have blending off** (0x1E63A9..0x1E645B), neither writes depth, technique 0 is
depth-tested and 1 is not. The later source blends. Before accumulating, the stage copies generic0
into generic1 (0x1AD534..0x1AD58F). The water PS (8040 bytes, SHA-256 `d3a91439...cd956e1`) reads
`t_frame_color` (t3, that copy), `t_foam` (t5), `t_diffuse_lighting` (t6), the local reflection
(t7), a cube-map probe and the atmosphere; its output replaces the pixel. PROVEN (code
Unicorn-run, the PS disassembled only). For a bake: water is drawn over the lit scene behind it,
not lit like the opaque materials.

## 8. Sky and atmosphere

**Scattering tables.** Targets 71 (Mie) and 72 (Rayleigh), 256x128 RGBA16_FLOAT, sampled with
`s_base`: linear, wrap. The atmosphere stage (`stage_atmosphere::execute` 0x1A4200) does nothing
when render option [0x2260498]+115h is off. In mode 0 (slot 10, before composition) it regenerates
the tables (technique 0, `fill_surfaces` 0x1A3690 into 72 then 71) when renderer bytes +18h/+19h
are set or the targets' generation (+2F88h) differs from scene_view+1DE38h, and stores the
generation (0x1A42E8..0x1A44EF); then, dirty or not, it draws the dome over generic0
(0x1A44F3..0x1A468B: technique 1; stage host +6Ch = toward-sun xyz, w zeroed when environment
byte +C8h is 0; host +74h = (environment+100h, environment+E4h, 0, 0)). Mode 1 (slot 12) jumps
to 0x1A50C9 at once; that path was not read. PROVEN, Unicorn-run (32 update paths, the constant
setup). The table contents were not generated or read.

**The dome.** `sky_dome_geometry` (constructor 0x1D1C60, draw 0x1D2150, drawn at 0x1A468B):
256 vertices (float4 position, float2 UV, stride 24), 1260 u16 indices, radius 10; the VS ignores
w and scales xyz by 100000. Two halves of 16 rings x 8 azimuth steps: polar i/15 * 100 degrees from
+Y (so it ends 10 degrees below the horizon), azimuth j/7 * pi in the first half and
2pi - j/7 * pi in the second, UV (i/16 + 1/32, j/8 + 1/16) in both. The halves mirror each other's
UVs, so the tables are not an equirectangular map: look up a direction by intersecting the dome
and interpolating its UVs. PROVEN (constructor Unicorn-run unchanged).

**The atmosphere PS**, as reproduced by the attempt and matched against the shipped VS/PS on a GPU
(two eyes, 40 directions, three suns, three phase powers): LIKELY.

```
c     = max(-dot(to_sun, view_dir), -0.9999)      view_dir from the eye to the dome
phase = 1 + c^2
mie_p = 0.0050041387 * phase / (1.990025 + 1.99 * c) ^ power
m     = Mie(uv);  r = Rayleigh(clamp(u, 0, 0.87), v)
rgb   = (0.75 * phase * abs(r)^1.4 + m + mie_p * sun_colour) * (1 - saturate(m.r))
out   = clamp(rgb, 0, 10)
```

`power` is the project's `sun_size` (environment+100h, 0x1A45F2), `sun_colour` its `sun_color` ^ 2.2 times `sun_intensity`
(0x14A08C..0x14A110). The tables' first number is `sun_intensity` too (0x1A446A);
`atmosphere_rayleighSun_multiplier` is only compared, never drawn with (0x15E350). The clouds over the dome:
`baked-light.md`, "The sky".

**The forward sky.** The shipped `sky_sphere.ps` writes 0 to both outputs (it does not sample a
panorama, unlike the later source). `forward_sky.ps` averages `t_base` at LODs 2, 1 and 0, applies
the sky colour and fog, and multiplies the background (RGB blend ZERO/SRC_COLOR, alpha ONE/ZERO, no
depth, no culling). Its compiler (0x1DB810) raises `sky_color` RGB to 2.2 before `sky_multiplier`;
fog `sky_fog_power` / `sky_fog_up_limit` default to 1 and 0.25 unless both keys are given.
PROVEN (compiler Unicorn-run, 48 cases; shaders run on a GPU, 2160 draws). Clouds and the sun and
moon textures were not read.

**The god rays** (0x1A5520, marker `scattering_mask_pass`): `stage_atmosphere::execute` ends with
it in both modes, the sky's (slot 10) and the geometry's (slot 12), when scene_view+154h is set and
`r_post_process_quality` is at least 1. Three passes: `god_rays_mask.ps` (technique 0) marks the
sky's pixels near the sun from the linear depth into target 5 (R8, half resolution);
`god_rays.ps` (technique 1) draws the rays from that mask, the sun's screen place and scene view
+18Ch..+1B4h into target 6 (R11G11B10F, half); `god_rays_apply.ps` (technique 2) draws target 6
over generic0. So the rays are applied twice a frame (patch 130's note: the sky gets them twice).
Between the two passes only the composition runs, and it writes neither target, nor the depth,
nor those constants, so the second mask and rays are the first's. PROVEN (code, bytecode; the
draws of one frame listed by render target, 2026-11-28). Patch 223 draws only the apply for the
geometry stage after the sky stage drew the rays for the same scene view.

## 9. Decals and the other passes

### 9.1 Decals (`stage_decals_accumulate::execute` 0x1789E0)

Copies the normal target (t 10 -> 11 `normal_copy`, 0x178AA5) then binds the three G-buffer
targets normal (10), albedo (13), surface_parameters (15) (0x178AEF..0x178B34) and draws each
decal box, lowest `draw_priority` first (`std::sort` 0x179650 on the decal's +0x6C; 0.31a2 sorts the same, 0x78D8A9), (`decal_instance::draw` 0x14DEB0) with `decal_default_material_effect` (0x1E3070,
shader `decal_base`, depth test LESS_EQUAL no write, stencil test against the geometry bits,
0x1E3288..0x1E3394). So decals modify the G-buffer before any lighting; they are lit like the
surface. PROVEN. Blend, on all three targets (0x1E365C): colour SRC_ALPHA / INV_SRC_ALPHA ADD, alpha
ONE / ONE ADD. PROVEN.

**Materials drawn into the albedo.** `stage_gbuffer::render_forward_models` (0x1771A0, after the
position copy) draws the surfaces whose material has `draw_to_gbuffer` into target 13 alone, with
technique 0 of their forward effect: the stain sheets over walls (`decals_leaking_*`,
`decals_multiply_*`), the fire's and the bullets' marks. They write the texture's value as it is, no
curve. `compile_begin` (0x1CD0B0, its table 0x1CD36C) makes the blend of the material's `blend_mode`:

| blend_mode | colour | |
|---|---|---|
| 0 | no blending | |
| 1 | SRC_ALPHA / INV_SRC_ALPHA ADD | |
| 2 | SRC_ALPHA / ONE ADD | added |
| 3 | ZERO / SRC_COLOR ADD | multiplied |
| 4 | ONE / ONE REV_SUBTRACT | taken off |

Of the 6782 materials players have in revision 115, 42 have `draw_to_gbuffer`: 34 multiply, 8 add. No
G-buffer material has a `blend_mode`: these sheets and the deferred decals are the only draws that
blend into the albedo. PROVEN (the code, the material files).

What a multiplying sheet leaves of the light, for a texture's stored value t, its linear value
f = D(t) (what the program writes) and a wall stored at E = 0.41 (D the curve's decode):

| t | f | the sheet over the stored colour, D(E f) / D(E) | over linear colour, f | t itself over the stored colour, D(E t) / D(E) |
|---|---|---|---|---|
| 0.9 | 0.79 | 0.61 | 0.79 | 0.80 |
| 0.75 | 0.52 | 0.27 | 0.52 | 0.55 |
| 0.6 | 0.32 | 0.11 | 0.32 | 0.35 |

The first is how 0.26g mixes, and what its artists saw. **A sheet made for the lit frame leaves f**,
and leaves too little when it is drawn into the albedo as it is. Read as UNORM (the .dds's last byte
and its options) its factor is t, which gives f again to within 0.03:

- 0.11e multiplies its sheets into the lit frame (measured at the Vostok's hospital: 0.52 of the
  light where 0.26g left 0.27, v011-weather.md). The three weathers' maps have theirs read as UNORM
  (`v011e-radar-decals`). The other v0.11 maps, Chemical Plant among them (`ported/v011e/decals`), do
  not: their stains are darker than 0.11e's own.
- The Fort's dirt spot (`decal_spot_multiply`) multiplies the lit frame in 0.26g. Moved into the
  albedo (`dirt-spot-albedo-1.json`), it is read as UNORM (`dirt-spot-factor`).

0.31a2's stage (0x78AE40, vtable slot 1) does the same: the copy (0x78AF2E), the three targets, the
same per-decal effect choice from the instance's +0x4C/+0x50/+0x54. Target ids are the same in both
builds (`rt_index_to_name`: 0.26g table 0x16272C, 0.31a2 0x771ED4).

### 9.2 Other passes, one line each

- Forward sky (slot 13, forward mode 1, opt+117h): `forward_sky.ps` multiplies the background
  (section 8). Atmosphere slot 10: tables + dome (section 8); slot 12 in 6.2.
- The scene copies: `stage_forward::execute` (0x1AB900) copies generic0 into generic1
  (CopyResource 0x1ABAAD) for both forward stages, slot 13 and 15, whatever they draw; the SSR
  stage copies (0x1AD574) only when it has water to draw (its empty list jumps to 0x1AD660 first).
  Who reads generic1 (every reference of its name 0x9F2284, of its table slot +2398h/+239Ch and of
  index 38h at `get_rt` 0x11C1D0 and `get_t` 0x1392E0):
  - the water, `effect_fstage_simpe_water_materials` (0x1E60D0), the one material effect that
    names it. Both forward stages take water out of their list (0x1ABA1E..0x1ABA39: `remove_if`
    with 0.21d's `remove_models_with_local_reflections_predicate`, material effects byte +7,
    section 7; `__find_if` 0x1AC6A0, the copying loop 0x1AC640), and the SSR stage draws it after
    its own copy. The stock db and patches 12 to 93 name the effect in 29 materials, all
    `*/water/*`; no material and no particle names a `$user$` texture;
  - `effect_rain`'s technique 0 (0x1D3CDC; `rain.ps` samples `t_frame_color`), which nothing
    applies: `stage_rain::execute` (slot 17) draws only technique 1, the sprite drops
    (0x1ADFA4; `rain_sprite_drops.ps` reads `t_rain_drop` and `t_rain_shadow_map`), and the
    stage's effect (+34h) has no other user. The stage makes no copy, so an applied technique 0
    would read slot 15's. It draws nothing unless the scene view's `use_rain` (+2C8h) is set
    (0x1ADB5B, the first of its gates);
  - `effect_apply_distortion` (slot 19), after `olta_blend` filled the whole of generic1 in the
    same branch (0x1AE451: no blend, depth or stencil; the program has no discard); the
    post-process's FXAA, MLAA, SRAA and sharpen, after `complex_blend` filled it (0x1B2C74);
    `effect_ssr`, the composition's (slot 11, which also draws into generic1 as its second
    target), and `effect_wet_surface`, the pre-rain's (slot 4), both before slot 15;
    `effect_editor_view_mode`, which the renderer makes (+2B0h) and never applies.
  `renderer::render` clears generic0 and generic1 before the stages (`perform_surfaces_clearing`
  0x13C660 at 0x13D468; the backend's clears have a console switch, byte 0xA6F846, on by
  default), so a copy does not last into the next frame. The opaque stage's own draws after the
  copy bind none of it: its emissive models (`render_opaque_models` 0x1AB5A0), its forward models
  twice (the list without water), forward decals (stage +14h) and the bullet tracers (scene
  +97C518h, each with its material's forward effect; the water materials are the maps'
  surfaces). So slot 13's copy with no model is read by nothing, and neither is slot 15's, in
  rain or out of it: patch 224 skips the first, and the second always. PROVEN (code, the
  programs' bytecode, the materials); a traced dry frame has the copy with no reader (the d3d11
  proxy's op trace, match 4424, 2026-12-04). OBSERVED.
- SSR (slot 14): `ssr_*` shaders, also draws water (section 7); local reflections only for
  water materials.
- Rain (slot 17, opt+118h; pre_rain slot 4 modifies normals/wetness before lighting): `rain.ps`,
  `rain_sprite_drops.ps`, `wet_surface*.ps`. Not read further.
- Particles (slots 18 pre-distortion, 20 after): `forward_*` particle families,
  `offscreen_particle_lighting.ps` into `particle_lighting` (rt 57, RGBA16F, quarter res
  LIKELY); lit by probes/ambient via `forward_probe_lighting.ps`. Not read further.
- Distortion: slot 3 accumulates `$user$distortion` (R16G16F) / `distortion_mask` (R8) from
  `distortion_base`/`distortion_panner` materials; slot 19 `apply_distortion.ps` offsets the
  generic0 lookup by distortion * mask. PROVEN (shader).
  Slot 3 clears both targets itself (0x17B784) and nothing else does; with no distortion surface and
  no particle emitter in the view it returns before that (0x17B5B7) and they keep the last offsets
  drawn. PROVEN (the only uses of table +A98h and +B38h are 0x17B5EC, 0x17B632, 0x17B6A5, 0x17B6BF).
  Each distortion surface writes its offset and a mask of 1 where it passes the depth test, so
  both are 0 on anything in front of it: the held gun (its G-buffer is drawn at the front of the
  depth range, section 6.2) and the world's things before an anomaly. The stock program reads the
  mask at the offset's end, not at the pixel: a pixel beside the gun whose offset ends on the gun
  is drawn unbent. That leaves a band of sharp scene round the gun as wide as the offset, with the
  gun's own edges, on the side the offset comes from (#4496: over the rear sight, aimed at Fort's
  anomaly). The pack `distortion-behind` (`/D SRP_BEHIND_ONLY=1`, `distortion_pack.py`) gives such
  a pixel the longest, scaled by the mask at its own end, of the offset turned a quarter either way
  on the screen, turned round, and half and a quarter of it either way; a pixel with no offset (the
  gun, the reticle drawn after) is unbent as before. Measured on Fort with capture.py's camera at the
  owner's place, the world's rocks and a bush in front of the anomaly: the stock program leaves 6.0 %
  of the distorted pixels unbent at a 50 degree view and 8.9 % at 90, the pack 0.17 % and 0.08 %;
  revision 111 the same (6.6 % and 9.5 %).
- Volume fog (slot 21): exponential fog volumes, alpha = (1 - exp(-d * k)) * density, colour
  constant; lerp. PROVEN (shader tail).
  Patch 590 draws volumes of its own there, lit and with moving swirls ([fog-volumes.md](fog-volumes.md)).
- Foreground (slot 22). `stage_foreground::execute` (0x1AF360, vtable 0x9F52CC +4)
  calls slots 15 and 16 through vtable +8 at 0x1AF38B and 0x1AF3A7. PROVEN.

**First-person reticles (patch 386).** Slots 13 and 15 copy the view's forward list
(+C4B8h, 0x1AB9BC) and drop water. Each draws the world and then the first person,
selected in `render_forward_models` by the model's +114h or the surface's +63h
(0x1AB410..0x1AB43B). The other argument selects one of two groups by the material's
+0Ch (0x1AB47E..0x1AB49A). The calls at 0x1ABB27 and 0x1ABDA0 each draw one
first-person group. Slot 22 calls `stage_forward::execute_foreground` (0x1AB750)
over the same list (0x1AB82C), this time drawing both first-person groups at
0x1AB88A and 0x1AB898. PROVEN. A forward reticle has a draw before distortion
and one after. A displacement at its screen position can separate them.
With patch 447 both calls of the second group (the lenses: 0x1ABB0E the world's,
0x1ABB27 the first person's) are made in slot 15, before its own draws
(`LENSES_AFTER_WATER`); their return addresses are the same.

`forward.reticle` at 0x1AB433 runs on the foreground branch only. The two
early first-person callers (returns 0x1ABB2C and 0x1ABDA5) skip a reticle,
joining the pass mismatch at 0x1AB570 with ESI still the current list slot.
The two slot 22 groups (returns 0x1AB88F and 0x1AB89D) also skip it and
request one foreground draw of the marks. Paint, lighting and the emission
draw (6.2) retain their original paths.

**Walther Competition II (#4344).** The static model's point
(`walther_comp2_point_s`, 60 indices) and glass (`walther_comp2_glass_s`, 18)
use `weapons/attach/walther_comp2/walther_comp2_emissive` and
`weapons/attach/walther_comp2/walther_comp2_glass`. These are ordinary
forward surfaces outside the marks-only list. Skip them only on the two
early foreground callers. Slot 22 retains both, with its normal temporal
sample offsets and bloom. The name comparison is exact. The same models
in the world and the PSO-1's separate lit lens keep their passes.

A 6v6 bot replay, followed in first person (replay client +7Ch,
0x26DF70), showed two DrawIndexed calls per surface from 0x1AB305,
with equal index and vertex buffers, offset, base, count, shaders,
first texture, R11G11B10_FLOAT colour target and depth view. Both use
SRC_ALPHA, INV_SRC_ALPHA, ADD, RGBA enabled, LESS_EQUAL without depth
writes, viewport MaxDepth 0.12. For example, at 1920 × 1080 Ultra one
frame drew point/glass at draw numbers 3637833/4 and again at 3637852/3.
The point starts at index 215359 with base 77716. Both glass draws
start at 215420 with base 77738.

In a second run, compare the scene colour on the GPU before and after each
draw, and when the scene next becomes a pixel-shader input. Sample every
eighth frame. For the point, all 3,150 changed pixels in 91 matched pairs
changed twice in the same direction (positive dot product). The difference
between passes and from the last draw to the next read was at most a
quarter of the corresponding draw's largest channel change. Peak accumulated
change at that read reached 5.055 linear units. Away from the point, both
glass draws together changed a channel by at most 0.001954. The point
accounts for most of the picture change. In a separate pass over all
twelve views, 46 paired 48-index draws on a PSO-1 changed no colour. No
general exemption for all transparent materials follows from this sample.

With the change, 1,351 submissions each for the point and glass matched
1,351 ordinary first-person weapon draws in a seat held on the Walther.
All 5,880 point pixels that changed across the sampled frames still
contributed at the next read, with a peak of 2.836. These are scene-linear
values, before display mapping. Check the dimmer point on bright backdrops,
motion and distortion by eye.

**Reticle stability.** A turn on 14a99bea99 showed broken radial lines and a
second edge. The experiment in 2c1449a1a5 drew at 0x1B3344 on the resolved
colour target. The target and projection checks passed in Unicorn but in
play the glass stayed empty even at rest. The check stops before the GPU
submission. It cannot establish that the pixels reach the screen.

The marks now use the same scene colour and depth bindings as the visible
14a99bea99 build. Both bloom paths meet at 0x1B29D3 after the combine into
target 39 and before colour grading. With post-processing disabled the draw
precedes the plain screen copy at 0x1B172E. For each draw the post-process
stage's renderer (+8) supplies its stage vector (+150h). Only when slot 15
(+3Ch) matches the requesting stage does the patch call its
`execute_foreground` again. The native call restores the frame and depth
targets, copies the view's list and runs both groups. Only marks reach the
selector. No surface pointer crosses calls.

During this draw alone, after applying the weapon FOV, the hook at 0x13E0C2
clears the two sample offsets at ESP+48h and +4Ch in the private projection
copy. The other fourteen terms, shared projection, normal foreground calls
and depth test stay intact. On 3cc3c01ab0 the owner saw the mark
again, with a second image while turning. A steady projection alone still
lets TAA move the previous frame's colour with the surface behind the glass.

**Mark history** (`temporal-aa@19`). During that same draw, project the
surface instance's world sphere (+10h, updated at 0x157EF0) with the
foreground view-projection. The post-process takes up to two distinct
bounds from this draw. The next join clears any unconsumed result.
The TAA constant `frame_index` carries these in bits 3–15 and 18–30,
leaving phase and reset/camera flags intact. Each field has five bits
per screen coordinate in 32nds and three for the radius in 48ths of
the height. Zero radius means absent. Round outwards including centre
quantization, up to 7/48 of the height.

For a sample with any output channel at least 0.5 inside a bound, the
resolve takes the centre sample and writes stamp 64. Its zero depth
code excludes the old colour at the next resolve. No history reset or
camera change is needed when the mark moves or hides. This is a local
approximation. Bright scenery inside a bound can bypass accumulation,
and faint edges below the threshold still use the ordinary filter.

For the shared custom material, the surface's model (+3Ch) must also be
one of the two current first-person instances. Each mount retains its own
identity while visible, including at the hip. Hiding or releasing an instance
retires that identity. The game publishes just the pair of identities under
a separate lock so the render thread never waits for the game's pattern cache.

The material cook formats `resources/material_instances/%s.material`
(0x1354E4, 0x9EE870) and copies the query key into the material name
(0x135636..0x135654). `on_effect_ready` copies that key to the effects
instance's inline string (0x136428..0x13643E, buffer +114h, 260 bytes).
The 19 aimed models in `weapon-modules@53` reference three keys for the
dot or ring, grid and red centre. `scope_reticle.rs` also recognises the
older loc2 dot and the separate selectable pattern material. An unknown or
missing material keeps its original draw and is skipped in the extra pass.

### 9.3 One-layer transparency (OLTA, `use_olta`)

A G-buffer material with `use_olta` is see-through by a one-bit stipple, resolved later. Read for
the 0.21d and 0.11e Radar ports' glass bricks (`ported/v0xxx/tiled/window/glass_tile`,
2026-11-09).

**Write** (`gbuffer_pass.ps` with `CONFIG_USE_OLTA`, 354 of the 5918 blobs, all checked): with
a = `t_transparency.a`, a pixel with 0.025 < a < 0.975 is discarded on even rows
(`(uint)SV_Position.y & 1 == 0`), and albedo.a (rt 13) = a. Every other `gbuffer_pass` blob and
every `terrain_gbuffer_pass` blob writes albedo.a = 1; `gbuffer_nomaterial_pass` writes 0.5.
PROVEN (bytecode). So the even rows show what is behind the first OLTA surface, and every OLTA
surface behind it is gone there too: one layer only.

**Resolve** (slot 19, `stage_apply_distortion::execute` 0x1AE3B0): when both effects exist
(`is_effects_ready` 0x1AE390), opt+11Ch is set (1 by `set_default_values` 0x3CD5BF, no console
command) and the stage is enabled (`stage::is_enabled` 0x1BD6A0, +0Ch, 1 from the constructor
0x1AE2C8), `effect_olta` (stage +14h, one technique: `olta_blend`, `t_frame_color` = generic0,
`t_diffuse` = albedo, 0x1D4210) draws generic0 into generic1, then `effect_apply_distortion`'s
technique 1 (stage +10h) draws generic1 back into generic0. 0.21d's stage is the same
(0x12393D); 0.10b resolved in the post-process instead, from its own R8 target cleared to 1 each
frame. PROVEN (code). The captured frame (section 11) has the pass. OBSERVED.

`olta_blend.ps` is keyed by `GLOBAL_SHADING_QUALITY` alone (`shaders/masks`) and the db has only
`_0` and `_3`; the options' macro writer turns every value but 0 into 3 (0x3CD3B7..0x3CD3F9), so
`r_shading_quality` 1..3 give `_3`. PROVEN. With n = albedo.a one row down, c = albedo.a here:

```
_0 (0.21d's only program):  n < 1: here*(1-n) + below*n     else c < 1: here*c + below*(1-c)
_3:                          n < 1: blur(below)*(1-n) + below*n
                             else c < 1: here*c + blur(here)*(1-c)
     blur(t) = mean of 9 taps at x-1..x+1, rows t-3, t-1, t+1 (the rows of the other layer)
```

So `_3` gives the two rows of a pair the same value: the glass and what is behind it both at half
the vertical resolution, in two-row steps fixed to the screen. PROVEN (bytecode). In the owner's
screenshot of the 0.21d Radar's glass (2026-11-09 15:21, 2560x1440) the glass has that structure
(mean |v(y) - v(y+1)| 2.47 inside a pair against 6.44 across pairs, the wall beside it 3.6/3.5):
the resolve runs there. OBSERVED. 0.11b's and 0.11e's `olta_blend.ps` (`_0`, `_3`, the same
bytecode in both) are the same resolve, the marker in a texture of its own (`t_olta.x`) for
albedo.a: the donor of the v0.11 Radar drew its bricks this way too.

The lines across glass bricks on Vostok v0.11's weathers (2026-12-14) were not these pairs but the
ambient occlusion's, read at the corner of the stipple's two layers (v011-weather.md); with the AO
off the pairs remain and no line shows. OBSERVED (captures).

**The carrier is not reset.** `stage_gbuffer::execute` binds normal, albedo and surface parameters
(0x177C4E) and clears none of them; after the resolve the post-process uses albedo as scratch
(TAA: `CopyResource(albedo, present)` 0x1B2EAE; the aberration/sharpen pass drawn into albedo
0x1B3476, then copied to present), and the aberration, sharpen and TAA programs write alpha 0.
So where no G-buffer geometry was drawn (the sky), the resolve finds albedo.a from the previous
frame's post-process, 0 with those passes, and takes the "n < 1" branch: the sky gets the 9-tap
blur, the row above the sky too, and an OLTA row with sky below it shows only itself. PROVEN
(code and bytecode); which post-process branch a frame takes depends on the options and the
scene; not seen in a game.

**Live OLTA materials** (stock db and the live patches, 2026-11-09): `tiled/window/` glass,
glass_det_test, glass_tile, window, window_tiles, windows_broken, windows_factory;
`props/light/` lamp_lights_glass, lamp_lights_glass_light, light_emitters_glass;
`props/chemicalflaskcentre/` capsuleglass, flaskglass; `props/plantflask/plantflaskglass`;
`level/lobby/glass`; `vehicle/vaz_2109_alpha`; `editor/victory_item_spawner`;
`test/taras_fx/fly1`; patch 14 `level/level_09/church_glass`, `gherkin_ts`,
`vehicle/military/ocelot/ocelot_glass`; patch 20 `ported/v021d/` glass, glass_tile, window,
`props/light/lamp_lights_glass_light`; patch 22 `ported/v011e/` glass, glass_tile.

**One-layer glass** is drawn as a layer over the lit room since patch 447 (`glass-layer.md`). The trial that
drew the stock glass tile in the forward pass (#4297, #4435, patch 433 and the pack `forward-glass`) is gone.

## 10. Post-process (`stage_postprocess::execute` 0x1B2270)

Enabled by opt+11Eh and scene_view+1DE3Ch. Order (PIX labels in the code):

```
1 accumulate_motion_vectors (0x1B1B50)  if r_post_process_quality (opt+DCh) != 0 and
                                        either r_motion_blur_quality (opt+E4h) != 0 with
                                        the game not paused, or r_use_motion_vectors_in_taa
                                        (opt+133h) with TAA (opt+F0h 2) (0x1B2334..0x1B236F)
2 compute_luminance_parameters (0x1B1650):
   measure_per_pixel_luminance (0x1B1210): gather_log_luminance.ps (add3c268...b72a1e)
     L = dot(clamp(c,0,1e6), (0.2125, 0.7154, 0.0721)) + 0.001, then 2x2 reductions
     (gather_luminance / gather_exp_luminance: sum, min, max; final * 1/65536)
   compute_per_pixel_eye_adaptated_luminance (0x1B1400): eye_adaptation.ps (137f8461...837fa3)
     L = max(lerp(L_prev, L_cur, adaptation_factor), 0); dt = context+413Ch clamped to
     [0, 1/30]; second constant adaptation_factor = dt / T (environment+1F0h, scene_view+308h)
3 bloom ("L:bloom"): copy to bright_pixels_2x (rt 38), gather_bloom.ps (ff13d55d...1597e7)
   = 4-tap average * (bloom_parameters.x * bloom_parameters1.rgb, bloom_parameters.x)
   into rt 40 at 4x. Optional flare before blur (0x1B2666..0x1B273D), then the blur
   and downsample chain. bloom_combine.ps (141eee47...814f08) = 0.5*b0 + 0.3*b1 + 0.2*b2
   (variant 1 uses six levels and lens dirt) into bloom_combine (rt 39)
4 process_color_grading_texture (0x1B1F80): color_grading_lut_blending (LUT blend)
5 complex_blend: complex_post_process_blend.ps (744f4b59...7cc399, no DOF):
     c  = lerp(frame, bloom_combine, bloom_parameters.x) + light_scattering_result (god rays)
     L  = max(adapted, 0.001), Lb = max(adapted, 0.05)
     key = 1.03 - 0.1 / (2 + log10(L + 1))
     c *= pow(key / L, 0.2);  c = pow(c, 1.2)
     c  = 1 - exp(-c * 4.5 / (10 * min(Lb, 2) + 1))          (exponential curve)
     blueshift: l = dot(c, (0.3, 0.7, 0.2)); b = l * (0.8, 0.8, 1.4);
                c = b + sat(l * blueshift + 0.21) * (c - b)
     LUT: c = srgb_decode(LUT3D(srgb_encode(c) * 15/16 + 1/32))
     vignette if image_grain.w > 0.1: c *= min(pow(1 - |uv - 0.5|^2, w + 1), 1)
   DOF / bokeh variants (39254d25, a62ce2b4) when the scene uses them
6 AA: r_antialiasing_method (opt+F0h) 1 FXAA, 2 temporal, 3 SMAA 1x, 4 SMAA T2x (patch 439).
   The stock MLAA and SRAA programs have no selector in stage_postprocess::execute.
7 sharpen ("L:sharpen", post_process_post_sharpen.ps f6e6e71d...8a59a0):
     c = 0.98*c + 0.02*(9c - 8 neighbours); then sRGB-style encode
     pow(c, 1/(2.4 * r_gamma_correction_factor)) * 1.055 - 0.055   (gamma here)
8 copy_rewrite -> present (rt 52, RGBA8); present.ps is a plain copy
```

**SMAA 1x (#4294, patch 439).** At 0x1B22EB the command is read
once. Stock sets ESP+13h for 2, ESP+16h and +15h for 1, all three clear
otherwise. The MLAA compiler at 0x1D57B0 names two targets the active
pipeline never creates. The SMAA choices (3, SMAA 1x, and 4, SMAA T2x) store 3 at +16h and clear
+15h; SMAA T2x sets +13h too (its two samples, below). At 0x1B2C7E the complex blend has just written the linear
image into generic1 (rt 56). For 3 at +16h only, run the three appended techniques
of the spatial effect (stage+BCh). Then enter copy_rewrite at 0x1B2D96
with BL set, selecting rt 55 at 0x1B2DBA. The original copy supplies gamma
and writes alpha one into present. The TAA history and motion flags stay
on their original paths. The FXAA sharpen passes do not run for SMAA.

| Technique | Reads | Writes |
|---|---|---|
| 1, edges | generic1, position (9) | generic0 (55) |
| 2, weights | generic0, area and search tables | present (52, RGBA8) |
| 3, blend | generic1, present | generic0 |
| Original copy | generic0 | present |

At 0x1D5A20 each effect cook compiles FXAA as usual. On both the request
and build passes, the epilogue at 0x1D5AE4 goes back to 0x1D5A31 three
times. Only the pixel shader and texture bindings change. The two
lookup tables are loaded even if the player uses a different AA method.
No extra render targets. The spatial method leaves thin moving edges
susceptible to shimmer.

**Outlines dimmer than the texture threshold (#4494).** The edge pass
compares neighbours' approximate display luma (the square root of linear
light) with SMAA High's 0.1. Most outlines of this game's grey and dark
interiors are under it, and the pass left them as they were drawn. On
`level_07/rain_ah` (the owner's view of the glass partition, 2560×1440)
the frame's top against the wall differs by 0.066 (20 of 255) with a
1-pixel step every 42 pixels, a slanted steel beam against the tiles by
0.042 (a step every 3.2), a door's upright by 0.06 (a step every 114);
the window sill against the sky by 0.31. In the pictures SMAA changed
1 % of the frame's columns and none of the beam's, and 77 % of the
sill's. Not the colour space (in sRGB the frame is 0.078) nor a later
pass: nothing on those edges had changed. The steps are the geometry's:
the view depth has the same ones.

From version 2 a step under 0.1 is an edge from 0.02 where the geometry
breaks between the two texels or beside them: a second difference of
1 / view depth along the axis over 0.0005 of its value (zero across one
flat face at any slant, large at an outline or a crease). Up to `smaa@4`
a pair whose every other texel's depth agreed was no outline, for
one-layer glass on alternate rows; `smaa@8` has no such rule (the glass
layer, #4569: the depth is one real surface on every row). Texture away
from the geometry keeps the old threshold. The edge pass reads the position target for this:
seven loads on the pixels with a step from 0.02 to 0.1 on an axis.

Of each staircase what is left (a fit of the measured edge to the drawn
steps; with antialiasing off about 60 to 85 %, the rest the fit's noise),
the release's files, the patched exe with version 1 and with version 2:
the frame's top 63 → 15 % (TAA 0), the beam 59 → 7 % (TAA under 0); the
sill −5 % in both. The door's upright stays (55 → 46 %, TAA 15 %): its
step comes every 114 rows, and the texture beside it takes the contrast
away on many of them. Texture 3 pixels or more from a break: mean
|pixel − its neighbours' mean| 3.33 and 3.34 (the film grain, drawn after,
is in both). Pixels the weight pass searches from: 2.3 → 4.8 % of the
owner's view, 9.4 → 13.7 % of rainy School's grass. In that grass at 5 to
20 m the neighbour steps from 0.1 fell by a third (168 → 110 a thousand
pixels); a blade thinner than a pixel stays a yes or no of the alpha test.

**Version 3: outlines in one piece.** At 125 and 150 % render scale the
whole post stage, SMAA with it, runs at the scene's size: render_size
makes every target of the frame there (create_targets' size words,
0x162DA0), the position target (rt 9) included, filled from the scaled
depth-stencil; the edge pass takes its size from generic1 and loads both
at the same texel. present.ps then takes the frame to the window with a
Keys cubic (a = −0.8) held to the 3 × 3 texels' range. In a simulation of
a dim slanted edge drawn exactly at 3200 pixels wide it stays 0.03 px
(rms) off its line at 2560, drawn hard 0.22: the reconstruction keeps
what SMAA did and smooths a staircase by a quarter only.

The owner's lockers on `v011w_level_03/day_2` (map 515, 2560×1440): the
depth rule found every edge of them, but version 2 kept the box top's
outline against the bricks on 94 % of its columns in 20 pieces (median
8 pixels), and its base on 54 % in 70 pieces (median 2). SMAA blends a
run from the crossing it finds at its ends; a run ending in a gap has
none, and is left as drawn. The pieces came from the local contrast
adaptation (a step under half of the strongest beside it is dropped:
the mortar and joints, the lids' rims) and, along the base, from the
contact shadow (the two sides under 0.02 on 40 % of the columns). The
adaptation also dropped the pairs beside an outline, which the old
rule marked too.

So the outline is now the pair itself: the faces part between b and c
where the second difference is large at both with opposite signs, a
crease where it is large at b or at c with no parting beside the pair
(six depths an axis: 11 loads). Such a pair skips the adaptation and is
an edge from 0.01. The searches are Ultra's, 64 texels each way. With
it the top outline is found on 96 % of its columns in 15 pieces (median
11), the base on 84 % in 46; the change the pass makes on them is larger
(mean |− AA off| on the top outline 2.67 → 2.76 of 255, TAA 3.30, the
wall beside them 1.9). Texture 3 pixels or more from a break, the glass
panes' rows and the frame's top on map 320 are as with version 2. The
pixels with a y edge: 1.02 → 1.03 % of the frame.

**Version 4: two samples (SMAA T2x, #4525).** The owner, 2026-12-22, of the
rebar ends along a beam of `level_08/day_4`'s far structure (map 420, at
125 %): thin flat lines "split into many pixel horizontal layers", "not
smooth different as I move", as grass was. A rod there is about 0.5
output pixels thick, 0.6 of the scene's: a pixel's one sample is on it
only where the rod passes within 0.3 of the row's centre, so on 40 % of
each step from one row to the next neither row has it. SMAA finds the
pieces' outlines and blends each piece by its own ends (a run that ends
in a gap has no crossing; version 3 above); nothing it does puts back
light no sample took, and as the camera moves the gaps move along the
rod. present.ps's resolve keeps them too.

So SMAA T2x takes a second sample, a choice of its own (r_antialiasing_method 4,
the owner 2026-12-22; SMAA 1x, 3, stays one sample a pixel and sharper). Patch 439 lets
the frame through the TAA's three gates with SMAA T2x chosen: the jitter (renderer::render's
`cmp [eax+0F0h],2`, `render.jitter_gate`; the stock pair (0.25, −0.25),
(−0.25, 0.25)), the
objects' motion (the stage's BL and clear_surfaces' DL,
`motion_vectors.clear_gate`) and the stage's TAA flag (+13h). The gamma
copy still takes SMAA's generic0 with the flag set (`postprocess.copy_source`,
0x1B2DBE). Until patch 451 the resolve was the temporal effect's technique 2,
`smaa_resolve` (smaa@4), over SMAA's picture: this frame averaged with the
frame before, faded out by 1 % of the screen a frame. Now it is the one
resolve of 10.1 ("The temporal resolve"), before SMAA, and SMAA (smaa@8)
finds the edges of the mean; the measurements below are smaa@4's, not
repeated. With the pair half a
pixel apart on each axis, a line from half a scene pixel thick has a lit
sample in every column of every pair of frames; a still picture is the
same pair every frame.

At the owner's spot (headless bursts, 2560×1440 at 125 %, his settings,
three rods, a slow strafe of 1 m/s and a turn of 4°/s): the share of
each rod lit (over 10 luma levels above the median around it) 47 → 79 % still, 45 → 72 %
in the strafe, 47 → 78 % in the turn; pieces a rod 2.7 → 1.0, 2.6 → 1.4,
2.7 → 1.2; the light along a rod (coefficient of variation) 1.08 →
0.55; how much it changes from frame to frame at the same point of the
rod in the strafe 58 → 30 %, in the turn 23 → 19 %; the rods' light −6 %
(a gamma-space average, tried first, lost 20 %). Grass at the bottom
left, pixels changing more than 24 of 255 a frame (motion taken out):
still 0.19 → 0.03 %, strafe 3.7 → 2.8 %, turn 0.60 → 0.22 %. Texture
detail (mean |pixel − its neighbours' mean|): a painted wall 1.96 →
1.88, a sign 3.21 → 3.14. A moving thing the motion vectors miss is
averaged with where it was a frame before; nothing was measured with
players or the held gun in the picture, nor the GPU time of the pass.

Patch 350's 0.11e post changes step 3. It gathers from the full HDR frame into rt 40,
blurs levels 40 through 44, sums them into the free 4x scratch rt 46, then draws the
masked flare into rt 39. In step 5 the three adapted shaders add it before exposure.
See `v011-weather.md` for the different order of the original engine's reductions.

**Wide bloom (#4289, optional).** Patch 83 reads `srp_wide_bloom`
at startup and publishes a new choice on Apply (#4467). Patch 350
always adds techniques 6 through 18 after the three native and three
0.11e techniques. An off setting incurs this extra shader setup too.
Only a native wide gather selects the wide blur. The render thread
keeps that decision across the flare draw, including when Apply
arrives in between. The next gather sees the new choice.
Each of the two compilers repeats just the first technique for every
new pass. The hook at 0x1D4A64 skips to the end of the effect after each.
There are 32 slots in res_effect (0x3DF6E1).

For native profiles only, 0x1B2521 takes two 13-tap reductions from
generic0 to rt 38 and then rt 40. The second uses the native intensity
(ESP+33Ch) and RGB halo (+348h). Rejoin at 0x1B2666 so the game still
draws any flare into rt 46 and copies back to 40 (0x141240). At
0x1B2742 BL selects the length of the chain. Start with a flat-topped
blur at level 4x, then reduce into scratch targets, writing the last
level to its final target. Upsample in reverse order. Each step takes
two thirds of the saved level and one third of the coarser one with
a 3×3 tent. The original combines still read their original targets.

| Levels | Target order after flares | Return |
|---|---|---|
| Three | 46, 47, 42, 41, 40 | 0x1B29AB |
| Six with lens dirt | 46, 47, 48, 49, 50, 45, 44, 43, 42, 41, 40 | 0x1B296F |

The footprint is fixed. It replaces the map's Gaussian blur kernel.
Expect a wider glow than a three-tap blur but a tighter core than
some large kernels. Lens dirt still changes the mix at each pixel.

PROVEN for the shaders quoted and the label order; which branches run (AA method, sharpen flag
at 0x1B2D20 for FXAA, motion blur `r_motion_blur_quality` opt+E4h, lens flares, radial blur,
`effect_aberration_and_sharpen<a,b,c>`) depends on the user options and was not traced branch by
branch. There is no separate gamma pass: the encode is in the sharpen / copy shaders.

**The vignette is a shade fixed to the screen.** Its `w` is the environment's
`vignette_effect_power`: 0 in all 249 stock environments, 0.21 to 2.56 in the 68 of the ported maps
and London's weathers (the lobby 3). A world point is darker the further it is from the screen's
centre, so the same wall lightens or darkens as the view turns. London (v0.42) evening (2, map
297), the owner's corridor, the same points seen level and 12 degrees down: their displayed light
followed exp(-1.8 r^2), r the distance from the screen's centre in texture units, 0.78 to 1.31
between the looks; with the power at 0, 0.99 throughout (the owner, 2026-12-10: "those are shadows
on top disappearing", "as I start looking down"). The edit list `no-vignette-1.json` sets it to 0 on
every match map. OBSERVED (headless captures, `private/renders/image-stability/shade/`).

### Eye adaptation and frame time (#4281)

`renderer::render` subtracts its clocks (+2E8h minus +2E4h), clamps the result to
[0, 1/15] at 0x13D1CD..0x13D1F7 and multiplies it by the scene scale at 0x13D219.
Both paths store this in context+413Ch (0x13D26B and 0x13DBBA). The eye pass caps that
again at 1/30 s. The constructor registers `elapsed_time` at +128h and
`adaptation_factor` at +12Ch (0x1B02A4..0x1B0325). The two writes at 0x1B146A and
0x1B1496 supply the capped time and that time divided by the environment's time
constant T. The caller at 0x1B16B8..0x1B16E3 skips this pass when |T| < 0.05 s.

Patch 437 saves the ratio of the first pair of times before the scene multiplier
load at 0x13D204. It computes the second ratio at 0x1B1464, just after the game
saved the delta for `adaptation_factor`. The two ratios multiply to the fraction of
elapsed time needed to undo both caps. The formerly unused `elapsed_time` carries
this multiplier. No other consumer of context+413Ch changes. A stopped clock keeps
a zero step. With a long stall the eye can go straight to the target.

`eye-adaptation@1` restores the scaled time step on the one-pixel draw. An older
client supplies at most 1/30 in the multiplier slot, which the shader treats as 1.
An older shader ignores that slot, and sees its usual capped factor. The default
curve moves luminance by `1 - exp(-dt / T)`. Six exposure profiles in the installed
lighting pack already move reciprocal luminance exponentially and use the recovered
time directly. Their environment time constant is one second. The lobby profile has
equal endpoints. A change to the installed program requires rechecking these profiles.

`tools/check eye-clock` exercises both detours and both real constant-buffer writes
in Unicorn. `tools/check eye-adaptation` checks the compiler output and manifest.
Check a bright-to-dark transition and the reverse at 10, 20, 30 and 60 fps in a
stock scene and a port, including the first frame after a pause.
#### Optional filmic tone mapping and metering (#4295)

Graphics → Tone mapping saves `classic` (the default) or `filmic` in
`srp_tone_mapping`. Startup reads the saved choice. Apply publishes a new
choice (#4483). Both compiler paths build both sets of programs. There is
one extra meter technique and two extra post techniques for each DOF
variant. There are no extra render targets or draws.

`effect_gather_luminance::compile` leaves techniques 0 (first), 1 (middle)
and 2 (last) intact. At 0x1D4E69 it repeats the middle technique from
0x1D4D39 as technique 3, with `filmic_histogram` at 0x1D4D8F. After that
pass 0x1D4DD1 returns to the epilogue, skipping the final reduction.
At 0x1B1275..0x1B1329 the seven intermediate
draws (targets 69 through 63) reuse the same pixel program, with input
dimensions identifying the level. The stock 256×256 measurement and 1×1
finalization, eye adaptation, bypass and timing remain in place.

1. Reduce to 128×128 footprints with their sums, counts and linear
   extrema. Six map profiles use a disc and measure logarithms.
2. At 64×64, each 4×4 block represents an 8×8 tile of those footprints.
   Fifteen cells contain two histogram bins each, one per exposure stop.
   Each footprint contributes to adjacent bins with weights linear in
   log brightness, so crossing a bin boundary is continuous. The last
   cell holds the untrimmed sum, extrema and count.
3. At 32, 16, 8 and 4, combine corresponding bins across four tiles.
4. At 2, integrate the middle 94% by weight with partial bins, limiting
   the change from the original meter to half a stop. Present four equal
   contributions to the original finalizer. The linear and logarithmic
   cases keep their respective units. Bloom still gets the linear extrema.

At 0x1B128E the first intermediate draw records the choice for the scene
view and frame. Classic uses 1 and Filmic uses 3 for all seven reductions.
The final blend at 0x1B2A35 consumes that choice. A change during metering
waits until the next frame. The previous exposure stays available for
adaptation. Recreating the effects rebuilds the same techniques in the
same order regardless of the choice.

For each post variant (0x1B523B, 0x1B54AC and 0x1B571C) the ordinary and
0.11 weather blends occupy 0 and 1, with their Filmic versions at 2 and
3. Only 1 and 3 need the weather's grain texture, constants and adjustment
to the final pass. Each retains the original DOF inputs.

Apply the profile's exposure to
luminance. The new shoulder is `1 - (1 + x/8)^-8`, with x the magnitude
of the previous curve's natural exponent. The 0.11 weather keeps its own
filmic curve on luminance. Restore colour ratios with a common multiplier
and roll peaks into the display gamut. The dark blue tint, grain where
present, grading table and vignette still apply. The palette and contrast
can change even at the same meter reading.

Synthetic tests used WineD3D, software DXVK and RTX 3060 Ti DXVK. Across
28 meter cases per backend, linear extrema were identical and the final
meter differed from a CPU integral by less than 0.0004%. For a uniform
0.05 scene with a 3.0 lamp across 3/256 of the width the linear meter
read 0.06051 versus 0.08557 in Classic. A 60.0 glare across 5/256 still
drove it to 0.864 versus 1.222. The half-stop limit deliberately leaves
some response to such glare.

With an identity grading table and dark tint suppressed on bright pixels,
198 pairs of ramps per backend covered all programs, including bokeh and
the weather variants. For four non-neutral ramps above a peak of 0.1,
maximum error in peak-normalized components was under 0.0015. Maximum
change on the grey ramp was 0.033 on a 0–1 scale. At 1280×720 on that card
the nine meter draws and a blend with no DOF took 0.120–0.130 ms versus
0.117–0.160 ms, depending on the map profile. The test directly supplied
the meter output to the blend. It excludes eye adaptation and the rest of
a frame. Check real LUTs, muzzle flashes, team colours, dark cover and
moving between interiors and sky before making an integration decision.

### 10.1 Motion vectors and TAA

**The surfaces.** `accumulate_motion_vectors` (0x1B1B50) draws into `$user$object_motion_vectors`
the surfaces of two lists of the scene view (+4170h), each filtered by
`is_not_motion_vector_surface` (0x1B1840): from the G-buffer's surfaces (+84ACh) the skinned ones
(render surface key +48h 8, 10h, 20h, 40h), from the models the scene moved since the last frame
(+494h: `select_models`' second query, 0x150220, takes a tree item whose moved flag +2Ch is set; the
loose octree sets it at every insert and move, 0x39509, 0x3A6DC..0x3A711, and `unmove_all` 0x396C0
clears it at the end of every `renderer::render`, 0x13DE6B) the rest. `render_models` (0x1B18B0)
draws the world's, then `foreground_begin` and the first person's (the model's foreground byte
+114h or the surface's +63h against its second argument). The first person's static surfaces are in
the lists every frame: a weapon's draw moves them. PROVEN (code; counted in a capture, an AK-12
with an ACOG and a side sight: 10 first-person surfaces, 6 static, in every frame's list). The
model's `movable` byte (+115h) is read only by the shadow cache (0x172C4B), not here.

**What each writes** (`motion_vectors_accumulation.ps`, the 0.26g blobs). One permutation
writes (0, 0, 1, 0). A skinned surface can also write nonzero motion. The permutation
with DXBC checksum `58638292a120d78e1f3f383f33a34d0f` projects the position from
input v5 into the previous view. The skinning vertex shader supplies that position
from the previous bone matrices (cb3), alongside the pose from cb2. In a local
lobby capture, cb3 matched the preceding cb2 on all 221 successive pairs of
draws for each of six animated surfaces, including while the pose changed.
This establishes previous pose input for those draws. It says nothing about
visibility or other shader permutations. A static surface projects its
model-space position through the previous transform (cb0, the constant [view+138h]: its world
matrix of the frame before, kept in the scene view's map +25374h by surface, times the view matrix
of the frame before, stage +10h, copied from context +4E18h at the end of each post-process,
0x1B34ED) with this frame's projection, and writes the pixel's position less that, with the object
flag. PROVEN (bytecode, code).

**Stock TAA** (`temporal_antialiasing.ps`): the camera's motion from the linear depth and the view of the
frame before, or, where the object flag is set, minus the object's motion (and the object's where
the reprojected pixel lands on one); then half of the history there while the motion is under 1 %
of the screen (weight 0.5 x (1 - 100 |motion|), 0 off the screen), nothing past it. There is no
clamp of the history to the pixel's neighbours. PROVEN (bytecode).

**The targets.** With TAA on (render options +F0h = 2), the end of `stage_postprocess::execute`
moves the frame between three 1920 x 1080 R8G8B8A8 targets: the copy_rewrite pass draws generic0
gamma-encoded into `$user$present` (52; copy_image.ps, alpha 1), CopyResource copies it into
`$user$albedo` (13, free after the G-buffer; 0x1B2EAE), the TAA reads 13 and the history
(`$user$...` 54) and writes 52's RGB only in stock, CopyResource copies 13 into 54 for the next frame
(0x1B2F85); then the motion blur (downsample 52 into 53, two blur passes, the apply over 52), and
the last pass, when the environment asks for it: the aberration (`aberration.ps`, RGB only) from
52 into 13 and CopyResource of 13 back into 52 (0x1B34CF), which `present.ps` copies into the back
buffer. PROVEN (code; a d3d11 proxy's trace of every op, match 4424, 2026-12-04). Three full-screen
copies a frame; patch 291 (`taa_input_direct`) draws the copy_rewrite pass into 13 and leaves out
the first when the last pass runs (`client-patches/README.md`). Patch 94 turns the last pass on with its aberration while the local player overdoses
(`postprocess.last_pass` 0x1B3378, `postprocess.aberration_constant` 0x1B3451; `medicines.md`, "The overdose's
look"): `aberration.ps`'s overdose, carried in aberration_parameters.w, which no 0.26g program reads.

**The jitter.** `temporal_projection_matrix_modifier::push_jittering` (0x1BE4A0, 0.21d 0x13275F;
`renderer::render` calls it at 0x13D3E3) adds (2 jx / width, 2 jy / height) to the third row of
the context's projection (+4F58h) and returns it as it was: (jx, jy) is (0.25, -0.25) or
(-0.25, 0.25) pixels by bit 0 of scene view +1DE08h (the constants 0xA2D724, 0xA2DB64). The two
frames sample a still surface half a pixel apart on each axis. PROVEN (code); the bit alternates
every frame: OBSERVED (the capture rig's bursts log each frame's projection at the post-process's
end, map 500, 2026-12-09: (0.25, -0.25) and (-0.25, 0.25) px in turn). Patch 347 replaces the pair
by eight places (below, "Accumulating resolve").

**First person** (patch 215, `first_person_motion`). The gun and the hands keep their
own pixel's history. 0.69d0's modules (patch 161's optics and parts) are static models, and
their written motion was a share of the view's: in turns, steps and the gun's sway TAA took half
of their pixels from the world beside them (the optic half see-through, the motion blur smearing it
the same way). OBSERVED (headless captures of an AK-12 with an ACOG TA01 and a DeltaPoint second
sight, revision 74 content: see-through with TAA and no motion blur, whole with motion blur and no
TAA; an SVD's own PSO-1, also static, drawn at the world's projection, whole). Why the static path's
motion is wrong for them was not found: the previous transform's formula holds for a model fixed
to the view. The patch gives a first-person surface's previous transform its world and view
matrices of this frame (site `motion_vectors.previous`, 0x1B1A1D): a motion of 0 with the object
flag, the gun's. A first-person thing that moves on the screen (the gun's bob in a strafe) then
keeps half of its last frame's image in TAA, as the gun always has. The pass's depth test left
parts of the first person without the flag; 10.2 has that and its fix.

**Default resolve replacement** (`temporal-aa@4`, `@3`'s picture at less cost; built by
`shaders/taa_pack.py` from `shaders/sm_4_0/temporal_antialiasing.ps`). The stock resolve above is
the only blob the pack replaces. The pass already supplies the previous raw colour frame: for a
pixel nothing moved in, its other jitter sample. The shader projects into that frame with the
camera or the mesh vector (the same pixel for a flagged zero vector), checks
that the sample is on screen, and clips its colour towards the current pixel with the colours of
the eight neighbours. Where the clip passes, the two samples get equal weight, at any camera
speed; where it does not, the pixel is the current frame's, two bilinear samples along its
luminance contour. The thresholds are constants at the top of the shader, each with what it trades.

- A neighbour across a depth step (1 % of the depth; the local slope more, where the two opposite
  neighbours bracket the centre) bounds the history only while the two surfaces have not moved
  apart: under half a pixel between the frames, the jitter's own shift, it stays, from one pixel
  on it is out. The camera's motion is taken at each one's depth, a flagged mesh's from its
  vector. A skinned or held mesh has none to read: next to another surface it counts as moved
  apart once the camera's motion moves the world at its depth.
- In a still view (the camera's motion moves nothing by half a pixel, at the pixel's depth and
  from 1 m outwards, and no neighbour moved) the history is also taken when the previous frame on
  both sides of that pixel, along any of the four lines through it, fits the colours around the
  current one. A detail thinner than a pixel (a wire, a blade of grass) is in one jitter sample
  and in nothing around the other.

There is no previous depth or bone pose bound to this effect. Overlapping surfaces of similar
colour can still pass the colour test. The pass reads 30 texels a pixel, 38 where the second test
runs (`temporal-aa@2`: 14).

**Why `@4`.** Reprojecting the eight neighbours was most of `@3`'s work (a build without it took
a third less time on both replays below). A neighbour of exactly the pixel's depth and motion
has the pixel's own reprojection, so its distance from the pixel's history is 0 and only the
skinned surface's unsureness is left: `@4` takes that instead of reprojecting it, and reads each
pair of neighbours where it is used. The output is `@3`'s byte for byte: a d3d11 proxy drew both
blobs with the same bindings in every frame of two replays and compared the targets, no byte
differing (`replay-1363e385`, revision 82, a still view of a wall, 1920 × 1080: 761 frames;
match 4424, outdoors among trees and grass with players moving, 1920 × 1080: 1205 frames). GPU
time of the pass, the two blobs on alternate frames of one run (RTX 3060 Ti): the wall 11 %
less at 1920 × 1080, 14 % at 2560 × 1440; the trees 0 % at 1920 × 1080, 2 % more at 2560 × 1440
(a depth step at a quarter of their pixels, no two neighbours of equal depth among the leaves).
Branches that skip the neighbours' reprojection where no neighbour is across a depth step and
the history passes the bound (exact too) took a fifth off the wall and added 6 to 13 % among
the trees: not taken.

**Why `@3`.** `temporal-aa@2` (revision 81) left every neighbour across a depth step out
of the bound, moved or not, and gave skinned and held meshes no history. A still silhouette's
other jitter sample is the surface across the step, so along every depth edge, on the whole gun
and on every character it showed one jitter sample a frame, and sub-pixel detail in every second
one: a still view flipped by a pixel there, every frame (the owner, 2026-12-03: "everything
wobbly and unstable"). Its draw "black background uncovered beside a nearer white edge" had no
motion in it: that input is a still edge. What `@3` gives up for it: the edge pixel of a gun or a
character that moves on a still screen is a half blend with what was there a frame ago (one
pixel; nothing tells that edge from a still one), and a part of such a thing thinner than a
pixel, or the tip of a corner, leaves a half copy for a frame where it was.

D3D11 draws of the three DXBC blobs, 32 × 16 target, reading the centre texel (colour 0 to 1):

| Input | Stock | `@2` | `@3` |
|---|---:|---:|---:|
| Held edge, black history (the other jitter sample, or the pixel it moved onto) | 0.500 | 1.000 | 0.500 |
| Held surface 3 px inside its edge, black history | 0.500 | 1.000 | 1.000 |
| Still edge, farther side: black beside a nearer white, white history | 0.500 | <0.001 | 0.500 |
| Still edge, nearer side: white, the black beyond it in history | 0.500 | 1.000 | 0.500 |
| Uncovered by a mesh that moved 2 px: black, white history | 0.500 | <0.001 | <0.001 |
| Uncovered in a strafe (2 px here, 20 px the nearer surface): black, white history | 0.000 | <0.001 | <0.001 |
| Held edge, the world beside it moved 2 px, black history | 1.000 | 1.000 | 1.000 |
| World beside a held edge after moving 2 px: black, white history | 0.000 | <0.001 | <0.001 |
| Skinned edge against a far background, camera strafes 2 px at its depth | 0.500 | 1.000 | 1.000 |
| Camera pans 2 px, history supplies the other sample of a black/white detail | 0.000 | 0.500 | 0.500 |
| Mesh moves 2 px with the same detail | 0.000 | 0.500 | 0.500 |
| Object projects off screen, current black | 0.000 | 0.000 | 0.000 |
| Diagonal white edge, no history (off screen) | 1.000 | 0.750 | 0.750 |
| Point behind the old camera projects back onto the same texel | 0.500 | 0.000 | 0.000 |
| Still 1 px gap onto black, white nearer on both sides, white history | 0.500 | <0.001 | 0.500 |
| The same gap, its sides a mesh that moved 2 px | 0.500 | <0.001 | <0.001 |
| Continuous sloped surface, alternating black and white detail | 0.500 | 0.500 | 0.500 |
| Stationary flat grey | 0.250 | 0.250 | 0.250 |
| Still view: black, a 1 px white line through it in history | 0.500 | <0.001 | 0.500 |
| The same line, camera pans 2 px | 0.000 | <0.001 | <0.001 |
| Still view: black, the edge of a white thing here in history | 0.500 | <0.001 | <0.001 |

And a synthetic jittered scene, 192 × 112, the same blobs: sky, textured ground, a wall, a 0.35 px
wire, sub-pixel grass, a crate, a skinned character and the held gun. Pixels of a still view
whose output changes from one frame to the next by more than 0.05: stock 0, `@2` 2162, `@3` 12
(the largest change 0.114, in the grass). Ghosts in motion (a pixel 0.2 off the frame's own
two-sample picture, and 0.1 further off than the frame alone is), away from a depth edge / on
the edge pixel:

| Motion | Stock | `@2` | `@3` |
|---|---:|---:|---:|
| Crate moves 4 px a frame, still camera | 83 / 38 | 0 / 13 | 2 / 2 |
| Held gun against the sky moves 3 px a frame, still camera | 135 / 53 | 6 / 26 | 9 / 42 |
| Character runs 5 px a frame, still camera | 290 / 92 | 0 / 13 | 4 / 91 |
| Camera strafes: crate 6.7 px a frame, character 3.3, wall 1.3 | 410 / 179 | 0 / 17 | 0 / 12 |
| Camera turns 6 px a frame, the world sliding past the gun | 171 / 50 | 0 / 19 | 0 / 21 |

PROVEN for the blobs (`private/taa-history-check/wobble`: `taa_model.py` writes the inputs and
holds a numpy transcription of `@2` and `@3`, `draw.c` draws them with a blob, `run.sh` on the CPU
(wined3d on llvmpipe), under a view matrix that is not the identity; the transcriptions and the
blobs' pictures agree within 0.001 but for `@2`'s outermost pixels, where it compares a uv with
a bound it rounds past and takes no history: `@3` has a slack there). `@3`'s DXBC: SHA-256
`f77789cf46553618fb541ce1ee26fd0e7b3c10251237e01bc857a516c973d278`. `@3` has not been seen in a
game. `@2` was (Fire Station, AK-12 with ACOG TA01, 1920 × 1080, motion blur off: thirteen poses
standing, strafing and turning, `private/taa-history-check/review`): single pictures, which
cannot show a change from one frame to the next.

**Accumulating resolve** (`temporal-aa@10` with exe patch 347, 2026-12-09; the owner of the 2xTAA:
"the antialiasing we made made the picture very unstable"). What a 2xTAA resolve can do is bounded by
its input: two samples of a pixel, the raw frame before as the history. `@3`/`@4` are steady in a
still view; in motion they decide per pixel and per frame whether the other sample may count, and
where it may not the pixel is the frame's own sample, a quarter pixel one way and then the other:
thin and distant things (spot 3's handrails) crawl as the player walks. Patch 347 takes the history
from the resolve's picture ($user$present, before the motion blur; `client-patches/README.md`) and
moves the jitter through the Halton (2, 3) sequence's first eight places; the resolve:

- reprojects the pixel's surface into the history as `@4` does (camera motion from the depth, a
  flagged mesh's vector, a flagged zero vector at the same pixel) and reads the history there
  through a Catmull-Rom filter (five bilinear reads), so that following motion does not soften it
  frame after frame;
- bounds it by the 3 x 3 neighbourhood of the current frame (YCoCg, mean +- 1.25 deviations within
  the extremes), clipping it towards the bound's centre; a detail thinner than a pixel is kept, as
  in `@3`, where the history on both sides of it along a line through it fits the colours around the
  pixel now, but only where no neighbour across a depth step has moved apart from the pixel (`@4`'s
  test), in motion too;
- adds a share of this frame: 0.1, up to 0.5 for a surface that moves 8 px a frame or more (each
  frame of motion resamples the history; `@5` had 0.2 from 4 px, and a wall walked past was smeared);
  a flagged zero vector and every sampled pixel within
  14 of one take the history only while the camera has not moved the world at 0.5 m by a pixel and the
  history is among the colours of the 3 x 3 around the pixel, else this frame alone (`@6`; `@5` gave
  them half of the history at most, and with a history that accumulates the hands were drawn twice as
  they moved: the owner, 2026-12-10, "hands двоятся and blur", "only on 2xtaa");
  every pixel takes the history only as far as it is among the colours of the 3 x 3 around it, and
  while the camera moves, only as far as it is within their spread (`@7`: a net, glass or smoke is
  drawn over the world without depth or motion and read where the surface behind it was; London's
  scaffolding net was smeared as the hands had been). Flicker at spot 3 walking, luma levels a frame:
  handrails off 6.26, `@4` 5.59, `@5` 2.13, `@6` 2.12, `@7` 2.14; foliage 8.70, 5.88, 3.24, 3.86, 4.22;
  the frame's sample is its 3 x 3 samples weighted by exp(-8 d^2) of their distance from the pixel's
  centre after the jitter (the place from `frame_index`, the patch's), and the frame counts by its
  nearest sample's weight, so the picture is that filter's and not the pixel's whole square's.
- `@8` (the owner, 2026-12-10, on revision 91's `@6`: "2xtaa became very soapy"). Any motion,
  a tenth of a pixel too, resamples the history, and the Catmull-Rom read loses a little of the
  finest detail each time; at a share of 0.1 that loss is taken again for about ten frames, so a
  walk kept about half of anti-aliasing off's detail (and a still view among trees, eight jitter
  places averaged, less than `@4`'s two). Now a surface that has moved half a pixel takes at least
  0.35 of the frame (`RESAMPLED`), and the frame's sample is sharpened against its 3 x 3 (a tent),
  by 0.75 standing and 2 moving (`STILL_SHARPEN`, `MOVING_SHARPEN`), times the history's share of
  the pixel (where the frame makes the pixel alone, nothing was lost) and clamped to the colours
  around the pixel (no halo past its neighbours). The sharpening is of what goes in, not of the
  picture fed back: the history's loop gain stays under 1, so nothing grows from frame to frame.
  Fine detail (mean |Laplacian| of the luma, as a share of off's at the same frames) at the owner's
  spots (`private/renders/rev91-soapy-taa/`): standing 77 to 100 % (revision 90's `@4` 77 to 87 %,
  revision 91's `@6` 62 to 83 %), walking 74 to 98 % (66 to 77 %, 57 to 78 %), strafing 79 %
  (69 %, 61 %), turning 83 to 92 % (65 to 70 %, 68 to 76 %). Flicker of spot 3's far handrails
  (each frame against the one before moved onto it, both blurred by 1 px, luma levels): walking
  0.78 (`@4` 2.03, `@6` 0.72, off 2.04), strafing 2.00 (2.62, 1.36, 3.32), turning 1.23 (1.15,
  1.14, 2.04); still views as `@6`. The share floor alone (no sharpening) gave back 3 points of the
  20 lost: the sharpening is what returns the detail.

The targets stay R8G8B8A8 (gamma-encoded): with a share of 0.1 a frame within 5 levels of the history leaves it as it
is (the change rounds away), so a converged pixel stays within 5 levels of its mean; that is an error fixed in
place, not a flicker. No new target, no memory. Anti-aliasing off and FXAA run none of it.

Measured (2026-12-10, the capture rig's bursts, map 500 at 2560 x 1440, the owner's settings with
motion blur off, revision 90 content with `@5` over it; `private/renders/image-stability/taa/`):
the change of each pixel from the frame before, moved onto it by optical flow, at the far stairs'
handrails (spot 3) walking 3.5 m/s: off 6.3, FXAA 6.6, `@4` 5.6, `@5` 2.1 (luma levels); turning
30 deg/s: 7.0, 7.2, 3.7, 2.0; the posters' wall walking towards it (spot 1): 1.40, 1.60, 1.10, 0.79.
Blurred alike by 1 px first, the handrails walking 2.2, 2.3, 2.0, 0.7. A still view: no mode moves
more than another (the floor of 0.6 there is every mode's). Sharpness standing, `@4`'s (the mean
|Laplacian| on the posters' wall 7.0 against 7.6, off 9.3); walking, softer (the handrails 31
against 46, off 67), as each frame of motion resamples the history. OBSERVED. The jitter's place
and the projection's offset the resolve reads were shown by a debug build drawing them into a
corner (each the place the rig's log has for that frame). Not seen: a moving character or the gun
(no player in a capture), Windows, other GPUs, the pass's GPU time (it reads 32 texels a pixel, 40
where the sub-pixel test runs; `@4` 30 and 38).

**Idle animation** (`temporal-aa@10`, 2026-12-12). The owner saw intermittent blur as the lobby
character idled. With a fixed camera the object flag can accompany a zero vector even
as the pose changes. In that case `@8` could keep about nine tenths of the last pose at the same
pixel whenever its colour still fit the new 3 × 3 neighbourhood.

On those pixels the history lookup lands exactly on the texel. One load gives its colour.
The other four reads sample the quadrants of a 3 × 3 tent shifted by the inverse screen jitter
to line up with the current frame's tent. A change in the tent's Y raises the minimum share of
the current frame up to 0.8. The tolerance accounts for quantization, local contrast and how
much the centre's change differs from the tent's. The last term keeps a thin stitch hit by
only some jitter samples from flashing. This also applies to held meshes in matches. The
surrounding rings still guard against camera movement alone. Both history paths take five
reads per pixel before the thin-detail test.

Measured the two packs' DXBC under Wine D3D11 on the CPU, feeding the 8-bit result back over
96 synthetic frames with all eight jitter positions (`private/taa-history-check/idle/`).
Mean absolute error against the supersampled current pose fell from 12.15 to 8.03 levels for
a swaying textured surface and from 5.68 to 4.48 for slower, lower-contrast motion. Mean
frame-to-frame change at rest rose from 0.440 to 0.449 and 0.263 to 0.269 levels respectively.
The largest steps at rest rose from 11 to 15 and 10 to 13. With identical history, the RGB
control changed only flagged zero-vector pixels. With feedback, the thin-detail test also saw
changes up to three pixels outside the mark in that sequence. Live lobby appearance and GPU
cost remain unmeasured.

**Turning the lobby camera** (intermediate test pack `temporal-aa@11`, 2026-12-13). The motion target is
shared with motion blur. At 0x163432 the stock renderer reused its HDR colour format
for target 18. In the lobby this was DXGI 26 (R11G11B10_FLOAT), so negative UV
displacements became zero before the resolve saw them. `SIGNED_OBJECT_MOTION` selects
the engine's DXGI 10 (RGBA16_FLOAT) path just for this target. It costs four extra
bytes per pixel on the former 26 path, about 7.9 MiB at 1080p. Captures of opposite
turns showed both signs on the character, in agreement with camera reprojection.

The resolve now compares the pose on every flagged pixel at its reprojected position.
The old 16 samples in rings could miss an object entirely after it left. Instead,
`TAA_HISTORY_RGBA` enables the alpha write at 0x1D6A71. Patch 347's existing copy
carries four codes into the next frame. In order, 252 through 255 mean object
interior, object edge, world edge and world interior. Edges have a neighbour of
the other kind in the 3 × 3. The nearest history texel supplies the code before
colour filtering. Invalid codes and jumps of two or more use only this frame.
Alternating between the two edge codes keeps subpixel coverage on a still silhouette.
The method cannot distinguish two surfaces with the same mark by that mark alone.

In a 64-frame local DXVK lobby turn, history matched the previous output byte for
byte on all 63 transitions. Replayed the same 768 × 576 centre region with signed
motion through both pixel shaders on Wine D3D11. For frames 5–35, excluding a
20-pixel margin at the history lookup, 367,606 world samples landed on a previous
object pixel. Of those, 2,222 with `@10` and 178 with `@11` differed from the current
sample by more than 32 levels in any RGB channel. This measures stale-colour risk,
not perceptual quality. The 96-frame idle tests above gave motion errors of 8.02
and 4.48 and resting changes of 0.451 and 0.270. A separate one-pixel strip moving
four pixels a frame across a flat background left 85.62 levels of mean error at
the vacated pixels with `@10` and zero with `@11`. `tools/check temporal-aa` draws
the packaged shader in both directions and checks that a stationary jittered edge
still accumulates. No GPU timing or in-match visual comparison was made.

**History validity** (intermediate test pack `temporal-aa@12`, 2026-12-13). Patch 347 tracks the
resolve and its subsequent copy separately. The next resolve needs a copy
from the preceding scene-view frame, the same scene, view, history texture,
resolution and motion source, and matching projection scales within 0.1%.
Both reprojections use the current projection, so zoom can invalidate them.
Jumps over two metres or turns over 30 degrees in one frame count as cuts.
Bits 0–2 of `frame_index` still select the jitter. Bit 16 skips all history
reads and bit 17 ignores an object motion target the stage did not draw for
this frame: `motion_vectors.accumulate` (0x1B1B50, accumulate_motion_vectors'
start, its one caller 0x1B236F) notes the scene view and frame the stage drew
the vectors for, so the resolve uses them exactly when the stage's own test
(table above, step 1) drew them, the motion blur's case included.

The history alpha byte now holds the object flag in bit 7, edge evidence in
bit 6 and a logarithmic depth code in bits 0–5. Depth is
`clamp(round(14 + 6 log2(z)), 1, 62)` for view depth in metres. Codes 0 and
63 fail closed. Load the nearest texel before filtering colour. Compare its
code to the unrounded depth expected in the previous view, within 0.8 of a
step. This allows for rounding and a small slope. A change of flag or a
depth mismatch normally uses just the current reconstructed sample.

Jitter can switch sides at a stationary edge. A flag change needs edge
evidence in both frames. For the same flag, allow a current depth step or
a previous nearer world edge missed at rest. A thin sample with farther
neighbours on opposite sides sets the edge bit while still. Without that
exception a 0.4 pixel wire's mean step rose from 6.30 to 13.48 levels.
With it the step stayed 6.30. In motion, reduce the thin-detail exception
where the current neighbourhood has almost no contrast. After the history
copy, `render-scale@2` presents alpha 1 to the HUD at every scale.

**Measurements.** A second 64-frame lobby turn supplied identical signed
motion, depth, camera and colour inputs to the three packaged shaders on
Wine D3D11. The table counts pixels with a difference over 32 in any RGB
channel between the resolve and the current jittered input, frames 5–35,
excluding the outer 20 pixels at the history lookup. The depth groups use
the original floating point depth, differing from the expected depth by
more than 0.15 octaves. These counts locate possible trails. The jittered
input itself aliases, so small differences alone cannot establish quality.

| Reprojected region | Samples | @10 | @11 | @12 |
|---|---:|---:|---:|---:|
| World uncovered by object | 280,013 | 1,841 | 81 | 34 |
| Object covering world | 14,083 | 1,935 | 1,969 | 200 |
| Different world depths | 146,795 | 10,175 | 10,200 | 1,708 |
| Different object depths | 30,648 | 2,604 | 1,023 | 151 |

The 96-frame moving pose errors remained 8.02 and 4.48, with resting
steps of 0.451 and 0.270. After the lobby turn, the mean object step was
0.573, 0.609 and 0.608 respectively. Only two of @12's 345 steps over
32 occurred over stable marked inputs (raw change under 8 and depth change
under 0.02 octaves). A moving one-pixel strip on another marked surface
left 15.38 levels of mean error with @11 and zero with @12. The same strip
with no mark, depth change or camera motion still left 12.33. An untracked
effect can be indistinguishable from a subpixel detail. Quantized depth
also cannot separate close surfaces, and object motion has no Z component.

The built @12 client under DXVK resolved 64 lobby frames with the jitter in
sequence. In the 768 × 576 centre region, all 63 history copies matched the
previous output byte for byte. All 28,311,552 object flags and depth codes
matched the inputs. See `private/taa-history-check/visibility/audit/`.
`tools/check temporal-aa` covers the feedback loop, stationary detail,
camera motion, reset, disabled vectors and presentation.

**Surface filtering and thin detail** (`temporal-aa@14`, 2026-12-13).
History must belong to the same visible surface. At a silhouette a bilinear
lookup may mix two surfaces even when its nearest texel passed the depth test.
At current or previous edges, test each of the four central cubic taps for
depth and motion class before normalizing the surviving weights. Negative
lobes are omitted there. Inside a surface retain the five-read Catmull-Rom
filter. Applying the shorter filter everywhere reduced moving texture
contrast from 91.8% of the supersampled reference to 65.4%. Keeping it
at edges preserved 91.8%. Adjacent object velocities that diverge by one
pixel force a new sample even at equal depth.

The alpha layout above still applies to ordinary samples. Bit 6 now also
marks depth steps. At unmarked edges scale the depth code by 39/62 before
rounding. This preserves the range and reserves 24 byte values for thin geometry.
On the first miss of a nearer world edge the resolve discards its colour
and remembers the jitter phase (104–111). A nearer sample bracketed by
farther neighbours on opposite sides must return twice at the same still
pixel. One return (112–119) can be a reversal, as the moving strip test
showed with @13. The second (120–127) allows blending across misses.
Each observation renews the phase. A miss at that phase expires it.
Movement and coverage changes invalidate this state.
The ordinary flat-background case drops an unsupported isolated colour.
For effects without motion or depth, compare a newly arrived sample to
the previous neighbourhood to avoid fading it in over several frames.
Such effects over textured backgrounds remain ambiguous.

On the same synthetic moving strip, mean error on vacated pixels was
zero both without depth and with a depth step but no object flag (@12
gave 12.33 in each case). Overlapping marked surfaces at equal depth
went from 6.81 to 0.53. A stationary 0.4 pixel wire's mean step was
6.30 levels. The moving pose errors were 8.01 and 4.47. The D3D11 test
checks the arriving colour as well as the trail, wire expiry, fractional
reprojection, and opaque presentation at 100%, 125% and 150%.

Another lobby turn supplied 60 frames. With the same crop, frame range,
threshold and signed inputs as above, the three shaders produced these counts.

| Reprojected region | Samples | @10 | @12 | @14 |
|---|---:|---:|---:|---:|
| World uncovered by object | 430,724 | 3,318 | 146 | 145 |
| Object covering world | 19,651 | 2,528 | 253 | 253 |
| Different world depths | 101,939 | 7,924 | 1,672 | 961 |
| Different object depths | 11,515 | 492 | 39 | 23 |

During frames 49–59 the mean frame-to-frame change on unmarked pixels
rose from 0.184 levels with @12 to 0.204 with @14. The more responsive
resolve can show more jitter. Post-process motion blur runs separately
after the history copy.

In a separate live lobby turn with the packaged @14 shader at 1920 × 1080,
the 64 captured frames had continuous jitter and motion of both signs.
All 63 history copies matched byte for byte in the 768 × 576 crop. The
28,311,552 samples had no mismatched object flags or ordinary depth codes.
56 samples used the thin geometry states. In a static map replay without
players the resolve took a median 0.995 ms over 471 GPU timestamps on an
RTX 3060 Ti under DXVK (10th–90th percentile 0.566–1.669 ms). This measures
one draw under variable load. Multiplayer performance remains unmeasured.
See `private/taa-history-check/visibility/audit/final/`.

**Character contours** (`temporal-aa@15`, 2026-12-13). On a diagonal
silhouette the eight jitter phases can alternate between cloth and the
surface behind it. The closest samples used to have both extra weight
and local sharpening. A Sobel gradient over the existing 3×3 taps now
finds a coherent brightness step. Require an object boundary or evidence
from depth on a marked mesh. The second depth difference picks up small
steps between layers of clothing while cancelling a linear slope.
It only affects reconstruction. The history test keeps its depth tolerance.

At those edges, align the current colour to the pixel centre with a
bilinear sample, weight phases equally and suppress sharpening. The
correction fades as motions diverge and skips thin foreground ridges.
Where a depth or object boundary restricts the available history taps,
give the aligned sample more weight as the contour moves. Close surfaces
that move together keep the usual motion weight.

The D3D11 test used a diagonal band with a slope of 0.223 pixels per row
and values 154 and 46. After 16 warm-up frames, the largest change over
24 stationary frames at partially covered pixels was 11 levels for @10,
13 for @14 and 5 for @15. For the next 24 frames the band advanced 0.375
pixels per frame. The moving columns give mean absolute error against
32 horizontal subpixel samples at the moving boundary.

| Surface behind the band at depth 2 | Mean stationary step @14 → @15 | Moving error @14 → @15 |
|---|---:|---:|
| World at 5 | 3.12 → 2.03 | 38.20 → 25.09 |
| Marked at 2.4 | 2.75 → 1.97 | 33.45 → 22.43 |
| Marked at 2.01 | 2.67 → 1.94 | 23.96 → 21.84 |

With the two marked surfaces moving together the errors went from
32.95 to 17.64 and 12.95 to 12.08. The separate pose tests gave 7.96
and 4.46 during motion. At rest the mean frame changes rose slightly
from 0.451 to 0.453 and 0.270 to 0.274. The test band models a strap.
It cannot establish how the new backpack writes its depth or motion.

A separate local Basement lobby run used a 2400×1350 scene in a
1920×1080 window. All 454 measured frames drew both `temporal-aa@15`
and `render-scale@3` through several idle animations. The fixture
predates the backpack. See `private/taa-history-check/render-detail/`
and the paired AA-off measurements in [high-end-rendering.md](high-end-rendering.md).

**Thin world detail in motion** (`temporal-aa@16`, 2026-12-14). The owner on
revision 97, level_01/day_4 (map 117), a thin sparse tree against the sky:
"with antialiasing on that tree starts to shimmer its branches", "when
walking", only with TAA. Standing, its branches were pale and thin (the
jitter's samples averaged); walking, dense and dark. The position target holds
the sky at the far plane (1500 m in a capture, read with a debug build of the
resolve), so branches against it are nearer surfaces with farther neighbours.
Two rules of @12–@15 dropped their history in motion, neither in @10:

- a change of the sampled surface at a world pixel (the jitter moving a
  silhouette across it) and the thin-detail states took the history only
  while the camera was still (under half a pixel a frame);
- `fresh` (a neighbour across a depth step moved apart) counted the sky
  moving apart from a branch against the branch too, and gave its pixels
  this frame alone.

So in motion each branch pixel was one jitter sample, all branch or none,
and averaged again once the camera stopped. @16: for a world pixel those
rules hold while no nearer surface has moved apart from it, standing or
walking (an object's contour still needs a still camera), and only a nearer
neighbour across a depth step makes a world pixel fresh: what a nearer
surface uncovers is the farther surface's pixels, whose history is still
dropped. A still camera takes the same paths as @15, so do objects.

Headless bursts at his place (eye 27.83 20.32 14.76, his settings, 2560 ×
1440, one step a frame at 75 frames a second), the tree's box: the share of
it drawn at full branch darkness (luma under 40), standing → moving.

| Motion | @10 (rev. 96) | @15 (rev. 97) | @16 |
|---|---:|---:|---:|
| Standing | 19.6 % | 19.6 % | 19.6 % |
| Walking 3.5 m/s | 20.0 → 20.8 | 19.9 → 24.6 | 20.0 → 20.3 |
| Turning 4°/s | 19.4 → 18.2 | 18.6 → 24.0 | 19.4 → 18.1 |
| Walking and turning | 19.6 → 19.6 | 18.9 → 26.2 | 19.4 → 20.1 |
| Strafing 2 m/s | 19.4 → 17.0 | 19.8 → 20.4 | 18.8 → 18.1 |

@15 also swung with the jitter's eight-frame cycle (20 to 30 % walking and
turning). Strafing, @10 smeared the branches over the sky; @16 does not.
The pictures: `private/renders/taa-tree-shimmer/`.

**The held weapon while turning** (`temporal-aa@17`, 2026-12-14). The owner,
in the revision 98 test (150 % render scale): "when I move the camera a bit,
hands dither". The first person writes no vector, with the flag (patch 215),
and since `@6` such a pixel was unsure (it stayed on the screen, or with the
world as a standing character would) and took this frame alone once the
camera moved the world at an arm's length by half a pixel or more: the gun
and the hands were one jitter sample a frame in any turn. Not new: `@10`,
`@15` and `@16` draw them alike (below). Since `@12` the history's stamps
tell an object's pixels from the world's, which was what that rule kept
apart. @17: a flagged surface without a vector within a metre (`HELD_REACH`)
is held: it stayed where it is on the screen, and its history is tested as
any object's (stamps, the colours around it, the pose test). Farther, the
rule is as before.

A D3D11 draw of the blobs: a held gun (flagged, no vector, 0.4 m) over a
textured wall at 20 m and thin branches against the sky, 160 × 96, the jitter's
eight places, the result fed back; the camera at rest, then turning. The
gun's pixels' change a frame (fixed on the screen: ideally its rest level)
and the error of the gun and its edge against a 4 × 4 still frame, levels:

| Turn, px a frame | `@10` / `@15` / `@16` change | `@17` change | `@16` error | `@17` error |
|---|---:|---:|---:|---:|
| 0 | 1.2 | 1.2 | 4.2 | 4.2 |
| 0.25 | 1.2 | 1.2 | 4.3 | 4.3 |
| 0.5 | 7.7 | 1.2 | 6.2 | 4.4 |
| 1 | 17.2 | 1.2 | 10.9 | 4.8 |
| 2.5 | 17.2 | 1.2 | 11.0 | 4.8 |

With the gun lagging the turn by up to 3 px and bobbing 0.6 px (what a
held weapon does, still no vector), `@17`'s error is 9.5 to 10.2 against
`@16`'s 8.4 to 11.7 (0.4 more at half a pixel a frame, less from three
quarters on). No case of the D3D11 test has a flagged surface nearer than
2 m, so it takes `@16`'s paths.

**School silhouettes** (test pack `temporal-aa@20`, #4195 and #4213). At a world
depth step the resolve still sharpened individual jitter samples. At rest
the sample nearest a pixel's centre got more than twice the average weight.
In a turn the history filter could reject the sky side of a branch on a
hit and the branch side on a miss, even when both moved together.

At rest use equal phase weights at a world depth step. When jitter changes
which side was sampled and both frames saw a world edge there, the old
coverage survives a colour mismatch. Align a coherent outline to the
pixel centre as for characters, and in motion align even sparse or newly
uncovered detail. An object or reticle still cannot contribute an unmatched
history tap. Only world edges with less than half a pixel of relative
motion across every depth step share coverage, with bilinear weights.
Otherwise retain the separate surfaces. A confirmed wire keeps its
own coverage across a miss until the original phase or visibility tests
expire it. Its neighbours now contain partial coverage too.

`tools/check temporal-aa` draws a stationary diagonal at 20 m against
sky at 1500 m and a half-pixel branch panning a quarter pixel per frame.
After two warm-up cycles the next three measure luma levels. The branch
error sums absolute coverage errors across three pixels in each row.
The trail measures the vacated pixel just beyond those three.

| D3D11 test | @19 | @20 |
|---|---:|---:|
| Stationary silhouette, peak frame step | 13 | 5 |
| Stationary silhouette, mean coverage error | 8.94 | 5.82 |
| Moving branch, mean error per row | 43.57 | 38.57 |
| Moving branch, mean trail | 0.36 | 0.32 |

School daylight, map 120, eye (58.088, 20.784, 35.176), direction
(−0.992, −0.039, 0.121). Headless v101 replay at 2560×1440, vertical
FOV 80°, native render scale, motion blur off, motion vectors on. With
33 still frames the number of frame steps exceeding 8 luma levels near
the crate (x 1095–1289, y 718–735) fell from 562 to 267. At (1219, 718)
the first eight samples spanned 5–91 before and 50–61 after.

On the distant roof (x 1178–1262) take the mean of the two pixels
straddling each column's strongest average drop in y 456–489. The
mean absolute step of this line's brightness fell from 0.87 to 0.48.
The sky changed too. Subtracting the average of strips 3–5 pixels
above and below gives 0.86 to 0.33. Individual pixels still vary.
With AA off the same adjusted step was 0.06 over 17 frames.
Weather runs in wall time and those bursts took 11.3, 24.4 and 6.7 s.

School rain, map 757, eye (54.161, 17.141, 132.611), direction
(−0.080, −0.012, −0.997). Same settings. Take the first 16 frames
after the initial frame of each burst, one camera step per frame at
75 Hz. Track the crown (x 1030–1239, y 305–474) with a plane at 27 m,
the approximate depth from registering frames one jitter cycle apart.
Mean absolute frame step in luma levels after aligning to that plane:

| Camera | AA off | @19 | @20 |
|---|---:|---:|---:|
| At rest | 16.86 | 4.62 | 4.29 |
| Walking 3.5 m/s | 17.83 | 8.90 | 7.12 |
| Strafing 2 m/s | 16.45 | 13.03 | 9.39 |

These are independent replays. The measured changes include wind,
rain and any residual motion from the plane approximation.

**Moving gradients** (`temporal-aa@21`, #4198 and #4200). This includes
@20. Between silhouettes, a shadow or lit wall can have a smooth
brightness gradient over the three-by-three neighbourhood. The weighted
sample position relative to the jittered centre is the first moment
of the Gaussian taps divided by their summed weight. The tent's moment
is zero. Adding `sharpen * (current - tent)` multiplies the displacement
by `1 + sharpen`. The remaining offset to the pixel centre times the
local colour slope is the correction on a linear ramp. Estimate both
slopes from the existing opposite taps. Apply the correction in proportion
to motion up to half a pixel per frame, before the usual colour clamp.
Depth steps, marked surfaces and object outlines keep their own filters.

The D3D11 test tracks two perpendicular ramps of 32 levels per pixel
through a pan of one pixel per frame along each axis. Maximum drift
from their midpoint fell from 2 levels with @20 to 0 with @21. The
four synthetic silhouette measurements above held with @21.

Cologne, map 746, same resolution and FOV as School. The covered
view looked from (32.569, 33.444, 20.200) toward (0.996, −0.085, 0.027),
the outdoor view from (3.497, 33.454, 15.337) toward (−0.998, −0.040, 0.055).
Turn 5°/s at 75 Hz and align 16 frames by camera rotation. The temporal
measure below is the mean absolute second difference of luma in levels.
The spatial gradient tracks the accompanying change in local contrast.

| Region | Temporal @19 → @21 | Spatial @19 → @21 |
|---|---:|---:|
| Shadow edge | 2.57 → 2.36 | 6.67 → 6.66 |
| Sunlit wall | 4.15 → 3.79 | 12.17 → 12.21 |
| Grass in the opening | 6.21 → 3.86 | 12.67 → 9.70 |
| Fence | 2.23 → 1.84 | 3.76 → 3.51 |
| Skyline | 3.98 → 2.77 | 5.14 → 4.49 |

With @19, switching off ambient occlusion or lowering shadow quality
changed the first two temporal measures by at most 2%. Walking at
3.5 m/s and aligning to the wall plane, @21 reduced them from 3.73
to 3.55 and 5.70 to 5.36. The wall held its contrast through a turn.
Foliage and the skyline softened, and wind varies between captures.

**Sight marks in adjacent history taps** (`temporal-aa@22`, #4350).
The old centre rejects stamp 64. On a moving surface, five bilinear reads
also see texels up to two pixels away. The animation and thin-detail tests
can see adjacent colours too. Those samples used to carry the old mark into
the next frame even after the sight left the view.

The mark retains stamp 64. Within two texels on either axis of a lit mark
the resolve writes the current, unmixed colour with invalid depth (zero).
The next frame rejects those centres before using a filter. The search
runs only within three pixels of the two projected bounds. Inside them it
can cost 25 current-frame reads and suspend smoothing on glass close to the
mark. A bright background inside the bound can also meet the existing
brightness threshold.

`tools/check temporal-aa` changes the colour of one lit pixel before the
mark disappears. It compares all pixels of the next frame over eight
jitter phases with camera and mesh motion, a second sight, a mark at the
viewport edge and an unlit control.

**Grass in the wind** (`temporal-aa@24`, #4474). Grass writes no motion vector: of the
G-buffer's surfaces `is_not_motion_vector_surface` (0x1B1840) lets only the skinned vertex keys
through (8, 10h, 20h, 40h at 0x1B187C..0x1B1897), and a grass instance is not a model the scene
moves; the three `motion_vectors_accumulation.ps` programs of its vertex type had no draw to
reach them (none was counted). The wind moves
it in the vertex program alone: a vertex at p (model space, the instance's scale `v9.w` x 10) goes
by 0.125 |p| p.y x `wind_info_parameters.z` x sin(w (0.81 x + t)) cos(w (0.81 z + t)) along
`wind_info_parameters.xy` (and down by as much), x and z its world place, w the vertex's own rate
(`v6.w`), t
`scene_time` (seconds: the renderer's clock, 0x141CF0). PROVEN (code, the blobs). So to the resolve a
blade is the world, and with the camera at rest its edge is a still one.

At rest, where the sampled surface at a world edge changed (the history's stamp has another depth,
both frames saw an edge there), `@20`'s rule took the change for the jitter's and kept the old
colour whole (`kept = 1`), at a tenth a frame. When a blade moved off a pixel whose new surface
has depth steps of its own (other grass, twigs), its colour stayed there: a speck a frame for
each pixel left, fading over some 20 frames, behind every blade moving a pixel a frame or more.
`@24` keeps it whole only while a neighbour of the pixel is of the stamp's depth (the surface
the history saw is still beside it, as the other side of a still edge always is); otherwise the
old colour gets the bound like any history. Still edges keep their coverage; nothing drawn changes.
What it costs: 48 instruction slots more of 1527 (eight depth codes, four `log`s), no read more
(the eight depths are the ones the neighbourhood loop read), run only at rest at a world edge
whose sample changed surface.

How large, at a game's frame time (headless bursts, the scene's clock stepped 33.3 ms a frame,
map 100 `level_07/evening_3`, 2560 x 1440, against the frames of the same clock and camera with
anti-aliasing off; a speck is a pixel 24 of 255 off 2 px or more from every outline, in a piece of
at most 24 px). At half a metre, the camera still: 32 specks a frame before, 21 after, in a patch
of 1.8 million pixels; a cloud of faint dots beside a blade tip that moves 2 to 3 px a frame over
twigs, 30 pixels a frame more than 12 of 255 off before, 18 after. At a metre 6 and 5. In a turn of
2 degrees a second, 1 to 7 before and after: a moving camera resamples the history anyway. A
still view where the wind moved nothing changes from frame to frame as before (0.98 and 0.99
levels; 0.03 % of the pixels by more than 8). At 60 frames a second the wind moves a blade half as
far a frame and the specks are fewer. The dots are faint at 1 : 1; what is left is mostly at a
slow tip, where the blade is still beside the pixel it left (`private/renders/shader-review/grass-taa/`).
OBSERVED.

#### Details thinner than a pixel, and edges while the eye turns (pack temporal-aa@32)

A slot, a wire or an edge has a share of a pixel, and each frame's one sample hits it or misses it. Only the mean of
many frames is the share, so what drops the history there makes dashes that move. Three rules of `temporal-aa@31` did:

- `around_of` protected only what a sample hits NEARER than every centre around (a wire). What it hits FARTHER, through a
  slot, was clamped to the colours of one frame. Now both are the pixel's own; a slot's outline is the nearer surface's
  and moves with it, so there is no motion to compare.
- `tap` took a texel of the history only at the pixel's own depth. Beside an edge half of the texels were refused as soon
  as the picture moved by a part of a pixel. Now, where nothing around has moved apart, a texel is also the pixel's when it
  shows a surface beside it now, or held shares of several surfaces with this one among them a frame ago (the history's w
  is below 0 there, and one of the texel's four neighbours has this surface's depth).
- a moving pixel took 35 to 50 % of the new sample, 3 samples in effect. Where surfaces meet it takes `MOVING_EDGE`, 25 %.
  The number is the least error against the exact share on slots, wires and edges at 1 to 14 pixels a frame: 10 % blurs
  (a slot 0.37 pixel high keeps 58 % of its light at 1.4 pixels a frame), 35 % flickers more; 20 to 25 % is flat.

Measured by the compiled program on a software device, made-up scenes with sky (4.0) through a dark wall (0.03), against
the exact share, as the tone curve shows it. Flicker is the rms change of a pixel's error from one frame to the next.

| scene | pixels a frame | flicker @31 | @32 | error @31 | @32 | line's light @31 | @32 |
|---|---|---|---|---|---|---|---|
| slot, 0.25 pixel | 0 | 0.031 | 0.021 | 0.070 | 0.028 | 0.49 | 0.99 |
| | 1.4 | 0.199 | 0.096 | 0.114 | 0.068 | 0.68 | 0.93 |
| | 5.3 | 0.187 | 0.093 | 0.121 | 0.068 | 0.74 | 0.84 |
| wire, 0.25 pixel | 1.4 | 0.195 | 0.096 | 0.111 | 0.068 | 0.85 | 0.93 |
| edge | 1.4 | 0.131 | 0.070 | 0.086 | 0.066 | | |
| | 5.3 | 0.152 | 0.072 | 0.088 | 0.069 | | |

**What stays.** Walking past, surfaces at different depths move apart and what is behind an edge is new each frame: the
history there is another place's, and the flicker is as before. A bright strip in the surface itself (same depth) has no
data that tells it from a change of the light: it stays clamped, 0.13 of its light when still. A line drawn at one sample a
pixel (SMAA 1x) is there or not; T2x has two samples.

#### What the resolve draws for itself, and with what (2026-12-31, pack temporal-aa@34)

Moving the resolve to the middle of the frame (patch 451) made temporal anti-aliasing dearer than the post-process's
resolve was: the frame's depth and motion are drawn a second time without the jitter, and the light and the gloss that
water reads are resolved too. What each of these is for is above ("Below native resolution" has the table of who reads
what). Four things they did bought nothing, and are gone; the picture is drawn by the same rule from the same inputs.

- **The light and the gloss are made by the picture's draw**, at 100 % as below it. Their own draw looked for the pixel's
  surface, its place a frame ago and what is beside it (`past`, `around_of`: 18 reads of the two depths) a second time.
  `light_and_gloss` takes the picture's.
- **Only where water can be drawn.** A frame with a water surface in the camera's frustum resolved them at every pixel,
  also with the water behind a wall. The stage that draws the water (`water.draws`, slot 14) now tells the box of the
  world around the surfaces it draws (the union of their world boxes, `ssr_frame`), and the next frame's resolve makes
  light and gloss at a pixel only if the way from the eye to the pixel's opaque surface passes through that box, half a
  metre added each way (`reads_light`: the water is drawn with a depth test, so it cannot cover a pixel whose opaque
  surface the eye reaches before the box). Elsewhere the history holds a mark (x below 0), which no later frame takes
  for a light, and the write-back into the frame's own targets (31, 15) leaves the pixel as it is. A 0.11 weather's
  rain reads the light at every pixel a drop covers: everywhere, as before. A water surface is in the box from the
  frame after the camera first has it, as the first water surface always was.
- **The motion pass with the jitter holds what the game moves.** The resolve reads it for one thing: whether a detail
  thinner than a pixel, which a sample hit and no pixel's centre did, moves apart from the surface behind it
  (`around_of`). Skinned surfaces, the first person and moved models are drawn into it as before. Grass and what the
  wind sways are not (`Purpose::Samples`, `motion_data.rs`): such a detail is taken by the camera's motion at its
  depth, which differs from its own by the sway of one frame; the pass at the pixels' centres, which places every
  pixel's history, has them all. Below 100 % both passes are whole: there each sample is asked whose surface it is.
- **A static surface's depth is drawn by the depth-only technique.** The second depth was drawn by the G-buffer's own
  programs with no colour target: every material's vertex and pixel program, its textures and constants bound for a
  draw that writes depth. Every material effect has a technique for depth alone (9: `vertex_base` and `z_only`, one
  pixel program for all materials, no texture, `stage_gbuffer::render_models`' pre-pass byte), which the game compiles
  and never draws with. `gbuffer.technique` (0x17749E) chooses it per surface while the depth is drawn again, where it
  draws what the G-buffer's programs do: the material neither tests the alpha nor is one-layer glass (its record's
  +4 and +0Bh; technique 9 binds no `t_base`), its G-buffer vertex program reads no texture (a displacement sequence;
  technique 9's has none), and the motion pass does not draw the surface (skinned, first person, moved, swayed: that
  pass tests its depth against this one, bit for bit, so it keeps the vertex program it was made with). The stencil it
  writes is the G-buffer technique's (the same reference, replace, always). With glass in view below 100 % the normals
  are drawn too, by the G-buffer's programs, as before.

What was looked at and left:

- **A depth without the jitter from the jittered one.** Inside a surface it is exact (one over the depth is linear on
  the screen). At an edge it is not there: the pixel's centre can be on a surface that none of the frame's samples
  around it hit, and which surface a centre is on changes with the jitter, so every silhouette that the sky, water,
  glass or smoke is drawn against would move from frame to frame. Not taken.
- **Depth and motion of grass and leaves in one draw.** They are drawn twice without the jitter: into the depth by the
  G-buffer's programs, which test the alpha, then into the motion target by the motion programs, which do not and test
  the depth for equality instead. One draw needs a motion program with the G-buffer program's own alpha test (the
  grass's has four more reads, 3.6). Not built.
- **The kept depth.** It is copied once a frame (4 bytes a pixel) for the next frame's resolve. An exchange of the
  two textures would need the copy's source untouched until the next frame's G-buffer, and the glass layer's run fills
  target 9 again after the resolve.

Measured 2026-12-31 (RTX 3060 Ti, 2560 x 1440, Baked DO and TAA, fixed views of a replay with nobody in the map; each
pass's time on the GPU by timestamps over a pose's 9.5 s, one game at a time with the GPU to itself, one run a number).
All that temporal anti-aliasing adds to a frame, GPU ms; revision 110 resolved in the post-process:

| map, view | revision 110 | revision 118 | now | of it: resolve | written back | depth again | motion, samples | motion, centres | copies and the linear depth |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Vector Laboratory, open (grass, trees) | 1.25 | 3.26 | 2.26 | 1.00 | 0.03 | 0.82 | 0.01 | 0.21 | 0.19 |
| Vector Laboratory, inside | 1.16 | 1.89 | 1.32 | 0.73 | 0.05 | 0.39 | 0.01 | 0.04 | 0.10 |
| Vector Laboratory, hall | 1.16 | 1.40 | 1.34 | 0.74 | 0 | 0.44 | 0.01 | 0.04 | 0.11 |
| Tarakanovsky Fort, open | 1.21 | 2.80 | 1.98 | 1.00 | 0.05 | 0.61 | 0.00 | 0.13 | 0.19 |
| Tarakanovsky Fort, inside | 1.17 | 2.77 | 1.97 | 0.91 | 0.05 | 0.64 | 0.00 | 0.17 | 0.19 |
| Tarakanovsky Fort, long | 1.15 | 2.69 | 1.86 | 0.85 | 0.04 | 0.67 | 0.01 | 0.13 | 0.17 |
| London v0.32, floor | - | 1.38 | 1.30 | 0.63 | 0 | 0.43 | 0.01 | 0.06 | 0.17 |
| London v0.32, room | - | 1.34 | 1.24 | 0.67 | 0 | 0.36 | 0.00 | 0.04 | 0.17 |
| London v0.32, stairs | - | 1.19 | 1.15 | 0.64 | 0 | 0.28 | 0.01 | 0.05 | 0.17 |

The whole frame on the GPU in the same runs, 118 and now: Vector 11.70, 10.74 and 10.17 against 10.68, 10.08 and 10.19;
the Fort 10.34, 10.17 and 9.53 against 9.53, 9.36 and 8.71; London 10.52, 9.94 and 10.28 against 10.12, 9.81 and 9.98.

Both Vector views with a written-back column and all of the Fort's have a water surface in the frustum and none on the
screen: revision 118 resolved the light for every pixel there (1.2 to 1.7 ms of resolve), now for the pixels the box can
cover (in the Fort's inside view under a tenth of the screen). What is left over revision 110 is the second depth, 0.3 to
0.8 ms: the depth-only technique takes little off it on the GPU (the time is the triangles', not the pixel programs'),
and under grass and trees it and their motion are 1.0 ms of the open view's 2.3.

The render thread's stages by breakpoints (ms a frame, one quiet run each, the Fort's three views, 118 and now): the
frame less its present 8.38, 10.25 and 9.42 against 7.37, 9.48 and 8.29; the G-buffer's stage, which draws the motion
pass with the jitter, 1.37, 2.11 and 1.88 against 0.93, 1.46 and 1.27; the stage the resolve is in 1.64, 2.71 and 2.50
against 1.35, 2.43 and 2.11; the sun's shadow maps, which nothing here changes, 1.12, 1.02 and 0.85 against 1.07, 1.08 and
0.84. Vector Laboratory's open view the same way: 8.07 against 6.92, the G-buffer's stage 1.49 against 1.05, the
resolve's 1.61 against 1.31, the shadow maps 0.98 against 0.93; London's stairs 13.45 against 11.95, 1.05 against 0.91,
1.14 against 0.84, 1.21 against 1.15 (their other views ran beside other work in one run of the two).

The two draws themselves, by the processor's cycles around each (3.7 GHz), the two ways on alternate frames of one game;
each number the least of 64 frames, the mean of a game's windows over its three views (the machine was busy then: the
means of all frames are higher by a half to as much again, with the same shares). The depth again by the G-buffer's programs and
with the depth-only technique: Vector Laboratory 1.19 and 0.90 ms, Tarakanovsky Fort 1.05 and 0.80, London v0.32 1.19 and
0.80. The motion pass with the jitter whole and with the moved surfaces alone: Vector 0.34 and 0.05 ms, the Fort 0.46 and
0.03. The whole frame's draws, the views above: Vector 3337, 2669 and 2255 before, 3058, 2565 and 2183 now; the Fort 3052,
4600 and 4046 before, 2737, 4015 and 3628 now.

The picture (stills and 24-frame bursts walking at 1.5 m/s and turning at 30 degrees a second, a stepped clock, the same
camera path in every run): two runs of revision 118 differ from each other as much as one differs from this (the wind's
phase and the grain are not the clock's): Vector's open view 2.98 levels of 255 in the mean between two runs of 118 and
3.03 against this, its inside view 0.86 and 0.80; a view of Vector's flooded cellar, water across the screen, 0.71 to 0.77
against this, 0.02 to 0.10 % of the pixels over 4 levels. A pixel's mean change from one frame of a burst to the next:
Vector walking 12.737 and 12.742 in two runs of 118, 12.738 now, turning 20.272, 20.272 and 20.284; London walking 3.527
and 3.600 in two runs of 118, 3.604 and 3.502 in two of this, turning 4.891 and 4.955, 4.959 and 4.903; the Fort walking
17.822 and 17.834 now, turning 25.722 and 25.756; over Vector's water walking 3.414 and 3.408, turning 5.328 and 5.327.

#### Below native resolution (render scale 85 and 67 %)

State 2026-12-23: written and compiled; the resolve's arithmetic is checked on made-up frames (a port of
it in Python: a still and a moving edge, a wire); **no game has run it**. 100 % and above are drawn as before.

The rule (the owner's): every pixel of the window has its exact depth, motion and surface. Only the
colour of the lit opaque scene is computed at fewer points, and a pixel takes it from samples of its own
surface: this frame's, and those the history holds where the exact motion lands on that surface at the
depth it had. No colour decides anything.

**Two sizes in a frame.** The engine has one table of targets for a window (window+118h, 76 places of A0h) and
its effects bind their textures by name when they are compiled: the context's own `res_texture` of each
place (+123Ch + n * A0h). `renderer_context::set_target_context` 0x149BD0 (ESI the context, EAX a table,
the force on the stack) puts every pass on another table: it clones each place's texture into the
context's (`res_texture::clone` 0x3D1000, counted references) and makes `screen_res` of the table's size. So a
scale below 100 % has two whole tables (`vostok/render_size.rs`, `WindowTable`):

- the window's own, of the samples' size (`render_window.targets_size`), with a depth-stencil of ours;
- a second of the window's size, made by the engine's constructor 0x162860 (create_targets with it) at the same
  set_size and taken down by its destructor 0x1628B0. A place points into itself: the table never moves.

At `frame.opaque_lit` (0x1AB912, the start of slot 13) the frame changes over, once: the emission is added to the
samples; the places of one size whatever the frame's (59 to 72, 74, 75: the eye's luminance, the
scattering tables) and the god rays (4, 5) become the second table's too, by reference; the context
takes the second table; viewport and depth-stencil are the render output's; `perform_surfaces_clearing`
0x13C660 clears them as at a frame's start, with slot 4 passed over: its clear (0x17C290) is of
`$user$rain_shadow_map`, in no table, drawn once a frame and still to be read by the glass run, water and rain. The next frame's setup_render_output_window (0x13D297) puts the
window's table back. `hud_options/render_size.rs` holds which part a frame is in (`Part`).

| Drawn | At | Reads |
| --- | --- | --- |
| slots 0 to 12: shadows, G-buffer, decals, wetness, AO, probes, lights, sun, sky, composition and its reflections, fog; the emission | the samples | their own table |
| the second depth (the window's depth-stencil, target 9), motion (18), distortion (16, 17) | the window's | the frame's surfaces, unjittered. With glass in view the normals (10) and the decals too: the glass's AO reads them beside a pane, nothing the other two |
| the resolve: 55, and 31 and 15.y always | the window's | samples: 55, 9, 18, 31, 15 of the first table; the window's 9 and 18; its history and kept depth |
| slot 13, the sky's forward stage | the window's | the window's depth |
| slot 14, water | the window's; its reflection (6) half of that | 55, 56 (its copy), 9, 31 (foam), 15.y (gloss), 71, 72 |
| the glass run (patch 447), slots 2, 4 to 7, 9, 11, 12 again | the window's; its AO as at 100 % | the window's G-buffer it writes itself over the one above, 9, depth; its own 8, 20 to 38, 40 to 44; the frame's god rays (5), of the samples |
| slots 15, 16: forward, lights on it, the lit particles | the window's; 57, 58 half of that | 9, depth, 71, 72 |
| slot 17, rain | the window's | 9, 31 (the 0.11 weathers'), 56 |
| slots 18, 20: particles | the window's | 9, depth, 57, 58 |
| slot 19, distortion | the window's | 55, 56, 16, 17 |
| slot 21, volume fog | the window's | 9, 55 |
| slot 22, the foreground | the window's | depth |
| slot 23, post-process: bloom, lenses, motion blur, eye adaptation, sharpening | the window's and its halvings | 55, 18, 9 of the window; 59 to 70 |

**What is kept is exchanged, not copied.** At 100 % the samples' depth (9) and motion (18) are kept for the resolve, and the
picture goes from 56 into 55, by the two targets changing textures (`render_size::exchange`): the `render_target`'s
resource +0Ch and view +14h, its `res_texture`'s +1ACh and +1B4h, all that its destructor 0x3D25C0 lets go. The context
then takes its table again, forced. Every pixel of 9 is written after it (0x176940 binds no depth-stencil, so the
copy's stencil test passes everywhere) and 18 is cleared.

**The gather** (`temporal_antialiasing.ps`, `sampled()`; since pack temporal-aa@31). A sample counts for a pixel when it
fell on the pixel (within half a pixel of its centre) and does not move apart from the surface there: that is the
surface's share of the pixel, an edge's smoothness; or, from further off, when it is the pixel's own surface: of its
class (patch 450), of its motion within half a pixel, and on its plane. One over the depth is linear on the
screen over a plane, so the plane is known from the pixels beside: the slope of a side whose next two pixels are
on one line with this one. A first-person surface is compared in its own depth. The weight is exp(-4 d²), d in the window's
pixels; the history's w holds the weight gathered, at most one cycle's (2π), 1.5 where it was resampled
between texels. The light and the gloss that water and the 0.11 rain read are gathered by the same draw, of the same samples.

**The jitter** has 8 places for each window pixel a sample stands for: 12 at 85 %, 18 at 67 % (Halton 2, 3).
By arithmetic a still pixel has 5 to 11 samples of its own in a cycle and waits 5 frames at most (85 %: 6
to 11, and 3). The 0.11 weathers accumulate too: the pair of places they keep at 100 % leaves pixels without a sample.

**The textures' detail.** The device picks a level by the distance of the samples, the picture has the
window's pixels: the G-buffer's and the decals' programs and the emission's sample with the engine's states moved by
log2(samples / pixels) / 2 (-0.23 and -0.58 levels; `samplers.pixel` 0x3D5EF3,
`vostok/surface_detail.rs`), and the texture streamer is given the window's size (`render.streaming_size` 0x13D42D).

**What has no exact form**, whatever the method, because no data says it:

- what changes in place (a moving light or shadow, a scrolling texture) has no motion: with nothing guessed
  from colours it comes in over a cycle, 12 to 18 frames, where 100 % holds the history within the frame's colours;
- a pixel whose surface neither a sample in reach nor the history has (a thin thing just uncovered) has no
  colour that frame. It shows the nearest sample with no weight, so the first sample of its own replaces it whole;
- the edge of a thing that moves against what is behind it is as the pixels' centres say: no smoothing until it rests;
- beside a pane the glass run's AO reads the opaque surfaces' normals without their wetness: slot 4 wets the samples alone.

**Memory** at 2560x1440 with every option on, by the places' formats: 511 MiB of frame and resolve targets at 100 %
(567 with water or 0.11 rain in view); 804 at 85 % and 691 at 67 % (42 more with glass in view, as at 100 %). A lower scale saves shading, not memory.

A scale below 100 % without TAA waits at the window's size (`Frame::WaitingForTaa`) and the menu dims it
(`SrpNeeds.as`). Targets the device refuses leave the scene at the window's size, with a red console line. Apply, and TAA on or off, make the targets again at the next frame; the old go first.

### 10.2 Motion blur

**When.** `stage_postprocess::execute` draws it while `r_motion_blur_quality` (opt+E4h) is not 0 and
the game is not paused (dword 0x1F1DA3C, which `game::pause` 0x1ED5C0 sets and `resume` 0x1ED650
clears; 0x1B2334), after the anti-aliasing: `motion_blur.ps` once into a target of its own, a second
time at `r_post_process_quality` 2 and a third at 3, each over the one before (0x1B3074, 0x1B310F,
0x1B31A7), then `motion_blur_apply.ps` over the frame, blended by the blur's alpha (0x1D6495). With
it on, the object motion vectors are cleared (`clear_surfaces` 0x1B1E70) and drawn (10.1) without
temporal anti-aliasing too, both only while `r_post_process_quality` is not 0. PROVEN (code).

On Vostok's 0.11e profile, patch 350 replaces the downsample and repeated draws with a
single full-size gather. The engine's blur gate and scale still apply. The 0.11e gather
has 13 taps for 12 intervals. See [the Vostok comparison](v011-weather.md).

**The shader** (`motion_blur.ps`, keyed by GLOBAL_POST_PROCESS_QUALITY alone in `shaders/masks`; 0
to 2 are one program). A pixel's motion is the camera's (its linear depth through the view of the
frame before, less where it is) or, where the object motion vectors flag it (x² + y² + z above 0),
the object's alone; both times 0.04. Nine taps of the frame along it, from -0.09 to +0.07 of its
length (at most 0.1) over the frame's time, times `motion_blur_scale_parameter` (0x3CD480 by
`r_motion_blur_quality`: 0.2, 0.6, 1.0); the alpha is 250 x (28.57 x the motion)², at most 1. So
the blur's reach follows the speed on the screen, and its weight the square of one frame's motion.
Quality 3's program does not take a tap whose depth is under 1 m and nearer than the pixel's own,
where the pixel is no object: the world beside the gun keeps the gun's colour out. PROVEN
(bytecode).

**First person.** A flagged pixel with no motion is left as it is: the gun, the hands, and since
patch 215 the static parts and optics. One without the flag is moved with the camera at its own
depth, which for something 10 cm from the eye is most of the screen in a strafe. The pass that
writes the flags (10.1) tests the frame's depth, less-or-equal, and writes none (the effect's
states, 0x1D55C3..0x1D55E1), and its first-person draw did not pass everywhere: in a strafe whole
triangles of an aimed optic's housing, and most of the black surround of a stock PSO-1, stayed
unflagged, and the blur put the wall beside the scope in their place, in jagged patches (the
owner, 2026-11-29: "on some maps motion blur still distorts weapon scopes"). Standing or turning
on the spot they passed. OBSERVED (headless captures, Fire Station, an AK-12 with an ACOG TA01
and an SVD with its PSO-1, the owner's settings: no anti-aliasing, motion blur 3, post-process 3;
`private/renders/scope-motion-blur/`); why the first person's depth in that pass is behind its
own in the frame was not found (its place on the screen agrees: without the test the flags end
at the scope's own edges).

Patch 215 now draws the pass's first-person surfaces at the front of the depth range
(`motion_vectors.first_person`, 0x1B1DFB, after `foreground_begin`: the viewport's greatest depth
set to its least through `backend::set_viewports` 0x11C080; `foreground_end`'s code puts the
viewport back, 0x1B1E3A). Nothing of the world is in front of the first person, and every
first-person surface writes the same vector (none, with the flag), so each is written whole and
their order does not matter. What is seen through a lens is not flagged (the forward stages draw
the glass): the picture in a scope is blurred as the world is; the housing is not, and the
reticle stayed sharp in every capture.

### 10.3 The last pass's sharpen (`aberration.ps`; #4474)

`colour = sqrt(z (colour^2 - soft) + soft)`: the frame against `t_frame_color_downsampled`, both
squared, z the environment's `sharpen_amount` (`aberration_parameters.z`: 0.9 to 1.5 over the 269
projects, 1.4 on `level_07`'s evenings, 1.3 on its days, 1.25 in its rain; 23 projects turn it off).
A pixel under sqrt((z - 1) / z) of its surroundings (0.53 of them at 1.4) is below zero under the
root: a NaN, which the grain's `saturate` and the target draw as 0, channel by channel. PROVEN
(bytecode). In a patch of grass that is every gap between lit blades, and the ground beside a close
one: single black, blue or red pixels (the blue of a yellow patch is the last channel to go), which
come and go as the blades move.

Counted as pixels with a channel at exactly 0 where that channel's 5 x 5 median is 16 of 255 or
more (headless, 2560 x 1440, `level_07/evening_3` outside the warehouse's west door: a patch at 5
to 20 m, and one at 13 m seen through the door; share of the patch's pixels):

| | patch | through the door |
|---|---:|---:|
| released exe, anti-aliasing off | 0.94 % | 2.65 % |
| released exe, temporal | 0.11 % | 0.30 % |
| test build, its six new effects on, anti-aliasing off | 1.76 % | 3.64 % |
| the same, SMAA | 1.28 % | 2.66 % |
| the same, temporal | 0.15 % | 0.45 % |
| test build, the six effects off, SMAA | 0.72 % | 1.89 % |
| with the floor below (released exe temporal; test build SMAA and temporal) | 0 | 0 |
| test build, SMAA, the pass without its sharpen | 0 | 0 |

`level_07/day_3` (1.3, a bright patch): 0.03 % and 0.08 % with SMAA, 0 with the floor. The same
by eye, as dark pixels standing alone (luma under 0.05 where the 5 x 5 median is over 0.10), test
build with SMAA: 1.18 % of the patch, 0.21 % with the floor, 0.08 % with no sharpen at all (the
gaps that are that dark on their own); over 12 pictures of a still view 5.1 % of the patch's pixels
were one at some time, 0.9 % with the floor.

**The floor** (pack `overdose-view` from version 2, the four permutations with the sharpen): the
sharpen takes a pixel no further below itself than it can take one above, `max(sharp, colour^2 / z)`
for z over 1 (the most it adds is `colour^2 z`; z up to 1 softens and never went negative). A pixel
over 0.76 of its surroundings at 1.4 is sharpened as before; a darker one keeps 0.85 of itself, where
it went darker still and, under 0.53, to black. The picture's detail stays (steps of 0.08 of the range between neighbours in the
patch: 89,700 before, 83,900 with the floor, 51,400 without the sharpen). Every thin dark line next
to something bright is drawn less black than before, everywhere, not in grass alone.

## 11. The captured frame

**How.** RenderDoc 1.44 hooks DXVK's Vulkan inside the Wine process through its Vulkan layer
(`ENABLE_VULKAN_RENDERDOC_CAPTURE=1`, the layer's directory in `VK_ADD_IMPLICIT_LAYER_PATH`), on
the headless Xorg dummy display, and the frame is triggered over RenderDoc's target-control port
(qrenderdoc's python, `TriggerCapture`), so no input reaches the game. Two things were needed:

- Wine 11.8 runs the 32-bit game in wow64 mode and maps GPU memory below 4 GB with
  `VK_EXT_map_memory_placed`, which stock RenderDoc 1.44 hides; DXVK then fails ("Failed to map
  Vulkan memory"). A 169-line patch to RenderDoc passes the extension through (its structs
  serialized, the reserve flag dropped on replay).
- DXVK with `dxvk.enableDescriptorBuffer = False` and `dxvk.enableGraphicsPipelineLibrary = False`;
  `DXVK_SHADER_DUMP_PATH` dumps every DXBC it creates, named by SHA-1, which maps each Vulkan
  shader of the capture back to its `resources.db` path.

The frame: the Basement (`srp_lobby 2`, stock `lobby_scene/day`), 1280x720, live layers
(stock db + patches 12..40), `r_shadow_quality 1`, `r_ambient_occlusion_quality 1`,
`r_lighting_quality 1`, `r_ssdo on` (inactive: SSDO needs AO quality 3), default lobby camera.
1161 actions, 1150 draws, GPU 2.25 ms (RTX 3060 Ti, replay timestamps). OBSERVED.

**The order**, as drawn (pass = render-target set; this confirms section 1):

```
cached shadow maps refreshed (copy_shadow_map, depth_accumulate), 4 x D16 1024
gbuffer           71 draws  normal R16G16F, albedo RGBA8, surface_parameters RGBA8, D24S8   433 us
position copy     R16F linear depth; decals 16 draws into the three G-buffer targets
SSAO              decode_position, downsample (640x360), ssao_hemisphere_optimized, filter_upsample
ambient           environment_probe_lighting (2), ambient_light (30 + 2) with their masks,
                  apply_ambient_lights, apply_ssao_and_hba
local lights      14 lights (9 point, 5 spot), 78 accumulator draws; per shadowed face: its D16
                  256 map (12..51 caster draws), then mask + 2 accumulator draws         515 us
sun               shadow_mask, sun_shadow; atmosphere, god rays
composition       composition, subsurface_scattering, atmosphere on geometry
forward           forward_lighting (41), gbuffer_emissive_pass (6), forward_base, probes;
                  olta, fire particles, distortion
post              motion vectors; log luminance -> reductions -> eye_adaptation; bloom (6 blur
                  levels, lens flares); complex_post_process_blend; TAA; motion blur;
                  aberration/sharpen; present; then the UI (Scaleform, 139 draws)
```

**Lights, OBSERVED:**

- Every point/spot accumulator draw blends ONE/ONE (add) into both `accum_diffuse` and
  `accum_specular` (R11G11B10F). Each light draws its stencil mask, then technique 0 (front
  faces, depth LESS_EQUAL) and technique 1 (back faces, no depth test): section 4.3's volumes.
- A shadowed point light is six 2D faces, each lit right after its own map was rendered:
  12 accumulator draws for a shadowed point light against 2 for an unshadowed one. Three point
  lights re-render their faces every frame into the shared 256 map; the others read cached
  maps of their own (`static_shadows`).
- `s_shmap_local`: comparison LESS_EQUAL, linear min/mag/mip, clamp to edge.
- A face's `view_to_light_matrix` has |row 0| = 1 (90 degrees) and Q = 1.00662, i.e. near 0.025
  and far = the range (3.8 m): section 4.3's projection. `shadow_z_bias` is 0 or 0.0002,
  `shadow_transparency` 0, `shadow_map_size` 256 for every shadowed light in the Basement.
- Emission: `gbuffer_emissive_pass` draws into the composition's target (`generic0`) with blend
  ONE/ONE add, depth LESS_EQUAL (6 draws in this frame): section 6.2 seen in a frame.
- The tone mapper reads the adapted luminance 0.0493 (`eye_adaptation.ps`'s 1x1 output).

**Stock against PCSS** (section 13). Same exe, same layers, same default camera; the PCSS run
adds a test `resources.db.patch_41` with the 32 rebuilt light shaders (DXVK's dump confirms they
were the ones drawn). Pairs are the HDR scene before the post-process (`generic0` after emission)
and the local-light diffuse accumulation, both sides tone-mapped with the stock frame's adapted
luminance and the game's own curve (section 10, without bloom and LUT): one fixed exposure, not
each side's own. The character's idle pose differs between runs.

Pairs (`srp-026g/docs/images/renderer-026g/`; left stock, right PCSS; `r_shadow_quality 1`):

- `pcss-6cm-feet-scene.png`, `pcss-15cm-feet-lights.png`: the character's shadow on the floor.
  Contact hardening: sharp where the boots touch the floor, wider and softer along the shadow away
  from them (clearest with the 15 cm light); the stock edge is one texel everywhere.
- `pcss-6cm-crate-lights.png`: the crate and the window bars' shadows on the floor.
- `pcss-15cm-full-scene.png`, `pcss-15cm-full-lights.png`: the whole view with a 15 cm light.
- `pcss-6cm-shelf-lights.png`: the shelf's shadow on the brick wall and the bench's on the floor.
  The first version (`pcss-first-try-shelf-lights.png`) lost most of both and left blotches: its
  receiver-plane bias (the full kernel radius times a slope clamped at tan = 10) pushed the
  compared depth behind a blocker that sits a few cm from its receiver. The current version
  biases each tap by its own distance from the centre and clamps the slope at tan = 2 (section
  13), and the normal offset is 1.5 shadow-map texels along the normal instead of the stock
  9 cm towards the light: the bench shadow is back whole, the shelf's band is back; the far
  lower-left corner of the shelf's shadow is still lighter than stock.

**The game's own final image** (`final/` beside those pairs; `final_ldr_no_ui`: textured,
composed, post-processed and tone-mapped by the game, before the UI). Every panel is labelled with
its frame's adapted luminance; within one lobby they differ by at most 1.5 %, an exposure change of
0.3 % (the curve's (key/L)^0.2), so the panels are at the stock frame's exposure. Basement:
stock | 6 | 15 | 30 cm (`basement-*.jpg`: full view, boots, shelf and bench, crates). The Bunker,
the hybrid-baked pack with live shadowed lamps (`lobby_scene/stk2_bunker` @10h, its own test
patch 41 with the shaders as patch 42): stock | 15 | 30 cm (`bunker-*.jpg`). A contact sheet per
lobby. What they show:

- Basement: the long shadows of the character and the crates widen and soften with the radius;
  the shelf's shadow on the wall loses its far lower-left corner (all radii).
- Bunker: the shelves' and crates' shadows on the back wall soften visibly at 15 and 30 cm. Two
  new faults: the pool of a light right at the floor in front of the boots is cut by black,
  shadow-map-texel steps (a receiver very close to the light: the widest kernel, clamped at the
  map's edge), and the dark ellipse of the pendant's shade on the vault turns pale and blurred
  (a 15 or 30 cm light inside a shade smaller than that; one radius for every light is wrong for
  it: the per-light size).
- Cost in the Bunker (25 shadowed draws): stock 96 us, PCSS 219 us (15 cm), 225 us (30 cm).

Shadows lost or added against stock, OBSERVED (local-light diffuse in 8x8 blocks, the character
masked out; % of blocks over 25 % brighter / darker):

```
                        shelf wall   under bench   whole view
first try, 6 cm, q1      +46 / -0     +26 / -1      +5 / -2
per-tap bias, 6 cm, q1   +15 / -0      +5 / -3      +2 / -1
current,   6 cm, q1       +8 / -3      +2 / -6      +2 / -2
current,  15 cm, q1      +14 / -4      +4 / -6      +2 / -3
current,   6 cm, q2       +6 / -1      +3 / -1      +4 / -2   (against stock q2)
```

**Cost, OBSERVED** (GPU time of the 57 shadowed light draws of this frame, RenderDoc replay on an
RTX 3060 Ti while a Blender render shared the GPU, so +-10 %; 1280x720; the 21 unshadowed light
draws stay at about 95 us):

```
r_shadow_quality   stock     PCSS 6 cm        PCSS 15 cm
       1           182 us    363 us (+181)    362 us (+180)
       2           355 us    600 us (+245)    -
whole frame (sum of draws): stock 2.25 ms (q1) / 2.49 ms (q2); PCSS 2.34..2.42 ms (q1) / 2.82 ms (q2)
```

PCSS at quality 1 (16 blocker loads + 8 compares) costs what the stock quality 2 filter does,
within the measurement's noise (363 against 355 us). Frames per second were not measured: under the dummy display and the
capture layer the frame rate is set by the CPU and the 60 Hz mode, and the shadow cost
(0.1..0.25 ms a frame here) is below what fps would show; the per-draw GPU time is the measure.

## 12. Compiling replacement shaders

(The recovered sources and the map of all 286 families: [shaders-026g.md](shaders-026g.md).)

**The compiler.** Every 0.26g blob's RDEF names its creator,
`Microsoft (R) HLSL Shader Compiler 9.29.952.3111`: the June 2010 DirectX SDK's fxc /
D3DCompiler_43, the same as 0.10b. `srp-026g/shaders/fxc.nix` (the vostok flake's
`dxsdk-shader-compiler`) takes `fxc.exe` and the native `D3DCompiler_43.dll` from Microsoft's
`DXSDK_Jun10.exe`, pinned by hash (the hashes are in `srp-026g/shaders/README.md`); it runs under
Wine (keep the native DLL beside fxc.exe; Wine's builtin d3dcompiler is a different compiler).
The flags are `/Zpr /O3 /T ps_4_0 /E main`, as vostok's `docs/shaders.md` proved for all 3,402
shipped 0.10b blobs. The game cannot compile HLSL; it only loads blobs. PROVEN.

**A blob** (`shaders/sm_4_0/<family>.<ps|vs|gs>/<permutation>` in resources.db) is a u32 count,
that many 264-byte records (a 260-byte include path, a u32 mtime), then the DXBC. The include list
of the 0.26g point light shader dates its sources to 2013-12 .. 2015-01 and names
`brdf.h`, `ssdo_common.h` and `shadow_quality.h`, which 0.10b does not have: the 0.10b sources
are not the 0.26g ones, so the 0.26g light shaders were rewritten from their disassembly. A
replacement blob keeps the stock blob's include records and swaps the DXBC; it ships as a file of
a resources patch (`release/build-patch`), like any content. PROVEN (the game loaded such a patch,
section 11).

**The round trip.** `point_light_accumulator.ps` and `spot_light_accumulator.ps`, reconstructed
from the 0.26g blobs (one file each, the permutation's three digits as `/D SHADOW_QUALITY`,
`/D USE_SSDO`, `/D SHADOWED`), compile with that fxc to the shipped DXBC:

```
                          point   spot
byte-identical            12/16   12/16   (container, checksum and all)
one mov placed elsewhere   4/16    4/16   (B = 1 and C = 1: `mov r4.w, 1.0` one slot later;
                                           the same instructions, declarations and RDEF)
```

So the constant layout (cbuffers, offsets, names), the resource and sampler slots, the outputs,
the G-buffer decode, the BRDF and the stock shadow filter of the reconstruction are the shipped
ones. PROVEN. The sources and the scripts are in `srp-026g/shaders/` (its README): `fxc.sh` (fxc
under Wine in its own prefix), `lights.sh check <resources.db>` (compile every permutation and
compare with the shipped DXBC; anyone can rerun it), `lights.sh build` (db-ready blobs, stock or
`--pcss`, for `release/build-patch`). They are not in `release/content.tsv`: nothing ships.

vkd3d-shader 2.0 (`vkd3d-compiler`) reads DXBC and was used for nothing here: fxc's own
`/dumpbin` gives the reflection (cbuffer layouts, `[unused]` members, bindings) the
reconstruction needs, and only fxc reproduces the shipped bytes.

**What a session creates** (2026-12-19, #4274; read in the exe beside 0.10b's `resource_manager.cpp`,
`effect_cook.cpp` and `shader_binary_source_cook.cpp`, which 0.26g follows but for the points below).

- *When.* Nothing is created for the whole of `shaders/sm_4_0` at the start. An effect is compiled
  when its resource is asked for: `effect_cook::translate_query` (0x3E0330) runs the effect's
  `compile` once caching (`begin_pass` 0x3D9F60 only records each pass's three names and
  configurations, compiler +61F4Ch), asks for one binary per name (three requests a pass; no test
  of the registry was seen there, so a registered shader's file is read again), and
  `on_binary_shaders` (0x3DF800) compiles again: `begin_pass` calls
  `resource_manager::create_xs_hw_impl` (0x3C24F0 vertex, 0x3C2B60 geometry, 0x3C31D0 pixel; its
  three calls 0x3DA0F4, 0x3DA149, 0x3DA1A5 are their only callers). PROVEN.
- *One shader a name.* `modify_shader_configuration` (0x3D9DC0) writes the option globals into the
  configuration and, when `shaders/masks` lists the family for the stage, keeps only the listed
  macros. The manager's registry (an STLport map at +8803Ch, +88054h, +8806Ch) is keyed by the
  family's name and those 16 bytes: found, the shader is returned (0x3C3246; 0.10b had this lookup
  commented out and made a shader a pass). So there is one hardware shader for each family and
  masked configuration, which is one for each file. Nothing is keyed by the bytes: two names with
  the same DXBC are two shaders. The reload flag (+94920h) is written by the constructor alone.
  Two counters nothing reads: shaders made (+96BB8h) and requests the registry answered (+96BBCh).
  PROVEN.
- *What a shader keeps.* A `res_xs_hw` of 5D20h (vertex) or 5D1Ch bytes (geometry, pixel) from the
  render's allocator ([1F1D960h], the arena "render", a fixed 320 MiB): its references, the
  device's shader (+8), the family's name, the DXBC's size, and five vectors with their room
  inline (0x3DEF50: 768, 128, 1,344, 10,752 and 10,752 bytes) that `D3DReflect`'s constants,
  samplers, textures and buffers are parsed into (0x3DF22C..0x3DF277). The reflection is released
  (0x3DF28E). The DXBC is copied into a `D3DCreateBlob` for the call and released after it
  (0x3C35BB..0x3C381E). `begin_pass` copies the shader's data into the compiler's own
  (0x3DA1EE..0x3DA2B0); nothing writes it afterwards. It dies in `release_impl` (0x3C3840,
  0x3C38F0, 0x3C39A0), the destructors' only caller, when its references reach 0. PROVEN.
- *The file.* The whole file is read as a raw managed resource, the include records with it.
  `converted_shader_loaded` (0x3DC950) reads their count alone, to point past them (4 + 108h x
  count, 0x3DCA6D..0x3DCA83): nothing reads a record. The `binary_shader_source` holds the file
  (+118h) until it is destroyed (0x3DC790); the effect's sources are a map local to
  `on_binary_shaders` (destroyed at 0x3E0041), so the file is held for the effect's compile.
  PROVEN for the reads; LIKELY for the release (the resource system's own keeping was not read).
- *How many.* The players' base archive (2026-12-13) holds 36,956 shader files (879 MB: 573 MB of include
  records, 306 MB of DXBC), 6,540 distinct programs (90 MB); the stock db's 14,745 files are 4,356
  programs. DXVK 3.1.1 names a cached shader by its stage and the DXBC's own checksum (bytes
  4..20: of the 159 `vertex_base.vs` files, 32 programs, 153 have theirs in one install's cache),
  so its cache counts the programs a game created: 1,344 after nine days of play (195 vertex, 1
  geometry, 1,148 pixel; 232 of `gbuffer_pass.ps`'s 1,704, 29 of `vertex_base.vs`'s 32), 960 in a
  player's report. PROVEN (counted). Identical programs exist across families too (counted family
  by family the archive's are 6,753), so a family's name is part of what a shader is.
  A match held about 1,330 live hardware shaders, 30 MiB of the render arena (a probe of the arena
  on 2026-12-01, not repeated).
- *What a duplicate costs.* One more `res_xs_hw` (23.8 KB of the render arena, which has been full
  in live games: `memory-profile.md`), one more `CreateVertexShader` or `CreatePixelShader` with
  its `D3DReflect` and parse, and one more device object. DXVK up to 2.x finds an existing shader
  module by the bytecode's hash (`D3D11ShaderModuleSet`), so there the object is a small wrapper;
  3.1.1's lookup was not read. What a Windows driver keeps per shader is NOT KNOWN. The arena is
  reserved whole, so its shaders take nothing from the address space outside it. How many of a
  match's shaders are duplicates is NOT MEASURED: `vertex_base.vs` cannot have more than 32
  different ones, and one match's shaders of every name are as many as the programs nine days
  created, so LIKELY hundreds.
- *Patch 419* (`shader_share`, `client_patch.md` section 3.157): a vertex or pixel shader about to
  be made from the DXBC a live shader of the same family was made from is that shader. Its table
  is 64 KiB of the patches' arena.
- *Patch 500* (#4287, `shader_model`), optional program per permutation. A second query for
  an absent family would hit the missing-file path in `converted_shader_loaded` (0x3DC9F7).
  Keep one lookup. A paired file has the original include records and a normal SM4.0 DXBC,
  with the original chunks unchanged and a final `PRIV` chunk containing `SRP5` and one
  full SM5.0 DXBC. The pair costs 16 extra bytes beyond the two programs and
  the one prefix. No file in this change uses the format yet.
  At 0x3DCA83 the file view is still at ESP+20h, with the size at ESP+24h. The engine
  has computed EAX and ECX, the program after the include records and its byte count.
  When the device (+124h) is at least feature level 11_0, the hook can select the inner
  program of the same stage. The engine then stores both values (+120h and +12Ch).
  The file's owner stays in +118h. Sharing, creation and reflection all see the same
  selected bytes. Ordinary files, lower levels and an absent device keep the whole
  original DXBC. The choice holds for that resource's lifetime. This assumes validated
  pack inputs and a fixed device. It does not retry a driver rejection after creation.
  The cook test uses real fxc vertex and pixel pairs. Separately, forced feature levels
  10_0 and 11_0 on WineD3D and on software and RTX 3060 Ti DXVK accepted the outer
  programs. All three accepted the inner ones at 11_0. D3DCompiler_43's D3DReflect
  with the game's IID (0x8B9F2C) returned the expected stages, model versions and counts.
- *The measurement* (not run): one replay of a full match in the exe without patch 419 and with
  it, `SKHID_MEMORY_PROFILE=on`, the snapshot at the match's close. Compare the live blocks of the
  three sites in `create_xs_hw_impl` (0x3C27B9, 0x3C2E29, 0x3C3499; a block is a shader) and the
  render arena's used bytes and largest free block; the patched exe's `shaders` line says how many
  requests a kept shader answered. On Windows with DirectX 11, also the snapshot's free address
  space and largest free region: the driver's share, which no reading tells.
- *Not done.* Files without their include records, and masks without the macros that change
  nothing (#4274 lists them): both rewrite tens of thousands of files of players'
  `resources.db`. What they would give: the download and the disk (573 MB of records), the file
  tables (about 123 bytes a file kept for the run, `client-patches/README.md` "The archives' file
  tables": 4.5 MiB for 36,956 files) and the records' share of each read.

## 13. Soft shadows (PCSS) for the local lights

**Possible without the executable.** Every input a contact-hardening filter needs is already
bound to the shadowed light shaders, so a replacement of the 2 x 8 shadowed blobs is enough:

- the shadow map's depth: `shadowmap_texture` is the D16 map; `Load` reads raw depth with no
  sampler (the blocker search), `SampleCmpLevelZero` with `s_shmap_local` gives bilinear PCF;
- the light's projection: `view_to_light_matrix` is P * V of a D3D perspective projection
  (`create_perspective_projection`, section 4.3), so the shader reads it back:
  `P00 = |row0.xyz|` (cot of the half angle), `Q = dot(row2.xyz, row3.xyz) / |row3.xyz|^2`,
  `Qn = Q row3.w - row2.w`, and a map depth d is at `z = Qn / (Q - d)` metres from the light; the
  receiver's own distance is the projected `w`;
- `shadow_map_size`, `shadow_z_bias`, `shadow_transparency` as before.

What is missing is **a per-light size**: a light has no such field (its config keys, 0xA0D594..,
are `shadow_map_size_index`, `is_cast_shadow_*`, `range`, `attenuation`, `spot_*`, the two
influence factors, `use_with_lpv`, `static_shadows`, `min_screen_factor_for_shadow_casting`,
`is_light_animated`, `color_curve`, `light_animation_length`). The prototype uses one radius for
every light (`PCSS_LIGHT_RADIUS`, a compile-time constant). A per-light size needs a small exe
patch: register a constant host `light_source_radius` in the `stage_lights` constructor (as the
others, 0x18F562..), fill it in `render_shadowed_light` / `render_light` from a new light config
key read beside the others (0x34F99C..0x34FB38). The two influence factors are uploaded but read by
no shader; they are not a size and stay unused. PROVEN (the inputs), design (the patch).

**The filter** (`srp-026g/shaders/sm_4_0/pcss.h`), per shadowed pixel:

```
1. blocker search   N_b point loads on a disc of radius
                    search = clamp(2 R P00 / z_r, 1.5 texels, 24 texels)
                    (the penumbra of a blocker at a fifth of the receiver's distance)
                    keep depths < the tap's biased receiver depth; none -> lit (no filter taps)
2. penumbra         z_b = Qn / (Q - mean blocker depth)
                    w   = R (z_r - z_b) / z_b * P00 / (2 z_r)    in uv, clamped 1 .. 24 texels
normal offset       1.5 shadow-map texels at the receiver, along the G-buffer normal (the stock
                    24 / shadow_map_size metres towards the light moved a wall's receiver in
                    front of a shelf on it at a grazing light)
3. filter           N_f bilinear compare taps on a disc of radius w
                    s = saturate(mean + shadow_transparency)
receiver-plane bias, per tap: depth minus (|tap| * radius + 1.5 texels) * Qn/z_r^2 *
                    tan(angle(N, L)) / (P00/(2 z_r)), tan clamped to 2 (N: the G-buffer normal).
                    A tap near the centre gets a small bias, one at the rim the full one; the
                    clamp keeps a blocker a few cm from its receiver (a shelf on a wall) in front
                    of the compared depth. (A clamp at 10 and the full radius for every tap lost
                    those shadows: section 11.)
disc: Vogel (golden angle); at r_shadow_quality 2 and 3 rotated per pixel by interleaved-gradient
      noise (fixed in screen space: a fine dither, no flicker), at 1 fixed (8 rotated taps read
      as grain; the screen-fixed pattern is only smoothed when the player picks TAA)
```

`R` is the light's radius, `z_r` the receiver's distance from the light. The stock depth test
(`0 <= d <= 1`) is kept; the normal offset is PCSS's own (above), not the stock one (section 4.4).

**Cost by `r_shadow_quality`** (the permutation's A digit), shadow-map reads per pixel of a
shadowed light (a point light: per pixel of each face; each read is one instruction, a compare read
fetches 2x2 texels):

```
quality   stock          PCSS                         PCSS, no blocker found
   0      4 compare      4 compare (stock, unchanged)  4
   1      4 compare      16 loads + 8 compare = 24     16
   2      16 compare     16 loads + 16 compare = 32    16
   3      16 compare     16 loads + 32 compare = 48    16
ALU slots (point, SSDO on): stock 146 / 181; PCSS 382 (q1), 595 (q2), 739 (q3)
```

**Tested** in the Basement, section 11: contact hardening on the floor and the characters; the
bench's shadow kept whole; the far corner of the shelf's shadow on the wall still lighter than
stock (8 % of that wall's blocks at 6 cm, 14 % at 15 cm). What is left there is the per-tap
receiver-plane bias over a wide penumbra at a grazing light: the clean fix is a slope-scaled depth
bias in the shadow map itself (the caster draws' rasterizer state, an exe change), so that the
shader needs no receiver bias; an exact per-tap receiver plane from screen derivatives is the
shader-only one, and ps_4_0's coarse derivatives made that blocky (section 11).

**Limits.**
- Point-light faces are rendered with exactly 90 degrees and no guard band, so a kernel that
  crosses a face edge reads the clamped edge of its own face: a wide penumbra next to a cube
  seam can show a seam. Contact shadows (small kernels) are unaffected. A fix is an exe change
  (a slightly wider face frustum).
- D16 depth with near 0.025 m: at 3 m one depth step is about 5.5 mm, fine for the blocker mean.
- A 256 map (most lobby lights) has 2 cm texels at 2.5 m; a 24-texel cap is about 0.5 m of
  penumbra there, and the cap scales with the map: an author still picks the map size for the
  sharpest contact detail they want.

## 14. What changed since 0.10b

```
                    0.10b (source)                       0.26g (code and blobs)
stages              stage_sun, pre_lighting,             none of these; the sun is lit in the
                    resolve_lighting, translucency,      composition shader, SSAO/SSDO and
                    clouds, LPV stages                   ambient have their own stages, LPV slot
                                                         null
light BRDF          Beckmann, Schlick Fresnel            GGX with remapped roughness, Smith-
                                                         Schlick visibility, Lambert * (1 - F)
light targets       one packed sqrt(x/8) per channel     linear diffuse + specular (R11G11B10F),
                                                         colour linearized on the CPU
local light SSDO    -                                    diffuse * SSDO term (r_ssdo, AO quality 3)
shadow filter       16-tap Poisson, 1 texel              4 taps (quality 0, 1) or the same 16
                                                         taps (2, 3), 1 texel; normal offset
                                                         normalize(0.75 N + L) * 24 / size
shadow maps         D16 1024 / 512 / 256, only with      D16 1024 / 512 / 256 / 128 / 64, always
                    local light shadows on               created
probes              sorted in the ambient stage,         sorted by stage_visibility, same
                    radius, lerp                         predicate and lerp
skylight            six-direction sky colour             a flat value, normally off
emission            -                                    technique 6, ONE/ONE onto generic0
```

PROVEN for the 0.26g column (sections 1, 4, 5, 6); the 0.10b column is the source.

## 15. Not read

- The depth-stencil format and the G-buffer's stencil write value.
- The writer of the skylight switch (stage+E4h); particle lighting; rain internals.
- The AA, motion-blur, depth-of-field and lens branches of the post-process, branch by branch.
- Foliage and vegetation materials; terrain permutations other than the basic one; most of the 886
  G-buffer variants (detail-normal layers, UV scrolling, other discard rules).
- `stage_shadow_mask` beyond its output target; the step of the sun cascades' scroll that loses a
  caster after a jump (section 4.5).

### Original 0.21 local-light compatibility (candidate, 2026-11-17)

The original point/spot pixel programs differ from native in diffuse and
specular arithmetic and shadow sampling. Scaling a local light's intensity
cannot reproduce those direction- and material-dependent differences.
Resource-porter `weather_fog_021/local_lights.rs` adapts the original retail
program to each of the 32 native permutations; `local_lights.tsv` pins both
inputs. Original quality selectors 0/3 map to native SSDO disabled/enabled
permutations, and shadow quality 0–3 and shadowed/unshadowed remain paired.
The original programs do not sample the native SSDO texture.

The only arithmetic-boundary adaptation is screen UV: original
`v1.xy / v1.w` becomes native `SV_Position.xy * screen_res.zw`. The complete
original remainder survives instruction-for-instruction, including shadows.
Reflection maps constant buffers/samplers/textures by name and verifies each
used constant's byte offset and size. In unshadowed variants the positional
constant buffer moves b1→b2; native SSDO+shadow variants move the original
shadow comparison sampler s3→s4. Native declarations and bindings remain;
the static buffer grows from 15 to 19 registers to read the marker.

The exact day-map markers select these programs; all unmarked scenes execute
the complete native body. An independent disassembly check passed all 32
original programs for all three markers. The broader fallback check passed
all 88 shaders in the pack. In-game visual acceptance is still pending.

### Original particle-light intensity (2026-11-17; candidate)

Native `scene::particle_engine::update_light` (0x14F260) multiplies its
authored intensity argument (entry ESP+96) by 3.0 at 0x14F30A before storing
`light_props+44h`. `fill_light` passes that field unchanged to
`set_color_and_intensity`, which stores `light+210h`. Original 0xF2CE0
copies the same argument unchanged at 0xF2D6D; original `fill_light`
0x12FCCF stores it at `light+210h` at 0x130039. The constant at native
0xA2D73C is exactly 3.0. This is an engine-wide particle-light conversion
difference, not evidence for a per-torch artistic intensity adjustment.
The original-program candidate shows Fort's torch and Mamayev's dugout fire
too bright. The hook at 0x14F305 skips that multiplication only when the
particle engine's actual scene (+8, verified by `get_scene` 0x14F080) equals
the active game world's render scene (game+18h+4). Native
`object_ambient_light::insert` passes scene+4 at 0x290ABE;
`scene_renderer::update_ambient_light` copies the resource pointer at
0x23AB4/0x23AC3, and `engine::world::update_ambient_light` dereferences it
at 0x118C3D/0x118C3E. No resource-base adjustment is involved.

The engine-world global at 0x1F1D310 and its game at +2D0 are the existing
native `message_processor` path (0x18359/0x1835F). Both must exist, the
actual render-scene pointers must match and be non-null, and the game
project must be one of the five exact day-map aliases. The hook has no
cached flags or scene ownership. Every other scene executes the original
MULSS instruction. The focused check passed 264 ambient and 1,152 particle
cases, including actual-scene mismatches, map transitions, missing owners,
teardown, preserved registers/frame and the native gain. In the flagged
Fort torch view, mean brightness fell from 44.0 to 30.0 (original 28.8),
and the lower-frame RGB MAE from 18.21 to 3.95. Mamayev's dugout fell from
39.0 to 32.0 (original 30.6), full-frame MAE 12.66 to 5.24. Both lost their
serious colour flags; geometry and authored curves remain unchanged.
Mamayev's sun control stayed at brightness 105.5 versus original 106.5.
The broader five-map review remains incomplete.

## Experiment for #4415. Mark only paired glass rows

Section 9.3 describes the original write and resolve. Both resolves use
alpha < 1 on the row below to decide that this is a pair. The original
write passes through even 254/255 alpha on a surface that kept **both**
rows. In that case the resolve replaces this row almost entirely with
its neighbour. Alpha 255/255 on the same surface keeps this row.

In patch 426 clear RT 13 to (0,0,0,1) at 0x177C24, after any depth
prepass, while the reference for the upcoming bind is live. This
covers sky and pixels missed by geometry. In `olta-coverage@1`, write
the sampled alpha only for 0.025 < a < 0.975 and one everywhere else.
Use the exact shader comparison that drives the even-row discard. The
effect, both resolves, the discard itself and the later decals are
unchanged. A decal that writes alpha after the G-buffer can still
change the result. Check overlaps as well as clean glass in game.

Offscreen D3D11 on WineD3D plus llvmpipe and DXVK plus llvmpipe or
an RTX 3060 Ti accepted all 138 distinct programs. On each backend
22 static glass programs drew 135,168 pixels. RGB, normals, surface
parameters and surviving fragments agreed. There were 306 false
markers on each software path and 297 on the card, zero after the
change. All 30 fallback draws preserved RGB and wrote opaque alpha.

A deliberately high contrast test used the stock window DDS on a
512×512 quad over alternating white and black rows. At UV scale 0.7425
the new write set 117,965 previously fractional or zero samples to one
on the card. The two resolves could change by 254/255. This is a visible
change to the near-opaque parts of glass. Test the low end too, especially
materials without alpha testing. At 1080p the card took 148 → 120 µs
for a full-screen window draw and the high resolve including the new
clear. With opaque input the same pair took 88 µs either way. These
are medians from 21 alternating GPU timestamp pairs on synthetic draws.

## Hardware sRGB albedo trial (patch 427)

This changes the stock paths in 3.2, 9.1, 9.3 and 10.1. The pack and executable
have to agree. Swapping just one would exchange albedo and normals.

* Allocate RT 13 at 0x1632EB as format 27, R8G8B8A8_TYPELESS. The entry at
  0x162952 + 27 now selects four bytes. The texture has two render target
  views, both made at 0x3D2464 (`srgb_albedo_026g.asm`): sRGB (29) at the
  target's +14h, as every target's view, and UNORM (28), the texels as they
  are stored, at +10h, which `destroy` (0x3D25C0) releases. The gamma flag
  given at 0x3D255E makes its SRV format 29 (0x3D0A80). The RGB channels use
  standard sRGB, including the linear segment near black. Alpha carries OLTA
  as before.
* **What blends into the albedo blends the stored texels.** Through an sRGB
  view the card takes the curve off the target before it blends and puts it
  back after, so a sheet that multiplies by f leaves f of the light, where
  the game leaves D(c f) / D(c) of it (c the stored value, D the curve's
  decode): half against about a fifth at f = 0.5. The first form of this
  patch did that: the stains on walls were pale (Chemical Plant v0.11, the
  streaks' contrast 0.28 for 0.40). `render_forward_models` (0x1771CF) and
  the decals' stage (0x178B2B) now bind the UNORM view, and the decals keep
  the game's programs, which put the curve on themselves, and its order of
  targets. Both write what they wrote before this patch, whatever the
  material. The glass layer's run calls the same two (patch 447).
  Measured on Chemical Plant v0.11 (2560x1440, the factory front over the
  rails), the live game's files with this patch and its pack alone, revision
  115 = 100: light 111, contrast 85, streaks 0.293 before; 100, 100 and
  0.403 with the two views, as revision 115's own. With the front's walls
  one colour c and the sheets' factors made D(c f) / D(c), the first form
  gave 1.01 of revision 115's light at the median and its contrast to within
  0.003, so nothing but the mixing had changed.
* Bind albedo, normal and surface parameters in that order at the
  geometry's 0x177C4E. The targets still have ids 13, 10 and 15.
  The GL backend of WineD3D based its encoding choice on the first RTV
  in an offscreen test. With an R16G16_FLOAT first, linear 0.25 in an
  sRGB second target stored 64. With the sRGB view first it stored 137,
  matching DXVK. The normal copy, the optional separate clear at 0x177850
  and the normal-only wet passes keep their order.
* A second kind of decal uses one target. The material cook writes
  `forward/draw_to_gbuffer/value` at +0Ah (0x136D08). The visibility
  stage filters scene view +104C4h by this byte (0x1B748D, 0x1B74A3).
  0x1771A0 binds RT 13 alone in slot zero for their forward technique 0.
* RT 32, `$user$accum_ambient_lights`, is a full-size RGBA8_UNORM target
  (0x1635E1..0x163602) cleared for the next ambient pass at 0x180820.
  After lighting it is the raw post colour. The TAA input, the two-sample
  history source, the full-size weather motion blur, channel desaturation
  and final aberration use it. The eight-place history still copies the
  resolve from present. No new full-size texture. Patch 426 clears RT 13
  to opaque black at 0x177C24 so pixels missed by geometry cannot keep the last
  frame's glass alpha after moving post-processing off RT 13.

The installed paths run in `tools/check srgb-views` including the D3D
descriptor calls with stand-ins, the same scene moving in and out of a
weather profile and both decal paths. `tools/check olta-clear` exercises
missing and replaced views under this new order. The pack check rebuilds
9,375 files from the exact layers named in the builder. Both are separate
from the following offscreen measurements.

* On WineD3D with llvmpipe and on DXVK with llvmpipe and an RTX 3060 Ti,
  terrain over stock masks and DDS layers (2,621,440 pixels per backend)
  differed by at most one RGB code. Normal, parameters and alpha agreed
  exactly.
* All 226 composition and skin readers sampled an eight-row colour ramp
  spanning every byte value. All outputs were finite. The largest linear
  difference was 0.01225 or less, in the 0.11 weather composition.
* All 1,920 distinct programs passed CreatePixelShader on all three
  backends. On the RTX, 9 of 215,040 pixels in 560 static material
  draws differed by one alpha code. Changing the colour format can
  change alpha rounding too. The 498 glass and 30 no-material keys
  were rebuilt over #4415. In a repeat of all 22 distinct static glass
  draws the same nine differed by one. No pixel changed pair status.
  On two 512×512 glass textures at three scales with both OLTA resolves,
  the maximum difference was one code, down from 254 before #4415.
  Both software paths agreed exactly on the glass resolves.
* At 1280×720 on the card, draw one full-screen material (solid or six
  input textures), then combine its three targets with synthetic lighting,
  clearing albedo on both sides as in #4415. The six high-quality
  pairs ran 2.2–4.4% faster. The other six ranged from 1.2% faster to
  1.8% slower. Each uses 21 alternating GPU timestamp pairs. This measures
  those draws only. Check dark materials, wet ground, glass edges, both
  history paths and final effects in game before choosing.
## HDR output

Patch 428 is an opt-in display transform. The scene keeps its existing exposure, tone
mapping, antialiasing and final resolve. The transform expands already bright display
codes. It cannot recover radiance lost to earlier clamping or introduce wider-gamut
source colours. The interface still blends in its usual display-encoded space.

At `initialize_swap_chain` (0x3CF6DB), patch 275 asks for HDR first only when the launch
choice is 100, 200 or 300. For fullscreen, the monitor is the one the game selected.
In a window, GetContainingOutput supplies it. Require an attached desktop in HDR10 with
a finite peak of 100 to 10000 cd/m² from
[IDXGIOutput6](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_6/ns-dxgi1_6-dxgi_output_desc1).
A speculative two-buffer windowed FLIP_DISCARD chain uses R16G16B16A16_FLOAT.
It must advertise and accept [scRGB presentation](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_4/nf-dxgi1_4-idxgiswapchain3-setcolorspace1).
Only publish it after recording both draws with the system D3DCompiler_47. On a
failure, release the candidate and let the existing window, exclusive or borderless
path make its own chain from the untouched description.

The two command lists in `vostok/hdr/draw.rs` each copy buffer 0 into the same scratch
texture and draw a triangle back into the buffer. D3D11
[restores the immediate context](https://learn.microsoft.com/en-us/windows/win32/api/d3d11/nf-d3d11-id3d11devicecontext-executecommandlist)
after each list. No render-target, viewport or material cache adjustment is needed.
The game rebinds the target after a flip as in patch 275. At 1920×1080 the two FP16
buffers and one scratch together account for about 47.5 MiB before driver overhead.

The available highlight range depends on both the display and the requested paper
white (#4462). When paper white reaches the peak, skip the scene pass and cap white
at the peak. Otherwise, set `gain` to the smaller of one and `peak / paper - 1`.
Round it to a whole number of FP16 steps between one and two, at least one step
(1/1024). An encoded white can now reach the requested brightness even on a panel
with little headroom. The full curve is unchanged when the peak is at least twice
paper white.

1. `render.flash_ui` (0x13CED0) before F12 and capture. For peak encoded component
   `m` in [0,1], lift it to `m + gain × max(4m - 3, 0)²` by scaling RGB together.
   Preserve alpha. Only the upper quarter is affected. Movies then draw into that
   same buffer.
2. `render_output.present` (0x3CF8FF) after F11. Divide RGB by the brightest component
   if above one, decode sRGB, then scale white linearly from paper to panel peak as
   this component goes from one to `1 + gain`. An opaque white movie pixel stays at
   paper white. [One scRGB unit is 80 cd/m²](https://learn.microsoft.com/en-us/windows/win32/direct3darticles/high-dynamic-range).
   On an SDR monitor the next refresh disables expansion and sets both levels to 1.
   Refresh at first present, every 120 presents, and on buffer changes.

Upload the constant buffer once before the first active list. The frame keeps that
gain through the UI draw, SDR capture and final output, even across a monitor
change. The inverse for an expanded peak `v` above 0.75 uses
`0.75 + 2(v - 0.75) / (1 + sqrt(1 + 64 × gain × (v - 0.75)))` to avoid cancellation.
A capture after UI composition cannot separate movies from scene colour, so the
same inverse also applies to the UI in an F11 screenshot.

Drop both lists and the constant buffer at 0x3CFC3C before ResizeBuffers. Rebuild at
0x3CFF0C before the game's first GetBuffer. On failure request an 8-bit SDR resize
while the game still has no views. The destructor at 0x3CF650 releases the current
generation. Screenshots remain [SDR PNGs](screenshots.md).

`tools/check hdr-output` compiles the three HLSL entries and draws grey ramps on
a software D3D11 device. It checks all 256 codes, scene peak and UI white at six
brightness settings. It also exercises the installed code with stub DXGI, D3D11
and Win32 calls. A separate 32-bit D3D11 test on DXVK
checked actual shader compilation, state restoration, repeated Present, resize and
readback. Xvfb's Vulkan surface was SDR even with a simulated HDR desktop. Verify a
real monitor, OS HDR toggle, focus and monitor changes, translucent UI and capture
in both renderers before considering this for players.
## Unlit particle order (patch 429, #4326)

`stage_visibility::filter_and_sort_particles` at 0x1B6F60 hands its
eight-byte entries to 0x1B9000 and 0x1B90D0. The latter's insertion
pass (0x1B95D0) places the larger squared distances first. The list
passed on to the particle stage contains the pointers in that order.
`stage_particles::execute` keeps the order while making 12-byte entries,
then walks them **backwards** from 0x14C547. It appends each unlit
emitter to one of two temporary vectors split by the nearest lit emitter.
0x14BFD0 visits either vector from its beginning. That lets an additive
flash behind a cloud contribute at full strength.

The hook at 0x14C58C reverses each temporary vector in place. It keeps
the split, the order of the three resolve techniques, and the original
list for distortion. No new draws. The work is linear in unlit emitter
count, at most 512 entry swaps. The scope is a whole emitter. Intersecting
cards, the single lit composite (#4327), and distance ties still have
limits. Both particle stages use the same code.

`tools/check particle-order` exercises both sorts, the original split,
three draw loops and lit composite order in the original and patched exe
in Unicorn. All lit/unlit patterns through five entries, plus five
1,024-entry patterns, on both stages. The test records the emitter visit
and returns zero primitives before drawing. Try muzzle flashes behind two
smokes, reversed camera direction, different smoke colours and a foreground
flash in a game before picking this change.
## Particle visibility at a corner (patch 431, #4332)

A stale hi-Z result can hide a whole emitter. In
`stage_visibility::get_results_and_prepare_bounds_particles` at 0x1B84C0,
ESI holds the emitter. Its previous index +184h selects a byte of the
last readback. A zero there sets AL to one. The never-queried path
produces zero. Both meet at the store to +188h at 0x1B8516.
`filter_and_sort_particles` passes the list to 0x1B8E00. That filter
calls slot +18h (`is_occluded`, 0x164500) which tests this byte when
hi-Z is enabled.

Use the same policy as the ambient and probe answers in section 5.7.
Store visible there, keep registers and flags and rejoin at 0x1B851C.
Index assignment and GPU sphere queries continue for every candidate.
The usual current-frame depth test still hides particles behind walls.
The cost is potentially more particle submission, including unrelated
effects that are wholly occluded.

`tools/check first-person-occlusion` runs the whole producer in Unicorn
on both executables through five lists including new, repeated, reversed,
missing and returning entries, and the native consumer with hi-Z on and
off. It compares indices, output bounds, stack and callee-saved registers
and checks precisely which entries survive. A real corner peek and a
busy occluded view still need checking for appearance and cost.
## Scene-lit grenade clouds in revision 116 (#4334)

`lit-smoke-1.json` changes the materials of just the two sustained
emitters of the standard and Toxic Smoke particle systems. Keep the
initial puff and flash, card counts, lifetimes, placement and opacity
curves. Both new materials begin as 0.26g's `fx/explosions/smoke_grenade`
with `particle_lighting`, `smoke1` and `smoke1_nmap`. The unmodified
material points to `fx/anomaly/chemical_nmap`. A filename search in the
stock archive, base 96 and patches 97 through 111 yielded no such
texture. Use the existing clouds' `fx/artifacts/uv_distortion_nmap`,
scale, strength and drift on both copies. Keep the donor diffuse grey,
0.514384747. Scale it by Toxic Smoke's green to ordinary grey ratios
before the compiler's power of 2.2 at 0x1DB3AF..0x1DB3FA.

These particles now join the lit target (57, half width and height,
RGBA16F, 0x1637BB..0x1637D6). The scene light changes their contrast
against bright backgrounds. They also take that path's own fog, soft
depth fade, resolution and ordering around unlit effects. Edits to
the current unlit materials (#4328, #4330, #4331) cease to affect
the sustained clouds.

Offscreen D3D11 test with the installed normal, distortion and smoke
textures, synthetic cards, lights and probes, before the final resolve.
41 distinct pixel programs in 128 sprite keys including zero to three
lights. Scaling illumination fourfold scaled linear RGB fourfold.
The tint ratios matched within 3.5e-7 absolute output error and alpha
was identical between light/tint cases across 173,184 trial pixels per
backend on WineD3D, software DXVK and a 3060 Ti.

GPU timestamps on the 3060 Ti, one 1280×720 card, medians of 21 batches.
The forward shader took 40–47 µs. The half-size card took 12 µs with a
supplied vertex light or 44–46 µs with one to three lights at high
quality. Charging the full-screen mask, copy and depth-aware resolve
to this one card took the lit totals to 73 and 86–93 µs respectively.
These isolated shader timings exclude particle generation, vertex
lighting and blending. They charge all three resolve draws across the
screen without stencil rejection. The game shares a resolve with other
lit effects. Compare a doorway, bright sky, lit room, rim and last few
seconds of green and grey smoke before deciding.

### Grenades in shadow and in front of anomaly smoke

On Vostok Radar Station (v0.11, evening), the lit cloud in revision 116
turned almost black in shadow and showed sharp silhouettes of branches
and railings. The lit pass also combines the grenade with the transformer
field's smoke. The field uses the v0.21 `level_3_anomaly_1` systems
`smoke`, `smoke_dark` and `smoke_trail`, all with `particle_lighting`.

`grenade-smoke-order-1.json` returns the two sustained emitters of each
grenade to `smoke_grenade_no_light` and its green `_toxic` variant. Their
`forward_default` shader takes colour from the texture and tint, without
the sun shadow map. A grenade nearer than the nearest lit emitter draws
after the lit composite. For forward effects such as `fx/artifacts/smoke_anomaly`,
patch 429 keeps the emitters in back-to-front order. Sorting still works
per emitter. A closer lit effect such as muzzle smoke can move the lit
composite in front of the grenade.

Applied to the mounted 116 files, the edit restores the decoded 115
particle systems exactly. Only the two grenade systems reference these
materials among 457 mounted particle files. `smoke_card::arrange` accepts
both material pairs, so the five centre and fifty outer cards retain the
repeatable layout and the wall checks. The flash, initial puff and
opacity curves are untouched.

Keep `use_soft_edges` on. In `forward_base.ps` it controls both the fade
close to the eye and the intersection with scene depth. The vertex shader
`vertex_base_z_shifted.vs` pulls geometry past 50 m forward by 0.0002 in
clip depth. Disabling the intersection test can therefore show a card
just behind a distant wall. Instead, the two materials use a copy of
the forward shader from `glass-layer@2`. The [smoke-near builder](../../shaders/README.md#grenade-smoke-close-to-the-camera)
changes the camera fade from `(1 - exp(-z))³` to `(1 - exp(-4z))³`, with
`z` the fragment's view depth in metres. The same fade now acts over a
quarter of the distance and the cloud gives more cover near the eye.

### Reproducible grenade smoke (#4329)

Patch 432 fixes the layout at birth. A cloud has five central cards in a
1 m sphere and fifty more in an 8 m cylinder. Keep all four emitters
(including the flash and puff), the original counts, colours and fade
times, the skill's hold and the grenade transform. The hook at 0x35ECD6
selects a single fixed burst on a world-space emitter by exact material,
count, zero count variance and particle lifetime. The only matches for
the two material names among the 449 mounted particle paths checked at
revision 111 were the normal and Toxic Smoke grenades.

`append_particles` (0x35EBC0) seeds a particle from the clock and its
address. The source's domain also uses 0xAA48F8. Curve input Random
(0x35DD77) uses another generator at 0xA83DBC. Leave the initializers
running. Once they finish, use the batch slot at ESP+78h for a repeatable
local position, size, angle, spin rate and per-particle seed. Update the
start and working copies together. The game then transforms the position,
links the particle and on each tick starts with the stored size and rate
(0x35F169). No shared seed writes, cross-thread records or new draw calls.

A golden-angle spiral distributes the cards. The core is taller, and
size, height and turn each cycle through bins of the original ranges.
The 17-step order spreads partial bursts across the cloud. The arrangement
repeats from grenade to grenade. Different particle budgets, birth times,
weather, viewing angles and integration steps can still change the result.
A fixed layout also repeats its weak angles.

`tools/check smoke-pattern` runs the original and installed native loops
including their domain, size, rotation and rate actions on synthetic
emitter records. It compares all 17Ch bytes per card across three initial
states, both final generator states against stock, and partially filled
pools. It exercises the material path loader, world transform and list
insertion. The pool allocator, clock, list locks and action event queries
are stand-ins. Other particles including near matches must stay byte exact.

For a separate visibility estimate, take the actual 55 starting records
from that check and turn each card by its rate. Sample every degree of
yaw at 17 ages from 2.2 to 15.48 seconds at 0.83 s intervals. Multiply
the transmittances from bilinear smoke1 DDS alpha and soft depth, eye at
20 m, full vertex opacity, without fog, UV distortion or mip selection.
Across these 6,120 rays per target, the share passing over 10% was 0% at
6 m off centre and 1.1% at 7 m (level, height 1.6 m), 0% straight down
onto the centre at that height and 22.7% at 30 degrees down onto the far
edge. At height 0.5 m and offset 7 m, 50.9% still passed that threshold.
Check simultaneous views, sparse particle budgets and the cost of the
extra hook on busy scenes in play. This trial owns the layout and assumes
the two original materials. Reconcile any domain or lit-material trial
before taking both.
### When a weapon uncovers the world (#4345)

The previous frame's depth includes hands and weapons. Their viewport ends
at 0.12 (also seen at the foreground draws in a first-person replay).
The near value in `static_globals` is the world's near plane *n*. At device
depth *d*, `copy_depth_rt` reconstructs *nf / (f − d(f − n))* with far plane
*f*. The whole foreground is therefore at most *n / 0.88*. Allowing for the
round to half in the pyramid gives 1.137 *n* as an upper bound.

In `hiz-travel@5` a hidden sphere gets 255 (visible) if even the **farthest**
depth returned for its rectangle lies in that positive range. This reuses the
existing `depth_range` read. It keeps the old travel calculation on mixed
coverage. Using the nearest value would also forgive a whole wall on the
strength of a single foreground sample. The foreground can move with no
camera translation at all. In that case even Accurate accepts a hidden answer
of 254, and Fast accepts it after any step. Both modes consume 255 as visible.

The GPU query and its input can be compared on the same frame. The fill at
0x1E8270 writes a float4 sphere and float2 result-cell coordinate per 24-byte
vertex. The call at 0x1D7DCC draws a point per sphere (0x1E8340, Draw at
0x1E83FC). For an offline 6v6 bot replay, cycle first-person views on a
six-second interval at Ultra, 1920 × 1080. Repeat that draw with the same
bound data to private targets for the original answer, depth extrema,
sphere and eye, then compare to the game's R8 result per cell. Exclude setup
passes before a valid near plane. All four runs used *n* = 0.05 m.

|Run|Cells|Hidden by @3|Nearest qualifies|Farthest qualifies|Wrong game bytes for selected version|
|---|---:|---:|---:|---:|---:|
|Accurate @3|7,858,639|4,424,734|1,231,815|81,456|0|
|Fast @3|4,109,541|2,269,012|678,857|60,230|0|
|Accurate @5|5,362,834|2,970,319|736,397|54,028|0|
|Fast @5|7,737,771|4,358,654|1,227,541|81,708|0|

Counts include repeated bounds and non-model cells. Each comparison is
within a draw. Different playback speeds give different totals. In the first
run, 78,579 of the 81,456 had a nearest projected depth at least 2 m. Five
cases matched a unique earlier sphere exactly two query passes apart, with
eye translation under 1 mm, changing from hidden entirely by near depth to
visible with no near sample. This establishes the possibility of stale
rejection. It does not show a missing pixel in a particular reload.

A surface within the world's first 6.85 mm past a 5 cm near plane can also
be counted. Mixed weapon and world footprints retain the original risk.
The extra visibility costs draws in some views. Check fast aim changes,
reloads and weapon swaps in front of small geometry before choosing this
tradeoff. The change is independent of the shared-corner experiment #4355,
which edits the same shader and pack.
## Deferred light energy (#4276, patch 434)

After the stage registers its hosts at 0x19015D, bind a separate float4
`srp_light_energy`. It occupies bytes 0–15 of `$Globals` in the 49 deferred programs.
The existing setters for light_color, light_intensity and light_range run as before.
The replacement programs have no binding for the first two. No other program has a
binding for the new host. Nothing changes in the positional light buffer.

The draw reads RGB at light+204h and intensity at +210h. Both are still live when the
stage sets the range at stage+134h. Supply the new value immediately after that setter,
before any temporary is reused. The bound range can differ from the light's authored one.

| Draw | Where the range was read | Hook after the write |
|---|---|---|
| render_light, types 0, 2, 3 and 5 | ESP+24h | 0x194EA8, 0x195288, 0x195404, 0x195534 |
| type 1, spot | ESP+1Ch after x87 division | 0x1950BC |
| type 6, plane | ESP+28h after x87 division | 0x195726 |
| render_shadowed_light, two face paths | ESP+30h after the clamp | 0x194037, 0x194239 |
| point faces, inlined setter | light+260h directly | 0x1946CB |

The `forward-effects` test runs all nine sites with real set_ps_constant and set_memory,
checking the binding stamp, slot, byte count, adjacent row and registers before registration,
when active, when stale or absent and after re-registration. The pack's arithmetic can
change rounding through the reciprocal. It also adds a CPU call per draw. Use an area
with several active lights to judge the trade.

### Stop the smoke centres at the level (#4336, patch 432)

Compute the 55 candidate centres once per play. At 0x248908 in
`grenade::explode`, the renderer has built a translation from the grenade's
float3 at +200h (0x2488E4..0x2488EA). This is the origin of the rays. The
centre used for simulation is a different field at +1C0h. The existing
smoke code selects the ordinary or Toxic Smoke system before queuing play.

Only the game thread queries the level. It uses the thrower's physics world
and the static movement test of Return to Sender (0x75E20, group 0x24,
mask 2). A clear ray leaves the original centre bit exact. By default a
hit stops the centre 8 cm before contact, at most back to the blast.

On uneven ground, a lip next to the grenade used to pull the outer ring
into the ground. For the 50 body cards, if the first hit is within 50 cm
of the blast height, try rising 50 cm straight up and tracing to the same
destination. Check the vertical path once per cloud, including 8 cm of
clearance. If blocked, keep the direct stop. If the second leg is clear,
use the original centre. A wall beyond the lip stops the raised path
8 cm short as usual. Use that stop only if it gets past the original
contact horizontally. This keeps the original stop at a tall wall.
The five core cards always follow their direct rays. The game makes 55
queries in the open and at most 106 on obstructed ground, all at detonation.
The rise describes the route to a card at birth. It adds no animation time
and leaves damage, duration, the bot model and the saved world unchanged.

The particle thread sees an array of 55 fractions and a bit mask identifying
raised stops, keyed by the playing system. A fraction rounds toward the
start of its final leg with less than 0.13 mm between steps on the longest
ray. EBX at 0x35ECD6 is the emitter instance. Its +1D0h is the
system that the tick reads at 0x35EECE. The lock protects only the table.
No physics call, allocation or engine pointer dereference takes place in it.
A new play replaces any old layout for the system. No world, a clear layout
or destruction clears it. At most 32 obstructed systems have entries. If
that fills, a displaced cloud uses its normal pattern for remaining cards.

`tools/check smoke-pattern` passes two different origins to the executable
and supplies a wall 45 cm along X and a ceiling 1.25 m along Y. For each
material 50 of 55 centres move. The five clear cards and an unrelated system
stay exact. A second case puts 20 cm high lips at X = ±35 cm. All 16
intercepted body rays recover their original centres in the open. With a
wall 3 m away the check also verifies the raised stops at the wall. The
same check covers replaying an instance, losing physics, destruction, both
random streams and the rest of each particle record.

Only the initial centres are constrained. A wide billboard can still extend
through a wall. Movement collision can differ from visible geometry, and
a blast inside a wall can start on the wrong side of its surface. Test
doorways, floor edges and several simultaneous grenades in play. A separate
late-join implementation that starts an already standing cloud should build
its layout from the same translation before queuing it.
### Local shadow offsets (patch 435, #4276)

`stage_lights` registers `shadow_map_size` at +180h (0x18F611). The width at +220h is
a float. `render_shadowed_light` computes 1024 shifted right by the resolution index,
converts that to float at 0x1937EF..0x193808 and stores it at 0x193EFB..0x193F01.

The new host `srp_shadow_steps` is registered after construction at 0x19015D. Five
hooks run at the load of the old host, once a pass is bound. The original setter
still runs, including the inlined version. Only a current 16-byte pixel binding of
the new host receives (+1, −1, 12, 24) divided by the width. The pack removes the
old width binding for these programs. Unshadowed programs use neither binding.

| Stage | Passes | Load of the original host |
|---|---|---|
| EBP in render_light | Spot and plane | 0x194FF1, 0x195674 |
| EBX in render_shadowed_light | Box and volume | 0x193F9F, 0x1941A1 |
| EBX in render_shadowed_light | Point face | 0x1944D8 |

The earlier map profiles use a 12 texel normal offset for spots. The native spot
and all point programs use 24. Box and plane programs use only the kernel steps.
The extra CPU work is per pass. Check both small lights and those covering most
of the screen before deciding whether to keep it.
