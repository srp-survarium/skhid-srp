//! The game's own program for a material's surface: which it is, the numbers and textures the game gives it, and one run of
//! it. The one reading of the executable that is left to us is here: how a material's fields choose among the shipped
//! programs and what they send them (0x1DDD50, the ground's 0x1E47C0).
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, bail};
use game_files::material::{Amount, Layers, Look, Surface, Terrain, TerrainBlend, TintBy, Wind};
use game_files::space::Authored;
use game_files::texture::{Encoding, Format, Shape};
use programs::number::Number;
use programs::textures::{Level, Load, Measure, Sample, Size, TextureFault, Textures};
use programs::{Attributes, Constants, Fate, Lane, PixelProgram, Program, Shipped, in_game_file};

use crate::files::Files;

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
const SOLID: &str = "gbuffer_pass.ps";
const GROUND: &str = "terrain_gbuffer_pass.ps";
const GLOW: &str = "gbuffer_emissive_pass.ps";

pub struct Prog {
    pub program: PixelProgram,
    pub key: String,
    /// Whether the colour target gets linear light, or the encoded colour.
    pub linear: bool,
    /// Which target it is.
    pub target: u32,
}

impl Prog {
    /// The names of the textures it can read, but for those that only turn the normal.
    pub fn textures(&self) -> impl Iterator<Item = &str> {
        let all = self
            .program
            .program()
            .textures
            .iter()
            .map(|texture| texture.name.as_str());
        all.filter(|name| name.starts_with("t_") || name.starts_with("texture_"))
            .filter(|name| !OF_THE_NORMAL.contains(name))
    }

    /// Whether it draws a pane (`use_olta`), whose fourth colour is its opacity.
    pub fn is_pane(&self) -> bool {
        self.textures().any(|name| name == "t_transparency")
    }
}

pub struct Library {
    keys: HashMap<&'static str, BTreeSet<String>>,
    has: HashMap<&'static str, Vec<bool>>,
    programs: Mutex<HashMap<String, Arc<Prog>>>,
}

fn slots() -> usize {
    MACROS.split_ascii_whitespace().count()
}

impl Library {
    pub fn open(resources: &Files) -> Result<Self> {
        let (mut keys, mut has) = (HashMap::new(), HashMap::new());
        for family in [SOLID, GROUND, GLOW] {
            let folder = format!("shaders/sm_4_0/{family}");
            let all: BTreeSet<String> = resources
                .files(&folder)
                .into_iter()
                .map(|p| p.rsplit('/').next().unwrap().to_owned())
                .collect();
            let one = all
                .iter()
                .find(|k| k.len() == slots())
                .with_context(|| format!("no file of {family}"))?;
            has.insert(family, one.chars().map(|c| c != '_').collect::<Vec<bool>>());
            keys.insert(family, all);
        }
        Ok(Self {
            keys,
            has,
            programs: Mutex::default(),
        })
    }

    fn key(&self, family: &str, value: impl Fn(&str) -> Option<u32>) -> Result<String> {
        let mut key = String::new();
        for (name, has) in MACROS.split_ascii_whitespace().zip(&self.has[family]) {
            if *has {
                key += &value(name)
                    .with_context(|| format!("{family} has the macro {name}"))?
                    .to_string();
            } else {
                key.push('_');
            }
        }
        Ok(key)
    }

    pub fn solid(
        &self,
        resources: &Mutex<Files>,
        surface: &Surface<'_>,
        coloured: bool,
        glow: bool,
    ) -> Result<Arc<Prog>> {
        let family = if glow { GLOW } else { SOLID };
        let mut first = None;
        for still in [false, true] {
            for both in [false, true] {
                let key = self.key(family, |name| match name {
                    "WIND_MOTION" if still => Some(0),
                    "ALPHA_TEST_CONSIDER_VERTEX_BLEND" if both && surface.cut.below.is_none() => {
                        Some(1)
                    }
                    _ => switches(surface, coloured, name),
                })?;
                if self.keys[family].contains(&key) {
                    return self.program(resources, family, &key);
                }
                first.get_or_insert(key);
            }
        }
        bail!("no program {family}/{}", first.unwrap_or_default())
    }

