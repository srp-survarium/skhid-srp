//! The names players give their equipment and loadouts
//! (`docs/notes/item-names.md`): srp's own wire to its changed lobby movie,
//! ranking rows (`91`) at reserved places, as the faces and presets are
//! (`faces.rs`, `presets.rs`).
//!
//! A page is one `91`: a header row at the page's place, then a row a name,
//! `{name: the custom name, place: what it names}`. The movie routes a `91`
//! by its first row's place alone, so the rows after it may carry any place.
//! Every name is one row whole (up to `limits::NAME` bytes, the rule of a
//! kit's name). A list longer than a page goes on more pages; the movie
//! takes the list at its last.
//!
//! - [`OWN_NAMES`], header `N1;<kind>;<page>;<pages>`: the asker's own
//!   names, all of them ([`OwnNames`]: why they come).
//! - [`VIEWED_NAMES`], header `N2;<page>;<pages>`: the names of the weapons
//!   in the kits the next `93` shows (sent right before it). The `93` names
//!   no item ids (`results.md`), so each row's place is the kit's index in
//!   the `93` and the slot ([`viewed_place`]).
//! - [`LOADOUT_NAMES`], header `N3;<kind>;<page>;<pages>`: the asker's
//!   loadouts' names, each row's place the loadout (1 to 5); a loadout
//!   without a row is "Loadout N" ([`OwnNames`] as the items').

use super::push::{Ranked, elo_rows};
use super::{ServerMessage, WireError};

/// The place of the asker's own names' header.
pub const OWN_NAMES: u32 = 2_094_000_000;
/// The place of the header of the names of the kits the next `93` shows.
pub const VIEWED_NAMES: u32 = OWN_NAMES + 1;
/// The place of the header of the asker's loadouts' names.
pub const LOADOUT_NAMES: u32 = OWN_NAMES + 2;
/// The first field of [`OWN_NAMES`]'s header.
pub const OWN_VERSION: &str = "N1";
/// The first field of [`VIEWED_NAMES`]'s header.
pub const VIEWED_VERSION: &str = "N2";
/// The first field of [`LOADOUT_NAMES`]'s header.
pub const LOADOUT_VERSION: &str = "N3";
/// The place of a name of [`VIEWED_NAMES`]: the kit's index in the `93`
/// (0 the first) and the slot of the weapon in it.
pub fn viewed_place(kit: usize, slot: usize) -> u32 {
    (kit as u32) << 8 | slot as u32
}

/// The names a page holds: a `91` holds 255 rows, the header one.
pub const NAMES_A_PAGE: usize = u8::MAX as usize - 1;

/// Why the asker's names come; the movie shows them with its renames not
/// yet answered laid over them (`lobby-prediction.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnNames {
    /// After a lobby sign-in: no rename sent before it will be answered.
    Reset,
    /// The answer to one rename (`46 0C` of its items, `46 0D` of its
    /// loadouts), done or refused.
    Answer,
    /// The names changed otherwise (an item named went).
    Push,
}

impl OwnNames {
    fn digit(self) -> u8 {
        match self {
            OwnNames::Reset => 0,
            OwnNames::Answer => 1,
            OwnNames::Push => 2,
        }
    }
}

/// The pages of `names` (item id, name), each its header from `header(page,
/// pages)`; one page for none.
fn pages(
    place: u32,
    names: &[(u32, &str)],
    header: impl Fn(usize, usize) -> String,
) -> Result<Vec<ServerMessage>, WireError> {
    let chunks: Vec<&[(u32, &str)]> = if names.is_empty() {
        vec![&[]]
    } else {
        names.chunks(NAMES_A_PAGE).collect()
    };
    let count = chunks.len();
    chunks
        .iter()
        .enumerate()
        .map(|(page, chunk)| {
            let head = Ranked { name: header(page, count), rating: 0, rating_before: 0 };
            let rows: Vec<Ranked> = chunk
                .iter()
                .map(|&(_, name)| Ranked { name: name.to_owned(), rating: 0, rating_before: 0 })
                .collect();
            let placed: Vec<(u32, &Ranked)> = std::iter::once((place, &head))
                .chain(chunk.iter().zip(&rows).map(|(&(id, _), row)| (id, row)))
                .collect();
            elo_rows(&placed)
        })
        .collect()
}

/// The asker's own names, all of them, at [`OWN_NAMES`].
pub fn own_names(kind: OwnNames, names: &[(u32, &str)]) -> Result<Vec<ServerMessage>, WireError> {
    pages(OWN_NAMES, names, |page, count| {
        format!("{OWN_VERSION};{};{page};{count}", kind.digit())
    })
}

/// The names of the weapons in the kits the next `93` shows, at
/// [`VIEWED_NAMES`], each by [`viewed_place`].
pub fn viewed_names(names: &[(u32, &str)]) -> Result<Vec<ServerMessage>, WireError> {
    pages(VIEWED_NAMES, names, |page, count| format!("{VIEWED_VERSION};{page};{count}"))
}

/// The asker's loadouts' names at [`LOADOUT_NAMES`], each by its loadout's number; one page.
pub fn loadout_names(kind: OwnNames, names: &[(u32, &str)]) -> Result<Vec<ServerMessage>, WireError> {
    pages(LOADOUT_NAMES, names, |page, count| {
        format!("{LOADOUT_VERSION};{};{page};{count}", kind.digit())
    })
}
