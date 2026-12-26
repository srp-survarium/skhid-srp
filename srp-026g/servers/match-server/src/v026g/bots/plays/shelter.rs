//! A man who cannot answer a fire, or is not to, gets out of it: one with a duty whose hands are full or whose duty has him keep
//! out of fights, and one on whom no gun is seen. When an enemy who can see him is near or shooting, when a bullet strikes by
//! him, or when he is hit, he goes to the nearest cover from them, or down where he stands, says so once, and stays until it has
//! been quiet for a while and nobody near has a line to the way that he has to go on. His duty goes on after that.
//!
//! A man whose profile has him duck, and who can answer and may leave, gets down where he stands for a bullet that strikes by
//! him, faces the shooter and says nothing.
//!
//! A man who never leaves his post gets down where he stands. One of those who can answer does so only when he is shot at, not
//! for an enemy who is merely near; he faces the shooter, fires as ever and says nothing.

use mission::words::Bark;

use super::duty::{Duty, InAFight};
use super::follow::distance;
use super::search_area::search_spots;
use super::{
    Candidate, Ctx, Family, Has, Intent, Look, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Step,
    TargetRef, Vec3,
};
use crate::v026g::bots::rays;
use crate::v026g::bots::view::{QuietShot, Sound, SoundKind};

super::num::numbers! { Shelter {
    /// An enemy who shoots from no further than this, with a line to him, has him duck, metres.
    FIRED_M = 40.0,
    /// An alarmed enemy this near with a line to him does so too, metres.
    NEAR_M = 25.0,
    /// A bullet that passes this close does, from however far, metres.
    STRUCK_M = 3.0,
    /// A shot or a hit counts for this long, seconds.
    FRESH_S = 1.0,
    /// He gets up after it has been quiet for this long, seconds.
    QUIET_S = 3.0,
    /// He goes no further for cover, metres.
    COVER_M = 8.0,
    /// Of the way that he has to go on, this much is looked over before he gets up, metres.
    LOOKS_AHEAD_M = 30.0,
}}

/// The eye of a standing man over his feet, metres.
const EYE_M: f32 = 1.6;
/// The way ahead is looked at every so far, metres.
const SAMPLE_M: f32 = 4.0;
/// Over the ground, what of a crouching man or one on his way is seen, metres.
const BODY_M: f32 = 1.0;
/// He has come to his cover when he is this near it, metres.
const REACHED_M: f32 = 1.0;

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Protect,
        considerations: Vec::new(),
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Shelter,
    family: Family::None,
    seeks_fight: false,
    holds_angle: false,
    takes_post: false,
    keeps_alive: true,
    attacks_container: false,
    needs: Has::Itself,
    tuning,
    numbers: NUMBERS,
};

/// How it is with a man who gets down from a fire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shelterer {
    /// He has no gun to answer with, or is not to.
    cannot_answer: bool,
    /// He goes to no cover.
    stays_put: bool,
    /// Only a bullet that strikes by him or a hit has him down, no shot that is merely near.
    only_struck: bool,
}

/// None: he is not one who gets down.
fn shelterer(cx: &Ctx) -> Option<Shelterer> {
    let has_no_answer = |duty: &Duty| cx.me.carried.hands_full() || duty.in_a_fight() == InAFight::KeepsOut;
    let cannot_answer = cx.bot.is_unarmed || Duty::now(cx).is_some_and(has_no_answer);
    let only_struck = cx.bot.ducks && !cannot_answer && !cx.bot.keeps_to_post;
    let stays_put = cx.bot.keeps_to_post || only_struck;
    (cannot_answer || stays_put).then_some(Shelterer { cannot_answer, stays_put, only_struck })
}

fn sees_him(from: Vec3, cx: &Ctx) -> bool {
    rays::visible(&cx.tactics.world.sight, from, cx.me.chest())
}

