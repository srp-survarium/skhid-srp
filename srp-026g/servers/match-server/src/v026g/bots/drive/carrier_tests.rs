use super::lip::LipAsk;
use super::lip_keys::guard_keys;
use super::route_rules::OFF_SPIN_AGE_MS;
use super::*;
use crate::v026g::bots::body::Carried;
use crate::v026g::bots::side::Side;
use crate::v026g::bots::side_states::SideState;

/// [A331] A battery carrier's keys lose SPRINT and nothing else; a body that carries nothing keeps them.
#[test]
fn a_carrier_never_asks_for_a_sprint() {
    let keys = key::FORWARD | key::SPRINT | key::JUMP;
    assert_eq!(carrier_keys(keys, Carried::Battery(0)), key::FORWARD | key::JUMP);
    assert_eq!(carrier_keys(keys, Carried::Artefact), key::FORWARD | key::JUMP);
    assert_eq!(carrier_keys(keys, Carried::Nothing), keys);
}

/// Artifact Hunt's carrier, whose hands are free, puts the artefact into his team's base as his view meets its box: one press, a down edge,
/// and another half a second later, for he may have lost the first.
/// A bush before the base stops it no more than it stops the game's ray; a wall does. Not from too far, nor at the other team's base; and a
/// battery's carrier presses for nothing.
#[test]
fn the_artefacts_carrier_puts_it_into_his_base_through_a_bush() {
    use crate::v026g::bots::body::tests::wall_x;
    use crate::v026g::bots::kin::yaw_of;
    use crate::v026g::bots::side::Team;
    use crate::v026g::bots::tactics::tests::{field, field_with_level};
    use crate::v026g::bots::view::TakeRule;
    use plays::press::PressFor;
    let [ours, theirs] = [Vec3::new(30.0, 0.0, 30.0), Vec3::new(60.0, 0.0, 30.0)];
    let rule = TakeRule::hunt_for_test(0.3, &[Vec3::new(45.0, 0.13, 30.0)], [ours, theirs]);
    let put = |team| rule.put_by(team).expect("a base a team");
    let middle = PressFor::Put(put(Team::First)).middle();
    let from = |away_m: f32, carried: Carried| {
        let mut me = PlaceView { carried, ..on_the_field(ours - Vec3::new(0.6 + away_m, 0.0, 0.0)) };
        let eye = me.eye();
        me.yaw = yaw_of([middle.x - eye.x, middle.z - eye.z]);
        me.pitch = (middle.y - eye.y).atan2(eye.distance_xz(middle));
        me
    };
    // When he presses in 0.8 s, ms from the first tick.
    let presses = |tactics: &Tactics, me: &PlaceView, team: Team| -> Vec<u32> {
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
        let asks = Intent::stay().looking(Look::Use(middle)).using_on_meet(plays::UseOn::Press { press: PressFor::Put(put(team)), margin_m: 0.0 });
        let mut press = |after: &u32| {
            let time = 1_000 + after;
            let pressed = press_on_meet(&mut bot, me, me.eye(), &asks, true, tactics, time);
            let keys = std::mem::take(&mut bot.keying.press);
            keep_use_press(&mut bot, me, me.eye(), pressed, keys, time);
            bot.keying.sent_keys = keys;
            keys & key::USE != 0
        };
        (0..16).map(|tick| tick * 50).filter(|after| press(after)).collect()
    };
    let (twice, never) = (vec![0, PRESS_AGAIN_MS], Vec::<u32>::new());
    let open = Tactics::new(field(), 1.0);
    let carrier = from(1.0, Carried::Artefact);
    assert_eq!(presses(&open, &carrier, Team::First), twice);
    assert_eq!(presses(&open, &carrier, Team::Second), never, "the other team's base stands elsewhere");
    assert_eq!(presses(&open, &from(3.0, Carried::Artefact), Team::First), never, "out of the key's reach");
    assert_eq!(presses(&open, &from(1.0, Carried::Battery(0)), Team::First), never, "full hands");
    // Half a metre before him, across his view.
    let across = wall_x(28.9, 25.0, 35.0);
    let bare = std::sync::Arc::try_unwrap(field_with_level(&[], |_| {})).ok().expect("a new world");
    let bushy = Tactics::new(mapdata::World::assemble(bare.map, bare.grid, mapdata::RayTree::build(&across).into()).into(), 1.0);
    assert!(!bushy.world.sight.visible(carrier.eye(), middle));
    assert_eq!(presses(&bushy, &carrier, Team::First), twice, "a bush");
    let walled = Tactics::new(field_with_level(&across, |_| {}), 1.0);
    assert_eq!(presses(&walled, &carrier, Team::First), never, "a wall");
}

