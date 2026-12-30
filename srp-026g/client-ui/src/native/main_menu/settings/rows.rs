//! The game's own rows as the player has them.
//!
//! The game keeps two values of a row as well: the saved one, and the one
//! that waits for its `accept_changes`. It learns the second only from the
//! row's setter. So whenever a row shows another value than before, the
//! game's own word of a saved value aside, the setter is called with it.
#![forbid(unsafe_code)]
use super::super::{
    call::{Set, Taken, Took},
    scale::{Closed, Scale, Steps},
    stock::{self, About, Check, Choices, Described, Kind, List, Slider, Tab, Tick, Value},
};
use super::draft::Draft;
use ui_model::{Fault, Reply};

/// A row from the moment the movie loads.
enum Line<K: Kind> {
    /// The game has not said that it has this row.
    Unknown,
    /// Its caption and range are known, and not its value.
    Described(About<K>),
    Known(Known<K>),
}

pub struct Known<K: Kind> {
    pub about: About<K>,
    value: Draft<K::Value>,
}

impl<K: Kind> Known<K> {
    /// The value the control stands at. A saved place can be past a list
    /// that was just replaced by a shorter one.
    pub fn shown(&self) -> K::Value {
        self.about.kind.hold(*self.value.shown())
    }

    pub fn saved(&self) -> K::Value {
        self.about.kind.hold(*self.value.saved())
    }
}

impl<K: Kind> Line<K> {
    fn known(&self) -> Option<&Known<K>> {
        match self {
            Self::Known(known) => Some(known),
            Self::Unknown | Self::Described(_) => None,
        }
    }

    fn known_mut(&mut self) -> Reply<&mut Known<K>> {
        match self {
            Self::Known(known) => Ok(known),
            Self::Unknown | Self::Described(_) => Err(Fault::Target),
        }
    }

    fn describe(&mut self, about: About<K>) {
        *self = match std::mem::replace(self, Self::Unknown) {
            Self::Unknown | Self::Described(_) => Self::Described(about),
            Self::Known(known) => Self::Known(Known { about, ..known }),
        };
    }

    /// Returns the value to call the setter with, where the game may hold a
    /// change that this answer has undone: the player picked again while
    /// the answer to Apply or Cancel was on its way.
    fn saved(&mut self, value: K::Value) -> Reply<Option<K::Value>> {
        match std::mem::replace(self, Self::Unknown) {
            Self::Unknown => Err(Fault::Target),
            Self::Described(about) => {
                let value = Draft::new(value);
                *self = Self::Known(Known { about, value });
                Ok(None)
            }
            Self::Known(mut known) => {
                let picked = known.value.changed().then(|| known.shown());
                known.value.told(value);
                let shown = known.shown();
                *self = Self::Known(known);
                Ok(picked.filter(|&pick| pick != shown).map(|_| shown))
            }
        }
    }

    /// Returns the value to call the setter with, or `None` when the row
    /// stands there already.
    fn pick(&mut self, value: K::Value) -> Reply<Option<K::Value>> {
        let known = self.known_mut()?;
        let value = known.about.kind.hold(value);
        if *known.value.shown() == value {
            return Ok(None);
        }
        known.value.pick(value);
        Ok(Some(value))
    }

    fn took(&mut self, Taken { asked, took }: Taken<K::Value>) -> Reply<()> {
        let known = self.known_mut()?;
        // Another pick since then has its own answer to come.
        if *known.value.shown() == asked {
            known.value.pick(took);
        }
        Ok(())
    }
}

/// What a page does with its rows without looking at their kind.
trait Waiting {
    fn changed(&self) -> bool;
    fn accept(&mut self);
    fn cancel(&mut self);
}

impl<K: Kind> Waiting for Line<K> {
    fn changed(&self) -> bool {
        self.known().is_some_and(|known| known.value.changed())
    }

    fn accept(&mut self) {
        if let Self::Known(known) = self {
            known.value.apply();
        }
    }

    fn cancel(&mut self) {
        if let Self::Known(known) = self {
            known.value.cancel();
        }
    }
}

pub struct Rows {
    checks: [Line<Tick>; Check::ALL.len()],
    lists: [Line<Choices>; List::ALL.len()],
    sliders: [Line<Scale>; Slider::ALL.len()],
}

impl Rows {
    pub fn new() -> Self {
        Self {
            checks: std::array::from_fn(|_| Line::Unknown),
            lists: std::array::from_fn(|_| Line::Unknown),
            sliders: std::array::from_fn(|_| Line::Unknown),
        }
    }

