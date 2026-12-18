//! Native boundaries of the double-barrel shot and its presentation.
//! The shot, sound and particle animation subscribers need not run in
//! the same order. Look for the full queue before the shot or the exact
//! shot the queue spent afterwards.

use core::marker::PhantomData;

use super::carry_runtime::{Bones, Scene};
use super::inventory::DictId;
use super::second_sight::WeaponId;
use super::shot_sound;
use super::types::{GameTime, Place};
use super::world::{floats, read};
use super::{Context, DupletOnShotExit, Flow, Reg, Thread};
use crate::duplet::{self, Gun, Shot};
use crate::raw;

/// # Safety
/// The live weapon and its item are held by this callback.
unsafe fn model(gun: raw::Weapon) -> Option<Gun> {
    // SAFETY: the item owns its dictionary entry, shared by all skins.
    unsafe { Gun::from_item(DictId(read(gun.item().entry()?.dict_id()))) }
}

/// # Safety
/// The weapon is live and initialized on its owning thread.
unsafe fn selected(gun: raw::Weapon) -> bool {
    // SAFETY: the gun's queue descriptor and magazine.
    unsafe {
        read(gun.fire_queue()) == 1 && read(gun.fire_queue_count()) == 2
            && read(gun.capacity()) == 2 && read(gun.has_chamber()) == 0
    }
}

/// # Safety
/// The callback holds the weapon and its current user.
unsafe fn shot(gun: raw::Weapon) -> Option<Shot> {
    // SAFETY: the player's roster place and the time of the last shell
    // from this gun. The address is only compared, never followed later.
    unsafe {
        let owner = Place::new(u32::from(read(gun.user()?.place())))?;
        let at = GameTime::from_raw(read(gun.recoil_calculator().last_shot()))?;
        Some(Shot { owner, weapon: WeaponId(gun.address()), at })
    }
}

/// One shell remaining in the gun while the queue still includes both.
pub struct SecondShell<'h> {
    state: raw::WeaponFireState,
    shot: Option<Shot>,
    thread: PhantomData<&'h Thread>,
}

impl<'h> SecondShell<'h> {
    pub fn after_first(ctx: &'h Context<'_>) -> Option<Self> {
        // SAFETY: ESI is the subscriber of this shoot event. The call at
        // 0x30EC7E just used its live weapon, user and recoil calculator.
        unsafe {
            let state = raw::site::weapon_shot_fired::state(ctx)?;
            if read(state.queued()) != 2 {
                return None;
            }
            let gun = state.weapon()?;
            if read(gun.loaded()) != 1 || !selected(gun) {
                return None;
            }
            model(gun)?;
            Some(Self { state, shot: shot(gun), thread: PhantomData })
        }
    }

    pub(crate) fn shot(&self) -> Option<Shot> {
        self.shot
    }

    /// Account for the first shell in place of the displaced decrement.
    /// The native call reloads the same weapon and event. On its return
    /// the queue is one, so the game decrements to zero and handles reset.
    pub fn fire_now(self) -> Flow<DupletOnShotExit> {
        // SAFETY: this live callback owns the queue until it returns.
        // Only after_first can construct this value, and we consume it.
        unsafe { *self.state.queued() = 1 };
        Flow::Exit(DupletOnShotExit::Second)
    }
}

/// # Safety
/// A live client weapon on the thread dispatching or drawing its effects.
unsafe fn pair(thread: &Thread, gun: raw::Weapon, event: Option<GameTime>) -> bool {
    // SAFETY: state 5 is the common fire state. Its queue is still full
    // if this subscriber precedes on_shot_event.
    unsafe {
        if !selected(gun) {
            return false;
        }
        if gun.state().is_some_and(|s| read(s.id()) == 5 && read(s.firing().queued()) == 2) {
            return true;
        }
        shot(gun).is_some_and(|shot| event.is_none_or(|t| t == shot.at) && duplet::was_pair(thread, shot))
    }
}

