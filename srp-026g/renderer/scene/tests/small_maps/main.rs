// SPDX-License-Identifier: GPL-3.0-or-later
//! Generated projects of a few models, and what must become of them.

mod plan;

use std::collections::BTreeMap;

use binary_config_parser::ConfigValue::{self, Boolean, Float, Integer, String as Text};
use game_files::Path;
use proptest::prelude::*;
use scene::draws::{Kind, Level};
use scene::geometry::Colours;
use scene::ids::{Bits, Column, Id};
use scene::material::Casts;
use scene::space::{Facing, Own, WorldFromOwn};
use scene::{Built, Changing, Condition, Event, Map, MapError, Station, Unseen, build};
use shaders::sky;
use shaders::surface::{Form, FromRange, Mask, Sides, Slot, SurfaceKey};
use shaders::weather::Over;

use plan::{Archive, Mesh, ObjectKind, Part, Plan, Stages, Still, solid};

fn built(files: &mut Archive) -> Result<Built, MapError> {
    build(files, &Path::new(Plan::PROJECT).expect("a path"))
}

/// A corner with every bit the file has of it.
type Corner = ([u32; 3], [u8; 16], Option<[u8; 4]>);
/// The path of its material and its triangles.
type Shown = (String, Vec<[Corner; 3]>);

/// What each placed model shows at each level, by the plan.
fn planned(plan: &Plan) -> BTreeMap<(usize, Level), Vec<Shown>> {
    let mut all = BTreeMap::new();
    for (number, still) in plan.stills.iter().enumerate() {
        let surfaces = &plan.models[still.model].surfaces;
        for (at, level) in Level::ALL.into_iter().enumerate() {
            let full = (0..=at)
                .rev()
                .find(|&at| surfaces.iter().any(|it| it.levels[at]));
            let mut shown: Vec<Shown> = (surfaces.iter())
                .filter(|surface| full.is_some_and(|at| surface.levels[at]))
                .map(|surface| (surface.materials[still.variant], &plan.meshes[surface.mesh]))
                .filter(|(material, _)| plan.materials[*material].stages != Stages::Water)
                .map(|(material, mesh)| {
                    let corner = |index: u16| {
                        let vertex = usize::from(index);
                        (
                            mesh.places[vertex].map(f32::to_bits),
                            Mesh::rest(vertex),
                            mesh.coloured.then(|| Mesh::colour(vertex)),
                        )
                    };
                    let triangles = mesh.triangles.iter().map(|corners| corners.map(corner));
                    let path = format!("material_instances/m{material}.material");
                    (path, triangles.collect())
                })
                .collect();
            shown.sort();
            all.insert((number, level), shown);
        }
    }
    all
}

/// The same, by the draw list.
fn drawn(map: &Map) -> BTreeMap<(usize, Level), Vec<Shown>> {
    let mut all = BTreeMap::new();
    for still in 0..map.stills().models.rows().len() {
        all.extend(Level::ALL.map(|level| ((still, level), Vec::new())));
    }
    let geometry = map.geometry();
    for group in map.draws().groups() {
        let mesh = geometry.meshes[group.mesh];
        let indices = &geometry.indices[mesh.first_index as usize..][..mesh.index_count as usize];
        let corner = |index: u16| {
            assert!(u32::from(index) < mesh.vertex_count);
            let vertex = mesh.first_vertex as usize + usize::from(index);
            let place = geometry.positions[vertex].map(f32::to_bits);
            let colour = geometry.colours.get(vertex).copied();
            assert_eq!(colour.is_some(), group.colours == Colours::Authored);
            (place, geometry.rest[vertex], colour)
        };
        let (triangles, _) = indices.as_chunks::<3>();
        let triangles: Vec<_> = triangles
            .iter()
            .map(|corners| corners.map(corner))
            .collect();
        let material = map.names().materials[group.material].to_string();
        for still in map.draws().rows_of(group) {
            for level in Level::ALL
                .into_iter()
                .filter(|level| group.levels.has(*level))
            {
                let shown = all.get_mut(&(still.row(), level)).expect("a placed model");
                shown.push((material.clone(), triangles.clone()));
            }
        }
    }
    all.values_mut().for_each(|shown| shown.sort());
    all
}

