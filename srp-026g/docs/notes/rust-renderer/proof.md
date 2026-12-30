# Proving the new renderer's picture

How we show that the picture is right, and the tools for it. This is the renderer's part of the
`verify-port` skill. The renderer's class in the plan is "free": any design, judged by what the player sees.
"Looks about the same" is no proof, and "the same bits" is the wrong goal. The middle:

1. **Everything that is not meant to differ is held to the original, stage by stage, within the original's own steps.**
2. **Everything that is meant to differ has a switch and a row.** With all of these switched off, point 1 applies to the
   whole frame. Each is then switched on alone and its size measured.
3. **Stability and "nothing depends on the camera" are absolute tests of our own renderer.** The original fails some of
   them, so it is not the answer there, only the bar that must be beaten.

State: a design, but for 1.6, which is built and holds our raster to rays. Nothing has been compared with the game's picture yet. The numbers of section 3.2 were computed on 2026-12-23 from pictures that already existed;
the other measurements are quoted with their source. Limits are proposals, set before any result of the new renderer
exists. Addresses are of the 0.26g executable, "RN" is [renderer-026g.md](../renderer-026g.md).

## 0. What went wrong until now

Four faults that a person saw before any number did. The design has to catch each.

| Fault | Why nobody saw it | What catches it here |
|---|---|---|
| Our build lost 7 % of the colour in dark parts | Pictures were judged by "share of points that differ". A made-up loss of 7 % in the dark half changes the mean colour difference by 0.000 (3.1) | Colour strength as a number of its own, for the dark and the light half (3) |
| Those two sets of pictures had different settings: ours `srp_tone_mapping filmic`, the released game the classic curve (their `poses.json`) | The settings were written down and never compared | The tool refuses two sets with different settings (2.4) |
| Changes that were each right alone were bad together, and in motion | Still pictures, one feature at a time | Paths (4), and the whole frame with everything on (1.4) |
| On ported maps every fire was too bright (Fort's torch: luma 44.0, its original 28.8), from one factor of 3 in the engine's particle light (0x14F30A, RN's last section) | It looked like one torch's setting | Each light group is a stage with a signed ratio (1.2); the same ratio at many places is a factor, not a setting |

## 1. What must match, and how closely

### 1.1 Two ways to compare

- **Fed.** One of our passes gets the original's recorded inputs, and its output is compared with the original's. Errors do not add
  up, so the result names the pass at fault. Rule 14 makes it cheap: a pass declares what it reads, and the tool host binds
  recorded targets in their place.
- **Free.** Our renderer draws the map from the game's files with the recorded camera. This is what a player sees. The first stage in
  frame order that is over its limit is the address of the fault.

Fed comes first when a pass is written, free when the frame is put together. Both use the same files and the same tool.

### 1.2 The stages and their limits

HDR targets of the original are R11G11B10 (RN 1.1): red and green step by up to 1/64 (1.6 %), blue by up to 1/32 (3.1 %). "Two steps" is
3.1 % and 6.3 %. A tighter limit than the original's own steps would measure its rounding.

| Stage | After slot | Compared | Limit | Why this limit |
|---|---|---|---|---|
| Depth | 4 (target 9) | Linear view depth, metres | 0.1 % for 99.9 % of the pixels that show the same surface | The same triangles and matrices. All light is rebuilt from it |
| Silhouette | 4 | Pixels that show another surface (depth apart by more than 2 %) | 0.1 % of the picture, only along edges, no connected group over 4 pixels | A group is a missing, moved or wrongly culled thing. Cut-out leaves are counted apart, by coverage of 8 x 8 blocks, 2 % |
| Normal | 4 (10) | Angle after decoding, in world space | median 0.2°, p99 1.5° | The same texture data. A swapped channel or a wrong mip gives many degrees |
| Albedo, material parameters | 4 (13, 15) | Steps of 8 bits, each channel | 1 step for 99 %, 3 for 99.9 % away from edges | Authored colour must arrive unchanged. This is where a lost sRGB decode shows |
| Ambient light | 6 (31, 34) | Linear light, ratio | median of every 8 x 8 block within 1.5 %, p99 of pixels within two steps | The largest part of indoor light. A tint here is what "dusty" looks like |
| Lamps | 7 less 6 | Linear light, ratio, diffuse and specular apart | as ambient; the picture's sum within 1 % | A missing lamp, wrong falloff or doubled face is a block far over the limit |
| Lamp shadows | 7, fed | Lit or not, by area | outside the filter's width equal; inside see 1.4 | Place of a shadow is the map's, softness is ours |
| Sun shadow | 9 (8) | Mask above or below 0.5 | border moved by at most one texel of its cascade: 1, 2.9, 7.3, 23 cm | The original's border is not known better than that (RN 4.5) |
| Composed light | 11 (55) | Linear, ratio; and colour ratios r/g, b/g | blocks 1.5 %, colour ratios 1 % | Exposure is not in it yet, so colour here cannot be confused with brightness |
| Fog | 12 (55) | The part added by fog | blocks 2 % | Decides how far away a player is still seen |
| Glass, water, emission, forward light | 15, 16 | Linear, inside the pixels they touch | blocks 3 % where no row says otherwise | Many of these are meant to differ (1.4) |
| Particles | 20, less 16 | Light and dimming summed over the effect's box, over 64 frames | mean 5 %, its curve over time: same peak frame ± 2 | Random spawn: single pixels cannot match |
| First person | 22 | Silhouette, normal, light inside it | as the world's; sights' centre within 0.5 pixel | Aim: the picture must show where the bullet goes |
| Exposure | 23 | Adapted luminance, one number | 1 % | Moves the whole picture. See 1.3 |
| Tone curve, grading, sharpening, gamma | 23, fed | The last picture, steps of 8 bits | 1 step for 99.9 % | Pure arithmetic on the same input |
| Final picture | 23 (52) | Section 3's numbers | section 3.3 | What the player sees |

Notes for whoever writes it:

- Target 13 is used again in the post-process, so the G-buffer is read after slot 4 and not at the end of the frame.
- After slot 6, targets 31 and 34 hold ambient light only; slot 7 adds the lamps with ONE/ONE. The difference of the two dumps is the
  lamps.
- With reflections on, the lamps' specular goes to target 7. Dumps are made with reflections off.
- A lamp's diffuse term does not depend on the eye, its specular term does (RN 4.4). This is what makes 4.3 possible.
- The tone curve's exponential is `exp2`: `stock/sm_4_0/complex_post_process_blend.ps`, whose 12 programs rebuild byte for byte.
  RN 10 had it as `exp`, the name of the instruction. Taken for the natural one, the curve is wrong by a factor of 1.44 in the exponent.

### 1.3 Formulas

Rule 28: each formula in WGSL is held to the original program on the same input. This needs no game and no map.

- The original side is the shipped program itself, run by a small off-screen Direct3D 11 runner that draws one full-screen pass from a
  file of constants, textures and samplers and returns the raw result. We have one (used for the shader review, not in the
  repository).
- Our side is the WGSL function in a pass of the same size, on the same constants and textures, in a 32-bit float target.
- Inputs: 1. recorded stages of real places; 2. a grid over each argument's range with its ends (N·L 0 and 1, roughness 0
  and 1, distance 0 and the range); 3. random ones. A failing input is shrunk to one pixel.
- Limit: 0.1 % of the value or 1e-6, whichever is more, both read back as 32-bit floats. The shipped programs are shader model 4, where `half` is a full float, so there is
  no rounding to excuse more.
- Programs: point and spot light with and without shadow, plane and box spots, sun, probe with its box and smart falloff, ambient light,
  ambient volume, fog, sky, emission, tone curve with grading, bloom threshold, material programs by switch set.

Where players already have a program of ours in place of the shipped one, the answer is the released program. `verify-port` says so:
"the 0.26g executable, as we ship it".

### 1.4 What is meant to differ

Each needs a row in the plan's "Differences" and a switch. The table lists what is known today, not what has been decided.

| Part | The original | Why it cannot stay | Measure for the row |
|---|---|---|---|
| Ambient occlusion | Worked out from the screen | Rule 3. On Vector the shade on one and the same point changes by 0.031 in the mean and 0.065 at p90 over eight frames, 6 cm to the side (captures of 2026-12-21, #4508) | Share of light kept in the dark half, the part that goes black, the spread of 4.3 |
| Reflections of the scene | Traced through the screen | Rule 3: nothing where the thing leaves the screen | Specular light by block, places with water and floors |
| Sun shadow's edge | Texels of 1, 2.9, 7.3 and 23 cm by distance from the eye. The shipped filter's dither, drawn anew at each step, is already gone in the released game (patch 341) | Rules 3, 4: the edge changes where one cascade ends | Width of the edge in cm at five distances |
| Casters left out by size on the screen, last cascade's end | A shadow comes or goes with distance | Rule 4 | Steps in time on a path (4.2) |
| Hidden things answered a frame late | Things appear a moment late at a corner | Rule 4 | The same |
| One-layer glass | Drawn on every second row, one layer only (RN 9.3) | Rule 4 | Still and motion at the glass places |
| Lamps without shadows on glass and particles | No shadow there | Rule 1 | Light on the pane, by block |
| Lamps' shadow start | Up to 9.4 cm off the surface | Light where the lamp does not reach (RN 4.4) | m² lit in full shade, as in RN's table |
| Order of more than 16 probes | Not stable | Rule 4 | None: ours has one order. State it |
| Anti-aliasing | On 8-bit colour after the tone curve | Input for a steady picture is not there | Section 4 |
| Exposure | Depends on what is on the screen and on what was seen before | **Open: the owner decides** (11) | Adapted luminance along a path |

### 1.5 With all of them on

The stages show that nothing else changed. They do not show that the sum is good. So the last comparison is always the final
picture, the released game with a player's default settings against ours with every feature on, still and moving, at the owner's fault
places. Rows are measured both ways: alone against "all off", and taken out of "all on".

### 1.6 Our own raster, held to rays

Built: `renderer/still-proof`, run by hand (it needs a game folder and lavapipe, and refuses any other driver). Before our depth is compared with the game's, and before light is built on it, it must be the depth of the map itself.
A plain caster on the processor, in 64-bit numbers, goes over the same `scene` and shares with the renderer only that and each model's level: axes, projection, the front of a triangle and holes are worked out once more. For each pixel it
lists every surface that the ray meets or passes by less than a pixel, with its distance to the nearest edge. A pixel is right if what the thin pass wrote there is the nearest of them.

| Held | Limit | Four maps, 16 cameras, 1280x720, 14.7 M pixels |
|---|---|---|
| Still model and side | the same, but where an edge passes within half a pixel | 0 wrong. The farthest edge that had to be moved: 0.013 of a pixel; 13 pixels over a card's own step of 1/256 |
| Depth | what a card's steps can change, counted (below) | 0 wrong. 27 pixels off by over 0.1 % of their depth, the most 3.1 % |
| The view `still`; the materials pass | the colour of the still model that the thin pass has; there where that is | 0 wrong |
| Albedo | between the least and the most of the texels under the pixel, at the mips that its size allows | 0 of 13.1 M outside. The ranges are 40 to 115 steps of 255 wide |
| Normal, where one normal map or none makes it | the same, as an angle | 0 of 7.4 M outside. The ranges are 9 to 44 degrees wide |
| Every texture through its real binding | the first and last 256 x 256 texels of each mip, to 1.5/255 and 0.03 of the block's ends (Direct3D's own rule for BC1 to BC3 is 1/255 and 0.03) | 2,164 textures, 32,003 squares, 0 wrong |

- **The bound of a depth** is the sum of: the surface's slope times 1/256 of a pixel; 2^-21 of the largest coordinate, for the additions on the way to view space; and what 24 bits leave of a long thin triangle's plane. The last one was missing at first,
  and 23 pixels on London and Rudnya were over by up to 1.9 times. The cause is lavapipe's: it cuts a triangle at the picture's border and works out each piece's plane in 32 bits, so of a piece 600 pixels long and a fifth of one wide 12 bits
  are left. The term is worked out for each pixel from the pieces that can lie there, not fitted. With it the bound is over 0.1 % at 223 to 4,296 of a picture's 921,600 pixels, and at 29,519 at one place on Vector.
- **What was changed after the first run:** that term; the slope's term, which had been cut off too early on a surface seen edge-on (one pixel); the texel's bound, from Direct3D's rule to the one step and a half that lavapipe's decoder rounds away by its source; and the normal's range, whose farthest direction is not always at a corner. The
  half pixel stands as it was set.
- **What it does not say.** A hole that the card's filter decides (0.3 to 37 % of the pixels, leaves mostly) counts for neither side: there the picture's surface must be one that the ray meets, but it may be the wrong one of two. The wide ranges of albedo
  and normal find a wrong texture and a wrong axis, not a wrong last bit; the formulas themselves are held by `shader-proof`, and the mips by the squares of texels.

**Decals.** The same pass, worked out for each pixel in 64-bit numbers from the box, the angle, the texels under the footprint and the surface's own range: every decal in its turn, over what the one before left. Albedo and normal must lie between the least and the most of
that. Each pixel is worked out three more times, as a wrong renderer would have it, and counted where its colour lies outside of the wrong one: these counts say how much the proof can see.

| Map | Pixels under a decal, colour and normal | Outside | Of those, seen as another than bare | ...than in the reversed order | ...than upside down | ...than painted on all in front and behind |
|---|---|---|---|---|---|---|
| London, 4 cameras | 140,627 and 134,526 | 0 | 111,195 at one | 356 | 16,142 | 693 |
| Radar Station, 4 cameras | 143,349 and 2 | 0 | 15,318 at one | 929 | 19,805 | 0 |

Vector and Rudnya have 0 pixels outside too, but only 780 and 324 of them under a decal.

**Broken on purpose,** in London: with the decals drawn in the reversed order 407 pixels are outside, and with them painted on what lies in front of and behind their boxes 533. These are few, as few decals lie over each other and few boxes end in the air. So the order is
held by a test in `scene` on made-up rows as well: it fails with the decals in the file's order and with the priorities turned round. The one for the sun fails with it a quarter further or under the ground.

**Broken on purpose,** on Vector, four cameras:

| Break | Caught at |
|---|---|
| Counter-clockwise fronts | 83 % of the pixels |
| The view's turn transposed | 91 % |
| `first_vertex` + 1; the first index + 1; the instance - 1 | 74 %; 68 %; 42 % |
| The projection moved by a quarter of a pixel | 55 % |
| The nearest surface loses | 82 % |
| Every level of a model drawn at once | 2 %, where the levels differ |
| The bytes of a direction read as x, y, z | 50 % of the normals; no pixel of the thin pass, as it should be |
| Textures uploaded from their second mip on | 5,947 of the 7,469 squares of texels, and no pixel: the ranges of albedo and normal do not see it |
| Fronts of mirrored models turned | **not caught:** none of the maps has one (scene.md, open 8) |
| A target left out of what a pass reads | naga refuses the program and names the target (test in `frame`); a read that nobody writes is a `PlanError` |

## 2. The reference

### 2.1 What we have

| Tool | Gives | Serves | Does not |
|---|---|---|---|
| `scripts/capture/capture.py`, patch 176 (`capture.md`) | Camera poses and paths in the shipped game, without a player; one camera step a frame; each frame's eye, look and jitter in a table | Cameras, final pictures, motion of the original | Only the final 8-bit picture. No people, no weapon |
| Its `clock` line (branch `feat/capture-clock`, not merged) | Wind and other scene time stepped by frame | Without it plants differ between any two runs | |
| resource-porter's `render-compare` | Targets in their own formats before and after the ambient stage and at the start of the post-process; first draw of each pass family with constants and inputs | Its decoders, its region masks, its page | Only the pinned stock executable; refuses one with patch 176. Its recordings are gone |
| `render-compare/fidelity` | FLIP maps, sunlit and shade regions, checks that the camera was the asked one, poses spread over a map | Pose choice, FLIP as a second opinion | Final pictures and a few stages |
| Off-screen Direct3D 11 runner | Any original program on given inputs | 1.3 | Records nothing |
| `shaders/recover.py`, `families.tsv`, `*_proof.py`, `lights.sh` | Sources that rebuild byte for byte; proof that two DXBC programs are equal | Reading the formulas | Do not read WGSL |
| RenderDoc through DXVK (RN 11) | Every draw of one frame | Finding a single fault | Needed a patched build that is no longer on disk; by hand |

**The gap:** cameras and stages come from two tools that exclude each other. No tool gives both from the shipped game.

### 2.2 The smallest addition: a `stages` line in patch 176

After a pose has settled (or on each frame of a burst that asks for it), the patch copies the targets of 1.2 and the frame's constants to files.
Everything it needs is there already:

- **Place to stand.** `renderer::execute_stages` (0x13BCA0) runs the slots in one loop. A hook after each slot's stage exists at
  0x13BEB0 (6 bytes): EBX is the slot just done, in the vector at renderer+150h, EDI the renderer. The row is `glass_layer.stage_done`
  in the `sites_026g.tsv` of the current combined tree; it is not on `main` yet and has to come along, under a neutral name.
- **The targets.** Table at context+119Ch, entries of A0h bytes, the render target's pointer at +98h (`get_rt` 0x11C1D0). The field is in
  `fields_026g.tsv` on `main`.
- **The copy.** `vostok/back_buffer.rs` on `main` already makes a staging texture, copies, maps and unmaps it. It accepts formats of four bytes for
  colour pictures. It needs R11G11B10, R16G16F, R32F, R8, R8G8 and R16G16B16A16F as raw rows.
- **Memory.** One target at a time, rows written straight from the mapping to the file. A 2560 x 1440 target of 4 bytes is 14.7 MB of address space
  for that moment.

What it writes per place:

| File | From | Bytes a pixel |
|---|---|---:|
| `depth`, `normal`, `albedo`, `parameters` | 9, 10, 13, 15 after slot 4 | 16 |
| `ambient_diffuse`, `ambient_specular` | 31, 34 after slot 6 | 8 |
| `lit_diffuse`, `lit_specular` | 31, 34 after slot 7 | 8 |
| `sun` | 8 after slot 9 | 2 |
| `composed`, `fogged`, `forward`, `particles`, `first_person` | 55 after slots 11, 12, 16, 20, 22 | 20 |
| `final` | The picture patch 176 saves now | 4 |
| `frame.tsv` | View, projection, jitter (context+4F58h and neighbours), scene time (+4140h), frame time (+413Ch), environment (scene_view+118h), visible lamps (+14CDCh), probes (+16CF4h), ambient lights (+1CD24h), volumes (+1BD18h), adapted luminance | |

58 bytes a pixel: 214 MB a place at 2560 x 1440. 12 places are 2.6 GB, 60 places 12.8 GB, before packing.

The written projection matters by itself: an earlier study had to fit the capture's projection from turns and found it 4:3 on a 16:9
picture.

**It must not change the picture.** Proof: the same poses with and without the line, final pictures equal within the noise of 3.2.

### 2.3 The second addition: people and a weapon

Patch 176 draws a map with nobody in it (`capture.md`, "Not covered"). First person, characters and crowds need the renderer's
commands of a real frame. The adapter in the old game reads that stream anyway. So: a recorded frame is the
**commands and the stages of the same frame**, from a local replay with bots. Until the adapter exists, characters and the weapon are "not proven", and
the report says so.

### 2.4 Taken once and kept

The reference is recorded once per released revision that we choose, and not again for each check. A folder a place, one manifest:

```
exe, content patches: revision and SHA-256      map id and its name
settings: every r_* and srp_* line              picture size, render scale, field of view
clock step and start, frame number of the still path file and its SHA-256
recorder's version                              second recording: yes, with its folder
```

- The tool compares the manifests before the pictures. **Any difference that the caller did not name is an error,** not a note.
- Two sets of settings. `stages`: render scale 100, anti-aliasing, ambient occlusion, reflections and motion blur off, clock fixed. `player`: a new
  player's defaults; final pictures and paths only.
- Each place is recorded twice, in two runs of the game. The second is the noise (3.2).
- It lies outside the repository (size, and it is the game's art). The repository holds the pose and path files, the manifests with hashes, the
  limits and the numbers of each accepted comparison.
- Our renderer writes the same folder. The tool knows nothing of who wrote which. Built of it: `viewer --stages <folder>` writes depth, surface, light, albedo, normal and parameters as the card has them, and `frame.tsv` with their formats, the view
  and the projection. The manifest comes with the tool.

## 3. The compare tool

`stage-diff <reference> <ours> [--second <reference 2>] [--fed]`: one Rust program among the renderer's hosts. The file format is a small crate
shared with the map viewer that writes it. Numbers go to a table, the page is static HTML.

### 3.1 What it measures on a final picture

The picture is averaged to 640 x 360 in linear light, then turned into Oklab, so that a shimmering leaf does not decide and equal steps look about
equal. `L` is lightness, `C` colour strength. The dark half are the points below the reference's median lightness. Edges are taken at full size. Every number
keeps its sign.

| Number | Meaning | A player says |
|---|---|---|
| `dL dark`, `dL light` | Mean change of lightness in each half | "too dark", "washed out" |
| `C dark`, `C light` | Colour strength against the reference | "dusty", "not saturated" |
| `hue` | Mean shift of the colour's direction (a and b), each half | "blue", "yellow" |
| `contrast dark` | Spread of `L` in small tiles that are all dark, median of the ratio | "flat", "I can't see them in the corner" |
| `black` | Share of the picture below L 0.17, change | "black holes" |
| `edges kept`, `sharpness` | Edges found again within a pixel; mean Laplacian, ratio | "soapy" |
| `p99` | The largest colour differences | A thing missing or added |

Why several: a single number hides what matters. We made faults on purpose in a picture of the released game (Vector, the hall):

| Fault put in | dL dark | C dark | C/L light | contrast | sharpness | edges | mean difference | p99 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Light x 1.03 | +0.004 | 1.028 | 0.995 | 1.034 | 1.006 | 1.000 | 0.004 | 0.007 |
| Dark half 7 % greyer | 0.000 | **0.962** | 0.997 | 1.000 | 1.001 | 1.000 | **0.000** | 0.003 |
| All 3 % greyer | 0.000 | 0.986 | 0.974 | 1.000 | 1.000 | 1.000 | 0.001 | 0.003 |
| Red x 0.97 | -0.001 | 1.035 | 1.004 | 0.989 | 0.999 | 0.999 | 0.002 | 0.004 |
| Haze: +0.002 of white | +0.010 | 0.929 | 0.957 | 0.914 | 0.968 | 0.988 | 0.008 | 0.018 |
| Blurred | 0.000 | 0.992 | 0.996 | 0.986 | **0.430** | **0.738** | 0.002 | 0.008 |
| Moved by 1 pixel | 0.000 | 1.003 | 0.999 | 1.002 | 1.000 | **1.000** | 0.006 | 0.033 |

Read from it:

- The mean difference is blind to lost colour. It is not a pass mark. FLIP is kept as a second opinion, for the map, not as a verdict.
- Haze and lost colour both lower `C`. Only haze raises `dL dark` and lowers the contrast. So the two causes of "dusty" are told apart.
- A red loss shows as *more* colour. `hue` is needed beside `C`.
- A shift by one pixel passes every number but p99. It is caught by the silhouette of 1.2, not here.
- Oklab's `C` moves by about half of what linear light does (7 % gives 3.8 %). Always say which one a percentage is of.

### 3.2 The noise

The released game and a build of ours, each shot twice on Vector. `C`, contrast: ratio of the second to the first.

| | dL dark | C dark | contrast | edges kept | p99 |
|---|---:|---:|---:|---:|---:|
| Same game, twice, hall and duct (nothing moves) | 0.000 | 1.000 to 1.001 | 1.000 | 0.993 to 0.995 | 0.005 |
| Same game, twice, ivy and bushes | up to 0.001 | 0.998 to 1.008 | 0.996 to 1.000 | 0.84 to 0.96 | 0.07 to 0.19 |
| Released game, two runs, hall and duct | **-0.005, +0.010** | 0.982, 0.988 | 1.011, 0.978 | 0.993, 0.991 | 0.009, 0.014 |
| Our build, two runs, hall and duct | 0.000 | 1.001 | 0.999 to 1.000 | 0.994, 0.993 | 0.005 |

- Colour and contrast are steady even among moving leaves. So plants are no excuse for them. Edges and p99 mean nothing there without a fixed
  clock.
- Between two runs of the released game the **whole** picture moved: duct +0.0102 at L 0.20 and +0.0042 at L 0.73. That is a change of
  exposure. The places had been visited in another order. So exposure is compared as a number of its own, and all else with the
  reference's exposure put into our post-process.

### 3.3 Limits on the final picture

| Number | Limit | From |
|---|---|---|
| `dL dark`, `dL light` | 0.005 | Twice the noise in one game among plants is 0.004; 3 % of light is 0.004 |
| `C dark`, `C light` | ± 2 % | Noise 0.8 % |
| `hue` | 0.002 in a and b | To be confirmed by the noise of the first two recordings, before ours is looked at |
| `contrast dark` | ± 3 % | Noise 0.4 % |
| `black` | + 0.2 % of the picture | Noise 0.0 % |
| `edges kept` | noise - 1 % | |
| `sharpness` | ± 5 % | Noise 4 % among plants, 1 % elsewhere |

A place fails if one number is over. **No mean over places decides.** In today's build one room of Vector lost colour (laboratory, 0.93) and the next
gained (control room, 1.05); their mean says 0.99.

### 3.4 Tried on today's build

The released game against the current test build, dark half's `C`, by map:

| Map | Places | Over ± 2 % | Range |
|---|---:|---:|---|
| Vector | 11 | 9 | 0.84 (ivy) to 1.05 (control room) |
| Vostok Radar Station 0.11, evening | 7 | 0 | 0.98 to 1.01 |
| Vostok Radar Station 0.11, day | 7 | 1 | 0.99 to 1.05 (cabin) |

Two things the first number had not said:

- The **light** half lost colour too, in three rooms of Vector: colour against lightness 0.92 in the hall, 0.91 in the laboratory, 0.94 in the control
  room (noise under 0.01).
- The loss is on Vector only. The Radar's weathers bring their own filmic curve, so both sets drew it there. On Vector ours was set to the
  filmic curve and the released game drew the classic one. The two curves differ in just this. The same light through both, at
  the same shown lightness, with the blue shift at 5 and 20: filmic keeps 0.81 to 1.06 of the classic's colour at L 0.25 to 0.5 (mostly 0.86
  to 0.92), and 0.99 to 1.02 at L 0.7. So a part of "dusty" can be this setting. Not settled: the shot of our build with
  `srp_tone_mapping classic` has not been taken, and Vector's own blue shift was not looked up.

### 3.5 The page

Made for a judgement in half a minute, in the look of the site's own pages.

1. One line: "3 of 12 places over a limit. First: Vector, laboratory, at **ambient light**, 4 % less red."
2. A row a place, worst first (number divided by its limit). Each number beside its noise, coloured only when over.
3. Click: before and after under one drag line; below it signed maps, one a number (darker or lighter, greyer or stronger), and the strip of stages with the first
   bad one marked.
4. Paths: a 10-frame strip of the worst spot, and the curve of flicker by frame with the original's.
5. A button "accept as a difference" writes the row's text for the plan. It does not write the plan.

## 4. Motion

### 4.1 How it runs

A path is a list of cameras by frame, with the clock's step. No player, no time: frame n is the same in every run. The viewer writes, for each
frame, the shown picture, the depth, the motion of each pixel and an id of what is drawn there. It knows them exactly, so no optical flow has to
be guessed. For the original, the pictures and depth come from 2.2, once.

For the viewer a **true picture** of each frame is also drawn: the same frame, 64 samples a pixel, no history. What differs from it is our error;
what changes in it is the world.

### 4.2 What is measured

| Fault | Measure | Limit |
|---|---|---|
| Flicker | For each surface point seen in two frames: change of (shown - true) from one to the next. RMS, by class: thin things, plants, walls | 0.5 of 255 on walls; for thin things and plants below the released game on the same path |
| Crawling edges | The same, on pixels at a depth step: the share of the nearer surface shown against its true share | 0.07 RMS (what our last anti-aliasing reached on made-up edges at 1.4 and 5.3 pixels a frame, RN 10.1) |
| Popping | A connected group of 64 pixels or more whose lightness steps by over 0.02 in one frame, the camera's motion taken out, in the **true** picture | None. Each is listed with frame and thing |
| Ghosting | Shown - true where a thing left within the last 8 frames | 0.02 of L after 2 frames, nothing after 8 |
| Lost sharpness | Mean Laplacian of shown against true, standing and moving | 0.8 moving, 0.95 standing. (Now, against no anti-aliasing: 0.74 to 0.98 walking, RN 10.1) |
| Standing still | Two frames a whole jitter cycle apart, clock stopped | 1 step of 255, everywhere |

The worst frame and the worst spot count, not the mean. Bars to beat, luma levels a frame, on a walk past distant handrails on School:
6.26 without anti-aliasing, 2.14 with `temporal-aa@7`; plants 8.70 and 4.22 (RN 10.1). The released version is a later one and is measured
again with the reference.

### 4.3 The same point gives the same light

Rule 3 as a test. Take the **light arriving on a surface**: ambient, lamps and sun, diffuse part, before albedo, highlights, fog and
exposure, in 32-bit float. For a fixed point of the world it must not change with the camera.

1. A first view gives points: every 16th pixel in both directions, away from depth steps, static surfaces only. At 1280 x 720 this is 3,600. Each is kept
   as a place in the world.
2. The same points from other cameras, one kind of change at a time:

   | Series | Cameras | Finds |
   |---|---|---|
   | Turn | yaw ± 40° by 5°, pitch ± 20° | Screen-space terms, shades fixed to the screen |
   | Step back | 1, 2, 4, 8 m along the look | Levels of detail in light, cascade changes |
   | Aside | ± 1 m by 0.25 m | Terms from what hides what |
   | Leaves the screen | The nearest big thing just inside, then just outside | Occluders and reflections lost at the edge |
   | Aim and size | Field of view 90 and 30, render scale 67 and 150 | Terms counted in pixels |

3. A point counts in a view when the depth there equals its distance within 0.2 % and its four texels lie on one surface.
4. Per point: (largest - smallest) / mean over the views. Reported: p50, p99, the largest, with the place of the worst and a map.

| Pass | Limit |
|---|---|
| A. Normal maps off | 0.2 % for every point outside shadow edges. The light is then a function of place alone |
| B. Normal maps on, mean over a 10 cm patch | 1 % at equal distance, 3 % over the step-back series (texture mips) |
| C. Shadow edges | The edge's place within 1 texel; its width may follow distance only if a row says so |

**Can it fail?** Yes, and we have the numbers: the released game under it. Ambient occlusion's factor per point over eight frames, 6 cm to
the side: change 0.031 in the mean, 0.065 at p90, where the method's noise was 0.02. The three breaks to make in ours: multiply by a factor of the screen's
depth; choose a light's detail by pixels; shade by the distance from the screen's centre (the old vignette: 0.78 to 1.31 on the same points, RN 10).

**And by construction.** A light pass can only be given `OwnPixel<Depth>`, `OwnPixel<Normal>` and the like: a binding that WGSL code can
load at its own pixel only. A pass that wants a whole target has to ask for `WholeTarget<T>`, and the list of passes that do is short and
reviewed: anti-aliasing, bloom, exposure, distortion, water. Then the test guards what types cannot see.

### 4.4 What a player must be able to see

Brightness and colour as such are in 3. Beyond them, for frames with people (needs 2.3): for each character, lightness and colour of its rim, 4 pixels inside,
against the ground 4 pixels outside. The median contrast over all characters may not fall below the released game's by more than 5 %, and no
single one that was above 0.05 in L may fall below it. Reported by distance (0 to 15, 15 to 40, over 40 m) and by dark and light ground. It is a
floor, not a goal: more is not automatically better.

## 5. Differences

The plan's columns stay; two are added, `Switch` and `Accepted`. "How much" holds the measure, the place, the original's value, ours and the
noise.

| Part | What differs | How much | Why | Switch | Since | Accepted |
|---|---|---|---|---|---|---|
| Ambient occlusion | Baked from the map's triangles, not worked out from the screen | Vector, laboratory, dark half: 0.55 of the unshaded light, original about 0.70. 2 % of the picture goes black. Per point from other views: ours 0, original 0.031 mean and 0.065 p90 | Rule 3; the original's shade moves with the camera | `ao` | not shipped | **No.** The owner, 2026-12-23, picked it over two others, but it must not be dusty |

This example is today's bake in the old renderer, taken because its numbers exist ("ours 0" follows from its data, a grid read by world
place; it was not measured by 4.3).

