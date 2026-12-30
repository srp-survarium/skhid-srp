// SPDX-License-Identifier: GPL-3.0-or-later
//! How far our number may lie from the shipped one (shaders.md, 6.3). The limits were set before the first result. What
//! may lie over one is in [`listed`](crate::listed).

use std::collections::BTreeMap;
use std::fmt;

use programs::number::Number;

/// Formulas, as 32-bit floats: 0.1 %, or 1e-6 where that is more.
pub fn formula(shipped: f32) -> f64 {
    (f64::from(shipped).abs() * 1e-3).max(1e-6)
}

/// What lands in a target of 16-bit floats: half a step at that number.
pub fn half_a_step_of_f16(shipped: f32) -> f64 {
    let least = 2.0_f64.powi(-14);
    let power = f64::from(shipped).abs().max(least).log2().floor();
    2.0_f64.powi(power as i32 - 11)
}

/// Places in a texture: 1/1024 of a texel of its largest mip, for a texture of 1024, the size that most have.
pub const PLACE: f64 = 1.0 / (1024.0 * 1024.0);

/// How our numbers of one kind compare.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub compared: u64,
    /// Over the limit from what the shipped program gives when every step is rounded once, and within it from what
    /// some card may give that follows Direct3D's documents.
    pub by_liberty: u64,
    /// The shipped program gives no number there, and ours does. An infinity is none.
    pub mended: u64,
    /// Over the limit, by a listed cause and within its bound.
    pub listed: u64,
    /// Over the limit, and by no listed cause or over its bound.
    pub beyond: u64,
    /// The largest distance within the limit, as a share of it.
    pub worst: f64,
    /// Of those listed: the largest distance as a share of its bound, and as a multiple of the limit.
    pub worst_listed: [f64; 2],
    /// Of those beyond the one that is farthest out, with its distance as a multiple of the limit.
    pub farthest: Option<(f64, String)>,
}

/// The share of its bound that a listed difference has, or that there is no cause for one.
pub type Listed = Option<f64>;

impl Tally {
    pub fn take(&mut self, ours: f32, shipped: Number, limit: f64, place: &dyn Fn() -> String) {
        self.take_or_listed(ours, shipped, limit, None, place);
    }

    pub fn take_or_listed(
        &mut self,
        ours: f32,
        shipped: Number,
        limit: f64,
        listed: Listed,
        place: &dyn Fn() -> String,
    ) {
        self.compared += 1;
        let nominal = shipped.nominal();
        if nominal.is_nan() {
            if ours.is_infinite() {
                self.fail(f64::INFINITY, || {
                    format!("ours {ours}, shipped no number: {}", place())
                });
            }
            self.mended += u64::from(ours.is_finite());
            return;
        }
        let away = |from: f32| (f64::from(ours) - f64::from(from)).abs();
        if ours == nominal {
            return;
        }
        if away(nominal) <= limit {
            self.worst = self.worst.max(away(nominal) / limit);
            return;
        }
        let near = (shipped.may().numbers()).is_some_and(|may| {
            f64::from(ours) >= f64::from(may.low()) - limit
                && f64::from(ours) <= f64::from(may.high()) + limit
        });
        if near {
            self.by_liberty += 1;
        } else if let Some(share) = listed.filter(|share| *share <= 1.0) {
            self.listed += 1;
            let [of_bound, of_limit] = &mut self.worst_listed;
            *of_bound = of_bound.max(share);
            *of_limit = of_limit.max(away(nominal) / limit);
        } else {
            self.fail(away(nominal) / limit, || {
                format!(
                    "ours {ours}, shipped {nominal}, limit {limit:.2e}, share of a listed bound {listed:?}: {}",
                    place()
                )
            });
        }
    }

    /// For what is equal or not.
    pub fn take_same(&mut self, same: bool, what: &dyn Fn() -> String) {
        self.compared += 1;
        if !same {
            self.fail(f64::INFINITY, what);
        }
    }

    fn fail(&mut self, limits: f64, what: impl Fn() -> String) {
        self.beyond += 1;
        if self
            .farthest
            .as_ref()
            .is_none_or(|(most, _)| limits > *most)
        {
            self.farthest = Some((limits, what()));
        }
    }
}

/// By what is compared.
#[derive(Clone, Debug, Default)]
pub struct Tallies(pub BTreeMap<&'static str, Tally>);

impl Tallies {
    pub fn of(&mut self, what: &'static str) -> &mut Tally {
        self.0.entry(what).or_default()
    }

    pub fn beyond(&self) -> u64 {
        self.0.values().map(|tally| tally.beyond).sum()
    }
}

impl fmt::Display for Tallies {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "  {:<24}{:>11}{:>9}{:>9}{:>11}{:>9}  worst, share of the limit",
            "compared", "numbers", "beyond", "listed", "by liberty", "mended"
        )?;
        for (what, tally) in &self.0 {
            let Tally {
                compared,
                by_liberty,
                mended,
                listed,
                beyond,
                worst,
                worst_listed: [of_bound, of_limit],
                farthest,
            } = tally;
            writeln!(
                f,
                "  {what:<24}{compared:>11}{beyond:>9}{listed:>9}{by_liberty:>11}{mended:>9}  {worst:.4}"
            )?;
            if *listed > 0 {
                writeln!(
                    f,
                    "      listed: {of_bound:.3} of the bound at most, {of_limit:.1} limits at most"
                )?;
            }
            if let Some((limits, what)) = farthest {
                writeln!(f, "      farthest beyond, {limits:.1} limits: {what}")?;
            }
        }
        Ok(())
    }
}
