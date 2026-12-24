use super::super::prowl::{Prowling, State, Watch, start, step};
use super::super::tests::Scenario;
use super::super::{TargetRef, WeaponKind};
use super::*;
use crate::v026g::bots::body::tests::floor;
use crate::v026g::bots::geom::yaw_to;
use crate::v026g::bots::know::{Percept, Source};
use crate::v026g::bots::objective::LoneMode;
use crate::v026g::bots::protection::ShotsKnown;
use crate::v026g::bots::side::Side;
use crate::v026g::bots::tactics::tests::{field_with_solids, solo_points};
use crate::v026g::bots::view::{ArtefactOnMap, LoneShown, Mode, Standing, TakeRule};

const HE: Place = 1;
/// The bot thinks so often, ms.
const THINK_MS: u32 = 250;

/// A bot of place 0 alone with a rifle, and the man with the artefact, who has stayed at `his` for twelve seconds.
struct Hunt {
    s: Scenario,
    state: State,
    shots: ShotsKnown,
    rng: Rng,
    /// Whether the bot sees him, told by the test.
    in_sight: bool,
}

/// What the bot did in a think.
#[derive(Clone, Copy, Debug)]
struct Did {
    feet: Vec3,
    go: Go,
    look: Look,
}

impl Did {
    /// It stands and holds its view on `at`.
    fn watches(&self, at: Vec3) -> bool {
        self.go == Go::Stay && self.look == Look::Watch(at)
    }
}

impl Hunt {
    fn new(feet: Vec3, his: Vec3) -> Self {
        let mut s = Scenario::field(Mode::Lone(LoneMode::CatchTheBattery));
        s.weapon = Some(WeaponKind::Rifle);
        s.bot(0, 0, feet);
        s.human(HE, 1, his);
        let mut hunt = Self { state: State::Choose { past: Default::default() }, s, shots: ShotsKnown::default(), rng: Rng::new(7), in_sight: false };
        let from = hunt.s.view.clock - 12_000;
        for second in 0..=12 {
            hunt.world(from + second * 1_000, second == 0);
        }
        hunt.new_run();
        hunt
    }

    fn world(&mut self, now: u32, taken: bool) {
        let s = &mut self.s;
        let at = s.view.places[HE].feet;
        let lies = ArtefactOnMap::Lying { at, until: 900_000, take: TakeRule::for_test() };
        let has_it = ArtefactOnMap::Carried { by: HE };
        s.view.standing = Standing::Lone(LoneShown::catch_for_test(Some(has_it), &[]));
        s.team.mark(Side::Lone(0), Some(if taken { lies } else { has_it }), &s.view, now);
    }

    fn new_run(&mut self) {
        self.state = start(TargetRef::None, &self.s.cx(0), &mut self.rng);
    }

    fn at_stay(&self) -> &AtStay {
        self.s.at_stay.as_deref().expect("he stays, and it goes for him")
    }

