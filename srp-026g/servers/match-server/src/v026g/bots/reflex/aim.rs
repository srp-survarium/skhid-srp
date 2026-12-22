//! The reflex's aim: the sights (when they come up, and where first), the look at the target's parts, the aim's error and wander.

use mapdata::Vec3;
use serde::{Deserialize, Serialize};
use survarium::v026g::weapons::Optic;

use crate::v026g::drive::key;
use super::super::aimpoint::PartsLook;
use super::super::guns::Gun;
use super::super::kin::{wrap, yaw_of};
use super::super::know::{LookOutcome, Memory, Miss};
use super::super::rng::Rng;
use super::super::tuning::{AimTuning, CombatTuning, SenseTuning};
use super::super::view::{MatchView, PlaceView};
use super::Reflex;
use super::target::nearest_heard_or_told;

/// The factor on the error angles with the sights `optic` at aim progress `progress` (0 not aimed, 1 aimed in): the
/// camera's zoom `1 + (target - 1) x progress` (every sight's: scopes and iron sights).
pub(super) fn zoom_error_factor(optic: Optic, progress: f32) -> f32 {
    let target = match optic {
        Optic::Scope { zoom } | Optic::Iron { zoom } => zoom,
    };
    1.0 + (target - 1.0) * progress.clamp(0.0, 1.0)
}

/// [`CombatTuning::gate_from_client`]: the client's gates on the sights, as fx-grid read them from the 0.26g exe.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ClientGate {
    /// After the input that ends the sprint (the aim, the fire, the sprint let go), no sights and no shot until the sprint
    /// lexeme's end event (weapon+0x5EC back to 6, 0x2E25C0), ms: its 0.3 s blend (0x336628, const 0x921804; 0x3B6A90 times
    /// the event at the transition's start + the blend), every weapon, no config key. PROVEN (fx-grid round 2).
    pub(crate) sprint_out_ms: u32,
    /// After a jump's press, no sights and no shot through its clips, ms: the take-off clip 800 ms and the landing 400 ms
    /// (the clips PROVEN, the total LIKELY, for a standing jump; a moving one GUESS 1.2-1.35 s; a sprint's jump also keeps
    /// the sprint's gate). fx-grid round 2.
    pub(crate) jump_ms: u32,
}

impl Default for ClientGate {
    fn default() -> Self {
        Self { sprint_out_ms: 300, jump_ms: 1_200 }
    }
}

/// [fix-move, owner-16 rows 1-3] [`CombatTuning::sights_up`]'s last corner, from live players (`wsl-out/routes/hr12`: the AIM,
/// FIRE and JUMP key runs of 237 recordings of matches with humans only, at least 6 alive, and their 1 s worlds; script
/// `traces-20261028/fix-move/scripts/live_aim_before_contact_v1.py`, 29,841 first shots after 5 s without one).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct SightsUpWindow {
    /// The enemy's place at most this far, m: 9 of 10 live humans' sights that were up at their first shot went up with the
    /// nearest enemy within 49.3 m (p90 of 22,489; p50 21.9 m). The bot's own weapon's shot reach still caps it.
    pub(super) max_m: f32,
    /// A corner of the route ahead counts while it is within this long of the walk cap (`kin`: 3.5 m/s, PROVEN), ms: 9 of 10
    /// live humans' sights that were up at their first shot had gone up at most 1,558 ms before it (p50 435 ms).
    lead_ms: u32,
}

impl Default for SightsUpWindow {
    fn default() -> Self {
        Self { max_m: 49.3, lead_ms: 1_558 }
    }
}

/// The walk cap, m/s: `default.player` `walk_fwd` 3.71 (rev 76, `kin`).
const SIGHTS_WALK_MPS: f32 = mapdata::controller::jump::WALK_CAP_MS;

impl SightsUpWindow {
    /// How far along the route a corner counts, m.
    pub(super) fn lead_m(self) -> f32 {
        self.lead_ms as f32 / 1000.0 * SIGHTS_WALK_MPS
    }
}

/// [fix-move] At most this many corners of the route ahead are tested for a sight of the heard place, each think (a ray each).
pub(crate) const SIGHTS_CORNERS: usize = 2;

/// [A393, fix-move] Where the sights-up enemy's place is in sight from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SightsFrom {
    /// The bot's eye now: he may show at once.
    Eye,
    /// A corner of the route within [`SightsUpWindow::lead_m`]: the last corner before he may show.
    Corner,
}

