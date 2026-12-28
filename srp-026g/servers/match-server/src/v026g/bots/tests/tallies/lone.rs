//! What a match of lone players is measured by beside the tallies every match has: the bench's `lone sums:` line ([`LoneTally::json`]),
//! by crew and by place, in whole counts and seconds, so that a reader pools cells before it divides. The limits it is held to are
//! `scripts/bot-bench/baseline.md`'s.

use std::collections::{BTreeMap, VecDeque};

use super::super::standin::KillWith;
use super::super::standin_catch::CatchRule;
use super::super::standin_ffa::{Goal, LoneRule};
use super::super::standin_race::{BatteryLifeEnd, Miss, RaceRule};
use super::super::standin_traps::Event as TrapEvent;
use super::fight_tally::ShotFact;
use super::lone_dial::DialTally;
use super::*;
use survarium::v026g::loadouts::BotTier;

/// A life that ends so soon after its spawn is a short one, ms.
const SHORT_LIFE_MS: u32 = 10_000;
/// A life has left the place where it began once it went so far from it, m.
const LEFT_M: f32 = 3.0;
/// The bots that fired on a body so long before its death, ms, and how many of them make it a death to a pile.
const PILE_MS: u32 = 2_000;
const PILE: usize = 3;

/// The life a place is in, or the last one it was in.
#[derive(Clone, Copy, Debug, Default)]
struct Life {
    alive: bool,
    spawned: u32,
    from: Vec3,
    /// It went [`LEFT_M`] from where it began.
    left: bool,
    /// It stood on a floor of the grid, and on one with a walk back to the map's main area (`WalkGrid::returns`).
    stood: bool,
    led_back: bool,
    /// Its bot was out of rounds at the last tick.
    dry: bool,
    /// What its bot named the life before by (`BotLife::life_key`): it knows of this one once it has named it anew, at the first world
    /// that shows it.
    named_before: u64,
    /// Its bot has had no play since then.
    idle_since: Option<u32>,
}

impl Life {
    /// It stands on the floor `node`. Whether it began on one that leads nowhere: true at the first floor of such a life.
    fn stand(&mut self, grid: &mapdata::WalkGrid, node: mapdata::NodeId) -> bool {
        let (first, back) = (!self.stood, grid.returns(node));
        self.stood = true;
        self.led_back |= back;
        first && !back
    }

    /// Whether it was stranded, `at` its end or the match's: it lived for [`SHORT_LIFE_MS`] and no floor it stood on leads back to the
    /// map, however far it walked there. A fight on the spot, or a zone that shuts the way for a while, strands nobody.
    fn stranded(&self, at: u32) -> bool {
        !self.led_back && at.saturating_sub(self.spawned) >= SHORT_LIFE_MS
    }
}

/// What is counted of a place, and, summed, of a crew.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Counts {
    living_ticks: u32,
    lives: u32,
    lives_ended: u32,
    short_lives: u32,
    stranded: u32,
    /// The lives that began on a floor that leads nowhere: a map with such a point shows them here, or [`Life::stranded`] is blind.
    closed_spawns: u32,
    /// The lives still within [`LEFT_M`] of where they began after [`SHORT_LIFE_MS`].
    slow_to_leave: u32,
    dry_deaths: u32,
    piled_deaths: u32,
    /// Living ticks with no enemy in the bot's memory.
    no_enemy_ticks: u32,
    /// The times a bot that knows it lives had no play for longer than its commander's period, and the longest it had none, ms.
    no_play_runs: u32,
    no_play_ms_max: u32,
    /// Shots, with a target or without.
    shots: u32,
    /// The traps the bots laid, and those of them that lie at a solo point: within the radius they keep clear
    /// (`TrapTuning::lone_clear_m`). The stand-in human's are not counted: he lays his where live players do.
    traps_laid: u32,
    traps_near_spawn: u32,
    /// The lives the bots gave up, stuck beyond doubt (`stuck::Nowhere`).
    gave_up: u32,
}

