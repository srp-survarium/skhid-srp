use super::super::super::tests::Scenario;
use super::super::super::{Go, Intent, Look, PlayKind, SlotKey, TargetRef, Vec3};
use super::super::{State as Running, start, step};
use super::*;
use crate::v026g::bots::know::{Percept, Source};
use crate::v026g::bots::objective::{Mode, TeamMode};
use crate::v026g::bots::rng::Rng;
use crate::v026g::bots::side::Side;
use crate::v026g::bots::view::{ArtefactOnMap, HuntArtefact, Place, RoundShown, TakeRule};

const HE: Place = 1;
const AT_HIM: TargetRef = TargetRef::Place(HE);
/// The bot thinks so often, ms.
const THINK_MS: u32 = 250;
/// On the field, behind the wall across x = 40 that ends at z = 25; his base is at (64, 30).
const CORNER: Vec3 = Vec3::new(43.0, 0.0, 5.0);

/// Bot 0 of the first team at its post by `key`, one of four who live, and an enemy with the artefact, who does as the test says.
struct Hunt {
    s: Scenario,
    state: Running,
    rng: Rng,
}

impl Hunt {
    fn new(feet: Vec3, his: Vec3, key: u32) -> Self {
        let mut s = Scenario::field(Mode::Teams(TeamMode::ArtefactHunt));
        for place in 2..5 {
            s.bot(place, 0, Vec3::new(10.0, 0.0, 2.0 * place as f32));
        }
        s.bot(0, 0, feet);
        s.human(HE, 1, his);
        let hunt = s.view.hunt.as_mut().expect("the hunt's field has its picture");
        if let RoundShown::Play { of, .. } = &mut hunt.round {
            *of = HuntArtefact::OnMap(ArtefactOnMap::Carried { by: HE });
        }
        (s.slot, s.current) = (Some(SlotKey { kind: PlayKind::Intercept, key }), Some((PlayKind::Intercept, AT_HIM, s.view.clock)));
        let mut rng = Rng::new(7);
        let state = start(AT_HIM, &s.cx(0), &mut rng);
        Self { state, s, rng }
    }

    /// He took it where he is, and has stood there for twelve seconds.
    fn he_has_stayed(&mut self) {
        let s = &mut self.s;
        let from = s.view.clock - 12_000;
        let lay = ArtefactOnMap::Lying { at: s.view.places[HE].feet, until: 900_000, take: TakeRule::for_test() };
        for second in 0..=12 {
            let before = if second == 0 { Some(lay) } else { s.view.artefact() };
            s.team.mark(Side::FIRST, before, &s.view, from + second * 1_000);
        }
    }

    /// His dot, as the bot reads it now.
    fn shown(&mut self) {
        let s = &mut self.s;
        let (now, at) = (s.view.clock, s.view.places[HE].feet);
        s.memory.update(&[Percept { who: HE, at, error_m: 2.0, time: now, source: Source::Hud, busy: false }], now, |_| 0, 5_000, 20_000);
    }

    fn new_run(&mut self) {
        self.state = start(AT_HIM, &self.s.cx(0), &mut self.rng);
    }

    /// A think; the body then walks straight to where the step sends it, at 5 m/s.
    fn think(&mut self) -> Step {
        self.shown();
        let did = step(&mut self.state, AT_HIM, &self.s.cx(0), &mut self.rng);
        self.s.at_stay = self.state.at_stay().cloned().map(Box::new).or(self.s.at_stay.take());
        let s = &mut self.s;
        if let Step::Continue(Intent { go: Go::To { at, .. }, .. }) = did {
            let feet = s.view.places[0].feet;
            let (far, walk) = (feet.distance_xz(at), 5.0 * THINK_MS as f32 / 1_000.0);
            s.view.places[0].feet = if far <= walk { at } else { feet + (at - feet) * (walk / far) };
        }
        s.view.clock += THINK_MS;
        did
    }

