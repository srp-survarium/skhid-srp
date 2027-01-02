//! The rules of the batteries in the game's memory, for patch 508 (batteries): the one whose batteries all lie on the map
//! from the start, and the one whose batteries appear during the match. All on the match's own thread. Patch 270's rule
//! (catch_battery) is one of the first class, and comes here for what it does not do itself.
//!
//! Every field is fields_026g.tsv's, every function engine_026g.tsv's.

use engine_math::GameTime;
use game_core::batteries::{self as rule, AREAS, Appearing, Pace, Stored};
use game_core::order::{Random, shuffle};
use game_core::statistics::{Place, Team};
use game_core::tickets::Side;
use game_core::time_limit::Phase;

use super::artefact_hunt::RuleReader;
use super::battery_container::Container;
use super::hook::Thread;
use super::respawn::{List, NO_TIME, player_of};
use super::saving::Saving;
use super::ticks::{self, TickList};
use super::usables::Usable;
use super::world::{floats, read, write_floats};
use super::{Context, Reg};
use crate::raw::{self, site};

/// The spawners a map may have.
const MOST_SPAWNERS: usize = 512;
type Spawners = List<raw::BatterySpawner, MOST_SPAWNERS>;

/// How many batteries the hud has room for.
const MOST_SHOWN: usize = 10;

/// What both rules have.
#[derive(Clone, Copy)]
pub(super) struct Batteries(raw::GatherVictoryItemsRuleCore);

impl Batteries {
    /// # Safety
    /// `rule` is live, on the match's thread.
    pub(super) unsafe fn of(rule: Option<raw::GatherVictoryItemsRuleCore>) -> Batteries {
        Batteries(rule.expect("batteries: whose rule"))
    }

    fn core(self) -> raw::CoreWorld {
        // SAFETY: `of`'s contract; the core is the rule's from the match's start on.
        unsafe { self.0.core() }.expect("batteries: its world")
    }

    /// The places of its batteries in its list, in the order a world has them.
    fn slots(self) -> impl Iterator<Item = raw::InventorySlot> {
        // SAFETY: `of`'s contract; the list ends where the rule says.
        unsafe {
            let first = self.0.items_begin();
            let count = self.0.items_end().zip(first).and_then(|(end, first)| end.index_from(first)).unwrap_or(0);
            (0..count).filter_map(move |index| Some(first?.at(index)))
        }
    }

    pub(super) fn all(self) -> impl Iterator<Item = raw::VictoryItemCore> {
        // SAFETY: as `slots`; every item of the rule is a battery.
        self.slots().map(|slot| unsafe { slot.item().expect("batteries: a battery").battery() })
    }

    /// The teams' containers.
    pub(super) fn containers(self) -> impl Iterator<Item = raw::VictoryItemsContainerCore> {
        // SAFETY: `of`'s contract; the list ends where the rule says.
        unsafe {
            let first = self.0.containers_begin();
            let count = self.0.containers_end().zip(first).and_then(|(end, first)| end.index_from(first)).unwrap_or(0);
            (0..count).filter_map(move |index| first?.at(index).container())
        }
    }

    /// Where a team's container is.
    pub(super) fn container_of(self, side: Side) -> [f32; 3] {
        // SAFETY: `of`'s contract; a live container.
        unsafe {
            let its = self.containers().find(|container| read(container.team()) == side as u32);
            container_at(its.expect("batteries: a team's container"))
        }
    }

    fn stored(self) -> Stored {
        // SAFETY: `of`'s contract; the rule has a count of each team.
        unsafe { Stored([read(self.0.stored()), read(self.0.stored().add(1))]) }
    }

    fn keep_stored(self, stored: Stored) {
        // SAFETY: as `stored`.
        unsafe {
            self.0.stored().write(stored.0[0]);
            self.0.stored().add(1).write(stored.0[1]);
        }
    }

    /// Where the battery that is the `index`th of its list goes.
    fn chosen(self, index: usize) -> *const f32 {
        // SAFETY: `of`'s contract; a spawner was chosen for every battery.
        unsafe {
            let first = self.0.chosen().begin().expect("batteries: the spawners chosen");
            first.at(index).spawner().expect("batteries: a battery's spawner").transform().cast_const()
        }
    }

