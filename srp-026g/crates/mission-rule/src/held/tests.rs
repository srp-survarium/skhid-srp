use super::*;
use crate::tables::{Character, Point};
use crate::{Act, Alive, Beside, Command, DOWN_MS, Eye, Height, Lens, Look, Member, PointRow, Shot, Stepped, Way};

const PLAYER: usize = 0;
const MATE: usize = 1;
/// A place of the story's.
const BODY: usize = 5;

fn place(at: usize) -> Place {
    Place::new(at as u8).unwrap()
}

fn row(n: u8) -> ShotRow {
    ShotRow::new(n).unwrap()
}

/// Shot 0 stands at a point and looks at one; shot 1 goes with a man and looks at a man.
fn tables() -> Tables {
    let point = Point::at([0.0, 0.0, 0.0], 0.0).unwrap();
    let way = Way::through(&[PointRow::new(0).unwrap()]).unwrap();
    let lens = [Lens::new(45).unwrap(); 2];
    let height = Height::of(1.6).unwrap();
    let standing = Shot { eye: Eye::On(way), look: Look::At(PointRow::new(0).unwrap()), lens, film: Default::default() };
    let with_him = Shot { eye: Eye::By(Beside::of(-3.0, 0.0, height).unwrap()), look: Look::AtMan(height), lens, film: Default::default() };
    let bodies = [place(BODY)].into_iter().collect();
    Tables::of(bodies, &[point], &[Character::default()], &[]).unwrap().with_shots(&[standing, with_him]).unwrap()
}

fn shown(shot: u8, followed: Option<usize>, looked_at: Option<usize>) -> View {
    let men = Men { followed: followed.map(place), looked_at: looked_at.map(place) };
    View { shot: Some(Showing { shot: row(shot), lasts: Lasts::of_ms(4_000).unwrap(), men }), ..View::OWN }
}

/// `command` sent whole at `now`: what its last value did.
fn send(state: &mut State, now: u32, command: Command) -> Stepped {
    let tables = tables();
    command.values().map(|value| state.step(&tables, now, place(PLAYER), value)).last().unwrap()
}

#[test]
fn a_view_comes_as_it_was_sent() {
    for view in [
        View::OWN,
        View::BLACK,
        View::EYES,
        shown(0, None, None),
        shown(1, Some(BODY), Some(19)),
        View { black: true, ..shown(SHOTS - 1, Some(0), None) },
    ] {
        let command = Command::Hold(view);
        assert_eq!(command.values().count(), 6, "the code and five values of six bits");
        assert_eq!(View::of(view.bits()), Some(view));
    }
    assert_eq!(View::of(1 << 1), None, "a shot with no time");
    assert_eq!(View::of(1 << 8), Some(View::EYES), "with no shot, 1 where the time stands: through the eyes");
    assert_eq!(View::of(2 << 8), None, "a time with no shot");
    assert_eq!(ShotRow::new(127), None, "the table has 127 rows");
    assert_eq!(Lasts::of_ms(40), None);
    assert_eq!(Lasts::of_ms(25_600), None);
    assert_eq!(Lasts::of_ms(4_049).map(Lasts::ms), Some(4_000));
}

#[test]
fn the_players_are_held_until_they_go_on_and_what_they_see_has_its_own_beginning() {
    let mut state = State::EMPTY;
    assert_eq!((state.view(), state.harmless()), (None, false));
    send(&mut state, 1_000, Command::Hold(View::BLACK));
    assert_eq!((state.view(), state.harmless(), state.fight_over()), (Some((View::BLACK, 1_000)), true, false));
    assert!(state.holds_still(&tables(), place(PLAYER), 0) && !state.holds_still(&tables(), place(BODY), 0));
    send(&mut state, 2_000, Command::Hold(View::BLACK));
    assert_eq!(state.view(), Some((View::BLACK, 1_000)), "what comes again goes on");
    send(&mut state, 3_000, Command::Hold(shown(0, None, None)));
    assert_eq!(state.view(), Some((shown(0, None, None), 3_000)));
    assert!(
        state.has(Command::Hold(shown(0, None, None)))
            && !state.has(Command::Hold(View::BLACK))
            && !state.has(Command::GoOn)
    );
    assert!(Command::GoOn.replaces(Command::Hold(View::BLACK)) && Command::Hold(View::OWN).replaces(Command::GoOn));
    assert_eq!(State::decode(crate::Layout::NOW, &state.encode()), Some(state), "a game that comes in sees the same");
    send(&mut state, 4_000, Command::GoOn);
    assert_eq!((state.view(), state.harmless(), state.has(Command::GoOn)), (None, false, true));
}

