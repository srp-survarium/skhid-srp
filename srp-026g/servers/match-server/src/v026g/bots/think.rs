use super::{
    Arc, BatteryState, Bot, BotFacts, Bots, Clock, Ctx, Go, Intent, Made, MatchView, Memory, NO_WAY_KEEP_MS, Note,
    Percept, Place, PlaceView, PlayKind, REPLAN_ERROR_M, RayBudget, START_AFTER_MS, Source, Step, Tactics, TeamState,
    Tracker, Tuning, Vec3, aimpoint, cheats, drive_tick, goal_shut, key, know, nav_log, path, plays, reflex, sense,
    signals, stuck, threat, trap_react, traps, unreachable, view, walks_crossing,
};
#[cfg(any(test, feature = "client-test"))]
use super::client_tests;
#[cfg(not(feature = "jump-test"))]
use super::Decision;
#[cfg(test)]
use super::{Assignment, Pace};
use know::{LookOutcome, Miss};

impl Bots {
    /// A bot's think, when due: senses, memory, reflex, the play's step.
    pub(super) fn think(
        &mut self,
        index: usize,
        view: &MatchView,
        rays: &mut RayBudget,
        notes: &mut Vec<Note>,
    ) {
        let Some(tactics) = self.tactics.as_ref() else {
            return;
        };
        let Some(team) = self.bots[index].as_ref().map(|bot| bot.team) else {
            return;
        };
        let tuning = self.tuning_for(index, team);
        let now = view.clock;
        let Some(bot) = self.bots[index].as_mut() else {
            return;
        };
        // TEST ONLY: a bot in the jump test does not play (`jump_test.rs`).
        #[cfg(feature = "jump-test")]
        if bot.entered.is_some()
            && let Some(test) = self.jump_test.as_mut()
            && test.think(bot, view, &tactics.world)
        {
            return;
        }
        // TEST ONLY: the spot suite's bot walks to its pinned goal at a run, no play, no fire (`tests/spot_suite.rs`).
        #[cfg(test)]
        if let Some(goal) = bot.bench_pin {
            bot.set_intent(Intent::to(goal, Pace::Run).hold_fire());
            return;
        }
        if !schedule(bot, &tuning, now) {
            return;
        }
        // [CPU] The bench's split of a poll (`bench_cpu`): a think that is due, to its end. Timing only.
        #[cfg(test)]
        let _cpu = super::bench_cpu::Guard::begin(super::bench_cpu::Part::Think);
        // The sights it tests now are held to this think's next.
        bot.memory.set_next_think(bot.next_think);
        bot.memory
            .set_sight_window(know::SightWindow::of(&tuning.sense, &tuning.cheats));
        let Some(me) = view.place(bot.place).filter(|p| p.alive) else {
            return;
        };
        #[cfg(test)]
        if let Some(life) = bot.bench_life.as_mut() {
            life.think.get_or_insert(now);
            if bot.assignment.is_some() {
                life.play.get_or_insert(now);
            }
        }
        let team = usize::from(bot.team & 1);
        let due = Due {
            now,
            view,
            me,
            tactics,
            tuning: &tuning,
        };
        // A poll that binds (a late one has six or seven thinks due) shares
        // its rays among them, not by bot index (`sense::fair_share`).
        let thinks_left = rays.thinks_left;
        rays.thinks_left = thinks_left.saturating_sub(1);
        rays.allow(sense::fair_share(
            rays.left,
            thinks_left,
            sense::think_most(tuning.sense.battery_rays),
        ));
        // [dead tracks] No percept of a dead man is shared or remembered (`know::living`): its own senses', and the
        // callouts and sounds made before he died.
        let mut sensed = sense(&due, bot, rays);
        sensed.percepts = know::living(std::mem::take(&mut sensed.percepts), view, bot.place);
        let state = &mut self.teams[team];
        let percepts = know::living(share(&due, bot, state, &self.tracker, sensed, &self.features.weapons), view, bot.place);
        sense_batteries(&due, bot, state, rays, notes);
        rays.allow(None);
        remember(&due, bot, &percepts);
        // [A393, fix-move] The sights-up enemy: the memory's track lifetime, the bot's own weapon's shot reach, the last corner
        // (his place in sight of the eye or of a corner of the route within the window's lead: a sight ray each, from the budget).
        let pick = match self.tracker.shot_reach_of(bot.place) {
            Some(reach_m) if me.carrying.is_none() => {
                let window = tuning.aim.combat.sights_up;
                let corners: Vec<Vec3> = bot.route.as_ref().map_or_else(Vec::new, |(route, _)| {
                    route.points().iter().skip(route.segment() + 1).take(reflex::SIGHTS_CORNERS).map(|point| point.at).collect()
                });
                let fresh_ms = tuning.cheats.forget_ms.max(tuning.sense.forget_ms);
                let veil = view.smoke.veil(view.clock, &tuning.smoke);
                let (place, bot_team) = (bot.place, bot.team);
                reflex::SightsUp::pick(&bot.memory, me.eye(), me.feet, &corners, (window, reach_m, fresh_ms), now, |from, to| {
                    !veil.hides(from, to) && rays.take(place, bot_team) && aimpoint::sight_line(&tactics.world.sight, from, to)
                })
            }
            _ => None,
        };
        bot.reflex.set_sights_up(pick);
        react(&due, bot, state, (&self.features.weapons, &self.features.shots), notes);
        self_kill(&due, bot, state, notes);
        if now < bot.pause_until {
            bot.set_intent(Intent::stay());
            return;
        }
        // TEST ONLY: a bot a client test scripts plays no play (`client_tests`).
        #[cfg(any(test, feature = "client-test"))]
        if client_tests::script_bot(self.client_tests.as_ref(), bot, me) {
            return;
        }
        #[cfg(test)]
        if self.bench_camper.as_mut().is_some_and(|camper| camper.drive(&due, bot)) {
            return;
        }
        bot.world_feet = self
            .tracker
            .body(bot.place)
            .and_then(|body| body.fix())
            .filter(|fix| fix.alive)
            .and_then(|fix| fix.feet.map(|feet| (feet, fix.time)));
        let Some(step_name) = decide(&due, bot, state, &self.memo, &self.features.weapons, notes) else {
            return;
        };
        // [traps] A bot that carries traps may start to put one down.
        traps::think(bot, &due, state, notes);
        // [trap_react] A trap that is not the team's: a chance to notice it.
        trap_react::think(bot, &due, state);
        if self.trace.enabled() && now >= bot.last_trace + tuning.think.trace_every_ms {
            bot.last_trace = now;
            let line = serde_json::json!({
                "t": now, "bot": bot.place, "pos": me.feet.to_array(), "health": me.health,
                "play": format!("{:?}", bot.assignment.as_ref().map(|a| a.kind)),
                "step": step_name,
                "aim_at": bot.reflex.target(),
                // [TR2] Each track: who, how it was last updated, its error (m) and its age (ms since that update): "Seen" alone
                // does not tell a sighting now from an old one.
                "known": bot.memory.tracks().iter()
                    .map(|t| serde_json::json!([t.who, format!("{:?}", t.source), t.error_m, now.saturating_sub(t.time)]))
                    .collect::<Vec<_>>(),
            });
            self.trace.line(line);
        }
    }

    /// A bot's ticks due: the motor drives the intent (the reflex
    /// overriding the look and the trigger), the encoder makes inputs.
    pub(super) fn ticks(
        &mut self,
        index: usize,
        clock: &Clock,
        view: &MatchView,
        made: &mut Vec<Made>,
    ) {
        let Some(team) = self.bots[index].as_ref().map(|bot| bot.team) else {
            return;
        };
        let tuning = self.tuning_for(index, team);
        let Some(bot) = self.bots[index].as_mut() else {
            return;
        };
        let Some(entered) = bot.entered else {
            return;
        };
        bot.tracing = self.trace.enabled();
        bot.reflex.tracing = bot.tracing;
        let world = self.tactics.as_ref().map(|t| t.world.clone());
        let searching = &mut self.features.searching;
        // [press forecast] One forecast of a press a poll for the match's bots, and its learned links (`body::PressMatch`).
        let press = &mut self.features.press;
        press.token.begin(clock.clock);
        for time in bot.encoder.ticks(clock.clock, entered + START_AFTER_MS) {
            #[cfg(test)]
            {
                bot.bench_driven = clock.clock;
            }
            let estimate = self
                .tracker
                .body(bot.place)
                .and_then(|body| body.estimate().copied());
            bot.held_short_m = self.tracker.body(bot.place).map_or(0.0, |body| body.held_short_since_fix());
            bot.walk_cap = self.tracker.body(bot.place).map_or_else(super::motor::WalkCap::default, |body| super::motor::WalkCap::of_level(body.level()));
            bot.footing = self.tracker.body(bot.place).and_then(|body| body.estimate()).map_or(super::motor::Footing::Ground, |at| {
                if at.in_jump() || at.fall != super::body::Fall::Ground { super::motor::Footing::Air } else { super::motor::Footing::Ground }
            });
            let me = view.place(bot.place).filter(|p| p.alive);
            // [A318] Whether a jump this tick would go, before the drive spends the bar: the client's gate (`kin.jump_arc`).
            // The client's jump gate has no held-item test (0x2FC230..0x2FC293, PROVEN: a carrier jumps): the bar and the legs.
            let may_jump = bot.stamina.may_jump() && bot.hurt.may_jump(time);
            // TEST ONLY: the jump test's keys while it stands, runs and records.
            #[cfg(feature = "jump-test")]
            let scripted = self
                .jump_test
                .as_mut()
                .and_then(|test| test.drive(bot, time, view));
            #[cfg(not(feature = "jump-test"))]
            let scripted: Option<Decision> = None;
            #[cfg(test)]
            {
                bot.bench_go = None;
            }
            let tactics = self.tactics.as_ref();
            #[cfg_attr(not(feature = "jump-test"), allow(unused_mut))]
            let mut decision = match (scripted, estimate, me, tactics) {
                (Some(scripted), ..) => {
                    bot.motor.rest();
                    scripted
                }
                (None, Some(at), Some(me), Some(tactics)) if clock.playing => {
                    // The base pitch: `drive_tick` adds the kick.
                    let me = PlaceView {
                        feet: at.feet,
                        yaw: at.yaw,
                        pitch: at.pitch,
                        velocity: at.velocity,
                        known_at: at.time,
                        ..me.clone()
                    };
                    {
                        #[cfg(test)]
                        path::take_last_no_route();
                        bot.reckoned_creep = at.creep;
                        bot.reckoned_kept = at.kept;
                        bot.reckoned = Some((at, self.tracker.body(bot.place).map_or(1.0, |body| body.level())));
                        bot.held_run = self.tracker.body(bot.place).map(|body| body.held_run()).unwrap_or_default();
                        // [CPU] The bench's split of the ticks' time (`bench_cpu`): timing only.
                        #[cfg(test)]
                        let drive_span = super::bench_cpu::Span::begin();
                        // [bot traps] A goal the drive's own search failed to reach to the end this tick goes on cool-down.
                        path::mark_ends();
                        let team_state = &mut self.teams[usize::from(team)];
                        let lanes = &mut team_state.features.lanes;
                        let decision = drive_tick(
                            bot,
                            &me,
                            view,
                            tactics,
                            &tuning,
                            time,
                            searching,
                            press,
                            lanes,
                            &team_state.knowledge.threat,
                        );
                        unreachable::after_drive(bot, &me, tactics, path::end_since_mark(), time);
                        #[cfg(test)]
                        drive_span.end(super::bench_cpu::Part::Drive);
                        #[cfg(test)]
                        if let Some(life) = bot.bench_life.as_mut() {
                            life.drove(time, path::take_last_no_route());
                        }
                        decision
                    }
                }
                _ => bot.motor.rest(),
            };
            // [A318] The route points each decided tick, folded per side: the stand-in camper's and the bots' (a bench line).
            #[cfg(test)]
            if let Some((route, _)) = bot.route.as_ref() {
                let camper = self.bench_camper.as_ref().is_some_and(|camper| camper.place() == bot.place);
                let hash = &mut self.bench_route_hash[usize::from(!camper)];
                for point in route.points() {
                    for v in [point.at.x, point.at.y, point.at.z] {
                        *hash = hash.wrapping_mul(0x100_0000_01b3) ^ u64::from(v.to_bits());
                    }
                }
            }
            #[cfg(feature = "jump-test")]
            if let Some(test) = self.jump_test.as_mut() {
                test.quiet(bot.place, &mut decision);
                test.motor_seen(bot, time, decision.keys);
            }
            // Blind: the last world is older than the tuned limit; the reckoning alone does not walk it on.
            if let Some(limit) = tuning.unstick.blind_stop_ms
                && self.tracker.body(bot.place).and_then(|body| body.fix()).is_some_and(|fix| time.saturating_sub(fix.time) >= limit)
                && decision.keys & stuck::BLIND_KEYS != 0
            {
                decision.keys &= !stuck::BLIND_KEYS;
                bot.blind_since.get_or_insert(time);
                #[cfg(test)]
                stuck::blind::count(0);
            }
            if let Some(line) = bot.reflex.take_friend_note() {
                bot.traced.push(line);
            }
            bot.traced.extend(bot.reflex.take_gate_note());
            bot.traced.extend(bot.reflex.take_burst_note());
            let (input, turn) = bot.encoder.encode(time, decision);
            let keys = bot.encoder.keys();
            // [recoil] The part of the pitch turn the kick takes, and the
            // tick's shots: the base pitch moves by the rest.
            let taken = sent(bot, time, keys, turn.1);
            #[cfg(test)]
            {
                if bot.bench_mirror.len() == 8 {
                    bot.bench_mirror.pop_front();
                }
                bot.bench_mirror.push_back((time, bot.reflex.seen()));
            }
            self.tracker.set_may_jump(bot.place, may_jump);
            // [2e] The bot's own sprint gates for its reckoned body: its reload and its gun's aim time (`kin.sprint_gates`).
            self.tracker.set_own_gates(
                bot.place,
                bot.reflex.reload_note().map(|reload| (reload.at, reload.until)),
                bot.reflex.held_gun().aim_ms,
                bot.stamina.low(),
            );
            #[cfg(test)]
            let input_span = super::bench_cpu::Span::begin();
            self.tracker.input(
                bot.place,
                time,
                keys,
                (turn.0, turn.1 + taken),
                bot.reflex.kick(),
                &tuning.kin,
                world.as_deref(),
            );
            #[cfg(test)]
            input_span.end(super::bench_cpu::Part::Input);
            #[cfg(test)]
            if keys & (key::FORWARD | key::BACK | key::LEFT | key::RIGHT) != 0
                && let Some(life) = bot.bench_life.take()
            {
                super::life_start::moved(life, time);
            }
            if let Some(input) = input {
                made.push(Made {
                    place: bot.place,
                    time,
                    input,
                });
            }
        }
        for line in bot.traced.drain(..) {
            self.trace.line(line);
        }
    }
}

/// What a think of one bot works on, once it is due: the clock, the view, the bot's own place, the map's tactics and the tuning of its team.
#[derive(Clone, Copy)]
pub(super) struct Due<'a> {
    pub(super) now: u32,
    pub(super) view: &'a MatchView,
    pub(super) me: &'a PlaceView,
    pub(super) tactics: &'a Tactics,
    pub(super) tuning: &'a Tuning,
}

/// What the senses of one think found: the percepts, and whether the bot sensed and remembered nothing.
pub(super) struct Sensed {
    pub(super) percepts: Vec<Percept>,
    pub(super) vulnerable: Vec<know::VulnerableCue>,
    pub(super) quiet: bool,
}

/// The tick's input as sent, to the reflex's mirror of the kick ([`reflex::Reflex::sent`]: the part of the pitch turn the kick
/// takes); [TR2] the fired bursts it ended go into the bot's trace lines ([`reflex::Reflex::take_fired_notes`], with the trace on).
fn sent(bot: &mut Bot, time: u32, keys: u32, pitch: f32) -> f32 {
    let taken = bot.reflex.sent(time, keys, pitch);
    bot.traced.extend(bot.reflex.take_fired_notes());
    taken
}

