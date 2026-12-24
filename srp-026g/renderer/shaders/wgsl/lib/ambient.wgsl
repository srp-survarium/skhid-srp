// The light from all sides at a place: of the probes around it, and of the lights that authors put there.
//
// Shipped, by hand from: environment_probe_lighting.ps, ambient_light.ps, apply_ambient_lights.ps,
// apply_ssao_and_hba.ps, composition.ps; of our packs environment_probe_tier_falloff_weight.ps, _damp.ps and _light.ps;
// of 0.11e skylight.ps, environment_probe_lighting.ps and resolve_lighting.ps.

struct Point {
    place: vec3f,
    normal: vec3f,
    // To the eye, of length 1. Only what is mirrored depends on it.
    view: vec3f,
    matter: Matter,
    share: Share,
}

struct Matter {
    albedo_linear: vec3f,
    // How much is mirrored by a surface seen straight on.
    fresnel: f32,
    // From 0, a mirror, to 1. The materials have the word the other way round.
    rough: f32,
    translucency: f32,
    // How strong its highlights are.
    specular: f32,
}

// How much of the light from all sides gets to a place past what stands around it.
struct Share {
    diffuse: f32,
    mirrored: f32,
}

const NOTHING_AROUND: Share = Share(1.0, 1.0);

// Light that arrives, for the two ways in which a surface sends it on.
struct Lit {
    diffuse: vec3f,
    mirrored: vec3f,
}

fn ambient(p: Point) -> Lit {
    let here = near(p.place);
    var light = turned_by_ambient_lights(light_of_probes(p, here), p, here);
    let up = power(saturate((p.place.y - around.low) * around.per_metre), around.power);
    light.diffuse *= lerp3(around.low_colour, around.high_colour, up) * p.share.diffuse;
    light.mirrored *= p.share.mirrored;
    return light;
}

// What a surface sends to the eye of the light from all sides.
fn sent_to_the_eye(light: Lit, p: Point) -> vec3f {
    let grazing = pow5(1.0 - saturate(dot(p.normal, p.view)));
    let squared = p.matter.albedo_linear * p.matter.albedo_linear;
    let tint = sqrt(squared / max(length(squared), 0.0001));
    if around.look == LOOK_V011 {
        var colour = vec3f(select(p.matter.specular, 1.0, p.matter.translucency > 0.0));
        if p.matter.fresnel > 0.2 {
            colour *= lerp3(tint, vec3f(1.0), grazing);
        }
        return colour * clamp(light.mirrored, vec3f(0.0), vec3f(8.0))
            + p.matter.albedo_linear * clamp(light.diffuse, vec3f(0.0), vec3f(8.0));
    }
    // A metal has the colour of its light from its albedo.
    let white = saturate(grazing - p.matter.fresnel * p.matter.fresnel * 4.0 + 1.04);
    let colour = lerp3(tint * p.matter.specular * 1.3, vec3f(p.matter.specular), white);
    return p.matter.albedo_linear * max(light.diffuse, vec3f(0.0)) + colour * max(light.mirrored, vec3f(0.0));
}

// Of a probe, or of all of one tier: their light, each times its share, and the sums of the shares for the two parts.
struct Layer {
    mixed: u32,
    light: Lit,
    shares: vec2f,
}

// The probes hide one another. This goes from the last one drawn to the first, and each layer gets its share of what
// those above it leave.
fn light_of_probes(p: Point, here: Near) -> Lit {
    var sum = Lit(vec3f(0.0), vec3f(0.0));
    var left = vec2f(1.0);
    var layer = Layer(MIXED_ALONE, sum, vec2f(0.0));
    for (var entry = here.probes; entry < here.ambient_lights; entry++) {
        let number = entries[entry];
        if !is_lit(0u, number) {
            continue;
        }
        let share = share_of_probe(number, p);
        if share == 0.0 {
            continue;
        }
        let mixed = probes[number].mixed;
        if mixed == MIXED_ALONE || mixed != layer.mixed {
            sum = under(sum, left, layer);
            left *= 1.0 - min(layer.shares, vec2f(1.0));
            if all(left == vec2f(0.0)) {
                return sum;
            }
            layer = Layer(mixed, Lit(vec3f(0.0), vec3f(0.0)), vec2f(0.0));
        }
        let light = light_of_probe(number, p);
        let shares = vec2f(select(share, 0.0, probes[number].gives == GIVES_MIRRORED_ALONE), share);
        layer.light.diffuse += light.diffuse * shares.x;
        layer.light.mirrored += light.mirrored * shares.y;
        layer.shares += shares;
    }
    sum = under(sum, left, layer);
    left *= 1.0 - min(layer.shares, vec2f(1.0));
    sum.diffuse += light_of_sky(p) * left.x;
    return sum;
}

