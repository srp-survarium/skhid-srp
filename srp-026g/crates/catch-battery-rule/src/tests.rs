extern crate std;

use crate::*;

const PLACES_AT: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [0.0, 0.0, 100.0]];

fn params() -> Params {
    let raw = RawParams { seconds_to_win: 120, victory_items_count: 3, players_per_battery: 6, return_after_s: 60 };
    Params::new(raw, RawItem { usable_radius: 0.3, drop_lift: 0.13 }, &PLACES_AT).unwrap()
}

fn place(raw: u8) -> Place {
    Place::new(raw).unwrap()
}

fn at(x: f32, z: f32) -> Position {
    Position::from_metres([x, 0.0, z]).unwrap()
}

/// A step in play at `now` with `players` places living far from every place of the map.
fn tick(now: u32, players: usize) -> Event {
    let mut living = [None; PLACES];
    for (index, feet) in living.iter_mut().enumerate().take(players) {
        *feet = Some(at(5000.0 + index as f32, 5000.0));
    }
    Event::Tick(Tick { now: Time::from_ms(now), dt: 50, play: Play::Playing, players, seed: 7, living, fallen: [None; PLACES] })
}

fn lying_at(rule: &Rule, artefact: u8) -> Position {
    match rule.artefact(artefact) {
        Some(Artefact::Lying { at, .. }) => at,
        other => panic!("artefact {artefact} is {other:?}"),
    }
}

fn bytes(rule: &Rule) -> ([u8; 256], usize) {
    let mut out = [0u8; 256];
    let mut len = 0;
    let mut put = |field: Field| {
        let mut write = |b: &[u8]| {
            out[len..len + b.len()].copy_from_slice(b);
            len += b.len();
        };
        match field.value {
            Value::U8(v) => write(&[v]),
            Value::U16(v) => write(&v.to_le_bytes()),
            Value::U32(v) => write(&v.to_le_bytes()),
        }
    };
    rule.fields(&mut put);
    let size = len as u16;
    out[len..len + 2].copy_from_slice(&size.to_le_bytes());
    (out, len + 2)
}

#[test]
fn the_start_puts_the_artefacts_the_players_want() {
    let mut rule = Rule::NEW;
    let actions = rule.step(&params(), tick(1000, 13));
    assert_eq!(rule.artefacts().len(), 3);
    assert_eq!(actions.iter().filter(|a| matches!(a, Action::Appeared { .. })).count(), 3);
    let mut two = Rule::NEW;
    two.step(&params(), tick(1000, 7));
    assert_eq!(two.artefacts().len(), 2);
    let mut before = Rule::NEW;
    let Event::Tick(mut waiting) = tick(1000, 15) else { unreachable!() };
    waiting.play = Play::Before;
    assert_eq!(before.step(&params(), Event::Tick(waiting)).iter().count(), 0);
    assert_eq!(before.artefacts().len(), 0);
}

#[test]
fn three_artefacts_lie_at_three_places() {
    let mut rule = Rule::NEW;
    rule.step(&params(), tick(0, 13));
    let mut seen = [lying_at(&rule, 0), lying_at(&rule, 1), lying_at(&rule, 2)].map(|at| at.mm());
    seen.sort();
    let mut places = PLACES_AT.map(|metres| Position::from_metres(metres).unwrap().mm());
    places.sort();
    assert_eq!(seen, places, "each one at a place no other lies within 20 m of");
}

#[test]
fn a_take_and_a_carrier_holds_to_the_goal_scoring_every_ten_seconds() {
    let mut rule = Rule::NEW;
    rule.step(&params(), tick(0, 2));
    let taken = rule.step(&params(), Event::Take { place: place(1), artefact: 0 });
    assert_eq!(taken.iter().next(), Some(Action::Taken { artefact: 0, by: place(1) }));
    assert_eq!(rule.carried_by(place(1)), Some(0));
    // A second take by the carrier, or of a carried artefact, is nothing.
    assert_eq!(rule.step(&params(), Event::Take { place: place(0), artefact: 0 }).iter().count(), 0);
    let mut marks = 0;
    for step in 1..=2600u32 {
        let actions = rule.step(&params(), tick(step * 50, 2));
        marks += actions.iter().map(|a| if let Action::Score { marks, .. } = a { u32::from(marks) } else { 0 }).sum::<u32>();
    }
    assert_eq!(rule.held(1).ms(), 120_000);
    assert_eq!(marks, 12);
    assert!(rule.reached(params().limits()));
    assert_eq!(rule.winners(), 1 << 1);
}

