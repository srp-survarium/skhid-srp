//! What players have fired and thrown, as the story of a mission hears of it: each shot and each blast once.

use std::collections::BTreeSet;

use mapdata::Vec3;

use super::live_grenades::{LiveGrenade, Phase};
use super::view::{Heard, MatchView, Place, SoundKind};

/// How far the story has heard the match's bangs.
#[derive(Default)]
pub(crate) struct Bangs {
    shots: Heard,
    /// The grenades that it knows to have gone off, by who threw each and when.
    gone_off: BTreeSet<(Place, u32)>,
}

/// Where each was.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct NewBangs {
    /// Of guns without a silencer: the shooter's feet.
    pub(crate) shots: Vec<Vec3>,
    /// Of frag grenades: where the server reckons that each has gone off.
    pub(crate) blasts: Vec<Vec3>,
}

impl Bangs {
    /// What players have set off since it was last asked.
    pub(crate) fn hear(&mut self, view: &MatchView, is_player: impl Fn(Place) -> bool) -> NewBangs {
        let new = self.shots.take(&view.sounds).iter();
        let loud = new.filter(|sound| sound.kind == SoundKind::Shot && !sound.is_quiet_shot() && is_player(sound.from));
        let shots = loud.map(|sound| sound.at).collect();
        self.gone_off.retain(|&(by, press)| view.grenades.iter().any(|one| (one.by, one.press) == (by, press)));
        let gone_off = view.grenades.iter().filter(|one| is_player(one.by) && one.blast_at() <= view.clock);
        let new = gone_off.filter(|one| self.gone_off.insert((one.by, one.press)));
        let blasts = new.filter_map(|one| blast_of(one, view)).collect();
        NewBangs { shots, blasts }
    }
}

/// Where it lies as it goes off; one that was held to its blast goes off with its thrower.
fn blast_of(grenade: &LiveGrenade, view: &MatchView) -> Option<Vec3> {
    match grenade.phase {
        Phase::Flying { rest, .. } => Some(rest),
        Phase::InDeadHand { at, .. } => Some(at),
        Phase::Pressed { .. } => view.place(grenade.by).map(|thrower| thrower.feet),
    }
}

#[cfg(test)]
mod tests;
