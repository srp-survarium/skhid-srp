// SPDX-License-Identifier: GPL-3.0-or-later
//! The programs that the game shipped: which one a surface is drawn with, and with what numbers. Both as the effect's
//! compile function has them (0x1DDD50), and written down apart from the renderer's own `SurfaceRow`.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use game_files::material::{Amount, Layers, Surface, TintBy, Wind};
use game_files::space::Authored;
use programs::{Constants, PixelProgram, Program, Shipped, VertexProgram, in_game_file};

/// The engine's list of macros (0x3C9B40): a file's name has the value of each, or `_` where its family has none.
const MACROS: &str = "PARTICLE_QUALITY SHADING_QUALITY POST_PROCESS_QUALITY LIGHTING_QUALITY SHADOWMAP_QUALITY \
    TDIFFUSE TNORMAL TDETAIL_NORMAL ALPHA_TEST VERTEX_ALPHA_TEST PARALLAX TRANSLUCENCY \
    TSPECULAR_COLOR TFRESNEL TROUGHNESS EMISSIVE TDETAIL USE_SUBUV TTRANSPARENCY REFLECTION \
    USE_GRASS_FRESNEL_EFFECT LIGHT_TYPE VERTEX_INPUT_TYPE USE_BOKEH_DOF USE_BOKEH_IMAGE VARIATION_MASK \
    SHADOWED_LIGHT TALPHABLENDED_DIFFUSE TALPHABLENDED_NORMAL NUM_USED_TERRAIN_LAYERS USED_TERRAIN_HEIGHT_MASK \
    LOD_INDEX USE_SPECULAR_LIGHTING USE_INSTANCING VERTEX_BLENDED_TECHNIQUE VERTEX_BLENDED_TILED_MASK \
    ALPHA_TEST_CONSIDER_VERTEX_BLEND VERTEX_BLENDED_NORMAL VERTEX_BLENDED_SPECULAR USE_INDIRECT_SPECULAR \
    USE_IMAGE_GRAIN ENV_PROBE_GEOMETRY_TYPE USE_DIFFUSE_MASKED_COLOR USE_DIFFUSE_MASKED_COLOR_BY_HUE \
    USE_UV_SCROLLING USE_NORMAL_WAVES USE_FUZZINESS TERRAIN_BLEND_MODE USE_SOFT_EDGES USE_THICKNESS_MAP \
    USE_SUBSURFACE_SCATTERING_MASK_MAP USE_DISPLACEMENT USE_OLTA WIND_MOTION DECAL_MATERIAL DECAL_TYPE \
    POST_PROCESS_BLUR_KERNEL TANISOTROPIC_DIRECTION ANISOTROPIC_MATERIAL USE_AO_TEXTURE \
    USE_ORGANIC_SCATTERING_AMOUNT_MASK USE_ORGANIC_SCATTERING_DEPTH_TEXTURE \
    USE_ORGANIC_BACK_ILLUMINATION_TEXTURE USE_ORGANIC_SUBDERMAL_TEXTURE SEQUENCE REFLECTION_MASK \
    LOCAL_REFLECTIONS";

/// The folder with the game's shader files, one flat list of `shaders__sm_4_0__<family>__<key>`.
pub struct Library {
    folder: PathBuf,
    /// Which macros a family has, by the slots of [`MACROS`].
    has: HashMap<&'static str, Vec<bool>>,
}

pub const MATERIALS: &str = "gbuffer_pass.ps";
pub const EMISSION: &str = "gbuffer_emissive_pass.ps";
pub const DEPTH: &str = "z_only.ps";
pub const VERTICES: &str = "vertex_base.vs";
pub const DECALS: &str = "decal_base.ps";

/// The two kinds of still vertices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Vertices {
    Plain = 1,
    Coloured = 2,
}

const PREFIX: &str = "shaders__sm_4_0__";

