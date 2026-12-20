//! The range desk borrows the unregistered weapon's scene, never its mutable state.
//! Retained models belong to that one preview. A model query uses the same member
//! callback as an inventory cook, in a disjoint range of callback numbers.

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};
use weapon_modules::Affine;
use weapon_pickup::WeaponSlot;

use super::{FITTED, Fit, SKELETON_MODEL, STATIC_MODEL, WeaponId};
use crate::attachments::assembly::{self, LIMIT, Mesh, Plan};
use crate::raw;
use crate::weapon_balance::{self, Shape};
use crate::vostok::carry_flower::Model;
use crate::vostok::carry_runtime::Scene;
use crate::vostok::gun_cook::{self, Gun};
use crate::vostok::pickup::{self, GunBox};
use crate::vostok::world::{floats, read};
use crate::vostok::{Lock, Thread};

struct Models([Option<Model>; LIMIT]);

// SAFETY: the references are atomic. The callback and the desk exchange ownership
// under locks. Only the game thread presents or removes a retained instance.
unsafe impl Send for Models {}

impl Models {
    const fn empty() -> Self {
        Self([const { None }; LIMIT])
    }

    /// # Safety
    /// The live callback result for our request of exactly these model classes.
    unsafe fn receive(result: raw::QueriesResult, count: usize) -> Option<Self> {
        // SAFETY: the caller holds this result and we check its size before indexing.
        if unsafe { read(result.count()) } as usize != count { return None; }
        let mut models = Self::empty();
        for (i, slot) in models.0.get_mut(..count)?.iter_mut().enumerate() {
            // SAFETY: one live result in the array above, retained through the increment.
            *slot = Some(unsafe { Model::retain(result.results().at(i).model()?) });
        }
        Some(models)
    }
}

enum Delivery {
    Idle,
    Waiting(u32, usize),
    Ready(u32, Option<Models>),
}

static DELIVERY: Lock<Delivery> = Lock::new(Delivery::Idle);
static SERIAL: AtomicU32 = AtomicU32::new(0);
const MODEL_QUERY: u32 = 1 << 31;
const _: () = assert!(MODEL_QUERY > gun_cook::TICKETS as u32);

/// # Safety
/// Called only from the resource callback with the result alive through the call.
pub(in crate::vostok) unsafe fn delivered(thread: &Thread, ticket: u32, result: Option<raw::QueriesResult>) {
    let count = DELIVERY.with(thread, |state| match *state {
        Delivery::Waiting(number, count) if number == ticket => Some(count),
        _ => None,
    });
    let Some(count) = count else { return }; // already closed or superseded
    // SAFETY: this ticket was bound to this many skeleton/static requests by Query::start.
    let mut held = result.and_then(|result| unsafe { Models::receive(result, count) });
    DELIVERY.with(thread, |state| {
        if matches!(*state, Delivery::Waiting(number, _) if number == ticket) {
            *state = Delivery::Ready(ticket, held.take());
        }
    });
}

struct Query(u32);

impl Query {
    fn start(thread: &Thread, requests: &[[u32; 2]]) -> Option<Self> {
        let allocator = gun_cook::allocator()?;
        let mut callback = raw::QueryCallbackStorage::zeroed();
        let member = gun_cook::cooked_entry as unsafe extern "thiscall" fn(u32, u32) as *const c_void;
        let number = SERIAL.fetch_add(1, Ordering::Relaxed) | MODEL_QUERY;
        // SAFETY: our stack storage and the game's own member binding, with a unique
        // nonzero object number which the member compares without dereferencing.
        let bound = unsafe { raw::engine_bind_member_callback(Some(callback.handle()), member, 0, number, 0) }?;
        DELIVERY.with(thread, |state| {
            if !matches!(state, Delivery::Idle) { return None; }
            *state = Delivery::Waiting(number, requests.len());
            Some(())
        })?;
        let mut users = [core::ptr::null_mut::<c_void>(); LIMIT];
        // SAFETY: Draft built at most LIMIT {path, class} rows from the dictionary.
        // As with the inventory query, the engine copies these rows, the null user
        // data and the callback before returning. It can dispatch with no lock held.
        unsafe {
            raw::engine_query_resources(requests.as_ptr().cast(), requests.len() as u32,
                bound.address() as usize as *mut c_void, allocator, users.as_mut_ptr().cast(),
                core::ptr::null_mut(), 1);
        }
        Some(Self(number))
    }

