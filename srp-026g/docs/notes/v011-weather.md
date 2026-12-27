# Vostok Radar Station 0.11e day, evening and rain

[Chemical Plant v0.11](chemical-v011.md) uses the same evening and rain
environments and renderer profiles with its own plant probes.

## Building and comparing Vostok

The level 13 day remains a layout source. Its nine lobby choices retire with
the Chemical Plant daylight update. Level 33 has the three 0.11e projects. Close Combat
already uses 250, so the three Research configs use 704–706.

| Mode | Day | Evening | Rain |
| --- | ---: | ---: | ---: |
| Protective Device | 286 | 272 | 274 |
| Team Deathmatch | 287 | 273 | 275 |
| Research | 704 | 705 | 706 |
| Free for All | 512 | 513 | 514 |
| Blackout | 515 | 516 | 517 |
| Freeze Tag | 454 | 455 | 456 |
| Artifact Hunt | 354 | 355 | 356 |
| Catch the Artifact | 649 | 699 | 700 |
| Arms Race | 701 | 702 | 703 |

### Source packs and iteration

- Keep the private source packs named in `release/content.tsv`. The assets and server
  projects need conversion only if the maps themselves change. To recover the inputs,
  use resource-porter's `ports/survarium-011e-radar-weather-to-026g.json` at `29e6af8`
  with `build-survarium-maps-026`, the 0.11e client database, the 0.11a server donor
  and the stock 0.26g target. Run `pack reuse-textures --share-port ported/v011e`
  from `4e9d14f` against the stock database and the player layers through revision 92.
  Pass the resulting bundle and **only the stock base** to `pack from-bundle`.
  The converted pack has 373 files. Sharing 551 models and materials retains the
  existing surface fixes and reduces the additional assets from 876 MB to 43 MB.
- The level names, maps, configs and shader masks require a composed local build.
  Reuse its archive and server data for every executable-only change. After the masks
  exist, feed just the changed shader binaries at their resource paths to
  `tools/test-patch`. Rebuilding all content for a shader iteration repeats work on
  unrelated maps and items.
- The deferred composition has three techniques. The native one stays at 0. London
  uses technique 1 and its own shadow binding. Technique 2 keeps the 0.26g bindings
  and is selected only when the scene owns the 0.11e atmosphere profile.
  `scripts/v011-weather/make_composition_pack.py STOCK_DB OUT` compiles eight distinct
  programs for the 64 engine keys. Shadow quality selects an upstream texture.
  The remaining switches select the lighting quality, sun and separate SSR target.
  The shader evaluates the 0.11e sun's Fresnel and Beckmann terms. It encodes the
  sun before shadowing, combines it with the encoded ambient and local light buffers,
  then squares the sum. The port still accumulates local lights together in linear
  space. The original engine encoded each separately.
- The two G-buffers store albedo differently. The 0.11e writer raises linear
  colour to 1/2.2. The 0.26g writer uses an sRGB curve. On the same surfaces
  across four evening captures, an encoded 0.26g value of 32 corresponds to
  about 37 in 0.11e and 128 corresponds to 127. Decode the input with
  0.26g's `((c + 0.055) / 1.055)^2.4` before applying the 0.11e lighting.
- `scripts/v011-weather/make_decal_pack.py ORIGINAL_DB OUT` builds the five
  multiply maps. At the hospital, the original lit wall changed from 0.0961
  to 0.0502 between lighting and fog. In the port the multiply already
  appeared in the encoded albedo, giving 0.0259 before fog. Read the factor
  as UNORM by changing the DDS trailer and its options. Keep every compressed
  block and mip. Changing the options alone left the GPU sample unchanged.
  Six materials share those maps. The weather projects also restore
  `is_cast_shadow` on `bg_trees` and `sosna_bark_lod`.
  `v011w-materials-1.json` aliases just the affected render models and their
  material bindings before the mode copies. Collision stays on the originals.
  The existing Radar day and Chemical Plant still read the shared materials.
- `scripts/v011-weather/make_fog_pack.py STOCK_DB ORIGINAL_DB OUT` builds the
  atmospheric, probe and post shaders. The scene uses the authored probe intensities.
  Each probe takes eight directional samples of the original cubemap at the alpha
  diffuse mip, decodes each as `(rgb/a)^2.2`, and averages them. The 0.11e shader
  also samples the specular mips separately before interpolation. Keep the two
  sampler bindings distinct. The 0.26g renderer applies diffuse AO after the loop,
  and still owns the probe masks and blending. Its `light_range` upload at 0x180EEF
  includes the 0.98 radius scale. A second scale turns the 300 m rain probe's
  294 m outer edge into 288.12 m, inside its roughly 290.3 m inner edge.
  The original 300 m sphere also contributes specular light. The probe draw
  on the 0.11e tower captures has c17.xy = (1.9, 1) in evening and (0.77, 1)
  in rain. The converter zeroed the second component. Restore the authored
  multiplier before the mode copies, at object 18 by day and 16 in evening and
  rain. The later edits insert two objects before the sphere. Disabling this
  sphere raised rainy hospital error from 11.43 to 43.47 in the flare trial.