#[test]
fn a_drop_lies_over_the_ground_and_a_fallen_carrier_drops_it() {
    let mut rule = Rule::NEW;
    rule.step(&params(), tick(0, 2));
    rule.step(&params(), Event::Take { place: place(0), artefact: 0 });
    let ground = at(10.0, 10.0);
    let dropped = rule.step(&params(), Event::Drop { place: place(0), ground, now: Time::from_ms(500) });
    assert_eq!(dropped.iter().next(), Some(Action::Dropped { artefact: 0 }));
    assert_eq!(lying_at(&rule, 0).mm(), [10_000, 130, 10_000]);
    assert_eq!(rule.return_left(&params(), 0, Time::from_ms(10_500)), Some(50_000));
    // Taken again, its carrier dies: it lies over the ground under him.
    rule.step(&params(), Event::Take { place: place(1), artefact: 0 });
    let Event::Tick(mut step) = tick(1000, 2) else { unreachable!() };
    step.living[1] = None;
    step.fallen[1] = Some(at(20.0, 20.0));
    let actions = rule.step(&params(), Event::Tick(step));
    assert_eq!(actions.iter().next(), Some(Action::Dropped { artefact: 0 }));
    assert_eq!(lying_at(&rule, 0).mm(), [20_000, 130, 20_000]);
    // A carrier gone from the world: it appears at a place of the map.
    rule.step(&params(), Event::Take { place: place(1), artefact: 0 });
    let Event::Tick(mut gone) = tick(1050, 2) else { unreachable!() };
    gone.living[1] = None;
    rule.step(&params(), Event::Tick(gone));
    assert!(params().spawners().contains(&lying_at(&rule, 0)));
}

#[test]
fn an_artefact_untouched_for_a_minute_returns_elsewhere() {
    let mut rule = Rule::NEW;
    rule.step(&params(), tick(0, 2));
    let first = lying_at(&rule, 0);
    let late = rule.step(&params(), tick(60_000, 2));
    assert_eq!(late.iter().next(), Some(Action::Appeared { artefact: 0 }));
    assert_ne!(lying_at(&rule, 0), first, "not where it lay");
    assert_eq!(rule.step(&params(), tick(119_000, 2)).iter().count(), 0);
}

#[test]
fn the_wire_reads_back_what_it_wrote() {
    let mut rule = Rule::NEW;
    rule.step(&params(), tick(0, 9));
    rule.step(&params(), Event::Take { place: place(4), artefact: 1 });
    rule.step(&params(), tick(50, 9));
    let (out, len) = bytes(&rule);
    let mut section = [0u8; 300];
    section[..5].copy_from_slice(&[1, 2, 3, 4, 5]);
    section[5..5 + len].copy_from_slice(&out[..len]);
    let back = Rule::read_back(params().limits(), &section[..5 + len]).unwrap();
    assert_eq!((back.at, back.rule), (5, rule));
    // One lying artefact (17 bytes), one carried (2), the count and the held times, the size.
    assert_eq!(len, 1 + 17 + 2 + 80 + 2);
    let one = Limits::new(120, 1).unwrap();
    assert_eq!(Rule::read_back(one, &out[..len]), Err(WireError::Artefacts));
    let mut twice = out;
    // The lying one made a second carrier of place 4.
    twice[1..3].copy_from_slice(&[1, 4]);
    let shorter = [&twice[..3], &twice[18..len - 2]].concat();
    assert_eq!(Rule::read_head(params().limits(), &shorter).map(|_| ()), Err(WireError::Carrier));
}

#[test]
fn a_place_with_nobody_near_is_drawn() {
    let points = [at(0.0, 0.0), at(100.0, 0.0)];
    for now in 0..50 {
        assert_eq!(choose(&points, &[at(5.0, 0.0)], 7, Time::from_ms(now * 50), 0), Some(1));
    }
    assert!(choose(&points, &[at(0.0, 0.0), at(100.0, 0.0)], 7, Time::from_ms(0), 0).is_some());
    assert_eq!(choose(&[], &[], 7, Time::from_ms(0), 0), None);
}

#[test]
fn the_take_is_artifact_hunts() {
    let params = params();
    let lying = at(0.0, 1.2);
    let view = View { eye: [0.0, 1.6, 0.0], forward: [0.0, -0.8, 0.6] };
    assert!(params.takes(&view, lying, None));
    assert!(!params.takes(&view, lying, Some(0.5)), "the level before it");
    let away = View { eye: [0.0, 1.6, 0.0], forward: [0.0, 0.0, -1.0] };
    assert!(!params.takes(&away, lying, None));
}
