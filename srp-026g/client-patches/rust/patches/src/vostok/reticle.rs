//! The reticle's game side (`docs/notes/reticle-choice.md`, "The drawing"):
//! a collimator's reticle is a model of the patch's own, in the scene exactly
//! while the optic is visible, drawn in the colour and brightness the
//! player chose.
//!
//! - A pattern is a static model of pack `weapon-modules` (`weapons/reticles_069/<name>`), asked
//!   for ([`ask`], on the game's thread) and kept for the process with its surface's material
//!   effects ([`Pattern`]).
//! - The renderer recolours a model only through a material appended to it
//!   (`scene_renderer::append_model_material` 0x24FE0): the forward stage
//!   draws each surface with its own material and then with every appended
//!   one (`stage_forward` 0x1AB4BB), the appended one's model parameters
//!   (`set_model_material_parameter_impl` 0x24E60) set over its own constants
//!   first (0x1AB545, 0x159350). An appended material is a material effects
//!   instance (the entry's +90Ch, which the stage asks for the surface's
//!   vertex type, `get_material_effects` 0x16B070), the object a surface's
//!   material is (render_surface +1Ch). So the pattern's own surface's is
//!   appended to its model once ([`ReticleScene::append`]), and the appended copy's emission is
//!   the shader constant `solid_color_specular` (forward_default's
//!   `constant_emissive` times its multiplier, which its compile sends as one
//!   float4: 0x1D9578..0x1D9652). The material's own multiplier is 0: the
//!   surface's own pass adds black.
//! - Each draw of a weapon (`attachments.draw`, after the game added or
//!   removed its aimed optic) says which aimed model is in the scene and where
//!   ([`DrawnGun`]); the reticle goes there, or out ([`Shown`]).
//!
//! The parameter's handle ([`EMISSION`]) is ours for the process: the render
//! thread writes its constant's id into it when it is registered
//! (`world::register_material_parameter` 0x1185B0), and every command that
//! sets the parameter keeps its address.

use core::cell::UnsafeCell;
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, Ordering};

use weapon_modules::{Affine, DictId};
use weapon_pickup::WeaponSlot;
use weapon_pickup::reticle::Sight;

use super::attachments::{self, WeaponId};
use super::carry_runtime::Scene;
use super::context::Context;
use super::inventory::KitSlots;
use super::resources::{self, KeptModel, QueryCallback};
use super::world::{floats, read};
use super::{Lock, Thread};
use crate::raw;

/// The appended material's place among a model's appended ones: the first
/// of its material (the player's sphere takes 0 and 1 of its own).
const APPENDED: u32 = 0;
/// The emission's constant: forward_default's `constant_emissive` times its
/// multiplier, one float4 (0x1D9648).
const EMISSION_NAME: &CStr = c"solid_color_specular";
/// A float4 parameter (the player's `sphere_color`, 0x1F1CCE).
const FLOAT4: u32 = 1;

/// The emission parameter's handle {id, name, kind}: room of ours that the
/// render thread fills ([`raw::RenderMaterialParameter`]'s `id`) and the
/// renderer's commands point at.
struct ParameterRoom(UnsafeCell<raw::RenderMaterialParameterStorage>);

// SAFETY: the room is borrowed once, by the one registration
// (REGISTERED's swap), to write its name and kind and take its address;
// after that only the renderer reads and writes it, through that address.
unsafe impl Sync for ParameterRoom {}

static EMISSION: ParameterRoom = ParameterRoom(UnsafeCell::new(raw::RenderMaterialParameterStorage::zeroed()));
static REGISTERED: AtomicBool = AtomicBool::new(false);

/// The emission parameter, registered with the renderer: what
/// [`ReticleScene::emit`] sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Emitter(raw::RenderMaterialParameter);

// SAFETY: the handle of a room kept for the process (EMISSION), never read
// through by us after its registration.
unsafe impl Send for Emitter {}

