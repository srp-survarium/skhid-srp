//! Zones in the game's memory, for patch 511 (zones): an anomaly's hurts who is in it, shows it to them and tells its
//! anomaly what they do; a base's protects its own team. All of it goes on on the match's own thread.

use core::ffi::c_void;

use engine_math::{GameTime, Vec3};
use game_core::anomaly::Deed;
use game_core::curve::Key;
use game_core::zone::{self as rule, Hurts};

use super::anomalies::Group;
use super::artefact_hunt::RuleReader;
use super::body::forget_effect;
use super::context::Context;
use super::effect::OwnedEffect;
use super::hook::Thread;
use super::log::{Piece::{Dec, Text}, line};
use super::medical;
use super::protection::Protection;
use super::saving::Saving;
use super::sensors::{Reach, Seen, Sensor, Thing, Things, Watcher};
use super::world::{floats, read};
use crate::raw::{self, site};

/// The places of a match, each of which has an effect of its own in a zone.
const PLACES: u8 = 20;
/// What a zone's listener for an effect says it is: none of the game's own.
const NO_INDEX: u32 = u32::MAX;

/// Whose doing a zone's hits are. An anomaly's are nobody's.
#[derive(Clone, Copy)]
pub(super) struct Blame {
    pub by: Option<raw::BulletOwner>,
    pub with: raw::HitInflictor,
    pub item: raw::Item,
    /// How much of its damage it does.
    pub charge: f32,
}

#[derive(Clone, Copy)]
pub(super) struct Zone<'t> {
    raw: raw::DamageZone,
    thread: &'t Thread,
}

impl<'t> Zone<'t> {
    /// # Safety
    /// `raw` is a live zone, on the thread that ticks its world.
    pub unsafe fn of(raw: raw::DamageZone, thread: &'t Thread) -> Self {
        Zone { raw, thread }
    }

    pub fn raw(self) -> raw::DamageZone {
        self.raw
    }

