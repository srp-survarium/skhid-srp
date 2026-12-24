//! The sync log's reads (patch 210, `sync_log`; SKHID_SYNC_LOG): what an input's apply, an
//! animation tick and a world load are given, read once at their sites into plain values. Nothing
//! here writes the game's memory.
use super::player_input::Applied;
use super::types::GameTime;
use super::world::{Player, read};
use super::Context;
use crate::raw;

/// A return address in the exe: where a call came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Return(pub u32);

/// Who called apply_new_input: player::set_input (its only call in the exe), with where
/// set_input itself returns to; or a call from elsewhere (a patch).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputCaller {
    SetInput(Return),
    Other(Return),
}

/// What a player's animations go on for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TickCaller {
    /// A step of the world.
    Step,
    /// An input applied at its own time.
    Input,
}

/// Who loaded a world (game_world_core::deserialize's caller).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadKind {
    /// game_world_core::move for an input of a past tick (0x2D2FF0).
    Rollback,
    /// game_world_core::move: the newest state again before a frame's step (0x2D357A).
    Frame,
    /// The server's world (0xE8, 0x2D0B70's call 0x2D0FB9): a join or a resync.
    Server,
    /// load_history_state (0x325270; 0x325291, 0x325300): on_hash_mismatch's debug compare and
    /// dump_game_state only.
    History,
    Other(Return),
}

impl LoadKind {
    pub fn parse(at: u32) -> LoadKind {
        match at {
            raw::image::ROLLBACK_LOADED => LoadKind::Rollback,
            raw::image::FRAME_LOADED => LoadKind::Frame,
            raw::image::SERVER_WORLD_LOADED => LoadKind::Server,
            raw::image::HISTORY_LOADED | raw::image::HISTORY_LOADED_AGAIN => LoadKind::History,
            other => LoadKind::Other(Return(other)),
        }
    }
}

/// The world core's newest simulation time played once (`maximum_time`): a time at or before it
/// is played again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Newest(pub u32);

/// An input as it comes to a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Input {
    pub place: u8,
    /// The input's time.
    pub time: u32,
    /// The player's last tick time (+324h).
    pub previous: u32,
    pub caller: InputCaller,
    pub newest: Option<Newest>,
}

impl InputCaller {
    /// # Safety
    /// `told` is the arguments of apply_new_input as it begins.
    pub(super) unsafe fn of(told: raw::InputEntryFrame) -> InputCaller {
        // SAFETY: the caller's; when player::set_input called it, its saved ESI and its return are above.
        unsafe {
            match read(told.return_address()) {
                raw::image::SET_INPUT_APPLIED => InputCaller::SetInput(Return(read(told.set_input_return()))),
                other => InputCaller::Other(Return(other)),
            }
        }
    }
}

impl Input {
    pub fn of(input: &Applied<'_>) -> Input {
        let Player { this: player, .. } = input.player;
        // SAFETY: a live player, whose core lives as long as it. Only reads.
        unsafe {
            Input {
                place: read(player.place()),
                time: input.now.0,
                previous: read(player.time()),
                caller: input.caller,
                newest: player.world_core().map(|core| Newest(read(core.maximum_time()))),
            }
        }
    }
}

/// A player's animations going on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tick {
    pub place: u8,
    pub time: u32,
    pub previous: u32,
    pub caller: TickCaller,
    pub newest: Option<Newest>,
}

impl Tick {
    pub fn of(player: &Player<'_>, previous: GameTime, now: GameTime, caller: TickCaller) -> Tick {
        // SAFETY: a live player's core lives as long as the player. Only reads.
        let newest = unsafe { player.this.world_core().map(|core| Newest(read(core.maximum_time()))) };
        Tick { place: player.place(), time: now.0, previous: previous.0, caller, newest }
    }
}

/// game_world_core::deserialize's entry (`sync.world_load`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Load {
    pub kind: LoadKind,
    /// The loaded state's time.
    pub time: u32,
}

impl Load {
    pub fn at(ctx: &Context<'_>) -> Option<Load> {
        use raw::site::sync_world_load as site;
        // SAFETY: deserialize's entry: the stack its return address and the history item it is
        // about to load, alive for the call. Only reads.
        unsafe {
            let frame = site::frame(ctx)?;
            let item = frame.item()?;
            Some(Load { kind: LoadKind::parse(read(frame.return_address())), time: read(item.time()) })
        }
    }
}

/// update_minimap_players at its test of an enemy (`minimap.enemy_spotted`): the enemy's place
/// and his spotted time (+348h), which the native test lists him by while above 0.
pub fn minimap_test(ctx: &Context<'_>) -> Option<(u8, u32)> {
    // SAFETY: the site's EAX, the minimap's live player (inserted and alive). Only reads.
    unsafe {
        let player = raw::site::minimap_enemy_spotted::player(ctx)?;
        Some((read(player.place()), read(player.spotted_time())))
    }
}

/// update_minimap_players listing a player (`sync.minimap_listed`, 0x23951B): his place.
pub fn minimap_listed(ctx: &Context<'_>) -> Option<u8> {
    // SAFETY: the site's EAX, the player the minimap lists, alive for the loop. Only reads.
    unsafe { Some(read(raw::site::sync_minimap_listed::player(ctx)?.place())) }
}

/// What the map log needs of a frame (after the simulation's move): the world's time, the
/// viewer (the local player) and each place's feet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapView {
    pub time: u32,
    pub viewer: srp_validate::Place,
    pub feet: [Option<[f32; 3]>; srp_validate::MAX_PLAYERS],
}

impl MapView {
    pub fn of(world: &super::world::GameWorld<'_>) -> Option<MapView> {
        // SAFETY: the live game world of the hook, its match core, its network client's local
        // player and each place's current player, alive on the game's thread. Only reads.
        unsafe {
            let core = world.this.pvp_match()?.core();
            let local = world.this.game()?.network_client()?.local_player()?;
            let viewer = srp_validate::Place::new(read(local.place()))?;
            let mut feet = [None; srp_validate::MAX_PLAYERS];
            for (place, slot) in srp_validate::Place::all().zip(feet.iter_mut()) {
                if let Some(player) = super::freeze::player_at(core, place)
                    && read(player.inserted()) != 0
                {
                    *slot = Some(super::world::floats::<3>(player.feet()));
                }
            }
            Some(MapView { time: read(core.time()), viewer, feet })
        }
    }
}
