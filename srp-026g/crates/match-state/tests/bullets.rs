//! A match's bullets on the columns against the bullets as the game had them before: generated.
//!
//! The slow model is the game's own way (`Objects`): a list of bullets, each an object with the
//! values of its record; a save walks them and writes a head and 69 bytes a bullet, value by
//! value; a load forgets them all and makes each again from those bytes, with its round's drag
//! looked up by its shooter's slot and put where its stretch has it; a tick reads each object
//! into the rule's bullet, flies it and writes it back.
//!
//! The fast one is this crate's (`Columns`): the rows of [`match_state::bullets`], kept and
//! restored by the ring's copy, written as bytes by [`encode_flying`], read of another game's
//! bytes by [`wire::part::bullets`], placed by [`bullets::place`], flown on values taken out of
//! the rows and put back.
//!
//! A random sequence of shots, ticks, keeps, loads and worlds of another game runs through
//! both; after every step the two are compared bit for bit: every bullet, the manager's three
//! words, what the world was asked by the flights, and the bytes a state is written as. A
//! sequence that differs is shrunk to the shortest that still does before it is printed.

use std::mem::MaybeUninit;

use engine_math::{GameTime, Vec3};
use game_core::bullet::{Bullet, Falloff, Look, Mark, Match, Met, Ricochet, Round, Side, Stretch, Surface, Wave, draw};
use game_core::bullets::{self as air, Air, Goes};
use match_state::World;
use match_state::bounds::KEPT;
use match_state::bullets::{self, Config, Head, MAX_BULLETS, Origin, encode_flying, flying_len};
use match_state::column::Row;
use match_state::id::{Place, WeaponSlot};
use match_state::ring::{Kept, Ring, Room};
use match_state::setup::{GunIx, RoundIx};
use match_state::wire;
use match_state::world::Part;
use srp_validate::world::{Context, Desk};

/// A xorshift: the same sequence every run.
#[derive(Clone)]
struct Random(u32);

impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    fn below(&mut self, bound: usize) -> usize {
        self.next() as usize % bound.max(1)
    }

    /// From 0 to under 1.
    fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 * (1.0 / 16_777_216.0)
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    fn vector(&mut self, size: f32) -> [f32; 3] {
        [self.between(-size, size), self.between(-size, size), self.between(-size, size)]
    }
}

const GRAVITY: Vec3 = Vec3 { x: 0.0, y: -9.81, z: 0.0 };
/// The places that shoot, the slots a gun is in, and the rounds of a gun's list.
const SHOOTERS: usize = 3;
const SLOTS: [u8; 2] = [7, 10];
const RANKS: usize = 2;

/// What a gun fires from a rank of its list: what a world's bytes name by place, slot and rank.
#[derive(Clone, Copy, Debug)]
struct Make {
    round: Round,
    damage: f32,
    least: f32,
}

/// The guns of a match: a round for every name.
struct Makes([Make; SHOOTERS * 2 * RANKS]);

impl Makes {
    fn generated(random: &mut Random) -> Makes {
        Makes(core::array::from_fn(|_| {
            let (falls_from, falls_to) = (random.between(0.0, 200.0), random.between(0.0, 400.0));
            let round = Round {
                drag: [0.1, 0.5, 1.0, 2.5][random.below(4)] * random.between(0.5, 1.0),
                pierce: random.between(0.2, 2.0),
                least_pierce: random.between(0.05, 0.2),
                scatter: random.between(0.0, 0.6),
                ricochet: Ricochet { angle: random.between(0.05, 1.5), chance: random.unit(), scatter: random.between(0.0, 0.6) },
                reach: random.between(20.0, 900.0),
                falls_from: falls_from.min(falls_to),
                falls_to: falls_from.max(falls_to),
            };
            let damage = random.between(5.0, 120.0);
            Make { round, damage, least: damage * random.between(0.1, 1.0) }
        }))
    }

    fn index(shooter: u8, slot: u8, rank: u8) -> usize {
        let slot = SLOTS.iter().position(|of| *of == slot).expect("a weapon slot");
        (usize::from(shooter) * 2 + slot) * RANKS + usize::from(rank)
    }

    fn of(&self, shooter: u8, slot: u8, rank: u8) -> &Make {
        &self.0[Makes::index(shooter, slot, rank)]
    }
}

/// One step of a match's bullets. It carries all it needs, so a sequence with a step taken out
/// is a sequence still.
#[derive(Clone, Debug)]
enum Op {
    Shoot { shooter: u8, slot: u8, rank: u8, start: [f32; 3], velocity: [f32; 3], pellet: u8, stance: i8 },
    Tick { ms: u32, scene: u32 },
    Keep { room: usize },
    Load { room: usize },
    /// What a room keeps comes as the bytes of another game's world.
    Receive { room: usize },
    Forget,
}

