//! A bullet on its way, for patch 495 (bullet_flight). Its rows are the match's state (`bullet_manager` takes them out for
//! the flight and puts them back). It flies by its gun's and its round's rows of the match's setup, which it holds the ids of
//! since its shot. What its shell names of the game for who reads it there (its shooter's player, a live gun of its config,
//! the round's data) is found for the flight, with no walk of an inventory; the shell is written before anything of the
//! game is called with it.

use core::cell::Cell;

use engine_math::{GameTime, Vec3};
use game_core::bullet::{Barrel, Bullet, Falloff, Look, Mark, Met, Ricochet, Round, Side, Stretch, Surface, Wave};
use match_state::bullets as rows;
use match_state::bounds::SLOTS;
use match_state::setup::{Fires, RoundMake, Strike};

use super::bullet::{BulletDecal, BulletRay};
use super::bullet_manager::Bullets;
use super::cell::GameCell;
use super::console;
use super::hit_marker::Pierce;
use super::hook::Thread;
use super::questions::RayHit;
use super::ray_test::RayTest;
use super::world::{floats, read};
use super::{match_host, match_setup, medical, trig};
use crate::raw;

/// What tells a material or a tracer that there is none.
pub(super) const NONE: u16 = u16::MAX;

/// The kind of number a blow's damage goes through in its shooter's kit: `melee_damage`, 3Bh of the game's 68
/// (`weapon::damage` 0x2E1D20).
const MELEE_DAMAGE: u32 = 0x3B;
const _: () = assert!(game_core::modifiers::Modifier::MeleeDamage as u32 == MELEE_DAMAGE);

/// What a bullet in the air flies by, and what its shell names of the game.
#[derive(Clone, Copy)]
pub(super) struct Bound {
    /// Its shooter, as hits are told of.
    pub(super) owner: Option<raw::BulletOwner>,
    /// Whom it does not hit: its shooter's player.
    pub(super) ignored: Option<raw::CollisionOwner>,
    /// Its shooter's player now, whose kit a blow's damage goes through.
    pub(super) player: Option<raw::Player>,
    /// A live gun of its config, and the data of its round there: what who takes a hit reads of them in place.
    pub(super) item: raw::Item,
    pub(super) ammo: raw::AmmoData,
    /// Its round's material.
    pub(super) material: Option<raw::GameMaterial>,
    /// Its round as its gun fires it, and what a hit of it does: the setup's rows.
    pub(super) fires: Fires,
    pub(super) round: Round,
    pub(super) strike: Strike,
}

impl Bound {
    /// What the bullet of these rows flies by, and what it names of the game now: the setup's rows of its config, the
    /// player of its shooter's place, a live gun of its config. None when its config was never bound, its shooter's place
    /// has no player, or no gun of its config is live any more: such a bullet is not flown.
    ///
    /// # Safety
    /// `manager` is a live match's, on its thread.
    pub(super) unsafe fn of(manager: raw::BulletManager, thread: &Thread, whole: &rows::Bullet) -> Option<Bound> {
        let config = whole.config?;
        let (fired, live) = match_host::with(thread, |host| {
            let bullets = host.bullets();
            (bullets.setup.fired(config.round), bullets.guns.of(config.gun))
        });
        let fired = fired.expect("bullet: its round's row of the match's setup");
        // SAFETY: the caller's; the players the game's own lookup gives.
        unsafe {
            let player = raw::engine_bullet_player(manager.engine(), u32::from(whole.origin.shooter.wire()))?;
            let gun = match live {
                Some(gun) => gun,
                None => match_setup::live_gun(thread, manager, player, &whole.origin, config.gun)?,
            };
            let ammo = ammo_of(gun, fired.fires, whole.origin.ammunition);
            Some(Bound::with(manager, Some(player), gun, ammo, fired))
        }
    }

