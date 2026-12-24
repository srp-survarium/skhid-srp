//! The fire gates ([`gate`]): why a tick fired no shot, and the two that hold a shot back for an enemy that cannot be hurt and for
//! broken hands.

use crate::v026g::drive::key;
use super::super::tuning::AimTuning;
use super::super::view::{Place, PlaceView};
use super::{Override, Reflex};

/// [measure] The fire gates: why a tick fired no shot. A tick's
/// [`Gates::bits`] has a bit for each gate that failed, the outer ones
/// (the bot's: getting unstuck, the play, a jump held, a use) first, then
/// the reflex's in the order its fire step tests them. Nothing decides by
/// them; the bench's gate tally and the trace read them.
pub(crate) mod gate {
    /// Getting unstuck had the keys: the reflex did not run.
    pub(crate) const UNSTICK: u32 = 1 << 0;
    /// The play allows no fire (a carrier, a put-in).
    pub(crate) const PLAY: u32 = 1 << 1;
    /// A jump held (`JUMP_HOLD_MS`), by the jump's source.
    pub(crate) const JUMP_ROUTE: u32 = 1 << 2;
    pub(crate) const JUMP_HOP: u32 = 1 << 3;
    pub(crate) const JUMP_UNSTICK: u32 = 1 << 4;
    pub(crate) const JUMP_OTHER: u32 = 1 << 5;
    /// A use in reach had the view: the reflex's shot given back.
    pub(crate) const USING: u32 = 1 << 6;
    /// A grenade throw had the look and the hands.
    pub(crate) const THROW: u32 = 1 << 7;
    /// A threat's look (a hit's shooter, a near shot).
    pub(crate) const THREAT: u32 = 1 << 8;
    /// No seen target.
    pub(crate) const NO_TARGET: u32 = 1 << 9;
    /// The view farther off than `within_deg`.
    pub(crate) const WITHIN: u32 = 1 << 10;
    /// The reaction after noticing (`first_shot_at`).
    pub(crate) const REACTION: u32 = 1 << 11;
    /// A reload, or the switch to the pistol, under way.
    pub(crate) const RELOAD: u32 = 1 << 12;
    pub(crate) const SWITCH: u32 = 1 << 13;
    /// No round in the weapon.
    pub(crate) const ROUNDS: u32 = 1 << 14;
    /// Farther than the weapon's range.
    pub(crate) const RANGE: u32 = 1 << 15;
    /// The hip cone does not fit and the sights are not up: running (no
    /// aim while it runs), or the aim-in under way.
    pub(crate) const RUNNING: u32 = 1 << 16;
    pub(crate) const AIMING_IN: u32 = 1 << 17;
    /// A teammate in the line of fire.
    pub(crate) const FRIEND: u32 = 1 << 18;
    /// `clear_shot`: no part of him shows; the view's ray hits the world;
    /// the aim's ray does.
    pub(crate) const HIDDEN: u32 = 1 << 19;
    pub(crate) const VIEW_RAY: u32 = 1 << 20;
    pub(crate) const AIM_RAY: u32 = 1 << 21;
    /// Every gate passed, an automatic weapon between its bursts.
    pub(crate) const PAUSE: u32 = 1 << 22;
    /// Every gate passed, the trigger did not take it (a weapon of a round a
    /// press between its presses).
    pub(crate) const TRIGGER: u32 = 1 << 23;
    /// The tick cut a burst short (a gate failed before `burst_until`).
    pub(crate) const CUT: u32 = 1 << 24;
    /// [measure] The restarts, in place of the gate they split:
    /// `NO_TARGET` with its last target lost within [`super::LOST_MS`]
    /// ([`super::Gates::target`] is him); `REACTION` at a target taken again
    /// within that of losing it; `AIMING_IN` at a target whose sights were
    /// up before.
    pub(crate) const LOST: u32 = 1 << 25;
    pub(crate) const REACTION_AGAIN: u32 = 1 << 26;
    pub(crate) const AIMING_AGAIN: u32 = 1 << 27;
    /// The shot waits for the aim to settle ([`super::Settle::WanderAndPolicy`]).
    pub(crate) const SETTLING: u32 = 1 << 28;

