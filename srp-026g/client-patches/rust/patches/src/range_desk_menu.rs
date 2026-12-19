//! The shooting range desk's menus over the match (`docs/notes/shooting-range-desk.md`, 2.9): Use at
//! the desk shows the lobby movie in its desk mode (`survarium.range.DeskMode`: the weapon lists
//! and the workshop's sandbox) over the running match, as the game's own menu is shown
//! (`vostok::desk_menu`), with an input handler of ours before the game world's: every key, button
//! and move goes to the movie and none to the player, who stands while the match goes on.
//!
//! One owner, [`Menu`], and one transition ([`step`]): Use at the desk asks; the frame's end shows
//! the menus (never inside the input world's dispatch), advances them each frame while the desk may
//! stay up (the match's scene active, the local player alive, no hud cursor nor main menu) and hides
//! them once closed: by Esc or the main menu's key with no window of the movie open, by Use, by the
//! movie (its desk window closed), after the server took a pick, and at once at the game world's
//! deactivate (the match's end, the game leaving it, a disconnect). The sandbox's Go asks the match
//! server for the build (`range_desk::ask`); its refusal is told in the movie at the next frame's
//! end. While the menus are up the movie's calls that would reach the account or the lobby's
//! character are swallowed here, before every other handler of them (the movie offers none in its
//! desk mode: this is the second door).
#![forbid(unsafe_code)]

use range_desk::Build;

use crate::vostok::desk_menu::{DeskHandler, DeskKey, DeskScene, Shown, key_kind};
use crate::vostok::log::{self, Piece::{Dec, Text}};
use crate::vostok::{
    Context, Flow, GameCell, KeyKind, LobbyCall, Movie, NoExit, OrigInputPriority5, OrigOptionsOnKeyboard,
    RangeDeskMenuOnLobbyCallExit, Reg, Thread, range_desk_menu_handler_vtable_handle,
};

/// The handler's place among the input world's: after the main menu's, the chat's and the
/// console's (5), before the game world's (7) and the player's (10).
const PRIORITY: u32 = 6;

/// The movie's calls of its desk mode: the sandbox's Go, and its desk window closed.
const PICK: &[u8] = b"srp_desk_pick";
const CLOSE: &[u8] = b"srp_desk_close";
/// The movie's calls let through while the menus are up: none of them reaches the account or the
/// lobby's character (the cursor's shape, a sound, a drag's start and end, the lobby link's ranking
/// polls of the movie's timers). Every other is swallowed and logged.
const PASSED: [&[u8]; 5] = [b"set_mouse_cursor", b"sound_play", b"handle_drag_start", b"handle_drag_end", b"request_players_range"];

/// The menus.
#[derive(Clone, Copy)]
enum Menu {
    Closed,
    /// Use at the desk by the local player of `place`: shown at the frame's end, on `hand` (the
    /// place's chosen build; none: the kit's own gun, the movie's lists).
    Asked { place: u8, hand: Option<Build> },
    /// Up over the match.
    Open { place: u8, shown: Shown, pick: Pick },
    /// Closed: hidden at the frame's end.
    Closing { shown: Shown },
}

/// The sandbox's Go while the menus are up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    Choosing,
    /// Asked for; the server's commit of it closes the menus, its refusal comes back.
    Sent,
    /// The server refused it: told in the movie at the frame's end.
    Refused,
}

#[derive(Clone, Copy)]
enum Event {
    /// Use pressed at the desk.
    Use { place: u8, hand: Option<Build> },
    Close,
    /// The sandbox's Go: the build asked for.
    Pick(Build),
    /// A desk value of `place` played: the server's commit (a build chosen), or its refusal.
    Answer { place: u8, taken: bool },
    /// The frame's end; `stays` whether the menus may be up, `dt` the frame's ms.
    FrameEnd { stays: bool, dt: u32 },
    /// The game world deactivates.
    Deactivated,
}

#[derive(Clone, Copy)]
enum Action {
    None,
    Show { place: u8, hand: Option<Build> },
    Advance(Shown, u32),
    Hide(Shown),
    Request(Build),
    TellRefused,
    /// The asked menus never came up (the frame's end found the desk may not be up).
    NotOpened,
    /// A Go while none may be asked (not up, or one already waiting).
    PickRefused,
}

static MENU: GameCell<Menu> = GameCell::new(Menu::Closed);