impl Library {
    pub fn open(folder: &Path, families: &[&'static str]) -> Result<Self> {
        let slots = MACROS.split_ascii_whitespace().count();
        let mut has = HashMap::new();
        for file in fs::read_dir(folder).with_context(|| folder.display().to_string())? {
            let name = file?.file_name().to_string_lossy().into_owned();
            let Some(name) = name.strip_prefix(PREFIX) else {
                continue;
            };
            for family in families {
                let key = name
                    .strip_prefix(family)
                    .and_then(|name| name.strip_prefix("__"));
                // Some kinds of vertices have two digits.
                if let Some(key) = key.filter(|key| key.len() == slots) {
                    has.insert(*family, key.chars().map(|c| c != '_').collect());
                }
            }
        }
        for family in families {
            ensure!(
                has.contains_key(family),
                "no file of {family} in {}",
                folder.display()
            );
        }
        Ok(Self {
            folder: folder.to_owned(),
            has,
        })
    }

    /// The key of the file with these macros.
    pub fn key(&self, family: &str, value: impl Fn(&str) -> Option<u32>) -> Result<String> {
        let mut key = String::new();
        for (name, has) in MACROS.split_ascii_whitespace().zip(&self.has[family]) {
            if *has {
                let value =
                    value(name).with_context(|| format!("{family} has the macro {name}"))?;
                key += &value.to_string();
            } else {
                key.push('_');
            }
        }
        Ok(key)
    }

    /// The keys of all files of a family.
    pub fn keys(&self, family: &str) -> Result<Vec<String>> {
        let mut keys = Vec::new();
        for file in fs::read_dir(&self.folder)? {
            let name = file?.file_name().to_string_lossy().into_owned();
            let key = name.strip_prefix(&format!("{PREFIX}{family}__"));
            keys.extend(key.map(str::to_owned));
        }
        keys.sort();
        Ok(keys)
    }

    /// The key of the pixel program that draws a surface, where the game has one.
    ///
    /// Two switches do nothing in a pixel program, and not every value of them was compiled: the wind, and what of two
    /// layers an alpha test looks at when there is no alpha test.
    pub fn pixel_key(
        &self,
        family: &str,
        surface: &Surface<'_>,
        vertices: Vertices,
    ) -> Result<Option<String>> {
        for still in [false, true] {
            for both in [false, true] {
                let key = self.key(family, |name| match name {
                    "WIND_MOTION" if still => Some(0),
                    "ALPHA_TEST_CONSIDER_VERTEX_BLEND" if both && surface.cut.below.is_none() => {
                        Some(1)
                    }
                    _ => switches(surface, vertices, name),
                })?;
                if self.path(family, &key).is_file() {
                    return Ok(Some(key));
                }
            }
        }
        Ok(None)
    }

    pub fn pixel(&self, family: &str, key: &str) -> Result<PixelProgram> {
        match self.read(family, key)? {
            Shipped::Pixel(program) => Ok(program),
            Shipped::Vertex(_) => bail!("{family} is of vertices"),
        }
    }

    pub fn vertex(&self, family: &str, key: &str) -> Result<VertexProgram> {
        match self.read(family, key)? {
            Shipped::Vertex(program) => Ok(program),
            Shipped::Pixel(_) => bail!("{family} is of pixels"),
        }
    }

    fn read(&self, family: &str, key: &str) -> Result<Shipped> {
        let path = self.path(family, key);
        let name = || path.display().to_string();
        let file = fs::read(&path).with_context(name)?;
        Shipped::read(in_game_file(&file)?).with_context(name)
    }

    fn path(&self, family: &str, key: &str) -> PathBuf {
        self.folder.join(format!("{PREFIX}{family}__{key}"))
    }
}

/// The macros that a surface asks for (shaders.md, 1.2), at the best shading quality.
pub fn switches(surface: &Surface<'_>, vertices: Vertices, name: &str) -> Option<u32> {
    let mapped = |yes: bool| Some(u32::from(yes));
    let (technique, weight, second_normal) = match &surface.layers {
        Layers::One => (0, None, false),
        Layers::Two(second) => (1, Some(&second.weight), second.normal.is_some()),
        Layers::Torn(weight) => (2, Some(weight), false),
    };
    match name {
        "SHADING_QUALITY" => Some(3),
        "TDIFFUSE" => mapped(surface.base.texture.is_some()),
        "TNORMAL" => mapped(surface.normal.is_some()),
        "TDETAIL_NORMAL" => mapped(surface.detail_normal.is_some()),
        "ALPHA_TEST" => mapped(surface.cut.below.is_some()),
        "PARALLAX" => mapped(surface.relief.is_some()),
        "TRANSLUCENCY" => mapped(surface.translucency.is_some()),
        "TSPECULAR_COLOR" => mapped(surface.specular_map.is_some()),
        "TFRESNEL" => mapped(matches!(surface.fresnel, Amount::Mapped(_))),
        "TROUGHNESS" => mapped(matches!(surface.roughness, Amount::Mapped(_))),
        "EMISSIVE" => Some(match &surface.emission {
            None => 0,
            Some(emission) if emission.paint.texture.is_some() => 2,
            Some(_) => 1,
        }),
        "TDETAIL" => mapped(surface.detail_colour.is_some()),
        "VERTEX_INPUT_TYPE" => Some(vertices as u32),
        "TALPHABLENDED_NORMAL" => mapped(surface.blended_over.is_some()),
        "VERTEX_BLENDED_TECHNIQUE" => Some(technique),
        "VERTEX_BLENDED_TILED_MASK" => mapped(weight.is_some_and(|weight| weight.mask.is_some())),
        "ALPHA_TEST_CONSIDER_VERTEX_BLEND" => {
            mapped(surface.cut.below.is_some_and(|below| below.of_both_layers))
        }
        "VERTEX_BLENDED_NORMAL" => mapped(second_normal),
        "USE_DIFFUSE_MASKED_COLOR" => mapped(surface.tint.is_some()),
        "USE_DIFFUSE_MASKED_COLOR_BY_HUE" => {
            mapped((surface.tint.as_ref()).is_some_and(|tint| matches!(tint.by, TintBy::Hue(_))))
        }
        "USE_UV_SCROLLING" => mapped(surface.drift.is_some()),
        "USE_NORMAL_WAVES" => mapped(surface.waves.is_some()),
        "USE_FUZZINESS" => mapped(surface.rim.is_some()),
        "USE_DISPLACEMENT" => mapped(surface.displacement.is_some()),
        "USE_OLTA" => mapped(surface.cut.pattern.is_some()),
        "WIND_MOTION" => Some(match surface.wind {
            Wind::Still => 0,
            Wind::BendsOrSways(_) => 1,
            Wind::Sways(_) => 2,
            Wind::Third(_) => 3,
        }),
        "SEQUENCE" => mapped(surface.sequence.is_some()),
        "USE_SUBUV" | "LOD_INDEX" | "USE_INSTANCING" => Some(0),
        _ => None,
    }
}

/// The value of a macro in `key`. One that comes after the kind of vertices is not found in every key.
pub fn value_in(key: &str, name: &str) -> Option<u32> {
    let slot = MACROS.split_ascii_whitespace().position(|of| of == name)?;
    key.chars().nth(slot)?.to_digit(10)
}

/// Sets a constant where the program has it, filled up with zeros.
pub fn set(
    constants: &mut Constants<'_>,
    program: &Program,
    name: &str,
    values: &[f32],
) -> Result<()> {
    let mut all = program.blocks.iter().flat_map(|block| &block.constants);
    let Some(constant) = all.find(|constant| constant.name == name) else {
        return Ok(());
    };
    let mut values = values.to_vec();
    if values.len() > constant.words {
        bail!("{name} has only {} words", constant.words);
    }
    values.resize(constant.words, 0.0);
    constants.set(name, &values)?;
    Ok(())
}

pub fn light(Authored([red, green, blue, _]): Authored) -> [f32; 3] {
    [red, green, blue].map(|x| x.powf(2.2))
}

/// `from` and `to - from`.
fn range<T: Copy>(amount: &Amount<'_, T>, number: impl Fn(T) -> f32) -> [f32; 2] {
    match amount {
        Amount::Same(same) => [number(*same), 0.0],
        Amount::Mapped(mapped) => [number(mapped.from), number(mapped.to) - number(mapped.from)],
    }
}

/// The constants of a surface, for any of its pixel programs.
pub fn constants<'p>(
    program: &'p Program,
    surface: &Surface<'_>,
    time: f32,
) -> Result<Constants<'p>> {
    let mut constants = Constants::of(program);
    let [red, green, blue] = light(surface.base.colour);
    let [fresnel, to_fresnel] = range(&surface.fresnel, |x| x.0);
    let [roughness, to_roughness] = range(&surface.roughness, |x| x.0);
    let mut put = |name: &str, values: &[f32]| set(&mut constants, program, name, values);
    put("solid_color_specular", &[red, green, blue, 0.0])?;
    put(
        "specular_fresnel_roughness_parameters",
        &[fresnel, to_fresnel, roughness, to_roughness],
    )?;
    let (colour, multiplier) = &surface.specular;
    let colour = light(*colour);
    put(
        "specular_color_parameter",
        &std::array::from_fn::<f32, 3, _>(|i| colour[i] * multiplier[i]),
    )?;
    if let Some(map) = &surface.specular_map {
        put("specular_intensity_ranges", &[map.from, map.to - map.from])?;
    }
    if let Some(detail) = &surface.detail_normal {
        put(
            "detail_normal_parameters",
            &[detail.scale, detail.scale, detail.tile, detail.tile],
        )?;
    }
    if let Some(below) = surface.cut.below {
        put("alpha_ref_parameter", &[below.alpha])?;
    }
    let (weight, tile) = match &surface.layers {
        Layers::One => (None, 1.0),
        Layers::Two(second) => (Some(&second.weight), second.tile),
        Layers::Torn(weight) => (Some(weight), 1.0),
    };
    if let Some(weight) = weight {
        put(
            "vertex_blend_parameters",
            &[weight.falloff, weight.strength, tile],
        )?;
        if let Some(mask) = &weight.mask {
            // By 1/180 and then by pi, each step in 32 bits (0x1DF849). fsin and fcos round once (0x38FF0).
            let angle = f64::from(mask.turn.0 * (1.0 / 180.0) * std::f32::consts::PI);
            put(
                "vertex_blend_tiled_mask_parameters",
                &[mask.scale, angle.sin() as f32, angle.cos() as f32],
            )?;
        }
    }
    if let Some(emission) = &surface.emission {
        let colour = light(emission.paint.colour).map(|x| x * emission.multiplier);
        put("solid_emission_color", &colour)?;
        put(
            "emissive_flickering_parameters",
            &emission.flicker.map_or([0.0, 1.0, 0.0], |flicker| {
                [flicker.frequency.0, flicker.intensity, 1.0]
            }),
        )?;
    }
    // The weather's wetness at the worst shading quality alone (0x177575).
    put("smoothness_multiplier", &[1.0])?;
    put("scene_time", &[time])?;
    Ok(constants)
}
