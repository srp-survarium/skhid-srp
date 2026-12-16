//! Patch 282: the lobby's idle goes on over a swap of the character's player (docs/notes/
//! lobby-dress.md, "The idle over a swap"). The owner, 2026-12-06: "why reset animation, most of
//! them are the same, and maybe they can continue, also maybe for ones that cannot (some weapons
//! have different ones), we can make a smooth transition".
//!
//! A weapon change or a kit switch shows another player (patch 300: a player made ahead, or one
//! made at the click), and the stock new player starts its idle from a random clip at its start.
//! The new player's picks are now the clip the old player played, started in the same interval at
//! the same time, until its first frame is over:
//!
//! - **The same clip in the new weapon's list** (the AK family's clips: most weapons): the idle
//!   carries on, nothing to blend.
//! - **Not in it** (the TT-33's, the PKP's lists): the old clip, held from the swap, is picked
//!   once all the same, so the new player goes on in the old pose; its next selection picks the
//!   weapon's own clip, which comes in with the game's own blend between idles (0.3 s,
//!   selected_animations 0x296D00): a cross-fade from the old idle. The old weapon's hands are not
//!   given to it ([`Carried::Lent`]): its own clips set its own, or none (the PKP's).
//!
//! Picks, not one pick: the game selects a new player's animations twice before it is drawn.
//! player::initialize (0x1F2540, on_player_ready's spawn) selects them (0x1F25EA), and the
//! player's first tick again: base_player::tick (0x2DAA60) sets need_to_select_animations (+33Eh,
//! 0x2DAABA) when inventory::update_weight (0x2FC6E0) summed a changed inventory, as a new
//! player's is, and tick_animations (0x2D8EE0) then selects (0x2D8F42). Each selection is a random
//! clip from its start, the second blended in over the first: carrying the first alone, the
//! character went on in the old clip for a frame and then faded to another one's start. That
//! second selection is also what blends another weapon's own clip in over the old one.
//!
//! A player made ahead is shown by patch 300 at the start of an update of the character
//! (lobby_dress.frame, before this patch's hook of it): that update is not its first, so its first
//! tick's selection comes an update later and is carried all the same ([`Frame::Within`]).
#![forbid(unsafe_code)]

pub(crate) mod rest;
pub use crate::vostok::lobby_idle::on_rest_loaded;

use crate::vostok::lobby_idle::{self as engine, Actor, Carried, Phase, Pick};
use crate::vostok::log::{Piece, line};
use crate::vostok::{Context, Flow, GameCell, NoExit, lobby_inventory};

/// How far a new player is into its first frame.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Frame {
    /// on_player_ready put it in at the start of an update of the character (patch 300 shows a
    /// player made ahead there, lobby_dress.frame): that update's own hook is not its first.
    Within,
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
    /// One of its picks took that clip from its weapon's list: the lexeme starts at the idle's
    /// time.
    Starting { actor: Actor, phase: Phase, frame: Frame },
    /// Its weapon has not the clip and its pick took the held old one: the lexeme starts at the
    /// idle's time.
    Lending { actor: Actor, phase: Phase },
    /// It plays the old clip: its next pick is its weapon's own clip, blended in.
    Bridged(Actor),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Event {
    /// on_player_ready is to swap the players; the old one's idle, if it had one.
    Replacing(Option<Phase>),
    /// The new player is put in, before its spawn; `within`: at the start of an update of the
    /// character, before this patch's hook of it.
    Installed { actor: Actor, within: bool },
    /// A preview pick of `actor`'s, and how it was made.
    Picked { actor: Actor, pick: Pick },
    /// The lexeme of `actor`'s pick is made.
    Started(Actor),
    /// An update of the character begins, with the player it shows.
    Update(Option<Actor>),
}

