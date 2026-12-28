//! What a man of a mission's group does about the players, for the match to tell them ([`Did`]): the steps of his alarm that a player
//! should know of, and who caused them. The men themselves never go by it.

use mission::words::Bark;

use super::super::super::alert::{Awareness, Call, Event, LookPhase, News, Sign, SignKind, Tell, Trouble};
use super::super::super::view::Place;

/// A man did this, at the place `by` of the match. `caused_by`: whose doing it was, as far as that can be said.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Did {
    pub by: usize,
    pub what: Bark,
    pub caused_by: Option<usize>,
    /// It is said to the players within so many metres of him alone. None: to all whom it concerns.
    pub within_m: Option<f32>,
}

/// A bot's part.
#[derive(Clone, Debug, Default)]
pub(super) struct Record {
    /// What the match has not taken yet.
    done: Vec<Did>,
    /// The enemy who stirred him last, or stirred the mate whose word he goes by, since he was last at ease.
    stirred_by: Option<Place>,
}

impl Record {
    /// This enemy stirs him now, if anybody does. `called`: whose doing his mates' calls are, for a man who knows of nobody himself.
    pub(super) fn stirs(&mut self, enemy: Option<Place>, called: Option<Place>, is_at_ease: bool) {
        self.stirred_by = enemy.or(self.stirred_by.filter(|_| !is_at_ease)).or(called);
    }

    pub(super) fn stirred_by(&self) -> Option<Place> {
        self.stirred_by
    }

    pub(super) fn does(&mut self, by: Place, what: Bark) {
        self.says(by, what, None);
    }

    /// The same, told to the players within so many metres of him alone.
    pub(super) fn says(&mut self, by: Place, what: Bark, within_m: Option<f32>) {
        self.done.push(Did { by, what, caused_by: self.stirred_by, within_m });
    }

    /// At `event` he has gone from `was` to `is`, and called this out as he did.
    pub(super) fn steps(&mut self, by: Place, event: Event, was: &Awareness, is: &Awareness, calls: &[Call]) {
        for &what in shown_of(event, was, is, calls) {
            self.does(by, what);
        }
    }

    pub(super) fn take(&mut self) -> Vec<Did> {
        std::mem::take(&mut self.done)
    }
}

/// What a player should know of a step. A man whom a mate has told shows nothing new: the mate's own step has said it.
fn shown_of(event: Event, was: &Awareness, is: &Awareness, calls: &[Call]) -> &'static [Bark] {
    let news = calls.iter().filter_map(|call| match call {
        Call::Trouble(Trouble { news, .. }) => Some(*news),
        Call::Look(_) | Call::Goes { .. } | Call::Nothing(_) | Call::BreaksOff => None,
    });
    let fights = |man: &Awareness| matches!(man, Awareness::Fighting { tell: Tell::Told, .. });
    let goes = |man: &Awareness| matches!(man, Awareness::Looking { phase: LookPhase::Going { .. }, .. });
    // A shot near him sends him after its man at once, with no look first: that he searches is all there is to read.
    let is_shot_at_hand = matches!(event, Event::Sign(Sign { kind: SignKind::NearBang, .. }));
    let was_after_him = matches!(was, Awareness::Searching { .. } | Awareness::Fighting { .. });
    let startled = |man: &Awareness| {
        matches!(man, Awareness::Searching { tell: Tell::Startled { .. }, .. } | Awareness::Fighting { tell: Tell::Startled { .. }, .. })
    };
    match (was, is, news.max()) {
        (_, _, Some(News::Enemy)) if !fights(was) => &[Bark::SawYou],
        (_, Awareness::Searching { .. }, Some(News::ManDown(_))) => &[Bark::ManDown, Bark::LostSight],
        (_, Awareness::Searching { .. }, Some(News::Body(_))) => &[Bark::FoundBody, Bark::LostSight],
        (_, Awareness::Searching { .. }, Some(News::Missed(_))) => &[Bark::Missing, Bark::LostSight],
        // In a fight he calls it over his own gun, and nothing else of him is new to read.
        (_, Awareness::Fighting { .. }, Some(News::Body(_))) => &[Bark::FoundBody],
        (_, Awareness::Fighting { .. }, Some(News::Missed(_))) => &[Bark::Missing],
        (_, Awareness::Searching { .. }, Some(News::ShotAt)) | (Awareness::Fighting { .. }, Awareness::Searching { .. }, _) => &[Bark::LostSight],
        _ if startled(is) && !startled(was) && !was_after_him => &[Bark::Suspicious],
        (Awareness::AtPost { .. }, Awareness::Suspicious { .. } | Awareness::Looking { phase: LookPhase::Facing, .. }, _) => &[Bark::Suspicious],
        (Awareness::Looking { .. } | Awareness::Searching { .. } | Awareness::Fighting { .. }, Awareness::AtPost { .. }, _) => &[Bark::CalmAgain],
        (_, Awareness::Searching { .. }, _) if is_shot_at_hand && !was_after_him => &[Bark::LostSight],
        _ if goes(is) && !goes(was) => &[Bark::LostSight],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::alert::{Time, Where};

    #[test]
    fn a_man_in_a_fight_still_says_whom_he_found() {
        let at = Where::At(mapdata::Vec3::ZERO);
        let fights = Awareness::Fighting { enemy: at, contact: Time::of_clock(0), tell: Tell::Told };
        for (news, said) in [(News::Body(2), Bark::FoundBody), (News::Missed(2), Bark::Missing)] {
            let calls = [Call::Trouble(Trouble { news, at })];
            assert_eq!(shown_of(Event::Arrived, &fights, &fights, &calls), [said]);
        }
    }

    /// He fights one player and hears of another: he goes on because of his own, until he is at ease again.
    #[test]
    fn a_mates_word_counts_for_a_man_who_knows_of_nobody_himself() {
        let (his, a_mates) = (Some(1), Some(2));
        let mut record = Record::default();
        for (enemy, called, is_at_ease, by) in [
            (None, a_mates, true, a_mates),
            (his, a_mates, false, his),
            (None, a_mates, false, his),
            (None, None, false, his),
            (None, a_mates, true, a_mates),
            (None, None, true, None),
        ] {
            record.stirs(enemy, called, is_at_ease);
            assert_eq!(record.stirred_by(), by, "{enemy:?}, {called:?}, {is_at_ease}");
        }
    }
}