/// Scaled, turned about one axis after another, moved.
fn put(still: &Still, own: [f64; 3]) -> [f64; 3] {
    let scale = still.scale.map(f64::from);
    let scaled = [own[0] * scale[0], own[1] * scale[1], own[2] * scale[2]];
    let [x, y, z] = turn(still.rotation, scaled);
    let at = still.position.map(f64::from);
    [x + at[0], y + at[1], z + at[2]]
}

/// About x, then y, then z.
fn turn(rotation: [f32; 3], [x, y, z]: [f64; 3]) -> [f64; 3] {
    let [a, b, c] = rotation.map(|angle| f64::from(angle).sin_cos());
    let [x, y, z] = [x, y * a.1 + z * a.0, z * a.1 - y * a.0];
    let [x, y, z] = [x * b.1 - z * b.0, y, x * b.0 + z * b.1];
    [x * c.1 + y * c.0, y * c.1 - x * c.0, z]
}

/// All that a [`Map`]'s documentation promises and the files do not say.
fn keeps_its_word(map: &Map) {
    let draws = map.draws();
    let kinds: Vec<_> = (draws.groups().iter())
        .map(|group| Kind {
            key: map.materials().keys[group.material],
            facing: group.facing,
            material: group.material,
            mesh: group.mesh,
            levels: group.levels,
        })
        .collect();
    assert!(kinds.is_sorted_by(|one, next| one < next), "{kinds:?}");
    let mut end = 0;
    for group in draws.groups() {
        assert_eq!(group.range().start, end);
        assert!(!group.range().is_empty() && draws.rows_of(group).is_sorted());
        end = group.range().end;
    }
    assert_eq!(end as usize, draws.rows().len());
}

/// Of the solid surfaces that a level names.
fn vertices(plan: &Plan, still: &Still) -> Vec<[f32; 3]> {
    let of_model = plan.models[still.model].surfaces.iter();
    let solid = |material: usize| plan.materials[material].stages != Stages::Water;
    of_model
        .filter(|it| it.levels.contains(&true) && solid(it.materials[still.variant]))
        .flat_map(|it| plan.meshes[it.mesh].places.clone())
        .collect()
}

/// A match as plain lists: which lamps are broken, which stations are in play, and where a piece in the air is, by its
/// still.
struct Plain {
    broken: Vec<bool>,
    in_play: Vec<bool>,
    flown: BTreeMap<usize, WorldFromOwn>,
}

impl Plain {
    fn there(&self, part: Part) -> bool {
        match part {
            Part::Always => true,
            Part::Whole(lamp) => !self.broken[lamp],
            Part::Broken(lamp) => self.broken[lamp],
            Part::Loose(_) => false,
            Part::Station(station) => self.in_play[station],
        }
    }

