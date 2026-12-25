//! The match's interface: survarium::game_world_ui (the hud) and the
//! Scaleform movies it holds, the hud's and the player icons', at the site
//! `player_icons.update_start` (update_player_icons' start, 0x23AA10: the ui
//! its argument).

use core::ffi::CStr;
use core::marker::PhantomData;

use super::context::{Context, Reg};
use super::hook::Thread;
use super::types::Place;
use super::world::read;
use crate::raw;

/// A character event delivered after a text field lost its AS3 receiver.
/// Only this detached state permits skipping native dispatch/insertion.
pub struct DetachedTextInput<'c, 'm> {
    ctx: &'c mut Context<'m>,
}

impl<'c, 'm> DetachedTextInput<'c, 'm> {
    pub fn at_char_event(ctx: &'c mut Context<'m>) -> Option<Self> {
        // SAFETY: the context is text_input.char_target's: the live
        // AvmTextField interface, on the game's thread, whose two AS3 pointers
        // this site's native code reads next. The collectible low bit is the
        // GC mark, not part of its pointer.
        let target = unsafe {
            let field = raw::site::text_input_char_target::field(&*ctx)?;
            let raw = *field.as3_raw();
            if raw != 0 { raw } else { *field.as3_collectible() }
        } & !1;
        if target != 0 { return None; }
        Some(Self { ctx })
    }

    pub fn ignore(self) {
        // The original epilogue returns BL as AL; its stack restores EBX.
        self.ctx.set_reg8(Reg::Ebx, 0);
    }
}

/// A teammate's name decision at `player_names.visibility` (0x1F2F10).
/// The handle can only be obtained for a valid same-team player, and cannot
/// escape the hook. The engine already checked life, visibility and projection.
pub struct NameVisibility<'c, 'm> {
    ctx: &'c mut Context<'m>,
}

impl<'c, 'm> NameVisibility<'c, 'm> {
    pub fn for_teammate(ctx: &'c mut Context<'m>) -> Option<Self> {
        use raw::site::player_names_visibility as site;
        // SAFETY: the context is this site's: render_name's live player and
        // its frame, on the game's thread. The profile is the same one the
        // original code reads at 0x1F2F33, before any call can change it.
        let (local, team) = unsafe {
            let (player, frame) = (site::player(&*ctx)?, site::frame(&*ctx)?);
            (*frame.local_team(), *player.profile()?.team())
        };
        if local > 1 || local != team {
            return None;
        }
        Some(Self { ctx })
    }

    /// Show this eligible teammate's name; never modify input or player state.
    pub fn show(self) {
        self.ctx.set_reg8(Reg::Eax, 1);
    }
}



/// The hud, survarium::game_world_ui, as a hook's site has it.
pub struct GameWorldUi<'t> {
    this: raw::GameWorldUi,
    thread: PhantomData<&'t Thread>,
}

impl<'t> GameWorldUi<'t> {
    /// The hud a site of `vostok` holds, alive on the hook's thread for `'t`.
    pub(super) fn of(this: raw::GameWorldUi, _: &'t Thread) -> GameWorldUi<'t> {
        GameWorldUi { this, thread: PhantomData }
    }

    /// Its handle, for `vostok`'s own reads.
    pub(super) fn raw(&self) -> raw::GameWorldUi {
        self.this
    }

    /// The hud's game world (+18h).
    pub fn game_world(&self, thread: &'t Thread) -> Option<super::world::GameWorld<'t>> {
        // SAFETY: the live ui's world, alive while the hud is.
        let world = unsafe { self.this.world() }?;
        Some(super::world::GameWorld::of(world, thread))
    }

    /// At `player_icons.update_start`.
    pub fn at_update_icons(ctx: &'t Context<'_>) -> Option<GameWorldUi<'t>> {
        // SAFETY: the context is this site's: update_player_icons' frame, its
        // argument the ui, alive while it runs on the game's thread.
        let this = unsafe { raw::site::player_icons_update_start::frame(ctx)?.ui() }?;
        Some(GameWorldUi { this, thread: PhantomData })
    }

    /// At `player_icons.enemy_ids` (initialize_match, about to send its enemy
    /// list to the icons movie).
    pub fn at_enemy_ids(ctx: &'t Context<'_>) -> Option<GameWorldUi<'t>> {
        // SAFETY: the context is this site's: initialize_match's ui in ESI,
        // alive while it runs on the game's thread.
        let this = unsafe { raw::site::player_icons_enemy_ids::ui(ctx) }?;
        Some(GameWorldUi { this, thread: PhantomData })
    }