    /// The gates' names, in their order.
    pub(crate) const NAMES: [(u32, &str); 29] = [
        (UNSTICK, "unstick"),
        (PLAY, "play"),
        (JUMP_ROUTE, "jump_route"),
        (JUMP_HOP, "jump_hop"),
        (JUMP_UNSTICK, "jump_unstick"),
        (JUMP_OTHER, "jump_other"),
        (USING, "using"),
        (THROW, "throw"),
        (THREAT, "threat"),
        (NO_TARGET, "no_target"),
        (LOST, "lost"),
        (WITHIN, "within"),
        (REACTION, "reaction"),
        (REACTION_AGAIN, "reaction_again"),
        (RELOAD, "reload"),
        (SWITCH, "switch"),
        (ROUNDS, "rounds"),
        (RANGE, "range"),
        (RUNNING, "running"),
        (AIMING_IN, "aiming_in"),
        (AIMING_AGAIN, "aiming_again"),
        (SETTLING, "settling"),
        (FRIEND, "friend"),
        (HIDDEN, "hidden"),
        (VIEW_RAY, "view_ray"),
        (AIM_RAY, "aim_ray"),
        (PAUSE, "pause"),
        (TRIGGER, "trigger"),
        (CUT, "cut"),
    ];

    /// The names of `bits`, in order.
    pub(crate) fn names(bits: u32) -> Vec<&'static str> {
        NAMES
            .iter()
            .filter(|(bit, _)| bits & bit != 0)
            .map(|(_, name)| *name)
            .collect()
    }
}

/// [measure] One tick's fire gates ([`gate`]): the tick, the gates that
/// failed, and the target the reflex aimed at.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Gates {
    pub(crate) at: u32,
    pub(crate) bits: u32,
    pub(crate) target: Option<Place>,
}

/// [measure] A target lost this long ago, ms, counts as lost a moment
/// ([`gate::LOST`], [`gate::REACTION_AGAIN`]).
pub(crate) const LOST_MS: u32 = 1000;

/// [measure] A gate trace note per bot and target at most this often, ms.
const GATE_NOTE_MS: u32 = 1000;
/// [measure] ... once its view has been this long on a seen target, within
/// `fire_within_deg` + [`GATE_NOTE_SLACK_DEG`], with no shot, ms.
const GATE_NOTE_AFTER_MS: u32 = 300;
const GATE_NOTE_SLACK_DEG: f32 = 2.0;

impl Reflex {
    /// [measure] The fire gates of the last tick it ran or was kept from
    /// running ([`gate`]).
    pub(crate) fn gates(&self) -> Gates {
        self.gating.gates
    }

    /// [measure] The gate trace note made since the last call (with
    /// `tracing`), if any.
    pub(crate) fn take_gate_note(&mut self) -> Option<serde_json::Value> {
        self.gating.gate_note.take()
    }

    /// [measure] The gates of the tick at `now`: those noted already this
    /// tick are kept, an earlier tick's dropped.
    pub(super) fn gate_tick(&mut self, now: u32) -> &mut Gates {
        if self.gating.gates.at != now {
            self.gating.gates = Gates {
                at: now,
                ..Gates::default()
            };
        }
        &mut self.gating.gates
    }

    pub(crate) fn outer_gates(&mut self, now: u32, play_off: bool, jump_held: bool) {
        let jump = self.jump_gate();
        let g = self.gate_tick(now);
        if play_off {
            g.bits |= gate::PLAY;
        }
        if jump_held {
            g.bits |= jump;
        }
    }

    /// [measure] Getting unstuck had the keys at `now`: no tick ran.
    pub(crate) fn skipped_tick(&mut self, now: u32) {
        self.gate_tick(now).bits |= gate::UNSTICK;
    }

    /// [measure] A use in reach took the view at `now`: the shot given back.
    pub(crate) fn gate_using(&mut self, now: u32) {
        self.gate_tick(now).bits |= gate::USING;
    }