    /// A think and a step; the body then walks straight to where the step sends it, at 5 m/s.
    fn think(&mut self) -> Did {
        let s = &mut self.s;
        if s.view.clock.is_multiple_of(1_000) {
            let now = s.view.clock;
            self.world(now, false);
        }
        let s = &mut self.s;
        let (now, me, his) = (s.view.clock, s.view.places[0].clone(), s.view.places[HE].feet);
        let seen = Percept { who: HE, at: his, error_m: 0.0, time: now, source: Source::Seen, busy: false };
        let mut percepts = if self.in_sight { vec![seen] } else { Vec::new() };
        let dot = s.team.carrier_dot(&s.view, &me, &s.tactics, &percepts, |_| false, |_| 300);
        percepts.extend(dot);
        s.memory.update(&percepts, now, |_| 0, 5_000, 20_000);
        s.at_stay = self.state.at_stay().cloned().map(Box::new).or(s.at_stay.take());
        let mut prowling = std::mem::take(&mut s.prowling);
        let run = Some(&self.state).filter(|state| !matches!(state, State::Choose { .. }));
        let watch = Watch { now, view: &s.view, me: &me, tactics: &s.tactics, memo: &s.memo, tuning: &s.tuning, memory: &s.memory, shots: &self.shots, prowls: run.is_some_and(State::means_to_walk), seen_at: (me.feet, now) };
        prowling.think(&watch, &mut self.rng);
        s.prowling = prowling;
        let Step::Continue(intent) = step(&mut self.state, TargetRef::None, &s.cx(0), &mut self.rng) else {
            panic!("the play ended at {now}: {:?}", self.state);
        };
        if let Go::To { at, .. } = intent.go {
            let (far, walk) = (me.feet.distance_xz(at), 5.0 * THINK_MS as f32 / 1_000.0);
            let body = &mut s.view.places[0];
            body.yaw = yaw_to(me.feet, at);
            body.feet = if far <= walk { at } else { me.feet + (at - me.feet) * (walk / far) };
        }
        s.view.clock += THINK_MS;
        Did { feet: me.feet, go: intent.go, look: intent.look }
    }

    /// Its thinks till it stands and watches, that one the last.
    fn till_it_watches(&mut self) -> Vec<Did> {
        let mut did = Vec::new();
        for _ in 0..240 {
            did.push(self.think());
            if did.last().is_some_and(|did| did.go == Go::Stay) {
                return did;
            }
        }
        panic!("no watch in a minute: {did:?}");
    }

    fn for_s(&mut self, seconds: u32) -> Vec<Did> {
        (0..seconds * 1_000 / THINK_MS).map(|_| self.think()).collect()
    }
}

/// On the field, behind the wall across x = 40 that ends at z = 25.
const CORNER: Vec3 = Vec3::new(43.0, 0.0, 5.0);
const FAR_SIDE: Vec3 = Vec3::new(30.0, 0.0, 32.0);

/// It goes to a floor that sees his place, at the distance a rifle likes; its view is on the place over the last of the walk and while
/// it stands there. After its six seconds it goes in, the view on the place again, and watches no more.
#[test]
fn it_watches_his_place_once_from_a_floor_that_sees_it_and_then_goes_in() {
    let mut hunt = Hunt::new(FAR_SIDE, CORNER);
    let came = hunt.till_it_watches();
    let spot = came.last().expect("a think").feet;
    assert!(hunt.s.tactics.sees(still_eye(spot, true), CORNER + Vec3::new(0.0, 1.0, 0.0)));
    assert!((15.0..=25.0).contains(&spot.distance_xz(CORNER)), "{spot:?}");
    for did in &came {
        let near = matches!(did.go, Go::To { at, .. } if did.feet.distance_xz(at) >= 15.0);
        assert_eq!(did.look, if near { Look::Path } else { Look::Watch(CORNER) }, "{did:?}");
    }
    let after = hunt.for_s(30);
    let watched = after.iter().take_while(|did| did.watches(CORNER)).count() as u32 * THINK_MS;
    assert!((5_500..=6_000).contains(&watched), "{watched} ms");
    let went_in = &after[(watched / THINK_MS) as usize..];
    let first = went_in[0];
    assert!(matches!(first.go, Go::To { at, .. } if at.distance_xz(CORNER) < 3.0), "{first:?}");
    assert_eq!(hunt.at_stay().watched, [0.0], "what it has done lasts while it walks in and looks round there");
    let nearest = went_in.iter().map(|did| did.feet.distance_xz(CORNER)).fold(f32::MAX, f32::min);
    assert!(nearest < 3.0, "{nearest} m");
    assert!(went_in.iter().take_while(|did| did.feet.distance_xz(CORNER) > 3.0).all(|did| !did.watches(CORNER)));
    assert!(went_in.iter().any(|did| did.go != Go::Stay && did.look == Look::Watch(CORNER)), "in with its view on the place");
}

