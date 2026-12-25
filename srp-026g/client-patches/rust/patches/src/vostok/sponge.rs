//! Patch 59, the Sponge: its native side. The rules are the sponge crate's
//! (`machine`, `record`); this module is the object in the game's
//! memory and what the game does for it, written again from the C version
//! (sponge_a_026g.c, 0.28d0's artefact_sponge_core 0x5136E0..0x515270 on
//! 0.26g's interfaces): its slots, its body, its zone, its splash, its cook. Every game fact is a row of the raw tables (fields_026g.tsv
//! `skhid::sponge` and the kinds it names, engine_026g.tsv); the proofs are
//! client_patch.md section 3.52 and docs/notes/sponge.md.
//!
//! The object is Rattle's (artefact<artefact_rattle_core>, 360h bytes, built
//! by its constructor 0x25FA10: a bare artefact_base and its drawable at
//! +340h), then the sponge's fields (`skhid::sponge`, 8C8h bytes). Its
//! vtables are the generated copies of patch `sponge`'s TOML (Rattle's with
//! ten slots ours, its drawable's, grenade_core's hit inflictor's).
//!
//! A sponge is destroyed when the game drops the last hold on it: the
//! anomaly that spawned it keeps it for the whole match, so that is at the
//! match's end, when the world goes, in whatever order its parts go. So the
//! destructor touches nothing the world owns (as 0.26g's own destructors of
//! the same things): the physics world, the holder's pool and the scene's
//! list are only forgotten; what is the sponge's own goes.

use core::ffi::c_void;
use core::num::NonZeroU32;
use core::sync::atomic::{AtomicU32, Ordering};

use ::sponge::gas::{self, Gas, Index, Mask, Slot};
use ::sponge::machine::{self, Consumed, Effect, Event, Hold, Physics, Rules, State, Step, Thrower};
use ::sponge::record::{self, Field, Motion, Saved};
use ::sponge::{GameTime, Place, TICK};
use artefact_carry::{carry::Time, ground::Drop, keeper::Kind};
use srp_validate::world::{ArtefactWear, WearRate};

use super::{artefact_skills, carry_ground::GroundItem, explosion};

use super::world::{PhysicsWorld, read};
use super::{Context, GameCell, Handle, Reg, Thread};
use crate::raw;

type Matrix = [f32; 16];

const IDENTITY: Matrix = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
/// The game's artefact states (+280h): artefact_base's, and the two the
/// sponge shows it (armed: in the hand or the air; its cloud).
const ST_NONE: u32 = 0;
const ST_PASSIVE: u32 = 3;
const ST_ACTIVE: u32 = 4;
const ST_DEAD: u32 = 5;
const ST_ARMED: u32 = record::STATE_ARMED as u32;
const ST_ZONE: u32 = record::STATE_EXPLODED as u32;
/// The inventory's grenade slot of none (m_grenade_slot 17h; its 23 slots).
const NO_SLOT: u32 = 0x17;
const SLOTS: u32 = 0x17;
/// data/type of the Sponge (the cook's switch reads it before `add eax,-3`).
const TYPE_SPONGE: u32 = 12;
/// The zone's own "no hit yet" (+1CCh, as 0x31B9A0 resets it).
const ZONE_NO_HIT: u32 = u32::MAX;
/// The id of the inflictor's hits: none, as grenade_core's (0x303653). A
/// part keeps its largest damage of any other id until it regenerates and
/// takes a later hit of that id only past it (hit_by_type 0x32A136): with
/// one id every cloud tick after the first came to nothing.
const NO_HIT_ID: u32 = u32::MAX;
/// Sound and effect zones moved with the explosion.
const MAX_ZONES: u32 = 4;
/// The resource classes of the sponge's query.
const CLASS_MODEL: u32 = 0xF;
const CLASS_PARTICLE: u32 = 0x3D;
const CLASS_DAMAGE_ZONE: u32 = 0x75;
/// Model, particle, sound, ordinary zone, then one zone per independent cloud.
const REQUESTS: usize = 4 + gas::CAPACITY;
const _: () = assert!(raw::Sponge::SIZE == 0x6C8 + gas::CAPACITY * raw::SpongeGas::SIZE);
const _: () = assert!(raw::SpongeGas::SIZE == 8 + core::mem::size_of::<Slot>());
/// The modifiers the splash and the throw take (0x30A3A0, 0x30A3D3, 0x30A2CC).
const M_DAMAGE: u32 = 11;
const M_RADIUS: u32 = 12;
const M_THROW: u32 = 27;
/// 0.69d0's sensor: its way swept with spheres of the body's radius.
const SENSOR_RADIUS: f32 = 0.1;
const SENSOR_STEPS: u32 = 16;
/// The ray to the floor below a burst, as a carried artefact's drop finds
/// its own (carry_ground): down from 0.1 m above it (the walker collision
/// can lie a little above the drawn ground a body touches), 200 m long,
/// meeting the walker collision alone (group 24h, mask 2: the foot IK's; not
/// the players, their hit models, the thrown bodies or the batteries).
const DOWN: [f32; 3] = [0.0, -1.0, 0.0];
const FLOOR_LIFT: f32 = 0.1;
const FLOOR_REACH: f32 = 200.0;
const WALKER_GROUP: u32 = 0x24;
const WALKER_MASK: u32 = 2;
/// The physics world's group and mask of a thrown body (grenade_core's 0x303C10).
const BODY_GROUP: u32 = 0x818;
const BODY_MASK: u32 = 8;

macro_rules! at {
    ($h:expr) => {
        $h.address() as usize as *mut c_void
    };
}

/// A sponge (an artefact whose vtable is the Sponge's copy).
#[derive(Clone, Copy)]
pub struct Sponge<'t> {
    this: raw::Sponge,
    thread: &'t Thread,
}

impl<'t> Handle<'t> for Sponge<'t> {
    type Raw = raw::Artefact;
    unsafe fn from_raw(thread: &'t Thread, native: Option<raw::Artefact>) -> Option<Self> {
        // SAFETY: the generated slot entries of the Sponge's vtable alone make
        // one, so the artefact is a sponge (its object is skhid::sponge's).
        native.map(|a| Sponge { this: unsafe { a.sponge() }, thread })
    }
}

/// A sponge's drawable (+340h), as the scene's loop calls its draw.
pub struct SpongeDrawable<'t> {
    sponge: Sponge<'t>,
    drawable: raw::SceneDrawable,
}

impl<'t> Handle<'t> for SpongeDrawable<'t> {
    type Raw = raw::SceneDrawable;
    unsafe fn from_raw(thread: &'t Thread, native: Option<raw::SceneDrawable>) -> Option<Self> {
        let drawable = native?;
        // SAFETY: only the Sponge's drawable vtable's entry makes one: the
        // drawable at a sponge's +340h.
        let sponge = Sponge { this: unsafe { drawable.artefact().sponge() }, thread };
        Some(SpongeDrawable { sponge, drawable })
    }
}

/// A sponge's hit inflictor (+68Ch), as a hit asks it.
pub struct SpongeInflictor {
    inflictor: raw::HitInflictor,
}

impl<'t> Handle<'t> for SpongeInflictor {
    type Raw = raw::HitInflictor;
    unsafe fn from_raw(_: &'t Thread, native: Option<raw::HitInflictor>) -> Option<Self> {
        native.map(|inflictor| SpongeInflictor { inflictor })
    }
}

impl SpongeInflictor {
    pub(in crate::vostok) fn raw(&self) -> raw::HitInflictor {
        self.inflictor
    }

    /// Where it is: the address of its position (as 0.26g's getter 0x346480,
    /// `lea eax,[ecx+10h]`, the C version's slot).
    pub fn position(&self) -> u32 {
        // SAFETY: a live sponge's inflictor (its slot entry's ECX).
        (unsafe { self.inflictor.position() }) as usize as u32
    }
}

macro_rules! handle {
    ($name:ident, $raw:ty, $what:literal) => {
        #[doc = $what]
        pub struct $name($raw);
        impl<'t> Handle<'t> for $name {
            type Raw = $raw;
            unsafe fn from_raw(_: &'t Thread, native: Option<$raw>) -> Option<Self> {
                native.map($name)
            }
        }
        impl $name {
            pub(in crate::vostok) fn raw(&self) -> $raw {
                self.0
            }
        }
    };
}
handle!(SpongeWriter, raw::BufferWriter, "The writer a world is saved through (a sponge's serialize slot).");
handle!(SpongeReader, raw::BufferReader, "The reader a world is loaded through (its deserialize slot).");
/// A runtime callback's sponge (the boost function's object): a binding the
/// generated entry makes; none for a null object.
pub struct SpongeCallee<'t>(Option<Sponge<'t>>);

impl<'t> SpongeCallee<'t> {
    /// # Safety
    /// `native` is the object our boost function names: a live sponge.
    pub unsafe fn bind(thread: &'t Thread, native: Option<raw::Artefact>) -> Self {
        SpongeCallee(unsafe { Sponge::from_raw(thread, native) })
    }

    pub fn sponge(&self) -> Option<&Sponge<'t>> {
        self.0.as_ref()
    }
}

/// A sponge's query's results (its loaded callback), as a binding.
pub struct SpongeLoad(Option<raw::QueriesResult>);

impl SpongeLoad {
    /// # Safety
    /// `native` is the query's live results, through the callback.
    pub unsafe fn bind(_: &Thread, native: Option<raw::QueriesResult>) -> Self {
        SpongeLoad(native)
    }
}

// ---- the game's memory ---------------------------------------------------

fn read_matrix(at: *mut f32) -> Matrix {
    // SAFETY: callers name a 16-f32 field of a live object.
    unsafe { core::ptr::read_unaligned(at.cast::<Matrix>()) }
}

fn write_matrix(at: *mut f32, m: &Matrix) {
    // SAFETY: as read_matrix.
    unsafe { core::ptr::write_unaligned(at.cast::<Matrix>(), *m) }
}

fn position(m: &Matrix) -> [f32; 3] {
    [m[12], m[13], m[14]]
}

fn allocator() -> Option<*mut c_void> {
    // SAFETY: the image's allocator slot, set before any match.
    let allocator = unsafe { raw::image::game_allocator().allocator() }?;
    Some(at!(allocator))
}

fn acquire(references: *mut u32) {
    // SAFETY: a live resource's intrusive count, atomic as the game's.
    unsafe { AtomicU32::from_ptr(references).fetch_add(1, Ordering::AcqRel) };
}

/// One reference less; true when it was the last (the caller releases it).
fn drop_reference(references: *mut u32) -> bool {
    // SAFETY: as acquire.
    unsafe { AtomicU32::from_ptr(references).fetch_sub(1, Ordering::AcqRel) == 1 }
}

fn release_zone(zone: raw::DamageZone) {
    // SAFETY: a zone resource we hold one reference of, given back once.
    unsafe {
        if drop_reference(zone.references()) {
            raw::engine_release_zone(Some(zone), zone.references());
        }
    }
}

