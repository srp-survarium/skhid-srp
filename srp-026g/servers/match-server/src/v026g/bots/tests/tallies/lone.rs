//! What a match of lone players is measured by beside the tallies every match has: the bench's `lone sums:` line ([`LoneTally::json`]),
//! by crew and by place, in whole counts and seconds, so that a reader pools cells before it divides. The limits it is held to are
//! `scripts/bot-bench/baseline.md`'s.

use std::collections::VecDeque;

use super::super::standin_ffa::LoneRule;
use super::super::standin_traps::Event as TrapEvent;
use super::fight_tally::ShotFact;
use super::*;

/// A life that ends so soon after its spawn is a short one, ms.
const SHORT_LIFE_MS: u32 = 10_000;
/// A life that never went so far from where it began, in [`SHORT_LIFE_MS`] or more, was stranded there, m.
const STRANDED_M: f32 = 3.0;
/// The bots that fired on a body so long before its death, ms, and how many of them make it a death to a pile.
const PILE_MS: u32 = 2_000;
const PILE: usize = 3;
/// A trap laid within this of a solo point lies where players spawn, m, along the ground (GUESS, until the trap plays of lone bots
/// have a radius of their own: the ground a sprint covers in the spawn protection and the trap's notice time).
const NEAR_SPAWN_M: f32 = 5.0;

/// The life a place is in, or the last one it was in.
#[derive(Clone, Copy, Debug, Default)]
struct Life {
    alive: bool,
    spawned: u32,
    from: Vec3,
    /// It went [`STRANDED_M`] from where it began.
    left: bool,
    /// Its bot was out of rounds at the last tick.
    dry: bool,
    /// What its bot named the life before by (`BotLife::life_key`): it knows of this one once it has named it anew, at the first world
    /// that shows it.
    named_before: u64,
    /// Its bot has had no play since then.
    idle_since: Option<u32>,
}

impl Life {
    /// Whether it was stranded, `at` its end or the match's.
    fn stranded(&self, at: u32) -> bool {
        !self.left && at.saturating_sub(self.spawned) >= SHORT_LIFE_MS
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
    /// The lives still where they began after [`SHORT_LIFE_MS`], the stranded and those that left later.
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
    /// The traps laid, and those of them near a solo point ([`NEAR_SPAWN_M`]).
    traps_laid: u32,
    traps_near_spawn: u32,
}

impl Counts {
    fn add(&mut self, other: &Self) {
        let Self {
            living_ticks, lives, lives_ended, short_lives, stranded, slow_to_leave, dry_deaths, piled_deaths, no_enemy_ticks, no_play_runs, no_play_ms_max,
            shots, traps_laid, traps_near_spawn,
        } = *other;
        self.living_ticks += living_ticks;
        self.lives += lives;
        self.lives_ended += lives_ended;
        self.short_lives += short_lives;
        self.stranded += stranded;
        self.slow_to_leave += slow_to_leave;
        self.dry_deaths += dry_deaths;
        self.piled_deaths += piled_deaths;
        self.no_enemy_ticks += no_enemy_ticks;
        self.no_play_runs += no_play_runs;
        self.no_play_ms_max = self.no_play_ms_max.max(no_play_ms_max);
        self.shots += shots;
        self.traps_laid += traps_laid;
        self.traps_near_spawn += traps_near_spawn;
    }
}

/// The counts of one match of lone players.
#[derive(Debug)]
pub(crate) struct LoneTally {
    lives: Vec<Life>,
    counts: Vec<Counts>,
    /// The shots at a body in the last [`PILE_MS`]: the tick, the shooter, his target.
    fired: VecDeque<(u32, Place, Place)>,
    /// The stand-in human, and the bots' shots with a target: all of them, and those at him.
    human: Option<Place>,
    bot_shots: [u32; 2],
    /// The most commander passes one poll ran, and the most route searches under way at once.
    commander_passes_max: usize,
    searches_under_way_max: usize,
    /// How many of the traps' events are counted.
    trap_events: usize,
}

/// The cell a line is of.
pub(crate) struct LoneCell<'a> {
    pub(crate) map: String,
    pub(crate) seed: u32,
    pub(crate) arms: &'static str,
    pub(crate) played_s: u32,
    pub(crate) seats: &'a [Seat],
    /// Each place's role, by the lobby's name.
    pub(crate) roles: Vec<&'static str>,
    /// What every side's state holds at the match's end, bytes, where it was measured.
    pub(crate) side_state_bytes: Option<usize>,
}

