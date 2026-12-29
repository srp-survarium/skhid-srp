//! Two players and the quiet guide who leads them ([`Squad`]), and what he does in a match besides finding a gap: he takes the way that is
//! free, waits when he is told to, stays as long as his stop has him, needs no quiet where an enemy is about who hunts already, and goes
//! with the one player who is beside him when the other stays back.

use std::collections::VecDeque;

use super::super::body::tests::wall_x;
use super::super::encode::{Decision, Encoder};
use super::super::geom::yaw_to;
use super::super::kin::wrap;
use super::super::rng::Rng;
use crate::v026g::bots::InAFight;
use super::standin_sneak::queue;
use super::*;

/// The walls stand at this x, each from one z to another. From everywhere before them they hide the row of friends behind them.
const WALL_X: f32 = 26.0;
const WALLS_Z: [[f32; 2]; 2] = [[0.0, 16.6], [30.0, 37.0]];
/// The second one is no higher than it has to be for somebody who crouches, metres.
const LOW_M: f32 = 1.4;
pub(super) const BEHIND_X: f32 = 27.3;
/// Where the guide stands behind the first wall, and behind the second.
pub(super) const GUIDES_Z: [f32; 2] = [15.0, 34.5];
/// The same for each player.
pub(super) const PLAYERS_Z: [[f32; 2]; 2] = [[14.0, 13.1], [33.5, 32.5]];
/// From where they come up to the guide: he tells nothing to anybody so far off.
pub(super) const FAR_BEHIND_Z: [f32; 2] = [2.0, 0.9];
/// When they do, ms.
const COME_UP_MS: u32 = 5_000;
/// The guide's first two stops.
const FIRST: [f32; 2] = [BEHIND_X, GUIDES_Z[0]];
const NEXT: [f32; 2] = [BEHIND_X, GUIDES_Z[1]];
/// In the open, a stop after the second wall.
const LAST: [f32; 2] = [36.0, 30.0];
/// Far from every way, where a man sees none of them.
const AWAY: [f32; 2] = [78.0, 1.0];

/// A player who does what the guide says: he waits behind the wall, and goes to the next place, crouched, when he hears "now".
pub(super) struct Follower {
    place: Place,
    /// Where he is, or goes to at `goes_at`.
    to: Vec3,
    /// Where he goes with each "now" that he hears.
    ahead: VecDeque<Vec3>,
    heard: u32,
    /// He answers a word after so long, ms.
    answers_ms: u32,
    goes_at: u32,
    encoder: Encoder,
}

impl Follower {
    pub(super) fn is_told(&self) -> bool {
        self.heard > 0
    }

    /// The guide says "now", which is heard by those who are this near to him.
    fn hears_now(&mut self, within_m: f32, game: &Match) {
        let [him, guide] = [self.place, MATE].map(|place| game.game.bodies[place].feet);
        if (him - guide).length() <= within_m {
            self.heard += 1;
            self.goes_at = game.clock + self.answers_ms;
            self.to = self.ahead.pop_front().unwrap_or(self.to);
        }
    }

    pub(super) fn has_come(&self, game: &Match) -> bool {
        /// He is there when so near, metres.
        const THERE_M: f32 = 0.35;
        game.game.bodies[self.place].feet.distance_xz(self.to) <= THERE_M
    }

    /// What he does at this tick of the game, and the men's match hears of it as of every player.
    fn plays(&mut self, tick: u32, game: &mut Match) {
        let goes = tick >= self.goes_at && !self.has_come(game);
        let body = &game.game.bodies[self.place];
        let turn = (wrap(yaw_to(body.feet, self.to) - body.yaw), 0.0);
        let decision = Decision { keys: if goes { key::CROUCH | key::FORWARD } else { key::CROUCH }, turn };
        if let Some(input) = self.encoder.encode(tick, decision).0 {
            queue(&mut game.game, self.place, tick, &input);
            game.bots.input(self.place, tick, 0, &input);
        }
    }
}

/// A match of the guide, at [`MATE`]'s place, two players and two enemies.
pub(super) struct Squad {
    pub(super) game: Match,
    pub(super) players: [Follower; 2],
    /// What the guide has said, and when.
    said: Vec<(u32, Bark)>,
}

pub(super) fn stop(place: [f32; 2]) -> Leg {
    Leg::Stop(stands(place))
}

fn stands(place: [f32; 2]) -> Stop {
    Stop::bare(at(place))
}

pub(super) fn quiet(way: Vec<Leg>) -> Lead {
    Lead { way, how: How::Quiet, in_a_fight: InAFight::Joins, keeps: Keeps::default(), told: Told::ToCome }
}

