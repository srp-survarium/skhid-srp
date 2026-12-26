//! The player's input: survarium::player_input_handler, which turns the
//! keys' events into the input sent each tick, and the input as a world takes
//! it (game_world_core::change_input<player_input>, [`InputChange`]).

use artefact_carry::carry::QuickSlot;

use super::context::{Context, Reg};
use super::hook::{Handle, Thread};
use super::inventory::Inventory;
use super::ui::{Movie, movie_of};
use super::world::GameWorld;
use crate::raw;

/// A game action (an entry of the action table). A newtype, not an enum:
/// the game passes actions a patch does not model (spot is `0x22`), and a
/// hooked function hands those on unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Action(pub u32);

impl Action {
    /// The weapon keys (wpn_1, wpn_2, default 1 and 2), and the wheel's next
    /// and previous weapon.
    pub const WEAPON_1: Action = Action(0x1D);
    pub const WEAPON_2: Action = Action(0x1E);
    pub const WEAPON_NEXT: Action = Action(0x24);
    pub const WEAPON_PREV: Action = Action(0x25);
    /// throw_grenade, default G.
    pub const GRENADE: Action = Action(0x20);
    /// use, default E.
    pub const USE: Action = Action(0x35);
    /// fire, default the left mouse button.
    pub const FIRE: Action = Action(0x26);
    /// quick_use_1 (default 3); the six quick places' actions follow each
    /// other, to quick_use_6.
    pub const QUICK_USE_1: Action = Action(0x39);
    pub const QUICK_USE_6: Action = Action(0x3E);
    /// commit_suicide, default key K (action table entry 0xA74D20).
    pub const COMMIT_SUICIDE: Action = Action(0x1F);
    /// spot.
    pub const SPOT: Action = Action(0x22);
    /// artefact (action table entry 0xA74D5C): unused by the game; patch 78
    /// gives it the default key H and a controls row (patch 62's table), and
    /// holding it makes a quick-use key offer that slot's artefact.
    pub const ARTEFACT: Action = Action(0x23);
    /// ptt_nearby: the action table's debug entry serialize_player_state
    /// (0xA74E10, default O), renamed and made a chat key (kind 8) by patch 66:
    /// push-to-talk of the 10 m voice.
    pub const PTT_NEARBY: Action = Action(0x37);
    /// ptt (entry 0xA74F8C, kind 8, default P): patch 66's push-to-talk of
    /// the radio.
    pub const PTT: Action = Action(0x47);
    /// ptt_all (a row of patch 66's in the moved action table,
    /// item_hotkeys_026g.asm, kind 8, default I): push-to-talk of the radio
    /// to all, both teams.
    pub const PTT_ALL: Action = Action(0x5B);
    /// call_companion (patch 611's row of the moved action table, default B): a mission's call of a friend who
    /// waits.
    pub const CALL_COMPANION: Action = Action(0x63);
    /// night_vision_goggles (patch 632's row of the moved action table, default L): a mission's night vision
    /// down and up.
    pub const NIGHT_VISION_GOGGLES: Action = Action(0x64);
    /// screenshot: the action table's entry 0xA74CBC, the game's `torch`,
    /// which nothing in the game reads; patch 152 names it and gives it F11.
    pub const SCREENSHOT: Action = Action(0x1A);
    /// screenshot_no_ui: the entry 0xA74CD0, the game's `night_vision`, as
    /// unread; patch 152's F12.
    pub const SCREENSHOT_NO_UI: Action = Action(0x1B);
    /// scope_next (patch 206's row of the moved action table,
    /// item_hotkeys_026g.asm, default Y): the switch between a weapon's main
    /// and second sight.
    pub const SCOPE_NEXT: Action = Action(0x5A);
    // Patch 396, in the same order as the Controls rows.
    pub const RETICLE_NEXT: Action = Action(0x5C);
    pub const RETICLE_SIZE: Action = Action(0x5D);
    pub const RETICLE_COLOUR: Action = Action(0x5E);
    pub const RETICLE_BRIGHTER: Action = Action(0x5F);
    pub const RETICLE_DIMMER: Action = Action(0x60);
    pub const RETICLE_PREVIOUS: Action = Action(0x61);
    /// pump_weapon (patch 420's row of the moved action table,
    /// item_hotkeys_026g.asm, default unbound 0): manual pump / dynamo crank.
    pub const PUMP_WEAPON: Action = Action(0x62);
    /// The binder's answer for a key without an action (kNOTBINDED; the
    /// game's own test at 0x23FE39).
    pub const NONE: Action = Action(0x49);
}

