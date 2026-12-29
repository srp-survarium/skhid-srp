//! Offline mode (`docs/notes/offline-mode.md`): what a match against bots on
//! a player's own server (`srp_offline`) paid, as it goes to the real server
//! ([`BotMatch`], one record), and what the real server takes of it
//! ([`take`]): the light checks, then the silver, the experience, the
//! reputation and the dropped item, behind the account's cutoff. Nothing
//! else of an offline account goes back.
//!
//! The journal the records wait in, and the account's copy that comes back,
//! are the database's ([`super::persist::offline`]).

#![forbid(unsafe_code)]

use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::drops::{self, Drops, Rng};
use survarium::v026g::maps::{self, MapId, MapMode};
use survarium::v026g::quests::FACTIONS;

use super::account::Account;
use super::match_kind::{BotsFrom, Entry};
use super::pay;
use super::pvb;
use super::rewards::{self, Terms};

pub use super::persist::offline::{
    Journal, JournalId, Login, Waiting, account_copy, read_account_copy,
};

/// Unix seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnixTime(pub u64);

impl UnixTime {
    /// `seconds` later (earlier when negative).
    pub fn shifted(self, seconds: i64) -> Self {
        Self(self.0.saturating_add_signed(seconds))
    }
}

/// A password's digest as the game sends it (40 lower-case hex characters,
/// `crate::password::is_sha1_digest`): the account's secret.
#[derive(Clone, PartialEq, Eq)]
pub struct Digest([u8; 40]);

impl Digest {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        crate::password::is_sha1_digest(bytes)
            .then(|| bytes.try_into().ok().map(Self))
            .flatten()
    }

    pub fn as_bytes(&self) -> &[u8; 40] {
        &self.0
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.0).expect("hex digits only: `parse`")
    }
}

impl std::fmt::Debug for Digest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Digest(secret)")
    }
}

/// A faction whose quests an account takes, 1 to 4 ([`FACTIONS`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Faction(u8);

impl Faction {
    pub fn new(faction: u8) -> Option<Self> {
        FACTIONS.contains(&faction).then_some(Self(faction))
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// What a match paid in reputation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reputation {
    pub faction: Faction,
    pub points: u32,
}

/// One settled match against bots, as the offline server's journal keeps it
/// and the real server takes it: its rewards only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BotMatch {
    pub start: UnixTime,
    /// Not before `start`.
    pub end: UnixTime,
    /// Its map, which names its mode (`maps_dict`).
    pub map: MapId,
    /// The silver of the match itself: its rows, its share of the flat
    /// silver for staying to the end, the items' bonus (`rewards::Reward::
    /// money`); not what a level reached pays, which the real server pays.
    pub silver: u32,
    /// Its experience (`rewards::Reward::experience`).
    pub experience: u32,
    /// None: no faction chosen, or none paid.
    pub reputation: Option<Reputation>,
    /// Its drop, as rolled (the rarity the table rolled).
    pub drop: Option<drops::Drop>,
}

/// The longest record ([`BotMatch::record`]); a record of the wire is at most
/// 255 bytes.
const RECORD: usize = 8 + 8 + 2 + 4 + 4 + 1 + 4 + 1 + (2 + 4 + 1);

impl BotMatch {
    /// The record: little-endian `start u64, end u64, map u16, silver u32,
    /// experience u32, faction u8 (0: none), reputation u32, drops u8 (0 or
    /// 1)`, then a drop's `dict id u16, count u32, rarity u8`.
    pub fn record(&self) -> Vec<u8> {
        let mut record = Vec::with_capacity(RECORD);
        record.extend(self.start.0.to_le_bytes());
        record.extend(self.end.0.to_le_bytes());
        record.extend(self.map.get().to_le_bytes());
        record.extend(self.silver.to_le_bytes());
        record.extend(self.experience.to_le_bytes());
        let (faction, points) = self.reputation.map_or((0, 0), |reputation| {
            (reputation.faction.get(), reputation.points)
        });
        record.push(faction);
        record.extend(points.to_le_bytes());
        match &self.drop {
            None => record.push(0),
            Some(drop) => {
                record.push(1);
                record.extend(drop.dict_id.to_le_bytes());
                record.extend(drop.count.to_le_bytes());
                record.push(drop.rarity);
            }
        }
        record
    }

    /// A record read; what no record of [`Self::record`] is, refused.
    pub fn parse(record: &[u8]) -> Result<Self, Refusal> {
        let mut rest = record;
        let start = UnixTime(u64::from_le_bytes(first(&mut rest)?));
        let end = UnixTime(u64::from_le_bytes(first(&mut rest)?));
        let map = MapId::new(u16::from_le_bytes(first(&mut rest)?));
        let silver = u32::from_le_bytes(first(&mut rest)?);
        let experience = u32::from_le_bytes(first(&mut rest)?);
        let [faction] = first(&mut rest)?;
        let points = u32::from_le_bytes(first(&mut rest)?);
        let reputation = match (faction, points) {
            (0, 0) => None,
            (faction, points) => Some(Reputation {
                faction: Faction::new(faction).ok_or(Refusal::Unreadable)?,
                points,
            }),
        };
        let drop = match first(&mut rest)? {
            [0] => None,
            [1] => Some(drops::Drop {
                dict_id: u16::from_le_bytes(first(&mut rest)?),
                count: u32::from_le_bytes(first(&mut rest)?),
                rarity: first::<1>(&mut rest)?[0],
            }),
            _ => return Err(Refusal::MoreThanOneDrop),
        };
        if !rest.is_empty() || end < start {
            return Err(Refusal::Unreadable);
        }
        Ok(Self {
            start,
            end,
            map,
            silver,
            experience,
            reputation,
            drop,
        })
    }

