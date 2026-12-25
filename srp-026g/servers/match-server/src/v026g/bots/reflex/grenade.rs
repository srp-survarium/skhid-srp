//! The fragmentation grenades (play 20): the roll, the throw and its steps, the places kept and given up.

use mapdata::Vec3;

use crate::v026g::drive::key;
use super::super::arc;
use super::super::know::{Source, TeamKnowledge};
use super::super::rng::Rng;
use super::super::signals::{TacticsSkill, mix};
use super::super::tuning::{AimTuning, CombatTuning};
use super::super::view::{MatchView, PlaceView};
use super::{Override, Reflex, ThinkView, TickView};
use super::aim::off_by;
use super::gates::gate;
use super::grenade_arc::{
    ArcPick, Refuse, ThrowFrom, ThrowStep, away_arc, bearing_to, frag_max_reach, friend_in_blast, grenade_fuse_ms, over_ground,
    pick_place_noting, planned_thrower, reachable_away_yaw_rad, thing_in_blast, throw_point, throw_view_of, weigh_place,
    weigh_throw, weigh_view,
};
use super::legs::{Legs, LegsWhy, Push};
use super::smoke::SmokePhase;
use super::stats::REST_APART_M;

/// A grenade being thrown (play 20).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Throw {
    pub(super) at: Vec3,
    pub(super) started: u32,
    pub(super) hold_ms: u32,
    pub(super) pressed: Option<u32>,
    /// The aim's error, radians (yaw, pitch): drawn once, so the view that
    /// was weighed is the view held.
    pub(super) error: (f32, f32),
    /// The key let go: the throw counted, the push set. The look is still
    /// held until the grenade has left the hand.
    pub(super) released: bool,
    /// The pitch the view was last turned to for the place: held after the
    /// let-go when the thrower's own height has moved the place out of
    /// reach (the grenade leaves at the launch whatever the bot does).
    pub(super) pitch: Option<f32>,
    /// The arc weighed and held: the flat one, or the search's.
    pub(super) pick: ArcPick,
    /// Where its place came from.
    pub(super) source: PlaceSource,
    /// [A170] The held spot (`threat::HeldLine::id`) a [`PlaceSource::Spot`] throw is at: the throw is given up when the team's
    /// picture drops it (`grenade_held_recheck`).
    pub(super) spot: Option<u32>,
    /// Whether `at` passed `tactics.fine_goal` when the throw started (gates `LegsWhy::AfterGrenade` push).
    pub(super) push_safe: bool,
    /// Stand-to-throw recovery: strip `key::CROUCH` before pressing and while throwing (`1.29 -> 1.73 m`).
    pub(super) stand: bool,
    /// Optional lateral step-out waypoint walked before pressing `key::GRENADE`.
    pub(super) step: Option<ThrowStep>,
}

/// [measure] Where a throw's place came from: an enemy seen holding an
/// angle (`Reflex::held`) or one staying at a spot, sensed (`Reflex::camps`) or shown by every map (`TeamKnowledge::marked_stay`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlaceSource {
    Held,
    Camp,
    /// [G1] Where the bot's own senses last gave an enemy it saw (now out
    /// of sight).
    Lost,
    /// [G1] Where it heard one, or a teammate called one.
    Heard,
    /// A held threat spot (`grenade_at_held`): where the team sensed the shooter that killed its bots, lately.
    Spot,
    /// Explicit squad frag execute ordered by Push / TdmStrike / Breach (`Reflex::throw_first_at`).
    Order,
}

impl PlaceSource {
    pub(super) fn index(self) -> usize {
        match self {
            Self::Held => 0,
            Self::Camp => 1,
            Self::Lost => 2,
            Self::Heard => 3,
            Self::Spot | Self::Order => 4,
        }
    }

    /// A place from a track, not an angle held or a camp.
    fn is_track(self) -> bool {
        matches!(self, Self::Lost | Self::Heard)
    }
}

/// [fix-team 5 T7 `skill.tactics.frags`] The share of the A170 held-spot frag's chance its skill gives it (`signals::tactic_share`);
/// 1: as today.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HeldFragShare(f32);

impl Default for HeldFragShare {
    fn default() -> Self {
        Self(1.0)
    }
}

/// Scales the grenade roll cooldown by `[0%, -25%]` across `skill` `0.60 -> 0.75`
/// (`high_skill_readiness`), preserving bit-identical baseline pacing for `skill <= 0.60`.
pub(super) fn grenade_roll_cooldown_ms(base_ms: u32, skill: TacticsSkill) -> u32 {
    let readiness = super::super::signals::high_skill_readiness(skill);
    if readiness == 0.0 {
        base_ms
    } else {
        ((base_ms as f32) * (1.0 - 0.25 * readiness)).round() as u32
    }
}

impl Reflex {
    /// Whether it throws nothing now, neither a frag nor a smoke.
    pub(crate) fn hold_throws(&mut self, hold: bool) {
        self.grenades.on_hold = hold;
    }

    /// Whether he presses the spot key.
    pub(crate) fn set_spotting(&mut self, spots: bool) {
        self.spotting.keeps_quiet = !spots;
    }

    /// [fix-team 5 T7] The held-spot frag's share at the bot's skill (`skill.tactics.frags`; 1 with the tactics off).
    pub(crate) fn set_held_frag_share(&mut self, share: f32) {
        self.grenades.held_frag_share = HeldFragShare(share.clamp(0.0, 1.0));
    }