/// A body of side 0 that stands at `feet`.
fn on_the_field(feet: Vec3) -> PlaceView {
    let mut s = crate::v026g::bots::plays::tests::Scenario::field(super::view::Mode::Teams(crate::v026g::bots::objective::TeamMode::TeamDeathmatch));
    s.bot(0, 0, feet).clone()
}

#[test]
fn held_line_threshold_overrides_calm_sprint_walk_gate() {
    let mut spots = threat::ThreatSpots::default();
    let rules = threat::SpotRules::default();
    // Shooter at (0, 0, 0) covering lane along +x through (30, 0, 0).
    spots.died(Vec3::new(30.0, 0.0, 0.0), 7, Vec3::ZERO, 500, 1_000, rules);
    spots.died(Vec3::new(30.0, 0.0, 0.0), 7, Vec3::ZERO, 1_000, 1_500, rules);
    let pic = threat::Picture { held: spots.held_lines(2_000, rules), ..Default::default() };

    let wp = |x: f32, z: f32| path::Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
    // Route approaching the lane from z = 14 -> z = 0 at x = 30 (enters lane around z <= 10.9 m, i.e., ~3.1 m ahead).
    let route = path::Route::new(vec![wp(30.0, 14.0), wp(30.0, 0.0)]);
    assert!(!pic.line_at(Vec3::new(30.0, 0.0, 14.0)).is_some());
    assert!(
        crossing_held_line(&pic, Vec3::new(30.0, 0.0, 14.0), Some((&route, path::RouteHeight::Chord))),
        "route entering held line within 2..=6 m triggers threshold dash"
    );
    // Far away from the lane: no override.
    let safe_route = path::Route::new(vec![wp(30.0, 30.0), wp(30.0, 20.0)]);
    assert!(!crossing_held_line(&pic, Vec3::new(30.0, 0.0, 30.0), Some((&safe_route, path::RouteHeight::Chord))));

    // Under calm_sprint Gate::Walk, held_line_dash_override converts to Gate::Run and preserves SPRINT.
    let walk_gate = pace::Gate::Walk(pace::Walk::Hold);
    let mut keys = key::FORWARD | key::SPRINT;
    let effective = held_line_dash_override(walk_gate, true);
    assert_eq!(effective, pace::Gate::Run);
    assert!(!apply_calm_sprint_gate(&mut keys, effective, false));
    assert_eq!(keys, key::FORWARD | key::SPRINT);
}

#[test]
fn replan_moved_m_scales_only_for_distant_targets() {
    assert_eq!(replan_moved_m(0.0), REPLAN_MOVED_M);
    assert_eq!(replan_moved_m(16.0), REPLAN_MOVED_M);
    assert_eq!(replan_moved_m(16.5), REPLAN_MOVED_M, "clamped monotonically at >= REPLAN_MOVED_M");
    assert!((replan_moved_m(25.0) - 3.0).abs() < 1e-4);
    assert!((replan_moved_m(40.0) - 4.8).abs() < 1e-4);
    assert_eq!(replan_moved_m(50.0), 5.0, "capped at 5.0 m");
    assert_eq!(replan_moved_m(200.0), 5.0);
}

#[test]
fn lip_ask_ignores_pitch_and_kick_changes() {
    let mut me_a = PlaceView {
        feet: Vec3::new(10.0, 2.0, 5.0),
        velocity: [2.0, 0.0],
        yaw: 0.5,
        pitch: 0.1,
        keys: key::FORWARD,
        ..tests::on_the_slab(10.0, 0.5, 2.0)
    };
    let me_b = PlaceView { pitch: -0.45, ..me_a.clone() };
    let mut est_a = body::Estimate::of_view(&me_a, Some(7));
    est_a.pitch = 0.2;
    est_a.kick = 0.05;
    let est_b = body::Estimate { pitch: -0.3, kick: 0.0, ..est_a };
    let (world, kin) = (tests::slab(), kin::Kinematics::default());
    let ask = |me: &PlaceView, est| LipAsk::of(&RimWalk { client: Some((est, 1.0)), ..RimWalk::from_view(&world.grid, &kin, me, 0.0, key::FORWARD, &[], 2) }, true);
    let ask_a = ask(&me_a, est_a);
    let ask_b = ask(&me_b, est_b);
    assert_eq!(ask_a, ask_b, "aim pitch and recoil kick must not bust LipMemo");
    me_a.yaw = 0.6;
    let ask_c = ask(&me_a, est_a);
    assert_ne!(ask_a, ask_c, "yaw change must still invalidate LipMemo");
}