    /// The batteries and their containers join the match: each battery is an object of it, and is asked at its steps in the
    /// order they joined.
    fn join(self, core: Option<raw::CoreWorld>) {
        // SAFETY: `of`'s contract; the live core's list of objects, which has room for them. A rule without batteries only
        // keeps what it is given, as in the original (0x313F5D, 0x313F6D).
        unsafe {
            self.0.set_core(core);
            for slot in self.slots() {
                let core = core.expect("batteries: its world");
                let objects = core.objects();
                raw::engine_objects_push(Some(objects), Some(slot));
                let count = objects.end().zip(objects.begin()).and_then(|(end, first)| end.index_from(first)).unwrap_or(0);
                let battery = slot.item().expect("batteries: a battery").battery();
                battery.set_core(Some(core));
                battery.id().write((count as u8).wrapping_sub(1));
                battery.order().write(ticks::next_order(core));
            }
        }
    }

    /// What the hud shows of them.
    fn show(self, state: raw::MatchHudState) {
        let stored = self.stored();
        // SAFETY: `of`'s contract; the hud's state has room for two containers and [`MOST_SHOWN`] batteries.
        unsafe {
            state.team_zero_points().write(u16::from(stored.0[0]));
            state.team_one_points().write(u16::from(stored.0[1]));
            for container in self.containers() {
                let shown = match read(container.team()) {
                    0 => state.container_0(),
                    1 => state.container_1(),
                    _ => continue,
                };
                write_floats(shown, container_at(container));
            }
            // A battery is shown to each team by a bit: the first's, and the others'.
            let first_team = match read(state.place()) {
                u8::MAX => true,
                place => {
                    let place = Place::new(place).expect("batteries: whose hud");
                    read(player_of(self.core(), place).profile().expect("batteries: a player's profile").team()) == 0
                }
            };
            let mine = if first_team { 1 } else { 2 };
            let mut count = 0;
            for battery in self.all().filter(|battery| read(battery.shown_to()) & mine != 0 && battery.machine_current().is_none()) {
                assert!(count < MOST_SHOWN, "batteries: the hud's room");
                write_floats(state.batteries().add(3 * count), battery_at(battery));
                count += 1;
            }
            state.batteries_count().write(count as u8);
            state.areas_count().write(0);
        }
    }

    /// Of the first `count` batteries, those nobody carries, a bit each.
    fn lying(self, count: usize) -> u16 {
        // SAFETY: `of`'s contract.
        let lies = |battery: &raw::VictoryItemCore| unsafe { battery.user() }.is_none();
        self.all().take(count).enumerate().filter(|(_, battery)| lies(battery)).fold(0, |mask,
                                                                                     (index, _)| mask | bit(index) as u16)
    }

    /// Saves which of the first `count` batteries lie somewhere, those, and the containers. Who carries a battery saves it.
    ///
    /// # Safety
    /// `native` is a world's live writer, which `out` writes to.
    unsafe fn save_batteries(self, out: &Saving<'_>, native: Option<raw::BufferWriter>, count: usize, thread: &Thread) {
        out.u16(c"items_mask", self.lying(count));
        // SAFETY: the caller's; live batteries and containers of the rule.
        unsafe {
            for battery in self.all().take(count).filter(|battery| battery.user().is_none()) {
                raw::engine_battery_serialize(Some(battery), native, None);
            }
            for container in self.containers() {
                Container::of(container).save(native, thread);
            }
        }
    }

    /// # Safety
    /// `native` is a world's live reader, at what [`Self::save_batteries`] saved after the mask.
    unsafe fn load_batteries(self, native: Option<raw::BufferReader>, count: usize, lying: u16, told: (u32, &Thread)) {
        let (context, thread) = told;
        // SAFETY: the caller's; live batteries and containers of the rule.
        unsafe {
            for (_, battery) in self.all().take(count).enumerate().filter(|&(index, _)| u32::from(lying) & bit(index) != 0) {
                raw::engine_battery_deserialize(Some(battery), native, None, context);
            }
            for container in self.containers() {
                Container::of(container).load(native, thread);
            }
        }
    }

    fn save_head(self, out: &Saving<'_>) {
        let stored = self.stored();
        // SAFETY: `of`'s contract.
        out.u32(c"m_spawner_random.seed( )", unsafe { read(self.0.random()) });
        out.u8(c"m_team_points[0]", stored.0[0]);
        out.u8(c"m_team_points[1]", stored.0[1]);
    }
}

