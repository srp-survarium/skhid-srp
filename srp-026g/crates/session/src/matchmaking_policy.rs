//! Where a late joiner of a match being played goes ([`place_joiner`]; the
//! owner's of 2026-10-19, after a 4 v 8): the side with fewer players; of
//! two alike in that, the side it played on in that match before; then the
//! one that counts for less; then side 0. In an open room's match a joiner
//! with a strong player goes to the side that keeps the strong the more
//! even, up to [`STRONG_JOIN_APART`] players ahead ([`place_open_joiner`];
//! the owner's of 2026-11-09). A room's match (`lobby-server`'s `rooms`) takes a member who comes while it
//! is played so, until [`LOAD_MARGIN`]
//! is left of it (the owner's of 2026-10-17: the queue's late joins, their
//! scoring across matches and their patience went with the queue).

use std::num::NonZeroUsize;
use std::time::Duration;

use crate::Strength;

/// A match takes late joiners until this is left of it (the owner's of
/// 2026-10-19); one who comes in its last seconds waits in the room for the
/// next. A joiner still loading when the match ends is safe: its loading
/// screen has set the map name the results screen reads (`results.md` §6,
/// hazard 10, is a game that never loaded a match).
pub const LOAD_MARGIN: Duration = Duration::from_secs(30);

/// Why a match being played takes no late joiner now, as the match server
/// knows it (`match.md` §32, §33). A room's waiting member is told it
/// (`rooms.md`, late joins).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    /// A joiner is on its way in: its place is reserved and not entered
    /// yet, or a game of the match is still installing it. One at a time.
    Joining,
    /// A game of the match is loading (at its start, or one that came
    /// again), for 30 s at most (the match server's `LOADING_GRACE`), or
    /// the match has not begun its countdown.
    Loading,
    /// [`LOAD_MARGIN`] or less is left of it.
    LastSeconds,
    /// It is ending: its mode's rule has its end, or it has its result.
    Ending,
    /// Every roster place of it is taken.
    Full,
    /// Every game a joiner could take its first world from had its last
    /// world refused by the match server's check: none can be had until
    /// one passes again (`match.md` section 36); or kept newcomers out by
    /// not installing their places, until another game comes (section 33).
    NoWorld,
    /// A match with bots where every player is alone, and its leader has
    /// [`OWN_JOIN_UNTIL`] of the goal ([`race_late`]): whoever comes plays
    /// the next match.
    RaceLate,
}

/// The share of the goal, as numerator and denominator, at which the leader
/// of a match with bots where every player is alone closes it to late
/// joiners: two thirds, whatever the mode counts (20 of 30 kills, 120 of
/// 180 s, 20 of 30 ladder kills).
pub const OWN_JOIN_UNTIL: (u32, u32) = (2, 3);

/// Whether a race whose leader has `leader` of `goal` is too far gone to
/// join: [`OWN_JOIN_UNTIL`] of it or more. Both in the mode's own unit. A
/// goal of 0 is none (`rules::ffa_finished` reads it so): never late.
pub fn race_late(leader: u32, goal: u32) -> bool {
    let (part, whole) = OWN_JOIN_UNTIL;
    goal != 0 && u64::from(leader) * u64::from(whole) >= u64::from(goal) * u64::from(part)
}

/// The most players a side may be ahead of the other by after a strong late
/// joiner goes to it to keep the strong even ([`place_open_joiner`]; the
/// owner's of 2026-11-09: "let's allow 6vs4 (but never 7vs4)").
pub const STRONG_JOIN_APART: usize = 2;

/// A side of a match being played, or a joiner: its players and what they
/// count for together beside being there (their K/Ds, `crate::Strength`),
/// and how many of them are strong (`crate::v026g::level_stats::STRONG`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Worth {
    pub players: usize,
    pub strength: Strength,
    pub strong: usize,
}

impl Worth {
    /// The players who count for these strengths.
    pub fn of(strengths: impl IntoIterator<Item = Strength>) -> Self {
        strengths
            .into_iter()
            .fold(Self::default(), |worth, each| worth.with(each))
    }

    /// These and one more player who counts for `each`.
    pub fn with(self, each: Strength) -> Self {
        Self {
            players: self.players + 1,
            strength: self.strength + each,
            strong: self.strong + usize::from(each >= crate::v026g::level_stats::STRONG),
        }
    }
}

/// How a player is put into a match being played ([`place_joiner`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LateRule {
    /// The most players of a side.
    pub capacity: usize,
    /// The roster places the match has left.
    pub room: usize,
    /// What a player counts for by being there.
    pub player_value: Strength,
    /// What each side's lead counts for; nothing for the side that trails.
    pub lead: [Strength; 2],
    /// Each side's places whose players are not in the match now but keep
    /// them (a game that broke: Play takes it back there). They count
    /// against `capacity`, not as players of the side: a joiner never
    /// fills a side one of them comes back to. Their strong players count
    /// as the side's for a strong joiner ([`place_open_joiner`]).
    pub kept: [Worth; 2],
}

/// Who goes into a match being played, and on which side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatePlacement {
    /// Joiner index and team.
    pub assignments: Vec<(usize, u8)>,
    /// The sides with them.
    pub sides: [Worth; 2],
    /// What the sides count for apart, side 0 less side 1, before and with
    /// them: players, strengths and the lead together (for the log; the
    /// side is chosen by players first, [`place_joiner`]).
    pub apart_before: Strength,
    pub apart_after: Strength,
}

/// Where a match being played, whose sides are `sides` now, takes `joiner`
/// (the owner's of 2026-10-19: players, then the previous team, then the
/// balance):
/// 1. the side with fewer players in the match (a room's match went to
///    4 v 8, its four strong and leading);
/// 2. of two alike in that, `previous`: the side the joiner played on in
///    this match before (it left, or its game was gone for good);
/// 3. then the one that counts for less (players, strengths and the lead);
/// 4. then side 0.
///
/// Only that side being full (`capacity`) with it, and the match's `room`,
/// stop it.
pub fn place_joiner(
    sides: [Worth; 2],
    joiner: Worth,
    previous: Option<u8>,
    rule: &LateRule,
) -> Option<LatePlacement> {
    let side = first_choice(sides, previous, rule);
    // That side full with the places kept on it: the other one.
    placed(sides, joiner, side, rule).or_else(|| placed(sides, joiner, 1 - side, rule))
}

