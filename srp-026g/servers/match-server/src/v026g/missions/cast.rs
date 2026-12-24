//! Where each of a mission's people is when it begins.

use mission::cast::{Man, Patrol, Routine, Start};
use mission::map::{Leg, Map, PostPlace, Site};
use mission::words::Formation;
use mission::{Drawn, Mission, Name};

use super::entries::APART;
use super::posts;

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
    /// Without a body: the story brings him, or he is inside.
    Out,
}

/// For each of the mission's people, in the order of its match's bodies ([`mission::cast::Cast::men`]).
pub fn begins(mission: &Drawn) -> Vec<Begins<'_>> {
    let men = mission.cast.men();
    let mut begins = Vec::new();
    for group in men.chunk_by(|man, next| man.group == next.group) {
        begins.extend(of_group(mission, group, begins.len()));
    }
    begins
}

/// For these men, who are a whole group, the first of them the mission's man at the place `first`.
fn of_group<'a>(mission: &'a Mission, men: &[Man<'a>], first: usize) -> Vec<Begins<'a>> {
    let own_starts = men.iter().map(|man| man.character?.starts.as_ref());
    let own_starts: Vec<Option<&Start>> = own_starts.collect();
    let by_life = match mission.cast.groups[men[0].group].life.as_ref() {
        Some(Routine::Site(site)) => at_posts(&mission.map, &mission.map.sites[site], men),
        Some(Routine::Patrol(patrol)) => in_line(&mission.map, patrol, &own_starts, first),
        None => vec![Begins::Out; men.len()],
    };
    let begins = own_starts.into_iter().zip(by_life);
    begins
        .map(|(own, by_life)| match own {
            Some(start) if start.has_body => Begins::At(&start.at),
            Some(_) => Begins::Out,
            None => by_life,
        })
        .collect()
}

/// Each at the post that he holds while the site is calm.
fn at_posts<'a>(map: &'a Map, site: &'a Site, men: &[Man]) -> Vec<Begins<'a>> {
    let prefers = men.iter().map(|man| man.character?.prefers.as_ref());
    let prefers: Vec<Option<&Name>> = prefers.collect();
    let held = posts::held(site, &prefers).into_iter();
    held.map(|post| match post.map(|post| &post.place) {
        Some(PostPlace::Point(point)) => Begins::At(point),
        Some(PostPlace::Route(route)) => first_stop(map, route).map_or(Begins::Out, Begins::At),
        Some(PostPlace::Inside) | None => Begins::Out,
    })
    .collect()
}

/// One behind the other, those who have no start of their own.
fn in_line<'a>(
    map: &'a Map,
    patrol: &Patrol,
    own_starts: &[Option<&Start>],
    first: usize,
) -> Vec<Begins<'a>> {
    let Some(stop) = first_stop(map, &patrol.route) else {
        return vec![Begins::Out; own_starts.len()];
    };
    let gap = gap(patrol);
    let mut before = None;
    let men = own_starts.iter().zip(first..);
    men.map(|(own, man)| match own {
        Some(_) => Begins::Out,
        None => match before.replace(man) {
            None => Begins::At(stop),
            Some(man) => Begins::Behind { man, stop, gap },
        },
    })
    .collect()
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

    /// Where each man of the group begins: a point, how far behind whom at which point, or `out`.
    fn begin(mission: &Mission, group: &str) -> Vec<String> {
        let mission = mission.clone().draw(&mut |_| 0);
        let men = mission.cast.men().into_iter().zip(begins(&mission));
        men.filter(|(man, _)| man.group.as_str() == group)
            .map(|(_, begins)| match begins {
                Begins::At(point) => point.to_string(),
                Begins::Behind { man, stop, gap } => format!("{stop}, {gap} m behind {man}"),
                Begins::Out => "out".to_owned(),
            })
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
            ["out", "bridge", "bridge, 4.5 m behind 1", "log"]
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
