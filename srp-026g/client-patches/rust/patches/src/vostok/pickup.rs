//! A borrowed gun's install and restore (patch 85's engine side,
//! docs/notes/weapon_pickup.md "How a pickup is installed"): the native
//! moves only, no policy.
//!
//! - [`register_pending`] makes a cooked gun the picker's pending object
//!   under a registry id of its own ([`RegistryId::reserved`]), so that the
//!   game's own switch holsters the gun in hands; [`unregister_pending`]
//!   undoes it.
//! - [`install`] swaps the picker's held own gun (its weapon slot) with a
//!   cooked gun (its slot of the cooked inventory), moves the gun's bound
//!   ammunition into the own gun's ammunition slots (the own stacks parked
//!   in the cooked inventory), then free ones, and rebinds the gun to them
//!   (its selected stack first), binds the gun to the world (the core, the
//!   slot's reserved registry id and the core's entry for it, the bullet
//!   manager), and either replays the switch the game is at (deactivate,
//!   forget, held = the pending gun, set_user, initialize, the magazine,
//!   activate) or, for a loaded world's record, leaves the held object to
//!   the native reader (0x2DB62B deactivates the old and set_users the new
//!   when they differ).
//! - [`restore`] puts everything back as it was cooked and the own gun in
//!   its slot, the reserved id's entry emptied; the held object is left to
//!   the caller (remove deactivates it, the reader switches it).
//! - [`place_lying`] / [`remove_lying`]: a cooked gun drawn on its own (a drop's
//!   gun at the ragdoll's gun), as weapon::on_show and weapon::draw place
//!   a held one; `gun_cook` keeps what it placed and calls them.
//! - every check is made before the first write: a refusal changes nothing.
//! - the crate: [`crate_view`], a copy of the inventory with the own gun and
//!   the own parked stacks in their places, what the native resupply reads;
//!   [`refill`] and [`reserve_low`] the borrowed gun's loaded stack (the
//!   game's rule: its weapon slot's bags, in whole clips of its ammunition).
//!
//! Every reference count change is the native set_item's/remove_item's; a
//! moved item is held by one more reference across the move.

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, Ordering};

pub use weapon_pickup::{Ammo, AmmoBags, CarryRule, Handedness, Hands, Place, Refill, WeaponSlot, Wear,
                        PLACES};

use super::config::{ConfigError, ConfigValue};

use super::gun_cook::{self, CookId};
use super::world::{floats, read, ItemId, NetworkClient, Player, WorldKey};
use super::{Context, Lock, Thread};
use crate::raw;

/// The slots a weapon's ammunition is bound to (cook 0x2C7855..0x2C79E5).
const AMMO: [u8; 8] = [8, 9, 11, 12, 19, 20, 21, 22];
const SLOTS: u32 = 23;
/// A profile kit slot naming no item (translate_query 0x2C7301..0x2C730C).
const NO_ITEM: u16 = 0xFFFF;
/// Bound ammunition stacks a gun can have (its +5B0h, a cooked gun's from the
/// eight slots).
const MOVES: usize = 8;

/// An index into the world core's active-object registry (core+18B4Ch, a
/// buffer_vector of 255 entries inline at core+18B58h: a byte id, FFh none;
/// game_world_core's constructor 0x2CFFEE..0x2D000B). The game appends to
/// it and never erases: each place's six weapons at place x 6 (the late
/// join's bind_slot_reserved), then the victory items
/// (gather_victory_items_rule::set_game_world_core 0x313F50); snapshots
/// carry ids only (held 0x2DB626, pending 0x2DB796, inventory+178h
/// 0x2FE578) and nothing saves, loads or rolls back the registry itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegistryId(u8);

/// What a reserved registry id is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The gun picked into this weapon slot.
    Picked(WeaponSlot),
    /// A picked gun waiting for the weapon switch (the pending object).
    Pending,
}

impl RegistryId {
    /// Three ids a place at the registry's top, below FFh (none): 195..254.
    const RESERVED: u8 = 0xFF - 3 * PLACES;

    /// `place`'s id for `role`: the same on every client, whatever the
    /// game appended (when it stayed below [`RESERVED`](Self::RESERVED)).
    pub const fn reserved(place: Place, role: Role) -> RegistryId {
        let n = match role {
            Role::Picked(WeaponSlot::First) => 0,
            Role::Picked(WeaponSlot::Second) => 1,
            Role::Pending => 2,
        };
        RegistryId(Self::RESERVED + 3 * place.get() + n)
    }

    pub const fn get(self) -> u8 {
        self.0
    }

    /// A weapon's id as it is (+0Ch): the cooked one, put back when the
    /// reserved one is given up.
    ///
    /// # Safety
    /// `w` is a live weapon.
    unsafe fn of(w: raw::Weapon) -> RegistryId {
        RegistryId(unsafe { read(w.registry_id()) })
    }

    /// `w`'s id (+0Ch) made this one.
    ///
    /// # Safety
    /// `w` is a live weapon.
    unsafe fn write(self, w: raw::Weapon) {
        unsafe { *w.registry_id() = self.0 };
    }
}

/// A bullet manager as a value kept between hooks (a cooked gun's as
/// cooked): compared, never read through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BulletManagerId(u32);

impl BulletManagerId {
    fn of(manager: raw::BulletManager) -> BulletManagerId {
        BulletManagerId(manager.address())
    }
}

/// Why a gun was not installed or restored (nothing was changed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The player has no inventory or no world core.
    NoPlayerState,
    /// The own gun is not a client weapon in its slot, held and pending.
    NotInHands,
    /// The cooked inventory is gone, or its slot holds no client weapon.
    NoCookedGun,
    /// A bound ammunition slot of the cooked gun is empty or out of range.
    BadAmmo,
    /// What is in the slots is not what the install put there.
    Changed,
    /// The game's own registry ids reach the reserved ones, or the reserved
    /// id holds another object.
    RegistryTaken,
    /// The player's pending object is not the registered gun.
    NotPending,
    /// The slot's gun is a cooked copy's, not the player's own (a pick
    /// whose restore was refused left it there): parked in another copy it
    /// would make that copy's gun this one.
    NotOwnGun,
}

impl Refusal {
    pub fn text(self) -> &'static str {
        match self {
            Refusal::NoPlayerState => "the player has no inventory or no world core",
            Refusal::NotInHands => "its own gun is not held in its slot",
            Refusal::NoCookedGun => "the cooked gun is gone or not a weapon",
            Refusal::BadAmmo => "a bound ammunition slot of the cooked gun is empty",
            Refusal::Changed => "the slots no longer hold what the install put there",
            Refusal::RegistryTaken => "the registry's reserved id is taken (the game's own ids reach it, or another gun holds it)",
            Refusal::NotPending => "the player's pending object is not the picked gun",
            Refusal::NotOwnGun => "the slot's gun is a cooked copy's, not the player's own",
        }
    }
}

/// One ammunition stack moved: from the cooked inventory's slot to the
/// picker's, its world before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Moved {
    item: ItemId,
    from: u8,
    to: u8,
    world: Option<WorldKey>,
    /// The picker's own stack that was in `to`, parked in the cooked
    /// inventory's `from` until the restore (the owner: "your ammo is
    /// replaced").
    displaced: Option<ItemId>,
}

/// The cooked gun's binding to the world as cooked, put back at the
/// restore: its core (+4), its registry id (+0Ch), its item's world
/// (+258h) and its bullet manager (+5A0h).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Saved {
    core: Option<WorldKey>,
    id: RegistryId,
    world: Option<WorldKey>,
    bullets: Option<BulletManagerId>,
}

/// The cooked gun's ammunition binding as cooked (+5ACh's indices, +5B0h,
/// +5B1h), put back at the restore: the install binds the stacks it placed,
/// the selected one first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Binding {
    indices: [u32; MOVES],
    count: u8,
    selected: u8,
}

/// An installed borrowed gun, as values (compared, never read through):
/// what [`restore`] puts back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Installed {
    cook: CookId,
    own: WeaponSlot,
    slot: WeaponSlot,
    own_gun: ItemId,
    /// The own gun's wear at the swap (the world carried it until then).
    own_wear: Wear,
    gun: ItemId,
    moved: [Option<Moved>; MOVES],
    saved: Saved,
    cooked: Binding,
    /// Its registry id (the slot's reserved one).
    id: RegistryId,
}

impl Installed {
    pub fn cook(&self) -> CookId {
        self.cook
    }

    /// The gun (compared with the held object, never read through).
    pub fn gun(&self) -> ItemId {
        self.gun
    }
}

/// A cooked gun registered as a player's pending object, as values: what
/// [`unregister_pending`] puts back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Registered {
    cook: CookId,
    /// The gun's slot in the cooked inventory.
    slot: WeaponSlot,
    gun: ItemId,
    id: RegistryId,
    /// The gun's registry id as cooked.
    cooked_id: RegistryId,
}

impl Registered {
    pub fn id(&self) -> RegistryId {
        self.id
    }
}

/// Who makes a registered gun the pending object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Select {
    /// The pickup: pending = the gun now.
    Now,
    /// A loaded world: the native reader resolves the state's pending id
    /// (0x2DB796) through the registry after this.
    ByReader,
}

/// How an install treats the held object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode<'a> {
    /// The game's switch to the registered pending gun (tick_active_object
    /// 0x2D76D0, the own gun holstered): the switch's calls made, the
    /// magazine and reserve granted ([`Ammo::grant`]) from the donor's gun's
    /// magazine and chamber (a full magazine when its gun was not there).
    Switch(Option<(u8, bool)>, &'a Registered),
    /// The switch from a borrowed gun held (its install): that one restored
    /// first (the own gun and ammunition back, to be parked again), then
    /// the switch from it.
    Replace(Option<(u8, bool)>, &'a Installed, &'a Registered),
    /// A loaded world's record (a rollback, a late join): no weapon call of
    /// ours. The native reader set_users the gun the state holds
    /// (0x2DB662..0x2DB67B) and activates it (0x2DB7F3..0x2DB80D), never
    /// initializing it; any other gun keeps no user, as in the game that
    /// wrote the state (a switch's deactivate(1) clears +8h, 0x2E2EE0), and
    /// weapon_core::deserialize reads the hands' block only for a gun with a
    /// user (0x2E35B1).
    Load,
    /// Arms Race's spawn (`arms_race.spawn_gun`: base_player::initialize after
    /// setup_from_profile, before it takes slot 7's gun in hand, 0x2DADC6): no
    /// weapon call of ours, nothing in hands yet. The gun gets a spawned kit
    /// gun's state (a fresh life's fields, unworn, its magazine loaded by its
    /// own initialize from its stack, which holds the weapon slot's bags in
    /// its rounds); the spawn then takes it in hand (inventory::action,
    /// set_user, initialize, activate) and seeds it (weapon_random_hook) as
    /// the kit's own gun.
    Spawn,
}

/// A pickup site's player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    Save,
    Load,
    Remove,
    CanUse,
    UseHint,
    Resupply,
    ClientResupply,
    Destroy,
    TickActive,
    Switch,
}

pub fn player<'t>(ctx: &'t Context<'_>, site: Site) -> Option<Player<'t>> {
    // SAFETY: each site's typed register, its live player on the game's thread.
    let raw = unsafe {
        match site {
            Site::Save => raw::site::pickup_save::player(ctx),
            Site::Load => raw::site::pickup_load::player(ctx),
            Site::Remove => raw::site::pickup_remove::player(ctx),
            Site::CanUse => raw::site::pickup_can_use::player(ctx),
            Site::UseHint => raw::site::pickup_use_hint::player(ctx),
            Site::Resupply => raw::site::pickup_resupply::player(ctx),
            Site::ClientResupply => raw::site::pickup_client_resupply::player(ctx),
            Site::Destroy => raw::site::player_destroy::player(ctx),
            Site::TickActive => raw::site::pickup_tick_active::player(ctx),
            Site::Switch => raw::site::pickup_switch::player(ctx),
        }
    };
    Player::of(ctx, raw)
}

/// Writes the record's bytes at `pickup.save` (the native writer, as the
/// adjacent fields).
pub fn write_record(ctx: &Context<'_>, bytes: &[u8; weapon_pickup::Record::BYTES]) {
    // SAFETY: base_player::serialize's live writer (the site's ESI).
    if let Some(writer) = unsafe { raw::site::pickup_save::writer(ctx) } {
        super::carry_runtime::write_bytes(writer, bytes);
    }
}

