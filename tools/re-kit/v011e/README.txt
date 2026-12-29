Original retail Survarium 0.11e, build 884.

identity.json pins the executable. All va values are preferred virtual
addresses (image base 0x10000), not RVAs and not 0.26 addresses.

functions.tsv: va, status, size, name. verified-pdb means the original build's
function-structure.jsonl.gz provides the exact identity, RVA and size; it does
not certify an ABI for a new caller.

Source catalog:
vostok-versions/versions/0.11e/builds/884/function-structure.jsonl.gz
and source-files.tsv. The reconstructed C++ tree is labeled 0.100b; compare
original PDB source hashes and 0.11e instructions before borrowing its logic.

The grass entries marked reviewed match grass_world.cpp and the retail
instructions. The sizes span the first instruction through the return.
setup_seed_clk and its inlined copy at 0x00632a66 in the constructor read
GetTickCount and store the result in six consecutive generators starting
at 0x08c18054. The model, orientation and scale selectors advance +8, +12
and +20 by x * 0x08088405 + 1 and use the high 20 bits. The layer loop
inlines these draws at 0x00632fc6, 0x0063302e and 0x00633197, skipping the
second when the layer has fixed orientation. Compare the 0.26g constructor
at 0x0015f800, which initializes the corresponding six streams to zero,
and grass_world::initialize at 0x00160a90.

The rain entries support the Vostok evening/rain port investigation. Original
render_rain_shadow_map is 0x00627bb0, 1863 bytes. Its PDB statement ranges put
projection/alignment at +0x59..+0x2a8 and caster filtering/draws at +0x490..+0x536.
These are original-build findings; they are not hooks into the shipped client.

render_to_hw_shadowmap (0x0061c7c0) stores a tenth of its light's z_bias in
stage_lights+9DCh (0x0061cec1, the factor at 0x0080efac), which the lights'
programs read as shadow_z_bias; 0.26g stores the whole.

Sun shadow casters (reviewed against stage_shadow_direct.cpp and retail
code). prepare_models ends with the cleanup block at 0x00623d91..0x00623dae.
It tests r_test_shadow_culling0 at 0x00623a6f (previous cascade) and
r_test_shadow_culling1 at 0x00623c60 (opaque caster filter). The two
switches at 0x009ba82e and 0x009ba82f both default to 1. The remove_if
at 0x00623cee calls 0x00078830, whose search at 0x000789f0 calls the
predicate at 0x00078790 with the surface instance in ESI. Retail compares
its dynamic screen factor (+0x10) against 0.30 at shadow quality zero or
0.05 otherwise. Do not copy the different thresholds or translucency
branch from the reconstructed source. With Hi-Z enabled (options +0x115)
the predicate also rejects an occluded surface (+0x19) at 0x000787c4.

Ambient occlusion (read in the retail code, 2026-12-14). stage_ambient_occlusion::execute
(0x00704940) applies effect_ssao_accumulation's technique 1 when the render options'
r_ambient_occlusion_quality (+0xd0, registered at 0x0055ad57) is 2 or more, else technique 0
(cmp/sbb/inc at 0x00704bae). effect_ssao_accumulation::compile (0x007b9790) makes technique 0 with
ssao_accumulation.ps and technique 1 with ssao_accumulation_hq.ps, both binding engine/ssao_rotate as
t_random_rotates, $user$position and $user$normal. ssao_accumulation.ps has four blobs keyed by
GLOBAL_POST_PROCESS_QUALITY (r_post_process_quality as it is: render_cc_u32::fill_macro at 0x0012de20
turns a nonzero value other than 3 into 3 only for GLOBAL_LIGHTING_QUALITY and GLOBAL_SHADING_QUALITY).
Captures with r_ambient_occlusion_quality 0 drew what 1 draws (observed; the reference rig, 2026-12-14).
register_samplers (0x007982b0): s_position point/clamp, s_linear linear/wrap.

Rain on wet surfaces (read in the retail code, 2026-12-14). stage_pre_rain::execute (0x00628300)
returns through execute_disabled unless the render options' shading quality (+0xcc of [0x08c20d70],
0x0062832b) is nonzero and the scene view's post-process parameters say use_rain (+0x25c) for a
lit view; it walks rain_offset (+0x34: +random(0.75) whenever the counter +0x38, growing by twice the
frame's time, passes 1 + random(0.5)), renders the rain shadow map (0x00627bb0), then applies
effect_wet_surface's technique 4 (the copy, t_base the normal target, into rt 0xb) and technique 0
(wet_sufrace_normal_modify) into the normal target (rt 0xa, 0x0062856c) with s_eye_ray_corner
(context +0x3de4), view_to_shadow (transposed), rain_offset and rain_density, the scene view's
environment_rain_wet_intensity (+0x3a0, 0x00628514). The program's blob is vostok 0.10b's source
byte for byte (srp-026g/shaders/v011w.sh check).

The death effect (read in the retail code, 2026-12-17). game_world::load (0x005dee10) asks with each
map for particles/player_death 16 times (class 0x40, 0x005df187..0x005df1b0, after weapons/trace), and
game_world::on_project_loaded (0x005de2c0) keeps the 16 at game_world+0x264..+0x2A0 (0x005de629..
0x005de6e0). No 0.11e function reads those slots back (every instruction of the PDB's functions with
a +0x264 or +0x1A4 operand, the +0xC0 interface play_particle 0x00795a10 is called through), so the
alpha loads it and draws it nowhere found. 0.26g has no such name or slot.