    /// At `hud.initialize_match` (0x234880, once a match, before its first frame).
    pub fn at_initialize_match(ctx: &'t Context<'_>) -> Option<GameWorldUi<'t>> {
        // SAFETY: the context is this site's: initialize_match's first argument by its ESP, the
        // hud, alive while it runs on the game's thread.
        let this = unsafe { raw::site::hud_initialize_match::frame(ctx)?.ui() }?;
        Some(GameWorldUi { this, thread: PhantomData })
    }

    /// At `game_world_ui.welcome` (update_ui's mark of the welcome message,
    /// 0x23B36A: EDI the ui).
    pub fn at_welcome(ctx: &'t Context<'_>) -> Option<GameWorldUi<'t>> {
        // SAFETY: the context is this site's: EDI update_ui's hud, alive
        // while it runs on the game's thread.
        let this = unsafe { raw::site::game_world_ui_welcome::ui(ctx) }?;
        Some(GameWorldUi { this, thread: PhantomData })
    }

    /// At `update_ui.between_ticks` (update_ui between its 25 Hz ticks: EDI the ui).
    pub fn at_between_ticks(ctx: &'t Context<'_>) -> Option<GameWorldUi<'t>> {
        // SAFETY: the context is this site's: EDI update_ui's hud, alive
        // while it runs on the game's thread.
        let this = unsafe { raw::site::update_ui_between_ticks::ui(ctx) }?;
        Some(GameWorldUi { this, thread: PhantomData })
    }

    /// At `update_ui.replay_advance` (its tick at the replay movie's advance: EDI the ui).
    pub fn at_replay_advance(ctx: &'t Context<'_>) -> Option<GameWorldUi<'t>> {
        // SAFETY: as at_between_ticks.
        let this = unsafe { raw::site::update_ui_replay_advance::ui(ctx) }?;
        Some(GameWorldUi { this, thread: PhantomData })
    }

    /// Whether a replay's controls are shown (+2DDh, show_replay_ui's).
    pub fn replay_controls_shown(&self) -> bool {
        // SAFETY: the ui is alive for the hook; a byte of it.
        unsafe { read(self.this.replay_controls_shown()) != 0 }
    }

    /// The place the hud shows the match of (its state's first byte, which
    /// game_world::tick writes each frame from the network client's player,
    /// +4: the local player, in a replay the one the camera is on, as
    /// is_player_current 0x242A40 reads it); None without one.
    pub fn viewed_place(&self) -> Option<Place> {
        // SAFETY: the ui is alive for the hook; a byte of its hud state.
        Place::new(u32::from(unsafe { read(self.this.viewed_place()) }))
    }

    /// The teams' points in the hud state (+90h, +92h), which update_ui sends as the score bars
    /// (root.set_game_progress, the viewed team's first). A mode without a rule that fills them
    /// (Freeze Tag) writes them itself: nothing clears them at a new match, so the last match's
    /// stayed (the owner, 2026-11-22: "freeze tag counter doesn't reset after prev game").
    pub fn set_team_points(&self, points: [u16; 2]) {
        // SAFETY: the ui is alive for the hook, on the game's thread; two u16 of its hud state.
        unsafe {
            self.this.team_zero_points().write(points[0]);
            self.this.team_one_points().write(points[1]);
        }
    }

    /// Freeze Tag's rescue reach, from the HUD's current player to a
    /// frozen teammate. The same static-world query the rule uses.
    pub fn freeze_reachable(&self, from: srp_validate::Place, target: srp_validate::Place) -> bool {
        // SAFETY: the UI's owning match remains live for its update hook.
        // The hud outlives the match world (the results), and nothing is in reach then.
        let core = unsafe { self.this.world().and_then(|w| w.pvp_match()).map(|m| m.core()) };
        core.is_some_and(|core| super::freeze::clear(core, from, target))
    }

    /// Freeze Tag: the team of `place`'s player (its profile's), when it has one in the match.
    pub fn freeze_team(&self, place: srp_validate::Place) -> Option<srp_validate::Team> {
        // SAFETY: as freeze_reachable.
        let core = unsafe { self.this.world().and_then(|w| w.pvp_match()).map(|m| m.core()) };
        core.and_then(|core| super::freeze::team(core, place))
    }

    /// The match's world time (its core's last step), which its rule's times are of.
    pub fn now(&self) -> Option<u32> {
        // SAFETY: the ui's world and its match core live for this hook.
        unsafe { Some(read(self.this.world()?.pvp_match()?.core().time())) }
    }

    /// The exact deadline against the completed simulation clock. The
    /// displayed whole seconds may already be zero while play continues.
    pub fn clock(&self) -> Option<super::MatchClock> {
        // SAFETY: the ui's world and its match core live for this hook.
        unsafe {
            let core = self.this.world()?.pvp_match()?.core();
            super::match_rules::clock_of(core, read(core.time()))
        }
    }

    /// The kills of `place` as the kd rule filled the hud state this frame.
    /// The rule fills the match's places only: a place past them holds what
    /// an earlier match left.
    pub fn kills(&self, place: Place) -> u16 {
        // SAFETY: the ui is alive for the hook; the hud state holds a record
        // for each of the twenty places.
        unsafe { read(self.this.kd().at(place.index()).kills()) }
    }

    /// The hud movie (hud.swf), when the hud has it.
    pub fn hud_movie(&self) -> Option<Movie<'t>> {
        // SAFETY: the ui is alive for the hook, on its thread.
        unsafe { movie_of(self.this.hud_movie()) }
    }

    /// The player icons movie (player_icons.swf, the game world's own), when the hud has it.
    pub fn icons_movie(&self) -> Option<Movie<'t>> {
        // SAFETY: as hud_movie.
        unsafe { movie_of(self.this.icons_movie()) }
    }

    /// Where a point of the world stands on the screen, in pixels; `None` off the screen or behind the
    /// camera (point_to_screen 0x23DEC0 of the hud's world).
    pub fn on_screen(&self, point: [f32; 3]) -> Option<[f32; 2]> {
        let mut out = [0.0; 2];
        // SAFETY: the ui's world, alive for the hook; three floats read, two written.
        let seen = unsafe {
            let world = self.this.world()?;
            raw::engine_point_to_screen(world.address() as usize as *mut _, point.as_ptr(), out.as_mut_ptr())
        };
        (seen & 1 != 0).then_some(out)
    }

    /// A dictionary text of the running language (text_translator::
    /// translate_text 0x1FF0F0 of the ui's game; the key itself when the
    /// dictionary has none) into `out`; empty without a game.
    pub fn translate<'o>(&self, key: &CStr, out: &'o mut [u8; 0x200]) -> &'o CStr {
        out[0] = 0;
        // SAFETY: the ui's world and its game, alive for the hook;
        // translate_text copies a text shorter than 200h bytes with its zero
        // into `out` (0x1FF15D) and leaves it alone otherwise.
        unsafe {
            if let Some(game) = self.this.world().and_then(|world| world.game()) {
                raw::engine_translate_text(Some(game.text_translator()), key.as_ptr().cast(), out.as_mut_ptr());
            }
        }
        out[0x1FF] = 0;
        CStr::from_bytes_until_nul(out).unwrap_or(c"")
    }

    /// The live match's roster, from the exact options object that
    /// lj_native_install updates (pvp_match+124h). The network client's
    /// separately accessible options need not be the same object.
    pub fn places(&self) -> Option<u8> {
        // SAFETY: the ui's world and match wrapper live for the hook;
        // the wrapper retains these options throughout the match.
        unsafe {
            let places = read(self.this.world()?.pvp_match()?.options()?.places());
            (usize::from(places) <= Place::COUNT).then_some(places)
        }
    }
}

