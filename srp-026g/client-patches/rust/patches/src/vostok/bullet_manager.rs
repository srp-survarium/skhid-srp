//! A match's bullets, for patch 496 (bullet_manager). They are rows of the match's state (`match_host`): fired into its
//! columns, flown there, ended there, kept with a state of the world and restored from it by copy.
//!
//! What the game and our other patches still read of a bullet in place is its shell: a record in the game's own layout,
//! one for each bullet in the air, written here before anything is called with it ([`InAir`]). Nothing a match computes is
//! read back from a shell. The game keeps one thing in it for itself, the number of the bullet's tracer, which is handed
//! back to the game and to nobody else. The manager's own three words (its time, its chance, the next id) are written to it
//! the same way, and a word the game changed there stops the game: it is Rust's.
//!
//! A bullet holds the ids of its gun's and its round's rows of the match's setup, given at its shot (`match_setup`), and
//! flies by those. A world's bytes name them by its shooter's place, the gun's slot and the round's rank: a bullet read of
//! another game's world is bound once, by the gun that slot holds at that load, as the game bound every bullet at every
//! load.

use engine_math::{GameTime, Vec3};
use game_core::bullet::Bullet;
use game_core::bullets::Goes;
use match_state::bullets::{self as rows, BulletIx, Head, Here, MAX_BULLETS, Origin};
use match_state::id::{Place, WeaponSlot};
use match_state::world::Part;

use super::bullet_flight::{self, Bound, Flying, NONE};
use super::context::{Context, Reg};
use super::history::{HistoryReader, HistoryWriter};
use super::hook::Thread;
use super::match_host::{self, Loaded, Restored, StateId};
use super::{match_setup, mechanism, second_sight};
use super::world::read;
use crate::raw::{self, site};

/// The bullets of the match's one manager.
pub struct Bullets<'t> {
    manager: raw::BulletManager,
    thread: &'t Thread,
}

/// A bullet's shell, written: what the game and our other patches are handed of a bullet.
#[derive(Clone, Copy)]
pub struct InAir(pub(super) raw::Bullet);

/// A shot of a gun's, as the game asks for its bullet.
pub struct Shot {
    gun: raw::Weapon,
    told: raw::EmitBulletArguments,
}

/// A kept state of the world while its bullets are loaded: where they are, and the reader of what our patches wrote behind
/// them.
pub struct SavedBullets<'t> {
    reader: raw::BufferReader,
    /// The state, and the time of its world.
    from: Loaded,
    time: GameTime,
    thread: &'t Thread,
}

/// A kept state of the world while its bullets are saved: which one, and the writer of what our patches write behind them.
pub struct Keeping {
    state: StateId,
    time: GameTime,
    writer: Writer,
}

/// A world's record while what our patches keep with its bullets is written.
#[derive(Clone, Copy)]
pub struct Writer(pub(super) raw::BufferWriter);

/// One of the shells: below their number.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct ShellIx(u8);

impl ShellIx {
    const FIRST: ShellIx = ShellIx(0);

    fn new(index: usize) -> Option<ShellIx> {
        (index < MAX_BULLETS).then_some(ShellIx(index as u8))
    }

    fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// Which shell each bullet in the air has. The shells' records are the host's room; this is who has which.
pub(super) struct Shells {
    /// The address of the first record.
    first: u32,
    /// The id of the bullet a record is of.
    owner: [Option<u32>; MAX_BULLETS],
    /// The record of each bullet in the air, in the bullets' order.
    of_place: [ShellIx; MAX_BULLETS],
}

/// What a load changed of who is in the air: the shells of those who are not any more, and the places of those who came.
struct Rebound {
    gone: [Option<ShellIx>; MAX_BULLETS],
    came: [bool; MAX_BULLETS],
}

impl Shells {
    pub(super) fn new(first: Option<raw::Bullet>) -> Shells {
        let first = first.expect("bullets: their shells' room").address();
        Shells { first, owner: [None; MAX_BULLETS], of_place: [ShellIx::FIRST; MAX_BULLETS] }
    }

    pub(super) fn clear(&mut self) {
        self.owner = [None; MAX_BULLETS];
    }

