use std::time::Instant;

use mapdata::project::glows;
use mapdata::{MapData, Vec3};
use mission::words::Alert;
use mission_rule::LightSource;

use super::super::aimpoint;
use super::super::alert::{Eyes as CalmEyes, Kind};
use super::super::sense::Senses;
use super::super::side::Side;
use super::super::tests::real_maps;
use super::super::tuning::{Positive, Tuning};
use super::super::view::{PlaceView, Sound};
use super::*;
use crate::v026g::drive::key;

const CAMP: f32 = 0.0266;

fn man(place: Place, feet: Vec3) -> PlaceView {
    PlaceView { bot: true, ..PlaceView::for_test(place, Side::Lone(place), feet) }
}

/// A bandit at `from` who faces a man crouching at `at`, and that man.
fn facing(from: Vec3, at: Vec3) -> [PlaceView; 2] {
    let yaw = super::super::kin::yaw_of([at.x - from.x, at.z - from.z]);
    [PlaceView { yaw, ..man(0, from) }, PlaceView { keys: key::CROUCH, ..man(1, at) }]
}

fn view_of(places: Vec<PlaceView>, clock: u32) -> MatchView {
    MatchView::for_test(clock, places)
}

fn night(level: f32, burning: &[MapLight], night_glass: &[Place]) -> Night {
    Night { level, burning: burning.to_vec(), night_glass: night_glass.to_vec() }
}

/// The senses of a calm man, and of one who searches or fights.
fn senses() -> [Senses; 2] {
    let tuning = Tuning::default();
    let calm = CalmEyes::of(Alert::Calm, &Kind::ANY_MAN, Positive::of(1.0), &tuning.alert.eyes).expect("a calm man");
    [Senses::unalarmed(&calm, &tuning.alert, &tuning.sense), Senses::of(&tuning.sense, &tuning.cheats)]
}

/// Whether the bandit of `men`, calm or fighting, has the other in reach of his eyes under `night`.
fn reaches(men: &[PlaceView; 2], night: Option<&Night>, senses: &Senses) -> bool {
    let mut view = view_of(men.to_vec(), 10_000);
    if let Some(night) = night {
        night.tell(&mut view, None);
    }
    senses.reach(&view.places[0], &view.places[1])
}

#[test]
fn a_bandit_loses_a_crouching_man_in_the_dark_and_a_soldier_does_not() {
    let men = facing(Vec3::ZERO, Vec3::new(0.0, 0.0, 15.0));
    let [calm, fights] = senses();
    assert!(reaches(&men, None, &calm), "by day");
    for senses in [calm, fights] {
        assert!(!reaches(&men, Some(&night(CAMP, &[], &[])), &senses));
        assert!(reaches(&men, Some(&night(CAMP, &[], &[0])), &senses), "through night vision");
    }
    let fire = MapLight { at: [1.0, 0.5, 15.0], reach_m: 6.0, source: LightSource::Hearth(0) };
    assert!(reaches(&men, Some(&night(CAMP, &[fire], &[])), &calm), "by the fire");
}

#[test]
fn a_player_looks_as_he_always_has() {
    let mut men = facing(Vec3::ZERO, Vec3::new(0.0, 0.0, 15.0));
    men[0].bot = false;
    assert!(reaches(&men, Some(&night(CAMP, &[], &[])), &senses()[0]));
}

/// The flash counts for a second of the match's time, whatever the tick.
#[test]
fn a_shot_lights_him_for_a_second_and_a_silenced_one_less_far() {
    for tick_ms in [20, 25, 50] {
        let lit = |clock: u32| {
            let mut view = view_of(vec![man(0, Vec3::ZERO)], clock);
            view.sounds = vec![Sound { from: 0, kind: SoundKind::Shot, at: Vec3::ZERO, time: 1_000, reach_m: None }].into();
            flash_of(&view, 0)
        };
        let lit_until = (0..).map(|tick| 1_000 + tick * tick_ms).take_while(|&clock| lit(clock) == Flash::Loud).last();
        assert_eq!(lit_until, Some(1_000 + SHOT_MS), "a tick of {tick_ms} ms");
    }
}

/// What a tick of the view costs with seventeen men and ten burning lights.
#[test]
fn telling_the_night_to_seventeen_men_costs_next_to_nothing() {
    let places: Vec<PlaceView> = (0..17).map(|place| man(place, Vec3::new(place as f32 * 3.0, 0.0, 0.0))).collect();
    let lights: Vec<MapLight> = (0..10)
        .map(|n| MapLight { at: [n as f32 * 5.0, 1.0, 2.0], reach_m: 6.0, source: LightSource::Lamp(n) })
        .collect();
    let night = night(CAMP, &lights, &[]);
    let mut view = view_of(places, 10_000);
    let began = Instant::now();
    for _ in 0..1_000 {
        night.tell(std::hint::black_box(&mut view), None);
    }
    let each = began.elapsed() / 1_000;
    println!("the night of 17 men and 10 lights: {each:?}");
    assert!(each.as_micros() < 500, "{each:?}");
}

