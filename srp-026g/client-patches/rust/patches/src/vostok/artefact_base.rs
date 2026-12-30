//! What every artefact does alike in the game's memory, for patch 502 (artefact_base): each is an item, in a container of
//! an anomaly or in a player's inventory, on the match's own thread. What its kind gives is the kind's own; what the skills
//! make of it is in `artefact_skills`.

use core::iter::once;

use artefact_carry::keeper::Kind;
use engine_math::GameTime;
use game_core::artefact::{Holder, State, Times, Turn, cooldown, cooled, longer_together, seconds_left, works_for};

use super::body::forget_effect;
use super::carry_runtime::read_bytes;
use super::context::{Context, Reg};
use super::hook::Thread;
use super::modifiers::KitModifiers;
use super::supplies::Supplies;
use super::world::read;
use super::{artefact, artefact_skills, carry_ground, item, medical};
use crate::raw::{self, site};

/// The slots a press looks for more artefacts of its kind in.
const SLOTS: core::ops::RangeInclusive<usize> = 13..=18;
/// The kind of item an artefact is.
const ARTEFACT: u32 = 1;

/// An artefact, wherever it is.
#[derive(Clone, Copy)]
pub(super) struct Artefact<'t> {
    pub(super) raw: raw::Artefact,
    pub(super) thread: &'t Thread,
}

impl PartialEq for Artefact<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.raw == other.raw
    }
}

impl<'t> Artefact<'t> {
    /// # Safety
    /// `raw` is a live artefact, on the thread that ticks its world.
    pub(super) unsafe fn of(raw: raw::Artefact, thread: &'t Thread) -> Self {
        Artefact { raw, thread }
    }

