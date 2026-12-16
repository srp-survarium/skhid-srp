//! `A9`: srp's message of an account's scope reticles (`reticle-choice.md`, "The build's
//! contract"). 0.26g's id A9 is the premium discount, which srp never makes (there is no premium
//! account); its transport class is "reliable, unique and ordered" (`transport.md` §4.1), so it is
//! taken in order with the inventory and the account. The patched client takes it at its
//! dispatcher before the jump table (`lobby_client::on_message_received` 0x274A39, patch
//! `reticle`), and keeps it for the process: the lobby's window and the match's drawing read it.
//!
//! It goes **before every inventory** (`89`): the inventory's arrival makes the lobby movie's
//! items (setup_inventory_data 0x288520), and the patch gives each scope item with lists its
//! `srp_reticle` member there from the table it holds.
//!
//! ```text
//! u8 n lists × {
//!     u16 dict id,
//!     u8 n patterns × { u8 len, name, u8 len, model },
//!     u8 n sizes × f32,
//!     u8 n colours × { u8 len, name, f32 r, f32 g, f32 b },
//! }
//! u16 n items × { u32 item id, u16 dict id, u8 pattern, u8 size, u8 colour, u8 brightness }
//! u16 n second sights × { u32 weapon item id, u32 sight item id }
//! ```
//!
//! The lists are those of every scope type with lists (a gun picked up in a match may hold a scope
//! the account lacks), each once; every item names one
//! of them and indexes it.

use super::super::reticles::{
    MAX_SCOPES, MODEL_LIMIT, NAME_LIMIT, Reticle, ReticleLists,
};
use super::{ServerId, ServerMessage, WireError, Writer, at_most};

pub use weapon_pickup::reticle::{Location, Mark};
use weapon_pickup::reticle::LIVE;

/// The lobby assigns the place and checks the four indices against the
/// same model lists it sent with the inventory. No account IDs in play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shared {
    pub place: weapon_pickup::Place,
    pub mark: Mark,
}

impl Shared {
    pub fn checked(place: usize, mark: Mark) -> Option<Self> {
        use super::super::reticles::{Numbers, Reticles};
        let place = weapon_pickup::Place::new(u8::try_from(place).ok()?)?;
        let [pattern, size, colour, brightness] = mark.numbers;
        Reticles::shared().of(mark.dict)?.reticle(Numbers { pattern, size, colour, brightness })?;
        Some(Self { place, mark })
    }

    pub fn message(self, seed: u32) -> ServerMessage {
        let mut body = vec![LIVE];
        body.extend_from_slice(&seed.to_le_bytes());
        body.push(self.place.get());
        body.extend_from_slice(&self.mark.encode());
        ServerMessage::from_parts(ServerId::ScopeReticles, body)
    }
}

/// The most items the client's table holds.
pub const MAX_ITEMS: usize = 128;

/// The kit keeps the main sight's item ID, but only the second sight's type.
/// Keep the exact second copy for the lobby and the local player's profile.
pub const MAX_SECOND_SIGHTS: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SecondSight {
    pub weapon: u32,
    pub sight: u32,
}

/// One scope item of the account and its reticle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopeReticle {
    pub item_id: u32,
    pub dict_id: u16,
    pub reticle: Reticle,
}

/// `A9` of `items`, with the lists of their dict ids (`lists`, each dict id once). Each item's
/// dict id must be one of `lists`, its reticle held by those lists.
pub fn scope_reticles(
    lists: &[(u16, &ReticleLists)],
    items: &[ScopeReticle],
    seconds: &[SecondSight],
) -> Result<ServerMessage, WireError> {
    at_most("scope reticle lists", lists.len(), MAX_SCOPES)?;
    at_most("scope reticle items", items.len(), MAX_ITEMS)?;
    at_most("second sights", seconds.len(), MAX_SECOND_SIGHTS)?;
    let mut writer = Writer::new();
    writer.u8(lists.len() as u8);
    for (index, &(dict_id, list)) in lists.iter().enumerate() {
        if lists[..index].iter().any(|&(earlier, _)| earlier == dict_id) {
            return Err(WireError::BadValue("a scope's reticle lists twice"));
        }
        writer.u16(dict_id);
        writer.u8(list.patterns().len() as u8);
        for pattern in list.patterns() {
            writer.str(pattern.name.as_str(), NAME_LIMIT);
            writer.str(pattern.model.as_str(), MODEL_LIMIT);
        }
        writer.u8(list.sizes().len() as u8);
        for size in list.sizes() {
            writer.f32(size.get());
        }
        writer.u8(list.colours().len() as u8);
        for colour in list.colours() {
            writer.str(colour.name.as_str(), NAME_LIMIT);
            for channel in colour.rgb {
                writer.f32(channel);
            }
        }
    }
    writer.u16(items.len() as u16);
    for item in items {
        let held = lists
            .iter()
            .find(|&&(dict_id, _)| dict_id == item.dict_id)
            .is_some_and(|&(_, list)| list.holds(item.reticle));
        if !held {
            return Err(WireError::BadValue(
                "a scope item's reticle not held by its lists in the message",
            ));
        }
        let numbers = item.reticle.numbers();
        writer
            .u32(item.item_id)
            .u16(item.dict_id)
            .u8(numbers.pattern)
            .u8(numbers.size)
            .u8(numbers.colour)
            .u8(numbers.brightness);
    }
    writer.u16(seconds.len() as u16);
    for (index, second) in seconds.iter().enumerate() {
        if second.weapon == 0
            || second.sight == 0
            || !items.iter().any(|item| item.item_id == second.sight)
            || seconds[..index].iter().any(|other| other.weapon == second.weapon)
        {
            return Err(WireError::BadValue("invalid second sight"));
        }
        writer.u32(second.weapon).u32(second.sight);
    }
    Ok(writer.done(ServerId::ScopeReticles))
}

