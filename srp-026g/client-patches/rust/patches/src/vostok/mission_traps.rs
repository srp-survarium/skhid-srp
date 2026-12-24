//! The native side of a mission's own traps: the game's bear traps, in a set that is in nobody's
//! pocket. What is read of the game stands in docs/notes/bear_traps.md, "A mission's own traps".

use mission_rule::{TRAPS, TrapRow};
use ragdoll::math::sin_cos;

use super::context::Context;
use super::gun_cook::{self, CookId, Gun, Refusal};
use super::hook::Thread;
use super::nobodys_trap::Step;
use super::technical;
use super::world::{Player, floats, read};
use crate::raw;

/// The game's only trap, `base_trap` of the dictionary.
const TRAP_ITEM: u16 = 68;

/// The state of a trap that lies in wait (`booby_trap_core::switch_to_state`).
const ARMED: u32 = 1;

/// The core's list that a trap which lies has its tick in.
const DEVICE_LIST: u8 = 6;

/// What a placing's ray meets: the map's ground (get_visible_place_transform 0x3064B1).
const GROUND_GROUP: u32 = 0x404;
const GROUND_MASK: u32 = 0x202;
/// The bit of a collision group that a sensor has, a trap's among them.
const SENSOR_GROUP: u16 = 0x200;

/// The ground is looked for from this far above a point to this far below it, in metres.
const ABOVE: f32 = 0.5;
const BELOW: f32 = 1.5;

/// The world's start (`world.places_bound`): what the places hold is in its lists, the map's is not.
pub struct WorldStart<'t> {
    core: raw::CoreWorld,
    thread: &'t Thread,
}

impl<'t> WorldStart<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<Self> {
        // SAFETY: the core whose start runs.
        let core = unsafe { raw::site::world_places_bound::core(ctx) }?;
        Some(Self { core, thread: ctx.thread() })
    }

    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    /// Asks for the mission's set of traps. It takes its settings from the match of anyone in it.
    pub fn cook_traps(&self) -> Result<Gun, Refusal> {
        let anyone = self.anyone().ok_or(Refusal::NoContext)?;
        gun_cook::start_pocket(&anyone, TRAP_ITEM, u16::from(TRAPS))
    }

    /// A player of the first place that has one, in the match or not.
    fn anyone(&self) -> Option<Player<'t>> {
        // SAFETY: the core's vector of places, complete at its start; a place's players live as long
        // as the match.
        let this = unsafe {
            let (first, end) = (self.core.places()?, self.core.places_end()?);
            (0..end.index_from(first)?).find_map(|at| {
                let place = first.at(at);
                place.kit0().or_else(|| place.kit1()).or_else(|| place.kit2())
            })
        }?;
        Some(Player { this, thread: self.thread })
    }

    /// Puts the set's traps into the world, for as long as it lasts: into the list of what it saves,
    /// which has neither a count nor a name, so this place in it is part of the world's form; and
    /// into the list of what is drawn. The set itself is not drawn: it shows the trap that its holder
    /// is about to lay (0x247AB0), and asks him first.
    pub fn bind(&self, set: &Set<'_>) {
        // SAFETY: the set and its traps, whole and in no world yet; the core inside its start, as
        // every pocket's set is bound (0x2FC7D0); the game world's list of drawables, changed by no
        // one meanwhile.
        unsafe {
            raw::engine_trap_set_register(Some(set.this), Some(self.core));
            let Some(world) = set.this.game_world() else { return };
            for trap in set.traps() {
                let (list, drawable) = (world.drawables(), trap.drawable());
                drawable.set_prev(list.tail());
                drawable.set_next(None);
                match list.tail() {
                    Some(tail) if list.head().is_some() => tail.set_next(Some(drawable)),
                    _ => list.set_head(Some(drawable)),
                }
                list.set_tail(Some(drawable));
            }
        }
    }
}

/// The mission's set, with all its traps.
pub struct Set<'t> {
    this: raw::BoobyTrapSet,
    _thread: &'t Thread,
}