    /// The same match, its times `seconds` later (earlier when negative): read on another clock.
    pub fn shifted(self, seconds: i64) -> Self {
        Self {
            start: self.start.shifted(seconds),
            end: self.end.shifted(seconds),
            ..self
        }
    }
}

/// The first `N` bytes of `rest`, which then starts after them.
fn first<const N: usize>(rest: &mut &[u8]) -> Result<[u8; N], Refusal> {
    let (taken, after) = rest.split_first_chunk::<N>().ok_or(Refusal::Unreadable)?;
    *rest = after;
    Ok(*taken)
}

/// What the real server did with one record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Added to the account, its drop with it; the cutoff is its end now.
    Taken,
    /// Added to the account but its drop, an item no drop against bots gives (or not as it is, as
    /// the real server's tables have it now); the cutoff is its end now.
    TakenWithoutItsDrop,
    /// It ended at the account's cutoff or before: taken already, or older.
    Before,
    Refused(Refusal),
}

/// Why a record was refused. Each is logged and the record skipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No record of [`BotMatch::record`].
    Unreadable,
    MoreThanOneDrop,
    /// Its map is no map an offline server's match against bots is played on ([`MADE_AT`]).
    NotABotMap,
    /// Shorter than [`SHORTEST`].
    TooShort,
    /// It overlaps another record, or the last match taken (it starts
    /// before the cutoff).
    Overlaps,
    /// It pays more than one match against bots on its map can
    /// ([`Ceiling`]).
    Silver,
    Experience,
    Reputation,
}

/// Each refusal, by its place in the sync's answer (`Verdict::code`).
const REFUSALS: [Refusal; 8] = [
    Refusal::Unreadable,
    Refusal::MoreThanOneDrop,
    Refusal::NotABotMap,
    Refusal::TooShort,
    Refusal::Overlaps,
    Refusal::Silver,
    Refusal::Experience,
    Refusal::Reputation,
];

impl Verdict {
    /// Its byte in the sync's answer.
    pub fn code(self) -> u8 {
        match self {
            Self::Taken => 0,
            Self::Before => 1,
            Self::TakenWithoutItsDrop => 2,
            Self::Refused(refusal) => 3 + refusal as u8,
        }
    }

    pub fn of_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Taken),
            1 => Some(Self::Before),
            2 => Some(Self::TakenWithoutItsDrop),
            code => REFUSALS
                .get(usize::from(code - 3))
                .map(|&refusal| Self::Refused(refusal)),
        }
    }
}

/// Where an offline server's matches against bots are made: Player vs Bots and the rooms its player makes. It has no
/// public rooms (`lobby_server::v026g::Profile::Offline`), so none is [`BotsFrom::Standing`]'s.
const MADE_AT: [BotsFrom; 3] = [BotsFrom::Play, BotsFrom::Room(Entry::Pin), BotsFrom::Room(Entry::Open)];

/// The shortest match taken: a match against bots pays only at its own end
/// (`rewards::MatchEnd::is_own_end`), and no mode ends sooner.
pub const SHORTEST: u64 = 60;

/// The most one match against bots on a map pays, by the rules the real
/// server pays its own by (the common payout and finish bonus in [`Terms`]),
/// as if every enemy a match can hold ([`crate::MAX_PLAYERS_PER_MATCH`] less the player) were killed by the player at
/// each of its respawns for the whole of the map's time, each kill with
/// the activity the dearest event scores, and the match won.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ceiling {
    pub silver: u32,
    pub experience: u32,
    pub reputation: u32,
}

impl Ceiling {
    pub fn of(map: &MapMode, terms: &Terms) -> Self {
        let enemies = (crate::MAX_PLAYERS_PER_MATCH - 1) as f64;
        let lives = f64::from(map.match_time / map.respawn_time.max(1) + 1);
        let dearest = terms.score_weights.iter().copied().fold(0.0_f32, f32::max);
        let rows = terms
            .kill
            .plus(pay::ACTIVITY_PER_SCORE.times(f64::from(dearest)))
            .times(enemies * lives)
            .plus(pay::ACTIVITY_WON);
        let money_k = pay::multiplier(terms.multipliers.money_k) * f64::from(terms.money_rate) / 100.0;
        let experience_k = pay::multiplier(terms.multipliers.experience_k);
        let reputation_k = pay::multiplier(terms.multipliers.reputation_k);
        let at_most = |value: f64| value.min(f64::from(u32::MAX)) as u32;
        Self {
            silver: at_most(pay::cell(rows.money, money_k)).saturating_add(terms.finish_silver),
            experience: at_most(pay::cell(
                rows.experience,
                experience_k * f64::from(terms.experience_rate),
            )),
            reputation: at_most(pay::cell(
                rows.reputation,
                reputation_k * f64::from(terms.reputation_rate) / 100.0,
            )),
        }
    }
}

