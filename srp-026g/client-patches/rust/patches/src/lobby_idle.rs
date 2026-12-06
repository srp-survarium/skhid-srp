//! Patch 282: the lobby's idle goes on over a swap of the character's player (docs/notes/
//! lobby-dress.md, "The idle over a swap"). The owner, 2026-12-06: "why reset animation, most of
//! them are the same, and maybe they can continue, also maybe for ones that cannot (some weapons
//! have different ones), we can make a smooth transition".
//!
//! A weapon change or a kit switch shows another player (patch 300: a player made ahead, or one
//! made at the click), and the stock new player starts its idle from a random clip at its start.
//! The new player's first pick is now the clip the old player played, started in the same
//! interval at the same time:
//!
//! - **The same file in the new weapon's list** (the AK family's files: most weapons): the idle
//!   carries on, nothing to blend.
//! - **Not in it** (the TT-33's, the PKP's lists): the old clip, held from the swap, is picked
//!   once all the same, so the new player goes on in the old pose; at the next frame its
//!   animations are selected again and the weapon's own clip comes in with the game's own blend
//!   between idles (0.3 s, selected_animations 0x296D00): a cross-fade from the old idle.
#![forbid(unsafe_code)]

use crate::vostok::lobby_idle::{self as engine, Actor, Phase, Pick};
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
    /// It picked that clip (`lent`: the held old one): the lexeme starts at the idle's time.
    Starting { actor: Actor, phase: Phase, lent: bool },
    /// It plays the old clip: its animations are selected again at the next frame.
    Bridged(Actor),
    /// They are: its next pick is its weapon's own clip, blended in.
    Blending(Actor),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Event {
    /// on_player_ready is to swap the players; the old one's idle, if it had one.
    Replacing(Option<Phase>),
    /// The new player is put in, before its spawn.
    Installed(Actor),
    /// A preview pick of `actor`'s, and how it was made.
    Picked { actor: Actor, pick: Pick },
    /// The lexeme of `actor`'s pick is made.
    Started(Actor),
    /// The character's frame: `actor` asked to select its animations again (false: it is no
    /// longer the one shown).
    Selecting { actor: Actor, asked: bool },
}

/// The one transition: the state after `event`.
fn step(idle: Idle, event: Event) -> Idle {
    match (idle, event) {
        (_, Event::Replacing(phase)) => phase.map_or(Idle::Quiet, Idle::Leaving),
        (Idle::Leaving(phase), Event::Installed(actor)) => Idle::Resume { actor, phase },
        (_, Event::Installed(_)) => Idle::Quiet,
        (Idle::Resume { actor, phase }, Event::Picked { actor: picked, pick }) if actor == picked => match pick {
            Pick::Same => Idle::Starting { actor, phase, lent: false },
            Pick::Lent => Idle::Starting { actor, phase, lent: true },
            Pick::Own => Idle::Quiet,
        },
        (Idle::Starting { actor, lent, .. }, Event::Started(started)) if actor == started => {
            if lent { Idle::Bridged(actor) } else { Idle::Quiet }
        }
        (Idle::Bridged(actor), Event::Selecting { actor: shown, asked }) if actor == shown => {
            if asked { Idle::Blending(actor) } else { Idle::Quiet }
        }
        (Idle::Blending(actor), Event::Picked { actor: picked, .. }) if actor == picked => Idle::Quiet,
        (idle, Event::Picked { .. } | Event::Started(_) | Event::Selecting { .. }) => idle,
    }
}

static IDLE: GameCell<Idle> = GameCell::new(Idle::Quiet);
/// `SKHID_LOBBY_TIMING=on`: a line for each idle carried or not.
static TIMED: GameCell<bool> = GameCell::new(false);

fn said(ctx: &Context<'_>, what: &[Piece]) {
    if TIMED.get(ctx.thread()) {
        line(what);
    }
}

pub fn on_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    TIMED.set(ctx.thread(), lobby_inventory::timing_asked(ctx.thread()));
    Flow::Continue
}

/// on_player_ready, before the shown player is taken out: its idle (its clip held).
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

/// A preview state's pick: the new player's first is the old idle's clip, its weapon's or the
/// held one.
pub fn on_pick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    match IDLE.get(ctx.thread()) {
        Idle::Resume { actor, phase } => {
            let log = TIMED.get(ctx.thread());
            if let Some(pick) = engine::pick(ctx, actor, &phase, log) {
                let thread = ctx.thread();
                IDLE.set(thread, step(IDLE.get(thread), Event::Picked { actor, pick }));
                if pick == Pick::Own {
                    said(ctx, &[Piece::Text("lobby idle: the new weapon has not the clip playing, none held: its own idle starts")]);
                }
            }
        }
        Idle::Blending(actor) => {
            // only the actor's pick is the blend's: the state says whose
            let thread = ctx.thread();
            let next = step(IDLE.get(thread), Event::Picked { actor, pick: Pick::Own });
            if engine::picks_for(ctx, actor) {
                IDLE.set(thread, next);
                said(ctx, &[Piece::Text("lobby idle: the new weapon's own clip picked, blended in over the old one")]);
            }
        }
        _ => {}
    }
    Flow::Continue
}

