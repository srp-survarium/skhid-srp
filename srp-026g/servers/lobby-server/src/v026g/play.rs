//! Play: making a match, and coming back from it.
//!
//! A PvP match is a room's (`rooms`, the owner's of 2026-10-17: the queue,
//! its level search and the late joins it scored went with it). Play with
//! nothing else chosen goes into a room; Play after a choice of a match
//! against the server's bots ("Player vs Bots", `pvb`) makes that match at
//! once, with the player alone against the bots, or is refused. Two clan
//! teams that wait meet in a match of their own (`clans`).
//!
//! The match itself is the match server's: the lobby hands it the roster
//! through [`MatchHost`] and sends each player where the ticket says
//! (0x82). A running room match takes a late joiner on the side with fewer
//! players, then the side it played on before, then the one that counts
//! for less (`rooms`, `policy::place_joiner`) until its end.
//!
//! Each minute of a match being played the log has what its sides count for
//! and the chance that gives team 0 ([`Core::log_predictions`]): what the
//! numbers of the rule are fitted from.
//!
//! 0x82 is not ordered against the client states (0x85) sent before it
//! (transport.md §4.1), and a 0x85 "in the queue" read after it would take
//! the client's match id away again (`lobby.md` §2.4). So a 0x82 goes only
//! once the client state sent just before it ("match found") is acked: the
//! ordered channel delivers in order, so every earlier state is then read.

use std::cmp::Ordering;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs};
use std::time::{Duration, Instant};

use udp_transport::relay::Peer;

use session::matchmaking_policy::{self as policy, BotRefill, BotSeats, LateRule, Worth};
use session::v026g::level_stats;
use session::v026g::match_kind::{BotsFrom, MatchKind};
use session::v026g::pvb::MatchBots;
use session::v026g::{Account, matchmaking, quests, rules, wire};
use session::{Level, LockExt, MAX_PLAYERS_PER_MATCH, QueuePool, QueueState, Strength};
use survarium::v026g::equipment_level::EquipmentLevel;
use survarium::v026g::faces::{Face, Faces};
use survarium::v026g::loadouts::{self, BotEquipment, BotRole, BotTier};
use survarium::v026g::lobby::requests::id;
use survarium::v026g::lobby::rooms::RoomSize;
use survarium::v026g::lobby::{self, ClientState, limits};
use survarium::v026g::maps;
use survarium::v026g::twist::Played;
use survarium::v026g::match_msgs::static_info::{
    KIT_NOT_LOADED, MatchItem, MatchKit, MatchProfile, Upgrade,
};

use super::core::{Core, Who};
use super::pvb::Choice;
use super::rooms::{RoomBots, RoomKind, RoomLaunch};

/// A match seated (a room's, a clan match, one against bots) is made at the
/// match server by the first of its players the lobby looks at; one not
/// made after this long has none.
const UNMADE_MATCH: Duration = Duration::from_secs(10);

/// How often the log has what the sides of a match being played count for.
const PREDICTION_EVERY: Duration = Duration::from_secs(60);

/// The seconds a step of the client's search screen takes (0x85 "in the
/// queue"; the game draws nothing of it with 0). Only a clan team's wait
/// shows that screen now.
pub(super) const SEARCH_STEP: std::num::NonZeroU16 = std::num::NonZeroU16::new(4).unwrap();

/// The game's text for a Play with a kit that is none of the account's, or
/// one it may not use.
const PLAY_KIT: &str = "st_profile_check_failed";

/// The match server, as the lobby needs it. `servers/srp` gives the lobby
/// an adapter over the match server's registry.
pub trait MatchHost: Send + Sync {
    /// Make a match for this roster. The error is for the log; the players
    /// go back to the lobby.
    fn create(&self, setup: MatchSetup) -> Result<MatchTicket, String>;
    /// Atomically reserve an entire party; false leaves it in the lobby.
    fn join_running(&self, _match_id: u32, _players: Vec<MatchPlayer>) -> bool {
        false
    }
    /// The server's bots the match asks for now, by side; `None`: it takes nobody now.
    fn wanted_bots(&self, _match_id: u32, _now: Instant) -> Option<policy::BotSeats> {
        None
    }
    /// Give the match one of the server's bots it asks for ([`Self::wanted_bots`]): `bot`'s place is added after its last.
    /// False leaves the match as it was.
    fn add_bot(&self, _match_id: u32, _bot: MatchPlayer) -> bool {
        false
    }
    /// Whether the match takes a late joiner now: in play and to its end,
    /// with no earlier joiner still on its way in.
    fn admits(&self, _match_id: u32, _now: Instant) -> bool {
        false
    }
    /// Why the match takes no late joiner now, when it says: what a room's
    /// waiting member is told. `None` when it takes one, or does not say.
    fn closed(&self, _match_id: u32, _now: Instant) -> Option<policy::Closed> {
        None
    }
    /// How the match stands now. `None`: it is over, or the host does not
    /// say; its whole roster is then taken to be in it, with no lead.
    fn live(&self, _match_id: u32, _now: Instant) -> Option<LiveView> {
        None
    }
    /// Whether the match is made and not over. The lobby asks about its
    /// matches every second and frees the seats of one that is over, also
    /// when nobody called [`super::Inbox::match_finished`].
    fn is_open(&self, match_id: u32) -> bool;
    /// The account signed in again while its match goes on: its place in
    /// the match is now its new session's (the client signs its match
    /// connection with the session, 0xD8). `false` when the match is over
    /// or the account has no place in it.
    fn reseat(&self, match_id: u32, account_id: u32, session_id: u32) -> bool;
    /// A match against bots holds roster place `place` for its player, who
    /// timed out (the match server's `SRP_PVB_REJOIN_S`): how long ago it
    /// timed out. `None`: no place of the match is held, or the host does
    /// not say. For the log only: a player with a seat goes back to it
    /// either way.
    fn rejoin_hold(&self, _match_id: u32, _place: usize, _now: Instant) -> Option<Duration> {
        None
    }
}

/// A match as the match server has it now ([`MatchHost::live`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LiveView {
    /// Bit `i`: roster place `i` is in the match. A player who left is
    /// not; one on its way in is.
    pub present: u32,
    /// Batteries home (modes 2, 3), tickets left (mode 4) or Research's
    /// points (mode 5), by team.
    /// `None` until the match server trusted a world.
    pub points: Option<[u16; 2]>,
    /// Each team's kills in that world.
    pub kills: [u16; 2],
    /// Since play began. `None` before it has, and after the end.
    pub played: Option<Duration>,
    /// Until the time limit ends it, known from the countdown on; zero
    /// once the match is over.
    pub time_left: Option<Duration>,
}

/// One roster place: the index in [`MatchSetup::players`] is the player's
/// place in the match.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchPlayer {
    /// The session the client signs its match connection with (0xD8).
    pub session_id: u32,
    pub account_id: u32,
    /// The player as the match shows it: its kits, items and the skills'
    /// modifiers; `team` (0 or 1) and `squad` (0 for none) are set.
    pub profile: MatchProfile,
    /// **Testing only**: the account is a test bot
    /// (`session::v026g::bots`, `SRP_BOT_ACCOUNTS`; false for everyone
    /// unless the operator named bots). The match server then takes the
    /// place as a player and never as a witness of the world.
    pub bot: bool,
    /// The match server's own bot of a match against bots (`pvb`; see
    /// [`server_bot`]): no account, no session (both 0), no client.
    pub driven: bool,
}

/// The name the server's `n`-th bot of a match plays under (1 on).
fn server_bot_name(n: usize) -> String {
    survarium::v026g::loadouts::bot_name(n)
}

/// The match server's own bot of `role` on `team` with `equipment` (a
/// tier's and the kit its rusher wears), number `n` of its match (1 on): a
/// place with no account, its player with the role's three kits of the
/// tier (`loadouts::bot_kits`):
/// each another weapon in slot 7 with its own ammo, as much as the kit's
/// ammo bags hold and six lives of it in storage (`BOT_AMMO_LIVES`); the
/// role's armour and the supplies that fit its pockets. Each kit carries
/// the skills of its gear level (`bot_skills::BOT_SKILL_TIERS`), as a player's
/// carry the player's. The match server reads the equipment and the role
/// back from the profile (`loadouts::bot_equipment_of`). The profile is
/// `loadouts::bot_profile`, which the real-map bench builds its bots' from
/// too; so are their roles (`loadouts::bot_roles`). Its face is `face`
/// (`face-choice.md`: a bot's, fixed for its match, `Faces::bot_face`).
pub fn server_bot(n: usize, team: u8, role: BotRole, equipment: BotEquipment, face: Face) -> MatchPlayer {
    let mut profile = survarium::v026g::loadouts::bot_profile(n, team, role, equipment);
    profile.face = face;
    MatchPlayer {
        session_id: 0,
        account_id: 0,
        profile,
        bot: false,
        driven: true,
    }
}

/// The teams of `count` bots added to a roster whose teams are `teams`:
/// each to the side with fewer places then, the weaker side (`counts`, what
/// the sides count for) on a tie; never past the 20 places of a match.
fn server_bot_teams(teams: &[u8], counts: [f64; 2], count: usize) -> Vec<u8> {
    let mut sizes = [0_usize; 2];
    for &team in teams {
        sizes[usize::from(team.min(1))] += 1;
    }
    let room = session::MAX_PLAYERS_PER_MATCH.saturating_sub(teams.len());
    (0..count.min(room))
        .map(|_| {
            let team = match sizes[0].cmp(&sizes[1]) {
                std::cmp::Ordering::Less => 0,
                std::cmp::Ordering::Greater => 1,
                std::cmp::Ordering::Equal => u8::from(counts[1] < counts[0]),
            };
            sizes[usize::from(team)] += 1;
            team
        })
        .collect()
}

