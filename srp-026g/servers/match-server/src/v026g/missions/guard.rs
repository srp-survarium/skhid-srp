//! What changes for the men of a group once it stays on guard for the rest of the run, after a fight, a found body or a missed
//! man: a site has other posts ([`WhenWary`]), and a patrol walks another route ([`Route::when_wary`]).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use mission::cast::{Patrol, Routine};
use mission::map::{Map, Post, PostPlace, Route, Site, WhenWary};
use mission::words::PostKind;
use mission::{Mission, Name, drawn_route};

use super::cast::{on_patrol, post_of, posts_at_start};
use super::posts::{Posts, Stand};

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
#[derive(Clone, Debug)]
pub enum OnGuard<'a> {
    /// The post as it is held on guard ([`held_on_guard`]).
    At(Cow<'a, Post>),
    /// He is with the man who holds this post, `first` in the mission's list ([`mission::cast::Cast::men`]).
    Beside { post: Cow<'a, Post>, first: usize },
}

/// The groups that stay on guard. Which place each of their men has says the table of their site.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Guards {
    /// The men of each when its places were given out, by their numbers in the mission's list.
    men_of: BTreeMap<Name, Vec<usize>>,
}

/// A man whose place is to be found.
struct Man<'a> {
    prefers: Option<&'a Name>,
    /// Where he belongs until now. None: his post is given to nobody any more, or he slept inside.
    now: Option<Stand>,
}

impl Guards {
    /// This group stays on guard, and these are its men; one who sleeps inside is not among them until he has come out. Gives those who
    /// have another place or walk another way from now on, whoever holds a post before those who are with him. None: nothing has changed
    /// since it was asked last.
    pub fn take_places(&mut self, mission: &Mission, posts: &mut Posts, group: &Name, men: Vec<usize>) -> Option<Vec<usize>> {
        if self.men_of.get(group) == Some(&men) {
            return None;
        }
        let mut moved = share_posts(mission, posts, group, &men).unwrap_or_default();
        if self.men_of.insert(group.clone(), men.clone()).is_none() {
            let has_gone_in = |man: &usize| matches!(self.place(mission, posts, *man), Some((Cow::Owned(_), _)));
            let mut others = who_walk_another_way(mission, posts, &men);
            others.extend(men.iter().copied().filter(has_gone_in));
            others.retain(|man| !moved.contains(man));
            moved.extend(others);
        }
        moved.sort_by_key(|&man| matches!(post_of(mission, posts, man), Some((_, Stand::Beside(_)))));
        Some(moved)
    }

    /// How the group of this man lives.
    pub fn footing(&self, mission: &Mission, man: usize) -> Footing {
        if self.men_of.contains_key(mission.cast.men()[man].group) { Footing::OnGuard } else { Footing::Calm }
    }

    /// None: his group does not stay on guard, or its site has the same posts then, or no place for him.
    pub fn of<'a>(&self, mission: &'a Mission, posts: &Posts, man: usize) -> Option<OnGuard<'a>> {
        let (post, stand) = self.place(mission, posts, man)?;
        match stand {
            Stand::At(_) => Some(OnGuard::At(post)),
            Stand::Beside(name) => {
                let (site, _) = home(mission, mission.cast.men()[man].group)?;
                Some(OnGuard::Beside { post, first: posts.get(site)?.holder(&name)? })
            }
        }
    }

    /// The men of his group with whom he stands or walks: those of his post, and the holder of another so near that the two are a pair.
    /// None: as for [`Self::of`].
    pub fn mates(&self, mission: &Mission, posts: &Posts, man: usize) -> Option<Vec<usize>> {
        let his = self.place(mission, posts, man)?;
        let is_mate = |other: (Cow<Post>, Stand)| match (&his, &other) {
            ((one, _), (other, _)) if one.name == other.name => true,
            ((one, Stand::At(_)), (other, Stand::At(_))) => are_near(&mission.map, one, other),
            _ => false,
        };
        let men = mission.cast.men();
        let others = (0..men.len()).filter(|&other| other != man && men[other].group == men[man].group);
        Some(others.filter(|&other| self.place(mission, posts, other).is_some_and(is_mate)).collect())
    }

    /// His place on guard. None also for whoever has a post inside: no place outside has been given to him yet.
    fn place<'a>(&self, mission: &'a Mission, posts: &Posts, man: usize) -> Option<(Cow<'a, Post>, Stand)> {
        let group = mission.cast.men()[man].group;
        let (_, site) = home(mission, group)?;
        if !self.men_of.contains_key(group) || site.when_wary.is_none() {
            return None;
        }
        let (post, stand) = post_of(mission, posts, man).filter(|(post, _)| post.place != PostPlace::Inside)?;
        Some((held_on_guard(&mission.map, site, post), stand))
    }
}

