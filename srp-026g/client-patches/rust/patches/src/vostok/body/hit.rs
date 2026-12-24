//! A hit on a player's body in the game's memory, for patch 491 (player_hit). Every game deals every hit of a match, a bullet's
//! perhaps on a thread of the bullets' own.

use core::ffi::CStr;
use core::iter::successors;

use engine_math::GameTime;
use game_core::body::{Affect, Change};
use game_core::hands::Gun;
use game_core::hit::{self, HitKind, Invulnerability, Standing, handicapped, once_more, through_armour};
use game_core::modifiers::{Modifier, Modifiers};

use super::{Ailment, Body, Hits, Part};
use crate::raw::{self, image, site};
use crate::vostok::context::Context;
use crate::vostok::drug::AppliedHit;
use crate::vostok::effect::OwnedEffect;
use crate::vostok::hook::Thread;
use crate::vostok::inventory::KitSlots;
use crate::vostok::melee::DealingHit;
use crate::vostok::modifiers::KitModifiers;
use crate::vostok::player_input::slot_of;
use crate::vostok::world::{floats, read, write_floats};
use crate::vostok::{artefact_skills, medical, srp_modifiers, stamina, technical, technical_smoke};
use crate::{breath_hit, drug_interrupt, hand_kill};

/// The attacker of a hit that nobody dealt.
const NOBODY: u8 = 0xFF;
/// The id of a hit that is counted every time.
const UNCOUNTED: u32 = u32::MAX;

/// A hit on its way: the game's record of it, on the stack of whoever deals it.
#[derive(Clone, Copy)]
struct Hit {
    raw: raw::HitInfo,
    kind: HitKind,
    now: GameTime,
}

/// What a record says.
struct Told {
    time: u32,
    attacker: u8,
    name: *const u8,
    kind: u32,
    damage: f32,
    piercing: f32,
    initiator: Option<raw::HitInflictor>,
    position: [f32; 3],
    direction: u32,
    item: Option<raw::Item>,
}

impl Hit {
    /// # Safety
    /// `raw` is a new record's place, which outlives the hit; what `told` names lives for it.
    unsafe fn new(raw: raw::HitInfo, told: &Told) -> Hit {
        // SAFETY: the caller's. The name is copied, as far as its room goes.
        unsafe {
            let text = raw.text();
            let mut len = 0;
            while len < 15 && *told.name.add(len) != 0 {
                text.add(len).write(*told.name.add(len));
                len += 1;
            }
            text.add(len).write(0);
            raw.set_name(text);
            raw.name_end().write(text.add(len) as u32);
            raw.name_room().write(text.add(16) as u32);
            raw.kind().write(told.kind);
            raw.set_initiator(told.initiator);
            write_floats(raw.position(), told.position);
            raw.direction().write(told.direction);
            raw.damage().write(told.damage);
            raw.piercing().write(told.piercing);
            raw.time().write(told.time);
            raw.set_item(told.item);
            raw.attacker().write(told.attacker);
        }
        Hit { raw, kind: HitKind::at(told.kind).expect("hit: its kind"), now: GameTime(told.time) }
    }

    fn name(self) -> *const u8 {
        // SAFETY: `new`'s contract.
        unsafe { self.raw.name() }
    }

    fn attacker(self) -> u8 {
        // SAFETY: as `name`.
        unsafe { read(self.raw.attacker()) }
    }

    fn initiator(self) -> Option<raw::HitInflictor> {
        // SAFETY: as `name`.
        unsafe { self.raw.initiator() }
    }

    fn item(self) -> Option<raw::Item> {
        // SAFETY: as `name`.
        unsafe { self.raw.item() }
    }

    /// The bullet that did it.
    fn bullet(self) -> Option<raw::Bullet> {
        // SAFETY: as `name`; it is read as a bullet only once its vtable says it is one.
        unsafe {
            let initiator = self.initiator()?;
            (read(initiator.vtable()) == image::BULLET_VTABLE).then(|| initiator.bullet())
        }
    }
}

/// The weapon that an item is.
///
/// # Safety
/// `item` is live.
unsafe fn weapon(item: raw::Item) -> Option<raw::Weapon> {
    // SAFETY: the caller's; it is read as a weapon's only once its vtable says it is one.
    unsafe {
        [image::WEAPON_ITEM_VTABLE, image::WEAPON_CORE_ITEM_VTABLE]
            .contains(&read(item.vtable()))
            .then(|| item.weapon_item().weapon())
    }
}

