//! How a man goes who does his duty while nothing is wrong: on his feet. He leaps over nothing, climbs nothing that takes a jump, and drops off
//! nothing.
//!
//! Where no such way leads, or only a long one ([`LONG`]), a man of the players' own leaps, so that they never lose him: with the run-up and
//! the gait of any other bot ([`runs_up`]), and not down where it would kill him. A guard stays where he is, and the log says so
//! ([`super::route_rules::no_way_line`]).
//!
//! Alarmed, he goes any way, as every bot does. What he jumped onto then may have no way down on foot: until a way on foot is found again he goes
//! back by any way too ([`super::super::bot_state::BotRouting::strayed`]).

use std::sync::Arc;

use super::super::tactics::Access;
use super::super::{Bot, Intent, Pace, body, path, plays};
use super::ctx::DriveTick;
use super::{body_reach, drive_hard_filter};

/// The way on foot is a long one when it is more than so many times as long as the shortest way.
const LONG: f32 = 2.0;
/// He runs from so far before a leap, metres: a sprint jump is lined up from 4.5 m before it, and he has to be at a run by then.
const RUN_UP_M: f32 = 6.0;

/// The map's links that he does not go.
pub(in super::super) fn links_off_foot(press: &body::PressMatch, grid: &mapdata::WalkGrid) -> Arc<mapdata::regions::ShutWalks> {
    press.links_off_foot.get_or_init(|| ::on_foot::links_off_foot(grid).into()).clone()
}

/// He has found this way. A strayed man's that is all on foot leads him back to where he may keep to his feet.
pub(super) fn has_found(bot: &mut Bot, route: Option<&path::Route>, press: &body::PressMatch) {
    let (true, Some(route), Some(shut)) = (bot.goes_on_foot(), route, press.links_off_foot.get()) else {
        return;
    };
    if route.points().windows(2).all(|step| !shut.shut_walk_is(step[0].node, step[1].node)) {
        bot.routing.strayed = false;
    }
}

/// The way that a man of the players' own takes for this one, which is on foot: the shortest there is if this is a long one.
pub(super) fn or_over_a_leap(bot: &Bot, tick: DriveTick<'_>, objective: bool, route: Option<path::Route>) -> Option<path::Route> {
    /// So many floors the search for the shortest may ask: it goes straight there.
    const MOST_FLOORS: usize = 10_000;
    let on_foot = route?;
    let DriveTick { me, tactics, time, .. } = tick;
    let (Some(from), Some(to), true) = (on_foot.points().first(), on_foot.points().last(), bot.goes_with_the_players()) else {
        return Some(on_foot);
    };
    if on_foot.length() <= LONG * (to.at - from.at).length() {
        return Some(on_foot);
    }
    let grid = &tactics.world.grid;
    let landings = bot.stuck.shut_landings_from(time, me.feet, true).collect();
    let any_way = drive_hard_filter(bot, landings, grid.locate(me.feet, 1.5), me.feet, Some(to.node), grid)
        .with_reach(body_reach(bot, me, time))
        .shutting_walks(bot.stuck.shut_walks(time));
    let access = Access { time, side: bot.map_side, objective };
    let shortest = tactics.start_route(from.node, to.node, access, &any_way, &mut { MOST_FLOORS }).ok().flatten();
    Some(shortest.filter(|shortest| on_foot.length() > LONG * shortest.length()).unwrap_or(on_foot))
}

/// What a man on his duty means to do, at a run where his way leaps before him: he leaps only where he has to, and then as an alarmed man does.
pub(super) fn runs_up(bot: &Bot, me: &super::super::PlaceView, intent: Intent) -> Intent {
    let leaps_soon = |(route, _): &(path::Route, _)| {
        let (gone_m, _) = route.progress_peek(me.feet);
        route.next_jump(gone_m).is_some_and(|(_, before_m)| before_m <= RUN_UP_M)
    };
    if bot.goes_on_foot() && bot.routing.route.as_ref().is_some_and(leaps_soon) {
        Intent { pace: Pace::Run, crouch: false, ..intent }
    } else {
        intent
    }
}