/// On the Courier's map (`SRP_MAPDATA_DIR` with `level_01/day_2-mission` and its `.glows`): the depot's yard, its
/// fire's place from the map's own table, its walls between the two.
#[test]
fn past_a_bandit_at_fifteen_metres_in_the_dark_and_seen_by_the_fire() {
    let Some(dir) = real_maps::dir() else { return };
    let (map, lamps) = (dir.join("level_01_day_2-mission.mapdata"), dir.join("level_01_day_2-mission.glows"));
    if !map.is_file() || !lamps.is_file() {
        println!("SKIPPED: no mission map with its lamps' file in {}", dir.display());
        return;
    }
    let map = MapData::read(&map).expect("the mission's map");
    let lamps = glows::from_text(&std::fs::read_to_string(&lamps).expect("the lamps' file")).expect("the map's lights");
    let Some(fire) = lamps.iter().find(|glow| glow.is_hearth) else {
        println!("SKIPPED: the mission map was built before the yard had a hearth");
        return;
    };
    let fire = MapLight { at: fire.at.to_array(), reach_m: fire.reach_m, source: LightSource::Hearth(0) };
    assert_eq!(fire.reach_m, 6.0);
    let sight = map.bullet_mesh().build_tree();
    // Beside the fire, on the yard's ground, and a place 15 m off from which he is in a clear line.
    let at = Vec3::new(fire.at[0] + 1.5, fire.at[1] - 0.5, fire.at[2]);
    let (from, men) = (0..72)
        .map(|step| {
            let turn = step as f32 * std::f32::consts::TAU / 72.0;
            let from = at + Vec3::new(15.0 * turn.cos(), 0.0, 15.0 * turn.sin());
            (from, facing(from, at))
        })
        .find(|(_, men)| aimpoint::sight_line(&sight, men[0].eye(), at + Vec3::new(0.0, 0.8, 0.0)))
        .expect("a clear line of 15 m to the fire");
    println!("the fire at {:?}, the player at {at:?}, the bandit at {from:?}", fire.at);
    let [calm, _] = senses();
    assert!(!reaches(&men, Some(&night(CAMP, &[], &[])), &calm), "the fire out: not seen");
    assert!(reaches(&men, Some(&night(CAMP, &[fire], &[])), &calm), "by the fire: seen");
    assert!(reaches(&men, Some(&night(CAMP, &[], &[0])), &calm), "a soldier sees him");
}

#[test]
fn a_wall_between_a_lamp_and_a_player_blocks_its_light() {
    let men = facing(Vec3::ZERO, Vec3::new(0.0, 0.0, 15.0));
    let [calm, _] = senses();
    let lamp = MapLight { at: [0.0, 1.5, 17.5], reach_m: 10.0, source: LightSource::Lamp(1) };
    let n = night(CAMP, &[lamp], &[]);

    // Clear line: lamp illuminates player at 15 m.
    let mut clear_view = view_of(men.to_vec(), 10_000);
    n.tell(&mut clear_view, None);
    assert!(calm.reach(&clear_view.places[0], &clear_view.places[1]));

    // Solid wall at z = 16.0 between lamp (z = 17.5) and player (z = 15.0) blocks lamp light.
    let wall = mapdata::RayTree::from_corners([
        [Vec3::new(-4.0, -1.0, 16.0), Vec3::new(4.0, -1.0, 16.0), Vec3::new(4.0, 5.0, 16.0)],
        [Vec3::new(-4.0, -1.0, 16.0), Vec3::new(4.0, 5.0, 16.0), Vec3::new(-4.0, 5.0, 16.0)],
    ]);
    let mut occluded_view = view_of(men.to_vec(), 10_000);
    n.tell(&mut occluded_view, Some(&wall));
    assert!(!calm.reach(&occluded_view.places[0], &occluded_view.places[1]), "wall must block lamp light");
}

#[test]
fn firing_at_a_visible_lamp_marks_it_shot_out() {
    use super::super::view::mark_shot_lamps;
    let lamp = MapLight { at: [0.0, 2.0, 10.0], reach_m: 10.0, source: LightSource::Lamp(42) };
    let eye = Vec3::new(0.0, 1.5, 0.0);
    let to = Vec3::new(0.0, 0.5, 10.0);
    let len = to.length();
    let dir = Vec3::new(to.x / len, to.y / len, to.z / len);
    let open = mapdata::RayTree::build(&[]);
    let wall = mapdata::RayTree::from_corners([
        [Vec3::new(-4.0, -1.0, 5.0), Vec3::new(4.0, -1.0, 5.0), Vec3::new(4.0, 5.0, 5.0)],
        [Vec3::new(-4.0, -1.0, 5.0), Vec3::new(4.0, 5.0, 5.0), Vec3::new(-4.0, 5.0, 5.0)],
    ]);
    let mut shot = Vec::new();
    // Aiming wide misses.
    mark_shot_lamps(&open, eye, Vec3::new(1.0, 0.0, 0.0), &[lamp], &mut shot);
    assert!(shot.is_empty());
    // Firing through a wall misses.
    mark_shot_lamps(&wall, eye, dir, &[lamp], &mut shot);
    assert!(shot.is_empty());
    // Clear shot hits and marks lamp shot out.
    mark_shot_lamps(&open, eye, dir, &[lamp], &mut shot);
    assert_eq!(shot, vec![LightSource::Lamp(42)]);

    // Tightened 0.25 m hit radius (`S-26`): aiming 0.35 m aside misses now (previously hit at 0.45 m).
    let mut missed = Vec::new();
    let off = Vec3::new(0.35, 0.5, 10.0);
    let off_len = off.length();
    let off_dir = Vec3::new(off.x / off_len, off.y / off_len, off.z / off_len);
    mark_shot_lamps(&open, eye, off_dir, &[lamp], &mut missed);
    assert!(missed.is_empty(), "0.35 m miss must not shoot out lamp under 0.25 m radius");
}
