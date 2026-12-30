// From a pixel back into the map.

// The place in the map that shows at `at`, in pixels from the upper left of a picture of `size`, with this depth.
fn place_from_depth(at: vec2f, size: vec2f, depth: f32) -> vec3f {
    return world_from_view(ray_of_pixel_view(at, size) * ahead_from_depth(depth));
}

// The way from the eye to what shows at `at`, as long as it is where that is 1 m ahead.
fn ray_of_pixel(at: vec2f, size: vec2f) -> vec3f {
    return turned_from_view(ray_of_pixel_view(at, size));
}

fn ray_of_pixel_view(at: vec2f, size: vec2f) -> vec3f {
    let clip = at / size * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
    // Its rows: x' = x scale + z shift, and z of the eye is w.
    let across = view.clip_from_view[0];
    let up = view.clip_from_view[1];
    return vec3f((clip.x - across.z) / across.x, (clip.y - up.z) / up.y, 1.0);
}

fn eye_place() -> vec3f {
    return world_from_view(vec3f(0.0));
}

// A view only turns and moves, so the way back is by the same rows.
fn world_from_view(place_view: vec3f) -> vec3f {
    let moved = view.view_from_world;
    return turned_from_view(place_view - vec3f(moved[0].w, moved[1].w, moved[2].w));
}

fn turned_from_view(way_view: vec3f) -> vec3f {
    let rows = view.view_from_world;
    return rows[0].xyz * way_view.x + rows[1].xyz * way_view.y + rows[2].xyz * way_view.z;
}