#[test]
fn route_progress_cache_matches_progress_and_invalidates_on_cut() {
    let wp = |x: f32| path::Waypoint { at: Vec3::new(x, 0.0, 0.0), node: 0, jump: None, low: false };
    let mut route = path::Route::new(vec![wp(0.0), wp(5.0), wp(10.0), wp(15.0)]);
    let mut cache = RouteProgressCache::default();
    let feet = Vec3::new(2.5, 0.0, 0.3);
    let first = cache.of(&mut route, feet);
    let second = cache.of(&mut route, feet);
    assert_eq!(first.0.to_bits(), second.0.to_bits());
    assert_eq!(first.1.to_bits(), second.1.to_bits());
    // Cutting the route changes `points.len()` and `length()`, invalidating the cache cleanly.
    route.cut_before(1);
    let after_cut = cache.of(&mut route, Vec3::new(4.0, 0.0, 0.0));
    let mut fresh = route.clone();
    assert_eq!(after_cut.0.to_bits(), fresh.progress(Vec3::new(4.0, 0.0, 0.0)).0.to_bits());
}

#[test]
fn corridor_keeps_plain_exposure_skips_only_when_no_bypass_exists() {
    use crate::v026g::bots::tactics::tests::field_with;
    let world = field_with(|_| {});
    let grid = &world.grid;
    let regions = mapdata::regions::Regions::build(grid, None);
    let (a, b) = (grid.locate(Vec3::new(5.0, 0.0, 10.0), 1.5).unwrap(), grid.locate(Vec3::new(35.0, 0.0, 10.0), 1.5).unwrap());
    let plain = path::plan_where(grid, a, b, |_| true).unwrap();
    let mid_pt = plain.at(plain.length() * 0.5, path::RouteHeight::Chord);
    let mid_r = regions.of(grid.locate(mid_pt, 1.5).unwrap());
    let covered = threat::Covered::build(vec![mid_r], regions.len(), {
        let of: Vec<u32> = (0..grid.len() as NodeId).map(|n| regions.of(n)).collect();
        Arc::new(move |n| of[n as usize])
    });
    let seen = threat::exposure(&plain, path::RouteHeight::Chord, |p| covered.exposed_at(grid, p), &[grid.position(a), grid.position(b)]);
    let all_open = vec![true; regions.len()];
    let lanes = threat::LaneMap { grid, regions: &regions, covered: &covered, free: &[] };
    assert!(
        corridor_keeps_plain_exposure(&lanes, &plain, path::RouteHeight::Chord, &seen, &all_open),
        "when room still includes all exposed covered regions of plain, fine search is futile"
    );
    let mut bypassed = all_open;
    bypassed[mid_r as usize] = false;
    assert!(
        !corridor_keeps_plain_exposure(&lanes, &plain, path::RouteHeight::Chord, &seen, &bypassed),
        "when room excludes any covered region of plain, fine search must run"
    );
}

#[test]
fn look_urgent_keeps_aim_during_frag_and_smoke_throws_under_view_schedule() {
    let plain = reflex::Override::default();
    assert!(!is_look_urgent(false, &plain, false, false, Look::Path));
    // Pinned throw (`view_held`) must mark look urgent even when no target/fire/AIM is set.
    assert!(is_look_urgent(false, &plain, false, true, Look::Path));
    for why in [LegsWhy::Throwing, LegsWhy::ThrowingSmoke] {
        let throwing = reflex::Override {
            legs: Some(reflex::Legs { at: Vec3::ZERO, within_m: 1.0, run: false, crouch: false, why }),
            ..reflex::Override::default()
        };
        assert!(is_look_urgent(false, &throwing, false, false, Look::Path), "{why:?} must be look_urgent");
        // Verify ViewRule::Schedule takes Look (never Course) when urgent is true while walking.
        let view = view_schedule::View::default();
        let (_, take) = view.step(view_schedule::Ask { look: true, urgent: true, walking: true }, 1_000);
        assert_eq!(take, view_schedule::Take::Look);
    }
    // Non-throw legs without target/fire/view_held are not urgent by themselves.
    let stand = reflex::Override {
        legs: Some(reflex::Legs { at: Vec3::ZERO, within_m: 1.0, run: false, crouch: false, why: LegsWhy::Stand }),
        ..reflex::Override::default()
    };
    assert!(!is_look_urgent(false, &stand, false, false, Look::Path));
}

#[test]
fn lip_hold_holds_walk_swaps_but_not_stop_swaps() {
    // Swapping FORWARD|SPRINT -> FORWARD (walk key remains) holds for LIP_HOLD_TICKS.
    let mut hold = LipHold::default();
    assert_eq!(hold.hold(key::FORWARD | key::SPRINT, 1_000, false), key::FORWARD | key::SPRINT);
    hold.swapped(key::FORWARD, 1_000);
    assert_eq!(hold.hold(key::FORWARD | key::SPRINT, 1_050, false), key::FORWARD);
    assert_eq!(hold.hold(key::FORWARD | key::SPRINT, 1_150, false), key::FORWARD);
    assert_eq!(hold.hold(key::FORWARD | key::SPRINT, 1_200, false), key::FORWARD | key::SPRINT);

    // Swapping FORWARD -> 0 (stop) must NOT be held (holding 0 re-triggers glide/Braked loops).
    let mut stop = LipHold::default();
    assert_eq!(stop.hold(key::FORWARD, 2_000, false), key::FORWARD);
    stop.swapped(0, 2_000);
    assert_eq!(stop.hold(key::FORWARD, 2_050, false), key::FORWARD);
}

