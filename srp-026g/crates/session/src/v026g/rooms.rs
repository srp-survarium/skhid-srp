//! Rooms (the players call them servers): a player-made place in the lobby
//! where players wait together, vote on the next map and play match after
//! match. The owner's rules of 2026-10-16:
//!
//! - The lobby keeps three public rooms with equipment caps 5, 10 and 15
//!   and creates more for queues. Players create private rooms only, with
//!   a PIN and a chosen pool. A private room has no max level ([`Door`]).
//!   A room is named after its maker and cannot be changed once made.
//!   Only a private room's owner may take a member out.
//! - Once two players are in it who can play (a kit with a weapon and its
//!   ammo, equipment within the max level; one who cannot is marked red in
//!   the room, counts for nothing, and is taken out of the room when the
//!   match starts without it), the vote runs for 15 s (`RoomRules::vote`) and the
//!   room's own wait together, always whole, a full room too: its players
//!   may still be changing their equipment (the owner's of 2026-10-17). The
//!   vote stays open until the match starts, and its winner then is the
//!   match's map (the owner's of 2026-10-19: no time between the vote and
//!   the start in which the map is fixed). A public room draws up to eight
//!   cards, four per row for mixed rooms. Private rooms draw up to four. The
//!   first vote opens when the room is made and the next when its match
//!   starts. A member can change their vote. Each card is a map with its
//!   weather and mode (a `maps_dict` id), drawn mode first, then map, then
//!   weather, from pools without putting back: no mode and no map on two
//!   cards while the pool has others (the owner's of 2026-11-15, [`Left`]),
//!   every version of a map one map (the owner's of 2026-11-26: "Rudnya
//!   maps of different versions all count like a single Rudnya",
//!   [`maps::Place`]); the card with
//!   the most votes is played, a tie and no vote at all are drawn at
//!   random. Free for All is one mode of the pool like any other, on any
//!   card, its twist drawn after it (the owner's of 2026-11-22: "all
//!   columns should draw from a general pool", "first choose ffa, then its
//!   version"); Free for All and Blackout are each on one card at the most
//!   ([`ONE_CARD_AT_MOST`]).
//! - There are no teams in the room: the sides are drawn when the match
//!   starts (squads together, the sides as even as they can be).
//! - A squad (two at most) comes together, by its commander alone: a join
//!   takes the mate along when it may come ([`Rooms::join_with`]), listed
//!   right after its commander (in a private room on its team); in a queue
//!   the two are one entry, the commander's place ([`Waiting::Pair`]), let
//!   in together at two places on one side, or the commander alone when
//!   its mate may not come then ([`Rooms::take_from_queue`]; the owner's of
//!   2026-10-31, `docs/notes/squads.md`).
//! - After the match everyone is back in the room, and the next vote and
//!   wait begin, however each came in (Play or a join; the owner's of
//!   2026-10-31, [`Rooms::match_over`]).
//! - The lobby routes Play to the busiest eligible room, queues for full
//!   rooms, and opens another room when three ready players wait for public
//!   rooms, by Play or a room's Queue alike. [`QueueChoice`] keeps Play's
//!   waiters distinct: only they are routed again.
//! - A private room (a PIN, or bots; the owner's of 2026-10-26) has no team size
//!   and no players to start: it takes the most a match has (10 v 10), and
//!   nothing counts down in it. Its owner starts its match when it wants,
//!   with whoever is in, 1 v 0 too ([`Rooms::start`]): on the vote's
//!   winner then (its cards are there, and voted for, as in any room).
//!   After the match it waits for its owner again. Its owner arranges its
//!   two teams, any split up to 10 a side ([`Rooms::move_member`]), and
//!   its match plays them as they are ([`Room::arranged`]). It has no max
//!   level either (the owner's of 2026-10-26: "private room shouldn't have
//!   max level too"): whoever has its PIN comes in with any equipment, and
//!   nothing takes a member out of it for its equipment ([`Door::Private`]).
//! - A private room may be made with bots (the owner's of 2026-11-05): its
//!   pool holds only maps the server's bots play, the room shows no bots,
//!   and its match fills each team with them up to the size its maker chose
//!   (one of Play vs Bots' sizes), its members on a team in
//!   bots' places ([`Room::bot_fill`]). It has a PIN or none (the owner's
//!   of 2026-12-07: "allow with bots rooms without pins"): without one,
//!   anyone joins it from the list; it is still its owner's to start.
//! - A member who comes while a match with bots is played goes into it, in
//!   every room: its teams have the room's size from the start, and a bot
//!   leaves for each newcomer past it ([`TeamFill`]), until the match has
//!   given its [`crate::MAX_PLAYERS_PER_MATCH`] places
//!   ([`Room::places_to_play`]): 8 newcomers in 6 v 6, 4 in 8 v 8, none in
//!   10 v 10.
//!
//! - A public bot vote ([`Host::Level`]) fills each side to the room's
//!   size at the vote's end ([`level_size`]; five, growing to eight, until
//!   2026-12-23). A card's
//!   row is its own ([`Row`], dealt with it): BOTS from the maps whose
//!   bots' files are ready, PvP from the whole pool, a day map on either
//!   (the owner's of 2026-12-13: "Let the day maps be both"). A player or
//!   a squad alone counts down only on a bot card, and then
//!   [`LONE_COUNTDOWN`] ([`Countdown`]).
//! - A match with bots where every player is alone is filled to Free for All's own size (`pvb/ffa_default_size`,
//!   players in all), in a public room and in one made with bots alike, whatever the room's size a side; members past
//!   it play too.
//! - The standing FFA room ([`Host::Lobby`]; the owner's of
//!   2026-12-01: "one always open room on lvl 15 which is just ffa
//!   everywhere", "named FFA-only", "join only"): there with nobody in it,
//!   entered by Join or its Queue alone ([`Room::is_public`]). Its vote is
//!   every free-for-all version once, in the wiki's order (the owner's of
//!   2026-12-08: "so all FFA modes are always there"; [`twist::deal_each`]).
//!
//! This module keeps the rooms and their rules. The lobby asks it, does
//! what it says (sends players to a match, tells the clients) and tells it
//! what came of that; nothing here sends or locks anything else.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use survarium::v026g::drops::Rng;
use survarium::v026g::lobby::rooms::{Entry, Players, RoomKind, rules};
use survarium::v026g::maps::{self, MapId};
use survarium::v026g::twist::{self, Played, Version};

use super::level_stats;
use super::match_kind::{BotsFrom, MissionLevel};
use super::pvb;
use crate::Strength;
use crate::matchmaking_policy::{BotFill, OwnFill, TeamFill};

/// How long a pool sent in pieces before a create waits for that create.
pub const DRAFT_LIFE: Duration = Duration::from_secs(120);
/// How long a PIN given before a JOIN waits for that JOIN.
pub const PIN_LIFE: Duration = Duration::from_secs(60);
/// A private room's team size: the most a match has, 10 v 10 (the owner's
/// of 2026-10-26: no size to choose).
pub const PRIVATE_SIZE: u8 = (crate::MAX_PLAYERS_PER_MATCH / 2) as u8;
/// Public matchmaking fills the ballot. Owner-started rooms use a single row.
pub const PUBLIC_CARDS: usize = 8;
const PRIVATE_CARDS: usize = 4;
const _: () = assert!(
    PUBLIC_CARDS <= survarium::v026g::lobby::rooms::CARDS_MOST
        && twist::SHARES.len() <= survarium::v026g::lobby::rooms::CARDS_MOST
);
/// The modes a vote shows on one of its cards at the most, while the room's
/// pool has maps of other modes to show in their place (the owner's of
/// 2026-11-12: "Make it so blackout cannot be on two cards at the same
/// time"; of 2026-11-22: "there can only be one ffa (or none)", a
/// free-for-all of any twist). No mode is on two cards while the pool has
/// another (the owner's of 2026-11-15, [`Left::take`]); when a mode must
/// come again, these come last. The one place that names them.
pub const ONE_CARD_AT_MOST: [maps::GameMode; 3] = [
    maps::GameMode::Blackout,
    maps::GameMode::FactionWars,
    maps::GameMode::FreeForAll,
];
/// The pool entries one piece of a draft carries (the wire's).
pub const DRAFT_CHUNK: usize = survarium::v026g::lobby::rooms::BITS_PER_CHUNK as usize;
/// The pieces a draft has at most (the wire's).
const DRAFT_CHUNKS: usize = survarium::v026g::lobby::rooms::CHUNKS as usize;
/// The keys new rooms are given first: four digits, easy to say.
const SHORT_KEYS: std::ops::RangeInclusive<u32> = 1000..=9999;
/// The largest key.
const KEY_MAX: u32 = 99_999;
/// The lines a room's chat keeps, at most, said in the room and in its
/// matches together (the owner's of 2026-12-05: "100 msgs in room (room +
/// matches)"): what a member's "Room Chat" tab is given when it comes, and
/// again after its match (`social.md` §9.8).
pub const CHAT_KEPT: usize = 100;

/// What a room is made with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    pub size: u8,
    pub wait: u8,
    /// Who it lets in: an open room's max level, a private room's PIN.
    pub door: Door,
    /// The minimum ready players. A mixed room can start with one
    /// when a bot map leads. Human matches require opposition.
    /// The owner starts a private room ([`Room::needs`]).
    pub min_players: u8,
}

/// Who a room lets in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    /// An open room: anyone whose equipment level is within `max_level`
    /// (0: any).
    Open { max_level: u8 },
    /// A private room, its owner's to start and arrange: anyone with any
    /// equipment (the owner's of 2026-10-26: no max level) who gives its
    /// PIN, if it has one, and its matches filled with the server's bots
    /// or not ([`Room::bot_fill`]). Two facts apart (the owner's of
    /// 2026-12-07: "allow with bots rooms without pins"); a room of players
    /// alone has a PIN (none is refused at its create, as a public one).
    Private { pin: Option<u16>, players: PrivatePlayers },
}

/// Who plays a private room's matches, as its maker chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrivatePlayers {
    /// Its members alone. Its free-for-all is played plain.
    Humans,
    /// Its members and the server's bots. Every free-for-all of it is played in `version`; `None`: each card in one
    /// dealt to it.
    WithBots { version: Option<twist::Pick> },
    /// Its members, on one team of the room's size, in the mission of its pool's one map, at the difficulty its
    /// owner chose ([`Rooms::set_level`]). It takes no newcomer into a match being played.
    Mission { level: MissionLevel },
}

/// What the free-for-all cards of a room play: the one rule of which rooms deal their versions (decided 2026-12-21).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Versions {
    /// The plain free-for-all: a private room of players alone.
    Plain,
    /// A version each, dealt ([`twist::deal`]): an open room, and a private one with bots.
    Dealt,
    /// This one all of them: a private room with bots whose maker chose it (since 2026-12-23).
    Chosen(twist::Pick),
}

impl Door {
    /// Whether a player of equipment level `gear` comes in.
    pub fn lets_in(self, gear: u8) -> bool {
        match self {
            Door::Open { max_level } => max_level == 0 || gear <= max_level,
            Door::Private { .. } => true,
        }
    }

    /// The highest equipment level let in as the movie and a join's offer
    /// are told it: an open room's (0: any); 0 for a private room, which
    /// has none.
    pub fn max_level(self) -> u8 {
        match self {
            Door::Open { max_level } => max_level,
            Door::Private { .. } => 0,
        }
    }

    /// Whether the PIN given last (`given`) opens it: an open room's always.
    fn opens(self, given: Option<u16>) -> bool {
        self.pin().is_none_or(|pin| given == Some(pin))
    }

    /// What the movie is told the room is.
    pub fn kind(self) -> RoomKind {
        match self {
            Door::Open { .. } => RoomKind::OPEN,
            Door::Private { pin, .. } => RoomKind {
                entry: pin.map_or(Entry::Open, |_| Entry::Pin),
                players: self.players(),
            },
        }
    }

    /// Its PIN: a private room's, if it has one; none for an open room.
    pub fn pin(self) -> Option<u16> {
        match self {
            Door::Open { .. } => None,
            Door::Private { pin, .. } => pin,
        }
    }

    /// Who plays its matches.
    pub fn players(self) -> Players {
        match self {
            Door::Open { .. } | Door::Private { players: PrivatePlayers::Humans, .. } => Players::Humans,
            Door::Private { players: PrivatePlayers::WithBots { .. }, .. } => Players::WithBots,
            Door::Private { players: PrivatePlayers::Mission { level }, .. } => Players::Mission { level: level.0 },
        }
    }

    /// Where its matches' bots are from, on the room's own row ([`Row::bots_from`]); `None`: players alone.
    pub fn bots_from(self) -> Option<BotsFrom> {
        let RoomKind { entry, players } = self.kind();
        match players {
            // A mission's people are no bots of a card: its match is made with them ([`Room::bot_fill`] is none).
            Players::Humans | Players::Mission { .. } => None,
            Players::WithBots => Some(BotsFrom::Room(entry)),
        }
    }

    /// What its free-for-all cards play.
    pub fn versions(self) -> Versions {
        match self {
            Door::Open { .. } | Door::Private { players: PrivatePlayers::WithBots { version: None }, .. } => Versions::Dealt,
            Door::Private { players: PrivatePlayers::WithBots { version: Some(version) }, .. } => Versions::Chosen(version),
            Door::Private { players: PrivatePlayers::Humans | PrivatePlayers::Mission { .. }, .. } => Versions::Plain,
        }
    }
}

/// Whose a room is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    /// A player's, made by hand, by Play or for a queue: named after that
    /// player, whoever owns it now, and gone once nobody is in it (an open
    /// one: nor waits for it).
    Player(u32),
    /// The lobby's own ([`Rooms::stand`]): there with nobody in it, and
    /// never Play's ([`Room::is_public`]).
    Lobby,
    /// The permanent public room for its equipment cap.
    Level,
    /// Play made this mixed room for a queue. It goes away when empty.
    Overflow(u32),
}

impl Host {
    pub fn mixed(self) -> bool {
        matches!(self, Self::Level | Self::Overflow(_))
    }
}

/// The row of its ballot a card is dealt on: what its match is played as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// The room's own: humans alone in an open room (a mixed room's PvP
    /// row), a private room's as its door says ([`Row::bots_from`]).
    Room,
    /// A mixed room's BOTS row: a public bot round.
    Bots,
}

impl Row {
    /// Where the bots of a match on it are from, in a room behind `door`; `None`: players alone.
    pub fn bots_from(self, door: Door) -> Option<BotsFrom> {
        match self {
            Row::Bots => Some(BotsFrom::Standing),
            Row::Room => door.bots_from(),
        }
    }
}

/// A card of a vote: its row and what its match plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    pub row: Row,
    pub played: Played,
}

impl Card {
    /// Whether its match is a public bot round.
    pub fn bots(self) -> bool {
        self.row == Row::Bots
    }

    /// Left to right on each voting row. FFA-only keeps its own version order.
    fn mode_order(self) -> u8 {
        use maps::GameMode;
        match self.played.mode() {
            GameMode::Batteries => 0,
            GameMode::TeamDeathmatch => 1,
            GameMode::Blackout => 2,
            GameMode::FactionWars => 3,
            other => 4 + other.lobby_number(),
        }
    }
}

/// The players of a side of a mixed room ([`Host::mixed`]), its bot matches filled to it: the size a room with bots
/// starts with in the create window (`pvb/default_size`).
pub fn level_size() -> u8 {
    rules().pvb.default_size
}

/// The countdown of a player or a squad alone in an open room while a bot card leads: nobody
/// to wait for (the owner's of 2026-12-14: "if you are alone in a room and vote for a bot map
/// countdown should be 5 seconds, not 60").
pub const LONE_COUNTDOWN: Duration = Duration::from_secs(5);

/// Whom a room's countdown is for ([`Rooms::tick`]): its length is set when it starts and when
/// this changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Countdown {
    /// More than one party: `RoomRules::vote` and the room's own wait.
    Room,
    /// A player or a squad alone, a bot card leading: [`LONE_COUNTDOWN`] (after a start that
    /// failed, the room's own, [`Rooms::not_started`]).
    Lone,
}

/// Where a room is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Fewer than its `min_players` who can play: nothing runs.
    Waiting,
    /// The vote on the cards runs until `until`, when the match starts on
    /// its winner: `RoomRules::vote` and the room's own wait together (the owner's
    /// of 2026-10-19: the vote goes on until the match starts, its time
    /// added to the wait), or a lone party's [`LONE_COUNTDOWN`].
    Vote { until: Instant, countdown: Countdown },
    /// Its match (the queue's id) is being played since `since`. `roster`:
    /// the roster places its players have taken, never given twice
    /// ([`crate::MAX_PLAYERS_PER_MATCH`] at most): one more with each late
    /// joiner, none back when one leaves.
    InMatch {
        match_id: u32,
        since: Instant,
        roster: usize,
    },
}

/// Why a request about rooms was not done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Unknown,
    WrongPin,
    Full,
    TooMany,
    Bad,
    Kicked,
    /// The player's equipment level is over the room's max level.
    GearTooHigh,
}

/// A room.
#[derive(Clone, Debug)]
pub struct Room {
    pub key: u32,
    pub host: Host,
    pub spec: Spec,
    /// The `maps_dict` ids the vote's cards are drawn from: a mixed room's
    /// PvP row's.
    pub pool: Vec<MapId>,
    /// The ids a mixed room's BOTS row is drawn from: those of its pool
    /// whose bots' files were ready when it was made. None in any other
    /// room, which has no such row.
    pub bot_pool: Vec<MapId>,
    /// Its members' accounts, in the order they came (a squad mate right
    /// after its mate): the first is its owner.
    pub members: Vec<u32>,
    pub stage: Stage,
    /// The cards of the vote now; empty while it waits. A free-for-all
    /// card plays its twist or none, drawn with the card ([`Rooms::deal`]),
    /// where the room's cards are dealt any ([`Door::versions`]).
    pub cards: Vec<Card>,
    /// Each voter's card.
    pub votes: HashMap<u32, u8>,
    /// What its last match played; none yet.
    pub last: Option<Card>,
    /// Its match just ended: the next vote is `RoomRules::after_match` longer.
    pub after_match: bool,
    /// The members in its match now.
    pub in_match: HashSet<u32>,
    /// Changes whenever a member comes or goes.
    pub serial: u32,
    /// Who its owner took out: they may not come back.
    pub kicked: HashSet<u32>,
    /// Its chat's last lines, the oldest first, [`CHAT_KEPT`] at most
    /// ([`Rooms::say`]): gone with the room.
    pub chat: VecDeque<ChatLine>,
    /// A private room's teams as its owner arranged them: each member's
    /// side, 0 or 1 (the owner's of 2026-10-26: "the owner should be able
    /// to arrange both teams (even 1 vs 10)"). A member comes on the side
    /// with fewer; its owner moves it ([`Rooms::move_member`]); its match
    /// plays them as they are. Empty in an open room (its sides are drawn
    /// at the start, [`sides`]).
    pub sides: HashMap<u32, u8>,
    /// The members who came while its match is played: a private room's
    /// newcomers, whose late join goes to the side with fewer (their team in
    /// the arrangement is not the owner's choice yet). Cleared with the match.
    pub came_in_match: HashSet<u32>,
}

/// Where a line of a room's chat was said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    /// In the room's own chat (its "Room Chat" tab).
    InRoom,
    /// In the all-chat of its match, the one of this id.
    InMatch(u32),
}

/// A line of a room's chat: a member's, said in the room or in its match's
/// all-chat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatLine {
    pub said: Said,
    /// When it was said.
    pub at: Instant,
    pub from: u32,
    pub name: String,
    pub tag: String,
    pub body: String,
}

impl Room {
    /// A room with nobody in it yet, its vote's `cards` there.
    fn new(key: u32, host: Host, spec: Spec, pool: Vec<MapId>, bot_pool: Vec<MapId>, cards: Vec<Card>, serial: u32) -> Self {
        Self {
            key,
            host,
            spec,
            pool,
            bot_pool,
            members: Vec::new(),
            stage: Stage::Waiting,
            cards,
            votes: HashMap::new(),
            last: None,
            after_match: false,
            in_match: HashSet::new(),
            serial,
            kicked: HashSet::new(),
            chat: VecDeque::new(),
            sides: HashMap::new(),
            came_in_match: HashSet::new(),
        }
    }

    /// Its owner: its maker, or the member who came first after it left;
    /// nobody while nobody is in it.
    pub fn owner(&self) -> Option<u32> {
        self.members.first().copied()
    }

    /// Each side's players times two; a mission's room has one side.
    pub fn capacity(&self) -> usize {
        let sides = if self.is_mission() { 1 } else { 2 };
        sides * usize::from(self.spec.size)
    }

    /// Whether it is a mission's room.
    pub fn is_mission(&self) -> bool {
        matches!(self.spec.door, Door::Private { players: PrivatePlayers::Mission { .. }, .. })
    }

    /// Minimum participants. A lone player or squad of an open room counts
    /// for no countdown unless all leading cards are bot maps ([`Rooms::tick`]).
    pub fn needs(&self) -> usize {
        if self.is_open() {
            usize::from(self.spec.min_players)
        } else {
            1
        }
    }

    /// The members of a private room's side `side` in its arrangement.
    pub fn side_count(&self, side: u8) -> usize {
        self.sides.values().filter(|&&each| each == side).count()
    }

    /// A private room's arrangement: the members of each side, in the
    /// room's order (what its owner's Start plays).
    pub fn arranged(&self) -> [Vec<u32>; 2] {
        let on = |side: u8| {
            self.members
                .iter()
                .copied()
                .filter(|member| self.sides.get(member).copied().unwrap_or(0) == side)
                .collect()
        };
        [on(0), on(1)]
    }

    /// The places not taken: its seats, and in an open room no more than
    /// are left of its match's list of [`crate::MAX_PLAYERS_PER_MATCH`]
    /// (the owner's of 2026-12-14: "they hold a seat in a game list", "so
    /// when they leave their game place is still left taken"). Its match
    /// played: [`Self::match_places`], so who is let in
    /// has a place in it (the owner's of 2026-11-22: a room whose match takes
    /// nobody is not entered; its newcomers queue, and a room is opened for
    /// them). Before it: its members and the bots it would start with
    /// ([`Self::bots_to_start`]). A private room: its seats alone, as nobody
    /// opens another for its players; whether one who comes now plays the
    /// match or waits for the next: [`Self::places_to_play`].
    pub fn free_places(&self) -> usize {
        let seats = self.free_seats();
        if !self.is_open() {
            return seats;
        }
        seats.min(self.match_places().unwrap_or_else(|| {
            crate::MAX_PLAYERS_PER_MATCH.saturating_sub(self.members.len() + self.bots_to_start())
        }))
    }

    /// The players who would play if they came now, in any room: in its
    /// match being played, as many as that has places left
    /// ([`Self::match_places`]); before it, in the next, which starts with
    /// every member (in a bot's place, with bots). None while its match is
    /// played: whoever comes waits for the next.
    pub fn places_to_play(&self) -> usize {
        let seats = self.free_seats();
        self.match_places().map_or(seats, |places| seats.min(places))
    }

    /// The seats its members leave.
    fn free_seats(&self) -> usize {
        self.capacity().saturating_sub(self.members.len())
    }

    /// What is left of its match's list while it is played, less every place
    /// the match gave (its bots, who left, who took a bot's place) and one
    /// for each member not in it, who holds it. `None`: no match is played.
    fn match_places(&self) -> Option<usize> {
        let Stage::InMatch { roster, .. } = self.stage else {
            return None;
        };
        // Nobody comes into a mission under way.
        if self.is_mission() {
            return Some(0);
        }
        let held = self.members.iter().filter(|member| !self.in_match.contains(member)).count();
        Some(crate::MAX_PLAYERS_PER_MATCH.saturating_sub(roster + held))
    }

    /// The server's bots its match would start with now: in a mixed room
    /// whose vote leads to a bot card, those beside its members (one who
    /// comes takes a bot's place, none of them in a
    /// game yet), of several cards ahead alike the most; none in any other
    /// room, and none once its match is played (its bots are the match's
    /// then).
    pub fn bots_to_start(&self) -> usize {
        match self.stage {
            Stage::Waiting | Stage::Vote { .. } if self.bot_vote_leads() => {
                self.leaders().into_iter().map(|card| self.bots_beside(card)).max().unwrap_or(0)
            }
            _ => 0,
        }
    }

