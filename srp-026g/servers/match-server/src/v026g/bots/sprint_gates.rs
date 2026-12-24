//! [2e, owner-14 row 15] What the client's keys cannot do, for the reckoned body ([`super::kin::SprintGates`],
//! [`super::kin::SpeedTerms::LegsStagger`]).
//!
//! The client (PROVEN, `sprint-jump-re/FINDINGS.md` 1.4 and 1.8): `base_player::can_sprint` 0x2DBF40 takes no sprint while the
//! hands' `can_sprint` (0x2E3A10) refuses (the aim transition not at exactly 0, so for the gun's `aim_time` after AIM goes up; the
//! weapon not idle: a reload) or a stagger is on (|player+0x300| > 1e-5 at 0x2DBFE5); a reload takes the sights down, so AIM held
//! through it does not slow the body. `hit_impl` 0x2D9B90 queues each hit's stopping speed; the update 0x2DBCD0 writes
//! -min(sum of the hits younger than `stagger_duration` 0.5 s, `max_stagger` 0.5) into the movement factor.
//!
//! The reckoning moved by keys and legs only: on the owner's 14 recordings 1,313 walking-class worlds over 0.2 m were a sprint
//! the client refused (911 a reload, 116 an aim-out), 2,615 AIM held through a reload, 2,086 a hit's stagger
//! (`drift-walking-rootcause.md` C, D, E; PROVEN). The bot knows its own reloads and its gun's aim time ([`OwnGates`], set by
//! the driver); every body's hits come with the worlds (`m_recent_hits`, the world's clock) ([`Stagger`]).

use crate::v026g::drive::key;

/// [Gap 5] A body's sprint and aim gates as a world saves them, every body's (a human's too): what `base_player::can_sprint`
/// 0x2DBF40 and the hands' `can_sprint` 0x2E3A10 read at the world. Read once at the world's boundary (`driven.rs`, from
/// srp-validate's typed views); the reckoning's use is [`super::body`]'s. The stamina's low flag is not here: it comes with the
/// stamina record (`stamina::Saved`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WorldGates {
    /// The controller's `m_is_sprinting` (+204h, `bullet_character_controller::serialize` 0x7F7F0): the client's sprint state.
    pub(crate) sprinting: bool,
    pub(crate) hands: WorldHands,
}

/// [Gap 5] What the hands hold, for the sprint gate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum WorldHands {
    /// No gun has a user (no gun's state machine saved with a user: a battery, a grenade, a swap's gap).
    NoGun,
    /// The one gun with a user.
    Gun(GunGate),
    /// More than one gun saved with a user, or an aim transition outside the client's values: the gate is not known.
    Unread,
}

/// [Gap 5] The gun in hands' gate: its state machine's state, its aim transition, the sprint clip it waits for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GunGate {
    pub(super) state: HandsState,
    pub(super) aim: AimAt,
    /// `m_sprint_animation_to_wait_for` (+5ECh; srp-validate `InHand::sprint_animation_to_wait_for`, `None` for 6).
    pub(super) sprint_wait: Option<u8>,
    /// [register #24] `m_aimed` (+5E8h; srp-validate `InHand::aimed`): the aim state that picks the aimed movement class
    /// (`kin::AimGates`).
    pub(super) aimed: bool,
}

/// [Gap 5] The gun's state machine's state as the sprint gate tells them apart (`can_sprint` 0x2E3A10 takes idle, and melee
/// while a sprint clip is awaited).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HandsState {
    Idle,
    Reloading,
    /// The melee state (srp-validate `StateData::Melee`: its index moves by gun).
    Melee,
    /// Show, hide, fire, chamber, throw.
    Busy,
}

impl HandsState {
    /// From the gun's saved state: its index ([`super::guns::GunAt::of_index`], idle 2 and reload 3 on every gun) and its
    /// data's class (melee's).
    fn of(in_hand: &srp_validate::world::InHand) -> Self {
        if matches!(in_hand.state(), srp_validate::world::StateData::Melee { .. }) {
            return Self::Melee;
        }
        match super::guns::GunAt::of_index(in_hand.state_index()) {
            super::guns::GunAt::Idle => Self::Idle,
            super::guns::GunAt::Reloading => Self::Reloading,
            super::guns::GunAt::Busy => Self::Busy,
        }
    }
}

