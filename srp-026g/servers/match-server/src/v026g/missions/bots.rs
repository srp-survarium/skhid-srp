//! What the server's bots are told of a mission whose people they play: whose knowledge each of them shares, who is a foe of
//! whom, and what each does while nothing is wrong.

use std::collections::BTreeMap;

use mapdata::Vec3;
use mission::cast::Cast;
use mission::map::{Leg, Map, Post, PostPlace, Stop};
use mission::shared::Difficulty;
use mission::words::Relation;
use mission::{Drawn, Mission, Name, Span};

use super::cast::{Walker, on_patrol, pairs, posts_held};
use super::entries::APART;
use crate::v026g::bots;
use crate::v026g::bots::side::{Part, Relations, Scope, Side};
use crate::v026g::bots::tuning::{AlertTuning, LevelTimes};

/// Whose knowledge the bot at each place of the match shares: his group's, as its people have one alarm and one set of orders. The
/// players are one whole side. `sides`: of the match's places, the players' first and then the people's ([`Cast::men`]).
pub(crate) fn scopes(cast: &Cast, sides: &[Side]) -> Vec<Scope> {
    let men = cast.men();
    let players = sides.len() - men.len();
    let group = |man: usize| cast.groups.keys().position(|name| name == men[man].group).expect("a man's group is the cast's");
    let part = |place: usize| match place.checked_sub(players) {
        Some(man) => Part::Group(u8::try_from(group(man)).expect("a match has no more groups than places")),
        None => Part::Whole,
    };
    sides.iter().enumerate().map(|(place, &side)| Scope::of(side, part(place))).collect()
}

/// How the sides of a mission stand to each other as it begins. `sides`: as for [`scopes`].
pub(crate) fn relations(cast: &Cast, sides: &[Side]) -> Relations {
    let men = cast.men();
    let (players, people) = sides.split_at(sides.len() - men.len());
    let players = players.iter().map(|&side| (&cast.players, side));
    let people = men.iter().zip(people).map(|(man, &side)| (&cast.groups[man.group].side, side));
    let named: BTreeMap<&Name, Side> = players.chain(people).collect();
    let pairs = named.iter().flat_map(|one| named.iter().map(move |other| [one, other]));
    let at_peace = pairs.filter(|[(one, _), (other, _)]| one < other && cast.relation(one, other) != Relation::Hostile);
    Relations::with_peace_between(at_peace.map(|pair| pair.map(|(_, &side)| side)))
}

/// The times that the people of this match go by, at its level.
pub(crate) fn times(mission: &Drawn) -> Result<LevelTimes, String> {
    LevelTimes::of(&mission.shared.difficulties[mission.level()])
}

/// Whether a man can go by the times of this level.
pub(super) fn can_go_by(level: &Difficulty) -> Result<(), String> {
    AlertTuning::default().takes(&LevelTimes::of(level)?)
}

/// What the mission's author says of this man's kind: how far he sees, how soon he is sure, whether his group stands on guard.
pub(crate) fn kind(mission: &Mission, man: usize) -> bots::Kind {
    let person = mission.cast.men()[man].person;
    let profile = &mission.shared.profiles[&person.profile];
    bots::Kind::said(profile.sight.map(|sight| sight.0), profile.notice, profile.starts_wary)
}

/// What this man does while nothing is wrong: he goes to the point to which the story has sent him and stands there, walks with his
/// patrol, or holds his post at his group's site, which may be a round. Whoever has none of these stands where he came in. `places`: of
/// the mission's people in the match.
pub(crate) fn duty(mission: &Mission, places: &[usize], man: usize, sent_to: Option<&Name>, came_in_at: &Name) -> bots::Duty {
    let map = &mission.map;
    if let Some(point) = sent_to {
        return bots::Duty::Post(bots::Post { at: at(map, point), looks: Vec::new() });
    }
    if let Some(Walker { patrol, behind }) = on_patrol(mission)[man] {
        let gap = patrol.gap.unwrap_or(Span { low: APART, high: APART });
        let behind = behind.map(|first| bots::Behind { first: places[first], gap });
        return bots::Duty::Round(round(map, &patrol.route, behind));
    }
    let held = posts_held(mission)[man];
    let stands = match held.map(|post| &post.place) {
        Some(PostPlace::Route(route)) => return bots::Duty::Round(round(map, route, None)),
        Some(PostPlace::Point(point)) => point,
        Some(PostPlace::Inside) | None => came_in_at,
    };
    let looks = held.into_iter().flat_map(looks).map(|point| at(map, point));
    bots::Duty::Post(bots::Post { at: at(map, stands), looks: looks.collect() })
}

