//! The shooting range desk's menus over the match (`docs/notes/shooting-range-desk.md`, 2.9): the
//! lobby movie and its cursor movie shown into the game world's scene as the game's own menu shows
//! its two (game_options::activate 0x200F50, deactivate 0x201040), with an input handler of ours
//! before the game world's.
//!
//! The handler is one object of ours shaped as game_options is (`survarium::desk_handler`: the
//! movies' holders at +0Ch and +10h, the game world +30h, the game +34h, no key awaited +3Ch), so
//! that game_options' own button and move handlers (0x2016D0, 0x2017A0: the button and the pointer,
//! with the wheel, to the movies; every one taken) and its tick (0x201080: both movies advanced by
//! the frame's ms) work on it unchanged. Its vtable is a copy of game_options' (0x9FD450) with its
//! key handler and priority ours (`range_desk_menu`). It is added to the input world and taken out
//! only at the frame's end and at the game world's deactivate, never inside the input world's
//! dispatch (its mouse loop keeps the list's end, 0x3B9DA2).

use core::cell::UnsafeCell;

use super::context::Context;
use super::GameCell;
use super::hook::{Handle, Thread};
use super::project::NativeVtable;
use super::ui::{Movie, movie_of};
use crate::raw;

/// The lobby movie's place in the game world's movies while the desk shows it: over the hud (10),
/// under the cursors (100).
const DESK_ORDER: u8 = 20;
/// game_options' +3Ch with no key awaited (its constructor's, 0x1FFA13).
const NO_KEY_AWAITED: u32 = 0x48;
/// The Esc key (DIK_ESCAPE).
const ESCAPE: u32 = 1;
/// The binder's kinds: the lobby's (game_options asks its `options` key so, 0x201625), the player's.
const LOBBY_KEYS: u32 = 2;
const PLAYER_KEYS: u32 = 4;
/// The actions: `options` (the menu's key, 0x20162F) and `use` (the action table's 0xA74ED8).
const OPTIONS: u32 = 0x43;
const USE: u32 = 0x35;

/// The handler's object: game_options' first 48h bytes, ours.
struct HandlerObject(UnsafeCell<raw::DeskHandlerStorage>);

// SAFETY: written and handed to the input world only inside hooks on the game's one thread, which
// alone runs the input world's dispatch that reads it.
unsafe impl Sync for HandlerObject {}

static HANDLER: HandlerObject = HandlerObject(UnsafeCell::new(raw::DeskHandlerStorage::zeroed()));

fn handler_object() -> raw::DeskHandler {
    // SAFETY: the static's own storage, never moved or freed; its handle is a pointer to it.
    unsafe { (*HANDLER.0.get()).handle() }
}

/// What the show changed, for the hide to put back: the lobby movie's own draw order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    order: u8,
}

/// Why the desk's menus cannot show now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotShown {
    NoLobbyMovie,
    NoInputWorld,
}

impl NotShown {
    pub fn text(self) -> &'static str {
        match self {
            NotShown::NoLobbyMovie => "the lobby movie or its cursor is not made",
            NotShown::NoInputWorld => "the game has no input world",
        }
    }
}

/// The game whose world's scene the desk's menus are shown in, at the frame's end or at the game
/// world's deactivate.
pub struct DeskScene<'t> {
    game: raw::Game,
    thread: &'t Thread,
}

impl<'t> DeskScene<'t> {
    /// At `game.frame_end`: the game, and the frame's ms (game::tick's, the menu's advance's).
    pub fn at_frame_end(ctx: &'t Context<'_>) -> Option<(DeskScene<'t>, u32)> {
        use raw::site::game_frame_end as site;
        // SAFETY: the site's registers: the live game, the frame's ms.
        let (game, dt) = unsafe { (site::game(ctx)?, site::dt(ctx)) };
        Some((DeskScene { game, thread: ctx.thread() }, dt))
    }

