// Solid surfaces of still models: the thin pass, the materials pass, and the stripes over what is not drawn yet.
//
// The passes after the thin one draw where the depth is the same, so all of them compute a vertex's place alike.
//
// Shipped, by hand from: vertex_base.vs with static_mesh_vertex_input.h, z_only.ps, gbuffer_pass.ps and
// gbuffer_emissive_pass.ps.

struct Placed {
    position_world: vec4f,
    position_clip: vec4f,
}

fn placed(position_own: vec3f, still: u32) -> Placed {
    let position_world = vec4f(vec4f(position_own, 1.0) * stills[still], 1.0);
    let position_view = vec4f(position_world * view.view_from_world, 1.0);
    return Placed(position_world, position_view * view.clip_from_view);
}

// Where a place that stands still was in the last picture.
fn was_clip(position_world: vec4f) -> vec4f {
    return vec4f(position_world * view.was_view_from_world, 1.0) * view.was_clip_from_view;
}

// The first layer's texel, and its weight over the second one or over nothing.
struct First {
    texel: vec4f,
    weight: f32,
}

fn first_layer(uv: vec2f, vertex_alpha: f32) -> First {
    let texel = textureSample(t_base, anisotropic, uv);
    if LAYERS == LAYERS_ONE && (HOLES == HOLES_NONE || HOLES == HOLES_ALPHA) {
        return First(texel, 1.0);
    }
    let turned = row.mask_place;
    let place = vec2f(uv.x * turned.x - uv.y * turned.y, uv.x * turned.y + uv.y * turned.x) + turned.zw;
    let tiled = textureSample(t_mask, anisotropic, place).r;
    let mask = select(texel.a, tiled, row.mask == MASK_TILED);
    return First(texel, first_weight(vertex_alpha, mask));
}

// saturate(pow(|vertex|, (1 - mask)² falloff) strength), without a NaN on the way: at a vertex of 0 the shipped
// program has 0 whatever the power, and past 2^64 the strength no longer matters.
fn first_weight(vertex_alpha: f32, mask: f32) -> f32 {
    let vertex = abs(vertex_alpha);
    if vertex < TINY {
        return 0.0;
    }
    let power = (1.0 - mask) * (1.0 - mask) * row.weight_falloff * log2(vertex);
    return saturate(exp2(min(power, 64.0)) * row.weight_strength);
}

fn is_hole(first: First) -> bool {
    return above_the_cut(first) < 0.0;
}

fn above_the_cut(first: First) -> f32 {
    switch HOLES {
        case HOLES_ALPHA: {
            return first.texel.a - row.alpha_cut;
        }
        case HOLES_ALPHA_OF_BOTH: {
            return lerp(1.0, first.texel.a, first.weight) - row.alpha_cut;
        }
        case HOLES_WEIGHT: {
            return first.weight - 0.4;
        }
        case HOLES_WEIGHTED_ALPHA: {
            return first.weight * first.texel.a - row.alpha_cut;
        }
        default: {
            return 0.0;
        }
    }
}

// ------------------------------------------------------------------------------------------------ the thin pass

struct ThinCrossing {
    @invariant @builtin(position) position_clip: vec4f,
    // x, y and w, of this picture and the last one.
    @location(0) now_clip: vec3f,
    @location(1) was_clip: vec3f,
    @location(2) @interpolate(flat) still: u32,
}

struct ThinCrossingWithHoles {
    @invariant @builtin(position) position_clip: vec4f,
    @location(0) now_clip: vec3f,
    @location(1) was_clip: vec3f,
    @location(2) @interpolate(flat) still: u32,
    @location(3) uv: vec2f,
    @location(4) vertex_alpha: f32,
}

@vertex
fn thin_vertex(vertex: StillPlace) -> ThinCrossing {
    let place = placed(vertex.position, vertex.still);
    return ThinCrossing(
        place.position_clip,
        place.position_clip.xyw,
        was_clip(place.position_world).xyw,
        vertex.still,
    );
}

@vertex
fn thin_vertex_with_holes(vertex: StillVertex) -> ThinCrossingWithHoles {
    let place = placed(vertex.position, vertex.still);
    return ThinCrossingWithHoles(
        place.position_clip,
        place.position_clip.xyw,
        was_clip(place.position_world).xyw,
        vertex.still,
        vertex.uv,
        vertex.colour.a,
    );
}

@fragment
fn thin(in: ThinCrossing, @builtin(front_facing) front: bool) -> ThinTargets {
    return thin_targets(in.now_clip, in.was_clip, in.still, front);
}

@fragment
fn thin_with_holes(in: ThinCrossingWithHoles, @builtin(front_facing) front: bool) -> ThinTargets {
    if is_hole(first_layer(in.uv, in.vertex_alpha)) {
        discard;
    }
    return thin_targets(in.now_clip, in.was_clip, in.still, front);
}

fn thin_targets(now_clip: vec3f, was_clip: vec3f, still: u32, front: bool) -> ThinTargets {
    return ThinTargets(still_plain(still, front), motion(now_clip, was_clip), was_clip.z);
}

// From here to where it was, in parts of the picture with y down. 0 where it was not ahead of the eye, which the
// depth beside it says.
fn motion(now_clip: vec3f, was_clip: vec3f) -> vec2f {
    if was_clip.z <= 0.0 {
        return vec2f(0.0);
    }
    return (was_clip.xy / was_clip.z - now_clip.xy / now_clip.z) * vec2f(0.5, -0.5);
}

