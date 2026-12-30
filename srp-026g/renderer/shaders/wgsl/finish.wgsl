// The light of the whole picture into colours for a screen.
//
// Shipped, by hand from: complex_post_process_blend.ps; complex_post_process_blend_v011w_026g.ps for 0.11e's maps.

@vertex
fn whole(@builtin(vertex_index) corner: u32) -> @builtin(position) vec4f {
    return whole_triangle(corner);
}

@fragment
fn finish(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let place = at.xy / vec2f(textureDimensions(light));
    return vec4f(finished_encoded(own_light(vec2u(at.xy)).rgb, place), 1.0);
}

// `place` is from 0 to 1 across the picture and down.
fn finished_encoded(seen: vec3f, place: vec2f) -> vec3f {
    let from_middle = place - 0.5;
    let away = dot(from_middle, from_middle);
    let through_lens = 1.0 + away * last.lens * last.lens;
    let graded = graded_encoded(curved(seen / (through_lens * through_lens)));
    return (graded + last.toe) * pow(1.0 - away, last.vignette) - last.toe;
}

// Bloom comes in before this, and another curve of the player's choice in its place.
fn curved(seen: vec3f) -> vec3f {
    var colour: vec3f;
    if last.look == LOOK_V011 {
        let least = last.shoulder_strength * 0.01;
        let x = max(seen * last.scale - least, vec3f(0.0)) + least;
        colour = x * (last.linear_strength * x + last.linear_angle)
            / (x * (last.toe_strength * x + last.toe_numerator) + last.toe_denominator);
    } else {
        colour = 1.0 - exp2(-last.scale * pow(seen, vec3f(1.2)));
    }
    // What is dark turns blue.
    let bright = dot(colour, vec3f(0.3, 0.7, 0.2));
    return lerp3(bright * vec3f(0.8, 0.8, 1.4), colour, saturate(bright * last.blueshift + 0.21));
}

// 0.11e's curve gives colours for a screen already.
fn graded_encoded(colour: vec3f) -> vec3f {
    var encoded = colour;
    if last.look == LOOK_V026G {
        encoded = encoded_from_linear(colour);
    }
    // From the middle of the first texel to that of the last.
    let texel = encoded * ((CUBE_SIDE - 1.0) / CUBE_SIDE) + 0.5 / CUBE_SIDE;
    return textureSampleLevel(t_grading, linear_to_edge, texel, 0.0).rgb;
}
