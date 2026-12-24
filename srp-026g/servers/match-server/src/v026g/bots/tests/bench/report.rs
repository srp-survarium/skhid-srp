//! The match's report on stderr, which the bench's readers parse: its stages, in the order of their lines.

use super::*;

/// What the report's stages hand on.
pub(super) struct Report {
    /// The bots' rays of the match, counted before the report.
    pub(super) rays: u64,
    /// A side's raids: [runs, bot-s, came within 5 m, stole, died].
    pub(super) raid_sums: [[f32; 5]; 2],
    /// The owner tally's part of the sums line.
    pub(super) owner_sums: serde_json::Value,
    /// The polls' whole time, s.
    pub(super) total: f64,
}

/// A stage of the report.
type Stage = fn(&mut MatchBench<'_>, &mut Report);

/// The stages of the report, in the order of their lines.
const REPORT: &[Stage] = &[
    super::report_searches::searches,
    super::report_searches::search_cpu,
    super::report_plays::why,
    super::report_plays::stood_and_took,
    super::report_plays::stolen,
    super::report_plays::no_way,
    super::report_plays::by_team_and_play,
    super::report_plays::raids,
    super::report_fights::fights,
    super::report_fights::routes,
    super::report_fights::owner_counts,
    super::report_fights::logged_at_the_end,
    super::report_traps::habit,
    super::report_traps::placing_deaths,
    super::report_traps::stand_in_traps,
    super::report_people::team_and_floors,
    super::report_people::threat_and_perch,
    super::report_people::stand_in_people,
    super::report_people::carriers,
    super::report_sums::sums,
    super::report_sums::decisions,
    super::report_cost::memory,
    super::report_cost::polls,
    super::report_cost::thread_cpu_parts,
    super::report_so_far::bodies,
    super::report_so_far::presses,
    super::report_so_far::guards,
    super::report_hunt::hunt_story,
    super::report_sums::lone_sums,
];

pub(super) fn report(m: &mut MatchBench) {
    let MatchBench { ref game, before: Before { rays_before, .. }, .. } = *m;
    let rays = super::super::aimpoint::rays_cast() - rays_before - game.metric_rays;
    let mut r = Report { rays, raid_sums: [[0f32; 5]; 2], owner_sums: serde_json::Value::Null, total: 0.0 };
    for stage in REPORT {
        stage(m, &mut r);
    }
}