/// The senses: sight (the order turns each think, so no enemy waits long for a ray), hearing.
pub(super) fn sense(due: &Due, bot: &mut Bot, rays: &mut RayBudget) -> Sensed {
    let Due {
        now,
        view,
        me,
        tactics,
        tuning,
    } = *due;
    let enemies: Vec<Place> = view.enemies_of(bot.team).map(|p| p.place).collect();
    let live: Vec<(Place, u32)> = bot.memory.live_sights().collect();
    // The sights it has are looked at again first, then the enemies it has
    // not looked at the longest (research B5).
    let order = sense::look_order(
        &enemies,
        |who| live.iter().any(|&(live, _)| live == who),
        |who| bot.tested.get(who).copied().unwrap_or(0),
    );
    // Smoke hides what is behind it, as the team's tuning reads it (`smoke.rs`).
    let veil = view.smoke.veil(view.clock, &tuning.smoke);
    let (percepts, looks) = sense::sense_looks_through(
        me,
        view,
        &tactics.world.sight,
        veil,
        &tuning.sense,
        &tuning.cheats,
        bot.heard_until,
        &order,
        rays,
        &mut bot.rng,
    );
    // Fair audio/visual enemy vulnerability cues (`SoundKind::{Reload, Switch, PinPull, Use}`), 0 raycasts.
    let mut vulnerable: Vec<know::VulnerableCue> = Vec::new();
    let hearing = tuning.cheats.hearing.max(1.0);
    for sound in view.sounds.iter().filter(|sound| sound.time > bot.heard_until) {
        let kind = match sound.kind {
            view::SoundKind::Reload => know::VulnerableKind::Reload,
            view::SoundKind::Use => know::VulnerableKind::Use,
            view::SoundKind::PinPull => know::VulnerableKind::PinPull,
            view::SoundKind::Switch => know::VulnerableKind::Switch,
            _ => continue,
        };
        let Some(enemy) = view.place(sound.from).filter(|p| p.alive && p.team != me.team) else {
            continue;
        };
        if view.deaths.iter().any(|d| d.place == sound.from && sound.time <= d.time) {
            continue;
        }
        let d3 = (me.feet - sound.at).length();
        let audible_m = match sound.kind {
            view::SoundKind::Use => (hearing * tuning.sense.use_m).min(know::VULN_HEARD_MAX_M),
            _ => (hearing * tuning.sense.reload_m).min(sense::RELOAD_CULL_M),
        };
        let heard_fair = d3 <= audible_m;
        let seen_fair = d3 <= know::VULN_SEEN_MAX_M
            && (percepts
                .iter()
                .any(|p| p.who == sound.from && p.source == Source::Seen)
                || bot.memory.seen(sound.from, now, view.clock).is_some());
        if !(heard_fair || seen_fair) {
            continue;
        }
        let at = percepts
            .iter()
            .find(|p| p.who == sound.from && matches!(p.source, Source::Seen | Source::Heard))
            .map_or(if seen_fair { enemy.feet } else { sound.at }, |p| p.at);
        let cue = know::VulnerableCue {
            who: sound.from,
            at,
            kind,
            ready_at: now.saturating_add(tuning.sense.callout_ms),
            until: sound.time.saturating_add(kind.window_ms()),
        };
        match vulnerable.iter_mut().find(|c| c.who == cue.who) {
            Some(existing) if cue.until > existing.until => *existing = cue,
            Some(_) => {}
            None => vulnerable.push(cue),
        }
    }
    // [patch 179] The enemies' gun shots its own senses had at this think (`protection::ShotsKnown`): a shot heard (a
    // heard percept is busy for a shot only), or the shots of an enemy it sees, since its last think.
    for percept in &percepts {
        match percept.source {
            Source::Heard if percept.busy => bot.shots_known.fired(percept.who, percept.time),
            Source::Seen => {
                for sound in view.sounds.iter().filter(|sound| {
                    sound.time > bot.heard_until && sound.from == percept.who && sound.kind == crate::v026g::bots::view::SoundKind::Shot
                }) {
                    bot.shots_known.fired(percept.who, sound.time);
                }
            }
            _ => {}
        }
    }
    bot.heard_until = now;
    // A sight it had, lost to smoke: one note (the reflex's notes, taken at its think).
    for &(who, outcome) in &looks {
        if outcome == LookOutcome::Failed(Miss::Smoke) {
            let had = live.iter().any(|&(live, _)| live == who);
            if had {
                bot.reflex.note_smoke(format!("lost player {who} to smoke (a look)"));
            }
            #[cfg(test)]
            super::smoke::tally::add(
                bot.team,
                if had { super::smoke::tally::Event::SightLost } else { super::smoke::tally::Event::NotSeen },
            );
        }
    }
    for &(who, outcome) in &looks {
        if matches!(outcome, LookOutcome::Seen | LookOutcome::Failed(Miss::Blocked | Miss::Smoke)) {
            if bot.tested.len() <= who {
                bot.tested.resize(who + 1, 0);
            }
            bot.tested[who] = now;
        }
    }
    tell_looks(&mut bot.memory, &live, &looks, view, me.feet);
    let quiet = percepts.is_empty() && bot.memory.all_seen(now, view.clock).is_empty();
    Sensed { percepts, vulnerable, quiet }
}

/// What a think's looks tell the memory of the sights it had (`live`: who,
/// since when): one a look found gone ends after its grace (at once when he
/// died or is another life), one the rays ran out on keeps its state to the
/// bound, and one found is the percept's, not told here. A sight with no
/// look this think (not an enemy in the order) is left as it is.
pub(super) fn tell_looks(
    memory: &mut Memory,
    live: &[(Place, u32)],
    looks: &[(Place, LookOutcome)],
    view: &MatchView,
    feet: Vec3,
) {
    for &(who, since) in live {
        let outcome = match view.place(who) {
            None => LookOutcome::Failed(Miss::Dead),
            Some(enemy) if enemy.spawned > since => LookOutcome::Failed(Miss::Dead),
            Some(_) => match looks.iter().find(|look| look.0 == who) {
                Some(&(_, outcome)) => outcome,
                None => continue,
            },
        };
        if outcome != LookOutcome::Seen {
            let at = view.place(who).map_or(feet, |enemy| enemy.feet);
            memory.looked(who, at, outcome, view.clock);
        }
    }
}

/// Whether the bot's think is due: it has entered the match and its next think has come. If so, the next one is drawn
/// (`ThinkTuning::think_ms`) before anything else in this think can draw from the bot's generator.
pub(super) fn schedule(bot: &mut Bot, tuning: &Tuning, now: u32) -> bool {
    if bot.entered.is_none() || now < bot.next_think {
        return false;
    }
    bot.next_think = now
        + bot.rng.range(
            tuning.think.think_ms.0 as f32,
            tuning.think.think_ms.1 as f32,
        ) as u32;
    true
}

/// What the bot's team learns from what it sensed and what the team tells the bot: the callouts, an enemy carrying a battery, the
/// cheats' percepts, a fall by a battery, the teammates' callouts. Gives all the percepts of this think.
pub(super) fn share(
    due: &Due,
    bot: &mut Bot,
    state: &mut TeamState,
    tracker: &Tracker,
    sensed: Sensed,
    weapons: &[Option<reflex::WeaponKind>],
) -> Vec<Percept> {
    let Due {
        now,
        view,
        me,
        tuning,
        ..
    } = *due;
    let Sensed {
        mut percepts,
        vulnerable,
        quiet,
    } = sensed;
    for cue in vulnerable {
        state.knowledge.note_vulnerable(cue, now);
    }
    for percept in &percepts {
        // [#1861] A sight of him, or his shot heard, shows the team his weapon.
        if percept.source == Source::Seen || (percept.source == Source::Heard && percept.busy) {
            state.knowledge.weapons.learn(percept.who, weapons.get(percept.who).copied().flatten(), percept.time);
        }
        state
            .knowledge
            .call_out(bot.place, percept, tuning.sense.callout_ms);
        // An enemy seen carrying a battery (it is in his hands).
        if percept.source == Source::Seen
            && let Some(battery) = view.place(percept.who).and_then(|p| p.carrying)
        {
            state
                .knowledge
                .saw_carrying(percept.who, battery, percept.at, percept.time);
        }
    }
    percepts.extend(cheats::cheat_percepts(
        bot.team,
        view,
        &state.knowledge.thefts,
        &tuning.cheats,
        &mut state.cheats,
        me.feet,
        quiet,
        &mut bot.rng,
    ));
    // An enemy carrier's place, first-hand or the thief cheat's (a
    // callout is a teammate's own): whether he stays put (Intercept's
    // camping carrier). For `Source::Heard`, only update when the team
    // already knows this enemy is carrying (or `cheats.batteries` is on),
    // so footsteps/shots through a wall never leak unseen neutral carriers.
    let carrying_battery = |p: Place| {
        view.batteries
            .iter()
            .position(|b| *b == BatteryState::Carried(Some(p)))
    };
    let carrying = |p: Place| carrying_battery(p).is_some();
    for percept in &percepts {
        let knows_carrying = match percept.source {
            Source::Seen | Source::Cheat(know::CheatKind::Thief) => carrying(percept.who),
            Source::Heard => carrying_battery(percept.who).is_some_and(|battery| {
                tuning.cheats.batteries || state.knowledge.knew_carrying(percept.who, battery)
            }),
            _ => false,
        };
        if knows_carrying {
            state.knowledge.carrier_at(
                percept.who,
                percept.at,
                percept.error_m,
                percept.time,
                carrying,
            );
        }
    }
    // Going for a battery, far off its reckoning and below it near it:
    // it fell there (a ledge by the battery), which the team counts against
    // offering it again (`plays::collect`, `fallen_at`).
    if let Some(a) = bot.assignment.as_ref()
        && a.kind == PlayKind::Collect
        && let plays::TargetRef::Battery(battery) = a.target
        && let Some(at) = state.knowledge.battery(battery).map(|k| k.at).or_else(|| {
            match view.batteries.get(battery) {
                Some(BatteryState::Free(at)) if tuning.cheats.batteries => Some(*at),
                _ => None,
            }
        })
        && me.feet.distance_xz(at) <= tuning.number(PlayKind::Collect, "fall_near_m")
        && me.feet.y < at.y - plays::collect::BELOW_STAND_M
        && tracker
            .body(bot.place)
            .and_then(|body| body.last_error())
            .is_some_and(|error| error > REPLAN_ERROR_M)
    {
        state.knowledge.fell_near(bot.place, at, now);
    }
    percepts.extend(state.knowledge.heard_by(bot.place, now));
    percepts
}

/// With the battery cheat off, the batteries and spawners' spots the bot sees become its team's knowledge.
pub(super) fn sense_batteries(
    due: &Due,
    bot: &mut Bot,
    state: &mut TeamState,
    rays: &mut RayBudget,
    notes: &mut Vec<Note>,
) {
    let Due {
        now,
        view,
        me,
        tactics,
        tuning,
    } = *due;
    // With the battery cheat off, the batteries and spawners' spots it
    // sees become its team's knowledge.
    if !tuning.cheats.batteries && view.objective().has_items() {
        // Spawners only while some battery is missing.
        let missing = plays::batteries_unaccounted(view, bot.team, &state.knowledge) > 0;
        let worth: Vec<bool> = (0..tactics.world.map.battery_spawners.len())
            .map(|index| {
                missing
                    && plays::spawner_worth_checking(view, &state.knowledge, tactics, tuning, index)
            })
            .collect();
        sense::sense_batteries(
            me,
            view,
            &tactics.world.sight,
            view.smoke.veil(view.clock, &tuning.smoke),
            &tactics.world.map.battery_spawners,
            &tuning.sense,
            &mut state.knowledge,
            |index| worth[index],
            rays,
        );
        for text in state.knowledge.battery_notes.drain(..) {
            bot.note(notes, now, text);
        }
    }
}

/// The memory takes the percepts, each after its notice time.
pub(super) fn remember(due: &Due, bot: &mut Bot, percepts: &[Percept]) {
    let Due {
        now,
        view,
        me,
        tuning,
        tactics,
    } = *due;
    let skill = bot.skill;
    let notice_factor = signals::mix(tuning.aim.notice, skill);
    let feet = me.feet;
    bot.memory.update(
        percepts,
        now,
        |p: &Percept| {
            let base = sense::notice_ms(&tuning.sense, p.at.distance_xz(feet), p.busy, notice_factor);
            if p.source != Source::Seen {
                return base;
            }
            // Target chest height follows posture (standing vs crouched) for both bushes and grass.
            let chest = match view.place(p.who) {
                Some(body) if body.crouched() => super::grass::CROUCHED_CHEST_M,
                _ => super::foliage::CHEST_M,
            };
            let target_chest = p.at + Vec3::new(0.0, chest, 0.0);
            // A sight that begins through bushes (`foliage.rs`) is noticed later.
            let metres = tactics.foliage.metres(me.eye(), target_chest);
            let delayed = super::foliage::noticing_ms(base, metres, tuning.sense.bush_notice, tuning.sense.foliage_cap);
            #[cfg(test)]
            super::foliage::through::count(metres, delayed - base);
            if tuning.sense.grass_notice <= 0.0 {
                return delayed;
            }
            // And through grass (`grass.rs`): the chest of the body as he is, standing or crouched.
            let hidden = tactics.grass.metres(me.eye(), target_chest);
            let delayed_in_grass = super::foliage::noticing_ms_hidden(
                base,
                tuning.sense.bush_notice * metres + tuning.sense.grass_notice * hidden,
                tuning.sense.foliage_cap,
            );
            #[cfg(test)]
            super::grass::through::count(hidden, delayed_in_grass - delayed);
            delayed_in_grass
        },
        tuning.cheats.forget_ms.max(tuning.sense.forget_ms),
        tuning.sense.drop_ms,
    );
}

/// [smoke] The clouds the bot sees join what it knows (`smoke::KnownClouds`); with `smoke.react_watch`, an enemy
/// cloud's near edge is glanced at while nothing else holds its look (one note a cloud).
fn smoke_react(due: &Due, bot: &mut Bot, notes: &mut Vec<Note>) {
    let Due {
        now,
        view,
        me,
        tactics,
        tuning,
    } = *due;
    let t = &tuning.smoke;
    // No reader of what the bot knows of clouds is on: nothing learnt, no ray cast.
    if view.smoke.is_empty() {
        return;
    }
    let (eye, feet, yaw, view_deg) = (me.eye(), me.feet, me.yaw, tuning.sense.view_deg);
    let who = super::smoke::Watcher {
        me: bot.place,
        team: bot.team,
        eye,
    };
    // A cloud is seen in the view, within `see_m`, along a clear line on the map no other cloud hides.
    let see_m = t.see_m.get();
    let veil = view.smoke.veil(view.clock, t);
    let _learnt = bot.clouds.update(who, &view.smoke, veil, view.clock, t, |middle| {
        eye.distance_xz(middle) <= see_m
            && super::sense::in_view(feet, yaw, middle, view_deg)
            && tactics.sees(eye, middle)
    });
    #[cfg(test)]
    for (source, &n) in super::smoke::CloudSource::ALL.iter().zip(&_learnt) {
        for _ in 0..n {
            super::smoke::tally::add(bot.team, super::smoke::tally::Event::learnt(*source));
        }
    }
    let Some(watch) = bot.clouds.edge_to_watch(who, feet, &view.smoke, view.clock, t) else {
        return;
    };
    let shown = bot.reflex.watch_smoke(watch.at, now, now + t.watch_ms);
    #[cfg(test)]
    super::smoke::tally::add(
        bot.team,
        if shown { super::smoke::tally::Event::EdgeWatch } else { super::smoke::tally::Event::WatchBusy },
    );
    if shown && watch.first {
        let at = watch.at;
        bot.note(
            notes,
            now,
            format!(
                "watches the edge of player {}'s smoke at ({:.1}, {:.1}, {:.1})",
                watch.key.by, at.x, at.y, at.z
            ),
        );
    }
}

/// [smoke] How far past a lane's crossing the open stretch is looked for, metres (`smoke.lane_open_m`'s test).
const LANE_OPEN_LOOK_M: f32 = 20.0;

