//! The carrier's way: who is offered it, and where his legs lead.

use super::*;
use crate::v026g::bots::know::Source;
use crate::v026g::bots::objective::{LoneMode, Mode};
use crate::v026g::bots::plays::Go;
use crate::v026g::bots::plays::tests::Scenario;
use crate::v026g::bots::tactics::Tactics;
use crate::v026g::bots::tactics::tests::field_with_solids;
use crate::v026g::bots::view::{ArtefactShown, LoneShown, Standing};

/// Catch the Artifact on the field, the artefact as `artefact` says.
fn catch(artefact: ArtefactShown) -> Scenario {
    let mut s = Scenario::field(Mode::Lone(LoneMode::CatchTheBattery));
    s.view.standing = Standing::Lone(LoneShown::catch_for_test(artefact, &[]));
    s
}

fn offered(s: &Scenario, place: usize) -> bool {
    s.candidates(place).iter().any(|c| c.kind == PlayKind::Evade)
}

#[test]
fn only_the_artefacts_carrier_is_offered_it() {
    let mut s = catch(ArtefactShown::Carried { by: 1 });
    s.bot(0, 0, Vec3::new(10.0, 0.0, 20.0));
    s.bot(1, 1, Vec3::new(20.0, 0.0, 20.0));
    s.number(n::ON, 1.0);
    assert!(!offered(&s, 0) && offered(&s, 1));
    s.number(n::ON, 0.0);
    assert!(!offered(&s, 1), "the bench's switch");
    s.number(n::ON, 1.0);
    s.view.standing = Standing::Lone(LoneShown::catch_for_test(ArtefactShown::NotYet, &[]));
    assert!(!offered(&s, 1), "nobody has it");
}

/// With an enemy known on one side of him he goes to the other, far enough for a leg, and there before that enemy; he never
/// stops: as he gets to a place the next leg begins. The play ends when he has the artefact no more.
#[test]
fn he_keeps_moving_away_from_whoever_he_knows_of() {
    let mut s = catch(ArtefactShown::Carried { by: 0 });
    let (from, enemy) = (Vec3::new(20.0, 0.0, 30.0), Vec3::new(8.0, 0.0, 30.0));
    s.bot(0, 0, from);
    s.enemy(1, 1, enemy, Some(Source::Hud));
    let mut rng = Rng::new(3);
    let mut state = start(TargetRef::None, &s.cx(0), &mut rng);
    let mut legs: Vec<Vec3> = Vec::new();
    for _ in 0..60 {
        let Step::Continue(Intent { go, pace, .. }) = step(&mut state, TargetRef::None, &s.cx(0), &mut rng) else {
            panic!("he has it still");
        };
        let Go::To { at, .. } = go else { panic!("he never stands") };
        assert_eq!(pace, Pace::Run);
        if legs.last() != Some(&at) {
            legs.push(at);
        }
        // Along the straight line, 2 m a step.
        let me = s.view.places[0].feet;
        let to = at - me;
        s.view.places[0].feet = me + to * (2.0 / to.length()).min(1.0);
        s.view.clock += 400;
    }
    assert!(legs[0].distance_xz(enemy) > from.distance_xz(enemy) + 10.0, "{legs:?}");
    assert!(legs.len() >= 3, "a new leg as each ends: {legs:?}");
    s.view.standing = Standing::Lone(LoneShown::catch_for_test(ArtefactShown::Carried { by: 1 }, &[]));
    assert!(matches!(step(&mut state, TargetRef::None, &s.cx(0), &mut rng), Step::Done(_)));
}

/// A leg he would be first at is given up once an enemy he knows of is nearer its end than he, but not in its first seconds.
#[test]
fn an_enemy_nearer_the_legs_end_is_a_proof_against_it() {
    let mut s = catch(ArtefactShown::Carried { by: 0 });
    s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
    let leg = Leg { to: Vec3::new(20.0, 0.0, 10.0), first: true, since: s.view.clock - 4_000 };
    assert!(!over(&s.cx(0), leg));
    s.enemy(1, 1, Vec3::new(24.0, 0.0, 10.0), Some(Source::Hud));
    assert!(over(&s.cx(0), leg));
    assert!(!over(&s.cx(0), Leg { since: s.view.clock - 1_000, ..leg }), "taken a second ago");
    assert!(!over(&s.cx(0), Leg { first: false, ..leg }), "he knew it when he took the leg");
}

