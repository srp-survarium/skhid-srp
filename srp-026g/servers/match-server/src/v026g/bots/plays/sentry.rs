//! A man at his post: he goes to it, stands there, and looks at one thing after another. Which post he has is given to him
//! ([`Post`], `Bots::give_duty`), and as long as he has one he is offered nothing that he would rather do. Who lies in
//! wait there gets down at it and does not fire.

use std::time::Duration;

use mission::words::Base;

use super::duty::Duty;
use super::look_into::far_towards;
use super::{Candidate, Ctx, Family, Has, Intent, Look, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Then, Vec3};
use crate::v026g::bots::alert::Bearing;
use crate::v026g::bots::kin::forward;
use crate::v026g::bots::know::is_at;
use ::mission::words::GoPace;
use crate::v026g::bots::tuning::Tuning;

/// A place to stand, and what there is to see from it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Post {
    pub(crate) at: Vec3,
    /// The things he looks at by turns, each its place on the ground. None: he looks about.
    pub(crate) looks: Vec<Vec3>,
    /// How a `go` of the story has him go there; None: as he walks of himself.
    pub(crate) pace: Option<GoPace>,
    /// The stance of the pose in which he stays there while nothing is wrong. None: he has no pose, and only stands.
    pub(crate) pose: Option<Base>,
    /// The seat on which he has that pose. Then `at` is where his boots are, and the one thing of `looks` is ahead of it.
    pub(crate) seat: Option<SitsOn>,
}

/// A seat of the map, as a man sits on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SitsOn {
    /// Over his boots, metres.
    pub(crate) height_m: f32,
    /// How long he takes to get up from it.
    pub(crate) rises: Duration,
}

impl Post {
    /// Whether whoever stands at `feet` is at it.
    pub(in super::super) fn is_there(&self, feet: Vec3, tuning: &Tuning) -> bool {
        is_at(feet, self.at, self.at_m(tuning))
    }

    fn at_m(&self, tuning: &Tuning) -> f32 {
        tuning.number(if self.seat.is_some() { n::SEAT_AT_M } else { n::AT_M })
    }

    /// Whether whoever stands at `feet` and looks `yaw` has turned as he is to before he sits. Who has no seat has nothing
    /// to turn to.
    pub(in super::super) fn has_turned(&self, feet: Vec3, yaw: f32) -> bool {
        let Some(&ahead) = self.seat.and_then(|_| self.looks.first()) else {
            return true;
        };
        let [x, z] = forward(yaw);
        let (to_x, to_z) = (ahead.x - feet.x, ahead.z - feet.z);
        x * to_x + z * to_z >= to_x.hypot(to_z) * TURNED
    }
}

/// He has turned as his seat faces when he looks within this of it: the cosine of 10 degrees.
const TURNED: f32 = 0.985;

super::num::numbers! { Sentry {
    /// He stands at his post when he is this near it, metres.
    AT_M = 1.0,
    /// And at the spot of a motion of two when he is this near it: the hands of the two have to meet.
    MEET_AT_M = 0.1,
    /// On a seat he has to be this near, or he sits beside it, metres.
    SEAT_AT_M = 0.2,
    /// He looks at one thing for a time between these two, seconds.
    LOOK_MIN_S = 2.0,
    LOOK_MAX_S = 5.0,
    /// Who has nothing to see turns to a side at most this far from the one before, radians.
    TURNS_BY = 1.1,
}}

fn tuning() -> PlayTuning {
    PlayTuning { rank: Rank::Alarm, considerations: Vec::new(), numbers: Default::default() }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Sentry,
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

/// A calm man who is told to go calmly stands when he is there.
fn legs(pace: Option<GoPace>) -> Pace {
    match pace {
        None => Pace::Walk,
        Some(GoPace::Calm) => Pace::Calm(Then::Stands),
        Some(GoPace::Run) => Pace::Run,
    }
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if let Some(post) = given(cx) {
        out.extend(cx.candidate(PlayKind::Sentry, TargetRef::Point(post.at), None));
    }
}

fn given<'a>(cx: &Ctx<'a>) -> Option<&'a Post> {
    Duty::now(cx).and_then(Duty::post)
}

