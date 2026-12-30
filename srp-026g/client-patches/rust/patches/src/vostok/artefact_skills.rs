//! The artefact tree's native sites (patch 109, artefact-skills.md): the kit's packed skills
//! (modifier 40) of the player a site's object belongs to, and Resonance's and Cascade's aura:
//! what a recipient's living teammates' artefacts give it where the effect is used, from the
//! world as the game has it at that moment; nothing kept.
use super::{
    Context, Lock, Reg, Thread,
    consumable::Strength,
    medical::{Player, kit_modifiers, name_equal},
    roster::Roster,
    types::GameTime,
};
use super::carry_runtime::{self, Key};
use srp_validate::world::SharedSpringMovement;
use srp_validate::{Places as Reached, world::{ArtefactWear, WearRate}};
use artefact_carry::keeper;
use crate::{
    artefact_skills::{
        Copies, Disabling, HitKind, Interference, Kind, LifeboneRegeneration, MOVEMENT_LIST, OnyxProtection, Phase, Reach,
        RattleGains, Regeneration, Restoration, Room, SPRING_LISTS, SharedKind, Skills, State, Told, Weakens, disabling_ms, wears,
    },
    medical_skills::Stance,
    raw,
    srp_modifiers::SrpModifier,
};

/// The packed skills of `player`'s current kit; none when the payload is not valid.
pub(super) fn skills(player: raw::Player) -> Skills {
    kit_modifiers(player).map(packed).unwrap_or_default()
}

/// The packed skills in a live kit's `modifiers`; none when the payload is not valid.
pub(super) fn packed(modifiers: raw::PlayerParamsModifiersContainer) -> Skills {
    // SAFETY: the generated modifier field belongs to the live kit.
    Skills::parse(unsafe { *modifiers.artefact_ranks() }).unwrap_or_default()
}

/// Resistance: XMM0 the part's summed armour for the hit's type, before the piercing's
/// subtraction (body_part_parameters::hit_by_type 0x32A083).
pub fn isolation(ctx: &mut Context<'_>) {
    use raw::site::artefact_isolation as site;
    // SAFETY: hit_by_type's pool, its model and the model's player live for the hit; EDI is
    // the hit's type there.
    let (kind, player) = unsafe {
        let kind = HitKind::parse(site::kind(ctx));
        let player = site::pool(ctx).and_then(|pool| pool.model()).and_then(|model| model.owner());
        (kind, player)
    };
    let (Some(kind), Some(player)) = (kind, player) else {
        return;
    };
    let armour = skills(player).armour(ctx.xmm_f32(0), kind);
    ctx.set_xmm_f32(0, armour);
}

/// An artefact's kind ([`super::artefact::kind`], by its vtable).
fn artefact_kind(artefact: raw::Artefact) -> Option<keeper::Kind> {
    // SAFETY: a live artefact is its inventory item, at its start.
    super::artefact::kind(unsafe { artefact.item() })
}

/// The effects a carried copy can lend to a teammate.
fn kind_of(artefact: raw::Artefact) -> Option<SharedKind> {
    SharedKind::of(artefact_kind(artefact)?)
}

/// Whether the quick slot shows charge. Sponge II spends its own charge at impact.
pub(super) fn worn_kind(artefact: raw::Artefact) -> bool {
    artefact_kind(artefact).is_some()
}

/// A copy at its activation (artefact_base::action's hook, after its enable_active): its kind and
/// its active's milliseconds as that enable_active set them. Coil has its own area hook.
pub(super) fn activated(artefact: raw::Artefact) -> Option<(SharedKind, u32)> {
    let kind = kind_of(artefact)?;
    // SAFETY: the activating copy of that kind (its vtable checked), its own field.
    let ms = unsafe {
        match kind {
            SharedKind::Both(Kind::Spring) => *artefact.spring().active_left(),
            SharedKind::Both(Kind::Lifebone) => *artefact.lifebone().active_left(),
            SharedKind::Both(Kind::Onyx) => *artefact.onyx().active_left(),
            SharedKind::Rattle => *artefact.rattle().active_left(),
        }
    };
    Some((kind, ms))
}

/// An artefact in a player's containers, of a kind the tree reads.
#[derive(Clone, Copy)]
struct Carried {
    at: raw::Artefact,
    kind: SharedKind,
    state: State,
}

/// The copies a player can share, in container order.
fn carried(player: raw::Player) -> impl Iterator<Item = Carried> {
    contained(player).filter_map(|(at, kind, state)| Some(Carried { at, kind: SharedKind::of(kind)?, state }))
}

/// The artefacts of `player`'s containers, in their order, each with its kind and state (empty
/// containers left out).
fn contained(player: raw::Player) -> impl Iterator<Item = (raw::Artefact, keeper::Kind, State)> {
    // SAFETY: a hook's live player owns its inventory and the container array it points at
    // (`artefact_slot_count` entries).
    let slots = unsafe {
        player
            .inventory()
            .and_then(|inventory| Some((inventory.artefact_slots_begin()?, usize::from(*inventory.artefact_slot_count()))))
    };
    let (first, count) = match slots {
        Some((first, count)) => (Some(first), count),
        None => (None, 0),
    };
    (0..count).filter_map(move |index| {
        // SAFETY: a container below the count; each item there is an artefact.
        let at = unsafe { first?.at(index).item()?.artefact() };
        // SAFETY: the artefact's own state.
        let state = State::parse(unsafe { *at.state() });
        Some((at, artefact_kind(at)?, state))
    })
}

/// One of a player's own copies of a kind and whether it counts for it.
#[derive(Clone, Copy)]
struct Own {
    copy: Carried,
    counts: bool,
}

/// `player`'s own copies of `kind` in their passive or active, in container order, each with
/// whether it counts for it ([`Room::counts_own`]: the first 4; one past them gives nothing; none
/// while a Coil disables them, [`disabled`]). The one count of own copies: the sharing's room and
/// what each carrier shares, the leg quarters, the cap where each passive is applied and the
/// press's.
fn own(thread: &Thread, player: raw::Player, kind: SharedKind) -> impl Iterator<Item = Own> + '_ {
    // Most sound events find no Rattle. Scan the Coil registry at most
    // once, and only if this player actually carries the requested kind.
    let mut working = None;
    carried(player)
        .filter(move |copy| copy.kind == kind && copy.state != State::Other)
        .enumerate()
        .map(move |(index, copy)| Own {
            copy,
            counts: Room::counts_own(index) && *working.get_or_insert_with(|| !disabled(thread, player)),
        })
}

/// The player whose inventory holds `artefact`; none for one in no inventory.
fn holder(artefact: raw::Artefact) -> Option<raw::Player> {
    // SAFETY: a live artefact's inventory and its holder, whose interface is its base_player's
    // (+108h).
    unsafe { artefact.item().inventory().and_then(|inventory| inventory.holder()).map(|holder| holder.player()) }
}

/// Whether `artefact` gives nothing, its passive nor its active, and fires nothing: a Coil disables
/// its holder's artefacts ([`disabled`], every kind), or it is one of its holder's own
/// copies past the 4 of its kind that count. The holder is its inventory's (an Onyx's protector and
/// a Lifebone's regeneration subscriber are in their holder's parts only while it carries them);
/// an artefact in no inventory, or in no passive nor active, counts as the game has it.
pub(super) fn uncounted(thread: &Thread, artefact: raw::Artefact) -> bool {
    let Some(player) = holder(artefact) else {
        return false;
    };
    if disabled(thread, player) {
        return true;
    }
    let Some(kind) = kind_of(artefact) else {
        return false;
    };
    own(thread, player, kind).any(|own| own.copy.at == artefact && !own.counts)
}

/// The Coils of `player`'s world disabling its artefacts now: each Coil in its active (the core
/// world's registered artefacts, the Keeper pool among them) whose activation reached its place
/// ([`reached`], saved and loaded with it), to the active's end (docs/notes/coil.md).
fn disabling_coils(thread: &Thread, player: raw::Player) -> impl Iterator<Item = (artefact_carry::ArtefactId, raw::Artefact)> + '_ {
    // SAFETY: the live player's own place and its world core (0 in the lobby).
    let (place, core) = unsafe { (srp_validate::Place::new(*player.place()), player.world_core()) };
    place.zip(core).into_iter().flat_map(move |(place, core)| {
        super::keeper::registered(core).filter(move |&(_, item)| {
            // SAFETY: a registered artefact's own state.
            artefact_kind(item) == Some(keeper::Kind::Coil) && State::parse(unsafe { *item.state() }) == State::Active
                && reached(thread, item).contains(place)
        })
    })
}