    /// The server's bots a match of `card` would start with beside all its members.
    pub fn bots_beside(&self, card: Card) -> usize {
        self.bot_fill(card).map_or(0, |fill| fill.start_places().saturating_sub(self.members.len()))
    }

    /// How the server's bots fill the match of `card` in this room, and make room in it for who comes while it is
    /// played: the lobby sends newcomers by it, and the match server, given it, takes the bots out. `None`: players
    /// alone, or a match where every player is alone with game data that has no Free for All size to fill it to
    /// (`pvb/ffa_sizes`).
    pub fn bot_fill(&self, card: Card) -> Option<BotFill> {
        card.row.bots_from(self.spec.door)?;
        match card.played.mode().sides() {
            maps::Sides::Teams => Some(BotFill::Teams(TeamFill { a_side: self.spec.size.into() })),
            maps::Sides::Own => rules().pvb.ffa.as_ref().map(|sizes| {
                BotFill::Own(OwnFill { start_in_all: usize::from(sizes.default()), cap_in_all: self.capacity() })
            }),
        }
    }

    /// Whether `comers` (one, or a squad of two) find places on one side:
    /// beside their mate `beside` when it is in, on its team. An open room
    /// has no teams before its match (its sides are drawn at the start, a
    /// squad on one, [`sides`]): its free places are enough. A private
    /// room's teams are its owner's arrangement: the comers need that many
    /// places on one team, the mate's when it is in (the owner's of
    /// 2026-10-31: a pair is never put on two teams).
    pub fn has_places(&self, comers: usize, beside: Option<u32>) -> bool {
        if self.free_places() < comers {
            return false;
        }
        if self.is_open() {
            return true;
        }
        let free = |side: u8| usize::from(self.spec.size).saturating_sub(self.side_count(side));
        match beside.and_then(|mate| self.sides.get(&mate).copied()) {
            Some(side) => free(side) >= comers,
            None => free(0).max(free(1)) >= comers,
        }
    }

    /// A member comes: last in the list, or right after its squad mate
    /// `beside` when that one is in; in a private room on its mate's side
    /// while that has a place, else on the side with fewer (side 0 of two
    /// alike).
    fn add_member(&mut self, account_id: u32, beside: Option<u32>) {
        let at = beside
            .and_then(|mate| self.members.iter().position(|member| *member == mate))
            .map_or(self.members.len(), |at| at + 1);
        self.members.insert(at, account_id);
        if !self.is_open() {
            let fewer = u8::from(!self.is_mission() && self.side_count(1) < self.side_count(0));
            let side = beside
                .and_then(|mate| self.sides.get(&mate).copied())
                .filter(|&side| self.side_count(side) < usize::from(self.spec.size))
                .unwrap_or(fewer);
            self.sides.insert(account_id, side);
        }
        if matches!(self.stage, Stage::InMatch { .. }) {
            self.came_in_match.insert(account_id);
        }
    }

    /// The team a private room's member goes into its match on when it
    /// goes in late (it missed the start: its game away or started anew, a
    /// late join that failed): the one its owner put it on (the owner's of
    /// 2026-10-26: "Start plays exactly that"). None in an open room, and
    /// for one who came while the match is played (it goes to the side with
    /// fewer, as in any room).
    pub fn arranged_side(&self, account_id: u32) -> Option<u8> {
        if self.is_open() || self.came_in_match.contains(&account_id) {
            return None;
        }
        self.sides.get(&account_id).copied()
    }

    pub fn is_full(&self) -> bool {
        self.free_places() == 0
    }

    pub fn is_open(&self) -> bool {
        matches!(self.spec.door, Door::Open { .. })
    }

    /// Play fills public rooms. FFA-only is entered through Join or Queue.
    pub fn is_public(&self) -> bool {
        self.is_open() && self.host != Host::Lobby
    }

    /// Whether it is there with nobody in it and nobody waiting for it:
    /// the lobby's own.
    pub fn stays(&self) -> bool {
        matches!(self.host, Host::Lobby | Host::Level)
    }

    /// A private room made with bots, with a PIN or without.
    pub fn with_bots(&self) -> bool {
        self.spec.door.players() == Players::WithBots
    }

    /// Without opposition every possible winner must be a bot map.
    pub fn bot_vote_leads(&self) -> bool {
        let leaders = self.leaders();
        self.host.mixed() && !leaders.is_empty() && leaders.iter().all(|card| card.bots())
    }

    /// How long its countdown runs from its start: a lone party's [`LONE_COUNTDOWN`]; the
    /// room's own the vote and its wait, and right after a match `RoomRules::after_match` more.
    fn countdown_length(&self, countdown: Countdown) -> Duration {
        match countdown {
            Countdown::Lone => LONE_COUNTDOWN,
            Countdown::Room => {
                let extra = if self.after_match { rules().after_match } else { Duration::ZERO };
                rules().vote + extra + Duration::from_secs(self.spec.wait.into())
            }
        }
    }

    /// The card its match being played is of.
    fn playing(&self) -> Option<Card> {
        match self.stage {
            Stage::InMatch { .. } => self.last,
            Stage::Waiting | Stage::Vote { .. } => None,
        }
    }

    pub fn playing_bots(&self) -> bool {
        self.playing().is_some_and(Card::bots)
    }

    /// [`Self::bot_fill`] of a `card` where every player is alone; `None` for any other.
    pub fn own_fill(&self, card: Card) -> Option<OwnFill> {
        match self.bot_fill(card)? {
            BotFill::Own(fill) => Some(fill),
            BotFill::Teams(_) => None,
        }
    }

    /// [`Self::bot_fill`] of its match being played.
    pub fn bot_fill_played(&self) -> Option<BotFill> {
        self.bot_fill(self.playing()?)
    }

    /// Whether a player of equipment level `gear` is let in, and may play
    /// its matches (a private room: any).
    pub fn lets_in(&self, gear: u8) -> bool {
        self.spec.door.lets_in(gear)
    }

    /// Its max level as the movie is told it ([`Door::max_level`]).
    pub fn max_level(&self) -> u8 {
        self.spec.door.max_level()
    }

    /// The votes each card has.
    pub fn tally(&self) -> Vec<u8> {
        let mut tally = vec![0_u8; self.cards.len()];
        for card in self.votes.values() {
            if let Some(count) = tally.get_mut(usize::from(*card)) {
                *count = count.saturating_add(1);
            }
        }
        tally
    }

    /// The cards ahead in the vote: one, or several alike. None with no
    /// votes.
    fn leaders(&self) -> Vec<Card> {
        let tally = self.tally();
        let most = tally.iter().copied().max().unwrap_or(0);
        self.cards.iter().zip(tally).filter(|&(_, votes)| votes > 0 && votes == most).map(|(&card, _)| card).collect()
    }

    /// The card that leads the vote alone. `None` on a tie or with no votes
    /// (the start then draws one at random, [`Room::winner`]).
    pub fn leading(&self) -> Option<Card> {
        match self.leaders()[..] {
            [card] => Some(card),
            _ => None,
        }
    }

    /// What its match plays, as the room is shown: the match being played,
    /// or before one the card that leads alone (no map is shown that may not
    /// be played). A mission room has a single fixed card and takes no votes.
    pub fn shown(&self) -> Option<Card> {
        match self.stage {
            Stage::InMatch { .. } => self.last,
            Stage::Waiting | Stage::Vote { .. } if self.is_mission() => self.cards.first().copied(),
            Stage::Waiting | Stage::Vote { .. } => self.leading(),
        }
    }

    /// What the vote chose: the card with the most votes; of several
    /// alike (or none voted for) one at random. `None` with no cards.
    pub fn winner(&self, below: &mut impl FnMut(usize) -> usize) -> Option<Card> {
        let tally = self.tally();
        let most = *tally.iter().max()?;
        let tied: Vec<usize> = (0..tally.len()).filter(|&i| tally[i] == most).collect();
        let pick = tied[below(tied.len()).min(tied.len() - 1)];
        self.cards.get(pick).copied()
    }
}

/// What the lobby must do now ([`Rooms::tick`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Due {
    /// The room's vote and wait are over: its match is to play `card`,
    /// the vote's winner then.
    Start { key: u32, card: Card },
}

/// Why an owner's Start did nothing ([`Rooms::start`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartRefused {
    /// The asker is in no room (or its room has no cards).
    NoRoom,
    /// Only its owner starts a room's match.
    NotOwner,
    /// An open room starts by its countdown, not by a Start.
    Open,
    /// Its match is being played.
    Playing,
}

/// Why an owner's move of a member did nothing ([`Rooms::move_member`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveRefused {
    NoRoom,
    NotOwner,
    /// An open room's sides are drawn at its start.
    Open,
    /// Its match is being played.
    Playing,
    /// No member at that place.
    NoMember,
    /// The other side has its room's size (`Spec::size`).
    Full,
    /// A mission's room has one team.
    Mission,
}

/// A pool being sent in pieces before its create.
#[derive(Clone, Debug)]
struct Draft {
    chunks: [u32; DRAFT_CHUNKS],
    /// Bit `n`: piece `n` was sent.
    seen: u32,
    at: Instant,
}

/// Whether a queued player chose this room or asked Play to find a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueChoice {
    Chosen,
    Play,
}

/// Who has a place in a queue: one player, or a squad's commander with its
/// mate (the owner's of 2026-10-31: only the commander queues for the
/// squad). A pair has the one place, the commander's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waiting {
    One(u32),
    Pair { commander: u32, mate: u32 },
}

impl Waiting {
    /// The one who queued: a player alone, or the commander.
    pub fn lead(self) -> u32 {
        match self {
            Self::One(account_id)
            | Self::Pair {
                commander: account_id,
                ..
            } => account_id,
        }
    }

    /// Its accounts, the lead first.
    pub fn accounts(self) -> Vec<u32> {
        match self {
            Self::One(account_id) => vec![account_id],
            Self::Pair { commander, mate } => vec![commander, mate],
        }
    }

    fn has(self, account_id: u32) -> bool {
        self.accounts().contains(&account_id)
    }
}

/// When and how a queue entry came.
#[derive(Clone, Copy, Debug)]
struct Queued {
    key: u32,
    choice: QueueChoice,
    since: Instant,
}

/// The rooms of the lobby.
#[derive(Debug, Default)]
pub struct Rooms {
    rooms: BTreeMap<u32, Room>,
    of_account: HashMap<u32, u32>,
    /// A full room's queue, by its key: who waits for a place, the first
    /// first (the owner's of 2026-10-17: "Queue").
    queues: HashMap<u32, VecDeque<Waiting>>,
    /// The room each account of an entry waits for: one at a time, from
    /// the lobby only (a pair's two the same).
    queued: HashMap<u32, Queued>,
    drafts: HashMap<u32, Draft>,
    pins: HashMap<u32, (u16, Instant)>,
    serial: u32,
}

impl Rooms {
    pub fn len(&self) -> usize {
        self.rooms.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rooms.is_empty()
    }

    pub fn get(&self, key: u32) -> Option<&Room> {
        self.rooms.get(&key)
    }

    pub fn all(&self) -> impl Iterator<Item = &Room> {
        self.rooms.values()
    }

    /// The account's room.
    pub fn of(&self, account_id: u32) -> Option<&Room> {
        self.rooms.get(self.of_account.get(&account_id)?)
    }

    pub fn key_of(&self, account_id: u32) -> Option<u32> {
        self.of_account.get(&account_id).copied()
    }

    /// A line in room `key`'s chat, kept with its last [`CHAT_KEPT`] (the
    /// oldest goes); none for a room that is gone or has nobody in it.
    pub fn say(&mut self, key: u32, line: ChatLine) {
        if let Some(room) = self.rooms.get_mut(&key)
            && !room.members.is_empty()
        {
            room.chat.push_back(line);
            if room.chat.len() > CHAT_KEPT {
                room.chat.pop_front();
            }
        }
    }

    fn next_serial(&mut self) -> u32 {
        self.serial = self.serial.wrapping_add(1);
        self.serial
    }

    /// A piece of the pool of the account's next room: entries `chunk ×
    /// DRAFT_CHUNK` to the next piece's, each in by its bit. The entries in so far.
    pub fn draft(&mut self, account_id: u32, chunk: u8, bits: u32, now: Instant) -> u32 {
        let draft = self
            .drafts
            .entry(account_id)
            .and_modify(|draft| {
                if now.saturating_duration_since(draft.at) > DRAFT_LIFE {
                    draft.chunks = [0; DRAFT_CHUNKS];
                    draft.seen = 0;
                }
            })
            .or_insert(Draft {
                chunks: [0; DRAFT_CHUNKS],
                seen: 0,
                at: now,
            });
        if let Some(slot) = draft.chunks.get_mut(usize::from(chunk)) {
            *slot = bits & ((1 << DRAFT_CHUNK) - 1);
            draft.seen |= 1 << chunk;
        }
        draft.at = now;
        draft.chunks.iter().map(|chunk| chunk.count_ones()).sum()
    }

    /// The pool the account's draft names among `entries` (the maps a pool
    /// may hold, in their order), taken up; `None` when it sent none lately.
    fn take_draft(&mut self, account_id: u32, entries: &[MapId], now: Instant) -> Option<Vec<MapId>> {
        let draft = self.drafts.remove(&account_id)?;
        if now.saturating_duration_since(draft.at) > DRAFT_LIFE || draft.seen == 0 {
            return None;
        }
        Some(
            entries
                .iter()
                .enumerate()
                .filter(|(index, _)| {
                    draft
                        .chunks
                        .get(index / DRAFT_CHUNK)
                        .is_some_and(|chunk| chunk >> (index % DRAFT_CHUNK) & 1 == 1)
                })
                .map(|(_, &map_id)| map_id)
                .collect(),
        )
    }

    /// The PIN the account's next JOIN gives.
    pub fn give_pin(&mut self, account_id: u32, pin: u16, now: Instant) {
        self.pins.insert(account_id, (pin, now));
    }

    /// The PIN the account gave last, within [`PIN_LIFE`], taken up.
    pub fn take_pin(&mut self, account_id: u32, now: Instant) -> Option<u16> {
        let (pin, at) = self.pins.remove(&account_id)?;
        (now.saturating_duration_since(at) <= PIN_LIFE).then_some(pin)
    }

    /// A key no room has: four digits first, at random.
    fn new_key(&self, below: &mut impl FnMut(usize) -> usize) -> Option<u32> {
        let short = SHORT_KEYS.end() - SHORT_KEYS.start() + 1;
        for _ in 0..64 {
            let key = SHORT_KEYS.start() + below(short as usize) as u32;
            if !self.rooms.contains_key(&key) {
                return Some(key);
            }
        }
        (1..=KEY_MAX).find(|key| !self.rooms.contains_key(key))
    }

    /// The account makes a room: it leaves the one it is in, and owns the
    /// new one. `entries` are the maps a pool may hold; the room's pool is
    /// the account's draft of them, or the `default` pool with none. The
    /// owner's equipment level `gear` must be within an open room's max
    /// level. A private one (a PIN) is [`PRIVATE_SIZE`] a side, whatever `spec`
    /// says (its pool may hold a map played with a twist only, `MapMode::open_play`, played
    /// plain there: [`Self::deal`]); one with bots its `spec`'s size, one of `pvb/sizes` (refused
    /// otherwise), and it keeps
    /// only the maps of its pool in `bot_maps`: those its bots play ([`pvb::maps`] of its
    /// [`Door::bots_from`]; an open room's, those of its BOTS row should it have one), of the
    /// free-for-all's those with the version its maker chose.
    #[allow(clippy::too_many_arguments)]
    pub fn create(
        &mut self,
        owner: u32,
        gear: u8,
        spec: Spec,
        entries: &[MapId],
        default: &[MapId],
        bot_maps: &[MapId],
        most_rooms: usize,
        now: Instant,
        below: &mut impl FnMut(usize) -> usize,
    ) -> Result<u32, Refused> {
        let pool = self
            .take_draft(owner, entries, now)
            .unwrap_or_else(|| default.to_vec());
        self.create_with_pool(owner, gear, spec, pool, bot_maps, most_rooms, below)
    }

    /// [`Self::create`] with its pool named in the create itself (the lobby movie's create in
    /// one request, since 2026-11-20): `pool` the maps chosen; no draft is read.
    #[allow(clippy::too_many_arguments)]
    pub fn create_with_pool(
        &mut self,
        owner: u32,
        gear: u8,
        mut spec: Spec,
        mut pool: Vec<MapId>,
        bot_maps: &[MapId],
        most_rooms: usize,
        below: &mut impl FnMut(usize) -> usize,
    ) -> Result<u32, Refused> {
        match spec.door {
            Door::Private {
                players: PrivatePlayers::WithBots { version },
                ..
            } => {
                // Its maker's size, one Play vs Bots offers: bots fill each
                // team to it, a team takes no more.
                if !rules().pvb.sizes.contains(&spec.size) {
                    return Err(Refused::Bad);
                }
                let from = spec.door.bots_from();
                let has_version = |id: MapId| {
                    let (Some(version), Some(from), Some(map)) = (version, from, maps::MatchMap::of(id)) else {
                        return true;
                    };
                    map.mode() != maps::GameMode::FreeForAll
                        || pvb::versions(map, spec.door.max_level(), from).any(|each| each == version)
                };
                pool.retain(|&id| bot_maps.contains(&id) && has_version(id));
            }
            Door::Private {
                players: PrivatePlayers::Humans,
                ..
            } => spec.size = PRIVATE_SIZE,
            // Its maker's size: the most that its mission takes.
            Door::Private {
                players: PrivatePlayers::Mission { .. },
                ..
            } => {
                if pool.len() != 1 {
                    return Err(Refused::Bad);
                }
            }
            Door::Open { .. } => {}
        }
        if pool.is_empty() || spec.size == 0 {
            return Err(Refused::Bad);
        }
        if !spec.door.lets_in(gear) {
            return Err(Refused::GearTooHigh);
        }
        // At the most: only a maker whose leaving frees its room's place
        // makes another (not the lobby's own, which stays).
        if self.rooms.len() >= most_rooms
            && self.of(owner).is_none_or(|room| {
                room.members.len() > 1
                    || room.stays()
                    || (room.is_open() && self.queue_len(room.key) > 0)
            })
        {
            return Err(Refused::TooMany);
        }
        self.leave(owner);
        let key = self.new_key(below).ok_or(Refused::TooMany)?;
        let serial = self.next_serial();
        // The vote is always there: its cards from the start.
        let bot_pool: Vec<MapId> = pool.iter().copied().filter(|id| bot_maps.contains(id)).collect();
        let (host, bot_pool) = if matches!(spec.door, Door::Open { .. })
            && self.level_room(spec.door.max_level()).is_some()
            && !bot_pool.is_empty()
        {
            spec.min_players = 1;
            spec.size = level_size();
            (Host::Overflow(owner), bot_pool)
        } else {
            (Host::Player(owner), Vec::new())
        };
        let cards = Self::deal(host, &pool, &bot_pool, spec.door, below);
        let mut room = Room::new(key, host, spec, pool, bot_pool, cards, serial);
        room.add_member(owner, None);
        self.rooms.insert(key, room);
        self.of_account.insert(owner, key);
        self.dequeue(owner);
        Ok(key)
    }

    /// The lobby's own room ([`Host::Lobby`]), if it is there.
    pub fn standing(&self) -> Option<&Room> {
        self.rooms.values().find(|room| room.host == Host::Lobby)
    }

    /// The lobby's own room is there: made now with nobody in it, unless
    /// it is already, behind `spec`'s open door on `pool`. Its key;
    /// refused with no map to play or behind a PIN (nobody would start it).
    pub fn stand(
        &mut self,
        spec: Spec,
        pool: Vec<MapId>,
        below: &mut impl FnMut(usize) -> usize,
    ) -> Result<u32, Refused> {
        self.stand_as(Host::Lobby, spec, pool, Vec::new(), below)
    }

    pub fn level_room(&self, max_level: u8) -> Option<&Room> {
        self.rooms.values()
            .find(|room| room.host == Host::Level && room.max_level() == max_level)
    }

    /// A permanent level room on `pool`, its BOTS row drawn from `bot_pool`
    /// (the maps of `pool` whose bots' files are ready).
    pub fn stand_level(
        &mut self,
        max_level: u8,
        pool: Vec<MapId>,
        bot_pool: Vec<MapId>,
        below: &mut impl FnMut(usize) -> usize,
    ) -> Result<u32, Refused> {
        let spec = Spec {
            size: level_size(),
            wait: rules().default.wait,
            door: Door::Open { max_level },
            min_players: 1,
        };
        self.stand_as(Host::Level, spec, pool, bot_pool, below)
    }

    fn stand_as(
        &mut self,
        host: Host,
        spec: Spec,
        pool: Vec<MapId>,
        bot_pool: Vec<MapId>,
        below: &mut impl FnMut(usize) -> usize,
    ) -> Result<u32, Refused> {
        if let Some(room) = self.rooms.values().find(|room| {
            room.host == host && (host != Host::Level || room.max_level() == spec.door.max_level())
        }) {
            return Ok(room.key);
        }
        if pool.is_empty() || spec.size == 0 || !matches!(spec.door, Door::Open { .. }) {
            return Err(Refused::Bad);
        }
        let key = self.new_key(below).ok_or(Refused::TooMany)?;
        let serial = self.next_serial();
        let cards = Self::deal(host, &pool, &bot_pool, spec.door, below);
        self.rooms
            .insert(key, Room::new(key, host, spec, pool, bot_pool, cards, serial));
        Ok(key)
    }

    /// The account joins room `key`, with the PIN it gave last (within
    /// [`PIN_LIFE`]) and its equipment level `gear`; it leaves the room it
    /// was in. Joining the room it is in already changes nothing.
    pub fn join(
        &mut self,
        account_id: u32,
        gear: u8,
        key: u32,
        now: Instant,
    ) -> Result<(), Refused> {
        self.join_with(account_id, gear, None, key, now)
    }

    /// [`Self::join`] with the account's squad mate and its equipment level
    /// (the owner's of 2026-10-31: a pair starts together). The mate comes
    /// along when the room lets it in (its max level, not turned out); one
    /// it does not let in stays where it is. Places for every one who comes,
    /// or nobody moves ([`Refused::Full`]). The PIN is the account's. Each
    /// comes right after its mate in the list (and on its team in a private
    /// room), leaving the room and the queue it was in. A mate in the room
    /// already takes no place: the account comes beside it.
    pub fn join_with(
        &mut self,
        account_id: u32,
        gear: u8,
        mate: Option<(u32, u8)>,
        key: u32,
        now: Instant,
    ) -> Result<(), Refused> {
        let given = self.pins.remove(&account_id);
        let pin = given
            .filter(|(_, at)| now.saturating_duration_since(*at) <= PIN_LIFE)
            .map(|(pin, _)| pin);
        let room = self.rooms.get(&key).ok_or(Refused::Unknown)?;
        if room.members.contains(&account_id) {
            return Ok(());
        }
        if room.kicked.contains(&account_id) {
            return Err(Refused::Kicked);
        }
        if !room.spec.door.opens(pin) {
            return Err(Refused::WrongPin);
        }
        if !room.lets_in(gear) {
            return Err(Refused::GearTooHigh);
        }
        let beside = mate
            .map(|(mate, _)| mate)
            .filter(|mate| room.members.contains(mate));
        let comes = mate.filter(|&(mate, gear)| {
            mate != account_id
                && !room.members.contains(&mate)
                && room.lets_in(gear)
                && !room.kicked.contains(&mate)
        });
        if !room.has_places(1 + usize::from(comes.is_some()), beside) {
            // Its PIN is still there for the queue that follows.
            if let Some(given) = given {
                self.pins.insert(account_id, given);
            }
            return Err(Refused::Full);
        }
        self.enter(account_id, key, beside);
        if let Some((mate, _)) = comes {
            self.enter(mate, key, Some(account_id));
        }
        Ok(())
    }

