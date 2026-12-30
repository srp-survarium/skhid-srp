//! Patch 229's hooks and the one owner of srp's modifiers (crate::srp_modifiers): the items' rows
//! and the kits they count for. Reached on whatever thread the game makes, links or destroys an
//! item (a cook may make one off the match thread), so the table is behind a lock.
use game_core::hit::HitKind;

use super::{Context, Thread, config::ConfigValue, melee::DealingHit, sync::Lock};
use crate::{
    raw,
    srp_modifiers::{Event, Key, SrpModifier, Table, Values, blast_damage, with_set},
};

/// An armour piece or a booster, by its address: a row's key between its constructor and its
/// destructor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemKey(u32);

/// A kit's modifiers container (a profile's kit), by its address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KitKey(u32);

impl Key for ItemKey {
    fn bucket(self) -> usize {
        self.0.bucket()
    }
}

impl Key for KitKey {
    fn bucket(self) -> usize {
        self.0.bucket()
    }
}

impl KitKey {
    fn of(modifiers: raw::PlayerParamsModifiersContainer) -> KitKey {
        KitKey(modifiers.address())
    }

    /// The player's current kit, the one the game links into, empties and reads.
    fn current(player: raw::Player) -> Option<KitKey> {
        super::medical::kit_modifiers(player).map(KitKey::of)
    }
}

/// Room for every armour piece and booster with an srp modifier alive at once: a match's players'
/// kits (a few such items each), its late joiners', a replay's, with room to spare.
const ROWS: usize = 512;

static TABLE: Lock<Table<ItemKey, KitKey, ROWS>> = Lock::new(Table::new());

fn apply(thread: &Thread, event: Event<ItemKey, KitKey>) {
    TABLE.with(thread, |table| table.apply(event));
}

/// `player`'s current kit's value of `kind`: what the items linked into its lists carry, and what
/// its whole armour set adds (its block's modifier 37, as the match's static info gave it).
pub(super) fn of(thread: &Thread, player: raw::Player, kind: SrpModifier) -> f32 {
    let Some(modifiers) = super::medical::kit_modifiers(player) else { return 0.0 };
    let items = TABLE.with(thread, |table| table.sum(KitKey::of(modifiers), kind));
    // SAFETY: the live player's current kit's modifiers container, its float of modifier 37.
    let set = unsafe { *modifiers.set_srp_modifiers() };
    with_set(items, set, kind)
}

/// An item's srp modifiers: its config's `parameters/<name>`, 0 where it has no such key.
fn values(config: Option<raw::EngineCfg>) -> Values {
    // SAFETY: a constructor's cooked config, alive while its cook makes the item.
    let root = config.and_then(|config| unsafe { ConfigValue::read(config) }.ok());
    let parameters = root.and_then(|root| root.table().ok()?.get(c"parameters").ok()??.table().ok());
    Values::read(|kind| {
        let value = parameters.as_ref().and_then(|table| table.get(kind.name()).ok().flatten());
        value.and_then(|value| value.number().ok()).unwrap_or(0.0)
    })
}

fn made(thread: &Thread, item: Option<raw::Item>, config: Option<raw::EngineCfg>) {
    if let Some(item) = item {
        apply(thread, Event::Made(ItemKey(item.address()), values(config)));
    }
}

/// `srp.armour_made`: armor::armor's entry.
pub fn armour_made(ctx: &Context<'_>) {
    use raw::site::srp_armour_made as site;
    // SAFETY: armor::armor's entry: its frame's two stdcall arguments.
    let (item, config) = unsafe {
        let Some(frame) = site::frame(ctx) else { return };
        (frame.item(), frame.config())
    };
    made(ctx.thread(), item, config);
}

/// `srp.booster_made`: booster::booster's entry.
pub fn booster_made(ctx: &Context<'_>) {
    use raw::site::srp_booster_made as site;
    // SAFETY: booster::booster's entry: EDI the booster it makes, EAX its config.
    let (item, config) = unsafe { (site::booster(ctx), site::config(ctx)) };
    made(ctx.thread(), item, config);
}

fn unmade(thread: &Thread, item: Option<raw::Item>) {
    if let Some(item) = item {
        apply(thread, Event::Unmade(ItemKey(item.address())));
    }
}

/// An item's nodes join the kit in use of who holds it: an armour's (patch 492) and a booster's.
pub(super) fn linked(thread: &Thread, item: Option<raw::Item>, player: Option<raw::Player>) {
    if let (Some(item), Some(kit)) = (item, player.and_then(KitKey::current)) {
        apply(thread, Event::Linked(ItemKey(item.address()), kit));
    }
}

fn emptied(thread: &Thread, kit: Option<KitKey>) {
    if let Some(kit) = kit {
        apply(thread, Event::Emptied(kit));
    }
}