/// The player state's stream offset at `pickup.load` (base_player::deserialize's start).
pub fn load_offset(ctx: &Context<'_>) -> Option<u32> {
    // SAFETY: base_player::deserialize's live reader (the site's ESI).
    super::carry_runtime::offset_of(unsafe { raw::site::pickup_load::reader(ctx) }?)
}

/// Reads the record's bytes at `pickup.load` (None: the state is shorter).
pub fn read_record(ctx: &Context<'_>) -> Option<[u8; weapon_pickup::Record::BYTES]> {
    // SAFETY: base_player::deserialize's live reader (the site's ESI).
    super::carry_runtime::read_bytes(unsafe { raw::site::pickup_load::reader(ctx) }?)
}

/// Whether `pickup.remove`'s call is the full removal (flag 1): held
/// deactivated, the inventory unloaded into the profile. Every world
/// player's comes through player::remove 0x1F2870 (vtable 0x9FB35C +24h):
/// the respawn tick's, a departure's and a snapshot's kit change's alike.
pub fn removing(ctx: &Context<'_>) -> bool {
    // SAFETY: base_player::remove's entry frame, its first argument's low byte.
    unsafe { raw::site::pickup_remove::frame(ctx).is_some_and(|frame| read(frame.unload()) != 0) }
}

/// Sets EAX or ECX (the inventory the native resupply is about to be
/// handed) to `view`.
pub fn hand_view(ctx: &mut Context<'_>, site: Site, view: View) {
    let reg = match site {
        Site::CanUse | Site::UseHint => super::Reg::Ecx,
        _ => super::Reg::Eax,
    };
    ctx.set_reg(reg, view.0.address());
}

/// `place`'s player of `kit` in `core`'s place table (core+18458h), whether
/// its place is in the world or not (core_active_player 0x2D0AB0 refuses a
/// place whose bit core+18FD8h is clear: a departed place in every game, and
/// every place before a late joiner's first world, whose load sets the bits).
/// The place keeps its players and its profile when its player leaves, and a
/// returning player gets them again: what a pick's recipe is cooked from.
fn kit_player_in(core: raw::CoreWorld, thread: &Thread, place: Place, kit: weapon_pickup::Kit) -> Option<Player<'_>> {
    // SAFETY: a live world core and its places' vector, the place bounded by
    // the vector's end before its entry is read.
    unsafe {
        let (begin, end) = (core.places()?, core.places_end()?);
        if end.index_from(begin)? <= usize::from(place.get()) {
            return None;
        }
        let entry = begin.at(usize::from(place.get()));
        let this = match kit.get() {
            0 => entry.kit0(),
            1 => entry.kit1(),
            _ => entry.kit2(),
        }?;
        Some(Player { this, thread })
    }
}

impl NetworkClient<'_> {
    /// `place`'s player of `kit` in the client's match ([`kit_player_in`]).
    pub fn kit_player(&self, place: Place, kit: weapon_pickup::Kit) -> Option<Player<'_>> {
        // SAFETY: the client's live match and its world core.
        kit_player_in(unsafe { self.this.pvp_match()?.core() }, self.thread, place, kit)
    }
}

impl Player<'_> {
    /// `place`'s player of `kit` in this player's world ([`kit_player_in`]).
    pub fn kit_player(&self, place: Place, kit: weapon_pickup::Kit) -> Option<Player<'_>> {
        // SAFETY: the live player's world core.
        kit_player_in(unsafe { self.this.world_core()? }, self.thread, place, kit)
    }

    /// The world core: the match the records are of.
    pub fn world_key(&self) -> Option<WorldKey> {
        // SAFETY: the live player's world core pointer, compared only.
        unsafe { self.this.world_core().map(WorldKey::of) }
    }

    /// The input's actions as set_input copied them (+330h), before patch
    /// 78 filters them.
    pub fn input_actions(&self) -> u32 {
        // SAFETY: the live player's input mask.
        unsafe { read(self.this.actions()) }
    }

    /// What is in its hands: a switch under way (held +128h and pending
    /// +12Ch differ), else the weapon slot whose client weapon is held (its
    /// inventory item in slot 7 or 10), else no gun of its two.
    pub fn hands(&self) -> Hands {
        // SAFETY: the live player, its held and pending objects, its inventory.
        unsafe {
            let held = self.this.held_item();
            if self.this.pending_item() != held {
                return Hands::Switching;
            }
            let Some(held) = held.filter(|h| read(h.vtable()) == raw::image::WEAPON_VTABLE) else { return Hands::NoGun };
            let item = held.inventory_item();
            let Some(slots) = self.this.inventory().map(|i| i.slots()) else { return Hands::NoGun };
            [WeaponSlot::First, WeaponSlot::Second].into_iter()
                .find(|slot| slots.at(usize::from(slot.slot())).item() == Some(item))
                .map_or(Hands::NoGun, Hands::Gun)
        }
    }

    /// The magazine and the chambered round of its `slot`'s client weapon
    /// (a donor's, as it died), if one is there.
    pub fn magazine(&self, slot: WeaponSlot) -> Option<(u8, bool)> {
        // SAFETY: the live player's inventory slot, its item read as a
        // weapon only after its active object's vtable says it is one.
        unsafe {
            let item = self.this.inventory()?.slots().at(usize::from(slot.slot())).item()?;
            let gun = item.active_object();
            if read(gun.vtable()) != raw::image::WEAPON_VTABLE {
                return None;
            }
            let w = gun.weapon();
            Some((read(w.loaded()), read(w.has_chamber()) != 0 && read(w.chamber()) != 0))
        }
    }
}

/// The cooked inventory's `slot` gun: its inventory item and active object,
/// when a client weapon.
///
/// # Safety
/// `inventory` is a live cooked inventory (its ticket made).
pub(super) unsafe fn cooked_gun(inventory: raw::Inventory, slot: WeaponSlot) -> Option<(raw::Item, raw::Item)> {
    unsafe {
        let item = inventory.slots().at(usize::from(slot.slot())).item()?;
        let gun = item.active_object();
        (read(gun.vtable()) == raw::image::WEAPON_VTABLE).then_some((item, gun))
    }
}

/// Publish a cooked ladder weapon's clip pairs in this match before an animation can use them.
pub fn register_ladder_clips(player: &Player<'_>, cook: CookId) -> Result<u32, Refusal> {
    let inventory = gun_cook::inventory(player.thread, cook).ok_or(Refusal::NoCookedGun)?;
    // SAFETY: this live player's match owns the registry. The cook holds a reference to the
    // inventory, and cooked_gun checks the slot's active interface is the native weapon.
    let (registry, gun) = unsafe {
        let registry = player.this.game_world().and_then(|w| w.pvp_match()).and_then(|p| p.animations())
            .ok_or(Refusal::NoPlayerState)?;
        let (_, gun) = cooked_gun(inventory, WeaponSlot::First).ok_or(Refusal::NoCookedGun)?;
        (registry, gun)
    };
    // SAFETY: the same receiver and registry as the stock kit registration at 0x2D814D.
    unsafe { raw::engine_weapon_register_animations(Some(gun), Some(registry)) };
    // SAFETY: the game's thread, between uses of the registry. The late-join finalizer sorts
    // only the new entries and retains every ID already referenced by a live or saved tree.
    unsafe { raw::arms_race_append_animations(Some(registry)) };
    // SAFETY: this registry's live contiguous vector of 32-bit entry pointers.
    Ok(unsafe { (read(registry.ids_end()) - read(registry.ids_begin())) / 4 })
}

/// The client weapons in a just made cooked inventory's weapon slots 7 and
/// 10: each the copy's own gun for as long as the copy lives (an install
/// parks the picker's own gun in its place only until its restore).
///
/// # Safety
/// `inventory` is a live cooked inventory.
pub(in crate::vostok) unsafe fn made_guns(inventory: raw::Inventory) -> [Option<ItemId>; 2] {
    [WeaponSlot::First, WeaponSlot::Second].map(|slot| unsafe { cooked_gun(inventory, slot) }.map(|(_, gun)| ItemId::of(gun)))
}

/// Whether the made cook `cook`'s `slot` holds a gun other than the one it
/// was made with (a picker's own gun parked there by an install whose
/// restore was refused): such a copy is no gun of its recipe, never handed
/// out again. False while it cooks or while it holds its own gun.
pub fn stray(thread: &Thread, cook: CookId, slot: WeaponSlot) -> bool {
    gun_cook::made_gun(thread, cook, slot).is_some_and(|made| gun_id(thread, cook, slot) != Some(made))
}

/// The cooked gun's handedness (+5E9h). None: it is missing.
pub fn handedness(thread: &Thread, cook: CookId, slot: WeaponSlot) -> Option<Handedness> {
    let inventory = gun_cook::inventory(thread, cook)?;
    // SAFETY: the made cooked inventory, its gun read as a weapon after its vtable.
    unsafe {
        let (_, gun) = cooked_gun(inventory, slot)?;
        Some(Handedness::from_double_handed(read(gun.weapon().double_handed()) != 0))
    }
}

/// The client weapon in `inventory`'s `slot`, if one is there.
///
/// # Safety
/// `inventory` is live.
unsafe fn weapon_in(inventory: raw::Inventory, slot: WeaponSlot) -> Option<raw::Item> {
    unsafe {
        let gun = inventory.slots().at(usize::from(slot.slot())).item()?.active_object();
        (read(gun.vtable()) == raw::image::WEAPON_VTABLE).then_some(gun)
    }
}

impl Player<'_> {
    /// The handedness of its `slot`'s client weapon, if one is there.
    pub fn weapon_handedness(&self, slot: WeaponSlot) -> Option<Handedness> {
        // SAFETY: the live player's inventory, its gun read after its vtable.
        unsafe {
            let gun = weapon_in(self.this.inventory()?, slot)?;
            Some(Handedness::from_double_handed(read(gun.weapon().double_handed()) != 0))
        }
    }

    /// Its current kit's carry rule: modifiers 64 (`disable_second_weapon`)
    /// and 25 (`use_two_double_handed_weapons`) of the kit's modifiers
    /// (profile +0F4h + kit x 704h), summed by the native apply_modifier
    /// (both additive: of 0 with weight 1, the sum). None: no profile.
    pub fn carry_rule(&self) -> Option<CarryRule> {
        // SAFETY: the live player's profile and current kit (+115h, below 3
        // for a match player: checked), the kit's modifiers container.
        unsafe {
            let kit = usize::from(read(self.this.kit()));
            if kit >= 3 {
                return None;
            }
            let modifiers = Some(self.this.profile()?.kits().at(kit).modifiers());
            let disabled = raw::engine_apply_modifier(modifiers, 64, 0.0, 1.0);
            let two = raw::engine_apply_modifier(modifiers, 25, 0.0, 1.0);
            Some(CarryRule::from_modifiers(disabled, two))
        }
    }
}

/// One reference more to `item` for as long as it lives (a move's bridge).
struct Hold(raw::Item);

impl Hold {
    /// # Safety
    /// `item` is live (an inventory slot holds it).
    unsafe fn new(item: raw::Item) -> Hold {
        unsafe { AtomicU32::from_ptr(item.references()).fetch_add(1, Ordering::AcqRel) };
        Hold(item)
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        // SAFETY: the reference `new` added, given back once; the native
        // release at the last.
        unsafe {
            let count = self.0.references();
            if AtomicU32::from_ptr(count).fetch_sub(1, Ordering::AcqRel) == 1 {
                raw::engine_release_inventory_item(Some(self.0), count);
            }
        }
    }
}

/// inventory::set_item: `item` into `slot` (its reference added, the old
/// one's released, its owner set).
///
/// # Safety
/// `inventory` is live, `item` live and held across the call.
unsafe fn set(inventory: raw::Inventory, slot: u8, item: raw::Item) {
    let mut reference = Some(item);
    unsafe { raw::engine_inventory_set(Some(inventory), u32::from(slot), &mut reference) };
}

/// Why an install did not happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Refused before anything was changed.
    Refused(Refusal),
    /// At the switch, after the gun in hands was put away: it was drawn
    /// again (held, set_user, initialize, activate), the switch done by us.
    Redrawn(Refusal),
}

impl Failure {
    pub fn refusal(self) -> Refusal {
        match self {
            Failure::Refused(r) | Failure::Redrawn(r) => r,
        }
    }
}

