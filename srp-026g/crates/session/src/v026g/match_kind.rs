//! Who a match is for: set once, where the lobby makes it, and carried with
//! it to the match server, its live view (`GET /api/stats`) and its result.

pub use survarium::v026g::lobby::rooms::Entry;
use survarium::v026g::maps::Sides;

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
    /// The shooting range: one player on team 0 and server-driven targets
    /// on team 1 that never fire. It plays at once, takes nobody else, pays
    /// nothing and leaves no result to settle ([`Self::paid_as`] is `None`).
    ShootingRange,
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

impl BotsFrom {
    /// Whether the bots of a match of `sides` made here leave it for players who come while it is played: the lobby
    /// sends players into such a match, the match server takes its bots out (`matchmaking_policy::BotFill`).
    pub fn makes_room(self, sides: Sides) -> bool {
        match (self, sides) {
            // The match of the one player who chose it.
            (Self::Play, Sides::Teams | Sides::Own) => false,
            // Its two teams play the size their room was made with from the start: who comes plays the next match.
            (Self::Room(Entry::Pin | Entry::Open), Sides::Teams) => false,
            (Self::Room(Entry::Pin | Entry::Open), Sides::Own) => true,
            (Self::Standing, Sides::Teams | Sides::Own) => true,
        }
    }
}

/// What a match pays ([`MatchKind::paid_as`]): all a result needs of its kind.
/// A kind that settles nothing has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaidAs {
    Normal,
    /// Nothing to anyone in it, and its screen takes no drop card (the
    /// owner's of 2026-10-20; `docs/notes/rooms.md`).
    PrivateRoom,
    /// Same base payout and item levels, quests and daily bonus, all of it
    /// only for a player who played the match to its own end
    /// (`rewards::Reward::forfeited`; for quests and the daily bonus a late
    /// joiner must have been in it for `rewards::COUNTED_STAY_MS` too). No balance rating (a bot in it or
    /// none); its screen takes a drop card.
    WithBots,
}

impl MatchKind {
    /// How its result is paid; `None` for a kind whose end settles nothing
    /// (the shooting range): no result of it reaches the rewards.
    pub fn paid_as(self) -> Option<PaidAs> {
        match self {
            Self::Normal => Some(PaidAs::Normal),
            Self::PrivateRoom => Some(PaidAs::PrivateRoom),
            Self::WithBots(_) => Some(PaidAs::WithBots),
            Self::ShootingRange => None,
        }
    }

    /// Whether it is against the server's bots (the range's targets are
    /// not those bots).
    pub fn vs_bots(self) -> bool {
        self.paid_as() == Some(PaidAs::WithBots)
    }

    /// Whether it is a room's with a PIN, with bots or without: its players'
    /// games may show the collision view (`collision-view.md`; the static
    /// info's private room entry). A room with bots anyone may join is not.
    pub fn pin_room(self) -> bool {
        match self {
            Self::PrivateRoom | Self::WithBots(BotsFrom::Room(Entry::Pin)) => true,
            Self::Normal
            | Self::WithBots(BotsFrom::Play | BotsFrom::Room(Entry::Open) | BotsFrom::Standing)
            | Self::ShootingRange => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BotsFrom, Entry, MatchKind, PaidAs, Sides};

    #[test]
    fn bots_make_room_in_a_public_round_and_where_every_player_is_alone_in_a_room() {
        for (from, teams, own) in [
            (BotsFrom::Play, false, false),
            (BotsFrom::Room(Entry::Pin), false, true),
            (BotsFrom::Room(Entry::Open), false, true),
            (BotsFrom::Standing, true, true),
        ] {
            assert_eq!((from.makes_room(Sides::Teams), from.makes_room(Sides::Own)), (teams, own), "{from:?}");
        }
    }

    #[test]
    fn a_match_with_bots_pays_alike_from_play_or_a_room() {
        let of = |kind: MatchKind| (kind.paid_as(), kind.pin_room());
        assert_eq!(of(MatchKind::Normal), (Some(PaidAs::Normal), false));
        assert_eq!(of(MatchKind::PrivateRoom), (Some(PaidAs::PrivateRoom), true));
        assert_eq!(
            of(MatchKind::WithBots(BotsFrom::Standing)),
            (Some(PaidAs::WithBots), false)
        );
        assert_eq!(of(MatchKind::WithBots(BotsFrom::Play)), (Some(PaidAs::WithBots), false));
        assert_eq!(of(MatchKind::WithBots(BotsFrom::Room(Entry::Pin))), (Some(PaidAs::WithBots), true));
        assert_eq!(of(MatchKind::WithBots(BotsFrom::Room(Entry::Open))), (Some(PaidAs::WithBots), false));
    }

    /// The shooting range settles nothing, is no match against the server's
    /// bots and no room with a PIN.
    #[test]
    fn the_shooting_range_pays_nothing_and_is_no_bot_match() {
        let range = MatchKind::ShootingRange;
        assert_eq!(range.paid_as(), None);
        assert!(!range.vs_bots());
        assert!(!range.pin_room());
        // The others' answers are what they were.
        assert!(MatchKind::WithBots(BotsFrom::Play).vs_bots());
        assert!(!MatchKind::Normal.vs_bots() && !MatchKind::PrivateRoom.vs_bots());
    }
}
