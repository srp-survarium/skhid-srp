use super::*;

#[test]
fn a_camp_is_at_home_round_the_middle_of_its_places_and_a_little_beyond_them() {
    let home = Home::of(&[Spot::new(0.0, 0.0), Spot::new(20.0, 0.0), Spot::new(10.0, 4.0)]).expect("a camp");
    assert_eq!(home.middle, Spot::new(10.0, 2.0));
    let farthest_m = Spot::new(0.0, 0.0).metres_to(home.middle);
    assert_eq!(home.reach_m, farthest_m + MARGIN_M);
    assert!(home.has(Spot::new(20.0 + MARGIN_M - 1.0, 0.0)));
    assert!(!home.has(Spot::new(53.0, 0.0)));
    assert_eq!(Home::of(&[]), None);
}
