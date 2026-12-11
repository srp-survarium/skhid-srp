//! The owner counts of each team's shots at its target by the target's distance (the bench's reading of a switch of the
//! bots' aim by side, `lead_flight`): shots and the hits among them, by the shooter's team and the horizontal distance band.
//! Counts only: nothing decides by them.
//!
//! Key of the `owner` object `shot_bands`: `"team<t>"` -> `"<band>"` (`0-10`, `10-20`, `20-40`, `40-65`, `65+` m) ->
//! `shots` (at the shooter's target) and `hits` (the shot hit that target), and for a target crossing the line at 1.5 m/s or more
//! `strafer_shots`, `strafer_hits`, `strafer_lead_sum` (how far ahead of him, in his direction of crossing, the shot line passed his chest
//! at the shot, metres, summed) and `strafer_cross_sum` (his crossing speed, m/s, summed).
//!
//! With a stand-in human (`SRP_BENCH_HUMAN=<place>`), the shots whose target is he are counted again under `"human"`, the same
//! keys (A232: the bots' hit rate by range against the human, not against each other). No such shot: no `"human"` key.
//!
//! [TR3] Rounds a kill per range band (FT3's gate: the same kills for fewer rounds), the `owner` object `rounds_a_kill`:
//! `"team<t>"` (or `"human"`, as above: the rounds at him and his deaths) -> the shooter's weapon class (`Gun::class`) ->
//! `"<band>"` (`0-10`, `10-20`, `20-35`, `35-50`, `50-60`, `60-70`, `70-90`, `90+` m: the live table's, `bands_table.py`) ->
//! `rounds` (shots at the shooter's target, by its distance; a shotgun's round is one shell), `hits` (of them, those that hit
//! that target), `kills` (enemies the shooter killed, by the distance between the two bodies at the kill, as the death
//! record's `range_m`; a grenade's kill counts, as in the live table) and `rounds_a_kill` (rounds over kills; null without a
//! kill).
//!
//! The two sides are not counted alike: `rounds` are only the shots fired with an aimed target alive at the shot (the
//! stand-in's `ShotFact::target`), while `kills` are every enemy kill: a grenade's, and a shot's that had no aimed target or
//! landed on another body than the target. A band can so show kills with no rounds (`0.0 a kill`), and `rounds_a_kill` is
//! not a per-kill cost of aimed fire. Read it as A against B: both arms of a bench count the same way.

use super::*;
use crate::v026g::bots::tests::tallies::shot_offset::ShotClass;

/// The bands' upper bounds, metres.
const EDGES: [f32; 4] = [10.0, 20.0, 40.0, 65.0];
const LABELS: [&str; 5] = ["0-10", "10-20", "20-40", "40-65", "65+"];

/// The rows: team 0's shots, team 1's, and those at the stand-in human (either team's; the shooters are his enemies).
const ROWS: usize = 3;
const HUMAN_ROW: usize = 2;

#[derive(Default)]
pub(super) struct ShotBands {
    /// By row, by band: shots, hits.
    bands: [[[u32; 2]; 5]; ROWS],
    /// By row, by band, for a target crossing at [`STRAFER_MPS`] or more: shots, hits, the lead's sum, the crossing speed's sum.
    strafers: [[[f64; 4]; 5]; ROWS],
    /// By row, by band, for every shot at its target with a line: shots, the vertical offset's sum (m, up positive), the lateral
    /// offset's absolute sum (m).
    offsets: [[[f64; 3]; 5]; ROWS],
    /// By row, by band, for every shot at its target with a line: how far across the line passed (|lateral| up to 0.25, 0.5, 1, over 1 m),
    /// how high against the chest (under -0.45, -0.45 to 0, 0 to 0.45, over 0.45 m), and the shots whose line passed within 0.25 m across and
    /// -0.45..0.45 m high of the chest ("on him") with the hits among them.
    spread: [[Spread; 5]; ROWS],
    /// The stand-in human's place (`SRP_BENCH_HUMAN`), read at the first tick.
    human: Option<Option<Place>>,
    /// [TR3] By row and the shooter's weapon class, by band ([`KILL_LABELS`]): rounds, hits, kills.
    kills: BTreeMap<(usize, ShotClass), [KillCell; 8]>,
    /// [TR3] The run's kills counted so far.
    kills_seen: usize,
}

#[derive(Clone, Copy, Default)]
struct Spread {
    lateral: [u32; 4],
    vertical: [u32; 4],
    on_him: [u32; 2],
}

/// A target crossing the line of fire at this speed or more is a strafer, m/s.
const STRAFER_MPS: f32 = 1.5;