    fn sensor(self) -> Sensor<'t> {
        // SAFETY: `of`'s contract.
        unsafe { Sensor::of(self.raw.sensor(), self.thread) }
    }

    pub fn is_on(self) -> bool {
        self.sensor().is_on()
    }

    /// Of an anomaly it is one of a group.
    fn group(self) -> Option<Group<'t>> {
        // SAFETY: `of`'s contract; an anomaly outlives its zones.
        unsafe { self.raw.group().map(|group| Group::of(group, self.thread)) }
    }

    fn hurts(self) -> Hurts {
        // SAFETY: `of`'s contract.
        let (always, ms) = unsafe { (read(self.raw.always()) != 0, read(self.raw.interval())) };
        if always { Hurts::Always { in_ms: ms } } else { Hurts::AtOnce { rests_ms: ms } }
    }

    fn last_hit(self) -> Option<GameTime> {
        // SAFETY: `of`'s contract.
        Some(GameTime(unsafe { read(self.raw.last_hit()) })).filter(|&time| time != GameTime::NEVER)
    }

    /// The players in it whom it hears.
    fn heard(self) -> Things {
        // SAFETY: `of`'s contract.
        unsafe { Things::of(self.raw.heard()) }
    }

    pub fn turn_on(self, physics: raw::BulletPhysicsWorld) {
        // SAFETY: `of`'s contract.
        unsafe {
            self.raw.set_physics(Some(physics));
            self.sensor().turn_on(physics);
            self.raw.last_hit().write(GameTime::NEVER.0);
            self.raw.hitting().write(0);
        }
    }

    /// When a world is loaded, the players in it are as that world has them, and know of it already.
    pub fn turn_off(self, loading: bool) {
        self.sensor().turn_off();
        // SAFETY: `of`'s contract.
        unsafe { self.raw.set_physics(None) };
        if !loading && self.group().is_some() {
            let mut heard = Seen::new();
            self.heard().see(&mut heard);
            heard.things().iter().filter_map(Thing::player).for_each(|player| self.hear_no_more(player));
        }
        self.heard().clear();
    }

    pub fn tick(self, elapsed: u32, now: GameTime, blame: Option<Blame>) {
        self.sensor().ask(&Hearing { zone: self, blame }, elapsed, now);
        let shows = self.hurts().shows(self.last_hit(), now, self.sensor().holds_anybody());
        // SAFETY: `of`'s contract.
        unsafe { self.raw.hitting().write(shows.into()) };
    }

    /// What of its hit reaches a player where they are. `reach`: its shapes, where they were read for all who are in it.
    fn share(self, player: raw::Player, reach: Option<&Reach>) -> f32 {
        // SAFETY: `of`'s contract; the player lives.
        unsafe {
            let feet = Vec3::from_array(floats(player.feet()));
            let out = reach.map_or_else(|| self.sensor().out(feet), |reach| reach.out(feet));
            rule::share(keys(self.raw.by_place()), keys(self.raw.by_speed()), out, read(player.speed()))
        }
    }

    fn hurt(self, who: &[Thing], elapsed: u32, now: GameTime, blame: Option<Blame>) {
        let hurts = self.hurts();
        if !hurts.is_due(self.last_hit(), now) {
            return;
        }
        let mut reach = Reach::new();
        let reach = self.sensor().reach(&mut reach).then_some(&reach);
        for thing in who {
            self.hit(thing.player().expect("zones: a player"), reach, hurts, elapsed, now, blame);
            if let Some(group) = self.group() {
                group.has_hurt(self, now);
            }
        }
        // SAFETY: `of`'s contract.
        unsafe { self.raw.last_hit().write(now.0) };
    }

    fn hit(self, victim: raw::Player, reach: Option<&Reach>, hurts: Hurts, elapsed: u32, now: GameTime, blame: Option<Blame>) {
        let share = self.share(victim, reach);
        // SAFETY: `of`'s contract; the victim lives, and a hit reads its part only while it is dealt.
        unsafe {
            let damage = hurts.damage(read(self.raw.damage()) * share, elapsed) * blame.map_or(1.0, |blame| blame.charge);
            let pierce = read(self.raw.pierce()) * share;
            let (first, end) = (self.raw.hurts(), self.raw.hurts_end());
            let count = first.zip(end).and_then(|(first, end)| end.index_from(first)).unwrap_or(0);
            for at in 0..count {
                let mut part = raw::HitPartStorage::zeroed();
                part.handle().set_name(first.expect("zones: what it hurts").at(at).name());
                raw::engine_player_hit(
                    Some(victim.hit_receiver()), now.0, blame.and_then(|blame| blame.by), Some(part.handle()),
                    read(self.raw.kind()), damage, pierce,
                    blame.map_or(core::ptr::null(), |blame| blame.with.address() as usize as *const c_void),
                    blame.map(|blame| blame.item),
                );
            }
        }
    }

    fn hear(self, thing: &Thing) {
        let player = thing.player().expect("zones: a player");
        // SAFETY: `of`'s contract; the player lives.
        unsafe {
            Hearers(player.hearers()).add(self.raw);
            *player.damage_zones() = read(player.damage_zones()).wrapping_add(1);
        }
        self.heard().push(thing);
    }

    fn hear_no_more(self, player: raw::Player) {
        // SAFETY: `of`'s contract; the player lives.
        unsafe {
            if !Hearers(player.hearers()).remove(self.raw) {
                self.missed("a zone that a player leaves does not hear them", player);
            }
            *player.damage_zones() = read(player.damage_zones()).wrapping_sub(1);
        }
    }

    /// Something that patch 192 let a match go on after: two lists that are not in step.
    fn missed(self, what: &'static str, player: raw::Player) {
        // SAFETY: `of`'s contract; the player lives.
        let (place, kit, time, zones) =
            unsafe { (read(player.place()), read(player.kit()), read(player.time()), read(player.damage_zones())) };
        line(&[
            Text("zones: "), Text(what), Text(": place "), Dec(place.into()), Text(" kit "), Dec(kit.into()), Text(" at "), Dec(time),
            Text(" ms, zones "), Dec(zones.into()), Text(", inside "), Dec(self.sensor().count() as u32),
        ]);
    }

    /// What a player in it does.
    fn feels(self, deed: Deed) {
        self.group().expect("zones: one that hears a player is an anomaly's").anomaly().feels(deed);
    }

    /// Whether players in it are shown so.
    fn has_effect(self) -> bool {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.effect().is_some() }
    }

    /// The effect that the player at a place has of it.
    fn shown(self, place: u8) -> raw::GameEffectPtrWrapper {
        assert!(place < PLACES, "zones: a place");
        // SAFETY: `of`'s contract: it has one for each place.
        unsafe { self.raw.shown().at(place.into()).effect() }
    }

    fn show(self, player: raw::Player, now: GameTime) {
        // SAFETY: `of`'s contract; the player lives, and plays an effect no longer than the zone is there.
        unsafe {
            let place = read(player.place());
            let shown = self.shown(place);
            if playing(shown).is_some() {
                return;
            }
            let mut made = OwnedEffect::emit(self.thread, self.raw.effect().expect("zones: an effect"), None);
            let effect = made.effect().expect("zones: an effect");
            raw::engine_effect_ref_set(Some(effect), Some(shown));
            shown.set_resource(effect.resource());
            shown.index().write(u32::MAX);
            let clock = self.raw.clocks().at(place.into());
            clock.index().write(NO_INDEX);
            clock.set_zone(Some(self.raw));
            clock.set_player(Some(player));
            raw::engine_effect_play(Some(player.effects()), Some(made.slot()), now.0, 1, 2, Some(clock.listener()));
        }
    }

    fn hide(self, player: raw::Player) {
        // SAFETY: as in `show`.
        unsafe {
            let shown = self.shown(read(player.place()));
            if let Some(effect) = playing(shown) {
                raw::engine_effect_stop(Some(player.effects()), Some(effect));
                forget_effect(shown);
            }
        }
    }

    pub fn save(self, writer: Option<raw::BufferWriter>, effects: Option<raw::BufferWriter>) {
        // SAFETY: `of`'s contract; the writers are the world's that is saved.
        unsafe {
            let to = Saving::of(writer, c"survarium::damage_zone_core::serialize", self.thread);
            to.time(c"m_last_hit_time_ms", self.last_hit().unwrap_or(GameTime::NEVER));
            to.bool(c"m_hitting", read(self.raw.hitting()) != 0);
            if effects.is_some() {
                (0..PLACES).for_each(|place| raw::engine_effect_ref_save(effects, Some(self.shown(place))));
            }
        }
    }

    pub fn load(self, reader: Option<raw::BufferReader>, effects: Option<raw::BufferReader>) {
        // SAFETY: `of`'s contract; the readers are the world's that is loaded.
        unsafe {
            let (last, hitting) = RuleReader::from_raw(self.thread, reader)
                .parse(|from| Some((from.u32()?, from.u8()? != 0)))
                .expect("zones: a world with the zone");
            self.raw.last_hit().write(last);
            self.raw.hitting().write(hitting.into());
            if effects.is_some() {
                (0..PLACES).for_each(|place| raw::engine_effect_ref_load(effects, Some(self.shown(place))));
            }
        }
    }

    /// The players of the world that was loaded are there now: who is in it, and what they see of it.
    pub fn resolve(self, world: raw::CoreWorld) {
        // Who was in it is kept by a count of their own over the new look, which has the list forget them.
        let (mut were, mut are) = (Seen::new(), Seen::new());
        self.sensor().see(&mut were);
        were.keep();
        self.sensor().ask_anew(&Hearing { zone: self, blame: None });
        self.sensor().see(&mut are);
        if self.group().is_some() {
            self.heard().clear();
            are.things().iter().for_each(|thing| self.hear(thing));
        }
        let at = |place: u8| medical::Player::in_core(self.thread, Some(world), place);
        for place in 0..PLACES {
            if let Some(player) = at(place) {
                // SAFETY: a player of the world.
                unsafe { raw::engine_effect_ref_resolve(Some(player.get().get().effects()), Some(self.shown(place))) };
            }
        }
        if self.has_effect() {
            // SAFETY: the world is live.
            let now = GameTime(unsafe { read(world.time()) });
            let (were, are) = (were.things(), are.things());
            were.iter().filter(|thing| !are.contains(thing)).filter_map(Thing::player).for_each(|player| self.hide(player));
            are.iter().filter(|thing| !were.contains(thing)).filter_map(Thing::player).for_each(|player| self.show(player, now));
            for place in 0..PLACES {
                // SAFETY: `of`'s contract.
                let showed = unsafe { self.shown(place).resource().is_some() };
                if let Some(player) = at(place).filter(|_| showed) {
                    self.show(player.get().get(), now);
                }
            }
        }
        // SAFETY: the counts taken above.
        unsafe { were.release() };
    }
}

