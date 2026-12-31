use super::super::alert::Withdrawal;
use super::{BatteryState, Bot, Due, Note, Vec3, key, know, plays, reflex, signals};

/// [smoke] How far past a lane's crossing the open stretch is looked for, metres (`smoke.lane_open_m`'s test).
const LANE_OPEN_LOOK_M: f32 = 20.0;

/// A group's next smoke waits for the last one to have gone: no nearer to it than this, metres, and no sooner, in
/// milliseconds.
const ONE_SMOKE_M: f32 = 30.0;
const ONE_SMOKE_MS: u32 = 20_000;
/// The smoke lands this far along the open stretch at the most, and this far off it towards the shooter, metres.
const LANDS_ALONG_M: f32 = 6.0;
const LANDS_OFF_M: f32 = 2.0;

/// A man who is giving ground has an open stretch before him in a shooter's sight: a smoke between the two, and he waits
/// for it to spread. Only one who carries a smoke grenade, thrown as any other.
fn covers_a_crossing(due: &Due, bot: &mut Bot, withdrawal: &Withdrawal, knowledge: &mut know::TeamKnowledge, notes: &mut Vec<Note>) {
    use super::super::smoke::{self, SmokeUse};
    let Due { now, view, me, tactics, tuning } = *due;
    let (Some(&shooter), true) = (withdrawal.threats.first(), bot.reflex.can_smoke() && !me.carried.hands_full()) else {
        return;
    };
    let goal = withdrawal.haven.middle();
    let stretch_m = me.feet.distance_xz(goal).min(camp_tactics::way::BOUND_M);
    let towards = |to: Vec3, metres: f32| {
        let (x, z) = (to.x - me.feet.x, to.z - me.feet.z);
        let each = metres / x.hypot(z).max(f32::EPSILON);
        Vec3::new(x * each, 0.0, z * each)
    };
    let eye = shooter + Vec3::new(0.0, 1.6, 0.0);
    let samples = (1..=stretch_m as u32).map(|metre| me.feet + towards(goal, metre as f32));
    let open_m = samples.filter(|&at| tactics.sees(eye, at + Vec3::new(0.0, 1.0, 0.0))).count() as f32;
    let spot = me.feet + towards(goal, LANDS_ALONG_M.min(stretch_m)) + towards(shooter, LANDS_OFF_M);
    let landing_eye = spot + Vec3::new(0.0, 1.6, 0.0);
    let t = &tuning.smoke;
    let planning = view.smoke.planning(view.clock, bot.side, smoke::Forming::of(t));
    let is_out = planning.covers(view.clock, t, eye, me.feet + towards(goal, stretch_m / 2.0) + Vec3::new(0.0, 1.0, 0.0))
        || knowledge.smoke_claimed(bot.place, spot, eye, now, ONE_SMOKE_M, ONE_SMOKE_MS);
    if !camp_tactics::way::throws_smoke(open_m, withdrawal.is_under_fire, withdrawal.is_hurt, true, is_out) {
        return;
    }
    let hold_ms = tuning.aim.combat.smoke_hold_ms;
    let reach = smoke::Reach {
        mesh: &tactics.world.sight,
        grenade: smoke::SmokeGrenade::of_game_data().thrown_with(bot.reflex.throw_power()),
        thrower: super::super::arc::Thrower {
            feet: me.feet,
            crouched: me.throw_crouched(),
            launch_ms: super::super::arc::launch_after_ms(hold_ms),
        },
        side: me.side,
    };
    let Some(plan) = smoke::smoke_on(&reach, landing_eye, eye, SmokeUse::CrossLane) else {
        return;
    };
    let wait = smoke::CloudWait::of(t, &reach.grenade, plan.line, None, smoke::WaitsFor::Own(plan.for_use), me.feet);
    if bot.reflex.start_smoke(plan, now, wait) {
        knowledge.claim_smoke(know::SmokeClaim { who: bot.place, at: plan.at, against: eye, time: now });
        bot.note(notes, now, format!("smoke to cross at ({:.1}, {:.1}, {:.1})", plan.at.x, plan.at.y, plan.at.z));
    }
}

