//! Anti-AFK (`docs/notes/anti-afk.md`): a player who gives no input for
//! three minutes of play is removed from the match, as a player who leaves
//! is (the owner's of 2026-11-01).
//!
//! The clock of a player runs only while it plays: alive, in a match that
//! is in play, its game in the world and heard from. Anything else pauses
//! it, and any input that does something starts it again from nothing. A
//! private room's match (a PIN without bots) watches nobody; a match against
//! bots (`MatchKind::WithBots(_)`, solo PvB or private room with bots) uses
//! its own shorter input limit (`SRP_PVB_ANTI_AFK`, default 130 s) and a
//! mid-match zero-activity limit (`SRP_PVB_ZERO_ACTIVITY_S`, default 300 s)
//! so AFK or passive players do not block limited bot-match slots. A mission
//! watches nobody unless `SRP_MISSION_ANTI_AFK` names a limit, and then by
//! input alone, as against bots: never by deeds, for slipping past without a
//! shot is playing it. That is decided once, when the match is made
//! ([`Watch`]).
//!
//! [RL2] (the owner, 2026-12-04) In a match against bots, FIRE, JUMP, CROUCH
//! and SPRINT going down or up are no input on their own ([`InputRule::Pvb`]):
//! a player who taps the trigger, or holds a toggled crouch and taps it, is
//! not at the keys; a move key (forward, back, left, right) going down or up,
//! a view turn, or any other key's edge is input. Other matches keep any key
//! ([`InputRule::AnyKey`]). The PvB zero-activity watch is a rolling window
//! over the player's own deeds ([`Deeds`]: kills, assists, hits dealt,
//! batteries, score), never a latch: each new deed starts its time again, and
//! a death is no deed, so an early kill or death no longer exempts a player
//! who then does nothing for the rest of the match.
//!
//! Only the rule is here; the match (`game/afk_watch.rs`) says what a player is
//! doing at each poll and removes the players this names.

use std::time::{Duration, Instant};

use session::v026g::match_kind::MatchKind;
use survarium::v026g::match_msgs::PlayerInput;

/// `SRP_ANTI_AFK` when unset: three minutes (the owner's).
pub(crate) const DEFAULT_LIMIT: Duration = Duration::from_secs(180);
/// The least limit `SRP_ANTI_AFK` takes: a typo must not remove players who
/// stop to look at the map.
const LEAST_LIMIT: Duration = Duration::from_secs(60);
/// `SRP_PVB_ANTI_AFK` when unset: 130 seconds without input in bot matches.
pub(crate) const DEFAULT_PVB_LIMIT: Duration = Duration::from_secs(130);
/// The least limit `SRP_PVB_ANTI_AFK` takes.
const LEAST_PVB_LIMIT: Duration = Duration::from_secs(30);
/// `SRP_PVB_ZERO_ACTIVITY_S` when unset: 5 minutes of alive play with no deed
/// of the player's own ([`Deeds`]) in bot matches.
pub(crate) const DEFAULT_PVB_ZERO_ACTIVITY: Duration = Duration::from_secs(300);
/// The least limit `SRP_PVB_ZERO_ACTIVITY_S` takes.
const LEAST_PVB_ZERO_ACTIVITY: Duration = Duration::from_secs(60);
/// A game that has not shown a running simulation for this long (a hitch
/// of its link, a resync, a slow PC that froze: `Peer::simulating_at`) is
/// not heard, and its player's time does not count: a playing game shows
/// it every 50 or 100 ms (its hash reports).
pub(crate) const HEARD_WITHIN: Duration = Duration::from_secs(2);
/// The input's per-input flag (bit 31), which the client splits off: no
/// key of the player's.
const PER_INPUT_FLAG: u32 = 1 << 31;
/// [RL2] The keys whose press or release alone is no input in a match against
/// bots ([`InputRule::Pvb`]): FIRE (a macro taps it), JUMP, and CROUCH and
/// SPRINT (a toggle keeps their bit set while the player stands still,
/// `docs/notes/crouch_logic.md`).
const PVB_IDLE_KEYS: u32 = {
    use super::drive::key;
    key::FIRE | key::JUMP | key::CROUCH | key::SPRINT
};

/// Which inputs count as the player at the keys ([`acts`]): decided once, with
/// the match ([`Watch::new`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InputRule {
    /// Any key or action going down or up, or a view turn (the rule since
    /// 2026-11-01; every match but those against bots).
    AnyKey,
    /// [RL2] A match against bots: a view turn, or a key going down or up
    /// other than those of [`PVB_IDLE_KEYS`] alone (a move key, reload, aim,
    /// a weapon or a quick slot...).
    Pvb,
}

/// An anti-AFK or zero-activity timer setting: `off` or `0`, or a duration
/// in seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Setting {
    Off,
    After(Duration),
}

impl Default for Setting {
    fn default() -> Self {
        Self::After(DEFAULT_LIMIT)
    }
}

impl Setting {
    pub fn pvb_default() -> Self {
        Self::After(DEFAULT_PVB_LIMIT)
    }

    pub fn pvb_zero_activity_default() -> Self {
        Self::After(DEFAULT_PVB_ZERO_ACTIVITY)
    }