/// [Gap 5] The gun's aim transition (`m_aim_progress`, weapon +5FCh): the hands' `can_sprint` needs its current value at
/// exactly 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum AimAt {
    /// Settled at 0.
    Down,
    /// Under way (`m_start_transition_time_in_ms` saved).
    Moving {
        /// Its target is 1 (up), else 0.
        target_up: bool,
        /// `m_current_value`.
        current: f32,
        /// `m_start_transition_time_in_ms` RAW, on the weapon tick's clock (0x2E1C76 stores weapon +5A4h, from
        /// `weapon_core::tick` 0x2E09E0), not the world's: its link to the world's clock is not traced.
        start_weapon_ms: u32,
        /// `m_transition_time`, as saved.
        transition_time: f32,
    },
    /// Settled at 1.
    Up,
}

impl AimAt {
    /// From the saved transition: `None` for values the client does not use (a target other than 0 or 1, a settled value
    /// other than 0 or 1).
    fn of(aim: &srp_validate::world::Transition) -> Option<Self> {
        Self::of_parts(
            aim.current_value().get(),
            aim.target_value().get(),
            aim.transition_time().get(),
            aim.start_transition_time_ms(),
        )
    }

    fn of_parts(current: f32, target: f32, transition_time: f32, start_transition_time_ms: Option<u32>) -> Option<Self> {
        match start_transition_time_ms {
            // The 0.26g client leaves `start_transition_time_ms` populated after aiming down finishes at 0.0 -> 0.0.
            Some(_) if target == 0.0 && current == 0.0 => Some(Self::Down),
            Some(start) => {
                let target_up = match target {
                    1.0 => true,
                    0.0 => false,
                    _ => return None,
                };
                Some(Self::Moving {
                    target_up,
                    current,
                    start_weapon_ms: start,
                    transition_time,
                })
            }
            None => match current {
                0.0 => Some(Self::Down),
                1.0 => Some(Self::Up),
                _ => None,
            },
        }
    }
}

impl WorldHands {
    /// From the place's guns by slot (`PlaceWorld::guns`): the one saved with a user ([`Self::Unread`] for more than one).
    pub(crate) fn of(guns: &[(u8, srp_validate::world::WeaponState)]) -> Self {
        let mut held = guns.iter().filter_map(|(_, gun)| gun.in_hand());
        let Some(in_hand) = held.next() else {
            return Self::NoGun;
        };
        if held.next().is_some() {
            return Self::Unread;
        }
        match AimAt::of(&in_hand.aim_progress()) {
            Some(aim) => Self::Gun(GunGate {
                state: HandsState::of(&in_hand),
                aim,
                sprint_wait: in_hand.sprint_animation_to_wait_for().map(|s| s.get()),
                aimed: in_hand.aimed(),
            }),
            None => Self::Unread,
        }
    }
}

/// `stagger_duration`, ms (`default.player`'s `stagger_params`, PROVEN).
const STAGGER_MS: u32 = 500;
/// `max_stagger`: the most the hits take off the speed factor (PROVEN).
const STAGGER_MAX: f32 = 0.5;
/// Reloads kept, the newest last: the reckoning replays at most a few seconds of ticks.
const RELOADS_KEPT: usize = 4;
/// Hits kept, the newest last.
const HITS_KEPT: usize = 16;

/// A world-observed hands' sprint refusal held in [`OwnGates`]: active on `[since, until)` when bounded, or from `since` until a
/// later world clears it when `until` is `None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SprintHold {
    since: u32,
    until: Option<u32>,
    why: SprintRefusal,
}

/// A bot's own gates on its keys: its reloads (from the press to the magazine's end) and how long its sights take to come down.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct OwnGates {
    /// (from, until) ms, the newest last.
    reloads: Vec<(u32, u32)>,
    /// The gun in hands' `aim_time`, ms: after AIM goes up the sprint waits this long.
    aim_out_ms: u32,
    /// [A364 P10] The bot's reckoned bar's low flag: `can_sprint` 0x2DBF40 refuses the sprint under it (PROVEN,
    /// `docs/notes/sprint_state.md`).
    low_stamina: bool,
    /// [A388 (e)] A tube's reload loop the worlds show under way (`StateData::ShotgunReload`, state id 4): since this world's
    /// time, held until a world shows the gun out of it ([`Self::world_tube_reload`]).
    tube_since: Option<u32>,
    /// [Gap 5] The hands' sprint refusal the worlds show ([`WorldGates::refuses_sprint`]): since this world's time, held until
    /// its expiry or until a world shows it over ([`Self::world_sprint_refusal`]).
    refused_since: Option<SprintHold>,
    /// [register #24] Since when a world showed AIM held with the gun not aimed ([`WorldGates::refuses_aim`]): held until a world
    /// shows the gun aimed or AIM up ([`Self::world_aim_refusal`]).
    aim_refused_since: Option<u32>,
}

