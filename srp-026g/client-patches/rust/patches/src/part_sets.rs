//! The dictionary's part sets (`srp_module_sets`; the server's
//! `survarium::v026g::dictionary::PartSet`): a weapon whose look is a choice
//! of parts, one a slot of the Attachments window (7 to 13), each choice an
//! item of its own, a form. The lobby's preview (patch 48's apply,
//! `weapon_kit::model_after`) and its warm models (`lobby_dress`) change a
//! form into another by them, as srp's attach and detach do; the dictionary
//! cook reads them once (`vostok::part_sets`).

#![forbid(unsafe_code)]

use weapon_modules::forms::Radix;

/// The sets, slots, parts a slot and forms a set the game keeps, at most:
/// past them a set is left out with a line (`vostok::part_sets`).
pub const MAX_SETS: usize = 40;
pub const MAX_SLOTS: usize = 6;
pub const MAX_SLOT_PARTS: usize = 6;
pub const MAX_FORMS: usize = 64;

/// One slot of a set: the window's slot and its parts, the first `count`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetSlot {
    pub slot: u8,
    parts: [u16; MAX_SLOT_PARTS],
    count: usize,
}

impl SetSlot {
    /// None for no part or more than [`MAX_SLOT_PARTS`].
    pub fn new(slot: u8, parts: impl IntoIterator<Item = u16>) -> Option<SetSlot> {
        let mut out = SetSlot { slot, parts: [0; MAX_SLOT_PARTS], count: 0 };
        for part in parts {
            *out.parts.get_mut(out.count)? = part;
            out.count += 1;
        }
        (out.count > 0).then_some(out)
    }

    pub fn parts(&self) -> &[u16] {
        &self.parts[..self.count]
    }
}

/// A set: its slots and its forms in mixed radix order (`weapon_modules::forms`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Set {
    slots: [Option<SetSlot>; MAX_SLOTS],
    forms: [u16; MAX_FORMS],
    form_count: usize,
}

/// Why a set of the dictionary is left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadSet {
    /// No slot, or more slots or forms than the game keeps.
    Size,
    /// Not one form a choice of every slot.
    Forms,
}

impl Set {
    pub fn new(slots: impl IntoIterator<Item = SetSlot>, forms: impl IntoIterator<Item = u16>) -> Result<Set, BadSet> {
        let mut set = Set { slots: [None; MAX_SLOTS], forms: [0; MAX_FORMS], form_count: 0 };
        let mut places = set.slots.iter_mut();
        for slot in slots {
            *places.next().ok_or(BadSet::Size)? = Some(slot);
        }
        for form in forms {
            *set.forms.get_mut(set.form_count).ok_or(BadSet::Size)? = form;
            set.form_count += 1;
        }
        let (counts, axes) = set.counts();
        match Radix(&counts[..axes]).forms() {
            _ if axes == 0 => Err(BadSet::Size),
            Some(forms) if forms == set.form_count => Ok(set),
            _ => Err(BadSet::Forms),
        }
    }

    fn slots(&self) -> impl Iterator<Item = &SetSlot> {
        self.slots.iter().flatten()
    }

    fn counts(&self) -> ([usize; MAX_SLOTS], usize) {
        let mut counts = [0; MAX_SLOTS];
        let mut axes = 0;
        for (count, slot) in counts.iter_mut().zip(self.slots()) {
            *count = slot.count;
            axes += 1;
        }
        (counts, axes)
    }

    fn forms(&self) -> &[u16] {
        &self.forms[..self.form_count]
    }

    /// Every part's change of `form`: the form with it, and the form it
    /// leaves when taken off (`form` itself when another stands there).
    fn fits(&self, form: u16) -> impl Iterator<Item = Fit> + '_ {
        let index = self.forms().iter().position(|&id| id == form);
        let (counts, axes) = self.counts();
        let at = move |index: Option<usize>| index.and_then(|index| self.forms().get(index).copied());
        self.slots().enumerate().flat_map(move |(axis, slot)| {
            slot.parts().iter().enumerate().filter_map(move |(n, &part)| {
                let (radix, index) = (Radix(&counts[..axes]), index?);
                let off = if radix.choice(index, axis)? == n + 1 { at(radix.with(index, axis, 0))? } else { form };
                Some(Fit { part, slot: slot.slot, on: at(radix.with(index, axis, n + 1))?, off })
            })
        })
    }

    /// Every form one slot's choice away from `form`.
    fn neighbours(&self, form: u16) -> impl Iterator<Item = u16> + '_ {
        let index = self.forms().iter().position(|&id| id == form);
        let (counts, axes) = self.counts();
        self.slots().enumerate().flat_map(move |(axis, slot)| {
            (0..=slot.count).filter_map(move |choice| {
                let (radix, index) = (Radix(&counts[..axes]), index?);
                (radix.choice(index, axis)? != choice).then_some(())?;
                self.forms().get(radix.with(index, axis, choice)?).copied()
            })
        })
    }
}

