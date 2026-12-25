//! Where each of a mission's people is when it begins, and where he belongs.

use std::collections::BTreeSet;
use std::fmt;
use std::slice;

use mission::cast::{Man, Patrol, Routine, Start};
use mission::map::{Leg, Map, Point, Post, PostPlace, Site};
use mission::words::{Formation, Gun};
use mission::{Arrival, Drawn, Mission, Name, drawn_route};

use super::entries::APART;
use super::posts::{self, PostTable, Posts, Stand};

/// Where a man is when the mission begins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Begins<'a> {
    At(&'a Name),
    /// At his patrol's first stop, when the man before him has gone on from it by `gap` metres.
    Behind {
        man: usize,
        stop: &'a Name,
        gap: f64,
    },
    /// Nowhere: he has no body yet.
    Out(Out),
}

/// Why a man has no body when the mission begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    Awaited,
    Inside,
    NoPost,
    NoPlace,
}

/// For each of the mission's people, in the order of its match's bodies ([`mission::cast::Cast::men`]).
pub fn begins<'a>(mission: &'a Drawn, posts: &Posts) -> Vec<Begins<'a>> {
    let men: Vec<Numbered> = mission.cast.men().into_iter().enumerate().collect();
    let groups = men.chunk_by(|(_, man), (_, next)| man.group == next.group);
    groups.flat_map(|men| of_group(mission, posts, men)).collect()
}

/// A man with his place in the mission's list.
type Numbered<'a> = (usize, Man<'a>);

/// For these men, who are a whole group. Whoever the story brings, by himself or in a wave, has no part in how the others
/// share its life.
fn of_group<'a>(mission: &'a Mission, posts: &Posts, men: &[Numbered<'a>]) -> Vec<Begins<'a>> {
    let there: Vec<&Numbered> = men.iter().filter(is_there).collect();
    let by_life = match mission.cast.groups[men[0].1.group].life.as_ref() {
        Some(Routine::Site(_)) => at_posts(mission, posts, &there),
        Some(Routine::Patrol(patrol)) => in_line(&mission.map, patrol, &there),
        None => vec![Begins::Out(Out::NoPlace); there.len()],
    };
    let mut by_life = by_life.into_iter();
    let begins = men.iter().map(|man| {
        if !is_there(&man) {
            return Begins::Out(Out::Awaited);
        }
        let by_life = by_life.next().expect("a place for each who is there");
        own_start(&man.1).map_or(by_life, |start| Begins::At(&start.at))
    });
    begins.collect()
}

/// Who has which post when the mission begins: at each site, over all who live there and are there.
pub fn posts_at_start(mission: &Mission) -> Posts {
    let men: Vec<Numbered> = mission.cast.men().into_iter().enumerate().collect();
    let sites = mission.map.sites.iter().map(|(name, site)| {
        let lives_here = |(_, man): &&Numbered| matches!(&mission.cast.groups[man.group].life, Some(Routine::Site(home)) if home == name);
        let there: Vec<&Numbered> = men.iter().filter(lives_here).filter(is_there).collect();
        let held = held(site, &there);
        let holder = |post: &Post| {
            let mut held = there.iter().zip(&held);
            held.find_map(|(&&(man, _), his)| his.filter(|his| his.name == post.name).map(|_| man))
        };
        let posts = site.manned_while_calm().map(|post| (post.name.clone(), holder(post)));
        (name.clone(), PostTable::filled(posts))
    });
    sites.collect()
}

/// The post at which this man has his place, as its holder or beside him. None: he has no place at a site.
pub fn post_of<'a>(mission: &'a Mission, posts: &Posts, man: usize) -> Option<(&'a Post, Stand)> {
    let Routine::Site(site) = mission.cast.groups[mission.cast.men()[man].group].life.as_ref()? else {
        return None;
    };
    let stand = posts.get(site)?.post_of(man)?;
    let post = mission.map.sites[site].posts.iter().find(|post| post.name == *stand.post())?;
    Some((post, stand))
}