/// What the input handler holds of an action: its last key event, as
/// on_keyboard_action pushes it (0.10b `player_input_handler::action_state_enum`:
/// down 0, up 1, hold 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionState {
    Down,
    Up,
    Hold,
}

/// A state the game gave that is none of [`ActionState`]'s.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnknownActionState(pub u32);

impl ActionState {
    /// The game's value of it, as on_keyboard_action pushes it.
    const fn raw(self) -> u32 {
        match self {
            ActionState::Down => 0,
            ActionState::Up => 1,
            ActionState::Hold => 2,
        }
    }

    pub fn parse(raw: u32) -> Result<ActionState, UnknownActionState> {
        match raw {
            0 => Ok(ActionState::Down),
            1 => Ok(ActionState::Up),
            2 => Ok(ActionState::Hold),
            other => Err(UnknownActionState(other)),
        }
    }
}

/// A key's event as player_input_handler::on_keyboard_action is given it
/// (its third argument; 0.10b `input::enum_keyboard_action`: down 1, up 2,
/// hold 3, the game pushing them as [`ActionState`]'s 0, 1, 2 at 0x23FEA4,
/// 0x23FF14, 0x23FED8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyboardAction {
    Down,
    Up,
    Hold,
}

impl KeyboardAction {
    pub fn parse(raw: u32) -> Option<KeyboardAction> {
        match raw {
            1 => Some(KeyboardAction::Down),
            2 => Some(KeyboardAction::Up),
            3 => Some(KeyboardAction::Hold),
            _ => None,
        }
    }
}

/// Bits of an input's action mask (the simulation reads them): the bits
/// process_first_person_mode sets per action (client_patch.md section 3.58).
/// A set of bits; the game's unmodelled ones pass through unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionMask(u32);

impl ActionMask {
    pub const NONE: ActionMask = ActionMask(0);
    pub const FORWARD: ActionMask = ActionMask(0x1);
    pub const BACK: ActionMask = ActionMask(0x2);
    pub const LEFT: ActionMask = ActionMask(0x4);
    pub const RIGHT: ActionMask = ActionMask(0x8);
    pub const JUMP: ActionMask = ActionMask(0x10);
    pub const FIRE: ActionMask = ActionMask(0x20);
    pub const RELOAD: ActionMask = ActionMask(0x40);
    pub const AIM: ActionMask = ActionMask(0x80);
    pub const CROUCH: ActionMask = ActionMask(0x100);
    pub const SPRINT: ActionMask = ActionMask(0x200);
    /// The six quick-use slots, 4000h..80000h.
    pub const QUICK_USE: ActionMask = ActionMask(0x3F << 14);
    pub const HOLD_BREATH: ActionMask = ActionMask(1 << 20);
    pub const USE: ActionMask = ActionMask(1 << 21);
    pub const DROP: ActionMask = ActionMask(1 << 22);
    pub const GRENADE: ActionMask = ActionMask(1 << 23);
    /// The player kills themselves: base_player::process_quick_slots hits
    /// their own head.
    pub const SUICIDE: ActionMask = ActionMask(1 << 24);
    pub const MELEE: ActionMask = ActionMask(1 << 27);
    /// Patch 420: manual pressure pump / dynamo crank / ratchet wind-up.
    /// Wire input emits `PUMP_CHORD` (`CHORD | 0b11_1110 << 14`); `artefact-carry` strips
    /// `QUICK_USE` and preserves `PUMP` (bit 29) into `user.actions()`.
    pub const PUMP: ActionMask = ActionMask(srp_validate::messages::PUMP);
    pub const PUMP_QUICK: ActionMask = ActionMask(srp_validate::messages::PUMP_QUICK);
    pub const PUMP_CHORD: ActionMask = ActionMask(srp_validate::messages::PUMP_CHORD);
    /// Patch 206: the second sight's switch, on the key's press only (bit
    /// 30, which the stock game neither sets nor reads;
    /// srp_validate::messages::SCOPE_NEXT).
    pub const SCOPE_NEXT: ActionMask = ActionMask(srp_validate::messages::SCOPE_NEXT);