    /// # Safety
    /// All are alive, and `manager` the live match's.
    pub(super) unsafe fn with(
        manager: raw::BulletManager,
        player: Option<raw::Player>,
        gun: raw::Weapon,
        ammo: raw::AmmoData,
        fired: RoundMake,
    ) -> Bound {
        // SAFETY: the caller's.
        unsafe {
            Bound {
                owner: player.map(|player| player.bullet_owner()),
                ignored: player.map(|player| player.collision_owner()),
                player,
                item: gun.inventory_item(),
                ammo,
                material: material(manager, fired.strike.material),
                fires: fired.fires,
                round: fired.round,
                strike: fired.strike,
            }
        }
    }

    /// The most its damage is, and the least it falls to: the setup's, a blow's through its shooter's kit as it is now
    /// (`weapon::damage` 0x2E1CF0, `weapon::min_damage` 0x2E1C80, which read the gun's user's).
    fn damage(&self, base: f32) -> f32 {
        match self.fires {
            Fires::Round(_) => base,
            Fires::Blow => {
                let player = self.player.expect("bullet: a blow's shooter");
                let modifiers = medical::kit_modifiers(player).expect("bullet: a blow's shooter's kit");
                // SAFETY: a live player's kit's modifiers, which the game's own only reads.
                unsafe { raw::engine_apply_modifier(Some(modifiers), MELEE_DAMAGE, base, 1.0) }
            }
        }
    }
}

/// The stack at a rank of a live gun's list, with its ammunition's kind: the item in the slot the list names there, in
/// the inventory the gun is in (as `weapon_core::ammo_by_ordinal` 0x2E2750 finds it). None past the list, or with no
/// stack in that slot.
///
/// # Safety
/// `gun` is alive.
pub(super) unsafe fn stack_of(gun: raw::Weapon, rank: u8) -> Option<(u16, raw::AmmoData)> {
    // SAFETY: the caller's; the list has `ammo_count` slots, each an inventory's slot's number.
    unsafe {
        if rank >= read(gun.ammo_count()) {
            return None;
        }
        let slot = read(gun.ammo_slots()?.at(usize::from(rank)).slot()) as usize;
        let item = gun.inventory_item().inventory().filter(|_| slot < SLOTS)?.slots().at(slot).item()?;
        Some((read(item.entry()?.dict_id()), item.ammo_data()))
    }
}

/// The data of what a live gun fires as `fires`, for a bullet's shell: the gun's own blow's, or that of a stack of the
/// kind in its list now, the one at `rank` (where it was at the shot) before any other. With no such stack there any
/// more (its user took another gun into the slot since, and its stacks with it), the blow's, as patch 495 answers a rank
/// past the list.
///
/// # Safety
/// `gun` is alive.
pub(super) unsafe fn ammo_of(gun: raw::Weapon, fires: Fires, rank: u8) -> raw::AmmoData {
    let Fires::Round(kind) = fires else {
        // SAFETY: the caller's.
        return unsafe { gun.blow() };
    };
    // SAFETY: the caller's.
    unsafe {
        let of_kind = |rank| stack_of(gun, rank).filter(|(stack, _)| *stack == kind);
        let listed = of_kind(rank).or_else(|| (0..read(gun.ammo_count())).find_map(of_kind));
        listed.map_or(gun.blow(), |(_, data)| data)
    }
}

/// A bullet's rows as the rule counts with them.
pub(super) fn state(whole: &rows::Bullet) -> Bullet {
    let rows::Bullet { flight, here, power, origin, .. } = whole;
    Bullet {
        stretch: Stretch { start: flight.start, velocity: flight.velocity, drag: flight.drag },
        born: flight.born,
        life: flight.life_time,
        position: here.position,
        velocity: here.velocity,
        flown: flight.flown,
        damage: power.damage,
        pierce: power.pierce,
        falloff: Falloff { most: power.max_damage_speed, least: power.min_damage_speed },
        turns: u32::from(origin.trajectory_changes),
        ricochets: origin.ricochets,
    }
}