/// Where the enemies are whom he has to hide from now; none: he is in no danger. A hit with no shooter to be seen is a danger
/// too, with nobody to hide from. An enemy who is only near is one for a man who cannot answer him.
fn danger(cx: &Ctx, who: Shelterer) -> Option<Vec<Vec3>> {
    let fresh_ms = (cx.num(n::FRESH_S) * 1000.0) as u32;
    let is_fresh = |time: u32| cx.now.saturating_sub(time) <= fresh_ms;
    let is_foes = |place| {
        cx.view
            .place(place)
            .is_some_and(|by| cx.view.is_foe(cx.me.side, by))
    };
    let eye = |feet: Vec3| feet + Vec3::new(0.0, EYE_M, 0.0);
    let near = cx
        .bot
        .hunters
        .iter()
        .filter(|&&at| who.cannot_answer && distance(at, cx.me.feet) <= cx.num(n::NEAR_M))
        .map(|&at| eye(at));
    let fired = cx.view.sounds.iter().filter(|sound| {
        !who.only_struck && sound.kind == SoundKind::Shot && is_fresh(sound.time) && is_foes(sound.from)
    });
    let fired = fired
        .filter(|sound| distance(sound.at, cx.me.feet) <= cx.num(n::FIRED_M))
        .map(|sound| eye(sound.at));
    let mut from: Vec<Vec3> = near.chain(fired).filter(|&at| sees_him(at, cx)).collect();
    let loud = cx.view.sounds.iter().filter(|sound| sound.kind == SoundKind::Shot && !sound.is_quiet_shot());
    let loud = loud.filter_map(|sound| bullet_of(sound, cx));
    let passes = cx
        .view
        .quiet_shots
        .iter()
        .copied()
        .chain(loud)
        .filter(|shot| is_fresh(shot.time) && is_foes(shot.by));
    let passes = passes.filter(|shot| strikes_by(shot, cx));
    from.extend(passes.map(|shot| shot.eye));
    let is_hit = cx.bot.hit_ms.is_some_and(is_fresh);
    (is_hit || !from.is_empty()).then_some(from)
}

/// The bullet of a gun that everybody hears, along the way that its shooter looks.
fn bullet_of(sound: &Sound, cx: &Ctx) -> Option<QuietShot> {
    let by = cx.view.place(sound.from)?;
    Some(QuietShot { by: sound.from, time: sound.time, eye: by.eye(), yaw: by.yaw, pitch: by.pitch })
}

/// Whether the bullet comes close to him, with nothing to stop it before.
fn strikes_by(shot: &QuietShot, cx: &Ctx) -> bool {
    let nearest = shot.nearest_to(cx.me.chest());
    (cx.me.chest() - nearest).length() <= cx.num(n::STRUCK_M) && rays::visible(&cx.tactics.world.sight, shot.eye, nearest)
}

/// Where his duty takes him from here, if it takes him anywhere.
fn goes_on_to(cx: &Ctx) -> Vec<Vec3> {
    match Duty::now(cx) {
        Some(Duty::Carry(carry)) => carry.goes_on_to().into_iter().collect(),
        Some(Duty::Lead(lead)) => lead.goes_on_to(cx.me.feet, REACHED_M),
        Some(Duty::Post(_) | Duty::Round(_) | Duty::Follow(_) | Duty::LieInWait(_) | Duty::Hunt(_) | Duty::Meet(_)) | None => Vec::new(),
    }
}

/// Whether an enemy near it has a line to the way that he has to go on.
fn is_way_watched(cx: &Ctx) -> bool {
    let along = |to: Vec3| {
        let length = distance(cx.me.feet, to);
        let way = (to - cx.me.feet) * (1.0 / length.max(SAMPLE_M));
        let looked = length.min(cx.num(n::LOOKS_AHEAD_M));
        (1..).map(|step| step as f32 * SAMPLE_M).take_while(move |&at| at <= looked).map(move |at| cx.me.feet + way * at)
    };
    let is_seen_by = |point: Vec3, hunter: Vec3| {
        let eye = hunter + Vec3::new(0.0, EYE_M, 0.0);
        distance(hunter, point) <= cx.num(n::NEAR_M) && rays::visible(&cx.tactics.world.sight, eye, point + Vec3::new(0.0, BODY_M, 0.0))
    };
    let mut points = goes_on_to(cx).into_iter().flat_map(along);
    points.any(|point| cx.bot.hunters.iter().any(|&hunter| is_seen_by(point, hunter)))
}

