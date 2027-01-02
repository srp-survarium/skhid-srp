//! A container of an anomaly in the game's memory, for patch 504 (artefact_container): an artefact grows in it, and a player
//! searches it out. The loader of its config (0x31C480) stays the game's.

use core::iter::successors;
use core::sync::atomic::{AtomicU32, Ordering};

use engine_math::GameTime;
use game_core::artefact::State;
use game_core::artefact::container::{Offer, Room, Search, Searched, offer, search};

use super::anomalies::Anomaly;
use super::artefact::ArtefactPickup;
use super::artefact_base::Artefact;
use super::artefact_hunt::RuleReader;
use super::context::{Context, Reg};
use super::hook::Thread;
use super::input::ActionMask;
use super::modifiers::KitModifiers;
use super::saving::Saving;
use super::supplies::Supplies;
use super::usables::Usable;
use super::medical;
use super::world::read;
use crate::artefact_score;
use crate::raw::{self, site};

/// What a world says for a container that holds nothing.
const NONE: u8 = u8::MAX;

#[derive(Clone, Copy)]
pub(super) struct Container<'t> {
    raw: raw::ArtefactContainerCore,
    thread: &'t Thread,
}

impl<'t> Container<'t> {
    /// # Safety
    /// `raw` is a live container, on the thread that ticks its world.
    pub(super) unsafe fn of(raw: Option<raw::ArtefactContainerCore>, thread: &'t Thread) -> Self {
        Container { raw: raw.expect("container: which"), thread }
    }

    pub(super) fn usable(self) -> Usable {
        // SAFETY: `of`'s contract.
        unsafe { Usable::of(self.raw.usable()) }
    }

    /// Players can search it from now on.
    pub(super) fn enter(self, physics: raw::BulletPhysicsWorld) {
        self.usable().enter(physics);
        // SAFETY: `of`'s contract.
        unsafe { self.raw.inserted().write(1) };
    }

    pub(super) fn leave(self) {
        self.usable().leave();
        // SAFETY: `of`'s contract.
        unsafe { self.raw.inserted().write(0) };
    }

    /// When another artefact can grow in it; None while it holds one.
    pub(super) fn next_growth(self) -> Option<GameTime> {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.artefact().is_none().then(|| GameTime(read(self.raw.next_spawn()))) }
    }

    /// An artefact grows in it from now on, as new.
    pub(super) fn grow(self, artefact: Artefact<'_>) {
        // SAFETY: `of`'s contract; the artefact is its anomaly's.
        unsafe {
            self.hold(Some(counted(artefact.raw)));
            artefact.grow(read(self.raw.id()));
        }
    }

    pub(super) fn save(self, writer: Option<raw::BufferWriter>) {
        self.usable().save(writer, self.thread);
        // SAFETY: `of`'s contract; the writer is the world's that is saved.
        unsafe {
            let to = Saving::of(writer, c"survarium::artefact_container_core::serialize", self.thread);
            to.u8(c"m_artefact", self.raw.artefact().map_or(NONE, |artefact| read(artefact.id())));
            to.u32(c"m_next_artefact_spawn_time_ms", read(self.raw.next_spawn()));
        }
    }

    pub(super) fn load(self, reader: Option<raw::BufferReader>) {
        self.usable().load(reader, self.thread);
        // SAFETY: `of`'s contract; the reader is the world's that is loaded. That world's artefacts are registered before,
        // and it has a reference to each.
        unsafe {
            let (held, next) = RuleReader::from_raw(self.thread, reader)
                .parse(|from| Some((from.u8()?, from.u32()?)))
                .expect("container: a world with its containers");
            let artefact = |id: u8| {
                let artefacts = self.raw.world_core().and_then(|world| world.artefacts_begin());
                artefacts.expect("container: its world's artefacts").at(id.into()).item().map(|item| counted(item.artefact()))
            };
            self.hold(if held == NONE { None } else { artefact(held) });
            self.raw.next_spawn().write(next);
        }
    }

    fn searched(self, asks: raw::UsableUser) -> Searched {
        // SAFETY: `of`'s contract; its list is of live players' own.
        let users = || successors(unsafe { self.raw.users() }, |user| unsafe { user.next() });
        match users().next() {
            None => Searched::ByNobody,
            Some(_) if users().any(|user| user == asks) => Searched::ByThemselves,
            Some(_) => Searched::ByOthers,
        }
    }

    fn holds(self) -> Option<State> {
        // SAFETY: `of`'s contract; it has a reference to what it holds.
        unsafe { self.raw.artefact().map(|artefact| State::parse(read(artefact.state()))) }
    }

    fn offers(self, asks: raw::UsableUser) -> Offer {
        // SAFETY: a player who looks at it lives, with an inventory: asked for only when there is something for them
        // (can_use reads it at 0x31C6F5, once nobody else searches and a grown artefact is there).
        let room = || unsafe {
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
    fn search(self, user: raw::UsableUser, time: GameTime) -> bool {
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
    unsafe fn give(self, player: raw::Player, time: GameTime) {
        // SAFETY: `of`'s contract and the caller's. It keeps its reference to the artefact until the inventory has its own.
        unsafe {
            raw::engine_container_searched(Some(self.raw), Some(player));
            artefact_score::on_taken(ArtefactPickup::of(self.raw, player, self.thread));
            let artefact = self.raw.artefact().expect("container: an empty one is searched");
            artefact.container_id().write(NONE);
            Supplies::of(player.inventory(), self.thread).take_artefact(artefact);
            self.hold(None);
            self.raw.next_spawn().write(time.after(read(self.raw.cooldown())).0);
            if let Some(anomaly) = self.raw.anomaly() {
                Anomaly::of(anomaly, self.thread).searched(time);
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
    unsafe fn hold(self, artefact: Option<raw::Artefact>) {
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

/// An artefact with another reference to it.
///
/// # Safety
/// It is live.
unsafe fn counted(artefact: raw::Artefact) -> raw::Artefact {
    // SAFETY: the caller's.
    unsafe { AtomicU32::from_ptr(artefact.item().references()) }.fetch_add(1, Ordering::AcqRel);
    artefact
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