    pub fn parse(value: Option<&str>) -> Self {
        Self::parse_with("SRP_ANTI_AFK", value, Self::After(DEFAULT_LIMIT), LEAST_LIMIT)
    }

    /// Off unless it is set: a mission's player may lie in wait, and the rule cannot tell them from one who is gone.
    pub fn parse_mission_anti_afk(value: Option<&str>) -> Self {
        Self::parse_with("SRP_MISSION_ANTI_AFK", value, Self::Off, LEAST_PVB_LIMIT)
    }

    pub fn parse_pvb_anti_afk(value: Option<&str>) -> Self {
        Self::parse_with("SRP_PVB_ANTI_AFK", value, Self::After(DEFAULT_PVB_LIMIT), LEAST_PVB_LIMIT)
    }

    pub fn parse_pvb_zero_activity(value: Option<&str>) -> Self {
        Self::parse_with(
            "SRP_PVB_ZERO_ACTIVITY_S",
            value,
            Self::After(DEFAULT_PVB_ZERO_ACTIVITY),
            LEAST_PVB_ZERO_ACTIVITY,
        )
    }

    fn parse_with(name: &str, value: Option<&str>, default: Self, least: Duration) -> Self {
        match value.map(str::trim) {
            None | Some("") => default,
            Some(off) if off.eq_ignore_ascii_case("off") => Self::Off,
            Some(seconds) => match seconds.parse::<u64>() {
                Ok(0) => Self::Off,
                Ok(seconds) => Self::After(Duration::from_secs(seconds).max(least)),
                Err(_) => {
                    log::error!(
                        "{name} is `{seconds}`; it must be `off`, `0` or a number of seconds. \
                         Using {default:?}"
                    );
                    default
                }
            },
        }
    }
}

/// What a player is doing at a poll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Presence {
    /// Alive in a match in play, its game in the world and heard from:
    /// its time counts.
    Playing,
    /// Anything else: loading, before play or after it, dead, being
    /// resynced, or its game not heard. Its time does not count.
    Away,
}

/// What happens to a player's watch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    /// The match looks at the player.
    Poll(Presence),
    /// The player did something ([`acts`]).
    Input,
}

/// What the match does about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Keep,
    /// Out of the match, as a player who leaves.
    Remove,
}

/// A player's time without input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Idle {
    /// Its time does not count now; `idle` counted before.
    Paused { idle: Duration },
    /// Its time counts since `since`; `before` counted until then.
    Counting { before: Duration, since: Instant },
    /// Removed from the match.
    Removed,
}

impl Idle {
    pub const FRESH: Self = Self::Paused {
        idle: Duration::ZERO,
    };

    /// The one transition: the state after `event` at `now`, and what the
    /// match does, for a match that removes players after `limit`.
    pub fn step(self, event: Event, now: Instant, limit: Duration) -> (Self, Action) {
        let keep = |state| (state, Action::Keep);
        match (self, event) {
            (Self::Removed, _) => keep(Self::Removed),
            (Self::Paused { .. }, Event::Input) => keep(Self::FRESH),
            (Self::Counting { .. }, Event::Input) => keep(Self::Counting {
                before: Duration::ZERO,
                since: now,
            }),
            (Self::Paused { idle }, Event::Poll(Presence::Away)) => keep(Self::Paused { idle }),
            (Self::Paused { idle }, Event::Poll(Presence::Playing)) => keep(Self::Counting {
                before: idle,
                since: now,
            }),
            (Self::Counting { before, since }, Event::Poll(Presence::Away)) => keep(Self::Paused {
                idle: before + now.saturating_duration_since(since),
            }),
            (Self::Counting { before, since }, Event::Poll(Presence::Playing)) => {
                if before + now.saturating_duration_since(since) >= limit {
                    (Self::Removed, Action::Remove)
                } else {
                    keep(self)
                }
            }
        }
    }
}

/// Whether an input does something: the view turned (its rotation is the
/// mouse's move since the last input, two half floats), or a key or action
/// went down or up against the player's last input. [RL2] By `rule`'s
/// [`InputRule::Pvb`], FIRE, JUMP, CROUCH and SPRINT going down or up are no
/// input on their own (holding a key never was one).
pub(crate) fn acts(input: &PlayerInput, last_actions: u32, rule: InputRule) -> bool {
    let turned = input
        .rotation
        .chunks_exact(2)
        // A half's sign bit alone is -0.
        .any(|half| u16::from_le_bytes([half[0], half[1]]) & 0x7FFF != 0);
    let idle_keys = match rule {
        InputRule::AnyKey => 0,
        InputRule::Pvb => PVB_IDLE_KEYS,
    };
    turned || (input.actions ^ last_actions) & !PER_INPUT_FLAG & !idle_keys != 0
}

/// [RL2] A player's own deeds in the match so far, from the newest trusted
/// world: what the PvB zero-activity watch counts. A death is none of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Deeds {
    pub kills: u32,
    pub assists: u32,
    /// Bullet hits dealt.
    pub hits: u32,
    /// Batteries put into the container.
    pub batteries: u32,
    pub score: u32,
}