    /// A commander in room `key` brings its mate (with its equipment level)
    /// in beside it, on its team in a private room: no PIN asked, the
    /// commander's entry carries the pair (the owner's of 2026-10-31). The
    /// room must let the mate in (its max level, not turned out) and have a
    /// place for it on the commander's side.
    pub fn bring_mate(
        &mut self,
        commander: u32,
        (mate, gear): (u32, u8),
        key: u32,
    ) -> Result<(), Refused> {
        let room = self.rooms.get(&key).ok_or(Refused::Unknown)?;
        if !room.members.contains(&commander) {
            return Err(Refused::Bad);
        }
        if room.members.contains(&mate) {
            return Ok(());
        }
        if room.kicked.contains(&mate) {
            return Err(Refused::Kicked);
        }
        if !room.lets_in(gear) {
            return Err(Refused::GearTooHigh);
        }
        if !room.has_places(1, Some(commander)) {
            return Err(Refused::Full);
        }
        self.enter(mate, key, Some(commander));
        Ok(())
    }

    /// The account leaves its room and queue and comes into room `key`
    /// (which has a place), beside `beside`.
    fn enter(&mut self, account_id: u32, key: u32, beside: Option<u32>) {
        self.leave(account_id);
        let serial = self.next_serial();
        let Some(room) = self.rooms.get_mut(&key) else {
            return;
        };
        room.add_member(account_id, beside);
        room.serial = serial;
        self.of_account.insert(account_id, key);
        // In a room: no queue any more.
        self.dequeue(account_id);
    }

    /// The rooms Play may put the account into: no PIN, `places` free (its
    /// squad's), its max level not under the account's equipment level
    /// `gear`, not one that turned it out.
    pub fn open_rooms(
        &self,
        account_id: u32,
        gear: u8,
        places: usize,
    ) -> impl Iterator<Item = &Room> {
        self.rooms.values().filter(move |room| {
            room.is_open()
                && room.free_places() >= places.max(1)
                && room.lets_in(gear)
                && !room.kicked.contains(&account_id)
        })
    }

    /// The account leaves its room. An empty public room keeps its queue, and
    /// the lobby's own stays; an otherwise empty room is gone. An owner hands
    /// it to the next member. The room it left, if any.
    pub fn leave(&mut self, account_id: u32) -> Option<u32> {
        let key = self.of_account.remove(&account_id)?;
        let serial = self.next_serial();
        let room = self.rooms.get_mut(&key)?;
        room.members.retain(|member| *member != account_id);
        room.votes.remove(&account_id);
        room.in_match.remove(&account_id);
        room.sides.remove(&account_id);
        room.came_in_match.remove(&account_id);
        room.serial = serial;
        let kept = room.stays() || (room.is_open() && self.queues.contains_key(&key));
        if room.members.is_empty() {
            // Its chat was theirs: who comes into it next starts with none.
            room.chat.clear();
        }
        if room.members.is_empty() && !kept {
            self.rooms.remove(&key);
            // Its queue goes with it: nobody waits for a room that is gone.
            for waiting in self.queues.remove(&key).unwrap_or_default() {
                for account_id in waiting.accounts() {
                    self.queued.remove(&account_id);
                }
            }
        }
        Some(key)
    }

    /// The room is gone, all its members out of it (a maintenance): who
    /// they were.
    pub fn disband(&mut self, key: u32) -> Vec<u32> {
        let Some(room) = self.rooms.remove(&key) else {
            return Vec::new();
        };
        for member in &room.members {
            self.of_account.remove(member);
        }
        let mut gone = room.members;
        for waiting in self.queues.remove(&key).unwrap_or_default() {
            for account_id in waiting.accounts() {
                self.queued.remove(&account_id);
                gone.push(account_id);
            }
        }
        gone
    }

    /// The account waits in the full room's queue: it is in no room (the
    /// lobby only), the room lets it in (its PIN given just before, an
    /// open room's max level, not turned out). One queue at a time: a new
    /// one takes it out of the last. Its place, 1 the first.
    pub fn enqueue(
        &mut self,
        account_id: u32,
        gear: u8,
        key: u32,
        now: Instant,
    ) -> Result<usize, Refused> {
        self.enqueue_as(account_id, gear, key, now, QueueChoice::Chosen)
    }

    /// Play waits for space. Unlike an explicitly chosen queue, these
    /// players may move together to another room when demand grows.
    pub fn enqueue_play(
        &mut self,
        account_id: u32,
        gear: u8,
        key: u32,
        now: Instant,
    ) -> Result<usize, Refused> {
        self.enqueue_as(account_id, gear, key, now, QueueChoice::Play)
    }

    /// The account (a squad's commander) and its mate (with its equipment
    /// level) wait in room `key`'s queue as one entry, the account's place
    /// ([`Waiting::Pair`]), on the account's PIN: its place, or why not
    /// (then nothing changed). The mate the room does not let in (its max
    /// level, turned out) or that is in it already stays out of it: the
    /// account waits alone. A mate idle in another room waits with it and
    /// leaves that room at their turn ([`Self::admit_party`]), as a Join
    /// with places takes it. Queuing again for the same room keeps the
    /// place.
    pub fn enqueue_party(
        &mut self,
        account_id: u32,
        gear: u8,
        mate: Option<(u32, u8)>,
        key: u32,
        now: Instant,
        choice: QueueChoice,
    ) -> Result<usize, Refused> {
        let pin = self.take_pin(account_id, now);
        if self.of_account.contains_key(&account_id) {
            return Err(Refused::Bad);
        }
        let room = self.rooms.get(&key).ok_or(Refused::Unknown)?;
        if choice == QueueChoice::Play && !room.is_public() {
            return Err(Refused::Bad);
        }
        if room.kicked.contains(&account_id) {
            return Err(Refused::Kicked);
        }
        if !room.spec.door.opens(pin) {
            return Err(Refused::WrongPin);
        }
        if !room.lets_in(gear) {
            return Err(Refused::GearTooHigh);
        }
        let entry = match mate.filter(|&(mate, mate_gear)| {
            mate != account_id
                && self.of_account.get(&mate) != Some(&key)
                && room.lets_in(mate_gear)
                && !room.kicked.contains(&mate)
        }) {
            Some((mate, _)) => Waiting::Pair {
                commander: account_id,
                mate,
            },
            None => Waiting::One(account_id),
        };
        let mine = self.queued.get(&account_id).copied();
        let since = mine.map_or(now, |queued| queued.since);
        let lead_at = |rooms: &Self| {
            rooms.queues.get(&key).and_then(|queue| {
                queue
                    .iter()
                    .position(|waiting| waiting.lead() == account_id)
            })
        };
        match lead_at(self).filter(|_| mine.is_some_and(|queued| queued.key == key)) {
            // The same room: its place kept, the entry as it is now.
            Some(at) => {
                let before = self.queues[&key][at];
                for gone in before.accounts() {
                    if !entry.has(gone) {
                        self.queued.remove(&gone);
                    }
                }
                for account in entry.accounts() {
                    if !before.has(account) {
                        self.dequeue(account);
                    }
                }
                if let Some(at) = lead_at(self)
                    && let Some(queue) = self.queues.get_mut(&key)
                {
                    queue[at] = entry;
                }
            }
            None => {
                for account in entry.accounts() {
                    self.dequeue(account);
                }
                self.queues.entry(key).or_default().push_back(entry);
            }
        }
        for account in entry.accounts() {
            self.queued.insert(account, Queued { key, choice, since });
        }
        Ok(self.queue_place(account_id).map_or(0, |(_, place)| place))
    }

    fn enqueue_as(
        &mut self,
        account_id: u32,
        gear: u8,
        key: u32,
        now: Instant,
        choice: QueueChoice,
    ) -> Result<usize, Refused> {
        self.enqueue_party(account_id, gear, None, key, now, choice)
    }

    /// The account leaves the queue it waits in, if any: its room's key. A
    /// commander takes its pair's entry out whole; its mate leaves it alone
    /// (the commander keeps the place, alone).
    pub fn dequeue(&mut self, account_id: u32) -> Option<u32> {
        let key = self.queued.remove(&account_id)?.key;
        if let Some(queue) = self.queues.get_mut(&key)
            && let Some(at) = queue.iter().position(|waiting| waiting.has(account_id))
        {
            match queue[at] {
                Waiting::Pair { commander, mate } if mate == account_id => {
                    queue[at] = Waiting::One(commander);
                }
                waiting => {
                    queue.remove(at);
                    for other in waiting.accounts() {
                        self.queued.remove(&other);
                    }
                }
            }
            if queue.is_empty() {
                self.queues.remove(&key);
                if self
                    .rooms
                    .get(&key)
                    .is_some_and(|room| room.members.is_empty() && !room.stays())
                {
                    self.rooms.remove(&key);
                }
            }
        }
        Some(key)
    }

    /// Every pair entry whose squad no longer holds (`holds(commander,
    /// mate)` false: the squad broke, or another commands it) becomes two
    /// entries at its place, the commander's first, then its mate's: nobody
    /// loses its place, each waits on its own from then on.
    pub fn split_pairs(&mut self, holds: &dyn Fn(u32, u32) -> bool) {
        for queue in self.queues.values_mut() {
            let mut at = 0;
            while at < queue.len() {
                if let Waiting::Pair { commander, mate } = queue[at]
                    && !holds(commander, mate)
                {
                    queue[at] = Waiting::One(commander);
                    queue.insert(at + 1, Waiting::One(mate));
                    at += 1;
                }
                at += 1;
            }
        }
    }

    /// The room an account waits for and its place there, 1 the first.
    pub fn queue_place(&self, account_id: u32) -> Option<(u32, usize)> {
        let key = self.queued.get(&account_id)?.key;
        let place = self
            .queues
            .get(&key)?
            .iter()
            .position(|waiting| waiting.has(account_id))?;
        Some((key, place + 1))
    }

    /// The account's queue entry.
    pub fn waiting_of(&self, account_id: u32) -> Option<Waiting> {
        let key = self.queued.get(&account_id)?.key;
        self.queues
            .get(&key)?
            .iter()
            .copied()
            .find(|waiting| waiting.has(account_id))
    }

    /// The room's queue, the first first.
    pub fn queue_of(&self, key: u32) -> Vec<Waiting> {
        self.queues
            .get(&key)
            .map(|queue| queue.iter().copied().collect())
            .unwrap_or_default()
    }

    /// How many places the room's queue has (a pair's one).
    pub fn queue_len(&self, key: u32) -> usize {
        self.queues.get(&key).map_or(0, VecDeque::len)
    }

    /// How many players wait in all the queues.
    pub fn queued_total(&self) -> usize {
        self.queued.len()
    }

    /// Play's waiters across all rooms, oldest first, an entry each (a
    /// pair's one). Repeated Play does not change their position; choosing
    /// a room's queue removes them.
    pub fn play_queue(&self) -> Vec<(Waiting, u32)> {
        self.queue_where(|queued, _| queued.choice == QueueChoice::Play)
    }

    /// Everyone waiting for a public room, by Play or its Queue alike,
    /// oldest first, an entry each (a pair's one): those a new room takes.
    pub fn public_queue(&self) -> Vec<(Waiting, u32)> {
        self.queue_where(|_, room| room.is_public())
    }

    fn queue_where(&self, keep: impl Fn(&Queued, &Room) -> bool) -> Vec<(Waiting, u32)> {
        let mut waiting: Vec<_> = self
            .queues
            .iter()
            .filter_map(|(key, queue)| Some((*key, queue, self.rooms.get(key)?)))
            .flat_map(|(key, queue, room)| queue.iter().map(move |&waiting| (key, room, waiting)))
            .filter_map(|(key, room, waiting)| {
                let queued = self.queued.get(&waiting.lead())?;
                keep(queued, room).then_some((queued.since, waiting.lead(), waiting, key))
            })
            .collect();
        waiting.sort_unstable_by_key(|&(since, lead, _, _)| (since, lead));
        waiting
            .into_iter()
            .map(|(_, _, waiting, key)| (waiting, key))
            .collect()
    }

    /// The first of the room's queue, while it has a place free: out of the
    /// queue, for the lobby to put in (`admit`) if it still may come.
    pub fn next_in_queue(&mut self, key: u32) -> Option<u32> {
        self.take_from_queue(key, &|waiting| Some((waiting, None)))
            .map(|(waiting, _)| waiting.lead())
    }

    /// The first entry of the room's queue that goes in now, out of the
    /// queue: `goes` says who of an entry goes (a pair, or its commander
    /// alone when its mate may not come now; nobody: passed over, it keeps
    /// its place) and the mate in the room it goes beside; it must find
    /// that many places on one side ([`Room::has_places`]). One passed over
    /// for places keeps its place; one behind it may take a place.
    pub fn take_from_queue(
        &mut self,
        key: u32,
        goes: &dyn Fn(Waiting) -> Option<(Waiting, Option<u32>)>,
    ) -> Option<(Waiting, QueueChoice)> {
        let room = self.rooms.get(&key)?;
        let queue = self.queues.get(&key)?;
        let (at, going) = queue.iter().enumerate().find_map(|(at, &waiting)| {
            let (going, beside) = goes(waiting)?;
            room.has_places(going.accounts().len(), beside)
                .then_some((at, going))
        })?;
        let entry = queue[at];
        let choice = self.queued.get(&entry.lead())?.choice;
        if let Some(queue) = self.queues.get_mut(&key) {
            queue.remove(at);
        }
        for account_id in entry.accounts() {
            self.queued.remove(&account_id);
        }
        if self.queues.get(&key).is_some_and(VecDeque::is_empty) {
            self.queues.remove(&key);
        }
        Some((going, choice))
    }

    /// The rooms with a queue and a place free.
    pub fn with_queue_and_place(&self) -> Vec<u32> {
        self.queues
            .keys()
            .copied()
            .filter(|key| self.rooms.get(key).is_some_and(|room| !room.is_full()))
            .collect()
    }

    /// The first of a queue goes in: its checks were made when it queued
    /// (PIN, turned out) and by the lobby now (in the lobby, its level).
    /// Right after its squad mate `beside` when that one is in.
    pub fn admit(&mut self, account_id: u32, key: u32, beside: Option<u32>) -> bool {
        if self.of_account.contains_key(&account_id) {
            return false;
        }
        let serial = self.next_serial();
        let Some(room) = self.rooms.get_mut(&key) else {
            return false;
        };
        if room.is_full() {
            return false;
        }
        room.add_member(account_id, beside);
        room.serial = serial;
        self.of_account.insert(account_id, key);
        true
    }

    /// [`Self::admit`] for a party out of the queue together (a squad):
    /// all of them on places of one side ([`Room::has_places`]), each
    /// after the one before (the first beside `beside`), or none.
    pub fn admit_party(&mut self, accounts: &[u32], key: u32, beside: Option<u32>) -> bool {
        let Some(room) = self.rooms.get(&key) else {
            return false;
        };
        let Some((&lead, mates)) = accounts.split_first() else {
            return false;
        };
        if self.of_account.contains_key(&lead)
            || mates
                .iter()
                .any(|mate| self.of_account.get(mate) == Some(&key))
            || !room.has_places(accounts.len(), beside)
        {
            return false;
        }
        // A mate idle in another room leaves it, as its commander's Join
        // would take it.
        for &mate in mates {
            self.leave(mate);
        }
        let mut beside = beside;
        for &account_id in accounts {
            self.admit(account_id, key, beside);
            beside = Some(account_id);
        }
        true
    }

    /// The owner takes the member at `place` of its room's list out; it
    /// may not come back. The member's account.
    pub fn kick(&mut self, owner: u32, place: usize) -> Option<u32> {
        let key = *self.of_account.get(&owner)?;
        let room = self.rooms.get(&key)?;
        // Only a private room (with a PIN) turns anyone out: an open one is
        // everybody's (the owner's of 2026-10-19).
        if room.owner() != Some(owner) || room.is_open() {
            return None;
        }
        let member = *room.members.get(place)?;
        if member == owner {
            return None;
        }
        self.leave(member);
        if let Some(room) = self.rooms.get_mut(&key) {
            room.kicked.insert(member);
        }
        Some(member)
    }

    /// Set or change the account's vote for a card in the current ballot.
    pub fn vote(&mut self, account_id: u32, card: u8) -> bool {
        let Some(key) = self.of_account.get(&account_id) else {
            return false;
        };
        let Some(room) = self.rooms.get_mut(key) else {
            return false;
        };
        // Open until the match starts (the next cards come with it).
        if usize::from(card) >= room.cards.len() {
            return false;
        }
        room.votes.insert(account_id, card);
        true
    }

    /// The owner of a private room starts its match now, on the vote's
    /// winner then (the owner's of 2026-10-26: no countdown, its owner's
    /// Start with whoever is in). The lobby makes the match as for a
    /// [`Due::Start`] of [`Rooms::tick`], with as many members as can play
    /// (one at the least, [`Room::needs`]).
    pub fn start(
        &self,
        account_id: u32,
        below: &mut impl FnMut(usize) -> usize,
    ) -> Result<Due, StartRefused> {
        let room = self.of(account_id).ok_or(StartRefused::NoRoom)?;
        if room.owner() != Some(account_id) {
            return Err(StartRefused::NotOwner);
        }
        if room.is_open() {
            return Err(StartRefused::Open);
        }
        if room.stage != Stage::Waiting {
            return Err(StartRefused::Playing);
        }
        let card = room.winner(below).ok_or(StartRefused::NoRoom)?;
        Ok(Due::Start { key: room.key, card })
    }

    /// The owner of a mission's room chooses its difficulty, while it waits: whether it did.
    pub fn set_level(&mut self, owner: u32, level: MissionLevel) -> bool {
        let Some(room) = self.of_account.get(&owner).and_then(|key| self.rooms.get_mut(key)) else {
            return false;
        };
        let may = room.owner() == Some(owner) && room.stage == Stage::Waiting;
        match &mut room.spec.door {
            Door::Private { players: PrivatePlayers::Mission { level: chosen }, .. } if may => {
                *chosen = level;
                true
            }
            _ => false,
        }
    }

    /// The vote's cards from the pool ([`Self::draw`]), each a map a match
    /// can be played on, and then, in a room behind `door`, each
    /// free-for-all's twist or none, where its cards are dealt any
    /// ([`Door::versions`]): drawn by
    /// its share after its map, armed for the room ([`twist::deal`]; the
    /// owner, 2026-11-15: "let's make saloon 20%"; a map played with a twist
    /// only draws a twist; no two free-for-all cards of a vote the same, the
    /// owner, 2026-12-01: "same "twist" should never repeat"), Racket with
    /// the gun of the room's max level
    /// ("racket on lvl10 room should not give AK-12 and instead AK74N"),
    /// Roulette with a band it allows and a hand of it
    /// (`docs/notes/ffa-roulette.md`), Pistols with such a band and a pair of
    /// it (`docs/notes/ffa-pistols.md`), a private room's of players alone none (the owner,
    /// 2026-11-15: "we can also remove from private lobbies FFA: Saloon and
    /// FFA: Racket"), a map played with a twist only too (the owner, 2026-11-27:
    /// "we removed FFA from them, which is fine for pub lobbies, not for private
    /// ones"). A card played with bots draws only what they play there ([`pvb::card_plays`]),
    /// so the match's start never refuses it.
    /// A pool's id no match can play is no card.
    /// The lobby's own room's ([`Host::Lobby`]) are every free-for-all version once, in the wiki's
    /// order, each on a map of its pool ([`twist::deal_each`]; the owner, 2026-12-08: "so all FFA
    /// modes are always there"): [`twist::SHARES`]' eight, as many as the wire's most.
    /// A mixed room's are two rows, each drawn on its own ([`Row`]; no map twice in a row, one
    /// map on both may be): BOTS first, from `bot_pool`, then PvP, from the whole `pool`.
    fn deal(
        host: Host,
        pool: &[MapId],
        bot_pool: &[MapId],
        door: Door,
        below: &mut impl FnMut(usize) -> usize,
    ) -> Vec<Card> {
        Self::deal_of(host, pool, bot_pool, door, pvb::card_plays, below)
    }

    /// [`Self::deal`], what a free-for-all's card plays with bots as `card_plays` has it (the table's,
    /// [`pvb::card_plays`]; a test's).
    fn deal_of(
        host: Host,
        pool: &[MapId],
        bot_pool: &[MapId],
        door: Door,
        card_plays: impl Fn(maps::MatchMap, Version, BotsFrom) -> bool,
        below: &mut impl FnMut(usize) -> usize,
    ) -> Vec<Card> {
        let room = |played| Card { row: Row::Room, played };
        if let (Host::Lobby, Door::Open { max_level }) = (host, door) {
            let maps: Vec<maps::MatchMap> = pool.iter().copied().filter_map(maps::MatchMap::of).collect();
            return twist::deal_each(&maps, max_level, below).into_iter().map(room).collect();
        }
        let max_level = door.max_level();
        // Whether a card on `row`, on a free-for-all's `map`, may play a version of it: players alone, any.
        let allows = |row: Row, map: maps::MatchMap, version: Version| {
            row.bots_from(door).is_none_or(|from| card_plays(map, version, from))
        };
        let mut draw = |row: Row, pool: &[MapId], cards: usize| -> Vec<(Row, MapId)> {
            // Not a free-for-all map the row's bots play nothing on: it would be a card lost. Players alone play
            // something on every map.
            let something_on = |map| twist::may_play(map, max_level, &|version| allows(row, map, version));
            let cut = row.bots_from(door).is_some();
            let pool: Vec<MapId> =
                pool.iter().copied().filter(|&id| !cut || maps::MatchMap::of(id).is_none_or(something_on)).collect();
            Self::draw(&pool, cards, below).into_iter().map(|id| (row, id)).collect()
        };
        let drawn = match door {
            Door::Open { .. } if host.mixed() => {
                [draw(Row::Bots, bot_pool, PUBLIC_CARDS / 2), draw(Row::Room, pool, PUBLIC_CARDS / 2)].concat()
            }
            Door::Open { .. } => draw(Row::Room, pool, PUBLIC_CARDS),
            Door::Private { .. } => draw(Row::Room, pool, PRIVATE_CARDS),
        };
        let (rows, maps): (Vec<Row>, Vec<maps::MatchMap>) = drawn
            .into_iter()
            .filter_map(|(row, id)| Some((row, maps::MatchMap::of(id)?)))
            .unzip();
        let played: Vec<Option<Played>> = match door.versions() {
            Versions::Dealt => {
                twist::deal(&maps, max_level, &|at, version| allows(rows[at], maps[at], version), below)
            }
            Versions::Plain => maps.into_iter().map(Played::plain).map(Some).collect(),
            // The room's pool holds only maps that have it (`create_with_pool`).
            Versions::Chosen(version) => maps
                .into_iter()
                .map(|map| match map.mode() {
                    maps::GameMode::FreeForAll => twist::play(map, max_level, version, below),
                    _ => Some(Played::plain(map)),
                })
                .collect(),
        };
        // Deal maps and twists as before, then fix their positions before anyone votes.
        // Both the wire's card indices and the winning vote refer to this same order.
        let mut cards: Vec<_> = rows.into_iter().zip(played)
            .filter_map(|(row, played)| Some(Card { row, played: played?.on_ballot(below)? }))
            .collect();
        cards.sort_by_key(|card| (!card.bots(), card.mode_order()));
        cards
    }

    /// The vote's maps from the pool, each drawn from pools without putting
    /// back, its mode, then its map, then its weather ([`Left::take`]): no
    /// mode and no map (every version of a map one, [`maps::Place`]) on two
    /// cards while the pool has others, all different while it has as many
    /// ids; every card of the whole pool, Free for All one mode of it (the
    /// owner's of 2026-11-22: "all columns should draw from a general
    /// pool"). Fewer only when it has fewer ids.
    fn draw(pool: &[MapId], limit: usize, below: &mut impl FnMut(usize) -> usize) -> Vec<MapId> {
        Self::draw_of(pool, limit, maps::map_mode, below)
    }