/// Installs the cooked gun of `cook` (its `slot`) in place of `player`'s own
/// gun of `own`. A loaded world's ([`Mode::Load`]) is refused before any
/// write when anything is not as expected. At the switch every check is made
/// first, then the gun in hands is put away exactly as the native switch
/// does it (0x2D76D0..0x2D76EB: deactivate(1), then forget_active_object,
/// the gun still in its slot, bound as it was), and only then are the slots
/// moved: a gun the game deactivated keeps nothing in the player's animation
/// player (its intervals' events would reach its sound effects with no
/// user: the 83Lb41 crash).
pub fn install(player: &Player<'_>, own: WeaponSlot, cook: CookId, slot: WeaponSlot, id: RegistryId,
               mode: Mode<'_>) -> Result<Installed, Failure> {
    // Drawn as its drop, its models are ours: out of the scene before the game shows it.
    gun_cook::hide(player.thread, cook);
    let (registered, replacing) = match mode {
        Mode::Load => return place(player, own, cook, slot, id, mode).map_err(Failure::Refused),
        Mode::Spawn => {
            // SAFETY: the live player's held and pending objects, compared only.
            if unsafe { player.this.held_item().is_some() || player.this.pending_item().is_some() } {
                return Err(Failure::Refused(Refusal::NotInHands));
            }
            let installed = place(player, own, cook, slot, id, mode).map_err(Failure::Refused)?;
            spawned(player, &installed);
            return Ok(installed);
        }
        Mode::Switch(_, r) => (r, None),
        Mode::Replace(_, old, r) => (r, Some(old)),
    };
    checks(player, own, cook, slot, (id, registered.id), replacing).map_err(Failure::Refused)?;
    // SAFETY: the live player; its held object a client weapon (checks).
    let outgoing = unsafe { player.this.held_item() }.ok_or(Failure::Refused(Refusal::NotInHands))?;
    if !player.pending_is(registered) {
        return Err(Failure::Refused(Refusal::NotPending));
    }
    // SAFETY: the live player and its held weapon.
    unsafe {
        raw::engine_weapon_deactivate(Some(outgoing), 1);
        raw::engine_forget_active_object(player.this.animation().cast(), Some(outgoing));
    }
    place(player, own, cook, slot, id, mode).map_err(|refusal| {
        // Never nothing in hands: the gun put away is drawn again.
        // SAFETY: the live player and the weapon it held.
        unsafe {
            let p = player.this;
            p.set_held_item(Some(outgoing));
            raw::engine_weapon_set_user(Some(outgoing), Some(p));
            raw::engine_weapon_initialize(Some(outgoing));
            raw::engine_weapon_activate(Some(outgoing), 1);
        }
        Failure::Redrawn(refusal)
    })
}

/// The gun of `installed` out of `player`'s hands before its restore, as the
/// native switch takes a gun out: when it is the held object, deactivate(1)
/// and the held (and pending) object none, so the native reader and remove,
/// which run after, have nothing of it to deactivate; its animations dropped
/// from the player's animation player (forget_active_object) in any case,
/// so no event of them reaches the gun once it is let go (and freed).
pub fn put_away(player: &Player<'_>, installed: &Installed) -> PutAway {
    // SAFETY: the live player, its inventory slot's item read as a weapon
    // only when it is the installed gun.
    unsafe {
        let p = player.this;
        let Some(gun) = p.inventory()
            .and_then(|inventory| inventory.slots().at(usize::from(installed.own.slot())).item())
            .map(|item| item.active_object())
            .filter(|&gun| ItemId::of(gun) == installed.gun) else { return PutAway::NotInSlot };
        let held = p.held_item() == Some(gun);
        if held {
            raw::engine_weapon_deactivate(Some(gun), 1);
            p.set_held_item(None);
            if p.pending_item() == Some(gun) {
                p.set_pending_item(None);
            }
        }
        raw::engine_forget_active_object(p.animation().cast(), Some(gun));
        if held { PutAway::Deactivated } else { PutAway::Forgotten }
    }
}

/// What [`put_away`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PutAway {
    /// Held: deactivate(1), then forget_active_object.
    Deactivated,
    /// Not held: forget_active_object only.
    Forgotten,
    /// The gun was not in its slot: nothing.
    NotInSlot,
}

impl PutAway {
    pub fn text(self) -> &'static str {
        match self {
            PutAway::Deactivated => "deactivate(1) + forget_active_object",
            PutAway::Forgotten => "forget_active_object (not held)",
            PutAway::NotInSlot => "not in its slot: nothing",
        }
    }
}

/// The slots moved and the gun bound ([`install`]'s writes), after its checks.
fn place(player: &Player<'_>, own: WeaponSlot, cook: CookId, slot: WeaponSlot, id: RegistryId,
         mode: Mode<'_>) -> Result<Installed, Refusal> {
    let cooked = gun_cook::inventory(player.thread, cook).ok_or(Refusal::NoCookedGun)?;
    // SAFETY: the live player (its hook's), its inventory and world core;
    // the made cooked inventory (its ticket holds a reference); items read
    // as weapons only after their vtables say so; every slot index below 23.
    unsafe {
        let p = player.this;
        let held = p.held_item();
        let registered = match mode {
            Mode::Switch(_, r) | Mode::Replace(_, _, r) => Some(r),
            Mode::Load | Mode::Spawn => None,
        };
        if let Some(r) = registered {
            let (_, gun) = cooked_gun(cooked, slot).ok_or(Refusal::NoCookedGun)?;
            if r.cook != cook || r.gun != ItemId::of(gun) || p.pending_item() != Some(gun) {
                return Err(Refusal::NotPending);
            }
        }
        // Over a borrowed gun: every check of the new gun that the restore
        // does not change, before the restore's first write.
        if let Mode::Replace(_, old, _) = mode {
            if old.own != own || held.map(ItemId::of) != Some(old.gun) || old.id != id {
                return Err(Refusal::NotInHands);
            }
            let (_, gun) = cooked_gun(cooked, slot).ok_or(Refusal::NoCookedGun)?;
            let b = binding(gun.weapon()).ok_or(Refusal::BadAmmo)?;
            if b.indices[..usize::from(b.count)].iter()
                .any(|&from| from >= SLOTS || cooked.slots().at(from as usize).item().is_none()) {
                return Err(Refusal::BadAmmo);
            }
            restore(player, old)?;
        }
        let (inventory, core) = (p.inventory().ok_or(Refusal::NoPlayerState)?, p.world_core().ok_or(Refusal::NoPlayerState)?);
        let own_item = inventory.slots().at(usize::from(own.slot())).item().ok_or(Refusal::NotInHands)?;
        let own_gun = own_item.active_object();
        if read(own_gun.vtable()) != raw::image::WEAPON_VTABLE {
            return Err(Refusal::NotInHands);
        }
        if matches!(mode, Mode::Switch(..)) && held != Some(own_gun) {
            return Err(Refusal::NotInHands);
        }
        // Only the player's own gun is parked in the cooked inventory: a
        // copy's gun there would be handed out later as this copy's.
        if gun_cook::is_made_gun(player.thread, ItemId::of(own_gun)) {
            return Err(Refusal::NotOwnGun);
        }
        let (gun_item, gun) = cooked_gun(cooked, slot).ok_or(Refusal::NoCookedGun)?;
        let (w, ow) = (gun.weapon(), own_gun.weapon());
        // The ammunition (the owner: "your ammo is replaced"): the gun's
        // bound stacks, its selected one first, each into a slot the own
        // gun's ammunition is in (that stack parked in the cooked slot it
        // came from; not a slot the other weapon binds too), then into a free
        // ammunition slot; a stack with no room left stays cooked and the gun
        // binds the ones placed.
        let cooked_binding = binding(w).ok_or(Refusal::BadAmmo)?;
        let count = usize::from(cooked_binding.count);
        let selected = usize::from(cooked_binding.selected);
        let order = |k: usize| match k {
            0 => selected,
            k if k <= selected => k - 1,
            k => k,
        };
        let mut targets = [0u8; MOVES];
        let mut targets_len = 0;
        let other = weapon_in(inventory, own.other()).and_then(|g| binding(g.weapon()));
        let candidates = binding(ow).into_iter().flat_map(|b| b.indices.into_iter().take(usize::from(b.count)))
            .filter(|&slot| AMMO.iter().any(|&a| u32::from(a) == slot))
            .filter(|&slot| !other.is_some_and(|o| o.indices[..usize::from(o.count)].contains(&slot)))
            .map(|slot| slot as u8)
            .chain(AMMO.into_iter().filter(|&slot| inventory.slots().at(usize::from(slot)).item().is_none()));
        for slot in candidates {
            if targets_len < MOVES && !targets[..targets_len].contains(&slot) {
                targets[targets_len] = slot;
                targets_len += 1;
            }
        }
        let placed = count.min(targets_len);
        let mut moved = [None; MOVES];
        for (k, room) in moved.iter_mut().enumerate().take(placed) {
            let from = cooked_binding.indices[order(k)];
            if from >= SLOTS {
                return Err(Refusal::BadAmmo);
            }
            let item = cooked.slots().at(from as usize).item().ok_or(Refusal::BadAmmo)?;
            let to = targets[k];
            let displaced = inventory.slots().at(usize::from(to)).item().map(ItemId::of);
            *room = Some(Moved { item: ItemId::of(item), from: from as u8, to, world: item.world().map(WorldKey::of),
                                 displaced });
        }
        let indices = w.ammo_slots();
        let objects = registry(core, id, gun)?;
        let saved = Saved { core: w.core().map(WorldKey::of),
                            id: registered.map_or_else(|| RegistryId::of(w), |r| r.cooked_id),
                            world: gun_item.world().map(WorldKey::of),
                            bullets: w.bullet_manager().map(BulletManagerId::of) };
        // Nothing written before here (but a replaced gun's restore).
        w.set_core(Some(core));
        id.write(w);
        gun_item.set_world(Some(core));
        w.set_bullet_manager(ow.bullet_manager());
        *w.load_on_initialize() = 0;
        for (k, m) in moved.iter().enumerate() {
            let Some(m) = m else { continue };
            let Some(item) = cooked.slots().at(usize::from(m.from)).item() else { continue };
            let _hold = Hold::new(item);
            match inventory.slots().at(usize::from(m.to)).item() {
                Some(own) => {
                    let _own = Hold::new(own);
                    set(inventory, m.to, item);
                    set(cooked, m.from, own);
                }
                None => {
                    raw::engine_inventory_remove(Some(cooked), u32::from(m.from));
                    set(inventory, m.to, item);
                }
            }
            item.set_world(Some(core));
            if let Some(indices) = indices {
                *indices.at(k).slot() = u32::from(m.to);
            }
        }
        *w.ammo_count() = placed as u8;
        *w.ammo_selected() = 0;
        {
            let (_own, _gun) = (Hold::new(own_item), Hold::new(gun_item));
            set(inventory, own.slot(), gun_item);
            set(cooked, slot.slot(), own_item);
        }
        set_aside(p, ow, cooked, &moved);
        objects.at(usize::from(id.0)).set_item(Some(gun));
        if let Some(r) = registered {
            objects.at(usize::from(r.id.0)).set_item(None);
        }
        match mode {
            Mode::Switch(ammo, _) | Mode::Replace(ammo, _, _) => {
                // A fresh life's state, whatever this copy did before (a kept
                // copy re-used here, a fresh cook in another game: the live
                // 0x1c0ebd31 had seed 1 against a kept copy's): as a spawn's.
                let (place, kit, time) = (read(p.place()), read(p.kit()), read(p.time()));
                new_life(w);
                super::mechanism::reset_weapon(player.thread, w.address(), None);
                // Unworn: its wear is the donor's profile's in a game that
                // saw the death, the static info's in one that joined after
                // (a pickup waiting for its switch is not in the world).
                *gun_item.condition() = 1.0;
                // The rest of the switch tick_active_object is at
                // (0x2D76F0..0x2D7722); the gun in hands was put away first.
                p.set_held_item(Some(gun));
                raw::engine_weapon_set_user(Some(gun), Some(p));
                raw::engine_weapon_initialize(Some(gun));
                seed(w, place, kit, own.slot(), time);
                let capacity = read(w.capacity());
                let (loaded, chamber) = ammo.unwrap_or((capacity, false));
                grant(w, Ammo::grant(capacity, loaded, chamber));
                raw::engine_weapon_activate(Some(gun), 1);
            }
            Mode::Load | Mode::Spawn => {}
        }
        Ok(Installed { cook, own, slot, own_gun: ItemId::of(own_gun), own_wear: Wear::of(read(own_item.condition())),
                       gun: ItemId::of(gun), moved, saved, cooked: cooked_binding, id })
    }
}