    fn record(&self, shell: ShellIx) -> raw::Bullet {
        // SAFETY: the records of the host's room, which has one for every shell and lives as long as the process.
        let record = unsafe { raw::Bullet::at_address(self.first).map(|first| first.at(shell.index())) };
        record.expect("bullets: a shell")
    }

    /// The shell of the bullet at a place.
    fn at(&self, place: BulletIx) -> ShellIx {
        self.of_place[place.index()]
    }

    /// A shell nobody has, for the bullet `id` at `place`.
    fn take(&mut self, place: BulletIx, id: u32) -> ShellIx {
        let free = self.owner.iter().position(Option::is_none).and_then(ShellIx::new);
        let shell = free.expect("bullets: more in the air than there are shells");
        self.owner[shell.index()] = Some(id);
        self.of_place[place.index()] = shell;
        shell
    }

    /// The bullet at a place gives its shell back.
    fn give(&mut self, place: BulletIx) {
        self.owner[self.at(place).index()] = None;
    }

    fn move_to(&mut self, to: BulletIx, from: BulletIx) {
        self.of_place[to.index()] = self.of_place[from.index()];
    }

    /// The bullets in the air are now those of `ids`, in that order, where `before` of them were in the air: each one that
    /// was in the air keeps its shell, the others' shells are free, and those that came have none yet.
    fn rebind(&mut self, before: usize, ids: impl Iterator<Item = u32>) -> Rebound {
        let was = self.of_place;
        let mut kept = [false; MAX_BULLETS];
        let mut rebound = Rebound { gone: [None; MAX_BULLETS], came: [false; MAX_BULLETS] };
        // Both lists are in the order the bullets were shot in, so the next one is looked for from where the last was found.
        let mut next = 0;
        for (place, id) in ids.enumerate().take(MAX_BULLETS) {
            let found = (0..before).map(|step| (next + step) % before).find(|&old| !kept[old] && self.owner[was[old].index()] == Some(id));
            match found {
                Some(old) => {
                    kept[old] = true;
                    self.of_place[place] = was[old];
                    next = old + 1;
                }
                None => rebound.came[place] = true,
            }
        }
        for old in (0..before).filter(|&old| !kept[old]) {
            self.owner[was[old].index()] = None;
            rebound.gone[old] = Some(was[old]);
        }
        rebound
    }
}

/// The bullets a tick is of and the time they fly on to, unless it is one the bullets rest in.
pub fn ticked<'t>(ctx: &'t Context<'_>) -> Option<(Bullets<'t>, GameTime)> {
    use site::bullets_tick as at;
    // SAFETY: at tick's start ECX is the manager, alive for the call as all it names, and the rest on the stack.
    unsafe {
        let manager = at::manager(ctx).expect("bullets: whose tick");
        let told = at::arguments(ctx).expect("bullets: a tick's arguments");
        if read(told.moves()) == 0 {
            return None;
        }
        let now = GameTime(read(told.now()));
        let bullets = Bullets { manager, thread: ctx.thread() };
        bullets.head(|head| head.time = now);
        Some((bullets, now))
    }
}

/// The world's clear writes the bullets' time (`bullets.cleared`): the time is the state's, so the state has it first;
/// the game's own write of the same word follows.
pub fn cleared(ctx: &Context<'_>) {
    use site::bullets_cleared as at;
    // SAFETY: where clear writes the manager's time ECX is the manager, alive as its world is, and EAX the time.
    unsafe {
        let manager = at::manager(ctx).expect("bullets: whose time the world clears");
        let now = GameTime(at::time(ctx));
        Bullets { manager, thread: ctx.thread() }.head(|head| head.time = now);
    }
}

pub fn emitted<'t>(ctx: &'t Context<'_>) -> (Bullets<'t>, Shot) {
    use site::bullets_emit as at;
    // SAFETY: at emit_bullet's start EDI is the gun and the rest on the stack, all alive for the call.
    unsafe {
        let gun = at::weapon(ctx).expect("bullets: whose shot");
        let told = at::arguments(ctx).expect("bullets: a shot's arguments");
        (Bullets { manager: told.manager().expect("bullets: a shot's match"), thread: ctx.thread() }, Shot { gun, told })
    }
}

