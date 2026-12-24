use super::*;
use mapdata::WalkGrid;

use super::aim::{
    Down, PRESS_SLACK, RAY_MARGIN_M, RELEASE_LEAD_S, aim_of, clears_own_path, dir, eye_for, look_point, press_of, swept_m,
};
use super::camper_job::{LEFT_PLAY_GRACE_MS, out_of_his_sight};
use super::guard::{GuardDisc, PROMISE_MARGIN_M, guard_max_stop_m};
use super::habit::{Aim, Ended, Facts, Out, Press, Refusal, Tick, gate, step};
use super::keep_off::{field_of, keep_off, keep_off_open};
use super::look::OverHeard;
use super::own_route::{CUT_SHORT_M, CUT_STEP_M, goal_in_disc, keeps_clear, route_points, step_out};
use super::plan::{Pass, on_the_pass, passed_points, sensed_lately};
use super::spot::{
    KeepOut, SPAWNER_KEEP_OUT_M, Search, Wish, choose_counted, forward_share, good_floor, on_carrier_way, presence, shuts_placer_in,
};
use crate::v026g::bots::know::{HumanLanes, Track};
use crate::v026g::bots::match_spawns::MatchSpawns;
use crate::v026g::bots::plays::{Intent, Pace, PlayKind};
use crate::v026g::bots::tactics::Access;
use crate::v026g::bots::think::Due;
use crate::v026g::bots::trap_clear::{CLEAR_SLACK_M, INSIDE_FLOOR_M, off_route_m};
use crate::v026g::bots::tuning::{PressClear, TrapTuning};
use crate::v026g::bots::view::PlaceView;
use crate::v026g::bots::{Bot, kin};
use crate::v026g::bots::plays::tests::Scenario;
use crate::v026g::bots::side::{Scope, Side};
use crate::v026g::bots::side_states::ScopeBots;
use crate::v026g::bots::tuning::Check;
use crate::v026g::bots::objective::{LoneMode, Mode, TeamMode};

fn t() -> TrapTuning {
    crate::v026g::bots::tuning::Tuning::all_off().traps
}

fn facts() -> Facts {
    Facts {
        now: 100_000,
        play: Some(PlayKind::Roam),
        at_post: false,
        carrying: false,
        health: 1.0,
        enemy: false,
        last_hit: None,
        reloading: false,
        jump_ahead: false,
        crew_standing: 0,
    }
}

#[test]
fn the_gate_refuses_each_thing_that_calls_the_bot_away() {
    assert_eq!(gate(&facts(), &t()), Ok(()));
    let refused = |change: fn(&mut Facts)| {
        let mut f = facts();
        change(&mut f);
        gate(&f, &t()).unwrap_err()
    };
    assert_eq!(
        refused(|f| f.play = Some(PlayKind::Collect)),
        Refusal::Play(PlayKind::Collect)
    );
    assert_eq!(
        refused(|f| f.play = Some(PlayKind::Retreat)),
        Refusal::Play(PlayKind::Retreat)
    );
    assert_eq!(refused(|f| f.carrying = true), Refusal::Carrying);
    assert_eq!(refused(|f| f.health = 0.4), Refusal::Health);
    assert_eq!(refused(|f| f.enemy = true), Refusal::Enemy);
    assert_eq!(refused(|f| f.last_hit = Some(95_000)), Refusal::Hit);
    assert_eq!(refused(|f| f.reloading = true), Refusal::Reloading);
    assert_eq!(refused(|f| f.jump_ahead = true), Refusal::Jump);
    assert_eq!(refused(|f| f.crew_standing = 4), Refusal::CrewCap);
    // A hit long ago does not count; the plays that wait do not refuse.
    let mut f = facts();
    f.last_hit = Some(90_000);
    f.play = Some(PlayKind::Ambush);
    assert_eq!(gate(&f, &t()), Ok(()));
    // An urgent play's bot that waits at its post passes; all else refuses it there as anywhere.
    let mut f = facts();
    f.play = Some(PlayKind::Capture);
    assert_eq!(gate(&f, &t()), Err(Refusal::Play(PlayKind::Capture)));
    f.at_post = true;
    assert_eq!(gate(&f, &t()), Ok(()));
    f.enemy = true;
    assert_eq!(gate(&f, &t()), Err(Refusal::Enemy));
}

/// The counts of what a habit did (a life that ended while placing is the harm).
#[test]
fn a_habit_counts_what_it_did() {
    let habit = Habit::carry(TrapKit { count: 2, key: 0x1_0000 });
    assert_eq!(habit.counts(), PlaceCounts { armed: 1, ..PlaceCounts::default() });
    let mut habit = habit;
    habit.new_life();
    assert_eq!(habit.counts().died_placing, 0, "a life that began idle");
    habit.state = State::Looking { yaw: 0.0, spot: Vec3::ZERO, since: 0, last: None };
    habit.new_life();
    assert_eq!(habit.counts().died_placing, 1);
    assert_eq!(habit.state(), State::Idle);
    habit.state = State::Down { yaw: 0.0, spot: Vec3::ZERO, crouched: false };
    habit.new_life();
    assert_eq!(habit.counts().died_placing, 2, "the key down");
    // The cooldown after a look is not placing: a life that ends in it is not counted.
    habit.state = State::Cooling { until: 30_000 };
    habit.new_life();
    assert_eq!(habit.counts().died_placing, 2, "a life that ended in the cooldown");
    assert_eq!(habit.state(), State::Idle);
}

/// [Gap 11] The pocket holds what each world shows, unless the bot let go of a trap too recently for the world to
/// show it: a release the client did not turn into a placement is undone at the next world past the lag.
#[test]
fn the_trap_pocket_holds_what_the_world_shows() {
    let lag = crate::v026g::bots::stock::PRESS_LAG_MS;
    assert_eq!(Habit::none().read(1_000, 2), None, "no trap carried");
    let mut habit = Habit::carry(TrapKit { count: 2, key: 0x1_0000 });
    assert_eq!(habit.read(1_000, 2), Some(false));
    // Let go of one at 5 s: counted at once.
    habit.left -= 1;
    habit.counted = Some(5_000);
    assert_eq!(habit.read(5_100, 2), None, "a world too new for the release");
    assert_eq!(habit.left(), 1);
    assert_eq!(habit.read(5_000 + lag, 2), Some(true), "the client placed nothing");
    assert_eq!(habit.left(), 2);
    assert_eq!(habit.read(9_000, 0), Some(true));
    assert_eq!(habit.may_plan(&t()), Err(Refusal::NoTrap));
    assert_eq!((habit.counts().world_read, habit.counts().world_changed), (3, 2));
    habit.new_life();
    assert_eq!((habit.left(), habit.counted), (2, None));
}

#[test]
fn a_bot_with_no_kit_never_plans() {
    assert_eq!(Habit::none().may_plan(&t()), Err(Refusal::NoTrap));
    let habit = Habit::carry(TrapKit {
        count: 2,
        key: 0x8000,
    });
    assert_eq!(habit.may_plan(&t()), Ok(()));
}

fn tick(now: u32, yaw: f32, pitch: f32, calm: bool) -> Tick {
    Tick {
        now,
        yaw,
        pitch,
        calm,
        crouched: false,
        aim: Aim::Steepest,
    }
}

#[test]
fn it_looks_down_presses_one_tick_lets_go_and_goes_on() {
    let mut habit = Habit::carry(TrapKit {
        count: 2,
        key: 0x8000,
    });
    habit.plan(1.0, Vec3::new(5.0, 0.0, 5.0), 1_000);
    // Turning: no key yet.
    let out = habit.tick(tick(1_050, 0.2, -0.3, true), &t());
    assert_eq!(
        (out.look_yaw, out.key_down, out.placed),
        (Some(1.0), false, None)
    );
    // On the yaw but not steep enough.
    let out = habit.tick(tick(1_100, 1.0, -0.5, true), &t());
    assert!(!out.key_down);
    // On it: the key goes down for this tick.
    let out = habit.tick(tick(1_150, 1.02, -1.0, true), &t());
    assert!(out.key_down && out.placed.is_none());
    assert!(matches!(habit.state(), State::Down { .. }));
    // The next tick lets go: the trap is put down and counted.
    let out = habit.tick(tick(1_200, 1.02, -1.0, true), &t());
    assert!(!out.key_down);
    assert_eq!(out.placed, Some(Vec3::new(5.0, 0.0, 5.0)));
    assert_eq!(habit.placed_this_life(), 1);
    // Cooling, then idle; one a life by default.
    assert!(matches!(habit.state(), State::Cooling { .. }));
    assert_eq!(habit.may_plan(&t()), Err(Refusal::LifeSpent));
    let later = 1_200 + 21_000;
    habit.tick(tick(later, 0.0, 0.0, true), &t());
    assert_eq!(habit.state(), State::Idle);
    // A new life: the pocket is full again.
    habit.new_life();
    assert_eq!(habit.may_plan(&t()), Ok(()));
}

#[test]
fn an_enemy_or_a_slow_look_ends_it_without_a_trap() {
    let mut habit = Habit::carry(TrapKit {
        count: 2,
        key: 0x8000,
    });
    habit.plan(1.0, Vec3::ZERO, 1_000);
    let out = habit.tick(tick(1_100, 0.0, 0.0, false), &t());
    assert_eq!(out, Out { ended: Some(Ended::CalledAway), ..Out::default() });
    assert!(matches!(habit.state(), State::Cooling { .. }));
    assert_eq!(habit.placed_this_life(), 0);
    // Never found the spot within the look time.
    let mut habit = Habit::carry(TrapKit {
        count: 2,
        key: 0x8000,
    });
    habit.plan(1.0, Vec3::ZERO, 1_000);
    habit.tick(tick(1_000 + t().look_ms + 1, 0.0, 0.0, true), &t());
    assert!(matches!(habit.state(), State::Cooling { .. }));
    assert_eq!(habit.placed_this_life(), 0);
}

#[test]
fn the_look_point_is_the_steepest_look_and_the_head_ray_reaches_the_floor() {
    let eye = Vec3::new(10.0, 1.6, 10.0);
    let p = look_point(eye, 0.0, LOOK_DOWN);
    let (dx, dz) = (p.x - eye.x, p.z - eye.z);
    let pitch = (eye.y - p.y).atan2(dx.hypot(dz));
    assert!((pitch - LOOK_DOWN).abs() < 1e-4);
    // The floor point at the 1.6 m eye is 1.0 m out, the ray 1.9 m < 2.0.
    let ray = 1.6 / LOOK_DOWN.sin();
    assert!(ray < 2.0 && ray > 1.8, "{ray}");
    assert!((1.6 / LOOK_DOWN.tan() - 1.0).abs() < 0.04);
}

/// An enemy human known at `at` for `seconds` (a place a second).
fn lanes_at(at: Vec3, seconds: u32, now: u32) -> HumanLanes {
    let mut lanes = HumanLanes::default();
    for k in 0..seconds {
        lanes.knew(9, at, now - 1_000 * (seconds - k));
    }
    lanes
}

/// A search with nothing round the bot; a test sets what it tries.
fn search<'a>(
    s: &'a Scenario,
    t: &'a TrapTuning,
    feet: Vec3,
    lanes: &'a HumanLanes,
    in_spawn: &'a dyn Fn(Vec3) -> bool,
) -> Search<'a> {
    Search {
        t,
        reach_m: t.reach_m,
        press: None,
        grid: &s.tactics.world.grid,
        now: 100_000,
        view_yaw: 0.0,
        feet,
        staying: false,
        ahead: &[],
        mates: &[],
        lanes,
        own: &[],
        promised: &[],
        keep_outs: &[],
        carrier_ways: None,
        in_spawn,
        wish: None,
        homes: None,
    }
}

#[test]
fn the_spot_is_on_the_enemys_lane_off_the_bots_own_route_and_clear_of_mates() {
    let s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    let tuning = t();
    let feet = Vec3::new(30.0, 0.0, 10.0);
    let not_spawn = |_: Vec3| false;
    // The enemy's lane is 3 m to +x of the bot: the best yaw is the one
    // that puts the spot nearest it.
    let lanes = lanes_at(Vec3::new(33.0, 0.0, 10.0), 6, 100_000);
    let chosen = choose(&search(&s, &tuning, feet, &lanes, &not_spawn)).expect("a spot");
    let d = dir(chosen.yaw);
    assert!(d[0] > 0.9, "{chosen:?}");
    assert!((chosen.spot.distance_xz(feet) - 1.0).abs() < 1e-3);
    // Its route runs +x: the spot there lies on the route, so the best
    // is another yaw off it (a metre of lateral).
    let route: Vec<Vec3> = (0..=12)
        .map(|k| Vec3::new(30.0 + k as f32, 0.0, 10.0))
        .collect();
    let off = choose(&Search {
        ahead: &route,
        ..search(&s, &tuning, feet, &lanes, &not_spawn)
    })
    .expect("a spot");
    assert!(
        off_route_m(&route, off.spot) >= tuning.lateral_m - 1e-3,
        "{off:?}"
    );
    // A mate at the first choice forbids that yaw.
    let mates = [(chosen.spot + Vec3::new(0.5, 0.0, 0.0), [0.0, 0.0])];
    let by_mate = choose(&Search {
        mates: &mates,
        ..search(&s, &tuning, feet, &lanes, &not_spawn)
    })
    .expect("a spot");
    assert!(by_mate.spot.distance_xz(mates[0].0) >= tuning.friend_m);
    // A mate walking in at 2 s forbids it too.
    let walking = [(chosen.spot + Vec3::new(-4.0, 0.0, 0.0), [2.0, 0.0])];
    let by_walker = choose(&Search {
        mates: &walking,
        ..search(&s, &tuning, feet, &lanes, &not_spawn)
    });
    assert!(
        by_walker.is_none_or(|b| b.yaw != chosen.yaw),
        "{by_walker:?}"
    );
    // An own trap within 4 m of all eight forbids them all.
    let own = [feet + Vec3::new(1.5, 0.0, 0.0)];
    assert_eq!(
        choose(&Search {
            own: &own,
            ..search(&s, &tuning, feet, &lanes, &not_spawn)
        }),
        None
    );
    // A spawn area forbids it.
    let spawn = |_: Vec3| true;
    assert_eq!(choose(&search(&s, &tuning, feet, &lanes, &spawn)), None);
    // No enemy presence: a spot scoring under the least is not taken.
    let none = HumanLanes::default();
    assert_eq!(choose(&search(&s, &tuning, feet, &none, &not_spawn)), None);
}

/// [carrier ways] A pit with one way out: the enemy's lane runs through its exit 3 m to +x of the bot, where the spot would
/// go, and so does the team's carriers' way home from the battery in the pit. No spot within the own-trap clearance of that way
/// is taken (the carriers' searches would refuse every route home past it); a way on another floor (4 m over it) refuses
/// nothing.
#[test]
fn no_trap_is_put_on_a_way_home_the_teams_carriers_keep() {
    let s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let tuning = t();
    let feet = Vec3::new(30.0, 0.0, 10.0);
    let not_spawn = |_: Vec3| false;
    let lanes = lanes_at(Vec3::new(33.0, 0.0, 10.0), 6, 100_000);
    let free = choose(&search(&s, &tuning, feet, &lanes, &not_spawn)).expect("a spot");
    // The way out of the pit: from the battery at -x, past the bot and out through the exit at +x.
    let way: Vec<Arc<Vec<Vec3>>> = vec![Arc::new((0..=20).map(|k| Vec3::new(20.0 + k as f32, 0.0, 10.0)).collect())];
    assert!(on_carrier_way(&way[0], free.spot), "the free choice lies on the way: {free:?}");
    let ways = CarrierWays::known(way.clone());
    let kept = choose(&Search { carrier_ways: Some(&ways), ..search(&s, &tuning, feet, &lanes, &not_spawn) });
    assert!(kept.is_none_or(|k| off_route_m(&way[0], k.spot) >= OWN_TRAP_CLEAR_M), "{kept:?}");
    let mut refused = [0; tally::Candidate::ALL.len()];
    let _ = choose_counted(&Search { carrier_ways: Some(&ways), ..search(&s, &tuning, feet, &lanes, &not_spawn) }, &mut refused);
    assert!(refused[tally::Candidate::CarrierWay.index()] >= 2, "{refused:?}");
    // The same way on the floor 4 m over the bot's: no refusal, the free choice again.
    let above: Vec<Arc<Vec<Vec3>>> = vec![Arc::new(way[0].iter().map(|p| *p + Vec3::new(0.0, 4.0, 0.0)).collect())];
    let above = CarrierWays::known(above);
    assert_eq!(choose(&Search { carrier_ways: Some(&above), ..search(&s, &tuning, feet, &lanes, &not_spawn) }), Some(free));
    // Made only when a candidate reaches the check: with every candidate refused before it (all in a spawn area), never.
    let made = std::cell::Cell::new(0);
    let make = || {
        made.set(made.get() + 1);
        way.clone()
    };
    let later = CarrierWays::later(&make);
    let in_spawn = |_: Vec3| true;
    assert!(choose(&Search { carrier_ways: Some(&later), ..search(&s, &tuning, feet, &lanes, &in_spawn) }).is_none());
    assert_eq!(made.get(), 0, "no candidate reached the check");
    assert_eq!(choose(&Search { carrier_ways: Some(&later), ..search(&s, &tuning, feet, &lanes, &not_spawn) }), kept);
    assert_eq!(made.get(), 1, "made once for all the candidates");
}

