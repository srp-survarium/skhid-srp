// From a pixel back into the map.

// The place in the map that shows at `at`, in pixels from the upper left of a picture of `size`, with this depth.
fn place_from_depth(at: vec2f, size: vec2f, depth: f32) -> vec3f {
    let clip = at / size * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
    // Its rows: x' = x scale + z shift, and z of the eye is w.
    let across = view.clip_from_view[0];
    let up = view.clip_from_view[1];
    let ray_view = vec3f((clip.x - across.z) / across.x, (clip.y - up.z) / up.y, 1.0);
    return world_from_view(ray_view * ahead_from_depth(depth));
}

// A view only turns and moves, so the way back is by the same rows.
fn world_from_view(place_view: vec3f) -> vec3f {
    let x = view.view_from_world[0];
    let y = view.view_from_world[1];
    let z = view.view_from_world[2];
    return x.xyz * (place_view.x - x.w) + y.xyz * (place_view.y - y.w) + z.xyz * (place_view.z - z.w);
}