/// Whether a Coil disables `player`'s artefacts now ([`disabling_coils`]): every one of them gives
/// nothing, its passive nor its active, and fires nothing.
pub(super) fn disabled(thread: &Thread, player: raw::Player) -> bool {
    disabling_coils(thread, player).next().is_some()
}

/// The Interference on `player` (docs/notes/coil.md): each other living player not disabled carrying
/// Coils in their passive or active, in place order, whose Coils weaken it ([`Weakens`]: everyone,
/// or with its Coil II its enemies), gives each of its first 4 Coils (container order) whose `data/passive/radius`
/// reaches it (feet to feet, as Resonance's) that copy's `data/passive/interference` times its own
/// wear power, at most 4 copies in all. A Coil's share is its wear's alone: no Interference on it,
/// so carriers near each other do not lean on each other.
fn interference(thread: &Thread, core: raw::CoreWorld, player: raw::Player) -> Interference {
    let mut taken = Interference::new();
    let carried = super::keeper::registered(core).any(|(_, item)| {
        // SAFETY: a registered artefact's own state.
        artefact_kind(item) == Some(keeper::Kind::Coil) && State::parse(unsafe { *item.state() }) != State::Other
            && holder(item).is_some_and(|carrier| carrier != player)
    });
    if !carried {
        return taken;
    }
    let victim = Player::new(thread, player);
    for carrier in Roster::of(thread, Some(core)).iter() {
        if !taken.open() {
            break;
        }
        let weakens = Weakens::of(skills(carrier.get()));
        if carrier.get() == player || !carrier.active() || !weakens.reaches(carrier.ally(victim)) || disabled(thread, carrier.get()) {
            continue;
        }
        let distance = carrier.distance_squared(victim);
        let coils = contained(carrier.get())
            .filter(|&(_, kind, state)| kind == keeper::Kind::Coil && state != State::Other)
            .take(usize::from(Room::MOST));
        for (coil, _, _) in coils {
            // SAFETY: a Coil (its vtable checked): patch 59's object, its own two floats.
            let (reach, share) = unsafe { (*coil.rattle().passive_reach(), *coil.rattle().interference()) };
            if Reach::of(reach).holds(distance) {
                let worn = phase_wear(coil, Phase::Passive).power(holder_rate(thread, carrier.get()));
                taken.offer(share * holder_power(thread, carrier.get(), worn));
            }
        }
    }
    taken
}

/// A Coil's activation (artefact_base::action's hook 0x313333, after its enable_active set its
/// time: the config's duration x modifier 39): its time at the power it fires with, and the places
/// of every living player within reach of the holder or one of its Cascade teammates (the
/// owner, 2026-12-14: "when you activate it, you cannot activate artis too"): until its active ends,
/// wherever they go, their artefacts give nothing and fire nothing ([`disabled`]). Each active one
/// of theirs, a Coil's but, ends now and starts its cooldown when the disabling ends
/// ([`cut_active`]); one cooling keeps its cooldown running. The places are saved and loaded with the active copy, as Cascade's
/// ([`activate`], `save`, `load`).
pub fn coil_activated(ctx: &Context<'_>) {
    use raw::site::medical_artefact as site;
    let thread = ctx.thread();
    // SAFETY: the actual activation owns this item.
    let Some(artefact) = (unsafe { site::item(ctx) }).map(|item| unsafe { item.item().artefact() }) else {
        return;
    };
    if artefact_kind(artefact) != Some(keeper::Kind::Coil) {
        return;
    }
    let Some(activator) = holder(artefact) else {
        return;
    };
    let power = power(thread, artefact, Phase::Active);
    // SAFETY: a Coil (its vtable checked): patch 59's object, its own two fields.
    let reach = unsafe {
        let coil = artefact.rattle();
        *coil.active_left() = disabling_ms(*coil.active_left(), power);
        Reach::of(*coil.reach())
    };
    let source = Player::new(thread, activator);
    // SAFETY: the live activator's world core (0 in the lobby).
    let roster = Roster::of(thread, unsafe { activator.world_core() });
    // Take all centres from the holder's position before cutting any actives. A
    // teammate in a pulse can never relay it again. Each place is cut only once.
    let cascade = skills(activator).reach(Phase::Active);
    let ally = source.allies();
    let centres = core::iter::once(source).chain(roster.iter().filter(|&player| {
        cascade.is_some_and(|squared| player.active() && ally(player) && source.distance_squared(player) <= squared)
    }));
    let mut reached = Reached::EMPTY;
    for centre in centres {
        for (place, player) in roster.indexed() {
            if !reached.contains(place) && player.active() && reach.holds(centre.distance_squared(player)) {
                reached = reached.with(place);
            }
        }
    }
    // SAFETY: the Coil's own time, scaled above: how long it disables.
    let disabling = unsafe { *artefact.rattle().active_left() };
    for player in roster.restricted(reached).iter() {
        for (copy, kind, state) in contained(player.get()) {
            if state == State::Active && kind != keeper::Kind::Coil {
                cut_active(copy, disabling);
            }
        }
    }
    activate(thread, artefact, reached);
}

/// The Coil whose disabling of `place`'s artefacts lasts longest now, in the match's world (a live
/// or a replay one): its registry id, its activation's time and its time left; none when none
/// disables them. For the hud alone.
pub fn longest_disabling(thread: &Thread, place: srp_validate::Place) -> Option<Disabling> {
    let player = Player::in_core(thread, Some(match_core()?), place.get())?;
    disabling_coils(thread, player.get().get())
        .map(|(id, coil)| {
            // SAFETY: a Coil (its vtable checked): its activation's time, patch 59's time left and
            // its reach (coil_construct).
            let (since, left_ms, reach) = unsafe { (*coil.active_since(), *coil.rattle().active_left(), *coil.rattle().reach()) };
            Disabling::new(Told::Coil { id: id.get(), since }, left_ms, reach)
        })
        .max_by_key(|disabling| disabling.left_ms)
}

/// A Coil's disabling of an active copy (the owner, 2026-12-14: "onyx is disabled and after 10s
/// cooldown starts for active"): its active ends now, as its time running out ends it
/// (artefact_base::end_active 0x313530: its disable_active, its cooldown, its passive state; its
/// glow ends with the state), and its cooldown starts when the disabling ends, `disabling` ms on.
pub(super) fn cut_active(artefact: raw::Artefact, disabling: u32) {
    // SAFETY: an active copy in its holder's containers (end_active reads its holder's kit for the
    // cooldown's modifier 38, as at its own end); its own cooldown, which end_active just set.
    unsafe {
        raw::engine_artefact_end_active(Some(artefact));
        let cooldown = artefact.cooldown_left();
        *cooldown = (*cooldown).saturating_add(disabling);
    }
}

/// Onyx's protect (0x312BF0, ECX the Onyx): whether it is in its passive and past the 4 Onyx that
/// count for its holder, leaving the hit as it is.
pub fn onyx_uncounted(ctx: &Context<'_>) -> bool {
    // SAFETY: the protect's ECX is its live Onyx.
    let Some(onyx) = (unsafe { raw::site::artefact_own_onyx::onyx(ctx) }) else {
        return false;
    };
    // SAFETY: the Onyx's own state.
    State::parse(unsafe { *onyx.state() }) == State::Passive && uncounted(ctx.thread(), onyx)
}