/// A shot: most fly, some go straight up or down, some stand still (their speeds are no numbers, and their world is
/// one the format's reader does not take).
fn shot(random: &mut Random) -> Op {
    let speed = [900.0, 300.0, 40.0, 1.7][random.below(4)];
    let velocity = match random.below(16) {
        0 | 1 => [0.0, random.between(-300.0, 300.0), 0.0],
        2 => [0.0, 0.0, 0.0],
        3 | 4 => [1e-4, 300.0, 1e-3],
        _ => random.vector(speed),
    };
    Op::Shoot {
        shooter: random.below(SHOOTERS) as u8,
        slot: SLOTS[random.below(2)],
        rank: random.below(RANKS) as u8,
        start: random.vector(200.0),
        velocity,
        pellet: random.below(9) as u8,
        stance: random.below(6) as i8,
    }
}

fn sequence(random: &mut Random, length: usize) -> Vec<Op> {
    (0..length)
        .map(|_| match random.below(20) {
            0..=7 => shot(random),
            8..=13 => Op::Tick { ms: [50, 50, 50, 0, 1, 17, 199, 1500][random.below(8)], scene: random.next() },
            14 | 15 => Op::Keep { room: random.below(KEPT) },
            16 | 17 => Op::Load { room: random.below(KEPT) },
            18 => Op::Receive { room: random.below(KEPT) },
            _ => Op::Forget,
        })
        .collect()
}

/// What a flight asks of the world and tells it, as words, in their order.
type Asked = Vec<u32>;

/// The world around one bullet's flight: what is in its way is drawn from the flight's own
/// numbers, the same for whoever flies the same bullet.
struct Scene<'a> {
    random: Random,
    make: &'a Make,
    /// The match's own chance, the most the bullet's hits did, and what it struck last: the
    /// flight's owner's.
    seed: &'a mut u32,
    dealt: &'a mut f32,
    struck: &'a mut u8,
    asked: &'a mut Asked,
}

impl Scene<'_> {
    fn says(&mut self, what: u32, bullet: &Bullet) {
        self.asked.push(what);
        self.asked.extend(words(bullet));
    }
}

fn vector_words(vector: Vec3) -> [u32; 3] {
    vector.to_array().map(f32::to_bits)
}

/// Every value of the rule's bullet, as bits.
fn words(bullet: &Bullet) -> [u32; 21] {
    let [a, b, c] = vector_words(bullet.stretch.start);
    let [d, e, f] = vector_words(bullet.stretch.velocity);
    let [g, h, i] = vector_words(bullet.position);
    let [j, k, l] = vector_words(bullet.velocity);
    [
        a,
        b,
        c,
        d,
        e,
        f,
        bullet.stretch.drag.to_bits(),
        bullet.born.0,
        bullet.life.to_bits(),
        g,
        h,
        i,
        j,
        k,
        l,
        bullet.flown.to_bits(),
        bullet.damage.to_bits(),
        bullet.pierce.to_bits(),
        bullet.falloff.most.to_bits(),
        bullet.falloff.least.to_bits(),
        bullet.turns << 8 | u32::from(bullet.ricochets),
    ]
}

