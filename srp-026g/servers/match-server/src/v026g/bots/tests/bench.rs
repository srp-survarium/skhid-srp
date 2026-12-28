use super::*;
use super::standin_ffa::LoneRule;
use super::super::view::{ArtefactOnMap, LoneShown};
use super::team_kit::CarrierDeaths;

use survarium::v026g::lobby::rooms::RoomSize;

mod arming;
mod game;
mod open;
mod poll;
mod report;
mod report_cost;
mod report_fights;
mod report_hunt;
mod report_people;
mod report_plays;
mod report_searches;
mod report_so_far;
mod report_sums;
mod report_traps;
mod run;
mod seat;
mod state;
mod tick;
mod tick_bots;
mod tick_scores;
mod world;
use run::{MapBench, Run};
use state::*;

/// [held fail-fast, debug] A bot's last fast fail, its own walk steps shut at `tick`, the match's dead walks (`Stuck::walk_fail_state`).
fn walk_fail_state(bot: &Bot, tick: u32) -> (Option<u32>, usize, usize) {
    bot.stuck.walk_fail_state(tick)
}

/// [held fail-fast, team hits; debug] A fast fail this near before a team hit, ms, marks the hit `near_3s` ([`BenchEvents::team_hits`]).
const TEAM_HIT_NEAR_MS: u32 = 3_000;

/// The real-map bench's events (`SRP_BENCH_EVENTS=<dir>`): the run's notes,
/// its kills (shooter, killed) and each bot's place and play once a world,
/// one JSON line each, in `<dir>/<level>-<mode>-<room>.jsonl` ([`room_label`]). What the
/// plays' churn, the idle bots with a goal and the trades are counted from
/// (`player_bots_behaviour.md` §3 "Play choice and trades"). The last field: the batteries already said
/// ([`Self::world`]'s `battery` lines).
pub(crate) struct BenchEvents(pub(crate) Option<std::io::BufWriter<std::fs::File>>, Vec<LookTrack>, usize, Vec<Option<u32>>, usize);

/// What the events last saw of one bot's trap habit: whether it was looking, and its outcomes so far.
#[derive(Clone, Copy, Default)]
struct LookTrack {
    looking: bool,
    outcomes: crate::v026g::bots::traps::LookOutcomes,
}

/// [F5] The bots' decision trace in the events folder (`SRP_BENCH_TRACE` with `SRP_BENCH_EVENTS=<dir>`): one
/// `bots_<id>.jsonl` a world, the id the level, mode, size and seed, nothing cut. Tracing decides nothing (its lines and
/// their own memos only); without it, no trace, as before.
fn bench_trace(level: u8, mode: u8, size: RoomSize, seed: u32) -> Trace {
    match bench_settings().var_os("SRP_BENCH_EVENTS").filter(|_| bench_settings().flag("SRP_BENCH_TRACE")) {
        Some(dir) => {
            let id = u32::from(level) << 24 | u32::from(mode) << 16 | u32::from(size.number()) << 8 | (seed & 0xFF);
            Trace::open(std::path::Path::new(&dir), id, 0, u64::MAX)
        }
        None => Trace::none(0),
    }
}

impl BenchEvents {
    pub(crate) fn open(level: u8, mode: u8, size: RoomSize) -> Self {
        // Another match's last spot-memory changes on this thread are not this one's.
        crate::v026g::bots::concede::take_logged();
        super::tallies::owner::grenades::take_blast_debug();
        Self(
            bench_settings().var_os("SRP_BENCH_EVENTS").map(|dir| {
                let path = std::path::Path::new(&dir)
                    .join(format!("level_{level:02}-{mode}-{}.jsonl", room_label(size)));
                std::io::BufWriter::new(std::fs::File::create(path).unwrap())
            }),
            Vec::new(),
            0,
            Vec::new(),
            0,
        )
    }

    /// [held fail-fast, debug] Each bot's walk failed fast since the last call (`Stuck::held_walk`), one line: the bot, its team,
    /// its feet, its own walk steps shut and the match's dead walks; every one, where the `nav: held` notes are rate-limited.
    pub(crate) fn fast_fails(&mut self, game: &Game, bots: &Bots) {
        if self.0.is_none() {
            return;
        }
        let tick = game.tick;
        for bot in bots.bots.iter().flatten() {
            if self.3.len() <= bot.place {
                self.3.resize(bot.place + 1, None);
            }
            let (last, own, dead) = walk_fail_state(bot, tick);
            if last.is_some() && last != self.3[bot.place] {
                let feet = game.bodies[bot.place].feet;
                let at = [feet.x, feet.y, feet.z].map(|c| (f64::from(c) * 10.0).round() / 10.0);
                self.line(serde_json::json!({"t": last, "fast_fail": {"bot": bot.place, "team": bot.side.byte(), "at": at, "walks_shut": own, "dead_walks": dead}}));
            }
            self.3[bot.place] = last;
        }
    }

    /// [held fail-fast, debug] The grenade tally's mate walk-ins and the throwers' own damage (`grenades::BlastDebug`, taken at the
    /// tally's end, so after the match): one line each with the thrower, the body, the press and the blast tick, where it went off
    /// and the body's feet. Their `near_3s` is the reader's, from the `fast_fail` lines.
    pub(crate) fn blasts(&mut self) {
        for b in super::tallies::owner::grenades::take_blast_debug() {
            let r = |v: Vec3| [v.x, v.y, v.z].map(|c| (f64::from(c) * 10.0).round() / 10.0);
            self.line(serde_json::json!({"t": b.blast, "blast_debug": {
                "kind": b.kind, "thrower": b.thrower, "body": b.place, "press": b.press, "blast": b.blast,
                "at": r(b.at), "feet": b.feet.map(r), "dmg": (f64::from(b.dmg) * 1000.0).round() / 1000.0,
            }}));
        }
    }

    /// The traps placed and set off since the last call, one line each, with the trap's floor point (the stand-in's list)
    /// and, for a catch, who set it off and whose body that is (`kind`: the placer's own, a mate's, an enemy's).
    pub(crate) fn traps(&mut self, game: &Game) {
        use super::standin_traps::Event;
        if self.0.is_none() {
            return;
        }
        let at = |placer: Place, placed: u32| {
            game.traps
                .list
                .iter()
                .find(|trap| trap.placer == placer && trap.placed == placed)
                .map(|trap| [(trap.at.x * 10.0).round() / 10.0, (trap.at.z * 10.0).round() / 10.0])
        };
        let from = self.2.min(game.traps.events.len());
        for event in &game.traps.events[from..] {
            match *event {
                Event::Placed { tick, place, seat, .. } => {
                    self.line(serde_json::json!({"t": tick, "trap_placed": {"placer": place, "team": seat.side.byte(), "at": at(place, tick)}}));
                }
                Event::Caught { tick, placer, victim, kind, placed, placer_seat, victim_side, .. } => {
                    self.line(serde_json::json!({"t": tick, "trap_caught": {"placer": placer, "victim": victim, "kind": format!("{kind:?}"), "placer_team": placer_seat.side.byte(), "victim_team": victim_side.byte(), "at": at(placer, placed)}}));
                }
                Event::ShotOff { .. } | Event::DefusedBy { .. } => {}
            }
        }
        self.2 = game.traps.events.len();
    }

    /// The changes of the teams' spot memories since the last call (`threat.concede`), one line each: the team, the area's
    /// shooter, the cause and the change, the area's centre and when its concede or kept tries end. Taken every tick (with
    /// no events folder too), so the list stays short.
    pub(crate) fn concedes(&mut self) {
        for c in crate::v026g::bots::concede::take_logged() {
            let at = [(c.centre.x * 10.0).round() / 10.0, (c.centre.z * 10.0).round() / 10.0];
            self.line(serde_json::json!({"t": c.at, "concede": {"team": c.side.byte(), "shooter": c.shooter, "cause": c.cause, "change": format!("{:?}", c.change), "at": at, "until": c.until}}));
        }
    }

    /// The containers once (team, x, z), for the thefts' distances.
    pub(crate) fn containers(&mut self, game: &Game) {
        let at = |v: Vec3| [(v.x * 10.0).round() / 10.0, (v.z * 10.0).round() / 10.0];
        let list: Vec<serde_json::Value> = game.containers.iter().map(|&(side, pos)| serde_json::json!([side.byte(), at(pos)[0], at(pos)[1]])).collect();
        self.line(serde_json::json!({"containers": list}));
    }

    /// A theft from `robbed`'s container by `thief` this tick, and whether a holder of the robbed team was alive.
    pub(crate) fn theft(&mut self, clock: u32, thief: Place, robbed: usize, holder: bool) {
        self.line(serde_json::json!({"t": clock, "theft": {"thief": thief, "robbed": robbed, "holder": holder}}));
    }

    /// Each look of the trap habit as it starts and as it ends (placed, called away, gave up and why, or lost to a death),
    /// one line each, with where the bot stands.
    pub(crate) fn looks(&mut self, clock: u32, game: &Game, bots: &Bots) {
        use crate::v026g::bots::traps::{State, Why};
        if self.0.is_none() {
            return;
        }
        for bot in bots.bots.iter().flatten() {
            if self.1.len() <= bot.place {
                self.1.resize(bot.place + 1, LookTrack::default());
            }
            let habit = &bot.features.traps.habit;
            let (outcomes, looking) = (habit.outcomes(), matches!(habit.state(), State::Looking { .. }));
            let before = self.1[bot.place];
            let body = &game.bodies[bot.place];
            let at = [(body.feet.x * 10.0).round() / 10.0, (body.feet.z * 10.0).round() / 10.0];
            let line = |kind: String| serde_json::json!({"t": clock, "bot": bot.place, "team": bot.side.byte(), "look": kind, "at": at});
            if looking && !before.looking {
                self.line(line("start".into()));
            }
            if outcomes != before.outcomes {
                let kind = if outcomes.placed > before.outcomes.placed {
                    "placed".to_owned()
                } else if outcomes.called_away > before.outcomes.called_away {
                    "called away".to_owned()
                } else if let Some(why) = Why::ALL.iter().find(|why| outcomes.gave_up[why.index()] > before.outcomes.gave_up[why.index()]) {
                    format!("gave up: {}", why.name())
                } else {
                    "gave up: unjudged".to_owned()
                };
                self.line(line(kind));
            } else if before.looking && !looking && !body.alive {
                self.line(line("lost: died".into()));
            }
            self.1[bot.place] = LookTrack { looking, outcomes };
        }
    }