    fn take(&self, thread: &Thread) -> Delivery {
        DELIVERY.with(thread, |state| match *state {
            Delivery::Waiting(number, _) | Delivery::Ready(number, _) if number == self.0 =>
                core::mem::replace(state, Delivery::Idle),
            _ => Delivery::Idle,
        })
    }
}

impl Drop for Query {
    fn drop(&mut self) {
        // SAFETY: the desk owns this token from a game hook until completion or
        // teardown in a game hook. Release any delivered models outside the lock.
        let thread = unsafe { Thread::new() };
        drop(self.take(&thread));
    }
}

fn weapon(thread: &Thread, gun: &Gun) -> Option<raw::Weapon> {
    let inventory = gun_cook::inventory(thread, gun.id())?;
    // SAFETY: this unregistered gun owns the made inventory, and cooked_gun verifies
    // the slot's native weapon interface. Used only with the gun held in this hook.
    Some(unsafe { pickup::cooked_gun(inventory, WeaponSlot::First)?.1.weapon() })
}

/// Geometry of an already cooked gun. Fitted copies have exactly the same
/// split body, parts and locators as a desk edit. Their clips can differ.
///
/// # Safety
/// The caller owns a made client weapon and its skeleton for the whole call.
pub(in crate::vostok) unsafe fn measured(thread: &Thread, weapon: raw::Weapon, id: weapon_modules::DictId) -> Option<Shape> {
    let stock = weapon_balance::whole(thread, id)?;
    let Some(known) = super::kept(thread, WeaponId::of(weapon)) else { return Some(stock) };
    let plan = assembly::from_named(thread, known.named)?;
    let mut room = [Affine::IDENTITY.matrix(); crate::vostok::draw::MAX_BONES];
    // SAFETY: the caller holds this made weapon with its skinned body.
    let bones = unsafe { pickup::bind_pose(weapon.model()?, &mut room) }?;
    weapon_balance::fitted(thread, &plan, &plan.frames(bones)?)
}

pub fn original(thread: &Thread, gun: &Gun, id: u16) -> Option<Shape> {
    let weapon = weapon(thread, gun)?;
    let id = weapon_modules::DictId::new(id)?;
    // SAFETY: this gun owns the made weapon and its skeleton until the call returns.
    unsafe { measured(thread, weapon, id) }
        .or_else(|| pickup::gun_box(thread, gun.id(), WeaponSlot::First).map(Shape::from_box))
}

fn scene(thread: &Thread, gun: &Gun) -> Option<Scene> {
    let weapon = weapon(thread, gun)?;
    // SAFETY: the desk is cleared before the gun's live client world goes away.
    unsafe { Scene::of_world(weapon.world()?) }
}

/// A fitted inventory already has separate render instances. Its held parts are in
/// resolution order. Its primary optic belongs to the weapon, after those parts.
fn seed(thread: &Thread, gun: &Gun) -> Option<(Plan, Models)> {
    let weapon = weapon(thread, gun)?;
    let id = WeaponId::of(weapon);
    let known = super::kept(thread, id)?;
    let plan = assembly::from_named(thread, known.named)?;
    if known.body != plan.body() { return None; }
    let mut models = Models::empty();
    // SAFETY: gun holds the native weapon and its own skinned instance.
    models.0[0] = Some(unsafe { Model::retain(weapon.model()?) });
    let used = FITTED.with(thread, |fitted| {
        let Fit::Held { kept, parts, ammo: None } = fitted.find(id)? else { return None };
        if kept.named != known.named || kept.body != known.body { return None; }
        let parts = parts.all();
        for (i, part) in parts.iter().enumerate() {
            // SAFETY: the locked entry holds each part through its increment.
            *models.0.get_mut(i + 1)? = Some(unsafe { Model::retain(part.model.get()) });
        }
        Some(1 + parts.len())
    })?;
    match plan.layers().count().checked_sub(used)? {
        0 => {}
        1 => {
            // SAFETY: gun retains the weapon's optic and its idle model.
            *models.0.get_mut(used)? = Some(unsafe { Model::retain(weapon.optics()?.model()?) });
        }
        _ => return None,
    }
    Some((plan, models))
}

/// The previous picture continues to draw while only its missing models load.
pub struct Draft {
    plan: Plan,
    models: Models,
    query: Option<Query>,
}

