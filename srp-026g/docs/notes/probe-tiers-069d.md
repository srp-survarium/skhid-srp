# 0.69d's local probe tier in 0.26g (exe patch 203)

The tester's Rudnya (v0.69) reports of 2026-11-23: in the church nave "there is still strange light
line in the middle" (05-church-inside-d), "here also seen on seams" (-e, -f). The owner's rule for
ports: what the donor draws is drawn by its own technique, by rule, never by place. PROVEN = read at
the instruction or in the data named; INFERRED = not read, the nearest choice.

## What differs

0.69d composes its probes in tiers (PROVEN, bytecode of `environment_probe.ps`,
`compose_{detail,local,global}_probe_lighting.ps`, `create_probe_mask.ps`; the probe stage
`environment_probe_stage::execute` 0x20050B200 runs three passes, each a `clear_to_zero`, the tier's
probes, its compose): each probe of a tier adds `L w` and `w / 4` into two accumulators; the tier's
light is `sum(w L) / max(W, 1)`, times `sat(1 - W_above)` for the tiers below the first; `layer`
(+0x214 of the render properties, 0x20029A3C0) picks the tier. Rudnya: 7 global (layer 0), 62 local
(layer 1: 60 boxes, the two cylinders church(8) and church(9)), no detail; every local probe's
`attenuation_power` 1 (linear falloff).

0.26g draws every probe as one list, largest `radius` first, each lerped over the result so far by
its alpha (`SRC_ALPHA / INV_SRC_ALPHA`, compiled in the four box effects at +0DFh and +310h;
`renderer-026g.md` 5.3). Where two local probes meet with their falloff bands, each is half
transparent and the light under both (the global probes: outdoor light) shows through. Across the
church(2)/church(4) seam 0.69d gives 83 -> 87-94 -> 100, 0.26g 83 -> 160-293 -> 100. Over Rudnya's
local probe volume, 2.0 % is more than 1.25 times 0.69d's light and 0.9 % less than 0.8 times
(79 probe groups: the church, the tractor station, houses, the school). No converter rule can make
an average out of an ordered lerp.

## The marks

- **A 0.69d scene**: its environment's `mie_fog_base_height` is an exposure profile's marker,
  33000 + the 0.69d level (Rudnya 33001; School 33002, Vostok 33003; the lobby room 33100), read at
  scene_view+280h (environment +168h, load_environment_properties_impl 0x34ED38; the frame's
  `atmosphere_parameters3.w`, 0x14A00E, where the lighting pack's programs read the same marker).
  PROVEN; every project of the live content and of this content checked: only the six
  `v069d_level_01` projects carry a marker from 33000 to 33999.
- **A local probe**: the 0.69d converter writes its radius below 0, `-(shape + 0.25 + 0.5 / (1 + R))`
  (shape 1 a box, 2 a cylinder about its local y in its circumscribed box; R the sort radius
  0.26g sorted it by before). A probe's radius is, for a box, only the sort key (PROVEN: the loader
  0x28F42C stores it as read, insert 0x28FFD0 makes the inner box from the transform, set_properties
  0x1C36F0 adds the tie-breaker +380h, 0 to 0.1, below, and makes a box's collision and
  AABB from the transform; the culling query 0x1B8190 reads the AABB; the sorted list
  scene_view+16CF4h feeds only render_environment_probes). Elsewhere: render_forward_lighting
  (0x192D10) gives a forward model the containing probe with the smallest +324h (the fraction keeps
  that choice among local probes) and sends max(radius, 0) as `probe_parameters0.w`, which no
  `forward_probe_lighting.ps` (225 stock, 210 of v021d-forward-fog@5) or
  `offscreen_particle_lighting.ps` (2448 stock, 2448 of forward-effects@1) program reads (their RDEF
  marks it unused); the particles' probe is the first of the insertion-ordered list whose
  calc_attenuation (0x1C3150) is below 1, which for a box does not read the radius.
- **Not every negative radius is the converter's**: stock `level_07` has a box probe
  `indoor(28)` of radius -0.4 in 18 projects (day, rain, evening, every mode). Its scene has no
  0.69d marker, so it stays 0.26g's draw. That is why the gate is both marks.

## The patch

Rust `probe_tiers` (`rust/patches/src/probe_tiers.rs`, `vostok/probe_tiers.rs`; 31 lohooks of
`sites_026g.tsv`).

