//! A man who has noticed something ([`Errand`]): he stops and faces it, goes there, looks round there, or goes round to find an enemy
//! who was there. Who holds a ground goes to a cover on it. It is the first thing he would do until his alarm says otherwise (`alert.rs`), and then he goes back to his duty.

use camp_tactics::Spot;
use camp_tactics::way::{BOUND_M, Stretch, next_bound};

use super::duty::Duty;
use super::goals::APART_M;
use super::search_area::{next_spot, search_spots};
use super::{Candidate, Ctx, Family, Has, Intent, Look, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Then, Vec3};
use crate::v026g::bots::alert::{Bearing, Errand, Ground, Where};
use crate::v026g::bots::think::alert::Withdrawal;
use crate::v026g::bots::breach::walk_m;
use crate::v026g::bots::kin::forward;
use crate::v026g::bots::know::is_at;
use crate::v026g::bots::rays;
use crate::v026g::bots::side::Side;
use crate::v026g::bots::tactics::ARRIVE_M;
use crate::v026g::bots::view::{MatchView, still_eye};

/// He is at the place that he goes to look at when he is this near it, metres.
pub(in crate::v026g::bots) const THERE_M: f32 = 2.0;
/// A way this many times as long as the straight one is still about straight.
const ROUND_SHARE: f32 = 1.3;

super::num::numbers! { LookInto {
    /// On his way he keeps his eyes on the place from this near on, metres.
    WATCHES_M = 10.0,
    /// How far round the place he searches, metres: about as far as a man gets while he makes up his mind to go after him.
    ROUND_M = 15.0,
    /// He looks for another cover once the trouble is this far from where it was, metres.
    TROUBLE_MOVES_M = 8.0,
}}

/// A place where a foe lies fallen he looks at from this far off, metres: near enough to see who it is (a choice).
const STANDS_OFF_M: f32 = 5.0;
/// Over the ground: the eye of a shooter, and what of a man on his way he would see, metres.
const EYE_M: f32 = 1.6;
const BODY_M: f32 = 1.0;

/// How near `at` a man of `side` comes before he is there: a fallen foe is not walked up to.
pub(in crate::v026g::bots) fn there_m(view: &MatchView, side: Side, at: Vec3) -> f32 {
    let lies_there = view.lying_foes(side).any(|body| body.distance_xz(at) <= THERE_M);
    if lies_there { STANDS_OFF_M } else { THERE_M }
}

/// A thing of which he knows only the way it came from he sees this far off, metres.
const FAR_M: f32 = 30.0;