#[test]
fn blast_around_way_out_avoids_own_traps() {
    use grenade_threat::{Blast, Surroundings};
    let world = tactics::tests::field();
    let tactics = Tactics::new(world.clone(), 1.0);
    let grid = &world.grid;
    let tuning = Tuning::default();
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    let feet = Vec3::new(23.0, 0.0, 20.0);
    let rest = Vec3::new(20.0, 0.0, 20.0);
    let me = PlaceView { feet, velocity: [0.0, 0.0], known_at: 1_000, seen_at: 1_000, ..super::tests::on_the_slab(23.0, 0.0, 0.0) };
    let blast = Blast { rest, radius: 4.5, blast_at: 3_000 };
    let smoke = super::super::smoke::Clouds::default();
    let around_clean = BlastAround {
        tactics: &tactics,
        veil: smoke.veil(1_000, &tuning.smoke),
        stuck: &bot.stuck,
        traps: &bot.features.traps,
        side: Some(0),
        time: 1_000,
        objective: false,
    };
    let (first_to, _) = around_clean.way_out(&me, &blast, 8.0, 8.0, true).expect("clean way out");
    // Place an own trap directly on `first_to`; BlastAround must now pick a different floor clear of the trap.
    bot.features.traps.field = Arc::new(crate::v026g::bots::trap_know::TrapField::round(vec![first_to], grid));
    let around_trapped = BlastAround {
        tactics: &tactics,
        veil: smoke.veil(1_000, &tuning.smoke),
        stuck: &bot.stuck,
        traps: &bot.features.traps,
        side: Some(0),
        time: 1_000,
        objective: false,
    };
    let (avoided_to, _) = around_trapped.way_out(&me, &blast, 8.0, 8.0, true).expect("way out around own trap");
    assert!(
        avoided_to.distance_xz(first_to) >= traps::FIELD_M - 0.3,
        "BlastAround::way_out picked floor inside own trap: {avoided_to:?} vs trap {first_to:?}"
    );
}

#[test]
fn pace_escape_skips_trap_press_and_crouch_and_keeps_pinned_throw_aim() {
    let throw_aim = Some((1.2, 0.35));
    let trap_look = Some((0.0, -1.0));
    let react_look = Some((0.5, -0.5));

    // EscapeWhy::Grenade with pinned throw (`view_held = true`): skips trap/react presses & crouch,
    // clears AIM/FIRE/USE from press, but KEEPS throw_aim so the grenade finishes its arc.
    let mut over = reflex::Override { keys: key::AIM | key::CROUCH, fire: true, ..reflex::Override::default() };
    let mut press = key::AIM | key::USE;
    let mut crouch = false;
    let res = resolve_escape_and_traps(
        Pace::Escape(EscapeWhy::Grenade),
        &mut over,
        &mut press,
        &mut crouch,
        throw_aim,
        true,
        key::QUICK[0],
        Some(true),
        trap_look,
        key::AIM | key::FIRE,
        react_look,
    );
    assert_eq!(res.aim, throw_aim, "pinned throw aim must survive EscapeWhy::Grenade");
    assert!(!res.clear_track);
    assert!(res.hold_fire && res.clear_aim);
    assert_eq!(press, 0, "escape must strip AIM/FIRE/USE and skip trap/react keys");
    assert!(!crouch, "escape must skip trap.crouch");

    // EscapeWhy::Grenade without pinned throw (`view_held = false`): wipes aim and track.
    let mut over2 = reflex::Override::default();
    let mut press2 = 0;
    let mut crouch2 = false;
    let res2 = resolve_escape_and_traps(
        Pace::Escape(EscapeWhy::Grenade),
        &mut over2,
        &mut press2,
        &mut crouch2,
        throw_aim,
        false,
        key::QUICK[0],
        Some(true),
        trap_look,
        key::AIM | key::FIRE,
        react_look,
    );
    assert_eq!(res2.aim, None);
    assert!(res2.clear_track);
    assert_eq!(press2, 0);
    assert!(!crouch2);

    // EscapeWhy::Zone: skips trap/react presses & crouch so sprint is never lost, while keeping aim/fire.
    let mut over3 = reflex::Override { fire: true, keys: key::AIM, ..reflex::Override::default() };
    let mut press3 = 0;
    let mut crouch3 = false;
    let res3 = resolve_escape_and_traps(
        Pace::Escape(EscapeWhy::Zone),
        &mut over3,
        &mut press3,
        &mut crouch3,
        throw_aim,
        false,
        key::QUICK[0],
        Some(true),
        trap_look,
        key::AIM | key::FIRE,
        react_look,
    );
    assert_eq!(res3.aim, throw_aim);
    assert!(!res3.clear_track && !res3.hold_fire && res3.clear_aim);
    assert_eq!(press3, 0);
    assert!(!crouch3);
    assert!(over3.fire);
    assert_eq!(over3.keys & key::AIM, 0);
}