    /// [measure] A jump pressed (`by`: "route", "hop", "unstick") starts a
    /// hold: its source, for the hold's ticks.
    pub(crate) fn jumped(&mut self, by: &str) {
        self.gating.jump_by = match by {
            "route" => gate::JUMP_ROUTE,
            "hop" => gate::JUMP_HOP,
            "unstick" => gate::JUMP_UNSTICK,
            _ => gate::JUMP_OTHER,
        };
    }

    /// [measure] The source of the jump held, as a gate.
    fn jump_gate(&self) -> u32 {
        if self.gating.jump_by == 0 {
            gate::JUMP_OTHER
        } else {
            self.gating.jump_by
        }
    }

    /// [measure] The jump held took this tick's trigger at `now`.
    pub(crate) fn gate_jump(&mut self, now: u32) {
        let jump = self.jump_gate();
        self.gate_tick(now).bits |= jump;
    }

    /// [Gap 8] The enemies that cannot be hurt and until when (`Bots::share_protection`).
    pub(crate) fn set_protected(&mut self, protected: Vec<(Place, u32)>) {
        self.protection.protected = protected;
    }

    /// [patch 179] [measure] Its protected enemies that truly fired in their life (`Bots::share_protection`, the bench's
    /// count only).
    #[cfg(test)]
    pub(crate) fn set_shooters(&mut self, shooters: Vec<Place>) {
        self.protection.shooters = shooters;
    }

    /// It neither fires at one of `unaware`, whatever it sees of them, nor throws a grenade near him.
    pub(crate) fn leaves_alone(&mut self, unaware: Vec<Place>) {
        self.protection.unaware = unaware;
    }

    /// [Gap 8] Whether `who` cannot be hurt at `now`.
    pub(in crate::v026g::bots) fn unhurtable(&self, who: Place, now: u32) -> bool {
        self.protection.protected.iter().any(|&(place, until)| place == who && now < until)
    }

    /// [Gap 8] [measure] Ticks a shot was held off a protected target.
    #[cfg(test)]
    pub(super) fn protected_held(&self) -> u32 {
        self.protection.protected_held
    }

    /// [Gap 7] Its hands as a trusted world shows them.
    pub(crate) fn set_hands(&mut self, hands: super::super::hands::Hands) {
        self.broken_hands.hands_world = hands;
    }

    /// [Gap 7] Both hands broken at `now`: no aim, no grenade.
    pub(super) fn hands_broken(&self, now: u32) -> bool {
        self.broken_hands.hands_world.broken(now)
    }

    /// [Gap 7] Both hands broken at `now` and the weapon in hand two-handed: no fire, no reload.
    pub(super) fn weapon_refused(&self, now: u32) -> bool {
        self.hands_broken(now) && super::super::hands::double_handed(self.held_gun().item)
    }

    /// [Gap 7] [measure] Ticks its keys were gated by broken hands.
    #[cfg(test)]
    pub(super) fn hands_gated(&self) -> u32 {
        self.broken_hands.hands_gated
    }

    /// [Gap 8] No shot at a target a hit cannot hurt: the trigger let go (its counted rounds given back).
    pub(super) fn protection_gate(&mut self, over: &mut Override, now: u32) {
        #[cfg(test)]
        if self.engage.target.is_some_and(|target| self.unhurtable(target, now)) {
            super::super::protection::held::targeted();
        }
        if over.fire && self.engage.target.is_some_and(|target| self.unhurtable(target, now)) {
            over.fire = false;
            self.hold_fire(now);
            self.protection.protected_held += 1;
            #[cfg(test)]
            super::super::protection::held::count(self.engage.target.is_some_and(|target| self.protection.shooters.contains(&target)));
        }
    }

    /// [Gap 7] The keys the client refuses with both hands broken taken off: the aim always, the trigger with a two-handed
    /// weapon (its rounds given back to the ledger, [`Self::hold_fire`]).
    pub(super) fn hands_gate(&mut self, over: &mut Override, now: u32) {
        if !self.hands_broken(now) {
            return;
        }
        let mut gated = false;
        if over.keys & key::AIM != 0 {
            over.keys &= !key::AIM;
            self.aim.aim_since = None;
            gated = true;
        }
        if over.fire && self.weapon_refused(now) {
            over.fire = false;
            self.hold_fire(now);
            gated = true;
        }
        self.broken_hands.hands_gated += u32::from(gated);
    }

