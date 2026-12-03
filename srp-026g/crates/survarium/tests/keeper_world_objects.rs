//! Keeper of the Artifacts' hidden pool (artefact-keeper-1.json) as the server's world validation
//! reads it: on the game data a release builds, every map with a project has the pool's anomaly
//! (no container, 20 of each Keeper kind or 80 Springs for Instagib), the world's artefacts table stays within the
//! core world's 128, and an untouched world of the map's objects passes `srp_validate::world::
//! objects` as an uploaded one is checked.
use survarium::v026g::{game_data, maps};
use srp_validate::world::{Context, Held, Objects, Section};

const KEEPER_POOL: usize = 3 * artefact_carry::keeper::POOL as usize;
const INSTAGIB_POOL: usize = (2 + artefact_carry::keeper::SPRINGS_PER_PLACE) * artefact_carry::keeper::POOL as usize;
/// The core world's artefacts vector, 128 inline entries (+1894Ch).
const CORE_ARTEFACTS: usize = 128;

#[test]
#[ignore = "requires SRP_GAME_DATA: a server-game-data.db that release/build-content made with artefact-keeper-1.json"]
fn every_maps_world_with_the_keeper_pool_passes_the_objects_check() {
    let path = std::env::var_os(game_data::GAME_DATA_ENV).expect("SRP_GAME_DATA");
    game_data::init_from(std::path::Path::new(&path)).unwrap();
    let mut checked = 0;
    for map in maps::all().iter().filter(|map| map.has_project) {
        let objects = map.world_objects;
        let pools = objects
            .anomalies
            .iter()
            .filter(|anomaly| anomaly.artefacts.is_some_and(|a| a.containers == 0 && matches!(a.artefacts.len(), KEEPER_POOL | INSTAGIB_POOL)))
            .count();
        assert!(pools >= 1, "{}: no Keeper pool", map.project);
        assert!(objects.artefacts() <= CORE_ARTEFACTS, "{}: {} artefacts", map.project, objects.artefacts());
        let held = [Held::Grenade, Held::Trap];
        let bytes = maps::untouched_objects(held, objects);
        let objects = Objects { held: &held, map: objects };
        let context = Context {
            time: 0,
            places: 1,
            game_mode: 2,
            batteries: 0,
            respawn_points: None,
            team_2_points: None,
            profiles: None,
            artefacts: None,
            objects: Some(&objects),
            inventory: None,
            dict_ids: None,
            artefact_hunt: None,
            catch_the_battery: None,
        };
        let section = Section { at: 0, bytes: &bytes };
        assert_eq!(srp_validate::world::objects(&section, &context), Ok(()), "{}", map.project);
        checked += 1;
    }
    assert!(checked > 100, "{checked} maps");

    use survarium::v026g::{dictionary::Dictionary, twist::{self, Twist}};
    if Dictionary::shared().item_named("barrett_instagib").is_some() {
        let mut projects = std::collections::BTreeSet::new();
        for map in maps::playable_in(maps::GameMode::FreeForAll) {
            let match_map = maps::MatchMap::of(map.id).unwrap();
            // The first roll that draws Instagib, every later roll 0.
            let instagib = (0..100).find_map(|roll| {
                let mut first = Some(roll);
                let card = twist::draw(match_map, 15, &[], &mut |_| first.take().unwrap_or(0));
                (card.twist() == Some(Twist::Instagib)).then_some(card)
            });
            if let Some(card) = instagib {
                assert_eq!(card.lobby_number(), 17);
                assert_eq!(card.armed().unwrap().gives(), vec![4801]);
                assert_eq!(card.map().instagib_of, Some(map.id));
                assert_eq!(twist::Played::plain(card.match_map()).armed(), card.armed());
                assert_ne!(card.map().project, map.project);
                projects.insert(map.project);
                println!("Instagib FFA map {} {} {}", map.id.get(), map.project, map.config);
            }
        }
        assert!(projects.len() >= 8, "Instagib projects: {projects:?}");
    }
}