- 0.11e draws one of two ambient occlusion programs (its stage_ambient_occlusion::execute,
  `tools/re-kit/v011e/README.txt`). At quality 0 and 1, ssao_accumulation.ps samples four
  expanding rings in screen space, 16 diagonal taps or, at post-process quality 2 and 3, the
  other 16 axial taps too; at each discontinuity it samples the opposite side to estimate the
  missing depth. At quality 2 and 3 it draws ssao_accumulation_hq.ps: 24 samples in the
  hemisphere over the G-buffer normal, turned by the rotation texture, each occluded only by a
  surface within half its depth in front of it. The port draws the second at every quality
  (`v011w/ssao_accumulation_hq.ps`, written from 0.11e's blob, byte-identical when compiled for
  it): at quality 1 the first drew a hard band under the ceiling that slid with the camera ("The
  shade on the walls" below), which 0.11e draws there too. Until 2026-12-14 it drew the first
  at every quality, with 32 taps at 2 and 3: on a flat wall it counts a neighbour at the same
  depth as 0.6 occluded and one a few per cent nearer as fully occluded, and its curve is not
  monotonic, so next to a window or a door frame the wall came out lighter in a band ending in a
  straight edge, at the reach of its last ring, and the floor's boards drew hard-edged patches
  (the owner, map 515: "shadows are broken", "they are somehow getting past the object", "it
  does extend shadows too much"). Keep the environment saturation and radius from the weather
  pack (1.5 and 1.5 for day and rain, 1.3 and 1 for evening). These projects
  no longer pass through the contact shader's saturation override.
  The original stores visibility in units of 2.5. Probes use the saturated
  fifth power for specular. For diffuse the probes and sky supply the scale,
  then the native apply pass multiplies the filtered sample once. The disabled
  clear is 102/255, giving visibility 1. The 0.26g filters and history still
  operate on their own R8 targets.
- The 32-tap ring program also drew bright horizontal lines across glass bricks,
  fixed to the screen (the owner, 2026-12-14, map 515, eye -29.624 6.927
  -33.884, yaw 13.6, pitch 12.7). The pass is half resolution: each pixel's
  centre, where it reads its own depth, is the corner of four full-resolution
  texels, and which of them a point sample there takes changes from row to row
  (at 2560x1440 on the owner's card, bands every 90 rows). See-through glass
  (`use_olta`) keeps the glass on odd rows and the room behind it on even
  rows, so on those rows the window got the glass's occlusion instead of the
  room's. Proven by captures at that spot (rev97, quality 2): reading the
  block's top-left texel removed the lines and nothing else (the line rows
  5.7 levels darker, the rest of the frame as a second capture of the same
  build), reading the glass's row brightened every brick to about its look
  with the AO off. The hemisphere program drawn at 2 and 3 since draws none
  there, with or without that texel choice (no difference beyond the film
  grain), and quality 1 none either.
- The bands that still crossed the bricks (the owner, 2026-12-21, map 516, eye
  -25.876 6.738 7.000, yaw 162.1, pitch 6.0) come with the stipple's resolve.
  Both window LODs of `ported/v011w/level/03/antenna/antenna_base` use
  `ported/v011e/tiled/window/glass_tile` (its diffuse and opacity
  `ported/v011e/tiled/window/window.dds`, byte for byte 0.11b's and 0.11e's
  `tiled/window/window.dds`; 0.21d's port has another), `use_olta` on as in
  0.11b. 98 % of its texels are half-transparent (alpha 0.24 to 1, mean 0.69):
  the glass is on odd rows, the room behind it on even rows, and
  `olta_blend` (0.11b's and 0.11e's are the same programs) gave both rows of a pair one
  value, two-row steps fixed to the screen (renderer-026g.md 9.3). At 125 %
  the steps are 1.6 pixels of the screen and come out as fine horizontal lines
  over the bricks that stay put as the bricks move: of the bricks' vertical
  detail at 516 (2560x1440, the owner's settings, 125 %), 5.3 % is at 0.35 to
  0.5 cycles a pixel, against 1.4 % across. `vostok-glass@3`
  resolved at every row. Over the switch8 build at 516: lines 2.1 % in the still, 2.1 % in a
  slow turn and 1.7 % in a strafe (release 5.3, 5.6 and 5.2 %; with the stipple
  off, `vostok-glass@2`, 1.9, 2.0 and 1.6 %). The room behind is the
  release's: over `vostok-glass@2`'s opaque bricks it adds a picture of
  spread 6.10 levels, as the release's (6.10), correlated 0.99 with it; in the
  strafe it moves behind the bricks (frame-to-frame residual on the bricks
  2.16, release 2.26, `@2` 1.89). The bricks' spread 25.60 and mean 42.07
  (release 25.57 and 41.97), their detail under 9 pixels 8.32 (release 8.41).
  At 515 (eye -33.661 6.959 -35.857, both windows): lines 3.0 and 2.5 %
  (across 3.0 and 10.2 %; release 8.7 and 5.0 %), the room 5.89 and 5.66
  levels correlated 1.00 and 0.99 with the release's, spread 10.47 and 9.81
  (release 10.61 and 9.80), detail under 9 pixels 5.71 and 4.79 (release 5.94
  and 4.89): the finest dimples there, about three glass rows apart, read a
  little softer than the release drew them with its steps. A capture's frame
  takes about 0.25 s, so its motion blur is short; with r_motion_blur_scale 15,
  a turn of 60 degrees a second blurs as in a game at 60 fps: lines 1.4 to
  1.5 % in each frame (release 4.7 to 5.1 %).
  Two drafts before it traded one look for another. A forward draw of the tile
  (#4479, `vostok-glass@1`) replaced this map's deferred lighting (0.11e's
  composition, probes and AO) with 0.26g's forward programs: at 515 about twice
  as bright, a spread of 4.1 against 10.0, a blue film with the room sliding
  behind it. `vostok-glass@2` (#4510) turned the stipple off (`use_olta`) and
  darkened the colour by the opacity: lit as the release, no lines, but opaque,
  the room behind no longer seen.
  Since the glass layer (#4569, glass-layer.md) the bricks are the port's one-layer material again,
  `ported/v011e/tiled/window/glass_tile`, drawn by the glass layer; `vostok-glass` and its drafts are removed.
- The puddles are decals (`ported/v011e/decals/puddle` and `puddle_rust_01`: 20 of the 28 puddle decals in
  each v0.11 project, v0.11-skhid's too). 0.11e's decal program writes a decal's
  `smoothness_interpolation` s as (saturate(1 - 2s), saturate(2s - 1)) times its texture's alpha
  into a third target, and `apply_decal_normals_blend.ps` moves the ground's roughness toward 1 by
  the first and toward 0 by the second (its 7-bit field of the normal target is the roughness:
  0.11e's wet pass, `wet_sufrace_normal_modify.ps`, makes wet ground smoother by lowering it). So a
  puddle (s 0.96) leaves the ground under it nearly mirror-smooth, with its own flat normal map
  (`blend_with_geometry_normals` false), and the probes' reflections and, in rain, the wet pass's
  rings make it a puddle. 0.26g's decal program writes the roughness 1 - `constant_smoothness`
  blended by its alpha times `constant_specular_mask`; the conversion gave every v011e decal
  `constant_smoothness` 0, so the two wet ones drew the roughest ground under a dark texture: black
  patches in every weather (the owner, 2026-12-14, "just black spots", "not only on rain map").
  `v011e-puddles-1.json` gives them `constant_smoothness` 1, `constant_specular_mask` 2s - 1 and
  0.11e's flat normal. The other v011e decals (s 0.5 or less: 0.11e leaves the roughness or makes
  it rougher; the port leaves it) are as they were. Measured (headless captures, 1280x720, ambient
  occlusion 3 on both builds, against 0.11e's own frames at the same places): the puddle under the
  grass at (-8.7, 5.5, -35.2), mean luma by day 64 before, 77 after, 74 in 0.11e; in rain 35, 42, 44.
  On v0.11-skhid only the puddles change (the rest of the frames as a second capture of the same
  build). In rain 0.11e's puddles show the rain's rings; the port's now do too, with 0.11e's wet
  pass ("The rain on wet surfaces" below).
- The two cloud vertex shaders expect opposite sine and cosine order. Convert
  each project's rotation to `(90 - degrees) mod 360` before making the modes.
  Use the interpolated dome UV and undo the 0.26g vertex shader's 0.96 V scale.
  The 0.11e sky uses the sun direction. The separate geometry invocation of
  `stage_atmosphere::execute` keeps the initial zenith direction, confirmed by
  `fog-add-draw` constant c5 = (0, 1, 0, 1) in evening and rain.
- The full-frame bloom gather selects eight highlights using the frame's
  average, minimum and maximum luminance. It uses each weather's bloom scale
  and linear colour. The port sums five levels (4× through 64×) in one draw,
  then adds the original lens halo and six masked ghosts before exposure.
  The separate local halo is present in the 0.11e program and missing in the
  archived earlier source. The reused 0.26g chain blurs before each reduction.
  The original built its reductions before blurring the individual levels.
- The three post effects select plain, depth of field, and textured bokeh.
  Both bokeh variants share the original foreground rule and 12-pixel cap.
  After gamma and optional AA, the motion blur stage uses the high-quality
  0.11e gather once with the player's 0.26g motion scale. The normal 0.26g
  downsample softens fine detail such as the tower cables. Use the full-size
  albedo target for the input after the history copy and write to present.
  The original `motion_blur_high.ps` samples both ends of 12 intervals along
  the velocity vector and divides by 12. This also affects still views. The 0.26g object
  flag keeps stationary foreground objects out of camera blur. The normal
  off and pause gates still bypass the entire stage.
  A tap nearer than the pixel is replaced by the pixel, at every pixel alike
  (`v011e-radar-fog@21` to `@24` blurred a row between two nearer rows at their
  mean depth, for the stipple's glass rows, #4472; `@25` does not: the glass
  layer, #4569, leaves the depth one real surface on every row).
- Grain belongs between the filmic curve and colour grading. Bind the alpha
  64×64 noise texture under a separate name. Use the original intensity
  (0.08 day and rain, 0.09 evening) and frequency 2. At sky depth alone use
  the 4×4 average mip at one texel per pixel to limit shimmer. In a 12-frame
  stationary evening burst over 187,466 interior sky pixels, mean temporal
  luma deviation went from 2.25 with full noise to 0.90 with this mip and
  0.77 with the two-frame resolve. The previous last-pass grain scored 0.68.
  The final pass still applies the original radial lens distortion with the
  weather material's maximum variance (1.6 day and evening, 2 in rain).
  Only the frame copy of the post parameters changes.
- `shaders/v011w.sh check ORIGINAL_DB` compares the original source variants with
  the 0.11e bytecode. The 0.26g adapters use the target renderer's input layout.
  `client-patches/check_v011w_render_026g.py` runs the actual effect compilers and
  tests scene selection, removal and destruction.

### Fixed cameras

`scripts/v011-weather/views.json` gives the same ten 1280×720 views for each weather.
The reference client uses high motion blur. Set `r_motion_blur_quality` to 3
on 0.26g too. The reference profile's ambient occlusion is 0.11e's quality 1 at post-process
quality 3 (the 32-tap ring program); the port's quality 1 draws 16 of those taps. For the same
program on both, set `r_ambient_occlusion_quality` to 3 on both (the hemisphere program). Set `r_antialiasing_method` to 2. The 0.11e camera
log precedes projection jitter. The GPU sun pass has projection offsets
−0.0003906 and +0.0006945, a quarter pixel per axis at 1280×720. The filmic
scene uses the two opposite offsets and previous input frame, with 0.26g's
camera cut and motion-vector controls. These are capture settings only.

Use Normal distance detail (`r_distance_detail 0`). Maximum forces LOD0 on
models and grass. The original factory view uses all three pine meshes.
The original sun stage reads a 4096×4096 depth atlas, four 2048×2048 tiles.
On 0.26g, `r_shadow_quality 3` requests that tile size. The two games assign
different sizes to quality 1. Neither option is changed for players.

For clean original day references, use the same local and remote spawns as
the evening and rain capture server profiles. Keep the day project and the
ten camera records. The legacy day profile spawns the player at the yard
camera's X and Z, so the character's hand fills part of `radar_yard_090`.
Keep those first captures for historical comparisons.

Use the saved native captures and their pose records. Run these commands from
`srp-026g` with the local build in `BUILD`, its patch number in `REV`, the original
captures in `REF` and a new folder in `OUT`.

```sh
python3 scripts/capture/capture.py --map 272 --poses scripts/v011-weather/views.json \
  --exe "$BUILD/survarium_skhid.exe" --content "$BUILD/content/resources.db.patch_$REV" --out "$OUT"
python3 scripts/v011-weather/compare.py "$REF/evening" "$OUT"
```

The comparison needs NumPy and Pillow. It reports mean absolute error and root mean
square error across RGB channels, then Rec. 709 luma for each view, all in 0–255
display units. The last row averages the ten views equally. The score includes
moving clouds, rain, animation and grain. Inspect the tower, distant forest,
hangar lamps and shadowed interiors before accepting a lighting change.

For a second pair of independent launches append
`--repeat "$REF2/evening" "$OUT2"`. Both originals must match the camera
records. The additional columns report the second pair's error, the difference
between launches of each client and the error between the two clients' mean
images. This last number helps separate persistent differences from wind,
random grass and film grain. Both single-frame scores stay visible.

For the independent team base views, use `scripts/v011-weather/base_views.json`
as both the capture's `--poses` and the comparison's `--views`. The first
ten cameras cover eight spawn positions at eye height (1.65 m above the
point) and both collectors. The first run used the project yaw directly.
The engine's forward vector gives the opposite sign in the capture tool.
The last six poses supply those directions for every nonzero yaw. The
two zero-yaw spawns already face forward. Both sets are kept.

### Checking every mode in the client

Use the composed dictionary to select the replay IDs. From `srp-026g`, set
`BASE` to the mounted player base, `OUT` to a new directory and `REF` to
the parent of the three original capture folders. Include any intermediate
patches as additional `--patch` arguments.

```sh
target/release/srp-game-data get --db "$BASE" --patch "$BUILD/content/resources.db.patch_$REV" \
  --out "$OUT" gameplay/db_static_dictionaries
python3 -I scripts/v011-weather/render_modes.py "$OUT/gameplay/db_static_dictionaries" \
  "$REF" "$OUT/modes" --render "$BUILD/survarium_skhid.exe" \
  "$BUILD/content/resources.db.patch_$REV" "$BUILD/content/server-game-data.db"
```

Omit `--render` and its three arguments to inspect existing PNGs under
`$OUT/modes/<map ID>/`. The two viewpoints are `factory_upper` and
`radar_spawn05`. Each frame must differ from its own original by less
than half the RGB MAE between that original and the nearest other
weather at the same camera. This tests map selection and catches blank
captures. Use all ten cameras per weather for renderer comparisons.

`tools/check vostok-comparison` exercises the comparison program on the
archived frames, dictionary, pose records and failure cases in
`private/renders/v011-radar-weathers/mode-captures-1` in the main checkout.
Use `--render` above for fresh frames after a renderer or content change.

### Results on 2026-12-13

The ten views per weather use identical camera records. The first runs
disabled anti-aliasing on the port. The reference has temporal AA throughout.
The previous build (`0d4f45c62a`) included the lighting, clouds, fog, filmic
post and full-resolution motion pass. Its RGB MAE was 11.57, down from 16.45
before that work. The next run added bloom and flares (10.96), then restored
the global reflection multiplier (10.88). Small differences between runs
include moving clouds and animation.

| Weather | Previous RGB MAE | Flares and reflections | With 0.11e AO, quality 1 | With 0.11e AO, quality 2 | RGB RMSE previous → quality 2 | Luma original / quality 2 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Day | 12.46 | 11.81 | 10.09 | 9.84 | 18.85 → 16.27 | 72.04 / 68.35 |
| Evening | 15.07 | 13.91 | 10.48 | 10.26 | 20.58 → 15.90 | 79.33 / 74.08 |
| Rain | 7.18 | 6.92 | 5.93 | 5.86 | 10.93 → 9.43 | 58.19 / 54.82 |

Every view improved at both settings. At the same quality as the previous build
(1), mean absolute RGB error is 8.84, down 23.6%. At quality 2 it is 8.65, down
25.2%. Evening `radar_spawn05` went from 16.20 to 7.34. The largest remaining
error is evening `hospital_east_path` (27.42 to 22.74). Shadow coverage,
grass and the dark side of the wall still differ. The scenes average 3–5
luma units darker. The port retains 0.26g's temporal AO filter, local light
accumulation and shadow maps, and uses less grain.

The next run restored transmission, pre-grading grain and radial aberration.
Both AA runs use the same poses. All 30 full frames
improved over the AO quality 2 run, even with AA off.

| Weather | AA off | Patch 347 AA | Two-frame AA | Two-frame RMSE | Luma original / two-frame |
| --- | ---: | ---: | ---: | ---: | ---: |
| Day | 8.90 | 8.45 | 8.09 | 14.52 | 72.04 / 71.16 |
| Evening | 9.18 | 8.49 | 8.33 | 13.99 | 79.33 / 77.67 |
| Rain | 4.96 | 4.58 | 4.58 | 8.09 | 58.19 / 57.22 |

The mean over all 30 views fell from 8.65 through 7.68 and 7.17 to
7.00/255 (2.74%). Evening hospital is still at 20.44. Two original-client
runs at 6 and 20 seconds differ by 13.25 there and by 3.15 at the tower.
That variation remains in all scores. The separate Poisson shadow sampling
experiment increased error on 12 day and evening views and was left out.

The weather-only materials reduced the mean from 7.00 to 6.546. Using
the native transfer curve brought the mean to 6.551 (2.57%). The two changes
have different effects. The decal correction restores the hospital wall
and the native curve improves albedo matching before lighting. The curve
alone had little effect on full-frame error. At spawn 05 the median
absolute linear albedo error fell from 0.00316 to 0.00168 at matching depths
and normals. At the evening east hangar lamp the final frame got worse
(4.68 to 5.88). The table includes every pixel of the 30 unmodified frames.

| Weather | Second 0.11e run vs first | Weather materials | With native decode | RMSE | Luma original / port |
| --- | ---: | ---: | ---: | ---: | ---: |
| Day | 3.59 | 7.53 | 7.51 | 14.00 | 72.04 / 71.88 |
| Evening | 4.29 | 7.67 | 7.78 | 13.46 | 79.33 / 78.48 |
| Rain | 2.53 | 4.44 | 4.36 | 7.94 | 58.19 / 57.54 |

The second 0.11e run averages 3.47 (1.36%). The evening hospital alone
differs by 12.64 between originals. The score keeps that variation. The
original grass placement chooses mesh, yaw and scale from clock-seeded
random streams. The converted mesh positions, indices and packed normals
match, with the UVs narrowed to half precision. Disabling shadow culling
and the cache at maximum quality reduced error by 0.13 on twelve outdoor
cameras. The shipping settings stay under player control.

The composed archive scored 7.47 by day, 7.76 in the evening and 4.33 in
rain, averaging 6.52/255 (2.56%) at the default Maximum distance detail.
All 15 projects use the isolated visual bindings. Project collision and
the existing ports retain their original references.

Projecting the original pine triangles into the factory depth buffers
showed the effect of Maximum detail. At a relative depth tolerance of
0.075%, 99,160 pixels matched the middle mesh and 101,040 matched the
distant mesh in 0.11e. In the port, 204,046 matched the closest mesh.
These counts can overlap. Changing the tree distances alone had no effect
because Maximum bypasses the model selector. Normal restored the original
distance thresholds. With the same archive the day factory error fell from
11.85 to 7.05 and the tower from 8.50 to 4.44. The 30-view mean fell to
5.585/255 (2.19%) against the original reference set.

With Normal detail and 2048-pixel shadow tiles the historical 30 frames
scored 5.475/255 (2.15%). Two independent comparisons using clean yard
spawns gave the following results. Each includes ten full frames per
weather at 1280×720. The port used the same composed archive throughout.

| Weather | First pair | Second pair | Between 0.11e runs | Between port runs | Error of two-run means |
| --- | ---: | ---: | ---: | ---: | ---: |
| Day | 5.84 | 5.72 | 3.90 | 1.63 | 5.24 |
| Evening | 6.48 | 6.53 | 4.29 | 2.43 | 5.83 |
| Rain | 3.73 | 3.76 | 2.53 | 1.63 | 3.34 |
| All | 5.35 | 5.34 | 3.57 | 1.90 | 4.80 |

The two single-frame means are 2.10% and 2.09% of full scale. 20 and 19
of the 30 views respectively are within 2%. Averaging each pixel over
the two launches before comparing gives 1.88%. The hospital is still
the largest difference. In daylight its error is 17.56, with 14.35
between original launches and 2.24 between port launches.

The 0.26g grass constructor initializes all six random streams to zero
where 0.11e reads the clock (see `tools/re-kit/v011e/README.txt`). A
separate diagnostic zeroed both seed reads in a copy of the reference
client. Its error against the first port capture averaged 5.39. The table
keeps the normal 0.11e randomization. Another diagnostic switched 57
materials and the shared wire to their donor reflectance ranges and tried
the original wire textures. The change from 5.35 to 5.31 included a
regression in rain. Those shared materials remain unchanged.

The temporal AO resolve in 0.26g weights a sample by
`1 / (0.1 + abs(depth - neighbour))`. The shipped 0.11e temporal shader
uses `1 - saturate((depth - neighbour) / (0.01 * neighbour))`, with the
centre and one repeated vertical offset in its nine taps. A temporary
shader reproduced those taps and weights with 0.26g's separate half-depth
and history targets. Against the first set of references it gave 5.86,
6.50 and 3.74, averaging 5.364 across the 30 views. The port retains the
native temporal resolve.

The separate team base comparison uses one frame per camera per client,
with the same settings, no pixel averaging and no changes after selecting
the views. The table gives full-frame RGB MAE in display units. The first
two rows are disjoint. The forward subset uses both collectors and each
spawn's in-game facing direction.

| Base views | Frames per game | Day | Evening | Rain | Overall | Within 2% |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Initial ten | 30 | 3.16 | 4.54 | 2.51 | 3.40 (1.33%) | 27 |
| Six additional angles | 18 | 3.17 | 4.01 | 2.56 | 3.25 (1.27%) | 18 |
| All sixteen | 48 | 3.16 | 4.34 | 2.53 | 3.34 (1.31%) | 45 |
| Forward subset | 30 | 3.43 | 4.10 | 2.72 | 3.42 (1.34%) | 28 |

The largest difference at a base is the evening garage at
`base_spawn_42` (10.24). Rays from two wall pixels and three floor pixels
toward the sun pass through the windows and meet the concrete
`antenna_pilon` 59–61 m away. The alpha client's shadow depends on the
path the camera took. To reproduce it, visit the first eight poses in file
order, look toward the tower from (−30, 7, −54) at yaw 16°, pitch 14°,
then return to spawn 42. Allow six seconds at each pose. In one launch
with default settings the two 0.11e frames at spawn 42 differed by 9.53.
On the same route, the two port frames differed by 1.87. The difference
between clients was 9.80 on entry and 2.58 on return.

Both controls repeated that route. With `r_use_hiz_occlusion_culling off`,
the two original frames differed by 1.89. With Hi-Z on and
`r_test_shadow_culling1 off`, they differed by 1.91. Both controls kept
the pillar shadow. The 0.11e caster filter discards surfaces marked
occluded in the camera view (see `tools/re-kit/v011e/README.txt`).
The port retains the shadow across the camera change. The comparison
keeps the first sunlit reference. The local gallery's
`alpha-matched/bases/shadow` directory preserves the sequence and both controls.

### Local lighting experiment

The other garage angle, `base_spawn_21`, shows a separate issue. The port
adds ambient and local light in linear space before encoding. The alpha
renderer adds each light in square-root space. A local comparison with
all 18 spots and the day's one point light disabled raised evening error
at this camera from 6.39 to 8.15. The corresponding change across the
original 30 views was 5.35 to 5.45.

A second diagnostic encoded each diffuse contribution before blending.
It applied `sqrt(ao)` to the encoded ambient term and decoded the sum
once in composition. Specular retained the native SSR targets. The
`apply_ssao_and_hba` input signature needs the unused `SV_POSITION`
in register 0 so the texture coordinates arrive in register 1. The first
test used the wrong register and is excluded.

| View | Day, port / trial | Evening, port / trial | Rain, port / trial |
| --- | ---: | ---: | ---: |
| Garage, spawn 21 | 5.33 / 2.84 | 6.39 / 3.88 | 3.91 / 2.29 |
| East hangar lamp | 3.74 / 2.58 | 4.88 / 4.70 | 3.50 / 2.81 |
| Ten original views | 5.84 / 5.69 | 6.48 / 6.46 | 3.73 / 3.71 |

The trial changed the 30-view mean from 5.350 to 5.284. Fifteen views
scored worse, including the day `radar_yard_270` (2.45 to 2.91).
The trial replaces the shared light and AO shaders for the tested quality
settings. It stays outside the content manifest. The local gallery's
`alpha-matched/lighting` directory holds all 33 comparisons. Any future
port of this step needs scene selection for the point, spot and AO effects
and coverage of both SSR paths. The 0.26g compiler identities and their
virtual slots are in `tools/re-kit/v026g`.

### Runtime checks

The source check reproduced all 48 original shader variants byte for byte,
including the four AO qualities. The 0.26g adapters have different bindings.
The Unicorn harness exercised effect compilation, caching, switching between
Vostok, London and the lobby, the full-resolution motion pass, the complete
bloom path, both AO techniques and the neutral clear.

Earlier motion tests used the same camera setup. At the evening factory, three eight-frame
runs followed the same scripted path at a 60 Hz simulation step, with blur off,
blur on, and blur with temporal AA. The recorded camera positions and directions
matched for every frame. Only the temporal AA run had subpixel jitter.

In the AO quality 2 build, the AO-off run rendered the evening
hospital path and east hangar. On the existing day map (208), RGB MAE against
`0d4f45c62a` was 0.96 at the tower and 0.53 at the hangar lamp. Mean luma
changed by less than 0.02 at each camera. The two control views had motion
blur and anti-aliasing off in both builds.

The capture writer now uses the match ladder for Arms Race. The client
loaded all 27 IDs in empty replays. All 54 outdoor frames passed the
weather comparison, with RGB MAE from 3.29 to 7.33. Daytime Research
(704) needed a fresh launch. Its first capture reported success with a
blank frame. The comparison rejected that frame and a control with a
rain frame in the day folder. The same build and settings passed on
the second launch. The cause of the blank capture is unknown.

The following test builds and reads the replay options and configuration
for every playable map in the local server database (453 here).

```sh
SRP_GAME_DATA="$BUILD/content/server-game-data.db" cargo test -p match-server \
  --test map_replays -- --ignored --nocapture --test-threads=2
```

In all three weathers, 55 of 55 Research props had the same support as the
live day. The mounted layout test found support and pickup positions for
all 45 battery candidates on the existing day map and a reachable capture
position from both teams at each of its three Research stations. The
clearance check passed 69 of 72 solo points. The same three
points are close to walls on the live day. The original static collector
(`item/quest/container`) has the authored interaction zones but no 0.26g display
locators for stored batteries. The client logs this on load. A live match still
needs to verify pickup, deposit and the appearance of the collector after a deposit.

Of the first build's 1,064 seconds applying edits, about 43 were Vostok-specific.
The item table and lab jars alone took 251 seconds. Keep the matching base on
fast storage and reuse the composed database across captures. The 17.7 GB base
can take longer to read from a busy disk than all the Vostok edits combined.

## Earlier work on the four versions of Vostok v0.11 (2026-12-11)

The owner, 2026-12-11: "let's also port v0.11 radar 3 weather variants", "to keep them as close to reality
as possible"; then "we will have 4th v0.11 version for now (v0.11-skhid, which is the current v)".

| Version | Level | Projects | maps_dict | Picture |
| --- | --- | --- | --- | --- |
| Vostok Radar Station (v0.11), day | 33 | `v011w_level_03/day_2`, `_4` | 286, 287 | 0.11e's own day project, drawn as 0.11e draws it |
| Vostok Radar Station (v0.11), evening | 33 | `v011w_level_03_evn/evening_2`, `_4` | 272, 273 | 0.11e's own evening, so |
| Vostok Radar Station (v0.11), rain | 33 | `v011w_level_03_rain/rain_2`, `_4` | 274, 275 | 0.11e's own rain, so |
| Vostok Radar Station (v0.11-skhid) | 13 | `v011e_level_03/day_*` (every mode it had) | 208, 209, 249, 247, 168, 433, 334, 628, 678 | the live day, unchanged |

- **A version is a level.** Names, room tiles and play counts key on `match_making_params.map_id`, as London
  (v0.42) is level 32 beside London's 9: the three faithful weathers are level 33 (`st_level_33_name`,
  "Vostok Radar Station (v0.11)"); level 13 keeps every id and only its name
  changes ("(v0.11-skhid)"). No id moves: stats, match history, rooms, drafts and recordings name a map by it.
- **The faithful day is 0.11e's own `level_03`**, converted in the same bundle as the evening and rain
  (resource-porter `port/v011-weathers`), not a copy of the live day's projects. Its server project is 0.11a's
  (`a8c6ca4f`), whose respawns, collectors and zones match 0.11e's client exactly.
- **On the live port's models and materials** (pack `v011e-radar-weather@10`, the owner on Evening (0.11),
  2026-12-11: "most of those problems we actually fixed before but they are here again": black skeletons,
  glossy violet walls and cabinets from a conversion without the live port's material fixes). The three
  versions' projects name the live Vostok v0.11 port's models and materials (`ported/v011e`, the same donor
  build), with every fix made on them and every fix to come: resource-porter `pack reuse-textures
  --share-port ported/v011e` takes each of the bundle's models and material instances players have there by
  the same relative name (551, all but 0.11e's quest container) and drops the textures nothing names then
  (298), besides the 343 textures players have byte for byte. The pack ships only each weather's own: its
  probes, sky, colour grading and sounds (`ported/v011w`), 43 MB where @7 was 876 MB. Sharing is read-only;
  a later edit of a live port's model or material changes the three versions too, which is the point. The
  lists that made the live day's projects what they are cover the versions by the same rule except for grain and ambient occlusion, which the filmic profile handles. This includes,
  after every list that makes their modes, the breakable lamps, the sitting skeleton's cap, the kitchen ware
  and the wading water (`breakable-lamps-v011w-1.json`, `skeleton-cap-v011w-1.json`,
  `kitchen-ware-v011w-1.json`, `water-steps-v011w-1.json`, each by its generator). The vignette is off, as on
  every match map (`no-vignette-1.json`, "The shade on the walls" below). The lamp cones are their own, as 0.11e draws them
  (`v011w-cones-1.json`, "The lamp cones" below).
- **The live day's layout, but Team Deathmatch's spawns** (the owner, 2026-12-14: "spawns on our new 0.11 maps should
  be like in redux", "on tdm current spawns are fine", "on batteries the redux ones are needed", "there is also refill
  ammo containers need to be placed like in redux"; "redux" is v0.11-skhid, whose 0.26g layout came from his request
  of 2026-11-04, `vostok-v011-spawns.md`). Until then the versions had 0.11e's own (43 points, 0.11e's battery
  spawners and quest containers, no crates). `make_fixes.py` takes each mode's from the live day's project of that
  mode, into `v011w-skhid-fixes-1.json`:

  | Project (its modes) | Spawns | Batteries | Resupply crates |
  | --- | --- | --- | --- |
  | `_2` (Protective device, Blackout) | the live day's 28 | its 45 spawners, its box_atlant12 collectors and use zones | its two |
  | `_4` (Team Deathmatch, Freeze Tag) | 0.11e's 43, kept | - | its two |
  | `_5` (Research) | the live day's 28 | - | its two |
  | `_ah` (Artifact Hunt) | the live day's 28 | - | its two |
  | `_8` (Free for All, Catch the Artifact, Arms Race) | the live day's solo points already (`make_modes.py`); its team points no mode plays, kept | - | none, as the live day's |

  The live day's 28 are 0.11e's records moved (position, rotation, priority, point id; the other 15 taken out), so
  the versions' take the same moves and the zones the kept points name where the live day's lie. 0.11e's crate box
  and two cans in team 1's crate's place (within 1.5 m of it, which the live day does not have) go. Catch the
  Artifact's second artefact place stays 0.5 m off the live day's (`catch-the-battery-maps-1`, fitted on each map).
  Every spawn (28 in each of `_2`, `_5`, `_ah` of each weather), battery, collector's use zone and crate stands on
  each version's floors as on the live day's, with the same room over it (`check_places` on revision 97 with the
  list), but one battery on the evening and rain: spawner 46 (6.751, 4.6, 27.092) lies on a steel box the live day
  and the day have there; the evening's and rain's box is 2.7 m away, so their battery drops 0.37 m to the floor.
- **Every mode of the live day** (the owner, 2026-12-11: "we already have all spawns from ported v0.11 radar",
  "so all comes"): Protective device and Team Deathmatch from the pack (0.11e's own points); Research 704-706,
  Free for All 512-514 and Blackout 515-517 by `scripts/v011-weather/make_modes.py` (`v011w-modes-config-1.json`
  before modes.tsv, `v011w-modes-1.json` after the live day's mode lists): each version's own Team Deathmatch
  project, copied, with the live day_5's 55 station visuals, 88 collisions and 12 station objects and its config's
  capture zones, or the live day_8's solo points (the owner's picks) and its two roofs' walker collision, or the
  Protective device config again for Blackout; Freeze Tag 454-456 and Artifact Hunt 354-356 by
  `scripts/mode-maps/make.py` (pack `artefact-hunt-maps@7`); Catch the Artifact and Arms Race from the Free for
  All maps by the same tool. `check_modes.py` stands each taken place on the version's walker floors beside the
  live day's: 69 of the 73 solo points fit as on the live day, 3 fit on neither, and one, `ffa_cover_65`, stands
  on the antenna tree at 18 m, which the live day walks on by 0.26g's own walker collision; the versions take it
  with that collision (below). The station props rest as on the live day.
- **What the live day has over 0.11e's map** (the owner, 2026-12-14, on the day's Blackout: "it shows where tree
  doesn't have collision", "we fixed that before for 0.11-skhid version"; "we fixed all of them in skhid"; "all
  versions can have electra anomalies"). The versions name the live port's models, so a fix made on a model
  reaches them (radar-v011e-seams, radar-v011e-textures, the materials): their render meshes are the live day's byte
  for byte, their collision libraries the live day's. What the live day has in its projects, read from its Team
  Deathmatch project by `make_fixes.py`, every version's 15 projects take (`v011w-skhid-fixes-1.json`, after every
  list that makes their modes):
  - the antenna tree's walker collision: 0.11e ships an empty walker node for `level/03/antenna_tree`, so its
    tree stopped bullets and held nobody; the live day walks on 0.26g's own (`level/03/antenna_tree.model/
    walker_collision`, pack maps-v011e@15, resource-porter's maps-v011e-13 plan). Of that shape's 158 walkable tops
    (13.3 to 26.3 m), 14 had a walker floor under them on each version, 158 with it, as on the live day;
    `ffa_cover_65` had none within 3.6 m, now 0;
  - the 16 render-only plywood strips over the 1 cm slit between terrain_p_08 and the hangar floor (x 25.7,
    maps-v011e-13 and -14 plans), in the outdoor sector where the project has sectors (the day);
  - the electras of pack v011e-vostok-anomalies@1 as the live day has them (70 objects: the main building's three
    from 0.26g with six Onyx places, the transformer field from the 0.21d port with five Spring places, the field's
    box as vostok-transformer-field-1 widened it, the containers' 6 s search and 80 s cooldown of maps.tsv's
    v011e_level_03 row); their places stand on each version's floors as on the live day's (`check_places`).
  Not taken: the rust area's gas (0.11e has none there and it is no electra). The live day's layout came later,
  in the same list (above).
- **The antenna base's wedge** (the owner, 2026-12-14, on the rain's Artifact Hunt: sky through a wedge between a
  pipe and a slab, at -4.5 5.6 -23.4): 0.11e's own (a render of 0.11e's level_03_rain from his camera shows the same
  872 void pixels as the port's, and the live day the same): terrain_p_08's corner (-4.259, -21.527) stops 8 cm
  short of the antenna base's low west wall, and the collision had the same slit (a ray down found nothing in 8 of
  15 points of it). `radar-v011e-seams@2` moves that corner 10 cm into the wall in both render LODs and both
  collision meshes, on the live day too. A scan of every terrain edge of the map for the same kind (no surface
  under a point 2 or 5 cm past an open terrain edge, none over it, a wall face within 1 m past it: 39 places), each
  drawn from 1.6 m up on the terrain's side, found void at this one only.
- **The rain's grass** (the owner, 2026-12-14: "one patch of geometry close to where I stand which doesn't have
  grass but other versions do"): 0.11e's level_03_rain paints `_gra_green_most` (the dense green grass) and
  `mushroom_muxomor` but never baked their plants (the `.veg` files' 0x58/0x59 arrays are empty; every other layer
  of the three weathers has its plants, at 0.1 to 0.2 a painted cell as the day's and evening's). The painting is a
  0/1 mask of 0.5 m cells (x from -107.5, z from -283, 384 a row): every plant the day and the evening have lies on a
  painted cell of its own layer. Pack `v011w-rain-grass@1` (`make_rain_grass.py`, over pack v011e-radar-weather)
  gives the rain the day's plants on the cells the rain paints (778 of 846; the rain's painting leaves out 376 of
  the day's cells and adds 111), the evening's on the rain's cells the day does not paint (3), and the evening's
  `mushroom_muxomor`, whose painting the rain's is byte for byte (474). The rain's 96 cells that neither the day
  nor the evening paints stay bare: no build baked a plant there.
- **The picture.** Each of the six projects carries a profile from 0.11e's own post-process material of its
  weather (`v011w-renderer-1.json`), so exe patch 350 draws 0.11e's geometry fog, scattering tables, sky,
  clouds, skylight, post (each weather's filmic curve) and gamma copy, the probes at 0.11e's scale
  (the earlier fourfold edit was retired on 2026-12-13), and 0.11e's lamp cones (below).
- **Main's renderer since.** The view depth in 32 bits (patch 343): 0.11e's programs sample the depth and
  position targets as floats, which an R32_FLOAT target serves as an R16_FLOAT one did. The sun's shadow
  (patch 341, `sun-shadow@1`): untouched (no stage of patch 350 draws the sun). The temporal AA changes and new comparison are above.
- **Earlier comparison against 0.11e** (ten views a weather, 1280×720, AA off on the port, `private/renders/v011-radar-weathers/`).

  | Version | Mean abs diff | RMSE | Luma (0.11e's) |
  | --- | --- | --- | --- |
  | Day (0.11) | 18.6 | 24.6 | 67.4 (72.0) |
  | Evening (0.11) | 21.1 | 26.9 | 65.6 (79.3) |
  | Rain (0.11) | 11.8 | 15.7 | 51.9 (58.2) |
  | v0.11-skhid (the live day) | 24.7 | 31.6 | 52.0 (72.0) |

  Of the evening's 21.1, the sunlit surfaces (9 % of the pixels) carry 4.0 (46 darker, much cooler), the distant
  haze (9 %) 3.7 (35 darker), the shade (78 %) 12.4 (7 darker). The sun's colour, intensity and direction, the
  exposure and the skylight are 0.11e's; what is left is how the light is summed (0.11e adds each light as
  sqrt(L/8) and decodes 8 x sum^2: a sunlit pixel gains 2 x sqrt(sun x ambient)) and 0.11e's own sun program and
  shadow. Their twins (the sun, point and spot lights, probes and the resolve, from vostok's 0.10b sources;
  resource-porter `docs/investigation/encoded-rain-lighting.md`) are the next step.

## Where this stood (2026-11-18, taken up again after release 66)

The owner asked for "0.11 weathers too for 2 maps that we have". What the builds ship:

| Build | Vostok Radar Station | Chemical Plant |
| --- | --- | --- |
| 0.10b | `level_03`, `level_03_evn`, `level_03_rain` | not in the build |
| 0.1.1a, 0.1.1b, 0.1.1c, 0.1.1e | `level_03`, `level_03_evn`, `level_03_rain` | `level_04` only |

No 0.11 build has an evening or a rain project of Chemical Plant: there is nothing original to
port for it. This work is Vostok's two weathers only.

- Map ids are now 272 (evening, Protective device), 273 (evening, Team Deathmatch), 274 (rain,
  Protective device) and 275 (rain, Team Deathmatch): 249 went to Vostok v0.11 Research on main, and
  ids above 255 are live since Rudnya v0.21. The pack is `v011e-radar-weather@6`, the bundle of @5
  with those ids (resource-porter `port/v011-weathers`; its manifest ids are 16-bit now).
- Four new maps before the edit lists move every pinned size of `maps_dict` by four: Blackout's 30,
  `v011e-vostok-modes-1.json`, `ffa-1.json` (25), `ffa-ported-1.json` (5) and
  `v021d-school-fort-modes-1.json` (4). The next map pack to land shifts them again.
- Everything this note cited under a temporary folder is gone (the references of 0.11e, the reports, the
  private runner `run_reference_011e.py`, the diagnostic DLLs' builds). The work files are in the private
  work folder (not in the repository).
- The pack's four mode configs said `st_level_03_name` (native Vostok's name);
  `v011e-radar-weather-names-1.json` gives them the day map's `st_level_13_name`.
- `v011e-radar-weather-light-1.json` is the one calibration measured against 0.11e on 2026-11-12
  ("Native diffuse calibration" below): the environment probes' diffuse light times three. It is
  the only lighting change; 0.11e's fog, sky and post are in the pack as files and nothing selects
  them. Fitting the original fog into 0.26g's programs the way the 0.21 maps have it is the next
  step with the largest measured effect outdoors (display RMSE 0.150 -> 0.124 evening, 0.126 ->
  0.074 rain with the diagnostic replacement); 0.11e's fog is a multiplicative and an additive pass
  over two 256x128 tables, not one block of arithmetic, so it is not a drop-in guarded block.
- The site's Maps tab stops on a project name without a top-down render: the two new names take
  `v011e_level_03`'s image and frame in `scripts/damage-calc/assets/maps/maps.json`.
- All 261 ported materials have a 0.11e original of the same name and carry its values; 114 differ
  only in the surface settings the converter maps (bump, roughness, fresnel). No glow, flicker or
  distortion setting differs (a private material audit).
- Loaded headless on the candidate with exe patch 130's build: `evening_2` (272) and `rain_2`
  (274), two views each, no missing shader. `evening_4` and `rain_4` and the ten views a weather
  are queued behind the owner's game.
- **The fog, the 0.11 way** (exe patch 350 `v011w_render`, README "The 0.11 weathers fog their
  geometry the 0.11 way"; pack `v011e-radar-fog@2`; edit list `v011w-renderer-1.json`): on the four
  projects the geometry stage draws 0.11e's two passes (techniques 3 and 4, which 0.26g compiles and
  never draws) instead of 0.26g's one, with 0.11e's additive program and each weather's inscatter
  distance (evening 200 m, rain 300 m, 0.11e's post material's). Checked with Unicorn
  (`check_v011w_render_026g.py`). The pack is made by `scripts/v011-weather/make_fog_pack.py` from source
  (below).
- **0.11e's atmosphere programs from source** (`srp-026g/shaders/v011w/`, `v011w.sh`): vostok's 0.10b
  sources compile byte-identically to 0.11e's `atmosphere.ps` and `atmospheric_scattering_on_geometry_mul.ps`;
  0.11e changed two after 0.10b, and with those changes the sources are byte-identical too:
  `..._add.ps` fades the whole in-scatter in over the first quarter of the distance (`saturate(near_depth /
  (D / 4))`), and `make_mie_rayleigh_texture.ps` has another atmosphere (outer radius^2 40659220 for
  41629640, Rayleigh and Mie extinction about 5 and 10 times 0.10b's, scale heights 3 and 10 times
  shorter, another Rayleigh output scale). `v011w.sh check <0.11e resources.db>` proves all four;
  `v011w.sh build` compiles the additive one for 0.26g (`TARGET_026G`: 0.26g's static_globals, where
  near_far_invn_invf lives, and its table order). Built so, it has the same reflection and instructions
  as 0.11e's program with its operands moved (the pack's first version), only its declarations in order.
- **The scattering tables and the sky, the 0.11 way** (patch 350 again; pack `v011e-radar-fog@3`): 0.26g
  changed both programs (the tables: half the samples, 20/50 to 10/16, a greener Rayleigh extinction,
  1.488 to 1.847, and a Rayleigh scale height half as long; the sky: another equation). On the marked
  scene the sky stage draws 0.11e's from source, as twin techniques of the effect, and remakes the shared
  tables whenever the drawn scene's look is not the one they were made with. The project's scattering
  multipliers were already 0.11e's (0.26g's names: atmosphere_rayleighSun/mieSun/rayleighPi/miePi). The
  live pack `three-maps-021-lighting` replaces both programs with guarded ones whose 0.21 branch a scene
  takes with `mie_fog_base_height` -32281; the v0.11 projects have 75, the native branch, so the twins
  leave that pack alone.
- **0.11e's post from source**: vostok's 0.10b `complex_post_process_blend.ps` matches none of 0.11e's 24
  permutations; with 0.11e's changes (srp-026g/shaders/README.md) all 24 are byte-identical
  (`v011w.sh check`). 0.11e's define registry is 4 globals and the 64 configuration defines of
  `fill_shader_configuration_macros` (0.11e 0x00732E30), 68 characters (0.10b's: 82).
- **The post, the 0.11 way** (patch 350; pack `v011e-radar-fog@4`): 0.26g's post blend is another
  program on other inputs (client_patch.md 3.143), so the twin is 0.11e's equations on 0.26g's inputs
  (`complex_post_process_blend_v011w_026g.ps`), with each weather's filmic curve from the project's profile.
- **The profile** (`srp_renderer_v011w`, a table): `inscatter_distance` and, optionally (all eight or
  none), the filmic values named as in 0.11e's post materials (evening: 200, .05, 7, .3, 6.2, 2, .02, 10000,
  4.5; rain: 300, .01, 6.2, .3, 6.2, 2, .02, 8, 6). Without them the post stays 0.26g's. Chemical Plant
  v0.11's recreated weathers would give their projects such a table and their environment values; no exe
  change.
- **The post is not drawn yet** (the edit list names no curve). Measured: 0.11e's equations replacing
  0.26g's post on every map (a local test) took evening 0.159 -> 0.167 and rain 0.090 -> 0.095, because the
  port's shade is near black (pixels under 0.1: 0.11e about 5 %, the port 16-53 %) and 0.11e's curve crushes
  it further. The twin first drew a flat image: a pass's permutation key comes from `shaders/masks`, which
  names no define of a family it does not list, so the engine asked for the twin family's plain key, and
  under that name the weather pack `v011e-radar-weather` ships a byte copy of 0.11e's own program (0.11e's
  layout, never meant to run in 0.26g). The twin is now `complex_post_process_blend_v011w_026g` under its plain
  key (pack @8) and draws as the test does (evening 0.167, rain 0.104 with each weather's curve). It waits on the darkness below.
- **The darkness**: 0.26g never draws its skylight (stage_ambient_lighting +E4h, zeroed by the constructor,
  never set). Patch 350 now draws 0.11e's on the marked scene (its program from source, its eight parameters
  from the profile: skylight_light = skylight_color^2.2 * skylight_multiplier, lower, upper, power, the six
  faces, the sun's tint), with no depth-stencil bound as 0.11e. It changes little on Radar (c11: evening 0.153,
  rain 0.091): the environment probes blend over the skylight with their attenuation as alpha (0.10b's source
  and 0.26g alike), so where a probe covers a pixel its light replaces the skylight's; a constant-colour
  skylight gives the same frames. The shade's light is the probes' (a probe pass writing white light brings
  the darkest view to 0.11e's brightness; dropping the AO pass adds only a tenth). The cubes are 0.11e's own,
  byte for byte, and 0.11e lights a texel as (c/a)^2.2 (two taps of the cube at a blurred mip, times AO*2.5),
  0.26g as (c/a)^2 / 4 (its diffuse cube and its specular taps alike, times its AO pass): the probes'
  multipliers are now four times 0.11e's, diffuse and specular (`v011e-radar-weather-light-1.json`, which
  had the diffuse three times): c12, evening 0.142, rain 0.089; near-black pixels 9% and 17% (0.11e 4% and
  7%). The same factor with the cubes' alpha halved instead measured the same (c12x). The height-based ambient (0.26g's, off on these projects) multiplies the
  accumulated ambient rather than adding to it: switched on it darkens the shade further (c10: evening 0.198).
  Eye adaptation is not it: 0.11e and the port shot after 20 s instead of 6 s move by under 1/255.
- **Measured** against the 0.11e originals (`private/renders/v011-weathers/`, 1280x720, mean RMSE of the
  display RGB over ten views): before the fog work evening 0.169, rain 0.136; with the fog (c4) evening
  0.167, rain 0.095; with the tables and the sky too (c6) evening 0.159, rain 0.090. The port is still
  about half as bright as 0.11e in every view: the post (exposure) is the largest error left.
- **The HDR scale** (stage buffer captures, render-compare's camera hook with SRP_CAPTURE_BUFFERS at the tower
  view, 0.11e and the port): the post's input frame was 0.45 of 0.11e's (mean luma 0.078 / 0.174) and the
  adaptation followed it, so the post was not at fault. The sky draw matched 0.11e's in program and constants
  but sampled a Rayleigh table 0.42 of 0.11e's: 0.26g sends the sun's intensity (0.75) where 0.11e's tables
  program reads the rayleighSun multiplier (1.8). With 0.11e's four multipliers (`atmosphere.tables_constants`)
  the tables are equal and the frame's mean luma 0.141, then 0.179 with the clouds (0.11e 0.174): evening 0.126,
  rain 0.087 (c15). The clouds are 0.26g's use_sky_clouds block (env +C9h; 0x1A4DE6), drawn with 0.11e's programs
  and parameters: rain 0.073 (c16).
- **What ships** (the owner, 2026-11-19): the rain as above (patch 350's atmosphere, skylight and clouds,
  the probes times four). The evening keeps 0.26g's atmosphere (no profile; the look before the fog work,
  c2) with the probes' diffuse times three. Other looks of a weather as maps of their own are on
  `feat/v011-variants`.
- The 0.11e reference runner is rebuilt (a private runner, `ref011e.py`: the legacy
  0.10b match server with a rain profile and a port setting, the 0.11e exe with the camera DLL, an
  Xorg dummy display). The legacy server must run with `SRP_STOCK_PROFILE_ONLY=1` and
  `SRP_MATCH_LOADOUT_PROFILE=stock-v0100b`: its demo profile hands 0.11e imported item ids and the
  client dies on the profile (an access violation; the server then panics on its reconnect).
- The rest of this note is the 2026-11-12 investigation as it was written; its map ids 249-252 are
  the old ones.

Work in progress: native-shader comparison content, not released or validated
for visual or moving-camera rain parity. The resource-porter manifest is
`ports/survarium-011e-radar-weather-to-026g.json`, with independent `v011w`
assets and map IDs 249–252 (evening PD/TDM, rain PD/TDM).

The original weather projects differ from the later daytime layout. Their
0.11a server fallback is hash pinned and strictly checked against the primary
0.11e clients, with one explicitly reviewed zone-mesh reconciliation.
The maps have no authored resupply/artefact objects corresponding to the day
map's table overrides; their map rows therefore leave those overrides empty.
Adding four map rows also advances Blackout's strict append counts by four.
Each new project gets the existing Keeper pool. New maps under new ids change
nothing an older replay plays, so `simulation_changes.tsv` has no row for them.

The current pack is `v011e-radar-weather@5`. Version 1 is the private native
baseline; version 2 selects existing 2048 mips for the three vehicle atlases,
byte-identical to the merged Radar streaming fix. It keeps the original cloud
texture at 4096x1024. Version 3 adds seven complete, unchanged original shader
files under `_v011w` family names (post, fullscreen VS, present, rain VS/PS
and rain-resolve VS/PS), plus the original grain/rain DDS and options. The
5,984 version-2 files are byte-identical; only these 11 files are added.
The shaders are available for the renderer adapter, not yet selected at runtime.
All four private quick content builds pass, including patch
readback and server game data. These are not full release builds. The
content-edit suite passes 66 tests, and localization validation passes.

Version 3 pack.json SHA256:
`70b472e72c71e9dca9543062e274f17c13a34f457e266698d16ddd3863f03759`.
Its private content build is `/tmp/v011-weather-content-original-shaders-v3`:
6,011 patch files, 917,675,520 bytes, patch SHA256
`5ca341c84b29e2896d8d4c5a76cbee265bca5aba546ef9bea772994b939668f0`;
server game data SHA256
`3061f8cfd53c27bc3432337dc74c29d97dbb46361fae0eaf42ff5e58bf7daae3`.
Version 4 corrects the post-program selection: all nine distinct original
post programs are now imported, with explicit variant family suffixes. The
unsuffixed post family is the authored quality-3 bokeh/image/grain program,
not the quality-2 program staged in version 3. The original 128x128 BC1
`fx/bokeh_image` DDS/options are also included unchanged. There are 6,005
bundle files: all 5,984 version-2 files are unchanged, plus 15 shaders and six
texture/options files. No renderer activation is included yet.

Version 4 pack.json SHA256:
`f8873d65239db4fd5eaec99375a6fc22812fd5e5dbb7a24f54f7cbdfe0815c54`.
Private quick build `/tmp/v011-weather-content-post-variants-v4` passes
patch/readback validation. Patch size 917,779,787 bytes, SHA256
`a4bc7008e8bcb92355bb42e05ccc5ec328ab5c0bd7f8dddc3b750e0616754ff0`;
server game data SHA256
`fb2c92508db037ec339ede043e58da58f4dc7c326c8fb5f9c6e5c05d8b488188`.
The stock loader check passes all 15 shader wrappers. The importer tests
pass. Strict all-targets Clippy reproduces the same 66 existing diagnostics;
none were added by the variant support.

Scratch patch number 57 is not a released or reserved revision.

Private comparison work is under `/tmp/v011-weather-reference`: original
evening/rain recipes, a 128-position collision-checked sweep, read-only stage
observer, and the guarded capture queue. The initial native baseline uses
`/tmp/v011-weather-content-baseline-v9`; the atlas correction uses
`/tmp/v011-weather-content-atlas-v2`. Original references must be frozen and
kept. Both initial original capture batches are complete; native visual parity is
not yet established. The owner explicitly authorized concurrent isolated GPU
captures on 2026-11-12 ("no you have enough GPU"). The private queue retains
sequential render jobs, the 2.5 GiB free-VRAM check and dummy-Xorg isolation.
With the owner game and original capture running, 4,122 MiB remained free.
The further original sweep is queued after those jobs: three batches per
weather (48/48/29 new poses); three exactly matching cameras reuse the initial
references. Its plan is `/tmp/v011-weather-reference/sweep/plan.json` and log
`/tmp/v011-weather-reference/sweep.log`. No original frame is overwritten.

## The frame: 0.11e against 0.26g (2026-11-19)

One frame of a marked weather scene, stage by stage, in the order both renderers run them (0.10b source:
`vostok/render/engine/sources/renderer.cpp` builds the stages; its `render_stage_names` is the order;
0.11e matches 0.10b in every program read so far). "0.26g" is the stock exe; "patch 350" is what this
branch draws on a scene whose project carries `srp_renderer_v011w`.

| # | Stage (source) | 0.11e | 0.26g | Patch 350 | Left |
| --- | --- | --- | --- | --- | --- |
| 1 | g-buffer | albedo, normal (R10G10B10A2 XY sphere map), position/depth | the same contents; normal R16G16_FLOAT, depth R16_FLOAT ("Original ambient pipeline" below) | - | none known |
| 2 | decals, distortion, pre-rain normal | - | - | - | not compared |
| 3 | ambient occlusion | temporal SSAO: accumulation R16G16F half size, history mask R8G8, temporal resolve R8G8 + R16F depth | 0.26g's own SSAO | - | small: the original's three programs replay byte for byte (below); not drawn in game |
| 4 | ambient: skylight | `skylight` pass 1 into `rt_accumulator_diffuse` (skylight_color x ambient multiplier, six skycolor faces, sun term), writes sqrt(L/8) | the same family, linear | 0.11e's programs and constants | none: the probes overwrite it in both (their alpha lerp) |
| 5 | ambient: probes | `environment_probe_lighting` into the diffuse and specular accumulators, SRC_ALPHA/INV_SRC_ALPHA by attenuation, texel (c/a)^2.2, writes sqrt(L/8) | the same blend; texel (c/a)^2 / 4, linear | data: multipliers x4 (rain), diffuse x3 (evening) | the decode exactly, with 6 |
| 6 | sun, deferred lights | `sun.ps`, `point/spot/obb_light_accumulator.ps`: every light adds `1/rsqrt(saturate(L*0.125))` = sqrt(L/8) into R10G10B10A2 accumulators | every light adds L linearly | - | **large**: a sum of square roots, decoded 8·sum² in 7, brightens overlapping lights (the lamp over probe light, the rain's near shade) |
| 7 | resolve lighting | `resolve_lighting.ps`: `saturate(acc)² · 8` per accumulator, x albedo | linear sum x albedo | - | with 6 |
| 8 | sky: scattering tables | `make_mie_rayleigh` into rt_rayleigh / rt_mie: rayleighSun, mieSun, rayleighPi, miePi (env +B8h..+C4h) | sun_intensity where 0.11e reads rayleighSun | `atmosphere.tables_constants`: 0.11e's four | none |
| 9 | sky: atmosphere, clouds, sun/moon | `atmosphere_pass` on rt_generic_0, the clouds (alpha blend or modulate by `sky_clouds_blend_mode`) | the same order; clouds in the use_sky_clouds block (env +C9h) | 0.11e's sky and cloud programs, dome uv | none known |
| 10 | forward | forward materials on rt_generic_0; `forward_volume_cone_base`: alpha = depth fade x distance fade (attenuation_scale·z) x spot falloff x **sphere falloff** x volume alpha x constant_transparency | 0.26g's cone program: (spot falloff - 0.1) x 0.1 x volume alpha x constant_transparency x depth fade, no sphere falloff; 0.26g's own cones carry constant_transparency 0.05, 0.11e's 1 | - | done: 0.11e's program (forward_volume_cone_base_v011w_<input>) per marked material at `material.begin_pass`, and 0.11e's `fx/sphere_falloff`; the material also says `cull_mode` 1 ("The lamp cones") |
| 11 | atmosphere on geometry | two passes, `scattering_on_geometry_pass_mul` then `_add`, over rt_generic_0 | one pass | 0.11e's two passes and tables | none |
| 12 | forward sky, rain, particles, volume fog | `stage_rain` drops (effect_rain technique 1), particles, volume fog | the same families | - | not compared pass by pass |
| 13 | post | `complex_post_process_blend`: key = 1.03 - 2/(20·(log10(avg+1)+2)), exposure (key/avg)^0.2, avg clamped to [0.09, 0.4], 0.11e's filmic curve (eight numbers a weather), bloom, grain, colour grading | the same key formula, avg floored at 0.001 without the clamp, an exponential curve | the twin, on a profile with the filmic curve (the rain's) | the rest is the light encoding's |
| 14 | screen (gamma copy) | `copy_image.ps`: x^(1/(2.2·gamma)) | 1.055·x^(1/(2.4·gamma)) − 0.055: darker in the shade (0.002 linear: 15 against 6 of 255) | 0.11e's (`copy_image_v011w_026g`) with 0.11e's post, on a profile with the filmic curve (the rain) | none |

What it leaves, in the order it moves the picture (rain, factory_upper, mean luma of the upper, middle and
lower thirds, 0.11e against c16): the post (13) and its gamma copy (14), 140/86 against 115/71 far and middle
(the post's input frame and its adapted luminance match 0.11e's at the tower: 0.179 / 0.174, 0.128 / 0.136);
the light encoding (6, 7), 59 against 36 near; the probe decode (5), covered by the multipliers. The cones (10)
are 0.11e's program now (patch 350, `srp_cone_v011w`).

## Evening fog numeric type

Original evening `volume_fog:environment_and_lights/volume_fog` has
`density_offset` float 5.2. Rain has integer 5; the native corpus happens to
contain only integers at this path. Preserve 5.2 with two exact new-file/path
exceptions in `release/build_content.py` (evening modes 2 and 4).

Verified against stock executable SHA256
`ac33d9937015c2299bf62cc6b127cb308b48a3475b30fff2ddd65479ae3bf153`:

- `survarium::object_volume_fog::load` starts at VA `0x2911c0`, takes the
  object in ECX and config at stack+4, and returns with `ret 0xc`.
- At `0x291362`, ESI points to `density_offset` at `0xa0ad84`.
- `0x29137b` compares the value's type word at +0x14 with 2. Float takes
  `movss` at `0x291382`; integer takes `cvtsi2ss` at `0x291388`.
- `0x29138c` stores the resulting float at object+0x178. The insertion path
  reads this float at `0x291531` and passes it in the fog parameter structure
  to `scene_renderer::update_volume_fog` at `0x29155b`.

The reviewed symbol and observed ABI inputs are in `tools/re-kit/v026g`.
This verifies type compatibility, not the fog shader's appearance.

## The rain on wet surfaces (2026-12-14)

The owner, of the rain's puddles: "I'd lean to authenticity even more": 0.11e's own, not a look of ours.

**How 0.11e draws it** (its stage_pre_rain::execute 0x628300 and effect_wet_surface::compile 0x7B99B0, read
in the retail code; vostok's 0.10b `stage_pre_rain.cpp` and `effect_wet_surface.cpp` say the same). Every
frame of a weather whose post material says `environment_use_rain`, at shading quality 1 or more, before
the ambient occlusion and the lights: a 128x128 rain shadow map from above along the rain's angles; the
normal target copied (technique 4); then technique 0, `wet_sufrace_normal_modify.ps`, over the normal
target, with `rain_density` the post material's `environment_rain_wet_intensity` (2 in rain) and
`rain_offset` a random walk (plus up to 0.75 every 0.5 to 1.5 s). Its source is vostok's 0.10b
`wet_sufrace_normal_modify.ps`, which compiles byte for byte to 0.11e's blob (`v011w.sh check`). Per pixel:

- exposure: four taps of the rain shadow map 1 m out along the pixel's normal (half their sum, at most 1);
- wetness = saturate(exposure x rain_density x mask) x up, the mask 1 for a surface facing up and its
  smoothness otherwise; the normal pulled toward up by up x wetness^4 / 4;
- the rings: two taps of `engine/rain_puddle_rings` (256x256x16, uncompressed), at world xz x 1.15 plus
  rain_offset and twice that, slice scene_time x 2 (sixteen frames every 0.5 s, blended), mip bias -3;
  their alpha and green less 0.5, x 10 x the slope's flatness, added to the normal's x and y (as written);
  streams down slopes from `engine/water_flowing_nmap` scrolled along `engine/rain_stream`;
- that perturbation times (0.7 + 0.3 smoothstep of the first metre) x rain_density x wetness x exposure,
  cut at 20 m (saturate(20 - depth));
- the roughness (the normal target's 7-bit field) 1 - saturate(smoothness x (3 wetness + 1) + 0.2 exposure).

So every surface under the open sky within 20 m takes the rings, and every one loses roughness (the ground's
general wet gloss); on the smooth ones, the puddle decals' (above), the probes' reflection breaks into the
rain's speckle. No material or decal key selects it: it is the G-buffer's.

**What the port drew before**: 0.26g's `wet_surface.ps`: one tap of its own rings (128x128x64 DXT5, two
animations for smooth and rough surfaces), no rain_offset, faded to nothing at 40 m by (1 - depth / 40)^2,
the perturbation 0.1 + 0.9 smoothstep, the roughness 9 wetness + 1; and the converted rain projects carried
0.26g's `rain_surface_intensity` 0.39 where 0.11e's is 2 (the same field: 0.10b's and 0.26g's pre-rain send
it as rain_density, their g-stage as the smoothness multiplier at shading quality 0). With wetness at most
0.39 its perturbation was a few per cent of 0.11e's.

**The port**: exe patch 130 compiles a second twin round of effect_wet_surface (technique 6:
`wet_sufrace_normal_modify_v011w`, 0.11e's program built for 0.26g's targets, `TARGET_026G`: the roughness
read from and written to the surface parameters' y, the normal to the normal target; and 0.11e's rings,
streams and flowing normals, `textures/ported/v011w/engine/`, pack `v011e-radar-fog@19`), and its wet pass
applies it on a 0.11 weather's scene (patch 350's map). The day and evening say `use_rain` false, so their
pre-rain draws nothing, as 0.11e's; v0.11-skhid is no 0.11 weather. `v011w-renderer-1.json` gives the rain's
projects 0.11e's wet intensity 2. The shading-quality gate stays (0.11e has it).

**Measured** (headless, map 517, 1280x720, the "Fixed cameras" settings with ambient occlusion 3; 0.11e's
rig with its ambient occlusion stage on; `private/renders/v011-rain-rings/`, sheets and numbers in
`sheets/`): the puddles now carry 0.11e's ring speckle, the same shapes and scale, and it animates (the
temporal deviation of the luma over eight frames on the puddle under the grass, 0.11e 6.0, before 3.1,
after 4.3; at the owner's settings, lighting 2 and post-process 3, 4.4). 0.11e's rings are still darker and
denser on its smoother, brighter puddle (its mean luma there 80, the port's 73): that is the puddle's own
lighting (the probes' reflection on the decal), not the wet pass, which is 0.11e's program. Whole frames
move by under 0.2 of 255 against 0.11e (the rings are random in phase); the views under a roof do not change.

## The sun of each weather and the god rays (2026-12-14)

The owner: "i feel in 0.11 vostok sun was different on all 3 weathers", "sun rays (not even godrays) are a
bit too hard and sky is a bit too white", "I remember evening being a bit less bright". Read from 0.11e's
`projects/level_03{,_evn,_rain}/client_project.lua` (the light `environment_and_lights/sun`) and its post
materials `post_process/level_03_{day,evn,rain}`, against rev97's projects (`v011w_level_03/day_5`,
`_evn/evening_5`, `_rain/rain_5`):

| | Day | Evening | Rain |
| --- | --- | --- | --- |
| 0.11e sun: colour, intensity | (0.918, 0.722, 0.522), 1.29 | (0.973, 0.573, 0.322), 0.75 | (0.973, 0.973, 1), 0.07 |
| 0.11e sun: rotation, to the sun | (2.481, 0.880, 3.138): 38.0° up, azimuth 219.7 | (2.830, 0.286, -3.121): 17.5° up, 253.3 | as the day |
| linear sun, colour^2.2 x intensity | (1.07, 0.63, 0.31) | (0.70, 0.22, 0.06) | (0.065, 0.065, 0.07) |
| ours (sun_color, sun_intensity, sun_angle, sun_position_azimut) | the same | the same | the same |

Each weather has its own sun, 0.11e's, and both builds light with colour^2.2 x intensity (0.11e's sun.ps
`convert_to_linear_space(light_color)*light_intensity`; 0.26g's loader raises `sun_color` to 2.2 and the
composition takes it times the intensity); the composition is 0.11e's sun equation. So are the rest of each
weather's numbers: the sky's to-sun intensity (the sun's, both builds), the four scattering multipliers, the
inscatter distance, the skylight, probe multipliers, clouds, ambient occlusion, bloom, lens flares, grain,
the filmic curve and dark desaturation (`srp_renderer_v011w`, from the same materials), the grading
textures (the same bytes) and the exposure (0.26g's luminance chain is 0.11e's: the mean of the luminance
+ 0.001 over 256x256 reductions, adapted linearly; the post clamps it to [0.09, 0.4] as 0.11e).

**The god rays were not 0.11e's.** 0.11e draws them once a frame in its post stage (stage_postprocess::execute
0x607160) and its post blend adds them; 0.26g draws them at the end of both atmosphere stages and adds
them over generic0 each time (`god_rays_apply.ps`, blend ONE, ONE; renderer-026g.md section 8), and its post
blend adds the same target again (`t_light_scattering_result`, the twin's too). On the 0.11 weathers the
sky had them three times, the ground twice. And 0.26g's `god_rays.ps` fades them by (1 - d)^p at screen
distance d from the sun where 0.11e's fades by exp(-20 d^p) (p the weather's attenuation: 3, 2.2, 1). The
added light, the segment toward the sun all sky, ours (three times) against 0.11e's:

| d | Day | Evening | Rain |
| --- | --- | --- | --- |
| 0.1 | 0.233 / 0.117 | 0.854 / 0.321 | 0.240 / 0.015 |
| 0.3 | 0.063 / 0.039 | 0.330 / 0.056 | 0.153 / 0.0002 |
| 0.5 | 0.015 / 0.003 | 0.108 / 0.002 | 0.086 / 0 |

(the sky's own luminance, 5° to 80° up: 0.08 to 0.44 by day, 0.11 to 0.43 in the evening, 0.19 to 0.53 in rain). Exe patch
350 now draws them as 0.11e on a 0.11 weather's scene whose profile names 0.11e's post: the sky stage draws
none (`atmosphere.god_rays`'s `skipped`), the geometry stage draws the mask and the rays with technique 4,
a twin of technique 1 effect_god_rays compiles with `god_rays_v011w` (0.11e's program for 0.26g's inputs,
`shaders/v011w/god_rays.ps`, pack `v011e-radar-fog@20`), and no apply (`atmosphere.god_rays_apply`'s
`skipped`): the post blend adds them once. 0.26g's `engine/sun_rays` holds 0.11e's squared (green and blue
exactly, red within 0.08), so the twin reads it as 0.26g's program does where 0.11e squares its own.

**Left as they are**: 0.26g's sky dome vertex shader, which the sky twin keeps, has no +77.5 km lift of
0.11e's `atmosphere.vs` (the dome, 1000 km across, the same mesh and uv in both): 0.11e's horizon ring
shows at 4.4° above the horizon and each table row a little higher; computed over the three weathers' tables,
the port's sky is 1 to 5 % brighter, its saturation the same. The sun's shadow is 0.26g's (patch 341's tent
filter, 7, 5, 3 and 3 texels across the cascades) where 0.11e's sun.ps filters with a turned 16-tap disc.

## The lamp cones (2026-12-14)

The owner, on the day's Free for All (map 512, the lamp under the checkpoint's canopy at (20.2, 3.9, 28.4)):
"lamps used to have a different cone on 0.11". The lamp's light is 0.11e's (its `spot_light` record, range 5,
umbra 1.365, penumbra 1.887, falloff 3.06, intensity 0.54, is the same in 0.11e's `level_03`, and 0.26g's
spot program takes `range / sin(penumbra / 2)` as 0.10b's `stage_lights.cpp` does); the cone is not. Since the
versions moved onto the live port's models (2026-12-11) their cones were the live day's visual and material
(`ported/v011e/editor/cone`, `fx/cone_volume_material`), which no material key sends to 0.11e's program: 0.26g's
`forward_volume_cone_base` drew its wedge, (spot falloff - 0.1) x 0.1 x the volume alpha, over the whole near
side of the 3.2 m cone, a broad bright triangle on the wall below the lamp.

0.11e's program alone was not enough (it was what drew "next to nothing" before): it multiplies the spot falloff
by `fx/sphere_falloff` at the tangent-space view direction, bright only where a face looks at the camera, and
from below the lamp that is the cone's far side. 0.10b's `effect_fstage_volume_cone_base_materials::compile`
sets `D3D_CULL_NONE` after `compile_begin`; 0.26g's (0x1DD410) sets no cull mode, and its `compile_begin`
(0x1CD0B0) takes the effect config's `cull_mode`, else the configuration's, so the far side was culled.
`v011w-cones-1.json` gives the versions their own cone, `ported/v011w/editor/cone`, whose material copy says
`srp_cone_v011w` and `cull_mode` 1 (D3D11_CULL_NONE), after `breakable-lamps-v011w-1.json`, which finds the
cones by their old name. Measured (headless, 1280x720, the owner's settings, map 512, the east hangar lamp
of "Fixed cameras", `radar_011e_east_hangar_lamp`, against 0.11e's day frame there; mean luma of 20-pixel rows
under the lamp at y 400 to 500, the shaft's centre / the wall left of it):

| | y 400 | 420 | 440 | 460 | 480 | 500 |
| --- | --- | --- | --- | --- | --- | --- |
| 0.11e | 95 / 30 | 84 / 33 | 81 / 42 | 69 / 42 | 57 / 50 | 46 / 48 |
| 0.26g's program (before) | 86 / 33 | 75 / 30 | 77 / 50 | 69 / 66 | 60 / 68 | 49 / 57 |
| 0.11e's program, back faces culled | the wall alone: 51 at the centre, 35 beside it | | | | | |
| 0.11e's program, both sides (now) | 72 / 27 | 48 / 30 | 81 / 38 | 79 / 38 | 70 / 51 | 56 / 50 |

The wedge beside the shaft is gone and the shaft is 0.11e's narrow dusty one; its brightest part sits about
40 px lower than 0.11e's. Not traced: 0.26g's `vertex_base` turns the tangent frame with the normalised
columns of the world-view matrix, 0.11e's with its rows as they are, so on the cone's (1.7, 1.162, 1.7) scale
the two frames differ a little. The live day keeps 0.26g's cones (its material has neither key).

## The lamps' light behind walls (2026-12-24)

The owner, map 512's locker room: "horizontal split and some lines are of different color". `spot_light(5)`
hangs in the room above; its light passed the ceiling and reached the walls down to y 2.07. The records are 0.11e's,
which reads a tenth of their `z_bias` (renderer-026g.md 4.4); `v011w-lamp-bias-1.json` gives the 13 lamps that tenth.
Their brightness is as it was.

## The crickets (2026-12-24)

The owner, on the evening: the cicadas never stop and are "deafening". The four `object_sound` crickets
(`scapes/creatures/crickets_01` at (-57.8, 5.8, 30.9) and (78.6, 8.8, -41.5), `crickets_02` at (14.1, 1.1, -70.1) and (78.6, 1.2, 31.5)) stand
where 0.11e's `level_03_evn` has them, and the recordings are 0.11e's byte for byte: one stereo loop each, 33 and 30 s,
no pauses or variations in either build. The two engines read their `.raw_options` (`spl_preset` default, `spl_value` 25)
differently.

- **0.11e** (`calculate_hdr_audio_frame` 0x0014d700, PDB names) works in decibels: loudness L = `spl_value`
  + 4 log10(the sample's `.rms` now, at least 0.01) - 20 log10(distance, at least 1 m); volume = 2^((L - top) / 20). The top is
  the power sum of all sounds now, at least 62 dB, and falls by at most 30 dB a second. The preset's curve is not used for the volume. A sound
  gets a voice only while L is over 2 dB, so the crickets start within 11.3 m (`_01`) and 11.7 m (`_02`) at their loudest moment,
  8.2 and 9.2 m at the median one. A voice once given is kept until the volume falls under 0.01.
- **0.26g** (0x5C7A0) never makes a volume from `spl_value`: the gain is 1 to 2 m, then 2 / distance (preset `default`), times
  `volume_k` (absent: 1), heard to 200 m. 0.26g's own options for the same two recordings say `volume_k` 0.09.
- **Stereo:** 0.11e sends the two channels to the two ears whole (0x00142f04); 0.26g pans them at constant power, 3 dB less.

`v011w-crickets-1.json` gives the two sounds a preset of their own, `sounds/spl/v011w_crickets`, that holds 0.11e's volume in
a quiet scene, 0.251 x 2^-log10(distance), x 1.414 for the pan; from 8.7 m (the median start) it falls to 0 at 11.5 m (the loudest).

| distance | 0.11e, x 1.414 | before | now |
| --- | --- | --- | --- |
| 2 m | 0.29 | 1.00 | 0.29 |
| 5 m | 0.22 | 0.40 | 0.22 |
| 8.7 m | 0.19 | 0.23 | 0.19 |
| 20 m | silent; 0.14 once started | 0.10 | silent |
| 50 m | silent; 0.11 once started | 0.04 | silent |

Left out: 0.11e keeps a started cricket playing when the player walks away, quieter by only 1.8 dB for each doubling of the
distance, and gunfire turns it down for some seconds or, from far enough, ends it. 0.26g has nothing for the gunfire, so a kept cricket
would play to the end of the match. It could be kept: 0.26g starts a voice on the curve alone over 0.01 and never ends one with
`can_be_displaced` false, so the whole of 0.11e's curve divided by 17 with `volume_k` 17 starts at 11.5 m and stays. Computed
from the code and the files; neither build was listened to for this.

The same reading makes the other sounds of the v0.11 ports with only `spl_value` too loud near their source
(`ported/v011w` and `ported/v011e`: `creatures_line`, `metal_construction`, `industrial_space`, `wind_in_trees_wood_squeak`,
`wind_whistle`, `rain_inside_building_point`, `thunder_big_line`); they are unchanged. Chemical Plant's evening crickets are 0.26g's own
(`crickets_main_lvl_01_01` to `_03`, `volume_k` 0.05, 0.05 and 0.1) and are not affected.

## The shade on the walls (2026-12-14)

The owner, in the checkpoint's ground-floor room by the stairs (pos 9.1 0.9 27.3 on the day's map 512, then
6.1 to 8.4 0.9 26.8 to 27.5 on the rain's Research, 706): "there is some baked shadow which looks wrong",
then "there is shadow from the roof", "it moves with camera", "which makes the image unstable", "we should
have already fixed that on London". Three things darken those walls; headless captures at his poses, 2560x1440,
his settings (ambient occlusion 1, lighting 1, shadows 1, post-process 2):

- **The dark lower half of the walls is their paint.** `tiled/stucco/stucco_07_7`, the room's walls
  (`level/03/kpp`), is a whitewashed wall over a dark grey dado with a straight top edge; the port's file is
  0.11e's byte for byte and the model's UVs are 0.11e's. With the ambient occlusion off the edge is as sharp,
  at the same height on the wall from every pose. 0.11e draws it so; nothing changed.
- **The shadow from the roof is the ambient occlusion at quality 1.** 0.11e's ring program (above) compares
  depths at four rings of fixed pixel steps scaled by the depth, so a wall pixel within a ring's reach of the
  nearer ceiling or floor on the screen counts it as an occluder: a hard band along the wall's top and bottom
  edges whose width on the wall follows the camera, and a lighter frame along the screen's edges. On the rain,
  light with the occlusion against without it down a column across the left wall's top edge (40-pixel steps
  from the screen's top): the ceiling 1.01, 0.89, 0.77, 0.58, the wall 0.54, 0.76, 0.81, 0.92, the rest of
  the wall about 0.95; with the hemisphere program (quality 2) 0.96, 0.91, 0.81, 0.76, then 0.73, 0.91, 0.94,
  0.99, the rest 1.00, and no frame. Patch 240 draws the hemisphere at quality
  1 too (0.11e draws the ring program there).
- **The vignette.** `vignette_effect_power` 1 (0.11e's), which 0.11e's post draws as (1 - r^2)^((1 + power) /
  10): the same walls 4.5 % darker in the picture's corners, 2 % at the middle of its top edge, than with 0.
  `no-vignette-1.json` takes it out as it did on London and the other ports (renderer-026g.md 10).

Since revision 97 none of the room's inputs changed: its probe (`environment_probe(33)`, a box of 0.11e's
size and multiplier), lights, decals and wall material are the pack's of then, and of today's renderer
changes (#3988's god rays, #3976's temporal AA, #3965 and #3981's hi-Z, #3949's SSDO filter) none draws a
shade fixed to the screen there: the god rays add light, the v0.11 weathers' temporal AA is 0.11e's own
program, hi-Z culls, and SSDO needs ambient occlusion 3.

## Filmic tone mapping on these weathers (2026-12-23)

`srp_tone_mapping filmic` leaves a 0.11 weather its own curve: 0.11e's, on red, green and blue apart, as
Classic draws it (technique 1 of the post blends under either choice). It is a filmic curve already, and it
is what gives the maps their colour. It carries 1/2.2, and around 0.05 its slope in log space is 0.67
against 0.45 for the plain gamma, so it strengthens the colour of shade and middle tones about 1.5 times and
weakens it near white.

- **What went wrong**: filmic-meter@1 had blends of its own for these weathers (`filmic_weather*`), which put
  the brightness alone through the curve and the colour through a plain 1/2.2. Shade and middle tones lost
  their warmth and sunlit walls turned orange: "this was warmer too" (the owner, on Radar's day). Red over blue
  against the live game at the barrels: 0.79 in the middle third of the brightness, 1.00 with the same
  picture's light put through the map's own curve. Since filmic-meter@2 the blends are gone, with the exe's
  fourth technique.
- **What the option still does there**: its meter (`filmic_histogram`) feeds the eye adaptation, without the
  darkest and the brightest 3 % of the picture. It may move the average by half a stop at most, and 0.11e's
  exposure is the average's 0.2 power, clamped to [0.09, 0.4]: at most 7 % of the light, about 10 % of
  the brightness on the screen, 2.4 % between red, green and blue. Estimated from eight pictures of Radar
  Station's day and evening: 1 to 6 % brighter, colour within 1.3 %. The option's hint says so.
- Vector and the other maps draw `filmic_blend`, another program: a test there says nothing about these. So does
  Vostok Radar Station (v0.11-skhid), which has 0.26g's own curve and no `srp_renderer_v011w` table.

## Rain stage boundary

The same stock executable verifies the existing rain-stage ABI rows:
`stage_rain::stage_rain` (`0x1ad830`) takes its receiver in ESI, stores EAX
(renderer context) at receiver+4 at `0x1ad83f`, and ECX (renderer) at +8 at
`0x1ad842`. `stage_rain::execute` (`0x1adb00`) takes the receiver in ECX,
preserves it in EBP at `0x1adb10`, and reads its context at `0x1adb52`.
Those four ABI inputs are now observed. No hook or executable change has
been made from these findings.

## Original post shader binding boundary

The unchanged 0.11e post pixel shader (SHA256
`3eefb58778b7932d90b8f4af638dcc077ab6b59a9076bfa45e3e44de55f976af`)
uses both filmic parameter vectors. Merely importing the original material
and replacing the native shader cannot supply them:

- Original `scene_shader_constants::set`, PDB VA `0x603ec0`, reads the first
  vector from post parameters +0x23c/+0x240/+0x244/+0x248 and writes host
  receiver+0x14 (`0x6040d6..0x604177`). The second reads
  +0x24c/+0x250/+0x254/+0x44 and writes host+0x18
  (`0x60417d..0x604214`). The final component is dark desaturation.
- Native constructor `0x1af7c0` still registers these two names at +0x14 and
  +0x18. Native setter `0x1afb10` never uploads either. The 0.21d PDB-labelled
  constructor/setter (`0x1258b4`/`0x125b1f`) confirm the matching class and
  the later setter's omission.
- The native setter takes the receiver in ESI, height lights in ECX, fade
  colour in EAX, and five stack arguments: mid tones, shadows, gamma scalar,
  grain float4 reference, environment reference. It returns with `ret 20`.
  Height-lights and fade fourth components are fixed to 1. Environment
  +0x1f8 supplies blueshift and +0x230 supplies bloom scale. Grain is still
  uploaded unchanged, through receiver+0x28.
- Native backend upload `0x132a90` takes backend in EDI, host in EAX and
  data reference at entry ESP+4 (`ret 4`). It checks the host's update marker
  against the backend singleton and uses reflected slot/size information.
  This is the folded scalar/vector `set_ps_constant` family (0.21d
  `0xda127`); the caller must supply the active backend and bound shader.

`tools/re-kit/v026g/check_post_constants.py <stock-exe>` executes the native
constructor and setter in Unicorn with intercepted string/host/backend
operations. It passes 64 cases with distinct vector components, confirms all
11 host offsets, eight uploads and the missing filmic pair (also the unused
eye-ray host). It checks stack cleanup and rejects a different executable
hash. This establishes the CPU contract only. Texture producers, colour
space, original presentation, scene ownership and actual GPU output remain
to be validated. No production runtime hook has been added yet.

## Original shader archive compatibility

Stock `shader_binary_source_cook::converted_shader_loaded` (`0x3dc950`)
accepts a continuation payload at entry ESP+4 and query result at ESP+8,
returning with `ret 8`. The original and native resource wrappers have the
same layout: u32 source-record count, then count times 264 bytes, then DXBC.
At `0x3dca69..0x3dca92`, the native loader computes that offset and stores
the bytecode pointer at resource+0x120 and remaining size at +0x12c.
The continuation's resource is +0xc. The two ABI rows are now observed.

`tools/re-kit/v026g/check_shader_wrapper.py <stock-exe> <bundle>` executes
these stock instructions for all seven imported files. Each resulting pointer,
size and DXBC byte sequence matches the hash-pinned source. This tests the
wrapper arithmetic after pinning, not the resource manager or GPU creation.
The porter additionally checks complete-file and DXBC hashes, chunk extents,
shader-model/stage consistency, safe names, and collisions with native shader
families. Original textures include their original options and all mip bytes.

The native `copy_image.vs` takes POSITION/TEXCOORD, while the original takes
POSITIONT/COLOR/TEXCOORD. The original's UV output is register 2; native's is
register 1. Reusing the original VS therefore needs the original fullscreen
geometry/input layout. Replacing only a PS or supplying the native quad to the
original VS has not been established as compatible.

## Original post quality and bokeh selection

Both authored weather materials enable `use_bokeh_dof`, `use_bokeh_image`
and `use_image_grain`. The earlier 5,528-byte shader (`3eefb587...`) only
covers quality 2 with grain, or quality 3 with bokeh disabled. At quality 3,
the weather settings select the 6,744-byte program SHA256
`8696aa4bd4c7ca1091957cd27659b1658e0a461d1a7c8014f2ba82a19fcae105`.

Original stage execute `0x607160` selects its effect at
`0x608445..0x60847a`: option singleton `0x8c20d70`, quality +0xc0;
post parameters in EDI, bokeh DOF +0x21, bokeh image +0x2c, grain +0x2d;
stage in EBX, effect array +0x80. Quality zero disables all three flags;
otherwise bokeh image requires DOF. `check_post_selection.py` in
`tools/re-kit/v011e` executes these original instructions for all 32 input
combinations and resolves the selected original catalog permutation. It
passes, with authored weather quality 0/1/2/3 hashes respectively
`4afab015...`, `88a0cc79...`, `3eefb587...`, `8696aa4b...`.
Live captures now confirm the quality-3 selection in both weather variants;
see the GPU round-trip evidence below.

The quality-3 weather program's resources are position t0, grain t1, frame
t2, luminance t3, scattering t4, bokeh image t5, lens flares t6, grading 3D
t7. It does not sample `t_blurred_frame_color`; quality-1/2 programs do.
Its active constant-buffer values additionally include `bokeh_dof_parameters`
at +176; grain and filmic offsets remain +256/+272/+288. Consequently, the
quality-2 texture-slot description above must not be used for quality 3.

Native DOF constructor/setter `0x1af590`/`0x1af6d0` were checked against
0.21d `0x1256f9`/`0x1257e3` and executed in the extended
`check_post_constants.py`: 64 additional cases pass all four host offsets,
upload values and `ret 24`. The native setter retains bokeh radius/density
and uploads them unchanged; it hardcodes focus power to 1.0. Receiver ESI,
highlights reference EAX, stack scalars distance/region/near/far/radius/density.
The constructor uses EDI. These names and observed ABIs are in re-kit.
Whether the actual native post-stage caller supplies the authored weather
values remains a capture/integration check; constructor/setter tests do not
prove their runtime inputs or shader binding order.

## Original post replay: GPU round trip passed (2026-11-12)

The owner explicitly authorized concurrent isolated GPU captures ("no you have
enough GPU"). Jobs still run sequentially on dummy Xorg with at least 2.5 GiB
free VRAM. Both initial reference batches completed: 32 poses × two frames per
weather, 128 frames total. All actual positions, directions, FOVs and resolutions
match; see `/tmp/v011-weather-reference/original-camera-validation.json`.
Initial references are frozen and unchanged. Their frozen-manifest hashes:

- evening: `a674c3bb21645b503662a7b3af60146d6a7aa4204e811b2d4c58f1db37e79a65`;
- rain: `8bf442cb50ee0c7e34e53d8daefd094c944bdd7a51d868375168916ccecb41fd`.

Live diagnostics found two capture defects. The 0.11e initialization path never
armed buffer readbacks, so the first diagnostic batches contained only images.
It now enables the original-client observer without native stage hooks, and the
runner rejects missing post-stage evidence. The grading volume has three mips;
readback now records the full volume chain, preserving the existing mip-zero
format. Replay reads the actual `.post-output` filename. Additional diagnostic
captures went into new `rich/armed-*` and `rich/full-*` folders; earlier frozen
images were not replaced.

Full observer SHA256:
`43b89a5d33ff10e054b5d7409a6f8f73ab8e4ee04348dd4dae18b7b4d385e8bc`.
It builds with `-Wall -Wextra -Werror`. The CPU packet/comparator check passes,
including eight rejection cases and missing volume-mip coverage.

All eight original post draws (two poses × two frames × two weather variants)
use unchanged quality-3 PS `8696aa4b...` and copy-image VS `29abfee6...`.
Their full-mip packets replay on the GPU with **zero differing bytes** in every
3,686,400-byte 1280×720 R11G11B10 target. Results and input hashes:
`/tmp/v011-weather-reference/post-replays/results.json`, SHA256
`520206f6dc04ce5a3b0b1bc8dfa61b70b3e41d15c820cf791d97e614e79cd313`.
This proves the original post draw with original inputs; it does not establish
native scene-input adaptation, whole-renderer parity or moving-rain parity.

Original rain diagnostics confirm five shells in each captured frame, radii
5, 6.6000004, 8.4700003, 10.6480007 and 13.1769009, density 0.8 and speed 2.
All five share one scene time per frame, and time advances between frames.
`original-rain-layers.json` records the constants, geometry and camera evidence.
These are fixed-camera captures, not a walking test.

The native baseline uses the existing scratch content build 57. Its first
server startup correctly rejected minimum revision 56. Only the private capture
EXE's declared revision and PE checksum were aligned to scratch 57, with the
server and test bot matching; source REVISION and release state are unchanged.
`native-scratch-revision.json` records exact hashes and changed offsets.

The current queue is `/tmp/v011-weather-reference/complete_queue.py`, log
`complete-queue.log`: native baseline plus shader-state captures, image
comparison, then the original 128-position sweep. Native renderer integration
and walking-rain verification remain outstanding; nothing was released.

## Native baseline and pre-post deficit (2026-11-12)

Both native baseline batches completed: 32 matched poses × two frames for
both weather variants. These use the version-1 content baseline, not the
version-4 atlas/shader asset pack. Camera validation and comparison completed;
`/tmp/v011-weather-reference/baseline-report/{evening,rain}.json` contain all
64 per-weather results, with `*-worst.png` contact sheets. Mean display RGB
RMSE on the fixed comparison mask is 0.2033916655 for evening and 0.1366797850
for rain. These are baseline measurements, not acceptance thresholds.

The deficit is present before post-processing. Matching captured
`t_frame_color` inputs are both R11G11B10_FLOAT; the fixed comparison mask has
no nonfinite pixels. Mean linear luminance:

| Weather / view | Original | Native baseline | Native/original |
| --- | ---: | ---: | ---: |
| Evening / factory interior | 0.0164660024 | 0.0051916427 | 0.315295 |
| Evening / north yard | 0.0246467974 | 0.0090967289 | 0.369084 |
| Rain / factory interior | 0.0123134693 | 0.0036365242 | 0.295329 |

Receipts are `evening-post-frame-comparison.json`,
`evening-yard-post-frame-comparison.json` and `rain-post-frame-comparison.json`
in `/tmp/v011-weather-reference`. This localizes a significant difference
upstream of post; it does not identify one lighting producer as the sole cause.
Original composition consumes encoded R10G10B10A2 light accumulators, whereas
native composition consumes linear R11G11B10 accumulators and adds sun lighting
there. Their raw accumulator bytes cannot be compared as equivalent radiance.

Native evening grain is 0.06 at this resolution although the imported project
correctly retains the authored intensity 0.09. The stock environment loader
`0x34e1e0` reads `image_grain_intensity` at `0x34f36f` and stores it at
record+0x20c (`0x34f399`); record and config are entry stack+4/+8. The native
post stage at `0x1b24da..0x1b251c` multiplies authored intensity by a selected
integer rendering option and the stock float 1/1920. For selected value 1280,
this explains 0.09 becoming 0.06. The option's identity is not established by
this bounded check. `check_post_constants.py` passes 30 real-instruction grain
cases in addition to the existing 64 scene and 64 DOF cases. Loader and input
findings are recorded in the 0.26g re-kit.

The post replay preparer now supports explicit named texture substitutions
from another captured draw. It preserves the original shaders, geometry,
constants and all other textures, requires identical storage/view contracts,
hashes every input, and labels the result as an input sensitivity experiment.
CPU checks pass unchanged-input identity, changed-input propagation and 11
rejection cases. Eight native-frame/native-frame-plus-luminance experiments
(two views × two weather variants) are prepared at
`/tmp/v011-weather-reference/input-substitution`, queued after the original
sweep. They have **not yet executed on the GPU** at this checkpoint and do not
constitute a runtime adapter.

The current native stage captures lack vertex geometry/full-mip/rain-count
flags. The private runner now sets those for subsequent launches; the existing
stage buffers remain useful for the measurements above. Production renderer
integration, a final native sweep and moving-camera rain verification remain
outstanding. Nothing was released.

## Live original-post diagnostic bridge (2026-11-12, tests queued)

The porter now has a reusable original-post command list (`post_replay.h`) and
an opt-in native observer bridge (`original_post_live.c`). Both compile under
MinGW with `-Wall -Wextra -Werror`. This is diagnostic code outside the client
patch arena; no production runtime hooks or release change are included.

The bridge selects the exact observed native composition/post bytecodes,
retains current-frame depth, and validates texture dimensions, formats and mip
chains before using live frame/luminance/grading data. It packs native linear
scattering for the original shader, uses original grain/bokeh assets and
weather constants, updates grain phase, executes the unchanged original VS/PS,
and copies the private result into the native post target. Native drawing is
retained when an input contract fails. It runs only with the private capture
camera enabled. Lens flares are absent and native downstream presentation
remains; neither full appearance nor moving-rain parity is established.

The reusable command-list harness checks malformed packets, repeated draws and
restoration of viewport/rasterizer/CB/SRV/VS/RT/topology. Eight GPU comparisons
against the existing exact original post outputs are queued in
`run_input_substitutions.py`, after the remaining source sweep. Only if all
match does `run_live_original_post.py` launch two poses × two frames for each
weather in `/tmp/v011-weather-native-original-post`, using the unchanged
version-1 baseline content to isolate the shader change. No live-test pass is
claimed yet. Build inputs and DLL/EXE hashes are in
`/tmp/v011-weather-reference/live-post-build.json`.

All three evening reference sweep batches are now frozen (125 new locations,
plus three reused initial cameras). Rain sweep batch 1 is running at this
checkpoint. Initial references remain unchanged.

## Original gamma copy and pack 5 (2026-11-12)

Captured final-copy instructions establish another adapter requirement:
original `copy_image.ps` SHA256
`685c00b3451a1fb3291f40696e7b4ae34b0b18f6bad32ab62e634b5f8f9cb451`
computes `pow(abs(color), 1/(2.2*gamma))`; native `495af559...` computes
`1.055*pow(abs(color), 1/(2.4*gamma))-0.055`. Their UV inputs are registers 2
and 1 respectively. The observer calls this `.present-draw`, but the original
archive's separate `present.ps` (`0a747779...`) is a plain blit. It cannot
supply the observed gamma conversion. The captured post output equals the
captured gamma-copy input byte-for-byte in all eight inspected combinations
(two views × two weather variants × original/native); those views provide no
evidence of another intermediate image modification.

Pack `v011e-radar-weather@5` adds the unchanged original gamma-copy shader.
All 6,005 version-4 overlay files remain byte-identical; only
`shaders/sm_4_0/copy_image_v011w.ps/<67 underscores>` is added (6,006 total).
Pack JSON SHA256:
`e002c5352c079e6c00183ccab24d79af5edadf8bd93969ff70cd4f4992347a7a`.
The manifest row uses version 5. The stock-wrapper Unicorn check passes all
16 original shaders. The manifest content build passed at
`/tmp/v011-weather-content-gamma-v5`. This is a local QUICK-BUILD: mounted
players-file verification, site pages and item tables were not requested; it
is not release validation. Patch SHA256:
`79603a9fd8c419a0b768131e4ce137a41692f90e4fc147b309e4e8c2e686ad15`;
server-data SHA256:
`993e40504ef82d95040133820e41008aa7799870b69db06520570982238bb8d7`.

The diagnostic bridge now requires paired post/gamma-copy packets, validates
the current device and full viewport, and draws the original gamma copy only
after a successful original post in the same frame. It copies the live gamma
constant and current input, preserving native context state. Both programs
compile with warnings treated as errors. CPU packet checks pass presentation
preparation plus 13 rejection cases, including missing/different-frame quad
sources. The presentation packet explicitly derives its TL quad from the same
frame's original post capture. All eight original-post and eight original
gamma-copy command-list GPU comparisons passed byte-for-byte, including
repeated execution and native-context restoration. This establishes geometry
reuse for these eight captured gamma-copy draws. Result manifests:
`command-replays/results.json` SHA256
`423a9e41c81f21f2fd89c3028ca5def92e30e26125c1420e1f0a8dcfb2340787`,
`presentation-command-replays/results.json` SHA256
`b83216d5b833b45ed1df5de609fe5d6c831c2279e7c95c405f15f8dd5a78d52a`,
both under `/tmp/v011-weather-reference`.

The original skylight bytecode provides a useful next boundary: its pixel
shader reads only normal XY and performs the same sphere-map reconstruction,
then uses original skylight basis vectors. Its original vertex shader is
`9dab4eced49b2980e4e70843a6f42e9f59a84bf6e696121bc0c931e685a9f6f4`,
with POSITION float4/TEXCOORD float2 inputs, UV output register 1 and basis
outputs 2/3/4. Its sole constant is `skylight_parameters6` at b0 offset 0.
This shader was extracted and hash-checked against the 0.11e catalog in
`/tmp/v011-weather-source/skylight-vs-original.{dxbc,json}`. This is binding
analysis, not a skylight implementation or a visual-parity result.


## Completed GPU diagnostics and source sweep (2026-11-12)

The earlier queued checks are complete. The live original post/gamma bridge
executed 660 paired draws for evening and 480 for rain, with zero rejections.
Each capture has two views and two frames; camera position, direction, FOV and
resolution agree with the original and native baseline. Reports and contact
sheets are `/tmp/v011-weather-reference/live-post-comparison/{evening,rain}.{json,png}`.
The live test deliberately retains version-1 content to isolate the shader
change; it does not validate version-5 content in play.

Display RGB RMSE (baseline → bridge), first frame:

| Weather / view | Baseline | Original post + gamma |
| --- | ---: | ---: |
| Evening factory | 0.104025 | 0.099595 |
| Evening yard | 0.112383 | 0.111317 |
| Rain factory | 0.083476 | 0.076492 |
| Rain yard | 0.066650 | 0.064147 |

The modest improvement does not resolve the dark lighting. Rain factory mean
luma is 0.07751 versus original 0.12991; rain yard is 0.09692 versus 0.15071.
Screenshots were visually inspected. Lighting before post-processing remains
the next boundary; neither full renderer parity nor moving-rain parity is
established. The bridge remains a diagnostic, with CPU scattering conversion,
absent lens flares and no production scene lifecycle integration.

Eight controlled native-frame/native-frame-plus-luminance substitutions also
finished. Each pair produces identical output in these views, consistent with
the observed exposure clamp; this is not a general luminance-independence claim.
Metrics: `/tmp/v011-weather-reference/input-substitution/metrics.json`, SHA256
`5a1d4b621db33957f5243b45765bab6d0f4d3e499e2cf530488b98a4d8951c57`.

All six original sweep batches completed. Frozen file hashes and actual camera
metadata were verified: 500 new frames plus 12 reused initial frames, covering
128 locations per weather variant. Receipt:
`/tmp/v011-weather-reference/sweep/completion-receipt.json`. Initial originals
remain unchanged. A final native sweep is still required after renderer fixes.
Nothing was released.


## Exact original skylight replay (2026-11-12)

`replay_skylight.py` now prepares the unchanged original skylight VS/PS for the
reusable D3D11 command list. The first diagnostic reconstructed the clip quad
and omitted depth/stencil state. RGB on pixels changed by the captured draw
agreed within one 10-bit step, but alpha and about 1,000 untouched pixels per
view differed. This was not accepted as full equality.

Additional isolated original captures established the missing contract:
RGB-only write mask 7; depth disabled; stencil enabled with reference 0,
read mask 255, write mask 0, NOT_EQUAL on both faces and KEEP for every stencil
operation. The bound surface is R24G8_TYPELESS with a D24_UNORM_S8_UINT view.
The original quad uses POSITION float4/TEXCOORD float2, stride 24, six R16
indices and front-face culling. Its captured VS bytecode equals the catalog's
`9dab4eced49b2980e4e70843a6f42e9f59a84bf6e696121bc0c931e685a9f6f4`;
its VS constant equals the original PS's `skylight_parameters6` bytes.

The default preparer now requires the captured geometry, VS constant,
write mask and stencil state/surface. Reconstruction remains an explicitly
labelled experiment. Eight complete GPU replays (two views × two frames ×
two weather variants) match every target byte: zero differing bytes out of
3,686,400 per draw. Both existing post/gamma regression paths also remain
byte-identical after extending the shared command-list implementation.

Evidence under `/tmp/v011-weather-reference`:

- `skylight-state-replays/results.json`, SHA256
  `857a012bb1745fb03a5a591f5ee6775e2f01bff3ed1f364bced4dccfd7644ede`.
- `skylight-state-replays/restore.json`, SHA256
  `be5ed04dc18f8f26c665ec70a2d99705cfe871f917556ff1bb9e98318ca5768a`:
  additional GPU test verifies depth/stencil reference, blend factors/mask and
  the previously checked context state after two executions; output is exact.
- `skylight-state/completion.json`: frozen file hashes and actual camera
  metadata verified. Frozen manifests: evening
  `13c7a4ed39ff857dd1181b662c27d6f47a736f919842afe37feee0001d81e897`,
  rain `1114c17ffd9430c4dbdd941a689279d4013b03f5ebab79411852aed52a102e2b`.
  Earlier original references remain unchanged.

The DLL and command-list harness compile with `-Wall -Wextra -Werror`.
CPU preparation checks pass the valid captured draw and 14 rejection cases.
This verifies an original pass in isolation, not native skylight integration.
Next: provide its native depth/normal/AO inputs, preserve the original encoded
light accumulation and probe ordering, then compare the live result. The
post/gamma bridge remains the only live original-shader diagnostic added by
this weather work; production integration, final native sweep and moving-rain
parity are still outstanding. No release or weather PR was made.


## Original temporal SSAO and connected skylight (2026-11-12)

The captured 0.11e weather profile uses temporal SSAO. The older diagnostic
`legacy_ssao.c` runs accumulation/spatial upsample without temporal history;
it is not a complete producer for this profile. The actual original draws are:

| Stage | Pixel DXBC SHA256 | Targets |
| --- | --- | --- |
| Accumulation | `0420583bf092cbf6d2cda26fa446e58be777980f32c5bc7af40649317a562f85` | half-size R16G16_FLOAT |
| History mask | `c8e117ebc6186d7184631beab59ca9981be8362452f5aa845348d19fede383c6` | half-size R8G8_UNORM |
| Temporal resolve | `5a022edc69d5e2c3e9452dea90de45cd8c07fb45040b621daacb441ddf680326` | full-size R8G8_UNORM AO and R16_FLOAT depth |

Accumulation retains a full-size viewport over its half-size target. Its
original `post_process0.vs` is `3f081e9239ab97ad23d8f329e15703e398804b18e74a90c5c95de6062c1a7cb0`,
using a 36-byte POSITIONT/eye-ray/UV quad. Mask/resolve use the 24-byte clip
quad and `81ac78836039e3e79ee8e5fa150d9689ea18417b50b24453ba39325bc4c116af`.
Temporal resolve retains LESS_EQUAL depth testing without depth writes and
nonzero-stencil coverage. Both MRT outputs are required by the history loop.
The shader fixture now extracts 82 unique original programs across 26 families.

`replay_ssao_011e.py` prepares all three captured pass contracts;
`replay_post_command.exe` supports their geometry, viewport and second target.
All 24 independent GPU draws (three stages × two views × two frames × two
weather variants) match the original bytes, including temporal depth output.
The shared harness still passes the existing post, gamma and skylight cases.
CPU preparation checks pass three valid paths and 31 rejection cases. Strict
MinGW builds pass for the observer, command-list harness and new chain harness.

`replay_ssao_chain.exe` connects GPU-produced accumulation and history mask
to temporal resolve, then its GPU-produced AO to the unchanged skylight pass.
All eight chains match original AO, saved depth and skylight output byte for
byte. The executable runs each chain twice. Twenty-four same-frame captured
producer/consumer links were also independently checked byte-for-byte.
Previous-frame AO/depth remain captured inputs; these tests do not establish
history initialization, camera motion, native integration or scene teardown.

Evidence under `/tmp/v011-weather-reference`:

- `ssao-replays/results.json`, SHA256
  `cfc00eee2876d68de74d636dfb88d1bcad5b60e6712f32558b34770add970dac`.
- `ssao-replays/lineage.json`, SHA256
  `6073e0107d986e3fd86cf93d8d38703649653f91a452d2cd59541ffb510d6752`.
- `ssao-chain/results.json`, SHA256
  `4d3dab32fedddccbb1947ed9345f48eb0b86a6338ed90092ca84bccb3a9a712c`.
- `ssao-state/completion.json`: actual cameras and all frozen files verified.
  Frozen manifests: evening
  `c4151dca0aab9c7fe480a663addf6879a34e0a5390d42b3f05e89d65b55a4920`,
  rain `e1a44bf75cba4dcd758e0f51e0414df6082bfc29eb9aecd50d39430558815031`.
  Earlier originals remain unchanged.

Original build-884 PDB identifies `stage_ambient_occlusion::execute` at
0x00704940, 1717 bytes, and `execute_disabled` at 0x00704530, 228 bytes;
these identities were added to the 0.11e re-kit. The former's bounded original
instruction listing is `/tmp/v011-weather-source/ssao-execute-original.asm`,
SHA256 `0192dee57e9ea43c3a8ae7672cd00b455517e13b9a6654b062bc7b42ed3f34fa`.
The original source catalogs have identical `effect_ssao_filter4x4.cpp` MD5
`7ce10a018bfb83fb5e9316b846d8c43a` in 0.10b/0.11e, but different
`stage_ambient_occlusion.cpp` hashes: `0a7590133c06b33627eff8e6cfb0eec9`
versus `ba341fd40046ce631a055c31524b4542`. Do not infer the complete 0.11e
runtime from the reconstructed 0.10b implementation.

Next live integration needs one owner for current depth/normal/stencil,
previous AO/depth/view, and the four original passes. Verify native G-buffer
formats, stencil meaning and camera constant layout before feeding this owner;
keep geometry coverage and the encoded accumulator/probe ordering intact.
Initialization, camera discontinuities, resize and scene teardown remain
unverified. Production integration, final native sweep and dynamic rain remain
outstanding. The weather content remains version 5; no release or PR was made.

## Original ambient pipeline on native inputs (2026-11-12)

`original_ambient_live.c` now owns original accumulation, history mask, temporal
resolve and skylight passes, with previous AO/depth/view, in the render observer.
It runs once per frame at the first recognized native probe. All outputs remain
private: native probes, light composition and final presentation are unchanged.
This is diagnostic integration, not a completed weather renderer.

Native input captures established these boundary mappings:

- Depth is R16_FLOAT; the physical stencil surface is R24G8_TYPELESS with a
  D24_UNORM_S8_UINT view. The original nonzero-stencil coverage test is usable
  at this boundary. Native and original stencil numbers differ; their nonzero
  geometry coverage is not claimed pixel-identical.
- Native normal XY is R16G16_FLOAT, using the same sphere-map encoding as the
  original R10G10B10A2_UNORM XY. The unchanged skylight shader reads the native
  float2 texture directly. No repacking/precision loss is introduced.
- Native global constants are 416 bytes: the first 224 bytes contain the same
  projection/view transforms. Native screen dimensions at 224 map to original
  offset 288 in a 304-byte buffer. The current native projection/jitter is kept.
- Native probe CB0 is 208 bytes; eye-ray XYZ at 112 maps to original mask/sky
  offset 16 and temporal offset 20. Accumulation receives those live rays in
  its original 36-byte quad vertices. Preserve captured index offsets and base
  vertex: the evening packet uses base 0, the rainy packet base 7. An initial
  overly restrictive quad guard rejected rain before drawing; the corrected
  owner resolves the indexed quad within the captured allocation.

History is empty or valid with previous present, capture-camera ID and view.
Initialization, a present gap or a new capture-camera ID zeros previous AO/depth
and the history mask. The unchanged original temporal shader then takes its
current-AO-only branch. Subsequent frames connect GPU-produced accumulation and
mask to temporal resolve, connect its AO to skylight, and retain both outputs
needed by the next history step. Mismatched input/device/resolution contracts
stop and release the diagnostic instead of substituting arbitrary inputs.

Each reset and settled capture records five output targets, previous AO/depth,
current depth/normal/stencil, mapped constants and eye-ray geometry. Independent
`replay_live_ambient.py` packets retain the exact original shader identities and
captured geometry/state, with the captured native inputs and history substituted.
`replay_ssao_chain.exe --reset-history` additionally reproduces reset-mask clear;
it saves all five outputs. CPU checks reject stale eye rays, retained reset
history, missing/truncated inputs, overwrite attempts and bad packet extents.

The initial prototype completed 1,126 evening and 1,249 rainy frames, with five
resets per run and no rejected inputs. Eight snapshots independently replayed
all 24 AO/depth/skylight outputs byte-identically (`live-ambient-replay/results.json`,
SHA256 `91c276ba504b98cdd2260595a0cbb7b8a88a6bbb542588b436ebc61d7f0229f0`).
Review then found that accumulation still retained captured eye rays. Those are
now updated from the current native camera; the later validation below applies
to the corrected implementation. The failed intermediate rainy capture and all
earlier evidence were preserved.

These native runs deliberately use the earlier version-1 weather content
baseline to isolate renderer behavior, not the version-5 release candidate.
Original reference captures are reused unchanged. No weather release or PR was
made. Production ownership/hooks, resize and scene teardown, original probe and
encoded-light composition, moving-rain parity, local play and the final native
100+ camera sweep remain outstanding.

Corrected implementation validation (`live-ambient-v3-*` evidence):

- Native evening: **1,332 executed frames**, five resets, zero rejections.
  Native rain: **1,271 frames**, five resets, zero rejections. Both processes
  completed successfully and their isolated runtimes stopped.
- **20 snapshots**, ten reset and ten settled, independently replayed all
  **100 output targets byte-identically**. This includes accumulation, history
  mask, temporal AO/depth and skylight, with the rainy base-7 quad preserved.
  `/tmp/v011-weather-reference/live-ambient-v3-replay/results.json`, SHA256
  `aa90257587069ec4be9b0259808ac4b37fc7a7f1aafde4413089cf6904d1ae6b`.
- Original post, gamma and skylight command-list regressions remain exact,
  including their context-state restoration checks:
  `live-ambient-v3-replay/regressions.json`, SHA256
  `2ecd497f95e984b40b273966619d903b1dadab8b16189006a04344979d471bdc`.
  The original SSAO-to-skylight chain regression also remained byte-identical.
- Both weather fixtures pass reset/steady CPU preparation and 21 rejection
  cases each. Observer, chain and command-list programs build with
  `-Wall -Wextra -Werror`. No Rust or game-content sources changed here.
- `live-ambient-v3-completion.json` verifies build pins, all captured files and
  ten actual camera requests, SHA256
  `5134e5c3e9bf2ee58b81ac446c9acad842f3e355c74f1f1de4134829f8adf660`.
  Private output and native probe geometry have the same captured Present ID;
  control status is polled one to four frames later, retaining the same camera
  ID, position, direction and FOV. This distinction is recorded in the receipt.
- Buffer comparisons are in
  `/tmp/v011-weather-reference/live-ambient-v3-visuals/`. They compare AO and
  encoded skylight, not the final game image. Weapon coverage differs from the
  original login-scene capture; native floor/detail inputs also still differ.
  Exact replay establishes the shader/input pipeline, not full scene fidelity.

Next: integrate original probes and the encoded-light accumulator/composition
with these verified producers, preserving the original light ordering. Do not
publish this diagnostic as a final weather-lighting fix. Continuous camera
motion, intentional frame-gap recovery, resize and teardown remain untested;
these captures verify initialization and discrete camera-ID resets only.

Resource-porter checkpoint: `f9fea35` (`feat/v011-vostok-weather`). This game
worktree checkpoint changes documentation only; content version 5 and the
unreleased production integration status remain unchanged.

## Original probe draws and connected replay (2026-11-12)

The observer now captures all original probe draws when `--stages --probes` is
requested: full cubemap faces/mips, original sphere/box geometry, constants,
samplers, blend state, both lighting accumulators and pre/post depth-stencil.
The original probe family (kind 13) is normalized to the existing probe capture
path. Draw counts and first/last Present IDs detect truncation or mixed frames.

`replay_probe_011e.py` prepares strict `PRB011E1` packets with unchanged original
pixel and vertex bytecode. `post_replay.h` owns cube resources, two lighting
outputs and captured blend/stencil state. Probe command lists execute once:
repeating an alpha-blended draw would change its input. The packet checker tests
three supported paths (sphere front/back and box with an unbound index input),
including 42 rejection cases for malformed geometry, resources and state.

Additional source captures are frozen under
`/tmp/v011-weather-reference/probe-state/{evening,rain}/capture-radar/`.
They add probe diagnostics; earlier reference images remain unchanged. At
factory-interior and yard-north, evening has 18/8 draws and rain has 16/8.
All 50 draws independently reproduce **100 lighting MRTs byte-identically** and
all 50 stencil byte surfaces exactly. Source and replay depth remain unchanged
during each draw. Upload/readback of D24 rounds some values upward by one unit;
this was measured before execution. The full packed depth/stencil surface is
therefore not byte-identical, and the comparison reports that explicitly.

`replay_ssao_chain.exe ... OUTPUT --probes PACKET...` additionally connects
GPU-produced temporal AO to every probe and GPU-produced skylight/probe colour
outputs to each following draw. Four weather/view chains reproduce all six
colour/AO/history-depth outputs and the final stencil bytes exactly. Lineage
checks cover 100 colour links and 50 AO links; the initial specular targets are
zero. Twenty-one intervening stencil changes remain **captured volume-mask
inputs**, as does the probe-index map and previous temporal history. This is
not a complete replay of their producers or native probe integration.

Evidence under `/tmp/v011-weather-reference/`:

- `probe-replays-v3/results.json`: 50 successful independent draws.
- `probe-replays-v3/regressions.json`: original post, gamma, skylight and all
  three SSAO passes still match, including temporal depth and context restoration.
- `probe-chain/results.json`, `probe-chain/lineage.json`: four connected chains.
- `probe-cpu-checks.json`: three valid preparations and 42 rejected mutations.
- `probe-completion.json`: frozen capture/source-build hashes, actual camera
  requests and replay build pins. The capture-build source snapshot is retained
  because shared replay code changed after the reference DLL was built.

Observer, command replay and chain compile with `-Wall -Wextra -Werror`.
Earlier failed replay attempts are retained: first the D24 upload difference,
then an overly restrictive expectation that both probe passes enabled depth.
The second pass actually disables depth and tests/inverts stencil. Many draws
have no covered pixels; 14 draws change diffuse, 12 change specular and 25 change
stencil across these four views, so exact matches include nontrivial work.

Original PDB/code identifies `stage_ambient_lighting::make_probe_indices_map`
at VA `0x00625860` (1,080 bytes), `execute` at `0x00625ca0` (3,677 bytes), and
`sort_by_size_predicate::operator()` at `0x006257e0`. Verified PDB names were
added to the 0.11e re-kit without inventing ABI contracts. The original archive
contains `environment_probe_index.ps`; the reconstructed 0.100b ambient source
and native probe shader do not provide this input. Original probe slot 5 is an
R8_UNORM index map when bound, but intentionally unbound in 38/50 captured draws.
Do not substitute native AO or a zero texture for it. Captured cube residency is
6/7 mips while the original integer `num_mips` constant is 8/9; do not derive
that authored constant from the currently resident resource.

Next: capture/replay the original probe-index and volume-mask producers, then
map native material inputs and connect original probes to live ambient output.
Native `t_parameters` is not established as original `t_diffuse`. Production
ownership, full light composition, moving rain, local play and the final native
128-camera sweep per weather remain outstanding. No content/revision change,
weather PR, merge or release is claimed by this diagnostic checkpoint.

Resource-porter checkpoint: `630b5ff`. Completion receipt SHA256:
`48811c5400810be3e9625c4adda2b259fd1691b6e91b0b86fbb1dd09bf2b010b`.
All 8,194 frozen diagnostic files and four camera requests were verified;
requested/actual coordinates agree at float32 precision. Status polling is
one to four Presents later than the recorded probe draws.

## Revised visual target and complexity review (2026-11-12)

The owner explicitly accepts small differences to reduce complexity while
preserving high overall closeness. This supersedes the earlier plan to rebuild
every original lighting stage. Exact diagnostic replays remain useful evidence,
not a release requirement or a requirement to ship their runtime machinery.
Original shaders should be reused where they materially preserve the weather's
appearance; replacing every native stage is no longer the default approach.

Review of the existing captures and code gives this smaller implementation scope:

- **Defer the original temporal AO/history owner.** It adds three passes,
  previous AO/depth/view state, camera reset handling and eventual lifecycle
  integration. Its private outputs are verified, but no final-image A/B test
  establishes a worthwhile improvement over native AO. Keep native AO as the
  first candidate and accept small contact-shadow/softness differences.
- **Defer original probe-index, stencil and probe-blending reproduction.** The
  source pipeline is now understood and captured, but its production benefit
  has not been established. Keep native probe selection/blending initially;
  revisit a particular defect only if visible overlaps, leaks or discontinuities
  remain after correcting brightness/material mapping.
- **Defer replacement of the entire encoded-light/composition pipeline.** A
  large pre-post brightness deficit does not prove that all producers need
  replacement. First test weather-wide ambient/probe intensity, colour and
  material-parameter mappings through the native pipeline. Any correction must
  work across the existing camera sweep, not be fitted separately to each view.
- **Treat original post/gamma integration as conditional.** Existing final-image
  comparisons show only modest improvement in the four checked weather/views:
  RGB RMSE improves from 0.1040 to 0.0996 and 0.1124 to 0.1113 for evening;
  0.0835 to 0.0765 and 0.0667 to 0.0641 for rain. Reassess after the lighting
  correction. Those tests use content version 1, not the final version-5 pack.
- **Keep the visible fixes and moving-rain check.** Geometry coverage, texture
  streaming/material response, broad lighting/colour/fog character, and rain
  density/speed/direction/coverage matter in play. Exact grain samples, individual
  drop positions, tiny AO differences and D24 round-trip equality do not.
- **Keep the wide visual sweep.** It catches holes, seams, dark regions and bad
  materials across the map. Use a small representative set while iterating and
  run the wide native comparison on the selected candidate. It is not a demand
  for zero pixel error.

The unvalidated `VLM011E1` producer-replay expansion has been removed from the
working change. Its draft is preserved outside the repositories at
`/tmp/v011-weather-reference/parked-producer-replay/`. Shared `post_replay.h`,
`replay_post_command.c` and `replay_probe_011e.py` are restored exactly to tested
porter checkpoint `630b5ff`. No new producer replay was executed or claimed.
Existing replay tools and disabled diagnostic owners remain available for
investigation; they are not production game hooks. Avoid deleting established
shared diagnostics or other map work simply to reduce this feature's line count.

The already-running read-only producer capture finished before this review:
`/tmp/v011-weather-reference/probe-producers-v2/`, completion SHA256
`8aa6a289a567effd56c5a130272def8d8bbfc2338a0e51fedf245bb4dfaff824`.
All 14,006 frozen files, source snapshots, pinned binaries and four actual camera
requests were verified. Across the four captured ambient segments there are
four skylight draws, 50 index draws, 50 masks and 50 lighting draws.
The recorder also observes later non-ambient masks; the ordered log distinguishes
them. First attempt `probe-producers/` exceeded the old 30-second per-pose limit
and is preserved. The retry uses the explicit 120-second readback timeout.
The observer compiled with warnings as errors and both capture jobs exited 0.
This is source evidence only; full producer replay and production integration
are intentionally deferred. Original references remain immutable.

The immediate next experiment is a bounded visual A/B of the simpler native
lighting path with corrected weather inputs. The current final images are still
materially too dark: rainy views with the post bridge have mean display luma
0.0775/0.0969 against source 0.1299/0.1507. Accepting small differences does not
make those large deficits acceptable. No weather PR, merge, release or final
play validation has been completed.

Porter checkpoint for this scope review and completed read-only captures:
`352843f`. The shared replay implementation remains the verified `630b5ff`
version; no producer-replay expansion or production renderer change is included.

## Native diffuse calibration: evening result (2026-11-12)

The smaller native-lighting approach now has a matched version-5 A/B. A private
content edit multiplies `environment_probes_diffuse_intensity_multiplier` by
three in the two evening and two rain projects (evening 1 -> 3; rain 0.7 -> 2.1).
It changes no specular, AO, probe selection or composition code. The quick
`release/build-content 57` run passed with four edited files and no unexpected
edit differences; full players-file validation was not run. The edit and its
manifest row remain an uncommitted candidate, not accepted release content.

Both fresh native baselines completed. The evening candidate also completed:
eight camera-matched 1280x720 views, plus three stage captures. Position, direction,
FOV, capture IDs and pinned build inputs passed checks. Captured global-probe
constants confirm diffuse 1.9 -> 5.7 and unchanged specular zero. The native rain
baseline confirms diffuse 0.77; its candidate is still running at this checkpoint.

All eight evening views improve in display RGB RMSE. Mean per-view RMSE changes
from 0.20753 to 0.15848 (23.6% reduction). Selected display-luma means:

| View | Original | Native baseline | Diffuse x3 |
| --- | ---: | ---: | ---: |
| Factory interior | .1351 | .0550 | .1019 |
| Yard north | .1997 | .0984 | .1924 |
| Yard south | .2147 | .1103 | .2170 |
| Factory upper / distant landscape | .5392 | .2073 | .2377 |

Both contact sheets were visually inspected. Interior readability improves;
the outdoor landscape and sunlit surfaces remain substantially too dark/warm.
A larger global multiplier is not justified by these results: courtyard means
are already close. This supports keeping native lighting as the simpler
candidate, but does not establish acceptable overall appearance. Next compare
the existing original post/gamma adapter on these same eight views, including
outdoors; full original AO/probe reconstruction remains deferred.

Evidence: `/tmp/v011-weather-reference/lighting-report/`, with
`evening.json` SHA256
`902cee6eac1f3778ca1408e6610e8b0dc681dba3774741ea7b666d6996d7e023`,
`summary-evening.json` SHA256
`d6a35e8dad251fa6de228dcb37a84135900f2cd6767f77302f9a0f6cb21bc906`,
and `audit-evening.json` SHA256
`60755ba256d234211d94eb7e1cb2eaac0ddbbbd610677d8d3529ae597c2dec6d`.
Raw images, camera metadata, stage buffers, build pins and helper snapshots are
under `/tmp/v011-weather-lighting-comparison/`. A scoped readiness adjustment
and the capture-status partial-write retry (`7d70ee1`) let the isolated captures
finish; the first incomplete rain attempt is retained separately. Only inactive
disposable Wine prefixes were removed to recover space; original reference
captures and all comparison evidence remain preserved.

The original-post comparison is queued after the current lighting batch; it is
not a passed test yet. Moving-rain validation, selected-candidate wide sweep,
production integration and local play remain outstanding. No weather merge or
release is claimed.

## Atmospheric scattering isolated by visual A/B (2026-11-12)

Both native diffuse-x3 runs completed. Rain improves seven of eight views;
yard-south becomes too bright. Mean per-view display RGB RMSE is .20753 ->
.15848 for evening and .14465 -> .13065 for rain. Captured GPU constants,
build hashes and actual camera metadata pass the comparison checks. The
four-file content edit remains experimental and uncommitted.

The original post/gamma bridge was then tested on all eight views of both
weather variants, including outdoors, with the same x3 content. It executes
1,320/1,140 paired draws with zero rejected draws. Mean RMSE improves only
5.2%/3.8% relative to native post. It does not fix the large outdoor deficit;
production post integration remains conditional under the reduced-complexity
target.

Captured shader inspection identifies a separate atmosphere mismatch. Original
0.11e geometry uses multiplicative and additive scattering passes with 256x128
Rayleigh/Mie tables; native fog uses a different equation and inputs. The new
`original_fog_live.c` diagnostic replaces only the exact native fog PS draw,
using unchanged original shaders, source weather tables, and live native depth,
inverse view, eye position and viewport. Native draw geometry and coverage are
retained. `prepare_fog_011e.py` pins the original shader identities and records
source/asset hashes. The source Mie texture contains RGB half NaNs in columns
254/255; those source bytes are preserved, not silently repaired. Tables match
between the two checked original camera positions in each weather.

The fog experiment completed eight matched views per weather, executing
1,320 evening and 1,500 rain replacements without rejected draws. The original
post bridge remains enabled to isolate this change from the preceding run:

| Mean per-view display RGB RMSE | Before fog change | Original fog |
| --- | ---: | ---: |
| Evening | .15028 | .12358 |
| Rain | .12564 | .07381 |

At factory-upper, evening RMSE falls .31521 -> .14786, and rain .39055 ->
.09492. All four contact sheets were inspected. Distant haze and forest brightness
are materially closer; near surfaces still differ, and the unmodified native
sky now has an obvious dark boundary against the corrected distant geometry.
This is not an accepted final render. Next test matching original sky shading;
its PS input signature matches native, and their captured to-sun vectors and
intensities agree. Native AO/probe blending and full-light composition remain
in place. Reassess the optional post bridge after atmosphere correction.

Validation: strict C11 MinGW DLL build passes `-Wall -Wextra -Werror`; four
malformed-input checks reject changed bytecode, truncation, invalid parameters
and unexpected table NaNs, and the valid original fixture passes. Compiled C/H
source and DLL hashes match the runtime pins. Native context restoration is
code-reviewed, not independently GPU-captured. This diagnostic uses captured
weather tables and has no production scene lifecycle; moving rain, production
integration, the selected-candidate wide sweep and local play remain unverified.

Evidence directories under `/tmp/v011-weather-reference/`:
`lighting-report`, `lighting-post-report`, `lighting-fog-report`, `fog-assets`,
`fog-build-source`; build receipt `fog-build.json`, input-check receipt
`fog-preparation-checks.json`. Native raw runs are under
`/tmp/v011-weather-lighting-{comparison,post-comparison,fog-comparison}/`.
No original reference was replaced. No weather PR, merge or release is claimed.