/// [A145] A candidate on the spot of a killed holder is taken though no lane runs there, over a spot the lanes like, and not with
/// a mate within the wider guard; the others keep their rules.
#[test]
fn a_killed_holders_spot_is_taken_without_lanes_and_with_no_mate_near() {
    let s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    let tuning = t();
    let feet = Vec3::new(30.0, 0.0, 10.0);
    let not_spawn = |_: Vec3| false;
    // The lanes like +x; the holder's spot is at -x (nothing runs there).
    let lanes = lanes_at(Vec3::new(33.0, 0.0, 10.0), 6, 100_000);
    let spot = [Vec3::new(28.5, 0.0, 10.0)];
    let wish = |friend_m: f32| Wish {
        spots: &spot,
        within_m: 1.0,
        friend_m,
    };
    let plain = choose(&search(&s, &tuning, feet, &lanes, &not_spawn)).expect("a spot");
    assert!(!plain.wished && dir(plain.yaw)[0] > 0.9, "{plain:?}");
    let wished = choose(&Search {
        wish: Some(wish(6.0)),
        ..search(&s, &tuning, feet, &lanes, &not_spawn)
    })
    .expect("the holder's spot");
    assert!(wished.wished && dir(wished.yaw)[0] < -0.9, "{wished:?}");
    // No lanes at all: only the wished spot passes the least score.
    let none = HumanLanes::default();
    let only = choose(&Search {
        wish: Some(wish(6.0)),
        ..search(&s, &tuning, feet, &none, &not_spawn)
    })
    .expect("the holder's spot");
    assert!(only.wished, "{only:?}");
    // A mate 4 m from the spot (outside the guard's 2.5 m, inside the wider 6 m): not there; the lanes' spot is taken instead.
    let mates = [(Vec3::new(24.5, 0.0, 10.0), [0.0, 0.0])];
    let guarded = choose(&Search {
        wish: Some(wish(6.0)),
        mates: &mates,
        ..search(&s, &tuning, feet, &lanes, &not_spawn)
    })
    .expect("a spot");
    assert!(!guarded.wished, "{guarded:?}");
    // The same mate does not stop the ordinary guard.
    let narrow = choose(&Search {
        wish: Some(wish(2.5)),
        mates: &mates,
        ..search(&s, &tuning, feet, &lanes, &not_spawn)
    })
    .expect("the holder's spot");
    assert!(narrow.wished, "{narrow:?}");
    // The spawn area and the team's own trap still forbid it.
    let spawn = |at: Vec3| at.x < 29.5;
    assert!(choose(&Search {
        wish: Some(wish(6.0)),
        ..search(&s, &tuning, feet, &none, &spawn)
    })
    .is_none());
    let own = [Vec3::new(28.5, 0.0, 10.0)];
    assert!(choose(&Search {
        wish: Some(wish(6.0)),
        own: &own,
        ..search(&s, &tuning, feet, &none, &not_spawn)
    })
    .is_none());
}

#[test]
fn a_wall_makes_the_floor_beside_it_unfit() {
    // The field's wall across x = 40 (z 0 to 25): floor in the open is
    // fit, floor in the wall's lee, with too little open round it, is not,
    // and nor is the field's edge.
    let s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    let tuning = t();
    let grid = &s.tactics.world.grid;
    assert!(good_floor(grid, Vec3::new(30.0, 0.0, 10.0), &tuning).is_some());
    let mut narrow = tuning.clone();
    narrow.open_floors = 10_000;
    assert!(good_floor(grid, Vec3::new(30.0, 0.0, 10.0), &narrow).is_none());
    assert!(good_floor(grid, Vec3::new(30.0, 0.0, 500.0), &tuning).is_none());
}

#[test]
fn a_route_over_a_trap_is_dropped_and_one_that_keeps_off_it_is_kept() {
    use crate::v026g::bots::path::{Route, Waypoint};
    use crate::v026g::bots::think::Due;
    use crate::v026g::bots::trap_know::TrapList;
    let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    s.bot(0, 0, Vec3::new(15.0, 0.0, 10.0));
    let me = s.view.places[0].clone();
    let tuning = crate::v026g::bots::tuning::Tuning::all_off();
    let due = Due {
        now: 1_000,
        view: &s.view,
        me: &me,
        tactics: &s.tactics,
        tuning: &tuning,
    };
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    let waypoint = |x: f32, z: f32| Waypoint {
        at: Vec3::new(x, 0.0, z),
        node: 0,
        jump: None,
        low: false,
    };
    let mut list = TrapList::default();
    list.promise(0, Vec3::new(25.0, 0.0, 10.0), 500);
    bot.features.traps.field = Arc::new(TrapField::of(&list, &s.tactics.world.grid));
    // Over the disc: dropped.
    let goal = Vec3::new(35.0, 0.0, 10.0);
    bot.routing.route = Some((
        Route::new(vec![waypoint(15.0, 10.0), waypoint(35.0, 10.0)]),
        goal,
    ));
    keep_off(&mut bot, &due);
    assert!(bot.routing.route.is_none());
    // Three metres off it: kept.
    bot.routing.route = Some((
        Route::new(vec![waypoint(15.0, 13.0), waypoint(35.0, 13.0)]),
        goal,
    ));
    keep_off(&mut bot, &due);
    assert!(bot.routing.route.is_some());
    // No trap known: nothing is ever dropped.
    bot.features.traps.field = Arc::new(TrapField::default());
    bot.routing.route = Some((
        Route::new(vec![waypoint(15.0, 10.0), waypoint(35.0, 10.0)]),
        goal,
    ));
    keep_off(&mut bot, &due);
    assert!(bot.routing.route.is_some());
}

#[test]
fn a_promised_trap_shuts_its_floors_wider_and_never_shuts_its_placer_in() {
    use crate::v026g::bots::think::Due;
    use crate::v026g::bots::trap_know::TrapList;
    let trap = Vec3::new(25.0, 0.0, 10.0);
    let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    s.bot(0, 0, trap + Vec3::new(1.2, 0.0, 0.0));
    let grid = &s.tactics.world.grid;
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let keep = tuning.traps.keep_off;
    let mut list = TrapList::default();
    list.promise(0, trap, 500);
    let field = field_of(&list, grid, 0.0, Some(keep));
    let at = |d: f32| grid.locate(trap + Vec3::new(d, 0.0, 0.0), 1.5).unwrap();
    // Promised: shut out to the clearance + the promise's margin (2.18 m), open past it.
    assert!(!field.open(at(1.8)), "within the promise's wider disc");
    assert!(field.open(at(2.5)));
    // The placer 1.2 m off its fresh trap: the floors farther than its feet are opened out to that reach.
    let me = s.view.places[0].clone();
    let due = Due { now: 1_000, view: &s.view, me: &me, tactics: &s.tactics, tuning: &tuning };
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    bot.features.traps.field = field;
    keep_off_open(&mut bot, &due, &tuning.traps);
    assert!(bot.features.traps.keep_off_open.binary_search(&at(1.8)).is_ok(), "the placer is never shut in");
}

/// [#2081] The fallback search: the field's wall at x = 40 with one gap 2.5 m wide (z 25-27.5) and an own trap 1.0 m before its
/// middle: every way through crosses the wall's line within 1.33 m of the trap and beyond 0.90 m, none at the clearance. The fallback (the trap shut only to the
/// guard's contact) finds one; the route check takes it at the fallback's reach, not the clearance; keep_off keeps the marked
/// route as the bot walks it (unmarked, the clearance drops it); and the guard still refuses a step into contact.
#[test]
fn a_way_past_an_own_trap_nearer_than_the_clearance_is_the_fallbacks_and_is_kept() {
    use crate::v026g::bots::think::Due;
    use crate::v026g::bots::trap_know::TrapList;
    let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    let walls = crate::v026g::bots::body::tests::wall_x(40.0, 27.5, 40.0);
    s.tactics = crate::v026g::bots::tactics::Tactics::new(crate::v026g::bots::tactics::tests::field_with_solids(&walls, |_| {}), 1.0);
    let trap = Vec3::new(39.0, 0.0, 26.25);
    let feet = Vec3::new(30.0, 0.0, 30.0);
    let goal = Vec3::new(50.0, 0.0, 30.0);
    s.bot(0, 0, feet);
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let keep = tuning.traps.keep_off;
    let mut list = TrapList::default();
    list.promise(0, trap, 500);
    let grid = &s.tactics.world.grid;
    let (from, to) = (grid.locate(feet, 1.5).unwrap(), grid.locate(goal, 1.5).unwrap());
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    bot.features.traps.field = Arc::new(TrapField::of_ringed_within(&list, grid, 0.0, keep.hard_m));
    // At the clearance: no way.
    assert!(s.tactics.route_nodes(from, to, Access { time: 0, side: Some(0), objective: false }, &filter(&bot, Vec::new(), Some(from))).is_none(), "no way at 1.47 m");
    // The fallback: a way, refused at the clearance and kept at the fallback's reach.
    let narrow = fallback_field(&mut bot, grid);
    let way = s
        .tactics
        .route_nodes(from, to, Access { time: 0, side: Some(0), objective: false }, &filter_within(&bot, &narrow, Vec::new(), Some(from)))
        .expect("a way past the trap at the guard's contact");
    assert!(own_trap_route(&mut bot, feet, Some(way.clone()), 1_000, &s.tactics, false).is_none(), "the clearance refuses it");
    assert_eq!(bot.features.traps.taken_at_contact, None, "a leg on the trap's floor is no floor crossing");
    let kept = own_trap_route_within(&mut bot, feet, Some(way), 1_000, &s.tactics, false, Some(FALLBACK_REACH_M)).expect("kept at the fallback's reach");
    assert!(off_route_m(&route_points(&kept, feet, f32::MAX), trap) >= FALLBACK_REACH_M - CLEAR_SLACK_M);
    // keep_off: the marked route stands; the same route unmarked is dropped.
    let me = s.view.places[0].clone();
    let due = Due { now: 1_000, view: &s.view, me: &me, tactics: &s.tactics, tuning: &tuning };
    bot.routing.route = Some((kept.clone(), goal));
    mark_fallback(&mut bot, 1_000);
    assert!(on_fallback(&bot));
    keep_off(&mut bot, &due);
    assert!(bot.routing.route.is_some(), "keep_off keeps the fallback's route");
    bot.features.traps.fallback = None;
    keep_off(&mut bot, &due);
    assert!(bot.routing.route.is_none(), "unmarked, the clearance drops it");
    // The guard: a body 0.9 m from the trap walking at it is still let go.
    let yaw = std::f32::consts::FRAC_PI_2; // facing -x
    let at = PlaceView { feet: trap + Vec3::new(0.9, 0.0, 0.0), yaw, velocity: [0.0, 0.0], keys: 0, seen_at: 0, known_at: 0, ..me.clone() };
    let keys = guard_own_traps(&mut bot, super::super::key::FORWARD, 0.0, &at, &tuning, grid, |_| true, 1_000);
    assert_eq!(keys.map(|k| k & super::super::key::FORWARD), Some(0), "the guard holds contact on the fallback's way");
    // On the fallback's route by the trap the body walks tight; off it, or far from the trap, it does not.
    bot.routing.route = Some((kept.clone(), goal));
    mark_fallback(&mut bot, 1_000);
    assert!(walks_tight(&bot, trap + Vec3::new(1.5, 0.0, 0.0)), "tight within 3 m on the fallback's route");
    assert!(!walks_tight(&bot, trap + Vec3::new(5.0, 0.0, 0.0)), "not beyond 3 m");
    bot.features.traps.fallback = None;
    assert!(!walks_tight(&bot, trap + Vec3::new(1.5, 0.0, 0.0)), "not on a route at the clearance");
    // A guard hold at rest on the fallback's route by the team trap waits past the longest think gap: the route stands.
    mark_fallback(&mut bot, 1_000);
    for k in 0..20 {
        guard_own_traps(&mut bot, super::super::key::FORWARD, 0.0, &at, &tuning, grid, |_| true, 2_000 + 50 * k);
    }
    assert!(bot.routing.route.is_some() && on_fallback(&bot), "held 1 s at rest, the fallback's route is not ended");
}

/// [bot traps] A route whose one leg nearer than the clearance climbs from the trap's floor to one 1.08 m up beside it (the
/// bench's tdm-m7-s2 at d2993ba6d: the one climb out of a low spot, 1.21 m from a team trap, refused 285 times) is taken at the
/// guard's contact and, once set, held there as the fallback's; the same leg on the trap's own floor is refused.
#[test]
fn a_climb_beside_an_own_trap_nearer_than_the_clearance_is_taken_at_its_contact() {
    use crate::v026g::bots::path::{Route, Waypoint};
    use crate::v026g::bots::trap_know::TrapList;
    let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    let trap = Vec3::new(20.0, 0.0, 20.0);
    let feet = Vec3::new(21.5, 0.0, 14.0);
    s.bot(0, 0, feet);
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let keep = tuning.traps.keep_off;
    let mut list = TrapList::default();
    list.promise(0, trap, 500);
    let grid = &s.tactics.world.grid;
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    bot.features.traps.field = Arc::new(TrapField::of_ringed_within(&list, grid, 0.0, keep.hard_m));
    let waypoint = |x: f32, y: f32, z: f32| Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false };
    // Up the trap's floor 1.5 m off it, then a climb of 1.08 m passing 1.21 m off, then on along the upper floor.
    let route = |top: f32| {
        Route::new(vec![
            waypoint(21.5, 0.0, 14.0),
            waypoint(21.5, 0.0, 20.6),
            waypoint(20.5, top, 21.1),
            waypoint(20.5, top, 28.0),
        ])
    };
    let goal = Vec3::new(20.5, 1.08, 28.0);
    let taken = own_trap_route(&mut bot, feet, Some(route(1.08)), 1_000, &s.tactics, false).expect("taken at the contact");
    assert_eq!(bot.features.traps.taken_at_contact, Some(1_000));
    assert!(bot.features.traps.notes.iter().any(|n| n.1.contains("taken at the guard's contact")), "{:?}", bot.features.traps.notes);
    bot.set_route(Some((taken, goal)), 1_000);
    assert!(on_fallback(&bot) && bot.features.traps.taken_at_contact.is_none(), "held as the fallback's, the mark spent");
    bot.routing.route = None;
    bot.features.traps.fallback = None;
    assert!(own_trap_route(&mut bot, feet, Some(route(0.0)), 2_000, &s.tactics, false).is_none(), "on the trap's floor: refused");
    assert_eq!(bot.features.traps.taken_at_contact, None);
}

/// The scenario of the two lockout tests: a team trap at (20, 0, 20) at the clearance, a bot, and a two-point way on the
/// trap's floor.
fn lockout_scenario() -> (Scenario, Bot, Vec3) {
    use crate::v026g::bots::trap_know::TrapList;
    let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    let trap = Vec3::new(20.0, 0.0, 20.0);
    s.bot(0, 0, Vec3::new(26.0, 0.0, 14.0));
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let keep = tuning.traps.keep_off;
    let mut list = TrapList::default();
    list.promise(0, trap, 500);
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    bot.features.traps.field = Arc::new(TrapField::of_ringed_within(&list, &s.tactics.world.grid, 0.0, keep.hard_m));
    (s, bot, trap)
}

fn straight_way(from: Vec3, to: Vec3) -> crate::v026g::bots::path::Route {
    use crate::v026g::bots::path::{Route, Waypoint};
    Route::new(vec![Waypoint { at: from, node: 0, jump: None, low: false }, Waypoint { at: to, node: 0, jump: None, low: false }])
}

