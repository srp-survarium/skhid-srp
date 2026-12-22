//! player::mt_draw 0x2474A0 at its lohook sites (sites_026g.tsv): the cull
//! (`player_draw.cull`), the bones made (`player_draw.bones`) and the held
//! item's draw (`carry.weapon`, patch 45's bench).
//! What each site's registers hold is said here, once.

use weapon_modules::DictId;

use super::Thread;
use super::context::{Context, Flag, Flow, Reg};
use super::world::{Player, Skeleton, floats, read, write_floats};
use crate::raw;

/// The player at `player_draw.held_item`, when it holds nothing: mt_draw
/// then skips every bone update (the `je 0x24781E` after the span).
pub fn unheld_player<'t>(ctx: &'t Context<'_>) -> Option<Player<'t>> {
    // SAFETY: the context is this site's: the player mt_draw draws, alive
    // while it does, on its thread.
    Player::of(ctx, unsafe { raw::site::player_draw_held_item::player(ctx) })
        .filter(|p| p.held() == super::world::Held::Nothing)
}

/// The bones of a player mt_draw made none for, given to the renderer as
/// mt_draw gives its own (update_skeleton 0x22490: the model's render
/// instance, the matrices twice, their count): `bones` model-space
/// row-vector 4x4s, the game's order, at most [`MAX_BONES`]. False if the
/// player has no renderer.
pub fn post_bones(player: &Player<'_>, bones: &[[f32; 16]]) -> bool {
    let Some((scene, instance)) = player.renderer() else { return false };
    let count = bones.len().min(MAX_BONES);
    // SAFETY: the scene renderer and the render instance mt_draw passes
    // (read through the same fields), alive for the draw; our matrices,
    // `count` of them, which update_skeleton copies into its command.
    unsafe {
        raw::engine_update_skeleton(Some(scene), Some(instance), bones.as_ptr().cast(), bones.as_ptr().cast(),
                                    count as u32)
    };
    true
}

/// A command owning copies of all 69 animation matrices and the separate
/// render bone. update_skeleton copies both arrays before returning.
pub fn post_headwear(player: &Player<'_>, bones: &[[f32; 16]], extra: Option<[f32; 16]>) -> bool {
    bones.len() == super::headwear::BONE
        && post_with_headwear(player, |animation| animation.copy_from_slice(bones), || extra)
}

fn post_with_headwear(
    player: &Player<'_>,
    copy_animation: impl FnOnce(&mut [[f32; 16]]),
    extra: impl FnOnce() -> Option<[f32; 16]>,
) -> bool {
    if super::headwear::of_player(player).is_none() {
        return false;
    }
    let mut extended = [[0.0; 16]; super::headwear::COUNT];
    copy_animation(&mut extended[..super::headwear::BONE]);
    extended[super::headwear::BONE] = extra().unwrap_or(extended[super::headwear::HEAD]);
    post_bones(player, &extended)
}

/// The most matrices update_skeleton takes (its abi row: at most 80).
pub const MAX_BONES: usize = 80;

/// What the skip after `player_draw.held_item` leaves: ESI the held item,
/// 0 (the span it skips is `mov esi,[ebx+128h]`).
pub fn no_held_item(ctx: &mut Context<'_>) {
    ctx.set_reg(Reg::Esi, 0);
}

/// The player mt_draw culls (at `player_draw.cull`).
pub fn culled_player<'t>(ctx: &'t Context<'_>) -> Option<Player<'t>> {
    // SAFETY: the context is this site's: the player mt_draw draws, alive
    // while it does, on its thread.
    Player::of(ctx, unsafe { raw::site::player_draw_cull::player(ctx) })
}

/// The cull's way for a player drawn whatever its model was last seen as:
/// ZF set (the `je` after the span draws), the compare skipped.
pub fn draw_anyway<E>(ctx: &mut Context<'_>) -> Flow<E> {
    ctx.set_flag(Flag::Zf, true);
    Flow::Skip
}

/// Whether the game culls this player at `player_draw.cull`: its model not
/// seen the last frame (+0F4E2h) and an item to switch to (+12Ch), as the
/// `je` after the span and the `jne 0x24758C` read them.
pub fn game_culls(player: &Player<'_>) -> bool {
    player.not_seen() && player.switching()
}