impl<'t> Set<'t> {
    /// The set that the cook `id` made; none before, or if it made another number of traps.
    pub fn made(thread: &'t Thread, id: CookId) -> Option<Set<'t>> {
        let item = gun_cook::pocket_item(thread, id)?;
        // SAFETY: the made inventory's live item, which its ticket keeps.
        let this = unsafe { technical::trap_set(item) }?;
        Self::whole(thread, this)
    }

    /// The set of a trap that is nobody's: the mission's, for no other set is nobody's.
    pub fn of(thread: &'t Thread, step: &Step) -> Option<Set<'t>> {
        // SAFETY: the live trap that is met, and its set.
        Self::whole(thread, unsafe { step.trap.set() }?)
    }

    /// `this` if it has all the traps of a mission's set.
    fn whole(thread: &'t Thread, this: raw::BoobyTrapSet) -> Option<Set<'t>> {
        // SAFETY: a live set of traps.
        let traps = unsafe { technical::trap_objects(this) };
        (traps == u16::from(TRAPS)).then_some(Set { this, _thread: thread })
    }

    fn traps(&self) -> impl Iterator<Item = raw::BoobyTrapCore> {
        let set = self.this;
        // SAFETY: `made` counted the vector's traps, which it has as long as the set lives.
        (0..usize::from(TRAPS)).filter_map(move |at| unsafe { set.trap_slots()?.at(at).trap() })
    }

    fn trap(&self, trap: TrapRow) -> Option<raw::BoobyTrapCore> {
        self.traps().nth(usize::from(trap.get()))
    }

    /// `trap` lies armed on the ground at `point`, facing along `yaw`, from `now` on, wherever it was
    /// before. False, and it lies nowhere, if there is no ground.
    pub fn lay(&self, trap: TrapRow, point: [f32; 3], yaw: f32, now: u32) -> bool {
        self.take(trap);
        let (Some(trap), Some(lie)) = (self.trap(trap), self.lie(point, yaw)) else { return false };
        // SAFETY: a trap of the set, bound to its world and out of it; then what a player's laying
        // does (insert 0x304E80), in its order, less the two words that name him.
        unsafe {
            let Some(core) = self.this.item().world() else { return false };
            let (list, tick) = (core.device_ticks(), trap.tick());
            *tick.list() = DEVICE_LIST;
            *list.count() = read(list.count()).wrapping_add(1);
            tick.set_previous(list.tail());
            tick.set_next(None);
            match list.tail() {
                Some(tail) if list.head().is_some() => tail.set_next(Some(tick)),
                _ => list.set_head(Some(tick)),
            }
            list.set_tail(Some(tick));
            raw::engine_trap_switch_state(Some(trap), ARMED);
            raw::engine_trap_insert_collision(Some(trap));
            raw::engine_trap_set_transform(Some(trap), lie.as_ptr());
            *trap.placed() = now;
        }
        true
    }

    /// Where a trap lies on the ground at `point`, as the game makes it for a player's: on the slope,
    /// turned the way it faces.
    fn lie(&self, [x, y, z]: [f32; 3], yaw: f32) -> Option<[f32; 16]> {
        let (origin, down) = ([x, y + ABOVE, z], [0.0, -1.0, 0.0]);
        let mut room = raw::RayResultStorage::zeroed();
        let ground = room.handle();
        let (sin, cos) = sin_cos(yaw);
        let mut facing = [0.0; 16];
        [facing[8], facing[10]] = [-sin, cos];
        let mut lie = [0.0; 16];
        // SAFETY: the set's physics world, the one a player's placing asks; the result, the facing
        // and the lie are ours. The ray changes nothing.
        unsafe {
            raw::engine_ray_test(self.this.physics(), Some(ground), origin.as_ptr(), down.as_ptr(), ABOVE + BELOW,
                                 GROUND_GROUP, GROUND_MASK, core::ptr::null(), 0);
            let hit = ground.object()?;
            // A trap's sensor is in the ray's way too: the game refuses that place (0x306591..0x3065A0).
            if raw::engine_collision_group(Some(hit)) & SENSOR_GROUP != 0 {
                return None;
            }
            let (point, normal): ([f32; 3], [f32; 3]) = (floats(ground.point()), floats(ground.normal()));
            raw::engine_trap_lie(point.as_ptr(), normal.as_ptr(), lie.as_mut_ptr(), facing.as_ptr());
        }
        Some(lie)
    }

    /// `trap` lies nowhere, whether it was armed, had caught somebody or was disarmed.
    pub fn take(&self, trap: TrapRow) {
        if let Some(trap) = self.trap(trap) {
            // SAFETY: a trap of the set; the game's own way for a pocket that is cleared.
            unsafe { raw::engine_trap_clear(Some(trap)) };
        }
    }

    /// Every trap out of the world, as a pocket's at the match's unload (0x2D0970).
    pub fn clear(&self) {
        // SAFETY: the live set.
        unsafe { raw::engine_trap_set_clear(Some(self.this)) };
    }

    /// Which of the set's traps somebody has stepped on.
    pub fn which(&self, step: &Step) -> Option<TrapRow> {
        let at = self.traps().position(|one| one.address() == step.trap.address())?;
        TrapRow::new(u8::try_from(at).ok()?)
    }
}