impl Match for Scene<'_> {
    /// 0 a wall, 1 a player, 2 something else that takes hits.
    type Thing = u8;

    fn meets(&mut self, bullet: &Bullet, look: &Look) -> Option<Met<u8>> {
        self.says(1, bullet);
        self.asked.extend(vector_words(look.from));
        self.asked.extend(vector_words(look.direction));
        self.asked.push(look.length.to_bits());
        let kind = self.random.below(5);
        if kind < 2 {
            return None;
        }
        let away = look.length * self.random.unit();
        // across the way, towards where it came from, or along it
        let normal = match self.random.below(3) {
            0 => look.direction * -1.0,
            1 => Vec3::new(0.0, 1.0, 0.0),
            _ => look.direction,
        };
        Some(Met { point: look.from + look.direction * away, normal, thing: (kind - 2) as u8 })
    }

    fn takes_hits(&self, thing: u8) -> bool {
        thing != 0
    }

    fn holds(&mut self, place: Vec3) -> bool {
        self.asked.push(2);
        self.asked.extend(vector_words(place));
        self.random.below(40) != 0
    }

    fn strikes(&mut self, bullet: &Bullet, thing: u8) -> Surface {
        self.says(3, bullet);
        *self.struck = 1 + self.random.below(5) as u8;
        let share = |random: &mut Random, most: f32| [0.0, 1.0, random.between(0.0, most)][random.below(3)];
        Surface {
            armour: if thing == 0 { [0.0, 0.3, 1.0, 6.0][self.random.below(4)] } else { 0.0 },
            scatter: share(&mut self.random, 1.0),
            ricochet: Ricochet {
                angle: share(&mut self.random, 1.5),
                chance: share(&mut self.random, 1.5),
                scatter: share(&mut self.random, 1.5),
            },
            slows: share(&mut self.random, 1.0),
        }
    }

    fn hits(&mut self, bullet: &mut Bullet, met: &Met<u8>, side: Side) -> bool {
        self.says(4 | (side as u32) << 8, bullet);
        if met.thing != 0 && bullet.damage > *self.dealt {
            *self.dealt = bullet.damage;
        }
        met.thing == 1
    }

    fn pierced(&mut self, bullet: &Bullet, _: u8) {
        self.says(5, bullet);
    }

    fn pushes(&mut self, bullet: &Bullet, _: &Met<u8>, lost: Vec3) {
        self.says(6, bullet);
        self.asked.extend(vector_words(lost));
    }

    fn marks(&mut self, bullet: &Bullet, _: &Met<u8>, direction: Vec3, mark: Mark) {
        self.says(7 | (mark as u32) << 8, bullet);
        self.asked.extend(vector_words(direction));
    }

    fn trails(&mut self, bullet: &Bullet, direction: Vec3, length: f32) {
        self.says(8, bullet);
        self.asked.extend(vector_words(direction));
        self.asked.push(length.to_bits());
    }

    fn trail(&self) -> f32 {
        0.5
    }

    fn damage(&mut self) -> f32 {
        self.make.damage
    }

    fn least_damage(&mut self) -> f32 {
        self.make.least
    }

    fn draw(&mut self) -> f32 {
        draw(self.seed)
    }

    fn wave(&self, angle: f32) -> Wave {
        Wave { sin: angle.sin(), cos: angle.cos() }
    }
}

/// The scene of one bullet's flight in a tick.
fn scene_seed(scene: u32, id: u32) -> Random {
    Random((scene ^ id.wrapping_mul(0x9E37_79B9)) | 1)
}

// ---------------------------------------------------------------------------------------------
// The slow model: the game's objects.
// ---------------------------------------------------------------------------------------------

/// A bullet as the game's own object had it: the values of its record that a world and a flight
/// touch, under the record's names.
#[derive(Clone, Copy, Debug)]
struct Object {
    id: u32,
    /// The place of its shooter, whose player it does not hit either.
    shooter: u8,
    /// Its gun's slot and its round's rank in the gun's list, which a save asks the gun for.
    slot: u8,
    rank: u8,
    position: Vec3,
    velocity: Vec3,
    start: Vec3,
    start_velocity: Vec3,
    /// The material it struck last, 0 for none.
    surface: u8,
    dealt: f32,
    stance: i32,
    born: u32,
    life: f32,
    flown: f32,
    drag: f32,
    damage: f32,
    pierce: f32,
    most_speed: f32,
    least_speed: f32,
    quiet: u8,
    segment: u32,
    ricochets: u8,
}

impl Object {
    fn state(&self) -> Bullet {
        Bullet {
            stretch: Stretch { start: self.start, velocity: self.start_velocity, drag: self.drag },
            born: GameTime(self.born),
            life: self.life,
            position: self.position,
            velocity: self.velocity,
            flown: self.flown,
            damage: self.damage,
            pierce: self.pierce,
            falloff: Falloff { most: self.most_speed, least: self.least_speed },
            turns: self.segment,
            ricochets: self.ricochets,
        }
    }

    fn become_state(&mut self, state: &Bullet) {
        self.start = state.stretch.start;
        self.start_velocity = state.stretch.velocity;
        self.drag = state.stretch.drag;
        self.born = state.born.0;
        self.life = state.life;
        self.position = state.position;
        self.velocity = state.velocity;
        self.flown = state.flown;
        self.damage = state.damage;
        self.pierce = state.pierce;
        self.most_speed = state.falloff.most;
        self.least_speed = state.falloff.least;
        self.segment = state.turns;
        self.ricochets = state.ricochets;
    }

