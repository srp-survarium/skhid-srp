//! Patch 282: the lobby's idle goes on over a swap of the character's player (docs/notes/
//! lobby-dress.md, "The idle over a swap"). The owner, 2026-12-06: "why reset animation, most of
//! them are the same, and maybe they can continue".
//!
//! A weapon change or a kit switch shows another player (patch 300: a player made ahead, or one
//! made at the click), and the stock new player starts its idle from a random clip at its start.
//! The weapons' preview lists are mostly one list (the AK family's clips: about 90 weapons;
//! TT-33's 11 pistols and the PKP have their own), so the clip playing is very often one the new
//! weapon has. Then the new player's first pick is that clip, started in the same interval at the
//! same time: the idle carries on. A weapon without that clip picks as the game does.
#![forbid(unsafe_code)]

use crate::vostok::lobby_idle::{self as engine, Actor, Phase};
use crate::vostok::log::{Piece, line};
use crate::vostok::{Context, Flow, GameCell, NoExit, lobby_inventory};

/// Where the character's idle is in a swap.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Idle {
    /// No swap.
    Quiet,
    /// on_player_ready takes out a player that played this idle.
    Leaving(Phase),
    /// The new player is in: its first pick is to be this idle's clip.
    Resume { actor: Actor, phase: Phase },
    /// It picked that clip: the lexeme starts at the idle's time.
    Starting { actor: Actor, phase: Phase },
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
}

/// The one transition: the state after `event`.
fn step(idle: Idle, event: Event) -> Idle {
    match (idle, event) {
        (_, Event::Replacing(phase)) => phase.map_or(Idle::Quiet, Idle::Leaving),
        (Idle::Leaving(phase), Event::Installed(actor)) => Idle::Resume { actor, phase },
        (_, Event::Installed(_)) => Idle::Quiet,
        (Idle::Resume { actor, phase }, Event::Picked { actor: picked, has_clip: true }) if actor == picked => {
            Idle::Starting { actor, phase }
        }
        (Idle::Resume { actor, .. }, Event::Picked { actor: picked, has_clip: false }) if actor == picked => Idle::Quiet,
        (Idle::Starting { actor, .. }, Event::Started(started)) if actor == started => Idle::Quiet,
        (idle, Event::Picked { .. } | Event::Started(_)) => idle,
    }
}

static IDLE: GameCell<Idle> = GameCell::new(Idle::Quiet);
/// `SKHID_LOBBY_TIMING=on`: a line for each idle carried or not.
static TIMED: GameCell<bool> = GameCell::new(false);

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
    }
    Flow::Continue
}

/// A preview state's pick: the new player's first is the old idle's clip, when its weapon has it.
pub fn on_pick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Idle::Resume { actor, phase } = IDLE.get(ctx.thread()) else { return Flow::Continue };
    if let Some(has_clip) = engine::pick(ctx, actor, &phase, TIMED.get(ctx.thread())) {
        let thread = ctx.thread();
        IDLE.set(thread, step(IDLE.get(thread), Event::Picked { actor, has_clip }));
        if !has_clip && TIMED.get(thread) {
            line(&[Piece::Text("lobby idle: the new weapon has not the clip playing: its own idle starts")]);
        }
    }
    Flow::Continue
}

/// A picked clip's lexeme (any preview state's): the clip is its player's idle; the new
/// player's first starts where the old idle was.
pub fn on_lexeme(ctx: &mut Context<'_>) -> Flow<NoExit> {
    engine::lexeme_made(ctx);
    let thread = ctx.thread();
    let Idle::Starting { actor, phase } = IDLE.get(thread) else { return Flow::Continue };
    if let Some(started) = engine::start(ctx, actor, &phase) {
        IDLE.set(thread, step(IDLE.get(thread), Event::Started(actor)));
        if TIMED.get(thread) {
            let t = phase.tenths();
            let said: &[Piece] = if started {
                &[
                    Piece::Text("lobby idle: the clip playing goes on, "), Piece::Dec(t / 10_000), Piece::Text("."),
                    Piece::Dec(t % 10_000 / 10), Piece::Text(" s into its interval"),
                ]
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

    fn phase() -> Phase {
        crate::vostok::lobby_idle::test_phase(7, 1, 2.5)
    }

    #[test]
    fn a_swap_resumes_the_clip_when_the_new_weapon_has_it() {
        let (old, new) = (phase(), crate::vostok::lobby_idle::test_actor(2));
        let idle = step(Idle::Quiet, Event::Replacing(Some(old)));
        let idle = step(idle, Event::Installed(new));
        assert_eq!(idle, Idle::Resume { actor: new, phase: old });
        // another character's pick changes nothing
        let other = crate::vostok::lobby_idle::test_actor(3);
        assert_eq!(step(idle, Event::Picked { actor: other, has_clip: true }), idle);
        let idle = step(idle, Event::Picked { actor: new, has_clip: true });
        assert_eq!(idle, Idle::Starting { actor: new, phase: old });
        assert_eq!(step(idle, Event::Started(new)), Idle::Quiet);
    }

    #[test]
    fn a_weapon_without_the_clip_picks_as_the_game_does() {
        let new = crate::vostok::lobby_idle::test_actor(2);
        let idle = step(step(Idle::Quiet, Event::Replacing(Some(phase()))), Event::Installed(new));
        assert_eq!(step(idle, Event::Picked { actor: new, has_clip: false }), Idle::Quiet);
    }

    #[test]
    fn no_idle_before_no_resume() {
        let new = crate::vostok::lobby_idle::test_actor(2);
        assert_eq!(step(step(Idle::Quiet, Event::Replacing(None)), Event::Installed(new)), Idle::Quiet);
        // a player put in with no swap seen (the first) resumes nothing
        assert_eq!(step(Idle::Quiet, Event::Installed(new)), Idle::Quiet);
    }
}
