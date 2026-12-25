//! Men who do not fight yet: where they are, what they do there and whom they miss.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use mission::cast::Patrol;
use mission::map::WhenWary;
use mission::words::Formation;
use mission::{Name, Span};

use super::draws::Draws;
use super::{Breach, Men};
use crate::files::{File, FileFault, Sources};
use crate::forms::{OrderKind, StepKind};
use crate::read::{Given, Lines, Mention};

/// Calm men who would stand about, or not do what they are there for.
#[derive(Clone, Debug, PartialEq)]
pub enum CalmSlip {
    /// The one of a pair would never miss the other, so far behind can he be.
    PairApart { metres: f64 },
    /// A route that goes there and back ends here, and there is nothing to wait for.
    NothingToTurnFor,
    /// The site says `boss-inside`, and nobody would go into the house.
    BossStaysOut(StaysOut),
    /// Nothing says where the men of this group are.
    Nowhere { group: Name },
    /// The post that a character prefers belongs to none of the sites whose posts his group ever holds: these.
    PostOfOthers {
        character: Name,
        post: String,
        sites: BTreeSet<String>,
    },
    /// A character who has no body at the start, or no place, and whom no line brings or orders.
    NeverComes { character: Name },
    /// The groups that live at this site can have more men there than it has posts.
    Crowded {
        groups: Vec<Name>,
        men: i64,
        site: String,
        posts: i64,
    },
    /// The site has more posts that are always manned than the groups that live there can have men.
    AlwaysUnmanned {
        groups: Vec<Name>,
        men: i64,
        site: String,
        posts: i64,
    },
}

/// A site's posts against the men who live there. A man for whom his site has no post gets no body: he counts as alive,
/// and nobody can kill him. A post that is manned only after an alarm is nobody's when the mission begins. And a post
/// that is always manned needs a man in the smallest match too: lines of the mission may count on whoever stands there.
/// Several groups can live at one site, so their men are counted together.
pub(super) fn sites_against_men(sources: &Sources, men: &Men) -> Vec<FileFault> {
    let files = sources.map_files();
    let files = files.filter(|file| file.checked.block() == "sites");
    let sites = files.flat_map(|file| file.checked.lines().all("site"));
    // Of each site, its posts that are manned from the start and, of those, the ones that are always manned.
    let posts: Vec<(Name, i64, i64)> = sites
        .map(|site| {
            let wary = site.block().at_most_once("when-wary");
            let kept_back: Vec<Name> = wary
                .and_then(|line| line.at_most_one("man"))
                .unwrap_or_default();
            let posts = site.block().all("post");
            let manned: Vec<Given> = posts
                .filter(|post| !kept_back.contains(&post.one("id")))
                .collect();
            let always = manned.iter().filter(|post| post.flag("always")).count();
            (site.one("id"), manned.len() as i64, always as i64)
        })
        .collect();
    let groups = sources.groups().filter_map(|(file, group)| {
        let life = group.block().at_most_once("life")?;
        Some(Living {
            file,
            line: life.block().at_most_once("site")?,
            group: group.one("id"),
        })
    });
    let groups: Vec<Living> = groups.collect();
    let ways: Vec<_> = Draws(&sources.head().variants).all().collect();
    let mut faults = Vec::new();
    for (site, manned, always) in posts {
        // Who lives at the site when the options are drawn, and how many men that is.
        let living = |counted: &BTreeMap<String, i64>| -> Vec<(Vec<&Living>, i64)> {
            let at_the_site = ways.iter().map(|meant| {
                let lives_here =
                    |living: &&Living| meant(&named(living.line, "id")) == site.as_str();
                let here: Vec<&Living> = groups.iter().filter(lives_here).collect();
                let men = here
                    .iter()
                    .filter_map(|living| counted.get(living.group.as_str()));
                let men = men.sum();
                (here, men)
            });
            at_the_site.filter(|(here, _)| !here.is_empty()).collect()
        };
        let mut told = |here: &[&Living], slip: CalmSlip| {
            let first = here[0];
            faults.push(first.file.fault(first.line.node.line, Breach::Calm(slip)));
        };
        let names = |here: &[&Living]| here.iter().map(|living| living.group.clone()).collect();
        if let Some((here, men)) = living(&men.at_start).iter().find(|(_, men)| *men > manned) {
            told(
                here,
                CalmSlip::Crowded {
                    groups: names(here),
                    men: *men,
                    site: site.to_string(),
                    posts: manned,
                },
            );
        }
        if let Some((here, men)) = living(&men.fewest_at_start)
            .iter()
            .find(|(_, men)| *men < always)
        {
            told(
                here,
                CalmSlip::AlwaysUnmanned {
                    groups: names(here),
                    men: *men,
                    site: site.to_string(),
                    posts: always,
                },
            );
        }
    }
    faults
}

/// A group that lives at a site, and the line that says so.
struct Living<'a> {
    file: &'a File,
    line: Given<'a>,
    group: Name,
}

/// `'one' and 'other'`.
fn all_of(groups: &[Name]) -> String {
    let groups = groups.iter().map(|group| format!("'{group}'"));
    groups.collect::<Vec<_>>().join(" and ")
}

/// Why `boss-inside` takes nobody into the house.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StaysOut {
    NoBossPost,
    /// The post is walked, or inside already.
    NoPoint,
    /// The line arranges the post in another way too.
    Arranged,
    NoEntry,
}