impl Deeds {
    /// Whether any deed rose against `before` (a score that fell, by a
    /// suicide's penalty, is no deed).
    fn rose_from(&self, before: &Self) -> bool {
        self.kills > before.kills
            || self.assists > before.assists
            || self.hits > before.hits
            || self.batteries > before.batteries
            || self.score > before.score
    }
}

/// Whether a game that last showed a running simulation at `simulating_at`
/// is heard from at `now`.
pub(crate) fn heard(simulating_at: Option<Instant>, now: Instant) -> bool {
    simulating_at.is_some_and(|at| now.saturating_duration_since(at) <= HEARD_WITHIN)
}

/// Why [`Watch`] removed a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RemoveReason {
    /// No real input ([`acts`]) for the anti-AFK limit (`limit`).
    NoInput { limit: Duration },
    /// [RL2] Alive in play for the zero-activity window (`window`) with no
    /// deed of its own ([`Deeds`]); `deeds` are its match totals.
    ZeroActivity { window: Duration, deeds: Deeds },
}

/// What [`Watch::poll_with_activity`] tells the match to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WatchAction {
    Keep,
    Remove(RemoveReason),
}

/// One player's watch: its idle time, its zero-activity time, and its last actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Player {
    idle: Idle,
    /// [RL2] Alive in-play time since its last deed ([`Deeds`]): a rolling
    /// window, started again by each new deed. Never reset by movement,
    /// camera input or a death.
    quiet: Idle,
    /// Its deeds at the last poll.
    deeds: Deeds,
    actions: u32,
}

impl Player {
    const FRESH: Self = Self {
        idle: Idle::FRESH,
        quiet: Idle::FRESH,
        deeds: Deeds {
            kills: 0,
            assists: 0,
            hits: 0,
            batteries: 0,
            score: 0,
        },
        actions: 0,
    };
}

/// Whether a match removes idle or zero-activity players: decided once, when it is made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Watch {
    /// A non-bot private room's match, a kind with no idle rule, or all applicable settings off: nobody is removed.
    Exempt,
    /// By place, its player's watch (a place not seen yet is fresh).
    Watched {
        limit: Option<Duration>,
        zero_activity: Option<Duration>,
        /// [RL2] Which inputs count ([`acts`]).
        rule: InputRule,
        players: Vec<Player>,
    },
}

impl Watch {
    /// The watch of a match of `kind` under the settings.
    pub fn new(
        normal: Setting,
        pvb: Setting,
        pvb_zero_activity: Setting,
        mission: Setting,
        kind: MatchKind,
    ) -> Self {
        match kind {
            // The shooting range has no idle rule: its one player practises as long as it likes.
            MatchKind::PrivateRoom | MatchKind::ShootingRange => Self::Exempt,
            MatchKind::Mission { .. } => match mission {
                Setting::Off => Self::Exempt,
                Setting::After(limit) => Self::Watched {
                    limit: Some(limit),
                    zero_activity: None,
                    rule: InputRule::Pvb,
                    players: Vec::new(),
                },
            },
            MatchKind::Normal => match normal {
                Setting::Off => Self::Exempt,
                Setting::After(limit) => Self::Watched {
                    limit: Some(limit),
                    zero_activity: None,
                    rule: InputRule::AnyKey,
                    players: Vec::new(),
                },
            },
            MatchKind::WithBots(_) => {
                let limit = match pvb {
                    Setting::Off => None,
                    Setting::After(limit) => Some(limit),
                };
                let zero_activity = match pvb_zero_activity {
                    Setting::Off => None,
                    Setting::After(limit) => Some(limit),
                };
                if limit.is_none() && zero_activity.is_none() {
                    Self::Exempt
                } else {
                    Self::Watched {
                        limit,
                        zero_activity,
                        rule: InputRule::Pvb,
                        players: Vec::new(),
                    }
                }
            }
        }
    }

    /// The player at `index` sent `input` (one the match took).
    pub fn input(&mut self, index: usize, input: &PlayerInput, now: Instant) {
        let Self::Watched {
            limit,
            rule,
            players,
            ..
        } = self
        else {
            return;
        };
        let player = player(players, index);
        if let Some(limit) = *limit
            && acts(input, player.actions, *rule)
        {
            player.idle = player.idle.step(Event::Input, now, limit).0;
        }
        player.actions = input.actions;
    }

    /// The match looks at the player at `index` (convenience wrapper with no deeds).
    #[cfg(test)]
    pub fn poll(&mut self, index: usize, presence: Presence, now: Instant) -> Action {
        match self.poll_with_activity(index, presence, Deeds::default(), now) {
            WatchAction::Keep => Action::Keep,
            WatchAction::Remove(_) => Action::Remove,
        }
    }

