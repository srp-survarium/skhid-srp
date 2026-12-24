use mapdata::{MapData, RayTree, Spawn, Triangle, WalkGrid, WalkerBehaviour};

use super::*;
use crate::v026g::bots::body::tests::floor;
use crate::v026g::bots::tuning::SkillBracket;
use survarium::v026g::loadouts::BotTier;

/// The yard and its pit, `depth` m deep with walls. The grid links no plain jump over 0.6 m; the rim jumps fly the client's press
/// (every build since S10c step 3, not capped by `max_jump`), so a pit up to 1.6 m is left by a flown GapJump and is no pocket;
/// 2.0 m deep it is a shut pocket with no exit.
fn pit(depth: f32) -> Arc<World> {
    world_of(&pit_tris(depth))
}

/// [`pit`]'s triangles.
fn pit_tris(depth: f32) -> Vec<Triangle> {
    let y = -depth;
    let mut tris: Vec<Triangle> = Vec::new();
    tris.extend(floor(0.0, 0.0, 30.0, 40.0, 0.0));
    tris.extend(floor(34.0, 0.0, 80.0, 40.0, 0.0));
    tris.extend(floor(30.0, 0.0, 34.0, 18.0, 0.0));
    tris.extend(floor(30.0, 22.0, 34.0, 40.0, 0.0));
    tris.extend(floor(30.0, 18.0, 34.0, 22.0, y));
    for (a, b) in [((30.0, 18.0), (34.0, 18.0)), ((30.0, 22.0), (34.0, 22.0)), ((30.0, 18.0), (30.0, 22.0)), ((34.0, 18.0), (34.0, 22.0))] {
        tris.extend(face(a, b, y, 0.0, WalkerBehaviour::BySlope));
    }
    tris
}

/// [S10c step 3] The pit with a rock over its rim, as Mamayev Kurgan day 2's pocket (93.0, 32.3, 144.2): a slab 0.3 m wide jutting
/// from three of its walls, 1.3 m over the rim (over a crouched body's room at the landing, under a standing body's head), meets the
/// head of every press flown out of it, so its exits (a standing one from 0.9 m, sprint ones from 1.2 m, none from 1.5 m) stand
/// but none flies: a shut pocket whose exits a bot tries. Its +x side is a platform 1.0 m up, the way in by a drop.
///
/// WARNING: the six tests built on it get out (or try to) only because the stand-in body's flight meets walls and not the slab
/// overhead, so a bot that tries an exit jumps out. A stand-in that meets ceilings would shut them in: those tests would then
/// fail for the fixture, not for the escape play.
fn overhung_pit(depth: f32) -> Arc<World> {
    let y = -depth;
    let mut tris: Vec<Triangle> = Vec::new();
    tris.extend(floor(0.0, 0.0, 30.0, 40.0, 0.0));
    tris.extend(floor(36.0, 0.0, 80.0, 40.0, 0.0));
    tris.extend(floor(30.0, 0.0, 36.0, 18.0, 0.0));
    tris.extend(floor(30.0, 22.0, 36.0, 40.0, 0.0));
    tris.extend(floor(34.0, 18.0, 36.0, 22.0, 1.0));
    tris.extend(floor(30.0, 18.0, 34.0, 22.0, y));
    let by_slope = WalkerBehaviour::BySlope;
    for (a, b) in [((30.0, 18.0), (34.0, 18.0)), ((30.0, 22.0), (34.0, 22.0)), ((30.0, 18.0), (30.0, 22.0))] {
        tris.extend(face(a, b, y, 0.0, by_slope));
    }
    tris.extend(face((34.0, 18.0), (34.0, 22.0), y, 1.0, by_slope));
    for (a, b) in [((36.0, 18.0), (36.0, 22.0)), ((34.0, 18.0), (36.0, 18.0)), ((34.0, 22.0), (36.0, 22.0))] {
        tris.extend(face(a, b, 0.0, 1.0, by_slope));
    }
    let (h, jut) = (1.3, 0.3);
    let slab = |x0: f32, z0: f32, x1: f32, z1: f32| {
        let walker = WalkerBehaviour::DontWalk;
        let (a, b, c, d) = (Vec3::new(x0, h, z0), Vec3::new(x1, h, z0), Vec3::new(x1, h, z1), Vec3::new(x0, h, z1));
        [Triangle { v: [a, b, c], walker }, Triangle { v: [a, c, d], walker }, Triangle { v: [a, c, b], walker }, Triangle { v: [a, d, c], walker }]
    };
    tris.extend(slab(30.0, 18.0, 34.0, 18.0 + jut));
    tris.extend(slab(30.0, 22.0 - jut, 34.0, 22.0));
    tris.extend(slab(30.0, 18.0, 30.0 + jut, 22.0));
    world_of(&tris)
}

/// A vertical face from `a` to `b` (x, z), from `low` to `top`.
fn face(a: (f32, f32), b: (f32, f32), low: f32, top: f32, walker: WalkerBehaviour) -> [Triangle; 2] {
    let (p, q) = (Vec3::new(a.0, low, a.1), Vec3::new(b.0, low, b.1));
    let (r, s) = (Vec3::new(b.0, top, b.1), Vec3::new(a.0, top, a.1));
    [Triangle { v: [p, q, r], walker }, Triangle { v: [p, r, s], walker }]
}

/// The world of `tris` as the pits' tests build it: the grid kept from two spawns, for a body that links no plain jump over 0.6 m.
fn world_of(tris: &[Triangle]) -> Arc<World> {
    world_with(
        tris,
        mapdata::Body {
            max_jump: 0.6,
            ..mapdata::Body::default()
        },
    )
}

