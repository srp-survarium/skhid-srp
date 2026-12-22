# High-end rendering on the 0.26g client

## Sun shadows

Release tag `026g-rev91` contains both the bindings of patch 341 and
`sun-shadow@1`. Its per-cascade shader applies a stable tent filter and
blends into the neighbouring map over the last fifth of the cascade.
In the recorded Rudnya comparison, a 3 cm step changed 279 more wall pixels
than wind alone with revision 90, versus 17 with the blend and filter. Mean
scene luma was 84.86 and 84.89. The two changes were measured together.
See [renderer notes, §4.6](renderer-026g.md) and the original measurements
in `private/renders/image-stability/sun-shadows/README.txt`.

## Ambient occlusion on Rudnya (0.21d)

The stock 0.21d archive has separate SSAO accumulation and HQ accumulation
programs. Stock 0.26g has the optimized and stable-radius hemisphere programs.
0.69d has distinct depth-preparation, generation, blur and application families.
Skhid already adapts the 0.69d generator in `ao-contact@4`. Its low and high
paths use 8 and 16 samples respectively when the map selects contact AO.
Native quality 3 also gates SSDO separately. The AO quality setting can thus
change more than the sample count.

Headless captures of the installed executable (SHA-256 begins eb04ab54c87e),
map 261, four original 0.21d reference poses at 1280×720. Each quality was
a separate process. Whole-frame luma is the mean of gamma-encoded RGB
weighted by 0.2126, 0.7152 and 0.0722, on a 0–255 scale.

| Pose | 0.21d donor | Off | Quality 1 | Quality 2 | Quality 3 |
|---|---:|---:|---:|---:|---:|
| ground_03 | 109.98 | 107.11 | 101.08 | 97.92 | 103.99 |
| horizon_315 | 115.89 | 116.46 | 116.41 | 116.35 | 116.58 |
| in_04_wall | 72.05 | 72.44 | 75.50 | 75.37 | 73.78 |
| in_12_wall | 54.03 | 15.51 | 50.36 | 51.11 | 51.14 |

The donor shots come from `donor-refs/021d/level_01/day`. These full-frame
measurements include exposure, moving foliage and lighting state. In
particular, the dark Off run at in_12_wall cannot establish an AO-only
difference. A strength adjustment based on a single view would be premature.

## Texture resolution in 0.69d

Compared the DDS headers of regular, uncompressed archive entries under
`textures/` in stock 0.26g and the 76 archives listed by the local 0.69d
split manifest. Joined on the complete case-sensitive virtual path. Of
2,993 matches, 2,812 had identical dimensions, 106 grew in one or both axes
with neither axis shrinking, 26 shrank and 49 grew on one axis while
shrinking on the other. New paths, renamed textures, mip selection during
play and the quality of the actual art are outside this count.

| Texture | 0.26g | 0.69d | Luma correlation at 128×128 |
|---|---:|---:|---:|
| tiled/wall/cult_centr.dds | 1024² | 2048² | 0.999 |
| props/kitchen/refrigerator.dds | 1024² | 2048² | 0.877 |
| tiled/wood/wood_planks_12.dds | 1024² | 2048² | 0.870 |
| tiled/wood/plywood_01.dds | 512² | 2048² | 0.717 |
| flora/bark_sosna.dds | 1024² | 2048² | 0.293 |
| tiled/bricks/bricks_brick.dds | 1024² | 2048² | −0.003 |

Computed Pearson correlation on the two decoded luminance images after box
reduction to 128×128 with no registration or tint adjustment. This measures
coarse alignment. It cannot establish that the higher-resolution source
has more original fine detail or that its normal and gloss channels match
0.26g. The cultural-centre wall is a candidate for an in-material comparison.
The brick images would need visual and UV review before substitution.

## Repeatability and render-scale trial

A second process at each of AO qualities 1 and 2 gave mean absolute
within-setting luma changes of 1.70 to 13.06 across the four views.
Restricting each comparison to pixels that changed by at most 2 levels
between repeats at both settings left 1.1% to 38.9% of each view.
On those pixels, changing quality 1 to 2 shifted mean luma by −0.03
(ground), −0.98 (horizon), +0.18 (near wall), and +1.10 (far wall).
These captures support retaining the current AO defaults.

The experimental Graphics row sets `srp_render_scale`, at the start and at Apply.
100%, 125% and 150% keep their original indices. The 85% and 67% TAA
trials below native are described in renderer-026g.md §10.1. The larger sizes enter
the scene pass, including its depth buffer and temporal projection.
The final shader resolves back to the window size before Scaleform.
On Rudnya at 150%, the renderer reported a 1920×1080 scene for a
1280×720 output and completed all four poses. The capture tool records
the image before the interface. In a separate test on the final executable
(SHA-256 starts 966edd299feb), the window system captured the composited
pause menu at 100% and 150%. The two windows were 1282×739 including the
frame. After aligning by their window edges, all four button labels had
identical bounding boxes and all 1,187 text pixels matched at a luma
threshold of 83/255. The labels ranged from 28 to 105 pixels wide.

At 125% the game reported 1600×900 for the same 1280×720 output.
The cultural-centre wall also differs from a simple bilinear enlargement
of its old diffuse texture by 6.52 luma levels on average (0–255).
The higher-resolution image warrants a material test, including the
normal and gloss maps.

## Preserving moving detail at higher render scales

`render-scale@3` keeps native presentation at one sample. At 125% and
150% it samples the nearest five texels on each axis in linear light.
The cubic kernel (Keys, a = −0.8) widens with the projected pixel footprint
and is normalized after truncation. For each channel, the result stays
within the range of texels that actually overlap the output pixel. As
the largest channel range rises from 0.30 to 0.55 in encoded colour, the
shader fades back to the area average to protect high-contrast lines.
Presentation always writes opaque alpha after the TAA history copy.

In a D3D11 test, a grey sinusoid of amplitude 48 on a background of 128
moved by one eighth of a display pixel per frame for 64 frames. The table
gives output RMS contrast divided by input RMS contrast for a period of
four display pixels. The last two columns measure a period of two **scene**
pixels. At increased scale this second pattern exceeds the display's Nyquist
frequency, so a lower response means less aliasing.

| Scale | Four pixels @2 | Four pixels @3 | Two scene pixels @2 | Two scene pixels @3 |
|---|---:|---:|---:|---:|
| 100% | 0.998 | 0.998 | 0.996 | 0.996 |
| 125% | 0.847 | 0.975 | 0.456 | 0.308 |
| 150% | 0.878 | 0.964 | 0.359 | 0.199 |

These are filter responses on test patterns. Texture contrast in the
game also depends on the material, lighting, pose and anti-aliasing.
`tools/check render-scale` rebuilds the pack. `tools/check temporal-aa`
draws it at all three scales with a moving pattern and the TAA output.

In the local Basement lobby at 125%, we drew @2 and @3 from the same
2400×1350 input into a 1920×1080 window. AA, motion blur and AO were off.
Across 139 paired samples, the mean absolute green-channel difference
between neighbours in a 192×192 area over the character rose from 9.31
to 10.67 levels (+14.6%). In the most active quarter it rose from 9.34
to 10.67 (+14.2%). In a quiet control tile the mean change between
samples rose from 0.99 to 1.11 levels. The extra contrast can also bring
out noise. Samples were three frames apart. The measurements cover
several idle poses, without isolating an individual item or animation.
The larger scales now use 25 texel loads per pixel in place of nine.
Synchronous readbacks prevent a useful frame-rate comparison here.
See `private/taa-history-check/render-detail/paired.log`.