**The compiles.** effect_environment_probe_lighting<1,0,b,a>::compile (0x18A720 <1,0,0,0>,
0x18B770 <1,0,1,0>, 0x18C7C0 <1,0,0,1>, 0x18D810 <1,0,1,1>: the box effects without smart
attenuation; one code at the same offsets but for their configuration bytes) each compile their two
techniques three more times, as patch 178's twins: at the epilogue after `pop edi` (+406h,
`.compiled`) the compile goes back to technique 0's start (+0Eh) until three rounds are done, so the
effect holds techniques 0/1 (its own), 2/3 (weight), 4/5 (damp), 6/7 (light). In a round:
`.begin_pass0` / `.begin_pass1` (+83h, +262h) name the round's pixel shader
(`environment_probe_tier_weight`, `_damp`, `_light`; the VS `light` and the configuration stay,
so the key is the stock family's); `.blend0` / `.blend1` (+0E4h, +315h, after set_alpha_blend, only
when not caching) set the colour blend of all eight records (weight ONE/ONE reverse subtract, damp
ZERO/SRC_ALPHA add, light ONE/ONE add; alpha as set, the write mask RGB as set);
`.texture0` / `.texture1` (+142h, +33Dh, where the caching and building ways meet) bind
`t_probe_weights` to `$user$accum_ambient_lights` (rt 32). Every compile makes them, on every map:
techniques 0 and 1 are compiled by the same instructions as before, and nothing selects 2 to 7
without the two marks.

**The draw.** stage_ambient_lighting::render_environment_probes (0x180980) binds accum_diffuse
(rt 31) and accum_specular (rt 34) and loops over the sorted probes: per probe the light mask, the
constants, then the two passes of its effect (stage+14h + 4 x index), each `[effect+5620h]` = the pass
(0x181109). The patch's state is one enum, `Native | Tiers { tier, first, targets }`, with one
transition function over two events:

