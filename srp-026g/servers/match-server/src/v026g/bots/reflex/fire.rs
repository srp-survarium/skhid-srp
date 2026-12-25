//! The trigger: which shots are wanted and which are held back (a teammate in the line, a wall), the fire through cover and at the
//! edge an enemy was last seen at.

use mapdata::Vec3;

use crate::v026g::drive::key;
use super::super::guns::{AutoClass, Gun, Handling, WeaponClass};
use super::super::kin::yaw_of;
use super::super::know::SeenTrack;
use super::super::pitch::Pitch;
use super::super::rng::Rng;
use super::super::signals::mix;
use super::super::tuning::{AimTuning, CombatTuning};
use super::super::view::{MatchView, Place, PlaceView};
use super::{Override, Reflex};
use super::aim::{hip_cone_fits, off_by};
use super::gates::gate;
use super::legs::Legs;
use super::stats::{BurstStats, OpenBurst};
#[cfg(test)]
use super::stats::burst_rays;

/// [friends] A shot fired or held near a teammate is traced at most this
/// often, ms ...
pub(super) const FRIEND_NOTE_MS: u32 = 100;
/// ... when the teammate nearest to blocking it was within this of the
/// margin, metres ([`super::super::friends::Near::room`]).
const FRIEND_NOTE_ROOM_M: f32 = 1.0;

/// Fire at a target this lately is still going, ms: a spray at the smoke he went into may go on
/// (`SmokeTuning::spray_ms`). GUESS: longer than the pause between two bursts of the best players (`aim.pause_ms`).
pub(super) const SPRAY_FIRING_MS: u32 = 400;

/// Minimum bullet pierce required to shoot through cover in [`Reflex::fire_through`]
/// (buckshot pellets at `<= 0.05` cannot penetrate wood/cars).
const FIRE_THROUGH_MIN_PIERCE: f32 = 0.05;

/// Effective armor-piercing value (`bullet_pierce * ammo.k_arp`) for `weapon`, cached once per process.
fn weapon_pierce_of(weapon: &str) -> Option<f32> {
    use std::sync::OnceLock;
    use survarium::v026g::loadouts::{BotTier, STARTER};
    static TABLE: OnceLock<Vec<(&'static str, f32)>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        survarium::v026g::weapons::all()
            .iter()
            .map(|w| {
                let mut tiers = BotTier::ALL.into_iter().flat_map(|tier| {
                    let gear = tier.gear();
                    [gear.flanker, gear.support, gear.rusher, gear.camper]
                        .into_iter()
                        .chain(gear.rusher_options.iter().map(|&(_, kit)| kit))
                });
                let k_arp = tiers
                    .find(|gear| gear.weapon == w.name)
                    .map(|gear| gear.ammo)
                    .or_else(|| (STARTER[0].1 == w.name).then_some(STARTER[1].1))
                    .and_then(survarium::v026g::damage::ammo_named)
                    .map_or(1.0, |ammo| ammo.k_arp);
                (w.name, w.bullet_pierce * k_arp)
            })
            .collect()
    });
    table.iter().find(|&&(name, _)| name == weapon).map(|&(_, p)| p)
}

/// Whether the seen enemy `other` takes the target from the seen `kept`
/// (audit issue 4: a bot aimed 44-46 m away with the owner in its sight at
/// 22-28 m): within `shoot_range_m` while the kept one is beyond it; else
/// much nearer (`switch_share` of its distance), or nearer than
/// `switch_near_m` and `switch_margin_m` nearer. Never one beyond
/// `shoot_range_m` over a kept one within it.
pub(super) fn presses_more(
    me: &PlaceView,
    kept: &SeenTrack,
    other: &SeenTrack,
    shoot_range_m: f32,
    c: &CombatTuning,
) -> bool {
    let (far, near) = (
        kept.at().distance_xz(me.feet),
        other.at().distance_xz(me.feet),
    );
    // An enemy inside effective shootable range always beats an unshootable
    // out-of-range target; never switch off a shootable enemy onto an unshootable one.
    let kept_shootable = far <= shoot_range_m;
    let other_shootable = near <= shoot_range_m;
    if other_shootable && !kept_shootable {
        return true;
    }
    if kept_shootable && !other_shootable {
        return false;
    }
    if near < far * c.switch_share {
        return true;
    }
    near < c.switch_near_m && near + c.switch_margin_m <= far
}