    /// [held fail-fast, team hits; debug] Each team hit of the tick just played (`Game::team_hit_shots`), one line: the shooter and
    /// the victim, the tick, both bodies' feet, and for each how long since its walk was last failed fast (`Stuck::held_walk`; null:
    /// never or no bot), its own walk steps shut now and the match's dead walks shared to it; `near_3s`: a fast fail of either within
    /// [`TEAM_HIT_NEAR_MS`] or an own walk step shut to either. Writes only; decides nothing.
    pub(crate) fn team_hits(&mut self, game: &Game, bots: &Bots) {
        if self.0.is_none() || game.team_hit_shots.is_empty() {
            return;
        }
        let tick = game.tick;
        let state = |place: Place| bots.bots.iter().flatten().find(|b| b.place == place).map(|b| walk_fail_state(b, tick));
        let at = |v: Vec3| [v.x, v.y, v.z].map(|c| (f64::from(c) * 10.0).round() / 10.0);
        let hits: Vec<(Place, Place)> = game.team_hit_shots.iter().map(|&(shooter, victim, ..)| (shooter, victim)).collect();
        for (shooter, victim) in hits {
            let (s, v) = (state(shooter), state(victim));
            let ago = |st: Option<(Option<u32>, usize, usize)>| st.and_then(|(last, _, _)| last).map(|last| tick.saturating_sub(last));
            let own = |st: Option<(Option<u32>, usize, usize)>| st.map_or(0, |(_, own, _)| own);
            let dead = |st: Option<(Option<u32>, usize, usize)>| st.map_or(0, |(_, _, dead)| dead);
            let near = [s, v].into_iter().any(|st| ago(st).is_some_and(|ms| ms <= TEAM_HIT_NEAR_MS) || own(st) > 0);
            self.line(serde_json::json!({"t": tick, "team_hit": {
                "shooter": shooter, "victim": victim,
                "shooter_at": at(game.bodies[shooter].feet), "victim_at": at(game.bodies[victim].feet),
                "shooter_fast_ms_ago": ago(s), "victim_fast_ms_ago": ago(v),
                "shooter_walks_shut": own(s), "victim_walks_shut": own(v),
                "dead_walks": dead(s).max(dead(v)),
                "near_3s": near,
            }}));
        }
    }

    /// Whether the rows are written (a tally that only writes rows does no work otherwise).
    pub(crate) fn on(&self) -> bool {
        self.0.is_some()
    }

    pub(crate) fn line(&mut self, value: serde_json::Value) {
        use std::io::Write;
        if let Some(file) = self.0.as_mut() {
            writeln!(file, "{value}").unwrap();
        }
    }

    pub(crate) fn note(&mut self, note: &Note) {
        if self.0.is_some() {
            self.line(serde_json::json!({"t": note.time, "bot": note.place, "note": note.text}));
        }
    }

    /// The kills since the last call, and each bot as it is now: [place,
    /// team, alive, x, z, yaw, play, aiming at someone, walking to a goal,
    /// carrying a battery, the place of its target (null: none), y]. The
    /// feet's height comes last so that readers by index keep their columns;
    /// without it a fall under a slab read as a climb onto it (A199).
    pub(crate) fn world(&mut self, clock: u32, game: &mut Game, bots: &Bots) {
        let kills = std::mem::take(&mut game.kill_log);
        if self.0.is_none() {
            return;
        }
        for (tick, shooter, killed) in kills {
            self.line(serde_json::json!({"t": tick, "kill": [shooter, killed]}));
        }
        // Where the mode's artefact lies, or who has it and the shots he has fired in the match, as everyone's map shows it in this world.
        if let Some(artefact) = artefact_shown(game) {
            let artefact = match artefact {
                None => serde_json::Value::Null,
                Some(ArtefactOnMap::Lying { at, .. }) => {
                    let at = [at.x, at.y, at.z].map(|c| (f64::from(c) * 100.0).round() / 100.0);
                    serde_json::json!({"at": at})
                }
                Some(ArtefactOnMap::Carried { by }) => serde_json::json!({"by": by, "shots": game.accuracy_counts[by].fired}),
            };
            self.line(serde_json::json!({"t": clock, "artefact": artefact}));
        }
        // Each battery the first world it is there (timed batteries: when the rule puts it at its spawner), and where it lies
        // then: [index, x, y, z]; null where it is not lying (taken in the same world). The station study reads them.
        for battery in self.4..game.batteries.len() {
            let at = match game.batteries[battery] {
                Lying::Free(v, _) => serde_json::json!([(v.x * 10.0).round() / 10.0, (v.y * 10.0).round() / 10.0, (v.z * 10.0).round() / 10.0]),
                _ => serde_json::Value::Null,
            };
            self.line(serde_json::json!({"t": clock, "battery": [battery, at]}));
        }
        self.4 = game.batteries.len();
        // One line for each line of fire the pierce opened where the solid mesh had a wall (`Tactics::shot_reaches`):
        // who would shoot from where at what, the share of the damage that reaches and the faces it crosses.
        if let Some(tactics) = bots.tactics.as_ref() {
            let at = |v: Vec3| [(v.x * 10.0).round() / 10.0, (v.y * 10.0).round() / 10.0, (v.z * 10.0).round() / 10.0];
            for event in tactics.cover_tally.drain_events() {
                self.line(serde_json::json!({
                    "t": clock,
                    "cover_open": {"from": at(event.from), "to": at(event.to), "share": (event.share * 100.0).round() / 100.0, "crossed": event.crossed},
                }));
            }
            // One line for each hiding spot the weighing changed (A142): the bot, the enemy, the spot the filter alone gives and
            // the one given, each with the share of the bullet that reaches it.
            for event in tactics.cover_tally.drain_spot_events() {
                let share = |s: f32| (s * 100.0).round() / 100.0;
                self.line(serde_json::json!({
                    "t": clock,
                    "spot_pick": {
                        "around": at(event.around),
                        "from": at(event.from),
                        "filter": [at(event.filter.0), share(event.filter.1)],
                        "weighed": [at(event.weighed.0), share(event.weighed.1)],
                    },
                }));
            }
        }
        let each: Vec<serde_json::Value> = bots
            .bots
            .iter()
            .flatten()
            .map(|bot| {
                let body = &game.bodies[bot.place];
                let goal = matches!(bot.playing.intent.go, Go::To { at, within_m } if body.feet.distance_xz(at) > within_m);
                serde_json::json!([
                    bot.place,
                    bot.side.byte(),
                    body.alive,
                    (body.feet.x * 10.0).round() / 10.0,
                    (body.feet.z * 10.0).round() / 10.0,
                    (body.yaw * 100.0).round() / 100.0,
                    bot.playing.assignment.as_ref().map(|a| format!("{:?}", a.kind)),
                    bot.reflex.target().is_some(),
                    goal,
                    body.carrying.is_some(),
                    bot.reflex.target(),
                    (body.feet.y * 100.0).round() / 100.0,
                ])
            })
            .collect();
        self.line(serde_json::json!({"t": clock, "w": each}));
    }
}

/// The artefact of the match's mode as everyone's maps show it now, if they do; none in a mode without one.
fn artefact_shown(game: &Game) -> Option<Option<ArtefactOnMap>> {
    let caught = match game.lone.as_ref().and_then(LoneRule::shown) {
        Some(LoneShown::Catch { artefact, .. }) => Some(artefact),
        Some(LoneShown::Kills { .. } | LoneShown::Race { .. }) | None => None,
    };
    caught.or_else(|| game.hunt.as_ref().map(|hunt| hunt.shown(game.tick).artefact()))
}

/// Where the time of the bots' polls goes, seconds.
#[derive(Default)]
pub(crate) struct Times {
    pub(crate) polls: u64,
    pub(crate) view: f64,
    pub(crate) commander: f64,
    pub(crate) think: f64,
    pub(crate) ticks: f64,
    /// Each poll's whole time, µs.
    pub(crate) each: Vec<f32>,
    /// The longest of each part in one poll, µs.
    pub(crate) worst: [f32; 4],
    /// [CPU] The view, the commanders and the bots' loop (thinks and ticks) on the thread's CPU (`cpu_time`), s, and the named
    /// costs' share of each (grid searches, pulls, the kept controllers' steps: `bench_cpu::named_ns`), s. The loop's thinks and
    /// its parts are `bench_cpu`'s, read where they run.
    pub(crate) cpu: [f64; 3],
    pub(crate) cpu_named: [f64; 3],
    /// [CPU] Each poll's whole time on the thread's CPU, µs.
    pub(crate) cpu_each: Vec<f32>,
    /// [CPU] The match's [`WORST_POLLS`] polls with the most thread CPU, the most first, each split by part.
    pub(crate) worst_polls: Vec<WorstPoll>,
}

/// [CPU] The worst polls kept are the [`WORST_POLLS`] with the most CPU, the most first, whatever their order in the match.
#[test]
fn the_worst_polls_kept_are_the_most_cpu_first() {
    let poll = |at_ms: u32, cpu_us: f64| WorstPoll {
        at_ms,
        cpu_us,
        view_us: 0.0,
        commander_us: 0.0,
        commander_teams: 0,
        commander_named_us: 0.0,
        loop_us: 0.0,
        think_own_us: 0.0,
        queue_own_us: 0.0,
        lip_guard_own_us: 0.0,
        drive_rest_own_us: 0.0,
        input_own_us: 0.0,
        slices_us: 0.0,
        ended_by_stage_us: [0.0; 4],
        floors: 0,
        pulls_us: 0.0,
        kept_steps_us: 0.0,
        top_bot: Some((3, 1, None, 7.0)),
    };
    let mut worst = Vec::new();
    for (at, cpu) in [(1, 5.0), (2, 90.0), (3, 1.0), (4, 40.0), (5, 60.0), (6, 2.0), (7, 70.0), (8, 0.5)] {
        WorstPoll::keep(&mut worst, poll(at, cpu));
    }
    let kept: Vec<u32> = worst.iter().map(|w| w.at_ms).collect();
    assert_eq!(kept, [2, 7, 5, 4, 1]);
    assert!(worst[0].line().starts_with("at 2 ms: 90 µs") && worst[0].line().ends_with("top bot place 3 team 1 none 7"));
}

/// [CPU] How many of a match's polls [`Times::worst_polls`] keeps.
const WORST_POLLS: usize = 5;

/// [CPU] One poll told by part, on the thread's CPU, µs (logging only: read from the marks and counters the poll keeps anyway,
/// with no clock read of its own but one `Instant` a bot for the bot that took the longest).
#[derive(Clone, Debug)]
pub(crate) struct WorstPoll {
    /// The match clock, ms.
    at_ms: u32,
    /// The whole poll, and its view, commanders and bots' loop.
    cpu_us: f64,
    view_us: f64,
    commander_us: f64,
    /// The teams whose commander ran (bit per team), and the named costs' part of the commanders' time.
    commander_teams: u8,
    commander_named_us: f64,
    loop_us: f64,
    /// The loop's parts' own time, named costs out ([`super::super::bench_cpu::Part`]): thinks, the search queue, the lip guard,
    /// the rest of the drive, the reckoning's input.
    think_own_us: f64,
    queue_own_us: f64,
    lip_guard_own_us: f64,
    drive_rest_own_us: f64,
    input_own_us: f64,
    /// The grid searches' slices run in it (all callers), the searches that ended in it by their last stage (no way, corridor,
    /// widened, whole), their floors expanded, the pulls, and the kept controllers' steps (the body's steps).
    slices_us: f64,
    ended_by_stage_us: [f64; 4],
    floors: u64,
    pulls_us: f64,
    kept_steps_us: f64,
    /// The bot whose think and ticks took the longest wall time in the loop: its place, team, play and µs.
    top_bot: Option<(usize, u8, Option<super::plays::PlayKind>, f32)>,
}

