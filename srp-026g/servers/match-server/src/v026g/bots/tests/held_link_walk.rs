//! [held link] One bot of the J0 runner's kind (`Go::To` a goal, the real motor and gaits) walked on the stand-in: its ticks, and
//! at the commander's cadence the commander's dead links (`commander::dead_links_poll`: what the bot failed and made heard by the
//! match, the match's shut links shared back), not the commander's plays, which would take the bot off its intent. The walks of
//! `door_walk.rs` run the ticks alone, so nothing a bot fails reaches the match there.
//!
//! `walk_link_survey.rs` walks the live grids' walk links near the spots bots use with it; this file's own test walks a doorway
//! of a small world that the walk grid keeps open and the client's body does not get through.

use super::*;

use crate::v026g::bots::path;
use crate::v026g::bots::plays::{Go, Intent, Pace};
use crate::v026g::bots::side::Scope;
use crate::v026g::bots::side_states::ScopeBots;
use crate::v026g::bots::view::Clock;

/// What a walk came to.
pub(crate) struct Walked {
    /// The clock the body first came within the walk's arrival of the goal (none: never).
    pub reached: Option<u32>,
    /// Every note of the walk: (clock, text).
    pub notes: Vec<(u32, String)>,
    /// The feet at the walk's end.
    pub feet: Vec3,
    /// The feet every 500 ms.
    pub trace: Vec<(u32, Vec3)>,
}

impl Walked {
    /// The notes whose text holds `part`.
    pub(super) fn count(&self, part: &str) -> usize {
        self.notes.iter().filter(|(_, text)| text.contains(part)).count()
    }

    /// The first note's clock whose text holds `part`.
    fn first(&self, part: &str) -> Option<u32> {
        self.notes.iter().find(|(_, text)| text.contains(part)).map(|&(t, _)| t)
    }
}

/// Bot 0 of a two-team match on `world` sent from `start` to `goal` (`Go::To`, a run) for `until` ms, polled as
/// `Bots::poll` does; it has arrived within `arrive_m` of the goal, flat.
pub(crate) fn walk(world: &Arc<World>, tuning: Tuning, start: Vec3, goal: Vec3, until: u32, arrive_m: f32) -> Walked {
    let teams = [0u8, 1];
    // The commander's cadence and its dead links' tuning: the walk's own tuning, both teams'.
    let commander_tuning = tuning.clone();
    let mut bots = Bots::new(
        0x4e1d,
        survarium::v026g::maps::RuleMode::TeamDeathmatch,
        0,
        &Side::of_bytes(&teams),
        &[true, false],
        &[None, None],
        Arc::new(tuning),
        Trace::none(0),
    );
    bots.map_ready(world.clone());
    let mut game = Game::new(world.clone(), &teams, 3, None, None);
    game.use_ray_m = bots.match_wide_tuning().sense.use_ray_m;
    game.bodies[0].node = world.grid.locate(start, 1.0);
    game.bodies[0].feet = start;
    bots.entered(0, true, 0);
    let (mut clock, mut next_world, mut next_trace, mut next_commander) = (0, 1_000, 0, 0);
    let commander_ms = commander_tuning.think.commander_ms;
    let mut walked = Walked { reached: None, notes: Vec::new(), feet: start, trace: Vec::new() };
    while clock < until {
        clock += 25;
        while game.tick + TICK_MS <= clock {
            game.step();
        }
        let mut notes = Vec::new();
        if clock >= next_world {
            next_world += 1_000;
            if let Some((_, fixes, health, facts)) = game.world_at(clock / TICK_MS * TICK_MS - 300) {
                for (place, (fix, health)) in fixes.into_iter().zip(health).enumerate() {
                    notes.extend(bots.fixed(place, fix, Some(health)));
                }
                bots.facts(facts);
            }
        }
        let clock_now = Clock { clock, time_left_s: 600.0, total_s: 900.0, match_runs: true };
        let view = bots.tracker.view(&clock_now, &bots.match_wide_tuning().kin, Some(world));
        // The commander's dead links at its cadence (`commander::dead_links_poll`), without its plays: the bot walks its intent.
        if clock >= next_commander {
            next_commander += commander_ms;
            let (level, mode) = (bots.level, bots.rules.mode());
            let grid = &world.grid;
            let mut team_bots = ScopeBots::of(Scope::FIRST, &mut bots.bots);
            super::super::commander::dead_links_poll(&mut bots.features.dead_links, &mut team_bots, grid, &commander_tuning, level, mode, clock, &[], &mut notes);
        }
        bots.features.searching.new_poll(
            bots.match_wide_tuning().think.search_floors_per_poll as usize,
            &crate::v026g::bots::search::living(&bots.bots, &bots.sides, &view),
        );
        bots.go_on_searching();
        if let Some(bot) = bots.bots[0].as_mut() {
            bot.playing.intent = Intent { go: Go::To { at: goal, within_m: 0.0 }, pace: Pace::Run, fire: false, exact_arrive_m: Some(0.1), ..Intent::stay() };
        }
        let mut made = Vec::new();
        bots.ticks(0, PlayNow::On, &view, &mut made);
        bots.nav_notes(0, &mut notes);
        for made in made {
            let r = made.input.rotation;
            let turn = (half_value(u16::from_le_bytes([r[0], r[1]])), half_value(u16::from_le_bytes([r[2], r[3]])));
            let gun = Arms::fallback().primary.0;
            game.inputs[made.place].push_back((made.time, made.input.actions, turn, None, gun));
        }
        walked.notes.extend(notes.into_iter().map(|note| (clock, note.text)));
        let feet = game.bodies[0].feet;
        walked.feet = feet;
        if clock >= next_trace {
            next_trace = clock + 500;
            walked.trace.push((clock, feet));
        }
        if feet.distance_xz(goal) < arrive_m && (feet.y - goal.y).abs() < 1.0 {
            walked.reached = Some(clock);
            break;
        }
    }
    walked
}

