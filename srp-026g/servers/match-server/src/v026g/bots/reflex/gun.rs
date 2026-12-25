//! The gun ledger: the rounds, the reload and the switch under way, the worlds laid against them, and the mirror of the client's
//! kick.

use crate::v026g::drive::key;
#[cfg(test)]
use super::super::guns::LoopEnd;
use super::super::guns::{Arms, Gun, GunAt, GunReads, GunWorld, Hands, Kept, KeptReload, ModCounts, Reload, ReloadClip};
use super::super::recoil::{Cadence, Repeat, hold_of};
use super::super::tuning::CombatTuning;
use super::super::view::PlaceView;
use super::Reflex;
use super::cover::{Cover, ReloadCover};
use super::gates::gate;
use super::legs::JUMP_PRESS_MS;
use super::stats::EmptyReloads;

/// [measure] Why a reload started ([`Reflex::reload_note`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReloadWhy {
    /// The magazine out with a target seen: out of sight first, or where
    /// it stands.
    EmptyInView,
    /// The magazine out, no target seen.
    Empty,
    /// Before the magazine is out ([`CombatTuning::reload_idle_ms`]).
    Tactical,
}

/// [Gap 3] The ticks of gun ledger a reflex keeps for the worlds to come ([`Reflex::gun_world`]): 20 s of 50 ms ticks,
/// several world intervals (`DEFAULT_PVB_WORLD_MS` 2,000) and their uploads. A memory bound of the server's, no client
/// value: a world older than it is not read (counted, [`GunReads::unkept`]).
const KEPT_TICKS: usize = 400;

/// A mechanism is pumped once its pressure is under this: a stroke's worth (44 of a Tikhar's 255, `MechanismKind::default_pump_gain`)
/// below 204, where its shots carry their whole damage (client patch 420, `ballistic_scale`: 0.93 of it here, 0.35 at 36).
pub(super) const PUMP_UNDER: u8 = 160;

/// One pump stroke, ms, as long as the reload state plays it: the weapon takes no other key meanwhile. ESTIMATE.
pub(super) const PUMP_STROKE_MS: u32 = 1_600;

/// [measure] The last reload: when it started and is done, why, and the
/// rounds left of the magazine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ReloadNote {
    pub(crate) at: u32,
    pub(crate) until: u32,
    pub(crate) why: ReloadWhy,
    pub(crate) left: u32,
    pub(crate) magazine: u32,
}

/// A stroke of its gun's pump ([`Reflex::pump`]), ms. The client plays it in the reload state, so the body is held as in a reload
/// ([`Reflex::reload_state`]); it loads nothing, so to the ledger it is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Stroke {
    pub(super) at: u32,
    pub(super) until: u32,
}

impl Stroke {
    /// It is under way at `now`.
    fn holds(self, now: u32) -> bool {
        self.at <= now && now < self.until
    }
}

impl Reflex {
    /// [Gap 15] The life is in another kit than the one its arms were of (the world's `current_index`): its weapons are
    /// that kit's, with `carried` rounds of its ammo, as at a spawn in it. What the ledger counted of the other kit's
    /// weapon goes (its rounds, a reload or a switch under way, the shots' clocks, the kept ticks); the rest of the life
    /// (targets, sights, plays, memory) stays.
    pub(crate) fn rearm(&mut self, arms: &'static Arms, carried: u32) {
        self.gun.arms = Some(arms);
        self.gun.carried = Some(carried);
        self.gun.hands = None;
        self.gun.journal.clear();
        self.gun.busy_until = 0;
        self.gun.reload_note = None;
        self.gun.loop_end = None;
        self.gun.emptied = None;
        self.gun.clip_end = 0;
        self.gun.pressure = None;
        self.gun.stroke = None;
        self.mirror.cadence = Cadence::default();
        self.mirror.ready_at = 0.0;
        self.shots.held_ms = 0;
        self.shots.press_until = 0;
        self.shots.next_press = 0;
        self.shots.fired = (0, 0);
        self.mirror.recoil.reset();
    }

