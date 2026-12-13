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
use survarium::v026g::drops::{self, Drops, ItemLevels, Rng};
use survarium::v026g::maps::{self, MapId, MapMode};
use survarium::v026g::quests::FACTIONS;

use super::account::Account;
use super::pay;
use super::rewards::{self, Terms};

pub use super::persist::offline::{
    Journal, JournalId, Login, Waiting, account_copy, read_account_copy,
};

/// Unix seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnixTime(pub u64);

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
        // Hex digits only: `parse`.
        std::str::from_utf8(&self.0).unwrap_or_default()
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
        let mut take = |n: usize| -> Result<&[u8], Refusal> {
            let (taken, after) = rest.split_at_checked(n).ok_or(Refusal::Unreadable)?;
            rest = after;
            Ok(taken)
        };
        let u64_ = |bytes: &[u8]| u64::from_le_bytes(bytes.try_into().unwrap_or_default());
        let u32_ = |bytes: &[u8]| u32::from_le_bytes(bytes.try_into().unwrap_or_default());
        let u16_ = |bytes: &[u8]| u16::from_le_bytes(bytes.try_into().unwrap_or_default());
        let start = UnixTime(u64_(take(8)?));
        let end = UnixTime(u64_(take(8)?));
        let map = MapId::new(u16_(take(2)?));
        let silver = u32_(take(4)?);
        let experience = u32_(take(4)?);
        let faction = take(1)?[0];
        let points = u32_(take(4)?);
        let reputation = match (faction, points) {
            (0, 0) => None,
            (faction, points) => Some(Reputation {
                faction: Faction::new(faction).ok_or(Refusal::Unreadable)?,
                points,
            }),
        };
        let drop = match take(1)?[0] {
            0 => None,
            1 => Some(drops::Drop {
                dict_id: u16_(take(2)?),
                count: u32_(take(4)?),
                rarity: take(1)?[0],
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
}

/// What the real server did with one record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Added to the account; the cutoff is its end now.
    Taken,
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
    /// Its map is no map played against bots (`pvb::MAPS`).
    NotABotMap,
    /// Shorter than [`SHORTEST`].
    TooShort,
    /// It ends later than the real server's clock (and [`CLOCKS_APART`]).
    InTheFuture,
    /// It overlaps another record, or the last match taken (it starts
    /// before the cutoff).
    Overlaps,
    /// It pays more than one match against bots on its map can
    /// ([`Ceiling`]).
    Silver,
    Experience,
    Reputation,
    /// An item no drop against bots gives, or not as it is.
    Drop,
}

impl Verdict {
    /// Its byte in the sync's answer.
    pub fn code(self) -> u8 {
        match self {
            Self::Taken => 0,
            Self::Before => 1,
            Self::Refused(refusal) => 2 + refusal as u8,
        }
    }

    pub fn of_code(code: u8) -> Option<Self> {
        use Refusal::*;
        const REFUSALS: [Refusal; 10] = [
            Unreadable,
            MoreThanOneDrop,
            NotABotMap,
            TooShort,
            InTheFuture,
            Overlaps,
            Silver,
            Experience,
            Reputation,
            Drop,
        ];
        match code {
            0 => Some(Self::Taken),
            1 => Some(Self::Before),
            code => REFUSALS
                .get(usize::from(code - 2))
                .map(|&refusal| Self::Refused(refusal)),
        }
    }
}

/// The shortest match taken: a match against bots pays only at its own end
/// (`rewards::MatchEnd::is_own_end`), and no mode ends sooner.
pub const SHORTEST: u64 = 60;

/// How far ahead of the real server's clock a player's clock may be: a
/// match that ends later than that is refused, so a clock set ahead never
/// moves the cutoff past matches still to come.
pub const CLOCKS_APART: u64 = 10 * 60;

/// The most one match against bots on a map pays, by the rules the real
/// server pays its own by ([`Terms`]: the share of a match against bots,
/// its levels' cap and rates, the flat silver for staying to the end):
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
        // The highest of the levels a match against bots pays at.
        let (mut money_k, mut experience_k, mut reputation_k) = (0.0_f64, 0.0_f64, 0.0_f64);
        for level in 0..=terms.pvb_max_reward_level {
            let rate = f64::from(terms.money_rate.at(level)) / 100.0;
            if let Some(multipliers) = Dictionary::shared().match_level(usize::from(level)) {
                money_k = money_k.max(pay::multiplier(multipliers.money_k) * rate);
                experience_k = experience_k.max(pay::multiplier(multipliers.experience_k));
                reputation_k = reputation_k.max(pay::multiplier(multipliers.reputation_k));
            }
        }
        let share = terms.pvb_pay.clamp(0.0, 1.0);
        let finish = terms
            .pvb_finish_silver
            .unwrap_or_else(|| (f64::from(terms.finish_silver) * share).round() as u32);
        let at_most = |value: f64| value.min(f64::from(u32::MAX)) as u32;
        Self {
            silver: at_most(pay::cell(rows.money, money_k * share)).saturating_add(finish),
            experience: at_most(pay::cell(
                rows.experience,
                experience_k * f64::from(terms.experience_rate) * share,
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
/// the dropped item) and the cutoff moves to its end. Nothing else of the
/// account is touched. The verdicts are in the order of `records`.
pub fn take(
    account: &mut Account,
    records: &[Result<BotMatch, Refusal>],
    terms: &Terms,
    rng: &mut Rng,
) -> Vec<Verdict> {
    let now = UnixTime(terms.now);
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
    for (index, record) in by_end {
        let cutoff = account.offline_cutoff;
        if cutoff.is_some_and(|cutoff| record.end <= cutoff) {
            continue;
        }
        let overlaps = cutoff.is_some_and(|cutoff| record.start < cutoff)
            || readable.iter().any(|&(other, played)| {
                other != index && played.start < record.end && record.start < played.end
            });
        let refusal = refuses(record, overlaps, now, terms);
        verdicts[index] = match refusal {
            Some(refusal) => Verdict::Refused(refusal),
            None => {
                give(account, record, rng);
                account.offline_cutoff = Some(record.end);
                Verdict::Taken
            }
        };
    }
    verdicts
}

/// Why `record` is refused, if it is.
fn refuses(record: &BotMatch, overlaps: bool, now: UnixTime, terms: &Terms) -> Option<Refusal> {
    let Some(map) = super::pvb::MAPS
        .contains(&record.map)
        .then(|| maps::map_mode(record.map))
        .flatten()
    else {
        return Some(Refusal::NotABotMap);
    };
    if record.end.0.saturating_sub(record.start.0) < SHORTEST {
        return Some(Refusal::TooShort);
    }
    if record.end.0 > now.0.saturating_add(CLOCKS_APART) {
        return Some(Refusal::InTheFuture);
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
    let table = &Drops::shared().drop_card;
    let levels = ItemLevels::AtMost(terms.pvb_drop_levels.weights());
    if record
        .drop
        .is_some_and(|drop| !table.could_give(Dictionary::shared(), &drop, levels))
    {
        return Some(Refusal::Drop);
    }
    None
}

/// What `record` paid, added to `account`.
fn give(account: &mut Account, record: &BotMatch, rng: &mut Rng) {
    account.generic_money = account.generic_money.saturating_add(record.silver);
    rewards::pay_levels(account, record.experience);
    if let Some(reputation) = record.reputation {
        account.add_reputation(reputation.faction.get(), reputation.points);
    }
    if let Some(drop) = &record.drop {
        rewards::give_drop(account, drop, rng);
    }
    account.sync_kits();
}
