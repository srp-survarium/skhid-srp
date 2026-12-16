//! The report's first lines: what the route searches cost.

use super::*;
use super::report::Report;

/// The route searches: how many, their floors, their time.
pub(super) fn searches(m: &mut MatchBench, _: &mut Report) {
    let limit_s = m.played_s();
    let MatchBench { ref teams, ref times, before: Before { searches_before, .. }, .. } = *m;
    let searches = super::super::path::searches();
    let (searched, failed, search_us) = (
        searches.searches - searches_before.searches,
        searches.failed - searches_before.failed,
        searches.us - searches_before.us,
    );
    let stages: Vec<(u64, f64)> = (0..4)
        .map(|k| {
            let n = searches.stages[k] - searches_before.stages[k];
            let us = searches.stage_us[k] - searches_before.stage_us[k];
            (n, us / 1e3 / n.max(1) as f64)
        })
        .collect();
    eprintln!(
        "  by stage (no way, corridor, widened, whole): (searches, ms each) {stages:?}; worst search {:.1} ms",
        searches.worst_us / 1e3
    );
    if let Some(w) = super::super::path::slowest::worst() {
        eprintln!(
            "  slowest search: {:.1} ms wall, {:.1} ms CPU, floors {}, stage {}, slices {}, asked at {}, in the poll's {}",
            w.us / 1e3,
            w.cpu_us / 1e3,
            w.expanded,
            super::super::path::slowest::STAGES[w.stage.min(3)],
            w.slices,
            w.asker,
            w.part
        );
    }
    let by_expanded: Vec<u64> = (0..8)
        .map(|k| searches.by_expanded[k] - searches_before.by_expanded[k])
        .collect();
    eprintln!(
        "  floors expanded: {} in all, worst search {}; searches by floors expanded (up to {:?}, more): {by_expanded:?}; sliced {} in {} slices",
        searches.expanded - searches_before.expanded,
        searches.worst_expanded,
        super::super::path::EXPANDED_BUCKETS,
        searches.sliced - searches_before.sliced,
        searches.slices - searches_before.slices,
    );
    eprintln!(
        "  pulled straight: {} paths of {} floors, {} straight-line checks, {:.1} ms",
        searches.pulls - searches_before.pulls,
        searches.pull_floors - searches_before.pull_floors,
        searches.straight_checks - searches_before.straight_checks,
        (searches.pull_us - searches_before.pull_us) / 1e3,
    );
    eprintln!(
        "  grid searches {searched} ({:.1} a bot a second), {failed} failed; {:.2} ms each on average; {:.0} % of the bots' time",
        searched as f64 / teams.len() as f64 / limit_s as f64,
        search_us / 1e3 / searched.max(1) as f64,
        search_us / 1e4 / (times.view + times.commander + times.think + times.ticks)
    );
}

/// [CPU] The same searches and pulls on the thread's CPU (`cpu_time`), ms a second of play.
pub(super) fn search_cpu(m: &mut MatchBench, _: &mut Report) {
    let limit_s = m.played_s();
    let MatchBench { ref bots, before: Before { searches_before, carrier_before, .. }, .. } = *m;
    let searches = super::super::path::searches();
    let search_us = searches.us - searches_before.us;
    let per_s = |us: f64| us / 1e3 / f64::from(limit_s.max(1));
    let stages_cpu: Vec<String> =
        (0..4).map(|k| format!("{:.2}", per_s(searches.stage_cpu_us[k] - searches_before.stage_cpu_us[k]))).collect();
    eprintln!(
        "  thread CPU ms a second: grid searches {:.2} (by stage no way, corridor, widened, whole: {}), pulled straight {:.2}; wall {:.2} and {:.2}",
        per_s(searches.cpu_us - searches_before.cpu_us),
        stages_cpu.join(", "),
        per_s(searches.pull_cpu_us - searches_before.pull_cpu_us),
        per_s(search_us),
        per_s(searches.pull_us - searches_before.pull_us),
    );
    // [fine any] The dual run's answers (`SRP_BENCH_FINE_DUAL`).
    if bench_settings().flag("SRP_BENCH_FINE_DUAL") {
        let (same, differ) = super::super::plays::goals::fine_any::take_dual();
        eprintln!("  fine any dual run: {same} the same, {differ} not");
    }
    // [lip fixpoint] The dual run's answers (`SRP_BENCH_LIP_DUAL`).
    if bench_settings().flag("SRP_BENCH_LIP_DUAL") {
        let (same, differ) = super::super::body::lip_fixpoint::take_dual();
        eprintln!("  lip fixpoint dual run: {same} the same, {differ} not");
    }
    // [carrier ahead] The carriers' static ways home: the queue made ahead, the asks, their searches' thread CPU.
    if let Some(line) = bots.carrier_ways_lines() {
        let (thinks, ahead) = super::super::carrier_home::cpu::ns();
        eprintln!(
            "  {line}; thread CPU ms a second: the thinks' searches {:.2}, the queue {:.2}",
            per_s((thinks - carrier_before.0) as f64 / 1e3),
            per_s((ahead - carrier_before.1) as f64 / 1e3),
        );
    }
    // [map tables] The walk cache's and the walk-up sets' trace.
    if let Some(tactics) = bots.tactics.as_ref() {
        eprintln!("  {}", tactics.map_tables_line());
    }
}