impl<'t> Body<'t> {
    fn invulnerable(self) -> f32 {
        // SAFETY: `of`'s contract.
        unsafe {
            Invulnerability {
                until: GameTime(read(self.raw.invulnerable_until())),
                fades: read(self.raw.invulnerability_fades()),
            }
            .share(GameTime(read(self.raw.ticked())))
        }
    }

    /// One hit on the part it names: whether it did anything.
    fn hit(self, hit: Hit) -> bool {
        // SAFETY: a hit's record and what it names are live.
        unsafe {
            let part = self.part(hit.name());
            let id = hit.initiator().map_or(UNCOUNTED, |initiator| read(initiator.id()));
            let damage = (1.0 - self.invulnerable()) * read(hit.raw.damage());

            let mut dealt = DealingHit::new(self.thread, hit.raw, self.owner(), damage);
            hand_kill::on_hit(&mut dealt);
            medical::hit(&mut dealt);
            technical::blast_drill(&mut dealt);
            srp_modifiers::blast_hit(&mut dealt);

            let damage = part.hit(hit, id, dealt.damage(), read(hit.raw.piercing()));
            if let Some(bullet) = hit.bullet() {
                let most = read(bullet.dealt());
                bullet.dealt().write(if most > damage { most } else { damage });
            }
            self.tell_hurt(hit, damage);
            if damage > 0.0 {
                self.raw.protector().last_hit().write(hit.now.0);
            }
            damage > 0.0
        }
    }

    /// Who listens to hits of a kind, or to all, hears of one.
    fn tell_hurt(self, hit: Hit, damage: f32) {
        const ALL: u32 = HitKind::ALL.len() as u32;
        // SAFETY: `of`'s contract; who is in a list is a live object. The next one is read once this one was told.
        unsafe {
            for listeners in [self.raw.hurt_listeners(), self.raw.later_hurt_listeners()] {
                let mut at = listeners.first();
                while let Some(listener) = at {
                    let kind = read(listener.kind());
                    if kind == hit.kind as u32 || kind == ALL {
                        raw::engine_tell_hurt(Some(listener.hears()), hit.name(), damage, hit.now.0, hit.initiator());
                    }
                    at = listener.next();
                }
            }
        }
    }

    /// What the match knows of the player of a place.
    ///
    /// # Safety
    /// Its players are in a match, `place` one of its places.
    unsafe fn standing(self, place: u8) -> Standing {
        // SAFETY: the caller's.
        unsafe {
            let shared = self.owner().world_core().and_then(|core| core.statistics()).expect("hit: a match's players").shared();
            let options = shared.options().expect("hit: a match's options");
            Standing {
                behind: read(shared.players().at(usize::from(place)).newbee()),
                played: read(options.first_place().at(usize::from(place)).played()),
            }
        }
    }
}

impl Hits {
    /// What a hit of an id still does; none when a hit of the same bullet did as much before.
    fn count(self, id: u32, damage: f32) -> Option<f32> {
        // SAFETY: places of the vector.
        unsafe {
            if let Some(before) = (0..self.len()).map(|at| self.at(at)).find(|before| read(before.id()) == id) {
                let counted = once_more(damage, read(before.damage()))?;
                before.damage().write(counted.most);
                return Some(counted.damage);
            }
            if self.len() == Hits::MOST {
                for later in 1..Hits::MOST {
                    let (to, from) = (self.at(later - 1), self.at(later));
                    to.id().write(read(from.id()));
                    to.damage().write(read(from.damage()));
                }
                self.0.set_hits_end(Some(self.at(Hits::MOST - 1)));
            }
            self.add(id, damage);
        }
        Some(damage)
    }
}

