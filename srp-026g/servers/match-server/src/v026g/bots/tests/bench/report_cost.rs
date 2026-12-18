//! The report's lines on what the bots cost: the memory, the worlds, the polls.

use super::*;
use super::report::Report;

pub(super) fn memory(m: &mut MatchBench, _: &mut Report) {
    let MatchBench { map: &MapBench { world_mb, .. }, ready_mb, .. } = *m;
    if let (Some(world_mb), Some(ready_mb), Some((_, peak))) =
        (world_mb, ready_mb, memory_mb())
    {
        eprintln!(
            "  memory MB: {world_mb:.0} with the world, {ready_mb:.0} with the bots' \
             tactics, peak {peak:.0} in the match"
        );
    }
}

/// The worlds' handling and the polls' parts.
pub(super) fn polls(m: &mut MatchBench, r: &mut Report) {
    let limit_s = m.played_s();
    let MatchBench {
        map: &MapBench { ref project, built_s, .. },
        per_team, ref teams, ref bots, ref game, ref summary, ready_ms, ref mut times,
        worlds: Worlds { world_ms, worlds_waiting, world_bots, worlds_fed, world_bots_max, world_max_at, .. },
        ..
    } = *m;
    let Report { rays, .. } = *r;
    let total = times.view + times.commander + times.think + times.ticks;
    let mut each = std::mem::take(&mut times.each);
    each.sort_by(f32::total_cmp);
    let at = |q: f64| each[((each.len() - 1) as f64 * q) as usize];
    let kills: u32 = game.stats.iter().map(|s| s.0).sum();
    // [A241] The aim sway: the stand-in's shots it turned and the bots' trigger ticks that took it back, by team.
    let taken = bots.sway_taken();
    if game.aim_sway == crate::v026g::bots::recoil::ClientSway::Live || taken.iter().any(|t| t.0 > 0) {
        let mean = |(n, deg): (u32, f32)| if n > 0 { deg / n as f32 } else { 0.0 };
        eprintln!(
            "  aim sway (A241): aimed automatic shots turned by the sway by team [{}, {}] (mean {:.2} / {:.2} deg); \
             trigger ticks with it taken back by team [{}, {}] (mean {:.2} / {:.2} deg)",
            game.swayed[0].0,
            game.swayed[1].0,
            mean(game.swayed[0]),
            mean(game.swayed[1]),
            taken[0].0,
            taken[1].0,
            mean(taken[0]),
            mean(taken[1]),
        );
    }
    eprintln!(
        "{project} {per_team}v{per_team}: worlds every {world_ms} ms (1 s while a bot waits to see its body: {worlds_waiting} of them): {worlds_fed} handled by the bots in {:.1} ms of the thread's CPU ({:.1} µs a world, max {:.0} µs at {} ms: hurts/hits/stamina {:.0}, bodies {:.0}, facts {:.0} µs) = {:.3} ms a second of play",
        world_bots.as_secs_f64() * 1e3,
        world_bots.as_secs_f64() * 1e6 / f64::from(worlds_fed.max(1)),
        world_bots_max.as_secs_f64() * 1e6,
        world_max_at.0,
        world_max_at.1[0].as_secs_f64() * 1e6,
        world_max_at.1[1].as_secs_f64() * 1e6,
        world_max_at.1[2].as_secs_f64() * 1e6,
        world_bots.as_secs_f64() * 1e3 / f64::from(limit_s.max(1)),
    );
    // [take.clear_first] The Breach planner's share (`breach::plan`, its runs and their time on this thread).
    {
        use crate::v026g::bots::breach::tally::{PLAN_RUNS, PLAN_US, counted};
        let c = counted();
        let (runs, us) = (c[0][PLAN_RUNS] + c[1][PLAN_RUNS], c[0][PLAN_US] + c[1][PLAN_US]);
        eprintln!(
            "{project} {per_team}v{per_team}: Breach planner {runs} runs in {:.1} ms of the thread's CPU = {:.2} µs a world, {:.3} ms a second of play",
            us as f64 / 1000.0,
            us as f64 / f64::from(worlds_fed.max(1)),
            us as f64 / 1000.0 / f64::from(limit_s.max(1)),
        );
    }
    // [threat.clear_by_look] Teammates within reach of a spot asked whether it is empty who faced away.
    eprintln!(
        "{project} {per_team}v{per_team}: spot looks: teammates facing away {}",
        crate::v026g::bots::threat::look_tally::away()
    );
    // [PL1] The cover Trades' spot searches and ends (the server's match-end line), and the two PL1 bench rows.
    {
        use crate::v026g::bots::group::{Count, counted};
        let c = counted();
        eprintln!(
            "{project} {per_team}v{per_team}: cover Trades: {}; mate unknown {}, no cover at the take {}",
            bots.cover_trade_report(),
            c[Count::CoverMateUnknown as usize],
            c[Count::NoCoverAtTake as usize],
        );
    }
    eprintln!(
        "{project} {per_team}v{per_team}: pull walk ticks a poll: max {}",
        mapdata::grid::controlled::pull_walk_ticks_max_take()
    );
    // [A388] The client's walker's bytes (the game's shapes with `grid.walker_shapes`, else the walker triangles).
    eprintln!(
        "{project} {per_team}v{per_team}: client walker bytes {}",
        bots.tactics.as_ref().map_or(0, |t| t.world.grid.client_walker_bytes())
    );
    eprintln!(
        "{project} {per_team}v{per_team}: world built in {built_s:.2} s, map_ready {ready_ms:.1} ms ({summary})\n  \
         {limit_s} s of play: bots {:.1} ms a second = {:.2} % of a core; per bot {:.3} %\n  \
         poll µs p50 {:.0}, p99 {:.0}, p99.9 {:.0}, max {:.0}; {} polls\n  \
         parts: view {:.0} %, commander {:.0} %, think {:.0} %, ticks {:.0} %; worst µs view {:.0}, commander {:.0}, think {:.0}, ticks {:.0}\n  \
         rays {:.1} per bot a second; kills {kills}, shots {}, hits {}, team hits {}, team kills {}",
        total * 1e3 / limit_s as f64,
        total * 100.0 / limit_s as f64,
        total * 100.0 / limit_s as f64 / teams.len() as f64,
        at(0.5),
        at(0.99),
        at(0.999),
        each[each.len() - 1],
        times.polls,
        100.0 * times.view / total,
        100.0 * times.commander / total,
        100.0 * times.think / total,
        100.0 * times.ticks / total,
        times.worst[0],
        times.worst[1],
        times.worst[2],
        times.worst[3],
        rays as f64 / teams.len() as f64 / limit_s as f64,
        game.shots,
        game.hits,
        game.team_hits,
        game.team_kills,
    );
    r.total = total;
}

