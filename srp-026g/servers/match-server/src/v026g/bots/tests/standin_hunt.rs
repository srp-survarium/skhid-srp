//! Artifact Hunt (mode 13) as the stand-in plays it: the rule's own crate, `artefact_hunt_rule`, stepped as the exe patch steps it
//! (`client-patches/rust/patches/src/artefact_hunt.rs`, `docs/notes/artefact_hunt.md`). Nothing of the rule is written here; here are
//! what the crate asks of the world (who is of which team, the level the view meets, the ground under a man), whom its respawn rule
//! brings back, and what the bench counts.
//!
//! A step of the game, in its order:
//! 1. the respawn rule's tick ([`HuntRule::brought_back`]): the wave's dead, nobody in a round's restart, everybody at its end;
//! 2. the rule's own tick;
//! 3. the players: a take and a delivery by the rule's own tests of the view, against the walkers' level (never the bullet mesh), a drop,
//!    a death. They carry the time of the step before, as the game's do.
//!
//! In a round's fade and countdown the stand-in applies a body's input as the game does: only a person's own game holds his. So a bot that
//! does not rest walks among men who stand, and [`HuntRule::held_inputs`] counts it.
//!
//! The match's go is the stand-in's tick 0: there is no countdown before the first round.
//!
//! What the game has and this has not:
//! - The carrier's health comes back 5 % faster there.
//! - A kit chosen in a round's last life is worn there from the fade's beginning on, a life for supplies (`Event::KitSwitched`), and here from
//!   the round's start.
//! - A take is harder there: of 13 takes in two recorded matches 3 came with the first press, and here a press whose view meets it always takes
//!   it. Most of the presses that failed came as the body was stopping; why is not known. So the time to the first take is a little short here.

use artefact_hunt_rule::{
    Artefact, ArtefactView, Event, Outcome, Over, Params, Place as RulePlace, Position, REACH, Restart, Round, Rule, Spawning, Stage,
    Team as RuleTeam, Time, View,
};
use mapdata::Vec3;
use survarium::v026g::match_msgs::TICK_MS;

use super::super::side::Side;
use super::super::view::{HuntArtefact, KnownEnd, MatchTime, Place, RoundShown};
use super::key;
use super::settings::BenchSettings;
use super::standin::Game;
use super::standin_catch::ground_under;

mod story;

pub(crate) use story::{Appearance, Carry, CarryEnd, Gone, Return, RoundPlayed, Story};

/// The keys that move a body over the ground.
const WALKING: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT;

/// A place's life as the respawn rule has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Life {
    In,
    /// He fell. `back`: when he comes back, the wave his screen showed at his death; none: not before the next round's start (sudden
    /// death, or his wave came in a round's restart).
    Out { back: Option<u32> },
}

/// How a match stands at the stand-in's tick 0 (`SRP_BENCH_HUNT_START`): the rounds each team has won, and how long it has been played.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Begun {
    pub(crate) score: [u8; 2],
    pub(crate) played_ms: u32,
}

impl Begun {
    /// `<rounds of team 0>,<rounds of team 1>,<seconds played>`; unset or empty, a new match.
    pub(crate) fn of(settings: &BenchSettings) -> Self {
        let text = settings.var("SRP_BENCH_HUNT_START").unwrap_or_default();
        if text.is_empty() {
            return Self::default();
        }
        let numbers: Option<Vec<u32>> = text.split(',').map(|n| n.trim().parse().ok()).collect();
        let read = numbers.as_deref().and_then(|numbers| {
            let &[first, second, seconds] = numbers else { return None };
            Some(Self { score: [first.try_into().ok()?, second.try_into().ok()?], played_ms: seconds.checked_mul(1000)? })
        });
        read.unwrap_or_else(|| panic!("SRP_BENCH_HUNT_START={text:?}: <rounds of team 0>,<rounds of team 1>,<seconds played>"))
    }
}

/// The rule of a match, who lives in it, and what became of its artefacts.
#[derive(Clone, Debug)]
pub(crate) struct HuntRule {
    params: &'static Params,
    /// What the artefact adds to the sum of its carrier's speed factor (`MapMode::artefact_carrier_movement`).
    carrier_term: f32,
    rule: Rule,
    /// By place.
    lives: Vec<Life>,
    /// By place, the return in [`Story::returns`] whose man has not walked yet.
    still: Vec<Option<usize>>,
    pub(crate) story: Story,
    /// The inputs with a key or a turn that living bodies were given while the players of a game stand: in a round's fade and in its
    /// countdown.
    pub(crate) held_inputs: u32,
}

fn position(at: Vec3) -> Position {
    Position::from_metres([at.x, at.y, at.z]).unwrap_or_else(|| panic!("a body is at {at:?}, on no map"))
}

fn rule_place(place: Place) -> RulePlace {
    u8::try_from(place).ok().and_then(RulePlace::new).expect("a place of the match")
}