    fn item(self) -> raw::Item {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.item() }
    }

    pub(super) fn state(self) -> State {
        // SAFETY: `of`'s contract.
        State::parse(unsafe { read(self.raw.state()) })
    }

    fn set_state(self, state: State) {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.state().write(state.word()) };
    }

    fn times(self) -> Times {
        // SAFETY: `of`'s contract.
        unsafe { Times { to_grow: read(self.raw.spawn_left()), to_cool: read(self.raw.cooldown_left()) } }
    }

    fn set_times(self, times: Times) {
        // SAFETY: `of`'s contract.
        unsafe {
            self.raw.spawn_left().write(times.to_grow);
            self.raw.cooldown_left().write(times.to_cool);
        }
    }

    pub(super) fn player(self) -> Option<raw::Player> {
        // SAFETY: `of`'s contract; an inventory lives as long as what it holds, and in its holder.
        unsafe { Some(self.item().inventory()?.holder()?.player()) }
    }

    /// Its player's kit's modifiers.
    pub(super) fn kit(self) -> KitModifiers<'t> {
        let player = self.player().expect("artefact: whose");
        // SAFETY: `of`'s contract; its player's kit is live.
        unsafe { KitModifiers::of(medical::kit_modifiers(player).expect("artefact: a player's kit"), self.thread) }
    }

    fn holder(self) -> Holder {
        match self.player() {
            None => Holder::Nobody,
            // SAFETY: a live player.
            Some(player) if unsafe { read(player.alive()) } == 0 => Holder::Dead,
            Some(_) => Holder::Alive,
        }
    }

    /// Whether the player who has it lives, to whom it gives what it gives.
    pub(super) fn gives(self) -> bool {
        self.holder() == Holder::Alive
    }

    pub(super) fn works(self) -> bool {
        self.state() == State::Active
    }

    /// Whether its slot counts how many of it there are.
    fn is_stack(self) -> bool {
        // SAFETY: `of`'s contract.
        unsafe { read(self.item().entry().expect("artefact: its entry").stack()) != 0 }
    }

    fn count(self) -> u16 {
        // SAFETY: `of`'s contract.
        if self.is_stack() { unsafe { read(self.item().count()) } } else { 1 }
    }

    /// Its passive again, and it cools from now on.
    fn cool_down(self) {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.cooldown_left().write(cooldown(&self.kit(), read(self.raw.cooldown()))) };
        self.set_state(State::Passive);
    }

    /// Its active is over. A use costs one of a kind that has only so many: the last one is gone from its inventory.
    pub(super) fn end_active(self) {
        // SAFETY: `of`'s contract; one that works is in an inventory's slot.
        unsafe {
            if read(self.raw.default_count()) != u16::MAX {
                item::set_count(self.item(), self.count().wrapping_sub(1));
            }
            if self.is_stack() && self.count() == 0 {
                return Supplies::of(self.item().inventory(), self.thread).remove(read(self.item().inventory_slot()) as u8);
            }
            raw::engine_artefact_disable_active(Some(self.raw));
        }
        self.cool_down();
    }

    /// An anomaly puts it in one of its containers, by the container's number, where it starts to grow, as new.
    pub(super) fn grow(self, container: u8) {
        artefact_skills::renew(self.raw);
        // SAFETY: `of`'s contract.
        unsafe {
            let count = match read(self.raw.default_count()) {
                u16::MAX => 1,
                count => count,
            };
            item::set_count(self.raw.item(), count);
            self.raw.container_id().write(container);
            self.set_times(Times { to_grow: read(self.raw.spawn_time()), to_cool: 0 });
        }
        self.set_state(State::Growing);
    }

    pub(super) fn tick(self, passed: u32, time: GameTime) {
        let (state, mut times) = (self.state(), self.times());
        times.pass(state, passed);
        self.set_times(times);
        match state.turn(times, self.holder()) {
            Turn::Nothing => {}
            Turn::Ripens => self.set_state(State::Grown),
            // SAFETY: `of`'s contract.
            Turn::Works => unsafe {
                raw::engine_artefact_tick_active(Some(self.raw), passed, time.0);
                if raw::engine_artefact_active_is_over(Some(self.raw)) != 0 {
                    self.end_active();
                }
            },
            Turn::Orphaned => {
                if state == State::Active {
                    self.end_active();
                }
                if self.count() > 0 {
                    // SAFETY: `of`'s contract.
                    unsafe { raw::engine_artefact_disable_passive(Some(self.raw)) };
                    self.set_state(State::Orphaned);
                }
            }
        }
    }

    /// Whether a press fires it: a cool one that counts for its holder.
    fn is_ready(self) -> bool {
        self.state() == State::Passive && self.times().to_cool == 0 && !artefact_skills::uncounted(self.thread, self.raw)
    }

    /// Those of its kind in the slots of the inventory it is in.
    fn alike(self) -> impl Iterator<Item = Artefact<'t>> {
        SLOTS.filter_map(move |slot| {
            // SAFETY: `of`'s contract; an item of its class, by the vtable, is an artefact like it.
            unsafe {
                let other = self.item().inventory()?.slots().at(slot).item()?;
                let alike = read(other.vtable()) == read(self.item().vtable()) && read(other.kind()) == ARTEFACT;
                alike.then(|| Artefact { raw: other.artefact(), thread: self.thread })
            }
        })
    }

    /// It and the others of its kind, which one press fires together.
    fn together(self) -> impl Iterator<Item = Artefact<'t>> {
        once(self).chain(self.alike().filter(move |&other| other != self))
    }

    /// Whether none of its kind works in a slot before its own.
    pub(super) fn works_first(self) -> bool {
        self.alike().find(|&one| one == self || one.works()).is_none_or(|first| first == self)
    }

    fn activate(self, time: GameTime) {
        artefact_skills::wear_use(self.raw);
        // SAFETY: `of`'s contract; its effect is played for the player who has it.
        unsafe {
            raw::engine_artefact_enable_active(Some(self.raw), time.0);
            raw::engine_artefact_effect(self.raw.address() as *mut _, time.0);
        }
        medical::share_active(self.thread, self.raw, time);
        artefact_skills::larkspur(self.thread, self.raw);
        artefact_skills::coil_activated(self.thread, self.raw);
        // SAFETY: `of`'s contract.
        unsafe { self.raw.active_since().write(time.0) };
        self.set_state(State::Active);
    }

    /// Its key goes down: every ready one of its kind works from now on, several Onyx longer than one, and the others cool
    /// anew, so that they will be ready together.
    fn press(self, time: GameTime) {
        let ready = self.together().filter(|one| one.is_ready()).count() as u32;
        if ready == 0 {
            return;
        }
        for one in self.together().filter(|one| one.is_ready()) {
            one.activate(time);
            if artefact::kind(one.item()) == Some(Kind::Onyx) {
                // SAFETY: `of`'s contract, and it is an Onyx.
                unsafe {
                    let left = one.raw.onyx().active_left();
                    left.write(read(left).wrapping_add(longer_together(ready)));
                }
            }
        }
        for one in self.together() {
            // SAFETY: `of`'s contract.
            let held = unsafe { one.item().inventory() }.is_some();
            if held && one.state() == State::Passive && one.times().to_cool != 0 {
                one.cool_down();
            }
        }
    }
}

