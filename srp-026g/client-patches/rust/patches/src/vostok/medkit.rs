//! Medicines in the game's memory, for patch 500 (medkit): each is an item of its user's inventory, on the match's own
//! thread. What the skills change of them is in `medical`.

use core::iter::successors;

use engine_math::{GameTime, floor};
use game_core::medicine::{self, Course, Stock, Times};
use game_core::protection;

use super::artefact_hunt::RuleReader;
use super::context::Context;
use super::hook::Thread;
use super::modifiers::KitModifiers;
use super::ticks::{self, TickList};
use super::world::read;
use super::{medical, protectors};
use crate::raw::{self, site};

/// A medicine, wherever it is.
#[derive(Clone, Copy)]
struct Kept(raw::Medkit);

impl Kept {
    /// # Safety
    /// `raw` is a live medkit, on the thread that ticks its world.
    unsafe fn of(raw: Option<raw::Medkit>) -> Self {
        Kept(raw.expect("medkit: which"))
    }

    fn in_use(self) -> bool {
        // SAFETY: `of`'s contract.
        unsafe { read(self.0.active()) != 0 }
    }

    fn times(self) -> Times {
        // SAFETY: `of`'s contract.
        unsafe {
            Times {
                delay: read(self.0.use_delay()),
                activity: read(self.0.duration()),
                activity_share: read(self.0.skill_weight()),
            }
        }
    }

    fn course(self) -> Course {
        // SAFETY: `of`'s contract.
        unsafe { Course { delay: read(self.0.delay_remaining()), activity: read(self.0.remaining()) } }
    }

    fn set_course(self, course: Course) {
        // SAFETY: `of`'s contract.
        unsafe {
            self.0.delay_remaining().write(course.delay);
            self.0.remaining().write(course.activity);
        }
    }

    /// What it heals, each with what it healed so far.
    fn influences(self) -> impl Iterator<Item = (raw::MedicalInfluence, *mut f32)> {
        // SAFETY: `of`'s contract: it has as many of each as it says.
        let (first, healed, count) = unsafe { (self.0.heals(), self.0.healed(), read(self.0.influences())) };
        // SAFETY: as above.
        first.into_iter().flat_map(move |first| (0..usize::from(count)).map(move |at| unsafe { (first.at(at), healed.add(at)) }))
    }

    fn protections(self) -> impl Iterator<Item = raw::MedicalProtection> {
        // SAFETY: `of`'s contract: it has as many as it says.
        let (first, count) = unsafe { (self.0.protection(), read(self.0.protection_count())) };
        // SAFETY: as above.
        first.into_iter().flat_map(move |first| (0..usize::from(count)).map(move |at| unsafe { first.at(at) }))
    }

    /// The world ticks it from now on.
    fn wake(self) {
        // SAFETY: `of`'s contract; one that comes into use is in a world and in no list of its ticks.
        unsafe {
            let world = self.0.item().world().expect("medkit: a world");
            ticks::join(world, self.0.tick_node(), TickList::ItemsInUse);
        }
    }

    /// It is out of use: what it healed is forgotten, and the world ticks it no more.
    fn rest(self) {
        // SAFETY: `of`'s contract; one that was in use is in a world and in the list of its ticks.
        unsafe {
            for (_, healed) in self.influences() {
                healed.write(0.0);
            }
            ticks::leave(self.0.item().world().expect("medkit: a world"), self.0.tick_node());
        }
    }
}

/// A medicine in a player's hands.
pub(super) struct Medicine<'t> {
    kept: Kept,
    holder: raw::Player,
    kit: KitModifiers<'t>,
    thread: &'t Thread,
}

impl<'t> Medicine<'t> {
    /// # Safety
    /// `raw` is a live medkit in a player's inventory, on the thread that ticks it.
    pub(super) unsafe fn of(raw: raw::Medkit, thread: &'t Thread) -> Self {
        // SAFETY: the caller's; an inventory lives as long as what it holds, and in its holder.
        unsafe {
            let holder = raw.item().inventory().and_then(|inventory| inventory.holder()).expect("medkit: whose").player();
            let kit = KitModifiers::of(medical::kit_modifiers(holder).expect("medkit: a player's kit"), thread);
            Medicine { kept: Kept(raw), holder, kit, thread }
        }
    }

    /// How long it is used before it works, ms.
    pub(super) fn delay(&self) -> u32 {
        let delay = self.kept.times().delay(&self.kit);
        // SAFETY: `of`'s contract.
        floor(unsafe { medical::adjusted_use_time(self.thread, self.holder, self.kept.0, delay) })
    }

    /// How long it works, ms.
    pub(super) fn activity(&self) -> u32 {
        let activity = self.kept.times().activity(&self.kit);
        // SAFETY: `of`'s contract.
        floor(unsafe { medical::adjusted_duration(self.thread, self.holder, self.kept.0, activity) })
    }

    pub(super) fn course(&self) -> Course {
        self.kept.course()
    }

    /// A bullet cuts its heal short: it goes on with this.
    pub(super) fn cut_to(&self, activity: u32) {
        self.kept.set_course(Course { delay: 0, activity });
    }