fn rule_team(side: Side) -> RuleTeam {
    RuleTeam::from_raw(u32::from(side.byte())).expect("a match of two teams")
}

/// The time a player's event of the step `tick` carries: the step's before it (`rules_on_event` 0x2D1EA0).
fn step_before(tick: u32) -> Time {
    Time::from_ms(tick.wrapping_sub(TICK_MS))
}

/// The artefact of the round that is hunted; none before the go, in a restart and after the end.
fn artefact_of(rule: &Rule) -> Option<Artefact> {
    match rule.stage() {
        Stage::Play(play) => match play.round() {
            Round::Hunt { artefact, .. } => Some(*artefact),
            Round::Restart(_) => None,
        },
        Stage::Idle | Stage::Over(_) => None,
    }
}

impl HuntRule {
    /// The rule of a match on a map of `params` and `carrier_term`, every place entered on its side of `sides` and the match begun as
    /// `begun` says. `seed` draws the waits and the points; the game's is the match's own id.
    pub(crate) fn new(params: &'static Params, carrier_term: f32, sides: &[Side], seed: u32, begun: Begun) -> Self {
        let mut hunt = Self {
            params,
            carrier_term,
            rule: Rule::new(seed),
            lives: vec![Life::In; sides.len()],
            still: vec![None; sides.len()],
            story: Story::default(),
            held_inputs: 0,
        };
        let start = 0u32.wrapping_sub(begun.played_ms);
        for (place, &side) in sides.iter().enumerate() {
            hunt.step(Event::Entered { place: rule_place(place), team: rule_team(side), now: Time::from_ms(start) }, start);
        }
        hunt.step(Event::Start { now: Time::from_ms(start) }, start);
        hunt.play_on_paper(begun, sides);
        hunt
    }

    /// The match from its start to the stand-in's tick 0, with nobody in it but the first place of the team that has the most rounds still
    /// to win: he brings each artefact home as it appears. All by the rule's own events, so what it leaves is a state the game can be in.
    fn play_on_paper(&mut self, begun: Begun, sides: &[Side]) {
        let mut to_win = begun.score;
        let start = 0u32.wrapping_sub(begun.played_ms);
        for step in 1..=begun.played_ms / TICK_MS {
            let tick = start.wrapping_add(step * TICK_MS);
            self.step(Event::Tick { now: Time::from_ms(tick) }, tick);
            let team = if to_win[1] > to_win[0] { RuleTeam::One } else { RuleTeam::Zero };
            if to_win[team.index()] > 0 && matches!(artefact_of(&self.rule), Some(Artefact::Lying { .. })) {
                let first = sides.iter().position(|&side| rule_team(side) == team).expect("a place of each team");
                let (place, now) = (rule_place(first), step_before(tick));
                self.step(Event::Take { place, now }, tick);
                self.step(Event::Deliver { place, now, ground: self.params.base(team) }, tick);
                to_win[team.index()] -= 1;
            }
        }
        let played = self.rule.score() == begun.score && matches!(self.rule.stage(), Stage::Play(_));
        assert!(played, "no match stands at {:?} after {} s: {:?}", begun.score, begun.played_ms / 1000, self.rule);
        self.story.cut_what_was_before();
    }

    /// The rule's step at the stand-in's `tick`, and what it changed noted.
    fn step(&mut self, event: Event, tick: u32) {
        let before = artefact_of(&self.rule);
        (self.rule, _) = self.rule.step(self.params, event);
        // Before tick 0 the clock has wrapped: a time under 0.
        self.story.note(before, artefact_of(&self.rule), &event, tick as i32, &self.rule, self.params);
    }

    /// Whom the respawn rule brings back at `tick`, asked before the rule's own tick of it (`Rule::spawning`).
    ///
    /// At a round's start the game gives a body that was alive a new life with a new spawn time too, as [`Game::spawn`] does: so a recorded
    /// match of real games has it.
    fn brought_back(&mut self, tick: u32) -> Vec<Place> {
        let due = |life: &Life| matches!(*life, Life::Out { back: Some(back) } if back <= tick);
        let spawning = self.rule.spawning(Time::from_ms(tick));
        let whom: Vec<Place> = match spawning {
            Spawning::Everyone => (0..self.lives.len()).collect(),
            Spawning::Native => (0..self.lives.len()).filter(|&place| due(&self.lives[place])).collect(),
            Spawning::Held => {
                for life in self.lives.iter_mut().filter(|life| due(life)) {
                    *life = Life::Out { back: None };
                }
                Vec::new()
            }
        };
        for &place in &whom {
            self.lives[place] = Life::In;
            self.still[place] = matches!(spawning, Spawning::Native).then(|| {
                self.story.returns.push(Return { by: place, wave: tick as i32, walks: None });
                self.story.returns.len() - 1
            });
        }
        whom
    }