/// The movie a holder shows (its view's, as the game reads it, 0x2384EE).
///
/// # Safety
/// `holder` is alive on the hook's thread.
pub(super) unsafe fn movie_of<'t>(holder: Option<raw::MovieHolder>) -> Option<Movie<'t>> {
    // SAFETY: the caller's: a live holder; its view and the view's movie live as long.
    let this = unsafe { holder?.view()?.movie() }?;
    Some(Movie { this, thread: PhantomData })
}

/// A Scaleform movie the hud holds.
pub struct Movie<'t> {
    this: raw::GfxMovie,
    thread: PhantomData<&'t Thread>,
}

/// A GFx value's type (Scaleform::GFx::Value's, 0x2384E2): a bool, an int,
/// an unsigned int, a number, a string; with the managed bit, a string its
/// node holds.
const GFX_BOOL: u32 = 2;
const GFX_INT: u32 = 3;
pub(super) const GFX_UINT: u32 = 4;
pub(super) const GFX_NUMBER: u32 = 5;
pub(super) const GFX_STRING: u32 = 6;
pub(super) const GFX_MANAGED: u32 = 0x40;
/// The bits of a call's argument that say its type, the managed one left out.
const GFX_ARGUMENT_TYPE: u32 = 0x3F;

/// Up to this many strings in one Invoke.
pub const MAX_STRINGS: usize = 64;
/// The longest text a GFx argument may be here.
pub(super) const TEXT_LIMIT: usize = 0x200;

/// The C string at `text`, read up to `limit` bytes for its zero (none in
/// them: not a string here). core's `CStr::from_ptr` would call a strlen the
/// arena does not have.
///
/// # Safety
/// `text` is readable up to its zero or `limit` bytes, alive for `'a`.
pub(super) unsafe fn c_string<'a>(text: *const u8, limit: usize) -> Option<&'a CStr> {
    if text.is_null() {
        return None;
    }
    let mut len = 0;
    // SAFETY: the caller's: readable up to the zero or `limit`.
    while len < limit && unsafe { *text.add(len) } != 0 {
        len += 1;
    }
    // SAFETY: as above; `len` bytes and the zero after them.
    (len < limit).then(|| unsafe { CStr::from_bytes_with_nul_unchecked(core::slice::from_raw_parts(text, len + 1)) })
}