/// [A393, fix-move] The sights-up enemy the think picked ([`SightsUp::pick`]): his track's place, when it was sensed, until when
/// it counts (the memory's track lifetime), and where it is in sight from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SightsUp {
    pub(super) at: Vec3,
    pub(super) sensed: u32,
    pub(super) until: u32,
    pub(super) from: SightsFrom,
}

impl SightsUp {
    /// The nearest Heard or Told track sensed within `fresh_ms` and within the window's `max_m` and `reach_m` (the bot's own
    /// weapon's shot reach) of the eye's feet, when its place (at the chest's height) is in sight of the eye or of one of the
    /// first [`SIGHTS_CORNERS`] corners of the route ahead within the window's lead (at the eye's height over the corner).
    /// `sees(from, to)` is the sight ray (the caller's budget; a ray refused is no sight).
    pub(crate) fn pick(
        memory: &Memory,
        eye: Vec3,
        feet: Vec3,
        corners: &[Vec3],
        (window, reach_m, fresh_ms): (SightsUpWindow, f32, u32),
        now: u32,
        mut sees: impl FnMut(Vec3, Vec3) -> bool,
    ) -> Option<SightsUp> {
        let (at, sensed) = nearest_heard_or_told(memory, feet, now, fresh_ms, reach_m.min(window.max_m))?;
        let target = at + Vec3::new(0.0, SIGHTS_CHEST_M, 0.0);
        let until = sensed.saturating_add(fresh_ms);
        if sees(eye, target) {
            bench!(sights_up_counts::picked(sights_up_counts::Pick::Eye));
            return Some(SightsUp { at, sensed, until, from: SightsFrom::Eye });
        }
        let up = eye.y - feet.y;
        let lead_m = window.lead_m();
        let mut walked = 0.0;
        let mut last = feet;
        for &corner in corners.iter().take(SIGHTS_CORNERS) {
            walked += last.distance_xz(corner);
            if walked > lead_m {
                break;
            }
            if sees(corner + Vec3::new(0.0, up, 0.0), target) {
                bench!(sights_up_counts::picked(sights_up_counts::Pick::Corner));
                return Some(SightsUp { at, sensed, until, from: SightsFrom::Corner });
            }
            last = corner;
        }
        bench!(sights_up_counts::picked(sights_up_counts::Pick::NotInSight));
        None
    }
}

/// The height the sights-up look is aimed at over the track's place, m (the reflex's look at a heard enemy, as before).
pub(super) const SIGHTS_CHEST_M: f32 = 1.3;

/// [fix-move, owner-16 rows 1-3] Why the sights-up aim yields this tick ([`Reflex::set_sights_yield`], set by the driver from the
/// route ahead): the view goes along the walk, no aim key, so the body may sprint where its way needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SightsYield {
    /// A riser or a sprint climb of the route ahead (`Route::riser_ahead`): sprinted into.
    Riser,
    /// A route jump ahead, or the motor lined up for one or in it.
    Jump,
}

/// [fix-move] The sights-up counts: thinks that picked an enemy by where his place is in sight from, or found it in sight of
/// neither; ticks aimed by that pick; ticks it yielded by the reason.
#[cfg(test)]
pub(crate) mod sights_up_counts {
    use std::sync::atomic::{AtomicU64, Ordering};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) enum Pick {
        Eye,
        Corner,
        NotInSight,
    }

    static PICKS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
    static AIMED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
    static YIELDS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    pub(super) fn picked(pick: Pick) {
        PICKS[pick as usize].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn aimed(from: super::SightsFrom) {
        AIMED[from as usize].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn yielded(why: super::SightsYield) {
        YIELDS[why as usize].fetch_add(1, Ordering::Relaxed);
    }

    /// Picks [eye, corner, in sight of neither], aimed ticks [eye, corner], yielded ticks [riser, jump].
    pub(crate) fn counts() -> ([u64; 3], [u64; 2], [u64; 2]) {
        let load = |a: &AtomicU64| a.load(Ordering::Relaxed);
        (PICKS.each_ref().map(load), AIMED.each_ref().map(load), YIELDS.each_ref().map(load))
    }
}

/// [measure] A bot's own numbers at a shot (A228, the fire gate): when (ms), its target's distance (m), how far its view was from
/// where it meant to aim (the gate's test, `off_by`: his chest moved by its aim error), the gate's bound that tick, and its aim
/// error's size (the larger of its two angles), degrees. What the shot's view was off his chest is the bench's; these split it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FireAim {
    pub(crate) at: u32,
    pub(crate) distance: f32,
    pub(crate) off_deg: f32,
    pub(crate) within_deg: f32,
    pub(crate) error_deg: f32,
}