    /// `place` died in the step `tick`, with the ground he let go of the artefact on under him.
    fn died(&mut self, place: Place, ground: Vec3, tick: u32) {
        let death = step_before(tick);
        self.lives[place] = Life::Out { back: self.rule.respawn_at(self.params, death).map(Time::ms) };
        self.still[place] = None;
        self.step(Event::Died { place: rule_place(place), now: death, ground: position(ground) }, tick);
    }

    /// `place` presses Use, his `feet` on the map, looking from `eye` along `dir` at a level `level` m on (none within the key's reach).
    fn use_key(&mut self, place: Place, [eye, dir]: [Vec3; 2], feet: Vec3, level: Option<f32>, tick: u32) {
        let view = View { eye: [eye.x, eye.y, eye.z], forward: [dir.x, dir.y, dir.z] };
        let (place, now) = (rule_place(place), step_before(tick));
        match self.rule.artefact(self.params) {
            ArtefactView::Lying { at, .. } if self.params.takes(&view, at, level) => self.step(Event::Take { place, now }, tick),
            ArtefactView::Carried { by, team } if by == place && self.params.delivers(&view, team, level) => {
                self.step(Event::Deliver { place, now, ground: position(feet) }, tick);
            }
            ArtefactView::Lying { .. } | ArtefactView::Carried { .. } | ArtefactView::Nowhere => {}
        }
    }

    /// `place` presses Drop, on the `ground` it falls to.
    fn drop_key(&mut self, place: Place, ground: Vec3, tick: u32) {
        self.step(Event::Drop { place: rule_place(place), now: step_before(tick), ground: position(ground) }, tick);
    }

    /// The living body at `place` takes its input of the step `tick`, with the `keys` down and its `turn`.
    pub(super) fn given(&mut self, place: Place, keys: u32, turn: (f32, f32), tick: u32) {
        if keys & WALKING != 0 && let Some(back) = self.still[place].take() {
            self.story.returns[back].walks = Some(tick as i32);
        }
        let Stage::Play(play) = self.rule.stage() else { return };
        let held = match play.round() {
            Round::Restart(Restart::Fade { .. } | Restart::Countdown { .. }) => true,
            Round::Restart(Restart::Decided { .. }) | Round::Hunt { .. } => false,
        };
        if held && (keys != 0 || turn != (0.0, 0.0)) {
            self.held_inputs += 1;
        }
    }

    /// The dead who come back by a wave, and when: the respawn rule's waiting places, as a world has them.
    pub(super) fn waiting(&self) -> Vec<(Place, u32)> {
        let back = |(place, life): (Place, &Life)| match *life {
            Life::Out { back: Some(back) } => Some((place, back)),
            Life::Out { back: None } | Life::In => None,
        };
        self.lives.iter().enumerate().filter_map(back).collect()
    }

    /// Whether a death is given a time to come back: the game's "this team may respawn", both teams' alike.
    pub(super) fn deaths_respawn(&self) -> bool {
        self.rule.respawns()
    }

    /// What both teams' screens show of it at `now`, as the server makes it from a world's rule.
    pub(super) fn shown(&self, now: u32) -> RoundShown<HuntArtefact> {
        RoundShown::of_hunt(&self.rule.hud(self.params, Time::from_ms(now)), self.params, now)
    }

    /// Who has it.
    pub(crate) fn carrier(&self) -> Option<Place> {
        self.rule.carrier().map(RulePlace::index)
    }

    /// The rounds won, by team.
    pub(crate) fn score(&self) -> [u32; 2] {
        self.rule.score().map(u32::from)
    }

    /// The map's numbers: its points, its bases and its times.
    pub(crate) fn params(&self) -> &'static Params {
        self.params
    }

    /// The match's end: who won it, when and why.
    pub(crate) fn result(&self) -> Option<(Outcome, Over)> {
        self.rule.result()
    }

    /// The match's time at `tick`: nothing is left of it through sudden death. As the game's time rule has it, which the live server gives
    /// its bots; sudden death's own clock they read off the picture ([`Self::shown`]).
    pub(crate) fn match_time(&self, tick: u32) -> MatchTime {
        let whole = self.params.match_time().get();
        let played = match self.rule.stage() {
            Stage::Idle => 0,
            Stage::Play(play) => Time::from_ms(tick).elapsed(play.start()),
            Stage::Over(_) => whole,
        };
        let [left_s, over_s, total_s] = [whole.saturating_sub(played), played.saturating_sub(whole), whole].map(|ms| ms as f32 / 1000.0);
        MatchTime { played_s: total_s - left_s + over_s, end: Some(KnownEnd { left_s, total_s }) }
    }
}

