//! The respawn rule in the game's memory, for patch 506 (respawn_rule): when each place comes back, the points its teams
//! have, and the spawn of a place in its next kit. All on the match's own thread. The modes that spawn otherwise are asked
//! where the rule comes to what is theirs: a free-for-all (patch 142; docs/notes/ffa.md) has a side for each player, and
//! chooses for them from the points that are nobody's ([`RespawnSelect`]).
//!
//! Every field is fields_026g.tsv's, every function engine_026g.tsv's.


use core::mem::MaybeUninit;

use engine_math::{GameTime, Vec3};
use game_core::order::Random;
use game_core::respawn::{self as rule, Body, gun_seed};
use game_core::statistics::{Place, Team};

use super::artefact_hunt::{HuntWorld, RespawnTick, RuleReader};
use super::context::Context;
use super::hook::Thread;
use super::inventory::SLOTS;
use super::saving;
use super::sensors::{Sensor, Thing, Watcher};
use super::ticks::{self, TickList};
use super::world::{Places, floats, read};
use super::{courier, freeze, medical};
use crate::raw::{self, site};
use crate::{artefact_courier, artefact_hunt, free_for_all, freeze_tag, range_desk, spawn_clearance};

/// A player's side, from their profile's team: one of a match's two teams, or a side of their own (any other value: srp's
/// free-for-all teams).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Team(TwoTeams),
    Own(u32),
}

/// One of the two teams the game's team code knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TwoTeams {
    Zero,
    One,
}

impl Side {
    pub fn of(team: u32) -> Side {
        match team {
            0 => Side::Team(TwoTeams::Zero),
            1 => Side::Team(TwoTeams::One),
            own => Side::Own(own),
        }
    }

    /// The team value the game keeps.
    fn team(self) -> u32 {
        match self {
            Side::Team(TwoTeams::Zero) => 0,
            Side::Team(TwoTeams::One) => 1,
            Side::Own(team) => team,
        }
    }
}

/// The match's respawn rule, by its vtable; none in a match without one.
///
/// # Safety
/// `core` is the live world core of a hook.
unsafe fn respawn_rule(core: raw::CoreWorld) -> Option<raw::MatchRule> {
    // SAFETY: the core's rule vector and its rules live with the core.
    unsafe {
        let begin = core.rules_begin()?;
        let count = core.rules_end()?.index_from(begin)?;
        (0..count).filter_map(|n| begin.at(n).rule()).find(|rule| {
            let table = read(rule.vtable());
            table == raw::image::RESPAWN_RULE_VTABLE || table == raw::image::RESPAWN_CLIENT_RULE_VTABLE
        })
    }
}

/// The place's next spawn time (the respawn rule's, u32::MAX for none), none in a match without
/// a respawn rule.
///
/// # Safety
/// `core` is the live world core of a hook.
pub(super) unsafe fn respawn_time(core: raw::CoreWorld, place: u8) -> Option<u32> {
    // SAFETY: the caller's core; the respawn rule's array of a u32 a place (20).
    unsafe {
        let rule = respawn_rule(core)?;
        (place < 20).then(|| read(rule.respawn_times().add(usize::from(place))))
    }
}

/// Where a player of `side` can spawn: his team's group of points, or the team-2 group for a side
/// of his own ([`RespawnSelect`]); none in a match without a respawn rule.
///
/// # Safety
/// `core` is the live world core of a hook, alive while the points are read.
pub(super) unsafe fn points_of(core: raw::CoreWorld, side: Side) -> impl Iterator<Item = [f32; 3]> {
    // SAFETY: the caller's core; the respawn rule's three groups, each an inline array of its count.
    let group = unsafe {
        respawn_rule(core).and_then(|rule| {
            let (first, count) = match side {
                Side::Team(TwoTeams::Zero) => (rule.team_0_points(), rule.respawn0()),
                Side::Team(TwoTeams::One) => (rule.team_1_points(), rule.respawn1()),
                Side::Own(_) => (rule.team_2_points(), rule.respawn2()),
            };
            Some((first?, read(count) as usize))
        })
    };
    group.into_iter().flat_map(|(first, count)| {
        // SAFETY: a point of the group, alive with the rule.
        (0..count).map(move |i| unsafe { floats::<3>(first.at(i).position()) })
    })
}

/// The game's number for no time: the place is not to come back.
pub(super) const NO_TIME: u32 = u32::MAX;

/// Up to `N` things, in order. Its room is on the stack of who makes it and is not written before a thing is put in it:
/// the lists of a map's points and spawners have room for 512, and making one with every place empty cost more than the
/// choice it was made for (4,100 of a choice's 4,500 instructions).
pub(super) struct List<T, const N: usize> {
    items: [MaybeUninit<Option<T>>; N],
    pub(super) count: usize,
}

impl<T: Copy, const N: usize> List<T, N> {
    /// An empty one, where it is made: as a constant its room, written or not, was copied into each new list.
    #[inline(always)]
    pub(super) fn new() -> Self {
        // SAFETY: an array of places that need no value has none to be given.
        Self { items: unsafe { MaybeUninit::<[MaybeUninit<Option<T>>; N]>::uninit().assume_init() }, count: 0 }
    }

