use super::*;

fn camp() -> Home {
    Home::of(&[Spot::new(0.0, 0.0), Spot::new(20.0, 0.0), Spot::new(10.0, 4.0)], 25.0).expect("a camp")
}

#[test]
fn a_camp_is_at_home_round_the_middle_of_its_places_and_a_little_beyond_them() {
    let home = camp();
    assert_eq!(home.middle, Spot::new(10.0, 2.0));
    let farthest_m = Spot::new(0.0, 0.0).metres_to(home.middle);
    assert_eq!(home.reach_m, farthest_m + MARGIN_M);
    assert!(home.has(Spot::new(20.0 + MARGIN_M - 1.0, 0.0), Out::Stays));
    assert!(!home.has(Spot::new(53.0, 0.0), Out::Stays));
    assert_eq!(Home::of(&[], 25.0), None);
}

#[test]
fn a_sortie_goes_the_authors_distance_beyond_the_edge_and_no_farther() {
    let home = camp();
    let out = |beyond_m: f32| Spot::new(home.middle.x + home.reach_m + beyond_m, home.middle.z);
    assert_eq!([24.9, 25.1].map(|beyond_m| home.has(out(beyond_m), Out::Sortie)), [true, false]);
}

#[test]
fn whose_way_leads_farther_stops_at_the_last_place_to_stand_before_it_first_leaves() {
    let home = camp();
    let place = |beyond_m: f32, stands: bool| {
        let spot = Spot::new(home.middle.x + home.reach_m + beyond_m, home.middle.z);
        (spot, stands.then_some(beyond_m))
    };
    // Past the last place where he can stand it is in the air; the way leaves and comes back.
    let way = [place(0.0, true), place(20.0, true), place(24.0, false), place(30.0, true), place(10.0, true)];
    assert_eq!(home.stops_on(way), Some(20.0));
    assert_eq!(home.stops_on([place(30.0, true)]), None);
}

#[test]
fn a_fight_of_its_own_is_over_a_while_after_the_last_shot_or_sight() {
    for step_ms in [20, 25] {
        let mut fight = OwnFight::default();
        assert!(!fight.is_on(1_000));
        fight.goes_on(1_000);
        let over = (1_000..).step_by(step_ms).find(|&now| !fight.is_on(now));
        assert_eq!(over, Some(1_000 + LOST_AFTER_MS));
        fight.goes_on(30_000);
        assert!(fight.is_on(30_000));
    }
}