    /// The match looks at the player at `index`, with its own deeds so far in
    /// the latest trusted snapshot ([`Deeds`]). [RL2] A deed that rose since
    /// the last poll starts the zero-activity window again.
    pub fn poll_with_activity(
        &mut self,
        index: usize,
        presence: Presence,
        deeds: Deeds,
        now: Instant,
    ) -> WatchAction {
        let Self::Watched {
            limit,
            zero_activity,
            players,
            ..
        } = self
        else {
            return WatchAction::Keep;
        };
        let player = player(players, index);
        let new_deed = deeds.rose_from(&player.deeds);
        player.deeds = deeds;
        if let Some(limit) = *limit {
            let (idle, action) = player.idle.step(Event::Poll(presence), now, limit);
            player.idle = idle;
            if action == Action::Remove {
                player.quiet = Idle::Removed;
                return WatchAction::Remove(RemoveReason::NoInput { limit });
            }
        }
        if let Some(window) = *zero_activity {
            if new_deed {
                player.quiet = player.quiet.step(Event::Input, now, window).0;
            }
            let (quiet, action) = player.quiet.step(Event::Poll(presence), now, window);
            player.quiet = quiet;
            if action == Action::Remove {
                player.idle = Idle::Removed;
                return WatchAction::Remove(RemoveReason::ZeroActivity { window, deeds });
            }
        }
        WatchAction::Keep
    }

    /// A game connected for the place at `index`: its input-idle clock starts fresh,
    /// while any accumulated zero-activity play time is preserved so reconnecting
    /// cannot reset the mid-match engagement check.
    pub fn restart(&mut self, index: usize) {
        if let Self::Watched { players, .. } = self {
            let player = player(players, index);
            player.idle = Idle::FRESH;
            player.actions = 0;
        }
    }

    /// The match removes nobody.
    pub fn is_exempt(&self) -> bool {
        matches!(self, Self::Exempt)
    }
}

fn player(players: &mut Vec<Player>, index: usize) -> &mut Player {
    if players.len() <= index {
        players.resize(index + 1, Player::FRESH);
    }
    &mut players[index]
}

#[cfg(test)]
mod tests {
    use super::*;
    use survarium::v026g::match_msgs::WireTime;
    use session::v026g::match_kind::{BotsFrom, Entry, MissionLevel};
    use crate::v026g::drive::key::FIRE;

    const LIMIT: Duration = DEFAULT_LIMIT;

    fn secs(start: Instant, at: u64) -> Instant {
        start + Duration::from_secs(at)
    }

    /// Polls every second from `from` to `to` (seconds), all `presence`:
    /// the first second a removal came, if one did.
    fn polls(
        idle: &mut Idle,
        start: Instant,
        from: u64,
        to: u64,
        presence: Presence,
    ) -> Option<u64> {
        for at in from..=to {
            let (next, action) = idle.step(Event::Poll(presence), secs(start, at), LIMIT);
            *idle = next;
            if action == Action::Remove {
                return Some(at);
            }
        }
        None
    }

    fn input(rotation: [u8; 4], actions: u32) -> PlayerInput {
        PlayerInput {
            time: WireTime::tick(0),
            rotation,
            actions,
        }
    }

    #[test]
    fn three_minutes_of_play_without_input_remove_the_player() {
        let start = Instant::now();
        let mut idle = Idle::FRESH;
        assert_eq!(polls(&mut idle, start, 0, 179, Presence::Playing), None);
        assert_eq!(
            polls(&mut idle, start, 180, 300, Presence::Playing),
            Some(180)
        );
        assert_eq!(idle, Idle::Removed);
        // Removed is the end: neither input nor play changes it.
        let (after, action) = idle.step(Event::Input, secs(start, 301), LIMIT);
        assert_eq!((after, action), (Idle::Removed, Action::Keep));
        assert_eq!(polls(&mut idle, start, 302, 600, Presence::Playing), None);
    }

    #[test]
    fn any_input_starts_the_time_again() {
        let start = Instant::now();
        let mut idle = Idle::FRESH;
        assert_eq!(polls(&mut idle, start, 0, 170, Presence::Playing), None);
        idle = idle.step(Event::Input, secs(start, 170), LIMIT).0;
        // 170 + 180: not before.
        assert_eq!(polls(&mut idle, start, 171, 349, Presence::Playing), None);
        assert_eq!(
            polls(&mut idle, start, 350, 400, Presence::Playing),
            Some(350)
        );
    }

    #[test]
    fn loading_and_the_time_before_play_do_not_count() {
        // A game that loads for 10 minutes, then the countdown: away all
        // that time; its three minutes begin with play.
        let start = Instant::now();
        let mut idle = Idle::FRESH;
        assert_eq!(polls(&mut idle, start, 0, 600, Presence::Away), None);
        assert_eq!(idle, Idle::FRESH);
        assert_eq!(polls(&mut idle, start, 601, 780, Presence::Playing), None);
        assert_eq!(
            polls(&mut idle, start, 781, 800, Presence::Playing),
            Some(781)
        );
    }

    #[test]
    fn dead_time_and_gaps_in_its_game_pause_the_time() {
        // 100 s of play, 300 s dead (or its game not heard: both are
        // away), then 79 s of play keep it; the 80th removes it.
        let start = Instant::now();
        let mut idle = Idle::FRESH;
        assert_eq!(polls(&mut idle, start, 0, 100, Presence::Playing), None);
        assert_eq!(polls(&mut idle, start, 101, 400, Presence::Away), None);
        assert_eq!(
            idle,
            Idle::Paused {
                idle: Duration::from_secs(101)
            }
        );
        assert_eq!(polls(&mut idle, start, 401, 479, Presence::Playing), None);
        assert_eq!(
            polls(&mut idle, start, 480, 500, Presence::Playing),
            Some(480)
        );
    }