    pub fn ground(
        &self,
        resources: &Mutex<Files>,
        ground: &Terrain<'_>,
        coloured: bool,
    ) -> Result<Arc<Prog>> {
        let height = |at: usize| ground.layers[at].height.is_some();
        let key = self.key(GROUND, |name| {
            Some(match name {
                "SHADING_QUALITY" => 3,
                "VERTEX_INPUT_TYPE" => {
                    if coloured {
                        2
                    } else {
                        1
                    }
                }
                "NUM_USED_TERRAIN_LAYERS" => 4,
                "TERRAIN_BLEND_MODE" => u32::from(ground.blend == TerrainBlend::One),
                "USED_TERRAIN_HEIGHT_MASK" => {
                    if height(0) {
                        4 * u32::from(height(1)) + 2 * u32::from(height(2)) + u32::from(height(3))
                    } else {
                        0
                    }
                }
                "TDETAIL" => u32::from(ground.details.is_some()),
                "TNORMAL" => u32::from(ground.layers.iter().any(|l| l.normal.is_some())),
                "PARALLAX" => u32::from(ground.layers.iter().any(|l| l.height.is_some())),
                // The rest is of other things, and off in every ground there is.
                _ => 0,
            })
        })?;
        if self.keys[GROUND].contains(&key) {
            return self.program(resources, GROUND, &key);
        }
        bail!(
            "no ground program {key}; there are {:?}",
            self.keys[GROUND].iter().take(4).collect::<Vec<_>>()
        )
    }

    fn program(&self, resources: &Mutex<Files>, family: &str, key: &str) -> Result<Arc<Prog>> {
        let path = format!("shaders/sm_4_0/{family}/{key}");
        if let Some(known) = self.programs.lock().unwrap().get(&path) {
            resources.lock().unwrap().used(&path);
            return Ok(known.clone());
        }
        let file = resources
            .lock()
            .unwrap()
            .read(&path)?
            .context("the file is there")?;
        let bytes = in_game_file(&file)?;
        let Shipped::Pixel(program) = Shipped::read(bytes).with_context(|| path.clone())? else {
            bail!("{path}: of vertices")
        };
        let mut prog = Prog {
            program,
            key: format!("{family}/{key}"),
            linear: false,
            target: 1,
        };
        if family != GLOW {
            (prog.target, prog.linear) = calibrate(&prog)?;
        }
        let prog = Arc::new(prog);
        self.programs.lock().unwrap().insert(path, prog.clone());
        Ok(prog)
    }
}

