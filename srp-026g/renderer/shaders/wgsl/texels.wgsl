// The texels of one mip of one slot, a pixel each, from a corner that the instance's number names.

struct Corner {
    @builtin(position) position_clip: vec4f,
    @location(0) @interpolate(flat) mip: u32,
    @location(1) @interpolate(flat) first: vec2u,
}

@vertex
fn corner(@builtin(vertex_index) vertex: u32, @builtin(instance_index) packed: u32) -> Corner {
    let first = vec2u(packed >> 4u & 0xffu, packed >> 12u & 0xffu) * TEXELS_SIDE;
    return Corner(whole_triangle(vertex), packed & 0xfu, first);
}

@fragment
fn texel(in: Corner) -> @location(0) vec4f {
    return texel_of_slot(vec2u(in.position_clip.xy) + in.first, in.mip);
}
