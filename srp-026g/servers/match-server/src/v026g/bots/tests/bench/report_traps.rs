//! The report's lines on the bear traps.

use super::*;
use super::report::Report;

/// The bots' bear traps: the habit's counts (activity: placed; harm: the team's own catches, lives
/// that ended while placing) and the response to the traps of others, one line each, always.
pub(super) fn habit(m: &mut MatchBench, _: &mut Report) {
    let MatchBench { ref bots, ref game, .. } = *m;
    let habit = bots.place_counts();
    let own = bots.own_trap_counts();
    eprintln!(
        "  trap habit: armed {} placed {} died_placing {} fired {} own_team_caught {}",
        habit.armed, habit.placed, habit.died_placing, own.fired, own.own_team_caught
    );
    eprintln!("  trap gate: {}", crate::v026g::bots::traps::gates::line());
    eprintln!("  trap tally: {}", bots.trap_report());
    eprintln!("  trap pass: {}", crate::v026g::bots::traps::onpass::line());
    eprintln!("  trap defeated: {}", crate::v026g::bots::traps::defeated::line());
    eprintln!("  trap camper job: {}", crate::v026g::bots::traps::camper::line());
    eprintln!("  stale intent: {}", crate::v026g::bots::intent_counts::line());
    eprintln!("  trap looks called away: {}", crate::v026g::bots::traps::called::line());
    eprintln!("  trap passes: {}", crate::v026g::bots::traps::passes::line());
    eprintln!("  own trap refusals: {}", crate::v026g::bots::traps::own_trap_counts::line());
    eprintln!("  own trap feet off route within 3 m: {}", crate::v026g::bots::traps::tight::line());
    eprintln!("  own trap promise to world: {}", crate::v026g::bots::trap_know::landing_offsets::line());
    // [patch 179] The match-end log's protection line, and the shots held off a protected target.
    eprintln!("  base protection: {}", bots.base_report());
    eprintln!("  {}", game.protection_counts.line());
    eprintln!("  protection held: {}", crate::v026g::bots::protection::held::line());
    let looks = bots.trap_look_outcomes();
    eprintln!("  trap looks, team 0: {}", looks[0].line());
    eprintln!("  trap looks, team 1: {}", looks[1].line());
    eprintln!("  trap look halts: {}", crate::v026g::bots::traps::placing::halts_line());
    eprintln!("  {}", bots.react_counts().line());
}

/// [#2081 v6 measure] Each life that ended while placing: the look's record and its killer (the stand-in game's
/// last kill of it up to 6 s after the look's last tick).
pub(super) fn placing_deaths(m: &mut MatchBench, _: &mut Report) {
    let MatchBench { ref bots, ref game, .. } = *m;
    for c in crate::v026g::bots::traps::placing::deaths() {
        let killer = game
            .kills_all
            .iter()
            .rev()
            .find(|&&(t, _, victim)| victim == c.place && t + 1_000 >= c.last && t <= c.last + 6_000)
            .map(|&(t, killer, _)| (t, killer));
        let killer = killer.map_or("none".to_string(), |(t, k)| {
            format!(
                "{k} {} at +{:.1} s{}",
                if bots.is_bot(k) { "bot" } else { "human" },
                t.saturating_sub(c.last) as f32 / 1000.0,
                if c.track.is_some_and(|(_, _, who)| who == k) { " (its nearest track)" } else { "" }
            )
        });
        eprintln!("  trap placing death: {} killer {killer}", c.line());
    }
}

/// The stand-in's bear traps (none carried: no line, the log as it was).
pub(super) fn stand_in_traps(m: &mut MatchBench, _: &mut Report) {
    let MatchBench { ref game, .. } = *m;
    if !game.traps.events.is_empty() {
        let [placed, enemy, mate, own, shot, hand] = game.traps.counts();
        eprintln!(
            "  traps (stand-in): placed {placed}, caught enemy {enemy} mate {mate} own {own}, shot off {shot}, defused by hand {hand}"
        );
        eprintln!("{}", game.traps.catch_summary());
        // [A324] The placers killed within 5 s after a placement (by the stand-in game's kills, any killer).
        let placed: Vec<(u32, usize)> = game
            .traps
            .events
            .iter()
            .filter_map(|e| match *e {
                super::super::standin_traps::Event::Placed { tick, place, .. } => Some((tick, place)),
                _ => None,
            })
            .collect();
        let killed = placed
            .iter()
            .filter(|&&(tick, place)| game.kills_all.iter().any(|&(t, _, victim)| victim == place && (tick..=tick + 5_000).contains(&t)))
            .count();
        eprintln!("  trap placers killed within 5 s after the placement: {killed} of {}", placed.len());
        for line in game.traps.catch_lines() {
            eprintln!("{line}");
        }
    }
}