    pub(super) fn add(&mut self, item: T) {
        self.items.get_mut(self.count).expect("a list of the match: too many").write(Some(item));
        self.count += 1;
    }

    /// Those that were put in.
    pub(super) fn filled(&self) -> &[Option<T>] {
        // SAFETY: the first `count` were written by `add`, and `MaybeUninit<X>` has `X`'s layout.
        unsafe { core::slice::from_raw_parts(self.items.as_ptr().cast(), self.count) }
    }

    pub(super) fn filled_mut(&mut self) -> &mut [Option<T>] {
        // SAFETY: as `filled`; the list is borrowed whole.
        unsafe { core::slice::from_raw_parts_mut(self.items.as_mut_ptr().cast(), self.count) }
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = T> + '_ {
        self.filled().iter().flatten().copied()
    }
}

/// Players of a tick: every place's at most.
type Players = List<raw::Player, { Place::COUNT }>;
/// The points a tick gives them.
type Points = List<raw::RespawnPointCore, { Place::COUNT }>;

/// The points a group may have.
const MOST_POINTS: usize = 512;
/// The points are in three groups.
const GROUPS: usize = 3;
/// The group that is nobody's.
const NOBODYS: usize = 2;

/// Where a player is put into the world.
#[derive(Clone, Copy)]
pub(super) struct At {
    pub position: [f32; 3],
    pub yaw: f32,
    /// How long nothing hurts them there, ms. A number that wraps ends before now: they are not protected, and what
    /// their body kept of the last time goes.
    pub protection: u32,
}

impl At {
    /// # Safety
    /// `point` is a live respawn point.
    unsafe fn of(point: raw::RespawnPointCore) -> At {
        // SAFETY: the caller's.
        unsafe { At { position: floats(point.position()), yaw: read(point.yaw()), protection: read(point.protection_ms()) } }
    }
}

/// # Safety
/// `core` is a live match's, which has the place.
unsafe fn entry_of(core: raw::CoreWorld, place: Place) -> raw::CorePlace {
    // SAFETY: the caller's.
    unsafe { core.places().expect("a match's places").at(place.index()) }
}

/// The player of the kit the place has now.
///
/// # Safety
/// `core` is a live match's, which has the place.
pub(super) unsafe fn player_of(core: raw::CoreWorld, place: Place) -> raw::Player {
    // SAFETY: the caller's; an entry has a player of each kit the place may have.
    unsafe {
        let entry = entry_of(core, place);
        entry.kits().at(usize::from(read(entry.kit()))).player().expect("a place's player")
    }
}

/// The rule, of a match that goes on.
#[derive(Clone, Copy)]
pub(super) struct Rule<'t> {
    raw: raw::PlayerRespawnRuleBase,
    thread: &'t Thread,
}

impl<'t> Rule<'t> {
    /// # Safety
    /// `rule` is live, on the match's thread.
    pub(super) unsafe fn of(rule: Option<raw::PlayerRespawnRuleBase>, thread: &'t Thread) -> Rule<'t> {
        Rule { raw: rule.expect("respawn: whose rule"), thread }
    }

    pub(super) fn thread(self) -> &'t Thread {
        self.thread
    }

    pub(super) fn core(self) -> raw::CoreWorld {
        // SAFETY: `of`'s contract; the core is the rule's from the match's start on.
        unsafe { self.raw.core() }.expect("respawn: a rule's world")
    }

    /// When the place comes back; [`NO_TIME`] when it does not.
    pub(super) fn time(self, place: Place) -> u32 {
        // SAFETY: `of`'s contract; the rule has a time of every place.
        unsafe { read(self.raw.times().add(place.index())) }
    }

    pub(super) fn set_time(self, place: Place, time: u32) {
        // SAFETY: as `time`.
        unsafe { self.raw.times().add(place.index()).write(time) };
    }

    fn entry(self, place: Place) -> raw::CorePlace {
        // SAFETY: `of`'s contract.
        unsafe { entry_of(self.core(), place) }
    }

    fn player(self, place: Place) -> raw::Player {
        // SAFETY: `of`'s contract.
        unsafe { player_of(self.core(), place) }
    }

    /// The points of a group: those of teams 0 and 1, and nobody's.
    fn group(self, group: usize) -> impl Iterator<Item = raw::RespawnPointCore> {
        assert!(group < GROUPS, "respawn: a group of points");
        // SAFETY: `of`'s contract; the rule has the first point and the count of each group.
        let (first, count) = unsafe { (self.raw.points().at(group).point(), read(self.raw.counts().add(group)) as usize) };
        first.into_iter().flat_map(move |first| {
            // SAFETY: the group has so many points, one after the other.
            (0..count).map(move |index| unsafe { first.at(index) })
        })
    }

    /// Every point, in the order a world has them.
    fn points(self) -> impl Iterator<Item = raw::RespawnPointCore> {
        (0..GROUPS).flat_map(move |group| self.group(group))
    }

