//! The calm walk of a man who expects nothing (docs/notes/calm_walk.md): which of its clips he plays
//! for what he does now, after what he plays.
//!
//! He stands, sets off, walks and stops. Setting off and stopping are clips of a moment between the
//! two others, and they join by the step: the start ends as the walk's second step, the stop begins
//! with its first. One who is told to jog goes at a player's walking pace with the same calm hands: he
//! falls into it at once, as any man does, and comes out of it through the walk. Where he would stand
//! he plays the motion that he was told, if any: a clip of another list. Crouched in place he plays a
//! motion for a crouched man the same way; he has no calm clips there, so without one the game's own
//! pick stays.
//!
//! Pure Rust, no engine pointers and no allocation: the exe patch asks it at the game's own pick of a
//! man's clips, and the match server where it reckons a calm man's body.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

mod gait;

use mission_rule::{CalmPace, ClipSlot, During, TABLE};

pub use gait::{Gait, Stride};

/// The clips of the calm list that he plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clip {
    Stand,
    Walk,
    Start,
    Stop,
    Jog,
}

/// The slots of a clip list for a man who stands and for one who goes straight ahead. The slot after
/// each is the same with the weapon firing.
pub const STAND: u32 = 0;
pub const FORWARD: u32 = 6;
/// The same of a man who crouches in place: a list's two tables of a man who stands lie before it.
pub const CROUCH: u32 = 2 * TABLE as u32;

impl Clip {
    /// Its slot in the list. The start, the stop and the jog have the slots of ways that a calm man never
    /// goes (scripts/calm-walk/calm_clips.py).
    pub const fn slot(self) -> u32 {
        match self {
            Clip::Stand => STAND,
            Clip::Walk => FORWARD,
            Clip::Start => 12,
            Clip::Stop => 48,
            Clip::Jog => 30,
        }
    }
}

/// What his keys say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    Stands,
    /// Straight ahead: he goes no other way calmly.
    Walks,
    /// The same, for one who was told to jog.
    Jogs,
    /// Stands, at once: one who was told to step to an exact place and lets the key go does not walk on.
    Halts,
    /// Crouched, in place.
    Crouches,
}

impl Doing {
    /// What a man with these keys does who goes calmly at `pace`, if he is calm.
    pub fn at(self, pace: Option<CalmPace>) -> Doing {
        match (self, pace) {
            (Doing::Walks, Some(CalmPace::Jog | CalmPace::Exact)) => Doing::Jogs,
            (Doing::Stands, Some(CalmPace::Exact)) => Doing::Halts,
            _ => self,
        }
    }

    /// The slot of what he does.
    pub const fn slot(self) -> u32 {
        match self {
            Doing::Stands | Doing::Halts => STAND,
            Doing::Walks | Doing::Jogs => FORWARD,
            Doing::Crouches => CROUCH,
        }
    }

    /// What a motion's row has to say for him to play it while he does this.
    pub const fn during(self) -> During {
        match self {
            Doing::Stands | Doing::Halts => During::Stands,
            Doing::Walks | Doing::Jogs => During::Walks,
            Doing::Crouches => During::Crouches,
        }
    }
}

/// A walking clip has two pieces, a step each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    First,
    Second,
}

/// A calm clip that plays, and the seconds of it that are left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playing {
    pub clip: Clip,
    pub step: Step,
    pub step_left: f32,
    pub left: f32,
}

/// What a man plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Plays {
    Calm(Playing),
    /// The clip of a motion that he was told.
    Motion(ClipSlot),
    /// His weapon's own clip for what he does, where a calm man would play a calm one.
    Plain,
    /// A walking clip of his weapon's.
    Walking,
    Other,
}

/// The clip that a calm man is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Calm(Clip),
    Motion(ClipSlot),
}

/// A clip gives way to the next over 0.3 s, and the pick is asked at the ticks, 50 ms apart: so much
/// before its end the next one is picked, and it is there in time.
pub const GIVES_WAY_MS: u32 = 400;
const GIVES_WAY: f32 = GIVES_WAY_MS as f32 / 1000.0;
/// The stop joins the walk in its first step, and has to have taken over before that step ends.
const TAKES_OVER: f32 = 0.3;

