use std::cmp::Ordering;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// So many digits a number of a mission may have, before and behind the point together: it is saved and loads as
/// it was. `serde_json` reads a number as its digits, a whole number, over a power of ten. An `f64` holds both
/// exactly up to 15 digits, so only the division rounds. With 16 the digits can be rounded too, and about 3
/// numbers in 100 load as their neighbour.
pub const MOST_DIGITS: usize = 15;

/// A time, as the files give it.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Seconds(pub f64);

impl Seconds {
    /// The files hold no time below zero, and one that is too long to be reckoned never comes.
    pub fn duration(self) -> Duration {
        Duration::try_from_secs_f64(self.0).unwrap_or(Duration::MAX)
    }
}

impl Ord for Seconds {
    fn cmp(&self, other: &Seconds) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl PartialOrd for Seconds {
    fn partial_cmp(&self, other: &Seconds) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Seconds {
    fn eq(&self, other: &Seconds) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Seconds {}

/// A share of a whole in a hundred parts, as the files give it.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Percent(pub f64);

impl Percent {
    /// That share of a time.
    pub fn of(self, time: Duration) -> Duration {
        time.mul_f64((self.0 / 100.0).clamp(0.0, 1.0))
    }
}

/// A length, as the files give it.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Metres(pub f64);

/// A share of a whole, from 0 to 100.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Percent(pub f64);

impl Ord for Metres {
    fn cmp(&self, other: &Metres) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl PartialOrd for Metres {
    fn partial_cmp(&self, other: &Metres) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Metres {
    fn eq(&self, other: &Metres) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Metres {}

/// A turn, as the files give it.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Degrees(pub f64);

/// A value between the two, both of them among it, is drawn each time it is used. `low <= high`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Span {
    pub low: f64,
    pub high: f64,
}

#[cfg(test)]
mod tests {
    use super::{MOST_DIGITS, Seconds};

    fn loads_as_it_was(written: &str) -> bool {
        let number: f64 = written.parse().unwrap();
        let saved = serde_json::to_string(&Seconds(number)).unwrap();
        serde_json::from_str(&saved).ok() == Some(Seconds(number))
    }

    #[test]
    fn a_number_with_the_most_digits_loads_as_it_was_saved() {
        // Each step goes over about 0.618 of all numbers of so many digits: they come from everywhere.
        const STEP: u64 = 618_033_988_749_891;
        let all = 10u64.pow(u32::try_from(MOST_DIGITS).unwrap());
        let mut digits = 0;
        for point in 1..=MOST_DIGITS {
            for _ in 0..2_000 {
                digits = (digits + STEP) % all;
                let number = format!("{digits:0MOST_DIGITS$}");
                let (whole, decimals) = number.split_at(point);
                let written = format!("{whole}.{decimals}");
                assert!(loads_as_it_was(&written), "{written}");
            }
        }
    }
}
