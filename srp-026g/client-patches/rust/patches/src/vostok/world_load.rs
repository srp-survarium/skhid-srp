//! A world the game is about to load (0xE8, patch 87): the 0xE8 handler
//! `network_client::process_dynamic_match_info` (0x27BFF0) loads it with
//! `game_world_core::deserialize` (0x2D0B70), which reads it with no check of
//! its own, at two sites (sites_026g.tsv):
//! - `world_load.unpacked` (before the load at 0x27C0D9): the world the
//!   handler unpacked into its frame's mutable buffer (EBP-24h); the
//!   packet's reader was read to its end already (0x27C0B7);
//! - `world_load.raw` (before the load at 0x27C111): the world the rest of
//!   the packet's reader (ESI).
//!
//! Either way the bytes are the world's time (u32), then its body, read
//! once here into a slice; the patch parses them (`world_frame`). A world
//! refused is never loaded: [`WorldLoad::discard`] requests a fresh world
//! without leaving the match. The site's exit `refused` is the handler's
//! epilogue (0x27C1E0), past the post-load steps (world_frame_check.md).

use super::context::Context;
use super::hook::Thread;
use super::world::{read, NetworkClient};
use crate::raw;

/// Where the world's bytes are, and so how discarding consumes them.
enum Source {
    /// In the handler's buffer; the packet was read to its end already.
    Unpacked,
    /// The rest of the packet's reader: read to its end on refusal, as the
    /// handler's stale-world path does (0x27C02E).
    Packet(raw::BufferReader),
}

/// The world at one of the two loads.
pub struct WorldLoad<'t> {
    client: raw::NetworkClient,
    state: &'t [u8],
    source: Source,
    thread: &'t Thread,
}

