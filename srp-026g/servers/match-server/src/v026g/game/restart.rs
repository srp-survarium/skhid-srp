//! The squad's restart from its last checkpoint: the black, the rule's `Restart` with every body's leave, the run put
//! back, everybody in again, and the players let go. From the first of these to the last the story stands.

use std::time::Instant;

use mission_rule::{Command, View};
use mission_run::run::Camera;

use super::mission::People;
use super::story::Story;
use super::{Game, TICK_MS};

/// In milliseconds. So long the black has before the games are told to begin anew, so that nobody sees the squad jump.
const DARK_BEFORE_MS: u32 = 1_000;
/// In milliseconds, from the games' beginning anew: the black lasts so long at the least,
const BACK_AFTER_MS: u32 = 4_000;
/// and so long at the most, whoever is not back by then.
const BACK_BY_MS: u32 = 10_000;
/// How long the games may still show a restart's black although a short scene has told them a picture, before they are
/// given the players back. The picture stands within about a second behind three actors' commands, and a command that
/// got lost is sent again after another: this is for the one that never arrives.
const BLACK_AT_MOST_MS: u32 = 5_000;
/// In milliseconds: the most that one restart adds to the match beside the time that is played again.
pub(super) const HOLDS_AT_MOST_MS: u32 = DARK_BEFORE_MS + BACK_BY_MS;

/// How far a restart has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Restart {
    /// The black is coming up. The games are told to begin anew at `goes_at` of the match or later.
    Darkens { goes_at: u32 },
    /// They were told to for the `nth` time, at the tick `at`. No world has shown yet that they did.
    Told { nth: u8, at: u32 },
    /// The run is put back, and everybody comes in. `since` is the tick at which the games began anew.
    Fills { since: u32 },
}

/// What is left to do about the black of a restart that is over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum LeftBlack {
    #[default]
    Nothing,
    /// The story has to look: what it shows then takes the black's place.
    Looks,
    /// A short scene has the camera, and the games may not have its picture yet.
    Waits { until: u32 },
}

impl LeftBlack {
    /// What is left of a wait at `time`, and whether the players are to be given back. `picture`: the camera that the
    /// story has the games show, none with no scene. `seen`: what the newest world shows.
    fn waits(until: u32, time: u32, picture: Option<Camera>, seen: Option<View>) -> (LeftBlack, bool) {
        let waits = LeftBlack::Waits { until };
        match picture {
            // no scene any more: whoever ended it has told the games
            None => (LeftBlack::Nothing, false),
            // the scene's own beginning and its black, which its first shot ends
            Some(Camera::Own | Camera::Black { .. }) => (waits, false),
            Some(_) if seen.is_some_and(|view| view.shot.is_some()) => (LeftBlack::Nothing, false),
            Some(_) if time >= until && seen == Some(View::BLACK) => (LeftBlack::Nothing, true),
            Some(_) => (waits, false),
        }
    }
}

impl Restart {
    /// Whether the games may still hold the run as it was before: nothing of the mission is told them meanwhile, and nobody
    /// is let in.
    pub(super) fn is_unshown(self) -> bool {
        matches!(self, Restart::Darkens { .. } | Restart::Told { .. })
    }
}

impl Game {
    /// Whether a restart is under way of which the games have shown nothing yet ([`Restart::is_unshown`]).
    pub(super) fn is_restart_unshown(&self) -> bool {
        self.own.story().and_then(Story::restart).is_some_and(Restart::is_unshown)
    }

    /// The story sends the squad back: the players are held in the black, and what the games were still to be told of the
    /// run that ends is given up.
    pub(super) fn begin_restart(&mut self, story: &mut Story, now: Instant) {
        let time = self.clock(now);
        story.clock_mut().hold(time);
        let dark = self.with_people(|game, people| {
            people.give_commands_up();
            game.command(people, Command::Hold(View::BLACK), now)
        });
        if let Some(walkers) = self.walkers.as_mut() {
            walkers.bots.holds_for_the_story(true);
        }
        story.set_restart(dark.map(|after| Restart::Darkens { goes_at: after - TICK_MS + DARK_BEFORE_MS }));
        log::info!("Match {:#x}: the squad goes back to the last checkpoint", self.id);
    }

    /// Takes a restart that is under way on as far as it can go now.
    pub(super) fn advance_restart(&mut self, story: &mut Story, restart: Restart, now: Instant) {
        let time = self.clock(now);
        match restart {
            Restart::Darkens { goes_at } if time >= goes_at => self.tell_restart(story, now),
            Restart::Darkens { .. } => {}
            Restart::Told { nth, at } => self.hear_of_restart(story, nth, at, now),
            Restart::Fills { since } => {
                let has_waited = |ms| time >= since.saturating_add(ms);
                let is_full = self.own.people().is_some_and(People::is_everybody_back);
                if has_waited(BACK_BY_MS) || has_waited(BACK_AFTER_MS) && is_full {
                    self.let_go(story, now);
                }
            }
        }
    }

    /// Commands the games to begin the run anew, and has every body of the server's leave them at the same tick.
    fn tell_restart(&mut self, story: &mut Story, now: Instant) {
        let (Some(from), nth) = (story.checkpoint_row(), story.restarts() + 1) else {
            return;
        };
        let told = self.with_people(|game, people| {
            let is_in = |place: &usize| game.came_in(*place) && !game.has_left(*place);
            let bodies: Vec<usize> = people.men().bodies().filter(is_in).collect();
            let command = Command::Restart { nth, from };
            // Its last value is at a tick at which every body may leave.
            let may_leave = bodies.iter().map(|&place| game.leave_tick(place, now)).max().unwrap_or(0);
            let free_from = may_leave.saturating_sub((command.values().count() as u32 - 1) * TICK_MS);
            let at = game.command_from(people, command, free_from, now) - TICK_MS;
            for place in bodies {
                game.takes_away_at(people, place, at, now);
            }
            at
        });
        story.set_restart(told.map(|at| Restart::Told { nth, at }));
    }

