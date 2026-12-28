//! Intercept against a carrier who can shoot (his gun is in his hands: Artifact Hunt's). Each bot that goes has a post by its slot
//! ([`super::posts`]). Ahead of him it holds a point of his way that it reaches before him and fights from there, and it never runs at him;
//! one that is there before him on no point of its post is not sent there and fights where it is. Behind him it follows. A man who stays, or
//! who does not bring it home, is gone for where he is ([`super::stays`]).

use std::sync::Arc;

use super::super::at_stay::AtStay;
use super::super::{Candidate, Ctx, Input, Place, PlayKind, Rank, SlotKey, Step, TargetRef, Vec3};
use super::posts::{Post, posts_at};
use super::hunt::with_followers;
use super::{Carry, Run, cut_to, n, stays, wait_at};
use crate::v026g::bots::know::Stay;
use crate::v026g::bots::lane_draw::TwoLanes;
use crate::v026g::bots::objective::BASE_KEEP_M;
use crate::v026g::bots::reflex::WeaponKind;

/// The carrier as the bot knows him now.
pub(super) struct Hunted {
    pub(super) who: Place,
    pub(super) at: Vec3,
    home: Vec3,
    /// The ways he may take home from where he is; none: no way is known.
    lanes: Option<Arc<TwoLanes>>,
    /// Where he stays or is late, if he does or is (`TeamKnowledge::stay_of`).
    pub(super) stay: Option<Stay>,
}

impl Hunted {
    /// How far he is from `point`, one of either of his ways ahead of him, metres.
    fn metres_to(&self, point: Vec3) -> Option<f32> {
        let lanes = self.lanes.as_deref()?;
        let mut ways = std::iter::once(&lanes.first).chain(&lanes.second);
        ways.find_map(|way| way.ahead(self.at, self.home).find(|&(_, at)| at == point)).map(|(metres, _)| metres)
    }
}

/// What the bot does about him.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// Sent to him, and to no post yet.
    Sent,
    /// Ahead of him, at the point `held` of `post` or on the way there.
    Hold { held: Held, post: Post },
    /// He stays where he is, or is late: it goes to him.
    AtHim { at_stay: Box<AtStay> },
    /// Behind him.
    Follow,
}

impl State {
    pub(super) fn at_stay(&self) -> Option<&AtStay> {
        match self {
            Self::AtHim { at_stay } => Some(at_stay),
            Self::Sent | Self::Hold { .. } | Self::Follow => None,
        }
    }
}

/// A point ahead of him that the bot goes to and holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Held {
    at: Vec3,
    /// When it was last asked whether it still is one.
    planned: u32,
}

