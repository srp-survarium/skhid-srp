//! Where men come in: a trap in reach of such a place would go off as a man whom it does not spare appears there,
//! whichever of the two is first.

use std::collections::{BTreeMap, BTreeSet};

use mission::Name;
use mission::map::Position;
use mission::things::is_in_reach;

use super::TrapSlip;
use crate::files::{FileFault, Sources};
use crate::forms::StepKind;
use crate::map::position;
use crate::read::{Given, Mention};
use crate::rules::Breach;
use crate::rules::draws::Draws;
use crate::things::spared;

/// A man of this side, or a player, can appear at what this word of a file names.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Comer {
    side: Name,
    at: Place,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    Point(String),
    /// Where the posts of this site are.
    Posts(String),
    /// Where the story lets the people of this site in.
    Entries(String),
    /// Where this patrol begins.
    Patrol(String),
}

/// Each trap that lies in reach of a place where somebody comes in whom it does not spare, told once.
pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let map = Map::of(sources);
    let comers = comers(sources);
    let ways: Vec<_> = Draws(&sources.head().variants).all().collect();
    let mut faults = Vec::new();
    for (file, trap) in sources.lines_of("things", "trap") {
        let spared = spared(trap);
        let points: Vec<Name> = trap.one("at");
        let caught = points.iter().find_map(|point| {
            ways.iter().find_map(|meant| {
                let lies = map.points.get(&meant(point.as_str()))?;
                let mut caught = comers.iter().filter(|comer| !spared.contains(&comer.side));
                caught.find_map(|comer| {
                    let places = map.places(&comer.at, meant);
                    let mut places = places.into_iter();
                    let near = places.find(|(_, there)| is_in_reach(*lies, *there));
                    near.map(|(at, _)| (point.clone(), comer.side.clone(), at))
                })
            })
        });
        faults.extend(caught.map(|(point, side, at)| {
            let slip = TrapSlip::WhereTheyComeIn {
                trap: trap.one("id"),
                point,
                side,
                at,
            };
            file.fault(trap.node.line, Breach::Trap(slip))
        }));
    }
    faults
}

/// Every line that says where somebody can appear: a person's own start, the posts and the patrol of a group's life,
/// the entries of a wave, the director or a step that brings, and where the players begin and come back.
fn comers(sources: &Sources) -> BTreeSet<Comer> {
    let mut comers = BTreeSet::new();
    let mut groups = BTreeMap::new();
    for (_, group) in sources.groups() {
        let (name, side): (Name, Name) = (group.one("id"), group.one("side"));
        let life = group.block().at_most_once("life");
        let site = life.and_then(|life| life.block().at_most_once("site"));
        let patrol = life.and_then(|life| life.block().at_most_once("patrol"));
        let site = site.map(|line| line.one::<Name>("id").to_string());
        let routes: Vec<Name> = patrol.map(|line| line.one("route")).unwrap_or_default();
        // Who has a start of his own comes in there, and nowhere else.
        let mut unnamed_or_unplaced = group.block().all("characters").next().is_some();
        let mut names = vec![name.to_string(), side.to_string()];
        for character in group.block().all("character") {
            names.push(character.one::<Name>("id").to_string());
            let starts = character.block().at_most_once("starts");
            unnamed_or_unplaced |= starts.is_none();
            comers.extend(starts.map(|starts| Comer {
                side: side.clone(),
                at: Place::Point(starts.one::<Name>("at").to_string()),
            }));
        }
        let site = site.filter(|_| unnamed_or_unplaced);
        // Any of a patrol's routes can be the one that is drawn.
        let routes = routes.iter().filter(|_| unnamed_or_unplaced);
        let patrol = routes.map(|route| Place::Patrol(route.to_string()));
        let at = site.clone().map(Place::Posts).into_iter().chain(patrol);
        comers.extend(at.map(|at| Comer {
            side: side.clone(),
            at,
        }));
        groups.insert(name.to_string(), Group { side, site, names });
    }
    let players = sources.lines_of("cast", "side");
    let players = players.filter(|(_, side)| side.flag("with-players"));
    let players: Vec<Name> = players.map(|(_, side)| side.one("id")).collect();
    let mut respawns = vec![sources.head().start.to_string()];
    let draws = Draws(&sources.head().variants);
    for line in sources
        .own_files()
        .flat_map(|file| file.checked.lines().deep())
    {
        match line.step() {
            Some(StepKind::Checkpoint) => respawns.push(line.one::<Name>("at").to_string()),
            Some(StepKind::Wave | StepKind::Pressure) => {
                let Mention(group) = line.one("g");
                let from: Vec<Name> = line.one("from");
                let group = draws.names(&group);
                let sides = groups
                    .iter()
                    .filter(|(name, _)| group.contains(name.as_str()));
                for (_, group) in sides {
                    comers.extend(from.iter().map(|point| Comer {
                        side: group.side.clone(),
                        at: Place::Point(point.to_string()),
                    }));
                }
            }
            Some(StepKind::Bring) => comers.extend(brought(line, &groups, draws)),
            _ => {}
        }
    }
    let of_points = sources.map_files();
    let of_points = of_points.filter(|file| file.checked.block() == "points");
    let back = of_points.flat_map(|file| file.checked.lines().all("respawn-group"));
    let back = back.filter(|group| respawns.contains(&group.one::<Name>("id").to_string()));
    for point in back.flat_map(Given::names) {
        comers.extend(players.iter().map(|side| Comer {
            side: side.clone(),
            at: Place::Point(point.to_string()),
        }));
    }
    comers
}

