// sky.wgsl as a compute program, from a direction and from a place onwards.

@group(0) @binding(0) var<storage, read> given: array<GivenRay>;
@group(0) @binding(1) var<storage, read> given_texels: array<array<vec4f, SLOTS>>;
@group(0) @binding(2) var<storage, read> air: array<AirRow>;
@group(0) @binding(3) var<storage, read> given_weather: array<WeatherRow>;
@group(0) @binding(4) var<storage, read_write> results: array<Result>;

struct Result {
    clear: vec4f,
    sky: vec4f,
    // What it adds, and what it leaves.
    fog: vec4f,
    // Coordinates, the filter's number, how many times.
    asked: array<vec4f, SLOTS>,
    // Of the normals' map.
    to_the_right: vec2f,
    down: vec2f,
}

@compute @workgroup_size(64)
fn prove(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&given) {
        return;
    }
    let ray = given[id.x];
    weather = given_weather[0];
    moment.time = ray.time;
    texels = given_texels[id.x];
    let sky = sky_light(ray.direction, ray.to_the_right, ray.down, ray.eye_height);
    let between = fog(ray.from_eye, ray.eye_height);
    results[id.x] = Result(
        vec4f(clear_sky(ray.direction), 0.0),
        vec4f(sky, 0.0),
        vec4f(between.added, between.left),
        asked,
        asked_to_the_right,
        asked_down,
    );
}
