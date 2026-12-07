//! Patch 309's view of a client weapon the game takes out of the scene
//! (`docs/notes/weapon-show.md`, "A weapon hidden while aimed"): at
//! weapon::on_hide's entry (0x243FA0) and at its cook's delete_resource
//! (0x24B190).
//!
//! A weapon has up to three models in the scene: its body (+1810h) and, with
//! an optic (+1808h), the optic's idle model (+108h) or its aimed one
//! (+10Ch). Which are in is two bytes of the weapon's (+181Dh, the aimed
//! state) and each model's own (+10Dh, the renderer's).

use super::context::Context;
use super::world::read;
use crate::raw;

/// Who looks through the weapon as it is hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The local player in first person (weapon::is_first_person_view).
    First,
    /// Anyone else: another player's weapon, a third-person view, or a
    /// world whose local player the network client already let go.
    Other,
}

/// What the optic does to the gun while aimed through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Optic {
    /// A red dot: the gun's body stays under the aimed sight.
    OverTheGun,
    /// `hide_weapon_on_aim`: the body is out and the hands hidden.
    InsteadOfTheGun,
}

/// A weapon whose aimed state is in the scene (+181Dh set by
/// add_aimed_rifle_scope_to_scene) as on_hide is asked to take it out.
pub struct AimedHide {
    weapon: raw::Weapon,
    scene: raw::SceneReference,
    pub view: View,
    pub optic: Optic,
}

impl AimedHide {
    /// `carry.weapon_hide`: on_hide's weapon, when its was_visible argument
    /// is set (0 does nothing to the scene), it has an optic and the aimed
    /// state is in.
    pub fn at(ctx: &Context<'_>) -> Option<Self> {
        // SAFETY: weapon::on_hide's entry: ECX the live client weapon, its
        // argument on the stack; its optic, its world (+180Ch, read by
        // on_hide itself at 0x243FB6) and that world's scene reference live
        // with it.
        unsafe {
            if read(raw::site::carry_weapon_hide::frame(ctx)?.was_visible()) == 0 {
                return None;
            }
            let weapon = raw::site::carry_weapon_hide::weapon(ctx)?;
            let optics = weapon.optics()?;
            if read(weapon.scope_in_scene()) == 0 {
                return None;
            }
            let scene = weapon.world()?.scene();
            let view = if raw::engine_weapon_first_person(Some(weapon)) != 0 { View::First } else { View::Other };
            let optic = if read(optics.hide_weapon_on_aim()) != 0 { Optic::InsteadOfTheGun } else { Optic::OverTheGun };
            Some(Self { weapon, scene, view, optic })
        }
    }

    /// The aimed state out of the scene, by the game's own
    /// remove_aimed_rifle_scope_from_scene (0x244C50, what weapon::draw
    /// calls when the aim is released): the idle model in, the aimed one
    /// out, for `hide_weapon_on_aim` the body back and the hands shown,
    /// +181Dh cleared. on_hide then finds a weapon shown idle and takes its
    /// body and idle model out. In first person the scope view (+181Eh) is
    /// cleared too, as on_hide's own aimed branch did (0x2440B9).
    pub fn release(self) {
        // SAFETY: the live weapon and its world's scene reference (at);
        // remove_aimed takes the weapon in ESI and the reference's address
        // in EDI, and queues its scene commands on this, the logic thread,
        // as on_hide's own that follow.
        unsafe {
            raw::engine_weapon_remove_aimed_scope(Some(self.weapon), Some(self.scene));
            if self.view == View::First {
                self.weapon.scope_view().write(0);
            }
        }
    }
}

/// One of a weapon's models.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Body,
    IdleSight,
    AimedSight,
}

/// `attachments.release`: which of the weapon weapon_cook frees are still in
/// the scene (each model's own +10Dh).
pub fn left_in_scene(ctx: &Context<'_>) -> [Option<Model>; 3] {
    // SAFETY: delete_resource's entry: [esp+4] the weapon's resource base
    // (the weapon + 10h), or 0; the weapon, its optic and their model
    // holders are freed after this.
    unsafe {
        let Some(weapon) = raw::site::attachments_release::frame(ctx).and_then(|frame| frame.resource()).map(|r| r.weapon()) else {
            return [None; 3];
        };
        let optics = weapon.optics();
        let models = [
            (Model::Body, weapon.model()),
            (Model::IdleSight, optics.and_then(|o| o.model())),
            (Model::AimedSight, optics.and_then(|o| o.aim_model())),
        ];
        models.map(|(which, model)| {
            let instance = model?.render_instance().instance()?;
            (read(instance.in_scene()) != 0).then_some(which)
        })
    }
}