Who accepts:

| The row | Accepted by |
|---|---|
| Over a limit of 3.3 or 4.2 at any place: a player can see it | The owner, on the page and then in the game |
| Over a limit of 1.2 only: cannot be seen, can be measured | The reviewer who has not written it |
| No number, no switch, or no "why" | Nobody. It is a bug |

Never the author of the change, and never by raising a limit. A limit changes in a commit of its own, with the reason, before the next comparison.
An accepted row's numbers become the expected value: the next run fails when it grows as well as when it vanishes.

## 6. Places and paths

### 6.1 Every day: about a minute

12 places, 2 paths, one view test. Three maps, because loading a map is the largest part of the time.

| Map | Place | Eye; look | For |
|---|---|---|---|
| Vector, day (135) | Laboratory | (75.242, 22.263, -6.653); yaw 120.2 | Dark room, colour |
| | Hall, duct, ivy, yard | poses of the 25-place set | Nothing moves; metal; plants; outdoors |
| | Glass floor | (58.4, 20.76, -14.9); yaw 287 | The owner's fault place |
| Vostok Radar Station 0.11, evening (273) | One lamp, consoles, windows | poses of the 25-place set | A single light; emission; glass |
| London 0.32, rain (276 to 278) | Street, far view, interior | To be chosen by the spread of spawn points, then kept | Wet ground, fog, distance |