/// Makes a bullet's rows what the rule left of it. A bullet has at most 30 stretches (`game_core::bullet`), which a
/// world's byte holds.
pub(super) fn put(whole: &mut rows::Bullet, state: &Bullet) {
    whole.flight.start = state.stretch.start;
    whole.flight.velocity = state.stretch.velocity;
    whole.flight.drag = state.stretch.drag;
    whole.flight.born = state.born;
    whole.flight.life_time = state.life;
    whole.flight.flown = state.flown;
    whole.here.position = state.position;
    whole.here.velocity = state.velocity;
    whole.power.damage = state.damage;
    whole.power.pierce = state.pierce;
    whole.power.max_damage_speed = state.falloff.most;
    whole.power.min_damage_speed = state.falloff.least;
    whole.origin.trajectory_changes = state.turns as u8;
    whole.origin.ricochets = state.ricochets;
}

/// Writes a bullet's shell: every field the game's layout has of it but the tracer's number, which is the game's own.
///
/// # Safety
/// `shell` is one of the shells; `bound` and `surface` are alive, and `manager` the live match's.
pub(super) unsafe fn publish(
    shell: raw::Bullet,
    whole: &rows::Bullet,
    bound: &Bound,
    surface: Option<raw::GameMaterial>,
    now: u32,
    manager: raw::BulletManager,
) {
    let rows::Bullet { flight, here, power, origin, .. } = whole;
    // SAFETY: the caller's.
    unsafe {
        shell.vtable().write(raw::image::BULLET_VTABLE);
        shell.id().write(origin.id);
        shell.set_shooter(bound.owner);
        shell.set_weapon_item(Some(bound.item));
        write(shell.position(), here.position);
        write(shell.velocity(), here.velocity);
        write(shell.start(), flight.start);
        write(shell.start_velocity(), flight.velocity);
        shell.set_ammo(Some(bound.ammo));
        shell.set_manager(Some(manager));
        shell.set_material(bound.material);
        shell.set_surface(surface);
        shell.set_ignored(bound.ignored);
        shell.dealt().write(power.max_damage_dealt);
        shell.stance().write(i32::from(origin.stance) as u32);
        shell.born().write(flight.born.0);
        shell.now().write(now);
        shell.life().write(flight.life_time);
        shell.flown().write(flight.flown);
        shell.drag().write(flight.drag);
        shell.damage().write(power.damage);
        shell.pierce().write(power.pierce);
        shell.most_speed().write(power.max_damage_speed);
        shell.least_speed().write(power.min_damage_speed);
        shell.quiet().write(origin.pellet);
        shell.segment().write(u32::from(origin.trajectory_changes));
        shell.ricochets().write(origin.ricochets);
    }
}

/// The bullet whose hit is being taken, and the most its hits did to a body: who takes the hit says it through here, since
/// a bullet's rows are its flight's alone while it flies.
#[derive(Clone, Copy)]
struct Hitting {
    shell: u32,
    dealt: f32,
}

static HITTING: GameCell<Option<Hitting>> = GameCell::new(None);

fn hitting(thread: &Thread, bullet: raw::Bullet) -> Hitting {
    let hitting = HITTING.get(thread).filter(|hitting| hitting.shell == bullet.address());
    hitting.expect("bullet: a hit of a bullet that is not the one that flies")
}

/// The most the hits of the bullet that flies did to a body so far, 0 before the first.
pub(super) fn dealt(thread: &Thread, bullet: raw::Bullet) -> f32 {
    hitting(thread, bullet).dealt
}

/// A hit of the bullet that flies did this much to a body: the most so far.
pub(super) fn deals(thread: &Thread, bullet: raw::Bullet, damage: f32) {
    let hitting = hitting(thread, bullet);
    HITTING.set(thread, Some(Hitting { dealt: damage, ..hitting }));
    // SAFETY: the shell of the bullet that flies, which who else takes the hit reads the number from.
    unsafe { bullet.dealt().write(damage) };
}