impl Ctx<'_> {
    /// The man of `carry`, if the bot knows who and where he is.
    fn hunted(&self, carry: &Carry) -> Option<Hunted> {
        let who = carry.carrier?;
        let (at, home) = (self.known_place(who)?, self.intercept_home(carry)?);
        let his_side = self.bot.map_side.and_then(|side| self.enemy_side(side));
        let stay = self.team.stay_of(who);
        Some(Hunted { who, at, home, lanes: self.memo.lanes_home(self.tactics, at, home, his_side), stay })
    }

    /// The posts at him that the side's bots take now, each with its slot's key. At one who stays or is late the slots are all the same: who has
    /// one goes for him, and where nobody can come at him it is behind him.
    fn intercept_posts(&self, carry: &Carry, him: &Hunted) -> Vec<(u32, Post)> {
        let hunts = self.hunt().is_some();
        let sent = if hunts {
            self.hunters_sent()
        } else {
            let jobs = self.view.objective().jobs(self.view, self.me.scope(), &self.tuning.hunt.jobs);
            jobs.map_or(0, |jobs| jobs.for_carrier.into())
        };
        if him.stay.is_some() {
            return (0..).take(sent).map(|key| (key, Post::Behind)).collect();
        }
        let posts = posts_at(carry.item, sent, |post| post == Post::Behind || !self.intercept_points(post, him).is_empty());
        if hunts { with_followers(posts, sent) } else { posts }
    }

    /// The points of `post` ahead of him, each with his metres to it: none by his home while he is far from it.
    fn intercept_points(&self, post: Post, him: &Hunted) -> Vec<(f32, Vec3)> {
        let Some(lanes) = him.lanes.as_deref() else {
            return Vec::new();
        };
        let mut points = post.points(lanes, him.at, him.home, self.num(n::POSTS_APART_M));
        if him.at.distance_xz(him.home) > self.num(n::BASE_NEAR_M) {
            points.retain(|(_, at)| at.distance_xz(him.home) >= BASE_KEEP_M);
        }
        points
    }

    /// Whether the bot runs an intercept in the slot `key`.
    fn intercepts_in(&self, key: u32) -> bool {
        self.bot.slot == Some(SlotKey { kind: PlayKind::Intercept, key })
    }

    /// The first point of `post` that the bot reaches `lead_s` before him.
    fn intercept_point(&self, post: Post, him: &Hunted, lead_s: f32) -> Option<Vec3> {
        self.intercept_first(self.intercept_points(post, him), self.carrier_mps(), lead_s)
    }

    /// Whether `point`, which it holds, still lies ahead of him and the bot is there before him.
    fn intercept_still(&self, point: Vec3, him: &Hunted) -> bool {
        self.intercept_first(him.metres_to(point).map(|metres| (metres, point)), self.carrier_mps(), 0.0).is_some()
    }
}

/// The posts at him that the bot may take: one ahead of him only if it gets there before him, the one behind in any case. `alarm`: whether
/// his carry is one (`ObjectiveMap::carrier_alarm`). He is everyone's: who goes is told by how near it is and how well it stops him, not by
/// its character, or a cautious bot 10 m from him stays and one 60 m off comes.
pub(super) fn candidates(cx: &Ctx, carry: &Carry, alarm: bool, out: &mut Vec<Candidate>) {
    let Some(him) = cx.hunted(carry) else {
        return;
    };
    for (key, post) in cx.intercept_posts(carry, &him) {
        // Once sent, it goes on for as long as it is there before him at all.
        let sent = cx.intercepts_in(key);
        let lead_s = if sent { 0.0 } else { cx.num(n::LEAD_MIN_S) };
        let reach = match post {
            _ if him.stay.is_some() => Some(cx.num(n::REACH_CUT)),
            Post::Behind => Some(cx.intercept_reach_behind(him.at, him.home, cx.carrier_mps())),
            Post::Ahead | Post::Near | Post::Deep | Post::OtherWay => {
                cx.intercept_point(post, &him, lead_s).map(|_| cx.num(n::REACH_CUT))
            }
        };
        let any_character = [(Input::Personality, 1.0)];
        if let Some(mut candidate) = reach.and_then(|reach| cx.intercept_candidate(TargetRef::Place(him.who), key, reach, &any_character)) {
            if alarm {
                candidate.rank = Rank::Alarm;
            }
            out.push(candidate);
        }
    }
}

/// To its post, or to him if he stays or is late. Its post is its slot's of now: when a mate ahead falls, the commander gives his to
/// the next.
pub(super) fn step(state: &mut State, run: Run, carry: &Carry, cx: &Ctx) -> Step {
    let Some(him) = cx.hunted(carry) else {
        return Step::Failed("lost him");
    };
    let posts = cx.intercept_posts(carry, &him);
    let Some(&(key, post)) = posts.iter().find(|&&(key, _)| cx.intercepts_in(key)) else {
        return Step::Done("nobody is sent there any more");
    };
    if let Some(step) = stays::step(state, &him, cx) {
        return step;
    }
    if post == Post::Behind {
        *state = State::Follow;
        // Several can be behind him: each has its place among them.
        let nth = (0..).zip(posts.iter().filter(|&&(_, post)| post == Post::Behind)).find(|(_, its)| its.0 == key);
        return follow(&him, nth.map_or(0, |(nth, _)| nth), cx);
    }
    hold(state, run, post, &him, cx)
}