fn release_config(config: raw::ConfigResource) {
    // SAFETY: as release_zone, a config resource.
    unsafe {
        if drop_reference(config.references()) {
            raw::engine_release_config(Some(config), config.references());
        }
    }
}

/// A config's child `key` (0xF6B10), if it has one.
fn child(table: raw::EngineCfg, key: &core::ffi::CStr) -> Option<raw::EngineCfg> {
    // SAFETY: a live config value; operator[] and value_exists read it.
    unsafe {
        if raw::engine_cfg_has(Some(table), key.as_ptr().cast()) == 0 {
            return None;
        }
        raw::engine_cfg_child(Some(table), key.as_ptr().cast())
    }
}

/// A config's child `key` the loaders read whether or not it exists (the
/// game's operator[] answers a missing key with its empty value).
fn must(table: raw::EngineCfg, key: &core::ffi::CStr) -> raw::EngineCfg {
    // SAFETY: as child; operator[] always returns a value.
    unsafe { raw::engine_cfg_child(Some(table), key.as_ptr().cast()) }.expect("operator[] answers every key")
}

const CFG_FLOAT: u16 = 2;

fn kind_of(value: raw::EngineCfg) -> u16 {
    // SAFETY: a live config value.
    unsafe { read(value.node_type()) }
}

fn count_of(value: raw::EngineCfg) -> u16 {
    // SAFETY: as kind_of.
    unsafe { read(value.count()) }
}

fn bits_of(value: raw::EngineCfg) -> u32 {
    // SAFETY: as kind_of.
    unsafe { read(value.data()) }
}

fn item(table: raw::EngineCfg, index: u16) -> Option<raw::EngineCfg> {
    // SAFETY: a table's children, `index` below its count.
    (index < count_of(table)).then(|| unsafe { table.children() }).flatten().map(|first| unsafe { first.at(index.into()) })
}

/// A number as the loaders read one: a float, or an int converted (0.28's 0x543930, 0.26g's 0x309B9D).
fn number(value: raw::EngineCfg) -> f32 {
    let bits = bits_of(value);
    if kind_of(value) == CFG_FLOAT { f32::from_bits(bits) } else { bits as i32 as f32 }
}

/// 0.28's `imul eax,[eax],3E8h`: seconds in ms (a float's taken whole).
fn whole_ms(value: raw::EngineCfg) -> u32 {
    let bits = bits_of(value);
    if kind_of(value) == CFG_FLOAT { (f32::from_bits(bits) as i32 as u32).wrapping_mul(1000) } else { bits.wrapping_mul(1000) }
}

fn text(value: raw::EngineCfg) -> *const u8 {
    // SAFETY: a text node's string (relocated by the loader).
    unsafe { value.text() }
}

// ---- the sponge's own fields --------------------------------------------

impl<'t> Sponge<'t> {
    pub(in crate::vostok) fn raw(&self) -> raw::Artefact {
        self.artefact()
    }
}

impl<'t> Sponge<'t> {
    fn artefact(&self) -> raw::Artefact {
        // SAFETY: the object is Rattle's at +0.
        unsafe { self.this.artefact() }
    }

    fn item(&self) -> raw::Item {
        // SAFETY: every artefact's inventory item at +0.
        unsafe { self.artefact().item() }
    }

    pub fn id(&self) -> u32 {
        self.this.address()
    }

    pub fn state(&self) -> State {
        // SAFETY: +41Ch holds a machine::State (repr C), written only here;
        // zeroed by the constructor (State::Held), 4-aligned.
        unsafe { core::ptr::read(self.this.state().cast::<State>()) }
    }

    fn set_state(&self, state: State) {
        // SAFETY: as state.
        unsafe { core::ptr::write(self.this.state().cast::<State>(), state) }
    }

    fn game_state(&self) -> u32 {
        // SAFETY: artefact_base's state, of a live artefact.
        unsafe { read(self.artefact().state()) }
    }

    fn set_game_state(&self, state: u32) {
        // SAFETY: as game_state.
        unsafe { *self.artefact().state() = state }
    }

    fn inventory(&self) -> Option<raw::Inventory> {
        // SAFETY: the item's inventory, 0 out of one.
        unsafe { self.item().inventory() }
    }

    fn slot(&self) -> u32 {
        // SAFETY: the item's slot, 17h out of one.
        unsafe { read(self.item().inventory_slot()) }
    }

    fn world(&self) -> Option<raw::CoreWorld> {
        // SAFETY: the world it is registered in (set_world), 0 before.
        unsafe { self.item().world() }
    }

    fn physics_world(&self) -> Option<raw::BulletPhysicsWorld> {
        // SAFETY: the registered world's physics world.
        self.world().and_then(|w| unsafe { w.physics() })
    }

    /// Its holder: the player whose inventory it is in.
    fn holder(&self) -> Option<raw::Player> {
        // SAFETY: an inventory's holder interface is a base_player's (+108h).
        self.inventory().and_then(|i| unsafe { i.holder() }).map(|h| unsafe { h.player() })
    }

    fn body(&self) -> Option<raw::BtDynamicRigidBody> {
        // SAFETY: its body field, ours.
        unsafe { self.this.body() }
    }

    fn zone(&self) -> Option<raw::DamageZone> {
        // SAFETY: its zone field, ours (a resource it holds).
        unsafe { self.this.zone() }
    }

    fn gas(&self, index: Index) -> raw::SpongeGas {
        // SAFETY: Index is bounded by the fixed array in this Sponge.
        unsafe { self.this.gas().at(index.get()) }
    }

    fn gas_slot(&self, index: Index) -> Slot {
        // SAFETY: the aligned field holds a Slot, initially zero (Vacant).
        unsafe { self.gas(index).slot().cast::<Slot>().read() }
    }

    fn set_gas_slot(&self, index: Index, slot: Slot) {
        // SAFETY: as gas_slot. Only the simulation thread changes it.
        unsafe { self.gas(index).slot().cast::<Slot>().write(slot) }
    }

    fn gas_zone(&self, index: Index) -> Option<raw::DamageZone> {
        // SAFETY: the resource held by this slot until destruction.
        unsafe { self.gas(index).zone() }
    }

    fn transform(&self) -> Matrix {
        // SAFETY: its m_transform field.
        read_matrix(unsafe { self.this.transform() })
    }

    fn set_transform(&self, m: &Matrix) {
        // SAFETY: as transform.
        write_matrix(unsafe { self.this.transform() }, m)
    }

    fn inflictor(&self) -> raw::HitInflictor {
        // SAFETY: its inflictor, inside it.
        unsafe { self.this.inflictor() }
    }

    /// The inflictor's position: where m_transform is (0.28's slot 2 read the
    /// transform at each call; 0.26g's getter reads the field).
    fn place(&self, m: &Matrix) {
        // SAFETY: the inflictor's three floats.
        unsafe { core::ptr::write_unaligned(self.inflictor().position().cast::<[f32; 3]>(), position(m)) }
    }

    fn cloud_rules(&self, wear: ArtefactWear) -> Rules {
        // SAFETY: the cloud duration initialized from this Sponge's config.
        let rules = Rules { duration_ms: unsafe { read(self.this.duration()) } };
        rules.at_charge(wear.power(WearRate::Sponge))
    }

    fn rules(&self) -> Rules {
        self.cloud_rules(artefact_skills::wear(self.artefact()))
    }

    fn physics_id(world: raw::BulletPhysicsWorld) -> Physics {
        Physics(NonZeroU32::new(world.address()).expect("a handle is never 0"))
    }

    /// The physics world an armed sponge's body is in, from its state's id:
    /// the world it is registered in (the only one a body goes into).
    fn physics_of(&self, physics: Physics) -> Option<raw::BulletPhysicsWorld> {
        self.physics_world().filter(|w| w.address() == physics.0.get())
    }

    /// One event that only changes the state (and the game state 7 at the pull).
    fn step(&self, event: Event) -> Step {
        let step = machine::transition(&self.rules(), self.state(), event);
        self.set_state(step.state);
        if step.effect == Effect::Arm {
            self.set_game_state(ST_ARMED);
        }
        step
    }
}

// ---- players ---------------------------------------------------------------

/// The player of a place, only while the place is in the match (core
/// active_player 0x2D0AB0's test: below the places' end and its bit in
/// +18FD8h, cleared at the tick of a leave by 0x2D2040). A place is never
/// given to another player in a match, so the place names the thrower; a
/// thrower who left gets no credit, and one back in his place does.
/// The current kit's player of a place in the match (core_active_player's
/// walk, no check of whom it names).
fn place_kit_player(world: raw::CoreWorld, place: u8) -> Option<raw::Player> {
    // SAFETY: the live world's place table and its players.
    unsafe {
        let (first, end) = (world.places()?, world.places_end()?);
        let count = (end.address().checked_sub(first.address())? as usize) / raw::CorePlace::SIZE;
        if usize::from(place) >= count || read(world.active_places()) >> place & 1 == 0 {
            return None;
        }
        let entry = first.at(place.into());
        match read(entry.kit()) {
            0 => entry.kit0(),
            1 => entry.kit1(),
            2 => entry.kit2(),
            _ => None,
        }
    }
}

fn place_player(world: raw::CoreWorld, place: u8) -> Option<raw::Player> {
    // SAFETY: the live player's place byte.
    place_kit_player(world, place).filter(|p| unsafe { read(p.place()) } == place)
}

/// The holder's modifier `index` on `b` (0x2D5AE0, weight 1).
fn modified(player: raw::Player, index: u32, b: f32) -> f32 {
    // SAFETY: the live player's profile and current kit's modifiers.
    unsafe {
        let kit = usize::from(read(player.kit()));
        let Some(profile) = player.profile() else { return b };
        if kit >= 3 {
            return b;
        }
        raw::engine_apply_modifier(Some(profile.kits().at(kit).modifiers()), index, b, 1.0)
    }
}

impl Sponge<'_> {
    fn owner_player(&self, place: Option<Place>) -> Option<raw::Player> {
        place_player(self.world()?, place?.get())
    }

    fn holder_thrower(&self) -> Thrower {
        let Some(holder) = self.holder() else { return Thrower::Nobody };
        // SAFETY: the live holder's place byte.
        match Place::new(unsafe { read(holder.place()) }) {
            Some(place) if artefact_skills::skills(holder).sponge_ii() => Thrower::SpongeII(place),
            Some(place) => Thrower::Place(place),
            None => Thrower::Nobody,
        }
    }
}

// ---- the rigid body --------------------------------------------------------

/// The body description 0.28's 0x514400 and 0.26g's grenade 0x303890 both
/// give: {0.3, 0, 0, 0, 0.5, 0, 0.8, 1, 0, 0.005, 0.01 x 3, 1 x 6, 1}.
#[repr(C)]
struct BodyDescription {
    a: [f32; 4],
    b: f32,
    c: f32,
    d: f32,
    e: f32,
    flag: u8,
    pad: [u8; 3],
    f: f32,
    g: [f32; 3],
    h: [f32; 6],
    last: u8,
    pad2: [u8; 3],
}
const _: () = assert!(core::mem::size_of::<BodyDescription>() == 0x50);

