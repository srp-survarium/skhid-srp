//! Catch the Artifact (mode 19) as the stand-in plays it: the rule's own crate, `catch_battery_rule`, stepped as the exe patch steps it
//! (`docs/notes/catch-the-battery.md`): a tick of the rule before the players', the Use key's take by the rule's own test of the
//! view, the Drop key, a dead carrier's artefact on the ground under him at the next step. Nothing of the rule is written here;
//! here are what the crate asks of the world (who lives where, the level the view meets) and what the bench counts.

use catch_battery_rule::{Action, Artefact, Event, Params, Place as RulePlace, Play, Position, REACH, Rule, Tick, Time, View};
use mapdata::{Vec3, WalkGrid};
use survarium::v026g::match_msgs::TICK_MS;

use super::super::view::{LoneShown, Place};
use super::key;
use super::standin::{Body, Game};
use super::standin_ffa::{Goal, LoneRule};

/// A time somebody held the artefact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Hold {
    pub(crate) by: Place,
    pub(crate) from: u32,
    /// When it ended; none: he has it still.
    pub(crate) until: Option<u32>,
    /// It ended with his life.
    pub(crate) died: bool,
}

impl Hold {
    /// How long it was, or has been by `now`, ms.
    pub(crate) fn ms(&self, now: u32) -> u32 {
        self.until.unwrap_or(now).saturating_sub(self.from)
    }
}

/// The rule of a match, and what became of its artefact.
#[derive(Clone, Debug)]
pub(crate) struct CatchRule {
    params: &'static Params,
    rule: Rule,
    seed: u32,
    /// Ticks it lay on the ground, and those somebody had it.
    pub(crate) lying_ticks: u32,
    pub(crate) held_ticks: u32,
    /// Since when nobody has it: its first place, or its last carrier's drop. A return to another place does not start it again.
    free_since: Option<u32>,
    /// By take, how long it had been free, ms.
    pub(crate) free_before_take: Vec<u32>,
    pub(crate) holds: Vec<Hold>,
    /// The times it appeared at another place after lying untouched.
    pub(crate) returns: u32,
}

fn position(at: Vec3) -> Position {
    Position::from_metres([at.x, at.y, at.z]).unwrap_or_else(|| panic!("a body is at {at:?}, on no map"))
}

/// The ground under `feet`, where an artefact let go of there comes to lie, as the game has it (exe patch 78's ray,
/// `HuntWorld::ground_under`): the first of the walkers' level straight down from a little over them. A body at the edge of a platform
/// hangs over it, and the artefact falls to the platform's foot.
pub(super) fn ground_under(grid: &WalkGrid, feet: Vec3) -> Vec3 {
    const OVER_M: f32 = 0.23;
    let from = feet + Vec3::new(0.0, OVER_M, 0.0);
    let down = grid.walkers_level_along(from, Vec3::new(0.0, -1.0, 0.0), 200.0);
    down.map_or(feet, |down| from - Vec3::new(0.0, down, 0.0))
}

fn rule_place(place: Place) -> RulePlace {
    u8::try_from(place).ok().and_then(RulePlace::new).expect("a place of the match")
}

/// The rule's numbers for a test's map: every map's own (`scripts/mode-maps/make.py`), but `seconds` to win and one artefact on `places`.
pub(crate) fn params_on(places: &[[f32; 3]], seconds: u32) -> &'static Params {
    use catch_battery_rule::{RawItem, RawParams};
    let raw = RawParams { seconds_to_win: seconds, victory_items_count: 1, players_per_battery: 6, return_after_s: 60 };
    let item = RawItem { usable_radius: 0.3, drop_lift: 0.13 };
    Box::leak(Box::new(Params::new(raw, item, places).expect("the maps' numbers")))
}

impl CatchRule {
    /// The rule on a map of `params`; `seed` draws the artefact's places.
    pub(crate) fn new(params: &'static Params, seed: u64) -> Self {
        Self {
            params,
            rule: Rule::NEW,
            seed: (seed ^ seed >> 32) as u32,
            lying_ticks: 0,
            held_ticks: 0,
            free_since: None,
            free_before_take: Vec::new(),
            holds: Vec::new(),
            returns: 0,
        }
    }

    /// The rule's own step at `now`, before the players': `bodies` by place, each its feet, a dead one's the ground under them, and
    /// whether it lives.
    pub(crate) fn tick(&mut self, bodies: &[(Vec3, bool)], now: u32) {
        let mut living = [None; catch_battery_rule::PLACES];
        let mut fallen = [None; catch_battery_rule::PLACES];
        for (place, &(feet, alive)) in bodies.iter().enumerate() {
            *(if alive { &mut living[place] } else { &mut fallen[place] }) = Some(position(feet));
        }
        let tick = Tick { now: Time::from_ms(now), dt: TICK_MS, play: Play::Playing, players: bodies.len(), seed: self.seed, living, fallen };
        self.step(Event::Tick(tick), now, true);
        for artefact in self.rule.artefacts() {
            match artefact {
                Artefact::Lying { .. } => self.lying_ticks += 1,
                Artefact::Carried { .. } => self.held_ticks += 1,
            }
        }
    }

