//! A container of an anomaly in the game's memory, for patch 504 (artefact_container): an artefact grows in it, and a player
//! searches it out. The loader of its config (0x31C480) stays the game's.

use core::iter::successors;
use core::sync::atomic::{AtomicU32, Ordering};

use engine_math::GameTime;
use game_core::artefact::State;
use game_core::artefact::container::{Offer, Room, Search, Searched, offer, search};

use super::artefact::ArtefactPickup;
use super::carry_runtime::read_bytes;
use super::context::{Context, Reg};
use super::hook::Thread;
use super::input::ActionMask;
use super::modifiers::KitModifiers;
use super::world::read;
use super::medical;
use crate::artefact_score;
use crate::raw::{self, site};

/// What a world says for a container that holds nothing.
const NONE: u8 = u8::MAX;

struct Container<'t> {
    raw: raw::ArtefactContainerCore,
    thread: &'t Thread,
}

impl<'t> Container<'t> {
    /// # Safety
    /// `raw` is a live container, on the thread that ticks its world.
    unsafe fn of(raw: Option<raw::ArtefactContainerCore>, thread: &'t Thread) -> Self {
        Container { raw: raw.expect("container: which"), thread }
    }

    fn searched(&self, asks: raw::UsableUser) -> Searched {
        // SAFETY: `of`'s contract; its list is of live players' own.
        let users = || successors(unsafe { self.raw.users() }, |user| unsafe { user.next() });
        match users().next() {
            None => Searched::ByNobody,
            Some(_) if users().any(|user| user == asks) => Searched::ByThemselves,
            Some(_) => Searched::ByOthers,
        }
    }

    fn holds(&self) -> Option<State> {
        // SAFETY: `of`'s contract; it has a reference to what it holds.
        unsafe { self.raw.artefact().map(|artefact| State::parse(read(artefact.state()))) }
    }

    fn offers(&self, asks: raw::UsableUser) -> Offer {
        // SAFETY: a player who looks at it lives, with an inventory.
        let room = unsafe {
            let inventory = asks.player().and_then(|player| player.inventory()).expect("container: whose inventory");
            match (inventory.carried(), read(inventory.artefact_slot_count())) {
                (Some(_), _) => Room::Battery,
                (None, 0) => Room::None,
                (None, _) => Room::Container,
            }
        };
        offer(self.searched(asks), self.holds(), room)
    }

    /// A tick of a player's search of it: whether it goes on.
    fn search(&self, user: raw::UsableUser, time: GameTime) -> bool {
        // SAFETY: `of`'s contract; who searches it is a live player with a kit.
        unsafe {
            let player = user.player().expect("container: who searches");
            if read(player.actions()) & ActionMask::USE.bits() == 0 {
                return false;
            }
            let kit = KitModifiers::of(medical::kit_modifiers(player).expect("container: a player's kit"), self.thread);
            let passed = time.elapsed(GameTime(read(user.started())));
            match search(&kit, read(self.raw.search_time()), passed) {
                Search::GoesOn(done) => {
                    user.progress().write(done);
                    true
                }
                Search::Over => {
                    self.give(player, time);
                    false
                }
            }
        }
    }

    /// Its artefact goes to a player, and the next one grows when its anomaly wants it.
    ///
    /// # Safety
    /// `player` is live and has an inventory.
    unsafe fn give(&self, player: raw::Player, time: GameTime) {
        // SAFETY: `of`'s contract and the caller's. It keeps its reference to the artefact until the inventory has its own.
        unsafe {
            raw::engine_container_searched(Some(self.raw), Some(player));
            artefact_score::on_taken(ArtefactPickup::of(self.raw, player, self.thread));
            let artefact = self.raw.artefact().expect("container: an empty one is searched");
            artefact.container_id().write(NONE);
            raw::engine_inventory_take_artefact(player.inventory(), &mut Some(artefact));
            self.hold(None);
            self.raw.next_spawn().write(time.after(read(self.raw.cooldown())).0);
            if let Some(anomaly) = self.raw.anomaly() {
                raw::engine_anomaly_container_used(Some(anomaly), Some(self.raw), time.0);
            }
            if let Some(statistics) = self.raw.world_core().expect("container: its world").statistics() {
                let (place, kit) = (u32::from(read(player.place())), u32::from(read(player.kit())));
                raw::engine_statistics_artefact_taken(Some(statistics), place, kit);
            }
        }
    }

    /// It holds this from now on, with the reference that comes with it, and lets go what it held.
    ///
    /// # Safety
    /// The artefact is live, and a reference to it is the container's now.
    unsafe fn hold(&self, artefact: Option<raw::Artefact>) {
        // SAFETY: `of`'s contract and the caller's; the last reference's end destroys the object.
        unsafe {
            let held = self.raw.artefact();
            self.raw.set_artefact(artefact);
            if let Some(held) = held {
                let count = held.item().references();
                if AtomicU32::from_ptr(count).fetch_sub(1, Ordering::AcqRel) == 1 {
                    raw::engine_release_item(Some(held), count);
                }
            }
        }
    }
}

