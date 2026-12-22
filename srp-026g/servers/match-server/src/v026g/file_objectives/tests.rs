use binary_config_parser::BinaryConfig;
use serde_json::{Value, json};

use super::*;

/// A project of two containers, two spawners and a station, as the players' data has it: the use boxes among its client objects.
fn project() -> Value {
    let container = |id: i32, team: i32, at: [f32; 3]| {
        json!({
            "position": [90.0, 0.0, 90.0], "team": team, "id": id,
            "visual_geometry": { "position": at },
            "collision_geometries": [{ "name": format!("box{id}") }],
        })
    };
    let use_box = |id: i32, at: [f32; 3]| {
        json!({
            "game_object_type": "collision_geometry", "full_name": format!("box{id}"), "position": at,
            "rotation": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0],
            "meshes": [{ "type": 1, "position": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0] }],
        })
    };
    let spawner = |name: &str, x: f32| {
        json!({ "full_name": name, "position": [x, 0.0, 0.0], "spawned_item": { "position": [x, 0.2, 0.0] }, "layer": "mode_2" })
    };
    json!({
        "levelmap_min": [-100.0, 0.0, -100.0], "levelmap_max": [100.0, 10.0, 100.0], "collision_objects": [],
        "server_objects": {
            "victory_items_containers": [container(0, 1, [-31.0, 2.0, 41.0]), container(1, 0, [71.0, 3.0, 55.0])],
            "victory_item_spawners": [spawner("a", 5.0), spawner("b", 8.0)],
            "victory_item_spawn_points": [
                { "position": [6.0, 0.0, 1.0], "spawners_weight": 3, "attached_objects": { "spawners": [{ "name": "b" }] } },
            ],
        },
        "client_objects": [use_box(0, [-31.0, 2.6, 41.2]), use_box(1, [71.0, 3.6, 55.2])],
    })
}

fn config(project: &Value) -> ConfigValue {
    with_places(ConfigValue::parse(BinaryConfig::parse_json(project).as_bytes()).unwrap())
}

/// The game's data has a place as one value of three numbers; [`BinaryConfig::parse_json`] writes a list of them.
fn with_places(value: ConfigValue) -> ConfigValue {
    match value {
        ConfigValue::Indexed(values) => match values[..] {
            [ConfigValue::Float(x), ConfigValue::Float(y), ConfigValue::Float(z)] => ConfigValue::Float3([x, y, z]),
            _ => ConfigValue::Indexed(values.into_iter().map(with_places).collect()),
        },
        ConfigValue::Named(entries) => ConfigValue::Named(entries.into_iter().map(|(name, value)| (name, with_places(value))).collect()),
        other => other,
    }
}

/// What [`Objectives::agree`] says of a match on `own` whose bots read the file of [`project`].
fn agreed(own: &Value) -> Result<(), String> {
    let source = config(&project());
    let file = MapData::from_config("test/day_2", &source).unwrap();
    let read = |root: &ConfigValue| Objectives::read("test/day_2", root).unwrap();
    read(&config(own)).agree(&read(&source), &file)
}

#[test]
fn a_map_of_the_files_own_objectives_passes() {
    assert_eq!(agreed(&project()), Ok(()));
}

/// Chemical Plant v0.21 on 0.26's file: the two containers stand where the file has them, each under the other's id.
#[test]
fn containers_of_the_other_teams_ids_are_refused() {
    let mut own = project();
    let containers = &mut own["server_objects"]["victory_items_containers"];
    let model = |n: usize| project()["server_objects"]["victory_items_containers"][n]["visual_geometry"].clone();
    containers[0]["team"] = json!(0);
    containers[1]["team"] = json!(1);
    containers[0]["visual_geometry"] = model(1);
    containers[1]["visual_geometry"] = model(0);
    assert_eq!(agreed(&own).unwrap_err(), "container 0 is team 0's, and team 1's in the file");
}