impl OwnGates {
    /// A reload from `from` until `until` (ms); the same reload again changes nothing.
    pub(super) fn reload(&mut self, from: u32, until: u32) {
        if until <= from {
            return;
        }
        if let Some(kept) = self.reloads.iter_mut().find(|kept| kept.0 == from) {
            kept.1 = until;
            return;
        }
        if self.reloads.len() >= RELOADS_KEPT && self.reloads.first().is_some_and(|oldest| from < oldest.0) {
            return;
        }
        self.reloads.push((from, until));
        self.reloads.sort_unstable_by_key(|kept| kept.0);
        if self.reloads.len() > RELOADS_KEPT {
            self.reloads.remove(0);
        }
    }

    /// [A388 (e) gap 5] A world made at `at` shows the body's gun reloading with its reload clip ending at `until` (the world's
    /// mixing tree, F55; [`super::guns::ReloadClip`]): the client's reload runs from `at` at the latest until then. A kept
    /// reload under way at `at` ends at the clip's end (the world's word over a table's); else the span is kept anew. Returns
    /// whether the gates changed.
    pub(super) fn world_reload(&mut self, at: u32, until: u32) -> bool {
        if until <= at {
            return false;
        }
        if let Some(kept) = self.reloads.iter_mut().find(|kept| kept.0 <= at && at < kept.1) {
            let changed = kept.1 != until;
            kept.1 = until;
            return changed;
        }
        self.reload(at, until);
        true
    }

    pub(super) fn set_aim_out_ms(&mut self, ms: u32) {
        self.aim_out_ms = ms;
    }

    pub(super) fn set_low_stamina(&mut self, low: bool) {
        self.low_stamina = low;
    }

    pub(super) fn aim_out_ms(&self) -> u32 {
        self.aim_out_ms
    }

    /// Whether a reload is under way at `time`.
    fn reloading(&self, time: u32) -> bool {
        self.tube_since.is_some_and(|since| since <= time) || self.reloads.iter().any(|&(from, until)| from <= time && time < until)
    }

    /// [A388 (e)] A world made at `at` on a tube's reload loop: `true` while the world shows the gun in it. The loop's end is
    /// not in the world (its round clips are not read), so a loop seen under way is held until a world shows it over: exact
    /// at each world, at most one world's interval long past the loop's end. Returns whether the gates changed.
    pub(super) fn world_tube_reload(&mut self, at: u32, under_way: bool) -> bool {
        let was = self.tube_since;
        self.tube_since = match (was, under_way) {
            (Some(since), true) => Some(since),
            (None, true) => Some(at),
            (_, false) => None,
        };
        self.tube_since != was
    }

    /// The keys of a tick at `time` as the client takes them: a reload has the sights down (no AIM) and no sprint; the low
    /// stamina flag no sprint.
    pub(super) fn taken(&self, time: u32, keys: u32) -> u32 {
        let keys = if self.reloading(time) { keys & !(key::AIM | key::SPRINT) } else { keys };
        let refused = self.low_stamina
            || self
                .refused_since
                .is_some_and(|hold| hold.since <= time && hold.until.is_none_or(|until| time < until));
        if refused { keys & !key::SPRINT } else { keys }
    }

    /// [register #24] A world made at `at` shows the aim refused (AIM held, the gun not aimed: `refused`) or not. A refusal is held
    /// from its first world until a world shows it over: the aim's start is not in the world (the hands' own gate), so the hold
    /// is exact at each world and at most one world's interval long past its end. Returns whether the hold changed.
    pub(super) fn world_aim_refusal(&mut self, at: u32, refused: bool) -> bool {
        let was = self.aim_refused_since;
        self.aim_refused_since = match (was, refused) {
            (Some(since), true) => Some(since),
            (None, true) => Some(at),
            (_, false) => None,
        };
        self.aim_refused_since != was
    }

    /// [register #24] Whether the aim is held refused at `time` ([`Self::world_aim_refusal`]).
    pub(super) fn aim_refused(&self, time: u32) -> bool {
        self.aim_refused_since.is_some_and(|since| since <= time)
    }

