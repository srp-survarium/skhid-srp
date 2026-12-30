// present.wgsl as a compute program, from the pixels around one onwards.

@group(0) @binding(0) var<storage, read> given: array<GivenWay>;
@group(0) @binding(1) var<storage, read> given_pixels: array<array<vec4f, 25>>;
@group(0) @binding(2) var<storage, read_write> results: array<array<vec4f, 2>>;

@compute @workgroup_size(64)
fn prove(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&given) {
        return;
    }
    let one = given[id.x];
    pixels = given_pixels[id.x];
    way = PresentRow(one.sharpen, 1.0, 0.0, 0.0);
    let sharp = sharpened(vec2i(2));
    let one_encoded = whole_picture(vec2i(2)).rgb;
    way = PresentRow(1.0, one.power, one.toe, 0.0);
    results[id.x] = array(vec4f(sharp, 0.0), vec4f(with_gamma(one_encoded), 0.0));
}