/// School v0.21 on 0.26's file: a container a metre away. And a container, a battery and a station that are not the file's.
#[test]
fn an_objective_elsewhere_or_missing_is_refused() {
    let refused = |edit: &dyn Fn(&mut Value)| {
        let mut own = project();
        edit(&mut own["server_objects"]);
        agreed(&own).unwrap_err()
    };
    let moved = refused(&|own| own["victory_items_containers"][1]["visual_geometry"]["position"] = json!([71.0, 3.0, 56.0]));
    assert_eq!(moved, "container 1 stands 1.00 m from where the file has it");
    let missing = refused(&|own| own["victory_items_containers"][1]["id"] = json!(2));
    assert_eq!(missing, "the file has no container 2");
    let battery = refused(&|own| own["victory_item_spawners"][1]["spawned_item"]["position"] = json!([8.0, 0.2, 2.0]));
    assert_eq!(battery, "the battery of spawner 1 stands 2.00 m from where the file has it");
    let station = refused(&|own| own["victory_item_spawn_points"][0]["position"] = json!([6.0, 0.0, 4.0]));
    assert_eq!(station, "station 0 stands 3.00 m from where the file has it");
    let weight = refused(&|own| own["victory_item_spawn_points"][0]["spawners_weight"] = json!(4));
    assert_eq!(weight, "station 0's weight or spawners are not the file's");
    let fewer = refused(&|own| own["victory_item_spawn_points"] = json!([]));
    assert_eq!(fewer, "0 stations, and 1 in the file");
}

/// A file older than the game data: the container moved in the project itself.
#[test]
fn a_file_of_another_place_of_its_own_project_is_refused() {
    let mut own = project();
    own["server_objects"]["victory_items_containers"][0]["visual_geometry"]["position"] = json!([-31.0, 2.0, 43.0]);
    let own = Objectives::read("test/day_2", &config(&own)).unwrap();
    let file = MapData::from_config("test/day_2", &config(&project())).unwrap();
    assert_eq!(own.agree(&own, &file).unwrap_err(), "container 0 stands 1.80 m from its use box in the file");
}

/// The bots' files (`SRP_MAPDATA_DIR`), with a release's game data (`SRP_GAME_DATA`) read first: a map asked for earlier would be
/// the test archive's.
struct RealFiles(std::path::PathBuf);

impl RealFiles {
    fn of_the_settings() -> Self {
        static READ: std::sync::Once = std::sync::Once::new();
        READ.call_once(|| {
            game_data::init().expect("SRP_GAME_DATA");
        });
        Self(std::env::var_os("SRP_MAPDATA_DIR").expect("SRP_MAPDATA_DIR").into())
    }

    fn of(&self, project: &str) -> MapData {
        MapData::read(&self.0.join(mapdata::format::file_name(project))).unwrap()
    }
}

/// Every offered project with batteries, by the game data of a release (`SRP_GAME_DATA`) and the bots' files of its list
/// (`SRP_MAPDATA_DIR`): the check `srp-build-maps --files` runs.
#[test]
#[ignore = "needs SRP_GAME_DATA and SRP_MAPDATA_DIR (every file of release/bot-data.tsv); run alone"]
fn every_offered_map_with_batteries_has_the_objectives_of_its_file() {
    let files = RealFiles::of_the_settings();
    let (mut checked, mut wrong) = (Vec::new(), Vec::new());
    for source in session::v026g::pvb::bot_projects() {
        match check(source, &files.of(source)) {
            Ok(projects) => checked.extend(projects),
            Err(why) => wrong.push(why),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // 42 of Batteries, with Blackout and Faction Wars on them, and 30 of Timed Batteries.
    assert_eq!(checked.len(), 72);
}

/// School and Chemical Plant v0.21 on the files of 0.26's maps, as they were played until 2026-12-22: refused in all three weathers.
#[test]
#[ignore = "needs SRP_GAME_DATA and SRP_MAPDATA_DIR (every file of release/bot-data.tsv); run alone"]
fn the_v021_maps_do_not_have_the_objectives_of_the_026_files() {
    let files = RealFiles::of_the_settings();
    for (own, file, why) in [
        ("v021d_level_02/day_2", "level_02/day_2", "container 0 stands"),
        ("v021d_level_04/day_2", "level_04/day_2", "container 0 is team 0's, and team 1's in the file"),
    ] {
        let refused = check(own, &files.of(file)).unwrap_err();
        assert_eq!(refused.matches(why).count(), 3, "{own} on {file}: {refused}");
    }
}