    /// The points for these of a team who come back now, the first for the first; who has none waits.
    fn select(self, team: u32, due: &Players, living: &Players, step: Step, chosen: &mut Points) {
        if free_for_all::select(self.thread, &mut RespawnSelect { rule: self, due, living, now: step.now, chosen }) {
            return;
        }
        let mut free = List::<_, MOST_POINTS>::new();
        for point in self.group(team as usize) {
            // SAFETY: a live point of the rule, with its two zones, which count who is in them.
            unsafe {
                let (own, others) = (point.ally_zone().expect("respawn: a zone"), point.enemy_zone().expect("respawn: a zone"));
                let count = |raw| Checker { raw, thread: self.thread }.count(step);
                if [own, others].map(count) != [0; 2] {
                    continue;
                }
            }
            let at = place_of(point);
            let taken = living.iter().any(|player| spawn_clearance::within_reach(position(point), feet(player)));
            if !taken && at.is_free(Team(team), bodies(living))
            {
                free.add(point);
            }
        }
        // SAFETY: `of`'s contract.
        let state = unsafe { self.raw.random() };
        // SAFETY: as above.
        let mut random = Random(unsafe { read(state) });
        // SAFETY: a live point of the rule.
        let priority = |point: &Option<raw::RespawnPointCore>| point.map_or(0, |point| unsafe { read(point.priority()) });
        for point in rule::given(free.filled_mut(), due.count, &mut random, priority).iter().flatten().copied() {
            // Who it was for waits a tick, and is then measured against whoever came to the other point.
            let at = position(point);
            if !chosen.iter().any(|other| spawn_clearance::within_reach(at, position(other))) {
                chosen.add(point);
            }
        }
        // SAFETY: as above.
        unsafe { state.write(random.0) };
    }

    /// Whether the place chose another kit than it plays, and plays on: alive and in the world.
    fn switches(self, place: Place) -> bool {
        // SAFETY: `of`'s contract; the match's places end where it says, and an entry has a player of each kit it may have.
        unsafe {
            let core = self.core();
            let (Some(first), Some(end)) = (core.places(), core.places_end()) else { return false };
            if end.index_from(first).is_none_or(|count| place.index() >= count) {
                return false;
            }
            let entry = first.at(place.index());
            let (kit, next) = (read(entry.kit()), read(entry.next_kit()));
            if next == kit || next >= 3 || entry.kits().at(usize::from(next)).player().is_none() {
                return false;
            }
            let player = self.player(place);
            read(player.alive()) != 0 && read(player.inserted()) != 0
        }
    }

    /// The kit the place chose last becomes its next one, which the tick's spawn takes (patch 424, docs/notes/client_patch.md):
    /// the newest choice of its list at or before `now` that names a kit it has. Its own tick reads the same list by the same
    /// rule (apply_profile_input 0x321790), but only after the respawn rule, and not while the place is out of the match: a
    /// world holds the next kit of the places that are in, so a game that loaded the match while a player was away had that
    /// place's lowest kit, and the others the one chosen last. With no such choice the next kit stays. The kit taken, if any.
    fn take_chosen_kit(self, place: Place, now: u32) -> Option<u8> {
        /// A place's kits, and so the values of a kit choice.
        const KITS: usize = 3;
        /// A place's kit choices are fewer than this: its list's nodes come from a pool of 128.
        const MOST_CHOICES: usize = 256;
        // SAFETY: `of`'s contract; the core's places vector, bounded by its end; the place's list, its nodes linked from the
        // newest and live with the core; the place's kit players. The one store is the place's next kit, on the match's thread.
        unsafe {
            let core = self.core();
            let (first, end) = core.places().zip(core.places_end())?;
            if place.index() >= end.index_from(first)? {
                return None;
            }
            let entry = first.at(place.index());
            let mut node = core.kit_choices()?.at(place.index()).newest();
            for _ in 0..MOST_CHOICES {
                let choice = node?;
                let kit = read(choice.value());
                if read(choice.time()) <= now && usize::from(kit) < KITS && entry.kits().at(usize::from(kit)).player().is_some() {
                    entry.next_kit().write(kit);
                    return Some(kit);
                }
                node = choice.older();
            }
            None
        }
    }

    /// Puts the place's next kit where it stands (patch 31), with what is left of its protection. With none left, the time
    /// it ends at wraps to the game's number for none.
    pub(super) fn switch_kit(self, place: Place, now: u32) {
        let player = self.player(place);
        // SAFETY: `of`'s contract; a live player of the match, with their body.
        let at = unsafe {
            let until = read(player.damage_model().expect("respawn: a player's body").invulnerable_until());
            let protection = if until != NO_TIME && until > now { until - now } else { !now };
            At { position: feet(player), yaw: read(player.yaw()), protection }
        };
        // SAFETY: as above.
        unsafe { raw::engine_player_take_out(Some(player), 1) };
        self.spawn(place, &at, now);
    }

    /// Before the start, who chose another kit and has done nothing yet goes on in that one (patch 31).
    fn switch_before_start(self, now: u32) {
        // SAFETY: `of`'s contract.
        let (state, statistics) = unsafe { (read(self.core().time_state()), self.core().statistics()) };
        let (1 | 2, Some(statistics)) = (state, statistics) else { return };
        for place in Place::all().filter(|&place| self.switches(place)) {
            // SAFETY: the statistics of the match that goes on, on its thread.
            if unsafe { super::match_statistics::Kept::told(Some(statistics)) }.is_untouched(place) {
                self.switch_kit(place, now);
            }
        }
    }

