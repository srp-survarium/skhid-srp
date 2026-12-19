//! Patch 421's views (frame_split.rs, frame_warp/split.rs;
//! docs/notes/frame-warp.md, "Click split"): its site written at the
//! process's start; the frame's own input at game_world::tick (0x1F7903) read
//! once into a [`split::Frame`]; the cut's pieces made through the game's own
//! change_local_input and snap_inputs.

use core::sync::atomic::{AtomicBool, Ordering};

use super::raw_mouse::{Button, Buttons};
use super::types::GameTime;
use super::world::{Playback, playback_of, read};
use super::{ActionMask, Context, InstallRefused, Thread};
use crate::frame_warp::half::Half;
use crate::frame_warp::look::{Look, Turn};
use crate::frame_warp::split::{self, GameClock, Piece};
use crate::mouse_stream::Mark;
use crate::raw;

static STARTED: AtomicBool = AtomicBool::new(false);

/// Why [`start`] wrote nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartRefused {
    NotTheStart,
    Site(InstallRefused),
}

/// Whether `ctx` is memory.arenas_ready at the process's start, where only
/// the main thread runs the game's code.
pub fn at_start(ctx: &Context<'_>) -> bool {
    super::memory_profile::at_start(ctx)
}

/// Writes patch 421's site (`frame_split.input`, installed on demand), at
/// memory.arenas_ready's start alone, once: no match runs yet, so no thread
/// runs game_world::tick while it is written. Not called, the exe keeps the
/// game's bytes there.
pub fn start(ctx: &Context<'_>) -> Result<(), StartRefused> {
    if !at_start(ctx) || STARTED.swap(true, Ordering::AcqRel) {
        return Err(StartRefused::NotTheStart);
    }
    let sites = super::frame_split_on_demand();
    // SAFETY: checked above: inside allocate_region at the start, the main
    // thread alone runs the game's code until the jump is written.
    let unlocked = unsafe { super::hook::unlock_on_demand(ctx.thread(), &sites) }.map_err(StartRefused::Site)?;
    unlocked.write();
    Ok(())
}

/// The game's fire action (the action table's 26h: the input's bit 20h).
const FIRE: u32 = 0x26;

/// The binder's kind of the game keys, as the player's handler asks
/// (on_mouse_key_action 0x23FF78: EDI 1).
const GAME_KEYS: u32 = 1;

/// A mouse button's key code (the input world's 151h + its number, 0x3B9981).
const FIRST_BUTTON: u32 = 0x151;

/// game_world::tick about to make the frame's own input (`frame_split.input`):
/// input_changed said it changes, the local player alive, the game's first own
/// time reached; EDI the record the game is about to give change_local_input.
pub struct OwnInput<'t> {
    record: raw::PlayerInputRecord,
    now: GameTime,
    game: raw::Game,
    world: raw::GameWorld,
    thread: &'t Thread,
}

/// What the cut needs that only the game holds: read once, at the site.
pub struct Held {
    pub frame: split::Frame,
    /// The world's match and its core: change_local_input's and snap_inputs'.
    pvp_match: raw::PvpMatch,
    core: raw::CoreWorld,
    /// The record's place word, copied into each piece's.
    place: u32,
}

