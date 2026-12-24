//! What changes for the men of a group once it stays on guard for the rest of the run, after a fight, a found body or a missed
//! man: a site has other posts ([`WhenWary`]), and a patrol walks another route ([`Route::when_wary`]).

use std::collections::BTreeMap;

use mission::cast::{Patrol, Routine};
use mission::map::{Map, Post, PostPlace, Route, Site, WhenWary};
use mission::words::PostKind;
use mission::{Mission, Name};

use super::cast::{on_patrol, posts_held};

/// How a group lives while nothing has happened, and once it stays on guard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Footing {
    Calm,
    OnGuard,
}

impl Footing {
    /// The way that a group goes which was given this route.
    pub fn walks<'a>(self, map: &'a Map, route: &Name) -> &'a Route {
        let own = &map.routes[route];
        match (self, &own.when_wary) {
            (Footing::OnGuard, Some(other)) => &map.routes[other],
            (Footing::Calm, _) | (Footing::OnGuard, None) => own,
        }
    }
}

/// The place of a man on guard.
#[derive(Clone, Copy, Debug)]
pub enum OnGuard<'a> {
    At(&'a Post),
    /// He is with the man who holds this post, `first` in the mission's list ([`mission::cast::Cast::men`]).
    Beside { post: &'a Post, first: usize },
}

/// The same by the post's name.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Stand {
    At(Name),
    Beside(Name),
}

impl Stand {
    fn post(&self) -> &Name {
        match self {
            Stand::At(post) | Stand::Beside(post) => post,
        }
    }
}

/// The groups that stay on guard, and the places of their men, by their numbers in the mission's list.
#[derive(Debug, Default)]
pub struct Guards {
    /// The places at the sites whose posts are others on guard.
    stands: BTreeMap<usize, Stand>,
    /// The men of each group on guard when its places were given out.
    men_of: BTreeMap<Name, Vec<usize>>,
}

/// A man whose place is to be found.
struct Man<'a> {
    prefers: Option<&'a Name>,
    /// Where he belongs until now.
    now: Stand,
}

impl Guards {
    /// This group stays on guard, and these are its men. Gives those who have another place or walk another way from now on,
    /// whoever holds a post before those who are with him. None: nothing has changed since it was asked last.
    pub fn take_places(&mut self, mission: &Mission, group: &Name, men: Vec<usize>) -> Option<Vec<usize>> {
        if self.men_of.get(group) == Some(&men) {
            return None;
        }
        let mut moved = self.share_posts(mission, group, &men).unwrap_or_default();
        if !self.men_of.contains_key(group) {
            let mut walk = self.who_walk_another_way(mission, &men);
            walk.retain(|man| !moved.contains(man));
            moved.extend(walk);
        }
        moved.sort_by_key(|man| matches!(self.stands.get(man), Some(Stand::Beside(_))));
        self.men_of.insert(group.clone(), men);
        Some(moved)
    }

    /// Whose place is another one now that these men share the posts of their site. None: it has the same posts as ever, or
    /// they live at none.
    fn share_posts(&mut self, mission: &Mission, group: &Name, men: &[usize]) -> Option<Vec<usize>> {
        let site = home(mission, group)?;
        let wary = site.when_wary.as_ref()?;
        let (all, held) = (mission.cast.men(), posts_held(mission));
        // Whoever has no body holds no post either: he sleeps inside, or no post was left for him.
        let with_a_body = men.iter().filter_map(|&number| {
            let calm = held[number].filter(|post| post.place != PostPlace::Inside)?;
            let now = self.stands.get(&number).cloned();
            let man = Man {
                prefers: all[number].character.and_then(|own| own.prefers.as_ref()),
                now: now.unwrap_or_else(|| Stand::At(calm.name.clone())),
            };
            Some((number, man))
        });
        let (numbers, sharing): (Vec<usize>, Vec<Man>) = with_a_body.unzip();
        let stands = share(site, wary, &|one, other| are_near(&mission.map, one, other), &sharing);
        let moved = numbers.iter().zip(&sharing).zip(&stands);
        let moved = moved.filter(|((_, man), stand)| man.now != **stand);
        let moved: Vec<usize> = moved.map(|((number, _), _)| *number).collect();

        self.stands.retain(|number, _| all[*number].group != group);
        self.stands.extend(numbers.into_iter().zip(stands));
        Some(moved)
    }