impl Counts {
    fn add(&mut self, other: &Self) {
        let Self {
            living_ticks, lives, lives_ended, short_lives, stranded, closed_spawns, slow_to_leave, dry_deaths, piled_deaths, no_enemy_ticks, no_play_runs, no_play_ms_max,
            shots, traps_laid, traps_near_spawn, gave_up,
        } = *other;
        self.living_ticks += living_ticks;
        self.lives += lives;
        self.lives_ended += lives_ended;
        self.short_lives += short_lives;
        self.stranded += stranded;
        self.closed_spawns += closed_spawns;
        self.slow_to_leave += slow_to_leave;
        self.dry_deaths += dry_deaths;
        self.piled_deaths += piled_deaths;
        self.no_enemy_ticks += no_enemy_ticks;
        self.no_play_runs += no_play_runs;
        self.no_play_ms_max = self.no_play_ms_max.max(no_play_ms_max);
        self.shots += shots;
        self.traps_laid += traps_laid;
        self.traps_near_spawn += traps_near_spawn;
        self.gave_up += gave_up;
    }
}

/// The counts of one match of lone players.
#[derive(Debug)]
pub(crate) struct LoneTally {
    lives: Vec<Life>,
    counts: Vec<Counts>,
    /// The shots at a body in the last [`PILE_MS`]: the tick, the shooter, his target.
    fired: VecDeque<(u32, Place, Place)>,
    /// The tier of the match's bots.
    tier: BotTier,
    /// The stand-in human, and the bots' shots with a target: all of them, and those at him.
    human: Option<Place>,
    bot_shots: [u32; 2],
    /// The most commander passes one poll ran, and the most route searches under way at once.
    commander_passes_max: usize,
    searches_under_way_max: usize,
    /// How many of the traps' events are counted.
    trap_events: usize,
    /// The room's dial, where it counts the stand-in human's duels. None with two arms in the room: each has a dial of its own there, and
    /// neither is the live room's.
    dial: Option<DialTally>,
}

/// The cell a line is of.
pub(crate) struct LoneCell<'a> {
    pub(crate) map: String,
    pub(crate) seed: u32,
    pub(crate) arms: &'static str,
    /// The kit twist, by its setting's word.
    pub(crate) twist: Option<&'static str>,
    pub(crate) played_s: u32,
    pub(crate) seats: &'a [Seat],
    /// Each place's role, by the lobby's name.
    pub(crate) roles: Vec<&'static str>,
    /// What every side's state holds at the match's end, bytes, where it was measured.
    pub(crate) side_state_bytes: Option<usize>,
    /// The holds of the artefact as the bots' own log has them (`holds::Holds::json`); null in the other modes.
    pub(crate) holds: Option<serde_json::Value>,
    /// The place of the stand-in who takes the artefact to a corner and stays there (`standin_holder.rs`).
    pub(crate) holder: Option<Place>,
}

impl LoneTally {
    /// The tally of a match of `places`, bots of `tier`, the stand-in `human` among them.
    pub(crate) fn start(places: usize, tier: BotTier, human: Option<Place>) -> Self {
        Self {
            tier,
            lives: vec![Life::default(); places],
            counts: vec![Counts::default(); places],
            fired: VecDeque::new(),
            human,
            bot_shots: [0; 2],
            commander_passes_max: 0,
            searches_under_way_max: 0,
            trap_events: 0,
            dial: None,
        }
    }

    /// A shot of the step just played. Every shot of a step comes before its [`Self::tick`].
    pub(crate) fn shot(&mut self, fact: &ShotFact) {
        self.counts[fact.shooter].shots += 1;
        let Some((target, ..)) = fact.target else {
            return;
        };
        self.fired.push_back((fact.tick, fact.shooter, target));
        if self.human != Some(fact.shooter) {
            self.bot_shots[0] += 1;
            self.bot_shots[1] += u32::from(self.human == Some(target));
        }
    }

