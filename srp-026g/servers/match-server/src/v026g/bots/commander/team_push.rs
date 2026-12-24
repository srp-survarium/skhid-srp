//! A stage of the commander pass (`commander.rs`): the team's push (`mods.push`): its picture and its one transition.

use super::super::{Ctx, Note, Vec3, breach, plays};
use super::{
    PUSH_FRAG_TARGET_M, CommanderPass, FragCx, bot_archetype, bot_facts, push_escape, target_flushed_for,
    trigger_push_commit_frag,
};

impl CommanderPass<'_> {
    /// The team's push (`mods.push`): its picture and its one transition.
    pub(super) fn stage_team_push(&mut self) {
        let Self { side, slot, now, view, tactics, tuning, .. } = *self;
        // [fix-team push `mods.push`] The team's push: its picture this tick and its one transition (`push::Push::next`).
        if let Some(rule) = tuning.mods.push {
            let (team_state, crew) = (self.sides.side(slot), self.sides.crew_of(slot));
            let bots: Vec<super::super::push::Member> = self
                .bots
                .iter()
                .flatten()
                .filter(|b| b.side == side && b.life.entered.is_some())
                .filter_map(|b| {
                    let p = view.place(b.place).filter(|p| p.alive)?;
                    let in_fight = b.reflex.target().is_some()
                        || b.hits.fight_hit_ms.is_some_and(|at| now < at.saturating_add(breach::IN_FIGHT_MS));
                    let zone_walk = b.routing.zone_walk.is_some()
                        || b.playing.running.as_ref().is_some_and(plays::Running::in_zone_take);
                    let in_breach = b.playing.assignment.as_ref().is_some_and(|a| a.kind == plays::PlayKind::Breach)
                        || breach::role_in(&team_state.knowledge.orders.breaches, b.place).is_some();
                    let finishing = b.playing.assignment.as_ref().is_some_and(|a| {
                            a.kind == plays::PlayKind::Collect
                                && b.playing.running.as_ref().is_some_and(|r| {
                                    let no_way = b.routing.no_ways.no_ways_with_team(&crew.ground.no_ways, now);
                                    let shut_landings: Vec<super::super::stuck::Shut> = b.stuck.shut_landings(now).collect();
                                    let cx = Ctx {
                                        now,
                                        view,
                                        me: p,
                                        bot: bot_facts(b, p, tactics, tuning, &self.features.weapons, &no_way, &shut_landings),
                                        memory: &b.memory,
                                        team: &team_state.knowledge,
                                        sig: &team_state.signals,
                                        mods: &team_state.mods,
                                        tactics,
                                        tuning,
                                        memo: self.memo,
                                        lines: Default::default(),
                                        offers: Default::default(),
                                        grab: Default::default(),
                                    };
                                    r.finishing_take(a.target, a.slot, &cx)
                                })
                        });
                    let free = !in_fight && !zone_walk && !in_breach && !finishing;
                    if !free && !view.objective().carries(p) {
                        log::trace!(
                            "commander: {side} bot {} excluded from push recruitment at {now} ms (in_fight={in_fight} zone_walk={zone_walk} breach={in_breach} finish={finishing})",
                            b.place
                        );
                    }
                    Some(super::super::push::Member {
                        place: p.place,
                        at: p.feet,
                        health: p.health,
                        carrying: view.objective().carries(p),
                        free,
                        role: bot_archetype(b, tuning),
                        has_frag: b.reflex.frags_left().is_some_and(|n| n > 0),
                    })
                })
                .collect();
            let known = self.known_enemies_by(side);
            let enemies: Vec<Vec3> = known.iter().map(|&(_, at)| at).collect();
            let targets: Vec<(super::super::push::Target, usize)> = view
                .containers
                .iter()
                .filter(|c| !c.is_of(side) && c.batteries > 0)
                .map(|c| {
                    let near = enemies.iter().filter(|e| e.distance_xz(c.at) < plays::ENEMIES_NEAR_M).count();
                    (super::super::push::Target::Container { id: c.id, at: c.at, batteries: c.batteries }, near)
                })
                .collect();
            // [fix-team push (b)] The lying batteries as the team knows them (`Ctx::battery_lying`'s rule), each with its known
            // defenders: a contested one may be the push's target.
            let lying = |i: usize| -> Option<Vec3> {
                if tuning.cheats.batteries {
                    match view.batteries.get(i)? {
                        super::super::view::BatteryState::Free(at) => Some(*at),
                        _ => None,
                    }
                } else {
                    self.sides.side(slot).knowledge.battery(i).map(|known| known.at)
                }
            };
            let mut targets = targets;
            targets.extend((0..view.batteries.len()).filter_map(|i| {
                let at = lying(i)?;
                let near = enemies.iter().filter(|e| e.distance_xz(at) < plays::ENEMIES_NEAR_M).count();
                Some((super::super::push::Target::Battery { index: i, at }, near))
            }));
            let target_weak_sides: Vec<f32> = targets
                .iter()
                .map(|(t, _)| self.sides.side(slot).knowledge.weak_side_at(tactics, t.at()))
                .collect();
            let enemy_carrier = self.sides.side(slot)
                .knowledge
                .has_stolen_carrier(view, side);
            let home = side.team().and_then(|team| view.container_of(team)).map(|c| c.at);
            // [fix-team push, second taker] The escape from the target, only on a tick that may pick a second taker.
            let wanted = self.sides.side(slot).knowledge.orders.push.second_wanted(&targets, &rule);
            let escape = wanted.zip(home).map(|(target, home)| {
                let map_side = self.bots.iter().flatten().find(|b| b.side == side).and_then(|b| b.map_side);
                let held = &self.sides.side(slot).knowledge.orders.threat.held;
                push_escape(tactics, self.memo, tuning, now, map_side, target.at(), home, &known, held)
            });
            let state = self.sides.side_mut(slot);
            // [fix-team logging] The enemies alive where the worlds put them: the push lines count them by the target.
            let alive_enemies: Vec<Vec3> = view.enemies_of(side).map(|p| p.feet).collect();
            let team_bots = self
                .bots
                .iter()
                .flatten()
                .filter(|b| b.side == side && b.life.entered.is_some())
                .count();
            let target_flushed = state
                .knowledge
                .orders.push
                .target()
                .is_some_and(|t| target_flushed_for(&state.knowledge, t.at(), PUSH_FRAG_TARGET_M, now));
            // [OB3] Why the team may open a push: behind, or level with every battery stored and none to come.
            let opening = (view.objective().has_items() && home.is_some())
                .then(|| state.signals.score_gap.and_then(|gap| super::super::push::opening(&rule, gap, super::super::push::Stock::of(view))))
                .flatten();
            let behind = opening == Some(super::super::push::Opening::Behind);
            let picture = super::super::push::Picture {
                now,
                opening,
                behind_share: if behind { state.signals.behind() } else { 0.0 },
                time_left_s: state.signals.time_left_s,
                enemies_dead_share: state.signals.enemies_dead,
                enemy_carrier,
                team_bots,
                bots: &bots,
                home: home.unwrap_or(Vec3::new(0.0, 0.0, 0.0)),
                targets: &targets,
                target_weakness: &target_weak_sides,
                target_flushed,
                escape,
                enemies: &alive_enemies,
            };
            let before = std::mem::take(&mut state.knowledge.orders.push);
            let (next, events) = before.clone().next(&picture, &rule);
            // [fix-team push, item 3] One line a push event: target, group, defenders known, net count, outcome; a second
            // taker's pick, with its net count, its escape and why.
            for event in events {
                self.notes.push(Note::decision(usize::MAX, now, format!("{side}: {}", event.line(&before, &next, &picture))));
            }
            let committed_now = match (&before, &next) {
                (super::super::push::Push::Gather { .. }, super::super::push::Push::Commit { taker, target, escorts, .. }) => {
                    Some((*taker, *target, escorts.clone()))
                }
                _ => None,
            };
            state.knowledge.orders.push = next;
            if let Some((taker, target, escorts)) = committed_now {
                let cx = FragCx { view, knowledge: &state.knowledge, combat: &tuning.aim.combat, now };
                trigger_push_commit_frag(self.bots, cx, side, target, &escorts, Some(taker));
            }
        }
    }
}
