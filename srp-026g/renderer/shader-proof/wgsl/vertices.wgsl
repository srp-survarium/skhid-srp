// surface.wgsl's vertex programs as a compute program.

@group(0) @binding(0) var<storage, read> given: array<GivenVertex>;
@group(0) @binding(1) var<storage, read_write> results: array<Result>;

struct Result {
    position_clip: vec4f,
    tangent_world: vec3f,
    was_depth: f32,
    binormal_world: vec3f,
    seen: f32,
    normal_world: vec3f,
    vertex_alpha: f32,
    uv: vec2f,
    motion: vec2f,
}

@compute @workgroup_size(64)
fn prove(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&given) {
        return;
    }
    let one = given[id.x];
    stills[0] = one.world_from_own;
    view = one.view;
    let crossing = materials_crossing(
        StillVertex(one.position, one.normal, one.tangent, one.binormal, one.uv, one.colour, 0u),
    );
    let place = placed(one.position, 0u);
    let targets = thin_targets(place.position_clip.xyw, was_clip(place.position_world).xyw, id.x, false);
    results[id.x] = Result(
        crossing.position_clip,
        crossing.tangent_world,
        targets.was_depth,
        crossing.binormal_world,
        bitcast<f32>(targets.surface),
        crossing.normal_world,
        crossing.vertex_alpha,
        crossing.uv,
        targets.motion,
    );
}