/// [D8] What of `blocked` stops this tick's shot. The client fires whatever lies along the view (`fire_pred` 0x2E3CB0: the
/// weapon usable, no jump, FIRE, a round; no ray, `docs/notes/weapon_fire.md`): the ray tests are the bot's own. Before a burst
/// they stand: the first shot waits for its view and its aim to be clear. A burst's trigger already `holding` is held to the
/// burst's end, as the live humans' bursts are drawn (`burst_human`), while the sight test shows a part of the target
/// ([`super::super::aimpoint::Aim::Shows`]): its view's or its aim's ray to the aim point meeting an edge then does not let it go
/// (it did in 62 % of the cuts, the diagnostic bench's D8, a cut burst firing a median 2 of its 11 planned shots). Nothing of the
/// target in sight ([`super::super::aimpoint::Blocked::Hidden`], or a spray's point) still stops it.
pub(super) fn ray_stops(
    blocked: Option<super::super::aimpoint::Blocked>,
    holding: bool,
    aimed: &super::super::aimpoint::Aim,
) -> Option<super::super::aimpoint::Blocked> {
    use super::super::aimpoint::Blocked;
    match blocked {
        Some(_ray @ (Blocked::View(_) | Blocked::Aim(_))) if holding && aimed.sees_body() => {
            bench!(burst_rays::held(_ray));
            None
        }
        other => other,
    }
}

/// [measure] The gate of what kept a shot from going clear.
pub(super) fn blocked_gate(blocked: super::super::aimpoint::Blocked) -> u32 {
    match blocked {
        super::super::aimpoint::Blocked::Hidden => gate::HIDDEN,
        super::super::aimpoint::Blocked::View(_) => gate::VIEW_RAY,
        super::super::aimpoint::Blocked::Aim(_) => gate::AIM_RAY,
    }
}

impl Reflex {
    /// [friends] The teammate it held fire for at its last tick, if any.
    #[cfg(test)]
    pub(crate) fn held_for(&self) -> Option<super::super::friends::Held> {
        self.shots.held_for
    }

    /// [friends] The trace line of the last tick's shot, fired or held,
    /// with the teammate nearest to the line as the bot had him
    /// ([`super::super::friends::closest`]), if he was within
    /// [`FRIEND_NOTE_ROOM_M`] of blocking it.
    pub(crate) fn take_friend_note(&mut self) -> Option<serde_json::Value> {
        self.notes.friend_note.take()
    }

    /// Recent enemy place this reflex directly fired on within `within_ms` of `now`.
    pub(crate) fn last_fire_target(&self, now: u32, within_ms: u32) -> Option<Place> {
        self.shots.last_fire
            .filter(|&(_, at)| now.saturating_sub(at) <= within_ms)
            .map(|(who, _)| who)
    }

    /// The place at which its last shot left, if that was within `within_ms` of `now`.
    pub(crate) fn fired_at(&self, now: u32, within_ms: u32) -> Option<Place> {
        self.shots.last_fired
            .filter(|&(_, at)| now.saturating_sub(at) <= within_ms)
            .map(|(who, _)| who)
    }

    /// Whether the last shot of this bot at `victim` left within `window_ms` before a bullet hit on him made at the
    /// world's time `hit_ms` (the bot decides up to the encoder's lead ahead of the world, so a shot that far past it
    /// still counts): the hit marker of its own bullet. When it did, the time of the shot and the share of a body's
    /// pool the nominal damage of the weapon it fires is ([`Gun::bullet_damage`]).
    pub(crate) fn shot_landed(&self, victim: Place, hit_ms: u32, window_ms: u32) -> Option<(u32, f32)> {
        let lead = (super::super::encode::LEAD_TICKS + 1) * survarium::v026g::match_msgs::TICK_MS;
        self.shots.last_fired
            .filter(|&(who, at)| who == victim && at <= hit_ms.saturating_add(lead) && hit_ms.saturating_sub(at) <= window_ms)
            .map(|(_, at)| (at, self.held_gun().bullet_damage.clamp(0.0, 1.0)))
    }

    /// TEST ONLY: whom it last fired at, and when.
    #[cfg(test)]
    pub(crate) fn last_fired(&self) -> Option<(Place, u32)> {
        self.shots.last_fired
    }

    /// TEST ONLY: this bot fired at `victim` at `at`.
    #[cfg(test)]
    pub(crate) fn fired_on(&mut self, victim: Place, at: u32) {
        self.shots.last_fired = Some((victim, at));
    }

