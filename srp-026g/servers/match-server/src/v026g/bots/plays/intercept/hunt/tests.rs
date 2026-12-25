use super::super::super::tests::Scenario;
use super::super::super::{Candidate, Go, Intent, Rank, SlotKey, Step};
use super::*;
use crate::v026g::bots::know::Source;
use crate::v026g::bots::objective::Mode;
use crate::v026g::bots::rng::Rng;

/// The man with the thing, and where he takes it.
const HIM: Vec3 = Vec3::new(20.0, 0.0, 34.0);
const HIS_GOAL: Vec3 = Vec3::new(74.0, 0.0, 30.0);
/// Where the hunters knew it last.
const KNOWN: Vec3 = Vec3::new(12.0, 0.0, 12.0);

fn told(holder: Option<Place>) -> Hunt {
    Hunt { holder, to: Some(HIS_GOAL), known: KNOWN }
}

/// Bot 0 and as many mates as make `living`, of a mission's party, on a hunt for the man at place 1, whom it knows of as `source` says.
fn scene(me: Vec3, living: usize, source: Option<Source>) -> Scenario {
    let mut s = Scenario::field(Mode::Mission);
    s.bot(0, 0, me);
    for place in 2..=living {
        s.bot(place, 0, Vec3::new(10.0, 0.0, 2.0 * place as f32));
    }
    s.enemy(1, 1, HIM, source);
    s.duty = Some(Duty::Hunt(told(Some(1))));
    s
}

fn offered(s: &Scenario) -> Vec<Candidate> {
    s.candidates(0).into_iter().filter(|c| c.kind == PlayKind::Intercept).collect()
}

fn posts(s: &Scenario) -> Vec<u32> {
    offered(s).iter().filter_map(|c| Some(c.slot?.key)).collect()
}

fn goals(steps: &[Step]) -> Vec<Vec3> {
    let goal = |step: &Step| match step {
        Step::Continue(Intent { go: Go::To { at, .. }, .. }) => Some(*at),
        _ => None,
    };
    steps.iter().filter_map(goal).collect()
}

#[test]
fn a_hunter_who_knows_where_the_carrier_is_takes_a_post_ahead_of_him() {
    let mut s = scene(Vec3::new(44.0, 0.0, 32.0), 4, Some(Source::Seen));
    let found = offered(&s);
    assert!(found.iter().any(|c| c.slot.is_some() && c.rank == Rank::Alarm && c.target == TargetRef::Place(1)), "{found:#?}");
    s.slot = Some(SlotKey { kind: PlayKind::Intercept, key: 0 });
    let steps = s.run(0, PlayKind::Intercept, TargetRef::Place(1), 20, 300, 4.5);
    let goals = goals(&steps);
    assert!(!goals.is_empty() && goals.iter().all(|at| at.distance_xz(HIS_GOAL) < HIM.distance_xz(HIS_GOAL)), "{goals:?}");
}

/// Nothing is told him of where the carrier is: whoever has not sensed him goes to the last known place and round it.
#[test]
fn a_hunter_who_has_not_sensed_him_searches_from_the_known_place() {
    let s = scene(Vec3::new(44.0, 0.0, 32.0), 4, None);
    let found = offered(&s);
    assert!(found.len() == 1 && found[0].target == TargetRef::Point(KNOWN) && found[0].slot.is_none(), "{found:#?}");
    let mut s = scene(Vec3::new(44.0, 0.0, 32.0), 4, None);
    let steps = s.run(0, PlayKind::Intercept, TargetRef::Point(KNOWN), 200, 300, 4.5);
    let goals = goals(&steps);
    assert!(!goals.is_empty() && goals.iter().all(|at| at.distance_xz(KNOWN) <= SEARCH_M + 2.0), "{goals:?}");
}

/// The thing lies: nobody is gone for, and the hunt goes on to where it was known.
#[test]
fn with_the_thing_on_the_ground_he_goes_to_where_it_was_known() {
    let mut s = scene(Vec3::new(44.0, 0.0, 32.0), 4, Some(Source::Seen));
    s.duty = Some(Duty::Hunt(told(None)));
    let found = offered(&s);
    assert!(found.len() == 1 && found[0].target == TargetRef::Point(KNOWN), "{found:#?}");
}

#[test]
fn a_run_at_the_carrier_ends_when_the_thing_changes_hands() {
    let mut s = scene(Vec3::new(44.0, 0.0, 32.0), 4, Some(Source::Seen));
    let mut rng = Rng::new(1);
    let mut state = super::super::start(TargetRef::Place(1), &s.cx(0), &mut rng);
    s.duty = Some(Duty::Hunt(told(Some(3))));
    let step = super::super::step(&mut state, TargetRef::Place(1), &s.cx(0), &mut rng);
    assert_eq!(step, Step::Done("he no longer carries it"));
}

/// Every man who lives has a post: whoever there is no named one for follows him.
#[test]
fn more_hunters_than_posts_follow_him() {
    let named = vec![(0, Post::Near), (3, Post::Behind)];
    assert_eq!(with_followers(named.clone(), 4), [(0, Post::Near), (3, Post::Behind), (4, Post::Behind), (5, Post::Behind)]);
    assert_eq!(with_followers(named.clone(), 2), named);
}

/// Without a hunt the play is what it was: a mission's man has no home of the mode's to intercept for.
#[test]
fn a_man_who_hunts_nothing_is_offered_nothing() {
    let mut s = scene(Vec3::new(44.0, 0.0, 32.0), 4, Some(Source::Seen));
    s.duty = None;
    assert!(posts(&s).is_empty() && offered(&s).is_empty());
}