/// A kit record's own modifiers container (+9Ch).
fn record_kit(record: Option<raw::ProfileKitRecord>) -> Option<KitKey> {
    // SAFETY: the live record a site holds; its container is inside it.
    record.map(|record| KitKey::of(unsafe { record.modifiers() }))
}

/// `srp.armour_unmade`: armor::~armor's entry.
pub fn armour_unmade(ctx: &Context<'_>) {
    // SAFETY: the destructor's ECX, its piece.
    unmade(ctx.thread(), unsafe { raw::site::srp_armour_unmade::item(ctx) });
}

/// `srp.booster_unmade`: booster::~booster's entry.
pub fn booster_unmade(ctx: &Context<'_>) {
    // SAFETY: the destructor's ECX, its booster.
    unmade(ctx.thread(), unsafe { raw::site::srp_booster_unmade::item(ctx) });
}

/// `srp.booster_linked`: booster::add_modifiers links the booster's nodes into its holder's kit.
pub fn booster_linked(ctx: &Context<'_>) {
    use raw::site::srp_booster_linked as site;
    // SAFETY: EDI the booster, EAX its holder's player.
    let (item, player) = unsafe { (site::item(ctx), site::player(ctx)) };
    linked(ctx.thread(), item, player);
}

/// The lists of the kit that a player has are made empty: a birth, a round that begins again (patch 519).
pub fn kit_emptied(player: &super::world::Player<'_>) {
    emptied(player.thread(), KitKey::current(player.this));
}

/// `srp.kit_made`: a kit record is made, its lists empty.
pub fn kit_made(ctx: &Context<'_>) {
    // SAFETY: ESI the record.
    let record = unsafe { raw::site::srp_kit_made::record(ctx) };
    emptied(ctx.thread(), record_kit(record));
}

/// `srp.kit_copied`: player_profile::copy_kit emptied the destination's lists.
pub fn kit_copied(ctx: &Context<'_>) {
    // SAFETY: EAX the destination record.
    let record = unsafe { raw::site::srp_kit_copied::record(ctx) };
    emptied(ctx.thread(), record_kit(record));
}

/// What a hit box passes on to another part of the body: of the face's or the brain's share into pain, what the victim's
/// kit leaves (apply_damage's multiplier at 0x33FABE, after it is found above 0 and before the damage is multiplied by it).
/// The hit that is passed on carries the destination's name alone, so it is too late to choose there.
///
/// # Safety
/// `victim` is the live player whose parts these are; `from` and `to` are the parts' own terminated names.
pub(super) unsafe fn head_pain_share(thread: &Thread, victim: raw::Player, from: *const u8, to: *const u8, share: f32) -> f32 {
    // SAFETY: the caller's.
    let routed = unsafe {
        super::medical::name_equal(to, c"pain".as_ptr().cast())
            && [c"brain", c"face"].iter().any(|name| super::medical::name_equal(from, name.as_ptr().cast()))
    };
    if !routed {
        return share;
    }
    let change = of(thread, victim, SrpModifier::HeadPain);
    if change != 0.0 { crate::srp_modifiers::head_pain(share, change) } else { share }
}

/// A blast's damage to a player (after Blast Drill), before armour, times what his kit's blast
/// protection leaves of it.
pub(super) fn blast_hit(hit: &mut DealingHit<'_>) {
    if hit.kind() != Some(HitKind::Explosive) {
        return;
    }
    let sum = of(hit.thread(), hit.victim(), SrpModifier::BlastDamage);
    if sum != 0.0 {
        hit.set_damage(blast_damage(hit.damage(), sum));
    }
}

/// The active grenade substate has just stored the stock scale for its selected hands clip.
pub fn grenade_throw(ctx: &Context<'_>) {
    use raw::site::grenade_throw_scale as site;
    // SAFETY: 0x33A6C3 calls the clip builder with its live parent and current substate.
    let parts = unsafe { (site::parent(ctx), site::state(ctx), site::frame(ctx)) };
    let (Some(parent), Some(state), Some(frame)) = parts else {
        return;
    };
    // SAFETY: the parent owns its idle substate for the lifetime of this call.
    if unsafe { parent.idle_substate() }.is_some_and(|idle| idle.address() == state.address()) {
        return;
    }
    // SAFETY: the active substate holds its weapon, which holds the throwing player.
    let Some(player) = (unsafe { state.gun().and_then(|weapon| weapon.user()) }) else { return };
    let modifier = of(ctx.thread(), player, SrpModifier::GrenadeThrowTime);
    // SAFETY: the clip builder initialized this stack argument at 0x310388 and consumes it at 0x310396.
    unsafe { *frame.scale() = crate::srp_modifiers::grenade_playback_rate(modifier) };
}