    fn for_s(&mut self, seconds: u32) -> Vec<Step> {
        (0..seconds * 1_000 / THINK_MS).map(|_| self.think()).collect()
    }

    fn doing(&self) -> &State {
        match &self.state {
            Running::Armed(doing, _) => doing,
            Running::FullHands(..) => panic!("he can shoot: {:?}", self.state),
        }
    }

    fn goes_for_him(&self) -> bool {
        matches!(self.doing(), State::AtHim { .. })
    }

    /// Whether it has got to its post and waits for him there.
    fn waits(&self) -> bool {
        matches!(self.doing(), State::Hold { held, .. } if held.awaited.is_some())
    }

    /// Till it goes for him; the ms it waited, by `he`, who does as he likes between two thinks.
    fn till_it_goes_for_him(&mut self, mut he: impl FnMut(&mut Self)) -> u32 {
        let since = self.s.view.clock;
        while !self.goes_for_him() {
            he(self);
            self.think();
            assert!(self.s.view.clock < since + 30_000, "it waits for ever: {:?}", self.state);
        }
        self.s.view.clock - since
    }
}

fn watches(step: &Step, at: Vec3) -> bool {
    matches!(step, Step::Continue(Intent { go: Go::Stay, look: Look::Watch(on), .. }) if *on == at)
}

fn goal(step: &Step) -> Option<Vec3> {
    match step {
        Step::Continue(Intent { go: Go::To { at, .. }, .. }) => Some(*at),
        _ => None,
    }
}

/// A man who stays is come at from whatever post: watched from a floor that sees his place, then gone in to. A new run of the play goes on
/// with the same watch.
#[test]
fn a_man_who_stays_is_watched_and_then_gone_in_to() {
    for key in [0, 1] {
        let mut hunt = Hunt::new(Vec3::new(30.0, 0.0, 32.0), CORNER, key);
        hunt.he_has_stayed();
        let mut did = hunt.for_s(8);
        assert!(hunt.goes_for_him(), "{key}: {:?}", hunt.state);
        hunt.new_run();
        did.extend(hunt.for_s(12));
        let watched = did.iter().filter(|step| watches(step, CORNER)).count() as u32 * THINK_MS;
        assert!((5_000..=7_000).contains(&watched), "{key}: once, for its six seconds: {watched} ms");
        assert_eq!(goal(did.last().expect("a step")).map(|at| at.distance_xz(CORNER) < 1.0), Some(true), "{key}: in to him: {:?}", did.last());
    }
}

/// While he stays, every post is offered to a bot he would be home before.
#[test]
fn while_he_stays_everyone_sent_may_go_wherever_he_stands() {
    let keys = |hunt: &Hunt| {
        let mut out = Vec::new();
        super::super::candidates(&hunt.s.cx(0), &mut out);
        out.iter().filter_map(|candidate| Some(candidate.slot?.key)).collect::<Vec<_>>()
    };
    let mut hunt = Hunt::new(Vec3::new(4.0, 0.0, 4.0), Vec3::new(50.0, 0.0, 30.0), 0);
    assert_eq!(keys(&hunt), [3], "behind him alone");
    hunt.he_has_stayed();
    assert_eq!(keys(&hunt), [0, 1]);
}

/// He does not come: some seconds past the time he was due the bot goes for him, and when he does set out for home it takes its post again.
#[test]
fn a_man_who_does_not_come_is_gone_for_until_he_does() {
    let mut hunt = Hunt::new(Vec3::new(32.0, 0.0, 32.0), Vec3::new(20.0, 0.0, 34.0), 0);
    hunt.for_s(4);
    assert!(hunt.waits(), "{:?}", hunt.state);
    let waited = hunt.till_it_goes_for_him(|_| {});
    assert!(waited > 5_000, "not at once: {waited} ms");
    hunt.s.view.places[HE].feet = Vec3::new(28.0, 0.0, 33.0);
    hunt.s.view.places[0].feet = Vec3::new(38.0, 0.0, 32.0);
    hunt.think();
    assert!(matches!(hunt.doing(), State::Hold { .. }), "{:?}", hunt.state);
}

