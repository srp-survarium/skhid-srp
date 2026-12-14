//! The per-match counters of the match-end report (`Bots::drift_report`): the registry [`REGISTRY`], one entry a counter,
//! in the order the report prints them.
//!
//! An entry is a name and how to read the counter: the reader pushes the counter's line (or lines) on the report. Most
//! readers take the count, which starts it again, so the registry is read once a match end, from the top. Counters decide
//! nothing: they are read by the log only.

use super::{
    Bots, body, carrier_strike, drive, guns, jump_arc, key_sources, motor, nav_drift, nav_log, path, plays, precise, sprint_gates,
};

/// A counter: its name, and the reader that pushes its lines of the report.
pub(super) type Counter = (&'static str, fn(&Bots, &mut Vec<String>));

/// Every counter of the report, in the order of its lines.
pub(super) const REGISTRY: &[Counter] = &[
    ("drift", drift),
    ("cross track", cross_track),
    ("precise", precise_counts),
    ("empty-clip reload reads", reload_picks),
    ("carrier keep-off", carrier_keep),
    ("cross track split", cross_track_split),
    ("lip guard forecasts", lip_forecasts),
    ("lip guard key sets", lip_repeats),
    ("core ways", core_ways),
    ("crossing entries", crossing_entries),
    ("crossing entry slices", entry_slices),
    ("crossing entry steps", entry_steps),
    ("sweep memo", sweep_memo),
    ("sweep casts skipped", zero_tie_skips),
    ("fine-spot checks", fine_any),
    ("lip guard fixpoints", lip_fixpoint),
    ("steps crouched by broken legs", legs_crouched),
    ("carrier levels", carrier_levels),
    ("riser presses held", riser_window),
    ("lip guard margin walk-offs", margin_walk_offs),
    ("lip guard client rests", margin_rests),
    ("lip guard forecast bodies", lip_client),
    ("world jumps", world_jumps),
    ("world sprint refusals", world_refusals),
    ("world aim refusals", world_aim_refusals),
    ("unverified pulled legs", unverified_legs),
    ("unverified legs carried", unverified_carried),
    ("unverified legs laid again", unverified_relaid),
    ("key sources", key_source_lines),
    ("steady creeps", steady_creeps),
    ("both-legs-broken steps", creep_steps),
    ("world reloads", world_reloads),
    ("kept controller steps", kept_steps),
    ("reckoned jumps", flown_jumps),
    ("walk after flown landings", landing_walk),
];

/// The bots' drift (`nav_drift::report`).
fn drift(bots: &Bots, lines: &mut Vec<String>) {
    let tallies: Vec<(usize, &nav_drift::Tally)> = bots.bots.iter().flatten().map(|bot| (bot.place, &bot.measured.drift)).collect();
    lines.extend(nav_drift::report(&tallies));
}

/// [S5] The reckoning's error at ground worlds, along and across the world's own move.
fn cross_track(_: &Bots, lines: &mut Vec<String>) {
    let (along, across) = nav_drift::cross_track::take();
    lines.push(format!("{}{}", nav_log::PREFIX, nav_drift::cross_track::line(&along, &across)));
}

/// The motor's precise mode on thin tops (`precise::counts`).
fn precise_counts(_: &Bots, lines: &mut Vec<String>) {
    lines.push(format!("{}{}", nav_log::PREFIX, precise::counts::line()));
}

/// [patch 205] The worlds' empty-clip reload reads (`guns::reload_clip_s`): by the reload's own pick, and how many of
/// them the magazine would have read otherwise (after the seat).
fn reload_picks(_: &Bots, lines: &mut Vec<String>) {
    let [picked, differed, unpicked] = guns::reload_picks::take();
    lines.push(format!(
        "{}empty-clip reload reads since the last match end (every match on this server): by the world's pick {picked}, of them unlike the magazine's {differed}, no pick yet {unpicked}",
        nav_log::PREFIX
    ));
}

/// [patch 143] The bots' keep-off from enemy carriers' strikes (`carrier_strike.rs`).
fn carrier_keep(bots: &Bots, lines: &mut Vec<String>) {
    let mut keep = carrier_strike::KeepCounts::default();
    for bot in bots.bots.iter().flatten() {
        keep.add(&bot.measured.carrier_keep);
    }
    lines.push(format!("{}{}", nav_log::PREFIX, keep.line()));
}

/// The same error as `cross track`, split by what the body did and by the world's age.
fn cross_track_split(_: &Bots, lines: &mut Vec<String>) {
    let split = nav_drift::cross_track::take_split();
    lines.extend(nav_drift::cross_track::split_lines(&split).into_iter().map(|line| format!("{}{line}", nav_log::PREFIX)));
}

/// [A388 step 2b] The lip guard's forecasts this match: asked anew, and the same ask's answer used again.
fn lip_forecasts(bots: &Bots, lines: &mut Vec<String>) {
    let (asked, reused) = bots.bots.iter().flatten().fold((0u64, 0u64), |(a, r), bot| (a + u64::from(bot.lips.lip_memo.asked), r + u64::from(bot.lips.lip_memo.reused)));
    lines.push(format!("{}lip guard forecasts this match: asked {asked}, the same ask's answer used again {reused}", nav_log::PREFIX));
}

/// [M2] The replacement key sets the lip guard did not play again within one ask.
fn lip_repeats(_: &Bots, lines: &mut Vec<String>) {
    lines.push(format!(
        "{}lip guard key sets not played again within an ask since the last match end (every match on this server): {}",
        nav_log::PREFIX,
        drive::lip_repeats::take()
    ));
}

/// [core ways] The energy cores' ways in: made at load, asks in play and what answered them, the ways dropped as the live
/// fields of their box changed, the searches in play, sliced and begun again, and the polls their askers waited.
fn core_ways(bots: &Bots, lines: &mut Vec<String>) {
    let ways = bots.memo.zone_way_counts();
    lines.push(format!(
        "{}core ways in this match: made at load {} in {:.1} ms; asked in play {}, kept answers {}, dropped as the live fields in their box changed {}, searched in play {}, over more than one poll {} in {} runs, begun again as the fields changed {}, polls the askers waited {} (the longest {})",
        nav_log::PREFIX,
        ways.prewarmed,
        ways.prewarm_ms,
        ways.asks,
        ways.kept_answers,
        ways.dropped,
        ways.searches,
        ways.sliced,
        ways.runs,
        ways.restarts,
        ways.waited_polls,
        ways.longest_wait
    ));
}

/// [crossing prewarm] The routed crossings' entry searches asked in play, and of them searched then (not made at load).
fn crossing_entries(bots: &Bots, lines: &mut Vec<String>) {
    let (entry_asks, entry_searches) = bots.memo.entry_counts();
    lines.push(format!(
        "{}crossing entries this match: asked in play {entry_asks}, searched then {entry_searches} (the rest made at map load)",
        nav_log::PREFIX
    ));
}

/// [entry slices] The asks another armour's way answered (searches the bound cut), the searches run over more than one poll
/// and their runs, those dropped as the zones changed under them, and the polls their askers waited for an answer.
fn entry_slices(bots: &Bots, lines: &mut Vec<String>) {
    let slices = bots.memo.slice_counts();
    lines.push(format!(
        "{}crossing entry slices this match: searches cut by the bound {}, searches over more than one poll {} in {} runs, dropped as the zones changed {}, polls the askers waited {} (the longest {})",
        nav_log::PREFIX,
        slices.bound,
        slices.sliced,
        slices.runs,
        slices.restarts,
        slices.waited_polls,
        slices.longest_wait
    ));
}

/// [entry steps] The entry searches (at load and in play) walked on another armour's kept steps, and the steps made anew.
fn entry_steps(_: &Bots, lines: &mut Vec<String>) {
    let (steps_reused, steps_made) = plays::memo::entry_steps_counts::take();
    lines.push(format!(
        "{}crossing entry searches since the last match end (every match on this server): on kept steps {steps_reused}, steps made {steps_made}",
        nav_log::PREFIX
    ));
}

/// [bot CPU] The lip guard forecasts' sweeps remembered (`body::stays_up`; cleared when the thread's last match with bots ends).
fn sweep_memo(_: &Bots, lines: &mut Vec<String>) {
    let memo = mapdata::controller::sweep_memo::take_counts();
    lines.push(format!(
        "{}sweep memo since the last match end (every match on this server): asked {}, remembered {}, generations turned {}, most entries {} ({:.1} MB at {} bytes an entry)",
        nav_log::PREFIX,
        memo.asked,
        memo.remembered,
        memo.turned,
        memo.most,
        memo.most as f64 * mapdata::controller::sweep_memo::entry_bytes() as f64 * 8.0 / 7.0 / 1e6,
        mapdata::controller::sweep_memo::entry_bytes()
    ));
}

/// [bot CPU] The sweeps' casts not run under a kept contact at fraction 0 their contact could not replace.
fn zero_tie_skips(_: &Bots, lines: &mut Vec<String>) {
    let (tri_skips, prim_skips) = mapdata::controller::take_zero_tie_skips();
    lines.push(format!(
        "{}sweep casts skipped under a kept contact at fraction 0 since the last match end (every sweep on this server, grid builds too): triangles {tri_skips}, primitives {prim_skips}",
        nav_log::PREFIX
    ));
}

/// [fine any] The plays' fine-spot checks that stopped at their first spot.
fn fine_any(_: &Bots, lines: &mut Vec<String>) {
    let [cut, hold, peek] = plays::goals::fine_any::take();
    lines.push(format!(
        "{}fine-spot checks stopped at their first spot since the last match end (every match on this server): Cut {} ({} found one), HoldExit {} ({}), Crossfire peek spots {} ({})",
        nav_log::PREFIX,
        cut.0,
        cut.1,
        hold.0,
        hold.1,
        peek.0,
        peek.1
    ));
}

/// [lip fixpoint] The lip guard's stop forecasts ended at their body's fixpoint, and the steps skipped.
fn lip_fixpoint(_: &Bots, lines: &mut Vec<String>) {
    let (fixpoints, skipped) = body::lip_fixpoint::take();
    lines.push(format!(
        "{}lip guard forecasts ended at their fixpoint since the last match end (every match on this server): {fixpoints}, {skipped} steps skipped",
        nav_log::PREFIX
    ));
}

/// [A388 (e) gap 16] The reckoning's steps the client's legs crouched (both broken, the key up).
fn legs_crouched(_: &Bots, lines: &mut Vec<String>) {
    lines.push(format!(
        "{}kept controller steps crouched by both legs broken with the crouch key up since the last match end (every match on this server): {}",
        nav_log::PREFIX,
        body::kept_clock::take_legs_crouched()
    ));
}

/// [A388 (e) gap 18] The worlds a carrier's computed level gave the body's speed level, and the battery's term read.
fn carrier_levels(_: &Bots, lines: &mut Vec<String>) {
    lines.push(format!(
        "{}carrier levels applied since the last match end (every match on this server): {} worlds; the battery's term {}",
        nav_log::PREFIX,
        body::carrier_levels::take(),
        survarium::v026g::bot_skills::carried_battery_term().map_or_else(|| "not in the data".to_string(), |term| format!("{term:+.3}"))
    ));
}

/// [A386] The flown riser presses held back as off their flown window.
fn riser_window(_: &Bots, lines: &mut Vec<String>) {
    let [height, side, turn, lead] = drive::riser_window::take();
    lines.push(format!(
        "{}flown riser presses held off their window since the last match end (every match on this server): height {height}, line {side}, heading {turn}, lead {lead}",
        nav_log::PREFIX
    ));
}

/// [A388 step 2b] The lip guard's forecasts the margin point's walker-ground test alone called off, and the margin points it
/// could not test (no client walker on the grid).
fn margin_walk_offs(_: &Bots, lines: &mut Vec<String>) {
    let (walk_offs, no_walker, refused) = body::margin_walk_offs::take();
    lines.push(format!(
        "{}lip guard forecasts called off by the margin point's walker-ground test alone since the last match end (every match on this server): {walk_offs}; margin points not tested for a grid with no client walker: {no_walker}; walk-offs the client's body at rest refused: {refused}",
        nav_log::PREFIX
    ));
}

/// The client rests made at the margin points, their time, and the answers kept.
fn margin_rests(_: &Bots, lines: &mut Vec<String>) {
    let (rests, rest_us, rest_max_us) = body::margin_walk_offs::take_rests();
    let rest_hits = body::margin_walk_offs::take_rest_hits();
    let rest_held = body::margin_walk_offs::take_rest_held();
    lines.push(format!(
        "{}lip guard client rests at margin points since the last match end (every match on this server): {rests} made, {rest_us:.0} µs in all ({:.1} µs each, the longest {rest_max_us:.1} µs); {rest_hits} answered from the cache; {rest_held} ended early, held still off the ground",
        nav_log::PREFIX,
        rest_us / rests.max(1) as f64
    ));
}

/// What body the lip guard's forecasts started from.
fn lip_client(_: &Bots, lines: &mut Vec<String>) {
    let (from_client, from_view) = drive::lip_client::take();
    lines.push(format!(
        "{}lip guard forecasts since the last match end (every match on this server): from the client's reckoned body {from_client}, from the view (no client body) {from_view}",
        nav_log::PREFIX
    ));
}

/// [Gap 10] The reckoned jumps the worlds' selectors refused, and the worlds in a jump the reckoning had none of.
fn world_jumps(_: &Bots, lines: &mut Vec<String>) {
    let (dropped, unseen, started, clips, changed) = jump_arc::world_jumps::take();
    lines.push(format!(
        "{}world jumps since the last match end (every match on this server): {dropped} reckoned jumps dropped (the selector out of the jump a tick after the press), {unseen} worlds before a jump's landing with none reckoned ({started} started from the press), {clips} reckoned jumps on the world's clip ({changed} differing from the keys')",
        nav_log::PREFIX
    ));
}

/// [Gap 5] The hands' sprint refusals the worlds showed, held to the next world.
fn world_refusals(_: &Bots, lines: &mut Vec<String>) {
    let ([busy, melee, aim], changed) = sprint_gates::world_refusals::take();
    lines.push(format!(
        "{}world sprint refusals since the last match end (every match on this server): gun busy {busy}, melee {melee}, aim not down {aim}; {changed} changed a reckoned body's gates",
        nav_log::PREFIX
    ));
}

/// [register #24] The worlds that showed the aim refused (AIM held, the gun not aimed), held to the next world.
fn world_aim_refusals(_: &Bots, lines: &mut Vec<String>) {
    let (refused, changed) = sprint_gates::world_aim_refusals::take();
    lines.push(format!(
        "{}world aim refusals since the last match end (every match on this server): {refused} worlds with AIM held and the gun not aimed; {changed} changed a reckoned body's aimed class",
        nav_log::PREFIX
    ));
}

/// [pull unknown] The legs routes kept straight with no walk test, and what their tests said (`path::unverified`).
fn unverified_legs(_: &Bots, lines: &mut Vec<String>) {
    let [kept, walked, ahead, on_leg, passed] = path::unverified::take();
    lines.push(format!(
        "{}unverified pulled legs since the last match end (every match on this server): kept {kept}, walked {walked}, failed ahead {ahead}, failed with the body on them {on_leg}, passed untested {passed}",
        nav_log::PREFIX
    ));
}

/// [pull unknown] The legs carried into routes made from others, and those a splice replaced (`path::unverified::take_carried`).
fn unverified_carried(_: &Bots, lines: &mut Vec<String>) {
    let [gates, splice, jump_stand, cut] = path::unverified::take_carried();
    lines.push(format!(
        "{}unverified legs carried into routes made from others since the last match end (every match on this server): through door gates {gates}, through splices (threat detours, relays) {splice}, through a jump or a stand {jump_stand}; cut with a spliced stretch {cut}",
        nav_log::PREFIX
    ));
}

/// [pull unknown] The failing ones laid again in place from their floors, and those that could not be (cut or ended).
fn unverified_relaid(_: &Bots, lines: &mut Vec<String>) {
    let [relaid_ahead, relaid_under, relay_none] = path::unverified::take_relays();
    lines.push(format!(
        "{}failing unverified legs laid again in place since the last match end (every match on this server): ahead {relaid_ahead}, under the body {relaid_under}, none (cut or ended) {relay_none}",
        nav_log::PREFIX
    ));
}

/// [keys] The walk keys' and the crouch key's changes by the stage that made them (`key_sources`).
fn key_source_lines(_: &Bots, lines: &mut Vec<String>) {
    lines.extend(key_sources::lines().into_iter().map(|line| format!("{}{line}", nav_log::PREFIX)));
}

/// The steady creep's ticks.
fn steady_creeps(_: &Bots, lines: &mut Vec<String>) {
    let (steady, unparks) = drive::steady_creeps::take();
    lines.push(format!(
        "{}steady creep ticks since the last match end (every match on this server): {steady}, of them {unparks} letting the move go to leave on site",
        nav_log::PREFIX
    ));
}

/// [F42] The reckoned steps of bodies with both legs broken by their crouch selector state: two lines of one read
/// (`body::creep_steps::take`).
fn creep_steps(_: &Bots, lines: &mut Vec<String>) {
    let (on_site, run, unknown, worlds, stagger, said) = body::creep_steps::take();
    lines.push(format!(
        "{}both-legs-broken steps reckoned since the last match end (every match on this server): {on_site} on site, {run} crouch run, {unknown} state not known; {worlds} worlds said the state; {stagger} stagger events seen (any body)",
        nav_log::PREFIX
    ));
    // [F42] How often an event the reckoning does not see flipped the state between two worlds.
    let body::creep_steps::Said { agreed, missed_run, missed_on_site, not_reckoned } = said;
    lines.push(format!(
        "{}both-legs-broken worlds against the reckoned state at their tick since the last match end (every match on this server): {agreed} the same, {missed_run} run where it reckoned on site, {missed_on_site} on site where it reckoned the run (unseen events), {not_reckoned} with no reckoned state there",
        nav_log::PREFIX
    ));
}

/// [A388 (e) gap 5] Every body's reloads from the worlds: the reckoned sights and sprint refused to the clip's end.
fn world_reloads(_: &Bots, lines: &mut Vec<String>) {
    let (read, changed, not_read, tube) = sprint_gates::world_reloads::take();
    lines.push(format!(
        "{}world reloads since the last match end (every match on this server): {read} with the clip's end read, {changed} of them changed a reckoned body's gates, {not_read} with no end read, {tube} worlds in a tube's loop (held to the next world)",
        nav_log::PREFIX
    ));
}

/// [A388] The kept controllers' CPU: their steps on this server since the last match's end (every match on it), and the
/// time a step took.
///
/// Two lines in every build, and the bench's third: the third prints the first's read again, with the take-off rests' between
/// them, so the three are one reader.
fn kept_steps(_: &Bots, lines: &mut Vec<String>) {
    let reckoning = body::kept_clock::take(body::kept_clock::Of::Reckoning);
    let forecast = body::kept_clock::take(body::kept_clock::Of::Forecast);
    // [press forecast] Its ground chains and flights (`body::press_forecast`), last on the line so the parts before keep their place.
    let press = body::kept_clock::take(body::kept_clock::Of::Press);
    let (steps, ns) = (reckoning.steps, reckoning.ns);
    let (forecast_steps, forecast_ns) = (forecast.steps, forecast.ns);
    let (press_steps, press_ns) = (press.steps, press.ns);
    let (chains, flights) = motor::press_casts::take_match();
    let (left, ground, held) = body::kept_edges::take();
    lines.push(format!(
        "{}kept controller steps since the last match end (every match on this server): the reckoning's {steps}, {} ns a step, {:.1} ms in all; the lip guard forecast's {forecast_steps}, {} ns a step, {:.1} ms in all; the reckoning's off the ground {}: left the floor {left}, the walker's ground under the feet {ground}, no floor under them {held}; the press forecast's {press_steps}, {} ns a step, {:.1} ms in all, in {chains} chains and {flights} flights; controllers made anew (no kept one at the feet): the reckoning's {}, the lip guard forecast's {}, the press forecast's {}",
        nav_log::PREFIX,
        ns.checked_div(steps).unwrap_or(0),
        ns as f64 / 1e6,
        forecast_ns.checked_div(forecast_steps).unwrap_or(0),
        forecast_ns as f64 / 1e6,
        left + ground + held,
        press_ns.checked_div(press_steps).unwrap_or(0),
        press_ns as f64 / 1e6,
        reckoning.anew,
        forecast.anew,
        press.anew,
    ));
    // [take-off rest] The rests brought onto a jump link's take-off before their ask, and the presses from there.
    lines.push(format!("{}{}", nav_log::PREFIX, motor::takeoff_rests::take_match_line()));
    // [CPU] In the bench: the same steps on the thread's CPU (`cpu_time`: without the time the thread waited for a core, which
    // the wall time above counts on a loaded machine).
    #[cfg(test)]
    lines.push(format!(
        "{}kept controller steps on the thread's CPU since the last match end (every match on this server): the reckoning's {:.1} ms, {} ns a step; the lip guard forecast's {:.1} ms, {} ns a step; the press forecast's {:.1} ms, {} ns a step",
        nav_log::PREFIX,
        reckoning.cpu_ns as f64 / 1e6,
        reckoning.cpu_ns.checked_div(reckoning.steps).unwrap_or(0),
        forecast.cpu_ns as f64 / 1e6,
        forecast.cpu_ns.checked_div(forecast.steps).unwrap_or(0),
        press.cpu_ns as f64 / 1e6,
        press.cpu_ns.checked_div(press.steps).unwrap_or(0),
    ));
}

/// [A388 step 3] The reckoning's jump presses by what flew them, and how the client's flights ended.
fn flown_jumps(_: &Bots, lines: &mut Vec<String>) {
    let [short, sprint, not_forward, landed, falling] = body::flown_jumps::take();
    lines.push(format!(
        "{}reckoned jumps since the last match end (every match on this server): flown by the client's jump {} (short {short}, sprint {sprint}), on the clip with a side or back key {not_forward}; flights ended on the ground {landed}, falling on {falling}",
        nav_log::PREFIX,
        short + sprint
    ));
}

/// [landing walk] The walk after the client's flights' landings: resumed from the jump's own travel, against the blend speed
/// the keys held through the flight had reached.
fn landing_walk(_: &Bots, lines: &mut Vec<String>) {
    let [(rn, rb, rt), (pn, pb, pt)] = body::flown_jumps::take_landing_walk();
    lines.push(format!(
        "{}walk after flown landings since the last match end (every match on this server): the reckoning's {rn} (from the jump's travel {rt:.2} m/s, not the blend's {rb:.2} m/s, means), the press forecast's {pn} ({pt:.2} m/s, not {pb:.2} m/s)",
        nav_log::PREFIX,
    ));
}