/// The one transition.
fn step(menu: Menu, event: Event) -> (Menu, Action) {
    use {Action as A, Event as E, Menu as M};
    match (menu, event) {
        (M::Closed, E::Use { place, hand }) => (M::Asked { place, hand }, A::None),
        (_, E::Use { .. }) => (menu, A::None),
        (M::Asked { .. }, E::Close) => (M::Closed, A::None),
        (M::Open { shown, .. }, E::Close) => (M::Closing { shown }, A::None),
        (_, E::Close) => (menu, A::None),
        (M::Open { place, shown, pick: Pick::Choosing }, E::Pick(build)) => (M::Open { place, shown, pick: Pick::Sent }, A::Request(build)),
        (_, E::Pick(_)) => (menu, A::PickRefused),
        (M::Open { place, shown, pick: Pick::Sent }, E::Answer { place: of, taken }) if of == place => match taken {
            true => (M::Closing { shown }, A::None),
            false => (M::Open { place, shown, pick: Pick::Refused }, A::None),
        },
        (_, E::Answer { .. }) => (menu, A::None),
        (M::Closed, E::FrameEnd { .. }) => (menu, A::None),
        (M::Asked { place, hand }, E::FrameEnd { stays: true, .. }) => (menu, A::Show { place, hand }),
        (M::Asked { .. }, E::FrameEnd { stays: false, .. }) => (M::Closed, A::NotOpened),
        (M::Open { place, shown, pick: Pick::Refused }, E::FrameEnd { stays: true, .. }) => {
            (M::Open { place, shown, pick: Pick::Choosing }, A::TellRefused)
        }
        (M::Open { shown, .. }, E::FrameEnd { stays: true, dt }) => (menu, A::Advance(shown, dt)),
        (M::Open { shown, .. } | M::Closing { shown }, E::FrameEnd { .. } | E::Deactivated) => (M::Closed, A::Hide(shown)),
        (M::Asked { .. }, E::Deactivated) => (M::Closed, A::None),
        (M::Closed, E::Deactivated) => (menu, A::None),
    }
}

/// Steps the menus by `event`; the actions that need the scene take `scene`, which the frame's end
/// and the deactivate have (the others' events make none of those).
fn run(thread: &Thread, scene: Option<&DeskScene<'_>>, event: Event) {
    let (next, action) = step(MENU.get(thread), event);
    match (action, scene) {
        (Action::None, _) => MENU.set(thread, next),
        (Action::Request(build), _) => {
            MENU.set(thread, next);
            crate::range_desk::ask(thread, build);
        }
        (Action::PickRefused, _) => {
            log::refusal(thread, &[Text("range desk: srp_desk_pick refused: the desk's menus are not up, or a pick waits for the server")]);
        }
        (Action::NotOpened, _) => {
            MENU.set(thread, next);
            log::line(&[Text("range desk: the menus did not open (the player died, or the hud's cursor or the main menu came)")]);
            crate::range_desk::menu_closed(thread);
        }
        (Action::Show { place, hand }, Some(scene)) => show(thread, scene, place, hand),
        (Action::Advance(shown, dt), Some(scene)) => {
            MENU.set(thread, next);
            scene.advance(&shown, dt);
        }
        (Action::TellRefused, Some(scene)) => {
            MENU.set(thread, next);
            if let Some(movie) = scene.movie() {
                movie.invoke_uints(c"root.srp_desk_refused", &[]);
            }
        }
        (Action::Hide(shown), Some(scene)) => {
            // The movie leaves its desk mode while the menus still count as up, so that what it
            // calls as it closes its windows is swallowed too.
            if let Some(movie) = scene.movie() {
                movie.invoke_uints(c"root.srp_desk_close", &[]);
            }
            scene.hide(shown);
            MENU.set(thread, next);
            crate::range_desk::menu_closed(thread);
        }
        (Action::Show { .. } | Action::Advance(..) | Action::TellRefused | Action::Hide(_), None) => {
            unreachable!("range desk: only the frame's end and the deactivate show, advance, tell or hide")
        }
    }
}

/// The menus shown on `hand`, the movie told; the state Open, or Closed when they cannot show.
fn show(thread: &Thread, scene: &DeskScene<'_>, place: u8, hand: Option<Build>) {
    match scene.show(range_desk_menu_handler_vtable_handle()) {
        Ok(shown) => {
            MENU.set(thread, Menu::Open { place, shown, pick: Pick::Choosing });
            let told = scene.movie().is_some_and(|movie| tell_open(&movie, hand));
            log::line(&[Text("range desk: the menus opened"), Text(if hand.is_some() { " on the build in hand" } else { " on the lists" }),
                        Text(if told { "" } else { ", the movie NOT told (no srp_desk_open: an older lobby movie)" })]);
        }
        Err(why) => {
            MENU.set(thread, Menu::Closed);
            crate::range_desk::menu_closed(thread);
            log::refusal(thread, &[Text("range desk: the menus cannot open: "), Text(why.text())]);
        }
    }
}

/// `root.srp_desk_open(gun, scope, muzzle, grip, second sight, side, parts, round)`: the build in
/// hand as the sandbox's long form (0 for a module it has not); all 0 for the kit's own gun, whose
/// modules the exe does not read (the movie opens on its weapon lists then).
fn tell_open(movie: &Movie<'_>, hand: Option<Build>) -> bool {
    let id = |item: Option<range_desk::Item>| item.map_or(0, |item| u32::from(item.get()));
    let numbers = hand.map_or([0; 8], |build| {
        [u32::from(build.gun.get()), id(build.scope), id(build.muzzle), id(build.grip), id(build.second_sight.map(|(sight, _)| sight)),
         u32::from(matches!(build.second_sight, Some((_, range_desk::Side::Right)))), build.parts.0, u32::from(build.round.get())]
    });
    movie.invoke_uints(c"root.srp_desk_open", &numbers)
}