    /// At `game_world.deactivate`: the match's scene about to be left (the world's game).
    pub fn at_deactivate(ctx: &'t Context<'_>) -> Option<DeskScene<'t>> {
        // SAFETY: the site's game world (ECX) and its game, alive for the call on the game's thread.
        let game = unsafe { raw::site::game_world_deactivate::world(ctx)?.game()? };
        Some(DeskScene { game, thread: ctx.thread() })
    }

    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    /// Whether the desk's menus may be up: the match's scene the active one, the local player
    /// alive, the hud showing no cursor of its own (the kits, the Tab list), the main menu closed.
    /// The hud's cursor and the main menu never come with the desk's then, so patch 113's cursor
    /// rule and patches 31 and 46 (their moves only with the kits shown) are as before.
    pub fn stays(&self) -> bool {
        // SAFETY: the game's world, hud and menu inside it, its network client and local player,
        // alive for the hook; plain bytes of theirs.
        unsafe {
            let world = self.game.world();
            let alive = self.game.network_client().and_then(|client| client.local_player()).is_some_and(|p| *p.alive() != 0);
            *world.active() != 0 && alive && *world.ui().cursor_shown() == 0 && *self.game.options().shown() == 0
        }
    }

    /// Shows the lobby movie and its cursor in the game world's scene, over the hud, and adds the
    /// desk's handler (`methods` its vtable) to the input world, as game_options::activate does.
    pub fn show(&self, methods: NativeVtable<raw::GameOptionsMethods>) -> Result<Shown, NotShown> {
        // SAFETY: the game's lobby menu (made at the game's start, released at its exit) and its
        // movies' holders, the game world and the input world inside the game, all alive on the
        // game's thread; the handler our static, filled before the input world gets it; the show
        // and the add are game_options::activate's own calls (0x200F73, 0x200F7E, 0x200F99), made
        // at the frame's end, outside the input world's dispatch.
        unsafe {
            let menu = self.game.lobby_menu().ok_or(NotShown::NoLobbyMovie)?;
            let (Some(movie), Some(cursor)) = (menu.movie(), menu.cursor()) else { return Err(NotShown::NoLobbyMovie) };
            let view = movie.view().ok_or(NotShown::NoLobbyMovie)?;
            let input = self.game.input_world().ok_or(NotShown::NoInputWorld)?;
            let world = self.game.world();
            let handler = handler_object();
            *handler.vtable() = methods.address();
            handler.menu().set_holder(Some(movie));
            handler.cursor().set_holder(Some(cursor));
            handler.set_scene(Some(world));
            handler.set_game(Some(self.game));
            *handler.awaited() = NO_KEY_AWAITED;
            let shown = Shown { order: *view.order() };
            *view.order() = DESK_ORDER;
            raw::engine_show_scene_movie(Some(world), Some(handler.menu()));
            raw::engine_show_scene_movie(Some(world), Some(handler.cursor()));
            raw::engine_input_add_handler(Some(input), Some(handler));
            Ok(shown)
        }
    }

    /// Advances both movies by the frame's `dt` ms, as game::tick advances the main menu's
    /// (game_options::tick 0x201080, 0x1ECBFA).
    pub fn advance(&self, _: &Shown, dt: u32) {
        // SAFETY: `Shown` exists only after a show, so the handler holds the lobby's two holders
        // (alive as long as the game); the tick only advances them.
        unsafe { raw::engine_options_advance(dt, Some(handler_object())) }
    }

    /// Takes the handler out of the input world and the movies out of the scene, the lobby
    /// movie's draw order back: what [`DeskScene::show`] did, undone once (the scene's remove
    /// erases what it finds, so a movie taken out twice walks off the list's end, exe+0x14EE8D).
    pub fn hide(&self, shown: Shown) {
        PRESS.set(self.thread, Press::FREE);
        // SAFETY: `shown` is the one show's, which put both movies in this game's world's scene
        // and the handler in its input world; the remove and the hides are game_options::
        // deactivate's own calls, made at the frame's end or the game world's deactivate.
        unsafe {
            let handler = handler_object();
            let world = self.game.world();
            if let Some(input) = self.game.input_world() {
                raw::engine_input_remove_handler(Some(input), Some(handler));
            }
            if let Some(view) = handler.menu().holder().and_then(|movie| movie.view()) {
                *view.order() = shown.order;
            }
            raw::engine_hide_scene_movie(Some(handler.menu()), Some(world));
            raw::engine_hide_scene_movie(Some(handler.cursor()), Some(world));
        }
    }

    /// The lobby movie.
    pub fn movie(&self) -> Option<Movie<'t>> {
        // SAFETY: the game's lobby menu and its movie's holder, alive as long as the game.
        unsafe { movie_of(self.game.lobby_menu()?.movie()) }
    }
}

/// A key to the desk's handler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeskKey {
    /// Esc, or the key of the main menu (`options`).
    Escape,
    /// The key of Use.
    Use,
    Other,
}

/// How a key came to a handler (the input world's 1 down, 2 up, 3 held each frame).
pub fn key_kind(raw: u32) -> Option<super::keyboard::KeyKind> {
    super::keyboard::KeyKind::of(raw)
}

/// The native camera's left-button latch persists until the button comes
/// up. A right-button drag can also start while the left is over the UI.
#[derive(Clone, Copy, Default)]
#[repr(u32)]
enum Left {
    #[default]
    Up,
    Drag,
    Control,
}

