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

use std::collections::VecDeque;
use std::fmt;
use std::sync::OnceLock;

use survarium::v026g::maps::RuleMode;
use survarium::v026g::match_msgs::PlayerInput;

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
use super::settings::GoldenFolder;
use super::*;
use crate::v026g::DEFAULT_PVB_WORLD_MS;

const WALKER: Place = 0;
const MAN: Place = 1;

/// Where the man stands: at the end of the lane beside the wall, 70 m of it before him. From every post he looks along x.
const LANE_END: Vec3 = Vec3::new(8.0, 0.0, 32.5);
/// The same lane, 40 m of it behind him.
const LANE_MIDDLE: Vec3 = Vec3::new(45.0, 0.0, 32.5);
/// The open half, 19 m to each side of him and 38 m before him.
const OPEN_HALF: Vec3 = Vec3::new(2.0, 0.0, 20.0);
/// Short of the wall's end: 10 m ahead of him one comes out from behind it.
const BY_THE_WALL: Vec3 = Vec3::new(32.0, 0.0, 32.5);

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

/// How the walker moves.
#[derive(Clone, Copy)]
enum Gait {
    Sprint,
    Walk,
    CrouchWalk,
}

impl Gait {
    const ALL: [Self; 3] = [Self::Sprint, Self::Walk, Self::CrouchWalk];

    fn keys(self) -> u32 {
        match self {
            Self::Sprint => key::FORWARD | key::SPRINT,
            Self::Walk => key::FORWARD,
            Self::CrouchWalk => key::FORWARD | key::CROUCH,
        }
    }
}

impl fmt::Display for Gait {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Sprint => "sprints",
            Self::Walk => "walks",
            Self::CrouchWalk => "crouch-walks",
        })
    }
}

/// How the walker stays where he is.
#[derive(Clone, Copy)]
enum Stance {
    Standing,
    Crouched,
}

impl Stance {
    const ALL: [Self; 2] = [Self::Standing, Self::Crouched];

    fn keys(self) -> u32 {
        match self {
            Self::Standing => 0,
            Self::Crouched => key::CROUCH,
        }
    }
}

impl fmt::Display for Stance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Standing => "stands",
            Self::Crouched => "crouches",
        })
    }
}

/// What the walker does that is heard once.
#[derive(Clone, Copy)]
enum Press {
    Reload,
    Use,
    SilencedShot,
}

impl Press {
    const ALL: [Self; 3] = [Self::Reload, Self::Use, Self::SilencedShot];

    fn keys(self) -> u32 {
        match self {
            Self::Reload => key::RELOAD,
            Self::Use => key::USE,
            Self::SilencedShot => key::FIRE,
        }
    }
}

impl fmt::Display for Press {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Reload => "reloads",
            Self::Use => "presses use",
            Self::SilencedShot => "fires a silenced gun",
        })
    }
}

/// A place as the man at his post has it, metres: so far ahead of him, and so far aside.
#[derive(Clone, Copy)]
struct Spot {
    ahead: f32,
    aside: f32,
}

impl Spot {
    const fn ahead(ahead: f32) -> Self {
        Self { ahead, aside: 0.0 }
    }

    /// On the field, for a man at `post`.
    fn on_field(self, post: Vec3) -> Vec3 {
        post + Vec3::new(self.ahead, 0.0, self.aside)
    }
}

/// A part of a way.
#[derive(Clone, Copy)]
enum Leg {
    /// Straight there, his eyes on it.
    To { spot: Spot, gait: Gait },
    /// He stays where he is, his eyes on the man.
    Stay { stance: Stance, ms: u32 },
    /// He turns away from the man, so that a shot hits nobody, and presses it for a tick.
    Press(Press),
}

/// What a player does before a man at his post.
struct Way {
    name: String,
    /// Where the man stands.
    post: Vec3,
    from: Spot,
    legs: Vec<Leg>,
    /// The share of the walker that leaves and grass hide.
    hidden: f32,
}

impl Way {
    fn new(name: String, post: Vec3, from: Spot, legs: Vec<Leg>) -> Self {
        Self { name, post, from, legs, hidden: 0.0 }
    }

    /// Where the walker begins who is `on_m` metres on his way.
    fn start(&self, on_m: f32) -> Vec3 {
        let from = self.from.on_field(self.post);
        match self.legs.first() {
            Some(Leg::To { spot, .. }) => {
                let way = spot.on_field(self.post) - from;
                from + way * (on_m / way.length())
            }
            _ => from,
        }
    }

    /// What the man at his post looks to.
    fn look(&self) -> Vec3 {
        Spot::ahead(20.0).on_field(self.post)
    }

    /// From `from` straight to `to`.
    fn line(name: String, post: Vec3, [from, to]: [Spot; 2], gait: Gait) -> Self {
        Self::new(name, post, from, vec![Leg::To { spot: to, gait }])
    }

    /// The same, with leaves and grass that hide this share of the walker.
    fn behind_leaves(self, hidden: f32) -> Self {
        Self { name: format!("{}, {:.0} % behind leaves", self.name, hidden * 100.0), hidden, ..self }
    }
}