    /// Looks at the newest world for the restart. Commands that got lost on the way are sent again, the restart itself
    /// with a new tick.
    fn hear_of_restart(&mut self, story: &mut Story, nth: u8, mut at: u32, now: Instant) {
        let shown = self.with_people(|game, people| {
            let (restarts, lost) = people.take_restarts_shown()?;
            if restarts >= nth {
                return Some(true);
            }
            for command in lost {
                log::warn!("Match {:#x}: the games did not get {command:?}: it is sent again", game.id);
                let after = game.command(people, command, now);
                if matches!(command, Command::Restart { .. }) {
                    at = after - TICK_MS;
                }
            }
            Some(false)
        });
        if shown.flatten() == Some(true) {
            self.put_run_back(story, nth, at, now);
        } else {
            story.set_restart(Some(Restart::Told { nth, at }));
        }
    }

    /// The games have begun anew: the server's run is what the checkpoint kept, and the panels are told it from the
    /// beginning.
    fn put_run_back(&mut self, story: &mut Story, nth: u8, at: u32, now: Instant) {
        let time = self.clock(now);
        let Some(kept) = story.put_back(nth, time) else {
            return;
        };
        self.with_people(|game, people| {
            for command in people.put_back(kept.people, kept.thing, &kept.doors, &kept.group, nth, now) {
                game.command(people, command, now);
            }
            story.knows_the_cast_of(people.mission());
        });
        // The games' worlds are back at the mission's first light: the checkpoint's stands at once.
        if let Some(light) = &kept.light {
            self.turn_light(&story.mission, light, Some(::mission::Seconds(0.0)), now);
        }
        if let Some(walkers) = self.walkers.as_mut() {
            walkers.bots.begin_anew(&kept.groups, time);
            // What the bots have done in the run that ended is nothing to the one that begins.
            walkers.bots.take_done();
            walkers.bots.take_wrecked();
            walkers.bots.take_calls();
            walkers.bots.take_heard_shouts();
            walkers.bots.take_orders_back();
            walkers.bots.take_strikes();
        }
        for place in 0..self.players() {
            story.panel_opens(place);
            self.begin_panel_anew(place);
        }
        self.with_people(|game, people| game.tell_the_end_of_the_fight_again(people, now));
        story.set_restart(Some(Restart::Fills { since: at }));
    }

    /// The restart is over: the story's clock goes on, and what stands behind the checkpoint is done again at the
    /// story's next look. The black stays until that look has shown whether a short scene takes the camera at once.
    fn let_go(&mut self, story: &mut Story, now: Instant) {
        let time = self.clock(now);
        if let Some(walkers) = self.walkers.as_mut() {
            walkers.bots.holds_for_the_story(false);
        }
        story.go_on(time);
    }

    /// Ends the black of a restart once there is something to see. Without a short scene the players are free as soon as
    /// the story has looked. With one, its picture takes the black's place by itself, behind what its actors are told, so
    /// that none of the player's own view comes between.
    pub(super) fn lift_restart_black(&mut self, story: &mut Story, now: Instant) {
        let time = self.clock(now);
        let picture = story.picture();
        let (left, gives_back) = match story.left_black {
            LeftBlack::Nothing => return,
            LeftBlack::Looks if story.has_to_look() => return,
            LeftBlack::Looks => match picture {
                None => (LeftBlack::Nothing, true),
                Some(_) => (LeftBlack::Waits { until: time.saturating_add(BLACK_AT_MOST_MS) }, false),
            },
            LeftBlack::Waits { until } => {
                let seen = self.own.people().and_then(People::view_seen);
                let step = LeftBlack::waits(until, time, picture, seen);
                if step.1 {
                    log::warn!("Match {:#x}: the games still show the restart's black: the players are given back", self.id);
                }
                step
            }
        };
        let looked = story.left_black == LeftBlack::Looks;
        story.left_black = left;
        let carried = story.kept_thing().filter(|_| looked);
        self.with_people(|game, people| {
            if gives_back {
                game.command(people, Command::GoOn, now);
            }
            if let Some(command) = carried.and_then(|kept| people.give_thing_back(kept)) {
                game.command(people, command, now);
            }
        });
    }
}

#[cfg(test)]
impl Game {
    /// The lives that the restarts have begun for every player, as his supplies are charged by them.
    pub(crate) fn lives_by_restarts(&self) -> u16 {
        self.round_starts()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_picture_that_never_comes_gives_the_players_back_after_the_limit_and_not_before() {
        let shot = Some(Camera::Shot { shot: 0, lasts: Duration::from_secs(3) });
        let black = Some(View::BLACK);
        let waits = LeftBlack::Waits { until: 8_000 };
        assert_eq!(LeftBlack::waits(8_000, 7_999, shot, black), (waits, false));
        assert_eq!(LeftBlack::waits(8_000, 8_000, shot, black), (LeftBlack::Nothing, true));
        assert_eq!(LeftBlack::waits(8_000, 9_000, None, black), (LeftBlack::Nothing, false), "the scene is over");
        assert_eq!(LeftBlack::waits(8_000, 9_000, shot, None), (waits, false), "no hold to give back from");
    }
}
