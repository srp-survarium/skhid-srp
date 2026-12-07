//! Patch 282: the lobby's idle goes on over a swap of the character's player (docs/notes/
//! lobby-dress.md, "The idle over a swap"). The owner, 2026-12-06: "why reset animation, most of
//! them are the same, and maybe they can continue".
//!
//! A weapon change or a kit switch shows another player (patch 300: a player made ahead, or one
//! made at the click), and the stock new player starts its idle from a random clip at its start.
//! The weapons' preview lists are mostly one list (the AK family's clips: about 90 weapons;
//! TT-33's 11 pistols and the PKP have their own), so the clip playing is very often one the new
//! weapon has. Then the new player's picks are that clip, started in the same interval at the
//! same time, until its first frame is over: the idle carries on. A weapon without that clip
//! picks as the game does.
//!
//! Picks, not one pick: the game selects a new player's animations twice before it is drawn.
//! player::initialize (0x1F2540, on_player_ready's spawn) selects them (0x1F25EA), and the
//! player's first tick again: base_player::tick (0x2DAA60) sets need_to_select_animations (+33Eh,
//! 0x2DAABA) when inventory::update_weight (0x2FC6E0) summed a changed inventory, as a new
//! player's is, and tick_animations (0x2D8EE0) then selects (0x2D8F42). Each selection is a random
//! clip from its start, the second blended in over the first: carrying the first alone, the
//! character went on in the old clip for a frame and then faded to another one's start.
#![forbid(unsafe_code)]

use crate::vostok::lobby_idle::{self as engine, Actor, Phase};
use crate::vostok::log::{Piece, line};
use crate::vostok::{Context, Flow, GameCell, NoExit, lobby_inventory};

/// How far a new player is into its first frame.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Frame {
    /// on_player_ready put it in; no update of the character began since.
    Swapped,
    /// An update began: its tick selects the player's animations again.
    Ticking,
}

/// Where the character's idle is in a swap.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Idle {
    /// No swap.
    Quiet,
    /// on_player_ready takes out a player that played this idle.
    Leaving(Phase),
    /// The new player is in: until its first frame is over, each pick of its is this idle's clip.
    Resume { actor: Actor, phase: Phase, frame: Frame },
    /// One of its picks took that clip: the lexeme starts at the idle's time.
    Starting { actor: Actor, phase: Phase, frame: Frame },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Event {
    /// on_player_ready is to swap the players; the old one's idle, if it had one.
    Replacing(Option<Phase>),
    /// The new player is put in, before its spawn.
    Installed(Actor),
    /// A preview pick of `actor`'s: whether its weapon's list has the clip.
    Picked { actor: Actor, has_clip: bool },
    /// The lexeme of `actor`'s pick is made.
    Started(Actor),
    /// An update of the character begins, with the player it shows.
    Update(Option<Actor>),
}

/// The one transition: the state after `event`.
fn step(idle: Idle, event: Event) -> Idle {
    match (idle, event) {
        (_, Event::Replacing(phase)) => phase.map_or(Idle::Quiet, Idle::Leaving),
        (Idle::Leaving(phase), Event::Installed(actor)) => Idle::Resume { actor, phase, frame: Frame::Swapped },
        (_, Event::Installed(_)) => Idle::Quiet,
        (Idle::Resume { actor, phase, frame }, Event::Picked { actor: picked, has_clip: true }) if actor == picked => {
            Idle::Starting { actor, phase, frame }
        }
        (Idle::Resume { actor, .. }, Event::Picked { actor: picked, has_clip: false }) if actor == picked => Idle::Quiet,
        (Idle::Starting { actor, phase, frame }, Event::Started(started)) if actor == started => {
            Idle::Resume { actor, phase, frame }
        }
        (idle, Event::Picked { .. } | Event::Started(_)) => idle,
        // the first update after the swap ticks the new player; the next finds its first frame over
        (Idle::Resume { actor, phase, frame: Frame::Swapped }, Event::Update(Some(shown))) if actor == shown => {
            Idle::Resume { actor, phase, frame: Frame::Ticking }
        }
        (_, Event::Update(_)) => Idle::Quiet,
    }
}

static IDLE: GameCell<Idle> = GameCell::new(Idle::Quiet);
/// `SKHID_LOBBY_TIMING=on`: a line for each idle carried or not, and for each pick of the shown
/// player's that nothing carries.
static TIMED: GameCell<bool> = GameCell::new(false);
/// The player the lobby's own character showed at its last update (for the timing's lines).
static SHOWN: GameCell<Option<Actor>> = GameCell::new(None);

pub fn on_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    TIMED.set(ctx.thread(), lobby_inventory::timing_asked(ctx.thread()));
    Flow::Continue
}

/// on_player_ready, before the shown player is taken out: its idle.
pub fn on_replacing(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if TIMED.get(thread) {
        engine::say_playing(ctx);
    }
    if let Some(phase) = engine::replacing(ctx) {
        IDLE.set(thread, step(IDLE.get(thread), Event::Replacing(phase)));
    }
    Flow::Continue
}

/// on_player_ready with the new player in, before its spawn.
pub fn on_installed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let Some(actor) = engine::installed(ctx) {
        IDLE.set(thread, step(IDLE.get(thread), Event::Installed(actor)));
        SHOWN.set(thread, Some(actor));
    }
    Flow::Continue
}