    /// The quick-use bit of `slot` (one of [`QUICK_USE`](Self::QUICK_USE)).
    pub const fn quick_use(slot: QuickSlot) -> ActionMask {
        ActionMask(1 << (14 + slot.get() as u32))
    }

    pub const fn union(self, other: ActionMask) -> ActionMask {
        ActionMask(self.0 | other.0)
    }

    pub const fn intersection(self, other: ActionMask) -> ActionMask {
        ActionMask(self.0 & other.0)
    }

    pub const fn without(self, other: ActionMask) -> ActionMask {
        ActionMask(self.0 & !other.0)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn from_bits(bits: u32) -> ActionMask {
        ActionMask(bits)
    }
}

/// The input handler, while it builds an input. A [`Handle`]: the generated
/// shim makes it from a hook's argument; a patch receives it.
pub struct InputHandler<'t> {
    this: raw::PlayerInputHandler,
    thread: &'t Thread,
}

impl<'t> Handle<'t> for InputHandler<'t> {
    type Raw = raw::PlayerInputHandler;

    unsafe fn from_raw(thread: &'t Thread, raw: Option<raw::PlayerInputHandler>) -> Option<Self> {
        raw.map(|this| InputHandler { this, thread })
    }
}

impl<'t> InputHandler<'t> {
    /// Only a live match's own player can make local selections.
    pub fn live_player(&self) -> Option<super::world::Player<'t>> {
        let client = self.game_world()?.network_client()?;
        if client.playback() != super::world::Playback::Match {
            return None;
        }
        let player = client.local_player()?;
        (player.inserted() && player.alive()).then_some(player)
    }

    /// Identity only, compared with the last draw.
    pub fn live_held_weapon(&self) -> Option<super::attachments::WeaponId> {
        let player = self.live_player()?;
        // SAFETY: this live player's held object is only compared by identity.
        // No weapon fields are read, even when it holds a different object.
        let held = unsafe { player.this.held_item()?.weapon() };
        Some(super::attachments::WeaponId::of(held))
    }

    /// Returns the raw `weapon_core` pointer when the local player currently holds a live weapon.
    pub(super) fn live_held_weapon_raw(&self) -> Option<raw::Weapon> {
        let player = self.live_player()?;
        // SAFETY: vtable check verifies the held item is a live `weapon` / `weapon_core`.
        unsafe {
            let held = player.this.held_item()?;
            let vt = super::world::read(held.vtable());
            (vt == raw::image::WEAPON_VTABLE || vt == raw::image::WEAPON_CORE_VTABLE)
                .then(|| held.weapon())
        }
    }

    /// At `input_builder.end` (process_first_person_mode's epilogue).
    pub fn at_builder_end(ctx: &'t super::Context<'_>) -> Option<InputHandler<'t>> {
        // SAFETY: the context is this site's: the handler building the input,
        // alive until the epilogue returns, on the hook's thread.
        let this = unsafe { raw::site::input_builder_end::handler(ctx) }?;
        Some(InputHandler { this, thread: ctx.thread() })
    }

    /// The inventory whose quick slots the hud shows: its game world's
    /// network client's local player's, as game_world_ui::update_local_player_state
    /// (0x23B740) reads them. None without a local player (a spectator's game,
    /// a replay).
    pub fn local_inventory(&self) -> Option<Inventory<'t>> {
        // SAFETY: the handler's game world (+334h), alive while the handler
        // builds the input, on the hook's thread.
        let world = unsafe { self.this.game_world() }?;
        GameWorld::of(world, self.thread).network_client()?.local_player()?.inventory()
    }

    /// The player whose quick slots the hud shows ([`Self::local_inventory`]'s).
    pub fn local_player(&self) -> Option<super::world::Player<'t>> {
        // SAFETY: as local_inventory.
        let world = unsafe { self.this.game_world() }?;
        GameWorld::of(world, self.thread).network_client()?.local_player()
    }

    /// The game world it builds the input for (+334h).
    pub fn game_world(&self) -> Option<GameWorld<'t>> {
        // SAFETY: as local_inventory.
        let world = unsafe { self.this.game_world() }?;
        Some(GameWorld::of(world, self.thread))
    }
}