/// The registry's entries, when `id` is reserved for `gun`: the game's own
/// ids end below the reserved ones, and the entry is empty or the gun's.
///
/// # Safety
/// `core` is the live world core.
unsafe fn registry(core: raw::CoreWorld, id: RegistryId, gun: raw::Item) -> Result<raw::InventorySlot, Refusal> {
    unsafe { registry_or(core, id, gun, None) }
}

/// [`registry`], the entry also allowed to hold `replaced` (a gun the
/// install restores first).
///
/// # Safety
/// `core` is the live world core.
unsafe fn registry_or(core: raw::CoreWorld, id: RegistryId, gun: raw::Item, replaced: Option<ItemId>)
                      -> Result<raw::InventorySlot, Refusal> {
    unsafe {
        let objects = core.objects().ok_or(Refusal::NoPlayerState)?;
        let end = core.objects_end().ok_or(Refusal::NoPlayerState)?;
        let used = end.address().wrapping_sub(objects.address()) / 4;
        if used > u32::from(RegistryId::RESERVED) {
            return Err(Refusal::RegistryTaken);
        }
        match objects.at(usize::from(id.0)).item() {
            Some(other) if other != gun && Some(ItemId::of(other)) != replaced => Err(Refusal::RegistryTaken),
            _ => Ok(objects),
        }
    }
}

/// Registers the cooked gun of `cook` (its `slot`) under `id` (a player's
/// [`Role::Pending`] id) and, as `select` says, makes it `player`'s pending
/// object: the game's switch then holsters the gun in hands and comes to
/// [`install`] (tick_active_object 0x2D76D0). Nothing else of the gun is
/// bound yet: a pending object is only asked whether it may be held
/// (vtable+0, a weapon's 0x301CA0 says yes) and its id saved (0x2DB196).
pub fn register_pending(player: &Player<'_>, cook: CookId, slot: WeaponSlot, id: RegistryId, select: Select)
                        -> Result<Registered, Refusal> {
    let cooked = gun_cook::inventory(player.thread, cook).ok_or(Refusal::NoCookedGun)?;
    // SAFETY: the live player and its world core; the made cooked
    // inventory, its gun read as a weapon after its vtable.
    unsafe {
        let p = player.this;
        let core = p.world_core().ok_or(Refusal::NoPlayerState)?;
        let (_, gun) = cooked_gun(cooked, slot).ok_or(Refusal::NoCookedGun)?;
        let objects = registry(core, id, gun)?;
        let w = gun.weapon();
        let cooked_id = RegistryId::of(w);
        id.write(w);
        objects.at(usize::from(id.0)).set_item(Some(gun));
        if select == Select::Now {
            p.set_pending_item(Some(gun));
        }
        Ok(Registered { cook, slot, gun: ItemId::of(gun), id, cooked_id })
    }
}

/// Undoes [`register_pending`]: the id's entry emptied, the gun's id as
/// cooked, and the player's pending object, when it is still the gun, the
/// held one (no switch: the gun in hands is drawn again).
pub fn unregister_pending(player: &Player<'_>, registered: &Registered) {
    // SAFETY: the live player and its world core; the gun compared with the
    // registered address before it is written through.
    unsafe {
        let p = player.this;
        if let Some(objects) = p.world_core().and_then(|core| core.objects()) {
            let entry = objects.at(usize::from(registered.id.0));
            if entry.item().map(ItemId::of) == Some(registered.gun) {
                entry.set_item(None);
            }
        }
        if p.pending_item().map(ItemId::of) == Some(registered.gun) {
            p.set_pending_item(p.held_item());
        }
        let gun = gun_cook::inventory(player.thread, registered.cook)
            .and_then(|cooked| cooked_gun(cooked, registered.slot))
            .filter(|&(_, g)| ItemId::of(g) == registered.gun);
        if let Some((_, gun)) = gun {
            registered.cooked_id.write(gun.weapon());
        }
    }
}

impl Player<'_> {
    /// What set_input does when the input's actions change, as a weapon key's
    /// press does (0x2D8995..0x2D899D): m_need_to_select_animations (+33Eh)
    /// set, so this tick's tick_animations (0x2D8EF1..0x2D8F42) runs
    /// select_animations 0x2D9690 and with it tick_active_object 0x2D7650:
    /// the held gun sees the new pending object now and starts its hide.
    /// Without it (the pickup's command is filtered out of the actions, so
    /// they do not change) nothing looked at the switch until the next
    /// animation event or input change: the holster began about a second
    /// late, or at a shot.
    pub fn select_animations_now(&self) {
        // SAFETY: the live player's own flag (a byte of its simulation state).
        unsafe { *self.this.need_to_select_animations() = 1 };
    }

    /// Clears `mask`'s bits of the actions set_input copied (+330h), what the
    /// held weapon's tick reads this tick (its fire 0x20 and reload 0x40:
    /// weapon_core 0x2E0E87..0x2E0EA1 reads user+32Ch+4 bits 5 and 6).
    pub fn suppress_actions(&self, mask: u32) {
        // SAFETY: the live player's own input action mask.
        unsafe { *self.this.actions() &= !mask };
    }

    /// Whether its pending object is `registered`'s gun.
    pub fn pending_is(&self, registered: &Registered) -> bool {
        // SAFETY: the live player's pending object, compared only.
        unsafe { self.this.pending_item().map(ItemId::of) == Some(registered.gun) }
    }
}

/// A weapon's ammunition binding (+5ACh's first +5B0h indices, +5B1h);
/// None when it binds more than [`MOVES`], or the selected one is past them.
///
/// # Safety
/// `w` is a live weapon.
unsafe fn binding(w: raw::Weapon) -> Option<Binding> {
    unsafe {
        let (count, selected) = (read(w.ammo_count()), read(w.ammo_selected()));
        if usize::from(count) > MOVES || (count > 0 && selected >= count) {
            return None;
        }
        let mut indices = [0u32; MOVES];
        if count > 0 {
            let at = w.ammo_slots()?;
            for (n, index) in indices.iter_mut().enumerate().take(usize::from(count)) {
                *index = read(at.at(n).slot());
            }
        }
        Some(Binding { indices, count, selected })
    }
}

/// A picked gun's state as a spawn into another kit leaves a weapon's
/// (patch_026g.py's kit_state_hook: `KIT_STATE_FIELDS` and +5A4h, before
/// the initialize), so that every game's copy, re-used or fresh, starts the
/// pick alike. The magazine and chamber are granted after.
///
/// # Safety
/// `w` is a live weapon.
unsafe fn new_life(w: raw::Weapon) {
    unsafe {
        *w.last_tick() = u32::MAX;
        *w.ammo_switch_time() = u32::MAX;
        *w.ammo_selected() = 0;
        *w.next_ammo() = 0;
        *w.loaded() = 0;
        *w.fire_queue() = 0;
        *w.aimed() = 0;
        *w.state_5ec() = 6;
        *w.chamber() = 0;
        *w.auto_reload() = 0;
        super::world::write_floats::<4>(w.recoil(), [0.0; 4]);
        *w.state_60c() = u32::MAX;
    }
}

/// The kit's two guns as a new life leaves them, and as a fresh pick is
/// ([`new_life`], and a Metro gun's pressure and heat).
///
/// # Safety
/// `inventory` is live, its guns in no use (their player out of the world).
pub(super) unsafe fn renew_guns(thread: &Thread, inventory: raw::Inventory) {
    for slot in [WeaponSlot::First, WeaponSlot::Second] {
        unsafe {
            if let Some(gun) = weapon_in(inventory, slot) {
                let w = gun.weapon();
                new_life(w);
                super::mechanism::reset_weapon(thread, w.address(), None);
            }
        }
    }
}

/// A picked gun's random state as the spawn's weapon_random_hook sets a
/// spawned kit's (after the initialize): from the picker's place, kit, the
/// weapon slot and the switch's time, in 1..2^31-2.
///
/// # Safety
/// `w` is a live weapon.
unsafe fn seed(w: raw::Weapon, place: u8, kit: u8, slot: u8, time: u32) {
    unsafe { *w.random_state() = weapon_pickup::spawn_seed(place, kit, slot, time) };
}

/// The granted magazine (and chamber) and reserve: the retained stack holds
/// the reserve, any other bound stack none.
///
/// # Safety
/// `w` is the installed live gun, initialized (its +538h bound).
unsafe fn grant(w: raw::Weapon, ammo: Ammo) {
    unsafe {
        *w.loaded() = ammo.loaded.min(read(w.capacity()));
        if read(w.has_chamber()) != 0 {
            *w.chamber() = u8::from(ammo.chamber);
        }
        let retained = w.retained_ammo();
        let count = usize::from(read(w.ammo_count())).min(MOVES);
        let Some(indices) = w.ammo_slots() else { return };
        let Some(inventory) = retained.and_then(|r| r.inventory()) else { return };
        for n in 0..count {
            let slot = read(indices.at(n).slot());
            if slot >= SLOTS {
                continue;
            }
            if let Some(stack) = inventory.slots().at(slot as usize).item() {
                *stack.count() = if Some(stack) == retained { ammo.reserve } else { 0 };
            }
        }
        *inventory.weight_dirty() = 1;
    }
}

/// The own kit a pick sets aside is neither charged nor refunded (the
/// owner, 2026-11-02): its counts are no game's own. Hidden, they are the
/// same in every game, whatever each had (a late joiner installs the pick
/// over its own made-up objects): the own gun with no magazine and no
/// chambered round, each own stack as the kit gives it (its slot word's
/// allowance, none for no item), so the crate charges nothing for them.
///
/// # Safety
/// `player` is live; `own_gun` its own weapon and `moved`'s own stacks in
/// `cooked` as the install just placed them.
unsafe fn set_aside(player: raw::Player, own_gun: raw::Weapon, cooked: raw::Inventory, moved: &[Option<Moved>; MOVES]) {
    unsafe {
        *own_gun.loaded() = 0;
        *own_gun.chamber() = 0;
        for m in moved.iter().flatten() {
            let Some(stack) = cooked.slots().at(usize::from(m.from)).item().filter(|&i| Some(ItemId::of(i)) == m.displaced)
            else { continue };
            *stack.count() = kit_allowance(player, m.to);
        }
    }
}

/// The rounds `player`'s kit gives its slot `slot` (its slot word's
/// allowance; none for no item): synced, the same in every game.
///
/// # Safety
/// `player` is live.
unsafe fn kit_allowance(player: raw::Player, slot: u8) -> u16 {
    unsafe {
        let kit = usize::from(read(player.kit()));
        let Some(profile) = player.profile().filter(|_| kit < 3) else { return 0 };
        let word = profile.kit_slots().at(kit).slots().at(usize::from(slot));
        if read(word.item()) == NO_ITEM { 0 } else { read(word.allowance()) }
    }
}

/// A loaded record's own wear onto the own gun `installed` hides (a late
/// joiner's or a resync's install went over its own made-up gun): what the
/// pick's end gives back.
pub fn set_own_wear(player: &Player<'_>, installed: &Installed, own: Wear) {
    let Some(cooked) = gun_cook::inventory(player.thread, installed.cook) else { return };
    // SAFETY: the made cooked inventory; the own gun compared with the
    // install's before it is written.
    unsafe {
        let Some(item) = cooked.slots().at(usize::from(installed.slot.slot())).item() else { return };
        if ItemId::of(item.active_object()) == installed.own_gun {
            *item.condition() = own.condition();
        }
    }
}