/// The nearest place about to which he can go and that none of these sees.
fn cover_from(threats: &[Vec3], cx: &Ctx) -> Vec3 {
    let hidden = |spot: &Vec3| {
        threats.iter().all(|&from| {
            !rays::visible(
                &cx.tactics.world.sight,
                from,
                *spot + Vec3::new(0.0, 1.0, 0.0),
            )
        })
    };
    let spots = search_spots(cx, cx.me.feet, cx.num(n::COVER_M)).into_iter();
    let covers = spots.filter(|&spot| cx.can_go(spot) && hidden(&spot));
    let nearest = covers.min_by(|one, other| {
        one.distance_xz(cx.me.feet)
            .total_cmp(&other.distance_xz(cx.me.feet))
    });
    nearest.unwrap_or(cx.me.feet)
}

#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct State {
    cover: Vec3,
    /// The shooter whom he faces, if he can answer him: the last one seen to have a line to him.
    faces: Option<Vec3>,
    /// When he was last in danger.
    danger_ms: u32,
    has_said: bool,
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    let is_down = cx
        .bot
        .current
        .is_some_and(|(kind, ..)| kind == PlayKind::Shelter);
    if shelterer(cx).is_some_and(|who| is_down || danger(cx, who).is_some()) {
        out.extend(cx.candidate(PlayKind::Shelter, TargetRef::None, None));
    }
}