/// [bot traps] (a) A way home ending 0.61 m from a team trap (the bench's v117 batt-m7-s7, refused 150 times over 76 s): no way
/// may end there at any reach, so it is cut short where it is [`CUT_SHORT_M`] from the trap, and kept; a way whose last
/// [`CUT_MAX_M`] all runs inside that is refused, and its goal with it for the plays (`Bot::no_ways`), with a note.
#[test]
fn a_goal_inside_an_own_traps_floor_is_cut_short_or_refused_as_a_goal() {
    use crate::v026g::bots::path::{Route, Waypoint};
    let (s, mut bot, trap) = lockout_scenario();
    let feet = Vec3::new(24.0, 0.0, 20.0);
    let end = trap + Vec3::new(0.61, 0.0, 0.0);
    assert_eq!(goal_in_disc(bot.features.traps.field.discs(), end).map(|(d, _)| d), Some(trap));
    assert_eq!(goal_in_disc(bot.features.traps.field.discs(), trap + Vec3::new(0.9, 0.0, 0.0)), None, "past the inside floor: a goal");
    assert_eq!(goal_in_disc(bot.features.traps.field.discs(), end + Vec3::new(0.0, 1.2, 0.0)), None, "on another floor: a goal");
    let way = straight_way(feet, end);
    let cut = own_trap_route(&mut bot, feet, Some(way.clone()), 1_000, &s.tactics, false).expect("cut short");
    let off = cut.end().distance_xz(trap);
    assert!((CUT_SHORT_M..CUT_SHORT_M + CUT_STEP_M + 0.01).contains(&off), "ends {off} m from the trap");
    assert!(off > OWN_TRAP_CONTACT_M && OWN_TRAP_CONTACT_M > TRIGGER_M);
    assert!((way.length() - cut.length() - (off - 0.61)).abs() < 0.01, "cut along the way: {} of {}", cut.length(), way.length());
    assert!(off_route_m(&route_points(&cut, feet, f32::MAX), trap) >= INSIDE_FLOOR_M);
    assert!(bot.routing.no_ways.proven_no_ways().is_empty(), "a cut way refuses no goal");
    assert!(bot.features.traps.notes.iter().any(|n| n.1.contains("its way cut")), "{:?}", bot.features.traps.notes);
    // A last leg that drops 1.73 m onto the trap's floor (the fix arm's batt-m7-s7): never cut inside the drop (in the air);
    // cut at the waypoint on top of it.
    let (s, mut bot, _) = lockout_scenario();
    let point = |x: f32, y: f32, z: f32| Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false };
    let top = Vec3::new(20.5, 1.73, 20.9);
    let drop = Route::new(vec![point(26.0, 1.73, 21.0), point(top.x, top.y, top.z), point(20.5, 0.0, 20.6)]);
    let feet = Vec3::new(26.0, 1.73, 21.0);
    let cut = own_trap_route(&mut bot, feet, Some(drop), 1_000, &s.tactics, false).expect("cut at the drop's top");
    assert!(cut.end().distance_xz(top) < 0.01 && (cut.end().y - top.y).abs() < 0.01, "ends at {:?}", cut.end());
    // Its last 1.5 m all within 0.9 m of the trap: no cut, the goal refused.
    let (s, mut bot, trap) = lockout_scenario();
    let feet = Vec3::new(26.0, 0.0, 20.0);
    let point = |x: f32, z: f32| Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
    let hook = Route::new(vec![point(26.0, 20.0), point(20.85, 19.55), point(19.9, 19.2), point(19.3, 19.8), point(19.6, 20.5)]);
    let end = hook.end();
    assert!(own_trap_route(&mut bot, feet, Some(hook), 1_000, &s.tactics, false).is_none());
    assert!(bot.routing.no_ways.proven_no_ways().iter().any(|&(g, until)| g.distance_xz(end) < 0.01 && until == 1_000 + super::super::search::NO_WAY_KEEP_MS), "{:?}", bot.routing.no_ways.proven_no_ways());
    assert!(bot.features.traps.notes.iter().any(|n| n.1.contains("refused as a goal")), "{:?}", bot.features.traps.notes);
    assert_eq!(bot.features.traps.taken_at_contact, None);
    let _ = trap;
}

/// [bot traps] (b) A way on the trap's floor passing it 1.35 m off (the clearance 1.42 m), from 6 m away (the bench's v117
/// batt-m7-s8: refused 100 times, the bot stood 50 s): refused until its run reaches [`REFUSED_HOLD_MS`], another goal's way
/// refused in turns with it and a kept way to a third goal between (the fix arm's batt-m7-s8: two goals' ways in turns),
/// then taken at the guard's contact and marked as the fallback's; a way passing 0.70 m off is never taken; a run not
/// refused for [`REFUSED_GONE_MS`] starts again.
#[test]
fn a_way_refused_past_the_hold_is_taken_at_the_contact_only_when_it_keeps_it() {
    let (s, mut bot, trap) = lockout_scenario();
    let feet = Vec3::new(trap.x + 1.35, 0.0, 14.0);
    let goal = Vec3::new(trap.x + 1.35, 0.0, 28.0);
    let way = straight_way(feet, goal);
    let turn = straight_way(feet, Vec3::new(trap.x + 1.35, 0.0, 40.0));
    let kept = straight_way(feet, Vec3::new(trap.x + 8.0, 0.0, 14.0));
    assert!(own_trap_route(&mut bot, feet, Some(way.clone()), 1_000, &s.tactics, false).is_none(), "refused at first");
    assert!(own_trap_route(&mut bot, feet, Some(turn.clone()), 1_050, &s.tactics, false).is_none(), "the other goal's way");
    assert!(own_trap_route(&mut bot, feet, Some(kept), 1_100, &s.tactics, false).is_some(), "a way clear of the trap is kept");
    assert!(own_trap_route(&mut bot, feet, Some(way.clone()), 2_000, &s.tactics, false).is_none(), "held 1.0 s: refused");
    assert!(own_trap_route(&mut bot, feet, Some(turn), 2_050, &s.tactics, false).is_none());
    let run = |bot: &Bot, end: Vec3| bot.features.traps.refusing.iter().find(|r| r.is_to(end)).map(|r| r.since);
    assert_eq!(run(&bot, goal), Some(1_000), "{:?}", bot.features.traps.refusing);
    let taken = own_trap_route(&mut bot, feet, Some(way.clone()), 1_000 + REFUSED_HOLD_MS, &s.tactics, false).expect("taken after the hold");
    assert_eq!(bot.features.traps.taken_at_contact, Some(1_000 + REFUSED_HOLD_MS));
    assert_eq!(run(&bot, goal), None, "its run ends");
    assert_eq!(bot.features.traps.refusing.len(), 1, "the other goal's run stays");
    assert!(off_route_m(&route_points(&taken, feet, f32::MAX), trap) >= FALLBACK_REACH_M - CLEAR_SLACK_M);
    assert!(off_route_m(&route_points(&taken, feet, f32::MAX), trap) > OWN_TRAP_CONTACT_M && OWN_TRAP_CONTACT_M > TRIGGER_M);
    assert!(bot.features.traps.notes.iter().any(|n| n.1.contains("taken at the guard's contact") && n.1.starts_with(&format!("{}own trap: a way refused", tally::PREFIX))), "{:?}", bot.features.traps.notes);
    bot.set_route(Some((taken, Vec3::new(trap.x + 1.35, 0.0, 28.0))), 1_000 + REFUSED_HOLD_MS);
    assert!(on_fallback(&bot), "held as the fallback's");
    // Nearer than the contact's reach: never taken, however long refused.
    let (s, mut bot, trap) = lockout_scenario();
    let feet = Vec3::new(trap.x + 0.7, 0.0, 14.0);
    let near = straight_way(feet, Vec3::new(trap.x + 0.7, 0.0, 28.0));
    for t in [1_000, 2_000, 3_000, 9_000] {
        assert!(own_trap_route(&mut bot, feet, Some(near.clone()), t, &s.tactics, false).is_none(), "0.70 m off at {t}: refused");
    }
    assert_eq!(bot.features.traps.taken_at_contact, None);
    assert_eq!(
        bot.features.traps.refusing.iter().map(|r| r.since).collect::<Vec<_>>(),
        vec![9_000],
        "refused 6 s apart: a new run"
    );
}

/// [#2081] A body standing 0.70 m from its own trap (nearer than the inside floor, 0.85 m) always finds a way out: the search
/// from its floor to goals on four sides gives a way, and the own-trap check keeps it (the bench's tdm s7: every way out refused
/// 464 times).
#[test]
fn a_body_by_its_own_trap_always_finds_a_way_out() {
    use crate::v026g::bots::think::Due;
    use crate::v026g::bots::trap_know::TrapList;
    let trap = Vec3::new(25.0, 0.0, 10.0);
    let feet = trap + Vec3::new(0.70, 0.0, 0.0);
    let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    s.bot(0, 0, feet);
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    let keep = tuning.traps.keep_off;
    let mut list = TrapList::default();
    list.promise(0, trap, 500);
    let me = s.view.places[0].clone();
    let due = Due { now: 1_000, view: &s.view, me: &me, tactics: &s.tactics, tuning: &tuning };
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    bot.features.traps.field = field_of(&list, &s.tactics.world.grid, 0.0, Some(keep));
    keep_off_open(&mut bot, &due, &tuning.traps);
    let grid = &s.tactics.world.grid;
    let start = grid.locate(feet, 1.5).unwrap();
    let filter = super::filter(&bot, Vec::new(), Some(start));
    for goal in [Vec3::new(35.0, 0.0, 10.0), Vec3::new(15.0, 0.0, 10.0), Vec3::new(25.0, 0.0, 16.0), Vec3::new(25.0, 0.0, 4.0)] {
        let to = grid.locate(goal, 1.5).unwrap();
        let way = s.tactics.route_nodes(start, to, Access { time: 0, side: Some(0), objective: false }, &filter).unwrap_or_else(|| panic!("a way out to {goal:?}"));
        assert!(own_trap_route(&mut bot, feet, Some(way), 1_000, &s.tactics, false).is_some(), "kept to {goal:?}");
    }
}

#[test]
fn a_route_within_the_ring_is_searched_again_once_for_each_change_of_the_traps() {
    use crate::v026g::bots::path::{Route, Waypoint};
    use crate::v026g::bots::think::Due;
    use crate::v026g::bots::trap_know::TrapList;
    let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    s.bot(0, 0, Vec3::new(15.0, 0.0, 10.0));
    let me = s.view.places[0].clone();
    let tuning = crate::v026g::bots::tuning::Tuning::all_off();
    let due = Due {
        now: 1_000,
        view: &s.view,
        me: &me,
        tactics: &s.tactics,
        tuning: &tuning,
    };
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    let waypoint = |x: f32, z: f32| Waypoint {
        at: Vec3::new(x, 0.0, z),
        node: 0,
        jump: None,
        low: false,
    };
    let mut list = TrapList::default();
    list.promise(0, Vec3::new(25.0, 0.0, 10.0), 500);
    let goal = Vec3::new(35.0, 0.0, 10.0);
    // A route 1.0 m off the centre: clear of the hard field (0.75 m), within the ring of 1.3 m.
    let near = |bot: &mut Bot| {
        bot.routing.route = Some((Route::new(vec![waypoint(15.0, 11.0), waypoint(35.0, 11.0)]), goal));
    };
    // Ring off: kept, as it was.
    bot.features.traps.field = Arc::new(TrapField::of_ringed(&list, &s.tactics.world.grid, 0.0));
    near(&mut bot);
    keep_off(&mut bot, &due);
    assert!(bot.routing.route.is_some());
    // Ring on: dropped once ...
    bot.features.traps.field = Arc::new(TrapField::of_ringed(&list, &s.tactics.world.grid, 1.3));
    near(&mut bot);
    keep_off(&mut bot, &due);
    assert!(bot.routing.route.is_none());
    // ... and a route of the same kind, planned after it (a corridor with no way round), is kept.
    near(&mut bot);
    keep_off(&mut bot, &due);
    assert!(bot.routing.route.is_some(), "not searched again for the same change");
    // A change of the traps looks again.
    list.promise(1, Vec3::new(30.0, 0.0, 30.0), 600);
    bot.features.traps.field = Arc::new(TrapField::of_ringed(&list, &s.tactics.world.grid, 1.3));
    keep_off(&mut bot, &due);
    assert!(bot.routing.route.is_none());
    // A route 2 m off is never looked at.
    bot.routing.route = Some((Route::new(vec![waypoint(15.0, 12.0), waypoint(35.0, 12.0)]), goal));
    list.promise(2, Vec3::new(30.0, 0.0, 33.0), 700);
    bot.features.traps.field = Arc::new(TrapField::of_ringed(&list, &s.tactics.world.grid, 1.3));
    keep_off(&mut bot, &due);
    assert!(bot.routing.route.is_some());
}