/// A Lifebone's regeneration modifier (0x312590, ECX the Lifebone): whether it is past the 4
/// Lifebones that count for its holder, leaving the part's tick as it is.
pub fn lifebone_uncounted(ctx: &Context<'_>) -> bool {
    // SAFETY: the subscriber's invoker calls it on its live Lifebone.
    unsafe {
        use raw::site::artefact_own_lifebone as site;
        let Some(item) = site::lifebone(ctx) else { return false };
        if uncounted(ctx.thread(), item) { return true; }
        let sponge = artefact_kind(item) == Some(keeper::Kind::Sponge);
        let charge = if sponge { wear(item).power(WearRate::Sponge) } else { 1.0 };
        let power = power(ctx.thread(), item, Phase::Passive);
        if power == 1.0 && charge == 1.0 { return false; }
        let Some(args) = site::frame(ctx) else { return false };
        let (Some(tick), Some(record)) = (args.tick(), args.record()) else { return false };
        let scaled = regeneration_values(record).at_charge(charge).at_power(Regeneration {
            rate: *tick.rate(), delay_ms: *tick.delay(), limit: *tick.limit()
        }, power);
        *tick.rate() = scaled.rate;
        *tick.delay() = scaled.delay_ms;
        *tick.limit() = scaled.limit;
        true
    }
}

/// Patch 54's press (artefacts_026g.asm `ready`) for a copy it would fire: one a Coil disables, or
/// one past the 4 of its kind that count for its holder, does not fire (its fires 0), so it stays
/// ready and its active adds nothing (Spring's active nodes, Lifebone's heal, Onyx's second more for
/// each fired), and no use is spent.
pub fn fire(ctx: &Context<'_>) {
    use raw::site::artefact_fire as site;
    // SAFETY: the press's frame: a live copy in its holder's containers, its fires.
    unsafe {
        let Some(frame) = site::frame(ctx) else {
            return;
        };
        if frame.artefact().is_some_and(|artefact| uncounted(ctx.thread(), artefact)) {
            *frame.fires() = 0;
        }
    }
}

/// Whether one of `player`'s artefact containers holds an active Onyx.
fn active_onyx(player: raw::Player) -> bool {
    carried(player).any(|copy| copy.kind == SharedKind::Both(Kind::Onyx) && copy.state == State::Active)
}

/// Onyx II: the landing of a player does no damage while an Onyx of a holder with the skill is
/// active for it: one of its own, or one a teammate's Cascade gives it (the carrier's skill goes
/// with the copy, as Spring II's reload nodes do).
fn landing_power(thread: &Thread, player: raw::Player) -> f32 {
    let own = if skills(player).onyx() {
        carried(player).find(|copy| copy.kind == SharedKind::Both(Kind::Onyx) && copy.state == State::Active)
    } else { None };
    if let Some(own) = own { return power(thread, own.at, Phase::Active); }
    // SAFETY: the landing player's live world.
    let roster = Roster::of(thread, unsafe { player.world_core() });
    let (_, actives) = shared(roster, Player::new(thread, player), SharedKind::Both(Kind::Onyx));
    actives.iter().find(|&onyx| holder(onyx).is_some_and(|carrier| skills(carrier).onyx()))
        .map_or(0.0, |onyx| power(thread, onyx, Phase::Active))
}

pub fn lands_unhurt(ctx: &Context<'_>) -> bool {
    // SAFETY: the landing's ECX is its live player.
    unsafe { raw::site::artefact_landing::player(ctx) }.is_some_and(|player| landing_power(ctx.thread(), player) >= 1.0)
}

/// Larkspur II: a Larkspur's actual activation (never a restore) fills its holder's stamina, and
/// that of each teammate the activation reached (Cascade's, Medic's share just before this: the
/// places it healed).
pub fn larkspur(ctx: &Context<'_>) {
    use raw::site::medical_artefact as site;
    // SAFETY: the actual activation owns this item.
    let artefact = unsafe {
        let Some(item) = site::item(ctx) else {
            return;
        };
        item.item().artefact()
    };
    if kind_of(artefact) != Some(SharedKind::Both(Kind::Lifebone)) {
        return;
    }
    let Some(player) = holder(artefact).filter(|&player| skills(player).larkspur()) else {
        return;
    };
    let reached = reached(ctx.thread(), artefact);
    // SAFETY: the live holder's world core (0 when it has none).
    let roster = Roster::of(ctx.thread(), unsafe { player.world_core() });
    let teammates = roster.iter().map(Player::get).filter(|&teammate| {
        // SAFETY: a roster player's own place.
        srp_validate::Place::new(unsafe { *teammate.place() }).is_some_and(|place| reached.contains(place))
    });
    for filled in core::iter::once(player).chain(teammates) {
        // SAFETY: a live player's embedded stamina.
        unsafe {
            let stamina = filled.stamina();
            // A worn copy gives its power's share of the whole bar, never past full.
            let full = *stamina.maximum();
            *stamina.current() = (*stamina.current() + full * power(ctx.thread(), artefact, Phase::Active)).min(full);
        }
    }
}

/// Spring II at a Spring's passive link (patch 54's entry): its two reload nodes' values from
/// its holder's skills, before the passive's goes in.
pub fn spring_reload(ctx: &Context<'_>) {
    use raw::site::artefact_spring_reload as site;
    // SAFETY: the linking Spring, its inventory and holder are live for the link; the two
    // nodes are its own (patch 54 grew the object to 3F8h).
    unsafe {
        let Some(spring) = site::frame(ctx).and_then(|frame| frame.spring()) else {
            return;
        };
        let Some(holder) = spring.item().inventory().and_then(|inventory| inventory.holder()) else {
            return;
        };
        let (passive, active) = skills(holder.player()).spring_reload();
        *spring.passive_reload() = passive;
        *spring.active_reload() = active;
    }
}

/// The match's world core: the engine world's game's game world's match (a live or a replay
/// match alike; never the network client's own field, which a replay client keeps elsewhere,
/// ragdoll.md section 16), none in the lobby (the world's match 0) or before the engine runs.
pub(in crate::vostok) fn match_core() -> Option<raw::CoreWorld> {
    // SAFETY: the image's engine world slot, the engine world, its game and the game's embedded
    // world are live while the game runs, the match while the world holds it; each pointer is 0
    // when absent.
    unsafe { Some(raw::image::engine_world().world()?.game()?.world().pvp_match()?.core()) }
}

/// The shared copies a recipient takes of one kind and phase, in the order they are offered, as
/// many as its room.
#[derive(Clone, Copy)]
struct Shared {
    room: Room,
    copies: [Option<raw::Artefact>; Room::MOST as usize],
}

impl Shared {
    fn new(room: Room) -> Self {
        Self { room, copies: [None; Room::MOST as usize] }
    }

    /// Takes `copy` if there is room for it.
    fn offer(&mut self, copy: raw::Artefact) {
        if self.room.take()
            && let Some(free) = self.copies.iter_mut().find(|copy| copy.is_none())
        {
            *free = Some(copy);
        }
    }

    /// Whether it still takes a copy.
    fn open(&self) -> bool {
        self.room.open()
    }

    fn iter(&self) -> impl Iterator<Item = raw::Artefact> + '_ {
        self.copies.iter().flatten().copied()
    }
}

/// A copy of a world, by its registry id (an id is another copy in another match's world).
#[derive(Clone, Copy, PartialEq, Eq)]
struct CopyKey {
    world: u32,
    item: u32,
}

/// The places one activation of a copy reached.
#[derive(Clone, Copy)]
struct Activation {
    key: CopyKey,
    reached: Reached,
}

/// Each copy's last activation, by its registry id (`artefact.id`, below 255): the places of the
/// teammates Cascade gave its active to (the owner, 2026-11-11: "they should get full effect"),
/// read only while the copy is active (state 4). Every activation of a kind the tree shares sets
/// it (none reached without Cascade); a world's save writes it with each active copy and its load
/// reads it back (`carry.ground_save`, `carry.ground_load`), so a rollback and a late joiner have the
/// activation's own.
static ACTIVATIONS: Lock<[Option<Activation>; 255]> = Lock::new([None; 255]);

/// `artefact`'s registry slot and key; none without an id or a world.
fn copy_key(artefact: raw::Artefact) -> Option<(usize, CopyKey)> {
    // SAFETY: a live artefact's own id and its registered world.
    unsafe {
        let id = *artefact.id();
        let world = artefact.item().world()?;
        (id != u8::MAX).then_some((usize::from(id), CopyKey { world: world.address(), item: artefact.address() }))
    }
}

fn set_reached(thread: &Thread, artefact: raw::Artefact, reached: Option<Reached>) {
    let Some((slot, key)) = copy_key(artefact) else {
        return;
    };
    ACTIVATIONS.with(thread, |all| all[slot] = reached.map(|reached| Activation { key, reached }));
}