    /// [Gap 5] A world made at `at` and the hands' sprint refusal it shows, if any ([`WorldGates::sprint_refusal_hold`]), optionally
    /// bounded until `until` (exclusive). When `until` is `None`, the refusal is held until a world shows it over; a refusal of
    /// another kind replaces it from this world. Returns whether the gates changed.
    pub(super) fn world_sprint_refusal(&mut self, at: u32, refusal: Option<SprintRefusal>, until: Option<u32>) -> bool {
        let was = self.refused_since;
        self.refused_since = match (was, refusal) {
            (_, Some(_)) if until.is_some_and(|u| u <= at) => None,
            (Some(kept), Some(seen)) if kept.why == seen && kept.until.is_none_or(|u| at < u) => {
                Some(SprintHold { since: kept.since, until, why: seen })
            }
            (_, Some(seen)) => Some(SprintHold { since: at, until, why: seen }),
            (_, None) => None,
        };
        self.refused_since != was
    }
}

/// [Gap 5] Why the hands refuse the sprint at a world, as the world shows it (`weapon_core::can_sprint` 0x2E3A10; PROVEN, exactness
/// reckoning-inputs §1 and the review of #1952).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SprintRefusal {
    /// The gun's state is show, hide, fire, chamber or throw: `can_sprint` wants idle (id 3).
    Busy,
    /// The melee state with no sprint clip awaited (+5ECh == 6): `can_sprint` takes melee (id 8) only with one.
    Melee,
    /// The aim transition not at exactly 0 (+5FCh, 0x2E3A1C..0x2E3A2F): up, or on its way up or down.
    Aim,
}

impl WorldGates {
    /// [Gap 5] The hands' sprint refusal this world proves, if any. The reload's is not here: #1946 holds it to the reload clip's end
    /// (`OwnGates::world_reload`, `world_tube_reload`). No gun with a user (a battery, a grenade, a swap's gap) and an unread gate
    /// prove nothing here (a battery's own refusal, `can_sprint` 0x397C20, is the carrier's: `body::Carried`), nor the gun's config
    /// flag (+5EAh) or the aim wish (0x2FC2A0), which the world does not carry.
    pub(super) fn refuses_sprint(&self) -> Option<SprintRefusal> {
        if self.sprinting {
            return None;
        }
        let WorldHands::Gun(gun) = self.hands else {
            return None;
        };
        match (gun.state, gun.sprint_wait, gun.aim) {
            (HandsState::Busy, _, _) => Some(SprintRefusal::Busy),
            (HandsState::Melee, None, _) => Some(SprintRefusal::Melee),
            (HandsState::Reloading, _, _) => None,
            (HandsState::Idle | HandsState::Melee, _, AimAt::Moving { .. } | AimAt::Up) => Some(SprintRefusal::Aim),
            (HandsState::Idle | HandsState::Melee, _, AimAt::Down) => None,
        }
    }

    /// The hands' sprint refusal and optional expiry (`[time, until)`) to hold in [`OwnGates`] for a world at `time` with world
    /// keys `keys` and known gun aim-out time `aim_out_ms`.
    ///
    /// `Busy` and `Melee` remain unbounded (`until = None`). For `Aim`:
    /// - When `AIM` is held and `aim_out_ms > 0`, returns `None`: while `AIM` stays held the movement model refuses sprint, and
    ///   after `AIM` is released `as_taken` strips `SPRINT` for `aim_out_ms` directly (avoiding a 1 Hz lockout). When `AIM` is
    ///   held with `aim_out_ms == 0` (e.g. humans), returns `Some((Aim, None))`.
    /// - When `AIM` is up and aiming down (`target_up: false, current > 0.0`), bounds by the remaining transition duration
    ///   `(current * transition_time * 1000.0).ceil()` (falling back to `aim_out_ms` if `transition_time` is non-finite or `<= 0`).
    /// - When `AIM` is up and `AimAt::Up` or `Moving { target_up: true, .. }`, bounds by `aim_out_ms` when `aim_out_ms > 0`.
    pub(super) fn sprint_refusal_hold(&self, time: u32, keys: u32, aim_out_ms: u32) -> Option<(SprintRefusal, Option<u32>)> {
        let why = self.refuses_sprint()?;
        if why != SprintRefusal::Aim {
            return Some((why, None));
        }
        let WorldHands::Gun(gun) = self.hands else {
            return None;
        };
        if keys & key::AIM != 0 {
            return (aim_out_ms == 0).then_some((SprintRefusal::Aim, None));
        }
        let until = match gun.aim {
            AimAt::Moving { target_up: false, current, transition_time, .. } if current.is_finite() && current > 0.0 => {
                let rem_ms = if transition_time.is_finite() && transition_time > 0.0 {
                    (current * transition_time * 1000.0).ceil() as u32
                } else {
                    aim_out_ms
                };
                (rem_ms > 0).then(|| time.saturating_add(rem_ms))
            }
            AimAt::Up | AimAt::Moving { .. } if aim_out_ms > 0 => Some(time.saturating_add(aim_out_ms)),
            _ => None,
        };
        Some((SprintRefusal::Aim, until))
    }
}