    pub fn check(&self, row: Check) -> Option<&Known<Tick>> {
        self.checks[row as usize].known()
    }

    pub fn list(&self, row: List) -> Option<&Known<Choices>> {
        self.lists[row as usize].known()
    }

    pub fn slider(&self, row: Slider) -> Option<&Known<Scale>> {
        self.sliders[row as usize].known()
    }

    pub fn describe(&mut self, rows: Vec<Described>) {
        for row in rows {
            match row {
                Described::Check(row, about) => self.checks[row as usize].describe(about),
                Described::List(row, about) => self.lists[row as usize].describe(about),
                Described::Slider(row, about) => self.sliders[row as usize].describe(about),
            }
        }
    }

    /// Whether the game has said what is on this page.
    pub fn described(&self, tab: Tab) -> bool {
        tab.rows().iter().all(|&row| match row {
            stock::Row::Check(row) => !matches!(self.checks[row as usize], Line::Unknown),
            stock::Row::List(row) => !matches!(self.lists[row as usize], Line::Unknown),
            stock::Row::Slider(row) => !matches!(self.sliders[row as usize], Line::Unknown),
        })
    }

    /// Returns the value the row's setter is to be called with, if any.
    pub fn saved(&mut self, value: Value) -> Reply<Option<Value>> {
        Ok(match value {
            Value::Check(row, on) => {
                let undone = self.checks[row as usize].saved(on)?;
                undone.map(|on| Value::Check(row, on))
            }
            Value::List(row, place) => {
                let undone = self.lists[row as usize].saved(place)?;
                undone.map(|place| Value::List(row, place))
            }
            Value::Slider(row, steps) => {
                let undone = self.sliders[row as usize].saved(steps)?;
                undone.map(|steps| Value::Slider(row, steps))
            }
        })
    }

    /// The player's pick, or a row the game itself moved. Returns the value
    /// the row then stands at, if it is another one.
    pub fn pick(&mut self, value: Value) -> Reply<Option<Value>> {
        Ok(match value {
            Value::Check(row, on) => {
                let moved = self.checks[row as usize].pick(on)?;
                moved.map(|on| Value::Check(row, on))
            }
            Value::List(row, place) => {
                let moved = self.lists[row as usize].pick(place)?;
                moved.map(|place| Value::List(row, place))
            }
            Value::Slider(row, steps) => {
                let moved = self.sliders[row as usize].pick(steps)?;
                moved.map(|steps| Value::Slider(row, steps))
            }
        })
    }

    /// The call that gives the game a row's value.
    pub fn set(&self, value: Value) -> Option<Set> {
        let setter = match value {
            Value::Check(row, _) => self.check(row)?.about.setter,
            Value::List(row, _) => self.list(row)?.about.setter,
            Value::Slider(row, _) => self.slider(row)?.about.setter,
        };
        Set::new(setter, value)
    }

    pub fn took(&mut self, answer: Took) -> Reply<()> {
        match answer {
            Took::Check(row, taken) => self.checks[row as usize].took(taken),
            Took::List(row, taken) => self.lists[row as usize].took(taken),
            Took::Slider(row, taken) => self.sliders[row as usize].took(taken),
        }
    }

    pub fn resolutions(&mut self, choices: Vec<String>) -> Reply<()> {
        let row = self.lists[List::Resolution as usize].known_mut()?;
        row.about.kind = Choices(choices);
        Ok(())
    }

    pub fn changed(&self) -> bool {
        self.checks.iter().any(Waiting::changed)
            || self.lists.iter().any(Waiting::changed)
            || self.sliders.iter().any(Waiting::changed)
    }

    fn page(&mut self, tab: Tab, each: fn(&mut dyn Waiting)) {
        for row in tab.rows() {
            match *row {
                stock::Row::Check(row) => each(&mut self.checks[row as usize]),
                stock::Row::List(row) => each(&mut self.lists[row as usize]),
                stock::Row::Slider(row) => each(&mut self.sliders[row as usize]),
            }
        }
    }

    /// The game saves the page's values as they stand.
    pub fn accept(&mut self, tab: Tab) {
        self.page(tab, |row| row.accept());
    }

    /// The game goes back to the page's saved values.
    pub fn cancel(&mut self, tab: Tab) {
        self.page(tab, |row| row.cancel());
    }
}

/// The looking up and down that belongs to a sensitivity while it is
/// locked: 9 / 16 of it, at every window.
pub fn vertical_of(mouse: &Known<Scale>) -> Steps {
    let scale = mouse.about.kind;
    scale.nearest(scale.units(mouse.shown()) * 0.5625)
}