impl Sponge<'_> {
    /// Use the default material so contact does not play a metallic bounce.
    fn make_body(&self) {
        let dims = [0.05f32, 0.1, 0.1];
        let scale = [1.0f32; 3];
        let desc = BodyDescription {
            a: [0.3, 0.0, 0.0, 0.0],
            b: 0.5,
            c: 0.0,
            d: 0.8,
            e: 1.0,
            flag: 0,
            pad: [0; 3],
            f: 0.005,
            g: [0.01; 3],
            h: [1.0; 6],
            last: 1,
            pad2: [0; 3],
        };
        // SAFETY: the game's shape and body making, as grenade_core's; the
        // body is ours from here (destroyed by destroy_body).
        unsafe {
            let shape = raw::engine_create_collision_shape(3, dims.as_ptr(), scale.as_ptr(), 0);
            let body = raw::engine_create_rigid_body((&desc as *const BodyDescription).cast(), shape);
            if let Some(body) = body {
                if let Some(shape) = body.shape() {
                    *shape.flags() |= 2;
                }
                if let Some(bullet) = body.bullet() {
                    *bullet.linear_damping() = 0.01;
                    *bullet.angular_damping() = 0.03;
                }
            }
            self.this.set_body(body);
        }
    }

    /// grenade_core's destructor 0x303770's way: the shape, the body's
    /// destructor, its memory to the physics allocator.
    fn destroy_body(&self, body: raw::BtDynamicRigidBody) {
        // SAFETY: our body, not in any physics world we still know; its
        // memory the physics allocator's, freed once.
        unsafe {
            if let Some(shape) = body.shape() {
                raw::engine_destroy_shape(at!(shape));
            }
            let memory = raw::engine_rt_cast_to_void(at!(body));
            raw::engine_body_destroy(Some(body), 0);
            let allocator = raw::image::physics_allocator().allocator();
            raw::engine_pthreads_free(allocator, memory, raw::image::DESTROY_BODY_FUNCTION, raw::image::DESTROY_BODY_FILE, 0x4E);
        }
        // SAFETY: the field ours.
        unsafe { self.this.set_body(None) };
    }

    fn physics_update(&self, world: raw::BulletPhysicsWorld, body: raw::BtDynamicRigidBody) {
        // SAFETY: a live body in a live physics world.
        unsafe {
            let object = raw::engine_body_object(Some(body));
            raw::engine_physics_update(Some(world), object);
        }
    }

    fn contact_fn(&self) -> raw::BoostFunction {
        // SAFETY: its own field.
        unsafe { self.this.contact_fn() }
    }

    /// 0.28's 0x5146E0: into the world's physics at `transform` with
    /// `linear`, no spin; the item count 0, the inventory dirty; its contacts
    /// called back (as grenade_core::throw_grenade 0x303C10, vt+70h) while
    /// it explodes on contact. The physics world it is in now.
    fn launch(&self, transform: &Matrix, linear: [f32; 3]) -> Option<Physics> {
        let world = self.physics_world()?;
        let body = self.body()?;
        self.set_transform(transform); // where its way starts (the sensor's sweep)
        // SAFETY: our body into the registered world's physics world.
        unsafe {
            raw::engine_body_set_transform(Some(body), transform.as_ptr());
            self.place(transform);
            raw::engine_physics_add_body(Some(world), Some(body), BODY_GROUP, BODY_MASK);
            raw::engine_physics_subscribe_contact(Some(world), Some(body), Some(self.contact_fn()));
            raw::engine_body_set_linear_velocity(linear.as_ptr(), at!(body));
            raw::engine_body_set_angular_velocity([0.0f32; 3].as_ptr(), at!(body));
        }
        Some(Sponge::physics_id(world))
    }

    /// Out of the physics world, its contacts' callback out first (0x303D50).
    fn leave_physics(&self, physics: Physics) {
        let (Some(world), Some(body)) = (self.physics_of(physics), self.body()) else { return };
        // SAFETY: our body, in that world.
        unsafe {
            raw::engine_physics_unsubscribe_contact(Some(world), Some(body), Some(self.contact_fn()));
            raw::engine_physics_remove_body(Some(world), Some(body), 1);
        }
    }

    fn hand_transform(&self) -> Matrix {
        let mut out = IDENTITY;
        // SAFETY: the holder's RightMiddle1 bone (0x309F00), the item held.
        unsafe { raw::engine_hand_transform(at!(self.artefact()), out.as_mut_ptr().cast()) };
        out
    }

    /// 0.28's vt+80h: the hand while held, the body in the air.
    fn current_transform(&self) -> Matrix {
        if !matches!(self.state(), State::InAir(_)) && self.inventory().is_some() {
            self.hand_transform()
        } else {
            self.transform()
        }
    }
}

// ---- the damage zone -------------------------------------------------------

/// What a sponge's zone's hits name: its thrower's object (0 none), its
/// inflictor, the item and the charge of this particular throw.
#[repr(C)]
#[derive(Clone, Copy)]
struct Hit {
    zone: u32,
    instigator: u32,
    inflictor: u32,
    item: u32,
    charge: f32,
}

/// The zone hit hooks' state (sponge.zone_hit, sponge.zone_hit_done): no
/// sponge's zone ticking; one ticking; and between a hit's last pushes and
/// its call, the loop's EBX lent to the `push ebx` of the instigator.
/// `repr(C, u32)`: check_sponge_026g.py reads it (the tag, then the hit).
#[repr(C, u32)]
#[derive(Clone, Copy)]
enum ZoneHit {
    Idle,
    Ticking(Hit),
    Lent(Hit, u32),
}

static ZONE_HIT: GameCell<ZoneHit> = GameCell::new(ZoneHit::Idle);

impl Sponge<'_> {
    /// 0.28's 0x51E520 (as 0.26g's anomaly does it, 0x31B9A0): the zone's
    /// geometries' ghosts into the physics world, its timers reset. Its
    /// vt+1Ch activation is damage_zone's 0x75AF0 (`ret 4`): nothing.
    fn zone_on(&self, zone: raw::DamageZone) {
        let Some(world) = self.physics_world() else { return };
        // SAFETY: our zone, the registered world's physics world.
        unsafe {
            zone.set_physics(Some(world));
            raw::engine_sensor_insert(at!(zone.sensor()), at!(world));
            *zone.last_hit() = ZONE_NO_HIT;
            *zone.hitting() = 0;
        }
    }

    fn zone_off(zone: raw::DamageZone, flag: u32) {
        // SAFETY: our zone, active in this world.
        unsafe { raw::engine_zone_deactivate(at!(zone), flag) };
    }

    fn active(zone: raw::DamageZone) -> bool {
        // SAFETY: our zone's flag.
        unsafe { read(zone.active()) != 0 }
    }

    /// Only the one-shot zone belongs to the throw state. Clouds left on the
    /// ground by Sponge II must never block the next pull or release.
    pub fn zone_active(&self) -> bool {
        self.zone().is_some_and(Self::active)
    }

    /// 0.28's +A8h (0x4AE930): the zone's collision, sound and effect zones
    /// at the burst, with their own offsets (local x transform).
    fn zone_place(&self, zone: raw::DamageZone, transform: &Matrix) {
        // SAFETY: the zone owns the first geometry slot when the count is nonzero.
        unsafe {
            if read(zone.geometry_count()) != 0 && let Some(shape) = zone.geometries().and_then(|g| g.geometry()) {
                raw::engine_geometry_set_transform(Some(shape), transform.as_ptr());
            }
        }
        // SAFETY: our zone's matrices, their counts checked; our locals.
        unsafe {
            let sounds = read(self.this.sounds()).min(read(zone.sound_count()));
            for i in 0..sounds as usize {
                let local = self.this.sound_local().add(16 * i);
                raw::engine_matrix_multiply(transform.as_ptr().cast(), local.cast(), zone.sounds().add(16 * i).cast());
            }
            let effects = read(self.this.effects()).min(read(zone.effect_count()));
            for i in 0..effects as usize {
                let local = self.this.effect_local().add(16 * i);
                raw::engine_matrix_multiply(transform.as_ptr().cast(), local.cast(), zone.effects().add(16 * i).cast());
            }
        }
    }

    /// The zone's tick (0x319A70), its hits the thrower's (the hit hooks read
    /// ZONE_HIT): the instigator found again from the thrower's place for
    /// each tick, none kept after it.
    fn zone_tick(&self, zone: raw::DamageZone, owner: Option<Place>, wear: ArtefactWear, dt: u32, time: u32) {
        // SAFETY: a live player's game object, inside it.
        let instigator = self.owner_player(owner).map(|p| unsafe { p.game_object() });
        // SAFETY: our inflictor's field.
        unsafe { self.inflictor().set_instigator(instigator) };
        let hit = Hit {
            zone: zone.address(),
            instigator: instigator.map_or(0, |o| o.address()),
            inflictor: self.inflictor().address(),
            item: self.this.address(),
            charge: wear.power(WearRate::Sponge),
        };
        ZONE_HIT.set(self.thread, ZoneHit::Ticking(hit));
        // SAFETY: our zone, ticked as the anomaly ticks its own.
        unsafe { raw::engine_zone_tick(at!(zone), dt, time, u32::from(time.is_multiple_of(TICK))) };
        ZONE_HIT.set(self.thread, ZoneHit::Idle);
        // SAFETY: as above.
        unsafe { self.inflictor().set_instigator(None) };
    }
}

/// sponge.zone_hit: a sponge's zone's hit names its thrower, its inflictor
/// and it (the receiver's call's item and inflictor already pushed 0, its
/// instigator pushed from EBX next).
pub fn zone_hit(ctx: &mut Context<'_>) {
    let ZoneHit::Ticking(hit) = ZONE_HIT.get(ctx.thread()) else { return };
    // SAFETY: the site's EDI, the zone ticked.
    let Some(zone) = (unsafe { raw::site::sponge_zone_hit::zone(ctx) }) else { return };
    if zone.address() != hit.zone {
        return;
    }
    // SAFETY: this hook sees the live receiver call's arguments on the stack.
    if let Some(frame) = unsafe { raw::site::sponge_zone_hit::frame(ctx) } {
        // SAFETY: the game pushed the damage after applying distance and elapsed
        // time. Change only this hit, leaving penetration and the zone config intact.
        unsafe {
            *frame.damage() *= hit.charge;
            *frame.inflictor() = hit.inflictor;
            *frame.item() = hit.item;
        }
    }
    let ebx = ctx.reg(Reg::Ebx);
    ctx.set_reg(Reg::Ebx, hit.instigator);
    ZONE_HIT.set(ctx.thread(), ZoneHit::Lent(hit, ebx));
}