fn bit(index: usize) -> u32 {
    1_u32.wrapping_shl(index as u32)
}

fn position(transform: &[f32; 16]) -> [f32; 3] {
    [transform[12], transform[13], transform[14]]
}

/// Where a battery is.
///
/// # Safety
/// It is live.
pub(super) unsafe fn battery_at(battery: raw::VictoryItemCore) -> [f32; 3] {
    let mut transform = [0.0; 16];
    // SAFETY: the caller's.
    unsafe { raw::engine_battery_transform(Some(battery), transform.as_mut_ptr()) };
    position(&transform)
}

/// Where a container is.
///
/// # Safety
/// It is live.
unsafe fn container_at(container: raw::VictoryItemsContainerCore) -> [f32; 3] {
    // SAFETY: the caller's.
    position(&unsafe { Usable::of(container.usable()) }.place())
}

/// The spawners of a list of the rule's.
///
/// # Safety
/// The list and its spawners are live.
unsafe fn spawners(list: raw::BatterySpawnerVector, spawners: &mut Spawners) {
    // SAFETY: the caller's.
    unsafe {
        let first = list.begin();
        let count = list.end().zip(first).and_then(|(end, first)| end.index_from(first)).unwrap_or(0);
        for slot in (0..count).filter_map(|index| Some(first?.at(index))) {
            spawners.add(slot.spawner().expect("batteries: a spawner"));
        }
    }
}

/// Puts them in a list of as many, which ends after the first `count` of them.
///
/// # Safety
/// The list is live, and has room for them.
unsafe fn keep(list: raw::BatterySpawnerVector, spawners: &Spawners, count: usize) {
    // SAFETY: the caller's.
    unsafe {
        let Some(first) = list.begin() else { return };
        for (index, spawner) in spawners.iter().enumerate() {
            first.at(index).set_spawner(Some(spawner));
        }
        list.set_end(Some(first.at(count)));
    }
}

/// A battery was put into a team's container or taken out of it. That counts after the match's end too: the end is in no
/// world, and a match played again from before the last battery was put in would leave it out.
pub fn event(ctx: &mut Context<'_>) {
    use site::gather_rule_event as at;
    /// What the rules are told when a container has another battery.
    const MOVED: u32 = 2;
    // SAFETY: at on_event's start ECX is the rule, and its three arguments are on the stack.
    unsafe {
        let batteries = Batteries::of(at::rule(ctx));
        let told = at::arguments(ctx).expect("batteries: on_event's arguments");
        if read(told.event()) != MOVED {
            return;
        }
        let moved = told.moved().expect("batteries: whose container");
        let side = Side::of(Team(read(moved.team()))).expect("batteries: a team");
        let mut stored = batteries.stored();
        if read(moved.taken_out()) == 0 { stored.put_in(side) } else { stored.take_out(side) }
        batteries.keep_stored(stored);
        if let Some(statistics) = batteries.core().statistics().map(|handler| handler.shared()) {
            for (team, stored) in stored.0.into_iter().enumerate() {
                statistics.team_points().add(team).write(u16::from(stored));
            }
            statistics.winner().write(stored.leader() as u32);
        }
        let end = stored.end(batteries.slots().count(), GameTime(read(told.time())));
        batteries.0.end().write(end.map_or(NO_TIME, |end| end.0));
    }
}

/// Chooses the spawners of a match whose batteries all lie on the map from its start.
pub fn choose_first(ctx: &mut Context<'_>) {
    use site::gather_rule_choose as at;
    // SAFETY: at select_spawners' start ECX is the rule, and how many it is to choose is on the stack; the copy gives the
    // list of the chosen room for all of them.
    unsafe {
        let batteries = Batteries::of(at::rule(ctx)).0;
        let count = read(at::arguments(ctx).expect("batteries: how many").count()) as usize;
        let chosen = batteries.chosen();
        raw::engine_spawners_copy(Some(chosen), Some(batteries.spawners()));
        // filled where it stands: a list of 512 places handed back by value is copied, which cost more than the choice
        let mut all = Spawners::new();
        spawners(chosen, &mut all);
        let mut random = Random(read(batteries.random()));
        let priority = |spawner: &Option<raw::BatterySpawner>| spawner.map_or(0, |spawner| read(spawner.priority()));
        let left = rule::choose_first(all.filled_mut(), count, priority, &mut random);
        keep(chosen, &all, left);
        batteries.random().write(random.0);
    }
}

