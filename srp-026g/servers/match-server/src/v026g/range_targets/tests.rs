//! The targets' driver against a small kinematic stand-in of the game: a body walks along its yaw at a speed while
//! `FORWARD` is held, turns by its inputs' turns at their ticks, dies and comes back at a spawn point; a world every 2 s,
//! every 1 s while a target waits to see its body. The stations and spawn points are the 0.69d range's.

use super::*;
use survarium::v026g::shooting_range::fixtures::{self, SPAWNS, Station};

/// The stand-in's walking speed, m/s: not the driver's guess, which a world corrects.
const SPEED: f32 = 3.4;
/// From a death to the respawn, ms (the range's mode).
const RESPAWN_MS: u32 = 3_000;
/// The stand-in's step, ms.
const STEP_MS: u32 = 10;

fn stations() -> &'static Stations {
    Box::leak(Box::new(fixtures::donor_stations()))
}

/// The stations' index of a donor station: the posts are the donor's vertices 0 to 5 in order, the loops start at 6
/// and at 10.
fn role_of(station: Station) -> (Option<(usize, Stance)>, Option<usize>) {
    match station {
        Station::Post(vertex) => (Some((vertex, if vertex == 2 || vertex == 3 { Stance::Crouched } else { Stance::Standing })), None),
        Station::Loop(6) => (None, Some(0)),
        Station::Loop(_) => (None, Some(1)),
    }
}

/// A seeded generator (xorshift).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// One stand-in body.
#[derive(Clone, Debug)]
struct StandIn {
    alive: bool,
    feet: Point,
    yaw: f32,
    /// The actions mask of its last input.
    keys: u32,
    life: u32,
    respawn_at: Option<u32>,
    /// It does not move whatever it holds (a wall in its way).
    stuck: bool,
    /// Whether it moved in the last step.
    moving: bool,
}

/// The stand-in game: the targets' driver, the bodies, the inputs and their check.
struct Game {
    targets: RangeTargets,
    /// By place; place 0 is the player's, no body here.
    bodies: Vec<Option<StandIn>>,
    pending: Vec<(usize, PlayerInput, u32)>,
    clock: u32,
    next_world: u32,
    /// The input rules' check: by place, the last input's tick and mask.
    last: Vec<(Option<u32>, u32)>,
    /// Every input sent, with the clock it was sent at.
    sent: Vec<(u32, TargetInput)>,
    /// The mask each body held when it came back.
    respawn_keys: Vec<u32>,
    rng: Rng,
}

impl Game {
    /// Targets at places 1.. at `spawns` (a donor spawn point and the yaw it faces), entered at 0; `None`: dead, back at
    /// a spawn after the respawn time.
    fn new(spawns: &[Option<(Point, f32)>], seed: u64) -> Self {
        let mut targets = RangeTargets::new(1, stations(), std::iter::once(false).chain(spawns.iter().map(|_| true)));
        let mut bodies = vec![None];
        for (n, spawn) in spawns.iter().enumerate() {
            targets.entered(n + 1);
            bodies.push(Some(match *spawn {
                Some((feet, yaw)) => StandIn {
                    alive: true,
                    feet,
                    yaw,
                    keys: 0,
                    life: 0,
                    respawn_at: None,
                    stuck: false,
                    moving: false,
                },
                None => StandIn {
                    alive: false,
                    feet: [0.0; 3],
                    yaw: 0.0,
                    keys: 0,
                    life: 0,
                    respawn_at: Some(RESPAWN_MS),
                    stuck: false,
                    moving: false,
                },
            }));
        }
        let places = bodies.len();
        Self {
            targets,
            bodies,
            pending: Vec::new(),
            clock: 0,
            next_world: 0,
            last: vec![(None, 0); places],
            sent: Vec::new(),
            respawn_keys: Vec::new(),
            rng: Rng(seed | 1),
        }
    }

    fn body(&self, place: usize) -> &StandIn {
        self.bodies[place].as_ref().expect("a target")
    }

    fn body_mut(&mut self, place: usize) -> &mut StandIn {
        self.bodies[place].as_mut().expect("a target")
    }

    fn kill(&mut self, place: usize) {
        let clock = self.clock;
        let body = self.body_mut(place);
        if body.alive {
            body.alive = false;
            body.respawn_at = Some(clock + RESPAWN_MS);
        }
    }