/// The far floor of [`gap`] lies this much higher, metres: too much for a body that walks over a gap of that width without a jump.
pub(super) const HIGHER_M: f32 = 0.6;

/// Two floors with a gap of 1.5 m between them, 20 m long, the far one [`HIGHER_M`] over the near one, and with `bridge` a ramp across it from
/// z 0 to 2.
pub(super) fn gap(bridge: bool) -> Tactics {
    use crate::v026g::bots::body::tests::floor;
    let mut triangles = [floor(0.0, 0.0, 10.0, 20.0, 0.0), floor(11.5, 0.0, 22.0, 20.0, HIGHER_M)].concat();
    if bridge {
        let up = |corner: Vec3| if corner.x > 10.0 { Vec3::new(corner.x, HIGHER_M, corner.z) } else { corner };
        let ramp = floor(10.0, 0.0, 11.5, 2.0, 0.0).map(|half| mapdata::Triangle { v: half.v.map(up), ..half });
        triangles.extend(ramp);
    }
    let grid = mapdata::WalkGrid::build(&triangles, [0.0, 0.0, 22.0, 20.0], 0.25, mapdata::Body::default());
    let sight = mapdata::RayTree::build(&triangles);
    Tactics::new(mapdata::World::assemble(mapdata::MapData::default(), grid.into(), sight.into()).into(), 1.0)
}

/// What the last resort searches with opens the links that are too much for the body, which the first search keeps off.
#[test]
fn the_last_resort_opens_the_strenuous_links() {
    let bot = Bot::new(1, 0, Side::FIRST, None, &Tuning::default());
    let links = mapdata::regions::ShutWalks::shut_walks_of(vec![(1, 2)]);
    let hard = RouteFilter::open().shutting_strenuous_links(Some(links.into()));
    assert!(hard.walks().is_some_and(|steps| steps.shut_walk_is(1, 2)));
    let unshut = unshut_route_filter(&bot, 10_000, &hard, None, None, RouteFilter::shutting_landings).expect("a last resort");
    assert!(unshut.walks().is_none());
}

/// A jump everyone makes falls short for the artefact's carrier, who walks slower than the others: he goes round by the bridge. Without a
/// bridge nothing else leads on, and he tries the jump as they do.
#[test]
fn the_artefacts_carrier_goes_round_a_long_jump_unless_nothing_else_leads_on() {
    let tuning = Tuning::default();
    let (from, to) = (Vec3::new(7.0, 0.0, 17.0), Vec3::new(14.5, HIGHER_M, 17.0));
    // Whether his route jumps, and whether it goes by the bridge.
    let goes = |tactics: &Tactics, carried: Carried| {
        let me = PlaceView { feet: from, velocity: [0.0, 0.0], carried, ..tests::on_the_slab(from.x, 0.0, 0.0) };
        let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
        bot.playing.intent = Intent::to(to, Pace::Walk);
        let view = MatchView::for_test(1_000, vec![me.clone()]);
        let mut searching = Searching::default();
        searching.new_poll(10_000, &[1, 0]);
        let mut press = body::PressMatch::default();
        let mut lanes = lane_draw::TeamLanes::default();
        let mut shared = DriveShared { searching: &mut searching, crew: SideState::fresh(Side::FIRST).crew, press: &mut press, lanes: &mut lanes };
        let tick = DriveTick { me: &me, tactics, tuning: &tuning, time: 1_000 };
        drive_tick_inner(&mut bot, tick, &view, &mut shared, &threat::Picture::default(), &mut RouteProgressCache::default());
        let (route, _) = bot.routing.route.expect("a way over");
        let any = |is: fn(&path::Waypoint) -> bool| route.points().iter().any(is);
        println!("{carried:?}: {:?}", route.points());
        (any(|point| point.jump.is_some()), any(|point| point.at.z < 3.0))
    };
    let (bridged, open) = (gap(true), gap(false));
    let (jumps, by_the_bridge) = ((true, false), (false, true));
    for (carried, way) in [(Carried::Nothing, jumps), (Carried::Battery(0), jumps), (Carried::Artefact, by_the_bridge)] {
        assert_eq!(goes(&bridged, carried), way, "{carried:?}, with a bridge");
        assert_eq!(goes(&open, carried), jumps, "{carried:?}, with none");
    }
}

