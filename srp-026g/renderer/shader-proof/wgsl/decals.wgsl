// decal.wgsl as a compute program, from the place in the world onwards.

@group(0) @binding(0) var<storage, read> given_rows: array<DecalRow>;
@group(0) @binding(1) var<storage, read> given_looks: array<LookRow>;
@group(0) @binding(2) var<storage, read> given: array<GivenPixel>;
@group(0) @binding(3) var<storage, read> given_texels: array<array<vec4f, SLOTS>>;
@group(0) @binding(4) var<storage, read_write> results: array<Result>;

struct Result {
    in_box: vec3f,
    is_painted: f32,
    albedo: vec4f,
    normal: vec4f,
    params: vec4f,
    // Coordinates, the filter's number, how many times.
    asked: array<vec4f, SLOTS>,
}

@compute @workgroup_size(64)
fn prove(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&given) {
        return;
    }
    let pixel = given[id.x];
    let row = given_rows[id.x];
    look = given_looks[pixel.look];
    texels = given_texels[id.x];
    let in_box = place_in_box(row, pixel.place_world);
    let facing = facing_of(row, pixel.normal);
    let paint = paint_of(row, pixel.normal, facing, place_on_picture(in_box), vec2f(), vec2f());
    results[id.x] = Result(
        in_box,
        select(0.0, 1.0, is_painted(row, in_box, facing)),
        paint.albedo,
        paint.normal,
        paint.params_a,
        asked,
    );
}