/// The hunt in the stand-in's step; nothing in a match of another mode.
impl Game {
    /// Before the players': who comes back, and the rule's own tick.
    pub(super) fn hunt_tick(&mut self) {
        // Those a zone killed after the step before.
        self.hunt_deaths();
        let tick = self.tick;
        let Some(hunt) = self.hunt.as_mut() else { return };
        let back = hunt.brought_back(tick);
        hunt.step(Event::Tick { now: Time::from_ms(tick) }, tick);
        let (carrier, term) = (hunt.carrier(), hunt.carrier_term);
        self.points = hunt.score();
        for (place, body) in self.bodies.iter_mut().enumerate() {
            body.artefact = (carrier == Some(place)).then_some(term);
        }
        for place in back {
            self.spawn(place);
        }
    }

    /// The rule is told of the bodies that died since it was last asked. A dead carrier's artefact lies on the ground under him.
    fn hunt_deaths(&mut self) {
        let Self { ref bodies, ref world, ref mut hunt, .. } = *self;
        let Some(hunt) = hunt else { return };
        for (place, body) in bodies.iter().enumerate().filter(|(_, body)| !body.alive) {
            if hunt.lives[place] == Life::In {
                hunt.died(place, ground_under(&world.grid, body.feet), body.dead_at);
            }
        }
    }

    /// The living players' Drop and Use of this step, `pressed` by place, after its deaths.
    pub(super) fn hunt_keys(&mut self, pressed: &[u32]) {
        self.hunt_deaths();
        let Self { ref bodies, ref world, ref mut hunt, ref mut points, tick, .. } = *self;
        let Some(hunt) = hunt else { return };
        for (place, body) in bodies.iter().enumerate().filter(|(_, body)| body.alive) {
            if pressed[place] & key::DROP != 0 {
                hunt.drop_key(place, ground_under(&world.grid, body.feet), tick);
            }
            if pressed[place] & key::USE != 0 {
                let (eye, dir) = Self::use_ray(body);
                hunt.use_key(place, [eye, dir], body.feet, world.grid.walkers_level_along(eye, dir, REACH), tick);
            }
        }
        *points = hunt.score();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, LazyLock};

    use artefact_hunt_rule::{BaseDef, RawParams, RawShape, Reason, Spawner};
    use mapdata::World;
    use survarium::v026g::maps::{GameMode, MapMode, RuleMode, playable_in};

    use super::super::super::body::tests::wall_x;
    use super::super::super::kin::{TICK_S, yaw_of};
    use super::super::super::tactics::tests::field_with_level;
    use super::super::super::{Bots, Clock, Trace, Tuning};
    use super::super::Arms;
    use super::super::standin::Kill;
    use super::super::standin_catch::tests::with_only_for_bullets;
    use super::*;

    /// The maps' (`docs/notes/artefact_hunt.md`, "The carrier").
    const CARRIER_TERM: f32 = -0.2;

    /// The one point of the field's artefact, and the middles of the two teams' bases, at their spawns.
    const POINT: Vec3 = Vec3::new(20.0, 0.0, 30.0);
    const BASES: [Vec3; 2] = [Vec3::new(8.0, 0.5, 15.0), Vec3::new(72.0, 0.5, 15.0)];