    /// Whether `changing` shows and lights the same.
    fn is(&self, plan: &Plan, map: &Map, changing: &Changing) -> Result<(), TestCaseError> {
        for (still, _) in map.stills().models.iter() {
            let part = plan.stills[still.row()].part;
            prop_assert_eq!(
                changing.there().stills.has(still),
                self.there(part),
                "{:?}",
                still
            );
        }
        let objects = |kind| {
            plan.objects
                .iter()
                .filter(move |object| object.kind == kind)
        };
        let wanted = |kind| {
            objects(kind)
                .map(|object| self.there(object.part))
                .collect::<Vec<_>>()
        };
        fn has<I: Id, T>(bits: &Bits<I>, of: &Column<I, T>) -> Vec<bool> {
            of.iter().map(|(id, _)| bits.has(id)).collect()
        }
        let (there, of) = (changing.there(), map.objects());
        for (kind, has) in [
            (ObjectKind::Light, has(&there.lights, &of.lights)),
            (
                ObjectKind::AmbientLight,
                has(&there.ambient_lights, &of.ambient_lights),
            ),
            (ObjectKind::Moving, has(&there.moving, &of.moving)),
            (ObjectKind::Particle, has(&there.particles, &of.particles)),
            (ObjectKind::Probe, has(&there.probes, &of.probes)),
            (ObjectKind::Wires, has(&there.wires, &of.wires)),
        ] {
            prop_assert_eq!(has, wanted(kind), "{:?}", kind);
        }

        let loose: BTreeMap<_, _> = (changing.loose(map))
            .map(|(piece, placed)| (map.lamps().pieces[piece].still, *placed))
            .collect();
        for (still, world) in map.stills().world.iter() {
            let planned = &plan.stills[still.row()];
            let flies = matches!(planned.part, Part::Loose(lamp) if self.broken[lamp]);
            prop_assert_eq!(loose.contains_key(&still), flies, "{:?}", still);
            let Some(placed) = loose.get(&still) else {
                continue;
            };
            prop_assert_eq!(&placed.world, self.flown.get(&still.row()).unwrap_or(world));
            for own in vertices(plan, planned) {
                let at = placed.world.place(Own(own)).0;
                for axis in 0..3 {
                    let off = (at[axis] - placed.holds.middle[axis]).abs();
                    prop_assert!(off <= placed.holds.half[axis], "{at:?} {placed:?}");
                }
            }
        }
        Ok(())
    }
}

/// What happens, to which one, whether it breaks or comes into play, and where a piece flies.
type Happens = (Happening, usize, bool, [f32; 3]);

#[derive(Clone, Copy, Debug)]
enum Happening {
    Lamp,
    Piece,
    Station,
}