    /// The 20 values of a bullet, each through the game's writer of its width, in the order the
    /// game writes them.
    fn save(&self, out: &mut Vec<u8>) {
        let state = self.state();
        let point = |out: &mut Vec<u8>, value: Vec3| value.to_array().iter().for_each(|v| out.extend(v.to_le_bytes()));
        out.extend(self.id.to_le_bytes());
        point(out, state.stretch.start);
        point(out, state.stretch.velocity);
        out.extend(state.falloff.most.to_le_bytes());
        out.extend(state.falloff.least.to_le_bytes());
        out.extend(state.born.0.to_le_bytes());
        out.extend(state.life.to_le_bytes());
        out.extend(state.flown.to_le_bytes());
        out.extend(state.damage.to_le_bytes());
        out.extend(state.pierce.to_le_bytes());
        out.push(state.ricochets);
        out.push(state.turns as u8);
        out.extend(self.dealt.to_le_bytes());
        out.push(self.stance as u8);
        out.push(self.shooter);
        // whom it does not hit is its shooter's player
        out.push(self.shooter);
        out.push(self.slot);
        out.push(self.rank);
        out.push(self.surface);
        out.push(self.quiet);
    }

    /// The next bullet of a world's bytes, as the game made it of them.
    fn load(from: &mut &[u8], makes: &Makes) -> Object {
        fn take<const N: usize>(from: &mut &[u8]) -> [u8; N] {
            let (head, rest) = from.split_at(N);
            *from = rest;
            head.try_into().expect("a world that ends in a bullet")
        }
        let word = |from: &mut &[u8]| u32::from_le_bytes(take(from));
        let number = |from: &mut &[u8]| f32::from_le_bytes(take(from));
        let byte = |from: &mut &[u8]| take::<1>(from)[0];
        let vector = |from: &mut &[u8]| Vec3::new(number(from), number(from), number(from));
        let id = word(from);
        let stretch = Stretch { start: vector(from), velocity: vector(from), drag: 0.0 };
        let falloff = Falloff { most: number(from), least: number(from) };
        let mut state = Bullet {
            stretch,
            falloff,
            born: GameTime(word(from)),
            life: number(from),
            flown: number(from),
            damage: number(from),
            pierce: number(from),
            ricochets: byte(from),
            turns: u32::from(byte(from)),
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
        };
        let dealt = number(from);
        let stance = i32::from(byte(from) as i8);
        let (shooter, _ignored, slot, rank, surface, quiet) = (byte(from), byte(from), byte(from), byte(from), byte(from), byte(from));
        state.stretch.drag = makes.of(shooter, slot, rank).round.drag;
        let mut object = Object {
            id,
            shooter,
            slot,
            rank,
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            start: Vec3::ZERO,
            start_velocity: Vec3::ZERO,
            surface,
            dealt,
            stance,
            born: 0,
            life: 0.0,
            flown: 0.0,
            drag: 0.0,
            damage: 0.0,
            pierce: 0.0,
            most_speed: 0.0,
            least_speed: 0.0,
            quiet,
            segment: 0,
            ricochets: 0,
        };
        object.become_state(&state.placed(GRAVITY));
        object
    }
}

/// The manager with its list.
#[derive(Default)]
struct Objects {
    time: u32,
    seed: u32,
    next_id: u32,
    list: Vec<Object>,
}

impl Objects {
    fn shoot(&mut self, op: &Op, makes: &Makes) {
        let Op::Shoot { shooter, slot, rank, start, velocity, pellet, stance } = *op else { unreachable!() };
        if self.list.len() == MAX_BULLETS {
            self.list.remove(0);
        }
        let make = makes.of(shooter, slot, rank);
        let id = self.next_id;
        self.next_id = id.wrapping_add(1);
        let state = Bullet::shot(&make.round, make.damage, Vec3::from_array(start), Vec3::from_array(velocity), GameTime(self.time));
        let mut object = Object {
            id,
            shooter,
            slot,
            rank,
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            start: Vec3::ZERO,
            start_velocity: Vec3::ZERO,
            surface: 0,
            dealt: 0.0,
            stance: i32::from(stance),
            born: 0,
            life: 0.0,
            flown: 0.0,
            drag: 0.0,
            damage: 0.0,
            pierce: 0.0,
            most_speed: 0.0,
            least_speed: 0.0,
            quiet: pellet,
            segment: 0,
            ricochets: 0,
        };
        object.become_state(&state);
        self.list.push(object);
    }

    fn tick(&mut self, ms: u32, scene: u32, makes: &Makes, asked: &mut Asked) {
        self.time = self.time.wrapping_add(ms);
        let now = GameTime(self.time);
        air::fly(&mut ObjectsAir { objects: self, scene, makes, asked }, now);
    }

    /// The section's head and its bullets, written one value after the other.
    fn save(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for word in [self.time, self.seed, self.next_id, self.list.len() as u32] {
            out.extend(word.to_le_bytes());
        }
        self.list.iter().for_each(|object| object.save(&mut out));
        out
    }