/// A movie's ExternalInterface call's argument `index` when it is a string
/// (a scaleform_callback's arguments: `count` GFx values from `values`).
///
/// # Safety
/// `values` holds `count` GFx values, alive for `'a`; a string's text
/// (managed: its node's) a C string as long.
pub(super) unsafe fn string_argument<'a>(values: Option<raw::GfxValue>, count: u32, index: u32) -> Option<&'a CStr> {
    if index >= count {
        return None;
    }
    // SAFETY: the caller's: `index` is below the count.
    unsafe {
        let value = values?.at(index as usize);
        let kind = *value.kind();
        if kind & GFX_ARGUMENT_TYPE != GFX_STRING {
            return None;
        }
        let text = if kind & GFX_MANAGED != 0 {
            value.managed().map_or(core::ptr::null_mut(), |node| node.text())
        } else {
            value.text()
        };
        c_string(text, TEXT_LIMIT)
    }
}

/// A movie's ExternalInterface call's argument `index` when it is a number (an AS3 `int`, `uint` or
/// `Number` reaches the exe as one of the three).
///
/// # Safety
/// As [`string_argument`].
pub(super) unsafe fn number_argument(values: Option<raw::GfxValue>, count: u32, index: u32) -> Option<f64> {
    if index >= count {
        return None;
    }
    // SAFETY: the caller's: `index` is below the count.
    let (kind, low, high) = unsafe {
        let value = values?.at(index as usize);
        (*value.kind() & GFX_ARGUMENT_TYPE, *value.value(), *value.value_high())
    };
    match kind {
        GFX_UINT => Some(f64::from(low)),
        GFX_INT => Some(f64::from(low as i32)),
        GFX_NUMBER => Some(f64::from_bits(u64::from(high) << 32 | u64::from(low))),
        _ => None,
    }
}

/// `object`'s member `name` is the uint `value` (SetMember of the AS3 object interface,
/// 0x7C6A20); false when the value is no AS3 movie's object (nothing set) or the movie refused.
///
/// # Safety
/// `object` is a live GFx value of a movie on the hook's thread.
pub(super) unsafe fn set_uint_member(object: raw::GfxValue, name: &CStr, value: u32) -> bool {
    // SAFETY: the caller's.
    unsafe { set_member(object, name, GFX_UINT, value) }
}

/// `object`'s member `name` is the bool `value`, as [`set_uint_member`].
///
/// # Safety
/// As [`set_uint_member`].
pub(super) unsafe fn set_bool_member(object: raw::GfxValue, name: &CStr, value: bool) -> bool {
    // SAFETY: the caller's.
    unsafe { set_member(object, name, GFX_BOOL, u32::from(value)) }
}

/// `object`'s member `name` is the value of GFx type `kind` (a uint or a bool) whose data is `value`.
///
/// # Safety
/// As [`set_uint_member`].
unsafe fn set_member(object: raw::GfxValue, name: &CStr, kind: u32, value: u32) -> bool {
    let mut room = raw::GfxValueStorage::zeroed();
    let given = room.handle();
    // SAFETY: the caller's live value; its interface is called only when its vtable is the AS3
    // interface's, whose SetMember 0x7C6A20 is that slot; the name a C string; the value ours, a
    // uint or a bool.
    unsafe {
        let Some(interface) = object.interface() else { return false };
        if *interface.vtable() != raw::image::AS3_OBJECT_INTERFACE {
            return false;
        }
        *given.kind() = kind;
        *given.value() = value;
        let display = u32::from(*object.kind() & 0x8F == 0x0A);
        raw::engine_gfx_set_member(Some(interface), object.object(), name.as_ptr().cast(), Some(given), display) != 0
    }
}

