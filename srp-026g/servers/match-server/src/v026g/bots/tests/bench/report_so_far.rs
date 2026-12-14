//! The report's counts of the run so far: they go on from match to match.

use super::*;
use super::report::Report;

/// The bodies' steps and flights.
pub(super) fn bodies(m: &mut MatchBench, _: &mut Report) {
    let MatchBench { ref bots, .. } = *m;
    // [A318] Whether the reckoning takes the client's walk tick in the bench's matches (it did not before the world's walker).
    eprintln!("route hash: camper {:016x} bots {:016x}", bots.bench_route_hash[0], bots.bench_route_hash[1]);
    eprintln!("walker_holds so far: {}", crate::v026g::bots::body::walker_holds::count());
    let (left, ground, held) = crate::v026g::bots::body::kept_edges::counts();
    eprintln!("kept edges so far: left the floor {left}, the walker's ground under the feet {ground}, no floor under it {held}");
    let [climbed, falls, fell_landed, handed, no_climb_in_air] = super::super::standin_jump::kept_moves::counts();
    eprintln!(
        "stand-in kept moves so far: climbs {climbed}, steps in the air over the lattice's walk that climbed nothing {no_climb_in_air}; falls {falls} (landed {fell_landed}, handed back {handed})"
    );
    let [stepped, placed, flown, clip, blocked] = super::super::standin_jump::client_moves::counts();
    eprintln!(
        "stand-in client bodies so far: steps {stepped}, placed anew {placed}, forward presses flown {flown}, side or back presses on the clip {clip}, moves an enemy held {blocked}"
    );
}

/// The route jumps' presses, the risers and the aim.
pub(super) fn presses(_: &mut MatchBench, _: &mut Report) {
    let gate = crate::v026g::bots::drive::press_gate::counts();
    eprintln!("jump press gate so far: let through {}, dropped in the air {}, held through a crouch {}", gate[0], gate[1], gate[2]);
    let saved = crate::v026g::bots::stamina::counts::saved_worlds();
    eprintln!("stamina saved worlds so far: {} (reckoned 5+ off {}, 20+ off {})", saved[0], saved[1], saved[2]);
    let riser = crate::v026g::bots::drive::riser_counts::counts();
    eprintln!(
        "risers so far: sprinted ticks {}, jumps {}, neither ticks {}, flown press not makeable ticks {}, no press ticks {}, \
         refused and planned again {}, sprint held at the face past the lift's wait ticks {}; \
         gap landings let go ticks {}; flown presses backed off: off the height {}, slow too fast {}, off the lead {}, off the line {}, cap too slow {}",
        riser[0],
        riser[1],
        riser[2],
        riser[3],
        riser[4],
        riser[5],
        riser[6],
        crate::v026g::bots::motor::stays::count(),
        crate::v026g::bots::motor::flown_presses::counts()[0],
        crate::v026g::bots::motor::flown_presses::counts()[1],
        crate::v026g::bots::motor::flown_presses::counts()[2],
        crate::v026g::bots::motor::flown_presses::counts()[3],
        crate::v026g::bots::motor::flown_presses::counts()[4]
    );
    // [fix-move] The sights-up's last corner and its yields.
    let (picks, aimed, yields) = crate::v026g::bots::reflex::sights_up_counts::counts();
    eprintln!(
        "sights up so far: picked from the eye {}, from a corner {}, in sight of neither {}; aimed ticks eye {}, corner {}; \
         quiet looks yielded ticks riser {}, jump {}",
        picks[0], picks[1], picks[2], aimed[0], aimed[1], yields[0], yields[1]
    );
    // [D8] Bursts held through the bot's own closed ray with the target in sight.
    let held = crate::v026g::bots::reflex::burst_rays::counts();
    eprintln!("burst rays so far: held ticks view ray {}, aim ray {}", held[0], held[1]);
    // [loops] Waits at a route jump's press point that spent a try.
    eprintln!(
        "press waits so far: tries spent {}, ticks held still with the walk held at a link {}",
        crate::v026g::bots::motor::press_waits::count(),
        crate::v026g::bots::motor::press_waits::blocked_count()
    );
    // [press forecast] The forecast presses' events (`motor::PressFlyer`), slot by slot.
    {
        use crate::v026g::bots::motor::press_casts;
        let slots: Vec<String> = press_casts::SLOTS.iter().map(|&slot| format!("{slot:?} {}", press_casts::get(slot))).collect();
        eprintln!("press forecasts so far: {}", slots.join(", "));
        use crate::v026g::bots::motor::takeoff_rests;
        let rests: Vec<String> = takeoff_rests::SLOTS.iter().map(|&slot| format!("{slot:?} {}", takeoff_rests::get(slot))).collect();
        eprintln!("take-off rests so far: {}", rests.join(", "));
    }
}

/// The guards, the view schedule and the client's steps.
pub(super) fn guards(_: &mut MatchBench, _: &mut Report) {
    // [drop give-ups] Ticks the lip guard left to the route's own walk-off.
    eprintln!("walk-off guard so far: ticks left to the route's walk-off {}", crate::v026g::bots::drive::walk_off_guards::count());
    // [fix-lip] Ticks the lip guard left to a route jump's flight after its carry.
    eprintln!("jump air guard so far: ticks left in a route jump's flight after its carry {}", crate::v026g::bots::drive::jump_air_left::count());
    // [A416] The view schedule.
    let view = crate::v026g::bots::view_schedule::counts::counts();
    eprintln!("view schedule so far: glances begun {}, cut at their most {}, look ticks held on the course {}", view[0], view[1], view[2]);
    let (ground, client, moved) = crate::v026g::bots::body::client_steps::all();
    eprintln!("client_step so far: reckoned ground steps {ground}, client steps {client}, moved otherwise {moved}");
    let (kept, kept_ns) = crate::v026g::bots::body::client_steps::kept_all();
    eprintln!("kept_step so far: steps {kept}, ns {kept_ns}, ns a step {}", kept_ns.checked_div(kept).unwrap_or(0));
}