    /// A free spawn point: no living body within a metre of it (as the game's point rule takes one).
    fn free_spawn(&mut self) -> (Point, f32) {
        let free: Vec<(Point, f32)> = SPAWNS
            .iter()
            .enumerate()
            .filter(|(_, (spawn, _))| {
                !self.bodies.iter().flatten().any(|body| body.alive && distance(flat(body.feet), flat(*spawn)) < 1.0)
            })
            .map(|(n, (spawn, _))| (*spawn, n as f32 * 0.7 - 2.5))
            .collect();
        let n = self.rng.below(free.len().max(1) as u64) as usize;
        free.get(n).copied().unwrap_or((SPAWNS[0].0, 0.0))
    }

    /// One step: the inputs of this tick played, a world if one is due, the driver's inputs taken, the bodies moved.
    fn step(&mut self) {
        let clock = self.clock;
        // The inputs at their ticks.
        self.pending.sort_by_key(|(_, _, time)| *time);
        let (now, later): (Vec<_>, Vec<_>) = self.pending.drain(..).partition(|(_, _, time)| *time <= clock);
        self.pending = later;
        for (place, input, _) in now {
            let body = self.body_mut(place);
            body.yaw += half_value(u16::from_le_bytes([input.rotation[0], input.rotation[1]]));
            body.keys = input.actions;
        }
        // Respawns, at a free point, with whatever the body last held.
        for place in 1..self.bodies.len() {
            if self.body(place).respawn_at.is_some_and(|at| at <= clock) {
                let (feet, yaw) = self.free_spawn();
                let body = self.body_mut(place);
                (body.alive, body.feet, body.yaw, body.life, body.respawn_at) = (true, feet, yaw, clock, None);
                let keys = body.keys;
                self.respawn_keys.push(keys);
            }
        }
        // A world.
        if clock >= self.next_world {
            let shown: Vec<Shown> = self
                .bodies
                .iter()
                .map(|body| match body {
                    None => Shown::Unseen,
                    Some(body) if !body.alive => Shown::Dead,
                    Some(body) => Shown::Alive(Body {
                        feet: body.feet,
                        yaw: body.yaw,
                        speed: Some(if body.moving { SPEED } else { 0.0 }),
                        life: body.life,
                        health: 1.0,
                        medkit: false,
                    }),
                })
                .collect();
            self.targets.world(clock, &shown);
            let period = self.targets.world_period(Duration::from_secs(5), Duration::from_secs(2));
            self.next_world = clock + period.as_millis() as u32;
        }
        // The driver's inputs, checked against the input rules.
        for input in self.targets.due(clock) {
            self.check(clock, input);
            self.pending.push((input.place, input.input(), input.time));
            self.sent.push((clock, input));
        }
        // The bodies move.
        for body in self.bodies.iter_mut().flatten() {
            body.moving = body.alive && !body.stuck && body.keys & key::FORWARD != 0;
            if body.moving {
                let [dx, dz] = facing(body.yaw);
                let step = SPEED * STEP_MS as f32 / 1000.0;
                body.feet = [body.feet[0] + dx * step, body.feet[1], body.feet[2] + dz * step];
            }
        }
        self.clock += STEP_MS;
    }

    /// An input against the rules: only `FORWARD` and `CROUCH`, on the grid, 50 to 100 ms ahead of the clock, one a
    /// tick and in order, a yaw turn under π and no pitch, sent only when the keys change or it turns.
    fn check(&mut self, clock: u32, input: TargetInput) {
        let wire = input.input();
        assert_eq!(wire.actions & !(key::FORWARD | key::CROUCH), 0, "{input:?}");
        assert_eq!(wire.actions, input.keys.bits());
        assert_eq!(input.time % TICK_MS, 0, "{input:?}");
        assert!((clock + 1..=clock + 100).contains(&input.time), "{input:?} at {clock}");
        assert_eq!(wire.time, WireTime::tick(input.time));
        assert_eq!(&wire.rotation[2..], &[0, 0], "no pitch: {input:?}");
        let yaw = half_value(u16::from_le_bytes([wire.rotation[0], wire.rotation[1]]));
        assert!(yaw.is_finite() && yaw.abs() < PI, "{input:?}");
        assert!(wire.rotation_is_sane());
        assert_eq!(input.turn.is_some(), yaw != 0.0);
        let (last_time, last_keys) = self.last[input.place];
        assert!(last_time.is_none_or(|last| last < input.time), "{input:?} after {last_time:?}");
        assert!(wire.actions != last_keys || input.turn.is_some(), "{input:?} changes nothing");
        self.last[input.place] = (Some(input.time), wire.actions);
    }