    /// Puts the place's next kit into the world.
    pub(super) fn spawn(self, place: Place, at: &At, time: u32) {
        self.set_time(place, NO_TIME);
        let entry = self.entry(place);
        // SAFETY: `of`'s contract; the entry and its players are the match's; what the methods are told they copy.
        unsafe {
            let from = read(self.player(place).kit());
            let (kit, next) = (read(entry.kit()), read(entry.next_kit()));
            let leaving = artefact_courier::leaving(u32::from(place.get()), kit, next);
            entry.kit().write(next);
            let to = read(self.player(place).kit());
            if from != to {
                raw::engine_respawn_kit_changed(Some(self.raw), u32::from(place.get()));
                if let Some(statistics) = self.core().statistics() {
                    raw::engine_statistics_kit_changed(Some(statistics), time, u32::from(place.get()), u32::from(from), u32::from(to));
                }
            }
            let player = self.player(place);
            guns(player).for_each(|(_, gun)| as_new(gun, from != to));
            raw::engine_player_initialize(Some(player), time, at.position.as_ptr(), at.yaw, 0.0);
            if at.protection > 0 {
                let body = player.damage_model().expect("respawn: a player's body");
                body.invulnerable_until().write(time.wrapping_add(at.protection));
                body.invulnerability_fades().write(0);
            }
            let (whose, kit) = (read(player.place()), read(player.kit()));
            guns(player).for_each(|(slot, gun)| gun.random_state().write(gun_seed(whose, kit, slot, time)));
            raw::engine_player_insert(Some(player), 1);
            if let Some(spawned) = courier::Spawned::of(player, place.get(), self.thread) {
                artefact_courier::spawned(leaving, &spawned);
            }
            if freeze_tag::holds_spawned(self.thread) {
                freeze::freeze_spawn_in_play(player);
            }
        }
    }

    fn save_times(self, out: &saving::Saving<'_>) {
        let times = || Place::all().map(|place| (place, self.time(place))).filter(|&(_, time)| time != NO_TIME);
        out.u32(c"players_mask", times().fold(0, |mask, (place, _)| mask | 1 << place.get()));
        times().for_each(|(_, time)| out.u32(c"m_player_respawn_times[i]", time));
    }

    fn load_times(self, from: &RuleReader<'_>) {
        from.parse(|from| {
            let mask = from.u32()?;
            for place in Place::all() {
                self.set_time(place, if mask >> place.get() & 1 != 0 { from.u32()? } else { NO_TIME });
            }
            Some(())
        })
        .expect("respawn: a world with the rule's times");
    }

    /// The counts of its points' zones, in the order they are saved.
    fn zone_counts(self) -> impl Iterator<Item = *mut u8> {
        self.points().flat_map(|point| {
            // SAFETY: a live point of the rule, with its two zones.
            unsafe { [point.ally_zone(), point.enemy_zone()].map(|zone| zone.expect("respawn: a zone").inside()) }
        })
    }
}

/// A step of the match, as its rules are told of it.
#[derive(Clone, Copy)]
pub(super) struct Step {
    pub elapsed: u32,
    pub now: u32,
}

/// Where a player's feet are: the translation of the transform they are simulated in.
fn feet(player: raw::Player) -> [f32; 3] {
    // SAFETY: a player of the tick's, alive for it.
    unsafe { floats(player.feet()) }
}

fn position(point: raw::RespawnPointCore) -> [f32; 3] {
    // SAFETY: a point of the rule's, alive with it.
    unsafe { floats(point.position()) }
}

fn place_of(point: raw::RespawnPointCore) -> rule::Point {
    // SAFETY: as `position`.
    unsafe {
        rule::Point {
            at: Vec3::from_array(position(point)),
            ally_radius: read(point.ally_radius()),
            enemy_radius: read(point.enemy_radius()),
        }
    }
}

fn team_of(player: raw::Player) -> u32 {
    // SAFETY: a player of the match, with their profile.
    unsafe { read(player.profile().expect("respawn: a player's profile").team()) }
}

fn bodies(players: &Players) -> impl Iterator<Item = Body> + '_ {
    players.iter().map(|player| Body { at: Vec3::from_array(feet(player)), team: Team(team_of(player)) })
}

/// The guns in a player's inventory, by their slots.
fn guns(player: raw::Player) -> impl Iterator<Item = (u8, raw::Weapon)> {
    // SAFETY: a live player of the match; an item of a gun's class is in a gun.
    unsafe { player.inventory() }.into_iter().flat_map(|inventory| {
        (0..SLOTS as u8).filter_map(move |slot| unsafe {
            let item = inventory.slots().at(usize::from(slot)).item()?;
            let gun = [raw::image::WEAPON_ITEM_VTABLE, raw::image::WEAPON_CORE_ITEM_VTABLE].contains(&read(item.vtable()));
            gun.then(|| (slot, item.active_object().weapon()))
        })
    })
}

