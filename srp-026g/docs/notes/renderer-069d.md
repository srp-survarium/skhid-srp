# The 0.69d renderer against 0.26g's

The owner (2026-12-22): "why in 0.69 character models seem to be more visible in that render, also what
that render has (of interest) that we might bring in. Why did they even rewrite the original render".
Three parts: what in the code makes a character stand out more in 0.69d (1), what 0.69d draws that 0.26g
does not, and which of it is worth bringing (2), what changed and why (3).

Read only: no game was run, nothing was captured or built. Tags as in the notes' README: PROVEN (read in
the bytecode, the exe or the data named), OBSERVED (seen in captures made before, by whoever is named),
LIKELY, GUESS. What a change would look like in the game is not settled by any of this.

**Sources.**

- 0.69d (2022, `/mnt/hdd/survarium-offload/0.69d0/`): the shader blobs of volumes 01, 22, 26 and 33
  (every volume that holds `shaders/`, by the archive's index `index/all_paths.tsv`; later volumes
  taken over earlier ones), read with fxc's `/dumpbin`; `shaders/masks` (16-byte config records,
  resource-porter `survarium-069d-to-026.md`); the x64 `survarium.exe` (SHA-256 `1e1ae04d...65448`,
  `tools/re-kit/v069d/identity.json`), its strings and the re-kit rows; the character materials
  (`material_instances/characters/`, volumes 00 and 33, 380 files) and outfit textures (volumes 04, 05,
  33).
- 0.26g: [renderer-026g.md](renderer-026g.md), the shader map and proposals of `shaders-026g.md`
  (branch `feat/shader-notes`), the stock HLSL recovered byte for byte (branch `feat/shader-sources`,
  `srp-026g/shaders/stock/sm_4_0/`), the stock `resources.db` (character materials, outfit textures,
  the eight `projects/level_0x/day_4/client_project` weathers).
- resource-porter `docs/survarium-069d-to-026.md` and `docs/three-maps-021-lighting.md`: the 0.69d map
  ports, whose builder converts 0.69d's lighting from both builds' disassembly, and its rig's captures
  of 0.69d itself.
