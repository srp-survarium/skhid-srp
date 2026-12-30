# The frame of the new renderer

First round, 2026-12-23: reading, counting and design. 2026-12-24: steps 1 and 2 of section 10 are built, 10.1 says how. Topic of `renderer/AGENTS.md` layer `frame`.

How to read it:

- **RN** is `docs/notes/renderer-026g.md`, **BA** `docs/notes/baked-ao.md`, **GO** `docs/notes/graphics-options.md` (all on the branch
  of the baked occlusion). **RA** is `docs/notes/render-architecture.md` (branch of the architecture review). **MD** is RN 10.1 on the
  branch of patches 450 and 451. [scene.md](scene.md), [cut.md](cut.md) and [proof.md](proof.md) are the notes beside this one; map sizes and names of
  types are scene.md's, commands cut.md's, stages proof.md's.
- A number without a source is a count from the game's data (stock and all local patches). Maps, each `day_4`: Vector `level_07`, London 0.32
  `v032a_level_09`, the Radar Station `level_03`, Rudnya 0.69 `v069d_level_01`. "68 weathers" are the `_4` variants of the levels and the five lobby scenes.
- wgpu is 31.0.1 (2026-12-04), WebGPU the W3C text as of 2026-12-23.
- A cost is a measurement with its source, or it says "not measured". The limits in 3.4 are proposals, set before any result.

## In short

1. **Deferred for what is solid, the same light functions forward for what is see-through.** Lamps, probes and ambient lights are found by
   place in the world (cells of 4 or 8 m made at loading), not by place on the screen.
2. **A thin pass comes first**, one sample a screen pixel, never jittered: depth, which surface it is, where it was a frame ago. Culling,
   anti-aliasing, render scale, motion blur and all see-through things read it.
3. **What is drawn is decided from this frame's own depth**, so a thing that comes into view is drawn in that frame.
4. **Shadows of still things are drawn once** and lie fixed in the world: the sun's in tiles, the lamps' at loading.
5. **22 passes and the interface, 13 of them always there.** 197 MiB of targets at 2560x1440 without anti-aliasing in time, 295 with it. Today's
   table is 371 MiB (RA, line 249).
6. The least proven part is anti-aliasing in time together with render scale. It is written late, and nothing else waits for it.

## 1. Today's frame

`renderer::execute_stages` (0x13BCA0) runs 27 slots; the constructor 0x139B40 fills 23 (RN 1). HDR targets are R11G11B10 (RN 1.1). "Full" is the
scene's size. E, B, P, H are RA's kinds of input: exact, baked, guessed from the picture, from history.

