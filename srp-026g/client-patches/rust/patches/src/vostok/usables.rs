//! What a player can use in the game's memory, for patch 513 (usables): a battery, a container of an anomaly or of a team,
//! an ammo crate, a trap. Each knows the shapes that a player who uses it looks at, and who uses it now. All of it goes on on
//! the match's own thread.

use alloc::vec::Vec;
use core::iter::successors;

use engine_math::GameTime;
use game_core::statistics::Place;

use super::artefact_hunt::RuleReader;
use super::context::{Context, Reg};
use super::hook::Thread;
use super::respawn::player_of;
use super::saving::Saving;
use super::sensors::Area;
use super::world::{read, write_floats};
use crate::frame::GameMatrix;
use crate::raw::{self, site};

/// How many places of players it has room for.
const PLACES: usize = 20;

#[derive(Clone, Copy)]
pub(super) struct Usable(raw::UsableObject);

impl Usable {
    /// # Safety
    /// `raw` is a live thing's, on the thread that ticks its world. Whoever uses it is live as long as they do.
    pub unsafe fn of(raw: raw::UsableObject) -> Self {
        Usable(raw)
    }

    fn areas(self) -> impl Iterator<Item = Area> + Clone {
        // SAFETY: `of`'s contract.
        unsafe { Area::all(self.0.geometries(), read(self.0.geometry_count())) }
    }

    pub fn enter(self, physics: raw::BulletPhysicsWorld) {
        self.areas().for_each(|area| area.heard_by(self.0.address(), physics));
    }

    pub fn leave(self) {
        self.areas().for_each(|area| area.left_by(self.0.address()));
    }

    pub fn place(self) -> GameMatrix {
        self.areas().next().expect("usables: a shape").place()
    }

    pub fn users(self) -> impl Iterator<Item = raw::UsableUser> + Clone {
        // SAFETY: `of`'s contract.
        successors(unsafe { self.0.first_user() }, |user| unsafe { user.next() })
    }

    /// Another player uses it, after those who do.
    fn add(self, user: raw::UsableUser) {
        // SAFETY: `of`'s contract.
        unsafe {
            user.set_next(None);
            user.set_used(Some(self.0));
            match self.0.last_user() {
                Some(last) => last.set_next(Some(user)),
                None => self.0.set_first_user(Some(user)),
            }
            self.0.set_last_user(Some(user));
            self.0.user_count().write(read(self.0.user_count()) + 1);
        }
    }

    pub fn begin(self, user: raw::UsableUser, now: GameTime) {
        self.add(user);
        // SAFETY: `of`'s contract.
        unsafe { user.started().write(now.0) };
    }

    fn end(self, user: raw::UsableUser) {
        // SAFETY: `of`'s contract.
        unsafe {
            user.set_used(None);
            user.started().write(0);
            write_floats(user.offset(), [0.0; 3]);
            write_floats(user.point(), [0.0; 3]);
            user.progress().write(0.0);
        }
        let before = self.users().take_while(|&one| one != user).last();
        if !self.users().any(|one| one == user) {
            return;
        }
        // SAFETY: as above: they are in the list, after who is before them or first.
        unsafe {
            let after = user.next();
            match before {
                Some(before) => before.set_next(after),
                None => self.0.set_first_user(after),
            }
            if after.is_none() {
                self.0.set_last_user(before);
            }
            self.0.user_count().write(read(self.0.user_count()) - 1);
        }
    }

    /// Nobody uses it any more.
    pub fn end_all(self) {
        while let Some(user) = self.users().last() {
            self.end(user);
        }
    }

    /// As in a world that is loaded, whose players say themselves what they use.
    pub fn forget_users(self) {
        // SAFETY: `of`'s contract.
        unsafe {
            self.0.set_first_user(None);
            self.0.set_last_user(None);
            self.0.user_count().write(0);
        }
    }

    pub fn save(self, writer: Option<raw::BufferWriter>, thread: &Thread) {
        // SAFETY: `of`'s contract; the writer is the world's that is saved.
        unsafe {
            let to = Saving::of(writer, c"survarium::usable_object::serialize_usable_object", thread);
            to.u8(c"static_cast< u8 > ( m_usable_object_users.size() )", read(self.0.user_count()) as u8);
            for user in self.users() {
                to.u8(c"i->owner.id", read(user.player().expect("usables: who uses it").place()));
            }
        }
    }