impl<'t> OwnInput<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<OwnInput<'t>> {
        use raw::site::frame_split_input as site;
        // SAFETY: the context is this site's: EBX game_world::tick's world
        // (the game's static one), EDI its own input record on the tick's
        // stack (lea edi,[esp+20h], 0x1F78EE; 0x248F00 keeps EDI), EBP the
        // tick's frame, its second argument the frame's time.
        let (world, record, now) = unsafe { (site::world(ctx)?, site::record(ctx)?, read(site::frame(ctx)?.now())) };
        // SAFETY: the world's game (+9Ch), the static game object.
        let game = unsafe { world.game() }?;
        Some(OwnInput { record, now: GameTime(now), game, world, thread: ctx.thread() })
    }

    /// The frame's keys and those last sent: a press is their rise of FIRE
    /// (`split::rises`), asked before anything else is read.
    pub fn keys(&self) -> (ActionMask, ActionMask) {
        // SAFETY: the tick's own record (its keys written at 0x1F78FA) and the
        // local player's handler (+F470h, the one input_changed was given at
        // 0x1F7872; its last sent keys this thread's tick writes, 0x1F7944).
        let (keys, sent) = unsafe {
            let sent = self
                .handler()
                .map_or(ActionMask::NONE, |handler| ActionMask::from_bits(read(handler.last_actions())));
            (ActionMask::from_bits(read(self.record.actions())), sent)
        };
        (keys, sent)
    }

    /// The local player's input handler, the frame's input's.
    fn handler(&self) -> Option<raw::PlayerInputHandler> {
        // SAFETY: the game's network client (+53ACh, made with the game), its
        // local player (+4, alive: the tick took a reference at 0x1F7838 and
        // checked it alive at 0x1F7883), the player's handler (+F470h).
        unsafe { self.game.network_client()?.local_player()?.camera_handler() }
    }

    /// The frame as the cut takes it; `from` and `to` the stream's marks this
    /// frame's poll handed the game between. None in a replay, or with a part
    /// of it the game does not hold (no match, no player's look).
    pub fn held(&self, from: Mark, to: Mark) -> Option<Held> {
        let (keys, sent) = self.keys();
        // SAFETY: as in `handler`; a replay's client is a replay_network_client
        // (its vtable), which makes no own input.
        let client = unsafe { self.game.network_client() }?;
        if playback_of(client) != Playback::Match {
            return None;
        }
        // SAFETY: the world's match (+4D4Ch, a counted reference the world
        // holds while it ticks it: game_world::tick checked it at 0x1F789D)
        // and its core inside it (+1F8h); the client's and the game's fields,
        // all written on this thread (the network client's tick and game::tick
        // run here).
        let (pvp_match, player, first_own, before) = unsafe {
            (self.world.pvp_match()?, client.local_player()?, read(client.own_input_from()), read(self.game.time()))
        };
        let core = unsafe { pvp_match.core() };
        // SAFETY: the core's own words, written by its moves and loads on this thread.
        let (origin, resync, local) = unsafe { (read(core.tick_ms()), read(core.resync()), read(core.local_place())) };
        let newest = self.newest_keys(core, local);
        let handler = self.handler()?;
        // SAFETY: the local player's look as its step to the frame before
        // left it (the step has returned; this thread's), its held item
        // (+128h) alive while it is held; the handler's fov factor (+94h) as
        // the poll read it (update_camera writes it later in this tick).
        let (yaw, pitch, item, fov_factor, mode) = unsafe {
            (read(player.yaw()), read(player.look_pitch()), player.held_item()?, read(handler.fov_factor()), read(handler.mode()))
        };
        let climb = super::frame_warp::climb_of(item)?;
        // SAFETY: the tick's own record: its turn (0x1F78F6) and place word (0x1F78F2, 0x1EE80C).
        let (turn, place) = unsafe { (read(self.record.turn()), read(self.record.place())) };
        let frame = split::Frame {
            now: self.now,
            before: GameTime(before),
            origin: GameTime(origin),
            resync: GameTime(resync),
            first_own: GameTime(first_own),
            turn: turn_of(turn),
            keys,
            sent,
            newest,
            look: Look { yaw, pitch, climb },
            factors: super::frame_warp::factors_of(self.thread, fov_factor, mode, pitch),
            clock: self.clock(),
            from,
            to,
        };
        Some(Held { frame, pvp_match, core, place })
    }

    /// The keys of the newest node of the local place's player-input list:
    /// the one change_input compares FIRE with (0x1FB240); none for an empty
    /// list or no local place.
    fn newest_keys(&self, core: raw::CoreWorld, local: u8) -> Option<ActionMask> {
        if u32::from(local) >= PLACES {
            return None;
        }
        // SAFETY: the core's vector of the places' lists (+2FCCh, 20 of 480h,
        // made with the core), the local place's list and its newest node
        // (+8, a node of its pool, linked while the list holds it), its keys.
        unsafe {
            let list = core.player_inputs()?.at(usize::from(local));
            Some(ActionMask::from_bits(read(list.newest()?.actions())))
        }
    }

    /// The game's clock as the frame read it (game+52D8h), and the counter's
    /// frequency it divides by.
    fn clock(&self) -> GameClock {
        // SAFETY: the game's clock inside the game; this thread's game::tick
        // reads it, and its network handlers (0xE5, 0xE7) set it, here.
        let timer = unsafe { self.game.floating_timer() };
        let wide = |low: *mut u32, high: *mut u32| {
            // SAFETY: two words of the clock, as above.
            unsafe { u64::from(read(low)) | u64::from(read(high)) << 32 }
        };
        // SAFETY: as above.
        let (rate, extra) = unsafe { (read(timer.rate()), read(timer.extra())) };
        // SAFETY: as above, each pair of words a u64.
        unsafe {
            GameClock {
                base: wide(timer.base_low(), timer.base_high()),
                start: wide(timer.start_low(), timer.start_high()),
                end: wide(timer.end_low(), timer.end_high()),
                held: wide(timer.held_low(), timer.held_high()),
                rate,
                extra,
                frequency: super::clock::frequency(self.thread),
            }
        }
    }

    /// The mouse buttons the game's binder gives the fire action (the game
    /// keys' kind, as the player's handler asks; a toggle's binding is not a
    /// press of it).
    pub fn fire_buttons(&self) -> Buttons {
        // SAFETY: the game's key binder (+5344h), made with the game.
        let Some(binder) = (unsafe { self.game.binder() }) else { return Buttons::NONE };
        let mut fire = Buttons::NONE;
        for button in Button::ALL {
            let mut toggle = 0;
            // SAFETY: the game's live binder on its thread; a key code the input
            // world gives the handlers (get_binded_action compares it, 0x207D50).
            let action =
                unsafe { raw::engine_binded_action(Some(binder), GAME_KEYS, FIRST_BUTTON + button.index() as u32, &mut toggle) };
            if action == FIRE && toggle == 0 {
                fire = fire.after(Buttons::only(button), Buttons::NONE);
            }
        }
        fire
    }

    /// The game's own input at the frame's time carries `turn` (written into
    /// its record before the tick gives it to change_local_input).
    pub fn set_turn(&self, turn: Turn) {
        // SAFETY: the tick's own record, on its stack until the call at 0x1F7923.
        unsafe { self.record.turn().write_volatile(rotation(turn)) };
    }
}

