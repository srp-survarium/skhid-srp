//! The right elbow of a calm man, by his gun (docs/notes/calm_walk.md), and how far a hand is on its way to a calm
//! place, which weighs both elbows.
//!
//! The clips are shared by all long guns and put the right elbow where it is clear of the AK-74N. Another gun's
//! stock may stand where that arm's sleeve goes: its row turns the elbow about the line from shoulder to hand, which
//! moves neither, so the gun stays in the hand.

use weapon_modules::DictId;

/// Degrees by which a long gun's right elbow is turned from where the clip has it: a gun without a row here is not
/// turned. The sense is that of [`crate::arm::Arm::elbow_turned`].
const RIGHT_ELBOW: &[(u16, f32)] = &[
    // the SV-98, measured on the calm stand, not yet seen in a game: this eases the open stock out of the sleeve
    // by part only, since further round a bulky man's forearm goes into his chest
    (149, -10.0),
    // rem_870
    (15, 45.0),
    // svd
    (63, -30.0),
    // vss
    (308, -30.0),
    // vz58
    (2213, -20.0),
    // kriss_vector
    (2223, -10.0),
];

pub fn right_elbow(gun: DictId) -> f32 {
    RIGHT_ELBOW.iter().find(|row| row.0 == gun.get()).map_or(0.0, |row| row.1)
}

/// The angle (radians) to turn the right elbow by, in a figure that is drawn: none where nothing is to be written.
/// `share` is how far his right hand is at its calm place; `own_eyes`, that the picture is drawn out of his.
pub fn right_turn(mission: bool, own_eyes: bool, gun: DictId, share: f32) -> Option<f32> {
    let angle = share * right_elbow(gun).to_radians();
    (mission && !own_eyes && angle != 0.0).then_some(angle)
}

/// A hand, or its fingers, on the way that the game takes from one place to another.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    /// Whether the place that it goes to is the calm one.
    pub to_calm: bool,
    /// The same of the one that it left.
    pub from_calm: bool,
    /// When it is there (the world's ms), and how long the whole way takes.
    pub end: u32,
    pub length: u32,
}

impl Way {
    /// How far it is at the calm place at `now`: 0 at another one, 1 there, between them on its way. The game moves a
    /// hand by a logistic curve (0x393A80); this smooth step is never more than 0.12 from it.
    pub fn calm_share(self, now: u32) -> f32 {
        let left = self.end.saturating_sub(now) as f32 / self.length.max(1) as f32;
        let gone = 1.0 - left.min(1.0);
        let gone = gone * gone * (3.0 - 2.0 * gone);
        match (self.to_calm, self.from_calm) {
            (true, true) => 1.0,
            (true, false) => gone,
            (false, true) => 1.0 - gone,
            (false, false) => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Hold, LONG_GUNS};

    fn gun(id: u16) -> DictId {
        DictId::new(id).expect("an id")
    }

    #[test]
    fn only_a_row_of_a_long_gun_is_turned() {
        for &(id, degrees) in RIGHT_ELBOW {
            assert!(degrees.abs() <= 45.0, "{id}");
            assert!(LONG_GUNS.iter().any(|row| row.guns.contains(&id)) && Hold::of(gun(id)).is_some(), "{id}");
        }
    }

    #[test]
    fn nothing_is_written_without_an_angle_a_mission_or_a_figure_seen_from_outside() {
        let (sv98, ak74n) = (gun(149), gun(14));
        assert_eq!(right_turn(true, false, sv98, 1.0), Some(right_elbow(sv98).to_radians()));
        assert_eq!(right_turn(false, false, sv98, 1.0), None);
        assert_eq!(right_turn(true, true, sv98, 1.0), None);
        assert_eq!(right_turn(true, false, sv98, 0.0), None);
        assert_eq!(right_turn(true, false, ak74n, 1.0), None);
    }

    #[test]
    fn it_comes_and_goes_without_a_jump() {
        let way = |to_calm| Way { to_calm, from_calm: !to_calm, end: 1_300, length: 300 };
        for step in [25, 20] {
            for to_calm in [true, false] {
                let shares: [f32; 17] = core::array::from_fn(|at| way(to_calm).calm_share(1_000 + step * at as u32));
                let (first, last) = if to_calm { (0.0, 1.0) } else { (1.0, 0.0) };
                assert_eq!((shares[0], shares[16]), (first, last), "{step}");
                // a smooth step is at its steepest in the middle, 1.5 of the mean
                let most = 1.5 * step as f32 / 300.0 + 1e-6;
                assert!(shares.windows(2).all(|two| (two[1] - two[0]).abs() <= most), "{step}: {shares:?}");
                assert!(shares.windows(2).all(|two| (two[1] - two[0]) * (last - first) >= 0.0), "{step}");
            }
        }
    }
}