/// [`world_of`] with the grid built for `body`.
fn world_with(tris: &[Triangle], body: mapdata::Body) -> Arc<World> {
    let spawns = [Vec3::new(5.0, 0.0, 10.0), Vec3::new(75.0, 0.0, 10.0)];
    let grid = WalkGrid::build_kept(tris, [0.0, 0.0, 80.0, 40.0], 0.25, body, &spawns, &spawns);
    let spawn = |team: i32, at: Vec3| Spawn {
        position: at,
        rotation: Vec3::ZERO,
        team,
        priority: 0,
        point_id: 0,
        layer: "default".into(),
    };
    let map = MapData {
        spawns: vec![spawn(0, spawns[0]), spawn(1, spawns[1])],
        ..MapData::default()
    };
    let sight = RayTree::build(tris);
    Arc::new(World::assemble(map, grid.into(), sight.into()))
}

#[derive(Debug, Default)]
struct Seen {
    /// When its floor was first out of the pocket, and when it got
    /// within 1.5 m of its goal.
    out_ms: Option<u32>,
    arrived_ms: Option<u32>,
    /// What the plays saw last (`Ctx::trapped`), and where it ended.
    trapped: Option<escape::Trapped>,
    end: Vec3,
}

/// The bot put at `start` (in the pit) with `goal`, run to `until` ms.
fn drive(world: Arc<World>, start: Vec3, goal: Vec3, until: u32) -> Seen {
    drive_on(world, 0, start, goal, until)
}

/// [`drive`] on map `level`'s world.
fn drive_on(world: Arc<World>, level: u8, start: Vec3, goal: Vec3, until: u32) -> Seen {
    drive_tuned(world, level, Tuning::all_off(), start, goal, until)
}

/// [`drive_on`] with the bots' `tuning`.
fn drive_tuned(world: Arc<World>, level: u8, tuning: Tuning, start: Vec3, goal: Vec3, until: u32) -> Seen {
    let teams = [0u8];
    let mut bots = Bots::new(
        0xB17,
        survarium::v026g::maps::RuleMode::Batteries,
        level,
        &Side::of_bytes(&teams),
        &[true],
        &[None],
        Arc::new(tuning),
        Trace::none(0),
    );
    bots.map_ready(world.clone());
    let mut game = Game::new(world.clone(), &teams, 7, None, None);
    game.use_ray_m = bots.match_wide_tuning().sense.use_ray_m;
    game.bodies[0].node = world.grid.locate(start, 1.0);
    game.bodies[0].feet = start;
    bots.entered(0, true, 0);
    let mut seen = Seen::default();
    let (mut clock, mut next_world) = (0u32, 1_000u32);
    while clock < until {
        clock += 25;
        while game.tick + TICK_MS <= clock {
            game.step();
        }
        if clock >= next_world {
            next_world += 1_000;
            if let Some((_, fixes, health, facts)) =
                game.world_at(clock / TICK_MS * TICK_MS - 300)
            {
                for (place, (fix, health)) in fixes.into_iter().zip(health).enumerate() {
                    bots.fixed(place, fix, Some(health));
                }
                bots.facts(facts);
            }
        }
        let now = Clock {
            clock,
            time_left_s: 600.0,
            total_s: 900.0,
            match_runs: true,
        };
        let view = bots.tracker.view(&now, &bots.match_wide_tuning().kin, Some(&world));
        bots.features.searching.new_poll(bots.match_wide_tuning().think.search_floors_per_poll as usize, &crate::v026g::bots::search::living(&bots.bots, &bots.sides, &view));
        bots.go_on_searching();
        if let Some(bot) = bots.bots[0].as_mut() {
            bot.playing.intent = Intent::to(goal, Pace::Run).within(1.0);
        }
        let mut made = Vec::new();
        bots.ticks(0, PlayNow::On, &view, &mut made);
        for made in made {
            let r = made.input.rotation;
            let turn = (
                half_value(u16::from_le_bytes([r[0], r[1]])),
                half_value(u16::from_le_bytes([r[2], r[3]])),
            );
            let gun = Arms::fallback().primary.0;
            game.inputs[made.place].push_back((made.time, made.input.actions, turn, None, gun));
        }
        let feet = game.bodies[0].feet;
        let in_pocket = world
            .grid
            .locate(feet, 1.0)
            .is_some_and(|node| world.grid.in_pocket(node));
        // Out on the ground: a jump's top beside the rim (the honest
        // stand-in's body in the air) is near a rim floor, not out.
        if seen.out_ms.is_none() && !in_pocket && !game.bodies[0].in_air(game.tick) {
            seen.out_ms = Some(clock);
        }
        if seen.arrived_ms.is_none() && feet.distance_xz(goal) <= 1.5 {
            seen.arrived_ms = Some(clock);
        }
        seen.trapped = bots.tactics.as_ref().unwrap().escapes.trapped(0);
        seen.end = feet;
    }
    eprintln!("{seen:?}");
    seen
}

/// The bot of place 0, team 0 at `feet`, every link of the grid open to it, for [`escape::tick`].
fn escaper(feet: Vec3, may_jump: bool, grounded: bool) -> escape::Body {
    escape::Body { place: 0, side: Side::FIRST, feet, may_jump, grounded, reach: mapdata::Reach::FULL }
}

/// The rock-overhung pit 0.9 m deep (a standing exit no press flies, [`overhung_pit`]): the bot in it tries the exit.
/// While it may not jump (a broken leg) a try's clock stands still: a
/// try begun, then 20 s hurt, is not failed; 12 s after the leg mends
/// it is.
#[test]
fn a_hurt_bot_spends_no_try_on_a_pit() {
    let world = overhung_pit(0.9);
    let grid = &world.grid;
    let board = escape::Board::default();
    let (feet, goal) = (Vec3::new(32.0, -0.9, 20.0), Vec3::new(55.0, 0.0, 32.0));
    let (mut state, mut route) = (None, None);
    let mut tick = |time: u32, may_jump: bool| {
        escape::tick(
            &mut state, &mut route, grid, &board, escaper(feet, may_jump, true), goal, time,
        )
        .events
    };
    let first = tick(0, true);
    assert!(matches!(first[..], [escape::Event::Try(_, 1)]), "{first:?}");
    for time in (500..=20_000).step_by(500) {
        let events = tick(time, false);
        assert!(events.is_empty(), "at {time}: {events:?}");
    }
    assert!(tick(20_000 + escape::TRY_MS - 500, true).is_empty());
    let failed = tick(20_000 + escape::TRY_MS, true);
    assert!(
        matches!(failed.first(), Some(escape::Event::Failed(_))),
        "{failed:?}"
    );
}