/// [CPU] The same parts on the thread's CPU (`cpu_time`: what the thread ran, without the time it waited for a core),
/// the named costs' share of each, the ticks' own time by part (`bench_cpu`), the polls, and the clock's own reads.
pub(super) fn thread_cpu_parts(m: &mut MatchBench, r: &mut Report) {
    let limit_s = m.played_s();
    let MatchBench { ref mut times, before: Before { clock_reads_before, .. }, .. } = *m;
    let Report { total, .. } = *r;
    use crate::v026g::bots::bench_cpu::Part;
    let per_s = |s: f64| s * 1e3 / f64::from(limit_s.max(1));
    let (parts, parts_named) = crate::v026g::bots::bench_cpu::take();
    let part = |p: Part| parts[p as usize] as f64 / 1e9;
    let named = |p: Part| parts_named[p as usize] as f64 / 1e9;
    // The ticks: the loop less the thinks that ran (the wall's ticks are the loop less every think call).
    let (think, think_named) = (part(Part::Think), named(Part::Think));
    let (ticks, ticks_named) = (times.cpu[2] - think, times.cpu_named[2] - think_named);
    let cpu_total = times.cpu[0] + times.cpu[1] + times.cpu[2];
    eprintln!(
        "  thread CPU: bots {:.1} ms a second (wall {:.1}); view {:.2}, commander {:.2}, think {:.2}, ticks {:.2}; of them the named costs (searches, pulls, kept steps) {:.2}: view {:.2}, commander {:.2}, think {:.2}, ticks {:.2}",
        per_s(cpu_total),
        per_s(total),
        per_s(times.cpu[0]),
        per_s(times.cpu[1]),
        per_s(think),
        per_s(ticks),
        per_s(times.cpu_named.iter().sum()),
        per_s(times.cpu_named[0]),
        per_s(times.cpu_named[1]),
        per_s(think_named),
        per_s(ticks_named),
    );
    let own = |p: Part| part(p) - named(p);
    let ticks_own = ticks - ticks_named;
    let drive_rest = own(Part::Drive) - own(Part::LipGuard);
    let tick_rest = ticks_own - own(Part::Drive) - own(Part::Input) - own(Part::Queue);
    eprintln!(
        "  thread CPU of the ticks' own time (named costs out), ms a second: {:.2} = the lip guard {:.2}, the rest of the drive {:.2}, the reckoning's input {:.2}, the search queue {:.2}, the rest of the ticks {:.2}; the thinks' own {:.2}",
        per_s(ticks_own),
        per_s(own(Part::LipGuard)),
        per_s(drive_rest),
        per_s(own(Part::Input)),
        per_s(own(Part::Queue)),
        per_s(tick_rest),
        per_s(think - think_named),
    );
    let mut each = std::mem::take(&mut times.cpu_each);
    each.sort_by(f32::total_cmp);
    let at = |q: f64| each.get(((each.len().max(1) - 1) as f64 * q) as usize).copied().unwrap_or(0.0);
    let reads = crate::v026g::bots::cpu_time::calls() - clock_reads_before;
    let read_ns = crate::v026g::bots::cpu_time::read_ns();
    eprintln!(
        "  thread CPU poll µs p50 {:.0}, p99 {:.0}, p99.9 {:.0}, max {:.0}; the clock's own reads {reads} at {read_ns:.0} ns a read = {:.2} ms a second",
        at(0.5),
        at(0.99),
        at(0.999),
        each.last().copied().unwrap_or(0.0),
        reads as f64 * read_ns / 1e6 / f64::from(limit_s.max(1)),
    );
    // [CPU] The match's worst polls by part, so a spike names its part and its bot (logging only).
    for (rank, poll) in std::mem::take(&mut times.worst_polls).iter().enumerate() {
        eprintln!("  worst poll {} of {WORST_POLLS} (thread CPU) {}", rank + 1, poll.line());
    }
}