    #[test]
    fn an_input_while_away_starts_fresh() {
        let start = Instant::now();
        let mut idle = Idle::FRESH;
        assert_eq!(polls(&mut idle, start, 0, 150, Presence::Playing), None);
        assert_eq!(polls(&mut idle, start, 151, 160, Presence::Away), None);
        idle = idle.step(Event::Input, secs(start, 160), LIMIT).0;
        assert_eq!(idle, Idle::FRESH);
        assert_eq!(polls(&mut idle, start, 161, 340, Presence::Playing), None);
        assert_eq!(
            polls(&mut idle, start, 341, 400, Presence::Playing),
            Some(341)
        );
    }

    #[test]
    fn an_input_acts_when_the_view_turns_or_a_key_changes() {
        let still = [0, 0, 0, 0];
        for rule in [InputRule::AnyKey, InputRule::Pvb] {
            assert!(!acts(&input(still, 0x21), 0x21, rule));
            // -0 is no turn.
            assert!(!acts(&input([0, 0x80, 0, 0x80], 0), 0, rule));
            // The per-input flag is no key.
            assert!(!acts(&input(still, 0x21 | PER_INPUT_FLAG), 0x21, rule));
            // A move key's edge.
            assert!(acts(&input(still, 0x20), 0x21, rule));
            assert!(acts(&input(still, 0x21), 0x20, rule));
            // A turn of 1.0 (half 0x3C00) either way.
            assert!(acts(&input([0x00, 0x3C, 0, 0], 0), 0, rule));
            assert!(acts(&input([0, 0, 0x00, 0xBC], 0), 0, rule));
        }
    }

    /// [RL2] Against bots, FIRE, JUMP, CROUCH and SPRINT going down or up are no input on their own, whatever is held
    /// (a toggled crouch keeps 0x100 set); a move key's edge, a turn or another key's edge is. Other matches: any key, as
    /// before.
    #[test]
    fn against_bots_fire_jump_crouch_and_sprint_alone_are_no_input() {
        let still = [0, 0, 0, 0];
        let turn = [0x00, 0x3C, 0, 0];
        let (pvb, any) = (InputRule::Pvb, InputRule::AnyKey);
        for key in [FIRE, 0x10, 0x100, 0x200] {
            assert!(!acts(&input(still, key), 0, pvb), "{key:#x} down");
            assert!(!acts(&input(still, 0), key, pvb), "{key:#x} up");
            // Whatever is held with it: a move key, a toggled crouch, AIM.
            for held in [0x1, 0x2, 0x4, 0x8, 0x80, 0x100, 0x200] {
                assert!(!acts(&input(still, held | key), held, pvb), "{key:#x} with {held:#x} held");
            }
            // In any other match, an input as before.
            assert!(acts(&input(still, key), 0, any), "{key:#x}");
            assert!(acts(&input(still, 0), key, any), "{key:#x}");
        }
        // A move key going down or up, a turn, or another key's edge (reload, aim), FIRE in it or not: an input.
        for key in [0x1, 0x2, 0x4, 0x8, 0x40, 0x80] {
            assert!(acts(&input(still, key | FIRE), 0, pvb), "{key:#x}");
            assert!(acts(&input(still, FIRE), key | FIRE, pvb), "{key:#x}");
        }
        assert!(acts(&input(turn, FIRE), 0, pvb));
    }

    /// [RL2] Against bots, a player who only taps FIRE, standing and looking one way, is removed at the input limit, a
    /// toggled crouch held or not, and a move key held without a change; in any other match FIRE taps keep him as before.
    #[test]
    fn a_player_who_only_taps_fire_is_removed_at_the_input_limit() {
        let start = Instant::now();
        // Nothing held, a toggled crouch (0x100), forward held still (0x1).
        for held in [0, 0x100, 0x1] {
            let mut watch = Watch::new(
                Setting::default(),
                Setting::pvb_default(),
                Setting::Off,
                Setting::Off,
                MatchKind::WithBots(BotsFrom::Play),
            );
            let mut keys = held;
            watch.input(0, &input([0; 4], keys), start);
            for at in 0..=129 {
                if at % 2 == 0 {
                    keys ^= FIRE;
                    watch.input(0, &input([0; 4], keys), secs(start, at));
                }
                assert_eq!(
                    watch.poll_with_activity(0, Presence::Playing, Deeds::default(), secs(start, at)),
                    WatchAction::Keep,
                    "{held:#x} {at}"
                );
            }
            assert_eq!(
                watch.poll_with_activity(0, Presence::Playing, Deeds::default(), secs(start, 130)),
                WatchAction::Remove(RemoveReason::NoInput { limit: DEFAULT_PVB_LIMIT }),
                "{held:#x}"
            );
        }
        // A public match (PvP, 180 s): FIRE taps alone still keep the player.
        let mut watch = Watch::new(
            Setting::default(),
            Setting::pvb_default(),
            Setting::pvb_zero_activity_default(),
            Setting::Off,
            MatchKind::Normal,
        );
        let mut keys = 0;
        for at in 0..=600 {
            if at % 2 == 0 {
                keys ^= FIRE;
                watch.input(0, &input([0; 4], keys), secs(start, at));
            }
            assert_eq!(watch.poll(0, Presence::Playing, secs(start, at)), Action::Keep, "{at}");
        }
    }