/// The field with a room of 24 m by 24 m in one corner, past x = 56 and z < 24, whose one door is 3 m wide.
fn with_a_room() -> Scenario {
    let mut s = catch(ArtefactShown::Carried { by: 0 });
    // Both faces of each wall.
    let wall = |(x0, z0): (f32, f32), (x1, z1): (f32, f32)| {
        let [p, q, r, t] = [(x0, 0.0, z0), (x1, 0.0, z1), (x1, 3.0, z1), (x0, 3.0, z0)].map(|(x, y, z)| Vec3::new(x, y, z));
        [[p, q, r], [p, r, t], [r, q, p], [t, r, p]].map(|v| mapdata::Triangle { v, walker: mapdata::WalkerBehaviour::BySlope })
    };
    let walls = [wall((56.0, 0.0), (56.0, 24.0)), wall((56.0, 24.0), (77.0, 24.0))].concat();
    s.tactics = Tactics::new(field_with_solids(&walls, |_| {}), 1.0);
    s
}

/// The room is farther from the enemy he knows of than any other place, and not where he goes: he would leave it the way he came.
/// Counting the next region as the ground beyond, he would go there.
#[test]
fn he_goes_into_no_dead_end() {
    let mut s = with_a_room();
    s.bot(0, 0, Vec3::new(62.0, 0.0, 32.0));
    s.enemy(1, 1, Vec3::new(44.0, 0.0, 32.0), Some(Source::Hud));
    let in_the_room = |s: &Scenario| {
        let to = State::default().pick(&s.cx(0)).expect("a leg").to;
        (to.x > 56.0 && to.z < 24.0, to)
    };
    let (dead_end, to) = in_the_room(&s);
    assert!(!dead_end, "{to:?}");
    s.number(n::BEYOND_M, 1.0);
    let (dead_end, to) = in_the_room(&s);
    assert!(dead_end, "{to:?}");
}

/// Knowing of nobody he does not go back to the ground he left just now, but may later.
#[test]
fn he_does_not_go_to_and_fro() {
    let mut s = catch(ArtefactShown::Carried { by: 0 });
    s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
    let mut state = State::default();
    let first = state.pick(&s.cx(0)).expect("a leg").to;
    state.left = vec![(first, s.view.clock)];
    let other = state.pick(&s.cx(0)).expect("a leg").to;
    assert!(other.distance_xz(first) > LEFT_NEAR_M, "{first:?} {other:?}");
    s.view.clock += 60_000;
    assert_eq!(state.pick(&s.cx(0)).expect("a leg").to, first);
}

/// He stands and faces an enemy he sees near by, and walks on from one he only hears or sees far off, and with no round left.
#[test]
fn he_fights_whom_he_sees_near_by() {
    let goes = |at: Vec3, source: Source, dry: bool| {
        let mut s = catch(ArtefactShown::Carried { by: 0 });
        s.dry = dry;
        s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
        s.enemy(1, 1, at, Some(source));
        match step(&mut State::default(), TargetRef::None, &s.cx(0), &mut Rng::new(3)) {
            Step::Continue(intent) => (intent.go != Go::Stay, intent.look == Look::At(at)),
            end => panic!("{end:?}"),
        }
    };
    let (near, far) = (Vec3::new(30.0, 0.0, 30.0), Vec3::new(70.0, 0.0, 30.0));
    assert_eq!(goes(near, Source::Seen, false), (false, true));
    assert_eq!(goes(near, Source::Heard, false), (true, false));
    assert_eq!(goes(far, Source::Seen, false), (true, false));
    assert_eq!(goes(near, Source::Seen, true), (true, false));
}
