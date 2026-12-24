use serde::{Deserialize, Serialize};

/// So many digits a number of a mission may have, before and behind the point together: it is saved and loads as
/// it was. With one more it can load as its neighbour.
pub const MOST_DIGITS: usize = 15;

/// A time, as the files give it.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Seconds(pub f64);

/// A length, as the files give it.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Metres(pub f64);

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
        assert!(!loads_as_it_was("98.00110962959207"), "one digit more");
    }
}