impl Movie<'_> {
    /// Invokes the movie's `method` with the one value `value` (the game's own, which it keeps
    /// and releases); whether the movie took it.
    ///
    /// # Safety
    /// `value` is a live GFx value of this movie.
    pub(super) unsafe fn invoke_value(&self, method: &CStr, value: raw::GfxValue) -> bool {
        // SAFETY: a live movie on the hook's thread; the name a C string; the caller's value.
        let taken = unsafe { raw::engine_movie_invoke(Some(self.this), method.as_ptr().cast(), None, Some(value), 1) };
        taken & 0xFF != 0
    }

    pub fn invoke_text(&self, method: &CStr, value: &CStr) -> bool {
        self.invoke_strings(method, &[value])
    }

    /// Which movie this is (a new game world's is another), to tell it once.
    pub fn id(&self) -> usize {
        self.this.address() as usize
    }

    /// Invokes the movie's `method` with our `values` (Movie::Invoke
    /// 0x511600, no result); whether the movie took it.
    fn invoke(&self, method: &CStr, values: &mut [raw::GfxValueStorage]) -> bool {
        let count = values.len() as u32;
        // SAFETY: a live movie on the hook's thread; the name a C string and
        // the arguments our GFx values, whose texts outlive the call, as the
        // game's own Invokes pass them.
        let taken = unsafe {
            raw::engine_movie_invoke(Some(self.this), method.as_ptr().cast(), None,
                                     raw::GfxValueStorage::first(values), count)
        };
        taken & 0xFF != 0
    }

    /// The answer of the movie's `method` called with no arguments, when it is a bool (as the
    /// lobby asks `root.has_active_window`, 0x26CBFE); None when the movie has no such method or
    /// answers no bool.
    pub fn invoke_for_bool(&self, method: &CStr) -> Option<bool> {
        let mut answer = raw::GfxValueStorage::zeroed();
        let result = answer.handle();
        // SAFETY: a live movie on the hook's thread; the name a C string; the result our own
        // value, which a bool answer leaves unmanaged (nothing to release).
        unsafe {
            let taken = raw::engine_movie_invoke(Some(self.this), method.as_ptr().cast(), Some(result), None, 0);
            (taken & 0xFF != 0 && *result.kind() == GFX_BOOL).then(|| *result.value() & 0xFF != 0)
        }
    }

    /// Invokes the movie's `method` with one bool; whether the movie took it
    /// (it has that method: its root is made).
    pub fn invoke_bool(&self, method: &CStr, value: bool) -> bool {
        self.invoke_bools(method, [value])
    }

    /// Invokes the movie's `method` with these bools; whether the movie took
    /// it.
    pub fn invoke_bools<const N: usize>(&self, method: &CStr, values: [bool; N]) -> bool {
        let mut arguments = [const { raw::GfxValueStorage::zeroed() }; N];
        for (room, value) in arguments.iter_mut().zip(values) {
            let gfx = room.handle();
            // SAFETY: our own value.
            unsafe {
                *gfx.kind() = GFX_BOOL;
                *gfx.value() = u32::from(value);
            }
        }
        self.invoke(method, &mut arguments)
    }

    /// Invokes the movie's `method` with these strings (UTF-8, as the
    /// dictionaries are), at most [`MAX_STRINGS`]; whether the movie took it.
    pub fn invoke_strings(&self, method: &CStr, values: &[&CStr]) -> bool {
        let mut arguments = [const { raw::GfxValueStorage::zeroed() }; MAX_STRINGS];
        let count = values.len().min(MAX_STRINGS);
        for (room, text) in arguments.iter_mut().zip(&values[..count]) {
            let gfx = room.handle();
            // SAFETY: our own value; unmanaged, its text the caller's, alive
            // for the call.
            unsafe {
                *gfx.kind() = GFX_STRING;
                gfx.set_text(text.as_ptr().cast::<u8>().cast_mut());
            }
        }
        self.invoke(method, &mut arguments[..count])
    }

    /// The hud's centre message with a text of ours, for `time_ms`: the
    /// movie's `root.set_parameterized_message(text, 21h, 14h, time)`, as the
    /// game's show_parametrized_message invokes it for a dictionary key
    /// (0x2376CF; the font size and the shift are the welcome's, 0x23B360).
    /// Whether the movie took it.
    pub fn show_message(&self, text: &CStr, time_ms: u32) -> bool {
        let mut arguments = [const { raw::GfxValueStorage::zeroed() }; 4];
        let [message, numbers @ ..] = &mut arguments;
        let gfx = message.handle();
        // SAFETY: our own values; the string unmanaged, its text the
        // caller's, alive for the call.
        unsafe {
            *gfx.kind() = GFX_STRING;
            gfx.set_text(text.as_ptr().cast::<u8>().cast_mut());
            for (room, value) in numbers.iter_mut().zip([0x21, 0x14, time_ms]) {
                let gfx = room.handle();
                *gfx.kind() = GFX_UINT;
                *gfx.value() = value;
            }
        }
        self.invoke(c"root.set_parameterized_message", &mut arguments)
    }

    /// Invokes the movie's `method` with an unsigned GFx value and a string; whether the movie took it.
    /// Unsigned values and then a text; whether the movie took them.
    pub fn invoke_uints_text<const N: usize>(&self, method: &CStr, numbers: [u32; N], text: &CStr) -> bool {
        const MOST: usize = 3;
        const { assert!(N < MOST) };
        let mut arguments = [const { raw::GfxValueStorage::zeroed() }; MOST];
        let count = N + 1;
        for (room, &number) in arguments.iter_mut().zip(&numbers) {
            let gfx = room.handle();
            // SAFETY: our own value.
            unsafe {
                *gfx.kind() = GFX_UINT;
                *gfx.value() = number;
            }
        }
        let gfx = arguments[N].handle();
        // SAFETY: our own value; the string unmanaged, its text the caller's, alive for the call.
        unsafe {
            *gfx.kind() = GFX_STRING;
            gfx.set_text(text.as_ptr().cast::<u8>().cast_mut());
        }
        self.invoke(method, &mut arguments[..count])
    }

    /// Plain unsigned GFx values, every one (the room is sized by their
    /// count); whether the movie took them.
    pub fn invoke_uints<const N: usize>(&self, method: &CStr, values: &[u32; N]) -> bool {
        let mut arguments = [const { raw::GfxValueStorage::zeroed() }; N];
        for (room, &value) in arguments.iter_mut().zip(values) {
            let gfx = room.handle();
            // SAFETY: our own value.
            unsafe {
                *gfx.kind() = GFX_UINT;
                *gfx.value() = value;
            }
        }
        self.invoke(method, &mut arguments)
    }
}

