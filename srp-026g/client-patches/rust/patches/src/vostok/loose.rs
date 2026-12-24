//! What lies loose in the physics world, a grenade that flies or a battery: its body there, which every step moves.

use super::closest_points;
use super::world::floats;
use crate::frame::{GameMatrix, flip, to_game};
use crate::raw;

pub(super) struct Loose {
    world: raw::BulletPhysicsWorld,
    body: raw::BtDynamicRigidBody,
}

impl Loose {
    /// # Safety
    /// `body` is a live thing's, made with its Bullet body, and `world` the live physics world that it is in or comes into, on
    /// the thread that ticks it.
    pub(super) unsafe fn of(body: Option<raw::BtDynamicRigidBody>, world: raw::BulletPhysicsWorld) -> Loose {
        Loose { world, body: body.expect("loose: a body") }
    }

    pub(super) fn object(&self) -> raw::BtRigidBody {
        // SAFETY: `of`'s contract.
        unsafe { self.body.bullet().expect("loose: a body") }
    }

    /// It comes into its world as `is`, a thing that `meets` those: a hit of it is a hit of `owner`.
    ///
    /// # Safety
    /// It is in no world. `owner` lives until it leaves.
    pub(super) unsafe fn enter(&self, owner: raw::GameObject, place: &GameMatrix, is: u32, meets: u32) {
        self.stand(place);
        // SAFETY: the caller's.
        unsafe {
            self.body.owner().write(owner.address());
            raw::engine_physics_add_body(Some(self.world), Some(self.body), is, meets);
        }
    }

    /// # Safety
    /// It is in its world.
    pub(super) unsafe fn leave(&self) {
        // SAFETY: the caller's.
        unsafe { raw::engine_physics_remove_body(Some(self.world), Some(self.body), 1) };
    }

    pub(super) fn place(&self) -> GameMatrix {
        // SAFETY: `of`'s contract.
        to_game(&unsafe { closest_points::transform(self.object().object().transform()) })
    }

    pub(super) fn stand(&self, place: &GameMatrix) {
        // SAFETY: `of`'s contract.
        unsafe { raw::engine_body_set_transform(Some(self.body), place.as_ptr()) };
    }

    /// What its world knows of where it is follows its place.
    pub(super) fn update(&self) {
        // SAFETY: `of`'s contract.
        unsafe { raw::engine_physics_update(Some(self.world), raw::engine_body_object(Some(self.body))) };
    }

    pub(super) fn put(&self, place: &GameMatrix) {
        self.stand(place);
        self.update();
    }

    /// How fast it goes, and how fast it turns.
    pub(super) fn speeds(&self) -> [[f32; 3]; 2] {
        // SAFETY: `of`'s contract.
        unsafe { [floats(self.object().linear()), floats(self.object().angular())].map(flip) }
    }

    pub(super) fn set_speeds(&self, [goes, turns]: [[f32; 3]; 2]) {
        let body = self.body.address() as usize as *mut _;
        // SAFETY: `of`'s contract.
        unsafe {
            raw::engine_body_set_linear_velocity(goes.as_ptr(), body);
            raw::engine_body_set_angular_velocity(turns.as_ptr(), body);
        }
    }

    /// It is pushed and turned so hard, and wakes.
    pub(super) fn push(&self, [goes, turns]: [[f32; 3]; 2]) {
        // SAFETY: `of`'s contract.
        unsafe {
            raw::engine_body_shove(Some(self.body), goes.as_ptr());
            raw::engine_body_spin(Some(self.body), turns.as_ptr());
        }
    }
}