/// A target lost to its sight ending (not to his death): in which ping
/// band of the target ([`super::super::polls::ping_band`]), and whether a burst
/// was cut by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Lapse {
    pub(crate) band: usize,
    pub(crate) cut: bool,
}

/// How far the view of `me` is off looking at `point` (plus `error`),
/// radians.
pub(super) fn off_by(me: &PlaceView, point: Vec3, error: (f32, f32)) -> f32 {
    let eye = me.eye();
    let (dx, dz) = (point.x - eye.x, point.z - eye.z);
    let want_yaw = yaw_of([dx, dz]) + error.0;
    let want_pitch = (point.y - eye.y).atan2(dx.hypot(dz)) + error.1;
    wrap(want_yaw - me.yaw)
        .abs()
        .max((want_pitch - me.pitch).abs())
}

/// Audit issue 8: whether `gun`'s cone from the hip (the weapon's base and
/// the player's stance and movement value times its hip multiplier,
/// `survarium::v026g::weapons`) keeps the shots on a body `distance` away:
/// `hip_cone_share` of its half within `body_half_m` of him. Moving as the
/// game reads it, from the keys (forward xor back, left xor right), or
/// `strafing` (it side-steps to fire).
pub(super) fn hip_cone_fits(me: &PlaceView, gun: &Gun, strafing: bool, distance: f32, c: &CombatTuning) -> bool {
    use survarium::v026g::weapons::{Stance, character_dispersion};
    let keys = me.keys;
    let fb = keys & (key::FORWARD | key::BACK);
    let lr = keys & (key::LEFT | key::RIGHT);
    let stance = Stance {
        crouched: keys & key::CROUCH != 0,
        moving: strafing
            || fb == key::FORWARD
            || fb == key::BACK
            || lr == key::LEFT
            || lr == key::RIGHT,
        sprinting: keys & key::SPRINT != 0,
        jumping: keys & key::JUMP != 0,
        aimed: false,
    };
    let d = &gun.dispersion;
    let cone = d.cone_deg(character_dispersion().of(stance, d), 0.0, false);
    (cone * 0.5 * c.hip_cone_share).to_radians().tan() * distance <= c.body_half_m
}

/// How far `body` goes along its speed from the time the view has it for
/// ([`PlaceView::known_at`]) to the tick `now`, at most `most_ms` (and back
/// at most two ticks, for a bot decided past `now`).
pub(in crate::v026g::bots) fn lead(body: &PlaceView, now: u32, most_ms: u32) -> Vec3 {
    let back = (super::super::encode::LEAD_TICKS * survarium::v026g::match_msgs::TICK_MS) as i64;
    let ms = (i64::from(now) - i64::from(body.known_at)).clamp(-back, i64::from(most_ms));
    let s = ms as f32 / 1000.0;
    Vec3::new(body.velocity[0] * s, 0.0, body.velocity[1] * s)
}

/// The turn rate, yaw and pitch, radians a second, of the line from
/// `me`'s eye to `point` as `velocity` (the target's, on the ground) and
/// `me`'s own move them: what a turn follows to stay on a steady target.
pub(in crate::v026g::bots) fn bearing_rate(me: &PlaceView, point: Vec3, velocity: [f32; 2]) -> (f32, f32) {
    const DT: f32 = 0.05;
    let to = point - me.eye();
    let rel = [velocity[0] - me.velocity[0], velocity[1] - me.velocity[1]];
    let next = to + Vec3::new(rel[0] * DT, 0.0, rel[1] * DT);
    let angles = |v: Vec3| (yaw_of([v.x, v.z]), v.y.atan2(v.x.hypot(v.z)));
    if to.x.hypot(to.z) <= 0.3 {
        return (0.0, 0.0);
    }
    let (yaw0, pitch0) = angles(to);
    let (yaw1, pitch1) = angles(next);
    (wrap(yaw1 - yaw0) / DT, (pitch1 - pitch0) / DT)
}

impl Reflex {
    /// [A302 camper calibration, bench only] The share of targets the stand-in camper aims at the head first
    /// (`SRP_BENCH_CAMPER_HEAD`).
    #[cfg(test)]
    pub(crate) fn bench_head_share(&mut self, share: Option<f32>) {
        self.aim.sight.set_head_share(share);
    }

