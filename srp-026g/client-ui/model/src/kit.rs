//! Patch 530. The hovered kit and the equipped kit are independent.
//! A preview can only update the panel still displaying the matching kit.
#![forbid(unsafe_code)]

use crate::{Id, slots::Slot};
use std::num::NonZeroU16;

pub const POSITIONS: usize = Slot::POCKETS.len();

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Index {
    First,
    Second,
    Third,
}

impl Index {
    pub fn parse(index: i32) -> Option<Self> {
        Some(match index {
            0 => Self::First,
            1 => Self::Second,
            2 => Self::Third,
            _ => return None,
        })
    }

    pub const fn argument(self) -> &'static str {
        match self {
            Self::First => "0",
            Self::Second => "1",
            Self::Third => "2",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Artefact {
    Own(NonZeroU16),
    Courier(NonZeroU16),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Contents {
    pockets: usize,
    containers: usize,
    artefacts: [Option<Artefact>; POSITIONS],
}

impl Contents {
    pub fn new(pockets: usize, containers: usize) -> Self {
        Self {
            pockets: pockets.min(POSITIONS),
            containers: containers.min(POSITIONS),
            artefacts: [None; POSITIONS],
        }
    }

    /// The game pads the answer with zeroes. A carried artefact is
    /// highlighted only when a container is available for it.
    pub fn with_artefacts(mut self, own: usize, ids: impl IntoIterator<Item = NonZeroU16>) -> Self {
        for (i, id) in ids.into_iter().take(self.containers).enumerate() {
            self.artefacts[i] = Some(if i < own {
                Artefact::Own(id)
            } else {
                Artefact::Courier(id)
            });
        }
        self
    }

    pub fn pockets(self) -> usize {
        self.pockets
    }
    pub fn containers(self) -> usize {
        self.containers
    }
}

/// Keep the item objects for the quick row alive, even between
/// collecting the original profile and receiving the game answer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Gear {
    pub occupied: [bool; Slot::BINDINGS.len()],
    pub pockets: [Option<Id>; POSITIONS],
    pub first_quick: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Position {
    Pocket(Option<Id>),
    Container(Option<Artefact>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Selection {
    pub index: Index,
    pub gear: Gear,
    pub contents: Contents,
}

impl Selection {
    /// Occupied pockets come first. The preliminary count can omit
    /// pockets added by worn gear, so never discard a real item.
    pub fn positions(&self) -> impl Iterator<Item = Position> {
        let items = self.gear.pockets.into_iter().flatten();
        let held = items.clone().count();
        let containers = self.contents.containers.min(POSITIONS - held);
        let pockets = self.contents.pockets.min(POSITIONS - containers).max(held);
        items
            .map(|id| Position::Pocket(Some(id)))
            .chain(std::iter::repeat_n(Position::Pocket(None), pockets - held))
            .chain(
                self.contents
                    .artefacts
                    .into_iter()
                    .take(containers)
                    .map(Position::Container),
            )
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Event {
    Show(Selection),
    Answer(Index, Contents),
    Hide,
    Inspect,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Ignore,
    Ask(Selection),
    UpdateQuickRow(Selection),
    Hidden,
    Inspect(Contents),
}

#[derive(Default)]
pub enum Preview {
    #[default]
    Hidden,
    Showing(Box<Selection>),
}

impl Preview {
    pub fn items(&self) -> impl Iterator<Item = Id> {
        let pockets = match self {
            Self::Hidden => [None; POSITIONS],
            Self::Showing(selection) => selection.gear.pockets,
        };
        pockets.into_iter().flatten()
    }

    pub fn dispatch(&mut self, event: Event) -> Action {
        match (self, event) {
            (state, Event::Show(selection)) => {
                *state = Self::Showing(Box::new(selection));
                Action::Ask(selection)
            }
            (state, Event::Hide) => {
                *state = Self::Hidden;
                Action::Hidden
            }
            (Self::Showing(selection), Event::Answer(index, contents))
                if selection.index == index && selection.contents != contents =>
            {
                selection.contents = contents;
                Action::UpdateQuickRow(**selection)
            }
            (Self::Showing(selection), Event::Inspect) => Action::Inspect(selection.contents),
            (_, Event::Answer(..) | Event::Inspect) => Action::Ignore,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn selected(index: Index) -> Selection {
        let mut pockets = [None; POSITIONS];
        pockets[3] = Some(Id(17));
        Selection {
            index,
            gear: Gear {
                occupied: [false; Slot::BINDINGS.len()],
                pockets,
                first_quick: 12,
            },
            contents: Contents::new(1, 0),
        }
    }

    #[test]
    fn only_a_changed_current_reply_redraws() {
        let mut state = Preview::default();
        let a = selected(Index::First);
        let b = selected(Index::Second);
        let reply = Contents::new(2, 2);
        assert_eq!(state.dispatch(Event::Show(a)), Action::Ask(a));
        assert_eq!(state.dispatch(Event::Show(b)), Action::Ask(b));
        assert_eq!(
            state.dispatch(Event::Answer(a.index, reply)),
            Action::Ignore
        );
        assert_eq!(
            state.dispatch(Event::Answer(b.index, reply)),
            Action::UpdateQuickRow(Selection {
                contents: reply,
                ..b
            })
        );
        assert_eq!(
            state.dispatch(Event::Answer(b.index, reply)),
            Action::Ignore
        );
        assert_eq!(state.items().collect::<Vec<_>>(), [Id(17)]);
        assert_eq!(state.dispatch(Event::Hide), Action::Hidden);
        assert_eq!(state.items().count(), 0);
        assert_eq!(
            state.dispatch(Event::Answer(b.index, b.contents)),
            Action::Ignore
        );
    }

    #[test]
    fn occupied_items_then_empty_pockets_then_containers_fit_one_row() {
        let mut kit = selected(Index::First);
        let a = NonZeroU16::new(760).unwrap();
        let b = NonZeroU16::new(759).unwrap();
        kit.contents = Contents::new(9, 3).with_artefacts(1, [a, b]);
        assert_eq!(
            kit.positions().collect::<Vec<_>>(),
            [
                Position::Pocket(Some(Id(17))),
                Position::Pocket(None),
                Position::Pocket(None),
                Position::Container(Some(Artefact::Own(a))),
                Position::Container(Some(Artefact::Courier(b))),
                Position::Container(None),
            ]
        );
        kit.contents = Contents::new(0, 7);
        assert_eq!(kit.positions().count(), POSITIONS);
        assert_eq!(kit.positions().next(), Some(Position::Pocket(Some(Id(17)))));
        for n in [-1, 3, 200] {
            assert!(Index::parse(n).is_none());
        }
    }
}
