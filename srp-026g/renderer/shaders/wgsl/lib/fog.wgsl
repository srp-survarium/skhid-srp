// What the air between the eye and a place takes of the light on its way, and what it adds.
//
// Shipped, by hand from: fog_common.h; atmospheric_scattering_on_geometry_mul.ps and _add.ps of 0.11e.

struct Fog {
    // Of the light that was there.
    left: f32,
    added: vec3f,
}

// `from_eye` goes from the eye to the place, in the map. The eye is `eye_height` high there.
fn fog(from_eye: vec3f, eye_height: f32) -> Fog {
    if weather.look == LOOK_V011 {
        return fog_v011(from_eye);
    }
    let haze = haze_v026g(from_eye, eye_height);
    return Fog(1.0 - haze.share, haze.light * haze.share);
}

// Air and dust as one: a colour, and how much of it covers what is behind.
struct Haze {
    light: vec3f,
    share: f32,
}

fn haze_v026g(from_eye: vec3f, eye_height: f32) -> Haze {
    let away = length(from_eye);
    let direction = from_eye / away;
    let air_share = weather.air_density * pow(taken(away, weather.air_near, weather.air_far), 1.5);

    // How dense the dust is at the eye, and its mean from there to the place. A float has no e^89.
    let at_eye = exp(min((weather.dust_base - eye_height) / weather.dust_falloff, 0.0));
    var dust_share = saturate(taken(away, weather.dust_near, weather.dust_far) * weather.dust_density * at_eye);
    if abs(direction.y) > 0.00001 {
        let falls = from_eye.y / weather.dust_falloff;
        dust_share *= saturate((1.0 - exp(min(-falls, 60.0))) / (direction.y / weather.dust_falloff));
    }
    let to_the_sun = pow(max(dot(direction, weather.to_sun), 0.0), weather.sunlit_power);
    let dust_light = lerp3(weather.dust, weather.dust_sunlit, to_the_sun);

    let light = air_light(min(away / 1300.0, 0.8)) * air_share + dust_light * dust_share;
    let share = air_share + dust_share;
    return Haze(light / max(share, 0.00001), saturate(share));
}

// The share of light that does not come through.
fn taken(away: f32, near: f32, far: f32) -> f32 {
    return 1.0 - exp(-max(away - near, 0.001) / far);
}

fn fog_v011(from_eye: vec3f) -> Fog {
    let away = length(from_eye);
    let to_sun = dot(from_eye / away, weather.to_sun);
    let grown = saturate(away / weather.inscatter);

    let around = 1.0 + to_sun * to_sun;
    let sharp = 1.5625 - 1.5 * to_sun;
    let by_haze = 0.21875 / (sqrt(sharp * sharp * sharp) * 12.56) + 0.0397885;
    let phase = (around * 0.05159683 + grown * by_haze) / (grown + 1.0);
    let air = grown * air_light(atan(min(away, 350.0) * 0.002));
    let air_added = lerp3(air * 0.75, air * phase * 3.0, 1.0 - weather.to_sun.y);

    let haze = haze_light(saturate(atan(away * 0.00001)));
    let haze_added = saturate(haze * saturate(away / (weather.inscatter * 0.5)));
    // The whole of it grows over the first quarter of the way.
    let begun = saturate(away / (weather.inscatter * 0.25));
    return Fog(1.0 - 0.1 * grown, (air_added + haze_added) * begun);
}

// The tables' colours at a place of theirs from 0 to 1. Past their ends there is more of the ends.
fn air_light(place: f32) -> vec3f {
    let at = between_rows(place);
    return lerp3(air[at.row].air, air[at.row + 1u].air, at.share);
}

fn haze_light(place: f32) -> vec3f {
    let at = between_rows(place);
    return lerp3(air[at.row].haze, air[at.row + 1u].haze, at.share);
}

struct BetweenRows {
    row: u32,
    share: f32,
}

fn between_rows(place: f32) -> BetweenRows {
    let last = f32(arrayLength(&air) - 1u);
    let at = clamp(place * (last + 1.0) - 0.5, 0.0, last);
    let row = min(floor(at), last - 1.0);
    return BetweenRows(u32(row), at - row);
}