impl Part<'_> {
    /// What a hit does to the part, and to those that share what hits it. What was left of its damage.
    fn hit(self, hit: Hit, id: u32, damage: f32, piercing: f32) -> f32 {
        let kind = self.hit_kind(hit.kind);
        let damage =
            if medical::dose_in_flight(self.thread) { damage } else { self.reduced(hit, kind, damage, piercing) };
        let left = if id == UNCOUNTED { Some(damage) } else { self.hits().count(id, damage) };
        let Some(damage) = left else { return 0.0 };
        // SAFETY: a part's config is live.
        if unsafe { read(kind.routes_only()) } == 0 {
            self.wound(hit, kind, damage);
        }
        self.pass_on(hit, kind, id, damage);
        damage
    }

    /// What protections, armour and skills leave of a hit.
    fn reduced(self, hit: Hit, kind: raw::PartHitKind, damage: f32, piercing: f32) -> f32 {
        let owner = self.body().owner();
        let incoming = self.incoming(hit, damage);
        // SAFETY: `of`'s contract, of a hit that is dealt now.
        let (mut damage, mut piercing) =
            unsafe { artefact_skills::shared_protection(self.thread, self.raw, hit.raw, incoming, piercing) };
        // SAFETY: `of`'s contract; who protects the part is a live object, which changes the locals it is given before it
        // returns. The next one is read after that.
        unsafe {
            let mut at = self.raw.protectors().first();
            while let Some(protector) = at {
                if read(protector.on_hit().target()) != 0 {
                    raw::engine_change_hit(Some(protector.on_hit()), Some(hit.raw), &raw mut damage, &raw mut piercing);
                }
                at = protector.next();
            }
            let armour = artefact_skills::isolation(owner, read(kind.armour()), hit.kind);
            damage = through_armour(damage, armour, piercing);
            let mut at = self.raw.protectors().first();
            while let Some(protector) = at {
                if read(protector.on_wound().target()) != 0 {
                    raw::engine_change_wound(Some(protector.on_wound()), Some(hit.raw), &raw mut damage);
                }
                at = protector.next();
            }
            let armed = self.body().raw.protector().second_chance();
            if read(armed) != 0
                && let Some(left) = hit::second_chance(damage, self.health(), &self.kit())
            {
                damage = left;
                armed.write(0);
            }
        }
        if hit.kind.is_anomalous()
            && let Some(left) = hit::friendly_anomaly(damage, self.health(), &self.kit())
        {
            damage = left;
        }
        damage
    }

    /// What the victim's modifiers and the two players' standings make of a hit before all else.
    fn incoming(self, hit: Hit, mut damage: f32) -> f32 {
        let (body, owner) = (self.body(), self.body().owner());
        if hit.kind.is_anomalous() {
            damage = self.kit().applied(Modifier::AnomalyDamage, damage);
        }
        if hit.initiator().is_none() {
            return damage;
        }
        // SAFETY: `of`'s contract; a hit with an initiator is a match's, dealt by one of its places.
        unsafe {
            if read(owner.damage_zones()) > 0 || technical_smoke::anomaly_zones(owner, hit.now) {
                damage = self.kit().applied(Modifier::IncomingWeaponDamageInAnomaly, damage);
            }
            handicapped(damage, body.standing(read(owner.place())), body.standing(hit.attacker()))
        }
    }

    /// The part takes a hit itself: its health, what follows from that, and what is played and told.
    fn wound(self, hit: Hit, kind: raw::PartHitKind, damage: f32) {
        // SAFETY: `of`'s contract; an effect of the part's config is live, and who listens is a live object.
        unsafe {
            if damage > 0.0 {
                let left = self.health().hurt(damage).now;
                medical::refresh_pool(self.thread, Some(self.raw));
                let left = if technical::bear_trap(self.raw, hit.raw) { 0.0 } else { left };
                self.raw.health().write(left);
                self.raw.previous_health().write(left);
                self.raw.hit_time().write(hit.now.0);
            }
            self.begin_affects(hit.now);
            self.play(hit.now);
            self.slow();
            if let Some(resource) = kind.resource()
                && kind.effect().cell().is_none_or(|cell| read(cell.target()) == 0)
            {
                let mut effect = OwnedEffect::emit(self.thread, resource, None);
                raw::engine_remember_effect(effect.effect(), Some(kind));
                let owner = self.body().owner();
                effect.play(owner, hit.now.0, owner.effect_calculator());
            }
            for listener in successors(self.raw.first_listener(), |listener| listener.next()) {
                if read(listener.wounded().target()) != 0 {
                    raw::engine_tell_wounded(Some(listener.wounded()), hit.name(), damage);
                }
            }
        }
    }

    /// The affects of each threshold it is under begin, those that it does not have and nobody refuses.
    fn begin_affects(self, now: GameTime) {
        for threshold in self.thresholds() {
            // SAFETY: a part's config is live, and a body has a duration for each affect.
            unsafe {
                if !self.health().is_under(read(threshold.share())) {
                    continue;
                }
                for at in 0..read(threshold.affect_count()) as usize {
                    let affect = Affect::at(read(threshold.affects().add(at))).expect("body: an affect's number");
                    if self.affects().iter().any(|has| has.kind == affect) || self.refuses(affect) {
                        continue;
                    }
                    self.tell(affect, Change::Begins, now);
                    let lasts = read(self.body().raw.affect_durations().add(affect as usize)).wrapping_mul(1000);
                    self.affects().add(Ailment { kind: affect, until: now.after(lasts).0 });
                }
            }
        }
    }

    /// Whether one of those who protect it keeps an affect from it.
    fn refuses(self, affect: Affect) -> bool {
        // SAFETY: as `reduced`.
        successors(unsafe { self.raw.protectors().first() }, |protector| unsafe { protector.next() }).any(|protector| unsafe {
            read(protector.refuses().target()) != 0
                && raw::engine_refuse_affect(Some(protector.refuses()), self.name(), affect as u32) != 0
        })
    }

    /// Other parts take their shares of it. Nobody dealt those, and no armour is pierced.
    fn pass_on(self, hit: Hit, kind: raw::PartHitKind, id: u32, damage: f32) {
        // SAFETY: a part's config is live, and the parts in it are the same body's.
        unsafe {
            for route in (0..read(kind.route_count()) as usize).map(|at| kind.routes().at(at)) {
                let share = read(route.share());
                if share > 0.0 {
                    let (part, damage) = (Part::of(route.part(), self.thread), share * damage);
                    let told = Told {
                        time: hit.now.0,
                        attacker: NOBODY,
                        name: part.name(),
                        kind: read(kind.kind()),
                        damage,
                        piercing: 0.0,
                        initiator: None,
                        position: [0.0; 3],
                        direction: 0,
                        item: None,
                    };
                    let mut record = raw::HitInfoStorage::zeroed();
                    part.hit(Hit::new(record.handle(), &told), id, damage, 0.0);
                }
            }
        }
    }
}

