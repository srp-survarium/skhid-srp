//! The report's lines on the plays: the bots that stood, the takes and steals, the raids.

use super::*;
use super::report::Report;

/// `SRP_BENCH_WHY`: each bot's goal at the match's end, and whether a way to it is open.
pub(super) fn why(m: &mut MatchBench, _: &mut Report) {
    let MatchBench { ref bots, ref game, clock, .. } = *m;
    if bench_settings().flag("SRP_BENCH_WHY") {
        let tactics = bots.tactics.as_ref().unwrap();
        let grid = &tactics.world.grid;
        for bot in bots.bots.iter().flatten() {
            let me = game.bodies[bot.place].feet;
            let goal = match bot.playing.intent.go {
                Go::To { at, .. } => Some(at),
                _ => None,
            };
            let from = grid.locate(me, 1.5);
            let to = goal.and_then(|g| grid.locate(g, 3.0));
            let open = from.zip(to).map(|(a, b)| path::plan(grid, a, b).is_some());
            let allowed = from.zip(to).map(|(a, b)| {
                path::plan_where(grid, a, b, |n| tactics.allowed(n, clock, bot.map_side, false))
                    .is_some()
            });
            let objective = from.zip(to).map(|(a, b)| {
                path::plan_where(grid, a, b, |n| tactics.allowed(n, clock, bot.map_side, true))
                    .is_some()
            });
            eprintln!(
                "  bot {} team {} side {:?} at {me:?} goal {goal:?} objective {} from {from:?} to {to:?}: path open {open:?}, allowed {allowed:?}, objective-allowed {objective:?}; play {:?}",
                bot.place,
                bot.side.byte(),
                bot.map_side,
                bot.playing.intent.objective,
                bot.playing.assignment.as_ref().map(|a| (a.kind, a.target)),
            );
        }
    }
}

pub(super) fn stood_and_took(m: &mut MatchBench, _: &mut Report) {
    let MatchBench {
        ref game, ref roster,
        takes: Takes { take_ends, stands_given_up, stands_stale, .. },
        stood: Stood { goal_ticks, stood_ticks, stood_routing, .. },
        by: ByPlay { ref mut plays, .. },
        ..
    } = *m;
    let mut top: Vec<_> = std::mem::take(plays).into_iter().collect();
    top.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    eprintln!("  notes: {:?}", &top[..top.len().min(24)]);
    eprintln!(
        "  stood with a goal and no route: {} of {} bot ticks ({:.1} %), by team {stood_ticks:?} of {goal_ticks:?}; delivered {:?}; points {:?}, stolen {}",
        stood_ticks.iter().sum::<u64>(),
        goal_ticks.iter().sum::<u64>(),
        100.0 * stood_ticks.iter().sum::<u64>() as f64 / goal_ticks.iter().sum::<u64>().max(1) as f64,
        game.delivered,
        game.points,
        game.stolen
    );
    eprintln!(
        "  stood with no route, not fighting nor a play just taken: {} of {} bot ticks ({:.2} %), by team {stood_routing:?}",
        stood_routing.iter().sum::<u64>(),
        goal_ticks.iter().sum::<u64>(),
        100.0 * stood_routing.iter().sum::<u64>() as f64
            / goal_ticks.iter().sum::<u64>().max(1) as f64,
    );
    let up = upgrades_summary(&roster.upgrades);
    eprintln!(
        "  upgrades: {} items on {} of {} bots, mean movement level of their first kits {}",
        up["items"], up["bots"], up["of"], up["level_mean"]
    );
    eprintln!(
        "  takes: {} taken, {take_ends} could-not-take ends, {stands_given_up} stands given up ({stands_stale} at a belief the battery had left)",
        game.taken
    );
}

/// F2: stolen batteries that fell, alive (dropped) or at the
/// carrier's death: (home again with their owners, ms each),
/// home with the thief's side, still out at the end.
pub(super) fn stolen(m: &mut MatchBench, _: &mut Report) {
    let MatchBench { ref game, takes: Takes { theft_looks, lying_unknown, .. }, .. } = *m;
    for alive in [true, false] {
        let home: Vec<u32> = game
            .stolen_drops
            .iter()
            .filter(|d| d.0 && d.2 == alive)
            .map(|d| d.1)
            .collect();
        let theirs = game
            .stolen_drops
            .iter()
            .filter(|d| !d.0 && d.2 == alive)
            .count();
        let out = game
            .stolen_marks
            .iter()
            .flatten()
            .filter(|m| m.1.is_some_and(|(_, a)| a == alive))
            .count();
        eprintln!(
            "  stolen fallen {}: home again ms {home:?}, home with the thieves {theirs}, still out {out}; lying unknown to its owners {} s; theft looks {theft_looks}",
            if alive { "alive" } else { "at death" },
            lying_unknown[usize::from(!alive)],
        );
    }
    for line in &game.stolen_log {
        eprintln!("  stolen log: {line}");
    }
}