impl Movie<'_> {
    /// GFx Numbers (type 5, an f64 each), every one (the room is sized by
    /// their count); whether the movie took them.
    pub fn invoke_numbers<const N: usize>(&self, method: &CStr, values: &[f64; N]) -> bool {
        let mut arguments = [const { raw::GfxValueStorage::zeroed() }; N];
        for (room, &value) in arguments.iter_mut().zip(values) {
            let gfx = room.handle();
            let bits = value.to_bits();
            // SAFETY: our own value: its type and the f64's two words.
            unsafe {
                *gfx.kind() = GFX_NUMBER;
                *gfx.value() = bits as u32;
                *gfx.value_high() = (bits >> 32) as u32;
            }
        }
        self.invoke(method, &mut arguments)
    }
}

/// A GFx value's type of an AS3 Object and of an Array (Scaleform::GFx::Value's VT_Object,
/// VT_Array), without the managed bit.
pub(super) const GFX_OBJECT: u32 = 8;
pub(super) const GFX_ARRAY: u32 = 9;

/// `value`'s object interface when it is the AS3 one (its vtable 0x8FC288): the only interface
/// whose slots these calls name.
///
/// # Safety
/// `value` is a live GFx value.
unsafe fn as3_interface(value: raw::GfxValue) -> Option<raw::GfxObjectInterface> {
    // SAFETY: the caller's live value; the interface's vtable only read.
    unsafe {
        let interface = value.interface()?;
        (*interface.vtable() == raw::image::AS3_OBJECT_INTERFACE).then_some(interface)
    }
}

/// `object`'s member `name` is `value` (SetMember of the AS3 object interface, 0x7C6A20); false
/// when `object` is no AS3 movie's value (nothing set) or the movie refused.
///
/// # Safety
/// `object` and `value` are live GFx values of a movie on the hook's thread.
pub(super) unsafe fn set_value_member(object: raw::GfxValue, name: &CStr, value: raw::GfxValue) -> bool {
    // SAFETY: the caller's live values; the interface is the AS3 one, whose SetMember 0x7C6A20
    // is that slot; the name a C string.
    unsafe {
        let Some(interface) = as3_interface(object) else { return false };
        let display = u32::from(*object.kind() & 0x8F == 0x0A);
        raw::engine_gfx_set_member(Some(interface), object.object(), name.as_ptr().cast(), Some(value), display) != 0
    }
}

/// `array`'s element `index` is `value` (SetElement of the AS3 object interface, 0x798340; the
/// array grows to it); false when `array` is no AS3 array.
///
/// # Safety
/// `array` and `value` are live GFx values of a movie on the hook's thread.
pub(super) unsafe fn set_element(array: raw::GfxValue, index: u32, value: raw::GfxValue) -> bool {
    // SAFETY: the caller's live values; the interface is the AS3 one, whose SetElement 0x798340
    // is its slot +34h; an array's own data its +8.
    unsafe {
        let Some(interface) = as3_interface(array) else { return false };
        if *array.kind() & 0x3F != GFX_ARRAY {
            return false;
        }
        raw::engine_gfx_set_element(Some(interface), array.object(), index, Some(value)) != 0
    }
}

/// `room` holds the unmanaged string `text` (the movie copies it where it is set).
///
/// # Safety
/// `text` outlives every use of the value.
pub(super) unsafe fn string_value(room: &mut raw::GfxValueStorage, text: &CStr) -> raw::GfxValue {
    let value = room.handle();
    // SAFETY: our own room; the text the caller's.
    unsafe {
        *value.kind() = GFX_STRING;
        value.set_text(text.as_ptr().cast::<u8>().cast_mut());
    }
    value
}

/// A GFx type's own bits (`kind & 8Fh`, Scaleform::GFx::Value's ValueType; the AS3 object
/// interface's release switches on them, 0x78E617): an array, a display object.
const GFX_TYPE: u32 = 0x8F;
const GFX_DISPLAY_OBJECT: u32 = 0x0A;

/// A GFx value an AS3 movie gave us (GetVariable, GetElement): an object it keeps a reference
/// to for us, given back when this is dropped, so none outlives the hook that asked for it.
pub(super) struct Held<'m> {
    room: raw::GfxValueStorage,
    movie: PhantomData<&'m Thread>,
}