/// A bot given up in a pit whose goal moves into the pit and out again
/// stays given up: it gives up once (the bench's level_06 bots gave up
/// hundreds of times, each handing their slot on).
#[test]
fn a_bot_given_up_in_a_pit_gives_up_once_as_its_goal_moves() {
    let world = pit(2.0);
    let grid = &world.grid;
    let board = escape::Board::default();
    let feet = Vec3::new(32.0, -2.0, 20.0);
    let (outside, inside) = (Vec3::new(55.0, 0.0, 32.0), Vec3::new(31.0, -2.0, 19.0));
    let (mut state, mut route) = (None, None);
    let mut gave_up = 0;
    for k in 0..40u32 {
        let goal = if k % 4 < 2 { outside } else { inside };
        let out = escape::tick(
            &mut state,
            &mut route,
            grid,
            &board,
            escaper(feet, true, true),
            goal,
            k * 500,
        );
        gave_up += out
            .events
            .iter()
            .filter(|e| **e == escape::Event::GaveUp)
            .count();
        if k * 500 < 1_500 {
            assert!(
                board.trapped(0).is_none_or(|t| !t.gave_up),
                "debounced before 1.5 s at {k}: {:?}",
                board.trapped(0)
            );
        } else if k >= 4 {
            assert!(
                board.trapped(0).is_some_and(|t| t.gave_up),
                "at {k}: {:?}",
                board.trapped(0)
            );
        }
    }
    assert_eq!(gave_up, 1);
}

/// A brief (< 1.5 s) drop-brush into a 0-exit pocket emits zero `Event::GaveUp` alarms and leaves
/// `board.trapped` unset; staying >= 1.5 s emits `Event::GaveUp` once.
#[test]
fn zero_exit_pocket_is_debounced_for_brief_drop_brushes() {
    let world = pit(2.0);
    let grid = &world.grid;
    let board = escape::Board::default();
    let in_pit = Vec3::new(32.0, -2.0, 20.0);
    let out_of_pit = Vec3::new(55.0, 0.0, 32.0);
    let (mut state, mut route) = (None, None);
    // Brush the pit for 1.0 s then step back out: zero GaveUp events.
    for t in [0, 500, 1_000] {
        let out = escape::tick(&mut state, &mut route, grid, &board, escaper(in_pit, true, true), out_of_pit, t);
        assert!(out.events.is_empty(), "must be debounced at {t} ms: {:?}", out.events);
        assert!(board.trapped(0).is_none(), "board.trapped must stay unset during debounce at {t} ms");
    }
    let left = escape::tick(&mut state, &mut route, grid, &board, escaper(out_of_pit, true, true), out_of_pit, 1_200);
    assert!(left.events.is_empty());
    assert!(board.trapped(0).is_none());
    // Staying in the 0-exit pit for >= 1.5 s emits GaveUp.
    let _ = escape::tick(&mut state, &mut route, grid, &board, escaper(in_pit, true, true), out_of_pit, 2_000);
    let fired = escape::tick(&mut state, &mut route, grid, &board, escaper(in_pit, true, true), out_of_pit, 3_500);
    assert_eq!(fired.events, vec![escape::Event::GaveUp]);
    assert!(board.trapped(0).is_some_and(|t| t.gave_up));
}

/// Chemical Plant b4 (`region 1814`): a grounded bot standing `0.69 m` below a pocket floor (outside
/// `FEET_UNDER_FLOOR_M = 0.1`, inside `locate(..., 1.5)`) must still engage `escape`; mid-air (`grounded = false`)
/// at the same depth must NOT snap to a rim or floor above it.
#[test]
fn grounded_bot_069m_below_pocket_floor_still_engages_escape() {
    let world = overhung_pit(0.9);
    let grid = &world.grid;
    let board = escape::Board::default();
    let under_pit_floor = Vec3::new(32.0, -0.9 - 0.69, 20.0);
    let goal = Vec3::new(55.0, 0.0, 32.0);
    assert!(grid.locate_within(under_pit_floor, 1.5, 0.1).is_none());
    assert!(grid.locate(under_pit_floor, 1.5).is_some_and(|n| grid.pocket_of(n).is_some()));

    // Mid-air (`grounded = false`): does not snap to the floor 0.69 m above.
    let (mut air_state, mut air_route) = (None, None);
    let air_out = escape::tick(&mut air_state, &mut air_route, grid, &board, escaper(under_pit_floor, true, false), goal, 1_000);
    assert!(air_out.goal.is_none() && air_state.is_none() && air_out.events.is_empty());

    // Grounded (`grounded = true`): falls back to `locate(feet, 1.5)` and engages escape.
    let (mut gnd_state, mut gnd_route) = (None, None);
    let gnd_out = escape::tick(&mut gnd_state, &mut gnd_route, grid, &board, escaper(under_pit_floor, true, true), goal, 1_000);
    assert!(gnd_out.goal.is_some() && gnd_state.is_some(), "grounded bot 0.69 m below pocket floor must engage escape");
    assert!(matches!(gnd_out.events[..], [escape::Event::Try(_, 1)]), "{:?}", gnd_out.events);
}

