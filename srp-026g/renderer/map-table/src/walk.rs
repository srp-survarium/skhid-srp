// SPDX-License-Identifier: GPL-3.0-or-later
//! The slow plain way from a project to its triangles, and whether the draw list has the same.
//!
//! What "the same" means, for each placed model at each level of detail:
//!
//! - **The place.** Each number of the model's matrix in the map is within the last bit of a `f32` as large as the
//!   scale of its axis of what the walk works out itself, one turn after another in `f64`. The position is the file's.
//! - **The triangles**, put into the map by that matrix, are the same ones the same number of times. A triangle is its
//!   material's file and its three corners in the file's order; a corner is every bit of its place in the map, of its
//!   normal, tangent, binormal and UV, and of its colour, or that it has none.
//! - What the walk leaves out for want of a stage `g_stage` with a surface is what the builder lists.
//!
//! The walk reads the files with `game-files` as the builder does, and takes nothing else from it: it goes from the
//! placed model to its level, to each surface that the level names, to its material and its mesh, and keeps no table
//! but the files' bytes.

use std::collections::{BTreeSet, HashMap};
use std::fmt;

use anyhow::Context;
use game_files::material::{Layers, Look, Solid};
use game_files::mesh::{Extra, Layout};
use game_files::space::{Map as InMap, Placement};
use game_files::{Asked, Files, Material, Mesh, MeshProperties, Model, Path, Project, StillName};
use scene::Map;
use scene::draws::{Group, Level};
use scene::ids::Id;
use scene::space::{Own, WorldFromOwn};

use crate::files::GameFiles;

#[derive(Default)]
pub struct Walk {
    /// Placed surfaces that a level names, with those without a solid stage, by level.
    placed: [usize; 3],
    /// Of them, with a solid surface.
    solid: [usize; 3],
    triangles: [usize; 3],
    /// Of each placed model, at each level.
    pub by_still: Vec<[usize; 3]>,
    /// Solid ones whose material blends by a weight a vertex and whose mesh has no colour.
    weight_by_uv: [usize; 3],
    /// Solid ones with colours whose material says it is not made for them (`with_static_vertex_color_meshes`).
    not_made_for_colours: [usize; 3],
    /// Where the draw list has something else.
    differences: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Corner {
    place: [u32; 3],
    directions: [[u8; 4]; 3],
    uv: [u32; 2],
    colour: Option<[u8; 4]>,
}

type Triangle<'names> = (&'names str, [Corner; 3]);

/// Files that were read once.
struct Kept<'files> {
    files: &'files mut GameFiles,
    bytes: HashMap<Path, Vec<u8>>,
}

impl Kept<'_> {
    fn read(&mut self, path: &Path) -> anyhow::Result<()> {
        if !self.bytes.contains_key(path) {
            let mut bytes = Vec::new();
            self.files.read(path, &mut bytes)?;
            self.bytes.insert(path.clone(), bytes);
        }
        Ok(())
    }
}

pub fn walk(files: &mut GameFiles, project: &Project<'_>, map: &Map) -> anyhow::Result<Walk> {
    let mut walk = Walk::default();
    let mut kept = Kept {
        files,
        bytes: HashMap::new(),
    };

    // The draw list the other way round: the groups of each placed model.
    let placed = placed(project);
    let mut groups = vec![Vec::<&Group>::new(); placed.len()];
    for group in map.draws().groups() {
        for still in map.draws().rows_of(group) {
            groups[still.row()].push(group);
        }
    }
    if map.stills().models.rows().len() != placed.len() {
        walk.differences
            .push("another number of placed models".to_owned());
    }

    for ((id, world), (name, model, place)) in map.stills().world.iter().zip(&placed) {
        let number = id.row();
        if let Some(entry) = off_place(world, place) {
            walk.differences.push(format!("{name}: {entry}"));
        }
        let mut by_level = [0; 3];
        for level in Level::ALL {
            let surfaces = named(&mut kept, model, level as usize)?;
            let mut wanted = Vec::new();
            for surface in &surfaces {
                walk.placed[level as usize] += 1;
                walk.solid(&kept, surface, world, level as usize, &mut wanted)?;
            }
            let mut drawn = drawn(map, world, &groups[number], level);
            by_level[level as usize] = wanted.len();
            wanted.sort_unstable();
            drawn.sort_unstable();
            if wanted != drawn {
                walk.differences.push(format!(
                    "{name}, {}, {level:?}: {} triangles, {} drawn, {} of them the same",
                    model.model.path(),
                    wanted.len(),
                    drawn.len(),
                    shared(&wanted, &drawn),
                ));
            }
        }
        walk.by_still.push(by_level);
    }
    Ok(walk)
}