/// To the point of `post` ahead of him, which it holds until he is past it.
fn hold(state: &mut State, run: Run, post: Post, him: &Hunted, cx: &Ctx) -> Step {
    let held = match *state {
        State::Hold { held, post: its } if its == post => Some(held),
        _ => None,
    };
    let planned = cx.now;
    let plan = || {
        let kept = held.filter(|held| cx.intercept_still(held.at, him)).map(|held| Held { planned, ..held });
        let point = |lead_s| cx.intercept_point(post, him, lead_s);
        kept.or_else(|| point(run.lead_s).or_else(|| point(0.0)).map(|at| Held { at, planned }))
    };
    let replan_ms = (cx.num(n::REPLAN_S) * 1000.0) as u32;
    let Some(held) = held.filter(|held| cx.now < held.planned + replan_ms).or_else(plan) else {
        return Step::Done("no point of its post is ahead of him any more");
    };
    *state = State::Hold { held, post };
    if cx.me.feet.distance_xz(held.at) <= cx.num(n::MEET_REACH_M) { wait_at(held.at, him.at, cx) } else { cut_to(held.at, cx) }
}

/// The `nth` of those behind him stands so far round him from straight behind, radians: by turns to one side and the other.
fn round_him(nth: u32) -> f32 {
    /// Eight have a side of him each.
    const APART: f32 = std::f32::consts::TAU / 8.0;
    let steps = nth.div_ceil(2) as f32;
    if nth.is_multiple_of(2) { steps * APART } else { -steps * APART }
}

