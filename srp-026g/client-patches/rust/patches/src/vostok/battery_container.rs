//! A team's container of batteries in the game's memory, for patch 516 (battery_container): its own put theirs in, the others
//! steal from it. All of it goes on on the match's own thread. How it looks, with a battery's model at each of its places, is
//! its own class's. The rule is game-core's.

use engine_math::GameTime;
use game_core::battery::{Stored, stored};

use super::artefact_hunt::RuleReader;
use super::batteries::Batteries;
use super::battery::{hands_of, is_at_hand};
use super::context::{Context, Reg};
use super::hook::Thread;
use super::saving::Saving;
use super::usables::Usable;
use super::world::read;
use crate::raw::{self, image, site};

#[derive(Clone, Copy)]
pub(super) struct Container(raw::VictoryItemsContainerCore);

impl Container {
    /// # Safety
    /// `raw` is one of a rule's containers, on the thread that ticks its world.
    pub(super) unsafe fn of(raw: raw::VictoryItemsContainerCore) -> Self {
        Container(raw)
    }

    /// As what a player uses.
    pub(super) fn address(self) -> u32 {
        self.0.address()
    }

    pub(super) fn usable(self) -> Usable {
        // SAFETY: `of`'s contract.
        unsafe { Usable::of(self.0.usable()) }
    }

    pub(super) fn team(self) -> u32 {
        // SAFETY: `of`'s contract.
        unsafe { read(self.0.team()) }
    }

    fn rule(self) -> raw::GatherVictoryItemsRuleCore {
        // SAFETY: `of`'s contract.
        unsafe { self.0.rule() }.expect("battery container: whose")
    }

    /// The places of its batteries, in the order they came.
    fn slots(self) -> impl DoubleEndedIterator<Item = raw::InventorySlot> {
        // SAFETY: `of`'s contract; the list ends where it says.
        unsafe {
            let first = self.0.first();
            let count = self.0.end().zip(first).and_then(|(end, first)| end.index_from(first)).unwrap_or(0);
            (0..count).filter_map(move |index| Some(first?.at(index)))
        }
    }

    fn batteries(self) -> impl DoubleEndedIterator<Item = raw::VictoryItemCore> {
        // SAFETY: as `slots`.
        self.slots().map(|slot| unsafe { slot.item().expect("battery container: a battery").battery() })
    }

    /// One comes in, after the others: its own class puts the battery's model at the place of as many as it had, and has
    /// `keep` in the middle of that.
    pub(super) fn gain(self, battery: raw::VictoryItemCore) {
        // SAFETY: `of`'s contract; a battery of the same rule.
        unsafe { raw::engine_container_put(Some(self.0), Some(battery)) };
    }

    /// It is the last of the list. Where the list has no room the game makes it more, with it in it.
    fn keep(self, battery: raw::VictoryItemCore) {
        // SAFETY: `of`'s contract; the list is the game's own vector, whose room is from its own allocator.
        unsafe {
            let (mut item, end) = (Some(battery.item()), self.0.end());
            if end == self.0.room_end() {
                raw::engine_list_makes_room(Some(self.0.list()), end, &mut item, 1, 1);
            } else {
                let end = end.expect("battery container: a list with room");
                end.set_item(item);
                self.0.set_end(Some(end.at(1)));
            }
        }
    }

    /// One goes out, and those after it move up.
    pub(super) fn lose(self, battery: raw::VictoryItemCore) {
        let gone = self.batteries().position(|one| one == battery).expect("battery container: one of its own");
        // SAFETY: as `slots`.
        unsafe {
            for (to, from) in self.slots().skip(gone).zip(self.slots().skip(gone + 1)) {
                to.set_item(from.item());
            }
            self.0.set_end(self.slots().next_back());
        }
    }

    /// What it is to who looks at it.
    ///
    /// # Safety
    /// `player` is live.
    unsafe fn is_to(self, player: raw::Player) -> Stored {
        // SAFETY: the caller's; a player of a match has a profile.
        unsafe {
            let own = self.team() == read(player.profile().expect("battery container: a player's profile").team());
            stored(own, self.slots().next().is_none(), hands_of(player))
        }
    }

    /// # Safety
    /// As `is_to`.
    unsafe fn serves(self, player: raw::Player) -> bool {
        // SAFETY: the caller's, and `of`'s contract.
        unsafe { read(self.rule().containers_open()) != 0 && matches!(self.is_to(player), Stored::PutIn | Stored::Steal) }
    }

