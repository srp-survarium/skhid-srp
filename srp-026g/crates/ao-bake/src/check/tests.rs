use ao_grid::Layout;
use ao_grid::surface::{BlockEntry, BlockSizes, IndexHeader, Place, Surface};
use binary_config_parser::ConfigValue;
use surface_data::{Drawn, Leaves, SurfaceData};

use super::*;
use crate::math::Vec3;
use crate::packing::pack;

const PROJECT: &str = "level_90/day_4";

/// Files in memory: a game's, or a bake's.
#[derive(Clone, Default)]
struct Held(BTreeMap<String, Vec<u8>>);

impl Files for Held {
    fn read(&mut self, path: &str) -> Result<Option<Vec<u8>>, Error> {
        Ok(self.0.get(path).cloned())
    }
}

fn named<const N: usize>(entries: [(&str, ConfigValue); N]) -> ConfigValue {
    ConfigValue::Named(entries.map(|(key, value)| (key.to_owned(), value)).into())
}

fn text(text: &str) -> ConfigValue {
    ConfigValue::String(text.into())
}

/// A game of one map that places the model `wall`, a single triangle with its last corner at `top`: its archive, and the
/// folder of its surface data.
struct Game(PathBuf, PathBuf);

impl Game {
    fn new(name: &str, top: Vec3) -> Self {
        let mut files = BTreeMap::new();
        let mut config = |path: &str, value: ConfigValue| {
            files.insert(path.to_owned(), value.to_bytes().unwrap());
        };
        let placed = named([
            ("lib_name", text("wall")),
            ("position", ConfigValue::Float3([1.0, 0.0, 2.0])),
        ]);
        config(
            &format!("projects/{PROJECT}/client_project"),
            named([("render_visuals", ConfigValue::Indexed(vec![placed]))]),
        );
        let surfaces = named([("surfaces", ConfigValue::Indexed(vec![text("face")]))]);
        let material = named([("face", named([("material_name", text("brick"))]))]);
        config(
            "models/wall.model/settings",
            named([
                ("lod_hierrarchy", named([("LOD0", surfaces)])),
                ("material_settings", material),
            ]),
        );
        let effect = named([("effect", named([]))]);
        config(
            "material_instances/brick.material",
            named([("material", named([("g_stage", effect)]))]),
        );
        // The game's lists: no mode is played on the map.
        let empty = || ConfigValue::Indexed(Vec::new());
        let match_maker = named([
            ("items_levels_modifiers", empty()),
            ("elo_modifiers", empty()),
            ("slots_weight", empty()),
            ("wait_modifier", ConfigValue::Float(1.0)),
        ]);
        config(
            "gameplay/db_static_dictionaries",
            named([
                ("items_dict", empty()),
                ("items_compatibility", empty()),
                ("categories_dict", empty()),
                ("slots_restrictions", empty()),
                ("factions_dict", empty()),
                ("shop_bundles_dict", empty()),
                ("maps_dict", empty()),
                ("match_levels_dict", empty()),
                ("match_maker_defines", match_maker),
            ]),
        );
        let mut vertices = 3u32.to_le_bytes().to_vec();
        for corner in [Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), top] {
            vertices.extend(corner.array().iter().flat_map(|value| value.to_le_bytes()));
            vertices.extend([128; 16]);
        }
        let mut indices = 3u32.to_le_bytes().to_vec();
        indices.extend([0u16, 1, 2].iter().flat_map(|index| index.to_le_bytes()));
        let mesh = [(3u32, vertices), (4, indices)]
            .into_iter()
            .flat_map(|(kind, body)| {
                let head = [kind, body.len() as u32].map(u32::to_le_bytes).concat();
                [head, body].concat()
            });
        let path = "models/wall.model/render/face/converted_model";
        files.insert(path.to_owned(), mesh.collect());
        let db = std::env::temp_dir().join(format!("ao-bake-check-{}-{name}", std::process::id()));
        std::fs::write(&db, resources_db::write::write(&files).unwrap()).unwrap();
        let face = surface_data::Surface {
            model: "wall".into(),
            surface: "face".into(),
            material: "brick".into(),
            drawn: Drawn::Whole,
            both_sides: false,
            casts: true,
            thin: false,
            leaves: vec![Leaves {
                back: 0.5,
                tint: [1.0; 3],
                ..Leaves::default()
            }],
        };
        let data = SurfaceData {
            surfaces: vec![face],
            ..SurfaceData::default()
        };
        let surfaces = db.with_extension("surfaces");
        std::fs::create_dir_all(&surfaces).unwrap();
        std::fs::write(surfaces.join("level_90.surfaces"), data.bytes()).unwrap();
        Self(db, surfaces)
    }

    fn open(&self) -> Result<Resources, Error> {
        Ok(Resources::open(std::slice::from_ref(&self.0))?.with_surfaces(&self.1))
    }

    /// The faults of the map's bake in `files`.
    fn faults(&self, files: &Held) -> Vec<Fault> {
        let projects = [PROJECT.to_owned()];
        let checked = bakes(&mut files.clone(), || self.open(), &projects, 1).unwrap();
        checked.into_iter().flat_map(|one| one.faults).collect()
    }

    /// A whole bake of the map: its one model's block, of one triangle without texels.
    fn bake(&self) -> (Held, String) {
        let scene = Scene::load(&mut self.open().unwrap(), PROJECT).unwrap();
        let sizes = BlockSizes {
            surfaces: 1,
            triangles: 1,
            charts: 0,
            tiles: 0,
            fine: [4, 4],
            coarse: [4, 4],
        };
        let mut bundle = surface::bundle_header(1).to_vec();
        let offset = bundle.len() as u32;
        bundle.extend(sizes.header([9; 16]).unwrap());
        let one = Surface {
            lod: 0,
            place: 0,
            triangles: 1,
        };
        bundle.extend(one.bytes());
        bundle.extend(surface::BAKED.to_le_bytes());
        bundle.resize(offset as usize + sizes.len().unwrap(), 0);
        let bundle = pack(&bundle);
        let id = bundle_id(&bundle);
        let header = IndexHeader {
            geometry: scene.digest,
            spacing: 0.05,
            step: 8.0,
            near: [[-1.0; 3], [1.0; 3]],
            fine_pages: 1,
            coarse_pages: 1,
            visuals: 1,
            bundles: 1,
            blocks: 1,
            full: 0.25,
            reach: 1.0,
            changes: 0,
        };
        let corner = Place {
            page: 0,
            at: [0, 0],
        };
        let block = BlockEntry {
            visual: 0,
            position: [1.0, 0.0, 2.0],
            bundle: 0,
            offset,
            fine: corner,
            coarse: corner,
            counts: sizes.counts(),
            model: scene.models()[&0].1,
            changes: [0, 0],
        };
        let len = bundle.len() as u32;
        let mut index = header.bytes().to_vec();
        index.extend(BundleEntry { id, len }.bytes());
        index.extend(block.bytes());
        index.extend(surface::occluder_bits(&scene.occludes));
        let mut grids = ao_grid::header(scene.digest).to_vec();
        for _ in ["near", "far"] {
            grids.extend(ao_grid::grid_header(1.0));
            for values in [1, 4] {
                let layout = Layout::new([1; 3], [0.0; 3], 0.5).unwrap();
                let mut layers = Vec::new();
                for _ in 0..values {
                    ao_grid::pack(&[7], |piece| layers.extend_from_slice(piece));
                }
                grids.extend(ao_grid::volume_header(&layout, layers.len() as u32));
                grids.extend(layers);
            }
        }
        let files = [
            (path("aosurf"), index),
            (path("aogrid"), grids),
            (bundle_path(&id), bundle),
        ];
        (Held(files.into()), bundle_path(&id))
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let _ = std::fs::remove_file(self.1.join("level_90.surfaces"));
        let _ = std::fs::remove_dir(&self.1);
    }
}

