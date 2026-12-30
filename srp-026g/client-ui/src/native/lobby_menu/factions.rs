//! The factions' names, ranks and what the player is worth to each. The
//! shop, the missions and the bar read them.

pub(crate) mod message;

use super::ids::{Faction, Reputation};
use super::message::Message;
use super::{missions, top_bar};
use message::{Message as Own, Rank, Seller, Standing};
use std::collections::BTreeMap;

/// What the game tells of them in three calls, in any order.
#[derive(Default)]
pub(crate) struct Factions {
    sellers: Vec<Seller>,
    ranks: Vec<Rank>,
    standings: BTreeMap<Faction, Standing>,
    active: Option<Faction>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Change {
    Sellers,
    Ranks,
    Standing(Faction),
    Active,
}

/// How far the player is with a faction, as its tab shows it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Progress<'a> {
    pub name: &'a str,
    pub rank: &'a Rank,
    /// Of what the next rank takes past this one. The last rank is full.
    pub gained: Reputation,
    pub needed: Reputation,
    /// Why nothing is sold to the player, if so.
    pub refusal: Option<&'a str>,
}

impl Progress<'_> {
    /// Nothing for a faction that refuses the player.
    pub fn percent(self) -> u32 {
        let share = u64::from(self.gained.0) * 100;
        match self.refusal {
            Some(_) => 0,
            None => share.checked_div(self.needed.0.into()).unwrap_or(0) as u32,
        }
    }
}

impl Factions {
    /// `None` when it says nothing new.
    pub fn told(&mut self, message: &Message) -> Option<Change> {
        match message {
            Message::Factions(Own::Sellers(sellers)) => {
                self.sellers.clone_from(sellers);
                Some(Change::Sellers)
            }
            Message::Factions(Own::Ranks(ranks)) => {
                self.ranks.clone_from(ranks);
                Some(Change::Ranks)
            }
            Message::Factions(Own::Standing(standing)) => {
                let before = self.standings.insert(standing.faction, standing.clone());
                (before.as_ref() != Some(standing)).then_some(Change::Standing(standing.faction))
            }
            // The game tells both the same, one after the other (0x225D33,
            // 0x225E18).
            &Message::Missions(missions::message::Message::Active(active))
            | &Message::TopBar(top_bar::message::Message::Faction {
                faction: active, ..
            }) => {
                let before = std::mem::replace(&mut self.active, active);
                (before != active).then_some(Change::Active)
            }
            _ => None,
        }
    }

    /// In the game's order. The shop has tabs for the first four.
    pub fn sellers(&self) -> &[Seller] {
        &self.sellers
    }

    pub fn name(&self, faction: Faction) -> Option<&str> {
        let mut sellers = self.sellers.iter();
        let seller = sellers.find(|seller| seller.faction == faction)?;
        Some(&seller.name)
    }

    /// From the first to the last.
    pub fn ranks(&self, faction: Faction) -> impl Iterator<Item = &Rank> {
        self.ranks
            .iter()
            .filter(move |rank| rank.faction == faction)
    }

    pub fn rank(&self, faction: Faction, rank: u32) -> Option<&Rank> {
        self.ranks(faction).find(|known| known.rank == rank)
    }

    pub fn standing(&self, faction: Faction) -> Option<&Standing> {
        self.standings.get(&faction)
    }

    /// Whose missions the player does.
    pub fn active(&self) -> Option<Faction> {
        self.active
    }

    /// `None` until all three calls told of the faction. The game tells the
    /// standing with the four that sell.
    pub fn progress(&self, faction: Faction) -> Option<Progress<'_>> {
        let standing = self.standing(faction)?;
        let rank = self.rank(faction, standing.rank)?;
        let (gained, needed) = match self.rank(faction, standing.rank + 1) {
            Some(next) => (
                standing.reputation.0.saturating_sub(rank.reputation.0),
                next.reputation.0 - rank.reputation.0,
            ),
            None => (rank.reputation.0, rank.reputation.0),
        };
        Some(Progress {
            name: self.name(faction)?,
            rank,
            gained: Reputation(gained),
            needed: Reputation(needed),
            refusal: standing.refusal.as_deref(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::wire::tests::object;
    use super::*;
    use crate::Value;

    const SCAVENGERS: Faction = Faction::Scavengers;

    fn standing(rank: u32, reputation: u32, refusal: &str) -> Message {
        let args: [Value; 4] = [1u32.into(), rank.into(), reputation.into(), refusal.into()];
        Message::parse("setup_player_progress", &args).unwrap()
    }

    /// The live dictionary's first ranks of the Scavengers.
    fn ranks() -> Message {
        let rank = |(level, reputation): (u32, u32)| {
            object([
                ("faction_id", 1u32.into()),
                ("level", level.into()),
                ("name", format!("Rank {level}").into()),
                ("reputation", reputation.into()),
            ])
        };
        let ranks = [(0, 0), (1, 100), (2, 420)].map(rank).into();
        Message::parse("setup_level_data", &[Value::List(ranks)]).unwrap()
    }

    fn sellers() -> Message {
        let seller = object([("faction_id", 1u32.into()), ("name", "Scavengers".into())]);
        Message::parse("shop_list.fillSellers", &[Value::List(vec![seller])]).unwrap()
    }

    #[test]
    fn a_progress_needs_three_calls_in_any_order() {
        let mut factions = Factions::default();
        let changed = Some(Change::Standing(SCAVENGERS));
        assert_eq!(factions.told(&standing(1, 180, "")), changed);
        assert_eq!(factions.told(&standing(1, 180, "")), None);
        assert_eq!(factions.told(&sellers()), Some(Change::Sellers));
        assert_eq!(factions.progress(SCAVENGERS), None);
        assert_eq!(factions.told(&ranks()), Some(Change::Ranks));
        let progress = factions.progress(SCAVENGERS).unwrap();
        assert_eq!(
            (progress.name, &*progress.rank.name),
            ("Scavengers", "Rank 1")
        );
        assert_eq!(
            (progress.gained, progress.needed),
            (Reputation(80), Reputation(320))
        );
        assert_eq!(progress.percent(), 25);
        assert_eq!(factions.ranks(SCAVENGERS).count(), 3);
        assert_eq!(factions.progress(Faction::Border), None);

        // Refused, the player has a rank and no progress.
        factions.told(&standing(1, 180, "Locked"));
        let refused = factions.progress(SCAVENGERS).unwrap();
        assert_eq!((refused.refusal, refused.percent()), (Some("Locked"), 0));
        // The last rank is full, however much was earned.
        factions.told(&standing(2, 9000, ""));
        assert_eq!(factions.progress(SCAVENGERS).unwrap().percent(), 100);
    }

    #[test]
    fn the_active_faction_is_told_twice_and_changes_once() {
        let mut factions = Factions::default();
        let missions = Message::parse("set_quest_active_faction", &[3u32.into()]);
        let bar = Message::parse("set_active_faction", &[3u32.into(), "Renaissance".into()]);
        assert_eq!(factions.told(&missions.unwrap()), Some(Change::Active));
        assert_eq!(factions.told(&bar.unwrap()), None);
        assert_eq!(factions.active(), Some(Faction::Renaissance));
    }
}