- `env_probes.next` (0x180B94, the loop's head): a probe whose radius is below 0 in a scene with a
  0.69d marker, met in Native, starts the tiers: the loop's four render-target slots kept, the
  stage's own clear_surfaces (0x180820: rt 32 to 1, rt 33 to 0), rt 32 bound alone. The sort puts
  every local probe after every global one, so the globals have been drawn natively. A probe not
  local met in Tiers stops the game (the sort's order broken).
- `env_probes.technique` (0x181109): in Tiers, the pass's technique is 2 + 2 x tier + pass. A local
  probe on an effect without the rounds (smart attenuation, a sphere) stops the game with the
  probe, its number, its radius bits and the effect's index (the converter refuses those).
- `env_probes.done` (0x181639, after a probe's passes): at the list's last probe, Weight -> Damp
  (the loop's targets bound again, the loop back to the first local probe through `again`
  0x180B90), Damp -> Light (back again), Light -> Native (clear_surfaces again: rt 32 back to 1 for
  the ambient lights' list A, rt 33 0; the loop's targets bound again).

Per pixel the result is `G (1 - min(W, 1)) + sum_i w_i L_i / max(W, 1)`, G the global probes' light:
the damp pass multiplies by `(1 - min(W,1))^(w_i/W)` per probe, whose product over the probes at a
pixel is `1 - min(W, 1)`, in any order; all damps come before all lights. 0.69d's local tier over its
global one. The ambient volumes (drawn before the probes) and the ambient lights (after) act on it
as they did on the lerp.

**The programs** (three-maps-021-lighting@16, `environment_probe_tier_*`; from @25 patch 203 draws
with `environment_probe_tier_falloff_*`, below, the stock family's mask
and its 8 box keys: GLOBAL_LIGHTING_QUALITY 0 and 3, affect_diffuse, blend). The stock box program
is reconstructed as HLSL (`../../shaders/sm_4_0/environment_probe_lighting.ps`, `probes.sh check`:
6 of the 8 byte-identical with the shipped DXBC, the other two the same instructions but one mul's
operands, the 0.25 of the specular taken after the SSAO factor). The tiers compile from it:

- weight: `w` is 0.69d's falloff (`resource-porter` `Volume::weight`, `environment_probe.ps`): per
  axis linear from the inner face `max(half - side width, 0.01)` to the outer one, a cylinder's
  distance from its axis for x and z; the side width and the shape decoded from `light_range`
  (0.98 radius) and `inner_radius` (radius - side width - 0.05), which the exe sends as for any
  probe (the radius plus its tie-breaker, below: the side width exact, a cylinder's -radius above
  2.26, a box's below 1.4 on Rudnya); out: `w / 4` subtracted from rt 32 (R8G8B8A8_UNORM, W up to 4 in 1/255 x 4 steps, 0.69d's
  own encoding).
- damp: `W = 4 (1 - rt32)` (never below the probe's own w), out alpha `(1 - min(W, 1))^(w/W)`.
- light: the stock program's diffuse and the probe's reflection as 0.69d draws it, both times
  `w / max(W, 1)` (three-maps-021-lighting@24; until @23 the stock program's specular). The
  normal's decode, the diffuse, SSAO and the blend_to cubes are the stock program's instructions.

**The reflection (@24).** The cubes are 0.69d's own chains (the converter re-encodes every mip),
but the stock program picks their mip as 0.26 does, `r sqrt(N.V) (n - 1)` of its roughness `r`:
a rough floor seen at a grazing angle (N.V 0.1, the floor 8 m ahead) took mip 1.9 of 6, a mirror
of the room's windows and doors, where 0.69d takes 5.9 at every angle (School's dark rooms "too
glossy", Cologne's lab table, the owner 2026-11-29). 0.69d's `environment_probe.ps` (its box,
parallax-corrected permutations; 133 of School's 135 local boxes, 62 of Cologne's 63, are such):

- `rho = 1 - smoothness`; the chain's mip `k` is convolved at `rho_k = (2^(0.85 k) - 1) /
  (2^(0.85 (M - 1)) - 1)`, `M` its mip count (the exe fills `m_material_parameters_3` with the
  inverse's constants, 0x2004445c4: `1 / (1 - 2^(0.85 (M - 1)))`, `2^(0.85 (M + 1)) / (2^(0.85 M)
  - 2^0.85)`, `M`), so `mip = log2(rho (2^(0.85 (M - 1)) - 1) + 1) / 0.85`, whatever the angle;
- the direction: `N + (1 - rho^2)(sqrt(1 - rho^2) + rho^2)(R - N)`, then the point where it leaves
  the probe's box, seen from the probe's centre;
- Fresnel `F0 A + B`, A (alpha) and B (green) of `textures/engine/dfg_1` (128 x 128) looked up at
  `(rho, N.V)`. The texture is a split-sum table with N.V across and roughness down; 0.69d reads
  it the other way round, and the program draws what 0.69d draws (`dfg069.h`, 17 x 17 points).

The G-buffer holds 0.26's roughness `r`; its GGX alpha `0.5 r^6 + 0.1 r` is 0.69d's `rho^2`, the
alpha the converter gave every 0.69d material its gloss by (resource-porter
`docs/survarium-069d-to-026.md`, "Gloss"). 0.26's own models in a 0.69d scene (weapons, hands)
take the same rule. Global probes keep the stock program.

Specular follows the same tier rule as the diffuse (INFERRED: 0.69d's local tier composes the SH
light; its reflections' composition was not read).

## The detail tier and the whole falloff (three-maps-021-lighting@25)

The owner's report of 2026-11-29 at School's upper floor (37.85, 22.09, 125.77, looking down the
room): "a shadow that pops in near the dark room". It is no shadow but the edge of the detail probe
`insidefloor2_3(7)` (layer 2, a box turned 90 degrees about x, `gradient_attenuation`, power 1),
which the tiers left to 0.26g's lerp: a hard-edged box, the floor across it 7 -> 30 (grey, the
headless capture) where 0.69d ramps 9 -> 18. School has 16 detail probes (layer 2) and 21 probes the
tier programs could not draw (the detail ones, 4 local ones of power 2 with the gradient, 1 of power
6, a local sphere); Cologne a local one of power 0.1 and 2 of power 2; Rudnya and Vostok have no
detail probe.

0.69d (PROVEN, bytecode of its `environment_probe.ps` box 00111011, sphere 20000011 permutations,
`compose_{detail,local,global}_probe_lighting.ps`):

- a probe's weight is `(1 - t)^p` with `t` linear over the side width from the inner face
  (`cb4[0]`) to the outer (`cb4[1].xyz`), `p` its `attenuation_power` (`cb4[1].w`): per axis for a
  box, of the distance from the centre for a sphere (`cb4[2].xyz` its centre); with
  `gradient_attenuation` (`cb4[2].w > 0.5`) times `saturate(0.5 - 0.5 y)^p`, `y` the local y in the
  unit box (`cb2[5]`): full at the -y face, nothing at the +y one;
- the detail tier is `sum(w L) / max(W_d, 1)`, the local tier is scaled by `saturate(1 - W_d)`, the
  global by `saturate(1 - W_d - W_l)`.

The converter now marks every layer 1 and 2 probe, its radius
`-(1024 detail + 1 + floor(511 / (1 + R)) + (c + 0.5) / 1024)`, `c = shape + 4 gradient + 8 q`
(shape 0 a box, 1 a cylinder, 2 a sphere, each on the box around it; `q` its power in 0.05 steps, 1
to 127): the sort (largest first) keeps 0.26g's order in a tier and puts every detail probe after
every local one. The new families `environment_probe_tier_falloff_{weight,damp,light}` (TIER_FALLOFF
1; `probes.sh build`, 48 blobs, the first 24 unchanged) draw the weight above from the shape, the
gradient and the power patch 203 sends them (@28, "What the programs receive"); the light pass keeps
@24's reflection. Patch 203 compiles its three rounds with them, and its draw runs the local tier's three
runs and then, from the first probe below -1024 on, the detail tier's: at the done site of a tier's
last probe (the next probe of the other tier, or the list's end; `probe_tiers::done_at`) the runs
rewind to the tier's first probe; after the local tier's light, rt 32 is cleared to 1 and bound alone
for the detail tier's weights (`Action::NextGroup`), and the loop goes on. Its damp multiplies all the
light so far by `1 - min(W_d, 1)`: the local tier by `saturate(1 - W_d)` as 0.69d, the global by
`(1 - min(W_l, 1))(1 - min(W_d, 1))` where 0.69d takes `saturate(1 - W_d - W_l)` (they differ only
where both tiers' weights are between 0 and 1).

## What the programs receive (three-maps-021-lighting@28)

@25's programs read the falloff from the fraction of `light_range / 0.98`. In the game (School,
2026-11-29, headless) that made things worse: the edge 9 -> 25 -> 50 where 0.69d ramps 9 -> 18, and
rooms without a detail probe washed out with rounded dark patches. PROVEN offline
(`check_probe_tiers_026g.py`, the original exe's own code in Unicorn):

- The constants reach the program. The stage's constructor (0x17F4F0) names its handles
  (register_constant_host 0x3C8BC0, 0x17F8E0..0x18010E): +F0h s_eye_ray_corner, +100h light_range,
  +104h probe_location, +108h inner_radius, +10Ch num_mips, +110h color_parameters, +134h / +138h
  outer / inner_cube_side_sizes, +150h / +154h world_to_inner / outer_probe, +158h probe_index, +15Ch
  probes_blend_factor. In the loop, after each pass's apply_pass (0x18110F), render_environment_probes
  sets s_eye_ray_corner, light_range from [esp+58h] = 0.98 x probe+320h (0x180EEF), probe_location
  (probe+314h, the program's 12 bytes: inner_radius at 316 is not touched), inner_radius from
  [esp+5Ch] = probe+324h - 0.05 (0x180F0B), num_mips, color_parameters, probe_index, the side sizes
  and the two transforms (0x18138E..0x181609), each through set_memory (0x11B5A0) at the offset and
  size the bound program's constant table gave the handle (constants_handler<1>::assign 0x3D6830;
  no global binding names light_range or inner_radius, register_constant_binding 0x3BCCC0's 20
  callers). (The worker before read stage_lights::render_model_probe_lighting's 0x191466, the forward
  models' probe, as this loop: that one sends max(radius, 0).)
- The radius does not reach it as the converter wrote it. The render probe's constructor sets a
  tie-breaker at +380h, `0.1 x ((this x 8088405h + 1) >> 12) / 2^20` (0x1C2F2E..0x1C2FA6): a hash of
  the probe's address, 0 to 0.1, another every run. set_properties adds it to the radius (+320h) and
  to the radius less the side width (+324h, 0x1C370F). 0.1 is 102 of the fraction's 1024ths: the code
  `c` came out of @25's decoding as another shape, power or gradient for 9 of School's 9 probes in the
  check (a box as a sphere or a cylinder: the rounded patches; a power of 0.4 to 0.9: the washed-out
  rooms). The side width is exact (the tie is in both).

So patch 203 sends them itself: at `env_probes.technique`, in a tier's run, it reads the probe's +320h,
+324h and +380h, takes the tie off the radius (exact to 1/8 of a 1024th), parses the converter's code
(`Falloff::of_radius`: a shape 3 or a power 0 stops the game, as any probe the converter does not
write) and writes the loop's two locals: [esp+58h] = `c` and [esp+5Ch] = the side width. The loop
sets light_range and inner_radius from them after the pass's apply, so the program receives both
exact; the next probe's head computes its own locals again, and a native probe (Native) is not
touched. @28's `environment_probe_tier_falloff_*` read `c = light_range` and the side width
`inner_radius`. The check runs the loop over School's probes in the original and the build: every
tiered pass receives its probe's code and side width whatever its tie, the global's passes and a scene
without the marker the original's bytes.

In the game (headless captures, 1280x720, the setup of the earlier `det-before`/`det-after`: the
live content, the test patches 76 to 79 of School's converted projects and @25, then @28's 24 blobs
and this exe): the floor's band means (rows 560-640, 80 px columns) at the owner's spot
`owner_4_shadow`, 0.69d / before (the detail probe lerped) / @25 / this:

    0.69d    11 11 13 18 17 17 18 21 21 20 14  9
    before    8  8  9 23 31 30 32 34 34 33 22 17
    @25       8  8  9 27 34 43 46 49 49 47 33 27
    this      8  8 11 16 16 15 17 19 20 19 13  9

z -0.6 and +0.6 the same (0.69d 15 16 16 19 22 24 24 20, this 14 15 15 17 20 23 23 19; 0.69d 11 11
13 12 15 17 14, this 8 9 10 10 13 16 13). Mean 8x8-tile distance to 0.69d: owner_4_shadow 5.53 /
27.38 / 1.94, owner_3_fire 11.27 / 71.18 / 10.29, owner_1_floor 2.72 / 37.82 / 2.73; the three other
detail edges (floor3_2(18), floor3_2(19), insidefloor2_3(23)) 1.62 / 32.60 / 1.74, 1.50 / 39.04 /
1.59, 1.92 / 2.37 / 1.94. owner_1_floor and owner_3_fire against before: mean |change| 0.32 and 1.43
levels. Rudnya's church (five views, one up into the belfry, church(8) the cylinder) and Cologne's
lab table (two), each map reconverted by the converter that packs the code, against the live
content with main's patch 203: mean |change| 2.1 to 3.9 levels, no edge or patch moved.

Rudnya's cylinders as revision 75 draws them: its radii are the earlier `-(shape + 0.25 + 0.5 / (1 +
R))` (church(8) -2.3632, church(9) -2.3739, boxes -1.278 to -1.395), read by `environment_probe_tier_*`
as a cylinder where `-light_range / 0.98 >= 2`: with the tie at most 0.1 a cylinder stays above 2.26
and a box below 1.4, so both churches are drawn as cylinders (the check, on the original's own
constants).

## What every frame of every map runs

- Three lohooks of render_environment_probes, per probe of the sorted list: `next` reads the
  probe's radius and the scene's marker and, without both marks, returns with the state Native
  unchanged; `technique` and `done` read the state (Native) and return. No render target, no
  technique, no constant is written in Native. The kept slots exist only inside `Tiers`.
- The four box effects' compiles: six more techniques each, at load; techniques 0 and 1 are compiled
  by the game's own instructions with the game's own arguments (the hooks write only in a round).
- The exe bytes the patch changes outside the arena: the 31 site spans, each a `jmp` to its entry
  (5 bytes) and nops to the span's end; the entry saves the machine, runs the handler, restores it
  and replays the span's own instructions: 0x180B94 (10), 0x181109 (6), 0x181639 (8), and per
  compile +83h (7), +0E4h (11), +142h (7), +262h (9), +315h (7), +33Dh (5), +406h (5) at 0x18A720,
  0x18B770, 0x18C7C0, 0x18D810. In Native and outside a round every handler returns `Continue`.

## Other maps: dead code

- **The content.** Two quick content builds of revision 74, main's manifest and this stack's (main,
  the sun colour #2593, the shade #2682 and this change), each a patch over the live patches 12 to
  73: 41 files differ for players. The six `projects/v069d_level_01/*/client_project` (the sun
  colour and the probe marks), the 10 tone programs (#2682: one literal), the 24 new
  `environment_probe_tier_{weight,damp,light}.ps` programs and `shaders/masks`. The masks' diff is 18
  added leaves, the three new families' rows (the stock probe family's six macros each); none of the
  766 leaves players have changes. A family's key is made from its own row (looked up by its name),
  so a row added for a new family selects nothing for an existing one, as composition_v044a.ps's row
  did (patch 178).
- **The data.** Every project of both contents (278 with probes) read for a probe radius below 0:
  stock level_07's `indoor(28)` (-0.4, 18 projects) and Rudnya's six projects (62 each); and for
  the scene marker: only Rudnya's six projects carry 33000 to 33999 (33001).
- **What an unmarked scene executes.** See "What every frame of every map runs" above: three
  pass-through handlers per probe, six more techniques compiled per box effect at load, none of
  them selected.

## Checked

Rudnya only (patch 176's capture, the tester's cameras, vertical fov 70 at 1280x1024; before: this tree
without patch 203 with main's map plus the sun colour fix and lighting@14; after: patch 203, the
map's local probes marked, the tier programs). The seam's ridge (median display luma on the line
the seam draws, and 20-30 px either side), 0.69d / before / after:

    05-church-inside-d   49 between 43 and 45 / 97 between 41 and 43 / 46 between 41 and 43
    05-church-inside-e   50 between 40 and 46 / 79 between 37 and 45 / 48 between 39 and 45
    05-church-inside-f   49 between 44 and 45 / 80 between 53 and 53 / 48 between 44 and 47

Pixels more than 25 levels brighter before than after: church c2 to j and the station's a2, h and k
(d 33 092 -> 0, e 10 157 -> 21, f 15 292 -> 607, g 25 136 -> 196, i 17 092 -> 248, station a2 1 737 ->
522, h 604 -> 32). The first batch's seven views: mean |change| 0.5-1.6 levels, largest 160x128
tile 0.3-2.3. The 112 kept poses: one tile moved more than 12 levels (charger_216_0, nearer 0.69d,
10.3 -> 8.6); mean tile distance to 0.69d 12.88 -> 12.82; 7 poses nearer, 2 farther (at most 0.5).
At r_lighting_quality 0 and r_shading_quality 0 (the 0 program set) the same: d 49 / 98 / 47, e 49 / 79 / 48,
f 48 / 79 / 49 on the seam, the sides as above.
Left: the belfry's opening (05-church-inside-f) keeps a soft rim, the global tier's light in the gap
between the church's environment_probe and church(8), where 0.69d's own weights are 0 too (W = 0 at
y 30.0-30.2 by the model): 0.69d's global tier there is darker than 0.26g's lerped one (not this
patch).

## Limits

- The exe reads the converter's radius encoding of @25 and later (`-(1024 detail + 1 + K + (c + 0.5) /
  1024)`): it ships with the content that converter makes and three-maps-021-lighting@28 (Rudnya's
  revision 75 radii, the earlier encoding, would draw with wrong falloffs or stop the game).

- rt 32 holds W/4 in 8 bits: W to 4 at 1/64 steps (0.69d's own).
- A tiered probe's power outside 0.05 to 6.35 or off the 0.05 grid is refused by the converter, and a
  radius whose code no converter writes stops the game at its pass; a
  tiered probe on an effect without the rounds (smart attenuation, a sphere effect) stops the game
  (no silent fallback). A detail probe before a local one in the sorted list stops it too.
- The global tier stays 0.26g's lerp (0.69d averages its global probes too; not in this patch).
- The lobby room (marker 33100): its builder places its probes as 0.26g draws them (no negative
  radius), so it draws as before.
- The exe ships with three-maps-021-lighting@16 in the same release, as patch 178 with its pack:
  its extra techniques are compiled for every map at load, and without the tier programs the first
  map load does not end (seen: this exe over revision 73's content stayed idle after "create replay
  network client"; main's exe ran).