/// mt_draw's bones at `player_draw.bones` (the player and mt_draw's frame):
/// the skeleton's model-space matrices, the game's order (the root,
/// object_movement, has none: matrix `i` is bone `i + 1`'s). Only the draw
/// reads them (its stack array); writing one changes what is drawn alone.
#[derive(Clone, Copy)]
enum BonePass { Render, Damage }
impl BonePass { fn layer(self) -> u8 { match self { Self::Render => 1, Self::Damage => 2 } } }
pub struct DrawnBones<'t> {
    pass: BonePass,
    skeleton: Skeleton<'t>,
    player: Player<'t>,
    bones: *mut [f32; 16],
    count: u32,
}

impl<'t> DrawnBones<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<DrawnBones<'t>> {
        use raw::site::player_draw_bones as site;
        // SAFETY: the context is this site's: the player mt_draw draws and
        // its frame, alive while it draws, on its thread.
        let (player, frame) = unsafe { (site::player(ctx), site::frame(ctx)) };
        Self::of(ctx, player, frame)
    }

    /// The same bones at `player_draw.post_bones` (mt_draw's frame and
    /// player, before update_skeleton's arguments are pushed).
    pub fn at_post_bones(ctx: &'t Context<'_>) -> Option<DrawnBones<'t>> {
        use raw::site::player_draw_post_bones as site;
        // SAFETY: as `at`, this site's player and frame.
        let (player, frame) = unsafe { (site::player(ctx), site::frame(ctx)) };
        Self::of(ctx, player, frame)
    }

    fn of(ctx: &'t Context<'_>, player: Option<raw::Player>, frame: Option<raw::MtDrawFrame>) -> Option<DrawnBones<'t>> {
        // SAFETY: mt_draw's frame, whose locals are the bones' array and its
        // count, alive while it draws.
        let (bones, count) = unsafe {
            let frame = frame?;
            (frame.bones(), read(frame.bone_count()))
        };
        let player = Player::of(ctx, player)?;
        (!bones.is_null()).then_some(DrawnBones { pass: BonePass::Render, skeleton: player.skeleton()?, player, bones: bones.cast(), count })
    }

    pub fn at_damage(ctx: &'t Context<'_>) -> Option<Self> {
        // SAFETY: documented live player at the hit-model update site.
        let player = Player::of(ctx, unsafe { raw::site::carry_damage_bones::player(ctx) })?;
        // SAFETY: the same site's typed registers: the bones and their count.
        let (bones, count) = unsafe { (raw::site::carry_damage_bones::bones(ctx)?, raw::site::carry_damage_bones::count(ctx)) };
        // SAFETY: a bone matrix's 16 f32 start at its value.
        Some(Self { pass: BonePass::Damage, skeleton: player.core_skeleton()?,
            player, bones: unsafe { bones.value() }.cast(), count })
    }
    pub fn computed(&self, index: u32) -> bool { self.skeleton.bone_computed(index + 1, self.pass.layer()) }
    pub fn renders_world_clips(&self) -> bool {
        matches!(self.pass, BonePass::Render) && super::observer_turn::draws_world_clips(&self.player)
    }
    pub fn skeleton(&self) -> &Skeleton<'t> { &self.skeleton }

    pub fn player(&self) -> Player<'t> {
        self.player
    }

    pub fn count(&self) -> u32 {
        self.count
    }

    /// The `index`th matrix (row-vector 4x4), below the count.
    pub fn get(&self, index: u32) -> Option<[f32; 16]> {
        // SAFETY: a matrix of the array (below its count), for the draw.
        (index < self.count).then(|| unsafe { floats(self.bones.add(index as usize).cast()) })
    }

    /// Writes the `index`th matrix, below the count.
    pub fn set(&self, index: u32, matrix: [f32; 16]) {
        if index < self.count {
            // SAFETY: as get; the draw's own array.
            unsafe { self.bones.add(index as usize).write_volatile(matrix) }
        }
    }

    pub fn post_headwear(&self, extra: impl FnOnce() -> Option<[f32; 16]>) -> bool {
        if self.count as usize != super::headwear::BONE {
            return false;
        }
        post_with_headwear(&self.player, |animation| {
            // SAFETY: the frame owns count initialized matrices for this draw;
            // the equally long destination is a separate stack array. Copy as
            // bytes to allow the same unaligned input as DrawnBones::get.
            unsafe {
                core::ptr::copy_nonoverlapping(
                    self.bones.cast::<u8>(), animation.as_mut_ptr().cast::<u8>(), core::mem::size_of_val(animation),
                );
            }
        }, extra)
    }
}