    /// The bodies and the bots after a step.
    pub(crate) fn tick(&mut self, game: &Game, bots: &Bots) {
        let now = game.tick;
        while self.fired.front().is_some_and(|&(at, ..)| at + PILE_MS < now) {
            self.fired.pop_front();
        }
        self.traps(game, bots.match_wide_tuning().traps.lone_clear_m);
        for (place, body) in game.bodies.iter().enumerate() {
            let (life, counts) = (&mut self.lives[place], &mut self.counts[place]);
            counts.gave_up = bots.bots[place].as_ref().map_or(0, |bot| bot.bench.gave_up);
            if life.alive && !body.alive {
                life.alive = false;
                counts.lives_ended += 1;
                counts.short_lives += u32::from(now.saturating_sub(life.spawned) < SHORT_LIFE_MS);
                counts.stranded += u32::from(life.stranded(now));
                counts.dry_deaths += u32::from(life.dry);
                let mut shooters: Vec<Place> = self.fired.iter().filter(|shot| shot.2 == place).map(|shot| shot.1).collect();
                shooters.sort_unstable();
                shooters.dedup();
                counts.piled_deaths += u32::from(shooters.len() >= PILE);
            } else if !life.alive && body.alive {
                let named_before = bots.bots[place].as_ref().map_or(0, |bot| bot.life.life_key);
                *life = Life { alive: true, spawned: body.spawned, from: body.feet, named_before, ..Life::default() };
                counts.lives += 1;
            }
            if !body.alive {
                continue;
            }
            counts.living_ticks += 1;
            life.left |= (body.feet - life.from).length() >= LEFT_M;
            if let (Some(node), false) = (body.node, body.in_air(now)) {
                counts.closed_spawns += u32::from(life.stand(&game.world.grid, node));
            }
            counts.slow_to_leave += u32::from(!life.left && now == life.spawned + SHORT_LIFE_MS);
            let Some(bot) = bots.bots[place].as_ref() else {
                continue;
            };
            life.dry = bot.reflex.dry();
            counts.no_enemy_ticks += u32::from(bot.memory.tracks().is_empty());
            if bot.playing.assignment.is_some() || bot.life.life_key == life.named_before {
                life.idle_since = None;
                continue;
            }
            let period = bots.sides.tuning_of(bot.scope()).think.commander_ms;
            let idle = now - *life.idle_since.get_or_insert(now);
            // Counted once a run, at the tick it passes the period.
            counts.no_play_runs += u32::from(idle > period && idle - TICK_MS <= period);
            counts.no_play_ms_max = counts.no_play_ms_max.max(idle);
        }
    }

    /// The bots after their poll at `now`, every one of them: the passes it ran, the searches it left under way, and the dial, which
    /// looks in a pass.
    pub(crate) fn polled(&mut self, bots: &Bots, now: u32) {
        let passes = bots.sides.iter().filter(|state| state.clock.last == Some(now)).count();
        let mut crews = bots.sides.crews();
        if let (true, Some(crew), None) = (bots.bench_human_dial, crews.next(), crews.next()) {
            self.dial.get_or_insert_default().polled(crew, self.tier);
        }
        self.commander_passes_max = self.commander_passes_max.max(passes);
        let own = |bot: &&Bot| bots.features.searching.own_under_way(bots.sides.of(bot.scope()).crew, bot.place).is_some();
        self.searches_under_way_max = self.searches_under_way_max.max(bots.bots.iter().flatten().filter(own).count());
    }

    /// The traps the bots laid since the last step, those within `clear_m` of a solo point apart.
    fn traps(&mut self, game: &Game, clear_m: f32) {
        for event in &game.traps.events[self.trap_events..] {
            let TrapEvent::Placed { tick, place, .. } = *event else {
                continue;
            };
            if self.human == Some(place) {
                continue;
            }
            let counts = &mut self.counts[place];
            counts.traps_laid += 1;
            let at = game.traps.list.iter().find(|trap| trap.placer == place && trap.placed == tick).map(|trap| trap.at);
            let near = |lone: &LoneRule| at.is_some_and(|at| lone.nearest_start(at) <= clear_m);
            counts.traps_near_spawn += u32::from(game.lone.as_ref().is_some_and(near));
        }
        self.trap_events = game.traps.events.len();
    }

