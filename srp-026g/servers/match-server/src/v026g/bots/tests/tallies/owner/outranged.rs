//! The owner counts of the outranged rule (play 11's matchup, `Reflex::outranged_stats`) and of the sniper fights it belongs
//! to, by team: the sightings of a sniper beyond the weapon's band, those with him facing the bot, the thinks it stood in the
//! open in them; [FT1] the thinks outranged by a fact (`OutrangedFact`: he hit it, or kills from his spot
//! from beyond its range), by the fact and by his weapon kind, the breaks of sight begun for it, those that found no spot,
//! the peeks back dropped and the thinks an objective actor kept its way instead. And what the snipers did: the kills by a sniper
//! (the killer's weapon class when he killed), the deaths to one, and of those the ones within [`AFTER_MS`] of a sighting
//! (the bot had been outranged just before), and the deaths to the stand-in camper, of them those within [`AT_OBJECTIVE_M`]
//! of an objective; [FT1] the deaths from [`FAR_M`] or farther, of them those with no trigger held in the victim's last
//! [`FIRED_BACK_MS`] (the live perch's case: 7 of its 14 far kills). The sensed snipers' spots (`ThreatSpots::sniper_stats`, #836 and #25b's area memory) and the objective
//! ways weighed by them (`threat::sniper_way_tally`). What it cost or gave is read from the pair's score; nothing here decides.

use super::*;
use crate::v026g::bots::reflex::OutrangedStats;
use crate::v026g::bots::side::{Side, column};
use crate::v026g::bots::tests::Lying;
use crate::v026g::bots::threat::SniperLaneStats;

/// A death this soon after a sighting of the rule's case counts as after it, ms.
const AFTER_MS: u32 = 10_000;
/// [FT1] A death from this far or farther is a far death, m (the live perch's 14 of 18 kills were at 57-88 m).
const FAR_M: f32 = 50.0;
/// [FT1] A victim that held its trigger within this before its death fired back, ms (the live check's 2 s).
const FIRED_BACK_MS: u32 = 2_000;
/// Sightings this far apart are two episodes, ms.
const EPISODE_MS: u32 = 3_000;
/// A death to the stand-in camper this near an objective counts as at it, m (#25b's gate: a lying or carried battery, or a
/// container): the victims of a known camper were mostly on objective plays (`DESIGN-25-remembered-sniper.md`).
const AT_OBJECTIVE_M: f32 = 25.0;

#[derive(Clone, Copy, Debug, Default)]
struct Deaths {
    /// All deaths of the team's bots.
    all: u32,
    /// Deaths with a sighting of the rule's case within [`AFTER_MS`], by any killer.
    after_sighting: u32,
    /// Deaths to a sniper (the killer held a marksman or bolt rifle).
    to_sniper: u32,
    /// The same, within [`AFTER_MS`] of a sighting.
    to_sniper_after_sighting: u32,
    /// Kills by the team's snipers.
    sniper_kills: u32,
    /// Sighting episodes.
    episodes: u32,
    /// Deaths to the stand-in camper (`SRP_BENCH_CAMPER`), and of them within [`AT_OBJECTIVE_M`] of an objective.
    to_camper: u32,
    to_camper_at_objective: u32,
    /// [FT1] Deaths from [`FAR_M`] or farther, and of them those with no trigger held in the victim's last [`FIRED_BACK_MS`].
    far: u32,
    far_no_shot_back: u32,
    /// Where the deaths happened (#25b's cost): by killer, [`Killer`], the deaths, those with a detour round the covered
    /// regions taken within [`DETOUR_MS`] before, and those standing in the covered regions (`Bot::threat`, what the routes
    /// keep out of), as of the victim's last living tick.
    context: [DeathContext; 3],
    /// Routes round the covered regions taken (`threat::rounded`, one a poll that keeps one: a long detour counts each
    /// poll that chose it again), and the metres they added to the ways they replaced.
    detours: u32,
    detour_m: f64,
}

/// A detour this soon before a death counts as on one, ms.
const DETOUR_MS: u32 = 10_000;

/// Who killed: the stand-in camper, another sniper (marksman or bolt rifle), anyone else.
#[derive(Clone, Copy)]
enum Killer {
    Camper,
    Sniper,
    Other,
}

impl Killer {
    const ALL: [Killer; 3] = [Killer::Camper, Killer::Sniper, Killer::Other];

