//! A trusted world's objects section: the anomalies and their fields, the launched grenades, and the bear traps with what they
//! caught.

use std::sync::Arc;

use mapdata::Vec3;
use survarium::v026g::match_msgs::traps::PlacedTrap;
use survarium::v026g::match_msgs::traps::TrapState;

use super::super::side::{Scope, Side};
use super::super::view::Clock;
use super::super::view::Place;
use super::super::{Bots, artefact_know, field_source, trap_know, trap_react, traps};
#[cfg(test)]
use super::super::{live_zones, plays};

impl Bots {
    /// A trusted world's objects section: the anomalies' states put right.
    /// Returns (cores read, cores missed).
    pub(crate) fn anomalies_from_world(&mut self, objects: &[u8], time: u32) -> (usize, usize) {
        // What the simulation said of the cores' artefacts, to count against the world
        // (`artefact_know`; none while it is off).
        let predicted = self.features.artefacts.as_ref().and_then(|_| {
            let anomalies = self.tactics.as_ref().or(self.loading.as_ref().map(|l| &l.tactics))?.hazards.anomalies()?;
            Some(artefact_know::ArtefactKnow::predicted(anomalies))
        });
        let mut synced: Vec<usize> = Vec::new();
        let read = self.clocked_tactics().map_or((0, 0), |tactics| {
            let report = tactics.hazards.sync_from_world(objects, time);
            synced = report.synced.iter().map(|s| s.core).collect();
            (report.synced.len(), report.missed.len())
        });
        if let (Some(predicted), Some(know), Some(anomalies)) = (
            predicted,
            self.features.artefacts.as_mut(),
            self.tactics.as_ref().or(self.loading.as_ref().map(|l| &l.tactics)).and_then(|t| t.hazards.anomalies()),
        ) {
            know.observe(&predicted, anomalies, &synced, time);
        }
        // The same world, as the live zones (the timed cores' states).
        self.fields_from_world(time);
        read
    }

    /// The anomaly fields the cores show after a trusted world (`field_source::v1`) merged with
    /// active `FLM1` fire pools (`field_source::fire_pools`) at match time `time`: the live zones
    /// of this match (`Tuning::live_zones`; off: nothing is read and nothing changes). Returns the
    /// fields the board holds.
    fn fields_from_world(&mut self, time: u32) -> usize {
        self.features.fire_pools.retain(|pool| pool.end_ms() > time);
        let fire_fields = field_source::fire_pools(self.features.fire_pools.iter().copied(), time);
        self.clocked_tactics().map_or(0, |tactics| {
            let mut fields = tactics
                .hazards
                .anomalies()
                .map(|anomalies| field_source::v1(anomalies, &tactics.world.map))
                .unwrap_or_default();
            fields.extend(fire_fields);
            tactics.hazards.set_fields(&fields, &tactics.world.grid, time);
            tactics.hazards.live.fields().len()
        })
    }

    /// Active `FLM1` napalm pools from a trusted world's bullets section: updates the live hazard
    /// board whenever the active fire-pool set changes.
    pub(crate) fn fire_pools_from_world(
        &mut self,
        pools: &[srp_validate::world::FirePoolWire],
        time: u32,
    ) -> usize {
        let next: Vec<_> = pools
            .iter()
            .copied()
            .filter(|pool| pool.end_ms() > time)
            .collect();
        if next == self.features.fire_pools {
            return self.tactics.as_ref().map_or(0, |t| t.hazards.live.fields().len());
        }
        self.features.fire_pools = next;
        self.fields_from_world(time)
    }

    /// The bench's source (`standin_fields`): the fields of a world as the generator lists them, with no world bytes.
    #[cfg(test)]
    pub(crate) fn fields_given(&mut self, fields: &[live_zones::WorldField], time: u32) -> usize {
        self.clocked_tactics().map_or(0, |tactics| {
            tactics.hazards.set_fields(fields, &tactics.world.grid, time);
            tactics.hazards.live.fields().len()
        })
    }

    /// The launched grenades of a trusted world's objects section (`match_msgs::grenades`): each smoke cloud whose
    /// grenade it shows is put where the grenade really is ([`view::Tracker::grenade_bodies`]). Returns how many it
    /// held.
    pub(crate) fn grenades_from_world(&mut self, objects: &[u8], time: u32) -> usize {
        let found = survarium::v026g::match_msgs::grenades::find(objects, time);
        if !found.is_empty() {
            let world = self.tactics.as_ref().map(|t| t.world.clone());
            self.tracker.grenade_bodies(&found, world.as_deref(), time);
        }
        found.len()
    }