/// The pixel shader reuses the previous constants when its table hasn't
/// changed (0x3DAFB5). Keep the override local to this one surface, including
/// the world pass used for the lobby character and the workbench.
pub fn draw_appended(ctx: &Context<'_>) -> Option<()> {
    use raw::site::forward_appended as site;

    // SAFETY: render_forward_models holds this entry and its material while
    // drawing it. The material contains a 260-byte inline name at +114h.
    let (entry, name) = unsafe {
        let entry = site::entry(ctx)?;
        (entry, super::ui::c_string(entry.effects()?.material_name(), 260)?)
    };
    if name.to_bytes() != b"weapons/reticles_069/reticle" {
        return None;
    }
    // SAFETY: the render thread owns the entry's parameter vector. The
    // pattern has only the float4 set by emit. Before its command arrives
    // the vector may still be empty, in which case leave the draw alone.
    let host = unsafe {
        let param = entry.first()?;
        let bytes = entry.end()?.address().checked_sub(param.address())?;
        if bytes as usize != raw::MaterialOverride::SIZE || read(param.bytes()) != 16 {
            return None;
        }
        param.host()?
    };
    // SAFETY: these are the arguments at 0x1AB534..0x1AB550. The selected
    // effect, surface and stage stay live for the complete forward draw.
    let (effect, surface, stage) = unsafe {
        (site::effect(ctx)?, site::surface(ctx)?, site::frame(ctx)?.stage()?)
    };
    // SAFETY: select the same technique as 0x1AB534. Its pass establishes
    // the host's slot and offset, so the snapshot must come after this call.
    unsafe {
        effect.technique().write(0);
        raw::engine_apply_effect_pass(Some(effect));
    }
    // SAFETY: the stage retains the bound table through render_forward_model.
    // Only apply a colour when the whole float4 is bound and can be restored.
    let saved = unsafe { SavedEmission::capture(host) };
    if saved.is_some() {
        // SAFETY: the live entry's sole parameter writes the saved float4.
        unsafe { raw::engine_apply_parameters(Some(entry)) };
    }
    // SAFETY: this is the original surface and stage. The selected effect
    // adds black if no colour was bound.
    unsafe { raw::engine_render_forward_model(Some(surface), Some(stage)) };
    if let Some(saved) = saved {
        // SAFETY: the draw consumed the override. Use set_memory so the
        // next draw also sees the change through patch 134's upload cache.
        unsafe {
            raw::engine_set_constant_memory(saved.value.as_ptr(), 16, saved.offset, Some(saved.buffer));
        }
    }
    Some(())
}

struct SavedEmission {
    buffer: raw::ShaderConstantBuffer,
    offset: u32,
    value: [u8; 16],
}

impl SavedEmission {
    /// # Safety
    /// Called on the render thread with the live host of the active pass.
    unsafe fn capture(host: raw::ConstantHost) -> Option<Self> {
        // SAFETY: use the same pixel binding as apply_parameter (0x159AD0).
        // The handler sets its count from the bound buffer vector (0x3D6847).
        let (buffer, offset) = unsafe {
            let table = raw::image::backend_global().backend()?.pixel_constants()?;
            let first = table.buffers()?;
            let bytes = table.buffers_end()?.address().checked_sub(first.address())?;
            let slot = usize::from(read(host.pixel_slot()));
            if slot >= bytes as usize / raw::ConstantBufferSlot::SIZE || read(host.pixel_bytes()) != 16 {
                return None;
            }
            let buffer = first.at(slot).buffer()?;
            (buffer, u32::from(read(host.pixel_offset())))
        };
        // SAFETY: the table retains this buffer and its CPU copy. The offset
        // is a widened u16. Check the entire value before copying any bytes.
        let value = unsafe {
            let shadow = buffer.shadow();
            if shadow.is_null() || offset + 16 > read(buffer.bytes()) {
                return None;
            }
            shadow.add(offset as usize).cast::<[u8; 16]>().read_unaligned()
        };
        Some(Self { buffer, offset, value })
    }
}

/// Each mount can be visible at the hip or while aiming. A render list can
/// still contain the last one during a change. Publish the submitted model
/// separately so the render thread never waits on the game-side model cache
/// while it is queuing engine commands. Identities are never dereferenced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct InstanceId(u32);

static SUBMITTED: Lock<[Option<InstanceId>; 2]> = Lock::new([None; 2]);

/// At forward.reticle, does the current surface belong to the submitted mark?
pub fn submitted(ctx: &Context<'_>) -> bool {
    // SAFETY: EBX is the surface held by this draw. Its model was read
    // just before the hook at 0x1AB412 on this thread.
    let model = unsafe { raw::site::forward_reticle::surface(ctx).and_then(|surface| surface.model()) };
    model.is_some_and(|model| SUBMITTED.with(ctx.thread(), |current| current.contains(&Some(InstanceId(model.address())))))
}