/// [smoke use] A smoke from the kit for one of its uses, each its own switch (`SmokeTuning`): against the sniper that
/// outranges it (`anti_sniper`), or across a held lane its route enters ahead (`cross_lane`). Only against an enemy
/// the team sensed within [`super::smoke::FAIR_SENSED_MS`], with a smoke in the kit and the hands free; one note
/// per throw decided.
fn smoke_uses(due: &Due, bot: &mut Bot, knowledge: &mut know::TeamKnowledge, notes: &mut Vec<Note>) {
    use super::smoke::{self, SmokeUse};
    let Due {
        now,
        view,
        me,
        tactics,
        tuning,
    } = *due;
    let t = &tuning.smoke;
    // [diagnosis] Its anti-sniper plans whose crossing its route no longer runs by (anywhere along it, walked or ahead, within
    // the throw classes' 2.5 m): the plan changed after the throw.
    #[cfg(test)]
    {
        let why = match bot.last_route_end() {
            Some((super::route_end::RouteEnd::Replanned, _)) => bot.bench_replan,
            Some((why, _)) => why.name(),
            None => "none",
        };
        smoke::tally::sniper_routes(bot.place, now, why, |crossing| {
            bot.route.as_ref().is_some_and(|(route, _)| {
                let heights = bot.motor.heights();
                (0..=route.length() as usize).any(|k| route.at(k as f32, heights).distance_xz(crossing) <= 2.5)
            })
        });
    }
    // [diagnosis] Outranged by a sniper it saw within 15 s, whatever the kit and the hands.
    #[cfg(test)]
    if bot
        .reflex
        .outranged_by()
        .is_some_and(|out| view.clock.saturating_sub(out.seen_at) <= smoke::FAIR_SENSED_MS)
    {
        smoke::tally::add(bot.team, smoke::tally::Event::OutrangedAny);
    }
    let grenade = *smoke::SmokeGrenade::of_game_data();
    // A held lane's shooter sees from a camper's eye on his spot (`lane_ahead::camper_eye`: the body's own, standing).
    let camper_eye = super::lane_ahead::camper_eye;
    let chest_over = Vec3::new(0.0, 1.3, 0.0);
    // The first point of its route within `lane_ahead_m` that `exposed` holds for (2 m steps), and how far on.
    let crossing_of = |exposed: &dyn Fn(Vec3) -> bool| -> Option<(f32, Vec3)> {
        let (route, _) = bot.route.as_ref()?;
        let heights = bot.motor.heights();
        let start = route.walked();
        let end = (start + t.lane_ahead_m.get()).min(route.length());
        (1..).map(|k| start + k as f32 * 2.0).take_while(|&s| s <= end).map(|s| (s, route.at(s, heights))).find(|&(_, p)| exposed(p))
    };
    // [A208] Where a bot holds for a cloud short of the crossing `crossing_s` metres along its route: the last of
    // `crossing_of`'s samples before it that `seen` does not hold for (2 m steps back), its feet if none is ahead.
    let hold_short = |crossing_s: f32, seen: &dyn Fn(Vec3) -> bool| -> Vec3 {
        let Some((route, _)) = bot.route.as_ref() else {
            return me.feet;
        };
        let heights = bot.motor.heights();
        let start = route.walked();
        (1..)
            .map(|k| crossing_s - k as f32 * 2.0)
            .take_while(|&s| s > start)
            .map(|s| route.at(s, heights))
            .find(|&p| !seen(p))
            .unwrap_or(me.feet)
    };
    // [A208] Under a mate's cloud (`CloudWaiters::Crossers`): a bot, a carrier too, whose route enters a held lane ahead
    // that a team cloud in the air or forming will hide but does not hide yet holds short of it until it does.
    if t.wait_for_cloud.who == super::tuning::CloudWaiters::Crossers
        && !bot.reflex.holds_for_cloud()
        && !bot.smoke_threat.is_empty()
        && !bot.lanes.is_empty()
        && view.smoke.all().iter().any(|c| {
            let at = smoke::MatchMs(now);
            c.team == bot.team && at < c.ends() && at < c.pours.plus(smoke::Forming::of(t).ms(&c.shape))
        })
    {
        let grid = &tactics.world.grid;
        let exposed = |p: Vec3| bot.smoke_threat.exposed_at(grid, p);
        if !exposed(me.feet)
            && let Some((crossing_s, crossing)) = crossing_of(&exposed)
        {
            let chest = crossing + chest_over;
            let now_there = |sensed: u32| view.clock.saturating_sub(sensed) <= t.lane_sensed_ms;
            let planning = view.smoke.planning(view.clock, bot.team, smoke::Forming::of(t));
            let veil = view.smoke.veil(view.clock, t);
            let held = bot
                .lanes
                .iter()
                .filter(|l| l.sensed.is_some_and(now_there) && l.at.distance_xz(crossing) <= l.reach_m)
                .filter(|l| tactics.sees(camper_eye(l.at), chest))
                .min_by(|a, b| a.at.distance_xz(crossing).total_cmp(&b.at.distance_xz(crossing)));
            if let Some(held) = held
                && planning.covers(view.clock, t, camper_eye(held.at), chest)
                && !veil.hides(camper_eye(held.at), chest)
            {
                let line = smoke::SmokeLine { eye: camper_eye(held.at), target: chest, crossing };
                let hold = hold_short(crossing_s, &exposed);
                if let Some(w) = smoke::CloudWait::of(t, &grenade, line, Some(held.shooter), smoke::WaitsFor::Mates, hold)
                    && bot.reflex.hold_for_cloud(w, me, now)
                {
                    bot.note(
                        notes,
                        now,
                        format!(
                            "holds for a mate's cloud short of the lane of player {} at ({:.1}, {:.1}, {:.1}), at ({:.1}, {:.1}, {:.1})",
                            held.shooter, held.at.x, held.at.y, held.at.z, hold.x, hold.y, hold.z
                        ),
                    );
                    return;
                }
            }
        }
    }
    // A carrier throws nothing: the battery is in its hands, and the client ignores the quick keys then
    // (`process_quick_slots` 0x2D8BB0: the hands object's byte +0Eh, 0 for a battery, stops the quick pockets and the
    // grenade key; observed, LIKELY for the battery, as for the heal habit).
    if !bot.reflex.can_smoke() || me.carrying.is_some() {
        return;
    }
    // The smoke's hold (`smoke_hold_ms`, `Reflex::smoke_throwing`): its launch after the press.
    let hold_ms = tuning.aim.combat.smoke_hold_ms;
    let reach = smoke::Reach {
        mesh: &tactics.world.sight,
        grenade,
        thrower: super::arc::Thrower {
            feet: me.feet,
            crouched: me.throw_crouched() || bot.hurt.leg_damage.at(now) == super::legs::LegGate::Stand,
            launch_ms: super::arc::launch_after_ms(hold_ms),
        },
    };
    let thin = t.thin_m.get();
    // Smoke there already: every cloud live or forming and the team's own in the air, at full size.
    let planning = view.smoke.planning(view.clock, bot.team, smoke::Forming::of(t));
    let smoke_there = |eye: Vec3, point: Vec3| {
        let there = planning.covers(view.clock, t, eye, point);
        #[cfg(test)]
        if there {
            smoke::tally::add(bot.team, smoke::tally::Event::CloudThere);
        }
        there
    };
    // Not running a gap already: a bot holding a sprint is across before the cloud forms (0.7 s), as a player sprinting
    // a gap does not stop to smoke it.
    let sprinting = bot.sent_keys & (key::FORWARD | key::SPRINT) == key::FORWARD | key::SPRINT;
    // A short gap is sprinted, not smoked: the route a shooter at `eye` sees from the crossing on, 1 m steps, must run at
    // least `lane_open_m` (what a sprint covers in a shooter's answer).
    let open_from = |eyes: &[Vec3], crossing_s: f32| -> bool {
        let Some((route, _)) = bot.route.as_ref() else {
            return false;
        };
        let heights = bot.motor.heights();
        let open_end = (route.length() - crossing_s).min(LANE_OPEN_LOOK_M);
        let open_m = (1..)
            .map(|k| k as f32)
            .take_while(|&d| d <= open_end)
            .take_while(|&d| {
                let p = route.at(crossing_s + d, heights) + chest_over;
                eyes.iter().all(|&eye| tactics.sees(eye, p))
            })
            .last()
            .unwrap_or(0.0);
        open_m >= t.lane_open_m.get()
    };
    // [A291] The crossing's stretch: chest points of the route from the crossing on, 1 m steps out to `stretch_m`, that
    // every eye in `eyes` sees.
    let stretch_of = |eyes: &[Vec3], crossing_s: f32, stretch_m: f32| -> Vec<Vec3> {
        let Some((route, _)) = bot.route.as_ref() else {
            return Vec::new();
        };
        let heights = bot.motor.heights();
        let end = (route.length() - crossing_s).min(stretch_m);
        (0..)
            .map(|k| k as f32)
            .take_while(|&d| d <= end)
            .map(|d| route.at(crossing_s + d, heights) + chest_over)
            .filter(|&p| eyes.iter().all(|&eye| tactics.sees(eye, p)))
            .collect()
    };
    // The smoke on the line from `eyes[0]` to the crossing: by `smoke.aim_point` (A291).
    let plan_line = |eyes: &[Vec3], crossing_s: f32, crossing: Vec3, for_use: SmokeUse| -> Option<(smoke::SmokePlan, Vec<Vec3>)> {
        let stretch = stretch_of(eyes, crossing_s, t.aim_point.stretch_m());
        let planned = smoke::smoke_aimed(&reach, eyes[0], crossing, &stretch, thin, for_use, Some(t.aim_point))
            .map(|plan| (plan, stretch));
        // [A291 `smoke.shooter_spot`] No landing covers his line: a smoke on his own spot, if a throw rests there.
        let planned = planned.or_else(|| {
            let spot = smoke::smoke_on_shooter(&reach, eyes[0], crossing, for_use, t.shooter_spot)?;
            #[cfg(test)]
            smoke::tally::add(bot.team, smoke::tally::Event::ShooterSpotPlan);
            Some((spot, Vec::new()))
        });
        // [A291] A held lane whose line no landing covers: no smoke, counted by the shooter's height to the crossing.
        #[cfg(test)]
        if planned.is_none() {
            let height = smoke::Height::of(eyes[0], crossing + chest_over);
            smoke::tally::height_no_plan(bot.team, height);
            smoke::tally::no_plan_reason(bot.team, height, smoke::NoPlan::of(&reach, eyes[0], crossing));
        }
        planned
    };
    // [fix-team 5 T6 `skill.tactics.smoke`] Hoist per-life self-smoke allowance so low/mid-skill lives
    // skip expensive self-smoke planning (`sniper`, `proactive_sniper`, `lane`, `breach_smoke`) while
    // keeping `SmokeUse::ObjectiveActor` team throws active.
    let can_self_smoke = tuning.skill.tactics.is_none_or(|skill_tactics| {
        signals::life_uses(
            bot.life_key,
            crate::v026g::bots::tuning::Tactic::Smoke,
            skill_tactics.share(crate::v026g::bots::tuning::Tactic::Smoke, bot.skill),
        )
    });
    // Against a sniper that outranges its weapon (play 11's matchup), sensed where he is within `lane_sensed_ms`:
    // behind cover, smoke the crossing ahead on the route; caught in the open (and not already running to cover),
    // smoke our own exposed line defensively instead of self-cancelling.
    // Not a sniper the kill feed showed dead since (or just before) it sensed him: a human reads the feed and smokes no dead
    // man's line. Without this, 2 of 23 anti-sniper smokes went against a sniper already dead (`h2h-sniper-final-20261030T0807`,
    // class d); a death before the window is an earlier life of his.
    let outranged = can_self_smoke
        .then(|| {
            bot.reflex.outranged_by().filter(|out| {
                view.clock.saturating_sub(out.seen_at) <= t.lane_sensed_ms
                    && !smoke::died_since(&view.deaths, out.who, out.seen_at, t.lane_sensed_ms)
            })
        })
        .flatten();
    let sniper_crossing = outranged.and_then(|out| {
        let eyes = sniper_eyes(me.feet, out, t.sniper_eye_spread_m.get());
        let in_his_sight = eyes.iter().any(|&e| tactics.sees(e, me.feet + chest_over));
        if sprinting {
            #[cfg(test)]
            smoke::tally::add(bot.team, smoke::tally::Event::SprintSkip);
            return None;
        }
        if in_his_sight {
            if bot.reflex.cover_state() == "hiding" {
                return None;
            }
            let crossing_s = bot.route.as_ref().map_or(0.0, |(route, _)| route.walked());
            log::debug!(
                "smoke: bot {} planning open-ground AntiSniper smoke against player {}",
                bot.place,
                out.who
            );
            return Some((out, eyes, crossing_s, me.feet, true));
        }
        crossing_of(&|p| eyes.iter().all(|&e| tactics.sees(e, p + chest_over)))
            .map(|(s, crossing)| (out, eyes, s, crossing, false))
    });
    #[cfg(test)]
    if let Some((out, ..)) = sniper_crossing {
        smoke::tally::sniper_crossing(bot.place, out.who, view.clock);
    }
    let sniper = || {
        if bot.reflex.sniper_smokes() >= t.snipers_a_life {
            return None;
        }
        let (out, eyes, crossing_s, crossing, in_his_sight) = sniper_crossing?;
        let eye = eyes[0];
        let chest = crossing + chest_over;
        let exposed_enough = if in_his_sight {
            bot.route.is_none() || open_from(&eyes, crossing_s)
        } else {
            open_from(&eyes, crossing_s)
        };
        if smoke_there(eye, chest) || !exposed_enough {
            return None;
        }
        #[cfg(test)]
        smoke::tally::sniper_candidate(bot.place, out.who, eye, crossing);
        plan_line(&eyes, crossing_s, crossing, SmokeUse::AntiSniper).map(|(plan, stretch)| {
            let why = format!(
                "player {}, a sniper at ({:.1}, {:.1}, {:.1}) out of its reach, crossing at ({:.1}, {:.1}, {:.1})",
                out.who, out.at.x, out.at.y, out.at.z, crossing.x, crossing.y, crossing.z
            );
            // [A208] Behind cover, hold short until the cloud blooms; when caught
            // in the open, throw defensively without freezing in his line of sight.
            let hold = (!in_his_sight)
                .then(|| hold_short(crossing_s, &|p| eyes.iter().any(|&e| tactics.sees(e, p + chest_over))));
            (plan, why, eye, hold, Some(out.who), stretch)
        })
    };
    let mut sniper = sniper();
    #[cfg(test)]
    if outranged.is_some() {
        smoke::tally::add(
            bot.team,
            if sniper.is_some() { smoke::tally::Event::Outranged } else { smoke::tally::Event::OutrangedNoPlan },
        );
    }
    // Across the first held lane its route enters ahead, before it steps in.
    let lane = || {
        if !can_self_smoke || bot.smoke_threat.is_empty() || bot.lanes.is_empty() || bot.reflex.lane_smokes() >= t.lanes_a_life {
            return None;
        }
        let grid = &tactics.world.grid;
        // Not in the lane already, and not running it already.
        if bot.smoke_threat.exposed_at(grid, me.feet) {
            return None;
        }
        if sprinting {
            #[cfg(test)]
            smoke::tally::add(bot.team, smoke::tally::Event::SprintSkip);
            return None;
        }
        let (crossing_s, crossing) = crossing_of(&|p| bot.smoke_threat.exposed_at(grid, p))?;
        // The shooter known to be there now, with a line onto the crossing.
        let chest = crossing + chest_over;
        let now_there = |sensed: u32| view.clock.saturating_sub(sensed) <= t.lane_sensed_ms;
        let held = bot
            .lanes
            .iter()
            .filter(|l| l.sensed.is_some_and(now_there) && l.at.distance_xz(crossing) <= l.reach_m)
            .filter(|l| tactics.sees(camper_eye(l.at), chest))
            .min_by(|a, b| a.at.distance_xz(crossing).total_cmp(&b.at.distance_xz(crossing)))?;
        // A lane a cloud already covers (a mate's smoke, in plain sight) needs no second one.
        if smoke_there(camper_eye(held.at), chest) {
            return None;
        }
        if !open_from(&[camper_eye(held.at)], crossing_s) {
            return None;
        }
        plan_line(&[camper_eye(held.at)], crossing_s, crossing, SmokeUse::CrossLane).map(|(plan, stretch)| {
            let why = format!(
                "the lane of player {} at ({:.1}, {:.1}, {:.1}), crossing at ({:.1}, {:.1}, {:.1})",
                held.shooter, held.at.x, held.at.y, held.at.z, crossing.x, crossing.y, crossing.z
            );
            // [A208] Short of it, out of the held lanes.
            let hold = Some(hold_short(crossing_s, &|p| bot.smoke_threat.exposed_at(grid, p)));
            (plan, why, camper_eye(held.at), hold, Some(held.shooter), stretch)
        })
    };
    // Bounded assault smoke planner shared by Breach and Push escorts: prefers >= 9 m threat
    // clearance (`smoke_assault_fast`), falls back to screening the held spot (`smoke_on`),
    // then bounded close mid-line coverage for short back-walled holds (`smoke_assault_close`).
    let plan_assault = |eye: Vec3, crossing: Vec3, chest: Vec3, for_use: SmokeUse| {
        smoke::smoke_assault_fast(&reach, eye, crossing, me.feet, thin, for_use)
            .or_else(|| {
                smoke::smoke_on(&reach, eye, chest, for_use)
                    .filter(|p| p.covers_m > thin + smoke::PLAN_MARGIN_M)
            })
            .or_else(|| smoke::smoke_assault_close(&reach, eye, crossing, me.feet, thin, for_use))
    };
    // Coordinated Breach execute smoke (`SmokeUse::Breach`): a Breach crosser or pinner carrying
    // smoke screens the held spot during Gather or Go (max 1 smoke per Breach via `smoke_claimed`),
    // exempt from `can_self_smoke` skill throttling alongside `SmokeUse::ObjectiveActor`.
    let breach_smoke = || {
        if sprinting {
            return None;
        }
        let (b, role) = super::breach::role_in(&knowledge.breaches, bot.place)?;
        if !matches!(b.phase, super::breach::Phase::Gather { .. } | super::breach::Phase::Go { .. }) {
            return None;
        }
        let held = knowledge.threat.held.iter().find(|l| l.id == b.spot)?;
        let sensed = held.seen?;
        if view.clock.saturating_sub(sensed) > smoke::FAIR_SENSED_MS
            || smoke::died_since(&view.deaths, b.shooter, sensed, smoke::FAIR_SENSED_MS)
        {
            return None;
        }
        let eye = camper_eye(b.at);
        let crossing = match role {
            super::breach::BreachRole::Crosser(i) => b.crossers[i].cover,
            super::breach::BreachRole::Pinner => b.from(),
        };
        let chest = crossing + chest_over;
        if smoke_there(eye, chest) {
            return None;
        }
        let stretch = vec![chest];
        let plan = plan_assault(eye, crossing, chest, SmokeUse::Breach)?;
        let why = format!(
            "Breach on spot {} ({:?}) against player {} at ({:.1}, {:.1}, {:.1})",
            b.spot, role, b.shooter, b.at.x, b.at.y, b.at.z
        );
        log::debug!("smoke: bot {} planning SmokeUse::Breach for spot {} ({:?}) at {now} ms", bot.place, b.spot, role);
        Some((plan, why, eye, None, Some(b.shooter), stretch))
    };
    // Shared assault smoke builder for `Push` escorts and `TdmStrike` members: uses active `HeldLine`
    // covering `anchor` first, falling back to nearest living team `Track::own` (<= 10 s, 14..=45 m)
    // verified by 1 ray after the anti-duel-blinding guard (`fighting` teammate within 22 m aborts).
    let assault_smoke_for = |anchor: Vec3, label: &str, role_name: &str| {
        const TRACK_MAX_AGE_MS: u32 = 10_000;
        const TRACK_MIN_M: f32 = 14.0;
        const TRACK_MAX_M: f32 = 45.0;
        const DUEL_GUARD_M: f32 = 22.0;

        let grid = &tactics.world.grid;
        let crossing = grid.locate(anchor, 1.5).map_or(anchor, |n| grid.position(n));
        let chest = crossing + chest_over;
        let held = knowledge
            .threat
            .held
            .iter()
            .filter(|l| {
                l.seen.is_some_and(|sensed| {
                    view.clock.saturating_sub(sensed) <= smoke::FAIR_SENSED_MS
                        && !smoke::died_since(&view.deaths, l.shooter, sensed, smoke::FAIR_SENSED_MS)
                }) && l.at.distance_xz(crossing) <= l.reach_m
            })
            .filter(|l| tactics.sees(camper_eye(l.at), chest))
            .min_by(|a, b| a.at.distance_xz(crossing).total_cmp(&b.at.distance_xz(crossing)));

        let (shooter, threat_at) = if let Some(line) = held {
            (line.shooter, line.at)
        } else {
            let (enemy_who, track_at) = bot
                .memory
                .tracks()
                .iter()
                .filter_map(|t| {
                    let (at, sensed) = t.own?;
                    if now.saturating_sub(sensed) > TRACK_MAX_AGE_MS
                        || !view.place(t.who).is_some_and(|p| p.alive && p.team != bot.team)
                        || smoke::died_since(&view.deaths, t.who, sensed, TRACK_MAX_AGE_MS)
                    {
                        return None;
                    }
                    let dist = at.distance_xz(crossing);
                    (TRACK_MIN_M..=TRACK_MAX_M).contains(&dist).then_some((t.who, at, dist))
                })
                .min_by(|a, b| a.2.total_cmp(&b.2))
                .map(|(who, at, _)| (who, at))?;
            // Anti-duel-blinding guard (0 rays): never smoke a teammate actively dueling that enemy within 22 m.
            if knowledge.fighting.iter().any(|f| {
                f.enemy == enemy_who
                    && view
                        .place(f.mate)
                        .is_some_and(|m| m.alive && m.feet.distance_xz(track_at) <= DUEL_GUARD_M)
            }) {
                return None;
            }
            if !tactics.sees(camper_eye(track_at), chest) {
                return None;
            }
            (enemy_who, track_at)
        };

        let eye = camper_eye(threat_at);
        if smoke_there(eye, chest) {
            return None;
        }
        if knowledge.smoke_claimed(bot.place, crossing, eye, now, 15.0, t.claim_ms) {
            return None;
        }
        let stretch = vec![chest];
        let plan = plan_assault(eye, crossing, chest, SmokeUse::ObjectiveActor)?;
        let why = format!(
            "{role_name} screening {label} from player {shooter} at ({:.1}, {:.1}, {:.1}), crossing at ({:.1}, {:.1}, {:.1})",
            threat_at.x, threat_at.y, threat_at.z, crossing.x, crossing.y, crossing.z
        );
        log::debug!(
            "smoke: {role_name} {} planning SmokeUse::ObjectiveActor on {label} against player {shooter} at {now} ms",
            bot.place,
        );
        Some((plan, why, eye, None, Some(shooter), stretch))
    };
    // Coordinated Push escort smoke (`SmokeUse::ObjectiveActor`): scoped strictly to active Push
    // escorts during `Push::Commit` or `Push::Home` so global smoke rate stays bounded; max one
    // smoke per push target/exit via `smoke_claimed` and `smoke_there`.
    let push_escort_smoke = || {
        if tuning.mods.push.is_none() || sprinting || !view.objective().has_items() {
            return None;
        }
        let (anchor, label) = match &knowledge.push {
            super::push::Push::Commit { target, escorts, .. } if escorts.contains(&bot.place) => {
                (target.at(), "push target")
            }
            super::push::Push::Home { carrier, escorts, .. } if escorts.contains(&bot.place) => {
                let him = view.place(*carrier).filter(|p| p.alive)?;
                let home = view.container_of(bot.team).map(|c| c.at)?;
                let left = him.feet.distance_xz(home);
                let exit = if left > 1.0 {
                    let f = (left.min(8.0) / left).min(1.0);
                    Vec3::new(
                        him.feet.x + (home.x - him.feet.x) * f,
                        him.feet.y,
                        him.feet.z + (home.z - him.feet.z) * f,
                    )
                } else {
                    him.feet
                };
                (exit, "push carrier exit")
            }
            _ => return None,
        };
        assault_smoke_for(anchor, label, "Push escort")
    };
    // Coordinated TDM strike assault smoke (`SmokeUse::ObjectiveActor`): screens the committed strike
    // anchor (`TdmStrike::Commit`) against a `HeldLine` or team-sensed `Track::own` threat (`14..=45 m`),
    // honoring the same anti-duel-blinding guard (`22 m`) and 3-probe `smoke_assault_fast`.
    let tdm_strike_smoke = || {
        if tuning.tdm.strike.is_none() || sprinting {
            return None;
        }
        let anchor = match &knowledge.tdm_strike {
            super::tdm_strike::TdmStrike::Commit { anchor, members, .. } if members.contains(&bot.place) => *anchor,
            _ => return None,
        };
        assault_smoke_for(anchor, "strike anchor", "TdmStrike")
    };
    // Proactive smoke-to-cross against a long-range sniper/camper's active `HeldLine`: when
    // `smoke.anti_sniper` is ON and our upcoming route intersects a known long-range (`>= 28 m`)
    // killer's lane `6..=18 m` ahead, place smoke on the crossing choke (`~40-60%` toward the
    // sniper's line, `8-16 m` ahead of us) instead of at his distant feet. Strictly O(1) geometric
    // pre-filter over `knowledge.threat.held` (zero raycasts unless a candidate matches).
    let proactive_sniper = || {
        if !can_self_smoke
            || sprinting
            || bot.reflex.target().is_some()
            || bot.reflex.sniper_smokes() >= t.snipers_a_life
            || knowledge.threat.held.is_empty()
        {
            return None;
        }
        let (route, _) = bot.route.as_ref()?;
        let heights = bot.motor.heights();
        let start = route.walked();
        let route_len = route.length();
        if route_len <= start + 6.0 {
            return None;
        }
        const PROBE_OFFSETS: [f32; 7] = [6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0];
        let mut best: Option<(&super::threat::HeldLine, f32, Vec3)> = None;
        for line in &knowledge.threat.held {
            if line.kills < 1 || line.battery.is_some() || line.at.distance_xz(me.feet) < 28.0 {
                continue;
            }
            let Some(sensed) = line.seen else {
                continue;
            };
            if view.clock.saturating_sub(sensed) > smoke::FAIR_SENSED_MS
                || smoke::died_since(&view.deaths, line.shooter, sensed, smoke::FAIR_SENSED_MS)
            {
                continue;
            }
            if line.covers(me.feet) {
                continue;
            }
            let crossing = PROBE_OFFSETS.into_iter().find_map(|d| {
                let s = start + d;
                if s > route_len {
                    return None;
                }
                let p = route.at(s, heights);
                line.covers(p).then_some((s, p))
            });
            let Some((crossing_s, crossing)) = crossing else {
                continue;
            };
            if best.is_none_or(|(_, best_s, _)| crossing_s < best_s) {
                best = Some((line, crossing_s, crossing));
            }
        }
        let (line, crossing_s, crossing) = best?;
        let eye = camper_eye(line.at);
        let chest = crossing + chest_over;
        if smoke_there(eye, chest) {
            return None;
        }
        if knowledge.smoke_claimed(bot.place, crossing, eye, now, t.claim_m.get(), t.claim_ms) {
            return None;
        }
        if !tactics.sees(eye, chest) {
            return None;
        }
        let plan = smoke::smoke_to_cross(&reach, eye, crossing, me.feet, thin, SmokeUse::AntiSniper)?;
        let hold = Some(hold_short(crossing_s, &|p| line.covers(p)));
        let why = format!(
            "proactive crossing choke against held sniper player {} at ({:.1}, {:.1}, {:.1}), crossing at ({:.1}, {:.1}, {:.1})",
            line.shooter, line.at.x, line.at.y, line.at.z, crossing.x, crossing.y, crossing.z
        );
        log::debug!(
            "smoke: bot {} planning proactive smoke-to-cross against held sniper {} -> landing ({:.1}, {:.1}, {:.1}) at {now} ms",
            bot.place,
            line.shooter,
            plan.at.x,
            plan.at.y,
            plan.at.z
        );
        Some((plan, why, eye, hold, Some(line.shooter), vec![chest]))
    };
    // Steal-cover smoke on the spawn-facing side of the enemy battery container (`Raid`, `Sneak`,
    // `LateDenial`): pure O(1) spawn-centroid vector math, zero extra raycasts, deduped via
    // `smoke_claimed` and active clouds within 12 m (max 1 smoke per raid steal).
    let enemy_container_smoke = || {
        if sprinting || !view.objective().has_items() {
            return None;
        }
        let assigned_steal = bot.assignment.as_ref().is_some_and(|a| {
            matches!(
                a.kind,
                PlayKind::Raid | PlayKind::Sneak | PlayKind::LateDenial
            )
        });
        if !assigned_steal {
            return None;
        }
        let enemy_team = 1 - (bot.team & 1);
        let enemy_box = view.container_of(enemy_team)?;
        if enemy_box.batteries == 0 {
            return None;
        }
        let box_dist = me.feet.distance_xz(enemy_box.at);
        if !(6.0..=26.0).contains(&box_dist) {
            return None;
        }
        let enemy_spawns = tactics
            .world
            .map
            .spawns
            .iter()
            .filter(|s| match bot.side {
                Some(own) => s.team != own,
                None => s.team == i32::from(enemy_team),
            })
            .map(|s| s.position);
        let target = smoke::enemy_container_smoke_target(enemy_box.at, enemy_spawns);
        if !(4.0..=28.0).contains(&me.feet.distance_xz(target)) {
            return None;
        }
        let against = enemy_box.at + chest_over;
        if planning.all().iter().any(|c| c.centre.distance_xz(target) <= 12.0) {
            return None;
        }
        if knowledge.smoke_claimed(bot.place, target, against, now, 12.0, t.claim_ms) {
            return None;
        }
        let plan = smoke::smoke_on(&reach, target + chest_over, against, SmokeUse::ObjectiveActor)
            .or_else(|| smoke::smoke_on(&reach, against, against, SmokeUse::ObjectiveActor))?;
        if planning.all().iter().any(|c| c.centre.distance_xz(plan.at) <= 12.0)
            || knowledge.smoke_claimed(bot.place, plan.at, against, now, 12.0, t.claim_ms)
        {
            return None;
        }
        let why = format!(
            "steal cover on enemy container ({} batteries) at ({:.1}, {:.1}, {:.1}) facing enemy spawn",
            enemy_box.batteries, enemy_box.at.x, enemy_box.at.y, enemy_box.at.z
        );
        log::debug!(
            "smoke: bot {} planning enemy-container steal smoke at ({:.1}, {:.1}, {:.1}) (box at {:.1}, {:.1}, {:.1}) at {now} ms",
            bot.place,
            plan.at.x,
            plan.at.y,
            plan.at.z,
            enemy_box.at.x,
            enemy_box.at.y,
            enemy_box.at.z
        );
        Some((plan, why, against, None, None, vec![against]))
    };
    // [own base] The rules in their order, each plan judged against the team's own container and its batteries lying
    // loose ([`smoke::OverOwnBase`]: refused when its cloud would hold one against a shooter within `exposed_m` of it);
    // a refused plan leaves the next rule to try, and none at all leaves the bot to its play (another crossing later, a
    // frag, the wait, the team's job).
    let exposed_m = tuning.number(PlayKind::Collect, "exposed_m");
    let own: Vec<(smoke::OwnSpot, Vec3)> = view
        .container_of(bot.team)
        .map(|c| (smoke::OwnSpot::Container, c.at))
        .into_iter()
        // Where the team knows a stolen battery lies (its HUD or a bot's sight, as Collect's `battery_lying`): a battery the
        // thief drops is on his team's HUD only, so the world's own state is the batteries cheat's.
        .chain(knowledge.thefts.iter().filter_map(|theft| {
            let at = if tuning.cheats.batteries {
                match view.batteries.get(theft.battery) {
                    Some(BatteryState::Free(at)) => Some(*at),
                    _ => None,
                }
            } else {
                knowledge.battery(theft.battery).map(|known| known.at)
            };
            at.map(|at| (smoke::OwnSpot::Battery(theft.battery), at))
        }))
        .collect();
    enum SmokeCheck {
        AntiSniper,
        Breach,
        ProactiveAntiSniper,
        HeldLane,
        PushEscort,
        TdmStrike,
        EnemyContainer,
    }
    let checks = [
        (SmokeCheck::AntiSniper, smoke::SmokeRule::AntiSniper),
        (SmokeCheck::Breach, smoke::SmokeRule::HeldLane),
        (SmokeCheck::ProactiveAntiSniper, smoke::SmokeRule::AntiSniper),
        (SmokeCheck::HeldLane, smoke::SmokeRule::HeldLane),
        (SmokeCheck::PushEscort, smoke::SmokeRule::OurCarrier),
        (SmokeCheck::TdmStrike, smoke::SmokeRule::HeldLane),
        (SmokeCheck::EnemyContainer, smoke::SmokeRule::OurCarrier),
    ];
    let mut chosen = None;
    let mut refused = None;
    for (check, rule) in checks {
        let found = match check {
            SmokeCheck::AntiSniper => sniper.take(),
            SmokeCheck::Breach => breach_smoke(),
            SmokeCheck::ProactiveAntiSniper => proactive_sniper(),
            SmokeCheck::HeldLane => lane(),
            SmokeCheck::PushEscort => push_escort_smoke(),
            SmokeCheck::TdmStrike => tdm_strike_smoke(),
            SmokeCheck::EnemyContainer => enemy_container_smoke(),
        };
        let Some(found) = found else {
            continue;
        };
        let (plan, _, against, _, threat, _) = &found;
        match smoke::OverOwnBase::of(&grenade.cloud, plan.at, *against, me.feet, &own, exposed_m) {
            Some(over) => {
                refused.get_or_insert((rule, over, plan.at, *threat));
            }
            None => {
                // Check mate smoke claims inside the priority loop so an already-claimed high-priority
                // plan does not shadow lower-priority unclaimed smoke plans.
                if knowledge.smoke_claimed(bot.place, plan.at, *against, now, t.claim_m.get(), t.claim_ms) {
                    #[cfg(test)]
                    smoke::tally::add(bot.team, smoke::tally::Event::ClaimRefused);
                    continue;
                }
                chosen = Some(found);
                break;
            }
        }
    }
    if bot.own_base_smokes.think(refused.map(|(rule, over, _, threat)| (rule, over.spot, threat)))
        && let Some((rule, over, cloud, threat)) = refused
    {
        let (at, shooter) = (over.at, threat.map_or("unknown".to_string(), |p| p.to_string()));
        bot.note(
            notes,
            now,
            format!(
                "refuses a smoke ({}): its cloud at ({:.1}, {:.1}, {:.1}) would hold our {} at ({:.1}, {:.1}, {:.1}), \
                 player {shooter} {:.1} m from it, the thrower {:.1} m",
                rule.name(),
                cloud.x,
                cloud.y,
                cloud.z,
                over.spot,
                at.x,
                at.y,
                at.z,
                over.shooter_m,
                over.thrower_m
            ),
        );
    }
    let Some((plan, why, against, hold, threat, stretch)) = chosen else {
        return;
    };
    // [fix-team 5 T6 `skill.tactics.smoke`] A smoke for itself (across a lane, against a sniper) only on
    // the lives its skill gives one; team-coordinated objective and breach executes stay active.
    if !matches!(plan.for_use, smoke::SmokeUse::ObjectiveActor | smoke::SmokeUse::Breach) && !can_self_smoke {
        log::debug!("player {} at {now} ms: no smoke of its own this life (skill {:.2})", bot.place, bot.skill);
        return;
    }
    #[cfg(not(test))]
    let _ = stretch;
    // [A208] Its cloud first: the hold after the launch (`smoke.wait_for_cloud`).
    let wait = hold.and_then(|hold| smoke::CloudWait::of(t, &reach.grenade, plan.line, threat, smoke::WaitsFor::Own(plan.for_use), hold));
    if bot.reflex.start_smoke(plan, now, wait) {
        knowledge.claim_smoke(know::SmokeClaim { who: bot.place, at: plan.at, against, time: now });
        #[cfg(test)]
        {
            smoke::tally::set_role(bot.role.map_or(0, |role| role as usize));
            smoke::tally::begun(bot.team, plan.for_use);
            let landing = smoke::Landing::of(&reach, &plan, &stretch, thin);
            let height = smoke::Height::of(plan.line.eye, plan.line.target);
            smoke::tally::landed(bot.place, bot.team, plan.for_use, threat, now, landing, height);
            if let Some(shooter) = threat {
                smoke::tally::shooter_watch(bot.team, shooter, landing.on_shooter, now);
            }
            if plan.for_use == SmokeUse::AntiSniper {
                smoke::tally::sniper_smoked(bot.place);
                smoke::tally::sniper_begun(bot.place, bot.team, now);
            }
        }
        let at = plan.at;
        bot.note(
            notes,
            now,
            format!(
                "decides a smoke for {:?}: {why}; placed by {}; to land at ({:.1}, {:.1}, {:.1}), covering {:.1} m of the line",
                plan.for_use,
                plan.placed_by.name(),
                at.x,
                at.y,
                at.z,
                plan.covers_m
            ),
        );
    }
}

