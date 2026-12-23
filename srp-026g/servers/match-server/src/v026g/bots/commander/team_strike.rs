//! A stage of the commander pass (`commander.rs`): the team's coordinated strike in Team Deathmatch (`tdm.strike`): its picture and its one transition.

use super::super::{Place, Vec3, objective, threat};
use super::{
    PUSH_FRAG_TARGET_M, CommanderPass, FragCx, bot_archetype, collect_idle_strike_targets, strike_free, strike_gather_spot,
    target_flushed_for, trigger_strike_commit_frag,
};

impl CommanderPass<'_> {
    /// The team's coordinated strike in Team Deathmatch (`tdm.strike`): its picture and its one transition.
    pub(super) fn stage_team_strike(&mut self) {
        let Self { side, slot, now, view, tactics, tuning, .. } = *self;
        // Coordinated TDM strike (`tdm.strike`): breaks passive TDM holds when trailing with respawns left. A lone side has no
        // tickets against one enemy, and no strike.
        if let Some(rule) = tuning.tdm.strike
            && let Some(points) = view.standing.points(side)
        {
            let tdm_can_respawn =
                view.objective().score() == Some(objective::ScoreKind::Tickets) && view.objective().may_respawn(view, side);
            let ticket_gap = points.gap();
            let time_left_s = self.sides.side(slot).signals.time_left_s;
            let is_idle = self.sides.side(slot).knowledge.orders.tdm_strike == super::super::tdm_strike::TdmStrike::Idle;
            if !is_idle || (tdm_can_respawn && super::super::tdm_strike::trailing_for_strike(ticket_gap, time_left_s, &rule)) {
                let team_state = self.sides.side(slot);
                let strike_bots: Vec<super::super::tdm_strike::Member> = self
                    .bots
                    .iter()
                    .flatten()
                    .filter(|b| b.side == side && b.life.entered.is_some())
                    .filter_map(|b| {
                        let p = view.place(b.place).filter(|p| p.alive)?;
                        let in_enemy_sight = b.reflex.target().is_some()
                            || !b.memory.all_seen(now, view.clock).is_empty();
                        Some(super::super::tdm_strike::Member {
                            place: p.place,
                            at: p.feet,
                            health: p.health,
                            free: strike_free(b, &team_state.knowledge.orders.breaches, &team_state.features.threat.jobs, now),
                            in_enemy_sight,
                            role: bot_archetype(b, tuning),
                            has_frag: b.reflex.frags_left().is_some_and(|n| n > 0),
                        })
                    })
                    .collect();
                let sensed_ms = (rule.sensed_s.max(0.0) * 1000.0) as u32;
                let mut fresh_enemies: Vec<(Place, Vec3, u32)> = Vec::new();
                for bot in self.bots.iter().flatten().filter(|b| b.side == side) {
                    for t in bot.memory.tracks() {
                        if let Some((at, time)) = t.own
                            && now.saturating_sub(time) <= sensed_ms
                            && view.place(t.who).is_some_and(|p| p.alive && p.side != side)
                        {
                            match fresh_enemies.iter_mut().find(|k| k.0 == t.who) {
                                Some(k) if k.2 < time => *k = (t.who, at, time),
                                Some(_) => {}
                                None => fresh_enemies.push((t.who, at, time)),
                            }
                        }
                    }
                }
                fresh_enemies.sort_by_key(|a| std::cmp::Reverse(a.2));
                let known_enemies: Vec<(Place, Vec3)> = fresh_enemies.iter().map(|&(p, at, _)| (p, at)).collect();
                let map_side = self.bots.iter().flatten().find(|b| b.side == side).and_then(|b| b.map_side);
                let enemy_side = map_side.and_then(|side| tactics.spawns.other_side(side));
                // Priority 1: active enemy HeldLine (kills >= 1) not currently in a Breach.
                let mut raw_targets: Vec<super::super::tdm_strike::StrikeTarget> = {
                    let mut lines: Vec<&threat::HeldLine> = team_state
                        .knowledge
                        .orders.threat
                        .held
                        .iter()
                        .filter(|l| {
                            l.kills >= 1
                                && l.battery.is_none()
                                && !team_state.knowledge.orders.breaches.iter().any(|b| b.spot == l.id)
                                && view.place(l.shooter).is_some_and(|p| p.alive)
                        })
                        .collect();
                    lines.sort_by(|a, b| b.kills.cmp(&a.kills).then(b.seen.cmp(&a.seen)));
                    lines
                        .into_iter()
                        .map(|l| super::super::tdm_strike::StrikeTarget::HeldLine { id: l.id, shooter: l.shooter, at: l.at })
                        .collect()
                };
                // Priority 2: most recently sensed enemy cluster (`Track::own` within `sensed_s`, outside enemy spawn).
                for &(enemy, at, _) in &fresh_enemies {
                    if !tactics.in_spawn_area(at, enemy_side)
                        && !raw_targets.iter().any(|t| t.enemy() == enemy)
                    {
                        raw_targets.push(super::super::tdm_strike::StrikeTarget::Cluster { enemy, at });
                    }
                }
                let centroid = {
                    let eligible: Vec<Vec3> = strike_bots
                        .iter()
                        .filter(|b| b.free && b.health >= rule.min_health)
                        .map(|b| b.at)
                        .collect();
                    if eligible.is_empty() {
                        None
                    } else {
                        let sum = eligible.iter().copied().fold(Vec3::ZERO, |acc, v| acc + v);
                        Some(sum * (1.0 / eligible.len() as f32))
                    }
                };
                let existing_gather = match &team_state.knowledge.orders.tdm_strike {
                    super::super::tdm_strike::TdmStrike::Gather { gather_at, .. } => Some(*gather_at),
                    super::super::tdm_strike::TdmStrike::Commit { anchor, .. } => Some(*anchor),
                    super::super::tdm_strike::TdmStrike::Idle | super::super::tdm_strike::TdmStrike::Resting { .. } => None,
                };
                let targets: Vec<(super::super::tdm_strike::StrikeTarget, Vec3)> = if is_idle {
                    let mut rng = super::super::rng::Rng::new((u64::from(now) << 8) ^ u64::from(side.byte()) ^ 0x57A1);
                    collect_idle_strike_targets(raw_targets, |target| {
                        strike_gather_spot(tactics, target.at(), centroid, map_side, now, &mut rng)
                    })
                } else if let Some(gather_at) = existing_gather {
                    raw_targets.into_iter().map(|target| (target, gather_at)).collect()
                } else {
                    Vec::new()
                };
                let (mut kills, mut losses) = (Vec::new(), Vec::new());
                for d in &view.deaths {
                    match view.place(d.place).map(|p| p.side == side) {
                        Some(true) => losses.push((d.at, d.time)),
                        Some(false) => kills.push((d.at, d.time)),
                        None => {}
                    }
                }
                let target_flushed = team_state
                    .knowledge
                    .orders.tdm_strike
                    .target()
                    .is_some_and(|t| target_flushed_for(&team_state.knowledge, t.at(), PUSH_FRAG_TARGET_M, now));
                let picture = super::super::tdm_strike::Picture {
                    now,
                    tdm_can_respawn,
                    ticket_gap,
                    time_left_s,
                    bots: &strike_bots,
                    targets: &targets,
                    target_flushed,
                    known_enemies: &known_enemies,
                    kills: &kills,
                    losses: &losses,
                    enemies_dead_share: team_state.signals.enemies_dead,
                };
                let state = self.sides.side_mut(slot);
                let before = std::mem::take(&mut state.knowledge.orders.tdm_strike);
                let (next, event) = before.clone().next(&picture, &rule);
                if let Some(ev) = event {
                    log::debug!("commander: {side} tdm_strike at {now} ms: {ev:?} (gap={ticket_gap:.1}, left={time_left_s:.0}s)");
                }
                let committed_now = match (&before, &next) {
                    (
                        super::super::tdm_strike::TdmStrike::Gather { .. },
                        super::super::tdm_strike::TdmStrike::Commit { target, members, .. },
                    ) => Some((*target, members.clone())),
                    _ => None,
                };
                state.knowledge.orders.tdm_strike = next;
                if let Some((target, members)) = committed_now {
                    let cx = FragCx { view, knowledge: &state.knowledge, combat: &tuning.aim.combat, now };
                    trigger_strike_commit_frag(self.bots, cx, side, target, &members);
                }
            }
        }
    }
}
