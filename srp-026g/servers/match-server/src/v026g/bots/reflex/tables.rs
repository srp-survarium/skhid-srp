//! What the recorded matches gave the reflex: how long players hold a grenade key, how long they fire and pause by distance
//! (`HumanBursts`), as tables to draw from.

use serde::{Deserialize, Serialize};

use super::super::guns::AutoClass;
use super::super::rng::Rng;
use super::super::signals::mix;

/// [hold] The live humans' frag-key holds, ms, as `(share, hold)` knots of their distribution: the frag throws of the
/// live recordings (PvB and PvP, matches of 6+ players) whose press and release the relayed keys hold, 5,959 throws
/// (`docs/notes/thrown_and_placed.md`, Counted; the s7-thrown tables): 86 % are taps of at most 400 ms (the launch at the
/// press + 900, whatever the hold), the rest a cook. The top 1 % is left out: held past 2,621 ms (38 of the 5,959 past
/// 3,500 ms, the grenade going off in the hand). The bots' own, 500-800 ms drawn evenly, launched 100-400 ms later than a
/// human's tap.
const HUMAN_FRAG_HOLD_MS: [(f32, u32); 16] = [
    (0.0, 50),
    (0.05, 100),
    (0.1, 100),
    (0.2, 150),
    (0.3, 150),
    (0.4, 150),
    (0.5, 150),
    (0.6, 200),
    (0.7, 200),
    (0.75, 250),
    (0.8, 250),
    (0.85, 350),
    (0.9, 1_150),
    (0.95, 1_800),
    (0.97, 2_100),
    (0.99, 2_621),
];

/// [hold] The live humans' median smoke-key hold, ms: the smoke throws of the same recordings, 1,457 throws (P10 100, P90
/// 250).
pub(crate) const HUMAN_SMOKE_HOLD_MS: u32 = 150;

/// [hold] A frag's key hold, drawn as the humans hold it: the inverse of their distribution, linear between its knots
/// `(share, ms)`. The shares rise from 0; the last may be under 1, the draw then staying under it (the top left out); the
/// holds do not fall. Parsed once ([`HoldDraw::new`]): a table that is not such a distribution is refused at the tuning's
/// load.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Vec<(f32, u32)>", into = "Vec<(f32, u32)>")]
pub(crate) struct HoldDraw(Vec<(f32, u32)>);

impl TryFrom<Vec<(f32, u32)>> for HoldDraw {
    type Error = String;

    fn try_from(knots: Vec<(f32, u32)>) -> Result<Self, String> {
        Self::new(knots)
    }
}

impl From<HoldDraw> for Vec<(f32, u32)> {
    fn from(draw: HoldDraw) -> Self {
        draw.0
    }
}

impl HoldDraw {
    /// The knots, if they are a distribution's: two at least, the first share 0, the last at most 1, the shares rising and
    /// the holds not falling.
    pub(super) fn new(knots: Vec<(f32, u32)>) -> Result<Self, String> {
        let ends = knots.first().is_some_and(|k| k.0 == 0.0) && knots.last().is_some_and(|k| k.0 <= 1.0);
        let rising = knots.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 <= w[1].1);
        if knots.len() >= 2 && ends && rising {
            Ok(Self(knots))
        } else {
            Err(format!("grenade_hold: not a distribution's knots (shares from 0 rising to at most 1, holds not falling): {knots:?}"))
        }
    }

    /// The live humans' ([`HUMAN_FRAG_HOLD_MS`]).
    pub(crate) fn humans() -> Self {
        Self::new(HUMAN_FRAG_HOLD_MS.to_vec()).expect("the humans' knots are a distribution's")
    }

    /// A hold drawn: a share drawn under the last knot's, the hold between the two knots around it.
    pub(super) fn draw(&self, rng: &mut Rng) -> u32 {
        log_hold_model(self);
        let top = self.0[self.0.len() - 1].0;
        let u = rng.unit() * top;
        let hi = self.0.iter().position(|&(p, _)| u < p).unwrap_or(self.0.len() - 1).max(1);
        let ((p0, v0), (p1, v1)) = (self.0[hi - 1], self.0[hi]);
        (v0 as f32 + (v1 as f32 - v0 as f32) * (u - p0) / (p1 - p0)).round() as u32
    }
}

