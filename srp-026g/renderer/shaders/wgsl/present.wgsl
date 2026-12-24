// The finished picture onto a screen. Both are encoded for one.
//
// Shipped, by hand from: aberration.ps, for the sharpening alone; gamma_correction.h.

@vertex
fn whole(@builtin(vertex_index) corner: u32) -> @builtin(position) vec4f {
    return whole_triangle(corner);
}

@fragment
fn present(@builtin(position) at: vec4f) -> @location(0) vec4f {
    return vec4f(with_gamma(sharpened(vec2i(at.xy))), 1.0);
}

// The encoding for a gamma of 1 and the player's, two powers one after another, are one power.
fn with_gamma(encoded: vec3f) -> vec3f {
    return pow((encoded + way.toe) / (1.0 + way.toe), vec3f(way.power)) * (1.0 + way.toe) - way.toe;
}

fn sharpened(pixel: vec2i) -> vec3f {
    let here = whole_picture(pixel).rgb;
    if way.sharpen == 1.0 {
        return here;
    }
    let around = mean_around(pixel);
    let square = around * around;
    return sqrt(max(way.sharpen * (here * here - square) + square, vec3f(0.0)));
}

// The game reads a picture of half the size between its pixels. What that gives depends on whether a pixel's place is even,
// so a thing that moves flickers. This is the mean of the four cases.
fn mean_around(pixel: vec2i) -> vec3f {
    var shares = array(1.0, 4.0, 6.0, 4.0, 1.0);
    let last = vec2i(textureDimensions(picture)) - 1;
    var sum = vec3f(0.0);
    for (var y = 0; y < 5; y++) {
        for (var x = 0; x < 5; x++) {
            let there = clamp(pixel + vec2i(x, y) - 2, vec2i(0), last);
            sum += whole_picture(there).rgb * shares[x] * shares[y];
        }
    }
    return sum / 256.0;
}