pub fn save(ctx: &mut Context<'_>) {
    use site::gather_rule_save as at;
    // SAFETY: at serialize's start ECX is the rule, and the writer is on the stack.
    unsafe {
        let batteries = Batteries::of(at::rule(ctx));
        let native = at::arguments(ctx).and_then(|told| told.writer());
        let out = Saving::of(native, c"batteries", ctx.thread());
        batteries.save_head(&out);
        batteries.save_batteries(&out, native, usize::MAX, ctx.thread());
    }
}

pub fn load(ctx: &mut Context<'_>) {
    use site::gather_rule_load as at;
    // SAFETY: at deserialize's start ECX is the rule, and the reader and a word for each battery are on the stack.
    unsafe {
        let batteries = Batteries::of(at::rule(ctx));
        let told = at::arguments(ctx).expect("batteries: a world's reader");
        let native = told.reader();
        let (random, stored, lying) = RuleReader::from_raw(ctx.thread(), native)
            .parse(|from| Some((from.u32()?, [from.u8()?, from.u8()?], from.u16()?)))
            .expect("batteries: a world with them");
        batteries.0.random().write(random);
        batteries.keep_stored(Stored(stored));
        batteries.load_batteries(native, usize::MAX, lying, (read(told.context()), ctx.thread()));
    }
}

/// The match takes the rule in.
pub fn set_core(ctx: &mut Context<'_>) {
    use site::gather_rule_set_core as at;
    // SAFETY: at set_game_world_core's start, which comes once, ECX is the rule, and the core is on the stack.
    unsafe {
        let core = at::arguments(ctx).and_then(|told| told.core());
        Batteries::of(at::rule(ctx)).join(core);
    }
}

pub fn register_animations(ctx: &mut Context<'_>) {
    use site::gather_rule_animations as at;
    // SAFETY: at the method's start ECX is the rule, and who the batteries tell of their animations is on the stack.
    unsafe {
        let registry = at::arguments(ctx).expect("batteries: the animations").registry();
        for battery in Batteries::of(at::rule(ctx)).all() {
            raw::engine_battery_register_animations(Some(battery), registry.cast());
        }
    }
}

/// The batteries lie where they were chosen to, and the containers can be used.
pub fn match_ready(ctx: &mut Context<'_>) {
    // SAFETY: at on_match_ready's start ECX is the rule; live batteries and containers, and the world a container is in.
    unsafe {
        let batteries = Batteries::of(site::gather_rule_ready::rule(ctx));
        for (index, battery) in batteries.all().enumerate() {
            raw::engine_battery_insert(Some(battery), batteries.chosen(index));
        }
        for container in batteries.containers() {
            Usable::of(container.usable()).enter(container.physics().expect("batteries: a physics world"));
        }
    }
}

/// The batteries and the containers leave the world.
pub fn remove(ctx: &mut Context<'_>) {
    // SAFETY: at the method's start ECX is the rule; live batteries and containers.
    unsafe {
        let batteries = Batteries::of(site::gather_rule_remove::rule(ctx));
        batteries.all().for_each(|battery| raw::engine_battery_remove(Some(battery)));
        batteries.containers().for_each(|container| Usable::of(container.usable()).leave());
    }
}

pub fn hud(ctx: &mut Context<'_>) {
    use site::gather_rule_hud as at;
    // SAFETY: at fill_match_hud_state's start ECX is the rule, and the hud's state is on the stack.
    unsafe { Batteries::of(at::rule(ctx)).show(at::arguments(ctx).and_then(|told| told.state()).expect("batteries: the hud's state")) };
}

pub fn is_over(ctx: &mut Context<'_>) {
    use site::gather_rule_is_over as at;
    // SAFETY: at rule_completed's start ECX is the rule, and the time is on the stack.
    let over = unsafe {
        let end = read(Batteries::of(at::rule(ctx)).0.end());
        end != NO_TIME && end <= read(at::arguments(ctx).expect("batteries: the time").time())
    };
    ctx.set_reg(Reg::Eax, u32::from(over));
}