    /// [A302 camper calibration, bench only] Since when the stand-in camper holds his scope, or none
    /// (`SRP_BENCH_CAMPER_SCOPED`): it counts toward his aim-in ([`Self::aim_from`]).
    #[cfg(test)]
    pub(crate) fn bench_scoped(&mut self, since: Option<u32>) {
        self.aim.bench_scoped_since = since;
    }

    /// [`CombatTuning::gate_from_client`] When the client lets the sights come up by `gate`: the sprint's end and
    /// `sprint_out_ms`, a reload's or a switch's end (`busy_until`), and for a gun that chambers a round (a bolt, a pump)
    /// the chambering's end.
    pub(super) fn aim_open(&self, gate: ClientGate) -> u32 {
        let sprint = self.footwork.sprinted_at.map_or(0, |at| at + gate.sprint_out_ms);
        let jump = self.footwork.jumped_at.map_or(0, |at| at + gate.jump_ms);
        let chambered = if self.held_gun().chamber_ms > 0 { self.mirror.ready_at.ceil() as u32 } else { 0 };
        sprint.max(jump).max(self.gun.busy_until).max(chambered)
    }

    /// The aim-in's start for an aim pressed at `since`: not before [`Self::aim_open`].
    pub(super) fn aim_from(&self, since: u32, c: &CombatTuning) -> u32 {
        let from = since.max(self.aim_open(c.gate_from_client));
        // [A302 camper calibration, bench only] A held scope's start when earlier (`SRP_BENCH_CAMPER_SCOPED`).
        #[cfg(test)]
        if let Some(scoped) = self.aim.bench_scoped_since {
            return from.min(scoped);
        }
        from
    }

    /// [measure] Its own numbers at its last shot, if any (A228).
    #[cfg(test)]
    pub(crate) fn fire_aim(&self) -> Option<FireAim> {
        self.aim.fire_aim
    }

    /// [measure] [A241] Its ticks with the trigger held and the aim sway taken back, and the degrees taken back in all.
    pub(crate) fn sway_taken(&self) -> (u32, f32) {
        self.aim.sway_taken
    }

    /// [A241] What its host says of the client's aim sway, each tick before [`Self::tick`].
    pub(crate) fn set_client_sway(&mut self, sway: super::super::recoil::ClientSway) {
        self.aim.client_sway = sway;
    }

    /// [A393, fix-move] The enemy the sights go up at, each think ([`SightsUp::pick`]; `None`: none at the last corner).
    pub(crate) fn set_sights_up(&mut self, pick: Option<SightsUp>) {
        self.sights_up.sights_up_pick = pick;
    }

    /// [fix-move] Why the sights-up aim yields this tick (the driver's, from the route ahead; `None`: it does not).
    pub(crate) fn set_sights_yield(&mut self, why: Option<SightsYield>) {
        self.sights_up.sights_yield = why;
    }

    /// [aimpoint] Before each [`Self::tick`]: which parts of the target
    /// show from the bot's eyes on `world`'s bullet mesh, and his sight told
    /// to `memory` ([`Self::sight_tick`]). A reflex never told this (no
    /// map) aims at the chest and holds no shot for the world.
    #[cfg(test)]
    pub(crate) fn look(
        &mut self,
        me: &PlaceView,
        view: &MatchView,
        world: &std::sync::Arc<mapdata::World>,
        memory: &mut Memory,
        sense: &SenseTuning,
        now: u32,
    ) {
        let off = super::super::tuning::SmokeTuning::default();
        self.look_through(me, view, world, memory, sense, &off, now);
    }

    /// [`Self::look`] through the match's smoke as the team's `smoke` tuning
    /// reads it ([`super::super::smoke::Clouds::veil`]): parts behind a cloud do not
    /// show, and a target just lost in one may be sprayed ([`super::super::aimpoint::Aim::Spray`],
    /// continuing fire only).
    #[allow(clippy::too_many_arguments, reason = "the tick's sight: each from another owner, and the memory it writes")]
    pub(crate) fn look_through(
        &mut self,
        me: &PlaceView,
        view: &MatchView,
        world: &std::sync::Arc<mapdata::World>,
        memory: &mut Memory,
        sense: &SenseTuning,
        smoke: &super::super::tuning::SmokeTuning,
        now: u32,
    ) {
        self.new_life(me);
        self.smoke.smoke_tuning = smoke.clone();
        memory.set_sight_target(self.engage.target);
        let looked = self.aim.sight.update(me, self.engage.target, view, world, smoke, now);
        // One note when the aim's look first finds its target behind smoke.
        let smoked = looked.is_some_and(|look| look.fresh && look.look == PartsLook::Smoke);
        if smoked && !self.smoke.smoke_lost {
            if let Some(who) = self.engage.target {
                self.smoke.smoke_notes.push(format!("lost player {who} to smoke (the aim's look)"));
            }
            #[cfg(test)]
            super::super::smoke::tally::add(me.side, super::super::smoke::tally::Event::AimLost);
        }
        if looked.is_some_and(|look| look.fresh) {
            self.smoke.smoke_lost = smoked;
        }
        self.sight_tick(me, view, memory, sense, looked);
    }