#[test]
fn off_spin_backs_off_only_after_repeated_immediate_offs_at_same_spot() {
    let mut spin = OffSpin::default();
    let p = Vec3::new(10.0, 4.2, 10.0);
    // 1st immediate Off stays instant.
    assert!(!spin.record_off(p, 0));
    // 2nd immediate Off within 0.25 m XZ triggers backoff.
    assert!(spin.record_off(Vec3::new(10.1, 4.2, 10.0), 50));
    // Moving > 0.25 m XZ resets to count 1.
    assert!(!spin.record_off(Vec3::new(10.5, 4.2, 10.0), 50));
    assert!(spin.record_off(Vec3::new(10.55, 4.2, 10.0), 100));
    // Living > 150 ms clears the streak.
    assert!(!spin.record_off(Vec3::new(10.55, 4.2, 10.0), OFF_SPIN_AGE_MS + 1));
    assert!(!spin.record_off(Vec3::new(10.55, 4.2, 10.0), 0));
    // Walking > 150 ms or > 0.25 m clears the streak.
    spin.note_walk(Vec3::new(10.55, 4.2, 10.0), OFF_SPIN_AGE_MS + 1);
    assert!(!spin.record_off(Vec3::new(10.55, 4.2, 10.0), 0));
    // Non-Off route end (`clear`) resets.
    spin.clear();
    assert!(!spin.record_off(Vec3::new(10.55, 4.2, 10.0), 0));
}

#[test]
fn unshut_keeps_give_up_walk_shuts_closed_and_drains_off_route_walk_off_line() {
    use crate::v026g::bots::body::tests::floor;
    let tris = floor(0.0, 0.0, 10.0, 10.0, 0.0);
    let grid = mapdata::WalkGrid::build(&tris, [0.0, 0.0, 10.0, 10.0], 0.5, mapdata::Body::default());
    let a = grid.locate(Vec3::new(4.25, 0.0, 5.25), 0.5).expect("node a");
    let (b, _) = grid.links(a).find(|&(_, k)| k == mapdata::LinkKind::Walk).expect("walk link");
    let from = super::path::Waypoint { at: grid.position(a), node: a, jump: None, low: false };
    let next = super::path::Waypoint { at: grid.position(b), node: b, jump: None, low: false };

    let tuning = Tuning::default();
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    assert!(bot.stuck.shut_walk_on_give_up(10_000, &grid, from.at, from, next, Some(super::super::stuck::HeldBy::Keys), None, None, None));
    let hard = RouteFilter::open().shutting_walks(bot.stuck.shut_walks(10_000));
    assert!(hard.walks().is_some_and(|w| w.shut_walk_is(a, b)));

    // When only GiveUp walks are shut and no drops are lifted, `unshut_route_filter` returns None.
    assert!(unshut_route_filter(&bot, 10_000, &hard, None, None, RouteFilter::shutting_landings).is_none());
    // Even if `last_resort` lifts a drop shut, `unshut_route_filter` keeps the GiveUp walk closed.
    let with_lifted = unshut_route_filter(&bot, 10_000, &hard, None, Some(Vec::new()), RouteFilter::shutting_landings)
        .expect("drop last resort builds filter");
    assert!(with_lifted.walks().is_some_and(|w| w.shut_walk_is(a, b)));

    // Off-route walk-off completion finishes inside `drive_tick_inner` and logs its WalkOff line.
    let world = crate::v026g::bots::tactics::tests::field_with(|_| {});
    let tactics = Tactics::new(world, 1.0);
    let take_off = Vec3::new(30.0, 2.0, 30.0);
    let landing = Vec3::new(30.5, 0.0, 30.0);
    let wp = |at: Vec3| path::Waypoint { at, node: 0, jump: None, low: false };
    let mut drop_route = path::Route::new(vec![wp(Vec3::new(28.0, 2.0, 30.0)), wp(take_off), wp(landing)]).with_walk_offs(vec![
        path::WalkOffRelease {
            take_off,
            landing,
            let_go: path::LetGo::At(0.0),
            crouched: true,
            line: path::DropLine::ToLanding,
        },
    ]);
    let approach_pose = motor::Pose {
        feet: take_off + Vec3::new(0.05, 0.0, 0.0),
        yaw: kin::yaw_of([1.0, 0.0]),
        footing: motor::Footing::Ground,
        speed: 2.0,
        velocity: [2.0, 0.0],
        ..Default::default()
    };
    let _ = bot.motor.walk_with(&mut drop_route, &approach_pose, OFF_ROUTE_M, |_| true, None, None);
    assert!(bot.motor.letting_go(), "entered WalkOff::LetGo on route");

    // Play ends / returns `Intent::stay()`, clearing `bot.route`. Landing on ground off-route finishes `LetGo` cleanly.
    bot.routing.route = None;
    bot.playing.intent = Intent::stay();
    bot.reckoning.footing = motor::Footing::Ground;
    let me = PlaceView {
        feet: landing,
        yaw: kin::yaw_of([1.0, 0.0]),
        velocity: [0.0, 0.0],
        known_at: 10_000,
        seen_at: 10_000,
        ..super::tests::on_the_slab(landing.x, kin::yaw_of([1.0, 0.0]), 0.0)
    };
    let view = MatchView {
        mode: super::view::Mode::Teams(crate::v026g::bots::objective::TeamMode::Batteries),
        time: super::view::MatchTime::before_the_end(600.0, 600.0),
        world_time: 10_000,
        ..MatchView::for_test(10_000, vec![me.clone()])
    };
    let mut searching = Searching::default();
    let mut press = body::PressMatch::default();
    let mut lanes = lane_draw::TeamLanes::default();
    let mut route_prog = RouteProgressCache::default();
    let _ = drive_tick_inner(
        &mut bot,
        DriveTick { me: &me, tactics: &tactics, tuning: &tuning, time: 10_000 },
        &view,
        &mut DriveShared { searching: &mut searching, crew: SideState::fresh(Side::FIRST).crew, press: &mut press, lanes: &mut lanes },
        &threat::Picture::default(),
        &mut route_prog,
    );
    assert!(!bot.motor.letting_go(), "WalkOff::LetGo must terminate off-route in drive_tick");
    let walk_off_logs: Vec<_> = bot
        .logs.nav_log
        .take()
        .into_iter()
        .filter(|(_, line, _)| line.contains("walk-off") && line.contains("landed"))
        .collect();
    assert!(!walk_off_logs.is_empty(), "off-route walk-off completion must drain WalkOff log line");
}