/// Behind him, away from his home, at the near end of its gun's band: where he falls it is there first. The `nth` of several has a side of its
/// own ([`round_him`]).
fn follow(him: &Hunted, nth: u32, cx: &Ctx) -> Step {
    let from_home = him.home.distance_xz(him.at).max(1.0);
    let (x, z) = ((him.at.x - him.home.x) / from_home, (him.at.z - him.home.z) / from_home);
    let (sin, cos) = round_him(nth).sin_cos();
    let away = (x * cos - z * sin, x * sin + z * cos);
    let near_m = cx.tuning.aim.combat.band(cx.bot.weapon.unwrap_or(WeaponKind::Rifle)).0;
    let Some(post) = cx.escort_post(him.at, away, near_m.max(cx.num(n::MEET_REACH_M))) else {
        return Step::Failed("no dry floor behind him");
    };
    if cx.me.feet.distance_xz(post) <= cx.num(n::MEET_REACH_M) { wait_at(post, him.at, cx) } else { cut_to(post, cx) }
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::Scenario;
    use super::super::super::{Go, Intent, Look};
    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::know::Source;
    use crate::v026g::bots::objective::{Mode, TeamMode};
    use crate::v026g::bots::signals::LifeSkill;
    use crate::v026g::bots::view::{ArtefactOnMap, HuntArtefact, HuntShown, RoundShown};

    /// The man with the artefact, 54 m from his base: the farther half of his way begins short of the ground by the base.
    const HIM: Vec3 = Vec3::new(20.0, 0.0, 34.0);
    const HIS_BASE: Vec3 = Vec3::new(74.0, 0.0, 30.0);
    const AT_HIM: TargetRef = TargetRef::Place(1);

    #[test]
    fn those_behind_one_man_have_a_side_of_him_each() {
        assert_eq!(round_him(0), 0.0, "one alone is straight behind him");
        let mut sides: Vec<f32> = (0..8).map(|nth| round_him(nth).rem_euclid(std::f32::consts::TAU).to_degrees()).collect();
        sides.sort_by(f32::total_cmp);
        assert!(sides.windows(2).all(|two| two[1] - two[0] > 44.0), "{sides:?}");
    }

    /// An enemy at [`HIM`] carries the artefact home; bot 0 stands at `me`, of a side with `living` bots.
    fn scene(me: Vec3, living: usize) -> Scenario {
        scene_with_his_base_at(HIS_BASE, me, living)
    }

    fn scene_with_his_base_at(his_base: Vec3, me: Vec3, living: usize) -> Scenario {
        let mut s = Scenario::field(Mode::Teams(TeamMode::ArtefactHunt));
        s.view.hunt = Some(HuntShown::awaited_for_test(s.view.clock, [Vec3::new(16.0, 0.0, 30.0), his_base]));
        s.bot(0, 0, me);
        for place in 2..=living {
            s.bot(place, 0, Vec3::new(10.0, 0.0, 2.0 * place as f32));
        }
        him_at(&mut s, HIM);
        s
    }

    fn him_at(s: &mut Scenario, at: Vec3) {
        s.enemy(1, 1, at, Some(Source::Hud));
        let hunt = s.view.hunt.as_mut().expect("the hunt's field has its picture");
        if let RoundShown::Play { of, .. } = &mut hunt.round {
            *of = HuntArtefact::OnMap(ArtefactOnMap::Carried { by: 1 });
        }
    }

    fn offered(s: &Scenario) -> Vec<Candidate> {
        s.candidates(0).into_iter().filter(|c| c.kind == PlayKind::Intercept).collect()
    }

    fn keys(s: &Scenario) -> Vec<u32> {
        offered(s).iter().filter_map(|c| Some(c.slot?.key)).collect()
    }

    fn slot(key: u32) -> Option<SlotKey> {
        Some(SlotKey { kind: PlayKind::Intercept, key })
    }

    /// Where the steps go to.
    fn goals(steps: &[Step]) -> Vec<Vec3> {
        let goal = |step: &Step| match step {
            Step::Continue(Intent { go: Go::To { at, .. }, .. }) => Some(*at),
            _ => None,
        };
        steps.iter().filter_map(goal).collect()
    }

    /// Every carry is an alarm for as many of the side as its jobs say, a post each, and for a bot of the lowest skill no
    /// less than for any other.
    #[test]
    fn half_of_the_living_get_a_post_each_and_every_one_is_an_alarm() {
        let ahead = Vec3::new(44.0, 0.0, 32.0);
        let mut s = scene(ahead, 8);
        s.skill = LifeSkill::even(0.0).tactics;
        // The field has one passage: with four sent there is no third post, and the last is the one behind him.
        let want: [(usize, &[u32]); 4] = [(8, &[0, 1, 3]), (3, &[0, 1]), (2, &[0]), (1, &[0])];
        for (living, keys_of_them) in want {
            s.view.places.iter_mut().filter(|body| body.bot && body.place > living).for_each(|body| body.alive = false);
            let found = offered(&s);
            assert_eq!(keys(&s), keys_of_them, "{living} alive");
            assert!(found.iter().all(|c| c.rank == Rank::Alarm && c.target == AT_HIM), "{found:#?}");
        }
    }

    /// The nearer bot is the likelier one, though it be a cautious one: each character is worth the same here.
    #[test]
    fn who_goes_is_told_by_nearness_and_not_by_character() {
        let score = |me: Vec3, push: f32| {
            let mut s = scene(me, 8);
            let character = s.personality;
            s.tuning.personalities[character].push = push;
            offered(&s).iter().map(|c| c.score.get()).fold(0.0, f32::max)
        };
        let (near, far) = (Vec3::new(44.0, 0.0, 32.0), Vec3::new(74.0, 0.0, 34.0));
        assert_eq!(score(near, 0.6), score(near, 1.6));
        let [near, far] = [score(near, 0.6), score(far, 1.6)];
        assert!(near > far && far > 0.0, "{near} and {far}");
    }

    /// Not ahead of him: only the post behind is its.
    #[test]
    fn a_bot_he_gets_past_first_is_not_sent_ahead() {
        let mut s = scene(Vec3::new(4.0, 0.0, 4.0), 8);
        assert_eq!(keys(&s), [3]);
        s.view.places.iter_mut().filter(|body| body.bot && body.place > 3).for_each(|body| body.alive = false);
        assert!(keys(&s).is_empty(), "two are sent, both ahead");
    }

    #[test]
    fn it_holds_a_point_ahead_of_him_and_never_runs_at_him() {
        let mut s = scene(Vec3::new(44.0, 0.0, 32.0), 4);
        for key in [0, 1] {
            s.slot = slot(key);
            let steps = s.run(0, PlayKind::Intercept, AT_HIM, 40, 300, 4.5);
            let goals = goals(&steps);
            assert_eq!(goals.len(), 40, "it stays while he stays: {:?}", steps.last());
            assert!(goals.iter().all(|at| at == &goals[0] && at.distance_xz(HIM) > 5.0), "{key}: {goals:?}");
            let Some(Step::Continue(last)) = steps.last() else { panic!("{steps:?}") };
            assert!(last.fire && matches!(last.look, Look::At(at) if at == HIM), "{last:?}");
        }
    }

    /// No post ahead of him lies by his base while he is far from it; when he is nearly home one does.
    #[test]
    fn nobody_waits_by_his_base_before_he_is_nearly_there() {
        let mut s = scene_with_his_base_at(Vec3::new(64.0, 0.0, 30.0), Vec3::new(34.0, 0.0, 32.0), 4);
        let by_his_base = |s: &Scenario| {
            let cx = s.cx(0);
            let him = cx.hunted(&Carry { item: Carried::Artefact, carrier: Some(1) }).expect("the maps show him");
            let ahead = [Post::Near, Post::Deep].into_iter().flat_map(|post| cx.intercept_points(post, &him));
            ahead.filter(|(_, at)| at.distance_xz(him.home) < BASE_KEEP_M).count()
        };
        assert_eq!(by_his_base(&s), 0, "44 m from it");
        him_at(&mut s, Vec3::new(30.0, 0.0, 33.0));
        assert!(by_his_base(&s) > 0, "34 m from it");
    }

    /// He walks past it: it does not run after him.
    #[test]
    fn with_him_past_it_the_play_ends() {
        let mut s = scene(Vec3::new(44.0, 0.0, 32.0), 4);
        s.slot = slot(0);
        s.run(0, PlayKind::Intercept, AT_HIM, 10, 300, 4.5);
        him_at(&mut s, Vec3::new(58.0, 0.0, 30.0));
        s.view.places[0].feet = Vec3::new(4.0, 0.0, 4.0);
        let steps = s.run(0, PlayKind::Intercept, AT_HIM, 10, 300, 4.5);
        assert!(matches!(steps[..], [Step::Done(_)]), "{steps:?}");
        assert_eq!(keys(&s), [3], "only the post behind him is left");
    }

    #[test]
    fn the_one_behind_follows_him_from_his_far_side() {
        let mut s = scene(Vec3::new(4.0, 0.0, 34.0), 8);
        s.slot = slot(3);
        for at in [HIM, Vec3::new(34.0, 0.0, 33.0)] {
            him_at(&mut s, at);
            let goals = goals(&s.run(0, PlayKind::Intercept, AT_HIM, 6, 300, 4.5));
            assert!(!goals.is_empty() && goals.iter().all(|goal| goal.distance_xz(HIS_BASE) > at.distance_xz(HIS_BASE)), "{at:?}: {goals:?}");
        }
    }

    /// The commander gives a fallen mate's post to the next bot without a new start of its play: it goes to that post.
    #[test]
    fn it_goes_to_the_post_of_the_slot_it_has_now() {
        let s = &mut scene(Vec3::new(44.0, 0.0, 32.0), 4);
        let mut rng = crate::v026g::bots::rng::Rng::new(3);
        let mut state = super::super::start(AT_HIM, &s.cx(0), &mut rng);
        let mut goal = |s: &Scenario| goals(&[super::super::step(&mut state, AT_HIM, &s.cx(0), &mut rng)])[0];
        s.slot = slot(1);
        let deep = goal(s);
        s.slot = slot(0);
        let near = goal(s);
        assert!(near.distance_xz(HIM) + 10.0 <= deep.distance_xz(HIM), "{near:?} {deep:?}");
    }
}
