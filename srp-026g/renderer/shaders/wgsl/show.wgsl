// One of the targets as a picture, or a colour for what each pixel shows. Nothing is lit.

@vertex
fn whole(@builtin(vertex_index) corner: u32) -> @builtin(position) vec4f {
    return whole_triangle(corner);
}

@fragment
fn show(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let pixel = vec2u(at.xy);
    let word = own_surface(pixel);
    if SHOW != SHOW_LIGHT && seen_kind(word) == SEEN_SKY {
        return vec4f(LOUD_ENCODED, 1.0);
    }
    return vec4f(shown_encoded(pixel, word), 1.0);
}

fn shown_encoded(pixel: vec2u, word: u32) -> vec3f {
    switch SHOW {
        case SHOW_KIND: {
            return select(vec3f(0.35, 0.55, 0.75), vec3f(1.0, 0.55, 0.1), (word & SEEN_BACK) != 0u);
        }
        case SHOW_STILL, SHOW_MODEL, SHOW_LEVEL: {
            return unpack4x8unorm(colours[seen_still(word)]).rgb;
        }
        case SHOW_DEPTH: {
            // White at the eye, grey 10 m from it.
            return vec3f(10.0 / (10.0 + ahead_from_depth(own_depth(pixel))));
        }
        case SHOW_ALBEDO: {
            return own_albedo(pixel).rgb;
        }
        case SHOW_NORMAL: {
            return direction_from_octahedral(own_normal(pixel)) * 0.5 + 0.5;
        }
        case SHOW_ROUGHNESS: {
            return vec3f(1.0 - own_params_a(pixel).g);
        }
        case SHOW_FRESNEL: {
            return encoded_from_linear(vec3f(own_params_a(pixel).r));
        }
        case SHOW_SPECULAR: {
            return encoded_from_linear(vec3f(own_params_b(pixel).g));
        }
        case SHOW_LIGHT, SHOW_AMBIENT: {
            return encoded_from_linear(own_light(pixel).rgb);
        }
        case SHOW_TRANSLUCENCY: {
            return vec3f(own_params_b(pixel).r);
        }
        default: {
            return LOUD_ENCODED;
        }
    }
}