impl<'m> Held<'m> {
    pub(super) fn value(&mut self) -> raw::GfxValue {
        self.room.handle()
    }

    fn empty() -> Held<'m> {
        Held { room: raw::GfxValueStorage::zeroed(), movie: PhantomData }
    }

    /// Its type's own bits.
    fn kind(&mut self) -> u32 {
        // SAFETY: our own value; Scaleform wrote it whole or left it zeroed.
        unsafe { *self.room.handle().kind() & GFX_TYPE }
    }

    /// The AS3 object interface and the object, when this is an AS3 movie's object.
    fn as3(&mut self) -> Option<(raw::GfxObjectInterface, raw::GfxObject)> {
        let value = self.room.handle();
        // SAFETY: our own value, as `kind`; the interface, when there is one, is the movie's,
        // alive while the movie is.
        unsafe {
            let interface = value.interface()?;
            (*interface.vtable() == raw::image::AS3_OBJECT_INTERFACE).then_some(())?;
            Some((interface, value.object()?))
        }
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let value = self.room.handle();
        // SAFETY: our own value; a managed one holds a reference of an AS3 movie's object
        // (every value here comes from an AS3 movie: `as3` refuses others), which its interface's
        // ObjectRelease (0x78E610) gives back, as the game does for its own (0x23B1E8).
        unsafe {
            if *value.kind() & GFX_MANAGED == 0 {
                return;
            }
            let Some(interface) = value.interface() else { return };
            if *interface.vtable() == raw::image::AS3_OBJECT_INTERFACE {
                raw::engine_gfx_release(Some(interface), Some(value), value.object());
            }
        }
    }
}

/// An array of an AS3 movie's, for the hook that got it ([`Movie::array`]).
pub struct GfxArray<'m> {
    held: Held<'m>,
}

/// An element of a [`GfxArray`].
pub enum Element<'m> {
    /// None at that index (undefined or null).
    Missing,
    DisplayObject(DisplayObject<'m>),
    /// Something else, or an index the array refused.
    Other,
}

impl<'m> GfxArray<'m> {
    /// The element at `index`.
    pub fn element(&mut self, index: u32) -> Element<'m> {
        let Some((interface, array)) = self.held.as3() else { return Element::Other };
        let mut element = Held::empty();
        let value = element.room.handle();
        // SAFETY: the array is the live AS3 movie's (held); GetElement (0x7CC9D0) writes our
        // zeroed value, which it releases first only when managed.
        let found = unsafe { raw::engine_gfx_get_element(Some(interface), Some(array), index, Some(value)) } != 0;
        match element.kind() {
            _ if !found => Element::Other,
            0 | 1 => Element::Missing,
            GFX_DISPLAY_OBJECT => Element::DisplayObject(DisplayObject { held: element }),
            _ => Element::Other,
        }
    }
}

/// A display object of an AS3 movie's, for the hook that got it: its members read and set as
/// the movie's own code would (the property's getter or setter runs; no ActionScript of ours).
pub struct DisplayObject<'m> {
    held: Held<'m>,
}

impl DisplayObject<'_> {
    /// Its member `name` when it is a Number (GetMember 0x7CB8A0).
    pub fn number(&mut self, name: &CStr) -> Option<f64> {
        let (interface, object) = self.held.as3()?;
        let mut room = Held::empty();
        let value = room.room.handle();
        // SAFETY: the object is the live AS3 movie's (held); GetMember writes our zeroed value;
        // a Number is its type 5 and an f64 in its two words.
        unsafe {
            if raw::engine_gfx_get_member(Some(interface), Some(object), name.as_ptr().cast(), Some(value), 1) == 0 {
                return None;
            }
            (room.kind() == GFX_NUMBER)
                .then(|| f64::from_bits(u64::from(*value.value_high()) << 32 | u64::from(*value.value())))
        }
    }

    /// Its member `name` set to the Number `value` (SetMember 0x7C6A20); whether it was.
    pub fn set_number(&mut self, name: &CStr, value: f64) -> bool {
        let Some((interface, object)) = self.held.as3() else { return false };
        let mut room = raw::GfxValueStorage::zeroed();
        let given = room.handle();
        let bits = value.to_bits();
        // SAFETY: the object is the live AS3 movie's (held); the value ours, a Number: its type
        // and the f64's two words.
        unsafe {
            *given.kind() = GFX_NUMBER;
            *given.value() = bits as u32;
            *given.value_high() = (bits >> 32) as u32;
            raw::engine_gfx_set_member(Some(interface), Some(object), name.as_ptr().cast(), Some(given), 1) != 0
        }
    }
}