impl WorstPoll {
    /// Keeps `poll` among `worst` when it is one of the [`WORST_POLLS`] with the most CPU.
    fn keep(worst: &mut Vec<WorstPoll>, poll: WorstPoll) {
        let at = worst.partition_point(|w| w.cpu_us >= poll.cpu_us);
        if at < WORST_POLLS {
            worst.insert(at, poll);
            worst.truncate(WORST_POLLS);
        }
    }

    /// Its line in the bench's log.
    fn line(&self) -> String {
        let bot = self.top_bot.map_or("none".to_owned(), |(place, team, play, us)| {
            format!("place {place} team {team} {} {us:.0}", play.map_or("none".to_owned(), |p| format!("{p:?}")))
        });
        let s = &self.ended_by_stage_us;
        format!(
            "at {} ms: {:.0} µs = view {:.0} + commander {:.0} (teams {:02b}, named {:.0}) + bots' loop {:.0} \
             [thinks own {:.0}, queue own {:.0}, lip guard own {:.0}, drive rest own {:.0}, input own {:.0}]; \
             searches: slices {:.0}, ended by stage no way/corridor/widened/whole {:.0}/{:.0}/{:.0}/{:.0}, floors {}; \
             pulls {:.0}; body steps {:.0}; top bot {bot}",
            self.at_ms,
            self.cpu_us,
            self.view_us,
            self.commander_us,
            self.commander_teams,
            self.commander_named_us,
            self.loop_us,
            self.think_own_us,
            self.queue_own_us,
            self.lip_guard_own_us,
            self.drive_rest_own_us,
            self.input_own_us,
            self.slices_us,
            s[0],
            s[1],
            s[2],
            s[3],
            self.floors,
            self.pulls_us,
            self.kept_steps_us,
        )
    }
}

/// [CPU] The thread's CPU and the named costs' CPU (ns) at a point of a poll.
fn cpu_mark() -> (std::time::Duration, u64) {
    (thread_cpu(), crate::v026g::bots::bench_cpu::named_ns())
}

/// [CPU] From mark `a` to mark `b`: the thread's CPU and the named costs' part of it, s.
fn cpu_between(a: (std::time::Duration, u64), b: (std::time::Duration, u64)) -> (f64, f64) {
    (b.0.saturating_sub(a.0).as_secs_f64(), b.1.saturating_sub(a.1) as f64 / 1e9)
}

/// The default tuning, with `SRP_BENCH_SEARCH_FLOORS=<n>` (`max`: no bound)
/// as the floors a poll's searches may expand: the whole matches and the
/// real-map runs at other budgets.
/// The process's resident memory now and its peak since
/// [`reset_peak_memory`], in MB: on Linux only (`/proc/self/status`).
pub(crate) fn memory_mb() -> Option<(f64, f64)> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let kb = |key: &str| {
        status
            .lines()
            .find(|line| line.starts_with(key))?
            .split_whitespace()
            .nth(1)?
            .parse::<f64>()
            .ok()
    };
    Some((kb("VmRSS:")? / 1024.0, kb("VmHWM:")? / 1024.0))
}

/// Starts the peak of [`memory_mb`] again from the memory now (Linux).
pub(crate) fn reset_peak_memory() {
    let _ = std::fs::write("/proc/self/clear_refs", "5");
}

/// Prints `line` to stderr whole, for the lines the readers parse. `eprintln!` of a
/// `serde_json::Value` makes one write per token (stderr is unbuffered), and libtest's
/// "has been running for over 60 seconds" notice, printed to stdout by the harness's
/// thread into the same log, lands between two of them. Here the line goes in one
/// write, and stdout is held meanwhile, so the notice waits for the line's end.
pub(crate) fn say_whole(line: &str) {
    use std::io::Write;
    let _notice_waits = std::io::stdout().lock();
    let mut whole = String::with_capacity(line.len() + 1);
    whole.push_str(line);
    whole.push('\n');
    std::io::stderr().lock().write_all(whole.as_bytes()).expect("stderr");
}

pub(crate) fn bench_tuning() -> Tuning {
    bench_tuning_of(false)
}

/// [A241] `SRP_BENCH_AIM_SWAY`: `live`, the stand-in game sways aimed automatic shots as the client does and the bots are told
/// so; `off` (the default), no sway, and the bots' counter holds.
pub(crate) fn bench_client_sway() -> crate::v026g::bots::recoil::ClientSway {
    use crate::v026g::bots::recoil::ClientSway;
    match bench_settings().var("SRP_BENCH_AIM_SWAY").ok().as_deref() {
        None | Some("off") => ClientSway::Absent,
        Some("live") => ClientSway::Live,
        Some(other) => panic!("SRP_BENCH_AIM_SWAY={other:?}: live or off"),
    }
}

/// `SRP_BENCH_PING=<lo>-<hi>` (or one number), ms: a ping for each of
/// `places`, drawn evenly between the two by `seed`.
pub(crate) fn bench_pings(places: usize, seed: u32) -> Option<Vec<u32>> {
    let text = bench_settings().var("SRP_BENCH_PING").ok().filter(|t| !t.is_empty())?;
    let (lo, hi) = text.split_once('-').unwrap_or((&text, &text));
    let (lo, hi): (f32, f32) = (
        lo.trim().parse().expect("SRP_BENCH_PING: ms"),
        hi.trim().parse().expect("SRP_BENCH_PING: ms"),
    );
    let mut rng = Rng::new(0x9146 + u64::from(seed));
    Some((0..places).map(|_| rng.range(lo, hi.max(lo)) as u32).collect())
}

/// The calling thread's CPU time (Linux: `CLOCK_THREAD_CPUTIME_ID`; zero elsewhere): what the thread ran, without the wall
/// time it also waited for a core on a loaded machine (a nice-19 bench beside other work waits seconds at times).
fn thread_cpu() -> std::time::Duration {
    crate::v026g::bots::cpu_time::thread()
}

/// `SRP_BENCH_ARMS`: the two arms of a room of lone players, by the places the first one has; none: the room is one crew, as live.
pub(crate) fn bench_arms(settings: &BenchSettings) -> Option<super::tuning::FirstHas> {
    use super::tuning::FirstHas;
    match settings.var("SRP_BENCH_ARMS").ok().as_deref() {
        None | Some("") => None,
        Some("by-place") => Some(FirstHas::Even),
        Some("by-place-swapped") => Some(FirstHas::Odd),
        Some(other) => panic!("SRP_BENCH_ARMS={other:?}: by-place or by-place-swapped"),
    }
}

/// Whether the run's second crew plays by a tuning of its own (`SRP_BENCH_SIDE1_TUNING`): team 1 of a one-sided run, or the second
/// arm of a room of lone players.
pub(crate) fn two_tunings(settings: &BenchSettings) -> bool {
    settings.flag("SRP_BENCH_ONE_SIDE") || bench_arms(settings).is_some()
}

/// Whether the bench's worlds need the grids' table of wall clearances: either crew's tuning needs it
/// ([`Tuning::needs_wall_clearance`]).
pub(super) fn bench_wall_clearance() -> bool {
    bench_tuning().needs_wall_clearance() || (two_tunings(bench_settings()) && bench_tuning_of(true).needs_wall_clearance())
}

/// The support of the maps' table of open sides when either side's tuning needs it ([`Tuning::needs_open_sides`]).
pub(super) fn bench_open_sides() -> Option<f32> {
    let side1 = two_tunings(bench_settings()).then(|| bench_tuning_of(true));
    bench_tuning().needs_open_sides().or_else(|| side1?.needs_open_sides())
}

/// [`tuning_from`] of the environment.
pub(crate) fn bench_tuning_of(side1: bool) -> Tuning {
    tuning_from(bench_settings(), side1)
}

impl Tuning {
    /// What every bench run starts from: the defaults, with nobody's skill following the score (`SkillTuning::score`). The rule
    /// works against whichever side leads, so it would hide what a comparison of two arms is there to show, and pull apart two runs
    /// whose scores differ. A run has it on by `SRP_BENCH_SCORE_SKILL`, or by a patch that gives the two numbers.
    pub(crate) fn bench() -> Self {
        let mut tuning = Self::default();
        (tuning.skill.score.behind_gain, tuning.skill.score.ahead_loss) = (0.0, 0.0);
        tuning
    }
}

