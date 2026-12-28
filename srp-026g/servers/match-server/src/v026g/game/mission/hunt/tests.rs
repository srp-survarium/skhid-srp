use mapdata::Vec3;

use super::Hunting;

const SPOT: Vec3 = Vec3::new(10.0, 0.0, 10.0);
const FAR: Vec3 = Vec3::new(40.0, 0.0, 10.0);
const HOME: Vec3 = Vec3::new(70.0, 0.0, 10.0);

fn begun() -> Hunting {
    Hunting::begins(1_000, Some(1), Some(HOME), SPOT)
}

/// The hunters are told a new place only by what one of them has learnt since: the thing moving is no news to them.
#[test]
fn the_place_moves_only_with_what_a_hunter_learns() {
    assert_eq!(begun().goes_on(Some(1), Some(HOME), None).told.known, SPOT);
    assert_eq!(begun().goes_on(Some(1), Some(HOME), Some((FAR, 900))).told.known, SPOT, "older than the story's word");
    let seen = begun().goes_on(Some(1), Some(HOME), Some((FAR, 2_000)));
    assert_eq!(seen.told.known, FAR);
    assert_eq!(seen.goes_on(Some(1), Some(HOME), Some((SPOT, 1_500))).told.known, FAR, "an older sight");
    let near = seen.goes_on(Some(1), Some(HOME), Some((FAR + Vec3::new(1.0, 0.0, 0.0), 3_000)));
    assert_eq!(near.told, seen.told, "a step or two is no news");
}

/// The case falls and is taken up: who has it changes at once, and the place stays the one they knew.
#[test]
fn a_thing_that_changes_hands_keeps_the_known_place() {
    let dropped = begun().goes_on(None, None, None);
    assert_eq!((dropped.told.holder, dropped.told.known), (None, SPOT));
    let taken = dropped.goes_on(Some(3), Some(HOME), None);
    assert_eq!((taken.told.holder, taken.told.to, taken.told.known), (Some(3), Some(HOME), SPOT));
}