fn happens() -> impl Strategy<Value = Happens> {
    use Happening::{Lamp, Piece, Station};
    let what = prop::sample::select(vec![Lamp, Piece, Station]);
    (what, any::<usize>(), any::<bool>(), any::<[f32; 3]>())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 500, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn every_row_reaches_its_mesh_its_material_and_its_place(plan in plan::plans()) {
        let Built { map, undrawn } = built(&mut plan.archive()).expect("a whole project");
        keeps_its_word(&map);
        prop_assert_eq!(drawn(&map), planned(&plan));

        for group in map.draws().groups() {
            let name = map.names().materials[group.material].to_string();
            let number = name.trim_start_matches("material_instances/m").trim_end_matches(".material");
            let planned = plan.materials[number.parse::<usize>().expect("a number")];
            let materials = map.materials();
            let key = SurfaceKey {
                form: if planned.cut { Form::Cut } else { Form::Whole },
                sides: if planned.two_sided { Sides::Two } else { Sides::One },
            };
            prop_assert_eq!(materials.keys[group.material], key);
            let casts = [group.casts, materials.casts[group.material]];
            prop_assert_eq!(casts, [if planned.casts { Casts::Shadow } else { Casts::NoShadow }; 2]);
            let cut = materials.numbers[group.material].alpha_cut;
            prop_assert_eq!(cut > 0.0, planned.cut);
            let base = materials.textures[group.material][Slot::Base];
            let width = base.map(|base| map.classes()[map.textures()[base].class].width);
            prop_assert_eq!(width, planned.base.map(|base| 4 << base));
            for still in map.draws().rows_of(group) {
                let mirrored = plan.stills[still.row()].scale.iter().product::<f32>() < 0.0;
                prop_assert_eq!(group.facing == Facing::Mirrored, mirrored);
            }
        }

        for ((id, world), still) in map.stills().world.iter().zip(&plan.stills) {
            let holds = map.stills().boxes.of(id);
            for own in vertices(&plan, still) {
                let at = world.place(Own(own)).0;
                let by_hand = put(still, own.map(f64::from));
                for axis in 0..3 {
                    // A thousandth of a millimetre a metre: 900 m away `f32` has steps of 0.06 mm.
                    let far = 1.0 + by_hand[axis].abs() + own.iter().map(|x| x.abs() * 3.0).sum::<f32>() as f64;
                    prop_assert!((f64::from(at[axis]) - by_hand[axis]).abs() < 1e-6 * far, "{at:?} {by_hand:?}");
                    prop_assert!((at[axis] - holds.middle[axis]).abs() <= holds.half[axis], "{at:?} {holds:?}");
                }
            }
        }

        let waters = plan.stills.iter().flat_map(|still| {
            let of_model = plan.models[still.model].surfaces.iter();
            of_model.filter(|it| it.levels.contains(&true)).map(|it| it.materials[still.variant])
        });
        let waters = waters.filter(|&material| plan.materials[material].stages != Stages::Solid).count();
        let listed: Vec<_> = undrawn.counts().filter(|(it, _)| !matches!(it, Unseen::Object(_))).collect();
        let expected = (waters > 0).then_some((Unseen::Effect(scene::Effect::Water), waters as u32));
        prop_assert_eq!(listed, expected.into_iter().collect::<Vec<_>>());
    }

    #[test]
    fn a_decal_lies_where_it_stands_over_those_of_a_lower_priority(plan in plan::plans()) {
        let map = built(&mut plan.archive()).expect("a whole project").map;
        // The highest priority last, and of equal ones the last of the project.
        let painted = |it: &&plan::Decal| it.on_stills && it.depth > 0.01 && it.material < 2;
        let mut left: Vec<_> = plan.decals.iter().filter(painted).collect();
        for (decal, row) in map.decals().rows.iter().collect::<Vec<_>>().into_iter().rev() {
            let highest = left.iter().map(|it| it.priority).max().expect("one is left");
            let last = left.iter().rposition(|it| it.priority == highest).expect("the highest");
            let planned = left.remove(last);
            prop_assert_eq!((row.at, row.width, row.height), (planned.position, planned.width, 1.0));
            let name = &map.names().looks[map.decals().looks[decal]];
            prop_assert_eq!(name.as_str(), format!("material_instances/d{}.material", planned.material));
            let holds = map.decals().boxes.of(decal);
            for corner in 0..8 {
                let [x, y, z] = [0, 1, 2].map(|bit| f64::from(corner >> bit & 1));
                let width = f64::from(planned.width);
                let ahead = 0.01 + z * (f64::from(planned.depth) - 0.01);
                let at = turn(planned.rotation, [(x - 0.5) * width, y - 0.5, ahead]);
                for axis in 0..3 {
                    let at = at[axis] + f64::from(planned.position[axis]);
                    let off = (at - f64::from(holds.middle[axis])).abs();
                    prop_assert!(off <= f64::from(holds.half[axis]) + 1e-3, "{planned:?} {holds:?}");
                }
            }
        }
        prop_assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn a_place_has_the_narrower_probe_first_and_each_has_its_own_cube(plan in plan::plans()) {
        let map = built(&mut plan.archive()).expect("a whole project").map;
        let ambient = map.ambient();
        // A probe is the wider the later it stands in the project, and no two are as wide.
        let numbers = plan.objects.iter().enumerate().filter(|(_, it)| it.kind == ObjectKind::Probe);
        let numbers: Vec<_> = numbers.map(|(number, _)| number).collect();
        prop_assert_eq!(ambient.probes.rows().len(), numbers.len());
        for (row, number) in ambient.probes.rows().iter().zip(numbers) {
            let cube = &ambient.cubes.files.rows()[row.cube as usize];
            let file = format!("textures/{}.dds", Plan::cube(number));
            prop_assert_eq!(cube.sharp.as_str(), file);
            prop_assert_eq!(ambient.cubes.side >> row.first_mip as u32, cube.side);
        }
        for cell in &ambient.cells.rows {
            let [probes, lights, ..] = cell.counts.to_le_bytes().map(usize::from);
            let entries = &ambient.cells.entries[cell.first as usize..][..probes + lights];
            let (probes, lights) = entries.split_at(probes);
            prop_assert!(probes.is_sorted() && lights.is_sorted(), "{:?}", entries);
        }
    }

    #[test]
    fn an_event_changes_what_its_lamp_or_station_has_and_nothing_else(
        plan in plan::plans(),
        events in prop::collection::vec(happens(), 0..12),
    ) {
        let map = built(&mut plan.archive()).expect("a whole project").map;
        let mut changing = Changing::at_first(&map);
        let mut plain = Plain {
            broken: vec![false; plan.lamps],
            in_play: vec![false; plan.stations],
            flown: BTreeMap::new(),
        };
        plain.is(&plan, &map, &changing)?;
        let pieces = map.lamps().pieces.rows().len();
        for (what, which, does, to) in events {
            match what {
                Happening::Lamp => {
                    let Some(id) = map.lamps().lamps.id(which % plan.lamps.max(1)) else { continue };
                    let condition = if does { Condition::Broken } else { Condition::Whole };
                    changing.apply(&map, Event::Lamp(id, condition)).expect("a lamp turns either way");
                    if !does {
                        plain.flown.retain(|still, _| plan.stills[*still].part != Part::Loose(id.row()));
                    }
                    plain.broken[id.row()] = does;
                }
                Happening::Piece => {
                    let Some(piece) = map.lamps().pieces.id(which % pieces.max(1)) else { continue };
                    let still = map.lamps().pieces[piece].still.row();
                    let Part::Loose(lamp) = plan.stills[still].part else { panic!("no piece") };
                    let [x, y, z] = to.map(|to| to % 1000.0);
                    let turned = [[0.0, 0.0, 1.0, x], [0.0, 1.0, 0.0, y], [-1.0, 0.0, 0.0, z]];
                    let Some(world) = WorldFromOwn::new(turned) else { continue };
                    let before = changing.clone();
                    let done = changing.apply(&map, Event::Piece(piece, world));
                    prop_assert_eq!(done.is_ok(), plain.broken[lamp]);
                    if done.is_ok() {
                        plain.flown.insert(still, world);
                    } else {
                        prop_assert_eq!(&before, &changing);
                    }
                }
                Happening::Station => {
                    let Some(id) = map.stations().id(which % plan.stations.max(1)) else { continue };
                    let station = if does { Station::InPlay } else { Station::Away };
                    changing.apply(&map, Event::Station(id, station)).expect("a station comes and goes");
                    plain.in_play[id.row()] = does;
                }
            }
            plain.is(&plan, &map, &changing)?;
        }
        if !plain.broken.iter().chain(&plain.in_play).any(|changed| *changed) {
            prop_assert_eq!(changing, Changing::at_first(&map));
        }
    }
}

/// One triangle in one material at `rotation`.
fn single(rotation: [f32; 3]) -> Plan {
    Plan {
        materials: vec![plan::Material {
            stages: Stages::Solid,
            two_sided: false,
            casts: true,
            cut: false,
            base: Some(0),
        }],
        meshes: vec![Mesh {
            coloured: false,
            places: vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            triangles: vec![[0, 1, 2]],
        }],
        models: vec![plan::Model {
            surfaces: vec![plan::Surface {
                mesh: 0,
                materials: [0, 0],
                levels: [true, false, false],
            }],
        }],
        stills: vec![Still {
            model: 0,
            variant: 0,
            position: [10.0, 20.0, 30.0],
            rotation,
            scale: [1.0, 2.0, 3.0],
            part: Part::Always,
        }],
        objects: Vec::new(),
        decals: Vec::new(),
        lamps: 0,
        stations: 0,
    }
}

#[test]
fn a_model_is_scaled_then_turned_about_x_then_y_then_z() {
    let quarter = std::f32::consts::FRAC_PI_2;
    let ends = |rotation| {
        let map = built(&mut single(rotation).archive())
            .expect("a whole project")
            .map;
        let (_, world) = map.stills().world.iter().next().expect("one model");
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|own| {
            let at = world.place(Own(own)).0;
            [at[0] - 10.0, at[1] - 20.0, at[2] - 30.0].map(|far| (far * 1e4).round() / 1e4 + 0.0)
        })
    };
    assert_eq!(
        ends([0.0; 3]),
        [[1.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 3.0]]
    );
    // A quarter turn takes y to -z and z to y.
    assert_eq!(
        ends([quarter, 0.0, 0.0]),
        [[1.0, 0.0, 0.0], [0.0, 0.0, -2.0], [0.0, 3.0, 0.0]]
    );
    // x to z and z to -x.
    assert_eq!(
        ends([0.0, quarter, 0.0]),
        [[0.0, 0.0, 1.0], [0.0, 2.0, 0.0], [-3.0, 0.0, 0.0]]
    );
    // x to -y and y to x.
    assert_eq!(
        ends([0.0, 0.0, quarter]),
        [[0.0, -1.0, 0.0], [2.0, 0.0, 0.0], [0.0, 0.0, 3.0]]
    );
    // First about x, so y goes to -z and from there to x.
    assert_eq!(ends([quarter, quarter, 0.0])[1], [2.0, 0.0, 0.0]);
}