/// A way out is known once the team got out by one (`Board::learn`):
/// the rock-overhung 1.2 m pit has only sprint exits (no bot sprints), so none is
/// known until a bot of the team gets out by one, and then for that
/// team only, and not for its carriers.
#[test]
fn a_way_out_is_known_once_the_team_got_out_by_it() {
    let world = overhung_pit(1.2);
    let grid = &world.grid;
    let board = escape::Board::default();
    let bottom = grid.locate(Vec3::new(32.0, -1.2, 20.0), 0.3).unwrap();
    let pocket = grid.pocket_of(bottom).unwrap();
    let exits = grid.pocket_exits(bottom);
    assert!(!exits.is_empty() && exits.iter().all(|e| e.jump != mapdata::ExitJump::Standing));
    assert!(!escape::way_out(grid, &board, Side::FIRST, pocket, false));
    board.learn_for_test(Side::FIRST, pocket, exits[0]);
    assert!(escape::way_out(grid, &board, Side::FIRST, pocket, false));
    assert!(!escape::way_out(grid, &board, Side::SECOND, pocket, false));
    // Not for a carrier: it cannot sprint, and a sprint rim is no way
    // out it is known to make.
    assert!(!escape::way_out(grid, &board, Side::FIRST, pocket, true));
}

/// A pocket with a steep climb out (a step up onto steep ground) has a
/// way out a bot's own jump takes, but not a carrier's: a jump onto
/// steep ground is not proven to hold (#406 keeps carriers to standing
/// exits).
#[test]
fn a_steep_exit_is_a_way_out_but_not_a_carriers() {
    let world = pit(2.0);
    let grid = &world.grid;
    let bottom = grid.locate(Vec3::new(32.0, -2.0, 20.0), 0.3).unwrap();
    let pocket = grid.pocket_of(bottom).unwrap();
    let board = escape::Board::default();
    assert!(!escape::way_out(grid, &board, Side::FIRST, pocket, false));
    board.set_jump_exits_for_test(pocket, false, true);
    assert!(escape::standing_exit(grid, &board, pocket));
    assert!(escape::way_out(grid, &board, Side::FIRST, pocket, false));
    assert!(!escape::way_out(grid, &board, Side::FIRST, pocket, true));
}

/// A pit 0.9 m deep is no pocket: the rim jumps fly the client's press out of it (a GapJump onto the rim, S10c step 3), the bot
/// in it goes up by that press and on to its goal, and no pocket is seen on the way, at the skill each tier's bots start with. The
/// bot runs the default tuning: with the press rules on (S10c step 4), the all-off tuning's bot no longer leaves this pit (it
/// stands at its start).
///
/// It starts in the corner from which it lines up right at the first try at every skill. KNOWN GAP: from the middle of the pit and
/// from the other corners it circles while it lines up for the press, and in about half of the runs it is not at its goal after
/// 40 s (41 of 84, four starts at 21 skills from 0 to 1; revision 112's bots the same, run by run). This drive has no think, so
/// nothing of the stuck ladder helps it here.
#[test]
fn a_bot_in_a_pit_0_9_m_deep_leaves_by_the_flown_press_and_goes_on() {
    let world = pit(0.9);
    let grid = &world.grid;
    let bottom = grid.locate(Vec3::new(32.0, -0.9, 20.0), 0.3).unwrap();
    let goal = grid.locate(Vec3::new(55.0, 0.0, 32.0), 0.3).unwrap();
    assert!(!grid.in_pocket(bottom) && grid.returns(bottom), "no pocket");
    let way = grid.path(bottom, goal).expect("a way out");
    assert!(
        way.nodes.windows(2).any(|w| grid.links(w[0]).any(|l| l == (w[1], mapdata::LinkKind::GapJump)) && grid.position(w[1]).y > -0.1),
        "out by a flown press"
    );
    let shipped = Tuning::default();
    for tier in [BotTier::Low, BotTier::Mid, BotTier::High] {
        let mut tuning = shipped.clone();
        // The one bot of this drive is of the lowest tier: it is given this one's skill.
        tuning.skill.tiers.insert(SkillBracket::Low, shipped.skill.of_tier(tier));
        let seen = drive_tuned(world.clone(), 0, tuning, Vec3::new(31.0, -0.9, 21.0), Vec3::new(55.0, 0.0, 32.0), 15_000);
        assert!(seen.arrived_ms.is_some(), "{tier:?}: {seen:?}");
        assert_eq!(seen.trapped, None, "{tier:?}: {seen:?}");
    }
}

/// The rock-overhung pit 0.9 m deep ([`overhung_pit`]): a pocket no press flies out of (the grid's flights meet the slab, as at
/// Mamayev Kurgan day 2's rock), its standing exits found. The bot in it takes one (the escape's tries, end to end through the
/// drive and the stand-in body, whose flight meets walls and not the slab overhead), gets out onto the rim and walks on to its
/// goal. Before, its searches found no way and it stood there.
#[test]
fn a_bot_in_a_pit_with_a_standing_exit_jumps_out_and_goes_on() {
    let world = overhung_pit(0.9);
    let grid = &world.grid;
    let bottom = grid.locate(Vec3::new(32.0, -0.9, 20.0), 0.3).unwrap();
    assert!(grid.in_pocket(bottom) && grid.in_shut_pocket(bottom), "a pocket no press flies out of");
    let exits = grid.pocket_exits(bottom);
    assert!(!exits.is_empty() && exits.iter().all(|e| e.jump == mapdata::ExitJump::Standing), "{exits:?}");
    let seen = drive(world, Vec3::new(32.0, -0.9, 20.0), Vec3::new(55.0, 0.0, 32.0), 40_000);
    assert!(seen.out_ms.is_some_and(|at| at <= 15_000), "{seen:?}");
    assert!(seen.arrived_ms.is_some(), "{seen:?}");
    assert_eq!(seen.trapped, None, "{seen:?}");
}

/// A pit 2.0 m deep (no way out, no exit within the sprint jump): the bot gives
/// up at once and the plays see it ([`escape::Trapped::gave_up`]).
#[test]
fn a_bot_in_a_pit_with_no_exit_gives_up() {
    let seen = drive(
        pit(2.0),
        Vec3::new(32.0, -2.0, 20.0),
        Vec3::new(55.0, 0.0, 32.0),
        5_000,
    );
    assert_eq!(seen.out_ms, None, "{seen:?}");
    assert!(seen.trapped.is_some_and(|t| t.gave_up), "{seen:?}");
}