- 0.45a6's `survarium.exe` (strings), for the period between.
- Public: stopgame.ru, 2018-04-23, "В Survarium вышло крупное обновление 0.52"
  (https://stopgame.ru/newsdata/34454); cubiq.ru, "Улучшенная графика и весеннее событие в Survarium"
  (https://cubiq.ru/uluchshennaya-grafika-i-vesennee-sobytie-v-survarium/); DSOGaming's articles
  on 0.41 and 0.52 (titles and search snippets only: the site refused the fetch).

## 1. Why characters stand out more in 0.69d

There is no character-specific effect in 0.69d: no rim light, outline or highlight pass (no such family;
the exe's strings `outline`, `silhouette`, `highlight` name only UI and the grading's highlight range),
and the lighting passes read two G-buffer targets that carry no material id (albedo and translucency;
normal, smoothness and metalness), so they cannot tell a body from a wall (PROVEN, their bindings). A
character is lit by the same programs as a wall. What differs is the frame around him. In order of how
much each likely matters, with what Skhid has already:

**1. Exposure: the log mean against the arithmetic mean.** 0.69d meters the frame's geometric mean:
`sample_luminance.ps` writes `ln(max(L, 0.01))` and a weight of 64 x 64 points of the pre-exposed frame
(the weight 1 within two half-heights of the centre: a 16:9 frame loses only its corners), the
reductions average them, and `post_process::update_exposure` (0x200504160) sets `EV = clamp(log2(L) + 3
+ bias, min, max)` and draws every light pre-exposed by `1 / (1.2 * 2^EV)` (PROVEN, the program read;
the exe rows and resource-porter's `three-maps-021-lighting.md`, "Metering"). 0.26g meters the
arithmetic mean of linear luminance over 256 x 256 points (`gather_log_luminance.ps` has no log;
shaders-026g B2). A patch of sky, a lamp or a sunlit doorway raises an arithmetic mean far more than a
log mean: 64 samples of 512 in 65,536 at 0.05 read 0.551 against 0.0515 (#4368). The shade and the
rooms, where players stand, are then drawn darker. Rudnya's church, 0.69d against the port with 0.26g's
meter: mean 52/255 against 4/255 (OBSERVED, resource-porter's rig). Skhid: the 0.69d ports already meter
so (`three-maps-021-lighting@29`, marker 33001); for every other map it is draft #4368; #4408 (Filmic)
meters a histogram.

**2. Nothing smears a moving player.** 0.69d has no motion-blur and no temporal program: none of the 76
volumes holds one (PROVEN, the index; a menu class `options_motion_blur` and `r_motion_blur_quality`
survive in the exe with nothing to draw). Its anti-aliasing is `fxaa.ps`, then `sharpen.ps` (point 5).
0.26g at the owner's settings (`r_motion_blur_quality 3`, `experimental/surf-full.cfg`) blurs every
skinned model along the motion its own vectors give and everything else along the camera's (renderer
10.1, 10.2), the blur's weight growing with the square of the motion: a player running across the view
is drawn smeared. PROVEN (both builds' code); how much it costs a player's eye in a fight: not measured.

**3. Bloom is light added above a threshold, not a veil.** 0.69d: `downsample_for_bloom.ps` (variant 1)
keeps only the light above `bloom_luminance_threshold` with a soft knee, the chain blurs it, and
`tone_mapping.ps` adds it (PROVEN), times a constant that is LIKELY the weather's `bloom_color` and
`bloom_intensity`; the donor weathers set 0.02 to 0.05 (Cologne, Rudnya, Vostok:
[cologne-069d.md](cologne-069d.md), [rudnya-069d.md](rudnya-069d.md), [vostok-069d.md](vostok-069d.md)).
0.26g: `gather_bloom.ps` averages the whole frame with no threshold, and `complex_post_process_blend.ps`
takes `lerp(frame, bloom_combine, bloom_parameters.x)`: the picture is moved toward a blur of itself,
which lifts the shade and softens every outline, a character's included (PROVEN, recovered source). The
stock day weathers set `bloom_intensity` 0.3 (level_01), 0.5 (02), 1 (03 to 07), 1.3 (08) (PROVEN, the
projects); how the exe turns it into `bloom_parameters.x` was not read. On a port that kept native
Cologne's 1.3, "a milky veil ... and a lift of the shade" (OBSERVED, cologne-069d.md). Skhid: the ports
take the donor's amount; #4398 (Wide bloom) changes the chain but keeps the lerp and the map's amount.

**4. Dark colours keep their hue.** 0.26g's post blend turns the dark part of the picture toward a
bluish grey: `lerp(l * (0.8, 0.8, 1.4), c, saturate(l * blueshift + 0.21))`, `l` the displayed
luminance, `blueshift` 30 to 80 on the stock day weathers (PROVEN, source and projects). At 30 a pixel
below `l` 0.026 (about 45/255 before the colour grading) loses part of its colour, at black 79 % of it.
The outfits are dark (linear albedo luminance 0.02 to 0.1, below), so a player in shade is drawn the
blue-grey of the shade around him. 0.69d has no such term: `tone_mapping.ps` white-balances and grades
each tonal range in AP1 with its own saturation, then applies the curve `x^a / (x^d b + c)` (PROVEN).
The effect on a player's visibility is LIKELY, not measured. Skhid: off on the 0.69d ports (their
grading texture is 0.69d's); on for every stock map.

**5. A sharpen that keeps edges.** 0.69d's `sharpen.ps`, after FXAA: four half-texel bilinear taps
weighted by `1 / (1 + |dL|)`, the difference to them added back times `r_sharpen_intensity`, less where
the local contrast is high (PROVEN; the intensity's default not read). 0.26g's
`post_process_post_sharpen.ps` adds a fixed 0.16 of the difference to the 8-neighbour mean everywhere
(renderer 10). 0.69d's backs off at hard edges and so can sharpen texture more without ringing. LIKELY a
small part of the crisper look.

**6. Specular at full strength.** 0.69d's sun (`sun_lighting.ps`) and local lights
(`deferred_lighting.ps`): metalness and smoothness, `F0 = lerp(0.04, albedo, m)`, GGX with `alpha =
max((1 - s)^2, 0.001)` (up to 1), Smith-Schlick with `k = alpha / 2`, Schlick on `v.h`, the diffuse
`albedo (1 - m)(1 - F)`, and the light's `1/pi` (`sun_light::set_constants` 0x200443310) shared by both:
a normalized GGX (PROVEN). 0.26g (`brdf.h`, `composition.ps`): the diffuse has no `1/pi` and the
distribution has it, so a highlight carries `1/pi` of 0.69d's energy against the same diffuse, and
`alpha = 0.5 r^6 + 0.1 r` stops at 0.6 (PROVEN; resource-porter's `surface.rs` says the same). In 0.69d
the sun puts about three times the highlight on straps, buckles, plates, helmets and guns, and rough
cloth gets a broad sheen. LIKELY part of why gear reads as gear. Both builds' outfits have the maps: 331
of 0.69d's 380 character materials bind a metalness map and 372 a smoothness map; 133 and 141 of 0.26g's
171 a Fresnel and a gloss map (PROVEN, the materials). Not in any draft.

**7. The sun's shadow and occlusion on a body.** 0.69d offsets the sun's shadow lookup along a geometric
face normal rebuilt from depth (`generate_face_normals.ps`, `t_face_normals` in `shadow_mask.ps` and
`deferred_lighting.ps`), scaled by the slope (`tan`, at most 2), and filters with a tent of bilinear
compare taps (PROVEN). 0.26g offsets along `normalize(0.75 N + L)`, N the G-buffer's normal-mapped
normal (renderer 14); Skhid's `sun-shadow` (patch 341, live) has the tent. 0.26g's stock HDAO ringed
every object with a halo that grew with distance; patch 240 (live) draws 0.69d's contact AO in its place
(faded out from 20 to 50 m in 0.69d). SSDO (AO quality 3 with `r_ssdo`, the owner's) still multiplies
the sun's diffuse in the composition (renderer 6.1), which 0.69d does not have; #4397 (Horizon AO)
replaces it.

**8. Fog.** 0.69d's height fog lives in `sun_lighting.ps`: extinction `fog_density * 0.001 *
exp((fog_base_height - y) / fog_falloff_height)`, from `fog_start_distance`, lit by the precomputed
atmosphere with a Cornette-Shanks phase and the sun's shadow to `fog_shadow_distance`, applied through
the pass's alpha (PROVEN for the program; the blend state not read). 0.26g lerps every pixel toward the
in-scattered colour by distance alone (renderer 6.2, slot 12). What this does to a player 50 to 150 m
away depends on each weather; not compared.

**Ruled out.**

- *The textures.* The outfits' albedo is the same or darker in 0.69d (linear mean luminance of the
  top mip, 0.69d / 0.26g: `scavengers_01_torso` 0.071 / 0.076, `renesance_combat_torso` 0.039 /
  0.038, `base_character_legs` 0.060 / 0.060, `black_market_01_torso` 0.018 / 0.028). PROVEN (decoded).
- *Fuzziness* (the cloth's rim). The same formula in both: `pow(rough * (1 - N.V), power)` lerps the
  albedo toward `lerp(albedo, 0.5, saturation) * multiplier` in the G-buffer pass (0.26g
  `gbuffer_pass.ps` with `CONFIG_USE_FUZZINESS`, recovered; 0.69d `g_stage_default.ps`
  `1000000000010011010110000`), with the same constants (power 4, multiplier 2.3, saturation 0.1 on
  most), on 35 of 0.69d's character materials and 19 of 0.26g's. 0.69d takes `N.V` from the vertex
  normal, 0.26g from the mapped one. PROVEN.
- *Skin.* 0.26g draws screen-space skin scattering (`subsurface_scattering.ps`); 0.69d has no such
  program, only a translucency term in the sun and probe passes (heads and hands, 9 materials).

**On the 0.69d ports** (Rudnya, School, Vostok, Cologne v0.69) Skhid already draws 0.69d's exposure,
curve, grading, white balance, bloom amount and probe tiers; what still differs there is points 2, 5, 6,
7 and 8 (the height fog is not reproduced, resource-porter).

## 2. What 0.69d draws that 0.26g does not

**Already in Skhid, live or drafted** (not proposed again): contact AO (patch 240, live), the stable
tent filter of the sun's shadow (patch 341, live), 0.69d's metering, curve and grading on its ports
(`three-maps-021-lighting`, live), probe tiers on the ports (patch 203, live), log-mean exposure
(#4368), a filmic curve (#4408), a bloom built down and up (#4398, 0.69d's `downsample_for_bloom` /
`upsample_for_bloom` kind), screen-space reflections on every glossy surface (#4406, 0.69d's
`ssr_ray_cast`), the SM5 path (#4410, 0.69d ships SM5 twins of 23 families), temporal upscaling (#4407;
0.69d has a dynamic resolution, below), and, not from 0.69d, specular AA, horizon AO, sun contact
shadows, SMAA and HDR output. Box-corrected probe reflections were tried on a local branch
(probe-parallax@1, issue #4528); 0.69d has them (`environment_probe.ps`) but its default
`specular_multiplier` -1 turns them off (resource-porter).

**Worth bringing**, ranked by what a player would see. All fit feature level 10 (SM4 programs), a 32-bit
process (no new address space) and an 8 GB card (no new target, or one screen-sized one).

| # | What (0.69d's) | The player sees | Form | Cost | Effort |
|---|---|---|---|---|---|
| 1 | Moving players drawn sharp: no blur on skinned pixels (0.69d draws none at all) | a player crossing the view stays crisp; the world keeps its camera blur | shader pack: `motion_blur.ps` leaves the pixels the object flag marks as skinned (the flag is written per surface, renderer 10.1; whether skinned is told apart from moved static models there: not read; else an exe patch on `accumulate_motion_vectors`) | less than today | small |
| 2 | Bloom added above a threshold (`downsample_for_bloom` soft knee, added in `tone_mapping`) | the shade and every outline keep their contrast; only lamps, fire, the sun and muzzle flashes glow | shader pack (`gather_bloom.ps`, the post blend), and a retune of each stock weather's amount (content); on #4398's chain or the stock one | same passes | small, then the owner's look per map |
| 3 | No blue shift of the darks (0.69d grades in AP1) | dark outfits in shade keep their colour; shade less blue-grey | content: an edit list setting each stock weather's `blueshift` high (1000: full colour above `l` 0.0008), or one constant in the post blend | none | tiny |
| 4 | Normalized specular: the light's `1/pi` on the diffuse, not the highlight, and roughness to alpha 1 | gear, helmets, guns and wet ground catch the sun about 3 times brighter; rough cloth gets a broad sheen | shader pack: `brdf.h` in the composition, the light accumulators and forward lighting (recovered); every map's materials were made for today's, so maybe a global specular scale | none | medium; every surface changes |
| 5 | Shadow offset along the face normal (`generate_face_normals`) | steadier shadow edges on bodies and bumpy walls (the offset no longer follows the normal map) | shader pack (`sun_shadow.ps` rebuilding the face normal from its depth neighbours), or an exe pass writing a target as 0.69d does (RGBA8, 14 MiB at 2560 x 1440) | 4 more depth reads | small to medium |
| 6 | Edge-keeping sharpen (`sharpen.ps`) | crisper textures with less ringing on hard edges | shader pack (the post sharpen) | same | tiny |
| 7 | Dynamic resolution (`r_dynamic_resolution_*`: a PID controller on frame time over the render scale) | a weak PC keeps its frame rate in fights; the picture softens instead | exe patch over #4407's scales | the controller | medium |
| 8 | Height fog lit by the sky, with a start distance | fog that thins up hills and leaves the near field clear | shader pack and every weather retuned | small | large (a look change of every weather) |

The second column is LIKELY in every row: nothing was built or seen. Rules that apply (shaders-026g 3.1,
`graphics-options.md`): 2 and 3 change what everyone can see in the shade, so they are a map's look for
all players, never an option one player turns on (an option that lifts the veil for its user reveals
what others cannot see). 1 removes a disadvantage of those who keep motion blur on, and Off already
exists. 4 and 8 change every map's look: the owner's eyes decide. None of these is measured; each needs
a build and his look in motion.

**Not worth it**: the precomputed atmosphere (6 `calculate_*` families: transmittance, single and
multiple scattering, irradiance on Earth's 6360/6420 km shells, Bruneton's kind; a different sky, every
weather retuned, not surely better); cloud shadows (moving shade over players, rule 7); light shafts
from the bloom (`bloom_light_shafts_*`), directional (streak) bloom and lens flares (looks); film grain,
chromatic aberration and its lens-distortion vignette (`tone_mapping.ps`; they lower clarity);
photometric light units (lumens, lux, `683` lm/W in the fog; every map's lights redone); SH probes (the
ports already take 0.69d's SH as cubes); software occlusion culling (Skhid has the hi-Z queries);
batched geometry (`g_stage_batched`, an exe rewrite of the draw lists; gain not measured); the video
memory budget from `IDXGIAdapter3` (Skhid's limit is the process's address space, not the card).

## 3. Why it was rewritten

**What changed**, each read in the two builds:

| | 0.26g (2015) | 0.69d (2022) |
|---|---|---|
| process | x86, 32-bit | x64 (re-kit identity) |
| API | D3D11, asks feature levels 11_0 to 9_1, SM4 programs (shaders-026g V6) | D3D11; its `.rdata` holds the array 11_0, 10_1, 10_0, 9_3 (VA 0x2009E6780; LIKELY the device's request, its caller not read); SM4 programs, and SM5 twins of 23 families compiled from the same source (the `sun_lighting.ps` pair differs only by the profile's indexed loads) |
| G-buffer | 4 targets: normal RG16F (spheremap), albedo RGBA8, surface parameters RGBA8 (Fresnel, gloss, translucency, specular scale), linear depth R16F | 2 targets and depth: `albedo_translucency`, `normals_smoothness_metalness` (octahedral normal); formats not read |
| lighting | lights into `accum_diffuse` / `accum_specular`, a composition pass multiplies the albedo and adds the sun | every light pass reads the albedo and writes lit colour into one accumulator; the sun pass also applies the fog; no composition |
| material model | Fresnel, gloss, specular scale; GGX with `alpha <= 0.6`, highlight at `1/pi` of the diffuse | metalness and smoothness; normalized GGX to alpha 1; fuzziness and translucency kept |
| light units | arbitrary (`sun_color * intensity`) | photometric: the sun from a fixed solar constant through the atmosphere's transmittance (`sun_lighting.ps`), lights by `luminous_power`, ambient lights by `illuminance` (lux, resource-porter), every pass pre-exposed by EV |
| ambient | box/sphere cube probes, lerped by radius; ambient lights multiply or add; SSAO, HDAO, SSDO; LPV slot empty | SH (L2) probes in three normalized tiers, a prefiltered cube with a DFG table and box parallax for specular; ambient lights additive and multiplicative; one SSAO |
| post | arithmetic-mean exposure, exponential curve, blue shift, 3D LUT; bloom as a lerp; god rays; motion blur, DOF, bokeh; FXAA, MLAA, SRAA, TAA | log-mean exposure with EV limits; white balance, AP1 grading, filmic curve; thresholded bloom, light shafts, directional bloom, lens flares; grain, CA, vignette; FXAA and an adaptive sharpen; no motion blur or TAA |
| no program for | | LPV, SSDO, screen-space skin scattering, god rays, the offscreen particle lighting (4,320 blobs, 46 % of 0.26g's shader bytes; 0.69d draws particles small and upscales them along depth, `upscale_particles_bilateral`) |
| shaders | 286 families, 14,745 blobs, 4,356 distinct programs, 258 MiB stored (69 % include records) | 122 families (94 ps, 28 vs), 5,258 blobs, 1,575 distinct, 50 MiB; one uber-program per stage (`g_stage_default`, `forward_stage_default`, `shadow_default`, `deferred_decal_default`) on generic `m_material_parameters_0..16` |
| engine | | by name only (exe strings): dynamic resolution (`r_dynamic_resolution_*`), software occlusion culling (`r_use_sw_occlusion_culling`), batched geometry (`g_stage_batched`), a static-light shadow atlas (`shadow_map_atlas`) |

PROVEN for every cell read in the bytecode, the exe or the index; the 0.69d count is an upper bound (the
volumes' erasures were not applied). The rows are also what resource-porter had to convert for the ports
(`survarium-069d-to-026.md`, "What 0.69d changed underneath", Rudnya).

**What the developers said.** 0.41 (April 2016) added "a new renderer for low-end PCs", chosen by the
player (DSOGaming's title; the article was not readable). 0.45a6's exe has a `renderer_version_selector`
class, the menu text `st_renderer_version_options` and a `renderer_version %d` string beside the
launcher's command line (`survarium_launcher.exe ... -run_survarium_silently %s`), and still only
0.26g's stage classes (`stage_gbuffer`, `stage_composition`, `stage_postprocess`; none of 0.69d's
`g_stage`, `sun_lighting_stage`, `tone_mapping_stage`) (PROVEN, strings; the selector's code not read).
0.52 (2018-04-23) "introduced a new graphics renderer": its bulk "fixes and optimizes many things",
"lighting has been brought to realism standards, and weapons now look real", the new renderer "does not
yet extend to many pieces of equipment" (stopgame.ru, translated); the goal was "to make the graphics
more modern and beautiful and at the same time improve the game's performance", "many materials now show
reflection and absorption of light better", and it did not yet have every planned feature (cubiq.ru,
translated). The same patch removed the renderer version and several quality rows from the Graphics menu
and relit Rudnya, Chemical Plant, Mamayev Kurgan and Cologne Bridge, day only (DSOGaming, search
snippets). No developer post on the renderer itself was found.

**So**, LIKELY: physically based materials and light (metalness, photometric units, exposure by EV),
which the "realism" and the materials' "reflection and absorption" describe, and performance on weak PCs
(half the G-buffer, no composition pass, a third of the programs, the offscreen particle lighting gone,
batching, culling, dynamic resolution), which the 0.41 option and 0.52's "optimizes" describe. GUESS:
the 0.41 low-end renderer, a second program the launcher started, grew into 0.52's, which then replaced
the old one (0.52 dropped the selector); its executable was not found.

## 4. Not read

- 0.69d's render-target formats, its blend states (how the sun pass's fog alpha and the AO apply
  blend), its stage order in a frame, the bloom threshold's and sharpen's default values.
- How 0.26g's exe turns `bloom_intensity` into `bloom_parameters.x`.
- Whether 0.26g's object motion flag tells a skinned model from a moved static one (candidate 1).
- Any capture: every effect on what a player sees is from the code, not from frames.