/// [#2081] One clearance: a route the search gives past an own trap keeps `OWN_TRAP_CLEAR_M` from it, and keep_off keeps that
/// route at every think along it; a route nearer is refused by the search's check and dropped by keep_off alike; a body inside
/// the disc may walk out (never nearer than its feet) and not in; the side step and the step apart take no step onto it.
#[test]
fn one_clearance_from_own_traps_holds_for_the_search_keep_off_and_the_side_step() {
    use crate::v026g::bots::path::{Route, Waypoint};
    use crate::v026g::bots::route_filter::RouteFilter;
    use crate::v026g::bots::think::Due;
    use crate::v026g::bots::trap_know::TrapList;
    let s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    let grid = &s.tactics.world.grid;
    let trap = Vec3::new(25.0, 0.0, 10.0);
    let mut list = TrapList::default();
    list.promise(0, trap, 500);
    let keep = crate::v026g::bots::tuning::KeepOff::default();
    assert_eq!(keep.hard_m, OWN_TRAP_CLEAR_M, "the tuning's default is the one constant");
    let field = Arc::new(TrapField::of_ringed_within(&list, grid, 0.0, keep.hard_m));
    assert_eq!(field.reach(), OWN_TRAP_CLEAR_M);
    // The search with the field's floors shut, from one side of the trap to the other: its way keeps the clearance.
    let shut = field.clone();
    let filter = RouteFilter::open().with_floors(move |n| shut.open(n));
    let (from, to) = (grid.locate(Vec3::new(15.0, 0.0, 10.0), 1.5).unwrap(), grid.locate(Vec3::new(35.0, 0.0, 10.0), 1.5).unwrap());
    let way = s.tactics.route_nodes(from, to, Access { time: 0, side: Some(0), objective: false }, &filter).expect("a way round the trap");
    let feet = grid.position(from);
    let tuning = crate::v026g::bots::tuning::Tuning::all_off();
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    bot.features.traps.field = field.clone();
    let kept = own_trap_route(&mut bot, feet, Some(way.clone()), 1_000, &s.tactics, false).expect("the search's way is kept by its check");
    let points = route_points(&kept, feet, f32::MAX);
    assert!(off_route_m(&points, trap) >= OWN_TRAP_CLEAR_M - CLEAR_SLACK_M, "{}", off_route_m(&points, trap));
    // keep_off keeps it, from its start and from each point along it.
    let goal = grid.position(to);
    for k in 0..points.len() {
        let mut s2 = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s2.bot(0, 0, points[k]);
        let me = s2.view.places[0].clone();
        let due = Due { now: 1_000, view: &s2.view, me: &me, tactics: &s2.tactics, tuning: &tuning };
        bot.routing.route = Some((kept.clone(), goal));
        keep_off(&mut bot, &due);
        assert!(bot.routing.route.is_some(), "keep_off dropped the search's way at {:?}", points[k]);
    }
    // A way 1.0 m off the trap: refused by the search's check and dropped by keep_off.
    let waypoint = |x: f32, z: f32| Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
    let near = Route::new(vec![waypoint(15.0, 11.0), waypoint(35.0, 11.0)]);
    assert!(own_trap_route(&mut bot, Vec3::new(15.0, 0.0, 11.0), Some(near.clone()), 2_000, &s.tactics, false).is_none());
    // From inside the disc (1.04 m off, a guard by its own trap) a way over the trap is refused for a step straight out of the
    // disc, which keep_off keeps.
    let guard = trap + Vec3::new(-1.04, 0.0, 0.0);
    let over = Route::new(vec![waypoint(guard.x, guard.z), waypoint(35.0, 10.0)]);
    let out = own_trap_route(&mut bot, guard, Some(over), 3_000, &s.tactics, false).expect("a step out");
    let end = out.point_at(out.length());
    assert!(end.distance_xz(trap) >= OWN_TRAP_CLEAR_M, "{end:?}");
    assert!(end.x < guard.x, "away from the trap: {end:?}");
    assert!(keeps_clear(&route_points(&out, guard, f32::MAX), field.discs(), guard, OWN_TRAP_CLEAR_M));
    let mut s3 = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    s3.bot(0, 0, Vec3::new(15.0, 0.0, 11.0));
    let me = s3.view.places[0].clone();
    let due = Due { now: 2_000, view: &s3.view, me: &me, tactics: &s3.tactics, tuning: &tuning };
    bot.routing.route = Some((near, goal));
    keep_off(&mut bot, &due);
    assert!(bot.routing.route.is_none(), "keep_off drops what the check refuses");
    // From inside the disc (1.1 m off, a placer by its own trap): out is clear, in is not.
    let inside = trap + Vec3::new(-1.1, 0.0, 0.0);
    assert!(keeps_clear(&[inside, trap + Vec3::new(-2.5, 0.0, 0.0)], field.discs(), inside, OWN_TRAP_CLEAR_M));
    assert!(!keeps_clear(&[inside, trap + Vec3::new(-0.5, 0.0, 0.3)], field.discs(), inside, OWN_TRAP_CLEAR_M));
    // From 1.36 m (the bench's stuck guard), round it at 1.26 m: clear; at 0.85 m (inside the clearance, under the contact and
    // drift floor): not.
    let at136 = trap + Vec3::new(-1.36, 0.0, 0.0);
    let arc = |r: f32| -> Vec<Vec3> {
        std::iter::once(at136)
            .chain((0..=12).map(|k| {
                let a = std::f32::consts::PI * (1.0 - k as f32 / 12.0);
                trap + Vec3::new(r * a.cos(), 0.0, r * a.sin())
            }))
            .collect()
    };
    assert!(keeps_clear(&arc(1.26), field.discs(), at136, OWN_TRAP_CLEAR_M));
    // [#2081] A body nearer than the inside floor (0.85 m) walks out never nearer than it stands (the bench's tdm s7: 0.71 m from
    // its trap, every way out refused 464 times); in, it never does.
    let at071 = trap + Vec3::new(0.71, 0.0, 0.0);
    assert!(keeps_clear(&[at071, trap + Vec3::new(0.69, 0.0, 0.3), trap + Vec3::new(0.2, 0.0, 3.0)], field.discs(), at071, OWN_TRAP_CLEAR_M));
    assert!(!keeps_clear(&[at071, trap + Vec3::new(0.5, 0.0, 0.0)], field.discs(), at071, OWN_TRAP_CLEAR_M));
    assert!(!keeps_clear(&arc(0.85), field.discs(), at136, OWN_TRAP_CLEAR_M));
    // A route whose leg over the trap's spot runs on the floor above (1.2 to 2.0 m up), its legs walked one by one: clear, though
    // its points a metre apart would join the floors.
    let w3 = |x: f32, y: f32, z: f32| Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false };
    let above = Route::new(vec![w3(20.0, 0.0, 12.5), w3(21.0, 1.2, 12.0), w3(25.0, 2.0, 10.0), w3(30.0, 2.0, 10.0)]);
    let feet3 = Vec3::new(20.0, 0.0, 12.5);
    assert!(keeps_clear(&route_points(&above, feet3, f32::MAX), field.discs(), feet3, OWN_TRAP_CLEAR_M));
    // A route to a goal 1.3 m from the trap (a guard's spot by its own trap) is kept, and keep_off keeps it; a goal on the trap
    // (0.5 m) is not; a step toward that goal is still refused (it would step in).
    let start = Vec3::new(20.0, 0.0, 10.0);
    let to_guard = Route::new(vec![w3(20.0, 0.0, 10.0), w3(23.7, 0.0, 10.0)]);
    assert!(own_trap_route(&mut bot, start, Some(to_guard.clone()), 4_000, &s.tactics, false).is_some());
    let on_it = Route::new(vec![w3(20.0, 0.0, 10.0), w3(24.5, 0.0, 10.0)]);
    assert!(!route_keeps_clear(&route_points(&on_it, start, f32::MAX), field.discs(), start, Some(on_it.end()), OWN_TRAP_CLEAR_M));
    assert!(!step_keeps_clear(&field, trap + Vec3::new(-1.5, 0.0, 0.0), trap + Vec3::new(-0.9, 0.0, 0.0)));
    // A trap on another floor (2 m above) is no matter.
    assert!(keeps_clear(&[Vec3::new(15.0, 2.0, 10.0), Vec3::new(35.0, 2.0, 10.0)], field.discs(), Vec3::new(15.0, 2.0, 10.0), OWN_TRAP_CLEAR_M));
    // The side step (`STRAFE_CLEAR_M` long): onto the trap refused, away from it taken; with no trap, any.
    let by = trap + Vec3::new(-1.6, 0.0, 0.0);
    assert!(!step_keeps_clear(&field, by, by + Vec3::new(0.7, 0.0, 0.0)));
    assert!(step_keeps_clear(&field, by, by + Vec3::new(-0.7, 0.0, 0.0)));
    assert!(step_keeps_clear(&TrapField::default(), by, by + Vec3::new(0.7, 0.0, 0.0)));
}

/// [#2081] The own-trap guard, by mover: keys whose forecast path (the body's blend and a stop) comes within contact of a known
/// own trap while nearing it give way, whatever moved them (the walk, the side step, a sprint, a step back, a glide with no key);
/// a jump over it is legal, a landing on it is not; a body inside contact may leave; a trap on another floor is no matter.
#[test]
fn the_own_trap_guard_keeps_every_mover_out_of_contact() {
    use crate::v026g::drive::key;
    let kin = crate::v026g::bots::kin::Kinematics::default();
    // Facing +x (yaw 0 faces `kin::forward(0)`): the trap 1.2 m ahead along the facing.
    let yaw = 0.0;
    let [fx, fz] = crate::v026g::bots::kin::forward(yaw);
    let [lx, lz] = crate::v026g::bots::kin::forward(yaw + std::f32::consts::FRAC_PI_2);
    let feet = Vec3::ZERO;
    let ahead = |m: f32| Vec3::new(fx * m, 0.0, fz * m);
    let left = |m: f32| Vec3::new(lx * m, 0.0, lz * m);
    let still = [0.0, 0.0];
    let walking = [fx * 3.5, fz * 3.5];
    let guard = |velocity: [f32; 2], keys: u32, discs: &[Vec3], jumping: bool| {
        let discs: Vec<GuardDisc> = discs.iter().map(|&d| d.into()).collect();
        own_trap_guard(
            &GuardWalk { feet, velocity, yaw, turn: 0.0, keys, discs: &discs, jumping },
            |k| forecast(&kin, feet, velocity, yaw, 0.0, k, GUARD_HOLD_TICKS),
            |_| true,
        )
    };
    // The walk on toward a trap ahead: refused (no move key from rest, the brake at a walk). From rest two ticks of a key and a
    // stop carry the body about 0.3 m, at a walk about 0.9 m: the guard stops it short.
    assert_eq!(guard(still, key::FORWARD, &[ahead(0.8)], false), OwnTrapGuard::Swapped(0));
    assert_eq!(guard(walking, key::FORWARD, &[ahead(1.4)], false), OwnTrapGuard::Swapped(0), "let go: the glide stops short");
    assert!(matches!(guard(walking, key::FORWARD, &[ahead(1.1)], false), OwnTrapGuard::Braked(k) if k & key::BACK != 0), "the glide too: the brake");
    // Walking with the trap well ahead: clear (it stops short this tick).
    assert_eq!(guard(still, key::FORWARD, &[ahead(4.0)], false), OwnTrapGuard::Clear);
    // The fight's side step onto it: the walk without the side key.
    assert_eq!(guard(still, key::LEFT, &[left(0.8)], false), OwnTrapGuard::Swapped(0));
    assert_eq!(guard(still, key::FORWARD | key::LEFT, &[left(0.8)], false), OwnTrapGuard::Swapped(key::FORWARD));
    // A sprint toward it: refused; the step back (a retreat or a dodge) onto one behind: refused.
    assert_ne!(guard([fx * 4.96, fz * 4.96], key::FORWARD | key::SPRINT, &[ahead(1.7)], false), OwnTrapGuard::Clear);
    assert_eq!(guard(still, key::BACK, &[ahead(-0.8)], false), OwnTrapGuard::Swapped(0));
    // A glide with no move key (a sprint's carry past a route's end) into it: the brake.
    assert!(matches!(guard([fx * 4.96, fz * 4.96], 0, &[ahead(0.9)], false), OwnTrapGuard::Braked(k) if k & key::BACK != 0));
    // A jump over it is legal (the guard leaves the press alone); a landing within contact is not: the route's jump leg that
    // ends there breaks the clearance.
    assert_eq!(guard(walking, key::FORWARD | key::JUMP, &[ahead(0.5)], true), OwnTrapGuard::Clear);
    let trap = ahead(2.0);
    assert!(keeps_clear(&[feet, ahead(4.0)], &[Vec3::new(trap.x, 2.0, trap.z)], feet, OWN_TRAP_CLEAR_M), "over it, above");
    assert!(!keeps_clear(&[feet, ahead(2.2)], &[trap], feet, OWN_TRAP_CLEAR_M), "a landing 0.2 m from it");
    // Inside contact, leaving it: clear; on another floor: clear; none near: clear.
    assert_eq!(guard(still, key::BACK, &[ahead(0.4)], false), OwnTrapGuard::Clear);
    assert_eq!(guard(still, key::FORWARD, &[Vec3::new(fx, 2.0, fz)], false), OwnTrapGuard::Clear);
    assert_eq!(guard(still, key::FORWARD, &[], false), OwnTrapGuard::Clear);
}

#[test]
fn the_pass_rule_waits_for_a_richer_cell_ahead_and_places_here_otherwise() {
    // Nothing ahead to look at: here.
    assert_eq!(on_the_pass(Some(1.0), &[], 1.0), Pass::Here);
    // A cell ahead richer by more than the gain: wait for the richest one.
    assert_eq!(on_the_pass(Some(0.5), &[0.2, 2.0, 3.0, 1.0], 1.0), Pass::Wait(2));
    // By exactly the gain or less: here.
    assert_eq!(on_the_pass(Some(1.0), &[0.2, 2.0, 1.5], 1.0), Pass::Here);
    // No spot at the feet: a cell above the gain itself is waited for, a poor one is not.
    assert_eq!(on_the_pass(None, &[0.4, 1.5], 1.0), Pass::Wait(1));
    assert_eq!(on_the_pass(None, &[0.4, 0.9], 1.0), Pass::Here);
    // The first of equal cells is not preferred over a later richer one.
    assert_eq!(on_the_pass(Some(0.0), &[2.0, 2.0, 2.5], 1.0), Pass::Wait(2));
}

