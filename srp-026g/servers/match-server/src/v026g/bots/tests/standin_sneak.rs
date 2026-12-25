//! The sneak table: what a bot at his post comes to know of a player who walks by, crosses his view or comes at his back, and how near
//! the player is by then. It is kept, for the lowest and the highest skill a match begins with (`data/sneak_table_*.txt`), so that a
//! changed number of the senses shows as changed rows that a person can read.
//!
//! The player ([`Walker`]) has no bot: he is only his inputs, by a way that is written down ([`Way`]). They reach the bots as any
//! player's do, so the man knows of him by his reckoned body and by the sounds his keys make, and not by what the test knows. As a
//! player's game does, he sends an input only when his keys or his view change: while he goes straight on, he is reckoned from the last
//! one. The man stands on the tests' field and looks one way; he has his senses and his reflex, and no play. Nobody tells him anything:
//! no mate, and none of the team's cheats.
//!
//! A way is walked [`TRIES`] times, and where in the beats of the man's senses the walker comes differs from try to try ([`Chance`]). A row
//! says in how many of them the man heard him, turned to him and was sure of him, and where the walker was at the middle one. With other
//! draws than the kept ones a middle moves by up to half a metre, so a change of one or two tenths says nothing by itself.
//!
//! The man of these two tables has no alarm, as the bots of a match between players. The same ways before men on a mission's watch are
//! in [`watch`].

use std::collections::{BTreeMap, VecDeque};
use std::sync::OnceLock;

use survarium::v026g::maps::RuleMode;
use survarium::v026g::match_msgs::PlayerInput;
use survarium::v026g::sounds::Muzzle;

use super::super::carrier_strike::melee_distance_m;
use super::super::encode::{Decision, Encoder};
use super::super::geom::yaw_to;
use super::super::kin::wrap;
use super::super::know::Source;
use super::super::leaves::Leaves;
use super::super::plays::{Intent, Look};
use super::super::shot_reach::reach_of;
use super::super::signals::LifeSkill;
use super::super::tactics::TacticsBase;
use super::super::tactics::tests::field;
use super::super::tuning::SkillBracket;
use super::super::view::Place;
use crate::v026g::drive::key;
use super::settings::GoldenFolder;
use super::*;
use crate::v026g::DEFAULT_PVB_WORLD_MS;

mod watch;
mod ways;

use ways::{Leg, Way, ways};

const WALKER: Place = 0;
const MAN: Place = 1;

/// The tries of a way.
const TRIES: u32 = 16;
/// The bots are polled so often, ms.
const POLL_MS: u32 = 25;
/// The way begins here, ms: by then a world has shown everybody where he stands.
const BEGIN_MS: u32 = 2_500;
/// A player's input reaches the server this much after its tick, ms.
const LATE_MS: u32 = 50;
/// The walker's gun, a silenced one.
const GUN: &str = "wpn_val";
/// After his way the walker stands for so long, ms: the man may still turn to what he heard last.
const LINGER_MS: u32 = 3_000;
/// The man has turned to the walker when he looks this near him, and this far from where his post has him look, degrees.
const FACING_DEG: f32 = 30.0;
const OFF_POST_DEG: f32 = 15.0;

/// What differs from try to try. The three beats are each met at another moment, spread evenly over the beat in whole polls.
struct Chance {
    /// What the man's and the game's chances are drawn from.
    seed: u32,
    /// When the man has his first think on the way, ms: he thinks every 400 ms at the slowest. The thinks after it come by his own draws.
    think_ms: u32,
    /// How long after the way's begin the next world comes, ms; then one comes every [`DEFAULT_PVB_WORLD_MS`].
    world_ms: u32,
    /// How far the walker is on his way when it begins, metres. A sprint is heard every half second, which is 2.8 m of it.
    on_m: f32,
}

