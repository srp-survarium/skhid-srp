//! Reads and runs every shader program of the game's archive.
//!
//!   archive <folder> [rounds]
//!
//! The folder holds the archive's `shaders/sm_4_0`, one folder or one file name a family
//! (`gbuffer_pass.ps/<key>` or `...__gbuffer_pass.ps__<key>`). Each distinct program is read and run `rounds`
//! times (4 unless said) with random constants, inputs and pictures. Prints a line for each group of families,
//! the kinds of instruction met, and every program that cannot be read or run; it fails if one of a group does.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::error::Error;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use programs::code::{Block, Component, Instruction};
use programs::image::{Address, Filter, Format, Grid, Image, Images, Placement, Settings};
use programs::{
    Attributes, ConstantKind, Constants, ElementKind, Program, Shipped, TextureKind, in_game_file,
};

/// Families by the start of their names; the first group that fits counts. The rest is in none.
const GROUPS: [(&str, &[&str]); 9] = [
    ("vertex", &["vertex_base"]),
    (
        "z only",
        &["z_only", "depth_accumulate", "geometry_depth_pass"],
    ),
    ("G-buffer", &["gbuffer_", "terrain_gbuffer_pass"]),
    ("decal", &["decal_base", "deferred_decal", "bake_decal"]),
    (
        "light",
        &[
            "point_light",
            "spot_light",
            "plane_spot_light",
            "obb_light",
            "capsule_light",
            "sun_shadow",
            "shadow_mask",
            "light.",
        ],
    ),
    (
        "ambient",
        &[
            "ambient_",
            "apply_ambient",
            "environment_probe",
            "skylight",
            "sky_ambient",
            "ssao",
            "apply_ssao",
            "probe_brdf",
        ],
    ),
    ("sky", &["sky_sphere", "atmosphere", "forward_sky"]),
    (
        "fog",
        &["volume_fog", "atmospheric_scattering", "filter_fog"],
    ),
    (
        "end of picture",
        &[
            "composition",
            "post_process",
            "complex_post_process",
            "present",
            "temporal",
            "eye_adaptation",
            "gather_",
            "bloom",
            "blur",
            "downsample",
            "color_grading",
            "motion_blur",
            "radial_motion_blur",
            "channel_blur",
            "god_rays",
            "lens_flares",
            "aberration",
            "mlaa",
        ],
    ),
];
const NO_GROUP: &str = "no group";

#[derive(Default)]
struct Count {
    files: usize,
    distinct: usize,
    ran: usize,
}

fn main() -> Result<ExitCode, Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    let folder = arguments.next().ok_or("archive <folder> [rounds]")?;
    let rounds = arguments.next().map_or(Ok(4), |n| n.parse())?;

    let mut seen = HashSet::new();
    let mut counts = BTreeMap::<&str, Count>::new();
    let mut kinds = BTreeSet::new();
    let mut failures = Vec::new();
    let mut random = Random(1);
    for path in files(Path::new(&folder))? {
        let name = path
            .strip_prefix(&folder)?
            .to_string_lossy()
            .replace('/', "__");
        let Some(family) = name
            .split("__")
            .find(|part| [".ps", ".vs", ".gs"].iter().any(|end| part.ends_with(end)))
        else {
            continue;
        };
        let fits = |starts: &[&str]| starts.iter().any(|start| family.starts_with(start));
        let group = GROUPS
            .iter()
            .find(|(_, starts)| fits(starts))
            .map_or(NO_GROUP, |(group, _)| group);
        let count = counts.entry(group).or_default();
        count.files += 1;
        let file = std::fs::read(&path)?;
        let compiled = in_game_file(&file)?;
        let mut hash = DefaultHasher::new();
        (family, compiled).hash(&mut hash);
        if !seen.insert(hash.finish()) {
            continue;
        }
        count.distinct += 1;
        match check(compiled, rounds, &mut random, &mut kinds) {
            Ok(()) => count.ran += 1,
            Err(error) => failures.push((group, format!("{name}: {error}"))),
        }
    }

    println!("{:16}{:>8}{:>10}{:>8}", "group", "files", "distinct", "ran");
    for (
        group,
        Count {
            files,
            distinct,
            ran,
        },
    ) in &counts
    {
        println!("{group:16}{files:>8}{distinct:>10}{ran:>8}");
    }
    println!(
        "{} kinds of instruction: {}",
        kinds.len(),
        kinds.into_iter().collect::<Vec<_>>().join(" ")
    );
    for (group, failure) in &failures {
        println!("failed, {group}: {failure}");
    }
    let failed = failures.iter().any(|(group, _)| *group != NO_GROUP);
    Ok(if failed || counts.is_empty() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

fn files(folder: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut all = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            all.extend(files(&entry.path())?);
        } else {
            all.push(entry.path());
        }
    }
    all.sort();
    Ok(all)
}

