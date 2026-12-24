// The sky where nothing is drawn, and the fog over everything else.
//
// Shipped, by hand from: atmosphere.ps, atmosphere_clouds.vs, atmosphere_clouds.ps; of 0.11e atmosphere.ps,
// atmosphere_clouds_alpha_blend.ps, atmosphere_clouds_modulate.ps.

const TURN: f32 = 6.2831853;

@vertex
fn whole(@builtin(vertex_index) corner: u32) -> @builtin(position) vec4f {
    return whole_triangle(corner);
}

@fragment
fn sky(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let size = vec2f(textureDimensions(depth));
    let depth_here = own_depth(vec2u(at.xy));
    let ray = ray_of_pixel(at.xy, size);
    let eye_height = eye_place().y;
    if depth_here == 0.0 {
        let direction = normalize(ray);
        // The picture has no edge in the sky, so the next pixels' directions are those of the sky too.
        let to_the_right = normalize(ray_of_pixel(at.xy + vec2f(1.0, 0.0), size));
        let down = normalize(ray_of_pixel(at.xy + vec2f(0.0, 1.0), size));
        return vec4f(sky_light(direction, to_the_right, down, eye_height), 1.0);
    }
    let between = fog(ray * ahead_from_depth(depth_here), eye_height);
    return vec4f(between.added, 1.0 - between.left);
}

fn sky_light(direction: vec3f, to_the_right: vec3f, down: vec3f, eye_height: f32) -> vec3f {
    let clear = clear_sky(direction);
    if weather.look == LOOK_V011 {
        return behind(clear, weather.clouds, clouds_v011(direction));
    }
    let haze = haze_v026g(direction * weather.clouds_distance, eye_height);
    let uv = cloud_uv(weather.stratosphere, direction);
    let far = clouds_v026g(weather.stratosphere, t_stratosphere, uv, vec3f(0.0), direction, haze);
    let sky = behind(clear, weather.stratosphere, far);
    let low = cloud_uv(weather.clouds, direction);
    let normal = cloud_normal(low, direction, to_the_right, down);
    return behind(sky, weather.clouds, clouds_v026g(weather.clouds, t_clouds, low, normal, direction, haze));
}

// How far down from straight up, from 0 to half a turn.
fn angle_down(direction: vec3f) -> f32 {
    return atan2(length(direction.xz), direction.y);
}

// Air, haze and the sun's glow.
//
// The game has it on a dome that ends 10 degrees below the horizon. Below that its last colour goes on here.
fn clear_sky(direction: vec3f) -> vec3f {
    let place = min(angle_down(direction) / radians(100.0), 1.0) * (15.0 / 16.0) + 1.0 / 32.0;
    let haze = haze_light(place);
    let from_sun = -dot(direction, weather.to_sun);
    if weather.look == LOOK_V011 {
        let sharp = 1.990025 + 1.99 * from_sun;
        let around = 1.0 + from_sun * from_sun;
        let glow = clamp(around * 0.0050041387 / pow(abs(sharp), 1.5) * haze, vec3f(0.0), vec3f(10.0));
        return min(weather.sun * glow + around * 0.7500075 * air_light(place) + haze, vec3f(10000.0));
    }
    let cosine = max(from_sun, -0.9999);
    let around = 1.0 + cosine * cosine;
    let glow = around * 0.0050041387 / pow(1.990025 + 1.99 * cosine, weather.glow_power);
    let blue = around * 0.75 * pow(air_light(min(place, 0.87)), vec3f(1.4));
    return clamp((glow * weather.sun + blue + haze) * (1.0 - saturate(haze.r)), vec3f(0.0), vec3f(10.0));
}

fn behind(sky: vec3f, layer: LayerRow, clouds: vec4f) -> vec3f {
    switch layer.over {
        case OVER_MULTIPLIES: {
            return sky * clouds.rgb;
        }
        case OVER_COVERS: {
            return lerp3(sky, clouds.rgb, clouds.a);
        }
        default: {
            return sky;
        }
    }
}