    /// `place` presses Use, looking from `eye` along `dir` at a level `level` m on (none within the key's reach).
    pub(crate) fn use_key(&mut self, place: Place, eye: Vec3, dir: Vec3, level: Option<f32>, now: u32) {
        let view = View { eye: [eye.x, eye.y, eye.z], forward: [dir.x, dir.y, dir.z] };
        let met = self.rule.artefacts().iter().position(|artefact| match artefact {
            Artefact::Lying { at, .. } => self.params.takes(&view, *at, level),
            Artefact::Carried { .. } => false,
        });
        if let Some(artefact) = met {
            self.step(Event::Take { place: rule_place(place), artefact: artefact as u8 }, now, false);
        }
    }

    /// `place` presses Drop, `feet` on the ground it falls to.
    pub(crate) fn drop_key(&mut self, place: Place, feet: Vec3, now: u32) {
        self.step(Event::Drop { place: rule_place(place), ground: position(feet), now: Time::from_ms(now) }, now, false);
    }

    /// The rule's step, and its actions counted. `of_tick`: a drop in it is a dead carrier's.
    fn step(&mut self, event: Event, now: u32, of_tick: bool) {
        for action in self.rule.step(self.params, event).iter() {
            match action {
                Action::Score { .. } => {}
                Action::Appeared { .. } => {
                    self.returns += u32::from(self.free_since.is_some());
                    self.free_since.get_or_insert(now);
                }
                Action::Taken { by, .. } => {
                    self.free_before_take.push(now.saturating_sub(self.free_since.take().unwrap_or(now)));
                    self.holds.push(Hold { by: by.index(), from: now, until: None, died: false });
                }
                Action::Dropped { .. } => {
                    self.free_since = Some(now);
                    if let Some(hold) = self.holds.last_mut() {
                        (hold.until, hold.died) = (Some(now), of_tick);
                    }
                }
            }
        }
    }

    /// Who has it.
    pub(crate) fn carrier(&self) -> Option<Place> {
        self.rule.carriers().next().map(RulePlace::index)
    }

    /// `place`'s time held, ms.
    pub(crate) fn held_ms(&self, place: Place) -> u32 {
        self.rule.held(place).ms()
    }

    /// The held time that wins, s.
    pub(crate) fn goal_s(&self) -> u32 {
        self.params.limits().target().seconds()
    }

    /// Who held it for the goal.
    pub(crate) fn winner(&self) -> Option<Place> {
        let limits = self.params.limits();
        self.rule.reached(limits).then(|| (0..catch_battery_rule::PLACES).find(|&place| self.rule.held(place) == limits.target())).flatten()
    }

    /// What every player's HUD shows of it, as a world tells the bots.
    pub(crate) fn shown(&self) -> Option<LoneShown> {
        LoneShown::of_catch(&self.rule, self.params)
    }
}

/// The rule in the stand-in's tick; nothing in a match of another.
impl Game {
    /// Its own step, before the players'. Whoever has held the artefact for the goal then has won.
    pub(super) fn catch_tick(&mut self) {
        let Self { ref bodies, ref world, ref mut lone, tick, .. } = *self;
        if let Some(LoneRule { goal: Goal::Catch(rule), won, .. }) = lone {
            let carrier = rule.carrier();
            let at = |(place, body): (Place, &Body)| {
                let fell = !body.alive && carrier == Some(place);
                (if fell { ground_under(&world.grid, body.feet) } else { body.feet }, body.alive)
            };
            let bodies: Vec<(Vec3, bool)> = bodies.iter().enumerate().map(at).collect();
            rule.tick(&bodies, tick);
            if won.is_none() {
                *won = rule.winner().map(|place| (place, tick));
            }
        }
    }