/// A player who comes back: their place and side (the crate `ffa-spawn`'s, which chooses their point).
pub type Due = ffa_spawn::Due<Side>;

/// A point that is nobody's (the crate `ffa-spawn`'s).
pub use ffa_spawn::Point;

/// An index of the points that are nobody's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PointIndex(usize);

impl PointIndex {
    pub fn get(self) -> usize {
        self.0
    }
}

/// The choice of points for the players of a list who come back at a tick.
pub struct RespawnSelect<'a> {
    rule: Rule<'a>,
    due: &'a Players,
    living: &'a Players,
    now: u32,
    chosen: &'a mut Points,
}

impl RespawnSelect<'_> {
    /// The tick's time, ms.
    pub fn time(&self) -> u32 {
        self.now
    }

    /// Who comes back, in the list's order: the first gets the first chosen point.
    pub fn due(&self) -> impl Iterator<Item = Due> + '_ {
        // SAFETY: a player of the tick's, alive for it.
        self.due.iter().map(|player| Due { place: unsafe { read(player.place()) }, side: Side::of(team_of(player)) })
    }

    /// Where each living player stands, in the list's order.
    pub fn living(&self) -> impl Iterator<Item = [f32; 3]> + '_ {
        self.living.iter().map(feet)
    }

    /// The places in the match now.
    pub fn places_in_match(&self) -> Places {
        // SAFETY: the rule's world; a plain value of it.
        Places(unsafe { read(self.rule.core().active_places()) })
    }

    pub fn point_count(&self) -> usize {
        self.rule.group(NOBODYS).count()
    }

    fn native(&self, index: PointIndex) -> Option<raw::RespawnPointCore> {
        self.rule.group(NOBODYS).nth(index.0)
    }

    /// The `index`th of nobody's points (None past them).
    pub fn point(&self, index: usize) -> Option<(PointIndex, Point)> {
        let point = place_of(self.native(PointIndex(index))?);
        Some((PointIndex(index), Point { position: point.at.to_array(), enemy_radius: point.enemy_radius }))
    }

    /// The rule's own test: nobody of `side` nearer than the point's ally radius, and nobody else than its enemy radius.
    pub fn is_clear(&self, index: PointIndex, side: Side) -> bool {
        self.native(index).is_some_and(|point| place_of(point).is_free(Team(side.team()), bodies(self.living)))
    }

    /// The next due player's point.
    pub fn choose(&mut self, index: PointIndex) {
        if let Some(point) = self.native(index) {
            self.chosen.add(point);
        }
    }
}

/// Before a spawn a gun forgets when it was used last, and in another kit than the last its fire mode and what was in it:
/// a game that loaded a world has only the current kits' guns as they were left. A picked gun begins so too.
///
/// # Safety
/// `gun` is a live player's.
pub(super) unsafe fn as_new(gun: raw::Weapon, another_kit: bool) {
    // SAFETY: the caller's; the recoil is four floats.
    unsafe {
        gun.last_tick().write(NO_TIME);
        if another_kit {
            gun.ammo_switch_time().write(NO_TIME);
            gun.ammo_selected().write(0);
            gun.next_ammo().write(0);
            gun.loaded().write(0);
            gun.fire_queue().write(0);
            gun.aimed().write(0);
            gun.state_5ec().write(6);
            gun.chamber().write(0);
            gun.auto_reload().write(0);
            gun.recoil().cast::<[f32; 4]>().write([0.0; 4]);
            gun.state_60c().write(u32::MAX);
        }
    }
}

/// The match takes the rule in: it is asked at every step.
pub fn set_core(ctx: &mut Context<'_>) {
    use site::respawn_rule_set_core as at;
    // SAFETY: at set_game_world_core's start, which comes once, ECX is the rule, and the core is on the stack.
    unsafe {
        let rule = at::rule(ctx).expect("respawn: whose rule");
        let core = at::arguments(ctx).and_then(|told| told.core()).expect("respawn: a rule's world");
        rule.set_core(Some(core));
        ticks::come_to(core, rule.tick(), TickList::Players);
    }
}

/// The event of a death.
const DEATH: u32 = 1;
/// The modifier of how long a player is dead.
const RESPAWN_TIME: u32 = 60;

/// Something happened: who died comes back, unless their team may not.
pub fn event(ctx: &mut Context<'_>) {
    use site::respawn_rule_event as at;
    // SAFETY: at on_event's start ECX is the rule, and its three arguments are on the stack; a death's data are who killed
    // whom.
    unsafe {
        let rule = Rule::of(at::rule(ctx), ctx.thread());
        let told = at::arguments(ctx).expect("respawn: on_event's arguments");
        if read(told.event()) != DEATH {
            return;
        }
        let victim = read(told.data().expect("respawn: who died").victim());
        let place = Place::new(victim).expect("respawn: who died");
        let player = rule.player(place);
        let board = rule.raw.blackboard().expect("respawn: the match's blackboard");
        if read(if team_of(player) == 0 { board.team_1_respawn() } else { board.team_2_respawn() }) == 0 {
            return;
        }
        let modifiers = medical::kit_modifiers(player).expect("respawn: a player's modifiers");
        let of_player = raw::engine_apply_modifier(Some(modifiers), RESPAWN_TIME, read(rule.raw.respawn_time()) as f32, 1.0);
        let died = read(told.time());
        let delay = rule::delay(of_player, read(rule.raw.respawn_scale()));
        let delay = artefact_hunt::death_delay(&HuntWorld::of_core(rule.core(), rule.thread), died).unwrap_or(delay);
        rule.set_time(place, rule::back_at(GameTime(died), delay, read(rule.core().tick_ms())).0);
    }
}