/// The bots that stood, and the goals with no way.
pub(super) fn no_way(m: &mut MatchBench, _: &mut Report) {
    let MatchBench { stood: Stood { ref mut stood_by, close_truth, ref no_way_by, ref no_way_why, .. }, .. } = *m;
    eprintln!("  close truth (diag) by team, per bot-second and enemy 4-12 m away [moments, no frag, fight, quiet with a track, quiet and unknown]: {close_truth:?}");
    let mut by: Vec<_> = std::mem::take(stood_by).into_iter().collect();
    by.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    eprintln!("  stood by play: {:?}", &by[..by.len().min(8)]);
    let rows: Vec<String> = no_way_by
        .iter()
        .map(|(k, r)| format!("{k} {} {}", r[0], r[1]))
        .collect();
    eprintln!(
        "  no way by play (searches failed, ticks stood at its goal): {}",
        rows.join("; ")
    );
    let rows: Vec<String> = no_way_why.iter().map(|(k, r)| format!("{k} {} {}", r[0], r[1])).collect();
    eprintln!("  no way by cause (play:what set it, times set, ticks stood at its goal): {}", rows.join("; "));
    let refusals = crate::v026g::bots::path::region_refusals::counts();
    let checks = crate::v026g::bots::tactics::goal_check_counts::counts();
    eprintln!(
        "  goal check: the drive's searches the regions refused: pieces {} entry {} corridor {}; goals the plays' check refused: pieces {} entry {} corridor {}, kept for a crossing {}; plays left at a new goal {}",
        refusals[0], refusals[1], refusals[2], checks[0], checks[1], checks[2], checks[3], checks[4]
    );
    let slow = crate::v026g::bots::drive::sprint_link_counts::counts();
    eprintln!(
        "  sprint link: route-walking ticks at a play's slow pace (walk, sneak, crouch) {}, given way to a sprint link ahead {}; of them Cut's {}, given way {}",
        slow[0], slow[1], slow[2], slow[3]
    );
}

pub(super) fn by_team_and_play(m: &mut MatchBench, _: &mut Report) {
    let MatchBench { ref game, start, by: ByPlay { ref by_play, by_team, .. }, .. } = *m;
    let rows: Vec<String> = by_play
        .iter()
        .map(|(k, r)| format!("{k} {} {} {} {} {}", r[0], r[1], r[2], r[3], r[4]))
        .collect();
    let tick_s = f64::from(TICK_MS) / 1000.0;
    let sides: Vec<String> = by_team
        .iter()
        .map(|r| {
            format!(
                "[{}, {:.0}, {:.0}, {}, {}, {}, {}]",
                r[0],
                r[1] as f64 * tick_s,
                r[2] as f64 * tick_s,
                r[3],
                r[4],
                r[5],
                r[6]
            )
        })
        .collect();
    eprintln!(
        "  by team (attack takes, attack bot-s, of them with a teammate attacking, attack kills, attack deaths, steals, attacks replaced within 10 s): {}; started {:?}, points {:?}",
        sides.join(" "),
        start,
        game.points
    );
    eprintln!(
        "  by play (takes, under 0.05, kills, deaths, steals): {}",
        rows.join("; ")
    );
}

pub(super) fn raids(m: &mut MatchBench, r: &mut Report) {
    let MatchBench { ref seats, ref mut raids, .. } = *m;
    let raid_runs = std::mem::take(raids).finish();
    eprintln!("  raids: {}", raid_line(&raid_runs));
    // A side's raids: [runs, bot-s, came within 5 m, stole, died].
    let mut raid_sums = [[0f32; 5]; 2];
    for run in &raid_runs {
        let side = &mut raid_sums[seats[run.place].crew.index()];
        side[0] += 1.0;
        side[1] += run.ran_s;
        side[2] += f32::from(u8::from(run.nearest_m <= 5.0));
        side[3] += f32::from(u8::from(run.stole));
        side[4] += f32::from(u8::from(run.died));
        if bench_settings().var("SRP_BENCH_SHOW_RAIDS").is_ok() {
            eprintln!(
                "  raid {} {:.3} {:.1} {:.1} {} {} {}",
                seats[run.place].crew.index(),
                run.score,
                run.ran_s,
                run.nearest_m,
                u8::from(run.stole),
                u8::from(run.died),
                run.next.split(';').next().unwrap_or_default().replace(' ', "_")
            );
        }
    }
    r.raid_sums = raid_sums;
}