/// A picked clip's lexeme (any preview state's): a place lent is given back and the clip is its
/// player's idle; the new player's first starts where the old idle was.
pub fn on_lexeme(ctx: &mut Context<'_>) -> Flow<NoExit> {
    engine::lexeme_made(ctx);
    let thread = ctx.thread();
    let (actor, phase, lent) = match IDLE.get(thread) {
        Idle::Starting { actor, phase, lent } => (actor, phase, lent),
        _ => return Flow::Continue,
    };
    if let Some(started) = engine::start(ctx, actor, &phase) {
        IDLE.set(thread, step(IDLE.get(thread), Event::Started(actor)));
        let how = if lent { "the old clip goes on in the new player, " } else { "the clip playing goes on, " };
        if started {
            said(ctx, &[
                Piece::Text("lobby idle: "), Piece::Text(how), Piece::Dec(phase.millis()), Piece::Text(" ms into its interval"),
            ]);
        } else {
            said(ctx, &[Piece::Text("lobby idle: the clip playing picked, from its start (its interval or time not the new lexeme's)")]);
        }
    }
    Flow::Continue
}

/// The lobby's own character's frame: a new player that plays the old clip selects its
/// animations again now, so its weapon's own clip blends in.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Idle::Bridged(actor) = IDLE.get(thread) else { return Flow::Continue };
    if let Some(asked) = engine::select_again(ctx, actor) {
        IDLE.set(thread, step(IDLE.get(thread), Event::Selecting { actor, asked }));
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vostok::lobby_idle::{test_actor, test_phase};

    fn swapped(new: Actor) -> (Idle, Phase) {
        let old = test_phase(7, 1, 2.5);
        (step(step(Idle::Quiet, Event::Replacing(Some(old))), Event::Installed(new)), old)
    }

    #[test]
    fn a_swap_resumes_the_clip_when_the_new_weapon_has_it() {
        let new = test_actor(2);
        let (idle, old) = swapped(new);
        assert_eq!(idle, Idle::Resume { actor: new, phase: old });
        // another character's pick changes nothing
        assert_eq!(step(idle, Event::Picked { actor: test_actor(3), pick: Pick::Same }), idle);
        let idle = step(idle, Event::Picked { actor: new, pick: Pick::Same });
        assert_eq!(idle, Idle::Starting { actor: new, phase: old, lent: false });
        assert_eq!(step(idle, Event::Started(new)), Idle::Quiet);
    }

    #[test]
    fn another_weapon_goes_on_in_the_old_clip_then_blends_its_own_in() {
        let new = test_actor(2);
        let (idle, _) = swapped(new);
        let idle = step(step(idle, Event::Picked { actor: new, pick: Pick::Lent }), Event::Started(new));
        assert_eq!(idle, Idle::Bridged(new));
        let idle = step(idle, Event::Selecting { actor: new, asked: true });
        assert_eq!(idle, Idle::Blending(new));
        assert_eq!(step(idle, Event::Picked { actor: new, pick: Pick::Own }), Idle::Quiet);
    }

    #[test]
    fn a_player_swapped_out_before_its_blend_asks_nothing() {
        let new = test_actor(2);
        let (idle, _) = swapped(new);
        let idle = step(step(idle, Event::Picked { actor: new, pick: Pick::Lent }), Event::Started(new));
        assert_eq!(step(idle, Event::Selecting { actor: new, asked: false }), Idle::Quiet);
        // the next swap starts over
        assert_eq!(step(idle, Event::Replacing(None)), Idle::Quiet);
    }

    #[test]
    fn no_clip_held_picks_as_the_game_does() {
        let new = test_actor(2);
        let (idle, _) = swapped(new);
        assert_eq!(step(idle, Event::Picked { actor: new, pick: Pick::Own }), Idle::Quiet);
    }

    #[test]
    fn no_idle_before_no_resume() {
        let new = test_actor(2);
        assert_eq!(step(step(Idle::Quiet, Event::Replacing(None)), Event::Installed(new)), Idle::Quiet);
        // a player put in with no swap seen (the first) resumes nothing
        assert_eq!(step(Idle::Quiet, Event::Installed(new)), Idle::Quiet);
    }
}