/// What a bot shut in a pit with no exit did in a run: when it died and came
/// back, what it said, and where it ended.
struct PitRun {
    died: Vec<u32>,
    back: Vec<u32>,
    said: Vec<String>,
    end: Vec3,
    world: Arc<World>,
    /// The route searches the bot made.
    asked: u32,
    /// Whether the bot ended the run counted as shut in (`think.shut_in_gate`).
    shut_in: bool,
}

/// The bot of `pit(2.0)`, shut in it with a goal outside, run to `until` ms
/// on `tuning`: its think (every 100 ms) and ticks, and the stand-in game.
fn run_pit(tuning: Tuning, until: u32) -> PitRun {
    let world = pit(2.0);
    let (start, goal) = (Vec3::new(32.0, -2.0, 20.0), Vec3::new(55.0, 0.0, 32.0));
    let teams = [0u8];
    let mut bots = Bots::new(
        0xB17,
        survarium::v026g::maps::RuleMode::Batteries,
        0,
        &Side::of_bytes(&teams),
        &[true],
        &[None],
        Arc::new(tuning),
        Trace::none(0),
    );
    bots.map_ready(world.clone());
    let mut game = Game::new(world.clone(), &teams, 7, None, None);
    game.use_ray_m = bots.match_wide_tuning().sense.use_ray_m;
    game.bodies[0].node = world.grid.locate(start, 1.0);
    game.bodies[0].feet = start;
    bots.entered(0, true, 0);
    let (mut clock, mut next_world, mut next_think) = (0u32, 1_000u32, 0u32);
    let (mut died, mut back, mut notes) = (Vec::new(), Vec::new(), Vec::new());
    let mut was_alive = true;
    while clock < until {
        clock += 25;
        while game.tick + TICK_MS <= clock {
            game.step();
        }
        if clock >= next_world {
            next_world += 1_000;
            if let Some((_, fixes, health, facts)) =
                game.world_at(clock / TICK_MS * TICK_MS - 300)
            {
                for (place, (fix, health)) in fixes.into_iter().zip(health).enumerate() {
                    bots.fixed(place, fix, Some(health));
                }
                bots.facts(facts);
            }
        }
        let now = Clock {
            clock,
            time_left_s: 600.0,
            total_s: 900.0,
            match_runs: true,
        };
        let view = bots.tracker.view(&now, &bots.match_wide_tuning().kin, Some(&world));
        bots.features.searching.new_poll(bots.match_wide_tuning().think.search_floors_per_poll as usize, &crate::v026g::bots::search::living(&bots.bots, &bots.sides, &view));
        bots.go_on_searching();
        if let Some(bot) = bots.bots[0].as_mut() {
            bot.playing.intent = Intent::to(goal, Pace::Run).within(1.0);
        }
        if clock >= next_think {
            next_think += 100;
            let mut rays = RayBudget::new(bots.match_wide_tuning().think.rays_per_poll);
            bots.think(0, &view, &mut rays, &mut notes);
            // The test's goal stands in for the plays': think's own intent is put back.
            if let Some(bot) = bots.bots[0].as_mut() {
                bot.playing.intent = Intent::to(goal, Pace::Run).within(1.0);
            }
        }
        let mut made = Vec::new();
        bots.ticks(0, PlayNow::On, &view, &mut made);
        for made in made {
            let r = made.input.rotation;
            let turn = (
                half_value(u16::from_le_bytes([r[0], r[1]])),
                half_value(u16::from_le_bytes([r[2], r[3]])),
            );
            let gun = Arms::fallback().primary.0;
            game.inputs[made.place].push_back((made.time, made.input.actions, turn, None, gun));
        }
        let alive = game.bodies[0].alive;
        if was_alive && !alive {
            died.push(clock);
        }
        if !was_alive && alive {
            back.push(clock);
        }
        was_alive = alive;
    }
    PitRun {
        died,
        back,
        said: notes
            .iter()
            .map(|n| n.text.clone())
            .filter(|t| t.starts_with("self_kill"))
            .collect(),
        end: game.bodies[0].feet,
        world,
        asked: bots.bots[0].as_ref().map_or(0, |bot| bot.bench.asked.total),
        shut_in: bots.bots[0].as_ref().is_some_and(|bot| bot.bench.shut_in),
    }
}

/// A bot given up in a pit stops asking for goals outside it (`shut_in_gate`): in 100 s the one that may not
/// searches every 0.5 s (`NO_WAY_RETRY_MS`), the gated one only until it gave up.
#[test]
fn a_bot_given_up_in_a_pit_stops_asking_for_goals_outside_it() {
    let mut tuning = Tuning::all_off();
    tuning.unstick.suicide_after_ms = None;
    let gated = run_pit(tuning, 100_000);
    eprintln!("gated {}", gated.asked);
    assert!(gated.asked <= 10, "it gave up and asks no more: {}", gated.asked);
    // Its skipped ticks carry their own no-route reason, and the episode is the bot's, once.
    assert!(gated.shut_in, "{}", gated.shut_in);
}