fn under(sum: Lit, left: vec2f, layer: Layer) -> Lit {
    let of_all = left / max(layer.shares, vec2f(1.0));
    return Lit(sum.diffuse + layer.light.diffuse * of_all.x, sum.mirrored + layer.light.mirrored * of_all.y);
}

fn is_lit(from_word: u32, number: u32) -> bool {
    return ((lit[from_word + (number >> 5u)] >> (number & 31u)) & 1u) != 0u;
}

fn share_of_probe(number: u32, p: Point) -> f32 {
    let away = p.place - probes[number].at;
    let outer = probes[number].outer;
    let inner = probes[number].inner;
    let per_metre = probes[number].per_metre;
    let reach = probes[number].reach;
    if reach == PROBE_BALL {
        let far = length(away);
        return select(1.0 - smooth_step((far - inner.x) * per_metre.x), 0.0, far > outer.x);
    }
    let along = vec3f(dot(away, probes[number].x), dot(away, probes[number].y), dot(away, probes[number].z));
    let far = abs(along);
    if any(far > outer) {
        return 0.0;
    }
    if reach == PROBE_BOX || reach == PROBE_BOX_BY_NORMAL {
        let share = share_in_box(far, inner, per_metre);
        if reach == PROBE_BOX {
            return share;
        }
        let normal = normal_in_box(p.normal, probes[number].x, probes[number].y, probes[number].z, outer);
        // The game compares metres with a share here, and never the side the place is on.
        let edge = 1.0 - inner;
        let facing = dot(saturate(-normal * vec3f(far - edge > vec3f(0.0))), vec3f(1.0));
        let from_behind = dot(saturate(normal * vec3f(-far - edge > vec3f(0.0))), vec3f(1.0));
        return by_normal(share, 1.0 - (1.0 - facing + from_behind));
    }
    var share: f32;
    switch reach {
        case PROBE_EVEN_CYLINDER: {
            share = even(length(far.xz), inner.x, per_metre.x) * even(far.y, inner.y, per_metre.y);
        }
        case PROBE_EVEN_BALL: {
            share = even(length(far), inner.x, per_metre.x);
        }
        default: {
            share = even(far.x, inner.x, per_metre.x) * even(far.y, inner.y, per_metre.y)
                * even(far.z, inner.z, per_metre.z);
        }
    }
    if probes[number].falls == FALLS_UPWARDS {
        share *= saturate(0.5 - 0.5 * along.y / outer.y);
    }
    return power(share, probes[number].power);
}

// `far` along each axis from the middle, in metres.
fn share_in_box(far: vec3f, inner: vec3f, per_metre: vec3f) -> f32 {
    let x = 1.0 - smooth_step((far.x - inner.x) * per_metre.x);
    let y = 1.0 - smooth_step((far.y - inner.y) * per_metre.y);
    let z = 1.0 - smooth_step((far.z - inner.z) * per_metre.z);
    return x * y * z;
}

// The box is a cube in the game's numbers, and a direction there is not the one in the map.
fn normal_in_box(normal: vec3f, x: vec3f, y: vec3f, z: vec3f, outer: vec3f) -> vec3f {
    return unit(vec3f(dot(normal, x), dot(normal, y), dot(normal, z)) / outer);
}

// `smart_attenuation` of a box: less for a surface that does not face its middle.
fn by_normal(share: f32, facing: f32) -> f32 {
    let smart = lerp(facing, 1.0, share);
    return saturate(lerp(share, smart, power(share, 0.75)) * smart);
}

fn even(far: f32, inner: f32, per_metre: f32) -> f32 {
    return 1.0 - saturate((far - inner) * per_metre);
}