impl<'t> InputHandler<'t> {
    /// At `hold_keys.frame` (on_after_processing's start): once a frame, the
    /// frame's keys handed out and its input not yet built.
    pub fn at_frame_keys_done(ctx: &'t super::Context<'_>) -> Option<InputHandler<'t>> {
        // SAFETY: the context is this site's: ECX the handler whose
        // on_after_processing starts, alive for the call, on the hook's thread.
        let this = unsafe { raw::site::hold_keys_frame::handler(ctx) }?;
        Some(InputHandler { this, thread: ctx.thread() })
    }

    /// At `hold_keys.unbuilt_end` (on_after_processing's end, but for the first and third person's): the camera's own
    /// handling of the frame is done, and the input is not built.
    pub fn at_frame_unbuilt(ctx: &'t super::Context<'_>) -> Option<InputHandler<'t>> {
        // SAFETY: the context is this site's: ESI the handler whose
        // on_after_processing is about to return, alive, on the hook's thread.
        let this = unsafe { raw::site::hold_keys_unbuilt_end::handler(ctx) }?;
        Some(InputHandler { this, thread: ctx.thread() })
    }

    /// The hud movie of the handler's game world, when the hud has one.
    pub fn hud_movie(&self) -> Option<Movie<'t>> {
        // SAFETY: the handler's game world (+334h) and the hud inside it, alive
        // while the handler runs, on the hook's thread.
        unsafe { movie_of(self.this.game_world()?.ui().hud_movie()) }
    }
}

impl InputHandler<'_> {
    pub(in crate::vostok) fn raw(&self) -> raw::PlayerInputHandler {
        self.this
    }

    /// Puts an action's event among the frame's, as on_keyboard_action does
    /// for a key's (0x23FE9A..0x23FEB5): into the ring the input builder
    /// reads this frame (push_back 0x242580), then the actions that depend
    /// on it (process_dependent_actions 0x240170).
    pub fn push_event(&mut self, action: Action, state: ActionState) {
        let event = [action.0, state.raw()];
        // SAFETY: the handler is alive for the hook, on the game's thread;
        // its ring is inside it, and push_back copies the two dwords it is
        // given (a full ring loses its oldest event, never writes past its
        // 41h pairs). process_dependent_actions reads the handler's held
        // actions and its rules' static table alone.
        unsafe {
            raw::engine_action_push(Some(self.this.events()), event.as_ptr());
            raw::engine_dependent_actions(Some(self.this), action.0, state.raw());
        }
    }

    /// The state of `action`: `None` when the handler has none, or when it
    /// is no [`ActionState`].
    pub fn action_state(&self, action: Action) -> Option<ActionState> {
        let mut state = 0;
        // SAFETY: the handler is alive for the hook, on the game's thread (the
        // Thread it borrows); action_present reads it and writes `state` alone.
        let present = unsafe { raw::engine_action_present(Some(self.this), action.0, &mut state) };
        if present == 0 {
            return None;
        }
        ActionState::parse(state).ok()
    }

    /// Whether `action` has an event this tick or is held: the input builder's
    /// own test for the bit of each action it sets (action_present 0x242460's
    /// answer, the state whatever it is: down, held or up).
    pub fn action_present(&self, action: Action) -> bool {
        let mut state = 0;
        // SAFETY: as action_state.
        unsafe { raw::engine_action_present(Some(self.this), action.0, &mut state) != 0 }
    }

    /// The turn of the input being built (+338h): what on_mouse_move
    /// (0x240200) and the turn keys (0x2413D2..0x24151F) added up this frame,
    /// on_before_processing (0x241107) having set it to 0 at the frame's start.
    pub fn turn(&self) -> Rotation {
        // SAFETY: as actions.
        Rotation(unsafe { *self.this.turn() })
    }

    /// Sets the turn of the input being built.
    pub fn set_turn(&mut self, turn: Rotation) {
        // SAFETY: as set_actions.
        unsafe { self.this.turn().write(turn.0) }
    }

    /// The action mask of the input being built.
    pub fn actions(&self) -> ActionMask {
        // SAFETY: the handler is alive for the hook, on its thread.
        ActionMask(unsafe { *self.this.actions() })
    }

    /// The input being built becomes that of a player who touches nothing.
    pub fn let_go(&mut self) {
        // SAFETY: the handler is alive for the hook, on its thread.
        unsafe { super::freeze::clear_input(self.this) }
    }

    pub fn set_actions(&mut self, actions: ActionMask) {
        // SAFETY: as actions.
        unsafe { *self.this.actions() = actions.0 }
    }

    /// Adds `actions` to the mask of the input being built.
    pub fn add_actions(&mut self, actions: ActionMask) {
        // SAFETY: as actions; the mask is the handler's own, which the input
        // builder goes on filling after the hook.
        unsafe { *self.this.actions() |= actions.0 }
    }
}