#[test]
fn the_pass_rule_is_validated_and_read_from_a_patch() {
    use crate::v026g::bots::tuning::{PassTuning, Tuning};
    assert_eq!(Tuning::default().traps.on_the_pass, PassTuning::default());
    assert_eq!(Tuning::default().traps.enemy_near_m, 20.0);
    assert_eq!(Tuning::all_off().traps.enemy_near_m, 50.0);
    let mut tuning = Tuning::all_off();
    tuning.traps.on_the_pass = PassTuning::default();
    tuning.validate().unwrap();
    tuning.traps.on_the_pass = PassTuning { route_ahead_m: 30.0, gain: 1.0 };
    assert!(tuning.validate().is_err(), "further than the route ahead the habit reads");
    tuning.traps.on_the_pass = PassTuning { route_ahead_m: 12.0, gain: -1.0 };
    assert!(tuning.validate().is_err());
    let patched = Tuning::parse(r#"{"traps":{"on_the_pass":{"route_ahead_m":8.0,"gain":0.5}}}"#).unwrap();
    assert_eq!(patched.traps.on_the_pass, PassTuning { route_ahead_m: 8.0, gain: 0.5 });
}

#[test]
fn the_ring_is_on_by_default_off_in_the_all_off_patch_and_validated() {
    assert_eq!(crate::v026g::bots::tuning::Tuning::default().traps.ring_m, 1.3);
    let mut tuning = crate::v026g::bots::tuning::Tuning::all_off();
    assert_eq!(tuning.traps.ring_m, 0.0);
    tuning.traps.ring_m = 1.3;
    tuning.validate().unwrap();
    tuning.traps.ring_m = 0.5;
    assert!(tuning.validate().is_err(), "inside the hard field");
    tuning.traps.ring_m = 9.0;
    assert!(tuning.validate().is_err(), "a ring this wide shuts the map");
}

#[test]
fn the_defaults_are_valid_and_the_team_counts_what_stands() {
    crate::v026g::bots::tuning::Tuning::all_off()
        .validate()
        .unwrap();
    let mut bad = crate::v026g::bots::tuning::Tuning::all_off();
    bad.traps.reach_m = 2.0;
    assert_eq!(bad.validate().unwrap_err(), "traps.reach_m");
    // A landing no pose reaches (the standing eye reaches 1.3 m with the ray's 2.0 m) is refused, not planned for.
    let mut far = crate::v026g::bots::tuning::Tuning::default();
    far.traps.press_landing_m = 1.2;
    assert!(far.validate().is_ok());
    far.traps.press_landing_m = 1.5;
    assert_eq!(far.validate().unwrap_err(), "traps.press_landing_m");
    far.traps.press_landing_m = 0.5;
    assert_eq!(far.validate().unwrap_err(), "traps.press_landing_m");
}

/// [A324] The camper trap job is on by default and off in the all-off arm; the sends after a holder's death are gone (the
/// old keys are no tuning's).
#[test]
fn the_camper_job_is_on_by_default_and_the_sends_after_a_death_are_gone() {
    use crate::v026g::bots::tuning::Tuning;
    assert!(Tuning::default().traps.camper_job.is_some());
    assert!(Tuning::all_off().traps.camper_job.is_none());
    assert!(Tuning::patched(serde_json::json!({"traps": {"at_defeated": {}}})).is_err());
    assert!(Tuning::patched(serde_json::json!({"traps": {"at_cleared": {}}})).is_err());
}

/// The eye of a pose at the pitch a look down has (`view::eye_height`, up positive).
fn eye_at(feet: Vec3, crouched: bool, speed: f32, pitch_down: f32) -> Vec3 {
    feet + Vec3::new(0.0, crate::v026g::bots::view::eye_height(crouched, speed, -pitch_down), 0.0)
}

/// The steepest look lands 0.85 m out standing and 0.55 m crouched and still: on the trigger's 0.6 m of the
/// placer's own foot. The look that [`press_look`] picks lands where it was asked, from either pose and from a
/// floor higher or lower than the feet (a ramp, a stair), with the head ray inside its 2.0 m, and the landing
/// [`landing`] predicts from the pose at the press is as far.
#[test]
fn the_press_look_lands_where_asked_from_a_standing_or_a_crouched_eye_on_a_level_floor_or_not() {
    let (feet, yaw) = (Vec3::new(10.0, 0.0, 4.0), kin::yaw_of([1.0, 0.0]));
    for (crouched, steepest_m) in [(false, 0.85), (true, 0.55)] {
        let eye = eye_at(feet, crouched, 0.0, LOOK_DOWN);
        let at = landing(eye, yaw, -LOOK_DOWN, 0.0).expect("lands");
        assert!(
            (at.distance_xz(feet) - steepest_m).abs() < 0.03 && at.distance_xz(feet) < TRIGGER_M + 0.3,
            "crouched {crouched}: the steepest look lands {} m out",
            at.distance_xz(feet)
        );
        // The floor 0.15 m above the feet, level, below (a standing eye reaches 0.15 m down, a crouched 0.3 m).
        for floor in [0.15, 0.0, if crouched { -0.3 } else { -0.15 }] {
            let look = press_look(crouched, 1.1, -floor).expect("a look reaches 1.1 m");
            assert!(look.pitch.0 <= LOOK_DOWN && look.run_m >= 1.1 && look.run_m < 1.25, "{look:?}");
            let eye = eye_at(feet, crouched, 0.0, look.pitch.0);
            let at = landing(eye, yaw, look.pitch.view(), floor).expect("lands");
            assert!((at.distance_xz(feet) - look.run_m).abs() < 1e-3, "{at:?} {look:?}");
            assert!((eye.y - floor) / look.pitch.0.sin() <= PLACE_RAY_M - RAY_MARGIN_M + 1e-3);
            // Within the press slack it lands about where asked, farther if flatter.
            let flatter = look.pitch.0 - PRESS_SLACK;
            let slack = landing(eye_at(feet, crouched, 0.0, flatter), yaw, -flatter, floor);
            assert!(slack.is_some_and(|at| at.distance_xz(feet) >= look.run_m - 1e-3), "{slack:?}");
        }
    }
    // A distance no look reaches: the head ray of 2.0 m runs out before the floor; a floor too far below.
    assert_eq!(press_look(true, 1.8, 0.0), None);
    assert_eq!(press_look(false, 3.0, 0.0), None);
    assert_eq!(press_look(true, 1.1, 1.2), None, "a stair 1.2 m down is not reached from a crouch");
    assert_eq!(press_look(false, 1.1, 0.3), None, "nor a floor 0.3 m down from a standing eye: the ray runs out");
}

/// The guarantee of the press: whatever the pose, the speed, the yaw and the floor, a press made where
/// [`press_of`] says `Ready` lands at least `press_landing_m` from the feet at the release, which is two inputs on with
/// the pose held and the view at most the slack steeper (the aim ends the slack; 3 m/s, eight yaws).
#[test]
fn every_ready_press_lands_a_metre_from_the_feet_at_the_release() {
    let t = TrapTuning::default();
    let min_m = t.press_landing_m;
    let mut presses = 0;
    for crouched in [false, true] {
        for floor in [0.2, 0.0, if crouched { -0.3 } else { -0.15 }] {
            for k in 0..8 {
                let yaw = std::f32::consts::TAU * k as f32 / 8.0;
                let d = dir(yaw);
                let feet = Vec3::new(5.0, 0.0, 5.0);
                let look = press_look(crouched, wanted_m(&t, min_m), -floor).expect("a look");
                // The view comes to the press anywhere in the band round the aim.
                for step in 0..=8 {
                    let down = look.pitch.0 - PRESS_SLACK + PRESS_SLACK * 2.0 * step as f32 / 8.0;
                    // The bot's check at the press tick: the feet two inputs on at 3 m/s, the view a slack steeper.
                    let lead = Vec3::new(3.0 * d[0] * RELEASE_LEAD_S, 0.0, 3.0 * d[1] * RELEASE_LEAD_S);
                    let released = feet + lead;
                    let checked = (down + PRESS_SLACK).min(LOOK_DOWN);
                    let landed = landing(eye_for(released, yaw, crouched, -checked), yaw, -checked, floor);
                    if press_of(&t, landed, released, true, Vec::new) != Press::Ready {
                        continue;
                    }
                    presses += 1;
                    // What happens: the view is anywhere from `down` to `down + slack`.
                    for extra in [0.0, PRESS_SLACK / 2.0, PRESS_SLACK] {
                        let at_release = (down + extra).min(LOOK_DOWN);
                        let at = landing(eye_for(released, yaw, crouched, -at_release), yaw, -at_release, floor)
                            .expect("lands");
                        assert!(
                            at.distance_xz(released) >= min_m - 1e-3,
                            "crouched {crouched} floor {floor} yaw {k}: {} m at {at_release}",
                            at.distance_xz(released)
                        );
                    }
                }
            }
        }
    }
    assert!(presses > 100, "{presses} presses");
}

/// The reasons the press waits, in the order they are judged, and the landing rule's three: too near the feet, on the
/// route ahead (unless the bot stays), nowhere.
#[test]
fn a_press_waits_for_the_landing_and_the_steepness_and_says_why() {
    let t = TrapTuning::default();
    let feet = Vec3::ZERO;
    let route = || -> Vec<Vec3> { (0..=12).map(|k| Vec3::new(k as f32, 0.0, 0.0)).collect() };
    let far = Some(Vec3::new(0.0, 0.0, 1.2));
    assert_eq!(press_of(&t, far, feet, false, route), Press::Ready);
    assert_eq!(press_of(&t, Some(Vec3::new(0.0, 0.0, 0.7)), feet, false, route), Press::Wait(Why::TooNear));
    assert_eq!(press_of(&t, None, feet, false, route), Press::Wait(Why::NoFloor));
    assert_eq!(
        press_of(&t, Some(Vec3::new(3.0, 0.0, 0.4)), Vec3::new(3.0, 0.0, 1.6), false, route),
        Press::Wait(Why::OnRoute)
    );
    // A bot that stays has no route to keep off (the route is not even read); the feet are still kept clear.
    let never = || -> Vec<Vec3> { panic!("a bot that stays reads no route") };
    assert_eq!(press_of(&t, Some(Vec3::new(3.0, 0.0, 1.2)), Vec3::new(3.0, 0.0, 0.0), true, never), Press::Ready);
    assert_eq!(press_of(&t, Some(Vec3::new(0.0, 0.0, 0.5)), feet, true, never), Press::Wait(Why::TooNear));
    // The step: on the yaw and the look but a bad landing, no key and the reason kept; a good one, the key.
    let looking = State::Looking { yaw: 1.0, spot: Vec3::ZERO, since: 1_000, last: None };
    let aim = |press| Aim::Look { pitch: Down(0.7), press };
    let wait = Tick { aim: aim(Press::Wait(Why::TooNear)), ..tick(1_100, 1.0, -0.7, true) };
    let (state, out) = step(looking, wait, &t);
    assert!(!out.key_down && matches!(state, State::Looking { last: Some(Why::TooNear), .. }));
    let go = Tick { aim: aim(Press::Ready), ..wait };
    let (down, out) = step(looking, go, &t);
    assert!(out.key_down && matches!(down, State::Down { crouched: false, .. }));
    // A flatter look than the aim minus the slack is not on, nor one steeper than the aim plus it (still slewing).
    for pitch in [-0.6, -0.76] {
        let (state, out) = step(looking, Tick { pitch, ..go }, &t);
        assert!(!out.key_down && matches!(state, State::Looking { last: Some(Why::Pitch), .. }), "{pitch}");
    }
    // Not on the yaw yet.
    let (state, _) = step(looking, Tick { yaw: 2.0, ..go }, &t);
    assert!(matches!(state, State::Looking { last: Some(Why::Yaw), .. }));
    // The pose of the press is held through the release.
    let on = TrapTuning::default();
    let (_, out) = step(looking, Tick { crouched: true, ..go }, &on);
    assert_eq!(out.hold_crouch, Some(true));
    let (_, out) = step(State::Down { yaw: 1.0, spot: Vec3::ZERO, crouched: true }, go, &on);
    assert_eq!((out.hold_crouch, out.ended), (Some(true), Some(Ended::Placed)));
    // Every look ends once, with the last thing that kept it back.
    let stuck = State::Looking { yaw: 1.0, spot: Vec3::ZERO, since: 1_000, last: Some(Why::OnRoute) };
    let late = Tick { now: 1_000 + t.look_ms + 1, ..wait };
    let (state, out) = step(stuck, late, &t);
    assert_eq!(out.ended, Some(Ended::GaveUp(Some(Why::OnRoute))));
    assert!(matches!(state, State::Cooling { .. }));
    let (_, out) = step(looking, Tick { calm: false, ..go }, &t);
    assert_eq!(out.ended, Some(Ended::CalledAway));
    let mut outcomes = LookOutcomes::default();
    for ended in [Ended::Placed, Ended::CalledAway, Ended::GaveUp(Some(Why::TooNear)), Ended::GaveUp(None)] {
        outcomes.record(ended);
    }
    assert_eq!(outcomes.looks(), 4);
    assert!(outcomes.line().starts_with("looks 4: placed 1, called away 1, gave up 2 ("), "{}", outcomes.line());
}

#[test]
fn the_candidates_lie_where_the_look_reaches_for_their_own_floor() {
    let s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    let tuning = TrapTuning::default();
    let feet = Vec3::new(30.0, 0.0, 10.0);
    let not_spawn = |_: Vec3| false;
    let lanes = lanes_at(Vec3::new(33.0, 0.0, 10.0), 6, 100_000);
    let wanted = wanted_m(&tuning, 1.0);
    let look = press_look(true, wanted, 0.0).unwrap();
    let chosen = choose(&Search {
        reach_m: look.run_m,
        press: Some((true, wanted)),
        ..search(&s, &tuning, feet, &lanes, &not_spawn)
    })
    .expect("a spot");
    assert!((chosen.spot.distance_xz(feet) - look.run_m).abs() < 1e-3, "{chosen:?}");
}

/// [A309] The forward rule: a spot nearer home than `min_share` of the way to the enemy's home is refused, one past it taken;
/// without the rule or without homes the spot is the same as before.
#[test]
fn a_spot_short_of_the_middle_is_refused_with_the_forward_rule() {
    let (own, enemy) = (Vec3::new(0.0, 0.0, 10.0), Vec3::new(100.0, 0.0, 10.0));
    assert!((forward_share(own, enemy, Vec3::new(25.0, 0.0, 10.0)) - 0.25).abs() < 1e-4);
    assert!((forward_share(own, enemy, Vec3::new(50.0, 0.0, 10.0)) - 0.5).abs() < 1e-4);
    let s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    let tuning = t();
    let not_spawn = |_: Vec3| false;
    // The enemy's lane by the bot; the bot at a third of the way: no spot with the rule, the same spot without it.
    let feet = Vec3::new(30.0, 0.0, 10.0);
    let lanes = lanes_at(Vec3::new(33.0, 0.0, 10.0), 6, 100_000);
    let free = choose(&search(&s, &tuning, feet, &lanes, &not_spawn)).expect("a spot");
    assert_eq!(choose(&search(&s, &tuning, feet, &lanes, &not_spawn)), Some(free), "no homes: as before");
    let short = choose(&Search {
        homes: Some((Vec3::new(0.0, 0.0, 10.0), Vec3::new(100.0, 0.0, 10.0), 0.5)),
        ..search(&s, &tuning, feet, &lanes, &not_spawn)
    });
    assert!(short.is_none(), "{short:?}");
    // Past the middle: the spot is taken.
    let feet = Vec3::new(60.0, 0.0, 10.0);
    let lanes = lanes_at(Vec3::new(63.0, 0.0, 10.0), 6, 100_000);
    let past = choose(&Search {
        homes: Some((Vec3::new(0.0, 0.0, 10.0), Vec3::new(100.0, 0.0, 10.0), 0.5)),
        ..search(&s, &tuning, feet, &lanes, &not_spawn)
    });
    assert!(past.is_some_and(|c| forward_share(Vec3::new(0.0, 0.0, 10.0), Vec3::new(100.0, 0.0, 10.0), c.spot) >= 0.5), "{past:?}");
}

/// A bot that plays alone does not wait at its job's point for a trap it cannot lay: it is let go when the room's limit is full, when
/// its health is too low, and after a few seconds there, and not sent to that place again. A team's bot waits, as ever.
#[test]
fn a_player_alone_does_not_wait_at_a_campers_way() {
    use crate::v026g::bots::know::{CamperHold, CamperTrap, CamperTrapKind, CamperTrapState, SeenRefusals, TeamKnowledge};
    use crate::v026g::bots::Assignment;
    use crate::v026g::bots::plays::TargetRef;
    use crate::v026g::bots::threat::HeldLine;
    let t = TrapTuning::default();
    let (held, at) = (Vec3::new(42.0, 0.0, 10.0), Vec3::new(30.0, 0.0, 10.0));
    let line = HeldLine::for_test(7, 1, held, &[], Some(1_000));
    // A bot of `health` at the point for `ms`, passes 500 ms apart: when it was let go, and the places asked no more.
    let waits = |mode: Mode, traps_left: Option<usize>, health: f32, ms: u32| {
        let mut s = Scenario::field(mode);
        s.bot(0, 0, at).health = health;
        s.bot(1, 1, held);
        let side = s.view.places[0].side;
        let mut bot = Bot::new(1, 0, side, None, &crate::v026g::bots::tuning::Tuning::default());
        bot.playing.assignment =
            Some(Assignment { kind: PlayKind::TrapSpot, target: TargetRef::ThreatSpot(7), slot: None, score: 1.0, since: 1_000, reason: "test" });
        let mut bots = [Some(bot)];
        let mut k = TeamKnowledge::default();
        k.trapping.camper_traps.push(CamperTrap {
            spot: 7,
            shooter: 1,
            held,
            at,
            kind: CamperTrapKind::Job,
            state: CamperTrapState::Sent { placer: 0, since: 1_000, placed_before: 0, there: None },
            hold: CamperHold::Held,
            seen: SeenRefusals::default(),
        });
        let let_go = (1_000..=1_000 + ms).step_by(500).find(|&now| {
            camper_tick(&ScopeBots::of(Scope::whole(side), &mut bots), (&mut k, &mut Vec::new()), &s.view, &s.tactics, &t, side, traps_left, std::slice::from_ref(&line), now, 500, &mut Vec::new());
            camper_point(&k, 0).is_none()
        });
        (let_go, k.trapping.camper_no_way)
    };
    let (lone, team) = (Mode::Lone(LoneMode::FreeForAll), Mode::Teams(TeamMode::TeamDeathmatch));
    assert_eq!(waits(lone, Some(1), 1.0, 20_000), (Some(9_500), vec![7]), "it goes, and is not sent there again");
    assert_eq!(waits(lone, Some(0), 1.0, 20_000), (Some(1_000), vec![]), "the room has all its traps");
    assert_eq!(waits(lone, Some(1), t.min_health - 0.05, 20_000), (Some(1_000), vec![]), "the habit would refuse it");
    assert_eq!(waits(team, None, 1.0, 20_000), (None, vec![]));
}

/// The spawn points of a match of `sides` on the tests' field with one point, of `team`, at `at`.
fn spawns_at(at: Vec3, team: i32, sides: survarium::v026g::maps::Sides) -> MatchSpawns {
    use crate::v026g::bots::tactics::tests::field_with;
    let world = field_with(|map| {
        map.spawns.truncate(1);
        (map.spawns[0].position, map.spawns[0].team) = (at, team);
    });
    MatchSpawns::of(&world, sides.into())
}

/// Whether a bot with a trap plans one on the enemies' lane beside it, by its mode and whether its play has it stay there: a team's
/// does either way, a bot that plays alone only on its walk past (a trap beside its stay would guard it).
#[test]
fn a_player_alone_lays_no_trap_beside_a_place_it_stays_at() {
    use crate::v026g::bots::side_states::SideStates;
    use crate::v026g::bots::tuning::{CrewTunings, Tuning};
    let mut tuning = Tuning::default();
    tuning.traps.chance = 1.0;
    tuning.skill.tactics = None;
    let plans = |mode: Mode, stays: bool| {
        let mut s = Scenario::field(mode);
        let me = s.bot(0, 0, Vec3::new(30.0, 0.0, 10.0)).clone();
        let mut bot = Bot::new(1, 0, me.side, None, &tuning);
        bot.features.traps.habit = Habit::carry(TrapKit { count: 1, key: 1 });
        bot.set_intent(if stays { Intent::stay() } else { Intent::to(Vec3::new(36.0, 0.0, 30.0), Pace::Run) });
        let mut sides = SideStates::new(&[(me.side, true)], CrewTunings::new(Arc::new(tuning.clone())));
        let state = sides.of_mut(me.scope());
        let lanes = lanes_at(Vec3::new(33.0, 0.0, 10.0), 6, 100_000);
        state.knowledge.enemies.humans = lanes.clone();
        state.features.traps.lanes = lanes;
        let due = Due { now: 100_000, view: &s.view, me: &me, tactics: &s.tactics, tuning: &tuning };
        think(&mut bot, &due, &Default::default(), state, 0, &mut Vec::new());
        matches!(bot.features.traps.habit.state(), State::Looking { .. })
    };
    let (team, lone) = (Mode::Teams(TeamMode::TeamDeathmatch), Mode::Lone(LoneMode::FreeForAll));
    assert_eq!([(team, true), (team, false), (lone, false), (lone, true)].map(|(mode, stays)| plans(mode, stays)), [true, true, true, false]);
}

/// A placer that walked on since it chose its spot asks again at the press: no trap is let go of where it may come to lie within
/// the clear radius of a solo point, the landing's own error counted. Two teams' press asks nothing of their spawn points.
#[test]
fn a_press_that_may_land_at_a_solo_point_waits() {
    use crate::v026g::bots::match_spawns::LONE_CLEAR_M;
    use survarium::v026g::maps::{SOLO_TEAM, Sides};
    let t = TrapTuning::default();
    let feet = Vec3::new(30.0, 0.0, 10.0);
    let wanted = wanted_m(&t, t.press_landing_m);
    let look = press_look(false, wanted, 0.0).expect("a look");
    let spot = feet + Vec3::new(dir(0.0)[0] * look.run_m, 0.0, dir(0.0)[1] * look.run_m);
    let mut s = Scenario::field(Mode::Lone(LoneMode::FreeForAll));
    let me = PlaceView { yaw: 0.0, pitch: look.pitch.view(), ..s.bot(0, 0, feet).clone() };
    let mut bot = Bot::new(1, 0, me.side, None, &crate::v026g::bots::tuning::Tuning::default());
    bot.features.traps.habit = Habit::carry(TrapKit { count: 1, key: 1 });
    bot.features.traps.habit.plan(0.0, spot, 1_000);
    let press = |spawns: &MatchSpawns| match aim_of(&bot, &me, false, &t, None, spawns) {
        Aim::Look { press, .. } => press,
        other => panic!("{other:?}"),
    };
    // Ahead of the feet: the landing's own few centimetres off the spot are on the same line, so the point lies to its side.
    let beside = |m: f32| spawns_at(spot + Vec3::new(dir(0.0)[1] * m, 0.0, -dir(0.0)[0] * m), SOLO_TEAM, Sides::Own);
    assert_eq!(press(&beside(LONE_CLEAR_M - 0.2)), Press::Wait(Why::AtSpawn));
    assert_eq!(press(&beside(LONE_CLEAR_M + PROMISE_MARGIN_M - 0.2)), Press::Wait(Why::AtSpawn), "it may land nearer");
    assert_eq!(press(&beside(LONE_CLEAR_M + PROMISE_MARGIN_M + 0.2)), Press::Ready);
    assert_eq!(press(&spawns_at(spot, 0, Sides::Teams)), Press::Ready);
}

/// A292 S1: with `lanes: enemies` the trap map takes every enemy the team sensed itself, bot or human; a mate, a cheat or a
/// report too vague for a cell does not count, and the humans' lanes are not touched.
#[test]
fn the_trap_lanes_take_every_sensed_enemy() {
    use crate::v026g::bots::know::{CheatKind, Source};
    let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
    s.bot(1, 1, Vec3::new(20.0, 0.0, 10.0));
    s.human(2, 1, Vec3::new(30.0, 0.0, 10.0));
    s.bot(3, 0, Vec3::new(40.0, 0.0, 10.0));
    let track = |who, x: f32, source, error_m| Track {
        who,
        at: Vec3::new(x, 0.0, 10.0),
        error_m,
        time: 1_000,
        source,
        sight_since: None,
        last_seen: None,
        notice_ms: 0,
        own: None,
        missed: None,
        held_until: 0,
    };
    let tracks = [
        track(1, 20.0, Source::Seen, 0.5),
        track(2, 30.0, Source::Heard, 2.0),
        track(3, 40.0, Source::Seen, 0.5),
        track(1, 90.0, Source::Cheat(CheatKind::Radar), 0.0),
        track(2, 70.0, Source::Heard, 20.0),
    ];
    let mut lanes = HumanLanes::default();
    learn_enemy_lanes(&mut lanes, Side::FIRST, &s.view, tracks.iter());
    let mut who: Vec<_> = lanes.humans.iter().map(|h| h.who).collect();
    who.sort_unstable();
    assert_eq!(who, vec![1, 2], "{lanes:?}");
    assert!(lanes.humans.iter().all(|h| h.cells.len() == 1), "{lanes:?}");
    assert!(presence(&lanes, Vec3::new(21.0, 0.0, 10.0), 1_000) > 0.5);
    assert_eq!(presence(&lanes, Vec3::new(90.0, 0.0, 10.0), 1_000), 0.0);
    let tuning = crate::v026g::bots::tuning::Tuning::default().traps;
    assert!(tuning.check().is_ok());
}

/// A292 S2: `sensed_near` keeps a far enemy sensed lately from the enemy gate; a near one still stops it.
#[test]
fn sensed_near_lets_a_far_sound_pass_the_gate() {
    use crate::v026g::bots::know::Source;
    use crate::v026g::bots::tuning::SensedNear;
    let mut tuning = crate::v026g::bots::tuning::Tuning::default().traps;
    assert_eq!(tuning.sensed_near, SensedNear::default(), "on by default (A292)");
    let quiet = (tuning.enemy_quiet_s * 1000.0) as u32;
    let at = |x: f32| Track {
        who: 1,
        at: Vec3::new(x, 0.0, 0.0),
        error_m: 5.0,
        time: 99_000,
        source: Source::Heard,
        sight_since: None,
        last_seen: None,
        notice_ms: 0,
        own: None,
        missed: None,
        held_until: 0,
    };
    let lately = |tuning: &TrapTuning, x: f32| sensed_lately(tuning, &at(x), Vec3::ZERO, 100_000, quiet);
    assert!(!sensed_lately(&tuning, &at(30.0), Vec3::ZERO, 99_000 + quiet, quiet), "not lately");
    assert!(!lately(&tuning, 150.0));
    assert!(lately(&tuning, 30.0));
    assert!(tuning.check().is_ok());
    tuning.sensed_near = SensedNear { within_m: 0.0 };
    assert!(tuning.check().is_err(), "no range");
}

/// A324: the client's trap is armed at once and takes its placer's foot within 0.6 m, so the press waits while the landing
/// lies on the body's own way over the next second (`press_clear`), as the walker caught 0.3 s after its press in the F2 run
/// (2.3 m/s, its landing about 1.1 m ahead); a landing aside or behind, or a standing body, presses.
#[test]
fn the_press_waits_while_the_landing_lies_on_the_bodys_own_way() {
    let clear = Some(t().press_clear);
    let feet = Vec3::new(0.0, 0.0, 0.0);
    let walking = [2.3, 0.0];
    let none = Vec::new;
    assert!(!clears_own_path(clear, feet, walking, Vec3::new(1.1, 0.0, 0.1), none), "straight ahead");
    assert!(!clears_own_path(clear, feet, walking, Vec3::new(0.8, 0.0, 0.8), none), "45 deg ahead: 0.8 m off the way");
    assert!(clears_own_path(clear, feet, walking, Vec3::new(0.3, 0.0, 1.1), none), "aside");
    assert!(clears_own_path(clear, feet, walking, Vec3::new(-1.1, 0.0, 0.2), none), "behind");
    assert!(clears_own_path(clear, feet, [0.0, 0.0], Vec3::new(1.1, 0.0, 0.0), none), "standing");
    assert!(clears_own_path(None, feet, walking, Vec3::new(1.1, 0.0, 0.1), none), "off: the old press");
    // A route that turns: 1 m on along +x, then towards +z, where the trap lies aside of the straight line.
    let turning = || vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 1.0), Vec3::new(1.0, 0.0, 2.0)];
    let aside = Vec3::new(0.3, 0.0, 1.2);
    assert!(clears_own_path(clear, feet, walking, aside, none), "clear of the straight line");
    assert!(!clears_own_path(clear, feet, walking, aside, turning), "on the route's turn");
    let far_on = || vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0), Vec3::new(3.0, 0.0, 0.0), Vec3::new(4.0, 0.0, 0.0), Vec3::new(5.0, 0.0, 0.0), Vec3::new(6.0, 0.0, 1.2)];
    assert!(clears_own_path(clear, feet, walking, Vec3::new(6.0, 0.0, 1.2), far_on), "past the second's reach");
    let mut tuning = t();
    assert!(tuning.check().is_ok());
    tuning.press_clear = PressClear { clear_m: 0.5, sweep_s: 1.0 };
    assert!(tuning.check().is_err(), "inside the client's trigger");
}

