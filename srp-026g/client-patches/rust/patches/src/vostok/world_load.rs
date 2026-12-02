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
        super::world_context::from_client(self.client, crate::freeze_tag::active(self.thread))
    }

    /// The hook's thread.
    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    /// A message the world carries (patch 277, `srp_validate::carried`),
    /// handed to its own handler as the dispatch hands it one that came
    /// (`network_client::on_match_packet_received` 0x27A300, its cases
    /// 0xE9, 0xEA, 0xEB/0xEC and 0xF3): a reader at its payload, the client.
    /// The handler reads it against the clock this sync's 0xE5 set, as a
    /// relay that came just before the world.
    pub fn feed(&self, message: srp_validate::carried::Message<'_>) {
        use srp_validate::carried::Kind;
        let mut room = raw::BufferReaderStorage::zeroed();
        let reader = room.handle();
        let payload = message.payload;
        // SAFETY: the reader is our room, alive for this call; it spans the
        // payload, alive for the hook (the world's own bytes), which the
        // handlers only read (cursor moves within begin..begin+size).
        unsafe {
            reader.set_begin(payload.as_ptr().cast_mut());
            reader.set_cursor(payload.as_ptr().cast_mut());
            reader.size().write(payload.len() as u32);
        }
        let id = u32::from(message.kind.id());
        // SAFETY: the client is the handler's, on its thread; each handler
        // reads its message's fixed payload, whose length and place byte the
        // parse checked as the dispatch's check does.
        unsafe {
            match message.kind {
                Kind::Input | Kind::PreciseInput => {
                    raw::engine_receive_player_input(Some(self.client), Some(reader), id)
                }
                Kind::ProfileInput => raw::engine_receive_profile_input(Some(reader), Some(self.client), id),
                Kind::Entered => raw::engine_player_entered_match(Some(reader), Some(self.client)),
                Kind::Left => raw::engine_player_left_match(Some(self.client), Some(reader)),
            }
        }
    }

    /// The world's own bytes end after `len` (its time and body): the
    /// packet's reader is made to end there, so the native load reads it to
    /// its end as it reads a world with nothing after it. The unpacked
    /// world's reader is the handler's own and goes with it.
    pub fn end_at_world(&self, len: usize) {
        let Source::Packet(reader) = self.source else { return };
        // SAFETY: at_raw checked cursor..begin+size inside the packet; the
        // new size is cursor + len, within it (len is at most the state's).
        unsafe {
            let begin = reader.begin() as usize;
            let cursor = reader.cursor() as usize;
            let size = cursor.saturating_sub(begin).saturating_add(len.min(self.state.len()));
            reader.size().write(size as u32);
        }
    }

    /// Ignore the world without touching simulation state. Tell only the
    /// server that this recipient needs a new generation. The server waits
    /// for an actual load receipt, never just the transport acknowledgement.
    pub fn discard(self) {
        if let Source::Packet(reader) = self.source {
            // SAFETY: at_raw already checked this reader's allocation bounds.
            unsafe {
                let end = (reader.begin() as usize).wrapping_add(read(reader.size()) as usize);
                reader.set_cursor(end as *mut u8);
            }
        }
        let connection = super::packet_recovery::Connection::of(self.client, self.thread);
        if let Some(connection) = &connection { connection.rejected_current(); }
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