/// Every texture a quarter: a program that writes linear light writes about 0.25 (or 0.125 with a detail), one that encodes 0.54.
fn calibrate(prog: &Prog) -> Result<(u32, bool)> {
    struct Even;
    impl Textures for Even {
        fn sample(&mut self, _: &Sample) -> Result<[Number; 4], TextureFault> {
            Ok([0.25, 0.25, 0.25, 1.0].map(Number::exact))
        }
        fn load(&mut self, _: &Load) -> Result<[Lane; 4], TextureFault> {
            Ok([0.0; 4].map(Lane::float))
        }
        fn size(&mut self, ask: &Measure) -> Result<Size, TextureFault> {
            Err(TextureFault::NoTexture(ask.texture.name.clone()))
        }
    }
    let program = prog.program.program();
    let mut constants = zeros(program);
    // White, no rim, no hue turned, no cut. A quarter everywhere, but where no diffuse texture is.
    let base = if program.textures.iter().any(|t| t.name == "t_base") {
        1.0
    } else {
        0.25
    };
    for (name, values) in [
        ("solid_color_specular", vec![base, base, base, 0.0]),
        ("constant_diffuse_mask_color", vec![1.0; 3]),
        ("hue_matrix_component_x", vec![1.0, 0.0, 0.0]),
        ("hue_matrix_component_y", vec![0.0, 1.0, 0.0]),
        ("hue_matrix_component_z", vec![0.0, 0.0, 1.0]),
        ("fuzziness_parameters", vec![0.0, 1.0, 2.0]),
        ("vertex_blend_parameters", vec![1.0, 1.0, 1.0]),
        ("ditail_texture_tile", vec![1.0]),
        ("alpha_ref_parameter", vec![0.1]),
        ("constant_tiles", vec![1.0; 4]),
        ("constant_detail_tiles", vec![1.0; 4]),
    ] {
        set(&mut constants, program, name, &values)?;
    }
    let place = Place {
        uv: [[0.3, 0.3]; 4],
        weight: [1.0; 4],
        front: true,
    };
    let run = run(prog, &constants, &place, &mut Even)?;
    // The colour is grey here and its fourth number 1 (or a pane's opacity, 1 here too); a normal has two numbers.
    let ground = prog.key.starts_with(GROUND);
    let detail = program.textures.iter().any(|t| t.name == "t_detail");
    let grounds = program
        .textures
        .iter()
        .any(|t| t.name == "texture_detail_0");
    let light = if detail { 0.125 } else { 0.25 };
    let encoded = 1.055 * f32::powf(light, 1.0 / 2.4) - 0.055;
    for (at, target) in run.targets.iter().enumerate().take(2) {
        let [r, g, b, a] = *target;
        if (r - g).abs() > 1e-4 || (r - b).abs() > 1e-4 || (a - 1.0).abs() > 1e-4 {
            continue;
        }
        if ground {
            // Its layers are encoded colours: 0.25 as it is (0.125 with an overlay of 0.25), or that made light.
            let stored = if grounds && (r - 0.125).abs() < 0.03 {
                0.125
            } else {
                0.25
            };
            if (r - stored).abs() < 0.03 {
                return Ok((at as u32, false));
            }
            if (r - decode(0.25)).abs() < 0.01 || (r - decode(0.125)).abs() < 0.01 {
                return Ok((at as u32, true));
            }
        } else if (r - light).abs() < 0.02 {
            return Ok((at as u32, true));
        } else if (r - encoded).abs() < 0.02 {
            return Ok((at as u32, false));
        }
    }
    bail!(
        "{}: cannot tell which target holds its colour: {:?} for {light}",
        prog.key,
        run.targets
    )
}

fn zeros(program: &Program) -> Constants<'_> {
    let mut constants = Constants::of(program);
    for block in &program.blocks {
        let _ = constants.set_block(&block.name, &vec![0; 4 * block.rows as usize]);
    }
    constants
}

fn set(constants: &mut Constants<'_>, program: &Program, name: &str, values: &[f32]) -> Result<()> {
    let mut all = program.blocks.iter().flat_map(|block| &block.constants);
    let Some(constant) = all.find(|constant| constant.name == name) else {
        return Ok(());
    };
    let mut values = values.to_vec();
    values.resize(constant.words, 0.0);
    constants.set(name, &values)?;
    Ok(())
}