- Path 1: Vector, 96 frames, a walk from the hall to the yard. From dark to light, near things.
- Path 2: London, 96 frames, a slow turn over distant railings.
- View test: laboratory and yard, pass A and B.

The 25-place set (11 on Vector, 7 and 7 on the Radar) exists as a pose file for `capture.py`, with today's pictures. The file has to be moved into the
repository; the pictures stay out.

The minute is a target, not a measurement: the new renderer's map loading does not exist yet. If it is missed, the maps are run in turn, one a day; the
measures are not made coarser.

### 6.2 Before a release

| What | Which |
|---|---|
| Maps | The three above, Rudnya 0.69, Vostok Radar Station 0.69 (258, 259), School, Cologne, Tarakanovsky Fort, London 0.42 evening (297) |
| Weathers | Day, evening, rain, and one with fog; each map at least one, London all three |
| Places | The 25; the owner's fault places (glass at Tarakanovsky Fort, rebar on Cologne, School's railings and posters, London 0.42's corridor, the Radar's lockers, door frame, jeep); 5 spread poses on every other map |
| Sweep | 100 spread poses a map, final picture and missing-thing check only: finds the lamp or model nobody has looked at |
| Paths | 10: walk, sprint, strafe, turn, aim in and out, stairs, a door, along a fence, through plants, up to glass |
| People and weapon | A recorded fight: 1, 5 and 20 characters in view; weapon at the hip, aimed through irons and scope, reloading; muzzle flash, smoke, anomalies |