    /// The target's sight at this tick, told to the memory
    /// ([`Memory::looked`]). Range, view (at the yaw `me` has now) and life
    /// are checked at every tick; whether some part shows is the aim's
    /// look, every `LOOK_AGAIN_MS`, whose rays are cast anyway: so a
    /// visible target costs no ray more, and a look not due is untested,
    /// the sight keeping its state. No random draw, no team call-out
    /// (that is a think's).
    fn sight_tick(
        &self,
        me: &PlaceView,
        view: &MatchView,
        memory: &mut Memory,
        sense: &SenseTuning,
        looked: Option<super::super::aimpoint::TargetLook>,
    ) {
        let Some(target) = self.engage.target else {
            return;
        };
        let Some(since) = memory
            .tracks()
            .iter()
            .find(|t| t.who == target)
            .and_then(|t| t.sight_since)
        else {
            return;
        };
        let outcome = match view.place(target) {
            None => LookOutcome::Failed(Miss::Dead),
            Some(enemy) => match super::super::sense::gate(me, enemy, since, sense) {
                Err(miss) => LookOutcome::Failed(miss),
                Ok(()) => match looked {
                    Some(look) if look.fresh => match look.look {
                        PartsLook::Shows => {
                            #[cfg(test)]
                            super::super::smoke::tally::record_seen(me, enemy, view.clock);
                            LookOutcome::Seen
                        }
                        PartsLook::Smoke => LookOutcome::Failed(Miss::Smoke),
                        PartsLook::Hidden => LookOutcome::Failed(Miss::Blocked),
                    },
                    _ => LookOutcome::Untested,
                },
            },
        };
        let at = view.place(target).map_or(Vec3::ZERO, |p| p.feet);
        memory.looked(target, at, outcome, view.clock);
    }

    /// [measure] The lapse of the last tick, if its target's sight ended.
    pub(crate) fn take_lapse(&mut self) -> Option<Lapse> {
        self.aim.lapse.take()
    }

    /// The heal habit: the item's key goes out this tick, over whatever the
    /// bot does (a use changes no hand, no speed and holds no fire: PROVEN for
    /// the medkit, `medkit::action` 0x33D700, `inventory::action` 0x2FCAA0;
    /// LIKELY for the bandages and the antitoxin, the same kind-1 path). Not
    /// for a carrier, whose hands the battery has (`process_quick_slots`
    /// 0x2D8DA0), nor in a grenade throw. The cover walk it owes begins at
    /// the next think ([`Self::heal_cover`]).
    /// Clears the tracked ADS start time when an outer movement stage (such as `Pace::Escape`) strips `key::AIM`.
    pub(crate) fn clear_aim(&mut self) {
        self.aim.aim_since = None;
    }

    /// The aim's wander, one tick on: a mean-reverting walk whose spread is
    /// `spread_deg` (the skill's `wander_deg`, settled with the time on target
    /// when [`Settle`] says; the pitch's half) and which comes back in about
    /// `wander_s`.
    pub(super) fn wander_step(&mut self, aim: &AimTuning, spread_deg: f32, rng: &mut Rng) {
        let spread = spread_deg.max(0.0).to_radians();
        let a = (self.moment.tick_ms as f32 / 1000.0 / aim.wander_s.max(0.01)).min(1.0);
        // Uniform shocks (a spread of 1/sqrt(12)) scaled to keep the walk's
        // spread at `spread`.
        let shock = spread * (2.0 * a - a * a).sqrt() * 12f32.sqrt();
        self.aim.wander.0 += -self.aim.wander.0 * a + shock * (rng.unit() - 0.5);
        self.aim.wander.1 += -self.aim.wander.1 * a + 0.5 * shock * (rng.unit() - 0.5);
    }
}