pub fn switches(surface: &Surface<'_>, coloured: bool, name: &str) -> Option<u32> {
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
        "VERTEX_INPUT_TYPE" => Some(if coloured { 2 } else { 1 }),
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

fn light(Authored([red, green, blue, _]): Authored) -> [f32; 3] {
    [red, green, blue].map(|x| x.powf(2.2))
}

fn range<T: Copy>(amount: &Amount<'_, T>, number: impl Fn(T) -> f32) -> [f32; 2] {
    match amount {
        Amount::Same(same) => [number(*same), 0.0],
        Amount::Mapped(mapped) => [number(mapped.from), number(mapped.to) - number(mapped.from)],
    }
}

pub fn constants<'p>(program: &'p Program, look: &Look<'_>) -> Result<Constants<'p>> {
    let mut constants = zeros(program);
    let mut put = |name: &str, values: &[f32]| set(&mut constants, program, name, values);
    let surface = match look {
        Look::Surface(surface) => surface,
        Look::Terrain(ground) => {
            put(
                "constant_tiles",
                &[0, 1, 2, 3].map(|at| ground.layers[at].tile),
            )?;
            if let Some([a, b]) = &ground.details {
                put("constant_detail_tiles", &[a.tile, b.tile])?;
            }
            return Ok(constants);
        }
    };
    let [red, green, blue] = light(surface.base.colour);
    let [fresnel, to_fresnel] = range(&surface.fresnel, |x| x.0);
    let [roughness, to_roughness] = range(&surface.roughness, |x| x.0);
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
            &emission
                .flicker
                .map_or([0.0, 1.0, 0.0], |f| [f.frequency.0, f.intensity, 1.0]),
        )?;
    }
    if let Some(tint) = &surface.tint {
        match tint.by {
            TintBy::Colour(colour) => put("constant_diffuse_mask_color", &light(colour))?,
            TintBy::Hue(turns) => {
                let a = turns * std::f32::consts::PI;
                let v = [a.cos(), 1.0 - a.cos() - a.sin(), 1.0 - a.cos() + a.sin()];
                let long = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                let n = v.map(|x| x / long);
                put("hue_matrix_component_x", &[n[0], n[1], n[2]])?;
                put("hue_matrix_component_y", &[n[2], n[0], n[1]])?;
                put("hue_matrix_component_z", &[n[1], n[2], n[0]])?;
            }
        }
    }
    if let Some(rim) = &surface.rim {
        put(
            "fuzziness_parameters",
            &[rim.saturation, rim.multiplier, rim.power],
        )?;
    }
    if let Some(detail) = &surface.detail_colour {
        put("ditail_texture_tile", &[detail.tile])?;
    }
    if let Some(relief) = &surface.relief {
        put("constant_parallax_scale", &[relief.scale])?;
    }
    if let Some(waves) = &surface.waves {
        put(
            "normal_waves_parameters",
            &[waves.speed, waves.intensity, waves.tile],
        )?;
    }
    if let Some(sequence) = &surface.sequence {
        let sheet = sequence.pictures.sheet;
        put(
            "sequence_parameters",
            &[sheet.columns as f32, sheet.rows as f32, 0.0, sheet.speed],
        )?;
    }
    put("smoothness_multiplier", &[1.0])?;
    Ok(constants)
}