/// The tuning a bench run goes by: [`Tuning::bench`], changed by the run's settings, parsed into the typed
/// [`Tuning`] once at the end (an unknown name or a value of the wrong kind refuses the run).
///
/// - `SRP_BENCH_TUNING` (for the second crew of a run of two tunings, `SRP_BENCH_SIDE1_TUNING`) is a JSON merge patch
///   (RFC 7386) over that JSON, the form of the `SRP_BOT_TUNING` file: objects merge key by key,
///   anything else (a number, a list) replaces, `null` sets an optional field to none at any depth, under a
///   section that is none in the defaults too (`{"threat": {"concede": {"lone_peek": null}}}`), and is refused
///   for any other field or an unknown name ([`Tuning::apply_patch`]).
///   A new tuning switch needs no setting of its own: the run names it by its path, `{"aim": {"combat":
///   {"band_legs": false}}}`. The patch's result is checked by [`Tuning::validate`] as the file's is.
/// - The settings below it are older names for the same changes, kept so that the bench scripts and
///   BENCH-GUIDE go on working (`SRP_BENCH_CHEAT`, `_BATTERY_SIGHT_M`, `_FRIEND_NEAR_M`, `_FF_*`,
///   `_ESCAPE_CEILING`, `_SEARCH_FLOORS`, and the number lists `SRP_BENCH_<PLAY>`, `_COMBAT`, `_HEAL`, `_AIM`,
///   `_SENSE`). They are applied first, in the order they always were, and the patch last, so it wins.
///   For `side1` only the lists (`SRP_BENCH_SIDE1_<name>`) and the patch read team 1's names.
pub(crate) fn tuning_from(settings: &BenchSettings, side1: bool) -> Tuning {
    let prefix = if side1 { "SRP_BENCH_SIDE1_" } else { "SRP_BENCH_" };
    let var = |name: &str| settings.var(&format!("{prefix}{name}"));
    let start = if settings.is_on("SRP_BENCH_SCORE_SKILL") { Tuning::default() } else { Tuning::bench() };
    let mut tuning = serde_json::to_value(start).expect("the tuning is JSON");
    // The lip guard (2 ticks held) and the short look-ahead on lips (0.8 m) on: both are off by default
    // (`Feel::lip_guard_ticks`, `lip_look_ahead_m`).
    if settings.var("SRP_BENCH_LIP_GUARD").is_ok_and(|v| v == "on" || v == "1") {
        set(&mut tuning, "/feel/lip_guard_ticks", 2.into());
        set(&mut tuning, "/feel/lip_look_ahead_m", 0.8.into());
    }
    // Routes of a carrier over the jump links up to the standing jump only (`Feel::carrier_jump_m`).
    if settings.var("SRP_BENCH_CARRIER_JUMP").is_ok_and(|v| v == "on" || v == "1") {
        set(&mut tuning, "/feel/carrier_jump_m", mapdata::grid::STANDING_JUMP_M.into());
    }
    // The battery cheat instead of the fair battery knowledge.
    if settings.flag("SRP_BENCH_CHEAT") {
        set(&mut tuning, "/cheats/batteries", true.into());
    }
    if let Some(m) = settings.number::<f32>("SRP_BENCH_BATTERY_SIGHT_M") {
        set(&mut tuning, "/sense/battery_sight_m", m.into());
    }
    if let Some(m) = settings.number::<f32>("SRP_BENCH_FRIEND_NEAR_M") {
        set(&mut tuning, "/aim/friends/near_m", m.into());
    }
    // A landing run against the way and the path, or into a wall, is braked (`Feel::landing_cancel_deg`; 0 off).
    if let Some(d) = settings.number::<f32>("SRP_BENCH_LANDING_CANCEL_DEG") {
        set(&mut tuning, "/feel/landing_cancel_deg", d.into());
    }
    // Teammates this far past the target count (`FriendlyFireTuning::past_target_m`).
    if let Some(m) = settings.number::<f32>("SRP_BENCH_FF_PAST_M") {
        set(&mut tuning, "/aim/friends/past_target_m", m.into());
    }
    // A teammate this near in front blocks whatever his angle (`FriendlyFireTuning::touch_m`; 0 off).
    if let Some(m) = settings.number::<f32>("SRP_BENCH_FF_TOUCH_M") {
        set(&mut tuning, "/aim/friends/touch_m", m.into());
    }
    if let Some(ms) = settings.number::<u32>("SRP_BENCH_FF_LEAD_MS") {
        set(&mut tuning, "/aim/friends/lead_extra_ms", ms.into());
    }
    // The plays' numbers: `name=value,...`.
    for (name, kind) in [
        ("COLLECT", super::plays::PlayKind::Collect),
        ("INTERCEPT", super::plays::PlayKind::Intercept),
        ("RAID", super::plays::PlayKind::Raid),
        ("BUDDY", super::plays::PlayKind::Buddy),
        ("TRADE", super::plays::PlayKind::Trade),
        ("ROAM", super::plays::PlayKind::Roam),
        ("CUT", super::plays::PlayKind::Cut),
        ("HOLDEXIT", super::plays::PlayKind::HoldExit),
        ("CROSSFIRE", super::plays::PlayKind::Crossfire),
        ("PAIRUP", super::plays::PlayKind::PairUp),
        ("RESUPPLY_PLAY", super::plays::PlayKind::Resupply),
    ] {
        let Ok(numbers) = var(name) else {
            continue;
        };
        let play = serde_json::to_value(kind).expect("a play's name");
        let play = play.as_str().expect("a play's name is a string");
        for pair in numbers.split(',').filter(|p| !p.is_empty()) {
            let (number, value) = pair
                .split_once('=')
                .unwrap_or_else(|| panic!("SRP_BENCH_{name}: name=value"));
            let value: f32 = value.parse().expect("a number");
            set(&mut tuning, &format!("/plays/{play}/numbers/{number}"), value.into());
        }
    }
    // The reflex's numbers (`CombatTuning`): `name=json,...` (`;` between them when a value has a comma); the
    // aim's own (`AimTuning`: `range_m`, `fire_within_deg`, `pause_ms`, ...) and the senses' (`SenseTuning`) likewise.
    for (name, section, comma_or_semicolon) in [
        ("COMBAT", "/aim/combat", true),
        ("HEAL", "/heal", true),
        ("AIM", "/aim", true),
        ("SENSE", "/sense", false),
    ] {
        let Ok(numbers) = var(name) else {
            continue;
        };
        let sep = if comma_or_semicolon && numbers.contains(';') { ';' } else { ',' };
        for pair in numbers.split(sep).filter(|p| !p.is_empty()) {
            let (key, value) = pair
                .split_once('=')
                .unwrap_or_else(|| panic!("SRP_BENCH_{name}: name=value"));
            let value = serde_json::from_str(value)
                .unwrap_or_else(|_| panic!("SRP_BENCH_{name}: a JSON value"));
            tuning
                .pointer_mut(section)
                .expect("a section of the tuning")
                .as_object_mut()
                .expect("a section is an object")
                .insert(key.to_owned(), value);
        }
    }
    if let Some(n) = settings.number::<u32>("SRP_BENCH_THREAT_FLOORS") {
        set(&mut tuning, "/threat/search_floors", n.into());
    }
    // The humans' perches in the hold plays (V-S2b): the share's multiplier.
    if let Some(x) = settings.number::<f32>("SRP_BENCH_PERCH_P") {
        set(&mut tuning, "/perch/p_scale", x.into());
    }
    // The anomaly fields of the worlds are the bots' live zones (`Tuning::live_zones`): `0` off.
    if let Ok(v) = settings.var("SRP_BENCH_LIVE_ZONES") {
        set(&mut tuning, "/hazard/live_zones", (v != "0").into());
    }
    // `SRP_BENCH_SIGHT_HOLD` picks the hold (`CheatTuning::sight_hold_ms`, to the next think): `think`, `0`, or a number of ms.
    match settings.var("SRP_BENCH_SIGHT_HOLD").as_deref() {
        Err(_) => {}
        Ok("think") => set(&mut tuning, "/cheats/sight_hold_ms", super::know::SIGHT_HOLD_MS.into()),
        Ok(ms) => {
            let ms: u32 = ms.parse().expect("SRP_BENCH_SIGHT_HOLD: think or ms");
            set(&mut tuning, "/cheats/sight_hold_ms", ms.into());
        }
    }
    if let Ok(floors) = settings.var("SRP_BENCH_SEARCH_FLOORS") {
        let floors = if floors == "max" {
            u32::MAX
        } else {
            floors
                .parse()
                .expect("SRP_BENCH_SEARCH_FLOORS: a number or max")
        };
        set(&mut tuning, "/think/search_floors_per_poll", floors.into());
    }
    let patch = var("TUNING").ok().filter(|text| !text.trim().is_empty());
    if let Some(text) = &patch {
        let patch: serde_json::Value = serde_json::from_str(text)
            .unwrap_or_else(|cause| panic!("{prefix}TUNING is not JSON: {cause}"));
        // The patch of the `SRP_BOT_TUNING` file ([`Tuning::apply_patch`]): the old keys of a moved field still work.
        Tuning::apply_patch(&mut tuning, patch).unwrap_or_else(|cause| panic!("{prefix}TUNING: {cause}"));
    }
    let tuning: Tuning = serde_json::from_value(tuning)
        .unwrap_or_else(|cause| panic!("the bench's tuning: {cause}"));
    if patch.is_some() {
        tuning
            .validate()
            .unwrap_or_else(|wrong| panic!("{prefix}TUNING: {wrong}"));
    }
    tuning
}

/// `value` is put at the JSON pointer `path` of the tuning: its parent must be there (a section the tuning
/// does not have is a typo and refuses the run); a name the section does not have is refused when the
/// whole is parsed, except a play's number, which may be any.
fn set(tuning: &mut serde_json::Value, path: &str, value: serde_json::Value) {
    let (parent, name) = path.rsplit_once('/').expect("a pointer has a name");
    tuning
        .pointer_mut(parent)
        .and_then(serde_json::Value::as_object_mut)
        .unwrap_or_else(|| panic!("the bench's tuning has no {parent}"))
        .insert(name.to_owned(), value);
}

/// [A276] The poll time over which a poll is told whole (`SRP_BENCH_SPIKE_US`, µs; unset: none).
fn spike_us() -> Option<f32> {
    static SPIKE: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *SPIKE.get_or_init(|| super::settings::BenchSettings::from_env().number("SRP_BENCH_SPIKE_US"))
}

/// The work done since `before`, whoever's ([`super::bench_work`]), by kind.
fn work_since(before: &super::bench_work::Totals) -> [u64; super::bench_work::KINDS] {
    let after = super::bench_work::totals();
    std::array::from_fn(|kind| (0..3).map(|row| after[row][kind] - before[row][kind]).sum())
}

/// Work as the spike lines say it.
fn work_text(work: [u64; super::bench_work::KINDS]) -> String {
    format!("floors {} rays {} spots {} plays {}", work[0], work[1], work[2], work[3])
}

/// [A276] One bot's part of a poll told whole: its index, team, play, and its think's and ticks' time (µs) and work.
struct BotTime {
    index: usize,
    team: u8,
    play: Option<super::plays::PlayKind>,
    think_us: f32,
    think_work: [u64; super::bench_work::KINDS],
    ticks_us: f32,
    ticks_work: [u64; super::bench_work::KINDS],
}