impl<'t> WorldLoad<'t> {
    /// At `world_load.unpacked`.
    pub fn at_unpacked(ctx: &'t Context<'_>) -> Option<WorldLoad<'t>> {
        use raw::site::world_load_unpacked as site;
        // SAFETY: the context is this site's: the network client and the
        // handler's frame, whose buffer holds the unpacked world (the 0xF000
        // bytes of its stack), alive while it runs on the game's thread.
        let (client, buffer) = unsafe { (site::client(ctx)?, site::frame(ctx)?.unpacked()) };
        // SAFETY: the buffer is alive for the hook, `size` bytes from its
        // begin (resize at 0x27C0A8 set it within its capacity).
        let state = unsafe { bytes(buffer.begin(), read(buffer.size()) as usize) };
        Some(WorldLoad { client, state, source: Source::Unpacked, thread: ctx.thread() })
    }

    /// At `world_load.raw`.
    pub fn at_raw(ctx: &'t Context<'_>) -> Option<WorldLoad<'t>> {
        use raw::site::world_load_raw as site;
        // SAFETY: the context is this site's: the network client and the
        // packet's reader, alive while the handler runs on the game's thread.
        let (client, reader) = unsafe { (site::client(ctx)?, site::reader(ctx)?) };
        // SAFETY: a live reader {begin, cursor, size}, for the hook.
        let (begin, cursor, size) = unsafe { (reader.begin() as usize, reader.cursor() as usize, read(reader.size())) };
        let end = begin.checked_add(size as usize)?;
        if cursor < begin || cursor > end {
            return None;
        }
        // SAFETY: begin..end are the packet's bytes, alive for the hook, and
        // cursor..end lies inside them.
        let state = unsafe { bytes(cursor as *const u8, end - cursor) };
        Some(WorldLoad { client, state, source: Source::Packet(reader), thread: ctx.thread() })
    }

    /// The world: its time (u32), then its body.
    pub fn state(&self) -> &'t [u8] {
        self.state
    }

    /// Whether the world came packed (unpacked before this load).
    pub fn packed(&self) -> bool {
        matches!(self.source, Source::Unpacked)
    }

    /// The handler's network client (its places' players).
    pub fn network_client(&self) -> NetworkClient<'t> {
        NetworkClient::of(self.client, self.thread)
    }

    /// Match parameters read from the live core's owned rule list.
    pub fn match_context(&self) -> Option<crate::world_check::Match> {
        super::world_context::from_client(self.client, crate::freeze_tag::active(self.thread),
            crate::free_for_all::ladder(self.thread).is_some())
    }

    /// The clip pairs this game's match registry has numbered (`pvp_match`
    /// +19238h, the ids' vector at `animations_registry` +E044h): what the
    /// world's clip ids index. `None` before its load's `actualize` (0x2EF280)
    /// numbered them.
    pub fn registered_clips(&self) -> Option<srp_validate::world::Clips> {
        // SAFETY: the handler's client on the game's thread, and its match.
        unsafe { clips_of(self.client.pvp_match()?) }
    }

    /// The hook's thread.
    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    /// The world's generation: the handler stored it at 0x27C040, before
    /// either site.
    pub fn generation(&self) -> u8 {
        // SAFETY: a plain byte of the handler's client, on its thread.
        unsafe { read(self.client.world_generation()) }
    }

    /// Which client this is (its address): a value to compare, never read
    /// through.
    pub fn client_key(&self) -> u32 {
        self.client.address()
    }

    /// The game the world goes to, as a carried replay is checked
    /// (`srp_validate::carried::Receiver`): no local player yet is a first
    /// world; else its own place (+1F1C44h, as the 0xEA handler reads it).
    pub fn receiver(&self) -> srp_validate::carried::Receiver {
        use srp_validate::carried::Receiver;
        if self.network_client().local_player().is_none() {
            return Receiver::FirstWorld;
        }
        // SAFETY: a plain byte of the handler's client, on its thread.
        let local = unsafe { read(self.client.local_index()) };
        Receiver::Playing { local }
    }

    /// A message the world carries (patch 278, `srp_validate::carried`),
    /// handed to its own handler as the dispatch hands it one that came
    /// (`network_client::on_match_packet_received` 0x27A300, its cases
    /// 0xE9, 0xEA, 0xEB/0xEC and 0xF3): a reader at its payload, the client.
    /// The handler reads it against the clock this sync's 0xE5 set, as a
    /// relay that came just before the world.
    pub fn feed(&self, message: srp_validate::carried::Message<'_>) {
        use srp_validate::carried::Kind;
        let mut room = raw::BufferReaderStorage::zeroed();
        let reader = room.handle();
        let begin = message.payload.as_ptr().cast_mut();
        // SAFETY: the reader is our room, alive for this call. It spans the
        // payload, alive for the hook (the world's own bytes), which the
        // handlers only read, the cursor within begin..begin+size.
        unsafe { reader.set_begin(begin) };
        // SAFETY: as above.
        unsafe { reader.set_cursor(begin) };
        // SAFETY: as above; a payload is at most 11 bytes.
        unsafe { reader.size().write_volatile(message.payload.len() as u32) };
        let id = u32::from(message.kind.id());
        // Each handler takes the handler's client, on its thread, and its
        // message's fixed payload, whose length and place byte the parse
        // checked as the dispatch's check does.
        match message.kind {
            Kind::Input | Kind::PreciseInput => {
                // SAFETY: as above (0xEB/0xEC, `receive_player_input`).
                unsafe { raw::engine_receive_player_input(Some(self.client), Some(reader), id) }
            }
            Kind::ProfileInput => {
                // SAFETY: as above (0xF3, `receive_profile_input`).
                unsafe { raw::engine_receive_profile_input(Some(reader), Some(self.client), id) }
            }
            Kind::Entered => {
                // SAFETY: as above (0xE9, `process_player_entered_match`).
                unsafe { raw::engine_player_entered_match(Some(reader), Some(self.client)) }
            }
            Kind::Left => {
                // SAFETY: as above (0xEA); never the game's own place and
                // never in a first world (the parse).
                unsafe { player_left_match(self.client, reader) }
            }
        }
    }

    /// The world's own bytes end after `len` (its time and body): the
    /// packet's reader is made to end there, so the native load reads it to
    /// its end as it reads a world with nothing after it. The unpacked
    /// world's reader is the handler's own and goes with it.
    pub fn end_at_world(&self, len: usize) {
        let Source::Packet(reader) = self.source else { return };
        // SAFETY: at_raw checked cursor..begin+size inside the packet.
        let (begin, cursor) = unsafe { (reader.begin() as usize, reader.cursor() as usize) };
        let size = cursor.saturating_sub(begin).saturating_add(len.min(self.state.len()));
        // SAFETY: the new size is cursor + len, within the packet (len is at
        // most the state's, which ends at begin+size).
        unsafe { reader.size().write_volatile(size as u32) };
    }

    /// Skip the world: not loaded, nothing told (the native handler's own
    /// path for a world of an older generation, 0x27C02E, reads the
    /// packet's reader to its end the same way).
    pub fn skip(self) {
        self.read_to_end();
    }

    /// Ignore the world without touching simulation state. Tell only the
    /// server that this recipient needs a new generation. The server waits
    /// for an actual load receipt, never just the transport acknowledgement.
    pub fn discard(self) {
        self.read_to_end();
        let connection = super::packet_recovery::Connection::of(self.client, self.thread);
        if let Some(connection) = &connection { connection.rejected_current(); }
    }

    fn read_to_end(&self) {
        if let Source::Packet(reader) = self.source {
            // SAFETY: at_raw already checked this reader's allocation bounds.
            unsafe {
                let end = (reader.begin() as usize).wrapping_add(read(reader.size()) as usize);
                reader.set_cursor(end as *mut u8);
            }
        }
    }
}

