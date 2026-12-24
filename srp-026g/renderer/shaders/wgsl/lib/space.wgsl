// Spaces and encodings. A name says its space: _own of a model, _world, _view, _clip; _linear light, _encoded for a
// screen.

// The files keep a direction as bytes in the order z, y, x.
fn direction_from_bytes(bytes: vec4f) -> vec3f {
    return bytes.zyx * 2.0 - 1.0;
}

// A direction across a model's surface, as the world has it: by the inverse of the transposed matrix. A placement is
// a turn after a scale, so that is each of its axes divided by the square of its length. The length is not kept.
fn normal_from_own(world_from_own: mat3x4f, normal_own: vec3f) -> vec3f {
    let axes = transpose(world_from_own);
    let x = axes[0];
    let y = axes[1];
    let z = axes[2];
    return x * (normal_own.x / dot(x, x)) + y * (normal_own.y / dot(y, y)) + z * (normal_own.z / dot(z, z));
}

// A direction of any length on the octahedron, unfolded into -1 to 1. No direction gives that of z.
fn octahedral(direction: vec3f) -> vec2f {
    let sum = abs(direction.x) + abs(direction.y) + abs(direction.z);
    let unfolded = direction.xy / max(sum, TINY);
    if direction.z >= 0.0 {
        return unfolded;
    }
    return (1.0 - abs(unfolded.yx)) * select(vec2f(-1.0), vec2f(1.0), unfolded >= vec2f(0.0));
}

// gamma_correction.h. Without sRGB's straight part near black: below 0.00083 it is negative, and a target makes it 0.
fn encoded_from_linear(colour_linear: vec3f) -> vec3f {
    return pow(max(colour_linear, vec3f(TINY)), vec3f(1.0 / 2.4)) * 1.055 - 0.055;
}

// The other way round.
fn direction_from_octahedral(unfolded: vec2f) -> vec3f {
    let z = 1.0 - abs(unfolded.x) - abs(unfolded.y);
    let below = max(-z, 0.0);
    return unit(vec3f(unfolded - select(vec2f(-below), vec2f(below), unfolded >= vec2f(0.0)), z));
}

// How far ahead of the eye the world is that has this depth, in metres.
fn ahead_from_depth(depth: f32) -> f32 {
    return DEPTH_NEAR * DEPTH_WORLD / depth;
}

// One triangle over all of the picture.
fn whole_picture(corner: u32) -> vec4f {
    return vec4f(select(-1.0, 3.0, corner == 1u), select(-1.0, 3.0, corner == 2u), 0.0, 1.0);
}