    /// Who listens hears that its use starts or ends. The match's statistics have a method for it that does nothing
    /// (0x31AD50).
    fn tell(&self, time: GameTime, starts: bool) {
        // SAFETY: `of`'s contract; the listeners' links lead to live ones, and one may leave while it is told.
        unsafe {
            let first = self.holder.damage_model().expect("medkit: a player's body").drug_listeners();
            for listener in successors(first, |listener| listener.next()) {
                if read(listener.target()) != 0 {
                    raw::engine_tell_drug_listener(Some(listener), time.0, Some(self.kept.0), u32::from(starts));
                }
            }
        }
    }

    /// Its user starts to use it.
    fn start(&self, time: GameTime) {
        // SAFETY: `of`'s contract.
        unsafe {
            self.kept.0.active().write(1);
            let activity = self.activity();
            medical::fleet_foot(self.thread, self.holder, self.kept.0);
            self.kept.set_course(Course { delay: self.delay(), activity });
        }
        self.kept.wake();
        self.tell(time, true);
        self.protect();
    }

    /// Its use ends. What is left of its times stays in it.
    pub(super) fn stop(&self, time: GameTime) {
        // SAFETY: `of`'s contract; its node is in the kit's list once it works.
        unsafe {
            self.kept.0.active().write(0);
            let activity = self.activity();
            medical::fleet_foot(self.thread, self.holder, self.kept.0);
            if self.course().begun(activity) {
                self.kit.unlink(self.kept.0.drug_activity());
            }
        }
        self.tell(time, false);
        self.kept.rest();
        for protection in self.kept.protections() {
            // SAFETY: `of`'s contract.
            unsafe { protectors::leave(protectors::part(self.holder, protection.name()), protection.protector()) };
        }
    }

    /// Each part of the body that it protects asks it from now on.
    fn protect(&self) {
        for protection in self.kept.protections() {
            // SAFETY: `of`'s contract; it protects nothing before it is used.
            unsafe { protectors::join(protectors::part(self.holder, protection.name()), protection.protector()) };
        }
    }

    /// Its use is over and it begins to work: the affects it is for end.
    fn begin(&self, time: GameTime) {
        // SAFETY: `of`'s contract: it has as many affects as it says, and its node is in no list yet.
        unsafe {
            let affects = self.kept.0.affects().into_iter();
            for affect in affects.flat_map(|first| (0..usize::from(read(self.kept.0.affect_count()))).map(move |at| first.at(at))) {
                let part = protectors::part(self.holder, affect.name());
                raw::engine_remove_affect(Some(part), time.0, read(affect.affect()));
            }
            medical::second_wind(self.thread, self.holder, self.kept.0);
        }
        self.works();
    }

    /// The kit counts it as a drug that works.
    pub(super) fn works(&self) {
        // SAFETY: `of`'s contract; the node is in no list before.
        self.kit.link(unsafe { self.kept.0.drug_activity() });
    }

    /// It worked for some milliseconds and has `left`.
    fn heal(&self, worked: u32, left: u32, time: GameTime) {
        let seconds = worked as f32 * 0.001;
        for (influence, healed) in self.kept.influences() {
            // SAFETY: `of`'s contract; healing a part keeps the player and their parts.
            unsafe {
                let Some(amount) = medicine::healed(&self.kit, read(influence.amount()), seconds) else {
                    continue;
                };
                let amount = medical::medicine_heal(self.thread, self.holder, self.kept.0, left, seconds, amount);
                let part = protectors::part(self.holder, influence.name());
                let before = read(part.health());
                raw::engine_increase_health(Some(part), time.0, amount);
                healed.write(read(part.health()) - before + read(healed));
            }
        }
    }

    fn tick(&self, passed: u32, time: GameTime) {
        // SAFETY: `of`'s contract.
        if unsafe { read(self.holder.alive()) } == 0 {
            return self.stop(time);
        }
        let mut course = self.course();
        let passed = course.wait(passed);
        self.kept.set_course(course);
        let Some(passed) = passed else { return };
        if course.activity == self.activity() {
            self.begin(time);
        }
        let worked = course.work(passed);
        self.kept.set_course(course);
        self.heal(worked, course.activity, time);
        if course.activity == 0 {
            self.stop(time);
        }
    }
}

/// It comes into a world.
pub fn come(ctx: &mut Context<'_>) {
    use site::medkit_world as at;
    // SAFETY: at register_in_game_world's start ECX is a medkit and the world on the stack.
    unsafe {
        let Kept(medkit) = Kept::of(at::medkit(ctx));
        let world = at::arguments(ctx).and_then(|told| told.world()).expect("medkit: which world");
        medkit.item().set_world(Some(world));
        ticks::come(world, medkit.tick_node());
    }
}

