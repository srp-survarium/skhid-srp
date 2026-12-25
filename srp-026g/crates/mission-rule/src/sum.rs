//! How the match server reads a sum that the games only add to, past its largest number round to zero.

/// A sum that has grown by more than this has gone back instead: the world is of a game that computed it anew.
const MOST_GROWTH: u16 = u16::MAX / 2;

/// How much `now` has grown beyond `heard`, which moves on to it. Nothing, and `heard` stays, for a sum that has gone
/// back: what the game then adds again is not counted twice.
pub fn grown(heard: &mut u16, now: u16) -> u16 {
    let grown = now.wrapping_sub(*heard);
    if grown > MOST_GROWTH {
        return 0;
    }
    *heard = now;
    grown
}

#[cfg(test)]
mod tests {
    use super::grown;

    #[test]
    fn a_sum_that_goes_back_counts_for_nothing_and_is_not_counted_twice() {
        let mut heard = 0;
        assert_eq!(grown(&mut heard, 30), 30);
        assert_eq!(grown(&mut heard, 10), 0);
        assert_eq!(grown(&mut heard, 35), 5);
        heard = u16::MAX - 1;
        assert_eq!(grown(&mut heard, 3), 5);
    }
}
