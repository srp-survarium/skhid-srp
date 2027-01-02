//! A player's body in the game's memory, for patch 490 (body): the damage model of each player and bot, with its parts, on
//! the match's own thread.

use core::ffi::CStr;
use core::iter::successors;

use engine_math::GameTime;
use game_core::body::{Affect, Broken, Change, Health, Regeneration};
use game_core::hit::HitKind;
use game_core::modifiers::{Modifier, Modifiers};

use super::artefact_hunt::RuleReader;
use super::context::{Context, Reg};
use super::hook::Thread;
use super::modifiers::KitModifiers;
use super::parse::Reader;
use super::world::read;
use super::{artefact_skills, medical};
use crate::raw::{self, site};

pub mod armour;
pub mod hit;

/// A body, a player's.
#[derive(Clone, Copy)]
struct Body<'t> {
    raw: raw::MedicalDamage,
    thread: &'t Thread,
}

/// A part of it.
#[derive(Clone, Copy)]
struct Part<'t> {
    raw: raw::MedicalPool,
    thread: &'t Thread,
}

impl<'t> Body<'t> {
    /// # Safety
    /// `raw` is a live player's, on the thread that ticks it.
    unsafe fn of(raw: Option<raw::MedicalDamage>, thread: &'t Thread) -> Self {
        Body { raw: raw.expect("body: whose"), thread }
    }

    fn owner(self) -> raw::Player {
        // SAFETY: `of`'s contract; its player is bound as it is made.
        unsafe { self.raw.owner() }.expect("body: a player's")
    }

    fn parts(self) -> impl Iterator<Item = Part<'t>> {
        let thread = self.thread;
        // SAFETY: `of`'s contract: the parts are the body's own for its life.
        unsafe { successors(self.raw.pools().first(), |part| part.next()) }.map(move |raw| Part { raw, thread })
    }

    /// The part of a name.
    ///
    /// # Safety
    /// `name` is a terminated string.
    unsafe fn part(self, name: *const u8) -> Part<'t> {
        // SAFETY: the caller's; a part's own name is terminated.
        self.parts().find(|part| unsafe { medical::name_equal(part.name(), name) }).expect("body: a part of that name")
    }

    fn set_broken(self, broken: Broken) {
        // SAFETY: `of`'s contract.
        unsafe {
            self.raw.broken_legs().write(broken.legs);
            self.raw.broken_arms().write(broken.hands);
        }
    }

    fn forget_protectors(self) {
        for part in self.parts() {
            // SAFETY: `of`'s contract; whoever protected it has let go of its node.
            unsafe {
                let protectors = part.raw.protectors();
                protectors.set_first(None);
                protectors.set_last(None);
                protectors.count().write(0);
            }
        }
    }

    fn forget_regeneration(self) {
        for part in self.parts() {
            // SAFETY: `of`'s contract; whatever healed it has let go of its node.
            unsafe {
                part.raw.regeneration().set_head(None);
                part.raw.regeneration().set_tail(None);
            }
        }
    }

    fn forget_hurt_listeners(self) {
        // SAFETY: `of`'s contract; whoever heard of its hits has let go of their node.
        unsafe {
            let listeners = self.raw.hurt_listeners();
            raw::engine_lock_mutex(Some(listeners.lock()));
            listeners.set_first(None);
            listeners.set_last(None);
            listeners.count().write(0);
            (raw::engine_leave_critical_section)(Some(listeners.lock()));
        }
    }

    /// One more hears of the hits on it, after the others.
    ///
    /// # Safety
    /// `listener` is in no list, and lives until the lists are made empty.
    unsafe fn add_later_listener(self, listener: raw::HurtListener) {
        // SAFETY: `of`'s contract and the caller's.
        unsafe {
            let listeners = self.raw.later_hurt_listeners();
            listener.set_next(None);
            raw::engine_lock_mutex(Some(listeners.lock()));
            listeners.count().write(read(listeners.count()) + 1);
            match listeners.last().filter(|_| listeners.first().is_some()) {
                Some(last) => last.set_next(Some(listener)),
                None => listeners.set_first(Some(listener)),
            }
            listeners.set_last(Some(listener));
            (raw::engine_leave_critical_section)(Some(listeners.lock()));
        }
    }

    /// Its own two listeners to the hits of its parts, infection and pain, are the first protectors of a new life.
    fn watch_parts(self) {
        // SAFETY: `of`'s contract; their nodes are inside the body and in no list.
        unsafe { raw::engine_watch_parts(Some(self.raw.protector())) }
    }
}

