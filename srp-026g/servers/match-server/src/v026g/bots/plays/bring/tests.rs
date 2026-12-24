//! The carrier's way home: who is offered it, where he goes, and what a press leads to.

use super::*;
use crate::v026g::bots::body::Carried;
use crate::v026g::bots::objective::{Mode, TeamMode};
use crate::v026g::bots::plays::tests::Scenario;
use crate::v026g::bots::plays::{Go, Look, Running, UseOn, Vec3};
use crate::v026g::bots::view::{ArtefactOnMap, HuntArtefact, RoundShown, TakeRule};

/// The base of the bot's team ([`Scenario::field`]): no wall stands near it.
const OURS: Vec3 = Vec3::new(16.0, 0.0, 30.0);

/// A round on the field: the bot at place 0, 22 m from its base, a mate of its at place 1 and an enemy at 2 whom nobody knows of; the artefact
/// is `by`'s, or it is on no map.
fn hunt(by: Option<usize>) -> Scenario {
    let mut s = Scenario::field(Mode::Teams(TeamMode::ArtefactHunt));
    s.bot(0, 0, Vec3::new(38.0, 0.0, 30.0));
    s.bot(1, 0, Vec3::new(36.0, 0.0, 33.0));
    s.enemy(2, 1, Vec3::new(60.0, 0.0, 10.0), None);
    has_it(&mut s, by);
    s
}

/// The ground at the base of the bot's team.
fn home(s: &Scenario) -> TargetRef {
    TargetRef::Point(s.cx(0).home_of(s.view.places[0].side).expect("ground at his base"))
}

fn has_it(s: &mut Scenario, by: Option<usize>) {
    let Some(RoundShown::Play { of, .. }) = s.view.hunt.as_mut().map(|hunt| &mut hunt.round) else { panic!("a round is played") };
    *of = by.map_or(HuntArtefact::Awaited, |by| HuntArtefact::OnMap(ArtefactOnMap::Carried { by }));
    for body in &mut s.view.places {
        body.carried = if by == Some(body.place) { Carried::Artefact } else { Carried::Nothing };
    }
}

/// The carrier is offered it and nobody else is, above every play of the fight, hurt as he may be; and he is not offered to run away with it.
#[test]
fn the_carrier_is_offered_it_before_everything_else() {
    let offered = |s: &Scenario, place| s.candidates(place).iter().any(|c| c.kind == PlayKind::Bring);
    let mut s = hunt(Some(0));
    s.view.places[0].health = 0.1;
    let all = s.candidates(0);
    assert!((all[0].kind, all[0].rank, all[0].target) == (PlayKind::Bring, Rank::Alarm, home(&s)), "{all:?}");
    assert!(all.iter().all(|c| c.kind != PlayKind::Evade) && !offered(&s, 1), "{all:?}");
    assert!(!offered(&hunt(None), 0), "nobody has it");
    // A battery's carrier has no base to bring it to.
    let mut batteries = Scenario::field(Mode::Teams(TeamMode::Batteries));
    batteries.bot(0, 0, Vec3::new(30.0, 0.0, 30.0)).carried = Carried::Battery(0);
    assert!(!offered(&batteries, 0));
}

/// The way home is reckoned at the slower walk of a man with the artefact; a battery's at the walk of everyone.
#[test]
fn his_way_is_reckoned_at_his_slower_walk() {
    let of_the_walk = |s: &Scenario| s.cx(0).carrier_mps() / s.tuning.kin.walk[0];
    assert!((of_the_walk(&hunt(Some(0))) - 0.8).abs() < 1e-6);
    let mut batteries = Scenario::field(Mode::Teams(TeamMode::Batteries));
    batteries.bot(0, 0, Vec3::new(30.0, 0.0, 30.0));
    assert_eq!(of_the_walk(&batteries), 1.0);
}