/// The one transition: the state after `event`.
fn step(idle: Idle, event: Event) -> Idle {
    match (idle, event) {
        (_, Event::Replacing(phase)) => phase.map_or(Idle::Quiet, Idle::Leaving),
        (Idle::Leaving(phase), Event::Installed { actor, within }) => {
            Idle::Resume { actor, phase, frame: if within { Frame::Within } else { Frame::Swapped } }
        }
        (_, Event::Installed { .. }) => Idle::Quiet,
        (Idle::Resume { actor, phase, frame }, Event::Picked { actor: picked, pick }) if actor == picked => match pick {
            Pick::Same => Idle::Starting { actor, phase, frame },
            Pick::Lent => Idle::Lending { actor, phase },
            Pick::Own => Idle::Quiet,
        },
        (Idle::Starting { actor, phase, frame }, Event::Started(started)) if actor == started => {
            Idle::Resume { actor, phase, frame }
        }
        (Idle::Lending { actor, .. }, Event::Started(started)) if actor == started => Idle::Bridged(actor),
        // the weapon's own clip, picked over the old one
        (Idle::Bridged(actor), Event::Picked { actor: picked, .. }) if actor == picked => Idle::Quiet,
        (idle, Event::Picked { .. } | Event::Started(_)) => idle,
        // a player put in at an update's start: that update's hook is not its first
        (Idle::Resume { actor, phase, frame: Frame::Within }, Event::Update(Some(shown))) if actor == shown => {
            Idle::Resume { actor, phase, frame: Frame::Swapped }
        }
        // the first update after the swap ticks the new player; the next finds its first frame over
        (Idle::Resume { actor, phase, frame: Frame::Swapped }, Event::Update(Some(shown))) if actor == shown => {
            Idle::Resume { actor, phase, frame: Frame::Ticking }
        }
        // a player in the old clip waits for its own, as long as it is the one shown
        (Idle::Bridged(actor), Event::Update(Some(shown))) if actor == shown => Idle::Bridged(actor),
        (_, Event::Update(_)) => Idle::Quiet,
    }
}

static IDLE: GameCell<Idle> = GameCell::new(Idle::Quiet);
/// `SKHID_LOBBY_TIMING=on`: a line for each idle carried or not, and for each pick of the shown
/// player's that nothing carries.
static TIMED: GameCell<bool> = GameCell::new(false);
/// The player the lobby's own character showed at its last update (for the timing's lines).
static SHOWN: GameCell<Option<Actor>> = GameCell::new(None);
/// An update of a character has begun and this patch's hook of it has not run yet: a player put
/// in now is put in at that update's start (patch 300's player made ahead, shown at the click).
static UPDATING: GameCell<bool> = GameCell::new(false);

/// An update of a character begins (before patch 300's hook of it).
pub fn on_update(ctx: &mut Context<'_>) -> Flow<NoExit> {
    UPDATING.set(ctx.thread(), true);
    Flow::Continue
}

fn said(ctx: &Context<'_>, what: &[Piece]) {
    if TIMED.get(ctx.thread()) {
        line(what);
    }
}

pub fn on_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    TIMED.set(ctx.thread(), lobby_inventory::timing_asked(ctx.thread()));
    rest::start(ctx.thread());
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
        rest::installed(thread, actor);
        let within = UPDATING.get(thread);
        IDLE.set(thread, step(IDLE.get(thread), Event::Installed { actor, within }));
        SHOWN.set(thread, Some(actor));
    }
    Flow::Continue
}

/// The lobby's own character's update begins: the new player's first frame, or its end. A new
/// player that plays the old clip selects its animations again at this frame's tick, so its
/// weapon's own clip blends in (its first tick does by itself; this holds whenever it comes).
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    UPDATING.set(thread, false);
    if let Some(shown) = engine::frame(ctx) {
        let idle = step(IDLE.get(thread), Event::Update(shown));
        IDLE.set(thread, idle);
        SHOWN.set(thread, shown);
        if crate::lobby_dress::open(thread) {
            rest::frame(ctx, shown);
        }
        if let Idle::Bridged(actor) = idle {
            engine::select_again(ctx, actor);
        }
    }
    Flow::Continue
}