/// The six candidate eye positions of a sensed outranging sniper, built purely
/// from his sensed position and posture (`out.crouched`) without reading live
/// `MatchView` state.
fn sniper_eyes(me_feet: Vec3, out: reflex::OutrangedBy, spread: f32) -> [Vec3; 6] {
    let at = out.at;
    let up = super::view::eye_height(out.crouched, 0.0, 0.0);
    let eye = at + Vec3::new(0.0, up, 0.0);
    let (dx, dz) = (me_feet.x - at.x, me_feet.z - at.z);
    let length = dx.hypot(dz).max(1e-3);
    let side = Vec3::new(-dz / length, 0.0, dx / length) * spread;
    let along = Vec3::new(dx / length, 0.0, dz / length) * spread;
    let low = Vec3::new(0.0, super::view::eye_height(true, 0.0, 0.0) - up, 0.0);
    let crouch = if out.crouched { Vec3::ZERO } else { low };
    [eye, eye + side, eye - side, eye + along, eye - along, eye + crouch]
}

/// The reflex thinks (`Reflex::think_with`) on what the bot remembers; its throw notes and the hit it felt from a direction alone.
pub(super) fn react(
    due: &Due,
    bot: &mut Bot,
    state: &mut TeamState,
    (weapons, shots): (&[Option<reflex::WeaponKind>], &[Option<reflex::EnemyShot>]),
    notes: &mut Vec<Note>,
) {
    let Due {
        now,
        view,
        me,
        tactics,
        tuning,
    } = *due;
    let skill = bot.skill;
    bot.memory.set_sight_target(bot.reflex.target());
    let in_push_commit = (matches!(state.knowledge.push, super::push::Push::Commit { .. })
        && state.knowledge.push.role(bot.place).is_some())
        || state.knowledge.tdm_strike.is_committed(bot.place);
    let mate_fighting_same = bot.reflex.target().is_some_and(|enemy| {
        state
            .knowledge
            .fighting
            .iter()
            .any(|f| f.mate != bot.place && f.enemy == enemy)
    });
    let target_flushed = bot.reflex.target().is_some_and(|enemy| {
        state.knowledge.threat.is_shooter_flushed(enemy, now)
            || bot
                .memory
                .tracks()
                .iter()
                .find(|t| t.who == enemy && t.source.own())
                .is_some_and(|t| state.knowledge.zone_flushed(t.at, now, threat::AREA_M))
    });
    let target_vulnerable = bot
        .reflex
        .target()
        .is_some_and(|enemy| state.knowledge.vulnerable_for(enemy, now).is_some());
    let pinning_target = state
        .knowledge
        .threat
        .jobs
        .iter()
        .find(|j| j.pinner.is_some_and(|p| p.place == bot.place))
        .filter(|j| {
            j.flanker
                .is_some_and(|f| view.place(f.place).is_some_and(|p| p.alive))
        })
        .and_then(|j| state.knowledge.threat.line(j.spot).map(|l| l.shooter))
        .or_else(|| {
            super::breach::role_in(&state.knowledge.breaches, bot.place).and_then(|(b, role)| {
                (role == super::breach::BreachRole::Pinner
                    && matches!(
                        b.phase,
                        super::breach::Phase::Go { .. } | super::breach::Phase::Hold { .. }
                    ))
                .then_some(b.shooter)
            })
        })
        .or_else(|| match &state.knowledge.tdm_strike {
            super::tdm_strike::TdmStrike::Commit { target, members, .. }
                if members.first() == Some(&bot.place)
                    && members
                        .iter()
                        .skip(1)
                        .any(|&m| view.place(m).is_some_and(|p| p.alive)) =>
            {
                Some(target.enemy())
            }
            _ => None,
        })
        .or_else(|| match &state.knowledge.push {
            super::push::Push::Commit { target, escorts, .. }
                if escorts.contains(&bot.place)
                    && me.feet.distance_xz(target.at())
                        <= tuning.mods.push.map_or(25.0, |r| r.group_m) =>
            {
                let group_m = tuning.mods.push.map_or(25.0, |r| r.group_m);
                bot.reflex.last_fire_target(now, 4_000).or_else(|| {
                    state
                        .knowledge
                        .threat
                        .held
                        .iter()
                        .find(|l| l.at.distance_xz(target.at()) <= group_m)
                        .map(|l| l.shooter)
                })
            }
            _ => None,
        });
    let tempo = reflex::CombatTempo {
        in_push_commit,
        mate_fighting_same,
        target_flushed,
        target_vulnerable,
        pinning_target,
        behind_late: state.signals.behind_late(),
        time_left_s: state.signals.time_left_s,
    };
    let worn = std::sync::Arc::clone(&bot.features.crossing.armour);
    let armour = move |hit_box: &str| worn.against(hit_box, "ranged");
    let sit = reflex::Situation {
        view,
        tactics: Some(tactics),
        team: Some(&state.knowledge),
        side: bot.side,
        partner: bot.partner,
        weapon: bot.weapon(weapons, tuning),
        weapons,
        shots,
        // [FT1] Its own pools, and its armour against a hit on a box, its kit in use's (the zones' armour holds the worn
        // items).
        pools: bot.features.stock.pools,
        armour: &armour,
        retreat: Some(reflex::Retreat {
            margin_m: tuning.avoid.margin_m,
            told_ms: tuning.avoid.told_ms.1,
        }),
        cover: Some(tuning.cover.rule()),
        hit_source: bot.fight_hit_source,
        tempo,
    };
    // A bullet that hit it, a limb's too (the hit marker and the stagger), as the world last showed: [Gap 14] an enemy's.
    bot.reflex.bullet_hit(bot.fight_hit_ms);
    // [fix-team 5 T7] The held-spot frag's share at its skill.
    bot.reflex.set_held_frag_share(tuning.skill.tactics.map_or(1.0, |t| t.share(crate::v026g::bots::tuning::Tactic::Frags, bot.skill)));
    bot.reflex
        .think_with(me, &sit, &bot.memory, now, &tuning.aim, skill, &mut bot.rng);
    for text in bot.reflex.take_throw_notes() {
        bot.note(notes, now, text);
    }
    for text in bot.reflex.take_debug_notes() {
        log::debug!("player {} (the server's bot) at {now} ms: {text}", bot.place);
    }
    for text in bot.reflex.take_smoke_notes() {
        bot.note(notes, now, text);
    }
    smoke_react(due, bot, notes);
    for text in bot.reflex.take_worth_notes() {
        bot.note(notes, now, text);
    }
    // A push on a hurt enemy: the team's cap on it counts this bot while it goes on, and not after.
    match bot.reflex.pushing() {
        Some((victim, until)) => state.knowledge.wounds.push_claim(victim, bot.place, until),
        None => state.knowledge.wounds.push_release(bot.place),
    }
    smoke_uses(due, bot, &mut state.knowledge, notes);
    // A grenade decided on: its place is the team's to skip for a while.
    if let Some(at) = bot.reflex.take_throw_claim() {
        state.knowledge.claim_throw(bot.place, at, now);
    }
    // A frag actually released toward a held spot (or within its area): mark that HeldLine flushed
    // using the frag's exact detonation timestamp (`blast_at`) so Breach crossers and teammates
    // swing strictly after detonation on both quick and cooked throws.
    if let Some((spot_id, at, blast_at)) = bot.reflex.take_flushed_frag() {
        note_held_line_flushed(
            &mut state.features.threat.spots,
            &mut state.knowledge.threat,
            spot_id,
            at,
            blast_at,
        );
        state.knowledge.note_flushed_zone(at, blast_at);
    }
    // Hit from a direction alone (the HUD's marker): its callout.
    if let Some((at, bearing)) = bot.reflex.take_hit_note() {
        state.knowledge.shots_from.push(know::ShotFrom {
            by: bot.place,
            at,
            bearing,
            time: now + tuning.sense.callout_ms,
        });
    }
}