/// [hold] Once: the hold the bots draw, and whose table it is.
fn log_hold_model(draw: &HoldDraw) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let whose = if *draw == HoldDraw::humans() {
            "the live humans', 5,959 throws, the top 1 % left out"
        } else {
            "the tuning's own table, not the humans'"
        };
        log::info!(
            "bots: a frag's key hold is drawn from the knots (share, ms) {:?} ({whose}), the throw planned with it",
            draw.0
        );
    });
}

/// A row of an automatic weapon's bursts: up to `up_to_m` (the first row
/// whose distance the target is within), a tap (`FireTuning::tap_ms`) with
/// `tap_chance`, else a hold drawn in `hold_ms`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BurstRow {
    pub(crate) up_to_m: f32,
    pub(crate) tap_chance: f32,
    pub(crate) hold_ms: (u32, u32),
}

/// A row of a one-round weapon's wait after its cycle: up to `up_to_m`,
/// drawn in `extra_ms`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WaitRow {
    pub(crate) up_to_m: f32,
    pub(crate) extra_ms: (u32, u32),
}

/// A row of the best players' pause between two bursts at the same target (register C2): from `from_m` on, the quartiles of the
/// pause, ms (`q1`, median, `q3`; `player_bots_weapons.md` and `fact-fire-human-rule.md` §1, rifle and SMG in the owner's bands).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PauseRow {
    pub(crate) from_m: f32,
    pub(crate) q: [u32; 3],
}

/// The best players' pause between two bursts (register C2, `FireTuning::burst_pause`): drawn through their quartiles for the
/// target's distance, inverse CDF linear between the floor (0), `q1` (.25), the median (.5), `q3` (.75) and the top (1).
/// `Default` and [`Self::players`] are the players' numbers, so `{"burst_pause": {}}` turns it on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct BurstPause {
    pub(crate) floor_ms: u32,
    pub(crate) top_ms: u32,
    pub(crate) smg: Vec<PauseRow>,
    pub(crate) rifle: Vec<PauseRow>,
}

impl BurstPause {
    /// The best players' pause: 20-40 m is their 15-30 m row, 40+ their 30+ m row (their bands end at 5 / 15 / 30 m).
    pub(crate) fn players() -> Self {
        Self {
            floor_ms: 100,
            top_ms: 700,
            smg: vec![PauseRow { from_m: 20.0, q: [100, 250, 500] }, PauseRow { from_m: 40.0, q: [100, 200, 450] }],
            rifle: vec![PauseRow { from_m: 20.0, q: [100, 200, 462] }, PauseRow { from_m: 40.0, q: [100, 200, 350] }],
        }
    }
}

impl Default for BurstPause {
    fn default() -> Self {
        Self::players()
    }
}

/// [range-fire] One point of the live humans' bursts: at `at_m` (the median distance of the bursts of the band it stands for),
/// the held ms of a burst at the shares [`HELD_SHARES`] (`q`, never falling): the deciles 0, 10, ... 90 %, then 95 and 99 %
/// so the top tenth is read through its tail, not as a line to the group's single longest burst, then 100 %.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HeldPoint {
    pub(crate) at_m: f32,
    pub(crate) q: [u32; 13],
}

/// [range-fire] The shares of the bursts at or under each of a [`HeldPoint`]'s `q`.
const HELD_SHARES: [f32; 13] = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 0.95, 0.99, 1.0];

/// [range-fire] The bursts of two groups of live accounts with one weapon class, by distance ([`HumanBursts`]): `typical` is
/// the median group by hit rate (skill 0), `best` the top tenth (skill 1). Each list is in rising `at_m`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HeldGroups {
    pub(crate) typical: Vec<HeldPoint>,
    pub(crate) best: Vec<HeldPoint>,
}