impl Chance {
    fn of_try(n: u32) -> Self {
        // The strides share no divisor with the number of tries, so each beat is met at all its moments.
        let step = |stride: u32| n * stride % TRIES;
        Self { seed: n, think_ms: step(1) * 400 / TRIES, world_ms: step(3) * DEFAULT_PVB_WORLD_MS / TRIES, on_m: step(7) as f32 * 2.8 / TRIES as f32 }
    }
}

/// The player on his way.
struct Walker<'a> {
    way: &'a Way,
    /// The legs he has done, and when he began the one he is on.
    done: usize,
    begun: u32,
    encoder: Encoder,
}

impl<'a> Walker<'a> {
    /// He is there when so near, metres: a sprint's tick is 0.3 m.
    const THERE_M: f32 = 0.35;
    /// A leg takes no longer, ms: he hangs somewhere, and the way is wrong.
    const LEG_MAX_MS: u32 = 40_000;

    fn new(way: &'a Way) -> Self {
        Self { way, done: 0, begun: BEGIN_MS, encoder: Encoder::default() }
    }

    /// His input for `tick`, if it needs one, from where his body stands.
    fn input(&mut self, tick: u32, body: &Body) -> Option<PlayerInput> {
        let decision = self.decide(tick, body);
        self.encoder.encode(tick, decision).0
    }

    fn decide(&mut self, tick: u32, body: &Body) -> Decision {
        let towards = |at: Vec3| (wrap(yaw_to(body.feet, at) - body.yaw), 0.0);
        let since = tick - self.begun;
        match self.leg() {
            None => return Decision::default(),
            Some(Leg::To { spot, gait }) => {
                let to = spot.on_field(self.way.post);
                if body.feet.distance_xz(to) > Self::THERE_M {
                    assert!(since < Self::LEG_MAX_MS, "\"{}\": he is at {:?} and does not get to {to:?}", self.way.name, body.feet);
                    return Decision { keys: gait.keys(), turn: towards(to) };
                }
            }
            Some(Leg::Stay { stance, ms }) => {
                if since < ms {
                    return Decision { keys: stance.keys(), turn: towards(self.way.post) };
                }
            }
            Some(Leg::Press(press)) => match since {
                0 => return Decision { keys: 0, turn: towards(body.feet * 2.0 - self.way.post) },
                TICK_MS => return Decision { keys: press.keys(), turn: (0.0, 0.0) },
                _ => {}
            },
            Some(Leg::ShootAt(spot)) => match since {
                0 => return Decision { keys: 0, turn: towards(spot.on_field(self.way.post)) },
                TICK_MS => return Decision { keys: key::FIRE, turn: (0.0, 0.0) },
                _ => {}
            },
        }
        (self.done, self.begun) = (self.done + 1, tick);
        self.decide(tick, body)
    }

    fn leg(&self) -> Option<Leg> {
        self.way.legs.get(self.done).copied()
    }

    /// Whether his way is over, and the time after it, `linger_ms`.
    fn is_through(&self, now: u32, linger_ms: u32) -> bool {
        self.leg().is_none() && now >= self.begun + linger_ms
    }
}

/// Where the walker was when the man came to know something: how far from him, and how long after the way's begin.
#[derive(Clone, Copy)]
struct Moment {
    apart_m: f32,
    after_ms: u32,
}

/// What came of a try, each the first time it was so.
#[derive(Clone, Copy, Default)]
struct Try {
    heard: Option<Moment>,
    /// He has turned to him from where his post has him look.
    turned: Option<Moment>,
    /// He has him in sight and has noticed him: what his reflex fires at. The try ends here.
    sure: Option<Moment>,
    /// The walker was within the reach of a gun's stock and the man was not sure of him. The try ends here too.
    reached: bool,
}

/// The field's tactics, which every try shares: they take twenty times as long to build as a way to walk.
static BASE: OnceLock<Arc<TacticsBase>> = OnceLock::new();

