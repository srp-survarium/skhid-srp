//! Patch 270, Catch the Artifact (docs/notes/catch-the-battery.md, "The
//! exe"; Catch the Battery until revision 81): the game's side of
//! `catch_battery_rule`. What the game objects are and what is safe to do
//! with them: the rule's cook (a static of ours registered as the game's
//! are, its vtable a copy of the client gather cook's), the rule it makes (a
//! native gather rule object, our vtable a copy of the client gather rule's;
//! its batteries the cook's, registered, never in the world), the gather
//! cook's results at the two places it reads the project, the statistics'
//! battery event, the world's writer.
//!
//! The rule's state is the patch's (by the rule object's address); nothing
//! here keeps any.

use core::cell::UnsafeCell;
use core::ffi::{CStr, c_void};
use core::marker::PhantomData;
use core::sync::atomic::{AtomicU32, Ordering};

use super::artefact_hunt::{HuntWorld, Registration, RuleCore, RuleQuery, RuleWriter};
use super::context::Context;
use super::hook::{CallbackEntry, Handle, Thread};
use super::match_rules::{MatchClock, clock_of};
use super::project::NativeVtable;
use super::world::read;
use crate::raw;

/// The resource class the cook registers (1E2h: Research's is 1E0h, Artifact
/// Hunt's 1E1h).
pub const CLASS: usize = 482;
/// game_match_rule_base's type of our rule: no type the game's code looks
/// for (1, the gather rule's, would start the statistics' battery records,
/// which want two containers).
pub const RULE_TYPE: u32 = 7;
/// The places a world keeps (the active places' bits 0..19).
const PLACE_BITS: usize = 20;
/// cook_base::result_enum's success, asserted, no error (the gather cook's
/// finish 0x2F30E7..0x2F30EE).
const SUCCESS: (u32, u32, u32) = (3, 1, 0);

/// The cook: a static object the game keeps a pointer to for good.
pub struct Cook {
    storage: UnsafeCell<raw::CtbCookStorage>,
    registration: UnsafeCell<Registration>,
}

// SAFETY: registered and read on the game's thread only (Thread is not Send).
unsafe impl Sync for Cook {}

impl Cook {
    pub const fn new() -> Cook {
        Cook { storage: UnsafeCell::new(raw::CtbCookStorage::zeroed()), registration: UnsafeCell::new(Registration::Pending) }
    }

    /// At game::query_base_resources' start (the game's constructor, after
    /// its own client cooks): the cook made as the game's rule cooks are
    /// ({vtable, class, -1, thread, 8, the game}) and registered, unless its
    /// class is another's.
    pub fn register(&'static self, ctx: &Context<'_>, methods: NativeVtable<raw::GatherClientCookMethods>) -> Registration {
        // SAFETY: on the game's thread, in the constructor; the object is this
        // static's, never moved or freed; register_cook's table is the
        // image's (begin, end), grown to 206h places by its first call.
        unsafe {
            if *self.registration.get() != Registration::Pending {
                return *self.registration.get();
            }
            let Some(game) = raw::site::game_query_base_resources::game(ctx) else { return Registration::Pending };
            let table = raw::image::cooks();
            if let (Some(first), Some(end)) = (table.first(), table.end()) {
                let count = end.index_from(first).unwrap_or(0);
                if count <= CLASS || read(first.at(CLASS).cook()) != 0 {
                    *self.registration.get() = Registration::ClassTaken;
                    return Registration::ClassTaken;
                }
            }
            let cook = (*self.storage.get()).handle();
            *cook.vtable() = methods.address();
            *cook.class() = CLASS as u32;
            *cook.unused() = u32::MAX;
            *cook.thread() = (raw::engine_get_current_thread_id)();
            *cook.flags() = 8;
            cook.set_game(Some(game));
            raw::engine_register_ctb_cook(Some(cook));
            *self.registration.get() = Registration::Registered;
            Registration::Registered
        }
    }

    /// Whether `cook` is this one (the gather cook's code runs for both).
    fn is(&self, cook: raw::CtbCook) -> bool {
        // SAFETY: the storage's address alone, compared.
        unsafe { (*self.storage.get()).handle().address() == cook.address() }
    }
}