    /// Forgets every bullet, and makes each of the bytes'.
    fn load(&mut self, mut from: &[u8], makes: &Makes) {
        let mut word = || {
            let (head, rest) = from.split_at(4);
            from = rest;
            u32::from_le_bytes(head.try_into().expect("a head"))
        };
        (self.time, self.seed, self.next_id) = (word(), word(), word());
        let count = word();
        self.list.clear();
        for _ in 0..count {
            self.list.push(Object::load(&mut from, makes));
        }
        assert!(from.is_empty(), "the bullets' bytes end with their last bullet");
    }
}

struct ObjectsAir<'a> {
    objects: &'a mut Objects,
    scene: u32,
    makes: &'a Makes,
    asked: &'a mut Asked,
}

impl Air for ObjectsAir<'_> {
    fn count(&self) -> usize {
        self.objects.list.len()
    }

    fn fly(&mut self, place: usize, now: GameTime) {
        let object = &mut self.objects.list[place];
        let make = self.makes.of(object.shooter, object.slot, object.rank);
        let mut state = object.state();
        let (mut dealt, mut struck) = (object.dealt, object.surface);
        let mut scene = Scene {
            random: scene_seed(self.scene, object.id),
            make,
            seed: &mut self.objects.seed,
            dealt: &mut dealt,
            struck: &mut struck,
            asked: self.asked,
        };
        state.fly(&mut scene, &make.round, GRAVITY, now);
        object.become_state(&state);
        (object.dealt, object.surface) = (dealt, struck);
    }

    fn show(&mut self) {}

    fn is_over(&self, place: usize) -> bool {
        self.objects.list[place].start_velocity == Vec3::ZERO
    }

    fn end(&mut self, place: usize, goes: Goes) {
        self.asked.extend([9 | (goes as u32) << 8, self.objects.list[place].id]);
    }

    fn move_to(&mut self, to: usize, from: usize) {
        self.objects.list[to] = self.objects.list[from];
    }

    fn keep_first(&mut self, count: usize) {
        self.objects.list.truncate(count);
    }
}

// ---------------------------------------------------------------------------------------------
// The columns.
// ---------------------------------------------------------------------------------------------

fn boxed_world() -> Box<World> {
    let mut room = Box::<World>::new_uninit();
    World::place(&mut room);
    // SAFETY: `World::place` wrote it.
    unsafe { room.assume_init() }
}

/// The match's state as the game's host holds it: the live world, the ring, and a world for one
/// read of another game's bytes.
struct Columns<'a> {
    world: Box<World>,
    received: Box<World>,
    ring: Ring<'a>,
}

/// The places a match's roster has at most: what a world of nobody is framed against.
fn crate_places() -> usize {
    match_state::bounds::PLACES
}

fn config(shooter: u8, slot: u8, rank: u8) -> Config {
    let index = Makes::index(shooter, slot, rank);
    Config { round: RoundIx::new(index).expect("a round"), gun: GunIx::new(index / RANKS).expect("a gun"), spare: 0 }
}