/// The key it is on: a press uses one.
pub fn press(ctx: &mut Context<'_>) {
    use site::medkit_press as at;
    // SAFETY: at action's start ECX is a medkit and the rest on the stack.
    unsafe {
        let kept = Kept::of(at::medkit(ctx));
        let told = at::arguments(ctx).expect("medkit: action's arguments");
        if read(told.pressed()) == 0 || kept.in_use() {
            return;
        }
        let item = kept.0.item();
        let count = item.count();
        let stock = match read(item.entry().expect("medkit: its entry").stack()) {
            0 => Stock::One,
            _ => Stock::Stack(read(count)),
        };
        if !stock.any() {
            return;
        }
        Medicine::of(kept.0, ctx.thread()).start(GameTime(read(told.time())));
        if read(count) != stock.used() {
            count.write(stock.used());
            if let Some(inventory) = item.inventory() {
                inventory.weight_dirty().write(1);
            }
        }
    }
}

/// A tick of one in use.
pub fn tick(ctx: &mut Context<'_>) {
    use site::medkit_tick as at;
    // SAFETY: at tick's start ECX is a medkit and the rest on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("medkit: tick's arguments");
        Medicine::of(Kept::of(at::medkit(ctx)).0, ctx.thread()).tick(read(told.elapsed()), GameTime(read(told.time())));
    }
}

/// A hit on a part of the body that it protects.
pub fn protect(ctx: &mut Context<'_>) {
    use site::medkit_protect as at;
    // SAFETY: at reduce_damage's start ECX is a medkit and the hit and its damage on the stack; the parts' names are texts.
    unsafe {
        let kept = Kept::of(at::medkit(ctx));
        let told = at::arguments(ctx).expect("medkit: reduce_damage's arguments");
        let hit = told.hit().expect("medkit: which hit");
        if !medical::protects(kept.0, kept.course()) {
            return;
        }
        let of_this_hit = |one: &raw::MedicalProtection| {
            read(one.hit_kind()) == read(hit.kind()) && medical::name_equal(one.name(), hit.name())
        };
        if let Some(protection) = kept.protections().find(of_this_hit) {
            let damage = told.damage();
            damage.write(protection::left(read(damage), read(protection.threshold()), || {
                medicine::let_through(&Medicine::of(kept.0, ctx.thread()).kit, read(protection.coefficient()))
            }));
        }
    }
}

/// Saves it, by the game's writers, which name each value for the dump of a world that is not the others'.
pub fn save(ctx: &mut Context<'_>) {
    use site::medkit_save as at;
    // SAFETY: at serialize's start ECX is a medkit and the rest on the stack. A writer copies its value before it returns;
    // the names are terminated statics.
    unsafe {
        let kept @ Kept(medkit) = Kept::of(at::medkit(ctx));
        let told = at::arguments(ctx).expect("medkit: serialize's arguments");
        let writer = told.writer();
        raw::engine_item_serialize(Some(medkit.item()), writer, read(told.context()));
        let (file, function) = (c"medkit.rs".as_ptr().cast(), c"medkit::save".as_ptr().cast());
        raw::engine_write_bool(medkit.active().cast(), writer, file, 0, function, c"m_active".as_ptr().cast());
        if !kept.in_use() {
            return;
        }
        for (name, value) in [(c"m_activity_time_ms", medkit.remaining()), (c"m_delay_ms", medkit.delay_remaining())] {
            raw::engine_write_u32(value.cast(), writer, file, 0, function, name.as_ptr().cast());
        }
        for (_, healed) in kept.influences() {
            let name = c"m_applied_influence[i]".as_ptr().cast();
            raw::engine_write_f32(healed.cast(), writer, file, 0, function, name);
        }
    }
}

/// Loads it. The lists of the kit and of the parts of the body were made empty before; the world's ticks were not.
pub fn load(ctx: &mut Context<'_>) {
    use site::medkit_load as at;
    // SAFETY: at deserialize's start ECX is a medkit and the rest on the stack. The item's own part comes first: it says whose
    // it is.
    unsafe {
        let kept @ Kept(medkit) = Kept::of(at::medkit(ctx));
        let told = at::arguments(ctx).expect("medkit: deserialize's arguments");
        raw::engine_item_deserialize(Some(medkit.item()), told.reader(), read(told.context()), read(told.third()));
        let reader = RuleReader::from_raw(ctx.thread(), told.reader());
        let saved = reader.parse(|from| match from.u8()? {
            0 => Some(None),
            _ => Some(Some(Course { activity: from.u32()?, delay: from.u32()? })),
        });
        let in_use = saved.expect("medkit: a world that ends in a medicine");
        let was_in_use = kept.in_use();
        medkit.active().write(u8::from(in_use.is_some()));
        if let Some(course) = in_use {
            kept.set_course(course);
            let medicine = Medicine::of(medkit, ctx.thread());
            if course.begun(medicine.activity()) {
                medicine.works();
            }
            for (_, healed) in kept.influences() {
                healed.write(reader.parse(|from| from.f32()).expect("medkit: a world that ends in a medicine"));
            }
            medicine.protect();
        }
        match (was_in_use, in_use.is_some()) {
            (false, true) => kept.wake(),
            (true, false) => kept.rest(),
            (true, true) | (false, false) => {}
        }
    }
}