/// Marks the target `HeldLine` (or any held line within `threat::AREA_M` and `2.5 m` vertically of
/// `at`) flushed in both `ThreatSpots` and the current `Picture` snapshot (O(1), zero heap allocations).
fn note_held_line_flushed(
    spots: &mut threat::ThreatSpots,
    picture: &mut Arc<threat::Picture>,
    spot_id: Option<u32>,
    at: Vec3,
    blast_at: u32,
) {
    let mut matched: [Option<u32>; 4] = [None; 4];
    let mut n = 0usize;
    if let Some(id) = spot_id {
        matched[0] = Some(id);
        n = 1;
    } else {
        for line in &picture.held {
            if line.at.distance_xz(at) <= threat::AREA_M
                && (line.at.y - at.y).abs() <= 2.5
                && n < matched.len()
            {
                matched[n] = Some(line.id);
                n += 1;
            }
        }
    }
    if n == 0 {
        return;
    }
    let pic = Arc::make_mut(picture);
    for id in matched[..n].iter().flatten().copied() {
        spots.note_flushed(id, blast_at);
        pic.note_flushed(id, blast_at);
    }
}

/// The last resort ([`stuck::SelfKill`]): a bot with nothing left to try, 60 s on, in no fight and carrying nothing, kills itself
/// (`Encoder::self_kill`), as the owner decided; the facts are read here once, the rules are `stuck::self_kill_step`'s.
pub(super) fn self_kill(due: &Due, bot: &mut Bot, state: &mut TeamState, notes: &mut Vec<Note>) {
    let Due {
        now,
        view,
        me,
        tuning,
        ..
    } = *due;
    if tuning.unstick.suicide_after_ms.is_none() && bot.self_kill == stuck::SelfKill::default() {
        return;
    }
    state.features.stuck.self_kills.retain(|&at| now < at.saturating_add(60_000));
    // The last time an enemy was sensed by the bot's own senses (a cheat's place does not count), or a bullet hit it.
    let sensed = bot
        .memory
        .tracks()
        .iter()
        .filter_map(|track| track.own.map(|(_, at)| at))
        .chain(bot.fight_hit_ms)
        .max();
    let facts = stuck::Facts {
        now,
        hopeless: bot.stuck.hopeless(now, me.spawned),
        quiet_ms: sensed.map_or(u32::MAX, |at| now.saturating_sub(at)),
        hit_quiet_ms: bot.fight_hit_ms.filter(|&at| at >= me.spawned).map_or(u32::MAX, |at| now.saturating_sub(at)),
        life_ms: now.saturating_sub(me.spawned),
        match_ms: ((view.total_s - view.time_left_s).max(0.0) * 1_000.0) as u32,
        carrying: me.carrying.is_some(),
        tickets: view.objective().tickets(view, bot.team),
        since_last_ms: bot.self_killed_at.map(|at| now.saturating_sub(at)),
        team_last_minute: state.features.stuck.self_kills.len() as u32,
    };
    let (next, act) = stuck::self_kill_step(bot.self_kill, &facts, &tuning.unstick);
    // [self-kill facts] At each GiveUp of the stuck ladder: every fact the self-kill reads and the first rule that holds it back
    // (log only; a bot pinned 220 s at one spot never killed itself, and no line said why).
    if let Some((give_up_ms, give_up_at)) = bot.stuck.take_give_up() {
        let ms = |v: u32| if v == u32::MAX { "never".to_owned() } else { format!("{:.1} s", f64::from(v) / 1_000.0) };
        let spot = bot.stuck.spot_at(give_up_at).map_or("none".to_owned(), |s| {
            // [ladder after a fall] A marked spot's ladder counts the stucks after its last mark: the line says how many and since when.
            let mark = match s.mark {
                stuck::Mark::Unmarked => String::new(),
                stuck::Mark::Marked(None) => ", marked by a fall or a failed jump or drop, no stuck since its last mark".to_owned(),
                stuck::Mark::Marked(Some(c)) => {
                    format!(", marked by a fall or a failed jump or drop, {} stucks since its last mark (from {} ms) count", c.times, c.first)
                }
            };
            format!("{} times since {} ms{mark}", s.times, s.first)
        });
        let hopeless = facts.hopeless.map_or("no".to_owned(), |h| format!("{:?} for {}", h.why, ms(now.saturating_sub(h.since))));
        bot.note(
            notes,
            now,
            format!(
                "self_kill facts at GiveUp ({give_up_ms} ms at {:?}): {}; hopeless {hopeless}; spot {spot}; no enemy {}, no hit {}, life {}, \
                 match {}, carrying {}, tickets {:?}, since its last {}, team's last minute {}, state {:?}",
                give_up_at.to_array(),
                facts.refusal(&tuning.unstick, false).map_or("allowed".to_owned(), |r| format!("held back: {r:?}")),
                ms(facts.quiet_ms),
                ms(facts.hit_quiet_ms),
                ms(facts.life_ms),
                ms(facts.match_ms),
                facts.carrying,
                facts.tickets,
                facts.since_last_ms.map_or("none".to_owned(), ms),
                facts.team_last_minute,
                bot.self_kill,
            ),
        );
    }
    #[cfg(test)]
    {
        if matches!((bot.self_kill, next), (stuck::SelfKill::Sent { .. }, stuck::SelfKill::Barred)) {
            stuck::self_kills::count(2);
        }
    }
    bot.self_kill = next;
    let Some(stuck::SelfKillAct::Send { again }) = act else {
        return;
    };
    bot.encoder.self_kill(tuning.unstick.suicide_ticks);
    if !again {
        bot.self_killed_at = Some(now);
        state.features.stuck.self_kills.push(now);
    }
    #[cfg(test)]
    stuck::self_kills::count(usize::from(again));
    #[cfg(test)]
    bot.stuck.drop_watch_self_kill();
    let (since, why) = facts.hopeless.map_or((now, String::new()), |h| (h.since, format!("{:?}", h.why)));
    // [shut pocket] Its own line: the pocket and how long it stood there.
    if let Some(stuck::Hopeless { why: stuck::HopelessWhy::ShutPocket(pocket), .. }) = facts.hopeless {
        bot.note(
            notes,
            now,
            format!(
                "self_kill{}: shut pocket {pocket} for {} s at {:?}",
                if again { " again" } else { "" },
                now.saturating_sub(since) / 1_000,
                me.feet.to_array(),
            ),
        );
        return;
    }
    bot.note(
        notes,
        now,
        format!(
            "self_kill{}: nothing left to try for {} s ({why}) at {:?}, life {} s, match {} s, no enemy or hit for {}",
            if again { " again" } else { "" },
            now.saturating_sub(since) / 1_000,
            me.feet.to_array(),
            facts.life_ms / 1_000,
            facts.match_ms / 1_000,
            if facts.quiet_ms == u32::MAX { "the life".to_owned() } else { format!("{} s", facts.quiet_ms / 1_000) },
        ),
    );
}

/// The play's step: its intent, or the end of the play (a goal its own search proved no way to, done, failed) for the commander to
/// choose again. Gives the step's name for the trace; none when the bot has no play running.
pub(super) fn decide(
    due: &Due,
    bot: &mut Bot,
    state: &mut TeamState,
    memo: &plays::memo::Memo,
    weapons: &[Option<reflex::WeaponKind>],
    notes: &mut Vec<Note>,
) -> Option<String> {
    let Due {
        now,
        view,
        me,
        tactics,
        tuning,
    } = *due;
    // The play's step.
    let Some(mut running) = bot.running.take() else {
        bot.set_intent(Intent::stay());
        return None;
    };
    // [bot traps] Its goals on cool-down (`unreachable.rs`): those whose cool-down ran out or that it stands away from go, each
    // with its line; the rest join its own no-way goals for the play.
    if !bot.unreachable.is_empty() {
        let region = tactics.world.grid.locate(me.feet, unreachable::STAND_M).map(|n| tactics.regions().of(n));
        for (goal, why) in bot.unreachable.release(region, now) {
            // [S3] No `nav: ` on this line: the decision digest hashes it.
            bot.nav_log.push_as(nav_log::Kind::Unreachable, now, unreachable::released_line(goal, why, now), super::NoteKind::Decision);
        }
    }
    let no_way_to: std::borrow::Cow<[(Vec3, u32)]> = if bot.unreachable.is_empty() {
        std::borrow::Cow::Borrowed(&bot.no_way_to)
    } else {
        bot.no_way_to.iter().copied().chain(bot.unreachable.no_way_view(now)).collect()
    };
    let target = bot
        .assignment
        .as_ref()
        .map_or(plays::TargetRef::None, |a| a.target);
    let in_take = running.in_take().then_some(target);
    let shut_landings: Vec<stuck::Shut> = bot.stuck.shut_landings(now).collect();
    let cx = Ctx {
        now,
        view,
        me,
        bot: BotFacts {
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
            no_way_to: &no_way_to,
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
            shut_landings: &shut_landings,
        },
        memory: &bot.memory,
        team: &state.knowledge,
        sig: &state.signals,
        mods: &state.mods,
        tactics,
        tuning,
        memo,
        lines: Default::default(),
        offers: Default::default(),
    };
    let mut rng = bot.rng.clone();
    #[cfg(test)]
    super::hold_trace::at(me.feet);
    // [A192] The bench's Crossfire arrivals (a note as its walk ends at the spot).
    #[cfg(test)]
    let crossfire_going = running.kind() == PlayKind::Crossfire && running.step_name() == "Going";
    let step = plays::step(&mut running, target, &cx, &mut rng);
    // A hold on a spot a teammate of a lower place has claimed gives way
    // (S1); the point it means to be at is its claim.
    let mut battery_hold = None;
    let (step, claim) = match step {
        Step::Continue(intent) => {
            let (intent, claim) = plays::goals::keep_apart(&cx, &mut bot.features.memory.apart, running.kind(), intent);
            // [take.clear_first] A walk at a loose battery a man holds waits out of his sight for a Breach on him.
            let (intent, hold) =
                plays::clear_first::clear_first(&cx, running.kind(), &mut bot.features.memory.clearing, &mut rng, intent);
            battery_hold = hold;
            (Step::Continue(intent), Some(claim))
        }
        other => {
            bot.features.memory.apart.reset();
            (other, None)
        }
    };
    bot.rng = rng;
    // [goal check] A new goal the drive's plain search would refuse at once, with no crossing asked (`Ctx::search_refuses`): a
    // play whose own choice does not ask it (a teammate's spot, a threat's) is left now, as after the search's refusal, not stood
    // at with no way while the search is asked again.
    let refused_goal = match &step {
        Step::Continue(intent) if !intent.straight => match intent.go {
            Go::To { at, .. }
                if !matches!(bot.intent.go, Go::To { at: old, .. } if old.distance_xz(at) <= super::drive::REPLAN_MOVED_M)
                    && cx.search_refuses(at, intent.objective) =>
            {
                Some(at)
            }
            _ => None,
        },
        _ => None,
    };
    // [owner-5] The log's lines the play's step wrote.
    super::nav_log::Lines::write(cx.lines.take(), &mut bot.nav_log, now);
    let step_name = running.step_name();
    #[cfg(test)]
    if crossfire_going && step_name == "Hold" {
        plays::crossfire::bench::arrived(bot.place, now);
    }
    bot.running = Some(running);
    if let Some(at) = claim {
        state.knowledge.claim(me.place, at, now);
    }
    // [take.clear_first] The man it knows by his spot at a loose battery: the team's, for a Breach on him.
    if let Some(hold) = battery_hold {
        state.knowledge.hold_battery(hold);
    }
    match step {
        // [goal check] Its new goal one the drive's search refuses at once: as after that search, the goal on cool-down
        // (`unreachable.rs`) and the play set aside while it holds.
        Step::Continue(_) if refused_goal.is_some() => {
            #[cfg(test)]
            super::tactics::goal_check_counts::left();
            let until = now + unreachable::COOL_DOWN_MS;
            if let Some(at) = refused_goal
                && let Some(from) = tactics.world.grid.locate(me.feet, unreachable::STAND_M)
            {
                bot.unreachable.note(at, tactics.regions_reached(from), now);
            }
            if let Some(a) = bot.assignment.as_ref() {
                bot.features.memory.set_aside.retain(|&(_, _, until)| until > now);
                bot.features.memory.set_aside.push((a.kind, a.target, until));
                take_ended(tuning, state, bot, a.kind, a.target, plays::collect::TakeEnd::NoWay, now, notes);
            }
            bot.end_play(now, "no way to its goal: the regions rule it out", notes);
            state.next_commander = now;
        }
        // Its goal one its own search proved no way to lately: the play
        // is left, set aside while the proof holds, for the commander to
        // choose again (not stood at the goal, searched every 500 ms).
        Step::Continue(intent) if goal_shut(&intent, me, &no_way_to, now) => {
            // [bot traps] Set aside while the proof holds, or only while its cool-down does when that alone shut it.
            let until = match intent.go {
                Go::To { at, .. } if !goal_shut(&intent, me, &bot.no_way_to, now) => bot.unreachable.until(at, now),
                _ => None,
            }
            .unwrap_or(now + NO_WAY_KEEP_MS);
            if let Some(a) = bot.assignment.as_ref() {
                bot.features.memory.set_aside.retain(|&(_, _, until)| until > now);
                bot.features.memory.set_aside.push((a.kind, a.target, until));
                take_ended(tuning, state, bot, a.kind, a.target, plays::collect::TakeEnd::NoWay, now, notes);
            }
            bot.end_play(now, "no way to its goal", notes);
            state.next_commander = now;
        }
        Step::Continue(mut intent) => {
            bot.press |= intent.press;
            // [take.on_the_move] A press the drive made is the play's to read while it asks for one; then it is gone.
            if intent.use_on_meet.is_none() {
                bot.use_pressed = None;
            }
            if let Some(zone) = intent.resupplied.take() {
                bot.resupplies += 1;
                let rounds = bot.top_up();
                bot.note(notes, now, format!("resupplied at zone {zone}: +{rounds} rounds"));
            }
            if let Some(failed) = intent.failed_stand.take() {
                bot.features.memory.failed_stands.retain(|f| f.until > now);
                bot.features.memory.failed_stands.push(failed);
                bot.note(notes, now, failed.note());
                // [take.team_memory] The team knows the stand too, unless it was left for this bot's own view
                // ([take.press_on_meet] `StandFail::shared`).
                if failed.why.shared() {
                    let rule = tuning.take.team_memory;
                    plays::collect::take_counts::count(plays::collect::take_counts::Count::TeamStandShared);
                    state.knowledge.takes.stand_failed(failed, now, (rule.keep_s.get() * 1000.0) as u32);
                }
            }
            #[cfg(test)]
            if !bot.intent_is_current() {
                use super::intent_counts::{OTHER_GOAL, REFRESHED, count};
                count(REFRESHED);
                let other = match (bot.intent.go, intent.go) {
                    (Go::To { at: old, .. }, Go::To { at: new, .. }) => (old - new).length() > 1.0,
                    (Go::To { .. }, _) | (_, Go::To { .. }) => true,
                    _ => false,
                };
                if other {
                    count(OTHER_GOAL);
                }
            }
            bot.set_intent(intent);
        }
        Step::Done(why) => {
            bot.end_play(now, why, notes);
            state.next_commander = now;
        }
        Step::Failed(why) => {
            if let Some(a) = bot.assignment.as_ref()
                && (now < a.since + plays::QUICK_FAIL_MS || plays::collect::fails_aside(why))
            {
                bot.features.memory.set_aside.retain(|&(_, _, until)| until > now);
                // A battery proved out of reach is left as long as a goal no
                // way leads to.
                let keep = if plays::collect::fails_aside(why) {
                    NO_WAY_KEEP_MS
                } else {
                    plays::SET_ASIDE_MS
                };
                bot.features.memory.set_aside.push((a.kind, a.target, now + keep));
            }
            // [A394] Failed Collect plays count toward the team's memory, except personal
            // health/pool refusals (`personal_failure`, e.g. chipped health failing `crossing_bears`),
            // which must not lock healthy teammates out via `TeamTakes`.
            if let Some(a) = bot.assignment.as_ref()
                && !plays::collect::personal_failure(why)
            {
                let end = if why == plays::collect::NO_STAND_LEFT {
                    plays::collect::TakeEnd::NoStandLeft
                } else if why.starts_with("could not take it") {
                    plays::collect::TakeEnd::StandsLeft
                } else {
                    plays::collect::TakeEnd::Failed
                };
                take_ended(tuning, state, bot, a.kind, a.target, end, now, notes);
            }
            bot.end_play(now, why, notes);
            state.next_commander = now;
        }
    }
    Some(step_name)
}