impl Columns<'_> {
    fn state(&mut self) -> &mut bullets::State {
        &mut self.world.bullets
    }

    fn shoot(&mut self, op: &Op, makes: &Makes) {
        let Op::Shoot { shooter, slot, rank, start, velocity, pellet, stance } = *op else { unreachable!() };
        if self.state().bullets.len() == MAX_BULLETS {
            air::give_way(&mut ColumnsAir { columns: self, scene: 0, makes, asked: &mut Vec::new() });
        }
        let make = makes.of(shooter, slot, rank);
        let head = self.state().head.get_mut();
        let id = head.next_id;
        head.next_id = id.wrapping_add(1);
        let now = head.time;
        let state = Bullet::shot(&make.round, make.damage, Vec3::from_array(start), Vec3::from_array(velocity), now);
        let mut whole = bullets::Bullet {
            flight: Row::EMPTY,
            here: Row::EMPTY,
            config: Some(config(shooter, slot, rank)),
            power: Row::EMPTY,
            origin: Origin {
                id,
                shooter: Place::of_wire(shooter).expect("a place"),
                weapon: WeaponSlot::of_wire(slot).expect("a weapon slot"),
                ammunition: rank,
                material: 0,
                pellet,
                ricochets: 0,
                trajectory_changes: 0,
                stance,
            },
        };
        whole.put(&state);
        self.state().bullets.push(whole).expect("room below the bound");
    }

    fn tick(&mut self, ms: u32, scene: u32, makes: &Makes, asked: &mut Asked) {
        let head = self.state().head.get_mut();
        head.time = GameTime(head.time.0.wrapping_add(ms));
        let now = head.time;
        air::fly(&mut ColumnsAir { columns: self, scene, makes, asked }, now);
    }

    fn keep(&mut self, room: Room) {
        let time = self.world.bullets.head.get().time;
        self.ring.keep_part(room, Part::Bullets, time, &mut self.world);
    }

    /// The bytes a kept state's bullets are written as, for a hash and an upload.
    fn bytes(&self, room: Room) -> Option<Vec<u8>> {
        let kept = self.ring.part_of(room, Part::Bullets).ok()?;
        let mut out = vec![0u8; flying_len(MAX_BULLETS)];
        let len = encode_flying(&kept.bullets, &mut out).expect("a kept world's bullets have bytes");
        out.truncate(len);
        Some(out)
    }

    /// A load: the copy back, and one pass that puts each where its stretch has it.
    fn load(&mut self, room: Room) -> bool {
        if self.ring.restore_part(room, Part::Bullets, &mut self.world).is_err() {
            return false;
        }
        let list = &mut self.world.bullets.bullets;
        let count = list.len();
        bullets::place(list.flight.first(count), list.here.first_mut(count), GRAVITY);
        true
    }

    /// A world of another game: its bullets read of its bytes, kept in the room of the state the
    /// game reads it into, each bound once to its round, then loaded as any state. False when
    /// the format's reader does not take the bytes.
    fn receive(&mut self, room: Room, body: &[u8], time: u32, makes: &Makes) -> bool {
        let context = Context {
            time,
            places: 0,
            game_mode: 0,
            batteries: 0,
            respawn_points: None,
            team_2_points: None,
            profiles: None,
            artefacts: None,
            objects: None,
            inventory: None,
            dict_ids: None,
            artefact_hunt: None,
            catch_the_battery: None,
            desk: Desk::Off,
            clips: None,
        };
        let frame = srp_validate::world::frame(body, crate_places()).expect("a world of no player frames");
        if wire::part::bullets(&frame, &context, &mut self.received).is_err() {
            return false;
        }
        // The bytes are the kept room's: the rows read of them have the number of the rows they were written of, which
        // flew and have their round's drag, their config and where they are; and fed value by value it is the same.
        let kept = self.ring.part_of(room, Part::Bullets).expect("the room the bytes were written of");
        assert_eq!(
            kept.part_number(Part::Bullets),
            self.received.part_number(Part::Bullets),
            "a kept state and the rows read of its bytes have one number"
        );
        assert_eq!(kept.number(), kept.number_slowly(), "rows fed as bytes and value by value have one number");
        let time = GameTime(time);
        self.ring.keep_part(room, Part::Bullets, time, &mut self.received);
        self.ring.restore_part(room, Part::Bullets, &mut self.world).expect("kept just now");
        let list = &mut self.world.bullets.bullets;
        for at in list.ids() {
            let origin = list.origin[at];
            assert!(list.config[at].is_none(), "a bullet of another game's bytes has no config yet");
            let (shooter, slot, rank) = (origin.shooter.wire(), origin.weapon.slot().wire(), origin.ammunition);
            list.config[at] = Some(config(shooter, slot, rank));
            list.flight[at].drag = match_state::told::Unsaid(makes.of(shooter, slot, rank).round.drag);
        }
        self.ring.keep_part(room, Part::Bullets, time, &mut self.world);
        self.load(room)
    }
}

struct ColumnsAir<'a, 'r> {
    columns: &'a mut Columns<'r>,
    scene: u32,
    makes: &'a Makes,
    asked: &'a mut Asked,
}

impl Air for ColumnsAir<'_, '_> {
    fn count(&self) -> usize {
        self.columns.world.bullets.bullets.len()
    }

    fn fly(&mut self, place: usize, now: GameTime) {
        let state = &mut self.columns.world.bullets;
        let at = state.bullets.id(place).expect("a bullet at its place");
        let mut whole = state.bullets.row(at);
        let config = whole.config.expect("a bullet that flies has its config");
        let make = &self.makes.0[config.round.index()];
        let mut flown = whole.state();
        let mut scene = Scene {
            random: scene_seed(self.scene, whole.origin.id),
            make,
            seed: &mut state.head.get_mut().seed,
            dealt: &mut whole.power.max_damage_dealt,
            struck: &mut whole.origin.material,
            asked: self.asked,
        };
        flown.fly(&mut scene, &make.round, GRAVITY, now);
        whole.put(&flown);
        state.bullets.flight[at] = whole.flight;
        state.bullets.here[at] = whole.here;
        state.bullets.power[at] = whole.power;
        state.bullets.origin[at] = whole.origin;
    }

    fn show(&mut self) {}