/// # Safety
/// `at` is a float3.
pub(super) unsafe fn vector(at: *mut f32) -> Vec3 {
    // SAFETY: the caller's.
    Vec3::from_array(unsafe { floats(at) })
}

/// # Safety
/// `at` is a float3.
unsafe fn write(at: *mut f32, value: Vec3) {
    // SAFETY: the caller's.
    unsafe { at.cast::<[f32; 3]>().write_unaligned(value.to_array()) };
}

/// What a gun changes of the rounds of its list.
///
/// # Safety
/// `gun` is alive.
pub(super) unsafe fn barrel(gun: raw::Weapon) -> Barrel {
    // SAFETY: the caller's.
    unsafe {
        Barrel {
            pierce: read(gun.bullet_pierce()),
            least: read(gun.least()),
            falls_from: read(gun.falls_from()),
            falls_to: read(gun.falls_to()),
        }
    }
}

/// A round as this gun fires it.
///
/// # Safety
/// Both are alive.
pub(super) unsafe fn round(gun: raw::Weapon, ammo: raw::AmmoData) -> Round {
    // SAFETY: the caller's.
    unsafe {
        let barrel = if ammo == gun.blow() { Barrel::BLOW } else { barrel(gun) };
        let own = Round {
            drag: read(ammo.drag()),
            pierce: read(ammo.pierce()),
            least_pierce: read(ammo.pierce()) * read(ammo.least()),
            scatter: read(ammo.scatter()),
            ricochet: Ricochet {
                angle: read(ammo.ricochet_angle()),
                chance: read(ammo.ricochet_chance()),
                scatter: read(ammo.ricochet_scatter()),
            },
            reach: read(ammo.reach()),
            falls_from: read(ammo.falls_from()),
            falls_to: read(ammo.falls_to()),
        };
        own.from(&barrel)
    }
}

/// The material of an id.
///
/// # Safety
/// The manager is alive.
pub(super) unsafe fn material(manager: raw::BulletManager, id: u16) -> Option<raw::GameMaterial> {
    // SAFETY: the caller's; the materials are the match's, a place for every id but `NONE`.
    unsafe {
        let all = manager.materials().expect("bullet: the match's materials");
        let own = if id == NONE { None } else { all.materials().at(usize::from(id)).material() };
        own.or_else(|| all.default_material())
    }
}

/// The material of what a ray met.
///
/// # Safety
/// The manager is alive, and what was met is in its world.
pub(super) unsafe fn met_material(manager: raw::BulletManager, met: &RayHit) -> raw::GameMaterial {
    // SAFETY: the caller's.
    unsafe {
        let id = raw::engine_triangle_material(met.object, met.part, u32::from(met.is_child));
        material(manager, id).expect("bullet: a material")
    }
}

/// The ray of a bullet, and what it meets: the level's hittable parts and the hit models.
const RAY_GROUP: u32 = 0x10;
const RAY_MASK: u32 = 0x48;
/// Whom marks are kept for, and how many of each.
const PLACES: usize = 20;
const MARKS: usize = 32;

/// A bullet on its way, and the match around it. Its rows are here while it flies.
pub struct Flying<'t> {
    shell: raw::Bullet,
    whole: Cell<rows::Bullet>,
    /// What it struck last, as the game has it: a world's byte says less (a material's low byte, and 0 for none).
    surface: Cell<Option<raw::GameMaterial>>,
    /// The time it flies on to.
    now: Cell<u32>,
    bound: Bound,
    bullets: Bullets<'t>,
    manager: raw::BulletManager,
    physics: raw::BulletPhysicsWorld,
    thread: &'t Thread,
}

/// What a bullet met.
#[derive(Clone, Copy)]
pub struct Struck {
    hit: RayHit,
    object: raw::HitObject,
    /// Whom hits on it are told to.
    receiver: Option<raw::CollisionOwner>,
}