/// [take.team_memory] A Collect play of `target` ended `end`: the team's memory of the battery hears it
/// (`collect::TeamTakes::play_ended`) and, when it sets the battery aside for the team, the bot says so.
#[allow(clippy::too_many_arguments)]
fn take_ended(
    tuning: &Tuning,
    state: &mut TeamState,
    bot: &mut Bot,
    kind: plays::PlayKind,
    target: plays::TargetRef,
    end: plays::collect::TakeEnd,
    now: u32,
    notes: &mut Vec<Note>,
) {
    let rule = tuning.take.team_memory;
    let plays::TargetRef::Battery(battery) = target else {
        return;
    };
    if kind != plays::PlayKind::Collect {
        return;
    }
    let Some(at) = state.knowledge.battery(battery).map(|known| known.at) else {
        return;
    };
    if state.knowledge.takes.play_ended(battery, at, end, now, &rule) {
        use plays::collect::take_counts::{count, Count};
        count(if end == plays::collect::TakeEnd::NoWay { Count::TeamAsideNoWay } else { Count::TeamAsideNoStand });
        bot.note(
            notes,
            now,
            format!("sets battery {battery} aside for the team for {:.0} s ({end:?})", rule.aside_s.get()),
        );
    }
}

#[cfg(test)]
mod phase_tests {
    use super::super::{BotTier, CheatClock, MatchSignals, Mods, Skill, TeamFeatures, commander, tactics};
    use super::*;

    use crate::v026g::bots::know::{Percept, SIGHT_GRACE_MS};
    use crate::v026g::bots::view::Mode;