impl WorldGates {
    /// [register #24] Whether this world shows the aim refused for keys `keys` (the world's own): AIM held with the gun not aimed.
    /// `Some(false)`: AIM up, the gun aimed, a reload (its own gate takes the sights down), the sprint state (which AIM ends on
    /// its own, A318), or no gun with a user (the gun's hold is over; a battery carrier's class is `body::Carried`'s). `None`: an
    /// unread gate, which leaves a hold as it was.
    pub(super) fn refuses_aim(&self, keys: u32) -> Option<bool> {
        if keys & key::AIM == 0 || self.sprinting {
            return Some(false);
        }
        match self.hands {
            WorldHands::Gun(gun) => Some(gun.state != HandsState::Reloading && !gun.aimed),
            WorldHands::NoGun => Some(false),
            WorldHands::Unread => None,
        }
    }
}

/// [register #24] The worlds that showed the aim refused (AIM held, the gun not aimed), and those that changed a reckoned body's
/// hold (the match-end line). Decides nothing.
pub(super) mod world_aim_refusals {
    use super::super::counters::{here, take_all};

    pub(crate) fn seen(refused: bool, changed: bool) {
        here(|c| {
            c.world_aim_refusals[0].add(u64::from(refused));
            c.world_aim_refusals[1].add(u64::from(changed));
        });
    }

    /// (refused worlds, changes) since the last call, and zero again.
    pub(crate) fn take() -> (u64, u64) {
        here(|c| take_all(&c.world_aim_refusals)).into()
    }
}

/// [Gap 5] The worlds whose hands refused the sprint, by why (busy, melee, aim), and those that changed a reckoned body's gates
/// (the match-end line). Decides nothing.
pub(super) mod world_refusals {
    use super::super::counters::{Count, here, parts, take_all};

    parts! {
        by_why: [Count; 3],
        changed: Count,
    }

    pub(crate) fn seen(why: super::SprintRefusal, changed: bool) {
        here(|c| {
            c.world_refusals.by_why[why as usize].add(1);
            c.world_refusals.changed.add(u64::from(changed));
        });
    }

    /// ([busy, melee, aim], changed) since the last call, and zero again.
    pub(crate) fn take() -> ([u64; 3], u64) {
        here(|c| (take_all(&c.world_refusals.by_why), c.world_refusals.changed.take()))
    }
}

/// A body's hits as the worlds showed them: when (the world's ms) and each hit's stopping speed.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Stagger {
    hits: Vec<(u32, f32)>,
}

impl Stagger {
    /// A world's `m_recent_hits`: the list replaces what an older world showed (the client keeps its own queue).
    pub(super) fn seen(&mut self, hits: &[(u32, f32)]) {
        self.hits.clear();
        let from = hits.len().saturating_sub(HITS_KEPT);
        self.hits.extend(hits[from..].iter().copied().filter(|&(_, power)| power.is_finite() && power > 0.0));
    }

    /// The share the hits take off the speed factor at `time`: the hits younger than [`STAGGER_MS`] summed, at most
    /// [`STAGGER_MAX`]. [F4] A hit stamped at `time` itself is not in it yet (0 < age < 500 ms): the client's stagger node
    /// takes a hit on the step after its stamp (exactness S5: 1,571 worlds where a hit of the world's own time was counted a
    /// tick early).
    pub(super) fn share(&self, time: u32) -> f32 {
        self.hits
            .iter()
            .filter(|&&(at, _)| at < time && time < at + STAGGER_MS)
            .map(|&(_, power)| power)
            .sum::<f32>()
            .min(STAGGER_MAX)
    }

    /// Whether the client takes no sprint at `time` for a stagger.
    pub(super) fn on(&self, time: u32) -> bool {
        self.share(time) > 1e-5
    }
}

/// [A388 (e) gap 5] The worlds that showed a body reloading with its clip's end read, and those that changed its reckoned
/// body's gates (the match-end line). Decides nothing.
pub(super) mod world_reloads {
    use super::super::counters::{Count, here, parts};

    parts! {
        read: Count,
        changed: Count,
        not_read: Count,
        tube: Count,
    }

    pub(crate) fn read(changed: bool) {
        here(|c| {
            c.world_reloads.read.add(1);
            c.world_reloads.changed.add(u64::from(changed));
        });
    }