    /// Who uses it is known by their places until the players of the loaded world are there.
    pub fn load(self, reader: Option<raw::BufferReader>, thread: &Thread) {
        self.forget_users();
        // SAFETY: `of`'s contract; the reader is the world's that is loaded, and it has room for so many places.
        unsafe {
            let places = RuleReader::from_raw(thread, reader).parse(|from| {
                let count = from.u8()?;
                from.take(count.into()).map(Vec::from)
            });
            let places = places.expect("usables: a world with its users");
            let first = self.0.loaded();
            let end = self.0.loaded_end();
            let known = end.offset_from(first) as usize;
            assert!(known + places.len() <= PLACES, "usables: more users than a match has players");
            places.iter().enumerate().for_each(|(at, &place)| end.add(at).write(place));
            self.0.set_loaded_end(end.add(places.len()));
        }
    }

    /// The players of the world that was loaded are there now. Who uses it is the player of their place's kit, whether that
    /// place still plays or not (0x2F8520: the world's places, not who is active): nothing ends the use of somebody who
    /// leaves the match, so a world has them in the list until their place plays again. `_thread`: the match's own.
    pub fn resolve(self, world: raw::CoreWorld, _thread: &Thread) {
        // SAFETY: `of`'s contract; the world is live, and has a player of the kit of each of its places.
        unsafe {
            let first = self.0.loaded();
            let count = self.0.loaded_end().offset_from(first) as usize;
            for at in 0..count {
                let place = Place::new(read(first.add(at))).expect("usables: a place of the match");
                self.add(player_of(world, place).use_user());
            }
            self.0.set_loaded_end(first);
        }
    }
}

/// One comes into the physics world with what it is.
pub fn enter(ctx: &mut Context<'_>) {
    use site::usables_enter as at;
    // SAFETY: at insert's start a live thing and the physics world are on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("usables: insert's arguments");
        Usable::of(told.usable().expect("usables: which")).enter(told.physics().expect("usables: a physics world"));
    }
}

/// and leaves it.
pub fn leave(ctx: &mut Context<'_>) {
    use site::usables_leave as at;
    // SAFETY: at remove's start a live thing is on the stack.
    unsafe { Usable::of(at::arguments(ctx).and_then(|told| told.usable()).expect("usables: which")).leave() }
}

pub fn place(ctx: &mut Context<'_>) {
    use site::usables_place as at;
    // SAFETY: at get_transform's start ECX is a live thing, and the room for the answer is on the stack.
    let to = unsafe {
        let to = at::arguments(ctx).expect("usables: get_transform's arguments").place();
        write_floats(to, Usable::of(at::usable(ctx).expect("usables: which")).place());
        to
    };
    ctx.set_reg(Reg::Eax, to as u32);
}

/// A player begins to use one,
pub fn begin(ctx: &mut Context<'_>) {
    use site::usables_begin as at;
    // SAFETY: at use_initialize's start ECX is a live thing, and who uses it and since when are on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("usables: use_initialize's arguments");
        let usable = Usable::of(at::usable(ctx).expect("usables: which"));
        usable.begin(told.user().expect("usables: who uses it"), GameTime(read(told.time())));
    }
}

/// and does no more.
pub fn end(ctx: &mut Context<'_>) {
    use site::usables_end as at;
    // SAFETY: as `begin`.
    unsafe {
        let user = at::arguments(ctx).and_then(|told| told.user()).expect("usables: who uses it");
        Usable::of(at::usable(ctx).expect("usables: which")).end(user);
    }
}

pub fn save(ctx: &mut Context<'_>) {
    use site::usables_save as at;
    // SAFETY: at serialize_usable_object's start EAX is a live thing and EDI the writer of the world that is saved.
    unsafe { Usable::of(at::usable(ctx).expect("usables: which")).save(at::writer(ctx), ctx.thread()) }
}

pub fn load(ctx: &mut Context<'_>) {
    use site::usables_load as at;
    // SAFETY: at deserialize_usable_object's start EAX is a live thing and EDI the reader of the world that is loaded.
    unsafe { Usable::of(at::usable(ctx).expect("usables: which")).load(at::reader(ctx), ctx.thread()) }
}

pub fn resolve(ctx: &mut Context<'_>) {
    use site::usables_resolve as at;
    // SAFETY: at the method's start ECX is a live thing and ESI the world that was loaded.
    unsafe {
        let world = at::world(ctx).expect("usables: whose world");
        Usable::of(at::usable(ctx).expect("usables: which")).resolve(world, ctx.thread());
    }
}
