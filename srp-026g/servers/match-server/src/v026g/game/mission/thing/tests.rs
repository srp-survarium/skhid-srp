use mission_rule::tables::{Character, Point};
use mission_rule::{PLACES, Place, Tables};

use super::*;

const START: Position = Position {
    x: 4.0,
    y: 0.0,
    z: 2.0,
};
const WHERE_IT_FELL: Position = Position {
    x: 9.0,
    y: 0.0,
    z: 2.0,
};
const MAN: usize = 3;

/// The point where it fell serves as the place that an order names.
fn destination(keeps: bool) -> Destination {
    Destination { row: PointRow::new(1).expect("a row"), at: WHERE_IT_FELL, keeps }
}

fn case() -> CarriedThing {
    CarriedThing {
        name: Name::new("case").expect("a name"),
        starts: (PointRow::new(0).expect("a row"), START),
        moved: None,
        is: ThingAt::Nowhere,
        takes_s: 3.0,
        takes: [None; 2],
        puts: [None; 2],
        delivery: None,
        strikes: false,
        has_fallen: false,
        has_been_held: false,
        told_of: (None, ThingAt::Nowhere),
    }
}

fn hands(place: usize) -> ThingTo {
    let place = Place::of_index(place).expect("a place");
    ThingTo::Hands { place, strikes: false }
}

/// The rule of games that have had these commands.
fn rule_after(commands: &[Command]) -> State {
    let mut rule = State::EMPTY;
    let bodies = (2..PLACES).filter_map(Place::new).collect();
    let tables =
        Tables::of(bodies, &[Point::default()], &[Character::default()], &[]).expect("rows");
    for value in commands.iter().flat_map(|command| command.values()) {
        rule.step(&tables, 0, Place::of_index(0).expect("a place"), value);
    }
    rule
}

#[test]
fn it_is_laid_at_its_point_once_and_is_there_before_any_world() {
    let mut case = case();
    let row = case.starts.0;
    let command = case.lay_out().expect("the first command");
    assert_eq!(
        command,
        Command::Thing(Moved {
            to: ThingTo::Point(row),
            turn: false
        })
    );
    assert_eq!(case.lay_out(), None);
    assert_eq!(case.told().1, ThingAt::Ground(START));
}

#[test]
fn it_is_in_hands_once_the_world_shows_them_taken_and_then_lies_where_it_fell() {
    let mut case = case();
    let laid = case.lay_out().expect("the first command");
    let given = case.command(hands(MAN));
    assert_ne!(laid, given);
    let mut rule = rule_after(&[laid, given]);
    case.seen(&rule, Some(START));
    assert_eq!(
        case.told().1,
        ThingAt::Ground(START),
        "he has not taken it yet"
    );
    rule.takes(Place::of_index(MAN).expect("a place"));
    case.seen(&rule, None);
    assert_eq!(case.told().1, ThingAt::Hands(MAN));
    rule.lets_go(Place::of_index(MAN).expect("a place"));
    case.seen(&rule, Some(WHERE_IT_FELL));
    assert_eq!(case.told().1, ThingAt::Ground(WHERE_IT_FELL));
}

#[test]
fn the_man_takes_it_up_by_his_way_the_first_time_only_and_puts_it_down_for_good() {
    let way = CarryWay::InSteps(vec![Vec3::new(1.0, 0.0, 0.0)]);
    let to = destination(false);
    let (mut case, place) = (case(), Place::of_index(MAN).expect("a place"));
    let task = |case: &CarriedThing| case.carry(MAN, None, || way.clone()).map(|carry| carry.task);
    assert_eq!(task(&case), None, "it is not laid yet");
    let laid = case.lay_out().expect("the first command");
    assert_eq!(
        task(&case),
        Some(CarryTask::Take {
            way: way.clone(),
            at: vec3(START)
        })
    );
    let given = case.done_by(MAN, Some(to)).expect("he is given it");
    assert_eq!(
        (case.holder(), case.done_by(MAN, Some(to))),
        (Some(MAN), None),
        "once"
    );
    let mut rule = rule_after(&[laid, given]);
    rule.takes(place);
    case.seen(&rule, None);
    rule.lets_go(place);
    case.seen(&rule, None);
    assert_eq!(
        (case.holder(), case.done_by(MAN, Some(to))),
        (None, None),
        "it has fallen: nothing to put down"
    );
    case.seen(&rule, Some(WHERE_IT_FELL));
    assert_eq!(
        task(&case),
        Some(CarryTask::Take {
            way: CarryWay::Route(Vec::new()),
            at: vec3(WHERE_IT_FELL)
        })
    );
    let again = case.done_by(MAN, Some(to)).expect("he is given it anew");
    assert_ne!(again, given);
    let mut rule = rule_after(&[laid, given, again]);
    rule.takes(place);
    case.seen(&rule, None);
    assert!(case.done_by(MAN, Some(to)).is_some());
    assert_eq!(
        case.told().1,
        ThingAt::Delivered {
            at: WHERE_IT_FELL,
            by: MAN
        }
    );
    assert_eq!((case.holder(), task(&case)), (None, Some(CarryTask::Stays)));
}

