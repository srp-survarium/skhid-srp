//! Arms Race (mode 20, "FFA: Arms Race"): the mode's rule, apart from the game
//! (`docs/notes/arms-race.md`). The rule is the one file `rule.rs`, which srp-validate compiles in
//! by path (`srp_validate::arms_race_rule`); this crate holds its tests.

#![no_std]
#![forbid(unsafe_code)]

mod rule;

pub use rule::*;

#[cfg(test)]
mod tests;