impl<'t> Part<'t> {
    /// # Safety
    /// `raw` is a part of a live player's body, on the thread that ticks it.
    unsafe fn of(raw: Option<raw::MedicalPool>, thread: &'t Thread) -> Self {
        Part { raw: raw.expect("body: which part"), thread }
    }

    fn body(self) -> Body<'t> {
        // SAFETY: `of`'s contract: a part is made with its body.
        unsafe { Body::of(self.raw.model(), self.thread) }
    }

    fn kit(self) -> KitModifiers<'t> {
        // SAFETY: the kit in use of a live player.
        unsafe { KitModifiers::of(medical::kit_modifiers(self.body().owner()).expect("body: a player's kit"), self.thread) }
    }

    fn name(self) -> *const u8 {
        // SAFETY: `of`'s contract.
        unsafe { self.raw.name() }
    }

    fn health(self) -> Health {
        // SAFETY: `of`'s contract.
        unsafe { Health { now: read(self.raw.health()), most: read(self.raw.maximum()) } }
    }

    fn thresholds(self) -> impl Iterator<Item = raw::PartThreshold> {
        // SAFETY: `of`'s contract: they are the part's own for its life.
        unsafe { successors(self.raw.thresholds(), |threshold| threshold.next()) }
    }

    fn hit_kinds(self) -> impl Iterator<Item = raw::PartHitKind> {
        // SAFETY: as `thresholds`.
        unsafe { successors(self.raw.hit_kinds(), |kind| kind.next()) }
    }

    fn hit_kind(self, kind: HitKind) -> raw::PartHitKind {
        // SAFETY: a part's config is live.
        self.hit_kinds().find(|at| unsafe { read(at.kind()) } == kind as u32).expect("body: a kind of hit it knows")
    }

    fn affects(self) -> Affects {
        Affects(self.raw)
    }

    fn hits(self) -> Hits {
        Hits(self.raw)
    }

    /// A tick: what comes back of its health, and what is wrong with it no more. `asked` is what the body's kit says of how
    /// fast its parts heal, once it was asked in this tick of the body ([`Asked`]).
    fn regenerate(self, elapsed: u32, now: GameTime, sharing: srp_validate::Places, asked: &mut Asked) {
        let owner = self.body().owner();
        let mut told = false;
        // SAFETY: `of`'s contract; a modifier's node is a live artefact's, which changes the numbers it is given, a local of
        // the game's layout, before it returns.
        let (regeneration, hit) = unsafe {
            let sum = asked.sum(|| self.kit().sum(Modifier::HealthRegenerationSpeed));
            let speed = Summed(sum).applied(Modifier::HealthRegenerationSpeed, read(self.raw.regeneration_speed()));
            let mut regeneration =
                Regeneration { speed, delay: read(self.raw.delay()), limit: read(self.raw.regeneration_limit()) };
            for node in successors(self.raw.regeneration().head(), |node| node.next()) {
                raw::engine_adjust_regeneration(Some(node.event()), self.name(), (&raw mut regeneration).cast());
                told = true;
            }
            (regeneration, GameTime(read(self.raw.hit_time())))
        };
        let mut regeneration = regeneration;
        artefact_skills::shared_regeneration(self.thread, owner, self.name(), sharing, &mut regeneration);
        medical::regenerate(self.thread, owner, &mut regeneration);

        if let Some(counted) = regeneration.counted(hit, now, elapsed) {
            if let Some(amount) = regeneration.amount(self.health(), counted) {
                self.heal(amount, now);
                told = true;
            }
            told |= self.end_affects(Change::Ends, now, |affect| now.0 >= affect.until);
            self.play(now);
            self.hits().clear();
        }
        if told {
            asked.forget();
        }
    }

    fn heal(self, amount: f32, now: GameTime) {
        let Some(healed) = self.health().healed(amount) else { return };
        medical::refresh_pool(self.thread, Some(self.raw));
        // SAFETY: `of`'s contract; who listens is a live object of its player.
        unsafe {
            self.raw.health().write(healed.now);
            if healed.is_full() {
                for listener in successors(self.raw.first_listener(), |listener| listener.next()) {
                    if read(listener.healed().target()) != 0 {
                        raw::engine_tell_healed(Some(listener.healed()), now.0, self.name());
                    }
                }
            }
        }
        self.slow();
    }

    /// Its wounds change its owner's speed.
    fn slow(self) {
        // SAFETY: `of`'s contract: the thresholds' numbers, and the part's node in its owner's kit.
        unsafe {
            let config = self.thresholds().map(|threshold| (read(threshold.share()), read(threshold.slowdown())));
            let (node, change) = (self.raw.slowdown(), self.health().slowdown(config));
            if change != read(node.value()) {
                self.kit().set(node, change);
                self.body().owner().refresh_selection().write(1);
            }
        }
    }

    /// Plays its effects that are due and do not play yet.
    fn play(self, now: GameTime) {
        // SAFETY: `of`'s contract.
        unsafe { raw::engine_play_part(Some(self.raw), now.0) }
    }

    /// Takes the affects that `which` says away, the last one first. Whether it took any.
    fn end_affects(self, change: Change, now: GameTime, which: impl Fn(Ailment) -> bool) -> bool {
        let mut ended = false;
        for at in (0..self.affects().len()).rev() {
            let affect = self.affects().at(at);
            if which(affect) {
                self.tell(affect.kind, change, now);
                self.affects().remove(at);
                ended = true;
            }
        }
        ended
    }

    /// Who listens to an affect hears what becomes of it.
    fn tell(self, affect: Affect, change: Change, now: GameTime) {
        // SAFETY: `of`'s contract; a body has a list for each affect, and who is in one is a live object. The game's lock is
        // held while they are called, as in the original.
        unsafe {
            let listeners = self.body().raw.affect_listeners().at(affect as usize);
            if listeners.first().is_none() {
                return;
            }
            raw::engine_lock_mutex(Some(listeners.lock()));
            for listener in successors(listeners.first(), |listener| listener.next()) {
                raw::engine_tell_affect(Some(listener.event()), self.name(), affect as u32, change as u32, now.0);
            }
            (raw::engine_leave_critical_section)(Some(listeners.lock()));
        }
    }

    /// A new life. The kit's lists were made empty before.
    fn start(self) {
        // SAFETY: `of`'s contract.
        unsafe {
            self.raw.health().write(self.health().most);
            self.raw.hit_time().write(0);
            self.affects().clear();
            forget_effect(self.raw.effect());
            self.hits().clear();
            let kit = self.kit();
            kit.link(self.raw.slowdown());
            kit.set(self.raw.slowdown(), 0.0);
            for threshold in self.thresholds() {
                raw::engine_effect_ref_set(None, Some(threshold.effect()));
            }
        }
    }

    fn save(self, to: &Writer, effects: Option<raw::BufferWriter>) {
        // SAFETY: `of`'s contract; the effects' writer is the world's, as `to`'s.
        unsafe {
            to.f32(c"m_health", self.health().now);
            to.u32(c"m_last_hit_time", read(self.raw.hit_time()));
            to.u8(c"m_affects.size( )", self.affects().len() as u8);
            for affect in self.affects().iter() {
                to.u8(c"affect.first", affect.kind as u8);
                to.u32(c"affect.second", affect.until);
            }
            to.u8(c"hits_count", self.hits().len() as u8);
            for at in 0..usize::from(self.hits().len() as u8) {
                let hit = self.hits().at(at);
                to.u32(c"hit.hit_id", read(hit.id()));
                to.f32(c"hit.damage", read(hit.damage()));
            }
            to.f32(c"m_movement_speed_modifier.modifier_value( )", read(self.raw.slowdown().value()));
            if effects.is_some() {
                raw::engine_effect_ref_save(effects, Some(self.raw.effect()));
                for kind in self.hit_kinds() {
                    raw::engine_effect_ref_save(effects, Some(kind.effect()));
                }
            }
        }
    }

    /// Loads it. The kit's lists were made empty before.
    fn load(self, from: &RuleReader<'_>, effects: Option<raw::BufferReader>) {
        from.parse(|from| self.read(from)).expect("body: a world that ends in a part");
        // SAFETY: `of`'s contract; the effects' reader is the world's.
        unsafe {
            let player = self.body().owner().effects();
            for effect in core::iter::once(self.raw.effect()).chain(self.hit_kinds().map(|kind| kind.effect())) {
                if effects.is_some() {
                    raw::engine_effect_ref_load(effects, Some(effect));
                    raw::engine_effect_ref_resolve(Some(player), Some(effect));
                } else {
                    forget_effect(effect);
                }
            }
            self.play(GameTime(read(self.raw.hit_time())));
        }
    }

    fn read(self, from: &mut Reader<'_>) -> Option<()> {
        // SAFETY: `of`'s contract.
        unsafe {
            self.raw.health().write(from.f32()?);
            self.raw.hit_time().write(from.u32()?);
            self.affects().clear();
            for _ in 0..from.u8()? {
                let kind = Affect::at(u32::from(from.u8()?)).expect("body: an affect's number");
                self.affects().add(Ailment { kind, until: from.u32()? });
            }
            self.hits().clear();
            for _ in 0..from.u8()? {
                self.hits().add(from.u32()?, from.f32()?);
            }
            let kit = self.kit();
            kit.link(self.raw.slowdown());
            kit.set(self.raw.slowdown(), from.f32()?);
        }
        Some(())
    }
}

