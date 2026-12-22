//! The report's sums line, which the A/B readers pair by seed, and the decisions' digest.

use super::*;
use super::report::Report;

/// One line of sums for comparing runs paired by seed.
pub(super) fn sums(m: &mut MatchBench, r: &mut Report) {
    let MatchBench {
        run: &Run { seed, .. },
        map: MapBench { project, .. },
        per_team, ref teams, ref game, ref roster,
        before: Before { crossings_before, .. },
        takes: Takes { take_ends, stands_given_up, stands_stale, .. },
        by: ByPlay { ref by_play, ref play_ticks, ref deaths_by, carriers_killed, .. },
        collects: Collects {
            collect_crowd_deaths, collect_held_deaths, collect_held_crowd_deaths, collect_held_dist, collect_held_seen,
            ref collect_crowd_spots, ..
        },
        holders: Holders { holder_ticks, holder_post_ticks, holder_deaths, holder_thefts, unheld_ticks, .. },
        zones: Zones { zone_takes, ref zone_spots, .. },
        ..
    } = *m;
    let Report { raid_sums, ref owner_sums, .. } = *r;
    let mut kd = [[0u32; 2]; 2];
    for (place, stat) in game.stats.iter().enumerate() {
        let side = &mut kd[usize::from(teams[place])];
        side[0] += stat.0;
        side[1] += stat.1;
    }
    // The same by role (kills, deaths of both teams' bots of each):
    // the rusher's kit (`SRP_BENCH_RUSHER`) against the other three's.
    let mut kd_by_role: std::collections::BTreeMap<&str, [u32; 2]> = Default::default();
    for (place, stat) in game.stats.iter().enumerate() {
        let role = roster.identities.get(place).copied().flatten().map_or("none", |bot| bot.role.name());
        let row = kd_by_role.entry(role).or_default();
        row[0] += stat.0;
        row[1] += stat.1;
    }
    let secs = |ticks: u64| (ticks as f64 * f64::from(TICK_MS) / 100.0).round() / 10.0;
    let play_s: std::collections::BTreeMap<&String, f64> = play_ticks
        .iter()
        .map(|(k, n)| (k, *n as f64 * f64::from(TICK_MS) / 1000.0))
        .collect();
    let play_rows: std::collections::BTreeMap<&String, [u32; 5]> =
        by_play.iter().map(|(k, r)| (k, *r)).collect();
    let crossings: [u64; 7] = {
        let now = super::super::crossing::counts();
        std::array::from_fn(|k| now[k] - crossings_before[k])
    };
    let zone_spells = zone_spells(game);
    // What the zones took by pool and the deaths by the pool that ran out (F2; zeros unless routed).
    eprintln!(
        "  zone_pools: {}",
        serde_json::json!({"zone_pool_lost": game.zone_pool_lost, "zone_pool_deaths": game.zone_pool_deaths})
    );
    let sums = serde_json::json!({
        "map": format!("{project}-{per_team}v{per_team}"),
        "seed": seed,
        "kills": [kd[0][0], kd[1][0]],
        "deaths": [kd[0][1], kd[1][1]],
        "kd_by_role": kd_by_role,
        "delivered": game.delivered,
        "points": game.points,
        "taken": game.taken,
        "take_ends": take_ends,
        "stands_given_up": stands_given_up,
        "stands_stale": stands_stale,
        "carriers_killed": carriers_killed,
        "collect_crowd_deaths": collect_crowd_deaths,
        "collect_held_deaths": collect_held_deaths,
        "collect_held_crowd_deaths": collect_held_crowd_deaths,
        "collect_held_dist": collect_held_dist,
        "collect_held_seen": collect_held_seen,
        "collect_crowd_spots": collect_crowd_spots,
        "holder_s": holder_ticks.map(secs),
        "holder_post_s": holder_post_ticks.map(secs),
        "holder_deaths": holder_deaths,
        "holder_thefts": holder_thefts,
        "unheld_s": unheld_ticks.map(secs),
        "play_s": play_s,
        "by_play": play_rows,
        "deaths_by": deaths_by,
        "camper": game.camper.map(|(p, t)| (p, t, game.bodies[p].alive)),
        "camp_ended": game.camp_ended,
        "nudged": game.nudged,
        "raids": raid_sums,
        "stolen": game.stolen,
        "drops": game.drops,
        "zone_deaths": game.zone_deaths,
        "zone_hp": game.zone_hp,
        "zone_spells": zone_spells,
        // Crossings' searches (`crossing.rs`): searched, taken,
        // ring walks, refused, floors expanded, wanted for a long
        // route, stopped on the way.
        "crossings": crossings,
        "zone_takes": zone_takes,
        "zone_spots": zone_spots.len(),
        "carry_mps": if game.carry_ticks > 0 {
            game.carry_m / (game.carry_ticks as f32 * TICK_S)
        } else {
            0.0
        },
        "stand_in": if game.honest { "honest" } else { "old" },
        "owner": owner_sums,
    });
    if let Some(line) = game.scatter_drawn_line() {
        eprintln!("  {line}");
    }
    say_whole(&format!("  sums: {sums}"));
    // The same JSON in a file of its own (logs from before `say_whole` have the line cut by libtest's
    // "has been running for over 60 seconds" when a cell is slow).
    if let Some(dir) = bench_settings().var_os("SRP_BENCH_SUMS_DIR") {
        // `project` is `level_01/day_2`: the slash is a path separator.
        let file = std::path::Path::new(&dir).join(format!("{project}-{per_team}v{per_team}-s{seed}.json").replace('/', "-"));
        std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&file, sums.to_string()))
            .unwrap_or_else(|e| panic!("SRP_BENCH_SUMS_DIR: {}: {e}", file.display()));
    }
}