/// The places `artefact`'s activation reached (none for a copy no activation of this world set).
pub(super) fn reached(thread: &Thread, artefact: raw::Artefact) -> Reached {
    let Some((slot, key)) = copy_key(artefact) else {
        return Reached::EMPTY;
    };
    ACTIVATIONS.with(thread, |all| all[slot].filter(|activation| activation.key == key).map_or(Reached::EMPTY, |a| a.reached))
}

/// A copy at its activation (Medic's path, `medical::share_active`): the places its active is
/// given to until it ends.
pub(super) fn activate(thread: &Thread, artefact: raw::Artefact, reached: Reached) {
    set_reached(thread, artefact, Some(reached));
}

/// The bytes an active copy saves (artefact_base::serialize after its cooldown, 0x313735): the
/// places its activation reached, a u32 of their bits ([`Reached`]); none in another state.
pub fn save(ctx: &Context<'_>) {
    use raw::site::carry_ground_save as site;
    // SAFETY: artefact_base::serialize's live artefact and writer.
    let (Some(item), Some(writer)) = (unsafe { site::item(ctx) }, unsafe { site::writer(ctx) }) else {
        return;
    };
    // SAFETY: the artefact's own state.
    if State::parse(unsafe { *item.state() }) == State::Active {
        super::carry_runtime::write_bytes(writer, &reached(ctx.thread(), item).bits().to_le_bytes());
    }
}

/// As [`save`] at artefact_base::deserialize (0x3137EC, its state just read): an active copy's
/// places read back; another state has none.
pub fn load(ctx: &Context<'_>) {
    use raw::site::carry_ground_load as site;
    // SAFETY: artefact_base::deserialize's live artefact.
    let Some(item) = (unsafe { site::item(ctx) }) else {
        return;
    };
    // SAFETY: the state deserialize just read.
    let reached = if State::parse(unsafe { *item.state() }) == State::Active {
        // SAFETY: artefact_base::deserialize's live reader.
        let bytes = unsafe { site::reader(ctx) }.and_then(super::carry_runtime::read_bytes::<4>);
        // The world check (patch 87) refused a world with a place past the 20 before its load.
        Some(bytes.and_then(|bytes| Reached::new(u32::from_le_bytes(bytes))).unwrap_or(Reached::EMPTY))
    } else {
        None
    };
    set_reached(ctx.thread(), item, reached);
}

/// What `recipient` gets of `kind` from its teammates: their copies' passives (Resonance, within
/// 9 m now) and actives (Cascade: each active copy whose activation reached it, within 6 m then,
/// to the active's end). A carrier is another living player of its team in the roster; the copies
/// come in place order, each carrier's that count for it ([`own`]) in container order, as many of
/// each phase as the recipient's room after its own copies of the kind that count (passives and
/// actives alike: 4 less them). A dead recipient gets none.
///
/// Read at every getter's call, so it stops as soon as the rest cannot change it: with no room
/// left (4 own copies), at a carrier without the skills (before its distance), and once both
/// rooms are full.
fn shared(roster: Roster<'_>, recipient: Player<'_>, kind: SharedKind) -> (Shared, Shared) {
    let none = Shared::new(Room::NONE);
    // SAFETY: the live recipient's own place.
    let place = srp_validate::Place::new(unsafe { *recipient.get().place() });
    let Some(place) = place.filter(|_| recipient.active()) else {
        return (none, none);
    };
    let counted = own(roster.thread, recipient.get(), kind).filter(|own| own.counts).count();
    let mut passives = Shared::new(match kind {
        SharedKind::Both(_) => Room::after(counted),
        SharedKind::Rattle => Room::NONE,
    });
    let mut actives = Shared::new(Room::after(counted));
    let ally = recipient.allies();
    for carrier in roster.iter() {
        if !passives.open() && !actives.open() {
            break;
        }
        if !carrier.active() || !ally(carrier) {
            continue;
        }
        let skills = skills(carrier.get());
        let resonance = skills.reach(Phase::Passive).filter(|_| passives.open());
        let cascade = actives.open() && skills.reach(Phase::Active).is_some();
        if resonance.is_none() && !cascade {
            continue;
        }
        let passive = resonance.is_some_and(|reach| carrier.distance_squared(recipient) <= reach);
        for copy in own(roster.thread, carrier.get(), kind).filter(|own| own.counts).map(|own| own.copy) {
            if passive && kind.gives(Phase::Passive, copy.state) {
                passives.offer(copy.at);
            }
            if cascade && kind.gives(Phase::Active, copy.state) && reached(roster.thread, copy.at).contains(place) {
                actives.offer(copy.at);
            }
        }
    }
    (passives, actives)
}

/// Passive Rattles only apply to their carrier. Quiet steps and trap contacts
/// use the same container limit and Coil suppression, including on cooldown.
fn passive_rattles(thread: &Thread, player: raw::Player) -> impl Iterator<Item = raw::Artefact> + '_ {
    own(thread, player, SharedKind::Rattle)
        .filter(|own| own.counts && own.copy.state == State::Passive)
        .map(|own| own.copy.at)
}

impl super::world::Player<'_> {
    /// Its passive copies of each kind that count for it (the leg quarters, patch 111): its own
    /// copies that count and give their passive and the passives Resonance shares with it, counted
    /// with Resonance's own sharing (`shared`), in its world's roster as it is now; none when it
    /// is not in that roster or is dead.
    pub fn passive_copies(&self) -> Copies {
        // SAFETY: the live player's world core (0 when it has none).
        let core = unsafe { self.this.world_core() };
        let roster = Roster::of(self.thread, core);
        let Some(recipient) = roster.iter().find(|player| player.get() == self.this).filter(|player| player.active())
        else {
            return Copies::default();
        };
        // A Coil's disabling takes the passives: no leg glow.
        if disabled(self.thread, self.this) {
            return Copies::default();
        }
        Copies::of(|kind| {
            let kind = SharedKind::Both(kind);
            let own = own(self.thread, self.this, kind).filter(|own| own.counts && kind.gives(Phase::Passive, own.copy.state)).count();
            let (passives, _) = shared(roster, recipient, kind);
            (own, passives.iter().count())
        })
    }

    /// What its carried Rattles add to its kit's quiet steps (patch 259): each of its first 4
    /// Rattles in container order, passive or active ([`Room::counts_own`]), that is in its
    /// passive adds its `data/passive/srp_quiet_steps_modifier` times its power; an active one
    /// adds none (its active silences the steps, patch 59).
    pub fn rattle_quiet_steps(&self) -> f32 {
        passive_rattles(self.thread, self.this)
            // SAFETY: a Rattle by its vtable (its kind), its own float.
            .map(|item| unsafe { *item.rattle().passive_quiet() } * power(self.thread, item, Phase::Passive))
            .sum()
    }
}

/// A shared Spring's nodes of the kit list `index` for `phase`, summed: its passive's +340h,
/// +350h and +3D8h, its active's +360h, +370h, +380h, +3B8h, +3C8h and +3E8h (each its index).
fn spring_nodes(thread: &Thread, spring: raw::Artefact, phase: Phase, index: u32) -> f32 {
    let strength = power(thread, spring, phase);
    let (passive, active) = spring_phase_nodes(spring);
    let nodes: &[raw::ModifierNode] = match phase {
        Phase::Passive => &passive,
        Phase::Active => &active,
    };
    // SAFETY: the Spring's own nodes.
    nodes.iter().filter(|node| unsafe { *node.index() } == index).fold(0.0, |sum, node| sum + spring_value(index, unsafe { *node.value() }, strength))
}

/// A carried Spring's nodes: its passive's (+340h, +350h, +3D8h) and its active's (+360h, +370h,
/// +380h, +3B8h, +3C8h, +3E8h).
fn spring_phase_nodes(spring: raw::Artefact) -> ([raw::ModifierNode; 3], [raw::ModifierNode; 6]) {
    // SAFETY: a carried Spring (its vtable checked), its config's nodes and patch 54's.
    unsafe {
        let spring = spring.spring();
        let (first, added) = (spring.first_node(), spring.added_node());
        ([first.at(0), first.at(1), added.at(2)], [first.at(2), first.at(3), first.at(4), added.at(0), added.at(1), added.at(3)])
    }
}