/// What is left of an artefact's active, ms: each kind keeps it in a place of its own.
#[derive(Clone, Copy)]
pub(super) struct ActiveTime(*mut u32);

impl ActiveTime {
    /// # Safety
    /// `at` is that place in a live artefact.
    pub(super) unsafe fn at(at: *mut u32) -> Self {
        ActiveTime(at)
    }

    pub(super) fn left(self) -> u32 {
        // SAFETY: `at`'s contract.
        unsafe { read(self.0) }
    }

    pub(super) fn set(self, left: u32) {
        // SAFETY: `at`'s contract.
        unsafe { self.0.write(left) };
    }

    /// Its active begins, for the time its config says.
    pub(super) fn begin(self, artefact: Artefact<'_>, config: u32) {
        self.set(works_for(&artefact.kit(), config));
    }

    pub(super) fn pass(self, passed: u32) {
        self.set(self.left().saturating_sub(passed));
    }

    pub(super) fn save(self, writer: raw::BufferWriter) {
        let (file, function) = (c"artefact_base.rs".as_ptr().cast(), c"ActiveTime::save".as_ptr().cast());
        // SAFETY: `at`'s contract; the writer copies its value before it returns, and the names are terminated statics.
        unsafe {
            raw::engine_write_u32(self.0.cast(), Some(writer), file, 0, function, c"m_time_left_to_deactivate".as_ptr().cast());
        }
    }

    /// # Safety
    /// `cell` is a live cell of the screen.
    pub(super) unsafe fn show(self, cell: raw::QuickCell) {
        // SAFETY: the caller's.
        unsafe { cell.timer().write(seconds_left(self.left())) };
    }
}

pub fn tick(ctx: &mut Context<'_>) {
    use site::artefact_base_tick as at;
    // SAFETY: at tick's start ECX is an artefact and the rest on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("artefact: tick's arguments");
        let artefact = Artefact::of(at::artefact(ctx).expect("artefact: which"), ctx.thread());
        artefact.tick(read(told.elapsed()), GameTime(read(told.time())));
    }
}

pub fn press(ctx: &mut Context<'_>) {
    use site::artefact_base_press as at;
    // SAFETY: at action's start ECX is an artefact and the rest on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("artefact: action's arguments");
        if read(told.pressed()) != 0 {
            let artefact = Artefact::of(at::artefact(ctx).expect("artefact: which"), ctx.thread());
            artefact.press(GameTime(read(told.time())));
        }
    }
}

/// An anomaly puts it in one of its containers.
/// It is of a world from now on, where its own class puts what is drawn of it into the scene. Each kind has that of its own.
///
/// # Safety
/// `artefact` and `world` are what a kind's set_game_world_core has at its store: a live artefact and the world it is told.
unsafe fn join(artefact: Option<raw::Artefact>, world: Option<raw::CoreWorld>) {
    // SAFETY: the caller's.
    unsafe { artefact.expect("artefact: which").item().set_world(world) }
}

pub fn join_spring(ctx: &mut Context<'_>) {
    use site::artefact_base_joins_spring as at;
    // SAFETY: at the store of the Spring's set_game_world_core ECX is the artefact and EAX the world.
    unsafe { join(at::artefact(ctx), at::world(ctx)) }
}

pub fn join_lifebone(ctx: &mut Context<'_>) {
    use site::artefact_base_joins_lifebone as at;
    // SAFETY: as `join_spring`, the Lifebone's.
    unsafe { join(at::artefact(ctx), at::world(ctx)) }
}

pub fn join_onyx(ctx: &mut Context<'_>) {
    use site::artefact_base_joins_onyx as at;
    // SAFETY: as `join_spring`, the Onyx's.
    unsafe { join(at::artefact(ctx), at::world(ctx)) }
}