fn tuning() -> PlayTuning {
    PlayTuning { rank: Rank::Alarm, considerations: Vec::new(), numbers: Default::default() }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::LookInto,
    family: Family::None,
    seeks_fight: false,
    holds_angle: false,
    takes_post: false,
    keeps_alive: false,
    attacks_container: false,
    needs: Has::Itself,
    tuning,
    numbers: NUMBERS,
};

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    let Some(errand) = cx.bot.errand else {
        return;
    };
    let passive = matches!(
        errand,
        Errand::Faces(_) | Errand::GoesTo(_) | Errand::LooksRound(_) | Errand::Searches(_) | Errand::Holds(_)
    );
    let in_firefight = matches!(cx.bot.current, Some((PlayKind::Crossfire | PlayKind::Buddy, _, _)));
    let sees_enemy = cx
        .view
        .enemies_of(cx.me.side)
        .any(|enemy| cx.memory.seen(enemy.place, cx.now, cx.view.clock).is_some());
    if passive && cx.bot.withdrawal.is_none() && in_firefight && sees_enemy {
        return;
    }
    out.extend(cx.candidate(PlayKind::LookInto, TargetRef::None, None));
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct State {
    /// His round of the ground where an enemy was; none before he goes one.
    round: Option<Round>,
    /// Where he stands on the ground that he holds.
    stand: Option<Stand>,
    /// The cover to which he goes next on his way to safety.
    hop: Option<Vec3>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Stand {
    at: Vec3,
    /// The trouble from which it is a cover.
    from: Vec3,
}

#[derive(Clone, Debug, PartialEq)]
struct Round {
    of: Vec3,
    spots: Vec<Vec3>,
    next: usize,
    pause_until: Option<u32>,
}

pub(super) fn start(_target: TargetRef, _cx: &Ctx, _rng: &mut Rng) -> State {
    State::default()
}

pub(super) fn step(state: &mut State, _target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let Some(errand) = cx.bot.errand else {
        return Step::Done("nothing to look into any more");
    };
    Step::Continue(match errand {
        Errand::Faces(at @ Where::Towards(_)) => Intent::stay().crouched().looking(Look::At(place_of(at, cx))),
        Errand::Faces(at) => Intent::stay().looking(Look::At(place_of(at, cx))),
        Errand::GoesTo(at) => goes(at, cx),
        Errand::LooksRound(at) => looks_round(place_of(at, cx), cx),
        Errand::Searches(of) => state.searches(of, cx),
        Errand::StandsTo(at) => stands_to(at, cx),
        Errand::Holds(trouble) => state.holds(place_of(trouble, cx), cx),
        Errand::Rings(at) | Errand::CallsHelp(at) => goes_and_stands(at, Pace::Run, cx),
        Errand::Wrecks(thing) => works_at(thing, cx),
        Errand::Calls(radio) => goes_and_stands(radio, Pace::Calm(Then::Stands), cx),
    })
}

fn place_of(at: Where, cx: &Ctx) -> Vec3 {
    match at {
        Where::At(place) => place,
        Where::Towards(side) => far_towards(side, cx),
    }
}

/// A place far off on that side of him.
pub(super) fn far_towards(Bearing(yaw): Bearing, cx: &Ctx) -> Vec3 {
    let [x, z] = forward(yaw);
    cx.me.feet + Vec3::new(x, 0.0, z) * FAR_M
}

fn goes(at: Vec3, cx: &Ctx) -> Intent {
    let look = if cx.me.feet.distance_xz(at) <= cx.num(n::WATCHES_M) { Look::Watch(at) } else { Look::Path };
    Intent::to(at, Pace::Walk).within(there_m(cx.view, cx.me.side, at)).looking(look)
}

/// He goes to a thing that he has to use, and has his eyes on it there.
fn goes_and_stands(thing: Vec3, pace: Pace, cx: &Ctx) -> Intent {
    let look = if cx.me.feet.distance_xz(thing) <= THERE_M { Look::At(thing) } else { Look::Path };
    Intent::to(thing, pace).within(THERE_M).looking(look)
}

/// He runs to a thing and crouches at it. His hands are at it: he does not shoot there.
fn works_at(thing: Vec3, cx: &Ctx) -> Intent {
    if cx.me.feet.distance_xz(thing) > THERE_M {
        return goes_and_stands(thing, Pace::Run, cx);
    }
    Intent::stay().crouched().hold_fire().looking(Look::At(thing))
}

/// He goes back to his post if he is off it.
fn stands_to(at: Vec3, cx: &Ctx) -> Intent {
    let off_it = cx.bot.duty.and_then(Duty::post).filter(|post| !is_at(cx.me.feet, post.at, THERE_M));
    off_it.map_or(Intent::stay(), |post| Intent::to(post.at, Pace::Walk).within(THERE_M)).looking(Look::At(at))
}

/// He sees nothing at his own feet; if blocked short of the mark he creeps forward slightly to peek (`S-18`).
fn looks_round(at: Vec3, cx: &Ctx) -> Intent {
    let dist = cx.me.feet.distance_xz(at);
    if dist <= THERE_M {
        return Intent::stay().looking(Look::Around);
    }
    let blocked = !rays::visible(&cx.tactics.world.sight, cx.me.eye(), at + Vec3::new(0.0, BODY_M, 0.0));
    if blocked && dist > 1.5 {
        let dir = Vec3::new(at.x - cx.me.feet.x, 0.0, at.z - cx.me.feet.z);
        let len = dir.length();
        if len > 0.1 {
            let peek = cx.me.feet + dir * (1.5 / len);
            if cx.tactics.clear_step_for(cx.me.feet, peek, cx.now, cx.bot.map_side, false) {
                return Intent::to(peek, Pace::Walk).within(0.6).looking(Look::At(at));
            }
        }
    }
    Intent::stay().looking(Look::At(at))
}

/// How long a searching guard pauses to scan each reached search spot, ms (`S-18`).
const SEARCH_SCAN_MS: u32 = 1_800;

impl State {
    /// He goes from one spot to the next, pausing briefly to scan each reached spot, and once more when he has been to all of them.
    fn searches(&mut self, of: Vec3, cx: &Ctx) -> Intent {
        let is_his = |spot: &Vec3| cx.bot.ground.is_none_or(|ground| ground.has(*spot));
        let spots = || search_spots(cx, of, cx.num(n::ROUND_M)).into_iter().filter(is_his).collect();
        let begins = || Round { of, spots: spots(), next: 0, pause_until: None };
        let round = match &mut self.round {
            Some(round) if round.of == of => round,
            other => other.insert(begins()),
        };
        if let Some(until) = round.pause_until {
            if cx.now < until {
                return Intent::stay().looking(Look::Around);
            }
            round.pause_until = None;
        }
        let before = round.next;
        let next = next_spot(cx, &round.spots, &mut round.next).or_else(|| {
            *round = begins();
            next_spot(cx, &round.spots, &mut round.next)
        });
        if round.next > before && next.is_some() {
            round.pause_until = Some(cx.now.saturating_add(SEARCH_SCAN_MS));
            return Intent::stay().looking(Look::Around);
        }
        let pace = if cx.me.feet.distance_xz(of) <= cx.num(n::ROUND_M) { Pace::Walk } else { Pace::Cruise };
        next.map_or(Intent::stay().looking(Look::Around), |spot| Intent::to(spot, pace).within(THERE_M))
    }

    /// One stretch of the way to safety in his turn; else, and where no way is covered, he holds where he is.
    fn falls_back(&mut self, goal: Vec3, trouble: Vec3, withdrawal: &Withdrawal, cx: &Ctx) -> Intent {
        let holds = Intent::stay().looking(Look::At(trouble));
        // Whose turn it is not covers from where he is, unless he is seen there.
        if !withdrawal.moves && seen_from(withdrawal, cx.me.feet, cx) == 0 {
            return holds;
        }
        let is_ahead = |hop: &Vec3| hop.distance_xz(cx.me.feet) > APART_M && cx.can_go(*hop);
        let is_seen = seen_from(withdrawal, cx.me.feet, cx) > 0;
        self.hop = self.hop.filter(is_ahead).or_else(|| next_hop(goal, withdrawal, cx));
        // No covered way on: he does not stand and be shot at, if there is something to stand behind.
        self.hop = self.hop.or_else(|| nearest_hidden(withdrawal, cx).filter(|_| is_seen));
        self.hop.map_or(holds, |hop| Intent::to(hop, Pace::Run).within(APART_M / 2.0))
    }

    /// He goes to a cover on his ground, at a run while he is off it, and faces the trouble there.
    fn holds(&mut self, trouble: Vec3, cx: &Ctx) -> Intent {
        let Some(ground) = cx.bot.ground else {
            return Intent::stay().looking(Look::At(trouble));
        };
        let still_fits = |stand: &Stand| {
            let has_moved = stand.from.distance_xz(trouble) > cx.num(n::TROUBLE_MOVES_M);
            !has_moved && ground.has(stand.at) && cx.can_go(stand.at) && !cx.spot_taken(stand.at, APART_M)
        };
        if !self.stand.as_ref().is_some_and(still_fits) {
            self.stand = cover_on(ground, trouble, cx).map(|at| Stand { at, from: trouble });
        }
        let (is_on_it, at) = (ground.has(cx.me.feet), self.stand.map_or(ground.middle(), |stand| stand.at));
        // Falling back he does not cross the shooter's line because it is shorter.
        // Called back with no enemy that he believes in, he has nobody to hide from and runs.
        if let Some(withdrawal) = cx.bot.withdrawal.filter(|withdrawal| !is_on_it && !(withdrawal.is_called && withdrawal.threats.is_empty())) {
            return self.falls_back(at, trouble, withdrawal, cx);
        }
        // Off it he has not arrived, however near the spot is: short of a spot by the edge he would still be outside.
        let (pace, within_m, look) =
            if is_on_it { (Pace::Walk, APART_M, Look::At(trouble)) } else { (Pace::Run, 0.0, Look::Path) };
        Intent::to(at, pace).within(within_m).looking(look)
    }
}

/// The nearest place about him that no believed enemy sees.
fn nearest_hidden(withdrawal: &Withdrawal, cx: &Ctx) -> Option<Vec3> {
    let hidden = search_spots(cx, cx.me.feet, BOUND_M).into_iter();
    let hidden = hidden.filter(|&spot| cx.can_go(spot) && !cx.spot_taken(spot, APART_M) && seen_from(withdrawal, spot, cx) == 0);
    hidden.min_by(|one, other| one.distance_xz(cx.me.feet).total_cmp(&other.distance_xz(cx.me.feet)))
}

/// Whether he gets to `spot` by about the straight way, which is what is measured: a way round a wall is another way.
fn is_straight(spot: Vec3, cx: &Ctx) -> bool {
    let straight_m = cx.me.feet.distance_xz(spot);
    walk_m(cx.tactics, cx.me.feet, spot).is_some_and(|walk_m| walk_m <= straight_m * ROUND_SHARE + 2.0)
}

/// The next stretch of a man's way to `goal` while his group gives ground: the straight way there if it is covered
/// enough, else by covers that no believed enemy sees.
fn next_hop(goal: Vec3, withdrawal: &Withdrawal, cx: &Ctx) -> Option<Vec3> {
    let spots = search_spots(cx, cx.me.feet, BOUND_M).into_iter();
    let spots = spots.filter(|&spot| cx.can_go(spot) && !cx.spot_taken(spot, APART_M) && seen_from(withdrawal, spot, cx) == 0);
    let ground = |at: Vec3| Spot::new(at.x, at.z);
    let spots: Vec<Vec3> = spots.chain([goal]).filter(|&spot| is_straight(spot, cx)).collect();
    let stretches = spots.iter().map(|&to| Stretch { to: ground(to), seen_m: seen_m(withdrawal, cx.me.feet, to, cx) });
    let next = next_bound(ground(cx.me.feet), ground(goal), stretches)?;
    spots.into_iter().find(|&at| ground(at) == next)
}

/// How many of the believed enemies see a man's body at `spot`, by the walls and the smoke there are.
fn seen_from(withdrawal: &Withdrawal, spot: Vec3, cx: &Ctx) -> usize {
    let smoke = cx.view.smoke.veil(cx.view.clock, &cx.tuning.smoke);
    let body = spot + Vec3::new(0.0, BODY_M, 0.0);
    let sees = |&&threat: &&Vec3| {
        let eye = threat + Vec3::new(0.0, EYE_M, 0.0);
        rays::visible(&cx.tactics.world.sight, eye, body) && !smoke.hides(eye, body)
    };
    withdrawal.threats.iter().filter(sees).count()
}

/// How many metres of the straight way from `from` to `to` some believed enemy sees.
pub(in crate::v026g::bots) fn seen_m(withdrawal: &Withdrawal, from: Vec3, to: Vec3, cx: &Ctx) -> f32 {
    let steps = (from.distance_xz(to).ceil() as u32).max(1);
    let each_m = from.distance_xz(to) / steps as f32;
    let at = |step: u32| from + (to - from) * ((step as f32 + 0.5) / steps as f32);
    (0..steps).filter(|&step| seen_from(withdrawal, at(step), cx) > 0).count() as f32 * each_m
}

/// Whether a man whose walk ends at this spot, as much as [`ARRIVE_M`] short of it, is on the ground all the same.
fn holds_from(ground: &Ground, spot: Vec3) -> bool {
    let ways = [(ARRIVE_M, 0.0), (-ARRIVE_M, 0.0), (0.0, ARRIVE_M), (0.0, -ARRIVE_M)];
    ways.into_iter().all(|(x, z)| ground.has(spot + Vec3::new(x, 0.0, z)))
}

/// The nearest place well inside the ground that no shot from the trouble reaches, or the nearest of all if there is none.
fn cover_on(ground: &Ground, trouble: Vec3, cx: &Ctx) -> Option<Vec3> {
    // The outermost spots lie so far in that the walk's grid cannot move them out of what `holds_from` asks.
    let spots = search_spots(cx, ground.middle(), (ground.reach_m() - 2.0 * ARRIVE_M).max(0.0)).into_iter();
    let free: Vec<Vec3> = spots.filter(|&spot| holds_from(ground, spot) && cx.can_go(spot) && !cx.spot_taken(spot, APART_M)).collect();
    let nearest = |spots: &mut dyn Iterator<Item = Vec3>| {
        spots.min_by(|one, other| one.distance_xz(cx.me.feet).total_cmp(&other.distance_xz(cx.me.feet)))
    };
    let rule = Some(cx.tuning.cover.rule());
    let is_cover = |&spot: &Vec3| !cx.tactics.shot_reaches(rule, still_eye(trouble, false), still_eye(spot, false));
    nearest(&mut free.iter().copied().filter(is_cover)).or_else(|| nearest(&mut free.iter().copied()))
}

#[cfg(test)]
mod tests {
    use super::super::sentry::Post;
    use super::super::tests::Scenario;
    use super::super::Go;
    use super::*;
    use crate::v026g::bots::view::Lying;
    use crate::v026g::bots::know::Source;
    use crate::v026g::bots::objective::{Mode, TeamMode};

    const STANDS: Vec3 = Vec3::new(10.0, 0.0, 30.0);
    #[test]
    fn a_place_where_a_foe_lies_fallen_is_reached_from_off() {
        let sides = Side::of_bytes(&[0, 1]);
        let lying = Lying { side: sides[1], at: THING };
        let view = MatchView { lying: vec![lying], ..MatchView::for_test(0, Vec::new()) };
        assert_eq!(there_m(&view, sides[0], THING), STANDS_OFF_M);
        assert_eq!(there_m(&view, sides[0], STANDS), THERE_M, "nobody lies there");
        assert_eq!(there_m(&view, sides[1], THING), THERE_M, "his own side walks up to him");
    }

    const THING: Vec3 = Vec3::new(35.0, 0.0, 30.0);

    fn field(errand: Errand) -> Scenario {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, STANDS);
        s.errand = Some(errand);
        s
    }

    /// What he does in so many tenths of a second, at 3 m/s.
    fn does(s: &mut Scenario, tenths: usize) -> Vec<Intent> {
        let steps = s.run(0, PlayKind::LookInto, TargetRef::None, tenths, 100, 3.0);
        steps
            .into_iter()
            .map(|step| match step {
                Step::Continue(intent) => intent,
                Step::Done(why) | Step::Failed(why) => panic!("{why}"),
            })
            .collect()
    }

    #[test]
    fn he_stops_and_turns_to_a_place_or_to_the_way_a_thing_came_from() {
        let yaw = 0.7;
        for at in [Where::At(THING), Where::Towards(Bearing(yaw))] {
            for intent in does(&mut field(Errand::Faces(at)), 20) {
                let Look::At(seen) = intent.look else { panic!("{:?}", intent.look) };
                match at {
                    Where::At(place) => assert_eq!(seen, place),
                    Where::Towards(_) => {
                        let way = seen - STANDS;
                        assert!((crate::v026g::bots::kin::yaw_of([way.x, way.z]) - yaw).abs() < 1e-3);
                    }
                }
                assert_eq!(intent.go, Go::Stay);
            }
        }
    }

    #[test]
    fn he_goes_to_the_place_and_has_his_eyes_on_it_for_the_last_steps() {
        let mut s = field(Errand::GoesTo(THING));
        let looks: Vec<Look> = does(&mut s, 100).into_iter().map(|intent| intent.look).collect();
        assert!(s.view.places[0].feet.distance_xz(THING) <= THERE_M);
        let ways: Vec<Look> = looks.chunk_by(|a, b| a == b).map(|same| same[0]).collect();
        assert_eq!(ways, [Look::Path, Look::Watch(THING)]);
    }

    #[test]
    fn he_runs_to_the_bell_and_stays_there() {
        let mut s = field(Errand::Rings(THING));
        let first = does(&mut s, 1);
        assert!(matches!(first[..], [Intent { pace: Pace::Run, look: Look::Path, .. }]), "{first:?}");
        does(&mut s, 100);
        assert!(s.view.places[0].feet.distance_xz(THING) <= THERE_M);
        assert!(does(&mut s, 20).iter().all(|intent| intent.look == Look::At(THING)));
    }

    #[test]
    fn there_he_looks_about_and_turns_to_what_he_hears_near_by() {
        for (at, look) in [(STANDS, Look::Around), (THING, Look::At(THING))] {
            let intents = does(&mut field(Errand::LooksRound(Where::At(at))), 20);
            assert!(intents.iter().all(|intent| (intent.go, intent.look) == (Go::Stay, look)));
        }
    }

    #[test]
    fn while_others_go_he_is_at_his_post_and_faces_the_place() {
        let post = Vec3::new(20.0, 0.0, 30.0);
        let mut s = field(Errand::StandsTo(THING));
        s.duty = Some(Duty::Post(Post { at: post, looks: vec![STANDS], pace: None, pose: None, seat: None }));
        assert_eq!(s.candidates(0)[0].kind, PlayKind::LookInto);
        assert!(does(&mut s, 60).iter().all(|intent| intent.look == Look::At(THING)));
        assert!(s.view.places[0].feet.distance_xz(post) <= THERE_M);
        assert!(does(&mut s, 20).iter().all(|intent| intent.go == Go::Stay));
    }

    /// He is off the ground by less than he keeps from a spot on it.
    #[test]
    fn he_has_not_arrived_at_his_ground_while_he_is_off_it() {
        let mut s = field(Errand::Holds(Where::At(THING)));
        let ground = Ground::round(STANDS + Vec3::new(1.3, 0.0, 0.0), 1.0);
        assert!(!ground.has(STANDS));
        s.ground = Some(ground);
        let Go::To { at, within_m } = does(&mut s, 1)[0].go else { panic!("he stands") };
        assert!(STANDS.distance_xz(at) > within_m, "he stops {} m from {at:?}", STANDS.distance_xz(at));
    }

    /// He comes from outside, where the nearest places of the ground are those of its edge.
    #[test]
    fn where_he_stands_on_his_ground_is_inside_it_however_his_walk_ends() {
        let mut s = field(Errand::Holds(Where::At(THING)));
        let ground = Ground::round(STANDS + Vec3::new(14.0, 0.0, 0.0), 9.0);
        s.ground = Some(ground.clone());
        let Go::To { at, .. } = does(&mut s, 1)[0].go else { panic!("he stands") };
        assert!(holds_from(&ground, at), "{at:?}");
    }

    /// He goes on for as long as he is told to, at one place after another, and to the new place when it moves.
    #[test]
    fn he_searches_the_ground_where_the_enemy_was() {
        let mut s = field(Errand::Searches(THING));
        for of in [THING, Vec3::new(60.0, 0.0, 15.0)] {
            s.errand = Some(Errand::Searches(of));
            let mut spots: Vec<Vec3> = Vec::new();
            let mut paused = false;
            for intent in does(&mut s, 600) {
                match intent.go {
                    Go::To { at, .. } => {
                        assert!(at.distance_xz(of) <= 15.0 + THERE_M, "{at:?} is far from {of:?}");
                        if spots.last() != Some(&at) {
                            spots.push(at);
                        }
                    }
                    Go::Stay => {
                        assert_eq!(intent.look, Look::Around);
                        paused = true;
                    }
                }
            }
            assert!(paused, "searching guard must pause to scan reached spots");
            assert!(spots.len() > 4, "{spots:?}");
        }
    }

    /// He is after it though an enemy is near, and does nothing of it any more once it is over.
    #[test]
    fn it_is_the_first_thing_he_would_do_as_long_as_it_lasts() {
        let mut s = field(Errand::GoesTo(THING));
        s.enemy(1, 1, Vec3::new(35.0, 0.0, 30.0), Some(Source::Seen));
        assert_eq!(s.candidates(0)[0].kind, PlayKind::LookInto);
        s.errand = None;
        assert!(s.candidates(0).iter().all(|candidate| candidate.kind != PlayKind::LookInto));
        assert!(matches!(s.run(0, PlayKind::LookInto, TargetRef::None, 1, 100, 3.0)[..], [Step::Done(_)]));
    }
}
