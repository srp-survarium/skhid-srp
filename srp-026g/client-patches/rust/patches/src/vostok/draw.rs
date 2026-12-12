//! player::mt_draw 0x2474A0 at its two lohook sites (sites_026g.tsv): the
//! cull (`player_draw.cull`) and the bones made (`player_draw.bones`).
//! What each site's registers hold is said here, once.

use super::context::{Context, Flag, Flow, Reg};
use super::world::{Player, Skeleton, floats, read};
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

/// The player whose name tag render_name places (at `name_tag.eye`, before
/// it reads the eye transform the tag is raised from).
pub fn name_tag_player<'t>(ctx: &'t Context<'_>) -> Option<Player<'t>> {
    // SAFETY: the context is this site's: render_name's player, alive while
    // st_draw draws it, on the game's thread.
    Player::of(ctx, unsafe { raw::site::name_tag_eye::player(ctx) })
}

/// The eye transform the name tag is placed from instead of the player's
/// own (+44Ch), a row-vector 4x4: kept in [`TAG_EYE`], which the product
/// right after the span reads (0x1F2BA0); the span (`lea ecx,[esi+44Ch]`)
/// is skipped. The player's field is not touched.
pub fn place_name_tag_from(ctx: &mut Context<'_>, eye: [f32; 16]) -> Flow<super::context::NoExit> {
    // SAFETY: render_name runs on the game's thread (st_draw's serial loop,
    // game_world::tick 0x1F7F1F): the only writer, and the product reads it
    // there before any other tag is placed.
    unsafe { *TAG_EYE.0.get() = eye };
    ctx.set_reg(Reg::Ecx, TAG_EYE.0.get() as usize as u32);
    Flow::Skip
}

struct TagEye(core::cell::UnsafeCell<[f32; 16]>);

// SAFETY: as place_name_tag_from: one thread writes and reads it.
unsafe impl Sync for TagEye {}

/// The eye a name tag is placed from (not 0: the arena's data).
static TAG_EYE: TagEye = TagEye(core::cell::UnsafeCell::new([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]));
