//! The two numbers of an uploaded world: the CRC of its bytes, which a game reports of its world of a tick today
//! (`snapshot::crc`), and the number over the world's rows (`match_state::told`), which a game that keeps its world as
//! rows takes without writing the bytes. The server has the bytes alone, so it reads them into rows as such a game
//! does and takes the same number with the same code.
//!
//! Nothing compares the second one yet: the games report the first until every part of a world is rows in them, and
//! then every use of `snapshot::crc` of an upload becomes [`Numbers::rows`] at once (docs/PLAN-RUST-ENGINE.md, "The
//! hash of a world is to be taken over its rows").

use match_state::World;
use srp_validate::world;
use survarium::v026g::match_msgs::snapshot;

use super::world_validation::{self, Roster};

/// A world's numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Numbers {
    /// The CRC of the bytes.
    pub bytes: u32,
    /// The number over the rows; `None` for bytes that are no world of the match (the upload's check refuses those).
    pub rows: Option<u32>,
}

/// A world nothing was written to, where it is to lie: it is half a megabyte, never built elsewhere and moved.
fn empty_world() -> Box<World> {
    let mut room = Box::<World>::new_uninit();
    World::place(&mut room);
    // SAFETY: `World::place` wrote every field of it.
    unsafe { room.assume_init() }
}

/// The numbers of `body`, an upload of the match `roster` is of. The rows are read with the first of the match's
/// contexts the bytes are a world of, as the upload's check reads them ([`world_validation::check_kept`]).
pub fn numbers(body: &[u8], time: u32, places: usize, roster: Roster) -> Numbers {
    let rows = world_validation::with_contexts(time, places, roster, |contexts| {
        let context = contexts.iter().find(|context| world::validate(body, context).is_ok())?;
        let frame = world::frame(body, context.places).ok()?;
        let mut rows = empty_world();
        match_state::decode(&frame, context, &mut rows).ok()?;
        Some(rows.number())
    });
    Numbers { bytes: snapshot::crc(body), rows }
}