/// A player as a hit finds them.
#[derive(Clone, Copy)]
struct Victim<'t> {
    raw: raw::Player,
    thread: &'t Thread,
}

impl Victim<'_> {
    /// A hit on a player who lives and is vulnerable.
    fn hit(self, hit: Hit) {
        // SAFETY: a player the game deals a hit to is live, and so is what the hit names.
        unsafe {
            if read(self.raw.alive()) == 0 || read(self.raw.pending_death()) != 0 {
                return;
            }
            let body = Body::of(self.raw.damage_model(), self.thread);
            if body.invulnerable() >= 1.0 {
                return;
            }
            let mut before = [0.0; u8::MAX as usize];
            for (before, part) in before.iter_mut().zip(body.parts()) {
                *before = part.health().now;
            }
            let pain = body.part(c"pain".as_ptr().cast());
            let pain_before = pain.health().now;
            let bullet = hit.bullet();
            let first = bullet.is_some_and(|bullet| read(bullet.dealt()) == 0.0);
            if !body.hit(hit) {
                return;
            }

            let applied = AppliedHit::new(self.thread, self.raw, hit.kind, hit.now);
            drug_interrupt::on_hit(&applied);
            breath_hit::on_hit(&applied);
            self.stop(hit, bullet.filter(|_| first));
            self.tell_zones(read(hit.raw.damage()));

            let lost = before.iter().zip(body.parts()).fold(0.0, |most, (before, part)| {
                let lost = before - part.health().now;
                if most > lost { most } else { lost }
            });
            raw::engine_tell_hit(
                Some(self.raw),
                hit.now.0,
                u32::from(hit.attacker()),
                u32::from(read(self.raw.place())),
                lost,
                pain_before - pain.health().now,
                bullet,
                u32::from(first),
            );
            if read(self.raw.pending_death()) != 0 {
                self.die(hit, bullet);
            }
        }
    }

    /// A grenade, and a bullet with the first of its hits that does anything, slows its victim and tires them.
    fn stop(self, hit: Hit, first_of: Option<raw::Bullet>) {
        // SAFETY: as `hit`; a bullet has its ammunition's numbers.
        unsafe {
            let Some(item) = hit.item() else { return };
            if let Some(grenades) = technical::grenade_set(item) {
                let mut splash = raw::SplashParametersStorage::zeroed();
                raw::engine_splash_parameters(Some(grenades), Some(splash.handle()), hit.initiator());
                self.slow(hit.now, read(splash.handle().stopping()));
                self.tire(read(splash.handle().stamina()));
            }
            if let (Some(bullet), Some(weapon)) = (first_of, weapon(item)) {
                let ammo = bullet.ammo().expect("hit: a bullet's ammunition");
                self.slow(hit.now, read(weapon.stopping_power()) * read(ammo.stopping_power()));
                self.tire(read(weapon.stamina_damage()) * read(ammo.stamina_damage()));
            }
        }
    }

    fn slow(self, now: GameTime, by: f32) {
        // SAFETY: as `hit`; the list copies the entry.
        unsafe {
            let mut entry = raw::RecentHitStorage::zeroed();
            entry.handle().time().write(now.0);
            entry.handle().stopping().write(by);
            raw::engine_remember_hit(Some(self.raw.recent_hits()), Some(entry.handle()));
        }
    }

    fn tire(self, by: f32) {
        // SAFETY: as `hit`: the kit in use of a live player.
        let kit = unsafe { KitModifiers::of(medical::kit_modifiers(self.raw).expect("hit: a player's kit"), self.thread) };
        // SAFETY: a live player's own.
        unsafe { stamina::spend(self.raw.stamina(), self.thread, kit.applied(Modifier::StaminaLossOnHit, by)) };
    }

    /// The anomalies that a player is in hear of what hits them.
    fn tell_zones(self, damage: f32) {
        const HIT: u32 = 5;
        // SAFETY: as `hit`; a zone leaves the player's list before it goes.
        unsafe {
            let (first, end) = (self.raw.subscribers(), self.raw.subscribers_end());
            let count = first.zip(end).and_then(|(first, end)| end.index_from(first)).unwrap_or(0);
            for zone in first.into_iter().flat_map(|first| (0..count).map(move |at| first.at(at))) {
                raw::engine_tell_zone(zone.subscriber(), Some(self.raw.player_game_object()), HIT, damage);
            }
        }
    }

    fn die(self, hit: Hit, bullet: Option<raw::Bullet>) {
        const KILLED: u32 = 1;
        // SAFETY: as `hit`; the rules read the two places before they return.
        unsafe {
            let mut event = raw::KillEventStorage::zeroed();
            event.handle().killer().write(hit.attacker());
            event.handle().victim().write(read(self.raw.place()));
            raw::engine_rules_on_event(self.raw.world_core(), KILLED, Some(event.handle()));
            raw::engine_tell_killed(
                Some(self.raw),
                hit.now.0,
                u32::from(hit.attacker()),
                hit.name(),
                hit.item(),
                bullet,
            );
        }
    }
}

