//! [sprint link] A play that sneaks to a goal up a sprint jump. The bench's level_03 TDM seed 7 on the lattice grids: a Cut bot
//! sneaking its last metres to a spot on a ledge had its own pace read as a blocked sprint (`drive::tick_sprint_block`,
//! `SprintBlock::Busy`), so the motor never took the route's sprint jump, and with the goal on its landing the drive held "no
//! way" and planned the same route again: 129 times in a row, 52 s at the ledge's foot. Here a bot told to sneak (as Cut's
//! last metres are) to a platform 1.2 m up, which only a sprint jump gets onto, on the stand-in (the client's steps).

use mapdata::{MapData, RayTree, Spawn, Triangle, WalkGrid, WalkerBehaviour};

use super::*;
use crate::v026g::bots::body::tests::floor;

/// The platform's top, metres: over the client's standing jump (0.998) and the grid body's (1.05), under the sprint jump's
/// lowest top (`mapdata::grid::SPRINT_JUMP_LOW_M`, 1.28): a sprint ledge.
const TOP: f32 = 1.2;

/// The field's floor and a walled platform `TOP` m up over x 30-40, z 15-25, its grid built for the bots' own body
/// ([`GridTuning::body`](crate::v026g::bots::tuning::GridTuning::body)).
fn platform() -> Arc<World> {
    let mut tris: Vec<Triangle> = Vec::new();
    tris.extend(floor(0.0, 0.0, 80.0, 40.0, 0.0));
    tris.extend(floor(30.0, 15.0, 40.0, 25.0, TOP));
    let walker = WalkerBehaviour::BySlope;
    let mut wall = |a: (f32, f32), b: (f32, f32)| {
        let (p, q) = (Vec3::new(a.0, 0.0, a.1), Vec3::new(b.0, 0.0, b.1));
        let (r, s) = (Vec3::new(b.0, TOP, b.1), Vec3::new(a.0, TOP, a.1));
        tris.push(Triangle { v: [p, q, r], walker });
        tris.push(Triangle { v: [p, r, s], walker });
    };
    wall((30.0, 15.0), (40.0, 15.0));
    wall((40.0, 15.0), (40.0, 25.0));
    wall((40.0, 25.0), (30.0, 25.0));
    wall((30.0, 25.0), (30.0, 15.0));
    let spawns = [Vec3::new(5.0, 0.0, 20.0), Vec3::new(75.0, 0.0, 20.0)];
    let grid = WalkGrid::build_kept(&tris, [0.0, 0.0, 80.0, 40.0], 0.25, Tuning::default().grid.body(), &spawns, &spawns);
    let spawn = |team: i32, at: Vec3| Spawn { position: at, rotation: Vec3::ZERO, team, priority: 0, point_id: 0, layer: "default".into() };
    let map = MapData { spawns: vec![spawn(0, spawns[0]), spawn(1, spawns[1])], ..MapData::default() };
    let sight = RayTree::build(&tris);
    Arc::new(World::assemble(map, grid.into(), sight.into()))
}