impl Movie<'_> {
    /// The array at `path` of this movie (GetVariable 0x511520: "root.<member>..."), when it is one.
    pub fn array(&self, path: &CStr) -> Option<GfxArray<'_>> {
        let mut held = Held::empty();
        let value = held.room.handle();
        // SAFETY: a live movie on the hook's thread; GetVariable writes our zeroed value; the
        // path a C string.
        let found = unsafe { raw::engine_movie_get_variable(Some(self.this), Some(value), path.as_ptr().cast()) } != 0;
        (found && held.kind() == GFX_ARRAY && held.as3().is_some()).then_some(GfxArray { held })
    }
}

/// The icon ids the hud's table has rows for (update_player_icons' flush counts to 67h, 0x23B197).
pub const ICON_ROWS: u8 = 0x67;

/// What changed in an icon's row since the movie was last sent it (the row's dirty byte, +15h).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IconChanges(u8);

impl IconChanges {
    /// x, y and the scale (set_icon_position 0x23C050).
    pub const PLACE: IconChanges = IconChanges(0x01);
    pub const RGB: IconChanges = IconChanges(0x04);
    pub const ALPHA: IconChanges = IconChanges(0x08);
    pub const VISIBLE: IconChanges = IconChanges(0x10);
    pub const NAME_VISIBLE: IconChanges = IconChanges(0x20);
    pub const CARRIER: IconChanges = IconChanges(0x40);

    pub const fn new(bits: u8) -> IconChanges {
        IconChanges(bits)
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn contains(self, other: IconChanges) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn union(self, other: IconChanges) -> IconChanges {
        IconChanges(self.0 | other.0)
    }

    /// Whether every change is one of `allowed`'s.
    pub fn within(self, allowed: IconChanges) -> bool {
        self.0 & !allowed.0 == 0
    }
}

/// An icon's row as the game keeps it for the movie, read once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconRowState {
    /// The movie has the icon (create_hud_icon made it).
    pub in_use: bool,
    pub changes: IconChanges,
    pub x: f32,
    pub y: f32,
    /// The scale by the distance, the movie's `z`.
    pub scale: f32,
    pub alpha: u8,
}

/// One row of the hud's icon table (+374h), at `player_icons.flush`.
pub struct IconRow<'t> {
    id: u8,
    this: raw::IconRow,
    thread: PhantomData<&'t Thread>,
}

impl IconRow<'_> {
    /// The icon's id: the movie's, a player's place below 25h, then the match's objects.
    pub fn id(&self) -> u8 {
        self.id
    }

    pub fn read(&self) -> IconRowState {
        // SAFETY: a row of the live hud's table, on its thread (`GameWorldUi::icon_rows`).
        unsafe {
            IconRowState {
                in_use: read(self.this.in_use()) != 0,
                changes: IconChanges(read(self.this.dirty())),
                x: read(self.this.x()),
                y: read(self.this.y()),
                scale: read(self.this.scale()),
                alpha: read(self.this.alpha()),
            }
        }
    }

    /// The row's changes are the movie's now: its dirty byte zeroed, as the game's flush does
    /// for a row it sent (0x23B12B), so the flush sends it no more.
    pub fn sent(&mut self) {
        // SAFETY: as `read`; the game's own write after a send.
        unsafe { self.this.dirty().write(0) }
    }
}

impl<'t> GameWorldUi<'t> {
    /// At `player_icons.flush` (update_player_icons about to send its changed rows).
    pub fn at_icons_flush(ctx: &'t Context<'_>) -> Option<GameWorldUi<'t>> {
        // SAFETY: the context is this site's: ESI update_player_icons' ui, alive while it runs
        // on the game's thread.
        let this = unsafe { raw::site::player_icons_flush::ui(ctx) }?;
        Some(GameWorldUi { this, thread: PhantomData })
    }

    /// Its icon table's rows, in id order (the flush's).
    pub fn icon_rows(&self) -> impl Iterator<Item = IconRow<'t>> + use<'t> {
        // SAFETY: the live hud's table of ICON_ROWS rows (the flush's bound).
        let first = unsafe { self.this.icon_rows() };
        (0..ICON_ROWS).map(move |id| IconRow {
            id,
            // SAFETY: as above: `id` is below the table's count.
            this: unsafe { first.at(usize::from(id)) },
            thread: PhantomData,
        })
    }
}

impl<'t> Movie<'t> {
    /// An AS3 object or array owned by this movie. Held releases the reference
    /// on every exit, including a failed construction or member assignment.
    pub(super) fn make(&self, kind: u32) -> Option<Held<'t>> {
        let mut held = Held::empty();
        let value = held.room.handle();
        // SAFETY: the live movie writes its result into our own empty value.
        unsafe {
            match kind {
                GFX_OBJECT => raw::engine_movie_create_object(Some(self.this), Some(value), core::ptr::null(), None, 0),
                GFX_ARRAY => raw::engine_movie_create_array(Some(self.this), Some(value)),
                _ => return None,
            }
        }
        (held.kind() == kind && held.as3().is_some()).then_some(held)
    }
}
