use super::super::commander::Wake;
use super::super::tactics::ZoneRule;
use super::super::{Bots, Recovery, Rng, RouteEnd, UnstickKind, kin, stuck};
use super::{Escape, Ledge, OnRoute, Press, Stop, WorldFix};

impl Bots {
    /// The keys the step presses: a hop's where one lands, else the escape's, with its notes.
    pub(super) fn fix_hop_way(&mut self, ctx: &mut WorldFix, route: OnRoute, stop: Stop, escape: Escape, ledge: Ledge) -> Option<Press> {
        let WorldFix { place, time, .. } = *ctx;
        let OnRoute { feet, .. } = route;
        let Stop { recovery, .. } = stop;
        let Escape { yaw, dropped, escape } = escape;
        let Ledge { jump, ledge } = ledge;
        let bot = self.bots.get_mut(place)?.as_mut()?;
        // [NV1] A hop at the hop's step, or at any step whose escape keys found no floor under their way (the live wedges of
        // 2026-12-04: FORWARD alone through every step, no key of the ladder sent, `Bot::arm_unstick`): a jump straight
        // forward (`stuck::HOP_KEYS`) where it lands on floor the grid knows (`stuck::hop_lands`, no hop off a lip) and steps into no zone
        // that is on. The jump only where the client takes it (`jump`); the hold's keys pass the lip guard after the jump's
        // tick (`drive::unstick_replay_at`).
        // [NV1, turned] The hop's way: the first of `stuck::hop_yaws` (straight on, then turned 45, 90 and 135 deg to each
        // side, then about) whose forward flight from that yaw lands and steps into no zone; the body turns to it and jumps
        // forward (`Bot::arm_hop`), as a human does.
        let hop = match (self.tactics.as_ref(), yaw) {
            (Some(tactics), Some(yaw))
                if jump != 0
                    && ledge.is_none()
                    && dropped.is_none()
                    && (recovery == Recovery::Hop || escape == 0) =>
            {
                let hop = |zone: &ZoneRule| {
                    stuck::hop_way(&tactics.world.grid, feet, yaw, |way| zone.lets_step(tactics, feet, feet + way * stuck::HOP_REACH_M, time))
                };
                ZoneRule::stuck_rules(bot.side).iter().find_map(hop)
            }
            _ => None,
        };
        let keys = stuck::unstick_keys(recovery, ledge.is_some(), escape, hop.is_some());
        // The hop's turn's ticks: the bot's own turn for its angle (`Motor::turn_ticks`), with a margin, within a cap.
        let hop_turn = hop.zip(yaw).map(|(along, yaw)| {
            let turn = bot.motor.turn_ticks(kin::wrap(along - yaw), stuck::HOP_FACE_RAD, stuck::HOP_TURN_CAP_TICKS);
            (along, stuck::hop_turn_budget(turn))
        });
        if let Some((along, yaw)) = hop.zip(yaw) {
            // The hop's press is told (and `Stuck::hopped`) by the replay, once it goes out (`drive::unstick_replay_at`).
            bot.note(
                &mut ctx.notes,
                time,
                format!(
                    "unstick: hop forward (keys {keys:#x}) after a turn of {:+.0} deg: {}",
                    kin::wrap(along - yaw).to_degrees(),
                    if escape == 0 { "no escape had a floor under its way" } else { "the hop's step" }
                ),
            );
        } else {
            // Which test refused the hop: the floor (no way lands) or the zones (every way that lands steps into one).
            let lands = || match (self.tactics.as_ref(), yaw) {
                (Some(tactics), Some(yaw)) => stuck::hop_way(&tactics.world.grid, feet, yaw, |_| true).is_some(),
                _ => false,
            };
            let no_hop = if jump == 0 {
                ", and the body may not jump"
            } else if lands() {
                ", and every way that lands steps into a zone"
            } else {
                ", and no hop lands"
            };
            if keys == 0 {
                // [NV1] Nothing to press at this step: the trace says why (before, the arm was skipped with no word).
                bench!(stuck::ladder::count(stuck::ladder::NO_KEYS));
                bot.note(&mut ctx.notes, time, format!("unstick: no key to press: no escape had a floor under its way{no_hop}"));
            } else if recovery == Recovery::Hop && dropped.is_none() {
                bot.note(&mut ctx.notes, time, format!("unstick: no hop at the hop's step{no_hop}: the escape keys {keys:#x}"));
            }
        }
        Some(Press { keys, hop_turn })
    }