/// A walker before a man at his post.
struct Sneak<'a> {
    bots: Bots,
    game: Game,
    walker: Walker<'a>,
    chance: Chance,
    /// The walker's inputs on their way to the server, each with its tick.
    relayed: VecDeque<(u32, PlayerInput)>,
    /// When the next world comes.
    next_world: u32,
    clock: u32,
}

impl<'a> Sneak<'a> {
    fn new(way: &'a Way, chance: Chance) -> Self {
        let tuning = Arc::new(Tuning::default());
        let teams = [0u8, 1];
        let mut bots = Bots::new(chance.seed, RuleMode::TeamDeathmatch, 0, &Side::of_bytes(&teams), &[false, true], &[None, None], tuning.clone(), Trace::none(0));
        bots.map_ready_on(BASE.get_or_init(|| bots.base_on(field())).clone());
        bots.tactics.as_mut().expect("the field is ready").leaves = Leaves::hiding(way.hidden);
        // Nobody hints to him where the enemy is.
        bots.sides.iter_mut().for_each(|state| state.cheats = None);
        bots.tracker.set_shot_reach_of(WALKER, Some(reach_of(GUN, Muzzle::Own).expect("a row of the table")));
        bots.bench_camper = Some(BenchCamper::human(MAN, CamperState::Posted { look: way.look() }, chance.seed, tuning));

        let mut game = Game::new(field(), &teams, chance.seed.into(), None, None);
        for (place, at) in [(WALKER, way.start(chance.on_m)), (MAN, way.post)] {
            let body = &mut game.bodies[place];
            (body.node, body.feet) = (field().grid.locate(at, 1.0), at);
            bots.entered(place, true, 0);
        }
        game.bodies[MAN].yaw = yaw_to(way.post, way.look());
        let next_world = BEGIN_MS + chance.world_ms - DEFAULT_PVB_WORLD_MS;
        Self { bots, game, walker: Walker::new(way), chance, relayed: VecDeque::new(), next_world, clock: 0 }
    }

    /// Plays on by a poll.
    fn step(&mut self) {
        self.clock += POLL_MS;
        while self.game.tick + TICK_MS <= self.clock {
            let tick = self.game.tick + TICK_MS;
            if tick >= BEGIN_MS
                && let Some(input) = self.walker.input(tick, &self.game.bodies[WALKER])
            {
                queue(&mut self.game, WALKER, tick, &input);
                self.relayed.push_back((tick, input));
            }
            self.game.step();
        }
        while let Some((tick, input)) = self.relayed.pop_front_if(|&mut (tick, _)| tick + LATE_MS <= self.clock) {
            self.bots.input(WALKER, tick, LATE_MS, &input);
        }
        self.tell_world();
        let clock = Clock { match_runs: self.clock >= BEGIN_MS, ..Clock::running(self.clock, 600.0, 900.0) };
        for made in self.bots.poll(clock).0 {
            queue(&mut self.game, made.place, made.time, &made.input);
        }
        // As a match tells the games who walks calmly. A man without an alarm never does.
        for (place, calm) in self.bots.calm_to_tell() {
            self.bots.tell_calm(place, self.game.tick + TICK_MS, calm);
            self.game.bodies[place].calm.tell(calm);
        }
    }

    /// The world that comes now, if one does, as old as it is then.
    fn tell_world(&mut self) {
        if self.clock < self.next_world {
            return;
        }
        self.next_world += DEFAULT_PVB_WORLD_MS;
        let (_, fixes, health, facts) = self.game.world_at(self.clock / TICK_MS * TICK_MS - 300).expect("the game keeps its last worlds");
        for (place, (fix, health)) in fixes.into_iter().zip(health).enumerate() {
            self.bots.fixed(place, fix, Some(health));
        }
        self.bots.facts(facts);
    }

    /// The way begins: the man has his skill, his eyes where his post has them, and his first think ahead.
    fn begin(&mut self, skill: f32) {
        let man = self.bots.bots[MAN].as_mut().expect("the man");
        man.take_skill(LifeSkill::even(skill));
        // Until his first think he keeps the wish he has, and that would be to look around.
        man.set_intent(Intent { look: Look::At(self.walker.way.look()), ..Intent::stay() });
        man.clocks.next_think = self.clock + self.chance.think_ms;
    }

