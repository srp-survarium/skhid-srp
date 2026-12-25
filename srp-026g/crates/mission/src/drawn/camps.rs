//! Which posts of a camp are manned in a match, and which way each patrol walks.
//!
//! A camp may name more posts than it has men. A post that is not drawn is no part of the match's mission, so nobody can take it:
//! not at the start, and not when another falls free. Only an alarm changes that: a post that is kept then is manned, whatever was
//! drawn, as if it were one for after an alarm. Those are not drawn; they are always there.

use std::collections::{BTreeMap, BTreeSet};

use super::one_of;
use crate::cast::{Cast, People, Routine};
use crate::map::{Post, PostPlace, Site};
use crate::{Mission, Name};

/// Leaves each site as many posts as it has men when the match begins: those that are always manned, and of the others as many as
/// are missing, each as often as its weight says. Those of them that are `named` are manned before any that is drawn.
pub(super) fn draw_posts(mission: &mut Mission, named: &[Name], below: &mut dyn FnMut(i64) -> i64) {
    let men = men_at(&mission.cast);
    for (name, site) in &mut mission.map.sites {
        let men = men.get(name).copied().unwrap_or(0);
        let nobodys = not_drawn(site, men, named, below);
        leave_out(site, &nobodys);
    }
    let sites = &mission.map.sites;
    for group in mission.cast.groups.values_mut() {
        let Some(Routine::Site(home)) = &group.life else {
            continue;
        };
        let is_manned = |post: &Name| sites[home].posts.iter().any(|own| own.name == *post);
        for people in &mut group.people {
            if let People::Character(character) = people {
                character.prefers = character.prefers.take().filter(is_manned);
            }
        }
    }
}

/// Leaves each patrol, and each post that is a walk, one way: a `named` one where it has one, else a drawn one. No two
/// have the same while another is left.
pub(super) fn draw_routes(mission: &mut Mission, named: &[Name], below: &mut dyn FnMut(i64) -> i64) {
    let groups = mission.cast.groups.values_mut();
    let of_patrols = groups.filter_map(|group| match &mut group.life {
        Some(Routine::Patrol(patrol)) => Some(&mut patrol.routes),
        Some(Routine::Site(_)) | None => None,
    });
    let posts = mission.map.sites.values_mut().flat_map(|site| &mut site.posts);
    let of_posts = posts.filter_map(|post| match &mut post.place {
        PostPlace::Route(routes) => Some(routes),
        PostPlace::Point(_) | PostPlace::Inside => None,
    });
    let mut walks: Vec<&mut Vec<Name>> = of_patrols.chain(of_posts).collect();
    // Whoever has no choice comes first, so that the others know of his way.
    walks.sort_by_key(|routes| routes.len());
    let ways: Vec<Vec<Name>> = walks.iter().map(|routes| routes.to_vec()).collect();
    // A named route is kept for the walk that has it, so no other draws it.
    let mut taken: BTreeSet<Name> = named.iter().cloned().collect();
    for (nth, routes) in walks.into_iter().enumerate() {
        let is_free = |route: &&Name| !taken.contains(*route);
        let leaves_the_others_one = |route: &&Name| {
            let taken = taken.iter().chain([*route]).cloned().collect();
            can_all_differ(&ways[nth + 1..], &taken)
        };
        let choices: [Vec<&Name>; 3] = [
            routes.iter().filter(is_free).filter(leaves_the_others_one).collect(),
            routes.iter().filter(is_free).collect(),
            routes.iter().collect(),
        ];
        let free = choices.into_iter().find(|routes| !routes.is_empty()).expect("a walk has a route");
        let drawn = one_of(free.iter().map(|_| 1), below).expect("a walk has a route");
        let drawn = routes.iter().find(|route| named.contains(route)).unwrap_or(free[drawn]).clone();
        taken.insert(drawn.clone());
        *routes = vec![drawn];
    }
}

/// Whether each of these walks can have a route of its own that is not `taken`.
fn can_all_differ(walks: &[Vec<Name>], taken: &BTreeSet<Name>) -> bool {
    let Some((first, others)) = walks.split_first() else {
        return true;
    };
    let mut free = first.iter().filter(|route| !taken.contains(*route));
    free.any(|route| can_all_differ(others, &taken.iter().chain([route]).cloned().collect()))
}

/// How many men each site has when the match begins, over all groups that live there.
fn men_at(cast: &Cast) -> BTreeMap<Name, usize> {
    let mut men = BTreeMap::new();
    for man in cast.men().iter().filter(|man| man.is_there_at_the_start()) {
        if let Some(Routine::Site(site)) = &cast.groups[man.group].life {
            *men.entry(site.clone()).or_default() += 1;
        }
    }
    men
}

/// The posts of a site that nobody mans in a match with so many men there.
fn not_drawn(site: &Site, men: usize, named: &[Name], below: &mut dyn FnMut(i64) -> i64) -> BTreeSet<Name> {
    let calm = site.manned_while_calm();
    let (always, mut left): (Vec<&Post>, Vec<&Post>) = calm.partition(|post| post.always);
    let count = men.saturating_sub(always.len()).min(left.len());
    // Drawn whether or not posts are named, so that naming those of one site leaves the draws of the others as they were.
    let mut chance = left.clone();
    let picked: Vec<&Name> = (0..count)
        .map(|_| {
            let post = one_of(chance.iter().map(|post| post.weight), below).expect("a post has a weight");
            &chance.remove(post).name
        })
        .collect();
    let wanted: Vec<&Name> = left.iter().map(|post| &post.name).filter(|post| named.contains(post)).collect();
    let others = picked.into_iter().filter(|post| !named.contains(post));
    let manned: BTreeSet<&Name> = wanted.iter().copied().chain(others).take(count.max(wanted.len())).collect();
    left.retain(|post| !manned.contains(&post.name));
    left.into_iter().map(|post| post.name.clone()).collect()
}

fn leave_out(site: &mut Site, nobodys: &BTreeSet<Name>) {
    let is_left = |post: &Name| !nobodys.contains(post);
    if let Some(wary) = &mut site.when_wary {
        let (kept, only_on_guard) = wary.keep.drain(..).partition(is_left);
        wary.keep = kept;
        wary.man.extend::<Vec<Name>>(only_on_guard);
        wary.leave.retain(is_left);
    }
    let is_for_guards = |post: &Name| site.when_wary.as_ref().is_some_and(|wary| wary.man.contains(post));
    site.posts.retain(|post| is_left(&post.name) || is_for_guards(&post.name));
    site.reliefs.retain(|relief| is_left(&relief.post));
    site.gatherings.retain(|_, gathering| {
        gathering.posts.retain(is_left);
        // Nobody keeps company alone.
        gathering.posts.len() > 1
    });
}
