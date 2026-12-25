//! A match's bullets in the game's memory, for patch 496 (bullet_manager). A bullet is a room of the manager's pool, and the
//! manager lists those in the air in a room for as many. The pool, and the queue of what bullets show, are the game's.

use core::sync::atomic::{AtomicU32, Ordering};

use engine_math::GameTime;
use game_core::bullets::Goes;

use super::artefact_hunt::RuleReader;
use super::bullet_flight::{self, Flying, NONE};
use super::context::Context;
use super::history::{HistoryReader, HistoryWriter};
use super::hook::Thread;
use super::world::read;
use crate::raw::{self, site};

/// The bullets of the match's one manager.
pub struct Bullets<'t> {
    manager: raw::BulletManager,
    thread: &'t Thread,
}

/// A bullet that the manager lists, or is about to.
#[derive(Clone, Copy)]
pub struct InAir(pub(super) raw::Bullet);

/// A shot of a gun's, as the game asks for its bullet.
pub struct Shot {
    gun: raw::Weapon,
    told: raw::EmitBulletArguments,
}

/// A world's record while its bullets are read.
pub struct SavedBullets<'t> {
    reader: raw::BufferReader,
    bullets: u32,
    thread: &'t Thread,
}

/// A world's record while its bullets are written.
#[derive(Clone, Copy)]
pub struct Writer(pub(super) raw::BufferWriter);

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
        let now = read(told.now());
        manager.now().write(now);
        Some((Bullets { manager, thread: ctx.thread() }, GameTime(now)))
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

pub fn saved<'t>(ctx: &'t Context<'_>) -> (Bullets<'t>, Writer) {
    use site::bullets_save as at;
    // SAFETY: at serialize's start EDI is the manager and the writer on the stack, alive for the call.
    unsafe {
        let manager = at::manager(ctx).expect("bullets: whose record");
        let writer = at::arguments(ctx).and_then(|told| told.writer()).expect("bullets: a world's writer");
        (Bullets::of(manager, ctx.thread()), Writer(writer))
    }
}

/// A world's record is read; what comes before its bullets is.
pub fn loaded<'t>(ctx: &'t Context<'_>) -> (Bullets<'t>, SavedBullets<'t>) {
    use site::bullets_load as at;
    // SAFETY: at deserialize's start EAX is the manager and the reader on the stack, alive for the call.
    unsafe {
        let bullets = Bullets::of(at::manager(ctx).expect("bullets: who reads a record"), ctx.thread());
        let record = bullets.record(at::arguments(ctx).and_then(|told| told.reader()).expect("bullets: a world's reader"));
        (bullets, record)
    }
}

pub fn forgotten<'t>(ctx: &'t Context<'_>) -> Bullets<'t> {
    // SAFETY: at destroy_all_bullets's start EDI is the manager.
    let manager = unsafe { site::bullets_forget::manager(ctx) };
    Bullets { manager: manager.expect("bullets: whose bullets are forgotten"), thread: ctx.thread() }
}

impl<'t> Bullets<'t> {
    /// # Safety
    /// `manager` is a live match's, on its own thread.
    pub(super) unsafe fn of(manager: raw::BulletManager, thread: &'t Thread) -> Self {
        Bullets { manager, thread }
    }

