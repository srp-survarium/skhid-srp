//! [Research] A capturer's leash (the Research bots' design 5.2, N5): while its ring runs, its reflex's cover and legs
//! keep it inside its unit. The play leashes its intent (`plays::Leash`, Capture's); the think hands the reflex the unit's
//! stands (`Situation::leashed`), the floors inside the unit by the rule (`unit_spots`). Leashed, the reflex hides,
//! re-peeks and steps out to throw only onto a stand a body may be on now, and pushes on no one; at the end of its think
//! whatever is left that would take it off them ends (a push, a range step, a throw's step out, a hide or a peek of
//! before the leash), and it fires without the side step. With no stand in cover it fights from where it is.

use mapdata::Vec3;

use super::super::tactics::Tactics;
use super::super::unit_spots::Stand;
use super::{Cover, Reflex};

/// The leash holds a point this near a stand across, metres (wider than a capturer's arrival on its stand, `plays::capture`'s
/// `ON_STAND_M`: a hide or a peek a step off it is still on the unit) ...
const LEASH_M: f32 = 0.5;
/// ... and this near in height.
const LEASH_DY_M: f32 = 1.0;

/// The floors a leashed bot's reflex may take its legs to: its unit's stands.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Leashed<'a> {
    stands: &'a [Stand],
}

impl<'a> Leashed<'a> {
    pub(crate) fn new(stands: &'a [Stand]) -> Self {
        Self { stands }
    }

    /// The stands a body may be on now (`Ground::stood_on`), nearest `from` first: the nearest `most` of them, as a search off
    /// the leash weighs its ring's samples (each is a ray test or more to its caller).
    pub(super) fn stands(&self, tactics: &Tactics, from: Vec3, now: u32, most: usize) -> Vec<Vec3> {
        let mut out: Vec<Vec3> =
            self.stands.iter().filter(|stand| stand.ground.stood_on(tactics, stand.node, now)).map(|stand| stand.at).collect();
        out.sort_by(|a, b| a.distance_xz(from).total_cmp(&b.distance_xz(from)));
        out.truncate(most);
        out
    }

    /// Whether `at` is on one of the stands.
    pub(super) fn holds(&self, at: Vec3) -> bool {
        self.stands.iter().any(|stand| stand.at.distance_xz(at) <= LEASH_M && (stand.at.y - at.y).abs() <= LEASH_DY_M)
    }
}

impl Reflex {
    /// The end of a think on a leash: what would take the legs off the unit's stands ends (a push, a range step, a throw's
    /// step out, a hide or a peek elsewhere, any left of before the leash), and it fires without the side step.
    pub(super) fn keep_on_leash(&mut self, leashed: Leashed<'_>) {
        self.maneuver.push = None;
        if self.outrange.range_step.is_some_and(|at| !leashed.holds(at)) {
            self.outrange.range_step = None;
        }
        if let Cover::Hiding { at, .. } | Cover::Peeking { at, .. } = self.maneuver.cover
            && !leashed.holds(at)
        {
            self.maneuver.cover = Cover::Open;
        }
        if self
            .grenades
            .throw
            .is_some_and(|throw| throw.pressed.is_none() && throw.step.is_some_and(|step| !leashed.holds(step.at)))
        {
            self.grenades.throw = None;
        }
        self.footwork.strafe_fire = false;
        self.footwork.strafe = 0;
    }
}
