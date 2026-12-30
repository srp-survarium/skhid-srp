// Decals: boxes of the map that paint a material onto the surfaces in them.
//
// Shipped, by hand from: decal_base.ps.

struct DecalCrossing {
    @builtin(position) position_clip: vec4f,
    @location(0) @interpolate(flat) decal: u32,
}

// Its corners as bits: 1 right, 2 up, 4 ahead. Seen from outside, each side's run clockwise.
@vertex
fn side(@builtin(vertex_index) number: u32, @builtin(instance_index) decal: u32) -> DecalCrossing {
    var sides = array(
        vec4u(0u, 2u, 3u, 1u),
        vec4u(5u, 7u, 6u, 4u),
        vec4u(4u, 6u, 2u, 0u),
        vec4u(1u, 3u, 7u, 5u),
        vec4u(1u, 5u, 4u, 0u),
        vec4u(2u, 6u, 7u, 3u),
    );
    // Two triangles.
    var corners = array(0u, 1u, 2u, 0u, 2u, 3u);
    let corner = sides[number / 6u][corners[number % 6u]];
    let row = decals[decal];
    let right = row.right * row.width * select(-0.5, 0.5, (corner & 1u) != 0u);
    let up = row.up * row.height * select(-0.5, 0.5, (corner & 2u) != 0u);
    let ahead = ahead_of(row) * select(DECAL_BEGINS, row.depth, (corner & 4u) != 0u);
    let position_view = vec4f(vec4f(row.at + right + up + ahead, 1.0) * view.view_from_world, 1.0);
    return DecalCrossing(position_view * view.clip_from_view, decal);
}

// Into the surface.
fn ahead_of(row: DecalRow) -> vec3f {
    return cross(row.right, row.up);
}

@fragment
fn paint(in: DecalCrossing) -> Paint {
    let pixel = vec2u(in.position_clip.xy);
    if seen_kind(own_surface(pixel)) != SEEN_STILL_PLAIN {
        discard;
    }
    let row = decals[in.decal];
    let normal = own_normal(pixel);
    let in_box = place_in_box(row, place_of_step(vec2i(pixel), vec2i(0)));
    let facing = facing_of(row, normal);
    if !is_painted(row, in_box, facing) {
        discard;
    }
    // Where the next pixels' surface lies on the decal's picture, whatever else they show.
    let uv = place_on_picture(in_box);
    let to_the_right = place_on_picture(place_in_box(row, place_of_step(vec2i(pixel), vec2i(1, 0)))) - uv;
    let down = place_on_picture(place_in_box(row, place_of_step(vec2i(pixel), vec2i(0, 1)))) - uv;
    return paint_of(row, normal, facing, uv, to_the_right, down);
}

// The place in the map one step from `pixel`, on the surface that shows at `pixel`.
//
// The picture of a plane's depth is a plane too. So of the pixels on both sides the one that differs less lies on the
// surface, and the other may be past its edge. Where the depth changes by more than half in one pixel neither does: the
// surface is one pixel wide. It is then taken to face the eye, the least that a pixel can show of anything.
fn place_of_step(pixel: vec2i, step: vec2i) -> vec3f {
    let here = whole_depth(pixel);
    let to_next = whole_depth(pixel + step) - here;
    let from_last = here - whole_depth(pixel - step);
    let change = select(from_last, to_next, abs(to_next) <= abs(from_last));
    let there = here + select(0.0, change, abs(change) <= 0.5 * here);
    return place_from_depth(vec2f(pixel + step) + 0.5, vec2f(textureDimensions(depth)), there);
}

// x and y from -1 to 1 over the picture, y up, and z from 0 where the box begins to 1 where it ends.
fn place_in_box(row: DecalRow, place_world: vec3f) -> vec3f {
    let away = place_world - row.at;
    return vec3f(
        dot(away, row.right) / (0.5 * row.width),
        dot(away, row.up) / (0.5 * row.height),
        (dot(away, ahead_of(row)) - DECAL_BEGINS) / (row.depth - DECAL_BEGINS),
    );
}

// The cosine between the surface's normal and the way out of the box.
fn facing_of(row: DecalRow, surface: vec2f) -> f32 {
    return -dot(direction_from_octahedral(surface), ahead_of(row));
}

fn is_painted(row: DecalRow, in_box: vec3f, facing: f32) -> bool {
    return all(abs(in_box.xy) <= vec2f(1.0)) && in_box.z > 0.0 && in_box.z < 1.0 && facing > row.clip;
}

// In the farther half of the box the picture is pulled away from its middle.
fn place_on_picture(in_box: vec3f) -> vec2f {
    let from_middle = in_box.xy * vec2f(1.0, -1.0);
    let outwards = from_middle * inverseSqrt(max(dot(from_middle, from_middle), TINY));
    let far = saturate(in_box.z - 0.5);
    return from_middle * 0.5 + 0.5 + outwards * far * far * far;
}

// `surface` is the normal of what is under it, on the octahedron.
fn paint_of(row: DecalRow, surface: vec2f, facing: f32, uv: vec2f, to_the_right: vec2f, down: vec2f) -> Paint {
    let strength = saturate(facing - row.fade);
    let base = textureSampleGrad(t_base, linear_to_edge, uv, to_the_right, down) * vec4f(look.base, look.alpha);

    // The axes that the normal map's x, y and z lie along. The first two are as long as the sine between the third and
    // the picture's lower edge.
    let out = select(-ahead_of(row), direction_from_octahedral(surface), look.lies == LIES_ON_THE_SURFACE);
    let binormal = -cross(row.right, out);
    let axes = mat3x3f(cross(binormal, out), binormal, out);
    let mapped = normal_from_map(textureSampleGrad(t_normal, anisotropic_to_edge, uv, to_the_right, down));
    let normal_world = unit(axes * (mapped * look.normal_scale));
    let mask = textureSampleGrad(t_normal_mask, linear_to_edge, uv, to_the_right, down).a;
    let normal_alpha = select(base.a, mask, look.normal_by == NORMAL_BY_MASK);

    let fresnel = look.fresnel * textureSampleGrad(t_fresnel, linear_to_edge, uv, to_the_right, down).r;
    let roughness = look.roughness * textureSampleGrad(t_roughness, linear_to_edge, uv, to_the_right, down).r;
    let params_mask = textureSampleGrad(t_params_mask, linear_to_edge, uv, to_the_right, down).a;
    return Paint(
        vec4f(encoded_from_linear(base.rgb), strength * base.a * look.colour_alpha),
        vec4f(octahedral_beside(normal_world, surface), 0.0, strength * normal_alpha),
        vec4f(fresnel, 1.0 - roughness, 0.0, strength * base.a * look.params_alpha * params_mask),
    );
}