#[test]
fn a_player_is_given_it_where_it_lies_and_puts_it_down_where_it_is_for() {
    let (mut case, other) = (case(), MAN + 1);
    let to = (PointRow::new(1).expect("a row"), WHERE_IT_FELL);
    (case.delivery, case.strikes) = (Some(to), true);
    let laid = case.lay_out().expect("the first command");
    let by = |by, handling| Handled { by, handling };
    assert_eq!(case.handled(&by(MAN, Handling::PutDown)), None, "he has nothing");
    let given = case.handled(&by(MAN, Handling::TakeUp)).expect("he is given it");
    let armed = ThingTo::Hands {
        place: Place::of_index(MAN).expect("a place"),
        strikes: true,
    };
    assert!(matches!(given, Command::Thing(Moved { to, .. }) if to == armed));
    assert_eq!(case.handled(&by(other, Handling::TakeUp)), None, "it is another's");
    let mut rule = rule_after(&[laid, given]);
    rule.takes(Place::of_index(MAN).expect("a place"));
    case.seen(&rule, None);
    assert_eq!(case.handled(&by(other, Handling::PutDown)), None, "not his to put down");
    let put = case.handled(&by(MAN, Handling::PutDown)).expect("it stands there");
    assert!(matches!(put, Command::Thing(Moved { to: ThingTo::Point(row), .. }) if row == to.0));
    assert_eq!(case.told().1, ThingAt::Delivered { at: WHERE_IT_FELL, by: MAN });
    assert_eq!(case.handled(&by(other, Handling::TakeUp)), None, "for good");
}

#[test]
fn a_restart_lays_it_where_it_began_and_gives_it_back_to_whoever_had_it() {
    let men = MenInPlaces::behind(2, &::mission::kept_mission().cast);
    let player = Place::of_index(0).expect("a place");
    let mut case = case();
    let row = case.starts.0;
    let laid = case.lay_out().expect("the first command");
    let taken = case.command(hands(0));
    let mut rule = rule_after(&[laid, taken]);
    rule.takes(player);
    case.seen(&rule, None);
    let kept = case.keep(&men);

    let back = case.put_back(kept);
    assert!(matches!(back, Command::Thing(Moved { to: ThingTo::Point(at), .. }) if at == row), "{back:?}");
    assert_eq!(case.told().1, ThingAt::Ground(START));
    let given = case.give_back(kept, &men);
    assert!(matches!(given, Some(Command::Thing(Moved { to: ThingTo::Hands { place, .. }, .. })) if place == player), "{given:?}");
}

#[test]
fn what_a_man_sets_down_stays_there_and_is_taken_up_again_also_after_a_restart() {
    let men = MenInPlaces::behind(2, &::mission::kept_mission().cast);
    let (to, place) = (destination(true), Place::of_index(MAN).expect("a place"));
    let mut case = case();
    let laid = case.lay_out().expect("the first command");
    let given = case.done_by(MAN, Some(to)).expect("he is given it");
    let mut rule = rule_after(&[laid, given]);
    rule.takes(place);
    case.seen(&rule, None);
    let set = case.done_by(MAN, Some(to)).expect("he sets it down");
    assert!(matches!(set, Command::Thing(Moved { to: ThingTo::Point(row), .. }) if row == to.row));
    let is_set = ThingAt::SetDown(WHERE_IT_FELL);
    // A world from before the command changes nothing.
    case.seen(&rule, Some(START));
    assert_eq!((case.told().1, case.holder()), (is_set, None));
    case.seen(&rule_after(&[laid, given, set]), Some(WHERE_IT_FELL));
    assert_eq!(case.told().1, is_set);
    let task = |case: &CarriedThing, to| case.carry(MAN, to, || CarryWay::Route(Vec::new())).map(|carry| carry.task);
    assert_eq!(task(&case, Some(to)), Some(CarryTask::Stays), "his order is done");
    let take = CarryTask::Take { way: CarryWay::Route(Vec::new()), at: vec3(WHERE_IT_FELL) };
    assert_eq!(task(&case, None), Some(take), "and the next order takes it up");

    let kept = case.keep(&men);
    case.put_back(kept);
    assert_eq!(case.told().1, is_set);
    assert!(case.done_by(MAN, None).is_some(), "he is given it again");
}