    /// Those of these men who walk a route that is another one on guard: with their patrol, or as their post's round.
    fn who_walk_another_way(&self, mission: &Mission, men: &[usize]) -> Vec<usize> {
        let (patrols, held) = (on_patrol(mission, |man| men.contains(&man)), posts_held(mission));
        let route = |man: usize| {
            let at = match self.of(mission, man) {
                Some(OnGuard::At(post) | OnGuard::Beside { post, .. }) => Some(post),
                None => held[man],
            };
            let round = at.and_then(|post| match &post.place {
                PostPlace::Route(route) => Some(route),
                PostPlace::Point(_) | PostPlace::Inside => None,
            });
            patrols[man].map(|walker| &walker.patrol.route).or(round)
        };
        let has_another = |route: &Name| mission.map.routes[route].when_wary.is_some();
        men.iter().copied().filter(|&man| route(man).is_some_and(has_another)).collect()
    }

    /// How the group of this man lives.
    pub fn footing(&self, mission: &Mission, man: usize) -> Footing {
        if self.men_of.contains_key(mission.cast.men()[man].group) { Footing::OnGuard } else { Footing::Calm }
    }

    /// None: his group does not stay on guard, or its site has no place for him.
    pub fn of<'a>(&self, mission: &'a Mission, man: usize) -> Option<OnGuard<'a>> {
        let group = mission.cast.men()[man].group;
        let stand = self.stands.get(&man)?;
        let post = post(home(mission, group)?, stand.post())?;
        match stand {
            Stand::At(_) => Some(OnGuard::At(post)),
            Stand::Beside(name) => {
                let men = mission.cast.men();
                let is_first = |&(&other, his): &(&usize, &Stand)| men[other].group == group && *his == Stand::At(name.clone());
                let (&first, _) = self.stands.iter().find(is_first)?;
                Some(OnGuard::Beside { post, first })
            }
        }
    }

    /// The men with whom he stands or walks: those of his post, and the holder of another so near that the two are a pair.
    /// None: as for [`Self::of`].
    pub fn mates(&self, mission: &Mission, man: usize) -> Option<Vec<usize>> {
        let men = mission.cast.men();
        let group = men[man].group;
        let (site, his) = (home(mission, group)?, self.stands.get(&man)?);
        let is_mate = |other: &Stand| match (his, other) {
            _ if his.post() == other.post() => true,
            (Stand::At(one), Stand::At(other)) => {
                let posts = post(site, one).zip(post(site, other));
                posts.is_some_and(|(one, other)| are_near(&mission.map, one, other))
            }
            _ => false,
        };
        let others = self.stands.iter().filter(|&(&other, _)| other != man && men[other].group == group);
        Some(others.filter(|(_, stand)| is_mate(stand)).map(|(&other, _)| other).collect())
    }
}

/// The site where the group lives.
fn home<'a>(mission: &'a Mission, group: &Name) -> Option<&'a Site> {
    match mission.cast.groups[group].life.as_ref()? {
        Routine::Site(site) => Some(&mission.map.sites[site]),
        Routine::Patrol(_) => None,
    }
}

fn post<'a>(site: &'a Site, name: &Name) -> Option<&'a Post> {
    site.posts.iter().find(|post| post.name == *name)
}

