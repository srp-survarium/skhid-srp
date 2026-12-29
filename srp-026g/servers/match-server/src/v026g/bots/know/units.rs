//! What a team believes of Research's units ([`UnitBeliefs`]): the HUD each world (`view::UnitsShown`), from its own
//! side, with when each unit's activity began, and the attacks on our units. Nothing of the enemies inside: their count
//! and roster are not on the HUD. (Decision 8, the count of the enemies advancing read off the timer as a sharp player
//! reads it, was read each world and never by a play, the plan or the answers: it is not built. The timer's seconds
//! stay: Contest steps inside by them.)

use std::num::NonZeroU16;

use super::super::side::Team;
use super::super::view::{Shown, UnitShown, UnitsShown};

/// A side as the team sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnitOwner {
    Ours,
    Theirs,
}

impl UnitOwner {
    fn of(team: Team, mine: Team) -> Self {
        if team == mine { Self::Ours } else { Self::Theirs }
    }
}

/// Who advances a unit: our own (the roster says how many), or theirs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Advancer {
    Ours,
    Theirs,
}

/// What the HUD shows over and under a unit, from the team's side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Seen {
    Nothing,
    Advancing { left_s: NonZeroU16, by: Advancer },
    /// The swords.
    Contested,
}

impl Seen {
    /// Whether `other` is the same activity (who advances, or the swords), whatever its seconds.
    fn same_activity(self, other: Self) -> bool {
        match (self, other) {
            (Self::Nothing, Self::Nothing) | (Self::Contested, Self::Contested) => true,
            (Self::Advancing { by: a, .. }, Self::Advancing { by: b, .. }) => {
                matches!((a, b), (Advancer::Ours, Advancer::Ours) | (Advancer::Theirs, Advancer::Theirs))
            }
            _ => false,
        }
    }
}

/// One unit as the team believes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct UnitBelief {
    /// The unit's letter (`cp_id`).
    pub(crate) cp_id: u32,
    pub(crate) owner: Option<UnitOwner>,
    /// The ring: whose capture, in thousandths.
    pub(crate) ring: Option<(UnitOwner, u16)>,
    pub(crate) seen: Seen,
    /// When the HUD began to show this activity (match ms).
    pub(crate) since_ms: u32,
    /// Our places inside, by place (the HUD's larger circle for the bot inside, the teammates' markers).
    pub(crate) ours_inside: u32,
    /// The attack on it, while it is ours and the HUD shows the enemies on it ([`Attack`]).
    pub(crate) attack: Option<Attack>,
}

/// An attack on one of our units as the HUD tells it: from the first world that shows the enemies on it while it is ours
/// (their neutralisation's "!", or the swords), through every change between those two, until it shows neither or the unit
/// is no longer ours. One attack, whatever its timer and swords do: the team answers it once (`unit_answers.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Attack {
    /// When the HUD first showed it (match ms).
    pub(crate) since_ms: u32,
}

impl Attack {
    /// The attack on a unit of `owner` the HUD shows as `seen` now (`now`), going on from `before` (the same unit's last
    /// world): none unless the unit is ours and the enemies are on it.
    fn of(owner: Option<UnitOwner>, seen: Seen, before: Option<Attack>, now: u32) -> Option<Self> {
        let on_it = matches!(seen, Seen::Advancing { by: Advancer::Theirs, .. } | Seen::Contested);
        (owner == Some(UnitOwner::Ours) && on_it).then(|| before.unwrap_or(Self { since_ms: now }))
    }
}

/// The team's belief of every unit, in the config's order; empty outside Research.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct UnitBeliefs {
    units: Vec<UnitBelief>,
}

impl UnitBeliefs {
    /// The units as the team believes them now.
    pub(crate) fn units(&self) -> &[UnitBelief] {
        &self.units
    }

    /// `team` reads its HUD at match time `now`.
    pub(crate) fn read(&mut self, team: Team, shown: &UnitsShown, now: u32) {
        let before = std::mem::take(&mut self.units);
        self.units = shown
            .units
            .iter()
            .enumerate()
            .map(|(i, unit)| {
                let seen = seen(team, unit);
                let was = before.get(i).filter(|was| was.cp_id == unit.cp_id);
                let since_ms = match was {
                    Some(was) if was.seen.same_activity(seen) => was.since_ms,
                    _ => now,
                };
                let owner = unit.owner.map(|owner| UnitOwner::of(owner, team));
                UnitBelief {
                    cp_id: unit.cp_id,
                    owner,
                    ring: unit.ring.map(|ring| (UnitOwner::of(ring.team, team), ring.permille)),
                    seen,
                    since_ms,
                    ours_inside: unit.own_inside(team),
                    attack: Attack::of(owner, seen, was.and_then(|was| was.attack), now),
                }
            })
            .collect();
    }
}