impl Squad {
    /// The players begin at these places behind the first wall, and go to their own beside the guide. The enemies are far away.
    pub(super) fn begins(seed: u32, starts_z: [f32; 2], lead: Lead) -> Self {
        let mut solids = WALLS_Z.map(|[from, to]| wall_x(WALL_X, from, to));
        let of_second = solids[1].iter_mut().flat_map(|triangle| &mut triangle.v);
        of_second.for_each(|corner| corner.y = corner.y.min(LOW_M));
        let [first, second] = starts_z.map(|z| [BEHIND_X, z]);
        let setup = Setup { friend: Some(MATE), second: Some(second), solids: solids.concat(), seed, ..Setup::with_player_at(first) };
        let mut game = setup.begins();
        game.leads(at(FIRST), lead);
        let mut chances = Rng::new(seed.into());
        let players = [0, 1].map(|n| Follower {
            place: [PLAYER, SECOND][n],
            to: at([BEHIND_X, PLAYERS_Z[0][n]]),
            ahead: [[BEHIND_X, PLAYERS_Z[1][n]], [LAST[0], LAST[1] - 1.0 - n as f32]].map(at).into(),
            heard: 0,
            answers_ms: chances.range(300.0, 1_400.0) as u32,
            goes_at: COME_UP_MS,
            encoder: Encoder::default(),
        });
        let mut squad = Self { game, players, said: Vec::new() };
        for man in [GUARD, FAR] {
            squad.posts(man, AWAY, [79.0, 1.0]);
        }
        squad
    }

    /// This man has his post there and looks at one thing.
    fn posts(&mut self, man: Place, stands: [f32; 2], looks_at: [f32; 2]) {
        self.game.stands_at(man, at(stands));
        self.game.bots.give_duty(man, Some(Duty::Post(Post { at: at(stands), looks: vec![at(looks_at)], pace: None, pose: None, seat: None })));
    }

    /// 25 ms go by.
    pub(super) fn step(&mut self) {
        let Self { game, players, said } = self;
        let tick = game.game.tick + TICK_MS;
        if tick <= game.clock + 25 {
            players.iter_mut().for_each(|player| player.plays(tick, game));
        }
        game.step(MATE);
        for did in game.bots.take_done().into_iter().filter(|did| did.by == MATE) {
            said.push((game.clock, did.what));
            if did.what == Bark::GuideNow {
                let within_m = did.within_m.expect("a word for those beside him");
                players.iter_mut().for_each(|player| player.hears_now(within_m, game));
            }
        }
    }

    fn goes_on(&mut self, seconds: u32) {
        let until = self.game.clock + seconds * 1000;
        while self.game.clock < until {
            self.step();
        }
    }

    pub(super) fn first_said(&self, word: Bark) -> Option<u32> {
        self.said.iter().find(|(_, what)| *what == word).map(|&(when, _)| when)
    }

    /// He says "now" within so many seconds, and has not said it before. Gives when.
    fn sets_out(&mut self, seconds: u32) -> u32 {
        self.said.clear();
        let until = self.game.clock + seconds * 1000;
        while self.first_said(Bark::GuideNow).is_none() {
            assert!(self.game.clock < until, "he has said {:?}", self.said);
            self.step();
        }
        self.game.clock
    }

    fn guide(&self) -> Vec3 {
        self.game.game.bodies[MATE].feet
    }

    fn guide_is_at(&self, place: [f32; 2]) -> bool {
        self.guide().distance_xz(at(place)) <= 1.5
    }
}

/// One next stop is near, round the end of the wall, and the other far. The guard sees whoever comes to the near one, if he looks there.
#[test]
fn he_leads_them_the_way_that_is_free_and_the_shorter_one_if_both_are() {
    const NEAR: [f32; 2] = [24.5, 14.0];
    for (guard_looks_at, goes_to) in [([26.0, 4.0], NEXT), ([6.0, 14.0], NEAR)] {
        let fork = Leg::Fork(vec![vec![stands(NEAR)], vec![stands(NEXT)]]);
        let mut squad = Squad::begins(1, PLAYERS_Z[0], quiet(vec![stop(FIRST), fork]));
        squad.posts(GUARD, [16.0, 14.0], guard_looks_at);
        squad.sets_out(60);
        squad.goes_on(15);
        assert!(squad.guide_is_at(goes_to), "the guard looks at {guard_looks_at:?}, and the guide is at {:?}", squad.guide());
        assert_eq!(squad.game.level(GUARD), Alert::Calm);
    }
}