/// At the end of a pick (base_player::remove(1), before its unload,
/// inventory::unload_to_profile 0x2FD2D0: each weapon's magazine and
/// chamber into its retained stack, then each ammunition slot's count onto
/// the profile item of the kit's slot word): the own kit set aside comes
/// back as the kit gives it, neither charged nor refunded, in every game
/// alike, whatever item is where (restored, or a restore refused): the gun
/// in the pick's slot with no magazine and no chambered round (its wear the
/// record's), each slot an own stack was set aside from at its kit
/// allowance ([`set_aside`]'s), each slot only a borrowed stack went into
/// empty. The respawn's setup gives the new life's kit from the store.
pub fn give_back_the_kit(player: &Player<'_>, installed: &Installed, own: Option<Wear>) {
    // SAFETY: the live player's inventory at remove's entry; an item read
    // as a weapon only after its vtable says so; counts written in place.
    unsafe {
        let Some(inventory) = player.this.inventory() else { return };
        if let Some(gun) = weapon_in(inventory, installed.own) {
            *gun.weapon().loaded() = 0;
            *gun.weapon().chamber() = 0;
            // The own gun's wear as the record keeps it (the unload adds it
            // to the profile item, 0x2FD375), whatever gun is there.
            if let Some(own) = own {
                *gun.inventory_item().condition() = own.condition();
            }
        }
        for m in installed.moved.iter().flatten() {
            if let Some(item) = inventory.slots().at(usize::from(m.to)).item() {
                *item.count() = if m.displaced.is_some() { kit_allowance(player.this, m.to) } else { 0 };
            }
        }
        *inventory.weight_dirty() = 1;
    }
}

/// Puts `installed` back: the own gun in its slot and registry entry, the
/// cooked gun and its ammunition back in the cooked inventory as cooked.
/// The held object is left as it is (the caller's: remove deactivates it,
/// the native reader switches it). Refused before any write when the slots
/// do not hold what the install put there.
pub fn restore(player: &Player<'_>, installed: &Installed) -> Result<(), Refusal> {
    // SAFETY: as install; every item is compared with what the install
    // recorded before it is used.
    unsafe {
        let Restorable { cooked, inventory, core, gun_item, own_item, gun } = restorable(player, installed)?;
        let own_bullets = own_item.active_object().weapon().bullet_manager();
        let objects = core.objects().ok_or(Refusal::NoPlayerState)?;
        let w = gun.weapon();
        let indices = w.ammo_slots();
        // Nothing written before here.
        {
            let (_own, _gun) = (Hold::new(own_item), Hold::new(gun_item));
            set(inventory, installed.own.slot(), own_item);
            set(cooked, installed.slot.slot(), gun_item);
        }
        for m in installed.moved.iter().flatten() {
            let Some(item) = inventory.slots().at(usize::from(m.to)).item() else { continue };
            let _hold = Hold::new(item);
            match cooked.slots().at(usize::from(m.from)).item() {
                Some(own) => {
                    let _own = Hold::new(own);
                    set(cooked, m.from, item);
                    set(inventory, m.to, own);
                }
                None => {
                    raw::engine_inventory_remove(Some(inventory), u32::from(m.to));
                    set(cooked, m.from, item);
                }
            }
            item.set_world(world_of(m.world, core));
        }
        let binding = installed.cooked;
        if let Some(indices) = indices {
            for (n, &index) in binding.indices.iter().enumerate().take(usize::from(binding.count)) {
                *indices.at(n).slot() = index;
            }
        }
        *w.ammo_count() = binding.count;
        *w.ammo_selected() = binding.selected;
        let entry = objects.at(usize::from(installed.id.0));
        if entry.item() == Some(gun) {
            entry.set_item(None);
        }
        let saved = installed.saved;
        w.set_core(world_of(saved.core, core));
        saved.id.write(w);
        gun_item.set_world(world_of(saved.world, core));
        w.set_bullet_manager(bullets_of(saved.bullets, own_bullets));
        Ok(())
    }
}

/// What [`restore`] moves, checked to be what the install put there.
struct Restorable {
    cooked: raw::Inventory,
    inventory: raw::Inventory,
    core: raw::CoreWorld,
    gun_item: raw::Item,
    own_item: raw::Item,
    gun: raw::Item,
}

/// [`restore`]'s checks, no write.
fn restorable(player: &Player<'_>, installed: &Installed) -> Result<Restorable, Refusal> {
    let cooked = gun_cook::inventory(player.thread, installed.cook).ok_or(Refusal::NoCookedGun)?;
    // SAFETY: the live player, its inventory and core; the made cooked
    // inventory; items compared with what the install recorded.
    unsafe {
        let p = player.this;
        let (inventory, core) = (p.inventory().ok_or(Refusal::NoPlayerState)?, p.world_core().ok_or(Refusal::NoPlayerState)?);
        let gun_item = inventory.slots().at(usize::from(installed.own.slot())).item().ok_or(Refusal::Changed)?;
        let own_item = cooked.slots().at(usize::from(installed.slot.slot())).item().ok_or(Refusal::Changed)?;
        let (gun, own_gun) = (gun_item.active_object(), own_item.active_object());
        if ItemId::of(gun) != installed.gun || ItemId::of(own_gun) != installed.own_gun {
            return Err(Refusal::Changed);
        }
        for m in installed.moved.iter().flatten() {
            if inventory.slots().at(usize::from(m.to)).item().map(ItemId::of) != Some(m.item)
                || cooked.slots().at(usize::from(m.from)).item().map(ItemId::of) != m.displaced {
                return Err(Refusal::Changed);
            }
        }
        Ok(Restorable { cooked, inventory, core, gun_item, own_item, gun })
    }
}

/// Every check [`install`] makes, for the pickup's command: the switch it
/// waits for then cannot be refused (unless the slots changed meanwhile:
/// a defensive refusal). `ids` the slot's and the pending registry ids;
/// `replacing` the borrowed gun held in the slot, if any.
pub fn can_install(player: &Player<'_>, own: WeaponSlot, cook: CookId, slot: WeaponSlot, ids: (RegistryId, RegistryId),
                   replacing: Option<&Installed>) -> Result<(), Refusal> {
    // SAFETY: the live player's held and pending objects, compared only.
    if unsafe { player.this.pending_item() != player.this.held_item() } {
        return Err(Refusal::NotInHands);
    }
    checks(player, own, cook, slot, ids, replacing)
}

/// [`can_install`]'s checks but the pending object's: what the switch
/// makes sure of again before it puts the gun in hands away.
fn checks(player: &Player<'_>, own: WeaponSlot, cook: CookId, slot: WeaponSlot, ids: (RegistryId, RegistryId),
          replacing: Option<&Installed>) -> Result<(), Refusal> {
    let cooked = gun_cook::inventory(player.thread, cook).ok_or(Refusal::NoCookedGun)?;
    // SAFETY: as install, reads only.
    unsafe {
        let p = player.this;
        let (inventory, core) = (p.inventory().ok_or(Refusal::NoPlayerState)?, p.world_core().ok_or(Refusal::NoPlayerState)?);
        let (_, gun) = cooked_gun(cooked, slot).ok_or(Refusal::NoCookedGun)?;
        registry_or(core, ids.0, gun, replacing.map(|old| old.gun))?;
        registry(core, ids.1, gun)?;
        let held = p.held_item();
        let own_item = inventory.slots().at(usize::from(own.slot())).item().ok_or(Refusal::NotInHands)?;
        let own_gun = own_item.active_object();
        if read(own_gun.vtable()) != raw::image::WEAPON_VTABLE || held != Some(own_gun) {
            return Err(Refusal::NotInHands);
        }
        if replacing.is_none() && gun_cook::is_made_gun(player.thread, ItemId::of(own_gun)) {
            return Err(Refusal::NotOwnGun);
        }
        if let Some(old) = replacing {
            if old.own != own || old.gun != ItemId::of(own_gun) || old.id != ids.0 {
                return Err(Refusal::NotInHands);
            }
            restorable(player, old)?;
        }
        let b = binding(gun.weapon()).ok_or(Refusal::BadAmmo)?;
        if b.indices[..usize::from(b.count)].iter()
            .any(|&from| from >= SLOTS || cooked.slots().at(from as usize).item().is_none()) {
            return Err(Refusal::BadAmmo);
        }
        Ok(())
    }
}

/// A weapon key while a pickup waits for its switch is ignored: the
/// registered gun the pending object again and `slot` the inventory's
/// selected slot (+170h, which inventory::action set for the key: left, a
/// later key for that slot would be skipped as already selected, 0x2FCAE5).
pub fn select_pending(player: &Player<'_>, registered: &Registered, slot: WeaponSlot) {
    // SAFETY: the live player, its world core's registry entry compared
    // with the registered gun before it is used.
    unsafe {
        let p = player.this;
        let Some(objects) = p.world_core().and_then(|core| core.objects()) else { return };
        let Some(gun) = objects.at(usize::from(registered.id.0)).item().filter(|&g| ItemId::of(g) == registered.gun) else { return };
        p.set_pending_item(Some(gun));
        if let Some(inventory) = p.inventory() {
            *inventory.selected_slot() = u32::from(slot.slot());
        }
    }
}

/// A saved world back as a handle: none, or this core (the only world a
/// cooked gun's items can have been given).
fn world_of(saved: Option<WorldKey>, core: raw::CoreWorld) -> Option<raw::CoreWorld> {
    (saved == Some(WorldKey::of(core))).then_some(core)
}

/// A saved bullet manager back as a handle: none, or the own gun's (the only
/// one a cooked gun can have been given: the install's; a roster weapon's,
/// 0x2D7570, is the core's, as the own gun's).
fn bullets_of(saved: Option<BulletManagerId>, own: Option<raw::BulletManager>) -> Option<raw::BulletManager> {
    own.filter(|&own| saved == Some(BulletManagerId::of(own)))
}

/// An ammunition's id and its config in bags, as the lobby reads them
/// (0x289EB2..0x289EF3: its dictionary entry's config,
/// parameters/clip_size and parameters/required_bags, integers).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AmmoKind {
    pub dict_id: u16,
    /// None: the config has no usable clip_size and required_bags.
    pub bags: Option<AmmoBags>,
}

/// `stack`'s [`AmmoKind`]; None without a dictionary entry or config.
///
/// # Safety
/// `stack` is a live inventory item.
unsafe fn ammo_kind(stack: raw::Item) -> Option<AmmoKind> {
    unsafe {
        let entry = stack.entry()?;
        let parameters = || -> Result<AmmoBags, ConfigError> {
            let root = entry.config().and_then(|c| c.root()).ok_or(ConfigError::Missing)?;
            let parameters = ConfigValue::read(root)?.table()?.required(c"parameters")?.table()?;
            let integer = |key: &CStr| parameters.required(key).and_then(ConfigValue::integer);
            AmmoBags::parse(integer(c"clip_size")?, integer(c"required_bags")?).ok_or(ConfigError::WrongType)
        };
        Some(AmmoKind { dict_id: read(entry.dict_id()), bags: parameters().ok() })
    }
}

/// One borrowed stack at the crate: its slot, its ammunition, its count,
/// the gun's magazine and chamber when it is the gun's loaded stack, and
/// its refill (none: not the loaded stack, or its ammunition's config has no
/// bags: left as it is).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StackRefill {
    pub slot: u8,
    pub ammo: AmmoKind,
    pub before: u16,
    pub held: Option<(u8, bool)>,
    pub refill: Option<Refill>,
}

impl StackRefill {
    /// The count the crate leaves the stack at.
    pub fn after(&self) -> u16 {
        self.refill.map_or(self.before, |r| r.target)
    }
}

/// One ammunition of the picker's own gun in its kit: the slot, its
/// allowance (rounds) and its kind. Their bags are the weapon slot's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnAmmo {
    pub slot: u8,
    pub rounds: u16,
    pub ammo: AmmoKind,
}

/// The crate's view of a borrowed gun: its weapon slot's own ammunition in
/// the kit and its stacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crate {
    pub own: [Option<OwnAmmo>; MOVES],
    pub stacks: [Option<StackRefill>; MOVES],
}