/// A292 S4a: the swept path is the body's own, from its feet along its velocity for `sweep_s`.
#[test]
fn the_swept_path_is_the_feet_along_the_velocity() {
    let feet = Vec3::new(0.0, 0.0, 0.0);
    // Walking along x at 3 m/s: a trap 2 m ahead and 0.5 m aside lies 0.5 m off the next second's path.
    assert!((swept_m(feet, [3.0, 0.0], 1.0, Vec3::new(2.0, 0.0, 0.5)) - 0.5).abs() < 1e-4);
    // Behind the feet: its distance to the feet.
    assert!((swept_m(feet, [3.0, 0.0], 1.0, Vec3::new(-1.0, 0.0, 0.0)) - 1.0).abs() < 1e-4);
    // Standing: the feet alone.
    assert!((swept_m(feet, [0.0, 0.0], 1.0, Vec3::new(0.0, 0.0, 1.2)) - 1.2).abs() < 1e-4);
}

/// [A324] The client's rule for where a released trap lies: on flat ground the head ray's hit; on a slope steeper than
/// 30 deg, on a known trap's sensor, or with no ground within 2.0 m, nothing (and why).
#[test]
fn a_trap_lies_where_the_client_puts_it_or_nowhere() {
    let quad = |y0: f32, y1: f32| {
        let (a, b, c, d) =
            (Vec3::new(-10.0, y0, -10.0), Vec3::new(10.0, y1, -10.0), Vec3::new(10.0, y1, 10.0), Vec3::new(-10.0, y0, 10.0));
        [[a, b, c], [a, c, d]]
    };
    let flat = mapdata::RayTree::from_corners(quad(0.0, 0.0));
    let eye = Vec3::new(0.0, 1.6, 0.0);
    // 1.0 rad down from 1.6 m: the ray meets the floor 1.90 m out along it (0.9 rad would need 2.04 m, past the reach).
    let pitch = -1.0;
    let at = client_landing(&flat, eye, 0.0, pitch, &[]).expect("flat ground within reach");
    assert!(at.y.abs() < 1e-3, "{at:?}");
    let run = 1.6 / pitch.tan().abs();
    let d = dir(0.0);
    assert!(at.distance_xz(Vec3::new(d[0] * run, 0.0, d[1] * run)) < 1e-3, "{at:?}");
    // The old plane guess lands at the same point on flat ground.
    let plane = landing(eye, 0.0, pitch, 0.0).unwrap();
    assert!(plane.distance_xz(at) < 1e-3);
    // A slope of 45 deg (rise 20 m over 20 m): refused; one of 20 deg: placed.
    assert_eq!(client_landing(&mapdata::RayTree::from_corners(quad(-10.0, 10.0)), eye, 0.0, -1.2, &[]), Err(Why::Slope));
    let gentle = 20.0 * 20f32.to_radians().tan();
    assert!(client_landing(&mapdata::RayTree::from_corners(quad(-gentle / 2.0, gentle / 2.0)), eye, 0.0, -1.2, &[]).is_ok());
    // On an armed trap's sensor: refused; 0.7 m off it: placed.
    assert_eq!(client_landing(&flat, eye, 0.0, pitch, &[at + Vec3::new(0.3, 0.0, 0.0)]), Err(Why::OnTrap));
    assert!(client_landing(&flat, eye, 0.0, pitch, &[at + Vec3::new(0.0, 0.0, 0.7)]).is_ok());
    // A look too flat for the 2.0 m ray to reach the floor: nothing.
    assert_eq!(client_landing(&flat, eye, 0.0, -0.3, &[]), Err(Why::NoFloor));
    assert_eq!(landing(eye, 0.0, -0.3, 0.0), None);
}

/// [A324, from fx-gear-2's A318] The way back to a spot: on an open field the way from home is about straight, so the points
/// lie 6, 9, ... 18 m before the spot, on the side of home; a way shorter than `near_m` gives none.
#[test]
fn the_way_back_to_a_spot_is_the_stretch_before_it() {
    let s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    let j = crate::v026g::bots::tuning::CamperJob::default();
    let (home, spot) = (Vec3::new(10.0, 0.0, 10.0), Vec3::new(50.0, 0.0, 10.0));
    let points = approach_points(&s.tactics, home, spot, &j);
    assert_eq!(points.len(), ((j.far_m - j.near_m) / j.step_m) as usize + 1, "{points:?}");
    // The way is straight for its last 18 m (round the wall's end at z 25 before that): there each point lies its metres back.
    for (k, at) in points.iter().enumerate().filter(|&(k, _)| j.near_m + j.step_m * k as f32 <= 18.0) {
        let d = at.distance_xz(spot);
        let want = j.near_m + j.step_m * k as f32;
        assert!((d - want).abs() < 1.5, "point {k} {at:?}: {d} m from the spot, want about {want}");
        assert!(at.x < spot.x, "on home's side: {at:?}");
    }
    assert!(approach_points(&s.tactics, Vec3::new(46.0, 0.0, 10.0), spot, &j).is_empty());
}

/// [bot traps] A held place in a zone on all match, one on no floor: told why at once, with no route search; one with a way
/// gives its way.
#[test]
fn a_held_place_with_no_way_is_told_why_with_no_search() {
    let world = crate::v026g::bots::tactics::tests::field_with(|map| {
        map.zones.push(mapdata::Zone {
            kind: mapdata::ZoneKind::Damage,
            name: "core".into(),
            team: -1,
            position: Vec3::new(20.0, 1.0, 33.0),
            protection: None,
            damage_type: "electric".into(),
            damage: None,
            shapes: vec![mapdata::Shape {
                kind: mapdata::ShapeKind::Box,
                center: Vec3::new(20.0, 1.0, 33.0),
                rotation: mapdata::Rotation::IDENTITY,
                half: Vec3::new(3.0, 1.0, 3.0),
            }],
        });
    });
    let tactics = crate::v026g::bots::tactics::Tactics::new(world, 1.0);
    let home = Vec3::new(75.0, 0.0, 10.0);
    let searches = super::super::path::searches().searches;
    assert_eq!(approach_way(&tactics, home, Vec3::new(20.0, 0.0, 33.0)).err(), Some(NoWayIn::BehindFixedZone));
    assert_eq!(approach_way(&tactics, home, Vec3::new(1_000.0, 0.0, 1_000.0)).err(), Some(NoWayIn::NoFloor));
    assert_eq!(super::super::path::searches().searches, searches, "no route search");
    assert!(approach_way(&tactics, home, Vec3::new(30.0, 0.0, 35.0)).is_ok());
    assert_eq!(NoWayIn::BehindFixedZone.words(), "his place is on or behind a zone on all match");
}

/// [Rudnya perch] The live case on the real map (Rudnya, `level_01/day_4`; match 7dac39d8): the camper job found "no way
/// to his place with the zones that switch off" for the perch at (-39.1, 29.3, 15.5) and (-42.4, 26.5, 11.1), where only
/// the human ever stood. From the spawn of each side nearest the place (the job's `nearest_home`), with the defaults and the
/// map's anomalies attached: one ask of the old cap's floors (`ROUTE_ALL_MATCH_SLICE`, 24,000: the old whole search) is not
/// over, the camper pass's second ask ends with the way, and it is the way of one whole search (`approach_way`).
///
/// ```text
/// SRP_MAPDATA_DIR=<dir> SRP_GAME_DATA=<server-game-data.db> [SRP_BENCH_GRID_CACHE=<dir> SRP_BENCH_GRID_MEMO=use] \
///   cargo test -p match-server --lib rudnya_perch -- --ignored --nocapture --test-threads=1
/// ```
#[test]
#[ignore = "needs the private map files (SRP_MAPDATA_DIR, SRP_GAME_DATA)"]
fn rudnya_perch_way_in_is_found_in_the_second_camper_pass() {
    use crate::v026g::bots::tactics::{AllMatchAsk, ROUTE_ALL_MATCH_SLICE, Tactics};
    let Some(dir) = crate::v026g::bots::tests::real_maps::dir() else {
        eprintln!("skipping: SRP_MAPDATA_DIR is not set");
        return;
    };
    let defaults = crate::v026g::bots::tuning::Tuning::default();
    let bytes = std::fs::read(dir.join(mapdata::format::file_name("level_01/day_4"))).unwrap();
    let map_file = {
        let mut digest = mapdata::digest::Digest::new();
        digest.bytes(&bytes);
        digest.finish()
    };
    let map = mapdata::MapData::from_bytes(&bytes).unwrap();
    let extras = mapdata::GridExtras {
        wall_clearance: defaults.needs_wall_clearance(),
        open_sides: defaults.needs_open_sides(),
        pull_hold: None,
        pull_walk: true,
        walker_shapes: true,
    };
    let world = std::sync::Arc::new(crate::v026g::bots::tests::grid_cache::world(
        map,
        map_file,
        mapdata::CELL,
        defaults.grid_body(),
        extras,
    ));
    let mut tactics = Tactics::new(
        world.clone(),
        crate::v026g::bots::hazards::Marking::of(&defaults.hazard),
    );
    let mut anomalies = crate::v026g::bots::anomalies::Anomalies::new(&world.map, 0);
    anomalies.advance(0);
    tactics.hazards.attach(anomalies);
    let grid = &world.grid;
    for spot in [Vec3::new(-39.1, 29.3, 15.5), Vec3::new(-42.4, 26.5, 11.1)] {
        for side in 0..2 {
            let home = world
                .map
                .spawns
                .iter()
                .filter(|s| s.team == side)
                .map(|s| s.position)
                .min_by(|a, b| a.distance_xz(spot).total_cmp(&b.distance_xz(spot)))
                .unwrap();
            let whole = approach_way(&tactics, home, spot).expect("a way in");
            let goal_floor = crate::v026g::bots::path::goal_floor;
            let (from, to) = (
                goal_floor(grid, home).unwrap(),
                goal_floor(grid, spot).unwrap(),
            );
            let mut first = ROUTE_ALL_MATCH_SLICE;
            assert!(
                matches!(
                    tactics.route_all_match_ask(from, to, None, 0, &mut first),
                    AllMatchAsk::Pending
                ),
                "{spot:?} side {side}"
            );
            let mut second = ROUTE_ALL_MATCH_SLICE;
            let AllMatchAsk::Ended {
                route: Some(route),
                asks: 2,
                popped,
            } = tactics.route_all_match_ask(from, to, None, 0, &mut second)
            else {
                panic!("{spot:?} side {side}: the second pass ends with the way");
            };
            eprintln!(
                "{spot:?} side {side}: way in {:.1} m after {popped} floors",
                route.length()
            );
            assert_eq!(route.length(), whole.length(), "{spot:?} side {side}");
        }
    }
}

