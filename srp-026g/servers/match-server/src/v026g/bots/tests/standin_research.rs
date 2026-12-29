//! The stand-in's Research (mode 5), as the game runs its rule (`research_rule`, exe patch 53's `rn_rule`;
//! `docs/notes/research_mode.md`, "The exe"): every 50 ms tick the rule's tick with each living body's feet, team and
//! capsule (half its height: 0.9 m standing, 0.55 m crouched), every place entered at the start (the bench's players join
//! with the match: the rule's event 8), and at each kill of an enemy the rule's invader kill. The game counts each award in
//! the statistics: a capture's and a neutralisation's share of the 100 award points in hundredths (events 6 and 18), an
//! invader's kill by ones (event 10); the scores shown are the teams' points.
//!
//! Nothing the bots read comes from here but what the HUD shows ([`UnitsShown::of_state`], as the server makes it from a
//! world's rule).

use mapdata::Vec3;
use research_rule::{self as rr, AwardKind, Awards, Params, State, Team};

use crate::v026g::bots::side::Side;
use crate::v026g::bots::view::UnitsShown;

/// Half a crouched capsule's height, m (a standing one's is the rule's `half_height`).
pub(crate) const HALF_CROUCHED_M: f32 = 0.55;

/// One place's awards so far, as the statistics count them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PlaceAwards {
    /// Its share of the captures, hundredths of the award (event 6).
    pub(crate) capture: u32,
    /// Its share of the neutralisations, hundredths (event 18).
    pub(crate) neutralise: u32,
    /// Enemies it killed inside a unit their team did not own (event 10).
    pub(crate) kill_invader: u32,
}

/// One body as the rule's tick reads it: alive, in the world, of a team.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Living {
    pub(crate) side: Side,
    pub(crate) feet: Vec3,
    pub(crate) crouched: bool,
}

/// The match's rule.
#[derive(Clone, Debug)]
pub(crate) struct ResearchRule {
    params: Params,
    state: State,
    awards: Vec<PlaceAwards>,
    /// When a team's points reached the goal, match ms (the match ends 3 s on).
    reached_ms: Option<u32>,
}

impl ResearchRule {
    /// The rule of a match of `places` players with the map's `params`, every place entered.
    pub(crate) fn new(params: &Params, places: usize) -> Self {
        let mut state = State::ZERO;
        rr::reset(&mut state, params);
        for place in 0..places.min(rr::PLAYERS) {
            rr::entered(&mut state, rr::Place::new(place as u8).expect("below PLAYERS"));
        }
        Self { params: *params, state, awards: vec![PlaceAwards::default(); places], reached_ms: None }
    }

    /// One tick at match ms `time`, `dt` ms after the last: `bodies` by place, `None` for one dead.
    pub(crate) fn tick(&mut self, bodies: impl Iterator<Item = Option<Living>>, time: u32, dt: u32) {
        let mut players = [None; rr::PLAYERS];
        for (slot, body) in players.iter_mut().zip(bodies) {
            *slot = body.and_then(|body| {
                Some(rr::Body {
                    team: Team::from_raw(u32::from(body.side.byte()))?,
                    feet: body.feet.to_array(),
                    half_height: if body.crouched { HALF_CROUCHED_M } else { self.params.half_height },
                })
            });
        }
        let mut awards = Awards::new();
        rr::tick(&mut self.state, &self.params, &players, dt, time, &mut awards);
        for award in awards.as_slice() {
            self.count(award);
        }
        if self.reached_ms.is_none() && self.state.end.get().is_some() {
            self.reached_ms = Some(time);
        }
    }

    /// `killer` of `killer_side` killed `victim` of `victim_side`: the invader's kill when the victim was inside a unit
    /// his team did not own.
    pub(crate) fn kill(&mut self, killer: usize, victim: usize, killer_side: Side, victim_side: Side) {
        let places = rr::Place::new(killer as u8).zip(rr::Place::new(victim as u8));
        let teams = Team::from_raw(u32::from(killer_side.byte())).zip(Team::from_raw(u32::from(victim_side.byte())));
        if let (Some((killer, victim)), Some((killer_team, victim_team))) = (places, teams)
            && let Some(award) = rr::kill(&self.state, killer, victim, killer_team, victim_team)
        {
            self.count(&award);
        }
    }

    fn count(&mut self, award: &rr::Award) {
        let Some(place) = self.awards.get_mut(award.player.index()) else {
            return;
        };
        match award.kind {
            AwardKind::Capture => place.capture += award.amount,
            AwardKind::Neutralise => place.neutralise += award.amount,
            AwardKind::KillInvader => place.kill_invader += award.amount,
        }
    }