impl Default for Cook {
    fn default() -> Self {
        Self::new()
    }
}

/// A rule object kept between hooks: whose state a slot is called for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleKey(u32);

impl RuleKey {
    /// The rule object's address: what the cook's create returns the game.
    pub fn address(self) -> u32 {
        self.0
    }

    /// A key of no rule, for the host tests of the patch's logic.
    #[cfg(test)]
    pub fn for_tests(address: u32) -> RuleKey {
        RuleKey(address)
    }
}

/// The rule object's size (the cook's slot 10).
pub const RULE_SIZE: u32 = raw::CtbRule::SIZE as u32;

/// The cook the gather cook's results call (ours: our vtable's slots are
/// only in it).
pub struct CtbCook<'t> {
    native: raw::CtbCook,
    thread: &'t Thread,
}

impl<'t> Handle<'t> for CtbCook<'t> {
    type Raw = raw::CtbCook;
    unsafe fn from_raw(thread: &'t Thread, native: Option<raw::CtbCook>) -> Option<Self> {
        Some(CtbCook { native: native?, thread })
    }
}

impl<'t> CtbCook<'t> {
    pub(in crate::vostok) fn raw(&self) -> raw::CtbCook {
        self.native
    }

    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    /// The client gather rule's create (0x206310) for our rule: the game's
    /// allocator under the gather rule's name, the native constructor
    /// (0x313970: the batteries' vector, the empty containers, the core's
    /// place +158h), then our vtable, tdm's link resolver (the gather one's
    /// reads the project's containers), the type [`RULE_TYPE`], the cook's
    /// game and an idle tick delegate; none without memory.
    pub fn make_rule(&self, methods: NativeVtable<raw::GatherClientRuleMethods>, query: &RuleQuery<'_>) -> Option<RuleKey> {
        let allocator = super::gun_cook::allocator()?;
        // SAFETY: on the loading thread (the cook's results); the game's
        // allocator and an allocation name of the image; the room is the
        // rule's size, its native part constructed before any field of ours
        // is written; the query is the results', alive while they run.
        unsafe {
            let name = raw::engine_allocation_name(raw::image::GATHER_RULE_NAME as usize as *const c_void);
            let room = raw::engine_malloc(allocator, RULE_SIZE, name);
            if room.is_null() {
                return None;
            }
            let rule = raw::engine_gather_rule_core(room, query.raw())?;
            *rule.vtable() = methods.address();
            *rule.resolver() = raw::image::TDM_RULE_RESOLVER_METHODS;
            *rule.rule_type() = RULE_TYPE;
            rule.set_game(self.native.game());
            let tick = rule.tick();
            *tick.object() = 0;
            *tick.function() = 0;
            tick.set_previous(None);
            tick.set_next(None);
            *tick.order() = 0;
            *tick.enabled() = 0;
            Some(RuleKey(rule.address()))
        }
    }
}

/// A rule of ours, the object the cook made.
pub struct CtbRule<'t> {
    native: raw::CtbRule,
    thread: &'t Thread,
}

impl<'t> Handle<'t> for CtbRule<'t> {
    type Raw = raw::CtbRule;
    unsafe fn from_raw(thread: &'t Thread, native: Option<raw::CtbRule>) -> Option<Self> {
        Some(CtbRule { native: native?, thread })
    }
}

impl<'t> CtbRule<'t> {
    pub(in crate::vostok) fn raw(&self) -> raw::CtbRule {
        self.native
    }

    pub fn key(&self) -> RuleKey {
        RuleKey(self.native.address())
    }

    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    /// Slot 11 after the native one: the tick a delegate at the end of the
    /// world's second list, keyed by the core's counter (the time rule's
    /// set_game_world_core 0x318050), after the native registration of the
    /// batteries (whose ids came from the same counter).
    pub fn add_tick(&self, tick: CallbackEntry<super::OrigCtbTick>) {
        // SAFETY: the game gives the rule its core once, on the loading
        // thread, and the native slot 11 just kept it (+158h); the delegate is
        // the rule's own, the list and the counter the core's; nothing else
        // touches them meanwhile.
        unsafe {
            let Some(core) = self.native.core() else { return };
            let delegate = self.native.tick();
            *delegate.object() = self.native.address();
            *delegate.function() = tick.entry() as usize as u32;
            if let Some(counter) = core.tick_counter() {
                *delegate.order() = read(counter.value());
                *counter.value() = read(counter.value()).wrapping_add(1);
            }
            *delegate.enabled() = 1;
            let list = core.logic_ticks();
            *list.count() = read(list.count()).wrapping_add(1);
            delegate.set_previous(list.tail());
            delegate.set_next(None);
            match list.tail() {
                Some(tail) if list.head().is_some() => tail.set_next(Some(delegate)),
                _ => list.set_head(Some(delegate)),
            }
            list.set_tail(Some(delegate));
        }
    }

