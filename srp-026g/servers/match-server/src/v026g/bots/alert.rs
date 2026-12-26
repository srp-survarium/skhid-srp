//! What a man of a mission's group makes of what he senses while he is not fighting: his awareness, from calm to fighting
//! ([`Awareness`]), and the signs that move it ([`Sign`]). And what his group has been told of it ([`Group`]).
//!
//! Pure: typed values in, typed values out. Nothing here reads a bot, the view or a clock, and no random number is drawn, so the
//! same signs at the same times always make the same man, however often he thinks between them.
//!
//! A man's knowledge is his own until he calls out ([`Call`]). Whoever sees or hears it first has a short time in which he turns
//! and his gun comes up ([`Tell::Startled`]); a man who is stopped in it has told nobody.

mod awareness;
mod calls;
mod ease;
mod errand;
mod eyes;
mod friend;
mod ground;
mod quarry;
mod group;
mod heeds;
mod man;
mod outing;
mod signal;
mod signs;
mod tasks;
#[cfg(test)]
mod tests;
mod times;
mod turns;
mod warned;
mod withdrawal;
mod wreck;

use mapdata::Vec3;

use super::tuning::Metres;
pub(crate) use awareness::{Awareness, Event, Gun, LookPhase, Order, Tell};
pub(crate) use signal::{BELL_RUNS, HELP_RUNS, Signal};
pub(crate) use calls::{Call, Trouble};
pub(crate) use turns::{Faced, Turns};
pub(crate) use withdrawal::Withdrawal;
pub(crate) use heeds::Heeding;
pub(crate) use ease::{Around, ArmSignal, Ease, Gestures, Posing};
pub(crate) use errand::Errand;
pub(crate) use eyes::{Act, Eyes, Figure, Kind, ManSkill, Stance};
pub(crate) use friend::{Gap, SquadFight};
pub(crate) use ground::Ground;
pub(crate) use quarry::{LastKnown, Quarry};
pub(crate) use group::{Group, GroupAlarm, GroupEvent, KeptGroup, Known, Shot};
pub(crate) use man::Man;
pub(crate) use outing::{Goes, Hand};
pub(crate) use signs::{News, Noise, Sign, SignKind, Strength};
pub(crate) use tasks::{Does, Task, share_out};
pub(crate) use times::{Guard, Numbers, Time, Until};
pub(in crate::v026g::bots) use warned::Hazard;
pub(crate) use warned::Warned;
pub(crate) use wreck::{Job, Mark, Means, Turn, Worker};

/// Where a man thinks a thing is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Where {
    At(Vec3),
    /// He knows only the way it came from.
    Towards(Bearing),
}

impl Where {
    /// Whether both are places, and no farther apart than `apart`.
    fn near(self, other: Self, apart: Metres) -> bool {
        match (self, other) {
            (Self::At(one), Self::At(other)) => (one - other).length() <= apart.get(),
            (Self::Towards(_), _) | (_, Self::Towards(_)) => false,
        }
    }

    /// What he knows of it once he has learned `newer`: a direction does not take a place from him.
    fn then(self, newer: Self) -> Self {
        match (self, newer) {
            (Self::At(_), Self::Towards(_)) => self,
            (Self::Towards(_), Self::Towards(_)) | (_, Self::At(_)) => newer,
        }
    }
}

/// A direction on the ground as the view's yaw (`kin::yaw_of`), radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bearing(pub(crate) f32);