    /// The scores the HUD shows, whole points.
    pub(crate) fn scores(&self) -> [u32; 2] {
        self.state.score.map(u32::from)
    }

    /// What the HUD shows of the units: the bots' world facts.
    pub(crate) fn shown(&self) -> UnitsShown {
        UnitsShown::of_state(&self.state, &self.params)
    }

    /// The awards of `place`.
    pub(crate) fn awards(&self, place: usize) -> PlaceAwards {
        self.awards.get(place).copied().unwrap_or_default()
    }

    /// When a team reached the goal, match ms.
    pub(crate) fn reached_ms(&self) -> Option<u32> {
        self.reached_ms
    }

    /// The rule's state and parameters, for the bench's tallies (which count what the game's statistics and the study
    /// count, not what a player sees).
    pub(crate) fn state(&self) -> &State {
        &self.state
    }

    pub(crate) fn params(&self) -> &Params {
        &self.params
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::view::Shown;
    use crate::v026g::bots::view::research::tests::params;

    fn standing(team: u8, x: f32) -> Option<Living> {
        Some(Living { side: Side::of_byte(team), feet: Vec3::new(x, 0.0, 0.0), crouched: false })
    }

    /// The units of [`params`] are 5 m round at the origin (all three on one place): one body of team 0 inside them alone
    /// for 20 s captures them, its place gets the whole award of each, the points then run, and what the HUD shows has
    /// them team 0's.
    #[test]
    fn a_body_alone_inside_captures_and_its_team_earns() {
        let mut rule = ResearchRule::new(&params(), 4);
        let mut time = 0;
        for _ in 0..(20_000 / 50 + 1) {
            time += 50;
            rule.tick([standing(0, 0.0), None, standing(1, 40.0), None].into_iter(), time, 50);
        }
        let shown = rule.shown();
        assert!(shown.units.iter().all(|unit| unit.owner == Some(crate::v026g::bots::side::Team::First)), "{shown:?}");
        assert_eq!(rule.awards(0).capture, 3 * 100);
        assert_eq!(rule.awards(2), PlaceAwards::default());
        for _ in 0..(10_000 / 50) {
            time += 50;
            rule.tick([standing(0, 0.0), None, standing(1, 40.0), None].into_iter(), time, 50);
        }
        // Three units owned: 1750 millionths a 4 ms, 10 s = 4.375 points, shown 4.
        assert_eq!(rule.scores(), [4, 0]);
        assert_eq!(rule.reached_ms(), None);
    }

    /// A place in a recorded world.
    #[derive(Clone, Copy, Debug)]
    enum Read {
        /// No block of it read, or one with no controller block.
        Unread,
        Dead,
        Living(Living),
    }

    /// What a world's bodies give the rule, by place: each living body's team, feet and stance, as the stand-in hands them
    /// over (the feet the world's controller block gives: `Motion::body`'s, crouched by its `capsule_crouch`). A block is read
    /// in the layout of each revision the recording names, oldest first, then today's (`srp-rec-table`'s reading).
    fn world_bodies(body: &[u8], time: u32, teams: &[u8], layouts: &[Option<u16>]) -> [Read; rr::PLAYERS] {
        use survarium::v026g::match_msgs::{motion::Motion, players};
        let mut living = [Read::Unread; rr::PLAYERS];
        for raw in players::walk(body).map(|(blocks, _)| blocks).unwrap_or_default() {
            let found = layouts.iter().find_map(|&revision| {
                let state = match revision {
                    Some(revision) => players::state_at_revision(raw.state, revision)?,
                    None => std::borrow::Cow::Borrowed(raw.state),
                };
                Motion::find(&state, time).map(|(_, motion)| motion)
            });
            let (Some(motion), Some(slot), Some(&team)) =
                (found, living.get_mut(usize::from(raw.place)), teams.get(usize::from(raw.place)))
            else {
                continue;
            };
            *slot = match motion.body {
                _ if !motion.alive => Read::Dead,
                Some(body) => Read::Living(Living { side: Side::of_byte(team), feet: Vec3::from_array(body.feet()), crouched: body.capsule_crouch }),
                None => Read::Unread,
            };
        }
        living
    }

    /// Insiders by place: the recorded rule's against the stand-in's, over every world of a recording.
    #[derive(Default, Debug)]
    struct Agreement {
        worlds: u32,
        /// Worlds whose rule did not read, or read with another unit count.
        undecoded: u32,
        /// Place-units the rule had inside, and of those the stand-in's inputs had inside too.
        recorded: u32,
        both: u32,
        /// Place-units the stand-in's inputs had inside and the rule had not.
        extra: u32,
        /// The rule's insiders the stand-in's inputs missed: of a living body crouched, standing; of a place the world has
        /// dead; of one it gives no body of.
        missed: [u32; 4],
        /// How far outside the unit the missed living ones were, m (the capsule's reach that takes them in, by 5 cm).
        missed_m: Vec<f32>,
    }

    /// The stand-in's inputs against the game's (Research's replay check): in every recorded Research match
    /// (`SRP_RESEARCH_RECORDINGS`: `.srprec` files or folders of them, `:`-joined; `SRP_GAME_DATA` the server's game data
    /// with the configs' units), at each world the units' insiders the rule finds in the bodies the stand-in would hand it
    /// (each living body's feet, team and capsule, entered places only) are the insiders the world's own rule recorded. A
    /// recording carries a world every few seconds, not every tick, so the rule is not run on from one world to the next: the
    /// check is of what the stand-in feeds it. Prints each config's agreement.
    ///
    /// ```text
    /// SRP_GAME_DATA=<db> SRP_RESEARCH_RECORDINGS=<dir> cargo test -p match-server --lib recorded_insiders -- --ignored --nocapture
    /// ```
    #[test]
    #[ignore = "needs SRP_RESEARCH_RECORDINGS (recorded Research matches) and SRP_GAME_DATA; run alone"]
    fn the_recorded_insiders_are_the_stand_ins() {
        use crate::v026g::{record, sur_convert};
        use std::collections::BTreeMap;
        use survarium::v026g::maps::RuleMode;
        use survarium::v026g::match_msgs::snapshot;
        // The players' dictionary of the game data (`SRP_GAME_DATA`), as `srp-rec-table` loads it: without it the rosters of
        // live matches (their kits hold the ported items) do not read.
        survarium::v026g::game_data::init().expect("SRP_GAME_DATA");
        let listed = std::env::var("SRP_RESEARCH_RECORDINGS").expect("SRP_RESEARCH_RECORDINGS");
        let mut paths: Vec<std::path::PathBuf> = Vec::new();
        for entry in listed.split(':').filter(|e| !e.is_empty()).map(std::path::PathBuf::from) {
            if entry.is_dir() {
                let mut files: Vec<_> = std::fs::read_dir(&entry)
                    .unwrap()
                    .filter_map(|f| f.ok().map(|f| f.path()))
                    .filter(|p| p.extension().is_some_and(|e| e == "srprec"))
                    .collect();
                files.sort();
                paths.extend(files);
            } else {
                paths.push(entry);
            }
        }
        let mut by_config: BTreeMap<String, Agreement> = BTreeMap::new();
        let mut skipped: BTreeMap<&'static str, u32> = BTreeMap::new();
        let mut matches = 0;
        for path in &paths {
            let Ok(notes) = record::read_notes(path) else {
                *skipped.entry("notes unread").or_default() += 1;
                continue;
            };
            let revisions: std::collections::BTreeSet<u16> = notes
                .iter()
                .filter(|n| n.kind == record::NOTE)
                .filter_map(|n| serde_json::from_slice::<serde_json::Value>(&n.bytes).ok())
                .filter(|v| v["note"] == "revision")
                .filter_map(|v| u16::try_from(v["revision"].as_u64()?).ok())
                .collect();
            let layouts: Vec<Option<u16>> = revisions.into_iter().map(Some).chain(std::iter::once(None)).collect();
            let Ok(tables) = sur_convert::tables_of_file(path, &notes) else {
                *skipped.entry("tables unread").or_default() += 1;
                continue;
            };
            let Some((_, (_, options))) = tables.rosters.iter().next_back() else {
                *skipped.entry("no roster read").or_default() += 1;
                continue;
            };
            let map = options.map.map();
            let Some(params) = map.research else {
                *skipped.entry("not Research").or_default() += 1;
                continue;
            };
            matches += 1;
            let teams: Vec<u8> = options.players.iter().map(|player| player.team).collect();
            // A world is decoded at its roster's size: each the recording's 0xE4s gave, then the most a match has
            // (`srp-research-table`'s reading).
            let mut sizes: Vec<usize> = tables.rosters.keys().rev().map(|&size| usize::from(size)).collect();
            sizes.push(rr::PLAYERS);
            sizes.dedup();
            let counts = by_config.entry(format!("{} (map {})", map.project, map.id)).or_default();
            for (&time, bodies) in &tables.worlds {
                let Some((body, rule)) = sizes.iter().find_map(|&players| {
                    bodies.iter().find_map(|body| {
                        let rule = snapshot::decode(time, body, players, RuleMode::Research, 0)?.rules?.research?;
                        Some((body, rule))
                    })
                }) else {
                    counts.undecoded += 1;
                    continue;
                };
                if rule.units.len() != params.zone_count as usize {
                    counts.undecoded += 1;
                    continue;
                }
                counts.worlds += 1;
                let living = world_bodies(body, time, &teams, &layouts);
                for (u, unit) in rule.units.iter().enumerate() {
                    for (place, body) in living.iter().enumerate() {
                        let entered = rule.entered >> place & 1 != 0;
                        let recorded = (unit.inside[0] | unit.inside[1]) >> place & 1 != 0;
                        let made = matches!(body, Read::Living(body) if entered && {
                            let half = if body.crouched { HALF_CROUCHED_M } else { params.half_height };
                            rr::inside(params, u, &body.feet.to_array(), half)
                        });
                        counts.recorded += u32::from(recorded);
                        counts.both += u32::from(recorded && made);
                        counts.extra += u32::from(made && !recorded);
                        if recorded && !made {
                            match *body {
                                Read::Living(body) => {
                                    counts.missed[usize::from(!body.crouched)] += 1;
                                    let half = if body.crouched { HALF_CROUCHED_M } else { params.half_height };
                                    let out = (1..=40).map(|k| k as f32 * 0.05).find(|&d| {
                                        rr::inside(&Params { reach: params.reach + d, ..*params }, u, &body.feet.to_array(), half)
                                    });
                                    counts.missed_m.push(out.unwrap_or(f32::INFINITY));
                                }
                                Read::Dead => counts.missed[2] += 1,
                                Read::Unread => counts.missed[3] += 1,
                            }
                        }
                    }
                }
            }
        }
        assert!(matches > 0, "no recorded Research match read of {} files: {skipped:?}", paths.len());
        let mut total = Agreement::default();
        for (config, counts) in &by_config {
            eprintln!(
                "{config}: {} worlds ({} undecoded); insiders recorded {}, made too {} ({:.2} %); made, not recorded {}; missed crouched/standing/dead/unread {:?}",
                counts.worlds,
                counts.undecoded,
                counts.recorded,
                counts.both,
                100.0 * f64::from(counts.both) / f64::from(counts.recorded.max(1)),
                counts.extra,
                counts.missed
            );
            total.worlds += counts.worlds;
            total.undecoded += counts.undecoded;
            total.recorded += counts.recorded;
            total.both += counts.both;
            total.extra += counts.extra;
            for k in 0..4 {
                total.missed[k] += counts.missed[k];
            }
            total.missed_m.extend(&counts.missed_m);
        }
        total.missed_m.sort_by(f32::total_cmp);
        let at = |q: f32| total.missed_m.get(((total.missed_m.len() as f32 - 1.0) * q).round() as usize).copied();
        eprintln!(
            "all {matches} matches: {} worlds ({} undecoded); insiders recorded {}, made too {} ({:.2} %); made, not recorded {}; missed crouched/standing/dead/unread {:?}, outside by m: median {:?}, p90 {:?}, max {:?}; recordings skipped: {skipped:?}",
            total.worlds,
            total.undecoded,
            total.recorded,
            total.both,
            100.0 * f64::from(total.both) / f64::from(total.recorded.max(1)),
            total.extra,
            total.missed,
            at(0.5),
            at(0.9),
            total.missed_m.last()
        );
        assert!(total.recorded > 0);
        // Every living body the worlds give is inside exactly when the world's rule had it inside.
        assert_eq!((total.missed[0], total.missed[1], total.extra), (0, 0, 0), "the stand-in's inputs part from the game's");
    }

    /// A crouched body counts by its own capsule, and both teams inside show the swords; a kill of an enemy inside a unit
    /// his team does not own is the invader's kill, one of a body inside its own unit is none.
    #[test]
    fn crouched_bodies_count_and_an_invaders_death_is_awarded() {
        let mut rule = ResearchRule::new(&params(), 2);
        let crouched = Some(Living { side: Side::SECOND, feet: Vec3::new(1.0, 0.0, 0.0), crouched: true });
        rule.tick([standing(0, 0.0), crouched].into_iter(), 50, 50);
        assert!(rule.shown().units.iter().all(|unit| unit.shown == Shown::Contested));
        rule.kill(0, 1, Side::FIRST, Side::SECOND);
        assert_eq!(rule.awards(0).kill_invader, 1);
        rule.kill(1, 1, Side::SECOND, Side::SECOND);
        assert_eq!(rule.awards(1).kill_invader, 0, "no award for oneself");
    }
}