/// [`place_joiner`]'s side before the sizes: fewer players, then
/// `previous`, then the one that counts for less, then side 0.
fn first_choice(sides: [Worth; 2], previous: Option<u8>, rule: &LateRule) -> usize {
    let worth = |side: usize| {
        rule.player_value.times(sides[side].players) + sides[side].strength + rule.lead[side]
    };
    let key = |side: usize| {
        (
            sides[side].players,
            previous != Some(side as u8),
            worth(side),
        )
    };
    usize::from(key(1) < key(0))
}

/// Where an open room's match takes `joiner` (the owner's of 2026-11-09:
/// "strong people being split always evenly", "strong players should wait
/// usually for free space", "let's allow 6vs4 (but never 7vs4)", "when the
/// diff is by 2 ppl, strong player just joins the team with 2 less
/// players"). One with no strong player: [`place_joiner`]. One with:
/// 1. the side that keeps the strong the more even; with the strong as even
///    either way, [`place_joiner`]'s choice;
/// 2. never more than [`STRONG_JOIN_APART`] players ahead: past that, the
///    other side.
///
/// A side's strong players count the players away who keep their places
/// there (they come back to it). It waits while the side it goes to is
/// full, or while both would be too far ahead ([`too_far`]); with the
/// strong as even either way, the other side takes it while that keeps the
/// rule.
pub fn place_open_joiner(
    sides: [Worth; 2],
    joiner: Worth,
    previous: Option<u8>,
    rule: &LateRule,
) -> Option<LatePlacement> {
    if joiner.strong == 0 {
        return place_joiner(sides, joiner, previous, rule);
    }
    let strong = |side: usize| sides[side].strong + rule.kept[side].strong;
    let strong_apart = |side: usize| (strong(side) + joiner.strong).abs_diff(strong(1 - side));
    let near = |side: usize| {
        [side, 1 - side]
            .into_iter()
            .find(|&each| !too_far(sides, joiner, each, rule))
    };
    if strong_apart(0) != strong_apart(1) {
        let side = usize::from(strong_apart(1) < strong_apart(0));
        return placed(sides, joiner, near(side)?, rule);
    }
    let side = near(first_choice(sides, previous, rule))?;
    placed(sides, joiner, side, rule).or_else(|| {
        (!too_far(sides, joiner, 1 - side, rule))
            .then(|| placed(sides, joiner, 1 - side, rule))
            .flatten()
    })
}

/// How the server's bots fill a match, and when they make room for humans
/// who come while it is played: by the match's sides
/// (`survarium::v026g::maps::Sides`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BotFill {
    Teams(TeamFill),
    Own(OwnFill),
}

impl BotFill {
    /// The players it starts a match with, bots and humans, when the humans are no more.
    pub fn start_places(self) -> usize {
        match self {
            Self::Teams(fill) => 2 * fill.a_side,
            Self::Own(fill) => fill.start_in_all,
        }
    }

    /// The bots a match starts with beside the `seated` humans of the lobby's two sides (where every
    /// player is alone the sides are only its seating).
    pub fn bots_to_start(self, seated: [usize; 2]) -> BotSeats {
        match self {
            Self::Teams(fill) => BotSeats::Teams(seated.map(|on| fill.a_side.saturating_sub(on))),
            Self::Own(fill) => BotSeats::Own(fill.start_in_all.saturating_sub(seated.iter().sum())),
        }
    }
}

/// Whether a match with bots takes a bot again for a human who left it (`SRP_BOT_REFILL_S`): a bot that left for a
/// human comes back to its place, and where none of the side's is out, a new one gets a new place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BotRefill {
    Off,
    On {
        /// A human's place is held this long for him to come back before a bot takes his part.
        wait: Duration,
        /// The places of a match's roster that new bots leave for players who come (`SRP_BOT_REFILL_KEEP`).
        keep: usize,
    },
}

impl BotRefill {
    const DEFAULT_WAIT_S: u64 = 30;
    const LONGEST_WAIT_S: u64 = 300;
    const DEFAULT_KEEP: usize = 2;

    /// What the setting's text says: the seconds to wait, 300 at most; `0`, or `off` in any
    /// case, for off; unset or empty, 30. `None`: it is neither.
    pub fn parse(text: Option<&str>) -> Option<Self> {
        let seconds = match text.map(str::trim) {
            None | Some("") => Self::DEFAULT_WAIT_S,
            Some(text) if text.eq_ignore_ascii_case("off") => 0,
            Some(text) => text.parse::<u64>().ok()?,
        };
        Some(match seconds.min(Self::LONGEST_WAIT_S) {
            0 => Self::Off,
            seconds => Self::On {
                wait: Duration::from_secs(seconds),
                keep: Self::DEFAULT_KEEP,
            },
        })
    }

    /// The same with the places kept for players as `SRP_BOT_REFILL_KEEP`'s text says them: a number up to the places
    /// of a match; unset or empty, 2. `None`: it is neither. Off stays off.
    pub fn keeping(self, text: Option<&str>) -> Option<Self> {
        let keep = match text.map(str::trim) {
            None | Some("") => Self::DEFAULT_KEEP,
            Some(text) => text.parse().ok().filter(|&keep| keep <= crate::MAX_PLAYERS_PER_MATCH)?,
        };
        Some(match self {
            Self::Off => Self::Off,
            Self::On { wait, .. } => Self::On { wait, keep },
        })
    }

    /// Whether a match that has given `taken` places of its roster may give one more to a new bot: those left after it
    /// are the ones kept for players at least, and one for each of the `held` players let in on a place they have not
    /// taken yet (who are among those it is kept for). Off: never.
    pub fn may_add_bot(self, taken: usize, held: usize) -> bool {
        match self {
            Self::Off => false,
            Self::On { keep, .. } => taken + 1 + keep.max(held) <= crate::MAX_PLAYERS_PER_MATCH,
        }
    }
}

impl Default for BotRefill {
    fn default() -> Self {
        Self::On {
            wait: Duration::from_secs(Self::DEFAULT_WAIT_S),
            keep: Self::DEFAULT_KEEP,
        }
    }
}

/// How those in a match or to come stand against the players its fill wants of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillGap {
    /// It lacks this many.
    Short(NonZeroUsize),
    Whole,
    /// They are this many past it.
    Over(NonZeroUsize),
}

