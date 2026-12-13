//! Who a match is for: set once, where the lobby makes it, and carried with
//! it to the match server, its live view (`GET /api/stats`) and its result.

pub use survarium::v026g::lobby::rooms::Entry;

/// The kind of a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchKind {
    /// Players against players, paid as usual: Play's matchmaking (its
    /// public rooms too, which have no PIN) or a clan match. The only kind
    /// a release waits for with `release.sh --end-bot-and-private-matches`.
    Normal,
    /// A room with a PIN, made without bots: it pays nothing.
    PrivateRoom,
    /// Against the server's bots, paid as against bots, however it was
    /// made (the owner's of 2026-11-05 for a room: "this should still give
    /// bot rewards"), and whoever fills its places: a room with bots its
    /// members fill has no bot and moves no balance rating either (the owner's of
    /// 2026-11-29: "play vs bots is always its enum"). With more than one
    /// human in it the match server holds its pay to the farm caps
    /// (`match-server` `reward_caps::Farming`).
    WithBots(BotsFrom),
}

/// Where a match against the server's bots was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BotsFrom {
    /// Play's Player vs Bots (the lobby's `pvb`).
    Play,
    /// A room made with bots (`rooms.md`), with a PIN or open to anyone
    /// (since 2026-12-07).
    Room(Entry),
    /// The lobby's permanent BOT room. New players can replace bots during play.
    Standing,
}

/// What a match pays ([`MatchKind::paid_as`]): all a result needs of its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaidAs {
    Normal,
    /// Nothing to anyone in it, and its screen takes no drop card (the
    /// owner's of 2026-10-20; `docs/notes/rooms.md`).
    PrivateRoom,
    /// [`super::rewards::Terms::pvb_pay`] of its silver and experience,
    /// rewards and drops at a capped level, no quest, daily bonus or balance
    /// rating (a bot in it or none); its screen takes a drop card.
    WithBots,
}

impl MatchKind {
    pub fn paid_as(self) -> PaidAs {
        match self {
            Self::Normal => PaidAs::Normal,
            Self::PrivateRoom => PaidAs::PrivateRoom,
            Self::WithBots(_) => PaidAs::WithBots,
        }
    }

    /// Whether it is against the server's bots.
    pub fn vs_bots(self) -> bool {
        self.paid_as() == PaidAs::WithBots
    }

    /// Whether it is a room's with a PIN, with bots or without: its players'
    /// games may show the collision view (`collision-view.md`; the static
    /// info's private room entry). A room with bots anyone may join is not.
    pub fn pin_room(self) -> bool {
        match self {
            Self::PrivateRoom | Self::WithBots(BotsFrom::Room(Entry::Pin)) => true,
            Self::Normal | Self::WithBots(BotsFrom::Play | BotsFrom::Room(Entry::Open) | BotsFrom::Standing) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BotsFrom, Entry, MatchKind, PaidAs};

    #[test]
    fn a_match_with_bots_pays_alike_from_play_or_a_room() {
        let of = |kind: MatchKind| (kind.paid_as(), kind.pin_room());
        assert_eq!(of(MatchKind::Normal), (PaidAs::Normal, false));
        assert_eq!(of(MatchKind::PrivateRoom), (PaidAs::PrivateRoom, true));
        assert_eq!(
            of(MatchKind::WithBots(BotsFrom::Standing)),
            (PaidAs::WithBots, false)
        );
        assert_eq!(of(MatchKind::WithBots(BotsFrom::Play)), (PaidAs::WithBots, false));
        assert_eq!(of(MatchKind::WithBots(BotsFrom::Room(Entry::Pin))), (PaidAs::WithBots, true));
        assert_eq!(of(MatchKind::WithBots(BotsFrom::Room(Entry::Open))), (PaidAs::WithBots, false));
    }
}