pub fn join_rattle(ctx: &mut Context<'_>) {
    use site::artefact_base_joins_rattle as at;
    // SAFETY: as `join_spring`, the Rattle's, which the Sponge has too.
    unsafe { join(at::artefact(ctx), at::world(ctx)) }
}

pub fn grow(ctx: &mut Context<'_>) {
    use site::artefact_base_grow as at;
    // SAFETY: at on_spawned's start EAX is an artefact and the container on the stack.
    unsafe {
        let container = at::arguments(ctx).and_then(|told| told.container()).expect("artefact: which container");
        let artefact = Artefact::of(at::artefact(ctx).expect("artefact: which"), ctx.thread());
        artefact.grow(read(container.id()));
    }
}

/// A player has it from now on.
pub fn taken(ctx: &mut Context<'_>) {
    // SAFETY: at on_taken's start ECX is an artefact in a player's inventory.
    unsafe {
        let artefact = Artefact::of(site::artefact_base_taken::artefact(ctx).expect("artefact: which"), ctx.thread());
        raw::engine_artefact_enable_passive(Some(artefact.raw));
        artefact.set_state(State::Passive);
    }
}

/// Its player has it no more: it is still in the inventory while this runs.
pub fn removed(ctx: &mut Context<'_>) {
    // SAFETY: at on_removed's start ECX is an artefact in a player's inventory.
    unsafe {
        let artefact = Artefact::of(site::artefact_base_removed::artefact(ctx).expect("artefact: which"), ctx.thread());
        if artefact.state() == State::Active {
            raw::engine_artefact_disable_active(Some(artefact.raw));
        }
        raw::engine_artefact_disable_passive(Some(artefact.raw));
        artefact.set_state(State::Away);
    }
}

/// The time of its effect: it stands at the beginning until the artefact works no more.
pub fn effect_time(ctx: &mut Context<'_>) {
    use site::artefact_base_effect_time as at;
    // SAFETY: at calculate's start ECX is an artefact's calculator and the place of the answer on the stack.
    let answer = unsafe {
        let raw = at::calculator(ctx).and_then(|calculator| calculator.artefact()).expect("artefact: whose effect");
        let answer = at::arguments(ctx).and_then(|told| told.result()).expect("artefact: where the time goes");
        answer.interval().write(0);
        answer.time().write(0.0);
        answer.ended().write(u8::from(Artefact::of(raw, ctx.thread()).state() != State::Active));
        answer.address()
    };
    ctx.set_reg(Reg::Eax, answer);
}

pub fn shown(ctx: &mut Context<'_>) {
    use site::artefact_base_shown as at;
    // SAFETY: at get_item_props' start ECX is an artefact and the cell on the stack.
    unsafe {
        let artefact = Artefact::of(at::artefact(ctx).expect("artefact: which"), ctx.thread());
        artefact.show(at::arguments(ctx).and_then(|told| told.cell()).expect("artefact: get_item_props' argument"));
    }
}

pub fn save(ctx: &mut Context<'_>) {
    use site::artefact_base_save as at;
    // SAFETY: at serialize's start ECX is an artefact and the rest on the stack.
    unsafe {
        let artefact = Artefact::of(at::artefact(ctx).expect("artefact: which"), ctx.thread());
        artefact.save(at::arguments(ctx).expect("artefact: serialize's arguments"));
    }
}

pub fn load(ctx: &mut Context<'_>) {
    use site::artefact_base_load as at;
    // SAFETY: at deserialize's start ECX is an artefact and the rest on the stack.
    unsafe {
        let artefact = Artefact::of(at::artefact(ctx).expect("artefact: which"), ctx.thread());
        artefact.load(at::arguments(ctx).expect("artefact: deserialize's arguments"));
    }
}