#[derive(Clone, Copy)]
struct Press {
    left: Left,
    captured: Option<[u32; 2]>,
}

impl Press {
    const FREE: Self = Self { left: Left::Up, captured: None };
}

static PRESS: GameCell<Press> = GameCell::new(Press::FREE);

/// Exactly what lobby_camera::on_mouse_move gave the camera this poll.
pub struct BenchMove {
    pub yaw: f32,
    pub pitch: f32,
    pub wheel: f32,
    pub taken: bool,
}

/// The desk's handler as the input world calls it (its vtable's slots).
pub struct DeskHandler<'t> {
    native: raw::DeskHandler,
    thread: &'t Thread,
}

impl<'t> Handle<'t> for DeskHandler<'t> {
    type Raw = raw::DeskHandler;

    unsafe fn from_raw(thread: &'t Thread, native: Option<raw::DeskHandler>) -> Option<Self> {
        Some(DeskHandler { native: native?, thread })
    }
}

impl<'t> DeskHandler<'t> {
    pub(in crate::vostok) fn raw(&self) -> raw::DeskHandler {
        self.native
    }

    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    /// What `key` (a DIK code) is to the desk: Esc or the main menu's key, Use's, another.
    pub fn key(&self, key: u32) -> DeskKey {
        if key == ESCAPE {
            return DeskKey::Escape;
        }
        // SAFETY: the handler's game (set at its show, alive as long as the game) and its binder,
        // on the game's thread; the key one the input world gives its handlers (0x207D50).
        unsafe {
            let Some(binder) = self.native.game().and_then(|game| game.binder()) else { return DeskKey::Other };
            let mut toggle = 0;
            if raw::engine_binded_action(Some(binder), LOBBY_KEYS, key, &mut toggle) == OPTIONS {
                return DeskKey::Escape;
            }
            if raw::engine_binded_action(Some(binder), PLAYER_KEYS, key, &mut toggle) == USE {
                return DeskKey::Use;
            }
        }
        DeskKey::Other
    }

    /// Call the lobby camera's actual input method. Its near/far, pose, ray,
    /// scene and ticker never enter this call. The drag is ours, so even an
    /// abrupt close cannot leave the next lobby with its mouse captured.
    pub fn bench_move(&self, x: u32, y: u32, wheel: u32) -> Option<BenchMove> {
        let press = PRESS.get(self.thread);
        let mut storage = raw::BenchMouseStorage::zeroed();
        let mouse = storage.handle();
        // SAFETY: the handler belongs to this game's live input dispatch.
        // 0x225220 asks the lobby and chat movies for get_mouse_over. The
        // chat handler is shared with the HUD (0x25CF18). 0x283E0C obtains
        // the render size from this game's window.
        let (menu, input) = unsafe {
            let game = self.native.game()?;
            let menu = game.lobby_menu()?;
            menu.movie()?.view()?.movie()?;
            game.chat_handler()?.movie()?.view()?.movie()?;
            game.window()?;
            (menu, game.input_world()?)
        };
        // SAFETY: stack storage covers the camera fields read by 0x283D30
        // through +DCh. Both menu fields name the lobby movie's live owner
        // as in its constructor. The null vtable selects its private LEFT
        // latch in patch 45. The direct method never retains the camera.
        let taken = unsafe {
            mouse.set_menu(Some(menu));
            mouse.set_cursor(Some(menu));
            *mouse.left() = press.left as u32;
            if let Some([cx, cy]) = press.captured {
                *mouse.dragging() = 1;
                *mouse.x() = cx;
                *mouse.y() = cy;
            }
            raw::engine_bench_mouse_move(Some(mouse), Some(input), x, y, wheel) != 0
        };
        // SAFETY: the result and cursor coordinates are in our own storage.
        let (next, movement) = unsafe {
            let left = match *mouse.left() { 1 => Left::Drag, 2 => Left::Control, _ => Left::Up };
            let captured = (*mouse.dragging() != 0).then(|| [*mouse.x(), *mouse.y()]);
            (Press { left, captured }, BenchMove {
                yaw: *mouse.yaw(), pitch: *mouse.pitch(), wheel: *mouse.wheel(), taken,
            })
        };
        PRESS.set(self.thread, next);
        Some(movement)
    }

    /// The lobby movie (the handler's +0Ch holder's).
    pub fn movie(&self) -> Option<Movie<'_>> {
        // SAFETY: the handler's holder, the lobby's (alive as long as the game).
        unsafe { movie_of(self.native.menu().holder()) }
    }
}