impl Draft {
    pub fn begin(thread: &Thread, gun: &Gun, plan: Plan, before: Option<&Picture>) -> Option<Self> {
        let initial = if before.is_none() { seed(thread, gun) } else { None };
        let source = before.map(|p| (&p.plan, &p.models))
            .or_else(|| initial.as_ref().map(|(plan, models)| (plan, models)));
        let indices = plan.indices_in(source.map(|(plan, _)| plan));
        let mut requests = [[0; 2]; LIMIT];
        let mut count = 0;
        let mut models = Models::empty();
        for (i, layer) in plan.layers().enumerate() {
            if let Some(from) = indices[i] {
                let held = source?.1.0[from].as_ref()?;
                // SAFETY: the previous picture or the initial set retains this model.
                models.0[i] = Some(unsafe { Model::retain(held.get()) });
            } else {
                let (path, class) = match layer.mesh() {
                    Mesh::Body(path) => (path, SKELETON_MODEL),
                    Mesh::Part(path) => (path, STATIC_MODEL),
                };
                requests[count] = [path.as_ptr() as usize as u32, class];
                count += 1;
            }
        }
        let query = if count == 0 { None } else { Some(Query::start(thread, &requests[..count])?) };
        Some(Self { plan, models, query })
    }

    pub fn ready(&self, thread: &Thread) -> bool {
        self.query.as_ref().is_none_or(|query| DELIVERY.with(thread, |state| {
            !matches!(*state, Delivery::Waiting(number, _) if number == query.0)
        }))
    }

    pub fn finish(mut self, thread: &Thread) -> Option<(Picture, usize)> {
        let mut requested = 0;
        if let Some(query) = self.query.take() {
            let Delivery::Ready(_, Some(mut arrived)) = query.take(thread) else { return None };
            for slot in &mut self.models.0[..self.plan.layers().count()] {
                if slot.is_none() {
                    *slot = Some(arrived.0[requested].take()?);
                    requested += 1;
                }
            }
        }
        let body = self.models.0[0].as_ref()?.get();
        let mut room = [Affine::IDENTITY.matrix(); crate::vostok::draw::MAX_BONES];
        // SAFETY: the first layer is always a retained class 16 skeleton, from the
        // cooked weapon or our own checked query. Validate all locators before use.
        let bones = unsafe { pickup::bind_pose(body, &mut room) }?;
        let frames = self.plan.frames(bones)?;
        // SAFETY: the same retained skeleton, and its original resource's model box.
        let bounds = unsafe {
            let resource = body.render_instance().instance()?.skeleton().original()?;
            GunBox::parse(floats::<6>(resource.bounds()))?
        };
        let shape = weapon_balance::fitted(thread, &self.plan, &frames).unwrap_or_else(|| Shape::from_box(bounds));
        Some((Picture { plan: self.plan, models: self.models, frames, shape }, requested))
    }
}

pub struct Picture {
    plan: Plan,
    models: Models,
    frames: [Affine; LIMIT],
    shape: Shape,
}

impl Picture {
    pub fn shape(&self) -> Shape { self.shape }
    pub fn count(&self) -> usize { self.plan.layers().count() }

    pub fn show(&self, thread: &Thread, gun: &Gun, transform: &[f32; 16]) -> bool {
        let Some(scene) = scene(thread, gun) else { return false };
        let body = Affine::from_matrix(transform);
        for (i, model) in self.models.0.iter().flatten().enumerate() {
            let held = model.get();
            let at = self.frames[i].then(&body).matrix();
            // SAFETY: these are our retained preview instances in this live gun's
            // scene. Only the first instance has a skeleton. Skin it once on insertion.
            unsafe {
                let added = i == 0 && !Scene::has(held);
                Scene::as_world(held);
                scene.present(held, &at);
                if added {
                    let mut room = [Affine::IDENTITY.matrix(); crate::vostok::draw::MAX_BONES];
                    let Some(bones) = pickup::bind_pose(held, &mut room) else { return false };
                    scene.skin(held, bones);
                }
            }
        }
        true
    }

    pub fn hide(&self, thread: &Thread, gun: &Gun, keep: Option<&Picture>) {
        let Some(scene) = scene(thread, gun) else { return };
        for model in self.models.0.iter().flatten() {
            let reused = keep.is_some_and(|p| p.models.0.iter().flatten()
                .any(|held| held.get().address() == model.get().address()));
            if !reused {
                // SAFETY: this picture holds the instance until it leaves the scene.
                unsafe { scene.remove(model.get()) };
            }
        }
    }
}
