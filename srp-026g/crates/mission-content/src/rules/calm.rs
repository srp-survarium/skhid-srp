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
use crate::forms::{OrderKind, StepKind};
use crate::read::{Given, Lines, Mention};

/// Up to this distance the one of a pair misses the other.
const PAIR_APART_M: f64 = 10.0;

/// Calm men who would stand about, or not do what they are there for.
#[derive(Clone, Debug, PartialEq)]
pub enum CalmSlip {
    /// The one of a pair would never miss the other, so far behind can he be.
    PairApart { metres: f64 },
    /// A route that goes there and back ends here, and there is nothing to wait for.
    NothingToTurnFor,
    /// Nothing says where the men of this group are.
    Nowhere { group: Name },
    /// The post that a character prefers belongs to none of the sites whose posts his group ever holds: these.
    PostOfOthers {
        character: Name,
        post: String,
        sites: BTreeSet<String>,
    },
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
    let posts = Posts::of(sources);
    let ordered = ordered(sources);
    for (file, group) in sources.groups() {
        let slips = [pair_apart(group), nowhere(group, &ordered)];
        let slips = slips.into_iter().flatten();
        let slips = slips.chain(posts.of_others(group));
        faults.extend(slips.map(|(line, slip)| file.fault(line.node.line, Breach::Calm(slip))));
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

/// Who ever holds the posts of which site.
struct Posts<'a> {
    draws: Draws<'a>,
    /// A group that lives at a site, or whoever is told to man one, with the site.
    holders: Vec<(String, String)>,
    /// The posts of each site.
    of_sites: Vec<(Name, Vec<Name>)>,
}

impl<'a> Posts<'a> {
    fn of(sources: &'a Sources) -> Posts<'a> {
        let mut holders = Vec::new();
        for (_, group) in sources.groups() {
            let life = group.block().at_most_once("life");
            let site = life.and_then(|line| line.block().at_most_once("site"));
            holders.extend(site.map(|site| (named(group, "id"), named(site, "id"))));
        }
        let files = sources.own_files();
        for line in files.flat_map(|file| file.checked.lines().deep()) {
            let who = match (line.step(), line.word()) {
                (Some(StepKind::Order), _) => line.one::<Mention>("w").0,
                (Some(StepKind::Wave), _) => named(line, "g"),
                (None, "encounter") => named(line, "group"),
                _ => continue,
            };
            let orders = line.inner().map(Lines::deep).unwrap_or_default();
            let orders = orders.into_iter();
            let man = orders.filter(|order| OrderKind::of(order.word()) == Some(OrderKind::Man));
            holders.extend(man.map(|order| (who.clone(), named(order, "site"))));
        }
        let files = sources.map_files();
        let files = files.filter(|file| file.checked.block() == "sites");
        let sites = files.flat_map(|file| file.checked.lines().all("site"));
        let of_sites = sites.map(|site| {
            let posts = site.block().all("post").map(|post| post.one("id"));
            (site.one("id"), posts.collect())
        });
        Posts {
            draws: Draws(&sources.head().variants),
            holders,
            of_sites: of_sites.collect(),
        }
    }

    /// The characters of the group who prefer a post that nobody ever tells them to hold.
    fn of_others<'l>(&self, group: Given<'l>) -> Vec<(Given<'l>, CalmSlip)> {
        let characters = group.block().all("character");
        let slips = characters.filter_map(|line| {
            let post: Mention = line.at_most_one("prefers")?;
            let own = [named(line, "id"), named(group, "id"), named(group, "side")];
            let is_own = |who: &str| {
                let names = self.draws.names(who);
                own.iter().any(|own| names.contains(own.as_str()))
            };
            let holders = self.holders.iter().filter(|(who, _)| is_own(who));
            let sites: BTreeSet<String> = holders
                .flat_map(|(_, site)| self.draws.names(site))
                .map(str::to_owned)
                .collect();
            let wanted = self.draws.names(&post.0);
            let can_hold = self.of_sites.iter().any(|(site, posts)| {
                sites.contains(site.as_str())
                    && posts.iter().any(|post| wanted.contains(post.as_str()))
            });
            let slip = CalmSlip::PostOfOthers {
                character: line.one("id"),
                post: post.0,
                sites,
            };
            (!can_hold).then_some((line, slip))
        });
        slips.collect()
    }
}

fn named(line: Given, slot: &str) -> String {
    line.one::<Name>(slot).to_string()
}

impl fmt::Display for CalmSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CalmSlip::PairApart { metres } => write!(
                f,
                "the two of a pair can be {metres} m apart: beyond {PAIR_APART_M} m the one never misses the other"
            ),
            CalmSlip::NothingToTurnFor => f.write_str(
                "a route that goes there and back turns here: it needs wait=, and something to do or to look at",
            ),
            CalmSlip::PostOfOthers {
                character,
                post,
                sites,
            } => {
                write!(f, "'{character}' can never take the post '{post}': his group ")?;
                if sites.is_empty() {
                    f.write_str("lives at no site and is never told to man one")
                } else {
                    let sites = sites.iter().map(String::as_str).collect::<Vec<_>>();
                    write!(f, "holds the posts of {} alone", sites.join(", "))
                }
            }
            CalmSlip::Nowhere { group } => write!(
                f,
                "nothing says where the men of the group '{group}' are: they have no life and no order"
            ),
        }
    }
}