impl FillGap {
    fn of(expected: usize, wanted: usize) -> Self {
        match NonZeroUsize::new(wanted.abs_diff(expected)) {
            None => Self::Whole,
            Some(by) if expected < wanted => Self::Short(by),
            Some(by) => Self::Over(by),
        }
    }
}

/// A number of the server's bots by side: those a match starts with ([`BotFill::bots_to_start`]), and those a match being
/// played asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BotSeats {
    /// Of each team.
    Teams([usize; 2]),
    /// In all, each a side of its own.
    Own(usize),
}

impl BotSeats {
    /// No bot.
    pub const NONE: Self = Self::Teams([0, 0]);

    /// Whether one of them is for a player of the team byte `team`; where every player is alone, for any.
    pub fn has_one_for(self, team: u8) -> bool {
        match self {
            Self::Teams(teams) => teams.get(usize::from(team)).is_some_and(|&count| count > 0),
            Self::Own(count) => count > 0,
        }
    }

    pub fn count(self) -> usize {
        match self {
            Self::Teams(teams) => teams.iter().sum(),
            Self::Own(count) => count,
        }
    }
}

/// [`BotFill`] of a match of two teams: counted a side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TeamFill {
    /// The players of a side from its start to its end, bots with them,
    /// seats held for reconnects too: the bots fill it up to this, and one
    /// leaves for each human past it.
    pub a_side: usize,
}

impl TeamFill {
    /// The bots of each side that leave for `total` players a side (`bots`
    /// of them the server's): those past the size, so a bot leaves only on a
    /// side that would exceed it. `None`: a side has too few bots for it.
    pub fn retire_bots(self, total: [usize; 2], bots: [usize; 2]) -> Option<[usize; 2]> {
        let excess = total.map(|n| n.saturating_sub(self.a_side));
        (excess[0] <= bots[0] && excess[1] <= bots[1]).then_some(excess)
    }

    /// How each side stands against the size, where `expected` are there or to come.
    pub fn gaps(self, expected: [usize; 2]) -> [FillGap; 2] {
        expected.map(|n| FillGap::of(n, self.a_side))
    }

    /// The bots of each side that are past the size, where `total` play there (`bots` of them the
    /// server's). Each side by itself: a side with fewer bots than it is past does not hold up
    /// the other.
    pub fn over(self, total: [usize; 2], bots: [usize; 2]) -> [usize; 2] {
        std::array::from_fn(|side| total[side].saturating_sub(self.a_side).min(bots[side]))
    }
}

/// [`BotFill`] of a match where every player is alone: counted in all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnFill {
    /// The players the bots fill the match to, humans with them.
    pub start_in_all: usize,
    /// The most players of the match.
    pub cap_in_all: usize,
}

impl OwnFill {
    /// The bots that leave for `humans` beside `bots`: one for each human
    /// past the fill, while there are bots; humans past it simply play.
    /// `None`: more humans than the match takes.
    pub fn retire_bots(self, humans: usize, bots: usize) -> Option<usize> {
        let excess = (humans + bots).saturating_sub(self.start_in_all);
        (humans <= self.cap_in_all).then_some(excess.min(bots))
    }

    /// How the match stands against the fill, where `expected` are in it or to come.
    pub fn gap(self, expected: usize) -> FillGap {
        FillGap::of(expected, self.start_in_all)
    }

    /// The bots past the fill, where `total` play (`bots` of them the server's).
    pub fn over(self, total: usize, bots: usize) -> usize {
        total.saturating_sub(self.start_in_all).min(bots)
    }
}

/// The side a joiner goes to in a match of two teams, where someone chose one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoesTo {
    /// No one did: the rule's own choice.
    Either,
    /// Its squad mate plays there: that side or none.
    Beside(u8),
    /// The room's owner put it there: that side while it has a place, else
    /// the rule's own choice.
    Arranged(u8),
}

/// Where a match of two teams with the server's bots takes `joiner`: a side
/// takes it while its humans are within `fill`'s size and the match has
/// places left; the match server's bots make the room
/// ([`TeamFill::retire_bots`]). Prefer an open place (a human left it) to a
/// bot's, then even teams and even human counts. A bot's place taken leaves
/// the side as many as it was, so a squad's second goes beside the first
/// whatever the other side has.
pub fn place_with_bots(
    sides: [Worth; 2],
    bots: [usize; 2],
    joiner: Worth,
    previous: Option<u8>,
    to: GoesTo,
    fill: TeamFill,
    rule: &LateRule,
) -> Option<LatePlacement> {
    let on = |side: usize| {
        let room = LateRule {
            capacity: fill.a_side + bots[side],
            ..*rule
        };
        let placement = placed(sides, joiner, side, &room)?;
        let total = std::array::from_fn(|i| placement.sides[i].players + rule.kept[i].players);
        Some((placement, total, fill.retire_bots(total, bots)?))
    };
    if let GoesTo::Arranged(side) = to
        && let Some((placement, ..)) = on(usize::from(side.min(1)))
    {
        return Some(placement);
    }
    let preferred =
        place_open_joiner(sides, joiner, previous, rule).map(|p| usize::from(p.assignments[0].1));
    (0..2)
        .filter(|&side| match to {
            GoesTo::Beside(mate) => usize::from(mate.min(1)) == side,
            GoesTo::Either | GoesTo::Arranged(_) => true,
        })
        .filter_map(|side| {
            let (placement, total, retire) = on(side)?;
            let apart = (total[0] - retire[0]).abs_diff(total[1] - retire[1]);
            let humans = total[0]
                .checked_sub(bots[0])?
                .abs_diff(total[1].checked_sub(bots[1])?);
            Some((
                (retire[side], apart, humans, preferred != Some(side)),
                placement,
            ))
        })
        .min_by_key(|(score, _)| *score)
        .map(|(_, p)| p)
}

/// Where a match with bots where every player is alone takes `joiner` (a player, or a squad that comes together): while
/// its humans are within `fill`'s cap and the match has places left. The match server's bots make the room
/// ([`OwnFill::retire_bots`]). `sides` are the lobby's seating of the whole match, `bots` of them the server's: the joiner
/// is listed on the shorter one, which is no team of the match.
pub fn place_alone(
    sides: [Worth; 2],
    bots: usize,
    joiner: Worth,
    fill: OwnFill,
    rule: &LateRule,
) -> Option<LatePlacement> {
    let there: usize = (0..2).map(|side| sides[side].players + rule.kept[side].players).sum();
    fill.retire_bots(there.checked_sub(bots)? + joiner.players, bots)?;
    let shorter = usize::from(sides[1].players < sides[0].players);
    let listed = LateRule { capacity: crate::MAX_PLAYERS_PER_MATCH, ..*rule };
    placed(sides, joiner, shorter, &listed)
}