/// Whether the holders of these two posts are a pair without a second man at either.
fn are_near(map: &Map, one: &Post, other: &Post) -> bool {
    match (&one.place, &other.place) {
        (PostPlace::Point(one), PostPlace::Point(other)) => {
            let [one, other] = [one, other].map(|point| map.points[point].position);
            one.distance(other) <= Patrol::PAIR_APART.0
        }
        _ => false,
    }
}

/// The place of each of these men.
///
/// 1. Whoever holds the post that he prefers, and of which the site says nothing for this case, stays there.
/// 2. The posts that are manned on guard are given to the others, the most important ones if they are too few: to him who
///    has one already, then to him who prefers it, then to him who was beside it.
/// 3. If the guards stand in pairs, a post gets a second man, but not one with a look-out or one that is near another.
/// 4. Whoever is left over keeps his old post if the site says nothing of it, and else is one more at a manned one.
fn share(site: &Site, wary: &WhenWary, are_near: &dyn Fn(&Post, &Post) -> bool, men: &[Man]) -> Vec<Stand> {
    let is_manned = |post: &Name| wary.keep.contains(post) || wary.man.contains(post);
    let is_unnamed = |stand: &Stand| matches!(stand, Stand::At(post) if !is_manned(post) && !wary.leave.contains(post));
    let stays = |man: &Man| is_unnamed(&man.now) && man.prefers == Some(man.now.post());
    let mut stands: Vec<Option<Stand>> = men.iter().map(|man| stays(man).then(|| man.now.clone())).collect();

    let posts = site.posts.iter().filter(|post| is_manned(&post.name) && post.place != PostPlace::Inside);
    let mut manned: Vec<&Post> = posts.collect();
    manned.sort_by_key(|post| std::cmp::Reverse(post.priority));
    manned.truncate(stands.iter().filter(|stand| stand.is_none()).count());
    let names = |posts: &[&Post]| posts.iter().map(|post| post.name.clone()).collect::<Vec<Name>>();

    let has = |man: &Man, post: &Name| man.now == Stand::At(post.clone());
    let prefers = |man: &Man, post: &Name| man.prefers == Some(post);
    let is_beside = |man: &Man, post: &Name| man.now == Stand::Beside(post.clone());
    let any = |_: &Man, _: &Name| true;
    give(men, &mut stands, names(&manned), &[&has, &prefers, &is_beside, &any], Stand::At);

    let is_by_himself = |post: &&&Post| {
        let mut others = manned.iter().filter(|other| other.name != post.name);
        post.kind != PostKind::Lookout && !others.any(|other| are_near(post, other))
    };
    let alone: Vec<&Post> = manned.iter().filter(is_by_himself).copied().collect();
    if wary.pairs {
        give(men, &mut stands, names(&alone), &[&is_beside, &any], Stand::Beside);
    }
    for (man, his) in men.iter().zip(&mut stands).filter(|(_, his)| his.is_none()) {
        *his = is_unnamed(&man.now).then(|| man.now.clone());
    }
    let any_post = if alone.is_empty() { &manned } else { &alone };
    while !any_post.is_empty() && stands.contains(&None) {
        give(men, &mut stands, names(any_post), &[&is_beside, &any], Stand::Beside);
    }
    stands.into_iter().zip(men).map(|(stand, man)| stand.unwrap_or_else(|| man.now.clone())).collect()
}

/// Whether a man comes before others for a post.
type Claim<'a> = &'a dyn Fn(&Man, &Name) -> bool;

/// Gives each man without a place one of the `free` posts: first to those who have the first of `claims` to one, then to
/// those who have the next.
fn give(men: &[Man], stands: &mut [Option<Stand>], mut free: Vec<Name>, claims: &[Claim], stand: fn(Name) -> Stand) {
    for claims in claims {
        for (man, his) in men.iter().zip(&mut *stands).filter(|(_, his)| his.is_none()) {
            let post = free.iter().position(|post| claims(man, post));
            *his = post.map(|post| stand(free.remove(post)));
        }
    }
}

#[cfg(test)]
mod tests {
    use mission::kept_mission;

