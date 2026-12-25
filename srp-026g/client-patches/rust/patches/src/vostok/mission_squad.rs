//! The native side of a mission's squad: what a player holds, looks at and has been hit with, and his input
//! as it comes.

use super::context::Context;
use super::freeze::{clear, player_at};
use super::input::ActionMask;
use super::world::{Player, read};
use crate::raw;

/// Where a player's eye is, and which way it looks (a unit vector).
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: [f32; 3],
    pub look: [f32; 3],
}

/// A step of a player's body, between what its clips say of it and its controller.
pub struct WalkStep<'t> {
    pub player: Player<'t>,
    /// How long it is.
    pub ms: u32,
    frame: raw::WalkFrame,
}

impl<'t> WalkStep<'t> {
    /// At `movement.walk_target`.
    pub fn at(ctx: &'t Context<'_>) -> Option<WalkStep<'t>> {
        use raw::site::movement_walk_target as site;
        // SAFETY: the site's: EBX the live player, its function's frame and arguments.
        let (player, frame, ms) = unsafe { (site::player(ctx), site::frame(ctx)?, read(site::arguments(ctx)?.ms())) };
        Some(WalkStep { player: Player::of(ctx, player)?, ms, frame })
    }

    /// His body goes there in this step, as far as walls, the ground and his speed let it. `feet`: x and z.
    pub fn go_to(&self, [x, z]: [f32; 2]) {
        // SAFETY: the site's own locals, not yet read.
        unsafe {
            self.frame.target_x().write(x);
            self.frame.target_z().write(z);
        }
    }
}

/// Whom the hit at `player.hit_dead` has killed.
pub fn hit_dead<'t>(ctx: &'t Context<'_>) -> Option<Player<'t>> {
    // SAFETY: the site's EBX, the live victim.
    Player::of(ctx, unsafe { raw::site::player_hit_dead::victim(ctx) })
}

/// Whose death is due at this tick.
pub fn death_due<'t>(ctx: &'t Context<'_>) -> Option<Player<'t>> {
    // SAFETY: the site's EBX, base_player::tick's live player.
    Player::of(ctx, unsafe { raw::site::squad_death_due::player(ctx) })
}

/// Whose tick is past his clips.
pub fn alive_tick<'t>(ctx: &'t Context<'_>) -> Option<Player<'t>> {
    // SAFETY: the same.
    Player::of(ctx, unsafe { raw::site::squad_alive_tick::player(ctx) })
}

impl Player<'_> {
    /// Of the keys he has down, only those of `kept` stay, and his clips are picked anew for that.
    pub fn keep_keys(&mut self, kept: ActionMask) {
        // SAFETY: a live player's own words, on the simulation's thread.
        unsafe {
            let actions = read(self.this.actions());
            if actions & !kept.bits() != 0 {
                self.this.actions().write(actions & kept.bits());
                self.this.need_to_select_animations().write(1);
            }
        }
    }

    /// He looks neither up nor down: the layer that bends a looking man would bend a lying one.
    pub fn look_level(&mut self) {
        // SAFETY: the same.
        unsafe { self.this.look_pitch().write(0.0) };
    }

    /// Turns him `right` radians to the right, as his own mouse would. One with nothing in his hands is not turned:
    /// the game's turn hands the pitch to what he holds.
    pub fn turn(&self, right: f32) {
        // His yaw grows to the left.
        let by = [-right, 0.0];
        // SAFETY: a live player with an item in his hands, turned on the simulation's thread by the game's own
        // turn (apply_rotation), which reads two floats.
        unsafe {
            if self.this.held_item().is_some() {
                raw::engine_player_turn(Some(self.this), by.as_ptr());
            }
        }
    }

    /// The way his body faces, level: x and z, a unit vector. His clips do not move it, as they do his view.
    pub fn facing(&self) -> [f32; 2] {
        let transform = self.transform();
        [transform[8], transform[10]]
    }

    /// Turns him the `share` of what is left until he faces `facing`, x and z.
    pub fn turn_toward(&self, [to_x, to_z]: [f32; 2], share: f32) {
        let [x, z] = self.facing();
        // To the right of the way (x, z) is (z, -x).
        let right = (to_x * z - to_z * x).atan2(to_x * x + to_z * z);
        if right.abs() > 0.001 {
            self.turn(right * share);
        }
    }

    /// The time of the step that he is at.
    pub fn time(&self) -> u32 {
        // SAFETY: a live player's word.
        unsafe { read(self.this.time()) }
    }

    /// The view the use scan goes by (detect_usable_object 0x2D84FF: from +47Ch along +46Ch).
    pub fn view(&self) -> View {
        let eye = self.eye_transform();
        View { eye: [eye[12], eye[13], eye[14]], look: [eye[8], eye[9], eye[10]] }
    }

    /// Whether a hit was deadly and the death is still to come (+33Dh, on_affect 0x2DA49A).
    pub fn hit_dead(&self) -> bool {
        // SAFETY: a live player's byte.
        unsafe { read(self.this.pending_death()) != 0 }
    }

    /// Who plays at `place` of his match now; nobody at one that is out of it.
    pub fn mate(&self, place: srp_validate::Place) -> Option<Self> {
        // SAFETY: a live player's world, which its places' players live with.
        let this = player_at(unsafe { self.this.world_core() }?, place)?;
        Some(Player { this, thread: self.thread })
    }

    /// Whether nothing of the map stands between him and the one at `place`, who is near.
    pub fn is_clear_to(&self, place: srp_validate::Place) -> bool {
        // SAFETY: as `mate`.
        let core = unsafe { self.this.world_core() };
        core.zip(srp_validate::Place::new(self.place())).is_some_and(|(core, own)| clear(core, own, place))
    }

    /// Whether the input he goes by has the use key down.
    pub fn holds_use(&self) -> bool {
        // SAFETY: a live player's word.
        ActionMask::from_bits(unsafe { read(self.this.actions()) }).intersection(ActionMask::USE) != ActionMask::NONE
    }
}

/// A player's input, at `carry.input` (base_player::set_input's entry).
pub struct Input<'t> {
    pub player: Player<'t>,
    /// It has the use key down.
    pub uses: bool,
    /// It has the bit of the key that kills one's own player.
    pub gives_up: bool,
}

impl<'t> Input<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<Input<'t>> {
        use raw::site::carry_input as site;
        // SAFETY: the site's: ECX the live player, the frame its caller's arguments, the input among them.
        let (player, actions) = unsafe { (site::player(ctx), read(site::frame(ctx)?.input()?.actions())) };
        let has = |key| ActionMask::from_bits(actions).intersection(key) != ActionMask::NONE;
        let (uses, gives_up) = (has(ActionMask::USE), has(ActionMask::SUICIDE));
        Some(Input { player: Player::of(ctx, player)?, uses, gives_up })
    }
}
