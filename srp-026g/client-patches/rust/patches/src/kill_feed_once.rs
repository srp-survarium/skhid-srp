//! Patch 281: one kill feed line a death (docs/notes/kill-feed-icons.md,
//! "One line a death").
//!
//! - Each frame the game loads the newest world it keeps (the last 50 ms
//!   tick) and steps it to the frame's time, without dropping the world
//!   events made after it (game_world_core::move's frame path, 0x2D3565;
//!   only a late input's rollback drops them, 0x2D2FFE). A death in that
//!   last part of a tick is made again every frame, each time at that
//!   frame's time, and once more by the tick itself: the kill feed walks
//!   each copy (a later time than the last line's) and shows each.
//! - A kill event now carries its victim's life; the feed shows a death's
//!   first line and no other line of the same place and life. Two lives,
//!   suicides, deaths with no killer and team kills are each their own.

#![forbid(unsafe_code)]

use crate::mission_squad;
use crate::vostok::types::Place;
use crate::vostok::world_event::{self, Death, Life};
use crate::vostok::{Context, Flow, GameCell, KillFeedOnceOnLineExit, NoExit};

/// The deaths the kill feed has shown this match: each place's last life
/// (a death made again is of the life last shown; a later death of the
/// place is of a newer life).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown([Option<Life>; Place::COUNT]);

/// What happens to the feed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The hud starts a match (initialize_match): nothing shown yet.
    MatchStart,
    /// A kill event's line is about to be added.
    Line(Death),
}

/// Whether the line is added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feed {
    Unchanged,
    Show,
    Repeat,
}

impl Shown {
    pub const NONE: Shown = Shown([None; Place::COUNT]);

    pub fn step(self, event: Event) -> (Shown, Feed) {
        match event {
            Event::MatchStart => (Shown::NONE, Feed::Unchanged),
            Event::Line(death) => {
                let mut lives = self.0;
                let last = &mut lives[death.place.index()];
                if *last == Some(death.life) {
                    return (self, Feed::Repeat);
                }
                *last = Some(death.life);
                (Shown(lives), Feed::Show)
            }
        }
    }
}

static SHOWN: GameCell<Shown> = GameCell::new(Shown::NONE);

fn step(ctx: &Context<'_>, event: Event) -> Feed {
    let thread = ctx.thread();
    let (shown, feed) = SHOWN.get(thread).step(event);
    SHOWN.set(thread, shown);
    feed
}

/// generate_killed_event filling its event (`kill_feed.weapon_icon`): the
/// victim's life with it.
pub fn on_kill_event(ctx: &mut Context<'_>) -> Flow<NoExit> {
    world_event::note_life(ctx, |place| mission_squad::fall_of(ctx.thread(), place));
    Flow::Continue
}

/// on_player_killed's start (`kill_feed.line`): a death shown already adds
/// no line.
pub fn on_line(ctx: &mut Context<'_>) -> Flow<KillFeedOnceOnLineExit> {
    let Some(death) = world_event::line_death(ctx) else { return Flow::Continue };
    match step(ctx, Event::Line(death)) {
        Feed::Repeat => Flow::Exit(KillFeedOnceOnLineExit::Quiet),
        Feed::Show => {
            if let Some(line) = world_event::local_line(ctx, death) {
                crate::crab_dance::on_line(ctx.thread(), line);
            }
            Flow::Continue
        }
        Feed::Unchanged => Flow::Continue,
    }
}

/// initialize_match's start (`hud.initialize_match`): a new match's places
/// and lives.
pub fn on_initialize_match(ctx: &mut Context<'_>) -> Flow<NoExit> {
    crate::crab_dance::reset(ctx.thread());
    step(ctx, Event::MatchStart);
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    fn death(place: u32, spawned: u32) -> Death {
        Death { place: Place::new(place).unwrap(), life: Life::spawned_at(spawned) }
    }

    fn feed(events: &[Event]) -> Vec<Feed> {
        let mut shown = Shown::NONE;
        events
            .iter()
            .map(|&event| {
                let (next, feed) = shown.step(event);
                shown = next;
                feed
            })
            .collect()
    }

    #[test]
    fn a_death_made_again_has_one_line() {
        let copies = [Event::Line(death(0, 400)); 4];
        assert_eq!(feed(&copies), [Feed::Show, Feed::Repeat, Feed::Repeat, Feed::Repeat]);
    }

    #[test]
    fn lives_and_places_are_their_own() {
        let lines = [
            Event::Line(death(3, 400)),
            Event::Line(death(5, 400)),
            Event::Line(death(3, 400)),
            Event::Line(death(3, 9850)),
            Event::Line(death(3, 9850)),
            Event::Line(death(5, 12000)),
        ];
        assert_eq!(feed(&lines), [Feed::Show, Feed::Show, Feed::Repeat, Feed::Show, Feed::Repeat, Feed::Show]);
    }

    #[test]
    fn a_new_match_starts_empty() {
        let lines = [Event::Line(death(0, 400)), Event::MatchStart, Event::Line(death(0, 400))];
        assert_eq!(feed(&lines), [Feed::Show, Feed::Unchanged, Feed::Show]);
    }
}