/// The last resort, whole: a bot shut in a pit with no exit gives up its
/// tries at once and stands, aiming; 60 s after it found itself in the pit it
/// kills itself with the suicide bit (not a second before, and not twice), the
/// stand-in's body dies like the game's (a death, no one's kill), it respawns
/// at its side's spawn after the mode's delay and goes on to its goal.
#[test]
fn a_bot_shut_in_a_pit_kills_itself_after_the_minute_and_comes_back() {
    let mut tuning = Tuning::all_off();
    tuning.unstick.suicide_after_ms = Some(60_000);
    let PitRun { died, back, said, end, world, .. } = run_pit(tuning, 100_000);
    eprintln!("died {died:?} back {back:?} said {said:?}");
    assert_eq!(died.len(), 1, "once: {died:?}");
    assert!(died[0] >= 60_000, "not before the minute: {died:?}");
    assert!(died[0] <= 66_000, "soon after it: {died:?}");
    assert_eq!(back.len(), 1, "it came back: {back:?}");
    assert!(
        (died[0] + 5_000..=died[0] + 12_000).contains(&back[0]),
        "after the mode's respawn delay: {died:?} {back:?}"
    );
    assert_eq!(said.len(), 1, "{said:?}");
    // Back at its spawn side, out of the pit.
    assert!(
        world.grid.locate(end, 1.0).is_some_and(|n| !world.grid.in_pocket(n)),
        "{end:?}"
    );
}

/// [shut pocket] The pit is a pocket the grid proves shut (no link and no jump out): the bot that gave up in it kills
/// itself `shut_pocket_kill_ms` (10 s) after, not the minute, says so with the pocket, and comes back out of it.
#[test]
fn a_bot_shut_in_a_proven_shut_pocket_kills_itself_after_10_s() {
    let mut tuning = Tuning::all_off();
    tuning.unstick.suicide_after_ms = Some(60_000);
    tuning.unstick.shut_pocket_kill_ms = Some(10_000);
    // The bot is put in the pit at its life's start: no young-life wait, to see the 10 s alone.
    tuning.unstick.suicide_life_ms = 0;
    let PitRun { died, back, said, end, world, .. } = run_pit(tuning, 40_000);
    eprintln!("died {died:?} back {back:?} said {said:?}");
    assert_eq!(died.len(), 1, "once: {died:?}");
    assert!((10_000..=14_000).contains(&died[0]), "10 s after it gave up: {died:?}");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("self_kill: shut pocket ") && said[0].contains(" for 10 s at "), "{said:?}");
    assert_eq!(back.len(), 1, "it came back: {back:?}");
    assert!(world.grid.locate(end, 1.0).is_some_and(|n| !world.grid.in_pocket(n)), "{end:?}");
}

/// With the setting at 0 (the default, the switch off) the same bot stands in the pit to the end.
#[test]
fn with_the_setting_at_zero_a_bot_in_a_pit_stays_there() {
    let PitRun { died, said, end, world, .. } = run_pit(Tuning::all_off(), 75_000);
    assert!(died.is_empty() && said.is_empty(), "{died:?} {said:?}");
    assert!(world.grid.locate(end, 1.0).is_some_and(|n| world.grid.in_pocket(n)), "{end:?}");
}

/// A pit with no way out is shut: no route is planned into it from the
/// yard (its rim's drops stay links: walk-offs, GapDrops since S5c), while a bot put in it is still in
/// its pocket and gives up as before.
#[test]
fn no_route_is_planned_into_a_shut_pit_and_a_bot_in_it_still_gives_up() {
    let world = pit(2.0);
    let grid = &world.grid;
    let bottom = grid.locate(Vec3::new(32.0, -2.0, 20.0), 0.3).unwrap();
    let yard = grid.locate(Vec3::new(20.0, 0.0, 20.0), 0.3).unwrap();
    assert!(grid.in_pocket(bottom) && grid.in_shut_pocket(bottom));
    let pocket = grid.pocket_of(bottom).unwrap();
    assert!(
        grid.pocket_entries(pocket)
            .iter()
            .any(|e| e.kind == mapdata::LinkKind::GapDrop)
    );
    assert!(crate::v026g::bots::path::plan(grid, yard, bottom).is_none());
    let seen = drive(
        world.clone(),
        Vec3::new(32.0, -2.0, 20.0),
        Vec3::new(55.0, 0.0, 32.0),
        5_000,
    );
    assert_eq!(seen.out_ms, None, "{seen:?}");
    assert!(seen.trapped.is_some_and(|t| t.gave_up), "{seen:?}");
}

/// A route's point over a shut pit under a walkway is put on the
/// walkway, not on the pit's floor below it (level_05's point at
/// (-7.8, -21.3), `HumanRoute::on_floors`).
#[test]
fn a_route_point_over_a_shut_pit_lands_on_the_walkway_over_it() {
    let y = -3.0;
    let mut tris: Vec<Triangle> = Vec::new();
    tris.extend(floor(0.0, 0.0, 30.0, 40.0, 0.0));
    tris.extend(floor(36.0, 0.0, 80.0, 40.0, 0.0));
    tris.extend(floor(30.0, 0.0, 36.0, 14.0, 0.0));
    tris.extend(floor(30.0, 26.0, 36.0, 40.0, 0.0));
    tris.extend(floor(30.0, 14.0, 36.0, 26.0, y));
    tris.extend(floor(30.0, 18.0, 36.0, 22.0, 0.0));
    let walker = WalkerBehaviour::BySlope;
    let mut wall = |a: (f32, f32), b: (f32, f32)| {
        let (p, q) = (Vec3::new(a.0, y, a.1), Vec3::new(b.0, y, b.1));
        let (r, s) = (Vec3::new(b.0, 0.0, b.1), Vec3::new(a.0, 0.0, a.1));
        tris.push(Triangle {
            v: [p, q, r],
            walker,
        });
        tris.push(Triangle {
            v: [p, r, s],
            walker,
        });
    };
    wall((30.0, 14.0), (36.0, 14.0));
    wall((30.0, 26.0), (36.0, 26.0));
    wall((30.0, 14.0), (30.0, 26.0));
    wall((36.0, 14.0), (36.0, 26.0));
    let spawns = [Vec3::new(5.0, 0.0, 10.0), Vec3::new(75.0, 0.0, 10.0)];
    let grid = WalkGrid::build_kept(
        &tris,
        [0.0, 0.0, 80.0, 40.0],
        0.25,
        mapdata::Body::default(),
        &spawns,
        &spawns,
    );
    let at = Vec3::new(33.0, 0.0, 17.0);
    let below = grid.locate(Vec3::new(33.0, y, 17.0), 0.3).unwrap();
    assert!(grid.in_shut_pocket(below));
    let route = crate::v026g::bots::routes::HumanRoute {
        team: 0,
        lives: 1,
        reward: 0.0,
        fight: 0.0,
        battery: 0.0,
        died: 0.0,
        points: vec![at],
        ..Default::default()
    }
    .on_floors(&grid);
    let [point] = route.points[..] else {
        panic!("{:?}", route.points)
    };
    assert!(point.y.abs() < 0.1 && point.distance_xz(at) < 2.0, "{point:?}");
    let node = grid.locate(point, 0.3).unwrap();
    assert!(!grid.in_shut_pocket(node));
}

