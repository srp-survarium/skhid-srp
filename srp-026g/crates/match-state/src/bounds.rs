//! The bounds every part shares. Each table's own bound stands with the table, beside where it
//! comes from.

/// The player slots of a game's history item (its constructor 0x324510): a match has at most
/// this many places.
pub const PLACES: usize = 20;

/// The kits of a profile (`game_world_core_client::serialize` 0x3218E0 holds both kit bytes
/// below 3).
pub const KITS: usize = 3;

/// The slots of an inventory (`inventory::deserialize`'s loop count 0x17, 0x2FE7A9).
pub const SLOTS: usize = 23;

/// The worlds a game keeps: one for each 50 ms tick of the last second (exe patch 353's 21,
/// `client-patches/README.md` "A second of kept worlds"; the stock game kept 11).
pub const KEPT: usize = 21;

/// The bytes of a world on the wire at most (`world_frame::MAX_BODY`): what bounds every list
/// the format gives no count's limit for.
pub const MAX_BODY: usize = world_frame::MAX_BODY;
