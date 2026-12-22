# The frame as a whole: every render feature, its inputs, and how they fit

A review of 2026-12-22, read only: no code changed, nothing built, no game, no capture. It covers
release/next (3af181b5df), the open drafts #4558, #4559, #4561, #4563, #4565, #4571 and #4572, and the
issues #4531 to #4536, #4541 to #4555, #4567, #4569 and #4570. The lane for #4532 (complete motion
data) has no commit yet; it is judged by its issue.

The rule the features are held to (the owner, 2026-12-22): a feature has complete, real inputs for
every pixel it handles, or it is not offered; no second behaviour where data is missing; where a
feature guesses, the engine is fixed to provide the data. The goal is a picture that stays the same
as the camera moves. [render-inputs.md](render-inputs.md) (#4573) lists the features one by one; this
note is about the whole: the frame in draw order, what each pass really reads, where two features
meet, what no lane provides, and an order to put it together.

Tags. **[code]**: read in the source at the place given, by this review (three helper passes read
the occlusion, the forward and the budget code; the lines a conclusion rests on were opened again).
**[note]**: taken from a note or a PR's text, not read again. **[derived]**: arithmetic or reasoning
of this review. Paths are under `srp-026g/` on release/next unless a lane is named
(`ao-bake:` is #4571's branch, `glass:` #4558's).

Kinds of input, used in every table:

| | kind | example |
|---|---|---|
| **E** | exact: this frame's geometry, the surface's own data, a true vector | the depth target, a skinned surface's previous bones |
| **B** | baked from the map | probe cube maps, the occlusion grid, shadow-map caches of static casters |
| **P** | inferred from the picture: neighbours, a threshold, a rule about what a depth step means | "a blocker is 6 to 12 cm thick" |
| **H** | taken from an earlier frame | a history target, the hi-Z answers |

## 1. The frame as it will be

In draw order, with everything listed above merged. "Slot" is the stage's place in
`renderer::execute_stages` ([renderer-026g.md](renderer-026g.md) 1). Target numbers are the engine's
(`$user$position` 9, normal 10, albedo 13, parameters 15, motion 18, AO 20 to 30, accum_diffuse 31,
accum_specular 34, present 52, history 54, generic0 55, generic1 56, lit particles 57).

| slot | pass | reads (kind) | writes | added or changed by |
|---|---|---|---|---|
| before | hi-Z answers (`stage_visibility`) | the depth of the frame before, answers of a query a frame or more old (**H**) [note 5.7] | each object's "hidden" flag | patches 190, 392 (`hiz-travel@6`), #4423, #4432; Occlusion culling Accurate or Fast |
| before | projection jitter | the frame counter (**E**) | the projection | patch 347: eight places with TAA; the stock pair with SMAA T2x and on the 0.11 filmic maps (`v011w_render.rs:717-723`) [code] |
| 0 | sun cascades | casters (**E**; static ones cached, **B** in effect) | the cascade maps | patch 341 |
| 1 | G-buffer | geometry, materials (**E**) | 9, 10, 13, 15, depth-stencil; one-layer glass on odd rows only (`shaders/stock/sm_4_0/gbuffer_pass.ps:233-245`) until #4569 | patches 343 (9 is R32F), 427 (sRGB albedo), 426; packs specular-aa, grass-edges, normal-decode, parallax-near, static-detail |
| 2 | decals | 9, 11 (**E**) | 10, 13, 15 | |
| 3 | distortion offsets | its materials, the depth test (**E**) | `$user$distortion`, its mask | |
| 4 | wetness | the rain's map (**E**) | 10, 15 | wet-gloss@1 |
| 5 | occlusion search | 9 (**E**); what occludes is the front surface only (**P**); the stock temporal filter's history 23, 25, 30 and previous depth 27 (**H**), at Postprocessing High only | 20, 28, then 21, 29 | patches 240, 425; ao-contact@5, horizon-ao@8, ssao-filter@4; #4559 on the 0.11 maps. With #4571's tip on a map with a grid: **not drawn**, its targets cleared (`ao-bake: client-patches/rust/patches/src/baked_ao.rs:108-118`) [code] |
| 6 | ambient: volumes, probes, ambient lights | probe cubes (**B**); 21 inside the probe program, for diffuse and specular (`shaders/sm_4_0/environment_probe_lighting.ps:298, 312, 327, 334`) [code] | 31, 34 | patches 190, 203 (probe tiers) |
| 6 | occlusion applied | 21; with #4571 the grid (**B**, R8 3D at texture slot 40), read at the pixel's world place from 9 and 10 | 31 multiplied | #4571: `min(21, grid)` (`ao-bake: shaders/sm_4_0/apply_ssao_and_hba.ps:79-88`) [code] |
| 7 | local lights | 9, 10, 15 (**E**), shadow maps (**E**), 29 for the lights' direction term (**P**; `shaders/sm_4_0/point_light_accumulator.ps:96-101`) [code] | 31, 34 | light-skip, light-range, light-direction, light-products, shadow-steps, point-light-faces |
| 9 | the sun's shadow on the screen | cascades (**E**); with Sun contact shadows a 25 cm march in 9 (**P**) | 8 | sun-shadow@3 |
| 10 | sky tables, dome | weather (**E**) | 55 | |
| 11 | composition | 13, 15, 31, 34, 8, 29 (the sun's direction term) | 55 | composition-view, rain-composition |
| 11 | opaque reflections, Lighting High | this frame's 55 and a depth pyramid of 9 (**P**: only what the screen holds) [note 6.1] | 55, 56; the pyramid in 38 and 40 to 44 (the bloom's targets, filled again later) | stock with ssr-hits@1; Reflections option: patch 440, smooth-reflections@5 |
| 12 | fog on geometry, sun rays | 9 (**E**) | 55 | per-map fog packs |
| 13 | forward sky | | 55 | |
| 14 | water | a copy of 55, 9, the reflection result, a probe (**P** for the reflection) | 55 | water packs |
| 15 | forward: emission, forward models, glass base, tracers | 9 for the depth test (**E**) | 55; glass: two RG32F layer targets with each pane's view depth and opacity (**E**; `client-patches/rust/patches/src/vostok/panes.rs:214-221`) [code]. **No depth, no vector** | patches 385, 386, 433; forward-glass@3; #4558 (vostok-glass@4); #4569 for every one-layer glass; #4544 would move the emission before slot 12 |
| 16 | forward lighting | cascades with 4 taps (**E**); point and spot lights **without shadows**, no other light type (`shaders/stock/sm_4_0/forward_lighting.ps:176-187`) [code]; one probe at full weight, or with patch 445 the ambient stage's list (**B**) | 55 | patch 445 (#4558) |
| 17 | rain | its shadow map (**E**) | 55 | |
| 18 | particles before the distortion | 9 for the soft edge (**E**); order by one point an emitter | 55 | patch 429 |
| 19 | one-layer resolve, then the distortion | 13's alpha, 55; the offsets | 55 by way of 56, every frame, glass or not [code, exe 0x1AE3FD..0x1AE4B5, helper pass] | vostok-glass@3 (rows rebuilt from rows around them, **P**; `shaders/sm_4_0/olta_blend.ps:62-123`); #4572 takes distortion-behind@2 out. After #4569 the resolve has nothing to do and still runs |
| 20 | particles; the lit ones composited | 57 at half size, upsampled by 9 | 55 | particle-upsample@1, lit-subuv@2, particle-shadow@2, patches 431, 432; #4570 (runs in depth order) |
| 21 | fog volumes | 9 clips the segment | 55 | |
| 22 | first person, forward | | 55 | patch 386 |
| 23a | object motion | skinned: previous bones (**E**); moved models: previous transform (**E**); first person: zero with the flag (patch 215). **Only above Postprocessing Minimal** (0x1B2334) [note 10]. Nothing for grass, particles, glass, water | 18 | #4532 |
| 23b | luminance, eye adaptation | 55; its own last value (**H**, by design) | | eye-adaptation@1, filmic-meter@1, patch 437 |
| 23c | bloom | 55, unresolved and jittered | 38 to 51, 39 | bloom-combine@1, Wide bloom (patch 350); #4542 |
| 23d | sight marks | drawn again here, after the bloom's combine [note 9.2] | 55 | patch 386 |
| 23e | tone curve, grading, depth of field, vignette | 55, 39, 9 | 56 | post-blend@2, Tone mapping |
| 23f | FXAA, or SMAA's three passes | 56; SMAA also 9 | 55, then gamma-encoded into 13 | patch 439, smaa@4, fxaa packs |
| 23g | temporal resolve (TAA, upscale, SMAA T2x, or the 0.11 twin) | 13 now; 54 (**H**), whose alpha holds a 6-bit depth code and state bits; 9 (**E**); 18; with #4572 the distortion's offsets | 52, copied to 54 | patch 347, temporal-aa@25 (@26 with #4572), temporal-upscale@4 (@5), smaa@4 (@5 with #4561) |
| 23h | motion blur | 52, 9, 18 | 52 | #4541 |
| 23i | last pass: aberration, sharpen, grain | 52 | 52 | overdose-view@2; #4550 |
| 23j | present | 52 | the back buffer; at 125 and 150 % a cubic downscale | patches 428 (HDR), render scale |
| after | interface, console | | the back buffer | #4565 |

Three things in this table decide most of what follows.

1. **The temporal resolve is the last but three passes** (23g): after bloom, exposure, the tone
   curve and grading, on 8-bit gamma-encoded colour. Everything before it works on one jittered
   sample a pixel. [note 10.1; code `shaders/sm_4_0/temporal_antialiasing.ps:262-265`]
2. **Everything drawn in slots 14 to 22 leaves the depth and the motion target as they were**:
   glass, water, particles, the distortion, fog volumes, sight marks. Each later pass that moves or
   blurs a pixel by its depth takes the surface behind. [code, the programs output colour only]
3. **The occlusion stage feeds three later readers**, not one: the ambient diffuse (slot 6), the
   probes' diffuse and specular (slot 6), and the direction term of the sun and the local lights
   (slots 7 and 11, from target 29). [code, lines in the table]

## 2. Each feature against the rule

"After" means with every draft and lane above merged as it stands today.

### 2.1 The temporal resolves

There are four, and one menu choice can mean three of them: "TAA" is the accumulating resolve on
native maps, the stock-like two-sample twin on the 0.11 filmic maps, and the upscale at 85 and 67 %
on both (`client-patches/rust/patches/src/v011w_render.rs:717-723, 762-773`) [code].

| resolve | exact inputs | still inferred, after | second behaviour, after |
|---|---|---|---|
| TAA, accumulating (`shaders/sm_4_0/temporal_antialiasing.ps`) | the static world's reprojection from 9 and the two views; vectors of skinned and moved models | a zero vector means "stood still" or "has no vector": `untracked_mesh`, `:92-96`, decided by a depth of 1 m (`loose_mesh`, `:98-103`); the previous depth is a code of six steps a doubling, matched within 0.8 of a step, about a tenth of the depth (`:270-274, 296-302`), taken from the resolved picture and not from a frame; a layer without depth or motion is recognized by colour (`:606-622, 664-672`); thin detail by a three-state counter in the history's alpha (`:560-591`); a sight mark by brightness over 0.5 inside a projected bound (`:378, 405`); a camera cut by a jump over 2 m or 30 degrees (`client-patches/rust/patches/src/taa_accumulate.rs:70-83`) | no history: the frame sampled along its luminance contour (`:430-438`); no object vectors below Postprocessing above Minimal: camera only (`:89`) |
| upscale 85 and 67 % (`temporal_upscale.ps`) | the same | the same, and motion of what has no vector from colour gradients of the two frames (`:183-225`); the sky "parts as the farthest would" (`:92`) | pixels never sampled are interpolated: that is the method |
| SMAA T2x (`smaa.ps:118-189`) | the same reprojection | nothing is tested: half of the frame before wherever the motion is under 1 % of the screen (`:186-188`), no previous depth, no bound | #4561: no history within 1.25 near planes of the eye, the first person told by its depth |
| the 0.11 twin (`shaders/v011w/temporal_antialiasing.ps`) | the same | as SMAA T2x | none |

#4572 gives the first two a real input (the distortion's own offsets) and leaves the last two as
they are. #4561 changes only SMAA T2x. So after the drafts, no two resolves handle the same case the
same way. None of them meets the rule: what makes one sound is the data of 4.1, which #4532 names in
part and nothing has built.

### 2.2 Occlusion

| feature | exact inputs | still inferred, after | second behaviour, after |
|---|---|---|---|
| contact AO, SSDO, the stock hemisphere, the 0.11 pass | the depth at each tap | that directions with no tap are open, and a blocker's thickness (`shaders/sm_4_0/ssao_contact.ps:162, 168-177`); the screen's edge texel continued (`:173-174`); half of SSDO's normal from depth (`ssdo.ps:67-72`) | the stock temporal filter runs at Postprocessing High only; camera-only reprojection, a fixed 9 cm test, so a moving thing takes another point's history or none [helper pass, `shaders/stock/sm_4_0/temporal_mask.ps:36-45`] |
| Horizon AO (option) | the same | 85 % of a thin blocker's shade on one read behind it (`horizon_ao.ps:206-214`); which of two glass layers a row is, from steps of 1/z (`:56-80`); the first person by depth under 1.25 near planes (`:142-143`) | stops at the frame's edge (`:176-180`); silently the other AO on the 0.11 maps, on maps with a negative radius, and with filtering off (`client-patches/rust/patches/src/ao_contact.rs:295`) |
| baked occlusion (#4571) | the grid, for static geometry (**B**) | nothing for what it holds | a pixel of something not in the bake reads the air cell beside it and gets no contact or self shade: nothing marks it (`ao-bake: shaders/sm_4_0/apply_ssao_and_hba.ps:53-56`); outside the box the grid fades to open over 2 m (`:84-86`) and, at the tip, nothing else shades there; no grid for the map: the screen-space stage as before (`ao-bake: .../baked_ao.rs:13-14`); the gun reads the cells at the eye |

The bake's reach is "closed within 1 m, open from 2 m" (`ao-bake: crates/ao-bake/src/bake.rs:74-99`),
in cells of 0.25 to 0.31 m. That is the scale of the screen-space radius it replaces (0.6 to 1.25 m),
not a larger one: shade under a roof 4 m up is still only the probes' (#4554).

### 2.3 Glass

| feature | exact inputs | still inferred, after | second behaviour, after |
|---|---|---|---|
| one-layer glass in the G-buffer | which rows are glass (13's alpha) | the rows the stipple dropped: `olta_blend.ps:62-123`, `horizon_ao.ps:56-80`, `smaa.ps:41-50`, `v011w/motion_blur.ps:20-33` | goes with #4569, and these four rules with it |
| forward glass (patch 433, #4558, #4569) | its geometry, the cascades, the probes, up to four layers in depth order | nothing in its own draw | lamps light it through walls (no shadow read) and box, capsule, sphere and plane-spot lights not at all (`stock/sm_4_0/forward_lighting.ps:176-187`); the stock tile takes one probe at full weight where the ambient stage blends several, the bricks take the list (two lighting models for one feature); past four layers the middle panes do not dim (`shaders/sm_4_0/glass_layers.ps:28-37`); past 16 probes on a surface, or 7 later ones in a pass, some are dropped (`glass: client-patches/rust/patches/src/pane_probes.rs:24-27, 103-113`); no probe reaches it: no ambient light at all; holes: no forward program has the alpha test (`shaders/forward_glass_pack.py:45-46` refuses such a material) |

The lamps' shadow maps exist and the deferred accumulators read them; the forward program does not.
By the rule that is data to provide, not a thing to give up (#4575).

### 2.4 The rest

| feature | still inferred, after | second behaviour, after |
|---|---|---|
| reflections on opaque surfaces: stock at Lighting High (for everyone on the High and Ultra presets) and the Reflections option | what is off screen or hidden is not in the frame | a ray that misses keeps the probe, a hit fades toward the four edges [note 6.1]: two sources at one surface, their border moving with the view |
| water | its reflection from the screen | the same |
| Sun contact shadows (option) | a blocker's thickness, blockers off screen [note, render-inputs.md] | fades 12 to 24 m from the eye |
| hi-Z culling | an older frame's depth | Accurate bounds an answer by the camera's step; Fast does not |
| motion blur | forward layers move with the surface behind | first person exempt by its flag; flags exist only when 23a ran |
| SMAA 1x, FXAA | the edge's place inside the pixel, from the staircase | none; needs no other frame |
| lit particles | three quarters of the pixels, placed by depth (`resolve_particles.ps:31-48`); point and spot lights without shadows (`stock/sm_4_0/offscreen_particle_lighting.ps:205-244`) | a flat-depth branch (`resolve_particles.ps:40-43`) |
| particle order | interpenetrating emitters ordered by one point each | #4570 keeps that |
| the distortion beside the gun | nothing after #4572: the stock program leaves a pixel unbent where the bend would read the gun | that band is the stated limit |
| render scale | | a scale whose targets cannot be made draws at the window's size until the targets are made again (`client-patches/rust/patches/src/hud_options/render_size.rs:71-75, 240`); 85 and 67 % wait for TAA |
| sun shadows | | past the last cascade everything is lit (#4555) |
| probes | sphere probes and smart boxes reflect a sky at infinity (#4546) | |

### 2.5 Features that will not meet the rule after the in-flight work

- **All four temporal resolves**, until the data of 4.1 exists and the resolves are rewritten on it.
  The upscale never fully: it interpolates.
- **Screen-space occlusion at any reach** (contact AO, SSDO, Horizon AO): one surface a pixel.
  Bounded, not cured, by keeping it to things that are not in the bake.
- **Screen-space reflections**, the stock ones at Lighting High included, and the water's.
- **Sun contact shadows** (and #4534, the same for lamps).
- **Hi-Z culling, Fast.**
- **Forward glass**, until its lights are complete (2.3) and the later passes know a pane is there (3.1).
- **Baked occlusion for anything that moves**, until a pixel says what it belongs to (4.3).
- **Proposed and not sound as written:** #4533 (indirect light from the screen) and #4531 where it
  filters over frames: both stand on 4.1 and on the frame's edge.

## 3. How they fit together

Each conflict has a short name for the report and the order in 5.

### 3.1 Forward glass against the depth the other passes read

- **Occlusion (slot 5)** runs before the glass and sees the room: right for the room, nothing for
  the pane. Consistent.
- **GLASS-TEMPORAL (a gap between two lanes, #4577).** At a pane's pixels the resolve moves the picture by
  the room's depth. The pane's own light (its highlight, its probe reflection, its texture) is at the
  pane's depth and moves otherwise when the camera translates. TAA then keeps or drops the history by
  colour (`temporal_antialiasing.ps:664-672`), the upscale by colour gradients, SMAA T2x and the 0.11
  twin average it in. #4569 lists "the temporal AA moves a brick's pixels by the room's depth" among
  what it gives up; #4532's list of missing motion (particles, grass, the first person) has no glass
  and no water. Each lane leaves it to the other. With #4569 this is every window on every map.
  The data exists: patch 433's layer targets hold the nearest and farthest pane's view depth for each
  pixel, exact (`glass_layers.ps:20-37`, `vostok/panes.rs:293-325`). Nothing hands them to the
  post-process.
- **Motion blur and depth of field** blur a pane as the room behind it.
- **GLASS-PARTICLES.** Particles are drawn after the glass and tested against the room's depth: smoke
  behind a pane draws over the pane undimmed (stated in #4569). Fog volumes end at the room.
- **RESOLVE-19.** Slot 19 draws the one-layer resolve over the whole frame every frame and feeds the
  distortion from its output. After #4569 it is a full-screen copy that does nothing, until an exe
  patch removes it; #4569 does not list one.
- **GLASS-BAKE (#4580).** The bake leaves out a material that has no G-buffer stage and takes every other one
  as solid or cut-out (`ao-bake: crates/ao-bake/src/scene.rs:153-169`); it does not read `use_olta`.
  One-layer glass has a G-buffer stage. So every window that is one-layer glass today is a wall in
  the grid [derived from that code; no grid was opened to confirm]. After #4569's edit list the same
  windows have no G-buffer stage and a new bake leaves them out. The two maps baked so far were baked
  before either glass change. The grids have to be baked after the glass materials are final, and
  again whenever one changes.

### 3.2 What is drawn after the temporal resolve; bloom, motion blur and the render scale

- **Bloom, exposure, depth of field and the tone curve run before the resolve**, on one jittered
  sample a pixel at the scene's size. A thin bright thing is in the bloom of some frames and not of
  others; the resolve averages that afterwards, in 8-bit gamma. A converged pixel stays within 5
  levels of its mean [note 10.1]. This order is the engine's and no lane changes it; any feature
  that wants a steady HDR input (#4542's threshold, #4531) does not get one from TAA.
- **SHARPEN-STACK (a double count).** In series on one picture: TAA's own sharpen (0.75 still, up to
  2 moving; `temporal_antialiasing.ps:46-47, 680-687`), the last pass's per-weather sharpen (0.9 to
  1.5; [note 10.3]), and at 125 and 150 % the present pass's cubic with negative lobes
  (`present.ps:23-30`); with FXAA its pre-sharpen instead of the first. Each was tuned alone.
  #4550 changes the middle one.
- **Motion blur** runs after the resolve, on the resolved picture, with the unresolved frame's
  depth and vectors: at 85 and 67 % those are smaller than the picture, and jittered.
- **Sight marks** are drawn before the resolve, so the resolve needs their bounds and a brightness
  test (2.1). Drawn after 23g they would need neither; a trial of that showed nothing on screen and
  was not followed up [note 9.2].
- **DISTORTION-FOUR.** #4572's rule "no history under a bend" is in two of the four resolves.
- **Render scale.** 125 and 150 % run every pass, the history included, at the scene's size. 85 and
  67 % exist with TAA only; with any other choice the scene is drawn at 100 % and the menu dims the
  row (#4482). Defined.
- The interface, the console (#4565), the grain and the aberration are after the resolve. Right.

### 3.3 The baked occlusion against the lights, the probes and forward-lit surfaces

- **BAKE-STAGE-OFF (#4580).** At #4571's tip (2259d09f48) a map with a grid does not draw the occlusion
  stage at all. Its three readers (1, point 3) then get:
  - ambient diffuse: the grid. As meant.
  - probes: target 21 cleared to open, so the probes' specular has no occlusion any more
    (`environment_probe_lighting.ps:298, 312-334`); their diffuse gets the grid through slot 6.
  - the sun's and the lamps' direction term (SSDO, Ambient occlusion Ultra): target 29's clear
    value, whatever it is ([renderer-026g.md](renderer-026g.md) 5.6 calls that colour not resolved).
  - anything that moves: no contact shade and no shade on itself.
  - the Ambient occlusion row and Horizon AO: no effect; the grid shades with the row at Off.
  The lane's note, its README row, the PR's text and the owner's test build describe the version
  before ("the darker of the two", half the radius, `srp_baked_ao wide`). The pack row
  `baked-ao@1` has the older program's digest. [code and helper pass]
- **The open direction (the lane's next step).** A baked direction can replace SSDO's term soundly
  for static geometry. It must not multiply a light that already has a shadow map: the sun and the
  shadowed lamps have their occlusion exactly. For those it is a double count; it belongs on the
  ambient light and on lamps without shadows.
- **BAKE-FORWARD (#4575).** Glass, particles and water read no occlusion today and none after #4571. The
  grid is the first occlusion a forward program could read at all (it is indexed by world place, not
  by the screen). #4569 gives up "AO on the glass"; #4567 says the grid "does not cover glass". The
  bricks' program uses a constant in its place (`glass: shaders/sm_4_0/vostok_glass.h:161`).
- **BAKE-0.11.** #4559 changes the 0.11 maps' own occlusion pass; on the two maps that have a grid
  that pass is no longer drawn.
- **Sky occlusion (#4554)** over the bake would shade twice inside 2 m of a roof and alone beyond it.
- **A switch-off frame.** One flag, a frame late, shared by all scenes (`ao-bake: .../baked_ao.rs:102-118`):
  switching the grid off with the temporal filter on reads a history that was not updated meanwhile.

### 3.4 Video memory

No number here was measured by this review. The engine's own count of its target table is 371 MiB at
2560x1440 [note 1.1], 105.5 bytes a scene pixel; the totals below scale that [derived], add target
18's 4 bytes and, when scaled, the scene's depth (4), and at 85 and 67 % the window-size targets.

| window | 67 % | 85 % | 100 % | 125 % | 150 % | glass layers add (16 bytes a scene pixel) |
|---|---:|---:|---:|---:|---:|---|
| 1920x1080 | 117 | 175 | 217 | 351 | 505 | 15 to 71 |
| 2560x1440 | 209 | 310 | 385 | 624 | 898 | 25 to 127 |

MiB. Further: a grid 24 to 48 MiB (one loaded); HDR output about 48 MiB at 1080p; shadow maps and
hi-Z not established.

- **VRAM-UNCOUNTED (#4574).** The 256 MiB match budget and the lobby's 192 MiB count only the texture slots
  patch 182 makes (`client-patches/rust/patches/src/texture_pool.rs:81, 94`). Render targets, the
  layer targets and the grid count against nothing. Nothing compares any total with the card: the
  video budget is read against two thresholds for texture sizes only [note, client_patch.md].
- At an Apply of the render scale the old and the new targets exist together for one call
  (385 + 898 MiB at 1440p from 100 to 150 %) [note 10.1].
- The layer targets are made at the first glass in view and kept to the end of the session
  (`forward_layers.rs:46-55, 106-108`). #4569's "32 MiB at 1080p, 56 at 1440p" is the 100 % figure;
  at 150 % it is 71 and 127. With #4569 nearly every map has glass.
- A target that cannot be made: the render scale goes to the window's size (2.4); for the layer
  targets and the grid, see their lanes (a failed grid means the screen-space stage).
- The worst defined combination (1440p, 150 %, glass, HDR, a grid): about 1.16 GiB of targets, next
  to about 1.3 GiB of texture slots and pools [derived].

### 3.5 The engine's fixed limits

| limit | holds | used on release/next | the lanes add | state |
|---|---:|---|---|---|
| used constants of a program | 32 | fullest 30 | #4558: 16 and 19 in its two programs; #4571: 3 in one | per program; #4558's first version had 42 and stopped the game at load |
| texture slots of a program's list | 64 | | #4571: slot 40; #4572: a fifth on the temporal pass | a program naming slot 125 stopped the game (ao-bake note); patch 433's slots 126 and 127 are bound past the engine's list, their declarations spliced in after reflection (`forward_glass_pack.py:110-121`) |
| registered bindings | 32 | 22 | #4558: 2 | 24 |
| constant hosts | 512 | 237 stock names and 11 | #4558: 8 to 10; #4571: 3 | far |
| techniques of an effect | 32 | bloom 19 | none | far |
| the arena | 0x450000, our own number | fill not established | three lanes add Rust | **ARENA**: known only at a combined link; raise on purpose |
| patch numbers | | to 441 | 445 (#4558), 446 (#4571) | no clash |
| pack versions | | | temporal-aa@26 and temporal-upscale@5 (#4572), smaa@5 (#4561), vostok-glass@4 (#4558), v011e-radar-fog@23 (#4559), baked-ao@1 (#4571) | no version taken twice |

Shared hook sites, in order (the build refuses two hooks with one order):
`stage_lights.constructed` forward_effects 0, light_products 1, shadow_steps 2, then pane_probes 3
(#4558) and baked_ao 9 (#4571); `specular.bound` specular_aa 0, pane_probes 1 (#4558);
`level_loading.ui` music 1, texture_pool 2 (#4563). No two lanes add or change the same site. #4572
adds `temporal.inputs` between two of v011w_render's sites; #4565 two sites in `renderer::render`.

**STALE-BASES.** #4558, #4559, #4561, #4563 and #4565 are two or three commits behind release/next
and still contain #4422 and #4530, which were taken out. `release/content.tsv`'s last rows are
edited by three lanes (#4572 deletes one, #4558 edits the next, #4571 appends). The owner's test
tree is none of these sums: it is on revision 111 with other patch numbers and older packs.

### 3.6 The settings

Defined and shown by the menu (`SrpNeeds`): Horizon AO needs Ambient occlusion High or Ultra;
Reflections needs Lighting High; Motion blur needs Postprocessing above Minimal or a temporal
choice; 85 and 67 % need TAA.

Not shown, each a second behaviour:

| name | combination | what is drawn |
|---|---|---|
| **MINIMAL-VECTORS** (#4581) | TAA or SMAA T2x with Postprocessing Minimal | no object motion is drawn, the resolve is camera-only, moving players trail. TAA is the default and no preset changes it; the Minimum preset sets Postprocessing Minimal |
| | Ambient occlusion with Postprocessing below High | the occlusion's temporal filter is off, the spatial one draws |
| | TAA on a 0.11 filmic map | the two-sample twin, not the accumulating resolve |
| | Horizon AO on a 0.11 map, on a map with a negative radius, or with filtering off | the other AO |
| | Wide bloom on a 0.11 filmic map | nothing |
| | baked occlusion on a map with a grid | the Ambient occlusion row, Horizon AO and SSDO do nothing (3.3) |
| | baked occlusion on a map without a grid | the screen-space stage, as if the feature were not there |

Combinations that make no sense together once the above is in: Horizon AO with a grid (it was the
large reach the grid replaces); Sun contact shadows with a finer first cascade (#4535);
the Reflections option before the probes are right (#4546), since its misses show the probe.

## 4. What is missing for the whole to be sound

### 4.1 For the temporal passes

| input | who has it today | what would supply it | lane |
|---|---|---|---|
| the previous frame's depth, as a target | nobody: TAA keeps a 6-bit code of it, the occlusion filter its own copy at Postprocessing High | keep target 9 of the frame before (4 bytes a scene pixel: 8 MiB at 1080p, 32 at 1440p and 150 %) | #4578; not in #4532's list |
| a vector for grass and trees in the wind | nobody | the wind evaluated at the previous `scene_time` in the motion pass: every grass batch drawn again | #4532 (comment) |
| the first person's vector through its own projection | zero with a flag | its previous transform through the weapon's projection | #4532 (comment) |
| where a forward layer covers the pixel: glass, water, particles, the distortion, sight marks | the distortion's offsets (#4572, two resolves); glass's depth in patch 433's targets, bound to nothing later | one coverage target written by those draws, or the existing targets bound to the temporal pass; the rule then is exact: no history where a layer is and the layer and the surface behind moved apart | particles: #4532 (comment); glass and water: #4577 |
| object motion whatever the Postprocessing row says | gated at 0x1B2334 | draw 23a whenever a temporal choice is on | #4581 |
| a camera cut | a threshold of 2 m or 30 degrees | the game's own events (spawn, spectator switch, teleport) | none |

### 4.2 A linear history

The history is 8-bit and gamma-encoded, with its alpha spent on codes. A previous-depth target frees
the alpha's depth code; it does not move the resolve before the tone curve. Nothing proposes that, and
with the engine's post-process order it is a large change. Stated as a limit.

### 4.3 What a pixel belongs to

No target says what a pixel is. Three passes tell the first person by depth, each its own way:
under 1.25 near planes (`horizon_ao.ps:142`, and #4561's SMAA resolve), and a zero vector within 1 m
(`temporal_antialiasing.ps:98-103`); the grid's shader does not tell it at all. Moving models are
flagged only in target 18, only when 23a ran. Nothing tells "in the bake" from "not in the bake",
which the stitch (contact shade for moving things only) needs for every pixel.

What could hold it: the albedo's alpha is 1 on everything but one-layer glass
([renderer-026g.md](renderer-026g.md) 3.5), so it is free on every pixel once #4569 is in; or bits of
the stencil, whose written value has not been read. The G-buffer stage knows at each draw whether
the model is the first person's, skinned, moved, or a static visual. One class a pixel (static
visual, moving model, first person) would replace the three depth rules, give the stitch its mask,
give motion blur what #4541 asks, and hold without the post-process. #4579.

### 4.4 For the occlusion (#4580)

- The class of 4.3.
- The direction term of the sun and the lamps and the probes' specular occlusion, when the
  screen-space stage is off (3.3): a baked direction, or a stated "none".
- Shade under roofs beyond 2 m: a wider bake level, or #4554; nothing in flight.
- Glass final before the grids are baked (3.1).

### 4.5 For forward-lit surfaces (#4575)

- The lamps' shadow maps and the missing light types in the forward lighting program.
- One probe rule for every forward glass (patch 445's list for the stock tile too).
- The grid, read by world place.
- Fog once: the forward base and every forward light and probe pass each add the fog and scale by
  (1 - fog) (`stock/sm_4_0/forward_base.ps:78-81`, `forward_probe_lighting.ps:147-151`,
  `forward_lighting.ps:205-208`); the bricks' programs split it by the probes' shares instead.
  #4328 has the particle side of this.

### 4.6 Features with no sound version

- **Reflections of what is off screen or hidden.** Nothing in a frame holds it. The only source that
  exists everywhere is the probes (**B**), made to fit their rooms by #4546. Real-time ray tracing
  was dropped. So the screen-space reflections, the stock ones included, either stay as a documented
  exception or go; nothing can complete them (#4576).
- **The scene behind the first person** (the distortion's band beside the gun): the world there is
  never drawn. #4572's answer (unbent) is the sound one.
- **Pixels a lower render scale never sampled.**
- **Contact shade from the depth alone.** Soundly only where the blocker's geometry is known: the
  bake for static things, the characters' own capsules or shadow maps for moving ones. Not proposed.

## 5. An order of integration

Each step leaves a build he can play, and changes one thing he can judge. Until step 5, judge with
SMAA 1x or anti-aliasing off (no other frame in the picture) and Extra effects off.

| step | what goes in | needs | what he can judge |
|---|---|---|---|
| 0 | rebase the five stale lanes; one combined link (arena); #4563, #4564, #4565 | nothing | textures at their size, the lobby after a match, the console at a scale. No picture logic changes |
| 1 | #4572 | 0 | anomalies under each anti-aliasing choice; the band beside the gun is the stated limit |
| 2 | glass: #4558, then #4569 with the alpha-tested programs, one probe rule, lamp shadows and all light types, and the exe patch for slot 19; then delete the four stipple rules, `olta_blend`, `olta-coverage` and patch 426 | 0 | every map's glass, still and moving, with nothing temporal on. From here the depth holds one surface a pixel everywhere |
| 3 | the pixel class (4.3) | 2 (the albedo's alpha is free) | a console view of the classes: the gun, players, doors, the map |
| 4 | baked occlusion: grids of every map baked after step 2; the Ambient occlusion row's meaning with a grid decided; the lights' direction term and the probes' specular settled (3.3); first person by its class | 2, 3 | corners, ceilings and furniture while walking, on every map; the same view with the grid on and off |
| 5 | motion data as data, no resolve changed: the previous depth, grass and first-person vectors, the coverage of forward layers, object motion at every Postprocessing level, cuts from events | 2, 3 | console views of the vectors and the coverage: every pixel that moves has one or is marked |
| 6 | the resolves on that data, the simplest first: SMAA T2x, then TAA (the inferences of 2.1 deleted), then the upscale | 5 | each choice in motion: grass, smoke, glass, the gun, players. One rule in all of them |
| 7 | the stitch: contact shade for the classes that are not in the bake, its history on step 5's data; Horizon AO retired or kept to that | 3, 4, 5 | players, doors and props near walls |
| 8 | what stands on the above: motion blur by class (#4541), the probes' shape (#4546) and then the decision on screen-space reflections, #4535 and then Sun contact shadows out, #4531 and #4533 only if they pass the rule | 6 | each alone |

Independent of the order (no input shared with a lane): #4544 (emission before the fog; it also puts
lamps into the reflections), #4542, #4545, #4548, #4549, #4550 (mind the sharpen stack), #4552,
#4555, #4536. #4570 (particle runs) touches slots 18 to 20 and is easier after step 2.

## 6. Where this differs from render-inputs.md

- **A previous depth is not there.** The code in TAA's history alpha is about a tenth of the depth
  wide and comes from the resolved picture; the occlusion's copy exists at Postprocessing High only.
  It is a missing input (4.1), not an existing one.
- **Nothing says which surface a pixel is.** The first person "by its depth" is three different
  rules in three passes (4.3).
- **Forward glass is sound as a draw and not yet as a part of the frame**: its lamps have no
  shadows, some lights do not reach it, and every later pass takes the room's depth (2.3, 3.1). The
  data for each of these exists in the engine.
- **A reflection that keeps the probe where its ray misses does not meet the rule**; it is the
  second behaviour the rule names. The stock reflections at Lighting High do the same for everyone
  on the High and Ultra presets and are in no list.
- **The grid is not a larger scale** than the occlusion it replaces (2.2), and at the lane's tip it
  takes away more than it adds (3.3).
- **The standing default was not judged**: TAA on the Minimal preset draws no object motion (3.6).