    /// [play 20] The throws let go since the last call ("throws a grenade
    /// at (x, y, z), blast at <ms>") and those given up for a teammate in
    /// the blast ("holds a grenade back at (x, y, z): teammate <place>").
    pub(crate) fn take_throw_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.grenades.throw_notes)
    }

    /// [play 20] The place of the grenade let go since the last call.
    pub(crate) fn take_let_go(&mut self) -> Option<Vec3> {
        self.grenades.let_go_at.take()
    }

    /// Squad frag execute order at `at` until `until`: bypasses roll lockout and selects `PlaceSource::Order` (`chance = 1.0`).
    pub(crate) fn throw_first_at(&mut self, at: Vec3, until: u32) {
        self.grenades.breach_throw_until = Some(until);
        self.grenades.throw_order = Some((at, until));
    }

    /// Whether this bot has an active frag execute order/throw or recently threw a frag within `recent_ms` of `now`.
    pub(crate) fn has_active_frag_execute(&self, now: u32, recent_ms: u32) -> bool {
        self.grenades.throw.is_some()
            || self.grenades.throw_order.is_some_and(|(_, until)| now < until)
            || self.grenades.breach_throw_until.is_some_and(|until| now < until)
            || self.grenades.last_throw.is_some_and(|t| now.saturating_sub(t) <= recent_ms)
    }

    #[cfg(test)]
    pub(crate) fn throw_order(&self) -> Option<(Vec3, u32)> {
        self.grenades.throw_order
    }

    #[cfg(test)]
    pub(super) fn next_grenade_roll(&self) -> u32 {
        self.grenades.next_grenade_roll
    }

    /// [measure] How long ago, ms, the last grenade was let go.
    #[cfg(test)]
    pub(crate) fn thrown_ago(&self, now: u32) -> Option<u32> {
        self.grenades.last_throw.map(|at| now.saturating_sub(at))
    }

    /// The place a grenade was decided on since the last call: the team's
    /// claim on it (`TeamKnowledge::claim_throw`).
    pub(crate) fn take_throw_claim(&mut self) -> Option<Vec3> {
        self.grenades.throw_claim.take()
    }

    /// A frag just released toward a held spot or position: `(spot_id, at, released_at)`, once,
    /// so `think::react` can mark the target `HeldLine` flushed (`threat::ThreatSpots::note_flushed`).
    pub(crate) fn take_flushed_frag(&mut self) -> Option<(Option<u32>, Vec3, u32)> {
        self.grenades.flushed_frag.take()
    }

    /// How many grenades it has thrown in this life.
    pub(crate) fn thrown(&self) -> u8 {
        self.grenades.thrown
    }

    /// The kit's frags now, as the last poll told (none: the kit was not read).
    pub(crate) fn frags_left(&self) -> Option<u16> {
        self.grenades.frags_left
    }

    /// The kit's frags now, for the grenade logic ([`CombatTuning::grenade_kit_cap`]).
    pub(crate) fn set_frags_left(&mut self, frags: Option<u16>) {
        self.grenades.frags_left = frags;
    }

    /// The kit's grenade throw power now, for every throw it plans ([`Self::frag_grenade`], the smoke's too).
    pub(crate) fn set_throw_power(&mut self, power: f32) {
        self.grenades.throw_power = power;
    }

    /// The kit's grenade throw power now (modifier 27's sum).
    pub(crate) fn throw_power(&self) -> f32 {
        self.grenades.throw_power
    }

    /// The bots' frag as this bot throws it: at its kit's throw power ([`arc::Grenade::thrown_with`]).
    pub(crate) fn frag_grenade(&self) -> arc::Grenade {
        arc::Grenade::bots().thrown_with(self.grenades.throw_power)
    }

    /// Rolls for a grenade refused this life because the kit held no frag.
    pub(crate) fn refused_no_frag(&self) -> u32 {
        self.grenades.refused_no_frag
    }

    /// Grenades thrown this life.
    pub(crate) fn grenades_thrown(&self) -> u8 {
        self.grenades.thrown
    }

    /// Play 20: now and then, with nothing seen, a grenade at the nearest
    /// place an enemy was seen holding an angle or sensed staying at. The
    /// throw is weighed ([`weigh_throw`]) once the chance has said yes; one
    /// that fails is not made, and the next place is weighed
    /// ([`pick_place`]), up to `grenade_places` of them, nearest first. How often, and how near the place it lands, goes by the
    /// tactics' skill ([`super::Situation::tactics_skill`]).
    pub(super) fn grenade_roll(&mut self, look: ThinkView, aim: &AimTuning, rng: &mut Rng) {
        if self.grenades.on_hold {
            return;
        }
        // [Gap 7] No grenade with both hands broken (0x2E40EC), while carrying a battery (0x2D8BB0), while throwing smoke,
        // or while busy reloading/switching weapons.
        if self.hands_broken(look.now) || look.me.carried.hands_full() || self.smoke.smoke_throw.is_some() || look.now < self.gun.busy_until {
            log::trace!(
                "reflex: grenade_roll skipped (hands_broken={}, carrying={}, smoke_throw={}, busy={})",
                self.hands_broken(look.now),
                look.me.carried.hands_full(),
                self.smoke.smoke_throw.is_some(),
                look.now < self.gun.busy_until
            );
            return;
        }
        let ThinkView {
            me,
            sit,
            memory,
            now,
        } = look;
        let (view, team) = (sit.view, sit.team);
        let c = &aim.combat;
        self.grenades.grenade_stats.thinks += 1;
        let no_frag = self.grenades.frags_left == Some(0);
        // [A170] A throw at a held spot the team has dropped since the roll is given up before the press
        // ([A260] once the key has gone down the throw goes).
        if let Some(throw) = self.grenades.throw
            && let Some(id) = throw.spot
            && !throw.released
            && throw.pressed.is_none()
            && !team.is_some_and(|team| team.orders.threat.held.iter().any(|line| line.id == id))
        {
            self.grenades.grenade_stats.held_dropped[usize::from(throw.pressed.is_some())] += 1;
            self.grenades.throw = None;
            self.grenades.throw_notes.push(format!(
                "holds a grenade back at ({:.1}, {:.1}, {:.1}): the held spot was dropped",
                throw.at.x, throw.at.y, throw.at.z
            ));
        }
        let ordered = self.grenades.throw_order.filter(|&(_, until)| now < until);
        if ordered.is_none() {
            self.grenades.throw_order = None;
        }
        let target_throw_ok = self.engage.target.is_some_and(|target_who| {
            !self.hit_since(now.saturating_sub(1_000))
                && memory
                    .seen(target_who, now, view.clock)
                    .is_some_and(|t| t.at().distance_xz(me.feet) >= 12.0)
                && (ordered.is_some()
                    || team.is_some_and(|team| team.orders.threat.held.iter().any(|l| l.shooter == target_who)))
        });
        let busy = if self.grenades.throw.is_some() {
            Some(0)
        } else if self.engage.target.is_some() && !target_throw_ok {
            Some(1)
        } else if self.grenades.thrown >= c.grenades {
            Some(2)
        } else if now < self.grenades.next_grenade_roll
            && !self.grenades.breach_throw_until.is_some_and(|until| now < until)
            && ordered.is_none()
        {
            Some(3)
        } else {
            None
        };
        if let Some(reason) = busy {
            // [measure] A sensed held spot that this think could not roll for.
            if team.is_some_and(|team| {
                team.orders.threat
                    .held
                    .iter()
                    .any(|line| line.seen.is_some_and(|sensed| now.saturating_sub(sensed) <= super::super::threat::SENSED_MS))
            }) {
                self.grenades.grenade_stats.held_busy[reason] += 1;
            }
            return;
        }
        let held = self
            .looks.held
            .iter()
            .map(|(_, at, _)| (*at, PlaceSource::Held));
        // A man whom every map shows staying camps there; one man, one place, so not where the senses have him camping too.
        let stay = team.and_then(TeamKnowledge::marked_stay);
        let camps = self
            .looks.camps
            .iter()
            .filter(|camp| camp.last >= camp.since + c.camp_ms && stay.is_none_or(|stay| stay.who != camp.who))
            .map(|camp| camp.at)
            .chain(stay.map(|stay| stay.at))
            .map(|at| (at, PlaceSource::Camp));
        // A teammate near the place or on his way there, or an enemy whom it is not to wake: no throw to weigh
        // (the blast is weighed, once the chance has said yes).
        let wakes = |at: Vec3| {
            let mut unaware = memory.tracks().iter().filter(|track| self.protection.unaware.contains(&track.who));
            unaware.any(|track| track.at.distance_xz(at) < c.grenade_friend_m)
        };
        let spares = |at: Vec3| friend_in_blast(me, view, at, c).is_some() || thing_in_blast(me, view, at, c) || wakes(at);
        // [G1] The places a teammate decided to throw at lately.
        let claims: Vec<Vec3> = team
            .filter(|_| c.grenade_claim_m > 0.0)
            .map(|team| {
                team.throws_of_others(me.place, now, c.grenade_claim_ms)
                    .map(|claim| claim.at)
                    .collect()
            })
            .unwrap_or_default();
        let claimed = |at: Vec3| claims.iter().any(|k| k.distance_xz(at) < c.grenade_claim_m);
        let mut dropped = 0;
        let sensed: Vec<(Vec3, PlaceSource)> = held.chain(camps).collect();
        let mut places: Vec<(Vec3, PlaceSource)> = sensed
            .into_iter()
            .filter(|(at, _)| {
                if !((c.grenade_m.0..=c.grenade_m.1).contains(&at.distance_xz(me.feet))
                    && !spares(*at))
                {
                    return false;
                }
                let hit = claimed(*at);
                dropped += u32::from(hit);
                !hit
            })
            .collect();
        // [G1] Where the senses last gave an enemy that is not in sight
        // now, if it is no older than `grenade_track_ms`.
        for track in memory.tracks() {
            let Some((at, sensed)) = track.own else {
                continue;
            };
            let age = now.saturating_sub(sensed);
            if age < c.grenade_track_gap_ms
                || age > c.grenade_track_ms
                || track.error_m > c.grenade_track_error_m
                || !(c.grenade_m.0..=c.grenade_m.1).contains(&at.distance_xz(me.feet))
                || places.iter().any(|(held, _)| held.distance_xz(at) < c.camp_m)
                || spares(at)
            {
                continue;
            }
            if claimed(at) {
                dropped += 1;
                continue;
            }
            let source = if track.sight_since.is_some() || track.source == Source::Seen {
                PlaceSource::Lost
            } else {
                PlaceSource::Heard
            };
            places.push((at, source));
        }
        // [A170] The held spots whose shooter the team sensed on them lately: the camper the team cannot see.
        self.grenades.spot_shooters.clear();
        // [measure] How far a held spot of the team got in this think (0 none).
        let mut furthest = 0;
        if let Some(team) = team {
            // Held-spot frags accept a 10 s sensing window (longer than the 5 s kill-attribution
            // `SENSED_MS` cliff) so Breach `throw_first` and follow-up frags still fire reliably.
            const HELD_FRAG_SENSED_MS: u32 = 10_000;
            for line in &team.orders.threat.held {
                furthest = furthest.max(1);
                let on_it = line
                    .seen
                    .is_some_and(|sensed| now.saturating_sub(sensed) <= HELD_FRAG_SENSED_MS);
                if !on_it {
                    continue;
                }
                furthest = furthest.max(2);
                let reach = frag_max_reach(me, line.at.y, c, &self.frag_grenade());
                if !(c.grenade_m.0..=reach).contains(&line.at.distance_xz(me.feet)) {
                    continue;
                }
                furthest = furthest.max(3);
                if line.covers(me.feet) {
                    continue;
                }
                furthest = furthest.max(4);
                let near_non_track = places
                    .iter()
                    .any(|(at, src)| !src.is_track() && at.distance_xz(line.at) <= c.camp_m);
                if near_non_track || spares(line.at) {
                    continue;
                }
                furthest = furthest.max(5);
                if claimed(line.at) {
                    self.grenades.grenade_stats.claimed += 1;
                    continue;
                }
                furthest = 6;
                // Upgrade any nearby Lost/Heard track entry to PlaceSource::Spot instead of
                // letting the lower-chance track shadow the held spot.
                let mut upgraded = false;
                places.retain(|(at, src)| {
                    if src.is_track() && at.distance_xz(line.at) <= c.camp_m {
                        upgraded = true;
                        false
                    } else {
                        true
                    }
                });
                if upgraded {
                    log::debug!(
                        "reflex: bot {} upgrades nearby track frag place to held Spot {} at {} ms",
                        me.place,
                        line.id,
                        now
                    );
                }
                places.push((line.at, PlaceSource::Spot));
                self.grenades.spot_shooters.push((line.at, line.shooter, line.id));
            }
            for stage in 0..furthest {
                self.grenades.grenade_stats.held_funnel[stage] += 1;
            }
        }
        // A thing that a mission has him destroy is thrown at as at a place that he is told to.
        for order_at in ordered.map(|(at, _)| at).into_iter().chain(self.looks.mark.map(|mark| mark.foot)) {
            let reach = frag_max_reach(me, order_at.y, c, &self.frag_grenade());
            if (c.grenade_m.0..=reach).contains(&order_at.distance_xz(me.feet))
                && !spares(order_at)
                && !claimed(order_at)
                && !places
                    .iter()
                    .any(|(at, src)| *src == PlaceSource::Spot && at.distance_xz(order_at) <= c.camp_m)
            {
                places.retain(|(at, src)| !src.is_track() || at.distance_xz(order_at) > c.camp_m);
                places.push((order_at, PlaceSource::Order));
            }
        }
        self.grenades.grenade_stats.claimed += dropped;
        if places.is_empty() {
            return;
        }
        if no_frag {
            // A roll with a place in range that the kit cannot throw: refused (counted once), and the next one waits as a
            // roll would have.
            self.grenades.refused_no_frag += 1;
            self.grenades.next_grenade_roll = now.saturating_add(grenade_roll_cooldown_ms(c.grenade_roll_ms, sit.tactics_skill));
            return;
        }
        self.grenades.grenade_stats.held_funnel[6] += u32::from(furthest == 6);
        // Explicit squad orders first, then held spots, then the nearest.
        let order = |a: &(Vec3, PlaceSource), b: &(Vec3, PlaceSource)| {
            (a.1 != PlaceSource::Order)
                .cmp(&(b.1 != PlaceSource::Order))
                .then((a.1 != PlaceSource::Spot).cmp(&(b.1 != PlaceSource::Spot)))
                .then(a.0.distance_xz(me.feet).total_cmp(&b.0.distance_xz(me.feet)))
        };
        places.sort_by(order);
        self.grenades.next_grenade_roll = now.saturating_add(grenade_roll_cooldown_ms(c.grenade_roll_ms, sit.tactics_skill));
        self.grenades.grenade_stats.rolls += 1;
        for (_, source) in &places {
            self.grenades.grenade_stats.places[source.index()] += 1;
        }
        let Some(&(_, lead)) = places.first() else {
            return;
        };
        let chance = match lead {
            PlaceSource::Order => 1.0,
            // [fix-team 5 T7] Times the skill's share: no new draw (the roll below is the one there was).
            PlaceSource::Spot => c.grenade_at_held * self.grenades.held_frag_share.0,
            source if source.is_track() => c.grenade_track_chance,
            _ => c.grenade_chance,
        };
        if rng.unit() >= chance {
            self.grenades.grenade_stats.chance_no += 1;
            return;
        }
        let hold_ms = c.grenade_hold.draw(rng);
        let floor = mix(aim.error_deg, sit.tactics_skill.get()).to_radians();
        let error = (floor * (rng.unit() - 0.5), floor * 0.5 * (rng.unit() - 0.5));
        self.start_throw(&look, c, &places, error, hold_ms);
    }

    /// Play 20: the first of `places` (nearest first) whose throw passes
    /// every check, begun as a throw, else the nearest place's note.
    fn start_throw(
        &mut self,
        look: &ThinkView,
        c: &CombatTuning,
        places: &[(Vec3, PlaceSource)],
        error: (f32, f32),
        hold_ms: u32,
    ) {
        let ThinkView { me, sit, .. } = *look;
        let view = sit.view;
        let mesh = self.aim.sight.ground();
        let spots: Vec<Vec3> = places.iter().map(|(at, _)| *at).collect();
        let grenade = self.frag_grenade();
        let stats = &mut self.grenades.grenade_stats;
        let picked = over_ground(mesh.as_deref(), spots[0].y, |ground| {
            pick_place_noting(&ThrowFrom { me, view, error, c, hold_ms, ground, grenade }, &spots, |i, verdict| {
                let source = places[i].1.index();
                stats.weighed[source] += 1;
                match verdict {
                    Ok(pick) => stats.passed[source][pick.kind()] += 1,
                    Err(why) => {
                        stats.refused[source][why.index()] += 1;
                    }
                }
            })
        });
        match picked {
            Ok((at, pick)) => {
                self.begin_throw(look, at, pick, places, error, hold_ms, false, None);
            }
            Err((at, Refuse::Thrower)) => {
                if let Some((stand, step)) = self.recover_throw(look, c, at, error, hold_ms, mesh.as_deref()) {
                    self.begin_throw(look, at, ArcPick::Flat, places, error, hold_ms, stand, step);
                } else {
                    self.hold_back(at, Refuse::Thrower);
                }
            }
            Err((at, why)) => self.hold_back(at, why),
        }
    }

    #[allow(clippy::too_many_arguments, reason = "the throw it begins: each is a field of `Throw`")]
    fn begin_throw(
        &mut self,
        look: &ThinkView,
        at: Vec3,
        pick: ArcPick,
        places: &[(Vec3, PlaceSource)],
        error: (f32, f32),
        hold_ms: u32,
        stand: bool,
        step: Option<ThrowStep>,
    ) {
        self.grenades.throw_claim = Some(at);
        let source = places
            .iter()
            .find(|(place, _)| *place == at)
            .map_or(PlaceSource::Held, |(_, source)| *source);
        self.grenades.throw = Some(Throw {
            at,
            started: look.now,
            hold_ms,
            pressed: None,
            error,
            released: false,
            pitch: None,
            pick,
            source,
            spot: self
                .grenades.spot_shooters
                .iter()
                .find(|(spot, ..)| *spot == at)
                .filter(|_| source == PlaceSource::Spot)
                .map(|(.., id)| *id),
            push_safe: look.sit.tactics.is_none_or(|t| t.fine_goal(at, look.now, look.sit.side)),
            stand,
            step,
        });
    }

    /// Bounded stand-to-throw and lateral `±1.1 m` step-out recovery (`<= 2` extra `weigh_throw` arc checks total)
    /// when a frag was refused with [`Refuse::Thrower`]. Pre-filters offsets with zero BVH rays via `grid.locate && fine_goal`.
    fn recover_throw(
        &self,
        look: &ThinkView,
        c: &CombatTuning,
        at: Vec3,
        error: (f32, f32),
        hold_ms: u32,
        mesh: Option<&mapdata::RayTree>,
    ) -> Option<(bool, Option<ThrowStep>)> {
        const STEP_OUT_M: f32 = 1.1;
        const STEP_TIMEOUT_MS: u32 = 1_200;
        const MAX_EXTRA_CHECKS: u32 = 2;

        let ThinkView { me, sit, now, .. } = *look;
        let view = sit.view;
        let mut checks_left = MAX_EXTRA_CHECKS;

        over_ground(mesh, at.y, |ground| {
            let can_stand_here = sit.tactics.is_none_or(|tactics| {
                tactics
                    .world
                    .grid
                    .locate(me.feet, 1.5)
                    .is_none_or(|node| tactics.world.grid.can_stand(node))
            });
            if me.crouched() && !me.capsule_crouched && can_stand_here && checks_left > 0 {
                checks_left -= 1;
                let standing = me.as_standing();
                if weigh_throw(&ThrowFrom { me: &standing, view, error, c, hold_ms, ground, grenade: self.frag_grenade() }, at, true).is_ok() {
                    return Some((true, None));
                }
            }
            let tactics = sit.tactics?;
            let dx = at.x - me.feet.x;
            let dz = at.z - me.feet.z;
            let len = dx.hypot(dz);
            if len < 1e-3 || checks_left == 0 {
                return None;
            }
            let perp = Vec3::new(-dz / len, 0.0, dx / len);
            for sign in [1.0_f32, -1.0] {
                if checks_left == 0 {
                    break;
                }
                let raw = me.feet + perp * (STEP_OUT_M * sign);
                let Some(node) = tactics.world.grid.locate(raw, 1.0) else {
                    continue;
                };
                let pos = tactics.world.grid.position(node);
                // [Research] On a leash, a step out only onto a stand of its unit (`leash.rs`).
                if !tactics.fine_goal(pos, now, sit.side)
                    || tactics.in_spawn_area(pos, None)
                    || sit.leashed.is_some_and(|leashed| !leashed.holds(pos))
                {
                    continue;
                }
                checks_left -= 1;
                let stepped = PlaceView { feet: pos, ..me.as_standing() };
                if weigh_throw(&ThrowFrom { me: &stepped, view, error, c, hold_ms, ground, grenade: self.frag_grenade() }, at, true).is_ok() {
                    return Some((
                        true,
                        Some(ThrowStep { at: pos, deadline: now.saturating_add(STEP_TIMEOUT_MS) }),
                    ));
                }
            }
            None
        })
    }

    /// Play 20: the view is held for a grenade or smoke: from the key's press to the
    /// launch and `grenade_look_after_ms` more (the grenade leaves along the
    /// view then). The play's use of something waits for it
    /// ([`super::super::drive::Gates::using`]).
    pub(crate) fn view_held(&self) -> bool {
        self.grenades.throw.is_some_and(|throw| throw.pressed.is_some())
            || self
                .smoke.smoke_throw
                .is_some_and(|t| !matches!(t.phase, SmokePhase::Turning))
    }

    /// Whether a frag or smoke throw is currently active (including pre-press turning).
    pub(crate) fn throwing_or_smoking(&self) -> bool {
        self.grenades.throw.is_some() || self.smoke.smoke_throw.is_some()
    }

    /// Cancels any unpressed (`Turning` / pre-pin-pull) frag or smoke throw when an emergency
    /// override (`grenade_threat`, `carrier_strike`, `unstick`) takes over; never cancels an
    /// already-pressed/pinned throw. Returns whether an unpressed throw was cancelled.
    pub(crate) fn cancel_unpressed_throw(&mut self, reason: &str) -> bool {
        let mut cancelled = false;
        if self.grenades.throw.is_some_and(|t| t.pressed.is_none()) {
            log::debug!("reflex: cancelling unpressed frag throw on {reason}");
            self.grenades.throw = None;
            cancelled = true;
        }
        if let Some(t) = self.smoke.smoke_throw.filter(|t| matches!(t.phase, SmokePhase::Turning)) {
            log::debug!("reflex: cancelling unpressed smoke throw ({:?}) on {reason}", t.plan.for_use);
            self.smoke.smoke_throw = None;
            self.smoke.smoke_notes.push(format!("gave up a smoke for {:?}: {reason}", t.plan.for_use));
            cancelled = true;
        }
        cancelled
    }

    /// [G2] The arc for `throw`'s place searched again from where the
    /// thrower stands now, when the chosen arc failed for what is in the way
    /// (`why`) and `grenade_repick` is on: the new arc, or none (counted).
    pub(super) fn repick(
        &mut self,
        mesh: Option<&mapdata::RayTree>,
        throw: &Throw,
        me: &PlaceView,
        view: &MatchView,
        c: &CombatTuning,
        why: Refuse,
    ) -> Option<ArcPick> {
        if !matches!(why, Refuse::Thrower | Refuse::Wall | Refuse::Off) {
            return None;
        }
        let pick = over_ground(mesh, throw.at.y, |ground| {
            weigh_place(&ThrowFrom { me, view, error: throw.error, c, hold_ms: throw.hold_ms, ground, grenade: self.frag_grenade() }, throw.at)
        })
        .ok();
        self.grenades.grenade_stats.rechecks[usize::from(pick.is_none())] += 1;
        pick
    }

    /// [A260] A refusal of a throw that can no longer be taken back (`grenade_commit`, its key pressed): the arc found again
    /// for the place ([`Self::repick`]), else, when the view would hurt the thrower or a teammate (his blast, a steep wall
    /// near him, a teammate in it), one away from the place ([`away_arc`]); none: the view is kept (a place gone out of reach
    /// or a landing off it hurts nobody of the team). Counted a tick each in [`GrenadeStats::committed`] (`after`: between
    /// the let-go and the launch).
    #[allow(clippy::too_many_arguments, reason = "one step of `throwing`, cut out of it with what it reads there")]
    fn refind(
        &mut self,
        mesh: Option<&mapdata::RayTree>,
        throw: &Throw,
        me: &PlaceView,
        view: &MatchView,
        c: &CombatTuning,
        why: Refuse,
        after: bool,
        max_away_yaw_rad: f32,
    ) -> Option<ArcPick> {
        self.grenades.grenade_stats.committed[usize::from(after)] += 1;
        let found = match self.repick(mesh, throw, me, view, c, why) {
            Some(pick) => Some((pick, 2)),
            None if matches!(why, Refuse::Thrower | Refuse::Wall | Refuse::Mate(..) | Refuse::Thing) => {
                over_ground(mesh, throw.at.y, |ground| {
                    away_arc(&ThrowFrom { me, view, error: throw.error, c, hold_ms: throw.hold_ms, ground, grenade: self.frag_grenade() }, throw.at, max_away_yaw_rad)
                })
                .map(|pick| (pick, 3))
            }
            None => None,
        };
        self.grenades.grenade_stats.committed[found.map_or(4, |(_, k)| k)] += 1;
        found.map(|(pick, _)| pick)
    }

    /// [measure] A throw under way given up at the press or in the hold:
    /// counted by reason, then as [`Self::hold_back`].
    fn give_up(&mut self, at: Vec3, why: Refuse) {
        self.grenades.grenade_stats.given_up[why.index()] += 1;
        self.hold_back(at, why);
    }

    /// Play 20: a throw not made, or given up: the note ("holds a grenade
    /// back at (x, y, z): <reason>").
    fn hold_back(&mut self, at: Vec3, why: Refuse) {
        self.grenades.throw = None;
        self.grenades.throw_notes.push(format!(
            "holds a grenade back at ({:.1}, {:.1}, {:.1}): {}",
            at.x,
            at.y,
            at.z,
            why.why()
        ));
    }

    /// Play 20: one tick of a throw under way, which has the look and the
    /// hands: turn to the view that lands the grenade at the place; once
    /// it is on it, weigh the throw again and press; hold the key
    /// `hold_ms` (weighing it every tick, the key let go on a refusal: the
    /// client throws only once its weapon reaches the throw state; with
    /// `grenade_commit` the throw has started and is never given up, the view
    /// is turned to another arc instead, and weighed to the launch); let go
    /// of it, the throw counted; and keep the view, with the legs standing
    /// where the grenade leaves from, until it has left the hand
    /// (`arc::launch_after_ms` of its hold after the press) and `grenade_look_after_ms`
    /// more. `None`: the throw is over, given up or not made, and the tick
    /// goes on without it.
    pub(super) fn throwing(
        &mut self,
        mut throw: Throw,
        look: TickView<'_>,
        c: &CombatTuning,
        settle_s: f32,
        skill: f32,
    ) -> Option<Override> {
        const FRAG_ABORT_CLOSE_M: f32 = 10.0;
        let TickView { me, view, memory, now } = look;
        self.shots.held_ms = 0;
        self.gating.gates.bits |= gate::THROW;
        if me.carried.hands_full() || (self.hands_broken(now) && throw.pressed.is_none()) {
            log::debug!(
                "reflex: cancelling frag throw (carrying={}, hands_broken={})",
                me.carried.hands_full(),
                self.hands_broken(now)
            );
            self.grenades.throw = None;
            return None;
        }
        // Abort cleanly before pin pull if taking fresh damage or a visible enemy is within close
        // direct-LOS shooting range (<= 10 m) where returning fire beats pulling a pin.
        if throw.pressed.is_none() {
            let fresh_hit = self.hit_since(throw.started);
            let close_enemy = memory
                .all_seen(now, view.clock)
                .iter()
                .any(|t| t.at().distance_xz(me.feet) <= FRAG_ABORT_CLOSE_M);
            if fresh_hit || close_enemy {
                log::debug!(
                    "reflex: cancelling frag throw before press (fresh_hit={fresh_hit}, close_enemy={close_enemy})"
                );
                self.grenades.throw = None;
                return None;
            }
        }
        let Some(fuse) = grenade_fuse_ms() else {
            self.grenades.throw = None;
            return None;
        };
        // The pitch for the place from where the thrower stands now. Once the
        // key is let go the grenade leaves at the launch whatever he does:
        // the last pitch is held, not the look given back (a thrower who
        // stepped down in the hold, the place out of reach from there,
        // launched at the pitch of the walk after it: 1.1 m short in a
        // smoke).
        // [A260] A pressed throw that can no longer be taken back keeps its last pitch too.
        let thrower_view_storage;
        let thrower_me = if throw.stand && me.crouched() && throw.pressed.is_none() {
            thrower_view_storage = me.as_standing();
            &thrower_view_storage
        } else {
            me
        };
        let committed = throw.pressed.is_some();
        let mut pitch = match (throw_view_of(thrower_me, throw.at, c, throw.hold_ms, throw.pick, &self.frag_grenade()), throw.pitch) {
            (Some((_, pitch)), _) => pitch,
            (None, Some(last)) if throw.released || committed => last,
            (None, _) => {
                self.give_up(throw.at, Refuse::Reach);
                return None;
            }
        };
        throw.pitch = Some(pitch);
        if throw.pressed.is_none()
            && let Some(step) = throw.step
        {
            if me.feet.distance_xz(step.at) <= 0.45 {
                throw.step = None;
            } else if now >= step.deadline {
                self.grenades.throw = None;
                return None;
            } else {
                let eye = me.eye();
                self.grenades.throw = Some(throw);
                return Some(Override {
                    look_at: Some(throw_point(eye, bearing_to(thrower_me, throw.at, throw.hold_ms) + throw.pick.dyaw(), pitch, eye.distance_xz(throw.at))),
                    error: throw.error,
                    turn_time_s: Some(settle_s * 0.5),
                    keys: 0,
                    legs: Some(Legs {
                        at: step.at,
                        within_m: 0.35,
                        run: false,
                        crouch: false,
                        why: LegsWhy::ThrowStep,
                    }),
                    band_m: self.outrange.band,
                    ..Override::default()
                });
            }
        }
        let mesh = self.aim.sight.ground();
        let weigh = |mates: bool, pick: ArcPick| {
            over_ground(mesh.as_deref(), throw.at.y, |ground| match pick {
                ArcPick::Flat => weigh_throw(&ThrowFrom { me: thrower_me, view, error: throw.error, c, hold_ms: throw.hold_ms, ground, grenade: self.frag_grenade() }, throw.at, mates),
                ArcPick::Pitch { .. } | ArcPick::Yawed { .. } | ArcPick::Away { .. } => throw_view_of(thrower_me, throw.at, c, throw.hold_ms, pick, &self.frag_grenade())
                    .ok_or(Refuse::Reach)
                    .and_then(|v| {
                        let off_m = match pick {
                            ArcPick::Away { .. } => None,
                            _ => Some(c.grenade_search_off_m),
                        };
                        weigh_view(&ThrowFrom { me: thrower_me, view, error: throw.error, c, hold_ms: throw.hold_ms, ground, grenade: self.frag_grenade() }, throw.at, v, mates, off_m)
                    }),
            })
        };
        let eye = me.eye();
        let mut keys = 0;
        match throw.pressed {
            None if throw.stand && me.crouched() => {
                if now >= throw.started + c.grenade_give_up_ms {
                    self.grenades.grenade_stats.timeouts[usize::from(self.engage.target.is_some())][throw.pick.kind()] += 1;
                    self.grenades.throw = None;
                    return None;
                }
            }
            None if off_by(
                me,
                throw_point(eye, bearing_to(me, throw.at, throw.hold_ms) + throw.pick.dyaw(), pitch, eye.distance_xz(throw.at)),
                throw.error,
            )
                <= c.grenade_within_deg.to_radians() =>
            {
                // The trace again at the press, from where it stands now.
                if let Err(why) = weigh(true, throw.pick) {
                    // The arc found again for the place, the view to turn to it first.
                    let Some(pick) = self.repick(mesh.as_deref(), &throw, me, view, c, why) else {
                        self.give_up(throw.at, why);
                        return None;
                    };
                    throw.pick = pick;
                } else {
                    throw.pressed = Some(now);
                    keys = key::GRENADE;
                }
            }
            None if now >= throw.started + c.grenade_give_up_ms => {
                self.grenades.grenade_stats.timeouts[usize::from(self.engage.target.is_some())][throw.pick.kind()] += 1;
                self.grenades.throw = None;
                return None;
            }
            None => {}
            Some(pressed) => {
                let launch = pressed + arc::launch_after_ms(throw.hold_ms);
                let max_away_yaw = reachable_away_yaw_rad(launch.saturating_sub(now), skill);
                if now < pressed + throw.hold_ms {
                    // [A260] The throw has started: it goes, where the view is at the launch.
                    if let Err(why) = weigh(true, throw.pick)
                        && let Some(pick) = self.refind(mesh.as_deref(), &throw, me, view, c, why, false, max_away_yaw)
                    {
                        throw.pick = pick;
                        if let Some((_, turned)) = throw_view_of(me, throw.at, c, throw.hold_ms, pick, &self.frag_grenade()) {
                            pitch = turned;
                            throw.pitch = Some(turned);
                        }
                    }
                    keys = key::GRENADE;
                } else if !throw.released {
                    // Let go: thrown. The fuse runs from the press. Then
                    // in, after it goes off.
                    throw.released = true;
                    self.grenades.throw_order = None;
                    let blast = pressed + fuse;
                    if !matches!(throw.pick, ArcPick::Away { .. }) {
                        self.grenades.flushed_frag = Some((throw.spot, throw.at, blast));
                    }
                    self.grenades.let_go_at = Some(throw.at);
                    self.grenades.thrown += 1;
                    self.grenades.grenade_stats.nth[(self.grenades.thrown as usize - 1).min(2)] += 1;
                    self.grenades.grenade_stats.thrown_from[throw.source.index()] += 1;
                    self.grenades.grenade_stats.thrown_hold[match throw.hold_ms {
                        ms if ms <= arc::PULL_PIN_MS => 0,
                        ms if ms <= 1_000 => 1,
                        _ => 2,
                    }] += 1;
                    self.grenades.last_throw = Some(now);
                    let from = blast + c.grenade_push_after_ms;
                    if !throw.push_safe
                        || throw.source.is_track()
                        || matches!(throw.source, PlaceSource::Spot | PlaceSource::Order)
                    {
                        self.grenades.grenade_stats.pushes_skipped += 1;
                    } else {
                        self.maneuver.push = Some(Push {
                            toward: throw.at,
                            from,
                            until: from + c.grenade_push_ms.1.saturating_sub(c.grenade_push_ms.0),
                            run: false,
                            why: LegsWhy::AfterGrenade,
                        });
                    }
                    self.grenades.throw_notes.push(format!(
                        "throws a grenade at ({:.1}, {:.1}, {:.1}), blast at {blast}{}",
                        throw.at.x,
                        throw.at.y,
                        throw.at.z,
                        match self.grenades.spot_shooters.iter().find(|(at, ..)| *at == throw.at) {
                            Some((_, shooter, _)) if throw.source == PlaceSource::Spot => format!(" (at a held spot of shooter {shooter})"),
                            _ => String::new(),
                        }
                    ));
                    // [G624] Where it is to rest by the rule in use and by the other one: the view of the let-go.
                    let landing = throw_view_of(me, throw.at, c, throw.hold_ms, throw.pick, &self.frag_grenade()).and_then(|(yaw, pitch)| {
                        over_ground(mesh.as_deref(), throw.at.y, |ground| {
                            arc::Flight::thrown_by(self.frag_grenade(), &planned_thrower(me, throw.hold_ms), yaw + throw.error.0, pitch + throw.error.1)
                                .landing(ground)
                        })
                    });
                    if let Some(landing) = landing {
                        let apart = (landing.rest - landing.rolled).length();
                        self.grenades.grenade_stats.rest_apart[REST_APART_M.iter().take_while(|&&m| apart >= m).count()] += 1;
                        let (r, o) = (landing.rest, landing.rolled);
                        self.grenades.throw_notes.push(format!(
                            "its grenade first touches ({:.1}, {:.1}, {:.1}) and rests at ({:.1}, {:.1}, {:.1}) ({:?}), at ({:.1}, {:.1}, {:.1}) by the old roll: {apart:.1} m apart",
                            landing.contact.point.x,
                            landing.contact.point.y,
                            landing.contact.point.z,
                            r.x,
                            r.y,
                            r.z,
                            landing.rule,
                            o.x,
                            o.y,
                            o.z
                        ));
                    }
                } else if committed && now < launch {
                    // [A260] Weighed to the launch: the grenade leaves along the view then, whatever the key does, and
                    // the thrower's own step can have put a face before it since the let-go.
                    if let Err(why) = weigh(true, throw.pick)
                        && let Some(pick) = self.refind(mesh.as_deref(), &throw, me, view, c, why, true, max_away_yaw)
                    {
                        throw.pick = pick;
                        if let Some((_, turned)) = throw_view_of(me, throw.at, c, throw.hold_ms, pick, &self.frag_grenade()) {
                            pitch = turned;
                            throw.pitch = Some(turned);
                        }
                    }
                }
                if now >= launch + c.grenade_look_after_ms && throw.released
                {
                    self.grenades.throw = None;
                    return None;
                }
            }
        }
        self.grenades.throw = Some(throw);
        Some(Override {
            look_at: Some(throw_point(eye, bearing_to(me, throw.at, throw.hold_ms) + throw.pick.dyaw(), pitch, eye.distance_xz(throw.at))),
            error: throw.error,
            turn_time_s: Some(settle_s * 0.5),
            keys,
            legs: (throw.pressed.is_some() || throw.stand).then_some(Legs {
                at: me.feet,
                within_m: 1.0,
                run: false,
                crouch: if throw.stand { false } else { me.crouched() },
                why: LegsWhy::Throwing,
            }),
            band_m: self.outrange.band,
            ..Override::default()
        })
    }
}
