//! What is left of a man's health while he is out of the match.

/// How many pools a man's health has.
pub const POOLS: usize = 8;

/// What each pool of a living man has left, in 255ths of the most it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Health([u8; POOLS]);

impl Health {
    /// By the shares left, 0 to 1. A pool that is not empty never counts as empty. None: nothing is left in any, which no living
    /// man has.
    pub fn of(shares: [f32; POOLS]) -> Option<Health> {
        let parts = shares.map(|share| {
            let part = share.clamp(0.0, 1.0) * 255.0;
            let whole = part as u8;
            if f32::from(whole) < part { whole + 1 } else { whole }
        });
        Health::decode(parts)
    }

    /// The share left in each pool.
    pub fn shares(self) -> [f32; POOLS] {
        self.0.map(|part| f32::from(part) / 255.0)
    }

    pub(crate) fn decode(parts: [u8; POOLS]) -> Option<Health> {
        parts.iter().any(|&part| part != 0).then_some(Health(parts))
    }

    pub(crate) fn encode(self) -> [u8; POOLS] {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pool_with_the_least_left_is_not_empty_and_a_full_one_is_full() {
        let shares = [1.0, 0.0, f32::MIN_POSITIVE, 0.5, 1.5, -1.0, f32::NAN, 254.5 / 255.0];
        let health = Health::of(shares).unwrap();
        assert_eq!(health.encode(), [255, 0, 1, 128, 255, 0, 0, 255]);
        assert_eq!(health.shares()[..3], [1.0, 0.0, 1.0 / 255.0]);
        // what he comes back with is what he leaves with again
        assert_eq!(Health::of(health.shares()), Some(health));
        assert_eq!(Health::of([0.0; POOLS]), None);
    }

    #[test]
    fn every_part_is_kept_through_its_share() {
        for part in 1..=u8::MAX {
            let health = Health::decode([part; POOLS]).unwrap();
            assert_eq!(Health::of(health.shares()), Some(health), "{part}");
        }
    }
}