#[test]
fn active_throw_suppresses_apart_nudge_and_emergency_threat_cancels_unpressed_throw() {
    use crate::v026g::bots::live_grenades::{LiveGrenade, Phase, Whose};

    let world = super::tests::slab();
    let tactics = crate::v026g::bots::tactics::Tactics::new(world.clone(), 1.0);
    let tuning = crate::v026g::bots::tuning::Tuning::default();

    // Start a smoke throw in Turning phase while a teammate stands 0.4 m to the side:
    // active throw must suppress non-emergency `apart::key_away` sideways nudges.
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    bot.reflex.set_smoke_key(Some(key::QUICK[3]));
    let target = Vec3::new(30.0, 0.0, 42.0);
    let smoke_plan = super::smoke::SmokePlan {
        at: target,
        aim: super::smoke::SmokeAim { yaw: 0.0, pitch: 0.25, rest: target },
        for_use: super::smoke::SmokeUse::CrossLane,
        covers_m: 6.0,
        line: super::smoke::SmokeLine { eye: target, target, crossing: target },
        placed_by: super::smoke::PlacedBy::Between,
    };
    assert!(bot.reflex.start_smoke(smoke_plan, 2_000, None));

    let me = PlaceView {
        feet: Vec3::new(30.0, 0.0, 30.0),
        yaw: 0.0,
        velocity: [0.0, 0.0],
        ..super::tests::on_the_slab(30.0, 0.0, 0.0)
    };
    let close_mate = PlaceView {
        place: 2,
        side: Side::FIRST,
        feet: Vec3::new(30.4, 0.0, 30.0),
        ..me.clone()
    };
    let view = MatchView {
        mode: super::view::Mode::Teams(crate::v026g::bots::objective::TeamMode::Batteries),
        time: super::view::MatchTime::before_the_end(600.0, 600.0),
        world_time: 2_050,
        ..MatchView::for_test(2_050, vec![me.clone(), close_mate])
    };
    let mut searching = Searching::default();
    // What `Searching::default()` was before its lanes were made by a poll: two teams' lanes, no floors.
    searching.new_poll(0, &[1, 0]);
    let mut press = body::PressMatch::default();
    let mut lanes = lane_draw::TeamLanes::default();
    let mut route_prog = RouteProgressCache::default();
    let decision = drive_tick_inner(
        &mut bot,
        DriveTick { me: &me, tactics: &tactics, tuning: &tuning, time: 2_050 },
        &view,
        &mut DriveShared { searching: &mut searching, crew: SideState::fresh(Side::FIRST).crew, press: &mut press, lanes: &mut lanes },
        &threat::Picture::default(),
        &mut route_prog,
    );
    assert_eq!(
        decision.keys & (key::LEFT | key::RIGHT | key::FORWARD | key::BACK),
        0,
        "apart::key_away must not nudge thrower sideways during active throw: keys={:#x}",
        decision.keys
    );

    // Emergency live grenade right at the bot's feet cancels the unpressed Turning throw once noticed.
    let mut bot2 = Bot::new(1, 0, Side::FIRST, None, &tuning);
    bot2.reflex.set_smoke_key(Some(key::QUICK[3]));
    assert!(bot2.reflex.start_smoke(smoke_plan, 2_000, None));
    let mut threat_view = view.clone();
    threat_view.grenades.push(LiveGrenade {
        by: 9,
        side: Side::SECOND,
        press: 500,
        phase: Phase::Flying {
            launched: 1_400,
            lands: 1_900,
            rest: me.feet + Vec3::new(0.5, 0.1, 0.5),
        },
        grenade: *super::arc::Grenade::bots(),
        whose: Whose::Bot,
    });
    for t in (2_050..=2_800).step_by(50) {
        threat_view.clock = t;
        threat_view.world_time = t;
        let _ = drive_tick_inner(
            &mut bot2,
            DriveTick { me: &me, tactics: &tactics, tuning: &tuning, time: t },
            &threat_view,
            &mut DriveShared { searching: &mut searching, crew: SideState::fresh(Side::FIRST).crew, press: &mut press, lanes: &mut lanes },
            &threat::Picture::default(),
            &mut route_prog,
        );
        if !bot2.reflex.throwing_or_smoking() {
            break;
        }
    }
    assert!(
        !bot2.reflex.throwing_or_smoking(),
        "emergency grenade_threat must cancel unpressed Turning smoke throw"
    );
}