    fn run(&mut self, ms: u32) {
        for _ in 0..ms / STEP_MS {
            self.step();
        }
    }
}

/// The distance from a point to a loop's path.
fn off_path(lp: usize, at: Flat) -> f32 {
    let corners = stations().loops()[lp].corners();
    (0..corners.len())
        .map(|n| along(at, flat(corners[n]), flat(corners[(n + 1) % corners.len()])).1)
        .fold(f32::INFINITY, f32::min)
}

/// The mask: 40 simulated minutes of eight targets killed at random (a seeded generator) and coming back at the free
/// spawn points send no actions bit outside `FORWARD | CROUCH`, and no input breaks the input rules (`Game::check`, on
/// every input). Every body comes back holding nothing.
#[test]
fn range_targets_never_send_a_bit_outside_the_mask_in_a_long_session() {
    let spawns: Vec<Option<(Point, f32)>> = SPAWNS.iter().map(|(spawn, _)| Some((*spawn, 0.5))).collect();
    let mut game = Game::new(&spawns, 0x5EED_2026);
    let mut kills = 0;
    while game.clock < 40 * 60 * 1000 {
        // Each target dies about every 40 s.
        if game.clock.is_multiple_of(100) {
            for place in 1..game.bodies.len() {
                if game.body(place).alive && game.rng.below(400) == 0 {
                    game.kill(place);
                    kills += 1;
                }
            }
            // Never two walkers on one loop.
            for lp in 0..2 {
                let walkers = (1..game.bodies.len())
                    .filter(|&place| matches!(game.targets.role(place), Some(Role::Walker { lp: its, .. }) if its == lp))
                    .count();
                assert!(walkers <= 1, "loop {lp}: {walkers} walkers at {} ms", game.clock);
            }
        }
        game.step();
    }
    assert!(kills > 300, "{kills} kills");
    assert_eq!(game.respawn_keys.len(), kills - game.bodies.iter().flatten().filter(|body| !body.alive).count());
    assert!(game.respawn_keys.iter().all(|&keys| keys == 0), "a body came back holding {:?}", game.respawn_keys);
    let keys = |wanted: Keys| game.sent.iter().filter(|(_, input)| input.keys == wanted).count();
    // It played every role: walks, crouches, lets go, turns.
    assert!(
        keys(Keys::Walk) > 100 && keys(Keys::Crouch) > 20 && keys(Keys::Stand) > 50,
        "walk {}, crouch {}, stand {}",
        keys(Keys::Walk),
        keys(Keys::Crouch),
        keys(Keys::Stand)
    );
    assert!(game.sent.iter().filter(|(_, input)| input.turn.is_some()).count() > 300);
}

/// Each of the donor's eight spawn points leads to its station's role; a crouched post holds `CROUCH`, a standing one
/// nothing, a loop's start walks.
#[test]
fn each_donor_spawn_point_leads_to_its_stations_role() {
    for (spawn, station) in SPAWNS {
        let mut game = Game::new(&[Some((spawn, 1.0))], 7);
        game.run(1_000);
        let role = game.targets.role(1).expect("shown alive");
        let body = game.body(1).clone();
        match role_of(station) {
            (Some((post, stance)), None) => {
                assert_eq!(role, Role::Post { post, stance }, "{station:?}");
                let held = if stance == Stance::Crouched { key::CROUCH } else { 0 };
                assert_eq!(body.keys, held, "{station:?}");
                assert!(game.sent.iter().all(|(_, input)| input.turn.is_none()), "a post never turns");
                assert!(distance(flat(body.feet), flat(spawn)) < 1e-3, "{station:?} moved");
            }
            (None, Some(lp)) => {
                assert!(matches!(role, Role::Walker { lp: its, walk: Walk::Walking(_) } if its == lp), "{station:?}: {role:?}");
                assert_eq!(body.keys, key::FORWARD);
            }
            _ => unreachable!(),
        }
    }
}

