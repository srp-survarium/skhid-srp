// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Layers, Look, Material, Surface, TintBy};
use crate::build::{B, ConfigValue, F, I, bytes, path, t, table, with};
use crate::{Fault, ParseError};

fn valued(entries: &[(&'static str, ConfigValue)]) -> Vec<(&'static str, ConfigValue)> {
    (entries.iter())
        .map(|(key, value)| {
            (
                *key,
                table(&[("value", value.clone()), ("is_model_parameter", B(false))]),
            )
        })
        .collect()
}

/// A material of `stage` with `effect`, and these values.
fn material(
    stage: &'static str,
    state: &[(&'static str, ConfigValue)],
    effect: &'static str,
    values: &[(&'static str, ConfigValue)],
) -> ConfigValue {
    let mut effect = vec![("effect_id", t(effect))];
    effect.extend(valued(values));
    let mut state = valued(state);
    state.push(("effect", table(&effect)));
    table(&[("material", table(&[(stage, table(&state))]))])
}

/// Everything off, and only what the game reads even then.
fn plain() -> ConfigValue {
    const OFF: &[&str] = &[
        "alpha_test_consider_vertex_blend",
        "apply_sequence_to_normals_only",
        "two_sided",
        "use_alpha_test",
        "use_alphablended_normal",
        "use_constant_mask_color",
        "use_detail_nmap",
        "use_displacement",
        "use_emissive",
        "use_fuzziness",
        "use_masked_diffuse_color",
        "use_nmap",
        "use_normal_waves",
        "use_olta",
        "use_parallax",
        "use_sequence",
        "use_subsurface_scattering",
        "use_tdiffuse",
        "use_tditail_diffuse",
        "use_tfresnel",
        "use_troughness",
        "use_tspecular_intensity",
        "use_ttranslucency",
        "use_uv_scrolling",
    ];
    let white = ConfigValue::Float4([1.0; 4]);
    let mut values: Vec<_> = OFF.iter().map(|key| (*key, B(false))).collect();
    values.extend([
        ("constant_diffuse", white.clone()),
        ("constant_fresnel", F(0.04)),
        ("constant_roughness", F(0.5)),
        ("constant_specular_color", white),
        (
            "constant_specular_color_multiplier",
            ConfigValue::Float3([1.0; 3]),
        ),
        ("vertex_blend_technique", I(0)),
        ("wind_motion", I(0)),
    ]);
    let state = [
        "is_cast_shadow",
        "with_particles",
        "with_skeletal_meshes",
        "with_static_vertex_color_meshes",
        "with_vegetation",
    ]
    .map(|key| (key, B(false)));
    material("g_stage", &state, "g_stage_default", &values)
}

fn changed(changes: &[(&str, ConfigValue)]) -> Vec<u8> {
    let set = |material: ConfigValue, (key, value): &(&str, ConfigValue)| {
        let value = table(&[("value", value.clone())]);
        with(
            &material,
            &["material", "g_stage", "effect", key],
            Some(value),
        )
    };
    bytes(&changes.iter().fold(plain(), set))
}

fn surface(file: &[u8]) -> Result<Surface<'_>, ParseError> {
    let solid = Material::parse(&path(), file)?.solid.expect("a stage");
    match solid.look {
        Look::Surface(surface) => Ok(*surface),
        Look::Terrain(_) => panic!("no terrain"),
    }
}

#[test]
fn a_switch_that_is_off_hides_what_is_wrong_behind_it() {
    // A name that no path can have.
    let broken = ("texture_normal", t("a//b"));
    let off = changed(std::slice::from_ref(&broken));
    assert_eq!(surface(&off).expect("the switch is off").normal, None);
    let error = surface(&changed(&[broken, ("use_nmap", B(true))]))
        .map(|_| ())
        .expect_err("on");
    assert_eq!(error.at, "material.g_stage.effect.texture_normal.value");
    // A name that is empty is the game's own texture.
    let empty = changed(&[("texture_normal", t("")), ("use_nmap", B(true))]);
    let normal = surface(&empty)
        .expect("a surface")
        .normal
        .expect("a texture");
    assert_eq!(normal.as_str(), "editor/default");
}

#[test]
fn what_a_layer_needs_is_asked_for_only_where_there_is_one() {
    let two = [
        ("vertex_blend_technique", I(1)),
        ("texture_vertex_blended_diffuse", t("moss")),
        ("use_vertex_blended_normal", B(false)),
        ("use_tiled_vertex_blended_mask", B(false)),
        ("constant_vertex_blended_falloff", F(1.0)),
        ("constant_vertex_blended_strength", F(-3.4e7)),
        ("use_alpha_test", B(true)),
        ("alpha_test_consider_vertex_blend", B(true)),
    ];
    let error = surface(&changed(&two))
        .map(|_| ())
        .expect_err("the second layer has no tile");
    assert_eq!(error.fault, Fault::Missing);
    assert!(
        error.at.ends_with("constant_vertex_blended_textures_tile"),
        "{error}"
    );

    let mut tiled = two.to_vec();
    tiled.push(("constant_vertex_blended_textures_tile", I(4)));
    let file = changed(&tiled);
    let of_two = surface(&file).expect("a surface");
    let Layers::Two(second) = &of_two.layers else {
        panic!("{:?}", of_two.layers);
    };
    assert_eq!((second.tile, second.weight.strength), (4.0, -3.4e7));
    let below = of_two.cut.below.expect("the test is on");
    assert_eq!((below.alpha, below.of_both_layers), (0.25, true));

    // Torn: the same switch does not make the second layer count, and no tile is asked for.
    tiled.pop();
    tiled.push(("vertex_blend_technique", I(2)));
    let file = changed(&tiled);
    let torn = surface(&file).expect("a surface");
    assert!(matches!(torn.layers, Layers::Torn(_)), "{:?}", torn.layers);
    assert!(!torn.cut.below.expect("the test is on").of_both_layers);
}

#[test]
fn a_tint_is_by_colour_or_by_hue() {
    let hued = [
        ("use_masked_diffuse_color", B(true)),
        ("use_diffuse_color_mask_texture", t("mask")),
        ("constant_diffuse_masked_hue", F(0.25)),
    ];
    let by = |file: &[u8]| surface(file).map(|surface| surface.tint.map(|tint| tint.by));
    assert_eq!(by(&changed(&hued)), Ok(Some(TintBy::Hue(0.25))));
    let mut coloured = hued.to_vec();
    coloured.push(("use_constant_mask_color", B(true)));
    assert!(
        by(&changed(&coloured))
            .is_err_and(|error| error.at.ends_with("constant_diffuse_color_mask_color"))
    );
}

#[test]
fn an_effect_or_a_number_that_nobody_has_seen_is_an_error() {
    let fault = |file: &[u8]| {
        Material::parse(&path(), file)
            .map(|_| ())
            .map_err(|error| error.fault)
    };
    let unknown = material("decals", &[], "decals_new", &[]);
    let (what, name) = ("decal effect", "decals_new".to_owned());
    assert_eq!(
        fault(&bytes(&unknown)),
        Err(Fault::UnknownName { what, name })
    );
    let (what, number) = ("way to blend", 3);
    let blend = changed(&[("vertex_blend_technique", I(3))]);
    assert_eq!(fault(&blend), Err(Fault::UnknownNumber { what, number }));
    assert_eq!(
        fault(&bytes(&table(&[("material", table(&[]))]))),
        Err(Fault::Missing)
    );
}