/// `CastKeys::Tap(_)` (`press_tapping()`) is exempt from the lip guard so `BACK`/`LEFT`/`RIGHT` placement
/// taps from rest toward a stored take-off rest are not braked.
#[test]
fn lip_guard_exempts_forecast_placement_taps() {
    let world = crate::v026g::bots::tactics::tests::field_with(|_| {});
    let tactics = Tactics::new(world, 1.0);
    let tuning = Tuning::default();
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    bot.motor.feel.lip_guard_ticks = 2;
    bot.motor.test_line_up();
    let me = super::tests::on_the_slab(0.3, kin::yaw_of([1.0, 0.0]), 0.0);
    bot.motor.test_press_tapping(key::BACK);
    let mut decision = Decision { keys: key::BACK, ..Default::default() };
    guard_keys(&mut bot, &mut decision, &me, &tactics, &tuning, 5_000);
    assert_eq!(decision.keys, key::BACK, "placement tap must not be braked by lip guard");
    assert_eq!(bot.bench.guard, 5, "placement tap must exit via the left/exempt branch");
}

/// [shut links] The drive's filters judge the own traps' links by the body's feet and the goal's floor: from a lip 0.3 m from its
/// own trap below (a stranded body's feet, on no floor, too) the drop off it stays open, as the route check takes it; from far
/// off it is shut; the narrow fallback's filter is given the same ends.
#[test]
fn the_drives_filters_judge_trap_links_by_the_feet_and_the_goal() {
    use crate::v026g::bots::trap_know::TrapField;
    use crate::v026g::bots::traps::{FALLBACK_REACH_M, OWN_TRAP_CLEAR_M};
    let (grid, from, to) = crate::v026g::bots::trap_know::tests::lip_drop();
    let (top, low) = (grid.position(from), grid.position(to));
    let length = top.distance_xz(low);
    let along = Vec3::new((top.x - low.x) / length, 0.0, (top.z - low.z) / length);
    let trap = Vec3::new(top.x + along.x * 0.3, low.y, top.z + along.z * 0.3);
    let tuning = Tuning::default();
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
    bot.features.traps.field = std::sync::Arc::new(TrapField::round_within(vec![trap], &grid, OWN_TRAP_CLEAR_M).shutting_links(&grid));
    let goal = grid.locate(Vec3::new(19.0, 2.0, 2.0), 1.5);
    let far = Vec3::new(0.0, 4.0, 2.0);
    let drop_shut = |filter: RouteFilter| filter.walks().is_some_and(|w| w.shut_walk_is(from, to));
    let hard = |feet: Vec3, here: Option<NodeId>| drive_hard_filter(&bot, Vec::new(), here, feet, goal, &grid);
    assert!(!drop_shut(hard(top, Some(from))), "from the lip");
    assert!(!drop_shut(hard(top + Vec3::new(0.0, 0.6, 0.0), None)), "stranded above the lip, on no floor");
    assert!(drop_shut(hard(far, grid.locate(far, 1.5))), "from far off");
    let narrow = std::sync::Arc::new(TrapField::round_within(vec![trap], &grid, FALLBACK_REACH_M).shutting_links(&grid));
    let fallback = |feet: Vec3| route_trap_ends(traps::filter_within(&bot, &narrow, Vec::new(), grid.locate(feet, 1.5)), feet, goal, &grid);
    assert!(!drop_shut(fallback(top)), "the fallback from the lip");
}