/// sponge.zone_hit_done: EBX the loop's own again.
pub fn zone_hit_done(ctx: &mut Context<'_>) {
    if let ZoneHit::Lent(hit, ebx) = ZONE_HIT.get(ctx.thread()) {
        ctx.set_reg(Reg::Ebx, ebx);
        ZONE_HIT.set(ctx.thread(), ZoneHit::Ticking(hit));
    }
}

// ---- the passive (0.28's 0x5139A0 / 0x513A10, on 0.26g's Lifebone list) ---

impl Sponge<'_> {
    /// Linked once: out of the list it may still be in first.
    pub fn enable_passive(&self) {
        self.disable_passive();
        // SAFETY: the live holder's damage model and its infection pool; our node.
        unsafe {
            let Some(model) = self.holder().and_then(|p| p.damage_model()) else { return };
            let name = c"infection".as_ptr().cast::<u8>();
            let Some(pool) = raw::engine_find_pool(Some(model.pools()), &name) else { return };
            let list = pool.regeneration();
            let node = self.this.node();
            node.set_next(None);
            match list.tail() {
                None => list.set_head(Some(node)),
                Some(tail) => tail.set_next(Some(node)),
            }
            list.set_tail(Some(node));
            self.this.set_linked(Some(list));
        }
    }

    /// Lifebone's 0x312380 for our node: out of the list it went into.
    pub fn disable_passive(&self) {
        // SAFETY: our node and the list it was linked into.
        unsafe {
            let Some(list) = self.this.linked() else { return };
            self.this.set_linked(None);
            let node = self.this.node();
            let (mut before, mut at) = (None, list.head());
            while let Some(n) = at {
                if n.address() == node.address() {
                    break;
                }
                before = Some(n);
                at = n.next();
            }
            let Some(found) = at else { return };
            match before {
                Some(b) => b.set_next(found.next()),
                None => list.set_head(found.next()),
            }
            if found.next().is_none() {
                list.set_tail(before);
            }
        }
    }

    /// The passive as the state says: in while it is in an inventory and
    /// held (3), active (4) or armed, out otherwise.
    fn sync_passive(&self) {
        let game = self.game_state();
        let state = self.state();
        let armed = state.armed().is_some();
        let held = state == State::Held && (game == ST_PASSIVE || game == ST_ACTIVE);
        if self.inventory().is_some() && (armed || held) {
            self.enable_passive();
        } else {
            self.disable_passive();
        }
    }
}

// ---- the explosion -------------------------------------------------------

fn upright(centre: [f32; 3]) -> Matrix {
    let mut cloud = IDENTITY;
    cloud[12..15].copy_from_slice(&centre);
    cloud
}

impl Sponge<'_> {
    /// 0.28's 0x513FD0: the splash's parameters, the thrower's radius (12)
    /// and damage (11) modifiers on them, the inflictor this one naming him
    /// (for a thrower out of the match, no modifiers and nobody).
    fn splash_hit(&self, centre: [f32; 3], time: u32, owner: Option<Place>) {
        let mut out = raw::SplashParametersStorage::zeroed();
        let player = self.owner_player(owner);
        // SAFETY: our template copied into our room, the world's hit manager.
        unsafe {
            let hit = out.handle();
            core::ptr::copy_nonoverlapping(
                self.this.splash().address() as usize as *const u8,
                hit.address() as usize as *mut u8,
                raw::SplashParameters::SIZE,
            );
            hit.set_inflictor(Some(self.inflictor()));
            let thrower = player.map(|p| p.game_object());
            self.inflictor().set_instigator(Some(thrower.unwrap_or_else(|| explosion::nobody_instigator(self.thread))));
            if let Some(player) = player {
                *hit.radius() = modified(player, M_RADIUS, read(hit.radius()));
                *hit.min() = modified(player, M_DAMAGE, read(hit.min()));
                *hit.max() = modified(player, M_DAMAGE, read(hit.max()));
                *hit.stamina() = modified(player, M_DAMAGE, read(hit.stamina()));
                *hit.stopping() = modified(player, M_DAMAGE, read(hit.stopping()));
            }
            let Some(hits) = self.world().and_then(|w| w.hits()) else { return };
            raw::engine_splash_hit(at!(hit), at!(hits), centre.as_ptr(), time);
            self.inflictor().set_instigator(None); // the zone's ticks name him again each time
        }
    }

    /// The explosion at `transform`: the splash there, the zone on at the
    /// cloud's place (`cloud_at`), out of the physics world, game state 8,
    /// the passive out (0.28 leaves it in the thrower's list). Still in its
    /// slot while a throw state holds it.
    fn explode(&self, transform: &Matrix, physics: Option<Physics>, time: u32) {
        let burst = position(transform);
        self.place(transform);
        self.splash_hit(burst, time, self.state().thrower().place());
        let cloud = self.cloud_at(burst);
        self.set_transform(&cloud); // the cloud's: its hits' position, and what a world keeps of it
        self.place(&cloud);
        if let Some(zone) = self.zone() {
            self.zone_on(zone);
            self.zone_place(zone, &cloud);
        }
        if let Some(physics) = physics {
            self.leave_physics(physics);
        }
        self.set_game_state(ST_ZONE);
        self.disable_passive();
    }

    /// The same registered copy goes from the thrower's slot to the ground
    /// in this tick. Record the owner's place and charge before the transfer.
    fn recover(&self, owner: Place, physics: Physics, now: GameTime) {
        let at = self.current_transform();
        let burst = position(&at);
        let prior_uses = artefact_skills::wear(self.artefact()).uses();
        self.release_throw();
        self.leave_physics(physics);
        self.set_state(State::Held);
        self.disable_passive();
        self.consume();
        self.set_game_state(ST_NONE);
        self.place(&at);
        self.splash_hit(burst, now.0, Some(owner));
        let cloud = self.cloud_at(burst);
        let centre = position(&cloud);
        self.set_transform(&cloud);
        self.place(&cloud);
        let gas = Gas { owner, prior_uses, started: now, centre };
        let index = Index::choose(|i| match self.gas_slot(i) {
            Slot::Vacant => None,
            Slot::Active(old) => Some(self.remaining(old, now)),
        });
        self.clear_gas(index, 0);
        if let Some(zone) = self.gas_zone(index) {
            self.zone_on(zone);
            self.zone_place(zone, &cloud);
            self.set_gas_slot(index, Slot::Active(gas));
        }
        if self.inventory().is_none()
            && let Some(item) = GroundItem::of_item(self.artefact(), self.thread)
            && let Some(drop) = Drop::new(centre, centre[1], Time(now.0))
        {
            artefact_skills::spend_use(self.artefact());
            item.release_from(drop);
        }
    }

    fn remaining(&self, gas: Gas, now: GameTime) -> u32 {
        gas.remaining(now, self.cloud_rules(ArtefactWear::new(gas.prior_uses)))
    }

    fn clear_gas(&self, index: Index, flag: u32) {
        if let Slot::Active(_) = self.gas_slot(index) {
            if let Some(zone) = self.gas_zone(index) { Self::zone_off(zone, flag); }
            self.set_gas_slot(index, Slot::Vacant);
        }
    }

    /// Each hit borrows the inflictor at its own position for the native tick.
    /// The body and a later throw never move an earlier cloud.
    fn tick_gas(&self, dt: u32, now: GameTime) {
        for index in Index::all() {
            let Slot::Active(gas) = self.gas_slot(index) else { continue };
            if let Some(zone) = self.gas_zone(index) {
                self.place(&upright(gas.centre));
                self.zone_tick(zone, Some(gas.owner), ArtefactWear::new(gas.prior_uses), dt, now.0);
                self.place(&self.transform());
            }
            if self.remaining(gas, now) == 0 { self.clear_gas(index, 0); }
        }
    }

    /// The cloud of a burst at `burst`: upright on the floor below it (the
    /// walker collision players stand on, as the foot IK's ray and a carried
    /// artefact's drop meet it), at the burst itself with none below. The
    /// zone's cylinder (its mesh 1 m up its axis, radius 5.5 m, half height
    /// 1.5 m: the shape's half extents are the mesh's scale, 0x7A1F0) then
    /// reaches from 0.5 m below that floor to 2.5 m above it, and a player's
    /// feet there, the point its hit curve is read at (damage_of_body
    /// 0x31A410, player+40Ch), lie inside it. The burst's own transform
    /// stood it on the axis of the thrower's hand bone, tipped over, and a
    /// burst on a body or a wall lifted it off the feet.
    fn cloud_at(&self, burst: [f32; 3]) -> Matrix {
        // SAFETY: the physics world of the world it is registered in, alive for the tick.
        let physics = unsafe { PhysicsWorld::from_raw(self.thread, self.physics_world()) };
        let start = [burst[0], burst[1] + FLOOR_LIFT, burst[2]];
        let floor = physics.and_then(|p| p.ray_test(start, DOWN, FLOOR_REACH, WALKER_GROUP, WALKER_MASK));
        upright(floor.map_or(burst, |hit| hit.point))
    }

    /// Out of its slot when it is still in it (0x2FC680; its
    /// removed_from_inventory sees it spent and gives the grenade slot back).
    fn consume(&self) {
        let (Some(inventory), slot) = (self.inventory(), self.slot()) else { return };
        // SAFETY: the live inventory's slot, below its 23.
        unsafe {
            if slot < SLOTS && inventory.slots().at(slot as usize).item().map(|i| i.address()) == Some(self.id()) {
                raw::engine_inventory_remove(Some(inventory), slot);
            }
        }
    }
}

// ---- the sensor (0.69d0's thrown_with_sensor state, its tick 0x2003EBF10) --

/// Every living player's damage collision bones as of now (0x2DA5B0, as the
/// splash calls it for each player it finds), so the sweep finds them where
/// every game has them this tick.
fn fresh_bones(world: raw::CoreWorld) {
    for place in 0..::sponge::PLACES {
        if let Some(player) = place_kit_player(world, place) {
            // SAFETY: a live player of the world.
            unsafe {
                if read(player.alive()) != 0 {
                    raw::engine_recompute_damage_collision_bones(at!(player), core::ptr::null());
                }
            }
        }
    }
}