The owner's fault places never leave the list. A place where a new fault is reported joins it.

## 7. Without the game

The 64-bit map viewer, given the game's files and the recorded reference:

| Check | Viewer alone | Needs |
|---|---|---|
| Formulas (1.3) | yes | the original programs, a Direct3D 11 device |
| Depth, silhouettes, normals, materials | yes | the reference |
| Lamps, ambient, sun, fog, exposure, tone curve, free and fed | yes | the reference |
| Same light from every view (4.3) | yes | nothing: no reference at all |
| Flicker, popping, ghosting (4.2) | yes | nothing; the original's numbers as the bar |
| Doors, broken lamps, anomalies at rest | yes, in their first state | |
| Characters, weapon, particles in a fight | yes, once 2.3 has recorded the commands | the adapter |
| The commands are read correctly, nothing is dropped | no | the old game with the adapter |
| Interface over the picture, sights against bullets | no | the old game |
| Address space, delay, frame time beside the simulation | no | the old 32-bit game |
| "Feels right" | no | the owner, playing |

So the daily check needs no game and no Windows program. The game runs for the reference (once a revision) and for the last three rows.

## 8. Speed and memory, only the plan

Not to be run now. The owner decides when; timings need a quiet machine.

| What | How | Judged by |
|---|---|---|
| Frame time | Processor and graphics card apart, every frame, card times by pass from timestamps. The same recorded paths and fights in both renderers | **Worst frame, worst ten, p99.9, p99; then the median.** Never a mean alone |
| Hitches | A frame over twice the median of its second: number, what was loaded, made or first seen in it | None that the original does not have |
| Work not allowed in a frame | Counters: allocations, new buffers, textures, bind groups, pipelines. In debug builds one is an error | 0 after loading (rules 18, 19) |
| Map loading | Time to the first whole picture, pipelines built, cache warm and cold | Not longer than now |
| Video memory by kind | The `gpu` crate makes every object, so each carries its kind: textures, geometry, targets, shadow maps, baked light. Beside it the driver's own total for the process; the rest is shown as "not accounted" | Budget by kind. Today's targets: 371 MiB at 2560 x 1440 (RN 1.1) |
| Address space in the 32-bit game | A walk over the process's regions: free in all, largest free block, by owner. At fixed events: lobby, map loaded, 5 minutes in, back in the lobby, third map | Not less free than with the old renderer, at every event; largest block above all |
| Delay | Time from input to the picture that shows it | No measurable growth |