/// Where no floor of its gun's band sees him it takes the farthest that does: a rifle in a room of ten metres.
#[test]
fn a_rifle_indoors_takes_the_farthest_floor_there_is() {
    let mut hunt = Hunt::new(FAR_SIDE, CORNER);
    hunt.s.number(n::AT_STAY_FAR_M, 10.0);
    let spot = hunt.till_it_watches().last().expect("a think").feet;
    let stay = hunt.s.team.marked_stay().expect("he stays");
    let farthest = spots(stay, &hunt.s.cx(0)).iter().map(|at| at.distance_xz(CORNER)).fold(0.0, f32::max);
    assert!((spot.distance_xz(CORNER) - farthest).abs() < 2.0 && farthest > 7.0, "{spot:?}, {farthest}");
}

/// A deck over his storey that sees his place is one of the floors, with a way up to it.
#[test]
fn a_balcony_over_him_is_a_floor_to_watch_from() {
    let mut hunt = Hunt::new(Vec3::new(30.0, 0.0, 30.0), Vec3::new(8.0, 0.0, 26.0));
    let ramp = |a, b, c| mapdata::Triangle { v: [a, b, c], walker: mapdata::WalkerBehaviour::BySlope };
    let (up, down) = (|z| Vec3::new(20.0, 3.0, z), |z| Vec3::new(30.0, 0.0, z));
    let mut solids = floor(14.0, 14.0, 20.0, 24.0, 3.0).to_vec();
    solids.extend([ramp(up(16.0), up(22.0), down(22.0)), ramp(up(16.0), down(22.0), down(16.0))]);
    hunt.s.play_on(field_with_solids(&solids, solo_points));
    let stay = hunt.s.team.marked_stay().expect("he stays");
    let spots = spots(stay, &hunt.s.cx(0));
    assert!(spots.iter().all(|&at| sees(&hunt.s.cx(0), at, stay)));
    assert!(spots.iter().any(|at| at.y > 2.5) && spots.iter().any(|at| at.y < 0.5), "{spots:?}");
}

/// From its spot it fights him: he comes into sight 20 m off, and it does not walk on to him as it does from anywhere else (at the
/// foot of a drop he would shoot it on its way down).
#[test]
fn on_its_spot_it_does_not_walk_on_to_a_man_who_shows_himself() {
    let mut hunt = Hunt::new(FAR_SIDE, CORNER);
    let spot = hunt.till_it_watches().last().expect("a think").feet;
    assert!(spot.distance_xz(CORNER) > 15.5, "{spot:?}: farther than it would close in to");
    hunt.in_sight = true;
    for did in hunt.for_s(3) {
        assert_eq!((did.go, did.look), (Go::Stay, Look::At(CORNER)));
    }
    // The same place in a new life, whose spot it is not yet.
    hunt.s.prowling.new_life();
    hunt.s.at_stay.as_mut().expect("it was at his stay").again();
    hunt.new_run();
    assert!(matches!(hunt.think().go, Go::To { .. }));
}

