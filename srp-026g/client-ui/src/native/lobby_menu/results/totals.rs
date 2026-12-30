//! The table of what a match gave: silver, experience and reputation in
//! columns, a number a kit in each cell. Its last row is also the match's
//! line in History.
use super::message::{Report, Spent};
use ui_model::Reply;

/// A number for each kit that was played, in the order of `Report::kits`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct ByKit(pub(super) Vec<i32>);

impl ByKit {
    pub fn iter(&self) -> impl ExactSizeIterator<Item = i32> {
        self.0.iter().copied()
    }

    pub fn sum(&self) -> i64 {
        self.iter().map(i64::from).sum()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) struct Columns<T> {
    pub silver: T,
    pub experience: T,
    pub reputation: T,
}

impl<T> Columns<T> {
    pub(super) fn read<U>(&self, read: impl Fn(&T) -> Reply<U>) -> Reply<Columns<U>> {
        Ok(Columns {
            silver: read(&self.silver)?,
            experience: read(&self.experience)?,
            reputation: read(&self.reputation)?,
        })
    }
}

impl Columns<ByKit> {
    pub fn sums(&self) -> Totals {
        Totals {
            silver: self.silver.sum(),
            experience: self.experience.sum(),
            reputation: self.reputation.sum(),
        }
    }
}

/// Of all kits.
pub(crate) type Totals = Columns<i64>;

impl Totals {
    fn plus(self, more: Self) -> Self {
        Self {
            silver: self.silver + more.silver,
            experience: self.experience + more.experience,
            reputation: self.reputation + more.reputation,
        }
    }

    /// The match's own rows give nothing or more. What was `spent` on the
    /// kits after it is taken off.
    pub fn of<'a>(report: &Report, spent: impl IntoIterator<Item = &'a Spent>) -> Self {
        let rows = report.components.iter().map(|row| row.gave.sums());
        let rows = rows.fold(Self::default(), Self::plus);
        let earned = Self {
            silver: rows.silver.max(0),
            experience: rows.experience.max(0),
            reputation: rows.reputation.max(0),
        };
        let spent: i64 = spent.into_iter().map(|spent| i64::from(spent.cost.0)).sum();
        let bonuses = std::iter::once(&report.gear).chain(&report.daily);
        let more = Self {
            silver: i64::from(report.mission_silver.0) - spent,
            experience: 0,
            reputation: i64::from(report.mission_reputation.0),
        };
        bonuses
            .map(|bonus| bonus.gave.sums())
            .fold(earned.plus(more), Self::plus)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::ids::Silver;
    use super::super::super::ids::tests::dict;
    use super::super::message::tests::read_report;
    use super::*;

    #[test]
    fn a_match_gives_its_rows_the_missions_and_the_bonuses_less_what_it_cost() {
        let report = read_report();
        // Rows of 700, 70 and 7 less 14, which count for nothing; 500 silver
        // and 6 points of missions, and 6 of each for the gear.
        let gave = Totals {
            silver: 1206,
            experience: 76,
            reputation: 12,
        };
        assert_eq!(Totals::of(&report, []), gave);
        let cost = |cost| Spent {
            dict: dict(369),
            cost: Silver(cost),
        };
        let paid = Totals {
            silver: 1086,
            ..gave
        };
        assert_eq!(Totals::of(&report, &[cost(100), cost(20)]), paid);
    }
}
