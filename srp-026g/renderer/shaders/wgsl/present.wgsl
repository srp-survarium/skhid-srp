// The finished picture into the window. Both are encoded for a screen.

@vertex
fn whole(@builtin(vertex_index) corner: u32) -> @builtin(position) vec4f {
    return whole_picture(corner);
}

@fragment
fn present(@builtin(position) at: vec4f) -> @location(0) vec4f {
    return own_picture(vec2u(at.xy));
}