/// A pattern's model, one reference of ours kept for the process, and its
/// one surface's material effects (the model holds them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pattern {
    model: KeptModel,
    id: InstanceId,
    effects: Effects,
}

impl Pattern {
    pub fn retire(self) {
        SUBMITTED.with_current(|current| {
            for mount in current {
                if *mount == Some(self.id) {
                    *mount = None;
                }
            }
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Effects(raw::MaterialEffectsInstance);

// SAFETY: held alive by its model, which is kept for the process; only its
// address is handed to the renderer.
unsafe impl Send for Effects {}

/// The most surfaces a pattern's model is asked for (it has one).
const SURFACES: usize = 8;

/// What a query of [`ask`] brought: the pattern, or None when its model did
/// not load or has no surface with material effects.
pub fn arrived(assets: &resources::ArrivedAssets) -> Option<Pattern> {
    let model = assets.model?;
    let mut rooms = [const { raw::SurfaceSlotStorage::zeroed() }; SURFACES];
    let mut vector = raw::SurfaceVectorStorage::zeroed();
    // SAFETY: the model is ours, alive, its render instance a static
    // model's; the vector is a buffer_vector over our rooms (begin, end,
    // capacity), which get_all_surfaces pushes the instance's surfaces into
    // as set_transform's own (0x158CD5..0x158CEA); a pushed slot is a live
    // surface instance of the model, its render surface and its material
    // effects the model's.
    unsafe {
        let instance = model.0.render_instance().instance()?;
        let first = raw::SurfaceSlotStorage::first(&mut rooms)?;
        let v = vector.handle();
        v.set_begin(Some(first));
        v.set_end(Some(first));
        v.set_capacity(Some(first.at(SURFACES)));
        raw::engine_get_all_surfaces(Some(instance), Some(v));
        let pushed = v.end()?.index_from(first)?.min(SURFACES);
        let effects = (0..pushed).find_map(|n| first.at(n).instance()?.surface()?.material())?;
        Some(Pattern { model, id: InstanceId(instance.address()), effects: Effects(effects) })
    }
}

/// Asks for a pattern's model, which arrives at `callback` as
/// [`resources::Arrived::Assets`] ([`arrived`]).
pub fn ask(thread: &Thread, model: &CStr, callback: QueryCallback) {
    resources::query_assets(thread, model, &[], callback);
}

/// The emission constant of the appended material: the colour times the
/// brightness's multiplier, and 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Emission(pub [f32; 4]);

/// A weapon at `attachments.draw`, after the game added or removed its aimed
/// optic.
pub struct DrawnGun<'t> {
    weapon: raw::Weapon,
    ctx: &'t Context<'t>,
}

/// An aimed optic can replace the weapon's normal model in first person.
/// The orbit camera uses only the ordinary, depth-tested attachments.
#[derive(Clone, Copy)]
pub enum LocalView {
    FirstPerson { main: Option<Affine> },
    ThirdPerson,
}

impl<'t> DrawnGun<'t> {
    pub fn at_draw(ctx: &'t Context<'t>) -> Option<DrawnGun<'t>> {
        // SAFETY: the site's EBX is the weapon weapon::draw draws.
        let weapon = unsafe { raw::site::attachments_draw::weapon(ctx)? };
        Some(DrawnGun { weapon, ctx })
    }

    pub fn id(&self) -> WeaponId {
        WeaponId::of(self.weapon)
    }

    pub fn thread(&self) -> &'t Thread {
        self.ctx.thread()
    }

    /// A spectator can see another player's foreground model.
    pub fn local(&self) -> bool {
        // SAFETY: the draw's weapon has a live user or none.
        unsafe { self.weapon.user().is_some_and(|user| read(user.local()) != 0) }
    }

    /// An own camouflage changes the model key (srp_gun). The inventory
    /// entry still names the base weapon, just as the profile does.
    pub fn inventory_gun(&self) -> Option<DictId> {
        // SAFETY: the live weapon owns its item and the dictionary outlives the draw.
        unsafe { DictId::new(read(self.weapon.item().entry()?.dict_id())) }
    }

    pub fn profile_item(&self) -> Option<(u32, super::upgrades::Records)> {
        // SAFETY: at draw the weapon owns its item and retains its user, if any.
        let (user, item) = unsafe { (self.weapon.user()?, self.weapon.item()) };
        let slots = KitSlots::of_player(user, self.thread())?;
        let slot = [WeaponSlot::First, WeaponSlot::Second].into_iter().find(|s| slots.item(s.slot()) == Some(item))?;
        super::world::Player::of(self.ctx, Some(user))?.profile_item(slot, self.inventory_gun()?)
    }

    /// Mirror the attachment draw's scene membership and projection.
    pub fn local_view(&self) -> Option<LocalView> {
        if let Some(aimed) = self.optic_aimed() {
            return Some(LocalView::FirstPerson { main: Some(aimed) });
        }
        // SAFETY: this is the live weapon of attachments.draw, after its model update.
        let (foreground, _) = unsafe { attachments::shown(self.weapon) }?;
        Some(if foreground == 0 { LocalView::ThirdPerson } else { LocalView::FirstPerson { main: None } })
    }

    /// The normal models on a lowered weapon, a lobby preview or a teammate.
    pub fn normal_frame(&self, kind: weapon_modules::Kind) -> Option<Affine> {
        match kind {
            weapon_modules::Kind::Scope => {
                // SAFETY: the live draw has just placed the optics model
                // with this weapon's transform. Only a visible model counts.
                unsafe {
                    let model = self.weapon.optics()?.model()?;
                    Scene::has(model).then(|| Affine::from_matrix(&floats(self.weapon.transform())))
                }
            }
            weapon_modules::Kind::SecondSight => attachments::sight_frame(self.ctx, attachments::Shown::Own),
            _ => None,
        }
    }

    /// The frame the optic's aimed model was put at this draw (+660h, the
    /// update at 0x245012), while it is in the scene (the local player's gun
    /// aimed in the first person).
    fn optic_aimed(&self) -> Option<Affine> {
        // SAFETY: the draw's live weapon; its optics object and their aimed
        // model holder are its own; +660h is its matrix, written by this draw.
        unsafe {
            let aimed = self.weapon.optics()?.aim_model()?;
            Scene::has(aimed).then(|| Affine::from_matrix(&floats(self.weapon.transform())))
        }
    }

    /// Patch 161 displays this model for the selected second sight,
    /// including when the player lowers the view.
    pub fn second_aimed_model(&self) -> Option<Affine> {
        attachments::aimed_part_frame(self.ctx)
    }

    /// The weapon's world's scene.
    pub fn scene(&self) -> Option<ReticleScene<'t>> {
        // SAFETY: the draw's live weapon and its world, whose scene the draw submits to.
        let scene = unsafe { Scene::of_world(self.weapon.world()?)? };
        Some(ReticleScene { scene, _ctx: core::marker::PhantomData })
    }
}