    use super::super::cast::tests::with_a_herd;
    use super::super::posts::tests::mill;
    use super::*;

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    /// A mill whose loft is left on guard and whose roof, a look-out's, is manned only then. Of the yard it says nothing.
    fn on_guard(pairs: bool) -> Site {
        let posts = [("door", 40), ("roof", 35), ("weir", 20), ("yard", 10), ("loft", 5)];
        let mut mill = mill(&posts, &["roof"]);
        mill.posts[1].kind = PostKind::Lookout;
        let wary = mill.when_wary.as_mut().expect("what changes on guard");
        (wary.keep, wary.leave, wary.pairs) = (vec![name("door"), name("weir")], vec![name("loft")], pairs);
        mill
    }

    /// Where men go who have these places and prefer these posts: `door`, `+door` for one who is with its holder. `near`: two posts
    /// near each other.
    fn go(site: &Site, near: [&str; 2], men: &[(&str, Option<&str>)]) -> Vec<String> {
        let prefers: Vec<Option<Name>> = men.iter().map(|(_, prefers)| prefers.map(name)).collect();
        let now = |now: &str| match now.strip_prefix('+') {
            Some(post) => Stand::Beside(name(post)),
            None => Stand::At(name(now)),
        };
        let men = men.iter().zip(&prefers).map(|((at, _), prefers)| Man { prefers: prefers.as_ref(), now: now(at) });
        let men: Vec<Man> = men.collect();
        let are_near = |one: &Post, other: &Post| [one, other].iter().all(|post| near.contains(&post.name.as_str()));
        let stands = share(site, site.when_wary.as_ref().expect("what changes on guard"), &are_near, &men);
        let told = |stand: Stand| match stand {
            Stand::At(post) => post.to_string(),
            Stand::Beside(post) => format!("+{post}"),
        };
        stands.into_iter().map(told).collect()
    }

    const FAR: [&str; 2] = ["", ""];

