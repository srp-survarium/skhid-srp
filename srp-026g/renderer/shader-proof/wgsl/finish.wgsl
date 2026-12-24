// finish.wgsl as a compute program, from a light and a place in the picture onwards.

@group(0) @binding(0) var<storage, read> given: array<GivenLight>;
@group(0) @binding(1) var<storage, read> given_rows: array<FinishRow>;
@group(0) @binding(2) var<storage, read_write> results: array<array<vec4f, 2>>;

@compute @workgroup_size(64)
fn prove(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&given) {
        return;
    }
    let one = given[id.x];
    last = given_rows[one.row];
    from_cube = one.from_cube;
    let encoded = finished_encoded(one.seen, one.place);
    results[id.x] = array(vec4f(encoded, 0.0), asked_of_cube);
}
