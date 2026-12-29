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
    Heard(Noise),
    /// A gun with no silencer, or a blast.
    NearBang,
    FarBang,
    /// A bullet was meant for him and missed, or a loud one from far away passed close by.
    ShotAt,
    /// He sees this mate lie dead, and his group does not know him to be dead (`Group::known`): a body is found once.
    Body(Place),
    /// This mate is not where he should be, and his group does not know it yet.
    MateMissed(Place),
    /// He sees this mate fall.
    MateFell(Place),
    /// Another group, which should be there, does not answer the radio.
    NoAnswer,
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

/// What a man hears that carries some metres and no farther. How far is the senses' to know (`HearingTuning`); a loud gun is heard
/// by everybody ([`SignKind::of_bang`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Noise {
    CrouchedStep,
    Use,
    Step,
    /// A reload, a change of weapon, the pin of a grenade.
    Handling,
    StockBlow,
    /// A sprint or a jump.
    Run,
    TrapSnap,
    /// Of a gun with a silencer, or an air gun: heard where the gun is, not where its bullet goes.
    QuietShot,
    /// The bullet of such a gun strikes something: heard where it strikes.
    BulletStrike,
    /// A mate's fall thud heard in the outer silent-kill band (3.0-5.5 m clear): guard turns to look without instant camp alarm.
    FallThud,
    /// A mission door was opened nearby.
    Door,
    /// First sighting of a newly darkened lamp or opened closed-by-default door (`S-28`).
    Changed,
    /// This mate dies: his cry and his fall.
    Cry(Place),
}

impl SignKind {
    /// Whether it is a noise and nothing more: nobody was seen, hit or shot at, and no mate is in it.
    pub(crate) fn is_only_a_noise(self) -> bool {
        match self {
            Self::Heard(Noise::Cry(_)) => false,
            Self::Heard(_) | Self::NearBang | Self::FarBang => true,
            Self::Glimpse | Self::ShotAt | Self::Body(_) | Self::MateMissed(_) | Self::MateFell(_) | Self::NoAnswer => false,
        }
    }

    /// The one place that says what a sign can do. No sound makes a man fight: for that he sees for himself, or is hit.
    pub(crate) fn strength(self) -> Strength {
        match self {
            Self::Glimpse | Self::Heard(Noise::CrouchedStep | Noise::Use) => Strength::Weak,
            Self::Heard(
                Noise::Step
                | Noise::Handling
                | Noise::StockBlow
                | Noise::Run
                | Noise::TrapSnap
                | Noise::QuietShot
                | Noise::BulletStrike
                | Noise::FallThud
                | Noise::Door
                | Noise::Changed,
            )
            | Self::NoAnswer => Strength::Strong,
            Self::Heard(Noise::Cry(mate)) | Self::MateFell(mate) => Strength::Grave(News::ManDown(mate)),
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
        // Check bullet whiz BEFORE near_bang_m so a close loud shot from outside `keeps_in` is never downgraded to FarBang.
        if passes.is_some_and(|by| by <= hears.passing_shot_m) {
            Self::ShotAt
        } else if away <= hears.near_bang_m {
            Self::NearBang
        } else {
            Self::FarBang
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mate it happens to.
    const MATE: Place = 3;

    #[test]
    fn each_sign_can_do_what_its_strength_says() {
        for (kind, strength) in [
            (SignKind::Glimpse, Strength::Weak),
            (SignKind::Heard(Noise::CrouchedStep), Strength::Weak),
            (SignKind::Heard(Noise::Use), Strength::Weak),
            (SignKind::Heard(Noise::Step), Strength::Strong),
            (SignKind::Heard(Noise::Handling), Strength::Strong),
            (SignKind::Heard(Noise::StockBlow), Strength::Strong),
            (SignKind::Heard(Noise::Run), Strength::Strong),
            (SignKind::Heard(Noise::TrapSnap), Strength::Strong),
            (SignKind::Heard(Noise::QuietShot), Strength::Strong),
            (SignKind::Heard(Noise::BulletStrike), Strength::Strong),
            (SignKind::MateMissed(MATE), Strength::Grave(News::Missed(MATE))),
            (SignKind::Body(MATE), Strength::Grave(News::Body(MATE))),
            (SignKind::NoAnswer, Strength::Strong),
            (SignKind::ShotAt, Strength::Grave(News::ShotAt)),
            (SignKind::MateFell(MATE), Strength::Grave(News::ManDown(MATE))),
            (SignKind::Heard(Noise::Cry(MATE)), Strength::Grave(News::ManDown(MATE))),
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