/// [smoke use] A smoke from the kit for one of its uses, each its own switch (`SmokeTuning`): against the sniper that
/// outranges it (`anti_sniper`), or across a held lane its route enters ahead (`cross_lane`). Only against an enemy
/// the team sensed within [`super::super::smoke::FAIR_SENSED_MS`], with a smoke in the kit and the hands free; one note
/// per throw decided.
pub(super) fn smoke_uses(due: &Due, bot: &mut Bot, knowledge: &mut know::TeamKnowledge, notes: &mut Vec<Note>) {
    // Who is giving ground smokes his own crossing and nothing else.
    if let Some(withdrawal) = bot.features.alert.withdrawal().cloned() {
        covers_a_crossing(due, bot, &withdrawal, knowledge, notes);
        return;
    }
    use super::super::smoke::{self, SmokeUse};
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
            Some((super::super::route_end::RouteEnd::Replanned, _)) => bot.bench.replan,
            Some((why, _)) => why.name(),
            None => "none",
        };
        smoke::tally::sniper_routes(bot.place, now, why, |crossing| {
            bot.routing.route.as_ref().is_some_and(|(route, _)| {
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
        smoke::tally::add(bot.side, smoke::tally::Event::OutrangedAny);
    }
    // The smoke as this bot throws it: at its kit's throw power (modifier 27, skill 203).
    let grenade = smoke::SmokeGrenade::of_game_data().thrown_with(bot.reflex.throw_power());
    // A held lane's shooter sees from a camper's eye on his spot (`lane_ahead::camper_eye`: the body's own, standing).
    let camper_eye = super::super::lane_ahead::camper_eye;
    let chest_over = Vec3::new(0.0, 1.3, 0.0);
    // The first point of its route within `lane_ahead_m` that `exposed` holds for (2 m steps), and how far on.
    let crossing_of = |exposed: &dyn Fn(Vec3) -> bool| -> Option<(f32, Vec3)> {
        let (route, _) = bot.routing.route.as_ref()?;
        let heights = bot.motor.heights();
        let start = route.walked();
        let end = (start + t.lane_ahead_m.get()).min(route.length());
        (1..).map(|k| start + k as f32 * 2.0).take_while(|&s| s <= end).map(|s| (s, route.at(s, heights))).find(|&(_, p)| exposed(p))
    };
    // [A208] Where a bot holds for a cloud short of the crossing `crossing_s` metres along its route: the last of
    // `crossing_of`'s samples before it that `seen` does not hold for (2 m steps back), its feet if none is ahead.
    let hold_short = |crossing_s: f32, seen: &dyn Fn(Vec3) -> bool| -> Vec3 {
        let Some((route, _)) = bot.routing.route.as_ref() else {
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
    if t.wait_for_cloud.who == super::super::tuning::CloudWaiters::Crossers
        && !bot.reflex.holds_for_cloud()
        && !bot.dangers.smoke_threat.is_empty()
        && !bot.dangers.lanes.is_empty()
        && view.smoke.all().iter().any(|c| {
            let at = smoke::MatchMs(now);
            c.side == bot.side && at < c.ends() && at < c.pours.plus(smoke::Forming::of(t).ms(&c.shape))
        })
    {
        let grid = &tactics.world.grid;
        let exposed = |p: Vec3| bot.dangers.smoke_threat.exposed_at(grid, p);
        if !exposed(me.feet)
            && let Some((crossing_s, crossing)) = crossing_of(&exposed)
        {
            let chest = crossing + chest_over;
            let now_there = |sensed: u32| view.clock.saturating_sub(sensed) <= t.lane_sensed_ms;
            let planning = view.smoke.planning(view.clock, bot.side, smoke::Forming::of(t));
            let veil = view.smoke.veil(view.clock, t);
            let held = bot
                .dangers.lanes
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
    // Full hands throw nothing: the battery is in them, and the client ignores the quick keys then
    // (`process_quick_slots` 0x2D8BB0: the hands object's byte +0Eh, 0 for a battery, stops the quick pockets and the
    // grenade key; observed, LIKELY for the battery, as for the heal habit). One who brings home what leaves his hands free throws none
    // either: he would stand for the throw, and then for its cloud.
    if !bot.reflex.can_smoke() || me.carried.hands_full() || view.objective().keeps_way(me) {
        return;
    }
    // The smoke's hold (`smoke_hold_ms`, `Reflex::smoke_throwing`): its launch after the press.
    let hold_ms = tuning.aim.combat.smoke_hold_ms;
    let reach = smoke::Reach {
        mesh: &tactics.world.sight,
        grenade,
        thrower: super::super::arc::Thrower {
            feet: me.feet,
            crouched: me.throw_crouched() || bot.hits.hurt.leg_damage.at(now) == super::super::legs::LegGate::Stand,
            launch_ms: super::super::arc::launch_after_ms(hold_ms),
        },
        side: me.side,
    };
    let thin = t.thin_m.get();
    // Smoke there already: every cloud live or forming and the team's own in the air, at full size.
    let planning = view.smoke.planning(view.clock, bot.side, smoke::Forming::of(t));
    let smoke_there = |eye: Vec3, point: Vec3| {
        let there = planning.covers(view.clock, t, eye, point);
        #[cfg(test)]
        if there {
            smoke::tally::add(bot.side, smoke::tally::Event::CloudThere);
        }
        there
    };
    // Not running a gap already: a bot holding a sprint is across before the cloud forms (0.7 s), as a player sprinting
    // a gap does not stop to smoke it.
    let sprinting = bot.keying.sent_keys & (key::FORWARD | key::SPRINT) == key::FORWARD | key::SPRINT;
    // A short gap is sprinted, not smoked: the route a shooter at `eye` sees from the crossing on, 1 m steps, must run at
    // least `lane_open_m` (what a sprint covers in a shooter's answer).
    let open_from = |eyes: &[Vec3], crossing_s: f32| -> bool {
        let Some((route, _)) = bot.routing.route.as_ref() else {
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
        let Some((route, _)) = bot.routing.route.as_ref() else {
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
            bench!(smoke::tally::add(bot.side, smoke::tally::Event::ShooterSpotPlan));
            Some((spot, Vec::new()))
        });
        // [A291] A held lane whose line no landing covers: no smoke, counted by the shooter's height to the crossing.
        #[cfg(test)]
        if planned.is_none() {
            let height = smoke::Height::of(eyes[0], crossing + chest_over);
            smoke::tally::height_no_plan(bot.side, height);
            smoke::tally::no_plan_reason(bot.side, height, smoke::NoPlan::of(&reach, eyes[0], crossing));
        }
        planned
    };
    // [fix-team 5 T6 `skill.tactics.smoke`] Hoist per-life self-smoke allowance so low/mid-skill lives
    // skip expensive self-smoke planning (`sniper`, `proactive_sniper`, `lane`, `breach_smoke`) while
    // keeping `SmokeUse::ObjectiveActor` team throws active.
    let can_self_smoke = tuning.skill.tactics.is_none_or(|skill_tactics| {
        signals::life_uses(
            bot.life.life_key,
            crate::v026g::bots::tuning::Tactic::Smoke,
            skill_tactics.share(crate::v026g::bots::tuning::Tactic::Smoke, bot.tactics_skill),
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
            bench!(smoke::tally::add(bot.side, smoke::tally::Event::SprintSkip));
            return None;
        }
        if in_his_sight {
            if bot.reflex.cover_state() == "hiding" {
                return None;
            }
            let crossing_s = bot.routing.route.as_ref().map_or(0.0, |(route, _)| route.walked());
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
            bot.routing.route.is_none() || open_from(&eyes, crossing_s)
        } else {
            open_from(&eyes, crossing_s)
        };
        if smoke_there(eye, chest) || !exposed_enough {
            return None;
        }
        bench!(smoke::tally::sniper_candidate(bot.place, out.who, eye, crossing));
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
            bot.side,
            if sniper.is_some() { smoke::tally::Event::Outranged } else { smoke::tally::Event::OutrangedNoPlan },
        );
    }
    // Across the first held lane its route enters ahead, before it steps in.
    let lane = || {
        if !can_self_smoke || bot.dangers.smoke_threat.is_empty() || bot.dangers.lanes.is_empty() || bot.reflex.lane_smokes() >= t.lanes_a_life {
            return None;
        }
        let grid = &tactics.world.grid;
        // Not in the lane already, and not running it already.
        if bot.dangers.smoke_threat.exposed_at(grid, me.feet) {
            return None;
        }
        if sprinting {
            bench!(smoke::tally::add(bot.side, smoke::tally::Event::SprintSkip));
            return None;
        }
        let (crossing_s, crossing) = crossing_of(&|p| bot.dangers.smoke_threat.exposed_at(grid, p))?;
        // The shooter known to be there now, with a line onto the crossing.
        let chest = crossing + chest_over;
        let now_there = |sensed: u32| view.clock.saturating_sub(sensed) <= t.lane_sensed_ms;
        let held = bot
            .dangers.lanes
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
            let hold = Some(hold_short(crossing_s, &|p| bot.dangers.smoke_threat.exposed_at(grid, p)));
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
        let (b, role) = super::super::breach::role_in(&knowledge.orders.breaches, bot.place)?;
        if !matches!(b.phase, super::super::breach::Phase::Gather { .. } | super::super::breach::Phase::Go { .. }) {
            return None;
        }
        let held = knowledge.orders.threat.held.iter().find(|l| l.id == b.spot)?;
        let sensed = held.seen?;
        if view.clock.saturating_sub(sensed) > smoke::FAIR_SENSED_MS
            || smoke::died_since(&view.deaths, b.shooter, sensed, smoke::FAIR_SENSED_MS)
        {
            return None;
        }
        let eye = camper_eye(b.at);
        let crossing = match role {
            super::super::breach::BreachRole::Crosser(i) => b.crossers[i].cover,
            super::super::breach::BreachRole::Pinner => b.from(),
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
            .orders.threat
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
                        || !view.place(t.who).is_some_and(|p| p.alive && view.is_foe(bot.side, p))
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
            if knowledge.fights.fighting.iter().any(|f| {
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
        let (anchor, label) = match &knowledge.orders.push {
            super::super::push::Push::Commit { target, escorts, .. } if escorts.contains(&bot.place) => {
                (target.at(), "push target")
            }
            super::super::push::Push::Home { carrier, escorts, .. } if escorts.contains(&bot.place) => {
                let him = view.place(*carrier).filter(|p| p.alive)?;
                let home = view.container_of(bot.side.team()?)?.at;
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
        let anchor = match &knowledge.orders.tdm_strike {
            super::super::tdm_strike::TdmStrike::Commit { anchor, members, .. } if members.contains(&bot.place) => *anchor,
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
            || knowledge.orders.threat.held.is_empty()
        {
            return None;
        }
        let (route, _) = bot.routing.route.as_ref()?;
        let heights = bot.motor.heights();
        let start = route.walked();
        let route_len = route.length();
        if route_len <= start + 6.0 {
            return None;
        }
        const PROBE_OFFSETS: [f32; 7] = [6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0];
        let mut best: Option<(&super::super::threat::HeldLine, f32, Vec3)> = None;
        for line in &knowledge.orders.threat.held {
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
        let assigned_steal = bot.playing.assignment.as_ref().is_some_and(|a| a.kind.attacks_container());
        if !assigned_steal {
            return None;
        }
        let enemy_box = view.container_of(bot.side.team()?.other())?;
        if enemy_box.batteries == 0 {
            return None;
        }
        let box_dist = me.feet.distance_xz(enemy_box.at);
        if !(6.0..=26.0).contains(&box_dist) {
            return None;
        }
        let target = match bot.map_side {
            Some(own) => smoke::enemy_container_smoke_target(enemy_box.at, tactics.spawns.of_others(Some(own)).map(|s| s.position)),
            // Not placed yet: the map side of the container's team has its number.
            None => {
                let theirs = enemy_box.team.index() as i32;
                smoke::enemy_container_smoke_target(enemy_box.at, tactics.spawns.of_side(Some(theirs)).map(|s| s.position))
            }
        };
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
    let exposed_m = tuning.number(plays::collect::n::EXPOSED_M);
    let own_box = bot.side.team().and_then(|team| view.container_of(team));
    let own: Vec<(smoke::OwnSpot, Vec3)> = own_box
        .map(|c| (smoke::OwnSpot::Container, c.at))
        .into_iter()
        // Where the team knows a stolen battery lies (its HUD or a bot's sight, as Collect's `battery_lying`): a battery the
        // thief drops is on his team's HUD only, so the world's own state is the batteries cheat's.
        .chain(knowledge.stolen.thefts.iter().filter_map(|theft| {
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
        // [smoke: shot through] No smoke against an enemy who kills through the team's smoke: it hides the team from itself only.
        if threat.is_some_and(|who| knowledge.orders.sees_through_smoke.contains(&who)) {
            super::super::threat::count(super::super::threat::Count::ThroughSmokeRefused);
            continue;
        }
        match smoke::OverOwnBase::of(&grenade.cloud, plan.at, *against, me.feet, &own, exposed_m) {
            Some(over) => {
                refused.get_or_insert((rule, over, plan.at, *threat));
            }
            None => {
                // Check mate smoke claims inside the priority loop so an already-claimed high-priority
                // plan does not shadow lower-priority unclaimed smoke plans.
                if knowledge.smoke_claimed(bot.place, plan.at, *against, now, t.claim_m.get(), t.claim_ms) {
                    bench!(smoke::tally::add(bot.side, smoke::tally::Event::ClaimRefused));
                    continue;
                }
                chosen = Some(found);
                break;
            }
        }
    }
    if bot.smokes.own_base_smokes.think(refused.map(|(rule, over, _, threat)| (rule, over.spot, threat)))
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
        log::debug!("player {} at {now} ms: no smoke of its own this life (skill {:.2})", bot.place, bot.tactics_skill.get());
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
            smoke::tally::begun(bot.side, plan.for_use);
            let landing = smoke::Landing::of(&reach, &plan, &stretch, thin);
            let height = smoke::Height::of(plan.line.eye, plan.line.target);
            smoke::tally::landed(bot.place, bot.side, plan.for_use, threat, now, landing, height);
            if let Some(shooter) = threat {
                smoke::tally::shooter_watch(bot.side, shooter, landing.on_shooter, now);
            }
            if plan.for_use == SmokeUse::AntiSniper {
                smoke::tally::sniper_smoked(bot.place);
                smoke::tally::sniper_begun(bot.place, bot.side, now);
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
pub(super) fn sniper_eyes(me_feet: Vec3, out: reflex::OutrangedBy, spread: f32) -> [Vec3; 6] {
    let at = out.at;
    let up = super::super::view::eye_height(out.crouched, 0.0, 0.0);
    let eye = at + Vec3::new(0.0, up, 0.0);
    let (dx, dz) = (me_feet.x - at.x, me_feet.z - at.z);
    let length = dx.hypot(dz).max(1e-3);
    let side = Vec3::new(-dz / length, 0.0, dx / length) * spread;
    let along = Vec3::new(dx / length, 0.0, dz / length) * spread;
    let low = Vec3::new(0.0, super::super::view::eye_height(true, 0.0, 0.0) - up, 0.0);
    let crouch = if out.crouched { Vec3::ZERO } else { low };
    [eye, eye + side, eye - side, eye + along, eye - along, eye + crouch]
}
