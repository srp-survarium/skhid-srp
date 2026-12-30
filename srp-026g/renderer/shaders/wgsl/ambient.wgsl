// The light from all sides on everything solid, over what it sends out itself.

// In the place of all that the light holds: what comes to the surfaces from all sides, on none of them mirrored.
override ALONE: bool;

@vertex
fn whole(@builtin(vertex_index) corner: u32) -> @builtin(position) vec4f {
    return whole_triangle(corner);
}

@fragment
fn ambient_light(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let pixel = vec2u(at.xy);
    let depth_here = own_depth(pixel);
    let covers = select(0.0, 1.0, ALONE);
    if depth_here == 0.0 {
        return vec4f(vec3f(0.0), covers);
    }
    let place = place_from_depth(at.xy, vec2f(textureDimensions(depth)), depth_here);
    let params_a = own_params_a(pixel);
    let params_b = own_params_b(pixel);
    let matter = Matter(
        linear_from_encoded(own_albedo(pixel).rgb),
        params_a.r,
        params_a.g,
        params_b.r,
        params_b.g,
    );
    let normal = direction_from_octahedral(own_normal(pixel));
    let p = Point(place, normal, unit(eye_place() - place), matter, share_at(pixel));
    let light = ambient(p);
    if ALONE {
        return vec4f(light.diffuse, covers);
    }
    return vec4f(sent_to_the_eye(light, p), covers);
}

// The baked share comes in here, and nowhere else.
fn share_at(pixel: vec2u) -> Share {
    return NOTHING_AROUND;
}