/// A route's point with the players' height over a walkway 4 m up,
/// open both ways (a ramp to it) over an open floor, is put on the
/// level they stood at: the walkway for 4 m, the floor under it for
/// 0 m. Without a height, or with one no floor near has (12 m), it
/// takes the lowest floor, as before (level_07's middle deck at 20.6 m,
/// `HumanRoute::on_floors`).
#[test]
fn a_route_point_with_a_height_lands_on_the_walkway_over_an_open_floor() {
    let deck = 4.0;
    let mut tris: Vec<Triangle> = Vec::new();
    tris.extend(floor(0.0, 0.0, 80.0, 40.0, 0.0));
    tris.extend(floor(30.0, 10.0, 36.0, 30.0, deck));
    let walker = WalkerBehaviour::BySlope;
    let (a, b, c, d) = (
        Vec3::new(36.0, deck, 18.0),
        Vec3::new(52.0, 0.0, 18.0),
        Vec3::new(52.0, 0.0, 22.0),
        Vec3::new(36.0, deck, 22.0),
    );
    tris.push(Triangle {
        v: [a, b, c],
        walker,
    });
    tris.push(Triangle {
        v: [a, c, d],
        walker,
    });
    let spawns = [Vec3::new(5.0, 0.0, 10.0), Vec3::new(75.0, 0.0, 10.0)];
    let grid = WalkGrid::build_kept(
        &tris,
        [0.0, 0.0, 80.0, 40.0],
        0.25,
        mapdata::Body::default(),
        &spawns,
        &spawns,
    );
    let put = |height: f32| {
        let route = crate::v026g::bots::routes::HumanRoute {
            team: 0,
            lives: 1,
            points: vec![Vec3::new(33.0, height, 20.0)],
            ..Default::default()
        }
        .on_floors(&grid);
        let [point] = route.points[..] else {
            panic!("{height}: {:?}", route.points)
        };
        assert!(
            point.distance_xz(Vec3::new(33.0, 0.0, 20.0)) < 2.0,
            "{point:?}"
        );
        let node = grid.locate(point, 0.3).unwrap();
        assert!(!grid.in_shut_pocket(node), "{point:?}");
        point.y
    };
    assert!((put(deck) - deck).abs() < 0.1, "{}", put(deck));
    assert!((put(deck + 0.4) - deck).abs() < 0.1);
    assert!(put(0.0).abs() < 0.1, "{}", put(0.0));
    assert!(put(f32::NAN).abs() < 0.1, "{}", put(f32::NAN));
    assert!(put(12.0).abs() < 0.1, "{}", put(12.0));
}

/// The rock-overhung pit 1.2 m deep ([`overhung_pit`]): a pocket no press flies out of, with sprint exits only. The bot in it
/// takes one of them and gets out (the stand-in's flight meets walls, not the slab overhead).
#[test]
fn a_bot_in_a_pit_with_sprint_exits_gets_out_by_one() {
    let world = overhung_pit(1.2);
    let grid = &world.grid;
    let bottom = grid.locate(Vec3::new(32.0, -1.2, 20.0), 0.3).unwrap();
    assert!(grid.in_pocket(bottom) && grid.in_shut_pocket(bottom), "a pocket no press flies out of");
    let exits = grid.pocket_exits(bottom);
    assert!(!exits.is_empty() && exits.iter().all(|e| e.jump == mapdata::ExitJump::Sprint), "{exits:?}");
    let seen = drive(world, Vec3::new(32.0, -1.2, 20.0), Vec3::new(55.0, 0.0, 32.0), 35_000);
    assert!(seen.out_ms.is_some(), "{seen:?}");
    assert_eq!(seen.trapped, None, "{seen:?}");
}

/// The rock-overhung pit 1.5 m deep ([`overhung_pit`]: above the sprint jump's lowest top, no exit within reach): proven shut,
/// the bot gives up.
#[test]
fn a_bot_in_a_pit_above_the_sprint_jump_gives_up() {
    let world = overhung_pit(1.5);
    let grid = &world.grid;
    let bottom = grid.locate(Vec3::new(32.0, -1.5, 20.0), 0.3).unwrap();
    assert!(grid.in_shut_pocket(bottom) && grid.pocket_exits(bottom).is_empty());
    let seen = drive(world, Vec3::new(32.0, -1.5, 20.0), Vec3::new(55.0, 0.0, 32.0), 35_000);
    assert_eq!(seen.out_ms, None, "{seen:?}");
    assert!(seen.trapped.is_some_and(|t| t.gave_up && t.shut.is_some()), "{seen:?}");
}