/// What a match can place: what stands on the map, then what each station names. With what an error calls it.
fn placed<'project>(
    project: &'project Project<'project>,
) -> Vec<(
    String,
    &'project Asked<StillName<'project>>,
    &'project Placement<InMap>,
)> {
    let mut placed = Vec::new();
    for (number, still) in project.stills.iter().enumerate() {
        placed.push((
            format!("render_visuals[{number}]"),
            &still.model,
            &still.place,
        ));
    }
    for station in &project.rules.stations {
        for id in station.shows.iter().flat_map(|shows| &shows.stills) {
            let still = &project.mode_stills[id.0 as usize];
            placed.push((still.name.to_string(), &still.model, &still.place));
        }
    }
    placed
}

/// The files of a surface.
struct Surface {
    material: Path,
    properties: Path,
    mesh: Path,
}

/// The surfaces that a model shows at a level, and their files read.
fn named(
    kept: &mut Kept<'_>,
    asked: &Asked<StillName<'_>>,
    level: usize,
) -> anyhow::Result<Vec<Surface>> {
    let path = asked.model.path();
    kept.read(&path)?;
    let model = Model::parse(&path, &kept.bytes[&path])?;
    let levels = model.levels()[..=level].iter().rev();
    let shown = levels.into_iter().find(|surfaces| !surfaces.is_empty());
    let surfaces = (shown
        .into_iter()
        .flatten()
        .collect::<BTreeSet<_>>()
        .into_iter())
    .map(|surface| {
        let material = model.material(surface, asked.variant);
        Ok(Surface {
            material: material
                .with_context(|| format!("{surface} of {path} has no material"))?
                .path(),
            properties: asked.model.mesh_properties(surface)?,
            mesh: asked.model.mesh(surface)?,
        })
    })
    .collect::<anyhow::Result<Vec<_>>>()?;
    for surface in &surfaces {
        for path in [&surface.material, &surface.properties, &surface.mesh] {
            kept.read(path)?;
        }
    }
    Ok(surfaces)
}

impl Walk {
    /// Adds the triangles of `surface` to `wanted`, if it is a solid one.
    fn solid<'names>(
        &mut self,
        kept: &Kept<'_>,
        surface: &'names Surface,
        world: &WorldFromOwn,
        level: usize,
        wanted: &mut Vec<Triangle<'names>>,
    ) -> anyhow::Result<()> {
        let material = Material::parse(&surface.material, &kept.bytes[&surface.material])?;
        let Some(Solid {
            look: Look::Surface(look),
            also_for,
            ..
        }) = &material.solid
        else {
            return Ok(());
        };
        let properties = &kept.bytes[&surface.properties];
        let layout = MeshProperties::parse(&surface.properties, properties)?.layout;
        let mesh = Mesh::parse(&surface.mesh, layout, &kept.bytes[&surface.mesh])?;

        let coloured = layout == Layout::StillColoured;
        self.solid[level] += 1;
        self.weight_by_uv[level] += usize::from(!coloured && !matches!(look.layers, Layers::One));
        self.not_made_for_colours[level] += usize::from(coloured && !also_for.coloured);
        self.triangles[level] += mesh.triangles().len();

        let vertices: Vec<_> = (mesh.vertices().iter())
            .map(|vertex| Corner {
                place: put(world, vertex.position.xyz),
                directions: [vertex.normal.0, vertex.tangent.0, vertex.binormal.0],
                uv: vertex.uv.map(f32::to_bits),
                colour: match vertex.extra {
                    Extra::Colour(colour) => Some(colour),
                    Extra::None | Extra::Bones { .. } => None,
                },
            })
            .collect();
        wanted.extend(mesh.triangles().map(|triangle| {
            let corners = triangle.map(|index| vertices[usize::from(index)]);
            (surface.material.as_str(), corners)
        }));
        Ok(())
    }
}