/// The roles of the server's bots on `teams`, in the order they are made, where players stand as `sides` say: dealt a
/// team in turn; where every player is alone as one list, not a list a side of the seating.
fn server_bot_roles(sides: maps::Sides, teams: &[u8]) -> Vec<BotRole> {
    match sides {
        maps::Sides::Teams => loadouts::bot_roles(teams),
        maps::Sides::Own => (0..teams.len()).map(BotRole::nth).collect(),
    }
}

/// The team of the bot a match being played gets next, of those it asks for in `wanted`: the side that asks for more,
/// the weaker side (`counts`, what the sides count for) on a tie. Where every player is alone the team is only the
/// lobby's seating: listed as the bots of a match's start are, `teams` its roster's by place ([`server_bot_teams`]).
fn next_bot_team(wanted: BotSeats, teams: &[u8], counts: [f64; 2]) -> Option<u8> {
    match wanted {
        BotSeats::Teams([first, second]) => Some(match first.cmp(&second) {
            Ordering::Greater => 0,
            Ordering::Less => 1,
            Ordering::Equal => u8::from(counts[1] < counts[0]),
        }),
        BotSeats::Own(_) => server_bot_teams(teams, counts, 1).first().copied(),
    }
}

/// A match the lobby formed.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchSetup {
    pub pool: QueuePool,
    /// The map, the mode and a free-for-all's twist.
    pub played: Played,
    /// Mean public equipment level encoded as a grade for the game and history.
    pub match_level: u16,
    pub players: Vec<MatchPlayer>,
    /// Against the server's bots (`pvb`, a room's with bots), a room's with
    /// a PIN (it pays nothing: the owner's of 2026-10-20), or a normal one:
    /// the match server's `MatchSetup::kind`.
    pub kind: MatchKind,
    /// The server's bots of a room's match with bots, which make room for who comes while it is played (the match
    /// server's `MatchSetup::bots`).
    pub bots: Option<MatchBots>,
    /// A room's match: the room's minimum of players (the match server's
    /// `MatchSetup::room_minimum`).
    pub room_minimum: Option<u8>,
}

/// Where the players of a made match connect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchTicket {
    /// What the clients are told (0x82) and the match is known by from
    /// then on ([`MatchHost::is_open`], [`super::MatchFinished`]).
    pub match_id: u32,
    /// The match server's public host; a name is looked up, as the client
    /// takes only an IPv4 address.
    pub host: String,
    pub port: u16,
}

/// A match made and not over.
pub(super) struct Running {
    pub pool: QueuePool,
    pub fixed_teams: bool,
    pub ticket: MatchTicket,
    /// Who it is for, as it was made ([`MatchSetup::kind`]).
    pub kind: MatchKind,
    /// What it plays: its map, mode and twist.
    pub map: Played,
    /// Its roster's sessions and teams, by place. The teams are the
    /// lobby's seating; what a place plays on is its [`Running::side`].
    pub seats: Vec<(u32, u8)>,
    /// Held and dropped copies, for players joining in progress.
    pub reticles: Vec<lobby::reticles::Shared>,
    /// By place: what its player counted for when it was seated, beside
    /// being there ([`strength_in`]).
    pub strengths: Vec<Strength>,
    /// By place: its player's name, for the log.
    pub names: Vec<String>,
    /// When the log last had what the sides count for.
    pub predicted_at: Option<Instant>,
    /// The places of the server's bots in its roster, in the order they were
    /// made.
    pub server_bots: Vec<usize>,
    /// A room's match with bots, which may get more of them while it is
    /// played ([`Core::add_server_bot`]). `None`: none comes, for it is no
    /// such match or the rule is off (`Settings::bot_refill`).
    pub new_bots: Option<NewBots>,
    /// Its all-chat's last lines, the oldest first (`room_chat::MATCH_KEPT`):
    /// its view, gone with it.
    pub chat: std::collections::VecDeque<super::room_chat::Line>,
    /// Each account's hud's last ask for the match's lines, its token
    /// (`room_chat`): a retry (the same token) is given none, so never the
    /// lines twice; a new hud (its game started anew) is given them again.
    pub hud_asks: std::collections::HashMap<u32, String>,
}

/// What the next of the server's bots of a match being played is made of, as those it started with.
#[derive(Clone, Copy)]
pub(super) struct NewBots {
    /// What the match was made with ([`MatchSetup::bots`]).
    pub bots: MatchBots,
    /// The second the match was made (unix): its bots' faces go by it ([`Faces::bot_face`]).
    pub made_at: u64,
}

/// The side a place of a match plays on, as the match itself has it (the
/// match server's `registry::own_side`): two places play together when
/// their sides are equal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    /// A match of two teams: the team the lobby seated the place on.
    Team(u8),
    /// A mode of each for himself (a free-for-all, `docs/notes/ffa.md`; Catch the Battery): the
    /// place alone. The team the lobby seated it on is only its seating.
    Alone(usize),
}

impl Running {
    pub(super) fn live_bots(&self, live: Option<&LiveView>) -> [usize; 2] {
        let mut bots = [0; 2];
        for &place in &self.server_bots {
            if live.is_none_or(|view| view.present >> place & 1 != 0) {
                bots[usize::from(self.seats[place].1)] += 1;
            }
        }
        bots
    }

    /// The side its roster place `place` plays on; none for a place it has
    /// not.
    pub(super) fn side(&self, place: usize) -> Option<Side> {
        let &(_, team) = self.seats.get(place)?;
        Some(match self.map.mode().sides() {
            maps::Sides::Own => Side::Alone(place),
            maps::Sides::Teams => Side::Team(team),
        })
    }

    /// The server's bots play in it, or may while it is played: it is one of
    /// `pvb::Config::max_matches`, for the match server keeps the bots' map
    /// for it from its start.
    pub(super) fn has_or_may_get_bots(&self) -> bool {
        !self.server_bots.is_empty() || self.new_bots.is_some()
    }

    /// A place more after the roster's last, in each of its lists by place: whose session it is (0: no client's), the
    /// team it is seated on, what it counts for and the name the log has.
    fn add_place(&mut self, session_id: u32, team: u8, strength: Strength, name: String) {
        self.seats.push((session_id, team));
        self.strengths.push(strength);
        self.names.push(name);
    }

    /// The number of the server's next bot in this match (1 on): one more than it has places of them.
    fn next_bot(&self) -> usize {
        self.server_bots.len() + 1
    }

    /// [`Self::add_place`] for the server's next bot, on `team`: no client's, and counted as an average player.
    fn add_bot_place(&mut self, team: u8) {
        let name = server_bot_name(self.next_bot());
        self.server_bots.push(self.seats.len());
        self.add_place(0, team, level_stats::BOT_STRENGTH, name);
    }
}

/// One player as the log's "sides" and "late join" lines have it: what it
/// counts for and the parts of that, at the match's equipment level
/// `at`, and `, strong` at the end for a strong one (`level_stats::STRONG`).
fn counted_player(account: &Account, counts: f64, strength: Strength, gear: u8, at: u8) -> String {
    let there = account.level_stats.at_level(EquipmentLevel::from_grade(at));
    let strong = if strength >= level_stats::STRONG {
        ", strong"
    } else {
        ""
    };
    format!(
        "{} {counts:.2} (gear {gear}, level {}, rating {:+.2} of {} matches, at {at}: kd {:.2} \
         of {}/{}{strong})",
        account.name,
        account.level(),
        f64::from(account.balance.rating) / f64::from(session::v026g::balance::UNIT),
        account.balance.matches,
        account.level_stats.kd_at(at).as_kd(),
        there.kills,
        there.deaths,
    )
}

/// What a player counts for in a match of equipment level `gear`, beside
/// being there: its K/D there (`level_stats`; the owner's of 2026-11-01),
/// 1.3 times for a member of a squad that plays together.
pub(super) fn strength_in(account: &Account, gear: u8, squad: bool) -> Strength {
    let strength = account.level_stats.kd_at(gear);
    if squad {
        level_stats::in_squad(strength)
    } else {
        strength
    }
}

/// The instance id of Trophy Trap's slot's trap stack: the match's own, no account's (an
/// account's items are numbered from 1).
const TROPHY_INSTANCE: u32 = 0;