/// The sites whose boss would not get into the house although they say so, by their `when-wary` lines.
fn bosses_left_out(site: Given) -> Option<(Given, CalmSlip)> {
    let wary = site.block().at_most_once("when-wary")?;
    if !wary.flag("boss-inside") {
        return None;
    }
    let is_boss = |name: &Name| name.as_str() == WhenWary::BOSS;
    let keep: Vec<Name> = wary.one("keep");
    let others = ["man", "leave"].into_iter().filter_map(|word| wary.at_most_one::<Vec<Name>>(word));
    let arranged = std::iter::once(keep).chain(others).flatten().any(|post| is_boss(&post));
    let boss = site.block().all("post").find(|post| is_boss(&post.one("id")));
    let why = match boss {
        None => StaysOut::NoBossPost,
        Some(post) if !post.has("at") => StaysOut::NoPoint,
        Some(_) if arranged => StaysOut::Arranged,
        Some(_) if site.block().all("entry").next().is_none() => StaysOut::NoEntry,
        Some(_) => return None,
    };
    Some((wary, CalmSlip::BossStaysOut(why)))
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    for file in sources
        .map_files()
        .filter(|file| file.checked.block() == "sites")
    {
        let slips = file.checked.lines().all("site").filter_map(bosses_left_out);
        faults.extend(slips.map(|(line, slip)| file.fault(line.node.line, Breach::Calm(slip))));
    }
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
    let ordered = called(sources, &[StepKind::Order]);
    let brought = called(sources, &[StepKind::Order, StepKind::Bring]);
    for (file, group) in sources.groups() {
        let slips = [pair_apart(group), nowhere(group, &ordered)];
        let slips = slips.into_iter().flatten();
        let slips = slips.chain(never_come(group, &ordered, &brought));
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
    (is_pair && gap.high > Patrol::PAIR_APART.0).then_some((patrol, slip))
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

/// The characters who wait for the story to bring them, and are never asked for: they have no body at the start, or
/// nothing says where they are.
fn never_come<'a>(
    group: Given<'a>,
    ordered: &BTreeSet<String>,
    brought: &BTreeSet<String>,
) -> Vec<(Given<'a>, CalmSlip)> {
    if group.flag("template") {
        return Vec::new();
    }
    let has_life = group.block().at_most_once("life").is_some();
    let is_placed = has_life || ordered.contains(&named(group, "id"));
    let characters = group.block().all("character");
    let waiting = characters.filter(|line| match line.block().at_most_once("starts") {
        Some(starts) => !starts.at_most_one("body").unwrap_or(true),
        None => !is_placed,
    });
    let unasked = waiting.filter(|line| {
        let own = [named(*line, "id"), named(group, "id"), named(group, "side")];
        !own.iter().any(|own| brought.contains(own))
    });
    let slip = |line: Given<'a>| {
        let character = line.one("id");
        (line, CalmSlip::NeverComes { character })
    };
    unasked.map(slip).collect()
}

/// Whom some step of these kinds names in at least one way to draw the options. Where another way is drawn, nobody asks
/// for such men, and they never come.
fn called(sources: &Sources, kinds: &[StepKind]) -> BTreeSet<String> {
    let lines = sources
        .own_files()
        .flat_map(|file| file.checked.lines().deep());
    let steps = lines.filter(|line| line.step().is_some_and(|kind| kinds.contains(&kind)));
    let draws = Draws(&sources.head().variants);
    let mut called = BTreeSet::new();
    for step in steps {
        let Mention(who) = step.one("w");
        called.extend(draws.names(&who).into_iter().map(str::to_owned));
    }
    called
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
                "the two of a pair can be {metres} m apart: beyond {} m the one never misses the other",
                Patrol::PAIR_APART.0
            ),
            CalmSlip::NothingToTurnFor => f.write_str(
                "a route that goes there and back turns here: it needs wait=, and something to do or to look at",
            ),
            CalmSlip::BossStaysOut(why) => {
                f.write_str("`boss-inside` takes the holder of the post `boss` into the house, and ")?;
                f.write_str(match why {
                    StaysOut::NoBossPost => "this site has no such post",
                    StaysOut::NoPoint => "that post has no point at=",
                    StaysOut::Arranged => "keep=, man= or leave= names that post too",
                    StaysOut::NoEntry => "this site has no entry, which is what inside means",
                })
            }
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
            CalmSlip::NeverComes { character } => write!(
                f,
                "'{character}' never comes: he has no body or no place at the start, and no line brings or orders him"
            ),
            CalmSlip::Crowded {
                groups,
                men,
                site,
                posts,
            } => write!(
                f,
                "{} can have {men} men at the site '{site}', which has posts for {posts}: a man without a post \
                 has no body, and nobody can kill him",
                all_of(groups)
            ),
            CalmSlip::AlwaysUnmanned {
                groups,
                men,
                site,
                posts,
            } => write!(
                f,
                "{} can have as few as {men} men at the start, and the site '{site}' has {posts} posts that are \
                 always manned: one of them would stand empty",
                all_of(groups)
            ),
            CalmSlip::Nowhere { group } => write!(
                f,
                "nothing says where the men of the group '{group}' are: they have no life and no order"
            ),
        }
    }
}