/// What the life of each man's group has for him, in the order of the match's bodies. `of_life` says it for those of a group who are
/// there when the mission begins; nobody else has a part in it.
fn by_group<'a, T: 'a>(mission: &'a Mission, of_life: impl Fn(Option<&'a Routine>, &[&Numbered<'a>]) -> Vec<Option<T>>) -> Vec<Option<T>> {
    let men: Vec<Numbered> = mission.cast.men().into_iter().enumerate().collect();
    let groups = men.chunk_by(|(_, man), (_, next)| man.group == next.group);
    let of_group = |men: &[Numbered<'a>]| {
        let there: Vec<&Numbered> = men.iter().filter(is_there).collect();
        let mut his = of_life(mission.cast.groups[men[0].1.group].life.as_ref(), &there).into_iter();
        let his = men.iter().map(|man| if is_there(&man) { his.next().flatten() } else { None });
        his.collect::<Vec<_>>()
    };
    groups.flat_map(of_group).collect()
}

fn is_there((_, man): &&Numbered) -> bool {
    man.is_there_at_the_start()
}

/// The point at which the man's own line has him. None: he has none.
pub fn starts_at<'a>(man: &Man<'a>) -> Option<&'a Name> {
    own_start(man).map(|start| &start.at)
}

/// Whether no gun is seen on him: then he takes no part in a fight or a search, and is protected.
pub fn hides_gun(man: &Man) -> bool {
    own_start(man).is_some_and(|start| start.gun == Some(Gun::Hidden))
}

fn own_start<'a>(man: &Man<'a>) -> Option<&'a Start> {
    man.character?.starts.as_ref()
}

/// The points at one of which a man comes in whom the story brings: where it says, or else where he belongs. Empty: he
/// belongs nowhere.
pub fn comes_to<'a>(mission: &'a Mission, man: &Man<'a>, at: Option<&'a Arrival>) -> &'a [Name] {
    let map = &mission.map;
    match (at, own_start(man), &mission.cast.groups[man.group].life) {
        (Some(Arrival::Point(point)), _, _) => slice::from_ref(point),
        (Some(Arrival::Site(site)), _, _) => ways_in(&map.sites[site]),
        (None, Some(start), _) => slice::from_ref(&start.at),
        (None, None, Some(Routine::Site(site))) => ways_in(&map.sites[site]),
        (None, None, Some(Routine::Patrol(patrol))) => {
            first_stop(map, drawn_route(&patrol.routes)).map_or(&[], slice::from_ref)
        }
        (None, None, None) => &[],
    }
}

/// The place to which a man goes whom the story brings: the one that it names, or else where he belongs. None: he belongs
/// nowhere, and stays where he came in.
pub fn goes_to<'a>(mission: &'a Mission, man: &Man<'a>, at: Option<&'a Arrival>) -> Option<&'a Name> {
    match at {
        Some(Arrival::Point(point)) => Some(point),
        Some(Arrival::Site(site)) => Some(&mission.map.sites[site].center),
        None => belongs_at(mission, man),
    }
}

/// Where a man of the mission is whom no game shows: at his own start, in the middle of his site, or where his patrol
/// begins. None: he belongs nowhere.
pub fn belongs_at<'a>(mission: &'a Mission, man: &Man<'a>) -> Option<&'a Name> {
    let map = &mission.map;
    starts_at(man).or_else(|| match mission.cast.groups[man.group].life.as_ref()? {
        Routine::Site(site) => Some(&map.sites[site].center),
        Routine::Patrol(patrol) => first_stop(map, drawn_route(&patrol.routes)),
    })
}

/// The way by which a man leaves the map who came into the match at the point `came_by`: that point if it is one of the
/// map's entries, or else the entry nearest to it. None: the map has no entry.
pub fn way_out<'a>(map: &'a Map, came_by: &Name) -> Option<&'a Name> {
    let from = map.points[came_by].position;
    let entries = map.points.iter().filter(|(_, point)| point.entry.is_some());
    let nearness = |(name, point): &(&Name, &Point)| (*name != came_by, point.position.distance(from));
    let nearest = entries.min_by(|one, other| {
        let ((one_elsewhere, one_away), (other_elsewhere, other_away)) = (nearness(one), nearness(other));
        one_elsewhere.cmp(&other_elsewhere).then(one_away.total_cmp(&other_away))
    });
    nearest.map(|(name, _)| name)
}