impl Sponge<'_> {
    /// A living player other than the thrower in its way from `from` to
    /// `to`: spheres of SENSOR_RADIUS at most that far apart, each the hit
    /// manager's collision query the splash makes (0x339650..0x339679).
    fn in_the_way(&self, from: [f32; 3], to: [f32; 3], thrower: Thrower) -> bool {
        let Some(world) = self.world() else { return false };
        // SAFETY: the world's hit manager and its query object.
        let Some(query) = (unsafe { world.hits() }).and_then(|h| unsafe { h.collision() }) else { return false };
        fresh_bones(world);
        let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        let length2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        let mut steps = 1u32;
        while steps < SENSOR_STEPS && length2 > (steps * steps) as f32 * SENSOR_RADIUS * SENSOR_RADIUS {
            steps += 1;
        }
        for i in 1..=steps {
            let k = i as f32 / steps as f32;
            let centre = [from[0] + d[0] * k, from[1] + d[1] * k, from[2] + d[2] * k];
            let mut found = raw::FoundObjectsStorage::zeroed();
            let mut hit = false;
            // SAFETY: the query fills our vector from its allocator, freed as
            // the splash frees it (0x3398CE); the found objects' owners live.
            unsafe {
                let list = found.handle();
                list.set_allocator(Some(raw::image::splash_found_allocator()));
                raw::engine_object_query(Some(query), centre.as_ptr(), SENSOR_RADIUS, 0x10, 0x40, Some(list));
                if let (Some(first), Some(end)) = (list.begin(), list.end()) {
                    let count = end.address().saturating_sub(first.address()) as usize / raw::FoundObject::SIZE;
                    for n in 0..count {
                        let owner = first.at(n).object().and_then(|o| o.owner());
                        let player = owner.and_then(|o| raw::engine_collision_owner(Some(o)));
                        if let Some(player) = player {
                            let place = read(player.place());
                            let thrower_hit = thrower.place().is_some_and(|p| p.get() == place);
                            if read(player.alive()) != 0 && !thrower_hit {
                                hit = true; // a corpse is no contact
                                break;
                            }
                        }
                    }
                }
                if let Some(first) = list.begin() {
                    raw::engine_pthreads_free(
                        list.allocator(),
                        at!(first),
                        raw::image::SPLASH_FOUND_FUNCTION,
                        raw::image::SPLASH_FOUND_FILE,
                        0x67,
                    );
                }
            }
            if hit {
                return true;
            }
        }
        false
    }

    /// The live weapon's throw state only while its owning reference names this exact copy.
    fn throw_state(&self) -> Option<raw::ThrowGrenadeState> {
        let player = self.holder().or_else(|| self.owner_player(self.state().thrower().place()))?;
        // SAFETY: the live player's held item, its state checked by its vtable.
        unsafe {
            let weapon = player.held_item()?;
            let vtable = read(weapon.vtable());
            if vtable != raw::image::WEAPON_VTABLE && vtable != raw::image::WEAPON_CORE_VTABLE {
                return None;
            }
            let state = weapon.fsm_state()?;
            if read(state.vtable()) != raw::image::THROW_GRENADE_STATE_VTABLE { return None; }
            let throw = state.throw_grenade();
            (throw.grenade()?.address() == self.id()).then_some(throw)
        }
    }

    /// The animation can still be playing when the Sponge lands. Leave its
    /// native empty state (no item, no grenade index), as finalize at 0x33A490
    /// would, before the same copy can be taken into another inventory.
    fn release_throw(&self) {
        let Some(throw) = self.throw_state() else { return };
        // SAFETY: throw_state checked the owning field against this item. We
        // clear it before giving back its one reference. The anomaly retains it.
        unsafe {
            throw.set_grenade(None);
            *throw.grenade_index() = 0xff;
            let refs = self.item().references();
            if drop_reference(refs) {
                raw::engine_release_item(Some(self.artefact()), refs);
            }
        }
    }
}

// ---- the slots ---------------------------------------------------------------

impl Sponge<'_> {
    /// 0.28's action 0x514580: a press (not armed) puts it in the grenade
    /// slot (the throw state starts: its pull arms it); a release takes it
    /// out (the throw state throws it). Another grenade in the grenade slot
    /// (a stock grenade being cooked) is its throw state's, not ours. A press while a Coil disables
    /// its holder's artefacts does not raise it (docs/notes/coil.md).
    pub fn action(&self, pressed: bool) {
        let Some(inventory) = self.inventory() else { return };
        let disabled = self.holder().is_some_and(|holder| super::artefact_skills::disabled(self.thread, holder));
        // SAFETY: the live inventory's grenade slot.
        unsafe {
            let grenade = read(inventory.grenade_slot());
            let mine = self.slot();
            if grenade != NO_SLOT && grenade != mine {
                return;
            }
            *inventory.grenade_slot() = if pressed && self.state() == State::Held && !disabled { mine } else { NO_SLOT };
        }
    }

    /// 0.28's removed_from_inventory 0x513200, its holes closed: the grenade
    /// slot back to none when it names its slot (the crash of 2026-10-25), the
    /// passive out; armed in the hand, it falls from the hand (into the
    /// physics world there, no speed), its thrower kept.
    pub fn removed(&self) {
        if let Some(inventory) = self.inventory() {
            // SAFETY: remove_item calls this before the item's inventory and slot are cleared.
            unsafe {
                if read(inventory.grenade_slot()) == self.slot() {
                    *inventory.grenade_slot() = NO_SLOT;
                }
            }
        }
        self.disable_passive();
        match self.state() {
            State::InHand(_) => {
                if self.body().is_some() && self.holder().is_some() {
                    let hand = self.hand_transform();
                    if let Some(physics) = self.launch(&hand, [0.0; 3]) {
                        self.step(Event::Launch { physics });
                    }
                }
            }
            State::InAir(_) | State::Cloud(_) | State::Spent => {}
            // its slot 34 (disable_active) is Rattle's 0x1AF330, a `ret`
            State::Held => self.set_game_state(ST_NONE),
        }
    }

    /// 0.28's 0x515190: the holder back, from state 5.
    pub fn revived(&self) {
        if self.state() == State::Held && self.game_state() == ST_DEAD {
            self.enable_passive();
            self.set_game_state(ST_PASSIVE);
        }
    }

    fn let_go(&self) {
        let interrupted = matches!(self.state(), State::InHand(_));
        let step = self.step(Event::LetGo);
        if interrupted {
            self.action(false);
            self.set_game_state(if self.inventory().is_some() { ST_PASSIVE } else { ST_NONE });
        }
        if step.effect == Effect::Consume {
            if step.state == State::Held && self.game_state() == ST_ZONE {
                self.set_game_state(ST_NONE);
            }
            self.consume();
        }
    }

    /// 0.28's tick 0x514160: let go when no throw state holds it; the base's
    /// tick while it is an artefact; in the air its body's transform and the
    /// sensor's sweep; then the transition, the zone between the explosion
    /// and the cloud's end.
    pub fn tick(&self, dt: u32, time: u32) {
        if self.state().hold() == Hold::ThrowState && self.throw_state().is_none() {
            self.let_go();
        }
        if self.state() == State::Held {
            // SAFETY: artefact_base's tick on our artefact.
            unsafe { raw::engine_artefact_tick(Some(self.artefact()), dt, time) };
        }
        if let State::InAir(air) = self.state()
            && let (Some(world), Some(body)) = (self.physics_of(air.physics), self.body()) {
                let from = position(&self.transform());
                let mut at = IDENTITY;
                // SAFETY: our body's world transform.
                unsafe { raw::engine_body_get_transform(Some(body), at.as_mut_ptr()) };
                self.set_transform(&at);
                self.place(&at);
                self.physics_update(world, body);
                if air.armed.contact == machine::Contact::Waiting && self.in_the_way(from, position(&at), air.armed.thrower) {
                    self.step(Event::Contact);
                }
            }
        let was = self.state();
        let step = machine::transition(&self.rules(), was, Event::Tick { time: GameTime(time) });
        match step.effect {
            Effect::Explode(_) => {
                let at = self.current_transform();
                self.set_state(step.state); // the thrower the cloud's: the splash names him
                let physics = match was {
                    State::InAir(air) => Some(air.physics),
                    _ => None,
                };
                self.explode(&at, physics, time);
            }
            Effect::Recover { owner, physics } => {
                self.recover(owner, physics, GameTime(time));
            }
            Effect::CloudOff => {}
            Effect::None | Effect::Arm | Effect::Consume => self.set_state(step.state),
        }
        if step.effect == Effect::Explode(Consumed::Now) {
            self.consume();
        }
        // the zone runs whatever the item's state; its last tick names the cloud's thrower too
        if let Some(zone) = self.zone().filter(|&z| Self::active(z)) {
            self.zone_tick(zone, self.state().thrower().place(), artefact_skills::wear(self.artefact()), dt, time);
        }
        self.tick_gas(dt, GameTime(time));
        if step.effect == Effect::CloudOff {
            self.cloud_off(step.state);
        }
    }

    /// Its cloud over: the zone off (0x319D30 with 0: its sensor out of the physics
    /// world, each player in it let out), then `state`.
    fn cloud_off(&self, state: State) {
        if let Some(zone) = self.zone() { Self::zone_off(zone, 0); }
        self.set_state(state);
        if state == State::Held && self.game_state() == ST_ZONE {
            self.set_game_state(ST_NONE);
        }
    }

    /// A round's start: its cloud ends now, as at its time's end; any other
    /// state stays.
    fn round_start(&self) {
        for index in Index::all() { self.clear_gas(index, 0); }
        let step = machine::transition(&self.rules(), self.state(), Event::RoundStart);
        if step.effect == Effect::CloudOff {
            self.cloud_off(step.state);
        }
    }

    /// 0.28's grenade_set_base[6]: ready to be thrown.
    pub fn can_throw(&self) -> bool {
        self.state().can_throw()
    }

    /// [1] 0x514610: begin the throw.
    pub fn pull(&self) {
        self.step(Event::Pull { thrower: self.holder_thrower() });
    }

    /// [2] 0x514620: thrown along the aim's z axis at throw_power x the
    /// holder's throw modifier (27), from the hand's transform.
    pub fn throw(&self, hand: &Matrix, aim: &Matrix) {
        if !matches!(self.state(), State::InHand(_)) || self.zone_active() {
            return;
        }
        let Some(player) = self.holder() else { return };
        // SAFETY: our config's number.
        let power = modified(player, M_THROW, unsafe { read(self.this.throw_power()) });
        let v = [aim[8] * power, aim[9] * power, aim[10] * power];
        if let Some(physics) = self.launch(hand, v) {
            self.step(Event::Launch { physics });
        }
    }

    /// A contact of its body (through the game's invoker): only noted; the
    /// next tick rules on it, on the world's tick grid as every game sees it.
    pub fn contact(&self) {
        self.step(Event::Contact);
    }
}

// ---- serialization (0.28's 0x513A70 / 0x513C80) ---------------------------

const SP_FILE: &core::ffi::CStr = c"artefact_sponge_core.cpp";
const SP_SERIALIZE: &core::ffi::CStr = c"survarium::artefact_sponge_core::serialize";

fn put(writer: raw::BufferWriter, field: Field) {
    // SAFETY: the game's field writers onto the live writer.
    unsafe {
        let (file, function) = (SP_FILE.as_ptr().cast(), SP_SERIALIZE.as_ptr().cast());
        match field {
            Field::U32 { name, line, value } => {
                raw::engine_write_u32((&value as *const u32).cast(), Some(writer), file, line, function, label(name))
            }
            Field::U8 { name, line, value } => {
                raw::engine_write_u8((&value as *const u8).cast(), Some(writer), file, line, function, label(name))
            }
            Field::Matrix { name, line, value } => {
                raw::engine_write_matrix(value.as_ptr().cast(), Some(writer), file, line, function, label(name))
            }
            Field::Float3 { name, line, value } => {
                raw::engine_write_float3(value.as_ptr().cast(), Some(writer), file, line, function, label(name))
            }
        }
    }
}

