//! The forms of a part set (the dictionary's `srp_module_sets`): a weapon
//! whose look is a choice of parts, one a slot, each choice an item of its
//! own. The set lists them as a mixed radix number: a form's index is the
//! sum of each slot's choice (0 none, n its nth part) times the product of
//! the earlier slots' choices' counts. The servers and the lobby's preview
//! read the same lists with this.

/// A set's slots by the number of parts each takes.
#[derive(Clone, Copy, Debug)]
pub struct Radix<'a>(pub &'a [usize]);

impl Radix<'_> {
    /// How many forms the set has: one a choice of every slot.
    pub fn forms(&self) -> Option<usize> {
        self.0.iter().try_fold(1usize, |forms, parts| forms.checked_mul(parts.checked_add(1)?))
    }

    fn stride(&self, axis: usize) -> Option<usize> {
        Radix(self.0.get(..axis)?).forms()
    }

    /// The choice of slot `axis` in the form at `index`.
    pub fn choice(&self, index: usize, axis: usize) -> Option<usize> {
        let choices = self.0.get(axis)?.checked_add(1)?;
        index.checked_div(self.stride(axis)?)?.checked_rem(choices)
    }

    /// The form at `index` with `choice` in slot `axis`.
    pub fn with(&self, index: usize, axis: usize, choice: usize) -> Option<usize> {
        if choice > *self.0.get(axis)? {
            return None;
        }
        let stride = self.stride(axis)?;
        let held = self.choice(index, axis)?;
        index.checked_sub(held.checked_mul(stride)?)?.checked_add(choice.checked_mul(stride)?)
    }
}
