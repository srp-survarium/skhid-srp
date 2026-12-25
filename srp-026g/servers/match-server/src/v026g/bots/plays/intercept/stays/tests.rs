use super::super::super::tests::Scenario;
use super::super::super::{Go, Intent, Look, PlayKind, SlotKey, TargetRef, Vec3};
use super::super::{State as Running, start, step};
use super::*;
use crate::v026g::bots::know::{Percept, Source};
use crate::v026g::bots::objective::{Mode, TeamMode};
use crate::v026g::bots::rng::Rng;
use crate::v026g::bots::side::Side;
use crate::v026g::bots::tactics::tests::field_with;
use crate::v026g::bots::view::{ArtefactOnMap, HuntArtefact, HuntMap, Place, RoundShown, TakeRule};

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
        shown(&mut s);
        let mut rng = Rng::new(7);
        let state = start(AT_HIM, &s.cx(0), &mut rng);
        Self { state, s, rng }
    }

    /// He took it where he is, `ago_s` seconds ago, and has stood there since.
    fn he_took_it(&mut self, ago_s: u32) {
        let from = self.s.view.clock - ago_s * 1_000;
        let lay = ArtefactOnMap::Lying { at: self.s.view.places[HE].feet, until: 900_000, take: TakeRule::for_test() };
        self.world(Some(lay), from);
        (1..=ago_s).for_each(|second| self.world(self.s.view.artefact(), from + second * 1_000));
    }

    /// The world of `now` to the side; the one before showed the artefact as `before`.
    fn world(&mut self, before: Option<ArtefactOnMap>, now: u32) {
        let Scenario { team, view, tactics, memo, .. } = &mut self.s;
        team.mark(Side::FIRST, before, view, now);
        team.mark_way_home(now, |who, at| memo.way_home_m(tactics, view, who, at));
    }

    fn he_has_stayed(&mut self) {
        self.he_took_it(12);
    }

    fn new_run(&mut self) {
        self.state = start(AT_HIM, &self.s.cx(0), &mut self.rng);
    }

    /// A think, after a world; the body then walks straight to where the step sends it, at 5 m/s.
    fn think(&mut self) -> Step {
        shown(&mut self.s);
        self.world(self.s.view.artefact(), self.s.view.clock);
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
            Running::FullHands(..) | Running::Searching(..) => panic!("he goes for him: {:?}", self.state),
        }
    }

    fn goes_for_him(&self) -> bool {
        matches!(self.doing(), State::AtHim { .. })
    }
}

/// His dot, as the bot reads it now.
fn shown(s: &mut Scenario) {
    let (now, at) = (s.view.clock, s.view.places[HE].feet);
    s.memory.update(&[Percept { who: HE, at, error_m: 2.0, time: now, source: Source::Hud, busy: false }], now, |_| 0, 5_000, 20_000);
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
        assert!(!through_his_spawns(&did), "{key}: {did:?}");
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

/// He walks to and fro, further off his base than he took it or hardly nearer: the bot holds its post for a while, then goes for him, and when
/// he does come nearer it takes its post again.
#[test]
fn a_man_who_walks_to_and_fro_is_gone_for_until_he_comes() {
    let took_at = Vec3::new(20.0, 0.0, 34.0);
    let mut hunt = Hunt::new(Vec3::new(32.0, 0.0, 32.0), took_at, 0);
    hunt.he_took_it(0);
    let began = hunt.s.view.clock;
    // From two metres nearer eighteen away and as many back, at 3 m/s.
    let walks = |ms: u32| {
        let metres = ms as f32 * 0.003 % 36.0;
        took_at + Vec3::new(2.0 - metres.min(36.0 - metres), 0.0, 0.0)
    };
    while !hunt.goes_for_him() {
        let gone = hunt.s.view.clock - began;
        assert!(gone < 20_000, "it waits for ever: {:?}", hunt.state);
        hunt.s.view.places[HE].feet = walks(gone);
        hunt.think();
    }
    assert!(hunt.s.view.clock - began > 12_000, "not at once: {} ms", hunt.s.view.clock - began);
    hunt.s.view.places[HE].feet = Vec3::new(28.0, 0.0, 33.0);
    hunt.s.view.places[0].feet = Vec3::new(38.0, 0.0, 32.0);
    hunt.think();
    assert!(matches!(hunt.doing(), State::Hold { .. }), "{:?}", hunt.state);
}

/// He goes home round a wall, slowly: across he is no five metres nearer after fifteen seconds, but he is on his way, and nobody leaves his post
/// for him.
#[test]
fn a_man_who_goes_round_a_wall_is_not_late() {
    let [from, corner, his_base] = [(30.0, 4.0), (40.0, 26.0), (50.0, 4.0)].map(|(x, z)| Vec3::new(x, 0.0, z));
    let mut hunt = Hunt::new(Vec3::new(12.0, 0.0, 34.0), from, 0);
    hunt.s.view.hunt.as_mut().expect("the hunt's field has its picture").map = HuntMap::for_test([Vec3::new(16.0, 0.0, 30.0), his_base]);
    hunt.s.memo = Default::default();
    let way_m = hunt.s.memo.way_home_m(&hunt.s.tactics, &hunt.s.view, HE, from).expect("a way home");
    assert!(way_m > 2.0 * from.distance_xz(his_base), "round the wall: {way_m} m");
    hunt.he_took_it(0);
    let began = hunt.s.view.clock;
    let to_corner_m = from.distance_xz(corner);
    for second in 1..=22 {
        let gone_m = 2.0 * second as f32;
        let at = if gone_m < to_corner_m {
            from + (corner - from) * (gone_m / to_corner_m)
        } else {
            corner + (his_base - corner) * ((gone_m - to_corner_m) / corner.distance_xz(his_base))
        };
        hunt.s.view.places[HE].feet = at;
        hunt.world(hunt.s.view.artefact(), began + second * 1_000);
        assert_eq!(hunt.s.team.stay_of(HE), None, "{second} s, at {at:?}");
        assert!(second > 15 || at.distance_xz(his_base) > from.distance_xz(his_base) - 5.0, "{second} s: across he is nearer");
    }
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
        assert!(!through_his_spawns(std::slice::from_ref(&did)), "{feet:?}: {did:?}");
    }
}