impl Struck {
    /// Whether it is somebody's or something's that hits are told to.
    pub fn takes_hits(&self) -> bool {
        self.receiver.is_some()
    }
}

/// Of an angle of any size.
pub fn wave(angle: f32) -> Wave {
    // SAFETY: the game's own, which only compute.
    let (sin, cos) = unsafe {
        (trig::sin(angle).unwrap_or_else(|| raw::engine_sin(angle)), trig::cos(angle).unwrap_or_else(|| raw::engine_cos(angle)))
    };
    Wave { sin, cos }
}

impl<'t> Flying<'t> {
    /// # Safety
    /// `shell` is the shell of the bullet whose rows `whole` is, a bullet of `manager`'s; all that `bound` and `surface`
    /// name is alive while this is.
    pub(super) unsafe fn of(
        shell: raw::Bullet,
        whole: rows::Bullet,
        bound: Bound,
        surface: Option<raw::GameMaterial>,
        manager: raw::BulletManager,
        thread: &'t Thread,
    ) -> Flying<'t> {
        // SAFETY: this function's contract.
        unsafe {
            let physics = manager.physics().expect("bullet: a match's physics world");
            let bullets = Bullets::of(manager, thread);
            let now = bullets.head(|head| head.time.0);
            Flying { shell, whole: Cell::new(whole), surface: Cell::new(surface), now: Cell::new(now), bound, bullets, manager, physics, thread }
        }
    }

    /// Notes the time it flies on to.
    pub fn flies_to(&self, now: GameTime) {
        self.now.set(now.0);
    }

    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    /// Its rows as they are now.
    pub(super) fn rows(&self) -> rows::Bullet {
        self.whole.get()
    }

    pub fn state(&self) -> Bullet {
        state(&self.whole.get())
    }

    /// Keeps it as it is now: in its rows, and in its shell for whoever of the game reads it next.
    pub fn keep(&self, state: &Bullet) {
        let mut whole = self.whole.get();
        put(&mut whole, state);
        self.whole.set(whole);
        // SAFETY: a `Flying`'s are alive, and its shell its own.
        unsafe { publish(self.shell, &whole, &self.bound, self.surface.get(), self.now.get(), self.manager) };
    }

    pub fn round(&self) -> Round {
        self.bound.round
    }

    pub fn gravity(&self) -> Vec3 {
        // SAFETY: as in `round`.
        unsafe { vector(self.manager.gravity()) }
    }

    /// What a wall's armour is divided by for it (patches 317 and 342).
    pub fn walls(&self) -> f32 {
        self.bound.strike.walls
    }

    pub fn damage(&self) -> f32 {
        self.bound.damage(self.bound.strike.damage)
    }

    pub fn least_damage(&self) -> f32 {
        self.bound.damage(self.bound.strike.least)
    }

    /// The next of the match's own chance.
    pub fn draw(&self) -> f32 {
        self.bullets.draw()
    }

    /// Whether the place is in the world.
    pub fn holds(&self, place: Vec3) -> bool {
        // SAFETY: as in `round`.
        let [x0, y0, z0, x1, y1, z1] = unsafe { floats(self.physics.bounds()) };
        let Vec3 { x, y, z } = place;
        x >= x0 && y >= y0 && z >= z0 && x1 >= x && y1 >= y && z1 >= z
    }

    /// The first thing on its way, by the game's own ray test.
    pub fn asks(&self, look: &Look) -> RayTest<'t> {
        let mut room = RayHit::stored(None);
        let (from, direction) = (look.from.to_array(), look.direction.to_array());
        let requester = self.shell.address() as usize as *const core::ffi::c_void;
        // SAFETY: as in `round`; the world writes the room, which is ours, and only reads the rest.
        unsafe {
            let result = raw::engine_ray_test_of(
                Some(self.physics), Some(room.handle()), from.as_ptr(), direction.as_ptr(), look.length, RAY_GROUP, RAY_MASK,
                requester, 1,
            );
            RayTest::of(self.shell, self.physics, *look, result.and_then(|result| RayHit::read(result)), self.thread)
        }
    }

    /// Its ray with what it met, for our patches.
    pub fn ray(&self, look: &Look, hit: Option<RayHit>) -> BulletRay<'t> {
        // SAFETY: as in `round`; the hit is this tick's.
        unsafe { BulletRay::of(self.shell, *look, hit, self.thread) }
    }

    /// What it met there.
    pub fn met(&self, hit: RayHit) -> Option<Met<Struck>> {
        let object = hit.object?;
        // SAFETY: what a ray met is in the world while the tick is, and so is whose it is.
        let receiver = unsafe { object.user().and_then(|owner| raw::engine_hit_receiver(Some(owner))) };
        let thing = Struck { hit, object, receiver };
        Some(Met { point: Vec3::from_array(hit.point), normal: Vec3::from_array(hit.normal), thing })
    }

    /// What was struck, which the bullet keeps.
    pub fn strikes(&self, thing: &Struck) -> Surface {
        // SAFETY: as in `round` and `met`.
        unsafe {
            let struck = met_material(self.manager, &thing.hit);
            self.surface.set(Some(struck));
            self.shell.set_surface(Some(struck));
            let mut whole = self.whole.get();
            whole.origin.material = read(struck.id()) as u8;
            self.whole.set(whole);
            Surface {
                armour: read(struck.armor()),
                scatter: read(struck.scatter()),
                ricochet: Ricochet {
                    angle: read(struck.ricochet_angle()),
                    chance: read(struck.ricochet_chance()),
                    scatter: read(struck.ricochet_scatter()),
                },
                slows: read(struck.slows()),
            }
        }
    }

    /// Hits it, unless it takes none or is the shooter's own. Whether it is a player.
    ///
    /// Who takes the hit is handed the shell, and says the most the bullet's hits did to a body through [`deals`].
    pub fn hits(&self, thing: &Struck, damage: f32, pierce: f32, side: Side) -> bool {
        let (bullet, bound) = (self.shell, &self.bound);
        // SAFETY: as in `round` and `met`; the receiver only reads the hit, which is ours.
        unsafe {
            let Some(receiver) = thing.receiver.filter(|receiver| Some(*receiver) != bound.ignored) else { return false };
            let mut hit = RayHit::stored(Some(thing.hit));
            let mut whole = self.whole.get();
            HITTING.set(self.thread, Some(Hitting { shell: bullet.address(), dealt: whole.power.max_damage_dealt }));
            raw::engine_receive_hit(
                Some(receiver), self.now.get(), bound.owner, thing.hit.part, bound.strike.kind as u32, damage, pierce,
                Some(bullet), Some(hit.handle()), u32::from(side == Side::Back), Some(bound.item),
            );
            whole.power.max_damage_dealt = hitting(self.thread, bullet).dealt;
            HITTING.set(self.thread, None);
            self.whole.set(whole);
            raw::engine_collision_owner(Some(receiver)).is_some()
        }
    }

    /// That it went through what it struck.
    pub fn pierce(&self, thing: &Struck) -> Option<Pierce> {
        // SAFETY: as in `round`.
        unsafe { Pierce::of(self.shell, thing.receiver.is_some()) }
    }

    /// Pushes a battery that lies there by the speed the bullet lost; nothing else is moved by it.
    pub fn pushes(&self, thing: &Struck, lost: Vec3) {
        // SAFETY: as in `round` and `met`; the body only reads the hit and the push, which are ours.
        unsafe {
            let Some(item) = thing.object.user().and_then(|owner| raw::engine_hit_victory_item(Some(owner))) else { return };
            let push = (lost * self.bound.strike.mass).to_array();
            let mut hit = RayHit::stored(Some(thing.hit));
            raw::engine_push_body(item.body(), push.as_ptr(), Some(hit.handle()));
        }
    }

    /// The end of its trail: `length` metres back along `direction`.
    pub fn trails(&self, direction: Vec3, length: f32) {
        let position = self.whole.get().here.position.to_array();
        // SAFETY: as in `round`; the vectors are copied.
        unsafe {
            raw::engine_update_tracer(Some(self.manager), Some(self.shell), position.as_ptr(), direction.to_array().as_ptr(), length);
        }
    }

    /// What it leaves there, when it is the first time this stretch does.
    pub fn marks(&self, thing: &Struck, direction: Vec3, mark: Mark) -> Option<Marks<'t>> {
        let origin = self.whole.get().origin;
        // SAFETY: as in `round`.
        unsafe {
            let known = marks_of(mark);
            let place = read(self.bound.owner?.place());
            self.manager.engine()?;
            let surface = self.surface.get()?;
            if !is_first(known, place, origin.id, origin.trajectory_changes) {
                return None;
            }
            let round = self.bound.material.expect("bullet: its round's material");
            let materials = self.manager.materials();
            let (first, second) = (u32::from(read(round.id())), u32::from(read(surface.id())));
            let Some(pair) = raw::engine_material_pair(materials, first, second) else {
                self.says_no_pair(round, surface);
                return None;
            };
            Some(Marks {
                bullet: self.shell,
                turns: u32::from(origin.trajectory_changes),
                is_quiet: origin.pellet != 0,
                manager: self.manager,
                pair,
                mark,
                thing: *thing,
                direction: direction.to_array(),
                thread: self.thread,
            })
        }
    }

    /// # Safety
    /// Both are the match's.
    unsafe fn says_no_pair(&self, round: raw::GameMaterial, surface: raw::GameMaterial) {
        let mut line = console::Line::new();
        // SAFETY: the caller's; a material's name is a C string.
        unsafe {
            line.push("material pair not exists [");
            line.push_c(round.name());
            line.push("]-[");
            line.push_c(surface.name());
            line.push("]");
        }
        console::match_warning(self.thread, line.c_str());
    }
}