    /// TEST ONLY: [TR2] the trigger pressed at `now` at `target`, 30 m off, by the seen path with a rifle (`burst_fired`).
    #[cfg(test)]
    pub(crate) fn pressed_at(&mut self, now: u32, place: Place, target: Place) {
        self.burst_fired(now, place, (target, 30.0, "seen", false), WeaponClass::Rifle);
    }

    /// A test's cover rule, as a think's `Situation::cover` gives it.
    #[cfg(test)]
    pub(crate) fn set_cover_rule(&mut self, rule: Option<super::super::tuning::CoverRule>) {
        self.through.cover_rule = rule;
    }

    /// The trigger this tick when the reflex `wants` to fire, and the rounds
    /// that leave: an automatic weapon fires while held, a shot at every
    /// pass of its fire clip; any other is pressed for `press_ms` (at most
    /// half its shot) and pressed again only after its cycle,
    /// `press_gap_ms` and the wait its kind takes at `distance`
    /// ([`FireTuning::wait_ms`]: a bolt action's sights brought back on
    /// him, a marksman rifle's slower presses at range), its rounds a press
    /// ([`Gun::a_press`], one but for a gun of fixed bursts; [`super::super::guns`] on why).
    pub(super) fn trigger(
        &mut self,
        wants: bool,
        allowed: bool,
        now: u32,
        c: &CombatTuning,
        distance: f32,
        rng: &mut Rng,
    ) -> bool {
        let held = *self.hands().held();
        let gun = held.gun;
        // A press under way is held to its end while the play allows fire
        // (a tick's tap might meet a weapon not ready to take it); its
        // round is counted already.
        if !gun.auto && allowed && now < self.shots.press_until {
            return true;
        }
        if !wants || held.rounds == 0 {
            self.shots.held_ms = 0;
            return false;
        }
        // An automatic's shots of the hold before this tick.
        let mut held_before = 0;
        let shots = if gun.auto {
            held_before = gun.shots_held(self.shots.held_ms);
            self.shots.held_ms += self.moment.tick_ms;
            gun.shots_held(self.shots.held_ms) - held_before
        } else if now < self.shots.next_press {
            return false;
        } else {
            let hold = c.press_ms.min(gun.shot_ms() as u32 / 2).max(1);
            self.shots.press_until = now + hold;
            self.shots.next_press =
                now + gun.cycle_ms() + c.press_gap_ms + c.fire.wait_ms(gun, distance, rng);
            gun.a_press.min(held.rounds)
        };
        let load = self.hands().held_mut();
        load.rounds = load.rounds.saturating_sub(shots);
        let emptied = shots > 0 && load.rounds == 0 && load.loadable() > 0;
        self.shots.fired = (now, shots);
        if shots > 0 {
            self.shots.last_fired = self.engage.target.map(|target| (target, now));
        }
        let fired = shots.min(held.rounds);
        if fired > 0 {
            // This tick's last round left as its `fired`-th shot: an automatic's k-th shot of the hold leaves k - 1 clips
            // after the hold began (`Gun::shots_held`, after any `spin_up_ms`), a press's first at once. Its clip ends a shot
            // later, and a bolt chambers after it while a round is left.
            let shot_ms = gun.shot_ms();
            let last = if gun.auto {
                let began = (now + self.moment.tick_ms).saturating_sub(self.shots.held_ms) as f32
                    + f32::from(gun.spin_up_ms);
                began + (held_before + fired - 1) as f32 * shot_ms
            } else {
                now as f32 + (fired - 1) as f32 * shot_ms
            };
            let chamber = if emptied { 0 } else { gun.chamber_ms };
            self.gun.clip_end = (last + shot_ms).ceil() as u32 + chamber;
            if emptied {
                self.gun.emptied = Some(self.gun.clip_end);
            }
        }
        true
    }

