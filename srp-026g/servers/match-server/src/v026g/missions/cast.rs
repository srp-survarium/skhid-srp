//! Who of a mission's people has which of the match's bodies, and where he is when the mission begins.

use mission::cast::{Character, Group, Life, People, Person};
use mission::map::{Leg, Map, PostPlace, Site};
use mission::{Mission, Name};

use super::posts;

/// Somebody of a mission's people. A body is his own for the whole of the match.
#[derive(Clone, Debug, PartialEq)]
pub struct Man<'a> {
    pub group: &'a Name,
    /// None: he has no name of his own in the mission.
    pub character: Option<&'a Character>,
    pub person: &'a Person,
    /// On the players' own side.
    pub with_players: bool,
    pub begins: Begins<'a>,
}

/// Where a man is when the mission begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Begins<'a> {
    At(&'a Name),
    /// At a route's first stop, behind the men of his group before him.
    InLine(&'a Name),
    /// Without a body: the story brings him, or he is inside.
    Out,
}

/// Everybody, in the order of the match's bodies: the players' own side first, then by the groups' names and as the
/// files order them. A body is a match's for good, so whoever dresses it and whoever commands it ask here.
pub fn people(mission: &Mission) -> Vec<Man<'_>> {
    let groups = mission.cast.groups.iter();
    let mut people: Vec<Man> = groups
        .flat_map(|(name, group)| of_group(mission, name, group))
        .collect();
    people.sort_by_key(|man| !man.with_players);
    people
}

fn of_group<'a>(mission: &'a Mission, name: &'a Name, group: &'a Group) -> Vec<Man<'a>> {
    let mut men = Vec::new();
    for people in &group.people {
        let (count, character, person) = match people {
            People::Character(character) => (1, Some(character), &character.person),
            People::Unnamed { count, person } => (*count, None, person),
        };
        men.extend((0..count).map(|_| (character, person)));
    }
    let prefers: Vec<Option<&Name>> = men
        .iter()
        .map(|(character, _)| character.and_then(|character| character.prefers.as_ref()))
        .collect();
    let by_life = by_life(&mission.map, group.life.as_ref(), &prefers);
    let with_players = mission.cast.sides[&group.side].with_players;
    let men = men.into_iter().zip(by_life);
    men.map(|((character, person), by_life)| Man {
        group: name,
        character,
        person,
        with_players,
        begins: match character.and_then(|character| character.starts.as_ref()) {
            Some(start) if start.has_body => Begins::At(&start.at),
            Some(_) => Begins::Out,
            None => by_life,
        },
    })
    .collect()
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
        let group = name(group);
        let men = people(mission)
            .into_iter()
            .filter(|man| *man.group == group);
        men.map(|man| match man.begins {
            Begins::At(point) => point.to_string(),
            Begins::InLine(point) => format!("{point} in line"),
            Begins::Out => "out".to_owned(),
        })
        .collect()
    }

    #[test]
    fn everybody_has_a_body_and_the_players_own_side_has_the_first() {
        let mission = with_a_herd(3);
        let people = people(&mission);
        let told: Vec<(&str, Option<&str>, bool)> = people
            .iter()
            .map(|man| {
                let character = man.character.map(|character| character.name.as_str());
                (man.group.as_str(), character, man.with_players)
            })
            .collect();
        assert_eq!(
            told,
            [
                ("villagers", Some("baker"), true),
                ("villagers", None, true),
                ("villagers", None, true),
                ("villagers", Some("weaver"), true),
                ("herd", None, false),
                ("herd", None, false),
                ("herd", None, false),
            ]
        );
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