/// The clip pairs the registry of `of` has numbered ([`WorldLoad::registered_clips`]).
///
/// # Safety
/// `of` is a live match, on the game's thread.
unsafe fn clips_of(of: raw::PvpMatch) -> Option<srp_validate::world::Clips> {
    // SAFETY: the caller's: a match keeps its registry; the flag and the vector's two words are read as they are, no
    // entry followed.
    let (actualized, begin, end) = unsafe {
        let registry = of.animations()?;
        (read(registry.actualized()), read(registry.ids_begin()), read(registry.ids_end()))
    };
    let bytes = end.checked_sub(begin).filter(|_| actualized != 0)?;
    Some(srp_validate::world::Clips::registered(bytes as usize / 4))
}

/// The world a replay seeks to (`replay.key_frame`, in `game::replay_seek_to` 0x1EE2E0): the key frame it found, in the
/// reader it made of it on its stack, before its own reading moves there and the world is loaded (0x1EE377).
pub struct KeyFrame<'t> {
    of: raw::PvpMatch,
    state: &'t [u8],
    thread: &'t Thread,
}

impl<'t> KeyFrame<'t> {
    pub fn at(ctx: &'t Context<'_>) -> KeyFrame<'t> {
        use raw::site::replay_key_frame as site;
        // SAFETY: the site's ESI is the game, whose world has the replay's match; its stack has the reader, made just
        // before (0x1EE336..0x1EE343) with its cursor at its first byte, over bytes the replay keeps.
        unsafe {
            let game = site::game(ctx).expect("a replay's key frame: the game");
            let reader = site::frame(ctx).expect("a replay's key frame: its reader").reader();
            KeyFrame {
                of: game.world().pvp_match().expect("a replay's key frame: the replay's match"),
                state: bytes(reader.begin().cast_const(), read(reader.size()) as usize),
                thread: ctx.thread(),
            }
        }
    }

    /// The world: its time (u32), then its body.
    pub fn state(&self) -> &'t [u8] {
        self.state
    }

    /// As [`WorldLoad::match_context`], of the replay's match.
    pub fn match_context(&self) -> Option<crate::world_check::Match> {
        let arms_race = crate::free_for_all::ladder(self.thread).is_some();
        // SAFETY: the replay's match, on the game's thread.
        unsafe { super::world_context::from_core(self.of.core(), crate::freeze_tag::active(self.thread), arms_race) }
    }

    /// As [`WorldLoad::registered_clips`], of the replay's match.
    pub fn registered_clips(&self) -> Option<srp_validate::world::Clips> {
        // SAFETY: the replay's match, on the game's thread.
        unsafe { clips_of(self.of) }
    }
}

/// An 0xE5 the game is about to test (`set_time.generation`, in
/// `process_set_time_request` 0x27B570 before its generation test).
pub struct SetTime {
    /// Its client's address (a value to compare).
    pub client: u32,
    /// The 0xE5's generation.
    pub generation: u8,
    /// The generation of the newest world the game took (+1F1C68h): 0xFF
    /// from its match's start (0x27AE9A) to its first.
    pub loaded: u8,
}

impl SetTime {
    pub fn at(ctx: &Context<'_>) -> Option<SetTime> {
        use raw::site::set_time_generation as site;
        // SAFETY: the site's EBX is the network client, DL the generation,
        // on the game's thread for the hook.
        let (client, generation) = unsafe { (site::client(ctx)?, site::generation(ctx) as u8) };
        // SAFETY: a plain byte of that client.
        let loaded = unsafe { read(client.world_generation()) };
        Some(SetTime { client: client.address(), generation, loaded })
    }
}

/// The `len` bytes at `at`; none for a null pointer.
///
/// # Safety
/// `len` bytes from `at` are readable and not written for the hook.
unsafe fn bytes<'t>(at: *const u8, len: usize) -> &'t [u8] {
    if at.is_null() {
        return &[];
    }
    unsafe { core::slice::from_raw_parts(at, len) }
}

/// `network_client::process_player_left_match` 0x27C690 (0xEA): ESI the
/// client, the reader on the stack, which it pops, by its `ret 4` or by one
/// of the tail jumps it leaves through (to register_message_in_stats
/// 0x27C1F0, and to close_current_match through the client's vtable +58h for
/// a leave of the game's own place). Called by hand: the engine library
/// takes no function that leaves by a jump it cannot follow (client_patch.md
/// section 0.5).
///
/// # Safety
/// The game's thread; `client` the live network client, `reader` a reader
/// of a checked 0xEA payload, both alive for the call.
unsafe fn player_left_match(client: raw::NetworkClient, reader: raw::BufferReader) {
    // SAFETY: as the function says; ESI (no operand on i686) is kept by
    // hand, the game's function keeps EBX, EDI and EBP and pops its argument.
    unsafe {
        core::arch::asm!(
            "push esi",
            "mov esi, {client}",
            "push {reader}",
            "call {function}",
            "pop esi",
            client = in(reg) client.address(),
            reader = in(reg) reader.address(),
            function = in(reg) raw::image::PROCESS_PLAYER_LEFT_MATCH,
            clobber_abi("C"),
        );
    }
}