/// The rule whose batteries appear during the match.
#[derive(Clone, Copy)]
struct Timed(raw::MatchTimeViSpawnRuleCore);

impl Timed {
    /// # Safety
    /// `rule` is live, on the match's thread.
    unsafe fn of(rule: Option<raw::MatchTimeViSpawnRuleCore>) -> Timed {
        Timed(rule.expect("batteries: whose rule"))
    }

    fn batteries(self) -> Batteries {
        // SAFETY: `of`'s contract; the class is the other's.
        Batteries(unsafe { self.0.batteries() })
    }

    fn pace(self) -> Pace {
        // SAFETY: `of`'s contract.
        unsafe { Pace { every: read(self.0.every()), variation: read(self.0.variation()) } }
    }

    fn appearing(self) -> Appearing {
        // SAFETY: `of`'s contract.
        unsafe {
            Appearing {
                started: (read(self.0.started()) != 0).then(|| GameTime(read(self.0.started_at()))),
                next: GameTime(read(self.0.next())),
                out: read(self.0.out()),
            }
        }
    }

    fn keep(self, appearing: Appearing) {
        // SAFETY: as `appearing`.
        unsafe {
            if let Some(started) = appearing.started {
                self.0.started_at().write(started.0);
                self.0.started().write(1);
            }
            self.0.next().write(appearing.next.0);
            self.0.out().write(appearing.out);
        }
    }

    fn step(self, now: GameTime) {
        let (batteries, pace, mut appearing) = (self.batteries(), self.pace(), self.appearing());
        // SAFETY: `of`'s contract; the live core.
        if appearing.started.is_none() {
            if unsafe { read(batteries.core().time_state()) } == Phase::Playing as u32 {
                appearing.start(pace, now);
                self.keep(appearing);
            }
            return;
        }
        // SAFETY: `of`'s contract.
        let state = unsafe { batteries.0.random() };
        // SAFETY: as above.
        let mut random = Random(unsafe { read(state) });
        let index = appearing.out as usize;
        let is_due = appearing.is_due(batteries.slots().count() as u32, pace, now, &mut random);
        self.keep(appearing);
        // SAFETY: `of`'s contract; a live battery of the rule.
        unsafe {
            state.write(random.0);
            if !is_due {
                return;
            }
            let battery = batteries.all().nth(index).expect("batteries: the next one");
            if read(battery.inserted()) != 0 {
                raw::engine_battery_remove(Some(battery));
            }
            raw::engine_battery_insert(Some(battery), batteries.chosen(index));
            // Before it counts: the client says so to the player.
            raw::engine_battery_appeared(Some(self.0));
        }
        let mut appearing = self.appearing();
        appearing.appeared(self.pace());
        self.keep(appearing);
    }
}

pub fn timed_tick(ctx: &mut Context<'_>) {
    use site::vi_spawn_rule_tick as at;
    // SAFETY: at the tick's start ECX is the rule, and the step's time is on the stack.
    unsafe { Timed::of(at::rule(ctx)).step(GameTime(read(at::arguments(ctx).expect("batteries: the step").time()))) };
}

pub fn timed_save(ctx: &mut Context<'_>) {
    use site::vi_spawn_rule_save as at;
    // SAFETY: at serialize's start ECX is the rule, and the writer is on the stack.
    unsafe {
        let rule = Timed::of(at::rule(ctx));
        let native = at::arguments(ctx).and_then(|told| told.writer());
        let out = Saving::of(native, c"batteries", ctx.thread());
        rule.batteries().save_head(&out);
        out.u32(c"m_available_victory_items_count", read(rule.0.out()));
        rule.batteries().save_batteries(&out, native, read(rule.0.out()) as usize, ctx.thread());
        out.u32(c"m_match_start_time_ms", read(rule.0.started_at()));
        out.u32(c"m_next_spawn_time_ms", read(rule.0.next()));
        out.u32(c"m_victory_items_spawn_time_ms", read(rule.0.every()));
        out.u32(c"m_victory_items_spawn_variation_ms", read(rule.0.variation()));
        out.bool(c"m_match_started", read(rule.0.started()) != 0);
    }
}

