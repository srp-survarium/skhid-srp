//! Where the things of a mission are that are carried, and what the story hears as one changes hands.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use mission::Name;
use mission::map::Position;
use mission::story::Happening;

/// Where a thing is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ThingAt {
    /// The match has not laid it out yet.
    #[default]
    Nowhere,
    Ground(Position),
    /// In the hands of whoever has this place of the match.
    Hands(usize),
    /// Put down for good, by whoever had this place.
    Delivered { at: Position, by: usize },
}

/// Every one of a mission's, by its name.
pub type Things = BTreeMap<Name, ThingAt>;

impl ThingAt {
    /// The place in the match of whoever carries it.
    pub fn carrier(self) -> Option<usize> {
        match self {
            ThingAt::Hands(place) => Some(place),
            ThingAt::Nowhere | ThingAt::Ground(_) | ThingAt::Delivered { .. } => None,
        }
    }

    /// Where it lies, if nobody has it in his hands.
    pub fn lies(self) -> Option<Position> {
        match self {
            ThingAt::Ground(at) | ThingAt::Delivered { at, .. } => Some(at),
            ThingAt::Nowhere | ThingAt::Hands(_) => None,
        }
    }
}

/// What has come of these things since they were as `before`.
pub(super) fn changes<'a>(before: &'a Things, now: &'a Things) -> impl Iterator<Item = Happening> + 'a {
    now.iter().filter_map(|(name, &is)| {
        let was = before.get(name).copied().unwrap_or_default();
        change(name.clone(), was, is)
    })
}

fn change(thing: Name, was: ThingAt, is: ThingAt) -> Option<Happening> {
    match is {
        ThingAt::Hands(_) => (is != was).then_some(Happening::Taken { thing, by: None }),
        ThingAt::Ground(_) => was.carrier().map(|_| Happening::Dropped(thing)),
        ThingAt::Delivered { .. } => {
            let is_new = !matches!(was, ThingAt::Delivered { .. });
            is_new.then_some(Happening::Delivered { thing, by: None })
        }
        ThingAt::Nowhere => None,
    }
}