/// Nothing of an effect plays, and nothing of it is kept.
///
/// # Safety
/// `effect` is a live thing's.
pub(super) unsafe fn forget_effect(effect: raw::GameEffectPtrWrapper) {
    // SAFETY: the caller's.
    unsafe {
        raw::engine_effect_ref_set(None, Some(effect));
        effect.set_resource(None);
        effect.index().write(u32::MAX);
    }
}

/// An affect a part has.
#[derive(Clone, Copy)]
struct Ailment {
    kind: Affect,
    /// Its end, ms.
    until: u32,
}

/// The affects of a part: a vector inside it.
#[derive(Clone, Copy)]
struct Affects(raw::MedicalPool);

impl Affects {
    const MOST: usize = 8;

    fn first(self) -> raw::PartAffect {
        // SAFETY: `Part::of`'s contract: a part's vector stands from its making.
        unsafe { self.0.affects() }.expect("body: a part's affects")
    }

    fn len(self) -> usize {
        // SAFETY: as `first`.
        unsafe { self.0.affects_end().and_then(|end| end.index_from(self.first())) }.expect("body: how many affects")
    }

    fn set_len(self, len: usize) {
        // SAFETY: as `first`; `add` keeps them inside the vector's room.
        unsafe { self.0.set_affects_end(Some(self.first().at(len))) }
    }