/// The lobby's own character's update begins: the new player's first frame, or its end.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let Some(shown) = engine::frame(ctx) {
        IDLE.set(thread, step(IDLE.get(thread), Event::Update(shown)));
        SHOWN.set(thread, shown);
    }
    Flow::Continue
}

/// A preview state's pick: the new player's, in its first frame, are the old idle's clip, when
/// its weapon has it.
pub fn on_pick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Idle::Resume { actor, phase, frame } = IDLE.get(thread) else {
        if TIMED.get(thread) && let Some(shown) = SHOWN.get(thread) {
            engine::say_pick(ctx, shown);
        }
        return Flow::Continue;
    };
    // the list is said once a swap
    let log = TIMED.get(thread) && frame == Frame::Swapped;
    if let Some(has_clip) = engine::pick(ctx, actor, &phase, log) {
        let thread = ctx.thread();
        IDLE.set(thread, step(IDLE.get(thread), Event::Picked { actor, has_clip }));
        if !has_clip && TIMED.get(thread) {
            line(&[Piece::Text("lobby idle: the new weapon has not the clip playing: its own idle starts")]);
        }
    }
    Flow::Continue
}

/// A picked clip's lexeme (any preview state's): the clip is its player's idle; the new
/// player's, in its first frame, start where the old idle was.
pub fn on_lexeme(ctx: &mut Context<'_>) -> Flow<NoExit> {
    engine::lexeme_made(ctx);
    let thread = ctx.thread();
    let Idle::Starting { actor, phase, frame } = IDLE.get(thread) else { return Flow::Continue };
    if let Some(started) = engine::start(ctx, actor, &phase) {
        IDLE.set(thread, step(IDLE.get(thread), Event::Started(actor)));
        if TIMED.get(thread) {
            let how = match frame {
                Frame::Swapped => "lobby idle: the clip playing goes on, ",
                Frame::Ticking => "lobby idle: selected again in its first tick, the clip goes on, ",
            };
            let said: &[Piece] = if started {
                &[Piece::Text(how), Piece::Dec(phase.millis()), Piece::Text(" ms into its interval")]
            } else {
                &[Piece::Text("lobby idle: the clip playing picked, from its start (its interval or time not the new lexeme's)")]
            };
            line(said);
        }
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vostok::lobby_idle::{test_actor, test_phase};

    fn phase() -> Phase {
        test_phase(7, 1, 2.5)
    }

    fn swapped(new: Actor) -> Idle {
        step(step(Idle::Quiet, Event::Replacing(Some(phase()))), Event::Installed(new))
    }

    #[test]
    fn a_swap_resumes_the_clip_when_the_new_weapon_has_it() {
        let (old, new) = (phase(), test_actor(2));
        let idle = swapped(new);
        assert_eq!(idle, Idle::Resume { actor: new, phase: old, frame: Frame::Swapped });
        // another character's pick changes nothing
        assert_eq!(step(idle, Event::Picked { actor: test_actor(3), has_clip: true }), idle);
        let starting = step(idle, Event::Picked { actor: new, has_clip: true });
        assert_eq!(starting, Idle::Starting { actor: new, phase: old, frame: Frame::Swapped });
        assert_eq!(step(starting, Event::Started(new)), idle);
    }

    #[test]
    fn the_first_ticks_selection_is_the_clip_again_and_the_next_frame_is_the_games() {
        let (old, new) = (phase(), test_actor(2));
        let carried = |idle| step(step(idle, Event::Picked { actor: new, has_clip: true }), Event::Started(new));
        // spawned: the first pick; then the update whose tick selects again: the second
        let idle = step(carried(swapped(new)), Event::Update(Some(new)));
        assert_eq!(idle, Idle::Resume { actor: new, phase: old, frame: Frame::Ticking });
        assert_eq!(carried(idle), idle);
        // the next update: the first frame is over, the idle is the game's from here
        let idle = step(idle, Event::Update(Some(new)));
        assert_eq!(idle, Idle::Quiet);
        assert_eq!(step(idle, Event::Picked { actor: new, has_clip: true }), Idle::Quiet);
    }

    #[test]
    fn a_swap_that_shows_another_player_or_none_carries_nothing() {
        let new = test_actor(2);
        assert_eq!(step(swapped(new), Event::Update(Some(test_actor(3)))), Idle::Quiet);
        assert_eq!(step(swapped(new), Event::Update(None)), Idle::Quiet);
        // an old idle whose player was never replaced by a made one
        assert_eq!(step(step(Idle::Quiet, Event::Replacing(Some(phase()))), Event::Update(Some(new))), Idle::Quiet);
    }

    #[test]
    fn a_weapon_without_the_clip_picks_as_the_game_does() {
        let new = test_actor(2);
        assert_eq!(step(swapped(new), Event::Picked { actor: new, has_clip: false }), Idle::Quiet);
    }

    #[test]
    fn no_idle_before_no_resume() {
        let new = test_actor(2);
        assert_eq!(step(step(Idle::Quiet, Event::Replacing(None)), Event::Installed(new)), Idle::Quiet);
        // a player put in with no swap seen (the first) resumes nothing
        assert_eq!(step(Idle::Quiet, Event::Installed(new)), Idle::Quiet);
    }
}