/// A field's name as a C string for the dumper (the record's names are
/// static texts; their copies with a zero here).
fn label(name: &str) -> *const u8 {
    for known in LABELS {
        if known.to_bytes() == name.as_bytes() {
            return known.as_ptr().cast();
        }
    }
    c"".as_ptr().cast()
}

const LABELS: [&core::ffi::CStr; 15] = [
    c"m_explode_time_ms",
    c"m_is_pin_pulled",
    c"thrown()",
    c"m_transform",
    c"linear_velocity",
    c"angular_velocity",
    c"m_contact",
    c"m_zone_owner",
    c"m_throw_state_holds",
    c"m_cloud_mask",
    c"m_cloud_start",
    c"m_cloud_owner",
    c"m_cloud_prior_uses",
    c"m_cloud_centre",
    c"m_damage_zone->get_collision_geometry(0)->transform()",
];

/// What a reader has left: its bytes from the cursor to its end.
fn unread<'a>(reader: raw::BufferReader) -> &'a [u8] {
    // SAFETY: the live reader's message: begin + size its end, the cursor within.
    unsafe {
        let (begin, cursor) = (reader.begin(), reader.cursor());
        let end = begin as usize + read(reader.size()) as usize;
        let at = cursor as usize;
        if begin.is_null() || cursor.is_null() || at > end {
            return &[];
        }
        core::slice::from_raw_parts(at as *const u8, end - at)
    }
}

fn advance(reader: raw::BufferReader, bytes: usize) {
    // SAFETY: the live reader's cursor, moved over what was parsed.
    unsafe {
        let cursor = reader.cursor();
        if !cursor.is_null() {
            reader.set_cursor(cursor.add(bytes));
        }
    }
}

impl Sponge<'_> {
    fn motion(&self) -> Motion {
        let mut linear = [0.0f32; 3];
        let mut angular = [0.0f32; 3];
        if let Some(body) = self.body() {
            // SAFETY: our body's velocities.
            unsafe {
                raw::engine_body_linear_velocity(at!(body), linear.as_mut_ptr());
                raw::engine_body_angular_velocity(at!(body), angular.as_mut_ptr());
            }
        }
        Motion { transform: self.transform(), linear, angular }
    }

    pub fn serialize(&self, writer: &SpongeWriter, dumper: u32) {
        let (writer, dumper_pointer) = (writer.0, dumper as usize as *mut c_void);
        let base = self.game_state() as u8;
        let saved = Saved::of(&self.state(), base, || self.motion());
        // SAFETY: artefact_base's serialize first, as 0.28's.
        unsafe { raw::engine_artefact_serialize(Some(self.artefact()), Some(writer), dumper) };
        let mut mask = Mask::default();
        for index in Index::all() {
            if matches!(self.gas_slot(index), Slot::Active(_)) { mask.insert(index); }
        }
        record::write(&saved, mask, |field| put(writer, field));
        for index in mask {
            let Slot::Active(gas) = self.gas_slot(index) else { continue };
            let zone = self.gas_zone(index).expect("an active cloud holds its zone");
            record::write_gas(gas, |field| put(writer, field));
            // SAFETY: this live cloud's own serializable and the world's writer.
            unsafe { raw::engine_zone_serialize(Some(zone.serial()), at!(writer), dumper_pointer) };
        }
        if let (Saved::Cloud(_), Some(zone)) = (saved, self.zone()) {
            // SAFETY: our zone's serializable.
            unsafe { raw::engine_zone_serialize(Some(zone.serial()), at!(writer), dumper_pointer) };
            put(writer, record::cloud_transform(self.transform()));
        }
    }

    /// The stream parsed once into the state, then the world made so: the
    /// body into or out of the physics world, the zone on or off, the passive.
    pub fn deserialize(&self, reader: &SpongeReader, a: u32, b: u32) {
        let (reader, a_pointer, b_pointer) = (reader.0, a as usize as *mut c_void, b as usize as *mut c_void);
        // SAFETY: artefact_base's deserialize first.
        unsafe { raw::engine_artefact_deserialize(Some(self.artefact()), Some(reader), a, b) };
        let was = self.state();
        let base = self.game_state() as u8;
        // The shared world parser checks the header, every live zone and its position.
        let (saved, mask, used) = record::parse(base, unread(reader)).expect("a checked world has the sponge's record");
        advance(reader, used);
        for index in Index::all() {
            if !mask.contains(index) {
                self.clear_gas(index, 1);
                continue;
            }
            let (gas, used) = record::parse_gas(unread(reader)).expect("a checked world has the cloud's record");
            advance(reader, used);
            let zone = self.gas_zone(index).expect("the cook gave the registered Sponge every zone");
            if !Self::active(zone) { self.zone_on(zone); }
            // SAFETY: this zone's serializable reads its checked record from the live reader.
            unsafe { raw::engine_zone_deserialize(Some(zone.serial()), at!(reader), a_pointer, b_pointer) };
            self.zone_place(zone, &upright(gas.centre));
            // SAFETY: the registered world and the same zone, with its geometry restored.
            unsafe { raw::engine_zone_after_load(Some(zone.serial()), self.world()) };
            self.set_gas_slot(index, Slot::Active(gas));
        }
        let now = match saved {
            Saved::InAir(armed, motion) => {
                self.set_transform(&motion.transform);
                self.place(&motion.transform);
                let physics = match (was, self.body()) {
                    (State::InAir(air), Some(body)) => {
                        if let Some(world) = self.physics_of(air.physics) {
                            // SAFETY: our body, in that world.
                            unsafe {
                                raw::engine_body_set_transform(Some(body), motion.transform.as_ptr());
                                self.physics_update(world, body);
                                raw::engine_body_set_linear_velocity(motion.linear.as_ptr(), at!(body));
                            }
                        }
                        air.physics
                    }
                    // register_artefacts' set_world (0x31B97C) gave every
                    // artefact the world reads (the list at +1B0h) its body
                    _ => self.launch(&motion.transform, motion.linear).expect("a sponge in a world has its body"),
                };
                if let Some(body) = self.body() {
                    // SAFETY: our body.
                    unsafe { raw::engine_body_set_angular_velocity(motion.angular.as_ptr(), at!(body)) };
                }
                State::InAir(machine::Air { armed, physics })
            }
            other => {
                if let State::InAir(air) = was {
                    self.leave_physics(air.physics);
                }
                match other {
                    Saved::InHand(armed) => State::InHand(armed),
                    Saved::Cloud(cloud) => State::Cloud(cloud),
                    Saved::Spent => State::Spent,
                    Saved::Held { .. } | Saved::InAir(..) => State::Held,
                }
            }
        };
        self.set_state(now);
        // SAFETY: our inflictor.
        unsafe { self.inflictor().set_instigator(None) };
        match (now, self.zone()) {
            (State::Cloud(_), Some(zone)) => {
                if !Self::active(zone) {
                    self.zone_on(zone);
                }
                // SAFETY: our zone's serializable on the live reader.
                unsafe { raw::engine_zone_deserialize(Some(zone.serial()), at!(reader), a_pointer, b_pointer) };
                let (transform, used) =
                    record::parse_cloud_transform(unread(reader)).expect("the server's upload check parsed this cloud's transform");
                advance(reader, used);
                self.set_transform(&transform);
                self.place(&transform);
                self.zone_place(zone, &transform);
                // SAFETY: as above, the world registered.
                unsafe { raw::engine_zone_after_load(Some(zone.serial()), self.world()) };
            }
            (_, Some(zone)) if Self::active(zone) => Self::zone_off(zone, 1),
            _ => {}
        }
        self.sync_passive();
    }
}

// ---- the world and the draw ----------------------------------------------

fn unlink_drawable(list: raw::DrawableList, drawable: raw::SceneDrawable) {
    // SAFETY: the client world's live list of drawables; ours in it or not.
    unsafe {
        let mut at = list.head();
        while let Some(d) = at {
            if d.address() == drawable.address() {
                break;
            }
            at = d.next();
        }
        if at.is_none() {
            return;
        }
        let (prev, next) = (drawable.prev(), drawable.next());
        match prev {
            Some(p) => p.set_next(next),
            None => list.set_head(next),
        }
        match next {
            Some(n) => n.set_prev(prev),
            None => list.set_tail(prev),
        }
        drawable.set_prev(None);
        drawable.set_next(None);
    }
}

/// At the list's end, as Rattle's set_world 0x25FB30 links its drawable.
fn link_drawable(list: raw::DrawableList, drawable: raw::SceneDrawable) {
    // SAFETY: as unlink_drawable.
    unsafe {
        drawable.set_next(None);
        drawable.set_prev(list.tail());
        match list.tail() {
            None => list.set_head(Some(drawable)),
            Some(tail) => tail.set_next(Some(drawable)),
        }
        list.set_tail(Some(drawable));
    }
}

impl Sponge<'_> {
    fn client(&self) -> raw::ArtefactClient {
        // SAFETY: Rattle's drawable (its callback) at +340h.
        unsafe { self.artefact().rattle_callback() }
    }

    /// 0.28's set_world 0x46A760 / 0x514400: the world, the rigid body, both
    /// kinds of drawable (the artefact's, as Rattle's 0x25FB30, and the zones').
    pub fn set_world(&self, world: u32) {
        // SAFETY: Rattle's set_world on our artefact.
        unsafe { raw::engine_rattle_set_world(Some(self.artefact()), world) };
        if self.body().is_none() {
            self.make_body();
        }
        // SAFETY: the client world the drawable names and each owned zone's drawable.
        unsafe {
            if let Some(scene) = self.client().world() {
                let zones = self.zone().into_iter().chain(Index::all().filter_map(|i| self.gas_zone(i)));
                for zone in zones {
                    unlink_drawable(scene.drawables(), zone.drawable()); // once, however often the world is set
                    link_drawable(scene.drawables(), zone.drawable());
                }
            }
        }
    }

    /// Release only what the cook created. The world, its physics list and
    /// scene may already have gone by the time the last reference is released.
    fn destroy_zone(&self, zone: Option<raw::DamageZone>, geometry: Option<raw::CollisionGeometry>) {
        if let (ZoneHit::Ticking(hit) | ZoneHit::Lent(hit, _), Some(zone)) = (ZONE_HIT.get(self.thread), zone)
            && hit.zone == zone.address()
        {
            ZONE_HIT.set(self.thread, ZoneHit::Idle);
        }
        if let Some(made) = geometry {
            // SAFETY: the slot transferred its own geometry here, cleared
            // from the zone before its one destruction and allocator free.
            unsafe {
                if let Some(zone) = zone
                    && read(zone.geometry_count()) != 0
                    && let Some(slot) = zone.geometries()
                    && slot.geometry().map(|g| g.address()) == Some(made.address()) {
                    slot.set_geometry(None);
                }
                raw::engine_geometry_destroy(at!(made));
                let mut pointer = at!(made);
                if let Some(allocator) = allocator() {
                    raw::engine_free(allocator, at!(made), &mut pointer);
                }
            }
        }
        if let Some(zone) = zone { release_zone(zone); }
    }

    /// The destructor: the passive's link, the physics world and the zone
    /// only forgotten; the geometry it made, its body and its hold on the
    /// zone go; then Rattle's destructor.
    pub fn destroy(&self, flags: u32) -> u32 {
        // SAFETY: our fields; the geometry ours; Rattle's destructor last.
        unsafe {
            self.this.set_linked(None);
            self.set_state(State::Held);
            let zone = self.zone();
            let geometry = self.this.made_geometry();
            self.this.set_zone(None);
            self.this.set_made_geometry(None);
            self.destroy_zone(zone, geometry);
            for index in Index::all() {
                let slot = self.gas(index);
                let zone = slot.zone();
                let geometry = slot.made_geometry();
                slot.set_zone(None);
                slot.set_made_geometry(None);
                self.destroy_zone(zone, geometry);
            }
            if let Some(body) = self.body() {
                self.destroy_body(body);
            }
            raw::engine_rattle_destroy(Some(self.artefact()), flags)
        }
    }
}