pub(super) fn start(_target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> State {
    let cover = shelterer(cx).filter(|who| !who.stays_put).and_then(|who| danger(cx, who));
    State {
        cover: cover.map_or(cx.me.feet, |threats| cover_from(&threats, cx)),
        faces: None,
        danger_ms: cx.now,
        has_said: false,
    }
}

pub(super) fn step(state: &mut State, _target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let Some(who) = shelterer(cx) else {
        return Step::Done("he can answer a fire again");
    };
    let threats = danger(cx, who);
    if !who.cannot_answer {
        // A look at a point goes to a body's height over it: at the shooter's feet, under the eye that was seen.
        let feet = |eye: &Vec3| *eye - Vec3::new(0.0, EYE_M, 0.0);
        state.faces = threats.as_ref().and_then(|from| from.first()).map(feet).or(state.faces);
    }
    if threats.is_some() || is_way_watched(cx) {
        state.danger_ms = cx.now;
    } else if cx.now.saturating_sub(state.danger_ms) >= (cx.num(n::QUIET_S) * 1000.0) as u32 {
        return Step::Done("it is quiet again");
    }
    let intent = if cx.me.feet.distance_xz(state.cover) > REACHED_M {
        Intent::to(state.cover, Pace::Cruise)
    } else {
        Intent::stay().looking(state.faces.map_or(Look::Around, Look::At))
    };
    let says = (who.cannot_answer && !state.has_said).then_some(Bark::StaysDown);
    state.has_said = true;
    Step::Continue(intent.crouched().saying(says))
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use super::super::carry::{Carry, Task};
    use super::super::duty::Told;
    use super::super::lead::{How, Keeps, Lead};
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::objective::Mode;
    use crate::v026g::bots::geom::yaw_to;
    use crate::v026g::bots::view::Place;

    const HIM: Place = 0;
    const HUNTER: Vec3 = Vec3::new(10.0, 0.0, 0.0);

    fn carrier() -> Scenario {
        let mut s = Scenario::field(Mode::Mission);
        s.bot(HIM, 0, Vec3::ZERO).carried = Carried::Battery(0);
        s.duty = Some(Duty::Carry(Carry {
            task: Task::Stays,
            takes_s: 3.0,
            low: None,
            high: None,
        }));
        s
    }

    fn is_offered(s: &Scenario) -> bool {
        let mut out = Vec::new();
        candidates(&s.cx(HIM), &mut out);
        !out.is_empty()
    }

    fn does_at(state: &mut State, s: &mut Scenario, now: u32) -> Option<Intent> {
        s.view.clock = now;
        match step(state, TargetRef::None, &s.cx(HIM), &mut Rng::new(1)) {
            Step::Continue(intent) => Some(intent),
            Step::Done(_) | Step::Failed(_) => None,
        }
    }

    #[test]
    fn with_full_hands_he_ducks_from_an_enemy_who_is_near_and_with_free_hands_does_not() {
        let mut s = carrier();
        assert!(!is_offered(&s), "nobody is near");
        s.hunters = vec![HUNTER];
        assert!(is_offered(&s));
        s.view.places[HIM].carried = Carried::Nothing;
        assert!(!is_offered(&s));
    }

    #[test]
    fn a_guide_who_keeps_out_of_fights_ducks_with_free_hands_too() {
        let mut s = carrier();
        s.view.places[HIM].carried = Carried::Nothing;
        s.hunters = vec![HUNTER];
        for (in_a_fight, ducks) in [(InAFight::Joins, false), (InAFight::KeepsOut, true)] {
            s.duty = Some(Duty::Lead(Lead { way: Vec::new(), how: How::Cover, in_a_fight, keeps: Keeps::default(), told: Told::ToCome }));
            assert_eq!(is_offered(&s), ducks, "{in_a_fight:?}");
        }
    }

    #[test]
    fn a_man_with_no_gun_to_be_seen_ducks_with_nothing_in_his_hands_and_no_duty() {
        let mut s = Scenario::field(Mode::Mission);
        s.bot(HIM, 0, Vec3::ZERO);
        s.hunters = vec![HUNTER];
        assert!(!is_offered(&s), "an armed man answers");
        s.is_unarmed = true;
        assert!(is_offered(&s));
    }

    #[test]
    fn a_bullet_from_far_off_that_strikes_by_him_has_him_duck_and_one_that_goes_wide_or_meets_a_wall_does_not() {
        // Both further off than any shot that he heeds for its own sake. The field's wall stands between him and the second.
        const OPEN: Vec3 = Vec3::new(30.0, 0.0, 40.0);
        const WALLED: Vec3 = Vec3::new(60.0, 0.0, 0.0);
        for (from, beside_m, ducks) in [(OPEN, 1.0, true), (OPEN, 8.0, false), (WALLED, 1.0, false)] {
            let mut s = carrier();
            // So far to one side of him the shooter looks.
            let aside = Vec3::new(-from.z, 0.0, from.x) * (beside_m / from.length());
            s.human(1, 1, from).yaw = yaw_to(from, aside);
            s.view.sounds.push(Sound { from: 1, kind: SoundKind::Shot, at: from, time: s.view.clock, reach_m: Some(240.0) });
            assert_eq!(is_offered(&s), ducks, "{beside_m} m beside him, from {from:?}");
        }
    }

    #[test]
    fn a_man_who_never_leaves_his_post_gets_down_where_he_stands_when_he_is_shot_at() {
        const SHOOTER: Vec3 = Vec3::new(20.0, 0.0, 30.0);
        let mut s = Scenario::field(Mode::Mission);
        s.bot(HIM, 0, Vec3::ZERO);
        s.keeps_to_post = true;
        s.hunters = vec![HUNTER];
        assert!(!is_offered(&s), "an enemy who is only near he answers on his feet");
        s.human(1, 1, SHOOTER).yaw = yaw_to(SHOOTER, Vec3::ZERO);
        s.view.sounds.push(Sound { from: 1, kind: SoundKind::Shot, at: SHOOTER, time: s.view.clock, reach_m: Some(240.0) });
        assert!(is_offered(&s));
        let mut state = start(TargetRef::None, &s.cx(HIM), &mut Rng::new(1));
        let intent = does_at(&mut state, &mut s, 0).expect("down");
        assert!(intent.crouch && intent.go == Go::Stay && intent.says.is_none(), "{intent:?}");
        assert_eq!(intent.look, Look::At(SHOOTER));
    }

    #[test]
    fn a_man_who_ducks_gets_down_where_he_stands_for_a_bullet_that_strikes_by_him_and_for_no_other_shot() {
        const SHOOTER: Vec3 = Vec3::new(20.0, 0.0, 30.0);
        for (beside_m, ducks) in [(1.0, true), (8.0, false)] {
            let mut s = Scenario::field(Mode::Mission);
            s.bot(HIM, 0, Vec3::ZERO);
            s.ducks = true;
            s.hunters = vec![HUNTER];
            assert!(!is_offered(&s), "an enemy who is only near he answers on his feet");
            let aside = Vec3::new(-SHOOTER.z, 0.0, SHOOTER.x) * (beside_m / SHOOTER.length());
            s.human(1, 1, SHOOTER).yaw = yaw_to(SHOOTER, aside);
            s.view.sounds.push(Sound { from: 1, kind: SoundKind::Shot, at: SHOOTER, time: s.view.clock, reach_m: Some(240.0) });
            assert_eq!(is_offered(&s), ducks, "{beside_m} m beside him");
            if ducks {
                let mut state = start(TargetRef::None, &s.cx(HIM), &mut Rng::new(1));
                let intent = does_at(&mut state, &mut s, 0).expect("down");
                assert!(intent.crouch && intent.go == Go::Stay && intent.says.is_none(), "{intent:?}");
            }
        }
    }

    #[test]
    fn one_who_never_leaves_his_post_and_has_no_gun_goes_to_no_cover_either() {
        let mut s = carrier();
        s.keeps_to_post = true;
        s.hunters = vec![HUNTER];
        let mut state = start(TargetRef::None, &s.cx(HIM), &mut Rng::new(1));
        let intent = does_at(&mut state, &mut s, 0).expect("down");
        assert!(intent.crouch && intent.go == Go::Stay && intent.says == Some(Bark::StaysDown), "{intent:?}");
    }

    #[test]
    fn he_stays_down_while_an_enemy_has_a_line_to_the_way_that_he_has_to_go_on() {
        let mut s = carrier();
        s.duty = Some(Duty::Carry(Carry { task: Task::Bring { to: Vec3::new(-40.0, 0.0, 0.0) }, takes_s: 3.0, low: None, high: None }));
        s.hunters = vec![HUNTER];
        let mut state = start(TargetRef::None, &s.cx(HIM), &mut Rng::new(1));
        // Too far from him to matter, near enough to the way ahead of him.
        s.hunters = vec![Vec3::new(-30.0, 0.0, 10.0)];
        assert!(does_at(&mut state, &mut s, 10_000).is_some(), "the way is watched");
        s.hunters = Vec::new();
        assert!(does_at(&mut state, &mut s, 12_000).is_some());
        assert_eq!(does_at(&mut state, &mut s, 13_000), None);
    }

    #[test]
    fn he_says_so_once_and_gets_up_when_it_has_been_quiet_for_a_while() {
        let mut s = carrier();
        s.hunters = vec![HUNTER];
        let mut state = start(TargetRef::None, &s.cx(HIM), &mut Rng::new(1));
        let first = does_at(&mut state, &mut s, 0).expect("down");
        assert!(
            first.crouch && first.says == Some(Bark::StaysDown),
            "{first:?}"
        );
        s.hunters = Vec::new();
        let second = does_at(&mut state, &mut s, 2_000).expect("still down");
        assert!(
            second.crouch && second.says.is_none() && second.go == Go::Stay,
            "{second:?}"
        );
        assert_eq!(does_at(&mut state, &mut s, 3_000), None);
    }
}
