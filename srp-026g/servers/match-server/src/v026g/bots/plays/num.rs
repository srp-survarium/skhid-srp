//! A play's numbers, each a constant of the play (`roam::n::FRESH_S`): a misspelt number, or one that no play has, does not
//! compile. Each play writes its own with [`numbers!`].

use super::PlayKind;

/// One number of a play: whose it is, its name in the tuning's JSON, and the value it has where the tuning names none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Num {
    kind: PlayKind,
    name: &'static str,
    default: f32,
}

impl Num {
    /// For [`numbers!`] alone.
    pub(super) const fn new(kind: PlayKind, name: &'static str, default: f32) -> Self {
        Self { kind, name, default }
    }

    pub(crate) const fn kind(self) -> PlayKind {
        self.kind
    }

    pub(crate) const fn name(self) -> &'static str {
        self.name
    }

    pub(crate) const fn default_value(self) -> f32 {
        self.default
    }
}

/// The number of `kind` by its name in the tuning's JSON, for a name that comes at run time (a tuning file, a bench setting).
pub(crate) fn named(kind: PlayKind, name: &str) -> Option<Num> {
    super::numbers(kind).iter().copied().find(|number| number.name == name)
}

/// A constant's name as the tuning's JSON spells it: `FRESH_S` is `fresh_s`.
pub(super) const fn json_name<const N: usize>(constant: &str) -> [u8; N] {
    let text = constant.as_bytes();
    let mut name = [0; N];
    let mut i = 0;
    while i < N {
        name[i] = text[i].to_ascii_lowercase();
        i += 1;
    }
    name
}

/// A play's numbers, written once: `numbers! { Roam { /// What it is. \n FRESH_S = 60.0, .. } }` makes a constant of each in the
/// play's module `n`, and `NUMBERS`, the list of them all in the order they stand.
macro_rules! numbers {
    ($(#[$table:meta])* $kind:ident { $($(#[$doc:meta])* $number:ident = $default:literal,)+ }) => {
        /// The play's numbers, a constant each.
        pub(crate) mod n {
            use $crate::v026g::bots::plays::PlayKind;
            use $crate::v026g::bots::plays::num::{Num, json_name};

            $(
                $(#[$doc])*
                pub(crate) const $number: Num = {
                    const NAME: [u8; stringify!($number).len()] = json_name(stringify!($number));
                    match std::str::from_utf8(&NAME) {
                        Ok(name) => Num::new(PlayKind::$kind, name, $default),
                        Err(_) => panic!("a number's name is ASCII"),
                    }
                };
            )+
        }

        $(#[$table])*
        pub(super) const NUMBERS: &[$crate::v026g::bots::plays::Num] = &[$(n::$number),+];
    };
}
pub(super) use numbers;

#[cfg(test)]
mod tests {
    use super::*;

    /// Each play's table holds numbers of its own, no name twice, and the text look-up finds each by its JSON name only.
    #[test]
    fn a_plays_numbers_are_its_own_and_are_found_by_name() {
        for kind in PlayKind::ALL {
            for (i, number) in super::super::numbers(kind).iter().enumerate() {
                assert_eq!(number.kind(), kind, "{number:?}");
                assert_eq!(named(kind, number.name()), Some(*number), "{i}: {number:?}");
                assert_eq!(named(kind, &number.name().to_uppercase()), None, "{number:?}");
            }
        }
        assert_eq!(super::super::roam::n::FRESH_S.name(), "fresh_s");
        assert_eq!(named(PlayKind::Hunt, "fresh_s"), None, "another play's");
    }
}