/// He comes two metres nearer and walks round the room there: he neither stays nor comes, and is gone for all the same.
#[test]
fn a_man_who_walks_about_a_little_nearer_is_late_too() {
    let mut hunt = Hunt::new(Vec3::new(32.0, 0.0, 32.0), Vec3::new(20.0, 0.0, 34.0), 0);
    hunt.for_s(4);
    assert!(hunt.waits(), "{:?}", hunt.state);
    let round = [Vec3::new(22.0, 0.0, 34.0), Vec3::new(22.0, 0.0, 28.0), Vec3::new(14.0, 0.0, 28.0), Vec3::new(14.0, 0.0, 34.0)];
    hunt.till_it_goes_for_him(|hunt| {
        let second = hunt.s.view.clock / 1_000;
        hunt.s.view.places[HE].feet = round[(second / 2) as usize % round.len()];
    });
}

/// In sight he is fought by Prowl's rule: closed in on from far off, and no nearer than the fights are at.
#[test]
fn in_sight_he_is_closed_in_on() {
    let him = Vec3::new(20.0, 0.0, 34.0);
    for (feet, comes_nearer) in [(Vec3::new(60.0, 0.0, 34.0), true), (Vec3::new(30.0, 0.0, 34.0), false)] {
        let mut hunt = Hunt::new(feet, him, 0);
        hunt.he_has_stayed();
        let (now, s) = (hunt.s.view.clock, &mut hunt.s);
        s.memory.update(&[Percept { who: HE, at: him, error_m: 0.0, time: now, source: Source::Seen, busy: false }], now, |_| 0, 5_000, 20_000);
        let did = step(&mut hunt.state, AT_HIM, &hunt.s.cx(0), &mut hunt.rng);
        assert!(hunt.goes_for_him(), "{:?}", hunt.state);
        let goes = goal(&did).is_some_and(|at| at.distance_xz(him) < 2.0);
        let stands = matches!(&did, Step::Continue(Intent { go: Go::Stay, look: Look::At(at), .. }) if *at == him);
        assert_eq!((goes, stands), (comes_nearer, !comes_nearer), "{feet:?}: {did:?}");
    }
}

/// Two bots of a side do not watch him from one place: one grenade would be for both.
#[test]
fn a_mate_who_watches_him_already_leaves_the_bot_another_floor() {
    let spot = |mate: Option<Vec3>| {
        let mut hunt = Hunt::new(Vec3::new(30.0, 0.0, 32.0), CORNER, 0);
        hunt.he_has_stayed();
        if let Some(at) = mate {
            hunt.s.team.claim(2, at, hunt.s.view.clock);
        }
        goal(&hunt.think()).expect("it goes to a floor that sees him")
    };
    let alone = spot(None);
    let beside = spot(Some(alone));
    assert!(beside.distance_xz(alone) >= 6.0, "{alone:?} {beside:?}");
}

/// Ground of his side's spawn area is closed to the bot: it looks at him there from outside, again and again, and does not go in.
#[test]
fn it_never_goes_in_to_ground_closed_to_it() {
    let him = Vec3::new(74.0, 0.0, 15.0);
    let mut hunt = Hunt::new(Vec3::new(50.0, 0.0, 32.0), him, 0);
    assert!(!hunt.s.tactics.fine_goal(him, hunt.s.view.clock, hunt.s.side), "his spawn area");
    hunt.he_has_stayed();
    let did = hunt.for_s(30);
    let open = |at: Vec3| hunt.s.tactics.fine_goal(at, hunt.s.view.clock, hunt.s.side);
    assert!(did.iter().filter_map(goal).all(open), "{did:?}");
    let watched = did.iter().filter(|step| watches(step, him)).count() as u32 * THINK_MS;
    assert!(watched > 12_000, "it looks on past its six seconds: {watched} ms, {:?}", did.last());
}