/// A place enters the match: it is in the world at once.
pub fn entered(ctx: &mut Context<'_>) {
    use site::respawn_rule_entered as at;
    // SAFETY: at on_player_entered_match's start ECX is the rule, and the place and the time are on the stack.
    unsafe {
        let rule = Rule::of(at::rule(ctx), ctx.thread());
        let told = at::arguments(ctx).expect("respawn: who entered");
        let (place, now) = (read(told.place()), read(told.time()));
        rule.set_time(Place::new(place).expect("respawn: who entered"), now);
        free_for_all::entered(rule.thread, srp_validate::Place::new(place).expect("respawn: who entered"));
        rule.take_chosen_kit(Place::new(place).expect("respawn: who entered"), now);
    }
}

/// A place leaves the match, and the world.
pub fn left(ctx: &mut Context<'_>) {
    use site::respawn_rule_left as at;
    // SAFETY: at on_player_left_match's start ECX is the rule, and the place is on the stack.
    unsafe {
        let rule = Rule::of(at::rule(ctx), ctx.thread());
        let place = Place::new(read(at::arguments(ctx).expect("respawn: who left").place())).expect("respawn: who left");
        rule.set_time(place, NO_TIME);
        raw::engine_player_take_out(Some(rule.player(place)), 1);
    }
}

/// The hud's seconds to wait.
pub fn hud(ctx: &mut Context<'_>) {
    use site::respawn_rule_hud as at;
    // SAFETY: at fill_match_hud_state's start ECX is the rule, and the hud's state, whose place may be nobody's, and the
    // time are on the stack.
    unsafe {
        let rule = Rule::of(at::rule(ctx), ctx.thread());
        let told = at::arguments(ctx).expect("respawn: the hud's state");
        let state = told.state().expect("respawn: the hud's state");
        let time = match read(state.place()) {
            u8::MAX => NO_TIME,
            place => rule.time(Place::new(place).expect("respawn: whose hud")),
        };
        let at = (time != NO_TIME).then_some(GameTime(time));
        state.respawn_seconds().write(rule::seconds_until(at, GameTime(read(told.time()))));
    }
}

/// Saves when who comes back, for the class that has no points.
pub fn save_base(ctx: &mut Context<'_>) {
    use site::respawn_rule_save_base as at;
    // SAFETY: at serialize's start ECX is the rule, and the writer is on the stack.
    unsafe {
        let writer = at::arguments(ctx).and_then(|told| told.writer());
        Rule::of(at::rule(ctx), ctx.thread()).save_times(&saving::Saving::of(writer, c"respawn", ctx.thread()));
    }
}

/// The modes' part of the rule's section of a world.
pub struct Saving<'t> {
    writer: raw::BufferWriter,
    _thread: &'t Thread,
}

impl Saving<'_> {
    pub fn bytes(&self, bytes: &[u8]) {
        super::carry_runtime::write_bytes(self.writer, bytes);
    }
}

/// Saves the rule in a world, and after it what a mode has beside it.
pub fn save(ctx: &mut Context<'_>) {
    use site::respawn_rule_save as at;
    // SAFETY: at serialize's start ECX is the rule, and the writer is on the stack.
    unsafe {
        let rule = Rule::of(at::rule(ctx), ctx.thread());
        let writer = at::arguments(ctx).and_then(|told| told.writer());
        let out = saving::Saving::of(writer, c"respawn", ctx.thread());
        rule.save_times(&out);
        out.u32(c"m_respawn_random.seed()", read(rule.raw.random()));
        rule.zone_counts().for_each(|count| out.u8(c"m_inside_objects_count", read(count)));
        let saving = Saving { writer: writer.expect("respawn: a world's writer"), _thread: rule.thread };
        free_for_all::save(rule.thread, &saving);
        freeze_tag::save(rule.thread, &saving);
        range_desk::save(rule.thread, &saving);
    }
}

pub fn load_base(ctx: &mut Context<'_>) {
    use site::respawn_rule_load_base as at;
    // SAFETY: at deserialize's start ECX is the rule, and the reader is on the stack.
    unsafe {
        let native = at::arguments(ctx).and_then(|told| told.reader());
        Rule::of(at::rule(ctx), ctx.thread()).load_times(&RuleReader::from_raw(ctx.thread(), native));
    }
}

/// The modes' part of the rule's section of a world that is loaded.
pub struct Loading<'t> {
    reader: raw::BufferReader,
    _thread: &'t Thread,
}

impl Loading<'_> {
    /// The next bytes; None, with none taken, when there are not so many.
    pub fn bytes<const N: usize>(&self) -> Option<[u8; N]> {
        super::carry_runtime::read_bytes(self.reader)
    }
}