    fn enemy(place: Place, spawned: u32) -> PlaceView {
        PlaceView {
            place,
            team: 1,
            bot: true,
            present: true,
            alive: true,
            feet: Vec3::new(0.0, 0.0, 20.0),
            yaw: 0.0,
            pitch: 0.0,
            velocity: [0.0, 0.0],
            keys: 0,
            health: 1.0,
            spawned,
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

    /// The bot itself, place 0 (the view is indexed by place).
    fn us() -> PlaceView {
        PlaceView {
            team: 0,
            ..enemy(0, 0)
        }
    }

    fn view_at(clock: u32, places: Vec<PlaceView>) -> MatchView {
        MatchView::for_test(clock, places)
    }

    /// Two enemies seen at 1 s, neither the target.
    fn two_sights() -> Memory {
        let mut memory = Memory::default();
        memory.set_sight_window(know::SightWindow::refreshed());
        let seen = |who| Percept {
            who,
            at: Vec3::new(0.0, 0.0, 20.0),
            error_m: 0.0,
            time: 1_000,
            source: Source::Seen,
            busy: false,
        };
        memory.update(&[seen(1), seen(2)], 1_000, |_| 0, 3_000, 20_000);
        memory
    }

    /// A think whose look found a non-target gone ends his sight after the
    /// grace, not at once; one the rays ran out on keeps it to the hold; one
    /// found is left to the percept; and the one that died, or is another
    /// life, ends at once.
    #[test]
    fn a_thinks_failed_look_ends_a_sight_after_its_grace_and_an_untested_one_does_not() {
        let mut memory = two_sights();
        let live: Vec<_> = memory.live_sights().collect();
        assert_eq!(live, vec![(1, 1_000), (2, 1_000)]);
        let view = view_at(1_100, vec![us(), enemy(1, 0), enemy(2, 0)]);
        let looks = [
            (1, LookOutcome::Failed(Miss::Blocked)),
            (2, LookOutcome::Untested),
        ];
        tell_looks(&mut memory, &live, &looks, &view, Vec3::ZERO);
        let missed = |memory: &Memory, who| {
            memory.tracks().iter().find(|t| t.who == who).unwrap().missed
        };
        assert_eq!(missed(&memory, 1), Some((1_100, Miss::Blocked)));
        assert_eq!(missed(&memory, 2), None, "untested is not a negative");
        // (The grace shows on the target: a non-target is held to the hold.)
        memory.set_sight_target(Some(1));
        let last = 1_100 + SIGHT_GRACE_MS;
        assert!(memory.seen(1, last, last).is_some());
        assert!(memory.seen(1, last + 1, last + 1).is_none());
        // The untested one is held from his last test, no more than the
        // hold (the bot's next think is not told here).
        let hold = 1_000 + crate::v026g::bots::know::SIGHT_HOLD_MS;
        assert!(memory.seen(2, hold, hold).is_some());
        assert!(memory.seen(2, hold + 1, hold + 1).is_none());
        // A look that found him is the percept's.
        let before = memory.tracks().to_vec();
        tell_looks(&mut memory, &live, &[(2, LookOutcome::Seen)], &view, Vec3::ZERO);
        assert_eq!(memory.tracks()[1], before[1]);
        // One that died or lives another life ends at once; one the order
        // did not hold is left as it is.
        let mut memory = two_sights();
        let gone = view_at(1_100, vec![us(), enemy(1, 1_050)]);
        tell_looks(&mut memory, &live, &[(1, LookOutcome::Seen)], &gone, Vec3::ZERO);
        assert_eq!(memory.live_sights().count(), 0, "another life, and absent");
        let mut memory = two_sights();
        tell_looks(&mut memory, &live, &[], &view, Vec3::ZERO);
        assert_eq!(memory.live_sights().count(), 2);
    }

    /// [TR2] With the trace on, a fired burst reaches the bot's trace lines in the tick whose input ends it (the trigger up a
    /// tick past its last press), once; with the trace off, none.
    #[test]
    fn a_fired_burst_reaches_the_bots_trace_lines_in_the_tick_that_ends_it() {
        for tracing in [true, false] {
            let (mut bot, _) = bot(Some(0), 0);
            bot.reflex.tracing = tracing;
            for now in [1_000, 1_050] {
                bot.reflex.pressed_at(now, 1, 3);
                sent(&mut bot, now, key::FIRE, 0.0);
            }
            sent(&mut bot, 1_100, 0, 0.0);
            assert!(bot.traced.is_empty(), "the trigger up one tick: still open");
            sent(&mut bot, 1_150, 0, 0.0);
            sent(&mut bot, 1_200, 0, 0.0);
            if !tracing {
                assert!(bot.traced.is_empty(), "{:?}", bot.traced);
                continue;
            }
            assert_eq!(bot.traced.len(), 1, "{:?}", bot.traced);
            let line = &bot.traced[0];
            assert_eq!((line["t"].clone(), line["bot"].clone()), (serde_json::json!(1_000), serde_json::json!(1)));
            let fired = (line["fired"]["target"].clone(), line["fired"]["presses"].clone());
            assert_eq!(fired, (serde_json::json!(3), serde_json::json!(2)));
        }
    }

    fn bot(entered: Option<u32>, next_think: u32) -> (Bot, Tuning) {
        let tuning = Tuning::default();
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        bot.entered = entered;
        bot.next_think = next_think;
        (bot, tuning)
    }

    /// The kind of a bot's weapon 1 is the one its place was given (the kit it
    /// wears), not its role's name: an SMG rusher plays the SMG band
    /// ([`reflex::Situation::weapon`] feeds `preferred_band`); a place with
    /// none known falls back to the role's.
    #[test]
    fn an_smg_rusher_is_an_smg_whatever_its_role_is_called() {
        let tuning = Tuning::all_off();
        let mut rusher = Bot::new(1, 3, 0, Some("rusher"), &tuning);
        rusher.reflex = reflex::Reflex::armed(None);
        assert_eq!(tuning.personalities[rusher.personality].name, "rusher");
        let mut weapons = vec![None; 4];
        assert_eq!(
            rusher.weapon(&weapons, &tuning),
            Some(reflex::WeaponKind::Shotgun),
            "unknown: the role's"
        );
        weapons[3] = Some(reflex::WeaponKind::Smg);
        let kind = rusher.weapon(&weapons, &tuning);
        assert_eq!(kind, Some(reflex::WeaponKind::Smg));
        let c = &tuning.aim.combat;
        assert_eq!(c.band(kind.unwrap()), c.band(reflex::WeaponKind::Smg));
        assert_ne!(c.band(kind.unwrap()), c.band(reflex::WeaponKind::Shotgun));
    }

    #[test]
    fn a_bot_that_has_not_entered_or_whose_time_has_not_come_does_not_think_and_draws_nothing() {
        for (entered, next_think, now) in [(None, 0, 5_000), (Some(1_000), 6_000, 5_999)] {
            let (mut bot, tuning) = bot(entered, next_think);
            let before = format!("{:?}", bot.rng);
            assert!(!schedule(&mut bot, &tuning, now));
            assert_eq!(bot.next_think, next_think);
            assert_eq!(format!("{:?}", bot.rng), before, "no draw");
        }
    }

    #[test]
    fn a_due_think_draws_the_next_one_within_the_think_rate_with_one_draw() {
        let (mut bot, tuning) = bot(Some(1_000), 6_000);
        let mut expected = bot.rng.clone();
        let (low, high) = tuning.think.think_ms;
        assert!(schedule(&mut bot, &tuning, 6_000));
        assert_eq!(
            bot.next_think,
            6_000 + expected.range(low as f32, high as f32) as u32
        );
        assert!(
            (6_000 + low..=6_000 + high).contains(&bot.next_think),
            "{}",
            bot.next_think
        );
        assert_eq!(
            format!("{:?}", bot.rng),
            format!("{:?}", expected),
            "exactly one draw"
        );
    }

    #[test]
    fn anti_sniper_eyes_use_sensed_posture_and_open_ground_smoke_does_not_self_cancel() {
        let me_feet = Vec3::new(15.0, 0.0, 30.0);
        let sniper_at = Vec3::new(65.0, 0.0, 30.0);
        let standing = reflex::OutrangedBy {
            who: 1,
            at: sniper_at,
            crouched: false,
            seen_at: 2_000,
        };
        let crouched = reflex::OutrangedBy {
            crouched: true,
            ..standing
        };
        let stand_eyes = sniper_eyes(me_feet, standing, 0.5);
        let crouch_eyes = sniper_eyes(me_feet, crouched, 0.5);
        assert!(
            stand_eyes[0].y > crouch_eyes[0].y + 0.3,
            "sensed posture drives eye height: stand={:.2}, crouch={:.2}",
            stand_eyes[0].y,
            crouch_eyes[0].y
        );
        // Open field with an outranging sniper seeing the bot directly: smoke_uses must NOT self-cancel.
        let tactics = super::super::tactics::Tactics::new(super::super::tactics::tests::field(), 1.0);
        let (mut bot, mut tuning) = bot(Some(0), 2_000);
        tuning.skill.tactics = None;
        bot.reflex.set_smoke_key(Some(key::QUICK[3]));
        let mut me = us();
        me.feet = me_feet;
        let mut sniper = enemy(1, 0);
        sniper.feet = sniper_at;
        sniper.keys = key::CROUCH;
        let view = view_at(2_000, vec![me.clone(), sniper]);
        let weapons = [Some(reflex::WeaponKind::Smg), Some(reflex::WeaponKind::Sniper)];
        let sit = reflex::Situation {
            tactics: Some(&tactics),
            side: Some(0),
            weapon: Some(reflex::WeaponKind::Smg),
            weapons: &weapons,
            ..reflex::Situation::of(&view)
        };
        for t in [1_600, 2_000] {
            bot.memory.update(
                &[Percept {
                    who: 1,
                    at: sniper_at,
                    time: t,
                    source: Source::Seen,
                    error_m: 0.0,
                    busy: false,
                }],
                t,
                |_| 0,
                3_000,
                20_000,
            );
            bot.reflex.think_with(&me, &sit, &bot.memory, t, &tuning.aim, 0.5, &mut bot.rng);
        }
        assert_eq!(bot.reflex.outranged_by().map(|o| o.crouched), Some(true));
        let due = Due {
            now: 2_000,
            view: &view,
            me: &me,
            tactics: &tactics,
            tuning: &tuning,
        };
        let mut knowledge = know::TeamKnowledge::default();
        let mut notes = Vec::new();
        smoke_uses(&due, &mut bot, &mut knowledge, &mut notes);
        assert_eq!(
            bot.reflex.sniper_smokes(),
            1,
            "open-ground AntiSniper smoke should start instead of self-cancelling"
        );
    }

    #[test]
    fn breach_gather_or_go_plans_single_breach_smoke_deduped_across_mates() {
        use super::super::breach::{Breach, Crosser, Phase};
        use super::super::threat::{HeldLine, Holder};
        let tactics = super::super::tactics::Tactics::new(super::super::tactics::tests::field(), 1.0);
        let mut tuning = Tuning::default();
        tuning.skill.tactics = None;
        let spot_at = Vec3::new(35.0, 0.0, 20.0);
        let cover_a = Vec3::new(22.0, 0.0, 16.0);
        let cover_b = Vec3::new(22.0, 0.0, 24.0);
        let mut c0 = Bot::new(1, 0, 0, None, &tuning);
        let mut c1 = Bot::new(2, 2, 0, None, &tuning);
        c0.entered = Some(0);
        c1.entered = Some(0);
        c0.reflex.set_smoke_key(Some(key::QUICK[3]));
        c1.reflex.set_smoke_key(Some(key::QUICK[3]));
        let mut p0 = us();
        p0.place = 0;
        p0.feet = Vec3::new(15.0, 0.0, 16.0);
        let mut p1 = us();
        p1.place = 2;
        p1.feet = Vec3::new(15.0, 0.0, 24.0);
        let mut shooter = enemy(1, 0);
        shooter.feet = spot_at;
        let view = view_at(4_000, vec![p0.clone(), p1.clone(), shooter]);
        let mut knowledge = know::TeamKnowledge::default();
        let line = HeldLine::at_battery(&know::BatteryHold::new(1, spot_at, 3_500, 0, spot_at));
        let spot_id = line.id;
        knowledge.threat = Arc::new(super::super::threat::Picture {
            held: vec![line],
            ..Default::default()
        });
        knowledge.breaches = Arc::new(vec![Breach {
            spot: spot_id,
            shooter: 1,
            at: spot_at,
            objective: false,
            since: 1_000,
            pinner: None,
            crossers: [
                Crosser { holder: Holder { place: 0, since: 1_000 }, gather: p0.feet, cover: cover_a },
                Crosser { holder: Holder { place: 2, since: 1_000 }, gather: p1.feet, cover: cover_b },
            ],
            points_at_open: None,
            phase: Phase::Go { at: 4_000 },
        }]);
        let mut notes = Vec::new();
        let due0 = Due { now: 4_000, view: &view, me: &p0, tactics: &tactics, tuning: &tuning };
        smoke_uses(&due0, &mut c0, &mut knowledge, &mut notes);
        assert!(
            notes.iter().any(|n| n.text.contains("for Breach:")),
            "first Breach crosser plans SmokeUse::Breach: {notes:?}"
        );
        // Second Breach crosser on the same spot is deduped by `smoke_claimed` (max 1 smoke per Breach).
        let before = notes.len();
        let due1 = Due { now: 4_000, view: &view, me: &p1, tactics: &tactics, tuning: &tuning };
        smoke_uses(&due1, &mut c1, &mut knowledge, &mut notes);
        assert_eq!(notes.len(), before, "second Breach crosser must be deduped: {notes:?}");
    }

    #[test]
    fn push_escort_plans_single_objective_smoke_on_commit_only_for_escorts() {
        use super::super::push::{Push, Target};
        use super::super::threat::HeldLine;
        let tactics = super::super::tactics::Tactics::new(super::super::tactics::tests::field(), 1.0);
        let mut tuning = Tuning::default();
        tuning.skill.tactics = None;
        tuning.mods.push = Some(super::super::tuning::PushRule::default());
        // Use z = 32 (past the field's x = 40, z in 0..25 wall) so the held shooter sees the target.
        let target_at = Vec3::new(35.0, 0.0, 32.0);
        let shooter_at = Vec3::new(45.0, 0.0, 32.0);
        let mut taker = Bot::new(1, 0, 0, None, &tuning);
        let mut escort_a = Bot::new(2, 2, 0, None, &tuning);
        let mut escort_b = Bot::new(3, 4, 0, None, &tuning);
        for b in [&mut taker, &mut escort_a, &mut escort_b] {
            b.entered = Some(0);
            b.reflex.set_smoke_key(Some(key::QUICK[3]));
        }
        let mut pt = us();
        pt.place = 0;
        pt.feet = Vec3::new(20.0, 0.0, 32.0);
        let mut pa = us();
        pa.place = 2;
        pa.feet = Vec3::new(22.0, 0.0, 30.0);
        let mut pb = us();
        pb.place = 4;
        pb.feet = Vec3::new(22.0, 0.0, 34.0);
        let mut shooter = enemy(1, 0);
        shooter.feet = shooter_at;
        let mut view = view_at(5_000, vec![pt.clone(), pa.clone(), pb.clone(), shooter]);
        view.mode = super::super::view::Mode::Batteries;
        let mut knowledge = know::TeamKnowledge::default();
        let mut line = HeldLine::at_battery(&know::BatteryHold::new(1, shooter_at, 4_500, 0, target_at));
        line.reach_m = 40.0;
        knowledge.threat = Arc::new(super::super::threat::Picture {
            held: vec![line],
            ..Default::default()
        });
        knowledge.push = Push::Commit {
            target: Target::Battery { index: 0, at: target_at },
            taker: 0,
            escorts: vec![2, 4],
            short_since: None,
            second: None,
        };
        let mut notes = Vec::new();
        // Taker (not an escort) does NOT trigger Push escort smoke.
        let due_t = Due { now: 5_000, view: &view, me: &pt, tactics: &tactics, tuning: &tuning };
        smoke_uses(&due_t, &mut taker, &mut knowledge, &mut notes);
        assert!(notes.is_empty(), "taker is not a Push escort: {notes:?}");
        // First Push escort plans SmokeUse::ObjectiveActor covering the held threat lane onto push target.
        let due_a = Due { now: 5_000, view: &view, me: &pa, tactics: &tactics, tuning: &tuning };
        smoke_uses(&due_a, &mut escort_a, &mut knowledge, &mut notes);
        assert!(
            notes.iter().any(|n| n.text.contains("for ObjectiveActor:") && n.text.contains("Push escort")),
            "first Push escort plans ObjectiveActor smoke: {notes:?}"
        );
        // Second Push escort is deduped (max 1 smoke per Push commit).
        let before = notes.len();
        let due_b = Due { now: 5_000, view: &view, me: &pb, tactics: &tactics, tuning: &tuning };
        smoke_uses(&due_b, &mut escort_b, &mut knowledge, &mut notes);
        assert_eq!(notes.len(), before, "second Push escort must be deduped: {notes:?}");
    }

    #[test]
    fn proactive_sniper_smoke_lands_on_crossing_choke_and_is_deduped() {
        let tactics = super::super::tactics::Tactics::new(super::super::tactics::tests::field(), 1.0);
        let mut tuning = Tuning::default();
        tuning.skill.tactics = None;
        // Open west half of the field (no walls in x in 0..38):
        // Sniper holds from (10, 0, 36) shooting south along x = 10; bot starts out of his lane
        // at (28, 0, 10) (~31.6 m away, 34.7° off lane) and walks west across the lane to (4, 0, 10).
        let sniper_at = Vec3::new(10.0, 0.0, 36.0);
        let mut spots = threat::ThreatSpots::default();
        let rules = threat::SpotRules::default();
        spots.died(Vec3::new(10.0, 0.0, 6.0), 1, sniper_at, 4_500, 4_600, rules);
        spots.died(Vec3::new(10.0, 0.0, 8.0), 1, sniper_at, 4_700, 4_800, rules);
        let mut knowledge = know::TeamKnowledge::default();
        knowledge.threat = Arc::new(threat::Picture {
            held: spots.held_lines(5_000, rules),
            ..Default::default()
        });
        let wp = |x: f32, z: f32| path::Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
        let route = path::Route::new(vec![wp(28.0, 10.0), wp(4.0, 10.0)]);
        let mut b0 = Bot::new(1, 0, 0, None, &tuning);
        let mut b1 = Bot::new(2, 2, 0, None, &tuning);
        for b in [&mut b0, &mut b1] {
            b.entered = Some(0);
            b.reflex.set_smoke_key(Some(key::QUICK[3]));
            b.route = Some((route.clone(), Vec3::new(4.0, 0.0, 10.0)));
        }
        let mut p0 = us();
        p0.place = 0;
        p0.feet = Vec3::new(28.0, 0.0, 10.0);
        let mut p1 = us();
        p1.place = 2;
        p1.feet = Vec3::new(28.0, 0.0, 11.0);
        let mut sniper = enemy(1, 0);
        sniper.feet = sniper_at;
        let view = view_at(5_000, vec![p0.clone(), p1.clone(), sniper]);
        let mut notes = Vec::new();
        let due0 = Due { now: 5_000, view: &view, me: &p0, tactics: &tactics, tuning: &tuning };
        smoke_uses(&due0, &mut b0, &mut knowledge, &mut notes);
        assert_eq!(b0.reflex.sniper_smokes(), 1, "proactive crossing smoke must start: {notes:?}");
        assert!(
            notes.iter().any(|n| n.text.contains("proactive crossing choke")),
            "expected proactive crossing choke note: {notes:?}"
        );
        // Verify landing point is ahead of bot on the crossing choke (NOT at the distant sniper feet!).
        let note = notes.last().unwrap().text.as_str();
        assert!(
            !note.contains("to land at (10.0, 0.0, 36.0)"),
            "smoke must not blindly aim at distant sniper feet: {note}"
        );
        // Second bot approaching the same lane is deduped by smoke_claimed.
        let before = notes.len();
        let due1 = Due { now: 5_000, view: &view, me: &p1, tactics: &tactics, tuning: &tuning };
        smoke_uses(&due1, &mut b1, &mut knowledge, &mut notes);
        assert_eq!(notes.len(), before, "second bot must be deduped by smoke_claimed: {notes:?}");
    }

    #[test]
    fn raid_steal_smokes_enemy_container_spawn_side_and_is_deduped() {
        let world = super::super::tactics::tests::field_with(|map| {
            // Place enemy (team 1) spawn east of enemy container at (65, 0, 32).
            map.spawns.retain(|s| s.team != 1);
            map.spawns.push(mapdata::Spawn {
                position: Vec3::new(65.0, 0.0, 32.0),
                rotation: Vec3::ZERO,
                team: 1,
                priority: 0,
                point_id: 0,
                layer: "default".into(),
            });
        });
        let tactics = super::super::tactics::Tactics::new(world, 1.0);
        let mut tuning = Tuning::default();
        tuning.skill.tactics = None;

        let container_at = Vec3::new(30.0, 0.0, 32.0);
        let mut b0 = Bot::new(1, 0, 0, None, &tuning);
        let mut b1 = Bot::new(2, 2, 0, None, &tuning);
        for b in [&mut b0, &mut b1] {
            b.entered = Some(0);
            b.side = Some(0);
            b.reflex.set_smoke_key(Some(key::QUICK[3]));
            b.assignment = Some(super::Assignment {
                kind: PlayKind::Raid,
                target: plays::TargetRef::None,
                slot: None,
                score: 0.5,
                since: 1_000,
                reason: "test",
            });
        }
        let mut p0 = us();
        p0.place = 0;
        p0.feet = Vec3::new(18.0, 0.0, 32.0);
        let mut p1 = us();
        p1.place = 2;
        p1.feet = Vec3::new(19.0, 0.0, 33.0);
        let mut view = view_at(5_000, vec![p0.clone(), p1.clone()]);
        view.mode = super::super::view::Mode::Batteries;
        view.containers.push(super::super::view::ContainerView {
            id: 1,
            team: 1,
            at: container_at,
            batteries: 0,
        });
        let mut knowledge = know::TeamKnowledge::default();
        let mut notes = Vec::new();
        // Empty enemy container (0 batteries) must NOT waste a smoke.
        let due0 = Due { now: 5_000, view: &view, me: &p0, tactics: &tactics, tuning: &tuning };
        smoke_uses(&due0, &mut b0, &mut knowledge, &mut notes);
        assert!(notes.is_empty(), "empty enemy container must not be smoked: {notes:?}");

        // With >= 1 battery in enemy container, Raid bot smokes on the enemy-spawn side (~4.5 m east of container).
        view.containers[0].batteries = 2;
        let due0 = Due { now: 5_000, view: &view, me: &p0, tactics: &tactics, tuning: &tuning };
        smoke_uses(&due0, &mut b0, &mut knowledge, &mut notes);
        assert!(
            notes.iter().any(|n| n.text.contains("steal cover on enemy container")),
            "expected steal cover smoke note: {notes:?}"
        );
        // Verify landing lies between enemy container (x=30) and enemy spawn (x=65), ~4-6 m from container.
        let claimed = knowledge
            .smoke_claimed(99, Vec3::new(34.5, 0.0, 32.0), container_at + Vec3::new(0.0, 1.3, 0.0), 5_000, 3.0, 3_000);
        assert!(claimed, "smoke claim should sit near spawn-facing side (~34.5, 0, 32) of container");

        // Second Raid bot is deduped by smoke_claimed (max 1 smoke per raid steal).
        let before = notes.len();
        let due1 = Due { now: 5_000, view: &view, me: &p1, tactics: &tactics, tuning: &tuning };
        smoke_uses(&due1, &mut b1, &mut knowledge, &mut notes);
        assert_eq!(notes.len(), before, "second raider must be deduped by smoke_claimed: {notes:?}");
    }

    #[test]
    fn note_held_line_flushed_checks_vertical_separation_and_uses_exact_blast_time() {
        let mut spots = threat::ThreatSpots::default();
        let rules = threat::SpotRules::default();
        let upper = Vec3::new(30.0, 4.0, 10.0);
        let lower = Vec3::new(30.0, 0.0, 10.0);
        spots.died(Vec3::new(30.0, 4.0, 40.0), 7, upper, 500, 1_000, rules);
        spots.died(Vec3::new(32.0, 4.0, 40.0), 7, upper, 1_500, 2_000, rules);
        let mut pic = Arc::new(threat::Picture {
            held: spots.held_lines(2_500, rules),
            ..Default::default()
        });
        // Frag lands 4 m below the held spot on another floor: must NOT mark upper line flushed.
        note_held_line_flushed(&mut spots, &mut pic, None, lower, 13_200);
        assert_eq!(pic.held[0].flushed_until, 0, "other-floor frag must not flush upper held line");

        // Frag lands on the same floor (within 2.5 m vertically): marks exact blast window.
        note_held_line_flushed(&mut spots, &mut pic, None, upper + Vec3::new(1.0, -0.5, 0.0), 13_200);
        assert_eq!(pic.held[0].flushed_from, 13_200 + threat::FLUSH_SAFETY_MS);
        assert_eq!(pic.held[0].flushed_until, 13_200 + threat::FLUSH_POST_BLAST_MS);
        assert!(!pic.held[0].is_flushed(13_200));
        assert!(pic.held[0].is_flushed(13_200 + threat::FLUSH_SAFETY_MS));
    }

    #[test]
    fn proactive_sniper_smoke_refuses_when_actively_fighting_a_target() {
        let tactics = super::super::tactics::Tactics::new(super::super::tactics::tests::field(), 1.0);
        let mut tuning = Tuning::default();
        tuning.skill.tactics = None;
        let sniper_at = Vec3::new(10.0, 0.0, 36.0);
        let mut knowledge = know::TeamKnowledge::default();
        let line = threat::HeldLine::for_test(
            9,
            1,
            sniper_at,
            &[Vec3::new(45.0, 0.0, 36.0), Vec3::new(48.0, 0.0, 34.0)],
            Some(4_500),
        );
        knowledge.threat = Arc::new(threat::Picture { held: vec![line], ..Default::default() });
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        bot.entered = Some(0);
        bot.side = Some(0);
        bot.reflex.set_smoke_key(Some(key::QUICK[3]));
        let wp = |x: f32, z: f32| path::Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
        let route = path::Route::new(vec![wp(28.0, 10.0), wp(4.0, 10.0)]);
        bot.route = Some((route, Vec3::new(4.0, 0.0, 10.0)));
        let mut me = us();
        me.place = 0;
        me.feet = Vec3::new(28.0, 0.0, 10.0);
        let mut close_enemy = enemy(2, 0);
        close_enemy.feet = Vec3::new(35.0, 0.0, 10.0);
        let mut sniper = enemy(1, 0);
        sniper.feet = sniper_at;
        let view = view_at(5_000, vec![me.clone(), close_enemy, sniper]);
        // Bot actively has a close-range fight target: proactive_sniper must not drop the gun for smoke.
        let sit = reflex::Situation::of(&view);
        for t in [4_600, 4_950] {
            bot.memory.update(
                &[know::Percept { who: 2, at: Vec3::new(35.0, 0.0, 10.0), source: know::Source::Seen, time: t, error_m: 0.0, busy: false }],
                t,
                |_| 0,
                5_000,
                5_000,
            );
            bot.reflex.think_with(&me, &sit, &bot.memory, t, &tuning.aim, 0.5, &mut bot.rng);
        }
        assert_eq!(bot.reflex.target(), Some(2));
        let mut notes = Vec::new();
        let due = Due { now: 5_000, view: &view, me: &me, tactics: &tactics, tuning: &tuning };
        smoke_uses(&due, &mut bot, &mut knowledge, &mut notes);
        assert_eq!(bot.reflex.sniper_smokes(), 0, "must not plan proactive sniper smoke mid-fight: {notes:?}");
    }

    #[test]
    fn hoisted_life_uses_skips_self_smoke_but_keeps_objective_actor_smoke() {
        use super::super::push::{Push, Target};
        use super::super::threat::HeldLine;
        use super::super::tuning::{TacticRow, Tactic};
        let tactics = super::super::tactics::Tactics::new(super::super::tactics::tests::field(), 1.0);
        let mut tuning = Tuning::default();
        if let Some(ref mut st) = tuning.skill.tactics {
            st.smoke = TacticRow { floor: 0.0, top: 1.0 };
        }
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        bot.entered = Some(0);
        bot.skill = 0.0;
        bot.reflex.set_smoke_key(Some(key::QUICK[3]));
        assert!(
            !signals::life_uses(
                bot.life_key,
                Tactic::Smoke,
                tuning.skill.tactics.unwrap().share(Tactic::Smoke, bot.skill)
            ),
            "life must be culled from self smokes"
        );

        // Self-smoke (proactive sniper) must NOT plan when life_uses(Tactic::Smoke) is false.
        let sniper_at = Vec3::new(10.0, 0.0, 36.0);
        let wp = |x: f32, z: f32| path::Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
        let route = path::Route::new(vec![wp(28.0, 10.0), wp(4.0, 10.0)]);
        bot.route = Some((route, Vec3::new(4.0, 0.0, 10.0)));
        let mut me = us();
        me.place = 0;
        me.feet = Vec3::new(28.0, 0.0, 10.0);
        let mut sniper = enemy(1, 0);
        sniper.feet = sniper_at;
        let mut view = view_at(5_000, vec![me.clone(), sniper]);
        let mut knowledge = know::TeamKnowledge::default();
        let line = HeldLine::for_test(9, 1, sniper_at, &[Vec3::new(10.0, 0.0, 6.0), Vec3::new(10.0, 0.0, 8.0)], Some(4_500));
        knowledge.threat = Arc::new(threat::Picture { held: vec![line], ..Default::default() });
        let mut notes = Vec::new();
        let due = Due { now: 5_000, view: &view, me: &me, tactics: &tactics, tuning: &tuning };
        smoke_uses(&due, &mut bot, &mut knowledge, &mut notes);
        assert!(notes.is_empty(), "culled life must skip self-smoke planning: {notes:?}");

        // ObjectiveActor (Push escort) STILL fires even when self-smoke is culled!
        tuning.mods.push = Some(super::super::tuning::PushRule::default());
        view.mode = super::super::view::Mode::Batteries;
        let target_at = Vec3::new(35.0, 0.0, 32.0);
        let shooter_at = Vec3::new(45.0, 0.0, 32.0);
        let mut push_line = HeldLine::at_battery(&know::BatteryHold::new(1, shooter_at, 4_500, 0, target_at));
        push_line.reach_m = 40.0;
        knowledge.threat = Arc::new(threat::Picture { held: vec![push_line], ..Default::default() });
        knowledge.push = Push::Commit {
            target: Target::Battery { index: 0, at: target_at },
            taker: 2,
            escorts: vec![0],
            short_since: None,
            second: None,
        };
        me.feet = Vec3::new(22.0, 0.0, 30.0);
        view.places[0].feet = me.feet;
        view.places[1].feet = shooter_at;
        let due = Due { now: 5_000, view: &view, me: &me, tactics: &tactics, tuning: &tuning };
        smoke_uses(&due, &mut bot, &mut knowledge, &mut notes);
        assert!(
            notes.iter().any(|n| n.text.contains("for ObjectiveActor:")),
            "ObjectiveActor smoke must stay active when self-smoke is culled: {notes:?}"
        );
    }

    #[test]
    fn non_held_line_strike_smoke_anti_duel_guard_and_breach_exemption() {
        use super::super::breach::{Breach, Crosser, Phase};
        use super::super::know::Fighting;
        use super::super::tdm_strike::{StrikeTarget, TdmStrike};
        use super::super::threat::{HeldLine, Holder};
        use super::super::tuning::{Tactic, TacticRow};
        let tactics = super::super::tactics::Tactics::new(super::super::tactics::tests::field(), 1.0);
        let mut tuning = Tuning::default();
        tuning.skill.tactics = None;
        tuning.tdm.strike = Some(super::super::tuning::TdmStrikeTuning::default());

        // 1. Non-HeldLine TdmStrike::Commit uses living Track::own within 14..=45 m + 1 sees ray.
        let anchor = Vec3::new(30.0, 0.0, 32.0);
        let shooter_at = Vec3::new(55.0, 0.0, 32.0); // 25 m from anchor (inside 14..=45 m), no HeldLine!
        let mut striker = Bot::new(1, 0, 0, None, &tuning);
        striker.entered = Some(0);
        striker.reflex.set_smoke_key(Some(key::QUICK[3]));
        striker.memory.update(
            &[Percept {
                who: 1,
                at: shooter_at,
                time: 4_500,
                source: Source::Seen,
                error_m: 0.0,
                busy: false,
            }],
            4_500,
            |_| 0,
            5_000,
            20_000,
        );
        let mut me = us();
        me.place = 0;
        me.feet = Vec3::new(22.0, 0.0, 30.0);
        let mut mate = us();
        mate.place = 2;
        mate.feet = Vec3::new(38.0, 0.0, 32.0); // 17 m from shooter (within 22 m DUEL_GUARD_M)
        let mut shooter = enemy(1, 0);
        shooter.feet = shooter_at;
        let view = view_at(5_000, vec![me.clone(), shooter, mate]);
        let mut knowledge = know::TeamKnowledge::default();
        knowledge.tdm_strike = TdmStrike::Commit {
            target: StrikeTarget::Cluster { enemy: 1, at: shooter_at },
            anchor,
            members: vec![0, 2],
            since: 4_800,
            short_since: None,
        };

        // First: teammate actively dueling enemy 1 within 22 m -> anti-duel-blinding guard aborts smoke!
        knowledge.fighting.push(Fighting { mate: 2, enemy: 1, since: 4_900 });
        let mut notes = Vec::new();
        let due = Due { now: 5_000, view: &view, me: &me, tactics: &tactics, tuning: &tuning };
        smoke_uses(&due, &mut striker, &mut knowledge, &mut notes);
        assert!(notes.is_empty(), "must abort assault smoke while mate duels enemy within 22 m: {notes:?}");

        // Without active close duel: non-HeldLine assault smoke succeeds with SmokeUse::ObjectiveActor!
        knowledge.fighting.clear();
        let due = Due { now: 5_000, view: &view, me: &me, tactics: &tactics, tuning: &tuning };
        smoke_uses(&due, &mut striker, &mut knowledge, &mut notes);
        assert!(
            notes.iter().any(|n| n.text.contains("TdmStrike screening")),
            "expected non-HeldLine TdmStrike assault smoke: {notes:?}"
        );

        // 2. SmokeUse::Breach stays active even when `skill.tactics` culls `can_self_smoke == false`.
        let mut culled_tuning = Tuning::default();
        if let Some(ref mut st) = culled_tuning.skill.tactics {
            st.smoke = TacticRow { floor: 0.0, top: 1.0 };
        }
        let mut breacher = Bot::new(1, 0, 0, None, &culled_tuning);
        breacher.entered = Some(0);
        breacher.skill = 0.0;
        assert!(!signals::life_uses(
            breacher.life_key,
            Tactic::Smoke,
            culled_tuning.skill.tactics.unwrap().share(Tactic::Smoke, breacher.skill)
        ));
        breacher.reflex.set_smoke_key(Some(key::QUICK[3]));
        let spot_at = Vec3::new(35.0, 0.0, 20.0);
        let cover_a = Vec3::new(25.0, 0.0, 14.0);
        let cover_b = Vec3::new(25.0, 0.0, 26.0);
        let mut bp = us();
        bp.place = 0;
        bp.feet = Vec3::new(15.0, 0.0, 16.0);
        let mut b_enemy = enemy(1, 0);
        b_enemy.feet = spot_at;
        let b_view = view_at(5_000, vec![bp.clone(), b_enemy]);
        let mut b_knowledge = know::TeamKnowledge::default();
        let line = HeldLine::at_battery(&know::BatteryHold::new(1, spot_at, 4_500, 0, spot_at));
        let spot_id = line.id;
        b_knowledge.threat = Arc::new(super::super::threat::Picture { held: vec![line], ..Default::default() });
        b_knowledge.breaches = Arc::new(vec![Breach {
            spot: spot_id,
            shooter: 1,
            at: spot_at,
            objective: false,
            since: 1_000,
            pinner: None,
            crossers: [
                Crosser { holder: Holder { place: 0, since: 1_000 }, gather: bp.feet, cover: cover_a },
                Crosser { holder: Holder { place: 2, since: 1_000 }, gather: Vec3::new(15.0, 0.0, 24.0), cover: cover_b },
            ],
            points_at_open: None,
            phase: Phase::Go { at: 5_000 },
        }]);
        let mut b_notes = Vec::new();
        let due_b = Due { now: 5_000, view: &b_view, me: &bp, tactics: &tactics, tuning: &culled_tuning };
        smoke_uses(&due_b, &mut breacher, &mut b_knowledge, &mut b_notes);
        assert!(
            b_notes.iter().any(|n| n.text.contains("for Breach:")),
            "SmokeUse::Breach must stay exempt when self-smoke is culled: {b_notes:?}"
        );
    }

    #[test]
    fn sense_shares_fair_vulnerable_cues_and_react_sets_pinning_target_by_role() {
        use super::super::breach::{Breach, Crosser, Phase};
        use super::super::push::{Push, Target};
        use super::super::tdm_strike::{StrikeTarget, TdmStrike};
        use super::super::threat::{HeldLine, Holder, Job};
        let tactics = super::super::tactics::Tactics::new(super::super::tactics::tests::field(), 1.0);
        let tuning = Tuning::default();
        let mk_state = || commander::TeamState {
            knowledge: know::TeamKnowledge::default(),
            mods: Mods::default(),
            skill: Skill::new(&tuning.skill, BotTier::default()),
            cheats: CheatClock::default(),
            signals: MatchSignals::default(),
            next_commander: 0,
            last_commander: None,
            commander_deferred: 0,
            features: TeamFeatures::default(),
            suspended: Vec::new(),
        };

        // Enemy 1 pulls a pin behind bot 0 at 8 m (inside 9 m audible cull) and enemy 2 reloads at 12 m (unheard & unseen).
        let mut me = us();
        me.place = 0;
        me.feet = Vec3::new(20.0, 0.0, 35.0);
        me.yaw = 0.0; // faces +z
        let mut e1 = enemy(1, 0);
        e1.feet = Vec3::new(20.0, 0.0, 27.0); // 8 m behind (-z)
        let mut e2 = enemy(2, 0);
        e2.feet = Vec3::new(20.0, 0.0, 23.0); // 12 m behind (-z)
        let mut view = view_at(5_000, vec![me.clone(), e1.clone(), e2.clone()]);
        view.sounds = vec![
            view::Sound { from: 1, kind: view::SoundKind::PinPull, at: e1.feet, time: 4_950, reach_m: None },
            view::Sound { from: 2, kind: view::SoundKind::Reload, at: e2.feet, time: 4_950, reach_m: None },
        ];
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        let mut state = mk_state();
        let tracker = view::Tracker::new(Mode::TeamDeathmatch, &[0, 1, 1], &[true, false, false], vec![]);
        let due = Due { now: 5_000, view: &view, me: &me, tactics: &tactics, tuning: &tuning };
        let mut rays = sense::RayBudget::new(50);
        let sensed = sense(&due, &mut bot, &mut rays);
        assert_eq!(sensed.vulnerable.len(), 1, "only <= 9 m PinPull triggers fair cue: {:?}", sensed.vulnerable);
        assert_eq!(sensed.vulnerable[0].who, 1);
        assert_eq!(sensed.vulnerable[0].ready_at, 5_000 + tuning.sense.callout_ms);
        let _ = share(&due, &mut bot, &mut state, &tracker, sensed, &[None; 3]);
        assert!(state.knowledge.vulnerable_for(1, 5_000).is_none(), "callout delay respected");
        assert!(state.knowledge.vulnerable_for(1, 5_000 + tuning.sense.callout_ms).is_some());
        assert!(state.knowledge.vulnerable_for(2, 6_000).is_none());

        // `react` populates `pinning_target` for K2 Pinner, Breach Pinner, TdmStrike slot 0, and Push Commit escort.
        let mut notes = Vec::new();
        let mut mate = us();
        mate.place = 2;
        mate.feet = Vec3::new(24.0, 0.0, 35.0);
        let mut r_view = view_at(5_500, vec![me.clone(), e1.clone(), mate.clone()]);
        let weapons = vec![None; 3];

        // A. K2 Pinner with alive Flanker -> pinning_target = Some(1); dead Flanker -> None.
        let spot_at = Vec3::new(40.0, 0.0, 35.0);
        let line = HeldLine::for_test(7, 1, spot_at, &[Vec3::new(20.0, 0.0, 35.0)], Some(5_000));
        let job = Job::of(7, 1, Some(Holder { place: 2, since: 5_000 }), Some(Holder { place: 0, since: 5_000 }));
        let mut k2_state = mk_state();
        k2_state.knowledge.threat = Arc::new(threat::Picture { held: vec![line], jobs: vec![job], ..Default::default() });
        let due_r = Due { now: 5_500, view: &r_view, me: &me, tactics: &tactics, tuning: &tuning };
        react(&due_r, &mut bot, &mut k2_state, (&weapons, &[]), &mut notes);
        assert_eq!(bot.reflex.tempo().pinning_target, Some(1));
        r_view.places[2].alive = false;
        let due_dead = Due { now: 5_550, view: &r_view, me: &me, tactics: &tactics, tuning: &tuning };
        react(&due_dead, &mut bot, &mut k2_state, (&weapons, &[]), &mut notes);
        assert_eq!(bot.reflex.tempo().pinning_target, None, "dead flanker clears K2 pinning_target");
        r_view.places[2].alive = true;
        let due_r = Due { now: 5_500, view: &r_view, me: &me, tactics: &tactics, tuning: &tuning };

        // B. BreachRole::Pinner in Phase::Go -> Some(1).
        let mut b_state = mk_state();
        b_state.knowledge.breaches = Arc::new(vec![Breach {
            spot: 7,
            shooter: 1,
            at: spot_at,
            objective: false,
            since: 5_000,
            pinner: Some(Holder { place: 0, since: 5_000 }),
            crossers: [
                Crosser { holder: Holder { place: 2, since: 5_000 }, gather: mate.feet, cover: Vec3::new(30.0, 0.0, 30.0) },
                Crosser { holder: Holder { place: 3, since: 5_000 }, gather: mate.feet, cover: Vec3::new(30.0, 0.0, 40.0) },
            ],
            points_at_open: None,
            phase: Phase::Go { at: 5_200 },
        }]);
        react(&due_r, &mut bot, &mut b_state, (&weapons, &[]), &mut notes);
        assert_eq!(bot.reflex.tempo().pinning_target, Some(1));

        // C. TdmStrike::Commit slot 0 with alive teammate -> Some(1).
        let mut s_state = mk_state();
        s_state.knowledge.tdm_strike = TdmStrike::Commit {
            target: StrikeTarget::Cluster { enemy: 1, at: e1.feet },
            anchor: e1.feet,
            members: vec![0, 2],
            since: 5_000,
            short_since: None,
        };
        react(&due_r, &mut bot, &mut s_state, (&weapons, &[]), &mut notes);
        assert_eq!(bot.reflex.tempo().pinning_target, Some(1));

        // D. Push::Commit escort near target matching HeldLine shooter -> Some(1).
        let mut p_state = mk_state();
        let target_at = Vec3::new(32.0, 0.0, 35.0);
        p_state.knowledge.threat = Arc::new(threat::Picture {
            held: vec![HeldLine::for_test(9, 1, target_at, &[me.feet], Some(5_000))],
            ..Default::default()
        });
        p_state.knowledge.push = Push::Commit {
            target: Target::Battery { index: 0, at: target_at },
            taker: 2,
            escorts: vec![0],
            short_since: None,
            second: None,
        };
        react(&due_r, &mut bot, &mut p_state, (&weapons, &[]), &mut notes);
        assert_eq!(bot.reflex.tempo().pinning_target, Some(1));
    }

    /// Fix 5: chipped-health `crossing_bears` failures (`ZONE_HURTS_TOO_MUCH`) must NOT increment
    /// `TeamTakes` or set the battery aside for healthy teammates.
    #[test]
    fn chipped_crossing_bears_failure_does_not_poison_team_takes() {
        use mapdata::{Rotation, Shape, ShapeKind, Zone, ZoneKind};
        let at = Vec3::new(25.0, 0.0, 32.0);
        let world = tactics::tests::field_with(|map| {
            map.zones.push(Zone {
                kind: ZoneKind::Damage,
                name: "toxic".into(),
                team: -1,
                position: at,
                protection: None,
                damage_type: "toxic".into(),
                damage: Some(mapdata::Damage {
                    max_hit: 0.01,
                    interval_ms: 1000,
                    parts: 2,
                    ..mapdata::Damage::default()
                }),
                shapes: vec![Shape {
                    kind: ShapeKind::Sphere,
                    center: Vec3::new(25.0, 1.0, 32.0),
                    rotation: Rotation::IDENTITY,
                    half: Vec3::new(4.0, 4.0, 4.0),
                }],
            });
        });
        let tactics = Tactics::new(world, 1.0);
        let mut tuning = Tuning::default();
        tuning.take.team_memory.aside_after = 1;
        let mut me = us();
        me.feet = Vec3::new(10.0, 0.0, 10.0);
        me.health = 0.25;
        let mut view = view_at(5_000, vec![me.clone()]);
        view.mode = Mode::Batteries;
        view.batteries = vec![view::BatteryState::Free(at)];
        let memo = plays::memo::Memo::default();
        let weapons = vec![None; 2];
        let mut state = commander::TeamState {
            knowledge: know::TeamKnowledge::default(),
            mods: Mods::default(),
            skill: Skill::new(&tuning.skill, BotTier::default()),
            cheats: CheatClock::default(),
            signals: MatchSignals::default(),
            next_commander: 0,
            last_commander: None,
            commander_deferred: 0,
            features: TeamFeatures::default(),
            suspended: Vec::new(),
        };
        state
            .knowledge
            .set_battery(0, Some(know::KnownBattery { at, time: 4_000, hud: false }));
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        let mut notes = Vec::new();
        for tick in 0..3 {
            let now = 5_000 + tick * 1_000;
            bot.assignment = Some(Assignment {
                kind: plays::PlayKind::Collect,
                target: plays::TargetRef::Battery(0),
                slot: Some(plays::SlotKey { kind: plays::PlayKind::Collect, key: 0 }),
                score: 0.8,
                since: now,
                reason: "",
            });
            bot.running = Some(plays::Running::Collect(plays::collect::State::fetch()));
            let due = Due { now, view: &view, me: &me, tactics: &tactics, tuning: &tuning };
            decide(&due, &mut bot, &mut state, &memo, &weapons, &mut notes);
            assert!(
                !state.knowledge.takes.aside(0, at, now),
                "personal health crossing refusal must never set battery aside for the team"
            );
        }
    }
}