    #[test]
    fn a_game_is_heard_while_it_shows_a_running_simulation() {
        let start = Instant::now();
        assert!(!heard(None, start));
        assert!(heard(Some(start), secs(start, 2)));
        assert!(!heard(
            Some(start),
            start + HEARD_WITHIN + Duration::from_millis(1)
        ));
    }

    #[test]
    fn the_watch_counts_only_inputs_that_act() {
        let start = Instant::now();
        let mut watch = Watch::new(
            Setting::default(),
            Setting::pvb_default(),
            Setting::pvb_zero_activity_default(),
            Setting::Off,
            MatchKind::Normal,
        );
        for at in 0..=170 {
            assert_eq!(
                watch.poll(0, Presence::Playing, secs(start, at)),
                Action::Keep
            );
        }
        // Keys held as they were and a still mouse: nothing done.
        watch.input(0, &input([0; 4], 0), secs(start, 170));
        assert_eq!(
            watch.poll(0, Presence::Playing, secs(start, 180)),
            Action::Remove
        );

        let mut watch = Watch::new(
            Setting::default(),
            Setting::pvb_default(),
            Setting::pvb_zero_activity_default(),
            Setting::Off,
            MatchKind::Normal,
        );
        for at in 0..=170 {
            watch.poll(1, Presence::Playing, secs(start, at));
        }
        watch.input(1, &input([0; 4], 0x4), secs(start, 170));
        assert_eq!(
            watch.poll(1, Presence::Playing, secs(start, 180)),
            Action::Keep
        );
        // Its other places are their own.
        assert_eq!(
            watch.poll(3, Presence::Playing, secs(start, 180)),
            Action::Keep
        );
    }

    #[test]
    fn a_private_room_or_the_setting_off_removes_nobody() {
        let start = Instant::now();
        for mut watch in [
            Watch::new(
                Setting::default(),
                Setting::pvb_default(),
                Setting::pvb_zero_activity_default(),
                Setting::Off,
                MatchKind::PrivateRoom,
            ),
            Watch::new(
                Setting::default(),
                Setting::Off,
                Setting::Off,
                Setting::Off,
                MatchKind::WithBots(BotsFrom::Play),
            ),
            Watch::new(
                Setting::default(),
                Setting::Off,
                Setting::Off,
                Setting::Off,
                MatchKind::WithBots(BotsFrom::Room(Entry::Pin)),
            ),
            Watch::new(
                Setting::Off,
                Setting::pvb_default(),
                Setting::pvb_zero_activity_default(),
                Setting::Off,
                MatchKind::Normal,
            ),
            Watch::new(
                Setting::Off,
                Setting::Off,
                Setting::Off,
                Setting::Off,
                MatchKind::PrivateRoom,
            ),
        ] {
            assert!(watch.is_exempt());
            for at in 0..=3_600 {
                assert_eq!(
                    watch.poll(0, Presence::Playing, secs(start, at)),
                    Action::Keep
                );
            }
        }
        assert!(
            !Watch::new(
                Setting::default(),
                Setting::pvb_default(),
                Setting::pvb_zero_activity_default(),
                Setting::Off,
                MatchKind::Normal,
            )
            .is_exempt()
        );
        assert!(
            !Watch::new(
                Setting::default(),
                Setting::pvb_default(),
                Setting::pvb_zero_activity_default(),
                Setting::Off,
                MatchKind::WithBots(BotsFrom::Play),
            )
            .is_exempt()
        );
        assert!(
            !Watch::new(
                Setting::default(),
                Setting::pvb_default(),
                Setting::pvb_zero_activity_default(),
                Setting::Off,
                MatchKind::WithBots(BotsFrom::Room(Entry::Pin)),
            )
            .is_exempt()
        );
    }