/// Whether the desk's menus are up (patch 271's cursor: confined to the window, not pinned).
pub fn is_open(thread: &Thread) -> bool {
    matches!(MENU.get(thread), Menu::Open { .. } | Menu::Closing { .. })
}

/// Use pressed at the desk (`range_desk::on_input_end`) by the local player of `place`, `hand` the
/// place's chosen build.
pub fn asked(thread: &Thread, place: u8, hand: Option<Build>) {
    run(thread, None, Event::Use { place, hand });
}

/// A desk value of `place` played at its tick (`range_desk::on_place_tick`): the server's commit of
/// a build (`taken`) or its refusal.
pub fn answered(thread: &Thread, place: u8, taken: bool) {
    run(thread, None, Event::Answer { place, taken });
}

/// The frame's end (`game.frame_end`, after the frame's input, world and network ticks): the menus
/// shown, advanced or hidden.
pub fn on_frame_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if matches!(MENU.get(thread), Menu::Closed) {
        return Flow::Continue;
    }
    let Some((scene, dt)) = DeskScene::at_frame_end(ctx) else { return Flow::Continue };
    let stays = scene.stays() && crate::range_desk::running(thread);
    run(thread, Some(&scene), Event::FrameEnd { stays, dt });
    Flow::Continue
}

/// The match's scene left (`game_world.deactivate`, before the game takes its own handler and menu
/// away): the menus hidden at once.
pub fn on_deactivate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if matches!(MENU.get(thread), Menu::Closed) {
        return Flow::Continue;
    }
    if let Some(scene) = DeskScene::at_deactivate(ctx) {
        run(thread, Some(&scene), Event::Deactivated);
    }
    Flow::Continue
}

/// A key to the desk's handler (its vtable's slot 0): taken, every one. As the lobby's own handler
/// (0x26CB80), the movie is asked `root.has_active_window` at every key (its one-press rule for
/// Esc, `esc.md`); Esc or the main menu's key down closes the movie's top window, or the desk when
/// none is open; Use down closes the desk unless a text box has the keys; every other key, and the
/// release and hold of those, goes to the movie as game_options passes it (its own function).
pub fn on_keyboard(orig: &OrigOptionsOnKeyboard, handler: &mut DeskHandler<'_>, world: u32, key: u32, kind: u32) -> bool {
    let thread = handler.thread();
    let movie = handler.movie();
    let active = movie.as_ref().and_then(|movie| movie.invoke_for_bool(c"root.has_active_window")) == Some(true);
    let down = key_kind(kind) == Some(KeyKind::Down);
    match handler.key(key) {
        DeskKey::Escape if down && active => {
            if let Some(movie) = &movie {
                movie.invoke_uints(c"root.close_active_window", &[]);
            }
        }
        DeskKey::Escape if down => close(thread, "Esc"),
        DeskKey::Use if down && movie.as_ref().and_then(|movie| movie.invoke_for_bool(c"root.is_typing")) != Some(true) => {
            close(thread, "Use");
        }
        DeskKey::Escape | DeskKey::Use | DeskKey::Other => {
            orig.call(handler, world, key, kind);
        }
    }
    true
}

/// The menus closed by `by` (the log's), hidden at the frame's end.
fn close(thread: &Thread, by: &str) {
    if !matches!(MENU.get(thread), Menu::Closed) {
        log::line(&[Text("range desk: the menus closed by "), Text(by)]);
    }
    run(thread, None, Event::Close);
}

/// The desk's handler's priority (its vtable's slot 4).
pub fn on_priority(_: &OrigInputPriority5, _: &mut DeskHandler<'_>) -> u32 {
    PRIORITY
}

/// The lobby movie's calls (`lobby.callback`, before every other handler of them): the desk mode's
/// two; while the menus are up, every other but [`PASSED`] swallowed.
pub fn on_lobby_call(ctx: &mut Context<'_>) -> Flow<RangeDeskMenuOnLobbyCallExit> {
    {
        let Some(call) = LobbyCall::at(ctx) else { return Flow::Continue };
        let thread = call.thread();
        match call.method().to_bytes() {
            PICK => {
                let build = crate::range_desk::requested(core::array::from_fn(|n| call.uint_argument(n as u32)))
                    .filter(|_| call.argument_count() == 8);
                match build {
                    Some(build) => run(thread, None, Event::Pick(build)),
                    None => log::refusal(thread, &[Text("range desk: srp_desk_pick refused: not eight whole numbers of a build")]),
                }
            }
            CLOSE => close(thread, "the movie (its desk window closed)"),
            method if !matches!(MENU.get(thread), Menu::Closed) && !PASSED.contains(&method) => {
                log::line(&[Text("range desk: the movie's "), Text(core::str::from_utf8(method).unwrap_or("call")),
                            Text(" swallowed (the desk's menus are up), "), Dec(call.argument_count()), Text(" arguments")]);
            }
            _ => return Flow::Continue,
        }
    }
    // the menu's own handlers answer al 1, handled (GFx's caller drops it)
    ctx.set_reg(Reg::Eax, 1);
    Flow::Exit(RangeDeskMenuOnLobbyCallExit::Done)
}
