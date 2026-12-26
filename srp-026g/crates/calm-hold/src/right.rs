//! What is done for a calm man's long gun whose stock stands where his right sleeve goes (docs/notes/calm_walk.md),
//! and how far a hand is on its way to a calm place, which weighs all of it.
//!
//! The clips are shared by all long guns and hold the gun where it is clear of the AK-74N and its arms. Another gun's
//! row turns the right elbow about the line from shoulder to hand, which moves neither, so the gun stays in the hand.
//! Where the elbow alone would have to stand out like a wing, the row carries the gun too: turned about the right
//! hand's place and moved, with both hands on it.

use weapon_modules::{Affine, DictId};

use crate::carry::Carry;

/// What is done for one long gun's stock: a gun without a row here is held as the clips hold it.
struct Stock {
    gun: u16,
    /// Degrees by which the right elbow is turned from where the clip has it, in the sense of
    /// [`crate::arm::Arm::elbow_turned`].
    elbow: f32,
    carry: Carry,
}

impl Stock {
    const fn elbow(gun: u16, elbow: f32) -> Stock {
        Stock { gun, elbow, carry: Carry::NONE }
    }

    const fn carried(gun: u16, elbow: f32, turn: f32, dip: f32, shift: [f32; 3]) -> Stock {
        Stock { gun, elbow, carry: Carry { turn, dip, shift } }
    }
}

const STOCKS: &[Stock] = &[
    // the SV-98, measured on the calm stand, not yet seen in a game: this eases the open stock out of the sleeve
    // by part only, since further round a bulky man's forearm goes into his chest
    Stock::elbow(149, -10.0),
    // toz_122
    Stock::carried(12, 30.0, 10.0, 0.0, [-0.03, 0.0, 0.0]),
    // toz_34
    Stock::carried(16, 30.0, 15.0, -30.0, [0.0, 0.0, 0.0]),
    // svd
    Stock::carried(63, -30.0, 0.0, 0.0, [0.0, 0.04, 0.0]),
    // rpd
    Stock::elbow(77, -30.0),
    // winchester_1894
    Stock::carried(90, 30.0, 30.0, -30.0, [-0.06, 0.0, 0.0]),
    // ppsh
    Stock::carried(106, 30.0, 20.0, 0.0, [0.0, 0.0, 0.0]),
    // mosin_nagant
    Stock::carried(107, 30.0, 20.0, 0.0, [0.0, 0.0, 0.0]),
    // izh_27_lancaster
    Stock::carried(108, 30.0, 15.0, -30.0, [0.0, 0.0, 0.0]),
    // vepr
    Stock::carried(216, 30.0, 20.0, 0.0, [-0.06, 0.0, 0.04]),
    // vss
    Stock::carried(308, -20.0, 0.0, 0.0, [0.0, 0.04, 0.08]),
    // ash_12
    Stock::carried(364, -30.0, 0.0, 0.0, [0.0, 0.0, 0.04]),
    // vssk
    Stock::carried(365, -30.0, 0.0, 30.0, [0.0, 0.05, 0.0]),
    // socom16
    Stock::carried(366, 30.0, 30.0, -30.0, [0.0, 0.05, 0.0]),
    // vz58
    Stock::elbow(2213, -20.0),
    // soc_vepr
    Stock::carried(2215, -30.0, 0.0, 0.0, [0.0, 0.04, 0.08]),
    // kriss_vector
    Stock::elbow(2223, -10.0),
    // fn_p90
    Stock::carried(2224, 0.0, 0.0, 0.0, [-0.03, 0.04, 0.0]),
    // pkp_pecheneg
    Stock::elbow(2229, -10.0),
    // ots14
    Stock::carried(2261, 30.0, 30.0, -30.0, [-0.06, 0.0, 0.0]),
    // vhs_2
    Stock::carried(2263, -30.0, 0.0, 0.0, [0.0, 0.04, 0.08]),
    // svu_a
    Stock::carried(2271, -30.0, 0.0, 0.0, [0.06, 0.0, 0.0]),
    // l85a2
    Stock::carried(2272, -30.0, -15.0, 0.0, [0.0, 0.0, 0.07]),
    // famas
    Stock::carried(2291, -20.0, 0.0, 0.0, [0.0, 0.04, 0.08]),
    // metro_bulldog
    Stock::carried(4504, -20.0, 0.0, 0.0, [0.0, 0.0, 0.04]),
    // metro_ashot
    Stock::carried(4509, 30.0, 15.0, -15.0, [0.0, 0.0, 0.0]),
    // wpn_metro_tikhar
    Stock::elbow(4510, -30.0),
    // wpn_metro_flamethrower
    Stock::carried(4513, 30.0, 15.0, -30.0, [0.0, 0.0, 0.0]),
];

fn stock(gun: DictId) -> Option<&'static Stock> {
    STOCKS.iter().find(|row| row.gun == gun.get())
}

pub fn right_elbow(gun: DictId) -> f32 {
    stock(gun).map_or(0.0, |row| row.elbow)
}

/// The angle (radians) to turn the right elbow by, in a figure that is drawn: none where nothing is to be written.
/// `share` is how far his right hand is at its calm place; `own_eyes`, that the picture is drawn out of his.
pub fn right_turn(mission: bool, own_eyes: bool, gun: DictId, share: f32) -> Option<f32> {
    let angle = share * right_elbow(gun).to_radians();
    (mission && !own_eyes && angle != 0.0).then_some(angle)
}

/// The motion of the gun and of the hands on it, in the model's space, in a figure that is drawn: none where nothing is
/// to be written. `pivot` is the right hand's place there; `share`, how far his left hand is at its calm place, so a
/// gun is carried only while that hand is on it where a calm man has it.
pub fn gun_motion(mission: bool, own_eyes: bool, gun: DictId, pivot: [f32; 3], share: f32) -> Option<Affine> {
    stock(gun).filter(|_| mission && !own_eyes)?.carry.motion(pivot, share)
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
        for &Stock { gun: id, elbow, carry } in STOCKS {
            assert!(elbow.abs() <= 45.0, "{id}");
            assert!(carry.turn.abs() <= 30.0 && carry.dip.abs() <= 30.0, "{id}");
            assert!(carry.shift.iter().all(|way| way.abs() <= 0.1), "{id}");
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
        // the approved AK-74N is not carried either: not a byte of its pose is written
        assert_eq!(gun_motion(true, false, ak74n, [0.1, 1.0, 0.2], 1.0), None);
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