    /// The maps' numbers cut short: two minutes, two rounds win, an artefact after 8 to 12 s that lies 15 s, and 10 s once dropped, a wave
    /// every 20 s; the restart's 3, 1 and 5 s are the game's.
    static PARAMS: LazyLock<Params> = LazyLock::new(|| {
        let raw = RawParams {
            match_time: 120,
            time_needed_to_continue_match: 20,
            draw_additional_time: 30,
            time_before_new_round: 3,
            round_countdown_time: 5,
            score: 2,
            respawn_time: 20,
            vi_spawn_time: 10,
            vi_spawn_variation: 2,
            vi_not_picked_ttl: 15,
            vi_dropped_ttl: 10,
            drop_lift: 0.13,
            usable_radius: 0.3,
        };
        let shapes = BASES.map(|at| {
            [RawShape { kind: 1, position: at.to_array(), axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], half: [0.5; 3] }]
        });
        let base = |team: usize| BaseDef { team: team as u32, position: BASES[team].to_array(), shapes: &shapes[team] };
        Params::parse(&raw, &[Spawner { position: POINT.to_array() }], &[base(0), base(1)]).expect("the numbers of a map")
    });

    /// A match of `teams` on `world`, begun as `begun` says, that nobody plays but the test.
    fn game_on(world: Arc<World>, teams: &[u8], begun: Begun) -> Game {
        let mut game = Game::new(world, teams, 1, None, None);
        let sides: Vec<Side> = game.bodies.iter().map(|body| body.side).collect();
        game.hunt = Some(HuntRule::new(&PARAMS, CARRIER_TERM, &sides, 1, begun));
        game
    }

    fn game(teams: &[u8]) -> Game {
        game_on(field_with_level(&[], |_| {}), teams, Begun::default())
    }

    fn hunt(game: &Game) -> &HuntRule {
        game.hunt.as_ref().expect("a hunt")
    }

    /// Steps until `done`, at most `seconds` of them.
    fn run_until(game: &mut Game, seconds: u32, done: impl Fn(&Game) -> bool) {
        let most = game.tick + seconds * 1000;
        while !done(game) {
            assert!(game.tick < most, "not in {seconds} s: {:?}", hunt(game).rule);
            game.step();
        }
    }

    fn lies(game: &Game) -> bool {
        matches!(artefact_of(&hunt(game).rule), Some(Artefact::Lying { .. }))
    }

    /// `place` holds `keys` for the next step.
    fn press(game: &mut Game, place: Place, keys: u32) {
        let tick = game.tick + TICK_MS;
        game.inputs[place].push_back((tick, keys, (0.0, 0.0), None, Arms::fallback().primary.0));
    }

    /// `place` stands 1.2 m from `target`, on the side of larger x, looks at it and presses Use in the next step.
    fn stands_and_presses(game: &mut Game, place: Place, target: Vec3) {
        let feet = Vec3::new(target.x + 1.2, 0.0, target.z);
        let node = game.world.grid.locate(feet, 1.0);
        let body = &mut game.bodies[place];
        (body.feet, body.node, body.yaw, body.keys) = (feet, node, yaw_of([-1.0, 0.0]), 0);
        let miss = |pitch: f32| {
            let mut body = game.bodies[place].clone();
            (body.pitch, body.use_ray) = (pitch, None);
            game.ray_miss(&body, target)
        };
        let pitch = (0..=100).map(|n| n as f32 / 100.0 - 1.0).min_by(|a, b| miss(*a).total_cmp(&miss(*b))).expect("a pitch");
        assert!(miss(pitch) < 0.2, "no look from there meets it: {}", miss(pitch));
        game.bodies[place].pitch = pitch;
        press(game, place, key::USE);
    }

    /// [`stands_and_presses`]; the step after it the key is up.
    fn uses(game: &mut Game, place: Place, target: Vec3) {
        stands_and_presses(game, place, target);
        game.step();
        press(game, place, 0);
        game.step();
    }

    /// `place` takes the artefact where it lies and puts it into the base of his team.
    fn brings(game: &mut Game, place: Place) {
        run_until(game, 60, lies);
        uses(game, place, POINT);
        assert_eq!(hunt(game).carrier(), Some(place));
        uses(game, place, BASES[team_index(game, place)]);
    }

    fn team_index(game: &Game, place: Place) -> usize {
        usize::from(game.bodies[place].side.byte())
    }

    #[test]
    fn a_look_takes_it_a_look_at_his_base_brings_it_and_two_rounds_win() {
        let mut game = game(&[0, 1]);
        brings(&mut game, 0);
        let first = hunt(&game).story.clone();
        assert_eq!((hunt(&game).carrier(), game.points), (None, [1, 0]));
        let [artefact] = first.appearances[..] else { panic!("{first:?}") };
        assert!((8_000..=12_050).contains(&artefact.from), "{artefact:?}");
        assert!(artefact.at.distance_xz(POINT) < 0.01 && matches!(artefact.gone, Some((_, Gone::Delivered))), "{artefact:?}");
        let [carry] = first.carries[..] else { panic!("{first:?}") };
        assert!((carry.artefact, carry.by) == (0, 0) && matches!(carry.end, Some((_, CarryEnd::Delivered))), "{carry:?}");
        assert!(matches!(first.rounds[..], [RoundPlayed { from: 0, won: Some((_, side)) }] if side == Side::of_byte(0)), "{first:?}");
        // The next round: another artefact, and the second delivery is the match's last.
        brings(&mut game, 0);
        assert_eq!(hunt(&game).result(), None, "the three seconds after it are played");
        run_until(&mut game, 5, |game| hunt(game).result().is_some());
        let (outcome, over) = hunt(&game).result().expect("just asked");
        assert_eq!((outcome, over.reason(), game.points), (Outcome::Winner(RuleTeam::Zero), Reason::Collected, [2, 0]));
        assert_eq!(hunt(&game).story.rounds.len(), 2);
    }

    /// The use key's ray is for the walkers' level, for the take and for the delivery: what only bullets meet stops neither, a wall both.
    #[test]
    fn the_key_works_through_a_bush_and_not_through_a_wall() {
        let far_as = |world: Arc<World>| {
            let mut game = game_on(world, &[0, 1], Begun::default());
            run_until(&mut game, 20, lies);
            uses(&mut game, 0, POINT);
            let taken = hunt(&game).carrier() == Some(0);
            if !taken {
                let tick = game.tick;
                let hunt = game.hunt.as_mut().expect("a hunt");
                hunt.step(Event::Take { place: rule_place(0), now: step_before(tick) }, tick);
            }
            uses(&mut game, 0, BASES[0]);
            (taken, game.points)
        };
        let between = [wall_x(POINT.x + 0.7, 25.0, 35.0), wall_x(BASES[0].x + 0.9, 10.0, 20.0)].concat();
        assert_eq!(far_as(with_only_for_bullets(&[], &between, |_| {})), (true, [1, 0]));
        assert_eq!(far_as(with_only_for_bullets(&between, &[], |_| {})), (false, [0, 0]));
    }

    /// Left where it appeared it goes after its time, and so it does where a man let go of it.
    #[test]
    fn what_nobody_takes_goes() {
        let mut game = game(&[0, 1]);
        run_until(&mut game, 20, lies);
        run_until(&mut game, 20, |game| !lies(game));
        assert!(matches!(hunt(&game).story.appearances[..], [Appearance { gone: Some((_, Gone::Untaken)), .. }]), "{:?}", hunt(&game).story);
        run_until(&mut game, 20, lies);
        uses(&mut game, 0, POINT);
        press(&mut game, 0, key::DROP);
        game.step();
        let (carry, feet) = (*hunt(&game).story.carries.last().expect("his carry"), game.bodies[0].feet);
        assert!(matches!(carry.end, Some((_, CarryEnd::Dropped(at))) if at.distance_xz(feet) < 0.01), "{carry:?}");
        run_until(&mut game, 15, |game| !lies(game));
        assert_eq!(hunt(&game).story.appearances.last().and_then(|artefact| artefact.gone).map(|(_, how)| how), Some(Gone::LeftLying));
        assert_eq!((carry.artefact, hunt(&game).story.rounds.len()), (1, 1));
    }

    /// Both teams' dead come back at the wave their screens showed, whenever they fell; a dead carrier's artefact lies where he fell.
    #[test]
    fn the_dead_come_back_together_in_waves() {
        let mut game = game(&[0, 0, 1, 1]);
        run_until(&mut game, 20, lies);
        uses(&mut game, 0, POINT);
        let (feet, tick) = (game.bodies[0].feet, game.tick);
        game.kill(0, 2, Kill::Enemy, tick);
        game.step();
        assert_eq!(hunt(&game).carrier(), None);
        let carry = *hunt(&game).story.carries.last().expect("his carry");
        assert!(matches!(carry.end, Some((_, CarryEnd::Died(at))) if at.distance_xz(feet) < 0.01), "{carry:?}");
        let tick = game.tick;
        game.kill(2, 1, Kill::Enemy, tick);
        game.step();
        let wave = 20_000;
        assert!(game.tick < wave, "the wave is past at {}", game.tick);
        assert_eq!(hunt(&game).waiting(), [(0, wave), (2, wave)]);
        while game.tick + TICK_MS < wave {
            game.step();
            assert!(!game.bodies[0].alive && !game.bodies[2].alive, "back at {}", game.tick);
        }
        game.step();
        assert_eq!([0, 2].map(|place| (game.bodies[place].alive, game.bodies[place].spawned)), [(true, wave); 2]);
        assert!(hunt(&game).waiting().is_empty());
        // One of them walks after a while, the other never.
        press(&mut game, 0, key::CROUCH);
        game.step();
        press(&mut game, 0, key::FORWARD);
        game.step();
        let [first, second] = hunt(&game).story.returns[..] else { panic!("{:?}", hunt(&game).story.returns) };
        assert_eq!(first, Return { by: 0, wave: 20_000, walks: Some(20_100) });
        assert_eq!(second, Return { by: 2, wave: 20_000, walks: None });
    }

    /// At the fade's end everybody stands at a spawn point with a new life, who lived and who lay dead. In the countdown the game still
    /// takes his input: he walks, and it is counted.
    #[test]
    fn a_rounds_start_puts_everybody_at_his_spawns_and_holds_nobodys_input() {
        let mut game = game(&[0, 0, 1, 1]);
        run_until(&mut game, 20, lies);
        uses(&mut game, 0, POINT);
        let tick = game.tick;
        game.kill(3, 0, Kill::Enemy, tick);
        run_until(&mut game, 20, |game| game.tick >= 17_500);
        uses(&mut game, 0, BASES[0]);
        let decided = hunt(&game).story.rounds[0].won.expect("just won").0 as u32;
        // Three seconds of play, one of the fade, less the step a player's event is dated back. The wave of the dead one falls in them, and
        // does not bring him.
        let last_before = decided + 3_900;
        assert_eq!(hunt(&game).waiting(), [(3, 20_000)]);
        assert!((game.tick..last_before).contains(&20_000), "no wave in the restart of {decided}");
        while game.tick < last_before {
            game.step();
            assert!(!game.bodies[3].alive, "back at {}", game.tick);
        }
        game.step();
        let spawned = game.tick;
        for (place, body) in game.bodies.iter().enumerate() {
            assert!(body.alive && body.spawned == spawned, "place {place}: {} {}", body.alive, body.spawned);
            let home = game.world.map.spawns.iter().filter(|spawn| spawn.team == i32::from(body.side.byte()));
            let away = home.map(|spawn| spawn.position.distance_xz(body.feet)).fold(f32::INFINITY, f32::min);
            assert!(away < 0.5, "place {place} stands {away} m from a spawn point of his");
        }
        assert_eq!(hunt(&game).held_inputs, 0);
        let stood = game.bodies[1].feet;
        for _ in 0..20 {
            press(&mut game, 1, key::FORWARD);
            game.step();
        }
        assert_eq!(hunt(&game).held_inputs, 20);
        assert!(game.bodies[1].feet.distance_xz(stood) > 1.0, "the countdown held him");
        run_until(&mut game, 5, |game| hunt(game).story.rounds.len() == 2);
    }

    /// A match with bots, where a person, place 0, brings the artefact home. From the fade to the next round no bot sends a key, and in the
    /// countdown none thinks, changes its kit, is taken for stuck or learns that a walk is shut; before and after they play.
    #[test]
    fn a_rounds_restart_holds_the_bots() {
        let mut game = game(&[0, 0, 0, 0, 1, 1, 1]);
        let sides: Vec<Side> = game.bodies.iter().map(|body| body.side).collect();
        let driven: Vec<bool> = (0..sides.len()).map(|place| place > 0).collect();
        let mut bots = Bots::new(0xA13, RuleMode::ArtefactHunt, 0, &sides, &driven, &vec![None; sides.len()], Arc::new(Tuning::default()), Trace::none(0));
        let of_teams = playable_in(GameMode::TeamDeathmatch).next().expect("a Team Deathmatch in the test data");
        bots.set_artefact_of(&MapMode { artefact_hunt: Some(&PARAMS), artefact_carrier_movement: Some(CARRIER_TERM), ..*of_teams });
        bots.map_ready(game.world.clone());
        for place in 0..sides.len() {
            bots.entered(place, true, 0);
        }
        // What a bot is while it rests: when it thinks next, its kit, and what its watch over its walks has.
        let at_rest = |bots: &Bots, tick: u32| -> Vec<_> {
            let bots = bots.bots.iter().flatten();
            bots.map(|bot| (bot.clocks.next_think, bot.gear.kit, bot.stuck.walk_fail_state(tick))).collect()
        };
        let countdown = |game: &Game| matches!(hunt(game).rule.stage(), Stage::Play(play) if matches!(play.round(), Round::Restart(Restart::Countdown { .. })));
        let mut held: Vec<(u32, Vec<_>)> = Vec::new();
        let mut notes = Vec::new();
        for clock in (25..=30_000).step_by(25) {
            while game.tick + TICK_MS <= clock {
                match artefact_of(&hunt(&game).rule) {
                    Some(Artefact::Lying { .. }) if hunt(&game).story.rounds.len() == 1 => stands_and_presses(&mut game, 0, POINT),
                    Some(Artefact::Carried { .. }) => stands_and_presses(&mut game, 0, BASES[0]),
                    Some(Artefact::Lying { .. } | Artefact::Waiting { .. }) | None => {}
                }
                game.step();
            }
            if clock.is_multiple_of(1_000) && let Some((_, fixes, health, facts)) = game.world_at(clock / TICK_MS * TICK_MS - 300) {
                for (place, (fix, health)) in fixes.into_iter().zip(health).enumerate() {
                    bots.fixed(place, fix, Some(health));
                }
                bots.facts(facts);
            }
            let time = hunt(&game).match_time(clock);
            let (made, said) = bots.poll(Clock { clock, time, match_runs: true });
            made.iter().for_each(|made| game.take_input(&bots, made));
            if countdown(&game) {
                held.push((clock, at_rest(&bots, game.tick)));
                notes.extend(said.into_iter().map(|note| note.text));
            }
        }
        assert_eq!(hunt(&game).story.rounds.len(), 2, "one restart: {:?}", hunt(&game).story.rounds);
        assert_eq!(hunt(&game).held_inputs, 0);
        // The world that shows them at their spawn points comes a second in, and each side opens the round then.
        let opened = held[0].0 + 1_500;
        let rest: Vec<_> = held.iter().filter(|(clock, _)| *clock >= opened).collect();
        assert!(rest.len() > 100, "{} polls", rest.len());
        for (clock, bots) in &rest {
            assert_eq!(bots, &rest[0].1, "at {clock}");
            assert!(bots.iter().all(|(next_think, ..)| next_think <= clock), "a bot thought at {clock}: {bots:?}");
        }
        assert!(notes.iter().all(|note| !note.contains("stuck")), "{notes:?}");
        let moved: Vec<f32> = game.bodies[1..].iter().map(|body| body.moved).collect();
        assert!(moved.iter().all(|&m| m > 10.0), "they play: {moved:?}");
    }

    /// Level when the time runs out: nobody who falls then comes back, and the team with nobody left has lost.
    #[test]
    fn sudden_death_brings_nobody_back_and_ends_with_a_team() {
        let mut game = game_on(field_with_level(&[], |_| {}), &[0, 0, 1], Begun { score: [0, 0], played_ms: 119_000 });
        assert!(hunt(&game).deaths_respawn() && hunt(&game).match_time(0) == MatchTime::before_the_end(1.0, 120.0));
        assert_eq!(hunt(&game).story.sudden_death, None);
        run_until(&mut game, 2, |game| !hunt(game).deaths_respawn());
        assert_eq!(hunt(&game).story.sudden_death, Some(game.tick as i32));
        assert_eq!(hunt(&game).match_time(game.tick).left_s(), 0.0);
        let tick = game.tick;
        game.kill(0, 2, Kill::Enemy, tick);
        for _ in 0..400 {
            game.step();
        }
        assert!(!game.bodies[0].alive && hunt(&game).waiting().is_empty() && hunt(&game).result().is_none());
        let tick = game.tick;
        game.kill(2, 1, Kill::Enemy, tick);
        run_until(&mut game, 1, |game| hunt(game).result().is_some());
        let (outcome, over) = hunt(&game).result().expect("just asked");
        assert_eq!((outcome, over.reason()), (Outcome::Winner(RuleTeam::Zero), Reason::Wiped));
        assert_eq!(game.points, [1, 0]);
    }

    /// Nobody wins sudden death: a draw, by the rule.
    #[test]
    fn a_sudden_death_that_runs_out_is_a_draw() {
        let mut game = game_on(field_with_level(&[], |_| {}), &[0, 1], Begun { score: [1, 1], played_ms: 119_000 });
        assert_eq!(hunt(&game).score(), [1, 1]);
        run_until(&mut game, 40, |game| hunt(game).result().is_some());
        let (outcome, over) = hunt(&game).result().expect("just asked");
        assert_eq!((outcome, over.reason()), (Outcome::Draw, Reason::TimeOut));
        assert!((31_000..=31_200).contains(&game.tick), "over at {}", game.tick);
    }

    /// The carrier walks at his factor less the term, does not sprint with the sprint keys held, and keeps his gun.
    #[test]
    fn the_carrier_goes_slower_by_the_term_and_does_not_sprint() {
        let speed_with = |keys: u32| {
            let mut game = game(&[0, 1]);
            run_until(&mut game, 20, lies);
            uses(&mut game, 0, POINT);
            assert_eq!(hunt(&game).carrier(), Some(0));
            game.bodies[0].speed_level = 0.95;
            let mut walked = 0.0;
            for step in 0..40 {
                press(&mut game, 0, keys);
                game.step();
                // Past the walk's blend.
                walked += if step >= 20 { game.bodies[0].step_m } else { 0.0 };
            }
            assert!(!game.bodies[0].holds_battery(), "his hands are free");
            // Of the walk of a man at the nominal factor.
            walked / (20.0 * TICK_S) / game.kin.walk[0]
        };
        let (walks, sprints) = (speed_with(key::FORWARD), speed_with(key::FORWARD | key::SPRINT));
        assert!((walks - (0.95 + CARRIER_TERM)).abs() < 0.01, "he walks at {walks}");
        assert!((walks - sprints).abs() < 0.01, "with the sprint keys {sprints}, {walks} without");
    }

    #[test]
    fn a_match_begun_late_stands_at_its_score_with_only_its_own_story() {
        let sides = [0, 0, 1, 1].map(Side::of_byte);
        let of = |seed, begun| HuntRule::new(&PARAMS, CARRIER_TERM, &sides, seed, begun);
        let hunt = of(7, Begun { score: [1, 0], played_ms: 60_000 });
        assert_eq!((hunt.score(), hunt.carrier(), hunt.match_time(0)), ([1, 0], None, MatchTime::before_the_end(60.0, 120.0)));
        assert!(hunt.story.carries.is_empty() && hunt.story.rounds.len() == 1, "{:?}", hunt.story);
        assert!(hunt.story.rounds[0].from < 0 && hunt.story.rounds[0].won.is_none(), "{:?}", hunt.story);
        assert!(hunt.story.appearances.iter().all(|artefact| artefact.gone.is_none()), "{:?}", hunt.story);
        // Another seed is another match.
        assert_ne!(of(1, Begun::default()).rule, of(2, Begun::default()).rule);
        // Two rounds are not won in ten seconds.
        let never = Begun { score: [1, 1], played_ms: 10_000 };
        assert!(std::panic::catch_unwind(|| of(7, never)).is_err());
    }

    #[test]
    fn the_start_is_two_scores_and_the_seconds_played() {
        let of = |text: &str| Begun::of(&BenchSettings::from_pairs(&[("SRP_BENCH_HUNT_START", text)]));
        assert_eq!(Begun::of(&BenchSettings::from_pairs(&[])), Begun::default());
        assert_eq!((of(""), of("3,2,600")), (Begun::default(), Begun { score: [3, 2], played_ms: 600_000 }));
        for wrong in ["3,2", "3,2,x", "300,2,600", "3 2 600"] {
            assert!(std::panic::catch_unwind(|| of(wrong)).is_err(), "{wrong}");
        }
    }
}