/// A 3 m high wall face over the floor line from `a` to `b`: two triangles.
fn face(a: Vec3, b: Vec3) -> [mapdata::Triangle; 2] {
    let walker = mapdata::WalkerBehaviour::BySlope;
    let (c, d) = (b + Vec3::new(0.0, 3.0, 0.0), a + Vec3::new(0.0, 3.0, 0.0));
    [mapdata::Triangle { v: [a, b, c], walker }, mapdata::Triangle { v: [a, c, d], walker }]
}

/// A 3 m post's four faces over the floor from (x0, z0) to (x1, z1).
fn post(x0: f32, z0: f32, x1: f32, z1: f32) -> Vec<mapdata::Triangle> {
    let p = |x, z| Vec3::new(x, 0.0, z);
    [(p(x0, z0), p(x1, z0)), (p(x1, z0), p(x1, z1)), (p(x1, z1), p(x0, z1)), (p(x0, z1), p(x0, z0))].iter().flat_map(|&(a, b)| face(a, b)).collect()
}

/// The held link's small world: a 60 x 12 m floor (the other side's spawn at x 55, its 20 m spawn area well off the walk), a wall
/// across it at x = 10 with a doorway from z 5.0 to 6.4 and an opening past its end (z 10-12). The walk grid is built without the
/// doorway's post (x 9.9-10.1, z 5.45-5.95), the client's walker with it: the grid walks the doorway, a body does not get through
/// it (0.45 m each side of the post, the body 0.76 m).
fn doorway_world() -> Arc<World> {
    use super::super::body::tests::floor;
    let p = |x, z| Vec3::new(x, 0.0, z);
    let mut triangles: Vec<mapdata::Triangle> = floor(0.0, 0.0, 60.0, 12.0, 0.0).to_vec();
    triangles.extend(face(p(10.0, 0.0), p(10.0, 5.0)));
    triangles.extend(face(p(10.0, 6.4), p(10.0, 10.0)));
    let mut walker = triangles.clone();
    walker.extend(post(9.9, 5.45, 10.1, 5.95));
    let body = mapdata::Body::client();
    let grid = mapdata::WalkGrid::build(&triangles, [0.0, 0.0, 60.0, 12.0], 0.25, body).with_client_walker(&walker);
    let spawn = |team: i32, x: f32, z: f32| mapdata::Spawn {
        position: Vec3::new(x, 0.0, z),
        rotation: Vec3::ZERO,
        team,
        priority: 0,
        point_id: 0,
        layer: "default".into(),
    };
    let map = mapdata::MapData { spawns: vec![spawn(0, 2.0, 2.0), spawn(1, 55.0, 6.0)], ..mapdata::MapData::default() };
    let sight = mapdata::RayTree::build(&walker);
    Arc::new(World::assemble(map, grid.into(), sight.into()))
}

/// [held link] A bot sent through a doorway the walk grid keeps open and the client's body does not get through (the
/// level_03 day_2 gap at (-21.88, 6.36, -1.75) on the 0.25 m lattice shift: its feet went back and forth 0.5 m short for 180 s)
/// is held there, its walk failed again and again; its give-ups shut the doorway's steps to its own searches (one bot never shuts
/// a walk for the match) and the route goes round by the wall's end.
#[test]
fn a_walk_the_body_keeps_failing_is_shut_and_the_route_goes_round() {
    let world = doorway_world();
    let grid = &world.grid;
    let (start, goal) = (Vec3::new(8.0, 0.0, 5.7), Vec3::new(12.0, 0.0, 5.7));
    let (a, b) = (grid.locate(start, 0.3).unwrap(), grid.locate(goal, 0.3).unwrap());
    let planned = path::plan(grid, a, b).expect("a way").length();
    assert!(planned < 4.5, "the grid's way goes through the doorway: {planned} m");
    // Three minutes, as the level_03 gap's walk.
    let w = walk(&world, Tuning::default(), grid.position(a), grid.position(b), 180_000, 0.5);
    eprintln!("planned {planned:.2} m; reached {:?}, feet at the end {:?}", w.reached, w.feet);
    for (t, feet) in &w.trace {
        eprintln!("{t:6} feet ({:.2}, {:.2}, {:.2})", feet.x, feet.y, feet.z);
    }
    for (t, text) in &w.notes {
        eprintln!("{t:6} {text}");
    }
    assert!(w.count("is stuck at") + w.count("held ") > 0, "the body is held at the doorway");
    assert!(w.first("gave up twice at walk steps").is_some(), "the doorway's steps are shut to the bot's own searches");
    assert!(w.first(super::super::dead_links::PREFIX).is_none(), "one bot shuts no walk for the match");
    assert!(w.reached.is_some(), "the route goes round by the wall's end: feet at {:?}", w.feet);
}