    /// The trigger let go at `now` though this tick's [`Reflex::tick`]
    /// fired (a jump: the weapon takes none while it fires,
    /// `weapon_core::can_jump` 0x2E3A70): the rounds it counted this tick
    /// are given back, a burst held starts again, and a weapon of a round a
    /// press may press again.
    pub(crate) fn hold_fire(&mut self, now: u32) {
        self.shots.held_ms = 0;
        self.shots.press_until = self.shots.press_until.min(now);
        let (at, shots) = std::mem::take(&mut self.shots.fired);
        if at == now && shots > 0 {
            let gun = self.hands().held().gun;
            let load = self.hands().held_mut();
            load.rounds = (load.rounds + shots).min(gun.magazine);
            if !gun.auto {
                self.shots.next_press = now;
            }
            // Not fired: not emptied, and no clip of this tick.
            self.gun.emptied = None;
            self.gun.clip_end = self.gun.clip_end.min(now);
        }
    }

    /// A round-by-round reload's loop goes on to its finish clip at the first
    /// round-end with the sights or the trigger held and a round in the
    /// weapon (the shotgun sub-FSM's predicates 0x339EE0 and 0x339EA0). Four
    /// branches of [`Self::combat_tick`] ask for the sights (a threat's look, a
    /// target just lost, the partner's death spot, a seen target) and none
    /// let them go, so 38 % of the SPAS-12's reloads in the recordings loaded
    /// one round and none reached six. While the loop runs the sights are
    /// down, and their aim-in counts afresh from its end; the finish clip is
    /// long enough for it. With a target seen or a threat on, the sights go
    /// down on purpose from the middle of the span before the round-end that
    /// is to end the loop ([`CombatTuning::reload_rounds_in_view`],
    /// [`super::super::guns::Load::cut_from`]). A magazine's reload takes no key but a weapon
    /// switch, and is left alone.
    pub(super) fn keep_loop_going(&mut self, over: &mut Override, _now: u32, _c: &CombatTuning) {
        if self.hands().held().loading() {
            over.keys &= !key::AIM;
            self.aim.aim_since = None;
        }
    }

    /// Whether the trigger is to be pressed for a shot that may go: an automatic weapon in bursts (a burst begun is held to its
    /// end; a new one after its pause), any other weapon at every cycle of its own. False: in the pause between two bursts.
    pub(super) fn shot_wanted(&mut self, gun: &Gun, now: u32, distance: f32, (aim, skill): (&AimTuning, f32), rng: &mut Rng) -> bool {
        let c = &aim.combat;
        match gun.handling {
            Handling::Burst(_) if now < self.bursts.burst_until => true,
            // [range-fire] A burst as long as the live humans hold this class at this distance, by the skill (a tap when it is
            // one cycle or less); with the switch off, as the best players hold it (a tap, more often far).
            Handling::Burst(class) if now >= self.bursts.pause_until => {
                let class = c.fire.auto_class(gun, class);
                let (c_i, band) = (usize::from(class == AutoClass::Rifle), BurstStats::band(distance));
                let pull = mix((c.recoil_pull_low, c.recoil_pull), skill);
                // Only the classes routes' data has (an SMG, a rifle); a machine gun, an automatic pistol or shotgun keeps the rows.
                let has_data = matches!(c.fire.class_of(gun), WeaponClass::Smg | WeaponClass::Rifle);
                let mut hold = if has_data {
                    let human = &c.fire.burst_human;
                    let u = rng.unit();
                    let drawn = human.held_ms(class, distance, skill, u);
                    let cycle_ms = 60_000.0 / gun.rpm.max(1) as f32;
                    let tap = drawn <= cycle_ms;
                    // A tap holds its drawn length too (one cycle or less: one round, the humans' 50 ms tick), not the rows'
                    // `tap_ms`, which at 650 rpm is up to two.
                    let hold = drawn.round().max(1.0) as u32;
                    self.bursts.burst_stats.human[c_i][band] += 1;
                    self.bursts.burst_stats.taps[c_i][band] += u32::from(tap);
                    self.bursts.burst_stats.planned_ms[c_i][band] += u64::from(hold);
                    self.bursts.burst_note = Some(serde_json::json!({
                        "t": now, "burst": "human", "class": if c_i == 1 { "rifle" } else { "smg" },
                        "distance": (distance * 10.0).round() / 10.0, "band": band, "skill": (skill * 1000.0).round() / 1000.0,
                        "u": (u * 1000.0).round() / 1000.0, "drawn_ms": drawn.round(), "cycle_ms": cycle_ms.round(),
                        "tap": tap, "hold_ms": hold, "pull": (pull * 1000.0).round() / 1000.0,
                    }));
                    hold
                } else {
                    let hold = c.fire.burst_ms(class, distance, aim.burst_ms, rng);
                    self.bursts.burst_stats.rows[c_i][band] += 1;
                    self.bursts.burst_note = Some(serde_json::json!({
                        "t": now, "burst": "rows", "class": if c_i == 1 { "rifle" } else { "smg" },
                        "why": "no_human_data", "gun_class": format!("{:?}", c.fire.class_of(gun)),
                        "distance": (distance * 10.0).round() / 10.0, "band": band, "hold_ms": hold,
                        "pull": (pull * 1000.0).round() / 1000.0,
                    }));
                    hold
                };
                // Continuous-stream (Flamethrower) and spin-up (Gatling) weapons hold at least
                // `spin_up_ms + 900 ms` with zero inter-burst pause so they never drop spin or
                // sputter mid-stream.
                let sustained = gun.continuous_fire || gun.spin_up_ms > 0;
                if sustained {
                    hold = hold.max(u32::from(gun.spin_up_ms) + 900);
                }
                self.bursts.burst_stats.pull_milli += (pull * 1000.0).round() as u64;
                self.bursts.burst_stats.bursts += 1;
                self.close_burst();
                self.bursts.burst_open = Some(OpenBurst { class: c_i, band, first: now, last: None });
                self.bursts.burst_until = now + hold;
                let pause = if sustained {
                    0
                } else {
                    c.fire
                        .pause_ms(class, distance, rng)
                        .unwrap_or_else(|| rng.range(aim.pause_ms.0 as f32, aim.pause_ms.1 as f32) as u32)
                };
                self.bursts.pause_until = self.bursts.burst_until + pause;
                true
            }
            Handling::Burst(_) => false,
            _ => true,
        }
    }