/// A preview state's pick: the new player's, in its first frame, are the old idle's clip, its
/// weapon's or the held one; a player in the held clip picks its weapon's own.
pub fn on_pick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if rest::pick(ctx, rest::Selector::Weapon) {
        IDLE.set(thread, Idle::Quiet);
        return Flow::Continue;
    }
    match IDLE.get(thread) {
        Idle::Resume { actor, phase, frame } => {
            // the list is said once a swap
            let log = TIMED.get(thread) && frame != Frame::Ticking;
            if let Some(pick) = engine::pick(ctx, actor, &phase, log) {
                let thread = ctx.thread();
                IDLE.set(thread, step(IDLE.get(thread), Event::Picked { actor, pick }));
                if pick == Pick::Own {
                    said(ctx, &[Piece::Text("lobby idle: the new weapon has not the clip playing, none held: its own idle starts")]);
                }
            }
        }
        Idle::Bridged(actor) => {
            if engine::picks_for(ctx, actor) {
                IDLE.set(thread, step(IDLE.get(thread), Event::Picked { actor, pick: Pick::Own }));
                said(ctx, &[Piece::Text("lobby idle: the new weapon's own clip picked, blended in over the old one")]);
            }
        }
        _ => {
            if TIMED.get(thread) && let Some(shown) = SHOWN.get(thread) {
                engine::say_pick(ctx, shown);
            }
        }
    }
    Flow::Continue
}