fn check(
    compiled: &[u8],
    rounds: u32,
    random: &mut Random,
    kinds: &mut BTreeSet<&str>,
) -> Result<(), Box<dyn Error>> {
    let shipped = Shipped::read(compiled)?;
    let program = shipped.program();
    collect_kinds(&program.code.body, kinds);
    for _ in 0..rounds {
        let mut constants = Constants::of(program);
        constants.fill(|constant, _| match constant.kind {
            // Counts and indices, so that loops end.
            ConstantKind::Whole => random.below(5),
            ConstantKind::Float | ConstantKind::Structure => random.float().to_bits(),
        });
        let mut pictures = pictures(program, random)?;
        match &shipped {
            Shipped::Vertex(it) => {
                it.run(&attributes(program, random), &constants, &mut pictures)?;
            }
            Shipped::Pixel(it) => {
                it.run(&attributes(program, random), &constants, &mut pictures)?;
            }
        }
    }
    Ok(())
}

fn collect_kinds(block: &Block, kinds: &mut BTreeSet<&str>) {
    for step in block {
        kinds.insert(step.opcode.name());
        match &step.does {
            Instruction::If {
                then, otherwise, ..
            } => {
                collect_kinds(then, kinds);
                collect_kinds(otherwise, kinds);
            }
            Instruction::Loop(body) => collect_kinds(body, kinds),
            _ => {}
        }
    }
}

fn attributes<'p, const N: usize>(program: &'p Program, random: &mut Random) -> Attributes<'p, N> {
    let mut attributes = Attributes::of(program);
    attributes.fill(|element, _, _: Component| match element.kind {
        // The side of a triangle is all ones or 0; other whole numbers are indices.
        ElementKind::Unsigned if element.is("SV_IsFrontFace", 0) => {
            [0, u32::MAX][random.below(2) as usize]
        }
        ElementKind::Unsigned | ElementKind::Signed => random.below(3),
        ElementKind::Float => random.float().to_bits(),
    });
    attributes
}

/// A small picture with all its levels for each texture, and a sampler for each name.
fn pictures(program: &Program, random: &mut Random) -> Result<Images, Box<dyn Error>> {
    let mut images = Images::new(Placement::Card { fraction_bits: 8 });
    for texture in &program.textures {
        let (width, height, depth, levels) = match texture.kind {
            TextureKind::Buffer => (64, 1, 1, 1),
            TextureKind::Flat => (4, 4, 1, 3),
            TextureKind::Layers => (4, 4, 2, 3),
            TextureKind::Volume => (4, 4, 4, 3),
            TextureKind::Cube => (4, 4, 6, 3),
        };
        let grids = (0..levels).map(|level| {
            let depth = if texture.kind == TextureKind::Volume {
                depth >> level
            } else {
                depth
            };
            let (width, height) = (width >> level, height >> level);
            let texels = (0..width * height * depth)
                .map(|_| std::array::from_fn(|_| random.float()))
                .collect();
            Grid {
                width,
                height: height.max(1),
                depth,
                texels,
            }
        });
        images = images.with_image(
            &texture.name,
            Image::new(texture.kind, Format::Float, 4, grids.collect())?,
        );
    }
    for sampler in &program.samplers {
        let filter = [Filter::Nearest, Filter::Linear][random.below(2) as usize];
        let address = [Address::Wrap, Address::Clamp, Address::Border][random.below(3) as usize];
        images = images.with_sampler(&sampler.name, Settings::plain(filter, address));
    }
    Ok(images)
}

/// Marsaglia's xorshift: the same numbers on every machine.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 32) as u32
    }

    fn below(&mut self, count: u32) -> u32 {
        self.next() % count
    }

    /// Mostly from −1 to 1, at times a 0, a 1 or a large number.
    fn float(&mut self) -> f32 {
        let x = self.next() as f32 / (1_u32 << 31) as f32 - 1.0;
        match self.below(16) {
            0 => 0.0,
            1 => 1.0,
            2 => x * 1000.0,
            _ => x,
        }
    }
}