/// [`Bots::poll`] with each part timed; the same steps in the same order. [A276] With `SRP_BENCH_SPIKE_US`, a poll over it is
/// told whole on stderr (`A276 spike` lines): its parts, each team's commander, the search slices the loop ran between the
/// bots, and the bots whose think or ticks took the longest, each with the work it did, so a spike names its code path by
/// count. Timing only: the steps and their order are the same with it.
pub(crate) fn timed_poll(bots: &mut Bots, clock: Clock, times: &mut Times) -> (Vec<Made>, Vec<Note>) {
    use std::time::Instant;
    let spike = spike_us();
    let started = Instant::now();
    let cpu_started = cpu_mark();
    // [CPU] The counters a worst poll's split is told from (`WorstPoll`): read here and at the end, no clock read of their own.
    let (parts_start, searches_start) = (super::bench_cpu::peek(), super::path::searches());
    let kept_start = super::body::kept_clock::bots_cpu_ns();
    let mut commander_teams = 0u8;
    let mut top_bot: Option<(usize, f32)> = None;
    let work_start = super::bench_work::totals();
    super::bench_work::set(super::bench_work::Who::Shared);
    super::path::slowest::part("view");
    bots.poll_budgets();
    let (mut made, mut notes) = (Vec::new(), Vec::new());
    let now = clock.clock;
    bots.load_poll(now, &mut notes);
    let world = bots.tactics.as_ref().map(|t| t.world.clone());
    let common = bots.sides.match_wide();
    bots.tracker.held_sounds(now, common.sense.sprint_body_mps, &common.kin, world.as_deref());
    // What each bot's kit can throw (its frags, its smoke's key), as `Bots::poll` does.
    bots.tell_kit();
    bots.tracker.launch_grenades(now, world.as_deref());
    if let Some(tactics) = bots.clocked_tactics() {
        tactics.hazards.advance(now);
    }
    let view = bots
        .tracker
        .view(&clock, &bots.match_wide_tuning().kin, world.as_deref());
    let viewed = Instant::now();
    let cpu_viewed = cpu_mark();
    let work_viewed = super::bench_work::totals();
    super::path::slowest::part("commander");
    let mut commanders: Vec<(Side, f32, [u64; super::bench_work::KINDS])> = Vec::new();
    let play = view.play_now(clock.match_runs);
    super::route_twins::phase(play == PlayNow::On, now);
    bots.commanders(play, &view, |bots, slot| {
        let side = bots.sides.state(slot).side();
        commander_teams |= 1 << column(side);
        let (a, before) = (Instant::now(), super::bench_work::totals());
        super::bench_work::set(super::bench_work::Who::Side(side));
        bots.commander(slot, &view, &mut notes);
        super::bench_work::set(super::bench_work::Who::Shared);
        if spike.is_some() {
            commanders.push((side, a.elapsed().as_secs_f32() * 1e6, work_since(&before)));
        }
    });
    let commanded = Instant::now();
    let cpu_commanded = cpu_mark();
    let mut think = 0.0;
    let mut rays = RayBudget::new(bots.match_wide_tuning().think.rays_per_poll);
    rays.thinks_left = bots.thinks_due(&view);
    // The poll's own loop (`Bots::each_bot`: the route-search queue's order, its poll and the searches under way),
    // each bot's think timed; the ticks are the rest of the loop, the searches under way with them (they are drive
    // work, as the drive's own searches are).
    let looped = Instant::now();
    let cpu_looped = cpu_mark();
    let work_looped = super::bench_work::totals();
    super::path::slowest::part("bots");
    let mut by_bot: Vec<BotTime> = Vec::new();
    let mut in_bots = 0.0;
    bots.each_bot(&view, |bots, index| {
        let a = Instant::now();
        let before = if spike.is_some() { Some(super::bench_work::totals()) } else { None };
        // While play is off: only rest.
        if bots.bots[index].as_ref().is_some_and(|bot| bot.may_act(play)) {
            bots.think(index, &view, &mut rays, &mut notes);
        }
        bots.sync_route_claim(index, now);
        let thought = a.elapsed();
        think += thought.as_secs_f64();
        // The spike lines' own timing only with them on: the bench's poll times stay as without them.
        let between = before.map(|before| (before, Instant::now(), super::bench_work::totals()));
        bots.ticks(index, play, &view, &mut made);
        bots.zone_walk_note(index, now, &mut notes);
        bots.nav_notes(index, &mut notes);
        bots.next_kit(index, play, now, &mut notes);
        let bot_us = a.elapsed().as_secs_f32() * 1e6;
        if top_bot.is_none_or(|(_, us)| bot_us > us) {
            top_bot = Some((index, bot_us));
        }
        if let Some((before, b, between)) = between {
            in_bots += a.elapsed().as_secs_f64();
            let bot = bots.bots[index].as_ref();
            by_bot.push(BotTime {
                index,
                team: bot.map_or(0, |b| b.side.byte()),
                play: bot.and_then(|b| b.playing.assignment.as_ref().map(|a| a.kind)),
                think_us: thought.as_secs_f32() * 1e6,
                think_work: std::array::from_fn(|k| (0..3).map(|r| between[r][k] - before[r][k]).sum()),
                ticks_us: b.elapsed().as_secs_f32() * 1e6,
                ticks_work: work_since(&between),
            });
        }
    });
    let ticks = looped.elapsed().as_secs_f64() - think;
    let cpu_end = cpu_mark();
    super::bench_work::set(super::bench_work::Who::Idle);
    super::path::slowest::part("outside a poll");
    bots.polls.record(clock.clock, &rays);
    let parts = [
        (viewed - started).as_secs_f64(),
        (commanded - viewed).as_secs_f64(),
        think,
        ticks,
    ];
    times.polls += 1;
    times.view += parts[0];
    times.commander += parts[1];
    times.think += parts[2];
    times.ticks += parts[3];
    for (worst, part) in times.worst.iter_mut().zip(parts) {
        *worst = worst.max(part as f32 * 1e6);
    }
    let whole_us = started.elapsed().as_secs_f32() * 1e6;
    times.each.push(whole_us);
    // [CPU] The same parts on the thread's CPU, read at the poll's own marks (the loop's thinks and parts by `bench_cpu`).
    let cpu_parts =
        [cpu_between(cpu_started, cpu_viewed), cpu_between(cpu_viewed, cpu_commanded), cpu_between(cpu_looped, cpu_end)];
    for (k, (cpu, named)) in cpu_parts.into_iter().enumerate() {
        times.cpu[k] += cpu;
        times.cpu_named[k] += named;
    }
    let cpu_us = cpu_between(cpu_started, cpu_end).0 * 1e6;
    times.cpu_each.push(cpu_us as f32);
    if times.worst_polls.len() < WORST_POLLS || times.worst_polls.last().is_some_and(|w| cpu_us > w.cpu_us) {
        use super::bench_cpu::Part;
        let (parts_end, searches_end) = (super::bench_cpu::peek(), super::path::searches());
        let own = |p: Part| {
            let (total, named) = (parts_end.0[p as usize] - parts_start.0[p as usize], parts_end.1[p as usize] - parts_start.1[p as usize]);
            total.saturating_sub(named) as f64 / 1e3
        };
        let stage = |k: usize| searches_end.stage_cpu_us[k] - searches_start.stage_cpu_us[k];
        let top = top_bot.map(|(index, us)| {
            let bot = bots.bots[index].as_ref();
            (index, bot.map_or(0, |b| b.side.byte()), bot.and_then(|b| b.playing.assignment.as_ref().map(|a| a.kind)), us)
        });
        WorstPoll::keep(
            &mut times.worst_polls,
            WorstPoll {
                at_ms: clock.clock,
                cpu_us,
                view_us: cpu_parts[0].0 * 1e6,
                commander_us: cpu_parts[1].0 * 1e6,
                commander_teams,
                commander_named_us: cpu_parts[1].1 * 1e6,
                loop_us: cpu_parts[2].0 * 1e6,
                think_own_us: own(Part::Think),
                queue_own_us: own(Part::Queue),
                lip_guard_own_us: own(Part::LipGuard),
                drive_rest_own_us: own(Part::Drive) - own(Part::LipGuard),
                input_own_us: own(Part::Input),
                slices_us: searches_end.spent_cpu_us - searches_start.spent_cpu_us,
                ended_by_stage_us: [stage(0), stage(1), stage(2), stage(3)],
                floors: searches_end.expanded - searches_start.expanded,
                pulls_us: searches_end.pull_cpu_us - searches_start.pull_cpu_us,
                kept_steps_us: super::body::kept_clock::bots_cpu_ns().saturating_sub(kept_start) as f64 / 1e3,
                top_bot: top,
            },
        );
    }
    if spike.is_some_and(|over| whole_us > over) {
        let us = |s: f64| s as f32 * 1e6;
        let loop_work = work_since(&work_looped);
        let bots_work: [u64; super::bench_work::KINDS] =
            std::array::from_fn(|k| by_bot.iter().map(|b| b.think_work[k] + b.ticks_work[k]).sum());
        let commanders_text: Vec<String> = commanders
            .iter()
            .map(|(side, t, work)| format!("{side} {t:.0} µs [{}]", work_text(*work)))
            .collect();
        eprintln!(
            "A276 spike at {} ms: poll {whole_us:.0} µs = view {:.0} [{}] + commander {:.0} ({}) + think {:.0} + ticks {:.0}; \
             between the bots (search slices) {:.0} µs [{}]",
            clock.clock,
            us(parts[0]),
            work_text(std::array::from_fn(|k| (0..3).map(|r| work_viewed[r][k] - work_start[r][k]).sum())),
            us(parts[1]),
            if commanders_text.is_empty() { "none".to_owned() } else { commanders_text.join(", ") },
            us(parts[2]),
            us(parts[3]),
            us(parts[2] + parts[3] - in_bots),
            work_text(std::array::from_fn(|k| loop_work[k] - bots_work[k])),
        );
        by_bot.sort_by(|a, b| (b.think_us + b.ticks_us).total_cmp(&(a.think_us + a.ticks_us)));
        for bot in by_bot.iter().take(4) {
            eprintln!(
                "  A276 bot {} team {} {:?}: think {:.0} µs [{}], ticks {:.0} µs [{}]",
                bot.index,
                bot.team,
                bot.play,
                bot.think_us,
                work_text(bot.think_work),
                bot.ticks_us,
                work_text(bot.ticks_work),
            );
        }
    }
    (made, notes)
}

/// The cost of the bots on the real maps, only with
/// `SRP_MAPDATA_DIR=<mapdata-dump files>` (and `SRP_BOT_ROUTES` for the
/// human routes): the stand-in game on a real map, polled every 5 ms as
/// the match server's loop does with nobody sending, each part of the poll
/// timed (the stand-in's own time not counted). `SRP_BENCH_SECONDS` sets
/// a match's length (240 s; 600 s is the owner's test, for the
/// `owner-test` counts of [`owner`]).
///
/// ```text
/// SRP_MAPDATA_DIR=<dir> SRP_BOT_ROUTES=<json> cargo test -p match-server --release real_bot_cost -- --ignored --nocapture
/// ```
pub(crate) fn real_bot_cost() {
    let Some(dir) = super::real_maps::dir() else {
        eprintln!("skipping: SRP_MAPDATA_DIR is not set");
        return;
    };
    let run = Run::read(dir);
    for &(level, mode) in &run.maps {
        let map = MapBench::build(&run, level, mode);
        run::audits(&map);
        for size in run.sizes(mode) {
            let mut m = MatchBench::open(&run, &map, size);
            // The stand-in players count in the bots' modules too: one scope over the match and its report.
            let counts = m.bots.counts();
            let _counting = counts.enter();
            play(&mut m);
            report::report(&mut m);
        }
    }
}

/// The match, 5 ms of its clock at a time: the stand-in's ticks due ([`tick::TICK`]), the world due, the bots' poll; until
/// its time limit, or its goal ([`MatchBench::goal_reached`]: Research's and the lone players', as live).
fn play(m: &mut MatchBench) {
    while m.clock < m.limit_ms && !m.goal_reached() {
        m.clock += 5;
        tick::give_late_map(m);
        while m.game.tick + TICK_MS <= m.clock {
            tick::tick(m);
        }
        world::give_world(m);
        poll::poll(m);
    }
}

