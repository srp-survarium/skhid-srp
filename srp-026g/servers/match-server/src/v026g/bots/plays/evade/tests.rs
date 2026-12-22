//! The carrier's way: who is offered it, where his legs lead, and the ground's two questions.

use super::*;
use crate::v026g::bots::body::tests::wall_x;
use crate::v026g::bots::know::Source;
use crate::v026g::bots::objective::{LoneMode, Mode};
use crate::v026g::bots::plays::tests::Scenario;
use crate::v026g::bots::plays::Go;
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

/// A leg he would be first at is given up once an enemy he knows of is nearer its end than he.
#[test]
fn an_enemy_nearer_the_legs_end_is_a_proof_against_it() {
    let mut s = catch(ArtefactShown::Carried { by: 0 });
    s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
    let leg = Leg { to: Vec3::new(20.0, 0.0, 10.0), first: true };
    assert!(!over(&s.cx(0), leg));
    s.enemy(1, 1, Vec3::new(24.0, 0.0, 10.0), Some(Source::Hud));
    assert!(over(&s.cx(0), leg));
    assert!(!over(&s.cx(0), Leg { first: false, ..leg }), "he knew it when he took the leg");
}

/// The field with a corridor 8 m wide along z, x 56 to 64, its walls from z = `from` (0: shut there by the field's end) to 32.
fn with_corridor(from: f32) -> Tactics {
    let walls = [wall_x(56.0, from, 32.0), wall_x(64.0, from, 32.0)].concat();
    Tactics::new(field_with_solids(&walls, |_| {}), 1.0)
}

fn region(tactics: &Tactics, x: f32, z: f32) -> u32 {
    tactics.regions().of(tactics.world.grid.locate(Vec3::new(x, 0.0, z), 0.5).unwrap())
}

/// The end of a corridor has one way out, whoever comes in by it meets him; the middle of one open at both ends has two, and so
/// has open ground.
#[test]
fn a_dead_end_has_one_way_out() {
    let two_ways = |tactics: &Tactics, x, z| ground::two_ways_out(tactics.regions(), region(tactics, x, z), 16.0, |_| true);
    let shut = with_corridor(0.0);
    assert!(!two_ways(&shut, 60.0, 4.0));
    assert!(two_ways(&shut, 20.0, 20.0));
    let through = with_corridor(8.0);
    assert!(two_ways(&through, 60.0, 20.0));
}

/// A walk goes round a wall, ends at its longest, and enters no region it may not.
#[test]
fn a_walk_goes_round_the_walls() {
    let tactics = with_corridor(0.0);
    let regions = tactics.regions();
    let (inside, beside) = (region(&tactics, 60.0, 4.0), region(&tactics, 52.0, 4.0));
    let far = ground::walks(regions, [inside], 200.0, |_| true);
    assert_eq!(far[inside as usize], 0.0);
    assert!(far[beside as usize] > 50.0, "round the wall's end, not through it: {}", far[beside as usize]);
    assert!(ground::walks(regions, [inside], 20.0, |_| true)[beside as usize].is_infinite());
    let shut = region(&tactics, 60.0, 20.0);
    assert!(ground::walks(regions, [inside], 200.0, |r| r != shut)[beside as usize].is_infinite(), "a region of its only way shut");
}
