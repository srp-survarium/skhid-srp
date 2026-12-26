//! A motion's clip may have a twin for a man in bulky armour: the clip of the same stance and name with [`SUFFIX`]
//! behind it, where the plain one would sink his hand into his clothes. The twin lasts as long as the plain clip
//! and has its hand times, so it changes only how a man looks. Which clips have one is read from the list of the
//! motions' clips: a new twin is a row of it and no code.

use crate::{CLIPS, ClipSlot, ClipSlots};

/// The list of these clips, which the match server and the content read too.
const LIST: &str = include_str!("../../../scripts/motions/clips.tsv");
/// The clips of one stance that the game's list has room for: the slots of the crouched begin behind them.
const OF_A_STANCE: u8 = CLIPS / 2;
pub const SUFFIX: &str = "_bulky";

struct Row {
    slot: u8,
    stance: &'static str,
    name: &'static str,
}

/// The rows of `list`, each with its place: the rows of a stance have its places in their order.
fn rows(list: &'static str) -> impl Iterator<Item = Row> {
    let mut before = [0u8; 2];
    list.lines().filter(|line| !line.starts_with('#')).filter_map(move |line| {
        let mut words = line.split('\t');
        let (stance, name) = (words.next()?, words.next()?);
        let of = usize::from(stance == "crouch");
        let slot = u8::try_from(of).ok()? * OF_A_STANCE + before[of];
        before[of] += 1;
        Some(Row { slot, stance, name })
    })
}

/// The place of the clip `name` in the list.
pub(crate) fn named(name: &str) -> Option<ClipSlot> {
    rows(LIST).find(|row| row.name == name).and_then(|row| ClipSlot::new(row.slot))
}

fn twin_in(list: &'static str, plain: ClipSlot) -> Option<ClipSlot> {
    let of = rows(list).find(|row| row.slot == plain.get())?;
    let twin = rows(list).find(|row| row.stance == of.stance && row.name.strip_suffix(SUFFIX) == Some(of.name))?;
    ClipSlot::new(twin.slot)
}

/// The twin of the clip at `plain`; none if the list has none.
pub fn twin(plain: ClipSlot) -> Option<ClipSlot> {
    twin_in(LIST, plain)
}

/// All that men can be seen to play whose motions name `named`: those clips and their twins. Whoever knows a playing
/// clip for a motion's by its slot has to ask this set: in the named ones alone a man in bulky armour plays nothing.
pub(crate) fn with_twins(named: impl IntoIterator<Item = ClipSlot>) -> ClipSlots {
    named.into_iter().flat_map(|plain| [Some(plain), twin(plain)]).flatten().collect()
}

/// What a man was given to wear for the clip that he plays.
#[derive(Clone, Copy, Debug)]
pub struct Chosen {
    since: u32,
    plain: ClipSlot,
    worn: ClipSlot,
}

/// The clip that a man plays for `plain`, which began at `since`. It is chosen once, as the clip starts, and kept in
/// `kept` until another clip starts: clothes that change meanwhile change nothing. `bulky` is false for a torso
/// piece that nobody knows.
pub fn worn(kept: &mut Option<Chosen>, plain: ClipSlot, since: u32, bulky: impl FnOnce() -> bool) -> ClipSlot {
    match kept {
        Some(chosen) if chosen.since == since && chosen.plain == plain => chosen.worn,
        _ => {
            let worn = twin(plain).filter(|_| bulky()).unwrap_or(plain);
            *kept = Some(Chosen { since, plain, worn });
            worn
        }
    }
}

#[cfg(test)]
mod tests;