/// A kit list's nodes in its order.
fn list_nodes(list: raw::ModifierList) -> impl Iterator<Item = raw::ModifierNode> {
    // SAFETY: a live kit's list and its linked nodes.
    core::iter::successors(unsafe { list.first() }, |node| unsafe { node.next() })
}

/// The artefact containers a player has at most (quick slots 13..19).
const CONTAINERS: usize = 7;

fn phase_wear(item: raw::Artefact, phase: Phase) -> ArtefactWear {
    match phase {
        Phase::Passive => wear(item),
        Phase::Active => wear(item).firing(),
    }
}

/// The rate `player`'s copies wear at: its current kit's (the Artifact-master's mark, srp's
/// artefact wear modifier above 0).
fn holder_rate(thread: &Thread, player: raw::Player) -> WearRate {
    let master = super::srp_modifiers::of(thread, player, SrpModifier::ArtefactWear) > 0.0;
    if master { WearRate::Master } else { WearRate::Standard }
}

/// Sponge II always keeps 70%, even if a different player takes it.
fn copy_rate(kind: Option<keeper::Kind>, holder: WearRate) -> WearRate {
    if kind == Some(keeper::Kind::Sponge) { WearRate::Sponge } else { holder }
}

/// The rate used by the quick slot and the Pilgrim restoration clock.
pub(super) fn rate(thread: &Thread, item: raw::Artefact) -> WearRate {
    copy_rate(artefact_kind(item), holder(item).map_or(WearRate::Standard, |player| holder_rate(thread, player)))
}

fn holder_power(thread: &Thread, player: raw::Player, remaining: f32) -> f32 {
    let bonus = super::srp_modifiers::of(thread, player, SrpModifier::ArtefactPower);
    crate::artefact_skills::effective_power(remaining, bonus)
}

/// A copy's power as its quick slot shows it, with the count it is shown at: its wear's at its
/// holder's rate with its holder's bonus, as the effects have it ([`power`] before a Coil's
/// Interference); while active the count and power it fires with; resting on a living holder whose
/// kit restores, also its power once its next use is back and when ([`Restoration::next_use`] at
/// its holder's time, as [`restore`] gives it back).
pub(super) fn shown_power(thread: &Thread, item: raw::Artefact) -> (ArtefactWear, Strength) {
    let wear = wear(item);
    let rate = rate(thread, item);
    let Some(player) = holder(item) else { return (wear, Strength::steady(wear.power(rate))) };
    let share = |wear: ArtefactWear| {
        let charge = wear.power(rate);
        if rate == WearRate::Sponge { charge } else { holder_power(thread, player, charge) }
    };
    // SAFETY: the live copy's own state.
    let state = State::parse(unsafe { *item.state() });
    if state == State::Active {
        return (wear.firing(), Strength::steady(share(wear.firing())));
    }
    // SAFETY: the holder's alive byte.
    let next = (state == State::Passive && unsafe { *player.alive() } != 0).then_some(player).and_then(|player| {
        let restoration = Restoration::per_second(super::srp_modifiers::of(thread, player, SrpModifier::ArtefactRestore))?;
        // SAFETY: the holder's time, set at each of its ticks (0x2DAA7F), as `restore`'s EDI.
        restoration.next_use(wear, rate, GameTime(unsafe { *player.time() }))
    });
    let strength = next.map_or(Strength::steady(share(wear)), |(next, ms)| Strength::restoring(share(wear), share(next), ms));
    (wear, strength)
}

/// A copy's power in `phase`: its wear's at its holder's rate, times what the Interference of the
/// Coils other players carry near its holder leaves ([`interference`]; a Coil's never: the owner,
/// 2026-12-14, "passive coil never weakens coil"); none while a Coil disables its holder's artefacts
/// ([`disabled`]). What every effect a copy gives is scaled by: a copy worn to 90 % near one Coil
/// works at 81 %.
pub(super) fn power(thread: &Thread, item: raw::Artefact, phase: Phase) -> f32 {
    // The Sponge's own charge scales its rate addition in lifebone_uncounted. Kit bonuses
    // and interference still apply to the whole modifier, as on a fresh Sponge.
    let wear = if artefact_kind(item) == Some(keeper::Kind::Sponge) { ArtefactWear::FRESH } else { phase_wear(item, phase) };
    let Some(player) = holder(item) else {
        return wear.power(WearRate::Standard);
    };
    if disabled(thread, player) {
        return 0.0;
    }
    let strength = holder_power(thread, player, wear.power(holder_rate(thread, player)));
    if artefact_kind(item) == Some(keeper::Kind::Coil) {
        return strength;
    }
    // SAFETY: the live holder's world core (0 in the lobby).
    let kept = unsafe { player.world_core() }.map_or(1.0, |core| interference(thread, core, player).kept());
    strength * kept
}

fn spring_value(index: u32, value: f32, power: f32) -> f32 {
    // Spending is floored at zero by the game. A worn copy gives a fraction
    // of the original complete saving, even though the config specifies -5.
    if power == 1.0 { value } else if index == 19 { value.max(-1.0) * power } else { value * power }
}

struct SpringNodes {
    passive: [raw::ModifierNode; 3],
    active: [raw::ModifierNode; 6],
    power: [f32; 2],
}

impl SpringNodes {
    fn changed(thread: &Thread, own: Own) -> Option<Self> {
        let at = own.copy.at;
        let power = if own.counts { [power(thread, at, Phase::Passive), power(thread, at, Phase::Active)] } else { [0.0; 2] };
        if power == [1.0; 2] { return None; }
        let (passive, active) = spring_phase_nodes(at);
        Some(Self { passive, active, power })
    }

    fn strength(&self, node: raw::ModifierNode) -> Option<f32> {
        if self.passive.contains(&node) { Some(self.power[0]) }
        else if self.active.contains(&node) { Some(self.power[1]) }
        else { None }
    }
}

/// What the getters sum the kit list `list` (of the Spring list `index`) to without its player's
/// own Springs past the 4 that count (all their nodes left out), in the list's order as the game
/// sums it (value + sum): none when the game's sum is the rule's, so the game sums it. An empty
/// list has nothing to leave out; outside a match, for a kit that is no player's current one, or
/// when every own Spring of its player counts, nothing is left out.
fn own_springs(thread: &Thread, list: raw::ModifierList, index: u32) -> Option<f32> {
    list_nodes(list).next()?;
    let roster = Roster::of(thread, Some(match_core()?));
    let player = roster.iter().find(|player| {
        // SAFETY: a kit's lists, one for each of its 68 indices (the Spring lists among them).
        kit_modifiers(player.get()).is_some_and(|modifiers| unsafe { modifiers.lists().at(index as usize) } == list)
    })?;
    let mut changed = own(thread, player.get(), SharedKind::Both(Kind::Spring)).filter_map(|own| SpringNodes::changed(thread, own));
    let first = changed.next()?;
    let mut springs = [const { None }; CONTAINERS];
    springs[0] = Some(first);
    for (slot, spring) in springs[1..].iter_mut().zip(changed) { *slot = Some(spring); }
    Some(list_nodes(list).fold(0.0, |sum, node| {
        // SAFETY: the list owns this live modifier node.
        let value = unsafe { *node.value() };
        let power = springs.iter().flatten().find_map(|spring| spring.strength(node)).unwrap_or(1.0);
        spring_value(index, value, power) + sum
    }))
}

/// apply_modifier before its list's sum (0x2D5B0C, EDI the list of the index ESI): the sum
/// without the own Springs past the 4 that count, none when nothing is left out.
pub fn own_modifier(ctx: &mut Context<'_>) -> bool {
    use raw::site::artefact_own_modifier as site;
    // SAFETY: the getter's own registers.
    let (list, index) = unsafe { (site::list(ctx), site::index(ctx)) };
    if !SPRING_LISTS.contains(&index) {
        return false;
    }
    let Some(sum) = list.and_then(|list| own_springs(ctx.thread(), list, index)) else {
        return false;
    };
    // The loop's end as the game's: EAX its last node's next (0), XMM1 the sum, XMM2 the 0.
    ctx.set_reg(Reg::Eax, 0);
    ctx.set_xmm_f32(1, sum);
    ctx.set_xmm_f32(2, 0.0);
    true
}