    fn of_any<const N: usize>(now: [&'static str; N]) -> [(&'static str, Option<&'static str>); N] {
        now.map(|now| (now, None))
    }

    #[test]
    fn who_has_a_post_that_stays_keeps_it_and_the_others_man_the_rest() {
        let site = on_guard(false);
        assert_eq!(go(&site, FAR, &of_any(["loft", "weir", "yard", "door"])), ["roof", "weir", "yard", "door"]);
        assert_eq!(go(&site, FAR, &[("loft", None), ("yard", Some("roof"))]), ["door", "roof"]);
    }

    #[test]
    fn with_too_few_men_the_most_important_posts_are_manned() {
        assert_eq!(go(&on_guard(true), FAR, &of_any(["weir", "loft"])), ["door", "roof"]);
    }

    /// Two go to each post but the look-out's; whoever is left over then stays in the yard, or is a third man.
    #[test]
    fn guards_stand_in_pairs_and_a_look_out_alone() {
        let men = of_any(["loft", "weir", "loft", "door", "loft", "yard", "loft"]);
        assert_eq!(go(&on_guard(true), FAR, &men), ["roof", "weir", "+door", "door", "+weir", "yard", "+door"]);
    }

    #[test]
    fn two_posts_near_each_other_are_a_pair_already() {
        let men = of_any(["door", "weir", "roof", "loft"]);
        assert_eq!(go(&on_guard(true), ["door", "roof"], &men), ["door", "weir", "roof", "+weir"]);
    }

    /// The miller prefers the yard. He would not stay in the loft, which is to be left, however much he liked it.
    #[test]
    fn a_man_stays_at_his_own_post_unless_it_is_to_be_left() {
        let site = on_guard(true);
        assert_eq!(go(&site, FAR, &[("yard", Some("yard")), ("loft", None)]), ["yard", "door"]);
        assert_eq!(go(&site, FAR, &[("loft", Some("loft")), ("door", None)]), ["roof", "door"]);
    }

    /// The man at the weir is gone: he who was beside him takes his post, and nobody else moves.
    #[test]
    fn the_second_man_takes_the_post_of_the_first() {
        let men = of_any(["door", "roof", "+door", "+weir"]);
        assert_eq!(go(&on_guard(true), FAR, &men), ["door", "roof", "+door", "weir"]);
    }

    /// The herd lives at the lodge: one at the door, one at the fire, which is left. A round is walked there only on guard. The third man
    /// has his bed inside, and no body.
    #[test]
    fn a_group_takes_its_places_once_and_again_when_others_share_them() {
        let mission = with_a_herd(3);
        let herd = name("herd");
        let first = mission.cast.men().iter().position(|man| *man.group == herd).expect("a herdsman");
        let men: Vec<usize> = (first..first + 3).collect();
        let mut guards = Guards::default();
        let at = |guards: &Guards, man: usize| match guards.of(&mission, man)? {
            OnGuard::At(post) => Some(post.name.to_string()),
            OnGuard::Beside { .. } => None,
        };
        assert_eq!(guards.take_places(&mission, &herd, men.clone()), Some(vec![men[1]]));
        assert_eq!([0, 1, 2].map(|man| at(&guards, men[man])), [Some("door".to_owned()), Some("round".to_owned()), None]);
        assert_eq!(guards.take_places(&mission, &herd, men.clone()), None);
        assert_eq!(guards.take_places(&mission, &herd, vec![men[1]]), Some(vec![men[1]]), "the door is more important");
        assert!(guards.of(&mission, men[0]).is_none());
    }

    /// The villagers walk along the brook, and on guard round the loop. The baker, who waits for the story, walks with nobody.
    #[test]
    fn a_patrol_changes_its_way_once() {
        let mission = kept_mission();
        let villagers = name("villagers");
        let first = mission.cast.men().iter().position(|man| *man.group == villagers).expect("a villager");
        let mut guards = Guards::default();
        assert_eq!(guards.footing(&mission, first), Footing::Calm);
        let walkers = vec![first + 1, first + 2];
        assert_eq!(guards.take_places(&mission, &villagers, (first..first + 3).collect()), Some(walkers));
        assert_eq!(guards.footing(&mission, first), Footing::OnGuard);
        assert_eq!(guards.take_places(&mission, &villagers, vec![first, first + 2]), Some(vec![]), "the other one is gone");
    }

    #[test]
    fn a_group_walks_another_way_only_on_guard_and_if_its_own_names_one() {
        let map = kept_mission().map;
        let [calm, on_guard] = [Footing::Calm, Footing::OnGuard];
        for (footing, route, walks) in [(calm, "brook", "brook"), (on_guard, "brook", "loop"), (on_guard, "loop", "loop")] {
            assert_eq!(footing.walks(&map, &name(route)), &map.routes[&name(walks)], "{footing:?}, {route}");
        }
    }

    /// The bridge and the log are 1.4 m from each other.
    #[test]
    fn who_is_at_one_post_or_near_by_is_with_him() {
        let mission = with_a_herd(4);
        let first = mission.cast.men().iter().position(|man| man.group.as_str() == "herd").expect("a herdsman");
        let stands = [Stand::At(name("door")), Stand::Beside(name("door")), Stand::At(name("round")), Stand::At(name("fire"))];
        let guards = Guards { stands: (first..).zip(stands).collect(), men_of: BTreeMap::new() };
        let mates: [Vec<usize>; 4] = [0, 1, 2, 3].map(|man| {
            let mates = guards.mates(&mission, first + man).expect("a place");
            mates.into_iter().map(|mate| mate - first).collect()
        });
        assert_eq!(mates, [vec![1, 3], vec![0], vec![], vec![0]]);
        assert!(matches!(guards.of(&mission, first + 1), Some(OnGuard::Beside { first: holder, .. }) if holder == first));
    }
}