/// [A324] The camper job's points: a K2 job's spot and a battery hold each get their way in, out of his sight (here past
/// the field's wall end, the way from the one spawn kept); [bot traps T1] when the holder dies the point is kept past its
/// hold (`threat::CAMP_KILLS_KEPT_MS`) and then goes; a second noting within `near_own_m` of a held one makes no second
/// point. Every step is a note.
#[test]
fn the_camper_job_traps_the_way_in_of_held_places_while_they_are_held() {
    use crate::v026g::bots::know::{CamperTrapKind, CamperTrapState, TeamKnowledge};
    use crate::v026g::bots::threat::HeldLine;
    let world = crate::v026g::bots::tactics::tests::field_with(|map| map.spawns.retain(|s| s.team == 0));
    let tactics = crate::v026g::bots::tactics::Tactics::new(world, 1.0);
    let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    let held = Vec3::new(42.0, 0.0, 10.0);
    s.human(11, 1, held);
    s.human(12, 1, Vec3::new(60.0, 0.0, 30.0));
    let t = TrapTuning::default();
    let j = t.camper_job.unwrap();
    let line = HeldLine::for_test(7, 11, held, &[], Some(1_000));
    let mut battery = HeldLine::for_test(crate::v026g::bots::threat::BATTERY_LINE_ID + 12, 12, Vec3::new(60.0, 0.0, 30.0), &[], Some(1_000));
    battery.battery = Some(2);
    let mut k = TeamKnowledge::default();
    let mut notes = Vec::new();
    let tick = |k: &mut TeamKnowledge, t: &TrapTuning, view: &crate::v026g::bots::view::MatchView, sources: &[HeldLine], now: u32, notes: &mut Vec<super::super::Note>| {
        camper_tick(&ScopeBots::of(Scope::FIRST, &mut []), (k, &mut Vec::new()), view, &tactics, t, Side::FIRST, None, sources, now, 500, notes)
    };
    tick(&mut k, &t, &s.view, &[line.clone(), battery.clone()], 1_000, &mut notes);
    let point = *k.trapping.camper_traps.iter().find(|c| c.spot == 7).expect("the job's way in");
    assert_eq!(point.kind, CamperTrapKind::Job);
    assert!(out_of_his_sight(&tactics.world.sight, held, point.at), "{point:?}");
    let d = point.at.distance_xz(held);
    assert!(d >= j.near_m - 1.0, "{d} m from his place");
    assert!(notes.iter().any(|n| n.text.contains("his way in at")), "{notes:?}");
    // A trap of the team on the point: trapped, and tick after tick not searched again, nor sent, nor dropped.
    let before = camper::counted();
    k.trapping.traps.promise(3, point.at, 1_000);
    for now in [1_500, 2_000, 2_500, 3_000] {
        tick(&mut k, &t, &s.view, &[line.clone(), battery.clone()], now, &mut notes);
        assert_eq!(k.trapping.camper_traps.iter().find(|c| c.spot == 7).map(|c| c.state), Some(CamperTrapState::Trapped), "at {now}");
    }
    let after = camper::counted();
    for kind in [camper::NOTED_JOB, camper::NO_WAY, camper::SENT, camper::DROPPED] {
        assert_eq!(after[0][kind], before[0][kind], "{}", camper::NAMES[kind]);
    }
    assert_eq!(notes.iter().filter(|n| n.text.contains("trapped while it stands")).count(), 1, "{notes:?}");
    // The battery's man stands in the open field's east half, seen from all of his way from the west spawn: no way in.
    assert!(k.trapping.camper_no_way.contains(&battery.id) || k.trapping.camper_traps.iter().any(|c| c.kind == CamperTrapKind::Battery));
    // Another line held near his place finds the same way in: no second point.
    let near = HeldLine::for_test(8, 13, held + Vec3::new(0.5, 0.0, 0.0), &[], Some(1_000));
    tick(&mut k, &t, &s.view, &[line.clone(), battery.clone(), near.clone()], 3_200, &mut notes);
    assert!(k.trapping.camper_traps.iter().all(|c| c.spot != 8), "{:?}", k.trapping.camper_traps);
    assert!(k.trapping.camper_no_way.contains(&8));
    assert!(notes.iter().any(|n| n.text.contains("is 7's point")), "{notes:?}");
    // He dies: the point is kept past its hold, then goes.
    s.view.places.iter_mut().find(|p| p.place == 11).unwrap().alive = false;
    tick(&mut k, &t, &s.view, &[battery.clone()], 4_000, &mut notes);
    let kept = k.trapping.camper_traps.iter().find(|c| c.spot == 7).expect("kept past its hold");
    assert_eq!(kept.hold, crate::v026g::bots::know::CamperHold::Over { since: 4_000 });
    assert!(notes.iter().any(|n| n.text.contains("no longer held; the point is kept")), "{notes:?}");
    let gone = 4_001 + crate::v026g::bots::threat::CAMP_KILLS_KEPT_MS;
    tick(&mut k, &t, &s.view, &[battery.clone()], gone, &mut notes);
    assert!(k.trapping.camper_traps.iter().all(|c| c.spot != 7), "{:?}", k.trapping.camper_traps);
    assert!(notes.iter().any(|n| n.text.contains("dropped")), "{notes:?}");
    let at = gone + 1;
    // Off: nothing.
    tick(&mut k, &TrapTuning { camper_job: None, ..t.clone() }, &s.view, std::slice::from_ref(&line), at + 1, &mut notes);
    assert!(k.trapping.camper_traps.is_empty());
}

/// [#2081] A sent bot that runs another play than the job's past its first thinks is let go (the point is open again); within
/// them it stays sent. A walk longer than the hold's typical remaining time is never sent (`max_walk_m` 22.75 m). [bot traps
/// T1] At its place's hold end a sent bot is let go, and nobody is sent to the kept point.
#[test]
fn the_camper_job_lets_go_a_bot_that_left_its_play() {
    use crate::v026g::bots::know::{CamperTrap, CamperTrapKind, CamperTrapState, SeenRefusals, TeamKnowledge};
    use crate::v026g::bots::threat::HeldLine;
    let t = TrapTuning::default();
    assert_eq!(t.camper_job.unwrap().max_walk_m, 22.75);
    let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    s.bot(0, 0, Vec3::new(15.0, 0.0, 10.0));
    let held = Vec3::new(42.0, 0.0, 10.0);
    s.human(11, 1, held);
    let line = HeldLine::for_test(7, 11, held, &[], Some(1_000));
    let tuning = crate::v026g::bots::tuning::Tuning::all_off();
    let mut bots = vec![Some(Bot::new(1, 0, Side::FIRST, None, &tuning))];
    assert!(bots[0].as_ref().unwrap().playing.assignment.is_none(), "on no play");
    let mut k = TeamKnowledge::default();
    k.trapping.camper_traps.push(CamperTrap {
        spot: 7,
        shooter: 11,
        held,
        at: Vec3::new(30.0, 0.0, 10.0),
        kind: CamperTrapKind::Job,
        state: CamperTrapState::Sent { placer: 0, since: 1_000, placed_before: 0, there: None },
        hold: crate::v026g::bots::know::CamperHold::Held,
        seen: SeenRefusals::default(),
    });
    let mut notes = Vec::new();
    camper_tick(&ScopeBots::of(Scope::FIRST, &mut bots), (&mut k, &mut Vec::new()), &s.view, &s.tactics, &t, Side::FIRST, None, std::slice::from_ref(&line), 1_000 + LEFT_PLAY_GRACE_MS, 500, &mut notes);
    assert!(matches!(k.trapping.camper_traps[0].state, CamperTrapState::Sent { .. }), "within its first thinks");
    camper_tick(&ScopeBots::of(Scope::FIRST, &mut bots), (&mut k, &mut Vec::new()), &s.view, &s.tactics, &t, Side::FIRST, None, std::slice::from_ref(&line), 1_001 + LEFT_PLAY_GRACE_MS, 500, &mut notes);
    assert_eq!(k.trapping.camper_traps[0].state, CamperTrapState::Open);
    assert!(notes.iter().any(|n| n.text.contains("it left the job's play")), "{notes:?}");
    // [bot traps T1] Sent again; its place no longer held: let go (no point sent to it, its play ends), the point kept open
    // and sent to nobody.
    k.trapping.camper_traps[0].state = CamperTrapState::Sent { placer: 0, since: 2_000, placed_before: 0, there: None };
    camper_tick(&ScopeBots::of(Scope::FIRST, &mut bots), (&mut k, &mut Vec::new()), &s.view, &s.tactics, &t, Side::FIRST, None, &[], 2_100, 500, &mut notes);
    assert_eq!(k.trapping.camper_traps[0].state, CamperTrapState::Open, "let go at the hold's end");
    assert!(camper_point(&k, 0).is_none());
    assert!(notes.iter().any(|n| n.text.contains("bot 0 is let go")), "{notes:?}");
    camper_tick(&ScopeBots::of(Scope::FIRST, &mut bots), (&mut k, &mut Vec::new()), &s.view, &s.tactics, &t, Side::FIRST, None, &[], 2_200, 500, &mut notes);
    assert_eq!(k.trapping.camper_traps[0].state, CamperTrapState::Open, "no bot is sent to a kept point");
}

/// [bot traps T1] A bot not sent whose route ahead passes an open camper point wishes it (`passed_points`); one whose route
/// keeps off it does not; a trapped point is not wished.
#[test]
fn a_bot_whose_walk_passes_an_open_camper_point_wishes_it() {
    use crate::v026g::bots::know::{CamperHold, CamperTrap, CamperTrapKind, CamperTrapState, SeenRefusals};
    let t = TrapTuning::default();
    let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    s.bot(0, 0, Vec3::new(10.0, 0.0, 30.0));
    let tuning = crate::v026g::bots::tuning::Tuning::all_off();
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    let me = s.view.places[0].clone();
    let route = s.tactics.route(me.feet, Vec3::new(35.0, 0.0, 30.0), 0, Some(0)).expect("a route");
    bot.routing.route = Some((route, Vec3::new(35.0, 0.0, 30.0)));
    let mut state = crate::v026g::bots::know::TeamKnowledge::default();
    let point = |at: Vec3, state: CamperTrapState| CamperTrap {
        spot: 7,
        shooter: 11,
        held: Vec3::new(45.0, 0.0, 30.0),
        at,
        kind: CamperTrapKind::Battery,
        state,
        hold: CamperHold::Over { since: 0 },
        seen: SeenRefusals::default(),
    };
    let on = Vec3::new(15.0, 0.0, 30.0);
    state.trapping.camper_traps.push(point(on, CamperTrapState::Open));
    assert_eq!(passed_points(&bot, &me, &t, &state), vec![on]);
    state.trapping.camper_traps[0].state = CamperTrapState::Trapped;
    assert!(passed_points(&bot, &me, &t, &state).is_empty(), "trapped");
    state.trapping.camper_traps[0] = point(Vec3::new(15.0, 0.0, 5.0), CamperTrapState::Open);
    assert!(passed_points(&bot, &me, &t, &state).is_empty(), "off its route");
}

/// [traps.look_over_heard] The trap look survives a glance and a sights-up aim at an enemy only heard or told of while the
/// gate's enemy-near check is clear; a seen target, a hit or near shot (a threat look), fire, legs, a use, an aim that is no
/// heard aim (a partner's death spot) or an enemy near take the view back at once; the switch off gives the old calm.
#[test]
fn the_trap_look_survives_a_heard_aim_and_a_glance_and_a_seen_target_or_a_hit_takes_it_back() {
    use crate::v026g::bots::reflex::Override;
    let t = TrapTuning::default();
    let feet = Vec3::ZERO;
    let heard = Override { look_at: Some(Vec3::new(30.0, 1.3, 0.0)), heard_aim: Some((Vec3::new(30.0, 0.0, 0.0), 1_000)), ..Override::default() };
    let glance = Override { look_at: Some(Vec3::new(0.0, 1.4, 25.0)), glance: true, ..Override::default() };
    let facts = |over: &Override| CalmFacts { over: Box::leak(Box::new(*over)), target: false, threat: false, using: false, enemy_near: false, feet, now: 4_000 };
    assert_eq!(trap_calm(facts(&heard), &t), (true, Some(OverHeard::Aim { m: 30.0, age_ms: 3_000 })));
    assert_eq!(trap_calm(facts(&glance), &t), (true, Some(OverHeard::Glance { m: 25.0 })));
    assert_eq!(trap_calm(facts(&Override::default()), &t), (true, None), "no look: calm as before");
    // What still wins at once, mid-look.
    for (why, f) in [
        ("a seen target", CalmFacts { target: true, ..facts(&heard) }),
        ("a threat look", CalmFacts { threat: true, ..facts(&glance) }),
        ("an enemy near", CalmFacts { enemy_near: true, ..facts(&heard) }),
        ("a use", CalmFacts { using: true, ..facts(&glance) }),
        ("fire", facts(&Override { fire: true, ..heard })),
        ("legs", facts(&Override { legs: Some(crate::v026g::bots::reflex::Legs { at: Vec3::ZERO, within_m: 1.0, run: false, crouch: false, why: crate::v026g::bots::reflex::LegsWhy::BreakSight }), ..glance })),
        ("a watch, no heard aim", facts(&Override { heard_aim: None, keys: crate::v026g::drive::key::AIM, ..heard })),
        ("a quick-slot press (heal collision)", facts(&Override { keys: crate::v026g::drive::key::QUICK[0], ..Override::default() })),
        ("a quick-slot press with heard aim", facts(&Override { keys: crate::v026g::drive::key::QUICK[2], ..heard })),
    ] {
        assert_eq!(trap_calm(f, &t), (false, None), "{why}");
    }
    // A look not calm is called away at once (the habit's step).
    let looking = State::Looking { yaw: 0.0, spot: Vec3::ZERO, since: 0, last: None };
    let (_, out) = step(looking, Tick { now: 100, yaw: 0.0, pitch: 0.0, calm: false, crouched: false, aim: Aim::Steepest }, &t);
    assert_eq!(out.ended, Some(Ended::CalledAway));
}

/// A floor with a wall across x = 25 from z = 5 to 15, `high` metres tall, between a man on (30, 0, 10) and a point at
/// (24, 0, 10).
fn low_wall(high: f32) -> mapdata::RayTree {
    low_wall_to(high, 15.0)
}

/// [`low_wall`] ending at `z1` (from z = 5).
fn low_wall_to(high: f32, z1: f32) -> mapdata::RayTree {
    use crate::v026g::bots::body::tests::floor;
    let walker = mapdata::WalkerBehaviour::BySlope;
    let (a, b, c, d) = (Vec3::new(25.0, 0.0, 5.0), Vec3::new(25.0, 0.0, z1), Vec3::new(25.0, high, z1), Vec3::new(25.0, high, 5.0));
    let mut triangles = floor(0.0, 0.0, 40.0, 20.0, 0.0).to_vec();
    triangles.push(mapdata::Triangle { v: [a, b, c], walker });
    triangles.push(mapdata::Triangle { v: [a, c, d], walker });
    mapdata::RayTree::build(&triangles)
}

/// [A324] The way-in point is out of his sight both ways, by the parts a bot's sight looks at: a 1.0 m wall 1 m in front
/// of the point hides a 0.9 m chest from a held spot's eye 6 m off (the old test took the point) but not the crouched
/// placer's upper body, nor him from its eye; a 1.3 m wall hides them from each other; a 5 cm kerb hides nothing. One
/// part showing is enough: a 1.3 m wall that ends beside the line (here 0.1 m off his chest's line) does not hide him.
#[test]
fn a_way_in_point_is_out_of_his_sight_both_ways_by_the_sense_s_body_parts() {
    use crate::v026g::bots::aimpoint::body_shows;
    let (held, point) = (Vec3::new(30.0, 0.0, 10.0), Vec3::new(24.0, 0.0, 10.0));
    let eye = crate::v026g::bots::lane_ahead::camper_eye(held);
    let one = low_wall(1.0);
    assert!(!crate::v026g::bots::rays::visible(&one, eye, point + Vec3::new(0.0, 0.9, 0.0)), "the chest is hidden");
    assert!(body_shows(&one, eye, point, true), "the crouched body is not");
    assert!(!out_of_his_sight(&one, held, point));
    assert!(out_of_his_sight(&low_wall(1.3), held, point));
    assert!(!out_of_his_sight(&low_wall(0.05), held, point), "a 5 cm kerb hides nothing");
    assert!(!out_of_his_sight(&low_wall_to(1.3, 10.1), held, point), "an edge beside the line hides one part, not all");
}

