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
    /// The shooting range: one player on team 0 and server-driven targets
    /// on team 1 that never fire. It plays at once, takes nobody else, pays
    /// nothing and leaves no result to settle ([`Self::paid_as`] is `None`).
    ShootingRange,
    /// A mission played at `level`: one to three players on team 0, every other place a body
    /// the server lends to the mission's people. A match against the
    /// server's bots for how it runs ([`Self::vs_bots`]), but it settles
    /// nothing ([`Self::paid_as`] is `None`).
    Mission { level: MissionLevel },
}

/// One of a mission's difficulties: its place among those its file offers (`mission::Head::difficulties`). The
/// lobby and the match server read the same files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct MissionLevel(pub u8);

/// Where a match against the server's bots was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BotsFrom {
    /// Play's Player vs Bots (the lobby's `pvb`).
    Play,
    /// A room made with bots (`rooms.md`), with a PIN or open to anyone
    /// (since 2026-12-07).
    Room(Entry),
    /// The lobby's permanent BOT room.
    Standing,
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
    /// A mission: its players see its end on the results screen, and nothing is paid or counted yet (no
    /// silver, experience, reputation, drop or drop card, rating, quest, daily bonus or history row). Its people
    /// are no rows of that screen.
    Mission,
}

/// What the server's places of a match are, if it has any
/// ([`MatchKind::server_places`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServerPlaces {
    /// Its fighting bots.
    Bots,
    /// A shooting range's targets, which stand, crouch and walk their stations.
    Targets,
    /// Bodies a mission lends to its people.
    Bodies,
}

impl MatchKind {
    /// What the server's places are. Only fighting bots have pockets to
    /// fill and an equipment and a role to read; a target and a body keep
    /// the kits they were given.
    pub fn server_places(self) -> ServerPlaces {
        match self {
            Self::Normal | Self::PrivateRoom | Self::WithBots(_) => ServerPlaces::Bots,
            Self::ShootingRange => ServerPlaces::Targets,
            Self::Mission { .. } => ServerPlaces::Bodies,
        }
    }

    /// How its result is paid; `None` for a kind whose end settles nothing
    /// (the shooting range): no result of it reaches the rewards.
    pub fn paid_as(self) -> Option<PaidAs> {
        match self {
            Self::Normal => Some(PaidAs::Normal),
            Self::PrivateRoom => Some(PaidAs::PrivateRoom),
            Self::WithBots(_) => Some(PaidAs::WithBots),
            Self::Mission { .. } => Some(PaidAs::Mission),
            Self::ShootingRange => None,
        }
    }

    /// Whether it is against the server's bots (the range's targets are
    /// not those bots, a mission's people are): such a match is recorded
    /// with one player in it, ends when it stalls and holds the place of a
    /// player whose game comes back.
    pub fn vs_bots(self) -> bool {
        match self {
            Self::WithBots(_) | Self::Mission { .. } => true,
            Self::Normal | Self::PrivateRoom | Self::ShootingRange => false,
        }
    }

    /// Whether it is a room's with a PIN, with bots or without: its players'
    /// games may show the collision view (`collision-view.md`; the static
    /// info's private room entry). A room with bots anyone may join is not.
    pub fn pin_room(self) -> bool {
        match self {
            Self::PrivateRoom | Self::WithBots(BotsFrom::Room(Entry::Pin)) => true,
            Self::Normal
            | Self::WithBots(BotsFrom::Play | BotsFrom::Room(Entry::Open) | BotsFrom::Standing)
            | Self::ShootingRange
            | Self::Mission { .. } => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BotsFrom, Entry, MatchKind, MissionLevel, PaidAs};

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

    /// A mission runs as a match against the server's bots and settles nothing.
    #[test]
    fn a_mission_is_against_the_servers_bots_and_pays_nothing() {
        let mission = MatchKind::Mission { level: MissionLevel::default() };
        assert!(mission.vs_bots());
        assert_eq!(mission.paid_as(), Some(PaidAs::Mission));
        assert!(!mission.pin_room());
    }
}