/// A weapon that leaves the scene ([`leaving`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaving {
    /// weapon::on_hide (`attachments.hidden`).
    Hidden,
    /// a culled player's weapon (`attachments.culled`).
    Culled,
}

/// The weapon at a site where it leaves the scene, and its world's scene.
pub fn leaving<'t>(ctx: &'t Context<'t>, at: Leaving) -> Option<(WeaponId, ReticleScene<'t>)> {
    // SAFETY: each site's weapon register, the live weapon its function
    // works on, and its world's scene, which that function submits to.
    unsafe {
        let weapon = match at {
            Leaving::Hidden => raw::site::attachments_hidden::weapon(ctx)?,
            Leaving::Culled => raw::site::attachments_culled::weapon(ctx)?,
        };
        let scene = Scene::of_world(weapon.world()?)?;
        Some((WeaponId::of(weapon), ReticleScene { scene, _ctx: core::marker::PhantomData }))
    }
}

/// `attachments.release`: the weapon weapon_cook frees, and its world's
/// scene while that lives (as patch 161's parts).
pub fn released<'t>(ctx: &'t Context<'t>) -> Option<(WeaponId, Option<ReticleScene<'t>>)> {
    // SAFETY: delete_resource's entry: [esp+4] the weapon's resource base
    // (the weapon + 10h), or 0; the weapon is alive until the cook deletes it
    // after this.
    unsafe {
        let weapon = raw::site::attachments_release::frame(ctx)?.resource()?.weapon();
        let scene = weapon
            .world()
            .filter(|world| read(world.scene().value()) != 0)
            .and_then(|world| Scene::of_world(world))
            .map(|scene| ReticleScene { scene, _ctx: core::marker::PhantomData });
        Some((WeaponId::of(weapon), scene))
    }
}