    fn name(self) -> &'static str {
        match self {
            Killer::Camper => "camper",
            Killer::Sniper => "sniper",
            Killer::Other => "other",
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct DeathContext {
    deaths: u32,
    detoured: u32,
    covered: u32,
    /// Detoured, and standing in the regions the team's held kill spots cover (an enemy's held line; the same in both arms
    /// of a bench: a remembered sniper's lanes are not in them).
    detoured_in_kill_lines: u32,
    /// Not detoured, in those regions.
    other_in_kill_lines: u32,
    /// On a detour's walk: its route still the one the detour gave, or left less than [`DETOUR_MS`] before.
    detour_walk: u32,
}

/// A living bot's place in the threat picture, read each tick (the last one before a death is the death's).
#[derive(Clone, Copy, Default)]
struct Living {
    detoured: bool,
    covered: bool,
    /// In the regions the team's held kill spots cover (not the sensed snipers').
    kill_lines: bool,
    /// The bot's last detour seen and the metres added so far ([`crate::v026g::bots::threat::rounded_at`]).
    last_round: Option<(u32, f32)>,
    /// The detour's walk: [`Walk`].
    walk: Walk,
}

/// A bot's detour walk, by its route's birth (`Bot::route_born`): the detour's route is born at its stamp's tick
/// (`threat::rounded` and `Bot::set_route` take the poll's time).
#[derive(Clone, Copy, Default)]
enum Walk {
    #[default]
    None,
    /// Walking the route born at the detour's stamp.
    On { born: u32 },
    /// Left it at this tick.
    Left { at: u32 },
}

impl Walk {
    /// The walk after a tick: a new detour stamped at `taken`, the bot's route's birth now.
    fn next(self, taken: Option<u32>, born: u32, tick: u32) -> Self {
        if let Some(stamp) = taken {
            return Walk::On { born: stamp };
        }
        match self {
            Walk::On { born: b } if born != b => Walk::Left { at: tick },
            Walk::Left { at } if tick.saturating_sub(at) > DETOUR_MS => Walk::None,
            w => w,
        }
    }

    fn walking(self) -> bool {
        matches!(self, Walk::On { .. } | Walk::Left { .. })
    }
}

#[derive(Default)]
pub(super) struct OutrangedCounts {
    /// By team: the lives that ended.
    banked: [OutrangedStats; 2],
    /// By place: the team and the counts of the life under way.
    now: Vec<Option<(usize, OutrangedStats)>>,
    /// By place: the tick of the last sighting.
    last_sighting: Vec<Option<u32>>,
    /// [FT1] By place: the last tick its body held the trigger alive.
    last_fire: Vec<Option<u32>>,
    deaths: [Deaths; 2],
    kills_seen: usize,
    last_kill: Option<(u32, Place, Place)>,
    /// By team: what the sensed snipers' spots did (`ThreatSpots::sniper_stats`).
    lanes: [SniperLaneStats; 2],
    /// The objective ways weighed by them (`threat::sniper_way_tally`): the thread's counts when this match began, and
    /// the match's since, by team [weighed, scored down, metres].
    ways_from: Option<[[u64; 3]; 2]>,
    ways: [[u64; 3]; 2],
    /// By place: [`Living`] as of the last tick the body was alive.
    living: Vec<Living>,
    /// The detours' paths (`threat::detour_path_tally`): the thread's counts when this match began, and the match's since.
    paths_from: Option<[[f64; 5]; 2]>,
    paths: [[f64; 5]; 2],
}

impl Topic for OutrangedCounts {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn read(&mut self, place: Place, bot: Option<&Bot>, tick: u32) {
        if self.now.len() <= place {
            self.now.resize(place + 1, None);
            self.last_sighting.resize(place + 1, None);
        }
        let Some(bot) = bot else {
            return;
        };
        let (team, stats) = (column(bot.side), bot.reflex.outranged_stats());
        // A reflex younger than the last reading is a new life: the last one is banked.
        let mut before = self.now[place].map(|(_, s)| s).unwrap_or_default();
        if let Some((last_team, last)) = self.now[place]
            && stats.total() < last.total()
        {
            self.banked[last_team].add(&last);
            before = OutrangedStats::default();
        }
        if stats.sightings > before.sightings {
            if self.last_sighting[place].is_none_or(|at| tick > at + EPISODE_MS) {
                self.deaths[team].episodes += 1;
            }
            self.last_sighting[place] = Some(tick);
        }
        self.now[place] = Some((team, stats));
    }

    fn bots(&mut self, bots: &Bots, game: &Game) {
        if self.living.len() < game.bodies.len() {
            self.living.resize(game.bodies.len(), Living::default());
        }
        if self.last_fire.len() < game.bodies.len() {
            self.last_fire.resize(game.bodies.len(), None);
        }
        for (place, body) in game.bodies.iter().enumerate() {
            if body.alive && body.keys & crate::v026g::drive::key::FIRE != 0 {
                self.last_fire[place] = Some(game.tick);
            }
        }
        let now = crate::v026g::bots::threat::detour_path_tally::counted();
        let from = *self.paths_from.get_or_insert(now);
        for (t, team) in self.paths.iter_mut().enumerate() {
            for (k, n) in team.iter_mut().enumerate() {
                *n = now[t][k] - from[t][k];
            }
        }
        use crate::v026g::bots::threat::{KeptOut, rounded_at, rounded_within};
        let grid = &game.world.grid;
        // By side, the regions its held kill spots cover, sorted.
        let kill_lines: Vec<(Side, Vec<u32>)> = bots
            .sides
            .iter()
            .map(|state| {
                let mut r = state.features.threat.spots.covered_regions_kept(game.tick, KeptOut::KillsOnly);
                r.sort_unstable();
                r.dedup();
                (state.side(), r)
            })
            .collect();
        let regions = bots.tactics().map(|t| t.regions());
        for (place, body) in game.bodies.iter().enumerate() {
            let Some(bot) = bots.bots.get(place).and_then(Option::as_ref) else {
                continue;
            };
            let team = column(bot.side);
            let round = rounded_at(place);
            let mut taken = None;
            if let Some((at, m)) = round {
                let (last_at, last_m) = self.living[place].last_round.map_or((None, 0.0), |(t, m)| (Some(t), m));
                if last_at != Some(at) {
                    self.deaths[team].detours += 1;
                    taken = Some(at);
                }
                // A new match clears the sums: a smaller one starts again.
                let added = if m >= last_m { m - last_m } else { m };
                self.deaths[team].detour_m += f64::from(added);
            }
            self.living[place].last_round = round;
            self.living[place].walk = self.living[place].walk.next(taken, bot.routing.route_born, game.tick);
            if body.health <= 0.0 {
                continue;
            }
            let living = &mut self.living[place];
            living.detoured = rounded_within(place, game.tick, DETOUR_MS);
            living.covered = bot.dangers.threat.exposed_at(grid, body.feet);
            living.kill_lines = regions.is_some_and(|map| {
                let own = kill_lines.iter().find(|(side, _)| *side == bot.side);
                grid.locate(body.feet, 1.5).is_some_and(|n| own.is_some_and(|(_, lines)| lines.binary_search(&map.of(n)).is_ok()))
            });
        }
        self.lanes = bots.sides.by_crew(
            bots.sides.iter().map(|state| (state.side(), state.features.threat.spots.sniper_stats())),
            |sum: &mut SniperLaneStats, own| add_lanes(sum, &own),
        );
        let now = crate::v026g::bots::threat::sniper_way_tally::counted();
        let from = *self.ways_from.get_or_insert(now);
        for (t, team) in self.ways.iter_mut().enumerate() {
            for (k, n) in team.iter_mut().enumerate() {
                *n = now[t][k] - from[t][k];
            }
        }
    }

    fn end(&mut self, run: &Run, game: &mut Game, _sight: &mapdata::RayTree, _rays: &mut u64) {
        if self.kills_seen > 0 && game.kill_log.get(self.kills_seen - 1) != self.last_kill.as_ref() {
            self.kills_seen = 0;
        }
        let new: Vec<_> = game.kill_log[self.kills_seen.min(game.kill_log.len())..].to_vec();
        self.kills_seen = game.kill_log.len();
        self.last_kill = game.kill_log.last().copied();
        for (t, killer, victim) in new {
            let (Some(k), Some(v)) = (game.bodies.get(killer), game.bodies.get(victim)) else {
                continue;
            };
            let sniper = matches!(k.gun.class(), "marksman" | "bolt");
            let after = self
                .last_sighting
                .get(victim)
                .copied()
                .flatten()
                .is_some_and(|at| t >= at && t - at <= AFTER_MS);
            let (kt, vt) = (k.crew.index(), v.crew.index());
            self.deaths[vt].all += 1;
            if (k.feet - v.feet).length() >= FAR_M {
                let last_fire = self.last_fire.get(victim).copied().flatten();
                let fired = last_fire.is_some_and(|at| t.saturating_sub(at) <= FIRED_BACK_MS);
                self.deaths[vt].far += 1;
                self.deaths[vt].far_no_shot_back += u32::from(!fired);
            }
            // The stand-in (`Run::camper`, `SRP_BENCH_CAMPER`); `Game::camper` is a body camping a container.
            if run.camper == Some(killer) {
                let objective = game
                    .batteries
                    .iter()
                    .filter_map(|lying| match *lying {
                        Lying::Free(at, _) => Some(at),
                        Lying::Carried(carrier) => game.bodies.get(carrier).map(|b| b.feet),
                        Lying::Home(_) => None,
                    })
                    .chain(game.containers.iter().map(|&(_, at)| at))
                    .any(|at| at.distance_xz(v.feet) <= AT_OBJECTIVE_M);
                self.deaths[vt].to_camper += 1;
                self.deaths[vt].to_camper_at_objective += u32::from(objective);
            }
            let by = if run.camper == Some(killer) {
                Killer::Camper
            } else if sniper {
                Killer::Sniper
            } else {
                Killer::Other
            };
            let living = self.living.get(victim).copied().unwrap_or_default();
            let c = &mut self.deaths[vt].context[by as usize];
            c.deaths += 1;
            c.detoured += u32::from(living.detoured);
            c.covered += u32::from(living.covered);
            c.detour_walk += u32::from(living.walk.walking());
            if living.kill_lines {
                if living.detoured {
                    c.detoured_in_kill_lines += 1;
                } else {
                    c.other_in_kill_lines += 1;
                }
            }
            self.deaths[vt].after_sighting += u32::from(after);
            if sniper {
                self.deaths[kt].sniper_kills += 1;
                self.deaths[vt].to_sniper += 1;
                self.deaths[vt].to_sniper_after_sighting += u32::from(after);
            }
        }
    }

    fn parts(&mut self, _run: &Run, _game: &Game, _scale: &Scale, _shared: &Shared) -> Vec<(&'static str, Part)> {
        vec![("outranged", self.part())]
    }
}

/// The sniper spots of one more side of a crew.
fn add_lanes(sum: &mut SniperLaneStats, own: &SniperLaneStats) {
    let SniperLaneStats { made, moved, casts, regions, held_ticks, made_by, held_by_age, unfair } = *own;
    for (into, n) in [
        (&mut sum.made, made), (&mut sum.moved, moved), (&mut sum.casts, casts), (&mut sum.regions, regions),
        (&mut sum.held_ticks, held_ticks), (&mut sum.unfair, unfair),
    ] {
        *into += n;
    }
    sum.made_by.iter_mut().zip(made_by).for_each(|(into, n)| *into += n);
    sum.held_by_age.iter_mut().zip(held_by_age).for_each(|(into, n)| *into += n);
}

impl OutrangedCounts {
    fn totals(&self) -> [OutrangedStats; 2] {
        let mut all = self.banked;
        for &(team, stats) in self.now.iter().flatten() {
            all[team].add(&stats);
        }
        all
    }

    fn part(&self) -> Part {
        let all = self.totals();
        let d = &self.deaths;
        let one = |s: &OutrangedStats, d: &Deaths, l: &crate::v026g::bots::threat::SniperLaneStats, w: &[u64; 3], p: &[f64; 5]| {
            let mut v = serde_json::json!({
                "lane_spots": l.made,
                "lane_made_by_seen_heard_told": l.made_by,
                "lane_held_ticks_within_past_15s": l.held_by_age,
                "lane_unfair": l.unfair,
                "ways_weighed": w[0],
                "ways_scored_down": w[1],
                "ways_m": w[2],
                "lane_moved": l.moved,
                "lane_casts": l.casts,
                "lane_regions": l.regions,
                "lane_held_ticks": l.held_ticks,
                "sightings": s.sightings,
                "facing": s.facing,
                "exposed": s.exposed,
                "hides": s.hides,
                "no_hide": s.no_hide,
                "peeks_dropped": s.peeks_dropped,
                "task_kept": s.task_kept,
                "episodes": d.episodes,
                "deaths": d.all,
                "deaths_after_sighting": d.after_sighting,
                "deaths_to_sniper": d.to_sniper,
                "deaths_to_sniper_after_sighting": d.to_sniper_after_sighting,
                "sniper_kills": d.sniper_kills,
                "deaths_to_camper": d.to_camper,
                "deaths_to_camper_at_objective": d.to_camper_at_objective,
                "deaths_far": d.far,
                "deaths_far_no_shot_back": d.far_no_shot_back,
            });
            if let Some(map) = v.as_object_mut() {
                map.insert("by_fact_hit_me".to_owned(), s.by_fact[0].into());
                map.insert("by_fact_killed_from_there".to_owned(), s.by_fact[1].into());
                for (name, n) in OutrangedStats::KINDS.iter().zip(s.by_kind) {
                    map.insert(format!("by_fact_enemy_{name}"), n.into());
                }
                // [FT1] The hits from beyond the trigger's range, by his weapon kind: OutrangedStats::HITS, and what the
                // counted ones took (thousandths: the pain, the body pool).
                for (k, name) in OutrangedStats::KINDS.iter().enumerate() {
                    map.insert(format!("hits_{name}"), serde_json::json!(s.hits[k]));
                    map.insert(format!("hits_took_milli_{name}"), serde_json::json!(s.hits_took_milli[k]));
                }
                map.insert("detour_polls".to_owned(), d.detours.into());
                map.insert("detour_added_m".to_owned(), (d.detour_m.round() as u64).into());
                for (k, name) in ["detour_paths", "detour_plain_m", "detour_path_m", "detour_plain_near_known_m", "detour_path_near_known_m"].iter().enumerate() {
                    map.insert((*name).to_owned(), (p[k].round() as u64).into());
                }
                for by in Killer::ALL {
                    let c = d.context[by as usize];
                    map.insert(format!("deaths_by_{}", by.name()), c.deaths.into());
                    map.insert(format!("deaths_by_{}_detoured_10s", by.name()), c.detoured.into());
                    map.insert(format!("deaths_by_{}_in_covered", by.name()), c.covered.into());
                    map.insert(format!("deaths_by_{}_detoured_in_kill_lines", by.name()), c.detoured_in_kill_lines.into());
                    map.insert(format!("deaths_by_{}_undetoured_in_kill_lines", by.name()), c.other_in_kill_lines.into());
                    map.insert(format!("deaths_by_{}_on_detour_walk", by.name()), c.detour_walk.into());
                }
            }
            v
        };
        let json = serde_json::json!({
            "outranged_sightings": all[0].sightings + all[1].sightings,
            "outranged_hides": all[0].hides + all[1].hides,
            "outranged": { "by_team": { "0": one(&all[0], &d[0], &self.lanes[0], &self.ways[0], &self.paths[0]), "1": one(&all[1], &d[1], &self.lanes[1], &self.ways[1], &self.paths[1]) } },
        });
        let by_kind: Vec<String> = OutrangedStats::KINDS
            .iter()
            .enumerate()
            .map(|(k, name)| format!("{name} {}", all[0].by_kind[k] + all[1].by_kind[k]))
            .collect();
        let text = format!(
            "owner-test outranged: a sniper seen beyond the weapon's band {} ticks in {} episodes (ticks facing it {}, in the open {}); outranged by a fact [hit me, killed from there] {:?} thinks, by his weapon [{}], breaks of sight begun {} (no spot or duel {}, peeks back dropped {}), an objective actor kept its way {} thinks; deaths from 50 m or more {} of which with no shot back in 2 s {}; kills by snipers {} (team 0 {} / team 1 {}), deaths to a sniper {} of which within 10 s of a sighting {}; sniper spots made by [seen, heard, told] {:?}, held ticks [within 15 s of a sense, past it] {:?}, objective ways weighed {} of which scored down {} ({} m in his lanes); deaths to the stand-in camper {} of which within 25 m of an objective {}; FAIR (0) moved by a sense older than 15 s {}",
            all[0].sightings + all[1].sightings,
            d[0].episodes + d[1].episodes,
            all[0].facing + all[1].facing,
            all[0].exposed + all[1].exposed,
            [0, 1].map(|k| all[0].by_fact[k] + all[1].by_fact[k]),
            by_kind.join(", "),
            all[0].hides + all[1].hides,
            all[0].no_hide + all[1].no_hide,
            all[0].peeks_dropped + all[1].peeks_dropped,
            all[0].task_kept + all[1].task_kept,
            d[0].far + d[1].far,
            d[0].far_no_shot_back + d[1].far_no_shot_back,
            d[0].sniper_kills + d[1].sniper_kills,
            d[0].sniper_kills,
            d[1].sniper_kills,
            d[0].to_sniper + d[1].to_sniper,
            d[0].to_sniper_after_sighting + d[1].to_sniper_after_sighting,
            [0, 1, 2].map(|k| self.lanes[0].made_by[k] + self.lanes[1].made_by[k]),
            [0, 1].map(|k| self.lanes[0].held_by_age[k] + self.lanes[1].held_by_age[k]),
            self.ways[0][0] + self.ways[1][0],
            self.ways[0][1] + self.ways[1][1],
            self.ways[0][2] + self.ways[1][2],
            d[0].to_camper + d[1].to_camper,
            d[0].to_camper_at_objective + d[1].to_camper_at_objective,
            self.lanes[0].unfair + self.lanes[1].unfair,
        );
        Part::new(json, text)
    }
}