/// The borrowed gun's stacks and what the crate refills them to
/// ([`weapon_pickup::crate_refill`]). The lobby gave the weapon slot its
/// bags as whole clips of the own gun's ammunition, into its ammunition
/// slots (process_default_relocate_item 0x289DD0..0x28A1E6, or the ammo
/// window), which the kit keeps as each slot's allowance: the weapon slot's
/// bags are those of the own gun's bound slots (its binding, still the
/// picker's slot indices while it is parked), each `allowance x
/// required_bags / clip_size` of the own ammunition there. The borrowed
/// gun's loaded stack is filled to those bags in its own ammunition, the
/// magazine and chamber inside; its other stacks are left.
///
/// # Safety
/// `player` is live.
unsafe fn borrowed_stacks(player: &Player<'_>, installed: &Installed) -> Crate {
    let mut out = Crate { own: [None; MOVES], stacks: [None; MOVES] };
    let Some(cooked) = gun_cook::inventory(player.thread, installed.cook) else { return out };
    unsafe {
        let p = player.this;
        let (Some(inventory), Some(profile)) = (p.inventory(), p.profile()) else { return out };
        let kit = read(p.kit());
        if kit >= 3 {
            return out;
        }
        let Some(item) = inventory.slots().at(usize::from(installed.own.slot())).item() else { return out };
        let gun = item.active_object();
        let own_gun = cooked.slots().at(usize::from(installed.slot.slot())).item().map(|i| i.active_object());
        if ItemId::of(gun) != installed.gun || own_gun.map(ItemId::of) != Some(installed.own_gun) {
            return out;
        }
        out.own = own_ammo(profile, kit, inventory, cooked, own_gun, installed);
        let bags = out.own.iter().flatten().filter_map(|o| o.ammo.bags.map(|b| b.bags(o.rounds))).sum();
        let w = gun.weapon();
        let retained = w.retained_ammo();
        let magazine = (read(w.loaded()), read(w.has_chamber()) != 0 && read(w.chamber()) != 0);
        for (room, m) in out.stacks.iter_mut().zip(installed.moved.iter()) {
            let Some(m) = m else { continue };
            let Some(stack) = inventory.slots().at(usize::from(m.to)).item() else { continue };
            if ItemId::of(stack) != m.item {
                continue;
            }
            let Some(ammo) = ammo_kind(stack) else { continue };
            let held = (retained == Some(stack)).then_some(magazine);
            let before = read(stack.count());
            let refill = held.zip(ammo.bags).map(|(held, b)| weapon_pickup::crate_refill(bags, b, before, held));
            *room = Some(StackRefill { slot: m.to, ammo, before, held, refill });
        }
    }
    out
}

/// The weapon slot's own ammunition in the kit (`kit` of `profile`): for
/// each slot the own gun binds, the kit's allowance there and its stack's
/// kind (the own stack, parked in the cooked inventory where a borrowed one
/// is). Its bags are the weapon slot's.
///
/// # Safety
/// `inventory` and `cooked` are live, `own_gun` the parked own gun of `installed`.
unsafe fn own_ammo(profile: raw::PlayerProfile, kit: u8, inventory: raw::Inventory, cooked: raw::Inventory,
                   own_gun: Option<raw::Item>, installed: &Installed) -> [Option<OwnAmmo>; MOVES] {
    let mut own = [None; MOVES];
    unsafe {
        let words = profile.kit_slots().at(usize::from(kit)).slots();
        let own_binding = own_gun.and_then(|g| binding(g.weapon()));
        for (room, &slot) in own.iter_mut().zip(own_binding.iter().flat_map(|b| &b.indices[..usize::from(b.count)])) {
            let Some(slot) = AMMO.into_iter().find(|&a| u32::from(a) == slot) else { continue };
            let word = words.at(usize::from(slot));
            let rounds = read(word.allowance());
            if read(word.item()) == NO_ITEM || rounds == 0 {
                continue;
            }
            let stack = match installed.moved.iter().flatten().find(|m| m.to == slot) {
                Some(m) => cooked.slots().at(usize::from(m.from)).item().filter(|&i| Some(ItemId::of(i)) == m.displaced),
                None => inventory.slots().at(usize::from(slot)).item(),
            };
            *room = stack.and_then(|s| ammo_kind(s)).map(|ammo| OwnAmmo { slot, rounds, ammo });
        }
    }
    own
}

/// [`Mode::Spawn`]'s state of the gun `installed` just placed, before the
/// spawn takes it in hand: a fresh life's fields ([`new_life`]), unworn, its
/// magazine loaded by its own initialize (+5F4h, as setup_from_profile marks
/// a kit's guns, 0x2FCBEC) from its loaded stack, which holds the weapon
/// slot's bags in its rounds ([`weapon_pickup::crate_refill`] of an empty
/// stack: what the crate fills it to, the magazine inside). The rest of its
/// stacks hold none. Every count is synced (the kit, the configs): the same
/// in every game.
fn spawned(player: &Player<'_>, installed: &Installed) {
    let Some(cooked) = gun_cook::inventory(player.thread, installed.cook) else { return };
    // SAFETY: the live player at its spawn, its inventory and profile; the
    // made cooked inventory; the gun and stacks compared with what the
    // install placed before they are written.
    unsafe {
        let p = player.this;
        let (Some(inventory), Some(profile)) = (p.inventory(), p.profile()) else { return };
        let kit = read(p.kit());
        let Some(item) = inventory.slots().at(usize::from(installed.own.slot())).item() else { return };
        let gun = item.active_object();
        if ItemId::of(gun) != installed.gun || kit >= 3 {
            return;
        }
        let w = gun.weapon();
        new_life(w);
        *item.condition() = 1.0;
        *w.load_on_initialize() = 1;
        let own_gun = cooked.slots().at(usize::from(installed.slot.slot())).item().map(|i| i.active_object());
        let bags: u32 = own_ammo(profile, kit, inventory, cooked, own_gun, installed).iter().flatten()
            .filter_map(|o| o.ammo.bags.map(|b| b.bags(o.rounds))).sum();
        // The selected stack (the install binds it first) is the one the
        // initialize loads from (+5ACh's entry +5B1h, 0x2E2AA3).
        for (k, m) in installed.moved.iter().enumerate() {
            let Some(m) = m else { continue };
            let Some(stack) = inventory.slots().at(usize::from(m.to)).item().filter(|&s| ItemId::of(s) == m.item)
            else { continue };
            *stack.count() = match (k, ammo_kind(stack).and_then(|a| a.bags)) {
                (0, Some(b)) => weapon_pickup::crate_refill(bags, b, 0, (0, false)).target,
                _ => 0,
            };
        }
        *inventory.weight_dirty() = 1;
    }
}

/// A stack of an inventory slot: its ammunition's dictionary id (none: no
/// entry) and its count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StackSeen {
    pub dict_id: Option<u16>,
    pub count: u16,
}

/// What the install placed, for the log: each borrowed stack in the
/// picker's `slot` (from the cooked inventory's `from`), and the own stack
/// parked from that slot in the cooked `from`, if one was there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    pub slot: u8,
    pub from: u8,
    pub stack: StackSeen,
    pub parked: Option<StackSeen>,
}

/// # Safety
/// `item` is a live inventory item.
unsafe fn seen(item: raw::Item) -> StackSeen {
    unsafe { StackSeen { dict_id: item.entry().map(|e| read(e.dict_id())), count: read(item.count()) } }
}

impl Installed {
    /// The stacks it placed as they are now in `player`'s inventory and the
    /// cooked one (a slot that no longer holds what it placed: none).
    pub fn placed(&self, player: &Player<'_>) -> [Option<Placed>; MOVES] {
        let mut out = [None; MOVES];
        let cooked = gun_cook::inventory(player.thread, self.cook);
        // SAFETY: the live player's inventory and the made cooked one; each
        // item compared with what the install placed before it is read.
        unsafe {
            let Some(inventory) = player.this.inventory() else { return out };
            for (room, m) in out.iter_mut().zip(self.moved.iter()) {
                let Some(m) = m else { continue };
                let Some(stack) = inventory.slots().at(usize::from(m.to)).item().filter(|&i| ItemId::of(i) == m.item)
                else { continue };
                let parked = cooked.and_then(|c| c.slots().at(usize::from(m.from)).item())
                    .filter(|&own| Some(ItemId::of(own)) == m.displaced)
                    .map(|own| seen(own));
                *room = Some(Placed { slot: m.to, from: m.from, stack: seen(stack), parked });
            }
        }
        out
    }
}

/// Whether a borrowed stack is below what the crate refills it to.
pub fn reserve_low(player: &Player<'_>, installed: &Installed) -> bool {
    // SAFETY: the live player.
    unsafe { borrowed_stacks(player, installed) }.stacks.iter().flatten().any(|s| s.after() > s.before)
}

/// The crate's use: each borrowed stack to what [`borrowed_stacks`] says,
/// free (nobody's storage), and the real inventory's weight marked to be
/// summed again (the native resupply marks its view's). What it did, for
/// the log.
pub fn refill(player: &Player<'_>, installed: &Installed) -> Crate {
    // SAFETY: the live player's inventory and its borrowed stacks (each
    // compared with what the install placed in its slot).
    unsafe {
        let stacks = borrowed_stacks(player, installed);
        let Some(inventory) = player.this.inventory() else { return stacks };
        for s in stacks.stacks.iter().flatten() {
            if let Some(stack) = inventory.slots().at(usize::from(s.slot)).item() {
                *stack.count() = s.after();
            }
        }
        *inventory.weight_dirty() = 1;
        stacks
    }
}

/// The crate's inventory view (our room's copy, handed to the native resupply).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View(raw::Inventory);

static VIEW: Lock<raw::InventoryStorage> = Lock::new(raw::InventoryStorage::zeroed());

/// A copy of `player`'s inventory (188h) with, for each install, its own
/// gun in its slot and its own parked stacks where the picked ones are (a
/// free slot's empty): the loadout the profile names, what
/// resupply_from_profile and check_resupply read (slots +10Ch..+167h; they
/// write +184h only).
pub fn crate_view(player: &Player<'_>, installs: &[Option<Installed>; 2], thread: &Thread) -> Option<View> {
    let mut own = [None; 2];
    for (room, installed) in own.iter_mut().zip(installs) {
        let Some(installed) = installed else { continue };
        let cooked = gun_cook::inventory(thread, installed.cook)?;
        // SAFETY: the made cooked inventory; the own gun's item compared
        // before it is used.
        let item = unsafe { cooked.slots().at(usize::from(installed.slot.slot())).item() }?;
        if ItemId::of(unsafe { item.active_object() }) != installed.own_gun {
            return None;
        }
        *room = Some((cooked, item, *installed));
    }
    // SAFETY: the live inventory, 188h bytes of it copied into our room; the
    // own items checked above, the parked stacks compared with the install's.
    unsafe {
        let inventory = player.this.inventory()?;
        Some(VIEW.with(thread, |room| {
            let view = room.handle();
            core::ptr::copy_nonoverlapping(inventory.address() as usize as *const u8, view.address() as usize as *mut u8,
                                           raw::Inventory::SIZE);
            for (cooked, own_item, installed) in own.iter().flatten() {
                view.slots().at(usize::from(installed.own.slot())).set_item(Some(*own_item));
                // The picker's own stack where a picked one is (the native
                // refill needs an item in every slot the profile names), or none.
                for m in installed.moved.iter().flatten() {
                    let own = cooked.slots().at(usize::from(m.from)).item().filter(|&i| Some(ItemId::of(i)) == m.displaced);
                    view.slots().at(usize::from(m.to)).set_item(own);
                }
            }
            View(view)
        }))
    }
}

// ---- the prompt's reads (stage 2b) -------------------------------------------------------------

/// A gun's model box in model space as the renderer turns it (Y by pi):
/// read once from the cooked gun ([`gun_box`]), the same model resource as
/// the donor's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GunBox {
    pub lo: [f32; 3],
    pub hi: [f32; 3],
}

impl GunBox {
    /// The authored box (min xyz, max xyz) turned as update_render_matrices
    /// 0x15A5B0 turns it: [-maxx, miny, -maxz] .. [-minx, maxy, -minz].
    /// Refused when anything is not finite, the box is inverted or a side is
    /// longer than 4 m.
    pub fn parse(bounds: [f32; 6]) -> Option<GunBox> {
        if !bounds.iter().all(|v| v.is_finite()) {
            return None;
        }
        if (0..3).any(|n| bounds[n] > bounds[n + 3] || bounds[n + 3] - bounds[n] > 4.0) {
            return None;
        }
        let [x0, y0, z0, x1, y1, z1] = bounds;
        Some(GunBox { lo: [-x1, y0, -z1], hi: [-x0, y1, -z0] })
    }
}

/// A dead player's gun as its ragdoll draws it (`carry.weapon`): its world
/// transform (row vectors: a model point p is at p * M) and its model's box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GunPose {
    pub transform: [f32; 16],
    pub model: GunBox,
}