/// A walker on either loop, with the donor's corners, stays within 1.5 m of its loop's path for 10 minutes, and goes
/// round it.
#[test]
fn a_walker_stays_on_its_loop_for_ten_minutes() {
    for (spawn, station) in SPAWNS.into_iter().filter(|(_, station)| matches!(station, Station::Loop(_))) {
        let (_, Some(lp)) = role_of(station) else { unreachable!() };
        let mut game = Game::new(&[Some((spawn, -2.0))], 11);
        let first = flat(stations().loops()[lp].corners()[0]);
        let (mut laps, mut away) = (0, false);
        let mut worst: f32 = 0.0;
        while game.clock < 10 * 60 * 1000 {
            game.step();
            let at = flat(game.body(1).feet);
            worst = worst.max(off_path(lp, at));
            let near = distance(at, first) < 1.0;
            if near && away {
                laps += 1;
            }
            away = !near && (away || distance(at, first) > 5.0);
        }
        assert!(worst <= 1.5, "loop {lp}: {worst:.2} m off its path");
        // 600 s at 3.4 m/s round a loop of about 36 m: some 56 laps.
        assert!(laps >= 50, "loop {lp}: {laps} laps");
        assert!(matches!(game.targets.role(1), Some(Role::Walker { walk: Walk::Walking(_), .. })));
    }
}

/// A walker killed lets go of `FORWARD` before it comes back; back on its loop's start, it walks again.
#[test]
fn a_walker_killed_lets_go_before_its_respawn() {
    let (spawn, _) = SPAWNS[6];
    let mut game = Game::new(&[Some((spawn, 0.0))], 3);
    game.run(10_000);
    assert_eq!(game.body(1).keys, key::FORWARD);
    game.kill(1);
    let killed = game.clock;
    while game.body(1).respawn_at.is_some() {
        game.step();
    }
    assert_eq!(game.respawn_keys, [0], "it came back holding nothing");
    let released = game
        .sent
        .iter()
        .find(|(at, input)| *at >= killed && input.keys == Keys::Stand)
        .expect("keys 0 sent");
    assert!(released.1.time < killed + RESPAWN_MS, "{released:?}");
    game.run(3_000);
    assert!(game.targets.role(1).is_some());
}

/// A second target nearest to a loop that has its walker stands where it is.
#[test]
fn a_second_target_on_a_walked_loop_stands() {
    let (start, _) = SPAWNS[6];
    // Place 1 walks loop A; place 2, dead at first, comes back 2 s on at loop A's start, which place 1 has left.
    let mut game = Game::new(&[Some((start, 0.0)), None], 5);
    game.run(2_000);
    game.body_mut(2).respawn_at = None;
    let clock = game.clock;
    let body = game.body_mut(2);
    (body.alive, body.feet, body.yaw, body.life) = (true, start, 0.0, clock);
    game.run(20_000);
    assert!(matches!(game.targets.role(1), Some(Role::Walker { lp: 0, walk: Walk::Walking(_) })));
    assert_eq!(game.targets.role(2), Some(Role::Spare { lp: 0 }));
    assert!(game.sent.iter().all(|(_, input)| input.place != 2), "the spare holds nothing and never turns");
    assert!(distance(flat(game.body(2).feet), flat(start)) < 1e-3);
}

/// A walker the worlds show not moving stops, and stands until its death; back alive, it walks.
#[test]
fn a_blocked_walker_stops() {
    let (start, _) = SPAWNS[1];
    let mut game = Game::new(&[Some((start, 0.0))], 9);
    game.body_mut(1).stuck = true;
    game.run(10_000);
    assert!(matches!(game.targets.role(1), Some(Role::Walker { lp: 1, walk: Walk::Blocked })));
    assert_eq!(game.body(1).keys, 0);
    let stopped = game.sent.len();
    game.run(20_000);
    assert_eq!(game.sent.len(), stopped, "nothing more while blocked");
    game.body_mut(1).stuck = false;
    game.kill(1);
    game.run(RESPAWN_MS + 3_000);
    assert!(
        game.targets.role(1).is_some_and(|role| !matches!(role, Role::Walker { walk: Walk::Blocked, .. })),
        "a new life plays its station again: {:?}",
        game.targets.role(1)
    );
}

/// A world that does not show a walker lets its keys go at once.
#[test]
fn a_target_not_shown_lets_go() {
    let (start, _) = SPAWNS[6];
    let mut targets = RangeTargets::new(1, stations(), [false, true]);
    targets.entered(1);
    let alive = Shown::Alive(Body { feet: start, yaw: 0.0, speed: None, life: 100, health: 1.0, medkit: false });
    targets.world(1_000, &[Shown::Unseen, alive]);
    let walk = targets.due(1_000);
    assert_eq!(walk.last().map(|input| input.keys), Some(Keys::Walk));
    targets.world(1_200, &[Shown::Unseen]);
    let let_go = targets.due(1_200);
    assert_eq!(let_go.iter().map(|input| (input.keys, input.turn)).collect::<Vec<_>>(), [(Keys::Stand, None)]);
    assert!(let_go[0].time <= 1_300);
    assert!(targets.need_world());
}
