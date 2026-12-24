//! Where somebody may come into the match while players are about.
//!
//! Nobody ever appears where a player could see him, however long he waits: no living player has a clear line to the
//! place, whichever way he looks, and none is near it.

use mission::Name;
use mission::map::{Map, Point, Position};

/// In metres, with the height counted: so far away is every player from a place where somebody comes in, unless the
/// mission's entry has a distance of its own.
const FAR_ENOUGH: f64 = 25.0;

/// In metres: somebody who stands nearer to a point than this would stand in a man who comes in there.
pub const APART: f64 = 1.5;

/// The match around those who come, as its games have shown it last.
pub struct Field<'a> {
    pub map: &'a Map,
    /// Where the living players stand, and where they can be by the time at which somebody who comes in now is there.
    pub players: Vec<Position>,
    /// Whether a player who stands at the first place has a clear line to any part of a man at the second.
    pub sees: &'a dyn Fn(Position, Position) -> bool,
    /// Where each of the mission's people stands. None: he has no body, or no game has shown it yet.
    pub men: Vec<Option<Position>>,
}

/// Where somebody may come in besides the points where he is wanted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ways {
    /// Nowhere: he takes the first of those points that lets him in.
    AsNamed,
    Entries,
    AnyPoint,
}

impl Field<'_> {
    /// Where a man who is wanted at one of these points may come in now: there, or else at the nearest of these ways.
    /// None: nowhere. One who is wanted at no point comes in as near to a player as he may. A point that is taken is no
    /// place for him.
    pub fn entry_for(
        &self,
        wanted: &[Name],
        ways: Ways,
        is_taken: &dyn Fn(&Name) -> bool,
    ) -> Option<&Name> {
        let points = &self.map.points;
        let is_open = |(name, point): &(&Name, &Point)| !is_taken(name) && self.is_unseen(point);
        if ways == Ways::AsNamed {
            let mut named = wanted.iter().filter_map(|name| points.get_key_value(name));
            return named.find(is_open).map(|(name, _)| name);
        }
        let goals: Vec<Position> = match wanted {
            [] => self.players.clone(),
            _ => wanted.iter().map(|name| points[name].position).collect(),
        };
        let away = |point: &Point| {
            let ways = goals.iter().map(|&goal| distance(point.position, goal));
            ways.fold(f64::INFINITY, f64::min)
        };
        let is_way = |point: &Point| ways == Ways::AnyPoint || point.entry.is_some();
        let places = points.iter();
        let places = places.filter(|(name, point)| wanted.contains(name) || is_way(point));
        let mut places: Vec<(&Name, &Point)> = places.collect();
        places.sort_by(|(_, one), (_, other)| away(one).total_cmp(&away(other)));
        let mut places = places.into_iter();
        places.find(is_open).map(|(name, _)| name)
    }

    fn is_unseen(&self, point: &Point) -> bool {
        let own = point.entry.and_then(|entry| entry.min_distance);
        let far_enough = own.map_or(FAR_ENOUGH, |metres| metres.0);
        self.players.iter().all(|&player| {
            distance(player, point.position) >= far_enough && !(self.sees)(player, point.position)
        })
    }
}

/// In metres, with the height counted.
pub fn distance(from: Position, to: Position) -> f64 {
    let level = (to.x - from.x).hypot(to.z - from.z);
    level.hypot(to.y - from.y)
}

#[cfg(test)]
mod tests {
    use std::ops::RangeInclusive;

    use mission::Metres;
    use mission::map::Entry;

    use super::*;

    const NOWHERE: RangeInclusive<f64> = -2.0..=-1.0;

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    fn at(x: f64) -> Position {
        Position { x, y: 0.0, z: 0.0 }
    }

    /// A road from west to east: a gate at 0 m, a barn at 40 m and a mill at 100 m, whose cellar lets somebody in while
    /// a player is 12 m away. The barn and the mill are entries.
    fn road() -> Map {
        let point = |x, entry| Point {
            position: at(x),
            yaw: None,
            entry,
            seat: None,
        };
        let any = Entry { min_distance: None };
        let cellar = Entry {
            min_distance: Some(Metres(12.0)),
        };
        let mut map = mission_content::kept_mission().map;
        map.points = [
            (name("gate"), point(0.0, None)),
            (name("barn"), point(40.0, Some(any))),
            (name("mill"), point(100.0, Some(cellar))),
        ]
        .into();
        map
    }

    /// Where somebody who is wanted at the gate comes in while players stand at these places and see so much of the road.
    fn comes_in(players: &[f64], in_sight: RangeInclusive<f64>) -> Option<String> {
        comes_to(&["gate"], players, in_sight)
    }