/// The account as a match shows it: every kit with what it wears, the
/// items once, and the modifiers its skills give
/// (`survarium::v026g::skills`), on `team` and in `squad`.
///
/// Only a kit the player could press Play with ([`rules::check_play`], the
/// client's own check of a kit: a weapon, and its ammunition) is loaded in
/// the match; any other goes as [`KIT_NOT_LOADED`]. In a match a dead
/// player picks the kit of its next spawn among the loaded ones, with no
/// check at all, and a spawn with nothing in the weapon slots 7 and 10
/// ends every game of the match: `base_player::respawn` leaves the item in
/// the hands empty (0x2DADC6..0x2DAE0C), `player::respawn` then takes the
/// player's own at +0xF47C, which is null, and calls through it
/// (0x1F25AD..0x1F25BF). Every client plays that spawn, so every client
/// dies at that tick. PROVEN: a player's crash report of match 0x1f793b8
/// (2026-10-12, access violation reading 0 at 0x1F25BF, under the respawn
/// rule's tick 0x316820), and match 0x5cc8cc52, whose last agreed world
/// has a dead player with an empty kit as its next (three matches lost
/// that day). Until then every kit of an account went as usable, the
/// empty ones too.
///
/// A kit's pockets go packed ([`MatchKit::new`]): an empty pocket before a
/// held one put the game's artefact slots over the held one, and the next
/// read of that player's state ended the game (match 0x55809714).
pub fn match_profile(account: &Account, team: u8, squad: u8, now: u64) -> MatchProfile {
    let body = wire::account_body(account);
    let dicts: Vec<u16> = body.items.iter().map(|item| item.dict_id).collect();
    let mut items: Vec<MatchItem> = body
        .items
        .into_iter()
        .map(|item| MatchItem {
            instance_id: item.item_id,
            dict_id: item.dict_id,
            condition_or_stack: item.condition_or_stack,
            // No repair (the owner, 2026-11-08).
            repair_time: 0,
            reroll_time: item.reroll_time,
            modifications: item
                .modifications
                .iter()
                .map(|modification| (modification.id, modification.state))
                .collect(),
            upgrades: item
                .upgrades
                .iter()
                .map(|upgrade| Upgrade {
                    id: upgrade.id,
                    unknown_4: upgrade.a,
                    unknown_8: upgrade.value,
                    param: upgrade.param,
                })
                .collect(),
        })
        .collect();
    // Trophy Trap's empty slot: one trap stack of the match's own, with a stock of 0
    // (loadouts::trophy_pocket), made once for every kit that gets the slot.
    let mut trophy_item: Option<u16> = None;
    let kits = body
        .kits
        .into_iter()
        .map(|kit| {
            let state = if rules::check_play(account, kit.id, now).is_ok() {
                kit.state
            } else {
                KIT_NOT_LOADED
            };
            let mut slots = kit
                .slots
                .map(|slot| slot.map(|slot| (slot.item_index, slot.count)));
            let open = account.open_pockets(kit.id);
            let pocket = loadouts::trophy_pocket(&slots, &kit.modifiers, open, |index| {
                dicts.get(usize::from(index)).copied()
            });
            if let (Some(pocket), Some(trap)) = (pocket, loadouts::trap_set_dict()) {
                let index = *trophy_item.get_or_insert_with(|| {
                    items.push(MatchItem {
                        instance_id: TROPHY_INSTANCE,
                        dict_id: trap,
                        condition_or_stack: 0,
                        repair_time: 0,
                        reroll_time: 0,
                        modifications: Vec::new(),
                        upgrades: Vec::new(),
                    });
                    (items.len() - 1) as u16
                });
                slots[pocket] = Some((index, 1));
            }
            // An empty pocket before a held one is the lobby's to show,
            // never the match's: its pockets go packed, the quick keys naming them so.
            let order = account
                .kits
                .iter()
                .find(|own| own.id == kit.id)
                .map_or(quick_order::Order::DEFAULT, |own| own.quick_order);
            MatchKit::ordered(state, kit.id, kit.name, slots, kit.modifiers, order)
        })
        .collect();
    MatchProfile {
        team,
        name: body.name,
        clan_tag: body.clan_tag,
        protection: body.protection,
        kits,
        items,
        squad,
        face: account.face,
        notice: survarium::v026g::match_msgs::static_info::Notice::Skipped,
    }
}

/// Whether `ip` is this machine or its local network
/// (`vostok::config`'s rule).
fn is_local(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        IpAddr::V6(ip) => ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local(),
    }
}

/// `host` as a numeric IPv4 address, looked up if it is a name.
fn ipv4_host(host: &str, port: u16) -> String {
    if host.parse::<Ipv4Addr>().is_ok() {
        return host.to_owned();
    }
    let found = (host, port).to_socket_addrs().ok().and_then(|mut addrs| {
        addrs.find_map(|addr| match addr {
            SocketAddr::V4(addr) => Some(addr.ip().to_string()),
            SocketAddr::V6(_) => None,
        })
    });
    found.unwrap_or_else(|| {
        log::warn!("The match server host `{host}` has no IPv4 address; the client can't use it");
        host.to_owned()
    })
}