Both renderers run in the same session, in turn, A B B A, so that a warm machine does not decide. The recorder itself is measured first: on and off.

## 9. Can the proof fail?

Each measure is broken once on purpose before it is believed. Done today, on pictures: the table in 3.1. To do as each part is built:

| Break | Must be caught by, at |
|---|---|
| One lamp left out; one lamp twice | Lamps, its blocks |
| Falloff power + 5 % | Formula test, and lamps |
| sRGB decode left out for one texture kind | Albedo |
| Normal's green channel turned | Normal |
| One model not drawn; one moved by 1 cm | Silhouette |
| Exposure + 2 % | Exposure alone; all else stays under its limit |
| `exp` for `exp2` | Tone curve, fed |
| A different setting in one manifest | The tool refuses |
| History never dropped; jitter without its inverse | Ghosting; standing still |
| A level of detail switched on a path | Popping, with frame and thing |
| Light multiplied by a factor of screen depth | View test A |

### The report

`verify-port`'s block, with these lines for the renderer:

```
Part:       <pass or whole frame>, class free, commit <hash>, on main: yes/no
Original:   026g-rev<n>, <exe hash>, content <hash>, settings <stages|player>
Levels:     1 formulas <n of n programs, inputs>   5 stages fed <n of n>, free <n of n places>,
            paths <n>, worst frame <place, number>; view test A <p99, max>, B <p99, max>
Differences: <rows on, accepted / waiting>
Not proven: <people, weapon, weathers not recorded, ...>
Broken on purpose: <what was changed, caught by>
Faults of the original kept: <list>
```

