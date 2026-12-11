//! Export physical building surfaces for scripts/room-acoustics/make_layout_edits.py.
//! Uses the same scaled triangles and exported primitives as the game's map tools.

use clap::Parser;
use mapdata::{MapData, Materials, Resources};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;

#[derive(Parser)]
struct Cli {
    #[arg(long)]
    db: PathBuf,
    /// In ascending mount order.
    #[arg(long = "patch")]
    patches: Vec<PathBuf>,
    #[arg(long)]
    out: PathBuf,
    /// Playable project paths, e.g. v021d_level_06/day_4.
    projects: Vec<String>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Cli::parse();
    let mut layers = vec![args.db];
    layers.extend(args.patches);
    let mut resources = Resources::open_layers(&layers)?;
    let materials = Materials::load(&mut resources)?;
    std::fs::create_dir_all(&args.out)?;
    for project in args.projects {
        let mut map = MapData::load(&mut resources, &materials, &project)?;
        map.placements.retain(|p| {
            let name = &map.libraries[p.library as usize].name;
            (name.contains("/level/") || name.contains("/construction/")
                || name.contains("/building") || name.contains("/v010b/ported/"))
                && !name.contains("level_border")
        });
        let name = project.replace('/', "_");
        let mut out = BufWriter::new(File::create(args.out.join(format!("{name}.triangles")))?);
        // Walker-only meshes include invisible player limits. Actual bullet
        // collision includes architectural slabs, roofs and interior partitions.
        for triangle in map.bullet_triangles() {
            for v in triangle.v {
                for n in v.to_array() {
                    out.write_all(&n.to_le_bytes())?;
                }
            }
        }
        out.flush()?;
    }
    Ok(())
}
