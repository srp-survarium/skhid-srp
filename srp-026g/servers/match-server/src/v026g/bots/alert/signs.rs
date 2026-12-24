//! What a man can sense of an enemy or of a mate's trouble, and how much each of it can do to him.

use super::super::tuning::{HearingTuning, Metres};
use super::super::view::Place;
use super::{Time, Where};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sign {
    pub(crate) kind: SignKind,
    pub(crate) at: Where,
    pub(crate) time: Time,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SignKind {
    /// He has half of what he needs to be sure of somebody.
    Glimpse,
    Heard(Sound),
    /// A gun with no silencer, or a blast.
    NearBang,
    FarBang,
    /// A bullet was meant for him and missed, or a loud one from far away passed close by.
    ShotAt,
    /// He sees this mate lie dead.
    Body(Place),
    /// This mate is not where he should be.
    MateMissed(Place),
    /// He sees this mate fall.
    MateFell(Place),
}

/// How much a sign can do to a man who is not searching or fighting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Strength {
    /// He stops and faces it. A second one soon after is as good as a strong one.
    Weak,
    /// Somebody has to look into it.
    Strong,
    /// He believes in an enemy, and has something to tell.
    Grave(News),
    /// He believes in an enemy, and so does everybody: there is nothing to tell.
    Alarm,
    /// Trouble elsewhere: he is wary.
    Far,
}

/// What a man has to tell his mates, the least first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum News {
    Missed(Place),
    Body(Place),
    ShotAt,
    /// He saw or heard this mate die.
    ManDown(Place),
    /// He is sure of an enemy, or was hit by one.
    Enemy,
}

/// A sound that ends within some metres. A loud gun is none of them ([`SignKind::of_bang`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sound {
    CrouchedStep,
    Use,
    Step,
    /// A reload, a change of weapon, the pin of a grenade.
    Handling,
    StockBlow,
    /// A sprint or a jump.
    Run,
    TrapSnap,
    /// Heard where the gun is, not where its bullet goes; so are the two air guns.
    SilencedShot,
    HelsingShot,
    TikharShot,
    BulletStrike,
    /// This mate dies: his cry and his fall.
    Cry(Place),
}

impl SignKind {
    /// The one place that says what a sign can do. No sound makes a man fight: for that he sees for himself, or is hit.
    pub(crate) fn strength(self) -> Strength {
        match self {
            Self::Glimpse | Self::Heard(Sound::CrouchedStep | Sound::Use) => Strength::Weak,
            Self::Heard(
                Sound::Step
                | Sound::Handling
                | Sound::StockBlow
                | Sound::Run
                | Sound::TrapSnap
                | Sound::SilencedShot
                | Sound::HelsingShot
                | Sound::TikharShot
                | Sound::BulletStrike,
            ) => Strength::Strong,
            Self::Heard(Sound::Cry(mate)) | Self::MateFell(mate) => Strength::Grave(News::ManDown(mate)),
            Self::ShotAt => Strength::Grave(News::ShotAt),
            Self::Body(mate) => Strength::Grave(News::Body(mate)),
            Self::MateMissed(mate) => Strength::Grave(News::Missed(mate)),
            Self::NearBang => Strength::Alarm,
            Self::FarBang => Strength::Far,
        }
    }

    /// What a gun with no silencer is to a man `away` from it, whose bullet `passes` him at so many metres. Everybody hears it. A
    /// blast has no bullet.
    pub(crate) fn of_bang(away: Metres, passes: Option<Metres>, hears: &HearingTuning) -> Self {
        if away <= hears.near_bang_m {
            Self::NearBang
        } else if passes.is_some_and(|by| by <= hears.passing_shot_m) {
            Self::ShotAt
        } else {
            Self::FarBang
        }
    }
}

impl Sound {
    fn carries(self, hears: &HearingTuning) -> Metres {
        match self {
            Self::CrouchedStep => hears.crouched_step_m,
            Self::Use => hears.use_m,
            Self::Step => hears.step_m,
            Self::Handling => hears.handling_m,
            Self::StockBlow => hears.stock_blow_m,
            Self::Run => hears.run_m,
            Self::TrapSnap => hears.trap_snap_m,
            Self::SilencedShot => hears.silenced_shot_m,
            Self::HelsingShot => hears.helsing_shot_m,
            Self::TikharShot => hears.tikhar_shot_m,
            Self::BulletStrike => hears.bullet_strike_m,
            Self::Cry(_) => hears.cry_m,
        }
    }

    /// The sign it is to a man who stands `away` from where it was made; none if he does not hear it.
    pub(crate) fn heard(self, away: Metres, hears: &HearingTuning) -> Option<SignKind> {
        (away <= self.carries(hears)).then_some(SignKind::Heard(self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mate it happens to.
    const MATE: Place = 3;

    #[test]
    fn a_sound_is_heard_to_its_distance_and_can_do_no_more_than_its_strength() {
        let hears = HearingTuning::default();
        for (sound, metres, strength) in [
            (Sound::CrouchedStep, 3.0, Strength::Weak),
            (Sound::Use, 5.0, Strength::Weak),
            (Sound::Step, 9.0, Strength::Strong),
            (Sound::Handling, 9.0, Strength::Strong),
            (Sound::StockBlow, 4.0, Strength::Strong),
            (Sound::Run, 17.0, Strength::Strong),
            (Sound::TrapSnap, 10.0, Strength::Strong),
            (Sound::SilencedShot, 20.0, Strength::Strong),
            (Sound::HelsingShot, 12.0, Strength::Strong),
            (Sound::TikharShot, 18.0, Strength::Strong),
            (Sound::BulletStrike, 10.0, Strength::Strong),
            (Sound::Cry(MATE), 8.0, Strength::Grave(News::ManDown(MATE))),
        ] {
            let heard = sound.heard(Metres::of(metres), &hears);
            assert_eq!(heard.map(SignKind::strength), Some(strength), "{sound:?}");
            assert_eq!(sound.heard(Metres::of(metres + 0.1), &hears), None, "{sound:?}");
        }
    }

    #[test]
    fn a_man_tells_what_his_mates_may_not_know() {
        for (kind, strength) in [
            (SignKind::Glimpse, Strength::Weak),
            (SignKind::MateMissed(MATE), Strength::Grave(News::Missed(MATE))),
            (SignKind::Body(MATE), Strength::Grave(News::Body(MATE))),
            (SignKind::ShotAt, Strength::Grave(News::ShotAt)),
            (SignKind::MateFell(MATE), Strength::Grave(News::ManDown(MATE))),
            (SignKind::NearBang, Strength::Alarm),
            (SignKind::FarBang, Strength::Far),
        ] {
            assert_eq!(kind.strength(), strength, "{kind:?}");
        }
    }

    #[test]
    fn a_loud_shot_from_far_away_is_meant_for_the_man_it_passes() {
        let hears = HearingTuning::default();
        for (away, passes, kind) in [
            (60.0, None, SignKind::NearBang),
            (60.1, None, SignKind::FarBang),
            (60.1, Some(10.0), SignKind::ShotAt),
            (60.1, Some(10.1), SignKind::FarBang),
        ] {
            assert_eq!(SignKind::of_bang(Metres::of(away), passes.map(Metres::of), &hears), kind, "{away} m away, {passes:?}");
        }
    }
}
