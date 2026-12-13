use super::{
    Arc, Asking, Assignment, Bot, BotFacts, Bots, CheatClock, Ctx, Go, MatchSignals, MatchView, Mode, Mods,
    NO_WAY_KEEP_MS, Note, Place, PlaceView, REPLAN_MOVED_M, Rng, RouteEnd, Skill, TEAM_NO_WAY_KEEP_MS, Tactics,
    TeamFeatures, TeamKnowledge, Tuning, Vec3, breach, goal_shut, group, know, objective, plays, reflex, tactics, team,
    threat, traps, tuning, view, walks_crossing,
};
#[cfg(test)]
use super::escape;

/// A team's shared state: knowledge, modifiers, skill, the commander's
/// clock.
pub(super) struct TeamState {
    pub(super) knowledge: TeamKnowledge,
    pub(super) mods: Mods,
    pub(super) skill: Skill,
    pub(super) cheats: CheatClock,
    pub(super) signals: MatchSignals,
    pub(super) next_commander: u32,
    /// Last match clock ms at which this team's commander ran (`None` before its opening pass).
    pub(super) last_commander: Option<u32>,
    /// Consecutive polls team 1 deferred to avoid colliding with team 0 on the same tick.
    pub(super) commander_deferred: u8,
    /// What each feature keeps of the team ([`features`]).
    pub(super) features: TeamFeatures,
    /// [fix-team 2 `commit.hold_started`] Its bots' held plays an interrupter suspended (`team::Commit::Resumes`): one a bot
    /// at most, kept while the bot's play is the interrupter's (`team::INTERRUPT_REASON`), gone with the bot's life.
    pub(super) suspended: Vec<team::Suspended>,
}

/// [A391] A Breach that went: its spot, target position, and its bots.
type BreachGo = (u32, Vec3, [Option<Place>; 3]);

