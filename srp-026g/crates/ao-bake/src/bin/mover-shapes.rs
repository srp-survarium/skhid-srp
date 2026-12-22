//! `mover-shapes`: the boxes every model casts its occlusion by when it is not in a map's bake
//! (docs/notes/baked-ao.md, 7), from the models' own meshes.
//!
//! ```text
//! mover-shapes --game <game folder> --out <folder>     <folder>/baked_ao/movers.shapes
//! mover-shapes --db <resources.db> --patch <resources.db.patch_97> ... --out <folder>
//! ```

use std::collections::BTreeMap;
use std::path::PathBuf;

use ao_bake::movers::{boxes, length};
use ao_bake::scene::Resources;
use ao_grid::movers::{BOX_LEN, Box3, PERSON_BONES, Shapes, header, key};
use clap::Parser;

#[derive(Parser)]
struct Arguments {
    /// A game folder: its resources.db and every resources.db.patch_<n>, as the game mounts them.
    #[arg(long, conflicts_with_all = ["db", "patch"])]
    game: Option<PathBuf>,
    #[arg(long)]
    db: Option<PathBuf>,
    /// Patches over --db, in mount order.
    #[arg(long)]
    patch: Vec<PathBuf>,
    #[arg(long)]
    out: PathBuf,
    /// Only the models whose folder has this in its name, and their boxes printed.
    #[arg(long)]
    only: Option<String>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments = Arguments::parse();
    let mut resources = match (&arguments.game, &arguments.db) {
        (Some(game), _) => Resources::of_game(game)?,
        (None, Some(db)) => {
            let mut layers = vec![db.clone()];
            layers.extend(arguments.patch.iter().cloned());
            Resources::open(&layers)?
        }
        (None, None) => return Err("--game or --db".into()),
    };
    let surfaces = resources.surfaces();
    let mut shapes: BTreeMap<u64, (String, [f32; 6], Vec<Box3>)> = BTreeMap::new();
    let (mut persons, mut without, mut same, mut differ) = (0, 0, 0, 0);
    for folder in resources.models() {
        if arguments
            .only
            .as_ref()
            .is_some_and(|only| !folder.contains(only))
        {
            continue;
        }
        let of = surfaces.get(&folder).map(Vec::as_slice).unwrap_or_default();
        let Some(model) = resources.movable(&folder, of)? else {
            without += 1;
            continue;
        };
        if model.bones >= PERSON_BONES {
            persons += 1;
            if !folder.starts_with("models/character/human/") {
                println!("a person by its bones: {folder}");
            }
            continue;
        }
        let boxes = boxes(&model.triangles);
        if arguments.only.is_some() {
            println!(
                "{folder}: {} triangles, bounds {:?}",
                model.triangles.len(),
                model.bounds
            );
            for shape in &boxes {
                println!("    {shape:?}");
            }
        }
        match shapes.entry(key(model.bounds, model.counts.iter().copied())) {
            std::collections::btree_map::Entry::Vacant(free) => {
                free.insert((folder, model.bounds, boxes));
            }
            std::collections::btree_map::Entry::Occupied(mut taken) => {
                let (other, bounds, theirs) = taken.get().clone();
                if bounds != model.bounds {
                    return Err(format!("{folder} and {other}: one key, other bounds").into());
                }
                same += 1;
                let area = |boxes: &[Box3]| -> f32 {
                    let side = |h: [f32; 3]| h[0] * h[1] + h[1] * h[2] + h[2] * h[0];
                    boxes.iter().map(|shape| side(shape.half)).sum()
                };
                let (a, b) = (area(&theirs), area(&boxes));
                // The same mesh with a surface whose material is not in these files: the whole one stands.
                let another = (a - b).abs() > 0.1 * a.max(b);
                if b > a {
                    taken.insert((folder.clone(), model.bounds, boxes));
                }
                if another {
                    differ += 1;
                    if differ <= 20 {
                        println!(
                            "of one key, over a tenth apart: {other} ({a:.4}), {folder} ({b:.4})"
                        );
                    }
                }
            }
        }
    }
    let boxes: usize = shapes.values().map(|(_, _, boxes)| boxes.len()).sum();
    let mut file = header(shapes.len() as u32, boxes as u32).to_vec();
    let mut first = 0u32;
    for (key, (_, _, boxes)) in &shapes {
        file.extend(key.to_le_bytes());
        file.extend(first.to_le_bytes());
        file.extend((boxes.len() as u32).to_le_bytes());
        first += boxes.len() as u32;
    }
    for shape in shapes.values().flat_map(|(_, _, boxes)| boxes) {
        let mut record = [0u8; BOX_LEN];
        record[..4].copy_from_slice(&shape.bone.to_le_bytes());
        for (at, value) in shape
            .centre
            .iter()
            .chain(&shape.half)
            .chain([&shape.solid])
            .enumerate()
        {
            record[4 + 4 * at..8 + 4 * at].copy_from_slice(&value.to_le_bytes());
        }
        file.extend(record);
    }
    Shapes::parse(&file).map_err(|error| format!("the file does not read back: {error}"))?;
    let path = arguments.out.join("baked_ao/movers.shapes");
    std::fs::create_dir_all(path.parent().ok_or("no folder")?)?;
    std::fs::write(&path, &file)?;
    let empty = shapes
        .values()
        .filter(|(_, _, boxes)| boxes.is_empty())
        .count();
    let largest = shapes
        .values()
        .flat_map(|(_, _, boxes)| boxes)
        .map(|shape| length(ao_bake::math::Vec3::from_array(shape.half)))
        .fold(0.0, f32::max);
    println!(
        "{}: {} bytes, {} models, {boxes} boxes; {persons} people's (capsules), {without} without bounds, \
         {same} of another's key ({differ} of them another shape), {empty} with nothing solid; largest box {largest:.1} m",
        path.display(),
        file.len(),
        shapes.len(),
    );
    Ok(())
}
