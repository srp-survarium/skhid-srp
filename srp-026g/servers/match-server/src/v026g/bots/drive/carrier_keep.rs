use std::ops::ControlFlow;

use super::ctx::DriveCtx;
use super::{Decision, Go, Pace, Vec3, AVOID_ARRIVE_M, carrier_strike, plays};

/// Out of an enemy carrier's strike.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, view, tactics, tuning, time, reacts, held, ref mut intent, ref mut over, ref mut aim, .. } = *ctx;
    // [patch 143] An enemy carrier it sees within his strike's reach (`carrier_strike.rs`): out of it, whatever the play
    // wants; the reflex still aims and fires at him. A grenade's blast (below) comes first. The battery in his hands is
    // what it sees of him.
    // One that wins by its own strike keeps from nobody: it strikes first (`strike.rs`).
    let objective = view.objective();
    let keep_s = tuning.number(plays::strike::n::KEEP_S);
    if reacts && !held && !objective.wins_by_strike(me) {
        let mut comes = false;
        let carriers = bot.memory.all_seen(time, view.clock).into_iter().filter_map(|track| {
            let him = view.place(track.who())?;
            (view.is_foe(me.side, him) && him.carried.battery().is_some()).then(|| {
                comes |= keep_s > 0.0 && objective.wins_by_strike(him);
                (track.who(), track.at())
            })
        });
        let carriers: Vec<_> = carriers.collect();
        // One who wins by his strike comes for them: kept farther from, by open ground, round him where a wall is behind them.
        let head_start = if comes { carrier_strike::head_start_m(keep_s) } else { 0.0 };
        let reach = carrier_strike::reach_m(carrier_strike::melee_distance_m(), tactics.world.grid.body().radius) + head_start;
        let keep = carrier_strike::keep_off(me.feet, carriers.iter().copied(), reach).map(|(who, to)| {
            let fine = |&to: &Vec3| tactics.fine_goal(to, time, bot.map_side);
            let him = carriers.iter().find(|c| c.0 == who && comes).map(|c| c.1);
            let mut ways = him.into_iter().flat_map(|him| carrier_strike::ways_off(me.feet, him, to.distance_xz(him)));
            let open = |to: &Vec3| fine(to) && tactics.clear_line_for(me.feet, *to, time, bot.map_side, false);
            ways.find(open).or_else(|| Some(to).filter(fine))
        });
        if let Some(to) = keep {
            bot.measured.carrier_keep.ticks += 1;
            bot.measured.carrier_keep.began += u32::from(!bot.walking.carrier_keeping);
            if let Some(to) = to {
                if bot.reflex.cancel_unpressed_throw("carrier_strike") {
                    *aim = None;
                    over.look_at = None;
                    bot.motor.view.track = None;
                    bot.motor.view.turn_time = None;
                }
                intent.go = Go::To {
                    at: to,
                    within_m: AVOID_ARRIVE_M,
                };
                intent.crouch = false;
                intent.pace = Pace::Run;
                intent.objective = false;
                intent.straight = false;
            } else {
                bot.measured.carrier_keep.no_way += 1;
            }
        }
        bot.walking.carrier_keeping = keep.is_some();
    } else {
        bot.walking.carrier_keeping = false;
    }
    ControlFlow::Continue(())
}

#[cfg(test)]
mod tests {
    use super::super::ctx::{DriveCtx, DriveShared};
    use super::super::tests::on_the_slab;
    use super::super::{Bot, DriveTick, Intent, MatchView, PlaceView, RouteProgressCache, Searching, Tactics, Tuning, body, lane_draw, threat};
    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::know::{Percept, Source};
    use crate::v026g::bots::objective::Mode;
    use crate::v026g::bots::side::Side;
    use crate::v026g::bots::side_states::SideState;

    /// Where a body at (20, 30) goes whose play stands still, by an enemy with a battery `m` metres ahead of it. None: it stays.
    fn steps_to(tactics: &Tactics, sides: [Side; 2], mine: Option<usize>, m: f32) -> Option<Vec3> {
        let tuning = Tuning::default();
        let feet = Vec3::new(20.0, 0.0, 30.0);
        let me = PlaceView { side: sides[0], carried: mine.into(), feet, ..on_the_slab(20.0, 0.0, 0.0) };
        let him = PlaceView { place: 1, side: sides[1], carried: Carried::Battery(1), feet: feet + Vec3::new(m, 0.0, 0.0), ..me.clone() };
        let mut bot = Bot::new(1, 0, sides[0], None, &tuning);
        for time in [59_600, 60_000] {
            let seen = Percept { who: 1, at: him.feet, error_m: 0.0, time, source: Source::Seen, busy: false };
            bot.memory.update(&[seen], time, |_| 200, 3_000, 20_000);
        }
        bot.playing.intent = Intent::stay();
        let view = MatchView { mode: Mode::with_batteries(sides[0]), ..MatchView::for_test(60_000, vec![me.clone(), him]) };
        let mut searching = Searching::default();
        let (mut press, mut lanes, mut route_prog) = (body::PressMatch::default(), lane_draw::TeamLanes::default(), RouteProgressCache::default());
        let mut shared = DriveShared { searching: &mut searching, crew: SideState::fresh(sides[0]).crew, press: &mut press, lanes: &mut lanes };
        let threat = threat::Picture::default();
        let tick = DriveTick { me: &me, tactics, tuning: &tuning, time: 60_000 };
        let mut ctx = DriveCtx::open(&mut bot, tick, &view, &mut shared, &threat, &mut route_prog);
        ctx.reacts = true;
        assert!(run(&mut ctx).is_continue());
        match ctx.intent.go {
            Go::To { at, .. } => Some(at),
            Go::Stay => None,
        }
    }

    /// A striker comes for them: they back off from farther than from a team's carrier, who only passes. He himself backs off from
    /// nobody.
    #[test]
    fn a_body_that_wins_by_its_strike_is_kept_from_sooner_and_keeps_from_nobody() {
        let (teams, lone) = ([Side::FIRST, Side::SECOND], [Side::Lone(0), Side::Lone(1)]);
        let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
        assert!(steps_to(&tactics, teams, None, 2.0).is_some());
        assert_eq!(steps_to(&tactics, teams, None, 4.0), None, "out of a carrier's reach");
        let off = steps_to(&tactics, lone, None, 4.0).expect("a striker 4 m off comes");
        assert!(off.x < 18.0, "away from him: {off:?}");
        assert_eq!(steps_to(&tactics, lone, None, 7.0), None);
        assert_eq!(steps_to(&tactics, lone, Some(0), 2.0), None, "it strikes first");
    }

    /// The way straight off is shut by a wall: round him, not into his strike.
    #[test]
    fn with_a_wall_behind_it_a_body_goes_round_a_striker() {
        let wall = crate::v026g::bots::body::tests::wall_x(19.0, 20.0, 40.0);
        let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field_with_solids(&wall, |_| {}), 1.0);
        let at = steps_to(&tactics, [Side::Lone(0), Side::Lone(1)], None, 4.0).expect("a way round");
        assert!(at.x > 19.0 && (at.z - 30.0).abs() > 3.0, "{at:?}");
    }
}
