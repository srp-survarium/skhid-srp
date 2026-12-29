use super::{
    Arc, BatteryState, Bot, BotFacts, Bots, Ctx, Go, Intent, Made, MatchView, Memory, NO_WAY_KEEP_MS, Note,
    Percept, Place, PlaceView, PlayKind, PlayNow, REPLAN_ERROR_M, RayBudget, START_AFTER_MS, Source, Step, Tactics, Tracker,
    Tuning, Vec3, aimpoint, cheats, goal_shut, key, know, nav_log, plays, reflex, sense, signals, stuck, threat,
    trap_react, traps, unreachable, view, walks_crossing,
};
#[cfg(any(test, feature = "client-test"))]
use super::client_tests;
#[cfg(test)]
use super::{Assignment, Pace};
use super::alert::{Eyes, Gun, Posing};
use super::commander::Wake;
use super::side_states::SideState;
use know::noticing::{self, GivenAway, Look, Open};
use know::{LookOutcome, Miss, TeamKnowledge};
use smoke_uses::smoke_uses;
use tick::TickCtx;
use tick_encode::encode;

pub(super) mod alert;
mod smoke_uses;
mod thrower;
mod tick;
mod tick_drive;
mod tick_encode;
mod tick_gates;
mod tick_reckon;
mod tick_track;
mod wielder;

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
        let Some(scope) = self.bots[index].as_ref().map(Bot::scope) else {
            return;
        };
        let tuning = self.tuning_for(index, scope);
        let now = view.clock;
        let Some(bot) = self.bots[index].as_mut() else {
            return;
        };
        if bot.features.dog.brain.is_some() {
            return;
        }
        // TEST ONLY: a bot in the jump test does not play (`jump_test.rs`).
        #[cfg(feature = "jump-test")]
        if bot.life.entered.is_some()
            && let Some(test) = self.jump_test.as_mut()
            && test.think(bot, view, &tactics.world)
        {
            return;
        }
        // TEST ONLY: the spot suite's bot walks to its pinned goal at a run, no play, no fire (`tests/spot_suite.rs`).
        #[cfg(test)]
        if let Some(goal) = bot.bench.pin {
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
        bot.memory.set_next_think(bot.clocks.next_think);
        bot.memory
            .set_sight_window(know::SightWindow::of(&tuning.sense, &tuning.cheats));
        let Some(me) = view.place(bot.place).filter(|p| p.alive) else {
            return;
        };
        bench!(bot.bench.life_thought(now, bot.playing.assignment.is_some()));
        let slot = self.sides.slot_of(bot.scope());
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
        let mut sensed = sense(&due, bot, self.sides.state(slot), rays);
        if bot.features.alert.level() == Some(mission::words::Alert::Calm) {
            let stranger = stranger_before(&due, bot, rays);
            bot.features.alert.notices(bot.place, stranger);
        } else {
            bot.features.alert.stranger = None;
        }
        let reads_of_deaths = self.sides.state(slot).knowledge.reads_of_deaths();
        // A man of a group who does not know that a foe is dead goes by what he heard of him before.
        let living = |percepts, me| if reads_of_deaths { know::living(percepts, view, me) } else { percepts };
        sensed.percepts = living(std::mem::take(&mut sensed.percepts), bot.place);
        let others_standing = self.sides.others_standing_traps(slot);
        let (state, crew) = self.sides.parts_mut(slot);
        let percepts = living(share(&due, bot, state, &self.tracker, sensed, &self.features.weapons, rays), bot.place);
        sense_batteries(&due, bot, state, rays, notes);
        rays.allow(None);
        remember(&due, bot, &state.knowledge, &percepts);
        if let Some(at_stay) = bot.playing.running.as_ref().and_then(plays::Running::at_stay) {
            bot.features.memory.at_stay = Some(Box::new(at_stay.clone()));
        }
        // What a player alone keeps for its Prowl; a bot with mates has its commander's plays.
        let body = if bot.side.has_mates() {
            None
        } else {
            let body = body_seen(&self.tracker, bot.place);
            let (prowls, seen_at) = (prowls(bot), body.map_or((me.feet, now), |body| (body.feet, body.world_ms)));
            let watch = plays::prowl::Watch { now, view, me, tactics, memo: &self.memo, tuning: &tuning, memory: &bot.memory, shots: &bot.sensing.shots_known, prowls, seen_at };
            bot.features.memory.prowling.think(&watch, &mut bot.rng);
            body
        };
        // [A393, fix-move] The sights-up enemy: the memory's track lifetime, the bot's own weapon's shot reach, the last corner
        // (his place in sight of the eye or of a corner of the route within the window's lead: a sight ray each, from the budget).
        let pick = match self.tracker.shot_reach_of(bot.place) {
            Some(reach_m) if !me.carried.hands_full() => {
                let window = tuning.aim.combat.sights_up;
                let corners: Vec<Vec3> = bot.routing.route.as_ref().map_or_else(Vec::new, |(route, _)| {
                    route.points().iter().skip(route.segment() + 1).take(reflex::SIGHTS_CORNERS).map(|point| point.at).collect()
                });
                let fresh_ms = tuning.cheats.forget_ms.max(tuning.sense.forget_ms);
                let veil = view.smoke.veil(view.clock, &tuning.smoke);
                let place = bot.place;
                reflex::SightsUp::pick(&bot.memory, me.eye(), me.feet, &corners, (window, reach_m, fresh_ms), now, |from, to| {
                    !veil.hides(from, to) && rays.take(place) && aimpoint::sight_line(&tactics.world.sight, from, to)
                })
            }
            _ => None,
        };
        bot.reflex.set_sights_up(pick);
        // [Research] The unit a capturer's play leashed it to: its stands, for the reflex (`reflex::Leashed`).
        let leashed = bot
            .intent_is_current()
            .then_some(bot.playing.intent.leash)
            .flatten()
            .and_then(|leash| self.memo.unit_spots()?.units().get(usize::from(leash.unit)))
            .map(|unit| reflex::Leashed::new(&unit.stands));
        react(&due, bot, state, (&self.features.weapons, &self.features.shots), leashed, notes);
        wielder::fire(bot, due.me, self.tracker.artefact_key(bot.place), now);
        alert::stage(&due, bot, state, &percepts, self.tracker.env_changes());
        if let Some(at) = bot.reflex.take_let_go() {
            self.features.holds.grenade(bot.place, at);
            bot.features.alert.has_thrown(bot.place);
        }
        self_kill(&due, bot, body, &self.memo, &mut crew.ground, notes);
        if now < bot.clocks.pause_until {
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
        bot.reckoning.world_feet = self
            .tracker
            .body(bot.place)
            .and_then(|body| body.fix())
            .filter(|fix| fix.alive)
            .and_then(|fix| fix.feet.map(|feet| (feet, fix.time)));
        let Some(step_name) = decide(&due, bot, state, &self.memo, &self.features.weapons, notes) else {
            return;
        };
        // [traps] A bot that carries traps may start to put one down.
        traps::think(bot, &due, &self.memo, state, others_standing, notes);
        // [trap_react] A trap that is not the team's: a chance to notice it.
        trap_react::think(bot, &due, state);
        if self.trace.enabled() && now >= bot.logs.last_trace + tuning.think.trace_every_ms {
            bot.logs.last_trace = now;
            let line = serde_json::json!({
                "t": now, "bot": bot.place, "pos": me.feet.to_array(), "health": me.health,
                "play": format!("{:?}", bot.playing.assignment.as_ref().map(|a| a.kind)),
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
        play: PlayNow,
        view: &MatchView,
        made: &mut Vec<Made>,
    ) {
        let Some(scope) = self.bots[index].as_ref().map(Bot::scope) else {
            return;
        };
        let tuning = self.tuning_for(index, scope);
        let Some(bot) = self.bots[index].as_mut() else {
            return;
        };
        let Some(entered) = bot.life.entered else {
            return;
        };
        bot.logs.tracing = self.trace.enabled();
        bot.reflex.notes.tracing = bot.logs.tracing;
        let world = self.tactics.as_ref().map(|t| t.world.clone());
        let searching = &mut self.features.searching;
        // [press forecast] One forecast of a press a poll for the match's bots, and its learned links (`body::PressMatch`).
        let press = &mut self.features.press;
        press.token.begin(view.clock);
        let mut ctx = TickCtx {
            state: self.sides.of_mut(scope),
            tuning: &tuning,
            play,
            view,
            tracker: &mut self.tracker,
            tactics: &self.tactics,
            world: world.as_deref(),
            searching,
            press,
            #[cfg(feature = "jump-test")]
            jump_test: &mut self.jump_test,
            made,
        };
        for time in bot.encoder.ticks(view.clock, entered + START_AFTER_MS) {
            bench!(bot.bench.driven_at(view.clock));
            let reckoned = ctx.reckon(bot, time);
            let decision = ctx.drive(bot, time, &reckoned);
            // [A318] The route points each decided tick, folded per side: the stand-in camper's and the bots' (a bench line).
            #[cfg(test)]
            if let Some((route, _)) = bot.routing.route.as_ref() {
                let camper = self.bench_camper.as_ref().is_some_and(|camper| camper.place() == bot.place);
                let hash = &mut self.bench_route_hash[usize::from(!camper)];
                for point in route.points() {
                    for v in [point.at.x, point.at.y, point.at.z] {
                        *hash = hash.wrapping_mul(0x100_0000_01b3) ^ u64::from(v.to_bits());
                    }
                }
            }
            let decision = ctx.gate(bot, time, decision);
            let encoded = encode(bot, time, decision);
            ctx.track(bot, time, reckoned.may_jump, &encoded);
            ctx.send(bot, time, encoded);
        }
        for line in bot.logs.traced.drain(..) {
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
struct Sensed {
    percepts: Vec<Percept>,
    vulnerable: Vec<know::VulnerableCue>,
    quiet: bool,
}

/// The tick's input as sent, to the reflex's mirror of the kick ([`reflex::Reflex::sent`]: the part of the pitch turn the kick
/// takes); [TR2] the fired bursts it ended go into the bot's trace lines ([`reflex::Reflex::take_fired_notes`], with the trace on).
fn sent(bot: &mut Bot, time: u32, keys: u32, pitch: f32) -> f32 {
    let taken = bot.reflex.sent(time, keys, pitch);
    bot.logs.traced.extend(bot.reflex.take_fired_notes());
    taken
}

/// How a bot looks at men: by the eyes of a man of a group who neither searches nor fights, or, with none, as well as its skill has it.
struct Looks<'a> {
    reflex: &'a reflex::Reflex,
    skill: f32,
    eyes: Option<&'a Eyes>,
}

/// One look at `enemy`, some part of whom shows to the bot, for its gauge ([`Memory::notices`]): how much of him the leaves between them
/// hide, how long he takes to be noticed in the open, and what gives him away. `far`: how far off he is ([`sense::sense_looks`]).
fn look_at(due: &Due, looks: &Looks<'_>, state: &SideState, (enemy, percept, far): (&PlaceView, &Percept, f32)) -> Look {
    let Due { now, view, me, tactics, tuning } = *due;
    let shots = view.sounds.iter().filter(|sound| sound.from == enemy.place && sound.kind == view::SoundKind::Shot);
    let fired = shots.max_by_key(|sound| sound.time).map(|sound| (sound.time, sound.at));
    let lately = |time: u32| view.clock.saturating_sub(time) <= noticing::SHOT_MS;
    let shot = fired.is_some_and(|(time, _)| lately(time));
    let plainly = (enemy.feet - me.feet).length() <= noticing::NEAR_M
        || looks.reflex.hit_by(enemy.place, now, noticing::SHOT_MS)
        || shot && sense::aims_at(enemy, me.chest(), noticing::AIMED_DEG);
    let expected = state.knowledge.shown_at(enemy.place, percept.at);
    // The kill feed tells a death with the next world, up to about a second after it; unalarmed guards do not break
    // foliage concealment over an unseen or silent kill.
    let killed = || looks.eyes.is_none() && state.features.threat.deaths.iter().any(|death| death.killer == Some(enemy.place) && lately(death.time));
    let open = match looks.eyes {
        Some(eyes) => Open::unseen(eyes.sure_after(far, sense::figure(enemy, shot, &tuning.sense), &tuning.alert.eyes)),
        None => Open::Delay(open_notice_ms(due, looks.skill, percept.at, percept.busy || expected)),
    };
    Look {
        who: enemy.place,
        at: percept.at,
        time: percept.time,
        hidden: noticing::asked(|| {
            if looks.eyes.is_some() {
                tactics.leaves.hidden_upper(me.eye(), percept.at, enemy.crouched())
            } else {
                tactics.leaves.hidden(me.eye(), percept.at, enemy.crouched())
            }
        }),
        open,
        given_away: match (plainly, shot || killed()) {
            (true, _) => GivenAway::Plainly,
            (false, true) => GivenAway::ByAShot,
            (false, false) => GivenAway::Not,
        },
        expected,
        fired,
    }
}

/// How long a man at `at` takes to be noticed in the open, ms; `told`: he moves or shoots, or the bot expects him there.
fn open_notice_ms(due: &Due, skill: f32, at: Vec3, told: bool) -> u32 {
    let factor = signals::mix(due.tuning.aim.notice, skill);
    sense::notice_ms(&due.tuning.sense, at.distance_xz(due.me.feet), told, factor)
}

/// The senses: sight (the order turns each think, so no enemy waits long for a ray), hearing. `state`: the bot's side's.
fn sense(due: &Due, bot: &mut Bot, state: &SideState, rays: &mut RayBudget) -> Sensed {
    let Due {
        now,
        view,
        me,
        tactics,
        tuning,
    } = *due;
    let sounds = bot.sensing.heard.take(&view.sounds);
    let overlooked = alert::overlooked(bot, view);
    let enemies: Vec<Place> = view.enemies_of(bot.side).map(|p| p.place).filter(|enemy| !overlooked.contains(enemy)).collect();
    let live: Vec<(Place, u32)> = bot.memory.live_sights().collect();
    // The sights it has are looked at again first, then the enemies it has
    // not looked at the longest (research B5).
    let order = sense::look_order(
        &enemies,
        |who| live.iter().any(|&(live, _)| live == who),
        |who| bot.sensing.tested.get(who).copied().unwrap_or(0),
    );
    // Smoke hides what is behind it, as the team's tuning reads it (`smoke.rs`).
    let veil = view.smoke.veil(view.clock, &tuning.smoke);
    let eyes = alert::eyes(bot, state, &tuning.alert);
    let senses = sense::Senses::by(eyes.as_ref(), state.features.alert.is_some(), tuning);
    // What hides a man is asked once a think for each in a clear line, and never with the leaves off.
    let leaves_s = tuning.sense.leaves_s;
    let (mut percepts, looks) = sense::sense_looks(
        &sense::LookFrom { me, view, sight: &tactics.world.sight, veil, tuning: &tuning.sense },
        &senses,
        sounds,
        &order,
        |enemy, percept, far| {
            let looks = Looks { reflex: &bot.reflex, skill: bot.skill, eyes: eyes.as_ref() };
            eyes.is_none() && leaves_s <= 0.0 || bot.memory.notices(&look_at(due, &looks, state, (enemy, percept, far)), now, leaves_s)
        },
        rays,
        &mut bot.rng,
    );
    percepts.retain(|percept| !overlooked.contains(&percept.who));
    bot.measured.heard.add(&std::mem::take(&mut rays.heard));
    // Fair audio/visual enemy vulnerability cues (`SoundKind::{Reload, Switch, PinPull, Use}`), 0 raycasts. The mates learn of them too, so
    // a man of a group who is not alarmed makes none.
    let mut vulnerable: Vec<know::VulnerableCue> = Vec::new();
    let of_the_busy = if eyes.is_none() { sounds } else { &[] };
    for sound in of_the_busy {
        let kind = match sound.kind {
            view::SoundKind::Reload => know::VulnerableKind::Reload,
            view::SoundKind::Use => know::VulnerableKind::Use,
            view::SoundKind::PinPull => know::VulnerableKind::PinPull,
            view::SoundKind::Switch => know::VulnerableKind::Switch,
            _ => continue,
        };
        let Some(enemy) = view.place(sound.from).filter(|p| p.alive && view.is_foe(me.side, p)) else {
            continue;
        };
        if view.deaths.iter().any(|d| d.place == sound.from && sound.time <= d.time) {
            continue;
        }
        let d3 = (me.feet - sound.at).length();
        let heard_fair = d3 <= senses.hearing.sound(sound, enemy).to_m.min(know::VULN_HEARD_MAX_M);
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
            Source::Heard if percept.busy => bot.sensing.shots_known.fired(percept.who, percept.time),
            Source::Seen => {
                for sound in sounds.iter().filter(|sound| sound.from == percept.who && sound.kind == view::SoundKind::Shot) {
                    bot.sensing.shots_known.fired(percept.who, sound.time);
                }
            }
            _ => {}
        }
    }
    // A sight it had, lost to smoke: one note (the reflex's notes, taken at its think).
    for &(who, outcome) in &looks {
        if outcome == LookOutcome::Failed(Miss::Smoke) {
            let had = live.iter().any(|&(live, _)| live == who);
            if had {
                bot.reflex.note_smoke(format!("lost player {who} to smoke (a look)"));
            }
            bench!(super::smoke::tally::add(
                bot.side,
                if had { super::smoke::tally::Event::SightLost } else { super::smoke::tally::Event::NotSeen },
            ));
        }
    }
    // And one it had, lost behind leaves.
    for &(who, outcome) in &looks {
        if outcome == LookOutcome::Failed(Miss::Leaves) && bot.memory.seen(who, now, view.clock).is_some() {
            bot.reflex.lost_to_leaves(who);
        }
    }
    for &(who, outcome) in &looks {
        if matches!(outcome, LookOutcome::Seen | LookOutcome::Failed(Miss::Blocked | Miss::Smoke | Miss::Leaves)) {
            if bot.sensing.tested.len() <= who {
                bot.sensing.tested.resize(who + 1, 0);
            }
            bot.sensing.tested[who] = now;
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
fn tell_looks(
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
fn schedule(bot: &mut Bot, tuning: &Tuning, now: u32) -> bool {
    if bot.life.entered.is_none() || now < bot.clocks.next_think {
        return false;
    }
    bot.clocks.next_think = now
        + bot.rng.range(
            tuning.think.think_ms.0 as f32,
            tuning.think.think_ms.1 as f32,
        ) as u32;
    true
}

/// Whether the bot has a man who stands at `at` in its sight now, were he there: in its view, near enough, no wall and no smoke before
/// his chest, and no leaves that would keep it from noticing him at once. A ray of the poll's budget; refused it, the bot has not
/// looked.
fn man_in_sight(due: &Due, at: Vec3, rays: &mut RayBudget) -> bool {
    let Due { view, me, tactics, tuning, .. } = *due;
    let (eye, chest) = (me.eye(), at + Vec3::new(0.0, super::leaves::CHEST_M, 0.0));
    (chest - eye).length() <= tuning.sense.sight_m
        && sense::in_view(me.feet, me.yaw, at, tuning.sense.view_deg)
        && !view.smoke.veil(view.clock, &tuning.smoke).hides(eye, chest)
        && rays.take(me.place)
        && tactics.sees(eye, chest)
        && !noticing::would_hide(&tactics.leaves, tuning.sense.leaves_s, eye, at)
}

/// The nearest man of another side who is no foe of the bot's and no ally, and whom it has in sight, with how far he is.
fn stranger_before(due: &Due, bot: &Bot, rays: &mut RayBudget) -> Option<(Place, f32)> {
    let Due { view, me, .. } = *due;
    let is_stranger = |him: &&PlaceView| {
        him.present && him.alive && !view.is_foe(bot.side, him) && !view.relations.are_allies(bot.side, him.side)
    };
    let mut strangers: Vec<(Place, f32, Vec3)> = view
        .places
        .iter()
        .filter(is_stranger)
        .map(|him| (him.place, (him.feet - me.feet).length(), him.feet))
        .collect();
    strangers.sort_by(|one, other| one.1.total_cmp(&other.1));
    strangers.into_iter().find(|&(_, _, feet)| man_in_sight(due, feet, rays)).map(|(place, away_m, _)| (place, away_m))
}

/// What the bot's team learns from what it sensed and what the team tells the bot: the callouts, an enemy carrying a battery, the
/// cheats' percepts, what the minimap shows of an enemy, a fall by a battery, the teammates' callouts. Gives all the percepts of
/// this think.
fn share(
    due: &Due,
    bot: &mut Bot,
    state: &mut SideState,
    tracker: &Tracker,
    sensed: Sensed,
    weapons: &[Option<reflex::WeaponKind>],
    rays: &mut RayBudget,
) -> Vec<Percept> {
    let Due {
        now,
        view,
        me,
        tactics,
        tuning,
        ..
    } = *due;
    let Sensed {
        mut percepts,
        vulnerable,
        quiet,
    } = sensed;
    let tells = bot.features.alert.has_told();
    for cue in vulnerable.into_iter().filter(|_| tells) {
        state.knowledge.note_vulnerable(cue, now);
    }
    for percept in &percepts {
        // [#1861] A sight of him, or his shot heard, shows the team his weapon.
        if tells && (percept.source == Source::Seen || (percept.source == Source::Heard && percept.busy)) {
            state.knowledge.enemies.weapons.learn(percept.who, weapons.get(percept.who).copied().flatten(), percept.time);
        }
        state
            .knowledge
            .call_out(bot.place, me.feet, percept, tuning.sense.callout_ms);
        // An enemy seen carrying one of the mode's batteries (it is in his hands).
        if percept.source == Source::Seen
            && view.objective().has_items()
            && let Some(battery) = view.place(percept.who).and_then(|p| p.carried.battery())
        {
            state
                .knowledge
                .saw_carrying(percept.who, battery, percept.at, percept.time);
        }
    }
    percepts.extend(cheats::cheat_percepts(
        bot.side,
        view,
        &state.knowledge.stolen.thefts,
        &tuning.cheats,
        state.cheats.as_mut(),
        me.feet,
        quiet,
        &mut bot.rng,
    ));
    let notice_ms = |at| open_notice_ms(due, bot.skill, at, true);
    let dot = state.knowledge.carrier_dot(view, me, tactics, &percepts, |at| man_in_sight(due, at, rays), notice_ms);
    percepts.extend(dot);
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
    if let Some(a) = bot.playing.assignment.as_ref()
        && a.kind == PlayKind::Collect
        && let plays::TargetRef::Battery(battery) = a.target
        && let Some(at) = state.knowledge.battery(battery).map(|k| k.at).or_else(|| {
            match view.batteries.get(battery) {
                Some(BatteryState::Free(at)) if tuning.cheats.batteries => Some(*at),
                _ => None,
            }
        })
        && me.feet.distance_xz(at) <= tuning.number(plays::collect::n::FALL_NEAR_M)
        && me.feet.y < at.y - plays::collect::BELOW_STAND_M
        && tracker
            .body(bot.place)
            .and_then(|body| body.last_error())
            .is_some_and(|error| error > REPLAN_ERROR_M)
    {
        state.knowledge.fell_near(bot.place, at, now);
    }
    percepts.extend(state.knowledge.heard_by(bot.place, me.feet, now));
    percepts
}

/// With the battery cheat off, the batteries and spawners' spots the bot sees become its team's knowledge.
fn sense_batteries(
    due: &Due,
    bot: &mut Bot,
    state: &mut SideState,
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
        let missing = plays::batteries_unaccounted(view, bot.side, &state.knowledge) > 0;
        let worth: Vec<bool> = (0..tactics.world.map.battery_spawners.len())
            .map(|index| {
                missing
                    && plays::spawner_worth_checking(view, &state.knowledge, tactics, tuning, index)
            })
            .collect();
        sense::sense_batteries(
            &sense::LookFrom {
                me,
                view,
                sight: &tactics.world.sight,
                veil: view.smoke.veil(view.clock, &tuning.smoke),
                tuning: &tuning.sense,
            },
            &tactics.world.map.battery_spawners,
            &mut state.knowledge,
            |index| worth[index],
            rays,
        );
        for text in state.knowledge.loose.battery_notes.drain(..) {
            bot.note(notes, now, text);
        }
    }
}

/// The memory takes the percepts, each after its notice time.
fn remember(due: &Due, bot: &mut Bot, knowledge: &TeamKnowledge, percepts: &[Percept]) {
    let Due { now, tuning, .. } = *due;
    let skill = bot.skill;
    bot.memory.update(
        percepts,
        now,
        |p: &Percept| open_notice_ms(due, skill, p.at, p.busy || knowledge.shown_at(p.who, p.at)),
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
        side: bot.side,
        eye,
    };
    // A cloud is seen in the view, within `see_m`, along a clear line on the map no other cloud hides.
    let see_m = t.see_m.get();
    let veil = view.smoke.veil(view.clock, t);
    let _learnt = bot.smokes.clouds.update(who, &view.smoke, veil, view.clock, t, |middle| {
        eye.distance_xz(middle) <= see_m
            && super::sense::in_view(feet, yaw, middle, view_deg)
            && tactics.sees(eye, middle)
    });
    #[cfg(test)]
    for (source, &n) in super::smoke::CloudSource::ALL.iter().zip(&_learnt) {
        for _ in 0..n {
            super::smoke::tally::add(bot.side, super::smoke::tally::Event::learnt(*source));
        }
    }
    let Some(watch) = bot.smokes.clouds.edge_to_watch(who, feet, &view.smoke, view.clock, t) else {
        return;
    };
    let shown = bot.reflex.watch_smoke(watch.at, now, now + t.watch_ms);
    bench!(super::smoke::tally::add(
        bot.side,
        if shown { super::smoke::tally::Event::EdgeWatch } else { super::smoke::tally::Event::WatchBusy },
    ));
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

/// The reflex thinks (`Reflex::think_with`) on what the bot remembers; its throw notes and the hit it felt from a direction alone.
fn react(
    due: &Due,
    bot: &mut Bot,
    state: &mut SideState,
    (weapons, shots): (&[Option<reflex::WeaponKind>], &[Option<reflex::EnemyShot>]),
    leashed: Option<reflex::Leashed<'_>>,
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
    let in_push_commit = (matches!(state.knowledge.orders.push, super::push::Push::Commit { .. })
        && state.knowledge.orders.push.role(bot.place).is_some())
        || state.knowledge.orders.tdm_strike.is_committed(bot.place);
    let mate_fighting_same = bot.reflex.target().is_some_and(|enemy| {
        state
            .knowledge
            .fights.fighting
            .iter()
            .any(|f| f.mate != bot.place && f.enemy == enemy)
    });
    let target_flushed = bot.reflex.target().is_some_and(|enemy| {
        state.knowledge.orders.threat.is_shooter_flushed(enemy, now)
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
        .orders.threat
        .jobs
        .iter()
        .find(|j| j.pinner.is_some_and(|p| p.place == bot.place))
        .filter(|j| {
            j.flanker
                .is_some_and(|f| view.place(f.place).is_some_and(|p| p.alive))
        })
        .and_then(|j| state.knowledge.orders.threat.line(j.spot).map(|l| l.shooter))
        .or_else(|| {
            super::breach::role_in(&state.knowledge.orders.breaches, bot.place).and_then(|(b, role)| {
                (role == super::breach::BreachRole::Pinner
                    && matches!(
                        b.phase,
                        super::breach::Phase::Go { .. } | super::breach::Phase::Hold { .. }
                    ))
                .then_some(b.shooter)
            })
        })
        .or_else(|| match &state.knowledge.orders.tdm_strike {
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
        .or_else(|| match &state.knowledge.orders.push {
            super::push::Push::Commit { target, escorts, .. }
                if escorts.contains(&bot.place)
                    && me.feet.distance_xz(target.at())
                        <= tuning.mods.push.map_or(25.0, |r| r.group_m) =>
            {
                let group_m = tuning.mods.push.map_or(25.0, |r| r.group_m);
                bot.reflex.last_fire_target(now, 4_000).or_else(|| {
                    state
                        .knowledge
                        .orders.threat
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
    };
    let worn = std::sync::Arc::clone(&bot.features.crossing.armour);
    let armour = move |hit_box: &str| worn.against(hit_box, "ranged");
    let sit = reflex::Situation {
        view,
        tactics: Some(tactics),
        team: Some(&state.knowledge),
        side: bot.map_side,
        partner: bot.playing.partner,
        weapon: bot.weapon(weapons, tuning),
        weapons,
        shots,
        // [FT1] Its own pools, and its armour against a hit on a box, its kit in use's (the zones' armour holds the worn
        // items).
        pools: bot.features.stock.pools,
        armour: &armour,
        cover: Some(tuning.cover.rule()),
        hit_source: bot.hits.fight_hit_source,
        tempo,
        leashed,
        tactics_skill: bot.tactics_skill,
    };
    // A bullet that hit it, a limb's too (the hit marker and the stagger), as the world last showed: [Gap 14] an enemy's.
    bot.reflex.bullet_hit(bot.hits.fight_hit_ms);
    // A man of a mission's group throws at nobody before his gun is up: a sound makes him look.
    bot.reflex.hold_throws(bot.gun_now() != Gun::Free);
    // [fix-team 5 T7] The held-spot frag's share at its skill.
    bot.reflex.set_held_frag_share(tuning.skill.tactics.map_or(1.0, |t| t.share(crate::v026g::bots::tuning::Tactic::Frags, bot.tactics_skill)));
    bot.reflex.set_spotting(bot.features.alert.kind().spots);
    thrower::order(bot, me, view, now, &tuning.aim.combat);
    bot.reflex.set_mark(bot.features.alert.mark());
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
        Some((victim, until)) => state.knowledge.enemies.wounds.push_claim(victim, bot.place, until),
        None => state.knowledge.enemies.wounds.push_release(bot.place),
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
            &mut state.knowledge.orders.threat,
            spot_id,
            at,
            blast_at,
        );
        state.knowledge.note_flushed_zone(at, blast_at);
    }
    // Hit from a direction alone (the HUD's marker): its callout, once it can tell.
    if bot.features.alert.has_told()
        && let Some((at, bearing)) = bot.reflex.take_hit_note()
    {
        state.knowledge.call_shot_from(know::ShotFrom {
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

/// A think of a player alone for its clock of getting nowhere, and whether it is stuck beyond doubt ([`stuck::Nowhere`]).
fn gets_nowhere(due: &Due, bot: &mut Bot, body: stuck::BodySeen) -> Option<stuck::GivesUp> {
    let Due { now, tactics, tuning, .. } = *due;
    let shown = stuck::Shown {
        side: bot.side,
        now,
        body,
        prowls: prowls(bot),
        by_keys: bot.playing.intent.straight,
        keys: bot.keying.sent_keys,
        man_in_sight: bot.memory.tracks().iter().any(|track| track.sight_since.is_some()),
        aims_at_one: bot.reflex.target().is_some(),
        last_hit_ms: bot.hits.fight_hit_ms,
        heals: plays::heal::at_work(&bot.features.stock.pantry, now),
        sound_legs: bot.hits.hurt.may_jump(now) && !bot.stuck.fall_locked(now),
        in_pocket: tactics.escapes.trapped(bot.place).is_some(),
    };
    bot.freeing.nowhere.think(&shown, bot.routing.no_ways.no_way_at());
    bot.freeing.nowhere.gives_up(&bot.stuck, bot.features.memory.prowling.steps_back(tuning))
}

/// The living body of `place` as the latest world shows it.
fn body_seen(tracker: &Tracker, place: Place) -> Option<stuck::BodySeen> {
    let fix = tracker.body(place)?.fix().filter(|fix| fix.alive)?;
    let feet = fix.feet?;
    let beside = tracker.neighbour_of(place, feet).is_some_and(|other| other.distance_m <= stuck::BESIDE_M);
    Some(stuck::BodySeen { feet, world_ms: fix.time, beside })
}

/// Whether the bot has meant to get on in a run of Prowl since its last think, its keys going to the game: a blind stop
/// (`UnstickTuning::blind_stop_ms`) takes the walk keys its drive holds.
fn prowls(bot: &Bot) -> bool {
    let means_to = matches!(&bot.playing.running, Some(plays::Running::Prowl(run)) if run.means_to_walk());
    bot.clocks.blind_since.is_none() && bot.intent_is_current() && means_to
}

/// The last resort ([`stuck::SelfKill`]): a bot with nothing left to try, 60 s on, in no fight and carrying nothing, kills itself
/// (`Encoder::self_kill`), as the owner decided; the facts are read here once, the rules are `stuck::self_kill_step`'s.
/// `body`: a player alone's, by the latest world.
fn self_kill(due: &Due, bot: &mut Bot, body: Option<stuck::BodySeen>, memo: &plays::memo::Memo, ground: &mut stuck::CrewGround, notes: &mut Vec<Note>) {
    let Due {
        now,
        view,
        me,
        tuning,
        ..
    } = *due;
    if tuning.unstick.suicide_after_ms.is_none() && bot.freeing.self_kill == stuck::SelfKill::default() {
        return;
    }
    ground.self_kills.retain(|&at| now < at.saturating_add(60_000));
    // The last time an enemy was sensed by the bot's own senses (a cheat's place does not count), or a bullet hit it.
    let sensed = bot
        .memory
        .tracks()
        .iter()
        .filter_map(|track| track.own.map(|(_, at)| at))
        .chain(bot.hits.fight_hit_ms)
        .max();
    let gives_up = body.and_then(|body| gets_nowhere(due, bot, body));
    let mut facts = stuck::Facts {
        now,
        hopeless: match &gives_up {
            Some(gives_up) => Some(stuck::Hopeless { since: now.saturating_sub(gives_up.tried_ms), why: stuck::HopelessWhy::Nowhere }),
            None => bot.stuck.hopeless(now, me.spawned),
        },
        quiet_ms: sensed.map_or(u32::MAX, |at| now.saturating_sub(at)),
        hit_quiet_ms: bot.hits.fight_hit_ms.filter(|&at| at >= me.spawned).map_or(u32::MAX, |at| now.saturating_sub(at)),
        life_ms: now.saturating_sub(me.spawned),
        match_ms: (view.time.played_s * 1_000.0) as u32,
        carrying: view.objective().carries(me),
        tickets: view.objective().tickets(view, bot.side),
        comes_back: view.objective().may_respawn(view, bot.side),
        since_last_ms: bot.freeing.self_killed_at.map(|at| now.saturating_sub(at)),
        team_last_minute: ground.self_kills.len() as u32,
    };
    // A zone that opens a way by itself is waited for: asked last, it takes a few searches.
    if let (Some(stuck::BodySeen { feet, .. }), Some(stuck::GivesUp { proof: stuck::Proof::WaysFailed { links, .. }, .. })) = (body, &gives_up)
        && bot.freeing.self_kill == stuck::SelfKill::Ready
        && facts.refusal(&tuning.unstick, false).is_none()
    {
        let ends = bot.features.memory.prowling.ways_off(memo, due.tactics, feet, stuck::ROUND_M);
        if stuck::way_opens(due.tactics, feet, &ends, links, now, bot.map_side) {
            bot.freeing.nowhere.waits();
            facts.hopeless = bot.stuck.hopeless(now, me.spawned);
        }
    }
    let (next, act) = stuck::self_kill_step(bot.freeing.self_kill, &facts, &tuning.unstick);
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
                bot.freeing.self_kill,
            ),
        );
    }
    #[cfg(test)]
    {
        if matches!((bot.freeing.self_kill, next), (stuck::SelfKill::Sent { .. }, stuck::SelfKill::Barred)) {
            stuck::self_kills::count(2);
        }
    }
    bot.freeing.self_kill = next;
    let Some(stuck::SelfKillAct::Send { again }) = act else {
        return;
    };
    bot.encoder.self_kill(tuning.unstick.suicide_ticks);
    if !again {
        bot.freeing.self_killed_at = Some(now);
        ground.self_kills.push(now);
    }
    bench!(stuck::self_kills::count(usize::from(again)));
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
    if let (Some(stuck::Hopeless { why: stuck::HopelessWhy::Nowhere, .. }), Some(gives_up)) = (facts.hopeless, &gives_up) {
        bench!(bot.bench.gave_up += u32::from(!again));
        bot.note(
            notes,
            now,
            format!(
                "self_kill{}: nowhere, tried for {} s of {} s at {:?}; {}",
                if again { " again" } else { "" },
                gives_up.tried_ms / 1_000,
                gives_up.there_ms / 1_000,
                me.feet.to_array(),
                gives_up.text(),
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
fn decide(
    due: &Due,
    bot: &mut Bot,
    state: &mut SideState,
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
    let Some(mut running) = bot.playing.running.take() else {
        bot.set_intent(Intent::stay());
        return None;
    };
    // [bot traps] Its goals on cool-down (`unreachable.rs`): those whose cool-down ran out or that it stands away from go, each
    // with its line; the rest join its own no-way goals for the play.
    if !bot.routing.no_ways.unreachable.is_empty() {
        let region = tactics.world.grid.locate(me.feet, unreachable::STAND_M).map(|n| tactics.regions().of(n));
        for (goal, why) in bot.routing.no_ways.unreachable.release(region, now) {
            // [S3] No `nav: ` on this line: the decision digest hashes it.
            bot.logs.nav_log.push_as(nav_log::Kind::Unreachable, now, unreachable::released_line(goal, why, now), super::NoteKind::Decision);
        }
    }
    let no_way_to = bot.routing.no_ways.no_ways_for_play(now);
    let target = bot
        .playing.assignment
        .as_ref()
        .map_or(plays::TargetRef::None, |a| a.target);
    let in_take = running.in_take().then_some(target);
    let capture_arriving = running.capture_arriving(me.feet).then_some(target);
    let shut_landings: Vec<stuck::Shut> = bot.stuck.shut_landings(now).collect();
    bot.features.alert.stands_at(me.feet);
    let cx = Ctx {
        now,
        view,
        me,
        bot: BotFacts {
            personality: bot.personality(tuning),
            skill: bot.tactics_skill,
            weapon: bot.weapon(weapons, tuning),
            map_side: bot.map_side,
            current: bot.playing.assignment.as_ref().map(|a| (a.kind, a.target, a.since)),
            slot: bot.playing.assignment.as_ref().and_then(|a| a.slot),
            last_ran: &bot.playing.last_ran,
            duty: bot.features.alert.keeps(bot.playing.duty.as_ref()),
            at_peace: bot.features.alert.posing != Posing::No,
            in_scene: bot.features.alert.in_scene,
            resumes: bot.playing.resumes.as_ref(),
            hit_ms: bot.hits.fight_hit_ms,
            errand: bot.features.alert.errand(),
            withdrawal: bot.features.alert.withdrawal(),
            ground: bot.features.alert.ground(),
            hunters: bot.features.alert.hunters(),
            at_ease: bot.features.alert.is_at_ease(),
            is_unarmed: bot.features.alert.is_unarmed(),
            keeps_to_post: bot.features.alert.keeps_to_post(),
            ducks: bot.features.alert.ducks(),
            gaps: bot.features.alert.gaps(),
            partner: bot.playing.partner,
            paired: bot.playing.paired,
            pantry: &bot.features.stock.pantry,
            pools: bot.features.stock.pools,
            zone_armour: &bot.features.crossing.armour,
            no_way_to: &no_way_to,
            own_no_way_to: &no_way_to,
            no_way: bot.routing.no_ways.held(),
            set_aside: &bot.features.memory.set_aside,
            failed_stands: &bot.features.memory.failed_stands,
            prowling: &bot.features.memory.prowling,
            at_stay: bot.features.memory.at_stay.as_deref(),
            use_pressed: bot.playing.use_pressed,
            dry: bot.reflex.dry(),
            hit: bot.reflex.last_hit(),
            ammo: bot.ammo(),
            hands: bot.hand_times(),
            crossing: walks_crossing(bot),
            held_choke: bot.playing.held_choke,
            in_take,
            capture_arriving,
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
        grab: Default::default(),
    };
    let mut rng = bot.rng.clone();
    bench!(super::hold_trace::at(me.feet));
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
    // A man on his duty is not given something else to do for want of a way: he stands where he is until one opens. Whether any leads on is
    // for the drive's search to find out, which says so in the log.
    let is_on_duty = running.goes_on_foot();
    let step = match step {
        Step::Continue(intent) if is_on_duty && goal_shut(&intent, me, view.objective(), &no_way_to, now) => {
            Step::Continue(Intent { go: Go::Stay, ..intent })
        }
        step => step,
    };
    let leaves_ground = matches!(&step, Step::Continue(intent) if !is_on_duty && plays::goals::leaves_ground(intent, running.kind(), cx.bot.ground));
    // [goal check] A new goal the drive's plain search would refuse at once, with no crossing asked (`Ctx::search_refuses`): a
    // play whose own choice does not ask it (a teammate's spot, a threat's) is left now, as after the search's refusal, not stood
    // at with no way while the search is asked again.
    let refused_goal = match &step {
        Step::Continue(intent) if !intent.straight && !is_on_duty => match intent.go {
            Go::To { at, .. }
                if !matches!(bot.playing.intent.go, Go::To { at: old, .. } if old.distance_xz(at) <= super::drive::REPLAN_MOVED_M)
                    && cx.search_refuses(at, intent.objective) =>
            {
                Some(at)
            }
            _ => None,
        },
        _ => None,
    };
    // [owner-5] The log's lines the play's step wrote.
    super::nav_log::Lines::write(cx.lines.take(), &mut bot.logs.nav_log, now);
    let set_aside = running.take_set_aside();
    if !set_aside.is_empty() {
        bot.features.memory.set_aside.retain(|&(_, _, until)| until > now);
        bot.features.memory.set_aside.extend(set_aside);
    }
    let step_name = running.step_name();
    #[cfg(test)]
    if crossfire_going && step_name == "Hold" {
        plays::crossfire::bench::arrived(bot.place, now);
    }
    bot.playing.running = Some(running);
    if let Some(at) = claim {
        state.knowledge.claim(me.place, at, now);
    }
    // [take.clear_first] The man it knows by his spot at a loose battery: the team's, for a Breach on him.
    if let Some(hold) = battery_hold {
        state.knowledge.hold_battery(hold);
    }
    match step {
        Step::Continue(_) if leaves_ground => {
            if let Some(a) = bot.playing.assignment.as_ref() {
                bot.features.memory.set_aside.retain(|&(_, _, until)| until > now);
                bot.features.memory.set_aside.push((a.kind, a.target, now + plays::SET_ASIDE_MS));
            }
            bot.end_play(now, "its goal is off the ground he holds", notes);
            state.clock.wake(Wake::At(now + 200));
        }
        // [goal check] Its new goal one the drive's search refuses at once: as after that search, the goal on cool-down
        // (`unreachable.rs`) and the play set aside while it holds.
        Step::Continue(_) if refused_goal.is_some() => {
            bench!(super::tactics::goal_check_counts::left());
            let until = now + unreachable::COOL_DOWN_MS;
            if let Some(at) = refused_goal
                && let Some(from) = tactics.world.grid.locate(me.feet, unreachable::STAND_M)
            {
                bot.routing.no_ways.unreachable.note(at, tactics.regions_reached(from), now);
            }
            if let Some(a) = bot.playing.assignment.as_ref() {
                bot.features.memory.set_aside.retain(|&(_, _, until)| until > now);
                bot.features.memory.set_aside.push((a.kind, a.target, until));
                let end = way_end(tactics, state, a.target, me.feet, plays::collect::TakeEnd::NoWay, now);
                take_ended(tuning, state, bot, a.kind, a.target, end, now, notes);
            }
            bot.end_play(now, "no way to its goal: the regions rule it out", notes);
            state.clock.wake(Wake::At(now));
        }
        // Its goal one its own search proved no way to lately: the play
        // is left, set aside while the proof holds, for the commander to
        // choose again (not stood at the goal, searched every 500 ms).
        Step::Continue(intent) if goal_shut(&intent, me, view.objective(), &no_way_to, now) => {
            // [bot traps] Set aside while the proof holds, or only while its cool-down does when that alone shut it.
            let until = match intent.go {
                Go::To { at, .. } if !goal_shut(&intent, me, view.objective(), bot.routing.no_ways.proven_no_ways(), now) => bot.routing.no_ways.unreachable.until(at, now),
                _ => None,
            }
            .unwrap_or(now + NO_WAY_KEEP_MS);
            if let Some(a) = bot.playing.assignment.as_ref() {
                bot.features.memory.set_aside.retain(|&(_, _, until)| until > now);
                bot.features.memory.set_aside.push((a.kind, a.target, until));
                let end = way_end(tactics, state, a.target, me.feet, plays::collect::TakeEnd::NoWay, now);
                take_ended(tuning, state, bot, a.kind, a.target, end, now, notes);
            }
            bot.end_play(now, "no way to its goal", notes);
            state.clock.wake(Wake::At(now));
        }
        Step::Continue(mut intent) => {
            // Who gets up from a seat does nothing else meanwhile, and stays low until he has.
            if bot.features.alert.rises_until.is_some() {
                intent = plays::Intent::stay().crouched();
            }
            // Who stands turns where the story has turned him, or to who talks to him.
            // No look back takes his aim from where he expects a man, or from a thing that he uses.
            let holds_his_aim = bot.features.alert.heeding.looks_back() && matches!(intent.look, plays::Look::Watch(_) | plays::Look::Use(_));
            if let Some(at) = bot.features.alert.looks_at(view).filter(|_| intent.go == Go::Stay && !holds_his_aim) {
                intent.look = plays::Look::At(at);
            }
            bot.keying.press |= intent.press;
            // [take.on_the_move] A press the drive made is the play's to read while it asks for one; then it is gone.
            if intent.use_on_meet.is_none() {
                bot.playing.use_pressed = None;
            }
            if let Some(zone) = intent.resupplied.take() {
                bot.gear.resupplies += 1;
                let rounds = bot.top_up();
                bot.note(notes, now, format!("resupplied at zone {zone}: +{rounds} rounds"));
            }
            if let Some(what) = intent.says.take() {
                // It is reckoned for those whom he tells it alone (`foresight::passage`).
                let within_m = (what == mission::words::Bark::GuideNow).then(|| tuning.number(plays::lead::n::TOLD_M));
                bot.features.alert.says(bot.place, what, within_m);
            }
            if let Some(signal) = intent.signals.take() {
                let again_s = tuning.alert.signal_again_s.get();
                let again = std::time::Duration::from_secs_f32(again_s);
                bot.features.alert.gestures.wants(signal, super::alert::Time::of_clock(view.clock), again);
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
                    state.knowledge.taking.takes.stand_failed(failed, now, (rule.keep_s.get() * 1000.0) as u32);
                }
            }
            #[cfg(test)]
            if !bot.intent_is_current() {
                use super::intent_counts::{OTHER_GOAL, REFRESHED, count};
                count(REFRESHED);
                let other = match (bot.playing.intent.go, intent.go) {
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
            state.clock.wake(Wake::At(now));
        }
        Step::Failed(why) => {
            // What it proved out of reach is left as long as a goal no way leads to; another only if the play was quick to fail.
            if let Some(a) = bot.playing.assignment.as_ref()
                && let Some(keep) = plays::left_ms(why).or_else(|| (now < a.since + plays::QUICK_FAIL_MS).then_some(plays::SET_ASIDE_MS))
            {
                bot.features.memory.set_aside.retain(|&(_, _, until)| until > now);
                bot.features.memory.set_aside.push((a.kind, a.target, now + keep));
            }
            // [A394] Failed Collect plays count toward the team's memory, except personal
            // health/pool refusals (`personal_failure`, e.g. chipped health failing `crossing_bears`),
            // which must not lock healthy teammates out via `TeamTakes`.
            if let Some(a) = bot.playing.assignment.as_ref()
                && !plays::collect::personal_failure(why)
            {
                let end = if why == plays::collect::NO_STAND_LEFT {
                    plays::collect::TakeEnd::NoStandLeft
                } else if why.starts_with("could not take it") {
                    plays::collect::TakeEnd::StandsLeft
                } else {
                    way_end(tactics, state, a.target, me.feet, plays::collect::TakeEnd::Failed, now)
                };
                take_ended(tuning, state, bot, a.kind, a.target, end, now, notes);
            }
            bot.end_play(now, why, notes);
            state.clock.wake(Wake::At(now));
        }
    }
    Some(step_name)
}

/// [zone errand] How a play of `target` that ended `end`, for want of a way or by another failure, ended for the team: `end`, or only
/// shut for now, when the zones round the battery shut it for a bot at `feet` for the moment.
fn way_end(
    tactics: &Tactics,
    state: &SideState,
    target: plays::TargetRef,
    feet: Vec3,
    end: plays::collect::TakeEnd,
    now: u32,
) -> plays::collect::TakeEnd {
    let battery = match target {
        plays::TargetRef::Battery(battery) => state.knowledge.battery(battery),
        _ => None,
    };
    let stand = battery.and_then(|known| tactics.stand_to_take(known.at));
    if stand.is_some_and(|stand| tactics.shut_for_now(stand, feet, now)) {
        plays::collect::TakeEnd::ShutForNow
    } else {
        end
    }
}

/// [take.team_memory] A Collect play of `target` ended `end`: the team's memory of the battery hears it
/// (`collect::TeamTakes::play_ended`) and, when it sets the battery aside for the team, the bot says so.
#[allow(clippy::too_many_arguments, reason = "a play's end told to the team: three owners changed, and what ended")]
fn take_ended(
    tuning: &Tuning,
    state: &mut SideState,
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
    if state.knowledge.taking.takes.play_ended(battery, at, end, now, &rule) {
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
    use mission::words::Alert;

    use super::super::{path, tactics};
    use super::smoke_uses::sniper_eyes;
    use super::*;

    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::know::{Percept, SIGHT_GRACE_MS};
    use crate::v026g::bots::leaves::Leaves;
    use crate::v026g::bots::side::{Side, Team};
    use crate::v026g::bots::objective::{Mode, TeamMode};

    /// A man would be in sight before the bot over open ground; not behind its back, nor past a wall, nor behind leaves that hide more
    /// than a third of him. Each look is a ray of the poll's budget, and with none left the bot has not looked.
    #[test]
    fn a_man_would_be_in_sight_in_the_view_with_nothing_between() {
        let mut tactics = tactics::Tactics::new(tactics::tests::field(), 1.0);
        let mut tuning = Tuning::default();
        let at = |x: f32| Vec3::new(x, 0.0, 10.0);
        let me = PlaceView { yaw: super::super::geom::yaw_to(at(25.0), at(35.0)), ..PlaceView::for_test(0, Side::Lone(0), at(25.0)) };
        let view = MatchView::for_test(10_000, vec![me.clone()]);
        let due = Due { now: 10_000, view: &view, me: &me, tactics: &tactics, tuning: &tuning };
        let mut rays = RayBudget::new(2);
        assert_eq!([35.0, 15.0, 45.0].map(|x| man_in_sight(&due, at(x), &mut rays)), [true, false, false], "before it, behind it, past the wall at 40 m");
        assert_eq!((rays.left, rays.starved()), (0, 0), "behind it no ray is cast");
        assert!(!man_in_sight(&due, at(35.0), &mut rays) && rays.starved() == 1);
        for (share, leaves_s, seen) in [(0.3, 2.0, true), (0.5, 2.0, false), (0.5, 0.0, true)] {
            tactics.leaves = Leaves::hiding(share);
            tuning.sense.leaves_s = leaves_s;
            let due = Due { now: 10_000, view: &view, me: &me, tactics: &tactics, tuning: &tuning };
            assert_eq!(man_in_sight(&due, at(35.0), &mut RayBudget::new(1)), seen, "{share} hidden, the leaves' {leaves_s} s");
        }
    }

    /// A bot 10 m before a man on open ground, with nothing between them but leaves: what its senses make of him, think by think.
    struct BeforeLeaves {
        tactics: Tactics,
        tuning: Tuning,
        bot: Bot,
        me: PlaceView,
        him: PlaceView,
        shots: Vec<u32>,
        state: SideState,
    }

    impl BeforeLeaves {
        /// Leaves that hide `share` of him; he looks past the bot.
        fn new(share: f32) -> Self {
            let (here, there) = (Vec3::new(25.0, 0.0, 10.0), Vec3::new(35.0, 0.0, 10.0));
            let tuning = Tuning::default();
            let mut before = Self {
                tactics: Tactics::new(tactics::tests::field(), 1.0),
                bot: Bot::new(1, 0, Side::FIRST, None, &tuning),
                tuning,
                me: PlaceView { feet: here, yaw: super::super::geom::yaw_to(here, there), ..us() },
                him: PlaceView { feet: there, yaw: super::super::geom::yaw_to(there, here) + 0.5, ..enemy(1, 0) },
                shots: Vec::new(),
                state: SideState::fresh(Side::FIRST),
            };
            before.hide(share);
            before
        }

        fn hide(&mut self, share: f32) {
            self.tactics.leaves = Leaves::hiding(share);
        }

        /// The bot is the one man of a mission's group, calm.
        fn on_guard(mut self) -> Self {
            self.bot.features.alert.stands_guard();
            self.state.features.alert = Some(alert::Watch::for_test([0]));
            self
        }

        /// He looks straight at the bot's chest.
        fn aim_at_the_bot(&mut self) {
            let to = self.me.chest() - self.him.eye();
            self.him.yaw = super::super::geom::yaw_to(self.him.feet, self.me.feet);
            self.him.pitch = to.y.atan2(self.him.feet.distance_xz(self.me.feet));
        }

        /// The think at `now`: how the bot sensed him in it, if at all.
        fn think(&mut self, now: u32) -> Option<Source> {
            let Self { tactics, tuning, bot, me, him, shots, state } = self;
            let mut view = view_at(now, vec![me.clone(), him.clone()]);
            let shot = |&time: &u32| view::Sound { from: 1, kind: view::SoundKind::Shot, at: him.feet, time, reach_m: None };
            view.sounds = shots.iter().filter(|&&time| time <= now).map(shot).collect::<Vec<_>>().into();
            bot.memory.set_next_think(now + 300);
            bot.memory.set_sight_window(know::SightWindow::of(&tuning.sense, &tuning.cheats));
            let due = Due { now, view: &view, me, tactics, tuning };
            let sensed = sense(&due, bot, state, &mut RayBudget::new(50));
            remember(&due, bot, &state.knowledge, &sensed.percepts);
            alert::stage(&due, bot, state, &sensed.percepts, &[]);
            assert!(sensed.percepts.iter().all(|p| p.who == 1));
            sensed.percepts.iter().map(|p| p.source).find(|&s| s == Source::Seen).or(sensed.percepts.first().map(|p| p.source))
        }

        /// A think each 300 ms from 5 s on: the first with him in sight, and when the bot has noticed him, ms after the first think.
        fn noticed_after(&mut self) -> (u32, u32) {
            let seen = (0..40).map(|k| k * 300).find(|&t| self.think(5_000 + t) == Some(Source::Seen)).expect("seen within 12 s");
            let track = self.bot.memory.tracks()[0];
            (seen, track.sight_since.unwrap() + track.notice_ms - 5_000)
        }

        /// How long the bot takes to notice him in the open, ms.
        fn open_ms(&self) -> u32 {
            let view = view_at(5_000, vec![self.me.clone(), self.him.clone()]);
            let due = Due { now: 5_000, view: &view, me: &self.me, tactics: &self.tactics, tuning: &self.tuning };
            open_notice_ms(&due, self.bot.skill, self.him.feet, false)
        }

        /// Every map shows him `off_m` from where he is and `up_m` over it: Catch the Artifact's holder.
        fn on_every_map(&mut self, off_m: f32, up_m: f32) {
            use crate::v026g::bots::view::{ArtefactOnMap, LoneShown, Standing};
            let shown = PlaceView { feet: self.him.feet + Vec3::new(0.0, up_m, off_m), ..self.him.clone() };
            let standing = Standing::Lone(LoneShown::catch_for_test(Some(ArtefactOnMap::Carried { by: 1 }), &[]));
            let view = MatchView { standing, ..view_at(5_000, vec![self.me.clone(), shown]) };
            self.state.knowledge.mark(self.me.side, view.artefact(), &view, 5_000);
        }
    }

    /// Who stands 10 m before a calm man is nobody to him at first. After half of the 1.07 s that he needs he stops and looks there, takes
    /// less time for the rest, and is sure of an enemy. However well he fights, it goes the same way.
    #[test]
    fn a_calm_man_has_a_glimpse_first_and_is_sure_later_whatever_his_skill() {
        for skill in [0.0, 1.0] {
            let mut guard = BeforeLeaves::new(0.0).on_guard();
            guard.bot.skill = skill;
            let mut steps: Vec<(u32, Alert)> = Vec::new();
            for after in (0..=1_500).step_by(100) {
                let sees = guard.think(5_000 + after) == Some(Source::Seen);
                let level = guard.bot.features.alert.level().expect("a man of a group");
                assert_eq!((sees, guard.bot.memory.tracks().is_empty()), (level == Alert::Fighting, level != Alert::Fighting), "{after} ms");
                if steps.last().is_none_or(|&(_, before)| before != level) {
                    steps.push((after, level));
                }
            }
            assert_eq!(steps, [(0, Alert::Calm), (400, Alert::Suspicious), (700, Alert::Fighting)], "skill {skill}");
        }
    }

    /// A walker 9.5 m behind him is heard by a bot of a match and not by a calm man. A reload near by both hear, but only the first makes
    /// a chance for his mates of it.
    #[test]
    fn a_calm_man_hears_less_far_and_tells_nobody_that_an_enemy_is_busy() {
        let senses = |mut listener: BeforeLeaves, kind: view::SoundKind, behind_m: f32| {
            let BeforeLeaves { me, him, tactics, tuning, bot, state, .. } = &mut listener;
            let [x, z] = super::super::kin::forward(me.yaw);
            him.feet = me.feet - Vec3::new(x, 0.0, z) * behind_m;
            him.velocity = [3.0, 0.0];
            let sound = view::Sound { from: 1, kind, at: him.feet, time: 4_900, reach_m: None };
            let view = MatchView { sounds: vec![sound].into(), ..view_at(5_000, vec![me.clone(), him.clone()]) };
            let sensed = sense(&Due { now: 5_000, view: &view, me, tactics, tuning }, bot, state, &mut RayBudget::new(0));
            (sensed.percepts.len(), sensed.vulnerable.len())
        };
        let (of_a_match, calm) = (|| BeforeLeaves::new(0.0), || BeforeLeaves::new(0.0).on_guard());
        assert_eq!((senses(of_a_match(), view::SoundKind::Reload, 9.5), senses(calm(), view::SoundKind::Reload, 9.5)), ((1, 0), (0, 0)));
        assert_eq!((senses(of_a_match(), view::SoundKind::Reload, 5.0), senses(calm(), view::SoundKind::Reload, 5.0)), ((1, 1), (1, 0)));
    }

    /// A man behind leaves is no sight till the bot has had time to make him out: nothing is known or told of him before. His shot at
    /// another is heard as that of any man out of sight. Thin leaves, or the leaves switched off, change nothing.
    #[test]
    fn a_man_behind_leaves_is_no_sight_till_he_is_noticed() {
        let open_ms = BeforeLeaves::new(0.0).open_ms();
        assert_eq!(BeforeLeaves::new(0.0).noticed_after(), (0, open_ms));
        assert_eq!(BeforeLeaves::new(0.3).noticed_after(), (0, open_ms));
        let mut off = BeforeLeaves::new(1.0);
        off.tuning.sense.leaves_s = 0.0;
        assert_eq!(off.noticed_after(), (0, open_ms));

        let mut half = BeforeLeaves::new(0.6);
        assert_eq!(half.think(5_000), None);
        assert!(half.bot.memory.tracks().is_empty());
        // 2,950 ms more; at a whole number of thinks the last of them would be a matter of rounding.
        let (seen, noticed) = BeforeLeaves::new(0.595).noticed_after();
        assert!(noticed.abs_diff(open_ms + 2_950) <= 2, "noticed {noticed} ms after the first look");
        assert!(seen >= 2_700 && seen <= noticed, "a sight from {seen} ms on");

        half.shots = vec![5_200];
        assert_eq!(half.think(5_300), Some(Source::Heard));
        assert_eq!(half.bot.memory.live_sights().count(), 0);
    }

    /// He gives himself away by firing at the bot, and near by he is seen as in the open; his shot at another, or a mate he killed,
    /// makes him easier to notice for a second.
    #[test]
    fn a_shot_gives_a_man_behind_leaves_away() {
        let mut at_us = BeforeLeaves::new(1.0);
        at_us.shots = vec![5_500];
        at_us.aim_at_the_bot();
        assert_eq!(at_us.noticed_after().0, 600, "the first think after his shot");

        for (off_m, at_once) in [(4.9, true), (5.1, false)] {
            let mut near = BeforeLeaves::new(1.0);
            near.him.feet = near.me.feet + Vec3::new(off_m, 0.0, 0.0);
            assert_eq!(near.think(5_000) == Some(Source::Seen), at_once, "{off_m} m off");
        }

        let (_, quiet) = BeforeLeaves::new(0.7).noticed_after();
        let mut shooting = BeforeLeaves::new(0.7);
        shooting.shots = (0..20).map(|k| 5_000 + k * 500).collect();
        let (_, shooting) = shooting.noticed_after();
        let mut killing = BeforeLeaves::new(0.7);
        killing.state.features.threat.deaths = (0..20).map(|k| threat::Death { victim: 2, killer: Some(1), time: 5_000 + k * 500 }).collect();
        assert_eq!(killing.noticed_after().1, shooting, "a mate's death is his shot");
        assert!(quiet.abs_diff(shooting).abs_diff(2_000) <= 2, "half of 4 s less: {shooting} of {quiet}");
        let mut others = BeforeLeaves::new(0.7);
        others.state.features.threat.deaths = (0..20).map(|k| threat::Death { victim: 2, killer: Some(3), time: 5_000 + k * 500 }).collect();
        assert_eq!(others.noticed_after().1, quiet, "another's kills are nothing of his");
    }

    /// A man about where every map shows him is expected: noticed as soon as one who moves, whatever floor the map's reader has him on,
    /// and the leaves' part of it halved, as where the bot heard him. One eight metres and more off his dot is any man.
    #[test]
    fn a_man_where_the_map_shows_him_is_expected() {
        let open_ms = BeforeLeaves::new(0.0).open_ms();
        let moving_ms = (open_ms as f32 * Tuning::default().sense.notice_moving) as u32;
        let noticed = |hidden: f32, off_m: f32, up_m: f32| {
            let mut him = BeforeLeaves::new(hidden);
            him.on_every_map(off_m, up_m);
            him.noticed_after().1
        };
        assert!(noticed(0.0, 0.0, 0.0).abs_diff(moving_ms) <= 1 && moving_ms < open_ms, "{} and {open_ms}", noticed(0.0, 0.0, 0.0));
        assert_eq!(noticed(0.0, 7.0, 3.0), noticed(0.0, 0.0, 0.0), "a storey off");
        assert_eq!(noticed(0.0, 9.0, 0.0), open_ms);
        assert!(noticed(0.595, 0.0, 0.0).abs_diff(moving_ms + 2_950 / 2) <= 2, "{}", noticed(0.595, 0.0, 0.0));
        // A sound of his just before changes nothing of it.
        let mut heard = BeforeLeaves::new(0.0);
        heard.on_every_map(0.0, 0.0);
        heard.bot.memory.update(&[Percept { who: 1, at: heard.him.feet, error_m: 1.0, time: 4_900, source: Source::Heard, busy: false }], 4_900, |_| 0, 3_000, 20_000);
        assert_eq!(heard.noticed_after().1, noticed(0.0, 0.0, 0.0));
    }

    /// The sound of a reload or of something taken up tells the bot that the man is busy as far as it hears it, and no farther.
    #[test]
    fn a_man_is_known_to_be_busy_as_far_as_he_is_heard() {
        let (tactics, tuning) = (Tactics::new(tactics::tests::field(), 1.0), Tuning::default());
        let me = PlaceView { feet: Vec3::new(25.0, 0.0, 20.0), yaw: 0.0, ..us() };
        let told = |kind: view::SoundKind, behind_m: f32| {
            let him = PlaceView { feet: me.feet - Vec3::new(0.0, 0.0, behind_m), ..enemy(1, 0) };
            let sound = view::Sound { from: 1, kind, at: him.feet, time: 4_900, reach_m: None };
            let view = MatchView { sounds: vec![sound].into(), ..view_at(5_000, vec![me.clone(), him]) };
            let due = Due { now: 5_000, view: &view, me: &me, tactics: &tactics, tuning: &tuning };
            let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
            !sense(&due, &mut bot, &SideState::fresh(Side::FIRST), &mut RayBudget::new(0)).vulnerable.is_empty()
        };
        for (kind, heard_m) in [(view::SoundKind::Reload, 9.0), (view::SoundKind::Use, 10.0)] {
            assert!(told(kind, heard_m - 0.1), "{kind:?}");
            assert!(!told(kind, heard_m + 0.1), "{kind:?}");
        }
    }

    /// A sound is heard once, at the first think after it came: one that a player's input brought late by his ping or a stall of his line,
    /// after thinks later than its own time, and one of another bot, whose doings are told ahead of theirs.
    #[test]
    fn a_sound_is_heard_once_whenever_it_comes() {
        let (tactics, tuning) = (Tactics::new(tactics::tests::field(), 1.0), Tuning::default());
        let me = PlaceView { feet: Vec3::new(25.0, 0.0, 20.0), yaw: 0.0, ..us() };
        let him = PlaceView { feet: me.feet - Vec3::new(0.0, 0.0, 5.0), ..enemy(1, 0) };
        for (comes_at, heard_at) in [(4_900, 4_900), (5_000, 5_000), (5_050, 5_100), (5_150, 5_200), (5_400, 5_400)] {
            let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
            let mut sounds = view::Sounds::default();
            let (mut heard, mut busy) = (Vec::new(), Vec::new());
            for now in (4_800..=6_000).step_by(50) {
                if now == comes_at {
                    sounds.push(view::Sound { from: 1, kind: view::SoundKind::Reload, at: him.feet, time: 5_000, reach_m: None });
                }
                if now % 100 != 0 {
                    continue;
                }
                let view = MatchView { sounds: sounds.clone(), ..view_at(now, vec![me.clone(), him.clone()]) };
                let due = Due { now, view: &view, me: &me, tactics: &tactics, tuning: &tuning };
                let sensed = sense(&due, &mut bot, &SideState::fresh(Side::FIRST), &mut RayBudget::new(0));
                heard.extend(sensed.percepts.iter().map(|p| (now, p.source, p.time)));
                busy.extend(sensed.vulnerable.iter().map(|cue| (now, cue.who)));
            }
            assert_eq!(heard, vec![(heard_at, Source::Heard, 5_000)], "came at {comes_at}");
            assert_eq!(busy, vec![(heard_at, 1)], "came at {comes_at}");
        }
    }

    /// One look at him in the open is no noticing: when leaves hide him before the plain delay is over his sight ends, and the log
    /// tells no loss of a man the bot never had.
    #[test]
    fn a_man_seen_for_a_moment_and_then_hidden_is_not_noticed() {
        let mut him = BeforeLeaves::new(0.0);
        assert_eq!(him.think(5_000), Some(Source::Seen));
        him.hide(1.0);
        assert_ne!(him.think(5_000 + him.open_ms() / 2), Some(Source::Seen));
        assert_eq!(him.bot.memory.live_sights().count(), 0);
        assert!(him.bot.reflex.take_smoke_notes().is_empty());
    }

    /// A man the bot has noticed is lost only when leaves have hidden 70 % of him for two seconds and he has not fired for five:
    /// then his sight ends at once, and the log says so.
    #[test]
    fn a_noticed_man_is_lost_deep_in_the_leaves() {
        let lost_after = |share: f32, shot: Option<u32>| {
            let mut him = BeforeLeaves::new(0.0);
            for now in (5_000..=6_500).step_by(300) {
                assert_eq!(him.think(now), Some(Source::Seen));
            }
            him.hide(share);
            him.shots = shot.into_iter().collect();
            let lost = (0..30).map(|k| k * 300).find(|&t| him.think(6_800 + t) != Some(Source::Seen));
            assert_eq!(him.bot.memory.live_sights().count(), usize::from(lost.is_none()));
            assert_eq!(him.bot.reflex.take_smoke_notes(), lost.map(|_| "lost player 1 to leaves".to_owned()).into_iter().collect::<Vec<_>>());
            lost
        };
        assert_eq!(lost_after(0.95, None), Some(2_100));
        assert_eq!(lost_after(0.7, None), Some(2_100));
        assert_eq!(lost_after(0.69, None), None);
        assert_eq!(lost_after(0.95, Some(7_000)), Some(5_400), "five seconds after his shot, at 12 s");
    }

    fn enemy(place: Place, spawned: u32) -> PlaceView {
        PlaceView {
            place,
            side: Side::SECOND,
            part: crate::v026g::bots::side::Part::Whole,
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
            carried: Carried::Nothing,
            seen_at: 0,
            late_ms: 0,
            known_at: 0,
            quiet_steps: 0.0,
            capsule_crouched: false,
            seat_height_m: None,
            fix_feet: None,
            colliding_with_player: false,
            by_night: Default::default(),
        }
    }

    /// The bot itself, place 0 (the view is indexed by place).
    fn us() -> PlaceView {
        PlaceView {
            side: Side::FIRST,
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
            bot.reflex.notes.tracing = tracing;
            for now in [1_000, 1_050] {
                bot.reflex.pressed_at(now, 1, 3);
                sent(&mut bot, now, key::FIRE, 0.0);
            }
            sent(&mut bot, 1_100, 0, 0.0);
            assert!(bot.logs.traced.is_empty(), "the trigger up one tick: still open");
            sent(&mut bot, 1_150, 0, 0.0);
            sent(&mut bot, 1_200, 0, 0.0);
            if !tracing {
                assert!(bot.logs.traced.is_empty(), "{:?}", bot.logs.traced);
                continue;
            }
            assert_eq!(bot.logs.traced.len(), 1, "{:?}", bot.logs.traced);
            let line = &bot.logs.traced[0];
            assert_eq!((line["t"].clone(), line["bot"].clone()), (serde_json::json!(1_000), serde_json::json!(1)));
            let fired = (line["fired"]["target"].clone(), line["fired"]["presses"].clone());
            assert_eq!(fired, (serde_json::json!(3), serde_json::json!(2)));
        }
    }

    fn bot(entered: Option<u32>, next_think: u32) -> (Bot, Tuning) {
        let tuning = Tuning::default();
        let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
        bot.life.entered = entered;
        bot.clocks.next_think = next_think;
        (bot, tuning)
    }

    /// The kind of a bot's weapon 1 is the one its place was given (the kit it
    /// wears), not its role's name: an SMG rusher plays the SMG band
    /// ([`reflex::Situation::weapon`] feeds `preferred_band`); a place with
    /// none known falls back to the role's.
    #[test]
    fn an_smg_rusher_is_an_smg_whatever_its_role_is_called() {
        let tuning = Tuning::all_off();
        let mut rusher = Bot::new(1, 3, Side::FIRST, Some(survarium::v026g::loadouts::BotRole::Rusher), &tuning);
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
            assert_eq!(bot.clocks.next_think, next_think);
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
            bot.clocks.next_think,
            6_000 + expected.range(low as f32, high as f32) as u32
        );
        assert!(
            (6_000 + low..=6_000 + high).contains(&bot.clocks.next_think),
            "{}",
            bot.clocks.next_think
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
        assert_eq!(
            smokes_at_a_sniper(TeamMode::Batteries, Carried::Nothing),
            1,
            "open-ground AntiSniper smoke should start instead of self-cancelling"
        );
    }

    /// The artefact leaves its carrier's hands free, and he throws no smoke all the same. His mate with nothing throws his.
    #[test]
    fn the_artefacts_carrier_throws_no_smoke() {
        assert_eq!(smokes_at_a_sniper(TeamMode::ArtefactHunt, Carried::Nothing), 1);
        assert_eq!(smokes_at_a_sniper(TeamMode::ArtefactHunt, Carried::Artefact), 0);
    }

    /// The smokes a bot with one in its kit begins in a match of `mode` against a crouched sniper who outranges it and sees it on open ground,
    /// with `carried` in hand by then.
    fn smokes_at_a_sniper(mode: TeamMode, carried: Carried) -> u32 {
        let me_feet = Vec3::new(15.0, 0.0, 30.0);
        let sniper_at = Vec3::new(65.0, 0.0, 30.0);
        let tactics = super::super::tactics::Tactics::new(super::super::tactics::tests::field(), 1.0);
        let (mut bot, mut tuning) = bot(Some(0), 2_000);
        tuning.skill.tactics = None;
        bot.reflex.set_smoke_key(Some(key::QUICK[3]));
        let mut me = us();
        me.feet = me_feet;
        let mut sniper = enemy(1, 0);
        sniper.feet = sniper_at;
        sniper.keys = key::CROUCH;
        let mut view = view_at(2_000, vec![me.clone(), sniper]);
        view.mode = Mode::Teams(mode);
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
        me.carried = carried;
        view.places[0].carried = carried;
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
        bot.reflex.sniper_smokes()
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
        let mut c0 = Bot::new(1, 0, Side::FIRST, None, &tuning);
        let mut c1 = Bot::new(2, 2, Side::FIRST, None, &tuning);
        c0.life.entered = Some(0);
        c1.life.entered = Some(0);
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
        knowledge.orders.threat = Arc::new(super::super::threat::Picture {
            held: vec![line],
            ..Default::default()
        });
        knowledge.orders.breaches = Arc::new(vec![Breach {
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
        let mut taker = Bot::new(1, 0, Side::FIRST, None, &tuning);
        let mut escort_a = Bot::new(2, 2, Side::FIRST, None, &tuning);
        let mut escort_b = Bot::new(3, 4, Side::FIRST, None, &tuning);
        for b in [&mut taker, &mut escort_a, &mut escort_b] {
            b.life.entered = Some(0);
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
        view.mode = super::super::view::Mode::Teams(crate::v026g::bots::objective::TeamMode::Batteries);
        let mut knowledge = know::TeamKnowledge::default();
        let mut line = HeldLine::at_battery(&know::BatteryHold::new(1, shooter_at, 4_500, 0, target_at));
        line.reach_m = 40.0;
        knowledge.orders.threat = Arc::new(super::super::threat::Picture {
            held: vec![line],
            ..Default::default()
        });
        knowledge.orders.push = Push::Commit {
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
        knowledge.orders.threat = Arc::new(threat::Picture {
            held: spots.held_lines(5_000, rules),
            ..Default::default()
        });
        let wp = |x: f32, z: f32| path::Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
        let route = path::Route::new(vec![wp(28.0, 10.0), wp(4.0, 10.0)]);
        let mut b0 = Bot::new(1, 0, Side::FIRST, None, &tuning);
        let mut b1 = Bot::new(2, 2, Side::FIRST, None, &tuning);
        for b in [&mut b0, &mut b1] {
            b.life.entered = Some(0);
            b.reflex.set_smoke_key(Some(key::QUICK[3]));
            b.routing.route = Some((route.clone(), Vec3::new(4.0, 0.0, 10.0)));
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
        let mut b0 = Bot::new(1, 0, Side::FIRST, None, &tuning);
        let mut b1 = Bot::new(2, 2, Side::FIRST, None, &tuning);
        for b in [&mut b0, &mut b1] {
            b.life.entered = Some(0);
            b.map_side = Some(0);
            b.reflex.set_smoke_key(Some(key::QUICK[3]));
            b.playing.assignment = Some(super::Assignment {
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
        view.mode = super::super::view::Mode::Teams(crate::v026g::bots::objective::TeamMode::Batteries);
        view.containers.push(super::super::view::ContainerView {
            id: 1,
            team: Team::Second,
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
        knowledge.orders.threat = Arc::new(threat::Picture { held: vec![line], ..Default::default() });
        let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
        bot.life.entered = Some(0);
        bot.map_side = Some(0);
        bot.reflex.set_smoke_key(Some(key::QUICK[3]));
        let wp = |x: f32, z: f32| path::Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
        let route = path::Route::new(vec![wp(28.0, 10.0), wp(4.0, 10.0)]);
        bot.routing.route = Some((route, Vec3::new(4.0, 0.0, 10.0)));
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
        let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
        bot.life.entered = Some(0);
        bot.take_skill(signals::LifeSkill::even(0.0));
        bot.reflex.set_smoke_key(Some(key::QUICK[3]));
        assert!(
            !signals::life_uses(
                bot.life.life_key,
                Tactic::Smoke,
                tuning.skill.tactics.unwrap().share(Tactic::Smoke, bot.tactics_skill)
            ),
            "life must be culled from self smokes"
        );

        // Self-smoke (proactive sniper) must NOT plan when life_uses(Tactic::Smoke) is false.
        let sniper_at = Vec3::new(10.0, 0.0, 36.0);
        let wp = |x: f32, z: f32| path::Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
        let route = path::Route::new(vec![wp(28.0, 10.0), wp(4.0, 10.0)]);
        bot.routing.route = Some((route, Vec3::new(4.0, 0.0, 10.0)));
        let mut me = us();
        me.place = 0;
        me.feet = Vec3::new(28.0, 0.0, 10.0);
        let mut sniper = enemy(1, 0);
        sniper.feet = sniper_at;
        let mut view = view_at(5_000, vec![me.clone(), sniper]);
        let mut knowledge = know::TeamKnowledge::default();
        let line = HeldLine::for_test(9, 1, sniper_at, &[Vec3::new(10.0, 0.0, 6.0), Vec3::new(10.0, 0.0, 8.0)], Some(4_500));
        knowledge.orders.threat = Arc::new(threat::Picture { held: vec![line], ..Default::default() });
        let mut notes = Vec::new();
        let due = Due { now: 5_000, view: &view, me: &me, tactics: &tactics, tuning: &tuning };
        smoke_uses(&due, &mut bot, &mut knowledge, &mut notes);
        assert!(notes.is_empty(), "culled life must skip self-smoke planning: {notes:?}");

        // ObjectiveActor (Push escort) STILL fires even when self-smoke is culled!
        tuning.mods.push = Some(super::super::tuning::PushRule::default());
        view.mode = super::super::view::Mode::Teams(crate::v026g::bots::objective::TeamMode::Batteries);
        let target_at = Vec3::new(35.0, 0.0, 32.0);
        let shooter_at = Vec3::new(45.0, 0.0, 32.0);
        let mut push_line = HeldLine::at_battery(&know::BatteryHold::new(1, shooter_at, 4_500, 0, target_at));
        push_line.reach_m = 40.0;
        knowledge.orders.threat = Arc::new(threat::Picture { held: vec![push_line], ..Default::default() });
        knowledge.orders.push = Push::Commit {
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
        let mut striker = Bot::new(1, 0, Side::FIRST, None, &tuning);
        striker.life.entered = Some(0);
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
        knowledge.orders.tdm_strike = TdmStrike::Commit {
            target: StrikeTarget::Cluster { enemy: 1, at: shooter_at },
            anchor,
            members: vec![0, 2],
            since: 4_800,
            short_since: None,
        };

        // First: teammate actively dueling enemy 1 within 22 m -> anti-duel-blinding guard aborts smoke!
        knowledge.fights.fighting.push(Fighting { mate: 2, enemy: 1, since: 4_900 });
        let mut notes = Vec::new();
        let due = Due { now: 5_000, view: &view, me: &me, tactics: &tactics, tuning: &tuning };
        smoke_uses(&due, &mut striker, &mut knowledge, &mut notes);
        assert!(notes.is_empty(), "must abort assault smoke while mate duels enemy within 22 m: {notes:?}");

        // Without active close duel: non-HeldLine assault smoke succeeds with SmokeUse::ObjectiveActor!
        knowledge.fights.fighting.clear();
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
        let mut breacher = Bot::new(1, 0, Side::FIRST, None, &culled_tuning);
        breacher.life.entered = Some(0);
        breacher.take_skill(signals::LifeSkill::even(0.0));
        assert!(!signals::life_uses(
            breacher.life.life_key,
            Tactic::Smoke,
            culled_tuning.skill.tactics.unwrap().share(Tactic::Smoke, breacher.tactics_skill)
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
        b_knowledge.orders.threat = Arc::new(super::super::threat::Picture { held: vec![line], ..Default::default() });
        b_knowledge.orders.breaches = Arc::new(vec![Breach {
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
        let mk_state = || SideState::fresh(Side::FIRST);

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
        ]
        .into();
        let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
        let mut state = mk_state();
        let tracker = view::Tracker::new(Mode::Teams(TeamMode::TeamDeathmatch), &[Side::FIRST, Side::SECOND, Side::SECOND], &[true, false, false], vec![]);
        let due = Due { now: 5_000, view: &view, me: &me, tactics: &tactics, tuning: &tuning };
        let mut rays = sense::RayBudget::new(50);
        let sensed = sense(&due, &mut bot, &state, &mut rays);
        assert_eq!(sensed.vulnerable.len(), 1, "only <= 9 m PinPull triggers fair cue: {:?}", sensed.vulnerable);
        assert_eq!(sensed.vulnerable[0].who, 1);
        assert_eq!(sensed.vulnerable[0].ready_at, 5_000 + tuning.sense.callout_ms);
        let _ = share(&due, &mut bot, &mut state, &tracker, sensed, &[None; 3], &mut rays);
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
        k2_state.knowledge.orders.threat = Arc::new(threat::Picture { held: vec![line], jobs: vec![job], ..Default::default() });
        let due_r = Due { now: 5_500, view: &r_view, me: &me, tactics: &tactics, tuning: &tuning };
        react(&due_r, &mut bot, &mut k2_state, (&weapons, &[]), None, &mut notes);
        assert_eq!(bot.reflex.tempo().pinning_target, Some(1));
        r_view.places[2].alive = false;
        let due_dead = Due { now: 5_550, view: &r_view, me: &me, tactics: &tactics, tuning: &tuning };
        react(&due_dead, &mut bot, &mut k2_state, (&weapons, &[]), None, &mut notes);
        assert_eq!(bot.reflex.tempo().pinning_target, None, "dead flanker clears K2 pinning_target");
        r_view.places[2].alive = true;
        let due_r = Due { now: 5_500, view: &r_view, me: &me, tactics: &tactics, tuning: &tuning };

        // B. BreachRole::Pinner in Phase::Go -> Some(1).
        let mut b_state = mk_state();
        b_state.knowledge.orders.breaches = Arc::new(vec![Breach {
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
        react(&due_r, &mut bot, &mut b_state, (&weapons, &[]), None, &mut notes);
        assert_eq!(bot.reflex.tempo().pinning_target, Some(1));

        // C. TdmStrike::Commit slot 0 with alive teammate -> Some(1).
        let mut s_state = mk_state();
        s_state.knowledge.orders.tdm_strike = TdmStrike::Commit {
            target: StrikeTarget::Cluster { enemy: 1, at: e1.feet },
            anchor: e1.feet,
            members: vec![0, 2],
            since: 5_000,
            short_since: None,
        };
        react(&due_r, &mut bot, &mut s_state, (&weapons, &[]), None, &mut notes);
        assert_eq!(bot.reflex.tempo().pinning_target, Some(1));

        // D. Push::Commit escort near target matching HeldLine shooter -> Some(1).
        let mut p_state = mk_state();
        let target_at = Vec3::new(32.0, 0.0, 35.0);
        p_state.knowledge.orders.threat = Arc::new(threat::Picture {
            held: vec![HeldLine::for_test(9, 1, target_at, &[me.feet], Some(5_000))],
            ..Default::default()
        });
        p_state.knowledge.orders.push = Push::Commit {
            target: Target::Battery { index: 0, at: target_at },
            taker: 2,
            escorts: vec![0],
            short_since: None,
            second: None,
        };
        react(&due_r, &mut bot, &mut p_state, (&weapons, &[]), None, &mut notes);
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
        view.mode = Mode::Teams(TeamMode::Batteries);
        view.batteries = vec![view::BatteryState::Free(at)];
        let memo = plays::memo::Memo::default();
        let weapons = vec![None; 2];
        let mut state = SideState::fresh(Side::FIRST);
        state
            .knowledge
            .set_battery(0, Some(know::KnownBattery { at, time: 4_000, hud: false }));
        let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
        let mut notes = Vec::new();
        for tick in 0..3 {
            let now = 5_000 + tick * 1_000;
            bot.playing.assignment = Some(Assignment {
                kind: plays::PlayKind::Collect,
                target: plays::TargetRef::Battery(0),
                slot: Some(plays::SlotKey { kind: plays::PlayKind::Collect, key: 0 }),
                score: 0.8,
                since: now,
                reason: "",
            });
            bot.playing.running = Some(plays::Running::Collect(plays::collect::State::fetch()));
            let due = Due { now, view: &view, me: &me, tactics: &tactics, tuning: &tuning };
            decide(&due, &mut bot, &mut state, &memo, &weapons, &mut notes);
            assert!(
                !state.knowledge.taking.takes.aside(0, at, now),
                "personal health crossing refusal must never set battery aside for the team"
            );
        }
    }

    /// [zone errand] A fetch that ended for want of a way while its battery's zones shut it for the moment only counts nothing for the
    /// team (it set the battery aside for all of them, 52 times in 6 matches of Vostok's Timed Batteries); once the floors are open the
    /// same end counts, and so does a take that left no stand at any time.
    #[test]
    fn a_battery_in_zones_shut_for_now_is_not_set_aside_for_the_team() {
        use super::super::anomalies::tests::electra_map;
        use plays::collect::TakeEnd;
        let at = Vec3::new(20.0, 0.0, 20.0);
        let world = tactics::tests::field_with(|map| {
            map.zones = electra_map().zones;
            map.anomalies = electra_map().anomalies;
        });
        let mut tactics = Tactics::new(world.clone(), 0.5);
        tactics.hazards.attach(super::super::anomalies::Anomalies::new(&world.map, 0x8000_0042));
        let mut tuning = Tuning::default();
        tuning.take.team_memory.aside_after = 1;
        // Shut from 15.15 to 22.25 s.
        for (now, end, aside) in [
            (18_000, TakeEnd::NoWay, false),
            (18_000, TakeEnd::Failed, false),
            (18_000, TakeEnd::NoStandLeft, true),
            (25_000, TakeEnd::NoWay, true),
        ] {
            tactics.hazards.advance(now);
            let mut state = SideState::fresh(Side::FIRST);
            state.knowledge.set_battery(0, Some(know::KnownBattery { at, time: now, hud: false }));
            let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
            let target = plays::TargetRef::Battery(0);
            let from = Vec3::new(10.0, 0.0, 20.0);
            let end = if end == TakeEnd::NoStandLeft { end } else { way_end(&tactics, &state, target, from, end, now) };
            take_ended(&tuning, &mut state, &mut bot, plays::PlayKind::Collect, target, end, now, &mut Vec::new());
            assert_eq!(state.knowledge.taking.takes.aside(0, at, now), aside, "{end:?} at {now}");
        }
    }
}
