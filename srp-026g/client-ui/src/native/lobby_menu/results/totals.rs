//! What a match gave in all: the last row of its score, and its line in
//! History.
use super::message::{Bonus, ByKit, Report, Spent};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Totals {
    pub experience: i64,
    pub reputation: i64,
    pub silver: i64,
}

fn sum(by_kit: ByKit) -> i64 {
    by_kit.into_iter().map(i64::from).sum()
}

impl Totals {
    /// The match's own rows give nothing or more. What the kits `spent` on it
    /// is below zero.
    pub fn of<'a>(report: &Report, spent: impl IntoIterator<Item = &'a Spent>) -> Self {
        let earned = |rows: i64, bonus: Bonus| rows.max(0) + sum(bonus.gear) + sum(bonus.daily);
        let rows = |of: fn(&super::message::Component) -> ByKit| -> i64 {
            report.components.iter().map(of).map(sum).sum()
        };
        let spent: i64 = spent.into_iter().map(|spent| i64::from(spent.silver)).sum();
        Self {
            experience: earned(rows(|row| row.experience), report.experience),
            reputation: earned(rows(|row| row.reputation), report.reputation)
                + i64::from(report.mission_reputation.0),
            silver: earned(rows(|row| row.silver), report.silver)
                + i64::from(report.mission_silver.0)
                + spent,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::ids::tests::dict;
    use super::super::message::tests::read_report;
    use super::*;

    #[test]
    fn a_match_gives_its_rows_the_missions_and_the_bonuses_less_what_it_cost() {
        let report = read_report();
        let cost = |silver| Spent {
            dict: dict(369),
            silver,
        };
        // A row of 700, 70 and -7, a mission's 500 silver, and 3 for the
        // gear and for the day of each.
        let gave = Totals {
            experience: 76,
            reputation: 6,
            silver: 1206,
        };
        assert_eq!(Totals::of(&report, []), gave);
        let paid = Totals {
            silver: 1086,
            ..gave
        };
        assert_eq!(Totals::of(&report, &[cost(-100), cost(-20)]), paid);
    }
}