    fn comes_to(wanted: &[&str], players: &[f64], in_sight: RangeInclusive<f64>) -> Option<String> {
        let map = road();
        let field = Field {
            map: &map,
            players: players.iter().copied().map(at).collect(),
            sees: &|_, man| in_sight.contains(&man.x),
            men: Vec::new(),
        };
        let wanted: Vec<Name> = wanted.iter().copied().map(name).collect();
        let entry = field.entry_for(&wanted, Ways::Entries, &|_| false);
        entry.map(Name::to_string)
    }

    #[test]
    fn whoever_may_take_any_point_does_not_have_to_go_to_an_entry() {
        let mut map = road();
        map.points.get_mut(&name("barn")).expect("a barn").entry = None;
        let field = Field {
            map: &map,
            players: vec![at(-60.0)],
            sees: &|_, man| man.x == 0.0,
            men: Vec::new(),
        };
        let gate = [name("gate")];
        let entry = |ways| field.entry_for(&gate, ways, &|_| false).map(Name::as_str);
        assert_eq!(entry(Ways::Entries), Some("mill"));
        assert_eq!(entry(Ways::AnyPoint), Some("barn"));
    }

    #[test]
    fn a_man_comes_in_where_he_is_wanted_if_no_player_sees_it_or_is_near() {
        assert_eq!(comes_in(&[], NOWHERE).as_deref(), Some("gate"));
        assert_eq!(comes_in(&[25.0], NOWHERE).as_deref(), Some("gate"));
    }

    #[test]
    fn else_he_comes_in_at_the_nearest_entry_that_no_player_sees_or_is_near() {
        let cases = [
            (&[-60.0][..], 0.0..=10.0, "barn", "the gate is seen"),
            (&[-24.9], NOWHERE, "barn", "one is near the gate"),
            (&[-60.0], 0.0..=40.0, "mill", "the barn is seen too"),
            (&[-24.0, 20.0], NOWHERE, "mill", "one is near each"),
        ];
        for (players, in_sight, entry, why) in cases {
            assert_eq!(comes_in(players, in_sight).as_deref(), Some(entry), "{why}");
        }
    }

    #[test]
    fn a_man_who_is_wanted_at_one_of_several_points_takes_one_that_will_do() {
        let wanted = |in_sight| comes_to(&["gate", "mill"], &[-60.0], in_sight);
        assert_eq!(wanted(NOWHERE).as_deref(), Some("gate"));
        assert_eq!(wanted(0.0..=10.0).as_deref(), Some("mill"));
        assert_eq!(wanted(100.0..=100.0).as_deref(), Some("gate"));
    }

    /// The mill is named first and is the farther one from the player. The barn is an entry that nobody named.
    #[test]
    fn a_man_who_may_come_only_as_named_takes_the_first_point_that_lets_him_in() {
        let map = road();
        let named = ["mill", "gate"].map(name);
        let comes_in = |players: &[f64], in_sight: RangeInclusive<f64>| {
            let field = Field {
                map: &map,
                players: players.iter().copied().map(at).collect(),
                sees: &|_, man| in_sight.contains(&man.x),
                men: Vec::new(),
            };
            let entry = field.entry_for(&named, Ways::AsNamed, &|_| false);
            entry.map(Name::to_string)
        };
        assert_eq!(comes_in(&[-60.0], NOWHERE).as_deref(), Some("mill"));
        assert_eq!(comes_in(&[-60.0], 100.0..=100.0).as_deref(), Some("gate"));
        assert_eq!(comes_in(&[-60.0, 90.0], 0.0..=0.0), None, "the barn is free");
    }

    #[test]
    fn a_man_who_is_wanted_nowhere_comes_in_at_the_entry_nearest_to_a_player() {
        assert_eq!(comes_to(&[], &[-60.0], NOWHERE).as_deref(), Some("barn"));
        assert_eq!(comes_to(&[], &[160.0], NOWHERE).as_deref(), Some("mill"));
        assert_eq!(comes_to(&[], &[30.0], NOWHERE).as_deref(), Some("mill"));
    }

    #[test]
    fn he_comes_in_nowhere_while_every_entry_is_seen_or_has_a_player_near() {
        assert_eq!(comes_in(&[-60.0], 0.0..=100.0), None);
        assert_eq!(comes_in(&[-1.0, 41.0, 88.1], NOWHERE), None);
        let at_its_own_distance = comes_in(&[-1.0, 41.0, 88.0], NOWHERE);
        assert_eq!(at_its_own_distance.as_deref(), Some("mill"));
    }
}