pub fn load(ctx: &mut Context<'_>) {
    use site::respawn_rule_load as at;
    // SAFETY: at deserialize's start ECX is the rule, and the reader is on the stack.
    unsafe {
        let rule = Rule::of(at::rule(ctx), ctx.thread());
        let native = at::arguments(ctx).and_then(|told| told.reader());
        let reader = RuleReader::from_raw(rule.thread, native);
        rule.load_times(&reader);
        reader
            .parse(|from| {
                rule.raw.random().write(from.u32()?);
                for count in rule.zone_counts() {
                    count.write(from.u8()?);
                }
                Some(())
            })
            .expect("respawn: a world with the rule's points");
        let loading = Loading { reader: native.expect("respawn: a world's reader"), _thread: rule.thread };
        free_for_all::load(rule.thread, &loading);
        freeze_tag::load(rule.thread, &loading);
        range_desk::load(rule.thread, &loading);
    }
}

/// The zone of a point that counts who of a team is in it.
struct Checker<'t> {
    raw: raw::PlayersChecker,
    thread: &'t Thread,
}

impl<'t> Checker<'t> {
    fn sensor(&self) -> Sensor<'t> {
        // SAFETY: a live point's, on the match's own thread.
        unsafe { Sensor::of(self.raw.sensor(), self.thread) }
    }

    fn count(&self, step: Step) -> u8 {
        self.sensor().ask(self, step.elapsed, GameTime(step.now));
        // SAFETY: as in `sensor`; who is in it is a live player, with a profile.
        unsafe {
            let its = read(self.raw.team());
            let of = |thing: &Thing| thing.player().and_then(|player| player.profile()).expect("respawn: a player's profile");
            let count = self.sensor().who().iter().filter(|thing| read(of(thing).team()) == its).count() as u8;
            self.raw.inside().write(count);
            count
        }
    }
}

impl Watcher for Checker<'_> {
    /// Players, by the group of their bodies.
    fn wants(&self, group: u16) -> bool {
        const PLAYERS: u16 = 0x20;
        group & PLAYERS != 0
    }
}