    /// Fire through cover (P4b), with the target lost: a bot that was firing at an enemy goes on, for
    /// [`CombatTuning::fire_through_ms`] after the last part of him it saw, at the place that part was, while the line there
    /// keeps [`CombatTuning::fire_through_share`] of a bullet's damage by the game's rule (the pierce of the bot's cover
    /// tests), no mate stands in it and the burst before was [`CombatTuning::fire_through_gap_ms`] ago. Fire already going
    /// only: the last shot at him is within the same time, and an automatic weapon's burst under way is held to its end, no
    /// new one (it would start a pause that delays the next real shot). Nothing else is read of the hidden enemy: his place is the one
    /// the bot saw, not where he is.
    pub(super) fn fire_through(
        &mut self,
        (me, view): (&PlaceView, &MatchView),
        now: u32,
        fire_allowed: bool,
        (aim, skill): (&AimTuning, f32),
        (legs, reload, carry): (Option<Legs>, u32, bool),
        rng: &mut Rng,
    ) -> Option<Override> {
        let c = &aim.combat;
        if now < self.gun.busy_until || (reload & !key::AIM) != 0 {
            log::trace!(
                "reflex: fire_through skipped while busy/reloading (now={now}, busy_until={}, reload_keys={:#x})",
                self.gun.busy_until,
                reload & !key::AIM
            );
            return None;
        }
        if self.smoke.smoke_lost {
            log::trace!("reflex: fire_through skipped while target lost to smoke");
            return None;
        }
        let rule = self.through.cover_rule.filter(|_| fire_allowed && c.fire_through_ms > 0 && !self.dry())?;
        let (who, body, _) = self.aim.sight.last_place(now, c.fire_through_ms)?;
        // Low, at his belly standing (a crouched head): the place a body that ducked behind a crate is, which the part he showed
        // last, over the crate, is not.
        let at = super::super::aimpoint::Part::Belly.point_at(super::super::aimpoint::BodyAt { crouched: false, ..body }, me.eye());
        if view.smoke.veil(view.clock, &self.smoke.smoke_tuning).hides(me.eye(), at) {
            log::trace!("reflex: fire_through skipped — live smoke veil hides target");
            return None;
        }
        // Fire already going at him.
        self.shots.last_fire.filter(|&(shot_who, shot_at)| shot_who == who && now <= shot_at + c.fire_through_ms)?;
        // He is hidden: one that is seen is the seen branch's.
        let gun = self.hands().held().gun;
        let distance = at.distance_xz(me.feet);
        let ceiling_m = self.target_ceiling_m(aim);
        if distance > c.fire_range_m(gun, ceiling_m) || self.hands().held().rounds == 0 {
            return None;
        }
        // Use the held weapon+ammo's actual pierce (falling back to rule.pierce for synthetic test guns)
        // and refuse armored cover for buckshot (pierce <= 0.05) so shotguns do not waste shells on cover.
        let weapon_pierce = weapon_pierce_of(gun.item);
        let buckshot = match weapon_pierce {
            Some(p) => p <= FIRE_THROUGH_MIN_PIERCE,
            None => c.fire.class_of(gun) == WeaponClass::Shotgun,
        };
        if buckshot {
            log::trace!("reflex: fire_through refused for low-pierce/buckshot gun {}", gun.item);
            self.through.through_stats.refused_share += 1;
            return None;
        }
        let rule = super::super::tuning::CoverRule {
            pierce: weapon_pierce
                .and_then(mapdata::Pierce::new)
                .unwrap_or(rule.pierce),
            ..rule
        };
        // The view is on the place and the sights as they were for fire already going.
        let off = off_by(me, at, (0.0, 0.0));
        let aimed_in = self.aim.aim_since.is_some_and(|since| now >= self.aim_from(since, c) + gun.aim_ms + c.aim_in_margin_ms);
        if off > aim.fire_within_deg.to_radians() || !(aimed_in || hip_cone_fits(me, gun, self.footwork.strafe_fire, distance, c)) {
            return None;
        }
        let keys = reload | if carry { key::AIM } else { 0 };
        let lines = Self::fire_lines(me, view, (at, (0.0, 0.0), 0.0), now, &aim.friends);
        let friend = super::super::friends::blocking_with(
            me,
            view,
            &super::super::friends::Shot {
                dirs: &lines.0,
                distance,
                spread: aim.friends.spread(gun, super::super::friends::Sights::of(aimed_in, me.keys, self.footwork.strafe_fire)),
                ahead_s: lines.1,
            },
            &aim.friends,
            |from, to| self.aim.sight.line_clear(from, to),
        );
        let share = self.aim.sight.damage_share(me.eye(), at, rule, c.fire_through_share)?;
        if share < c.fire_through_share {
            self.through.through_stats.refused_share += 1;
            return None;
        }
        if friend.is_some() {
            self.through.through_stats.refused_friend += 1;
            return None;
        }
        // One burst a gap (any other weapon: one shot): a burst under way goes to its end, a new one waits.
        let burst_gun = matches!(gun.handling, Handling::Burst(_));
        let gap_over = self.through.through_at.is_none_or(|began| now >= began + c.fire_through_gap_ms);
        if !(burst_gun && now < self.bursts.burst_until) && !gap_over {
            self.through.through_stats.refused_gap += 1;
            return None;
        }
        // A burst of an automatic weapon begun here leaves the pause after it as it was: the pause belongs to fire at a target
        // seen, and would delay the next real shot (the first bench, -2.9 % shots at a target).
        let (began_burst, pause_before) = (burst_gun && self.bursts.burst_until <= now, self.bursts.pause_until);
        if !self.shot_wanted(gun, now, distance, (aim, skill), rng) {
            return None;
        }
        if began_burst {
            self.bursts.pause_until = pause_before;
        }
        let fire = self.trigger(true, fire_allowed, now, c, distance, rng);
        if !fire {
            return None;
        }
        if gap_over {
            self.through.through_at = Some(now);
            self.through.through_stats.bursts += 1;
        }
        self.through.through_stats.ticks += 1;
        self.shots.last_fire = Some((who, now));
        self.burst_fired(now, me.place, (who, distance, "through", false), c.fire.class_of(gun));
        Some(Override {
            look_at: Some(at),
            fire,
            keys,
            legs,
            band_m: self.outrange.band,
            ..Override::default()
        })
    }

