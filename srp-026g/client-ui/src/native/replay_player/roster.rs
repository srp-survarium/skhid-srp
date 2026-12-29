//! The players of the replay and the one watched.
use std::convert::Infallible;
use ui_abi::{Perspective, REPLAY_SEATS, ReplayPlace};

/// A set of roster places.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Seats(u32);

impl Seats {
    pub const NONE: Self = Self(0);

    pub fn only(place: ReplayPlace) -> Self {
        Self(1 << place.index())
    }

    pub fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn both(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    pub fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    pub fn places(self) -> impl Iterator<Item = ReplayPlace> {
        (0..REPLAY_SEATS as u32)
            .filter_map(ReplayPlace::new)
            .filter(move |&place| self.both(Self::only(place)) != Self::NONE)
    }
}

impl FromIterator<ReplayPlace> for Seats {
    fn from_iter<T: IntoIterator<Item = ReplayPlace>>(places: T) -> Self {
        places
            .into_iter()
            .fold(Self::NONE, |seats, place| seats.with(Self::only(place)))
    }
}

/// The game's own team and the other one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Side {
    Ally,
    Enemy,
}

/// A place of the roster as the game lists it.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Listed {
    pub place: ReplayPlace,
    pub side: Side,
    pub name: String,
}

/// A row of the list: a player of a side, with every place they had. Who
/// leaves and comes back takes a new one.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Row {
    pub seats: Seats,
    pub side: Side,
    pub name: String,
}

/// The rows in the order the list shows them: the allies first, and within
/// a side as the original's sort leaves equal rows.
pub(super) fn rows(listed: Vec<Listed>) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for Listed { place, side, name } in listed {
        let seats = Seats::only(place);
        match rows
            .iter_mut()
            .find(|row| row.side == side && row.name == name)
        {
            Some(row) => row.seats = row.seats.with(seats),
            None => rows.push(Row { seats, side, name }),
        }
    }
    let Ok(()) = crate::ui::order(&mut rows, |left, right| {
        Ok::<_, Infallible>(left.side < right.side)
    });
    rows
}

/// The row clicked last, and the view it was asked in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Followed {
    pub seats: Seats,
    pub view: Perspective,
}

/// Whom the camera is on, as far as the movie can know: it hears of the
/// game's own view keys, not of whom they choose.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Watching {
    /// A player: the row clicked, or one the game chose.
    Player(Option<Followed>),
    /// Nobody. The keys back to a player (F1, F3) return to this row.
    Free(Option<Followed>),
}

impl Watching {
    /// The game's F1 and F3.
    pub fn player_key(self) -> Self {
        match self {
            Self::Player(row) | Self::Free(row) => Self::Player(row),
        }
    }

    /// The game's F2.
    pub fn free_key(self) -> Self {
        match self {
            Self::Player(row) | Self::Free(row) => Self::Free(row),
        }
    }

    /// The game's F5 and F6, which do nothing in the free view.
    pub fn another_key(self) -> Self {
        match self {
            Self::Player(_) => Self::Player(None),
            Self::Free(_) => self,
        }
    }

    /// The places to ask for again when these come into the match. The
    /// game lets go of a player who leaves.
    pub fn returning(self, came: Seats) -> Option<Followed> {
        match self {
            Self::Player(Some(Followed { seats, view })) => Some(Followed {
                seats: seats.both(came),
                view,
            }),
            Self::Player(None) | Self::Free(_) => None,
        }
    }

    /// The row the list lights.
    pub fn lit(self) -> Option<Seats> {
        match self {
            Self::Player(row) | Self::Free(row) => row.map(|row| row.seats),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seats<const N: usize>(places: [u32; N]) -> Seats {
        places
            .into_iter()
            .map(|place| ReplayPlace::new(place).unwrap())
            .collect()
    }

    fn listed(place: u32, side: Side, name: &str) -> Listed {
        Listed {
            place: ReplayPlace::new(place).unwrap(),
            side,
            name: name.into(),
        }
    }

    #[test]
    fn a_player_who_came_back_has_one_row_with_both_places() {
        let row = |seats, side, name: &str| Row {
            seats,
            side,
            name: name.into(),
        };
        assert_eq!(
            rows(vec![
                listed(0, Side::Enemy, "one"),
                listed(1, Side::Ally, "two"),
                listed(2, Side::Ally, "one"),
                listed(3, Side::Enemy, "one"),
            ]),
            [
                row(seats([1]), Side::Ally, "two"),
                row(seats([2]), Side::Ally, "one"),
                row(seats([0, 3]), Side::Enemy, "one"),
            ]
        );
        assert_eq!(rows(Vec::new()), []);
    }

    #[test]
    fn past_nine_rows_the_originals_sort_moves_equal_ones() {
        // `replay_roster` of tests/movies.rs: sixteen players, the even
        // ones allies, and an ally's second place.
        let side = |player: u32| {
            if player.is_multiple_of(2) {
                Side::Ally
            } else {
                Side::Enemy
            }
        };
        let list = (0..16)
            .map(|id| (id, id))
            .chain([(16, 8)])
            .map(|(place, player)| listed(place, side(player), &format!("row {player}")));
        let rows = rows(list.collect());
        let names: Vec<_> = rows.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(
            names,
            [0, 8, 2, 14, 4, 10, 6, 12, 13, 11, 1, 9, 7, 5, 3, 15].map(|n| format!("row {n}"))
        );
        assert_eq!(rows[1].seats, seats([8, 16]));
    }

    #[test]
    fn places_come_in_order() {
        let places: Vec<_> = seats([19, 0, 7]).places().map(ReplayPlace::index).collect();
        assert_eq!(places, [0, 7, 19]);
    }
}