/// What a man with no gun to be seen goes by, from his pace and his motion as the rule has them; `rest` is the clip
/// of one who stands at rest, none for a man with his gun. Where he stands he is given it whenever the rule has him
/// play nothing, calm or not: the clips of his gun, the calm one too, would have him hold it. Walking and crouched
/// he goes by the rule's word alone, for there is no such clip for either.
pub fn unarmed(doing: Doing, pace: Option<CalmPace>, motion: Option<ClipSlot>, rest: Option<ClipSlot>) -> (Option<CalmPace>, Option<ClipSlot>) {
    match (doing, rest) {
        (Doing::Stands | Doing::Halts, Some(rest)) => (pace.or(Some(CalmPace::Walk)), motion.or(Some(rest))),
        _ => (pace, motion),
    }
}

/// The clip that a calm man is given for what he does now, after what he plays; none where the game's own pick
/// stays. `motion` is the clip that one who is in place plays of his motion [`GIVES_WAY_MS`] from now; none if it
/// is over by then.
pub fn next(doing: Doing, plays: Plays, motion: Option<ClipSlot>) -> Option<Pick> {
    if doing == Doing::Crouches {
        return motion.map(Pick::Motion);
    }
    Some(match (doing, next_calm(doing, plays), motion) {
        (Doing::Stands | Doing::Halts, Clip::Stand, Some(clip)) => Pick::Motion(clip),
        (_, clip, _) => Pick::Calm(clip),
    })
}

fn next_calm(doing: Doing, plays: Plays) -> Clip {
    match (doing, plays) {
        (Doing::Jogs, _) => Clip::Jog,
        (Doing::Halts, _) => Clip::Stand,
        (
            Doing::Walks,
            Plays::Calm(Playing {
                clip: Clip::Start,
                left,
                ..
            }),
        ) if left > GIVES_WAY => Clip::Start,
        // Every walking clip joins in step.
        (
            Doing::Walks,
            Plays::Calm(Playing {
                clip: Clip::Start | Clip::Walk | Clip::Stop | Clip::Jog,
                ..
            })
            | Plays::Walking,
        ) => Clip::Walk,
        (
            Doing::Walks,
            Plays::Calm(Playing {
                clip: Clip::Stand, ..
            })
            | Plays::Motion(_)
            | Plays::Plain
            | Plays::Other,
        ) => Clip::Start,

        (
            Doing::Stands,
            Plays::Calm(Playing {
                clip: Clip::Stop,
                left,
                ..
            }),
        ) if left > GIVES_WAY => Clip::Stop,
        // The stop begins with the walk's first step: until that comes he walks on.
        (
            Doing::Stands,
            Plays::Calm(Playing {
                clip: Clip::Walk,
                step: Step::First,
                step_left,
                ..
            }),
        ) if step_left > TAKES_OVER => Clip::Stop,
        (
            Doing::Stands,
            Plays::Calm(Playing {
                clip: Clip::Walk, ..
            }),
        ) => Clip::Walk,
        // Out of the jog he slows down to the walk, and stops from there.
        (
            Doing::Stands,
            Plays::Calm(Playing {
                clip: Clip::Jog, ..
            }),
        ) => Clip::Walk,
        // The start ends as the walk's second step.
        (
            Doing::Stands,
            Plays::Calm(Playing {
                clip: Clip::Start,
                step: Step::Second,
                left,
                ..
            }),
        ) => {
            if left > GIVES_WAY {
                Clip::Start
            } else {
                Clip::Walk
            }
        }
        (Doing::Stands | Doing::Crouches, _) => Clip::Stand,
    }
}

