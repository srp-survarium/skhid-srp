//! The tick's last stage: each bot in its turn, what it was at and whether it stood with a goal.

use super::*;
use super::tick::Tick;

pub(super) fn bots(m: &mut MatchBench, _: &mut Tick) {
    let MatchBench { ref bots, ref game, clock, ref mut by, ref mut stood, .. } = *m;
    for bot in bots.bots.iter().flatten() {
        let body = &game.bodies[bot.place];
        at_its_play(by, bot, body, bots.sides.of(bot.scope()).crew);
        if clock % 1_000 == 0 && body.alive {
            enemies_close_by(stood, game, bot, body);
        }
        no_way_found(stood, game, bots, bot, body);
        stands_with_a_goal(stood, clock, bot, body);
    }
}

/// The play now of `bot`.
fn play_now(bot: &Bot) -> String {
    bot.playing.assignment
        .as_ref()
        .map_or("none".to_owned(), |a| format!("{:?}", a.kind))
}

/// The living bots' ticks by play, and those at a spawner's spot.
fn at_its_play(by: &mut ByPlay, bot: &Bot, body: &Body, crew: Crew) {
    let ByPlay { ref mut search_ticks, ref mut search_deaths, ref mut was_alive, ref mut play_ticks, .. } = *by;
    if body.alive {
        let kind = bot
            .playing.assignment
            .as_ref()
            .map_or("none".to_owned(), |a| format!("{:?}", a.kind));
        *play_ticks.entry(format!("{kind}/{}", crew.index())).or_default() += 1;
    }
    let searching = bot.playing.assignment.as_ref().is_some_and(|a| {
        a.kind == super::super::plays::PlayKind::Collect
            && matches!(a.target, super::super::plays::TargetRef::Spawner(_))
    });
    if searching && body.alive {
        *search_ticks += 1;
    }
    if searching && was_alive[bot.place] && !body.alive {
        *search_deaths += 1;
    }
    was_alive[bot.place] = body.alive;
}

/// What `bot` has and knows of each living enemy 4-12 m away.
fn enemies_close_by(stood: &mut Stood, game: &Game, bot: &Bot, body: &Body) {
    let Stood { ref mut close_truth, .. } = *stood;
    let (has_frag, fight) = (bot.reflex.frags_left() != Some(0), bot.reflex.target().is_some());
    for (p, enemy) in game.bodies.iter().enumerate() {
        let d = body.feet.distance_xz(enemy.feet);
        if p == bot.place || !enemy.alive || enemy.side == body.side || !(4.0..=12.0).contains(&d) {
            continue;
        }
        let truth = &mut close_truth[body.crew.index()];
        truth[0] += 1;
        if !has_frag {
            truth[1] += 1;
        } else if fight {
            truth[2] += 1;
        } else if bot.memory.tracks().iter().any(|t| t.own.is_some_and(|(at, _)| at.distance_xz(enemy.feet) < 3.0)) {
            truth[3] += 1;
        } else {
            truth[4] += 1;
        }
    }
}

/// A search of `bot` that found no way since the last tick.
fn no_way_found(stood: &mut Stood, game: &Game, bots: &Bots, bot: &Bot, body: &Body) {
    let Stood { ref mut no_way_by, ref mut no_way_why, ref mut no_way_lines, ref mut no_way_seen, .. } = *stood;
    if let Some((goal, until)) = bot.routing.no_ways.held()
        && no_way_seen[bot.place] != Some(until)
    {
        no_way_seen[bot.place] = Some(until);
        no_way_by.entry(play_now(bot)).or_default()[0] += 1;
        no_way_why.entry(format!("{}:{}", play_now(bot), bot.routing.no_ways.bench_held_why())).or_default()[0] += 1;
        // The first three failed searches of each bot: who, doing what, to where (the give-up of a goal with no way).
        if no_way_lines[bot.place] < 3 {
            no_way_lines[bot.place] += 1;
            // [#2081] The team's own known trap nearest the feet: how far from the feet and from the goal, and its phase.
            let own_trap = bots.sides.of(Scope::whole(body.side))
                .knowledge
                .trapping.traps
                .all()
                .iter()
                .min_by(|a, b| a.at.distance_xz(body.feet).total_cmp(&b.at.distance_xz(body.feet)))
                .map_or("none".to_string(), |k| {
                    format!("{:.2} m from the feet, {:.2} m from the goal, {:?}", k.at.distance_xz(body.feet), k.at.distance_xz(goal), k.phase)
                });
            eprintln!(
                "  NOWAYGOAL t={} place={} team={} play={} target={:?} carrying={} feet=({:.1},{:.1},{:.1}) goal=({:.1},{:.1},{:.1}) own trap {own_trap}",
                game.tick,
                bot.place,
                body.side.byte(),
                play_now(bot),
                bot.playing.assignment.as_ref().map(|a| &a.target),
                body.carrying.is_some(),
                body.feet.x,
                body.feet.y,
                body.feet.z,
                goal.x,
                goal.y,
                goal.z
            );
        }
    }
}

/// `bot` with a goal to walk to, and whether it has a route.
fn stands_with_a_goal(stood: &mut Stood, clock: u32, bot: &Bot, body: &Body) {
    let Stood {
        ref mut goal_ticks, ref mut stood_ticks, ref mut stood_routing, ref mut stood_by, ref mut no_way_by, ref mut no_way_why,
        ..
    } = *stood;
    if let Some(Go::To { at, within_m }) = bot.bench.go
        && body.alive
        && body.feet.distance_xz(at) > within_m
    {
        let team = body.crew.index();
        goal_ticks[team] += 1;
        // A step walked straight has no route.
        if bot.routing.route.is_none() && !bot.playing.intent.straight {
            stood_ticks[team] += 1;
            let new_play = bot
                .playing.assignment
                .as_ref()
                .is_some_and(|a| a.since > bot.bench.driven);
            if !bot.bench.legs && !new_play {
                stood_routing[team] += 1;
            }
            let play = bot
                .playing.assignment
                .as_ref()
                .map_or("none".into(), |a| format!("{:?}", a.kind));
            *stood_by.entry(play).or_default() += 1;
            if bot.routing.no_ways.held().is_some_and(|(goal, until)| {
                clock < until && goal.distance_xz(at) <= super::super::REPLAN_MOVED_M
            }) {
                no_way_by.entry(play_now(bot)).or_default()[1] += 1;
                no_way_why.entry(format!("{}:{}", play_now(bot), bot.routing.no_ways.bench_held_why())).or_default()[1] += 1;
            }
        }
    }
}