struct Group {
    side: Name,
    /// The site that the group lives at.
    site: Option<String>,
    /// What a step can call the group or one of its people by.
    names: Vec<String>,
}

/// Where a `bring` lets its people in: where it says, or else where they belong, which is their own start and
/// patrol, told already, and the entries of their site.
fn brought(line: Given, groups: &BTreeMap<String, Group>, draws: Draws) -> Vec<Comer> {
    let Mention(who) = line.one("w");
    let who = draws.names(&who);
    let groups = groups
        .values()
        .filter(|group| group.names.iter().any(|name| who.contains(name.as_str())));
    let at: Option<Mention> = line.at_most_one("at");
    let comers = groups.filter_map(|group| {
        let at = match &at {
            // A point or a site, by what the map has of this name.
            Some(Mention(word)) => Some(Place::Point(word.clone())),
            None => group.site.clone().map(Place::Entries),
        };
        at.map(|at| Comer {
            side: group.side.clone(),
            at,
        })
    });
    comers.collect()
}

/// The places of the mission's map.
struct Map<'a> {
    points: BTreeMap<String, Position>,
    sites: BTreeMap<String, Given<'a>>,
    /// The first stop of each route.
    patrols: BTreeMap<String, String>,
}

impl<'a> Map<'a> {
    fn of(sources: &'a Sources) -> Map<'a> {
        let lines = |block: &'static str, word: &'static str| {
            let files = sources.map_files();
            let files = files.filter(move |file| file.checked.block() == block);
            files.flat_map(move |file| file.checked.lines().all(word))
        };
        let named = |line: Given| line.one::<Name>("id").to_string();
        let points = lines("points", "point").map(|line| (named(line), position(line)));
        let sites = lines("sites", "site").map(|line| (named(line), line));
        let patrols = lines("routes", "route").filter_map(|route| {
            let mut stops = route.block().deep().into_iter();
            let first = stops.find(|line| line.word() == "stop")?;
            Some((named(route), first.one::<Name>("at").to_string()))
        });
        Map {
            points: points.collect(),
            sites: sites.collect(),
            patrols: patrols.collect(),
        }
    }

    /// The points of a place when the options are drawn so that each word stands for what `meant` says of it, each
    /// with its name.
    fn places(&self, place: &Place, meant: &dyn Fn(&str) -> String) -> Vec<(String, Position)> {
        let site = |name: &str| self.sites.get(&meant(name)).copied();
        let words = match place {
            // Where a `bring` says, a point or a site.
            Place::Point(word) => site(word).map_or_else(|| vec![word.clone()], ways_in),
            Place::Posts(name) => site(name).map_or_else(Vec::new, |site| self.posts(site, meant)),
            Place::Entries(name) => site(name).map_or_else(Vec::new, ways_in),
            Place::Patrol(route) => self
                .patrols
                .get(&meant(route))
                .cloned()
                .into_iter()
                .collect(),
        };
        let words = words.iter().map(|word| meant(word));
        words
            .filter_map(|word| self.points.get(&word).map(|position| (word, *position)))
            .collect()
    }

    /// Where the men of a site can stand while nothing is wrong, whatever is drawn. A post inside has no point, and a post
    /// that is manned only after an alarm is walked to.
    fn posts(&self, site: Given, meant: &dyn Fn(&str) -> String) -> Vec<String> {
        let wary = site.block().at_most_once("when-wary");
        let later: Vec<Name> = wary
            .and_then(|line| line.at_most_one("man"))
            .unwrap_or_default();
        let posts = site.block().all("post");
        let posts = posts.filter(|post| !later.contains(&post.one("id")));
        let points = posts.flat_map(|post| {
            let at: Option<Name> = post.at_most_one("at");
            let routes: Vec<Name> = post.at_most_one("route").unwrap_or_default();
            let routes = routes.into_iter();
            let begins =
                routes.filter_map(|route| self.patrols.get(&meant(route.as_str())).cloned());
            at.map(|at| at.to_string())
                .into_iter()
                .chain(begins)
                .collect::<Vec<_>>()
        });
        points.collect()
    }
}

fn ways_in(site: Given) -> Vec<String> {
    let entries = site.block().all("entry");
    let entries: Vec<String> = entries
        .map(|entry| entry.one::<Name>("at").to_string())
        .collect();
    if entries.is_empty() {
        vec![site.one::<Name>("center").to_string()]
    } else {
        entries
    }
}