/// A key's event at player_input_handler::on_keyboard_action once the key
/// binder answered (`hold_keys.key`, 0x23FE37): the key, what happened to it,
/// the action its binding gives it (`Action::NONE` for none), and the handler
/// about to take the event.
pub struct KeyAction<'t> {
    handler: InputHandler<'t>,
    key: u32,
    kind: KeyboardAction,
    action: Action,
}

impl<'t> KeyAction<'t> {
    /// None for a kind the engine does not define (the game ignores it too).
    pub fn at(ctx: &'t Context<'_>) -> Option<KeyAction<'t>> {
        use raw::site::hold_keys_key as site;
        // SAFETY: the context is this site's: EAX the binder's answer, EBX
        // the handler and EBP on_keyboard_action's frame (its arguments the
        // key at +0Ch and its kind at +10h), alive while it runs on the
        // game's thread.
        let (action, this, key, kind) = unsafe {
            let frame = site::frame(ctx)?;
            (site::action(ctx), site::handler(ctx)?, *frame.key(), *frame.state())
        };
        let handler = InputHandler { this, thread: ctx.thread() };
        Some(KeyAction { handler, key, kind: KeyboardAction::parse(kind)?, action: Action(action) })
    }

    /// The key's code: a DirectInput key.
    pub fn key(&self) -> u32 {
        self.key
    }

    pub fn kind(&self) -> KeyboardAction {
        self.kind
    }

    /// The action the key's own binding gives it, for the kinds the handler asks.
    pub fn action(&self) -> Action {
        self.action
    }

    pub fn handler(&mut self) -> &mut InputHandler<'t> {
        &mut self.handler
    }
}

/// The key the game is about to open the chat for (`chat.open_key`, 0x25CF18): its DirectInput code.
pub fn chat_open_key(ctx: &Context<'_>) -> u32 {
    // SAFETY: the context is this site's: ESI the pressed key's code.
    unsafe { raw::site::chat_open_key::key(ctx) }
}

/// A mouse button's event at player_input_handler::on_mouse_key_action once
/// the key binder answered (`mission_keys.button`, 0x23FF82).
pub struct ButtonAction<'t> {
    handler: InputHandler<'t>,
    button: u32,
    state: ActionState,
    action: Action,
}

impl<'t> ButtonAction<'t> {
    /// None for a kind the engine does not define.
    pub fn at(ctx: &'t Context<'_>) -> Option<ButtonAction<'t>> {
        use raw::site::mission_keys_button as site;
        // SAFETY: the context is this site's: EAX the binder's answer, EBX
        // the handler and EBP on_mouse_key_action's frame (its arguments the
        // button at +0Ch and its kind at +10h), alive while it runs on the
        // game's thread.
        let (action, this, button, kind) = unsafe {
            let frame = site::frame(ctx)?;
            (site::action(ctx), site::handler(ctx)?, *frame.button(), *frame.state())
        };
        // a button's kinds are the pushed states (down 0, up 1, held 2)
        let state = ActionState::parse(kind).ok()?;
        let handler = InputHandler { this, thread: ctx.thread() };
        Some(ButtonAction { handler, button, state, action: Action(action) })
    }

    /// The button's code: 151h and its number, from the left one.
    pub fn button(&self) -> u32 {
        self.button
    }

    pub fn state(&self) -> ActionState {
        self.state
    }

    pub fn action(&self) -> Action {
        self.action
    }

    pub fn handler(&mut self) -> &mut InputHandler<'t> {
        &mut self.handler
    }
}

