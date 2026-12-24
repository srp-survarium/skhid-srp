//! What the server's bots are told of a mission whose people they play: whose knowledge each of them shares, who is a foe of
//! whom, and where each stands while nothing is wrong.

use std::collections::BTreeMap;

use mapdata::Vec3;
use mission::cast::Cast;
use mission::map::{Post, PostPlace};
use mission::words::Relation;
use mission::{Mission, Name};

use super::cast::posts_held;
use crate::v026g::bots;
use crate::v026g::bots::side::{Part, Relations, Scope, Side};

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

/// Where this man stands while nothing is wrong, and what he looks at: his post at his group's site. Whoever has none, or one that
/// is a round, stands where he came in.
pub(crate) fn post(mission: &Mission, man: usize, came_in_at: &Name) -> bots::Post {
    let at = |point: &Name| {
        let position = mission.map.points[point].position;
        Vec3::new(position.x as f32, position.y as f32, position.z as f32)
    };
    let held = posts_held(mission)[man];
    let stands = match held.map(|post| &post.place) {
        Some(PostPlace::Point(point)) => point,
        Some(PostPlace::Route(_) | PostPlace::Inside) | None => came_in_at,
    };
    bots::Post { at: at(stands), looks: held.into_iter().flat_map(looks).map(at).collect() }
}

/// What there is to see from a post: the things that he looks at by turns, or the one that he faces.
fn looks(post: &Post) -> impl Iterator<Item = &Name> {
    let faces = post.face.iter().filter(|_| post.look.is_empty());
    post.look.iter().chain(faces)
}

#[cfg(test)]
mod tests {
    use mission::map::Position;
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
        let at = |point: &str| {
            let Position { x, y, z } = mission.map.points[&name(point)].position;
            Vec3::new(x as f32, y as f32, z as f32)
        };
        let posts = [0, 1, 2, 3].map(|man| post(&mission, first + man, &name("meeting")));
        let of = |point, looks: &[&str]| bots::Post { at: at(point), looks: looks.iter().map(|look| at(look)).collect() };
        assert_eq!(posts, [of("bridge", &["room", "log"]), of("log", &[]), of("meeting", &[]), of("meeting", &[])]);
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
