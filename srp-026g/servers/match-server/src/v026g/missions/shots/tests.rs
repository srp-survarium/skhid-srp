use ::mission::map::{Camera as Point, Position};
use ::mission::story::Step;
use ::mission::{Degrees, Mission, Seconds, kept_mission};

use mission_rule::PointRow;

use super::*;

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

fn shot(eye: Eye, look: Option<Spot>) -> Shot {
    Shot { eye, look, zoom: None, lasts: Seconds(4.0), through_black: false, steps: Vec::<Step>::new() }
}

fn cutscene(shots: Vec<Shot>) -> Cutscene {
    Cutscene {
        most: Seconds(20.0),
        always: true,
        mark: None,
        needs: None,
        protect: Vec::new(),
        roles: BTreeMap::new(),
        actors: Vec::new(),
        on_dead: None,
        shots,
        captions_only: Vec::new(),
    }
}

/// The kept mission with two camera points, and one of its characters.
fn mission() -> (Mission, Name) {
    let mut mission = kept_mission();
    for (camera, x, fov) in [("loft", 1.0, Some(Degrees(40.0))), ("yard", 2.0, None)] {
        let position = Position { x, y: 3.0, z: 0.0 };
        mission.map.cameras.insert(name(camera), Point { position, field_of_view: fov });
    }
    let men = mission.cast.men();
    let who = men.iter().find_map(|man| man.character).expect("a character").name.clone();
    (mission, who)
}

#[test]
fn each_shot_of_each_scene_has_a_row_in_the_order_of_the_scenes_names() {
    let (mission, who) = mission();
    let point = mission.map.points.keys().next().unwrap().clone();
    let glide = Eye::Along(vec![name("loft"), name("yard")]);
    let beside = Eye::With { who: who.clone(), side: CamSide::Before, back: None, up: None };
    let cutscenes = BTreeMap::from([
        (name("second"), cutscene(vec![shot(Eye::Close(who.clone()), None)])),
        (name("first"), cutscene(vec![shot(glide, Some(Spot::Point(point))), shot(beside, None)])),
    ]);
    let rows = rows_of(&mission, &cutscenes).expect("rows");
    let [glide, beside, close] = &rows[..] else {
        panic!("{rows:?}");
    };
    // Behind the players' rows and the map's points.
    let way = [name("loft"), name("yard")].map(|camera| super::super::camera_row_at(&mission, &camera).unwrap());
    let points = mission.map.points.keys().map(|point| super::super::row_at(&mission, point).unwrap());
    let last: PointRow = points.max_by_key(|row| row.get()).unwrap();
    assert_eq!(way.map(PointRow::get), [last.get() + 1, last.get() + 2]);
    assert_eq!(glide.eye, mission_rule::Eye::On(Way::through(&way).unwrap()));
    assert_eq!(glide.lens.map(Lens::degrees), [40, 40]);
    assert!(beside.follows_a_man() && beside.looks_at_a_man());
    assert!(close.follows_a_man() && close.looks_at_a_man());

    let men = MenInPlaces::behind(1, &mission.cast);
    let parts = BTreeMap::new();
    let meant = Meant { cast: &mission.cast, parts: &parts, men: &men };
    let shown = view(&cutscenes, &name("second"), Camera::Shot { shot: 0, lasts: Duration::from_secs(4) }, &meant);
    let at = meant.place(&who).expect("he has a place");
    assert_eq!(
        shown,
        View {
            black: false,
            shot: Some(Showing {
                shot: ShotRow::new(2).unwrap(),
                lasts: Lasts::of_ms(4_000).unwrap(),
                men: Men { followed: Some(at), looked_at: Some(at) },
            }),
        }
    );
    let before_it = view(&cutscenes, &name("first"), Camera::Black { next: Some(0) }, &meant);
    assert!(before_it.black && before_it.shot.is_some_and(|shot| shot.shot == ShotRow::new(0).unwrap()));
    assert_eq!(view(&cutscenes, &name("first"), Camera::Own, &meant), View::OWN);
}

#[test]
fn a_shot_of_a_man_who_has_no_place_is_black() {
    let (mission, who) = mission();
    let man = mission.cast.man(&who);
    let cutscenes = BTreeMap::from([(name("first"), cutscene(vec![shot(Eye::Close(who), None)]))]);
    // His place is lent to another.
    let mut men = MenInPlaces::behind(1, &mission.cast);
    let place = men.place_of(man).expect("he had a place");
    men.lend(place, (man + 1) % mission.cast.men().len());
    let parts = BTreeMap::new();
    let meant = Meant { cast: &mission.cast, parts: &parts, men: &men };
    let shown = view(&cutscenes, &name("first"), Camera::Shot { shot: 0, lasts: Duration::from_secs(4) }, &meant);
    assert_eq!(shown, View::BLACK);
}

#[test]
fn a_shot_that_no_row_can_say_is_told_by_its_scene() {
    let (mission, _) = mission();
    let nine = Eye::Along(vec![name("loft"); 9]);
    let cutscenes = BTreeMap::from([(name("long"), cutscene(vec![shot(nine, Some(Spot::Point(name("nowhere"))))]))]);
    assert_eq!(rows_of(&mission, &cutscenes), Err(&name("long")));
}