/// Where marks of this kind were left of late: a world is ticked again after a rollback, and does not leave them twice.
fn marks_of(mark: Mark) -> raw::Shootmarks {
    let kind = match mark {
        Mark::Stops => 0,
        Mark::Glances => 1,
        Mark::Leaves => 2,
        Mark::Enters => 3,
    };
    // SAFETY: the four are the image's, one after the other, each with a list of `PLACES` places with room for `MARKS`.
    unsafe {
        let known = raw::image::shootmarks().at(kind);
        let made = read(known.made());
        if made & 1 == 0 {
            known.made().write(made | 1);
            for place in 0..PLACES {
                let list = known.places().at(place);
                list.set_first(Some(list.room()));
                list.set_end(Some(list.room()));
                list.set_room_end(Some(list.room().at(MARKS)));
            }
        }
        known
    }
}

/// Notes that a stretch of a bullet left its mark, in place of the oldest when there is no room. Whether it is the first
/// time.
///
/// # Safety
/// `known` was made; `place` is a player's.
unsafe fn is_first(known: raw::Shootmarks, place: u8, bullet: u32, turns: u8) -> bool {
    // SAFETY: the caller's; `first..end` are the list's marks, in its room.
    unsafe {
        let list = known.places().at(usize::from(place));
        let first = list.first().expect("bullet: a list of marks");
        let end = list.end().expect("bullet: a list of marks");
        let count = (end.address() - first.address()) as usize / size_of::<u64>();
        let same = (0..count).map(|n| first.at(n)).find(|mark| read(mark.bullet()) == bullet && read(mark.turns()) == turns);
        if let Some(mark) = same {
            let times = read(mark.times()).wrapping_add(1);
            mark.times().write(times);
            return times == 1;
        }
        let count = if count == MARKS {
            for n in 1..MARKS {
                let (to, from) = (first.at(n - 1), first.at(n));
                to.bullet().write(read(from.bullet()));
                to.turns().write(read(from.turns()));
                to.times().write(read(from.times()));
            }
            MARKS - 1
        } else {
            count
        };
        let mark = first.at(count);
        mark.bullet().write(bullet);
        mark.turns().write(turns);
        mark.times().write(1);
        list.set_end(Some(first.at(count + 1)));
        true
    }
}

