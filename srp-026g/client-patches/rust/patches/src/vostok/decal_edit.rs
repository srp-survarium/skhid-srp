//! Patch 411's runtime (`patches::helmet_decal`, docs/notes/helmet-decals.md): the lobby
//! character's decal editor at its three sites, read once into typed values, and what is written
//! back (the surface, the camera's height, the pick's result).

use ragdoll::math::Vec3;

use super::context::{Context, Reg};
use super::hook::Thread;
use super::world::{floats, read, write_floats};
use crate::raw;

/// A piece of armour whose surface the editor bakes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Vest,
    Trousers,
    Helmet,
}

impl Piece {
    /// Its kit slot (profile_slot_id).
    const fn slot(self) -> usize {
        match self {
            Piece::Helmet => 0,
            Piece::Vest => 2,
            Piece::Trousers => 4,
        }
    }

    /// Its turn in the character's cook, whose part record a profile keeps at +4608h + turn
    /// (`profile_skin_visual_cook::on_configs_loaded` 0x2054BC, the slot table 0xA79870: gloves,
    /// vest, boots, trousers, helmet, mask, back).
    const fn turn(self) -> usize {
        match self {
            Piece::Vest => 1,
            Piece::Trousers => 3,
            Piece::Helmet => 4,
        }
    }
}

/// A profile holds at most this many items (player_profile's 69 records).
const ITEMS: usize = 69;
const EMPTY: u16 = 0xFFFF;

/// The lobby character the editor works on, while its hook runs.
struct Character<'t> {
    this: raw::LobbyCharacter,
    _thread: &'t Thread,
}

impl Character<'_> {
    /// The copy of its profile it shows, which the game's upgrade windows and its editor read
    /// (patch 300 mirrors the shown look into it, part records too).
    fn shown(&self) -> raw::PlayerProfile {
        // SAFETY: the character, alive on the lobby's thread while the hook runs: its shown
        // index and its three copies.
        unsafe { self.this.copies().at(usize::from(read(self.this.shown()) % 3)) }
    }

    /// The piece of its shown kit whose item is `host` (the item record its slot word names has
    /// that id), None when no piece of the kit is that item.
    fn wearing(&self, host: u32) -> Option<Piece> {
        let copy = self.shown();
        // SAFETY: as `shown`: the copy (a constructed profile), its kit's slot words and its
        // items below their count.
        unsafe {
            let kit = usize::from(read(self.this.kit()));
            if kit >= 3 {
                return None;
            }
            let count = usize::from(read(copy.item_count())).min(ITEMS);
            [Piece::Helmet, Piece::Trousers, Piece::Vest].into_iter().find(|piece| {
                let index = read(copy.kit_slots().at(kit).slots().at(piece.slot()).item());
                index != EMPTY && usize::from(index) < count && read(copy.items().at(usize::from(index)).id()) == host
            })
        }
    }
}

/// start_decal_edit at its choice of the surface (`decal_edit.surface`): the piece of the shown
/// kit the edited item is.
pub struct SurfaceChoice<'t> {
    character: Character<'t>,
    pub worn: Option<Piece>,
}

impl<'t> SurfaceChoice<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<SurfaceChoice<'t>> {
        // SAFETY: the context is this site's: EBP the character start_decal_edit works on, ESI
        // the edited item's id, on the lobby's thread.
        let (this, host) = unsafe {
            (raw::site::decal_edit_surface::character(ctx)?, raw::site::decal_edit_surface::host(ctx))
        };
        let character = Character { this, _thread: ctx.thread() };
        let worn = character.wearing(host);
        Some(SurfaceChoice { character, worn })
    }

    /// The editor bakes on `piece`'s surface: its part record in the shown copy, which the
    /// character's cook wrote (the record's index in the model the bake draws).
    pub fn choose(self, piece: Piece) {
        let copy = self.character.shown();
        // SAFETY: as `Character::shown`: the copy's 23 part records (`turn` is below 7) and the
        // character's surface byte, which bake_decals reads after the site.
        unsafe {
            *self.character.this.decal_surface() = read(copy.part_records().add(piece.turn()));
        }
    }
}

/// start_item_upgrade at its choice of the camera's height (`decal_edit.camera`): the piece of
/// the shown kit the window's item is.
pub struct CameraChoice<'c, 't> {
    ctx: &'c mut Context<'t>,
    camera: raw::LobbyCamera,
    pub worn: Option<Piece>,
}

impl<'c, 't> CameraChoice<'c, 't> {
    pub fn at(ctx: &'c mut Context<'t>) -> Option<CameraChoice<'c, 't>> {
        // SAFETY: the context is this site's: ESI the lobby's own character, EDI the window's
        // item; the character's menu and the menu's camera live with it, on the lobby's thread.
        let (this, host, camera) = unsafe {
            let this = raw::site::decal_edit_camera::character(ctx)?;
            (this, raw::site::decal_edit_camera::host(ctx), this.menu()?.camera()?)
        };
        let worn = Character { this, _thread: ctx.thread() }.wearing(host);
        Some(CameraChoice { ctx, camera, worn })
    }

    /// The camera looks at `height` (m): the join's EAX the camera and XMM0 the height, as the
    /// stock's two branches leave them for the setter.
    pub fn look_at(self, height: f32) {
        self.ctx.set_reg(Reg::Eax, self.camera.address());
        self.ctx.set_xmm_f32(0, height);
    }
}

/// A ray in the lobby's world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub origin: Vec3,
    /// A unit vector.
    pub direction: Vec3,
}

/// The collision the place's pick asks for: the character's collision model (the markers' is
/// 800h).
const PLACE_MASK: u32 = 0x20;

/// pick_decal_place after its ray test (`decal_edit.pick`), when it picks the place of a decal
/// being edited: the piece of the shown kit the edited item is, the cursor's ray and where the
/// character stands.
pub struct PlacePick<'t> {
    frame: raw::DecalPickFrame,
    _thread: &'t Thread,
    pub worn: Option<Piece>,
    pub ray: Ray,
    /// The character's place: its collision model's origin, unturned.
    pub at: Vec3,
}

impl<'t> PlacePick<'t> {
    /// None for a pick of anything else (the markers' click, a pick outside an edit).
    pub fn at(ctx: &'t Context<'_>) -> Option<PlacePick<'t>> {
        // SAFETY: the context is this site's: the pick's frame at ESP (its arguments and the ray
        // it made), live while it runs on the lobby's thread; the character is its argument.
        let (frame, this, host, ray, at) = unsafe {
            let frame = raw::site::decal_edit_pick::frame(ctx)?;
            if read(frame.mask()) != PLACE_MASK || read(frame.user()) != 0 {
                return None;
            }
            let this = frame.character()?;
            if read(this.decal_editing()) == 0 {
                return None;
            }
            let ray = Ray { origin: vec3(floats(frame.origin())), direction: vec3(floats(frame.direction())) };
            (frame, this, read(this.decal_host()), ray, vec3(floats(this.position())))
        };
        let worn = Character { this, _thread: ctx.thread() }.wearing(host);
        Some(PlacePick { frame, _thread: ctx.thread(), worn, ray, at })
    }

    /// The pick's result is `point` and `normal`: the hit path copies them to its outs.
    pub fn hit(self, point: Vec3, normal: Vec3) {
        // SAFETY: as `at`: the result's two float3 in the pick's frame, which the hit path reads
        // after the site.
        unsafe {
            write_floats(self.frame.point(), [point.x, point.y, point.z]);
            write_floats(self.frame.normal(), [normal.x, normal.y, normal.z]);
        }
    }
}

fn vec3([x, y, z]: [f32; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}
