// Which lights a place of the map has.

// The entries of a place, one kind after another: each begins where the one before ends.
struct Near {
    probes: u32,
    ambient_lights: u32,
    end: u32,
}

fn near(place: vec3f) -> Near {
    let at = floor((place - grid.least) * grid.cells_per_metre);
    var number = grid.outside;
    if all(at >= vec3f(0.0)) && all(at < vec3f(grid.count)) {
        let cell = vec3u(at);
        number = (cell.z * grid.count.y + cell.y) * grid.count.x + cell.x;
    }
    let cell = cells[number];
    let ambient_lights = cell.x + (cell.y & 0xFFu);
    return Near(cell.x, ambient_lights, ambient_lights + ((cell.y >> 8u) & 0xFFu));
}