    fn apart_m(&self) -> f32 {
        self.game.bodies[WALKER].feet.distance_xz(self.game.bodies[MAN].feet)
    }

    /// Whether the man has turned to the walker ([`Try::turned`]).
    fn man_has_turned(&self) -> bool {
        let man = &self.game.bodies[MAN];
        let off = |at: Vec3| wrap(yaw_to(man.feet, at) - man.yaw).abs().to_degrees();
        off(self.walker.way.look()) >= OFF_POST_DEG && off(self.game.bodies[WALKER].feet) <= FACING_DEG
    }

    /// Takes down in `seen` what is so now for the first time.
    fn note(&self, seen: &mut Try) {
        let moment = Moment { apart_m: self.apart_m(), after_ms: self.clock - BEGIN_MS };
        let first = |known: &mut Option<Moment>, now: bool| {
            if now {
                known.get_or_insert(moment);
            }
        };
        let memory = &self.bots.bots[MAN].as_ref().expect("the man").memory;
        first(&mut seen.heard, memory.tracks().iter().any(|track| track.who == WALKER && track.source == Source::Heard));
        first(&mut seen.turned, self.man_has_turned());
        first(&mut seen.sure, memory.seen(WALKER, self.clock, self.clock).is_some());
        seen.reached = seen.sure.is_none() && moment.apart_m <= melee_distance_m();
    }
}

/// `input` to its body in the game.
pub(super) fn queue(game: &mut Game, place: Place, tick: u32, input: &PlayerInput) {
    let r = input.rotation;
    let turn = (half_value(u16::from_le_bytes([r[0], r[1]])), half_value(u16::from_le_bytes([r[2], r[3]])));
    game.inputs[place].push_back((tick, input.actions, turn, None, Arms::fallback().primary.0));
}

/// `way` before a man of `skill`, the try `n` of it.
fn sneak(way: &Way, skill: f32, n: u32) -> Try {
    let mut sneak = Sneak::new(way, Chance::of_try(n));
    while sneak.clock < BEGIN_MS {
        sneak.step();
    }
    sneak.begin(skill);
    let mut seen = Try::default();
    while seen.sure.is_none() && !seen.reached && !sneak.walker.is_through(sneak.clock, LINGER_MS) {
        sneak.step();
        sneak.note(&mut seen);
    }
    seen
}

/// In how many tries it was so, and the middle moment of those as `told`.
fn cell(moments: impl Iterator<Item = Option<Moment>>, told: impl Fn(Moment) -> String) -> String {
    let mut moments: Vec<Moment> = moments.flatten().collect();
    moments.sort_by(|a, b| a.apart_m.total_cmp(&b.apart_m).then(a.after_ms.cmp(&b.after_ms)));
    match moments.get(moments.len() / 2) {
        None => "-".to_owned(),
        Some(&middle) => format!("{:>2}: {}", moments.len(), told(middle)),
    }
}

/// A line of the table: the way, then what came of it.
fn line(way: &str, [heard, turned, sure, reached]: [&str; 4]) -> String {
    format!("{way:<57} | {heard:<10} | {turned:<10} | {sure:<18} | {reached}\n")
}

fn row(way: &Way, skill: f32) -> String {
    let tries: Vec<Try> = (0..TRIES).map(|n| sneak(way, skill, n)).collect();
    let metres = |moment: Moment| format!("{:.1} m", moment.apart_m);
    let metres_and_seconds = |moment: Moment| format!("{:.1} m, {:.1} s", moment.apart_m, moment.after_ms as f32 / 1000.0);
    let reached = match tries.iter().filter(|seen| seen.reached).count() {
        0 => "-".to_owned(),
        n => n.to_string(),
    };
    line(
        &way.name,
        [
            &cell(tries.iter().map(|seen| seen.heard), metres),
            &cell(tries.iter().map(|seen| seen.turned), metres),
            &cell(tries.iter().map(|seen| seen.sure), metres_and_seconds),
            &reached,
        ],
    )
}