/// The real server takes what offline matches paid into `account`: each
/// record that ended after the account's cutoff, in the order of their
/// ends, unless it is refused ([`Refusal`]); what it takes it adds (the
/// silver, the experience and what the levels reached pay, the reputation,
/// and the dropped item unless no drop against bots gives it) and the cutoff
/// moves to its end. Nothing else of the account is touched. The records'
/// times are the real server's clock (the sync's request shifts them). The
/// verdicts are in the order of `records`.
pub fn take(
    account: &mut Account,
    records: &[Result<BotMatch, Refusal>],
    terms: &Terms,
    rng: &mut Rng,
) -> Vec<Verdict> {
    let readable: Vec<(usize, &BotMatch)> = records
        .iter()
        .enumerate()
        .filter_map(|(index, record)| record.as_ref().ok().map(|record| (index, record)))
        .collect();
    let mut verdicts: Vec<Verdict> = records
        .iter()
        .map(|record| match record {
            Ok(_) => Verdict::Before,
            Err(refusal) => Verdict::Refused(*refusal),
        })
        .collect();
    let mut by_end = readable.clone();
    by_end.sort_by_key(|&(index, record)| (record.end, index));
    let table = &Drops::shared().drop_card;
    // An offline record carries the drop, not the equipment worn in that match.
    // All three levels can be earned. Keep the table, rarity and quantity checks.
    for (index, record) in by_end {
        let cutoff = account.offline_cutoff;
        if cutoff.is_some_and(|cutoff| record.end <= cutoff) {
            continue;
        }
        let overlaps = cutoff.is_some_and(|cutoff| record.start < cutoff)
            || readable.iter().any(|&(other, played)| {
                other != index && played.start < record.end && record.start < played.end
            });
        verdicts[index] = match refuses(record, overlaps, terms) {
            Some(refusal) => Verdict::Refused(refusal),
            None => {
                let drop = record
                    .drop
                    .filter(|drop| table.could_give(Dictionary::shared(), drop));
                give(account, record, drop.as_ref(), rng);
                account.offline_cutoff = Some(record.end);
                match (record.drop, drop) {
                    (Some(_), None) => Verdict::TakenWithoutItsDrop,
                    _ => Verdict::Taken,
                }
            }
        };
    }
    verdicts
}

/// Why `record` is refused, if it is (its drop is judged apart, [`take`]).
fn refuses(record: &BotMatch, overlaps: bool, terms: &Terms) -> Option<Refusal> {
    // The record names the map alone, not the version of a free-for-all: `pvb::maps`, not `pvb::plays`.
    let Some(map) = MADE_AT
        .iter()
        .any(|&from| pvb::maps(from).contains(&record.map))
        .then(|| maps::map_mode(record.map))
        .flatten()
    else {
        return Some(Refusal::NotABotMap);
    };
    if record.end.0.saturating_sub(record.start.0) < SHORTEST {
        return Some(Refusal::TooShort);
    }
    if overlaps {
        return Some(Refusal::Overlaps);
    }
    let ceiling = Ceiling::of(map, terms);
    if record.silver > ceiling.silver {
        return Some(Refusal::Silver);
    }
    if record.experience > ceiling.experience {
        return Some(Refusal::Experience);
    }
    if record
        .reputation
        .is_some_and(|reputation| reputation.points > ceiling.reputation)
    {
        return Some(Refusal::Reputation);
    }
    None
}

/// What `record` paid, added to `account`, with `drop`, its drop if it is given.
fn give(account: &mut Account, record: &BotMatch, drop: Option<&drops::Drop>, rng: &mut Rng) {
    account.generic_money = account.generic_money.saturating_add(record.silver);
    rewards::pay_levels(account, record.experience);
    if let Some(reputation) = record.reputation {
        account.add_reputation(reputation.faction.get(), reputation.points);
    }
    if let Some(drop) = drop {
        rewards::give_drop(account, drop, rng);
    }
    account.sync_kits();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record is taken on the maps an offline server's match against bots is played on, the bots' table's
    /// (`pvb::MAPS`; its tests say which those are), and on no other.
    #[test]
    fn a_record_on_a_map_without_bots_is_refused() {
        let terms = Terms::at(0);
        for map in maps::all() {
            let record = BotMatch {
                start: UnixTime(1_000),
                end: UnixTime(1_000 + SHORTEST),
                map: map.id,
                silver: 0,
                experience: 0,
                reputation: None,
                drop: None,
            };
            let refusal = (!pvb::MAPS.contains(&map.id)).then_some(Refusal::NotABotMap);
            assert_eq!(refuses(&record, false, &terms), refusal, "{}", map.id);
        }
    }
}