/// Where the site's people may get a body. One that names no entry has its centre.
fn ways_in(site: &Site) -> &[Name] {
    match site.entries.as_slice() {
        [] => slice::from_ref(&site.center),
        entries => entries,
    }
}

/// The post that each of these men holds while the site is calm.
fn held<'a>(site: &'a Site, men: &[&Numbered]) -> Vec<Option<&'a Post>> {
    let prefers = men.iter().map(|(_, man)| man.character?.prefers.as_ref());
    let prefers: Vec<Option<&Name>> = prefers.collect();
    posts::held(site, &prefers)
}

/// Each at the post where he has his place.
fn at_posts<'a>(mission: &'a Mission, posts: &Posts, men: &[&Numbered]) -> Vec<Begins<'a>> {
    let begins = men.iter().map(|&&(man, _)| match post_of(mission, posts, man).map(|(post, _)| &post.place) {
        Some(PostPlace::Point(point)) => Begins::At(point),
        Some(PostPlace::Route(routes)) => {
            first_stop(&mission.map, drawn_route(routes)).map_or(Begins::Out(Out::NoPost), Begins::At)
        }
        Some(PostPlace::Inside) => Begins::Out(Out::Inside),
        None => Begins::Out(Out::NoPost),
    });
    begins.collect()
}

/// A pair stands at the first stop together. Whoever else walks with them comes one behind the other, past those who have a
/// start of their own.
fn in_line<'a>(map: &'a Map, patrol: &Patrol, men: &[&Numbered]) -> Vec<Begins<'a>> {
    let Some(stop) = first_stop(map, drawn_route(&patrol.routes)) else {
        return vec![Begins::Out(Out::NoPlace); men.len()];
    };
    let (gap, together) = (gap(patrol), side_by_side(patrol));
    let mut walking = 0;
    let begins = walkers(patrol, men, |_| true).into_iter().map(|walker| {
        walking += usize::from(walker.is_some());
        match walker.and_then(|walker| walker.behind).filter(|_| walking > together) {
            Some(man) => Begins::Behind { man, stop, gap },
            None => Begins::At(stop),
        }
    });
    begins.collect()
}

/// How many of the patrol's men stand at its first stop when the mission begins.
fn side_by_side(patrol: &Patrol) -> usize {
    match patrol.formation {
        Some(Formation::PairSide | Formation::PairLead) => 2,
        Some(Formation::Single) | None => 1,
    }
}

/// A man who walks with his patrol.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walker<'a> {
    pub patrol: &'a Patrol,
    /// The man before him, by his number in the mission's list.
    pub behind: Option<usize>,
}

/// For each of these men of the patrol. None: he has a start of his own or is ordered elsewhere, and does not walk with the others.
fn walkers<'a>(patrol: &'a Patrol, men: &[&Numbered], is_free: impl Fn(usize) -> bool) -> Vec<Option<Walker<'a>>> {
    let mut last = None;
    let walkers = men.iter().map(|(number, man)| match own_start(man) {
        None if is_free(*number) => Some(Walker { patrol, behind: last.replace(*number) }),
        _ => None,
    });
    walkers.collect()
}

/// The mission's people who walk with a patrol while nothing is wrong, in the order of its match's bodies. `is_free`: the story has given
/// this man no order. Whoever has one lives with nobody.
pub fn on_patrol(mission: &Mission, is_free: impl Fn(usize) -> bool) -> Vec<Option<Walker<'_>>> {
    by_group(mission, |life, there| match life {
        Some(Routine::Patrol(patrol)) => walkers(patrol, there, &is_free),
        Some(Routine::Site(_)) | None => Vec::new(),
    })
}

/// The numbers of the men of the mission who walk behind each other or sit together while nothing is wrong, two by two.
/// `is_free`: as for [`on_patrol`].
pub fn pairs(mission: &Mission, posts: &Posts, is_free: impl Fn(usize) -> bool) -> Vec<[usize; 2]> {
    let walkers = on_patrol(mission, &is_free).into_iter().enumerate();
    let walk = walkers.filter_map(|(man, walker)| Some([walker?.behind?, man]));
    let gatherings = mission.map.sites.iter().flat_map(|(site, at)| at.gatherings.values().map(move |gathering| (site, gathering)));
    let sit = gatherings.flat_map(|(site, gathering)| {
        let holders = gathering.posts.iter().filter_map(|post| posts.get(site)?.holder(post));
        let free: Vec<usize> = holders.filter(|&man| is_free(man)).collect();
        let of_two = free.iter().flat_map(|&one| free.iter().map(move |&other| [one, other]));
        of_two.filter(|[one, other]| one < other).collect::<Vec<_>>()
    });
    let sit: BTreeSet<[usize; 2]> = sit.collect();
    walk.chain(sit).collect()
}

