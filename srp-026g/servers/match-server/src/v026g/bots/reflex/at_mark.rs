//! Fire at a thing of the world that a mission's order has him destroy, while he has no enemy to fight. His grenades at it are
//! rolled with the others (`grenade.rs`).

use mapdata::Vec3;

use crate::v026g::drive::key;
use super::super::alert::Mark;
use super::super::friends::{Shot, Sights};
use super::super::rng::Rng;
use super::super::tuning::AimTuning;
use super::super::view::{MatchView, PlaceView};
use super::{Override, Reflex};
use super::aim::{hip_cone_fits, off_by};
use super::legs::Legs;

/// So far before the middle of the thing is the point that is asked whether a wall hides it, metres: its own body is that thick.
const BEFORE_MARK_M: f32 = 0.5;

impl Reflex {
    /// What he is to destroy by fire and grenades from now on; none: nothing.
    pub(crate) fn set_mark(&mut self, mark: Option<Mark>) {
        self.looks.mark = mark;
    }

    /// None: he has no such thing, or cannot fire at it from where he is now, and goes by the rest.
    pub(super) fn fire_at_mark(
        &mut self,
        (me, view): (&PlaceView, &MatchView),
        now: u32,
        fire_allowed: bool,
        (aim, skill): (&AimTuning, f32),
        (aim_since, legs, reload): (Option<u32>, Option<Legs>, u32),
        rng: &mut Rng,
    ) -> Option<Override> {
        let at = self.looks.mark?.middle;
        if now < self.gun.busy_until || (reload & !key::AIM) != 0 || !fire_allowed || self.dry() {
            return None;
        }
        let c = &aim.combat;
        let gun = self.hands().held().gun;
        let distance = at.distance_xz(me.feet);
        if distance > c.fire_range_m(gun, self.target_ceiling_m(aim)) || !self.has_a_line_to(me, view, at) {
            return None;
        }
        let aim_since = aim_since.unwrap_or(now);
        let aimed_in = now >= self.aim_from(aim_since, c) + gun.aim_ms + c.aim_in_margin_ms;
        let (dirs, ahead_s) = Self::fire_lines(me, view, (at, (0.0, 0.0), 0.0), now, &aim.friends);
        let spread = aim.friends.spread(gun, Sights::of(aimed_in, me.keys, self.footwork.strafe_fire));
        let shot = Shot { dirs: &dirs, distance, spread, ahead_s };
        if super::super::friends::blocking_with(me, view, &shot, &aim.friends, |from, to| self.aim.sight.line_clear(from, to)).is_some() {
            return None;
        }
        self.aim.aim_since = Some(aim_since);
        let is_on_it = off_by(me, at, (0.0, 0.0)) <= aim.fire_within_deg.to_radians()
            && (aimed_in || hip_cone_fits(me, gun, self.footwork.strafe_fire, distance, c));
        let wanted = is_on_it && self.shot_wanted(gun, now, distance, (aim, skill), rng);
        let fire = self.trigger(wanted, fire_allowed, now, c, distance, rng);
        if fire {
            // The rounds are at no player, for the counts of hits.
            self.shots.fire_target = None;
        }
        Some(Override {
            look_at: Some(at),
            fire,
            keys: key::AIM | reload,
            legs,
            band_m: self.outrange.band,
            ..Override::default()
        })
    }

    /// Whether neither a wall nor smoke is between his eye and the thing.
    fn has_a_line_to(&self, me: &PlaceView, view: &MatchView, at: Vec3) -> bool {
        let eye = me.eye();
        let back = eye - at;
        let before = at + back * (BEFORE_MARK_M / back.length().max(BEFORE_MARK_M));
        !view.smoke.veil(view.clock, &self.smoke.smoke_tuning).hides(eye, at) && self.aim.sight.line_clear(eye, before)
    }
}