impl Bot {
    /// Whether what he does now is done on foot.
    pub(in super::super) fn goes_on_foot(&self) -> bool {
        self.playing.running.as_ref().is_some_and(plays::Running::goes_on_foot)
    }

    fn goes_with_the_players(&self) -> bool {
        self.playing.running.as_ref().is_some_and(plays::Running::goes_with_the_players)
    }

    /// Whether he leaps now where nothing else leads on.
    pub(in super::super) fn may_leap(&self) -> bool {
        !self.goes_on_foot() || self.goes_with_the_players() || self.routing.strayed
    }
}

#[cfg(test)]
mod tests {
    use super::super::carrier_tests::{HIGHER_M, gap};
    use super::super::route_rules::RouteProgressCache;
    use super::super::*;
    use crate::v026g::bots::side::Side;
    use crate::v026g::bots::side_states::SideState;

    /// A bot on one side of [`gap`], who goes to the other.
    struct Walker {
        bot: Bot,
        tuning: Tuning,
        time: u32,
    }

    /// How he gets there.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Way {
        ByTheBridge,
        OverTheGap,
        /// He has none, presses no key to walk, and the log says why.
        Stands,
    }

    impl Walker {
        /// None: he has no duty now, like any bot of a match.
        fn who(does: Option<plays::Running>) -> Self {
            let tuning = Tuning::default();
            let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
            bot.playing.running = does;
            Self { bot, tuning, time: 1_000 }
        }

        /// One tick after his last way and its no-way are forgotten. What a match keeps of its one map is new: each call may bring another.
        fn goes(&mut self, tactics: &Tactics, from: Vec3, to: Vec3) -> Way {
            self.time += 60_000;
            self.bot.set_route(None, self.time);
            self.bot.routing.no_ways.forget_no_ways();
            self.bot.playing.intent = Intent::to(to, Pace::Walk);
            let me = PlaceView { feet: from, velocity: [0.0, 0.0], ..tests::on_the_slab(from.x, 0.0, 0.0) };
            let view = MatchView::for_test(self.time, vec![me.clone()]);
            let mut searching = Searching::default();
            searching.new_poll(10_000, &[1, 0]);
            let mut lanes = lane_draw::TeamLanes::default();
            let crew = SideState::fresh(Side::FIRST).crew;
            let mut press = body::PressMatch::default();
            let mut shared = DriveShared { searching: &mut searching, crew, press: &mut press, lanes: &mut lanes };
            let tick = DriveTick { me: &me, tactics, tuning: &self.tuning, time: self.time };
            let picture = threat::Picture::default();
            let decision = drive_tick_inner(&mut self.bot, tick, &view, &mut shared, &picture, &mut RouteProgressCache::default());
            let Some((route, _)) = &self.bot.routing.route else {
                assert_eq!(decision.keys & (key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::JUMP), 0);
                let logged = self.bot.logs.nav_log.take();
                assert!(logged.iter().any(|(_, line, _)| line.contains("it goes on foot")), "{logged:?}");
                return Way::Stands;
            };
            if route.points().iter().any(|point| point.at.z < 3.0) { Way::ByTheBridge } else { Way::OverTheGap }
        }
    }

    fn guards() -> Option<plays::Running> {
        Some(plays::Running::Sentry(plays::sentry::Gaze::just_begun()))
    }

    fn goes_with_the_players() -> Option<plays::Running> {
        let waits = plays::follow::State::Waits { at: Vec3::ZERO, covers: false, left: Default::default() };
        Some(plays::Running::Follow(waits))
    }

    /// On either side of the gap, so far from the bridge that the way by it is five times as long.
    const FAR: [Vec3; 2] = [Vec3::new(7.0, 0.0, 17.0), Vec3::new(14.5, HIGHER_M, 17.0)];
    /// And so near that it is half as long again.
    const NEAR: [Vec3; 2] = [Vec3::new(7.0, 0.0, 5.0), Vec3::new(14.5, HIGHER_M, 5.0)];

    /// Both ways over: the one takes a jump up, and the other a drop.
    fn both_ways([one, other]: [Vec3; 2]) -> [(Vec3, Vec3); 2] {
        [(one, other), (other, one)]
    }

    #[test]
    fn a_guard_goes_round_by_the_bridge_however_far_and_stands_where_there_is_none() {
        for (from, to) in both_ways(FAR) {
            let mut guard = Walker::who(guards());
            assert_eq!(guard.goes(&gap(true), from, to), Way::ByTheBridge, "to {to:?}");
            assert_eq!(guard.goes(&gap(false), from, to), Way::Stands, "to {to:?}");
            assert_eq!(Walker::who(None).goes(&gap(true), from, to), Way::OverTheGap, "any other bot, to {to:?}");
        }
    }

    #[test]
    fn a_friend_goes_round_unless_that_is_far_and_leaps_where_there_is_no_bridge() {
        for (from, to) in both_ways(NEAR) {
            assert_eq!(Walker::who(goes_with_the_players()).goes(&gap(true), from, to), Way::ByTheBridge, "to {to:?}");
        }
        for (from, to) in both_ways(FAR) {
            for bridge in [true, false] {
                assert_eq!(Walker::who(goes_with_the_players()).goes(&gap(bridge), from, to), Way::OverTheGap, "to {to:?}, {bridge}");
            }
        }
    }

    /// In a fight he jumped the gap, and no way on foot leads back over it. Once he has found one, he leaps no more.
    #[test]
    fn a_guard_who_has_strayed_in_an_alarm_goes_back_by_any_way_until_one_on_foot_is_found() {
        let [here, there] = FAR;
        let mut guard = Walker::who(None);
        assert_eq!(guard.goes(&gap(false), here, there), Way::OverTheGap);
        guard.bot.playing.running = guards();
        assert_eq!(guard.goes(&gap(false), there, here), Way::OverTheGap);
        assert_eq!(guard.goes(&gap(true), there, here), Way::ByTheBridge);
        assert_eq!(guard.goes(&gap(false), there, here), Way::Stands);
    }

    #[test]
    fn a_friend_of_whom_nothing_is_known_drops_as_a_whole_man_and_not_on_trust() {
        let pain_room = |who: &Walker| match body_reach(&who.bot, &tests::on_the_slab(7.0, 0.0, 0.0), 1_000).fall {
            mapdata::FallRoom::Survives(body) => Some((body.pain, body.fall_scale)),
            mapdata::FallRoom::Any => None,
        };
        let whole = Some((crate::v026g::bots::pools::Pools::FULL.pain, 1.0));
        assert_eq!(pain_room(&Walker::who(goes_with_the_players())), whole);
        assert_eq!(pain_room(&Walker::who(None)), None, "any other bot");
    }

    /// Whatever his pace, he runs from a few metres before the leap on.
    #[test]
    fn a_friend_runs_up_to_a_leap() {
        let [from, to] = FAR;
        let mut friend = Walker::who(goes_with_the_players());
        assert_eq!(friend.goes(&gap(false), from, to), Way::OverTheGap);
        let sneaks = Intent::to(to, Pace::Sneak).crouched();
        let me = PlaceView { feet: from, ..tests::on_the_slab(from.x, 0.0, 0.0) };
        let means = |bot: &Bot| super::runs_up(bot, &me, sneaks);
        assert_eq!((means(&friend.bot).pace, means(&friend.bot).crouch), (Pace::Run, false));
        friend.bot.playing.running = None;
        assert_eq!(means(&friend.bot), sneaks, "any other bot keeps its own pace");
    }
}