    /// True "Fix & Flank" Pinner suppression (`0` extra raycasts): while `pinning_target` matches
    /// the cached `last_seen_edge` within `3_500 ms` and `last_fire` within `4_000 ms`, fires at
    /// most 2 short bursts (`150..=250 ms` on, `900..=1_150 ms` apart) while holding `key::AIM`
    /// onto that exact cached peek edge. Guarded by ammo reserve, `Veil::hides` (0 rays), and
    /// `friends::blocking` (0 rays).
    pub(super) fn suppress_edge(
        &mut self,
        (me, view): (&PlaceView, &MatchView),
        now: u32,
        fire_allowed: bool,
        (aim, aim_since, legs, reload): (&AimTuning, Option<u32>, Option<Legs>, u32),
        rng: &mut Rng,
    ) -> Option<Override> {
        const SEEN_WINDOW_MS: u32 = 3_500;
        const FIRE_WINDOW_MS: u32 = 4_000;
        const MAX_BURSTS: u8 = 2;

        if now < self.gun.busy_until
            || (reload & !key::AIM) != 0
            || !fire_allowed
            || self.dry()
            || self.smoke.smoke_lost
        {
            return None;
        }
        let who = self.moment.tempo.pinning_target?;
        let (seen_who, edge, seen_at) = self.aim.sight.last_seen_edge(now, SEEN_WINDOW_MS)?;
        if seen_who != who {
            return None;
        }
        self.shots.last_fire
            .filter(|&(shot_who, shot_at)| shot_who == who && now.saturating_sub(shot_at) <= FIRE_WINDOW_MS)?;

        let c = &aim.combat;
        let held = *self.hands().held();
        let gun = held.gun;
        let class = c.fire.class_of(gun);
        if !matches!(class, WeaponClass::Rifle | WeaponClass::Smg | WeaponClass::MachineGun)
            || matches!(gun.handling, Handling::Bolt | Handling::Barrels)
        {
            return None;
        }
        if held.rounds <= (gun.magazine / 3).max(4) {
            return None;
        }
        let distance = edge.distance_xz(me.feet);
        let ceiling_m = self.target_ceiling_m(aim);
        if distance > c.fire_range_m(gun, ceiling_m) {
            return None;
        }
        if view.smoke.veil(view.clock, &self.smoke.smoke_tuning).hides(me.eye(), edge) {
            return None;
        }

        let effective_aim_since = aim_since.unwrap_or(now);
        let aimed_in = now >= self.aim_from(effective_aim_since, c) + gun.aim_ms + c.aim_in_margin_ms;
        let lines = Self::fire_lines(me, view, (edge, (0.0, 0.0), 0.0), now, &aim.friends);
        if super::super::friends::blocking(
            me,
            view,
            &super::super::friends::Shot {
                dirs: &lines.0,
                distance,
                spread: aim.friends.spread(gun, super::super::friends::Sights::of(aimed_in, me.keys, self.footwork.strafe_fire)),
                ahead_s: lines.1,
            },
            &aim.friends,
        )
        .is_some()
        {
            return None;
        }

        if self.suppress.suppress_episode != Some((who, seen_at)) {
            self.suppress.suppress_episode = Some((who, seen_at));
            self.suppress.suppress_bursts = 0;
            self.suppress.suppress_burst = None;
            self.suppress.suppress_next_at = now;
        }
        if self.suppress.suppress_burst.is_some_and(|(_, end)| now >= end) {
            self.suppress.suppress_burst = None;
        }
        if self.suppress.suppress_burst.is_none() && (self.suppress.suppress_bursts >= MAX_BURSTS || now < self.suppress.suppress_next_at) {
            return None;
        }

        self.aim.aim_since = Some(effective_aim_since);
        let on_edge = off_by(me, edge, (0.0, 0.0)) <= aim.fire_within_deg.to_radians();
        let mut fire = false;
        if on_edge {
            if self.suppress.suppress_burst.is_none() {
                let dur = 150 + (((me.place as u32).wrapping_mul(73) ^ seen_at ^ u32::from(self.suppress.suppress_bursts)) % 101);
                let gap = 900 + (((me.place as u32).wrapping_mul(131) ^ seen_at) % 251);
                self.suppress.suppress_burst = Some((now, now.saturating_add(dur)));
                self.suppress.suppress_bursts += 1;
                self.suppress.suppress_next_at = now.saturating_add(gap);
            }
            if self.suppress.suppress_burst.is_some_and(|(_, end)| now < end) {
                let pause_before = self.bursts.pause_until;
                fire = self.trigger(true, fire_allowed, now, c, distance, rng);
                self.bursts.pause_until = pause_before;
                if fire {
                    self.burst_fired(now, me.place, (who, distance, "suppress", false), class);
                }
            }
        }
        Some(Override {
            look_at: Some(edge),
            fire,
            keys: reload | key::AIM,
            legs,
            band_m: self.outrange.band,
            ..Override::default()
        })
    }