pub fn timed_load(ctx: &mut Context<'_>) {
    use site::vi_spawn_rule_load as at;
    // SAFETY: at deserialize's start ECX is the rule, and the reader and a word for each battery are on the stack.
    unsafe {
        let rule = Timed::of(at::rule(ctx));
        let told = at::arguments(ctx).expect("batteries: a world's reader");
        let native = told.reader();
        let reader = RuleReader::from_raw(ctx.thread(), native);
        let (random, stored, out, lying) = reader
            .parse(|from| Some((from.u32()?, [from.u8()?, from.u8()?], from.u32()?, from.u16()?)))
            .expect("batteries: a world with them");
        let batteries = rule.batteries();
        batteries.0.random().write(random);
        batteries.keep_stored(Stored(stored));
        rule.0.out().write(out);
        batteries.load_batteries(native, out as usize, lying, (read(told.context()), ctx.thread()));
        let (started_at, next, every, variation, started) = reader
            .parse(|from| Some((from.u32()?, from.u32()?, from.u32()?, from.u32()?, from.u8()?)))
            .expect("batteries: a world with their times");
        rule.0.started_at().write(started_at);
        rule.0.next().write(next);
        rule.0.every().write(every);
        rule.0.variation().write(variation);
        rule.0.started().write(u8::from(started != 0));
    }
}

/// The match takes the rule in: it is asked at every step.
pub fn timed_set_core(ctx: &mut Context<'_>) {
    use site::vi_spawn_rule_set_core as at;
    // SAFETY: at set_game_world_core's start, which comes once, ECX is the rule, and the core is on the stack.
    unsafe {
        let rule = Timed::of(at::rule(ctx));
        let core = at::arguments(ctx).and_then(|told| told.core()).expect("batteries: its world");
        rule.batteries().join(Some(core));
        ticks::come_to(core, rule.0.tick(), TickList::Players);
    }
}

/// Chooses the spawners of a match whose batteries appear one after the other.
pub fn choose_balanced(ctx: &mut Context<'_>) {
    use site::vi_spawn_rule_choose as at;
    // SAFETY: at select_spawners' start ECX is the rule, and how many it is to choose is on the stack; the list of the chosen
    // gets room for as many.
    unsafe {
        let timed = Timed::of(at::rule(ctx));
        let batteries = timed.batteries().0;
        let count = read(at::arguments(ctx).expect("batteries: how many").count()) as usize;
        let (list, chosen) = (batteries.spawners(), batteries.chosen());
        let mut all = Spawners::new();
        spawners(list, &mut all);
        raw::engine_spawners_resize(Some(chosen), count as u32, &mut None);
        let mut random = Random(read(batteries.random()));
        shuffle(all.filled_mut(), &mut random);
        keep(list, &all, all.count);
        batteries.random().write(random.0);

        let used: [bool; AREAS] = core::array::from_fn(|area| read(timed.0.areas().add(area)) != 0);
        let first = chosen.begin();
        let mut taken = 0;
        rule::choose_balanced(
            all.filled(),
            count,
            &used,
            |spawner| spawner.map_or(0, |spawner| read(spawner.area()) as usize),
            |spawner| spawner.is_some_and(|spawner| read(spawner.taken()) == 0),
            |spawner| {
                first.expect("batteries: the chosen spawners").at(taken).set_spawner(spawner);
                spawner.expect("batteries: a spawner").taken().write(1);
                taken += 1;
            },
        )
        .expect("batteries: as many spawners as batteries");
    }
}

/// The hud shows the areas in use too.
pub fn timed_hud(ctx: &mut Context<'_>) {
    use site::vi_spawn_rule_hud as at;
    // SAFETY: at fill_match_hud_state's start ECX is the rule, and the hud's state, which has room for every area, is on the
    // stack.
    unsafe {
        let rule = Timed::of(at::rule(ctx));
        let state = at::arguments(ctx).and_then(|told| told.state()).expect("batteries: the hud's state");
        rule.batteries().show(state);
        let count = read(rule.0.positions_count());
        assert!(usize::from(count) <= AREAS, "batteries: the areas in use");
        for area in 0..usize::from(count) {
            write_floats(state.areas().add(3 * area), floats::<3>(rule.0.positions().add(3 * area)));
        }
        state.areas_count().write(count);
    }
}