/// Zone spells (`ZoneSpell`): how many, the health they took in
/// all and at most, how many left the body under 0.6, and how
/// many took each 0.02 of health (the last bin, 0.98 or more).
fn zone_spells(game: &Game) -> serde_json::Value {
    let mut spells = game.zone_spells.clone();
    spells.extend(
        game.bodies
            .iter()
            .filter_map(|b| b.zone_spell.map(|z| z.ended(b))),
    );
    let mut bins = [0u32; 50];
    for [lost, ..] in &spells {
        bins[((lost / 0.02) as usize).min(49)] += 1;
    }
    serde_json::json!({
        "n": spells.len(),
        "lost": spells.iter().map(|s| f64::from(s[0])).sum::<f64>(),
        "worst": spells.iter().map(|s| s[0]).fold(0.0f32, f32::max),
        "under_06": spells.iter().filter(|s| s[1] < 0.6).count(),
        // Of those: begun under 0.7 health, in a fight, either.
        "under_06_low": spells.iter().filter(|s| s[1] < 0.6 && s[2] < 0.7).count(),
        "under_06_fight": spells.iter().filter(|s| s[1] < 0.6 && s[3] > 0.5).count(),
        "under_06_either": spells
            .iter()
            .filter(|s| s[1] < 0.6 && (s[2] < 0.7 || s[3] > 0.5))
            .count(),
        "bins": bins.to_vec(),
        // Stretches by their bot's motives (`Probe::why`,
        // a mask): all, and those that left it under 0.6.
        "why": spells.iter().fold(std::collections::BTreeMap::<String, u32>::new(), |mut m, s| {
            *m.entry((s[4] as u16).to_string()).or_default() += 1;
            m
        }),
        "under_06_why": spells.iter().filter(|s| s[1] < 0.6).fold(
            std::collections::BTreeMap::<String, u32>::new(),
            |mut m, s| {
                *m.entry((s[4] as u16).to_string()).or_default() += 1;
                m
            },
        ),
    })
}

/// The search line, the weapon classes and the decisions' digest, which a refactor's gate compares.
pub(super) fn decisions(m: &mut MatchBench, _: &mut Report) {
    let MatchBench {
        map: MapBench { project, .. },
        per_team, ref bots, ref decisions, ref mut fingerprint,
        by: ByPlay { search_ticks, search_deaths, .. },
        ..
    } = *m;
    eprintln!(
        "  search: {:.0} bot-s at spawners' spots, {search_deaths} deaths in it",
        search_ticks as f64 * f64::from(TICK_MS) / 1000.0
    );
    {
        let c = bots.class_counts();
        eprintln!(
            "  weapon class by data: {} holding, {} differ, {} burst table, {} range floor, {} band",
            c.bots, c.differ, c.burst, c.floor, c.band
        );
    }
    let line = format!("{project} {per_team}v{per_team}: {}", decisions.line());
    say_whole(&format!("  {line}"));
    if let Some(line) = fingerprint.line() {
        say_whole(&format!("  {project} {per_team}v{per_team}: {line}"));
    }
    if let Some(out) = bench_settings().var_os("SRP_DECISIONS_OUT") {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(out)
            .unwrap();
        writeln!(file, "{line}").unwrap();
    }
}