/// A world's scene for the reticle (Artefact carry's hiding of a gun).
///
/// # Safety
/// `world` is a live client world of the hook's.
pub(super) unsafe fn of_scene<'t>(world: raw::GameWorld) -> Option<ReticleScene<'t>> {
    // SAFETY: the caller's.
    let scene = unsafe { Scene::of_world(world)? };
    Some(ReticleScene { scene, _ctx: core::marker::PhantomData })
}

/// A weapon's world's scene, for the hook that found it.
pub struct ReticleScene<'t> {
    scene: Scene,
    _ctx: core::marker::PhantomData<&'t ()>,
}

impl ReticleScene<'_> {
    /// `pattern`'s model in the scene at `at` (added, or moved there), drawn
    /// in the first-person pass as a movable model, as the aimed optic is.
    pub fn show(&self, sight: Sight, pattern: Pattern, at: &Affine) {
        SUBMITTED.with_current(|current| current[sight as usize] = Some(pattern.id));
        // SAFETY: the pattern's model is held by us for the process; the
        // scene is the hook's; the two bytes set_foreground and
        // set_movable_static write (weapon::set_foreground 0x243D40).
        unsafe {
            if let Some(instance) = pattern.model.0.render_instance().instance() {
                instance.foreground().write(1);
                instance.movable().write(1);
            }
            self.scene.present(pattern.model.0, &at.matrix());
        }
    }

    /// `pattern`'s model out of the scene, when it is in it.
    pub fn hide(&self, pattern: Pattern) {
        pattern.retire();
        // SAFETY: as show; the renderer's remove is guarded by the model's own in-scene byte.
        unsafe { self.scene.remove(pattern.model.0) };
    }

    /// The emission parameter registered with the renderer: the first call
    /// of the process alone gives it (None after).
    pub fn register(&self) -> Option<Emitter> {
        if REGISTERED.swap(true, Ordering::AcqRel) {
            return None;
        }
        // SAFETY: the one borrow of the room (REGISTERED's swap above): its
        // name (a static string) and kind written before the renderer has its
        // address; the renderer is the live scene's.
        unsafe {
            let parameter = (*EMISSION.0.get()).handle();
            parameter.set_name(EMISSION_NAME.as_ptr().cast_mut().cast());
            *parameter.kind() = FLOAT4;
            raw::engine_register_material_parameter(Some(self.scene.renderer()), Some(parameter));
            Some(Emitter(parameter))
        }
    }

    /// The pattern's material appended to its model (once a pattern: a
    /// second would draw it twice).
    pub fn append(&self, pattern: Pattern) {
        // SAFETY: the renderer is the live scene's; the model and the
        // material are held by us, the material's word read (and a reference
        // taken) before the call returns (0x25034).
        unsafe {
            let mut material = raw::ModelMaterialSlotStorage::zeroed();
            material.handle().set_effects(Some(pattern.effects.0));
            raw::engine_append_model_material(Some(self.scene.renderer()), Some(pattern.model.0.render_instance()), Some(material.handle()), APPENDED);
        }
    }

    /// The appended material's emission on `pattern`'s model.
    pub fn emit(&self, emitter: Emitter, pattern: Pattern, emission: Emission) {
        // SAFETY: as append; the value is copied into the command before the
        // call returns (0x24F4A); the parameter's room is ours for the process.
        unsafe {
            let mut material = raw::ModelMaterialSlotStorage::zeroed();
            material.handle().set_effects(Some(pattern.effects.0));
            let value = emission.0;
            raw::engine_set_model_material_parameter(
                Some(self.scene.renderer()),
                Some(pattern.model.0.render_instance()),
                Some(material.handle()),
                APPENDED,
                Some(emitter.0),
                value.as_ptr().cast(),
                core::mem::size_of_val(&value) as u32,
            );
        }
    }
}

/// Centre of the original static resource, independent of the last world transform.
pub fn centre(model: KeptModel) -> Option<[f32; 3]> {
    // SAFETY: KeptModel comes from the static model cook. Its retained
    // instance owns the local AABB, copied as min xyz and max xyz.
    let mut bounds = [0.; 6];
    unsafe {
        let instance = model.0.render_instance().instance()?.static_model();
        raw::engine_static_model_bounds(Some(instance), bounds.as_mut_ptr());
    }
    let [x, y, z, a, b, c] = bounds;
    (bounds.iter().all(|v| v.is_finite()) && x < a && y < b && z < c)
        .then_some([(x + a) * 0.5, (y + b) * 0.5, (z + c) * 0.5])
}