/// The guard looks away all the time, and from 10 s on he is to be relieved.
#[test]
fn he_waits_while_the_guard_near_the_way_is_relieved_and_not_for_one_far_off() {
    for (relieved, waits) in [(GUARD, true), (FAR, false)] {
        let mut squad = Squad::begins(1, PLAYERS_Z[0], quiet([FIRST, NEXT].map(stop).into()));
        squad.posts(GUARD, [16.0, 14.0], [6.0, 14.0]);
        // Keep the distant guard out of sight range of the crossing (60.8 m > 50 m, and > 40 m relief radius).
        squad.game.bots.set_kind(FAR, Kind { ahead_m: Some(Metres::of(50.0)), ..Kind::ANY_MAN });
        squad.game.bots.expect_relief(relieved, Some(10_000));
        squad.goes_on(25);
        assert_eq!(squad.first_said(Bark::GuideNow).is_none(), waits, "place {relieved} is relieved: {:?}", squad.said);
        if waits {
            squad.game.bots.expect_relief(relieved, None);
            squad.sets_out(10);
        }
    }
}

/// He is told so in the middle of the stretch: the gap was reckoned to its end.
#[test]
fn told_to_wait_he_goes_on_to_the_next_wall_and_stays_there_until_he_is_told_to_come() {
    let lead = quiet([FIRST, NEXT, LAST].map(stop).into());
    let mut squad = Squad::begins(1, PLAYERS_Z[0], lead.clone());
    squad.sets_out(20);
    squad.goes_on(4);
    assert!(!squad.guide_is_at(FIRST) && !squad.guide_is_at(NEXT), "{:?}", squad.guide());
    squad.game.bots.give_duty(MATE, Some(Duty::Lead(Lead { told: Told::ToWait, ..lead.clone() })));
    squad.said.clear();
    squad.goes_on(30);
    assert!(squad.guide_is_at(NEXT) && squad.first_said(Bark::GuideNow).is_none(), "{:?}, {:?}", squad.guide(), squad.said);
    squad.game.bots.give_duty(MATE, Some(Duty::Lead(lead)));
    squad.sets_out(20);
    squad.goes_on(15);
    assert!(squad.guide_is_at(LAST), "{:?}", squad.guide());
}

#[test]
fn he_stays_at_a_stop_as_long_as_it_says_though_the_way_is_free() {
    const STAYS_S: f64 = 12.0;
    let first = Stop { wait: Some(Span { low: STAYS_S, high: STAYS_S }), ..stands(FIRST) };
    let mut squad = Squad::begins(1, PLAYERS_Z[0], quiet(vec![Leg::Stop(first), stop(NEXT)]));
    let now = squad.sets_out(30);
    assert!((12_000..17_000).contains(&now), "at {now} ms");
}

/// Both men search for whoever killed a mate. The guard is kept at his place behind the long wall, from where he sees nothing of the way.
#[test]
fn an_enemy_who_hunts_near_the_way_ends_the_quiet_and_one_far_off_does_not() {
    const NEAR: [f32; 2] = [55.0, 6.0];
    for (guard_is_at, is_quiet) in [(NEAR, false), (AWAY, true)] {
        let mut squad = Squad::begins(1, FAR_BEHIND_Z, quiet([FIRST, [BEHIND_X, 30.0]].map(stop).into()));
        let kept = |squad: &mut Squad, seconds: u32| {
            for _ in 0..seconds * 40 {
                squad.game.stands_at(GUARD, at(guard_is_at));
                squad.game.stands_at(FAR, at(AWAY));
                squad.step();
            }
        };
        kept(&mut squad, 1);
        squad.game.senses(GUARD, SignKind::MateFell(FAR), guard_is_at);
        kept(&mut squad, 3);
        assert_eq!(squad.game.level(GUARD), Alert::Searching);
        kept(&mut squad, 18);
        assert!(squad.guide().z > 20.0, "he has not set out: {:?}, {:?}", squad.guide(), squad.said);
        assert_eq!(squad.first_said(Bark::GuideNow).is_some(), is_quiet, "a hunter at {guard_is_at:?}: {:?}", squad.said);
    }
}

#[test]
fn he_goes_on_with_the_player_beside_him_when_the_other_stays_far_behind() {
    let mut squad = Squad::begins(1, [PLAYERS_Z[0][0], FAR_BEHIND_Z[1]], quiet([FIRST, NEXT].map(stop).into()));
    squad.players[1].to = at([BEHIND_X, FAR_BEHIND_Z[1]]);
    squad.sets_out(20);
    squad.goes_on(15);
    assert!(squad.guide_is_at(NEXT), "{:?}", squad.guide());
    let Squad { game, players: [beside, behind], .. } = &squad;
    assert!(beside.is_told() && beside.has_come(game) && !behind.is_told() && behind.has_come(game));
}