impl SpongeDrawable<'_> {
    pub(in crate::vostok) fn raw(&self) -> raw::SceneDrawable {
        self.drawable
    }

    fn model_call(&self, add_or_update: Option<bool>, m: &Matrix) {
        let client = self.sponge.client();
        // SAFETY: the drawable's client world, its game's renderer, the model's
        // render instance (0x25FB80's calls).
        unsafe {
            let (Some(world), Some(model)) = (client.world(), client.model()) else { return };
            let Some(renderer) = world.game().and_then(|g| g.renderer()).and_then(|r| r.scene_renderer()) else { return };
            let instance = at!(model.render_instance());
            let scene = at!(world.scene());
            match add_or_update {
                Some(true) => raw::engine_scene_add_model(instance, at!(renderer), scene, m.as_ptr().cast(), m.as_ptr().cast()),
                Some(false) => {
                    raw::engine_scene_update_model(instance, at!(renderer), scene, m.as_ptr().cast(), m.as_ptr().cast())
                }
                None => raw::engine_scene_remove_model(instance, at!(renderer), scene),
            }
        }
    }

    /// 0.28's presenter (0x4B9F20): armed, the model at the sponge's
    /// transform (the hand, the body in the air), added when it is not in
    /// the scene, else moved there, taken away when it goes; every other
    /// state the stock draw's. Patch 78's carry presents the same model in a
    /// palm, and a pull that comes with no frame drawn since the carry's end
    /// finds it in the scene still: its render instance's own bit decides.
    pub fn draw(&self) {
        let client = self.sponge.client();
        // SAFETY: the callback's state field.
        let last = unsafe { read(client.cached_state()) };
        if self.sponge.state().armed().is_some() {
            let m = self.sponge.current_transform();
            // SAFETY: the drawable's model holder (alive with it) and its render instance's bit.
            let shown = unsafe { client.model().is_some_and(|model| super::carry_runtime::Scene::has(model)) };
            self.model_call(Some(!shown), &m);
            // SAFETY: as above.
            unsafe { *client.cached_state() = ST_ARMED };
            return;
        }
        if last == ST_ARMED {
            self.model_call(None, &IDENTITY);
            // SAFETY: as above.
            unsafe { *client.cached_state() = ST_NONE };
        }
        // SAFETY: Rattle's draw on its drawable.
        unsafe { raw::engine_rattle_draw(Some(self.drawable)) };
    }
}

// ---- the cook ----------------------------------------------------------------

fn root_of(config: raw::ConfigHandle) -> Option<raw::EngineCfg> {
    // SAFETY: a cook's &config: the config resource, its root.
    unsafe { config.resource()?.root() }
}

fn is_sponge_type(value: raw::EngineCfg) -> bool {
    bits_of(value) == TYPE_SPONGE
}

/// The construct site's `&data/type`: a sponge's type.
fn construct_type(ctx: &Context<'_>) -> bool {
    // SAFETY: the site's EAX, &data/type.
    unsafe { raw::site::sponge_construct::value(ctx) }.is_some_and(is_sponge_type)
}

/// sponge.size for a sponge: EAX its size.
pub fn size(ctx: &mut Context<'_>) -> bool {
    // SAFETY: as construct_type.
    if !unsafe { raw::site::sponge_size::value(ctx) }.is_some_and(is_sponge_type) {
        return false;
    }
    ctx.set_reg(Reg::Eax, raw::Sponge::SIZE as u32);
    true
}

/// Is `config`'s artefact a sponge (data/type 12)?
fn config_is_sponge(config: raw::ConfigHandle) -> bool {
    root_of(config).map(|root| must(must(root, c"data"), c"type")).is_some_and(is_sponge_type)
}

/// 0.28's reader 0x543930/0x5439E0, onto 0.26g's splash layout (the grenade
/// set's 0x309AE0: bodies -1 filled, the type by 0x304370).
fn read_config(this: raw::Sponge, root: raw::EngineCfg) {
    let data = must(root, c"data");
    let passive = must(data, c"passive");
    let active = must(data, c"active");
    // SAFETY: our fields, filled from the config.
    unsafe {
        let p = this.passive();
        *p.rate_add() = number(must(passive, c"regen_add"));
        *p.rate_mul() = number(must(passive, c"regen_mul"));
        *p.delay_add() = number(must(passive, c"timeout_add"));
        *p.delay_mul() = number(must(passive, c"timeout_mul"));
        *p.limit_add() = number(must(passive, c"threshold_add"));
        *p.limit_mul() = number(must(passive, c"threshold_mul"));
        *this.duration() = whole_ms(must(active, c"duration_s"));
        *this.throw_power() = number(must(active, c"throw_power"));
        let h = this.splash();
        *h.radius() = number(must(active, c"splash_radius"));
        *h.max() = number(must(active, c"splash_max_damage"));
        *h.min() = number(must(active, c"splash_min_damage"));
        *h.pierce() = number(must(active, c"splash_pierce"));
        *h.stamina() = number(must(active, c"stamina_damage"));
        *h.stopping() = number(must(active, c"stopping_power"));
        *h.kind() = raw::engine_damage_type_of(text(must(active, c"splash_damage_type")));
        let bodies = h.bodies();
        for i in 0..8 {
            *bodies.add(i) = u32::MAX;
        }
        let list = must(active, c"splash_affected_bodies");
        for i in 0..count_of(list).min(8) {
            if let Some(body) = item(list, i) {
                *bodies.add(i.into()) = bits_of(body);
            }
        }
    }
}

/// sponge.construct for a sponge: Rattle's object, then the sponge's (0.28's
/// ctor 0x5136E0); EAX the object (0 for no memory).
pub fn construct(ctx: &mut Context<'_>) -> bool {
    if !construct_type(ctx) {
        return false;
    }
    let object = construct_object(ctx);
    ctx.set_reg(Reg::Eax, object);
    true
}

fn construct_object(ctx: &Context<'_>) -> u32 {
    // SAFETY: the site's frame: the construct's arguments.
    let Some(frame) = (unsafe { raw::site::sponge_construct::frame(ctx) }) else { return 0 };
    // SAFETY: the memory the cook sized (our SIZE), its config live.
    unsafe {
        let Some(memory) = frame.memory() else { return 0 };
        let Some(config) = frame.config() else { return 0 };
        let Some(root) = root_of(config) else { return 0 };
        let this = memory;
        raw::engine_rattle_construct(read(frame.effect()) as usize as *mut c_void, at!(root), at!(this),
                                     read(frame.scene()) as usize as *mut c_void);
        // the sponge's own fields after Rattle's object, zeroed (machine::State::Held is 0)
        core::ptr::write_bytes((this.address() as usize as *mut u8).add(raw::RattleObject::SIZE), 0,
                               raw::Sponge::SIZE - raw::RattleObject::SIZE);
        install_vtables(this);
        let inflictor = this.inflictor();
        *inflictor.id() = NO_HIT_ID;
        inflictor.set_item(Some(this.artefact()));
        read_config(this, root);
        let node = this.node();
        *node.vtable() = raw::image::REGENERATION_FUNCTION_VTABLE | 1;
        *node.function() = raw::image::LIFEBONE_REGENERATION;
        *node.this() = this.address();
        node.set_modifier(Some(this.passive()));
        core::ptr::write(this.state().cast::<State>(), State::Held);
        let contact = this.contact_fn();
        *contact.vtable() = raw::image::CONTACT_FUNCTION_VTABLE | 1;
        *contact.function() = super::sponge_on_contact_entry().entry() as usize as u32;
        *contact.object() = this.address();
        write_matrix(this.transform(), &IDENTITY);
        this.address()
    }
}

fn install_vtables(this: raw::Sponge) {
    // SAFETY: the generated copies (patch sponge's TOML), installed on our
    // object as its constructor's last vtable writes.
    unsafe {
        *this.artefact().item().vtable() = super::sponge_artefact_vtable_handle().address();
        *this.artefact().drawable().vtable() = super::sponge_drawable_vtable_handle().address();
        *this.inflictor().vtable() = super::sponge_inflictor_vtable_handle().address();
    }
}

/// A round's start in a mode played in rounds (`round_countdown::respawn_tick`, at the step
/// that respawns everyone, before its spawns): every sponge's cloud ends. Every sponge is one
/// of the core world's registered artefacts (School's or Keeper's). The anomalies tick their
/// artefacts, and so the clouds' zones, in the step's last delegate list (6, 0x318B2C), the
/// respawn rule in its first (0, 0x316A56): no zone of the last round ticks again, and no
/// player of the new round is in one.
pub(super) fn round_start(world: raw::CoreWorld, thread: &Thread) {
    for (_, artefact) in super::keeper::registered(world) {
        // SAFETY: a registered artefact's item (+0).
        if let Some(sponge) = sponge_item(thread, Some(unsafe { artefact.item() })) {
            sponge.round_start();
        }
    }
}

/// Is this item a sponge (its vtable the Sponge's copy)?
pub(super) fn is_sponge(item: raw::Item) -> bool {
    super::artefact::kind(item) == Some(Kind::Sponge)
}

/// The item a site names, if it is a sponge.
pub(super) fn sponge_item<'t>(thread: &'t Thread, item: Option<raw::Item>) -> Option<Sponge<'t>> {
    let item = item.filter(|i| is_sponge(*i))?;
    // SAFETY: a sponge's item is its artefact's (+0).
    Some(Sponge { this: unsafe { item.artefact().sponge() }, thread })
}