/// `base_player::hit`: a bullet's, on a bone.
pub fn on_bone(ctx: &mut Context<'_>) {
    use site::player_hit_bone as at;
    // SAFETY: at its start ECX is a live player's hit receiver and the hit is on the stack; the player's hit model has a part
    // for the bone.
    unsafe {
        let told = at::arguments(ctx).expect("hit: its arguments");
        let victim = Victim { raw: at::receiver(ctx).expect("hit: whom").player(), thread: ctx.thread() };
        let parts = victim.raw.hit_model().and_then(|model| model.parts()).expect("hit: a player's hit model");
        let told = Told {
            time: read(told.time()),
            attacker: read(told.attacker().expect("hit: whose bullet").place()),
            name: parts.at(read(told.bone()) as usize).name(),
            kind: read(told.kind()),
            damage: read(told.damage()),
            piercing: read(told.piercing()),
            initiator: told.initiator(),
            position: floats(told.position()),
            direction: read(told.direction()),
            item: told.item(),
        };
        let mut record = raw::HitInfoStorage::zeroed();
        victim.hit(Hit::new(record.handle(), &told));
    }
}

/// `base_player::hit`: a blast's, an anomaly's or a fall's, on a part.
pub fn on_part(ctx: &mut Context<'_>) {
    use site::player_hit_part as at;
    // SAFETY: at its start ECX is a live player's hit receiver and the hit is on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("hit: its arguments");
        let victim = Victim { raw: at::receiver(ctx).expect("hit: whom").player(), thread: ctx.thread() };
        let told = Told {
            time: read(told.time()),
            attacker: told.attacker().map_or(NOBODY, |attacker| read(attacker.place())),
            name: told.part().expect("hit: which part").name(),
            kind: read(told.kind()),
            damage: read(told.damage()),
            piercing: read(told.piercing()),
            initiator: told.initiator(),
            position: [0.0; 3],
            direction: 0,
            item: told.item(),
        };
        let mut record = raw::HitInfoStorage::zeroed();
        victim.hit(Hit::new(record.handle(), &told));
    }
}