/// A zone of an anomaly as its sensor tells it who is in it.
struct Hearing<'t> {
    zone: Zone<'t>,
    blame: Option<Blame>,
}

impl Watcher for Hearing<'_> {
    fn came(&self, who: &[Thing], now: GameTime) {
        if self.zone.group().is_some() {
            who.iter().for_each(|thing| self.zone.hear(thing));
        }
        if self.zone.has_effect() {
            who.iter().filter_map(Thing::player).for_each(|player| self.zone.show(player, now));
        }
    }

    fn holds(&self, who: &[Thing], elapsed: u32, now: GameTime) {
        self.zone.hurt(who, elapsed, now, self.blame);
    }

    fn left(&self, who: &[Thing], _now: GameTime) {
        let players = || who.iter().filter_map(Thing::player);
        if self.zone.group().is_some() {
            for (thing, player) in who.iter().zip(players()) {
                self.zone.hear_no_more(player);
                if self.zone.heard().let_go(|heard| heard == thing) == 0 {
                    self.zone.missed("who leaves a zone is none of those it hears", player);
                }
            }
        }
        if self.zone.has_effect() {
            players().for_each(|player| self.zone.hide(player));
        }
    }

    fn lost(&self) {
        self.zone.heard().let_go(Thing::is_gone);
    }
}