/// The zone's creation data: a variant holding the config value (as 0x2F2C55).
fn local_matrix(zone: raw::EngineCfg, rotated: bool) -> Matrix {
    let mut t = IDENTITY;
    // SAFETY: the config's float3s, the game's matrix helpers.
    unsafe {
        raw::engine_matrix_translation(t.as_mut_ptr().cast(), bits_of(must(zone, c"position")) as usize as *const f32);
        if !rotated {
            return t;
        }
        let mut r = IDENTITY;
        raw::engine_matrix_rotation(bits_of(must(zone, c"rotation")) as usize as *const f32, r.as_mut_ptr().cast());
        let mut out = IDENTITY;
        raw::engine_matrix_multiply(t.as_ptr().cast(), r.as_ptr().cast(), out.as_mut_ptr().cast()); // rotation, then translation (0x257DB7)
        out
    }
}

/// The zone cooked: its collision geometry from the inline config (as the
/// collision sensors with inline geometries do it, 0x3046F0), the sound and
/// effect zones' own offsets kept for the explosion.
fn hold_zone(zone: raw::DamageZone, config: raw::EngineCfg) -> Option<raw::CollisionGeometry> {
    // SAFETY: the zone resource the query made, one reference ours from here.
    unsafe {
        acquire(zone.references());
        let geometries = must(config, c"collision_geometries");
        if read(zone.geometry_count()) != 0 && count_of(geometries) != 0
            && let (Some(allocator), Some(slot), Some(first)) = (allocator(), zone.geometries(), item(geometries, 0)) {
                let shape = raw::engine_malloc_geometry(allocator, raw::CollisionGeometry::SIZE as u32,
                                                        raw::image::COLLISION_GEOMETRY_INFO as usize as *const c_void);
                if let Some(shape) = shape {
                    core::ptr::write_bytes(shape.address() as usize as *mut u8, 0, raw::CollisionGeometry::SIZE);
                    *shape.vtable() = raw::image::COLLISION_GEOMETRY_VTABLE;
                    *shape.vtable2() = raw::image::COLLISION_GEOMETRY_VTABLE2;
                    slot.set_geometry(Some(shape));
                    raw::engine_geometry_load(at!(shape), at!(first));
                    return Some(shape);
                }
            }
    }
    None
}

/// Every zone uses the same local offsets from the Sponge's damage config.
fn zone_locals(this: raw::Sponge, config: raw::EngineCfg) {
    // SAFETY: the live config and the two inline arrays, bounded by MAX_ZONES.
    unsafe {
        for (key, rotated, count, locals) in [
            (c"sound_zones", false, this.sounds(), this.sound_local()),
            (c"effect_zones", true, this.effects(), this.effect_local()),
        ] {
            if let Some(zones) = child(config, key) {
                let n = u32::from(count_of(zones)).min(MAX_ZONES);
                for i in 0..n {
                    if let Some(z) = item(zones, i as u16) {
                        write_matrix(locals.add(16 * i as usize), &local_matrix(z, rotated));
                    }
                }
                *count = n;
            }
        }
    }
}

/// Rattle's loader takes the model, the particle and the sound (0..2),
/// then we take one reference on each zone (3 onwards); then the cook's finish, as the stock
/// callback 0x25E960 does for Rattle.
pub fn loaded(callee: &SpongeCallee<'_>, results: &SpongeLoad) {
    let (Some(sponge), Some(results)) = (callee.sponge(), results.0) else { return };
    let this = sponge.this;
    // SAFETY: the query's results, alive through the callback; our fields.
    unsafe {
        let cook = this.loading_cook();
        let config = this.loading_config();
        raw::engine_rattle_loaded(at!(this.artefact()), at!(results));
        let damage = config.and_then(|c| c.root()).map(|root| must(must(must(root, c"data"), c"active"), c"damage_zone"));
        if let Some(damage) = damage {
            zone_locals(this, damage);
            if let Some(zone) = results.results().at(3).zone() {
                this.set_zone(Some(zone));
                this.set_made_geometry(hold_zone(zone, damage));
            }
            for index in Index::all() {
                if let Some(zone) = results.results().at(4 + index.get()).zone() {
                    let slot = sponge.gas(index);
                    slot.set_zone(Some(zone));
                    slot.set_made_geometry(hold_zone(zone, damage));
                }
            }
        }
        raw::engine_cook_finish_query(cook.map_or(core::ptr::null_mut(), |c| at!(c)), at!(this.loading_handle()),
                                      at!(this.artefact()),
                                      read(results.query()) as usize as *mut c_void);
        if let Some(config) = config {
            release_config(config);
        }
        this.set_loading_cook(None);
        this.set_loading_config(None);
    }
}

/// 0.28's cook 0x46A8A0 on 0.26g's (0x25E800): one query of the model, the
/// spawn particle and sound and a damage zone (class 75h) made from
/// data/active/damage_zone. False for anything not a sponge.
pub fn query(ctx: &Context<'_>) -> bool {
    // SAFETY: the site's ECX and frame: the cook and the query's arguments.
    let (Some(cook), Some(frame)) = (unsafe { raw::site::sponge_query::cook(ctx) }, unsafe { raw::site::sponge_query::frame(ctx) })
    else {
        return false;
    };
    // SAFETY: the frame's live arguments.
    let (Some(config), Some(artefact)) = (unsafe { frame.config() }, unsafe { frame.artefact() }) else { return false };
    if !config_is_sponge(config) {
        return false;
    }
    let Some(root) = root_of(config) else { return false };
    let object = must(root, c"object");
    let sound = must(object, c"sound_on_spawn");
    let damage = must(must(must(root, c"data"), c"active"), c"damage_zone");
    let (Some(sound_kind), Some(sound_name)) = (item(sound, 0), item(sound, 1)) else { return false };
    let mut requests: [_; REQUESTS] = core::array::from_fn(|_| raw::ResourceRequestStorage::zeroed());
    let objects = [
        (text(must(object, c"model")), CLASS_MODEL),
        (text(must(object, c"particle_on_spawn")), CLASS_PARTICLE),
        (text(sound_name), bits_of(sound_kind)),
    ];
    let mut variant = raw::ConfigVariantStorage::zeroed();
    let mut callback = raw::QueryCallbackStorage::zeroed();
    let Some(allocator) = allocator() else { return false };
    // SAFETY: our rooms, on this stack for the call (the query copies the
    // requests, the creation data and the callback before it returns); the
    // config held until loaded() releases it.
    unsafe {
        for (i, room) in requests.iter_mut().enumerate() {
            let q = room.handle();
            let (path, class) = objects.get(i).copied().unwrap_or((c"damage_zone".as_ptr().cast(), CLASS_DAMAGE_ZONE));
            q.set_path(path.cast_mut());
            *q.class() = class;
        }
        let v = variant.handle();
        *v.vtable() = raw::image::CONFIG_VARIANT_VTABLE;
        core::ptr::copy_nonoverlapping(damage.address() as usize as *const u8, v.value().address() as usize as *mut u8,
                                       raw::EngineCfg::SIZE);
        *v.this() = v.address();
        *v.type_id() = raw::engine_config_variant_type();
        let this = artefact.sponge();
        this.set_loading_cook(Some(cook));
        let resource = config.resource();
        this.set_loading_config(resource);
        if let Some(resource) = resource {
            acquire(resource.references());
        }
        let member = super::sponge_on_loaded_entry().entry();
        let bound = raw::engine_bind_member_callback(Some(callback.handle()), member, 0, this.address(), 0);
        let mut creation = [at!(v); REQUESTS];
        creation[..objects.len()].fill(core::ptr::null_mut());
        raw::engine_query_resources(requests.as_ptr().cast(), REQUESTS as u32, bound.map_or(core::ptr::null_mut(), |c| at!(c)),
                                    allocator, creation.as_mut_ptr().cast(), read(frame.parent()) as usize as *mut c_void, 1);
    }
    true
}

// ---- the throw-grenade state's sites -------------------------------------

/// sponge.predicate: AL the answer for a sponge or an empty slot (false for the stock path).
pub fn predicate(ctx: &mut Context<'_>) -> bool {
    // SAFETY: the site's ECX, the grenade slot's item (0 for an empty slot).
    let answer = match unsafe { raw::site::sponge_predicate::item(ctx) } {
        None => Some(false), // an empty slot: none can be thrown
        item => sponge_item(ctx.thread(), item).map(|s| s.can_throw()),
    };
    let Some(answer) = answer else { return false };
    ctx.set_reg8(Reg::Eax, u8::from(answer));
    true
}

/// What the throw state holds: none, a sponge, or a stock grenade.
pub enum Held<'t> {
    Nothing,
    Sponge(Sponge<'t>),
    Stock,
}

fn held<'t>(thread: &'t Thread, state: Option<raw::ThrowGrenadeState>) -> Held<'t> {
    // SAFETY: a live throw state's grenade.
    match state.and_then(|s| unsafe { s.grenade() }) {
        None => Held::Nothing,
        item => sponge_item(thread, item).map_or(Held::Stock, Held::Sponge),
    }
}

/// sponge.throw: true when the site's throw is done here (a sponge, or none held).
pub fn throw(ctx: &Context<'_>) -> bool {
    // SAFETY: the site's ESI, EDI and frame.
    let (state, player, frame) = unsafe {
        (raw::site::sponge_throw::state(ctx), raw::site::sponge_throw::player(ctx), raw::site::sponge_throw::frame(ctx))
    };
    match held(ctx.thread(), state) {
        Held::Nothing => true,
        Held::Sponge(sponge) => {
            if let (Some(player), Some(frame)) = (player, frame) {
                // SAFETY: the hand's transform on the frame, the player's aim.
                let (hand, aim) = unsafe { (read_matrix(frame.hand()), read_matrix(player.eye())) };
                sponge.throw(&hand, &aim);
            }
            true
        }
        Held::Stock => false,
    }
}

/// sponge.pull: done here (a sponge, or none held): AL the index, ESI the throw state.
pub fn pull(ctx: &mut Context<'_>) -> bool {
    // SAFETY: the site's ESI.
    let substate = unsafe { raw::site::sponge_pull::substate(ctx) };
    // SAFETY: the substate's throw state.
    let state = substate.and_then(|s| unsafe { s.state() });
    let index = match held(ctx.thread(), state) {
        Held::Nothing => 0xFF,
        Held::Sponge(sponge) => {
            sponge.pull();
            0
        }
        Held::Stock => return false,
    };
    ctx.set_reg(Reg::Esi, state.map_or(0, |s| s.address()));
    ctx.set_reg8(Reg::Eax, index);
    true
}

/// sponge.load: a slot past the inventory's 23: no item (EAX 0).
pub fn load(ctx: &mut Context<'_>) -> bool {
    // SAFETY: the site's CL.
    let past = unsafe { raw::site::sponge_load::slot(ctx) } & 0xFF >= SLOTS;
    if past {
        ctx.set_reg(Reg::Eax, 0);
    }
    past
}