fn seen(team: Team, unit: &UnitShown) -> Seen {
    match unit.shown {
        Shown::Nothing => Seen::Nothing,
        Shown::Contested => Seen::Contested,
        Shown::Advancing { by, left_s } => Seen::Advancing {
            left_s,
            by: match UnitOwner::of(by, team) {
                UnitOwner::Ours => Advancer::Ours,
                UnitOwner::Theirs => Advancer::Theirs,
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::super::view::research::tests::{inside, params, rule};
    use research_rule as rr;

    fn secs(s: u16) -> NonZeroU16 {
        NonZeroU16::new(s).unwrap()
    }

    /// Our own advance and theirs, each as the team sees it; the activity's start is kept while it lasts, its seconds aside,
    /// and starts again when it changes.
    #[test]
    fn an_advance_is_ours_or_theirs_and_its_start_is_kept_while_it_lasts() {
        let mut r = rule([0, 0]);
        inside(&mut r, 2, 0, 0, 1);
        r.units[2].taking = 0;
        let mut beliefs = UnitBeliefs::default();
        beliefs.read(Team::First, &UnitsShown::of(&r, &params()).unwrap(), 1_000);
        r.units[2].progress = rr::FULL / 5;
        beliefs.read(Team::First, &UnitsShown::of(&r, &params()).unwrap(), 5_000);
        let c = beliefs.units()[2];
        assert_eq!(c.seen, Seen::Advancing { left_s: secs(16), by: Advancer::Ours });
        assert_eq!((c.ring, c.since_ms), (Some((UnitOwner::Ours, 200)), 1_000));
        assert_eq!((c.cp_id, c.owner, c.ours_inside), (2, None, 1));
        // Team 1 reads the same unit as theirs, one of them.
        let mut other = UnitBeliefs::default();
        other.read(Team::Second, &UnitsShown::of(&r, &params()).unwrap(), 5_000);
        assert_eq!(other.units()[2].seen, Seen::Advancing { left_s: secs(16), by: Advancer::Theirs });
        assert_eq!(other.units()[2].ring, Some((UnitOwner::Theirs, 200)));
        // An enemy joins: the swords, from now.
        inside(&mut r, 2, 1, 5, 1);
        beliefs.read(Team::First, &UnitsShown::of(&r, &params()).unwrap(), 12_000);
        assert_eq!((beliefs.units()[2].seen, beliefs.units()[2].since_ms), (Seen::Contested, 12_000));
    }

    /// An attack on our unit lasts from the first world that shows the enemies on it, through the swords (one of ours
    /// comes in) and back to their "!", until the HUD shows nothing there; a unit not ours is no attack of theirs.
    #[test]
    fn an_attack_on_our_unit_lasts_from_their_first_world_through_the_swords() {
        use survarium::v026g::match_msgs::snapshot::Research;
        let mut r = rule([0, 0]);
        // B ours and full; C nobody's.
        r.units[1].owner = 0;
        r.units[1].taking = 0;
        r.units[1].progress = rr::FULL;
        let mut beliefs = UnitBeliefs::default();
        let mut read = |r: &Research, now: u32| {
            beliefs.read(Team::First, &UnitsShown::of(r, &params()).unwrap(), now);
            (beliefs.units()[1].attack, beliefs.units()[2].attack)
        };
        assert_eq!(read(&r, 1_000), (None, None));
        // One of theirs comes into B (their "!" for us) and one into C.
        inside(&mut r, 1, 1, 5, 1);
        inside(&mut r, 2, 1, 6, 1);
        r.units[2].taking = 1;
        let since = Some(Attack { since_ms: 2_000 });
        assert_eq!(read(&r, 2_000), (since, None));
        // One of ours comes in: the swords, the same attack.
        inside(&mut r, 1, 0, 0, 1);
        assert_eq!(read(&r, 4_000).0, since);
        // Ours dies there: their "!" again, the same attack.
        r.units[1].counts[0] = 0;
        r.units[1].inside[0] = 0;
        assert_eq!(read(&r, 6_000).0, since);
        // They leave: no attack; they come back: a new one.
        r.units[1].counts[1] = 0;
        r.units[1].inside[1] = 0;
        assert_eq!(read(&r, 8_000).0, None);
        inside(&mut r, 1, 1, 5, 1);
        assert_eq!(read(&r, 9_000).0, Some(Attack { since_ms: 9_000 }));
    }
}
