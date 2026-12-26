//! How a friend of the players who is not to fight keeps alive: where he gets down from a fire, when he goes low, and
//! when after a restart he sets out again, and how long he waits for a gap. Pure: places come in as `[x, y, z]`, and nothing here counts time.
//!
//! The numbers stand here, to be tuned after a play.

use std::collections::BTreeMap;

/// An enemy this near may hear him walk upright, or make him out if he looks: he goes low and quiet, metres.
pub const LOW_M: f32 = 20.0;
/// A cover this much nearer to a shooter than where he is, is still not a step towards him, metres.
const NEARER_M: f32 = 1.0;
/// After a restart a player who is this far from where he came back has set out, metres.
pub const STIRS_M: f32 = 4.0;

/// He waits so long for calm enemies to look or walk away, and then goes on all the same, ms.
pub const PATIENCE_MS: u32 = 10_000;

/// His patience before the stretches of his way among calm enemies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Patience {
    /// The stretch before him, and since when he has been before it.
    before: Option<(usize, u32)>,
    goes: bool,
}

impl Patience {
    /// Whether he sets out on `stretch` at `now_ms`. `is_free`: he has nobody to wait for. Once on it he does not stop.
    pub fn goes(&mut self, stretch: usize, is_free: bool, now_ms: u32) -> bool {
        let since = match self.before {
            Some((of, since)) if of == stretch => since,
            _ => {
                self.before = Some((stretch, now_ms));
                self.goes = false;
                now_ms
            }
        };
        self.goes |= is_free || now_ms.saturating_sub(since) >= PATIENCE_MS;
        self.goes
    }
}

/// Over the ground, metres.
fn away(one: [f32; 3], other: [f32; 3]) -> f32 {
    (one[0] - other[0]).hypot(one[2] - other[2])
}

/// Whether a man at `feet` goes crouched with these enemies about.
pub fn goes_low(feet: [f32; 3], enemies: impl IntoIterator<Item = [f32; 3]>) -> bool {
    enemies.into_iter().any(|enemy| away(feet, enemy) <= LOW_M)
}

/// The nearest of `covers` (places that no shooter sees) from `from` that is no nearer to any of `shooters` than he is
/// now. None: there is none, and he gets down where he is.
pub fn cover_away(from: [f32; 3], covers: impl IntoIterator<Item = [f32; 3]>, shooters: &[[f32; 3]]) -> Option<[f32; 3]> {
    let is_away = |cover: &[f32; 3]| shooters.iter().all(|&shooter| away(*cover, shooter) >= away(from, shooter) - NEARER_M);
    covers.into_iter().filter(is_away).min_by(|one, other| away(*one, from).total_cmp(&away(*other, from)))
}

/// The squad's gathering after a restart. A friend under an order waits where he came back until a player has set out.
#[derive(Clone, Debug, Default)]
pub struct Muster {
    /// Where each player's place was first seen in the run that has begun; none: nobody is waited for.
    from: Option<BTreeMap<usize, [f32; 3]>>,
}

impl Muster {
    /// A run has begun anew.
    pub fn begins() -> Muster {
        Muster { from: Some(BTreeMap::new()) }
    }

    pub fn holds(&self) -> bool {
        self.from.is_some()
    }

    /// A player of this place stands at `feet`. True the one time that this ends the wait.
    pub fn sees(&mut self, place: usize, feet: [f32; 3]) -> bool {
        let Some(from) = &mut self.from else { return false };
        let stirs = away(*from.entry(place).or_insert(feet), feet) >= STIRS_M;
        if stirs {
            self.from = None;
        }
        stirs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIM: [f32; 3] = [0.0, 0.0, 0.0];

    fn at(x: f32, z: f32) -> [f32; 3] {
        [x, 0.0, z]
    }

    #[test]
    fn he_goes_low_near_an_enemy_and_upright_once_clear() {
        assert!(!goes_low(HIM, []));
        assert!(goes_low(HIM, [at(50.0, 0.0), at(0.0, 8.0)]));
        assert!(goes_low(HIM, [at(LOW_M, 0.0)]));
        assert!(!goes_low(HIM, [at(LOW_M + 0.1, 0.0)]));
    }

    #[test]
    fn his_cover_is_the_nearest_one_that_is_no_nearer_to_a_shooter() {
        let shooter = at(10.0, 0.0);
        let (towards, aside, behind) = (at(3.0, 0.0), at(0.0, 5.0), at(-7.0, 0.0));
        assert_eq!(cover_away(HIM, [towards, behind, aside], &[shooter]), Some(aside));
        assert_eq!(cover_away(HIM, [towards], &[shooter]), None, "rather down where he is");
        // A second shooter on the side of that cover: the next one.
        assert_eq!(cover_away(HIM, [towards, behind, aside], &[shooter, at(0.0, 12.0)]), Some(behind));
    }

    #[test]
    fn he_waits_for_a_gap_but_not_for_ever_and_does_not_stop_once_on_his_way() {
        let mut patience = Patience::default();
        assert!(!patience.goes(0, false, 100));
        assert!(!patience.goes(0, false, 100 + PATIENCE_MS - 1));
        assert!(patience.goes(0, false, 100 + PATIENCE_MS), "nobody turns");
        assert!(patience.goes(0, false, 100 + PATIENCE_MS + 25), "on his way");
        assert!(!patience.goes(1, false, 20_000), "the next stretch is another wait");
        assert!(patience.goes(1, true, 20_020), "a gap");
        assert!(patience.goes(1, false, 20_040));
    }

    #[test]
    fn after_a_restart_he_waits_until_a_player_has_set_out() {
        let mut muster = Muster::begins();
        assert!(muster.holds());
        // Where each came back is no step, however far from the others.
        assert!(!muster.sees(0, at(1.0, 1.0)));
        assert!(!muster.sees(1, at(30.0, 1.0)));
        assert!(!muster.sees(0, at(1.0, 1.0 + STIRS_M - 0.1)));
        assert!(muster.holds());
        assert!(muster.sees(1, at(30.0, 1.0 + STIRS_M)));
        assert!(!muster.holds());
        assert!(!muster.sees(1, at(99.0, 0.0)), "once");
        assert!(!Muster::default().holds());
    }
}