#[cfg(test)]
mod tests {
    use super::super::super::reticles::fixtures::lists;
    use super::super::super::reticles::{Numbers, Reticle};
    use super::super::client_model::{Client, Decoded};
    use super::super::signed_in;
    use super::*;

    /// A scope item of the test data's dictionary (0.26g's Leupold, category 22).
    const SCOPE: u16 = 69;

    fn signed_in_client() -> Client {
        let mut client = Client::new();
        client.receive(&signed_in(0, false)).unwrap();
        client
    }

    #[test]
    fn the_message_goes_out_byte_for_byte_and_reads_back() {
        let list = lists(&["dot", "ncstar_cross"], &["red", "green"]);
        let chosen = list
            .reticle(Numbers { pattern: 1, size: 2, colour: 1, brightness: 9 })
            .unwrap();
        let items = [
            ScopeReticle { item_id: 7, dict_id: SCOPE, reticle: chosen },
            ScopeReticle { item_id: 9, dict_id: SCOPE, reticle: Reticle::DEFAULT },
        ];
        let seconds = [SecondSight { weapon: 33, sight: 9 }];
        let message = scope_reticles(&[(SCOPE, &list)], &items, &seconds).unwrap();
        assert_eq!(message.id_byte(), 0xA9);
        let body = message.body();
        assert_eq!(&body[..4], &[1, SCOPE as u8, 0, 2]);
        assert_eq!(body[4], 3);
        assert_eq!(&body[5..8], b"dot");
        assert_eq!(body[8] as usize, "weapons/reticles_069/dot".len());
        let tail = &body[body.len() - 2 - 2 * 10 - 10..];
        assert_eq!(tail[..2], [2, 0]);
        assert_eq!(tail[2..12], [7, 0, 0, 0, SCOPE as u8, 0, 1, 2, 1, 9]);
        assert_eq!(tail[12..22], [9, 0, 0, 0, SCOPE as u8, 0, 0, 0, 0, 6]);
        assert_eq!(tail[22..], [1, 0, 33, 0, 0, 0, 9, 0, 0, 0]);
        let Decoded::ScopeReticles { lists: read, items: read_items, seconds: read_seconds } =
            signed_in_client().receive(&message).unwrap()
        else {
            panic!("not A9");
        };
        assert_eq!(read_seconds, seconds);
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].patterns[1], ("ncstar_cross".into(), "weapons/reticles_069/ncstar_cross".into()));
        assert_eq!(read[0].sizes, vec![1.0, 0.75, 0.5, 0.35]);
        assert_eq!(read[0].colours[1], ("green".into(), [0.0, 1.0, 0.0]));
        assert_eq!(read_items[0], (7, SCOPE, chosen.numbers()));
        let empty = scope_reticles(&[], &[], &[]).unwrap();
        assert_eq!(empty.body(), &[0, 0, 0, 0, 0]);
        assert!(signed_in_client().receive(&empty).is_ok());
    }

    #[test]
    fn an_item_its_lists_do_not_hold_is_refused() {
        let long = lists(&["dot", "ncstar_cross"], &["red", "green"]);
        let short = lists(&["dot"], &["red"]);
        let chosen = long
            .reticle(Numbers { pattern: 1, size: 0, colour: 0, brightness: 6 })
            .unwrap();
        let item = ScopeReticle { item_id: 7, dict_id: SCOPE, reticle: chosen };
        assert!(scope_reticles(&[(SCOPE, &short)], &[item], &[]).is_err());
        assert!(scope_reticles(&[], &[item], &[]).is_err());
        assert!(scope_reticles(&[(SCOPE, &long), (SCOPE, &long)], &[], &[]).is_err());
        let second = SecondSight { weapon: 5, sight: 1 };
        assert!(scope_reticles(&[(SCOPE, &long)], &[], &[second]).is_err());
        assert!(scope_reticles(&[(SCOPE, &long)], &[item], &[second, second]).is_err());
        let many = vec![item; MAX_ITEMS + 1];
        assert!(scope_reticles(&[(SCOPE, &long)], &many, &[]).is_err());
    }
}