// -------------------------------------------------------------------------------------------- the materials pass

struct MaterialsCrossing {
    @invariant @builtin(position) position_clip: vec4f,
    @location(0) uv: vec2f,
    @location(1) vertex_alpha: f32,
    // The axes that a normal map's x, y and z lie along. Of no certain length.
    @location(2) tangent_world: vec3f,
    @location(3) binormal_world: vec3f,
    @location(4) normal_world: vec3f,
    @location(5) @interpolate(flat) still: u32,
}

@vertex
fn materials_vertex(vertex: StillVertex) -> MaterialsCrossing {
    return materials_crossing(vertex);
}

fn materials_crossing(vertex: StillVertex) -> MaterialsCrossing {
    let world_from_own = stills[vertex.still];
    return MaterialsCrossing(
        placed(vertex.position, vertex.still).position_clip,
        vertex.uv,
        vertex.colour.a,
        normal_from_own(world_from_own, direction_from_bytes(vertex.tangent)),
        normal_from_own(world_from_own, direction_from_bytes(vertex.binormal)),
        normal_from_own(world_from_own, direction_from_bytes(vertex.normal)),
        vertex.still,
    );
}

// A surface at one pixel, before it is encoded.
struct Look {
    first: First,
    colour_linear: vec3f,
    // Of no certain length.
    normal_world: vec3f,
    fresnel: f32,
    smoothness: f32,
    translucency: f32,
    specular: f32,
    emission_linear: vec3f,
}

fn look_at(in: MaterialsCrossing, front: bool) -> Look {
    let first = first_layer(in.uv, in.vertex_alpha);
    let uv_second = in.uv * row.second_tile;

    var colour_linear = row.base * first.texel.rgb;
    if LAYERS == LAYERS_TWO {
        colour_linear = lerp3(textureSample(t_second_base, anisotropic, uv_second).rgb, colour_linear, first.weight);
    }

    let roughness = row.roughness.x + row.roughness.y * textureSample(t_roughness, anisotropic, in.uv).g;
    let fresnel = row.fresnel.x + row.fresnel.y * textureSample(t_fresnel, anisotropic, in.uv).g;
    let specular = (row.specular.x + row.specular.y * textureSample(t_specular, linear, in.uv).r) * row.specular_scale;
    let translucency = textureSample(t_translucency, linear, in.uv).r;
    let smoothness = 1.0 - roughness;

    // Seen from behind, only the normal turns round: the texture still lies the same way.
    let axes = mat3x3f(in.tangent_world, in.binormal_world, in.normal_world * select(-1.0, 1.0, front));
    let detail = normal_xy(textureSample(t_detail_normal, anisotropic, in.uv * row.detail_tile)) * row.detail_scale;
    let details = smoothness * smoothness * vec3f(detail, 0.0);
    var normal_world = unit(axes * (normal_from_map(textureSample(t_normal, anisotropic, in.uv)) + details));
    if LAYERS == LAYERS_TWO {
        let second = unit(axes * normal_from_map(textureSample(t_second_normal, anisotropic, uv_second)));
        normal_world += (1.0 - first.weight) * row.second_normal * (second - normal_world);
    }

    let emission_linear = row.emission * textureSample(t_emission, linear, in.uv).rgb * flicker() * in.vertex_alpha;
    return Look(
        first,
        colour_linear,
        normal_world,
        fresnel,
        smoothness,
        translucency,
        specular,
        emission_linear,
    );
}

// The texture has x in alpha, and y in green pointing down.
fn normal_xy(texel: vec4f) -> vec2f {
    let xy = texel.ag * 2.0 - 1.0;
    return vec2f(xy.x, -xy.y);
}

fn normal_from_map(texel: vec4f) -> vec3f {
    let xy = normal_xy(texel);
    return normalize(vec3f(xy, sqrt(max(1.0 - dot(xy, xy), 0.0))));
}

fn flicker() -> f32 {
    return (sin(row.flicker_hertz * moment.time * 2.0 * 3.14159265) * 0.5 + 1.0) * row.flicker_intensity;
}

@fragment
fn materials(in: MaterialsCrossing, @builtin(front_facing) front: bool) -> MaterialsTargets {
    return materials_targets(look_at(in, front), in.still, front);
}

@fragment
fn materials_with_holes(in: MaterialsCrossing, @builtin(front_facing) front: bool) -> MaterialsTargets {
    let look = look_at(in, front);
    if is_hole(look.first) {
        discard;
    }
    return materials_targets(look, in.still, front);
}

fn materials_targets(look: Look, still: u32, front: bool) -> MaterialsTargets {
    return MaterialsTargets(
        vec4f(look.emission_linear, 0.0),
        vec4f(encoded_from_linear(look.colour_linear), 1.0),
        octahedral(look.normal_world),
        vec2f(look.fresnel, look.smoothness),
        vec2f(look.translucency, look.specular),
        still_plain(still, front),
    );
}

// ------------------------------------------------------------------------------------------- what is not drawn yet

@fragment
fn lacking(@builtin(position) at: vec4f) -> @location(0) vec4f {
    if (u32(at.x) + u32(at.y)) % 16u > 1u {
        discard;
    }
    return vec4f(LOUD_ENCODED, 1.0);
}