impl ReticleScene<'_> {
    /// Both parts of a lobby inspection use the world pass, at the same depth.
    pub fn show_lobby_model(&self, model: KeptModel, at: &Affine) {
        // SAFETY: the query keeps the static model for the process. This
        // live lobby scene owns its placement until close or deactivation.
        unsafe {
            if !Scene::has(model.0) {
                Scene::as_world(model.0);
            }
            self.scene.present(model.0, &at.matrix());
        }
    }

    pub fn show_world_pattern(&self, pattern: Pattern, at: &Affine) {
        self.show_lobby_model(pattern.model, at);
    }

    pub fn remove_lobby_model(&self, model: KeptModel) {
        // SAFETY: the same retained model and scene as show_lobby_model.
        unsafe { self.scene.remove(model.0) };
    }
}

impl super::world::Player<'_> {
    /// Identity of a live held weapon and the slot it actually occupies.
    pub fn held_reticle(&self) -> Option<(WeaponId, weapon_pickup::WeaponSlot)> {
        if !self.inserted() || !self.alive() {
            return None;
        }
        let slot = super::gun_cook::held_gun(self)?;
        // SAFETY: held_gun checked this live object's class and slot on this thread.
        let gun = unsafe { self.this.held_item()?.weapon() };
        Some((WeaponId::of(gun), slot))
    }

    /// The same profile teams as the match HUD. Players on individual
    /// sides have no teammate here.
    pub fn reticle_team(&self) -> Option<u32> {
        // SAFETY: the player retains its live match profile.
        let team = unsafe { read(self.this.profile()?.team()) };
        (team <= 1).then_some(team)
    }

    pub fn fitted_profile(&self, slot: WeaponSlot) -> Option<(u32, super::upgrades::Records)> {
        let item = KitSlots::of_player(self.this, self.thread())?.item(slot.slot())?;
        // SAFETY: the occupied slot retains its item and the dictionary owns the entry.
        let gun = unsafe { DictId::new(read(item.entry()?.dict_id()))? };
        self.profile_item(slot, gun)
    }

    fn profile_item(&self, slot: WeaponSlot, gun: DictId) -> Option<(u32, super::upgrades::Records)> {
        // SAFETY: the user and its retained profile are alive for the hook.
        let (profile, kit) = unsafe { (self.this.profile()?, read(self.this.kit())) };
        // SAFETY: the user's live match profile, at most three kits and
        // 69 item records (the same bounds as lobby_dress::target_of).
        let record = unsafe {
            if kit >= read(profile.kit_count()).min(3) {
                return None;
            }
            let word = profile.kit_slots().at(usize::from(kit)).slots().at(usize::from(slot.slot()));
            let index = usize::from(read(word.item()));
            if index >= usize::from(read(profile.item_count()).min(69)) {
                return None;
            }
            profile.items().at(index)
        };
        // SAFETY: this live profile record owns its bounded upgrade vector.
        unsafe {
            if read(record.dict()) != gun.get() {
                return None;
            }
            Some((read(record.id()), super::upgrades::read(record.upgrades())?))
        }
    }

}

impl super::world::NetworkClient<'_> {
    /// One match mark on the same connection as the in-game chat.
    pub fn share_mark(&self, seed: u32, mark: weapon_pickup::reticle::Mark) -> bool {
        if self.playback() != super::world::Playback::Match {
            return false;
        }
        // SAFETY: the live client's embedded lobby, on the game thread.
        let lobby = unsafe { self.this.lobby() };
        // SAFETY: the live lobby's transport and its current link.
        if !unsafe { super::lobby::sending(lobby) } {
            return false;
        }
        let bytes = mark.request(seed);
        // SAFETY: the transport has a connection. Begin its inventory
        // request just like LobbyInventory::send_request.
        let packet = unsafe { raw::engine_new_packet(Some(lobby.transport()), 0x46) };
        let Some(packet) = packet else { return false };
        // SAFETY: the new packet owns the writer. It copies the complete
        // fixed-size request before the transport takes ownership.
        unsafe {
            raw::engine_append_packet_bytes(Some(packet.writer()), bytes.as_ptr(), bytes.len() as u32);
            raw::engine_enqueue(Some(lobby.transport()), Some(packet));
        }
        true
    }
}