/// A match's bullets are made: the manager's own words are the state's, which began where the match was made.
pub fn made(ctx: &Context<'_>) {
    // SAFETY: in the manager's constructor ESI is the manager, its words and its count written (0x321A45..0x321A67).
    unsafe {
        let manager = site::bullets_made::manager(ctx).expect("bullets: whose memory");
        let room = read(manager.room()) as usize;
        assert!(room == MAX_BULLETS, "bullets: the game's pool has room for {room}, the table Bullets for {MAX_BULLETS}");
        Bullets { manager, thread: ctx.thread() }.adopt();
    }
}

/// A gun of the game is destroyed (`sights.destroyed`): no bullet's shell names it from now on.
pub fn gun_destroyed(ctx: &Context<'_>) {
    if let Some(second_sight::WeaponId(address)) = second_sight::destroyed(ctx) {
        match_host::gun_destroyed(ctx.thread(), address);
    }
}

pub fn forgotten<'t>(ctx: &'t Context<'_>) -> Bullets<'t> {
    // SAFETY: at destroy_all_bullets's start EDI is the manager.
    let manager = unsafe { site::bullets_forget::manager(ctx) };
    Bullets { manager: manager.expect("bullets: whose bullets are forgotten"), thread: ctx.thread() }
}

/// Stops the game: a table of the match's state has no room for one more.
fn full(full: match_state::column::Full) -> ! {
    panic!("the table {} is full: a match has room for {} of them", full.table, full.capacity)
}

impl<'t> Bullets<'t> {
    /// # Safety
    /// `manager` is a live match's, on its own thread.
    pub(super) unsafe fn of(manager: raw::BulletManager, thread: &'t Thread) -> Self {
        Bullets { manager, thread }
    }

    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    /// The manager's own words, to read or to change: the game's record of them is written after, and must be as it was
    /// written last.
    pub(super) fn head<R>(&self, change: impl FnOnce(&mut Head) -> R) -> R {
        let manager = self.manager;
        match_host::with(self.thread, |host| {
            let head = host.bullets().state.head.get_mut();
            // SAFETY: a live manager's own words.
            unsafe {
                let game = Head { time: GameTime(read(manager.now())), seed: read(manager.chance()), next_id: read(manager.next_id()) };
                assert!(game == *head, "bullets: the game wrote the manager's words, which are Rust's: {game:?} over {head:?}");
                let answer = change(head);
                manager.now().write(head.time.0);
                manager.chance().write(head.seed);
                manager.next_id().write(head.next_id);
                answer
            }
        })
    }

    /// The id of the next bullet, or of a blast: each gets one of the same count.
    pub(super) fn next_id(&self) -> u32 {
        self.head(|head| {
            let id = head.next_id;
            head.next_id = id.wrapping_add(1);
            id
        })
    }

    /// The next of the match's own chance.
    pub(super) fn draw(&self) -> f32 {
        self.head(|head| game_core::bullet::draw(&mut head.seed))
    }

    pub fn count(&self) -> usize {
        match_host::with(self.thread, |host| host.bullets().state.bullets.len())
    }

    /// Whether the match has no room for one more.
    pub fn is_full(&self) -> bool {
        self.count() == MAX_BULLETS
    }

    /// The rows and the shell of the bullet at a place.
    fn bullet(&self, place: usize) -> (rows::Bullet, raw::Bullet) {
        match_host::with(self.thread, |host| {
            let match_host::Bullets { state, shells, .. } = host.bullets();
            let at = state.bullets.id(place).expect("bullets: a place without a bullet");
            (state.bullets.row(at), shells.record(shells.at(at)))
        })
    }

    fn surface(&self, origin: &Origin) -> Option<raw::GameMaterial> {
        // SAFETY: a live manager's materials.
        unsafe { (origin.material != 0).then(|| bullet_flight::material(self.manager, u16::from(origin.material))).flatten() }
    }