impl GunPose {
    /// Refused when the transform is not finite.
    pub fn at(transform: [f32; 16], model: GunBox) -> Option<GunPose> {
        transform.iter().all(|v| v.is_finite()).then_some(GunPose { transform, model })
    }
}

/// Which of a cooked gun's models this module put in the scene: its body,
/// its scope (the optic's idle model). A model the game put there is never
/// counted ours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::vostok) struct Models(u8);

impl Models {
    pub(in crate::vostok) const NONE: Models = Models(0);
    const BODY: u8 = 1;
    const SCOPE: u8 = 2;

    fn has(self, bit: u8) -> bool {
        self.0 & bit != 0
    }
}

/// weapon::draw's last argument to calculate_locator (float4x4::identity 0x33390).
const IDENTITY: [f32; 16] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];

/// The inverse of a row-vector affine 4x4 (its 3x3 and its place); None when
/// it has none.
fn affine_inverse(m: &[f32; 16]) -> Option<[f32; 16]> {
    let a = |r: usize, c: usize| m[r * 4 + c];
    let cof = |r: usize, c: usize| {
        let (r0, r1, c0, c1) = ((r + 1) % 3, (r + 2) % 3, (c + 1) % 3, (c + 2) % 3);
        a(r0, c0) * a(r1, c1) - a(r0, c1) * a(r1, c0)
    };
    let det = a(0, 0) * cof(0, 0) + a(0, 1) * cof(0, 1) + a(0, 2) * cof(0, 2);
    if !det.is_finite() || det.abs() < 1e-12 {
        return None;
    }
    let mut out = IDENTITY;
    for r in 0..3 {
        for c in 0..3 {
            out[r * 4 + c] = cof(c, r) / det;
        }
    }
    for c in 0..3 {
        out[12 + c] = -(0..3).map(|k| m[12 + k] * out[k * 4 + c]).sum::<f32>();
    }
    out.iter().all(|v| v.is_finite()).then_some(out)
}

/// The bind pose, one inverse of an inverse bind per bone, for an unanimated gun.
///
/// # Safety
/// The caller retains the live skeleton model through this read.
pub(super) unsafe fn bind_pose(model: raw::SceneModel, room: &mut [[f32; 16]]) -> Option<&mut [[f32; 16]]> {
    // SAFETY: the caller's skeleton resource, its contiguous array bounded by both ends.
    let (begin, count) = unsafe {
        let resource = model.render_instance().instance()?.skeleton().original()?;
        let begin = resource.inverse_binds()?;
        (begin, resource.inverse_binds_end()?.index_from(begin)?)
    };
    let bones = room.get_mut(..count).filter(|b| !b.is_empty())?;
    for (n, bone) in bones.iter_mut().enumerate() {
        // SAFETY: one matrix in the checked range above.
        *bone = affine_inverse(&unsafe { floats::<16>(begin.at(n).value()) })?;
    }
    Some(bones)
}

/// The gun of `inventory`'s `slot` drawn alone at `transform`, as
/// weapon::on_show and weapon::draw place a held one (0x243EC7..0x243F37,
/// 0x244F27..0x245012): its model at the transform (added, or moved there
/// as weapon::draw moves a held one each frame),
/// in its bind pose (the bones its model's inverse binds invert, once, when
/// added: no animation of the dead body's is kept), its scope at the scope's
/// locator (calculate_locator 0x243BC0 of +744h with the transform and those
/// bones: the scope's model is in its own frame, at the weapon's origin it
/// would float off the gun). `ours` what it placed before; what is ours now.
/// A model already in the scene that is not ours is the game's: then nothing
/// is placed.
///
/// # Safety
/// `inventory` is a live cooked inventory of ours, its gun the game's in no
/// way (not registered, not in hands).
pub(in crate::vostok) unsafe fn place_lying(thread: Option<&Thread>, inventory: raw::Inventory, slot: WeaponSlot,
                                            reload: weapon_pickup::PairReload, transform: &[f32; 16], ours: Models) -> Models {
    use super::carry_runtime::Scene;
    unsafe {
        let Some((_, gun)) = cooked_gun(inventory, slot) else { return ours };
        let weapon = gun.weapon();
        let (Some(world), Some(model)) = (weapon.world(), weapon.model()) else { return ours };
        let Some(scene) = Scene::of_world(world) else { return ours };
        if !ours.has(Models::BODY) && Scene::has(model) {
            return ours;
        }
        let scope = weapon.optics().and_then(|optics| optics.model())
            .filter(|&scope| ours.has(Models::SCOPE) || !Scene::has(scope));
        // A body placed before, no scope to place: only moved (its bind pose
        // is skinned once; its model's binds, which gave it then, stay).
        if ours.has(Models::BODY) && scope.is_none() {
            Scene::as_world(model);
            scene.present(model, transform);
            // its fitted parts (patch 161) move with it
            if let Some(thread) = thread {
                super::attachments::lie(thread, weapon, &scene, transform, None);
            }
            return ours;
        }
        let mut room = [IDENTITY; super::draw::MAX_BONES];
        let Some(bones) = bind_pose(model, &mut room) else { return ours };
        if thread.is_some_and(|t|
            crate::second_sights::paired(t, super::second_sight::WeaponId(weapon.address())))
        {
            crate::second_sights::pose_pair(bones, reload, crate::second_sights::PairPose::Dropped);
        }
        let mut now = ours.0;
        Scene::as_world(model);
        scene.present(model, transform);
        if !ours.has(Models::BODY) {
            scene.skin(model, bones);
            now |= Models::BODY;
        }
        // its fitted parts (patch 161), each where it stands in that pose
        if let Some(thread) = thread {
            super::attachments::lie(thread, weapon, &scene, transform, Some(bones));
        }
        if let Some(scope) = scope {
            let mut at = [0.0f32; 16];
            raw::engine_weapon_locator(at.as_mut_ptr(), Some(weapon.scope_locator()), transform.as_ptr(),
                                       bones.as_ptr().cast(), IDENTITY.as_ptr());
            if at.iter().all(|v| v.is_finite()) {
                Scene::as_world(scope);
                scene.present(scope, &at);
                now |= Models::SCOPE;
            }
        }
        Models(now)
    }
}

/// The models of the gun of `inventory`'s `slot` that are `ours` out of the
/// scene (each only while it is in it: a second removal does nothing).
///
/// # Safety
/// As [`place_lying`]'s.
pub(in crate::vostok) unsafe fn remove_lying(thread: Option<&Thread>, inventory: raw::Inventory, slot: WeaponSlot,
                                             ours: Models) {
    use super::carry_runtime::Scene;
    unsafe {
        let Some((_, gun)) = cooked_gun(inventory, slot) else { return };
        let weapon = gun.weapon();
        let Some(scene) = weapon.world().and_then(|world| Scene::of_world(world)) else { return };
        // its fitted parts (patch 161) with the body; without a thread (the
        // inventory's own end) the weapon's release takes them out
        if let Some(thread) = thread
            && ours.has(Models::BODY)
        {
            super::attachments::out_of_scene(thread, weapon, &scene);
        }
        if ours.has(Models::BODY) && let Some(model) = weapon.model() {
            scene.remove(model);
        }
        if ours.has(Models::SCOPE) && let Some(scope) = weapon.optics().and_then(|optics| optics.model()) {
            scene.remove(scope);
        }
    }
}

// ---- a bullet's record ------------------------------------------------------------------------

/// A bullet's record names its weapon by its shooter's slot and the ammo's
/// ordinal in that weapon (bullet::serialize 0x32C0B5, 0x32C0EE; the loader
/// 0x32BDA1, 0x2E2750). After a pickup's swap the slot holds another gun
/// than the one that fired a bullet still in flight: the loader reads the
/// record with that gun. Its quiet byte (+80h) was written and read only for
/// an ammo of more than one pellet (0x32C14B, 0x32BE15), each by its own
/// gun's ammo, so a rifle's bullet loaded with a shotgun in the slot read a
/// byte the record lacks and every record after was misread (the 85a crash:
/// a slot of 0 and an ordinal of 16 into a helmet's null table). Now the
/// byte is always written and read, and an ordinal past the loading gun's
/// ammo is none.
/// `bullet.load_quiet`: the store the hook's span replaces (the struck
/// material, +4Ch), before the read the hook goes on to.
pub fn load_quiet(ctx: &Context<'_>) {
    // SAFETY: the loader's bullet and the material it read (EAX), as the
    // replaced mov [edi+4Ch],eax stores it.
    unsafe {
        if let Some(bullet) = raw::site::bullet_load_quiet::bullet(ctx) {
            bullet.set_surface(raw::site::bullet_load_quiet::surface(ctx));
        }
    }
}

/// `bullet.load_ordinal`: an ammo ordinal (CL) at or past the resolved
/// gun's ammo count (+5B0h) is that count, which 0x2E2750 answers with the
/// gun's own none (+53Ch) instead of reading past its ammo slots.
pub fn clamp_bullet_ordinal(ctx: &mut Context<'_>) {
    let ordinal = (ctx.reg(super::Reg::Ecx) & 0xFF) as u8;
    // SAFETY: the loader's bullet; its weapon item read as a weapon only
    // after its active object's vtable says it is a client weapon.
    let count = unsafe {
        let Some(bullet) = raw::site::bullet_load_ordinal::bullet(ctx) else { return };
        let Some(item) = bullet.weapon_item() else { return };
        let gun = item.active_object();
        if read(gun.vtable()) != raw::image::WEAPON_VTABLE {
            return;
        }
        read(gun.weapon().ammo_count())
    };
    if ordinal > count {
        ctx.set_reg8(super::Reg::Ecx, count);
    }
}

/// A bullet record's length: fixed, the quiet byte always in it (srp-validate's `RECORD`).
const BULLET_RECORD: usize = 69;

/// The record at `bullets.load_record`'s reader, as the loader would read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BulletRecord {
    /// The shooter has a gun in the record's slot: the loader reads it.
    Armed,
    /// Its shooter (+3Fh) has no gun in its slot (+41h): passed over.
    Unarmed { place: u8, slot: u8 },
}

/// `bullets.load_record`: the loader takes the record's shooter by place
/// (0x32BD4E) and reads its slot's item as a gun (0x32BDA1, 0x2E2750), with
/// no check of either. A bullet still in flight when a pickup's swap moved
/// its gun is saved with the gun's new slot (+254h, 0x32C0B5), the cooked
/// inventory's, which the shooter may have empty: the loader read a null gun
/// (the 0x2E2753 crash of 2026-11-17). Such a record is passed over, the
/// reader past it and no bullet made; this game's world then differs from
/// the others' by that bullet until it lands (a resync).
pub fn load_record(ctx: &Context<'_>) -> BulletRecord {
    // SAFETY: the loop's manager and reader; the world's check (patch 87)
    // passed the section, so a whole record is at the cursor and its slot is
    // 7 or 10; the player the loader's own lookup gives, its slot's item
    // read as a weapon only after its active object's vtable says so.
    unsafe {
        let (Some(manager), Some(reader)) =
            (raw::site::bullets_load_record::manager(ctx), raw::site::bullets_load_record::reader(ctx)) else {
            return BulletRecord::Armed;
        };
        let at = reader.cursor();
        let (place, slot) = (read(at.add(63)), read(at.add(65)));
        let armed = manager.engine()
            .and_then(|engine| raw::engine_bullet_player(Some(engine), u32::from(place)))
            .and_then(|player| player.inventory())
            .and_then(|inventory| inventory.slots().at(usize::from(slot)).item())
            .is_some_and(|item| read(item.active_object().vtable()) == raw::image::WEAPON_VTABLE);
        if armed {
            return BulletRecord::Armed;
        }
        reader.set_cursor(at.add(BULLET_RECORD));
        BulletRecord::Unarmed { place, slot }
    }
}

/// The cooked gun of `cook` (its `slot`), for the log.
pub fn gun_id(thread: &Thread, cook: CookId, slot: WeaponSlot) -> Option<ItemId> {
    let inventory = gun_cook::inventory(thread, cook)?;
    // SAFETY: the made cooked inventory, its gun read after its vtable.
    unsafe { cooked_gun(inventory, slot).map(|(_, gun)| ItemId::of(gun)) }
}

impl Registered {
    /// The gun (for the log).
    pub fn gun(&self) -> ItemId {
        self.gun
    }
}

impl Installed {
    /// The registry id and the own gun (for the log).
    pub fn id(&self) -> RegistryId {
        self.id
    }