/// What a bullet leaves where it struck: the two materials' mark, sound and sparks.
pub struct Marks<'t> {
    /// The bullet's shell, for our patches that look at what left the mark.
    bullet: raw::Bullet,
    /// How many stretches are behind the bullet, and whether its hits make no sound.
    turns: u32,
    is_quiet: bool,
    manager: raw::BulletManager,
    pair: raw::MaterialPair,
    mark: Mark,
    thing: Struck,
    direction: [f32; 3],
    thread: &'t Thread,
}

impl<'t> Marks<'t> {
    /// The mark's place among the pair's, the decals' as the sparks'.
    fn number(&self) -> usize {
        match self.mark {
            Mark::Enters => 0,
            Mark::Leaves => 1,
            Mark::Glances => 2,
            Mark::Stops => 3,
        }
    }

    pub fn decal(&self) -> BulletDecal<'t> {
        BulletDecal { bullet: self.bullet, hit: self.thing.hit, thread: self.thread }
    }

    pub fn leave_decal(&self) {
        let (pair, hit) = (Some(self.pair), &self.thing.hit);
        // SAFETY: the pair is the match's; the manager's queue copies the vectors.
        unsafe {
            let decal = self.pair.decals().add(self.number());
            if read(decal) == 0 {
                return;
            }
            let wide = match self.mark {
                Mark::Enters => raw::engine_decal_size_entering(pair),
                Mark::Leaves => raw::engine_decal_size_leaving(pair),
                Mark::Glances => raw::engine_decal_size_glancing(pair),
                Mark::Stops => raw::engine_decal_size_stopping(pair),
            };
            let long = if self.mark == Mark::Glances { read(self.pair.glance_length()) * wide } else { wide };
            let (on, part) = match self.thing.receiver {
                Some(receiver) => (receiver.address() as usize as *const core::ffi::c_void, u32::from(hit.part as u8)),
                None => (core::ptr::null(), 0),
            };
            raw::engine_bullet_add_decal(
                Some(self.manager), decal.cast(), long, wide, hit.point.as_ptr(), self.direction.as_ptr(),
                hit.normal.as_ptr(), on, part,
            );
        }
    }

    /// The sound, of one that goes on only on its first stretches, and never of a quiet one.
    pub fn play_sound(&self) {
        // SAFETY: as in `leave_decal`.
        unsafe {
            let turns = self.turns;
            let (sound, heard) = match self.mark {
                Mark::Enters => (self.pair.sound(), turns <= 1),
                Mark::Glances => (self.pair.glance_sound(), turns <= 1),
                Mark::Stops => (self.pair.step_sound(), turns == 0),
                Mark::Leaves => return,
            };
            if read(sound) != 0 && !self.is_quiet && heard {
                raw::engine_play_sound(Some(self.manager), sound, self.thing.hit.point.as_ptr());
            }
        }
    }

    /// The next of the pair's sparks, in turn.
    pub fn throw_sparks(&self) {
        let hit = &self.thing.hit;
        // SAFETY: as in `leave_decal`; `first..end` are the pair's own slots.
        unsafe {
            let list = self.pair.effects().at(self.number());
            let (Some(first), Some(end)) = (list.first(), list.end()) else { return };
            if first == end {
                return;
            }
            let next = self.pair.next_effects().add(self.number());
            let turn = if read(next) == (end.address() - first.address()) / 4 { 0 } else { read(next) };
            next.write(turn + 1);
            raw::engine_play_particle(
                hit.point.as_ptr(), Some(self.manager), Some(first.at(turn as usize)), self.direction.as_ptr(), hit.normal.as_ptr(),
                read(self.pair.parameter()),
            );
        }
    }
}