/// What a calm man looks at now, and until when. All of it comes from the time and from numbers of its own: a copy of it, asked about a
/// later time, says where he will look then.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Gaze {
    numbers: Rng,
    at: Sight,
    until: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sight {
    /// This one of the things that he has to see.
    Thing(usize),
    /// He has nothing to see, and looks about.
    Side(Bearing),
}

impl Gaze {
    /// Of a man who has only just begun to look at the first thing.
    #[cfg(test)]
    pub(in super::super) fn just_begun() -> Self {
        Self { numbers: Rng::new(1), at: Sight::Thing(0), until: u32::MAX }
    }

    pub(super) fn begins(things: &[Vec3], cx: &Ctx, rng: &mut Rng) -> Self {
        let mut numbers = rng.fork();
        let at = if things.is_empty() { Sight::Side(Bearing(cx.me.yaw)) } else { Sight::Thing(numbers.below(things.len())) };
        let until = cx.now + lasts_ms(cx, &mut numbers);
        Self { numbers, at, until }
    }

    /// Where he looks now: from one thing to the next, or from one side to another.
    pub(super) fn rests_on(&mut self, things: &[Vec3], cx: &Ctx) -> Look {
        if things.is_empty() != matches!(self.at, Sight::Side(_)) {
            *self = Self::begins(things, cx, &mut self.numbers);
        }
        // Each look begins when the one before was over, not when he thinks next: so he and his copy keep the same times.
        while cx.now >= self.until {
            self.at = match self.at {
                Sight::Thing(thing) => Sight::Thing(thing + 1),
                Sight::Side(Bearing(yaw)) => {
                    if cx.bot.in_scene {
                        Sight::Side(Bearing(yaw))
                    } else {
                        let by = cx.num(n::TURNS_BY);
                        Sight::Side(Bearing(yaw + self.numbers.range(-by, by)))
                    }
                }
            };
            self.until += lasts_ms(cx, &mut self.numbers);
        }
        Look::At(match self.at {
            Sight::Thing(thing) => things[thing % things.len()],
            Sight::Side(side) => far_towards(side, cx),
        })
    }
}

/// How long he looks at one thing: drawn for each man, so that no two at one fire turn their heads together.
fn lasts_ms(cx: &Ctx, numbers: &mut Rng) -> u32 {
    let seconds = numbers.range(cx.num(n::LOOK_MIN_S), cx.num(n::LOOK_MAX_S));
    ((seconds * 1000.0) as u32).max(1)
}

pub(crate) type State = Gaze;

pub(super) fn start(_target: TargetRef, cx: &Ctx, rng: &mut Rng) -> State {
    Gaze::begins(given(cx).map_or(&[], |post| &post.looks), cx, rng)
}

