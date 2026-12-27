//! A man who cannot answer a fire, or is not to, gets out of it: one with a duty whose hands are full or whose duty has him keep
//! out of fights, and one on whom no gun is seen. When an enemy who can see him is near or shooting, when a bullet strikes by
//! him, or when he is hit, he goes to the nearest cover from them, or down where he stands, says so once, and stays until it has
//! been quiet for a while and nobody near has a line to the way that he has to go on. His duty goes on after that. His cover
//! is never nearer to a shooter than he was, and one who is not there yet or has been found there goes on to another.
//!
//! A man whose profile has him duck, and who can answer and may leave, gets down where he stands for a bullet that strikes by
//! him, faces the shooter and says nothing.
//!
//! A man who never leaves his post gets down where he stands. One of those who can answer does so only when he is shot at, not
//! for an enemy who is merely near; he faces the shooter, fires as ever and says nothing.

use mission::words::Bark;
use mission_run::refuge;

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
    COVER_M = 14.0,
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
/// Sustained threat before calling out pinned again, ms.
const PINNED_SUSTAINED_MS: u32 = 6_000;
/// Cooldown between repeated pinned callouts, ms.
const PINNED_AGAIN_MS: u32 = 15_000;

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

/// Where he gets down from those who see him at `threats`: the nearest place about that none of them sees and that is no
/// nearer to any of them, nor to any other alarmed enemy in reach. None: where he is.
pub(super) fn cover_from(threats: &[Vec3], cx: &Ctx) -> Vec3 {
    let hidden = |spot: &Vec3| {
        threats.iter().all(|&from| !rays::visible(&cx.tactics.world.sight, from, *spot + Vec3::new(0.0, BODY_M, 0.0)))
    };
    let hunters = cx.bot.hunters.iter().filter(|&&at| distance(at, cx.me.feet) <= cx.num(n::FIRED_M));
    let shooters: Vec<[f32; 3]> = threats.iter().chain(hunters).map(|at| at.to_array()).collect();
    if shooters.is_empty() {
        return cx.me.feet;
    }
    let spots = search_spots(cx, cx.me.feet, cx.num(n::COVER_M)).into_iter();
    let covers = spots.filter(|&spot| cx.can_go(spot) && hidden(&spot)).map(|spot| spot.to_array());
    refuge::cover_away(cx.me.feet.to_array(), covers, &shooters).map_or(cx.me.feet, Vec3::from_array)
}

#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct State {
    cover: Vec3,
    /// The shooter whom he faces, if he can answer him: the last one seen to have a line to him.
    faces: Option<Vec3>,
    /// When he was last in danger.
    danger_ms: u32,
    /// When he entered shelter.
    entered_ms: u32,
    /// When he last called out pinned down.
    last_pinned_ms: Option<u32>,
    has_said: bool,
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    let is_down = cx
        .bot
        .current
        .is_some_and(|(kind, ..)| kind == PlayKind::Shelter);
    // Whoever cannot answer does not walk on where an alarmed enemy has a line to his way.
    let is_in_danger = |who: Shelterer| danger(cx, who).is_some() || (who.cannot_answer && !who.stays_put && is_way_watched(cx));
    if shelterer(cx).is_some_and(|who| is_down || is_in_danger(who)) {
        out.extend(cx.candidate(PlayKind::Shelter, TargetRef::None, None));
    }
}