    fn at(self, at: usize) -> Ailment {
        // SAFETY: one of the vector's.
        unsafe {
            let affect = self.first().at(at);
            let kind = Affect::at(read(affect.kind())).expect("body: an affect's number");
            Ailment { kind, until: read(affect.until()) }
        }
    }

    fn iter(self) -> impl Iterator<Item = Ailment> + Clone {
        (0..self.len()).map(move |at| self.at(at))
    }

    fn put(self, at: usize, affect: Ailment) {
        // SAFETY: a place of the vector.
        unsafe {
            let place = self.first().at(at);
            place.kind().write(affect.kind as u32);
            place.until().write(affect.until);
        }
    }

    fn add(self, affect: Ailment) {
        let len = self.len();
        assert!(len < Self::MOST, "body: more affects than a part has room for");
        self.put(len, affect);
        self.set_len(len + 1);
    }

    fn remove(self, at: usize) {
        let len = self.len();
        for later in at + 1..len {
            self.put(later - 1, self.at(later));
        }
        self.set_len(len - 1);
    }

    fn clear(self) {
        self.set_len(0);
    }
}

/// What the hits since its last tick did to a part, each by its id: a vector inside it.
#[derive(Clone, Copy)]
struct Hits(raw::MedicalPool);

impl Hits {
    const MOST: usize = 64;

    fn first(self) -> raw::PartHit {
        // SAFETY: as `Affects::first`.
        unsafe { self.0.hits() }.expect("body: a part's hits")
    }

    fn len(self) -> usize {
        // SAFETY: as `Affects::first`.
        unsafe { self.0.hits_end().and_then(|end| end.index_from(self.first())) }.expect("body: how many hits")
    }

    /// One of the first `MOST`.
    fn at(self, at: usize) -> raw::PartHit {
        // SAFETY: inside the vector's room.
        unsafe { self.first().at(at) }
    }