/// The textures a program has names for.
pub fn textures(look: &Look<'_>) -> BTreeMap<&'static str, String> {
    let mut all = BTreeMap::new();
    let mut put = |name: &'static str, texture: Option<&game_files::TextureName<'_>>| {
        if let Some(texture) = texture {
            all.insert(name, texture.as_str().to_owned());
        }
    };
    match look {
        Look::Surface(surface) => {
            put("t_base", surface.base.texture.as_ref());
            put("t_translucency", surface.translucency.as_ref());
            put("t_transparency", surface.cut.pattern.as_ref());
            put(
                "t_detail",
                surface.detail_colour.as_ref().map(|d| &d.texture),
            );
            put(
                "t_diffuse_color_mask",
                surface.tint.as_ref().map(|t| &t.mask),
            );
            put("t_height_map", surface.relief.as_ref().map(|r| &r.heights));
            put(
                "t_alphablended_diffuse",
                surface.blended_over.as_ref().map(|b| &b.base),
            );
            put(
                "t_emission",
                surface
                    .emission
                    .as_ref()
                    .and_then(|e| e.paint.texture.as_ref()),
            );
            put(
                "t_specular_intensity",
                surface.specular_map.as_ref().map(|m| &m.texture),
            );
            if let Amount::Mapped(map) = &surface.roughness {
                put("t_roughness", Some(&map.texture));
            }
            if let Amount::Mapped(map) = &surface.fresnel {
                put("t_fresnel", Some(&map.texture));
            }
            match &surface.layers {
                Layers::One => {}
                Layers::Two(second) => {
                    put("t_vertex_blended_diffuse", Some(&second.base));
                    put(
                        "t_vertex_blended_tiled_mask",
                        second.weight.mask.as_ref().map(|m| &m.texture),
                    );
                }
                Layers::Torn(weight) => put(
                    "t_vertex_blended_tiled_mask",
                    weight.mask.as_ref().map(|m| &m.texture),
                ),
            }
            if surface.rim.is_some() {
                put("t_normal", surface.normal.as_ref());
            }
        }
        Look::Terrain(ground) => {
            put("texture_mask", Some(&ground.mask));
            for (at, name) in [
                "texture_diffuse_0",
                "texture_diffuse_1",
                "texture_diffuse_2",
                "texture_diffuse_3",
            ]
            .into_iter()
            .enumerate()
            {
                put(name, Some(&ground.layers[at].base));
            }
            for (at, name) in [
                "texture_height_0",
                "texture_height_1",
                "texture_height_2",
                "texture_height_3",
            ]
            .into_iter()
            .enumerate()
            {
                put(name, ground.layers[at].height.as_ref());
            }
            if let Some([a, b]) = &ground.details {
                put("texture_detail_0", Some(&a.texture));
                put("texture_detail_1", Some(&b.texture));
            }
        }
    }
    all
}

/// Those that change only the normal.
const OF_THE_NORMAL: &[&str] = &[
    "t_normal",
    "t_detail_normal",
    "t_vertex_blended_normal",
    "t_alphablended_normal",
    "t_normal_waves",
    "texture_normal_0",
    "texture_normal_1",
    "texture_normal_2",
    "texture_normal_3",
];

/// A texture of the game, its blocks unpacked where they are read.
pub struct Tex {
    bytes: Vec<u8>,
    format: Format,
    srgb: bool,
    mips: Vec<(u32, u32, usize)>,
}

fn decode(encoded: f32) -> f32 {
    if encoded <= 0.04045 {
        encoded / 12.92
    } else {
        ((encoded + 0.055) / 1.055).powf(2.4)
    }
}

/// What a colour target holds, made light by the composition's own rule (renderer-026g.md 3.2).
pub fn target_to_light(encoded: f32) -> f32 {
    ((encoded.abs().min(1.0) + 0.055) / 1.055).powf(2.4)
}

impl Tex {
    pub fn read(name: &str, file: Vec<u8>) -> Result<Self> {
        let path = game_files::Path::new(format!("textures/{name}.dds"))?;
        let texture = game_files::Texture::parse(&path, &file)?;
        if texture.shape() != Shape::Flat {
            bail!("{name} is no flat picture");
        }
        let (format, srgb) = (texture.format(), texture.encoding() == Encoding::Srgb);
        let mips = (0..texture.mips())
            .map(|m| {
                let mip = texture.mip(0, m).unwrap();
                (
                    mip.width,
                    mip.height,
                    mip.texels.as_ptr() as usize - file.as_ptr() as usize,
                )
            })
            .collect();
        Ok(Self {
            bytes: file,
            format,
            srgb,
            mips,
        })
    }

    /// One of its channels as it is stored, at the finest level at most [`LONGEST`] long: its width, height and texels.
    pub fn channel(&self, channel: usize) -> (u32, u32, Vec<u8>) {
        /// Finer than this no hole shows in a bake.
        const LONGEST: u32 = 512;
        let fits = |&(width, height, _): &(u32, u32, usize)| width.max(height) <= LONGEST;
        let mip = self
            .mips
            .iter()
            .position(fits)
            .unwrap_or(self.mips.len() - 1);
        let (width, height, _) = self.mips[mip];
        let texel =
            |at: u32| (self.texel(mip, at % width, at / width)[channel] * 255.0).round() as u8;
        (width, height, (0..width * height).map(texel).collect())
    }

    fn texel(&self, mip: usize, x: u32, y: u32) -> [f32; 4] {
        let (width, _, start) = self.mips[mip];
        let block = |bytes: usize| {
            start + bytes * (y as usize / 4 * width.div_ceil(4) as usize + x as usize / 4)
        };
        let within = (y % 4 * 4 + x % 4) as usize;
        let [r, g, b, a] = match self.format {
            Format::Bc1 => bc1(&self.bytes[block(8)..][..8], within, true),
            Format::Bc3 => {
                let all = &self.bytes[block(16)..][..16];
                let [r, g, b, _] = bc1(&all[8..], within, false);
                [r, g, b, bc3_alpha(&all[..8], within)]
            }
            Format::Bgra8 => {
                let at = start + 4 * (y as usize * width as usize + x as usize);
                let [b, g, r, a] = [0, 1, 2, 3].map(|k| f32::from(self.bytes[at + k]) / 255.0);
                [r, g, b, a]
            }
            Format::R8 => [
                f32::from(self.bytes[start + y as usize * width as usize + x as usize]) / 255.0,
                0.0,
                0.0,
                1.0,
            ],
        };
        if self.srgb {
            [decode(r), decode(g), decode(b), a]
        } else {
            [r, g, b, a]
        }
    }

    /// The mean over what `steps` span from `uv` on, of the texture itself: its smaller copies were made of encoded colours
    /// and are up to a third darker (baker-material-audit, 4).
    pub fn mean(&self, uv: [f32; 2], steps: [[f32; 2]; 2]) -> [f32; 4] {
        const PLACES: usize = 4;
        let (width, height, _) = self.mips[0];
        let texel = |uv: [f32; 2]| {
            let place = |along: f32, side: u32| {
                ((f64::from(along - along.floor()) * f64::from(side)) as u32).min(side - 1)
            };
            self.texel(0, place(uv[0], width), place(uv[1], height))
        };
        if steps == [[0.0; 2]; 2] {
            return texel(uv);
        }
        let mut sum = [0.0; 4];
        for at in 0..PLACES * PLACES {
            let [i, j] = [at % PLACES, at / PLACES].map(|k| (k as f32 + 0.5) / PLACES as f32);
            let one = texel([0, 1].map(|k| uv[k] + i * steps[0][k] + j * steps[1][k]));
            for (sum, one) in sum.iter_mut().zip(one) {
                *sum += one / (PLACES * PLACES) as f32;
            }
        }
        sum
    }
}

fn bc1(block: &[u8], within: usize, clear: bool) -> [f32; 4] {
    let ends = [
        u16::from_le_bytes([block[0], block[1]]),
        u16::from_le_bytes([block[2], block[3]]),
    ];
    let [a, b] = ends.map(|c| {
        [
            f32::from(c >> 11) / 31.0,
            f32::from(c >> 5 & 63) / 63.0,
            f32::from(c & 31) / 31.0,
        ]
    });
    let pick = u32::from_le_bytes([block[4], block[5], block[6], block[7]]) >> (2 * within) & 3;
    let mix = |s: f32| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * s);
    let four = !clear || ends[0] > ends[1];
    let ([r, g, b], alpha) = match pick {
        0 => (a, 1.0),
        1 => (b, 1.0),
        2 if four => (mix(1.0 / 3.0), 1.0),
        3 if four => (mix(2.0 / 3.0), 1.0),
        2 => (mix(0.5), 1.0),
        _ => ([0.0; 3], 0.0),
    };
    [r, g, b, alpha]
}