pub(super) fn start(_target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> State {
    let goes = shelterer(cx).filter(|who| !who.stays_put);
    State {
        cover: goes.map_or(cx.me.feet, |who| cover_from(&danger(cx, who).unwrap_or_default(), cx)),
        faces: None,
        danger_ms: cx.now,
        entered_ms: cx.now,
        last_pinned_ms: None,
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
    let is_there = cx.me.feet.distance_xz(state.cover) <= REACHED_M;
    let is_found = threats.as_ref().is_some_and(|from| from.iter().any(|&eye| sees_him(eye, cx)));
    if !who.stays_put && is_there && is_found {
        state.cover = cover_from(threats.as_deref().unwrap_or_default(), cx);
    }
    let moving = cx.me.feet.distance_xz(state.cover) > REACHED_M;
    let intent = if moving {
        Intent::to(state.cover, Pace::Cruise)
    } else {
        Intent::stay().looking(state.faces.map_or(Look::Around, Look::At))
    };
    let is_sustained = threats.is_some() && cx.now.saturating_sub(state.entered_ms) >= PINNED_SUSTAINED_MS;
    let can_pin_again = state.last_pinned_ms.is_none_or(|at| cx.now.saturating_sub(at) >= PINNED_AGAIN_MS);
    let says = if !who.cannot_answer {
        None
    } else if !state.has_said {
        Some(if moving { Bark::TakesCover } else { Bark::StaysDown })
    } else if ((!moving && is_found) || is_sustained) && can_pin_again {
        state.last_pinned_ms = Some(cx.now);
        Some(Bark::PinnedDown)
    } else {
        None
    };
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
    fn he_who_is_sent_for_a_thing_ducks_from_a_near_enemy_with_it_and_on_his_way_to_it() {
        let mut s = carrier();
        assert!(!is_offered(&s), "nobody is near");
        s.hunters = vec![HUNTER];
        for carried in [Carried::Battery(0), Carried::Nothing] {
            s.view.places[HIM].carried = carried;
            assert!(is_offered(&s), "{carried:?}: he breaks off what he does");
        }
        s.duty = None;
        assert!(!is_offered(&s), "a man with free hands and no errand answers");
    }

    #[test]
    fn his_cover_is_hidden_from_the_shooter_and_no_nearer_to_him() {
        // Past the end of the field's wall (x 40, z to 25), in sight of a shooter on its other side.
        let (stands, shooter) = (Vec3::new(38.0, 0.0, 27.0), Vec3::new(60.0, 0.0, 27.0));
        let mut s = carrier();
        s.view.places[HIM].feet = stands;
        s.human(1, 1, shooter);
        s.view.sounds.push(Sound { from: 1, kind: SoundKind::Shot, at: shooter, time: s.view.clock, reach_m: Some(240.0) });
        let state = start(TargetRef::None, &s.cx(HIM), &mut Rng::new(1));
        assert_ne!(state.cover, stands);
        assert!(!sees_him_at(shooter, state.cover, &s), "{:?}", state.cover);
        assert!(distance(state.cover, shooter) >= distance(stands, shooter) - 1.0, "{:?}", state.cover);
    }

    fn sees_him_at(shooter: Vec3, spot: Vec3, s: &Scenario) -> bool {
        let up = |at: Vec3, by: f32| at + Vec3::new(0.0, by, 0.0);
        rays::visible(&s.cx(HIM).tactics.world.sight, up(shooter, EYE_M), up(spot, BODY_M))
    }

    #[test]
    fn he_goes_down_where_an_enemy_whom_the_wall_hides_has_a_line_to_his_way() {
        let mut s = carrier();
        s.duty = Some(Duty::Carry(Carry { task: Task::Bring { to: Vec3::new(30.0, 0.0, 30.0) }, takes_s: 3.0, low: None, high: None }));
        s.view.places[HIM].feet = Vec3::new(44.0, 0.0, 12.0);
        assert!(!is_offered(&s));
        s.hunters = vec![Vec3::new(30.0, 0.0, 20.0)];
        assert!(is_offered(&s));
    }

    #[test]
    fn under_the_fire_of_two_men_he_stays_down_and_gets_up_when_it_is_over_at_any_tick() {
        const SHOOTERS: [Vec3; 2] = [Vec3::new(20.0, 0.0, 30.0), Vec3::new(30.0, 0.0, 34.0)];
        const FIRE_MS: u32 = 12_000;
        for tick_ms in [25, 20] {
            let mut s = carrier();
            for (place, at) in (1..).zip(SHOOTERS) {
                s.human(place, 1, at);
            }
            let fire = |s: &mut Scenario, now: u32| {
                s.view.clock = now;
                s.view.sounds.clear();
                let shots = (1..).zip(SHOOTERS).map(|(from, at)| Sound { from, kind: SoundKind::Shot, at, time: now, reach_m: Some(240.0) });
                for shot in shots {
                    s.view.sounds.push(shot);
                }
            };
            fire(&mut s, 0);
            assert!(is_offered(&s));
            let mut state = start(TargetRef::None, &s.cx(HIM), &mut Rng::new(1));
            for now in (0..=FIRE_MS).step_by(tick_ms) {
                fire(&mut s, now);
                assert!(does_at(&mut state, &mut s, now).is_some_and(|intent| intent.crouch), "{tick_ms} ms ticks, at {now}");
            }
            s.view.sounds.clear();
            let gets_up = (FIRE_MS..FIRE_MS + 10_000).step_by(tick_ms).find(|&now| does_at(&mut state, &mut s, now).is_none());
            let gets_up = gets_up.expect("he comes out again");
            assert!((FIRE_MS + 2_900..=FIRE_MS + 4_100).contains(&gets_up), "{tick_ms} ms ticks: {gets_up}");
        }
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

    #[test]
    fn he_calls_takes_cover_when_moving_and_pinned_down_when_still_threatened() {
        let mut s = carrier();
        s.hunters = vec![HUNTER];
        let t0 = s.view.clock;
        let mut state = start(TargetRef::None, &s.cx(HIM), &mut Rng::new(1));
        state.cover = Vec3::new(0.0, 0.0, -5.0);
        let first = does_at(&mut state, &mut s, t0).expect("moving to cover");
        assert!(first.crouch && first.says == Some(Bark::TakesCover), "{first:?}");
        // Still threatened right away: no pinned spam before sustained timeout (when not found on cover).
        assert_eq!(does_at(&mut state, &mut s, t0 + 1_000).expect("still moving").says, None);
        // Sustained threat past 6 s triggers PinnedDown, then cooldown suppresses repeat until 15 s later.
        let pinned = does_at(&mut state, &mut s, t0 + PINNED_SUSTAINED_MS).expect("pinned");
        assert_eq!(pinned.says, Some(Bark::PinnedDown));
        assert_eq!(does_at(&mut state, &mut s, t0 + PINNED_SUSTAINED_MS + 1_000).expect("cooldown").says, None);
        let again = does_at(&mut state, &mut s, t0 + PINNED_SUSTAINED_MS + PINNED_AGAIN_MS).expect("again");
        assert_eq!(again.says, Some(Bark::PinnedDown));
    }
}