    /// A world showing a body in a tube's reload loop (held to the next world, [`super::OwnGates::world_tube_reload`]).
    pub(crate) fn tube() {
        here(|c| c.world_reloads.tube.add(1));
    }

    /// A body reloading in a world whose reload's end is not read (a cancelled clip, no clip in the tree).
    pub(crate) fn not_read() {
        here(|c| c.world_reloads.not_read.add(1));
    }

    /// (read, changed, not read, tube) since the last call, and zero again.
    pub(crate) fn take() -> (u64, u64, u64, u64) {
        here(|c| {
            let Parts { read, changed, not_read, tube } = &c.world_reloads;
            (read.take(), changed.take(), not_read.take(), tube.take())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [Gap 5] A world's hands refuse the sprint when the gun is busy, in melee with no sprint clip awaited, or with its aim not
    /// down; the refusal holds from that world until a world shows it over; a reload is #1946's and no gun proves nothing.
    #[test]
    fn a_worlds_hands_refusal_holds_until_a_world_shows_it_over() {
        let gun = |state, sprint_wait, aim| WorldGates { sprinting: false, hands: WorldHands::Gun(GunGate { state, aim, sprint_wait, aimed: false }) };
        assert_eq!(gun(HandsState::Busy, None, AimAt::Down).refuses_sprint(), Some(SprintRefusal::Busy));
        assert_eq!(gun(HandsState::Melee, None, AimAt::Down).refuses_sprint(), Some(SprintRefusal::Melee));
        assert_eq!(gun(HandsState::Melee, Some(2), AimAt::Down).refuses_sprint(), None);
        assert_eq!(gun(HandsState::Idle, None, AimAt::Up).refuses_sprint(), Some(SprintRefusal::Aim));
        assert_eq!(gun(HandsState::Idle, None, AimAt::Down).refuses_sprint(), None);
        assert_eq!(gun(HandsState::Reloading, None, AimAt::Up).refuses_sprint(), None);
        assert_eq!(WorldGates { sprinting: false, hands: WorldHands::NoGun }.refuses_sprint(), None);
        let mut gates = OwnGates::default();
        let run = key::FORWARD | key::SPRINT;
        assert!(gates.world_sprint_refusal(1_000, Some(SprintRefusal::Busy), None));
        assert_eq!(gates.taken(999, run), run);
        assert_eq!(gates.taken(1_300, run), key::FORWARD);
        assert!(!gates.world_sprint_refusal(1_200, Some(SprintRefusal::Busy), None), "the same refusal: held from its first world");
        assert!(gates.world_sprint_refusal(1_400, None, None));
        assert_eq!(gates.taken(1_400, run), run);
    }

    #[test]
    fn aim_at_settled_zero_and_world_sprinting_do_not_refuse_sprint() {
        // Stale start_transition_time_ms after aiming down reaches 0.0 -> 0.0 must decode as Down, not Moving.
        assert_eq!(AimAt::of_parts(0.0, 0.0, 0.2, Some(12_345)), Some(AimAt::Down));
        // Aim-up start (current 0.0, target 1.0) remains Moving.
        assert_eq!(
            AimAt::of_parts(0.0, 1.0, 0.2, Some(12_345)),
            Some(AimAt::Moving { target_up: true, current: 0.0, start_weapon_ms: 12_345, transition_time: 0.2 })
        );
        // Active aim-down (current > 0.0, target 0.0) remains Moving.
        assert_eq!(
            AimAt::of_parts(0.5, 0.0, 0.2, Some(12_345)),
            Some(AimAt::Moving { target_up: false, current: 0.5, start_weapon_ms: 12_345, transition_time: 0.2 })
        );
        // If the world controller already reports `sprinting: true`, refuses_sprint must return None.
        let sprinting_aim_up = WorldGates {
            sprinting: true,
            hands: WorldHands::Gun(GunGate { state: HandsState::Idle, aim: AimAt::Up, sprint_wait: None, aimed: true }),
        };
        assert_eq!(sprinting_aim_up.refuses_sprint(), None);
        let sprinting_busy = WorldGates {
            sprinting: true,
            hands: WorldHands::Gun(GunGate { state: HandsState::Busy, aim: AimAt::Down, sprint_wait: None, aimed: false }),
        };
        assert_eq!(sprinting_busy.refuses_sprint(), None);
    }

    #[test]
    fn aim_sprint_refusal_is_bounded_and_busy_melee_stay_held() {
        let run = key::FORWARD | key::SPRINT;
        let moving_down = WorldGates {
            sprinting: false,
            hands: WorldHands::Gun(GunGate {
                state: HandsState::Idle,
                aim: AimAt::Moving { target_up: false, current: 0.5, start_weapon_ms: 900, transition_time: 0.2 },
                sprint_wait: None,
                aimed: false,
            }),
        };
        // Remaining aim-down duration = ceil(0.5 * 0.2 * 1000) = 100 ms, not 1000 ms.
        assert_eq!(moving_down.sprint_refusal_hold(1_000, run, 250), Some((SprintRefusal::Aim, Some(1_100))));
        let mut gates = OwnGates::default();
        gates.set_aim_out_ms(250);
        let hold = moving_down.sprint_refusal_hold(1_000, run, gates.aim_out_ms());
        assert!(gates.world_sprint_refusal(1_000, hold.map(|(w, _)| w), hold.and_then(|(_, u)| u)));
        assert_eq!(gates.taken(1_000, run), key::FORWARD);
        assert_eq!(gates.taken(1_099, run), key::FORWARD);
        assert_eq!(gates.taken(1_100, run), run, "sprint unlocks right after remaining aim-down time");

        // Non-finite or zero transition_time falls back to aim_out_ms.
        let bad_transition = WorldGates {
            sprinting: false,
            hands: WorldHands::Gun(GunGate {
                state: HandsState::Idle,
                aim: AimAt::Moving { target_up: false, current: 0.5, start_weapon_ms: 900, transition_time: 0.0 },
                sprint_wait: None,
                aimed: false,
            }),
        };
        assert_eq!(bad_transition.sprint_refusal_hold(1_000, run, 250), Some((SprintRefusal::Aim, Some(1_250))));

        // AIM held with aim_out_ms > 0 does not pin an unbounded hold (as_taken bounds post-release).
        let aim_up = WorldGates {
            sprinting: false,
            hands: WorldHands::Gun(GunGate { state: HandsState::Idle, aim: AimAt::Up, sprint_wait: None, aimed: true }),
        };
        assert_eq!(aim_up.sprint_refusal_hold(2_000, key::FORWARD | key::AIM, 250), None);
        // Human (aim_out_ms == 0) with AIM held keeps unbounded hold.
        assert_eq!(aim_up.sprint_refusal_hold(2_000, key::FORWARD | key::AIM, 0), Some((SprintRefusal::Aim, None)));
        // AIM released while world still shows AimAt::Up bounds by aim_out_ms.
        assert_eq!(aim_up.sprint_refusal_hold(2_000, run, 250), Some((SprintRefusal::Aim, Some(2_250))));

        // Busy and Melee stay unbounded until the next world clears them.
        let busy = WorldGates {
            sprinting: false,
            hands: WorldHands::Gun(GunGate { state: HandsState::Busy, aim: AimAt::Down, sprint_wait: None, aimed: false }),
        };
        let melee = WorldGates {
            sprinting: false,
            hands: WorldHands::Gun(GunGate { state: HandsState::Melee, aim: AimAt::Down, sprint_wait: None, aimed: false }),
        };
        assert_eq!(busy.sprint_refusal_hold(3_000, run, 250), Some((SprintRefusal::Busy, None)));
        assert_eq!(melee.sprint_refusal_hold(3_000, run, 250), Some((SprintRefusal::Melee, None)));
        assert!(gates.world_sprint_refusal(3_000, Some(SprintRefusal::Melee), None));
        assert_eq!(gates.taken(5_000, run), key::FORWARD);
    }

    /// [register #24] A world with AIM held and the gun not aimed refuses the aim (not in a reload or the sprint state); the refusal
    /// holds from that world until a world shows the gun aimed, AIM up or no gun; an unread gate leaves it.
    #[test]
    fn a_worlds_aim_refusal_holds_until_a_world_shows_the_gun_aimed() {
        let gun = |state, aimed| WorldGates {
            sprinting: false,
            hands: WorldHands::Gun(GunGate { state, aim: AimAt::Down, sprint_wait: None, aimed }),
        };
        let aim = key::FORWARD | key::AIM;
        assert_eq!(gun(HandsState::Busy, false).refuses_aim(aim), Some(true));
        assert_eq!(gun(HandsState::Idle, true).refuses_aim(aim), Some(false));
        assert_eq!(gun(HandsState::Reloading, false).refuses_aim(aim), Some(false), "the reload's own gate");
        assert_eq!(gun(HandsState::Busy, false).refuses_aim(key::FORWARD), Some(false), "AIM up");
        let sprinting = WorldGates { sprinting: true, ..gun(HandsState::Idle, false) };
        assert_eq!(sprinting.refuses_aim(aim), Some(false), "the sprint state, which AIM ends");
        let no_gun = WorldGates { sprinting: false, hands: WorldHands::NoGun };
        assert_eq!(no_gun.refuses_aim(aim), Some(false), "no gun: the gun's hold is over");
        let unread = WorldGates { sprinting: false, hands: WorldHands::Unread };
        assert_eq!(unread.refuses_aim(aim), None);
        let mut gates = OwnGates::default();
        assert!(gates.world_aim_refusal(1_000, true));
        assert!(!gates.aim_refused(999) && gates.aim_refused(1_000));
        assert!(!gates.world_aim_refusal(1_200, true), "held from its first world");
        assert!(gates.aim_refused(1_100));
        assert!(gates.world_aim_refusal(1_400, false));
        assert!(!gates.aim_refused(1_400));
    }

    /// [A388 (e) gap 5] A world's reload refuses the sights and the sprint from the world to the clip's end; a kept reload under
    /// way at the world ends at the clip's end; the same word again changes nothing.
    /// [A388 (e)] A tube's loop seen under way refuses the sights and the sprint from that world until a world shows it over.
    #[test]
    fn a_tubes_loop_is_held_until_a_world_shows_it_over() {
        let mut gates = OwnGates::default();
        let run = key::FORWARD | key::SPRINT | key::AIM;
        assert!(!gates.world_tube_reload(500, false));
        assert!(gates.world_tube_reload(1_000, true));
        assert_eq!(gates.taken(999, run), run, "before the world that showed it");
        assert_eq!(gates.taken(1_000, run), key::FORWARD);
        assert!(!gates.world_tube_reload(1_200, true), "the loop still under way: held from its first world");
        assert_eq!(gates.taken(5_000, run), key::FORWARD);
        assert!(gates.world_tube_reload(5_100, false));
        assert_eq!(gates.taken(5_100, run), run);
    }

    #[test]
    fn a_worlds_reload_gates_to_its_clips_end() {
        let mut gates = OwnGates::default();
        let run = key::FORWARD | key::SPRINT | key::AIM;
        assert!(gates.world_reload(1_000, 2_400));
        assert_eq!(gates.taken(1_000, run), key::FORWARD);
        assert_eq!(gates.taken(2_399, run), key::FORWARD);
        assert_eq!(gates.taken(2_400, run), run);
        assert!(!gates.world_reload(1_100, 2_400), "the next world's same clip");
        gates.reload(3_000, 6_000);
        assert!(gates.world_reload(3_500, 5_200), "the clip ends sooner than the table");
        assert_eq!(gates.taken(5_200, run), run);
        assert!(!gates.world_reload(7_000, 7_000), "an end not after the world is no reload");
    }

    #[test]
    fn a_reload_takes_the_sights_and_the_sprint() {
        let mut gates = OwnGates::default();
        gates.reload(1_000, 3_000);
        gates.reload(1_000, 3_000);
        let keys = key::FORWARD | key::SPRINT | key::AIM;
        assert_eq!(gates.taken(999, keys), keys);
        assert_eq!(gates.taken(1_000, keys), key::FORWARD);
        assert_eq!(gates.taken(2_950, keys | key::FIRE), key::FORWARD | key::FIRE);
        assert_eq!(gates.taken(3_000, keys), keys);
        for k in 0..10 {
            gates.reload(10_000 + k * 5_000, 12_000 + k * 5_000);
        }
        assert!(!gates.reloading(1_500), "old reloads are let go of");
        assert!(gates.reloading(56_000));
    }

    /// The game's rule: the hits of the last half second summed, capped at a half (one shotgun pellet's 0.8 halves the speed).
    #[test]
    fn hits_stagger_for_half_a_second_capped_at_a_half() {
        let mut stagger = Stagger::default();
        stagger.seen(&[(1_000, 0.1), (1_200, 0.25), (1_300, f32::NAN)]);
        assert_eq!(stagger.share(999), 0.0);
        assert!((stagger.share(1_100) - 0.1).abs() < 1e-6);
        assert!((stagger.share(1_250) - 0.35).abs() < 1e-6);
        assert!((stagger.share(1_550) - 0.25).abs() < 1e-6);
        assert!(!stagger.on(1_700));
        stagger.seen(&[(5_000, 0.8)]);
        assert_eq!(stagger.share(5_100), STAGGER_MAX);
        assert_eq!(stagger.share(1_250), 0.0, "a new world's list replaces the old one");
    }
}