/// Where an open room's match takes `joiner` beside its squad mate on
/// `side`: [`place_joiner_beside`], and for one with a strong player not
/// past [`too_far`] (it waits, "never 7vs4").
pub fn place_open_joiner_beside(
    sides: [Worth; 2],
    joiner: Worth,
    side: u8,
    rule: &LateRule,
) -> Option<LatePlacement> {
    if joiner.strong > 0 && too_far(sides, joiner, usize::from(side.min(1)), rule) {
        return None;
    }
    place_joiner_beside(sides, joiner, side, rule)
}

/// Whether `joiner` on `side` puts it more than [`STRONG_JOIN_APART`]
/// players ahead: now, or once the players away who keep their places come
/// back (they may not: the room lets them go after ~90 s).
fn too_far(sides: [Worth; 2], joiner: Worth, side: usize, rule: &LateRule) -> bool {
    let other = 1 - side;
    let now = sides[side].players + joiner.players > sides[other].players + STRONG_JOIN_APART;
    let back = sides[side].players + rule.kept[side].players + joiner.players
        > sides[other].players + rule.kept[other].players + STRONG_JOIN_APART;
    now || back
}

/// Where a match being played takes `joiner` that has a side of its own
/// (a private room's member, on the team its owner put it on; the owner's
/// of 2026-10-26: "Start plays exactly that"): `side` while it has a place,
/// else the other one. The match's `room` stops it as in [`place_joiner`].
pub fn place_joiner_on(
    sides: [Worth; 2],
    joiner: Worth,
    side: u8,
    rule: &LateRule,
) -> Option<LatePlacement> {
    let side = usize::from(side.min(1));
    placed(sides, joiner, side, rule).or_else(|| placed(sides, joiner, 1 - side, rule))
}

/// Where a match being played takes `joiner` beside its squad mate (the
/// owner's of 2026-10-31: a squad plays on one side): `side` while it has
/// a place, else nowhere (it waits for the next match).
pub fn place_joiner_beside(
    sides: [Worth; 2],
    joiner: Worth,
    side: u8,
    rule: &LateRule,
) -> Option<LatePlacement> {
    placed(sides, joiner, usize::from(side.min(1)), rule)
}

