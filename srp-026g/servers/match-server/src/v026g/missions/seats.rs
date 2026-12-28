//! Who sits on which seat of the map. A man has his seat from when he sets out for it until he is to sit no more, so
//! that no two men ever walk to one.

#![forbid(unsafe_code)]

use mission::Name;
use mission::map::{Map, Position, Seat};
use mission::words::Rest;

/// Who is to sit near a point takes a seat at most this far from it, metres (a choice).
const NEAR_M: f64 = 6.0;

/// The seat of each man, by the man.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Seats {
    held: Vec<Option<Name>>,
}

/// What can be asked of a seat for one man.
pub(crate) struct Asked<'a> {
    /// Whether the man who has a seat still has a body: a dead man's seat is free.
    pub lives: &'a dyn Fn(usize) -> bool,
    /// Whether the game has a clip of a man who sits at this height.
    pub fits: &'a dyn Fn(Seat) -> bool,
    /// Whether nobody else, a player, is where he would sit.
    pub is_clear: &'a dyn Fn(Position) -> bool,
}

impl Seats {
    pub(crate) fn of_men(men: usize) -> Self {
        Self { held: vec![None; men] }
    }

    pub(crate) fn of(&self, man: usize) -> Option<&Name> {
        self.held[man].as_ref()
    }

    pub(crate) fn leaves(&mut self, man: usize) {
        self.held[man] = None;
    }

    /// The seat of `man`, who is to sit at `point`: the one he has if it still serves, else the point itself where it is a
    /// seat, else the nearest seat to it. None: there is none for him, and he stays where the point is.
    pub(crate) fn take(&mut self, map: &Map, man: usize, point: &Name, asked: &Asked<'_>) -> Option<&Name> {
        let around = map.points[point].position;
        let serves = |name: &Name| {
            let seat = map.points[name];
            let has = |(other, held): (usize, &Option<Name>)| other != man && held.as_ref() == Some(name) && (asked.lives)(other);
            seat.seat.is_some_and(|sits| matches!(sits.kind, Rest::Seat | Rest::Counter) && (asked.fits)(sits))
                && (name == point || away_m(seat.position, around) <= NEAR_M)
                && !self.held.iter().enumerate().any(has)
                && (asked.is_clear)(seat.position)
        };
        let nearest = || {
            let near = map.points.keys().filter(|&name| serves(name));
            near.min_by(|a, b| away_m(map.points[*a].position, around).total_cmp(&away_m(map.points[*b].position, around)))
        };
        let kept = self.held[man].as_ref().filter(|name| serves(name));
        let seat = kept.or_else(|| Some(point).filter(|name| serves(name))).or_else(nearest).cloned();
        // Whoever had it until now is dead: it is one man's.
        if seat.is_some() {
            self.held.iter_mut().filter(|held| **held == seat).for_each(|held| *held = None);
        }
        self.held[man] = seat;
        self.held[man].as_ref()
    }
}

fn away_m(a: Position, b: Position) -> f64 {
    let (x, y, z) = (a.x - b.x, a.y - b.y, a.z - b.z);
    (x * x + y * y + z * z).sqrt()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use mission::Metres;
    use mission::map::Point;

    use super::*;

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    /// A fire with seats 1, 2 and 9 m from it, and a table.
    fn camp() -> Map {
        let at = |x: f64, seat| Point { position: Position { x, y: 0.0, z: 0.0 }, yaw: None, entry: None, seat, on_ground: false };
        let sits = |height, kind| Some(Seat { height: Metres(height), kind });
        let points = [
            ("fire", at(0.0, None)),
            ("log", at(1.0, sits(0.4, Rest::Seat))),
            ("crate", at(2.0, sits(0.45, Rest::Seat))),
            ("far", at(9.0, sits(0.4, Rest::Seat))),
            ("table", at(0.5, sits(0.4, Rest::Table))),
        ];
        Map {
            project: String::new(),
            points: points.map(|(says, point)| (name(says), point)).into(),
            respawn_groups: BTreeMap::new(),
            crates: BTreeMap::new(),
            cameras: BTreeMap::new(),
            leaves: Vec::new(),
            areas: BTreeMap::new(),
            routes: BTreeMap::new(),
            sites: BTreeMap::new(),
        }
    }

    fn taken(seats: &mut Seats, man: usize, point: &str, asked: &Asked<'_>) -> Option<String> {
        seats.take(&camp(), man, &name(point), asked).map(ToString::to_string)
    }

    const ALL: Asked<'static> = Asked { lives: &|_| true, fits: &|_| true, is_clear: &|_| true };

    #[test]
    fn two_men_never_have_one_seat_and_who_finds_none_stays() {
        let mut seats = Seats::of_men(3);
        assert_eq!(taken(&mut seats, 0, "fire", &ALL).as_deref(), Some("log"));
        assert_eq!(taken(&mut seats, 1, "log", &ALL).as_deref(), Some("crate"), "the named seat is another's");
        assert_eq!(taken(&mut seats, 2, "fire", &ALL), None, "the third seat is too far, and a table is not sat at");
        assert_eq!(taken(&mut seats, 0, "fire", &ALL).as_deref(), Some("log"), "he keeps his own");
        seats.leaves(0);
        assert_eq!(taken(&mut seats, 2, "fire", &ALL).as_deref(), Some("log"));
    }

    #[test]
    fn a_dead_mans_seat_is_free_and_one_with_a_player_on_it_or_without_a_clip_is_not_taken() {
        let mut seats = Seats::of_men(2);
        taken(&mut seats, 0, "log", &ALL);
        let after_him = Asked { lives: &|man| man != 0, ..ALL };
        assert_eq!(taken(&mut seats, 1, "log", &after_him).as_deref(), Some("log"));
        let player_on_it = Asked { is_clear: &|at| at.x != 1.0, ..ALL };
        assert_eq!(taken(&mut seats, 1, "log", &player_on_it).as_deref(), Some("crate"));
        let low_only = Asked { fits: &|seat| seat.height.0 < 0.42, ..ALL };
        assert_eq!(taken(&mut seats, 1, "crate", &low_only).as_deref(), Some("log"));
    }

    #[test]
    fn a_counter_is_taken_only_when_it_fits() {
        let mut map = camp();
        map.points.insert(
            name("radio"),
            Point {
                position: Position { x: 20.0, y: 0.0, z: 0.0 },
                yaw: None,
                entry: None,
                seat: Some(Seat { height: Metres(0.8), kind: Rest::Counter }),
                on_ground: false,
            },
        );
        let mut seats = Seats::of_men(2);
        let seat_only = Asked { fits: &|seat| seat.kind == Rest::Seat, ..ALL };
        assert_eq!(seats.take(&map, 0, &name("radio"), &seat_only), None);
        let counter_only = Asked { fits: &|seat| seat.kind == Rest::Counter, ..ALL };
        assert_eq!(seats.take(&map, 1, &name("radio"), &counter_only).map(ToString::to_string).as_deref(), Some("radio"));
    }
}