    /// Makes the bullet of a shot: its rows, with the ids of its gun's and its round's rows of the match's setup.
    pub fn shoot(&mut self, shot: &Shot) -> InAir {
        let (gun, told, manager) = (shot.gun, shot.told, self.manager);
        // SAFETY: the gun and all the shot's arguments name are alive for the call.
        unsafe {
            let ammo = told.ammo().expect("bullet: its round");
            let start = bullet_flight::vector(told.start().expect("bullet: where from").numbers());
            let velocity = bullet_flight::vector(told.velocity().expect("bullet: how fast").numbers());
            let shooter = told.shooter().and_then(|shooter| Place::of_wire(read(shooter.place())));
            let item = gun.inventory_item();
            let origin = Origin {
                id: self.next_id(),
                shooter: shooter.expect("bullet: its shooter's place"),
                weapon: WeaponSlot::of_wire(read(item.inventory_slot()) as u8).expect("bullet: its gun's slot"),
                ammunition: raw::engine_ammo_ordinal(Some(gun), Some(ammo)),
                material: 0,
                pellet: read(told.quiet()),
                ricochets: 0,
                trajectory_changes: 0,
                stance: raw::engine_weapon_stance(Some(gun)) as u8 as i8,
            };
            let (flies, player) = match_setup::shot(self.thread, manager, gun, ammo, &origin);
            let round = flies.fired.round;
            // the shot's own shooter and whom it does not hit, as the game hands them
            let bound = Bound { owner: told.shooter(), ignored: told.ignored(), ..Bound::with(manager, player, gun, ammo, flies.fired) };
            // the gun's own answer at the shot: a blow's goes through its user's kit there
            let damage = raw::engine_weapon_damage(Some(gun), Some(ammo));
            let mut state = Bullet::shot(&round, damage, start, velocity, GameTime(read(told.now())));
            (state.damage, state.pierce) = mechanism::shot_by(self.thread, gun, state.damage, state.pierce);
            let mut whole = rows::Bullet {
                flight: match_state::column::Row::EMPTY,
                here: match_state::column::Row::EMPTY,
                config: Some(flies.config),
                power: match_state::column::Row::EMPTY,
                origin,
            };
            whole.put(&state);
            let shell = match_host::with(self.thread, |host| {
                let match_host::Bullets { state, shells, .. } = host.bullets();
                let at = state.bullets.push(whole).unwrap_or_else(|table| full(table));
                let shell = shells.take(at, origin.id);
                shells.record(shell)
            });
            shell.tracer_id().write(NONE);
            bullet_flight::publish(shell, &whole, &bound, None, 0, manager);
            InAir(shell)
        }
    }

    /// Gives a new bullet a tracer if its round has one.
    pub fn trace(&mut self, shot: &Shot, InAir(bullet): InAir) {
        // SAFETY: the shot's round and the manager's engine are alive; the shell is written.
        unsafe { self.traces(read(shot.told.ammo().expect("bullet: its round").traced()) != 0, bullet) };
    }

    /// # Safety
    /// `bullet` is a written shell.
    unsafe fn traces(&self, traced: bool, bullet: raw::Bullet) {
        // SAFETY: the caller's.
        unsafe {
            if traced && let Some(engine) = self.manager.engine() {
                raw::engine_add_tracer(Some(engine), Some(bullet));
            }
        }
    }

    /// Whether the way of the bullet at a place ended: its last stretch has no speed.
    pub fn is_over(&self, place: usize) -> bool {
        self.bullet(place).0.flight.velocity == Vec3::ZERO
    }

    /// Takes away what the bullet at a place has of the match's and of the game's. Its rows stay until those after it move
    /// down.
    pub fn end(&mut self, place: usize, goes: Goes) {
        let (whole, shell) = self.bullet(place);
        let now = self.head(|head| head.time);
        // SAFETY: a live manager's; the shell is written before the game reads it, and the tracer's number is the game's own.
        unsafe {
            if goes == Goes::Over
                && whole.power.max_damage_dealt > 0.0
                && let Some(statistics) = self.manager.core().expect("bullets: their world").statistics()
                && let Some(bound) = Bound::of(self.manager, self.thread, &whole)
            {
                bullet_flight::publish(shell, &whole, &bound, self.surface(&whole.origin), now.0, self.manager);
                raw::engine_statistics_bullet_over(Some(statistics), Some(shell));
            }
            self.untrace(shell);
        }
        match_host::with(self.thread, |host| {
            let match_host::Bullets { state, shells, .. } = host.bullets();
            shells.give(state.bullets.id(place).expect("bullets: a place without a bullet"));
        });
    }