fn bc3_alpha(block: &[u8], within: usize) -> f32 {
    let (a, b) = (f32::from(block[0]) / 255.0, f32::from(block[1]) / 255.0);
    let mut picks = [0; 8];
    picks[..6].copy_from_slice(&block[2..8]);
    let pick = u64::from_le_bytes(picks) >> (3 * within) & 7;
    match pick {
        0 => a,
        1 => b,
        _ if block[0] > block[1] => a + (b - a) * (pick - 1) as f32 / 7.0,
        6 => 0.0,
        7 => 1.0,
        _ => a + (b - a) * (pick - 1) as f32 / 5.0,
    }
}

/// What our own packs' buffers hold with the packs off.
pub fn beside_the_textures(ask: &Load, glass_run: f32) -> Result<[Lane; 4], TextureFault> {
    // The bake's record of the triangle (pack surface-id): it goes to a fourth target. Our glass layer's (pack
    // glass-layer): which of its runs it is, and how far its nearest sheet and what is solid are.
    let value = match ask.texture.register {
        124 | 126 => 0.0,
        125 => glass_run,
        122 | 123 => 1e9,
        _ => return Err(TextureFault::NoTexture(ask.texture.name.clone())),
    };
    Ok([value; 4].map(Lane::float))
}

/// The pictures that a material's program reads.
pub struct Reads<'a> {
    pub textures: &'a BTreeMap<&'static str, Arc<Tex>>,
    /// Texture names a program asked for that nobody gave.
    pub unknown: BTreeSet<String>,
    /// 0: the solid things' run; 1: the panes'.
    pub glass_run: f32,
}