/// A turn to another man, another play between two runs (a trap laid on his way in) and a run begun again do not begin the watch anew;
/// a new life does, and it keeps the ways that are shut.
#[test]
fn what_it_did_at_his_stay_lasts_till_its_life_ends() {
    let mut hunt = Hunt::new(FAR_SIDE, CORNER);
    hunt.till_it_watches();
    hunt.for_s(3);
    let half = hunt.at_stay().clone();
    assert!(half.watches());
    // A man in sight at the distance its rifle likes, in a match where a holder is worth no more than another and the least gain turns it.
    hunt.s.number(n::QUARRY, 0.0);
    hunt.s.number(n::SWITCH_MARGIN, 0.0);
    let (now, near) = (hunt.s.view.clock, hunt.s.view.places[0].feet + Vec3::new(18.0, 0.0, 0.0));
    hunt.s.human(2, 1, near);
    hunt.s.memory.update(&[Percept { who: 2, at: near, error_m: 0.0, time: now, source: Source::Seen, busy: true }], now, |_| 0, 5_000, 20_000);
    hunt.think();
    assert!(matches!(hunt.state, State::Fight { who: 2, .. }), "{:?}", hunt.state);
    hunt.s.memory.forget(2);
    hunt.think();
    assert_eq!(hunt.at_stay(), &half, "back to the same watch");
    hunt.for_s(4);
    assert_eq!(hunt.at_stay().watched, [0.0]);
    hunt.new_run();
    assert!(hunt.for_s(10).iter().take(8).all(|did| did.go != Go::Stay), "a run begun again goes in");
    let shut = Vec3::new(1.0, 0.0, 1.0);
    (hunt.s.prowling, hunt.s.at_stay) = (Prowling::default(), None);
    hunt.new_run();
    hunt.till_it_watches();
    hunt.think();
    let mut record = hunt.at_stay().clone();
    record.shut.push(shut);
    record.again();
    assert_eq!((record.spot, record.watched.as_slice(), record.shut.as_slice(), record.who), (None, &[][..], &[shut][..], HE));
}

/// He shifts to a corner its spot does not see, eight metres on: it takes another that does.
#[test]
fn a_spot_that_no_longer_sees_him_is_left() {
    let mut hunt = Hunt::new(Vec3::new(55.0, 0.0, 34.0), Vec3::new(43.0, 0.0, 24.0));
    hunt.till_it_watches();
    let first = hunt.at_stay().spot.expect("a spot").at;
    let shifted = Vec3::new(37.0, 0.0, 20.0);
    assert!(!hunt.s.tactics.sees(still_eye(first, true), shifted + Vec3::new(0.0, 1.0, 0.0)), "{first:?}: the wall is between them");
    hunt.s.view.places[HE].feet = shifted;
    hunt.for_s(2);
    let next = hunt.at_stay().spot.expect("another spot").at;
    assert_ne!(first, next);
    assert!(hunt.s.tactics.sees(still_eye(next, true), shifted + Vec3::new(0.0, 1.0, 0.0)), "{next:?}");
}

/// A spot the drive finds no way to is shut for as long as he stays, and it goes to the next: the play goes on.
#[test]
fn a_spot_with_no_way_gives_way_to_the_next() {
    let mut hunt = Hunt::new(FAR_SIDE, CORNER);
    let to = |did: Did| if let Go::To { at, .. } = did.go { at } else { panic!("{did:?}") };
    let first = to(hunt.think());
    hunt.s.no_way_to = vec![(first, hunt.s.view.clock + 1_000)];
    let second = to(hunt.think());
    assert!(first.distance_xz(second) > 1.0, "{first:?} {second:?}");
    hunt.think();
    assert_eq!(hunt.at_stay().shut, [first], "and it keeps that in mind");
    assert!(hunt.till_it_watches().last().is_some_and(|did| did.watches(CORNER)));
}

/// To stand and watch is no getting nowhere, however long: it is not walked back the way it came.
#[test]
fn a_watch_is_no_getting_nowhere() {
    let mut hunt = Hunt::new(FAR_SIDE, CORNER);
    hunt.s.number(n::AT_STAY_WATCH_S, 30.0);
    hunt.till_it_watches();
    let watch = hunt.for_s(25);
    assert!(watch.iter().all(|did| did.watches(CORNER)), "{:?}", watch.iter().find(|did| !did.watches(CORNER)));
}

/// A man it knows to be far off it runs to as to any: no floor is looked for.
#[test]
fn far_off_it_goes_as_to_any_man() {
    let mut hunt = Hunt::new(Vec3::new(70.0, 0.0, 35.0), Vec3::new(8.0, 0.0, 5.0));
    let did = hunt.think();
    assert!(matches!(did.go, Go::To { at, .. } if at.distance_xz(Vec3::new(8.0, 0.0, 5.0)) < 3.0), "{did:?}");
}
