// surface.wgsl's pixel programs as a compute program: what a card would interpolate and sample comes from a list, and
// what a texture is asked for is written down.

@group(0) @binding(0) var<storage, read> given_rows: array<SurfaceRow>;
@group(0) @binding(1) var<storage, read> given: array<GivenPixel>;
@group(0) @binding(2) var<storage, read> given_texels: array<array<vec4f, SLOTS>>;
@group(0) @binding(3) var<storage, read_write> results: array<Result>;

struct Result {
    above_the_cut: f32,
    seen: f32,
    octahedral: vec2f,
    normal_world: vec4f,
    albedo: vec4f,
    params: vec4f,
    light: vec4f,
    // Coordinates, the filter's number, how many times.
    asked: array<vec4f, SLOTS>,
}

@compute @workgroup_size(64)
fn prove(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&given) {
        return;
    }
    let pixel = given[id.x];
    row = given_rows[pixel.row];
    moment.time = pixel.time;
    texels = given_texels[id.x];

    let front = pixel.front == 1u;
    let crossing = MaterialsCrossing(
        vec4f(),
        pixel.uv,
        pixel.vertex_alpha,
        pixel.tangent_world,
        pixel.binormal_world,
        pixel.normal_world,
        id.x,
    );
    let look = look_at(crossing, front);
    let targets = materials_targets(look, crossing.still, front);
    results[id.x] = Result(
        above_the_cut(look.first),
        bitcast<f32>(targets.sample_surface),
        targets.normal,
        vec4f(look.normal_world, 0.0),
        targets.albedo,
        vec4f(targets.params_a, targets.params_b),
        targets.light,
        asked,
    );
}