#[test]
fn what_a_material_says_is_light_and_ids() {
    let mut files = single([0.0; 3]).archive();
    let changes = [
        ("use_emissive", Boolean(true)),
        ("use_emissive_map", Boolean(false)),
        ("use_emissive_flickering", Boolean(false)),
        ("constant_emissive", plan::white(0.5)),
        ("constant_emissive_multiplier", Float(8.0)),
        // Neither is in an archive, and only the heights are needed.
        ("use_tfresnel", Boolean(true)),
        ("texture_fresnel", Text("nowhere".into())),
        ("constant_fresnel_min", Float(0.04)),
        ("constant_fresnel_max", Float(0.04)),
        ("use_parallax", Boolean(true)),
        ("texture_bump", Text("nowhere".into())),
        ("constant_parallax_scale", Float(1.0)),
        ("vertex_blend_technique", Integer(2)),
        ("use_tiled_vertex_blended_mask", Boolean(false)),
        ("constant_vertex_blended_falloff", Float(1.0)),
        ("constant_vertex_blended_strength", Float(2.0)),
    ];
    files
        .0
        .insert("material_instances/m0.material".into(), solid(&changes));
    let Built { map, undrawn } = built(&mut files).expect("a whole project");
    let materials = map.materials();
    let ([key], [numbers], [textures]) = (
        materials.keys.rows(),
        materials.numbers.rows(),
        materials.textures.rows(),
    ) else {
        panic!("one material");
    };
    // 0.5 to the 2.2 is 0.21764.
    let near = |light: f32, wanted: f32| (light - wanted).abs() < 1e-5 * wanted;
    let [red, green, blue] = numbers.base.shares();
    assert!(near(red, 0.217_638) && green == 1.0 && blue == 0.0);
    assert!(near(numbers.specular_scale, 0.435_275));
    let [red, ..] = numbers.emission.shares();
    assert!(near(red, 1.741_101), "{red}");
    assert_eq!(numbers.fresnel, FromRange::same(0.04));
    assert_eq!((numbers.mask, numbers.weight_strength), (Mask::Alpha, 2.0));
    assert_eq!(key.form, Form::Torn);
    assert!(textures.iter().all(|(_, texture)| texture.is_none()));
    let [missing] = undrawn.no_file() else {
        panic!("{undrawn:?}");
    };
    assert_eq!(
        (missing.part, missing.texture.as_str()),
        (scene::Part::Relief, "textures/nowhere.dds")
    );
    assert_eq!(undrawn.counts().count(), 0, "{undrawn:?}");
}

