use super::super::tactics::ZoneRule;
use super::super::{Bots, Recovery, Vec3, key, stuck, unstick_step};
use super::{Escape, Ledge, OnRoute, Stop, WorldFix};

impl Bots {
    /// The escape keys: down off a ledge, else the first way with a floor under it and no zone on it ([`ZoneRule`]).
    pub(super) fn fix_escape_way(&mut self, ctx: &mut WorldFix, route: OnRoute, stop: Stop) -> Option<Escape> {
        let WorldFix { place, time, .. } = *ctx;
        let OnRoute { feet, .. } = route;
        let Stop { recovery, .. } = stop;
        let bot = self.bots.get_mut(place)?.as_mut()?;
        let (side, other) = if bot.rng.unit() < 0.5 {
            (key::LEFT, key::RIGHT)
        } else {
            (key::RIGHT, key::LEFT)
        };
        // Each time again at the spot it backs off another way; not
        // into a zone that is on (none of the four: it only jumps).
        let escapes = bot.stuck.escapes(side, other);
        let zones = ZoneRule::stuck_rules(bot.side);
        let yaw = self
            .tracker
            .body(place)
            .and_then(|body| body.estimate())
            .map(|at| at.yaw);
        // Also a floor under the way the keys go for as long as they are held (0.5-1.3 s at a
        // walk, the sidestep's jump: `stuck::ESCAPE_REACH`), not over an edge or into a wall (A271).
        let floor = true;
        // [ledge-drop escape] Given up at a lip (the third stop at the spot, a back-off and a sidestep gone first; [NV1] the hop's
        // step too: the step off a ledge, where the exe shows one, goes before a hop), a way down
        // off the edge within the harmless fall onto ground the routes go on from is tried before the floor-kept ways
        // (`Tactics::drop_free_step`): the step off a human takes. The m6 ledge (48.93, 37.05, 157.10), v65 batt-m6-s5: a
        // body held there 119 s, the floor-kept escapes all west into the wall; the exe's body at those feet stays walking
        // along the route, back or west, and gets off east, down the ledge, on every gait (rig_real_v3, 2026-11-26).
        let dropped = match (self.tactics.as_ref(), yaw) {
            (Some(tactics), Some(yaw))
                if floor
                    && bot.may_leap()
                    && matches!(recovery, Recovery::Hop | Recovery::GiveUp)
                    && tactics.world.grid.locate(feet, 1.0).is_some_and(|node| tactics.world.grid.near_lip(node) || tactics.world.grid.is_lip(node)) =>
            {
                let down = |zone: &ZoneRule| {
                    escapes.into_iter().find_map(|keys| {
                        let way = unstick_step(keys, yaw);
                        let reach = feet + way * stuck::ESCAPE_REACH;
                        if !zone.lets_step(tactics, feet, reach, time) {
                            return None;
                        }
                        // The step's own test looks a metre down; where the body lands is asked apart, but for the old rule.
                        let lands = |fall: f32| match zone {
                            ZoneRule::Free => true,
                            ZoneRule::NoWorse => zone.lets_land(tactics, feet, reach - Vec3::new(0.0, fall, 0.0), time),
                        };
                        tactics.drop_free_step(feet, reach).filter(|&fall| lands(fall)).map(|fall| (keys, fall))
                    })
                };
                zones.iter().find_map(down)
            }
            _ => None,
        };
        if let Some((keys, fall)) = dropped {
            bot.note(&mut ctx.notes, time, format!("unstick: escape keys {keys:#x} down off the ledge, a fall of {fall:.2} m"));
            bench!(stuck::escape_floors::count(3));
        }
        let escape = match (self.tactics.as_ref(), yaw) {
            _ if dropped.is_some() => dropped.map_or(0, |(keys, _)| keys),
            (Some(tactics), Some(yaw)) => {
                let along = |zone: &ZoneRule| {
                    escapes.into_iter().find(|&keys| {
                        let way = unstick_step(keys, yaw);
                        let reach = feet + way * stuck::ESCAPE_REACH;
                        zone.lets_step(tactics, feet, reach, time) && {
                            let floored = !floor || tactics.floor_free_step(feet, reach);
                            #[cfg(test)]
                            if !floored {
                                stuck::escape_floors::count(1);
                            }
                            floored
                        }
                    })
                };
                let found = zones.iter().find_map(along);
                #[cfg(test)]
                if floor && found.is_none() {
                    stuck::escape_floors::count(2);
                }
                found.unwrap_or(0)
            }
            _ => escapes[0],
        };
        #[cfg(test)]
        if floor {
            stuck::escape_floors::count(0);
        }
        Some(Escape { yaw, dropped, escape })
    }

    /// Whether the body may jump, and the ledge ahead a jump gets it up.
    pub(super) fn fix_ledge_way(&mut self, ctx: &mut WorldFix, route: OnRoute, stop: Stop, escape: Escape) -> Option<Ledge> {
        let WorldFix { place, time, keys, .. } = *ctx;
        let OnRoute { feet, .. } = route;
        let Stop { recovery, .. } = stop;
        let Escape { yaw, .. } = escape;
        let bot = self.bots.get_mut(place)?.as_mut()?;
        let zones = ZoneRule::stuck_rules(bot.side);
        // [pockets] No jump the game would refuse (a leg's `leg_damage`), nor one the bots' own policy holds after a hit
        // (`motor::HIT_JUMP_HOLD_MS`): the keys alone.
        // [A390] Nor on a floor a standing capsule does not fit under (`WalkGrid::can_stand` false): the body there is
        // crouched, and `on_ground` 0x7EF90 is false for a crouched capsule, so the game refuses the jump.
        let room = self.tactics.as_ref().is_none_or(|tactics| {
            tactics.world.grid.locate(feet, 1.5).is_none_or(|node| tactics.world.grid.can_stand(node))
        });
        let jump = if bot.may_leap() && bot.hits.hurt.may_jump(time) && room {
            key::JUMP
        } else {
            0
        };
        // [unstick] A body pushing at a ledge it can jump up (more than
        // the client's step, under the standing jump's top) jumps up it
        // forward; the world must show it pushing forward, standing,
        // able to jump, and the step ahead off the zones' floors. Any
        // other stop backs off: a back-diagonal jump goes nowhere useful
        // (`Tactics::ledge_ahead`; the first stop at a spot gets no jump,
        // the second keeps the old one).
        let ledge = match (self.tactics.as_ref(), yaw) {
            (Some(tactics), Some(yaw))
                if matches!(recovery, Recovery::BackOff | Recovery::Sidestep)
                    && keys & key::FORWARD != 0
                    && keys & (key::BACK | key::CROUCH) == 0
                    && jump != 0
                    && zones.iter().any(|zone| zone.lets_step(tactics, feet, feet + unstick_step(key::FORWARD, yaw), time)) =>
            {
                tactics.ledge_ahead(feet, yaw)
            }
            _ => None,
        };
        if let Some(rise) = ledge {
            bot.note(
                &mut ctx.notes,
                time,
                format!("unstick_ledge: forward jump up a ledge of {rise:.2} m"),
            );
            bench!(bot.bench.unstuck(self.sides.of(bot.scope()).crew, time));
        }
        Some(Ledge { jump, ledge })
    }
}