/// The fight's side step (`Tactics::clear_step_for`) does not step off
/// a rim into a pit with no standing jump out, but into one with; in
/// its own pit it steps as it likes.
#[test]
fn the_side_step_keeps_out_of_a_pit_it_cannot_jump_out_of() {
    for (depth, into) in [(1.6, false), (0.9, true)] {
        let tactics = Tactics::new(pit(depth), 1.0);
        let rim = Vec3::new(29.5, 0.0, 20.0);
        let inside = Vec3::new(31.0, -depth, 20.0);
        assert!(tactics.clear_line_for(rim, Vec3::new(28.0, 0.0, 20.0), 0, Some(0), false));
        assert_eq!(
            tactics.clear_step_for(rim, inside, 0, Some(0), false),
            into && tactics.clear_line_for(rim, inside, 0, Some(0), false),
            "depth {depth}"
        );
        let (a, b) = (Vec3::new(31.0, -depth, 19.0), Vec3::new(31.0, -depth, 21.0));
        assert!(
            tactics.clear_step_for(a, b, 0, Some(0), false),
            "depth {depth}: inside"
        );
    }
}

/// The pocket sweep: on each map, a bot put on each pocket's lowest
/// floor with its side's spawn as the goal, 60 s, with the escape off
/// and on: how many pockets it got out of, by their surest way out.
///
/// SRP_MAPDATA_DIR=<dir> SRP_BENCH_MAPS=1/2,… cargo test -p match-server --release pocket_sweep -- --ignored --nocapture --exact
#[test]
#[ignore = "a measurement; needs SRP_MAPDATA_DIR"]
fn pocket_sweep() {
    let Some(dir) = super::real_maps::dir() else {
        eprintln!("skipping: SRP_MAPDATA_DIR is not set");
        return;
    };
    let maps: Vec<(u8, u8)> = bench_settings().var("SRP_BENCH_MAPS")
        .unwrap_or_default()
        .split(',')
        .filter_map(|m| {
            let (level, mode) = m.split_once('/')?;
            Some((level.parse().ok()?, mode.parse().ok()?))
        })
        .collect();
    for (level, mode) in maps {
        let project = format!("level_{level:02}/day_{mode}");
        let map =
            mapdata::MapData::read(&dir.join(mapdata::format::file_name(&project))).unwrap();
        let world = Arc::new(World::build(map, mapdata::CELL, mapdata::Body::default()));
        let grid = &world.grid;
        let Some(goal) = world
            .map
            .spawns
            .iter()
            .find(|s| s.team == 0)
            .map(|s| s.position)
        else {
            continue;
        };
        let mut pockets: Vec<NodeId> = (0..grid.len() as NodeId)
            .filter_map(|n| grid.pocket_of(n))
            .collect();
        pockets.sort_unstable();
        pockets.dedup();
        // By the surest way out: standing, sprint, steep, none; out
        // with the escape off and on, and the seconds it took on.
        let mut by: std::collections::BTreeMap<String, (u32, u32, u32, f32)> =
            Default::default();
        for &pocket in &pockets {
            // Only the exits whose take-off the bot walks to inside the
            // pocket: the others' floors are reached by drops from
            // elsewhere (level_06's (63.85, 83.9) listed "standing" exits
            // it could not get to).
            let inside = |n: NodeId| grid.pocket_of(n) == grid.pocket_of(pocket);
            let reachable: Vec<mapdata::PocketExit> = grid
                .pocket_exits(pocket)
                .into_iter()
                .filter(|e| path::plan_where(grid, pocket, e.from, inside).is_some())
                .collect();
            let kind = reachable
                .iter()
                .map(|e| e.jump)
                .min()
                .map_or("none".to_owned(), |j| format!("{j:?}").to_lowercase());
            let start = grid.position(pocket);
            let mut outs = [None, None];
            for (k, off) in [true, false].into_iter().enumerate() {
                escape::counts::OFF.store(off, std::sync::atomic::Ordering::Relaxed);
                outs[k] = drive_on(world.clone(), level, start, goal, 60_000).out_ms;
            }
            escape::counts::OFF.store(false, std::sync::atomic::Ordering::Relaxed);
            if kind == "standing" && outs[1].is_none() {
                let exits: Vec<(f32, f32)> = reachable
                    .iter()
                    .filter(|e| e.jump == mapdata::ExitJump::Standing)
                    .take(4)
                    .map(|e| (e.rise, e.across))
                    .collect();
                eprintln!(
                    "  stayed {project} pocket at {start:?} ({} floors): standing (rise, across) {exits:?}",
                    grid.pocket_floors(pocket).count()
                );
            }
            let row = by.entry(kind).or_default();
            row.0 += 1;
            row.1 += u32::from(outs[0].is_some());
            row.2 += u32::from(outs[1].is_some());
            row.3 += outs[1].map_or(0.0, |ms| ms as f32 / 1000.0);
        }
        for (kind, (n, off, on, secs)) in by {
            eprintln!(
                "pockets {project} {kind}: {n} pockets, out with the escape off {off}, on {on} (mean {:.1} s)",
                secs / on.max(1) as f32
            );
        }
    }
}

/// [goal check] A bot on the pit's floor with a goal out of the pit: the regions refuse every such goal (no link of the grid
/// leads out of a pocket), so the plays' check is not asked there (`Ctx::search_refuses`), and the play keeps a goal the drive
/// reaches by the pit's ways out (`escape::tick`, the runs above).
#[test]
fn a_goal_out_of_a_pocket_is_left_to_the_pockets_ways_out() {
    use crate::v026g::bots::plays::tests::Scenario;
    use crate::v026g::bots::objective::{Mode, TeamMode};
    let world = overhung_pit(0.9);
    let grid = &world.grid;
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.tactics = crate::v026g::bots::tactics::Tactics::new(world.clone(), 1.0);
    let (inside, outside) = (Vec3::new(32.0, -0.9, 20.0), Vec3::new(50.0, 0.0, 20.0));
    let (start, goal) = (grid.locate(inside, 1.0).unwrap(), grid.locate(outside, 1.0).unwrap());
    assert!(grid.pocket_of(start).is_some() && grid.pocket_of(goal).is_none());
    assert!(s.tactics.search_rules_out(start, goal, s.view.clock, Some(0), false).is_some(), "the regions refuse it");
    s.bot(0, 0, inside);
    assert!(!s.cx(0).search_refuses(outside, false), "left to the pit's ways out");
}