/// [range-fire] **Switch (default on).** An automatic SMG's or rifle's burst drawn from the live humans' held ms of a burst
/// (`FireTuning::burst_human`) instead of the best players' tap-or-hold rows (`FireTuning::smg`, `rifle`). The classes the
/// data has no group for (a machine gun, an automatic pistol or shotgun) keep the rows.
///
/// The data: every burst with a class of the accounts of 150+ bullets of the class, humans against humans (the live sets
/// A 190, 2026-10-16..22, and A 50, 2026-11-01..04, pooled); a burst is a run of 50 ms ticks with the fire key held in the
/// client's own inputs (PROVEN keys), its band the median distance to the nearest enemy over its fire ticks with both
/// positions linear between two alive worlds ([0, 10), [10, 20), [20, 40), 40+ m). The groups by each
/// account's hit rate over every bullet of the class: rifles' (machine guns apart) median group 14.0-15.5 % (25 accounts), top
/// tenth 18.0 %+ (12); SMGs' 14.4-16.0 % (21-22), 20.0 %+ (11). The AK-74U is an SMG here as in the bots' class
/// ([`WeaponClass::of`]). The machine guns' own groups are thin (3 accounts in the top tenth, under 100 bursts a band): they
/// keep the rows.
///
/// The draw ([`Self::held_ms`]): each decile is linear in distance between the points (flat beyond the ends) and mixed by
/// the skill between the two groups, so the length moves smoothly with both and has no step at a band's edge; one uniform
/// draw a burst reads the mixed deciles (linear between two). A length of one cycle of the weapon or less is a tap
/// (`FireTuning::tap_ms`). Why (the rifle range trace): at skill 0.3 the bots held the best players' long bursts with 35 %
/// of the kick left on the view, so a rifle's later rounds rose over the target at 40+ m (AKS-74U 16.2 % one round, 10.2 %
/// at 11+); the humans hold shorter there (rifle 40+ m median held 450 ms, the top tenth 250 ms).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct HumanBursts {
    pub(crate) smg: HeldGroups,
    pub(crate) rifle: HeldGroups,
}

impl HumanBursts {
    /// The live humans' numbers (routes' held ms over every burst, by class, band and group), the rifles without the machine
    /// guns, their groups ranked among the rifles alone (117 accounts: median group 14.0-15.5 %, 25 accounts; top tenth 18.0
    /// %+, 12). Two band rules: both positions linear between two alive worlds (linear), or else a world held up to 5.3 s
    /// (current). Where their deciles agree within one 50 ms tick (SMG median and top 20-40 m, median 40+ m; rifle median
    /// 20-40 m, median and top 40+ m) the band is proven to that margin and the cell is the linear one. Where they do not (0-20
    /// m: 40-60 % of those bursts have no linear position, mostly a shooter's last fire before his death; SMG top 40+ m 350
    /// ms at its 0 %, 150 ms within 10-90 %; rifle top 20-40 m 100 ms) the cell is the set nearer today's rows (the mean
    /// gap of the 10-90 % deciles to `smg` / `rifle`'s draw at the cell's middle): the linear rule drops those bursts, a
    /// biased sample, and the current one holds a position, so neither is proven there and the bots change least:
    /// current for the SMG median 0-10 m and the rifle 0-10, 10-20 m and top 20-40 m; linear for the SMG top 0-10, both
    /// 10-20 m and top 40+ m (`pick_cells.py`, the other set beside each in the PR).
    pub(crate) fn humans() -> Self {
        let p = |at_m, q| HeldPoint { at_m, q };
        Self {
            rifle: HeldGroups {
                typical: vec![
                    p(6.8, [50, 150, 450, 600, 700, 800, 900, 1050, 1250, 1550, 1850, 2500, 3300]),
                    p(15.4, [50, 100, 300, 550, 650, 800, 900, 1100, 1350, 1650, 1900, 2550, 3550]),
                    p(28.8, [50, 100, 150, 250, 450, 650, 800, 950, 1200, 1600, 1950, 2600, 3300]),
                    // Capped upper tail at 40+ m for rev-80 shot-by-shot recoil climb.
                    p(49.7, [50, 50, 100, 150, 200, 300, 400, 500, 600, 700, 800, 900, 1000]),
                ],
                best: vec![
                    p(6.8, [50, 100, 150, 300, 500, 650, 800, 900, 1100, 1400, 1700, 1900, 3250]),
                    p(15.6, [50, 100, 200, 350, 500, 650, 800, 950, 1150, 1500, 1750, 2800, 3500]),
                    p(28.9, [50, 100, 150, 250, 500, 600, 700, 900, 1100, 1550, 1800, 2400, 3100]),
                    p(51.5, [50, 100, 100, 150, 200, 250, 300, 400, 450, 550, 650, 750, 850]),
                ],
            },
            smg: HeldGroups {
                typical: vec![
                    p(6.9, [50, 250, 500, 600, 700, 800, 900, 1050, 1200, 1500, 1800, 2450, 2850]),
                    p(15.2, [50, 200, 350, 500, 600, 750, 850, 1000, 1250, 1600, 1800, 2200, 3100]),
                    p(28.4, [50, 150, 300, 500, 600, 750, 850, 1050, 1250, 1600, 1850, 2350, 2900]),
                    p(50.8, [50, 100, 150, 250, 350, 450, 500, 600, 700, 800, 900, 1000, 1100]),
                ],
                best: vec![
                    p(6.6, [50, 300, 400, 500, 600, 750, 800, 950, 1250, 1550, 1800, 2200, 2500]),
                    p(14.8, [50, 250, 400, 500, 650, 750, 900, 1050, 1350, 1700, 2200, 2700, 2750]),
                    p(28.3, [50, 150, 350, 500, 600, 700, 850, 1000, 1300, 1600, 1900, 2500, 2850]),
                    p(52.4, [50, 100, 150, 200, 300, 350, 450, 500, 600, 700, 800, 900, 1000]),
                ],
            },
        }
    }