    /// The world the rule plays in, once slot 11 gave it one.
    pub fn world(&self) -> Option<CatchWorld<'t>> {
        // SAFETY: the rule's core, alive as long as the rule.
        let core = unsafe { self.native.core() }?;
        Some(CatchWorld { core, thread: self.thread })
    }
}
/// The world our rule plays in.
#[derive(Clone, Copy)]
pub struct CatchWorld<'t> {
    core: raw::CoreWorld,
    thread: &'t Thread,
}

impl<'t> CatchWorld<'t> {
    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    /// The same world as Artifact Hunt's view of it names.
    pub(in crate::vostok) fn of(world: &HuntWorld<'t>) -> CatchWorld<'t> {
        let (core, thread) = (world.core(), world.thread());
        CatchWorld { core, thread }
    }

    /// Artifact Hunt's view of the same world (players, score events).
    pub fn players(&self) -> HuntWorld<'t> {
        HuntWorld::of_core(self.core, self.thread)
    }

    /// Where the match is at `now`, by the time rule.
    pub fn clock(&self, now: u32) -> Option<MatchClock> {
        // SAFETY: the live core of our rule, its rules vector.
        unsafe { clock_of(self.core, now) }
    }

    /// The places in the match (the core's active places).
    pub fn players_in(&self) -> usize {
        // SAFETY: the live core's mask.
        (unsafe { read(self.core.active_places()) }.count_ones() as usize).min(PLACE_BITS)
    }

    pub(in crate::vostok) fn core(&self) -> raw::CoreWorld {
        self.core
    }

    /// The world of the match being played (a live match or a replay).
    pub fn of_match(thread: &'t Thread) -> Option<CatchWorld<'t>> {
        Some(CatchWorld { core: super::artefact_skills::match_core()?, thread })
    }

    pub fn key(&self) -> super::world::WorldKey {
        super::world::WorldKey::of(self.core)
    }
}

impl<'t> RuleCore<'t> {
    /// Its world, as our rule sees it.
    pub fn catch_world(&self, thread: &'t Thread) -> Option<CatchWorld<'t>> {
        Some(CatchWorld { core: self.raw()?, thread })
    }
}

/// The rule a tick delegate of ours is called on (the delegate's object).
pub struct CtbTickRule<'t> {
    native: Option<raw::CtbRule>,
    thread: &'t Thread,
}

impl<'t> CtbTickRule<'t> {
    /// # Safety
    /// The delegate's object: a rule of ours (only its own delegate has our
    /// function), alive while the world ticks.
    pub(in crate::vostok) unsafe fn from_raw(thread: &'t Thread, native: Option<raw::CtbRule>) -> CtbTickRule<'t> {
        CtbTickRule { native, thread }
    }
    pub fn rule(&self) -> Option<CtbRule<'t>> {
        Some(CtbRule { native: self.native?, thread: self.thread })
    }
}

/// The gather cook's results (0x2F2880) at one of the two places it reads
/// the project: its cook, its query, the rule its create made.
pub struct CookResults<'t> {
    cook: raw::CtbCook,
    query: Option<raw::QueryResultForCook>,
    rule: Option<raw::CtbRule>,
    _thread: PhantomData<&'t Thread>,
}

impl<'t> CookResults<'t> {
    /// Before the spawners (`gather_cook.spawners`): ours only.
    pub fn at_spawners(ctx: &'t Context<'_>, cook: &'static Cook) -> Option<Self> {
        use raw::site::gather_cook_spawners as site;
        // SAFETY: the function's frame by EBP at the site: three locals it
        // wrote before (0x2F28A8..0x2F28B5).
        unsafe { Self::of(site::frame(ctx)?, cook) }
    }