/// A notch of the mouse's wheel at player_input_handler::on_mouse_move once
/// the key binder answered (`mission_keys.wheel`, 0x24104B), about to push
/// the notch's action.
pub struct WheelAction<'t> {
    handler: InputHandler<'t>,
    turned: i32,
}

impl<'t> WheelAction<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<WheelAction<'t>> {
        use raw::site::mission_keys_wheel as site;
        // SAFETY: the context is this site's: EBX the handler and EBP
        // on_mouse_move's frame (its wheel at +14h), alive while it runs on
        // the game's thread.
        let (this, turned) = unsafe { (site::handler(ctx)?, *site::frame(ctx)?.wheel()) };
        let handler = InputHandler { this, thread: ctx.thread() };
        Some(WheelAction { handler, turned: turned as i32 })
    }

    /// How far the wheel turned: above 0 away from the player (up).
    pub fn turned(&self) -> i32 {
        self.turned
    }

    pub fn handler(&mut self) -> &mut InputHandler<'t> {
        &mut self.handler
    }
}

/// An input's rotation (`math::half2`): two IEEE half floats, the yaw's and
/// the pitch's turn, as they came. Never decoded: every world adds the halves
/// as they are, so a re-encoded one would be another simulation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rotation(u32);

/// A half float's exponent field.
const HALF_EXPONENT: u16 = 0x7C00;
/// The exponent of 1024.0: a rotation of 163 turns in one input.
const HALF_EXPONENT_1024: u16 = 25 << 10;

impl Rotation {
    pub fn from_bits(bits: u32) -> Rotation {
        Rotation(bits)
    }

    /// The input of a turn so far to the left (radians) and up (look-pitch units).
    pub fn of(yaw: f32, pitch: f32) -> Rotation {
        Rotation(u32::from(half(yaw)) | u32::from(half(pitch)) << 16)
    }

    pub fn bits(self) -> u32 {
        self.0
    }

    /// Whether a client's mouse can make it: both halves numbers, each under
    /// 1024 radians. The match server's rule (`PlayerInput::rotation_is_sane`,
    /// crates/survarium), which refuses every input 0.27d's change_input
    /// refuses (its validator 0x1EA990: a half that is a NaN or an infinity)
    /// and those whose sum of two merged into one node (0x2C5B60) could reach
    /// infinity.
    pub fn is_sane(self) -> bool {
        [self.0 as u16, (self.0 >> 16) as u16].iter().all(|half| half & HALF_EXPONENT < HALF_EXPONENT_1024)
    }

    /// The two halves' values, yaw (radians) and pitch (look-pitch units),
    /// as half_to_float (0x0F66D0) makes them: for reading only, never to
    /// encode an input again.
    pub fn values(self) -> (f32, f32) {
        (half_value(self.0 as u16), half_value((self.0 >> 16) as u16))
    }
}

/// The half float of a small value: one too small for a normal half is 0, one too large the largest.
fn half(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = (bits >> 16) as u16 & 0x8000;
    let exponent = (bits >> 23 & 0xFF) as i32 - 127 + 15;
    match exponent {
        ..=0 => sign,
        1..=30 => sign | (exponent as u16) << 10 | (bits >> 13 & 0x3FF) as u16,
        _ => sign | 0x7BFF,
    }
}

/// An IEEE half float's value.
fn half_value(half: u16) -> f32 {
    let sign = u32::from(half >> 15) << 31;
    let exponent = u32::from(half >> 10 & 0x1F);
    let fraction = u32::from(half & 0x3FF);
    match exponent {
        // 0 and the subnormals: the fraction times 2^-24
        0 => {
            let value = fraction as f32 * f32::from_bits((127 - 24) << 23);
            if sign != 0 { -value } else { value }
        }
        0x1F => f32::from_bits(sign | 0xFF << 23 | fraction << 13),
        _ => f32::from_bits(sign | (exponent + 127 - 15) << 23 | fraction << 13),
    }
}