    fn groups(&self, class: AutoClass) -> &HeldGroups {
        match class {
            AutoClass::Smg => &self.smg,
            AutoClass::Rifle => &self.rifle,
        }
    }

    /// The quantiles ([`HELD_SHARES`]) of a burst's held ms at `distance` metres and `skill` (0 the median group, 1 the top
    /// tenth), never falling: each group's linear in distance between its points, then mixed by the skill one by one.
    pub(super) fn deciles(&self, class: AutoClass, distance: f32, skill: f32) -> [f32; 13] {
        let groups = self.groups(class);
        let (typical, best) = (at_distance(&groups.typical, distance), at_distance(&groups.best, distance));
        std::array::from_fn(|k| mix((typical[k], best[k]), skill))
    }

    /// A burst's held ms at `distance` and `skill` for the uniform draw `u`: the mixed quantiles read at `u`, linear between
    /// the two shares around it.
    pub(super) fn held_ms(&self, class: AutoClass, distance: f32, skill: f32, u: f32) -> f32 {
        let q = self.deciles(class, distance, skill);
        let u = u.clamp(0.0, 1.0);
        let k = HELD_SHARES[1..].iter().position(|&share| u <= share).unwrap_or(HELD_SHARES.len() - 2);
        let (s0, s1) = (HELD_SHARES[k], HELD_SHARES[k + 1]);
        q[k] + (q[k + 1] - q[k]) * (u - s0) / (s1 - s0)
    }

    /// Each list has a point, its points in strictly rising `at_m` (finite, not negative), each point's deciles above 0 and
    /// never falling.
    pub(crate) fn valid(&self) -> bool {
        let list = |points: &[HeldPoint]| {
            !points.is_empty()
                && points.iter().all(|p| p.at_m.is_finite() && p.at_m >= 0.0 && p.q[0] > 0 && p.q.windows(2).all(|w| w[0] <= w[1]))
                && points.windows(2).all(|w| w[0].at_m < w[1].at_m)
        };
        [&self.smg, &self.rifle].iter().all(|g| list(&g.typical) && list(&g.best))
    }
}

impl Default for HumanBursts {
    fn default() -> Self {
        Self::humans()
    }
}

/// One group's deciles at `distance`: linear between the two points around it, the nearest point's beyond the ends.
fn at_distance(points: &[HeldPoint], distance: f32) -> [f32; 13] {
    let as_f32 = |p: &HeldPoint| p.q.map(|v| v as f32);
    match points.iter().position(|p| distance <= p.at_m) {
        Some(0) => as_f32(&points[0]),
        Some(i) => {
            let (a, b) = (&points[i - 1], &points[i]);
            let t = (distance - a.at_m) / (b.at_m - a.at_m);
            std::array::from_fn(|k| mix((a.q[k] as f32, b.q[k] as f32), t))
        }
        None => points.last().map_or([0.0; 13], as_f32),
    }
}
