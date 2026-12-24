//! Where each of a mission's people is when it begins.

use mission::cast::{Man, Patrol, Routine, Start};
use mission::map::{Leg, Map, PostPlace, Site};
use mission::{Mission, Name};

use super::posts;

/// The point at which each of the mission's people stands when it begins, in the order of its match's bodies
/// ([`mission::cast::Cast::men`]). None: he has no body yet. The story brings him, he is inside, or he walks in a patrol
/// behind others, who have to go on first.
pub fn first_points(mission: &Mission) -> Vec<Option<&Name>> {
    let men = mission.cast.men();
    let groups = men.chunk_by(|man, next| man.group == next.group);
    groups.flat_map(|men| of_group(mission, men)).collect()
}

/// For these men, who are a whole group.
fn of_group<'a>(mission: &'a Mission, men: &[Man<'a>]) -> Vec<Option<&'a Name>> {
    let own_starts = men.iter().map(|man| man.character?.starts.as_ref());
    let own_starts: Vec<Option<&Start>> = own_starts.collect();
    let by_life = match mission.cast.groups[men[0].group].life.as_ref() {
        Some(Routine::Site(site)) => at_posts(&mission.map, &mission.map.sites[site], men),
        Some(Routine::Patrol(patrol)) => at_the_first_stop(&mission.map, patrol, &own_starts),
        None => vec![None; men.len()],
    };
    let points = own_starts.into_iter().zip(by_life);
    points
        .map(|(own, by_life)| match own {
            Some(start) => start.has_body.then_some(&start.at),
            None => by_life,
        })
        .collect()
}

/// Each at the post that he holds while the site is calm.
fn at_posts<'a>(map: &'a Map, site: &'a Site, men: &[Man]) -> Vec<Option<&'a Name>> {
    let prefers = men.iter().map(|man| man.character?.prefers.as_ref());
    let prefers: Vec<Option<&Name>> = prefers.collect();
    let held = posts::held(site, &prefers).into_iter();
    held.map(|post| match &post?.place {
        PostPlace::Point(point) => Some(point),
        PostPlace::Route(route) => first_stop(map, route),
        PostPlace::Inside => None,
    })
    .collect()
}

/// The first of the men who have no start of their own: the others come when he has gone on.
fn at_the_first_stop<'a>(
    map: &'a Map,
    patrol: &Patrol,
    own_starts: &[Option<&Start>],
) -> Vec<Option<&'a Name>> {
    let mut points = vec![None; own_starts.len()];
    if let Some(leader) = own_starts.iter().position(Option::is_none) {
        points[leader] = first_stop(map, &patrol.route);
    }
    points
}

fn first_stop<'a>(map: &'a Map, route: &Name) -> Option<&'a Name> {
    match map.routes[route].way.first()? {
        Leg::Stop(stop) => Some(&stop.at),
        Leg::Fork(ways) => Some(&ways.values().next()?.first()?.at),
    }
}

#[cfg(test)]
mod tests {
    use mission::cast::People;
    use mission_content::kept_mission;

    use super::*;

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    /// The kept mission with so many people without a name in its group `herd`, who live at the site `lodge`.
    fn with_a_herd(count: i64) -> Mission {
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

    /// The point at which each man of the group begins, or `out`.
    fn begin(mission: &Mission, group: &str) -> Vec<String> {
        let men = mission.cast.men().into_iter().zip(first_points(mission));
        men.filter(|(man, _)| man.group.as_str() == group)
            .map(|(_, point)| point.map_or("out".to_owned(), Name::to_string))
            .collect()
    }

    /// The baker waits for the story and the weaver stands on the log, as their own lines say; the two others walk their
    /// group's route, one behind the other.
    #[test]
    fn a_man_begins_where_his_own_line_says_and_else_where_his_group_lives() {
        let mut mission = kept_mission();
        let villagers = mission.cast.groups.get_mut(&name("villagers"));
        let last = villagers.expect("villagers").people.last_mut();
        let Some(People::Character(weaver)) = last else {
            panic!("the weaver is not the last of them");
        };
        weaver.starts = Some(Start {
            at: name("log"),
            has_body: true,
        });
        assert_eq!(
            begin(&mission, "villagers"),
            ["out", "bridge", "out", "log"]
        );
    }

    /// The lodge's posts: a door, a round for after an alarm, a fire and a bed inside.
    #[test]
    fn the_men_of_a_site_begin_at_their_posts_and_the_one_inside_and_the_one_too_many_have_no_body()
    {
        assert_eq!(
            begin(&with_a_herd(4), "herd"),
            ["bridge", "log", "out", "out"]
        );
        let mut mission = with_a_herd(2);
        let lodge = mission.map.sites.get_mut(&name("lodge")).expect("a lodge");
        lodge.when_wary = None;
        lodge.posts.retain(|post| post.name != name("door"));
        assert_eq!(
            begin(&mission, "herd"),
            ["bridge", "log"],
            "the round's first stop"
        );
    }
}
