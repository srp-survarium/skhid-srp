//! Men who do not fight yet: where they are, what they do there and whom they miss.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fmt;

use mission::words::Formation;
use mission::{Name, Span};

use super::Breach;
use super::draws::Draws;
use crate::files::{FileFault, Sources};
use crate::forms::StepKind;
use crate::read::{Given, Lines, Mention};
use crate::shared;

/// Up to this distance the one of a pair misses the other.
const PAIR_APART_M: f64 = 10.0;

/// Calm men who would stand about, or not do what they are there for.
#[derive(Clone, Debug, PartialEq)]
pub enum CalmSlip {
    /// Somebody of this kind, whom calm men do not notice, is no friend of the players.
    Unnoticed { profile: Name },
    /// The one of a pair would never miss the other, so far behind can he be.
    PairApart { metres: f64 },
    /// A route that goes there and back ends here, and there is nothing to wait for.
    NothingToTurnFor,
    /// Nothing says where the men of this group are.
    Nowhere { group: Name },
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    for file in sources
        .map_files()
        .filter(|file| file.checked.block() == "routes")
    {
        let routes = file.checked.lines().all("route");
        let ends = routes.flat_map(idle_ends);
        faults.extend(ends.map(|stop| {
            let slip = Breach::Calm(CalmSlip::NothingToTurnFor);
            file.fault(stop.node.line, slip)
        }));
    }
    for file in sources
        .own_files()
        .filter(|file| file.checked.block() == "cast")
    {
        let cast = file.checked.lines();
        let friends = cast.all("side").filter(|side| side.flag("with-players"));
        let friends: BTreeSet<Name> = friends.map(|side| side.one("id")).collect();
        let unnoticed = unnoticed(sources);
        let ordered = ordered(sources);
        for group in cast.all("group") {
            let mut slips = Vec::new();
            if !friends.contains(&group.one::<Name>("side")) {
                slips.extend(noticed_by_nobody(group, &unnoticed));
            }
            slips.extend(pair_apart(group));
            slips.extend(nowhere(group, &ordered));
            faults.extend(
                slips
                    .into_iter()
                    .map(|(line, slip)| file.fault(line.node.line, Breach::Calm(slip))),
            );
        }
    }
    faults
}

/// The stops at which a man on a route turns round, whichever way its forks send him, and has no reason to.
fn idle_ends(route: Given) -> Vec<Given> {
    if route.at_most_one("loop") != Some(false) {
        return Vec::new();
    }
    let way: Vec<Given> = route.block().in_order(&["stop", "fork"]).collect();
    let mut ends = turns(way.iter(), |leg| leg.all("stop").next());
    ends.extend(turns(way.iter().rev(), |leg| leg.all("stop").last()));
    ends.sort_by_key(|stop| stop.node.line);
    ends.dedup_by_key(|stop| stop.node.line);
    ends.retain(|stop| {
        let mut deeds = ["do", "look", "pose", "gun"].into_iter();
        !(stop.has("wait") && deeds.any(|deed| stop.has(deed)))
    });
    ends
}

/// The stops that can be the first ones on this `way`; `first` is that of a leg, which may have none.
fn turns<'l, 'a: 'l>(
    way: impl Iterator<Item = &'l Given<'a>>,
    first: impl Fn(Lines<'a>) -> Option<Given<'a>>,
) -> Vec<Given<'a>> {
    let mut turns = Vec::new();
    for line in way {
        if line.word() == "stop" {
            turns.push(*line);
            break;
        }
        let legs = line.block().all("leg").map(|leg| first(leg.block()));
        let legs: Vec<_> = legs.collect();
        turns.extend(legs.iter().flatten());
        if legs.iter().all(Option::is_some) {
            break;
        }
    }
    turns
}

/// The kinds of person whom calm men do not notice.
fn unnoticed(sources: &Sources) -> BTreeSet<Name> {
    let profiles = shared::profiles(&mut sources.definitions()).into_iter();
    let unnoticed = profiles.filter(|(_, profile)| profile.fight.unnoticed);
    unnoticed.map(|(name, _)| name).collect()
}

fn noticed_by_nobody<'a>(
    group: Given<'a>,
    unnoticed: &BTreeSet<Name>,
) -> Vec<(Given<'a>, CalmSlip)> {
    let people = group.block().in_order(&["character", "characters"]);
    let people = people.filter_map(|line| {
        let profile: Name = line.one("profile");
        let slip = CalmSlip::Unnoticed {
            profile: unnoticed.get(&profile)?.clone(),
        };
        Some((line, slip))
    });
    people.collect()
}

fn pair_apart(group: Given) -> Option<(Given, CalmSlip)> {
    let life = group.block().at_most_once("life")?;
    let patrol = life.block().at_most_once("patrol")?;
    let gap: Span = patrol.at_most_one("gap")?;
    let is_pair = match patrol.at_most_one("formation")? {
        Formation::PairSide | Formation::PairLead => true,
        Formation::Single => false,
    };
    let slip = CalmSlip::PairApart { metres: gap.high };
    (is_pair && gap.high > PAIR_APART_M).then_some((patrol, slip))
}

/// Characters have a place of their own, and the people of a template come with a wave.
fn nowhere<'a>(group: Given<'a>, ordered: &BTreeSet<String>) -> Option<(Given<'a>, CalmSlip)> {
    let name: Name = group.one("id");
    let has_place = group.flag("template")
        || group.block().any("characters").next().is_none()
        || group.block().at_most_once("life").is_some()
        || ordered.contains(name.as_str());
    (!has_place).then_some((group, CalmSlip::Nowhere { group: name }))
}

/// Whom some step tells what to do in at least one way to draw the options. Where another way is drawn, nobody asks for the
/// men of such a group, and they never come.
fn ordered(sources: &Sources) -> BTreeSet<String> {
    let lines = sources
        .own_files()
        .flat_map(|file| file.checked.lines().deep());
    let orders = lines.filter(|line| line.step() == Some(StepKind::Order));
    let draws = Draws(&sources.head().variants);
    let mut ordered = BTreeSet::new();
    for order in orders {
        let Mention(who) = order.one("w");
        ordered.extend(draws.names(&who).into_iter().map(str::to_owned));
    }
    ordered
}

impl fmt::Display for CalmSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CalmSlip::Unnoticed { profile } => write!(
                f,
                "calm enemies do not notice a '{profile}': only a friend of the players may be one"
            ),
            CalmSlip::PairApart { metres } => write!(
                f,
                "the two of a pair can be {metres} m apart: beyond {PAIR_APART_M} m the one never misses the other"
            ),
            CalmSlip::NothingToTurnFor => f.write_str(
                "a route that goes there and back turns here: it needs wait=, and something to do or to look at",
            ),
            CalmSlip::Nowhere { group } => write!(
                f,
                "nothing says where the men of the group '{group}' are: they have no life and no order"
            ),
        }
    }
}