/// The clips use domain FF, normally cycling through all entries. Each
/// of these guns has a single and a duplet entry in each view. Choose
/// before play_from_event binds the index, including on the last shell.
pub fn select_report(ctx: &Context<'_>) -> Option<()> {
    use raw::site::weapon_shot_sound as site;
    // SAFETY: ESI is the weapon's sound effect, EDI this animation event.
    // The effect owns both emitter arrays and its weapon is live through
    // dispatch. Older content with only one entry keeps its normal sound.
    unsafe {
        let effect = site::effect(ctx)?;
        if shot_sound::kind(effect) != shot_sound::Kind::Shot
            || effect.first_end()?.index_from(effect.first_begin()?)? != 2
            || effect.third_end()?.index_from(effect.third_begin()?)? != 2
        {
            return None;
        }
        let gun = effect.gun()?;
        model(gun)?;
        let time = GameTime(read(site::event(ctx)?.time()));
        *effect.index() = u8::from(pair(ctx.thread(), gun, Some(time)));
    }
    Some(())
}

/// # Safety
/// A live weapon whose renderer holds its model and particle resources.
unsafe fn flashes(thread: &Thread, gun: raw::Weapon) -> Option<(Scene, [[f32; 16]; 2])> {
    // SAFETY: the gun's pool count, current barrel_point matrix and scene,
    // the same inputs used by the play and transform calls.
    unsafe {
        if read(gun.flash_count()) != 2 || !pair(thread, gun, None) {
            return None;
        }
        let muzzles = model(gun)?.muzzles(floats(gun.muzzle()));
        Some((Scene::of_world(gun.world()?)?, muzzles))
    }
}

/// One callback from the game's FX history and delayed queue. Each
/// system carries its own light. Playing both leaves the cursor alone.
pub fn play_flashes(ctx: &Context<'_>) -> Option<()> {
    // SAFETY: the queue has accepted this callback and holds the gun.
    // flashes checked the two slots. Resolve both before playing either.
    unsafe {
        let gun = raw::site::weapon_flash_play::weapon(ctx)?;
        let (scene, points) = flashes(ctx.thread(), gun)?;
        let slots = gun.flashes()?;
        let first = slots.system()?;
        let second = slots.at(1).system()?;
        scene.play_particle(first, &points[0], Bones::NONE);
        scene.play_particle(second, &points[1], Bones::NONE);
    }
    Some(())
}

/// The game's next draw would move both running systems back to the
/// shared locator. Follow each bore on the new frame instead.
pub fn follow_flash(ctx: &Context<'_>) -> Option<()> {
    use raw::site::weapon_flash_follow as site;
    // SAFETY: ESI is the weapon and ECX the active system that the
    // native loop has just resolved for slot BL.
    unsafe {
        let (scene, points) = flashes(ctx.thread(), site::weapon(ctx)?)?;
        let slot = site::slot(ctx) as u8;
        scene.move_particle(site::system(ctx)?, points.get(usize::from(slot))?);
    }
    Some(())
}

/// Submit a private copy for the TOZ-66's two visible hammers. The
/// animation player retains the untouched original for all other uses.
pub fn submit_hammers(ctx: &mut Context<'_>) -> Option<()> {
    use raw::site::sights_pair_pose as site;
    // SAFETY: live render arguments of weapon::draw. Only a TOZ-66 in
    // the fire state has this twelve-matrix firing pose.
    let (scene, holder, mut bones) = unsafe {
        let frame = site::frame(ctx)?;
        if read(frame.bone_count()) != 12 || frame.bones().is_null() {
            return None;
        }
        let gun = site::weapon(ctx)?;
        if read(gun.state()?.id()) != 5 || model(gun)? != Gun::Toz66 || !pair(ctx.thread(), gun, None) {
            return None;
        }
        let scene = Scene::of_world(gun.world()?)?;
        let matrices = frame.bones().cast::<[[f32; 16]; 12]>().read_unaligned();
        (scene, gun.model()?, matrices)
    };
    duplet::drop_hammers(&mut bones)?;
    // SAFETY: the native render command copies all matrices before
    // returning. Restore the scene renderer that the skipped span sets.
    unsafe { scene.skin(holder, &bones) };
    ctx.set_reg(Reg::Edi, scene.renderer().address());
    Some(())
}