    /// The living players' Drop and Use of this tick, `pressed` by place.
    pub(super) fn catch_keys(&mut self, pressed: &[u32]) {
        let tick = self.tick;
        let Some(LoneRule { goal: Goal::Catch(rule), .. }) = self.lone.as_mut() else {
            return;
        };
        for (place, body) in self.bodies.iter().enumerate().filter(|(_, body)| body.alive) {
            if pressed[place] & key::DROP != 0 {
                rule.drop_key(place, ground_under(&self.world.grid, body.feet), tick);
            }
            if pressed[place] & key::USE != 0 {
                let (eye, dir) = Self::use_ray(body);
                rule.use_key(place, eye, dir, self.world.grid.walkers_level_along(eye, dir, REACH), tick);
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::sync::Arc;

    use mapdata::{MapData, RayTree, Triangle, World};

    use super::super::super::body::tests::{floor, wall_x};
    use super::super::super::tactics::tests::{field_with_level, solo_points};
    use super::*;

    /// One artefact on one of `places`, taken from within reach by a look at it; 20 s of it win.
    fn rule_on(places: &[[f32; 3]]) -> CatchRule {
        CatchRule::new(params_on(places, 20), 1)
    }

    /// Two places far apart.
    fn rule() -> CatchRule {
        rule_on(&[[0.0, 0.0, 0.0], [100.0, 0.0, 0.0]])
    }

    fn lying_at(rule: &CatchRule) -> Vec3 {
        match rule.rule.artefacts() {
            [Artefact::Lying { at, .. }] => Vec3::from_array(at.metres()),
            other => panic!("{other:?}"),
        }
    }

    /// Looking straight down at it from where he stands.
    fn take(rule: &mut CatchRule, place: Place, now: u32) {
        let eye = lying_at(rule) + Vec3::new(0.0, 1.6, 0.0);
        rule.use_key(place, eye, Vec3::new(0.0, -1.0, 0.0), None, now);
    }

    #[test]
    fn it_is_taken_by_a_look_held_dropped_by_a_death_and_won_by_the_time() {
        let mut rule = rule();
        let far = Vec3::new(50.0, 0.0, 50.0);
        let mut bodies = [(far, true), (far, true)];
        rule.tick(&bodies, 50);
        assert_eq!((rule.carrier(), rule.lying_ticks), (None, 1));
        // A level between the eye and it stops the key.
        let eye = lying_at(&rule) + Vec3::new(0.0, 1.6, 0.0);
        rule.use_key(0, eye, Vec3::new(0.0, -1.0, 0.0), Some(0.5), 100);
        assert_eq!(rule.carrier(), None);
        take(&mut rule, 0, 1_050);
        assert_eq!((rule.carrier(), rule.free_before_take.clone()), (Some(0), vec![1_000]));
        for tick in 0..100 {
            rule.tick(&bodies, 1_100 + tick * 50);
        }
        assert_eq!((rule.held_ms(0), rule.held_ms(1), rule.winner()), (5_000, 0, None));
        // He dies: it falls where he stands at the rule's next step.
        bodies[0].1 = false;
        rule.tick(&bodies, 6_100);
        assert_eq!((rule.carrier(), rule.held_ms(0)), (None, 5_000));
        assert_eq!(rule.holds, [Hold { by: 0, from: 1_050, until: Some(6_100), died: true }]);
        assert!(lying_at(&rule).distance_xz(far) < 0.01);
        // The other holds it for the goal, and the rule stops there.
        take(&mut rule, 1, 7_100);
        for tick in 0..500 {
            rule.tick(&bodies, 7_150 + tick * 50);
        }
        assert_eq!((rule.winner(), rule.held_ms(1), rule.goal_s()), (Some(1), 20_000, 20));
        assert_eq!(rule.free_before_take, [1_000, 1_000]);
    }

    #[test]
    fn untouched_it_goes_to_another_place_and_is_free_all_along() {
        let mut rule = rule();
        let bodies = [(Vec3::new(50.0, 0.0, 50.0), true); 2];
        rule.tick(&bodies, 0);
        let first = lying_at(&rule);
        rule.tick(&bodies, 60_000);
        assert_ne!(lying_at(&rule), first);
        assert_eq!(rule.returns, 1);
        take(&mut rule, 0, 61_000);
        assert_eq!(rule.free_before_take, [61_000]);
        rule.drop_key(0, Vec3::new(20.0, 0.0, 0.0), 62_000);
        assert_eq!(rule.holds, [Hold { by: 0, from: 61_000, until: Some(62_000), died: false }]);
    }

    /// It lies on the ground under its carrier, on his feet or in the air. At the edge of a platform one whose middle hangs over it lets it
    /// fall to the platform's foot, one whose middle stands on it does not. What only bullets meet is no ground.
    #[test]
    fn it_falls_to_the_ground_under_its_carrier() {
        let world = with_only_for_bullets(&floor(10.0, 5.0, 15.0, 10.0, 0.8), &floor(15.0, 5.0, 25.0, 10.0, 0.1), solo_points);
        let falls_to = |x: f32, y: f32| ground_under(&world.grid, Vec3::new(x, y, 7.0)).y;
        for (x, y, ground_m) in [(20.0, 0.0, 0.0), (20.0, 2.0, 0.0), (20.0, 9.0, 0.0), (14.9, 0.8, 0.8), (15.1, 0.8, 0.0)] {
            assert!((falls_to(x, y) - ground_m).abs() < 0.01, "from ({x}, {y}): {}", falls_to(x, y));
        }
    }

    /// The field with `solids` and its map changed by `edit`, and with `bullets_only`, which only bullets meet: a bush, a net.
    pub(in super::super) fn with_only_for_bullets(solids: &[Triangle], bullets_only: &[Triangle], edit: impl FnOnce(&mut MapData)) -> Arc<World> {
        let World { map, grid, .. } = Arc::try_unwrap(field_with_level(solids, edit)).ok().expect("a new world");
        Arc::new(World::assemble(map, grid, RayTree::build(&[solids, bullets_only].concat()).into()))
    }

    /// A match of two on `world`: the first stood 0.8 m from the artefact, looked at it and pressed Use.
    fn after_his_use(world: &Arc<World>) -> Game {
        use super::super::super::tuning::{CrewTunings, Tuning};
        use super::super::Arms;
        use super::super::seats::Seat;
        use survarium::v026g::lobby::rooms::RoomSize;
        let seats = Seat::of_room(RoomSize::InAll(2), &CrewTunings::new(Arc::new(Tuning::default())));
        let lone = LoneRule::new(&world.map, 2, Goal::Catch(rule_on(&[[20.0, 0.0, 12.0]])), 1);
        let mut game = Game::seated(world.clone(), &seats, 1, None, None, Some(lone));
        game.step();
        let at = lying_at(catch(&game));
        for (place, body) in game.bodies.iter_mut().enumerate() {
            body.feet = at + Vec3::new(0.8, 0.0, place as f32);
            body.node = world.grid.locate(body.feet, 1.0);
        }
        game.bodies[0].yaw = super::super::super::kin::yaw_of([-1.0, 0.0]);
        let aim = |pitch: f32| {
            let mut body = game.bodies[0].clone();
            (body.pitch, body.use_ray) = (pitch, None);
            game.ray_miss(&body, at)
        };
        let down = (0..=100).map(|n| n as f32 / 100.0 - 1.0).min_by(|a, b| aim(*a).total_cmp(&aim(*b))).expect("a pitch");
        assert!(aim(down) < 0.3, "no look from there meets it: {}", aim(down));
        game.bodies[0].pitch = down;
        let tick = game.tick + TICK_MS;
        game.inputs[0].push_back((tick, key::USE, (0.0, 0.0), None, Arms::fallback().primary.0));
        game.step();
        game
    }

    fn catch(game: &Game) -> &CatchRule {
        match &game.lone.as_ref().expect("a lone match").goal {
            Goal::Catch(rule) => rule,
            other => panic!("{other:?}"),
        }
    }

    /// In the stand-in's own tick: a body that looks at the artefact takes it with the use key and keeps his gun, the world shows
    /// everyone who has it, his death lets it fall where he stands, and the held time of the goal ends the match.
    #[test]
    fn a_body_takes_it_with_its_key_and_its_death_drops_it() {
        use super::super::super::view::ArtefactOnMap;
        use super::super::standin::Kill;
        let mut game = after_his_use(&field_with_level(&[], solo_points));
        assert_eq!(catch(&game).carrier(), Some(0));
        assert!(matches!(game.lone.as_ref().and_then(LoneRule::shown), Some(LoneShown::Catch { artefact: Some(ArtefactOnMap::Carried { by: 0 }), .. })));
        assert_eq!(game.bodies[0].carrying, None, "it is no battery in his hands");
        game.step();
        assert_eq!(catch(&game).held_ms(0), TICK_MS);
        let (feet, now) = (game.bodies[0].feet, game.tick);
        game.kill(0, 1, Kill::Enemy, now);
        game.step();
        assert_eq!(catch(&game).carrier(), None);
        assert!(lying_at(catch(&game)).distance_xz(feet) < 0.01);
        assert!(game.lone.as_ref().is_some_and(|lone| lone.won.is_none()));
    }

    /// The key's ray is for the walkers' level, as the exe's (24h / 2): it gives the artefact through what only bullets meet, and not
    /// through a wall.
    #[test]
    fn the_key_takes_it_through_a_bush_and_not_through_a_wall() {
        let between = wall_x(20.4, 5.0, 20.0);
        let taken_on = |world| catch(&after_his_use(&world)).carrier();
        assert_eq!(taken_on(with_only_for_bullets(&[], &between, solo_points)), Some(0));
        assert_eq!(taken_on(with_only_for_bullets(&between, &[], solo_points)), None);
    }
}