/// The places of a match (20; 20 is none).
const PLACES: u32 = 20;

impl Held {
    /// `piece`, an own input before the frame's time, as game_world::tick
    /// makes its own (change_local_input, a record of the game's layout with
    /// the place's word of the frame's), then the snap a frame of its own at
    /// that time would make (snap_inputs, as move calls it).
    pub fn make(&self, piece: Piece) {
        let mut room = raw::PlayerInputRecordStorage::zeroed();
        let record = room.handle();
        // SAFETY: our own record, its four words.
        unsafe {
            record.turn().write(rotation(piece.turn));
            record.actions().write(piece.keys.bits());
            record.time().write(piece.at.0);
            record.place().write(self.place);
        }
        let mut out = 0u32;
        // SAFETY: change_local_input (0x1EEDE0) as game_world::tick calls it
        // (0x1F7923), on its thread inside that tick: our record and out word
        // (change_input writes the input's time there), the world's match
        // (+4D4Ch, alive while the world ticks it), from network 0, precise 0.
        unsafe { raw::engine_change_local_input(Some(record), &mut out, Some(self.pvp_match), 0, 0) };
        // SAFETY: snap_inputs (0x2D2E10) as move calls it (0x2D2E78): the
        // match's core, a time of the frame at or after its own inputs'.
        unsafe { raw::engine_snap_inputs(Some(self.core), piece.at.0) };
    }
}

/// A turn as an input's word: the yaw's half low, the pitch's high.
fn rotation(turn: Turn) -> u32 {
    u32::from(turn.yaw.to_bits()) | u32::from(turn.pitch.to_bits()) << 16
}

fn turn_of(rotation: u32) -> Turn {
    Turn { yaw: Half::from_bits(rotation as u16), pitch: Half::from_bits((rotation >> 16) as u16) }
}