    /// The rounds of weapon 1 its kit has left, in it and to load.
    pub(crate) fn left(&self) -> u32 {
        match &self.gun.hands {
            Some(hands) => hands.primary.rounds + hands.primary.spare,
            None => self
                .gun.carried
                .unwrap_or(self.gun.arms.unwrap_or_else(Arms::fallback).primary.1),
        }
    }

    /// A resupply zone's top-up: `rounds` more of weapon 1's ammo in the
    /// stack (the magazine is not touched; the reload habit loads it).
    pub(crate) fn top_up(&mut self, rounds: u32) {
        match &mut self.gun.hands {
            Some(hands) => hands.primary.spare += rounds,
            None => self.gun.carried = Some(self.left() + rounds),
        }
    }

    pub(crate) fn dry(&self) -> bool {
        match &self.gun.hands {
            Some(hands) => hands.primary.dry() && hands.pistol.is_none_or(|p| p.dry()),
            None => {
                self.left() == 0
                    && self
                        .gun.arms
                        .unwrap_or_else(Arms::fallback)
                        .pistol
                        .is_none_or(|(_, rounds)| rounds == 0)
            }
        }
    }

    /// The weapon in hand (weapon 1 before the life's first use).
    pub(crate) fn held_gun(&self) -> &'static Gun {
        match &self.gun.hands {
            Some(hands) => hands.held().gun,
            None => self.gun.arms.unwrap_or_else(Arms::fallback).primary.0,
        }
    }

    /// This life's weapons, from its arms at the first use.
    pub(crate) fn hands(&mut self) -> &mut Hands {
        let arms = self.gun.arms.unwrap_or_else(Arms::fallback);
        let carried = self.gun.carried.unwrap_or(arms.primary.1);
        self.gun.hands.get_or_insert_with(|| {
            Hands::of(&Arms {
                primary: (arms.primary.0, carried),
                ..*arms
            })
        })
    }

    /// [measure] What the weapon mods did to this life's reloads.
    pub(crate) fn mod_counts(&self) -> ModCounts {
        self.gun.mod_counts
    }

    /// [measure] The last reload started, if any.
    #[cfg(test)]
    pub(crate) fn reload_note(&self) -> Option<ReloadNote> {
        self.gun.reload_note
    }

    /// When the last reload began and when it is over: the pump's strokes are none.
    pub(crate) fn reload_began(&self) -> Option<(u32, u32)> {
        self.gun.reload_note.map(|note| (note.at, note.until))
    }

    /// When the client's weapon was last put in its reload state and when it is out of it, ms: the last reload, or a later stroke
    /// of the pump. What the body can do goes by this (no sprint, no shot).
    pub(crate) fn reload_state(&self) -> Option<(u32, u32)> {
        let reload = self.gun.reload_note.map(|note| (note.at, note.until));
        let stroke = self.gun.stroke.map(|stroke| (stroke.at, stroke.until));
        reload.into_iter().chain(stroke).max_by_key(|&(at, _)| at)
    }

    /// [measure] The end of the last round-by-round reload's loop, if any: the
    /// rounds the client put in, of those it was to.
    #[cfg(test)]
    pub(crate) fn loop_end(&self) -> Option<LoopEnd> {
        self.gun.loop_end
    }

    /// [recoil] At each tick, before [`Self::tick`]: the weapon's update to
    /// `now` (the client's comes before the tick's turn and shots). Returns
    /// the kick as the last tick left it, pitch units: the view the bot
    /// aims from is its base pitch and that; this tick's rise is taken
    /// back by [`Override::pull`].
    pub(crate) fn weapon_tick(&mut self, me: &PlaceView, now: u32) -> f32 {
        self.new_life(me);
        self.in_hand();
        let before = self.mirror.recoil.y();
        self.mirror.recoil.update(now);
        self.mirror.kick_step = self.mirror.recoil.y() - before;
        self.mirror.kick_before = before;
        before
    }

    /// [recoil] The kick the view had when the tick's decision was made (pitch units): the one
    /// [`Self::weapon_tick`] returned.
    pub(crate) fn kick_before(&self) -> f32 {
        self.mirror.kick_before
    }

    /// [recoil] The weapon's kick now, pitch units.
    pub(crate) fn kick(&self) -> f32 {
        self.mirror.recoil.y()
    }

    /// [recoil] The tick's input as sent (`pitch`: its pitch turn as the
    /// halves say it): returns the part of a downward turn the kick takes
    /// (the base pitch moves by `pitch` and that); then the tick's shots by
    /// its `keys`.
    pub(crate) fn sent(&mut self, now: u32, keys: u32, pitch: f32) -> f32 {
        if keys & key::SPRINT != 0 {
            self.footwork.sprinted_at = Some(now);
        }
        if keys & key::JUMP != 0 && self.footwork.jumped_at.is_none_or(|at| now >= at + JUMP_PRESS_MS) {
            self.footwork.jumped_at = Some(now);
        }
        self.in_hand();
        self.mirror.recoil.update(now);
        let taken = self.mirror.recoil.turn(pitch);
        let interval_ms = self.mirror.recoil.kick().interval_s() * 1000.0;
        let gun = self.hands().held().gun;
        // From one shot to the next, a press's too.
        let cycle_ms = gun.shot_ms() + gun.chamber_ms as f32;
        // The client starts a shot from the idle state only (`fire_pred` 0x2E3CB0): not in the last shot's clip, not in a reload or a switch.
        let (gated, ready_at) = (self.mirror.gated, &mut self.mirror.ready_at);
        let can_fire = !gated || (now >= self.gun.busy_until && *ready_at <= now as f32 + 1e-3);
        let recoil = &mut self.mirror.recoil;
        let fire = keys & key::FIRE != 0 && can_fire;
        let hold = hold_of(keys);
        // [TR2] The shots the cadence fires this tick, for the fired burst's record (and the bench's mirror).
        let mut shots = 0u8;
        #[cfg(test)]
        {
            self.mirror.seen.0 = recoil.y();
        }
        self.mirror.cadence.tick(now, fire, Repeat::of(gun), interval_ms, |at| {
            if gated {
                if *ready_at > at + 1e-3 {
                    return;
                }
                *ready_at = at + cycle_ms;
            }
            recoil.mean_shot(at, hold);
            shots = shots.saturating_add(1);
        });
        #[cfg(test)]
        {
            self.mirror.seen.1 = shots;
        }
        // [TR2] Its rounds into the fired burst; the burst ends with the trigger up a tick past its last press.
        if let Some(f) = self.bursts.fired_burst.as_mut() {
            f.rounds += u32::from(shots);
        }
        // [accuracy] And to its last press's target.
        if let Some(target) = self.shots.fire_target.filter(|_| shots > 0) {
            self.shots.rounds_at.add(now, target, u32::from(shots));
        }
        if keys & key::FIRE == 0 && self.bursts.fired_burst.is_some_and(|f| now > f.last + 50) {
            self.close_fired();
        }
        taken
    }

    /// [recoil] Whether the mirror counts the shots the weapon can fire ([`CombatTuning::mirror_gated`]), for the next [`Self::sent`].
    pub(crate) fn gate_mirror(&mut self, on: bool) {
        self.mirror.gated = on;
    }

    /// The reload habit: `key::RELOAD` (or `key::WEAPON_2`) for this tick,
    /// or 0. With the magazine out (its rounds counted), at the first
    /// moment with no target seen or out of sight (or where it stands when
    /// no cover was found); tactically after `reload_idle_ms` with nothing
    /// seen and `reload_some_share` of the magazine fired. Nothing to load
    /// (the kit's ammo is a life's), weapon 1 dry: the pistol, at once and
    /// where it stands (a switch is quicker than any way to cover). No shot
    /// until the weapon's reload or the switch is done. The client would
    /// also reload by itself at a press on an empty weapon (its reload
    /// predicate 0x2E3EF0 takes the trigger with nothing in it); the count
    /// keeps the bot from needing that. With nothing to load, when a tactical
    /// reload could be: a stroke of the pump, if its gun wants one ([`Self::pump`]).
    pub(super) fn reload(&mut self, seen: bool, now: u32, c: &CombatTuning) -> u32 {
        if now < self.gun.busy_until {
            return 0;
        }
        // [Gap 7] A two-handed weapon does not reload with both hands broken.
        if self.weapon_refused(now) {
            return 0;
        }
        // [A277] An emptied weapon's reload comes at its clip end with the keys sent then ([`Self::keys_sent`]); past it
        // unresolved (no keys reported), the habit as before.
        if let Some(end) = self.gun.emptied {
            if now < end + self.moment.tick_ms {
                return 0;
            }
            self.gun.emptied = None;
        }
        // A key inside the last shot's clip is lost: the client takes it only at the clip's end or from idle.
        if now < self.gun.clip_end {
            return 0;
        }
        let hiding = matches!(self.maneuver.cover, Cover::Hiding { .. });
        let last_seen = self.engage.last_seen;
        let reload_here = self.cover_reload.reload_here;
        // [reload in cover] In a known enemy's line of fire a tactical reload waits for the think to send it to cover, and
        // on the way there for the spot or for the line to be gone.
        let waits = self.cover_reload.known_line.is_some()
            && match self.cover_reload.reload_cover {
                ReloadCover::Free => true,
                ReloadCover::Going { .. } => matches!(self.maneuver.cover, Cover::Hiding { arrived: None, .. }),
                ReloadCover::Here => false,
            };
        let cover_safe = !waits && self.cover_reload.known_line.is_none();
        let hands = self.hands();
        if let Some(ms) = hands.switch_ms() {
            hands.pistol_out = true;
            self.gun.busy_until = now + ms;
            self.gating.busy_why = gate::SWITCH;
            self.shots.held_ms = 0;
            self.shots.press_until = 0;
            self.shots.next_press = 0;
            self.cover_reload.reload_here = false;
            return key::WEAPON_2;
        }
        let load = hands.held_mut();
        let fired = load.gun.magazine - load.rounds;
        let some = ((load.gun.magazine as f32 * c.reload_some_share).ceil() as u32).max(1);
        let idle = !seen && now >= last_seen + c.reload_idle_ms;
        let tactical = idle && fired >= some && !(waits && load.rounds > 0);
        if load.loadable() == 0
            || !(load.rounds == 0 && (!seen || hiding || reload_here) || tactical)
        {
            let nothing_to_load = load.rounds > 0 && load.loadable() == 0;
            return if idle && cover_safe && nothing_to_load { self.pump(now) } else { 0 };
        }
        let (left, magazine) = (load.rounds, load.gun.magazine);
        let ms = load.reload(now);
        let gun = load.gun;
        self.gun.mod_counts.reload(gun);
        self.gun.reload_note = Some(ReloadNote {
            at: now,
            until: now + ms,
            why: match (left, seen) {
                (0, true) => ReloadWhy::EmptyInView,
                (0, false) => ReloadWhy::Empty,
                _ => ReloadWhy::Tactical,
            },
            left,
            magazine,
        });
        self.gun.busy_until = now + ms;
        self.gating.busy_why = gate::RELOAD;
        self.shots.held_ms = 0;
        self.shots.press_until = 0;
        self.cover_reload.reload_here = false;
        self.cover_reload.reload_cover = ReloadCover::Free;
        // A reload resets the kick (0x310E52; when in it: not traced).
        self.mirror.recoil.reset();
        key::RELOAD
    }

    /// A stroke of its gun's pump when its pressure is low ([`PUMP_UNDER`]), out of a fight and with nothing to load: the reload
    /// key, which the client takes as a stroke then (client patch 420, `mechanism::wants_pump`). The pump's own key is a chord of
    /// the marker bit a bot never sends (`key::NEVER`).
    fn pump(&mut self, now: u32) -> u32 {
        if self.gun.pressure.is_none_or(|pressure| pressure >= PUMP_UNDER) {
            return 0;
        }
        self.gun.pressure = None;
        self.gun.stroke = Some(Stroke { at: now, until: now + PUMP_STROKE_MS });
        self.gun.busy_until = now + PUMP_STROKE_MS;
        self.gating.busy_why = gate::RELOAD;
        self.shots.held_ms = 0;
        self.shots.press_until = 0;
        key::RELOAD
    }

    /// [A277] The keys `keys` this tick would send at `now`, and those it sends ([`CombatTuning::empty_reload`]): at the
    /// first tick at or after the clip end of the shot that emptied the weapon, the count starts its reload and the reload
    /// key goes in, the sprint taken off (as with any reload key: `drive.rs`). The client's own reload began at that end
    /// already, and then the key is not taken; if a shot the count took was not fired, the client's weapon still holds
    /// rounds and the key starts its reload now. A jump in the keys (`can_reload` 0x2E3DA0 refuses it, [`EmptyReloads`])
    /// leaves the reload to the habit's key later. Starting the count a part of a tick after the client errs on the late
    /// side: no shot goes into the client's reload.
    pub(crate) fn keys_sent(&mut self, now: u32, keys: u32) -> u32 {
        let sent = self.empty_reload_sent(now, keys);
        self.gun.held_keys = sent & (key::AIM | key::FIRE) != 0;
        self.keep_ledger(now);
        sent
    }

    /// [`Self::keys_sent`]'s reload at an emptying shot's clip end.
    fn empty_reload_sent(&mut self, now: u32, keys: u32) -> u32 {
        let Some(end) = self.gun.emptied else {
            return keys;
        };
        if end > now {
            return keys;
        }
        self.gun.emptied = None;
        if keys & (key::JUMP | key::GRENADE | key::USE) != 0
            || self.grenades.throw.is_some()
            || self.smoke.smoke_throw.is_some()
            || self.moment.hands_full
        {
            self.gun.empty_reloads.blocked += 1;
            log::trace!(
                "reflex: empty_reload_sent deferred at {now} ms (keys={:#x}, throw={}, smoke={}, carrying={})",
                keys,
                self.grenades.throw.is_some(),
                self.smoke.smoke_throw.is_some(),
                self.moment.hands_full
            );
            return keys;
        }
        // [Gap 7] A two-handed weapon does not reload with both hands broken: the habit's key comes when they mend.
        if self.weapon_refused(now) {
            return keys;
        }
        let seen = self.engage.target.is_some();
        let load = self.hands().held_mut();
        if load.rounds > 0 || load.loadable() == 0 {
            return keys;
        }
        let gun = load.gun;
        let ms = load.reload(now);
        self.gun.mod_counts.reload(gun);
        self.gun.reload_note = Some(ReloadNote {
            at: now,
            until: now + ms,
            why: if seen { ReloadWhy::EmptyInView } else { ReloadWhy::Empty },
            left: 0,
            magazine: gun.magazine,
        });
        self.gun.busy_until = self.gun.busy_until.max(now + ms);
        self.gating.busy_why = gate::RELOAD;
        self.shots.held_ms = 0;
        self.shots.press_until = 0;
        self.cover_reload.reload_here = false;
        self.cover_reload.reload_cover = ReloadCover::Free;
        // A reload resets the kick (0x310E52), as the habit's.
        self.mirror.recoil.reset();
        self.gun.empty_reloads.begun += 1;
        (keys | key::RELOAD) & !key::SPRINT
    }

    /// [A277] [measure] This life's reloads at an emptying shot's clip end.
    pub(crate) fn empty_reloads(&self) -> EmptyReloads {
        self.gun.empty_reloads
    }

    /// [Gap 3] [measure] What the worlds did to this life's gun ledger.
    pub(crate) fn gun_reads(&self) -> GunReads {
        self.gun.gun_reads
    }

    /// [Gap 3] The reload the ledger counts under way at `now`: its key's tick and its end. None in a stroke of the pump.
    pub(super) fn reload_under_way(&self, now: u32) -> Option<KeptReload> {
        let note = self.gun.reload_note.filter(|_| !self.gun.stroke.is_some_and(|stroke| stroke.holds(now)))?;
        (self.gating.busy_why == gate::RELOAD && now < self.gun.busy_until && note.at <= now)
            .then_some(KeptReload { at: note.at, until: self.gun.busy_until })
    }

    /// [Gap 3] The ledger at this tick's keys, kept for the worlds to come ([`Self::gun_world`]). A world is at most a few
    /// seconds old (one world interval and its upload); [`KEPT_TICKS`] only bounds the memory of a bot that gets none.
    fn keep_ledger(&mut self, now: u32) {
        let hands = *self.hands();
        let held = *hands.held();
        let reload = self.reload_under_way(now);
        if self.gun.journal.len() >= KEPT_TICKS {
            self.gun.journal.pop_front();
        }
        self.gun.journal.push_back(Kept {
            now,
            rounds: held.rounds,
            spare: held.spare,
            reload,
            pistol_out: hands.pistol_out,
        });
    }

    /// [Gap 3, F7] A trusted world's word on the bot's own weapon in hands ([`GunWorld`]), laid against the ledger at the
    /// last tick it holds at or before the world's time (a world carries the keys of the tick of its own time: `kin.rs`
    /// `StepInput`, 6,408 of 6,408 client-test worlds; the stamina record is read the same way, `stamina::Reckoning::saved`).
    /// The world is what the client did with the keys up to then; the ticks since are the ledger's own, so the difference
    /// at that tick is carried to now:
    /// - an idle weapon has no clip under way, so every shot and reload the client took is in its magazine: the rounds
    ///   and the ammo are put right by the world's less the ledger's then; a reload the ledger had under way then is over
    ///   in the client, sooner than the table (its magazine filled) or never begun (the key was not taken, F7: 1,446 of
    ///   10,932 reload presses gave no refill in 8 s): the weapon is free now, and the habit's key goes again when due;
    /// - a weapon in its reload that the ledger had not counted reloads on the client's own (its reload predicate
    ///   0x2E3EF0 takes the trigger on an empty weapon): the ledger counts it from the world's rounds and ammo, begun at
    ///   the world's time at the latest, so it frees the weapon no sooner than the client (a magazine's rounds are those
    ///   before its reload; a tube's those loaded so far, its loop counted on from them; the reload's exact end is in the
    ///   world's mixing tree, F55: not read yet);
    /// - any other state has a clip under way (a shot may have left or not): nothing is read.
    ///
    /// The ledger's present is its last kept tick (a world reaches the bots between ticks). A world older than a change
    /// between its two weapons says nothing of the one in hand now; one that shows the other weapon in hand than the ledger's
    /// at its time puts that one in its hands ([`Self::other_weapon`]).
    pub(crate) fn gun_world(&mut self, world: GunWorld) {
        // A world of before its last stroke's end does not show it.
        if self.gun.stroke.is_none_or(|stroke| world.at >= stroke.until) {
            self.gun.pressure = world.pressure;
        }
        if world.state == GunAt::Busy {
            return;
        }
        let Some(kept) = self.gun.journal.iter().rev().find(|kept| kept.now <= world.at).copied() else {
            self.gun.gun_reads.unkept += 1;
            return;
        };
        if kept.pistol_out != self.hands().pistol_out {
            return;
        }
        if kept.pistol_out != world.pistol_out() {
            self.other_weapon(world);
            return;
        }
        self.gun.gun_reads.read += 1;
        let now = self.gun.journal.back().map_or(world.at, |last| last.now);
        // The ticks before it are of no later world (worlds reach the bots in order: an older one is dropped).
        while self.gun.journal.front().is_some_and(|front| front.now < kept.now) {
            self.gun.journal.pop_front();
        }
        match world.state {
            GunAt::Idle => self.idle_world(world, kept, now),
            GunAt::Reloading => self.reload_world(world, kept, now),
            GunAt::Busy => {}
        }
    }

    /// [`Self::gun_world`] of the weapon the ledger has put away, idle or in its reload: the client has it in hand (it did not
    /// take the key of the change). The ledger goes on with it, at the world's count.
    fn other_weapon(&mut self, world: GunWorld) {
        let hands = self.hands();
        if world.pistol_out() && hands.pistol.is_none() {
            return;
        }
        hands.pistol_out = world.pistol_out();
        let load = hands.held_mut();
        load.rounds = world.rounds.min(load.gun.magazine);
        load.spare = world.spare.unwrap_or(load.spare);
        load.stop_loading();
        self.gun.journal.clear();
        self.gun.emptied = None;
        self.gun.busy_until = world.at;
        log::debug!("reflex: the {} is in hand at {} ms, not the weapon it changed to", self.held_gun().item, world.at);
    }

    /// [Gap 3] A world made at `at` that shows the weapon reloading shows its reload clip `clip` ([`ReloadClip`]): a
    /// magazine reload (303, or [3B (a)] the empty-clip reload 314: both proven, `settle-tree` 3.3 and the knot count of
    /// [`ReloadClip`]) the ledger counts under way since the world or before ends at the clip's end (the gate, the note,
    /// the kept ticks). Returns the ledger's end before and after when it moved, for the log.
    pub(crate) fn reload_clip(&mut self, at: u32, clip: ReloadClip) -> Option<(u32, u32)> {
        let end = match clip {
            ReloadClip::Ends(end) | ReloadClip::Foretold(end) => end,
            ReloadClip::Cancelled => {
                self.gun.gun_reads.clip_cancelled += 1;
                return None;
            }
        };
        if self.hands().pistol_out || !matches!(self.hands().held().gun.reload, Reload::Magazine { .. } | Reload::Pistol { .. }) {
            return None;
        }
        // The clip is the stroke's.
        if self.gun.stroke.is_some_and(|stroke| stroke.holds(at)) {
            return None;
        }
        let note = self.gun.reload_note.as_mut().filter(|note| note.at <= at && end > at)?;
        self.gun.gun_reads.clip_read += 1;
        if matches!(clip, ReloadClip::Foretold(_)) {
            self.gun.gun_reads.clip_foretold += 1;
        }
        let (began, was) = (note.at, note.until);
        if was == end {
            return None;
        }
        note.until = end;
        self.gun.gun_reads.clip_moved += 1;
        self.gun.gun_reads.clip_moved_ms += u64::from(was.abs_diff(end));
        if self.gating.busy_why == gate::RELOAD {
            self.gun.busy_until = end;
        }
        for later in &mut self.gun.journal {
            if later.reload.is_some_and(|reload| reload.at == began) {
                later.reload = (later.now < end).then_some(KeptReload { at: began, until: end });
            }
        }
        Some((was, end))
    }

    /// [`Self::gun_world`] of an idle weapon. What it puts right it puts right in the kept ticks from the world's on too, so
    /// a later world is laid against the ledger as it now stands.
    fn idle_world(&mut self, world: GunWorld, kept: Kept, now: u32) {
        let reload_now = self.reload_under_way(now);
        let magazine = i64::from(self.hands().held().gun.magazine);
        // The ledger holds at most a magazine: a chamber gun's round on top of a full one (capacity + 1, 0x2E39D0) is not
        // in it, so a world is read up to a magazine (the round shows once the count falls under it).
        let held = world.rounds.min(self.hands().held().gun.magazine);
        let rounds = i64::from(held) - i64::from(kept.rounds);
        let spare = world.spare.map_or(0, |spare| i64::from(spare) - i64::from(kept.spare));
        let moved = |count: u32, by: i64, most: i64| (i64::from(count) + by).clamp(0, most) as u32;
        if rounds != 0 {
            let load = self.hands().held_mut();
            load.rounds = moved(load.rounds, rounds, magazine);
            self.gun.gun_reads.rounds_off += 1;
            self.gun.gun_reads.rounds_moved += rounds.unsigned_abs() as u32;
        }
        if spare != 0 {
            let load = self.hands().held_mut();
            load.spare = moved(load.spare, spare, i64::MAX);
            self.gun.gun_reads.spare_off += 1;
        }
        for later in self.gun.journal.iter_mut().filter(|later| later.now >= kept.now) {
            later.rounds = moved(later.rounds, rounds, magazine);
            later.spare = moved(later.spare, spare, i64::MAX);
        }
        let Some(reload) = kept.reload else {
            return;
        };
        for later in self.gun.journal.iter_mut().filter(|later| later.now >= kept.now) {
            if later.reload.is_some_and(|counted| counted.at == reload.at) {
                later.reload = None;
            }
        }
        // The client is out of the reload the ledger had under way at that tick: filled (it ended by then), or as before.
        let filled = held >= kept.rounds;
        if filled {
            self.gun.gun_reads.reload_ended += 1;
        } else {
            self.gun.gun_reads.reload_lost += 1;
        }
        let load = self.hands().held_mut();
        if load.loading_since().is_some_and(|since| since <= world.at) {
            load.stop_loading();
        }
        // The same reload still counted under way now (not one begun since): over.
        if reload_now.is_some_and(|now_reload| now_reload.at == reload.at) {
            let until = if filled { world.at } else { reload.at };
            self.gun.busy_until = until;
            if let Some(note) = self.gun.reload_note.as_mut() {
                note.until = until;
            }
        }
    }

    /// [`Self::gun_world`] of a weapon in its reload.
    fn reload_world(&mut self, world: GunWorld, kept: Kept, now: u32) {
        if kept.reload.is_some() || self.reload_under_way(now).is_some() {
            return;
        }
        // A mechanism's gun with nothing to load is pumped in the reload state.
        if world.pressure.is_some() && (world.rounds >= self.hands().held().gun.magazine || world.spare == Some(0)) {
            return;
        }
        self.gun.gun_reads.reload_found += 1;
        // The reload key of a stroke found a magazine to fill: a reload it is.
        self.gun.stroke = None;
        let load = self.hands().held_mut();
        load.rounds = world.rounds.min(load.gun.magazine);
        if let Some(spare) = world.spare {
            load.spare = spare;
        }
        let (left, magazine) = (load.rounds, load.gun.magazine);
        let ms = load.reload(world.at);
        let gun = load.gun;
        self.gun.mod_counts.reload(gun);
        let until = world.at + ms;
        self.gun.reload_note = Some(ReloadNote {
            at: world.at,
            until,
            why: if left == 0 { ReloadWhy::Empty } else { ReloadWhy::Tactical },
            left,
            magazine,
        });
        // The kept ticks from the world's on: under this reload, at its count.
        let (rounds, spare) = (self.hands().held().rounds, self.hands().held().spare);
        for later in self.gun.journal.iter_mut().filter(|later| later.now >= kept.now) {
            later.rounds = rounds;
            later.spare = spare;
            later.reload = (later.now < until).then_some(KeptReload { at: world.at, until });
        }
        self.gun.busy_until = self.gun.busy_until.max(until);
        self.gating.busy_why = gate::RELOAD;
        self.shots.held_ms = 0;
        self.shots.press_until = 0;
        self.gun.emptied = None;
        // A reload resets the kick (0x310E52), as the habit's.
        self.mirror.recoil.reset();
    }

    /// The rounds the client has put in by `now` ([`super::super::guns::Load::advance`]), under
    /// the keys of the last tick. A loop that ended before the magazine was
    /// full frees the weapon at its own time, not the whole load's.
    pub(super) fn count_rounds(&mut self, now: u32) {
        let held = self.gun.held_keys;
        let Some(end) = self.hands().held_mut().advance(now, held) else {
            return;
        };
        self.gun.loop_end = Some(end);
        let gun = self.hands().held().gun;
        self.gun.mod_counts.loop_end(gun, &end);
        if self.gating.busy_why == gate::RELOAD && end.ready < self.gun.busy_until {
            self.gun.busy_until = end.ready.max(now);
            if let Some(note) = self.gun.reload_note.as_mut() {
                note.until = self.gun.busy_until;
            }
        }
    }
}