fn light_of_probe(number: u32, p: Point) -> Lit {
    let cosine = dot(p.normal, p.view);
    let reflected = 2.0 * cosine * p.normal - p.view;
    let kind = probes[number].light;
    if kind == PROBE_LIGHT_V011 {
        return light_of_probe_v011(number, p, cosine, reflected);
    }
    let behind = diffuse_texel(number, -p.normal) * p.matter.translucency;
    let diffuse = (diffuse_texel(number, p.normal) + behind) * probes[number].diffuse * (1.0 - p.matter.fresnel);
    var mirrored: vec3f;
    if kind == PROBE_LIGHT_V069D {
        mirrored = mirrored_v069d(number, p, saturate(cosine), reflected);
    } else {
        mirrored = mirrored_v026g(number, p, saturate(cosine), reflected, kind == PROBE_LIGHT_V026G_IN_BOX);
    }
    return Lit(diffuse, mirrored * probes[number].mirrored);
}

fn mirrored_v026g(number: u32, p: Point, cosine: f32, reflected: vec3f, in_box: bool) -> vec3f {
    var direction = reflected;
    if in_box {
        direction = where_it_leaves(number, p.place, reflected);
    }
    let mip = p.matter.rough * sqrt(cosine) * probes[number].mips;
    let pair = textureSampleLevel(t_fresnel, linear_to_edge, vec2f(cosine, p.matter.rough), 0.0).rg;
    let fresnel = pair.x * pair.x * (p.matter.fresnel - 0.04) + pair.y * pair.y;
    return mirrored_between_mips(number, direction, mip) * fresnel;
}

fn mirrored_v069d(number: u32, p: Point, cosine: f32, reflected: vec3f) -> vec3f {
    let rough = p.matter.rough;
    let own_rough = sqrt(0.5 * pow(rough, 6.0) + 0.1 * rough);
    let squared = own_rough * own_rough;
    let smooth_part = 1.0 - squared;
    // The rougher it is, the nearer is the middle of what it mirrors to its normal.
    let middle = p.normal + smooth_part * (sqrt(smooth_part) + squared) * (reflected - p.normal);
    let most = exp2(0.85 * probes[number].mips) - 1.0;
    let mip = max(log2(own_rough * most + 1.0) / 0.85, 0.0);
    let pair = pair_v069d(own_rough, cosine);
    let direction = where_it_leaves(number, p.place, middle);
    return mirrored_between_mips(number, direction, mip) * (p.matter.fresnel * pair.x + pair.y);
}

fn pair_v069d(rough: f32, cosine: f32) -> vec2f {
    let at = saturate(vec2f(rough, cosine)) * 16.0;
    let corner = min(floor(at), vec2f(15.0));
    let share = at - corner;
    let first = u32(corner.y) * 17u + u32(corner.x);
    let near_row = pair_at(first) + share.x * (pair_at(first + 1u) - pair_at(first));
    let next_row = pair_at(first + 17u) + share.x * (pair_at(first + 18u) - pair_at(first + 17u));
    return near_row + share.y * (next_row - near_row);
}

fn pair_at(number: u32) -> vec2f {
    let two = fresnel_069d.pairs[number >> 1u];
    return select(two.xy, two.zw, (number & 1u) == 1u);
}

// From the probe's middle to where a ray from `place` meets its box from inside. Of any length.
fn where_it_leaves(number: u32, place: vec3f, ray: vec3f) -> vec3f {
    let away = place - probes[number].at;
    let axes = mat3x3f(probes[number].x, probes[number].y, probes[number].z);
    let along = away * axes;
    let ray_along = ray * axes;
    // A ray along a face never meets it. No card promises what it makes of a division by 0.
    let steps = select(ray_along, vec3f(1e-20), abs(ray_along) < vec3f(1e-20));
    let outer = probes[number].outer;
    let ways = max((outer - along) / steps, (-outer - along) / steps);
    return away + ray * min(min(ways.x, ways.y), ways.z);
}

// A light is stored as its square root with a common divisor.
fn decoded(texel: vec4f) -> vec3f {
    let squared = texel * texel;
    return squared.rgb / squared.a;
}

fn diffuse_texel(number: u32, direction: vec3f) -> vec3f {
    return decoded(textureSampleLevel(t_probes_diffuse, linear_to_edge, direction, probes[number].cube, 0.0)) * 0.25;
}

fn texel_of_mip(number: u32, direction: vec3f, mip: f32) -> vec4f {
    let row_mip = probes[number].first_mip + mip;
    return textureSampleLevel(t_probes, linear_to_edge, direction, probes[number].cube, row_mip);
}