/// The table for a man of the skill that bots of `bracket` begin a match with.
fn table(bracket: SkillBracket) -> String {
    let skill = Tuning::default().skill.tiers[&bracket].start;
    let mut table = format!(
        "What a bot at his post comes to know of a player, his skill {skill}. Each way is walked {TRIES} times.\n\
         `9: 5.5 m`: it was so in 9 of them, and at the middle one the player was 5.5 m off. The seconds are from the way's begin.\n\
         Heard: for the first time. Turned: from his post to the player. Sure: he has him in sight and would fire; the try ends.\n\
         So heard and turned count only what came before he was sure: who is seen at once is not heard.\n\
         Reached: tries in which the player came within the reach of a gun's stock before the man was sure of him; they end too.\n\n"
    );
    table += &line("the player", ["heard", "turned", "sure", "reached"]);
    for way in ways() {
        table += &row(&way, skill);
    }
    table
}

/// The rows of `got` that are not those of `was`. A row is known by its way and, in a table that goes over its ways more than
/// once, by which time that is.
fn changes(was: &str, got: &str) -> String {
    fn rows(table: &str) -> Vec<((&str, usize), &str)> {
        let mut times = BTreeMap::new();
        let known = |row| {
            let way = str::split(row, " | ").next().unwrap_or(row);
            let time = times.entry(way).and_modify(|time| *time += 1).or_insert(0);
            ((way, *time), row)
        };
        table.lines().map(known).collect()
    }
    let (was, got) = (rows(was), rows(got));
    let of_was = was.iter().filter_map(|(key, row)| match got.iter().find(|(of, _)| of == key) {
        None => Some(format!("gone {row}\n")),
        Some((_, now)) => (now != row).then(|| format!("was  {row}\nnow  {now}\n")),
    });
    let new = got.iter().filter(|(key, _)| was.iter().all(|(of, _)| of != key)).map(|(_, now)| format!("new  {now}\n"));
    of_was.chain(new).collect()
}

#[test]
fn a_changed_row_is_told_by_its_way() {
    let was = "a | 1\nb | 2\n";
    assert_eq!(changes(was, was), "");
    assert_eq!(changes(was, "a | 1\nc | 3\nb | 4\n"), "was  b | 2\nnow  b | 4\nnew  c | 3\n");
    assert_eq!(changes(was, "b | 2\n"), "gone a | 1\n");
    let twice = "a | 1\n\na | 2\n";
    assert_eq!(changes(twice, twice), "");
    assert_eq!(changes(twice, "a | 1\n\na | 3\n"), "was  a | 2\nnow  a | 3\n");
}

/// Holds the table `got` to the kept one, `data/<file>`, whose text is `kept`.
fn hold_to_kept(got: String, file: &str, kept: &str) {
    if let Some(folder) = GoldenFolder::asked() {
        return folder.write(file, &got);
    }
    let kept = kept.replace("\r\n", "\n");
    let changed = changes(&kept, &got);
    assert!(changed.is_empty(), "tests/data/{file} is not what the bots do now (SRP_WRITE_GOLDEN=<folder> writes it there):\n{changed}");
    assert_eq!(kept, got, "the order of the rows changed");
}

#[test]
fn what_a_bot_of_the_lowest_skill_notices_of_a_player_is_what_it_was() {
    hold_to_kept(table(SkillBracket::Low), "sneak_table_low.txt", include_str!("data/sneak_table_low.txt"));
}

#[test]
fn what_a_bot_of_the_highest_skill_notices_of_a_player_is_what_it_was() {
    hold_to_kept(table(SkillBracket::High), "sneak_table_high.txt", include_str!("data/sneak_table_high.txt"));
}