/// Whether the pick has to be asked again: he is calm and plays what a calm man does not, or not any
/// more; or he is not calm and still plays a calm clip.
pub fn outdated(calm: bool, doing: Doing, plays: Plays, motion: Option<ClipSlot>) -> bool {
    match plays {
        Plays::Calm(playing) => !calm || next(doing, plays, motion) != Some(Pick::Calm(playing.clip)),
        Plays::Motion(clip) => !calm || next(doing, plays, motion) != Some(Pick::Motion(clip)),
        Plays::Plain => calm && next(doing, plays, motion).is_some(),
        Plays::Walking | Plays::Other => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 0.6;

    fn playing(clip: Clip, step: Step, step_left: f32, left: f32) -> Plays {
        Plays::Calm(Playing {
            clip,
            step,
            step_left,
            left,
        })
    }

    fn outdated(calm: bool, doing: Doing, plays: Plays) -> bool {
        super::outdated(calm, doing, plays, None)
    }

    #[test]
    fn he_sets_off_walks_and_stops() {
        assert_eq!(next_calm(Doing::Stands, Plays::Other), Clip::Stand);
        let stand = playing(Clip::Stand, Step::First, 9.0, 22.0);
        assert_eq!(next_calm(Doing::Stands, stand), Clip::Stand);
        assert_eq!(next_calm(Doing::Walks, stand), Clip::Start);
        assert_eq!(
            next_calm(
                Doing::Walks,
                playing(Clip::Start, Step::First, 1.0, 1.0 + STEP)
            ),
            Clip::Start
        );
        assert_eq!(
            next_calm(Doing::Walks, playing(Clip::Start, Step::Second, 0.39, 0.39)),
            Clip::Walk
        );
        for step in [Step::First, Step::Second] {
            assert_eq!(
                next_calm(Doing::Walks, playing(Clip::Walk, step, 0.1, 0.1)),
                Clip::Walk
            );
        }
        assert_eq!(
            next_calm(
                Doing::Stands,
                playing(Clip::Walk, Step::First, 0.5, 0.5 + STEP)
            ),
            Clip::Stop
        );
        assert_eq!(
            next_calm(Doing::Stands, playing(Clip::Stop, Step::Second, 3.0, 3.0)),
            Clip::Stop
        );
        assert_eq!(
            next_calm(Doing::Stands, playing(Clip::Stop, Step::Second, 0.4, 0.4)),
            Clip::Stand
        );
    }

    #[test]
    fn told_to_stop_too_late_in_the_step_he_walks_on_to_the_next_first_one() {
        assert_eq!(
            next_calm(
                Doing::Stands,
                playing(Clip::Walk, Step::First, 0.3, 0.3 + STEP)
            ),
            Clip::Walk
        );
        assert_eq!(
            next_calm(Doing::Stands, playing(Clip::Walk, Step::Second, STEP, STEP)),
            Clip::Walk
        );
        assert_eq!(
            next_calm(Doing::Stands, playing(Clip::Start, Step::Second, 0.5, 0.5)),
            Clip::Start
        );
        assert_eq!(
            next_calm(Doing::Stands, playing(Clip::Start, Step::Second, 0.2, 0.2)),
            Clip::Walk
        );
    }

    #[test]
    fn told_to_stop_before_he_has_set_off_he_stands() {
        assert_eq!(
            next_calm(
                Doing::Stands,
                playing(Clip::Start, Step::First, 1.5, 1.5 + STEP)
            ),
            Clip::Stand
        );
    }

    #[test]
    fn calmed_while_he_runs_he_goes_over_in_step() {
        assert_eq!(next_calm(Doing::Walks, Plays::Walking), Clip::Walk);
    }

    #[test]
    fn he_jogs_only_when_told_and_only_where_he_walks() {
        for (pace, walks) in [
            (None, Doing::Walks),
            (Some(CalmPace::Walk), Doing::Walks),
            (Some(CalmPace::Jog), Doing::Jogs),
        ] {
            assert_eq!(Doing::Walks.at(pace), walks);
            assert_eq!(Doing::Stands.at(pace), Doing::Stands);
        }
    }

    #[test]
    fn who_steps_to_an_exact_place_goes_by_the_jogs_legs_and_stands_at_once() {
        let exact = Some(CalmPace::Exact);
        assert_eq!((Doing::Walks.at(exact), Doing::Stands.at(exact)), (Doing::Jogs, Doing::Halts));
        for clip in [Clip::Stand, Clip::Start, Clip::Walk, Clip::Stop, Clip::Jog] {
            assert_eq!(next_calm(Doing::Halts, playing(clip, Step::First, 0.35, 0.75)), Clip::Stand, "{clip:?}");
        }
    }

    #[test]
    fn he_falls_into_the_jog_at_once_and_comes_out_of_it_through_the_walk() {
        let of = |clip| playing(clip, Step::First, 0.35, 0.75);
        for clip in [Clip::Stand, Clip::Start, Clip::Walk, Clip::Stop, Clip::Jog] {
            assert_eq!(next_calm(Doing::Jogs, of(clip)), Clip::Jog);
        }
        for plays in [Plays::Plain, Plays::Walking, Plays::Other] {
            assert_eq!(next_calm(Doing::Jogs, plays), Clip::Jog);
        }
        assert_eq!(next_calm(Doing::Walks, of(Clip::Jog)), Clip::Walk);
        assert_eq!(next_calm(Doing::Stands, of(Clip::Jog)), Clip::Walk);
        assert!(outdated(true, Doing::Walks, of(Clip::Jog)));
        assert!(!outdated(true, Doing::Jogs, of(Clip::Jog)));
    }

    #[test]
    fn the_pick_is_asked_again_when_a_clip_of_a_moment_is_over() {
        assert!(outdated(
            true,
            Doing::Walks,
            playing(Clip::Start, Step::Second, 0.35, 0.35)
        ));
        assert!(!outdated(
            true,
            Doing::Walks,
            playing(Clip::Start, Step::Second, 0.45, 0.45)
        ));
        assert!(!outdated(
            true,
            Doing::Walks,
            playing(Clip::Walk, Step::Second, 0.1, 0.1)
        ));
        assert!(outdated(
            true,
            Doing::Stands,
            playing(Clip::Walk, Step::First, 0.55, 0.55 + STEP)
        ));
        assert!(outdated(
            true,
            Doing::Stands,
            playing(Clip::Stop, Step::Second, 0.35, 0.35)
        ));
        assert!(!outdated(
            true,
            Doing::Stands,
            playing(Clip::Stand, Step::Second, 0.1, 0.1)
        ));
    }

    #[test]
    fn the_rules_word_is_a_change_and_his_other_moves_are_not() {
        assert!(outdated(true, Doing::Stands, Plays::Plain));
        assert!(!outdated(false, Doing::Stands, Plays::Plain));
        assert!(outdated(
            false,
            Doing::Walks,
            playing(Clip::Walk, Step::First, 0.5, 0.5 + STEP)
        ));
        for plays in [Plays::Walking, Plays::Other] {
            assert!(!outdated(true, Doing::Walks, plays) && !outdated(false, Doing::Walks, plays));
        }
    }

    #[test]
    fn he_plays_his_motion_where_he_would_stand_and_until_it_is_over() {
        let [halt, come] = [0, 1].map(|slot| ClipSlot::new(slot).unwrap());
        let stand = playing(Clip::Stand, Step::First, 9.0, 22.0);
        let stop = |left| playing(Clip::Stop, Step::Second, left, left);
        let asked = |plays, motion| {
            (
                next(Doing::Stands, plays, motion),
                super::outdated(true, Doing::Stands, plays, motion),
            )
        };
        let motion_of = |clip| Some(Pick::Motion(clip));
        assert_eq!(asked(stand, Some(halt)), (motion_of(halt), true));
        assert_eq!(
            asked(Plays::Motion(halt), Some(halt)),
            (motion_of(halt), false)
        );
        assert_eq!(
            asked(Plays::Motion(halt), Some(come)),
            (motion_of(come), true)
        );
        assert_eq!(
            asked(Plays::Motion(halt), None),
            (Some(Pick::Calm(Clip::Stand)), true)
        );
        // he comes to a stand first
        assert_eq!(
            asked(stop(3.0), Some(halt)),
            (Some(Pick::Calm(Clip::Stop)), false)
        );
        assert_eq!(asked(stop(0.4), Some(halt)), (motion_of(halt), true));
    }

    #[test]
    fn a_crouched_man_has_his_motion_or_the_games_own_clip() {
        let squat = ClipSlot::new(CROUCH as u8).unwrap();
        let asked = |calm, plays, motion| {
            (
                next(Doing::Crouches, plays, motion),
                super::outdated(calm, Doing::Crouches, plays, motion),
            )
        };
        let its = Some(Pick::Motion(squat));
        assert_eq!(asked(true, Plays::Plain, Some(squat)), (its, true));
        assert_eq!(asked(true, Plays::Motion(squat), Some(squat)), (its, false));
        assert_eq!(asked(true, Plays::Motion(squat), None), (None, true));
        assert_eq!(asked(false, Plays::Motion(squat), Some(squat)), (its, true));
        assert_eq!(asked(true, Plays::Plain, None), (None, false));
        assert_eq!(asked(true, Plays::Other, None), (None, false));
        // he crouched out of the calm walk
        let stand = playing(Clip::Stand, Step::First, 9.0, 22.0);
        assert_eq!(asked(true, stand, None), (None, true));
    }

    /// What an unarmed man is given after what he plays, and whether the pick is asked anew for it.
    fn bare(doing: Doing, pace: Option<CalmPace>, plays: Plays, motion: Option<ClipSlot>) -> (Option<Pick>, bool) {
        let rest = ClipSlot::new(8).unwrap();
        let (pace, motion) = unarmed(doing, pace, motion, Some(rest));
        (next(doing, plays, motion), super::outdated(pace.is_some(), doing, plays, motion))
    }

    #[test]
    fn with_no_gun_he_stands_at_rest_and_never_with_a_clip_of_his_gun() {
        let rest = ClipSlot::new(8).unwrap();
        let at_rest = Some(Pick::Motion(rest));
        for pace in [None, Some(CalmPace::Walk), Some(CalmPace::Exact)] {
            let doing = Doing::Stands.at(pace);
            // the calm stand, and his gun's own clip, as after a teleport or a turn on the spot
            for plays in [playing(Clip::Stand, Step::First, 9.0, 22.0), Plays::Plain] {
                assert_eq!(bare(doing, pace, plays, None), (at_rest, true), "{pace:?} {plays:?}");
            }
            assert_eq!(bare(doing, pace, Plays::Motion(rest), None), (at_rest, false));
        }
    }

    #[test]
    fn a_motion_of_his_comes_out_of_the_rest_and_goes_back_into_it() {
        let [rest, point] = [8, 9].map(|slot| ClipSlot::new(slot).unwrap());
        let pace = Some(CalmPace::Walk);
        let asked = |plays, motion| bare(Doing::Stands, pace, plays, motion);
        assert_eq!(asked(Plays::Motion(rest), Some(point)), (Some(Pick::Motion(point)), true));
        assert_eq!(asked(Plays::Motion(point), Some(point)), (Some(Pick::Motion(point)), false));
        assert_eq!(asked(Plays::Motion(point), None), (Some(Pick::Motion(rest)), true));
    }

    #[test]
    fn walking_crouched_or_with_his_gun_he_goes_as_before() {
        let rest = Some(ClipSlot::new(8).unwrap());
        for doing in [Doing::Walks, Doing::Jogs, Doing::Crouches] {
            for pace in [None, Some(CalmPace::Walk)] {
                assert_eq!(unarmed(doing, pace, None, rest), (pace, None), "{doing:?}");
            }
        }
        for pace in [None, Some(CalmPace::Walk)] {
            assert_eq!(unarmed(Doing::Stands, pace, None, None), (pace, None));
        }
    }

    #[test]
    fn shown_his_gun_again_he_leaves_the_rest() {
        let rest = ClipSlot::new(8).unwrap();
        let armed = |calm| {
            (next(Doing::Stands, Plays::Motion(rest), None), super::outdated(calm, Doing::Stands, Plays::Motion(rest), None))
        };
        assert_eq!(armed(true), (Some(Pick::Calm(Clip::Stand)), true));
        assert!(armed(false).1, "the game's own pick takes one who is not calm");
    }

    #[test]
    fn a_motion_ends_when_he_sets_off_or_is_calm_no_more() {
        let halt = ClipSlot::new(0).unwrap();
        let walks = next(Doing::Walks, Plays::Motion(halt), Some(halt));
        assert_eq!(walks, Some(Pick::Calm(Clip::Start)));
        for doing in [Doing::Stands, Doing::Walks] {
            assert!(super::outdated(
                false,
                doing,
                Plays::Motion(halt),
                Some(halt)
            ));
        }
        assert!(super::outdated(
            true,
            Doing::Walks,
            Plays::Motion(halt),
            Some(halt)
        ));
    }
}
