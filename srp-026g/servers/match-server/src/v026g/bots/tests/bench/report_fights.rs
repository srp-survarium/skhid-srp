//! The report's lines on the fights, the routes and the people of the match.

use super::*;
use super::report::Report;

pub(super) fn fights(m: &mut MatchBench, _: &mut Report) {
    let MatchBench { ref game, ref mut fight, ref mut events, ref mut blocks, ref mut hits, .. } = *m;
    eprintln!("  {}", blocks.finish(events));
    eprintln!("  {}", blocks.gates.line());
    eprintln!("  {}", blocks.reloads.line());
    eprintln!("  {}", hits.finish(events));
    eprintln!("  {}", fight.line(game));
    eprintln!(
        "  cover: shots walled {:?} (bullet got through {:?}), enemy hits by bullets that crossed cover {:?}, kills {:?}",
        game.walled_by, game.walled_through_by, game.cover_hits_by, game.cover_kills_by
    );
}

pub(super) fn routes(m: &mut MatchBench, _: &mut Report) {
    let MatchBench { ref bots, ref game, ref mut routes, .. } = *m;
    let mut routes = routes.take().unwrap();
    routes.finish(game);
    eprintln!("  routes: {}", routes.line());
    eprintln!("  {}", standin_fields::cost_line(bots));
    eprintln!(
        "  jumps: pressed {} refused {}; stand-in {}",
        game.jumps_pressed,
        game.jumps_refused,
        if game.honest { "honest" } else { "old" }
    );
}

pub(super) fn owner_counts(m: &mut MatchBench, r: &mut Report) {
    let MatchBench { ref game, ref roster, ref mut events, ref mut owner, by: ByPlay { ref carrier_deaths, .. }, .. } = *m;
    let (owner_line, mut owner_sums) = owner.finish(game);
    events.blasts();
    // What the bots' profiles carry of upgrades (the roster's, not the tally's: it reads no profile).
    owner_sums["upgrades"] = upgrades_summary(&roster.upgrades);
    owner_sums["carrier_deaths"] = carrier_deaths.json();
    eprintln!("  {owner_line}");
    r.owner_sums = owner_sums;
}

/// What the match server logs at a match's end.
pub(super) fn logged_at_the_end(m: &mut MatchBench, _: &mut Report) {
    let MatchBench { ref mut bots, ref game, clock, ref view_error, .. } = *m;
    // The refreshed sight's own counts: poll gaps, the ray budget's refusals, sights lost by
    // ping band (the match-end line; the code before the refresh has none of them).
    eprintln!("  sight polls: {}", bots.poll_report());
    eprintln!("  pockets: {}", bots.pocket_report());
    // [accuracy] The match-end record (into the trace with `SRP_BENCH_TRACE`) and line, as the server logs it.
    eprintln!("  {}", bots.accuracy_end(clock));
    // A294: the match-end drift table, as the server logs it.
    for line in bots.drift_report() {
        eprintln!("  {line}");
    }
    if let Some(error) = view_error.as_ref() {
        eprintln!("  {}", error.line());
    }
    if let Some(camper) = &bots.bench_camper {
        eprintln!("  {}", camper.line());
        // [A290] The hunter's shots and hits on an enemy (A287: the owner's 26-30 % a shot on the bots).
        if (HumanPlay::from_env() == HumanPlay::Hunter || bench_settings().var("SRP_BENCH_CAMPER_AIM").ok().as_deref() == Some("hunter"))
            && let Some(&(shots, hits)) = game.shots_hits.get(camper.place())
        {
            eprintln!("  hunter shots {shots} hits {hits} ({:.1} %)", 100.0 * f64::from(hits) / f64::from(shots.max(1)));
        }
    }
}