    /// The line's object.
    pub(crate) fn json(&self, game: &Game, cell: &LoneCell<'_>) -> serde_json::Value {
        let LoneCell { ref map, seed, arms, twist, played_s, seats, ref roles, side_state_bytes, ref holds, holder } = *cell;
        let lone = game.lone.as_ref().expect("a match of lone players");
        let seconds = |ticks: u32| (f64::from(ticks) * f64::from(TICK_MS) / 100.0).round() / 10.0;
        let crews = seats.iter().map(|seat| seat.crew.index() + 1).max().unwrap_or(0);
        let by_crew: Vec<serde_json::Value> = (0..crews)
            .map(|crew| {
                let mut sum = Counts::default();
                let (mut places, mut kills, mut deaths, mut crowded) = (0, 0, 0, 0);
                for place in (0..seats.len()).filter(|&place| seats[place].crew.index() == crew) {
                    sum.add(&self.counts[place]);
                    // A life still going on at the match's end may be stranded too.
                    sum.stranded += u32::from(self.lives[place].alive && self.lives[place].stranded(game.tick));
                    places += 1;
                    kills += game.stats[place].0;
                    deaths += game.stats[place].1;
                    crowded += lone.crowded[place];
                }
                serde_json::json!({
                    "places": places, "kills": kills, "deaths": deaths,
                    "living_s": seconds(sum.living_ticks), "lives": sum.lives, "lives_ended": sum.lives_ended,
                    "short_lives": sum.short_lives, "stranded": sum.stranded, "closed_spawns": sum.closed_spawns, "slow_to_leave": sum.slow_to_leave, "dry_deaths": sum.dry_deaths,
                    "piled_deaths": sum.piled_deaths, "no_enemy_s": seconds(sum.no_enemy_ticks),
                    "no_play_runs": sum.no_play_runs, "no_play_ms_max": sum.no_play_ms_max, "spawn_fallbacks": crowded,
                    "shots": sum.shots, "traps_laid": sum.traps_laid, "traps_near_spawn": sum.traps_near_spawn, "gave_up": sum.gave_up,
                })
            })
            .collect();
        let rank = |place: Place| 1 + game.stats.iter().filter(|stats| stats.0 > game.stats[place].0).count();
        let by_place: Vec<serde_json::Value> = seats
            .iter()
            .enumerate()
            .map(|(place, seat)| {
                let (kills, deaths, _) = game.stats[place];
                serde_json::json!({
                    "place": place, "crew": seat.crew.index(), "role": roles.get(place).copied().unwrap_or("none"),
                    "human": self.human == Some(place), "kills": kills, "deaths": deaths, "rank": rank(place),
                })
            })
            .collect();
        let crew_of = |place: Place| seats[place].crew.index();
        let (goal, catch, race) = match &lone.goal {
            Goal::Kills { to_win } => (*to_win, None, None),
            Goal::Catch(rule) => (rule.goal_s(), Some(catch_json(rule, game.tick, self.human, seats.len(), crew_of)), None),
            Goal::Race(rule) => (RaceRule::GOAL, None, Some(race_json(rule, seats.len(), crew_of))),
        };
        serde_json::json!({
            "map": map, "seed": seed, "places": seats.len(), "arms": arms, "twist": twist, "played_s": played_s,
            "ended_by": if lone.won.is_some() { "goal" } else { "clock" }, "goal": goal, "catch": catch, "race": race, "holds": holds, "holder": holder,
            "commander_passes_max": self.commander_passes_max, "searches_under_way_max": self.searches_under_way_max,
            "side_state_bytes": side_state_bytes, "dial": self.dial.as_ref().map(DialTally::json),
            "by_crew": by_crew, "by_place": by_place, "human": self.human_json(game, seats.len()),
        })
    }

    /// The stand-in human's share of what the bots do to their enemies, over the even share (one of the others of the room).
    fn human_json(&self, game: &Game, places: usize) -> serde_json::Value {
        let Some(human) = self.human else {
            return serde_json::Value::Null;
        };
        let share = |[all, his]: [u32; 2]| (all > 0).then(|| (f64::from(his) / f64::from(all) * (places - 1) as f64 * 1000.0).round() / 1000.0);
        let mut catches = [0; 2];
        for event in &game.traps.events {
            if let TrapEvent::Caught { placer, victim, kind: Kill::Enemy, .. } = *event
                && placer != human
            {
                catches[0] += 1;
                catches[1] += u32::from(victim == human);
            }
        }
        serde_json::json!({
            "place": human,
            "bot_shots": self.bot_shots[0], "bot_shots_at_him": self.bot_shots[1], "shot_share": share(self.bot_shots),
            "trap_catches": catches[0], "trap_catches_of_him": catches[1], "trap_share": share(catches),
        })
    }
}

/// Catch the Artifact's own counts, seconds: how long the artefact lay and was held, how long it had been free at each take, how long
/// each take was held (by the taker's crew), the times it went to another place by itself, and each place's time held.
fn catch_json(rule: &CatchRule, now: u32, human: Option<Place>, places: usize, crew_of: impl Fn(Place) -> usize) -> serde_json::Value {
    let seconds = |ms: u32| (f64::from(ms) / 100.0).round() / 10.0;
    let mut holds: [Vec<f64>; 2] = Default::default();
    for hold in &rule.holds {
        holds[crew_of(hold.by)].push(seconds(hold.ms(now)));
    }
    let held: Vec<f64> = (0..places).map(|place| seconds(rule.held_ms(place))).collect();
    serde_json::json!({
        "lying_s": seconds(rule.lying_ticks * TICK_MS), "held_s": seconds(rule.held_ticks * TICK_MS),
        "lying_to_taken_s": rule.free_before_take.iter().copied().map(seconds).collect::<Vec<_>>(), "holds_s": holds,
        "holds_ended_by_death": rule.holds.iter().filter(|hold| hold.died).count(), "returns": rule.returns,
        "held_by_place_s": held, "top_held_s": held.iter().copied().fold(0.0, f64::max), "human_held_s": human.map(|place| held[place]),
    })
}