/// The mates with whom this man walks or sits meanwhile. `places`: as for [`duty`].
pub(crate) fn beside(mission: &Mission, places: &[usize], man: usize) -> Vec<usize> {
    let mate = |[one, other]: [usize; 2]| match man {
        man if man == one => Some(places[other]),
        man if man == other => Some(places[one]),
        _ => None,
    };
    pairs(mission).into_iter().filter_map(mate).collect()
}

fn at(map: &Map, point: &Name) -> Vec3 {
    let position = map.points[point].position;
    Vec3::new(position.x as f32, position.y as f32, position.z as f32)
}

/// The walk of a route: where he stops, how long, and what he looks at there.
fn round(map: &Map, route: &Name, behind: Option<bots::Behind>) -> bots::Round {
    let stop = |stop: &Stop| {
        let looks = stop.look.iter().map(|point| at(map, point));
        bots::Stop { at: at(map, &stop.at), wait: stop.wait, looks: looks.collect() }
    };
    let route = &map.routes[route];
    let way = route.way.iter().map(|leg| match leg {
        Leg::Stop(his) => bots::Leg::Stop(stop(his)),
        Leg::Fork(ways) => bots::Leg::Fork(ways.values().map(|way| way.iter().map(stop).collect()).collect()),
    });
    bots::Round { way: way.collect(), order: route.round, behind }
}

/// What there is to see from a post: the things that he looks at by turns, or the one that he faces.
fn looks(post: &Post) -> impl Iterator<Item = &Name> {
    let faces = post.face.iter().filter(|_| post.look.is_empty());
    post.look.iter().chain(faces)
}

#[cfg(test)]
mod tests {
    use mission::Metres;
    use mission::map::Round;
    use mission_content::kept_mission;

    use super::*;
    use crate::v026g::bots::side::MatchShape;
    use crate::v026g::missions::cast::tests::with_a_herd;

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    /// Of a match of these people and two players.
    fn sides(cast: &Cast) -> Vec<Side> {
        let people = cast.men().into_iter().map(|man| mission_rule::Side::new(man.side).expect("a side").team());
        let teams = [0, 0].into_iter().chain(people);
        teams.map(|team| Side::of(MatchShape::Parties, 0, team).expect("a side")).collect()
    }

    #[test]
    fn a_man_is_of_the_kind_that_his_profile_says() {
        let mut mission = with_a_herd(1);
        let men = mission.cast.men();
        let man = men.iter().position(|man| man.group.as_str() == "herd").expect("a herd");
        let profile = men[man].person.profile.clone();
        let his = mission.shared.profiles.get_mut(&profile).expect("his profile");
        (his.sight, his.notice, his.starts_wary) = (Some(Metres(90.0)), Some(0.7), true);
        assert_eq!(kind(&mission, man), bots::Kind::said(Some(90.0), Some(0.7), true));
    }

    /// The herd and the idle are of one side and still two groups.
    #[test]
    fn a_man_shares_what_he_knows_with_his_group_alone() {
        let mut cast = with_a_herd(2).cast;
        let herd = cast.groups[&name("herd")].people.clone();
        cast.groups.get_mut(&name("idle")).expect("a group").people = herd;
        let scopes = scopes(&cast, &sides(&cast));
        assert_eq!(scopes[..2], [Scope::whole(Side::party(0)); 2], "the players are one whole");
        let men = cast.men();
        assert_eq!(men.iter().filter(|man| man.side != 0).count(), 4);
        for (one, his) in men.iter().zip(&scopes[2..]) {
            assert_ne!(*his, scopes[0], "nobody is told what the players know");
            for (other, theirs) in men.iter().zip(&scopes[2..]) {
                assert_eq!(his == theirs, one.group == other.group, "{} and {}", one.group, other.group);
            }
        }
    }

    #[test]
    fn two_sides_are_foes_unless_the_mission_says_otherwise() {
        let mut cast = with_a_herd(1).cast;
        let [locals, millers] = [0, 1].map(Side::party);
        let are_foes = |cast: &Cast| relations(cast, &sides(cast)).foes(locals, millers);
        for (relation, foes) in [(Relation::Hostile, true), (Relation::Neutral, false), (Relation::Allied, false)] {
            cast.relations[0].relation = relation;
            assert_eq!(are_foes(&cast), foes, "{relation:?}");
        }
        cast.relations.clear();
        assert!(are_foes(&cast), "two of whom it says nothing");
    }