/// [TR3] The rounds-a-kill bands' upper bounds, metres, and their labels (the live table's fine bands).
const KILL_EDGES: [f32; 7] = [10.0, 20.0, 35.0, 50.0, 60.0, 70.0, 90.0];
const KILL_LABELS: [&str; 8] = ["0-10", "10-20", "20-35", "35-50", "50-60", "60-70", "70-90", "90+"];

/// [TR3] One rounds-a-kill cell: rounds, hits, kills.
type KillCell = [u32; 3];

impl Topic for ShotBands {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    /// The shots the stand-in fired this tick, and the kills since the last tick.
    fn begin(&mut self, run: &Run, game: &mut Game) {
        let human = *self
            .human
            .get_or_insert_with(|| crate::v026g::bots::tests::bench_settings().var("SRP_BENCH_HUMAN").ok().and_then(|p| p.parse().ok()));
        // [TR3] Each enemy killed, by the killer's team (and the human's row for his death), class and the bodies' distance.
        for &(_, killer, victim) in run.kills.get(self.kills_seen..).unwrap_or_default() {
            let (Some(k), Some(v)) = (game.bodies.get(killer), game.bodies.get(victim)) else {
                continue;
            };
            if killer == victim || k.team == v.team {
                continue;
            }
            let rows = [Some(usize::from(k.team).min(1)), (Some(victim) == human).then_some(HUMAN_ROW)];
            for row in rows.into_iter().flatten() {
                self.kill_cell(row, ShotClass::of(k.gun.class()), (k.feet - v.feet).length())[2] += 1;
            }
        }
        self.kills_seen = run.kills.len();
        for fact in &game.shot_facts {
            if let Some((target, distance, _)) = fact.target {
                let team = usize::from(game.bodies[fact.shooter].team).min(1);
                let rows = [Some(team), (Some(target) == human).then_some(HUMAN_ROW)];
                let class = ShotClass::of(game.bodies[fact.shooter].gun.class());
                for row in rows.into_iter().flatten() {
                    self.shot(row, distance, fact.hit == Some(target));
                    let cell = self.kill_cell(row, class, distance);
                    cell[0] += 1;
                    cell[1] += u32::from(fact.hit == Some(target));
                    if let Some(line) = fact.offset.and_then(|o| o.line) {
                        let at = EDGES.iter().position(|&edge| distance < edge).unwrap_or(EDGES.len());
                        let cell = &mut self.offsets[row][at];
                        cell[0] += 1.0;
                        cell[1] += f64::from(line.vertical);
                        cell[2] += f64::from(line.lateral.abs());
                        let spread = &mut self.spread[row][at];
                        let across = line.lateral.abs();
                        spread.lateral[[0.25, 0.5, 1.0].iter().position(|&edge| across <= edge).unwrap_or(3)] += 1;
                        spread.vertical[[-0.45, 0.0, 0.45].iter().position(|&edge| line.vertical < edge).unwrap_or(3)] += 1;
                        if across <= 0.25 && (-0.45..=0.45).contains(&line.vertical) {
                            spread.on_him[0] += 1;
                            spread.on_him[1] += u32::from(fact.hit == Some(target));
                        }
                    }
                    // How the target crossed the line (to the shooter's right positive) and how far ahead of him the shot passed.
                    if let (Some(t), Some(s), Some(line)) =
                        (game.bodies.get(target), game.bodies.get(fact.shooter), fact.offset.and_then(|o| o.line))
                    {
                        let velocity = t.step_vec * (1.0 / TICK_S);
                        let to = Vec3::new(t.feet.x - s.feet.x, 0.0, t.feet.z - s.feet.z);
                        let length = to.length();
                        if length > 1e-3 {
                            let cross = (velocity.x * to.z - velocity.z * to.x) / length;
                            if cross.abs() >= STRAFER_MPS {
                                self.strafer(row, distance, fact.hit == Some(target), line.lateral * cross.signum(), cross.abs());
                            }
                        }
                    }
                }
            }
        }
    }

