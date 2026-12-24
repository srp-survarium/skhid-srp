//! Where each of a mission's people is when it begins.

use mission::cast::{Life, Man, Patrol};
use mission::map::{Leg, Map, PostPlace, Site};
use mission::words::Formation;
use mission::{Mission, Name};

use super::posts;

/// In metres: how far apart the men of a patrol walk whose file does not say it. Two bodies do not stand in each other.
const CLOSE: f64 = 1.5;

/// Where a man is when the mission begins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Begins<'a> {
    At(&'a Name),
    /// At his patrol's first stop, as soon as the man before him has gone on from it by `gap` metres.
    InLine {
        stop: &'a Name,
        gap: f64,
    },
    /// Without a body: the story brings him, or he is inside.
    Out,
}

/// For everybody of the mission, in the order of the match's bodies ([`mission::cast::Cast::men`]).
pub fn begins(mission: &Mission) -> Vec<Begins<'_>> {
    let men = mission.cast.men();
    let groups = men.chunk_by(|man, next| man.group == next.group);
    groups.flat_map(|men| of_group(mission, men)).collect()
}

/// For these men, who are a whole group.
fn of_group<'a>(mission: &'a Mission, men: &[Man<'a>]) -> Vec<Begins<'a>> {
    let life = mission.cast.groups[men[0].group].life.as_ref();
    let prefers = men.iter().map(|man| {
        man.character
            .and_then(|character| character.prefers.as_ref())
    });
    let prefers: Vec<Option<&Name>> = prefers.collect();
    let by_life = by_life(&mission.map, life, &prefers).into_iter();
    by_life
        .zip(men)
        .map(|(by_life, man)| own_start(man).unwrap_or(by_life))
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
            Some(stop) => {
                let gap = gap(patrol);
                vec![Begins::InLine { stop, gap }; prefers.len()]
            }
            None => vec![Begins::Out; prefers.len()],
        },
        None => vec![Begins::Out; prefers.len()],
    }
}

/// How far the men of a patrol walk behind each other, in metres; for two side by side: how far apart.
fn gap(patrol: &Patrol) -> f64 {
    match (patrol.gap, patrol.formation) {
        (Some(gap), Some(Formation::PairSide)) => gap.low,
        (Some(gap), _) => (gap.low + gap.high) / 2.0,
        (None, _) => CLOSE,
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

    /// Where each man of the group begins: a point, a point and the gap, or `out`.
    fn begin(mission: &Mission, group: &str) -> Vec<String> {
        let men = mission.cast.men().into_iter().zip(begins(mission));
        men.filter(|(man, _)| man.group.as_str() == group)
            .map(|(_, begins)| match begins {
                Begins::At(point) => point.to_string(),
                Begins::InLine { stop, gap } => format!("{stop} {gap} behind"),
                Begins::Out => "out".to_owned(),
            })
            .collect()
    }

    /// The baker waits for the story and the weaver stands where his line says; the two others walk their group's route.
    #[test]
    fn a_man_begins_where_his_own_line_says_and_else_where_his_group_lives() {
        assert_eq!(
            begin(&kept_mission(), "villagers"),
            ["out", "bridge 4.5 behind", "bridge 4.5 behind", "bridge"]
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
