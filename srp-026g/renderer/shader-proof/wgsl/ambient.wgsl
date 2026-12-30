// ambient.wgsl as a compute program: what its pass writes for a surface, what one light alone gives, and which lights a
// place finds.

@group(0) @binding(0) var<storage, read> given: array<GivenPoint>;
@group(0) @binding(1) var<uniform> around: AmbientRow;
@group(0) @binding(2) var<uniform> fresnel_069d: Fresnel069d;
@group(0) @binding(3) var<storage, read> probes: array<ProbeRow>;
@group(0) @binding(4) var<storage, read> ambient_lights: array<AmbientLightRow>;
@group(0) @binding(5) var<storage, read> lit: array<u32>;
@group(0) @binding(6) var<uniform> grid: GridRow;
@group(0) @binding(7) var<storage, read> cells: array<vec2u>;
@group(0) @binding(8) var<storage, read> entries: array<u32>;
// Four in a row: a cube's first mip in the array, and how many it has over the lowest byte.
@group(0) @binding(9) var<uniform> cube_mips: array<vec4u, 256>;
@group(0) @binding(10) var<storage, read_write> results: array<array<vec4f, 4>>;

@compute @workgroup_size(64)
fn prove(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&given) {
        return;
    }
    let one = given[id.x];
    given_place = one.place;
    given_eye = one.eye;
    depth = 1.0;
    albedo = vec4f(one.albedo, 1.0);
    normal = vec4f(one.normal, 0.0, 0.0);
    params_a = vec4f(one.params_a, 0.0, 0.0);
    params_b = vec4f(one.params_b, 0.0, 0.0);
    let to_eye = unit(given_eye - given_place);
    let matter = Matter(vec3f(0.0), one.params_a.x, one.params_a.y, one.params_b.x, one.params_b.y);
    let p = Point(given_place, direction_from_octahedral(one.normal), to_eye, matter, NOTHING_AROUND);
    switch one.asks {
        case ASKS_ALL: {
            ALONE = false;
            let sent = ambient_light(vec4f(0.5));
            ALONE = true;
            let on_white = ambient_light(vec4f(0.5));
            let light = ambient(p);
            results[id.x] = array(sent, on_white, vec4f(light.diffuse, 0.0), vec4f(light.mirrored, 0.0));
        }
        case ASKS_PROBE: {
            let light = light_of_probe(one.number, p);
            let share = share_of_probe(one.number, p);
            results[id.x] = array(
                vec4f(share),
                vec4f(light.diffuse, 0.0),
                vec4f(light.mirrored, 0.0),
                vec4f(0.0),
            );
        }
        case ASKS_AMBIENT_LIGHT: {
            let share = share_of_ambient_light(one.number, p);
            results[id.x] = array(
                vec4f(share),
                vec4f(ambient_lights[one.number].colour, 0.0),
                vec4f(0.0),
                vec4f(0.0),
            );
        }
        default: {
            results[id.x] = array(searched(p), vec4f(0.0), vec4f(0.0), vec4f(0.0));
        }
    }
}

// How many probes and how many ambient lights of the whole map give a place some of their light, and how many of them
// its cell does not name.
fn searched(p: Point) -> vec4f {
    let here = near(p.place);
    var found = vec4f(0.0);
    for (var number = 0u; number < arrayLength(&probes); number++) {
        if share_of_probe(number, p) > 0.0 {
            found.x += 1.0;
            found.z += select(1.0, 0.0, is_named(here.probes, here.ambient_lights, number));
        }
    }
    for (var number = 0u; number < arrayLength(&ambient_lights); number++) {
        if share_of_ambient_light(number, p) > 0.0 {
            found.y += 1.0;
            found.w += select(1.0, 0.0, is_named(here.ambient_lights, here.end, number));
        }
    }
    return found;
}

fn is_named(begin: u32, end: u32, number: u32) -> bool {
    for (var entry = begin; entry < end; entry++) {
        if entries[entry] == number {
            return true;
        }
    }
    return false;
}