/// The post as it is held on guard. Where the site says `boss-inside`, the holder of the boss's post stands in the house
/// then: at the entry of the site nearest to that post, and watches the way to where he stood.
fn held_on_guard<'a>(map: &Map, site: &Site, post: &'a Post) -> Cow<'a, Post> {
    let goes_in = site.when_wary.as_ref().is_some_and(|wary| wary.boss_inside) && post.name.as_str() == WhenWary::BOSS;
    let PostPlace::Point(stood) = &post.place else {
        return Cow::Borrowed(post);
    };
    let apart = |entry: &Name| map.points[entry].position.distance(map.points[stood].position);
    match site.entries.iter().min_by(|one, other| apart(one).total_cmp(&apart(other))) {
        Some(house) if goes_in => {
            let (place, look) = (PostPlace::Point(house.clone()), vec![stood.clone()]);
            Cow::Owned(Post { place, look, face: None, ..post.clone() })
        }
        _ => Cow::Borrowed(post),
    }
}

/// Whose place is another one now that these men share the posts of their site, also of another group there. Whoever else of the group had
/// one has it no more. None: the site has the same posts as ever, or they live at none.
fn share_posts(mission: &Mission, posts: &mut Posts, group: &Name, men: &[usize]) -> Option<Vec<usize>> {
    let (name, site) = home(mission, group)?;
    let wary = site.when_wary.as_ref()?;
    let (all, at_the_start) = (mission.cast.men(), posts_at_start(mission));
    let place = |posts: &Posts, man: usize| {
        let (post, stand) = post_of(mission, posts, man)?;
        (post.place != PostPlace::Inside).then_some(stand)
    };
    let slept = |man: usize| post_of(mission, posts, man).is_some_and(|(post, _)| post.place == PostPlace::Inside);
    // Whoever had no post at the start stands nowhere. Who comes back from where the story sent him belongs where he was at the start,
    // if that is not to be left.
    let with_a_body = men.iter().filter_map(|&man| {
        let prefers = all[man].character.and_then(|own| own.prefers.as_ref());
        if slept(man) {
            return Some((man, Man { prefers, now: None }));
        }
        let started = || place(&at_the_start, man).map(|stand| Some(stand).filter(|stand| !wary.leave.contains(stand.post())));
        Some((man, Man { prefers, now: place(posts, man).map(Some).or_else(started)? }))
    });
    let (numbers, sharing): (Vec<usize>, Vec<Man>) = with_a_body.unzip();
    let stands = share(site, wary, &|one, other| are_near(&mission.map, one, other), &sharing);

    let is_gone = |man: &usize| all[*man].group == group && !men.contains(man) && place(posts, *man).is_some();
    let gone: Vec<usize> = (0..all.len()).filter(is_gone).collect();
    let table = posts.get_mut(name)?;
    let mut moved: BTreeSet<usize> = gone.iter().flat_map(|&man| table.leave(man)).collect();
    wary.man.iter().for_each(|post| table.open(post));
    wary.leave.iter().for_each(|post| table.close(post));
    let places: Vec<(usize, Stand)> = numbers.into_iter().zip(stands).filter_map(|(man, stand)| Some((man, stand?))).collect();
    moved.extend(table.take(&places));
    Some(moved.into_iter().filter(|man| !gone.contains(man)).collect())
}