    /// The lodge has a door at the bridge, a fire at the log and a bed inside, and no post for a fourth.
    #[test]
    fn a_man_stands_at_his_post_and_whoever_has_none_where_he_came_in() {
        let mission = with_a_herd(4);
        let men = mission.cast.men();
        let first = men.iter().position(|man| man.group.as_str() == "herd").expect("a herd");
        let at = |point: &str| at(&mission.map, &name(point));
        let posts = [0, 1, 2, 3].map(|man| duty(&mission, &[], first + man, None, &name("tree_1")));
        let of = |point, looks: &[&str]| {
            bots::Duty::Post(bots::Post { at: at(point), looks: looks.iter().map(|look| at(look)).collect() })
        };
        assert_eq!(posts, [of("bridge", &["room", "log"]), of("log", &[]), of("tree_1", &[]), of("tree_1", &[])]);
    }

    /// The villagers walk along the brook, there and back, but for the one whom the story brings.
    #[test]
    fn a_patrol_walks_its_route_each_man_behind_the_one_before_him() {
        let mission = kept_mission();
        let men = mission.cast.men();
        let places: Vec<usize> = (2..2 + men.len()).collect();
        let first = men.iter().position(|man| man.group.as_str() == "villagers").expect("villagers");
        let round = |man: usize| match duty(&mission, &places, man, None, &name("log")) {
            bots::Duty::Round(round) => round,
            bots::Duty::Post(post) => panic!("the man {man} stands at {post:?}"),
        };
        assert!(matches!(duty(&mission, &places, first, None, &name("log")), bots::Duty::Post(_)), "the baker");
        let [before, after] = [first + 1, first + 2].map(round);
        let gap = Span { low: 3.0, high: 6.0 };
        assert_eq!((before.behind, after.behind), (None, Some(bots::Behind { first: places[first + 1], gap })));
        let mates = [0, 1, 2].map(|man| beside(&mission, &places, first + man));
        assert_eq!(mates, [vec![], vec![places[first + 2]], vec![places[first + 1]]]);
        assert_eq!((&before.way, before.order), (&after.way, Round::ThereAndBack));
        let stop = |point: &str, looks: &[&str]| {
            let at = |point: &str| at(&mission.map, &name(point));
            let wait = Some(Span { low: 5.0, high: 12.0 });
            bots::Leg::Stop(bots::Stop { at: at(point), wait, looks: looks.iter().map(|look| at(look)).collect() })
        };
        assert_eq!(before.way, [stop("bridge", &["room"]), stop("log", &[])]);
    }

    #[test]
    fn a_post_can_be_a_round_with_a_fork() {
        let mut mission = with_a_herd(1);
        mission.map.sites.get_mut(&name("lodge")).expect("a lodge").posts[0].place = PostPlace::Route(name("loop"));
        let man = mission.cast.men().iter().position(|man| man.group.as_str() == "herd").expect("a herd");
        let bots::Duty::Round(round) = duty(&mission, &[], man, None, &name("log")) else {
            panic!("he stands");
        };
        let stops = |leg: &bots::Leg| match leg {
            bots::Leg::Stop(_) => vec![1],
            bots::Leg::Fork(ways) => ways.iter().map(Vec::len).collect(),
        };
        assert_eq!(round.way.iter().map(stops).collect::<Vec<_>>(), [vec![1], vec![2, 1], vec![1]]);
        assert_eq!((round.order, round.behind), (Round::EitherWay, None));
    }

    /// The lodge has a post for him, and the story has sent him to the tree.
    #[test]
    fn a_man_whom_the_story_sends_somewhere_stands_there_and_not_at_his_post() {
        let mission = with_a_herd(1);
        let herdsman = mission.cast.men().iter().position(|man| man.group.as_str() == "herd").expect("a herdsman");
        let sent_to = Some(name("tree_1"));
        let duty = duty(&mission, &[], herdsman, sent_to.as_ref(), &name("log"));
        assert_eq!(duty, bots::Duty::Post(bots::Post { at: at(&mission.map, &name("tree_1")), looks: Vec::new() }));
    }

    #[test]
    fn a_man_with_nothing_to_look_at_faces_what_his_post_faces() {
        let mut door = kept_mission().map.sites[&name("lodge")].posts[0].clone();
        assert_eq!(looks(&door).collect::<Vec<_>>(), [&name("room"), &name("log")]);
        door.look.clear();
        assert_eq!(looks(&door).collect::<Vec<_>>(), [&name("room")]);
        door.face = None;
        assert_eq!(looks(&door).count(), 0);
    }
}