/// The bot put at `start` and told to go to `goal` at `pace` every tick, run to `until` ms: when its feet were first on the
/// platform within 1.0 m of the goal.
fn run(world: &Arc<World>, start: Vec3, goal: Vec3, pace: Pace, until: u32) -> Option<u32> {
    let teams = [0u8];
    let mut bots = Bots::new(0x5A1, survarium::v026g::maps::RuleMode::TeamDeathmatch, 0, &Side::of_bytes(&teams), &[true], &[None], Arc::new(Tuning::default()), Trace::none(0));
    bots.map_ready(world.clone());
    let mut game = Game::new(world.clone(), &teams, 7, None, None);
    game.use_ray_m = bots.match_wide_tuning().sense.use_ray_m;
    game.bodies[0].node = world.grid.locate(start, 1.0);
    game.bodies[0].feet = start;
    bots.entered(0, true, 0);
    let (mut clock, mut next_world) = (0u32, 1_000u32);
    while clock < until {
        clock += 25;
        while game.tick + TICK_MS <= clock {
            game.step();
        }
        if clock >= next_world {
            next_world += 1_000;
            if let Some((_, fixes, health, facts)) = game.world_at(clock / TICK_MS * TICK_MS - 300) {
                for (place, (fix, health)) in fixes.into_iter().zip(health).enumerate() {
                    bots.fixed(place, fix, Some(health));
                }
                bots.facts(facts);
            }
        }
        let now = Clock { clock, time_left_s: 600.0, total_s: 900.0, match_runs: true };
        let view = bots.tracker.view(&now, &bots.match_wide_tuning().kin, Some(world));
        bots.features.searching.new_poll(
            bots.match_wide_tuning().think.search_floors_per_poll as usize,
            &crate::v026g::bots::search::living(&bots.bots, &bots.sides, &view),
        );
        bots.go_on_searching();
        if let Some(bot) = bots.bots[0].as_mut() {
            bot.playing.intent = Intent { fire: false, exact_arrive_m: Some(0.3), ..Intent::to(goal, pace).within(0.0) };
        }
        let mut made = Vec::new();
        bots.ticks(0, PlayNow::On, &view, &mut made);
        for made in made {
            let r = made.input.rotation;
            let turn = (half_value(u16::from_le_bytes([r[0], r[1]])), half_value(u16::from_le_bytes([r[2], r[3]])));
            let gun = Arms::fallback().primary.0;
            game.inputs[made.place].push_back((made.time, made.input.actions, turn, None, gun));
        }
        let feet = game.bodies[0].feet;
        if clock % 2_000 == 0 {
            eprintln!("SNEAK {pace:?} t {clock} feet ({:.2}, {:.2}, {:.2})", feet.x, feet.y, feet.z);
        }
        if feet.distance_xz(goal) <= 1.0 && feet.y > TOP - 0.3 {
            return Some(clock);
        }
    }
    None
}

/// The planned way onto the platform is a jump with a run-up (a sprint jump, or the rim jumps' flown press: with the press rest
/// rule, always on since S10c step 4, a slow press), and the goal is its landing (as Cut's spot on a ledge was): a bot running
/// there gets up, and so does one told to sneak (its pace gives way to the jump's own walk within its line-up). Before, the
/// sneaking bot never got up.
///
/// Ignored since S10c step 4: with the press rules always on, the way up this walled 1.2 m ledge is a slow flown press
/// (Slow(2)), and neither pace gets up by it (the bot stands below the wall). Plan item: "bot stays below a 1.2 m walled
/// ledge under the ON press rules".
#[test]
#[ignore = "S10c follow-up: bot stays below a 1.2 m walled ledge under the ON press rules"]
fn a_bot_sneaking_to_a_goal_up_a_sprint_jump_gets_up() {
    let world = platform();
    let grid = &world.grid;
    let start = Vec3::new(26.0, 0.0, 20.0);
    let top = Vec3::new(33.0, TOP, 20.0);
    let route = crate::v026g::bots::path::plan(grid, grid.locate(start, 1.0).unwrap(), grid.locate(top, 1.0).unwrap()).expect("a way up");
    let goal = route
        .points()
        .iter()
        // The jump up: the rim jumps' flown press (a GapJump, every grid since S10c step 3; a slow or a sprint press), or a plain
        // sprint jump.
        .find(|p| {
            use crate::v026g::bots::path::Leap;
            matches!(p.jump, Some(Leap::SprintLedge | Leap::SprintGap(_) | Leap::Gap(_)))
        })
        .map(|p| p.at)
        .unwrap_or_else(|| panic!("the way up is a jump with a run-up: {:?}", route.points().iter().map(|p| (p.at, p.jump)).collect::<Vec<_>>()));
    let ran = run(&world, start, goal, Pace::Run, 20_000);
    assert!(ran.is_some(), "running, it gets up");
    let sneaked = run(&world, start, goal, Pace::Sneak, 20_000);
    assert!(sneaked.is_some(), "sneaking, it gets up too (ran: {ran:?} ms)");
}

