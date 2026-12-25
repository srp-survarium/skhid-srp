//! How long a player is given to read a line: what a match waits, and what the checker reckons with.

use std::time::Duration;

/// Hundredths of a second that a reader takes for a word.
const READING_A_WORD: usize = 35;
/// Words stay for so many seconds at the least and at the most.
const SHORTEST: usize = 2;
const LONGEST: usize = 7;

/// How long these words take to read, with no floor and no ceiling.
pub fn time_to_read(words: &str) -> Duration {
    let centiseconds = words.split_whitespace().count() * READING_A_WORD;
    Duration::from_millis(centiseconds as u64 * 10)
}

/// How many seconds these words stay.
pub fn reading_time(words: &str) -> u64 {
    let read = (words.split_whitespace().count() * READING_A_WORD).div_ceil(100);
    read.clamp(SHORTEST, LONGEST) as u64
}