/// The tier of the bench's bots (`SRP_BENCH_TIER`: 4-5, 6, 9-10 or 13-15; the
/// lowest when unset), as the lobby gives a match's bots the equipment of its
/// players' gear level (`BotTier::of_gear`).
pub(crate) fn bench_tier() -> survarium::v026g::loadouts::BotTier {
    match bench_settings().var("SRP_BENCH_TIER") {
        Ok(tier) if !tier.is_empty() => serde_json::from_value(serde_json::Value::String(tier))
            .expect("SRP_BENCH_TIER: 4-5, 6, 9-10 or 13-15"),
        _ => survarium::v026g::loadouts::BotTier::default(),
    }
}

/// [A278] A run of two tunings (`SRP_BENCH_ONE_SIDE`, or the two arms of `SRP_BENCH_ARMS`) that set a match-wide key apart is refused: the match takes
/// every match-wide key from team 0's tuning (`SideStates::match_wide`, the list in `match_wide.rs`), so one
/// side's value would run for both, and its two runs (team 0 the ON arm, then the OFF arm) would not be alike but for what is
/// under test. A278 found all_off's `think.search_queue: first_come` serving team 0 (the OFF side) first in every such run
/// that gave team 0 the OFF arm: the ON team was starved of route searches 3.1 times as often. The message names every key
/// with both sides' values; a by-side OFF arm sets them to the ON arm's.
fn one_sided_refusal(settings: &BenchSettings) -> Option<String> {
    if !two_tunings(settings) {
        return None;
    }
    let differences =
        super::match_wide::match_wide_differences(&tuning_from(settings, false), &tuning_from(settings, true));
    (!differences.is_empty()).then(|| {
        let keys: Vec<String> =
            differences.iter().map(|(key, zero, one)| format!("{key} (team 0 {zero}, team 1 {one})")).collect();
        format!(
            "SRP_BENCH_TUNING and SRP_BENCH_SIDE1_TUNING set {} match-wide key(s) apart, which the match \
             takes from team 0's tuning alone (SideStates::match_wide): {}. Give both sides the same value (a by-side OFF arm \
             sets them to the ON arm's).",
            keys.len(),
            keys.join("; ")
        )
    })
}

/// The bots' rusher kit as the run has it, in a line (like the game data's):
/// the setting and what the data lets the tier's rusher wear.
/// Once per run, before the matches (`switches ON <section>:`, `switches OFF <section>:`, `switch values <section>:`, `changed numbers <section>:`, `data files:`,
/// `env switches:`, `bench models:`): what the bots of this run have on and off, the data they read and the stand-in's
/// models, so a switch left off, or a model nobody set, shows in the log at once. Team 1's block (`side1 ...`) follows when
/// `SRP_BENCH_ONE_SIDE` or `SRP_BENCH_ARMS` gives it a tuning of its own. Logging only.
fn say_the_switches() {
    let settings = bench_settings();
    for line in bench_tuning().switch_report().lines() {
        eprintln!("{line}");
    }
    if two_tunings(settings) {
        for line in bench_tuning_of(true).switch_report().lines() {
            eprintln!("side1 {line}");
        }
    }
    let patch = settings.var("SRP_BENCH_TUNING").unwrap_or_default();
    let tuning = if patch.trim().is_empty() {
        "tuning=defaults+lists".to_owned()
    } else {
        format!("tuning=SRP_BENCH_TUNING ({} bytes, {})", patch.len(), crate::v026g::bots::switch_log::bytes_sha(patch.as_bytes()))
    };
    let mapdata = settings.var_os("SRP_MAPDATA_DIR").map(std::path::PathBuf::from);
    eprintln!(
        "{}",
        crate::v026g::bots::switch_log::data_files(
            &tuning,
            settings.var_os("SRP_BOT_ROUTES").as_deref(),
            settings.var_os("SRP_BOT_LEAVES").as_deref(),
            settings.var_os("SRP_BOT_GRASS").as_deref(),
            mapdata.as_deref(),
        )
    );
    eprintln!("{}", crate::v026g::bots::switch_log::env_switches());
    eprintln!("{}", super::settings::models_line(settings));
    eprintln!("{}", HitVolume::bench().scatter_line());
}

fn say_the_rusher_kit() {
    let tier = bench_tier();
    let asked = bench_rusher_kits().of(tier);
    let worn = bench_equipment().rusher;
    if tier == survarium::v026g::loadouts::BotTier::Low {
        eprintln!("rusher kit: tier {tier} has the one kit (mp_153)");
    } else if asked == worn {
        eprintln!("rusher kit: tier {tier} `{}`", worn.name());
    } else {
        eprintln!(
            "rusher kit: tier {tier} asked `{}`, THE GAME DATA LACKS ITS ITEMS: the old kit `{}`",
            asked.name(),
            worn.name()
        );
    }
}

/// The kit the rusher bots of the bench wear (`SRP_BENCH_RUSHER`, as the
/// lobby's `SRP_PVB_RUSHER_KIT`: one word or a kit a tier; the old table
/// when unset), and whether every bot wears the top players' respirator of its tier (`SRP_BENCH_MASKS=top`,
/// as the lobby's `SRP_PVB_MASKS`; none when unset).
pub(crate) fn bench_rusher_kits() -> survarium::v026g::loadouts::RusherKits {
    use survarium::v026g::loadouts::{Masks, RusherKits};
    let mut kits = match bench_settings().var("SRP_BENCH_RUSHER") {
        Ok(text) if !text.is_empty() => {
            RusherKits::parse(&text).unwrap_or_else(|why| panic!("SRP_BENCH_RUSHER: {why}"))
        }
        _ => RusherKits::default(),
    };
    if let Ok(text) = bench_settings().var("SRP_BENCH_MASKS") {
        kits.masks = Masks::parse(&text).unwrap_or_else(|why| panic!("SRP_BENCH_MASKS: {why}"));
    }
    kits
}

/// The equipment of the bench's bots: their tier (`SRP_BENCH_TIER`) and the
/// kit that tier's rusher wears (`SRP_BENCH_RUSHER`) in the game data the
/// run is on.
pub(crate) fn bench_equipment() -> survarium::v026g::loadouts::BotEquipment {
    survarium::v026g::loadouts::BotEquipment::of(bench_tier(), bench_rusher_kits())
}

/// The bench's bots in `seats` as the lobby and the match server have them:
/// the lobby's roles for the roster (`loadouts::bot_roles`, each team's k-th
/// bot `BotRole::nth(k)`; lone players', as one team's), each bot's profile as the lobby builds it
/// (`loadouts::bot_profile`, the role's three kits of `equipment`), and the
/// role and equipment read back from the profile with
/// `loadouts::bot_equipment_of`, as `game/driven.rs` does for a match's
/// `Bots::new_with` and `with_issued_kits`. One home each, so the bench and a live
/// match cannot drift: a bot carries what the lobby gives it, not a
/// lowest-tier kit in every tier.
pub(crate) struct BenchRoster {
    /// Who each bot is, as its place in a match has it (`registry::Place::bot_identity`).
    pub(crate) identities: Vec<Option<BotIdentity>>,
    /// What each bot's profile carries of upgrades ([`Upgrades`]).
    pub(crate) upgrades: Vec<Upgrades>,
    /// The frag grenades each of a bot's three kits holds and has in store (the profile's `count` and `stored` of its grenade pockets),
    /// by place; none for a place of no role.
    pub(crate) grenades: Vec<[standin_grenade::KitGrenades; 3]>,
    /// Each bot's profile, built with its team's pocket store (`kit.pocket_store` of its tuning).
    pub(crate) profiles: Vec<survarium::v026g::match_msgs::static_info::MatchProfile>,
}

/// What a bot's profile carries of upgrades (`loadouts::BOT_UPGRADES`, on with `SRP_BOT_UPGRADES`): the items of the profile
/// that wear a modification, and the speed level its first kit gives (`bot_skills::profile_movement_level`, the level the
/// match server hands its bots' tracker in `game/driven.rs`). This is what the profiles hold: the bench's stand-in does not
/// use it when `SRP_BENCH_STAND_IN_LEVEL` is on, its default (`standin_level.rs`; `off`: the bodies move at the nominal speed, and `Bots::set_speed_levels`
/// is not called), so a bot's moves do not change with it here. It says that an arm which turns the upgrades on has them on, and how
/// fast the profiles say they run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Upgrades {
    pub(crate) items: u32,
    pub(crate) level: Option<f32>,
}

impl Upgrades {
    pub(crate) fn of(profile: &survarium::v026g::match_msgs::static_info::MatchProfile) -> Self {
        Self {
            items: profile
                .items
                .iter()
                .filter(|item| item.modifications.iter().any(|&(_, defect)| !defect))
                .count() as u32,
            level: survarium::v026g::bot_skills::profile_movement_level(profile, 0),
        }
    }
}

/// The bots' upgrades of a match, for its `upgrades:` line and the `upgrades` key of its sums: the items that wear
/// upgrades, the bots that have one, and the mean speed level of the bots' first kits.
pub(crate) fn upgrades_summary(upgrades: &[Upgrades]) -> serde_json::Value {
    let levels: Vec<f32> = upgrades.iter().filter_map(|u| u.level).collect();
    let mean = if levels.is_empty() { 0.0 } else { levels.iter().sum::<f32>() / levels.len() as f32 };
    serde_json::json!({
        "items": upgrades.iter().map(|u| u.items).sum::<u32>(),
        "bots": upgrades.iter().filter(|u| u.items > 0).count(),
        "of": upgrades.len(),
        "level_mean": (f64::from(mean) * 1000.0).round() / 1000.0,
    })
}

/// The frag grenades a kit starts a life with and has in store: the units and the store of its pocket items that are a frag by the
/// game data (a smoke is no blast; the stand-in explodes frags only).
fn frag_pockets(kit: &survarium::v026g::loadouts::Loadout) -> standin_grenade::KitGrenades {
    let dictionary = survarium::v026g::dictionary::Dictionary::shared();
    kit.items
        .iter()
        .filter(|item| survarium::v026g::loadouts::POCKET_SLOTS.contains(&item.slot))
        .filter(|item| dictionary.item(item.dict_id).is_some_and(|i| super::arc::Grenade::named(&i.name).is_some()))
        .fold(standin_grenade::KitGrenades::default(), |sum, item| standin_grenade::KitGrenades {
            count: sum.count + item.count,
            stored: sum.stored + item.stored,
        })
}

/// What each bench body's throw keys throw: its profile's pockets, read as a server bot's
/// ([`super::live_grenades::Throws::of_profile`]), with the kit-in-use rule of the match-wide tuning (`avoid.kit_in_use`).
pub(crate) fn bench_throws(
    roster: &BenchRoster,
    _tunings: &super::tuning::CrewTunings,
) -> Vec<super::live_grenades::Throws> {
    use super::live_grenades::{Player, Throws};
    roster
        .profiles
        .iter()
        .map(|profile| Throws::of_profile(profile, Player::Bot, true))
        .collect()
}