    pub fn own_gun(&self) -> ItemId {
        self.own_gun
    }

    /// The own gun's wear at the swap: the record keeps it.
    pub fn own_wear(&self) -> Wear {
        self.own_wear
    }
}

/// The model box of the cooked gun of `cook` (its `slot`): its model
/// (weapon+1810h, load_weapon's at the weapon's cook) -> the render
/// reference -> its skeleton instance -> the resource's +108h.
pub fn gun_box(thread: &Thread, cook: CookId, slot: WeaponSlot) -> Option<GunBox> {
    let inventory = gun_cook::inventory(thread, cook)?;
    // SAFETY: the made cooked inventory (its ticket holds it), its gun read
    // as a weapon after its vtable; a client weapon's model is a skeleton
    // model's render instance.
    unsafe {
        let (_, gun) = cooked_gun(inventory, slot)?;
        let resource = gun.weapon().model()?.render_instance().instance()?.skeleton().original()?;
        GunBox::parse(super::world::floats::<6>(resource.bounds()))
    }
}

/// At `carry.weapon` (mt_draw, before the held item's draw): the pose of
/// the gun whose box is `model`, at the transform the site has (EAX). Nothing
/// of the drawn player's objects is read.
pub fn drawn_gun(ctx: &Context<'_>, model: GunBox) -> Option<GunPose> {
    // SAFETY: the site's transform, a live float4x4.
    let transform = unsafe { super::world::floats::<16>(raw::site::carry_weapon::transform(ctx)?.value()) };
    GunPose::at(transform, model)
}

/// A binary config's named table and string types (0.10b configs::enum_types).
const CFG_TABLE: u16 = 3;
const CFG_STRING: u16 = 5;
/// The longest name key kept.
const NAME_KEY: usize = 64;

/// A gun's name key (its config's ui_desc/text_descriptions/name), copied.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct NameKey([u8; NAME_KEY]);

impl NameKey {
    /// No name (the prompt shows the text without it).
    pub const EMPTY: NameKey = NameKey([0; NAME_KEY]);

    pub fn get(&self) -> &CStr {
        CStr::from_bytes_until_nul(&self.0).unwrap_or(c"")
    }
}

/// `table`'s child `key`, when `table` is a named table that has it
/// (engine_cfg_child reads past the end for a missing key: asked first, as
/// fill_items_dictionary_impl asks ui_desc, 0x2864B0).
///
/// # Safety
/// `table` is a live config value.
unsafe fn child(table: raw::EngineCfg, key: &CStr) -> Option<raw::EngineCfg> {
    unsafe {
        if read(table.node_type()) != CFG_TABLE || raw::engine_cfg_has(Some(table), key.as_ptr().cast()) & 0xFF == 0 {
            return None;
        }
        raw::engine_cfg_child(Some(table), key.as_ptr().cast())
    }
}

/// The name key of the cooked gun of `cook` (its `slot`): its dictionary
/// entry's config, ui_desc/text_descriptions/name (fill_items_dictionary_impl
/// 0x2865C9..0x2865E9), when every step is there and the key fits.
pub fn gun_name(thread: &Thread, cook: CookId, slot: WeaponSlot) -> Option<NameKey> {
    let inventory = gun_cook::inventory(thread, cook)?;
    // SAFETY: the made cooked inventory (its ticket holds it), its gun's
    // item, the item's dictionary entry and its config, which the dictionary
    // keeps for the match; each value's type read before its use.
    unsafe {
        let (item, _) = cooked_gun(inventory, slot)?;
        let root = item.entry()?.config()?.root()?;
        let name = child(child(child(root, c"ui_desc")?, c"text_descriptions")?, c"name")?;
        if read(name.node_type()) != CFG_STRING {
            return None;
        }
        let text = super::ui::c_string(name.text(), NAME_KEY)?;
        let mut out = [0u8; NAME_KEY];
        out[..text.to_bytes().len()].copy_from_slice(text.to_bytes());
        Some(NameKey(out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_is_turned_as_the_renderer_turns_it() {
        let identity = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
        let model = GunBox::parse([-0.1, -0.05, -0.4, 0.2, 0.1, 0.6]).unwrap();
        assert_eq!((model.lo, model.hi), ([-0.2, -0.05, -0.6], [0.1, 0.1, 0.4]));
        assert!(GunBox::parse([0.2, 0., 0., 0.1, 1., 1.]).is_none(), "inverted");
        assert!(GunBox::parse([0., 0., 0., 5., 1., 1.]).is_none(), "too long");
        assert!(GunBox::parse([0., 0., f32::NAN, 1., 1., 1.]).is_none());
        let mut broken = identity;
        broken[13] = f32::INFINITY;
        assert!(GunPose::at(identity, model).is_some() && GunPose::at(broken, model).is_none());
    }
}

/// A player's animation tree as `pickup.animation_restored` finds it
/// (base_player::deserialize after deserialize_state 0x2DB7EE and the held
/// object's read 0x2DB654, before activate 0x2DB80D): restored from this
/// game's own history, whose tree keeps the object addresses capture_state
/// (0x395AF0) cloned at that time. The game binds a world's tree itself
/// (resolve_links 0x2DB882: the player for role 0, else the held object)
/// and never this one: the hands' objects are the history's, which a copy
/// installed by a loaded record may not be (`docs/notes/weapon_pickup.md`,
/// "The hands' animation tree").
pub struct RestoredTree<'t> {
    tree: raw::NAryTree,
    held: Option<raw::Item>,
    player: Player<'t>,
}

/// The object in a restored player's hands, a client weapon or weapon core
/// (its vtable one of [`DRIVEN`]): the only object [`RestoredTree::rebind`]
/// binds the tree to.
#[derive(Clone, Copy)]
pub struct HeldObject(raw::Item);

impl HeldObject {
    pub fn id(self) -> ItemId {
        ItemId::of(self.0)
    }
}

/// What a restored tree has of the hands, against the held object.
pub enum TreeHands {
    /// The held object is one of its holders, or nothing is held and it
    /// names nothing for the hands.
    Bound,
    /// Nothing is held (the reader's id resolved to none: a refused
    /// reinstall) while the tree names `names` for the hands. The per-tick
    /// write of the hands' transform skips a null held object (0x2D9030).
    EmptyHands { names: ItemId },
    /// `held` is none of its holders and it has holders of the hands'
    /// role, naming `names` (None: 0): [`RestoredTree::rebind`] binds them.
    Unbound { held: HeldObject, names: Option<ItemId> },
    /// `held` (a client weapon or weapon core) is none of its holders and
    /// it has no holder of the hands' role to bind. `animated`: the held
    /// object's +0Dh, while set the hands' transform is written past the
    /// holders each tick (0x2D9034).
    NoHandsHolder { held: HeldObject, animated: bool },
    /// `held` is none of its holders and of no class whose drivers the tree
    /// can be bound to (only guns' copies change under a registry id): left
    /// as restored.
    HeldNotWeapon { held: ItemId, names: Option<ItemId> },
}

/// The held objects whose classes have the drivers a restored hands tree
/// binds (vtable +8Ch weight_driver 0x2E4300, +90h time_driver 0x2E4380):
/// the exe's only vtables holding the two (its .rdata at 0xA04200 and
/// 0xA11120), the client weapon and the weapon core. Another class's +8Ch
/// and +90h are not those getters (the battery's +90h is an int3).
const DRIVEN: [u32; 2] = [raw::image::WEAPON_VTABLE, raw::image::WEAPON_CORE_VTABLE];

/// The game's role of a tree's own player (a holder's +84h, a node's
/// +5Dh); every other role is the held object's (base_player's resolver
/// 0x2D7D90).
const PLAYER_ROLE: u8 = 0;
/// A node's driver role for none (resolve_links skips it, 0x395801).
const NO_DRIVER: u8 = 0xFF;

/// The tree of a player loaded from this game's own history (None: a world
/// read from the network, which resolve_links binds; or no tree).
pub fn restored_tree<'t>(ctx: &'t Context<'_>) -> Option<RestoredTree<'t>> {
    // SAFETY: the site's typed registers: base_player::deserialize's live
    // player (EBX) and frame (EBP), its fifth argument read once.
    unsafe {
        let player = Player::of(ctx, raw::site::pickup_animation_restored::player(ctx))?;
        let frame = raw::site::pickup_animation_restored::frame(ctx)?;
        if read(frame.resolves()) != 0 {
            return None;
        }
        let tree = player.this.animation_tree()?;
        Some(RestoredTree { tree, held: player.this.held_item(), player })
    }
}

impl<'t> RestoredTree<'t> {
    pub fn player(&self) -> &Player<'t> {
        &self.player
    }

    /// The objects of its holders of the hands' role, in order.
    fn hands_holders(&self) -> impl Iterator<Item = u32> + '_ {
        // SAFETY: the live tree's holders and their count.
        let (holders, count) = unsafe { (self.tree.objects(), read(self.tree.object_count()) as usize) };
        (0..count).filter_map(move |i| {
            // SAFETY: holder i of the live tree's `count`.
            let holder = unsafe { holders?.at(i) };
            // SAFETY: its role and object fields.
            unsafe { (read(holder.role()) != PLAYER_ROLE).then(|| read(holder.object())) }
        })
    }

    /// The tree's hands against the held object.
    pub fn hands(&self) -> TreeHands {
        let names = self.hands_holders().find(|&o| o != 0).map(ItemId::named);
        let Some(held) = self.held else {
            return names.map_or(TreeHands::Bound, |names| TreeHands::EmptyHands { names });
        };
        if self.hands_holders().any(|o| o == held.address()) {
            return TreeHands::Bound;
        }
        // SAFETY: the live held object's vtable and its +0Dh byte.
        let (vtable, animated) = unsafe { (read(held.vtable()), read(held.animated()) != 0) };
        if !DRIVEN.contains(&vtable) {
            return TreeHands::HeldNotWeapon { held: ItemId::of(held), names };
        }
        if self.hands_holders().next().is_none() {
            return TreeHands::NoHandsHolder { held: HeldObject(held), animated };
        }
        TreeHands::Unbound { held: HeldObject(held), names }
    }

    /// Binds the tree's hands to `held` as resolve_links binds a world's
    /// (0x3956E0..0x3958B4), its clips, thresholds and times untouched: each
    /// holder of the hands' role (+80h) and each node posing the hands
    /// (+30h) to `held`, each node's weight and time driver (+8h/+0Ch,
    /// +10h/+14h) to what the held object's vtable +8Ch and +90h give for
    /// its role (none for role 0, untouched for FFh), as base_player's
    /// resolvers 0x2D7D00 and 0x2D7D40 call them. Pointers only, no saved
    /// field: every game's simulation is the same. The fields written.
    pub fn rebind(&self, held: HeldObject) -> u32 {
        let to = held.0.address();
        let mut written = 0;
        // SAFETY: the live tree's holders and its null-terminated node list
        // (no link changed); the held object live, its two virtuals filling
        // a pair each (thiscall, ret 8).
        unsafe {
            if let Some(holders) = self.tree.objects() {
                for i in 0..read(self.tree.object_count()) as usize {
                    let holder = holders.at(i);
                    if read(holder.role()) != PLAYER_ROLE {
                        holder.object().write(to);
                        written += 1;
                    }
                }
            }
            let mut next = self.tree.first_animation();
            while let Some(node) = next {
                if read(node.object_role()) != PLAYER_ROLE {
                    node.animated_object().write(to);
                    written += 1;
                }
                let weight = read(node.weight_driver_role());
                if weight != NO_DRIVER {
                    let mut pair = [0u32; 2];
                    if weight != PLAYER_ROLE {
                        raw::engine_item_weight_driver(Some(held.0), pair.as_mut_ptr(), u32::from(weight - 1));
                    }
                    node.weight_driver_object().write(pair[0]);
                    node.weight_driver_method().write(pair[1]);
                    written += 1;
                }
                let time = read(node.time_driver_role());
                if time != NO_DRIVER {
                    let mut pair = [0u32; 2];
                    if time != PLAYER_ROLE {
                        raw::engine_item_time_driver(Some(held.0), pair.as_mut_ptr(), u32::from(time - 1));
                    }
                    node.time_driver_object().write(pair[0]);
                    node.time_driver_method().write(pair[1]);
                    written += 1;
                }
                next = node.next_animation();
            }
        }
        written
    }
}