    fn parts(&mut self, _run: &Run, _game: &Game, _scale: &Scale, _shared: &Shared) -> Vec<(&'static str, Part)> {
        let rounds_a_kill = self.rounds_a_kill_part();
        if self.bands.iter().flatten().all(|cell| cell[0] == 0) {
            return rounds_a_kill.into_iter().collect();
        }
        let mut json = serde_json::Map::new();
        let mut text = Vec::new();
        for (team, bands) in self.bands.iter().enumerate() {
            // The human's row only when shots were at him: the teams' rows are what they were.
            if team == HUMAN_ROW && bands.iter().all(|cell| cell[0] == 0) {
                continue;
            }
            let mut out = serde_json::Map::new();
            let mut line = if team == HUMAN_ROW { "at the stand-in human:".to_string() } else { format!("team {team}:") };
            for (label, cell) in LABELS.iter().zip(bands) {
                let at = LABELS.iter().position(|l| l == label).unwrap_or(0);
                let (strafer, offset) = (self.strafers[team][at], self.offsets[team][at]);
                out.insert(
                    (*label).to_string(),
                    serde_json::json!({
                        "shots": cell[0], "hits": cell[1],
                        "lateral_bins": self.spread[team][at].lateral, "vertical_bins": self.spread[team][at].vertical,
                        "on_him_shots": self.spread[team][at].on_him[0], "on_him_hits": self.spread[team][at].on_him[1],
                        "line_shots": offset[0], "line_vertical_sum": offset[1], "line_lateral_abs_sum": offset[2],
                        "strafer_shots": strafer[0], "strafer_hits": strafer[1],
                        "strafer_lead_sum": strafer[2], "strafer_cross_sum": strafer[3],
                    }),
                );
                if cell[0] > 0 {
                    line += &format!(" {label} {}/{} {:.1} %", cell[1], cell[0], 100.0 * f64::from(cell[1]) / f64::from(cell[0]));
                }
                let sp = self.spread[team][at];
                if sp.on_him[0] > 0 {
                    line += &format!(
                        " [across <=.25/.5/1/>1: {}/{}/{}/{}; high <-.45/<0/<.45/>=.45: {}/{}/{}/{}; on him {} hit {:.1} %]",
                        sp.lateral[0], sp.lateral[1], sp.lateral[2], sp.lateral[3],
                        sp.vertical[0], sp.vertical[1], sp.vertical[2], sp.vertical[3],
                        sp.on_him[0], 100.0 * f64::from(sp.on_him[1]) / f64::from(sp.on_him[0])
                    );
                }
                if offset[0] > 0.0 {
                    line += &format!(" [line {:+.2} m up, {:.2} m across]", offset[1] / offset[0], offset[2] / offset[0]);
                }
                if strafer[0] > 0.0 {
                    line += &format!(
                        " [strafers {:.0}, {:.1} % hit, lead {:+.2} m at {:.1} m/s]",
                        strafer[0],
                        100.0 * strafer[1] / strafer[0],
                        strafer[2] / strafer[0],
                        strafer[3] / strafer[0]
                    );
                }
            }
            let key = if team == HUMAN_ROW { "human".to_string() } else { format!("team{team}") };
            json.insert(key, serde_json::Value::Object(out));
            text.push(line);
        }
        let shot_bands = (
            "shot_bands",
            Part::new(serde_json::json!({ "shot_bands": json }), format!("shot bands (hits/shots by the shooter's team): {}", text.join(" | "))),
        );
        std::iter::once(shot_bands).chain(rounds_a_kill).collect()
    }
}

impl ShotBands {
    /// [TR3] The rounds-a-kill cell of `row`, `class` and the band of `distance` m.
    fn kill_cell(&mut self, row: usize, class: ShotClass, distance: f32) -> &mut KillCell {
        let at = KILL_EDGES.iter().position(|&edge| distance < edge).unwrap_or(KILL_EDGES.len());
        &mut self.kills.entry((row, class)).or_default()[at]
    }

    /// [TR3] The rounds-a-kill part: one line a row and class, its bands with rounds, hits or kills; none with no count.
    fn rounds_a_kill_part(&self) -> Option<(&'static str, Part)> {
        let mut json = serde_json::Map::new();
        let mut text = Vec::new();
        for (&(row, class), cells) in self.kills.iter().filter(|(_, cells)| cells.iter().any(|cell| cell.iter().any(|&n| n > 0))) {
            let key = if row == HUMAN_ROW { "human".to_string() } else { format!("team{row}") };
            let mut line = format!("{} {}:", if row == HUMAN_ROW { "at the stand-in human".to_string() } else { format!("team {row}") }, class.label());
            let mut bands = serde_json::Map::new();
            for (label, &[rounds, hits, kills]) in KILL_LABELS.iter().zip(cells) {
                let per_kill = (kills > 0).then(|| (10.0 * f64::from(rounds) / f64::from(kills)).round() / 10.0);
                bands.insert(
                    (*label).to_string(),
                    serde_json::json!({ "rounds": rounds, "hits": hits, "kills": kills, "rounds_a_kill": per_kill }),
                );
                if rounds > 0 || kills > 0 {
                    line += &format!(" {label} {rounds}/{hits}/{kills}");
                    if let Some(per_kill) = per_kill {
                        line += &format!(" ({per_kill:.1} a kill)");
                    }
                }
            }
            let team = json.entry(key).or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
            if let serde_json::Value::Object(team) = team {
                team.insert(class.label().to_string(), serde_json::Value::Object(bands));
            }
            text.push(line);
        }
        (!text.is_empty()).then(|| {
            (
                "rounds_a_kill",
                Part::new(
                    serde_json::json!({ "rounds_a_kill": json }),
                    format!("rounds a kill by the shooter's team, class and range band (rounds/hits/kills): {}", text.join(" | ")),
                ),
            )
        })
    }

