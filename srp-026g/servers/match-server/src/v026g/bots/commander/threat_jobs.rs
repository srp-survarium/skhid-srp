//! A stage of the commander pass (`commander.rs`): the team's jobs (K2), camper traps and Breaches on its held spots. A side of one has
//! no mate to give a role to.

use super::super::{
    Arc, Bot, Ctx, MatchView, Note, Place, Tactics, Vec3, breach, objective, plays, threat, traps,
};
use super::super::side::Side;
use super::threats::HeldNow;
use super::{CommanderPass, FragCx, assign_breach_throw_first, bot_facts, job_busy};

impl CommanderPass<'_> {
    /// The team's jobs, camper traps and Breaches on its held spots.
    pub(super) fn stage_threat_jobs(&mut self) {
        // The bench's stand-in camper's place (`SRP_BENCH_CAMPER`); none live.
        #[cfg(test)]
        let camper = self.bench_camper.as_ref().map(|c| c.place());
        #[cfg(not(test))]
        let camper = None;
        if let Some(found) = self.held.take() {
            threat_jobs(self, &found, camper);
            self.held = Some(found);
        }
    }
}

/// [A391] A Breach that went: its spot, target position, and its bots.
type BreachGo = (u32, Vec3, [Option<Place>; 3]);

/// [threat.breach] The team's Breaches at its commander tick (`breach.rs`): the due spots (its Flanks' failures) tried, the
/// running ones stepped; a Flank job a Breach takes over ends (`JobEnd::Breached`); with the spot memory on
/// (`threat.concede`), a spot it concedes or a try like the last is refused, and an end is recorded (his death by anyone opens
/// the area, a failure counts); a note per event. `lines`: the holds (the spots a job opens on) and every held line; `in_fight`: its
/// bots in a fight (no crossers). Returns
/// [A391] the Breaches that went this tick (their bots), for the throw first.
#[allow(clippy::too_many_arguments, reason = "`threat_jobs`' own locals, for its one call")]
fn breach_tick(
    tactics: &Tactics,
    threat: &mut threat::TeamThreat,
    side: Side,
    view: &MatchView,
    now: u32,
    rules: &breach::BreachRules,
    lines: (&[threat::HeldLine], &[threat::HeldLine]),
    mates: &[threat::Mate],
    in_fight: &[Place],
    areas: &[Vec3],
    objective: objective::ObjectiveMap,
    map_side: Option<i32>,
    flushed_zones: [(Vec3, u32, u32); 4],
    notes: &mut Vec<Note>,
) -> Vec<BreachGo> {
    let mut went = Vec::new();
    let (holds, held) = lines;
    threat.kills.retain(|k| now.saturating_sub(k.time) <= threat::DEATH_KEPT_MS);
    let may_try = |_: &threat::HeldLine, _: Vec3| Ok(());
    let mut plan = |line: &threat::HeldLine, feet: [Vec3; breach::CROSSERS], allow_own_spawn: bool| {
        #[cfg(test)]
        let started = std::time::Instant::now();
        let mut rng = super::super::rng::Rng::new((u64::from(line.id) << 32) ^ u64::from(now) ^ u64::from(side.byte()));
        let planned = breach::plan(tactics, line, held, feet, map_side, now, rules, allow_own_spawn, &mut rng);
        // [take.clear_first] The planner's runs and time (the bench's CPU line, the Breach tally).
        #[cfg(test)]
        breach::tally::planned(side, started.elapsed());
        planned
    };
    let points = view.standing.points(side).filter(|_| objective.score() == Some(objective::ScoreKind::Items)).map(|p| [p.ours, p.theirs]);
    let breach_team = breach::Team { mates, size: view.team(side).count(), objective_areas: areas, flank_jobs: &threat.jobs, kills: &threat.kills, points, in_fight, flushed_zones };
    let events = breach::tick(&mut threat.breaches, &mut threat.breach_due, holds, held, &breach_team, &may_try, &mut plan, now, rules);
    for event in events {
        #[cfg(test)]
        breach::tally::event(side, &event);
        // [A391] Each Breach's start, gather and go at debug (its note line goes to the log at info as before).
        log::debug!("{side} at {now} ms: Breach {}", event.note());
        match event {
            // [take.clear_first] A battery's line refused: it rests (the caller, which knows the bots free).
            breach::Event::NotOpened { spot, .. } if spot >= threat::BATTERY_LINE_ID => threat.battery_refused_now.push(spot),
            // [A391] The go: its bots, for the throw first.
            breach::Event::Stepped { spot, at, step: breach::Step::Went { .. }, bots, .. } => {
                threat.breach_counts.went += 1;
                went.push((spot, at, bots));
            }
            // A Flank job on its spot ends: the Breach is the try now. [take.clear_first] A Breach on a battery's held line
            // takes over its shooter's Flank job (one job a shooter: the Breach replaces it, its bots its crossers first).
            breach::Event::Opened { spot, .. } => {
                threat.breach_counts.opened += 1;
                if let Some(i) = breach::taken_over(&threat.jobs, spot, &threat.breaches) {
                    if threat.jobs[i].spot != spot {
                        threat.breach_counts.battery_takeovers += 1;
                        log::debug!(
                            "{side} at {now} ms: Breach on battery line {spot} takes over the Flank job on spot {} of player {}",
                            threat.jobs[i].spot,
                            threat.jobs[i].shooter
                        );
                    }
                    let job = threat.jobs.remove(i);
                    // The job's own spot rests (on a takeover, his kill spot, not the battery's line).
                    threat.rested.push((job.spot, now + threat::JOB_REST_MS));
                    let ended =
                        threat::JobEvent::Ended { spot: job.spot, shooter: job.shooter, end: threat::JobEnd::Breached, life_ms: now.saturating_sub(job.since) };
                    threat::job_tally(side, threat::JobTally::EndBreached);
                    threat::job_life(side, now.saturating_sub(job.since));
                    notes.push(Note::decision(usize::MAX, now, format!("{side}: {ended}")));
                }
            }
            breach::Event::Stepped { spot, step: breach::Step::Ended(_), .. } => {
                // Its spot rests as a Flank job's does: no new Flank (so no new Breach) on it for a while.
                threat.rested.push((spot, now + threat::JOB_REST_MS));
            }
            _ => {}
        }
        notes.push(Note::decision(usize::MAX, now, format!("{side}: {}", event.note())));
    }
    went
}

