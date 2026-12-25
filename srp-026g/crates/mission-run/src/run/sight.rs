//! How a thing is shown to the players: as its line says, or as a step has revealed it since.

use mission::words::{RevealHow, ShownHow};
use mission::things::Find;
use mission::{Drawn, Metres, Name};

use super::Run;
use super::round::Playing;

/// What the maps and the world tell of where a thing is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sight {
    /// A pin on it.
    Exact,
    /// A circle to search in, of this radius.
    Area(Metres),
    Hidden,
    /// Its line says nothing: only a pin that the goal or a step sets on it shows it.
    Unsaid,
}

/// What a step has revealed of a thing. A width is kept in whole centimetres.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Revealed {
    Exact,
    Area { centimetres: u32 },
}

/// What the line of a thing that is carried or found says of how it is shown, and the width of its circle. A stash,
/// and a document or a key whose line says nothing of it, is hidden.
fn as_written(mission: &Drawn, thing: &Name) -> (Option<ShownHow>, Option<Metres>) {
    let found = || mission.finds.get(thing).and_then(Find::named);
    match mission.carried.get(thing) {
        Some(carried) => (carried.shown, carried.within),
        None => found().map_or((Some(ShownHow::Hidden), None), |named| {
            (Some(named.shown.unwrap_or(ShownHow::Hidden)), named.within)
        }),
    }
}

impl Run {
    /// A thing that is carried or found, as it is shown now.
    pub fn sight(&self, thing: &Name) -> Sight {
        let (written, within) = as_written(&self.mission, thing);
        match (self.state.revealed.get(thing), written) {
            (Some(Revealed::Exact), _) | (_, Some(ShownHow::Exact)) => Sight::Exact,
            (Some(&Revealed::Area { centimetres }), _) => Sight::Area(Metres(f64::from(centimetres) / 100.0)),
            (None, Some(ShownHow::Area)) => {
                Sight::Area(within.expect("a thing that is shown as an area has a width"))
            }
            (None, Some(ShownHow::Hidden)) => Sight::Hidden,
            (None, None) => Sight::Unsaid,
        }
    }
}

impl Playing<'_> {
    /// A step has revealed the thing.
    pub(super) fn reveal(&mut self, thing: &Name, how: RevealHow, within: Option<Metres>) {
        let revealed = match how {
            RevealHow::Exact => Revealed::Exact,
            RevealHow::Area => {
                let own = || as_written(&self.mission, thing).1;
                let Metres(within) = within.or_else(own).expect("a circle that is revealed has a width");
                Revealed::Area { centimetres: (within * 100.0).round() as u32 }
            }
        };
        // What is known exactly stays so.
        if self.state.revealed.get(thing) != Some(&Revealed::Exact) {
            self.state.revealed.insert(thing.clone(), revealed);
        }
    }
}