/// Arms Race's own counts: when the first body had the battery (s; null: none), the strikes and why they missed ([`Miss`]), the deaths on
/// that rung and the ticks fired with a stale gun, by crew; each life with the battery (whose, from when to when, s, and what ended it);
/// and each place's kills on the ladder at the end.
fn race_json(rule: &RaceRule, places: usize, crew_of: impl Fn(Place) -> usize) -> serde_json::Value {
    let mut sums = [[0u32; 2]; 4];
    for (place, climbed) in rule.climbed.iter().enumerate() {
        let own = [climbed.strikes_pressed, climbed.strikes_landed, climbed.battery_rung_deaths, climbed.stale_gun_ticks];
        for (sum, own) in sums.iter_mut().zip(own) {
            sum[crew_of(place)] += own;
        }
    }
    let [pressed, landed, deaths, stale] = sums;
    let missed = Miss::ALL.map(|why| {
        let mut by_crew = [0u32; 2];
        for (place, climbed) in rule.climbed.iter().enumerate() {
            by_crew[crew_of(place)] += climbed.strikes_missed[why as usize];
        }
        (why.name(), by_crew)
    });
    let seconds = |ms: u32| f64::from(ms) / 1000.0;
    let lives = rule.battery_lives.iter().map(|life| {
        let how = match life.ended.map(|(_, end)| end) {
            None => "alive",
            Some(BatteryLifeEnd::Won) => "won",
            Some(BatteryLifeEnd::Died(KillWith::Gun)) => "shot",
            Some(BatteryLifeEnd::Died(KillWith::Blast)) => "blast",
            Some(BatteryLifeEnd::Died(KillWith::Strike)) => "strike",
            Some(BatteryLifeEnd::Alone) => "alone",
        };
        serde_json::json!([life.place, seconds(life.from), life.ended.map(|(at, _)| seconds(at)), how])
    });
    serde_json::json!({
        "battery_rung_at_s": rule.battery_rung_at.map(seconds),
        "strikes_pressed": pressed, "strikes_landed": landed, "strikes_missed": BTreeMap::from(missed), "battery_rung_deaths": deaths,
        "battery_lives": lives.collect::<Vec<_>>(), "stale_gun_ticks": stale,
        "rungs": (0..places).map(|place| rule.ladder_kills(place)).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::body::tests::floor;

    /// Ground, and a roof 8 m over it that no walk and no jump leads off: a life on the roof is stranded wherever it goes there, one on the
    /// ground never, though it stands still, and one that came down to the ground no more.
    #[test]
    fn a_life_is_stranded_where_no_floor_leads_back() {
        let mut triangles = floor(0.0, 0.0, 60.0, 40.0, 0.0).to_vec();
        triangles.extend(floor(20.0, 10.0, 40.0, 30.0, 8.0));
        let (roof, ground) = (Vec3::new(30.0, 8.0, 20.0), Vec3::new(5.0, 0.0, 5.0));
        let spawns = [ground, roof];
        let grid = mapdata::WalkGrid::build_kept(&triangles, [0.0, 0.0, 60.0, 40.0], 0.25, mapdata::Body::default(), &spawns, &spawns);
        let node = |at: Vec3| grid.locate_within(at, 0.5, 0.5).expect("a floor");
        let spawned = 1_000;
        let life = Life { alive: true, spawned, ..Life::default() };
        let (mut on_roof, mut on_ground) = (life, life);
        assert!(on_roof.stand(&grid, node(roof)), "it began on a floor that leads nowhere");
        for x in 22..38 {
            assert!(!on_roof.stand(&grid, node(Vec3::new(x as f32, 8.0, 12.0))), "told once");
        }
        assert!(!on_ground.stand(&grid, node(ground)));
        let ten_s = spawned + SHORT_LIFE_MS;
        assert!(on_roof.stranded(ten_s) && !on_roof.stranded(ten_s - 1) && !on_ground.stranded(ten_s));
        on_roof.stand(&grid, node(Vec3::new(45.0, 0.0, 20.0)));
        assert!(!on_roof.stranded(ten_s), "it found a way down");
        assert!(life.stranded(ten_s), "a body that stands on no floor of the grid has no way either");
    }
}
