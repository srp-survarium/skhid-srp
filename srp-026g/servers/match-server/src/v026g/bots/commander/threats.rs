//! A stage of the commander pass (`commander.rs`): the threat spots with the jobs and Breaches on them, and the suspended plays whose bot died.

use super::super::{
    Arc, Bot, Ctx, MatchView, Note, Place, Tactics, Vec3, breach, know, objective, plays, reflex, threat,
    traps, tuning, view,
};
#[cfg(test)]
use super::super::Tuning;
use super::{CommanderPass, FragCx, assign_breach_throw_first, bot_facts, job_busy};

impl CommanderPass<'_> {
    /// The threat spots with the jobs and Breaches on them, and the suspended plays whose bot died.
    pub(super) fn stage_threats(&mut self) {
        let Self { team, view, .. } = *self;
        // Where a shooter kills from, and the regions his line covers (K1).
        {
            // The bench's stand-in camper's place (`SRP_BENCH_CAMPER`); none live.
            #[cfg(test)]
            let camper = self.bench_camper.as_ref().map(|c| c.place());
            #[cfg(not(test))]
            let camper = None;
            threat_tick(self, camper);
        }
        // [fix-team 2] A suspended play goes with its bot's life.
        self.teams[usize::from(team)].suspended.retain(|s| view.place(s.place).is_some_and(|p| p.alive && p.spawned <= s.at));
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
#[allow(clippy::too_many_arguments, reason = "`threat_tick`'s own locals, for its one call")]
fn breach_tick(
    tactics: &Tactics,
    threat: &mut threat::TeamThreat,
    team: u8,
    view: &MatchView,
    now: u32,
    rules: &breach::BreachRules,
    lines: (&[threat::HeldLine], &[threat::HeldLine]),
    mates: &[threat::Mate],
    in_fight: &[Place],
    areas: &[Vec3],
    objective: objective::ObjectiveMap,
    side: Option<i32>,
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
        let mut rng = super::super::rng::Rng::new((u64::from(line.id) << 32) ^ u64::from(now) ^ u64::from(team));
        let planned = breach::plan(tactics, line, held, feet, side, now, rules, allow_own_spawn, &mut rng);
        // [take.clear_first] The planner's runs and time (the bench's CPU line, the Breach tally).
        #[cfg(test)]
        breach::tally::planned(team, started.elapsed());
        planned
    };
    let points = (objective.score() == objective::ScoreKind::Items).then(|| [view.points[usize::from(team & 1)], view.points[usize::from(1 - (team & 1))]]);
    let breach_team = breach::Team { mates, size: view.team(team).count(), objective_areas: areas, flank_jobs: &threat.jobs, kills: &threat.kills, points, in_fight, flushed_zones };
    let events = breach::tick(&mut threat.breaches, &mut threat.breach_due, holds, held, &breach_team, &may_try, &mut plan, now, rules);
    for event in events {
        #[cfg(test)]
        breach::tally::event(team, &event);
        // [A391] Each Breach's start, gather and go at debug (its note line goes to the log at info as before).
        log::debug!("team {team} at {now} ms: Breach {}", event.note());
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
                            "team {team} at {now} ms: Breach on battery line {spot} takes over the Flank job on spot {} of player {}",
                            threat.jobs[i].spot,
                            threat.jobs[i].shooter
                        );
                    }
                    let job = threat.jobs.remove(i);
                    // The job's own spot rests (on a takeover, his kill spot, not the battery's line).
                    threat.rested.push((job.spot, now + threat::JOB_REST_MS));
                    let ended =
                        threat::JobEvent::Ended { spot: job.spot, shooter: job.shooter, end: threat::JobEnd::Breached, life_ms: now.saturating_sub(job.since) };
                    threat::job_tally(team, threat::JobTally::EndBreached);
                    threat::job_life(team, now.saturating_sub(job.since));
                    notes.push(Note::decision(usize::MAX, now, format!("team {team}: {ended}")));
                }
            }
            breach::Event::Stepped { spot, step: breach::Step::Ended(_), .. } => {
                // Its spot rests as a Flank job's does: no new Flank (so no new Breach) on it for a while.
                threat.rested.push((spot, now + threat::JOB_REST_MS));
            }
            _ => {}
        }
        notes.push(Note::decision(usize::MAX, now, format!("team {team}: {}", event.note())));
    }
    went
}