/// The zones of a rule's points.
///
/// # Safety
/// `rule` is live, on the thread that ticks its world.
unsafe fn zones<'t>(rule: Rule<'t>) -> impl Iterator<Item = (raw::RespawnPointCore, [Checker<'t>; 2])> {
    rule.points().map(move |point| {
        // SAFETY: the caller's: a point is made with both.
        let both = unsafe { [point.ally_zone(), point.enemy_zone()] };
        (point, both.map(|zone| Checker { raw: zone.expect("respawn: a zone"), thread: rule.thread }))
    })
}

/// The points' zones join the world they count in, which each point knows.
pub fn insert_zones(ctx: &mut Context<'_>) {
    // SAFETY: at the function's start ECX is the rule; its points, their zones and the physics' world are live.
    unsafe {
        for (point, both) in zones(Rule::of(site::respawn_rule_insert_zones::rule(ctx), ctx.thread())) {
            let physics = point.physics().expect("respawn: a physics world");
            both.iter().for_each(|zone| zone.sensor().turn_on(physics));
        }
    }
}

pub fn remove_zones(ctx: &mut Context<'_>) {
    // SAFETY: at the function's start ECX is the rule; its points and their zones are live.
    unsafe {
        for (_, both) in zones(Rule::of(site::respawn_rule_remove_zones::rule(ctx), ctx.thread())) {
            both.iter().for_each(|zone| zone.sensor().turn_off());
        }
    }
}

/// The spawn, for who calls it by the rule's class.
pub fn spawn(ctx: &mut Context<'_>) {
    use site::respawn_rule_spawn as at;
    // SAFETY: at spawn_player's start ECX is the rule, and the place, a respawn point and the time are on the stack.
    unsafe {
        let rule = Rule::of(at::rule(ctx), ctx.thread());
        let told = at::arguments(ctx).expect("respawn: spawn_player's arguments");
        let place = Place::new(read(told.place())).expect("respawn: who comes back");
        rule.spawn(place, &At::of(told.point().expect("respawn: where")), read(told.time()));
    }
}

/// The players of a vector of the game's.
///
/// # Safety
/// The vector and its players are live.
unsafe fn players(vector: Option<raw::PlayerVector>) -> Players {
    let mut players = Players::new();
    // SAFETY: the caller's.
    unsafe {
        let vector = vector.expect("respawn: a vector of players");
        let count = vector.end().zip(vector.begin()).and_then(|(end, first)| end.index_from(first)).unwrap_or(0);
        for index in 0..count {
            let first = vector.begin().expect("respawn: a vector's first");
            players.add(first.at(index).player().expect("respawn: a vector's player"));
        }
    }
    players
}

/// The points for a team's, for who calls it by the rule's class.
pub fn select(ctx: &mut Context<'_>) {
    use site::respawn_rule_select as at;
    // SAFETY: at select_respawn_points' start ECX is the rule, and its six arguments are on the stack: the last a vector
    // with room for a point of each who is due.
    unsafe {
        let rule = Rule::of(at::rule(ctx), ctx.thread());
        let told = at::arguments(ctx).expect("respawn: select_respawn_points' arguments");
        let (due, living) = (players(told.due()), players(told.living()));
        let mut chosen = Points::new();
        let step = Step { elapsed: read(told.elapsed()), now: read(told.time()) };
        rule.select(read(told.team()), &due, &living, step, &mut chosen);
        for mut point in chosen.iter().map(Some) {
            raw::engine_respawn_points_push(told.chosen(), &mut point);
        }
    }
}

/// A step of the match: who is due comes back, where there is a point for them.
pub fn tick(ctx: &mut Context<'_>) {
    use site::respawn_rule_tick as at;
    // SAFETY: at the tick's start ECX is the rule, and what the match tells its rules of the step is on the stack.
    let (rule, step) = unsafe {
        let told = at::arguments(ctx).expect("respawn: the tick's arguments");
        (Rule::of(at::rule(ctx), ctx.thread()), Step { elapsed: read(told.elapsed()), now: read(told.time()) })
    };
    rule.switch_before_start(step.now);
    let tick = RespawnTick::of(rule, step);
    freeze_tag::respawn_tick(&tick);
    artefact_hunt::respawn_tick(&tick);

    let (mut due, mut living) = ([Players::new(), Players::new()], Players::new());
    for place in Place::all() {
        let at = srp_validate::Place::new(place.get()).expect("respawn: a place");
        let Some(player) = freeze::player_at(rule.core(), at) else { continue };
        // SAFETY: a player of the match; a rule's time.
        unsafe {
            if rule.time(place) == step.now {
                // Who has a side of their own is in the first team's.
                due[usize::from(Side::of(team_of(player)) == Side::Team(TwoTeams::One))].add(player);
            } else if read(player.inserted()) != 0 {
                living.add(player);
            }
        }
    }
    for (team, due) in due.iter().enumerate().filter(|(_, due)| due.count > 0) {
        let mut chosen = Points::new();
        rule.select(team as u32, due, &living, step, &mut chosen);
        for (index, player) in due.iter().enumerate() {
            // SAFETY: a player of the match, and a live point of the rule.
            unsafe {
                let place = Place::new(read(player.place())).expect("respawn: who is due");
                if let Some(point) = chosen.filled().get(index).copied().flatten() {
                    if read(player.inserted()) != 0 {
                        raw::engine_player_take_out(Some(player), 1);
                    }
                    rule.spawn(place, &At::of(point), step.now);
                } else {
                    rule.set_time(place, rule.time(place).wrapping_add(rule::STEP));
                }
            }
        }
    }
}
/// A non-negative, finite duration from the signed integer config format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ProtectionMillis(u32);

impl ProtectionMillis {
    fn parse(value: super::config::ConfigValue<'_>) -> Option<Self> {
        let value = value.integer().ok()?;
        (value <= i32::MAX as u32).then_some(Self(value))
    }
}

pub enum ProtectionLoad { Legacy, Overridden }

/// Apply a point's optional millisecond setting instead of its legacy seconds load.
/// Missing or malformed optional data leaves the native duration intact.
pub fn apply_protection_override(ctx: &Context<'_>) -> ProtectionLoad {
    use super::config::ConfigValue;
    use raw::site::respawn_protection_read as site;
    // SAFETY: at this site's load, EBX owns a live relocated config and EBP
    // owns the point being initialized. Neither escapes this synchronous hook.
    let Some((point, config)) = (unsafe { site::point(ctx).zip(site::config(ctx)) }) else { return ProtectionLoad::Legacy };
    // SAFETY: the loaded resource remains alive throughout this hook.
    let Ok(table) = (unsafe { ConfigValue::read(config) }).and_then(ConfigValue::table) else { return ProtectionLoad::Legacy };
    let Ok(Some(value)) = table.get(c"invulnerability_time_ms") else { return ProtectionLoad::Legacy };
    let Some(duration) = ProtectionMillis::parse(value) else { return ProtectionLoad::Legacy };
    // SAFETY: this hook is the point's initialization owner; it replaces the
    // duration during the load before the point can be used by a respawn rule.
    unsafe { point.protection_ms().write(duration.0) };
    ProtectionLoad::Overridden
}

#[cfg(test)]
mod protection_tests {
    use super::*;
    use super::super::config::ConfigValue;
    #[test]
    fn millisecond_precision_and_zero_are_preserved() {
        assert_eq!(ProtectionMillis::parse(ConfigValue::Integer(500)), Some(ProtectionMillis(500)));
        assert_eq!(ProtectionMillis::parse(ConfigValue::Integer(0)), Some(ProtectionMillis(0)));
        assert_eq!(ProtectionMillis::parse(ConfigValue::Integer(2000)), Some(ProtectionMillis(2000)));
    }
    #[test]
    fn negative_or_wrong_type_cannot_become_a_duration() {
        assert_eq!(ProtectionMillis::parse(ConfigValue::Integer(u32::MAX)), None);
        assert_eq!(ProtectionMillis::parse(ConfigValue::Number(0.5)), None);
        assert_eq!(ProtectionMillis::parse(ConfigValue::Unsupported), None);
    }
}