/// The zones that hear what a player does.
#[derive(Clone, Copy)]
struct Hearers(raw::HearerList);

impl Hearers {
    fn count(self) -> usize {
        // SAFETY: a live player's.
        unsafe { self.0.begin().zip(self.0.end()).and_then(|(first, end)| end.index_from(first)).unwrap_or(0) }
    }

    fn at(self, at: usize) -> raw::SubscriberSlot {
        // SAFETY: as above, one of the list's.
        unsafe { self.0.begin().expect("zones: who hears a player").at(at) }
    }

    fn zones(self) -> impl Iterator<Item = raw::DamageZone> {
        // SAFETY: a zone leaves the list before it goes; only zones are in one.
        (0..self.count()).map(move |at| unsafe { self.at(at).subscriber().expect("zones: who hears a player").zone() })
    }

    fn add(self, zone: raw::DamageZone) {
        // SAFETY: a live player's, and a live zone; a list without room gets more.
        unsafe {
            let hearer = Some(zone.hearer());
            match self.0.end() {
                Some(end) if self.0.room() != Some(end) => {
                    end.set_subscriber(hearer);
                    self.0.set_end(Some(end.at(1)));
                }
                end => {
                    let mut slot = raw::SubscriberSlotStorage::zeroed();
                    slot.handle().set_subscriber(hearer);
                    raw::engine_hearers_grow(1, Some(self.0), end, Some(slot.handle()), 1);
                }
            }
        }
    }

    fn empty(self) {
        // SAFETY: a live player's.
        unsafe { self.0.set_end(self.0.begin()) }
    }

    /// Whether it was there.
    fn remove(self, zone: raw::DamageZone) -> bool {
        let count = self.count();
        let Some(own) = self.zones().position(|hears| hears == zone) else { return false };
        // SAFETY: as in `at`.
        unsafe {
            (own + 1..count).for_each(|at| self.at(at - 1).set_subscriber(self.at(at).subscriber()));
            self.0.set_end(Some(self.at(count - 1)));
        }
        true
    }
}

/// The anomalies whose zones a player is in hear what they do.
pub(super) fn tell(player: raw::Player, thread: &Thread, deed: Deed) {
    // SAFETY: a live player's, on the match's own thread.
    let zones = unsafe { Hearers(player.hearers()) }.zones();
    // SAFETY: as above.
    zones.for_each(|zone| unsafe { Zone::of(zone, thread) }.feels(deed));
}

/// A player is in no zone: a new life or a load begins.
///
/// # Safety
/// `player` is live, on the match's own thread.
pub(super) unsafe fn forget(player: raw::Player) {
    // SAFETY: the caller's.
    unsafe {
        Hearers(player.hearers()).empty();
        player.damage_zones().write(0);
    }
}

/// The effect that `shown` still knows of.
///
/// # Safety
/// `shown` is a live thing's.
unsafe fn playing(shown: raw::GameEffectPtrWrapper) -> Option<raw::GameEffect> {
    // SAFETY: the caller's; a link is there as long as what knows of it.
    unsafe { shown.cell()?.link().map(|link| link.effect()) }
}

/// The points of a curve of a config.
///
/// # Safety
/// `curve` is a live thing's.
unsafe fn keys(curve: raw::Curve) -> impl DoubleEndedIterator<Item = Key> + Clone {
    // SAFETY: the caller's: so many points stand there from its making on.
    unsafe {
        let first = curve.keys();
        (0..read(curve.count()) as usize).map(move |at| {
            let key = first.expect("zones: a curve's points").at(at);
            Key {
                x: read(key.x()),
                value: read(key.value()),
                comes: read(key.comes()),
                leaves: read(key.leaves()),
                bends: read(key.bends()) != 0,
            }
        })
    }
}

/// The zone of a base: it protects those of its team who are in it.
struct Shelter<'t> {
    raw: raw::EffectZone,
    thread: &'t Thread,
}

impl Shelter<'_> {
    fn sensor(&self) -> Sensor<'_> {
        // SAFETY: a live zone's, on the match's own thread.
        unsafe { Sensor::of(self.raw.sensor(), self.thread) }
    }
}