/// A team's threat spots at its commander tick ([`threat`]): the
/// shooters its bots sense now, spots cleared where a bot sees them
/// empty, a held spot cast at, the regions his line covers told to the
/// team's bots when they changed, a note per spot event (F4), and the
/// team's jobs on held spots (K2) with what the plays read of them.
fn threat_tick(pass: &mut CommanderPass<'_>, camper: Option<Place>) {
    let CommanderPass { team, now, view, tactics, tuning, memo, mode, .. } = *pass;
    let objective = mode.objective();
    let (bots, notes) = (&mut *pass.bots, &mut *pass.notes);
    let state = &mut pass.teams[usize::from(team)];
    let weapons = &pass.features.weapons;
    let rules = threat::SpotRules::of(&tuning.threat);
    let kept = Kept::of(&tuning.threat);
    let enemies_dead = state.signals.enemies_dead;
    let threat = &mut state.features.threat;
    // [smoke: shot through] The enemies who kill through the team's smoke: no lane of theirs is one for a smoke, and a cloud
    // opens none of their lanes to the routes (below). Read before any early return, so a mark ends on time.
    let sees_through = threat.sees_through(now, tuning.threat.through_smoke);
    if state.knowledge.orders.sees_through_smoke != sees_through {
        for who in sees_through.iter().filter(|who| !state.knowledge.orders.sees_through_smoke.contains(who)) {
            notes.push(Note::decision(
                usize::MAX,
                now,
                format!("team {team}: player {who} kills through smoke: no smoke against him, no way under a cloud in his lanes"),
            ));
        }
        state.knowledge.orders.sees_through_smoke = sees_through.clone();
    }
    // A sensed sniper is a spot (#25b's area memory).
    let sniper_spots = tuning.threat.sniper_memory.is_some();
    if !sniper_spots
        && threat.spots.is_empty()
        && threat.covered.is_none()
        && threat.jobs.is_empty()
        && threat.breaches.is_empty()
        && state.knowledge.taking.battery_holds.is_empty()
    {
        if !state.knowledge.orders.threat.held.is_empty() || !state.knowledge.orders.threat.jobs.is_empty() {
            state.knowledge.orders.threat = Arc::default();
        }
        if !state.knowledge.orders.breaches.is_empty() {
            state.knowledge.orders.breaches = Arc::default();
        }
        return;
    }
    let eye = Vec3::new(0.0, view::eye_height(false, 0.0, 0.0), 0.0);
    // Who may see a spot empty: each teammate's eye and his view cone.
    let watchers: Vec<threat::Watcher> = view
        .team(team)
        .map(|p| threat::Watcher {
            eye: p.feet + eye,
            view: threat::View::Facing { yaw: p.yaw, view_deg: tuning.sense.view_deg },
        })
        .collect();
    // [threat.concede.keep_after_death] A shooter sensed back in an area whose tries his death kept takes them up.
    let keep = tuning.threat.concede.map(|c| c.rules()).filter(|r| r.keep_ms.is_some());
    let mut enemies = Vec::new();
    for bot in bots.iter().flatten().filter(|b| b.team == team) {
        for track in bot.memory.tracks() {
            if let Some((at, time)) = track.own
                && now.saturating_sub(time) <= threat::NOW_MS
            {
                enemies.push(at);
                threat.spots.shooter_sensed(track.who, at, time, rules);
                if let Some(keep) = &keep {
                    super::super::concede::shooter_sensed(threat, team, track.who, at, now, keep);
                }
                // [#1861] The kind the team knows of him (a sight, a heard shot).
                let kind = state.knowledge.enemies.weapons.kind(track.who);
                if sniper_spots && kind.is_none() && weapons.get(track.who).copied().flatten() == Some(reflex::WeaponKind::Sniper) {
                    log::debug!("team {team}: player {} sensed, his weapon (a sniper's) not known to the team: no sniper spot", track.who);
                }
                if sniper_spots && kind == Some(reflex::WeaponKind::Sniper) {
                    let combat = &tuning.aim.combat;
                    let reach = combat.band(reflex::WeaponKind::Sniper).1 + combat.band_slack_m;
                    // How: the track's source when its last report is the own sense (else a cheat's or the HUD's came
                    // since, and the spot keeps how it knew him).
                    let how = (track.time == time).then(|| threat::Sense::of(track.source)).flatten();
                    threat.spots.sniper_sensed(track.who, at, time, how, reach, now, rules);
                }
            }
        }
    }
    // The lanes cast by the team's bullets (#705's cover rule).
    let eyes = threat::FireEyes { tactics, cover: Some(tuning.cover.rule()) };
    threat.spots.tick(now, &watchers, &enemies, &eyes, rules);
    // [take.clear_first] The men held off from at a loose battery (`know::keep_hold`): kept while each track lives, moved to a
    // newer sensing by the battery, dropped when he is dead or sensed elsewhere, cleared when the team sees his spot empty for
    // `CLEAR_MS` (the held spots' rule); each one not cleared a held line of no lanes for a Breach.
    if !state.knowledge.taking.battery_holds.is_empty() {
        let exposed_m = tuning.number(plays::collect::n::EXPOSED_M);
        let newest = |who: Place| {
            bots.iter()
                .flatten()
                .filter(|b| b.team == team)
                .flat_map(|b| b.memory.tracks().iter().filter(move |t| t.who == who).filter_map(|t| t.own))
                .max_by_key(|&(_, time)| time)
        };
        let on_m = rules.on_m();
        let mut cleared = 0;
        state.knowledge.taking.battery_holds.retain_mut(|h| {
            let alive = view.place(h.who).is_some_and(|p| p.alive && p.present);
            let empty = threat::seen_empty_now(h.at, on_m, &watchers, &enemies, tactics);
            let was = h.look;
            let keep = know::keep_hold(h, alive, newest(h.who), empty, now, tuning.sense.drop_ms, exposed_m);
            if h.look == know::HoldLook::Cleared && was != know::HoldLook::Cleared {
                cleared += 1;
                log::debug!("team {team} at {now} ms: player {}'s spot {:?} by battery {} seen empty: cleared", h.who, h.at, h.battery);
            }
            keep
        });
        threat.breach_counts.battery_cleared += cleared;
    }
    let battery_lines: Vec<threat::HeldLine> = state
        .knowledge
        .taking.battery_holds
        .iter()
        .filter(|h| h.look != know::HoldLook::Cleared)
        .map(threat::HeldLine::at_battery)
        .collect();
    // [smoke] The held lanes, for a smoke across one.
    let lanes: Arc<[threat::HeldLane]> =
        threat.spots.lanes_kept(now, kept.smoke).into_iter().filter(|l| !sees_through.contains(&l.shooter)).collect::<Vec<_>>().into();
    for bot in bots.iter_mut().flatten().filter(|b| b.team == team) {
        bot.dangers.lanes = lanes.clone();
    }
    for event in threat.spots.take_events() {
        notes.push(Note::decision(usize::MAX, event.time, format!("team {team}: {event}")));
    }
    // The jobs (K2) and the picture the plays read, every tick (the bots
    // move).
    let held = threat.spots.held_lines(now, rules);
    // [threat.concede] The held lines whose shooter's area the team conceded or tried (design-p1c §3), by id, sorted; and
    // the memory's areas left open long enough forgotten.
    let concede = match tuning.threat.concede {
        Some(_) => {
            threat.spot_memory.forget_old(now);
            let memory = &threat.spot_memory;
            let mut offers = super::super::concede::Offers::default();
            for line in &held {
                match memory.area_at(line.at).map(|area| memory.offers(area, now)) {
                    Some(super::super::concede::Offer::None) => offers.conceded.push(line.id),
                    Some(super::super::concede::Offer::NotLike(last)) => offers.tried.push((line.id, last)),
                    Some(super::super::concede::Offer::Any) | None => {}
                }
            }
            offers.conceded.sort_unstable();
            offers.tried.sort_unstable_by_key(|&(id, _)| id);
            offers
        }
        None => super::super::concede::Offers::default(),
    };
    {
        // [PL3] The team's TDM strike: its members are not free for the jobs and the Breaches.
        let strike = &state.knowledge.orders.tdm_strike;
        let mates: Vec<threat::Mate> = bots
            .iter()
            .flatten()
            .filter(|b| b.team == team)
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
                let busy = job_busy(b, objective.busy_with_objective(p, b.playing.running.as_ref()), p.health, playing.is_some(), strike, now);
                if let Some(why) = busy.filter(|why| !matches!(why, threat::Busy::Carrier | threat::Busy::Dry)) {
                    log::trace!("commander: team {team} bot {} not free for jobs at {now} ms ({why})", b.place);
                }
                Some(threat::Mate { place: b.place, feet: p.feet, busy, playing, offer })
            })
            .collect();
        let mut holds = match tuning.threat.cue_merge_m {
            Some(m) => threat::holds_merged(&held, tuning.threat.job_kills, m),
            None => threat::holds(&held, tuning.threat.job_kills),
        };
        // [A342c] A spot cued for the first time: each of the team's bots looks once at its route ahead.
        if tuning.threat.replan_on_cue {
            let new = holds.iter().any(|l| !threat.cued_seen.contains(&l.id));
            threat.cued_seen.retain(|id| held.iter().any(|l| l.id == *id));
            threat.cued_seen.extend(holds.iter().map(|l| l.id).filter(|id| !threat.cued_seen.contains(id)).collect::<Vec<_>>());
            if new {
                for bot in bots.iter_mut().flatten().filter(|b| b.team == team) {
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
        let size = view.team(team).count();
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
        let held_now: Vec<threat::HeldLine> = held.iter().chain(&battery_lines).cloned().collect();
        let picture_before = (state.knowledge.orders.threat.held != held_now).then(|| {
            let now_picture = threat::Picture { held: held_now, ..(*state.knowledge.orders.threat).clone() };
            std::mem::replace(&mut state.knowledge.orders.threat, Arc::new(now_picture))
        });
        let (knowledge, team_stuck) = (&state.knowledge, &state.features.stuck.no_ways);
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
            let mut text = format!("team {team}: {event}");
            match event {
                threat::JobEvent::Ended { end, life_ms, shooter, .. } => {
                    threat::job_tally(team, threat::JobTally::of_end(end));
                    threat::job_life(team, life_ms);
                    // A holder down: whom to (the job outcome, by team).
                    if let threat::JobEnd::HolderDown { place, .. } = end {
                        let killer = threat.deaths.iter().rev().find(|d| d.victim == place).and_then(|d| d.killer);
                        let (by, said) = match killer {
                            Some(k) if k == shooter => (threat::JobTally::DownByShooter, "the shooter".to_string()),
                            Some(k) => (threat::JobTally::DownByOther, format!("another enemy ({k})")),
                            None => (threat::JobTally::DownUnknown, "not known".to_string()),
                        };
                        threat::job_tally(team, by);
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
                        threat::job_tally(team, threat::JobTally::GivenUnsensed);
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
                    threat::job_tally(team, threat::JobTally::NoSpot);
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
                    bench!(breach::tally::due(team));
                }
            }
            notes.push(Note::decision(usize::MAX, now, text));
        }
        // [traps.camper_job] The camper trap jobs on the held spots its K2 jobs run on and on the men it holds off from at a
        // loose battery (`take.clear_first`).
        if tuning.traps.camper_job.is_some() || !state.knowledge.trapping.camper_traps.is_empty() {
            let sources: Vec<threat::HeldLine> =
                held.iter().filter(|l| threat.jobs.iter().any(|j| j.spot == l.id)).chain(&battery_lines).cloned().collect();
            traps::camper_tick(
                bots,
                &mut state.knowledge,
                view,
                tactics,
                &tuning.traps,
                team,
                &sources,
                now,
                tuning.think.commander_ms,
                notes,
            );
        }
        if let Some(rules) = breach_rules {
            let side = bots.iter().flatten().find(|b| b.team == team).and_then(|b| b.map_side);
            // Its bots in a fight: a reflex target, or a bullet hit lately.
            let in_fight: Vec<Place> = bots
                .iter()
                .flatten()
                .filter(|b| b.team == team)
                .filter(|b| b.reflex.target().is_some() || b.hits.fight_hit_ms.is_some_and(|at| now < at.saturating_add(breach::IN_FIGHT_MS)))
                .map(|b| b.place)
                .collect();
            // [A391] A held spot of `job_kills` kills or more (a hold, PROVEN: `an-anticamper.md` §8.4)
            // whose lanes cover one of the team's own spawn points (the way out of its spawn) is due a Breach at once.
            {
                let own: Vec<Vec3> =
                    tactics.world.map.spawns.iter().filter(|s| Some(s.team) == side).map(|s| s.position).collect();
                for line in held.iter().filter(|l| l.kills >= tuning.threat.job_kills as usize) {
                    let fresh = !threat.breach_due.iter().any(|d| d.spot == line.id)
                        && !threat.breaches.iter().any(|b| b.spot == line.id)
                        && !threat.rested.iter().any(|&(id, _)| id == line.id);
                    if fresh && own.iter().any(|&spawn| line.covers(spawn)) {
                        threat.breach_due.push(breach::Due::spawn_exit(line.id, now + breach::DUE_MS));
                        threat.breach_counts.spawn_exit_due += 1;
                        log::debug!(
                            "team {team} at {now} ms: held spot {} ({} kills) covers the team's spawn exit: due a Breach",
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
            for line in &battery_lines {
                let fresh = !threat.breach_due.iter().any(|d| d.spot == line.id)
                    && !threat.breaches.iter().any(|b| b.spot == line.id)
                    && !threat.rested.iter().any(|&(id, _)| id == line.id)
                    && !threat.battery_refused.iter().any(|r| r.spot == line.id && r.stands(line.at, free, now, on_m));
                if fresh {
                    threat.breach_due.push(breach::Due::battery(line.id, now + breach::DUE_MS));
                    threat.breach_counts.battery_due += 1;
                    log::debug!(
                        "team {team} at {now} ms: player {} holds battery {:?} at {:?}: due a Breach",
                        line.shooter,
                        line.battery,
                        line.at
                    );
                }
            }
            let holds_b: Vec<threat::HeldLine> = holds.iter().chain(&battery_lines).cloned().collect();
            let held_b: Vec<threat::HeldLine> = held.iter().chain(&battery_lines).cloned().collect();
            let flushed_zones = state.knowledge.combat.flushed_zones;
            let went =
                breach_tick(tactics, threat, team, view, now, &rules, (&holds_b, &held_b), &mates, &in_fight, &areas, objective, side, flushed_zones, notes);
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
                    log::debug!("team {team} at {now} ms: Breach on spot {spot} went: player {place} throws first");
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
                breach::tally::frags(team, &readings);
            }
        }
    }
    if *state.knowledge.orders.breaches != threat.breaches {
        state.knowledge.orders.breaches = Arc::new(threat.breaches.clone());
    }
    let sniper_regions = if tuning.threat.sniper_memory.is_some() { threat.spots.sniper_regions(now) } else { Vec::new() };
    // [take.clear_first] The plays read a battery's held line as any (a crosser's target, a pinner's spot).
    let held = held.into_iter().chain(battery_lines).collect();
    let picture = threat::Picture { held, jobs: threat.jobs.clone(), sniper_regions, snipers: Vec::new(), concede };
    if *state.knowledge.orders.threat != picture {
        state.knowledge.orders.threat = Arc::new(picture);
    }
    // [smoke] A region a cloud hides from the spot's shooter is not his while it stands: routes cross under it
    // (the detour weighs the lanes) and no lane smoke is planned for it.
    let planning = view.smoke.planning(now, team, super::super::smoke::Forming::of(&tuning.smoke));
    let mut regions = if !planning.is_empty() {
        let (grid, map) = (&tactics.world.grid, tactics.regions());
        let chest = Vec3::new(0.0, 1.3, 0.0);
        let (covered, opened) = threat.spots.covered_regions_smoked(now, threat::KeptOut::All, |at, shooter, r| {
            !sees_through.contains(&shooter)
                && planning.covers(now, &tuning.smoke, super::super::lane_ahead::camper_eye(at), grid.position(map.middle(r)) + chest)
        });
        // The regions opened are counted by the bench only (crossings under a cloud).
        #[cfg(test)]
        if !opened.is_empty() {
            under_cloud(bots, team, grid, map, &opened, tuning, now);
        }
        #[cfg(not(test))]
        let _ = opened;
        covered
    } else {
        threat.spots.covered_regions(now)
    };
    regions.sort_unstable();
    regions.dedup();
    // [threat.sniper_memory] The regions of the kill spots alone, for a consumer whose switch keeps the sensed snipers'
    // spots out of it (none with the memory off).
    let kills_regions = kept.any_kills_only().then(|| {
        let mut r = if !planning.is_empty() {
            let (grid, map) = (&tactics.world.grid, tactics.regions());
            let chest = Vec3::new(0.0, 1.3, 0.0);
            threat.spots.covered_regions_smoked(now, threat::KeptOut::KillsOnly, |at, shooter, r| {
                !sees_through.contains(&shooter)
                    && planning.covers(now, &tuning.smoke, super::super::lane_ahead::camper_eye(at), grid.position(map.middle(r)) + chest)
            }).0
        } else {
            threat.spots.covered_regions_kept(now, threat::KeptOut::KillsOnly)
        };
        r.sort_unstable();
        r.dedup();
        r
    });
    let same_as = |was: &Option<Arc<threat::Covered>>, regions: &[u32]| match was {
        Some(covered) => covered.regions() == regions,
        None => regions.is_empty(),
    };
    let kills_same = match &kills_regions {
        Some(r) => same_as(&threat.covered_kills, r),
        None => threat.covered_kills.is_none(),
    };
    if same_as(&threat.covered, &regions) && kills_same {
        return;
    }
    let build = |regions: Vec<u32>| {
        (!regions.is_empty()).then(|| Arc::new(threat::Covered::build(regions, tactics.regions().len(), tactics.region_lookup())))
    };
    if !kills_same {
        threat.covered_kills = kills_regions.and_then(build);
    }
    if same_as(&threat.covered, &regions) {
        kept.tell(bots, team, threat);
        return;
    }
    notes.push(Note::decision(
        usize::MAX,
        now,
        format!(
            "team {team}: threat spots keep {} regions out of the routes ({} held)",
            regions.len(),
            threat.spots.held(now).count()
        ),
    ));
    threat.covered = build(regions);
    kept.tell(bots, team, threat);
}

/// [threat.sniper_memory] Which held spots each consumer of the covered regions reads (`SniperMemory`'s switches; all of
/// them with the memory off).
#[derive(Clone, Copy)]
struct Kept {
    routes: threat::KeptOut,
    sprint: threat::KeptOut,
    smoke: threat::KeptOut,
}

impl Kept {
    fn of(_t: &tuning::ThreatTuning) -> Self {
        Self { routes: threat::KeptOut::All, sprint: threat::KeptOut::All, smoke: threat::KeptOut::All }
    }

    fn any_kills_only(self) -> bool {
        [self.routes, self.sprint, self.smoke].contains(&threat::KeptOut::KillsOnly)
    }

    /// The team's bots told their covered regions, each consumer's.
    fn tell(self, bots: &mut [Option<Bot>], team: u8, threat: &threat::TeamThreat) {
        let pick = |kept| {
            match kept {
                threat::KeptOut::All => &threat.covered,
                threat::KeptOut::KillsOnly => &threat.covered_kills,
            }
            .clone()
            .unwrap_or_default()
        };
        let (routes, sprint, smoke) = (pick(self.routes), pick(self.sprint), pick(self.smoke));
        for bot in bots.iter_mut().flatten().filter(|b| b.team == team) {
            bot.dangers.threat = routes.clone();
            bot.dangers.sprint_threat = sprint.clone();
            bot.dangers.smoke_threat = smoke.clone();
        }
    }
}

/// [smoke.spot_rules, bench] The team's bots whose route ahead (`smoke.lane_ahead_m`, 2 m steps) enters a region a cloud
/// opened: crossings under an existing cloud, counted once a bot 10 s apart.
#[cfg(test)]
fn under_cloud(
    bots: &mut [Option<Bot>],
    team: u8,
    grid: &mapdata::WalkGrid,
    map: &mapdata::regions::Regions,
    opened: &[u32],
    tuning: &Tuning,
    now: u32,
) {
    for bot in bots.iter_mut().flatten().filter(|b| b.team == team) {
        let Some((route, _)) = bot.routing.route.as_ref() else {
            continue;
        };
        let heights = bot.motor.heights();
        let start = route.walked();
        let end = (start + tuning.smoke.lane_ahead_m.get()).min(route.length());
        let enters = (1..)
            .map(|k| start + k as f32 * 2.0)
            .take_while(|&s| s <= end)
            .filter_map(|s| grid.locate(route.at(s, heights), 1.5))
            .any(|n| opened.binary_search(&map.of(n)).is_ok());
        if enters {
            super::super::smoke::tally::under_cloud(bot.place, bot.team, now);
        }
    }
}