| Slot | Pass | Reads | Writes | Without it a player loses | New frame |
|---|---|---|---|---|---|
| before | hi-Z answers (0x1B6A10, RN 5.7) | last frames' depth (H) | hidden or not, a surface | speed; it is why things appear late at corners | `Cull`, this frame's depth |
| 0 | sun cascades (0x172E30, RN 4.5): 4 squares of 10, 30, 75, 240 m round the eye | casters; cache of still ones | 4 maps D16, 512 to 2048 by option | sun shadows | `SunStill`, `SunMoving` |
| 1 | G-buffer (0x176BD0, RN 3) | materials | normal RG16F (view space), albedo RGBA8, parameters RGBA8, view depth R16F (R32F since patch 343), D24S8 | everything | `Materials` |
| 1 | ours: surface record, R32_UINT (patch 446, BA 6.3) | triangle table | target slot 3 | baked shade | `Surface` |
| 1+ | ours: motion right after it (patch 450, MD), RGBA16F: vector, class, view depth before | poses, wind, time, now and before | target 18 | steady anti-aliasing, motion blur | `Occluders`, `Rest` |
| 2 | decals (0x1789E0, RN 9.1) | depth, copy of the normals | normal, albedo, parameters | dirt, signs, bullet marks. Placed: 2 to 270 a map | `Decals` |
| 3 | distortion offsets (0x17B4F0) | materials | RG16F, mask R8 | heat haze, anomalies | `SeeThrough`, second target |
| 4 | wetness before rain (0x17B9D0) | rain depth map | normal, parameters | wet ground; `use_rain` is on in 17 of 68 weathers | `Wet` |
| 5 | occlusion from the screen, SSAO and SSDO (0x17D880, RN 5.6), P and H | depth, normal, history | half and full R8, RGBA8 | contact shade; ours since patch 446: a resolve of the bake (B) | gone: read in `Ambient` |
| 6 | ambient (0x1826F0, RN 5): probes, ambient lights, occlusion | G-buffer, probe cubes | diffuse and specular, 2 HDR, full | most light indoors | `Ambient` |
| 7 | lamps (0x193360, RN 4.3): stencil volumes, one draw set a lamp and face | G-buffer, 5 shared shadow maps (32-bit float since patch 495) | adds to the same 2 | lamps | `Direct` |
| 9 | sun shadow on the screen (0x1A1910, RN 4.6), ours since patch 341 | cascades | RG8: lit, thinness of leaves | sun shadows | `Direct` |
| 10 | sky tables, 2 of 256x128 RGBA16F, and dome (RN 8); god rays, half size (0x1A5520) | sun, environment | HDR | sky; sun rays | `Sky`. Rays: 4.6 |
| 11 | composition and the sun (0x1A8170, RN 6.1), reflections from the screen at Lighting High (P) | all of it | HDR scene | the sun | `Direct`. Reflections: 5.4 |
| 12 | fog on surfaces | depth, sky tables | HDR scene, blended | distance, readability | `Direct` |
| 13 | forward sky, scope lenses | | HDR scene | clouds | `Sky`, `SeeThrough` |
| 13 | ours: resolve in time (patch 451, MD), H, never run | depth, motion, history | HDR scene | calm edges | `Resolve` |
| 14 | water (0x1AC870, RN 7) | copy of the scene, depth | replaces the pixel | water. 29 materials; 1, 0, 1 and 4 surfaces on the four maps of section 2 | `SeeThrough` |
| 15 | emission (G-buffer technique 6, a second draw, RN 6.2), blended models | | adds, not fogged (#4544) | lit windows, screens, stains on walls | emission in `Materials`, the rest in `SeeThrough` |
| 15 | ours: glass as a second deferred layer (patch 447), one sheet a pixel | runs the light stages again | | clean glass | `SeeThrough`, every sheet |
| 16 | forward lamps, without shadows; lit particles at reduced size, RGBA16F | | adds | light on glass and smoke | `SeeThrough` |
| 17, 18, 20 | rain, particles before and after the distortion | depth | HDR scene | fire, smoke, muzzle flash | `SeeThrough` |
| 19 | distortion applied (0x1AE3B0) | scene, offsets | scene | as slot 3 | `Distort` |
| 21 | fog volumes (0x1AEB50) | depth | HDR scene | 18 objects in 68 weathers, 1 on Rudnya | `Direct`, as fog |
| 22 | first person, see-through parts (0x1AF360) | | HDR scene | lenses, reticles | `SeeThrough`, last |
| 23 | exposure, bloom, curve, grading, vignette (0x1B2270, RN 10) | scene | RGBA8 | the look | `Meter`, `Bloom`, `Finish` |
| 23 | FXAA, SMAA, TAA; motion blur; sharpen, aberration, grain, gamma | the encoded picture | RGBA8 | calm edges; the look | `Resolve`, `Edges`, `MotionBlur`, `Present` |

Known times: one captured lobby frame, 1,150 draws, 2.25 ms at 1280x720 on an RTX 3060 Ti: G-buffer 71 draws 0.433 ms, lamps 78 draws 0.515 ms
(RN 11). The render thread took 3.4 to 5.9 ms on School and London standing still (RN 5.7). In these two measurements the processor side is the slow one.

### 1.1 What our maps never use

| Thing | Count over the 68 weathers |
|---|---|
| Light propagation volumes, slots 8 and 24 to 26 | the slots are empty in the exe (RN 1) |
| Lights of shape box, capsule, ball, flat spot | 0. Only points, spots, and suns of ported maps |
| Ambient volumes | 0 objects |
| Sky light pass | off (RN 5.1) |
| Lamp fields `lighting_model`, influence factors, `use_with_lpv` | no shipped light shader reads them (RN 4.2). `lighting_model` is 3 on all 786 lamps |
| `use_channel_blur`, `use_sun_moon_texture`, `sun_shadow_rain` | on in none |
| `use_radial_blur` | on in one lobby scene, no match map |
| Vignette | power 0 in 65 of 68, and on every match map (RA) |
| Portals and sectors (`set_portal_system`) | of the `day_4` projects only the 0.11 Radar Station's two: 247 portals, 57 sectors |

These are not written. A reader that meets one names it as an error (rule 8); the portals are read past by name, section 7 does not need them.

Used rarely, so not to be forgotten: `shadow_transparency` above 0 on 5 of 786 lamps; parallax on 1, 100, 18 and 0 surfaces of the four maps; fog volumes (above).

## 2. The numbers a design has to carry

Level of detail 0, as "Distance detail: Maximum" draws it, which is the default (GO). The first three rows and the textures are scene.md's.

| | Vector | London 0.32 | Radar St. | Rudnya 0.69 |
|---|---:|---:|---:|---:|
| Placed surfaces | 3,445 | 3,194 | 1,428 | 1,511 |
| Triangles | 2.72 M | 3.49 M | 1.83 M | 1.34 M |
| Distinct surfaces (instanced draws) | 947 | 1,181 | 611 | 783 |
| Most textures in one material | 8 | 8 | 8 | 8 |
| Cut-out surfaces (leaves, fences) | 40 % | 32 % | 35 % | 35 % |
| Two-sided surfaces | 57 % | 28 % | 41 % | 41 % |
| See-through surfaces | 607 | 146 | 50 | 33 |
| Emitting surfaces / their triangles | 27 / 3 k | 210 / 1.16 M | 16 / 2 k | 1 / 320 |
| Lamps, with shadow / faces to draw | 16, 14 / 79 | 38, 32 / 62 | 16, 16 / 16 | 0 |
| ...that flicker | 11 | 27 | 0 | 0 |
| Probes / ambient lights | 73 / 64 | 166 / 221 | 36 / 122 | 70 / 288 |

**In view**, frustum only, nothing hidden: from every spawn point, 8 directions, 65° vertical, 16:9. Median / p90 / most.

| | Vector | London 0.32 | Radar St. | Rudnya 0.69 |
|---|---|---|---|---|
| Surfaces | 249 / 3,274 / 3,415 | 555 / 2,386 / 2,707 | 330 / 1,200 / 1,279 | 331 / 1,095 / 1,356 |
| Triangles | 215 k / 2.65 M / 2.71 M | 447 k / 3.01 M / 3.19 M | 477 k / 1.54 M / 1.69 M | 282 k / 1.01 M / 1.24 M |
| Instanced draws | 148 / 914 / 947 | 306 / 1,002 / 1,069 | 200 / 569 / 594 | 210 / 660 / 758 |
| Materials | 64 / 225 / 225 | 114 / 243 / 257 | 100 / 188 / 192 | 102 / 233 / 257 |
| See-through | 30 / 597 / 607 | 22 / 127 / 144 | 11 / 46 / 48 | 4 / 29 / 33 |
| Lamps | 3 / 16 / 16 | 2 / 38 / 38 | 6 / 16 / 16 | 0 |

- 2560x1440 is 3.69 M pixels: 8 to 17 pixels for each triangle in the frustum at the median, 1.2 in London's worst view.
- In play, with the hi-Z answers, School draws 225 to 273 of 1,225 surfaces in the frustum, London 871 to 901 of 1,312 (RN 5.7).

**At one point**: median / p99 / most.

| | Vector | London 0.32 | Radar St. | Rudnya 0.69 |
|---|---|---|---|---|
| Lamps that reach it | 0 / 2 / 3 | 0 / 4 / 6 | 0 / 3 / 3 | 0 |
| Probes | 2 / 5 / 6 | 2 / 5 / 7 | 2 / 4 / 5 | 2 / 5 / 6 |
| Ambient lights | 1 / 5 / 8 | 0 / 5 / 7 | 1 / 7 / 8 | 0 / 7 / 9 |

So lamps are few and stand still, ambient lights and probes are many, geometry is moderate, and cut-out surfaces are everywhere.

### 2.1 WebGPU's limits that bind here

Defaults, which every core device has (WebGPU 3.6.2; bytes a format counts: 26.1.1):

| Limit | Value | What it means for us |
|---|---|---|
| Sampled textures a stage | 16 | the tightest one: 3.3 |
| Bytes of colour targets a sample | 32 (wgpu checks it since 28.0.0) | RGBA8 counts 8, RG8 counts 2, R32 and RG16F 4, RGBA16F 8 |
| Colour targets | 8 | |
| Storage buffers a stage | 8 | `Ambient` has five: the rows of probes and of ambient lights, which of them are lit, the cells, their lists. The bake's tables are the other three. What `Direct` adds are the lamps' rows |
| Bind groups | 4 | frame, pass, material, draw |
| Texture layers | 256 | **raised:** a cube takes 6 layers, London has 157 cubes: 942. We ask for 1,024 |
| Copy of a depth texture | whole subresource only (11.2.3) | today's way of scrolling the sun's cache needs another form. Tiles are used instead (4.3) |
| Indirect draws | first instance 0 without a feature (17.2.1) | the instance list is a vertex buffer bound at an offset |

- **The one raised limit.** Direct3D 12 always has 2,048 layers (`wgpu-hal` 27.0.4, `dx12/adapter.rs:611`, and the Windows constant); on Vulkan it is the driver's number.
  Asking for more than the default is WebGPU, not a native feature, but a browser on a small device may refuse. The other way, octahedral pictures of the probes in 157 layers, resamples what
  the authors' tools made and is not proposed.
- **Optional features asked for:** `texture-compression-bc` (scene.md 6) and `primitive-index`. The second gives a pixel its triangle; in wgpu it is `Features::PRIMITIVE_INDEX`,
  web and native, since 29.0.0, and the shader says `enable primitive_index;`. The way without it is known: an index buffer whose first
  vertex names the triangle (meshoptimizer's README, which also warns that the built-in index can be slow on NVidia cards and RDNA1). Patch 446 uses the built-in one today.
- **Not needed:** texture binding arrays (native only in 31.0.1), several draws in one call (native since 27.0.0, not in WebGPU), dual-source blending. wgpu 31.0.1 lists no feature for textures that share memory.

## 3. The choice

### 3.1 Compared on these numbers

| | For | Against, here |
|---|---|---|
| **Deferred** | What the materials' programs already write. Decals change the surface before it is lit (270 on London). Every stage can be held to the original's (proof.md 1.2). Light costs a pixel once, whatever the overdraw | See-through things need a second way. 28 bytes a pixel. No MSAA: with 4 samples the targets of 3.2 are 112 bytes a pixel, 394 MiB at 1440p, before any other target |
| **Clustered forward** | One way for solid and glass. MSAA. Few targets | Does not fit 16 textures: light alone reads 12 (3.3), a material up to 8. Decals would need their textures bound in every material. Cut-out surfaces shade hidden layers unless a depth pass comes first |
| **Visibility buffer** | Materials cost a pixel once. Best with tiny triangles | No binding arrays in WebGPU, so a full-screen draw for each binding group: 40 to 48 with texture arrays (scene.md 2), up to 257 without. 32 to 40 % of surfaces are cut-out and need their texture in the first pass anyway. Triangles are not tiny at the median. Skinned, windy and grass vertices computed again in a pixel program. Hardest to hold to the original by stages |
| **Mix, chosen** | Deferred with a thin first pass. Light is three functions, called by two full-screen passes for solid things and by the see-through programs | Two callers of one function. The first pass draws the triangles once more |

The thin pass keeps the way open: it already holds which surface each pixel shows. If tiny triangles turn out to cost too much, only `Materials`
is replaced by one that shades from that target. Everything after it stays.

### 3.2 What each pixel holds

**Of the screen's pixels** (window size, never jittered), written by the thin pass:

| Target | Format | Holds |
|---|---|---|
| `Depth` | `depth32float`, near = 1 | the world in 0 to 0.5, the first person in 0.5 to 1. Halving a float loses nothing. The kind of surface says which projection to undo |
| `Surface` | `r32uint` | below |
| `Motion` | `rg16float` | where this point of the surface was in the last picture, less where it is, in parts of the picture. Through its own projection, pose, wind and time |
| `WasDepth` | `r32float` | the view depth it had then |

Poses of the frame before are there: `update_skeleton` carries both sets of matrices, the scene keeps the last matrix of each `update_model` (cut.md 1.2, scene.md 3.4).

**Of the samples** (render size, jittered or not), written by `Materials`:

| Target | Format | Counts | Holds |
|---|---|---:|---|
| `Light` | `rgba16float` | 8 | starts with what the surface emits; light is added to it |
| `Albedo` | `rgba8unorm`, encoded as today | 8 | decals blend on the encoded values as today; the light passes decode |
| `Normal` | `rg16float`, octahedral, **world space** | 4 | |
| `ParamsA`, `ParamsB` | `rg8unorm` each | 2 + 2 | Fresnel and smoothness; translucency and specular scale. As one RGBA8 it would count 8 |
| `SampleSurface` | `r32uint` | 4 | as `Surface`, for the sample |
| | | **28** of 32 | with `SampleDepth`, 28 bytes of memory a sample |

`Surface` is one word that the shader and the processor read through one type. Ids are scene.md's, but for `ChartId` and `BodyId`:

```rust
/// 3 bits of kind, 1 of the side seen, 28 of payload. Kind 0 is the sky.
enum Surface {
    Sky,
    Still { chart: ChartId, side: Side },      // has texels of the bake. Vector: 493 k charts (BA)
    StillPlain { still: StillId, side: Side }, // in the bake's shapes, without texels
    Fixture { chart: ChartId, side: Side },    // may break; casts as a moving thing
    Grass { tuft: TuftId },
    Moved { thing: MovableId },
    Person { body: BodyId },
    FirstPerson { part: PartId },              // named by set_model_foreground
}
```

- This is patch 446's record and patch 450's class in one place (#4579). A pass that treats a kind apart matches on it.
- Emission lies in `Light` from the start because a second draw is dear: London's emitters are 1.16 M triangles.

### 3.3 Bindings, counted

| Reads | `Ambient` | `Direct` | see-through |
|---|---:|---:|---:|
| `SampleDepth`, `SampleSurface`, `Albedo`, `Normal`, `ParamsA`, `ParamsB` | 6 | 6 | - |
| Probes, cube arrays: sharp to rough; diffuse | 2 | - | 2 |
| Table of the specular term | 1 | - | 1 |
| Bake, texels: received share, blocked direction, open share, tint | 4 | - | - |
| Bake, grids: share, directed | 2 | - | 2 |
| Sun tiles, lamp maps | - | 2 | 2 |
| Sky and fog tables, 2 layers | - | 1 | 1 |
| **Sum** | **15** | **9** | **8** |
| Left for the material | - | - | 8 |

- That is why light on solid things is two passes. It also gives the stages "Ambient light" and "Lamps" of proof.md apart, for free.
- See-through materials name at most 8 textures (one glass material of the game, London's towers), water 2, particles 6. Water also reads `Behind` and `Depth`.
- **A pane reads the grids, not its texels.** Its texels would be 4 textures more. The grids come from the same bake, with cells of 0.25 to 0.31 m.
- The lamps' bounced light of #4617 has room in `Direct`, the rest of it takes the tint's place in `Ambient` (6.1).

### 3.4 What would prove the choice wrong

Limits are proposals. RTX 3060 Ti, 2560x1440, the four maps' p90 views, a quiet machine.

| If this is measured | Then |
|---|---|
| `Materials` runs its program on more than 2 pixels for each pixel of the screen (a counter), after `Cull` | triangles are too small: `Materials` shades from `Surface` instead (visibility buffer) |
| `Occluders` + `Rest` cost more than they save in `Materials`, where samples are the pixels | there the thin pass becomes part of `Materials`, and culling needs another source of depth |
| See-through light costs over 2 ms where Vector's glassware stands before the eye (a ray meets up to 41 sheets there, `glass-layer.md`) | light for small glass a vertex, not a pixel |
| Smoke filling the picture costs over 2 ms | particles in a target of half the width, a row in "Differences" |
| The owner wants MSAA | the choice falls: only a forward frame can have it |
| A weak card (which one: open) is slower than with the old renderer at its lowest settings | section 8's knobs are not enough; look at the largest pass first |

## 4. The new frame

### 4.1 Its passes

`Own(x)` reads x at its own pixel only, `Whole(x)` anywhere: proof.md's `OwnPixel` and `WholeTarget`. A light pass can only ask for `Own`. "Out" is the window's size, "samples" the
render size.

| | Pass | Reads | Writes | Size | When |
|---|---|---|---|---|---|
| a | `SunStill` | still casters | sun tiles | 1024² a tile | a tile comes near; something still breaks; the sun moves |
| b | `LampStill` | still casters | lamp faces | 256² a face | loading; something still breaks |
| c | `RainCover` | still casters from above | depth, D16 | 2048² | loading, weathers with rain |
| 1 | `SunMoving` | people, things, wind near the eye | their sun tiles | 9 of 1024² | sun is up |
| 2 | `LampMoving` | the same in a lamp's reach | their lamp faces | 256² a face | something moves there |
| 3 | `Occluders` | large still solids | `Depth`, `Surface`, `Motion`, `WasDepth` | out | always |
| 4 | `HiZ` | `Whole(Depth)` | `HiZ`, `r32float`, mips | out / 2 | always |
| 5 | `Cull` | `Whole(HiZ)`, boxes | instance lists | - | always |
| 6 | `Rest` | what is left | as 3 | out | always |
| 7 | `Materials` | material textures | the samples' targets | samples | always |
| 8 | `Decals` | `Own(SampleDepth, SampleSurface)`, copy of `Normal` | `Albedo`, `Normal`, `Params` | samples | decals in view |
| 9 | `Wet` | `RainCover`, copy of `Normal` | `Normal`, `Params` | samples | rain |
| 10 | `Ambient` | 3.3 | adds to `Light` | samples | always |
| 11 | `Direct` | 3.3 | `Light` = lit x t + in-scatter + `Light` x t | samples | always |
| 12 | `Sky` | `Own(SampleDepth)`, sky tables, clouds | `Light` where depth is 0; the fog everywhere else until `Direct` has it | samples | always |
| 13 | `Resolve` | samples' colour, depth, surface; the thin pass's four; history | `Scene`, `History` | out | samples are not pixels |
| 14 | `Behind` | `Scene` | copy | out | water in view |
| 15 | `SeeThrough` | `Own(Depth)`, `Whole(Behind)` for water, 3.3 | `Scene`, `Offsets` `rg16float` | out | always |
| 16 | `Distort` | `Whole(Scene, Offsets)` | `Scene` | out | something distorts |
| 17 | `MotionBlur` | `Whole(Scene)`, `Motion`, `Depth` | `Scene` | out | option |
| 18 | `Meter` | `Whole(Scene)` | one number, in a buffer | - | always |
| 19 | `Bloom` | `Whole(Scene)` | mips, `rgba16float` | out / 2 | always |
| 20 | `Finish` | `Scene`, `Bloom`, exposure, grading table | `Picture`, `rgb10a2unorm`, encoded | out | always |
| 21 | `Edges` (3 draws) | `Whole(Picture)` | `Picture` | out | option |
| 22 | `Present` | `Picture` | the window; sharpen, aberration, grain, player's gamma | window | always |
| 23 | interface, console, debug lines | cut.md 3 | the window | window | host |

As data:

```rust
enum Read { Own(Target), Whole(Target), Kept(Target) }          // Kept: written by the frame before
enum Write { Color(Target, Blend), Depth(Target), Storage(Target) }
enum Extent { Samples, Out, OutHalf, Fixed(u32, u32) }
enum Work { Draws(DrawList), FullScreen, SkyOnly, Dispatch }
struct Pass { id: PassId, when: Condition, reads: &'static [Read], writes: &'static [Write], work: Work }

/// Where the samples of a frame lie. The only thing that anti-aliasing in time and render scale change in the frame.
enum Sampling {
    Pixels,                                     // sample = pixel: Materials reuses Depth and Surface, no Resolve
    Samples { scale: Scale, over: OverTime },
}
enum OverTime { ThisFrame, History(Jitter) }
```

- **Order** follows from the declarations. Two writers of one target need an explicit "after"; without it the frame does not build. A
  read without a writer before it does not build either.
- **Lifetimes** run from the first write to the last read. Sharing means one texture for two targets of equal format, size
  and use whose lifetimes do not meet.
- **A frame's shape** is made from the settings when they change: which passes, targets and binding groups. In a frame a condition can only skip
  a pass. So nothing is created in play (rule 18).
- The shader's bindings are generated from `reads` (rule 13).

### 4.2 Memory of the targets

Worked out from the table above with those rules, all passes on:

| | 1920x1080 | 2560x1440 | Without sharing, 1440p |
|---|---:|---:|---:|
| 100 %, no anti-aliasing | 111 MiB | 197 MiB | 267 |
| 100 %, `Edges` | 127 | 225 | 302 |
| 100 %, over time | 166 | 295 | 394 |
| 85 %, over time | 172 | 306 | 363 |
| 67 %, over time | 155 | 276 | 332 |
| 67 %, `Edges`, no history | 135 | 240 | 297 |
| 150 %, no history | 229 | 408 | 464 |

Today: 371 MiB at 1440p by the engine's own table (RA). With render scale built as MD has it: 511 at 100 %, 804 at 85 %, 691 at 67 %. Shadow maps are not in either. `Scene`,
`Behind`, `Distort` and `MotionBlur` take turns on the same two textures.

### 4.3 The sun's shadow

Today four squares follow the eye. A shadow's edge therefore changes with distance, and past 120 m there is none (#4555). New: still things' shadow lies in
tiles fixed in the world. A tile is 1024² texels, 16-bit depth, one layer of one array, with a border as wide as the filter.

| Set | Texel | Tiles | Used | Drawn |
|---|---|---:|---|---|
| Still, near | 1 cm | 4 x 4 of 10 m | to 10 m from the eye | when it comes into reach |
| Still, middle | 4 cm | 4 x 4 of 41 m | to 55 m; only on maps where the next row is coarser than 5 cm | the same |
| Still, map | 4 cm Vector, 14 London, 16 Radar St., 28 Rudnya | 4 x 4 | everywhere else. Size across the sun: 171 x 150, 491 x 574, 639 x 389, 1005 x 1147 m | once, at loading |
| Moving, near / middle / far | 1 / 4 / 23 cm | 2 x 2, 2 x 2, 1 | 20, 82 and 240 m wide | each frame |

- A point's shade is that of the finest still set that covers it and the moving set beside it, compared in each tap. Between two sets a band blends.
- Against today's Shadows High (1, 2.9, 7.3, 23 cm; proof.md 1.4): the same to 5 m, finer from 5 to 10 m, 4 against 2.9 cm from 10 to 15 m, finer beyond, but on Rudnya past 55 m (28 against 23). Ultra has half of today's numbers:
  its 0.5 cm within 5 m and 1.5 cm to 15 m are lost.
- 41 layers on Vector, 57 on the others: 82 and 114 MiB. Today 16 MiB at High and 64 at Ultra (four maps and four caches). This is the price of the
  design. Half the side a tile is 21 and 29 MiB.
- **Cost of a tile.** A near tile holds 50 to 179 surfaces and 54 k to 201 k triangles at the median, 555 k at London's p90. Crossing a tile's
  line needs four. There are 5 m of way for it, one second of sprint: one tile a frame is enough. A cut of the camera (a spawn, another player watched) draws all 16 before the picture. Not measured.
- **Wind.** Today what sways is drawn each frame in the first cascade and lies in the cache as still in the others (0x172BF0, RN 4.5). The same here: windy
  casters near the eye go to "moving, near", elsewhere they stand still.
- **The sun's direction** comes with `set_environment_properties`, which the game sends each frame from `blend_environment` (cut.md 1.2). When it changes, all still tiles are old.
  Today's cache is flushed for that too (RN 4.5). Whether it happens in a match is open 9; the design rests on the answer.
- A caster is never left out for its size on the screen. That rule of today (`r_csm_cull_min_screen_factor`) makes shadows vanish with distance.

### 4.4 The lamps' shadows

- One array, 32-bit depth (as patch 495). A lamp's face has a layer for still things and one for moving ones: 158 layers of 256² on Vector, 40 MiB,
  the most of the 68 weathers. 256² is the authors' own size: every lamp with a shadow on the four maps has `shadow_map_size_index` 2 of 1024, 512, 256, 128, 64. A few lamps of other maps ask for 512 or
  1024. 512² for all is a setting, 158 MiB on Vector.
- Still layers are drawn at loading: 14 lamps with 2.3 M triangles on Vector, 32 with 12.1 M on London. Today they are drawn anew every frame unless a
  lamp has `static_shadows` (478 of the 786).
- A flicker changes a lamp's brightness, not its map.
- A moving layer is drawn only while something moves in the lamp's reach, else it is not read. That is a state: `Empty` or `Drawn`.

### 4.5 Which lights a point has

Cells of the world hold the list of lamps, probes and ambient lights that touch them. The list is made at loading. The side is always 4 m, and there are a million cells at most. Built for probes and ambient lights (`scene::cells`); lamps join as a third part of the same lists in step 7:

| By day | Vector | London 0.32 | Radar St. | Rudnya 0.69 |
|---|---:|---:|---:|---:|
| Probes and ambient lights | 73, 63 | 166, 221 | 36, 100 | 70, 288 |
| Cells / entries | 30 k / 66 k | 136 k / 168 k | 57 k / 134 k | 86 k / 160 k |
| Most in a cell: probes, ambient lights | 11, 9 | 11, 13 | 7, 9 | 9, 19 |
| In the list of all places past the cells | 4, 5 | 1, 0 | 1, 1 | 1, 0 |

- **The widest lights do not decide where the cells end.** Most maps have a probe or two that light all of it, mountains included. Around those a million cells would be 8 or 16 m wide (125 and 18 of 227 projects), and the rooms' lists longer for it. So cells are laid around the
  narrowest lights first, as many as fit. A light is in the list of each cell that it touches, and past the cells there is one list more.
- Bounds, checked at loading: 255 of a kind in a cell. The fullest of 227 projects has 12 probes, and 22 ambient lights.
- No list of the frame, none by screen tile. A glass pane, a spark and a wall at one place find the same lights, wherever the eye is.
- Lists keep one order: the last one drawn first, so probes from the smallest to the largest. The game draws them the other way round, each over the last (RN 5.3); from the top a pixel can stop where nothing below is seen. Ambient lights as the pass sorts them (RN 5.4).
- Lights that come and go (the particle library's, cut.md 8.2) and the shapes that people cast shade with are written into the cells they touch each frame. A person reaches 2 m
  (BA), so at most 8 cells of 4 m. This replaces the tiles of 64 x 64 pixels.

### 4.6 The picture's end

- Everything up to `Finish` is linear light. `Finish` applies in one program: exposure, bloom, curve, grading table. Nothing before it knows the exposure, but for the
  weight of samples in `Resolve` (the curve's slope), which uses the number of the frame before.
- The formulas are the original's (proof.md 1.3; the curve's exponential is `exp2`). What the meter may look at is an owner's question there (proof.md 11).
- One sharpen, in `Present`, by the environment's `sharpen_amount`. RA found three in a row.
- Two things have their place in `wgsl/finish.wgsl` already: bloom is added to the light before `curved`, and another curve of the player's choice (Filmic) stands in place of `curved`.
- **Sun rays** are drawn twice today and spread from the sun's place on the screen, so they go when the sun leaves it. They do not pass rule 3. First version: none. Later, if
  wanted: light scattered in the fog along the ray, shaded by the sun's tiles. Owner's decision, section 11.
- Lens flares (`use_dynamic_lens_flare`, 48 of 68 weathers), blur by distance (`use_bokeh_dof`, 25 of 68) and the lobby's effect when an item is upgraded (cut.md 1.4) are effects on the picture, like bloom. They come
  last.

## 5. Right from the start

| RA found | Here |
|---|---|
| No pixel knows what it is (#4579) | `Surface`, a word with eight kinds |
| Motion missing for grass, wind, first person, and at Postprocessing Minimal (#4581) | every vertex program gives two places, now and before; no option takes it away |
| No depth of the frame before (#4578) | `WasDepth`, and `Depth` of the last frame is kept |
| Resolve on 8 bits after the curve | `Resolve` before see-through things, linear, 16-bit float |
| Four different resolves in time | one pass; no other pass has a history |
| Occlusion, reflections, contact shadows, hi-Z from the screen or the past | a light pass cannot ask for a whole target or a kept one: it does not compile |
| Occlusion darkens lamps that have shadow maps | the share multiplies ambient light only. The open share bounds a lamp only where that lamp has no map (2 of 16 on Vector, 6 of 38 on London) |
| Glass: no shadows, other rules for probes, fog once a pass | the same three functions as solid things |
| Emission not fogged (#4544) | `Direct` dims all that is in `Light` |
| Probes reflect a sky at infinity (#4546) | the ray is cut with the probe's own box, 5.4 |
| Sun shadow ends (#4555) | the tiles of the whole map |
| Video memory uncounted (#4574) | targets follow from the list: their sum is known before one is made |

### 5.1 One definition of light

```wgsl
struct Point { place: vec3f, normal: vec3f, view: vec3f, matter: Matter, share: Share }
fn ambient(p: Point) -> Lit     // probes, ambient lights, the bake
fn direct(p: Point) -> Lit      // sun, lamps, their shadows
fn fog(place: vec3f) -> Fog     // t: what is left of the light, i: what the air adds, from the eye to there
```

World space throughout. `view` serves the highlight and the reflection only.

### 5.2 See-through things

All in one list, far to near: water, glass, blended models, tracers, rain, particles, then the first person's. At most 607 surfaces, sorted on the processor. The two faces of a
sheet are drawn back first.

Each returns light `L` and what it lets through `T`, and there is one blend: `Scene = L + T x Scene`. What lies behind has its fog already. A sheet at distance
d with own light S, and fog t(d), i(d) up to it, gives

```
L = t(d) * S + (1 - T) * i(d)
```

This is exact: with F the fogged picture behind, the light that reaches the sheet's far side is (F - i(d)) / t(d), and i(d) + t(d) (S + T (F - i(d)) / t(d)) = T F + L.
Materials that multiply (stains, `decals_multiply_*`) have S = 0. T is one number a pixel in WebGPU's core; stains and tinted glass need three. They take the blend `dst x src`, with
the fog's part added by a second draw; how many materials need that is open 5.

- A particle takes `ambient` and `direct` at its corners, without a normal: light from all sides. A pixel of it interpolates.
- Water replaces what is behind it by `Behind`, bent, dimmed by the depth of the water. It is first in the list.
- Every sheet is drawn, not the nearest alone.

### 5.3 Fog

One function of the place, for solids (in `Direct`), sky (its own end), sheets, particles and the fog volumes' boxes. No pass draws fog over a finished picture.
It is `fog(from_eye, eye_height)` in `wgsl/lib/fog.wgsl`, with a map's numbers in one `WeatherRow`: 0.26g's formula, and 0.11e's for the maps of our packs that have it. Until `Direct` exists, the pass `Sky` lays it over the solids.

### 5.4 Reflections

A reflection is the probe's picture, seen along the reflected ray cut with the probe's box. The box is in the data: 39 of 73 probes on Vector, 165 of 166 on London, 23 of 36 on the Radar Station, 69 of 70 on
Rudnya. Balls keep the direction as today.

Reflections traced through the screen are not built. They show a thing only while it is on the screen, and today only players with Lighting High have them. Row in "Differences".

Probes stay the cubes they are, byte for byte, in one cube array (2.1). The four maps have sides of 32 to 256: a smaller cube fills the lower mips of the common side, and its sharpest mip is a number in the
probe's row.

## 6. Light

### 6.1 The bake enters in one place

```rust
/// What the bake knows of a place. From texels for `Still` and `Fixture`, from the grid for all others.
struct Share { received: Unit, tint: Tint, blocked: Direction, open: Unit }
/// One a map, stated in its index. Not a setting.
enum Bake { Shade, Light }
```

- The viewer and the game read the same files through the same crate (`ao-grid`, BA 6): triangles, charts, tiles, then fine pages (received share, BC4, 5 cm) and coarse
  ones (blocked direction BC5, open share BC4, tint BC6H). The tables are three storage buffers. The largest map has 4.8 M triangles with all levels, 18 MiB.
- Fine pages: 27 on London, 10 on Vector. Three maps are over the bake's bound of 256 MiB (BA). Lowering it is that work's task; the frame only needs: *a map has all of it or none*.
- No pass of its own, no target of its own. `Ambient` reads the texel at the sample's place.

**Now, `Shade`:** ambient diffuse = (probes and ambient lights, in today's order) x received x tint.

**With #4617, `Light`:** what the frame asks of it.

| Asked | Why |
|---|---|
| An image of light, BC6H, a weather, on the coarse rectangles | the records and the reader stay (BA already says the page can hold it). It takes the tint's place: still 15 textures |
| It holds *all* diffuse light that does not come straight from the sun or a lamp: sky, bounces | the probes' diffuse part and the ambient lights are then not added for these pixels. This is the only clean way not to count twice |
| Lamps that flicker or break apart from it | 27 of London's 38 lamps and 11 of Vector's 16 flicker; 752 of Vector's models belong to breakable lamps (scene.md 3.3). Such a lamp's bounce is a row of the lamp: `Direct` adds direct light and bounce with the same brightness, so both flicker and go together. One texture more there, 10 of 16 |
| The same light in the grid, with its direction, a weather | people, glass, grass and smoke must match the wall beside them |
| Each room's mean as the authors set it | rule 5. Proposed: the bake scales its light so that over each probe's box the mean equals what the authors' probes and ambient lights give there. The spread is then true, the brightness theirs |

### 6.2 Who gets what

| | Ambient | Sun and lamps | Casts |
|---|---|---|---|
| Still surface | texels | tiles and faces | in the bake; still layers |
| Breakable fixture | texels | the same | its shape; still layers until it breaks |
| Leaves, two-sided | each side its own texels; light through by translucency | both sides | as a still surface |
| Person, dropped thing | grid at each pixel's place, with its normal; a person its own body's shapes too | tiles and faces | 16 capsules, or a thing's boxes, on what is near (BA); moving layers |
| Grass | grid | the same | moving, near, within reach of that set |
| Hands and gun | grid at each pixel's place in the world | the same | open 8 |
| Glass, water, particles | grid | the same | nothing |

- A moving thing's shade on the world reaches 2 m and is left out where a wall may stand between (#4591). That stays open in the bake's own work.
- The hands and the gun are lit where they are in the world, by the same functions. Only their projection is their own.

## 7. What is drawn

Four steps, all of this frame:

1. **Processor:** frustum and level of detail over 2,206 boxes at most, 57 KB (scene.md 3.2), for the camera, the moving sun tiles and the lamps' faces.
   The pose and the camera are those of the frame drawn.
2. **`Occluders`:** the large still solids in view. Which ones comes from the map: for each cell of 4 m, the solid surfaces that rays from it hit first, most hit first, made
   with the bake. Until that list exists: all solid still surfaces in view, nearest first. The choice only decides the cost, never the picture. (The game has a list of its own,
   `visibility_occluders`: of the `day_4` projects two have it, both empty.)
3. **`HiZ`, `Cull`:** each other surface's box against the *farthest* depth of the pixels it covers, one pixel wider on each side. Hidden only when its nearest corner is behind that.
   The boxes hold the wind's reach and the pose.
4. **`Rest`:** what is left, into the same targets.

**Why nothing appears late at a corner.** A surface is left out for one reason: at every pixel it could cover, something drawn in this same frame is nearer. No answer is older than the frame, so
stepping out, turning, a jump to another player and a lamp that breaks need no rule of their own. Today's answers are at least a frame old (RN 5.7); patches 190, 213 and 392
and the option Accurate or Fast exist for that.

**One answer to the game stays a frame late:** "this model was seen" (+110h), without which an unseen player's weapon is not drawn or moved (cut.md 2). If it named only what is in view, a player who steps out would
have no weapon for a frame. So the adapter marks every person of the scene seen in every frame, as patch 446 does already (BA, "Pose and list").

**The test of it** is exact: the same path drawn with step 3 on and off gives the same bytes in every picture. A debug switch does it.

One case the pixels cannot show: a gap thinner than a pixel, with nothing drawn behind it. A jittered sample may fall into it and find no surface. So a sample without a surface counts as sky only if
one of the 3 x 3 pixels round it is sky; else it has no weight.

Draws: one indirect call for each instanced draw in view, in `Occluders` or `Rest`, and again
in `Materials`: 296 to 612 at the median, 2,138 in the worst view (London).

Other things that pop today, and what is done:

| | |
|---|---|
| Shadow casters left out by size; the last cascade's end | neither exists |
| Lamps faded out by distance | none is: 38 at most |
| Levels of detail | the default draws level 0 everywhere. At a lower setting a step remains, as today |
| Grass ends at a distance | as today, by the setting |
| Texture mips that arrive late | the `gpu` layer's matter |

## 8. Settings

One rule: a setting is a number in the same frame, or removes a whole pass. None picks another program for the same thing.

| Today (GO) | New | What it changes |
|---|---|---|
| 3D render scale 67, 85, 100, 125, 150 | the same | number of samples. **The main knob for a weak card:** 67 % is 45 % of the pixels in `Materials`, `Ambient`, `Direct`. Works without anti-aliasing in time too, which it does not today |
| Antialiasing Off, FXAA, SMAA 1x, SMAA T2x, TAA | Off, FXAA, SMAA, TAA | section 9. FXAA stays by the owner's word: its softer picture is a reason of its own (0.2 to 0.3 ms, SMAA 0.35 to 0.65: GO). T2x is TAA with two places |
| Shadows Low to Ultra | Low, Medium, High | side of a tile 512 or 1024 and of a lamp face 128, 256, 512; Low without the middle set. Same filter width in metres |
| Distance detail | the same | distances of the levels; grass distance |
| Texture filtering 8x, 16x | the same | sampler |
| Particles | the same | number of particles; from the simulation |
| Motion blur, 4 | the same | length; Off removes the pass |
| Bloom (in Postprocessing) | On, Off | removes the pass |
| Baked shade (in Ambient occlusion) | Fine, Coarse | the finest pages are not loaded: video memory, not time. Needs a level at 20 cm in the files: open 12 |
| Gamma, HDR output, frame limit, renderer | the same | host and `Present` |
| **Dropped** | | |
| Ambient occlusion Off to High, Horizon AO | - | the bake replaces them; the cost is a few reads |
| Lighting Low, Medium, High | - | High was reflections from the screen; the rest is one program |
| Shaders Low, High | - | parallax is on 119 surfaces of the four maps; levels of detail of shaders and caster culling are what pops |
| Postprocessing Minimal to High | - | was: no vectors, no rays, fewer blur passes |
| Occlusion culling Accurate, Fast | - | one way, no late answers |
| Fine sun shadows | - | traced on the screen; the near tiles have 1 cm |
| Detailed reflections, Highlight smoothing, Wide bloom, Tone mapping | - | a better one is simply the one there is, or it is not built |
| Textures, Geometry, Decorations | - | no reader today (GO) |

A map's baked data is never a setting on or off. In a debug build everything is (rule 6).

## 9. Anti-aliasing and render scale

They are one thing, `Sampling`: where the samples lie, and how a pixel is made of them.

| Choice | Samples | `Resolve` | `Edges` |
|---|---|---|---|
| Off, 100 % | the pixels | not there | no |
| SMAA, 100 % | the pixels | not there | yes, after the curve: on glass and smoke too |
| Off or SMAA, other scale | a grid of another size | this frame's samples only | by choice |
| TAA, any scale | moved each frame through 8 places a pixel, more when there are fewer samples than pixels (MD: 12 at 85 %, 18 at 67 %) | with history | no |

`Resolve`, one program:

1. The pixel's surface, depth, vector and depth before come from the thin pass: exact, at the pixel's centre, not moved by the jitter.
2. Samples near the centre are weighted by distance. Above 100 % all in the pixel count. Below 100 % those of the pixel's own surface count, so a gun's edge or a fence stays as sharp as
   the window.
3. The history at the place the vector names counts only if the kept depth there is `WasDepth`, within 0.5 % and the surface's own slope over a pixel (the rule of patch 451). Else the pixel starts again. Nothing
   compares colours to find out whether it is the same thing.
4. Light that changes in place (a flicker, a shadow's edge) has no vector. The history is held within the colours of the 3 x 3 samples round it. This is the one estimate in the frame,
   and it is stated as such.
5. Weights by the slope of the curve, or one bright sample outweighs the rest.

See-through things are drawn **after** it, at the window's size, against the thin pass's depth, not jittered. So they have no history, need no rule, and nothing drags a trail. They are as calm as they are drawn: edges of glass and
wires in smoke can crawl. If that is seen, `Edges` can run after TAA as well; it costs one pass and no new code.

What is new against patch 451: the thin pass is always there, so the "second draw of the opaque scene" is not an extra of TAA but the frame's first pass, which culling needs too. The rules 1 to 5 were
built there and never run. They are proven or thrown out in the viewer first, on paths (proof.md 4), against 100 % with 64 samples a pixel.

The frame warp (#3864) needs from a frame: the picture without the first person, the first person as a layer with coverage, and a border wider than the window. The passes allow all three: the window's size
and the view's are two numbers, and `FirstPerson` is a kind that a draw list can leave out. The cost of the second layer is not worked out.

## 10. Order of writing

After each step the viewer shows more, and each is held to a stage of proof.md 1.2 before the next begins, on all four maps.

| | Written | The viewer shows | Held to |
|---|---|---|---|
| 1 | Pass list, targets, `Rest` without culling, `Surface` and `Depth`, `Present` | the map in false colours: kind, chart, model, depth | Depth, Silhouette |
| 2 | `Materials`: base textures, then cut-out, two sides, blends, detail | albedo, normal, parameters, emission, one at a time | Normal; Albedo, material parameters |
| 3 | `Decals` | the same with dirt and signs | the same |
| 4 | `Finish` with a fixed exposure, `Sky`, fog | first picture in the game's colours, unlit places dark | Tone curve, grading, sharpening, gamma, fed; Fog, fed |
| 5 | Cells, probes, ambient lights | rooms as the authors lit them, without shade | Ambient light, occlusion off on both sides |
| 6 | `SunStill`, sun | the map by day | Sun shadow; Composed light |
| 7 | Lamps, `LampStill` | all light of the still map | Lamps; Lamp shadows, fed |
| 8 | The bake: texels, then grid | shade in corners | the game with patch 446: its resolve, target 21. Not the shipped SSAO |
| 9 | `SeeThrough`: glass and blended, water | windows, stains | Glass, water, emission, forward light; differences listed |
| 10 | `Meter`, `Bloom` | the final still picture | Exposure; Final picture |
| 11 | `Occluders`, `HiZ`, `Cull` | the same, faster | itself without culling, on a path: equal bytes |
| 12 | People, grass, wind, hands and gun; `Motion`, `WasDepth`; moving shadows | things that move | First person; a vector against where the next frame draws the point |
| 13 | `Resolve`, `Edges`: scale first, then history | calm edges | 64 samples a pixel; paths |
| 14 | Particles, `Distort`, rain, tracers, motion blur, effects on the picture | the whole frame | Particles, over 64 frames |
| 15 | The bounced light of #4617, when it exists | light that spreads | rays at the point, as BA does |

- Steps 1 to 10 are a viewer for still maps and need no pose, no particle, no history. After step 7 it is already useful for map work.
- Speed is looked at after step 11, and only when the machine is quiet (rule 22).
- scene.md 7 has the readers in nearly this order. Two differences: the end of the picture (4) comes before light, so that every later step is seen as a player sees it; culling comes when there is something to compare it with.

### 10.1 Steps 1 and 2 as built

`frame` (no GPU), `gpu` (the only caller of wgpu), `viewer`. Four passes:

| Pass | Reads | Writes |
|---|---|---|
| `Thin` | the still models in view | `Depth`, `Surface`, `Motion`, `WasDepth` |
| `Materials` | the same triangles, where their depth is that of `Depth` | `Light`, `Albedo`, `Normal`, `ParamsA`, `ParamsB` |
| `Show` | `Own` of `Depth`, `Surface` and the five above | `Picture` |
| `Lacking` | the triangles of materials that no program draws whole, by the same depth | stripes over `Picture` |

- **A pass is data** (`frame::passes`). `Plan::of(passes, wanted)` gives the order, leaves out what nobody needs, and says from when to when each target lives. A read without a writer, two writers of
  one target without an "over", a circle: each is a `PlanError` with its names. The bindings in WGSL are written from the pass's `reads`, so a program that uses a target its pass does not name is refused by naga, by that name.
- `Motion` and `WasDepth` have no reader yet, so the plan leaves them out. A sample is a pixel, so `Materials` uses the thin pass's depth and there is no `SampleSurface`. `Extent`, `Condition` and
  `Kept` of 4.1 come with the first pass that needs them, as does sharing a texture between targets.
- **What is in view:** the frustum over the boxes of `scene`, a level for each model by the game's own rule (`level.rs`, 0x16EEC0), then the map's draw list filtered into one vertex buffer of still numbers. `Frame::next` allocates nothing.
- **At one depth, the later surface of the draw list wins,** in every pass alike. The order is the map's and never the eye's, so two walls in one plane do not flicker.
- **No far plane.** Depth is 0.5 x 0.05 / z metres, 0 is nothing.
- **On the card:** four buffers of geometry (white stands for the colours an author gave none), the still models' places, one uniform buffer with a row for each material, a texture for each file with all its mips, a bind group for each material. All
  pipelines are made in `Renderer::prepare`; the counts are in the table. What a picture tells the card goes through three mapped buffers in turn, each with room for the whole map. `resize` makes the targets and their bind groups again and nothing else.
- **Limits:** the device is asked for WebGPU's defaults and BC textures, whatever the card has. A map over one is refused by name in `prepare`. `primitive-index` is not asked for yet; 1,024 layers are, since step 5.
- **What is not there is loud.** Nothing drawn is magenta. Magenta stripes lie over each surface whose material has a part that no program draws, but for `Wind`: such a surface is whole and stands still. What has no place in the picture (glass,
  lamps, particles) is counted by name at the start.

| 2560x1440, MiB | Vector | London 0.32 | Radar St. | Rudnya 0.69 |
|---|---:|---:|---:|---:|
| Pipelines | 36 | 39 | 29 | 36 |
| Textures | 670 | 992 | 577 | 714 |
| Geometry | 67 | 100 | 51 | 36 |
| Targets | 113 | 113 | 113 | 113 |

The textures are all mips of all files. scene.md 5.4 says what fits the old game's 256 MiB; nothing is left out yet, and nothing decides what would be.

The window (a free camera, one key a view) compiles and has not been opened, and no graphics card had drawn this at that step (the first run is in 10.2). Nothing here has been timed.

### 10.2 Steps 3 and 4 as built

The viewer shows the game's picture (`--show game`, key G) beside each target. The passes are now `Thin`, `Materials`, `Decals`, `Sky`, `Finish`, `Show`, `Lacking`, `Present`.
**There was no light then.** What did not shine by itself was black, and had the fog's colour over it.

**Decals** (`decal.wgsl`, one draw for each, a box seen from inside)

- They paint over what the materials left, before light: albedo and normal and the two parameters, each by its own cover. The normal comes from a copy, so that a decal reads what lay there and writes the mixed one.
- **Order:** the project's `draw_priority`, then the order of the file. The game sorts by the number alone and leaves equal ones to chance.
- **Which stills:** every one that the solid passes draw. In the game a mark in the stencil keeps them off grass, and here the pixel's kind in the surface word does, which will also keep them off people. The format has four flags that say on what a decal may lie. The game reads them and uses
  none; here a decal that is not for still models is not on them: 72 in 18 of 292 projects, none of the four maps.
- **What the original does wrongly,** each a row in the plan's table: normals bent towards the eye; seams along the edges of things, where the mip comes from two pixels far apart; the texture's far edge
  bleeding in at the box's border; an order left to chance. Where a decal lies is right in the game, and equal here: the program cuts at the box and at the angle. Kept with it is the angle's odd measure, a cosine held to the degrees over 90.
- Four decals of London have a box 1 cm deep, `decal_far_distance` equal to the near plane: they are no box. They are counted by name and not drawn. The game paints them with numbers that are none.

**Sky and fog** (`sky.wgsl`, `fog.wgsl`; one triangle)

- **One weather a project.** `scene::weather` makes one row of numbers, a table of 256 angles for air and haze, three textures and the last picture's row from the `environment` object. Of the 292 projects 228 are read: 201 by 0.26g's formulas and 27 of our
  packs by 0.11e's. **The other 64 are ports with 0.21d's sky, which has programs of its own: such a map is refused by name.** Nothing is put in its place.
- **The sky is a function of the direction,** without the game's dome of 16 rings and its ball for the clouds. It ends nowhere: below the dome's edge its last colour goes on.
- **Seen from high places:** farther than 7.65 degrees below the horizon the clouds have one colour, which the map names (`sky_clouds_fog_color`), as in the game. On Vector it is black, a strip over the end of the ground from the roofs.
- **A surface that is not drawn is a hole with sky in it now,** where the picture was magenta before. The views of the targets still show it so, and the list at the start names it. On the four maps that is glass and water; on 0.11's Radar Station it is the ground, whose `Terrain`
  materials have no program yet (15 maps draw them, none of the four).
- The table has no angle around the sun, as the game's has one that changes nothing worth seeing (the row in the plan).
- Two layers of clouds, the upper one first. The lower one has light from the sun where the project says so, with its normal map. No project has a picture of the sun or the moon.

**The last picture** (`finish.wgsl`, `present.wgsl`)

- **One fixed light that the eye is used to,** 0.18, in place of `Meter`. It goes into one number of the row, so step 10 only has to write that number.
- The curve is `1 - 2^(-a c^1.2)`; London, Rudnya and the shooting range have their own `a` as today, 0.11e's maps have its curve. Then the dark turned blue, the encoding, the cube of 16 colours a side and the darker edges.
- `Picture` has 10 bits a colour. `Present` sharpens it, and gives it the player's gamma in the same power, into a window or into `Shown` for a host without one. One program for both.
- Not there: bloom, the meter, grain, the coloured edges, blur by distance, Filmic.

**Proven** (`shader-proof`, the tables of shaders.md 6.5; `still-proof` for the decals, proof.md 1.6).

| 2560x1440, MiB | Vector | London 0.32 | Radar St. | Rudnya 0.69 |
|---|---:|---:|---:|---:|
| Pipelines | 40 | 43 | 33 | 40 |
| Textures, with those of decals and sky | 681 | 1,040 | 611 | 725 |
| Targets, with the copy of `Normal`, and `Shown` for a host without a window | 141 | 141 | 141 | 141 |
| All of the card's memory | 903 | 1,295 | 816 | 916 |

**The first run on a graphics card** (RTX 3060 Ti, driver 620.85.02, 2026-12-24): nine places at 2560x1440 without a window, no error, the same lists of what is missing and the same memory. Against lavapipe's pictures, in steps of 255:

| | Equal | 1 step | 2 to 8 | More |
|---|---|---|---|---|
| Rooms: Vector, Radar Station, London | 99.60 to 99.79 % | 0.21 to 0.37 % | 0.005 to 0.02 % | 0.003 to 0.009 % |
| The place in Rudnya, half open | 88.0 % | 10.7 % | 1.0 % | 0.32 % |
| Outdoors, five places | 62.7 to 77.5 % | 21.7 to 35.8 % | 0.45 to 2.9 % | 0.16 to 1.6 % |

- **The sky** (four cuts with nothing else in them, 4.1 million pixels) is equal or a step apart but for 0.2 % at two steps and 9 pixels at three.
- **More than 8 steps:** in the six pictures looked at so, 97 to 99.7 % of these pixels have the other picture's colour in a pixel beside them. In the Radar Station's, with the most of them, they lie on leaves cut out by their texture, and trunks, walls and hills are equal.
  The likely cause is the filter over texels and mips, which each maker does in its own way (shaders.md 4.4: outside the proof of formulas). That has not been isolated.
- The window has still not been opened, and no frame has been timed.

### 10.3 The memory of textures

Counted, not built. "Read" is what a picture of 1440 lines and 65 degrees reads in its middle, 16 samples along the longer way, Distance detail Maximum. The places are the floors that the bots' builder reached from the respawns
(331,418 on Vector, 362,966 in London, 664,197 on Radar Station), standing and crouched; Rudnya has no such floors and a flood fill of 191,045.
"Seen from one place" is all around it, six pictures at each of 61 places; without walls it is what lies near enough. MiB:

| | Vector | London 0.32 | Radar St. | Rudnya 0.69 |
|---|---:|---:|---:|---:|
| All mips of all files, as now | 681 | 1,040 | 611 | 725 |
| Read from any place | 681 | 1,008 | 611 | 725 |
| Seen from one place, median and most | 236, 378 | 354, 482 | 224, 350 | 232, 393 |
| The same with a scope of 4 times | 312, 447 | 516, 716 | 305, 459 | 322, 516 |
| Near one place, walls not counted, median and most | 504, 594 | 614, 702 | 391, 475 | 438, 503 |
| No side over 1,024 | 426 | 538 | 439 | 461 |
| No side over 512 | 113 | 155 | 130 | 124 |

- **There is nothing to leave out unseen.** On three maps the finest mip of every texture is read from somewhere, in London of all but 23 of 697. A list made ahead saves 32 MiB on one map.
- **256 MiB, as the old game allows itself, do not hold what one place shows** in London, nor the fullest places of the other maps. Where the old game keeps to them it shows coarser mips there than the picture asks for.

| Choice | Costs |
|---|---|
| All mips, loaded before the map starts (now) | 611 to 1,040 MiB, and 816 to 1,295 for all that the card holds at 2560x1440 without light. A card of 2 GB has room, one of 1 GB does not. No code, nothing comes in later |
| No side over 1,024, or 512 | 426 to 538 MiB, or 113 to 155. One number at loading. It is seen: whatever is nearer than its texels are coarse |
| By need, from the place | At the best the row "near one place", as a turn or a door must not wait: at the fullest places 87 to 338 MiB less than all. A queue, uploads during play, and WebGPU has no texture whose mips come and go, so each change makes a texture and its bind groups again. Mips come in late, and a map does not start whole |

**Advice:** all mips, and the bound on a texture's side as the player's setting for small cards, never chosen silently. By need only if a card that must be supported holds neither.

### 10.4 Step 5 as built

`Ambient` stands between `Decals` and `Sky`: one triangle, whose light is added in `Light` to what shines by itself, and fog goes over both. `--show ambient` (key `[`) has the diffuse light from all sides on white, without albedo, mirrored part or fog. **Sun and lamps are not there yet,**
so the open is dim by day, and what only a lamp lights is dark.

**The light at a place** (`lib/ambient.wgsl`). First black, or the sky's own light on 0.11e's maps. Then the probes, the widest first, each over the last by its share, and 0.69d's in two tiers, by the sum of their shares. Then the ambient lights: up to a strength of 1 they
turn the light, over 1 they add. At last the change with the height. Only the direction of the mirrored part knows the eye.

- **Four looks from one source:** 0.26g's; 0.11e's weathers (27 projects: other formulas for probes, a light of the sky, no ambient light); the two maps with 0.69d's tiers, whose ambient lights have their numbers packed into one float; London, whose probes in rooms mirror by the
  box's walls. `scene` reads which is which once, and the card gets kinds in each row and no mark of a map.
- **The box's soft edge lies inside it,** and what lies past a box is lit by the next wider one. On Vector's roof and beside the laboratory's cupboards such an end is seen as a line across one surface. That is the data, drawn as it is.
- **A wide ball with a narrow side is lit in its rim alone.** The fade begins at `radius - side - 0.05` and ends at 0.98 of the radius (0x180EEF, 0x180F11). With a radius over 50 times the side the end comes before the beginning, and the shipped program gives 0 inside and rises to 1 in the last
  2 %. This is so for the widest probe of Rudnya (1,003.5 m, side 0.5) and of `v069d_shooting_range` (664.9 m, 0.5), both of our packs. Ours does the same. What those two were to light, all that lies past the boxes, is black: on Rudnya the far hills and the tower. A side over 0.02 of
  the radius in the content would light them. By the program this holds in the old game too; it has not been looked at there.
- **Past every probe there is no light,** as in the game: the far mountains of Vector and Radar Station have the fog's colour alone.
- **Cubes** lie in two arrays, sharp ones with the map's largest side, a smaller one in the lower mips. London's 157 are 942 layers. With them the card holds 18 to 36 MiB more than after step 4: 940 MiB on Vector, 1,317 in London, 835 and 952.
- **Bindings:** 8 textures of 16 and 5 storage buffers of 8. The bake brings 6 and 3.
- **The bake enters at one place,** `share_at` in `ambient.wgsl`: how much of the light gets to a pixel, for the diffuse and for the mirrored part. It returns `NOTHING_AROUND` now, 1 and 1.
- **Sums of 0.11e's maps:** their last program takes sun and light from all sides apart and encodes each before it adds. Step 6 has to keep the two apart there.

**On a graphics card** (RTX 3060 Ti, driver 620.85.02, 2026-12-25): the nine places of step 4 at 2560x1440 without a window, each as the game's picture and as light on white. No error, the same memory as on lavapipe. Against its pictures, in steps of 255:

| | Light on white: equal or 1 step | Over 8 | The game's picture: equal or 1 step | Over 8 | Its blocks of 16 x 16 pixels: median, p99 |
|---|---|---|---|---|---|
| Rooms: Vector, Radar Station, London | 99.0 to 99.9 % | 0.001 to 0.05 % | 70.7 to 97.3 % | 0.02 to 0.4 % | 0.1, 0.4 to 0.7 |
| The place in Rudnya, half open | 86.9 % | 1.4 % | 65.4 % | 2.5 % | 0.3, 3.7 |
| Outdoors, five places | 76.4 to 95.6 % | 0.4 to 5.0 % | 55.1 to 83.9 % | 0.6 to 9.2 % | 0.2 to 0.5, 1.6 to 5.3 |

- The light itself is the same to a step in rooms. The game's picture differs in more pixels than in step 4, when all of it was black: now albedo and roughness are seen, through each maker's own filter. The differences go both ways: in blocks of 16 x 16 pixels little is left of them, and 76 to 93 % of the pixels over
  8 steps have the other picture's colour in a pixel beside them. That it is the filter is likely and has not been isolated.
- The most is on Radar Station's trees, where leaves are cut out by their texture.
- Where a pixel and its neighbours are alike (looked at on white, in the two of Rudnya and the two outdoors of Radar Station), 96.7 to 98.7 % are equal or a step apart and at most 0.02 % over 8. So what differs there are leaves, edges and bumps, not the light.
- No frame has been timed, and the window has not been opened.

**Proven:** shaders.md 6.6. **Not there:** shade, so corners and the undersides of things are lighter than in the game; ground of `Terrain`; the light from all sides on glass (step 9). `lobby_scene/camp_069` is refused since this step: one of its cubes lacks its last byte, for which the game
takes the last texel's.

## 11. For the plan

**Decisions proposed**

| Decision | By |
|---|---|
| Deferred with a thin first pass; one set of light functions for solid and see-through; lights by cells of the world | design |
| WebGPU's default limits, but 1,024 texture layers. `primitive-index` and BC are required features. A browser needs all three, or the index buffer of 2.1 and other probes | design |
| Settings of section 8 | **owner** |
| No reflections from the screen | **owner**; recommended |
| No sun rays at first; later in the fog | **owner**; recommended |
| With #4617 the baked light replaces the probes' diffuse part, scaled so that each room keeps its brightness | **owner**; recommended |

**Rows for "Differences"** beyond proof.md 1.4 (which has occlusion, reflections, sun edge, late things, glass, lamps on glass and particles, exposure):

| Part | What differs |
|---|---|
| Sun shadow | everywhere, not to 120 m. Texels of 4.3; Ultra's finest are gone |
| Sun rays | gone at first; were drawn twice |
| Emission | dimmed by fog |
| Fog on see-through things | by each sheet's own distance |
| Probes | reflections by the probe's box |
| Scene colour | 16-bit float, not R11G11B10: no steps of 1.6 % and 3.1 % |
| Sharpen | once |
| Particles | full size; lit by all lights with their shadows |

Grading and curve are equal, within the limits of shaders.md 6.5. Of a decal the colours and the parameters are; its normal is not, and is not meant to be (10.2).

## 12. Open

| | What | What would settle it |
|---|---|---|
| 1 | Cost of the thin pass and of forward light. No time in this note is of the new renderer | steps 2, 9 and 11, with the limits of 3.4 |
| 2 | Which weak card the renderer must run on | the owner; the players' own reports of their hardware |
| 3 | Whether `primitive_index` is slow enough on players' cards to use the other index buffer | both ways on one map, step 2 |
| 4 | Rules of `Resolve`: never run in any build | step 13 |
| 5 | How many see-through materials need three numbers for T and add light too | the blend modes of the 525 `forward_default` materials |
| 6 | How many lights particles make at once | a count of the library's calls to add a light (cut.md 8.2) in recorded matches |
| 7 | Settled: a decal reads a copy of the normals and writes the mixed one with the blend that all three targets share, alpha over what is there. The game shortens its normal by the strength first, which bends it towards the eye (10.2) | - |
| 8 | Whether hands and gun cast sun or lamp shadows today, and the player's own body | the casters' mask in 0x1750C0 and 0x193AFA for the first person's models |
| 9 | Settled: the sun's direction, `sky_shadows_*` and the fog do not change during a match (cut.md 2b). A still thing's sun shadow is drawn once | - |
| 10 | Texture layers that Vulkan drivers of players' cards allow | the adapter's limits, in the players' reports |
| 11 | Error of a pane reading the grid and not its texels | both, offline, over Vector's 576 panes |
| 12 | Coarse-only bake for cards with little memory | the bake's work: a received share at 20 cm |
| 13 | Time to draw a sun tile, and 16 at a cut | step 6 |
| 14 | Order of glass sheets inside one mesh (Vector's panes and flasks: 612 k triangles in 576 surfaces) | step 9, by eye; then a sort of triangles at preparation |

The counts were made with small scripts over the project, model and material files; they are not in the repository. Placed surfaces, triangles and distinct surfaces agree with scene.md on all four maps.