/// He runs to a stand at his own base with USE asked of the drive on the way, and looks at the base from a few metres off. There he stays and
/// asks on, whatever he has pressed, until a world shows him without it; at another stand after a while.
#[test]
fn he_goes_home_and_presses_until_a_world_shows_him_without_it() {
    let mut s = hunt(Some(0));
    let (target, mut rng) = (home(&s), Rng::new(5));
    let mut state = start(target, &s.cx(0), &mut rng);
    let mut goes = |s: &Scenario| match step(&mut state, target, &s.cx(0), &mut rng) {
        Step::Continue(Intent { go: Go::To { at, .. }, pace: Pace::Run, look, use_on_meet, .. }) => (at, look, use_on_meet),
        other => panic!("{other:?}"),
    };
    let put = s.view.put_by(crate::v026g::bots::side::Team::First).expect("his base");
    let asked = |margin_m: f32| Some(UseOn::Press { press: PressFor::Put(put), margin_m });
    let (stand, look, asks) = goes(&s);
    assert!(stand.distance_xz(OURS) <= TakeRule::REACH_M && stand.x > OURS.x, "the near side of his own base: {stand:?}");
    assert!(look == Look::Path && asks == asked(0.2), "{look:?} {asks:?}");
    s.view.places[0].feet = stand;
    let mut stood = 0;
    let next = loop {
        let (at, look, asks) = goes(&s);
        assert!(matches!(look, Look::Use(part) if part.distance_xz(OURS) < 0.5) && asks.is_some(), "{look:?} {asks:?}");
        if at != stand {
            break at;
        }
        stood += 250;
        s.view.clock += 250;
        assert!(stood < 5_000, "one stand for ever");
    };
    assert!(stood > 1_000 && next.distance_xz(OURS) <= TakeRule::REACH_M, "{stood} ms, then {next:?}");
    has_it(&mut s, None);
    assert!(matches!(step(&mut state, target, &s.cx(0), &mut rng), Step::Done(_)));
}

/// In his last metres no other play takes him: a mate's death nearby is an alarm as his own play is. On his way it may.
#[test]
fn in_his_last_metres_he_finishes_it() {
    let mut s = hunt(Some(0));
    let target = home(&s);
    let running = Running::Bring(start(target, &s.cx(0), &mut Rng::new(5)));
    assert!(!running.finishing(target, None, &s.cx(0)), "on his way");
    s.view.places[0].feet = Vec3::new(19.0, 0.0, 30.0);
    assert!(running.finishing(target, None, &s.cx(0)));
}

/// Shut from every stand of his base he goes towards it, and on to one as soon as a way there is open again: no failure takes the play from him.
#[test]
fn shut_from_his_base_he_goes_towards_it() {
    let mut s = hunt(Some(0));
    let base = base(&s.cx(0)).expect("his base");
    let stands = s.memo.press_stands(&s.tactics, base);
    s.no_way_to = stands.iter().map(|stand| (stand.feet, s.view.clock + 1_000)).collect();
    let (target, mut rng) = (home(&s), Rng::new(5));
    let mut state = start(target, &s.cx(0), &mut rng);
    let mut goes = |s: &Scenario| match step(&mut state, target, &s.cx(0), &mut rng) {
        Step::Continue(Intent { go: Go::To { at, .. }, use_on_meet, .. }) => (TargetRef::Point(at), use_on_meet.is_some()),
        other => panic!("{other:?}"),
    };
    assert_eq!([goes(&s), goes(&s)], [(target, false); 2]);
    assert_eq!(s.candidates(0)[0].kind, PlayKind::Bring);
    s.no_way_to.clear();
    // The step that finds a way open takes it up, and the next one goes it.
    goes(&s);
    assert!(goes(&s).1, "to a stand, with USE asked");
}

/// The keys a step presses.
fn presses(step: Step) -> u32 {
    let Step::Continue(intent) = step else { panic!("{step:?}") };
    intent.press
}

/// In a pocket he goes on while his escape has exits to try. Once it is given up he drops it, and again if no world shows him without it for a
/// while: with it he would stay there for good.
#[test]
fn given_up_in_a_pocket_he_lets_go_of_it() {
    use crate::v026g::bots::escape::Trapped;
    let mut s = hunt(Some(0));
    let (target, mut rng) = (home(&s), Rng::new(5));
    let mut state = start(target, &s.cx(0), &mut rng);
    let mut step = |s: &Scenario| step(&mut state, target, &s.cx(0), &mut rng);
    let trapped = |s: &Scenario, gave_up| s.tactics.escapes.set_trapped_for_test(0, Some(Trapped { since: s.view.clock, gave_up, shut: None }));
    trapped(&s, false);
    assert_eq!(presses(step(&s)), 0, "he still tries");
    trapped(&s, true);
    assert_eq!(presses(step(&s)), key::DROP);
    s.view.clock += 500;
    assert_eq!(presses(step(&s)), 0, "no world yet");
    s.view.clock += LET_GO_AGAIN_MS;
    assert_eq!(presses(step(&s)), key::DROP, "the press was lost");
    has_it(&mut s, None);
    assert_eq!(step(&s), Step::Failed(NO_WAY_HOME));
    let left = crate::v026g::bots::plays::left_ms;
    assert!(left(NO_WAY_HOME).is_some() && left("no base of ours").is_none(), "he leaves it for a while, however long he had it");
}

