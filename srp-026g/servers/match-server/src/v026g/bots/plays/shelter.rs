//! A man with a duty who is not to answer the fire gets out of it: his hands are full, or his duty has him keep out of fights.
//! When an enemy who can see him is near or shooting, or when he is hit, he goes to the nearest cover from them, or down where he
//! stands, says so once, and stays until it has been quiet for a while. His duty goes on after that.

use mission::words::Bark;

use super::duty::{Duty, InAFight};
use super::follow::distance;
use super::search_area::search_spots;
use super::{
    Candidate, Ctx, Family, Has, Intent, Look, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Step,
    TargetRef, Vec3,
};
use crate::v026g::bots::rays;
use crate::v026g::bots::view::SoundKind;

super::num::numbers! { Shelter {
    /// An enemy who shoots from no further than this, with a line to him, has him duck, metres.
    FIRED_M = 40.0,
    /// An alarmed enemy this near with a line to him does so too, metres.
    NEAR_M = 25.0,
    /// A silenced bullet that passes this close does, metres.
    STRUCK_M = 3.0,
    /// A shot or a hit counts for this long, seconds.
    FRESH_S = 1.0,
    /// He gets up after it has been quiet for this long, seconds.
    QUIET_S = 3.0,
    /// He goes no further for cover, metres.
    COVER_M = 8.0,
}}

/// The eye of a standing man over his feet, metres.
const EYE_M: f32 = 1.6;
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

fn is_his(cx: &Ctx) -> bool {
    Duty::now(cx).is_some_and(|duty| cx.me.carried.hands_full() || duty.in_a_fight() == InAFight::KeepsOut)
}

fn sees_him(from: Vec3, cx: &Ctx) -> bool {
    rays::visible(&cx.tactics.world.sight, from, cx.me.chest())
}

/// Where the enemies are whom he has to hide from now; none: he is in no danger. A hit with no shooter to be seen is a danger
/// too, with nobody to hide from.
fn danger(cx: &Ctx) -> Option<Vec<Vec3>> {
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
        .filter(|&&at| distance(at, cx.me.feet) <= cx.num(n::NEAR_M))
        .map(|&at| eye(at));
    let fired = cx.view.sounds.iter().filter(|sound| {
        sound.kind == SoundKind::Shot && is_fresh(sound.time) && is_foes(sound.from)
    });
    let fired = fired
        .filter(|sound| distance(sound.at, cx.me.feet) <= cx.num(n::FIRED_M))
        .map(|sound| eye(sound.at));
    let mut from: Vec<Vec3> = near.chain(fired).filter(|&at| sees_him(at, cx)).collect();
    let passes = cx
        .view
        .quiet_shots
        .iter()
        .filter(|shot| is_fresh(shot.time) && is_foes(shot.by));
    let passes = passes.filter(|shot| {
        (cx.me.chest() - shot.nearest_to(cx.me.chest())).length() <= cx.num(n::STRUCK_M)
    });
    from.extend(passes.map(|shot| shot.eye));
    let is_hit = cx.bot.hit_ms.is_some_and(is_fresh);
    (is_hit || !from.is_empty()).then_some(from)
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
    /// When he was last in danger.
    danger_ms: u32,
    has_said: bool,
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    let is_down = cx
        .bot
        .current
        .is_some_and(|(kind, ..)| kind == PlayKind::Shelter);
    if is_his(cx) && (is_down || danger(cx).is_some()) {
        out.extend(cx.candidate(PlayKind::Shelter, TargetRef::None, None));
    }
}

pub(super) fn start(_target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> State {
    let cover = danger(cx).map_or(cx.me.feet, |threats| cover_from(&threats, cx));
    State {
        cover,
        danger_ms: cx.now,
        has_said: false,
    }
}

pub(super) fn step(state: &mut State, _target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    if !is_his(cx) {
        return Step::Done("he is one who answers the fire again");
    }
    if danger(cx).is_some() {
        state.danger_ms = cx.now;
    } else if cx.now.saturating_sub(state.danger_ms) >= (cx.num(n::QUIET_S) * 1000.0) as u32 {
        return Step::Done("it is quiet again");
    }
    let intent = if cx.me.feet.distance_xz(state.cover) > REACHED_M {
        Intent::to(state.cover, Pace::Cruise)
    } else {
        Intent::stay().looking(Look::Around)
    };
    let says = (!state.has_said).then_some(Bark::StaysDown);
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
    use crate::v026g::bots::view::Place;

    const HIM: Place = 0;
    const HUNTER: Vec3 = Vec3::new(10.0, 0.0, 0.0);

    fn carrier() -> Scenario {
        let mut s = Scenario::field(Mode::Mission);
        s.bot(HIM, 0, Vec3::ZERO).carried = Carried::Battery(0);
        s.duty = Some(Duty::Carry(Carry {
            task: Task::Stays,
            takes_s: 3.0,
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