/// A fall's hit on a leg.
///
/// # Safety
/// `player` is live, on the thread that ticks them.
pub(in crate::vostok) unsafe fn fall(player: raw::Player, thread: &Thread, leg: &CStr, damage: f32) {
    // SAFETY: the caller's.
    unsafe {
        let hit = OwnHit { part: leg, kind: HitKind::Blunt, damage, piercing: 0.0, item: None };
        hit.on(player, thread, read(player.time()));
    }
}

/// Who wants to die shoots themselves in the head with their first gun.
///
/// # Safety
/// As [`fall`]'s.
pub(in crate::vostok) unsafe fn suicide(player: raw::Player, thread: &Thread, now: u32) {
    // SAFETY: the caller's.
    unsafe {
        let slots = KitSlots::of_player(player, thread).expect("hit: what they have");
        let item = slots.item(slot_of(Gun::First));
        OwnHit { part: c"brain", kind: HitKind::Ranged, damage: 1.0, piercing: 1.0, item }.on(player, thread, now);
    }
}

/// A hit of a player's own doing.
struct OwnHit<'a> {
    part: &'a CStr,
    kind: HitKind,
    damage: f32,
    piercing: f32,
    item: Option<raw::Item>,
}

impl OwnHit<'_> {
    /// # Safety
    /// As [`fall`]'s.
    unsafe fn on(self, player: raw::Player, thread: &Thread, now: u32) {
        // SAFETY: the caller's.
        unsafe {
            let told = Told {
                time: now,
                attacker: read(player.place()),
                name: self.part.as_ptr().cast(),
                kind: self.kind as u32,
                damage: self.damage,
                piercing: self.piercing,
                initiator: None,
                position: [0.0; 3],
                direction: 0,
                item: self.item,
            };
            let mut record = raw::HitInfoStorage::zeroed();
            Victim { raw: player, thread }.hit(Hit::new(record.handle(), &told));
        }
    }
}

/// # Safety
/// `protector` is a live player's body's.
unsafe fn kit(protector: raw::PlayerDamageProtector, thread: &Thread) -> KitModifiers<'_> {
    // SAFETY: the caller's.
    unsafe {
        let owner = Body::of(protector.model(), thread).owner();
        KitModifiers::of(medical::kit_modifiers(owner).expect("body: a player's kit"), thread)
    }
}

/// The body's own protection of its infection: a skill's.
pub fn on_infection(ctx: &mut Context<'_>) {
    use site::player_hit_infection as at;
    // SAFETY: at toxic_damage_listener's start ECX is a live player's and the damage on the stack is its caller's to change.
    unsafe {
        let damage = at::arguments(ctx).and_then(|told| told.damage()).expect("hit: its damage").value();
        let kit = kit(at::protector(ctx).expect("hit: whose protection"), ctx.thread());
        damage.write(kit.applied(Modifier::ToxicDamage, read(damage)));
    }
}

/// The body's own protection of its pain: a skill's.
pub fn on_pain(ctx: &mut Context<'_>) {
    use site::player_hit_pain as at;
    // SAFETY: as `on_infection`, at pain_after_hit_listener's start; the hit is on the stack too.
    unsafe {
        let told = at::arguments(ctx).expect("hit: its arguments");
        let damage = told.damage().expect("hit: its damage").value();
        let protector = at::protector(ctx).expect("hit: whose protection");
        let (now, last) = (read(told.hit().expect("hit: which").time()), read(protector.last_hit()));
        let kit = kit(protector, ctx.thread());
        damage.write(hit::pain_after_hit(read(damage), GameTime(now), GameTime(last), &kit));
    }
}