/// He stands on open ground, and no way leads the bot there: his side's spawn area shuts the one passage, or the bot's search has failed. It does
/// not set out for him, and its run does not end; from a floor that sees him it looks at him, for as long as that is so.
#[test]
fn where_no_open_way_leads_to_him_it_does_not_go_in() {
    let shut_in = |hunt: &mut Hunt| {
        // The area takes in all of the gap between the wall and the field's edge.
        let passage = Vec3::new(45.0, 0.0, 32.0);
        hunt.s.play_on(field_with(|map| map.spawns.iter_mut().filter(|spawn| spawn.team == 1).for_each(|spawn| spawn.position = passage)));
    };
    let failed = |hunt: &mut Hunt| hunt.s.no_way_to.push((CORNER, hunt.s.view.clock + 900_000));
    // The body of the test walks through walls: where no floor sees him it stops short of the one between them.
    type Shuts<'a> = &'a dyn Fn(&mut Hunt);
    let scenes: [(&str, Shuts<'_>, u32, u32); 2] = [("the passage is shut", &shut_in, 5, 0), ("its search failed", &failed, 30, 12_000)];
    for (why, shut, seconds, looks_ms) in scenes {
        let mut hunt = Hunt::new(Vec3::new(10.0, 0.0, 32.0), CORNER, 0);
        shut(&mut hunt);
        assert!(hunt.s.tactics.fine_goal(CORNER, hunt.s.view.clock, hunt.s.side), "{why}: he is on open ground");
        hunt.he_has_stayed();
        hunt.new_run();
        let did = hunt.for_s(seconds);
        assert!(did.iter().all(|step| matches!(step, Step::Continue(_))), "{why}: {did:?}");
        assert!(did.iter().filter_map(goal).all(|at| at.distance_xz(CORNER) >= 1.0), "{why}: {did:?}");
        let watched = did.iter().filter(|step| watches(step, CORNER)).count() as u32 * THINK_MS;
        assert!(watched >= looks_ms, "{why}: {watched} ms");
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

/// Whether a walk of `did` may lead through his side's spawn area.
fn through_his_spawns(did: &[Step]) -> bool {
    did.iter().any(|step| matches!(step, Step::Continue(intent) if intent.objective))
}

/// Ground of his side's spawn area is closed to the bot: it looks at him there from outside, again and again, and does not go in. From far off it
/// comes nearer, by whichever slot, and never gives up a run that would be offered to it again at once.
#[test]
fn it_never_goes_in_to_ground_closed_to_it() {
    let him = Vec3::new(74.0, 0.0, 15.0);
    let [near, far] = [Vec3::new(50.0, 0.0, 32.0), Vec3::new(4.0, 0.0, 4.0)];
    for (feet, key) in [(near, 0), (far, 0), (far, 1)] {
        let mut hunt = Hunt::new(feet, him, key);
        assert!(!hunt.s.tactics.fine_goal(him, hunt.s.view.clock, hunt.s.side), "his spawn area");
        hunt.he_has_stayed();
        let did = hunt.for_s(45);
        let ended = did.iter().find(|step| !matches!(step, Step::Continue(_)));
        assert_eq!(ended, None, "{feet:?}, slot {key}");
        let open = |at: Vec3| hunt.s.tactics.fine_goal(at, hunt.s.view.clock, hunt.s.side);
        assert!(did.iter().filter_map(goal).all(open), "{feet:?}, slot {key}: {did:?}");
        assert!(!through_his_spawns(&did), "{feet:?}, slot {key}: {did:?}");
        let watched = did.iter().filter(|step| watches(step, him)).count() as u32 * THINK_MS;
        assert!(watched > 12_000, "it looks on past its six seconds: {watched} ms, {:?}", did.last());
    }
}