    /// A world's record of them, once what comes before its bullets is read.
    ///
    /// # Safety
    /// `reader` is of a world's bullets, and outlives the record.
    pub(super) unsafe fn record(&self, reader: raw::BufferReader) -> SavedBullets<'t> {
        // SAFETY: the caller's, and `of`'s contract.
        unsafe {
            let [now, chance, next, bullets] = RuleReader::from_raw(self.thread, Some(reader))
                .parse(|from| Some([from.u32()?, from.u32()?, from.u32()?, from.u32()?]))
                .expect("bullets: a world that ends early");
            self.manager.now().write(now);
            self.manager.chance().write(chance);
            self.manager.next_id().write(next);
            SavedBullets { reader, bullets, thread: self.thread }
        }
    }

    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    fn list(&self) -> raw::BulletSlot {
        // SAFETY: `Bullets` is of a manager that is alive.
        unsafe { self.manager.bullets_begin() }.expect("bullets: their list")
    }

    pub fn count(&self) -> usize {
        // SAFETY: as in `list`.
        let end = unsafe { self.manager.bullets_end() }.expect("bullets: their list's end");
        (end.address() - self.list().address()) as usize / size_of::<u32>()
    }

    /// The bullet of a place under `count`.
    pub fn bullet(&self, place: usize) -> InAir {
        assert!(place < self.count(), "bullets: a place without a bullet");
        // SAFETY: as in `list`; the place is one of the list's, and each names a bullet.
        InAir(unsafe { self.list().at(place).bullet() }.expect("bullets: a place's bullet"))
    }

    pub fn set_bullet(&mut self, place: usize, InAir(bullet): InAir) {
        assert!(place < self.count(), "bullets: a place without a bullet");
        // SAFETY: as in `bullet`.
        unsafe { self.list().at(place).set_bullet(Some(bullet)) };
    }

    pub fn keep_first(&mut self, count: usize) {
        assert!(count <= self.count(), "bullets: more than there are");
        // SAFETY: as in `bullet`.
        unsafe { self.manager.set_bullets_end(Some(self.list().at(count))) };
    }

    fn pool(&self) -> raw::BulletPool {
        // SAFETY: as in `list`.
        unsafe { self.manager.pool() }.expect("bullets: their pool")
    }

    /// Whether the pool has no room for one more.
    pub fn is_full(&self) -> bool {
        // SAFETY: the manager's own.
        unsafe { read(self.pool().held()) == read(self.pool().room()) }
    }

    fn room(&self) -> raw::Bullet {
        // SAFETY: the manager's own.
        unsafe { raw::engine_bullet_room(Some(self.pool())) }.expect("bullets: room for one more")
    }

    /// Makes the bullet of a shot.
    pub fn shoot(&mut self, shot: &Shot) -> InAir {
        let room = self.room();
        // SAFETY: as in `list`; the room is of the pool's, and the shot's things are alive for its call.
        unsafe {
            let id = read(self.manager.next_id());
            self.manager.next_id().write(id.wrapping_add(1));
            bullet_flight::make(self.thread, room, id, shot.gun, shot.told);
        }
        InAir(room)
    }

    /// Lists a new bullet, and gives it a tracer if its round has one.
    pub fn list_new(&mut self, InAir(bullet): InAir) {
        // SAFETY: as in `list`; the bullet was made. The list has room for as many as the pool.
        unsafe {
            if read(bullet.ammo().expect("bullets: a bullet's round").traced()) != 0
                && let Some(engine) = self.manager.engine()
            {
                raw::engine_add_tracer(Some(engine), Some(bullet));
            }
            let end = self.manager.bullets_end().expect("bullets: their list's end");
            assert!(Some(end) != self.manager.bullets_room_end(), "bullets: more than they have room for");
            end.set_bullet(Some(bullet));
            self.manager.set_bullets_end(Some(end.at(1)));
        }
    }

    /// Whether its way ended: its last stretch has no speed.
    pub fn is_over(&self, InAir(bullet): InAir) -> bool {
        // SAFETY: a listed bullet.
        unsafe { bullet_flight::stands(bullet) }
    }

    /// Takes away what a bullet has of the match's, and gives its room back.
    pub fn end(&mut self, InAir(bullet): InAir, goes: Goes) {
        // SAFETY: as in `list`; the bullet has its room until the pool gets it back, in the queue's own way.
        unsafe {
            if goes == Goes::Over
                && read(bullet.dealt()) > 0.0
                && let Some(statistics) = self.manager.core().expect("bullets: their world").statistics()
            {
                raw::engine_statistics_bullet_over(Some(statistics), Some(bullet));
            }
            if let Some(engine) = self.manager.engine()
                && read(bullet.tracer_id()) != NONE
            {
                raw::engine_remove_tracer(Some(engine), Some(bullet));
            }
            let pool = self.pool();
            bullet.vtable().write(raw::image::BULLET_VTABLE);
            let mut top = [bullet.address(), 0];
            raw::engine_give_bullet_room(Some(pool.free()), top.as_mut_ptr());
            AtomicU32::from_ptr(pool.held()).fetch_sub(1, Ordering::SeqCst);
        }
    }

    pub fn flying(&self, InAir(bullet): InAir) -> Flying<'t> {
        // SAFETY: a listed bullet of this manager's.
        unsafe { Flying::of(bullet, self.manager, self.thread) }
    }

    /// Shows the decals, sounds, sparks and tracers that the bullets queued on their way, the last one first.
    pub fn show(&mut self) {
        // SAFETY: as in `list`; the queue's entries are the manager's own, each with its event and what the event holds.
        unsafe {
            while let Some(shown) = raw::engine_take_shown(Some(self.manager.queued())) {
                raw::engine_call_event(Some(shown.event()));
                raw::engine_model_instance_release(shown.resource().cast());
                raw::engine_forget_event(Some(shown.event()));
                raw::engine_give_shown(Some(self.manager.unused()), Some(shown));
            }
        }
    }

    /// Writes the record of the bullets, each one's after what comes before them all.
    pub fn save(&self, Writer(writer): Writer) {
        // SAFETY: as in `list`. A writer copies its value, a local, before it returns; the names are terminated statics.
        unsafe {
            let word = |name: &core::ffi::CStr, value: u32| {
                let (file, function) = (c"bullet_manager.rs".as_ptr().cast(), c"bullet_manager::save".as_ptr().cast());
                raw::engine_write_u32((&raw const value).cast(), Some(writer), file, 0, function, name.as_ptr().cast());
            };
            word(c"m_current_time_in_ms", read(self.manager.now()));
            word(c"m_random.seed()", read(self.manager.chance()));
            word(c"m_current_bullet_id", read(self.manager.next_id()));
            word(c"m_bullets.size()", self.count() as u32);
            for place in 0..self.count() {
                bullet_flight::save(self.bullet(place).0, writer);
            }
        }
    }

    /// Makes the next bullet of a record.
    pub fn load(&mut self, record: &SavedBullets<'_>) -> InAir {
        let room = self.room();
        // SAFETY: as in `list`; the room is of the pool's.
        unsafe { bullet_flight::load(self.thread, room, self.manager, record.reader) };
        InAir(room)
    }

    /// Where what our patches add to the record of the bullets is written.
    pub fn history_writer(&self, Writer(writer): Writer) -> Option<HistoryWriter<'t>> {
        // SAFETY: as in `list`.
        unsafe { HistoryWriter::of(self.thread, self.manager, writer) }
    }

    pub fn history_reader(&self, record: &SavedBullets<'t>) -> Option<HistoryReader<'t>> {
        // SAFETY: as in `list`.
        unsafe { HistoryReader::of(self.thread, self.manager, record.reader) }
    }

    pub(super) fn raw(&self) -> raw::BulletManager {
        self.manager
    }
}

impl<'t> SavedBullets<'t> {
    /// How many bullets it has.
    pub fn bullets(&self) -> u32 {
        self.bullets
    }

    pub(super) fn reader(&self) -> raw::BufferReader {
        self.reader
    }

    pub fn thread(&self) -> &'t Thread {
        self.thread
    }
}