pub(crate) fn bench_roster(
    seats: &[Seat],
    equipment: survarium::v026g::loadouts::BotEquipment,
    tunings: &super::tuning::CrewTunings,
) -> BenchRoster {
    use survarium::v026g::loadouts::{bot_equipment_of, bot_profile_kit, bot_roles};
    let teams: Vec<u8> = seats.iter().map(|seat| seat.side.byte()).collect();
    let profiles: Vec<_> = seats
        .iter()
        .zip(bot_roles(&teams))
        .enumerate()
        .map(|(n, (seat, role))| {
            let _kit = team_kit_scope(seat.side);
            bot_profile_kit(n + 1, seat.side.byte(), role, equipment, tunings.of(seat.crew).kit.pockets())
        })
        .collect();
    let bots: Vec<_> = profiles.iter().map(bot_equipment_of).collect();
    BenchRoster {
        grenades: bots
            .iter()
            .zip(seats)
            .map(|(bot, seat)| {
                let _kit = team_kit_scope(seat.side);
                bot.map_or([standin_grenade::KitGrenades::default(); 3], |(equipment, role)| {
                    let kits = survarium::v026g::loadouts::bot_kits_kit(equipment, role, tunings.of(seat.crew).kit.pockets());
                    std::array::from_fn(|k| frag_pockets(kits[k]))
                })
            })
            .collect(),
        profiles: profiles.clone(),
        upgrades: profiles.iter().map(Upgrades::of).collect(),
        identities: bots.iter().map(|bot| bot.map(|(equipment, role)| BotIdentity { equipment, role })).collect(),
    }
}

/// The bench's bots are the lobby's: for each team size and tier, each team's
/// k-th bot has the role `BotRole::nth(k)` and the tier, and carries the tier's
/// kits of its role (not the lowest tier's in every tier, as when the bench
/// gave no roles).
#[test]
pub(crate) fn the_bench_bots_are_the_lobbys_by_role_and_tier() {
    use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits, bot_profile};
    for per_team in [1usize, 4, 8, 10] {
        let teams: Vec<u8> = (0..2 * per_team).map(|p| u8::from(p >= per_team)).collect();
        for tier in BotTier::ALL {
            let equipment = BotEquipment::of(tier, RusherKits::default());
            let roster = bench_roster(&Seat::of_teams(&teams), equipment, &super::tuning::CrewTunings::new(Arc::new(Tuning::default())));
            let mut bots = Bots::new_with(
                0xBE7C,
                crate::v026g::bots::objective::Mode::Teams(crate::v026g::bots::objective::TeamMode::Batteries),
                6,
                &Side::of_bytes(&teams),
                &vec![true; teams.len()],
                &roster.identities,
                super::tuning::CrewTunings::new(Arc::new(Tuning::default())),
                Trace::none(0),
            )
            .with_issued_kits(&roster.identities, &roster.profiles, None)
            .expect("a bot can use every issued kit");
            let mut on_team = [0usize; 2];
            for (place, &team) in teams.iter().enumerate() {
                let role = BotRole::nth(on_team[usize::from(team)]);
                on_team[usize::from(team)] += 1;
                // The bot carries the tier's kits of its role
                // (the rusher's kit is read back as the lobby gave it; the
                // flanker's, where another kit makes the same bot, may not
                // be).
                let BotIdentity { equipment: read, role: read_role } = roster.identities[place].expect("a bot of the lobby's");
                assert_eq!(read_role, role, "{per_team} {tier} place {place}");
                assert_eq!(read.tier, tier, "{per_team} {tier} place {place}");
                if role == BotRole::Rusher {
                    assert_eq!(read, equipment, "{per_team} {tier} place {place}");
                }
                let want = Arms::kits_of(read, role);
                let bot = bots.bots[place].as_mut().expect("a bot");
                assert_eq!(bot.gear.kits.len(), want.len(), "{tier} {role}");
                for (kit, want) in bot.gear.kits.iter().zip(&want) {
                    assert_eq!(kit.expect("a kit of the role").arms, *want, "{tier} {role}");
                }
                // Its first kit's weapon is the lobby profile's weapon in slot 7.
                let profile = bot_profile(place + 1, team, role, equipment);
                let slot = profile.kits[0].slots[7].expect("a weapon in slot 7");
                let weapon = survarium::v026g::dictionary::Dictionary::shared()
                    .item_named(bot.reflex.held_gun().item)
                    .expect("the weapon is an item")
                    .dict_id;
                assert_eq!(profile.items[usize::from(slot.0)].dict_id, weapon, "{tier} {role}");
            }
        }
    }
}


#[cfg(test)]
mod tuning_tests {
    use super::*;

    /// The bench's tuning before it was parsed once from JSON: the same switches, each set on the typed
    /// tuning. Kept to show that the one parse gives what it gave.
    fn reference(settings: &BenchSettings, side1: bool) -> Tuning {
        let var = |name: &str| {
            let prefix = if side1 { "SRP_BENCH_SIDE1_" } else { "SRP_BENCH_" };
            settings.var(&format!("{prefix}{name}"))
        };
        let mut tuning = Tuning::bench();
        // The battery cheat instead of the fair battery knowledge.
        if settings.flag("SRP_BENCH_CHEAT") {
            tuning.cheats.batteries = true;
        }
        if let Some(m) = settings.number("SRP_BENCH_BATTERY_SIGHT_M")
        {
            tuning.sense.battery_sight_m = m;
        }
        if let Some(m) = settings.number("SRP_BENCH_FRIEND_NEAR_M")
        {
            tuning.aim.friends.near_m = m;
        }
        // Teammates this far past the target count
        // (`FriendlyFireTuning::past_target_m`).
        if let Some(m) = settings.number("SRP_BENCH_FF_PAST_M")
        {
            tuning.aim.friends.past_target_m = m;
        }
        // A teammate this near in front blocks whatever his angle
        // (`FriendlyFireTuning::touch_m`; 0 off).
        if let Some(m) = settings.number("SRP_BENCH_FF_TOUCH_M")
        {
            tuning.aim.friends.touch_m = m;
        }
        if let Some(ms) = settings.number("SRP_BENCH_FF_LEAD_MS")
        {
            tuning.aim.friends.lead_extra_ms = ms;
        }
        // Collect's and Intercept's numbers: `name=value,...`.
        for (name, kind) in [
            ("COLLECT", super::plays::PlayKind::Collect),
            ("INTERCEPT", super::plays::PlayKind::Intercept),
            ("RAID", super::plays::PlayKind::Raid),
            ("BUDDY", super::plays::PlayKind::Buddy),
            ("TRADE", super::plays::PlayKind::Trade),
            ("ROAM", super::plays::PlayKind::Roam),
            ("CUT", super::plays::PlayKind::Cut),
            ("HOLDEXIT", super::plays::PlayKind::HoldExit),
            ("CROSSFIRE", super::plays::PlayKind::Crossfire),
            ("PAIRUP", super::plays::PlayKind::PairUp),
        ] {
            let Ok(numbers) = var(name) else {
                continue;
            };
            let play = tuning
                .plays
                .entry(kind)
                .or_insert_with(|| super::plays::default_tuning(kind));
            for pair in numbers.split(',').filter(|p| !p.is_empty()) {
                let (name, value) = pair
                    .split_once('=')
                    .unwrap_or_else(|| panic!("SRP_BENCH_{name}: name=value"));
                play.numbers
                    .insert(name.to_owned(), value.parse().expect("a number"));
            }
        }
        // The reflex's numbers (`CombatTuning`): `name=json,...` (`;` between
        // them when a value has a comma).
        if let Ok(numbers) = var("COMBAT") {
            let mut combat = serde_json::to_value(&tuning.aim.combat).unwrap();
            let sep = if numbers.contains(';') { ';' } else { ',' };
            for pair in numbers.split(sep).filter(|p| !p.is_empty()) {
                let (name, value) = pair.split_once('=').expect("SRP_BENCH_COMBAT: name=value");
                combat[name] = serde_json::from_str(value).expect("SRP_BENCH_COMBAT: a JSON value");
            }
            tuning.aim.combat = serde_json::from_value(combat).expect("SRP_BENCH_COMBAT: known names");
        }
        // The aim's own numbers (`AimTuning`: `range_m`, `fire_within_deg`,
        // `pause_ms`, ...), as `SRP_BENCH_COMBAT`'s.
        if let Ok(numbers) = var("AIM") {
            let mut aim = serde_json::to_value(&tuning.aim).unwrap();
            let sep = if numbers.contains(';') { ';' } else { ',' };
            for pair in numbers.split(sep).filter(|p| !p.is_empty()) {
                let (name, value) = pair.split_once('=').expect("SRP_BENCH_AIM: name=value");
                aim[name] = serde_json::from_str(value).expect("SRP_BENCH_AIM: a JSON value");
            }
            tuning.aim = serde_json::from_value(aim).expect("SRP_BENCH_AIM: known names");
        }
        // The senses' numbers (`SenseTuning`), as `SRP_BENCH_COMBAT`'s.
        if let Ok(numbers) = var("SENSE") {
            let mut sense = serde_json::to_value(&tuning.sense).unwrap();
            for pair in numbers.split(',').filter(|p| !p.is_empty()) {
                let (name, value) = pair.split_once('=').expect("SRP_BENCH_SENSE: name=value");
                sense[name] = serde_json::from_str(value).expect("SRP_BENCH_SENSE: a JSON value");
            }
            tuning.sense = serde_json::from_value(sense).expect("SRP_BENCH_SENSE: known names");
        }
        if let Ok(floors) = settings.var("SRP_BENCH_SEARCH_FLOORS") {
            tuning.think.search_floors_per_poll = if floors == "max" {
                u32::MAX
            } else {
                floors
                    .parse()
                    .expect("SRP_BENCH_SEARCH_FLOORS: a number or max")
            };
        }
        tuning
    }

    fn settings(pairs: &[(&str, &str)]) -> BenchSettings {
        BenchSettings::from_pairs(pairs)
    }