/// A picked clip's lexeme (any preview state's): a place lent is given back and the clip is its
/// player's idle; the new player's, in its first frame, start where the old idle was.
pub fn on_lexeme(ctx: &mut Context<'_>) -> Flow<NoExit> {
    engine::lexeme_made(ctx);
    let thread = ctx.thread();
    let (actor, phase, carried, how) = match IDLE.get(thread) {
        Idle::Starting { actor, phase, frame: Frame::Within | Frame::Swapped } => {
            (actor, phase, Carried::Own, "the clip playing goes on, ")
        }
        Idle::Starting { actor, phase, frame: Frame::Ticking } => {
            (actor, phase, Carried::Own, "selected again in its first tick, the clip goes on, ")
        }
        Idle::Lending { actor, phase } => (actor, phase, Carried::Lent, "the old clip goes on in the new player, "),
        _ => return Flow::Continue,
    };
    if let Some(started) = engine::start(ctx, actor, &phase, carried, TIMED.get(thread)) {
        IDLE.set(thread, step(IDLE.get(thread), Event::Started(actor)));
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

pub fn on_empty_pick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if rest::pick(ctx, rest::Selector::Empty) {
        IDLE.set(ctx.thread(), Idle::Quiet);
    }
    Flow::Continue
}

pub fn on_empty_taken(ctx: &mut Context<'_>) -> Flow<NoExit> {
    engine::empty_taken(ctx.thread());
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
        step(step(Idle::Quiet, Event::Replacing(Some(phase()))), Event::Installed { actor: new, within: false })
    }

    #[test]
    fn a_swap_resumes_the_clip_when_the_new_weapon_has_it() {
        let (old, new) = (phase(), test_actor(2));
        let idle = swapped(new);
        assert_eq!(idle, Idle::Resume { actor: new, phase: old, frame: Frame::Swapped });
        // another character's pick changes nothing
        assert_eq!(step(idle, Event::Picked { actor: test_actor(3), pick: Pick::Same }), idle);
        let starting = step(idle, Event::Picked { actor: new, pick: Pick::Same });
        assert_eq!(starting, Idle::Starting { actor: new, phase: old, frame: Frame::Swapped });
        assert_eq!(step(starting, Event::Started(new)), idle);
    }

    #[test]
    fn the_first_ticks_selection_is_the_clip_again_and_the_next_frame_is_the_games() {
        let (old, new) = (phase(), test_actor(2));
        let carried = |idle| step(step(idle, Event::Picked { actor: new, pick: Pick::Same }), Event::Started(new));
        // spawned: the first pick; then the update whose tick selects again: the second
        let idle = step(carried(swapped(new)), Event::Update(Some(new)));
        assert_eq!(idle, Idle::Resume { actor: new, phase: old, frame: Frame::Ticking });
        assert_eq!(carried(idle), idle);
        // the next update: the first frame is over, the idle is the game's from here
        let idle = step(idle, Event::Update(Some(new)));
        assert_eq!(idle, Idle::Quiet);
        assert_eq!(step(idle, Event::Picked { actor: new, pick: Pick::Same }), Idle::Quiet);
    }

    #[test]
    fn a_player_shown_at_an_updates_start_carries_its_first_ticks_selection_too() {
        let (old, new) = (phase(), test_actor(2));
        let carried = |idle| step(step(idle, Event::Picked { actor: new, pick: Pick::Same }), Event::Started(new));
        // patch 300 shows a player made ahead at the start of an update, before this patch's hook
        let idle = step(step(Idle::Quiet, Event::Replacing(Some(old))), Event::Installed { actor: new, within: true });
        assert_eq!(idle, Idle::Resume { actor: new, phase: old, frame: Frame::Within });
        // initialize's pick; that update's hook is not its first
        let idle = step(carried(idle), Event::Update(Some(new)));
        assert_eq!(idle, Idle::Resume { actor: new, phase: old, frame: Frame::Swapped });
        // the next update ticks it: that selection is carried too, and the one after is the game's
        let idle = step(idle, Event::Update(Some(new)));
        assert_eq!(idle, Idle::Resume { actor: new, phase: old, frame: Frame::Ticking });
        assert_eq!(carried(idle), idle);
        assert_eq!(step(idle, Event::Update(Some(new))), Idle::Quiet);
    }

    #[test]
    fn another_weapon_goes_on_in_the_old_clip_and_its_next_pick_is_its_own() {
        let (old, new) = (phase(), test_actor(2));
        let lending = step(swapped(new), Event::Picked { actor: new, pick: Pick::Lent });
        assert_eq!(lending, Idle::Lending { actor: new, phase: old });
        let idle = step(lending, Event::Started(new));
        assert_eq!(idle, Idle::Bridged(new));
        // it waits for that pick while it is shown, whichever update's tick makes it
        assert_eq!(step(idle, Event::Update(Some(new))), idle);
        assert_eq!(step(idle, Event::Picked { actor: test_actor(3), pick: Pick::Own }), idle);
        assert_eq!(step(idle, Event::Picked { actor: new, pick: Pick::Own }), Idle::Quiet);
    }

    #[test]
    fn a_swap_that_shows_another_player_or_none_carries_nothing() {
        let new = test_actor(2);
        assert_eq!(step(swapped(new), Event::Update(Some(test_actor(3)))), Idle::Quiet);
        assert_eq!(step(swapped(new), Event::Update(None)), Idle::Quiet);
        // a player in the old clip swapped out before its own came
        let bridged = step(step(swapped(new), Event::Picked { actor: new, pick: Pick::Lent }), Event::Started(new));
        assert_eq!(step(bridged, Event::Update(Some(test_actor(3)))), Idle::Quiet);
        assert_eq!(step(bridged, Event::Replacing(None)), Idle::Quiet);
        // an old idle whose player was never replaced by a made one
        assert_eq!(step(step(Idle::Quiet, Event::Replacing(Some(phase()))), Event::Update(Some(new))), Idle::Quiet);
    }

    #[test]
    fn no_clip_held_picks_as_the_game_does() {
        let new = test_actor(2);
        assert_eq!(step(swapped(new), Event::Picked { actor: new, pick: Pick::Own }), Idle::Quiet);
    }

    #[test]
    fn no_idle_before_no_resume() {
        let new = test_actor(2);
        assert_eq!(step(step(Idle::Quiet, Event::Replacing(None)), Event::Installed { actor: new, within: false }), Idle::Quiet);
        // a player put in with no swap seen (the first) resumes nothing
        assert_eq!(step(Idle::Quiet, Event::Installed { actor: new, within: true }), Idle::Quiet);
    }
}