/// The team's jobs on its held spots (K2) at its commander tick, every tick (the bots move), with the camper traps and the Breaches.
fn threat_jobs(pass: &mut CommanderPass<'_>, found: &HeldNow, camper: Option<Place>) {
    let CommanderPass { side, slot, now, view, tactics, tuning, memo, mode, .. } = *pass;
    let objective = mode.objective();
    let (bots, notes) = (&mut *pass.bots, &mut *pass.notes);
    let (state, crew) = pass.sides.parts_mut(slot);
    let weapons = &pass.features.weapons;
    let enemies_dead = state.signals.enemies_dead;
    let threat = &mut state.features.threat;
    let HeldNow { held, battery_lines, .. } = found;
    // [PL3] The team's TDM strike: its members are not free for the jobs and the Breaches.
    let strike = &state.knowledge.orders.tdm_strike;
    let mates: Vec<threat::Mate> = bots
        .iter()
        .flatten()
        .filter(|b| b.side == side)
        .filter_map(|b| {
            // The bench's stand-in camper (`camper`, none live) never
            // steps its plays (it holds its spot): it is given no role,
            // else it holds one until the job ends (336 of team 0's
            // 3,109 roles, 5504b7a4).
            if camper == Some(b.place) {
                return None;
            }
            let p = view.place(b.place).filter(|p| p.alive)?;
            // The job play it runs now, if any.
            let playing = b.playing.assignment.as_ref().and_then(|a| match (a.kind, a.target) {
                (plays::PlayKind::Flank, plays::TargetRef::ThreatSpot(id)) => Some((threat::Role::Flanker, id)),
                (plays::PlayKind::Crossfire, plays::TargetRef::ThreatSpot(id)) => Some((threat::Role::Pinner, id)),
                (plays::PlayKind::Breach, plays::TargetRef::ThreatSpot(id)) => Some((threat::Role::Crosser, id)),
                _ => None,
            });
            // [A391] The last offer of the role it holds (none held: none).
            let offer = threat.jobs.iter().find_map(|j| j.role_of(b.place)).and_then(|role| b.dangers.offers.last(role).map(|offer| (role, offer)));
            let busy = job_busy(b, objective.busy_with_objective(view, p, b.playing.running.as_ref()), p.health, playing.is_some(), strike, now);
            if let Some(why) = busy.filter(|why| !matches!(why, threat::Busy::Carrier | threat::Busy::Dry)) {
                log::trace!("commander: {side} bot {} not free for jobs at {now} ms ({why})", b.place);
            }
            Some(threat::Mate { place: b.place, feet: p.feet, busy, playing, offer })
        })
        .collect();
    let mut holds = match tuning.threat.cue_merge_m {
        Some(m) => threat::holds_merged(held, tuning.threat.job_kills, m),
        None => threat::holds(held, tuning.threat.job_kills),
    };
    // [A342c] A spot cued for the first time: each of the team's bots looks once at its route ahead.
    if tuning.threat.replan_on_cue {
        let new = holds.iter().any(|l| !threat.cued_seen.contains(&l.id));
        threat.cued_seen.retain(|id| held.iter().any(|l| l.id == *id));
        threat.cued_seen.extend(holds.iter().map(|l| l.id).filter(|id| !threat.cued_seen.contains(id)).collect::<Vec<_>>());
        if new {
            for bot in bots.iter_mut().flatten().filter(|b| b.side == side) {
                bot.features.threat.cue_due = true;
            }
        }
    }
    // [take.clear_first] One job a shooter: no Flank opens on a man a Breach on his battery's line works.
    breach::flank_holds(&mut holds, &threat.breaches);
    let areas = objective.home_spots(&tactics.world.map);
    // [threat.breach] The bots in a Breach are not the Flank jobs' to give roles to, and the cap counts them.
    let breach_rules = tuning.threat.breach.map(|b| b.rules());
    let flank_mates: Vec<threat::Mate> = mates.iter().copied().filter(|m| breach::role_in(&threat.breaches, m.place).is_none()).collect();
    let breach_roles = threat.breaches.iter().filter(|b| !b.objective).map(|b| b.places().count()).sum();
    let size = view.team(side).count();
    let job_team = threat::JobTeam {
        mates: &flank_mates,
        size,
        objective_areas: &areas,
        breach_roles,
        flank_from: None,
        role_offer: true,
        strongest_first: true,
        spot: &threat::any_spot,
    };
    let spots = &threat.spots;
    let unheld = |id| spots.unheld_why(id, now);
    let lanes = &holds[..];
    let opening = threat::Opening::Staffed;
    // [fix-team 1] The staffing asks each mate the role play's own spot test, as the play
    // pass after it will (the bot's own `Ctx`), with this tick's held lines in the picture it reads (restored after: the
    // rest of the tick reads the picture as before; the tick's end publishes it).
    let held_now: Vec<threat::HeldLine> = held.iter().chain(battery_lines).cloned().collect();
    let picture_before = (state.knowledge.orders.threat.held != held_now).then(|| {
        let now_picture = threat::Picture { held: held_now, ..(*state.knowledge.orders.threat).clone() };
        std::mem::replace(&mut state.knowledge.orders.threat, Arc::new(now_picture))
    });
    let (knowledge, team_stuck) = (&state.knowledge, &crew.ground.no_ways);
    let (signals, mods) = (&state.signals, &state.mods);
    let bots_now: &[Option<Bot>] = bots;
    let mate_spot = |place: Place, role: threat::Role, line: &threat::HeldLine| -> bool {
        let Some(bot) = bots_now.iter().flatten().find(|b| b.place == place) else {
            return false;
        };
        let Some(me) = view.place(place).filter(|p| p.alive) else {
            return false;
        };
        let no_way = bot.routing.no_ways.no_ways_with_team(team_stuck, now);
        let shut_landings: Vec<super::super::stuck::Shut> = bot.stuck.shut_landings(now).collect();
        let cx = Ctx {
            now,
            view,
            me,
            bot: bot_facts(bot, me, tactics, tuning, weapons, &no_way, &shut_landings),
            memory: &bot.memory,
            team: knowledge,
            sig: signals,
            mods,
            tactics,
            tuning,
            memo,
            lines: Default::default(),
            offers: Default::default(),
        };
        match role {
            threat::Role::Flanker => plays::flank::job_spot(&cx, line),
            threat::Role::Pinner => plays::crossfire::job_spot(&cx, line),
            threat::Role::Crosser => false,
        }
    };
    let job_team = threat::JobTeam {
        spot: &mate_spot,
        ..job_team
    };
    threat::retain_rested(&mut threat.rested, now, enemies_dead);
    let events = threat::jobs_tick(&mut threat.jobs, &mut threat.rested, &holds, lanes, opening, &job_team, &unheld, now);
    if let Some(before) = picture_before {
        state.knowledge.orders.threat = before;
    }
    threat.deaths.retain(|d| now.saturating_sub(d.time) <= threat::DEATH_KEPT_MS);
    for event in events {
        threat::count_job(event);
        let mut text = format!("{side}: {event}");
        match event {
            threat::JobEvent::Ended { end, life_ms, shooter, .. } => {
                threat::job_tally(side, threat::JobTally::of_end(end));
                threat::job_life(side, life_ms);
                // A holder down: whom to (the job outcome, by team).
                if let threat::JobEnd::HolderDown { place, .. } = end {
                    let killer = threat.deaths.iter().rev().find(|d| d.victim == place).and_then(|d| d.killer);
                    let (by, said) = match killer {
                        Some(k) if k == shooter => (threat::JobTally::DownByShooter, "the shooter".to_string()),
                        Some(k) => (threat::JobTally::DownByOther, format!("another enemy ({k})")),
                        None => (threat::JobTally::DownUnknown, "not known".to_string()),
                    };
                    threat::job_tally(side, by);
                    text.push_str(&format!(", killed by {said}"));
                }
            }
            threat::JobEvent::Given { spot, role, place } => {
                threat::offers_reset(place, role);
                if let Some(bot) = bots.iter_mut().flatten().find(|b| b.place == place) {
                    bot.dangers.offers.reset(role);
                }
                // Fairness: a role on a spot whose shooter the team has
                // not sensed for `SEEN_MS`.
                let stale = held
                    .iter()
                    .find(|l| l.id == spot)
                    .is_some_and(|l| l.seen.is_none_or(|t| now.saturating_sub(t) > threat::SEEN_MS));
                if stale {
                    threat::job_tally(side, threat::JobTally::GivenUnsensed);
                }
            }
            threat::JobEvent::Passed { role, place, why: threat::PassedWhy::NoPlay, .. } => {
                // The bench's class of a role let go unplayed: its last offer, and the play its bot runs.
                let running = bots.iter().flatten().find(|b| b.place == place).and_then(|b| b.playing.assignment.as_ref()).map(|a| format!("{:?}", a.kind));
                threat::passed_unplayed(place, role, running.as_deref());
                // [A391] The same class in the live log (decision-neutral).
                if let Some(bot) = bots.iter_mut().flatten().find(|b| b.place == place) {
                    text.push_str(&format!(", class {}", bot.dangers.offers.class(role, running.as_deref())));
                }
            }
            threat::JobEvent::NoSpot { .. } => {
                threat::job_tally(side, threat::JobTally::NoSpot);
            }
            threat::JobEvent::Passed { role, place, .. } => {
                // [A391] Let go for not being free: its last offer goes with it.
                if let Some(bot) = bots.iter_mut().flatten().find(|b| b.place == place) {
                    bot.dangers.offers.reset(role);
                }
                text.push_str(", class not_free");
            }
        }
        // [threat.breach] A Flank that failed (a holder down, its time, nobody to hold it) or whose flanker did not take
        // the play (no flank spot): its spot is due a Breach.
        if breach_rules.is_some() {
            let due = match event {
                threat::JobEvent::Ended { spot, end: threat::JobEnd::HolderDown { .. } | threat::JobEnd::Time | threat::JobEnd::Nobody, .. }
                | threat::JobEvent::Passed { spot, role: threat::Role::Flanker, why: threat::PassedWhy::NoPlay, .. }
                // [fix-team 1] No free mate has a flank spot: the same failure, reported by the staffing.
                | threat::JobEvent::NoSpot { spot, role: threat::Role::Flanker, .. } => Some(spot),
                _ => None,
            };
            if let Some(spot) = due.filter(|spot| !threat.breach_due.iter().any(|d| d.spot == *spot)) {
                threat.breach_due.push(breach::Due::flank(spot, now + breach::DUE_MS));
                bench!(breach::tally::due(side));
            }
        }
        notes.push(Note::decision(usize::MAX, now, text));
    }
    // [traps.camper_job] The camper trap jobs on the held spots its K2 jobs run on and on the men it holds off from at a
    // loose battery (`take.clear_first`).
    if tuning.traps.camper_job.is_some() || !state.knowledge.trapping.camper_traps.is_empty() {
        let sources: Vec<threat::HeldLine> =
            held.iter().filter(|l| threat.jobs.iter().any(|j| j.spot == l.id)).chain(battery_lines).cloned().collect();
        traps::camper_tick(
            bots,
            &mut state.knowledge,
            view,
            tactics,
            &tuning.traps,
            side,
            &sources,
            now,
            tuning.think.commander_ms,
            notes,
        );
    }
    if let Some(rules) = breach_rules {
        let map_side = bots.iter().flatten().find(|b| b.side == side).and_then(|b| b.map_side);
        // Its bots in a fight: a reflex target, or a bullet hit lately.
        let in_fight: Vec<Place> = bots
            .iter()
            .flatten()
            .filter(|b| b.side == side)
            .filter(|b| b.reflex.target().is_some() || b.hits.fight_hit_ms.is_some_and(|at| now < at.saturating_add(breach::IN_FIGHT_MS)))
            .map(|b| b.place)
            .collect();
        // [A391] A held spot of `job_kills` kills or more (a hold, PROVEN: `an-anticamper.md` §8.4)
        // whose lanes cover one of the team's own spawn points (the way out of its spawn) is due a Breach at once.
        {
            let own: Vec<Vec3> = tactics.spawns.of_side(map_side).map(|s| s.position).collect();
            for line in held.iter().filter(|l| l.kills >= tuning.threat.job_kills as usize) {
                let fresh = !threat.breach_due.iter().any(|d| d.spot == line.id)
                    && !threat.breaches.iter().any(|b| b.spot == line.id)
                    && !threat.rested.iter().any(|&(id, _)| id == line.id);
                if fresh && own.iter().any(|&spawn| line.covers(spawn)) {
                    threat.breach_due.push(breach::Due::spawn_exit(line.id, now + breach::DUE_MS));
                    threat.breach_counts.spawn_exit_due += 1;
                    log::debug!(
                        "{side} at {now} ms: held spot {} ({} kills) covers the team's spawn exit: due a Breach",
                        line.id,
                        line.kills
                    );
                }
            }
        }
        // [take.clear_first] A man held off from at a loose battery is due a Breach at once (no Flank first: no lanes to
        // flank), his line among the holds and the held lines its job reads; a line refused lately is not made due
        // again until what it was refused for changes (more bots free, his spot moved) or DUE_MS passes.
        let free = mates.iter().filter(|m| m.free() && !in_fight.contains(&m.place)).count();
        // The held spots' own "on the spot" (`rules` here is the Breach's).
        let on_m = threat::SpotRules::of(&tuning.threat).on_m();
        threat.battery_refused.retain(|r| now < threat::wipe_effective_until(r.until, breach::DUE_MS, enemies_dead));
        for line in battery_lines {
            let fresh = !threat.breach_due.iter().any(|d| d.spot == line.id)
                && !threat.breaches.iter().any(|b| b.spot == line.id)
                && !threat.rested.iter().any(|&(id, _)| id == line.id)
                && !threat.battery_refused.iter().any(|r| r.spot == line.id && r.stands(line.at, free, now, on_m));
            if fresh {
                threat.breach_due.push(breach::Due::battery(line.id, now + breach::DUE_MS));
                threat.breach_counts.battery_due += 1;
                log::debug!(
                    "{side} at {now} ms: player {} holds battery {:?} at {:?}: due a Breach",
                    line.shooter,
                    line.battery,
                    line.at
                );
            }
        }
        let holds_b: Vec<threat::HeldLine> = holds.iter().chain(battery_lines).cloned().collect();
        let held_b: Vec<threat::HeldLine> = held.iter().chain(battery_lines).cloned().collect();
        let flushed_zones = state.knowledge.combat.flushed_zones;
        let went =
            breach_tick(tactics, threat, side, view, now, &rules, (&holds_b, &held_b), &mates, &in_fight, &areas, objective, map_side, flushed_zones, notes);
        // [take.clear_first] The battery lines refused this tick rest until what they were refused for changes.
        for spot in std::mem::take(&mut threat.battery_refused_now) {
            if let Some(line) = battery_lines.iter().find(|l| l.id == spot) {
                threat.battery_refused.retain(|r| r.spot != spot);
                threat.battery_refused.push(threat::BatteryRefused { spot, at: line.at, free, until: now + breach::DUE_MS });
                threat.breach_counts.battery_refused += 1;
            }
        }
        // [A391] At ANY Breach Gather -> Go transition, the first alive non-carrying crosser
        // with a frag (preferring confirmed kit frags > 0, else kit unread) throws first.
        for (spot, spot_at, holders) in went {
            let target_at = holds_b.iter().find(|l| l.id == spot).map_or(spot_at, |l| l.at);
            if let Some(place) = assign_breach_throw_first(
                bots,
                FragCx { view, knowledge: &state.knowledge, combat: &tuning.aim.combat, now },
                holders,
                target_at,
                now.saturating_add(rules.go_ms),
            ) {
                threat.breach_counts.throws_asked += 1;
                log::debug!("{side} at {now} ms: Breach on spot {spot} went: player {place} throws first");
            }
        }
        // [measure] The frags the Breaches' bots let go at the held spot while in a job.
        #[cfg(test)]
        {
            let readings: Vec<(Place, u32)> = threat
                .breaches
                .iter()
                .flat_map(|b| b.places().collect::<Vec<_>>())
                .filter_map(|p| bots.iter().flatten().find(|b| b.place == p).map(|b| (p, b.reflex.grenade_stats().thrown_at_spots())))
                .collect();
            breach::tally::frags(side, &readings);
        }
    }
}