    /// The bench's stand-in human put a trap down (`SRP_BENCH_HUMAN_TRAPS_KNOWN=on`): his team knows it from that tick, which is more
    /// than a live team has (it learns a human mate's trap once seen, A168); the same entry a bot's release makes, confirmed by the next
    /// world that shows it.
    #[cfg(test)]
    pub(crate) fn bench_team_knows_trap(&mut self, scope: Scope, by: Place, at: Vec3, released: u32) {
        let (ring_m, keep_off) = (self.tuning_of(scope).traps.ring_m, self.tuning_of(scope).traps.keep_off);
        let state = self.sides.of_mut(scope);
        state.knowledge.trapping.traps.promise(by, at, released);
        if let Some(tactics) = self.tactics.as_ref() {
            state.refresh_traps(&tactics.world.grid, ring_m, Some(keep_off));
        }
    }

    /// The bot at `place` alone knows of the trap laid at `at` at `released`: a mission's man who was told of it, or the bench's
    /// stand-in human who put it down ([G61]). He knows it as a placer knows his own, so he keeps off it and does not take it for
    /// another's (`traps::BotState::mine`); his field is built again at once, as a bot's own release makes it at its next think.
    pub(crate) fn man_knows_trap(&mut self, place: Place, at: Vec3, released: u32) {
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return;
        };
        if bot.features.traps.mine.standing().any(|trap| trap.at.distance_xz(at) < trap_know::SAME_M) {
            return;
        }
        bot.features.traps.mine.promise(place, at, released);
        let tuning = self.sides.tuning_of(bot.scope()).clone();
        if let Some(tactics) = self.tactics.as_ref() {
            traps::take_fields(bot, self.sides.of(bot.scope()), &tactics.world.grid, tuning.traps.ring_m, Some(tuning.traps.keep_off));
        }
    }

    /// A trap lies at `at` that spares the bots of `side`: they walk over it, and neither shoot it nor disarm it.
    pub(crate) fn trap_spares(&mut self, side: Side, at: Vec3) {
        for (state, _) in self.sides.iter_with_crews_mut().filter(|(state, _)| state.scope.side() == side) {
            state.features.traps.spares_us.push(at);
        }
    }

    /// A trusted world's objects section: the bear traps the teams' bots
    /// promised confirmed, followed and dropped (`trap_know.rs`), and newly
    /// appeared armed traps within deploy reach of a live human attributed to
    /// that human's team. Returns the traps the world shows (0 while no bot or
    /// human trap tracking is active).
    pub(crate) fn traps_from_world(&mut self, objects: &[u8], time: u32) -> usize {
        let own = self.sides.iter().any(|state| !state.knowledge.trapping.traps.all().is_empty());
        // [G61] A bot that put down traps only it knows (the bench's stand-in human).
        let mine = self.bots.iter().flatten().any(|bot| !bot.features.traps.mine.all().is_empty());
        let found = survarium::v026g::match_msgs::traps::find(objects, time);
        let human_armed = self.tracker.has_humans() && found.iter().any(|t| t.state == TrapState::Armed);
        // Save the previous world's armed positions before `log_went_off` updates `trap_log.armed`,
        // so only newly appeared armed traps are candidates for human placer attribution.
        let prev_armed = if human_armed {
            self.features.trap_log.armed.clone()
        } else {
            Vec::new()
        };
        // [A302] For the match log, whatever the tuning, before the teams drop what went off.
        self.log_went_off(&found, time);
        self.hear_snaps(&found, time);
        // The armed traps of the world, for the bots' notice.
        let armed = Arc::new(trap_react::armed_of(&found));
        let mut went_off: Vec<(Scope, Vec3)> = Vec::new();
        let match_m = 2.0 * trap_know::DEPLOY_M;
        for (state, crew) in self.sides.iter_with_crews_mut() {
            if own {
                let fired = state.knowledge.trapping.traps.sync(time, &found, match_m);
                went_off.extend(fired.into_iter().map(|at| (state.scope, at)));
                if let Some(tactics) = self.tactics.as_ref() {
                    state.refresh_traps(&tactics.world.grid, crew.tuning.traps.ring_m, Some(crew.tuning.traps.keep_off));
                }
            }
            let spares_us = &state.features.traps.spares_us;
            let is_spared = |trap: &PlacedTrap| {
                let lies = Vec3::from_array(trap.position);
                spares_us.iter().any(|at| at.distance_xz(lies) < trap_know::SAME_M && (at.y - lies.y).abs() < 1.5)
            };
            state.features.traps.world_traps = if armed.iter().any(is_spared) {
                Arc::new(armed.iter().filter(|trap| !is_spared(trap)).copied().collect())
            } else {
                armed.clone()
            };
        }
        // [#2081] Every bot's guard takes a promised trap's real place from the world at once (`traps::guard_discs`).
        let standing: Arc<Vec<Vec3>> = Arc::new(
            found.iter().filter(|t| t.state == TrapState::Armed).map(|t| Vec3::from_array(t.position)).collect(),
        );
        for bot in self.bots.iter_mut().flatten() {
            bot.features.traps.world_armed = standing.clone();
        }
        // [G61] The traps only their placer knows, followed as the team's are; what became of them is the bench's to count (no own-trap
        // count: they are not the bots').
        if mine {
            for bot in self.bots.iter_mut().flatten().filter(|bot| !bot.features.traps.mine.all().is_empty()) {
                bot.features.traps.mine.sync(time, &found, match_m);
            }
        }
        // Attribute newly appeared armed traps not promised by any bot to a nearby alive human's team
        // so allied bots avoid them without treating their human teammate's bear trap as an enemy trap.
        if human_armed {
            /// Same-trap distance threshold matching `trap_know::SAME_M`.
            const SAME_TRAP_M: f32 = 0.3;
            /// Maximum age of a newly appeared trap in a world (covers 1-5 s world intervals).
            const NEW_TRAP_MAX_AGE_MS: u32 = 6_000;
            let mut attributed = Vec::new();
            for trap in found.iter().filter(|t| t.state == TrapState::Armed) {
                let at = Vec3::from_array(trap.position);
                if time.saturating_sub(trap.placed_ms) > NEW_TRAP_MAX_AGE_MS {
                    continue;
                }
                if prev_armed.iter().any(|p| p.distance_xz(at) < SAME_TRAP_M && (p.y - at.y).abs() < 1.5) {
                    continue;
                }
                let known_team = self.sides.iter().any(|state| {
                    state.knowledge
                        .trapping.traps
                        .all()
                        .iter()
                        .any(|k| k.placed_ms == trap.placed_ms && k.at.distance_xz(at) < SAME_TRAP_M)
                });
                let known_mine = self.bots.iter().flatten().any(|bot| {
                    bot.features
                        .traps
                        .mine
                        .all()
                        .iter()
                        .any(|k| k.placed_ms == trap.placed_ms && k.at.distance_xz(at) < SAME_TRAP_M)
                });
                if known_team || known_mine {
                    continue;
                }
                if let Some((placer, scope)) = self.tracker.nearest_human(at, trap_know::DEPLOY_M)
                    && let Some(slot) = self.sides.slot(scope)
                {
                    self.sides.state_mut(slot).knowledge.trapping.traps.promise(placer, at, trap.placed_ms);
                    attributed.push(slot);
                    log::debug!(
                        "traps: attributed human bear trap at ({:.1}, {:.1}, {:.1}) (placed {} ms) to player {placer} ({})",
                        at.x, at.y, at.z, trap.placed_ms, scope.side()
                    );
                }
            }
            for slot in self.sides.slots().filter(|slot| attributed.contains(slot)) {
                let (state, crew) = self.sides.parts_mut(slot);
                let _ = state.knowledge.trapping.traps.sync(time, &found, match_m);
                if let Some(tactics) = self.tactics.as_ref() {
                    state.refresh_traps(&tactics.world.grid, crew.tuning.traps.ring_m, Some(crew.tuning.traps.keep_off));
                }
            }
        }
        if !went_off.is_empty() {
            self.count_own_traps(time, &went_off);
        }
        found.len()
    }

    /// A trap the last world showed armed that this one shows fired went off
    /// under the body nearest it: a sound of that body, heard like its steps
    /// (`SoundKind::Trap`, `traps.react.hear`). A disarmed trap makes none.
    fn hear_snaps(&mut self, found: &[PlacedTrap], time: u32) {
        let at = |trap: &PlacedTrap| Vec3::new(trap.position[0], trap.position[1], trap.position[2]);
        let near = self.sides.match_wide().traps.react.snap_near_m;
        for fired in found.iter().filter(|trap| trap.state == TrapState::Fired) {
            let spot = at(fired);
            if !self.features.snaps.armed.iter().any(|armed| armed.distance_xz(spot) < trap_know::MATCH_M)
            {
                continue;
            }
            if let Some(victim) = self.tracker.nearest_body(spot, near) {
                self.tracker.snap(victim, spot, time);
                self.features.snaps.heard += 1;
            }
        }
        self.features.snaps.armed = found
            .iter()
            .filter(|trap| trap.state == TrapState::Armed)
            .map(at)
            .collect();
    }

    /// [A302] A trap the last world showed armed that this one shows fired: kept for the match log with the body nearest it and,
    /// if a team of bots knows it, whose it was. No bot reads it.
    fn log_went_off(&mut self, found: &[PlacedTrap], time: u32) {
        let at = |trap: &PlacedTrap| Vec3::new(trap.position[0], trap.position[1], trap.position[2]);
        let mut went_off = Vec::new();
        for fired in found.iter().filter(|trap| trap.state == TrapState::Fired) {
            let spot = at(fired);
            if !self.features.trap_log.armed.iter().any(|armed| armed.distance_xz(spot) < trap_know::MATCH_M) {
                continue;
            }
            let by = self.sides.iter().find_map(|state| {
                state
                    .knowledge
                    .trapping.traps
                    .all()
                    .iter()
                    .find(|known| known.at.distance_xz(spot) < trap_know::MATCH_M)
                    .map(|known| (state.side(), known.by))
            });
            went_off.push(trap_know::WentOff {
                time,
                at: spot,
                placed_ms: fired.placed_ms,
                under: self.tracker.nearest_body(spot, 3.0),
                by,
            });
        }
        let log = &mut self.features.trap_log;
        log.went_off.extend(went_off);
        log.armed = found.iter().filter(|trap| trap.state == TrapState::Armed).map(at).collect();
    }

    /// [A302] The traps that went off since the last call, for the match log.
    pub(crate) fn take_traps_went_off(&mut self) -> Vec<trap_know::WentOff> {
        std::mem::take(&mut self.features.trap_log.went_off)
    }

    /// Snaps given to the bots' ears, for the bench.
    #[cfg(test)]
    pub(crate) fn snaps_heard(&self) -> u32 {
        self.features.snaps.heard
    }

    /// A team's trap went off: counted, and whether the body it caught is of the team: the alive body nearest it within the
    /// sensor's reach ([`traps::OWN_TRAP_CONTACT_M`], 0.67 m: the sensor's radius, the capsule's and the move margin; `booby_trap_core::on_enter`
    /// 0x304BD0 sets it off on the nearest body in the sensor, any team) as the world shows it. [#2081] Was any broken-legged body
    /// of the team within 8 m, which counted a mate hit in the legs near an enemy's catch.
    pub(crate) fn count_own_traps(&mut self, time: u32, went_off: &[(Scope, Vec3)]) {
        let world = self.tactics.as_ref().map(|t| t.world.clone());
        let clock = Clock::of_bodies(time);
        let view = self
            .tracker
            .view(&clock, &self.sides.match_wide().kin, world.as_deref());
        for &(scope, at) in went_off {
            let side = scope.side();
            self.features.own_traps.fired += 1;
            let caught = self
                .tracker
                .nearest_body(at, traps::OWN_TRAP_CONTACT_M)
                .and_then(|p| view.place(p))
                .is_some_and(|p| p.side == side);
            self.features.own_traps.own_team_caught += u32::from(caught);
            // [A309] The bench's line per trap of the bots that went off: whose, who stood nearest it (the catch), how long after
            // its press.
            #[cfg(test)]
            {
                let by = self.sides.of(scope).knowledge.trapping.traps.all().iter().find(|known| known.at.distance_xz(at) < 1.0).map(|known| known.by);
                let pressed = by
                    .and_then(|by| self.bots.iter().flatten().find(|b| b.place == by))
                    .and_then(|b| b.features.traps.pressed)
                    .filter(|(landed, _, _)| landed.distance_xz(at) < 1.0)
                    .map(|(_, _, when)| time.saturating_sub(when) as f32 / 1000.0);
                let under = self.tracker.nearest_body(at, traps::OWN_TRAP_CONTACT_M);
                let who = match (under, by) {
                    (None, _) => "nobody".to_string(),
                    (Some(p), Some(b)) if p == b => "placer".to_string(),
                    (Some(p), _) => match self.bots.get(p).and_then(|b| b.as_ref()) {
                        Some(b) if b.side == side => "mate".to_string(),
                        Some(_) => "enemy".to_string(),
                        None => format!("player {p} (not a bot)"),
                    },
                };
                eprintln!(
                    "  trap went off: {side} at ({:.1}, {:.1}) t {time} placer {} under {who} {} after the press",
                    at.x,
                    at.z,
                    by.map_or("unknown".to_string(), |b| b.to_string()),
                    pressed.map_or("unknown".to_string(), |s| format!("{s:.1} s")),
                );
            }
            // [A292] The bench's line per own-team catch: who, how long after the press, and the catcher's heading against the
            // placer's at the press (0 deg: the same way on, 180: coming back).
            #[cfg(test)]
            for bot in self.bots.iter().flatten().filter(|bot| bot.side == side && bot.hits.hurt.leg_broken) {
                let Some(me) = view.place(bot.place).filter(|p| p.feet.distance_xz(at) <= trap_know::CAUGHT_NEAR_M) else {
                    continue;
                };
                let by = self.sides.of(scope).knowledge.trapping.traps.all().iter().find(|known| known.at.distance_xz(at) < 1.0).map(|known| known.by);
                let press = by.and_then(|by| self.bots.iter().flatten().find(|b| b.place == by)).and_then(|b| b.features.traps.pressed).filter(|(landed, _, _)| landed.distance_xz(at) < 1.0);
                let who = if by == Some(bot.place) { "placer" } else { "mate" };
                let (after, heading) = match press {
                    Some((_, v, when)) => {
                        let (a, b) = (me.velocity, v);
                        let n = (a[0].hypot(a[1]) * b[0].hypot(b[1])).max(1e-6);
                        let deg = ((a[0] * b[0] + a[1] * b[1]) / n).clamp(-1.0, 1.0).acos().to_degrees();
                        let moving = a[0].hypot(a[1]) > 0.5 && b[0].hypot(b[1]) > 0.5;
                        (format!("{:.1} s", time.saturating_sub(when) as f32 / 1000.0), if moving { format!("{deg:.0} deg") } else { "none (standing)".into() })
                    }
                    None => ("unknown".into(), "unknown".into()),
                };
                // [A309] What moved it: its last order to the legs, whether it had a route, and its own fresh-trap guard.
                let go = match bot.playing.intent.go {
                    plays::Go::Stay => "stay".to_string(),
                    plays::Go::To { at: to, .. } => format!("to {:.1} m off (target {:.1} m from the trap)", to.distance_xz(me.feet), to.distance_xz(at)),
                };
                // [#2081 FIX 1] The team's known traps within 3 m of the one that fired: promised or confirmed, and how far off.
                let known_near: Vec<String> = self.sides.of(scope)
                    .knowledge
                    .trapping.traps
                    .all()
                    .iter()
                    .filter(|k| k.at.distance_xz(at) < 3.0)
                    .map(|k| format!("{:?} {:.2} m", k.phase, k.at.distance_xz(at)))
                    .collect();
                eprintln!("  trap own catch known: [{}]", known_near.join("; "));
                eprintln!(
                    "  trap own catch: {who}, {after} after the press, heading {heading} off the placer's at the press, speed {:.1}, play {:?}, go {go}, route {}, fresh guard {} ({} floors shut); thinks near it [{}]",
                    me.speed(),
                    bot.playing.assignment.as_ref().map(|a| a.kind),
                    bot.routing.route.is_some(),
                    bot.features.traps.fresh.is_some(),
                    bot.features.traps.fresh_shut.len(),
                    traps::NearMove::line(&bot.features.traps.near_moves, time)
                );
            }
            #[cfg(test)]
            for bot in self.bots.iter().flatten().filter(|bot| bot.side == side && bot.hits.hurt.leg_broken) {
                if view
                    .place(bot.place)
                    .is_some_and(|p| p.feet.distance_xz(at) <= trap_know::CAUGHT_NEAR_M)
                    && bot.features.traps.near.is_some_and(|(trap, _, _)| trap.distance_xz(at) < 1.0)
                {
                    let placer = self.sides.of(scope)
                        .knowledge
                        .trapping.traps
                        .all()
                        .iter()
                        .any(|known| known.at.distance_xz(at) < 1.0 && known.by == bot.place);
                    traps::passes::caught(bot, at, placer, view.place(bot.place).map_or(at, |p| p.feet));
                }
            }
        }
    }
}