    /// The step armed, and what the recovery ends: the route, the play, or both with a pause.
    pub(super) fn fix_unstick_armed(&mut self, ctx: &mut WorldFix, route: OnRoute, stop: Stop, escape: Escape, press: Press) -> Option<()> {
        let WorldFix { place, time, .. } = *ctx;
        let OnRoute { feet, .. } = route;
        let Stop { recovery, by_keys, beside } = stop;
        let Escape { dropped, .. } = escape;
        let Press { keys, hop_turn } = press;
        let bot = self.bots.get_mut(place)?.as_mut()?;
        let slot = self.sides.slot_of(bot.side);
        let ticks = |rng: &mut Rng, s: (f32, f32)| (rng.range(s.0, s.1) / kin::TICK_S) as u32;
        let kind = if dropped.is_some() {
            UnstickKind::LedgeDrop
        } else {
            UnstickKind::Floor
        };
        let start = self
            .tracker
            .body(place)
            .and_then(|body| body.estimate())
            .map_or(feet, |at| at.feet);
        let slid = self.sides.tuning_of(bot.side).unstick.shut_slid_walks;
        let leg = bot.routing.route.as_ref().and_then(|(route, _)| {
            let points = route.points();
            let k = if slid { route.segment_under(feet) } else { route.segment() };
            Some((*points.get(k)?, *points.get(k + 1)?))
        });
        if let Some((_, next)) = leg {
            bot.stuck.caught_before(time, feet, next.node);
        }
        match recovery {
            Recovery::BackOff => {
                let hold = ticks(&mut bot.rng, (0.5, 0.8));
                bot.arm_step(keys, hop_turn, hold, start, kind);
                bot.end_route(RouteEnd::NoProgress, time);
            }
            Recovery::Sidestep => {
                let hold = ticks(&mut bot.rng, (0.8, 1.3));
                bot.arm_step(keys, hop_turn, hold, start, kind);
                bot.end_play(time, "stuck twice there", &mut ctx.notes);
                self.sides.side_mut(slot).clock.wake(Wake::At(time));
            }
            // [NV1] The play was ended at the side step: the hop (or the escape) and the route planned again from where it
            // lands, as a back-off's.
            Recovery::Hop => {
                let hold = ticks(&mut bot.rng, (0.5, 0.8));
                bot.arm_step(keys, hop_turn, hold, start, kind);
                bot.end_route(RouteEnd::NoProgress, time);
            }
            Recovery::GiveUp => {
                let rule = &self.sides.tuning_of(bot.side).unstick;
                let held = leg.and_then(|(_, next)| bot.stuck.held_at_step(time, feet, next.node, by_keys, rule));
                if let Some(tactics) = self.tactics.as_ref()
                    && let Some((from, next)) = leg
                    && bot.stuck.shut_walk_on_give_up(
                        time,
                        &tactics.world.grid,
                        feet,
                        from,
                        next,
                        held,
                        beside,
                        bot.hits.hurt.last_hit_ms,
                        self.tracker.body(place).and_then(|body| body.estimate()).map(|at| at.yaw),
                    )
                {
                    bot.note(
                        &mut ctx.notes,
                        time,
                        format!(
                            "give-up shuts held walk leg {} -> {} for {} s",
                            from.node,
                            next.node,
                            stuck::WALK_SHUT_MS / 1_000
                        ),
                    );
                }
                // [held link] Steps it gave up at twice, alone: shut to its searches for the match.
                let own = bot.stuck.take_own_failed();
                if !own.is_empty() {
                    bot.note(&mut ctx.notes, time, format!("gave up twice at walk steps {own:?}: shut to its own searches for the match"));
                }
                let hold = ticks(&mut bot.rng, (0.8, 1.3));
                bot.arm_step(keys, hop_turn, hold, start, kind);
                bot.end_play(time, "stuck there again", &mut ctx.notes);
                bot.clocks.pause_until = time + 3_000;
            }
        }
        Some(())
    }
}
