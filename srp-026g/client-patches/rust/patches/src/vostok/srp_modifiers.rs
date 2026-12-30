//! Patch 229's hooks and the one owner of srp's modifiers (crate::srp_modifiers): the items' rows
//! and the kits they count for. Reached on whatever thread the game makes, links or destroys an
//! item (a cook may make one off the match thread), so the table is behind a lock.
use super::{Context, Thread, config::ConfigValue, context::Reg, drug::HitType, melee::DealingHit, sync::Lock};
use crate::{
    raw,
    srp_modifiers::{Event, Key, SrpModifier, Table, Values, blast_damage, crate_refill_ms, with_set},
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

fn linked(thread: &Thread, item: Option<raw::Item>, player: Option<raw::Player>) {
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

/// `srp.armour_linked`: armor::add_modifiers links the piece's nodes into its holder's kit.
pub fn armour_linked(ctx: &Context<'_>) {
    use raw::site::srp_armour_linked as site;
    // SAFETY: EDI the piece, EAX its holder's player.
    let (item, player) = unsafe { (site::item(ctx), site::player(ctx)) };
    linked(ctx.thread(), item, player);
}

/// `srp.booster_linked`: booster::add_modifiers, as the armour's.
pub fn booster_linked(ctx: &Context<'_>) {
    use raw::site::srp_booster_linked as site;
    // SAFETY: EDI the booster, EAX its holder's player.
    let (item, player) = unsafe { (site::item(ctx), site::player(ctx)) };
    linked(ctx.thread(), item, player);
}

/// `srp.spawn_emptied`: base_player::initialize empties the current kit's lists.
pub fn spawn_emptied(ctx: &Context<'_>) {
    // SAFETY: ESI the player.
    let player = unsafe { raw::site::srp_spawn_emptied::player(ctx) };
    emptied(ctx.thread(), player.and_then(KitKey::current));
}

/// `srp.load_emptied`: base_player::deserialize empties the current kit's lists.
pub fn load_emptied(ctx: &Context<'_>) {
    // SAFETY: EBX the player.
    let player = unsafe { raw::site::srp_load_emptied::player(ctx) };
    emptied(ctx.thread(), player.and_then(KitKey::current));
}

/// `srp.reset_emptied`: base_player::reset_kit empties the current kit's lists.
pub fn reset_emptied(ctx: &Context<'_>) {
    // SAFETY: ESI the player.
    let player = unsafe { raw::site::srp_reset_emptied::player(ctx) };
    emptied(ctx.thread(), player.and_then(KitKey::current));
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

/// The source is the calling hit box. The destination is one row of its route table.
/// The recursive hit carries the destination's name, so it is too late to choose there.
pub fn route_head_pain(ctx: &mut Context<'_>) {
    use raw::site::srp_head_pain as site;
    // SAFETY: apply_damage is called by hit_by_type with the live source part in EBP.
    // Its saved EBP and the current destination are borrowed for this call. Both names
    // are the native terminated part names. The model owns the receiver throughout.
    let victim = unsafe {
        let (Some(frame), Some(row)) = (site::frame(ctx), site::row(ctx)) else { return };
        let (Some(zone), Some(pool)) = (frame.zone(), row.pool()) else { return };
        if !super::medical::name_equal(pool.name(), c"pain".as_ptr().cast())
            || ![c"brain", c"face"].iter().any(|name| super::medical::name_equal(zone.name(), name.as_ptr().cast()))
        {
            return;
        }
        zone.model().and_then(|model| model.owner())
    };
    if let Some(player) = victim {
        let change = of(ctx.thread(), player, SrpModifier::HeadPain);
        if change != 0.0 {
            ctx.set_xmm_f32(0, crate::srp_modifiers::head_pain(ctx.xmm_f32(0), change));
        }
    }
}

/// `medical.hit` (after Blast Drill): a blast's damage to a player, before armour, times what his
/// kit's blast protection leaves of it.
pub fn blast_hit(ctx: &Context<'_>) {
    let Some(mut hit) = DealingHit::at(ctx) else { return };
    if hit.kind() != Some(HitType::Explosive) {
        return;
    }
    let sum = of(ctx.thread(), hit.victim(), SrpModifier::BlastDamage);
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
    let Some(player) = (unsafe { state.weapon().and_then(|weapon| weapon.user()) }) else { return };
    let modifier = of(ctx.thread(), player, SrpModifier::GrenadeThrowTime);
    // SAFETY: the clip builder initialized this stack argument at 0x310388 and consumes it at 0x310396.
    unsafe { *frame.scale() = crate::srp_modifiers::grenade_playback_rate(modifier) };
}

/// `technical.resupply_time` (after Dexterous Hands): EAX, the ms passed at an ammo crate, counted
/// as the user's kit's refill time speeds them ([`crate_refill_ms`]); the use ends by them and the
/// hud's bar divides them.
pub fn crate_refill(ctx: &mut Context<'_>) {
    use raw::site::technical_resupply_time as site;
    // SAFETY: update_use's live user, the player at the crate.
    let Some(player) = (unsafe { site::player(ctx) }) else { return };
    let sum = of(ctx.thread(), player, SrpModifier::CrateRefillTime);
    if sum != 0.0 {
        let elapsed = ctx.reg(Reg::Eax);
        ctx.set_reg(Reg::Eax, crate_refill_ms(elapsed, sum));
    }
}