    /// [`Self::draw`], each id's map as `map_of` has it (the game data's,
    /// [`maps::map_mode`]; a test's table).
    fn draw_of<'a>(
        pool: &[MapId],
        limit: usize,
        map_of: impl Fn(MapId) -> Option<&'a maps::MapMode>,
        below: &mut impl FnMut(usize) -> usize,
    ) -> Vec<MapId> {
        let mut left = Left::of(pool.iter().copied(), map_of);
        let mut cards = Vec::new();
        while cards.len() < limit {
            let Some(id) = left.take(below) else {
                break;
            };
            cards.push(id);
        }
        cards
    }

    /// Start a countdown once enough members count, for whom it is: a player
    /// or a squad alone in an open room has no opposition, so it counts only
    /// while a bot card leads, and then has nobody to wait for
    /// ([`Countdown::Lone`]); more parties have the room's own
    /// ([`Countdown::Room`]). Another party coming runs the room's own from
    /// then; the room down to one party has the lone one left at the most. A
    /// mixed room goes back to waiting if a human vote loses its opposition.
    /// Keep the ballot and votes so the remaining player can switch to bots.
    /// A private room waits for its owner ([`Rooms::start`]).
    /// `counts`: whether a member can play the match now (in the lobby, a
    /// kit that can play, equipment within the max level). `mate_of`: a
    /// member's squad mate.
    pub fn tick(
        &mut self,
        now: Instant,
        below: &mut impl FnMut(usize) -> usize,
        counts: impl Fn(u32) -> bool,
        mate_of: impl Fn(u32) -> Option<u32>,
    ) -> Vec<Due> {
        // A player alone, or a squad.
        let one_party = |accounts: &[u32]| match *accounts {
            [_] => true,
            [one, other] => mate_of(one) == Some(other),
            _ => false,
        };
        // Admission can discard the final ineligible waiter of an empty
        // room. An empty public room with a queue survives for admission,
        // the lobby's own always.
        self.rooms.retain(|key, room| {
            !room.members.is_empty() || room.stays() || self.queues.contains_key(key)
        });
        let mut due = Vec::new();
        for room in self.rooms.values_mut() {
            // The vote is always there: a match that started took its cards,
            // and the next ballot is drawn immediately.
            if room.cards.is_empty() {
                room.cards = Self::deal(room.host, &room.pool, &room.bot_pool, room.spec.door, below);
                room.votes.clear();
            }
            let ready: Vec<u32> = room.members.iter().copied().filter(|&member| counts(member)).collect();
            let bots_lead = room.bot_vote_leads();
            let enough = ready.len() >= room.needs()
                && (bots_lead || !(room.is_open() && one_party(&ready)));
            let countdown = if bots_lead && one_party(&room.members) {
                Countdown::Lone
            } else {
                Countdown::Room
            };
            let present = room.members.len() >= room.needs();
            match room.stage {
                Stage::Waiting if enough && room.is_open() => {
                    room.stage = Stage::Vote {
                        until: now + room.countdown_length(countdown),
                        countdown,
                    };
                    room.after_match = false;
                }
                Stage::Vote { .. } if !present || (room.host.mixed() && !enough) => {
                    room.stage = Stage::Waiting;
                }
                Stage::Vote { until, countdown: was } if was != countdown => {
                    let until = match countdown {
                        Countdown::Room => now + room.countdown_length(Countdown::Room),
                        Countdown::Lone => until.min(now + LONE_COUNTDOWN),
                    };
                    room.stage = Stage::Vote { until, countdown };
                }
                // The whole time, a full room too; the map is the vote's
                // winner at its end.
                Stage::Vote { until, .. } if now >= until => match room.winner(below) {
                    Some(card) if enough => due.push(Due::Start { key: room.key, card }),
                    _ => room.stage = Stage::Waiting,
                },
                _ => {}
            }
        }
        due
    }

    /// The room's match was made: `seated` went to it.
    pub fn started(
        &mut self,
        key: u32,
        match_id: u32,
        card: Card,
        seated: &[u32],
        now: Instant,
    ) {
        self.started_with_bots(key, match_id, card, seated, 0, now);
    }

    /// Bots have permanent roster indices but hold no account seats.
    pub fn started_with_bots(
        &mut self,
        key: u32,
        match_id: u32,
        card: Card,
        seated: &[u32],
        bots: usize,
        now: Instant,
    ) {
        if let Some(room) = self.rooms.get_mut(&key) {
            room.stage = Stage::InMatch {
                match_id,
                since: now,
                roster: seated.len() + bots,
            };
            room.last = Some(card);
            room.in_match = seated.iter().copied().collect();
            room.cards.clear();
            room.votes.clear();
        }
    }

    /// The room's match could not be made: its vote and wait run again,
    /// whole (`RoomRules::vote` and the wait: the 30 s at the least hold; a
    /// lone party's too, tried no sooner), its votes kept.
    pub fn not_started(&mut self, key: u32, now: Instant) {
        if let Some(room) = self.rooms.get_mut(&key) {
            room.stage = match room.stage {
                Stage::Vote { countdown, .. } => Stage::Vote {
                    until: now + room.countdown_length(Countdown::Room),
                    countdown,
                },
                _ => Stage::Waiting,
            };
        }
    }

    /// The PIN the account gave is dropped (its session ended).
    pub fn forget_pin(&mut self, account_id: u32) {
        self.pins.remove(&account_id);
    }

    /// The account's draft of a pool is dropped (Play's room has the whole
    /// pool).
    pub fn forget_draft(&mut self, account_id: u32) {
        self.drafts.remove(&account_id);
    }

    /// A member went into the room's running match late, on side `team`: in
    /// a private room, for one who came while it is played, its side in the
    /// arrangement from now on, as it plays, while that team has a place
    /// (never more than the room's size). One its owner had arranged keeps
    /// its side for the next match, wherever this one had a place for it.
    pub fn seated_late(&mut self, key: u32, account_id: u32, team: u8) {
        if let Some(room) = self.rooms.get_mut(&key) {
            room.in_match.insert(account_id);
            if let Stage::InMatch { roster, .. } = &mut room.stage {
                *roster += 1;
            }
            let team = team.min(1);
            if room.came_in_match.contains(&account_id)
                && room.sides.get(&account_id).is_some_and(|&side| side != team)
                && room.side_count(team) < usize::from(room.spec.size)
            {
                room.sides.insert(account_id, team);
            }
        }
    }

    /// The owner of a private room moves the member at `place` of its
    /// list (itself too) to the other side (the owner's of 2026-10-26: "a
    /// button to move the player into any team"), while the room waits;
    /// never onto a side of the room's size already. Its side now.
    pub fn move_member(&mut self, owner: u32, place: usize) -> Result<u8, MoveRefused> {
        let key = *self.of_account.get(&owner).ok_or(MoveRefused::NoRoom)?;
        let room = self.rooms.get_mut(&key).ok_or(MoveRefused::NoRoom)?;
        if room.owner() != Some(owner) {
            return Err(MoveRefused::NotOwner);
        }
        if room.is_open() {
            return Err(MoveRefused::Open);
        }
        if room.stage != Stage::Waiting {
            return Err(MoveRefused::Playing);
        }
        if room.is_mission() {
            return Err(MoveRefused::Mission);
        }
        let member = *room.members.get(place).ok_or(MoveRefused::NoMember)?;
        let to = 1 - room.sides.get(&member).copied().unwrap_or(0).min(1);
        if room.side_count(to) >= usize::from(room.spec.size) {
            return Err(MoveRefused::Full);
        }
        room.sides.insert(member, to);
        Ok(to)
    }

    /// A member that went into the room's running match late was let go
    /// before it entered: it waits in the room again.
    pub fn join_failed(&mut self, key: u32, account_id: u32) {
        if let Some(room) = self.rooms.get_mut(&key) {
            room.in_match.remove(&account_id);
        }
    }

    /// The room's match (the queue's id) is over: everyone is back, and the
    /// room waits for the next one (the next tick starts its vote). The
    /// room's key.
    pub fn match_over(&mut self, match_id: u32) -> Option<u32> {
        let room = self.rooms.values_mut().find(
            |room| matches!(room.stage, Stage::InMatch { match_id: id, .. } if id == match_id),
        )?;
        // The cards and the votes for the next match stay: they were cast
        // while this one was played.
        room.stage = Stage::Waiting;
        room.in_match.clear();
        room.came_in_match.clear();
        room.after_match = true;
        Some(room.key)
    }

    /// The room's match was called off before its countdown (fewer than
    /// the room's minimum could play it): as a match that could not be
    /// made, the room has its vote and its wait again, whole, with the
    /// votes cast meanwhile; no results to come back from.
    pub fn match_not_made(&mut self, match_id: u32) -> Option<u32> {
        let room = self.rooms.values_mut().find(
            |room| matches!(room.stage, Stage::InMatch { match_id: id, .. } if id == match_id),
        )?;
        room.stage = Stage::Waiting;
        room.in_match.clear();
        room.came_in_match.clear();
        room.after_match = false;
        Some(room.key)
    }
}

/// One of the parties the sides of a room's match are drawn with: a player
/// alone, or a squad, which plays on one side; and what each of its
/// members counts for, its K/D at the match's equipment level
/// (`super::level_stats`; `docs/notes/kd-balance.md`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Party {
    members: Vec<(u32, Strength)>,
}

impl Party {
    /// The party of `members` (each account with its K/D), in their
    /// order: one is a player alone, two or more a squad, each of whose
    /// members counts [`level_stats::SQUAD_FACTOR`] times its K/D (the owner's of
    /// 2026-11-01: "squads have their kd multiplied by 1.3").
    pub fn new(members: Vec<(u32, Strength)>) -> Self {
        let squad = members.len() > 1;
        Self {
            members: members
                .into_iter()
                .map(|(account_id, each)| {
                    let counted = if squad {
                        level_stats::in_squad(each)
                    } else {
                        each
                    };
                    (account_id, counted)
                })
                .collect(),
        }
    }

    /// Its members' accounts, in its order.
    pub fn members(&self) -> impl Iterator<Item = u32> + '_ {
        self.members.iter().map(|&(account_id, _)| account_id)
    }

    /// Whether it is a squad: two or more.
    pub fn is_squad(&self) -> bool {
        self.members.len() > 1
    }

    /// What it counts for, beside its players being there.
    pub fn strength(&self) -> Strength {
        self.members.iter().map(|&(_, each)| each).sum()
    }
}

/// How far each party's strength is shaken before the sides are made,
/// either way, in thousandths: 50 is a factor drawn from 0.95 to 1.05 (the
/// owner's of 2026-11-01: "we can add small noise", so the same players
/// do not always play together).
pub const NOISE_MILLI: u32 = 50;

/// The sides of a match of a room: `parties` on two sides of at most
/// `size`, a party too large for a side split into parts that fit. Of the
/// ways to put the parts whole, every one is tried, and the best is, in
/// this order:
/// 1. one that fits the sizes, its sides the fewest players apart past one;
/// 2. **the strong players dealt evenly** (the owner's of 2026-11-09: "strong
///    people being split always evenly"): of the players who count
///    [`level_stats::STRONG`] or more, first as many a side as can be
///    (one apart at most); then, ranked by what they count, the strongest
///    two apart, the strongest four two a side, and so on, a side never
///    more than one strong player ahead at any rank (players of one
///    strength are one rank), as far as squads, which stay whole, allow;
/// 3. the one whose sides count the most alike (`player` a player, and the
///    strengths: the owner's "k/d equalizer", so with an odd count the
///    stronger players are the side of fewer). For this alone each party's
///    strength is first shaken by a factor drawn by `seed` within
///    [`NOISE_MILLI`]: the ranks of 2 are never shaken.
///
/// The same parties and seed always make the same sides. The largest party
/// (the first of those) is on side 0. When no way fits, the larger parties
/// go first, each to the side with fewer players, split where it must be.
pub fn sides(parties: &[Party], size: usize, player: Strength, seed: u32) -> [Vec<u32>; 2] {
    let mut rng = Rng::new(u64::from(seed) ^ 0x9E37_79B9_7F4A_7C15);
    // Each part: its members and what they count for shaken; and each
    // strong player: its part and what it counts for.
    let mut parts: Vec<(Vec<u32>, Strength)> = Vec::new();
    let mut strong: Vec<(usize, Strength)> = Vec::new();
    for party in parties {
        let factor = 1000 - NOISE_MILLI + rng.below(2 * NOISE_MILLI + 1);
        for chunk in party.members.chunks(size.max(1)) {
            let counted: Strength = chunk.iter().map(|&(_, each)| each).sum();
            strong.extend(
                chunk
                    .iter()
                    .filter(|&&(_, each)| each >= level_stats::STRONG)
                    .map(|&(_, each)| (parts.len(), each)),
            );
            parts.push((
                chunk.iter().map(|&(account_id, _)| account_id).collect(),
                counted.ratio(i64::from(factor), 1000),
            ));
        }
    }
    let parties = parts;
    strong.sort_by_key(|&(_, each)| std::cmp::Reverse(each));
    let count = parties.len();
    // What a way is worth, the less the better. Bit `i` of `mask`: party
    // `i` is on side 1.
    let score = |mask: u32| {
        let side_of = |index: usize| (mask >> index & 1) as usize;
        let mut players = [0_usize; 2];
        let mut strength = [Strength::ZERO; 2];
        for (index, (members, each)) in parties.iter().enumerate() {
            players[side_of(index)] += members.len();
            strength[side_of(index)] += *each;
        }
        // How far past one strong player a side is ahead in all, then at
        // each rank, the strongest first: a rank above counts before every
        // rank below it.
        let mut ahead = 0_i64;
        let mut uneven = [0_u8; crate::MAX_PLAYERS_PER_MATCH];
        for (rank, &(index, each)) in strong.iter().enumerate() {
            ahead += if side_of(index) == 0 { 1 } else { -1 };
            if strong.get(rank + 1).is_none_or(|&(_, next)| next < each)
                && let Some(slot) = uneven.get_mut(rank)
            {
                *slot = ahead.unsigned_abs().saturating_sub(1) as u8;
            }
        }
        let over: usize = players.iter().map(|&side| side.saturating_sub(size)).sum();
        let apart = players[0].abs_diff(players[1]);
        let worth = |side: usize| player.times(players[side]) + strength[side];
        (
            over,
            apart.saturating_sub(1),
            ahead.unsigned_abs().saturating_sub(1),
            uneven,
            worth(0).abs_diff(worth(1)),
        )
    };
    let fixed = (0..count).max_by_key(|&index| (parties[index].0.len(), std::cmp::Reverse(index)));
    // A room has at most 20 members, so at most 20 parties.
    let best = (0..1_u32 << count.min(crate::MAX_PLAYERS_PER_MATCH))
        .filter(|mask| fixed.is_none_or(|fixed| mask >> fixed & 1 == 0))
        .min_by_key(|&mask| score(mask))
        .filter(|&mask| score(mask).0 == 0);
    let [mut a, mut b] = match best {
        Some(mask) => {
            let mut sides: [Vec<u32>; 2] = Default::default();
            for (index, (members, _)) in parties.into_iter().enumerate() {
                sides[(mask >> index & 1) as usize].extend(members);
            }
            sides
        }
        None => fill(parties, size),
    };
    // A room of one squad (or of players all on one side by size): half of
    // it plays on the other side, or there is no match.
    if b.is_empty() && a.len() >= 2 {
        b = a.split_off(a.len().div_ceil(2));
    } else if a.is_empty() && b.len() >= 2 {
        a = b.split_off(b.len().div_ceil(2));
    }
    [a, b]
}

/// [`sides`] when the parties do not fit whole: the larger parties first,
/// each where it fits on the side with fewer players (of two alike, the
/// one that counts for less); one too large for either side has its
/// members go one by one to the side with fewer players, while there is
/// room.
fn fill(mut parties: Vec<(Vec<u32>, Strength)>, size: usize) -> [Vec<u32>; 2] {
    parties.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(b.1.cmp(&a.1)));
    let mut sides: [(Vec<u32>, Strength); 2] = Default::default();
    for (members, strength) in parties {
        let fits = |side: &(Vec<u32>, Strength)| side.0.len() + members.len() <= size;
        let order = if (sides[0].0.len(), sides[0].1) <= (sides[1].0.len(), sides[1].1) {
            [0, 1]
        } else {
            [1, 0]
        };
        let Some(side) = order.into_iter().find(|&side| fits(&sides[side])) else {
            let each = strength.ratio(1, members.len().max(1) as i64);
            for member in members {
                let side = usize::from(sides[1].0.len() < sides[0].0.len());
                if sides[side].0.len() < size {
                    sides[side].0.push(member);
                    sides[side].1 += each;
                }
            }
            continue;
        };
        sides[side].0.extend(members);
        sides[side].1 += strength;
    }
    let [(a, _), (b, _)] = sides;
    [a, b]
}

/// What a vote's draw has still to give, and what its cards show. Each
/// card is drawn from pools without putting back, its mode, then its map,
/// then its weather (the owner's of 2026-11-15: "the mode/map picks should
/// come from pools, that means if research was chosen, it cannot be chosen
/// again", "that means no map repeats", "no mode repeats"; before them,
/// "make 3 new stalker maps 3 times as likely in FFA", "the pick should be
/// first map, then weather"): every mode alike, then every map of it, so a
/// map of one weather (the STALKER maps', London's, a port's) comes as
/// often as one of three. A map is its place ([`maps::Place`]): every
/// version of it one (the owner's of 2026-11-26: "Rudnya maps of different
/// versions all count like a single Rudnya"; three Rudnyas on the cards
/// annoyed the players).
struct Left {
    /// The pool's ids not drawn, once each, by id.
    ids: Vec<Pick>,
    /// The modes the cards show.
    modes: Vec<Option<maps::GameMode>>,
    /// The maps the cards show.
    maps: Vec<Option<maps::Place>>,
}

/// An id of a pool, its mode and its map read once.
#[derive(Clone, Copy)]
struct Pick {
    id: MapId,
    mode: Option<maps::GameMode>,
    place: Option<maps::Place>,
}

impl Left {
    /// `ids`, each map as `map_of` has it, nothing shown.
    fn of<'a>(ids: impl IntoIterator<Item = MapId>, map_of: impl Fn(MapId) -> Option<&'a maps::MapMode>) -> Self {
        let mut ids: Vec<MapId> = ids.into_iter().collect();
        ids.sort_unstable();
        ids.dedup();
        let ids = ids
            .into_iter()
            .map(|id| {
                let map = map_of(id);
                Pick {
                    id,
                    mode: map.map(|map| map.mode),
                    place: map.map(maps::MapMode::place),
                }
            })
            .collect();
        Self {
            ids,
            modes: Vec::new(),
            maps: Vec::new(),
        }
    }

    /// One id at random, None when none is left. Its mode alike among the
    /// modes of the ids left with a map no card shows, of those the modes no
    /// card shows; none such, [`ONE_CARD_AT_MOST`]'s last; then its map alike
    /// among that mode's maps no card shows, or, none, among those shown; then
    /// its id alike among that map's of that mode (its weathers). Its mode
    /// and map are shown from then on. A map comes again before a mode does
    /// only when no mode has a map no card shows (the owner's of 2026-11-26:
    /// one Rudnya while the pool has other maps), and Free for All or
    /// Blackout again only when nothing else is left.
    fn take(&mut self, below: &mut impl FnMut(usize) -> usize) -> Option<MapId> {
        let new_map = |pick: &Pick| !self.maps.contains(&pick.place);
        let rank = |mode: Option<maps::GameMode>| {
            let shown = self.modes.contains(&mode);
            let once = mode.is_some_and(|mode| ONE_CARD_AT_MOST.contains(&mode));
            let no_new_map = !self.ids.iter().any(|pick| pick.mode == mode && new_map(pick));
            (shown && once, no_new_map, shown)
        };
        let modes = distinct(self.ids.iter().map(|pick| pick.mode));
        let best = modes.iter().map(|&mode| rank(mode)).min()?;
        let modes: Vec<_> = modes.into_iter().filter(|&mode| rank(mode) == best).collect();
        let mode = alike(&modes, below);
        let of_mode: Vec<Pick> = self.ids.iter().copied().filter(|pick| pick.mode == mode).collect();
        let on_new: Vec<Pick> = of_mode.iter().copied().filter(|pick| new_map(pick)).collect();
        let maps = distinct(
            (if on_new.is_empty() { &of_mode } else { &on_new })
                .iter()
                .map(|pick| pick.place),
        );
        let map = alike(&maps, below);
        let weathers: Vec<MapId> = of_mode.into_iter().filter(|pick| pick.place == map).map(|pick| pick.id).collect();
        let id = alike(&weathers, below);
        self.ids.retain(|other| other.id != id);
        self.modes.push(mode);
        self.maps.push(map);
        Some(id)
    }
}

/// One of `options` (one at least) at random, each alike.
fn alike<T: Copy>(options: &[T], below: &mut impl FnMut(usize) -> usize) -> T {
    options[below(options.len()).min(options.len() - 1)]
}