    fn add(self, id: u32, damage: f32) {
        let len = self.len();
        assert!(len < Self::MOST, "body: more hits than a part has room for");
        // SAFETY: a free place of the vector.
        unsafe {
            self.at(len).id().write(id);
            self.at(len).damage().write(damage);
            self.0.set_hits_end(Some(self.at(len + 1)));
        }
    }

    fn clear(self) {
        // SAFETY: as `Affects::first`.
        unsafe { self.0.set_hits_end(Some(self.first())) }
    }
}

/// The game's writer of a world, which is given each value's name for the dump of a world that is not the others'.
struct Writer(Option<raw::BufferWriter>);

/// Its arguments: the value, a local which it copies before it returns, and terminated statics.
macro_rules! written {
    ($name:ident, $write:ident, $of:ty) => {
        /// # Safety
        /// The writer is live.
        unsafe fn $name(&self, name: &CStr, value: $of) {
            let (file, function) = (c"body.rs".as_ptr().cast(), c"body::save".as_ptr().cast());
            // SAFETY: the caller's.
            unsafe { raw::$write((&raw const value).cast(), self.0, file, 0, function, name.as_ptr().cast()) };
        }
    };
}

impl Writer {
    written!(f32, engine_write_f32, f32);
    written!(u32, engine_write_u32, u32);
    written!(u8, engine_write_u8, u8);
    written!(bool, engine_write_bool, bool);
}

/// What a body's kit says of how fast its parts heal, through one tick of the body. Every part asks the same kit for the
/// same sum, which is the same until something changes the kit or what is linked into it: so it is asked once, and
/// again after a part told anybody of the game's something (an artefact's regeneration, who waits for its full health,
/// who hears of an affect's end) or healed, which our own skills hear of. What else a part's tick does is ours and reads
/// the kit, or is its effect being played. The original asks for every part (body_part::regenerate 0x32AE00): 372
/// instructions of a player's tick, where ours had 961.
struct Asked(Option<f32>);

impl Asked {
    const NOTHING: Asked = Asked(None);

    fn sum(&mut self, ask: impl FnOnce() -> f32) -> f32 {
        *self.0.get_or_insert_with(ask)
    }

    fn forget(&mut self) {
        self.0 = None;
    }
}

/// A sum that was asked before, as the kit that gave it.
struct Summed(f32);

impl Modifiers for Summed {
    fn sum(&self, _: Modifier) -> f32 {
        self.0
    }
}

/// A tick of a living player's.
pub fn tick(ctx: &mut Context<'_>) {
    use site::body_tick as at;
    // SAFETY: at update's start a live player's damage model and the tick's length are on the stack, and the time in ESI.
    unsafe {
        let told = at::arguments(ctx).expect("body: update's arguments");
        let model = told.model().expect("body: whose");
        go_on(model, ctx.thread(), GameTime(at::now(ctx)), read(told.elapsed()));
    }
}

/// `elapsed` more ms of a life.
///
/// # Safety
/// `model` is a live player's, on the thread that ticks them.
pub(super) unsafe fn go_on(model: raw::MedicalDamage, thread: &Thread, now: GameTime, elapsed: u32) {
    // SAFETY: the caller's.
    unsafe {
        let body = Body::of(Some(model), thread);
        let sharing = artefact_skills::resonance_candidates(thread, body.owner());
        let mut asked = Asked::NOTHING;
        for part in body.parts() {
            part.regenerate(elapsed, now, sharing, &mut asked);
        }
        body.raw.ticked().write(now.0);
    }
}

/// The part of a name; the answer goes back in EAX, 0 for none.
pub fn find(ctx: &mut Context<'_>) {
    use site::body_find as at;
    // SAFETY: at find_body_part's start EAX is a body's parts and ECX a terminated name.
    let found = unsafe {
        let name = at::name(ctx).expect("body: a part's name").text();
        successors(at::parts(ctx).expect("body: whose parts").first(), |part| part.next())
            .find(|part| medical::name_equal(part.name(), name))
    };
    ctx.set_reg(Reg::Eax, found.map_or(0, |part| part.address()));
}

