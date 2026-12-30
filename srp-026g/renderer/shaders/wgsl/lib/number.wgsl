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

// 0 stays 0 whatever the power is: a card has no answer that all of them share for 0 to the power of 0.
fn power(x: f32, exponent: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    return pow(x, exponent);
}

fn pow5(x: f32) -> f32 {
    let squared = x * x;
    return squared * squared * x;
}

// From 0 at 0 to 1 at 1, level at both.
fn smooth_step(x: f32) -> f32 {
    let t = saturate(x);
    return t * t * (3.0 - 2.0 * t);
}

// Of length 1, or 0 as it was.
fn unit(v: vec3f) -> vec3f {
    return v * inverseSqrt(max(dot(v, v), TINY));
}