    #[test]
    fn pvb_enforces_shorter_input_limit_and_zero_activity_limit_for_play_and_room() {
        let start = Instant::now();
        for kind in [
            MatchKind::WithBots(BotsFrom::Play),
            MatchKind::WithBots(BotsFrom::Room(Entry::Pin)),
        ] {
            // 130 s without input removes with NoInput.
            let mut watch = Watch::new(
                Setting::default(),
                Setting::pvb_default(),
                Setting::pvb_zero_activity_default(),
                Setting::Off,
                kind,
            );
            let none = Deeds::default();
            for at in 0..=129 {
                assert_eq!(
                    watch.poll_with_activity(0, Presence::Playing, none, secs(start, at)),
                    WatchAction::Keep
                );
            }
            assert_eq!(
                watch.poll_with_activity(0, Presence::Playing, none, secs(start, 130)),
                WatchAction::Remove(RemoveReason::NoInput { limit: DEFAULT_PVB_LIMIT })
            );

            // Periodic movement/camera inputs prevent NoInput, but 300 s of
            // zero combat/objective activity removes with ZeroActivity.
            let mut watch = Watch::new(
                Setting::default(),
                Setting::pvb_default(),
                Setting::pvb_zero_activity_default(),
                Setting::Off,
                kind,
            );
            let mut keys = 0x1;
            for at in 0..=299 {
                if at % 30 == 0 {
                    keys ^= 0x4;
                    watch.input(0, &input([0; 4], keys), secs(start, at));
                }
                assert_eq!(
                    watch.poll_with_activity(0, Presence::Playing, none, secs(start, at)),
                    WatchAction::Keep
                );
            }
            assert_eq!(
                watch.poll_with_activity(0, Presence::Playing, none, secs(start, 300)),
                WatchAction::Remove(RemoveReason::ZeroActivity {
                    window: DEFAULT_PVB_ZERO_ACTIVITY,
                    deeds: none
                })
            );

            // [RL2] A deed starts the window again, never for good: a kill at 200 s keeps the player to 499 s, then 300 s
            // with no new deed remove him at 500 s.
            let mut watch = Watch::new(
                Setting::default(),
                Setting::pvb_default(),
                Setting::pvb_zero_activity_default(),
                Setting::Off,
                kind,
            );
            let mut keys = 0x1;
            let kill = Deeds { kills: 1, ..none };
            for at in 0..=499 {
                if at % 30 == 0 {
                    keys ^= 0x4;
                    watch.input(0, &input([0; 4], keys), secs(start, at));
                }
                let deeds = if at >= 200 { kill } else { none };
                assert_eq!(
                    watch.poll_with_activity(0, Presence::Playing, deeds, secs(start, at)),
                    WatchAction::Keep,
                    "{at}"
                );
            }
            assert_eq!(
                watch.poll_with_activity(0, Presence::Playing, kill, secs(start, 500)),
                WatchAction::Remove(RemoveReason::ZeroActivity {
                    window: DEFAULT_PVB_ZERO_ACTIVITY,
                    deeds: kill
                })
            );
        }
    }

    /// [RL2] Each own deed (kills, assists, hits dealt, batteries, score) starts the zero-activity window again; a death
    /// does not (the caller never counts one), dead time pauses it, and a score that falls is no deed.
    #[test]
    fn the_zero_activity_window_rolls_on_own_deeds_only() {
        let start = Instant::now();
        let none = Deeds::default();
        for deed in [
            Deeds { kills: 1, ..none },
            Deeds { assists: 1, ..none },
            Deeds { hits: 1, ..none },
            Deeds { batteries: 1, ..none },
            Deeds { score: 10, ..none },
        ] {
            let mut watch = Watch::new(
                Setting::default(),
                Setting::Off,
                Setting::pvb_zero_activity_default(),
                Setting::Off,
                MatchKind::WithBots(BotsFrom::Play),
            );
            let at = |watch: &mut Watch, s: u64, presence, deeds| {
                watch.poll_with_activity(0, presence, deeds, secs(start, s))
            };
            for s in 0..250 {
                assert_eq!(at(&mut watch, s, Presence::Playing, none), WatchAction::Keep);
            }
            // The deed at 250 s: 300 s of alive play from there.
            assert_eq!(at(&mut watch, 250, Presence::Playing, deed), WatchAction::Keep);
            // Dead from 300 to 400 s (a death, no deed): paused, not started again.
            for s in 300..400 {
                assert_eq!(at(&mut watch, s, Presence::Away, deed), WatchAction::Keep);
            }
            for s in 400..650 {
                assert_eq!(at(&mut watch, s, Presence::Playing, deed), WatchAction::Keep, "{deed:?} {s}");
            }
            assert_eq!(
                at(&mut watch, 650, Presence::Playing, deed),
                WatchAction::Remove(RemoveReason::ZeroActivity {
                    window: DEFAULT_PVB_ZERO_ACTIVITY,
                    deeds: deed
                })
            );
        }
        // A score that falls (a suicide's penalty) is no deed; points earned after it are.
        let mut watch = Watch::new(
            Setting::default(),
            Setting::Off,
            Setting::pvb_zero_activity_default(),
            Setting::Off,
            MatchKind::WithBots(BotsFrom::Play),
        );
        let score = |score| Deeds { score, ..Deeds::default() };
        assert_eq!(watch.poll_with_activity(0, Presence::Playing, score(10), secs(start, 0)), WatchAction::Keep);
        assert_eq!(watch.poll_with_activity(0, Presence::Playing, score(5), secs(start, 100)), WatchAction::Keep);
        // From 5 back to 10: the score rose, a deed (the window from 200 s).
        assert_eq!(watch.poll_with_activity(0, Presence::Playing, score(10), secs(start, 200)), WatchAction::Keep);
        assert_eq!(watch.poll_with_activity(0, Presence::Playing, score(10), secs(start, 499)), WatchAction::Keep);
        assert!(matches!(
            watch.poll_with_activity(0, Presence::Playing, score(10), secs(start, 500)),
            WatchAction::Remove(RemoveReason::ZeroActivity { .. })
        ));
    }