/// [threat.breach] The team's Breaches at its commander tick (`breach.rs`): the due spots (its Flanks' failures) tried, the
/// running ones stepped; a Flank job a Breach takes over ends (`JobEnd::Breached`); with the spot memory on
/// (`threat.concede`), a spot it concedes or a try like the last is refused, and an end is recorded (his death by anyone opens
/// the area, a failure counts); a note per event. `lines`: the holds (the spots a job opens on) and every held line; `in_fight`: its
/// bots in a fight (no crossers). Returns
/// [A391] the Breaches that went this tick (their bots), for the throw first.
#[allow(clippy::too_many_arguments)]
fn breach_tick(
    tactics: &Tactics,
    threat: &mut threat::TeamThreat,
    team: u8,
    view: &MatchView,
    now: u32,
    _tuning: &Tuning,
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
        let mut rng = super::rng::Rng::new((u64::from(line.id) << 32) ^ u64::from(now) ^ u64::from(team));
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
#[allow(clippy::too_many_arguments)]
fn threat_tick(
    tactics: &Tactics,
    bots: &mut [Option<Bot>],
    state: &mut TeamState,
    team: u8,
    view: &MatchView,
    now: u32,
    tuning: &Tuning,
    objective: objective::ObjectiveMap,
    camper: Option<Place>,
    notes: &mut Vec<Note>,
    weapons: &[Option<reflex::WeaponKind>],
    memo: &plays::memo::Memo,
) {
    let rules = threat::SpotRules::of(&tuning.threat);
    let kept = Kept::of(&tuning.threat);
    let enemies_dead = state.signals.enemies_dead;
    let threat = &mut state.features.threat;
    // A sensed sniper is a spot (#25b's area memory).
    let sniper_spots = tuning.threat.sniper_memory.is_some();
    if !sniper_spots
        && threat.spots.is_empty()
        && threat.covered.is_none()
        && threat.jobs.is_empty()
        && threat.breaches.is_empty()
        && state.knowledge.battery_holds.is_empty()
    {
        if !state.knowledge.threat.held.is_empty() || !state.knowledge.threat.jobs.is_empty() {
            state.knowledge.threat = Arc::default();
        }
        if !state.knowledge.breaches.is_empty() {
            state.knowledge.breaches = Arc::default();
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
                    super::concede::shooter_sensed(threat, team, track.who, at, now, keep);
                }
                // [#1861] The kind the team knows of him (a sight, a heard shot).
                let kind = state.knowledge.weapons.kind(track.who);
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
    if !state.knowledge.battery_holds.is_empty() {
        let exposed_m = tuning.number(plays::PlayKind::Collect, "exposed_m");
        let newest = |who: Place| {
            bots.iter()
                .flatten()
                .filter(|b| b.team == team)
                .flat_map(|b| b.memory.tracks().iter().filter(move |t| t.who == who).filter_map(|t| t.own))
                .max_by_key(|&(_, time)| time)
        };
        let on_m = rules.on_m();
        let mut cleared = 0;
        state.knowledge.battery_holds.retain_mut(|h| {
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
        .battery_holds
        .iter()
        .filter(|h| h.look != know::HoldLook::Cleared)
        .map(threat::HeldLine::at_battery)
        .collect();
    // [smoke] The held lanes, for a smoke across one.
    let lanes: Arc<[threat::HeldLane]> = threat.spots.lanes_kept(now, kept.smoke).into();
    for bot in bots.iter_mut().flatten().filter(|b| b.team == team) {
        bot.lanes = lanes.clone();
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
            let mut offers = super::concede::Offers::default();
            for line in &held {
                match memory.area_at(line.at).map(|area| memory.offers(area, now)) {
                    Some(super::concede::Offer::None) => offers.conceded.push(line.id),
                    Some(super::concede::Offer::NotLike(last)) => offers.tried.push((line.id, last)),
                    Some(super::concede::Offer::Any) | None => {}
                }
            }
            offers.conceded.sort_unstable();
            offers.tried.sort_unstable_by_key(|&(id, _)| id);
            offers
        }
        None => super::concede::Offers::default(),
    };
    {
        // [PL3] The team's TDM strike: its members are not free for the jobs and the Breaches.
        let strike = &state.knowledge.tdm_strike;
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
                let playing = b.assignment.as_ref().and_then(|a| match (a.kind, a.target) {
                    (plays::PlayKind::Flank, plays::TargetRef::ThreatSpot(id)) => Some((threat::Role::Flanker, id)),
                    (plays::PlayKind::Crossfire, plays::TargetRef::ThreatSpot(id)) => Some((threat::Role::Pinner, id)),
                    (plays::PlayKind::Breach, plays::TargetRef::ThreatSpot(id)) => Some((threat::Role::Crosser, id)),
                    _ => None,
                });
                // [A391] The last offer of the role it holds (none held: none).
                let offer = threat.jobs.iter().find_map(|j| j.role_of(b.place)).and_then(|role| b.offers.last(role).map(|offer| (role, offer)));
                let busy = job_busy(b, objective.is_actor(p), p.health, playing.is_some(), strike, now);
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
        let picture_before = (state.knowledge.threat.held != held_now).then(|| {
            let now_picture = threat::Picture { held: held_now, ..(*state.knowledge.threat).clone() };
            std::mem::replace(&mut state.knowledge.threat, Arc::new(now_picture))
        });
        let (knowledge, team_stuck) = (&state.knowledge, &state.features.stuck.no_way_to);
        let (signals, mods) = (&state.signals, &state.mods);
        let bots_now: &[Option<Bot>] = bots;
        let mate_spot = |place: Place, role: threat::Role, line: &threat::HeldLine| -> bool {
            let Some(bot) = bots_now.iter().flatten().find(|b| b.place == place) else {
                return false;
            };
            let Some(me) = view.place(place).filter(|p| p.alive) else {
                return false;
            };
            let no_way = team_no_way(bot, team_stuck, now);
            let shut_landings: Vec<super::stuck::Shut> = bot.stuck.shut_landings(now).collect();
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
            state.knowledge.threat = before;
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
                        bot.offers.reset(role);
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
                    let running = bots.iter().flatten().find(|b| b.place == place).and_then(|b| b.assignment.as_ref()).map(|a| format!("{:?}", a.kind));
                    threat::passed_unplayed(place, role, running.as_deref());
                    // [A391] The same class in the live log (decision-neutral).
                    if let Some(bot) = bots.iter_mut().flatten().find(|b| b.place == place) {
                        text.push_str(&format!(", class {}", bot.offers.class(role, running.as_deref())));
                    }
                }
                threat::JobEvent::NoSpot { .. } => {
                    threat::job_tally(team, threat::JobTally::NoSpot);
                }
                threat::JobEvent::Passed { role, place, .. } => {
                    // [A391] Let go for not being free: its last offer goes with it.
                    if let Some(bot) = bots.iter_mut().flatten().find(|b| b.place == place) {
                        bot.offers.reset(role);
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
                    #[cfg(test)]
                    breach::tally::due(team);
                }
            }
            notes.push(Note::decision(usize::MAX, now, text));
        }
        // [traps.camper_job] The camper trap jobs on the held spots its K2 jobs run on and on the men it holds off from at a
        // loose battery (`take.clear_first`).
        if tuning.traps.camper_job.is_some() || !state.knowledge.camper_traps.is_empty() {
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
            let side = bots.iter().flatten().find(|b| b.team == team).and_then(|b| b.side);
            // Its bots in a fight: a reflex target, or a bullet hit lately.
            let in_fight: Vec<Place> = bots
                .iter()
                .flatten()
                .filter(|b| b.team == team)
                .filter(|b| b.reflex.target().is_some() || b.fight_hit_ms.is_some_and(|at| now < at.saturating_add(breach::IN_FIGHT_MS)))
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
            let flushed_zones = state.knowledge.flushed_zones;
            let went =
                breach_tick(tactics, threat, team, view, now, tuning, &rules, (&holds_b, &held_b), &mates, &in_fight, &areas, objective, side, flushed_zones, notes);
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
                    view,
                    holders,
                    target_at,
                    &state.knowledge,
                    &tuning.aim.combat,
                    now,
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
    if *state.knowledge.breaches != threat.breaches {
        state.knowledge.breaches = Arc::new(threat.breaches.clone());
    }
    let sniper_regions = if tuning.threat.sniper_memory.is_some() { threat.spots.sniper_regions(now) } else { Vec::new() };
    // [take.clear_first] The plays read a battery's held line as any (a crosser's target, a pinner's spot).
    let held = held.into_iter().chain(battery_lines).collect();
    let picture = threat::Picture { held, jobs: threat.jobs.clone(), sniper_regions, snipers: Vec::new(), concede };
    if *state.knowledge.threat != picture {
        state.knowledge.threat = Arc::new(picture);
    }
    // [smoke] A region a cloud hides from the spot's shooter is not his while it stands: routes cross under it
    // (the detour weighs the lanes) and no lane smoke is planned for it.
    let planning = view.smoke.planning(now, team, super::smoke::Forming::of(&tuning.smoke));
    let mut regions = if !planning.is_empty() {
        let (grid, map) = (&tactics.world.grid, tactics.regions());
        let chest = Vec3::new(0.0, 1.3, 0.0);
        let (covered, opened) = threat.spots.covered_regions_smoked(now, threat::KeptOut::All, |at, r| {
            planning.covers(now, &tuning.smoke, super::lane_ahead::camper_eye(at), grid.position(map.middle(r)) + chest)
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
            threat.spots.covered_regions_smoked(now, threat::KeptOut::KillsOnly, |at, r| {
                planning.covers(now, &tuning.smoke, super::lane_ahead::camper_eye(at), grid.position(map.middle(r)) + chest)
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
            bot.threat = routes.clone();
            bot.sprint_threat = sprint.clone();
            bot.smoke_threat = smoke.clone();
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
        let Some((route, _)) = bot.route.as_ref() else {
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
            super::smoke::tally::under_cloud(bot.place, bot.team, now);
        }
    }
}

impl Bots {
    /// [PL2] The match-end line `the bots' plays: ...`: how each team's commander gave, replaced and kept its bots' plays
    /// (`team::PlayCounts`).
    pub fn play_report(&self) -> String {
        format!(
            "team 0: {}; team 1: {}",
            self.teams[0].features.threat.play_counts,
            self.teams[1].features.threat.play_counts
        )
    }

    /// A team's commander tick: signals, modifiers, skill, and a play for
    /// each living bot.
    /// The enemies team `team` knows by its own senses (sight, hearing, callouts), each where it last had him.
    fn known_enemies(&self, team: u8) -> Vec<Vec3> {
        self.known_enemies_by(team).into_iter().map(|(_, at)| at).collect()
    }

    /// [`Self::known_enemies`] with each man's place.
    fn known_enemies_by(&self, team: u8) -> Vec<(Place, Vec3)> {
        let mut known: Vec<(Place, Vec3, u32)> = Vec::new();
        for bot in self.bots.iter().flatten().filter(|b| b.team == team) {
            for t in bot.memory.tracks() {
                if let Some((at, time)) = t.own {
                    match known.iter_mut().find(|k| k.0 == t.who) {
                        Some(k) if k.2 < time => *k = (t.who, at, time),
                        Some(_) => {}
                        None => known.push((t.who, at, time)),
                    }
                }
            }
        }
        known.into_iter().map(|k| (k.0, k.1)).collect()
    }

    pub(super) fn commander(&mut self, team: u8, view: &MatchView, notes: &mut Vec<Note>) {
        let Some(tactics) = self.tactics.as_ref() else {
            return;
        };
        let _spots_cold_scope = tactics.spots_cold_cap_scope(tactics::SPOTS_KEPT_COLD_CAP_PER_TICK);
        // The bench's human stand-in: a human to the plays.
        #[cfg(test)]
        let stand_in;
        #[cfg(test)]
        let view = match self.bench_human {
            Some(place) => {
                stand_in = {
                    let mut view = view.clone();
                    if let Some(p) = view.places.iter_mut().find(|p| p.place == place) {
                        p.bot = false;
                    }
                    view
                };
                &stand_in
            }
            None => view,
        };
        let tuning = self.tuning_of(team);
        let now = view.clock;
        let tick_ms = survarium::v026g::match_msgs::TICK_MS;
        let same_cadence = self.tuning_of(0).think.commander_ms == tuning.think.commander_ms;
        let team0_next = self.teams[0].next_commander;
        let state = &mut self.teams[usize::from(team)];
        let was_deferred = state.commander_deferred > 0;
        state.last_commander = Some(now);
        state.commander_deferred = 0;
        // Both teams run their opening commander tick immediately; when both teams share the
        // same cadence and would otherwise land on the same next tick (at start or after a
        // deferred wake-up), stagger team 1 by half a period so commander passes do not
        // stack on the same poll.
        let next = now + tuning.think.commander_ms;
        let stagger = if team == 1
            && same_cadence
            && (team0_next == next
                || (was_deferred && tuning.think.commander_ms > 2 * tick_ms && next.abs_diff(team0_next) <= tick_ms))
        {
            tuning.think.commander_ms / 2
        } else {
            0
        };
        state.next_commander = next.saturating_sub(stagger);
        if stagger > 0 {
            log::debug!("commander: team 1 staggered next tick by -{stagger} ms to {} ms", state.next_commander);
        }
        state.knowledge.forget_old(now);
        state.knowledge.settle_looks(team, view);
        state.refresh_traps(&tactics.world.grid, tuning.traps.ring_m, Some(tuning.traps.keep_off));
        for bot in self.bots.iter_mut().flatten().filter(|b| b.team == team) {
            super::traps::take_fields(bot, state, &tactics.world.grid, tuning.traps.ring_m, Some(tuning.traps.keep_off));
        }
        // What a bot of the team proved no way to lately, the whole team
        // leaves for longer, from the proof on.
        state.features.stuck.no_way_to.retain(|&(_, until)| now < until);
        for bot in self.bots.iter_mut().flatten().filter(|b| b.team == team) {
            learn_no_way(&mut state.features.stuck.no_way_to, &bot.no_way_to, now);
            state.features.stuck.spots.learn(now, &bot.stuck.tell());
        }
        // Where its bots got stuck or fell, every bot keeps clear of.
        let spots = state.features.stuck.spots.avoided();
        for bot in self.bots.iter_mut().flatten().filter(|b| b.team == team) {
            bot.stuck.share(spots.clone());
        }
        // [held link] The living humans' bodies as their last worlds showed them (the world's feet at its time, not the reckoning),
        // for the walks they cross.
        let humans: Vec<(usize, u32, u32, Vec3)> = view
            .places
            .iter()
            .filter(|p| p.present && p.alive && !p.bot)
            .filter_map(|p| Some((p.place, p.spawned, p.seen_at, p.fix_feet?)))
            .collect();
        dead_links_poll(&mut self.features.dead_links, &mut self.bots, team, &tactics.world.grid, &tuning, self.level, self.mode, now, &humans, notes);
        let since_theft = state
            .knowledge
            .thefts
            .iter()
            .map(|t| now.saturating_sub(t.time) as f32 / 1000.0)
            .fold(1e6, f32::min);
        // [Gap 13] A dead place whose respawn time the worlds gave has come is back.
        let tracker = &self.tracker;
        let back = |p: &PlaceView| tracker.back(view, team, p, false);
        state.signals = MatchSignals::read_full_at(view, team, since_theft, back, tuning.tdm.gap_full_tickets.map(|t| t.get()));
        state.mods.update(&state.signals, &tuning.mods);
        // A team that can no longer respawn (Team Deathmatch, its tickets
        // out) plays it safe.
        if !view.can_respawn[usize::from(team & 1)] {
            state.mods.aggression = state.mods.aggression.min(0.2);
        }
        match state.skill.balance(now, &tuning.skill) {
            Some(super::signals::Balance::Stepped { before, after, kd, new_duels }) => {
                notes.push(Note::decision(
                    usize::MAX,
                    now,
                    format!(
                        "team {team}'s skill {before:.2} -> {after:.2} (K/D against humans {kd:.2}) (new duels since the last step: {new_duels})"
                    ),
                ));
                // [A392 `skill.step_reset`] The other way's step count set back by this step.
                if let Some((way, count)) = state.skill.take_reset() {
                    log::debug!("team {team} at {now} ms: skill step {:?} count {count} reset by a step the other way", way);
                }
            }
            // [RL1] Outside the band on old duels only: no step.
            Some(super::signals::Balance::Held { skill, kd }) => notes.push(Note::decision(
                usize::MAX,
                now,
                format!("team {team}'s skill held at {skill:.2}: no duel since the last step (K/D against humans {kd:.2})"),
            )),
            None => {}
        }
        // Partners for play 21: the team's bots two by two (pairs, play
        // 25); an odd one out partners its nearest living teammate bot one
        // way, so a third bot too trades its partner's death.
        let mates: Vec<Place> = self
            .bots
            .iter()
            .flatten()
            .filter(|b| b.team == team)
            .map(|b| b.place)
            .collect();
        for pair in mates.chunks(2) {
            match pair {
                [a, b] => {
                    for (me, other) in [(*a, *b), (*b, *a)] {
                        if let Some(Some(bot)) = self.bots.get_mut(me) {
                            bot.partner = Some(other);
                            bot.paired = true;
                        }
                    }
                }
                [odd] => {
                    let alive = |place: Place| view.place(place).filter(|p| p.alive);
                    let nearest = alive(*odd).and_then(|me| {
                        mates
                            .iter()
                            .filter(|&&other| other != *odd)
                            .filter_map(|&other| alive(other))
                            .min_by(|a, b| {
                                a.feet
                                    .distance_xz(me.feet)
                                    .total_cmp(&b.feet.distance_xz(me.feet))
                            })
                            .map(|p| p.place)
                    });
                    if let Some(Some(bot)) = self.bots.get_mut(*odd) {
                        // A partner down is kept (its death is the one to
                        // trade); dead itself, or none alive: the one it
                        // had, else the previous bot.
                        let kept = bot.partner.filter(|p| mates.contains(p) && p != odd);
                        let down = kept.filter(|&p| alive(p).is_none());
                        bot.partner = down
                            .or(nearest)
                            .or(kept)
                            .or_else(|| mates.len().checked_sub(2).map(|i| mates[i]));
                        bot.paired = false;
                    }
                }
                _ => {}
            }
        }
        // The bots checking spawners' spots now, and where (no more of
        // them than batteries missing, and apart, `plays::collect`).
        let searching = self
            .bots
            .iter()
            .flatten()
            .filter(|b| b.team == team)
            .filter_map(|b| match b.assignment.as_ref()? {
                a if a.kind == plays::PlayKind::Collect => match a.target {
                    plays::TargetRef::Spawner(index) => Some((b.place, index)),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        self.teams[usize::from(team)].knowledge.searching = searching;
        // The bots in a Station play now (timed batteries: they look for a battery just announced, `plays::collect`).
        let stationed = self
            .bots
            .iter()
            .flatten()
            .filter(|b| b.team == team)
            .filter(|b| b.assignment.as_ref().is_some_and(|a| a.kind == plays::PlayKind::Station))
            .map(|b| b.place)
            .collect();
        self.teams[usize::from(team)].knowledge.stationed = stationed;
        // Timed batteries: when the team first saw the batteries announced so far (a new count is a battery's message).
        if let Some(placed) = view.battery_clock.map(|clock| clock.placed) {
            let knowledge = &mut self.teams[usize::from(team)].knowledge;
            if knowledge.announced.is_none_or(|announced| announced.placed != placed) {
                knowledge.announced = Some(crate::v026g::bots::know::Announced { placed, at: view.clock });
            }
        }
        // [A192] The bots running Crossfire now, and on which choke.
        let crossfiring = self
            .bots
            .iter()
            .flatten()
            .filter(|b| b.team == team)
            .filter_map(|b| b.assignment.as_ref().filter(|a| a.kind == plays::PlayKind::Crossfire).map(|a| (b.place, a.target)))
            .collect();
        self.teams[usize::from(team)].knowledge.crossfiring = crossfiring;
        // [posts apart] The bots running a position play now.
        let posts = self
            .bots
            .iter()
            .flatten()
            .filter(|b| b.team == team)
            .filter_map(|b| b.assignment.as_ref().filter(|a| plays::goals::POSTS.contains(&a.kind)).map(|a| (b.place, a.kind)))
            .collect();
        self.teams[usize::from(team)].knowledge.posts = posts;
        let raiders = self
            .bots
            .iter()
            .flatten()
            .filter(|b| b.team == team)
            .filter_map(|b| {
                b.assignment.as_ref().filter(|a| a.kind == plays::PlayKind::Raid)?;
                let p = view.place(b.place).filter(|p| p.alive)?;
                let at = match b.intent.go {
                    Go::To { at, .. } => at,
                    Go::Stay => p.feet,
                };
                Some((b.place, at))
            })
            .collect();
        self.teams[usize::from(team)].knowledge.raiders = raiders;
        // [fix-team 3 `threat.support`] A mate's fight is answered in every mode by
        // the support rules (play 21's cover in the fight band, `plays/trade.rs`).
        let support = tuning.threat.support;
        // [fix-team 3] A support answers only from a bot whose play is under the objective band: the cover (fight band) could
        // not take a bot on an objective or an alarm, and the fight would wait for an answerer that never comes.
        let rank_of = |kind: plays::PlayKind| tuning.plays.get(&kind).map_or_else(|| plays::default_tuning(kind).rank, |play| play.rank);
        let may_support = |b: &Bot| {
            support.is_none()
                || team::may_support(b.assignment.as_ref().map(|a| (a, rank_of(a.kind))), true, now)
        };
        // [fix-team `threat.support_attackers`] With the support on, every enemy attacking a mate is a fight of its own.
        let attackers = tuning.threat.support_attackers.filter(|_| support.is_some());
        // The team's bots in a fight now (their reflex targets): their mates answer them (play 21's cover).
        let fighting = if support.is_some() {
            let targets: Vec<(Place, Place)> = match attackers {
                Some(rule) => {
                    let mut all: Vec<(Place, group::Attacker)> = self
                        .bots
                        .iter()
                        .flatten()
                        .filter(|b| b.team == team)
                        .filter_map(|b| view.place(b.place).filter(|p| p.alive).map(|me| (b, me)))
                        .flat_map(|(b, me)| {
                            let window_ms = (rule.window_s.get() * 1000.0) as u32;
                            group::attackers(
                                me,
                                b.reflex.target(),
                                b.reflex.last_hit(),
                                b.memory.tracks(),
                                view,
                                group::Senses { now, window_ms, view_deg: tuning.sense.view_deg, aim_deg: tuning.aim.combat.hit_match_deg },
                            )
                            .into_iter()
                            .map(move |a| (b.place, a))
                        })
                        .collect();
                    // The most dangerous first, over the whole team: one the mate does not face, then hits, then the nearest.
                    all.sort_by(|(_, a), (_, b)| a.rank(b));
                    all.into_iter().map(|(mate, a)| (mate, a.enemy)).collect()
                }
                None => self
                    .bots
                    .iter()
                    .flatten()
                    .filter(|b| b.team == team && view.place(b.place).is_some_and(|p| p.alive))
                    .filter_map(|b| b.reflex.target().map(|enemy| (b.place, enemy)))
                    .collect(),
            };
            group::fighting(&targets, &self.teams[usize::from(team)].knowledge.fighting, now)
        } else {
            Vec::new()
        };
        // Who answers which fight: each fight the nearest free mover within `answer_m` (not in a fight, not a carrier,
        // not holding an angle: `group::holds`).
        // When trailing (`behind > 0.3`) under `threat.support`, quiet `Crossfire`/`HoldExit`/`Cut` holders (no enemy seen
        // for >= 8 s) may pivot within 18 m so losing TDM teams can refrag instead of watching mates die beside them.
        let behind_share = self.teams[usize::from(team)].signals.behind();
        let mut idle_hold_candidates: Vec<Place> = Vec::new();
        let answers = match support.map(|g| g.answer_m.get()) {
            Some(answer_m) => {
                let fights: Vec<(Place, mapdata::Vec3)> =
                    fighting.iter().filter_map(|f| view.place(f.mate).filter(|p| p.alive).map(|p| (f.mate, p.feet))).collect();
                let mut free: Vec<group::Helper> = Vec::new();
                for b in self
                    .bots
                    .iter()
                    .flatten()
                    .filter(|b| b.team == team && !fighting.iter().any(|f| f.mate == b.place))
                    .filter(|b| may_support(b))
                {
                    let Some(p) = view.place(b.place).filter(|p| p.alive && p.carrying.is_none()) else {
                        continue;
                    };
                    let holding_angle = b.assignment.as_ref().is_some_and(|a| group::holds(a.kind));
                    if !holding_angle {
                        free.push(group::Helper { place: b.place, at: p.feet, max_m: answer_m });
                    } else if let Some(a) = b.assignment.as_ref() {
                        let last_seen_ms = [
                            (b.reflex.last_seen() > 0).then_some(b.reflex.last_seen()),
                            b.memory
                                .tracks()
                                .iter()
                                .filter(|t| t.source == know::Source::Seen)
                                .map(|t| t.time)
                                .max(),
                        ]
                        .into_iter()
                        .flatten()
                        .max();
                        let seen_age = last_seen_ms.map(|t| now.saturating_sub(t));
                        if group::idle_hold_can_pivot(a.kind, behind_share, seen_age) {
                            idle_hold_candidates.push(b.place);
                            free.push(group::Helper {
                                place: b.place,
                                at: p.feet,
                                max_m: answer_m.min(group::IDLE_HOLD_PIVOT_M),
                            });
                        }
                    }
                }
                // The enemy of a mate's first fight (the one answer the single-target rules give him).
                let first_enemy = |mate: Place| fighting.iter().find(|f| f.mate == mate).map(|f| f.enemy);
                let single = |pairs: Vec<(Place, Place)>| -> Vec<know::Answer> {
                    pairs.into_iter().filter_map(|(mate, bot)| first_enemy(mate).map(|enemy| know::Answer { mate, enemy, bot })).collect()
                };
                if attackers.is_some() {
                    // [fix-team `threat.support_attackers`] Up to one helper per attacker, the most dangerous first.
                    let each: Vec<(Place, Place, mapdata::Vec3)> = fighting
                        .iter()
                        .filter_map(|f| view.place(f.mate).filter(|p| p.alive).map(|p| (f.mate, f.enemy, p.feet)))
                        .collect();
                    group::answer_each_by_reach(&each, &free).into_iter().map(|(mate, enemy, bot)| know::Answer { mate, enemy, bot }).collect()
                } else {
                    single(group::answerers_by_reach(&fights, &free))
                }
            }
            None => Vec::new(),
        };
        let idle_hold_pivots: Vec<(Place, Place)> = answers
            .iter()
            .filter(|a| idle_hold_candidates.contains(&a.bot))
            .map(|a| (a.bot, a.mate))
            .collect();
        for &(bot_place, mate) in &idle_hold_pivots {
            log::debug!(
                "commander: team {team} idle holder {bot_place} pivots to support mate {mate} at {now} ms (behind={behind_share:.2})"
            );
        }
        let k = &mut self.teams[usize::from(team)].knowledge;
        k.fighting = fighting;
        k.answers = answers;
        // What the team knows of each enemy human, for the match (CG-12).
        let tracks = self
            .bots
            .iter()
            .flatten()
            .filter(|b| b.team == team)
            .flat_map(|b| b.memory.tracks());
        self.teams[usize::from(team)]
            .knowledge
            .learn_humans_as(team, view, tracks, now, self.bench_enemy_human_lanes(team));
        // Compact per-region danger & live presence map (exponential ~20 s half-life decay, zero raycasts).
        {
            let friendlies: Vec<Vec3> = view.team(team).filter(|p| p.alive).map(|p| p.feet).collect();
            let mut region_tracks: Vec<(Place, Vec3, u32)> = Vec::new();
            let mut heavy_hits: Vec<(Vec3, u32)> = Vec::new();
            for bot in self.bots.iter().flatten().filter(|b| b.team == team) {
                for t in bot.memory.tracks() {
                    if let Some((at, time)) = t.own
                        && now.saturating_sub(time) <= 12_000
                        && view.place(t.who).is_some_and(|p| p.alive && p.team != team)
                    {
                        match region_tracks.iter_mut().find(|r| r.0 == t.who) {
                            Some(r) if r.2 < time => *r = (t.who, at, time),
                            Some(_) => {}
                            None => region_tracks.push((t.who, at, time)),
                        }
                    }
                }
                if let Some(hit_ms) = bot.fight_hit_ms
                    && now.saturating_sub(hit_ms) <= 2_000
                    && let Some(p) = view.place(bot.place).filter(|p| p.alive && p.health <= 0.65)
                {
                    heavy_hits.push((p.feet, hit_ms));
                }
            }
            self.teams[usize::from(team)]
                .knowledge
                .update_region_field(tactics, now, &friendlies, &region_tracks, &heavy_hits);
        }
        // [fix-team PvB traps] Whether an enemy human is in the match: `traps.lanes = facing` reads the humans' lanes then, every
        // enemy's otherwise. A line when it is first known (the match's start) and when it changes.
        let faces_humans = view.places.iter().any(|p| p.present && (p.team & 1) != (team & 1) && !p.bot);
        let traps = &mut self.teams[usize::from(team)].features.traps;
        if traps.faces_humans != Some(faces_humans) {
            let source = super::tuning::LaneSource::facing(faces_humans);
            let why = if faces_humans { "an enemy human in the match" } else { "enemy bots only" };
            notes.push(Note::decision(usize::MAX, now, format!("team {team}: trap lanes {source:?} ({why})")));
            traps.faces_humans = Some(faces_humans);
        }
        // [A292 S1] The trap habit's own lanes of every sensed enemy.
        if super::tuning::LaneSource::facing(faces_humans) == super::tuning::LaneSource::Enemies {
            let tracks = self.bots.iter().flatten().filter(|b| b.team == team).flat_map(|b| b.memory.tracks());
            traps::learn_enemy_lanes(&mut self.teams[usize::from(team)].features.traps.lanes, team, view, tracks);
        }
        // Where a shooter kills from, and the regions his line covers (K1).
        {
            // The bench's stand-in camper's place (`SRP_BENCH_CAMPER`); none live.
            #[cfg(test)]
            let camper = self.bench_camper.as_ref().map(|c| c.place());
            #[cfg(not(test))]
            let camper = None;
            threat_tick(
                tactics,
                &mut self.bots,
                &mut self.teams[usize::from(team)],
                team,
                view,
                now,
                &tuning,
                self.mode.objective(),
                camper,
                notes,
                &self.features.weapons,
                &self.memo,
            );
        }
        // [fix-team 2] A suspended play goes with its bot's life.
        self.teams[usize::from(team)].suspended.retain(|s| view.place(s.place).is_some_and(|p| p.alive && p.spawned <= s.at));
        // [fix-team push `mods.push`] The team's push: its picture this tick and its one transition (`push::Push::next`).
        if let Some(rule) = tuning.mods.push {
            let team_state = &self.teams[usize::from(team)];
            let bots: Vec<super::push::Member> = self
                .bots
                .iter()
                .flatten()
                .filter(|b| b.team == team && b.entered.is_some())
                .filter_map(|b| {
                    let p = view.place(b.place).filter(|p| p.alive)?;
                    let in_fight = b.reflex.target().is_some()
                        || b.fight_hit_ms.is_some_and(|at| now < at.saturating_add(breach::IN_FIGHT_MS));
                    let zone_walk = b.zone_walk.is_some()
                        || b.running.as_ref().is_some_and(plays::Running::in_zone_take);
                    let in_breach = b.assignment.as_ref().is_some_and(|a| a.kind == plays::PlayKind::Breach)
                        || breach::role_in(&team_state.knowledge.breaches, b.place).is_some();
                    let finishing = b.assignment.as_ref().is_some_and(|a| {
                            a.kind == plays::PlayKind::Collect
                                && b.running.as_ref().is_some_and(|r| {
                                    let no_way = team_no_way(b, &team_state.features.stuck.no_way_to, now);
                                    let shut_landings: Vec<super::stuck::Shut> = b.stuck.shut_landings(now).collect();
                                    let cx = Ctx {
                                        now,
                                        view,
                                        me: p,
                                        bot: bot_facts(b, p, tactics, &tuning, &self.features.weapons, &no_way, &shut_landings),
                                        memory: &b.memory,
                                        team: &team_state.knowledge,
                                        sig: &team_state.signals,
                                        mods: &team_state.mods,
                                        tactics,
                                        tuning: &tuning,
                                        memo: &self.memo,
                                        lines: Default::default(),
                                        offers: Default::default(),
                                    };
                                    r.finishing_take(a.target, &cx)
                                })
                        });
                    let free = !in_fight && !zone_walk && !in_breach && !finishing;
                    if !free && p.carrying.is_none() {
                        log::trace!(
                            "commander: team {team} bot {} excluded from push recruitment at {now} ms (in_fight={in_fight} zone_walk={zone_walk} breach={in_breach} finish={finishing})",
                            b.place
                        );
                    }
                    Some(super::push::Member {
                        place: p.place,
                        at: p.feet,
                        health: p.health,
                        carrying: p.carrying.is_some(),
                        free,
                        role: bot_archetype(b, &tuning),
                        has_frag: b.reflex.frags_left().is_some_and(|n| n > 0),
                    })
                })
                .collect();
            let known = self.known_enemies_by(team);
            let enemies: Vec<Vec3> = known.iter().map(|&(_, at)| at).collect();
            let targets: Vec<(super::push::Target, usize)> = view
                .containers
                .iter()
                .filter(|c| c.team != team && c.batteries > 0)
                .map(|c| {
                    let near = enemies.iter().filter(|e| e.distance_xz(c.at) < plays::ENEMIES_NEAR_M).count();
                    (super::push::Target::Container { id: c.id, at: c.at, batteries: c.batteries }, near)
                })
                .collect();
            // [fix-team push (b)] The lying batteries as the team knows them (`Ctx::battery_lying`'s rule), each with its known
            // defenders: a contested one may be the push's target.
            let lying = |i: usize| -> Option<Vec3> {
                if tuning.cheats.batteries {
                    match view.batteries.get(i)? {
                        super::view::BatteryState::Free(at) => Some(*at),
                        _ => None,
                    }
                } else {
                    self.teams[usize::from(team)].knowledge.battery(i).map(|known| known.at)
                }
            };
            let mut targets = targets;
            targets.extend((0..view.batteries.len()).filter_map(|i| {
                let at = lying(i)?;
                let near = enemies.iter().filter(|e| e.distance_xz(at) < plays::ENEMIES_NEAR_M).count();
                Some((super::push::Target::Battery { index: i, at }, near))
            }));
            let target_weak_sides: Vec<f32> = targets
                .iter()
                .map(|(t, _)| self.teams[usize::from(team)].knowledge.weak_side_at(tactics, t.at()))
                .collect();
            let enemy_carrier = self.teams[usize::from(team)]
                .knowledge
                .has_stolen_carrier(view, team);
            let home = view.container_of(team).map(|c| c.at);
            // [fix-team push, second taker] The escape from the target, only on a tick that may pick a second taker.
            let wanted = self.teams[usize::from(team)].knowledge.push.second_wanted(&targets, &rule);
            let escape = wanted.zip(home).map(|(target, home)| {
                let side = self.bots.iter().flatten().find(|b| b.team == team).and_then(|b| b.side);
                let held = &self.teams[usize::from(team)].knowledge.threat.held;
                push_escape(tactics, &self.memo, &tuning, now, side, target.at(), home, &known, held)
            });
            let state = &mut self.teams[usize::from(team)];
            // [fix-team logging] The enemies alive where the worlds put them: the push lines count them by the target.
            let alive_enemies: Vec<Vec3> = view.enemies_of(team).map(|p| p.feet).collect();
            let team_bots = self
                .bots
                .iter()
                .flatten()
                .filter(|b| b.team == team && b.entered.is_some())
                .count();
            let target_flushed = state
                .knowledge
                .push
                .target()
                .is_some_and(|t| target_flushed_for(&state.knowledge, t.at(), PUSH_FRAG_TARGET_M, now));
            // [OB3] Why the team may open a push: behind, or level with every battery stored and none to come.
            let opening = (view.objective().has_items() && home.is_some())
                .then(|| super::push::opening(&rule, state.signals.score_gap, super::push::Stock::of(view)))
                .flatten();
            let behind = opening == Some(super::push::Opening::Behind);
            let picture = super::push::Picture {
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
            let before = std::mem::take(&mut state.knowledge.push);
            let (next, events) = before.clone().next(&picture, &rule);
            // [fix-team push, item 3] One line a push event: target, group, defenders known, net count, outcome; a second
            // taker's pick, with its net count, its escape and why.
            for event in events {
                notes.push(Note::decision(usize::MAX, now, format!("team {team}: {}", event.line(&before, &next, &picture))));
            }
            let committed_now = match (&before, &next) {
                (super::push::Push::Gather { .. }, super::push::Push::Commit { taker, target, escorts, .. }) => {
                    Some((*taker, *target, escorts.clone()))
                }
                _ => None,
            };
            state.knowledge.push = next;
            if let Some((taker, target, escorts)) = committed_now {
                trigger_push_commit_frag(&mut self.bots, view, team, target, &escorts, Some(taker), &state.knowledge, &tuning.aim.combat, now);
            }
        }
        // Coordinated TDM strike (`tdm.strike`): breaks passive TDM holds when trailing with respawns left.
        if let Some(rule) = tuning.tdm.strike {
            let tdm_can_respawn =
                view.objective().score() == objective::ScoreKind::Tickets && view.objective().may_respawn(view, team);
            let ticket_gap = view.points[usize::from(team & 1)] as f32
                - view.points[usize::from(!team & 1)] as f32;
            let time_left_s = self.teams[usize::from(team)].signals.time_left_s;
            let is_idle = self.teams[usize::from(team)].knowledge.tdm_strike == super::tdm_strike::TdmStrike::Idle;
            if !is_idle || (tdm_can_respawn && super::tdm_strike::trailing_for_strike(ticket_gap, time_left_s, &rule)) {
                let team_state = &self.teams[usize::from(team)];
                let strike_bots: Vec<super::tdm_strike::Member> = self
                    .bots
                    .iter()
                    .flatten()
                    .filter(|b| b.team == team && b.entered.is_some())
                    .filter_map(|b| {
                        let p = view.place(b.place).filter(|p| p.alive)?;
                        let in_enemy_sight = b.reflex.target().is_some()
                            || !b.memory.all_seen(now, view.clock).is_empty();
                        Some(super::tdm_strike::Member {
                            place: p.place,
                            at: p.feet,
                            health: p.health,
                            free: strike_free(b, &team_state.knowledge.breaches, &team_state.features.threat.jobs, now),
                            in_enemy_sight,
                            role: bot_archetype(b, &tuning),
                            has_frag: b.reflex.frags_left().is_some_and(|n| n > 0),
                        })
                    })
                    .collect();
                let sensed_ms = (rule.sensed_s.max(0.0) * 1000.0) as u32;
                let mut fresh_enemies: Vec<(Place, Vec3, u32)> = Vec::new();
                for bot in self.bots.iter().flatten().filter(|b| b.team == team) {
                    for t in bot.memory.tracks() {
                        if let Some((at, time)) = t.own
                            && now.saturating_sub(time) <= sensed_ms
                            && view.place(t.who).is_some_and(|p| p.alive && p.team != team)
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
                let side = self.bots.iter().flatten().find(|b| b.team == team).and_then(|b| b.side);
                let enemy_side = side.map(|s| 1 - s);
                // Priority 1: active enemy HeldLine (kills >= 1) not currently in a Breach.
                let mut raw_targets: Vec<super::tdm_strike::StrikeTarget> = {
                    let mut lines: Vec<&threat::HeldLine> = team_state
                        .knowledge
                        .threat
                        .held
                        .iter()
                        .filter(|l| {
                            l.kills >= 1
                                && l.battery.is_none()
                                && !team_state.knowledge.breaches.iter().any(|b| b.spot == l.id)
                                && view.place(l.shooter).is_some_and(|p| p.alive)
                        })
                        .collect();
                    lines.sort_by(|a, b| b.kills.cmp(&a.kills).then(b.seen.cmp(&a.seen)));
                    lines
                        .into_iter()
                        .map(|l| super::tdm_strike::StrikeTarget::HeldLine { id: l.id, shooter: l.shooter, at: l.at })
                        .collect()
                };
                // Priority 2: most recently sensed enemy cluster (`Track::own` within `sensed_s`, outside enemy spawn).
                for &(enemy, at, _) in &fresh_enemies {
                    if !tactics.in_spawn_area(at, enemy_side)
                        && !raw_targets.iter().any(|t| t.enemy() == enemy)
                    {
                        raw_targets.push(super::tdm_strike::StrikeTarget::Cluster { enemy, at });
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
                let existing_gather = match &team_state.knowledge.tdm_strike {
                    super::tdm_strike::TdmStrike::Gather { gather_at, .. } => Some(*gather_at),
                    super::tdm_strike::TdmStrike::Commit { anchor, .. } => Some(*anchor),
                    super::tdm_strike::TdmStrike::Idle | super::tdm_strike::TdmStrike::Resting { .. } => None,
                };
                let targets: Vec<(super::tdm_strike::StrikeTarget, Vec3)> = if is_idle {
                    let mut rng = super::rng::Rng::new((u64::from(now) << 8) ^ u64::from(team) ^ 0x57A1);
                    collect_idle_strike_targets(raw_targets, |target| {
                        strike_gather_spot(tactics, target.at(), centroid, side, now, &mut rng)
                    })
                } else if let Some(gather_at) = existing_gather {
                    raw_targets.into_iter().map(|target| (target, gather_at)).collect()
                } else {
                    Vec::new()
                };
                let (mut kills, mut losses) = (Vec::new(), Vec::new());
                for d in &view.deaths {
                    match view.place(d.place).map(|p| p.team == team) {
                        Some(true) => losses.push((d.at, d.time)),
                        Some(false) => kills.push((d.at, d.time)),
                        None => {}
                    }
                }
                let target_flushed = team_state
                    .knowledge
                    .tdm_strike
                    .target()
                    .is_some_and(|t| target_flushed_for(&team_state.knowledge, t.at(), PUSH_FRAG_TARGET_M, now));
                let picture = super::tdm_strike::Picture {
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
                let state = &mut self.teams[usize::from(team)];
                let before = std::mem::take(&mut state.knowledge.tdm_strike);
                let (next, event) = before.clone().next(&picture, &rule);
                if let Some(ev) = event {
                    log::debug!("commander: team {team} tdm_strike at {now} ms: {ev:?} (gap={ticket_gap:.1}, left={time_left_s:.0}s)");
                }
                let committed_now = match (&before, &next) {
                    (
                        super::tdm_strike::TdmStrike::Gather { .. },
                        super::tdm_strike::TdmStrike::Commit { target, members, .. },
                    ) => Some((*target, members.clone())),
                    _ => None,
                };
                state.knowledge.tdm_strike = next;
                if let Some((target, members)) = committed_now {
                    trigger_strike_commit_frag(&mut self.bots, view, team, target, &members, &state.knowledge, &tuning.aim.combat, now);
                }
            }
        }
        {
            let state = &mut self.teams[usize::from(team)];
            let mut swing = Vec::new();
            if let super::push::Push::Commit { target, .. } = &state.knowledge.push {
                let obj = super::pincer::Objective::of_push(*target);
                for m in state.knowledge.push.members() {
                    swing.push((m, obj));
                }
            }
            if let super::tdm_strike::TdmStrike::Commit { target, ref members, .. } = state.knowledge.tdm_strike {
                let obj = super::pincer::Objective::Strike(target.enemy());
                for &m in members {
                    swing.push((m, obj));
                }
            }
            state.features.lanes.set_swing(swing);
        }
        let state = &self.teams[usize::from(team)];
        let mut asked: Vec<(Place, Vec<plays::Candidate>, Option<Assignment>)> = Vec::new();
        let mut asked_lines: Vec<(Place, Vec<super::nav_log::Line>)> = Vec::new();
        let mut asked_offers: Vec<(Place, Vec<(threat::Role, threat::Offer)>)> = Vec::new();
        let mut blocks = Vec::new();
        // Bots with no fresh hold on a slot (`team::HOLD_FRESH_MS`): a way
        // to their goal or their play's target failed lately, or a carrier.
        let mut shaky: Vec<Place> = Vec::new();
        // How each bot's running play is held (`team::Commit`); a bot not listed: free.
        let mut commits: Vec<(Place, team::Commit)> = Vec::new();
        for bot in self
            .bots
            .iter()
            .flatten()
            .filter(|b| b.team == team && b.entered.is_some())
        {
            let Some(me) = view.place(bot.place).filter(|p| p.alive) else {
                continue;
            };
            let no_way = team_no_way(bot, &state.features.stuck.no_way_to, now);
            let shut_landings: Vec<super::stuck::Shut> = bot.stuck.shut_landings(now).collect();
            let cx = Ctx {
                now,
                view,
                me,
                bot: bot_facts(bot, me, tactics, &tuning, &self.features.weapons, &no_way, &shut_landings),
                memory: &bot.memory,
                team: &state.knowledge,
                sig: &state.signals,
                mods: &state.mods,
                tactics,
                tuning: &tuning,
                memo: &self.memo,
                lines: Default::default(),
                offers: Default::default(),
            };
            let _take_scope = self.memo.bot_take_scope(bot.place, now);
            let mut candidates = Vec::new();
            plays::candidates(&cx, &mut candidates);
            // [fix-team push] A push's escort follows its taker (CoverHuman on it, in the objective band).
            let push_role = tuning.mods.push.and(state.knowledge.push.role(bot.place));
            if let Some(super::push::Role::Escort { taker }) = push_role {
                candidates.extend(plays::cover_human::push_candidate(&cx, taker));
            }
            // [owner-5] The log's lines the candidates wrote, for the bot's log once this pass lets go of the bots.
            asked_lines.push((bot.place, cx.lines.take()));
            // [A391] The job role offers the candidates made, for the bot's last offers (written back with the lines).
            asked_offers.push((bot.place, cx.offers.take()));
            #[cfg(test)]
            if let Some(a) = bot.assignment.as_ref()
                && !candidates.iter().any(|c| c.kind == a.kind && c.target == a.target)
            {
                let dist = match bot.intent.go {
                    Go::To { at, .. } => Some(me.feet.distance_xz(at)),
                    _ => None,
                };
                super::hold_trace::dropped(
                    a.kind,
                    a.target,
                    now.saturating_sub(a.since),
                    &cx.drop_reason(a.kind, a.target),
                    dist,
                );
            }
            // Collect's answers read, not asked again (`take_blocks`).
            blocks.push((bot.place, plays::collect::take_blocks(&cx, &candidates)));
            #[cfg(test)]
            if self.bench_human == Some(bot.place)
                && candidates.iter().any(|c| c.kind == plays::PlayKind::Raid)
            {
                candidates.retain(|c| c.kind == plays::PlayKind::Raid);
            }
            let goal = match bot.intent.go {
                Go::To { at, .. } => Some(at),
                _ => None,
            };
            let target = bot.assignment.as_ref().and_then(|a| cx.point_of(a.target));
            if bot.running.as_ref().is_some_and(plays::Running::in_zone_take) {
                // [anomaly batteries] A take inside an energy core's zones walks out by its own way first (its straight steps
                // are no route the shut-goal tests read).
                commits.push((bot.place, team::Commit::ZoneWalk));
            } else if cx.view.objective().is_actor(me)
                || goal_shut(&bot.intent, me, &bot.no_way_to, now)
                || goal.into_iter().chain(target).any(|at| cx.no_way_lately(at))
            {
                shaky.push(bot.place);
            } else if let Some(commit) = push_role.and_then(|role| {
                push_commit(
                    matches!(state.knowledge.push, super::push::Push::Commit { .. }),
                    role,
                    bot.assignment.as_ref()?,
                )
            }) {
                // [fix-team push] A member's push play is held: the taker's take against all but a named interrupter (an alarm,
                // survival), an escort's cover of the taker Held in Push::Commit and Band in Push::Gather.
                commits.push((bot.place, commit));
            } else if let Some(role) = tuning.tdm.strike.and(state.knowledge.tdm_strike.role(bot.place))
                && bot.assignment.as_ref().is_some_and(|a| (a.kind, a.target) == role.play())
            {
                // Coordinated TDM strike: hold the active strike play (`Gather`/`Commit`) against all but Survival/Alarm.
                commits.push((bot.place, team::Commit::Held));
            } else if let Some(a) = bot.assignment.as_ref()
                && bot.running.as_ref().is_some_and(|r| r.finishing_take(a.target, &cx))
            {
                // [A394 (b)] A take within reach, unseen, before its first press: finished first.
                commits.push((bot.place, team::Commit::Finish));
            } else if let Some(s) = state.suspended.iter().find(|s| s.place == bot.place) {
                // [fix-team 2] Its held play waits for the interrupter it runs to be over.
                commits.push((bot.place, team::Commit::Resumes { kind: s.kind, target: s.target }));
            } else if bot.assignment.is_some()
                && bot.features.lane.pincer().is_some_and(|p| p.phase != super::pincer::Phase::In)
            {
                // [pincer] A pincer under way holds its play as a started play is held: against all but a named interrupter, while
                // its play is still a candidate (`pincer`).
                commits.push((bot.place, team::Commit::Held));
            } else if bot.assignment.as_ref().is_some_and(|a| team::held(a.kind, a.target, a.since, now)) {
                // [fix-team 2] A started raid, job or Breach role, cover of a human (its first seconds) or Collect run: held.
                commits.push((bot.place, team::Commit::Held));
            } else if bot.running.as_ref().is_some_and(plays::Running::travelling) {
                // A hold still walking to its spot (no way lately: not).
                commits.push((bot.place, team::Commit::Band));
            } else if bot.assignment.as_ref().is_some_and(|a| now < a.since.saturating_add(team::FRESH_MS)) {
                // [PL2] A play taken lately: kept against its band but a survival play and the team's roles (no way lately: not).
                commits.push((bot.place, team::Commit::Fresh));
            }
            asked.push((bot.place, candidates, bot.assignment.clone()));
        }
        for (place, lines) in asked_lines {
            if let Some(Some(bot)) = self.bots.get_mut(place) {
                super::nav_log::Lines::write(lines, &mut bot.nav_log, now);
            }
        }
        for (place, offers) in asked_offers {
            if let Some(Some(bot)) = self.bots.get_mut(place) {
                for (role, offer) in offers {
                    bot.offers.note(role, offer);
                }
            }
        }
        // [fix-team 4 `mods.comeback`] By each attack's local confidence: outnumbered there, no new attack (a running one goes
        // on); its group decimated or the target held by clearly more known enemies, a running one is let go too (Killzone 3's
        // decimated attack reported up; Days Gone's fall back).
        if let Some(rule) = tuning.mods.comeback {
            let container_at = |target: plays::TargetRef| match target {
                plays::TargetRef::Container(id) => view.containers.iter().find(|k| k.id == id).map(|k| k.at),
                _ => None,
            };
            let mates: Vec<(Place, Vec3)> = view.team(team).filter(|p| p.alive).map(|p| (p.place, p.feet)).collect();
            let raiders: Vec<(Place, Vec3, Vec3)> = asked
                .iter()
                .filter_map(|(place, _, current)| {
                    let a = current.as_ref().filter(|a| team::attack(a.kind))?;
                    Some((*place, view.place(*place).filter(|p| p.alive)?.feet, container_at(a.target)?))
                })
                .collect();
            let enemies = self.known_enemies(team);
            // The kill feed's deaths: an enemy's is our kill, ours a loss.
            let (mut kills, mut losses) = (Vec::new(), Vec::new());
            for d in &view.deaths {
                match view.place(d.place).map(|p| p.team == team) {
                    Some(true) => losses.push((d.at, d.time)),
                    Some(false) => kills.push((d.at, d.time)),
                    None => {}
                }
            }
            let picture = team::AttackPicture { mates: &mates, raiders: &raiders, enemies: &enemies, kills: &kills, losses: &losses, now };
            for (place, candidates, current) in &mut asked {
                let Some(feet) = view.place(*place).map(|p| p.feet) else {
                    continue;
                };
                let before = candidates.len();
                candidates.retain(|c| {
                    let Some(target) = container_at(c.target).filter(|_| team::attack(c.kind)) else {
                        return true;
                    };
                    if tuning.mods.push.is_some()
                        && matches!(
                            state.knowledge.push.role(*place),
                            Some(super::push::Role::Taker(pt)) if pt.play() == (c.kind, c.target)
                        )
                    {
                        let gate = rule.gate(team::local_confidence(&picture, *place, feet, target, &rule));
                        if gate != tuning::AttackGate::Open {
                            log::debug!(
                                "commander: team {team} bot {place} push taker exempted from mods.comeback {gate:?} on {:?} at {now} ms",
                                c.target
                            );
                        }
                        return true;
                    }
                    let running = current.as_ref().is_some_and(|a| a.kind == c.kind && a.target == c.target);
                    match rule.gate(team::local_confidence(&picture, *place, feet, target, &rule)) {
                        tuning::AttackGate::Open => true,
                        tuning::AttackGate::NoStart => running,
                        tuning::AttackGate::Drop => false,
                    }
                });
                team::comeback_counts::add(team::comeback_counts::Count::AttacksHeldBack, (before - candidates.len()) as u64);
            }
        }
        // [fix-team push] Active Push takers/escorts preempt non-alarm holds (while staying below Survival and Rank::Alarm).
        if tuning.mods.push.is_some() {
            for (place, candidates, current) in &mut asked {
                let Some(role) = state.knowledge.push.role(*place) else {
                    continue;
                };
                let is_actor = view.place(*place).is_some_and(|me| view.objective().is_actor(me));
                let mut commit = commits.iter().find(|(p, _)| p == place).map_or(team::Commit::Free, |&(_, c)| c);
                if apply_push_preemption(role, candidates, current.as_ref(), &mut commit, is_actor) {
                    commits.retain(|(p, _)| p != place);
                    log::debug!(
                        "commander: team {team} bot {place} push {role:?} preempts non-alarm hold at {now} ms"
                    );
                }
            }
        }
        // Coordinated TDM strike (`tdm.strike`): recruited strikers preempt passive holds while staying below Survival/Alarm.
        if tuning.tdm.strike.is_some() {
            for (place, candidates, current) in &mut asked {
                let Some(role) = state.knowledge.tdm_strike.role(*place) else {
                    continue;
                };
                let is_actor = view.place(*place).is_some_and(|me| view.objective().is_actor(me));
                let mut commit = commits.iter().find(|(p, _)| p == place).map_or(team::Commit::Free, |&(_, c)| c);
                if apply_tdm_strike_preemption(role, candidates, current.as_ref(), &mut commit, is_actor) {
                    commits.retain(|(p, _)| p != place);
                    log::debug!(
                        "commander: team {team} bot {place} tdm_strike {role:?} preempts passive hold at {now} ms"
                    );
                }
            }
        }
        // Trailing idle-hold support pivots: let the chosen `Trade` cover candidate beat the quiet hold without MARGIN deadlock.
        if !idle_hold_pivots.is_empty() {
            for (place, candidates, current) in &mut asked {
                let Some(&(_, mate)) = idle_hold_pivots.iter().find(|&&(bot_place, _)| bot_place == *place) else {
                    continue;
                };
                let has_support = candidates
                    .iter()
                    .any(|c| c.kind == plays::PlayKind::Trade && c.target == plays::TargetRef::Place(mate));
                if has_support && current.as_ref().is_some_and(|a| group::pivotable_hold(a.kind)) {
                    commits.retain(|(p, _)| p != place);
                    for c in candidates.iter_mut() {
                        if group::pivotable_hold(c.kind) {
                            c.rank = plays::Rank::Roam;
                        }
                    }
                }
            }
        }
        let asking = asked
            .iter()
            .map(|(place, candidates, current)| Asking {
                place: *place,
                candidates: candidates.clone(),
                current: current.as_ref(),
                commit: commits.iter().find(|(p, _)| p == place).map_or(team::Commit::Free, |&(_, c)| c),
            })
            .collect();
        let gap = state.signals.score_gap;
        // [pockets] Bots given up in a pocket (`escape.rs`) let their slots go.
        let given_up: Vec<Place> = asked
            .iter()
            .map(|&(place, _, _)| place)
            .filter(|&place| tactics.escapes.trapped(place).is_some_and(|t| t.gave_up))
            .collect();
        // [gang-up] The trade partners of the team's bots (not counted as a second bot on one enemy).
        let partners: Vec<(Place, Place)> = asked
            .iter()
            .filter_map(|&(place, _, _)| self.bots.get(place)?.as_ref()?.partner.map(|partner| (place, partner)))
            .collect();
        // Trailing focus targets for `gang_up`: active `HeldLine` (`kills >= 2`) shooters and marked top enemy.
        let mut focus: Vec<Place> = state
            .knowledge
            .threat
            .held
            .iter()
            .filter(|l| l.kills >= 2)
            .map(|l| l.shooter)
            .collect();
        let top_rule = plays::pair_up::TopRule::of(|name| tuning.number(plays::PlayKind::PairUp, name));
        if let Some(top) = top_rule.top(
            view.places
                .iter()
                .filter(|p| p.present && p.team != team)
                .map(|p| (p.place, p.kills, p.streak)),
        ) {
            focus.push(top);
        }
        focus.sort_unstable();
        focus.dedup();
        let gang = tuning
            .threat
            .gang_rule()
            .map(|rule| team::GangUp { rule, partners: &partners, focus: &focus, tally: &tactics.gang_tally });
        for decision in team::assign_trapped(
            asking,
            now,
            gap,
            &given_up,
            &shaky,
            team::Pass { gang: gang.as_ref(), held_in_pass: true },
        ) {
            let Some(me) = view.place(decision.place) else {
                continue;
            };
            let Some(Some(bot)) = self.bots.get_mut(decision.place) else {
                continue;
            };
            // [PL2] The match-end line's counts.
            self.teams[usize::from(team)].features.threat.play_counts.add(&decision, bot.assignment.as_ref(), now);
            let team::Decision { place, assignment, changed, ranked, .. } = decision;
            // [fix-team 2] A held play an interrupter took is suspended; a suspension lasts while the bot's play is the
            // interrupter's, and ends with the play resumed or another taken. Check `was_held` from `commits` rather than
            // `team::held_kind` so all `Commit::Held` plays (including `tdm_strike` and `pincer`) suspend cleanly.
            let was_held = commits.iter().any(|&(p, c)| p == place && c == team::Commit::Held);
            update_suspended(
                &mut self.teams[usize::from(team)].suspended,
                place,
                &assignment,
                changed,
                was_held,
                bot.assignment.as_ref(),
                now,
            );
            if !changed {
                bot.assignment = Some(assignment);
                continue;
            }
            #[cfg(test)]
            if given_up.contains(&place)
                && bot.assignment.as_ref().is_some_and(|a| a.slot.is_some())
            {
                escape::counts::handed();
            }
            #[cfg(test)]
            if let Some(old) = bot.assignment.as_ref() {
                let incumbent = asked
                    .iter()
                    .find(|(p, _, _)| *p == place)
                    .and_then(|(_, c, _)| c.iter().find(|c| c.kind == old.kind && c.target == old.target))
                    .map(|c| (c.rank, c.score.get()));
                let dist = match bot.intent.go {
                    Go::To { at, .. } => Some(me.feet.distance_xz(at)),
                    _ => None,
                };
                super::hold_trace::switched(
                    old.kind,
                    old.target,
                    now.saturating_sub(old.since),
                    incumbent,
                    assignment.kind,
                    asked
                        .iter()
                        .find(|(p, _, _)| *p == place)
                        .and_then(|(_, c, _)| {
                            c.iter().find(|c| c.kind == assignment.kind && c.target == assignment.target)
                        })
                        .map(|c| c.rank),
                    assignment.score,
                    assignment.reason,
                    dist,
                );
            }
            // The new play starts.
            bot.give_way(assignment.kind, now);
            // (Per start: a claim made by an earlier start of this pass is seen by the next.)
            let state = &self.teams[usize::from(team)];
            let no_way = team_no_way(bot, &state.features.stuck.no_way_to, now);
            let shut_landings: Vec<super::stuck::Shut> = bot.stuck.shut_landings(now).collect();
            let cx = Ctx {
                now,
                view,
                me,
                bot: BotFacts {
                    personality: bot.personality(&tuning),
                    skill: bot.skill,
                    weapon: bot.weapon(&self.features.weapons, &tuning),
                    weapons: &self.features.weapons,
                    side: bot.side,
                    current: Some((assignment.kind, assignment.target, now)),
                    last_ran: &bot.last_ran,
                    partner: bot.partner,
                    paired: bot.paired,
                    medkits_used: bot.features.stock.medkits_used,
                    pantry: &bot.features.stock.pantry,
                    pools: bot.features.stock.pools,
                    zone_armour: &bot.features.crossing.armour,
                    no_way_to: &no_way,
                    no_way: bot.no_way,
                    set_aside: &bot.features.memory.set_aside,
                    failed_stands: &bot.features.memory.failed_stands,
                    world_feet: bot.world_feet,
                    use_pressed: bot.use_pressed,
                    dry: bot.reflex.dry(),
                    hit: bot.reflex.last_hit(),
                    ammo: bot.ammo(),
                    crossing: walks_crossing(bot),
                    held_choke: bot.held_choke,
                    in_take: None,
                    shut_landings: &shut_landings,
                },
                memory: &bot.memory,
                team: &state.knowledge,
                sig: &state.signals,
                mods: &state.mods,
                tactics,
                tuning: &tuning,
                memo: &self.memo,
                lines: Default::default(),
                offers: Default::default(),
            };
            let mut rng = bot.rng.clone();
            let running = plays::start(
                assignment.kind,
                assignment.target,
                assignment.slot,
                &cx,
                &mut rng,
            );
            // A Crossfire on an enemy's last known place keeps the place
            // when the memory forgets him.
            let held_choke = match (assignment.kind, assignment.target) {
                (plays::PlayKind::Crossfire, plays::TargetRef::Place(who)) => {
                    cx.point_of(assignment.target).map(|at| (who, at, now))
                }
                _ => None,
            };
            bot.rng = rng;
            // [owner-5] The log's lines the play's start wrote.
            super::nav_log::Lines::write(cx.lines.take(), &mut bot.nav_log, now);
            bot.note(
                notes,
                now,
                format!(
                    "takes {:?} {:?} (score {:.2}: {})",
                    assignment.kind, assignment.target, assignment.score, assignment.reason
                ),
            );
            // [threat.concede] A play taken whose target lies in a conceded area: the objective's (its cost, item 13) or
            // another (a fight or roam play is refused there; what remains is the bot's own or an alarm).
            if tuning.threat.concede.is_some()
                && cx.point_of(assignment.target).is_some_and(|to| state.knowledge.threat.conceded_at(to).is_some())
            {
                let rank = plays::default_tuning(assignment.kind).rank;
                let tally = if rank == plays::Rank::Objective { super::concede::Tally::TakenObjective } else { super::concede::Tally::TakenOther };
                super::concede::tally(team, tally);
            }
            if self.trace.enabled() {
                let left = asked
                    .iter()
                    .find(|(p, _, _)| *p == place)
                    .and_then(|(_, _, was)| was.clone());
                let json = |c: &plays::Candidate| {
                    serde_json::json!({
                        "play": format!("{:?}", c.kind),
                        "target": format!("{:?}", c.target),
                        "rank": format!("{:?}", c.rank),
                        "score": c.score.get(),
                        "parts": c.why.parts.iter()
                            .map(|(i, v, s)| serde_json::json!([format!("{i:?}"), v, s]))
                            .collect::<Vec<_>>(),
                    })
                };
                // The play it leaves: its candidate now (null when it is
                // none), so a trace says why it was left.
                let left = left.map(|was| {
                    let now_as = ranked
                        .iter()
                        .find(|c| c.kind == was.kind && c.target == was.target)
                        .map(json);
                    serde_json::json!({
                        "play": format!("{:?}", was.kind),
                        "since": was.since,
                        "candidate": now_as,
                    })
                });
                let top: Vec<serde_json::Value> = ranked.iter().take(5).map(json).collect();
                // [TR2] Why the play before ended: the commander's word on a play it replaced, else the play's own end or the
                // bot's new life.
                let was = asked.iter().find(|(p, _, _)| *p == place).and_then(|(_, _, was)| was.as_ref());
                let ended = PlayEnded::of(
                    was.map(|was| {
                        let find = |kind, target| ranked.iter().find(|c| c.kind == kind && c.target == target).map(|c| c.rank);
                        (find(was.kind, was.target), find(assignment.kind, assignment.target))
                    }),
                    assignment.reason,
                    &bot.last_ran,
                    me,
                );
                self.trace.line(serde_json::json!({
                    "t": now, "bot": place, "team": team,
                    "pos": me.feet.to_array(), "health": me.health,
                    "takes": format!("{:?}", assignment.kind),
                    "reason": assignment.reason,
                    "left": left,
                    "ended": ended.json(was.map(|was| was.kind), now),
                    "top": top,
                    "mods": [state.mods.aggression, state.mods.risk, state.mods.objective_urgency],
                    "skill": state.skill.skill,
                }));
            }
            bot.held_choke = held_choke;
            // The route a Roam run is drawn on is claimed at once, for the draws that follow (`roam.fresh_claims`).
            let claim = running.route_claim();
            bot.running = Some(running);
            bot.end_route(RouteEnd::NewAssignment, now);
            bot.assignment = Some(assignment);
            bot.plays_given = bot.plays_given.wrapping_add(1);
            // [stale intent] Its think is due at once: the poll's thinks run after the commander and before the ticks, so
            // its first drive tick on the new play goes for the new play's goal (`Bot::intent_is_current`).
            bot.next_think = bot.next_think.min(now);
            #[cfg(test)]
            super::intent_counts::count(super::intent_counts::GIVEN);
            let knowledge = &mut self.teams[usize::from(team)].knowledge;
            match (claim, bot.side) {
                (Some((route, drawn)), Some(side)) => {
                    knowledge.claim_route(place, side, route, drawn, now);
                    // For the log: which path drew the route, the start countdown's opening pass or the commander's pass in play.
                    let how = if self.opening_pass { "opening pass in the countdown" } else { "fresh claim in play" };
                    bot.note(notes, now, format!("draws route {route} of side {side} ({how})"));
                }
                _ => knowledge.release_route(place),
            }
        }
        // Why known batteries left a bot's Collect candidates, when it
        // changed (`collect::note_take_blocks`).
        let knowledge = &mut self.teams[usize::from(team)].knowledge;
        for (place, blocks) in blocks {
            for text in plays::collect::note_take_blocks(knowledge, place, &blocks) {
                notes.push(Note::decision(place, now, text));
            }
        }
    }
}

/// A team learns its bot's goals with no way lately (`Bot::no_way_to`,
/// kept [`NO_WAY_KEEP_MS`] from the proof): each is left by the team
/// [`TEAM_NO_WAY_KEEP_MS`] from its latest proof.
pub(super) fn learn_no_way(team: &mut Vec<(Vec3, u32)>, own: &[(Vec3, u32)], now: u32) {
    for &(goal, until) in own {
        let until = until - NO_WAY_KEEP_MS.min(until) + TEAM_NO_WAY_KEEP_MS;
        if now >= until {
            continue;
        }
        match team
            .iter_mut()
            .find(|(old, _)| old.distance_xz(goal) <= REPLAN_MOVED_M)
        {
            Some(old) => old.1 = old.1.max(until),
            None => team.push((goal, until)),
        }
    }
}

/// A bot's goals with no way lately and its team's
/// ([`TEAM_NO_WAY_KEEP_MS`]), for the commander's choice.
/// What the plays read of `bot` at a commander pass (`me` its place now, `no_way` [`team_no_way`]): its running play and
/// route as they stand. The play pass asks its candidates with it, and [fix-team 1] the job staffing a mate's spot.
fn bot_facts<'a>(
    bot: &'a Bot,
    _me: &view::PlaceView,
    _tactics: &Tactics,
    tuning: &'a Tuning,
    weapons: &'a [Option<reflex::WeaponKind>],
    no_way: &'a [(Vec3, u32)],
    shut_landings: &'a [super::stuck::Shut],
) -> BotFacts<'a> {
    let in_take = bot
        .running
        .as_ref()
        .is_some_and(plays::Running::in_take)
        .then(|| bot.assignment.as_ref().map(|a| a.target))
        .flatten();
    BotFacts {
        personality: bot.personality(tuning),
        skill: bot.skill,
        weapon: bot.weapon(weapons, tuning),
        weapons,
        side: bot.side,
        current: bot.assignment.as_ref().map(|a| (a.kind, a.target, a.since)),
        last_ran: &bot.last_ran,
        partner: bot.partner,
        paired: bot.paired,
        medkits_used: bot.features.stock.medkits_used,
        pantry: &bot.features.stock.pantry,
        pools: bot.features.stock.pools,
        zone_armour: &bot.features.crossing.armour,
        no_way_to: no_way,
        no_way: bot.no_way,
        set_aside: &bot.features.memory.set_aside,
        failed_stands: &bot.features.memory.failed_stands,
        world_feet: bot.world_feet,
        use_pressed: bot.use_pressed,
        dry: bot.reflex.dry(),
        hit: bot.reflex.last_hit(),
        ammo: bot.ammo(),
        crossing: walks_crossing(bot),
        held_choke: bot.held_choke,
        in_take,
        shut_landings,
    }
}

/// [TR2] Why the play a bot left ended, for the trace's `takes` record (`ended`): the record's `reason` says why the new
/// play was taken, and `left` held only the play replaced (null after the play's own end or a death).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlayEnded {
    /// The play ended itself (`Bot::end_play`) at this time in this life: the latest play of the bot's `last_ran` since its
    /// spawn.
    OwnEnd { play: plays::PlayKind, at: u32 },
    /// A play of the running play's band beat it by the margin (`team::MARGIN_REASON`).
    Margin,
    /// The running play was no longer among the bot's candidates.
    Dropped,
    /// The running play was not kept (`team::RAN_OUT_REASON`) and the new play's band is higher than its candidate's.
    HigherBand,
    /// The running play was not kept (`team::RAN_OUT_REASON`) while its candidate's band is as high as the new play's: the
    /// candidate was not free (its slot given to another bot this pass) or its band was lowered by the plays given so far.
    NotFree,
    /// A named interrupter suspended the held play (`team::INTERRUPT_REASON`).
    Interrupt,
    /// The interrupter is over and the suspended play is taken back (`team::RESUME_REASON`): the interrupter is left.
    Resumed,
    /// A play replaced for a reason not listed here (the record's `reason` has it).
    Other,
    /// No play since the bot's spawn: a new life after a death.
    Death,
    /// No play since the bot's spawn and no death yet: the match's first play.
    Start,
}

impl PlayEnded {
    /// From the play replaced, if any (`ranks`: its candidate's band at this pass, none when it is no candidate, and the new
    /// play's); the new play's `reason`; the bot's `last_ran` and its place `me`.
    pub(super) fn of(
        ranks: Option<(Option<plays::Rank>, Option<plays::Rank>)>,
        reason: &str,
        last_ran: &[(plays::PlayKind, u32)],
        me: &PlaceView,
    ) -> PlayEnded {
        match ranks {
            Some(_) if reason == team::INTERRUPT_REASON => PlayEnded::Interrupt,
            Some(_) if reason == team::RESUME_REASON => PlayEnded::Resumed,
            Some(_) if reason == team::MARGIN_REASON => PlayEnded::Margin,
            Some((None, _)) => PlayEnded::Dropped,
            Some((Some(left), Some(taken))) if reason == team::RAN_OUT_REASON && taken > left => PlayEnded::HigherBand,
            Some(_) if reason == team::RAN_OUT_REASON => PlayEnded::NotFree,
            Some(_) => PlayEnded::Other,
            None => match last_ran.iter().filter(|&&(_, at)| at >= me.spawned).max_by_key(|&&(_, at)| at) {
                Some(&(play, at)) => PlayEnded::OwnEnd { play, at },
                None if me.deaths > 0 => PlayEnded::Death,
                None => PlayEnded::Start,
            },
        }
    }

    /// The record's field: `why`, the play that ended (`was`, the play replaced, or the one that ended itself) and how long
    /// before `now` it ended (ms; 0: at this pass).
    pub(super) fn json(self, was: Option<plays::PlayKind>, now: u32) -> serde_json::Value {
        let why = match self {
            PlayEnded::OwnEnd { .. } => "own_end",
            PlayEnded::Margin => "margin",
            PlayEnded::Dropped => "dropped",
            PlayEnded::HigherBand => "higher_band",
            PlayEnded::NotFree => "not_free",
            PlayEnded::Interrupt => "interrupt",
            PlayEnded::Resumed => "resumed",
            PlayEnded::Other => "other",
            PlayEnded::Death => "death",
            PlayEnded::Start => "start",
        };
        let (play, at) = match self {
            PlayEnded::OwnEnd { play, at } => (Some(play), Some(at)),
            PlayEnded::Death | PlayEnded::Start => (None, None),
            _ => (was, Some(now)),
        };
        serde_json::json!({
            "why": why,
            "play": play.map(|p| format!("{p:?}")),
            "ms_ago": at.map(|at| now.saturating_sub(at)),
        })
    }
}

/// The bot's own no-way goals ([bot traps] with those on its cool-down, `unreachable.rs`) and its team's.
pub(super) fn team_no_way(bot: &Bot, team: &[(Vec3, u32)], now: u32) -> Vec<(Vec3, u32)> {
    bot.no_way_to.iter().copied().chain(bot.unreachable.no_way_view(now)).chain(team.iter().copied()).collect()
}

/// [fix-team push, second taker] The escape of a carrier at `from` to our container `home` (`push::Escape::of`): its way the
/// side's route (`Tactics::route`, Intercept's own), else the straight way times Intercept's `path_factor`, its points every
/// Intercept's `meet_step_m`; the known enemies `known`; the held lines `held` whose lanes cover a point of it. The speeds are
/// the game data's: a carrier walks (it cannot sprint: Intercept's `carrier_speed` note, 0x2DBF9B -> 0x397C20), at the body's
/// forward walk; a man after it sprints (`kin::Kinematics::default()`, F5).
#[allow(clippy::too_many_arguments)]
fn push_escape(
    tactics: &Tactics,
    memo: &plays::memo::Memo,
    tuning: &Tuning,
    now: u32,
    side: Option<i32>,
    from: Vec3,
    home: Vec3,
    known: &[(Place, Vec3)],
    held: &[threat::HeldLine],
) -> super::push::Escape {
    use super::path::RouteHeight;
    let num = |name| tuning.number(plays::PlayKind::Intercept, name);
    let step = num("meet_step_m").max(0.5);
    let along = |length: f32, at: &dyn Fn(f32) -> Vec3| -> Vec<(f32, Vec3)> {
        let n = (length / step).ceil() as usize;
        (0..=n).map(|i| (i as f32 * step).min(length)).map(|s| (s, at(s))).collect()
    };
    let (way, way_m) = match memo.route(tactics, from, home, now, side) {
        Some(route) => {
            let length = route.length();
            (along(length, &|s| route.at(s, RouteHeight::Floor)), length)
        }
        None => {
            let (straight, factor) = (from.distance_xz(home), num("path_factor"));
            let way = along(straight, &|s| if straight > 0.0 { from + (home - from) * (s / straight) } else { from });
            (way.into_iter().map(|(s, q)| (s * factor, q)).collect::<Vec<_>>(), straight * factor)
        }
    };
    let covering: Vec<Place> =
        held.iter().filter(|line| way.iter().any(|&(_, q)| line.covers(q))).map(|line| line.shooter).collect();
    let kin = super::kin::Kinematics::default();
    super::push::Escape::of(&way, way_m, known, &covering, kin.walk[0], kin.sprint)
}

fn bot_archetype(bot: &Bot, tuning: &Tuning) -> Option<survarium::v026g::loadouts::BotRole> {
    use survarium::v026g::loadouts::BotRole;
    bot.role.or_else(|| {
        let name = bot.personality(tuning).name.as_str();
        BotRole::ALL.into_iter().find(|r| r.name() == name)
    })
}

/// [fix-team push] How a push member's running play `a` is held (`team::Commit`), if it is its push play: the taker's take
/// [`team::Commit::Held`], an escort's cover of the taker [`team::Commit::Held`] during `Push::Commit` (anti-shatter) or
/// [`team::Commit::Band`] during `Push::Gather`; a member escorting our carrier home runs Escort's own plays, none.
fn push_commit(committed: bool, role: super::push::Role, a: &Assignment) -> Option<team::Commit> {
    use super::push::Role;
    match role {
        Role::Taker(target) => ((a.kind, a.target) == target.play()).then_some(team::Commit::Held),
        Role::Escort { taker } => {
            (a.kind == plays::PlayKind::CoverHuman && a.target == plays::TargetRef::Place(taker))
                .then_some(if committed { team::Commit::Held } else { team::Commit::Band })
        }
        Role::Home { .. } => None,
    }
}

/// For a bot assigned as an active Push `Taker` or `Escort`, elevate its Push candidate above
/// speculative/non-alarm plays and clear non-alarm holds while keeping `Survival` (`Heal` /
/// `Retreat`), `Rank::Alarm`, `Commit::ZoneWalk`, `Commit::Finish`, carriers, and active `Breach`
/// untouched. Returns `true` when non-alarm holds were preempted to switch into the Push play.
fn apply_push_preemption(
    role: super::push::Role,
    candidates: &mut [plays::Candidate],
    current: Option<&Assignment>,
    commit: &mut team::Commit,
    is_actor: bool,
) -> bool {
    let push_play = match role {
        super::push::Role::Taker(target) => target.play(),
        super::push::Role::Escort { taker } => (plays::PlayKind::CoverHuman, plays::TargetRef::Place(taker)),
        super::push::Role::Home { .. } => return false,
    };
    let protected = is_actor
        || matches!(commit, team::Commit::ZoneWalk | team::Commit::Finish)
        || current.is_some_and(|a| {
            matches!(
                a.kind,
                plays::PlayKind::Breach | plays::PlayKind::Heal | plays::PlayKind::Retreat
            )
        });
    if protected {
        return false;
    }
    let current_is_alarm = current.is_some_and(|a| {
        candidates
            .iter()
            .any(|c| c.kind == a.kind && c.target == a.target && c.rank == plays::Rank::Alarm)
    });
    if current_is_alarm {
        return false;
    }
    let mut has_push = false;
    for c in candidates.iter_mut() {
        if (c.kind, c.target) == push_play {
            c.rank = c.rank.max(plays::Rank::Objective);
            c.score = super::curve::Score::new(c.score.get().max(0.60));
            has_push = true;
        }
    }
    if !has_push {
        return false;
    }
    if current.is_some_and(|a| (a.kind, a.target) == push_play) {
        return false;
    }
    *commit = team::Commit::Free;
    for c in candidates.iter_mut() {
        if (c.kind, c.target) != push_play
            && c.rank < plays::Rank::Alarm
            && !matches!(c.kind, plays::PlayKind::Heal | plays::PlayKind::Retreat)
        {
            c.rank = plays::Rank::Roam;
        }
    }
    true
}

/// Whether `at` is a strictly valid, reachable staging spot for a TDM strike gather.
fn valid_strike_gather(
    tactics: &Tactics,
    at: Vec3,
    from_node: Option<mapdata::NodeId>,
    side: Option<i32>,
    now: u32,
) -> bool {
    tactics.fine_goal(at, now, side)
        && !tactics.in_spawn_area(at, None)
        && tactics.world.grid.locate(at, 2.0).is_some_and(|node| {
            tactics.walkable(node)
                && from_node.is_none_or(|from| {
                    tactics.reach(from, side, false).way(node) != tactics::WayTo::Never
                })
        })
}

/// Safe cover spot out of sight of `target_at` (`16..=32 m`, falling back to `20..=42 m`) where
/// TDM strikers assemble before committing, chosen nearest to `centroid` (if known).
fn strike_gather_spot(
    tactics: &Tactics,
    target_at: Vec3,
    centroid: Option<Vec3>,
    side: Option<i32>,
    now: u32,
    rng: &mut Rng,
) -> Option<Vec3> {
    let anchor = centroid.unwrap_or(target_at);
    let from_node = centroid
        .and_then(|c| tactics.world.grid.locate(c, 2.0))
        .or_else(|| {
            tactics
                .world
                .map
                .spawns
                .iter()
                .filter(|s| Some(s.team) == side)
                .find_map(|s| tactics.world.grid.locate(s.position, 2.0))
        });
    for (lo, hi) in [(16.0_f32, 32.0_f32), (20.0, 42.0)] {
        let query = tactics::SpotQuery {
            out_of_fire_of: Some(target_at),
            side,
            samples: 32,
            ..tactics::SpotQuery::ring(target_at, lo, hi)
        };
        let spot = tactics
            .spots(&query, now, 12, rng)
            .into_iter()
            .map(|s| s.at)
            .filter(|&at| valid_strike_gather(tactics, at, from_node, side, now))
            .min_by(|a, b| a.distance_xz(anchor).total_cmp(&b.distance_xz(anchor)));
        if spot.is_some() {
            return spot;
        }
    }
    None
}

/// Lazily computes gather spots for idle TDM strike targets, stopping after `2` valid targets.
fn collect_idle_strike_targets(
    raw_targets: Vec<super::tdm_strike::StrikeTarget>,
    mut find_gather: impl FnMut(&super::tdm_strike::StrikeTarget) -> Option<Vec3>,
) -> Vec<(super::tdm_strike::StrikeTarget, Vec3)> {
    raw_targets
        .into_iter()
        .filter_map(|target| {
            let gather_at = find_gather(&target)?;
            Some((target, gather_at))
        })
        .take(2)
        .collect()
}

/// Whether the team's bot `b` may be recruited by its TDM strike (`tdm_strike::Member::free`): not in a fight, a zone walk or
/// take, a Breach (`breaches`) or a Flank job's role (`jobs`).
fn strike_free(b: &Bot, breaches: &[breach::Breach], jobs: &[threat::Job], now: u32) -> bool {
    let in_fight = b.reflex.target().is_some() || b.fight_hit_ms.is_some_and(|at| now < at.saturating_add(breach::IN_FIGHT_MS));
    let zone_walk = b.zone_walk.is_some() || b.running.as_ref().is_some_and(plays::Running::in_zone_take);
    let in_breach = b.assignment.as_ref().is_some_and(|a| a.kind == plays::PlayKind::Breach) || breach::role_in(breaches, b.place).is_some();
    // [PL3] A bot holding a Flank job's role is not the strike's: the strike's preemption would take it off its job's play
    // (7ddf8190: the Flanker of spot 47, given the role at 421,156 ms, was gathered by a strike at 425,717 ms and let it go).
    let in_job = jobs.iter().any(|j| j.role_of(b.place).is_some());
    !in_fight && !zone_walk && !in_breach && !in_job
}

/// Why the team's bot `b` may take no Flank job or Breach role now (`threat::Mate::busy`); `None`: free. `actor`: it carries
/// a battery ([`objective::ObjectiveMap::is_actor`]); `health`: its body's; `playing`: it runs the job play of a role it
/// holds; `strike`: the team's TDM strike. Carrying, dry or on a zone walk, no bot is free; a bot on its job's play is free
/// otherwise; one not on it is not while on Retreat, in a strike role, on another held play or at low health.
fn job_busy(b: &Bot, actor: bool, health: f32, playing: bool, strike: &super::tdm_strike::TdmStrike, now: u32) -> Option<threat::Busy> {
    use super::threat::Busy;
    let running = b.assignment.as_ref().filter(|_| !playing);
    if actor {
        Some(Busy::Carrier)
    } else if b.reflex.dry() {
        Some(Busy::Dry)
    } else if b.zone_walk.is_some() {
        Some(Busy::ZoneWalk)
    } else if playing {
        None
    } else if running.is_some_and(|a| a.kind == plays::PlayKind::Retreat) {
        // [PL3] A Retreat is a survival play: no job play outranks it, so its bot does not come (7ddf8190, crosser 1).
        Some(Busy::Retreat)
    } else if strike.role(b.place).is_some() {
        // [PL3] The strike holds its members on its own play (`apply_tdm_strike_preemption`).
        Some(Busy::Strike)
    } else if running.is_some_and(|a| super::team::held(a.kind, a.target, a.since, now))
        || (running.is_some() && b.features.lane.pincer().is_some_and(|pc| pc.phase != super::pincer::Phase::In))
    {
        // Locked into a non-job `Commit::Held` play (Collect, Raid, LateDenial, CoverHuman, a pincer under way).
        Some(Busy::HeldPlay)
    } else if health <= 0.4 {
        // Below the job health gate.
        Some(Busy::LowHealth)
    } else {
        None
    }
}

/// For a bot recruited into an active `TdmStrike` (`Gather` or `Commit`), let its strike play
/// preempt passive/non-alarm holds while keeping `Survival` (`Heal`/`Retreat`), `Rank::Alarm`,
/// `Commit::ZoneWalk`, `Commit::Finish`, actors, and active `Breach` untouched.
fn apply_tdm_strike_preemption(
    role: super::tdm_strike::Role,
    candidates: &mut [plays::Candidate],
    current: Option<&Assignment>,
    commit: &mut team::Commit,
    is_actor: bool,
) -> bool {
    let strike_play = role.play();
    let protected = is_actor
        || matches!(commit, team::Commit::ZoneWalk | team::Commit::Finish)
        || current.is_some_and(|a| {
            matches!(
                a.kind,
                plays::PlayKind::Breach | plays::PlayKind::Heal | plays::PlayKind::Retreat
            )
        });
    if protected {
        return false;
    }
    let current_is_alarm = current.is_some_and(|a| {
        candidates
            .iter()
            .any(|c| c.kind == a.kind && c.target == a.target && c.rank == plays::Rank::Alarm)
    });
    if current_is_alarm {
        return false;
    }
    if !candidates.iter().any(|c| (c.kind, c.target) == strike_play) {
        return false;
    }
    if current.is_some_and(|a| (a.kind, a.target) == strike_play) {
        return false;
    }
    *commit = team::Commit::Free;
    for c in candidates.iter_mut() {
        if (c.kind, c.target) != strike_play
            && c.rank < plays::Rank::Alarm
            && !matches!(c.kind, plays::PlayKind::Heal | plays::PlayKind::Retreat)
        {
            c.rank = plays::Rank::Roam;
        }
    }
    true
}

/// Max age of a team-sensed enemy track (`Track::own`) for a Push::Commit frag execute, ms.
const PUSH_FRAG_SENSED_MS: u32 = 10_000;
/// Defender distance from `push.target().at()` to trigger a Push::Commit frag execute, m.
const PUSH_FRAG_TARGET_M: f32 = 15.0;
/// Duration of the `throw_first` window granted to one Push escort on `Gather -> Commit`, ms.
const PUSH_FRAG_WINDOW_MS: u32 = 6_000;

/// Whether a zone within `radius_m` of `at` is currently in a post-frag flush window (`flushed_zones`
/// or an active `HeldLine` flush window).
fn target_flushed_for(knowledge: &TeamKnowledge, at: Vec3, radius_m: f32, now: u32) -> bool {
    knowledge.zone_flushed(at, now, radius_m)
        || knowledge
            .threat
            .held
            .iter()
            .any(|l| l.at.distance_xz(at) <= radius_m && l.is_flushed(now))
}

/// Updates team suspension state when an assignment finishes, changes, or interrupts a `Commit::Held` play.
fn update_suspended(
    suspended: &mut Vec<team::Suspended>,
    place: Place,
    assignment: &Assignment,
    changed: bool,
    was_held: bool,
    old: Option<&Assignment>,
    now: u32,
) {
    if assignment.reason != team::INTERRUPT_REASON {
        suspended.retain(|s| s.place != place);
    } else if changed
        && !suspended.iter().any(|s| s.place == place)
        && let Some(old) = old.filter(|_| was_held)
    {
        suspended.push(team::Suspended { place, kind: old.kind, target: old.target, at: now });
    }
}

/// Collects latest fair team-sensed defender positions (`Track::own` within [`PUSH_FRAG_SENSED_MS`])
/// within [`PUSH_FRAG_TARGET_M`] of `target_at`.
fn sensed_defenders_near(bots: &[Option<Bot>], team: u8, target_at: Vec3, now: u32) -> Vec<Vec3> {
    let mut defenders: Vec<(Place, Vec3, u32)> = Vec::new();
    for bot in bots.iter().flatten().filter(|b| b.team == team) {
        for t in bot.memory.tracks() {
            let Some((at, sensed)) = t.own else {
                continue;
            };
            if now.saturating_sub(sensed) > PUSH_FRAG_SENSED_MS {
                continue;
            }
            match defenders.iter_mut().find(|d| d.0 == t.who) {
                Some(d) if d.2 < sensed => *d = (t.who, at, sensed),
                Some(_) => {}
                None => defenders.push((t.who, at, sensed)),
            }
        }
    }
    defenders
        .into_iter()
        .filter(|&(_, at, _)| at.distance_xz(target_at) <= PUSH_FRAG_TARGET_M)
        .map(|(_, at, _)| at)
        .collect()
}

/// Token gate: true when any bot in the squad token already owns an active or recent frag execute,
/// preventing 2-3 teammates from wasting frags on the same corner.
fn token_frag_active(
    bots: &[Option<Bot>],
    team: u8,
    mut in_token: impl FnMut(Place) -> bool,
    now: u32,
    recent_ms: u32,
) -> bool {
    bots.iter()
        .flatten()
        .any(|b| b.team == team && in_token(b.place) && b.reflex.has_active_frag_execute(now, recent_ms))
}

/// Whether `at` already lies within a teammate's active frag throw claim (`grenade_claim_m`).
fn zone_frag_claimed(knowledge: &TeamKnowledge, at: Vec3, combat: &super::tuning::CombatTuning, now: u32) -> bool {
    combat.grenade_claim_m > 0.0
        && knowledge
            .throws_of_others(usize::MAX, now, combat.grenade_claim_ms)
            .any(|c| c.at.distance_xz(at) < combat.grenade_claim_m)
}

/// Picks the best eligible squad thrower among `candidates` (excluding `exclude`) who can reach one
/// of `defenders` within `combat.grenade_m`, returning `(place, skill, defender_at)`.
#[allow(clippy::too_many_arguments)]
fn pick_eligible_squad_thrower(
    bots: &[Option<Bot>],
    view: &MatchView,
    team: u8,
    candidates: &[Place],
    exclude: Option<Place>,
    defenders: &[Vec3],
    target_at: Vec3,
    prefer_after: Option<Place>,
    combat: &super::tuning::CombatTuning,
) -> Option<(Place, f32, Vec3)> {
    bots.iter()
        .flatten()
        .filter(|b| b.team == team && candidates.contains(&b.place) && Some(b.place) != exclude)
        .filter(|b| b.reflex.frags_left().is_none_or(|frags| frags > 0))
        .filter_map(|b| {
            let p = view.place(b.place).filter(|p| p.alive && p.carrying.is_none())?;
            let defender_at = defenders
                .iter()
                .copied()
                .filter(|&at| (combat.grenade_m.0..=combat.grenade_m.1).contains(&at.distance_xz(p.feet)))
                .min_by(|a, c| a.distance_xz(target_at).total_cmp(&c.distance_xz(target_at)))?;
            let unknown_kit = u8::from(b.reflex.frags_left().is_none());
            let single_frag = u8::from(b.reflex.frags_left().is_none_or(|f| f < 2));
            let defer_pinner = u8::from(prefer_after == Some(b.place));
            Some((
                (unknown_kit, defer_pinner, single_frag, p.feet.distance_xz(target_at), b.place),
                b.skill,
                defender_at,
            ))
        })
        .min_by(|(a, _, _), (b, _, _)| {
            a.0.cmp(&b.0)
                .then(a.1.cmp(&b.1))
                .then(a.2.cmp(&b.2))
                .then(a.3.total_cmp(&b.3))
                .then(a.4.cmp(&b.4))
        })
        .map(|(k, skill, at)| (k.4, skill, at))
}

/// Shared token-gated frag execute picker for `Push::Commit` and `TdmStrike::Commit`.
///
/// Always assigns at most one thrower when `!allow_second_high_skill`, when candidate throwers are
/// below full high-skill readiness (`< 0.75`), or when fewer than 2 distinct defenders (separated by
/// `>= combat.grenade_claim_m.max(4.0)`) are sensed near `target_at`. At `skill >= 0.75`
/// (`readiness >= 1.0`) on `Push::Commit` against 2+ distinct defenders, assigns up to 2 escorts to
/// separate defender spots.
#[allow(clippy::too_many_arguments)]
fn pick_squad_frag_throwers(
    bots: &mut [Option<Bot>],
    view: &MatchView,
    team: u8,
    candidates: &[Place],
    extra_token_member: Option<Place>,
    target_at: Vec3,
    prefer_after: Option<Place>,
    allow_second_high_skill: bool,
    knowledge: &TeamKnowledge,
    combat: &super::tuning::CombatTuning,
    now: u32,
) -> Vec<(Place, Vec3)> {
    if token_frag_active(
        bots,
        team,
        |p| candidates.contains(&p) || extra_token_member == Some(p),
        now,
        combat.grenade_claim_ms,
    ) {
        return Vec::new();
    }
    let near_target: Vec<Vec3> = sensed_defenders_near(bots, team, target_at, now)
        .into_iter()
        .filter(|&at| !zone_frag_claimed(knowledge, at, combat, now))
        .collect();
    if near_target.is_empty() {
        return Vec::new();
    }
    let Some((pick_1, skill_1, defender_1)) = pick_eligible_squad_thrower(
        bots,
        view,
        team,
        candidates,
        None,
        &near_target,
        target_at,
        prefer_after,
        combat,
    ) else {
        return Vec::new();
    };
    let until = now.saturating_add(PUSH_FRAG_WINDOW_MS);
    let Some(bot_1) = bots.iter_mut().flatten().find(|b| b.place == pick_1) else {
        return Vec::new();
    };
    bot_1.reflex.throw_first_at(defender_1, until);
    let mut picked = vec![(pick_1, defender_1)];

    if allow_second_high_skill && super::signals::high_skill_readiness(skill_1) >= 1.0 {
        let claim_sep = combat.grenade_claim_m.max(4.0);
        let distinct_defenders: Vec<Vec3> = near_target
            .iter()
            .copied()
            .filter(|&at| at.distance_xz(defender_1) >= claim_sep)
            .collect();
        if !distinct_defenders.is_empty()
            && let Some((pick_2, skill_2, defender_2)) = pick_eligible_squad_thrower(
                bots,
                view,
                team,
                candidates,
                Some(pick_1),
                &distinct_defenders,
                target_at,
                prefer_after,
                combat,
            )
            && super::signals::high_skill_readiness(skill_2) >= 1.0
            && let Some(bot_2) = bots.iter_mut().flatten().find(|b| b.place == pick_2)
        {
            bot_2.reflex.throw_first_at(defender_2, until);
            picked.push((pick_2, defender_2));
        }
    }
    picked
}

/// Assigns token-gated `throw_first_at(spot_at, until)` to the first eligible Breach crosser on
/// `Gather -> Go`: alive, not carrying, carrying a frag (preferring confirmed `frags_left() > 0`
/// and 2-frag carriers before unread kits), unless this Breach token or zone already owns an active
/// frag execute.
#[allow(clippy::too_many_arguments)]
fn assign_breach_throw_first(
    bots: &mut [Option<Bot>],
    view: &MatchView,
    holders: [Option<Place>; 3],
    spot_at: Vec3,
    knowledge: &TeamKnowledge,
    combat: &super::tuning::CombatTuning,
    now: u32,
    until: u32,
) -> Option<Place> {
    let team = holders
        .iter()
        .flatten()
        .find_map(|&place| bots.iter().flatten().find(|b| b.place == place).map(|b| b.team))?;
    if token_frag_active(bots, team, |p| holders.contains(&Some(p)), now, combat.grenade_claim_ms)
        || zone_frag_claimed(knowledge, spot_at, combat, now)
    {
        return None;
    }
    let crossers = &holders[..breach::CROSSERS];
    let pick = bots
        .iter()
        .flatten()
        .filter(|b| crossers.contains(&Some(b.place)))
        .filter(|b| view.place(b.place).is_some_and(|p| p.alive && p.carrying.is_none()))
        .filter(|b| b.reflex.frags_left().is_none_or(|frags| frags > 0))
        .min_by_key(|b| (u8::from(b.reflex.frags_left().is_none()), u8::from(b.reflex.frags_left().is_none_or(|f| f < 2)), b.place))
        .map(|b| b.place)?;
    let bot = bots.iter_mut().flatten().find(|b| b.place == pick)?;
    bot.reflex.throw_first_at(spot_at, until);
    Some(pick)
}

/// On `Push::Gather -> Push::Commit`, triggers token-gated `throw_first_at` for 1 Push escort
/// carrying a frag (up to 2 distinct-target escorts when `skill >= 0.75` and `>= 2` spaced
/// defenders are sensed) when team-sensed enemies (`Track::own` within [`PUSH_FRAG_SENSED_MS`])
/// are within [`PUSH_FRAG_TARGET_M`] of `target.at()` and within `combat.grenade_m` of each escort.
#[allow(clippy::too_many_arguments)]
fn trigger_push_commit_frag(
    bots: &mut [Option<Bot>],
    view: &MatchView,
    team: u8,
    target: super::push::Target,
    escorts: &[Place],
    taker: Option<Place>,
    knowledge: &TeamKnowledge,
    combat: &super::tuning::CombatTuning,
    now: u32,
) -> Option<Place> {
    let picked = pick_squad_frag_throwers(
        bots,
        view,
        team,
        escorts,
        taker,
        target.at(),
        None,
        true,
        knowledge,
        combat,
        now,
    );
    for &(pick, defender_at) in &picked {
        log::debug!(
            "team {team} at {now} ms: Push::Commit on {:?}: escort {pick} throws first at defender ({:.1}, {:.1}, {:.1})",
            target,
            defender_at.x,
            defender_at.y,
            defender_at.z
        );
    }
    picked.first().map(|&(pick, _)| pick)
}

/// On `TdmStrike::Gather -> TdmStrike::Commit`, triggers token-gated `throw_first_at` for ONE Strike
/// member carrying a frag when a team-sensed enemy (`Track::own` within [`PUSH_FRAG_SENSED_MS`])
/// is within [`PUSH_FRAG_TARGET_M`] of `target.at()` and within `combat.grenade_m` of that thrower,
/// preferring non-slot-0 flankers/support before slot 0 (`Pinner`).
#[allow(clippy::too_many_arguments)]
fn trigger_strike_commit_frag(
    bots: &mut [Option<Bot>],
    view: &MatchView,
    team: u8,
    target: super::tdm_strike::StrikeTarget,
    members: &[Place],
    knowledge: &TeamKnowledge,
    combat: &super::tuning::CombatTuning,
    now: u32,
) -> Option<Place> {
    let picked = pick_squad_frag_throwers(
        bots,
        view,
        team,
        members,
        None,
        target.at(),
        members.first().copied(),
        false,
        knowledge,
        combat,
        now,
    );
    let &(pick, defender_at) = picked.first()?;
    log::debug!(
        "team {team} at {now} ms: TdmStrike::Commit on {:?}: member {pick} throws first at defender ({:.1}, {:.1}, {:.1})",
        target,
        defender_at.x,
        defender_at.y,
        defender_at.z
    );
    Some(pick)
}

/// [unstick.dead_links] A commander tick's dead links for `team` (`Bots::commander`): the links its bots failed, for the match
/// (one failed `after` times, whichever bots, is shut to every search of the team's bots for the rest of the match, and the map's
/// list goes to the log), the links a world showed them up made again, and the match's shut links shared back to each of them.
/// [held link] Its own function so a walk test can poll it as the commander does, without the commander's plays.
#[allow(clippy::too_many_arguments)]
pub(super) fn dead_links_poll(
    dead: &mut super::dead_links::DeadLinks,
    bots: &mut [Option<Bot>],
    team: u8,
    grid: &mapdata::WalkGrid,
    tuning: &Tuning,
    level: u8,
    mode: Mode,
    now: u32,
    humans: &[(usize, u32, u32, Vec3)],
    notes: &mut Vec<Note>,
) {
    // [unstick.dead_links] The links its bots failed, for the match: one failed `after` times, whichever bots ([held link] a
    // walk by `after` different bots), is shut to every search of the team's bots for the rest of the match, and the map's list
    // goes to the log.
    let dead_tuning = tuning.unstick.dead_links.unwrap_or_default();
    // [held link] A walk the match failed or shut that a human's body crossed between two worlds is made again, and one crossed
    // before is never shut (`DeadLinks::humans_seen`): a walk humans take is never kept shut.
    for (place, newly) in dead.humans_seen(humans) {
        let text = format!(
            "link made on map {level} ({mode:?}): {} by human player {place} after {} failures by players {:?}{}; the map's dead links: {}",
            super::dead_links::ends(&newly.link),
            newly.failed_by.len(),
            newly.failed_by,
            newly.was_shut.map_or(String::new(), |at| format!(", shut at {at} ms: opened")),
            dead.list()
        );
        log::debug!("{text}");
        notes.push(Note::decision(usize::MAX, now, text));
    }
    let mut newly_shut: Vec<super::dead_links::FailedLink> = Vec::new();
    for bot in bots.iter_mut().flatten().filter(|b| b.team == team) {
        // [unstick.link_made] The links a world showed its bots up: a link known failed is made for the match (a shut
        // one opened), before the failures of this tick are heard.
        for made in bot.stuck.tell_made_links() {
            let Some(newly) = dead.made(now, bot.place, &made) else {
                continue;
            };
            let (from, to) = (newly.link.take_off, newly.link.landing);
            let text = format!(
                "link made on map {} ({:?}): {:?} ({:.1}, {:.1}, {:.1}) -> ({:.1}, {:.1}, {:.1}): a world showed player {} up it after {} failures by players {:?}{}{}; the map's dead links: {}",
                level,
                mode,
                newly.link.kind,
                from.x,
                from.y,
                from.z,
                to.x,
                to.y,
                to.z,
                bot.place,
                newly.failed_by.len(),
                newly.failed_by,
                newly.was_shut.map_or(String::new(), |at| format!(", shut at {at} ms: opened")),
                if newly.ledge_opened.is_empty() {
                    String::new()
                } else {
                    let opened: Vec<String> = newly.ledge_opened.iter().map(super::dead_links::ends).collect();
                    format!("; its ledge's links opened with it: {}", opened.join(", "))
                },
                dead.list()
            );
            log::debug!("{text}");
            notes.push(Note::decision(usize::MAX, now, text));
        }
        for newly in dead.learn(now, bot.place, &bot.stuck.tell_failed_links(), &dead_tuning) {
            // [ledge siblings] Its ledge's parallel links die with it, each with its line naming the link that shut it.
            let siblings = dead.shut_siblings(now, &newly.link, grid);
            if tuning.unstick.dead_links.is_some() {
                newly_shut.push(newly.link);
                newly_shut.extend(siblings.iter().copied());
            }
            let (from, to) = (newly.link.take_off, newly.link.landing);
            notes.push(super::dead_links::note(
                usize::MAX,
                now,
                format!(
                    "{}{} ({:?}): {:?} ({:.1}, {:.1}, {:.1}) -> ({:.1}, {:.1}, {:.1}) failed {} times, by players {:?}{}; the map's dead links: {}",
                    super::dead_links::PREFIX,
                    level,
                    mode,
                    newly.link.kind,
                    from.x,
                    from.y,
                    from.z,
                    to.x,
                    to.y,
                    to.z,
                    newly.by.len(),
                    newly.by,
                    if tuning.unstick.dead_links.is_some() { "" } else { " (logged only: the team's switch is off)" },
                    dead.list()
                ),
            ));
            for sibling in siblings {
                notes.push(super::dead_links::note(
                    usize::MAX,
                    now,
                    format!(
                        "{}{} ({:?}): {} shut with {}, its ledge's (same take-off edge, rise and landing floor){}",
                        super::dead_links::PREFIX,
                        level,
                        mode,
                        super::dead_links::ends(&sibling),
                        super::dead_links::ends(&newly.link),
                        if tuning.unstick.dead_links.is_some() { "" } else { " (logged only: the team's switch is off)" },
                    ),
                ));
            }
        }
    }
    let dead_shut = if tuning.unstick.dead_links.is_some() { dead.shut() } else { Vec::new() };
    // [held fail-fast] The match's dead walks, as steps shut one way.
    let dead_walks = if tuning.unstick.dead_links.is_some() { dead.shut_walks(grid) } else { Vec::new() };
    // [held link] The walks a body was seen across: no bot keeps one shut for itself.
    let made_walks = dead.made_walks(grid);
    let dead_failing: std::sync::Arc<[(f32, f32, f32)]> = if tuning.unstick.dead_links.is_some() {
        dead.failing_landings().into()
    } else {
        std::sync::Arc::from([])
    };
    const MAX_INVALIDATED_PER_TICK: usize = 2;
    let mut invalidated = 0usize;
    for bot in bots.iter_mut().flatten().filter(|b| b.team == team) {
        bot.stuck.share_dead(dead_shut.clone());
        bot.stuck.share_dead_walks(dead_walks.clone(), now);
        bot.stuck.share_made_walks(made_walks.clone());
        bot.stuck.share_failing_landings(std::sync::Arc::clone(&dead_failing));
        if !newly_shut.is_empty()
            && invalidated < MAX_INVALIDATED_PER_TICK
            && bot.control.reacts()
            && !bot.motor.letting_go()
            && bot.motor.jumped().is_none()
            && bot.features.crossing.goal.is_none()
            && bot.zone_walk.is_none()
            && !bot.stuck.escape.as_ref().is_some_and(super::escape::Escape::trying)
            && bot.route.as_ref().is_some_and(|(route, _)| {
                let points = route.points();
                let start = route.segment();
                points.get(start..).is_some_and(|rem| {
                    rem.windows(2).any(|leg| {
                        let (a, b) = (leg[0].at, leg[1].at);
                        newly_shut.iter().any(|link| {
                            a.distance_xz(link.take_off) <= 0.35
                                && (a.y - link.take_off.y).abs() <= 0.5
                                && b.distance_xz(link.landing) <= 0.35
                                && (b.y - link.landing.y).abs() <= 0.5
                        })
                    })
                })
            })
        {
            bot.end_route(super::route_end::RouteEnd::LegUnwalked, now);
            invalidated += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::curve::{Explain, Score};
    use crate::v026g::bots::plays::{Candidate, PlayKind, Rank, TargetRef};
    use crate::v026g::bots::push::{Role, Target};

    fn cand(kind: PlayKind, target: TargetRef, rank: Rank, score: f32) -> Candidate {
        Candidate {
            kind,
            target,
            rank,
            score: Score::new(score),
            why: Explain::default(),
            slot: None,
        }
    }

    fn assign_of(kind: PlayKind, target: TargetRef) -> Assignment {
        Assignment {
            kind,
            target,
            slot: None,
            score: 0.8,
            since: 1_000,
            reason: "running",
        }
    }

    #[test]
    fn push_preemption_breaks_non_alarm_holds_but_respects_alarm_and_survival() {
        let target = Target::Container { id: 1, at: Vec3::new(68.0, 0.0, 30.0), batteries: 2 };
        let role = Role::Taker(target);
        // Non-alarm held Collect is preempted by Push Raid.
        let current = assign_of(PlayKind::Collect, TargetRef::Battery(2));
        let mut commit = team::Commit::Held;
        let mut cands = vec![
            cand(PlayKind::Collect, TargetRef::Battery(2), Rank::Objective, 0.88),
            cand(PlayKind::Raid, TargetRef::Container(1), Rank::Objective, 0.40),
        ];
        assert!(apply_push_preemption(role, &mut cands, Some(&current), &mut commit, false));
        assert_eq!(commit, team::Commit::Free);
        assert_eq!(cands[0].rank, Rank::Roam, "non-alarm Collect demoted below Push");
        assert_eq!(cands[1].rank, Rank::Objective);
        assert!(cands[1].score.get() >= 0.60);
        // Rank::Alarm Intercept stays Rank::Alarm and beats Push.
        let mut commit = team::Commit::Free;
        let mut with_alarm = vec![
            cand(PlayKind::Intercept, TargetRef::Place(3), Rank::Alarm, 0.70),
            cand(PlayKind::Raid, TargetRef::Container(1), Rank::Objective, 0.40),
        ];
        assert!(apply_push_preemption(role, &mut with_alarm, None, &mut commit, false));
        assert_eq!(with_alarm[0].rank, Rank::Alarm, "Alarm stays above Push");
        // Finish, ZoneWalk, Breach, and Survival (Heal/Retreat) are never preempted.
        for (cur, mut cm) in [
            (assign_of(PlayKind::Collect, TargetRef::Battery(2)), team::Commit::Finish),
            (assign_of(PlayKind::Collect, TargetRef::Battery(2)), team::Commit::ZoneWalk),
            (assign_of(PlayKind::Breach, TargetRef::ThreatSpot(1)), team::Commit::Held),
            (assign_of(PlayKind::Heal, TargetRef::None), team::Commit::Free),
            (assign_of(PlayKind::Retreat, TargetRef::None), team::Commit::Free),
        ] {
            let mut c = vec![
                cand(cur.kind, cur.target, Rank::Objective, 0.8),
                cand(PlayKind::Raid, TargetRef::Container(1), Rank::Objective, 0.5),
            ];
            assert!(!apply_push_preemption(role, &mut c, Some(&cur), &mut cm, false));
        }
    }

    fn place_view(place: Place, team: u8, feet: Vec3) -> super::super::view::PlaceView {
        super::super::view::PlaceView {
            place,
            team,
            bot: true,
            present: true,
            alive: true,
            feet,
            yaw: 0.0,
            pitch: 0.0,
            velocity: [0.0, 0.0],
            keys: 0,
            health: 1.0,
            spawned: 0,
            kills: 0,
            deaths: 0,
            streak: 0,
            carrying: None,
            seen_at: 0,
            late_ms: 0,
            known_at: 0,
            quiet_steps: 0.0,
            capsule_crouched: false,
            fix_feet: None,
            colliding_with_player: false,
        }
    }

    fn match_view(clock: u32, places: Vec<super::super::view::PlaceView>) -> MatchView {
        MatchView {
            world_time: clock,
            mode: super::super::view::Mode::Batteries,
            time_left_s: 300.0,
            total_s: 600.0,
            points: [0, 1],
            ..MatchView::for_test(clock, places)
        }
    }

    #[test]
    fn any_breach_gather_to_go_assigns_throw_first_to_first_frag_crosser() {
        let tuning = Tuning::default();
        let mut b0 = Bot::new(1, 0, 0, None, &tuning);
        let mut b1 = Bot::new(2, 1, 0, None, &tuning);
        let mut b2 = Bot::new(3, 2, 0, None, &tuning);
        // Crosser 0 has no frags left; crosser 1 carries 1 frag; pinner 2 carries 2 frags.
        b0.reflex.set_frags_left(Some(0));
        b1.reflex.set_frags_left(Some(1));
        b2.reflex.set_frags_left(Some(2));
        let mut bots = vec![Some(b0), Some(b1), Some(b2)];
        let view = match_view(
            5_000,
            vec![
                place_view(0, 0, Vec3::new(10.0, 0.0, 0.0)),
                place_view(1, 0, Vec3::new(12.0, 0.0, 0.0)),
                place_view(2, 0, Vec3::new(14.0, 0.0, 0.0)),
            ],
        );
        let spot_at = Vec3::new(30.0, 0.0, 0.0);
        let knowledge = TeamKnowledge::default();
        // Pinner (slot 2) is excluded; crosser 0 is empty -> crosser 1 gets throw_first_at.
        let picked = assign_breach_throw_first(&mut bots, &view, [Some(0), Some(1), Some(2)], spot_at, &knowledge, &tuning.aim.combat, 5_000, 9_000);
        assert_eq!(picked, Some(1));
        // Token gate: calling again while crosser 1 holds an active frag execute returns None even if crosser 0 gains frags.
        bots[0].as_mut().unwrap().reflex.set_frags_left(Some(1));
        assert_eq!(
            assign_breach_throw_first(&mut bots, &view, [Some(0), Some(1), Some(2)], spot_at, &knowledge, &tuning.aim.combat, 5_000, 9_000),
            None
        );
        // After window expires (no throw in flight / claim expired) and both crossers empty, nobody gets throw_first.
        bots[1].as_mut().unwrap().reflex.set_frags_left(Some(0));
        bots[0].as_mut().unwrap().reflex.set_frags_left(Some(0));
        assert_eq!(
            assign_breach_throw_first(&mut bots, &view, [Some(0), Some(1), Some(2)], spot_at, &knowledge, &tuning.aim.combat, 12_000, 16_000),
            None
        );
    }

    #[test]
    fn push_commit_triggers_throw_first_for_single_escort_with_fresh_defender() {
        use crate::v026g::bots::know::{Percept, Source};
        let tuning = Tuning::default();
        let target_at = Vec3::new(60.0, 0.0, 30.0);
        let target = Target::Battery { index: 0, at: target_at };
        let mut taker = Bot::new(1, 0, 0, None, &tuning);
        let mut escort_a = Bot::new(2, 1, 0, None, &tuning);
        let mut escort_b = Bot::new(3, 2, 0, None, &tuning);
        taker.reflex.set_frags_left(Some(1));
        escort_a.reflex.set_frags_left(Some(0)); // out of frags
        escort_b.reflex.set_frags_left(Some(1)); // carries frag
        // Taker sensed a defender 6 m from target 3 s ago (`Track::own` within 10 s & 15 m).
        taker.memory.update(
            &[Percept {
                who: 5,
                at: target_at + Vec3::new(6.0, 0.0, 0.0),
                time: 7_000,
                source: Source::Heard,
                error_m: 1.0,
                busy: false,
            }],
            7_000,
            |_| 0,
            3_000,
            20_000,
        );
        let mut bots = vec![Some(taker), Some(escort_a), Some(escort_b)];
        let view = match_view(
            10_000,
            vec![
                place_view(0, 0, target_at - Vec3::new(14.0, 0.0, 0.0)),
                place_view(1, 0, target_at - Vec3::new(12.0, 0.0, 0.0)),
                place_view(2, 0, target_at - Vec3::new(15.0, 0.0, 0.0)),
            ],
        );
        let knowledge = TeamKnowledge::default();
        // Only ONE escort with a frag within grenade_m triggers throw_first_at (escort 1 is empty -> escort 2 picked).
        let picked = trigger_push_commit_frag(&mut bots, &view, 0, target, &[1, 2], Some(0), &knowledge, &tuning.aim.combat, 10_000);
        assert_eq!(picked, Some(2));
        // Token gate: calling again while escort 2 holds active execute does not double-assign another escort.
        bots[1].as_mut().unwrap().reflex.set_frags_left(Some(1));
        assert_eq!(
            trigger_push_commit_frag(&mut bots, &view, 0, target, &[1, 2], Some(0), &knowledge, &tuning.aim.combat, 10_500),
            None
        );
        // Stale track (> 10 s old) does not trigger.
        let stale = trigger_push_commit_frag(&mut bots, &view, 0, target, &[1, 2], Some(0), &knowledge, &tuning.aim.combat, 20_000);
        assert_eq!(stale, None);
    }

    #[test]
    fn strike_commit_triggers_single_token_gated_frag_preferring_non_pinner() {
        use crate::v026g::bots::know::{Percept, Source};
        use crate::v026g::bots::tdm_strike::StrikeTarget;
        let tuning = Tuning::default();
        let target_at = Vec3::new(60.0, 0.0, 30.0);
        let target = StrikeTarget::Cluster { enemy: 5, at: target_at };
        let mut pinner = Bot::new(1, 0, 0, None, &tuning);
        let mut flanker_a = Bot::new(2, 1, 0, None, &tuning);
        let mut flanker_b = Bot::new(3, 2, 0, None, &tuning);
        pinner.reflex.set_frags_left(Some(2));
        flanker_a.reflex.set_frags_left(Some(1));
        flanker_b.reflex.set_frags_left(Some(1));
        pinner.memory.update(
            &[Percept {
                who: 5,
                at: target_at + Vec3::new(3.0, 0.0, 0.0),
                time: 8_000,
                source: Source::Seen,
                error_m: 0.5,
                busy: false,
            }],
            8_000,
            |_| 0,
            3_000,
            20_000,
        );
        let mut bots = vec![Some(pinner), Some(flanker_a), Some(flanker_b)];
        let view = match_view(
            10_000,
            vec![
                place_view(0, 0, target_at - Vec3::new(12.0, 0.0, 0.0)),
                place_view(1, 0, target_at - Vec3::new(15.0, 0.0, 0.0)),
                place_view(2, 0, target_at - Vec3::new(18.0, 0.0, 0.0)),
            ],
        );
        let mut knowledge = TeamKnowledge::default();
        // Prefers flanker over slot 0 (Pinner) when flanker has a frag in range.
        let picked = trigger_strike_commit_frag(&mut bots, &view, 0, target, &[0, 1, 2], &knowledge, &tuning.aim.combat, 10_000);
        assert_eq!(picked, Some(1));
        assert!(bots[1].as_ref().unwrap().reflex.has_active_frag_execute(10_000, 6_000));
        // Second call in same window is blocked by token gate (max 1 active frag execute per Strike token).
        assert_eq!(
            trigger_strike_commit_frag(&mut bots, &view, 0, target, &[0, 1, 2], &knowledge, &tuning.aim.combat, 10_500),
            None
        );
        // Team grenade claim also blocks a new Strike execute near the same corner.
        knowledge.claim_throw(9, target_at + Vec3::new(2.0, 0.0, 0.0), 17_000);
        assert_eq!(
            trigger_strike_commit_frag(&mut bots, &view, 0, target, &[0, 1, 2], &knowledge, &tuning.aim.combat, 17_500),
            None
        );
    }

    #[test]
    fn strike_gather_spot_validates_grid_and_rejects_offgrid_zero() {
        let world = crate::v026g::bots::tactics::tests::field_with(|_| {});
        let tactics = Tactics::new(world, 1.0);
        let centroid = Vec3::new(22.0, 0.0, 20.0);
        let from_node = tactics.world.grid.locate(centroid, 2.0);
        // Off-grid origin / spawn area point is rejected by strict validation.
        assert!(!valid_strike_gather(&tactics, Vec3::new(-500.0, 0.0, -500.0), from_node, Some(0), 10_000));
        assert!(!valid_strike_gather(&tactics, Vec3::ZERO, from_node, Some(0), 10_000));
        // Valid gather spot chosen by `strike_gather_spot` is on the grid, fine_goal, and outside spawn areas.
        let target_at = Vec3::new(55.0, 0.0, 12.0);
        let mut rng = Rng::new(7);
        let spot = strike_gather_spot(&tactics, target_at, Some(centroid), Some(0), 10_000, &mut rng)
            .expect("should find a cover spot behind the wall");
        assert_ne!(spot, Vec3::ZERO);
        assert!(valid_strike_gather(&tactics, spot, from_node, Some(0), 10_000));
    }

    #[test]
    fn idle_strike_gather_stops_lazily_after_two_valid_targets() {
        use super::super::tdm_strike::StrikeTarget;
        let world = crate::v026g::bots::tactics::tests::field_with(|_| {});
        let tactics = Tactics::new(world, 1.0);
        let centroid = Vec3::new(22.0, 0.0, 20.0);
        let mut rng = Rng::new(7);
        let raw_targets = vec![
            StrikeTarget::Cluster { enemy: 1, at: Vec3::new(-500.0, 0.0, -500.0) },
            StrikeTarget::Cluster { enemy: 2, at: Vec3::new(55.0, 0.0, 12.0) },
            StrikeTarget::Cluster { enemy: 3, at: Vec3::new(56.0, 0.0, 16.0) },
            StrikeTarget::Cluster { enemy: 4, at: Vec3::new(57.0, 0.0, 20.0) },
            StrikeTarget::Cluster { enemy: 5, at: Vec3::new(58.0, 0.0, 24.0) },
        ];
        let mut calls = 0usize;
        let selected = collect_idle_strike_targets(raw_targets, |target| {
            calls += 1;
            strike_gather_spot(&tactics, target.at(), Some(centroid), Some(0), 10_000, &mut rng)
        });
        assert_eq!(selected.len(), 2);
        assert_eq!(calls, 3, "must skip 1 invalid target, pick next 2 valid targets, and stop lazily");
        assert_eq!(selected[0].0.enemy(), 2);
        assert_eq!(selected[1].0.enemy(), 3);
    }

    #[test]
    fn push_commit_upgrades_escort_to_held_during_commit() {
        let a = assign_of(PlayKind::CoverHuman, TargetRef::Place(5));
        let role = Role::Escort { taker: 5 };
        assert_eq!(push_commit(false, role, &a), Some(team::Commit::Band));
        assert_eq!(push_commit(true, role, &a), Some(team::Commit::Held));
        // Escorting someone other than the push taker returns None.
        let other = assign_of(PlayKind::CoverHuman, TargetRef::Place(9));
        assert_eq!(push_commit(true, role, &other), None);
    }

    fn running(kind: PlayKind, target: TargetRef) -> Assignment {
        Assignment { kind, target, slot: None, score: 0.5, since: 100, reason: "test" }
    }

    /// [PL3] A bot on Retreat or in a TDM strike role is not free for the jobs and the Breaches (7ddf8190, 455,258 ms:
    /// crossers 1 on Retreat and 6 on the strike's Flank); one on its job's play keeps its role; a free bot stays free.
    #[test]
    fn a_bot_on_retreat_or_in_a_strike_role_takes_no_job_role() {
        use crate::v026g::bots::tdm_strike::{StrikeTarget, TdmStrike};
        use crate::v026g::bots::threat::Busy;
        let tuning = Tuning::default();
        let mut bot = Bot::new(1, 6, 1, None, &tuning);
        let idle = TdmStrike::Idle;
        let target = StrikeTarget::HeldLine { id: 47, shooter: 0, at: Vec3::new(27.3, 1.5, 117.7) };
        let strike = TdmStrike::Gather { target, members: vec![6, 8], gather_at: Vec3::new(41.4, 1.8, 92.1), since: 448_331 };
        assert_eq!(job_busy(&bot, false, 1.0, false, &idle, 455_258), None);
        assert_eq!(job_busy(&bot, false, 1.0, false, &strike, 455_258), Some(Busy::Strike));
        bot.assignment = Some(running(PlayKind::Retreat, TargetRef::None));
        assert_eq!(job_busy(&bot, false, 1.0, false, &idle, 455_258), Some(Busy::Retreat));
        // On its job's play (a Flank of the spot it holds the Flanker role of): free, whatever the strike says.
        bot.assignment = Some(running(PlayKind::Flank, TargetRef::ThreatSpot(47)));
        assert_eq!(job_busy(&bot, false, 0.3, true, &strike, 455_258), None);
        // The old reasons keep their order: a carrier first; a held play (the Flank on a held spot it is not the job's bot
        // for) before low health.
        assert_eq!(job_busy(&bot, true, 1.0, true, &strike, 455_258), Some(Busy::Carrier));
        assert_eq!(job_busy(&bot, false, 0.3, false, &idle, 455_258), Some(Busy::HeldPlay));
        bot.assignment = None;
        assert_eq!(job_busy(&bot, false, 0.3, false, &idle, 455_258), Some(Busy::LowHealth));
    }

    /// [PL3] The TDM strike recruits no bot holding a Flank job's role (7ddf8190: the Flanker of spot 47, given the role at
    /// 421,156 ms, was gathered by the strike at 425,717 ms and let the role go `outscored_by_Trade`).
    #[test]
    fn the_strike_recruits_no_job_role_holder() {
        let tuning = Tuning::default();
        let bot = Bot::new(1, 10, 1, None, &tuning);
        let flanker = threat::Holder { place: 10, since: 421_156 };
        let other = threat::Holder { place: 12, since: 421_156 };
        assert!(strike_free(&bot, &[], &[], 425_717));
        assert!(strike_free(&bot, &[], &[threat::Job::for_test(47, 0, 421_156, Some(other), None)], 425_717));
        assert!(!strike_free(&bot, &[], &[threat::Job::for_test(47, 0, 421_156, Some(flanker), None)], 425_717));
        assert!(!strike_free(&bot, &[], &[threat::Job::for_test(47, 0, 421_156, None, Some(flanker))], 425_717));
    }

    #[test]
    fn tdm_strike_held_play_records_suspension_when_interrupted_by_retreat() {
        // `Trade(TargetRef::Point(_))` is not in `team::held_kind`, yet `tdm.strike` grants it `Commit::Held`.
        // Verify the suspension filter accepts any interrupted `Commit::Held` play while keeping `Retreat` running.
        let strike_point = TargetRef::Point(Vec3::new(-44.99, 20.94, -18.79));
        assert!(!team::held_kind(PlayKind::Trade, strike_point));

        let old = Assignment {
            kind: PlayKind::Trade,
            target: strike_point,
            slot: None,
            score: 0.7,
            since: 100,
            reason: "running strike",
        };
        let strike_cand = cand(PlayKind::Trade, strike_point, Rank::Objective, 0.7);
        let retreat_cand = cand(PlayKind::Retreat, TargetRef::None, Rank::Fight, 0.88);
        let decisions = team::assign(
            vec![team::Asking {
                place: 0,
                candidates: vec![strike_cand.clone(), retreat_cand.clone()],
                current: Some(&old),
                commit: team::Commit::Held,
            }],
            1_000,
        );
        assert_eq!(decisions[0].assignment.kind, PlayKind::Retreat);
        assert_eq!(decisions[0].assignment.reason, team::INTERRUPT_REASON);

        let mut suspended = Vec::new();
        update_suspended(&mut suspended, 0, &decisions[0].assignment, decisions[0].changed, true, Some(&old), 1_000);
        assert_eq!(
            suspended,
            vec![team::Suspended { place: 0, kind: PlayKind::Trade, target: strike_point, at: 1_000 }]
        );

        // Next poll with `Commit::Resumes`: `Retreat` (`survival`) stays active instead of flip-flopping back to `Trade`.
        let next = team::assign(
            vec![team::Asking {
                place: 0,
                candidates: vec![strike_cand, retreat_cand],
                current: Some(&decisions[0].assignment),
                commit: team::Commit::Resumes { kind: PlayKind::Trade, target: strike_point },
            }],
            1_500,
        );
        assert!(!next[0].changed);
        assert_eq!(next[0].assignment.kind, PlayKind::Retreat);
        update_suspended(&mut suspended, 0, &next[0].assignment, next[0].changed, false, Some(&decisions[0].assignment), 1_500);
        assert_eq!(suspended.len(), 1, "active Retreat must keep suspended strike intact");
    }

    #[test]
    fn push_commit_second_frag_requires_075_readiness_and_two_spaced_defenders() {
        use crate::v026g::bots::know::{Percept, Source};
        let tuning = Tuning::default();
        let target_at = Vec3::new(60.0, 0.0, 30.0);
        let target = Target::Battery { index: 0, at: target_at };
        let knowledge = TeamKnowledge::default();

        let setup = |skill: f32, defenders: &[Vec3]| {
            let mut taker = Bot::new(1, 0, 0, None, &tuning);
            let mut escort_a = Bot::new(2, 1, 0, None, &tuning);
            let mut escort_b = Bot::new(3, 2, 0, None, &tuning);
            taker.skill = skill;
            escort_a.skill = skill;
            escort_b.skill = skill;
            taker.reflex.set_frags_left(Some(1));
            escort_a.reflex.set_frags_left(Some(1));
            escort_b.reflex.set_frags_left(Some(1));
            let percepts: Vec<Percept> = defenders
                .iter()
                .enumerate()
                .map(|(i, &at)| Percept {
                    who: 5 + i,
                    at,
                    time: 8_000,
                    source: Source::Heard,
                    error_m: 0.5,
                    busy: false,
                })
                .collect();
            taker.memory.update(&percepts, 8_000, |_| 0, 3_000, 20_000);
            let bots = vec![Some(taker), Some(escort_a), Some(escort_b)];
            let view = match_view(
                10_000,
                vec![
                    place_view(0, 0, target_at - Vec3::new(14.0, 0.0, 0.0)),
                    place_view(1, 0, target_at - Vec3::new(15.0, 0.0, 4.0)),
                    place_view(2, 0, target_at - Vec3::new(16.0, 0.0, -4.0)),
                ],
            );
            (bots, view)
        };

        let two_spaced = [
            target_at + Vec3::new(5.0, 0.0, -5.0),
            target_at + Vec3::new(5.0, 0.0, 5.0), // 10 m apart (>= grenade_claim_m = 8 m)
        ];
        // 1. At skill == 0.60, exact 1-thrower behavior even against 2 spaced defenders.
        let (mut bots_06, view_06) = setup(0.60, &two_spaced);
        assert_eq!(
            trigger_push_commit_frag(&mut bots_06, &view_06, 0, target, &[1, 2], Some(0), &knowledge, &tuning.aim.combat, 10_000),
            Some(1)
        );
        assert!(bots_06[1].as_ref().unwrap().reflex.throw_order().is_some());
        assert!(bots_06[2].as_ref().unwrap().reflex.throw_order().is_none(), "skill 0.60 must never trigger 2nd thrower");

        // 2. At skill == 0.75 vs only 1 defender, capped at 1 thrower.
        let (mut bots_one, view_one) = setup(0.75, &two_spaced[..1]);
        assert_eq!(
            trigger_push_commit_frag(&mut bots_one, &view_one, 0, target, &[1, 2], Some(0), &knowledge, &tuning.aim.combat, 10_000),
            Some(1)
        );
        assert!(bots_one[1].as_ref().unwrap().reflex.throw_order().is_some());
        assert!(bots_one[2].as_ref().unwrap().reflex.throw_order().is_none(), "single defender caps at 1 thrower");

        // 3. At skill == 0.75 vs 2 defenders too close (< grenade_claim_m = 8 m), capped at 1 thrower.
        let two_close = [target_at + Vec3::new(4.0, 0.0, -1.5), target_at + Vec3::new(4.0, 0.0, 1.5)];
        let (mut bots_close, view_close) = setup(0.75, &two_close);
        assert_eq!(
            trigger_push_commit_frag(&mut bots_close, &view_close, 0, target, &[1, 2], Some(0), &knowledge, &tuning.aim.combat, 10_000),
            Some(1)
        );
        assert!(bots_close[2].as_ref().unwrap().reflex.throw_order().is_none(), "too-close defenders cap at 1 thrower");

        // 4. At skill == 0.75 vs 2 spaced defenders (>= grenade_claim_m apart), BOTH escorts target distinct defenders!
        let (mut bots_075, view_075) = setup(0.75, &two_spaced);
        assert_eq!(
            trigger_push_commit_frag(&mut bots_075, &view_075, 0, target, &[1, 2], Some(0), &knowledge, &tuning.aim.combat, 10_000),
            Some(1)
        );
        let ord_1 = bots_075[1].as_ref().unwrap().reflex.throw_order().expect("escort 1 active");
        let ord_2 = bots_075[2].as_ref().unwrap().reflex.throw_order().expect("escort 2 active at skill 0.75");
        assert!(
            ord_1.0.distance_xz(ord_2.0) >= tuning.aim.combat.grenade_claim_m,
            "two throwers must target distinct spots: {ord_1:?} vs {ord_2:?}"
        );
    }

    /// [TR2] The trace's `ended` tells each way a play is left: the commander's (an interrupter, a resume, the margin, no
    /// longer a candidate, a higher band, a candidate not free) and the bot's own (its play's end in this life, a new life
    /// after a death, the match's first play).
    #[test]
    fn the_takes_record_says_why_the_play_before_ended() {
        let mut me = place_view(2, 0, Vec3::ZERO);
        me.spawned = 50_000;
        let replaced = |left, taken, reason| PlayEnded::of(Some((left, taken)), reason, &[], &me);
        assert_eq!(replaced(Some(Rank::Objective), Some(Rank::Alarm), team::INTERRUPT_REASON), PlayEnded::Interrupt);
        assert_eq!(replaced(Some(Rank::Alarm), Some(Rank::Objective), team::RESUME_REASON), PlayEnded::Resumed);
        assert_eq!(replaced(Some(Rank::Objective), Some(Rank::Objective), team::MARGIN_REASON), PlayEnded::Margin);
        assert_eq!(replaced(None, Some(Rank::Objective), team::RAN_OUT_REASON), PlayEnded::Dropped);
        assert!(Rank::Alarm > Rank::Objective);
        assert_eq!(replaced(Some(Rank::Objective), Some(Rank::Alarm), team::RAN_OUT_REASON), PlayEnded::HigherBand);
        assert_eq!(replaced(Some(Rank::Objective), Some(Rank::Objective), team::RAN_OUT_REASON), PlayEnded::NotFree);
        assert_eq!(replaced(Some(Rank::Objective), Some(Rank::Objective), "the best play"), PlayEnded::Other);
        // No play replaced: the latest play that ended in this life ended itself; one of the life before does not count.
        let ran = [(PlayKind::Trade, 52_000), (PlayKind::Collect, 40_000), (PlayKind::Roam, 51_000)];
        assert_eq!(PlayEnded::of(None, "the best play", &ran, &me), PlayEnded::OwnEnd { play: PlayKind::Trade, at: 52_000 });
        let before = [(PlayKind::Collect, 40_000)];
        assert_eq!(PlayEnded::of(None, "the best play", &before, &me), PlayEnded::Start);
        me.deaths = 1;
        assert_eq!(PlayEnded::of(None, "the best play", &before, &me), PlayEnded::Death);
        let json = PlayEnded::OwnEnd { play: PlayKind::Trade, at: 52_000 }.json(None, 52_300);
        assert_eq!(json, serde_json::json!({"why": "own_end", "play": "Trade", "ms_ago": 300}));
        assert_eq!(PlayEnded::Margin.json(Some(PlayKind::Cut), 9_000)["play"], "Cut");
        assert_eq!(PlayEnded::Death.json(None, 9_000), serde_json::json!({"why": "death", "play": null, "ms_ago": null}));
    }
}