    /// Before the containers (`gather_cook.containers`): ours only.
    pub fn at_containers(ctx: &'t Context<'_>, cook: &'static Cook) -> Option<Self> {
        use raw::site::gather_cook_containers as site;
        // SAFETY: as at_spawners.
        unsafe { Self::of(site::frame(ctx)?, cook) }
    }

    /// # Safety
    /// The frame is the results' own at one of its two sites.
    unsafe fn of(frame: raw::GatherCookResultsFrame, cook: &'static Cook) -> Option<Self> {
        // SAFETY: the caller's frame; its three pointers read, the cook's
        // compared with ours before anything else of it is taken.
        unsafe {
            let this = frame.cook()?;
            if !cook.is(this) {
                return None;
            }
            Some(Self { cook: this, query: frame.query(), rule: frame.rule(), _thread: PhantomData })
        }
    }

    /// What the gather cook does when its containers came (0x2F3082..
    /// 0x2F30EE), without them: the rule is the query's resource (a reference
    /// for the by-value argument the setter lets go of), of our size, and the
    /// query succeeded.
    pub fn finish(&self) {
        let _ = self.cook;
        let Some(query) = self.query else { return };
        // SAFETY: the cook's own query, still waiting for its resource; the
        // rule its create made (count +0D0h), handed over once; the allocator
        // the image's constant the game passes there.
        unsafe {
            if let Some(rule) = self.rule {
                AtomicU32::from_ptr(rule.references()).fetch_add(1, Ordering::SeqCst);
            }
            raw::engine_set_rule_resource(Some(query), self.rule,
                                          raw::image::UNMANAGED_RESOURCE_ALLOCATOR as usize as *mut c_void, RULE_SIZE);
            raw::engine_finish_query(Some(query), SUCCESS.0, SUCCESS.1, SUCCESS.2);
        }
    }
}

/// The statistics' battery event (`statistics.victory_item_event`): whether
/// they have no battery rule (the event manager never started).
pub fn statistics_without_batteries(ctx: &Context<'_>) -> bool {
    use raw::site::statistics_victory_item_event as site;
    // SAFETY: the handler's EAX, the live shared statistics; its manager's
    // rule pointer read.
    unsafe { site::statistics(ctx).is_some_and(|statistics| statistics.victory_items().rule().is_none()) }
}

/// A field of the rule's state through the game's writer of its size (as
/// the gather rule's serialize writes its own): its bytes, and its name in
/// the hash-mismatch dump.
/// Patch 279's field (Arms Race's rule, which shares this class), written as [`write_field`] writes
/// 482's.
pub fn write_race_field(writer: &RuleWriter<'_>, field: srp_validate::arms_race_rule::Field, line: u32) {
    let value = match field.value {
        srp_validate::arms_race_rule::Value::U8(value) => catch_battery_rule::Value::U8(value),
        srp_validate::arms_race_rule::Value::U16(value) => catch_battery_rule::Value::U16(value),
    };
    write_field(writer, catch_battery_rule::Field { name: field.name, value }, line);
}

pub fn write_field(writer: &RuleWriter<'_>, field: catch_battery_rule::Field, line: u32) {
    const FILE: &CStr = c"catch_battery.rs";
    const SERIALIZE: &CStr = c"srp::catch_battery_rule::serialize";
    let Some(writer) = writer.raw() else { return };
    // SAFETY: the snapshot's live writer; the value is a local the writer
    // copies before it returns; the names are terminated statics.
    unsafe {
        let (file, function, name) = (FILE.as_ptr().cast(), SERIALIZE.as_ptr().cast(), field.name.as_ptr().cast());
        match field.value {
            catch_battery_rule::Value::U8(value) => raw::engine_write_u8((&raw const value).cast(), Some(writer), file, line, function, name),
            catch_battery_rule::Value::U16(value) => {
                raw::engine_write_u16((&raw const value).cast(), writer.address() as usize as *mut c_void, file, line, function, name)
            }
            catch_battery_rule::Value::U32(value) => raw::engine_write_u32((&raw const value).cast(), Some(writer), file, line, function, name),
        }
    }
}
