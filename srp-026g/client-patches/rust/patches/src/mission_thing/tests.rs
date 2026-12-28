use super::*;

const POINT: [f32; 3] = [10.0, 2.0, -5.0];
const NEAR: [f32; 3] = [10.4, 2.0, -5.0];
const AWAY: [f32; 3] = [30.0, 2.0, -5.0];

fn him() -> Place {
    Place::new(2).unwrap()
}

fn other() -> Place {
    Place::new(5).unwrap()
}

fn hands(taken: bool, able: bool) -> Wanted {
    Wanted::Hands { place: him(), taken, able }
}

#[test]
fn a_gift_is_taken_from_where_the_thing_lies() {
    assert_eq!(step(hands(false, true), Is::Lies(AWAY)), Step::Give(him()));
    assert_eq!(step(hands(false, true), Is::Held(him())), Step::Nothing);
    assert_eq!(step(hands(false, true), Is::Carried(him())), Step::Takes(him()));
    assert_eq!(step(hands(true, true), Is::Carried(him())), Step::Nothing);
}

#[test]
fn a_gift_from_nowhere_lies_at_his_feet_first() {
    assert_eq!(step(hands(false, true), Is::Out), Step::LayAtFeet(him()));
}

#[test]
fn what_he_has_taken_and_has_no_more_he_has_let_go() {
    for is in [Is::Lies(NEAR), Is::Out] {
        assert_eq!(step(hands(true, true), is), Step::LetsGo(him()));
    }
}

#[test]
fn one_who_cannot_hold_it_lets_it_go_and_it_leaves_his_hands() {
    for is in [Is::Out, Is::Lies(NEAR), Is::Carried(him())] {
        assert_eq!(step(hands(false, false), is), Step::LetsGo(him()));
    }
    assert_eq!(step(Wanted::Fallen, Is::Carried(him())), Step::PutAway(him()));
    assert_eq!(step(Wanted::Fallen, Is::Lies(AWAY)), Step::Nothing);
}

#[test]
fn whoever_else_has_it_puts_it_away() {
    for wanted in [hands(false, true), hands(true, true), Wanted::Out, Wanted::At(POINT)] {
        for is in [Is::Held(other()), Is::Carried(other())] {
            assert_eq!(step(wanted, is), Step::PutAway(other()), "{wanted:?}");
        }
    }
}

#[test]
fn it_is_laid_at_its_point_and_left_where_it_rolls() {
    assert_eq!(step(Wanted::At(POINT), Is::Out), Step::Lay(POINT));
    assert_eq!(step(Wanted::At(POINT), Is::Lies(AWAY)), Step::Lay(POINT));
    assert_eq!(step(Wanted::At(POINT), Is::Lies(NEAR)), Step::Nothing);
}

#[test]
fn out_of_the_match_it_is_taken_out_of_the_world() {
    assert_eq!(step(Wanted::Out, Is::Lies(NEAR)), Step::TakeOut);
    assert_eq!(step(Wanted::Out, Is::Out), Step::Nothing);
}

#[test]
fn one_that_is_put_on_a_desk_and_drops_beside_it_is_laid_on_it() {
    let [x, y, z] = POINT;
    let beside = [x + 0.8, y - 0.9, z];
    assert_eq!(step(Wanted::At(POINT), Is::Lies(beside)), Step::Lay(POINT));
    for still_there in [[x + 0.8, y - 0.4, z], [x, y + 1.0, z]] {
        assert_eq!(step(Wanted::At(POINT), Is::Lies(still_there)), Step::Nothing, "{still_there:?}: not fallen off");
    }
}