    /// [measure] With `tracing`, a gate note per target at most every
    /// [`GATE_NOTE_MS`]: when the view has been on a seen target (within
    /// its `within_deg` + [`GATE_NOTE_SLACK_DEG`]) for
    /// [`GATE_NOTE_AFTER_MS`] with no shot, or when a gate cut a burst
    /// short. It has every gate's value, not only the first that failed.
    #[allow(clippy::too_many_arguments, reason = "a trace note with one caller: what it writes")]
    pub(super) fn note_gates(
        &mut self,
        me: &PlaceView,
        (target, distance, off, within_deg): (Place, f32, f32, f32),
        (aimed_in, hip_fits, running, ads, range_m): (bool, bool, bool, bool, f32),
        (aimed, error, lift, blocked): (&super::super::aimpoint::Aim, (f32, f32), f32, Option<super::super::aimpoint::Blocked>),
        fired: bool,
        now: u32,
        aim: &AimTuning,
    ) {
        let near = off <= (within_deg + GATE_NOTE_SLACK_DEG).to_radians();
        if fired || !near {
            self.gating.on_since = None;
        } else if self.gating.on_since.is_none_or(|(who, _)| who != target) {
            self.gating.on_since = Some((target, now));
        }
        let bits = self.gating.gates.bits;
        let held = self
            .gating.on_since
            .is_some_and(|(_, since)| now >= since + GATE_NOTE_AFTER_MS);
        let due = self
            .gating.gate_noted
            .is_none_or(|(who, at)| who != target || now >= at + GATE_NOTE_MS);
        if !(due && (held || bits & gate::CUT != 0)) {
            return;
        }
        self.gating.gate_noted = Some((target, now));
        let c = &aim.combat;
        let round = |v: f32| (v * 1000.0).round() / 1000.0;
        let gun = self.hands().held().gun;
        let rounds = self.hands().held().rounds;
        let (ray, ray_m) = match blocked {
            None => (None, None),
            Some(super::super::aimpoint::Blocked::Hidden) => (Some("hidden"), None),
            Some(super::super::aimpoint::Blocked::View(m)) => (Some("view"), Some(round(m))),
            Some(super::super::aimpoint::Blocked::Aim(m)) => (Some("aim"), Some(round(m))),
        };
        self.gating.gate_note = Some(serde_json::json!({
            "t": now, "bot": me.place, "gates": gate::names(bits),
            "why": if bits & gate::CUT != 0 { "cut" } else { "no_shot" },
            "target": target, "distance": round(distance), "range_m": range_m,
            "off_deg": round(off.to_degrees()), "within_deg": round(within_deg),
            "on_ms": self.gating.on_since.map(|(_, since)| now - since),
            "first_shot_in": self.engage.first_shot_at as i64 - now as i64,
            "busy_in": self.gun.busy_until as i64 - now as i64,
            "busy": gate::names(self.gating.busy_why),
            "rounds": rounds,
            "ads": ads, "running": running,
            "aim_ms": self.aim.aim_since.map(|since| now - since),
            "aim_needs_ms": gun.aim_ms + c.aim_in_margin_ms, "aimed_in": aimed_in,
            "hip_fits": hip_fits,
            "pause_in": self.bursts.pause_until as i64 - now as i64,
            "burst_in": self.bursts.burst_until as i64 - now as i64,
            "friend": self.shots.held_for.map(|h| h.who),
            "shows": aimed.may_fire(), "spray": matches!(aimed, super::super::aimpoint::Aim::Spray(_)), "looked_ms": self.aim.sight.looked_ms(now),
            "ray": ray, "ray_m": ray_m, "lift": round(lift),
            "error": [round(error.0), round(error.1)],
        }));
    }
}