    /// Who puts theirs in has what was in their hands before it next, who steals the one that came last.
    ///
    /// # Safety
    /// `user` is a live player's.
    unsafe fn use_begins(self, user: raw::UsableUser, now: GameTime) {
        self.usable().begin(user, now);
        // SAFETY: the caller's; a live player has a profile and an inventory.
        unsafe {
            let player = user.player().expect("battery container: who uses it");
            let next = if self.team() == read(player.profile().expect("battery container: a player's profile").team()) {
                let inventory = player.inventory().expect("battery container: a player's inventory");
                inventory.carried().expect("battery container: what they put in").set_container(Some(self.0));
                inventory.slots().at(read(inventory.selected_slot()) as usize).item().map(|item| item.active_object())
            } else {
                self.batteries().next_back().map(|battery| battery.item())
            };
            player.set_pending_item(next);
        }
    }

    pub(super) fn save(self, writer: Option<raw::BufferWriter>, thread: &Thread) {
        self.usable().save(writer, thread);
        // SAFETY: `of`'s contract; the writer is the world's that is saved.
        unsafe {
            let to = Saving::of(writer, c"survarium::victory_items_container_core::serialize", thread);
            to.u32(c"m_victory_items.size()", self.slots().count() as u32);
            let all = Batteries::of(Some(self.rule()));
            for battery in self.batteries() {
                let index = all.all().position(|one| one == battery).expect("battery container: one of its rule's");
                to.u8(c"m_game_rule.get_victory_item_id( *i )", index as u8);
            }
        }
    }

    pub(super) fn load(self, reader: Option<raw::BufferReader>, thread: &Thread) {
        const ENDS: &str = "battery container: a world that ends in one";
        self.usable().load(reader, thread);
        // SAFETY: `of`'s contract; the reader is the world's that is loaded.
        unsafe {
            self.usable().resolve(self.rule().core().expect("battery container: its world"), thread);
            let from = RuleReader::from_raw(thread, reader);
            let count = from.parse(|from| from.u32()).expect(ENDS);
            self.0.set_end(self.0.first());
            let all = Batteries::of(Some(self.rule()));
            for _ in 0..count {
                let index = from.parse(|from| from.u8()).expect(ENDS);
                self.gain(all.all().nth(index.into()).expect("battery container: one of its rule's"));
            }
        }
    }
}

/// Whether a player can use it.
pub fn can_use(ctx: &mut Context<'_>) {
    use site::battery_container_can_use as at;
    // SAFETY: at can_use's start ECX is a container's and who looks at it is on the stack.
    let answer = unsafe {
        let player = at::arguments(ctx).and_then(|told| told.user()).and_then(|user| user.player());
        let container = Container::of(at::container(ctx).expect("battery container: which").container());
        container.serves(player.expect("battery container: who looks at it"))
    };
    ctx.set_reg(Reg::Eax, answer.into());
}

/// The key of the text that they read, whether it is open or not.
pub fn use_info(ctx: &mut Context<'_>) {
    use site::battery_container_use_info as at;
    // SAFETY: as `can_use`.
    let is = unsafe {
        let player = at::arguments(ctx).and_then(|told| told.user()).and_then(|user| user.player());
        let container = Container::of(at::container(ctx).expect("battery container: which").container());
        container.is_to(player.expect("battery container: who looks at it"))
    };
    ctx.set_reg(Reg::Eax, match is {
        Stored::PutIn => image::CONTAINER_PUT_KEY,
        Stored::Steal => image::CONTAINER_STEAL_KEY,
        Stored::BrokenArms => image::BATTERY_BROKEN_KEY,
        Stored::Nothing => image::EMPTY_TEXT,
    });
}

pub fn use_begins(ctx: &mut Context<'_>) {
    use site::battery_container_use_begins as at;
    // SAFETY: at use_initialize's start ECX is a container's, and who uses it and since when are on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("battery container: use_initialize's arguments");
        let container = Container::of(at::container(ctx).expect("battery container: which").container());
        container.use_begins(told.user().expect("battery container: who uses it"), GameTime(read(told.time())));
    }
}

/// A tick of who uses it.
pub fn use_goes_on(ctx: &mut Context<'_>) {
    use site::battery_container_use_goes_on as at;
    // SAFETY: as `can_use`.
    let answer = unsafe {
        let user = at::arguments(ctx).and_then(|told| told.user());
        let player = user.and_then(|user| user.player()).expect("battery container: who uses it");
        let container = Container::of(at::container(ctx).expect("battery container: which").container());
        container.serves(player) && is_at_hand(player)
    };
    ctx.set_reg(Reg::Eax, answer.into());
}

/// A battery comes into its list, where its own class puts one in.
pub fn put(ctx: &mut Context<'_>) {
    use site::battery_container_put as at;
    // SAFETY: in put_item ESI is a container's list and EDI the battery that comes.
    unsafe {
        let container = Container::of(at::list(ctx).expect("battery container: whose list").container());
        container.keep(at::battery(ctx).expect("battery container: which battery"));
    }
}