/// apply_modifiers' loop before one index's sum (0x2D5C46, EBX the kit's modifiers, EDI the list
/// of one of their indices): the same, XMM2 the sum. `index` is the Spring index whose list EDI
/// is, found by the entry (EAX is no longer it on the path through the sort 0x2D59C0), which
/// leaves a list of no Spring index to the game.
pub fn own_modifiers(ctx: &mut Context<'_>, index: u32) -> bool {
    use raw::site::artefact_own_modifiers as site;
    // SAFETY: the getter's own register: the list of `index` in the live kit's modifiers.
    let list = unsafe { site::list(ctx) }.expect("the entry found the list among the kit's");
    let Some(sum) = own_springs(ctx.thread(), list, index) else {
        return false;
    };
    ctx.set_xmm_f32(2, sum);
    true
}

/// What the shared Springs' nodes add to the kit list `index` of `modifiers`, when the kit is
/// the current kit of a player of the match (none in the lobby, or for another kit).
fn shared_springs(thread: &Thread, modifiers: raw::PlayerParamsModifiersContainer, index: u32) -> Option<f32> {
    let roster = Roster::of(thread, Some(match_core()?));
    let recipient = roster.iter().find(|player| kit_modifiers(player.get()) == Some(modifiers))?;
    let (passives, actives) = shared(roster, recipient, SharedKind::Both(Kind::Spring));
    let passive = passives.iter().fold(0.0, |sum, spring| sum + spring_nodes(thread, spring, Phase::Passive, index));
    Some(actives.iter().fold(passive, |sum, spring| sum + spring_nodes(thread, spring, Phase::Active, index)))
}

/// Resonance and Cascade at a kit modifier's own float (XMM0): the shared Springs' nodes of its
/// list.
fn add_shared_springs(ctx: &mut Context<'_>, modifiers: Option<raw::PlayerParamsModifiersContainer>, index: u32) {
    if !SPRING_LISTS.contains(&index) {
        return;
    }
    let Some(sum) = modifiers.and_then(|modifiers| shared_springs(ctx.thread(), modifiers, index)) else {
        return;
    };
    if sum != 0.0 {
        ctx.set_xmm_f32(0, ctx.xmm_f32(0) + sum);
    }
}

/// A player at its tick before its animations (base_player::tick, battery.carrier_tick
/// 0x2DAAD3, EBX; tick_animations 0x2D8EE0 is called right after): its place, the tick of its
/// time (+324h) and what the shared Springs add to its movement list now. Only for the hook.
pub struct MovementTick<'c> {
    player: Player<'c>,
    owner: Key,
    shared: SharedSpringMovement,
}

impl<'c> MovementTick<'c> {
    /// Only completed grid ticks select new movement animations. The native
    /// getters still see any change while rendering a predicted frame.
    pub fn at(ctx: &'c Context<'_>) -> Option<Self> {
        // SAFETY: base_player::tick's EBX is its live player before tick_animations.
        let at = unsafe { raw::site::battery_carrier_tick::player(ctx) }?;
        // SAFETY: the player's own current simulation time.
        let time = GameTime(unsafe { *at.time() });
        if time.tick().start() != time {
            return None;
        }
        let owner = super::world::Player::of(ctx, Some(at))?.carry_key()?;
        let sum = shared_springs(ctx.thread(), kit_modifiers(at)?, MOVEMENT_LIST)?;
        Some(Self { player: Player::new(ctx.thread(), at), owner, shared: SharedSpringMovement::from_value(sum)? })
    }

    pub fn owner(&self) -> Key {
        self.owner
    }

    pub fn shared(&self) -> SharedSpringMovement {
        self.shared
    }

    /// Its animations selected again this tick (m_need_to_select_animations, +33Eh, a simulation
    /// field): movement_speed (0x2DBB50) is read only by select_animations (0x2D9690), which
    /// tick_animations runs only when it is set.
    pub fn reselect(self) {
        self.player.refresh();
    }
}

/// Identity of the player whose state ends at this hook.
pub fn saving_player(ctx: &Context<'_>) -> Option<Key> {
    // SAFETY: EBX is base_player::serialize's live player.
    super::world::Player::of(ctx, unsafe { raw::site::carry_save::player(ctx) })?.carry_key()
}

pub fn write_movement(ctx: &Context<'_>, value: SharedSpringMovement) {
    // SAFETY: EDI is base_player::serialize's live writer.
    if let Some(writer) = unsafe { raw::site::carry_save::writer(ctx) } {
        carry_runtime::write_bytes(writer, &value.encode());
    }
}

pub fn loaded_movement(ctx: &Context<'_>) -> Option<(Key, Option<SharedSpringMovement>)> {
    // SAFETY: EBX is base_player::deserialize's live player and ESI its bounded reader.
    let (at, reader) = unsafe { (raw::site::carry_load::player(ctx), raw::site::carry_load::reader(ctx)?) };
    let value = carry_runtime::read_bytes(reader).and_then(SharedSpringMovement::decode);
    Some((super::world::Player::of(ctx, at)?.carry_key()?, value))
}

/// apply_modifier (0x2D5AE6): EAX the kit's modifiers, ESI the index.
pub fn shared_modifier(ctx: &mut Context<'_>) {
    use raw::site::artefact_shared_modifier as site;
    // SAFETY: the getter's own registers.
    let (modifiers, index) = unsafe { (site::modifiers(ctx), site::index(ctx)) };
    add_shared_springs(ctx, modifiers, index);
}

/// apply_modifiers' loop (0x2D5C18): EBX the kit's modifiers, EAX the index.
pub fn shared_modifiers(ctx: &mut Context<'_>) {
    use raw::site::artefact_shared_modifiers as site;
    // SAFETY: the getter's own registers.
    let (modifiers, index) = unsafe { (site::modifiers(ctx), site::index(ctx)) };
    add_shared_springs(ctx, modifiers, index);
}

/// What a shared Onyx's `phase` does to a hit of `kind` on the part named `part`: none when it
/// protects against another type or not that part (its config's parts, +0C90h).
fn onyx_protection(onyx: raw::Artefact, phase: Phase, kind: u32, part: *const u8) -> Option<OnyxProtection> {
    // SAFETY: a carried Onyx (its vtable checked), its config's numbers and parts; the part's
    // name is the live pool's C string.
    unsafe {
        let onyx = onyx.onyx();
        if *onyx.hit_kind() != kind {
            return None;
        }
        let (first, end) = (onyx.parts()?, onyx.parts_end()?);
        if !(0..end.index_from(first).unwrap_or(0)).any(|at| name_equal(first.at(at).name(), part)) {
            return None;
        }
        Some(onyx_values(onyx, phase))
    }
}

fn onyx_values(onyx: raw::SkillOnyx, phase: Phase) -> OnyxProtection {
    // SAFETY: both callers hold a checked Onyx object at its protect callback.
    unsafe {
        match phase {
            Phase::Passive => OnyxProtection {
                damage_add: *onyx.passive_damage_add(),
                damage_mul: *onyx.passive_damage_mul(),
                piercing_add: *onyx.passive_piercing_add(),
                piercing_mul: *onyx.passive_piercing_mul(),
                absorb: None,
            },
            Phase::Active => OnyxProtection {
                damage_add: *onyx.active_damage_add(),
                damage_mul: *onyx.active_damage_mul(),
                piercing_add: *onyx.active_piercing_add(),
                piercing_mul: *onyx.active_piercing_mul(),
                absorb: Some(*onyx.absorb()),
            },
        }
    }
}