impl Watcher for Shelter<'_> {
    fn holds(&self, who: &[Thing], _elapsed: u32, now: GameTime) {
        for player in who.iter().map(|thing| thing.player().expect("zones: a player")) {
            // SAFETY: as in `sensor`; the player lives, with a profile and a body.
            unsafe {
                let team = read(player.profile().expect("zones: a player's profile").team());
                if team == read(self.raw.team()) {
                    let body = player.damage_model().expect("zones: a player's body");
                    Protection::of(body, self.thread).last(now.after(read(self.raw.duration())), read(self.raw.fade()));
                }
            }
        }
    }
}

/// A step of a zone that no anomaly has.
pub fn tick(ctx: &mut Context<'_>) {
    use site::zones_tick as at;
    // SAFETY: at tick's start ECX is a live zone, and the rest on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("zones: tick's arguments");
        let zone = Zone::of(at::zone(ctx).expect("zones: which"), ctx.thread());
        zone.tick(read(told.elapsed()), GameTime(read(told.time())), None);
    }
}

/// One leaves the world with its level.
pub fn turn_off(ctx: &mut Context<'_>) {
    use site::zones_turn_off as at;
    // SAFETY: at deactivate's start a live zone is on the stack, and whether a world is loaded.
    unsafe {
        let told = at::arguments(ctx).expect("zones: deactivate's arguments");
        Zone::of(told.zone().expect("zones: which"), ctx.thread()).turn_off(read(told.loading()) != 0);
    }
}

pub fn save(ctx: &mut Context<'_>) {
    use site::zones_save as at;
    // SAFETY: at serialize's start ECX is what a world saves of a live zone, and the writers are on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("zones: serialize's arguments");
        let zone = at::saved(ctx).expect("zones: which").zone();
        Zone::of(zone, ctx.thread()).save(told.writer(), told.effects());
    }
}

pub fn load(ctx: &mut Context<'_>) {
    use site::zones_load as at;
    // SAFETY: at deserialize's start ECX is what a world loads of a live zone, and the readers are on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("zones: deserialize's arguments");
        let zone = at::saved(ctx).expect("zones: which").zone();
        Zone::of(zone, ctx.thread()).load(told.reader(), told.effects());
    }
}

pub fn resolve(ctx: &mut Context<'_>) {
    use site::zones_resolve as at;
    // SAFETY: at resolve_links' start ECX is what a world has loaded of a live zone, and the world is on the stack.
    unsafe {
        let world = at::arguments(ctx).and_then(|told| told.world()).expect("zones: whose world");
        Zone::of(at::saved(ctx).expect("zones: which").zone(), ctx.thread()).resolve(world);
    }
}

/// How far into its effect a player sees a zone: as far as the zone's hit reaches them.
pub fn effect_time(ctx: &mut Context<'_>) {
    use site::zones_effect_time as at;
    // SAFETY: at calculate's start ECX is the clock that a zone's effect was given, whose zone and player live as long as it
    // plays, and the effect's spans and the room for the answer are on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("zones: calculate's arguments");
        let clock = at::clock(ctx).expect("zones: an effect's clock");
        let (zone, player) = (clock.zone().expect("zones: whose effect"), clock.player().expect("zones: whose effect"));
        let spans = told.spans().expect("zones: an effect's spans");
        let first = spans.first();
        let all = (0..read(spans.count()) as usize).map(|at| {
            let span = first.expect("zones: an effect's spans").at(at);
            (read(span.from()), read(span.lasts()))
        });
        let (span, into) = rule::moment(all, Zone::of(zone, ctx.thread()).share(player, None));
        let answer = told.answer().expect("zones: calculate's answer");
        *answer.interval() = span as u32;
        *answer.time() = into;
        *answer.ended() = 0;
        ctx.set_reg(super::context::Reg::Eax, answer.address());
    }
}

/// A step of a base's zone.
pub fn protect(ctx: &mut Context<'_>) {
    use site::zones_protect as at;
    // SAFETY: at tick's start ECX is a live zone, and the rest on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("zones: tick's arguments");
        let zone = Shelter { raw: at::zone(ctx).expect("zones: which"), thread: ctx.thread() };
        zone.sensor().ask(&zone, read(told.elapsed()), GameTime(read(told.time())));
    }
}

/// Who is in a base's zone of a world that was loaded.
pub fn resolve_protection(ctx: &mut Context<'_>) {
    use site::zones_resolve_protection as at;
    // SAFETY: at the function's start a live zone is on the stack: where resolve_links goes on, it stands for the world.
    unsafe {
        let raw = at::arguments(ctx).and_then(|told| told.zone()).expect("zones: which");
        let zone = Shelter { raw, thread: ctx.thread() };
        zone.sensor().ask_anew(&zone);
    }
}