/// game_world_core::change_input<player_input>'s event action (its result,
/// `event_action_enum`) for an input it refused: what both of 0.26g's own
/// refusals ("older than last resync", 0x1FAD10) and 0.27d's "input is
/// invalid" (0x1EFA3F) return. Its callers read nothing of a refusal.
const REJECTED: u32 = 6;

/// A player input at the start of a world's change_input (`change_input.player`,
/// 0x1FAB50): every input a world takes goes through it, a local one, a
/// relayed one, a moved one and a replay's.
pub struct InputChange<'c, 'm> {
    ctx: &'c mut Context<'m>,
    rotation: Rotation,
    time: u32,
    place: u8,
}

impl<'c, 'm> InputChange<'c, 'm> {
    pub fn at(ctx: &'c mut Context<'m>) -> Option<InputChange<'c, 'm>> {
        use raw::site::change_input_player as site;
        // SAFETY: the context is this site's: its ESP the function's
        // arguments, alive while it runs on the game's thread.
        let (rotation, time, place) = unsafe {
            let frame = site::frame(&*ctx)?;
            (*frame.rotation(), *frame.time(), *frame.player())
        };
        Some(InputChange { ctx, rotation: Rotation(rotation), time, place })
    }

    pub fn rotation(&self) -> Rotation {
        self.rotation
    }

    pub fn time(&self) -> u32 {
        self.time
    }

    pub fn place(&self) -> u8 {
        self.place
    }

    /// The world does not take it: nothing of it is kept. The caller then
    /// leaves by the site's `refused` exit (its `ret 24h`).
    pub fn refuse(self) {
        self.ctx.set_reg(Reg::Eax, REJECTED);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotations_a_mouse_makes_and_the_rest() {
        let both = |x: u16, y: u16| Rotation::from_bits(u32::from(x) | u32::from(y) << 16).is_sane();
        assert!(both(0, 0));
        assert!(both(0x3C00, 0xBC00)); // 1.0, -1.0
        assert!(both(0x63FF, 0xE3FF)); // 1023.5 and its negative
        assert!(both(0x0001, 0x8000)); // a subnormal, -0
        for wrong in [0x6400, 0xE400, 0x7BFF, 0x7C00, 0xFC00, 0x7E00, 0xFFFF] {
            // 1024, -1024, 65504, the infinities, NaNs
            assert!(!both(wrong, 0), "{wrong:#x} as the yaw");
            assert!(!both(0, wrong), "{wrong:#x} as the pitch");
        }
    }

    #[test]
    fn halves_read_as_their_values() {
        for (half, value) in [
            (0x0000, 0.0),
            (0x3C00, 1.0),
            (0xBC00, -1.0),
            (0x3555, 0.333_251_95),
            (0x63FF, 1023.5),
            (0x0001, 5.960_464_5e-8),
            (0x83FF, -6.097_555e-5),
        ] {
            assert_eq!(half_value(half), value, "{half:#x}");
        }
        assert_eq!(half_value(0x7C00), f32::INFINITY);
        assert!(half_value(0x7E00).is_nan());
        assert_eq!(Rotation::from_bits(0xBC00_3C00).values(), (1.0, -1.0));
    }

    #[test]
    fn states_parsed_and_refused() {
        assert_eq!(ActionState::parse(0), Ok(ActionState::Down));
        assert_eq!(ActionState::parse(1), Ok(ActionState::Up));
        assert_eq!(ActionState::parse(2), Ok(ActionState::Hold));
        assert_eq!(ActionState::parse(7), Err(UnknownActionState(7)));
    }

    #[test]
    fn keyboard_actions_are_the_engines() {
        assert_eq!(KeyboardAction::parse(1), Some(KeyboardAction::Down));
        assert_eq!(KeyboardAction::parse(2), Some(KeyboardAction::Up));
        assert_eq!(KeyboardAction::parse(3), Some(KeyboardAction::Hold));
        assert_eq!(KeyboardAction::parse(0), None);
    }
}
