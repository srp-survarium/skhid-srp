// SPDX-License-Identifier: GPL-3.0-or-later
//! What a map has, in numbers.

use std::collections::{BTreeMap, BTreeSet};

use scene::draws::{Group, Level};
use scene::geometry::{Colours, Mesh};
use scene::ids::{Column, DecalId, Id, StillId};
use scene::space::{Facing, WorldFromOwn};
use scene::{Built, Map};

pub fn print(built: &Built) {
    let map = &built.map;
    println!("things");
    for (what, count) in [
        ("placed models", map.stills().models.rows().len()),
        ("models", map.rules().rows().len()),
        ("meshes", map.geometry().meshes.rows().len()),
        ("materials", map.materials().keys.rows().len()),
        ("textures", map.textures().rows().len()),
        ("classes of textures", map.classes().rows().len()),
        ("vertices", map.geometry().positions.len()),
        ("vertices with a colour", map.geometry().colours.len()),
        ("indices", map.geometry().indices.len()),
        ("decals", map.decals().rows.rows().len()),
        ("materials of decals", map.looks().numbers.rows().len()),
    ] {
        println!("  {count:>10}  {what}");
    }

    println!("draws\n     surfaces      draws  triangles  of draws: mirrored, casting, coloured");
    for level in Level::ALL {
        let of_level = |group: &&Group| group.levels.has(level);
        draws(
            map,
            map.draws().groups().iter().filter(of_level),
            &format!("at level {}", level as u8),
        );
    }
    draws(map, map.draws().groups().iter(), "in the whole list");
    let programs: BTreeSet<_> = (map.draws().groups().iter())
        .map(|group| (map.materials().keys[group.material], group.facing))
        .collect();
    println!(
        "  {:>10}  keys and facings, each a pipeline of a pass",
        programs.len()
    );

    println!("bytes by column");
    let mut all = 0;
    for (column, bytes) in columns(map) {
        println!("  {bytes:>10}  {column}");
        all += bytes;
    }
    println!(
        "  {all:>10}  together, {:.2} MiB",
        all as f64 / (1 << 20) as f64
    );

    println!("textures by class: textures, of them sRGB");
    let mut by_class = BTreeMap::<_, (usize, usize)>::new();
    for texture in map.textures().rows() {
        let (all, srgb) = by_class.entry(texture.class).or_default();
        *all += 1;
        *srgb += usize::from(texture.encoding == game_files::texture::Encoding::Srgb);
    }
    let mut by_class: Vec<_> = by_class.into_iter().collect();
    by_class.sort_by_key(|(_, (all, _))| std::cmp::Reverse(*all));
    for (class, (all, srgb)) in by_class {
        let class = map.classes()[class];
        println!(
            "  {all:>10} {srgb:>5}  {:?} {} x {}, {} mips",
            class.format, class.width, class.height, class.mips
        );
    }

    println!("on the map and not in this table");
    for (unseen, count) in built.undrawn.counts() {
        println!("  {count:>10}  {unseen:?}");
    }
    for file in built.undrawn.no_file() {
        println!(
            "  {}: no archive has {} for {:?}, which is off",
            file.material, file.texture, file.part
        );
    }
}

fn draws<'map>(map: &'map Map, groups: impl Iterator<Item = &'map Group>, what: &str) {
    let [mut rows, mut draws, mut triangles] = [0_usize; 3];
    let [mut mirrored, mut casting, mut coloured] = [0_usize; 3];
    for group in groups {
        let count = map.draws().rows_of(group).len();
        rows += count;
        draws += 1;
        triangles += count * map.geometry().meshes[group.mesh].index_count as usize / 3;
        mirrored += usize::from(group.facing == Facing::Mirrored);
        casting += usize::from(group.casts == scene::material::Casts::Shadow);
        coloured += usize::from(group.colours == Colours::Authored);
    }
    println!("  {rows:>10} {draws:>10} {triangles:>10}  {mirrored}, {casting}, {coloured}  {what}");
}

fn columns(map: &Map) -> Vec<(&'static str, usize)> {
    fn bytes<I: Id, T>(column: &Column<I, T>) -> usize {
        size_of_val(column.rows())
    }
    let stills = map.stills();
    let geometry = map.geometry();
    let boxes = stills.boxes.middle.iter().chain(&stills.boxes.half);
    let of_decals = map.decals().boxes.middle.iter();
    let of_decals = of_decals.chain(&map.decals().boxes.half);
    vec![
        ("stills.boxes", boxes.map(bytes::<StillId, f32>).sum()),
        ("stills.models", bytes(&stills.models)),
        ("stills.world", bytes::<_, WorldFromOwn>(&stills.world)),
        ("rules", bytes(map.rules())),
        ("draws.groups", size_of_val(map.draws().groups())),
        ("draws.rows", size_of_val(map.draws().rows())),
        ("decals.boxes", of_decals.map(bytes::<DecalId, f32>).sum()),
        ("decals.rows", bytes(&map.decals().rows)),
        ("decals.looks", bytes(&map.decals().looks)),
        ("looks.numbers", bytes(&map.looks().numbers)),
        ("looks.textures", bytes(&map.looks().textures)),
        ("geometry.meshes", bytes::<_, Mesh>(&geometry.meshes)),
        ("materials.keys", bytes(&map.materials().keys)),
        ("materials.numbers", bytes(&map.materials().numbers)),
        ("materials.textures", bytes(&map.materials().textures)),
        ("materials.casts", bytes(&map.materials().casts)),
        ("textures", bytes(map.textures())),
        ("classes", bytes(map.classes())),
        ("geometry.positions", size_of_val(&*geometry.positions)),
        ("geometry.rest", size_of_val(&*geometry.rest)),
        ("geometry.colours", size_of_val(&*geometry.colours)),
        ("geometry.indices", size_of_val(&*geometry.indices)),
    ]
}

/// A map in a line.
pub fn line(built: &Built) -> String {
    let map = &built.map;
    let mirrored = (map.stills().world.rows().iter())
        .filter(|world| world.facing() == Facing::Mirrored)
        .count();
    let unseen: Vec<_> = (built.undrawn.counts())
        .map(|(unseen, count)| format!("{count} {unseen:?}"))
        .collect();
    let missing: Vec<_> = (built.undrawn.no_file().iter())
        .map(|file| format!("{} of {}", file.texture, file.material))
        .collect();
    format!(
        "{} stills, {mirrored} mirrored, {} decals, {} models, {} meshes, {} materials, {} textures, {} classes, {} draws, {} rows, \
         {:.1} MiB; not there: {}; no file: {missing:?}",
        map.stills().models.rows().len(),
        map.decals().rows.rows().len(),
        map.rules().rows().len(),
        map.geometry().meshes.rows().len(),
        map.materials().keys.rows().len(),
        map.textures().rows().len(),
        map.classes().rows().len(),
        map.draws().groups().len(),
        map.draws().rows().len(),
        columns(map).iter().map(|(_, bytes)| bytes).sum::<usize>() as f64 / (1 << 20) as f64,
        unseen.join(", "),
    )
}