#[test]
fn a_weather_brings_its_sun_its_layers_and_what_it_leaves_out_of_the_picture() {
    let whole = single([0.0; 3]);
    let clouds = plan::environment(&[
        ("sun_position_azimut", Float(90.0)),
        ("sun_angle", Float(30.0)),
        ("use_sky_clouds", Boolean(true)),
        ("sharpen_amount", Float(3.0)),
        ("vignette_effect_power", Float(0.1)),
    ]);
    let Built { map, .. } = built(&mut whole.archive_under(&[clouds])).expect("a whole project");
    let (weather, names) = (map.weather(), map.names());
    // Its light goes along z and down.
    let wanted = [0.0, 0.5, -0.866_025_4];
    let off = weather.row.to_sun.iter().zip(wanted);
    assert!(
        off.clone().all(|(is, wanted)| (is - wanted).abs() < 1e-6),
        "{off:?}"
    );
    let layers = [&weather.row.stratosphere, &weather.row.clouds].map(|layer| layer.over);
    assert_eq!(layers, [Over::Nothing, Over::Covers]);
    let texture = weather.textures[sky::Slot::Clouds].expect("the layer has one");
    assert_eq!(names.textures[texture].as_str(), "textures/t1.dds");
    assert_eq!(weather.textures[sky::Slot::Stratosphere], None);
    // The sharpening is switched off, and so little of a vignette is none.
    assert_eq!((weather.sharpen, weather.finish.vignette), (1.0, 0.0));

    let refused = |weathers: &[ConfigValue]| {
        let built = built(&mut whole.archive_under(weathers));
        built.map(|_| ()).expect_err("no weather").to_string()
    };
    let one = plan::environment(&[]);
    let project = Plan::PROJECT;
    let not_one = format!("{project}: it does not have one `environment`");
    assert_eq!(refused(&[]), not_one);
    assert_eq!(refused(&[one.clone(), one]), not_one);
    let graded = plan::environment(&[("use_color_grading_texture", Boolean(true))]);
    assert_eq!(
        refused(&[graded]),
        "textures/t0.dds grades colours, and is no cube of 16 with 8 bits a colour"
    );
}