/// Resonance and Cascade before a part's protectors (hit_by_type 0x32A020): each shared Onyx's
/// passive, then one shared active when none of the recipient's own Onyx is active (patch 54:
/// active Onyx reduce a hit once), as the Onyx's own protect does.
pub fn shared_protection(ctx: &mut Context<'_>) {
    use raw::site::artefact_shared_protection as site;
    // SAFETY: hit_by_type's pool, its model's player, the hit and the two floats it changes
    // live for the hit.
    unsafe {
        let (Some(pool), Some(hit), Some(damage), Some(frame)) =
            (site::pool(ctx), site::hit(ctx), site::damage(ctx), site::frame(ctx))
        else {
            return;
        };
        let (Some(piercing), Some(recipient)) = (frame.piercing(), pool.model().and_then(|model| model.owner())) else {
            return;
        };
        let roster = Roster::of(ctx.thread(), recipient.world_core());
        let (passives, actives) = shared(roster, Player::new(ctx.thread(), recipient), SharedKind::Both(Kind::Onyx));
        let (kind, part) = (*hit.kind(), pool.name() as *const u8);
        let own_active = active_onyx(recipient);
        let protections = passives
            .iter()
            .filter_map(|onyx| onyx_protection(onyx, Phase::Passive, kind, part).map(|p| (p, power(ctx.thread(), onyx, Phase::Passive))))
            .chain(
                actives
                    .iter()
                    .filter(|_| !own_active)
                    .take(1)
                    .filter_map(|onyx| onyx_protection(onyx, Phase::Active, kind, part).map(|p| (p, power(ctx.thread(), onyx, Phase::Active)))),
            );
        let mut result = None;
        for (protection, power) in protections {
            let (d, p) = result.unwrap_or((*damage.value(), *piercing.value()));
            result = Some(protection.at_power(power, d, p));
        }
        if let Some((d, p)) = result {
            *damage.value() = d;
            *piercing.value() = p;
        }
    }
}

/// A shared Lifebone's record for the part named `part` (its passive's, +354h).
fn lifebone_regeneration(lifebone: raw::Artefact, part: *const u8) -> Option<LifeboneRegeneration> {
    // SAFETY: a carried Lifebone (its vtable checked) and its config's records; the part's
    // name is the live pool's C string.
    unsafe {
        let lifebone = lifebone.lifebone();
        let (first, end) = (lifebone.regeneration()?, lifebone.regeneration_end()?);
        let record = (0..end.index_from(first).unwrap_or(0)).map(|at| first.at(at)).find(|record| name_equal(record.name(), part))?;
        Some(regeneration_values(record))
    }
}

fn regeneration_values(record: raw::LifeboneRegeneration) -> LifeboneRegeneration {
    // SAFETY: the Lifebone owns this live regeneration record.
    unsafe {
        LifeboneRegeneration {
            rate_add: *record.rate_add(),
            rate_mul: *record.rate_mul(),
            delay_add: *record.delay_add(),
            delay_mul: *record.delay_mul(),
            limit_add: *record.limit_add(),
            limit_mul: *record.limit_mul(),
        }
    }
}

/// A damage model update loops over one player's pools. Only allies with
/// Resonance can share a passive Lifebone. Keep just their vector indices
/// across the loop, never players, inventory references or effect values.
/// The model is the player's own (base_player::tick 0x2DAAF3, damage_model::update's only
/// caller; 0x2E504E reads it unconditionally), its owner bound at the player's making (0x2D7064).
pub fn resonance_candidates(ctx: &Context<'_>) -> srp_validate::Places {
    // SAFETY: EAX at the loop head is the live damage model from the caller.
    let model = unsafe { raw::site::artefact_begin_pools::model(ctx) }.expect("damage_model::update has its model");
    // SAFETY: the model is bound to the player for the whole update.
    let player = unsafe { model.owner() }.expect("a damage model has its player");
    // SAFETY: the player holds its world during the tick.
    let roster = Roster::of(ctx.thread(), unsafe { player.world_core() });
    let ally = Player::new(ctx.thread(), player).allies();
    let mut candidates = srp_validate::Places::EMPTY;
    for (place, carrier) in roster.indexed() {
        if ally(carrier) && skills(carrier.get()).reach(Phase::Passive).is_some() {
            candidates = candidates.with(place);
        }
    }
    candidates
}

/// Resonance at a part's regeneration tick (body_part::regenerate 0x32A53F, after its own
/// modifiers, before patch 94's): each shared Lifebone's record for the part, as its own
/// regeneration modifier does. EAX the delay, the frame's rate and limit.
pub fn shared_regeneration(ctx: &mut Context<'_>) {
    use raw::site::medical_regenerate as site;
    let delay = ctx.reg(Reg::Eax);
    // SAFETY: body_part::regenerate's pool, its model's player and the frame's locals live for
    // the tick.
    let delay = unsafe {
        let (Some(pool), Some(frame)) = (site::pool(ctx), site::frame(ctx)) else {
            return;
        };
        let Some(recipient) = pool.model().and_then(|model| model.owner()) else {
            return;
        };
        let roster = Roster::of(ctx.thread(), recipient.world_core());
        let roster = match super::artefact_skills_gate_Pools.read(ctx.thread()) {
            crate::artefact_skills::Pools::Outside => roster,
            crate::artefact_skills::Pools::Candidates(places) => roster.restricted(places),
        };
        let (passives, _) = shared(roster, Player::new(ctx.thread(), recipient), SharedKind::Both(Kind::Lifebone));
        let part = pool.name() as *const u8;
        let mut tick = None;
        for (record, power) in passives.iter().filter_map(|item| lifebone_regeneration(item, part).map(|r| (r, power(ctx.thread(), item, Phase::Passive)))) {
            let native = Regeneration { rate: *frame.rate(), delay_ms: delay, limit: *frame.limit() };
            tick = Some(record.at_power(tick.unwrap_or(native), power));
        }
        let Some(tick) = tick else {
            return;
        };
        *frame.rate() = tick.rate;
        *frame.limit() = tick.limit;
        tick.delay_ms
    };
    ctx.set_reg(Reg::Eax, delay);
}


pub(super) fn wear(item: raw::Artefact) -> ArtefactWear {
    // SAFETY: the live artefact base owns the initialized use count.
    ArtefactWear::new(unsafe { *item.uses_spent() })
}

fn set_wear(item: raw::Artefact, wear: ArtefactWear) {
    // SAFETY: each caller holds the live artefact in its simulation or load hook.
    unsafe { *item.uses_spent() = wear.uses() };
}

pub fn wear_init(ctx: &mut Context<'_>) {
    // SAFETY: the site holds the live artefact base.
    if let Some(item) = unsafe { raw::site::artefact_wear_init::item(ctx) } {
        set_wear(item, ArtefactWear::FRESH);
    }
}

pub fn wear_spawn(ctx: &mut Context<'_>) {
    // SAFETY: the site holds the live artefact base.
    if let Some(item) = unsafe { raw::site::artefact_wear_spawn::item(ctx) } {
        set_wear(item, ArtefactWear::FRESH);
    }
}

pub fn wear_save(ctx: &mut Context<'_>) {
    use raw::site::artefact_wear_save as site;
    // SAFETY: the serializer holds this live artefact and the writer for its state.
    let (Some(item), Some(writer)) = (unsafe { site::item(ctx) }, unsafe { site::writer(ctx) }) else { return };
    let wear = wear(item);
    let state = ctx.reg(Reg::Eax) as u8;
    if let Some(byte) = wear.inline(state) {
        ctx.set_reg8(Reg::Eax, byte);
    } else {
        let [lo, hi] = wear.uses().to_le_bytes();
        super::carry_runtime::write_bytes(writer, &[ArtefactWear::EXTENDED, lo, hi]);
        // The native writer appends the ordinary state byte after the extension.
    }
}

pub fn wear_load(ctx: &mut Context<'_>) {
    use raw::site::artefact_wear_load as site;
    // SAFETY: the deserializer holds the live artefact and its reader just after the first byte.
    let Some(item) = (unsafe { site::item(ctx) }) else { return };
    let byte = ctx.reg(Reg::Eax) as u8;
    let (state, wear) = if byte == ArtefactWear::EXTENDED {
        let Some([lo, hi, state]) = (unsafe { site::reader(ctx) }).and_then(super::carry_runtime::read_bytes) else { return };
        (state, ArtefactWear::new(u16::from_le_bytes([lo, hi])))
    } else { ArtefactWear::from_inline(byte) };
    set_wear(item, wear);
    ctx.set_reg(Reg::Eax, u32::from(state));
}