/// A part going on or coming off one form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fit {
    pub part: u16,
    pub slot: u8,
    pub on: u16,
    pub off: u16,
}

/// The sets the dictionary gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sets {
    sets: [Option<Set>; MAX_SETS],
}

impl Sets {
    pub const NONE: Sets = Sets { sets: [None; MAX_SETS] };

    /// False when there is no room for `set`.
    pub fn push(&mut self, set: Set) -> bool {
        match self.sets.iter_mut().find(|place| place.is_none()) {
            Some(place) => {
                *place = Some(set);
                true
            }
            None => false,
        }
    }

    fn of(&self, form: u16) -> Option<&Set> {
        self.sets.iter().flatten().find(|set| set.forms().contains(&form))
    }

    /// Every part's change of `form`, a form of a set (none for any other item).
    pub fn fits(&self, form: u16) -> impl Iterator<Item = Fit> + '_ {
        self.of(form).into_iter().flat_map(move |set| set.fits(form))
    }

    /// Every form one slot's choice away from `form`.
    pub fn neighbours(&self, form: u16) -> impl Iterator<Item = u16> + '_ {
        self.of(form).into_iter().flat_map(move |set| set.neighbours(form))
    }

    /// The base of the set `form` is a form of, else `form` itself: the gun it is.
    pub fn base_of(&self, form: u16) -> u16 {
        self.of(form).map_or(form, |set| set.forms()[0])
    }

    /// Every form but a set's base, with its set's base: what a form takes of its base where the
    /// dictionary gives it nothing of its own (its first-person view, `vostok::weapon_view`).
    pub fn bases(&self) -> impl Iterator<Item = (u16, u16)> + '_ {
        self.sets.iter().flatten().flat_map(|set| {
            let base = set.forms()[0];
            set.forms()[1..].iter().map(move |&form| (form, base))
        })
    }
}

/// The AK-74's set (its four parts of one choice each) and the RPD's bipod, as the dictionary has
/// them: for the tests of the preview and the lobby dress.
#[cfg(test)]
pub fn stk2_and_rpd() -> Sets {
    let mut sets = Sets::NONE;
    let ak = [(7, 2682), (8, 2683), (9, 2685), (10, 2686)].map(|(slot, part)| SetSlot::new(slot, [part]).unwrap());
    assert!(sets.push(Set::new(ak, (2296..=2299).chain(2301..=2312)).unwrap()));
    assert!(sets.push(Set::new([SetSlot::new(9, [2684]).unwrap()], [77, 2300]).unwrap()));
    sets
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A forend of two choices and a handle of one: six forms (the server's
    /// dictionary test has the same set).
    fn sets() -> Sets {
        let mut sets = Sets::NONE;
        let slots = [SetSlot::new(11, [10, 11]).unwrap(), SetSlot::new(13, [20]).unwrap()];
        assert!(sets.push(Set::new(slots, [1, 101, 102, 103, 104, 105]).unwrap()));
        sets
    }

    #[test]
    fn a_part_goes_on_and_off_one_slot() {
        let sets = sets();
        let fits: std::vec::Vec<_> = sets.fits(104).collect();
        assert_eq!(
            fits,
            [
                Fit { part: 10, slot: 11, on: 104, off: 103 },
                Fit { part: 11, slot: 11, on: 105, off: 104 },
                Fit { part: 20, slot: 13, on: 104, off: 101 },
            ]
        );
        assert_eq!(sets.neighbours(104).collect::<std::vec::Vec<_>>(), [103, 105, 101]);
        assert_eq!(sets.fits(7).count(), 0);
        assert_eq!(sets.bases().collect::<std::vec::Vec<_>>(), [(101, 1), (102, 1), (103, 1), (104, 1), (105, 1)]);
        assert_eq!((sets.base_of(104), sets.base_of(1), sets.base_of(7)), (1, 1, 7));
    }

    #[test]
    fn a_set_of_other_counts_is_refused() {
        let slot = || SetSlot::new(7, [2682]).unwrap();
        assert_eq!(Set::new([slot()], [2296]), Err(BadSet::Forms));
        assert_eq!(Set::new([], [2296]), Err(BadSet::Size));
        assert!(SetSlot::new(7, []).is_none() && SetSlot::new(7, [1; MAX_SLOT_PARTS + 1]).is_none());
    }
}