    /// [A278] A one-sided run whose sides set a match-wide key apart is refused, the key named with both values; a per-team
    /// key apart is the head-to-head itself and runs; a run that is not one-sided is not checked.
    #[test]
    fn a_one_sided_run_is_refused_when_its_sides_differ_in_a_match_wide_key() {
        let apart = settings(&[
            ("SRP_BENCH_ONE_SIDE", "1"),
            ("SRP_BENCH_SIDE1_TUNING", r#"{"think": {"rays_per_poll": 20}, "grid": {"jump_window_cut": true}}"#),
        ]);
        let refusal = one_sided_refusal(&apart).expect("refused");
        assert!(refusal.contains("think.rays_per_poll (team 0 400, team 1 20)"), "{refusal}");
        assert!(refusal.contains("grid.jump_window_cut"), "{refusal}");
        assert!(refusal.contains("2 match-wide key(s)"), "{refusal}");
        let per_team = settings(&[("SRP_BENCH_ONE_SIDE", "1"), ("SRP_BENCH_SIDE1_TUNING", r#"{"perch": {"hold_share": 0.3}}"#)]);
        assert_eq!(one_sided_refusal(&per_team), None);
        let arms = settings(&[("SRP_BENCH_ARMS", "by-place"), ("SRP_BENCH_SIDE1_TUNING", r#"{"think": {"rays_per_poll": 20}}"#)]);
        assert!(one_sided_refusal(&arms).is_some_and(|refusal| refusal.contains("think.rays_per_poll")), "two arms of a room too");
        let match_only = settings(&[("SRP_BENCH_SIDE1_TUNING", r#"{"think": {"rays_per_poll": 20}}"#)]);
        assert_eq!(one_sided_refusal(&match_only), None, "not one-sided: SIDE1 is not read");
    }

    /// `SRP_BENCH_SIGHT_HOLD` picks the hold; default matches [`Tuning::bench`].
    #[test]
    fn the_sight_hold_setting_picks_the_hold() {
        let on = tuning_from(&settings(&[]), false);
        let hold = super::super::know::SIGHT_HOLD_MS;
        assert_eq!(on.cheats.sight_hold_ms, hold);
        assert_eq!(on, Tuning::bench());
        let mut off = Tuning::bench();
        off.cheats.sight_hold_ms = 0;
        let patched = settings(&[("SRP_BENCH_TUNING", r#"{"cheats":{"sight_hold_ms":0}}"#)]);
        assert_eq!(tuning_from(&patched, false), off);
        let with_hold = |hold: &str| {
            tuning_from(&settings(&[("SRP_BENCH_SIGHT_HOLD", hold)]), false).cheats
        };
        assert_eq!(with_hold("250").sight_hold_ms, 250);
        assert_eq!(with_hold("think").sight_hold_ms, hold);
        assert_eq!(with_hold("0").sight_hold_ms, 0);
    }

    /// Every older switch gives the tuning it gave, for team 0 and for team 1.
    #[test]
    fn every_older_switch_gives_the_tuning_it_gave() {
        let cases: Vec<Vec<(&str, &str)>> = vec![
            vec![],
            vec![("SRP_BENCH_CHEAT", "")],
            vec![("SRP_BENCH_BATTERY_SIGHT_M", "12.5"), ("SRP_BENCH_FRIEND_NEAR_M", "0.8")],
            vec![
                ("SRP_BENCH_FF_PAST_M", "3"),
                ("SRP_BENCH_FF_TOUCH_M", "0"),
                ("SRP_BENCH_FF_LEAD_MS", "40"),
            ],
            vec![("SRP_BENCH_COLLECT", "look_weight=0.5,search_weight=0.3"), ("SRP_BENCH_CUT", "weight_tdm=0.4")],
            vec![("SRP_BENCH_COMBAT", "range_floor_rifle_m=70")],
            vec![("SRP_BENCH_COMBAT", "hide_m=[1,2];range_floor_rifle_m=70")],
            vec![("SRP_BENCH_AIM", "wander_s=3;burst_ms=[10,20]")],
            vec![("SRP_BENCH_SENSE", "touch_m=1.5")],
            vec![("SRP_BENCH_SEARCH_FLOORS", "max")],
            vec![("SRP_BENCH_SEARCH_FLOORS", "100")],
            vec![
                ("SRP_BENCH_SIDE1_COMBAT", "range_floor_rifle_m=65"),
                ("SRP_BENCH_SIDE1_CUT", "weight_tdm=0.4"),
                ("SRP_BENCH_COMBAT", "range_floor_rifle_m=70"),
            ],
        ];
        for pairs in &cases {
            let s = settings(pairs);
            for side1 in [false, true] {
                assert_eq!(tuning_from(&s, side1), reference(&s, side1), "{pairs:?} side1 {side1}");
            }
        }
        // And the defaults come back from their JSON as they are.
        assert_eq!(tuning_from(&settings(&[]), false), Tuning::bench());
    }

    /// No bench run has the skill follow the score unless its patch or the setting for it says so, for either crew; and that is all that a
    /// bench run's start changes of the defaults.
    #[test]
    fn a_bench_run_has_no_skill_by_the_score_unless_it_is_asked_for() {
        let parts = |tuning: Tuning| (tuning.skill.score.behind_gain, tuning.skill.score.ahead_loss);
        assert_eq!(parts(Tuning::default()), (0.3, 0.2), "the live matches have it");
        let mut on = Tuning::bench();
        on.skill.score = Tuning::default().skill.score;
        assert_eq!(on, Tuning::default());
        let other = r#"{"skill": {"step": 0.2}}"#;
        let asked = r#"{"skill": {"score": {"behind_gain": 0.3}}}"#;
        for (side1, name) in [(false, "SRP_BENCH_TUNING"), (true, "SRP_BENCH_SIDE1_TUNING")] {
            assert_eq!(parts(tuning_from(&settings(&[]), side1)), (0.0, 0.0), "{name}");
            assert_eq!(parts(tuning_from(&settings(&[(name, other)]), side1)), (0.0, 0.0), "{name}");
            assert_eq!(parts(tuning_from(&settings(&[(name, asked)]), side1)), (0.3, 0.0), "{name}");
            assert_eq!(tuning_from(&settings(&[("SRP_BENCH_SCORE_SKILL", "on")]), side1), Tuning::default(), "{name}");
        }
    }

    /// The patch does what the older switches do, for team 0 and (by its own name) for team 1, and wins
    /// over them when both name a thing.
    #[test]
    fn the_patch_is_the_older_switches_in_one_setting() {
        let patch = r#"{"aim": {"combat": {"range_floor_rifle_m": 65.0}},
                        "plays": {"cut": {"numbers": {"weight_tdm": 0.5}}}}"#;
        let by_patch = tuning_from(&settings(&[("SRP_BENCH_TUNING", patch)]), false);
        let by_switches = tuning_from(
            &settings(&[
                ("SRP_BENCH_COMBAT", "range_floor_rifle_m=65"),
                ("SRP_BENCH_CUT", "weight_tdm=0.5"),
            ]),
            false,
        );
        assert_eq!(by_patch, by_switches);
        assert_ne!(by_patch, Tuning::bench());
        // The keys of the fields that moved into a section (`tuning/legacy.rs`) still work in a patch, and are the new ones.
        let old = tuning_from(
            &settings(&[("SRP_BENCH_TUNING", r#"{"hazard_margin": 2.5}"#)]),
            false,
        );
        let new = tuning_from(
            &settings(&[(
                "SRP_BENCH_TUNING",
                r#"{"hazard": {"margin_m": 2.5}}"#,
            )]),
            false,
        );
        assert_eq!(old, new);
        assert_eq!(old.hazard.margin_m.get(), 2.5);
        // Team 1 reads its own patch only.
        let side1 = tuning_from(&settings(&[("SRP_BENCH_SIDE1_TUNING", patch)]), true);
        assert_eq!(side1, by_patch);
        assert_eq!(tuning_from(&settings(&[("SRP_BENCH_SIDE1_TUNING", patch)]), false), Tuning::bench());
        // The patch wins over an older switch naming the same thing.
        let both = tuning_from(
            &settings(&[("SRP_BENCH_COMBAT", "range_floor_rifle_m=70"), ("SRP_BENCH_TUNING", patch)]),
            false,
        );
        assert_eq!(both.aim.combat.range_floor_rifle_m, 65.0);
        // A patch changes only what it names, and keeps what an older switch set elsewhere.
        let kept = tuning_from(
            &settings(&[
                ("SRP_BENCH_COMBAT", "range_floor_rifle_m=70"),
                ("SRP_BENCH_TUNING", r#"{"aim":{"combat":{"range_floor_smg_m":45.0}}}"#),
            ]),
            false,
        );
        assert_eq!(kept.aim.combat.range_floor_rifle_m, 70.0);
        assert_eq!(kept.aim.combat.range_floor_smg_m, 45.0);
    }

    /// A name the tuning does not have, a value of the wrong kind, a value its limits refuse, and text
    /// that is not JSON each refuse the run.
    #[test]
    fn a_patch_that_is_wrong_refuses_the_run() {
        for bad in [
            r#"{"aim": {"combat": {"no_such_switch": true}}}"#,
            r#"{"hazard_margin": "yes"}"#,
            r#"{"sense": {"view_deg": 0}}"#,
            "{not json",
        ] {
            let refused = std::panic::catch_unwind(|| tuning_from(&settings(&[("SRP_BENCH_TUNING", bad)]), false));
            assert!(refused.is_err(), "{bad}");
        }
        // An older switch with a name the tuning lacks is refused too.
        let refused = std::panic::catch_unwind(|| tuning_from(&settings(&[("SRP_BENCH_SENSE", "no_such=1")]), false));
        assert!(refused.is_err());
    }
}

/// A profile with the bots' upgrades on has items that wear modifications and a higher speed level than the plain
/// one; a plain profile has no item that does.
#[test]
fn a_profile_with_upgrades_counts_its_modified_items_and_its_speed_level() {
    use survarium::v026g::dictionary::Dictionary;
    use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits, bot_kits_in};
    use survarium::v026g::match_msgs::static_info::MatchProfile;
    let equipment = BotEquipment::of(BotTier::High, RusherKits::default());
    let profile = |upgrades: bool| {
        let kits = bot_kits_in(equipment, BotRole::Flanker, false, upgrades);
        let kits: Vec<&_> = kits.iter().collect();
        MatchProfile::from_loadouts(
            "BOT",
            0,
            &kits,
            survarium::v026g::bot_skills::bot_modifiers(&kits),
            Dictionary::shared(),
            1,
        )
    };
    let (plain, worn) = (Upgrades::of(&profile(false)), Upgrades::of(&profile(true)));
    assert_eq!(plain.items, 0);
    assert!(worn.items >= 1, "{worn:?}");
    assert!(worn.level > plain.level, "{worn:?} against {plain:?}");
    let summary = upgrades_summary(&[plain, worn, Upgrades { items: 0, level: None }]);
    assert_eq!(summary["items"], worn.items);
    assert_eq!((summary["bots"].as_u64(), summary["of"].as_u64()), (Some(1), Some(3)));
    let mean = (plain.level.unwrap() + worn.level.unwrap()) / 2.0;
    assert!((summary["level_mean"].as_f64().unwrap() - f64::from(mean)).abs() < 0.001, "{summary}");
    assert_eq!(upgrades_summary(&[])["level_mean"], 0.0);
}