pub(super) fn step(state: &mut State, target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let Some(post) = given(cx).filter(|post| target == TargetRef::Point(post.at)) else {
        return Step::Done("the post is his no more");
    };
    let lies = Duty::now(cx).is_some_and(Duty::lies_in_wait);
    let meets = matches!(Duty::now(cx), Some(Duty::Meet(_)));
    let intent = if meets && !is_at(cx.me.feet, post.at, cx.num(n::MEET_AT_M)) {
        Intent { exact_arrive_m: Some(cx.num(n::MEET_AT_M)), ..Intent::to(post.at, Pace::Walk).within(0.0) }
    } else if !meets && !post.is_there(cx.me.feet, cx.tuning) {
        Intent::to(post.at, legs(post.pace)).within(post.at_m(cx.tuning))
    } else {
        let stands = Intent::stay().looking(state.rests_on(&post.looks, cx));
        let crouches = lies || post.pose == Some(Base::Crouch) && cx.bot.at_peace && post.has_turned(cx.me.feet, cx.me.yaw);
        if crouches { stands.crouched() } else { stands }
    };
    Step::Continue(if lies { intent.hold_fire() } else { intent })
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::know::Source;
    use crate::v026g::bots::objective::{Mode, TeamMode};

    const POST: Vec3 = Vec3::new(20.0, 0.0, 30.0);
    const GATE: Vec3 = Vec3::new(40.0, 0.0, 10.0);
    const ROAD: Vec3 = Vec3::new(70.0, 0.0, 30.0);
    const FIRE: Vec3 = Vec3::new(22.0, 0.0, 30.0);

    /// A bot 10 m from its post.
    fn field(looks: &[Vec3]) -> Scenario {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(10.0, 0.0, 30.0));
        s.duty = Some(Duty::Post(Post { at: POST, looks: looks.to_vec(), pace: None, pose: None, seat: None }));
        s
    }

    fn looks_of(steps: &[Step]) -> Vec<Look> {
        steps
            .iter()
            .map(|step| match step {
                Step::Continue(intent) => intent.look,
                Step::Done(why) | Step::Failed(why) => panic!("{why}"),
            })
            .collect()
    }

    #[test]
    fn who_is_to_sit_has_turned_only_when_he_looks_as_his_seat_faces() {
        let north = Vec3::new(POST.x, 0.0, POST.z + 20.0);
        let sits_on = SitsOn { height_m: 0.4, rises: Duration::from_secs(2) };
        let seat = Post { at: POST, looks: vec![north], pace: None, pose: Some(Base::Crouch), seat: Some(sits_on) };
        assert!(seat.has_turned(POST, 0.0) && !seat.has_turned(POST, 0.3) && !seat.has_turned(POST, std::f32::consts::PI));
        assert!(Post { seat: None, ..seat }.has_turned(POST, 0.3), "who has no seat has nothing to turn to");
    }

    #[test]
    fn he_goes_to_his_post_and_looks_from_one_thing_to_the_next() {
        let mut s = field(&[GATE, ROAD, FIRE]);
        let target = TargetRef::Point(POST);
        let looks = looks_of(&s.run(0, PlayKind::Sentry, target, 600, 100, 1.5));
        assert!((s.view.places[0].feet.distance_xz(POST)) <= 1.0);
        let there = looks.iter().position(|&look| look != Look::Path).expect("he gets there");
        assert!((60..=70).contains(&there), "9 m at 1.5 m/s: {there}");
        // How long he looked at each thing, tenths of a second, but for the first, which began on his way, and the last.
        let turns: Vec<(Look, usize)> = looks[there..].chunk_by(|a, b| a == b).map(|same| (same[0], same.len())).collect();
        assert!(turns.len() > 6, "{turns:?}");
        for pair in turns.windows(2) {
            let next = |look| [GATE, ROAD, FIRE].map(Look::At).into_iter().cycle().skip_while(|&at| at != look).nth(1);
            assert_eq!(Some(pair[1].0), next(pair[0].0));
        }
        for (look, tenths) in &turns[1..turns.len() - 1] {
            assert!((20..=51).contains(tenths), "{look:?} for {tenths}");
        }
    }

    #[test]
    fn with_one_thing_to_see_he_keeps_his_eyes_on_it_and_with_none_he_looks_from_side_to_side() {
        let sides = |looks| {
            let mut s = field(looks);
            s.view.places[0].feet = POST;
            let mut looks = looks_of(&s.run(0, PlayKind::Sentry, TargetRef::Point(POST), 600, 100, 1.5));
            looks.dedup();
            looks
        };
        assert_eq!(sides(&[GATE]), [Look::At(GATE)]);
        let about = sides(&[]);
        assert!((7..=20).contains(&about.len()) && about.iter().all(|look| matches!(look, Look::At(_))), "a minute: {about:?}");
    }

    #[test]
    fn while_in_a_scene_with_nothing_to_see_he_holds_his_yaw() {
        let mut s = field(&[]);
        s.view.places[0].feet = POST;
        s.view.places[0].yaw = 0.7;
        s.in_scene = true;
        let mut looks = looks_of(&s.run(0, PlayKind::Sentry, TargetRef::Point(POST), 600, 100, 1.5));
        looks.dedup();
        assert_eq!(looks.len(), 1, "expected constant yaw while in_scene: {looks:?}");
        assert!(matches!(looks[0], Look::At(_)));
    }

    #[test]
    fn at_his_post_he_crouches_in_a_crouched_pose_only_while_nothing_worries_him() {
        let crouches = |pose, at_peace| {
            let mut s = field(&[GATE]);
            s.duty = Some(Duty::Post(Post { at: POST, looks: vec![GATE], pace: None, pose, seat: None }));
            s.at_peace = at_peace;
            s.view.places[0].feet = POST;
            let steps = s.run(0, PlayKind::Sentry, TargetRef::Point(POST), 10, 100, 1.5);
            let Some(Step::Continue(intent)) = steps.last() else { panic!("{steps:?}") };
            intent.crouch
        };
        assert!(crouches(Some(Base::Crouch), true));
        assert!(!crouches(Some(Base::Crouch), false), "a trouble has come");
        assert!(!crouches(Some(Base::Stand), true) && !crouches(None, true));
    }

    /// The post is a storey above him: he is as near to it across the ground as whoever stands there.
    #[test]
    fn right_under_his_post_he_is_not_there_and_goes_up() {
        let upstairs = POST + Vec3::new(0.0, 3.0, 0.0);
        let mut s = field(&[GATE]);
        s.duty = Some(Duty::Post(Post { at: upstairs, looks: vec![GATE], pace: None, pose: None, seat: None }));
        let mut goes_from = |feet| {
            s.view.places[0].feet = feet;
            match s.run(0, PlayKind::Sentry, TargetRef::Point(upstairs), 1, 100, 0.0)[..] {
                [Step::Continue(Intent { go, .. })] => go,
                ref other => panic!("{other:?}"),
            }
        };
        assert!(matches!(goes_from(POST), Go::To { at, .. } if at == upstairs));
        assert_eq!(goes_from(upstairs), Go::Stay);
    }

    /// The times at which he thinks change nothing of it.
    #[test]
    fn a_copy_of_his_gaze_asked_about_a_later_time_looks_where_he_then_looks() {
        for things in [&[GATE, ROAD, FIRE][..], &[]] {
            let mut s = field(things);
            let mut his = Gaze::begins(things, &s.cx(0), &mut Rng::new(5));
            let mut copy = his.clone();
            let (now, then) = (s.view.clock, s.view.clock + 20_000);
            s.view.clock = then;
            let ahead = copy.rests_on(things, &s.cx(0));
            for think in (now..then).step_by(310) {
                s.view.clock = think;
                his.rests_on(things, &s.cx(0));
            }
            s.view.clock = then;
            assert_eq!(his.rests_on(things, &s.cx(0)), ahead);
        }
    }

    /// Whoever has a post holds it, though an enemy is near; whoever has none is not offered it.
    #[test]
    fn it_is_the_first_thing_he_would_do_while_the_post_is_his() {
        let mut s = field(&[GATE]);
        s.enemy(1, 1, Vec3::new(35.0, 0.0, 30.0), Some(Source::Seen));
        assert_eq!(s.candidates(0)[0].kind, PlayKind::Sentry);
        s.duty = None;
        let target = TargetRef::Point(POST);
        assert!(s.candidates(0).iter().all(|candidate| candidate.kind != PlayKind::Sentry));
        assert!(matches!(s.run(0, PlayKind::Sentry, target, 1, 100, 1.5)[..], [Step::Done(_)]));
    }
}