    /// [aimpoint] [`super::super::aimpoint::Sight::blocked`] with the view (and
    /// the view it turns to) `lift` higher: what keeps the shot from going
    /// clear, if anything.
    pub(super) fn shot_blocked(
        &self,
        me: &PlaceView,
        aimed: &super::super::aimpoint::Aim,
        error: (f32, f32),
        lift: f32,
    ) -> Option<super::super::aimpoint::Blocked> {
        if lift == 0.0 {
            return self.aim.sight.blocked(me, aimed, error);
        }
        let (lowest, highest) = Pitch::limits();
        let lifted = PlaceView {
            pitch: (me.pitch + lift).clamp(lowest, highest),
            ..me.clone()
        };
        self.aim.sight
            .blocked(&lifted, aimed, (error.0, error.1 + lift))
    }

    /// [friends] The lines a shot may take (the view now and the view it
    /// turns to, `point` with `error`, each `lift` higher as
    /// [`Self::clear_shot`]'s), and how far ahead of the view's clock
    /// teammates are led for the tick decided, `now`, seconds
    /// ([`super::super::tuning::FriendlyFireTuning::lead`]). `me` and `point` are
    /// what the gun is pointed with: the eye led to the tick
    /// (`CombatTuning::lead_own`) and the aim point led along the target
    /// (`lead_target`), not his body.
    pub(super) fn fire_lines(
        me: &PlaceView,
        view: &MatchView,
        (point, error, lift): (Vec3, (f32, f32), f32),
        now: u32,
        t: &super::super::tuning::FriendlyFireTuning,
    ) -> ([Vec3; 2], f32) {
        use super::super::geom::view_dir;
        let to = point - me.eye();
        let (lowest, highest) = Pitch::limits();
        let dirs = [
            view_dir(me.yaw, (me.pitch + lift).clamp(lowest, highest)),
            view_dir(
                yaw_of([to.x, to.z]) + error.0,
                to.y.atan2(to.x.hypot(to.z)) + error.1 + lift,
            ),
        ];
        // At most the encoder's lead past the clock's tick.
        let most = (super::super::encode::LEAD_TICKS + 1) * survarium::v026g::match_msgs::TICK_MS;
        let ahead_s = (now.saturating_sub(view.clock).min(most) + t.lead_extra_ms) as f32 / 1000.0;
        (dirs, ahead_s)
    }