/// Whether a player can search it.
pub fn can_use(ctx: &mut Context<'_>) {
    use site::container_can_use as at;
    // SAFETY: at can_use's start ECX is a container and who asks is on the stack.
    let offer = unsafe {
        let asks = at::arguments(ctx).and_then(|told| told.user()).expect("container: can_use's argument");
        Container::of(at::container(ctx), ctx.thread()).offers(asks)
    };
    ctx.set_reg(Reg::Eax, u32::from(offer == Offer::Artefact));
}

/// The key of the text that a player who looks at it reads.
pub fn use_info(ctx: &mut Context<'_>) {
    use site::container_use_info as at;
    // SAFETY: at use_info's start ECX is a container and who asks is on the stack.
    let offer = unsafe {
        let asks = at::arguments(ctx).and_then(|told| told.user()).expect("container: use_info's argument");
        Container::of(at::container(ctx), ctx.thread()).offers(asks)
    };
    ctx.set_reg(Reg::Eax, match offer {
        Offer::Artefact => raw::image::USE_CONTAINER_KEY,
        Offer::NoRoom => raw::image::NO_ARTEFACT_SLOTS_KEY,
        Offer::Nothing => raw::image::EMPTY_TEXT,
    });
}

/// A tick of a player who searches it, or no more: what they look at now may be another thing.
pub fn update_use(ctx: &mut Context<'_>) {
    use site::container_use as at;
    // SAFETY: at use_execute's start ECX is a container and the rest on the stack.
    let goes_on = unsafe {
        let container = Container::of(at::container(ctx), ctx.thread());
        let told = at::arguments(ctx).expect("container: use_execute's arguments");
        told.object() == Some(container.raw)
            && container.search(told.user().expect("container: use_execute's user"), GameTime(read(told.time())))
    };
    ctx.set_reg(Reg::Eax, u32::from(goes_on));
}

/// An anomaly puts an artefact into it.
pub fn set_artefact(ctx: &mut Context<'_>) {
    use site::container_set_artefact as at;
    // SAFETY: at set_artefact's start EAX is a container, and the artefact on the stack comes with a reference.
    unsafe {
        let artefact = at::arguments(ctx).expect("container: set_artefact's argument").artefact();
        Container::of(at::container(ctx), ctx.thread()).hold(artefact);
    }
}

pub fn save(ctx: &mut Context<'_>) {
    use site::container_save as at;
    // SAFETY: at serialize's start ECX is a container's part that a world saves, and the rest on the stack. A writer copies
    // its value before it returns; the names are terminated statics.
    unsafe {
        let container = Container::of(at::saved(ctx).map(|saved| saved.container()), ctx.thread()).raw;
        let writer = at::arguments(ctx).and_then(|told| told.writer()).expect("container: serialize's writer");
        let (file, function) = (c"artefact_container.rs".as_ptr().cast(), c"artefact_container::save".as_ptr().cast());
        raw::engine_usable_save(Some(container.usable()), Some(writer));
        let held = container.artefact().map_or(NONE, |artefact| read(artefact.id()));
        raw::engine_write_u8((&raw const held).cast(), Some(writer), file, 0, function, c"m_artefact".as_ptr().cast());
        let next = container.next_spawn().cast();
        raw::engine_write_u32(next, Some(writer), file, 0, function, c"m_next_artefact_spawn_time_ms".as_ptr().cast());
    }
}

pub fn load(ctx: &mut Context<'_>) {
    use site::container_load as at;
    const ENDS: &str = "container: a world that ends in a container";
    // SAFETY: at deserialize's start ECX is a container's part that a world loads, and the rest on the stack. The world's
    // artefacts are registered before a world is loaded, and it has a reference to each.
    unsafe {
        let container = Container::of(at::saved(ctx).map(|saved| saved.container()), ctx.thread());
        let reader = at::arguments(ctx).and_then(|told| told.reader()).expect("container: deserialize's reader");
        raw::engine_usable_load(Some(container.raw.usable()), Some(reader));
        let held = match read_bytes(reader).expect(ENDS) {
            [NONE] => None,
            [id] => {
                let artefacts = container.raw.world_core().and_then(|world| world.artefacts_begin());
                artefacts.expect("container: its world's artefacts").at(usize::from(id)).item().map(|item| item.artefact())
            }
        };
        if let Some(held) = held {
            AtomicU32::from_ptr(held.item().references()).fetch_add(1, Ordering::AcqRel);
        }
        container.hold(held);
        container.raw.next_spawn().write(u32::from_le_bytes(read_bytes(reader).expect(ENDS)));
    }
}
