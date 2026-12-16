//! Where patch `reticle`'s table meets the game (`docs/notes/reticle-choice.md`, "The build's
//! contract"):
//!
//! - [`LobbyMessage`]: a lobby message at `lobby_client.dispatch` (on_message_received 0x274A39,
//!   past the messaging ids, before the jump table): its id and its body. srp's `A9` (0.26g's
//!   premium discount, which srp never sends) is taken there and never reaches the table, which
//!   would read it as the discount;
//! - [`InventoryItemObject`]: an inventory item's AS3 object in setup_inventory_data, at
//!   `lobby_menu.inventory_item` (0x28867F, after the item-to-Flash function filled it, before it
//!   is put into the items' array): its item, and [`InventoryItemObject::give_reticle`], the
//!   object's member `srp_reticle`.

use core::ffi::CStr;

use super::context::Context;
use super::hook::Thread;
use super::parse::Reader;
use super::ui::{self, GFX_ARRAY, GFX_OBJECT, set_element, set_value_member, string_value, set_uint_member};
use crate::raw;

/// A lobby message at `lobby_client.dispatch`, read once.
pub struct LobbyMessage<'t> {
    id: u8,
    reader: raw::BufferReader,
    _thread: &'t Thread,
}

impl<'t> LobbyMessage<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<LobbyMessage<'t>> {
        use raw::site::lobby_client_dispatch as site;
        // SAFETY: the context is this site's: DL the id (EDX the argument's dword), the
        // function's frame (EBP) with the message's reader at +0Ch, alive while the dispatcher
        // runs on the game's thread.
        let (id, reader) = unsafe { (site::id(ctx) as u8, site::frame(ctx)?.reader()?) };
        Some(LobbyMessage { id, reader, _thread: ctx.thread() })
    }

    pub fn id(&self) -> u8 {
        self.id
    }

    /// The message's body: the bytes from the reader's cursor to its end.
    pub fn body(&self) -> Reader<'t> {
        // SAFETY: the live reader, its message alive while the dispatcher runs.
        unsafe { super::options::unread(self.reader) }
    }
}

/// What a scope item's `srp_reticle` member holds: `{pattern, size, colour, brightness,
/// patterns: [name], sizes: n, colours: [name]}` (AS3 uints and Strings).
pub struct ReticleMember<'a> {
    pub pattern: u32,
    pub size: u32,
    pub colour: u32,
    pub brightness: u32,
    pub patterns: &'a [&'a CStr],
    pub sizes: u32,
    pub colours: &'a [&'a CStr],
}

/// An inventory item's AS3 object at `lobby_menu.inventory_item`.
pub struct InventoryItemObject<'t> {
    item: raw::ItemRecord,
    menu: raw::LobbyMenu,
    frame: raw::SetupInventoryFrame,
    _thread: &'t Thread,
}

impl<'t> InventoryItemObject<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<InventoryItemObject<'t>> {
        use raw::site::lobby_menu_inventory_item as site;
        // SAFETY: the context is this site's: the item record (EDI), the lobby menu (EBX) and
        // setup_inventory_data's frame (EBP), alive while it runs on the lobby's thread.
        let (item, menu, frame) = unsafe { (site::item(ctx)?, site::menu(ctx)?, site::frame(ctx)?) };
        Some(InventoryItemObject { item, menu, frame, _thread: ctx.thread() })
    }

    /// The item's id.
    pub fn item_id(&self) -> u32 {
        // SAFETY: the live item record.
        unsafe { *self.item.id() }
    }

    /// The item's dict id.
    pub fn dict(&self) -> u16 {
        // SAFETY: the live item record.
        unsafe { *self.item.dict() }
    }

    /// A weapon's exact second sight, before the packed kit loses the item ID.
    pub fn give_second_sight(&self, sight: u32) -> bool {
        // SAFETY: the live frame's item object, as in give_reticle.
        unsafe { set_uint_member(self.frame.object(), c"srp_second_item", sight) }
    }

    /// The object's member `srp_reticle` is a new AS3 object of `member`'s values, made with the
    /// lobby movie (its arrays too), each released after it is set (the item's object holds it
    /// then). Whether it was set: not when the object is no AS3 one or the movie made nothing.
    pub fn give_reticle(&self, member: &ReticleMember<'_>) -> bool {
        // SAFETY: the menu is live on the lobby's thread; its movie holder and movie live as long.
        let Some(movie) = (unsafe { ui::movie_of(self.menu.movie()) }) else { return false };
        // SAFETY: the frame's own item object, alive until the function releases it (0x2886B0).
        let target = unsafe { self.frame.object() };
        let Some(mut object) = movie.make(GFX_OBJECT) else { return false };
        if !member.fill(&movie, object.value()) {
            return false;
        }
        // SAFETY: target and the new object belong to the same live lobby movie.
        unsafe { set_value_member(target, c"srp_reticle", object.value()) }
    }

    /// The one list of unowned models per inventory, on the first editable item.
    pub fn offers(&self) -> Option<Offers<'_>> {
        // SAFETY: same menu, frame and object lifetime as give_reticle.
        let movie = unsafe { ui::movie_of(self.menu.movie())? };
        let mut array = movie.make(GFX_ARRAY)?;
        // SAFETY: both objects of the live movie on its thread, held through the call.
        let set = unsafe { set_value_member(self.frame.object(), c"srp_reticle_offers", array.value()) };
        set.then_some(Offers { movie, array, next: 0 })
    }
}

/// A list of models, with no item ID that can be used to save a choice.
pub struct Offers<'m> {
    movie: ui::Movie<'m>,
    array: ui::Held<'m>,
    next: u32,
}

impl Offers<'_> {
    pub fn add(&mut self, dict: u16, member: &ReticleMember<'_>) -> bool {
        let Some(mut object) = self.movie.make(GFX_OBJECT) else { return false };
        if !member.fill(&self.movie, object.value()) {
            return false;
        }
        // SAFETY: the two objects are held here through both calls on the movie's thread.
        let set = unsafe {
            set_uint_member(object.value(), c"dictId", u32::from(dict))
                && set_element(self.array.value(), self.next, object.value())
        };
        if set {
            self.next += 1;
        }
        set
    }
}

impl ReticleMember<'_> {
    // Only called above with a freshly created object of this movie.
    fn fill(&self, movie: &ui::Movie<'_>, object: raw::GfxValue) -> bool {
        let Some(mut patterns) = movie.make(GFX_ARRAY) else { return false };
        let Some(mut colours) = movie.make(GFX_ARRAY) else { return false };
        let mut room = raw::GfxValueStorage::zeroed();
        let uints = [
            (c"pattern", self.pattern),
            (c"size", self.size),
            (c"colour", self.colour),
            (c"brightness", self.brightness),
            (c"sizes", self.sizes),
        ];
        // SAFETY: our live values of the lobby movie, and our rooms; the names C strings alive
        // for the calls (the movie copies a string where it is set).
        unsafe {
            for (name, number) in uints {
                if !set_uint_member(object, name, number) {
                    return false;
                }
            }
            for (array, names) in [(&mut patterns, self.patterns), (&mut colours, self.colours)] {
                for (index, name) in names.iter().enumerate() {
                    if !set_element(array.value(), index as u32, string_value(&mut room, name)) {
                        return false;
                    }
                }
            }
            set_value_member(object, c"patterns", patterns.value())
                && set_value_member(object, c"colours", colours.value())
        }
    }
}