// A direction in the frame that the layer turns.
fn on_layer(layer: LayerRow, direction: vec3f) -> vec3f {
    return vec3f(
        layer.turn_cosine * direction.x - layer.turn_sine * direction.z,
        direction.y,
        layer.turn_sine * direction.x + layer.turn_cosine * direction.z,
    );
}

// Around, in turns, and down, from 0 straight up to 1 straight down.
fn cloud_uv(layer: LayerRow, direction: vec3f) -> vec2f {
    let on = on_layer(layer, direction);
    return vec2f(atan2(on.z, on.x) / TURN + layer.drift * moment.time, angle_down(on) / (0.5 * TURN));
}

fn mean_of_three_mips(layer_texture: texture_2d<f32>, uv: vec2f) -> vec4f {
    let small = textureSampleLevel(layer_texture, linear_around, uv, 2.0);
    let middle = textureSampleLevel(layer_texture, linear_around, uv, 1.0);
    return (small + middle + textureSampleLevel(layer_texture, linear_around, uv, 0.0)) / 3.0;
}

// The picture is the upper 0.52 of the way down.
const PICTURE_DOWN: f32 = 0.96 * 2.0;

fn clouds_v026g(
    layer: LayerRow,
    layer_texture: texture_2d<f32>,
    uv: vec2f,
    normal: vec3f,
    direction: vec3f,
    haze: Haze,
) -> vec4f {
    if uv.y * 0.96 >= 0.5208333 {
        return vec4f(weather.clouds_below, 1.0);
    }
    let texel = mean_of_three_mips(layer_texture, vec2f(uv.x * layer.tile, uv.y * PICTURE_DOWN));
    var light = texel.rgb * layer.colour;
    if weather.clouds_lit == LIT_BY_SUN {
        let facing = dot(normal, weather.to_sun) * 0.5 + 0.5;
        let through = pow(saturate(dot(direction, weather.to_sun)) * (1.0 - texel.a), 4.0) * 6.0;
        light = (facing * light + through) * weather.sun + weather.skylight * saturate(normal.y * 0.3 + 0.7);
    }
    return vec4f(lerp3(light, haze.light * 2.0, haze.share), texel.a);
}

// Of the lower layer, in the map: its picture lies around the eye with its upper side out.
fn cloud_normal(uv: vec2f, direction: vec3f, to_the_right: vec3f, down: vec3f) -> vec3f {
    let layer = weather.clouds;
    let scale = vec2f(layer.tile, PICTURE_DOWN);
    // Around the whole turn there is a seam, which is no step.
    let across = cloud_uv(layer, to_the_right) - uv;
    let along = cloud_uv(layer, down) - uv;
    let texel = textureSampleGrad(
        t_cloud_normals,
        anisotropic_around,
        uv * scale,
        vec2f(across.x - round(across.x), across.y) * scale,
        vec2f(along.x - round(along.x), along.y) * scale,
    );
    if layer.normals == NORMALS_NONE {
        return vec3f(0.0);
    }
    let on = on_layer(layer, direction);
    let flat_length = max(length(on.xz), TINY);
    let around = on.xz / flat_length;
    let tangent = vec3f(-around.y, 0.0, around.x);
    let binormal = vec3f(on.y * around.x, -flat_length, on.y * around.y);
    let mapped = normal_from_map(texel);
    let turned = unit(tangent * mapped.x + binormal * mapped.y - on * mapped.z);
    return vec3f(
        layer.turn_cosine * turned.x + layer.turn_sine * turned.z,
        turned.y,
        layer.turn_cosine * turned.z - layer.turn_sine * turned.x,
    );
}

// They thin out towards the horizon, and there is nothing of them on it and below.
fn clouds_v011(direction: vec3f) -> vec4f {
    let layer = weather.clouds;
    let uv = cloud_uv(layer, direction);
    let texel = mean_of_three_mips(t_clouds, vec2f(uv.x * layer.tile, uv.y * 2.0));
    let thinner = min(pow(1.0 - saturate((1.0 - uv.y * 2.0) / layer.fade), layer.fade_power), 1.0);
    let alpha = texel.a * (1.0 - thinner);
    let light = texel.rgb * layer.colour;
    return vec4f((1.0 - alpha) * (1.0 - light) + light, alpha);
}