## 10. Order of work

1. The `stages` line, with the clock; the reference for the 12 places, twice. Its noise fixes the limits still open in 3.3.
2. `stage-diff` and the page, tried on reference against second reference, then on the breaks.
3. Formula tests, one with each WGSL light as it is written.
4. Fed comparisons, pass by pass. Then free.
5. View test and paths as soon as the viewer draws light.
6. Commands and stages of one frame, with the adapter: people, weapon, particles.

Steps 1 and 2 do not need a line of the new renderer. They also serve the old one from the day they exist.

## 11. Open

| What | What would settle it |
|---|---|
| May exposure depend on what is on the screen, as it does now? A wall gets lighter or darker as one turns, against rule 3's wording | The owner's word. Proposal: keep the authors' exposure range and speed, meter from the place and not from the screen, and write the row; until then as the original |
| Whether Vector's lost colour is the filmic setting | One round of our build with `srp_tone_mapping classic` |
| Why the released game's exposure differs between two runs, and ours not | Adapted luminance in the dump, the same places in two orders |
| Whether the hook at 0x13BEB0 can carry copies without changing timing of what follows | The same poses with and without the line |
| Whether particles stand still with the clock line. It steps context+4140h; the frame's own time is context+413Ch | A burst of a fire with the clock, taken twice |
| What a second instance of the game's random spawn does to particle sums (the 5 % of 1.2) | The noise of the first recordings |
| Poses in London 0.32 | The spread of spawn points, then a look |
| Size of the stages when packed; time to load a map in the viewer; cost of the 64-sample picture | The first ones made |
| A recorded fight whose twenty characters are in view | Going through local replays with bots |