/// A not alive player mt_draw is about to tick (at `player_draw.dead_tick`): its animation player
/// has a tree, or none (a place's player never spawned: the constructor's time -1, so the tick's
/// time test passes, and animation_player::tick reads the tree it does not have).
pub enum DeadTick {
    Animated,
    NoTree(Unanimated),
}

/// A not alive player with no animation tree, as the log line says it.
#[derive(Clone, Copy)]
pub struct Unanimated {
    pub id: super::world::PlayerId,
    pub place: u8,
    pub kit: u8,
    /// Its simulation time (+324h): -1 when it never spawned nor was loaded.
    pub time: u32,
    /// Its life's spawn time (+328h).
    pub spawned: u32,
    pub inserted: bool,
}

impl DeadTick {
    pub fn at(ctx: &Context<'_>) -> DeadTick {
        // SAFETY: the context is this site's: the player mt_draw draws (EBX), alive while it
        // does, on its thread; its tree pointer, kit and time are its own fields.
        let player = Player::of(ctx, unsafe { raw::site::player_draw_dead_tick::player(ctx) })
            .expect("mt_draw's player (EBX)");
        if unsafe { player.this.animation_tree() }.is_some() {
            return DeadTick::Animated;
        }
        DeadTick::NoTree(Unanimated {
            id: player.id(),
            place: player.place(),
            // SAFETY: as above.
            kit: unsafe { read(player.this.kit()) },
            time: unsafe { read(player.this.time()) },
            spawned: player.spawned(),
            inserted: player.inserted(),
        })
    }
}

/// A set of a model's bones: bone i is bit i (its first 32).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoneMask(pub u32);

impl BoneMask {
    /// The set of these bones (each below 32).
    pub const fn of(bones: &[u8]) -> BoneMask {
        let mut mask = 0;
        let mut n = 0;
        while n < bones.len() {
            mask |= 1 << bones[n];
            n += 1;
        }
        BoneMask(mask)
    }
}

/// The held weapon patch 45 draws at the bench, at `carry.weapon` (mt_draw
/// about to draw a player's held item, the item's bones made).
pub struct BenchWeapon<'t> {
    weapon: raw::Weapon,
    transform: raw::Float4x4,
    gun: Option<DictId>,
    bones: raw::Float4x4,
    count: u32,
    _thread: &'t Thread,
}