    fn is_over(&self, place: usize) -> bool {
        let list = &self.columns.world.bullets.bullets;
        list.flight[list.id(place).expect("a bullet at its place")].velocity == Vec3::ZERO
    }

    fn end(&mut self, place: usize, goes: Goes) {
        let list = &self.columns.world.bullets.bullets;
        self.asked.extend([9 | (goes as u32) << 8, list.origin[list.id(place).expect("a bullet at its place")].id]);
    }

    fn move_to(&mut self, to: usize, from: usize) {
        let list = &mut self.columns.world.bullets.bullets;
        let (to, from) = (list.id(to).expect("a place"), list.id(from).expect("a place"));
        list.move_to(to, from);
    }

    fn keep_first(&mut self, count: usize) {
        self.columns.world.bullets.bullets.keep_first(count);
    }
}

// ---------------------------------------------------------------------------------------------
// The two, side by side.
// ---------------------------------------------------------------------------------------------

/// The body of a world of no player whose bullets are `section`: the other five sections are
/// an empty world's.
fn body_with(section: &[u8], empty: &[u8]) -> Vec<u8> {
    let frame = world_frame::Frame::parse(empty, world_frame::Places::ALL).expect("an empty world's frame walks");
    let slots = world_frame::Slots::of_mask(0, world_frame::Places::ALL).expect("no slot");
    let mut body = vec![0u8; world_frame::MAX_BODY];
    let len = world_frame::write(
        &mut body,
        slots,
        |_, _| Ok::<usize, ()>(0),
        |_, _| Ok(None),
        |each, room| {
            let bytes = if each == world_frame::Section::Bullets { section } else { frame.section(each).bytes };
            room.get_mut(..bytes.len()).ok_or(())?.copy_from_slice(bytes);
            Ok(bytes.len())
        },
    );
    body.truncate(len.expect("a body of six sections"));
    body
}

/// Where the two differ after a step, if they do.
fn difference(objects: &Objects, columns: &Columns<'_>) -> Option<String> {
    let state = &columns.world.bullets;
    let head = *state.head.get();
    if head != (Head { time: GameTime(objects.time), seed: objects.seed, next_id: objects.next_id }) {
        return Some(format!("the manager's words: {head:?} and {} {:#x} {}", objects.time, objects.seed, objects.next_id));
    }
    if state.bullets.len() != objects.list.len() {
        return Some(format!("{} bullets in the air and {}", state.bullets.len(), objects.list.len()));
    }
    for (at, object) in state.bullets.ids().zip(&objects.list) {
        let whole = state.bullets.row(at);
        let origin = whole.origin;
        let names = (origin.id, origin.shooter.wire(), origin.weapon.slot().wire(), origin.ammunition);
        let marks = (origin.material, origin.pellet, i32::from(origin.stance), whole.power.max_damage_dealt.to_bits());
        if words(&whole.state()) != words(&object.state())
            || names != (object.id, object.shooter, object.slot, object.rank)
            || marks != (object.surface, object.quiet, object.stance, object.dealt.to_bits())
        {
            return Some(format!("bullet {}: {whole:?} and {object:?}", object.id));
        }
    }
    None
}