fn mirrored_between_mips(number: u32, direction: vec3f, mip: f32) -> vec3f {
    let sharper = decoded(texel_of_mip(number, direction, floor(mip)));
    let duller = decoded(texel_of_mip(number, direction, floor(mip) + 1.0));
    return lerp3(sharper, duller, fract(mip)) * 0.25;
}

// 0.11e's.
fn light_of_probe_v011(number: u32, p: Point, cosine: f32, reflected: vec3f) -> Lit {
    let rough = p.matter.rough;
    let middle = lerp3(unit(p.normal + reflected), reflected, power(1.0 - rough, 0.8));
    let mirror = unit(middle);
    let sent_from = lerp3(mirror, unit(p.normal + mirror), rough);
    let half_cosine = saturate(dot(p.view, unit(sent_from + p.view)));
    let fresnel = p.matter.fresnel + (1.0 - p.matter.fresnel) * pow5(1.0 - half_cosine);

    let mips = probes[number].mips + 1.0;
    let all_sides = min(cone_v011(number, p.normal, mips - 2.0) * probes[number].diffuse, vec3f(10.0));

    var strength = 1.0;
    if dot(middle, p.normal) >= 0.0 {
        strength = specular_v011(cosine, dot(p.normal, sent_from), half_cosine, fresnel, rough);
    }
    let mip = (1.0 - sqrt(2.0 / (rough + 2.0))) * 4.0 * power(saturate(cosine), 0.2) * mips;
    let sharper = decoded_v011(texel_of_mip(number, middle, floor(mip)));
    let duller = decoded_v011(texel_of_mip(number, middle, floor(mip) + 1.0));
    let seen = lerp3(sharper, duller, fract(mip));
    // The game dims it where the ray ends just before something on the screen.
    let mirrored = seen * strength * (1.0 - rough * rough * rough) * probes[number].mirrored;
    return Lit(all_sides * (1.0 - fresnel * (1.0 - rough)), min(mirrored, vec3f(4.0)));
}

fn decoded_v011(texel: vec4f) -> vec3f {
    return pow(max(texel.rgb / texel.a, vec3f(TINY)), vec3f(2.2));
}

// Its diffuse light is the mean of eight looks around the normal into a dull mip.
fn cone_v011(number: u32, normal: vec3f, mip: f32) -> vec3f {
    var cone = array<vec2f, 8>(
        vec2f(0.068099, -0.029749), vec2f(-0.333219, -0.031481),
        vec2f(0.484993, -0.106742), vec2f(0.140918, 0.672336),
        vec2f(0.005538, -0.785597), vec2f(-0.633421, 0.527250),
        vec2f(-0.744960, -0.458875), vec2f(0.870996, 0.392627),
    );
    var sum = vec3f(0.0);
    for (var look = 0; look < 8; look++) {
        let way = vec3f(1.0, cone[look].y, cone[look].x);
        let direction = vec3f(dot(way, normal), dot(way.zxy, normal), dot(way.yzx, normal));
        sum += decoded_v011(texel_of_mip(number, direction, mip));
    }
    return sum * 0.125;
}

fn specular_v011(to_eye: f32, to_light: f32, half_cosine: f32, fresnel: f32, rough: f32) -> f32 {
    if to_eye <= 0.0 || to_light <= 0.0 {
        return 0.0;
    }
    let sharpness = 255.0 * (1.0 - rough);
    let spread = pow(abs(2.0 / (sharpness + 2.0) - 0.00778), 0.96);
    let halfway = max(half_cosine, 0.00001);
    let seen = saturate(2.0 * min(to_light, to_eye) / halfway);
    return saturate(fresnel * seen / (3.141593 * spread * 4.0 * halfway * to_eye)) * fresnel;
}

// 0.11e's sky, where no probe is. It is black in every other map.
fn light_of_sky(p: Point) -> vec3f {
    let normal = p.normal;
    let turned = vec3f(
        normal.x * around.sky_cosine - normal.z * around.sky_sine,
        normal.y,
        normal.x * around.sky_sine + normal.z * around.sky_cosine,
    );
    let shares = turned * turned;
    let sides = shares.x * select(around.sky_minus_x, around.sky_x, turned.x < 0.0)
        + shares.y * select(around.sky_down, around.sky_up, turned.y < 0.0)
        + shares.z * select(around.sky_minus_z, around.sky_z, turned.z < 0.0);
    let up = power(saturate((p.place.y - around.sky_low) * around.sky_per_metre), around.sky_power);
    return (sides + saturate(dot(normal, around.to_sun)) * around.sky_sun) * up;
}

