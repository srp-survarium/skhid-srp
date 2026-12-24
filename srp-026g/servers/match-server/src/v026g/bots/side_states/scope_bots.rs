//! The bots of one [`Scope`]: those who share what they know.

use super::super::side::Scope;
use super::super::{Bot, Place};

/// `scope`'s bots among the match's, in place order.
pub(in super::super) fn scope_bots(bots: &[Option<Bot>], scope: Scope) -> impl Iterator<Item = &Bot> {
    bots.iter().flatten().filter(move |bot| bot.scope() == scope)
}

/// The match's bots as one pass of a commander reaches them: its scope's, and no other.
pub(in super::super) struct ScopeBots<'a> {
    scope: Scope,
    bots: &'a mut [Option<Bot>],
}

impl<'a> ScopeBots<'a> {
    pub(in super::super) fn of(scope: Scope, bots: &'a mut [Option<Bot>]) -> Self {
        Self { scope, bots }
    }

    /// Whose they are.
    pub(in super::super) fn scope(&self) -> Scope {
        self.scope
    }

    /// In place order.
    pub(in super::super) fn iter(&self) -> impl Iterator<Item = &Bot> {
        scope_bots(self.bots, self.scope)
    }

    /// In place order.
    pub(in super::super) fn iter_mut(&mut self) -> impl Iterator<Item = &mut Bot> {
        let scope = self.scope;
        self.bots.iter_mut().flatten().filter(move |bot| bot.scope() == scope)
    }

    /// The bot at `place`; none for a human's place or another scope's bot.
    pub(in super::super) fn get(&self, place: Place) -> Option<&Bot> {
        self.bots.get(place)?.as_ref().filter(|bot| bot.scope() == self.scope)
    }

    /// [`Self::get`], to change it.
    pub(in super::super) fn get_mut(&mut self, place: Place) -> Option<&mut Bot> {
        let scope = self.scope;
        self.bots.get_mut(place)?.as_mut().filter(|bot| bot.scope() == scope)
    }

    /// The side of the map they play from: each bot of a scope has the same.
    pub(in super::super) fn map_side(&self) -> Option<i32> {
        self.iter().next().and_then(|bot| bot.map_side)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::Tuning;
    use super::super::super::side::Side;
    use super::*;

    /// Six places: the first team's bots at 0, 2 and 5, the second team's at 1 and 3, a human at 4.
    fn six_places() -> Vec<Option<Bot>> {
        let tuning = Tuning::default();
        let bot = |place, side| Some(Bot::new(1, place, side, None, &tuning));
        vec![bot(0, Side::FIRST), bot(1, Side::SECOND), bot(2, Side::FIRST), bot(3, Side::SECOND), None, bot(5, Side::FIRST)]
    }

    #[test]
    fn a_pass_goes_through_its_own_bots_in_place_order() {
        let mut bots = six_places();
        for (scope, places) in [(Scope::FIRST, &[0, 2, 5][..]), (Scope::SECOND, &[1, 3])] {
            let mut own = ScopeBots::of(scope, &mut bots);
            assert_eq!(own.iter().map(|bot| bot.place).collect::<Vec<_>>(), places);
            assert_eq!(own.iter_mut().map(|bot| bot.place).collect::<Vec<_>>(), places);
        }
    }

    #[test]
    fn a_pass_reaches_no_other_scopes_bot_by_its_place() {
        let mut bots = six_places();
        let mut own = ScopeBots::of(Scope::FIRST, &mut bots);
        for (place, is_own) in [(0, true), (1, false), (2, true), (3, false), (4, false), (5, true), (6, false)] {
            assert_eq!(own.get(place).map(|bot| bot.place), is_own.then_some(place));
            assert_eq!(own.get_mut(place).map(|bot| bot.place), is_own.then_some(place));
        }
    }
}