/// How far the men of a patrol walk behind each other, in metres; for two side by side: how far apart. One whose file
/// does not say it walks as close as two bodies can stand.
fn gap(patrol: &Patrol) -> f64 {
    match (patrol.gap, patrol.formation) {
        (Some(gap), Some(Formation::PairSide)) => gap.low,
        (Some(gap), _) => (gap.low + gap.high) / 2.0,
        (None, _) => APART,
    }
}

/// A way of a fork may have no stop. None: the route has none at all, which the tool that compiles a mission refuses and
/// loading one does not look at; a man of such a route has no place.
fn first_stop<'a>(map: &'a Map, route: &Name) -> Option<&'a Name> {
    let mut legs = map.routes[route].way.iter();
    let stop = legs.find_map(|leg| match leg {
        Leg::Stop(stop) => Some(stop),
        Leg::Fork(ways) => ways.values().find_map(|way| way.first()),
    });
    stop.map(|stop| &stop.at)
}

impl fmt::Display for Out {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Out::Awaited => "the story brings him",
            Out::Inside => "his post is inside",
            Out::NoPost => "his group's site has no post left for him",
            Out::NoPlace => "neither he nor his group has a place",
        })
    }
}

#[cfg(test)]
pub(super) mod tests {
    use mission::cast::People;
    use mission::kept_mission;

    use mission_run::meadow::drawn;
    use super::*;

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    /// The kept mission with so many people without a name in its group `herd`, who live at the site `lodge`. It has a
    /// door at the bridge, a round for after an alarm, a fire at the log and a bed inside.
    pub(in super::super) fn with_a_herd(count: i64) -> Mission {
        let mut mission = kept_mission();
        let villagers = &mission.cast.groups[&name("villagers")];
        let people = villagers.people.iter();
        let mut people = people.filter(|people| matches!(people, People::Unnamed { .. }));
        let mut herd = people.next().expect("people without a name").clone();
        if let People::Unnamed { count: its, .. } = &mut herd {
            *its = count;
        }
        let group = mission.cast.groups.get_mut(&name("herd")).expect("a herd");
        group.people = vec![herd];
        group.life = Some(Routine::Site(name("lodge")));
        mission
    }

    #[test]
    fn a_waves_men_wait_for_the_story_and_take_no_post() {
        let mut mission = with_a_herd(1);
        let herd = mission.cast.groups.get_mut(&name("herd")).expect("a herd");
        let People::Unnamed { person, .. } = herd.people[0].clone() else {
            panic!("the herd has no names");
        };
        let wave = People::Wave {
            wave: 0,
            count: 2,
            person,
        };
        herd.people.insert(0, wave);
        assert_eq!(begin(&mission, "herd"), ["Awaited", "Awaited", "bridge"]);
    }

    /// The point at which each man of the group begins, how far behind whom, or why he is out.
    fn begin(mission: &Mission, group: &str) -> Vec<String> {
        let mission = drawn(mission.clone());
        let posts = posts_at_start(&mission);
        let men = mission.cast.men().into_iter().zip(begins(&mission, &posts));
        men.filter(|(man, _)| man.group.as_str() == group)
            .map(|(_, begins)| match begins {
                Begins::At(point) => point.to_string(),
                Begins::Behind { man, stop, gap } => format!("{stop}, {gap} m behind {man}"),
                Begins::Out(why) => format!("{why:?}"),
            })
            .collect()
    }

