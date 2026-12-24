//! Intercept against a carrier who can shoot (his gun is in his hands: Artifact Hunt's). Each bot that goes has a post by its slot
//! ([`super::posts`]). Ahead of him it holds a point of his way that it reaches before him and fights from there, and it never runs at him;
//! one that is there before him on no point of its post is not sent there and fights where it is. Behind him it follows.

use std::sync::Arc;

use super::super::{Candidate, Ctx, Place, PlayKind, Rank, SlotKey, Step, TargetRef, Vec3};
use super::posts::{Post, along, posts_at};
use super::{Carry, Run, cut_to, n, wait_at};
use crate::v026g::bots::lane_draw::TwoLanes;
use crate::v026g::bots::objective::BASE_KEEP_M;
use crate::v026g::bots::reflex::WeaponKind;

/// The carrier as the bot knows him now.
struct Hunted {
    who: Place,
    at: Vec3,
    home: Vec3,
    /// The ways he may take home from where he is; none: no way is known.
    lanes: Option<Arc<TwoLanes>>,
}

impl Hunted {
    /// How far he is from `point`, one of either of his ways ahead of him, metres.
    fn metres_to(&self, point: Vec3) -> Option<f32> {
        let lanes = self.lanes.as_deref()?;
        let mut ways = std::iter::once(&lanes.first).chain(&lanes.second);
        ways.find_map(|way| along(way, self.at, self.home).find(|&(_, at)| at == point)).map(|(metres, _)| metres)
    }
}

/// What the bot does about him.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// Sent to him, and to no post yet.
    Sent,
    /// Ahead of him, at the point `held` of `post` or on the way there.
    Hold { held: Held, post: Post },
    /// Behind him.
    Follow,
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
        Some(Hunted { who, at, home, lanes: self.memo.lanes_home(self.tactics, at, home, his_side) })
    }

    /// The posts at him that the side's bots take now, each with its slot's key.
    fn intercept_posts(&self, carry: &Carry, him: &Hunted) -> Vec<(u32, Post)> {
        let jobs = self.view.objective().jobs(self.view, self.me.side, &self.tuning.hunt.jobs);
        let there_is = |post| post == Post::Behind || !self.intercept_points(post, him).is_empty();
        posts_at(carry.item, jobs.map_or(0, |jobs| jobs.for_carrier.into()), there_is)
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
/// his carry is one (`ObjectiveMap::carrier_alarm`).
pub(super) fn candidates(cx: &Ctx, carry: &Carry, alarm: bool, out: &mut Vec<Candidate>) {
    let Some(him) = cx.hunted(carry) else {
        return;
    };
    for (key, post) in cx.intercept_posts(carry, &him) {
        // Once sent, it goes on for as long as it is there before him at all.
        let lead_s = if cx.intercepts_in(key) { 0.0 } else { cx.num(n::LEAD_MIN_S) };
        let reach = match post {
            Post::Behind => Some(cx.intercept_reach_behind(him.at, him.home, cx.carrier_mps())),
            Post::Ahead | Post::Near | Post::Deep | Post::OtherWay => {
                cx.intercept_point(post, &him, lead_s).map(|_| cx.num(n::REACH_CUT))
            }
        };
        if let Some(mut candidate) = reach.and_then(|reach| cx.intercept_candidate(TargetRef::Place(him.who), key, reach)) {
            if alarm {
                candidate.rank = Rank::Alarm;
            }
            out.push(candidate);
        }
    }
}

/// To its post. That is its slot's of now: when a mate ahead falls, the commander gives his to the next.
pub(super) fn step(state: &mut State, run: Run, carry: &Carry, cx: &Ctx) -> Step {
    let Some(him) = cx.hunted(carry) else {
        return Step::Failed("lost him");
    };
    let Some((_, post)) = cx.intercept_posts(carry, &him).into_iter().find(|&(key, _)| cx.intercepts_in(key)) else {
        return Step::Done("nobody is sent there any more");
    };
    if post == Post::Behind {
        *state = State::Follow;
        return follow(&him, cx);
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

/// Behind him, away from his home, at the near end of its gun's band: where he falls it is there first.
fn follow(him: &Hunted, cx: &Ctx) -> Step {
    let from_home = him.home.distance_xz(him.at).max(1.0);
    let away = ((him.at.x - him.home.x) / from_home, (him.at.z - him.home.z) / from_home);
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
