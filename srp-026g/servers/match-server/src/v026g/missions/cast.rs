//! Where each of a mission's people is when it begins.

use std::collections::BTreeMap;

use mission::cast::{Life, Man};
use mission::map::{Leg, Map, PostPlace, Site};
use mission::{Mission, Name};

use super::posts;

/// Where a man is when the mission begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Begins<'a> {
    At(&'a Name),
    /// At a route's first stop, as soon as the man of his group before him has gone on from it.
    InLine(&'a Name),
    /// Without a body: the story brings him, or he is inside.
    Out,
}

/// For everybody of the mission, in the order of the match's bodies ([`mission::cast::Cast::men`]).
pub fn begins(mission: &Mission) -> Vec<Begins<'_>> {
    let men = mission.cast.men();
    let mut groups: BTreeMap<&Name, Vec<Option<&Name>>> = BTreeMap::new();
    for man in &men {
        let prefers = man
            .character
            .and_then(|character| character.prefers.as_ref());
        groups.entry(man.group).or_default().push(prefers);
    }
    let mut lives: BTreeMap<&Name, _> = groups
        .into_iter()
        .map(|(group, prefers)| {
            let life = mission.cast.groups[group].life.as_ref();
            (group, by_life(&mission.map, life, &prefers).into_iter())
        })
        .collect();
    men.iter()
        .map(|man| {
            let by_life = lives.get_mut(man.group).and_then(Iterator::next);
            own_start(man).or(by_life).unwrap_or(Begins::Out)
        })
        .collect()
}

/// What the man's own line in the cast says.
fn own_start<'a>(man: &Man<'a>) -> Option<Begins<'a>> {
    let start = man.character?.starts.as_ref()?;
    Some(if start.has_body {
        Begins::At(&start.at)
    } else {
        Begins::Out
    })
}

/// Where the life of their group puts these men, who are told by the posts they prefer.
fn by_life<'a>(map: &'a Map, life: Option<&'a Life>, prefers: &[Option<&Name>]) -> Vec<Begins<'a>> {
    match life {
        Some(Life::Site(site)) => at_posts(map, &map.sites[site], prefers),
        Some(Life::Patrol(patrol)) => match first_stop(map, &patrol.route) {
            Some(stop) => vec![Begins::InLine(stop); prefers.len()],
            None => vec![Begins::Out; prefers.len()],
        },
        None => vec![Begins::Out; prefers.len()],
    }
}

fn at_posts<'a>(map: &'a Map, site: &'a Site, prefers: &[Option<&Name>]) -> Vec<Begins<'a>> {
    let held = posts::held(site, prefers).into_iter();
    held.map(|post| match post.map(|post| &post.place) {
        Some(PostPlace::Point(point)) => Begins::At(point),
        Some(PostPlace::Route(route)) => first_stop(map, route).map_or(Begins::Out, Begins::At),
        Some(PostPlace::Inside) | None => Begins::Out,
    })
    .collect()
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

    use super::*;
    use crate::v026g::missions::kept_mission;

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
        group.life = Some(Life::Site(name("lodge")));
        mission
    }

    /// Where each man of the group begins: a point, `a point in line` or `out`.
    fn begin(mission: &Mission, group: &str) -> Vec<String> {
        let men = mission.cast.men().into_iter().zip(begins(mission));
        men.filter(|(man, _)| man.group.as_str() == group)
            .map(|(_, begins)| match begins {
                Begins::At(point) => point.to_string(),
                Begins::InLine(point) => format!("{point} in line"),
                Begins::Out => "out".to_owned(),
            })
            .collect()
    }

    /// The baker waits for the story and the weaver stands where his line says; the two others walk their group's route.
    #[test]
    fn a_man_begins_where_his_own_line_says_and_else_where_his_group_lives() {
        assert_eq!(
            begin(&kept_mission(), "villagers"),
            ["out", "bridge in line", "bridge in line", "bridge"]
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