impl<'t> BenchWeapon<'t> {
    /// The weapon, when this draw is patch 45's: mt_draw draws the held item
    /// with its frame's decal transform outside the decal pose only after
    /// patch 45's matrix entry (weapon_table_026g.asm) took the table's
    /// player there: the bench's transform, or the decal pose's 10 m under
    /// the floor while the window's player is being made.
    pub fn at(ctx: &'t Context<'_>) -> Option<BenchWeapon<'t>> {
        use raw::site::carry_weapon as site;
        // SAFETY: the context is this site's: the player mt_draw draws, its
        // frame and the transform it draws the held item with, alive while
        // it draws, on its thread.
        let (player, frame, transform) = unsafe { (site::player(ctx)?, site::frame(ctx)?, site::transform(ctx)?) };
        // SAFETY: the frame's own local, its address alone.
        let decal_transform = unsafe { frame.decal_transform() }.address();
        // SAFETY: the player's flag, which mt_draw read at 0x24778F.
        if transform.address() != decal_transform || unsafe { read(player.decal_pose()) } != 0 {
            return None;
        }
        // SAFETY: the item mt_draw is drawing (+128h), a client weapon by
        // its exact vtable; its inventory item (+10h, its own) and that
        // item's dictionary entry, made before any weapon (update_weight
        // 0x2FC71C reads it of every item).
        let (weapon, gun) = unsafe {
            let held = player.held_item()?;
            if read(held.vtable()) != raw::image::WEAPON_VTABLE {
                return None;
            }
            (held.weapon(), held.weapon().item().entry().and_then(|entry| DictId::new(read(entry.dict_id()))))
        };
        // SAFETY: the frame's array of the held item's bones and its count
        // (0x2476AB made them; weapon::draw reads them right after the site).
        let (bones, count) = unsafe { (frame.item_bones()?, read(frame.item_bone_count())) };
        Some(BenchWeapon { weapon, transform, gun, bones, count, _thread: ctx.thread() })
    }

    /// Its dictionary id.
    pub fn gun(&self) -> Option<DictId> {
        self.gun
    }

    pub fn identity(&self) -> super::attachments::WeaponId {
        super::attachments::WeaponId::of(self.weapon)
    }

    pub fn measure(&self, id: DictId) -> Option<crate::weapon_balance::Shape> {
        // SAFETY: this hook draws the held item, checked as a client weapon in at().
        unsafe { super::attachments::preview::measured(self._thread, self.weapon, id) }
    }

    /// The animated body's bind-to-idle transform, bench rotation and destination. The
    /// building player's hidden decal transform must remain under the floor until READY.
    pub fn pose(&self) -> Option<(weapon_modules::Affine, weapon_modules::Affine, [f32; 3])> {
        use weapon_modules::Affine;
        if self.count < 2 { return None; }
        let table = raw::image::weapon_table();
        // SAFETY: patch 45 owns this state. Its matrix entry has just selected the
        // transform for mt_draw. Only a drawn weapon (table 1) has published a matrix.
        if unsafe { read(table.table()) != 1 || read(table.ready()) != 1 } { return None; }
        // SAFETY: this held weapon's model is skinned, retained by the current draw.
        let bind = unsafe {
            let resource = self.weapon.model()?.render_instance().instance()?.skeleton().original()?;
            let first = resource.inverse_binds()?;
            if resource.inverse_binds_end()?.index_from(first)? < 2 { return None; }
            Affine::from_matrix(&floats(first.at(1).value()))
        };
        // SAFETY: bone 1 of this frame and the 4x4 at mt_draw's decal-transform local,
        // along with patch 45's SPOT.xyz (the destination of the old middle).
        let (pose, axes, spot) = unsafe {
            (Affine::from_matrix(&floats(self.bones.at(1).value())),
             Affine::from_matrix(&floats(self.transform.value())), floats(table.spot()))
        };
        Some((bind.then(&pose), axes, spot))
    }

    /// Commit the new translation to the draw and to the table's camera interface.
    pub fn place(&mut self, moved: weapon_modules::Affine, span: f32) {
        let table = raw::image::weapon_table();
        // SAFETY: the two matrix copies made by patch 45, on the same thread before
        // drawing the item. The negative length is the request for initial framing.
        // Leave the player's wheel zoom alone once that request has been consumed.
        unsafe {
            write_floats(self.transform.value(), moved.matrix());
            write_floats(table.bench_xx(), moved.matrix());
            if read(table.length()) < 0. && span > 0. && span.is_finite() {
                *table.length() = -span;
            }
        }
    }

    /// The bones of `mask` collapsed to a point for this draw (rows 0..2 of
    /// their matrices 0, as a clip's scale 0: the Magnum's idle hides its
    /// spare rounds so): their vertices are drawn nowhere. A bone past the
    /// count is none of the model's; the next frame's bones are made anew.
    pub fn collapse(&self, mask: BoneMask) {
        for index in (0..self.count.min(32)).filter(|index| mask.0 >> index & 1 != 0) {
            // SAFETY: a matrix of the frame's array, below its count, which
            // weapon::draw reads next on this thread: ours to write before
            // it (as mt_draw's own decal pose overwrites the bones, 0x247714).
            unsafe { write_floats::<12>(self.bones.at(index as usize).value(), [0.0; 12]) };
        }
    }
}