/// Runs a sequence through both; the step at which they differ, and how.
fn run(ops: &[Op], makes: &Makes, empty: &[u8], seed: u32) -> Result<Tally, (usize, String)> {
    let mut rooms: Box<[MaybeUninit<Kept>]> = Box::new_uninit_slice(KEPT);
    let ring = Ring::place(&mut rooms).expect("a room for each kept world");
    let mut columns = Columns { world: boxed_world(), received: boxed_world(), ring };
    let mut objects = Objects { seed, ..Objects::default() };
    columns.state().head.set(Head { time: GameTime(0), seed, next_id: 0 });
    // what the game's states hold: the bytes of each kept world
    let mut saved: Vec<Option<Vec<u8>>> = vec![None; KEPT];
    let mut tally = Tally::default();
    for (step, op) in ops.iter().enumerate() {
        let fails = |what: String| (step, what);
        match op {
            Op::Shoot { .. } => {
                objects.shoot(op, makes);
                columns.shoot(op, makes);
                tally.shots += 1;
            }
            Op::Tick { ms, scene } => {
                let (mut asked, mut asked_of_columns) = (Asked::new(), Asked::new());
                tally.flights += objects.list.len();
                objects.tick(*ms, *scene, makes, &mut asked);
                columns.tick(*ms, *scene, makes, &mut asked_of_columns);
                if asked != asked_of_columns {
                    let at = asked.iter().zip(&asked_of_columns).position(|(one, other)| one != other);
                    return Err(fails(format!("what the flights asked differs at word {at:?} of {}", asked.len())));
                }
                tally.asked += asked.len();
            }
            Op::Keep { room } => {
                let bytes = objects.save();
                let at = Room::new(*room).expect("a room");
                columns.keep(at);
                if columns.bytes(at).as_deref() != Some(&bytes[..]) {
                    return Err(fails("a kept state's bytes".into()));
                }
                tally.kept_bytes += bytes.len();
                saved[*room] = Some(bytes);
            }
            Op::Load { room } => {
                let Some(bytes) = &saved[*room] else { continue };
                objects.load(bytes, makes);
                assert!(columns.load(Room::new(*room).expect("a room")), "a kept room restores");
                tally.loads += 1;
            }
            Op::Receive { room } => {
                let Some(bytes) = &saved[*room] else { continue };
                let time = u32::from_le_bytes(bytes[..4].try_into().expect("a head"));
                let body = body_with(bytes, empty);
                // the room of the state the game reads the world into: here the one it was kept in
                if !columns.receive(Room::new(*room).expect("a room"), &body, time, makes) {
                    // the format's check takes no such world: a number that is none
                    tally.refused += 1;
                    assert!(columns.load(Room::new(*room).expect("a room")), "the room keeps what it kept");
                    objects.load(bytes, makes);
                    continue;
                }
                objects.load(bytes, makes);
                tally.received += 1;
            }
            Op::Forget => {
                let mut asked = Asked::new();
                air::forget(&mut ObjectsAir { objects: &mut objects, scene: 0, makes, asked: &mut asked });
                air::forget(&mut ColumnsAir { columns: &mut columns, scene: 0, makes, asked: &mut Asked::new() });
            }
        }
        if let Some(what) = difference(&objects, &columns) {
            return Err(fails(what));
        }
        tally.most = tally.most.max(objects.list.len());
    }
    Ok(tally)
}

#[derive(Default, Debug)]
struct Tally {
    shots: usize,
    flights: usize,
    asked: usize,
    kept_bytes: usize,
    loads: usize,
    received: usize,
    refused: usize,
    most: usize,
}

/// The shortest sequence that still differs: steps are taken out, from the last to the first,
/// for as long as one can go.
fn shrunk(mut ops: Vec<Op>, makes: &Makes, empty: &[u8], seed: u32) -> Vec<Op> {
    loop {
        let before = ops.len();
        for at in (0..ops.len()).rev() {
            let mut without = ops.clone();
            without.remove(at);
            if run(&without, makes, empty, seed).is_err() {
                ops = without;
            }
        }
        if ops.len() == before {
            return ops;
        }
    }
}

fn empty_body() -> Vec<u8> {
    let world = boxed_world();
    let mut bytes = vec![0u8; world_frame::MAX_BODY];
    let len = match_state::encode(&world, &mut bytes).expect("an empty world has bytes");
    bytes.truncate(len);
    bytes
}

/// A save, a load, a world of another game and the flight over the columns give what the game's
/// objects gave, bit for bit, in every generated match.
#[test]
fn generated_matches_fly_keep_and_load_as_the_objects_did() {
    let empty = empty_body();
    let mut total = Tally::default();
    for seed in 1..=400u32 {
        let mut random = Random(seed.wrapping_mul(0x9E37_79B9) | 1);
        let makes = Makes::generated(&mut random);
        // every tenth match begins with more shots than a match has room for: the oldest give way
        let mut ops: Vec<Op> = if seed % 10 == 0 { (0..MAX_BULLETS + 9).map(|_| shot(&mut random)).collect() } else { Vec::new() };
        ops.extend(sequence(&mut random, 160));
        match run(&ops, &makes, &empty, seed) {
            Ok(tally) => {
                total.shots += tally.shots;
                total.flights += tally.flights;
                total.asked += tally.asked;
                total.kept_bytes += tally.kept_bytes;
                total.loads += tally.loads;
                total.received += tally.received;
                total.refused += tally.refused;
                total.most = total.most.max(tally.most);
            }
            Err((step, _)) => {
                let least = shrunk(ops[..=step].to_vec(), &makes, &empty, seed);
                let (step, what) = run(&least, &makes, &empty, seed).expect_err("the shrunk sequence differs");
                panic!("match {seed} differs at step {step} of its shortest sequence: {what}\n{least:#?}");
            }
        }
    }
    eprintln!("{total:?}");
    // the generated matches reach what they are for
    assert!(total.most == MAX_BULLETS, "no match filled the table: {total:?}");
    assert!(total.loads > 500 && total.received > 150 && total.flights > 20_000, "{total:?}");
}