/// A new life.
pub fn start(ctx: &mut Context<'_>) {
    use site::body_start as at;
    // SAFETY: at reset's start EDI is a live player's damage model and the time on the stack; whoever listened or protected in
    // the life before has let go.
    unsafe {
        let time = read(at::arguments(ctx).expect("body: reset's argument").time());
        live_anew(at::body(ctx), ctx.thread(), GameTime(time));
    }
}

/// A new life begins.
///
/// # Safety
/// `model` is a live player's, on the thread that ticks them; whoever listened or protected in the life before has let go.
pub(super) unsafe fn live_anew(model: Option<raw::MedicalDamage>, thread: &Thread, now: GameTime) {
    // SAFETY: the caller's.
    unsafe {
        let body = Body::of(model, thread);
        body.forget_protectors();
        body.forget_regeneration();
        body.forget_hurt_listeners();
        body.watch_parts();
        body.raw.protector().second_chance().write(0);
        body.raw.protector().last_hit().write(0);
        body.raw.ticked().write(now.0);
        body.raw.invulnerable_until().write(GameTime::NEVER.0);
        body.raw.invulnerability_fades().write(0);
        for part in body.parts() {
            part.start();
        }
        body.set_broken(Broken::default());
    }
}

/// Nobody protects the parts any more: a load follows, and who does links again.
pub fn forget_protectors(ctx: &mut Context<'_>) {
    // SAFETY: at its start EAX is a live player's damage model.
    unsafe { Body::of(site::body_forget_protectors::body(ctx), ctx.thread()) }.forget_protectors();
}

/// Nobody hears or protects it, and no artefact heals it: a load follows, and whoever does links again.
///
/// # Safety
/// `model` is a live player's, on the thread that ticks them.
pub(super) unsafe fn forget_everybody(model: Option<raw::MedicalDamage>, thread: &Thread) {
    // SAFETY: the caller's.
    let body = unsafe { Body::of(model, thread) };
    body.forget_protectors();
    body.forget_regeneration();
    body.forget_hurt_listeners();
}

/// Who listens hears of each affect of a body from now on, after the others.
///
/// # Safety
/// `model` is a live player's, on the thread that ticks them; `listeners` are the nine of one, a listener for each affect, in
/// no list yet, which live until [`hear_no_more`].
pub(super) unsafe fn hear(model: Option<raw::MedicalDamage>, listeners: raw::AffectListener) {
    let model = model.expect("body: whose");
    for affect in Affect::ALL {
        // SAFETY: the caller's; the list's links lead to live nodes.
        unsafe {
            let (list, listener) = (model.affect_listeners().at(affect as usize), listeners.at(affect as usize));
            listener.set_next(None);
            raw::engine_lock_mutex(Some(list.lock()));
            list.count().write(read(list.count()) + 1);
            match list.last().filter(|_| list.first().is_some()) {
                Some(last) => last.set_next(Some(listener)),
                None => list.set_first(Some(listener)),
            }
            list.set_last(Some(listener));
            (raw::engine_leave_critical_section)(Some(list.lock()));
        }
    }
}

/// They hear no more of it.
///
/// # Safety
/// As [`hear`], but that they are in the lists.
pub(super) unsafe fn hear_no_more(model: Option<raw::MedicalDamage>, listeners: raw::AffectListener) {
    let model = model.expect("body: whose");
    for affect in Affect::ALL.into_iter().rev() {
        // SAFETY: as in `hear`.
        unsafe {
            let (list, listener) = (model.affect_listeners().at(affect as usize), listeners.at(affect as usize));
            raw::engine_lock_mutex(Some(list.lock()));
            let nodes = || successors(list.first(), |node| node.next());
            let before = nodes().take_while(|&node| node != listener).last();
            if nodes().any(|node| node == listener) {
                list.count().write(read(list.count()) - 1);
                match before {
                    Some(before) => before.set_next(listener.next()),
                    None => list.set_first(listener.next()),
                }
                if listener.next().is_none() {
                    list.set_last(before);
                }
            }
            (raw::engine_leave_critical_section)(Some(list.lock()));
        }
    }
}