impl LoneTally {
    /// The tally of a match of `places`, the stand-in `human` among them.
    pub(crate) fn start(places: usize, human: Option<Place>) -> Self {
        Self {
            lives: vec![Life::default(); places],
            counts: vec![Counts::default(); places],
            fired: VecDeque::new(),
            human,
            bot_shots: [0; 2],
            commander_passes_max: 0,
            searches_under_way_max: 0,
            trap_events: 0,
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
        self.passes_and_searches(bots);
        self.traps(game);
        for (place, body) in game.bodies.iter().enumerate() {
            let (life, counts) = (&mut self.lives[place], &mut self.counts[place]);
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
            life.left |= (body.feet - life.from).length() >= STRANDED_M;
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
            let period = bots.sides.tuning_of(bot.side).think.commander_ms;
            let idle = now - *life.idle_since.get_or_insert(now);
            // Counted once a run, at the tick it passes the period.
            counts.no_play_runs += u32::from(idle > period && idle - TICK_MS <= period);
            counts.no_play_ms_max = counts.no_play_ms_max.max(idle);
        }
    }

    /// The passes the last poll ran, and the searches it left under way.
    fn passes_and_searches(&mut self, bots: &Bots) {
        let last = bots.sides.iter().filter_map(|state| state.clock.last).max();
        let passes = bots.sides.iter().filter(|state| last.is_some() && state.clock.last == last).count();
        self.commander_passes_max = self.commander_passes_max.max(passes);
        let own = |bot: &&Bot| bots.features.searching.own_under_way(bots.sides.of(bot.side).crew, bot.place).is_some();
        self.searches_under_way_max = self.searches_under_way_max.max(bots.bots.iter().flatten().filter(own).count());
    }

    /// The traps laid since the last step.
    fn traps(&mut self, game: &Game) {
        for event in &game.traps.events[self.trap_events..] {
            let TrapEvent::Placed { tick, place, .. } = *event else {
                continue;
            };
            let counts = &mut self.counts[place];
            counts.traps_laid += 1;
            let at = game.traps.list.iter().find(|trap| trap.placer == place && trap.placed == tick).map(|trap| trap.at);
            let near = |lone: &LoneRule| at.is_some_and(|at| lone.nearest_start(at) <= NEAR_SPAWN_M);
            counts.traps_near_spawn += u32::from(game.lone.as_ref().is_some_and(near));
        }
        self.trap_events = game.traps.events.len();
    }

    /// The line's object.
    pub(crate) fn json(&self, game: &Game, cell: &LoneCell<'_>) -> serde_json::Value {
        let LoneCell { ref map, seed, arms, played_s, seats, ref roles, side_state_bytes } = *cell;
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
                    "short_lives": sum.short_lives, "stranded": sum.stranded, "slow_to_leave": sum.slow_to_leave, "dry_deaths": sum.dry_deaths,
                    "piled_deaths": sum.piled_deaths, "no_enemy_s": seconds(sum.no_enemy_ticks),
                    "no_play_runs": sum.no_play_runs, "no_play_ms_max": sum.no_play_ms_max, "spawn_fallbacks": crowded,
                    "shots": sum.shots, "traps_laid": sum.traps_laid, "traps_near_spawn": sum.traps_near_spawn,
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
        serde_json::json!({
            "map": map, "seed": seed, "places": seats.len(), "arms": arms, "played_s": played_s,
            "ended_by": if lone.race.won.is_some() { "goal" } else { "clock" }, "goal": lone.race.to_win,
            "commander_passes_max": self.commander_passes_max, "searches_under_way_max": self.searches_under_way_max,
            "side_state_bytes": side_state_bytes,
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