/// The triangles that the draw list has for a placed model at a level.
fn drawn<'map>(
    map: &'map Map,
    world: &WorldFromOwn,
    groups: &[&Group],
    level: Level,
) -> Vec<Triangle<'map>> {
    let geometry = map.geometry();
    let mut triangles = Vec::new();
    for group in groups.iter().filter(|group| group.levels.has(level)) {
        let mesh = geometry.meshes[group.mesh];
        let first = mesh.first_vertex as usize;
        let indices = &geometry.indices[mesh.first_index as usize..][..mesh.index_count as usize];
        let corner = |index: u16| {
            let vertex = first + usize::from(index);
            let ([directions @ .., [a, b, c, d]], _) = geometry.rest[vertex].as_chunks::<4>()
            else {
                unreachable!("16 bytes are four times four");
            };
            Corner {
                place: put(world, geometry.positions[vertex]),
                directions: directions.try_into().expect("four less one are three"),
                uv: [[*a, *b], [*c, *d]].map(|bytes| half(u16::from_le_bytes(bytes)).to_bits()),
                colour: geometry.colours.get(vertex).copied(),
            }
        };
        let name = map.names().materials[group.material].as_str();
        let (corners, _) = indices.as_chunks::<3>();
        triangles.extend(corners.iter().map(|indices| (name, indices.map(corner))));
    }
    triangles
}

/// `+ 0.0` makes one zero of the two.
fn put(world: &WorldFromOwn, own: [f32; 3]) -> [u32; 3] {
    world
        .place(Own(own))
        .0
        .map(|number| (number + 0.0).to_bits())
}

/// A number of 16 bits, by its definition.
fn half(bits: u16) -> f32 {
    let sign = if bits >> 15 == 0 { 1.0 } else { -1.0 };
    let (power, part) = (i32::from(bits >> 10 & 31), f32::from(bits & 1023) / 1024.0);
    match power {
        0 => sign * part * 2.0_f32.powi(-14),
        31 if part == 0.0 => sign * f32::INFINITY,
        31 => f32::NAN,
        power => sign * (1.0 + part) * 2.0_f32.powi(power - 15),
    }
}

/// How many are in both of two sorted lists.
fn shared<T: Ord>(one: &[T], other: &[T]) -> usize {
    let (mut one, mut other, mut both) = (one, other, 0);
    while let ([a, rest_of_one @ ..], [b, rest_of_other @ ..]) = (one, other) {
        match a.cmp(b) {
            std::cmp::Ordering::Less => one = rest_of_one,
            std::cmp::Ordering::Greater => other = rest_of_other,
            std::cmp::Ordering::Equal => {
                (one, other, both) = (rest_of_one, rest_of_other, both + 1)
            }
        }
    }
    both
}

/// The first number of `world` that is off by more than it may be.
fn off_place(world: &WorldFromOwn, place: &Placement<InMap>) -> Option<String> {
    let turns = place.rotation.0.map(|angle| f64::from(angle).sin_cos());
    for axis in 0..3 {
        let scale = f64::from(place.scale.0[axis]);
        let mut at = [0.0; 3];
        at[axis] = scale;
        // About x, then y, then z: each takes the axis before the turned one towards the one after it.
        for (about, (sin, cos)) in turns.into_iter().enumerate() {
            let (one, two) = ((about + 1) % 3, (about + 2) % 3);
            (at[one], at[two]) = (at[one] * cos + at[two] * sin, at[two] * cos - at[one] * sin);
        }
        for (row, wanted) in world.rows().iter().zip(at) {
            let bit = scale.abs() * f64::from(f32::EPSILON);
            if (f64::from(row[axis]) - wanted).abs() > bit {
                return Some(format!("axis {axis} is {}, not {wanted}", row[axis]));
            }
        }
    }
    let moved = world.rows().map(|row| row[3]);
    (moved != place.position.xyz).then(|| format!("at {moved:?}, not {:?}", place.position.xyz))
}

impl Walk {
    pub fn agrees(&self) -> bool {
        self.differences.is_empty()
    }
}

impl fmt::Display for Walk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "a plain walk, at levels 0, 1 and 2")?;
        for (what, counts) in [
            ("placed surfaces", self.placed),
            ("...that are solid", self.solid),
            (
                "...blended by the UV for want of colours",
                self.weight_by_uv,
            ),
            (
                "...with colours their material is not made for",
                self.not_made_for_colours,
            ),
            ("triangles of solid ones", self.triangles),
        ] {
            let [zero, one, two] = counts;
            writeln!(f, "  {zero:>10} {one:>10} {two:>10}  {what}")?;
        }
        for difference in self.differences.iter().take(20) {
            writeln!(f, "  {difference}")?;
        }
        match self.differences.len() {
            0 => write!(f, "  every place and every triangle is the draw list's"),
            count => write!(f, "  {count} DIFFERENCES"),
        }
    }
}
