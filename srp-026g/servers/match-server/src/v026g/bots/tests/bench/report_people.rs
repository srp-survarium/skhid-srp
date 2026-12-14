//! The report's lines on the teams' spacing, the threat spots, the stand-in people and the carriers.

use super::*;
use super::report::Report;

pub(super) fn team_and_floors(m: &mut MatchBench, _: &mut Report) {
    let MatchBench { ref bots, ref game, ref mut push, lives: Lives { on_floor_s, upper_s, pair_apart, pair_apart_settling, .. }, .. } = *m;
    let push = push.take().unwrap();
    eprintln!("  push: {}", push.line(bots));
    eprintln!(
        "  pairs: {} apart_ticks {pair_apart} apart_settling {pair_apart_settling} apart_later {}",
        super::super::pair_counts::line(),
        pair_apart - pair_apart_settling
    );
    eprintln!(
        "  upper: on_floor_s {} {} upper_s {} {} (the bots' seconds alive on a floor, by team, and those on a floor with another {} m or more under it)",
        on_floor_s[0],
        on_floor_s[1],
        upper_s[0],
        upper_s[1],
        super::super::upper::STOREY_M
    );
    eprintln!("  route twins: {}", super::super::route_twins::line());
    eprintln!("  {}", game.climbs.line());
    eprintln!("  {}", game.climbs.still.line());
    eprintln!("  {}", game.slides.line());
    for line in game.climbs.lines() {
        eprintln!("  {line}");
    }
}

pub(super) fn threat_and_perch(m: &mut MatchBench, _: &mut Report) {
    let MatchBench {
        before: Before { threat_searches_before, threat_checks_before, threat_spent_before, perch_before, .. },
        lives: Lives { bot_deaths, bot_ticks, detour_ticks, detour_deaths, threat_changes, .. },
        ..
    } = *m;
    eprintln!(
        "  threat: changes {threat_changes} deaths {bot_deaths} deaths_after_detour {detour_deaths} bot_s {:.0} detour_bot_s {:.0} checked {} exposed {} round {} no_way {} too_long {} budget {} search_floors {} exposed_asked_m {:.1} exposed_kept_m {:.1}",
        bot_ticks as f64 * f64::from(TICK_MS) / 1000.0,
        detour_ticks as f64 * f64::from(TICK_MS) / 1000.0,
        threat::checks()[0] - threat_checks_before[0],
        threat::checks()[1] - threat_checks_before[1],
        threat::searches()[0] - threat_searches_before[0],
        threat::searches()[1] - threat_searches_before[1],
        threat::searches()[2] - threat_searches_before[2],
        threat::searches()[3] - threat_searches_before[3],
        threat::spents()[0] - threat_spent_before[0],
        (threat::spents()[1] - threat_spent_before[1]) as f64 / 10.0,
        (threat::spents()[2] - threat_spent_before[2]) as f64 / 10.0
    );
    let perched = super::super::plays::goals::perch_counts();
    eprintln!(
        "  perch: calls {} table {} in_range {} dropped_fine {} dropped_sight {} dropped_claim {} dropped_no_way {} dropped_climb {} with_candidate {} took {} spawn {} no_floor {} fall {} lip {} arrived {} on_perch_ticks {} repicked {} died_20s {} ticks_to_arrive {} died_late {} timed_out {} lost_2m {} lost_6m {} lost_15m {} lost_far {} left_play {} left_ticks {} ring_picks {} ring_arrived {} ring_ticks_to_arrive {} ring_left {} ring_left_ticks {} ring_died {}",
        perched[0] - perch_before[0], perched[1] - perch_before[1], perched[2] - perch_before[2],
        perched[3] - perch_before[3], perched[4] - perch_before[4], perched[5] - perch_before[5],
        perched[6] - perch_before[6], perched[7] - perch_before[7], perched[8] - perch_before[8],
        perched[9] - perch_before[9], perched[10] - perch_before[10], perched[11] - perch_before[11],
        perched[12] - perch_before[12], perched[13] - perch_before[13],
        perched[14] - perch_before[14], perched[15] - perch_before[15],
        perched[16] - perch_before[16], perched[17] - perch_before[17], perched[18] - perch_before[18],
        perched[19] - perch_before[19], perched[20] - perch_before[20],
        perched[21] - perch_before[21], perched[22] - perch_before[22], perched[23] - perch_before[23], perched[24] - perch_before[24], perched[25] - perch_before[25], perched[26] - perch_before[26],
        perched[27] - perch_before[27], perched[28] - perch_before[28], perched[29] - perch_before[29],
        perched[30] - perch_before[30], perched[31] - perch_before[31], perched[32] - perch_before[32]
    );
    eprintln!("  perch_left: {}", super::super::plays::goals::perch_left());
    eprintln!("  hold_switch: {}", super::super::hold_trace::line());
}

/// The stand-in human, his smokes and his traps.
pub(super) fn stand_in_people(m: &mut MatchBench, _: &mut Report) {
    let MatchBench { ref game, ref human, ref smoke_habit, ref mut trap_habit, .. } = *m;
    if let Some(human) = human {
        eprintln!("  human: {}", human.line());
    }
    if let Some(habit) = smoke_habit {
        eprintln!("  {}", habit.line());
    }
    if let Some(habit) = trap_habit {
        eprintln!("  {}", habit.line(game));
        for line in habit.placement_lines(game) {
            eprintln!("{line}");
        }
    }
}

pub(super) fn carriers(m: &mut MatchBench, _: &mut Report) {
    let MatchBench {
        run: &Run { limit_s, .. },
        ref teams, ref game, ref carry,
        takes: Takes { takes_all, .. },
        by: ByPlay { ref carrier_kills, carriers_killed, .. },
        ..
    } = *m;
    for line in &game.carry_kill_lines {
        eprintln!("{line}");
    }
    eprintln!(
        "  carriers: killed carrying {:?} (by team carrying), by the shooter's play {:?}; delivered {:?}; picked up {} lying + {} stolen; plays taken {takes_all} = {:.2} a bot-minute",
        carriers_killed,
        carrier_kills,
        game.delivered,
        game.taken,
        game.stolen,
        f64::from(takes_all) / teams.len() as f64 / (f64::from(limit_s) / 60.0)
    );
    eprintln!("  carry: {}", carry.line(game.taken));
}