/// `items` once each, in their order.
fn distinct<T: PartialEq>(items: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut once = Vec::new();
    for item in items {
        if !once.contains(&item) {
            once.push(item);
        }
    }
    once
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matchmaking_policy::BotSeats;

    /// The map a card is played on, whatever its weather, mode and version.
    fn location(id: MapId) -> Option<maps::Place> {
        maps::map_mode(id).map(maps::MapMode::place)
    }

    /// The mode a card is played in, whatever its map and weather.
    fn mode_of(id: MapId) -> Option<maps::GameMode> {
        maps::map_mode(id).map(|map| map.mode)
    }

    /// A map id's card with no twist.
    fn plain_map(id: MapId) -> Card {
        Card {
            row: Row::Room,
            played: Played::plain(maps::MatchMap::of(id).expect("a playable map")),
        }
    }

    fn spec(size: u8, pin: Option<u16>) -> Spec {
        Spec {
            size,
            wait: 30,
            door: pin.map_or(Door::Open { max_level: 0 }, |pin| Door::Private {
                pin: Some(pin),
                players: PrivatePlayers::Humans,
            }),
            min_players: 2,
        }
    }

    /// Always the first choice.
    fn first(_: usize) -> usize {
        0
    }

    /// Nobody's squad mate.
    fn no_squads(_: u32) -> Option<u32> {
        None
    }

    const POOL: [MapId; 5] = [MapId::new(61), MapId::new(63), MapId::new(65), MapId::new(117), MapId::new(118)];

    fn room_of(rooms: &mut Rooms, owner: u32, size: u8, pin: Option<u16>, now: Instant) -> u32 {
        rooms
            .create(
                owner,
                0,
                spec(size, pin),
                &POOL,
                &POOL,
                &[],
                50,
                now,
                &mut first,
            )
            .unwrap()
    }

    #[test]
    fn two_players_begin_the_vote_then_the_wait_then_the_match_on_its_map() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = room_of(&mut rooms, 1, 6, None, now);
        assert!(SHORT_KEYS.contains(&key));
        // One player: it waits.
        assert!(rooms.tick(now, &mut first, |_| true, no_squads).is_empty());
        assert_eq!(rooms.get(key).unwrap().stage, Stage::Waiting);
        rooms.join(2, 0, key, now).unwrap();
        assert!(rooms.tick(now, &mut first, |_| true, no_squads).is_empty());
        let room = rooms.get(key).unwrap();
        // The vote and the room's own wait (30 s) together.
        let wait = Duration::from_secs(30);
        assert_eq!(
            room.stage,
            Stage::Vote {
                until: now + rules().vote + wait,
                countdown: Countdown::Room,
            }
        );
        assert_eq!(room.cards.len(), POOL.len());
        let cards = room.cards.clone();
        assert!(rooms.vote(1, 0));
        // A vote may change.
        assert!(rooms.vote(1, 2));
        assert!(rooms.vote(2, 2));
        assert!(!rooms.vote(2, cards.len() as u8));
        // Past its 15 s the vote is still open (the owner's of 2026-10-19):
        // both change to card 0.
        let voted = now + rules().vote;
        assert!(rooms.tick(voted, &mut first, |_| true, no_squads).is_empty());
        assert!(matches!(rooms.get(key).unwrap().stage, Stage::Vote { .. }));
        assert!(rooms.vote(1, 0));
        assert!(rooms.vote(2, 0));
        assert!(
            rooms
                .tick(voted + wait - Duration::from_secs(1), &mut first, |_| true, no_squads)
                .is_empty()
        );
        // The time is up: the match starts on the winner then.
        assert_eq!(
            rooms.tick(voted + wait, &mut first, |_| true, no_squads),
            vec![Due::Start {
                key,
                card: cards[0]
            }]
        );
        rooms.started(key, 77, cards[0], &[1, 2], now);
        assert!(matches!(
            rooms.get(key).unwrap().stage,
            Stage::InMatch { match_id: 77, .. }
        ));
        // The next cards, and their vote while the match is played.
        rooms.tick(voted + wait, &mut first, |_| true, no_squads);
        assert!(rooms.vote(2, 1));
        assert_eq!(rooms.match_over(77), Some(key));
        let room = rooms.get(key).unwrap();
        assert_eq!((room.stage, room.last), (Stage::Waiting, Some(cards[0])));
        // The next vote begins, its votes kept, 10 s longer after a match.
        let back = voted + wait * 2;
        rooms.tick(back, &mut first, |_| true, no_squads);
        let room = rooms.get(key).unwrap();
        assert_eq!(
            room.stage,
            Stage::Vote {
                until: back + rules().vote + rules().after_match + wait,
                countdown: Countdown::Room,
            }
        );
        assert_eq!(room.votes.get(&2), Some(&1));
    }

    /// The owner's of 2026-10-26: a private room is 10 v 10, counts nothing
    /// down, and its owner starts its match when it wants, on the vote's
    /// winner then; nobody else, never an open room, never while its match
    /// is played. After the match it waits for its owner again.
    #[test]
    fn a_private_room_starts_by_its_owner_only() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let open = room_of(&mut rooms, 1, 6, None, now);
        let private = room_of(&mut rooms, 2, 6, Some(1234), now);
        assert_eq!(rooms.get(private).unwrap().spec.size, PRIVATE_SIZE);
        assert_eq!(rooms.get(private).unwrap().capacity(), 20);
        assert_eq!(rooms.get(open).unwrap().spec.size, 6);
        assert_eq!(rooms.get(private).unwrap().needs(), 1);
        rooms.give_pin(3, 1234, now);
        rooms.join(3, 0, private, now).unwrap();
        rooms.join(4, 0, open, now).unwrap();
        // Two in each: the open room votes, the private one waits.
        assert!(rooms.tick(now, &mut first, |_| true, no_squads).is_empty());
        assert!(matches!(rooms.get(open).unwrap().stage, Stage::Vote { .. }));
        assert_eq!(rooms.get(private).unwrap().stage, Stage::Waiting);
        let later = now + Duration::from_secs(600);
        let due = rooms.tick(later, &mut first, |_| true, no_squads);
        assert!(matches!(due[..], [Due::Start { key, .. }] if key == open));
        assert_eq!(rooms.get(private).unwrap().stage, Stage::Waiting);

        assert_eq!(rooms.start(3, &mut first), Err(StartRefused::NotOwner));
        assert_eq!(rooms.start(1, &mut first), Err(StartRefused::Open));
        assert_eq!(rooms.start(9, &mut first), Err(StartRefused::NoRoom));
        // The member's vote decides the map.
        assert!(rooms.vote(3, 2));
        let cards = rooms.get(private).unwrap().cards.clone();
        assert_eq!(
            rooms.start(2, &mut first),
            Ok(Due::Start {
                key: private,
                card: cards[2]
            })
        );
        rooms.started(private, 77, cards[2], &[2, 3], later);
        assert_eq!(rooms.start(2, &mut first), Err(StartRefused::Playing));
        rooms.match_over(77);
        rooms.tick(later, &mut first, |_| true, no_squads);
        rooms.tick(later + Duration::from_secs(600), &mut first, |_| true, no_squads);
        assert_eq!(rooms.get(private).unwrap().stage, Stage::Waiting);
        assert!(rooms.start(2, &mut first).is_ok());
        // Its owner gone, the next member owns it and starts it.
        rooms.leave(2);
        assert!(rooms.start(3, &mut first).is_ok());
    }

    /// The owner's of 2026-10-26: a private room's owner arranges its teams,
    /// any split up to 10 a side; a newcomer comes on the side with fewer; a
    /// leaver goes out of it; the arrangement stays across matches.
    #[test]
    fn a_private_rooms_owner_arranges_its_teams() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = room_of(&mut rooms, 1, 6, Some(1234), now);
        for member in 2..=4 {
            rooms.give_pin(member, 1234, now);
            rooms.join(member, 0, key, now).unwrap();
        }
        // Each on the side with fewer.
        assert_eq!(rooms.get(key).unwrap().arranged(), [vec![1, 3], vec![2, 4]]);
        assert_eq!(rooms.move_member(2, 0), Err(MoveRefused::NotOwner));
        assert_eq!(rooms.move_member(1, 9), Err(MoveRefused::NoMember));
        // The owner moves itself and member 3: 0 v 4, then 1 v 3.
        assert_eq!(rooms.move_member(1, 0), Ok(1));
        assert_eq!(rooms.move_member(1, 2), Ok(1));
        assert_eq!(
            rooms.get(key).unwrap().arranged(),
            [vec![], vec![1, 2, 3, 4]]
        );
        assert_eq!(rooms.move_member(1, 1), Ok(0));
        // Kept across a match; no move while it is played.
        rooms.started(key, 7, plain_map(MapId::new(61)), &[1, 2, 3, 4], now);
        assert_eq!(rooms.move_member(1, 1), Err(MoveRefused::Playing));
        rooms.match_over(7);
        assert_eq!(rooms.get(key).unwrap().arranged(), [vec![2], vec![1, 3, 4]]);
        // A leaver is out of it; the next comes on the side with fewer.
        rooms.leave(3);
        rooms.give_pin(5, 1234, now);
        rooms.join(5, 0, key, now).unwrap();
        assert_eq!(rooms.get(key).unwrap().arranged(), [vec![2, 5], vec![1, 4]]);
        // An open room has none.
        let open = room_of(&mut rooms, 9, 6, None, now);
        assert_eq!(rooms.move_member(9, 0), Err(MoveRefused::Open));
        assert!(rooms.get(open).unwrap().sides.is_empty());
    }

    /// A side holds 10 at most: 10 v 1 takes no move onto the ten.
    #[test]
    fn a_private_rooms_side_holds_ten() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = room_of(&mut rooms, 1, 6, Some(1234), now);
        for member in 2..=11 {
            rooms.give_pin(member, 1234, now);
            rooms.join(member, 0, key, now).unwrap();
        }
        // 1, 3, ... 11 on side 0 (6), the rest on side 1 (5): to 10 v 1.
        for place in 0..rooms.get(key).unwrap().members.len() {
            let member = rooms.get(key).unwrap().members[place];
            if rooms.get(key).unwrap().sides[&member] == 1 && member != 2 {
                assert_eq!(rooms.move_member(1, place), Ok(0));
            }
        }
        assert_eq!(rooms.get(key).unwrap().side_count(0), 10);
        assert_eq!(rooms.move_member(1, 1), Err(MoveRefused::Full));
    }

    #[test]
    fn a_member_who_cannot_play_counts_for_no_start_but_changing_kit_stops_nothing() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = room_of(&mut rooms, 1, 6, None, now);
        rooms.join(2, 0, key, now).unwrap();
        rooms.tick(now, &mut first, |member| member != 2, no_squads);
        assert_eq!(rooms.get(key).unwrap().stage, Stage::Waiting);
        rooms.tick(now, &mut first, |_| true, no_squads);
        assert!(matches!(rooms.get(key).unwrap().stage, Stage::Vote { .. }));
        // Its kit is being changed: the vote and the wait run on.
        rooms.tick(now + rules().vote, &mut first, |member| member != 2, no_squads);
        let Stage::Vote { until, .. } = rooms.get(key).unwrap().stage else {
            panic!("no vote");
        };
        // Still not fit when the wait is over: no match; the room waits.
        assert!(
            rooms
                .tick(until, &mut first, |member| member != 2, no_squads)
                .is_empty()
        );
        assert_eq!(rooms.get(key).unwrap().stage, Stage::Waiting);
    }

    #[test]
    fn a_member_unfit_for_a_while_in_the_vote_stops_nothing_unfit_at_its_end_no_match() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = room_of(&mut rooms, 1, 6, None, now);
        rooms.join(2, 0, key, now).unwrap();
        rooms.tick(now, &mut first, |_| true, no_squads);
        let Stage::Vote { until, .. } = rooms.get(key).unwrap().stage else {
            panic!("no vote");
        };
        // Changing its kit in the middle of the vote: it runs on.
        let middle = now + rules().vote;
        assert!(
            rooms
                .tick(middle, &mut first, |member| member != 2, no_squads)
                .is_empty()
        );
        assert_eq!(rooms.get(key).unwrap().stage, Stage::Vote { until, countdown: Countdown::Room });
        // Fit again at its end: the match.
        let due = rooms.tick(until, &mut first, |_| true, no_squads);
        assert!(matches!(due.as_slice(), [Due::Start { key: k, .. }] if *k == key));

        // Another room: unfit at the vote's end, no match; it waits.
        let other = room_of(&mut rooms, 3, 6, None, now);
        rooms.join(4, 0, other, now).unwrap();
        rooms.tick(now, &mut first, |_| true, no_squads);
        let Stage::Vote { until, .. } = rooms.get(other).unwrap().stage else {
            panic!("no vote");
        };
        assert!(
            rooms
                .tick(until, &mut first, |member| member != 4, no_squads)
                .iter()
                .all(|due| !matches!(due, Due::Start { key: k, .. } if *k == other))
        );
        assert_eq!(rooms.get(other).unwrap().stage, Stage::Waiting);
    }

    #[test]
    fn a_room_that_could_not_start_votes_and_waits_again() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = room_of(&mut rooms, 1, 6, None, now);
        for account in 2..=12 {
            rooms.join(account, 0, key, now).unwrap();
        }
        rooms.tick(now, &mut first, |_| true, no_squads);
        let cards = rooms.get(key).unwrap().cards.clone();
        assert!(rooms.vote(2, 1));
        let wait = Duration::from_secs(rooms.get(key).unwrap().spec.wait.into());
        let due = now + rules().vote + wait;
        let first_due = rooms.tick(due, &mut first, |_| true, no_squads);
        assert_eq!(
            first_due,
            vec![Due::Start {
                key,
                card: cards[1]
            }]
        );
        // Not made: the vote and the wait again, whole (the 30 s at the
        // least hold), its votes kept.
        rooms.not_started(key, due);
        let room = rooms.get(key).unwrap();
        assert_eq!(
            room.stage,
            Stage::Vote {
                until: due + rules().vote + wait,
                countdown: Countdown::Room,
            }
        );
        assert_eq!(room.votes.get(&2), Some(&1));
        assert!(
            rooms
                .tick(due + rules().vote, &mut first, |_| true, no_squads)
                .is_empty()
        );
        // A vote changed meanwhile changes the map.
        assert!(rooms.vote(2, 2));
        assert_eq!(
            rooms.tick(due + rules().vote + wait, &mut first, |_| true, no_squads),
            vec![Due::Start {
                key,
                card: cards[2]
            }]
        );
        // The maker names it, whoever owns it later.
        rooms.leave(1);
        let room = rooms.get(key).unwrap();
        assert_eq!((room.owner(), room.host), (Some(2), Host::Player(1)));
    }

    /// The owner's of 2026-12-14: a player or a squad alone in a room, a bot card leading,
    /// counts down [`LONE_COUNTDOWN`], not the room's wait. Another party coming runs the room's
    /// own from then; the room down to one party again has the lone one left at the most. A
    /// start that failed is tried again after the room's own.
    #[test]
    fn a_lone_party_on_a_bot_card_counts_down_five_seconds() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = rooms
            .stand_level(15, POOL.to_vec(), POOL[..2].to_vec(), &mut first)
            .unwrap();
        let wait = rules().vote + Duration::from_secs(rules().default.wait.into());
        let stage = |rooms: &Rooms| rooms.get(key).unwrap().stage;
        let lone = |until| Stage::Vote { until, countdown: Countdown::Lone };
        rooms.join(1, 0, key, now).unwrap();
        // Alone on a PvP card: nothing counts down.
        let cards = rooms.get(key).unwrap().cards.clone();
        assert!(cards[0].bots());
        let pvp = cards.iter().position(|card| !card.bots()).unwrap();
        assert!(rooms.vote(1, pvp as u8));
        rooms.tick(now, &mut first, |_| true, no_squads);
        assert_eq!(stage(&rooms), Stage::Waiting);
        assert!(rooms.vote(1, 0));
        rooms.tick(now, &mut first, |_| true, no_squads);
        assert_eq!(stage(&rooms), lone(now + LONE_COUNTDOWN));
        // A second player within them: the room's own wait from then.
        let came = now + Duration::from_secs(3);
        rooms.join(2, 0, key, came).unwrap();
        rooms.tick(came, &mut first, |_| true, no_squads);
        assert_eq!(
            stage(&rooms),
            Stage::Vote {
                until: came + wait,
                countdown: Countdown::Room
            }
        );
        let left = came + Duration::from_secs(10);
        rooms.leave(2);
        rooms.tick(left, &mut first, |_| true, no_squads);
        assert_eq!(stage(&rooms), lone(left + LONE_COUNTDOWN));
        // A squad mate is no other party.
        rooms.join(2, 0, key, left).unwrap();
        let mates = |account| match account {
            1 => Some(2),
            2 => Some(1),
            _ => None,
        };
        rooms.tick(left, &mut first, |_| true, mates);
        assert_eq!(stage(&rooms), lone(left + LONE_COUNTDOWN));
        let end = left + LONE_COUNTDOWN;
        assert_eq!(
            rooms.tick(end, &mut first, |_| true, mates),
            vec![Due::Start { key, card: cards[0] }]
        );
        rooms.not_started(key, end);
        rooms.tick(end, &mut first, |_| true, mates);
        assert_eq!(stage(&rooms), lone(end + wait));
    }

    #[test]
    fn a_full_room_waits_its_whole_countdown_and_a_lone_player_stops_it() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = room_of(&mut rooms, 1, 6, None, now);
        rooms.join(2, 0, key, now).unwrap();
        rooms.tick(now, &mut first, |_| true, no_squads);
        rooms.leave(2);
        rooms.tick(now, &mut first, |_| true, no_squads);
        assert_eq!(rooms.get(key).unwrap().stage, Stage::Waiting);
        for account in 2..=12 {
            rooms.join(account, 0, key, now).unwrap();
        }
        assert_eq!(rooms.join(13, 0, key, now), Err(Refused::Full));
        rooms.tick(now, &mut first, |_| true, no_squads);
        rooms.tick(now + rules().vote, &mut first, |_| true, no_squads);
        // Full, but its players may still be changing their equipment.
        assert!(
            rooms
                .tick(
                    now + rules().vote + Duration::from_secs(1),
                    &mut first,
                    |_| true,
                    no_squads,
                )
                .is_empty()
        );
        let wait = Duration::from_secs(rooms.get(key).unwrap().spec.wait.into());
        assert_eq!(
            rooms
                .tick(now + rules().vote + wait, &mut first, |_| true, no_squads)
                .len(),
            1
        );
    }

    #[test]
    fn a_room_of_2_v_2_waits_for_four() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = rooms
            .create(
                1,
                0,
                Spec {
                    min_players: 4,
                    ..spec(6, None)
                },
                &POOL,
                &POOL,
                &[],
                50,
                now,
                &mut first,
            )
            .unwrap();
        for account in 2..=3 {
            rooms.join(account, 0, key, now).unwrap();
        }
        rooms.tick(now, &mut first, |_| true, no_squads);
        assert_eq!(rooms.get(key).unwrap().stage, Stage::Waiting);
        rooms.join(4, 0, key, now).unwrap();
        rooms.tick(now, &mut first, |_| true, no_squads);
        assert!(matches!(rooms.get(key).unwrap().stage, Stage::Vote { .. }));
        // One leaves: three are not enough.
        rooms.leave(4);
        rooms.tick(now, &mut first, |_| true, no_squads);
        assert_eq!(rooms.get(key).unwrap().stage, Stage::Waiting);
    }

    /// The owner's of 2026-10-31: after its match every member is back in
    /// the room, who played it and who came too late to go in, its maker
    /// too; a room is not gone with its match.
    #[test]
    fn every_member_is_back_in_the_room_after_its_match() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = room_of(&mut rooms, 1, 6, None, now);
        for account in 2..=5 {
            rooms.join(account, 0, key, now).unwrap();
        }
        // 5 came too late to go into the match.
        rooms.started(key, 7, plain_map(POOL[0]), &[1, 2, 3, 4], now);
        assert_eq!(rooms.match_over(7), Some(key));
        let room = rooms.get(key).unwrap();
        assert_eq!(room.members, [1, 2, 3, 4, 5]);
        assert_eq!(room.stage, Stage::Waiting);
        assert!(room.in_match.is_empty());
        // A room of two: both stay, the room with them.
        let pair = room_of(&mut rooms, 10, 8, None, now);
        rooms.join(11, 0, pair, now).unwrap();
        rooms.started(pair, 10, plain_map(POOL[0]), &[10, 11], now);
        assert_eq!(rooms.match_over(10), Some(pair));
        assert_eq!(rooms.get(pair).unwrap().members, [10, 11]);
        assert_eq!(
            (rooms.key_of(10), rooms.key_of(11)),
            (Some(pair), Some(pair))
        );
    }

    #[test]
    fn an_open_room_has_no_more_places_than_its_match_has_left() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = room_of(&mut rooms, 1, 10, None, now);
        for account in 2..=16 {
            rooms.join(account, 0, key, now).unwrap();
        }
        let seated: Vec<u32> = (1..=16).collect();
        rooms.started(key, 7, plain_map(POOL[0]), &seated, now);
        let free = |rooms: &Rooms| rooms.get(key).unwrap().free_places();
        assert_eq!(free(&rooms), 4);
        // Two leave: their seats in the room are free, their places in the
        // match are not.
        rooms.leave(15);
        rooms.leave(16);
        assert_eq!(free(&rooms), 4);
        // A newcomer holds a place from the door on; going in changes
        // nothing, a join that failed costs the place it had.
        rooms.join(20, 0, key, now).unwrap();
        assert_eq!(free(&rooms), 3);
        rooms.seated_late(key, 20, 0);
        assert_eq!(free(&rooms), 3);
        rooms.join_failed(key, 20);
        assert_eq!(free(&rooms), 2);
        // The last two places: the next one queues, 17 of 20 in the room.
        rooms.join(21, 0, key, now).unwrap();
        rooms.join(22, 0, key, now).unwrap();
        assert!(rooms.get(key).unwrap().is_full());
        assert_eq!(rooms.join(23, 0, key, now), Err(Refused::Full));
        assert_eq!(rooms.enqueue(23, 0, key, now), Ok(1));
        assert_eq!(rooms.next_in_queue(key), None);
        // The match over: the room's size again.
        rooms.match_over(7);
        assert_eq!(free(&rooms), 3);
        assert_eq!(rooms.next_in_queue(key), Some(23));
    }

    /// The owner's of 2026-12-14 on a mixed room's map vote listed "2 (+8) / 16, 14 open": "it
    /// is 20 - 10 / 10 open", "they hold a seat in a game list". The bots its match would start
    /// with hold places of its 20 as its members do; one who comes takes a bot's place, none of
    /// them in a game yet, so 10 stay open until its seats are fewer; the match started with
    /// them, the same 10.
    #[test]
    fn a_bot_vote_holds_the_bots_places_in_the_match_list() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = rooms
            .stand_level(15, POOL.to_vec(), POOL[..2].to_vec(), &mut first)
            .unwrap();
        let open = |rooms: &Rooms| {
            let room = rooms.get(key).unwrap();
            (room.bots_to_start(), room.free_places())
        };
        rooms.join(1, 0, key, now).unwrap();
        rooms.join(2, 0, key, now).unwrap();
        assert_eq!(open(&rooms), (0, 14));
        let cards = rooms.get(key).unwrap().cards.clone();
        assert!(cards[0].bots());
        assert!(rooms.vote(1, 0));
        assert_eq!(open(&rooms), (14, 4));
        // A PvP card as far ahead: none are sure to come.
        let pvp = cards.iter().position(|card| !card.bots()).unwrap();
        assert!(rooms.vote(2, pvp as u8));
        assert_eq!(open(&rooms), (0, 14));
        assert!(rooms.vote(2, 0));
        // A third takes a bot's place; thirteen leave fewer seats than places.
        rooms.join(3, 0, key, now).unwrap();
        assert_eq!(open(&rooms), (13, 4));
        for account in 4..=13 {
            rooms.join(account, 0, key, now).unwrap();
        }
        assert_eq!(open(&rooms), (3, 3));
        for account in 3..=13 {
            rooms.leave(account);
        }
        assert_eq!(open(&rooms), (14, 4));
        // Started with its 14 bots: the 16 places given, 4 open still.
        rooms.started_with_bots(key, 7, cards[0], &[1, 2], 14, now);
        assert_eq!(open(&rooms), (0, 4));
    }

    #[test]
    fn a_room_of_one_squad_plays_it_on_both_sides() {
        let [a, b] = sides(&[party(&[1, 2, 3, 4], 1000)], 6, KD, 0);
        assert_eq!((a.len(), b.len()), (2, 2));
        let [a, b] = sides(&[party(&[1, 2], 1000)], 8, KD, 0);
        assert_eq!((a.len(), b.len()), (1, 1));
    }

    #[test]
    fn a_full_rooms_queue_takes_its_first_in_order_when_a_place_frees() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = room_of(&mut rooms, 1, 6, None, now);
        for account in 2..=12 {
            rooms.join(account, 0, key, now).unwrap();
        }
        // In a room: no queue (the lobby only).
        let other = room_of(&mut rooms, 20, 6, None, now);
        assert_eq!(rooms.enqueue(20, 0, key, now), Err(Refused::Bad));
        assert_eq!(rooms.enqueue(30, 0, key, now), Ok(1));
        assert_eq!(rooms.enqueue(31, 0, key, now), Ok(2));
        assert_eq!(rooms.enqueue(32, 0, key, now), Ok(3));
        // Again: the same place.
        assert_eq!(rooms.enqueue(31, 0, key, now), Ok(2));
        assert_eq!(rooms.queue_place(32), Some((key, 3)));
        // Full: nobody comes yet.
        assert_eq!(rooms.next_in_queue(key), None);
        // One queue at a time: 31 waits for the other room now.
        rooms.leave(20);
        assert!(rooms.get(other).is_none());
        let other = room_of(&mut rooms, 21, 6, None, now);
        assert_eq!(rooms.enqueue(31, 0, other, now), Ok(1));
        assert_eq!(rooms.queue_place(32), Some((key, 2)));
        assert_eq!(rooms.queued_total(), 3);
        // A place frees: the first goes in.
        rooms.leave(5);
        assert!(rooms.with_queue_and_place().contains(&key));
        assert_eq!(rooms.next_in_queue(key), Some(30));
        assert!(rooms.admit(30, key, None));
        assert_eq!(rooms.next_in_queue(key), None);
        assert_eq!(rooms.queue_place(32), Some((key, 1)));
        // Joining a room takes one out of its queue.
        rooms.join(31, 0, other, now).unwrap();
        assert_eq!(rooms.queue_place(31), None);
        // A room disbanded lets its queue go too.
        let gone = rooms.disband(key);
        assert!(gone.contains(&32));
        assert_eq!(rooms.queue_place(32), None);
        assert_eq!(rooms.queued_total(), 0);
    }

    #[test]
    fn a_queue_asks_for_the_pin_and_the_max_level() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = room_of(&mut rooms, 1, 6, Some(42), now);
        assert_eq!(rooms.enqueue(2, 0, key, now), Err(Refused::WrongPin));
        rooms.give_pin(2, 42, now);
        assert_eq!(rooms.enqueue(2, 0, key, now), Ok(1));
        assert_eq!(rooms.dequeue(2), Some(key));
        assert_eq!(rooms.dequeue(2), None);
    }

    #[test]
    fn an_empty_public_room_keeps_its_queue_but_cancellation_removes_both() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = room_of(&mut rooms, 1, 8, None, now);
        rooms.enqueue_play(2, 0, key, now).unwrap();
        // Leaving this room would not free a room slot: its queue keeps it.
        assert_eq!(
            rooms.create(
                1,
                0,
                spec(8, Some(42)),
                &[MapId::new(61)],
                &[MapId::new(61)],
                &[],
                1,
                now,
                &mut first
            ),
            Err(Refused::TooMany)
        );
        assert_eq!(rooms.key_of(1), Some(key));
        rooms.leave(1);
        assert!(rooms.get(key).unwrap().members.is_empty());
        assert_eq!(rooms.queue_place(2), Some((key, 1)));
        rooms.dequeue(2);
        assert!(rooms.is_empty());
        assert!(rooms.play_queue().is_empty());
    }

    /// The lobby's own room is one, there with nobody in it and after its
    /// last member left, and neither Play's queue nor a new room's waiters
    /// are its own.
    #[test]
    fn the_lobbys_own_room_stays_empty_and_is_not_plays() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let open = spec(1, None);
        assert_eq!(rooms.stand(spec(1, Some(42)), POOL.to_vec(), &mut first), Err(Refused::Bad));
        assert_eq!(rooms.stand(open, Vec::new(), &mut first), Err(Refused::Bad));
        // One card for every supported free-for-all version.
        let free_for_alls: Vec<MapId> = maps::playable_in(maps::GameMode::FreeForAll).map(|map| map.id).collect();
        let key = rooms.stand(open, free_for_alls.clone(), &mut first).unwrap();
        assert_eq!(rooms.stand(open, free_for_alls, &mut first), Ok(key), "one, not another");
        assert_eq!(rooms.len(), 1);
        let room = rooms.get(key).unwrap();
        assert_eq!((room.host, room.owner()), (Host::Lobby, None));
        // Catch the Battery and Arms Race need matching maps in the data.
        assert!(room.cards.len() >= 6, "{:?}", room.cards);
        assert!(room.cards.iter().all(|card| card.played.version().is_some()));
        assert!(room.is_open() && !room.is_public());

        rooms.join(1, 0, key, now).unwrap();
        rooms.join(2, 0, key, now).unwrap();
        assert_eq!(rooms.get(key).unwrap().owner(), Some(1));
        // Full: its Queue takes a waiter, Play's does not, and the waiter
        // is none of those a new public room takes.
        assert_eq!(rooms.enqueue_play(3, 0, key, now), Err(Refused::Bad));
        assert_eq!(rooms.enqueue(3, 0, key, now), Ok(1));
        assert!(rooms.public_queue().is_empty());
        let line = ChatLine {
            said: Said::InRoom,
            at: now,
            from: 1,
            name: "Alice".to_owned(),
            tag: String::new(),
            body: "hi".to_owned(),
        };
        rooms.say(key, line.clone());

        // Nobody in it, and its last waiter gone too: it stays, its chat
        // gone with its members.
        rooms.leave(2);
        rooms.leave(1);
        rooms.say(key, line);
        rooms.dequeue(3);
        assert!(rooms.tick(now, &mut first, |_| true, no_squads).is_empty());
        let room = rooms.standing().expect("still there");
        assert_eq!((room.key, room.members.len(), room.stage), (key, 0, Stage::Waiting));
        assert!(room.chat.is_empty());
        // Alone in it, nobody waiting: leaving it frees no place, so its
        // member makes no room past the most.
        rooms.join(1, 0, key, now).unwrap();
        let pool = [MapId::new(61)];
        assert_eq!(
            rooms.create(1, 0, spec(8, Some(42)), &pool, &pool, &[], 1, now, &mut first),
            Err(Refused::TooMany)
        );
        rooms.leave(1);
        assert_eq!(rooms.disband(key), Vec::<u32>::new());
        assert!(rooms.standing().is_none());
    }

    /// An open room (no PIN) is everybody's: its owner turns nobody out.
    #[test]
    fn an_open_room_has_no_kick() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = room_of(&mut rooms, 1, 8, None, now);
        rooms.join(2, 0, key, now).unwrap();
        assert_eq!(rooms.kick(1, 1), None);
        assert_eq!(rooms.get(key).unwrap().members, [1, 2]);
    }

    #[test]
    fn a_pin_a_kick_and_an_owner_who_leaves() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = room_of(&mut rooms, 1, 8, Some(42), now);
        assert_eq!(rooms.join(2, 0, key, now), Err(Refused::WrongPin));
        rooms.give_pin(2, 41, now);
        assert_eq!(rooms.join(2, 0, key, now), Err(Refused::WrongPin));
        rooms.give_pin(2, 42, now);
        assert_eq!(rooms.join(2, 0, key, now), Ok(()));
        // A PIN is good for one JOIN within its life.
        rooms.give_pin(3, 42, now);
        assert_eq!(
            rooms.join(3, 0, key, now + PIN_LIFE + Duration::from_secs(1)),
            Err(Refused::WrongPin)
        );
        rooms.give_pin(3, 42, now);
        rooms.join(3, 0, key, now).unwrap();
        // Only the owner kicks, and never itself.
        assert_eq!(rooms.kick(2, 2), None);
        assert_eq!(rooms.kick(1, 0), None);
        assert_eq!(rooms.kick(1, 2), Some(3));
        rooms.give_pin(3, 42, now);
        assert_eq!(rooms.join(3, 0, key, now), Err(Refused::Kicked));
        // The owner leaves: the first to have come owns it.
        rooms.leave(1);
        assert_eq!(rooms.get(key).unwrap().owner(), Some(2));
        rooms.leave(2);
        assert!(rooms.get(key).is_none());
        assert!(rooms.is_empty());
    }

    #[test]
    fn a_draft_names_the_pool_and_lasts_a_while() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let entries: Vec<MapId> = (0..25).map(MapId::new).collect();
        assert_eq!(rooms.draft(1, 0, 0b101, now), 2);
        assert_eq!(rooms.draft(1, 1, 0b1, now), 3);
        let key = rooms
            .create(
                1,
                0,
                spec(8, None),
                &entries,
                &[MapId::new(99)],
                &[],
                50,
                now,
                &mut first,
            )
            .unwrap();
        assert_eq!(rooms.get(key).unwrap().pool, [0, 2, DRAFT_CHUNK as u16].map(MapId::new).to_vec());
        // Too old: the default.
        rooms.draft(2, 0, 0b1, now);
        let key = rooms
            .create(
                2,
                0,
                spec(8, None),
                &entries,
                &[MapId::new(99)],
                &[],
                50,
                now + DRAFT_LIFE + Duration::from_secs(1),
                &mut first,
            )
            .unwrap();
        assert_eq!(rooms.get(key).unwrap().pool, vec![MapId::new(99)]);
        // Nothing at all is no room.
        rooms.draft(3, 0, 0, now);
        assert_eq!(
            rooms.create(
                3,
                0,
                spec(8, None),
                &entries,
                &[MapId::new(99)],
                &[],
                50,
                now,
                &mut first
            ),
            Err(Refused::Bad)
        );
    }

    /// A pool as big as a room's (every piece but the last full, a few short of the
    /// `DRAFT_CHUNKS` x `DRAFT_CHUNK` entries; the live data had 333 maps on 2026-11-22):
    /// each entry sent by its bit, each named back.
    #[test]
    fn a_draft_of_a_big_pool_names_every_entry() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let size = u16::try_from(DRAFT_CHUNKS * DRAFT_CHUNK - 6).unwrap();
        let entries: Vec<MapId> = (1..=size).map(MapId::new).collect();
        let pieces = entries.len().div_ceil(DRAFT_CHUNK);
        assert_eq!(pieces, DRAFT_CHUNKS);
        for piece in 0..pieces {
            // every entry but each piece's first
            rooms.draft(1, piece as u8, ((1 << DRAFT_CHUNK) - 1) & !1, now);
        }
        let key = rooms
            .create(1, 0, spec(8, None), &entries, &[MapId::new(99)], &[], 50, now, &mut first)
            .unwrap();
        let want: Vec<MapId> = entries
            .iter()
            .enumerate()
            .filter(|(index, _)| index % DRAFT_CHUNK != 0)
            .map(|(_, &id)| id)
            .collect();
        assert_eq!(rooms.get(key).unwrap().pool, want);
        assert!(want.contains(&MapId::new(size)) && !want.contains(&MapId::new(1)) && want.len() > 333);
    }

    #[test]
    fn public_vote_uses_eight_distinct_places_but_owner_started_rooms_keep_four() {
        let pool: Vec<_> = maps::playable().map(|map| map.id).collect();
        let host = Host::Player(1);
        let public = Door::Open { max_level: 15 };
        let mut rng = Rng::new(20_261_213);
        let mut below = |bound: usize| rng.below(bound as u32) as usize;
        for _ in 0..100 {
            let cards = Rooms::deal(host, &pool, &[], public, &mut below);
            assert_eq!(cards.len(), 8);
            assert!(cards.iter().all(|card| card.row == Row::Room));
            assert_eq!(distinct(cards.iter().map(|card| location(card.played.map().id))).len(), 8);
            for mode in ONE_CARD_AT_MOST {
                assert!(cards.iter().filter(|card| mode_of(card.played.map().id) == Some(mode)).count() <= 1);
            }
        }
        let private = Door::Private { pin: Some(42), players: PrivatePlayers::Humans };
        let bots = Door::Private { pin: None, players: BOTS };
        for door in [private, bots] {
            assert_eq!(Rooms::deal(host, &pool, &[], door, &mut first).len(), 4);
        }
        // A small server pool can offer fewer cards. A repeated id is still one choice.
        let small = [pool[0], pool[1], pool[0]];
        assert_eq!(Rooms::deal(host, &small, &[], public, &mut first).len(), 2);
    }

    /// A mixed room's rows are each card's own (the owner's of 2026-12-13: "Let the day maps be
    /// both"): BOTS from its bot pool, PvP from its whole pool, a day map on either, the same one
    /// on both rows of a ballot too, never twice in one row.
    #[test]
    fn a_mixed_ballot_deals_a_day_map_on_either_row() {
        let pool: Vec<MapId> = maps::playable().map(|map| map.id).collect();
        let bot_pool: Vec<MapId> = maps::playable_in(maps::GameMode::Batteries)
            .filter(|map| map.weather == maps::weather::DAY && super::super::pvb::MAPS.contains(&map.id))
            .map(|map| map.id)
            .take(4)
            .collect();
        assert_eq!(bot_pool.len(), 4);
        let public = Door::Open { max_level: 15 };
        let mut rng = Rng::new(20_261_213);
        let mut below = |bound: usize| rng.below(bound as u32) as usize;
        let (mut day_pvp, mut on_both) = (false, false);
        for _ in 0..200 {
            let cards = Rooms::deal(Host::Level, &pool, &bot_pool, public, &mut below);
            assert_eq!(cards.len(), 8);
            let (bots, pvp) = cards.split_at(4);
            assert!(bots.iter().all(|card| card.bots() && bot_pool.contains(&card.played.map().id)));
            assert!(pvp.iter().all(|card| card.row == Row::Room));
            for row in [bots, pvp] {
                assert_eq!(distinct(row.iter().map(|card| location(card.played.map().id))).len(), 4);
            }
            day_pvp |= pvp.iter().any(|card| bot_pool.contains(&card.played.map().id));
            on_both |= pvp.iter().any(|card| bots.iter().any(|bot| bot.played.map().id == card.played.map().id));
        }
        assert!(day_pvp && on_both);
    }

    #[test]
    fn both_voting_rows_keep_the_same_mode_order() {
        use maps::GameMode::{Batteries, TeamDeathmatch, Blackout, FactionWars};
        let order = [Batteries, TeamDeathmatch, Blackout, FactionWars];
        let mut places = Vec::new();
        let pool = order.map(|mode| {
            let map = maps::playable_in(mode).find(|m| !places.contains(&m.place())).unwrap();
            places.push(map.place());
            map.id
        });
        let mut rng = Rng::new(20_261_218);
        let mut below = |bound: usize| rng.below(bound as u32) as usize;
        for _ in 0..32 {
            for bots in [&pool[..], &pool[1..3]] {
                let cards = Rooms::deal(Host::Level, &pool, bots, Door::Open { max_level: 15 }, &mut below);
                let (top, bottom) = cards.split_at(bots.len());
                assert!(top.iter().all(|c| c.bots()));
                assert!(bottom.iter().all(|c| !c.bots()));
                assert!(top.iter().map(|c| c.played.map().id).eq(bots.iter().copied()));
                assert!(bottom.iter().map(|c| c.played.mode()).eq(order));
                for card in &cards {
                    assert_eq!(card.played.matchup().is_some(), card.played.mode() == FactionWars);
                }
            }
        }
        for players in [PrivatePlayers::Humans, BOTS] {
            let door = Door::Private { pin: None, players };
            let cards = Rooms::deal(Host::Level, &pool, &[], door, &mut below);
            assert!(cards.iter().map(|c| c.played.mode()).eq(order));
            assert!(cards[3].played.matchup().is_some());
        }
    }

    /// A private room with bots whose maker chose no version.
    const BOTS: PrivatePlayers = PrivatePlayers::WithBots { version: None };
    const PIN_BOTS: Door = Door::Private { pin: Some(42), players: BOTS };
    const OPEN_BOTS: Door = Door::Private { pin: None, players: BOTS };
    const PIN_PLAYERS: Door = Door::Private { pin: Some(42), players: PrivatePlayers::Humans };

    /// Whose bots a card's match has by its row and the room's door, and which rooms deal a free-for-all's versions:
    /// every open room, and a private one with bots.
    #[test]
    fn a_door_says_whose_bots_play_and_whether_versions_are_dealt() {
        let open = Door::Open { max_level: 15 };
        let racket = Door::Private { pin: None, players: PrivatePlayers::WithBots { version: Some(twist::Pick::Racket) } };
        for (door, own, versions) in [
            (open, None, Versions::Dealt),
            (PIN_BOTS, Some(BotsFrom::Room(Entry::Pin)), Versions::Dealt),
            (OPEN_BOTS, Some(BotsFrom::Room(Entry::Open)), Versions::Dealt),
            (racket, Some(BotsFrom::Room(Entry::Open)), Versions::Chosen(twist::Pick::Racket)),
            (PIN_PLAYERS, None, Versions::Plain),
        ] {
            assert_eq!((door.bots_from(), door.versions()), (own, versions), "{door:?}");
            assert_eq!(Row::Room.bots_from(door), own, "{door:?}");
        }
        assert_eq!(Row::Bots.bots_from(open), Some(BotsFrom::Standing));
    }

    /// With a made-up table that offers Racket with bots from one kind of room alone: only that kind's cards with bots
    /// play a free-for-all, and Racket at that, whatever the rolls. Any other room with bots has no free-for-all card.
    /// Cards of players alone are not cut: an open room's play every version, a private room's the plain one.
    #[test]
    fn a_card_with_bots_plays_only_the_versions_offered_where_it_is_dealt() {
        use twist::Twist;
        let racket = Version::Twist(Twist::Racket);
        let free_for_alls: Vec<MapId> = maps::playable_in(maps::GameMode::FreeForAll).map(|map| map.id).collect();
        let open = Door::Open { max_level: 15 };
        let rooms = [
            (Host::Player(1), PIN_BOTS, &[][..]),
            (Host::Player(1), OPEN_BOTS, &[][..]),
            (Host::Level, open, &free_for_alls[..]),
            (Host::Player(1), open, &[][..]),
            (Host::Player(1), PIN_PLAYERS, &[][..]),
        ];
        let mut rng = Rng::new(20_261_222);
        let mut below = |bound: usize| rng.below(bound as u32) as usize;
        for &place in pvb::EVERYWHERE {
            let racket_here = |_, version, from| version == racket && from == place;
            for (host, door, bot_pool) in rooms {
                // What the cards of the room play, by whose bots they have.
                let mut played: HashMap<Option<Version>, usize> = HashMap::new();
                for _ in 0..200 {
                    for card in Rooms::deal_of(host, &free_for_alls, bot_pool, door, racket_here, &mut below) {
                        let version = card.played.version();
                        match card.row.bots_from(door) {
                            Some(from) => {
                                assert_eq!((from, version), (place, Some(racket)), "{door:?}");
                            }
                            None => *played.entry(version).or_default() += 1,
                        }
                    }
                }
                let versions = match door {
                    // The plain one and the four twists: the test data has no map of the other two.
                    Door::Open { .. } => 5,
                    Door::Private { players: PrivatePlayers::Humans | PrivatePlayers::Mission { .. }, .. } => 1,
                    Door::Private { players: PrivatePlayers::WithBots { .. }, .. } => 0,
                };
                assert_eq!(played.len(), versions, "{door:?}: {played:?}");
                assert_eq!(played.contains_key(&Some(Version::Plain)), versions > 0, "{door:?}: {played:?}");
            }
        }
    }

    /// A room with bots whose maker chose a version plays every free-for-all of it so, ballot after ballot, and holds of
    /// the free-for-all's maps those that have it; its other modes are dealt as ever. A version no map chosen has makes no
    /// room.
    #[test]
    fn a_room_with_bots_plays_the_version_its_maker_chose() {
        let now = Instant::now();
        let free_for_alls: Vec<MapId> = maps::playable_in(maps::GameMode::FreeForAll).map(|map| map.id).collect();
        let bots: Vec<MapId> = pvb::maps(BotsFrom::Room(Entry::Open)).to_vec();
        let mut rng = Rng::new(20_261_223);
        let mut below = |bound: usize| rng.below(bound as u32) as usize;
        let mut rooms = Rooms::default();
        let made = |version| Spec { door: Door::Private { pin: None, players: PrivatePlayers::WithBots { version } }, ..spec(8, None) };
        let has = |id: MapId, version| {
            pvb::versions(maps::MatchMap::of(id).unwrap(), 0, BotsFrom::Room(Entry::Open)).any(|each| each == version)
        };
        for (owner, version) in (1..).zip(twist::versions_in_order()) {
            let with_it: Vec<MapId> =
                bots.iter().copied().filter(|&id| free_for_alls.contains(&id) && has(id, version)).collect();
            let pool = [&bots[..], &free_for_alls[..]].concat();
            let key = rooms.create_with_pool(owner, 0, made(Some(version)), pool.clone(), &bots, 50, &mut below).unwrap();
            let room = rooms.get(key).unwrap();
            let kept: Vec<MapId> = room.pool.iter().copied().filter(|id| free_for_alls.contains(id)).collect();
            assert!(kept.iter().all(|id| with_it.contains(id)), "{version:?}");
            assert!(room.pool.iter().any(|id| !free_for_alls.contains(id)), "{version:?}: the other modes stay");
            let alone = rooms.create_with_pool(owner, 0, made(Some(version)), with_it.clone(), &bots, 50, &mut below);
            if with_it.is_empty() {
                // The test data has no map of it.
                assert_eq!(alone, Err(Refused::Bad), "{version:?}");
                continue;
            }
            let key = alone.unwrap();
            for _ in 0..3 {
                let cards = rooms.get(key).unwrap().cards.clone();
                assert!(!cards.is_empty());
                assert!(cards.iter().all(|card| card.played.version() == Some(version.version())), "{version:?}: {cards:?}");
                let room = rooms.rooms.get_mut(&key).unwrap();
                room.cards.clear();
                rooms.tick(now, &mut below, |_| true, no_squads);
            }
        }
    }

    /// Where the table offers the version, a room with bots does deal it, on as many cards as it has: a map the version
    /// is not played on takes none. Offered everywhere else, it is on none.
    #[test]
    fn a_version_offered_somewhere_is_dealt_there() {
        let free_for_alls: Vec<MapId> = maps::playable_in(maps::GameMode::FreeForAll).map(|map| map.id).collect();
        for (host, door, row, place) in [
            (Host::Player(1), PIN_BOTS, Row::Room, BotsFrom::Room(Entry::Pin)),
            (Host::Player(1), OPEN_BOTS, Row::Room, BotsFrom::Room(Entry::Open)),
            (Host::Level, Door::Open { max_level: 15 }, Row::Bots, BotsFrom::Standing),
        ] {
            for version in [Version::Plain, Version::Twist(twist::Twist::Racket), Version::Twist(twist::Twist::Pistols)] {
                let dealt = |here: bool| {
                    let it_alone = |_, each, from| each == version && (from == place) == here;
                    Rooms::deal_of(host, &free_for_alls, &free_for_alls, door, it_alone, &mut first)
                        .into_iter()
                        .filter(|card| card.row == row)
                        .map(|card| card.played.version())
                        .collect::<Vec<_>>()
                };
                assert_eq!(dealt(true), [Some(version); 4], "{place:?}");
                assert_eq!(dealt(false), [], "{place:?}");
            }
        }
    }

    /// An open room's cards are the ones dealt before the bots' table (2026-12-22) for the same rolls: each card's map
    /// and its number in the lobby, then the next roll. Written out by that code; the free-for-alls' versions again on
    /// 2026-12-27, for the shares of 2026-12-26 (`twist::SHARES`): the maps dealt stayed the same.
    #[test]
    fn an_open_rooms_cards_are_dealt_as_before() {
        let all: Vec<MapId> = maps::playable().map(|map| map.id).collect();
        let free_for_alls: Vec<MapId> = maps::playable_in(maps::GameMode::FreeForAll).map(|map| map.id).collect();
        // The bots' maps of then: of two teams.
        let bots: Vec<MapId> =
            pvb::offered_maps().filter(|map| map.mode.sides() == maps::Sides::Teams).map(|map| map.id).collect();
        for (host, pool, bot_pool, max_level, dealt) in [
            (Host::Player(1), &all, &[][..], 15, [
                (1, [(97, 2), (63, 2), (120, 4), (124, 4), (228, 6), (746, 21), (86, 3), (155, 8)], 5559),
                (5, [(63, 2), (139, 4), (120, 4), (227, 6), (735, 21), (100, 3), (96, 3), (59, 16)], 528_233),
                (9, [(73, 2), (132, 4), (220, 6), (734, 21), (104, 3), (88, 3), (70, 3), (157, 8)], 51_895),
            ]),
            (Host::Player(1), &free_for_alls, &[][..], 15, [
                (1, [(49, 15), (155, 11), (58, 8), (161, 9), (157, 18), (55, 15), (47, 10), (53, 14)], 833_877),
                (5, [(161, 9), (158, 14), (54, 8), (59, 18), (47, 11), (57, 15), (156, 15), (49, 18)], 294_717),
                (9, [(154, 8), (157, 9), (56, 15), (52, 10), (47, 18), (160, 9), (59, 9), (50, 8)], 295_673),
            ]),
            (Host::Player(1), &free_for_alls, &[][..], 10, [
                (1, [(49, 15), (155, 11), (58, 8), (161, 9), (157, 18), (55, 15), (47, 10), (53, 15)], 521_577),
                (5, [(161, 9), (158, 14), (54, 8), (59, 18), (47, 11), (57, 14), (156, 8), (49, 15)], 888_051),
                (9, [(154, 8), (157, 9), (56, 15), (52, 10), (47, 18), (160, 9), (59, 9), (50, 8)], 295_673),
            ]),
            (Host::Player(1), &free_for_alls, &[][..], 4, [
                (1, [(49, 11), (155, 8), (58, 11), (161, 9), (157, 9), (55, 9), (47, 8), (53, 9)], 999_672),
                (5, [(161, 9), (158, 11), (54, 8), (59, 10), (47, 8), (57, 8), (156, 10), (49, 8)], 337_632),
                (9, [(154, 8), (157, 10), (56, 9), (52, 9), (47, 9), (160, 11), (59, 8), (50, 8)], 191_658),
            ]),
            (Host::Level, &all, &bots[..], 15, [
                (1, [(85, 2), (133, 4), (241, 6), (68, 3), (124, 4), (220, 6), (745, 21), (80, 3)], 148_585),
                (5, [(105, 2), (136, 4), (227, 6), (88, 3), (132, 4), (220, 6), (747, 21), (57, 16)], 528_233),
                (9, [(73, 2), (127, 4), (739, 21), (98, 3), (69, 2), (118, 4), (228, 6), (106, 3)], 707_755),
            ]),
        ] {
            for (seed, cards, next) in dealt {
                let mut rng = Rng::new(seed);
                let door = Door::Open { max_level };
                let now = Rooms::deal(host, pool, bot_pool, door, &mut |bound| rng.below(bound as u32) as usize);
                let now: Vec<(u16, u8)> =
                    now.iter().map(|card| (card.played.map().id.get(), card.played.lobby_number())).collect();
                assert_eq!(now, cards, "{host:?}, level {max_level}, seed {seed}");
                assert_eq!(rng.below(1_000_000), next, "{host:?}, level {max_level}, seed {seed}: as many rolls");
            }
        }
    }

    /// A battery map on each of [`PRIVATE_CARDS`] different places, by id, their
    /// Blackout twins, and a free-for-all on each of the places.
    fn card_places() -> ([MapId; PRIVATE_CARDS], [MapId; PRIVATE_CARDS], [MapId; PRIVATE_CARDS]) {
        let mut places = Vec::new();
        let mut plain = Vec::new();
        for map in maps::playable_in(maps::GameMode::Batteries) {
            if !places.contains(&map.place()) && plain.len() < PRIVATE_CARDS {
                places.push(map.place());
                plain.push(map.id);
            }
        }
        let plain: [MapId; PRIVATE_CARDS] = plain.try_into().expect("a battery map on as many places as cards");
        let twin = |id| {
            let map = maps::map_mode(id).unwrap();
            maps::find(map.level, map.weather, maps::GameMode::Blackout).unwrap().id
        };
        let free_for_all = |id| {
            let place = location(id);
            maps::playable_in(maps::GameMode::FreeForAll)
                .find(|map| Some(map.place()) == place)
                .expect("a free-for-all of the place")
                .id
        };
        (plain, plain.map(twin), plain.map(free_for_all))
    }

    /// The owner's of 2026-11-22 ("all columns should draw from a general
    /// pool", "there can only be one ffa (or none)"): every card of the
    /// whole pool, a free-for-all on any of them; Free for All and Blackout
    /// (the owner's of 2026-11-12: "Make it so blackout cannot be on two
    /// cards at the same time") each on one card at the most while the
    /// pool has another mode, four maps on four cards. A pool of four modes
    /// (Team Deathmatch the fourth), so that no card is the one a mode must
    /// come again on.
    #[test]
    fn any_card_may_be_the_one_free_for_all() {
        let (plain, blackout, free_for_all) = card_places();
        let deathmatch = plain.map(|id| {
            let map = maps::map_mode(id).unwrap();
            maps::find(map.level, map.weather, maps::GameMode::TeamDeathmatch).unwrap().id
        });
        let all_maps = |cards: &[MapId]| distinct(cards.iter().map(|&id| location(id))).len() == PRIVATE_CARDS;
        let count = |cards: &[MapId], of: &[MapId; PRIVATE_CARDS]| cards.iter().filter(|id| of.contains(id)).count();
        let pool: Vec<MapId> =
            plain.iter().chain(&blackout).chain(&free_for_all).chain(&deathmatch).copied().collect();
        let two_modes: Vec<MapId> = plain.iter().chain(&free_for_all).copied().collect();
        let mut on_card = [[0; PRIVATE_CARDS]; 2];
        let mut rng = Rng::new(20_261_122);
        let mut below = |bound: usize| rng.below(bound as u32) as usize;
        for _ in 0..300 {
            let cards = Rooms::draw(&pool, PRIVATE_CARDS, &mut below);
            assert_eq!(cards.len(), PRIVATE_CARDS);
            assert!(all_maps(&cards), "{cards:?}");
            assert_eq!(count(&cards, &free_for_all), 1, "{cards:?}");
            assert_eq!(count(&cards, &blackout), 1, "{cards:?}");
            for (card, id) in cards.iter().enumerate() {
                on_card[0][card] += usize::from(free_for_all.contains(id));
                on_card[1][card] += usize::from(blackout.contains(id));
            }
            // A mode must come again: the other one, not Free for All.
            let cards = Rooms::draw(&two_modes, PRIVATE_CARDS, &mut below);
            assert!(all_maps(&cards), "{cards:?}");
            assert_eq!(count(&cards, &free_for_all), 1, "{cards:?}");
        }
        assert!(on_card.iter().flatten().all(|&times| times > 0), "{on_card:?}");
    }

    /// A pool without a free-for-all (a private room's maker left them out)
    /// draws its four cards of it; so does one of free-for-alls alone.
    /// The first choice each time: the first mode not shown, its first map
    /// not shown, its lowest id.
    #[test]
    fn a_pool_without_a_free_for_all_or_of_them_alone_draws_four_of_it() {
        // Two modes on one map (Rudnya): 61's, then 117's, then 61's again
        // in the other weathers.
        assert_eq!(Rooms::draw(&POOL, PRIVATE_CARDS, &mut first), [61, 117, 63, 65].map(MapId::new).to_vec());
        let (plain, _, free_for_all) = card_places();
        assert_eq!(Rooms::draw(&plain, PRIVATE_CARDS, &mut first), plain.to_vec());
        let mut alone = free_for_all.to_vec();
        alone.sort_unstable();
        assert_eq!(Rooms::draw(&free_for_all, PRIVATE_CARDS, &mut first), alone);
    }

    /// The owner's of 2026-11-15 ("make 3 new stalker maps 3 times as
    /// likely in FFA", "the pick should be first map, then weather"; "the
    /// mode/map picks should come from pools", "no map repeats", "no mode
    /// repeats"): every card is drawn mode first, every mode alike, then a
    /// map of it, every map alike, then its weathers alike, so a map of one
    /// weather (the STALKER maps') comes as often as one of three; no mode
    /// and no map on two cards while the pool has others.
    #[test]
    fn a_card_is_drawn_mode_then_map_then_weather() {
        // A mode's maps, every other level in one weather alone: of the
        // battery maps the odd levels, of the free-for-alls the even ones.
        let of = |mode, alone: u8| {
            let mut ids: Vec<MapId> = Vec::new();
            for map in maps::playable_in(mode) {
                let kept = ids.iter().any(|&id| location(id) == Some(map.place()));
                if map.level % 2 != alone || !kept {
                    ids.push(map.id);
                }
            }
            ids
        };
        let batteries = of(maps::GameMode::Batteries, 1);
        let free_for_alls = of(maps::GameMode::FreeForAll, 0);
        const DRAWS: usize = 9000;
        let mut rng = Rng::new(20_261_115);
        let mut below = |bound: usize| rng.below(bound as u32) as usize;
        // A pool of one mode: its four cards each of its maps alike.
        for ids in [&batteries, &free_for_alls] {
            let mut drawn: HashMap<MapId, usize> = HashMap::new();
            for _ in 0..DRAWS {
                for id in Rooms::draw(ids, PRIVATE_CARDS, &mut below) {
                    *drawn.entry(id).or_default() += 1;
                }
            }
            let mut by_map: BTreeMap<Option<maps::Place>, Vec<usize>> = BTreeMap::new();
            for &id in ids {
                by_map
                    .entry(location(id))
                    .or_default()
                    .push(drawn.get(&id).copied().unwrap_or(0));
            }
            let each = DRAWS * PRIVATE_CARDS / by_map.len();
            for (map, weathers) in &by_map {
                let total: usize = weathers.iter().sum();
                assert!(total.abs_diff(each) * 10 < each, "{map:?}: {total}, not {each}");
                let even = total / weathers.len();
                for &weather in weathers {
                    assert!(weather.abs_diff(even) * 5 < even, "{map:?}: {weathers:?}");
                }
            }
        }
        // Every playable map of the test data, as an open room's pool: four
        // modes on four maps, the first card's mode alike among all of
        // them, Free for All one of them.
        let pool: Vec<MapId> = maps::playable().map(|map| map.id).collect();
        let modes = distinct(pool.iter().map(|&id| mode_of(id)));
        assert!(modes.contains(&Some(maps::GameMode::FreeForAll)) && modes.len() > PRIVATE_CARDS, "{modes:?}");
        let mut by_mode: HashMap<Option<maps::GameMode>, usize> = HashMap::new();
        for _ in 0..DRAWS {
            let cards = Rooms::draw(&pool, PRIVATE_CARDS, &mut below);
            assert_eq!(distinct(cards.iter().map(|&id| location(id))).len(), PRIVATE_CARDS, "{cards:?}");
            assert_eq!(distinct(cards.iter().map(|&id| mode_of(id))).len(), PRIVATE_CARDS, "{cards:?}");
            *by_mode.entry(mode_of(cards[0])).or_default() += 1;
        }
        let each = DRAWS / modes.len();
        for &mode in &modes {
            let count = by_mode.get(&mode).copied().unwrap_or(0);
            assert!(count.abs_diff(each) * 10 < each, "{mode:?}: {count}, not {each}");
        }
    }

    /// The owner's of 2026-11-26 ("Rudnya maps of different versions all
    /// count like a single Rudnya"; players got three Rudnyas to choose
    /// from): the stock, 0.69 and 0.21 Rudnyas (levels 1, 14 and 29, as the
    /// live data has them) are one map on the cards, and so are the
    /// versions of Vostok Radar Station (3, 13, 10) and Chemical Plant (4,
    /// 12, 31): never two of one on the cards while the pool has other maps,
    /// in a pool of exactly four maps too, each version still drawn.
    #[test]
    fn every_version_of_a_map_is_one_map_on_the_cards() {
        use maps::fixtures::{AddedMap, table_of, with_maps};
        let tdm = maps::RuleMode::TeamDeathmatch.number();
        let batteries = maps::RuleMode::Batteries.number();
        let added = |id: u16, level: u8, weather: u8, project: &'static str, mode: u8| AddedMap {
            id: MapId::new(id),
            config: Box::leak(format!("{}.options", project.replace('/', "_")).into_boxed_str()),
            level,
            weather,
            project,
            mode,
            respawn_points: 20,
            containers: if mode == batteries { vec![(0, 0), (1, 1)] } else { Vec::new() },
            srp_build: None,
        };
        let ported = [
            added(400, 14, maps::weather::DAY, "v069d_level_01/day_4", tdm),
            added(401, 14, maps::weather::DAY, "v069d_level_01/day_2", batteries),
            added(402, 29, maps::weather::DAY, "v021d_level_01/day_2", batteries),
            added(403, 29, maps::weather::DAY, "v021d_level_01/day_4", tdm),
            added(404, 29, maps::weather::RAIN, "v021d_level_01/rain_4", tdm),
            added(405, 13, maps::weather::DAY, "v011e_level_03/day_4", tdm),
            added(406, 10, maps::weather::DAY, "v021d_level_03/day_4", tdm),
            added(407, 12, maps::weather::DAY, "v011e_level_04/day_2", batteries),
            added(408, 31, maps::weather::DAY, "v021d_level_04/day_4", tdm),
        ];
        let table = table_of(&with_maps(&ported)).unwrap();
        let map_of = |id: MapId| table.iter().find(|map| map.id == id);
        let place = |id: MapId| map_of(id).map(maps::MapMode::place);
        let (rudnya, vostok, chemical, school) =
            (maps::Place::Level(1), maps::Place::Level(3), maps::Place::Level(4), maps::Place::Level(2));
        for map in &ported {
            let row = map_of(map.id).expect("the port's row");
            assert!(row.is_playable() && row.level == map.level, "{}", map.project);
            assert!([rudnya, vostok, chemical].contains(&row.place()), "{}", map.project);
        }
        let of = |places: &[maps::Place]| -> Vec<MapId> {
            table
                .iter()
                .filter(|map| map.is_playable() && places.contains(&map.place()))
                .map(|map| map.id)
                .collect()
        };
        // Four maps, Rudnya's ids the most of them; then the whole pool.
        let four = of(&[rudnya, vostok, chemical, school]);
        let whole: Vec<MapId> = table.iter().filter(|map| map.is_playable()).map(|map| map.id).collect();
        let ids_of = |at: maps::Place| four.iter().filter(|&&id| place(id) == Some(at)).count();
        assert!([vostok, chemical, school].iter().all(|&other| ids_of(rudnya) > ids_of(other)), "{four:?}");
        let mut rng = Rng::new(20_261_126);
        let mut below = |bound: usize| rng.below(bound as u32) as usize;
        let mut drawn: HashSet<MapId> = HashSet::new();
        for (pool, of_four) in [(&four, true), (&whole, false)] {
            for _ in 0..3000 {
                let cards = Rooms::draw_of(pool, PRIVATE_CARDS, map_of, &mut below);
                assert_eq!(cards.len(), PRIVATE_CARDS);
                let places = distinct(cards.iter().map(|&id| place(id)));
                assert_eq!(places.len(), PRIVATE_CARDS, "{cards:?}: {places:?}");
                if of_four {
                    for each in [rudnya, vostok, chemical, school] {
                        assert!(places.contains(&Some(each)), "{cards:?}: {places:?}");
                    }
                }
                drawn.extend(cards);
            }
        }
        for map in &ported {
            assert!(drawn.contains(&map.id), "{} never drawn", map.project);
        }
    }

    /// A room's vote won by its free-for-all card starts its match on that
    /// free-for-all.
    #[test]
    fn the_free_for_all_card_won_starts_the_free_for_all_match() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let (plain, _, free_for_all) = card_places();
        let pool: Vec<MapId> = plain.iter().chain(&free_for_all).copied().collect();
        let key = rooms
            .create(1, 0, spec(6, None), &pool, &pool, &[], 50, now, &mut first)
            .unwrap();
        rooms.join(2, 0, key, now).unwrap();
        let cards = &rooms.get(key).unwrap().cards;
        let card = cards
            .iter()
            .position(|card| free_for_all.contains(&card.played.map().id))
            .expect("a free-for-all card");
        let won = cards[card];
        rooms.vote(1, card as u8);
        rooms.vote(2, card as u8);
        rooms.tick(now, &mut first, |_| true, no_squads);
        let wait = Duration::from_secs(30);
        assert_eq!(
            rooms.tick(now + rules().vote + wait, &mut first, |_| true, no_squads),
            vec![Due::Start { key, card: won }]
        );
    }

    #[test]
    fn the_rooms_are_capped_but_the_owner_of_one_alone_may_make_another() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let mut keys = 0..;
        let mut next = |_: usize| keys.next().unwrap();
        rooms
            .create(1, 0, spec(8, None), &POOL, &POOL, &[], 1, now, &mut next)
            .unwrap();
        assert_eq!(
            rooms.create(2, 0, spec(8, None), &POOL, &POOL, &[], 1, now, &mut next),
            Err(Refused::TooMany)
        );
        rooms
            .create(1, 0, spec(6, None), &POOL, &POOL, &[], 1, now, &mut next)
            .unwrap();
        assert_eq!(rooms.len(), 1);
    }

    #[test]
    fn a_max_level_keeps_higher_gear_out_and_0_lets_anyone_in() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let capped = Spec {
            door: Door::Open { max_level: 5 },
            ..spec(8, None)
        };
        // Not under its maker's own equipment level.
        assert_eq!(
            rooms.create(1, 6, capped, &POOL, &POOL, &[], 50, now, &mut first),
            Err(Refused::GearTooHigh)
        );
        let key = rooms
            .create(1, 5, capped, &POOL, &POOL, &[], 50, now, &mut first)
            .unwrap();
        assert_eq!(rooms.join(2, 6, key, now), Err(Refused::GearTooHigh));
        assert!(rooms.open_rooms(2, 6, 1).next().is_none());
        assert_eq!(rooms.join(2, 5, key, now), Ok(()));
        let any = room_of(&mut rooms, 3, 8, None, now);
        assert_eq!(rooms.join(4, 15, any, now), Ok(()));
    }

    /// A private room has no max level (the owner's of 2026-10-26): its
    /// PIN lets in the highest equipment and the lowest, its queue too, and
    /// its members always fit; Play never takes anyone into it.
    #[test]
    fn a_private_room_lets_in_any_equipment() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = rooms
            .create(
                1,
                15,
                spec(8, Some(42)),
                &POOL,
                &POOL,
                &[],
                50,
                now,
                &mut first,
            )
            .unwrap();
        let room = rooms.get(key).unwrap();
        assert!(room.lets_in(15) && room.lets_in(0));
        assert_eq!(room.max_level(), 0);
        rooms.give_pin(2, 42, now);
        assert_eq!(rooms.join(2, 15, key, now), Ok(()));
        rooms.give_pin(3, 42, now);
        assert_eq!(rooms.join(3, 0, key, now), Ok(()));
        assert_eq!(rooms.get(key).unwrap().members, [1, 2, 3]);
        rooms.give_pin(4, 42, now);
        assert_eq!(rooms.enqueue(4, 15, key, now), Ok(1));
        assert!(rooms.open_rooms(5, 0, 1).next().is_none());
    }

    #[test]
    fn a_tie_is_drawn_and_no_vote_is_a_draw_of_all() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = room_of(&mut rooms, 1, 6, None, now);
        rooms.join(2, 0, key, now).unwrap();
        rooms.tick(now, &mut first, |_| true, no_squads);
        let cards = rooms.get(key).unwrap().cards.clone();
        let mut last = |bound: usize| bound - 1;
        assert_eq!(rooms.get(key).unwrap().winner(&mut last), cards.last().copied());
        rooms.vote(1, 0);
        rooms.vote(2, 1);
        assert_eq!(rooms.get(key).unwrap().winner(&mut last), Some(cards[1]));
        assert_eq!(rooms.get(key).unwrap().winner(&mut first), Some(cards[0]));
    }

    #[test]
    fn the_sides_keep_squads_together_and_even() {
        let parties = vec![
            party(&[1, 2, 3], 1000),
            party(&[4], 2000),
            party(&[5], 500),
            party(&[6], 1000),
            party(&[7], 1000),
        ];
        let [a, b] = sides(&parties, 6, KD, 0);
        assert!(a.len().abs_diff(b.len()) <= 1);
        let together = |side: &Vec<u32>| [1, 2, 3].iter().all(|m| side.contains(m));
        assert!(together(&a) || together(&b));
        assert_eq!(a.len() + b.len(), 7);
        // A squad larger than a side is split.
        let eight: Vec<u32> = (1..=8).collect();
        let [a, b] = sides(&[party(&eight, 1000)], 6, KD, 0);
        assert_eq!((a.len(), b.len()), (6, 2));
        // Two squads of 5 and one of 2 in a 6 v 6: the 2 are split, not left out.
        let [a, b] = sides(
            &[
                party(&[1, 2, 3, 4, 5], 1000),
                party(&[6, 7, 8, 9, 10], 1000),
                party(&[11, 12], 1000),
            ],
            6,
            KD,
            0,
        );
        assert_eq!((a.len(), b.len()), (6, 6));
    }

    #[test]
    fn the_sides_count_alike_and_an_odd_count_puts_the_stronger_on_the_side_of_fewer() {
        // Five alone, two of them of K/D 1.5, the others 1, a player 1:
        // the two strong ones are the two.
        let parties: Vec<Party> = [1000, 1000, 1500, 1000, 1500]
            .into_iter()
            .enumerate()
            .map(|(index, kd)| party(&[index as u32 + 1], kd))
            .collect();
        let [a, b] = sides(&parties, 8, KD, 0);
        let (mut fewer, more) = if a.len() < b.len() { (a, b) } else { (b, a) };
        fewer.sort_unstable();
        assert_eq!((fewer, more.len()), (vec![3, 5], 3));
        // Four alone: two a side, the strong ones apart.
        let [a, b] = sides(&parties[1..], 8, KD, 0);
        assert_eq!((a.len(), b.len()), (2, 2));
        assert!(a.contains(&3) != a.contains(&5));
    }

    /// An average player's strength, one a player.
    const KD: Strength = level_stats::DEFAULT_KD;

    /// A party whose members are each of strength `milli` thousandths.
    fn party(members: &[u32], milli: i64) -> Party {
        Party::new(
            members
                .iter()
                .map(|&member| (member, Strength::from_milli(milli)))
                .collect(),
        )
    }

    /// What a side of [`sides`] counts, of these members' strengths.
    fn strength_of(side: &[u32], strengths: &[(u32, i64)]) -> i64 {
        side.iter()
            .map(|member| strengths.iter().find(|(each, _)| each == member).unwrap().1)
            .sum()
    }

    /// The owner's of 2026-11-01, "k/d equalizer": players that can be
    /// split even are, whatever the seed, when no other way is near.
    #[test]
    fn the_sides_are_as_even_as_they_can_be() {
        // 24 in all: 12 a side, the two strongest apart (every other way
        // is 6 or more apart, past twice what the noise can move: 1.2).
        let strengths = [
            (1, 7000),
            (2, 1000),
            (3, 4000),
            (4, 7000),
            (5, 1000),
            (6, 4000),
        ];
        let parties: Vec<Party> = strengths.iter().map(|&(id, s)| party(&[id], s)).collect();
        for seed in 0..50 {
            let [a, b] = sides(&parties, 8, KD, seed);
            assert_eq!((a.len(), b.len()), (3, 3));
            assert_eq!(
                (strength_of(&a, &strengths), strength_of(&b, &strengths)),
                (12000, 12000)
            );
            assert!(a.contains(&1) != a.contains(&4));
        }
        // Eight players of 1 and two of 5 in a 5 v 5: one 5 a side.
        let mut strengths: Vec<(u32, i64)> = (1..=8).map(|id| (id, 1000)).collect();
        strengths.extend([(9, 5000), (10, 5000)]);
        let parties: Vec<Party> = strengths.iter().map(|&(id, s)| party(&[id], s)).collect();
        for seed in 0..50 {
            let [a, b] = sides(&parties, 5, KD, seed);
            assert_eq!((a.len(), b.len()), (5, 5));
            assert!(a.contains(&9) != a.contains(&10));
            assert_eq!(strength_of(&a, &strengths), strength_of(&b, &strengths));
        }
    }

    /// The owner's of 2026-11-01: a squad's members count 1.3 times, and
    /// the sides are made even with that.
    #[test]
    fn a_squad_counts_one_and_three_tenths() {
        let squad = party(&[1, 2], 1000);
        assert_eq!(squad.strength(), Strength::from_milli(2600));
        assert_eq!(party(&[3], 1000).strength(), Strength::from_milli(1000));
        // A squad of two of 5 (13) and four alone (0.5, 3.5, 5, 6) in a
        // 3 v 3: the squad's third is the one of 0.5 (13.5 against 14.5).
        // Without the 1.3 (10) it would be the one of 3.5 (13.5 against
        // 11.5, where 0.5 makes 10.5 against 14.5).
        let alone = [(3, 500), (4, 3500), (5, 5000), (6, 6000)];
        let mut parties = vec![party(&[1, 2], 5000)];
        parties.extend(alone.iter().map(|&(id, s)| party(&[id], s)));
        for seed in 0..50 {
            let [a, b] = sides(&parties, 3, KD, seed);
            let mut with_squad = if a.contains(&1) { a } else { b };
            with_squad.sort_unstable();
            assert_eq!(with_squad, [1, 2, 3]);
        }
    }

    /// The owner's of 2026-11-09: "strong people being split always
    /// evenly", before the sides count alike. The two strongest (2.2 and
    /// 2.1) with a player of 0 would count exactly as the other three; they
    /// are apart, whatever the seed.
    #[test]
    fn the_strongest_are_apart_though_together_would_count_alike() {
        let strengths = [
            (1, 2200),
            (2, 2100),
            (3, 0),
            (4, 1400),
            (5, 1500),
            (6, 1400),
        ];
        let parties: Vec<Party> = strengths.iter().map(|&(id, s)| party(&[id], s)).collect();
        for seed in 0..50 {
            let [a, b] = sides(&parties, 3, KD, seed);
            assert_eq!((a.len(), b.len()), (3, 3));
            assert!(a.contains(&1) != a.contains(&2), "{a:?} {b:?}");
        }
    }

    /// Of any room of players alone, at every rank of the strong (ties one
    /// rank) a side is at most one strong player ahead; and a squad of two
    /// strong with two strong alone has both of them against it, wherever
    /// they rank.
    #[test]
    fn the_strong_are_dealt_evenly() {
        let mut state = 0x9e37_79b9_u32;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state
        };
        for _ in 0..200 {
            let players = 2 + next() % 19;
            let strengths: Vec<(u32, Strength)> = (1..=players)
                .map(|id| (id, Strength::from_milli(i64::from(300 + next() % 3700))))
                .collect();
            let parties: Vec<Party> = strengths
                .iter()
                .map(|&each| Party::new(vec![each]))
                .collect();
            let size = players.div_ceil(2) as usize;
            let [a, _] = sides(&parties, size, KD, next());
            let mut strong: Vec<(u32, Strength)> = strengths
                .iter()
                .copied()
                .filter(|&(_, each)| each >= level_stats::STRONG)
                .collect();
            strong.sort_by_key(|&(_, each)| std::cmp::Reverse(each));
            let mut ahead = 0_i64;
            for (rank, &(id, each)) in strong.iter().enumerate() {
                ahead += if a.contains(&id) { 1 } else { -1 };
                if strong.get(rank + 1).is_none_or(|&(_, next)| next < each) {
                    assert!(ahead.abs() <= 1, "{strong:?} side {a:?}");
                }
            }
        }
        // A squad of 3 and 2.5 (3.9 and 3.25 in it), two strong alone (2.8,
        // 2.2) and four of 1 in a 4 v 4: both strong alone against it.
        let mut parties = vec![Party::new(vec![
            (1, Strength::from_milli(3000)),
            (2, Strength::from_milli(2500)),
        ])];
        parties.extend(
            [
                (3, 2800),
                (4, 2200),
                (5, 1000),
                (6, 1000),
                (7, 1000),
                (8, 1000),
            ]
            .map(|(id, s)| party(&[id], s)),
        );
        for seed in 0..50 {
            let [a, b] = sides(&parties, 4, KD, seed);
            let (squad, other) = if a.contains(&1) { (a, b) } else { (b, a) };
            assert!(
                other.contains(&3) && other.contains(&4),
                "{squad:?} {other:?}"
            );
        }
        // The review of #1567: the squad's two strong (2.6 and 2.47 in it)
        // below two strong alone (4 and 3.8). Three against one keeps the top
        // two apart, but the strong count comes before the ranks: two a side,
        // the two alone together against the squad, whatever the seed.
        let mut parties = vec![Party::new(vec![
            (1, Strength::from_milli(2000)),
            (2, Strength::from_milli(1900)),
        ])];
        parties.extend(
            [
                (3, 4000),
                (4, 3800),
                (5, 0),
                (6, 1750),
                (7, 1750),
                (8, 1750),
            ]
            .map(|(id, s)| party(&[id], s)),
        );
        for seed in 0..200 {
            let [a, b] = sides(&parties, 4, KD, seed);
            let (squad, other) = if a.contains(&1) { (a, b) } else { (b, a) };
            assert!(
                other.contains(&3) && other.contains(&4),
                "seed {seed}: {squad:?} {other:?}"
            );
        }
        // The second review of #1567: a squad of two strong (2.6, 2.47) and
        // three strong alone (3.7, 3.3, 2.3) in a 3 v 2. Three against two
        // either way: the two strongest apart, the squad with the 3.3.
        let mut parties = vec![Party::new(vec![
            (1, Strength::from_milli(2000)),
            (2, Strength::from_milli(1900)),
        ])];
        parties.extend([(3, 3700), (4, 3300), (5, 2300)].map(|(id, s)| party(&[id], s)));
        for seed in 0..200 {
            let [a, b] = sides(&parties, 3, KD, seed);
            assert!(a.contains(&3) != a.contains(&4), "seed {seed}: {a:?} {b:?}");
        }
    }

    /// The owner's of 2026-11-01, "we can add small noise": players alike
    /// are put apart otherwise by each seed, so the same players do not
    /// always play together; the same seed always makes the same sides.
    #[test]
    fn the_noise_varies_the_sides_and_a_seed_always_makes_the_same() {
        let parties: Vec<Party> = (1..=8).map(|id| party(&[id], 1000)).collect();
        let drawn: HashSet<[Vec<u32>; 2]> = (0..40)
            .map(|seed| {
                let made = sides(&parties, 4, KD, seed);
                assert_eq!(made, sides(&parties, 4, KD, seed));
                assert_eq!((made[0].len(), made[1].len()), (4, 4));
                made
            })
            .collect();
        assert!(drawn.len() > 5, "{drawn:?}");
    }

    /// A squad is never split while the sizes let it be whole, whatever
    /// the strengths and the seed; and the same parties and seed always
    /// make the same sides.
    #[test]
    fn squads_are_never_split_and_a_seed_always_makes_the_same_sides() {
        let mut state = 0x2545_f491_u32;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state
        };
        for _ in 0..200 {
            let players = 4 + next() % 17;
            let mut parties = Vec::new();
            let mut id = 1;
            while id <= players {
                let squad = id < players && next() % 3 == 0;
                let members: Vec<(u32, Strength)> = (id..id + 1 + u32::from(squad))
                    .map(|member| (member, Strength::from_milli(i64::from(next() % 4000))))
                    .collect();
                id += members.len() as u32;
                parties.push(Party::new(members));
            }
            // A place a side more than half: five pairs are 6 v 4.
            let size = players.div_ceil(2) as usize + 1;
            let seed = next();
            let made = sides(&parties, size, KD, seed);
            assert_eq!(made, sides(&parties, size, KD, seed));
            assert_eq!(made[0].len() + made[1].len(), players as usize);
            assert!(made[0].len().abs_diff(made[1].len()) <= 2, "{made:?}");
            for party in parties.iter().filter(|party| party.is_squad()) {
                let on = |side: &Vec<u32>| party.members().all(|m| side.contains(&m));
                assert!(on(&made[0]) || on(&made[1]), "{made:?} split {party:?}");
            }
        }
    }

    /// A room's chat keeps the last lines said in it and in its matches,
    /// together and in order, and goes with it: a room made later under the
    /// same key starts with none.
    #[test]
    fn a_rooms_chat_keeps_its_last_lines_and_goes_with_the_room() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = room_of(&mut rooms, 1, 6, None, now);
        let line = |said: Said, i: usize| ChatLine {
            said,
            at: now,
            from: 1,
            name: "Alice".to_owned(),
            tag: String::new(),
            body: format!("line {i}"),
        };
        rooms.say(key, line(Said::InRoom, 0));
        rooms.say(key, line(Said::InMatch(7), 0));
        rooms.say(key, line(Said::InRoom, 1));
        let chat = &rooms.get(key).unwrap().chat;
        assert_eq!(
            chat.iter().cloned().collect::<Vec<_>>(),
            [line(Said::InRoom, 0), line(Said::InMatch(7), 0), line(Said::InRoom, 1)]
        );
        // A busy match: the oldest lines go, whoever said them where.
        for i in 0..CHAT_KEPT {
            rooms.say(key, line(Said::InMatch(8), i));
        }
        let chat = &rooms.get(key).unwrap().chat;
        assert_eq!(chat.len(), CHAT_KEPT);
        assert_eq!(chat.front(), Some(&line(Said::InMatch(8), 0)));
        assert_eq!(chat.back(), Some(&line(Said::InMatch(8), CHAT_KEPT - 1)));
        // Nobody left: the room and its chat are gone; a line for it is
        // dropped.
        rooms.leave(1);
        rooms.say(key, line(Said::InRoom, 0));
        assert!(rooms.get(key).is_none());
        let again = room_of(&mut rooms, 2, 6, None, now);
        assert!(rooms.get(again).unwrap().chat.is_empty());
    }

    /// A pair joins whole or not at all; the mate comes right after the one
    /// who joined; a mate the room does not let in stays where it is.
    #[test]
    fn a_pair_joins_together_or_not_at_all() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = room_of(&mut rooms, 1, 6, None, now);
        for account in 2..=11 {
            rooms.join(account, 0, key, now).unwrap();
        }
        // One place left: the pair is refused, nobody of it moves.
        let other = room_of(&mut rooms, 20, 6, None, now);
        rooms.join(21, 0, other, now).unwrap();
        assert_eq!(
            rooms.join_with(20, 0, Some((21, 0)), key, now),
            Err(Refused::Full)
        );
        assert_eq!(rooms.key_of(20), Some(other));
        assert_eq!(rooms.key_of(21), Some(other));
        // A place frees: both come, together in the list, out of their room.
        rooms.leave(5);
        rooms.join_with(20, 0, Some((21, 0)), key, now).unwrap();
        let members = &rooms.get(key).unwrap().members;
        assert_eq!(members.len(), 12);
        assert_eq!(&members[members.len() - 2..], &[20, 21]);
        assert!(rooms.get(other).is_none());
        // A mate in the room already: the other comes beside it.
        rooms.leave(20);
        rooms.leave(2);
        rooms.join_with(20, 0, Some((21, 0)), key, now).unwrap();
        let members = &rooms.get(key).unwrap().members;
        let at = members.iter().position(|member| *member == 21).unwrap();
        assert_eq!(members[at + 1], 20);
        // A mate over the max level stays where it is; the other comes.
        let capped = rooms
            .create(
                40,
                3,
                Spec {
                    door: Door::Open { max_level: 5 },
                    ..spec(6, None)
                },
                &POOL,
                &POOL,
                &[],
                50,
                now,
                &mut first,
            )
            .unwrap();
        rooms.join_with(42, 3, Some((43, 6)), capped, now).unwrap();
        assert_eq!(rooms.key_of(42), Some(capped));
        assert_eq!(rooms.key_of(43), None);
        assert_eq!(
            rooms
                .open_rooms(50, 0, 2)
                .map(|room| room.key)
                .collect::<Vec<_>>(),
            [capped]
        );
    }

    /// In a private room the mate comes on its mate's team, while that team
    /// has a place.
    #[test]
    fn a_pair_comes_on_one_team_of_a_private_room() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = room_of(&mut rooms, 1, 6, Some(1234), now);
        rooms.give_pin(2, 1234, now);
        rooms.join(2, 0, key, now).unwrap();
        // Teams 1 v 1: the pair goes on one of them, not one on each.
        rooms.give_pin(3, 1234, now);
        rooms.join_with(3, 0, Some((4, 0)), key, now).unwrap();
        let room = rooms.get(key).unwrap();
        assert_eq!(room.sides.get(&3), room.sides.get(&4));
        assert_eq!(room.arranged().map(|side| side.len()), [3, 1]);
    }

    /// A pair in a queue goes in at two free places, together; one alone
    /// behind it takes a single place, the pair keeping its places.
    #[test]
    fn a_queued_pair_waits_for_two_places() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = room_of(&mut rooms, 1, 6, None, now);
        for account in 2..=12 {
            rooms.join(account, 0, key, now).unwrap();
        }
        // The commander queues for both: one place, its own.
        assert_eq!(
            rooms.enqueue_party(30, 0, Some((31, 0)), key, now, QueueChoice::Chosen),
            Ok(1)
        );
        assert_eq!(rooms.enqueue(32, 0, key, now), Ok(2));
        let pair = Waiting::Pair {
            commander: 30,
            mate: 31,
        };
        assert_eq!(rooms.waiting_of(31), Some(pair));
        assert_eq!(rooms.queue_place(31), Some((key, 1)));
        assert_eq!(rooms.queue_len(key), 2);
        let both = |waiting: Waiting| Some((waiting, None));
        // One place: not the pair, the one alone behind it.
        rooms.leave(12);
        assert_eq!(
            rooms.take_from_queue(key, &both),
            Some((Waiting::One(32), QueueChoice::Chosen))
        );
        assert!(rooms.admit(32, key, None));
        assert_eq!(rooms.queue_place(30), Some((key, 1)));
        // Two places: the pair, together.
        rooms.leave(32);
        rooms.leave(11);
        assert_eq!(
            rooms.take_from_queue(key, &both),
            Some((pair, QueueChoice::Chosen))
        );
        assert_eq!(rooms.queued_total(), 0);
        // A mate that may not come now: its commander goes alone, the
        // entry used up.
        rooms
            .enqueue_party(30, 0, Some((31, 0)), key, now, QueueChoice::Chosen)
            .unwrap();
        assert_eq!(
            rooms.take_from_queue(key, &|_| Some((Waiting::One(30), None))),
            Some((Waiting::One(30), QueueChoice::Chosen))
        );
        assert_eq!(rooms.queue_place(31), None);
        // The mate leaving the queue leaves its commander's place to it.
        rooms
            .enqueue_party(30, 0, Some((31, 0)), key, now, QueueChoice::Chosen)
            .unwrap();
        rooms.dequeue(31);
        assert_eq!(rooms.waiting_of(30), Some(Waiting::One(30)));
        // The commander leaving it takes both out.
        rooms
            .enqueue_party(30, 0, Some((31, 0)), key, now, QueueChoice::Chosen)
            .unwrap();
        rooms.dequeue(30);
        assert_eq!((rooms.queue_place(30), rooms.queue_place(31)), (None, None));
    }

    /// A private room's teams: a pair needs two places on one team, one
    /// whose mate is in needs one on its mate's team; one place on each
    /// team is no place for a pair, which waits in the queue (on its PIN)
    /// and comes in when one team has two.
    #[test]
    fn a_pair_needs_two_places_on_one_team_of_a_private_room() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = room_of(&mut rooms, 1, 6, Some(1234), now);
        for account in 2..=18 {
            rooms.give_pin(account, 1234, now);
            rooms.join(account, 0, key, now).unwrap();
        }
        // 9 v 9: one place on each team.
        assert_eq!(
            rooms.get(key).unwrap().arranged().map(|side| side.len()),
            [9, 9]
        );
        rooms.give_pin(30, 1234, now);
        assert_eq!(
            rooms.join_with(30, 0, Some((31, 0)), key, now),
            Err(Refused::Full)
        );
        assert_eq!((rooms.key_of(30), rooms.key_of(31)), (None, None));
        // The PIN is still there for the queue: both wait in it.
        assert_eq!(
            rooms.enqueue_party(30, 0, Some((31, 0)), key, now, QueueChoice::Chosen),
            Ok(1)
        );
        assert_eq!(rooms.queue_place(31), Some((key, 1)));
        let both = |waiting: Waiting| Some((waiting, None));
        assert!(rooms.take_from_queue(key, &both).is_none());
        // A member of team 2 leaves: two places on it, the pair comes there.
        let team_2 = rooms.get(key).unwrap().arranged()[1][0];
        rooms.leave(team_2);
        let (party, _) = rooms.take_from_queue(key, &both).unwrap();
        assert!(rooms.admit_party(&party.accounts(), key, None));
        let room = rooms.get(key).unwrap();
        assert_eq!((room.sides[&30], room.sides[&31]), (1, 1));
        // 9 v 10: one whose mate is on the full team has no place, one
        // alone has the one left, a pair none.
        assert!(!room.has_places(1, Some(30)));
        assert!(room.has_places(1, None));
        assert!(!room.has_places(2, None));
    }

    /// A private room made with bots keeps only the bots' maps of its pool
    /// and fills each team with them to the size its maker chose, one Play vs
    /// Bots offers; no other room has any.
    #[test]
    fn a_room_with_bots_keeps_their_maps_and_fills_its_teams() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let with_bots = Spec {
            door: Door::Private {
                pin: Some(42),
                players: BOTS,
            },
            ..spec(8, None)
        };
        let key = rooms
            .create(
                1,
                0,
                with_bots,
                &POOL,
                &POOL,
                &[MapId::new(61), MapId::new(117)],
                50,
                now,
                &mut first,
            )
            .unwrap();
        let room = rooms.get(key).unwrap();
        assert!(room.with_bots());
        assert_eq!(room.pool, [MapId::new(61), MapId::new(117)]);
        assert_eq!(room.spec.size, 8);
        let bots_for = |room: &Room, seated| room.bot_fill(plain_map(MapId::new(61))).map(|fill| fill.bots_to_start(seated));
        assert_eq!(bots_for(room, [1, 0]), Some(BotSeats::Teams([7, 8])));
        assert_eq!(bots_for(room, [8, 3]), Some(BotSeats::Teams([0, 5])));
        // 6 v 6 too; a size Play vs Bots does not offer (10 v 10 since 2026-12-23): no room.
        let six = Spec { size: 6, ..with_bots };
        let key = rooms.create(4, 0, six, &POOL, &POOL, &[MapId::new(61)], 50, now, &mut first).unwrap();
        assert_eq!(bots_for(rooms.get(key).unwrap(), [1, 0]), Some(BotSeats::Teams([5, 6])));
        for size in [7, 10] {
            let made = Spec { size, ..with_bots };
            assert_eq!(
                rooms.create(5, 0, made, &POOL, &POOL, &[MapId::new(61)], 50, now, &mut first),
                Err(Refused::Bad),
                "{size} v {size}"
            );
        }
        // None of the bots' maps in its pool: no room.
        assert_eq!(
            rooms.create(2, 0, with_bots, &POOL, &[MapId::new(63)], &[MapId::new(61)], 50, now, &mut first),
            Err(Refused::Bad)
        );
        let plain = room_of(&mut rooms, 3, 8, Some(42), now);
        assert_eq!(bots_for(rooms.get(plain).unwrap(), [1, 0]), None);
    }

    /// A plain free-for-all's card on `row`.
    fn alone_on(row: Row) -> Card {
        let map = maps::playable_in(maps::GameMode::FreeForAll).next().expect("a free-for-all");
        Card { row, ..plain_map(map.id) }
    }

    /// Where every player is alone the bots fill the match to Free for All's own size, in a public room and in one made
    /// with bots of any size a side; members past it play with no bot. Two teams are filled as before.
    #[test]
    fn a_free_for_all_card_is_filled_to_its_own_size_in_every_room_with_bots() {
        let now = Instant::now();
        let default = usize::from(rules().pvb.ffa.as_ref().expect("the test data's sizes").default());
        let mut rooms = Rooms::default();
        let mut keys = vec![(rooms.stand_level(15, POOL.to_vec(), POOL.to_vec(), &mut first).unwrap(), Row::Bots, 16)];
        for (owner, size) in [(1, 6), (2, 8)] {
            let door = Door::Private { pin: None, players: BOTS };
            let made = Spec { door, ..spec(size, None) };
            let key = rooms.create(owner, 0, made, &POOL, &POOL, &POOL, 50, now, &mut first).unwrap();
            keys.push((key, Row::Room, 2 * usize::from(size)));
        }
        for (key, row, capacity) in keys {
            let card = alone_on(row);
            let room = rooms.rooms.get_mut(&key).unwrap();
            let fill = room.bot_fill(card).expect("a fill");
            assert_eq!(fill, BotFill::Own(OwnFill { start_in_all: default, cap_in_all: capacity }));
            assert_eq!(fill.bots_to_start([2, 1]), BotSeats::Own(default - 3));
            for members in [1, 3, default, capacity] {
                room.members = (1..=members as u32).collect();
                assert_eq!(room.bots_beside(card), default.saturating_sub(members), "{members} of {capacity}");
            }
        }
        // Players alone: no bots.
        let humans = room_of(&mut rooms, 9, 8, Some(42), now);
        assert_eq!(rooms.get(humans).unwrap().bot_fill(alone_on(Row::Room)), None);
    }

    /// A public room whose vote leads to a free-for-all with bots holds its bots' places in the match's list as a team
    /// card's does; of a tie of the two, the most either starts with.
    #[test]
    fn a_vote_for_a_free_for_all_with_bots_holds_their_places() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let key = rooms.stand_level(15, POOL.to_vec(), POOL.to_vec(), &mut first).unwrap();
        for account in 1..=2 {
            rooms.join(account, 0, key, now).unwrap();
        }
        let room = rooms.rooms.get_mut(&key).unwrap();
        room.cards[0] = alone_on(Row::Bots);
        assert_eq!((room.bots_to_start(), room.shown()), (0, None), "no vote yet");
        assert!(rooms.vote(1, 0));
        let room = rooms.get(key).unwrap();
        assert_eq!((room.bots_to_start(), room.free_places()), (8, 10));
        assert_eq!(room.shown(), Some(alone_on(Row::Bots)));
        assert!(room.cards[1].bots());
        assert!(rooms.vote(2, 1));
        let room = rooms.get(key).unwrap();
        assert_eq!((room.bots_to_start(), room.shown()), (14, None));
    }

    /// The bots of the match being played make room by one rule in every room: two teams at the room's size from start to
    /// end, and where every player is alone by its own size.
    #[test]
    fn a_match_with_bots_makes_room_by_its_rooms_fill_while_it_is_played() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        let level = rooms.stand_level(15, POOL.to_vec(), POOL.to_vec(), &mut first).unwrap();
        let door = |players| Door::Private { pin: Some(42), players };
        let private = |rooms: &mut Rooms, owner, size, players| {
            let made = Spec { door: door(players), ..spec(size, None) };
            rooms.create(owner, 0, made, &POOL, &POOL, &POOL, 50, now, &mut first).unwrap()
        };
        let six = private(&mut rooms, 1, 6, BOTS);
        let eight = private(&mut rooms, 2, 8, BOTS);
        let humans = private(&mut rooms, 3, 8, PrivatePlayers::Humans);
        let sized = |a_side| Some(TeamFill { a_side });
        for (key, row, teams, bots) in [
            (level, Row::Bots, sized(level_size().into()), true),
            (level, Row::Room, None, false),
            (six, Row::Room, sized(6), true),
            (eight, Row::Room, sized(8), true),
            (humans, Row::Room, None, false),
        ] {
            assert_eq!(rooms.get(key).unwrap().bot_fill_played(), None, "{row:?}: no match yet");
            for (card, own) in [(Card { row, ..plain_map(POOL[0]) }, false), (alone_on(row), true)] {
                rooms.started(key, 7, card, &[1], now);
                let fill = rooms.get(key).unwrap().bot_fill_played();
                if own {
                    assert_eq!(matches!(fill, Some(BotFill::Own(_))), bots, "{card:?}");
                    assert_eq!(fill.is_some(), bots, "{card:?}");
                } else {
                    assert_eq!(fill, teams.map(BotFill::Teams), "{card:?}");
                }
                // Its match over, the card is the last one played and no match to go into.
                assert_eq!(rooms.match_over(7), Some(key));
                let room = rooms.get(key).unwrap();
                assert_eq!((room.last, room.bot_fill_played()), (Some(card), None), "{card:?}");
            }
        }
    }

    /// A private room whose match has given its 20 places has none to play in, though whoever comes is let in for the next
    /// match. 6 v 6 with bots takes 8 newcomers, 8 v 8 4; a member who waits outside the match holds a place of it.
    #[test]
    fn a_private_rooms_places_to_play_are_those_left_in_its_match() {
        let now = Instant::now();
        let mut rooms = Rooms::default();
        for (owner, size, newcomers) in [(1, 6, 8), (2, 8, 4)] {
            let door = Door::Private { pin: Some(42), players: BOTS };
            let made = Spec { door, ..spec(size, None) };
            let key = rooms.create(owner, 0, made, &POOL, &POOL, &POOL, 50, now, &mut first).unwrap();
            let seats = 2 * usize::from(size) - 1;
            let places = |rooms: &Rooms| {
                let room = rooms.get(key).unwrap();
                (room.places_to_play(), room.free_places())
            };
            // Before the match a comer takes a bot's place.
            assert_eq!(places(&rooms), (seats, seats));
            rooms.started_with_bots(key, 7, plain_map(POOL[0]), &[owner], seats, now);
            assert_eq!(places(&rooms), (newcomers, seats), "{size} v {size}");
            for n in 0..newcomers {
                let account = 100 * owner + n as u32;
                rooms.give_pin(account, 42, now);
                rooms.join(account, 0, key, now).unwrap();
                let left = (newcomers - n - 1, seats - n - 1);
                assert_eq!(places(&rooms), left, "{size} v {size}: one waits to go in");
                let team = rooms.get(key).unwrap().sides[&account];
                rooms.seated_late(key, account, team);
                assert_eq!(places(&rooms), left, "{size} v {size}: it is in");
            }
            // One leaves its room and match: its place is used, its seat is free.
            rooms.leave(100 * owner);
            let seats = seats - newcomers + 1;
            assert_eq!(places(&rooms), (0, seats));
            assert_eq!(rooms.match_over(7), Some(key));
            assert_eq!(places(&rooms), (seats, seats));
        }
    }
}