    /// [friends] The trace line of a shot `fired` or held at `target` (and
    /// its distance), with the teammate nearest to blocking it as the bot
    /// had him, if he was within [`FRIEND_NOTE_ROOM_M`]: where the bot had
    /// itself and him, how near the line and its margin, how old his
    /// world was.
    #[allow(clippy::too_many_arguments, reason = "a trace note with one caller: what it writes")]
    pub(super) fn note_friend(
        &mut self,
        me: &PlaceView,
        view: &MatchView,
        (dirs, ahead_s): &([Vec3; 2], f32),
        (target, distance): (Place, f32),
        (gun, sights): (&Gun, super::super::friends::Sights),
        fired: bool,
        now: u32,
        t: &super::super::tuning::FriendlyFireTuning,
    ) {
        let Some(near) =
            super::super::friends::closest(me, view, &super::super::friends::Shot { dirs, distance, spread: t.spread(gun, sights), ahead_s: *ahead_s }, t)
                .filter(|near| near.room() <= FRIEND_NOTE_ROOM_M)
        else {
            return;
        };
        let him = view.place(near.who);
        let round = |v: f32| (v * 1000.0).round() / 1000.0;
        let at = |v: Vec3| [round(v.x), round(v.y), round(v.z)];
        self.notes.friend_noted = now;
        self.notes.friend_note = Some(serde_json::json!({
            "t": now, "bot": me.place, "friend": if fired { "fired" } else { "held" },
            "clock": view.clock, "target": target, "distance": round(distance),
            "pos": at(me.feet), "yaw": round(me.yaw), "pitch": round(me.pitch),
            "keys": me.keys, "lines": [at(dirs[0]), at(dirs[1])],
            "mate": near.who, "mate_pos": at(near.feet), "mate_bot": him.map(|h| h.bot),
            "mate_velocity": him.map(|h| [round(h.velocity[0]), round(h.velocity[1])]),
            "mate_keys": him.map(|h| h.keys), "mate_seen_at": him.map(|h| h.seen_at),
            "along": round(near.s), "gap": near.gap.map(round), "margin": round(near.margin),
            "touch": near.touch, "held_for": self.shots.held_for.map(|h| h.who),
        }));
    }
}