/// One of the body's own listeners: a limb is broken, or is no more.
pub fn limb(ctx: &mut Context<'_>) {
    use site::body_limb as at;
    // SAFETY: at on_broken_limb_affect's start ECX is a live player's damage model and what changed is on the stack.
    unsafe {
        let body = Body::of(at::body(ctx), ctx.thread());
        let told = at::arguments(ctx).expect("body: which limb");
        let mut broken = Broken { legs: read(body.raw.broken_legs()), hands: read(body.raw.broken_arms()) };
        let change = if read(told.change()) == 0 { Change::Begins } else { Change::Ends };
        broken.change(Affect::at(read(told.affect())).expect("body: an affect's number"), change);
        body.set_broken(broken);
    }
}

/// A medicine or an artefact heals a part.
pub fn heal(ctx: &mut Context<'_>) {
    use site::body_heal as at;
    // SAFETY: at increase_health's start ESI is a part of a live player's body; the time and the amount are on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("body: increase_health's arguments");
        Part::of(at::part(ctx), ctx.thread()).heal(read(told.amount()), GameTime(read(told.time())));
    }
}

/// A medicine or an artefact takes an affect away.
pub fn cure(ctx: &mut Context<'_>) {
    // SAFETY: at remove_affect's start a part of a live player's body, the time and the affect are on the stack.
    unsafe {
        let told = site::body_cure::arguments(ctx).expect("body: remove_affect's arguments");
        let cured = read(told.affect());
        Part::of(told.part(), ctx.thread())
            .end_affects(Change::Cured, GameTime(read(told.time())), |affect| affect.kind as u32 == cured);
    }
}

/// Saves it, by the game's writers.
pub fn save(ctx: &mut Context<'_>) {
    use site::body_save as at;
    // SAFETY: at serialize's start EAX is a live player's damage model, ESI the writer, and the effects' on the stack.
    unsafe {
        let effects = at::arguments(ctx).expect("body: serialize's argument").effects();
        write(at::body(ctx), ctx.thread(), at::writer(ctx), effects);
    }
}

/// What a world has of it.
///
/// # Safety
/// `model` is a live player's, on the thread that ticks them; the writers are the world's, and its effects' if it saves them.
pub(super) unsafe fn write(model: Option<raw::MedicalDamage>, thread: &Thread, writer: Option<raw::BufferWriter>,
                           effects: Option<raw::BufferWriter>) {
    // SAFETY: the caller's.
    unsafe {
        let (body, to) = (Body::of(model, thread), Writer(writer));
        to.bool(c"m_have_second_chance", read(body.raw.protector().second_chance()) != 0);
        to.u32(c"m_last_hit_time_ms", read(body.raw.protector().last_hit()));
        to.u32(c"m_last_tick_time_in_ms", read(body.raw.ticked()));
        to.u32(c"m_invulnerability_time_in_ms", read(body.raw.invulnerable_until()));
        to.u32(c"m_invulnerability_attenuation", read(body.raw.invulnerability_fades()));
        for part in body.parts() {
            part.save(&to, effects);
        }
    }
}

/// Loads it.
pub fn load(ctx: &mut Context<'_>) {
    use site::body_load as at;
    // SAFETY: at deserialize's start EAX is the reader of a world; a live player's damage model and the effects' reader are on
    // the stack.
    unsafe {
        let told = at::arguments(ctx).expect("body: deserialize's arguments");
        take(told.model(), ctx.thread(), at::reader(ctx), told.effects());
    }
}

/// It is as a world has it.
///
/// # Safety
/// `model` is a live player's, on the thread that ticks them, whose watchers a [`forget_everybody`] has taken away; the readers
/// are the world's, and its effects' if it has them.
pub(super) unsafe fn take(model: Option<raw::MedicalDamage>, thread: &Thread, reader: Option<raw::BufferReader>,
                          effects: Option<raw::BufferReader>) {
    // SAFETY: the caller's.
    unsafe {
        let body = Body::of(model, thread);
        let from = RuleReader::from_raw(thread, reader);
        body.watch_parts();
        from.parse(|from| {
            body.raw.protector().second_chance().write(u8::from(from.u8()? != 0));
            body.raw.protector().last_hit().write(from.u32()?);
            body.raw.ticked().write(from.u32()?);
            body.raw.invulnerable_until().write(from.u32()?);
            body.raw.invulnerability_fades().write(from.u32()?);
            Some(())
        })
        .expect("body: a world that ends in a body");
        let mut broken = Broken::default();
        for part in body.parts() {
            part.load(&from, effects);
            broken.count(part.affects().iter().map(|affect| affect.kind));
        }
        body.set_broken(broken);
    }
}
