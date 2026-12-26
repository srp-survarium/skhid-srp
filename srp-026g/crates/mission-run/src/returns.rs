//! Who returns for the dead: which of those who can still come sets out now, which never will, and when and where to
//! each goes, drawn so that no two matches and no two men go the same way.

#[cfg(test)]
mod tests;

use std::time::Duration;

use mission::Span;

/// How it stands with one who can return.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    /// Nobody has died for whom he would come.
    Unused,
    /// He has set out and is not in the match yet.
    Coming,
    /// He has come, or never will.
    Done,
}

/// What is to be done with those of one group who can return.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Due {
    pub sets_out: Vec<usize>,
    /// These never come.
    pub given_up: Vec<usize>,
}

/// `dead`: how many of those have died for whom these come. Once the group they come to has begun to fight, nobody sets
/// out, and nobody who is on his way arrives. `seats`: each man who can return, by his number, in the order in which
/// they go.
pub fn due(dead: usize, fight_began: bool, seats: &[(usize, Seat)]) -> Due {
    let of = |wanted: &[Seat]| seats.iter().filter(|(_, seat)| wanted.contains(seat)).map(|&(man, _)| man).collect::<Vec<_>>();
    if fight_began {
        return Due { sets_out: Vec::new(), given_up: of(&[Seat::Unused, Seat::Coming]) };
    }
    let gone = seats.len() - of(&[Seat::Unused]).len();
    let sets_out = of(&[Seat::Unused]).into_iter().take(dead.saturating_sub(gone)).collect();
    Due { sets_out, given_up: Vec::new() }
}

/// A number of this man's own in this match, for what chance decides of him.
pub fn draw(match_id: u32, man: usize) -> u64 {
    // SplitMix64's finishing steps: near numbers give far draws.
    let mut mixed = ((u64::from(match_id) << 32) | man as u64).wrapping_add(0x9e37_79b9_7f4a_7c15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    mixed ^ (mixed >> 31)
}

/// So long after a death the man with this draw sets out.
pub fn sets_out_after(after: Span, draw: u64) -> Duration {
    let share = (draw % 1000) as f64 / 999.0;
    let seconds = after.low + (after.high - after.low).max(0.0) * share;
    Duration::from_millis((seconds.max(0.0) * 1000.0) as u64)
}