#[test]
fn what_cannot_be_in_a_map_is_refused_by_name() {
    let whole = single([0.0; 3]);
    let error = |plan: &Plan, change: &dyn Fn(&mut Archive)| {
        let mut files = plan.archive();
        change(&mut files);
        built(&mut files)
            .map(|_| ())
            .expect_err("a fault")
            .to_string()
    };
    let without = |path: &'static str| {
        error(&whole, &move |files| {
            files.0.remove(path).expect("it was there");
        })
    };
    let mesh = "models/model0.model/render/s0/converted_model";
    assert_eq!(without(mesh), format!("{mesh}: no archive has it"));
    assert_eq!(
        without("textures/t0.dds"),
        "material_instances/m0.material names textures/t0.dds, and no archive has it"
    );
    assert_eq!(
        without("material_instances/m0.material"),
        "models/model0.model/settings names material_instances/m0.material, and no archive has it"
    );
    let cube = error(&whole, &|files| {
        files
            .0
            .insert("textures/t0.dds".into(), plan::dds(4, 0xFE00));
    });
    assert_eq!(
        cube,
        "material_instances/m0.material: textures/t0.dds for t_base is no flat picture"
    );

    let dark = error(&whole, &|files| {
        let glow = [
            ("use_emissive", Boolean(true)),
            ("use_emissive_map", Boolean(false)),
            ("use_emissive_flickering", Boolean(false)),
            ("constant_emissive", plan::white(1.0)),
            ("constant_emissive_multiplier", Float(-2.0)),
        ];
        files
            .0
            .insert("material_instances/m0.material".into(), solid(&glow));
    });
    assert!(
        dark.starts_with("material_instances/m0.material: a colour whose light is [-2.0, "),
        "{dark}"
    );

    let mut flat = whole.clone();
    flat.stills[0].scale[1] = 0.0;
    assert_eq!(
        error(&flat, &|_| ()),
        "projects/small/client_project: render_visuals[0], models/model0.model/settings, has a scale of 0"
    );
    let mut far = whole.clone();
    far.meshes[0].places[1][2] = f32::INFINITY;
    assert_eq!(
        error(&far, &|_| ()),
        format!("{mesh}: vertex 1 is at no finite place")
    );
    let mut other_set = whole.clone();
    other_set.stills[0].variant = 2;
    assert_eq!(
        error(&other_set, &|_| ()),
        "models/model0.model/settings: its materials 2 have none for the surface `s0`"
    );
}