impl Core<'_> {
    pub(super) fn pool_for_sessions(
        &self,
        sessions: impl IntoIterator<Item = u32>,
    ) -> Option<QueuePool> {
        let mut pools = sessions.into_iter().map(|session| {
            self.store.client_revision(session).map(|revision| {
                if survarium::v026g::match_msgs::late_join::spoken_by(revision) {
                    QueuePool::GrowingRoster
                } else {
                    QueuePool::Standard
                }
            })
        });
        let first = pools.next()??;
        pools.all(|pool| pool == Some(first)).then_some(first)
    }

    /// The sides of a running match as they are now: the players the
    /// match server says are in it (the whole roster when it says
    /// nothing), and what they count for together.
    fn sides_now(running: &Running, live: Option<&LiveView>) -> [Worth; 2] {
        let mut sides = [Worth::default(); 2];
        for (place, &(_, team)) in running.seats.iter().enumerate() {
            if live.is_some_and(|live| live.present >> place & 1 == 0) {
                continue;
            }
            let side = &mut sides[usize::from(team.min(1))];
            *side = side.with(running.strengths.get(place).copied().unwrap_or_default());
        }
        sides
    }

    /// The players of a running match's roster who are not in it now, by
    /// name and in the roster's order: what the log's per-minute line ends
    /// with.
    pub(super) fn out_now<'a>(running: &'a Running, live: &LiveView) -> Vec<&'a str> {
        (0..running.seats.len())
            .filter(|&place| live.present >> place & 1 == 0)
            .map(|place| running.names.get(place).map_or("", String::as_str))
            .collect()
    }

    /// What each side's lead counts for in a running match
    /// (`Weights::lead`).
    fn lead_now(&self, running: &Running, live: Option<&LiveView>) -> [Strength; 2] {
        live.and_then(|live| live.points)
            .map_or([Strength::ZERO; 2], |points| {
                self.settings.balance.lead(running.map.map(), points)
            })
    }

    /// Whether a running match takes players now: one of growing rosters
    /// whose teams are not fixed, to which the match server admits (in
    /// play, to its end, and no earlier joiner still on its way in).
    pub(super) fn late_admission(&self, running: &Running, now: Instant) -> bool {
        running.pool == QueuePool::GrowingRoster
            && !running.fixed_teams
            && self.host.admits(running.ticket.match_id, now)
    }

    /// The sides of a running match (`match_id`) as they are now, and the
    /// rule a late joiner is put into it by ([`policy::place_joiner`]):
    /// sides of at most `capacity` each (the caller's, a room's size), and
    /// no more places than the match has left (places are never used
    /// twice). A side's size counts its players in the match and the
    /// places kept for players not in it now (`Matchmaking::held_places`:
    /// a game that broke comes back to its place with Play), or one would
    /// come back to a side a late joiner had filled, past its size.
    pub(super) fn late_rule(
        &self,
        match_id: u32,
        running: &Running,
        live: Option<&LiveView>,
        capacity: usize,
    ) -> ([Worth; 2], LateRule) {
        let rule = LateRule {
            capacity: capacity.min(MAX_PLAYERS_PER_MATCH / 2),
            room: MAX_PLAYERS_PER_MATCH.saturating_sub(running.seats.len()),
            player_value: self.settings.balance.player_value(),
            lead: self.lead_now(running, live),
            kept: self.kept_places(match_id, running, live),
        };
        (Self::sides_now(running, live), rule)
    }

    /// Each side's places kept for players who are not in the match now
    /// ([`LateRule::kept`]).
    /// A place is kept only while its player is a member of the match's
    /// room: one the room let go (its game gone past the ~90 s, or Leave)
    /// frees it.
    fn kept_places(&self, match_id: u32, running: &Running, live: Option<&LiveView>) -> [Worth; 2] {
        let Some(live) = live else {
            // Not said: the whole roster counts as in it.
            return [Worth::default(); 2];
        };
        let room = self.rooms.all().find(|room| {
            matches!(room.stage, session::v026g::rooms::Stage::InMatch { match_id: id, .. } if id == match_id)
        });
        let mut kept = [Worth::default(); 2];
        for (place, account_id) in self.store.matchmaking().held_places(match_id) {
            let away = place >= 32 || live.present >> place & 1 == 0;
            let member = room.is_some_and(|room| room.members.contains(&account_id));
            if let Some(&(_, team)) = running.seats.get(place)
                && away
                && member
            {
                let side = &mut kept[usize::from(team.min(1))];
                *side = side.with(running.strengths.get(place).copied().unwrap_or_default());
            }
        }
        kept
    }

    /// `(what a side counts for, the players in it, its lead)`, in K/Ds,
    /// for the log.
    pub(super) fn counted(
        &self,
        sides: [Worth; 2],
        lead: [Strength; 2],
    ) -> [(Strength, usize, Strength); 2] {
        let player = self.settings.balance.player_value();
        std::array::from_fn(|side| {
            let all = player.times(sides[side].players) + sides[side].strength + lead[side];
            (all, sides[side].players, lead[side])
        })
    }

    /// Each minute of a match being played: what its sides count for now
    /// (the players in it, their strengths, the lead), the score, the
    /// chance that count gives team 0, and who of its roster is not in it.
    /// For the log alone: the numbers of the balance rule are fitted from
    /// these lines and the results.
    pub(super) fn log_predictions(&mut self, now: Instant) {
        let due: Vec<u32> = self
            .matches
            .iter()
            .filter(|(_, running)| {
                running
                    .predicted_at
                    .is_none_or(|at| now.saturating_duration_since(at) >= PREDICTION_EVERY)
            })
            .map(|(id, _)| *id)
            .collect();
        for id in due {
            let running = &self.matches[&id];
            let Some(live) = self.host.live(running.ticket.match_id, now) else {
                continue;
            };
            let Some(played) = live.played else {
                continue;
            };
            let sides = Self::sides_now(running, Some(&live));
            let lead = self.lead_now(running, Some(&live));
            let counted = self.counted(sides, lead);
            let apart = counted[0].0 - counted[1].0;
            let out = Self::out_now(running, &live);
            log::info!(
                "Match {:#x} at {} s: team 0 counts {:.2} ({} in, lead {:.2}), team 1 counts {:.2} \
                 ({} in, lead {:.2}); points {}, kills {:?}; team 0 expected at {:.0} %{}",
                running.ticket.match_id,
                played.as_secs(),
                counted[0].0.as_kd(),
                counted[0].1,
                counted[0].2.as_kd(),
                counted[1].0.as_kd(),
                counted[1].1,
                counted[1].2.as_kd(),
                live.points
                    .map_or("unknown".to_owned(), |points| format!("{points:?}")),
                live.kills,
                100.0 * self.settings.balance.expected(apart),
                if out.is_empty() {
                    String::new()
                } else {
                    format!("; out: {}", out.join(", "))
                }
            );
            if let Some(running) = self.matches.get_mut(&id) {
                running.predicted_at = Some(now);
            }
        }
    }

    /// Players the match server took into a running match (`joined`: each
    /// with its team and what it counted for): the lobby's roster of the
    /// match grows by them, the map is one more each has played (not of a
    /// match against bots, as at its start), and the log has the "late join"
    /// line with the sides as `placement` has them.
    pub(super) fn seated_late(
        &mut self,
        id: u32,
        joined: &[(session::Player, u8, Strength)],
        placement: &policy::LatePlacement,
        lead: [Strength; 2],
    ) {
        let unix = quests::now();
        let counted = self.counted(placement.sides, lead);
        let weights = self.settings.balance;
        // The seats as they are now, the joiners' with them: one that had
        // a place in this match before (it left by its own word and came
        // again) has played its map once already.
        let seats = self
            .store
            .matchmaking()
            .formed_match(id)
            .map(|formed| formed.seats)
            .unwrap_or_default();
        let Some(running) = self.matches.get_mut(&id) else {
            return;
        };
        let ticket = running.ticket.match_id;
        let map = running.map.map().level;
        let vs_bots = running.kind.vs_bots();
        let mode = running.map.mode();
        // The joiners are in: the match's equipment level is the highest
        // of its players' (`level_stats`).
        let mut match_gear = self.results.match_gear(ticket).unwrap_or(0);
        for &(player, ..) in joined {
            if let Some(account) = self.accounts.get(player.account_id) {
                let gear = matchmaking::gear_level(&account.locked(), unix);
                match_gear = self.results.record_gear(ticket, player.account_id, gear);
            }
        }
        let mut said = Vec::new();
        for &(player, team, strength) in joined {
            let mut name = String::new();
            if let Some(account) = self.accounts.get(player.account_id) {
                let mut account = account.locked();
                name.clone_from(&account.name);
                said.push(format!(
                    "{} to team {team}",
                    counted_player(
                        &account,
                        weights.player + strength.as_kd(),
                        strength,
                        matchmaking::level(&account, unix).min,
                        match_gear
                    )
                ));
                let places = seats
                    .iter()
                    .filter(|seat| seat.player.account_id == player.account_id)
                    .count();
                if places <= 1 {
                    if !vs_bots {
                        matchmaking::count_map_play(&mut account, map);
                    }
                    account.mode_introductions.count(mode);
                    self.accounts.mark_dirty(player.account_id);
                }
            }
            running.add_place(player.session_id, team, strength, name);
        }
        log::info!(
            "Match {ticket:#x} late join: {}; with them team 0 counts {:.2} ({} in, lead \
             {:.2}), team 1 counts {:.2} ({} in, lead {:.2}); the sides were {:.2} apart",
            said.join(", "),
            counted[0].0.as_kd(),
            counted[0].1,
            counted[0].2.as_kd(),
            counted[1].0.as_kd(),
            counted[1].1,
            counted[1].2.as_kd(),
            placement.apart_before.as_kd()
        );
    }

    /// Gives the running match `id` one more of the server's bots, of those it asks for in `wanted`
    /// ([`MatchHost::wanted_bots`]), made as those it started with: the next number, name and face, the match's
    /// equipment and the role next in turn. Its place is added to the store's roster and the match server's, and then
    /// to [`Running`]'s lists, or to none of them. `false`: it gets none.
    pub(super) fn add_server_bot(&mut self, id: u32, wanted: BotSeats, now: Instant) -> bool {
        let Some(running) = self.matches.get(&id) else {
            return false;
        };
        let Some(NewBots { bots, made_at }) = running.new_bots else {
            return false;
        };
        let live = self.host.live(running.ticket.match_id, now);
        let lead = self.lead_now(running, live.as_ref());
        let counts = self.counted(Self::sides_now(running, live.as_ref()), lead).map(|(counts, ..)| counts.as_kd());
        let seated: Vec<u8> = running.seats.iter().map(|&(_, team)| team).collect();
        let Some(team) = next_bot_team(wanted, &seated, counts) else {
            return false;
        };
        let number = running.next_bot();
        let teams: Vec<u8> = running.server_bots.iter().map(|&place| running.seats[place].1).chain([team]).collect();
        let Some(role) = server_bot_roles(running.map.mode().sides(), &teams).pop() else {
            return false;
        };
        let bot = server_bot(number, team, role, bots.equipment, Faces::shared().bot_face(made_at, number));
        let (place, ticket, host) = (running.seats.len(), running.ticket.match_id, self.host);
        let added = self
            .store
            .matchmaking()
            .append_bot_place(id, |next| next == place && host.add_bot(ticket, bot));
        if !added {
            return false;
        }
        if let Some(running) = self.matches.get_mut(&id) {
            running.add_bot_place(team);
        }
        log::info!(
            "Match {ticket:#x}: {} ({role}) is new in it, on team {team}, place {place}",
            server_bot_name(number)
        );
        true
    }

    /// The account's level (its gear's, `matchmaking::level`); the lowest
    /// for an account the lobby does not have.
    pub(super) fn level_of(&self, account_id: u32, unix: u64) -> Level {
        match self.accounts.get(account_id) {
            Some(account) => matchmaking::level(&account.locked(), unix),
            None => Level::default(),
        }
    }

    /// [`strength_in`] of the account; a new player's for an account the
    /// lobby does not have.
    pub(super) fn strength_of(&self, account_id: u32, gear: u8, squad: bool) -> Strength {
        match self.accounts.get(account_id) {
            Some(account) => strength_in(&account.locked(), gear, squad),
            None => level_stats::DEFAULT_KD,
        }
    }

    /// `2F <kit id>`: Play. After a choice of a match against the server's
    /// bots (`pvb`) it makes that match; with a place in a match, back to
    /// it; else into a room (`rooms::room_play`).
    pub(super) fn play(&mut self, who: &Who, kit_id: u32, now: Instant) {
        // A choice of a match against bots, live or run out within
        // `pvb::EXPIRED_REFUSED`: used up by this Play, whatever comes of it.
        let pvb_hold = self
            .pvb_holds
            .remove(&who.account_id)
            .filter(|held| now < held.until + super::pvb::EXPIRED_REFUSED);
        if self.pool_for_sessions([who.session_id]).is_none() {
            return;
        }
        let unix = quests::now();
        let checked = {
            let mut account = who.account.locked();
            account.settle_active_kit(unix);
            rules::check_play(&account, kit_id, unix)
        };
        if let Err(error) = checked {
            log::info!("{}: Play refused: {error}", who.name);
            let key = match error {
                rules::ActionError::NoWeapon | rules::ActionError::NoAmmo => error.text_key(),
                _ => PLAY_KIT,
            };
            self.deny(who.addr, id::PLAY, key);
            return;
        }
        // A match that ended without a word frees its seats first: Play
        // would send the player back to it.
        self.check_matches(now);
        // A place in a match goes first, a choice of bots too: the choice
        // of a player whose place against bots is held since it timed out
        // (`pvb_choose`) takes it back there. Another choice with a place
        // is refused by the rule anyway (`pvb_fit`: in a match).
        if pvb_hold.is_some() && self.back_to_seat(who.addr, now) {
            return;
        }
        if let Some(held) = pvb_hold {
            if held.until > now {
                self.play_vs_bots(who, kit_id, held, now);
            } else {
                // The player meant bots: never a room.
                log::info!(
                    "{}: Play vs bots ({}): refused (its choice ran out {} ms ago)",
                    who.name,
                    held.choice,
                    now.saturating_duration_since(held.until).as_millis()
                );
                self.deny(who.addr, id::PLAY, super::pvb::PLAY_REFUSED);
            }
            return;
        }
        if self.back_to_seat(who.addr, now) {
            return;
        }
        self.room_play(who, now);
    }

    /// A player with a place in a match (it closed the match early, or
    /// signed in again) goes back to it, as in 0.21d: by Play, and by its
    /// room's Join match or turn (`rooms::room_late_join`). False: it has
    /// no place in a match.
    pub(super) fn back_to_seat(&mut self, addr: Peer, now: Instant) -> bool {
        let Some(player) = self.player(addr) else {
            return false;
        };
        let player = session::Player {
            session_id: player.session_id,
            account_id: player.account_id,
            profile_id: player.account.locked().active_kit,
        };
        if !self.store.matchmaking().back_to_seat(player) {
            return false;
        }
        if let Some(player) = self.player_mut(addr) {
            player.queued_since = Some(now);
        }
        self.queue_status(addr, now);
        true
    }

    /// The account's seat is a place that a match against bots holds for it
    /// since it timed out ([`MatchHost::rejoin_hold`]): how long ago.
    pub(super) fn held_for_rejoin(&self, account_id: u32, now: Instant) -> Option<Duration> {
        let (match_id, index) = self.store.matchmaking().seat_of_account(account_id)?;
        let running = self.matches.get(&match_id)?;
        self.host.rejoin_hold(running.ticket.match_id, index, now)
    }

    /// `31 <order> <left match>`: the player stopped waiting (a clan
    /// team's wait), or is back from a match it closed. Either way its
    /// client is in the lobby.
    pub(super) fn leave(&mut self, who: &Who, left_match: bool) {
        if !left_match && let Some(account) = self.store.account(who.account_id) {
            account.locked().play = None;
        }
        if let Some(player) = self.player_mut(who.addr) {
            player.queued_since = None;
            player.in_match = None;
            player.connect = None;
        }
        // Back from the shooting range, if it was there (`range`).
        self.range_left(who);
        if !left_match {
            // A clan team it waited with does not wait any more.
            self.clan_left_queue(who.account_id);
        }
        log::info!(
            "{} {}",
            who.name,
            if left_match {
                "is back from its match"
            } else {
                "stopped waiting"
            }
        );
        self.send(who.addr, lobby::client_state(&ClientState::Lobby, None));
        if left_match {
            // Its match may be over already (the client closed it at the
            // end): the results.
            self.show_results(who.addr, false);
        }
        self.squads_dirty = true;
    }

    /// What the client is told of where it is:
    /// - while it waits (a clan team waiting for another), "searching" and
    ///   how long it has waited (the client shows the wait the server last
    ///   sent);
    /// - once its match is seated, "match found" and where the match server
    ///   is (0x82), once.
    pub(super) fn queue_status(&mut self, addr: Peer, now: Instant) {
        let Some(player) = self.player(addr) else {
            return;
        };
        let (session_id, queued_since, order_id) =
            (player.session_id, player.queued_since, player.order_id);
        let in_match = player.in_match;
        let waiting = move |place: u32, total: u32, since: Instant| {
            lobby::client_state(
                &ClientState::InQueue {
                    order_id,
                    place,
                    queue_total: total,
                    current_wait_seconds: now.saturating_duration_since(since).as_secs() as u32,
                    average_wait_seconds: 0,
                    search_step: SEARCH_STEP,
                    search_properties: [0; limits::SEARCH_PROPERTIES],
                },
                None,
            )
        };
        match self.store.matchmaking().poll(session_id, now) {
            Some(QueueState::Placed {
                match_id,
                team,
                index,
            }) => {
                if queued_since.is_none() && self.store.matchmaking().is_told(session_id) {
                    return;
                }
                if !self.matches.contains_key(&match_id) && !self.launch(match_id) {
                    return;
                }
                let ticket = self.matches[&match_id].ticket.clone();
                // The queue keeps a seat by account; the match server finds
                // a connecting client's place by its session. A player who
                // signed in again and pressed Play comes with a new one.
                let seated_as = self.matches[&match_id]
                    .seats
                    .get(index)
                    .map(|(session, _)| *session);
                if seated_as.is_some_and(|session| session != session_id) {
                    let account_id = self.player(addr).map_or(0, |player| player.account_id);
                    if self.host.reseat(ticket.match_id, account_id, session_id) {
                        log::info!(
                            "Match {:#x}: place {index} is now session {session_id:#x}'s (its \
                             account signed in again)",
                            ticket.match_id
                        );
                    } else {
                        log::warn!(
                            "Match {:#x}: place {index} could not be given to session \
                             {session_id:#x}; its client will be turned away",
                            ticket.match_id
                        );
                    }
                    if let Some(seat) = self
                        .matches
                        .get_mut(&match_id)
                        .and_then(|running| running.seats.get_mut(index))
                    {
                        seat.0 = session_id;
                    }
                }
                self.store.matchmaking().mark_told(session_id);
                let host = self.match_host_for(addr, &ticket);
                let found = waiting(0, 0, now);
                let found = self.send(addr, found);
                // Its game loads a match now: from here on it can show a
                // results screen (`show_results`). Sessions that are over
                // are forgotten here.
                let store = self.store;
                self.sent_to_match.retain(|id| !store.has_ended(*id));
                self.sent_to_match.insert(session_id);
                if let Some(player) = self.player_mut(addr) {
                    player.queued_since = None;
                    player.in_match = Some(match_id);
                    player.connect = Some((
                        found,
                        lobby::connect_to_match(
                            &host,
                            ticket.port,
                            ticket.match_id,
                            team,
                            // The session the client gives the match server
                            // in 0xD8 and 0xD9: the one its seat is kept by.
                            session_id,
                        ),
                    ));
                    log::info!(
                        "{} goes to match {:#x} on team {team} at {host}:{}",
                        player.name,
                        ticket.match_id,
                        ticket.port
                    );
                }
                let seed = ticket.match_id | 0x8000_0000; // match_server::registry::static_id
                let marks = self.matches[&match_id].reticles.clone();
                self.send_all(addr, marks.into_iter().map(|shared| shared.message(seed)));
                if let Some(ago) = self.host.rejoin_hold(ticket.match_id, index, now)
                    && let Some(player) = self.player(addr)
                {
                    log::info!(
                        "{} goes back to its place {index} in match {:#x} against bots, held for \
                         it since it timed out {:.1} s ago",
                        player.name,
                        ticket.match_id,
                        ago.as_secs_f32()
                    );
                }
            }
            Some(QueueState::Waiting {
                place,
                total,
                since,
            }) => {
                let status = waiting(place as u32, total as u32, since);
                self.send(addr, status);
            }
            // Its match is over.
            None if in_match.is_some() => {
                if let Some(player) = self.player_mut(addr) {
                    player.in_match = None;
                    player.connect = None;
                }
                self.send(addr, lobby::client_state(&ClientState::Lobby, None));
                self.show_results(addr, false);
            }
            None => {
                // A clan team waits for another.
                if let Some(since) = queued_since {
                    let status = waiting(1, 1, since);
                    self.send(addr, status);
                }
            }
        }
    }

    /// The match server's host for the client at `addr`: one on this
    /// machine or its network is told the address it reached srp at, when
    /// the match server is on this machine too.
    pub(super) fn match_host_for(&self, addr: Peer, ticket: &MatchTicket) -> String {
        let reached = match self.player(addr).map(|player| &player.arrival) {
            Some(super::core::Arrival::Relayed(ip)) => return ip.to_string(),
            Some(super::core::Arrival::Direct(reached)) => reached.map(|ip| ip.to_canonical()),
            None => None,
        };
        match reached {
            Some(IpAddr::V4(reached))
                if self.settings.local_peers
                    && is_local(addr.ip())
                    && ticket.host == self.settings.public_host =>
            {
                reached.to_string()
            }
            _ => ipv4_host(&ticket.host, ticket.port),
        }
    }

    /// Make the match seated at the match server. `false` when that
    /// failed: its players are back in the lobby.
    ///
    /// A room's match (`rooms`) is on the map its vote chose. A match
    /// against bots (`pvb`, [`Core::pvb_launching`]) has the map chosen and
    /// 2N − 1 of the server's bots for its one player ([`server_bot_teams`]
    /// puts N − 1 of them on the player's side; where every player is alone,
    /// its size in all less the player), and counts towards no
    /// player's map rotation. A clan match is on a map of the pool drawn at
    /// random.
    pub(super) fn launch(&mut self, match_id: u32) -> bool {
        let Some(formed) = self.store.matchmaking().formed_match(match_id) else {
            return false;
        };
        let pvb = self.pvb_launching.get(&match_id).copied();
        // A room's match: the map its vote chose, the room's minimum,
        // whether it has a PIN and its bots (`rooms`).
        let room = self.room_launching.get(&match_id).copied();
        let room_played = room.map(|room| room.played);
        let unix = quests::now();
        // Its players' levels, and the highest of their equipment levels
        // (the tier of the bots of a match against bots).
        let mut levels = Vec::with_capacity(formed.seats.len());
        let mut gear = 0;
        // Why the sides are as they are, for the log.
        let weights = self.settings.balance;
        let mut sides: [(f64, Vec<String>); 2] = Default::default();
        let mut strengths = Vec::with_capacity(formed.seats.len());
        let mut names = Vec::with_capacity(formed.seats.len());
        // The match's equipment level: the highest gear level of its
        // players (the owner's of 2026-11-01), what each counts for at.
        let match_gear = formed
            .seats
            .iter()
            .filter_map(|seat| self.accounts.get(seat.player.account_id))
            .map(|account| {
                let mut account = account.locked();
                account.settle_active_kit(unix);
                matchmaking::gear_level(&account, unix)
            })
            .max()
            .unwrap_or(0);
        let players: Option<Vec<MatchPlayer>> = formed
            .seats
            .iter()
            .map(|seat| {
                let account = self.accounts.get(seat.player.account_id)?;
                let account = account.locked();
                let level = matchmaking::gear_level(&account, unix);
                levels.push(level);
                gear = gear.max(level);
                // A squad of one (its mate not in) plays as anyone alone.
                let together = seat.squad != 0
                    && formed
                        .seats
                        .iter()
                        .filter(|other| other.squad == seat.squad)
                        .count()
                        > 1;
                let strength = strength_in(&account, match_gear, together);
                strengths.push(strength);
                names.push(account.name.clone());
                let counts = weights.player + strength.as_kd();
                let side = &mut sides[usize::from(seat.team.min(1))];
                side.0 += counts;
                side.1
                    .push(counted_player(&account, counts, strength, level, match_gear));
                Some(MatchPlayer {
                    session_id: seat.player.session_id,
                    account_id: seat.player.account_id,
                    profile: match_profile(&account, seat.team, seat.squad, unix),
                    bot: self.accounts.is_bot_name(&account.name),
                    driven: false,
                })
            })
            .collect();
        // The match server's own bots, after the players: against bots, every
        // place but the player's; a room's with bots, as many as it says, on each
        // team or, where every player is alone, in all; none in any other match.
        let seat_teams: Vec<u8> = formed.seats.iter().map(|seat| seat.team).collect();
        let bot_teams: Vec<u8> = match (pvb, room) {
            (Some(choice), _) => {
                let bots = choice.size.places().saturating_sub(formed.seats.len());
                server_bot_teams(&seat_teams, [sides[0].0, sides[1].0], bots)
            }
            (None, Some(RoomLaunch { kind: RoomKind::WithBots { start, .. }, .. })) => match start {
                BotSeats::Teams([first, second]) => std::iter::repeat_n(0, first)
                    .chain(std::iter::repeat_n(1, second))
                    .take(session::MAX_PLAYERS_PER_MATCH.saturating_sub(seat_teams.len()))
                    .collect(),
                // Listed on the shorter side, as everyone alone is: only the lobby's seating.
                BotSeats::Own(bots) => server_bot_teams(&seat_teams, [sides[0].0, sides[1].0], bots),
            },
            (None, _) => Vec::new(),
        };
        // Against bots, a room's with bots too: paid as against bots; a room
        // with a PIN, with bots or without, says so to its games (the
        // collision view, `collision-view.md`).
        let (kind, bot_fill) = match (pvb, room.map(|room| room.kind)) {
            // The match of the one player who chose it: nobody comes into it.
            (Some(_), _) => (MatchKind::WithBots(BotsFrom::Play), None),
            (None, Some(RoomKind::WithBots { bots: RoomBots { from, fill }, .. })) => {
                (MatchKind::WithBots(from), Some(fill))
            }
            (None, Some(RoomKind::Private)) => (MatchKind::PrivateRoom, None),
            (None, Some(RoomKind::Open) | None) => (MatchKind::Normal, None),
        };
        let bots = bot_teams.len();
        let bot_sides = match (pvb, room_played) {
            (Some(choice), _) => choice.size.sides(),
            (None, Some(played)) => played.mode().sides(),
            (None, None) => maps::Sides::Teams,
        };
        let bot_roles = server_bot_roles(bot_sides, &bot_teams);
        // TEST ONLY: a client test may choose the roles (`client_test.rs`).
        #[cfg(feature = "client-test")]
        let bot_roles = super::client_test::roles(
            pvb.and_then(|choice| match choice.size {
                RoomSize::ASide(per_team) => Some((per_team, choice.played.map().id)),
                // The hook chooses roles for two teams.
                RoomSize::InAll(_) => None,
            }),
            &bot_teams,
            bot_roles,
        );
        // The level 6 room keeps its own outfits even when the first
        // players are below the cap and a level 6 player joins in play.
        let bot_tier = match room {
            Some(RoomLaunch { max_level: 6, .. }) => BotTier::Six,
            _ => BotTier::of_gear(gear),
        };
        let bot_equipment = BotEquipment::of(bot_tier, self.settings.pvb.rusher_kits);
        if bots > 0 {
            log::info!(
                "Match {match_id:#x}: {bots} bots with equipment of level {bot_tier} (the players' highest equipment level is {gear}), their rusher in the `{}` kit",
                bot_equipment.rusher.name()
            );
        }
        let match_bots = bot_fill.map(|fill| MatchBots { fill, equipment: bot_equipment });
        // Their faces: fixed for the match, by the second it is made.
        let faces = Faces::shared();
        let players = players.map(|mut players| {
            players.extend(
                bot_teams
                    .iter()
                    .zip(&bot_roles)
                    .enumerate()
                    .map(|(n, (&team, &role))| server_bot(n + 1, team, role, bot_equipment, faces.bot_face(unix, n + 1))),
            );
            players
        });
        let plain = |map_id: maps::MapId| (map_id, maps::MatchMap::of(map_id).map(Played::plain));
        let (chosen, played) = match (pvb, room_played) {
            (Some(Choice { played, .. }), _) | (None, Some(played)) => (played.map().id, Some(played)),
            // Neither a room's nor against bots: a map of the pool drawn at
            // random, never Blackout (chosen explicitly in a room or PvB) nor a
            // mode of each for himself (this match is of two teams, up to 20 players).
            (None, None) => {
                let drawn = |map: &&maps::MapMode| {
                    !matches!(map.mode, maps::GameMode::Blackout | maps::GameMode::FactionWars)
                        && map.mode.sides() == maps::Sides::Teams
                };
                let pool: Vec<maps::MapId> = self
                    .settings
                    .maps
                    .iter()
                    .filter_map(|&id| maps::map_mode(id))
                    .filter(drawn)
                    .map(|map| map.id)
                    .collect();
                plain(match pool.len() {
                    0 => maps::playable().find(drawn).map_or(maps::MapId::new(0), |map| map.id),
                    count => pool[self.rng.below(count as u32) as usize],
                })
            }
        };
        // Each player's mode notice (`docs/notes/mode_introductions.md`):
        // shown in its account's first three matches of the mode, counted
        // once the match is made.
        let players = players.map(|mut players| {
            if let Some(played) = played {
                for player in players.iter_mut().filter(|player| !player.driven) {
                    if let Some(account) = self.accounts.get(player.account_id) {
                        player.profile.notice =
                            account.locked().mode_introductions.notice(played.mode());
                    }
                }
            }
            players
        });
        let match_level = matchmaking::match_level(&levels);
        let compatible = self
            .pool_for_sessions(formed.seats.iter().map(|seat| seat.player.session_id))
            == Some(formed.pool);
        let made = match (players.filter(|_| compatible), played) {
            (Some(players), Some(played)) => self
                .host
                .create(MatchSetup {
                    pool: formed.pool,
                    played,
                    match_level,
                    players,
                    kind,
                    bots: match_bots,
                    room_minimum: room.map(|room| room.minimum),
                })
                .map(|ticket| (ticket, played)),
            (None, _) => {
                Err("a seated player is unavailable or uses an incompatible client".to_owned())
            }
            (_, None) => Err(format!("map {chosen} cannot be played")),
        };
        match made {
            Ok((ticket, played)) => {
                for (seat, grade) in formed.seats.iter().zip(&levels) {
                    self.results.record_gear(ticket.match_id, seat.player.account_id, *grade);
                }
                let map_id = played.map().id;
                let map = played.map().level;
                log::info!(
                    "Match {:#x} made for {} players (levels {levels:?}: match level \
                     {match_level}) on map {map_id} (level_{map:02}), at {}:{}",
                    ticket.match_id,
                    formed.seats.len(),
                    ticket.host,
                    ticket.port
                );
                log::info!(
                    "Match {:#x} sides (equipment level {match_gear}): team 0 counts {:.2}: {} \
                     | team 1 counts {:.2}: {}",
                    ticket.match_id,
                    sides[0].0,
                    sides[0].1.join(", "),
                    sides[1].0,
                    sides[1].1.join(", ")
                );
                if let Some(choice) = pvb {
                    let mode = played.lobby_number();
                    let beside = match choice.size {
                        RoomSize::ASide(side) => format!(
                            "{} of the server's bots against {side}",
                            usize::from(side).saturating_sub(formed.seats.len())
                        ),
                        RoomSize::InAll(_) => format!("{bots} of the server's bots, each alone"),
                    };
                    log::info!(
                        "Match {:#x} vs bots: {} with {beside}, {} \
                         on map {map_id} (level_{map:02}, mode {mode}); {} bot matches of {} at \
                         most",
                        ticket.match_id,
                        sides[0]
                            .1
                            .first()
                            .or(sides[1].1.first())
                            .map_or("?", String::as_str),
                        choice.size,
                        self.pvb_running() + 1,
                        self.settings.pvb.max_matches
                    );
                }
                // A match of its mode more for each of them, whatever its
                // kind, in a mode with a notice: its notice was theirs to see.
                for seat in formed.seats.iter().filter(|_| played.mode().notice().is_some()) {
                    let account_id = seat.player.account_id;
                    if let Some(account) = self.accounts.get(account_id) {
                        account.locked().mode_introductions.count(played.mode());
                        self.accounts.mark_dirty(account_id);
                    }
                }
                // The map is one more that each of them has played; a
                // match against bots (a room's with bots too) counts towards
                // no map rotation.
                for seat in formed.seats.iter().filter(|_| !kind.vs_bots()) {
                    let account_id = seat.player.account_id;
                    if let Some(account) = self.accounts.get(account_id) {
                        matchmaking::count_map_play(&mut account.locked(), map);
                        self.accounts.mark_dirty(account_id);
                    }
                }
                self.matches.insert(
                    match_id,
                    Running {
                        pool: formed.pool,
                        fixed_teams: formed.fixed_teams,
                        ticket,
                        kind,
                        map: played,
                        seats: formed
                            .seats
                            .iter()
                            .map(|seat| (seat.player.session_id, seat.team))
                            .chain(bot_teams.iter().map(|&team| (0, team)))
                            .collect(),
                        // A bot counts for an average player.
                        strengths: strengths
                            .into_iter()
                            .chain(bot_teams.iter().map(|_| level_stats::BOT_STRENGTH))
                            .collect(),
                        names: names
                            .into_iter()
                            .chain((1..=bot_teams.len()).map(server_bot_name))
                            .collect(),
                        reticles: Vec::new(),
                        predicted_at: None,
                        server_bots: (formed.seats.len()..formed.seats.len() + bots).collect(),
                        new_bots: match_bots
                            .filter(|_| self.settings.bot_refill != BotRefill::Off)
                            .map(|bots| NewBots { bots, made_at: unix }),
                        chat: Default::default(),
                        hud_asks: Default::default(),
                    },
                );
                true
            }
            Err(error) => {
                log::error!(
                    "A match for {} players could not be made: {error}; they are back in the lobby",
                    formed.seats.len()
                );
                self.store.end_match(match_id);
                for seat in &formed.seats {
                    let account_id = seat.player.account_id;
                    if let Some(account) = self.store.account(account_id) {
                        account.locked().play = None;
                    }
                    let Some(addr) = self.by_account.get(&account_id).copied() else {
                        continue;
                    };
                    if let Some(player) = self.player_mut(addr) {
                        player.queued_since = None;
                        player.in_match = None;
                        player.connect = None;
                    }
                    self.send(addr, lobby::client_state(&ClientState::Lobby, None));
                }
                self.squads_dirty = true;
                false
            }
        }
    }

    /// Free the seats of the matches the match server no longer has, and
    /// of a match seated that never reached the match server
    /// (its players' links all went as it formed).
    pub(super) fn check_matches(&mut self, now: Instant) {
        let over: Vec<u32> = self
            .matches
            .iter()
            .filter(|(_, running)| !self.host.is_open(running.ticket.match_id))
            .map(|(id, _)| *id)
            .collect();
        for id in over {
            self.finish(id);
        }
        for (id, formed_at) in self.store.matchmaking().matches() {
            if !self.matches.contains_key(&id)
                && now.saturating_duration_since(formed_at) >= UNMADE_MATCH
            {
                log::warn!("Match {id:#x} was seated but never made; its seats are freed");
                self.store.end_match(id);
            }
        }
    }

    /// The lobby's id (its players' `in_match`) of the running match the
    /// clients were told as `ticket_match_id` (the match server's).
    pub(super) fn running_id(&self, ticket_match_id: u32) -> Option<u32> {
        self.matches
            .iter()
            .find(|(_, running)| running.ticket.match_id == ticket_match_id)
            .map(|(id, _)| *id)
    }

    /// [`super::Inbox::match_finished`], by the id the clients were told.
    pub(super) fn match_finished(&mut self, finished: super::MatchFinished, _now: Instant) {
        let ticket_match_id = finished.match_id;
        match self.running_id(ticket_match_id) {
            Some(id) if finished.not_made => self.finish_not_made(id),
            Some(id) => self.finish(id),
            // An offline shooting range's match (`range`): no seat, no result.
            None if self.range_match_finished(ticket_match_id) => {}
            None => log::debug!("Match {ticket_match_id:#x} is over; the lobby had freed it"),
        }
    }

    /// The match is over: its seats are free, and its players who are
    /// still marked in it are told they are in the lobby (`85 00`; the
    /// client's Play is off in any other state).
    fn finish(&mut self, match_id: u32) {
        self.end_running(match_id, true);
    }

    /// A room's match called off before its countdown (`match.md` section
    /// 34): as [`Self::finish`], with its room going on as for a match that
    /// could not be made, and no results (there are none).
    fn finish_not_made(&mut self, match_id: u32) {
        self.end_running(match_id, false);
    }

    fn end_running(&mut self, match_id: u32, made: bool) {
        let Some(running) = self.matches.remove(&match_id) else {
            return;
        };
        // Its leaves first: `end_match` drops the ones no tick has read yet,
        // and a leave that ended the match would put its member back.
        self.room_left_matches();
        self.store.end_match(match_id);
        // A room's match: its players are back in the room.
        if made {
            self.room_match_over(match_id);
        } else {
            self.room_match_not_made(match_id);
        }
        log::info!(
            "Match {:#x} (map {}) is over: {} seats freed",
            running.ticket.match_id,
            running.map.map().id,
            running.seats.len()
        );
        for (session_id, _) in &running.seats {
            // A session that ended during the match was kept for it.
            self.store.seen_in_match(*session_id);
        }
        for addr in self.players() {
            let Some(player) = self.player_mut(addr) else {
                continue;
            };
            if player.in_match != Some(match_id) {
                continue;
            }
            player.in_match = None;
            player.connect = None;
            self.send(addr, lobby::client_state(&ClientState::Lobby, None));
            if made {
                self.show_results(addr, false);
            }
        }
    }

    /// The results of the matches the account's client has not been shown
    /// (`session::v026g::rewards`), once: the screen of the last one (`97`)
    /// and the notices of all of them. A client that was signed in through
    /// the match's end gets what the match changed of its account first
    /// (`MatchReport::lobby_push`); one whose link is new (`after_sign_in`:
    /// it signed in, or connected again) has that from the sign-in's pushes.
    /// Call it when the client is in the lobby (`85 00`).
    ///
    /// A client whose session the lobby has sent into no match
    /// (`sent_to_match`) gets the notices and **no screen**: the game would
    /// die of it. The screen's code translates the map's name it kept from
    /// the loading screen of its last match, and a game that has loaded no
    /// match since it was started has none (a null pointer: `results.md` §6
    /// hazard 10, seen in a crash dump on 2026-10-13). That is the player
    /// whose game ended in a match and who starts it again, at the sign-in
    /// when the match is over by then, and in the lobby when it ends later.
    /// What the match changed of the account, such a client has from its
    /// sign-in or gets with the account's next push.
    pub(super) fn show_results(&mut self, addr: Peer, after_sign_in: bool) {
        let Some(who) = self.who(addr) else {
            return;
        };
        let Some(unseen) = self.results.take_unseen(who.account_id) else {
            return;
        };
        // What it earned is its clan's too.
        if let Some(player) = unseen.report.player(who.account_id) {
            self.clan_experience(who.account_id, player.reward.experience);
        }
        if !self.sent_to_match.contains(&who.session_id) {
            log::info!(
                "{} gets the notices of match {:#x} and no results screen: its game has loaded no match since it signed in, and would die of one",
                who.name,
                unseen.report.match_id
            );
            self.notify(&who, &unseen.notices);
            return;
        }
        let push = if after_sign_in {
            // The inventory once more if autobuy spent anything: the
            // screen lists it from there.
            let account = who.account.locked();
            unseen.report.screen_for(who.account_id).map(|screen| {
                let mut push = Vec::new();
                if let Some(spent) = unseen.report.spent_inventory(who.account_id, &account) {
                    push.push(spent?);
                }
                push.push(screen?);
                Ok(push)
            })
        } else {
            // With no account locked: the ranking locks each in turn.
            let own = self.accounts.own_row(who.account_id, quests::now());
            let account = who.account.locked();
            unseen
                .report
                .lobby_push(who.account_id, &account, quests::now(), own)
        };
        match push {
            Some(Ok(push)) => {
                log::info!(
                    "{} is shown the results of match {:#x}",
                    who.name,
                    unseen.report.match_id
                );
                self.send_all(addr, push);
                let balance = who.account.locked().generic_money;
                if let Some(player) = self.player_mut(addr) {
                    player.money_sent = balance;
                }
            }
            Some(Err(error)) => log::error!(
                "The results of match {:#x} could not be sent to {}: {error}",
                unseen.report.match_id,
                who.name
            ),
            None => {}
        }
        self.notify(&who, &unseen.notices);
        // The daily bonus as the match left it (`shop`).
        self.after_results(&who);
    }

    /// The side a player plays on in the match it was sent to: who has the
    /// same one plays with it (a team channel's line is theirs, `social`);
    /// in a free-for-all, nobody.
    pub(super) fn side_played(&self, match_id: u32, session_id: u32) -> Option<Side> {
        let running = self.matches.get(&match_id)?;
        let place = running
            .seats
            .iter()
            .position(|(session, _)| *session == session_id)?;
        running.side(place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A map of two teams, for options whose places are on teams 0 and 1:
    /// the first battery map.
    fn two_team_map() -> maps::MatchMap {
        let map = maps::playable_in(maps::GameMode::Batteries)
            .next()
            .expect("the game has battery maps");
        maps::MatchMap::of(map.id).expect("playable")
    }

    #[test]
    fn the_client_is_given_an_ipv4_address() {
        assert_eq!(ipv4_host("203.0.113.7", 1236), "203.0.113.7");
        // A name is looked up: the client takes no name.
        assert_eq!(ipv4_host("localhost", 1236), "127.0.0.1");
    }

    #[test]
    fn this_machine_and_its_network_are_local() {
        let local = |ip: &str| is_local(ip.parse().unwrap());
        assert!(local("127.0.0.1") && local("192.168.1.20") && local("10.0.0.5"));
        assert!(local("::1") && local("::ffff:192.168.1.20"));
        assert!(!local("203.0.113.7") && !local("100.64.0.1"));
    }

    #[test]
    fn a_server_bot_wears_its_roles_kit_and_a_client_reads_it() {
        use survarium::v026g::dictionary::Dictionary;
        use survarium::v026g::loadouts::{
            self, BOT_AMMO_LIVES, BotMask, bot_equipment_of, bot_kit_items, bot_of,
        };
        use survarium::v026g::match_msgs::static_info::{
            KIT_USABLE, MatchOptions, SCORE_WEIGHTS, StaticInfo, parse_payload,
        };

        let dictionary = Dictionary::shared();
        // Every tier with each kit its rusher can wear in the data in use.
        let equipments: Vec<BotEquipment> = BotTier::ALL
            .into_iter()
            .flat_map(|tier| {
                tier.rusher_kits()
                    .iter()
                    .copied()
                    .filter(move |&kit| kit.worn_in(tier) == kit)
                    .flat_map(move |rusher| {
                        BotMask::ALL
                            .into_iter()
                            .filter(move |&mask| mask == BotMask::Table || tier.top_mask().is_some())
                            .map(move |mask| BotEquipment { tier, rusher, mask })
                    })
            })
            .collect();
        for equipment in equipments {
            let tier = equipment.tier;
            let bots: Vec<MatchPlayer> = BotRole::ALL
                .iter()
                .enumerate()
                .map(|(n, &role)| server_bot(n + 1, (n % 2) as u8, role, equipment, Face::DEFAULT))
                .collect();
            for (bot, role) in bots.iter().zip(BotRole::ALL) {
                let profile = &bot.profile;
                // Its three kits, each another weapon and its ammo, no
                // item in two kits.
                assert_eq!(profile.kits.len(), 3);
                // Every kit carries the skills of its kits' gear level:
                // the carry path at its most, 40 kg.
                let skills = survarium::v026g::bot_skills::BotSkillTier::for_kits(
                    &loadouts::bot_kits(equipment, role),
                );
                for kit in &profile.kits {
                    assert_eq!(kit.modifiers, skills.modifiers(), "{tier} {role}");
                    assert_eq!(kit.modifiers[5], 10.0, "{tier} {role}: max_carried_weight");
                }
                let used: Vec<u16> = profile
                    .kits
                    .iter()
                    .flat_map(|kit| kit.slots.iter().flatten().map(|(index, _)| *index))
                    .collect();
                let mut once = used.clone();
                once.sort_unstable();
                once.dedup();
                assert_eq!(once.len(), used.len(), "{tier} {role}: an item in two kits");
                for (k, kit) in profile.kits.iter().enumerate() {
                    assert_eq!(kit.id, k as u32 + 1);
                    assert_eq!(kit.state, KIT_USABLE);
                    let items = bot_kit_items(equipment, role, k);
                    // Every piece of the kit in its slot, the count as
                    // given; nothing else.
                    assert_eq!(
                        kit.slots.iter().filter(|slot| slot.is_some()).count(),
                        items.len()
                    );
                    for wanted in items {
                        let (index, count) = kit.slots[usize::from(wanted.slot)]
                            .unwrap_or_else(|| panic!("{role}: nothing in slot {}", wanted.slot));
                        let item = &profile.items[usize::from(index)];
                        assert_eq!(
                            dictionary.item(item.dict_id).unwrap().name,
                            wanted.name,
                            "{role}: slot {}",
                            wanted.slot
                        );
                        assert_eq!(u32::from(count), wanted.count, "{}", wanted.name);
                        // The ammo's storage: the lives' worth.
                        if loadouts::BOT_AMMO_SLOTS.contains(&wanted.slot) {
                            assert_eq!(item.condition_or_stack, wanted.count * BOT_AMMO_LIVES);
                        }
                    }
                }
                // Check the actual profile against the slots the armour opens.
                for kit in &profile.kits {
                    let layout = loadouts::KitLayout::of_match_kit(kit, &profile.items);
                    for (n, &slot) in loadouts::POCKET_SLOTS.iter().enumerate() {
                        if let Some((index, count)) = kit.slots[usize::from(slot)] {
                            assert!(n < layout.pockets() as usize, "{tier} {role} slot {slot}");
                            let item = &profile.items[usize::from(index)];
                            assert!(u32::from(count) <= layout.pocket_cells(item.dict_id).capacity);
                        }
                    }
                }
            }
            // The client's reader takes the profiles as they are, and the
            // tier and the role read back from what it read.
            let options = MatchOptions {
                players: bots.iter().map(|bot| bot.profile.clone()).collect(),
                map: two_team_map(),
                match_id: 0x1234,
                match_level: 1,
                score_weights: SCORE_WEIGHTS,
                privacy: survarium::v026g::match_msgs::static_info::Privacy::Public,
                ladder: None,
                factions: None,
                start: survarium::v026g::match_msgs::static_info::Start::Countdown,
            };
            let info = StaticInfo::new(&options, dictionary).expect("a client can hold it");
            let (index, read) = parse_payload(&info.payload(1).unwrap(), dictionary).unwrap();
            assert_eq!(index, 1);
            for ((read, bot), role) in read.players.iter().zip(&bots).zip(BotRole::ALL) {
                assert_eq!(read.kits, bot.profile.kits);
                assert_eq!(read.items, bot.profile.items);
                assert_eq!(bot_of(read), Some((tier, role)));
                if role == BotRole::Rusher {
                    let (read, _) = bot_equipment_of(read).unwrap();
                    assert_eq!(read, equipment, "{tier}");
                }
            }
        }
    }

    /// On the live game data (`SRP_GAME_DATA`, the server's file: the repo's
    /// test data lacks the 0.29a3 weapons) the same holds for every rusher
    /// kit of both higher tiers, the P90 and the Kriss among them. Run
    /// alone:
    /// `SRP_GAME_DATA=<server-game-data.db> cargo test -p lobby-server --lib
    /// -- --ignored on_the_live_data_a_server_bot`
    #[test]
    #[ignore = "needs SRP_GAME_DATA, the server's game data"]
    fn on_the_live_data_a_server_bot_wears_every_rusher_kit() {
        survarium::v026g::game_data::init().expect("SRP_GAME_DATA reads and passes srp's checks");
        a_server_bot_wears_its_roles_kit_and_a_client_reads_it();
    }

    /// A scope on a weapon reaches the match as its record: the owned scope
    /// item's id and its own dict id (whose modification the client
    /// applies, `survarium::v026g::scopes`), in slot 3, the weapon kit's
    /// mark in its value; the client's reader of the static info takes it
    /// as it is.
    #[test]
    fn a_scope_on_a_weapon_reaches_the_match_as_its_record() {
        use session::v026g::account::Upgrade as Record;
        use survarium::v026g::dictionary::Dictionary;
        use survarium::v026g::lobby::FULL_CONDITION;
        use survarium::v026g::match_msgs::static_info::{
            MatchOptions, SCORE_WEIGHTS, StaticInfo, parse_payload,
        };

        let dictionary = Dictionary::shared();
        // A new account's kit, which a match loads; its weapon gets the
        // scope.
        let mut account = Account::new("Alice");
        let weapon = [7, 10]
            .into_iter()
            .find_map(|slot| account.kits[0].slots[slot])
            .expect("a new account's weapon")
            .item_id;
        // 0.26g's Leupold (69) stands for a shop scope (the test data's
        // modules table fits none; the wire sends no record whose dict id
        // the data lacks, and the record is otherwise carried as it is).
        let scope = account.add_item(69, FULL_CONDITION);
        let record = Record {
            id: scope,
            a: 69,
            value: 0,
            param: 3,
        };
        account.item_mut(weapon).unwrap().upgrades = vec![record];

        let profile = match_profile(&account, 0, 0, 0);
        let item = profile
            .items
            .iter()
            .find(|item| item.instance_id == weapon)
            .expect("the worn weapon");
        // A weapon's records are the weapon kit's (client patch 68): the
        // scope alone is a kit of its own, its value marked.
        assert_eq!(
            item.upgrades,
            [Upgrade {
                id: scope,
                unknown_4: 69,
                unknown_8: u64::from(survarium::v026g::weapon_kit::KIT_MAGIC) << 56 | 3 << 48,
                param: 3,
            }]
        );
        // The scope item itself is in no kit: not in the match.
        assert!(profile.items.iter().all(|item| item.instance_id != scope));
        let options = MatchOptions {
            players: vec![profile.clone()],
            map: two_team_map(),
            match_id: 0x1234,
            match_level: 1,
            score_weights: SCORE_WEIGHTS,
            privacy: survarium::v026g::match_msgs::static_info::Privacy::Public,
            ladder: None,
            factions: None,
            start: survarium::v026g::match_msgs::static_info::Start::Countdown,
        };
        let info = StaticInfo::new(&options, dictionary).expect("a client can hold it");
        let (_, read) = parse_payload(&info.payload(0).unwrap(), dictionary).unwrap();
        assert_eq!(read.players[0].items, profile.items);
    }

    /// A weapon's four upgrades (two decals, a camouflage, a scope; an
    /// account saved before the weapon kit holds them so, in their logical
    /// slots) reach the match as three records, the decals and the kit
    /// (client patch 68): the static info a client can hold (three records
    /// an item, the client's), read back as it was written; a late join's
    /// and a replay's static info is this same message.
    #[test]
    fn a_weapons_four_upgrades_reach_the_match_in_three_records() {
        use session::v026g::account::Upgrade as Record;
        use survarium::v026g::dictionary::Dictionary;
        use survarium::v026g::lobby::FULL_CONDITION;
        use survarium::v026g::match_msgs::static_info::{
            MatchOptions, SCORE_WEIGHTS, StaticInfo, parse_payload,
        };
        use survarium::v026g::weapon_kit::{self, KIT_MAGIC};

        let dictionary = Dictionary::shared();
        let mut account = Account::new("Alice");
        let weapon = [7, 10]
            .into_iter()
            .find_map(|slot| account.kits[0].slots[slot])
            .expect("a new account's weapon")
            .item_id;
        let named = |name: &str| dictionary.item_named(name).unwrap().dict_id;
        let decal_dicts: Vec<u16> = dictionary
            .items
            .iter()
            .filter(|item| item.category == 26)
            .take(2)
            .map(|item| item.dict_id)
            .collect();
        let camo = account.add_item(named("camo_city"), FULL_CONDITION);
        let scope = account.add_item(69, FULL_CONDITION);
        let first = account.add_item(decal_dicts[0], FULL_CONDITION);
        let second = account.add_item(decal_dicts[1], FULL_CONDITION);
        let logical = vec![
            Record {
                id: scope,
                a: 362,
                value: 0,
                param: 3,
            },
            Record {
                id: camo,
                a: named("camo_city").into(),
                value: 0,
                param: 2,
            },
            Record {
                id: second,
                a: decal_dicts[1].into(),
                value: 0x22,
                param: 1,
            },
            Record {
                id: first,
                a: decal_dicts[0].into(),
                value: 0x11,
                param: 0,
            },
        ];
        account.item_mut(weapon).unwrap().upgrades = logical;

        let profile = match_profile(&account, 0, 0, 0);
        let item = profile
            .items
            .iter()
            .find(|item| item.instance_id == weapon)
            .expect("the worn weapon");
        let kit = u64::from(KIT_MAGIC) << 56 | 3 << 48 | u64::from(named("camo_city"));
        assert_eq!(
            item.upgrades
                .iter()
                .map(|u| (u.id, u.unknown_4, u.unknown_8, u.param))
                .collect::<Vec<_>>(),
            [
                (first, u32::from(decal_dicts[0]), 0x11, 0),
                (second, u32::from(decal_dicts[1]), 0x22, 1),
                (scope, 362, kit, 3)
            ]
        );
        let as_lobby: Vec<survarium::v026g::lobby::Upgrade> = item
            .upgrades
            .iter()
            .map(|u| survarium::v026g::lobby::Upgrade {
                id: u.id,
                a: u.unknown_4,
                value: u.unknown_8,
                param: u.param,
            })
            .collect();
        assert_eq!(weapon_kit::unpack(&as_lobby).map(|logical| logical.len()), Ok(4));
        let options = MatchOptions {
            players: vec![profile.clone()],
            map: two_team_map(),
            match_id: 0x1234,
            match_level: 1,
            score_weights: SCORE_WEIGHTS,
            privacy: survarium::v026g::match_msgs::static_info::Privacy::Public,
            ladder: None,
            factions: None,
            start: survarium::v026g::match_msgs::static_info::Start::Countdown,
        };
        let info = StaticInfo::new(&options, dictionary).expect("a client can hold it");
        let (_, read) = parse_payload(&info.payload(0).unwrap(), dictionary).unwrap();
        assert_eq!(read.players[0].items, profile.items);
    }
}