    fn strafer(&mut self, team: usize, distance: f32, hit: bool, lead: f32, cross: f32) {
        let at = EDGES.iter().position(|&edge| distance < edge).unwrap_or(EDGES.len());
        let cell = &mut self.strafers[team][at];
        cell[0] += 1.0;
        cell[1] += f64::from(u8::from(hit));
        cell[2] += f64::from(lead);
        cell[3] += f64::from(cross);
    }

    fn shot(&mut self, team: usize, distance: f32, hit: bool) {
        let at = EDGES.iter().position(|&edge| distance < edge).unwrap_or(EDGES.len());
        let cell = &mut self.bands[team][at];
        cell[0] += 1;
        cell[1] += u32::from(hit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shot_goes_to_its_teams_band_of_distance() {
        let mut bands = ShotBands::default();
        bands.shot(0, 5.0, true);
        bands.shot(0, 40.0, false);
        bands.shot(1, 40.0, true);
        bands.shot(1, 120.0, false);
        assert_eq!(bands.bands[0][0], [1, 1]);
        assert_eq!(bands.bands[0][3], [1, 0]);
        assert_eq!(bands.bands[1][3], [1, 1]);
        assert_eq!(bands.bands[1][4], [1, 0]);
    }

    /// The human's row has its own shots and stays out of the output while it has none.
    #[test]
    fn the_shots_at_the_stand_in_human_have_a_row_of_their_own() {
        let mut bands = ShotBands::default();
        bands.shot(1, 45.0, false);
        bands.shot(HUMAN_ROW, 45.0, true);
        assert_eq!(bands.bands[HUMAN_ROW][3], [1, 1]);
        assert_eq!(bands.bands[0], [[0, 0]; 5]);
        let mut none = ShotBands::default();
        none.shot(0, 45.0, true);
        assert!(none.bands[HUMAN_ROW].iter().all(|cell| cell[0] == 0));
    }

    /// [TR3] Rounds, hits and kills go to their row, class and band (the live table's bands: 50-60 and 90+ apart), and a
    /// band's rounds a kill is its rounds over its kills, none without a kill.
    #[test]
    fn rounds_a_kill_are_counted_per_team_class_and_band() {
        let mut bands = ShotBands::default();
        for _ in 0..12 {
            bands.kill_cell(0, ShotClass::Rifle, 55.0)[0] += 1;
        }
        bands.kill_cell(0, ShotClass::Rifle, 55.0)[1] += 3;
        bands.kill_cell(0, ShotClass::Rifle, 59.9)[2] += 2;
        bands.kill_cell(0, ShotClass::Rifle, 95.0)[0] += 4;
        bands.kill_cell(1, ShotClass::Smg, 5.0)[2] += 1;
        assert_eq!(bands.kills[&(0, ShotClass::Rifle)][4], [12, 3, 2]);
        assert_eq!(bands.kills[&(0, ShotClass::Rifle)][7], [4, 0, 0]);
        let (name, part) = bands.rounds_a_kill_part().expect("counts make a part");
        assert_eq!(name, "rounds_a_kill");
        let rifle = &part.json["rounds_a_kill"]["team0"]["rifle"];
        assert_eq!(rifle["50-60"]["rounds_a_kill"], 6.0);
        assert_eq!(rifle["90+"]["rounds_a_kill"], serde_json::Value::Null);
        assert_eq!(part.json["rounds_a_kill"]["team1"]["smg"]["0-10"]["kills"], 1);
        assert!(part.text.contains("team 0 rifle: 50-60 12/3/2 (6.0 a kill) 90+ 4/0/0 | team 1 smg: 0-10 0/0/1"), "{}", part.text);
        assert!(ShotBands::default().rounds_a_kill_part().is_none());
    }
}