    /// The baker waits for the story and the weaver stands on the log, as their own lines say; the two others walk their
    /// group's route as a pair, and stand at its first stop together. In single file the second comes behind the first.
    #[test]
    fn a_man_begins_where_his_own_line_says_and_else_where_his_group_lives() {
        let mut mission = kept_mission();
        let villagers = mission.cast.groups.get_mut(&name("villagers"));
        let villagers = villagers.expect("villagers");
        let Some(People::Character(weaver)) = villagers.people.last_mut() else {
            panic!("the weaver is not the last of them");
        };
        weaver.starts = Some(Start {
            at: name("log"),
            has_body: true,
            pose: None,
            gun: None,
        });
        let begin = |mission: &Mission| begin(mission, "villagers");
        assert_eq!(begin(&mission), ["Awaited", "bridge", "bridge", "log"]);
        let villagers = mission.cast.groups.get_mut(&name("villagers"));
        let Some(Routine::Patrol(patrol)) = &mut villagers.expect("villagers").life else {
            panic!("the villagers walk a patrol");
        };
        patrol.formation = Some(Formation::Single);
        assert_eq!(
            begin(&mission),
            ["Awaited", "bridge", "bridge, 4.5 m behind 1", "log"]
        );
        let villagers = mission.cast.groups.get_mut(&name("villagers"));
        villagers.expect("villagers").life = None;
        assert_eq!(begin(&mission), ["Awaited", "NoPlace", "NoPlace", "log"]);
    }

    /// The bakery is where the baker's own line has him, and the villager after him belongs to no place without his route.
    #[test]
    fn whoever_is_brought_goes_to_the_place_that_the_story_names_and_else_where_he_belongs() {
        let mut mission = with_a_herd(1);
        let lodge = mission.map.sites.get_mut(&name("lodge")).expect("a lodge");
        lodge.center = name("log");
        lodge.entries = vec![name("bridge")];
        let goes = |mission: &Mission, man: usize, at: Option<Arrival>| {
            let men = mission.cast.men();
            goes_to(mission, &men[man], at.as_ref()).map(Name::to_string)
        };
        let bakery = mission.cast.men()[0].character.expect("the baker");
        let bakery = bakery.starts.as_ref().expect("his line").at.to_string();
        let to = |point: &str| Some(point.to_owned());
        assert_eq!(goes(&mission, 0, Some(Arrival::Point(name("tree_1")))), to("tree_1"));
        assert_eq!(goes(&mission, 0, Some(Arrival::Site(name("lodge")))), to("log"));
        assert_eq!(goes(&mission, 0, None), Some(bakery));
        let villagers = mission.cast.groups.get_mut(&name("villagers"));
        villagers.expect("villagers").life = None;
        assert_eq!(goes(&mission, 1, None), None);
    }

    /// Where the man of this number comes in if the story brings him.
    fn comes(mission: &Mission, man: usize, at: Option<Arrival>) -> Vec<String> {
        let points = comes_to(mission, &mission.cast.men()[man], at.as_ref());
        points.iter().map(Name::to_string).collect()
    }

    /// The baker's own line has him at the bakery, and the villager after him walks a route from the bridge.
    #[test]
    fn whoever_is_brought_comes_where_the_story_says_and_else_where_he_belongs() {
        let mut mission = kept_mission();
        let bakery = mission.cast.men()[0].character.expect("the baker");
        let bakery = bakery.starts.as_ref().expect("his line").at.to_string();
        assert_eq!(
            comes(&mission, 0, Some(Arrival::Point(name("log")))),
            ["log"]
        );
        assert_eq!(comes(&mission, 0, None), [bakery]);
        assert_eq!(comes(&mission, 1, None), ["bridge"]);
        let villagers = mission.cast.groups.get_mut(&name("villagers"));
        villagers.expect("villagers").life = None;
        assert!(comes(&mission, 1, None).is_empty());
    }

    #[test]
    fn whoever_is_brought_to_a_site_comes_by_its_entries_and_else_at_its_centre() {
        let mut mission = with_a_herd(1);
        let men = mission.cast.men();
        let herdsman = men.iter().position(|man| man.group.as_str() == "herd");
        let herdsman = herdsman.expect("a herdsman");
        let lodge = mission.map.sites.get_mut(&name("lodge")).expect("a lodge");
        lodge.center = name("bridge");
        lodge.entries = vec![name("log"), name("bridge")];
        assert_eq!(comes(&mission, herdsman, None), ["log", "bridge"]);
        let to_the_lodge = Some(Arrival::Site(name("lodge")));
        assert_eq!(comes(&mission, 0, to_the_lodge.clone()), ["log", "bridge"]);
        let lodge = mission.map.sites.get_mut(&name("lodge")).expect("a lodge");
        lodge.entries.clear();
        assert_eq!(comes(&mission, 0, to_the_lodge), ["bridge"]);
    }