/// Those of these men who walk a route that is another one on guard: with their patrol, or as their post's round.
fn who_walk_another_way(mission: &Mission, posts: &Posts, men: &[usize]) -> Vec<usize> {
    let patrols = on_patrol(mission, |man| men.contains(&man));
    let route = |man: usize| {
        let round = post_of(mission, posts, man).and_then(|(post, _)| match &post.place {
            PostPlace::Route(routes) => Some(drawn_route(routes)),
            PostPlace::Point(_) | PostPlace::Inside => None,
        });
        patrols[man].map(|walker| drawn_route(&walker.patrol.routes)).or(round)
    };
    let has_another = |route: &Name| mission.map.routes[route].when_wary.is_some();
    men.iter().copied().filter(|&man| route(man).is_some_and(has_another)).collect()
}

/// The site where the group lives, by its name.
fn home<'a>(mission: &'a Mission, group: &Name) -> Option<(&'a Name, &'a Site)> {
    match mission.cast.groups[group].life.as_ref()? {
        Routine::Site(site) => mission.map.sites.get_key_value(site),
        Routine::Patrol(_) => None,
    }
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
/// 4. Whoever is left over keeps his old post if the site says nothing of it, and else is one more at a manned one. If none is manned he
///    stays where he is, and one who has no post any more goes to the first who has. None: nobody has.
fn share(site: &Site, wary: &WhenWary, are_near: &dyn Fn(&Post, &Post) -> bool, men: &[Man]) -> Vec<Option<Stand>> {
    let is_manned = |post: &Name| wary.keep.contains(post) || wary.man.contains(post);
    let is_unnamed = |stand: &&Stand| matches!(stand, Stand::At(post) if !is_manned(post) && !wary.leave.contains(post));
    let of_no_word = |man: &Man| man.now.as_ref().filter(is_unnamed).cloned();
    let stays = |man: &Man| of_no_word(man).filter(|stand| man.prefers == Some(stand.post()));
    let mut stands: Vec<Option<Stand>> = men.iter().map(stays).collect();

    let posts = site.posts.iter().filter(|post| is_manned(&post.name) && post.place != PostPlace::Inside);
    let mut manned: Vec<&Post> = posts.collect();
    manned.sort_by_key(|post| std::cmp::Reverse(post.priority));
    manned.truncate(stands.iter().filter(|stand| stand.is_none()).count());
    let names = |posts: &[&Post]| posts.iter().map(|post| post.name.clone()).collect::<Vec<Name>>();

    let has = |man: &Man, post: &Name| man.now == Some(Stand::At(post.clone()));
    let prefers = |man: &Man, post: &Name| man.prefers == Some(post);
    let is_beside = |man: &Man, post: &Name| man.now == Some(Stand::Beside(post.clone()));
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
        *his = of_no_word(man);
    }
    let any_post = if alone.is_empty() { &manned } else { &alone };
    while !any_post.is_empty() && stands.contains(&None) {
        give(men, &mut stands, names(any_post), &[&is_beside, &any], Stand::Beside);
    }
    let stands: Vec<Option<Stand>> = stands.into_iter().zip(men).map(|(stand, man)| stand.or_else(|| man.now.clone())).collect();
    let company = stands.iter().flatten().next().map(|stand| Stand::Beside(stand.post().clone()));
    stands.into_iter().map(|stand| stand.or_else(|| company.clone())).collect()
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

    /// Where men go who have these places and prefer these posts: `door`, `+door` for one who is with its holder, `-` for none. `near`: two
    /// posts near each other.
    fn go(site: &Site, near: [&str; 2], men: &[(&str, Option<&str>)]) -> Vec<String> {
        let prefers: Vec<Option<Name>> = men.iter().map(|(_, prefers)| prefers.map(name)).collect();
        let now = |now: &str| match now.strip_prefix('+') {
            _ if now == "-" => None,
            Some(post) => Some(Stand::Beside(name(post))),
            None => Some(Stand::At(name(now))),
        };
        let men = men.iter().zip(&prefers).map(|((at, _), prefers)| Man { prefers: prefers.as_ref(), now: now(at) });
        let men: Vec<Man> = men.collect();
        let are_near = |one: &Post, other: &Post| [one, other].iter().all(|post| near.contains(&post.name.as_str()));
        let stands = share(site, site.when_wary.as_ref().expect("what changes on guard"), &are_near, &men);
        let told = |stand: Option<Stand>| match stand {
            Some(Stand::At(post)) => post.to_string(),
            Some(Stand::Beside(post)) => format!("+{post}"),
            None => "-".to_owned(),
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

    /// The site has only a post to leave. The man at the yard stays there, and who has none any more comes to him.
    #[test]
    fn at_a_site_without_a_post_on_guard_nobody_is_left_without_a_place() {
        let mut site = on_guard(true);
        let wary = site.when_wary.as_mut().expect("what changes on guard");
        (wary.keep, wary.man) = (Vec::new(), Vec::new());
        assert_eq!(go(&site, FAR, &of_any(["-", "yard", "loft"])), ["+yard", "yard", "loft"]);
        assert_eq!(go(&site, FAR, &of_any(["-"])), ["-"]);
    }

    /// On guard both are at the door. Its holder is gone, and who stood beside him holds it.
    #[test]
    fn who_stood_beside_a_man_is_told_of_his_post_when_that_one_is_gone() {
        let mut mission = with_a_herd(2);
        let wary = mission.map.sites.get_mut(&name("lodge")).expect("a lodge").when_wary.as_mut().expect("what changes on guard");
        (wary.keep, wary.man, wary.pairs) = (vec![name("door")], Vec::new(), true);
        let first = mission.cast.men().iter().position(|man| man.group.as_str() == "herd").expect("a herdsman");
        let (mut guards, mut posts) = (Guards::default(), posts_at_start(&mission));
        let herd = name("herd");
        assert_eq!(guards.take_places(&mission, &mut posts, &herd, vec![first, first + 1]), Some(vec![first + 1]));
        assert!(matches!(guards.of(&mission, &posts, first + 1), Some(OnGuard::Beside { .. })));
        assert_eq!(guards.take_places(&mission, &mut posts, &herd, vec![first + 1]), Some(vec![first + 1]));
        assert!(matches!(guards.of(&mission, &posts, first + 1), Some(OnGuard::At(post)) if post.name == name("door")));
    }

    /// The lodge's boss stands on the log, which is 1.4 m from the entry at the bridge. After an alarm he goes in there and
    /// watches the log; who keeps the door stays at it.
    #[test]
    fn after_an_alarm_the_boss_stands_in_the_house() {
        let mut mission = with_a_herd(2);
        let lodge = mission.map.sites.get_mut(&name("lodge")).expect("a lodge");
        let (place, priority) = (PostPlace::Point(name("log")), 50);
        let boss = Post { name: name(WhenWary::BOSS), priority, place, look: Vec::new(), face: None, ..lodge.posts[0].clone() };
        lodge.posts.push(boss);
        lodge.entries = vec![name("room"), name("bridge")];
        let wary = lodge.when_wary.as_mut().expect("what changes on guard");
        (wary.keep, wary.man, wary.pairs, wary.boss_inside) = (vec![name("door")], Vec::new(), false, true);
        let first = mission.cast.men().iter().position(|man| man.group.as_str() == "herd").expect("a herdsman");
        let (mut guards, mut posts) = (Guards::default(), posts_at_start(&mission));
        let moved = guards.take_places(&mission, &mut posts, &name("herd"), vec![first, first + 1]).expect("places");
        assert!(moved.contains(&first), "the boss goes: {moved:?}");
        let Some(OnGuard::At(post)) = guards.of(&mission, &posts, first) else { panic!("the boss has a place") };
        assert_eq!((&post.place, &post.look[..]), (&PostPlace::Point(name("bridge")), &[name("log")][..]));
        assert!(matches!(guards.of(&mission, &posts, first + 1), Some(OnGuard::At(post)) if post.name == name("door")));
    }

    /// The herd lives at the lodge: one at the door, one at the fire, which is left. A round is walked there only on guard. The third man
    /// has his bed inside, and has not come out.
    #[test]
    fn a_group_takes_its_places_once_and_again_when_others_share_them() {
        let mission = with_a_herd(3);
        let herd = name("herd");
        let first = mission.cast.men().iter().position(|man| *man.group == herd).expect("a herdsman");
        let men: Vec<usize> = (first..first + 2).collect();
        let (mut guards, mut posts) = (Guards::default(), posts_at_start(&mission));
        let at = |guards: &Guards, posts: &Posts, man: usize| match guards.of(&mission, posts, man)? {
            OnGuard::At(post) => Some(post.name.to_string()),
            OnGuard::Beside { .. } => None,
        };
        assert_eq!([0, 1, 2].map(|man| at(&guards, &posts, first + man)), [None, None, None], "nobody is on guard yet");
        assert_eq!(guards.take_places(&mission, &mut posts, &herd, men.clone()), Some(vec![men[1]]));
        assert_eq!([0, 1, 2].map(|man| at(&guards, &posts, first + man)), [Some("door".to_owned()), Some("round".to_owned()), None]);
        assert_eq!(guards.take_places(&mission, &mut posts, &herd, men.clone()), None);
        assert_eq!(guards.take_places(&mission, &mut posts, &herd, vec![men[1]]), Some(vec![men[1]]), "the door is more important");
        assert!(guards.of(&mission, &posts, men[0]).is_none());
        assert_eq!(guards.take_places(&mission, &mut posts, &herd, men.clone()), Some(vec![men[0], men[1]]), "he comes back to his door");
        assert_eq!([0, 1, 2].map(|man| at(&guards, &posts, first + man)), [Some("door".to_owned()), Some("round".to_owned()), None]);
    }

    /// The third man of the herd has his bed inside. He comes out when the others have their places, and is the second man at the door,
    /// the one post that a pair stands at; were he the only one, he would have it himself.
    #[test]
    fn who_slept_inside_gets_a_post_outside_once_he_has_come_out() {
        let mission = with_a_herd(3);
        let herd = name("herd");
        let first = mission.cast.men().iter().position(|man| *man.group == herd).expect("a herdsman");
        let sleeper = first + 2;
        let (mut guards, mut posts) = (Guards::default(), posts_at_start(&mission));
        guards.take_places(&mission, &mut posts, &herd, vec![first, first + 1]);
        assert!(guards.of(&mission, &posts, sleeper).is_none());
        let moved = guards.take_places(&mission, &mut posts, &herd, vec![first, first + 1, sleeper]);
        assert_eq!(moved, Some(vec![sleeper]), "nobody else moves");
        assert!(matches!(guards.of(&mission, &posts, sleeper), Some(OnGuard::Beside { post, .. }) if post.name == name("door")));

        let (mut guards, mut posts) = (Guards::default(), posts_at_start(&mission));
        guards.take_places(&mission, &mut posts, &herd, vec![sleeper]);
        assert!(matches!(guards.of(&mission, &posts, sleeper), Some(OnGuard::At(post)) if post.name == name("door")));
    }

    /// The villagers walk along the brook, and on guard round the loop. The baker, who waits for the story, walks with nobody.
    #[test]
    fn a_patrol_changes_its_way_once() {
        let mission = kept_mission();
        let villagers = name("villagers");
        let first = mission.cast.men().iter().position(|man| *man.group == villagers).expect("a villager");
        let (mut guards, mut posts) = (Guards::default(), posts_at_start(&mission));
        assert_eq!(guards.footing(&mission, first), Footing::Calm);
        let walkers = vec![first + 1, first + 2];
        assert_eq!(guards.take_places(&mission, &mut posts, &villagers, (first..first + 3).collect()), Some(walkers));
        assert_eq!(guards.footing(&mission, first), Footing::OnGuard);
        assert_eq!(guards.take_places(&mission, &mut posts, &villagers, vec![first, first + 2]), Some(vec![]), "the other one is gone");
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
        let mut posts = posts_at_start(&mission);
        let lodge = posts.get_mut(&name("lodge")).expect("the posts of the lodge");
        lodge.open(&name("round"));
        assert_eq!(lodge.take(&(first..).zip(stands).collect::<Vec<_>>()).len(), 3, "the first has the door already");
        let guards = Guards { men_of: [(name("herd"), (first..first + 4).collect())].into() };
        let mates: [Vec<usize>; 4] = [0, 1, 2, 3].map(|man| {
            let mates = guards.mates(&mission, &posts, first + man).expect("a place");
            mates.into_iter().map(|mate| mate - first).collect()
        });
        assert_eq!(mates, [vec![1, 3], vec![0], vec![], vec![0]]);
        assert!(matches!(guards.of(&mission, &posts, first + 1), Some(OnGuard::Beside { first: holder, .. }) if holder == first));
    }
}