/// The ways of the table, in its order.
fn ways() -> Vec<Way> {
    let mut ways = Vec::new();
    ways.extend(Gait::ALL.map(at_his_front));
    ways.extend([5.0, 10.0, 20.0].into_iter().flat_map(|m| Gait::ALL.map(|gait| across_his_view(gait, m))));
    ways.extend(Gait::ALL.map(out_from_the_wall));
    ways.extend(Gait::ALL.map(at_his_back));
    ways.extend([10.0, 20.0, 40.0, 60.0].into_iter().flat_map(|m| Stance::ALL.map(|stance| ahead_of_him(stance, m, 8_000))));
    for deg in [30.0, 50.0] {
        ways.extend([10.0, 20.0].into_iter().flat_map(|m| Stance::ALL.map(|stance| aside_of_him(stance, m, deg))));
    }
    for hidden in [0.5, 1.0] {
        let gaits = [Gait::Walk, Gait::CrouchWalk].map(|gait| across_his_view(gait, 10.0));
        // Wholly hidden he is noticed after 12 s.
        ways.extend(gaits.into_iter().chain([ahead_of_him(Stance::Crouched, 10.0, 16_000)]).map(|way| way.behind_leaves(hidden)));
    }
    ways.extend(Press::ALL.into_iter().flat_map(|press| [4.0, 8.0, 15.0].map(|m| heard_once(press, m))));
    ways
}

/// Straight at him, to a metre from him: there his body stops the walker.
fn at_his_front(gait: Gait) -> Way {
    Way::line(format!("{gait} at his front from 60 m"), LANE_END, [Spot::ahead(60.0), Spot::ahead(1.0)], gait)
}

fn at_his_back(gait: Gait) -> Way {
    Way::line(format!("{gait} at his back from 30 m"), LANE_MIDDLE, [Spot::ahead(-30.0), Spot::ahead(-1.0)], gait)
}

fn across_his_view(gait: Gait, m: f32) -> Way {
    Way::line(format!("{gait} across his view at {m} m"), OPEN_HALF, [-18.0, 18.0].map(|aside| Spot { ahead: m, aside }), gait)
}

fn out_from_the_wall(gait: Gait) -> Way {
    Way::line(format!("{gait} out from behind a wall, 10 m ahead"), BY_THE_WALL, [-22.0, 6.0].map(|aside| Spot { ahead: 10.0, aside }), gait)
}

fn ahead_of_him(stance: Stance, m: f32, ms: u32) -> Way {
    Way::new(format!("{stance} {m} m ahead"), LANE_END, Spot::ahead(m), vec![Leg::Stay { stance, ms }])
}

/// `deg` degrees off the way he looks.
fn aside_of_him(stance: Stance, m: f32, deg: f32) -> Way {
    let (aside, ahead) = deg.to_radians().sin_cos();
    let from = Spot { ahead: ahead * m, aside: aside * m };
    Way::new(format!("{stance} {m} m off, {deg} degrees aside"), OPEN_HALF, from, vec![Leg::Stay { stance, ms: 8_000 }])
}

fn heard_once(press: Press, m: f32) -> Way {
    Way::new(format!("{press} {m} m behind him"), LANE_MIDDLE, Spot::ahead(-m), vec![Leg::Press(press)])
}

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
        }
        (self.done, self.begun) = (self.done + 1, tick);
        self.decide(tick, body)
    }

    fn leg(&self) -> Option<Leg> {
        self.way.legs.get(self.done).copied()
    }

    /// Whether his way is over, and the time after it.
    fn is_through(&self, now: u32) -> bool {
        self.leg().is_none() && now >= self.begun + LINGER_MS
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
        bots.tracker.set_shot_reach_of(WALKER, Some(reach_of(GUN).expect("a row of the table")));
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
        let clock = Clock { clock: self.clock, time_left_s: 600.0, total_s: 900.0, match_runs: self.clock >= BEGIN_MS };
        for made in self.bots.poll(clock).0 {
            queue(&mut self.game, made.place, made.time, &made.input);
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
fn queue(game: &mut Game, place: Place, tick: u32, input: &PlayerInput) {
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
    while seen.sure.is_none() && !seen.reached && !sneak.walker.is_through(sneak.clock) {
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

/// The rows that `got` has otherwise than `was`, each known by its way: gone, changed, new.
fn changes(was: &str, got: &str) -> String {
    fn way(row: &str) -> &str {
        row.split(" | ").next().unwrap_or(row)
    }
    let of_was = was.lines().filter_map(|row| match got.lines().find(|now| way(now) == way(row)) {
        None => Some(format!("gone {row}\n")),
        Some(now) => (now != row).then(|| format!("was  {row}\nnow  {now}\n")),
    });
    let new = got.lines().filter(|now| was.lines().all(|row| way(row) != way(now))).map(|now| format!("new  {now}\n"));
    of_was.chain(new).collect()
}

#[test]
fn a_changed_row_is_told_by_its_way() {
    let was = "a | 1\nb | 2\n";
    assert_eq!(changes(was, was), "");
    assert_eq!(changes(was, "a | 1\nc | 3\nb | 4\n"), "was  b | 2\nnow  b | 4\nnew  c | 3\n");
    assert_eq!(changes(was, "b | 2\n"), "gone a | 1\n");
}

/// Holds the table to the kept one, `data/<file>`, whose text is `kept`.
fn hold_to_kept(bracket: SkillBracket, file: &str, kept: &str) {
    let got = table(bracket);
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
    hold_to_kept(SkillBracket::Low, "sneak_table_low.txt", include_str!("data/sneak_table_low.txt"));
}

#[test]
fn what_a_bot_of_the_highest_skill_notices_of_a_player_is_what_it_was() {
    hold_to_kept(SkillBracket::High, "sneak_table_high.txt", include_str!("data/sneak_table_high.txt"));
}