// First those that turn the light, one after another from white, and then once with all of it. What others add comes on
// top.
fn turned_by_ambient_lights(light: Lit, p: Point, here: Near) -> Lit {
    var tint = vec3f(1.0);
    var mirrored_too = 0.0;
    var added = vec3f(0.0);
    for (var entry = here.ambient_lights; entry < here.end; entry++) {
        let number = entries[entry];
        if !is_lit(around.ambient_lights_from, number) {
            continue;
        }
        let share = share_of_ambient_light(number, p);
        let colour = ambient_lights[number].colour;
        let does = ambient_lights[number].does;
        if does == DOES_ADDS {
            added += colour * share;
        } else {
            tint = lerp3(tint, colour, share);
            mirrored_too = lerp(mirrored_too, select(0.0, 1.0, does == DOES_TURNS_MIRRORED_TOO), share);
        }
    }
    return Lit(light.diffuse * tint + added, light.mirrored * lerp3(vec3f(1.0), tint, mirrored_too));
}

fn share_of_ambient_light(number: u32, p: Point) -> f32 {
    let away = p.place - ambient_lights[number].at;
    let outer = ambient_lights[number].outer;
    let reach = ambient_lights[number].reach;
    switch reach {
        case AMBIENT_BALL, AMBIENT_BALL_COSINE, AMBIENT_BALL_HALF, AMBIENT_BALL_TOWARDS: {
            let left = 1.0 - min(dot(away, away) / (outer.x * outer.x), 1.0);
            let share = power(left, ambient_lights[number].power);
            let cosine = dot(p.normal, unit(-away));
            if reach == AMBIENT_BALL_COSINE {
                return share * max(cosine, 0.0);
            }
            if reach == AMBIENT_BALL_HALF {
                return saturate(left * (1.0 - max(-cosine, 0.0)) * 0.5 + share * 0.5);
            }
            if reach == AMBIENT_BALL_TOWARDS {
                return share * towards(number, p.normal, away);
            }
            return share;
        }
        default: {}
    }
    let x = ambient_lights[number].x;
    let y = ambient_lights[number].y;
    let z = ambient_lights[number].z;
    let along = vec3f(dot(away, x), dot(away, y), dot(away, z));
    if any(abs(along) > outer) {
        return 0.0;
    }
    let inner = ambient_lights[number].inner;
    let per_metre = ambient_lights[number].per_metre;
    if reach == AMBIENT_BOX || reach == AMBIENT_BOX_BY_NORMAL {
        let share = share_in_box(abs(along), inner, per_metre);
        if reach == AMBIENT_BOX {
            return share;
        }
        let normal = normal_in_box(p.normal, x, y, z, outer);
        let facing = dot(saturate(-normal * vec3f(along - inner > vec3f(0.0))), vec3f(1.0))
            + dot(saturate(normal * vec3f(-along - inner > vec3f(0.0))), vec3f(1.0));
        return 1.0 - by_normal(1.0 - share, 1.0 - facing);
    }
    var far = abs(along);
    if reach == AMBIENT_CYLINDER_TOWARDS {
        far = vec3f(length(far.xz / outer.xz) * outer.x, far.y, 0.0);
    }
    var share = even(far.x, inner.x, per_metre.x) * even(far.y, inner.y, per_metre.y)
        * even(far.z, inner.z, per_metre.z);
    if ambient_lights[number].falls == FALLS_UPWARDS {
        share *= saturate(0.5 - 0.5 * along.y / outer.y);
    }
    return power(share, ambient_lights[number].power) * towards(number, p.normal, away);
}

// 0.69d's: 1 for a surface that faces the middle, and less the more it turns away.
fn towards(number: u32, normal: vec3f, away: vec3f) -> f32 {
    let cosine = -dot(normal, away) / max(length(away), 0.01);
    let cutoff = ambient_lights[number].towards_cutoff;
    let facing = saturate(saturate(cosine * 0.5 + 0.5) * (1.0 + cutoff) - cutoff);
    return power(facing, ambient_lights[number].towards_power);
}