    #[test]
    fn the_men_of_a_site_begin_at_their_posts() {
        let begin = |mission: &Mission| begin(mission, "herd");
        assert_eq!(
            begin(&with_a_herd(4)),
            ["bridge", "log", "Inside", "NoPost"]
        );
        let mut mission = with_a_herd(2);
        let lodge = mission.map.sites.get_mut(&name("lodge")).expect("a lodge");
        lodge.when_wary = None;
        lodge.posts.retain(|post| post.name != name("door"));
        assert_eq!(begin(&mission), ["bridge", "log"], "the round's first stop");
    }

    /// The lodge's men at the door and at the fire talk with each other. The third has his bed, and the villagers walk.
    #[test]
    fn the_men_of_a_patrol_and_of_a_gathering_are_together() {
        let mission = with_a_herd(3);
        let men = mission.cast.men();
        let first_of = |group: &str| men.iter().position(|man| man.group.as_str() == group).expect("such a group");
        let [villager, herdsman] = [first_of("villagers") + 1, first_of("herd")];
        assert_eq!(pairs(&mission, &posts_at_start(&mission), |_| true), [[villager, villager + 1], [herdsman, herdsman + 1]]);
        assert_eq!(pairs(&mission, &posts_at_start(&mission), |man| man != villager), [[herdsman, herdsman + 1]]);
        assert_eq!(pairs(&mission, &posts_at_start(&mission), |man| man != herdsman), [[villager, villager + 1]]);
    }

    #[test]
    fn a_man_whom_the_story_brings_leaves_the_posts_to_those_who_are_there() {
        let mut mission = with_a_herd(2);
        let baker = mission.cast.groups[&name("villagers")].people[0].clone();
        let herd = mission.cast.groups.get_mut(&name("herd")).expect("a herd");
        herd.people.insert(0, baker);
        assert_eq!(begin(&mission, "herd"), ["Awaited", "bridge", "log"]);
    }

    /// Both are of one side, so the herd's man comes before the villagers. The baker waits for the story, and the weaver stands
    /// where his own line says.
    #[test]
    fn two_groups_of_one_site_share_its_posts() {
        let mut mission = with_a_herd(1);
        let side = mission.cast.groups[&name("herd")].side.clone();
        let villagers = mission.cast.groups.get_mut(&name("villagers")).expect("villagers");
        (villagers.side, villagers.life) = (side, Some(Routine::Site(name("lodge"))));
        assert_eq!(begin(&mission, "herd"), ["bridge"]);
        assert_eq!(begin(&mission, "villagers"), ["Awaited", "log", "Inside", "bridge"]);
    }

    /// No tool of ours writes such a route; a file that has one all the same must not take a match with it.
    #[test]
    fn a_patrol_on_a_route_without_a_stop_has_no_place() {
        let mut mission = kept_mission();
        mission.map.routes.values_mut().for_each(|route| route.way.clear());
        assert_eq!(begin(&mission, "villagers")[1..3], ["NoPlace", "NoPlace"]);
    }

    /// Its route begins with a fork, whose way across has no stop.
    #[test]
    fn a_patrol_begins_at_the_first_stop_that_a_way_has() {
        let mut mission = kept_mission();
        let villagers = &mission.cast.groups[&name("villagers")];
        let Some(Routine::Patrol(patrol)) = villagers.life.clone() else {
            panic!("the villagers do not walk");
        };
        let route = mission.map.routes.get_mut(&patrol.routes[0]).expect("a route");
        let Leg::Stop(mut stop) = route.way[0].clone() else {
            panic!("the route begins with a fork");
        };
        stop.at = name("log");
        let fork = [(name("across"), Vec::new()), (name("round"), vec![stop])];
        route.way.insert(0, Leg::Fork(fork.into()));
        assert_eq!(
            begin(&mission, "villagers")[1..3],
            ["log", "log"]
        );
    }
}