/// [A324] The `TrapSpot` play crouches where that hides it: behind a 1.3 m wall (standing, its upper body shows over it;
/// crouched, neither sees the other); not behind a 1.0 m one (crouched it is still seen), nor a 3 m one (hidden standing too).
#[test]
fn crouching_hides_the_placer_only_where_its_standing_eye_shows_and_its_crouched_one_not() {
    let (held, point) = (Vec3::new(30.0, 0.0, 10.0), Vec3::new(24.0, 0.0, 10.0));
    assert!(hidden_by_crouching(&low_wall(1.3), held, point));
    assert!(!hidden_by_crouching(&low_wall(1.0), held, point));
    assert!(!hidden_by_crouching(&low_wall(3.0), held, point));
}

#[test]
fn guard_max_stop_m_bounds_actual_forecast_travel_and_rejects_far_traps() {
    use crate::v026g::drive::key;
    let kin = crate::v026g::bots::kin::Kinematics::default();
    let feet = Vec3::ZERO;
    let cases = [
        ([0.0, 0.0], 0u32, 0u32),
        ([0.0, 0.0], 0u32, key::FORWARD),
        ([3.5, 0.0], key::FORWARD, key::FORWARD),
        ([5.0, 0.0], key::FORWARD | key::SPRINT, key::FORWARD | key::SPRINT),
        ([5.0, 0.0], key::FORWARD | key::SPRINT, 0u32),
        ([3.5, 2.5], key::FORWARD | key::LEFT, key::BACK | key::RIGHT),
    ];
    for (vel, prev_keys, keys) in cases {
        let bound = guard_max_stop_m(&kin, vel, prev_keys, keys);
        let pts = forecast(&kin, feet, vel, 0.0, 0.0, keys, GUARD_HOLD_TICKS);
        let max_travel = pts.iter().map(|p| p.distance_xz(feet)).fold(0.0f32, f32::max);
        assert!(
            bound > max_travel,
            "bound {bound:.2} m must exceed forecast travel {max_travel:.2} m for vel={vel:?} keys={keys:#x}"
        );
        assert!(bound < 6.0, "physics bound {bound:.2} m should be well below old 8 m reject radius");
    }
    // Trap outside `max_stop_m + d.contact` must short-circuit without calling `path_of`.
    let calls = std::cell::Cell::new(0u32);
    let far_disc = GuardDisc { at: Vec3::new(4.5, 0.0, 0.0), contact: OWN_TRAP_CONTACT_M };
    let res = own_trap_guard(
        &GuardWalk { feet, velocity: [0.0, 0.0], yaw: 0.0, turn: 0.0, keys: 0, discs: &[far_disc], jumping: false },
        |k| {
            calls.set(calls.get() + 1);
            forecast(&kin, feet, [0.0, 0.0], 0.0, 0.0, k, GUARD_HOLD_TICKS)
        },
        |_| true,
    );
    assert_eq!(res, OwnTrapGuard::Clear);
    assert_eq!(calls.get(), 0, "standing bot with trap at 4.5 m must not invoke path_of");
}

#[test]
fn trap_spots_near_containers_and_spawners_are_excluded_and_cut_short_uses_fallback_reach() {
    let s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let tuning = t();
    let feet = Vec3::new(30.0, 0.0, 10.0);
    let not_spawn = |_: Vec3| false;
    let lanes = lanes_at(Vec3::new(33.0, 0.0, 10.0), 6, 100_000);
    let base = search(&s, &tuning, feet, &lanes, &not_spawn);
    let chosen = choose(&base).expect("clear spot chosen");

    // A container within 3.0 m on the same floor refuses all spots within CONTAINER_KEEP_OUT_M.
    let mut refused = [0; tally::Candidate::ALL.len()];
    let near_container = choose_counted(
        &Search { keep_outs: &[KeepOut::container(feet)], ..base },
        &mut refused,
    );
    assert!(near_container.is_none(), "spots within 3 m of a container must be refused");
    assert!(refused[tally::Candidate::Objective.index()] > 0);

    // A container on another floor (|dy| >= 2.0 m) does not exclude the spot.
    assert!(choose(&Search { keep_outs: &[KeepOut::container(feet + Vec3::new(0.0, 2.5, 0.0))], ..base }).is_some());

    // A spawner right at the chosen spot (< 2.0 m) refuses that spot (picking another clear one or none).
    let mut sp_refused = [0; tally::Candidate::ALL.len()];
    let sp_pick = choose_counted(&Search { keep_outs: &[KeepOut::spawner(chosen.spot)], ..base }, &mut sp_refused);
    assert!(sp_refused[tally::Candidate::Objective.index()] > 0);
    assert!(sp_pick.is_none_or(|c| c.spot.distance_xz(chosen.spot) >= SPAWNER_KEEP_OUT_M));

    // A base and a place of the artefact shut the ground round them on every storey, each as far as its own distance.
    let up = Vec3::new(0.0, 4.0, 0.0);
    for (keep_out, off_m, shut) in [
        (KeepOut::base as fn(Vec3) -> KeepOut, 17.0, true),
        (KeepOut::base, 23.0, false),
        (KeepOut::artefact, 2.0, true),
        (KeepOut::artefact, 8.0, false),
    ] {
        let at = [keep_out(feet + up + Vec3::new(off_m, 0.0, 0.0))];
        assert_eq!(choose(&Search { keep_outs: &at, ..base }).is_none(), shut, "{at:?}");
    }

    // cut_short fallback clearance: when a route to a trapped goal passes 1.1 m from a second own trap
    // (< OWN_TRAP_CLEAR_M = 1.47 m, >= FALLBACK_REACH_M = 0.90 m), cut_short keeps it at contact reach.
    let (sc, mut bot, trap1) = lockout_scenario();
    let trap2 = trap1 + Vec3::new(3.0, 0.0, 1.1);
    bot.features.traps.field = TrapField::round_within(vec![trap1, trap2], &sc.tactics.world.grid, OWN_TRAP_CLEAR_M).into();
    let start = trap1 + Vec3::new(6.0, 0.0, 0.0);
    let end = trap1 + Vec3::new(0.5, 0.0, 0.0);
    let way = straight_way(start, end);
    let cut = own_trap_route(&mut bot, start, Some(way), 1_000, &sc.tactics, false)
        .expect("cut_short should succeed at FALLBACK_REACH_M");
    assert_eq!(bot.features.traps.taken_at_contact, Some(1_000));
    assert!(cut.end().distance_xz(trap1) >= CUT_SHORT_M - 0.01);
    assert!(off_route_m(&route_points(&cut, start, f32::MAX), trap2) >= FALLBACK_REACH_M - CLEAR_SLACK_M);
}

#[test]
fn step_out_from_near_clear_edge_never_ends_within_motor_arrive_m() {
    let (sc, mut bot, trap) = lockout_scenario();
    let grid = &sc.tactics.world.grid;
    let field = TrapField::round_within(vec![trap], grid, OWN_TRAP_CLEAR_M);
    bot.features.traps.field = field.clone().into();
    // 1.30 m from an own trap (< OWN_TRAP_CLEAR_M = 1.47 m): previously reach + STEP_OUT_PAST_M
    // (1.77 m) placed the endpoint only 0.47 m from feet, inside tactics::ARRIVE_M (0.60 m).
    let feet = trap + Vec3::new(-1.30, 0.0, 0.0);
    let min_end = crate::v026g::bots::tactics::ARRIVE_M + 0.05;

    let direct = step_out(&field, feet, |_| true, grid).expect("open floor step_out");
    let direct_end = direct.end();
    assert!(
        direct_end.distance_xz(feet) > min_end,
        "step_out endpoint {:.3} m from feet must exceed {:.3} m",
        direct_end.distance_xz(feet),
        min_end,
    );
    assert!(direct_end.distance_xz(trap) >= OWN_TRAP_CLEAR_M);

    let over = straight_way(feet, trap + Vec3::new(5.0, 0.0, 0.0));
    let via_route = own_trap_route(&mut bot, feet, Some(over), 1_000, &sc.tactics, false)
        .expect("own_trap_route step_out");
    assert!(
        via_route.end().distance_xz(feet) > min_end,
        "own_trap_route step_out endpoint {:.3} m from feet must exceed {:.3} m",
        via_route.end().distance_xz(feet),
        min_end,
    );

    // Tight corridor ending 0.40 m behind `feet` (x in [0.30, 5.0], z in [1.5, 2.5]):
    // `grid.locate(want, 0.6)` snaps straight-away `want` back onto the floor within `ARRIVE_M + 0.05`.
    // `step_out` must reject snapped-back endpoints rather than returning an immediately-arrived route.
    let narrow_tris = crate::v026g::bots::body::tests::floor(0.30, 1.5, 5.0, 2.5, 0.0);
    let narrow_grid = WalkGrid::build(&narrow_tris, [0.0, 0.0, 6.0, 4.0], 0.25, mapdata::Body::default());
    let narrow_trap = Vec3::new(2.0, 0.0, 2.0);
    let narrow_feet = Vec3::new(0.70, 0.0, 2.0);
    assert!(narrow_grid.locate(narrow_feet, 1.5).is_some());
    let narrow_field = TrapField::round_within(vec![narrow_trap], &narrow_grid, OWN_TRAP_CLEAR_M);
    let narrow_out = step_out(&narrow_field, narrow_feet, |_| true, &narrow_grid);
    assert!(
        narrow_out.as_ref().is_none_or(|r| r.end().distance_xz(narrow_feet) > min_end),
        "step_out must never return an endpoint snapped within ARRIVE_M + 0.05: {:?}",
        narrow_out.map(|r| (r.end(), r.end().distance_xz(narrow_feet))),
    );
}

/// [own way out] A placer at the dead end of a corridor 1.5 m wide: a trap 1.3 m on toward the way out shuts it in (every floor
/// past the trap lies nearer it than the feet); in the same corridor with its far end open behind the placer, or in an open room,
/// it walks away from the trap. Every way out farther from the trap than `hard_m` and its promise's margin counts.
#[test]
fn a_trap_between_its_placer_and_the_only_way_out_shuts_it_in() {
    use crate::v026g::bots::body::tests::floor;
    let hard_m = OWN_TRAP_CLEAR_M;
    let corridor = WalkGrid::build(&floor(0.0, 0.0, 12.0, 1.5, 0.0), [-1.0, -1.0, 13.0, 2.5], 0.25, mapdata::Body::default());
    let feet = Vec3::new(0.6, 0.0, 0.75);
    assert!(shuts_placer_in(&corridor, feet, Vec3::new(1.9, 0.0, 0.75), hard_m, &[], &[]), "the dead end");
    // Behind it the corridor goes on: it walks away from the trap.
    let feet = Vec3::new(6.0, 0.0, 0.75);
    assert!(!shuts_placer_in(&corridor, feet, Vec3::new(7.3, 0.0, 0.75), hard_m, &[], &[]), "a corridor open both ways");
    // An open room: round the trap, or away from it.
    let room = WalkGrid::build(&floor(0.0, 0.0, 10.0, 10.0, 0.0), [-1.0, -1.0, 11.0, 11.0], 0.25, mapdata::Body::default());
    let feet = Vec3::new(0.6, 0.0, 5.0);
    assert!(!shuts_placer_in(&room, feet, Vec3::new(1.9, 0.0, 5.0), hard_m, &[], &[]), "a room");
    // Feet on no floor: not judged.
    assert!(!shuts_placer_in(&corridor, Vec3::new(5.0, 0.0, 8.0), Vec3::new(6.0, 0.0, 8.0), hard_m, &[], &[]));
}

/// [own way out] The team's other traps shut the way out too: in a corridor open both ways, a placer between an own trap
/// 2.7 m behind it and the new spot 1.3 m ahead is boxed in, the old trap promised (its floors shut to `hard_m` + the promise's
/// margin) or armed (shut to `hard_m`, and its floors out to the margin are no way out); with no other trap it walks back.
#[test]
fn a_trap_that_boxes_its_placer_in_with_another_own_trap_shuts_it_in() {
    use crate::v026g::bots::body::tests::floor;
    let hard_m = OWN_TRAP_CLEAR_M;
    let corridor = WalkGrid::build(&floor(-8.0, 0.0, 12.0, 1.5, 0.0), [-9.0, -1.0, 13.0, 2.5], 0.25, mapdata::Body::default());
    let (feet, spot, old) = (Vec3::new(2.7, 0.0, 0.75), Vec3::new(4.0, 0.0, 0.75), Vec3::new(0.0, 0.0, 0.75));
    assert!(!shuts_placer_in(&corridor, feet, spot, hard_m, &[], &[]), "no other trap");
    assert!(shuts_placer_in(&corridor, feet, spot, hard_m, &[old], &[old]), "the old trap promised");
    assert!(shuts_placer_in(&corridor, feet, spot, hard_m, &[old], &[]), "the old trap armed");
    // The old trap on another floor (3 m over): no box.
    let over = old + Vec3::new(0.0, 3.0, 0.0);
    assert!(!shuts_placer_in(&corridor, feet, spot, hard_m, &[over], &[over]), "another floor");
}

/// [own way out] In `choose`: at the dead end of a corridor walled 3 m high, the spot toward the way out is refused as shutting its
/// placer in; in a corridor open both ways none is, until an own trap promised behind the placer boxes it in.
#[test]
fn the_spot_that_shuts_its_placer_in_is_refused() {
    use crate::v026g::bots::body::tests::{floor, wall_x};
    use mapdata::{Triangle, WalkerBehaviour};
    let wall_z = |z: f32, x0: f32, x1: f32| {
        let walker = WalkerBehaviour::BySlope;
        let (a, b, c, d) = (Vec3::new(x0, 0.0, z), Vec3::new(x1, 0.0, z), Vec3::new(x1, 3.0, z), Vec3::new(x0, 3.0, z));
        [Triangle { v: [a, b, c], walker }, Triangle { v: [a, c, d], walker }]
    };
    let s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    let tuning = t();
    let not_spawn = |_: Vec3| false;
    // A corridor 1.5 m wide from x = 0 (its dead end) to x = 12, walls along both sides, in a wider floor.
    let mut tris = floor(-2.0, -2.0, 14.0, 3.5, 0.0).to_vec();
    tris.extend(wall_z(0.0, 0.0, 12.0));
    tris.extend(wall_z(1.5, 0.0, 12.0));
    tris.extend(wall_x(0.0, 0.0, 1.5));
    let dead_end = WalkGrid::build(&tris, [-3.0, -3.0, 15.0, 4.5], 0.25, mapdata::Body::default());
    let feet = Vec3::new(0.6, 0.0, 0.75);
    let lanes = lanes_at(Vec3::new(3.0, 0.0, 0.75), 6, 100_000);
    let mut refused = [0; tally::Candidate::ALL.len()];
    let _ = choose_counted(&Search { grid: &dead_end, ..search(&s, &tuning, feet, &lanes, &not_spawn) }, &mut refused);
    assert!(refused[tally::Candidate::ShutsIn.index()] > 0, "the dead end: {refused:?}");
    // The same corridor open both ways (x = -8 to 12).
    let mut tris = floor(-10.0, -2.0, 14.0, 3.5, 0.0).to_vec();
    tris.extend(wall_z(0.0, -8.0, 12.0));
    tris.extend(wall_z(1.5, -8.0, 12.0));
    let open = WalkGrid::build(&tris, [-11.0, -3.0, 15.0, 4.5], 0.25, mapdata::Body::default());
    let feet = Vec3::new(-1.3, 0.0, 0.75);
    let lanes = lanes_at(Vec3::new(1.0, 0.0, 0.75), 6, 100_000);
    let mut refused = [0; tally::Candidate::ALL.len()];
    let _ = choose_counted(&Search { grid: &open, ..search(&s, &tuning, feet, &lanes, &not_spawn) }, &mut refused);
    assert_eq!(refused[tally::Candidate::ShutsIn.index()], 0, "open both ways: {refused:?}");
    // An own trap promised 3.1 m behind it, 4.1 m from the spot ahead (past `near_own_m`): boxed in.
    let old = [Vec3::new(-4.4, 0.0, 0.75)];
    let mut refused = [0; tally::Candidate::ALL.len()];
    let _ = choose_counted(&Search { grid: &open, own: &old, promised: &old, ..search(&s, &tuning, feet, &lanes, &not_spawn) }, &mut refused);
    assert!(refused[tally::Candidate::ShutsIn.index()] > 0, "boxed in by the promised trap behind: {refused:?}");
}