impl Artefact<'_> {
    /// What its cell of the screen says: which item it is, how many, and how cool one that cools is.
    ///
    /// # Safety
    /// `cell` is a live cell of the screen.
    pub(super) unsafe fn show(self, cell: raw::QuickCell) {
        // SAFETY: `of`'s contract and the caller's.
        unsafe {
            cell.dict_id().write(read(self.item().entry().expect("artefact: its entry").dict_id()));
            cell.count().write(read(self.item().count()));
            let left = read(self.raw.cooldown_left());
            if left > 0 {
                cell.cooled().write(cooled(left, read(self.raw.cooldown())));
            }
        }
    }

    /// Saves it, by the game's writers, which name each value for the dump of a world that is not the others'.
    ///
    /// # Safety
    /// `told` is what the game gave a serialize that runs. The writer it returns lives as long.
    pub(super) unsafe fn save(self, told: raw::CarriedSaveArguments) -> raw::BufferWriter {
        // SAFETY: `of`'s contract and the caller's. A writer copies its value before it returns; the names are terminated
        // statics.
        unsafe {
            let raw = self.raw;
            let writer = told.writer().expect("artefact: serialize's writer");
            let (file, function) = (c"artefact_base.rs".as_ptr().cast(), c"Artefact::save".as_ptr().cast());
            let word = |value: *mut u32, name: &core::ffi::CStr| {
                raw::engine_write_u32(value.cast(), Some(writer), file, 0, function, name.as_ptr().cast());
            };
            let byte = |value: *const u8, name: &core::ffi::CStr| {
                raw::engine_write_u8(value.cast(), Some(writer), file, 0, function, name.as_ptr().cast());
            };
            item::save(raw.item(), Some(writer), self.thread);
            let state = self.state();
            let first = artefact_skills::save_wear(raw, state.word() as u8, writer);
            byte(&raw const first, c"m_state");
            if state.is_contained() {
                byte(raw.container_id(), c"m_container_id");
                if state == State::Growing {
                    word(raw.spawn_left(), c"m_time_left_to_spawn");
                }
            } else {
                word(raw.cooldown_left(), c"m_time_left_to_cool");
            }
            carry_ground::save(self.thread, raw, writer);
            artefact_skills::save(self.thread, raw, writer);
            word(raw.active_since(), c"m_last_activation_time_ms");
            if told.effects().is_some() {
                raw::engine_effect_ref_save(told.effects(), Some(raw.effect()));
            }
            writer
        }
    }

    /// Loads it. Without saved effects it plays the effect of its active from its start.
    ///
    /// # Safety
    /// `told` is what the game gave a deserialize that runs. The reader it returns lives as long.
    pub(super) unsafe fn load(self, told: raw::CarriedLoadArguments) -> Loading {
        // SAFETY: `of`'s contract and the caller's. The item's own part comes first: it says whose it is.
        unsafe {
            let raw = self.raw;
            let reader = Loading(told.reader().expect("artefact: deserialize's reader"));
            item::load(raw.item(), Some(reader.0), self.thread);
            raw.container_id().write(u8::MAX);
            let mut times = Times { to_grow: u32::MAX, to_cool: 0 };
            let state = State::parse(u32::from(artefact_skills::load_wear(raw, reader.0).expect(Loading::ENDS)));
            self.set_state(state);
            if state.is_contained() {
                let [container] = read_bytes(reader.0).expect(Loading::ENDS);
                raw.container_id().write(container);
                if state == State::Growing {
                    times.to_grow = reader.word();
                }
            } else {
                times.to_cool = reader.word();
            }
            self.set_times(times);
            carry_ground::load(self.thread, raw, reader.0);
            artefact_skills::load(self.thread, raw, reader.0);
            raw.active_since().write(reader.word());
            self.load_effect(told.effects());
            reader
        }
    }

    fn load_effect(self, saved: Option<raw::BufferReader>) {
        // SAFETY: `of`'s contract; the reader is the game's own.
        unsafe {
            let effect = self.raw.effect();
            if saved.is_some() {
                raw::engine_effect_ref_load(saved, Some(effect));
                if let Some(player) = self.player() {
                    raw::engine_effect_ref_resolve(Some(player.effects()), Some(effect));
                }
                return;
            }
            forget_effect(effect);
            if self.state() == State::Active {
                raw::engine_artefact_effect(self.raw.address() as *mut _, read(self.raw.active_since()));
            }
        }
    }
}

/// A world an artefact is loaded from.
pub(super) struct Loading(raw::BufferReader);

impl Loading {
    const ENDS: &str = "artefact: a world that ends in an artefact";

    pub(super) fn word(&self) -> u32 {
        u32::from_le_bytes(read_bytes(self.0).expect(Self::ENDS))
    }
}