    /// [RL2] A deed that arrives while the player is dead (a kill or an assist booked after his death, a battery his team
    /// scores...) starts the window again: from his respawn he has a full 300 s of alive play.
    #[test]
    fn a_deed_while_dead_gives_a_full_window_from_the_respawn() {
        let start = Instant::now();
        let mut watch = Watch::new(
            Setting::default(),
            Setting::Off,
            Setting::pvb_zero_activity_default(),
            Setting::Off,
            MatchKind::WithBots(BotsFrom::Play),
        );
        let none = Deeds::default();
        let kill = Deeds { kills: 1, ..none };
        let at = |watch: &mut Watch, s: u64, presence, deeds| watch.poll_with_activity(0, presence, deeds, secs(start, s));
        // 280 s alive with no deed, then dead from 280 to 320 s; the kill shows at 300 s, while he is dead.
        for s in 0..280 {
            assert_eq!(at(&mut watch, s, Presence::Playing, none), WatchAction::Keep);
        }
        for s in 280..300 {
            assert_eq!(at(&mut watch, s, Presence::Away, none), WatchAction::Keep);
        }
        for s in 300..320 {
            assert_eq!(at(&mut watch, s, Presence::Away, kill), WatchAction::Keep);
        }
        // Back at 320 s: 300 s of alive play from there, to 619 s; removed at 620 s.
        for s in 320..620 {
            assert_eq!(at(&mut watch, s, Presence::Playing, kill), WatchAction::Keep, "{s}");
        }
        assert_eq!(
            at(&mut watch, 620, Presence::Playing, kill),
            WatchAction::Remove(RemoveReason::ZeroActivity {
                window: DEFAULT_PVB_ZERO_ACTIVITY,
                deeds: kill
            })
        );
    }

    #[test]
    fn a_game_connected_again_starts_fresh() {
        let start = Instant::now();
        let mut watch = Watch::new(
            Setting::default(),
            Setting::pvb_default(),
            Setting::pvb_zero_activity_default(),
            Setting::Off,
            MatchKind::Normal,
        );
        for at in 0..=170 {
            watch.poll(0, Presence::Playing, secs(start, at));
        }
        watch.restart(0);
        assert_eq!(
            watch.poll(0, Presence::Playing, secs(start, 171)),
            Action::Keep
        );
        assert_eq!(
            watch.poll(0, Presence::Playing, secs(start, 200)),
            Action::Keep
        );
        assert_eq!(
            watch.poll(0, Presence::Playing, secs(start, 351)),
            Action::Remove
        );
    }

    #[test]
    fn the_setting_reads_off_or_seconds() {
        assert_eq!(Setting::parse(None), Setting::After(DEFAULT_LIMIT));
        assert_eq!(Setting::parse(Some(" ")), Setting::After(DEFAULT_LIMIT));
        assert_eq!(Setting::parse(Some("OFF")), Setting::Off);
        assert_eq!(Setting::parse(Some("0")), Setting::Off);
        assert_eq!(
            Setting::parse(Some("240")),
            Setting::After(Duration::from_secs(240))
        );
        assert_eq!(Setting::parse(Some("5")), Setting::After(LEAST_LIMIT));
        assert_eq!(Setting::parse(Some("soon")), Setting::After(DEFAULT_LIMIT));

        assert_eq!(
            Setting::parse_pvb_anti_afk(None),
            Setting::After(DEFAULT_PVB_LIMIT)
        );
        assert_eq!(Setting::parse_pvb_anti_afk(Some("off")), Setting::Off);
        assert_eq!(
            Setting::parse_pvb_anti_afk(Some("10")),
            Setting::After(LEAST_PVB_LIMIT)
        );
        assert_eq!(
            Setting::parse_pvb_zero_activity(None),
            Setting::After(DEFAULT_PVB_ZERO_ACTIVITY)
        );
        assert_eq!(Setting::parse_pvb_zero_activity(Some("0")), Setting::Off);
        assert_eq!(
            Setting::parse_pvb_zero_activity(Some("15")),
            Setting::After(LEAST_PVB_ZERO_ACTIVITY)
        );
    }

    /// A mission watches nobody unless it is told to; told to, it asks for input alone, never for a deed: a player who
    /// lies in wait and looks about stays for as long as he likes.
    #[test]
    fn a_mission_watches_input_alone_and_only_when_it_is_told_to() {
        let start = Instant::now();
        let watch = |mission| {
            Watch::new(
                Setting::default(),
                Setting::pvb_default(),
                Setting::pvb_zero_activity_default(),
                mission,
                MatchKind::Mission { level: MissionLevel::default() },
            )
        };
        assert!(watch(Setting::parse_mission_anti_afk(None)).is_exempt());

        let mut on = watch(Setting::parse_mission_anti_afk(Some("130")));
        for at in 0..=900 {
            if at % 120 == 0 {
                // A view turn every two minutes: nothing shot, nothing scored.
                on.input(0, &input([1, 0, 0, 0], 0), secs(start, at));
            }
            let kept = on.poll_with_activity(0, Presence::Playing, Deeds::default(), secs(start, at));
            assert_eq!(kept, WatchAction::Keep, "{at}");
        }
        let gone = on.poll_with_activity(0, Presence::Playing, Deeds::default(), secs(start, 1_100));
        assert_eq!(gone, WatchAction::Remove(RemoveReason::NoInput { limit: DEFAULT_PVB_LIMIT }));
    }
}