/// The Pilgrim container's restoration at a player's tick (`battery.carrier_tick`: EDI now, EBP the
/// tick's ms): a living holder whose current kit restores ([`SrpModifier::ArtefactRestore`]) gets
/// the tick's uses back on each worn copy in its passive, at the same rate the quick slot
/// shows. Armed copies and the clouds of earlier throws keep the charge they fired with. A
/// restored Spring's movement node is read at the next selection of the holder's animations, so
/// one is asked for this tick, as a Spring linked or unlinked is.
pub fn restore(ctx: &Context<'_>) {
    use raw::site::battery_carrier_tick as site;
    // SAFETY: base_player::tick's live player.
    let Some(player) = (unsafe { site::player(ctx) }) else { return };
    // SAFETY: the live player's alive byte.
    if unsafe { *player.alive() } == 0 {
        return;
    }
    let resting = || contained(player).filter(|&(_, _, state)| state == State::Passive);
    if resting().all(|(copy, ..)| wear(copy) == ArtefactWear::FRESH) {
        return;
    }
    let Some(restoration) = Restoration::per_second(super::srp_modifiers::of(ctx.thread(), player, SrpModifier::ArtefactRestore))
    else {
        return;
    };
    let (rate, now, elapsed) = (holder_rate(ctx.thread(), player), GameTime(ctx.reg(Reg::Edi)), ctx.reg(Reg::Ebp));
    let mut spring = false;
    for (copy, kind, _) in resting() {
        let worn = wear(copy);
        let restored = restoration.restored(worn, copy_rate(Some(kind), rate), now, elapsed);
        if restored != worn {
            set_wear(copy, restored);
            spring |= kind == keeper::Kind::Spring;
        }
    }
    if spring {
        Player::new(ctx.thread(), player).refresh();
    }
}

pub(super) fn spend_use(item: raw::Artefact) {
    set_wear(item, wear(item).after_use());
}

pub fn wear_use(ctx: &mut Context<'_>) {
    // SAFETY: the site holds the live artefact base.
    if let Some(item) = unsafe { raw::site::artefact_wear_use::item(ctx) }
        && artefact_kind(item).is_some_and(wears) {
        spend_use(item);
    }
}

/// Both sound and trap contacts use the same active copies. Own copies take
/// room first, including passive ones. A shared copy keeps its original holder.
fn active_rattles(thread: &Thread, player: raw::Player) -> impl Iterator<Item = raw::Artefact> + '_ {
    let local = own(thread, player, SharedKind::Rattle)
        .filter(|own| own.counts && own.copy.state == State::Active)
        .map(|own| own.copy.at);
    // SAFETY: the emitting or touching player owns this world reference for the hook.
    let roster = Roster::of(thread, unsafe { player.world_core() });
    let (_, lent) = shared(roster, Player::new(thread, player), SharedKind::Rattle);
    local.chain(lent.copies.into_iter().flatten())
}

/// The trap checks the effective stance on every contact. Rising over an armed
/// trap can trigger it immediately. Only active protection travels via Cascade.
pub fn bypasses_trap(ctx: &Context<'_>) -> bool {
    use raw::site::artefact_trap_contact as site;
    // SAFETY: query_overlapping_objects keeps its sensor and this loose_ptr
    // alive until the contact loop finishes. Other sensors use this loop too.
    let owner = unsafe {
        let Some(sensor) = site::sensor(ctx) else { return false };
        if *sensor.vtable() != raw::image::TRAP_SENSOR_VTABLE {
            return false;
        }
        site::contact(ctx).and_then(|entry| entry.holder()?.object()?.owner())
    };
    // SAFETY: the live physics owner's player cast is the same one the
    // trap uses to measure distance. Bodies without a player pass through.
    let Some(player) = owner.and_then(|owner| unsafe { raw::engine_collision_owner(Some(owner)) }) else {
        return false;
    };
    let body = Player::new(ctx.thread(), player);
    if skills(player).rattle_ii() && body.stance() == Stance::Crouched
        && passive_rattles(ctx.thread(), player).next().is_some()
    {
        return true;
    }
    active_rattles(ctx.thread(), player)
        .any(|item| holder(item).is_some_and(|carrier| skills(carrier).rattle_ii()))
}

/// Patch 59 asks once per sound, on the thread creating the proxy. The sound
/// thread reads only the resulting quiet mark, never the active roster.
pub fn rattle_gains(ctx: &Context<'_>) {
    use raw::site::artefact_rattle_gains as site;
    // SAFETY: patch 59 passes the emitting player and storage for both gains.
    let (player, out) = unsafe {
        let Some(frame) = site::frame(ctx) else { return };
        let (Some(player), Some(out)) = (frame.player(), frame.gains()) else { return };
        (player, out)
    };
    let mut gains = RattleGains::NORMAL;
    for item in active_rattles(ctx.thread(), player) {
        // SAFETY: active_rattles checked the Rattle vtable before reading its fields.
        let (steps, shots) = unsafe { (*item.rattle().active_steps(), *item.rattle().active_shots()) };
        gains.apply(steps, shots, power(ctx.thread(), item, Phase::Active));
    }
    // SAFETY: the caller owns this two-float result until the hook returns.
    unsafe {
        *out.steps() = gains.steps;
        *out.shots() = gains.shots;
    }
}

pub fn onyx_passive(ctx: &Context<'_>) -> bool {
    use raw::site::artefact_onyx_passive as site;
    // SAFETY: protect owns the item and hit arguments at this site.
    unsafe { apply_onyx(ctx.thread(), site::item(ctx), site::frame(ctx), Phase::Passive) }
}

pub fn onyx_active(ctx: &Context<'_>) -> bool {
    use raw::site::artefact_onyx_active as site;
    // SAFETY: protect owns the item and hit arguments at this site.
    unsafe { apply_onyx(ctx.thread(), site::item(ctx), site::frame(ctx), Phase::Active) }
}

fn apply_onyx(thread: &Thread, item: Option<raw::Artefact>, frame: Option<raw::OnyxHitArgs>, phase: Phase) -> bool {
    let (Some(item), Some(frame)) = (item, frame) else { return false };
    let power = power(thread, item, phase);
    if power == 1.0 { return false; }
    // SAFETY: the caller holds the live Onyx and the two floats of its protect callback.
    unsafe {
        let (Some(d), Some(p)) = (frame.damage(), frame.piercing()) else { return false };
        let values = onyx_values(item.onyx(), phase);
        (*d.value(), *p.value()) = values.at_power(power, *d.value(), *p.value());
    }
    true
}

pub fn heal_amount(ctx: &mut Context<'_>) {
    // SAFETY: patch 54 keeps its Lifebone in EDI throughout the heal loop.
    if let Some(item) = unsafe { raw::site::artefact_heal_amount::item(ctx) } {
        ctx.set_xmm_f32(0, ctx.xmm_f32(0) * power(ctx.thread(), item, Phase::Active));
    }
}

pub(super) fn worn_resource(thread: &Thread, item: raw::Artefact) -> Option<raw::MedicalEffectResource> {
    crate::forest_glow::worn_glow(thread, artefact_kind(item)?, power(thread, item, Phase::Active)).map(|kept| kept.resource())
}

pub fn wear_glow(ctx: &mut Context<'_>) -> bool {
    // SAFETY: play_effect holds its live artefact in EBX. The selected resource
    // is retained for the process and is passed to emit in ESI.
    if let Some(item) = unsafe { raw::site::artefact_wear_glow::item(ctx) }
        && let Some(resource) = worn_resource(ctx.thread(), item) {
        ctx.set_reg(Reg::Esi, resource.address());
        return true;
    }
    false
}

pub fn fall(ctx: &mut Context<'_>) {
    // SAFETY: the native landing owns its player in EDI.
    if let Some(player) = unsafe { raw::site::artefact_fall::player(ctx) } {
        ctx.set_xmm_f32(0, ctx.xmm_f32(0) * (1.0 - landing_power(ctx.thread(), player)).max(0.0));
    }
}

pub fn fatal_fall(ctx: &mut Context<'_>) {
    // SAFETY: the native landing owns its player in EDI.
    if let Some(player) = unsafe { raw::site::artefact_fatal_fall::player(ctx) } {
        ctx.set_xmm_f32(0, ctx.xmm_f32(0) * (1.0 - landing_power(ctx.thread(), player)).max(0.0));
    }
}