impl Textures for Reads<'_> {
    fn sample(&mut self, ask: &Sample) -> Result<[Number; 4], TextureFault> {
        let name = ask.texture.name.as_str();
        let Some(texture) = self.textures.get(name) else {
            if !OF_THE_NORMAL.contains(&name) {
                self.unknown.insert(name.to_owned());
            }
            return Ok([0.5, 0.5, 0.5, 0.5].map(Number::exact));
        };
        let uv = [ask.point[0].nominal(), ask.point[1].nominal()];
        let steps = match ask.level {
            Level::Gradients { across, down, .. } => {
                [across, down].map(|by| [by[0].nominal(), by[1].nominal()])
            }
            _ => [[0.0; 2]; 2],
        };
        Ok(texture.mean(uv, steps).map(Number::exact))
    }

    fn load(&mut self, ask: &Load) -> Result<[Lane; 4], TextureFault> {
        beside_the_textures(ask, self.glass_run)
    }

    fn size(&mut self, ask: &Measure) -> Result<Size, TextureFault> {
        Err(TextureFault::NoTexture(ask.texture.name.clone()))
    }
}

/// Four pixels: x first, then y.
pub struct Place {
    pub uv: [[f32; 2]; 4],
    /// The vertices' weight: a colour's alpha.
    pub weight: [f32; 4],
    pub front: bool,
}

impl Place {
    /// One coordinate and weight for all four.
    pub fn flat(uv: [f32; 2], weight: f32) -> Self {
        Self {
            uv: [uv; 4],
            weight: [weight; 4],
            front: true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Drawn {
    pub drawn: bool,
    /// What the colour target gets (of the emission's program: the light).
    pub colour: [f32; 4],
    /// Reflectance straight on, gloss, translucency, the mirror light's strength.
    pub parameters: [f32; 4],
    pub targets: [[f32; 4]; 2],
}

/// The first pixel's answer. It is seen from 3 m, at 45 degrees to the surface.
pub fn run(
    prog: &Prog,
    constants: &Constants<'_>,
    place: &Place,
    textures: &mut dyn Textures,
) -> Result<Drawn> {
    let mut attributes = Attributes::<4>::of(prog.program.program());
    let same = |v: [f32; 4]| [v.map(f32::to_bits); 4];
    let slant = std::f32::consts::FRAC_1_SQRT_2;
    attributes.fill(
        |element| match (element.name.to_ascii_uppercase().as_str(), element.index) {
            // The rows of the matrix whose columns are the tangent, the binormal and the normal in the view.
            ("TEXCOORD", 0) => same([1.0, 0.0, 0.0, 0.0]),
            ("TEXCOORD", 1) => same([0.0, 1.0, 0.0, 0.0]),
            ("TEXCOORD", 2) => same([0.0, 0.0, -1.0, 0.0]),
            ("TEXCOORD", 3 | 4) => same([3.0 * slant, 0.0, 3.0 * slant, 1.0]),
            ("TEXCOORD", 6) => place.uv.map(|[u, v]| [u, v, 0.0, 0.0].map(f32::to_bits)),
            ("TEXCOORD", 7) => place.weight.map(|w| [1.0, 1.0, 1.0, w].map(f32::to_bits)),
            ("TEXCOORD", 8) => place.weight.map(|w| [w, 0.0, 0.0, 0.0].map(f32::to_bits)),
            ("SV_ISFRONTFACE", _) => [[if place.front { u32::MAX } else { 0 }; 4]; 4],
            // An odd row, where a pane is drawn whatever its opacity.
            ("SV_POSITION", _) => same([0.5, 1.5, 0.5, 1.0]),
            // The triangle's number, which our own pack adds.
            _ => same([0.0; 4]),
        },
    );
    let result = prog.program.run(&attributes, constants, textures)?;
    let four = |index| {
        let mut four = [0.0; 4];
        if let Some(target) = result.output("SV_Target", index) {
            for (to, from) in four.iter_mut().zip(&target[0]) {
                *to = from.map_or(0.0, |lane: Lane| lane.number().nominal());
            }
        }
        four
    };
    let glow = prog.key.starts_with(GLOW);
    Ok(Drawn {
        drawn: matches!(
            result.shaded[0].fate,
            Fate::Kept | Fate::Open { nominal_kept: true }
        ),
        colour: four(if glow { 0 } else { prog.target }),
        parameters: if glow { [0.0; 4] } else { four(2) },
        targets: [four(0), four(1)],
    })
}
