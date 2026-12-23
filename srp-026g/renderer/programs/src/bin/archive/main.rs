//! Every shader program of the game's archive, with random inputs.
//!
//!   archive run <folder>                  reads each program and runs it
//!   archive cases <folder> <file>         writes inputs for device/draw.c, which runs them on a card
//!   archive compare <folder> <file>       holds the card's answers against the sets
//!
//! The folder holds the archive's `shaders/sm_4_0`, one folder or one file name a family
//! (`gbuffer_pass.ps/<key>` or `...__gbuffer_pass.ps__<key>`). Prints a line for each group of families and
//! every program that fails; ../../../device/run.sh is the way to the last two.

mod case;
mod device;

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::error::Error;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use programs::code::{Block, Instruction};
use programs::{CodeError, CodeFault, ProgramError, RunError, RunFault, Shipped, in_game_file};

use case::{Case, Random};

/// Runs of each program with other inputs.
const ROUNDS: u32 = 4;

/// Families by the start of their names; the first group that fits counts.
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

/// One distinct program of the archive. A family may hold the same one under many keys.
struct Entry {
    name: String,
    group: &'static str,
    compiled: Vec<u8>,
    /// For its random inputs.
    seed: u32,
}

#[derive(Default)]
struct Count {
    files: usize,
    distinct: usize,
    passed: usize,
    /// Not the fault of the reader: a geometry program, one that needs such a program before it, or a loop
    /// without an end.
    impossible: usize,
}

fn main() -> Result<ExitCode, Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let mut counts = BTreeMap::new();
    let mut failures = Vec::new();
    let mut take =
        |entry: &Entry, result: Result<(), Box<dyn Error>>, counts: &mut BTreeMap<&str, Count>| {
            let Some(count) = counts.get_mut(entry.group) else {
                return;
            };
            match result {
                Ok(()) => count.passed += 1,
                Err(error) => {
                    count.impossible += usize::from(is_impossible(&*error));
                    failures.push(format!("{}, {}: {error}", entry.group, entry.name));
                }
            }
        };
    match arguments[..] {
        ["run", folder] => {
            let mut kinds = BTreeSet::new();
            let mut remarks = BTreeMap::<String, usize>::new();
            for entry in entries(Path::new(folder), &mut counts)? {
                let result = run(&entry).map(|seen| {
                    kinds.extend(seen.kinds);
                    for remark in seen.remarks {
                        *remarks.entry(remark).or_default() += 1;
                    }
                });
                take(&entry, result, &mut counts);
            }
            println!(
                "{} kinds of instruction: {}",
                kinds.len(),
                kinds.into_iter().collect::<Vec<_>>().join(" ")
            );
            println!("programs that gave each remark: {remarks:?}");
        }
        ["cases", folder, file] => device::write(
            entries(Path::new(folder), &mut counts)?,
            Path::new(file),
            |entry, result| {
                take(entry, result, &mut counts);
            },
        )?,
        ["compare", folder, file] => {
            device::compare(
                entries(Path::new(folder), &mut counts)?,
                Path::new(file),
                |entry, result| {
                    take(entry, result, &mut counts);
                },
            )?;
        }
        _ => {
            return Err(
                "archive run <folder> | cases <folder> <file> | compare <folder> <file>".into(),
            );
        }
    }

    println!(
        "{:16}{:>8}{:>10}{:>8}{:>12}",
        "group", "files", "distinct", "passed", "impossible"
    );
    for (
        group,
        Count {
            files,
            distinct,
            passed,
            impossible,
        },
    ) in &counts
    {
        println!("{group:16}{files:>8}{distinct:>10}{passed:>8}{impossible:>12}");
    }
    for failure in &failures {
        println!("{failure}");
    }
    let all = !counts.is_empty()
        && counts
            .values()
            .all(|count| count.passed + count.impossible == count.distinct);
    Ok(if all {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn is_impossible(error: &(dyn Error + 'static)) -> bool {
    let geometry = error.downcast_ref::<ProgramError>().is_some_and(|error| {
        matches!(
            error,
            ProgramError::Code(CodeError {
                fault: CodeFault::Stage(_),
                ..
            })
        )
    });
    geometry
        || error.is::<device::NotDrawn>()
        || error
            .downcast_ref::<RunError>()
            .is_some_and(|error| error.fault == RunFault::Endless)
}

/// The distinct programs below `folder`, in the order of their names, and how many files there are.
fn entries(
    folder: &Path,
    counts: &mut BTreeMap<&str, Count>,
) -> Result<Vec<Entry>, Box<dyn Error>> {
    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    for path in files(folder)? {
        let name = path
            .strip_prefix(folder)?
            .to_string_lossy()
            .replace('/', "__");
        let is_family = |part: &&str| [".ps", ".vs", ".gs"].iter().any(|end| part.ends_with(end));
        let Some(family) = name.split("__").find(is_family) else {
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
        if seen.insert(hash.finish()) {
            count.distinct += 1;
            let seed = seen.len() as u32;
            entries.push(Entry {
                compiled: compiled.to_vec(),
                group,
                seed,
                name,
            });
        }
    }
    Ok(entries)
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

/// What the runs of one program met.
#[derive(Default)]
struct Seen {
    kinds: BTreeSet<&'static str>,
    remarks: BTreeSet<String>,
}

fn run(entry: &Entry) -> Result<Seen, Box<dyn Error>> {
    let shipped = Shipped::read(&entry.compiled)?;
    let program = shipped.program();
    let mut seen = Seen::default();
    collect_kinds(&program.code.body, &mut seen.kinds);
    let mut random = Random::new(entry.seed);
    for _ in 0..ROUNDS {
        let case = Case::new(program, &mut random);
        let (constants, mut images) = (case.constants(program)?, case.images(program)?);
        let notes = match &shipped {
            Shipped::Vertex(it) => {
                let attributes = case::attributes(program, &mut random);
                it.run(&attributes, &constants, &mut images)?.notes
            }
            Shipped::Pixel(it) => {
                let attributes = case::attributes(program, &mut random);
                it.run(&attributes, &constants, &mut images)?.notes
            }
        };
        let remarks = notes.iter().map(|note| format!("{:?}", note.remark));
        seen.remarks.extend(remarks);
    }
    Ok(seen)
}

fn collect_kinds(block: &Block, kinds: &mut BTreeSet<&'static str>) {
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
