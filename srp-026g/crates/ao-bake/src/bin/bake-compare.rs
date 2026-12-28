//! `bake-compare <folder> <folder> <project>...`: how far apart two bakes of a project are.
//!
//! Both folders are what `ao-bake --out` wrote. Every block's records must be the same; of its images it says how
//! many texels differ, by how much, and how many of those that differ by more than 16 of 255 lie beside another.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use ao_bake::blocks::{bc4_decode, bundle_name};
use ao_grid::surface::{self, Index};
use ao_grid::{Map, Volume};

/// A block's place and its images, decoded: the received share, the blocked parts, the open share by the faces alone.
struct Images {
    records: Vec<u8>,
    planes: [Vec<u8>; 4],
    /// Of the fine and the coarse images.
    widths: [usize; 2],
}

fn decode(data: &[u8], stride: usize, lane: usize, width: usize) -> Vec<u8> {
    let blocks = data.len() / stride;
    let mut out = vec![0; blocks * 16];
    for at in 0..blocks {
        let from = at * stride + lane * 8;
        let texels = bc4_decode(data[from..from + 8].try_into().unwrap());
        let (x, y) = (at % (width / 4) * 4, at / (width / 4) * 4);
        for (index, texel) in texels.into_iter().enumerate() {
            out[(y + index / 4) * width + x + index % 4] = texel;
        }
    }
    out
}

fn unpack(volume: &Volume<'_>) -> Vec<u8> {
    let mut layers = volume.layers();
    let mut layer = vec![0; volume.layer_bytes()];
    let mut out = Vec::new();
    while layers.next_into(&mut layer) {
        out.extend_from_slice(&layer);
    }
    out
}

fn load(folder: &Path, project: &str) -> Result<HashMap<u32, Images>, Box<dyn std::error::Error>> {
    let bytes = std::fs::read(folder.join(format!("baked_ao/{project}.aosurf")))?;
    let index = Index::parse(&bytes).map_err(|error| error.to_string())?;
    let mut bundles: Vec<Vec<u8>> = index
        .bundles()
        .map(|bundle| std::fs::read(folder.join("baked_ao/store").join(bundle_name(&bundle.id))))
        .collect::<Result<_, _>>()?;
    let mut out = HashMap::new();
    for entry in index.blocks() {
        let bundle = &mut bundles[entry.bundle as usize];
        (index.change(&entry, bundle)).map_err(|error| error.to_string())?;
        let block = surface::block_at(bundle, entry.offset).map_err(|error| error.to_string())?;
        let mut records: Vec<u8> = Vec::new();
        for record in block.triangles() {
            records.extend(record.to_le_bytes());
        }
        for words in block
            .charts()
            .map(|chart| chart.words())
            .chain(block.tiles().map(|tile| tile.words()))
        {
            records.extend(words.iter().flat_map(|word| word.to_le_bytes()));
        }
        let widths = [block.sizes.fine[0], block.sizes.coarse[0]].map(usize::from);
        out.insert(
            entry.visual,
            Images {
                records,
                planes: [
                    decode(block.fine, 8, 0, widths[0]),
                    decode(block.blocked, 16, 0, widths[1]),
                    decode(block.blocked, 16, 1, widths[1]),
                    decode(block.open, 8, 0, widths[1]),
                ],
                widths,
            },
        );
        (index.change(&entry, bundle)).map_err(|error| error.to_string())?;
    }
    Ok(out)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [a, b, projects @ ..] = arguments.as_slice() else {
        return Err("bake-compare <folder> <folder> <project>...".into());
    };
    for project in projects {
        let (a_images, b_images) = (load(a.as_ref(), project)?, load(b.as_ref(), project)?);
        if a_images.len() != b_images.len() {
            return Err(format!("{} and {} blocks", a_images.len(), b_images.len()).into());
        }
        let mut other_records = 0;
        let mut worst: Vec<(usize, u32)> = Vec::new();
        println!("{project}: {} blocks", a_images.len());
        for (plane, name) in ["received", "blocked u", "blocked v", "open"]
            .iter()
            .enumerate()
        {
            let (mut texels, mut differ, mut most, mut sum) = (0usize, 0usize, 0u8, 0u64);
            let (mut over_step, mut far, mut beside) = (0usize, 0usize, 0usize);
            for (visual, ours) in &a_images {
                let theirs = b_images.get(visual).ok_or("a block of one bake only")?;
                if ours.records != theirs.records || ours.widths != theirs.widths {
                    other_records += usize::from(plane == 0);
                    continue;
                }
                let width = ours.widths[usize::from(plane > 0)];
                texels += ours.planes[plane].len();
                let mut large: HashSet<usize> = HashSet::new();
                let mut count = 0;
                for (at, (x, y)) in ours.planes[plane]
                    .iter()
                    .zip(&theirs.planes[plane])
                    .enumerate()
                {
                    let apart = x.abs_diff(*y);
                    if apart > 0 {
                        count += 1;
                        most = most.max(apart);
                        sum += u64::from(apart);
                        over_step += usize::from(apart > 2);
                        if apart > 16 {
                            large.insert(at);
                        }
                    }
                }
                differ += count;
                if count > 0 {
                    worst.push((count, *visual));
                }
                far += large.len();
                beside += large
                    .iter()
                    .filter(|&&at| large.contains(&(at + 1)) || large.contains(&(at + width)))
                    .count();
            }
            println!(
                "  {name}: {differ} of {texels} texels differ, {over_step} by more than 2, {far} by more than 16 ({beside} with another beside); most {most}, mean {:.6}",
                sum as f64 / texels.max(1) as f64
            );
        }
        worst.sort_unstable();
        let grids = [a, b].map(|folder| {
            std::fs::read(Path::new(folder).join(format!("baked_ao/{project}.aogrid")))
        });
        let [ours, theirs] = grids;
        let (ours, theirs) = (ours?, theirs?);
        let maps = [&ours, &theirs].map(|bytes| Map::parse(bytes));
        let [Ok(ours), Ok(theirs)] = maps else {
            return Err("a grid does not read".into());
        };
        for (name, ours, theirs) in [
            ("near grid, open", ours.near.open, theirs.near.open),
            (
                "near grid, directed",
                ours.near.directed,
                theirs.near.directed,
            ),
            ("far grid, open", ours.far.open, theirs.far.open),
            ("far grid, directed", ours.far.directed, theirs.far.directed),
        ] {
            if ours.layout != theirs.layout {
                println!("  {name}: other cells");
                continue;
            }
            let (ours, theirs) = (unpack(&ours), unpack(&theirs));
            let apart = || ours.iter().zip(&theirs).map(|(a, b)| a.abs_diff(*b));
            println!(
                "  {name}: {} of {} values differ, {} by more than 2, {} by more than 16; most {}, mean {:.6}",
                apart().filter(|&d| d > 0).count(),
                ours.len(),
                apart().filter(|&d| d > 2).count(),
                apart().filter(|&d| d > 16).count(),
                apart().max().unwrap_or(0),
                apart().map(f64::from).sum::<f64>() / ours.len().max(1) as f64
            );
        }
        println!(
            "  {other_records} blocks with other records; most texels apart (count, visual): {:?}",
            worst.iter().rev().take(6).collect::<Vec<_>>()
        );
    }
    Ok(())
}
