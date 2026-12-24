// Arithmetic as the shipped programs do it, where WGSL's own differs or promises nothing (shaders.md, 4.3).

// The least number that a card does not flush to 0.
const TINY: f32 = 1.17549435e-38;

// HLSL's. mix() is a (1 - share) + b share, which is not exact where a = b.
fn lerp(a: f32, b: f32, share: f32) -> f32 {
    return a + share * (b - a);
}

fn lerp3(a: vec3f, b: vec3f, share: f32) -> vec3f {
    return a + share * (b - a);
}

// Of length 1, or 0 as it was.
fn unit(v: vec3f) -> vec3f {
    return v * inverseSqrt(max(dot(v, v), TINY));
}