/// `joiner` on `side`, unless that side is full with it or the match has
/// no place.
fn placed(sides: [Worth; 2], joiner: Worth, side: usize, rule: &LateRule) -> Option<LatePlacement> {
    let worth = |sides: &[Worth; 2], side: usize| {
        rule.player_value.times(sides[side].players) + sides[side].strength + rule.lead[side]
    };
    let mut after = sides;
    after[side].players += joiner.players;
    after[side].strength += joiner.strength;
    after[side].strong += joiner.strong;
    if joiner.players == 0
        || joiner.players > rule.room
        || after[side].players + rule.kept[side].players > rule.capacity
    {
        return None;
    }
    Some(LatePlacement {
        assignments: vec![(0, side as u8)],
        sides: after,
        apart_before: worth(&sides, 0) - worth(&sides, 1),
        apart_after: worth(&after, 0) - worth(&after, 1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two thirds of each mode's goal, in its own unit: 30 kills, 180 s
    /// held (in ms), 30 ladder kills; and of one three does not divide.
    #[test]
    fn a_race_is_late_from_two_thirds_of_its_goal() {
        assert!(!race_late(19, 30));
        assert!(race_late(20, 30));
        assert!(!race_late(119_999, 180_000));
        assert!(race_late(120_000, 180_000));
        assert!(!race_late(16, 25));
        assert!(race_late(17, 25));
        assert!(!race_late(0, 30));
        assert!(race_late(u32::MAX, u32::MAX));
        // No goal: nobody is near it.
        assert!(!race_late(0, 0));
        assert!(!race_late(5, 0));
    }

    #[test]
    fn alone_a_bot_leaves_for_each_human_past_the_fill() {
        let fill = OwnFill { start_in_all: 10, cap_in_all: 12 };
        // Below the fill (one left): the human takes the open place.
        assert_eq!(fill.retire_bots(2, 8), Some(0));
        assert_eq!(fill.retire_bots(2, 9), Some(1));
        // Two who come together.
        assert_eq!(fill.retire_bots(3, 9), Some(2));
        // The last bot, then humans alone past the fill, up to the cap.
        assert_eq!(fill.retire_bots(10, 1), Some(1));
        assert_eq!(fill.retire_bots(11, 1), Some(1));
        assert_eq!(fill.retire_bots(12, 0), Some(0));
        assert_eq!(fill.retire_bots(13, 0), None);
    }

    #[test]
    fn the_bot_refill_setting_is_a_wait_in_seconds_or_off() {
        let on = |seconds| {
            Some(BotRefill::On {
                wait: Duration::from_secs(seconds),
                keep: 2,
            })
        };
        assert_eq!(BotRefill::parse(None), on(30));
        assert_eq!(BotRefill::parse(Some("")), on(30));
        assert_eq!(BotRefill::parse(Some(" 45 ")), on(45));
        assert_eq!(BotRefill::parse(Some("0")), Some(BotRefill::Off));
        assert_eq!(BotRefill::parse(Some("301")), on(300));
        for off in ["off", "OFF", " Off "] {
            assert_eq!(BotRefill::parse(Some(off)), Some(BotRefill::Off), "{off}");
        }
        assert_eq!(BotRefill::parse(Some("no")), None);
        assert_eq!(BotRefill::parse(Some("-1")), None);
        assert_eq!(Some(BotRefill::default()), BotRefill::parse(None));
    }

    #[test]
    fn the_places_kept_from_new_bots_are_a_number_up_to_the_places_of_a_match() {
        let keeping = |text| BotRefill::default().keeping(text);
        let kept = |keep| {
            Some(BotRefill::On {
                wait: Duration::from_secs(30),
                keep,
            })
        };
        assert_eq!(keeping(None), kept(2));
        assert_eq!(keeping(Some("")), kept(2));
        assert_eq!(keeping(Some(" 0 ")), kept(0));
        assert_eq!(keeping(Some("20")), kept(20));
        for wrong in ["21", "-1", "two", "off", "2.5"] {
            assert_eq!(keeping(Some(wrong)), None, "{wrong}");
        }
        // The wait is its own, and off stays off.
        let waits = BotRefill::parse(Some("45")).unwrap().keeping(Some("3")).unwrap();
        assert_eq!(waits, BotRefill::On { wait: Duration::from_secs(45), keep: 3 });
        assert_eq!(BotRefill::Off.keeping(Some("3")), Some(BotRefill::Off));
    }

    /// The last place a new bot takes leaves exactly the ones kept for players; with the rule off it takes none.
    #[test]
    fn a_new_bot_leaves_the_places_kept_for_players() {
        let keeps = |keep: &str| BotRefill::default().keeping(Some(keep)).unwrap();
        assert!(keeps("2").may_add_bot(17, 0));
        assert!(!keeps("2").may_add_bot(18, 0));
        assert!(keeps("0").may_add_bot(19, 0));
        assert!(!keeps("0").may_add_bot(20, 0));
        assert!(!keeps("20").may_add_bot(0, 0));
        assert!(!BotRefill::Off.may_add_bot(0, 0));
        // Players who hold a place are among those the places are kept for.
        assert!(keeps("2").may_add_bot(17, 2));
        assert!(!keeps("2").may_add_bot(17, 3));
        assert!(keeps("0").may_add_bot(18, 1));
        assert!(!keeps("0").may_add_bot(19, 1));
    }

    /// What a fill of bots lacks and what it has past its size.
    #[test]
    fn a_side_is_short_of_the_expected_and_over_by_those_who_play() {
        let by = |n| NonZeroUsize::new(n).expect("some");
        let (short, over) = (|n| FillGap::Short(by(n)), |n| FillGap::Over(by(n)));
        let teams = TeamFill { a_side: 4 };
        assert_eq!(teams.gaps([4, 2]), [FillGap::Whole, short(2)]);
        assert_eq!(teams.gaps([5, 0]), [over(1), short(4)]);
        assert_eq!(teams.over([5, 4], [2, 2]), [1, 0]);
        // One side has no bot left to send: the other's still goes.
        assert_eq!(teams.over([6, 5], [0, 2]), [0, 1]);
        assert_eq!(teams.over([7, 3], [2, 2]), [2, 0]);
        let own = OwnFill { start_in_all: 10, cap_in_all: 16 };
        assert_eq!(own.gap(8), short(2));
        assert_eq!(own.gap(10), FillGap::Whole);
        assert_eq!(own.gap(12), over(2));
        assert_eq!(own.over(11, 5), 1);
        assert_eq!(own.over(13, 2), 2);
        assert_eq!(own.over(9, 9), 0);
    }

    /// The lobby's forecast of the bots that leave counts the kept places, though a match counts
    /// a side over only by those who play: it forecasts the bots that leave once everyone who may
    /// return is back. Without them side 0 would need no bot to leave and take the newcomer, and
    /// it would be 3 humans against 1 once the kept one returned.
    #[test]
    fn the_forecast_counts_the_places_kept_for_those_away() {
        let fill = TeamFill { a_side: 4 };
        let rule = LateRule {
            capacity: 4,
            room: 10,
            kept: [side(1, 0), Worth::default()],
            ..rule()
        };
        // Side 0: 1 human, 2 bots and 1 human kept. Side 1: 1 human and 3 bots.
        let sides = [side(3, 0), side(4, 0)];
        let placed = place_with_bots(sides, [2, 3], side(1, 0), None, GoesTo::Either, fill, &rule);
        assert_eq!(placed.map(|p| p.assignments[0].1), Some(1));
    }

    /// The place of a player away stays his though a bot plays his part: 7 of 8 humans in, one
    /// away with a bot in for him, and the side takes no newcomer, who would leave no place for
    /// the one who returns.
    #[test]
    fn a_side_with_a_bot_in_for_a_player_away_takes_no_newcomer() {
        let fill = TeamFill { a_side: 8 };
        let rule = LateRule {
            capacity: 8,
            room: 5,
            kept: [side(1, 0), Worth::default()],
            ..rule()
        };
        let join = |to| {
            let sides = [side(8, 0), side(8, 0)];
            place_with_bots(sides, [1, 5], side(1, 0), None, to, fill, &rule).map(|p| p.assignments[0].1)
        };
        assert_eq!(join(GoesTo::Beside(0)), None);
        assert_eq!(join(GoesTo::Either), Some(1));
    }

    #[test]
    fn a_match_starts_filled_a_side_or_in_all() {
        let teams = BotFill::Teams(TeamFill { a_side: 8 });
        assert_eq!(teams.start_places(), 16);
        assert_eq!(teams.bots_to_start([1, 0]), BotSeats::Teams([7, 8]));
        assert_eq!(teams.bots_to_start([8, 5]), BotSeats::Teams([0, 3]));
        for start_in_all in [8, 10] {
            let own = BotFill::Own(OwnFill { start_in_all, cap_in_all: 16 });
            assert_eq!(own.start_places(), start_in_all);
            // In all, however the lobby seated them.
            for seated in [[3, 0], [1, 2], [0, 3]] {
                assert_eq!(own.bots_to_start(seated), BotSeats::Own(start_in_all - 3));
            }
            assert_eq!(own.bots_to_start([8, 7]), BotSeats::Own(0));
        }
        assert_eq!(BotSeats::Teams([4, 5]).count(), 9);
        assert_eq!(BotSeats::Own(9).count(), 9);
    }

    /// Where every player is alone the sides decide nothing: a joiner goes in up to the cap in all and the match's
    /// places, a pair together or not at all.
    #[test]
    fn alone_a_joiner_goes_in_whatever_the_sides() {
        let fill = OwnFill { start_in_all: 10, cap_in_all: 12 };
        let join = |sides: [usize; 2], bots, count, rule: &LateRule| {
            place_alone(sides.map(|n| side(n, 0)), bots, side(count, 0), fill, rule).map(|p| p.assignments[0].1)
        };
        // A capacity a side stops nobody here.
        let open = LateRule { capacity: 1, room: 10, ..rule() };
        assert_eq!(join([5, 5], 9, 1, &open), Some(0));
        assert_eq!(join([6, 4], 9, 1, &open), Some(1));
        assert_eq!(join([10, 0], 9, 2, &open), Some(1));
        // Humans alone past the fill, to the cap.
        assert_eq!(join([6, 5], 0, 1, &open), Some(1));
        assert_eq!(join([6, 6], 0, 1, &open), None);
        assert_eq!(join([6, 5], 0, 2, &open), None);
        // One whose game broke keeps its place.
        let kept = LateRule { kept: [side(1, 0), side(0, 0)], ..open };
        assert_eq!(join([6, 5], 0, 1, &kept), None);
        // The match has one place left.
        let last = LateRule { room: 1, ..open };
        assert_eq!(join([5, 5], 9, 1, &last), Some(0));
        assert_eq!(join([5, 5], 9, 2, &last), None);
    }

    /// A match of `size` a side from its start to its end, in every room with bots: every newcomer takes one bot's place on
    /// the side with fewer humans, until the match has given its 20 places: 8 in 6 v 6, 4 in 8 v 8, none in 10 v 10.
    #[test]
    fn the_sides_stay_full_and_each_newcomer_takes_a_bots_place() {
        for (size, takes) in [(6, 8), (8, 4), (10, 0)] {
            let fill = TeamFill { a_side: size };
            let BotSeats::Teams(mut bots) = BotFill::Teams(fill).bots_to_start([1, 0]) else {
                unreachable!("two teams");
            };
            let mut joined = 0;
            loop {
                let rule = LateRule {
                    capacity: size,
                    room: crate::MAX_PLAYERS_PER_MATCH - 2 * size - joined,
                    ..rule()
                };
                let full = [side(size, 0); 2];
                let Some(placed) = place_with_bots(full, bots, side(1, 0), None, GoesTo::Either, fill, &rule) else {
                    break;
                };
                let team = usize::from(placed.assignments[0].1);
                let mut leave = [0; 2];
                leave[team] = 1;
                assert_eq!(fill.retire_bots(placed.sides.map(|each| each.players), bots), Some(leave), "{size} v {size}");
                bots[team] -= 1;
                joined += 1;
                assert!(bots[0].abs_diff(bots[1]) <= 1, "{size} v {size}: {bots:?} bots");
            }
            assert_eq!(joined, takes, "{size} v {size}");
        }
        let eight = TeamFill { a_side: 8 };
        assert_eq!(eight.retire_bots([9, 8], [2, 3]), Some([1, 0]));
        assert_eq!(eight.retire_bots([8, 10], [2, 3]), Some([0, 2]));
        assert_eq!(eight.retire_bots([9, 7], [0, 3]), None);
    }

    /// Humans left a full match: who comes alone fills the open place before a bot's, a squad goes on one side, by an open
    /// place first, and a squad's second beside the first, in a bot's place if its side has no other.
    #[test]
    fn an_open_place_is_filled_before_a_bots_and_a_squad_stays_together() {
        let rule = LateRule {
            capacity: 8,
            room: 5,
            ..rule()
        };
        let join = |sizes: [usize; 2], bots, count, to| {
            let sides = sizes.map(|n| side(n, 0));
            place_with_bots(sides, bots, side(count, 0), None, to, TeamFill { a_side: 8 }, &rule).map(|p| p.assignments[0].1)
        };
        let (either, beside) = (GoesTo::Either, GoesTo::Beside(0));
        let bots = [4, 5];
        assert_eq!(join([8, 7], bots, 1, either), Some(1));
        assert_eq!(join([8, 6], bots, 2, either), Some(1));
        assert_eq!(join([7, 6], bots, 2, either), Some(1));
        assert_eq!(join([7, 8], bots, 2, either), Some(0));
        assert!(join([7, 7], bots, 2, either).is_some());
        for sizes in [[8, 8], [8, 7], [8, 6]] {
            assert_eq!(join(sizes, bots, 1, beside), Some(0), "{sizes:?}");
            assert_eq!(join(sizes, [0, 5], 1, beside), None, "{sizes:?}: all humans beside its mate");
        }
    }

    /// Who the room's owner put on a side goes there while a bot of it can leave or a place is open, though the other side
    /// has fewer players; with neither, as anyone.
    #[test]
    fn an_arranged_joiner_goes_to_its_own_side_of_a_match_with_bots() {
        let fill = TeamFill { a_side: 6 };
        let rule = LateRule { capacity: 6, room: 5, ..rule() };
        let join = |sizes: [usize; 2], bots, to| {
            place_with_bots(sizes.map(|n| side(n, 0)), bots, side(1, 0), None, to, fill, &rule).map(|p| p.assignments[0].1)
        };
        // 5 humans and a bot against 1 and 5: anyone goes to side 1.
        assert_eq!(join([6, 6], [1, 5], GoesTo::Either), Some(1));
        assert_eq!(join([6, 6], [1, 5], GoesTo::Arranged(0)), Some(0));
        // Two of side 1 left it: anyone fills their places.
        assert_eq!(join([6, 4], [1, 0], GoesTo::Either), Some(1));
        assert_eq!(join([6, 4], [1, 0], GoesTo::Arranged(0)), Some(0));
        // Its side is all humans.
        assert_eq!(join([6, 6], [0, 5], GoesTo::Arranged(0)), Some(1));
        assert_eq!(join([6, 6], [0, 5], GoesTo::Beside(0)), None);
        assert_eq!(join([6, 6], [0, 0], GoesTo::Arranged(0)), None);
    }

    fn side(players: usize, strength: i64) -> Worth {
        Worth {
            players,
            strength: Strength::from_milli(strength),
            strong: 0,
        }
    }

    /// A side of `weak` players of 1 and these strong ones.
    fn with_strong(weak: usize, strong: &[i64]) -> Worth {
        Worth::of(
            std::iter::repeat_n(Strength::from_milli(1000), weak)
                .chain(strong.iter().map(|&milli| Strength::from_milli(milli))),
        )
    }

    /// The owner's of 2026-11-09: "strong people being split always
    /// evenly", "strong players should wait usually for free space". A
    /// strong joiner goes to the side with fewer strong players, though it
    /// played on the other or it has more players: up to 6 v 4, never 7 v
    /// 4 ("let's allow 6vs4 (but never 7vs4)"). At 6 v 4 it goes to the 4
    /// ("when the diff is by 2 ppl, strong player just joins the team with
    /// 2 less players"). It waits while its side is full.
    #[test]
    fn a_strong_joiner_goes_to_the_side_with_fewer_strong_players() {
        let strong = with_strong(0, &[3000]);
        assert_eq!(strong.strong, 1);
        assert_eq!(with_strong(1, &[]).strong, 0);
        // 3 v 3, side 1 fewer strong: side 1, not its side of before.
        let even = [with_strong(2, &[2500]), with_strong(3, &[])];
        let placed = place_open_joiner(even, strong, Some(0), &rule()).unwrap();
        assert_eq!(placed.assignments, [(0, 1)]);
        assert_eq!(placed.sides[1].strong, 1);
        // 4 v 5: side 1 takes it, 4 v 6.
        let ahead = [with_strong(3, &[2500]), with_strong(5, &[])];
        let placed = place_open_joiner(ahead, strong, None, &rule()).unwrap();
        assert_eq!(placed.assignments, [(0, 1)]);
        assert_eq!((placed.sides[0].players, placed.sides[1].players), (4, 6));
        // 4 v 6: side 1 would be 7 v 4, so side 0, with the other strong
        // one.
        let sides = [with_strong(3, &[2500]), with_strong(6, &[])];
        let placed = place_open_joiner(sides, strong, None, &rule()).unwrap();
        assert_eq!(placed.assignments, [(0, 0)]);
        // 3 v 4 in a 4 a side, side 1 full: it waits, though side 0 has a
        // place (a player not strong takes it); it does not go with the
        // other strong one.
        let full = LateRule {
            capacity: 4,
            ..rule()
        };
        let sides = [with_strong(2, &[2500]), with_strong(4, &[])];
        assert!(place_open_joiner(sides, strong, None, &full).is_none());
        let placed = place_open_joiner(sides, with_strong(1, &[]), None, &full).unwrap();
        assert_eq!(placed.assignments, [(0, 0)]);
        // The strong as many a side: the rule of before (fewer players).
        let even = [with_strong(4, &[2500]), with_strong(3, &[2500])];
        let placed = place_open_joiner(even, strong, None, &rule()).unwrap();
        assert_eq!(placed.assignments, [(0, 1)]);
    }

    /// The review of #1567: players away who keep their places come back
    /// to their side, so a strong joiner counts them. A strong one away on
    /// side 0 (4 in, none strong, against 5): side 1, not the side of fewer.
    /// One away on side 1 (5 in and 1 kept against 4 with a strong one):
    /// side 1 would be 7 v 4 when it comes back, so side 0.
    #[test]
    fn a_strong_joiner_counts_the_players_who_keep_their_places() {
        let strong = with_strong(0, &[3000]);
        let away_strong = LateRule {
            kept: [with_strong(0, &[2500]), Worth::default()],
            ..rule()
        };
        let sides = [with_strong(4, &[]), with_strong(5, &[])];
        let placed = place_open_joiner(sides, strong, None, &away_strong).unwrap();
        assert_eq!(placed.assignments, [(0, 1)]);
        let away_weak = LateRule {
            kept: [Worth::default(), with_strong(1, &[])],
            ..rule()
        };
        let sides = [with_strong(3, &[2500]), with_strong(5, &[])];
        let placed = place_open_joiner(sides, strong, None, &away_weak).unwrap();
        assert_eq!(placed.assignments, [(0, 0)]);
        // The third review: the strong as even either way (none), 4 v 4 in
        // with 2 kept on side 0, which counts for less: the rule of before
        // would make it 7 v 4 when they come back, so side 1.
        let kept_two = LateRule {
            kept: [with_strong(2, &[]), Worth::default()],
            ..rule()
        };
        let sides = [side(4, 0), side(4, 4000)];
        let placed = place_open_joiner(sides, strong, None, &kept_two).unwrap();
        assert_eq!(placed.assignments, [(0, 1)]);
        assert_eq!(
            place_joiner(sides, strong, None, &kept_two)
                .unwrap()
                .assignments,
            [(0, 0)]
        );
    }

    /// The third review of #1567: a private room's joiner goes by the rule
    /// of before, strong or not (its owner arranges the sides).
    #[test]
    fn place_joiner_knows_nothing_of_the_strong() {
        let strong = with_strong(0, &[3000]);
        let sides = [with_strong(3, &[2500]), with_strong(5, &[])];
        let private = place_joiner(sides, strong, None, &rule()).unwrap();
        assert_eq!(private.assignments, [(0, 0)]);
        let open = place_open_joiner(sides, strong, None, &rule()).unwrap();
        assert_eq!(open.assignments, [(0, 1)]);
    }

    /// The fourth review of #1567: "never 7vs4" now and once the players
    /// away come back, beside a squad mate too.
    #[test]
    fn a_strong_joiner_never_makes_7_v_4() {
        let strong = with_strong(0, &[3000]);
        // 6 v 4 in, 2 kept on side 1 (the only strong one there): side 0
        // has fewer strong but would be 7 v 4 now; side 1, 6 v 5 now and
        // 6 v 7 with them back.
        let kept_short = LateRule {
            kept: [Worth::default(), with_strong(2, &[])],
            ..rule()
        };
        let sides = [with_strong(6, &[]), with_strong(3, &[2500])];
        let placed = place_open_joiner(sides, strong, None, &kept_short).unwrap();
        assert_eq!(placed.assignments, [(0, 1)]);
        // 4 kept on side 1: 7 v 4 now on side 0, 6 v 9 back on side 1. It
        // waits.
        let kept_four = LateRule {
            kept: [Worth::default(), with_strong(4, &[])],
            ..rule()
        };
        assert!(place_open_joiner(sides, strong, None, &kept_four).is_none());
        // Beside its mate on the side of 6: it waits; one not strong goes in
        // (the squad's rule of before).
        assert!(place_open_joiner_beside(sides, strong, 0, &rule()).is_none());
        let weak = with_strong(1, &[]);
        let placed = place_open_joiner_beside(sides, weak, 0, &rule()).unwrap();
        assert_eq!(placed.assignments, [(0, 0)]);
        let placed = place_open_joiner_beside(sides, strong, 1, &rule()).unwrap();
        assert_eq!(placed.assignments, [(0, 1)]);
    }

    fn rule() -> LateRule {
        LateRule {
            capacity: 10,
            room: 20,
            player_value: Strength::from_milli(1200),
            lead: [Strength::ZERO; 2],
            kept: [Worth::default(); 2],
        }
    }

    /// A place kept for a player who may come back counts against its
    /// side's size: a full side by them sends the joiner to the other one,
    /// and a squad needs both its places on one side.
    #[test]
    fn places_kept_for_players_who_may_come_back_count_against_a_side() {
        let one = side(1, 0);
        let pair = side(2, 0);
        let kept = LateRule {
            kept: [side(4, 0), Worth::default()],
            ..rule()
        };
        // 6 in side 0 and 4 kept for it: full. 8 in side 1: there.
        let placed = place_joiner([side(6, 0), side(8, 0)], one, None, &kept).unwrap();
        assert_eq!(placed.assignments, [(0, 1)]);
        // A pair: one place on each side is not two on one.
        let tight = LateRule {
            kept: [side(3, 0), Worth::default()],
            ..rule()
        };
        assert!(place_joiner([side(6, 0), side(9, 0)], pair, None, &tight).is_none());
        assert!(place_joiner_beside([side(6, 0), side(9, 0)], one, 0, &tight).is_some());
        assert!(place_joiner_beside([side(6, 0), side(9, 0)], pair, 0, &tight).is_none());
        // Without kept places a pair takes the side with two.
        let placed = place_joiner([side(6, 0), side(9, 0)], pair, None, &rule()).unwrap();
        assert_eq!(placed.assignments, [(0, 0)]);
    }

    /// A private room's member goes to its own team, fewer or not, while it
    /// has a place; a full one sends it to the other.
    #[test]
    fn a_joiner_with_its_own_side_goes_there_while_it_has_a_place() {
        let one = side(1, 0);
        let placed = place_joiner_on([side(1, 0), side(3, 0)], one, 1, &rule()).unwrap();
        assert_eq!(placed.assignments, [(0, 1)]);
        assert_eq!(placed.sides[1].players, 4);
        let placed = place_joiner_on([side(2, 0), side(10, 0)], one, 1, &rule()).unwrap();
        assert_eq!(placed.assignments, [(0, 0)]);
        assert!(place_joiner_on([side(10, 0), side(10, 0)], one, 0, &rule()).is_none());
    }

    #[test]
    fn a_joiner_goes_to_the_side_with_fewer_players_however_strong() {
        let one = side(1, 300);
        // Four against three, the three far stronger and leading: the three
        // get the joiner (live, 2026-10-19: a match went to 4 v 8 by value).
        let led = LateRule {
            lead: [Strength::ZERO, Strength::from_milli(5000)],
            ..rule()
        };
        let placed = place_joiner([side(4, -3000), side(3, 3000)], one, None, &led).unwrap();
        assert_eq!(placed.assignments, [(0, 1)]);
        assert_eq!(placed.sides, [side(4, -3000), side(4, 3300)]);
        assert_eq!(
            placed.apart_before,
            Strength::from_milli(1200 - 3000 - 3000 - 5000)
        );
        assert_eq!(
            placed.apart_after,
            Strength::from_milli(-3000 - 3300 - 5000)
        );
        let placed = place_joiner([side(3, 3000), side(4, -3000)], one, None, &rule()).unwrap();
        assert_eq!(placed.assignments, [(0, 0)]);
    }

    #[test]
    fn of_sides_alike_in_players_the_weaker_then_side_0() {
        let one = side(1, 0);
        // Three against three, side 1 weaker by value: there.
        let placed = place_joiner([side(3, 1000), side(3, 400)], one, None, &rule()).unwrap();
        assert_eq!(placed.assignments, [(0, 1)]);
        assert_eq!(placed.sides, [side(3, 1000), side(4, 400)]);
        // The lead counts: side 0 leads by more than side 1 is stronger.
        let led = LateRule {
            lead: [Strength::from_milli(1000), Strength::ZERO],
            ..rule()
        };
        let placed = place_joiner([side(3, 0), side(3, 500)], one, None, &led).unwrap();
        assert_eq!(placed.assignments, [(0, 1)]);
        // Alike in both: side 0.
        let placed = place_joiner([side(3, 0), side(3, 0)], one, None, &rule()).unwrap();
        assert_eq!(placed.assignments, [(0, 0)]);
        // An empty match: side 0.
        let placed = place_joiner([side(0, 0), side(0, 0)], one, None, &rule()).unwrap();
        assert_eq!(placed.sides, [side(1, 0), side(0, 0)]);
    }

    #[test]
    fn one_who_played_the_match_goes_back_to_its_side_when_the_players_are_alike() {
        let one = side(1, 0);
        // Alike in players: its side, though the other counts for less.
        let placed = place_joiner([side(3, 0), side(3, 2000)], one, Some(1), &rule()).unwrap();
        assert_eq!(placed.assignments, [(0, 1)]);
        let placed = place_joiner([side(3, 2000), side(3, 0)], one, Some(0), &rule()).unwrap();
        assert_eq!(placed.assignments, [(0, 0)]);
        // Fewer players come first: its side has more, so the other.
        let placed = place_joiner([side(3, 0), side(4, -2000)], one, Some(1), &rule()).unwrap();
        assert_eq!(placed.assignments, [(0, 0)]);
        // No previous side: the balance.
        let placed = place_joiner([side(3, 0), side(3, 2000)], one, None, &rule()).unwrap();
        assert_eq!(placed.assignments, [(0, 0)]);
    }

    #[test]
    fn a_full_side_or_no_room_takes_nobody() {
        let one = side(1, 0);
        let small = LateRule {
            capacity: 3,
            ..rule()
        };
        // The side with fewer goes to three, its capacity.
        let placed = place_joiner([side(2, 2000), side(3, 0)], one, None, &small).unwrap();
        assert_eq!(placed.assignments, [(0, 0)]);
        // Both full: nobody.
        assert_eq!(
            place_joiner([side(3, 0), side(3, 0)], one, None, &small),
            None
        );
        // No roster place left.
        let no_room = LateRule { room: 0, ..rule() };
        assert_eq!(
            place_joiner([side(3, 0), side(2, 0)], one, None, &no_room),
            None
        );
        // Nobody to place.
        assert_eq!(
            place_joiner([side(3, 0), side(2, 0)], Worth::default(), None, &rule()),
            None
        );
    }
}