fn path(kind: &str) -> String {
    format!("baked_ao/{PROJECT}.{kind}")
}

const TOP: Vec3 = Vec3::new(0.0, 3.0, 0.0);

#[test]
fn a_whole_bake_has_no_fault_and_a_map_without_one_was_never_baked() {
    let game = Game::new("whole", TOP);
    assert_eq!(game.faults(&game.bake().0), []);
    assert_eq!(game.faults(&Held::default()), [Fault::NeverBaked]);
}

#[test]
fn a_bake_without_one_of_its_files_is_incomplete() {
    let game = Game::new("incomplete", TOP);
    let (whole, bundle) = game.bake();
    for gone in [path("aosurf"), path("aogrid"), bundle] {
        let mut files = whole.clone();
        files.0.remove(&gone);
        assert_eq!(game.faults(&files), [Fault::Missing(gone)]);
    }
}

#[test]
fn a_damaged_file_and_one_of_another_format_are_told_apart() {
    let game = Game::new("damaged", TOP);
    let (whole, bundle) = game.bake();
    let changed = |path: &str, change: fn(&mut Vec<u8>)| {
        let mut files = whole.clone();
        change(files.0.get_mut(path).unwrap());
        game.faults(&files)
    };
    // A texel's byte: the bundle still parses.
    let texel = |file: &mut Vec<u8>| *file.last_mut().unwrap() ^= 1;
    assert_eq!(changed(&bundle, texel), [Fault::Damaged(bundle.clone())]);
    let short = |file: &mut Vec<u8>| file.truncate(file.len() - 1);
    let old = |file: &mut Vec<u8>| file[8] = 1;
    for (kind, format) in [("aosurf", surface::VERSION), ("aogrid", ao_grid::VERSION)] {
        let path = path(kind);
        let unread = |error| [Fault::Unread(path.clone(), error, format)];
        assert_ne!(changed(&path, short), []);
        assert_eq!(changed(&path, old), unread(ao_grid::Error::Version(1)));
    }
}

#[test]
fn an_index_and_grids_or_a_bundle_of_another_bake_do_not_fit() {
    let game = Game::new("two", TOP);
    let (mut files, bundle) = game.bake();
    let other = Game::new("two-other", Vec3::new(0.0, 4.0, 0.0));
    let grids = other.bake().0.0.remove(&path("aogrid")).unwrap();
    files.0.insert(path("aogrid"), grids);
    // The first word of the block entry's counts: how many surfaces the model has.
    let index = files.0.get_mut(&path("aosurf")).unwrap();
    let entry = surface::INDEX_HEADER_LEN + surface::BUNDLE_ENTRY_LEN;
    let one = 1u32.to_le_bytes();
    let counts = (entry + 24..index.len() - 4)
        .find(|&at| index[at..at + 4] == one)
        .unwrap();
    index[counts] = 2;
    assert_eq!(
        game.faults(&files),
        [Fault::TwoBakes, Fault::OtherBundle(bundle)]
    );
}

#[test]
fn a_model_changed_after_the_bake_is_named() {
    let baked = Game::new("baked", TOP);
    let edited = Game::new("edited", Vec3::new(0.0, 3.5, 0.0));
    assert_eq!(
        edited.faults(&baked.bake().0),
        [Fault::OtherGeometry(["wall".to_owned()].into())]
    );
}