/// The first think, `THINK_MS` apart, at which a carrier drops the artefact, ms from now: he stands where he is, and each search of the drive's
/// for the goal he is sent to fails, which shuts what lies near that goal for a while. He waits [`WAIT_MS`] at most. `found_ms`: he finds a
/// way then and gets some metres on, and no farther.
fn drops_it_after(s: &mut Scenario, found_ms: Option<u32>) -> Option<u32> {
    use crate::v026g::bots::drive::REPLAN_MOVED_M;
    use crate::v026g::bots::search::NO_WAY_KEEP_MS;
    s.tuning.unstick.home_no_way_ms = Some(WAIT_MS);
    let (target, mut rng, from) = (home(s), Rng::new(5), s.view.clock);
    let mut state = start(target, &s.cx(0), &mut rng);
    (0..6 * NO_WAY_KEEP_MS).step_by(THINK_MS as usize).find(|&ms| {
        s.view.clock = from + ms;
        if found_ms == Some(ms) {
            s.no_way_to.clear();
            s.view.places[0].feet.x -= 2.0 * GOT_AWAY_M;
        }
        let now = s.view.clock;
        let Step::Continue(intent) = step(&mut state, target, &s.cx(0), &mut rng) else { panic!("no failure takes the play from him") };
        if let Go::To { at, .. } = intent.go {
            s.no_way_to.retain(|&(goal, until)| now < until && goal.distance_xz(at) > REPLAN_MOVED_M);
            s.no_way_to.push((at, now + NO_WAY_KEEP_MS));
        }
        intent.press == key::DROP
    })
}

const THINK_MS: u32 = 500;

/// The bound of his wait for a way home (`UnstickTuning::home_no_way_ms`).
const WAIT_MS: u32 = 20_000;

/// With every search for his way home failing he waits for one as long as a battery's carrier does, then drops it, though each stand is his to
/// try again before that. Once he has got away, the next wait begins anew.
#[test]
fn without_a_way_home_he_waits_for_one_and_lets_go_of_it() {
    // To try the stands all round the base takes him so long at most.
    const TRIES_MS: u32 = 8_000;
    let at_first = drops_it_after(&mut hunt(Some(0)), None).expect("he keeps it for ever");
    assert!((WAIT_MS..WAIT_MS + TRIES_MS).contains(&at_first), "{at_first} ms");
    let found_ms = TRIES_MS + THINK_MS;
    let later = drops_it_after(&mut hunt(Some(0)), Some(found_ms)).expect("he keeps it for ever");
    assert!((found_ms + WAIT_MS..found_ms + WAIT_MS + TRIES_MS).contains(&later), "{later} ms");
}

/// Where the regions rule every way home out, behind a zone that is on now, he is sent to no goal: the drive would refuse it, and the play would
/// end with his wait at every think. He lets go after the same time.
#[test]
fn ruled_out_by_the_regions_he_stays_and_lets_go_of_it() {
    use crate::v026g::bots::anomalies::Control;
    use crate::v026g::bots::tactics::tests::{box_zone, field_with};
    let mut s = hunt(Some(0));
    s.play_on(field_with(|map| map.zones.push(box_zone("wall", Vec3::new(28.0, 0.0, 20.0), Vec3::new(1.5, 3.0, 21.0), 0.5))));
    s.tactics.hazards.zones[0].control = Control::Timer;
    let ground = s.cx(0).home_of(s.view.places[0].side).expect("ground at his base");
    assert!(s.cx(0).search_refuses(ground, false), "the zone cuts the field in two");
    assert_eq!(drops_it_after(&mut s, None), Some(WAIT_MS));
    assert!(s.no_way_to.is_empty(), "he was sent somewhere: {:?}", s.no_way_to);
}