    /// Takes a shell's tracer away, if the game gave it one.
    ///
    /// # Safety
    /// `shell` is one of the shells.
    unsafe fn untrace(&self, shell: raw::Bullet) {
        // SAFETY: the caller's; a live manager's engine.
        unsafe {
            if let Some(engine) = self.manager.engine()
                && read(shell.tracer_id()) != NONE
            {
                raw::engine_remove_tracer(Some(engine), Some(shell));
            }
        }
    }

    /// The bullet at `from` takes the place `to`.
    pub fn move_to(&mut self, to: usize, from: usize) {
        match_host::with(self.thread, |host| {
            let match_host::Bullets { state, shells, .. } = host.bullets();
            let (to, from) = (state.bullets.id(to), state.bullets.id(from));
            let (to, from) = (to.expect("bullets: a place without a bullet"), from.expect("bullets: a place without a bullet"));
            state.bullets.move_to(to, from);
            shells.move_to(to, from);
        });
    }

    pub fn keep_first(&mut self, count: usize) {
        match_host::with(self.thread, |host| host.bullets().state.bullets.keep_first(count));
    }

    /// The bullet at a place with the match around it, to fly; none when it has nothing to fly by (`Bound::of`).
    pub fn flying(&self, place: usize) -> Option<Flying<'t>> {
        let (whole, shell) = self.bullet(place);
        // SAFETY: a live manager's, on its thread; the shell is this bullet's while it is in the air.
        unsafe {
            let bound = Bound::of(self.manager, self.thread, &whole)?;
            Some(Flying::of(shell, whole, bound, self.surface(&whole.origin), self.manager, self.thread))
        }
    }

    /// A bullet has flown: its rows are what it is now.
    pub fn landed(&mut self, place: usize, flying: &Flying<'_>) {
        let whole = flying.rows();
        match_host::with(self.thread, |host| {
            let bullets = &mut host.bullets().state.bullets;
            let at = bullets.id(place).expect("bullets: a place without a bullet");
            bullets.flight[at] = whole.flight;
            bullets.here[at] = whole.here;
            bullets.power[at] = whole.power;
            bullets.origin[at] = whole.origin;
        });
    }

    /// The bullet at a place has nothing to fly by: its way ends here. Who shot it, and from which slot.
    pub fn lose(&mut self, place: usize) -> (u8, u8) {
        match_host::with(self.thread, |host| {
            let bullets = &mut host.bullets().state.bullets;
            let at = bullets.id(place).expect("bullets: a place without a bullet");
            bullets.flight[at].velocity = Vec3::ZERO;
            let origin = bullets.origin[at];
            (origin.shooter.wire(), origin.weapon.slot().wire())
        })
    }

    /// Shows the decals, sounds, sparks and tracers that the bullets queued on their way, the last one first.
    pub fn show(&mut self) {
        // SAFETY: a live manager's; the queue's entries are its own, each with its event and what the event holds.
        unsafe {
            while let Some(shown) = raw::engine_take_shown(Some(self.manager.queued())) {
                raw::engine_call_event(Some(shown.event()));
                raw::engine_model_instance_release(shown.resource().cast());
                raw::engine_forget_event(Some(shown.event()));
                raw::engine_give_shown(Some(self.manager.unused()), Some(shown));
            }
        }
    }

    /// Keeps the bullets with a state of the world: a copy of their rows.
    pub fn keep(&self, keeping: &Keeping) {
        match_host::with(self.thread, |host| host.keep(Part::Bullets, keeping.state, keeping.time));
    }

    /// The bullets become those of a state: a copy of the rows kept with it. Those of a world of another game, read where
    /// the game read it, are bound to their guns here, once, and kept with the state so. Each is put where its stretch has
    /// it, as a load does; who was in the air before keeps its shell and its tracer.
    pub fn become_those_of(&mut self, record: &SavedBullets<'_>, put_in_place: impl FnOnce(&[rows::Flight], &mut [Here], Vec3)) {
        let (manager, thread) = (self.manager, self.thread);
        let before = self.count();
        let restored = match_host::with(thread, |host| host.restore(Part::Bullets, record.from, record.time));
        if restored == Restored::Read {
            self.bind();
            let state = match record.from {
                Loaded::Read(state) | Loaded::Kept(state) => state,
            };
            match_host::with(thread, |host| host.keep(Part::Bullets, state, record.time));
        }
        if let Loaded::Read(_) = record.from {
            // the state's bytes have the bullets as they came, before what our patches keep with them
            // SAFETY: the reader is of the state's bullets, which begin with them.
            unsafe { record.reader.set_cursor(record.reader.cursor().add(rows::flying_len(self.count()))) };
        }
        // SAFETY: a live manager's gravity.
        let gravity = unsafe { bullet_flight::vector(manager.gravity()) };
        let (rebound, head) = match_host::with(thread, |host| {
            let match_host::Bullets { state, shells, .. } = host.bullets();
            let count = state.bullets.len();
            let bullets = &mut state.bullets;
            put_in_place(bullets.flight.first(count), bullets.here.first_mut(count), gravity);
            let rebound = shells.rebind(before, bullets.ids().map(|at| bullets.origin[at].id));
            (rebound, *state.head.get())
        });
        let now = head.time;
        // SAFETY: a live manager's own words, which are the state's now.
        unsafe {
            manager.now().write(head.time.0);
            manager.chance().write(head.seed);
            manager.next_id().write(head.next_id);
        }
        for shell in rebound.gone.into_iter().flatten() {
            let shell = match_host::with(thread, |host| host.bullets().shells.record(shell));
            // SAFETY: one of the shells.
            unsafe { self.untrace(shell) };
        }
        for place in (0..MAX_BULLETS).filter(|&place| rebound.came[place]) {
            let whole = match_host::with(thread, |host| {
                let match_host::Bullets { state, shells, .. } = host.bullets();
                let at = state.bullets.id(place).expect("bullets: a place without a bullet");
                let whole = state.bullets.row(at);
                let shell = shells.take(at, whole.origin.id);
                (whole, shells.record(shell))
            });
            let (whole, shell) = whole;
            // SAFETY: a shell nobody had; a live manager's; what the bullet names is found before it is written.
            unsafe {
                shell.tracer_id().write(NONE);
                if let Some(bound) = Bound::of(manager, thread, &whole) {
                    bullet_flight::publish(shell, &whole, &bound, self.surface(&whole.origin), now.0, manager);
                    self.traces(bound.strike.traced, shell);
                }
            }
        }
    }

    /// Gives every bullet that another game's bytes brought its config: the gun its shooter's slot holds now and the
    /// round of its rank there, with the round's drag, and the rank that gun gives the round (one past its list is its
    /// blow's). One whose slot holds no gun any more is over: its speed is taken, and the next tick takes it out.
    fn bind(&self) {
        for place in 0..self.count() {
            let whole = self.bullet(place).0;
            // one that is over already (its stretch has no speed) is bound as any other: until the next tick takes it
            // out it has its tracer, and the match counts what its hits did, as the original's loader had it
            if whole.config.is_some() {
                continue;
            }
            // SAFETY: a live manager's, on its thread, with the players of the state loaded before the bullets.
            let flies = unsafe { match_setup::bound(self.thread, self.manager, &whole.origin) };
            // what it struck is the match's material of that number: one the match has not is its default's, under
            // whose own number a world has it from then on (the original's loader, 0x32BDF7..0x32BE05)
            // SAFETY: a live material of the manager's table.
            let struck = self.surface(&whole.origin).map_or(0, |struck| unsafe { read(struck.id()) } as u8);
            match_host::with(self.thread, |host| {
                let bullets = &mut host.bullets().state.bullets;
                let at = bullets.id(place).expect("bullets: a place without a bullet");
                match flies {
                    Some((flies, rank)) => {
                        bullets.config[at] = Some(flies.config);
                        bullets.flight[at].drag = match_state::told::Unsaid(flies.fired.round.drag);
                        bullets.origin[at].ammunition = rank;
                        bullets.origin[at].material = struck;
                    }
                    None => bullets.flight[at].velocity = Vec3::ZERO,
                }
            });
        }
    }

    /// Where what our patches add to the record of the bullets is written.
    pub fn history_writer(&self, Writer(writer): Writer) -> Option<HistoryWriter<'t>> {
        // SAFETY: a live manager's, and the writer of the state being saved.
        unsafe { HistoryWriter::of(self.thread, self.manager, writer) }
    }

    pub fn history_reader(&self, record: &SavedBullets<'t>) -> Option<HistoryReader<'t>> {
        // SAFETY: a live manager's, and the reader of the state being loaded.
        unsafe { HistoryReader::of(self.thread, self.manager, record.reader) }
    }

    /// The manager's own words are what the game has of them: when its match's state has begun.
    fn adopt(&self) {
        let manager = self.manager;
        // SAFETY: a live manager's own words.
        let head = unsafe { Head { time: GameTime(read(manager.now())), seed: read(manager.chance()), next_id: read(manager.next_id()) } };
        match_host::with(self.thread, |host| host.bullets().state.head.set(head));
    }
}