#[test]
fn a_shot_that_the_match_has_not_or_about_other_men_is_refused() {
    let mut state = State::EMPTY;
    let wrong = [
        shown(2, None, None),
        shown(0, Some(1), None),
        shown(0, None, Some(1)),
        shown(1, Some(1), None),
        shown(1, None, Some(1)),
    ];
    for view in wrong {
        assert_eq!(send(&mut state, 1_000, Command::Hold(view)), Stepped::Fault(Fault::NoShot), "{view:?}");
        assert_eq!(state.view(), None);
    }
}

/// A player who is hit dead beside a mate, both with medkits, from the time 1000 on.
fn fallen() -> (State, [Member; PLACES as usize]) {
    let man = Alive { hit_dead: false, feet: [0.0; 3], ahead: [0.0, 1.0], uses: None, room: true, medkit: true };
    let mut members = [Member::Absent; PLACES as usize];
    members[PLAYER] = Member::Alive(Alive { hit_dead: true, ..man });
    members[MATE] = Member::Alive(man);
    let mut state = State::EMPTY;
    state.step_squad(&tables(), 1_000, &members);
    (state, members)
}

#[test]
fn a_fallen_players_time_stands_still_while_he_is_held() {
    let (mut state, members) = fallen();
    send(&mut state, 11_000, Command::Hold(View::BLACK));
    state.gives_up(place(PLAYER));
    let late = state.step_squad(&tables(), 1_000 + DOWN_MS + 1_000, &members);
    assert_eq!(late.act(place(PLAYER)), None, "neither his time nor his key kills");
    send(&mut state, 41_000, Command::GoOn);
    assert_eq!(state.stance(place(PLAYER)), Stance::Down { since: 31_000, help: None });
    let not_yet = state.step_squad(&tables(), 31_000 + DOWN_MS - 50, &members);
    let now = state.step_squad(&tables(), 31_000 + DOWN_MS, &members);
    assert_eq!((not_yet.act(place(PLAYER)), now.act(place(PLAYER))), (None, Some(Act::Die)));
}

#[test]
fn one_who_falls_while_held_has_all_his_time_after() {
    let mut state = State::EMPTY;
    send(&mut state, 500, Command::Hold(View::OWN));
    let (_, members) = fallen();
    state.step_squad(&tables(), 1_000, &members);
    send(&mut state, 9_000, Command::GoOn);
    assert_eq!(state.stance(place(PLAYER)), Stance::Down { since: 9_000, help: None });
}

#[test]
fn a_guarded_body_is_spared_until_no_body_is_guarded_or_the_run_begins_anew() {
    let mut state = State::EMPTY;
    let guard = Command::Guard([place(BODY)].into_iter().collect());
    send(&mut state, 1_000, guard);
    assert_eq!((state.spares(place(BODY)), state.spares(place(MATE)), state.harmless()), (true, false, false));
    assert!(state.has(guard) && !state.has(Command::Guard(crate::Places::NONE)));
    assert_eq!(State::decode(crate::Layout::NOW, &state.encode()), Some(state));
    send(&mut state, 2_000, Command::Guard(crate::Places::NONE));
    assert!(!state.spares(place(BODY)));
    send(&mut state, 3_000, guard);
    send(&mut state, 4_000, Command::Restart { nth: 1, from: PointRow::new(0).unwrap() });
    assert!(!state.spares(place(BODY)));
}
