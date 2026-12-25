//! How a man goes who does his duty while nothing is wrong: on his feet. He leaps over nothing, climbs nothing that takes a jump, and drops off
//! nothing. Where no such way leads he stays where he is, and the log says so ([`super::route_rules::no_way_line`]).
//!
//! Alarmed, he goes any way, as every bot does. What he jumped onto then may have no way down on foot: until a way on foot is found again he goes
//! back by any way too ([`super::super::bot_state::BotRouting::strayed`]).

use std::sync::Arc;

use super::super::{Bot, body, path, plays};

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

impl Bot {
    /// Whether what he does now is done on foot.
    pub(in super::super) fn goes_on_foot(&self) -> bool {
        self.playing.running.as_ref().is_some_and(plays::Running::goes_on_foot)
    }

    /// Whether he leaves the ground now if his body can.
    pub(in super::super) fn may_leap(&self) -> bool {
        !self.goes_on_foot() || self.routing.strayed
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
        press: body::PressMatch,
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
        fn new() -> Self {
            let tuning = Tuning::default();
            Self { bot: Bot::new(1, 0, Side::FIRST, None, &tuning), tuning, press: Default::default(), time: 1_000 }
        }

        fn on_his_duty(mut self) -> Self {
            self.goes_back_to_his_duty();
            self
        }

        fn goes_back_to_his_duty(&mut self) {
            let waits = plays::follow::State::Waits { at: Vec3::ZERO, left: Default::default() };
            self.bot.playing.running = Some(plays::Running::Follow(waits));
        }

        /// One tick after his last way and its no-way are forgotten.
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
            let mut shared = DriveShared { searching: &mut searching, crew, press: &mut self.press, lanes: &mut lanes };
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

    const HERE: Vec3 = Vec3::new(7.0, 0.0, 17.0);
    const THERE: Vec3 = Vec3::new(14.5, HIGHER_M, 17.0);

    /// The way there takes a jump up over the gap, and the way back a drop over it.
    #[test]
    fn a_man_on_his_duty_goes_round_by_the_bridge_and_stands_where_there_is_none() {
        for (from, to) in [(HERE, THERE), (THERE, HERE)] {
            let mut man = Walker::new().on_his_duty();
            assert_eq!(man.goes(&gap(true), from, to), Way::ByTheBridge, "to {to:?}");
            assert_eq!(man.goes(&gap(false), from, to), Way::Stands, "to {to:?}");
            assert_eq!(Walker::new().goes(&gap(true), from, to), Way::OverTheGap, "any other bot, to {to:?}");
        }
    }

    /// In a fight he jumped the gap, and no way on foot leads back over it. Once he has found one, he leaps no more.
    #[test]
    fn who_has_strayed_in_an_alarm_goes_back_by_any_way_until_one_on_foot_is_found() {
        let mut man = Walker::new();
        assert_eq!(man.goes(&gap(false), HERE, THERE), Way::OverTheGap);
        man.goes_back_to_his_duty();
        assert_eq!(man.goes(&gap(false), THERE, HERE), Way::OverTheGap);
        assert_eq!(man.goes(&gap(true), THERE, HERE), Way::ByTheBridge);
        assert_eq!(man.goes(&gap(false), THERE, HERE), Way::Stands);
    }
}