impl<'t> SavedBullets<'t> {
    /// A state's bullets: `state` with what our patches wrote behind them at `reader`.
    ///
    /// # Safety
    /// `state` is a live kept state, and `reader` of its bullets' bytes, which outlive this.
    pub(super) unsafe fn of(state: raw::HistoryItem, reader: raw::BufferReader, thread: &'t Thread) -> SavedBullets<'t> {
        // SAFETY: the caller's.
        let (from, time) = unsafe { (Loaded::of(state), GameTime(read(state.time()))) };
        SavedBullets { reader, from, time, thread }
    }

    pub(super) fn reader(&self) -> raw::BufferReader {
        self.reader
    }

    pub fn thread(&self) -> &'t Thread {
        self.thread
    }
}

impl Keeping {
    /// # Safety
    /// `state` is the live state a world is being saved into, at `time`.
    pub(super) unsafe fn of(state: raw::HistoryItem, time: GameTime) -> Keeping {
        // SAFETY: the caller's.
        Keeping { state: StateId::of(state), time, writer: Writer(unsafe { state.bullets().writer() }) }
    }

    /// The writer of what our patches keep with the bullets.
    pub fn writer(&self) -> Writer {
        self.writer
    }
}

/// The game is about to write the bullets of a kept state as a world's bytes (`bullet_manager_history_item::serialize`
/// 0x323F90, for a hash, an upload and a dump). A state this game kept has none of them: the writer is handed a record whose
/// bytes are the kept rows written as the format has them, and behind them what our patches wrote into the state. A state
/// of another game's world has its bytes as they came.
pub fn written(ctx: &mut Context<'_>) {
    // SAFETY: before the call of the bullets' writer EBP is the live kept state that is being written.
    unsafe {
        let state = site::world_bytes_bullets::state(ctx).expect("bullets: whose bytes");
        if read(state.resolves()) != 0 {
            return;
        }
        let packet = state.bullets().packet();
        let behind = core::slice::from_raw_parts(packet.begin().cast_const(), read(packet.count()) as usize);
        let stands_in = match_host::with(ctx.thread(), |host| {
            let (kept, room) = host.kept_and_room(Part::Bullets, StateId::of(state));
            let flying = match_state::bullets::encode_flying(&kept.bullets, room);
            let flying = flying.unwrap_or_else(|fault| panic!("bullets: a kept world's bullets are not written: {fault:?}"));
            let end = flying + behind.len();
            let rest = room.get_mut(flying..end).expect("bullets: more behind a state's bullets than their bytes' room has");
            rest.copy_from_slice(behind);
            let (stands_in, bytes) = host.bullets_item();
            stands_in.set_bytes(bytes.cast_mut());
            stands_in.count().write(end as u32);
            stands_in
        });
        ctx.set_reg(Reg::Edi, stands_in.address());
    }
}
