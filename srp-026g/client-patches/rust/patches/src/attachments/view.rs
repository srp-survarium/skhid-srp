//! The first-person projection as 0.69d0's camera makes it
//! (`first_person_view_camera_controller::update_camera` 0x2002C2D70 of its
//! exe; `docs/notes/attachments-scopes.md`, "Why the EOTech looks small on
//! the A-545"): the world at the view's FOV and the sight's zoom, and
//! everything held, the gun, its parts and its optic with its reticle, at a
//! projection of its own, 65 degrees times the gun item's factor, from its
//! hip one to its aimed one by the aim; anything that is no gun at 65
//! degrees. The camera samples that lens each frame; the scene's draw
//! command carries it to the render thread, whose foreground pass takes it
//! in place of the world's.
//!
//! One exception: a gun with an optic of its own (0.26g's PSO-1, Leupold,
//! Giperon, EOTech and Walther of the SVD, VSS, VSK-94, Rem 700, SV-98,
//! VSSK, HK416, MSBS, Kriss Vector and P90) is drawn at the world's
//! projection, as before: 0.26g made those models and their eye relief
//! (the gun's `aim_offset`) for it, and 0.69d0 has none of them.
//!
//! Patch 219's player settings (`crate::weapon_view_options`,
//! `docs/notes/weapon-view-settings.md`) scale those angles (1 by default:
//! 0.69d0's exactly), or draw everything held at the world's projection as
//! revision 73 did; and its sight distance moves the eye of iron sights and
//! of sights in the gun's eye plane along its own line toward revision 73's
//! eye: the alignment the game makes at the hands' IK is moved by it
//! ([`eye_shift`], [`eye_aligned`]), the camera never.
//!
//! A pistol is held at the hip where 0.69d0 holds it ([`HipPlace`]): 0.26g
//! holds it as it holds a rifle (the rifles' stance with the pistol's hands
//! clip), where 0.69d0's lens draws it large and low (`docs/notes/
//! attachments-scopes.md`, "The pistols' place in the first person"; aimed,
//! its iron sights' `aim_offset` puts it where 0.69d0 has it).
#![forbid(unsafe_code)]

use ragdoll::math::{Pose, Quat, Vec3};
use weapon_modules::Relief;

use crate::vostok::log::{Piece, line, line_of};
use crate::ragdoll::{matrix_of, pose_of};
use crate::vostok::{Context, Flow, Lock, NoExit, attachments::WeaponId, trig, weapon_view as engine};
use crate::weapon_view_options::{Projection, Scale, SightDistance, ViewOptions, thousandths};
use engine::{HeldGun, Optic, ViewId};

/// A projection's vertical focal length, 1 / tan(fov / 2).
#[derive(Clone, Copy)]
pub(crate) struct Focal(f32);

/// A gun item's two factors of 0.69d0's 65 degrees: at the hip, fully aimed.
#[derive(Clone, Copy)]
pub(crate) struct Profile {
    hip: f32,
    aimed: f32,
}

/// A gun's row of `srp_weapon_views`: its profile, its iron sights'
/// `aim_offset` of revision 73 where the content moved them to 0.69d0's eye
/// (none for a gun with an optic of its own): the sight distance brings
/// the iron sights no nearer than the nearer of the two; and a pistol's
/// place at the hip.
#[derive(Clone, Copy)]
pub(crate) struct GunView {
    profile: Profile,
    aim_offset_026g: Option<f32>,
    pub(crate) hip: Option<HipPlace>,
}

impl GunView {
    /// None for an offset that is no number of a metre or less.
    pub(crate) fn parse(profile: Profile, aim_offset_026g: Option<f32>, hip: Option<HipPlace>) -> Option<GunView> {
        match aim_offset_026g {
            Some(offset) if offset.is_nan() || offset.abs() > 1.0 => None,
            _ => Some(GunView { profile, aim_offset_026g, hip }),
        }
    }
}

/// Where 0.69d0 holds a pistol at the hip in the first person, as the move of
/// the eye's space (`Item`'s axes: right, up, forward) that takes the gun from
/// where 0.26g's clips hold it to there (`hip_move`, `hip_turn`:
/// scripts/weapon-modules/hip_places_069.tsv, made from both builds' clips).
/// 0.69d0 holds the guns of its pistol set on a stance of its own; 0.26g on
/// the rifles' with the pistol's hands clip, and the 0.46c2 pistols' clips
/// hang the gun 20 cm further back than 0.26g's own pistols'.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HipPlace(Pose);

impl HipPlace {
    /// A move of a metre or less and a unit turn (x, y, z, w).
    pub(crate) fn parse([x, y, z]: [f32; 3], [i, j, k, w]: [f32; 4]) -> Option<HipPlace> {
        let shift = Vec3::new(x, y, z);
        let turn = Quat { x: i, y: j, z: k, w };
        let unit = (turn.dot(turn) - 1.0).abs() < 1e-3;
        (shift.is_finite() && turn.is_finite() && shift.length() <= 1.0 && unit).then(|| HipPlace(Pose::new(turn.normalized(), shift)))
    }

    /// `share` of the move: whole at the hip, none fully aimed, where the
    /// alignment to the eye is the gun's place (calculate_aim_alignment).
    fn part(self, share: f32) -> Pose {
        let share = share.clamp(0.0, 1.0);
        Pose::new(Quat::IDENTITY.nlerp(self.0.rotation, share), self.0.position * share)
    }

    /// The `Weapon` bone `weapon` moved in the eye's axes (`item`, the camera)
    /// by the share of the move the aim's `progress` leaves: weapon x item^-1
    /// x the move x item, row vectors (the gun hangs on the bone, 0x2FF600).
    /// None fully aimed (the alignment's bone, bit for bit), and for a bone
    /// or a camera that is no rigid matrix.
    fn placed(self, progress: f32, item: &[f32; 16], weapon: &[f32; 16]) -> Option<[f32; 16]> {
        if progress >= 1.0 {
            return None;
        }
        let (eye, gun) = (pose_of(item)?, pose_of(weapon)?);
        Some(matrix_of(eye.then(self.part(1.0 - progress)).then(eye.inverse()).then(gun)))
    }
}

/// `hands_ik.placed`: process_hands_ik before its hand IK, in the first
/// person: a pistol's `Weapon` bone at 0.69d0's place, the hands then put on
/// the gun there by the IK, the gun drawn there (mt_draw 0x247716). Drawing
/// only: the simulation's bones are not these (the shot leaves from `Item`).
pub fn on_hands_placed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(placing) = engine::placing(ctx)
        && let Some(moved) = placing.hip.placed(placing.progress, &placing.item, &placing.weapon)
    {
        placing.place(moved);
    }
    Flow::Continue
}

impl Profile {
    /// What 0.69d0 holds anything with that gives no factors: 1 and 1
    /// (update_camera's 1.0, 0x2002C2DC6).
    const NONE: Profile = Profile { hip: 1.0, aimed: 1.0 };

    pub(crate) fn parse([hip, aimed]: [f32; 2]) -> Option<Self> {
        (hip > 0.0 && hip <= 1.0 && aimed > 0.0 && aimed <= 1.0).then_some(Self { hip, aimed })
    }

    /// The factors, each times the player's scale (1: 0.69d0's own, the
    /// same floats), interpolated by the aim, then the angle (0.69d0's order).
    fn focal_at(self, progress: f32, hip: Scale, aimed: Scale) -> Option<Focal> {
        trig::focal_length(f64::from(self.factor_at(progress, hip, aimed)) * 32.5_f64.to_radians()).map(Focal)
    }

    /// The factor of 65 degrees at `progress`.
    fn factor_at(self, progress: f32, hip: Scale, aimed: Scale) -> f32 {
        let (hip, aimed) = (self.hip * hip.get(), self.aimed * aimed.get());
        hip + (aimed - hip) * progress.clamp(0.0, 1.0)
    }
}

impl Focal {
    /// The command's field: 0 for no lens.
    pub(crate) fn decode(value: f32) -> Option<Self> {
        (value > 0.0).then_some(Self(value))
    }

    pub(crate) fn value(self) -> f32 {
        self.0
    }

    /// The two scale terms in place of the world projection's, its aspect kept.
    pub(crate) fn diagonal(self, world_x: f32, world_y: f32) -> [f32; 2] {
        [self.0 * (world_x / world_y), self.0]
    }

    /// The lens in a frame drawn with the frame warp's margin (`crop`): the
    /// frame's projection is the picture's widened, so the lens is too (its
    /// vertical focal length over the frame's height over the picture's; the
    /// world's aspect then gives the horizontal its own), and the first person
    /// in the picture is drawn as without the margin. The same lens without one.
    pub(crate) fn in_frame(self, crop: crate::frame_warp::margin::Crop) -> Self {
        Self(crop.narrow(1.0, self.0)[1])
    }
}

/// How the sight distance moves a sight's eye.
#[derive(Clone, Copy, Debug, PartialEq)]
enum EyeMove {
    /// The gun's own iron sights: their eye may come `nearer` metres nearer
    /// the sight at most (to the nearer of the two eyes released builds drew,
    /// revision 73's `aim_offset` and the content's), and go back as far as
    /// asked.
    Iron { nearer: f32 },
    /// A sight in the gun's eye plane: the table's eye and its clamp.
    InPlane(Relief),
    /// Nothing known of another eye: it stays.
    Fixed,
}

/// What a gun is aimed through, for the player's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Aim {
    /// Iron sights, a collimator, the rail iron sight: the sights' angle.
    Sights(EyeMove),
    /// A magnified scope: the scopes' angle, its own eye.
    Scope,
}

impl Aim {
    /// The eye of `relief` (a part's, the table's).
    fn of(relief: Relief) -> Aim {
        match relief {
            Relief::Own => Aim::Scope,
            in_plane @ Relief::InGunPlane { .. } => Aim::Sights(EyeMove::InPlane(in_plane)),
        }
    }

    fn scale(self, sights: Scale, scopes: Scale) -> Scale {
        match self {
            Aim::Sights(_) => sights,
            Aim::Scope => scopes,
        }
    }

    /// How far the eye goes along its line (an `aim_offset` more: positive
    /// nearer the sight) for the player's distance (positive farther).
    fn shift(self, distance: SightDistance) -> f32 {
        let farther = distance.farther();
        if !farther.is_finite() || farther == 0.0 {
            return 0.0;
        }
        match self {
            Aim::Sights(EyeMove::Iron { nearer }) => (-farther).min(nearer),
            Aim::Sights(EyeMove::InPlane(relief)) => relief.shift(farther),
            Aim::Sights(EyeMove::Fixed) | Aim::Scope => 0.0,
        }
    }
}

/// The gun's main sight and its second one (patch 206), with the second
/// one's share of the view (0 none, 1 all).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Aims {
    main: Aim,
    second: Option<(Aim, f32)>,
}

impl Aims {
    fn scale(self, sights: Scale, scopes: Scale) -> Scale {
        let main = self.main.scale(sights, scopes);
        match self.second {
            Some((second, share)) => main.toward(second.scale(sights, scopes), share),
            None => main,
        }
    }

    fn shift(self, distance: SightDistance) -> f32 {
        let main = self.main.shift(distance);
        match self.second {
            Some((second, share)) if share > 0.0 => main + (second.shift(distance) - main) * share.min(1.0),
            _ => main,
        }
    }
}

/// What the player's settings make of a held gun this frame: the lens the
/// foreground takes (None: the world's projection), its angle in tenths of a
/// degree (the log's), and the eye's move.
#[derive(Clone, Copy)]
struct Held {
    lens: Option<Focal>,
    tenths: u32,
    shift: f32,
}

/// The aims of `gun`, whose second sight has `share` of the view; None for
/// a gun with an optic of its own, which keeps the world's projection and
/// its own eye.
fn aims(gun: &HeldGun, eyes: Option<(Option<Relief>, Option<Relief>)>, share: f32) -> Option<Aims> {
    let (main_eye, second_eye) = eyes.unwrap_or((None, None));
    let main = match gun.optic {
        Optic::Own => return None,
        Optic::None => {
            // revision 73's eye, where it was nearer than the content's: as near as the iron sights may come
            let nearer = gun.view.and_then(|view| view.aim_offset_026g).map_or(0.0, |then| then - gun.aim_offset);
            Aim::Sights(EyeMove::Iron { nearer: if nearer.is_finite() { nearer.max(0.0) } else { 0.0 } })
        }
        Optic::Fitted => main_eye.map_or(Aim::Sights(EyeMove::Fixed), Aim::of),
    };
    Some(Aims { main, second: second_eye.map(|eye| (Aim::of(eye), share)) })
}

/// The lens and the eye's move of `gun`.
fn held(gun: &HeldGun, aims: Option<Aims>, options: ViewOptions) -> Held {
    let Some(aims) = aims else { return Held { lens: None, tenths: 0, shift: 0.0 } };
    let (lens, tenths) = match options.projection {
        Projection::World => (None, 0),
        Projection::Own { hip, sights, scopes } => {
            let profile = gun.view.map_or(Profile::NONE, |view| view.profile);
            let aimed = aims.scale(sights, scopes);
            let tenths = (f64::from(profile.factor_at(gun.progress, hip, aimed)) * 650.0 + 0.5) as u32;
            (profile.focal_at(gun.progress, hip, aimed), tenths)
        }
    };
    Held { lens, tenths, shift: aims.shift(options.distance) }
}

/// The lens of anything that is no gun: 65 degrees times the hip's scale.
fn bare_lens(options: ViewOptions) -> Option<Focal> {
    match options.projection {
        Projection::World => None,
        Projection::Own { hip, .. } => Profile::NONE.focal_at(0.0, hip, Scale::ONE),
    }
}

/// The lens of the scene as the last world tick left it, and the view it
/// is for: written by the camera in that tick's players' draw, taken by every
/// scene draw command until the next tick. A frame under a millisecond of the
/// game clock after the last skips the world's tick (game::tick 0x1ECB77) but
/// still draws the scene, the gun where that tick put it: it takes that
/// tick's lens too, never none (the world's projection for one frame: the
/// gun jumping at a high frame rate, revision 74).
static CAMERA: Lock<Option<(ViewId, Focal)>> = Lock::new(None);
/// The lens of the draw command the render thread runs.
static DRAW: Lock<Option<Focal>> = Lock::new(None);
/// The held gun's eye move, written by the camera (the console's values
/// are the game thread's), taken by the hands' alignment of that gun on the
/// thread mt_draw runs on: none for anything else.
static EYE: Lock<Option<(WeaponId, f32)>> = Lock::new(None);
/// The move of the alignment being made, the camera's line times it: taken
/// before calculate_aim_alignment, given back at its return on the same thread.
static PENDING: Lock<Option<[f32; 3]>> = Lock::new(None);
/// What the log said of the held gun at the hip and fully aimed.
static HELD_SAID: Lock<[Option<HeldSaid>; 2]> = Lock::new([None, None]);
/// The foreground has drawn a lens this run (said once).
static DRAWN: Lock<bool> = Lock::new(false);

/// `weapon_view.world_tick`: a world tick without a first-person camera
/// has no lens.
pub fn on_view_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    CAMERA.with(ctx.thread(), |camera| *camera = None);
    Flow::Continue
}

/// `weapon_view.camera`: a gun in first-person hands.
pub fn on_view_camera(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let options = ViewOptions::now(ctx.thread());
    let Some((view, gun)) = engine::gun_camera(ctx) else {
        CAMERA.with(ctx.thread(), |camera| *camera = None);
        return Flow::Continue;
    };
    let (gun, share) = super::sights::switched(ctx, gun);
    let mut eyes = None;
    if let Some(named) = gun.named {
        super::bare(ctx.thread(), named, |_, bare| {
            eyes = Some((bare.eye.map(|eye| eye.relief()), bare.second.map(|second| second.eye.relief())));
        });
    }
    let aims = aims(&gun, eyes, share);
    let held = held(&gun, aims, options);
    say_held(ctx.thread(), &gun, aims, &held);
    CAMERA.with(ctx.thread(), |camera| *camera = held.lens.map(|lens| (view, lens)));
    let moved = (held.shift != 0.0).then_some((gun.weapon, held.shift));
    EYE.with(ctx.thread(), |eye| *eye = moved);
    Flow::Continue
}

/// `weapon_view.no_gun`: anything else in first-person hands, or nothing.
pub fn on_view_no_gun(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let options = ViewOptions::now(ctx.thread());
    let sample = engine::bare_camera(ctx).and_then(|view| Some((view, bare_lens(options)?)));
    CAMERA.with(ctx.thread(), |camera| *camera = sample);
    EYE.with(ctx.thread(), |eye| *eye = None);
    Flow::Continue
}

pub fn on_view_submit(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let sample = CAMERA.with(ctx.thread(), |camera| *camera);
    engine::submit(ctx, sample);
    Flow::Continue
}

pub fn on_view_begin(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let focal = engine::queued(ctx);
    DRAW.with(ctx.thread(), |draw| *draw = focal);
    Flow::Continue
}

pub fn on_view_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    DRAW.with(ctx.thread(), |draw| *draw = None);
    Flow::Continue
}

pub fn on_foreground(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(focal) = DRAW.with(ctx.thread(), |draw| *draw) {
        engine::project(ctx, focal.in_frame(crate::hud_options::scene_crop(ctx.thread())));
        let first = DRAWN.with(ctx.thread(), |drawn| !core::mem::replace(drawn, true));
        if first {
            line(&[Piece::Text("weapon view: the foreground draws what is held at its own projection, focal length "),
                   Piece::Dec(thousandths(focal.value())), Piece::Text(" (thousandths; said once a run)")]);
        }
    }
    Flow::Continue
}

/// What the log said of a held gun, at the hip and fully aimed: its weapon, gun, what it is aimed
/// through, its angle in tenths and the eye's move in tenths of a millimetre.
#[derive(Clone, Copy, PartialEq)]
struct HeldSaid {
    weapon: WeaponId,
    gun: u32,
    through: &'static str,
    tenths: u32,
    eye: u32,
}

/// A line when what a held gun is drawn as at the hip, or fully aimed, differs from what was said
/// last of that end: the settings and the lens proven at work.
fn say_held(thread: &crate::vostok::Thread, gun: &HeldGun, aims: Option<Aims>, held: &Held) {
    let end = match gun.progress {
        p if p <= 0.0 => 0,
        p if p >= 1.0 => 1,
        _ => return,
    };
    let through = match aims.map(|aims| aims.main) {
        None => "its own optic (the world's projection, its own eye)",
        Some(Aim::Sights(EyeMove::Iron { .. } | EyeMove::Fixed)) if gun.optic == Optic::None => "its iron sights",
        Some(Aim::Sights(_)) => "a sight in its eye plane",
        Some(Aim::Scope) => "a magnified scope",
    };
    let said = HeldSaid {
        weapon: gun.weapon,
        gun: gun.gun.map_or(0, |gun| u32::from(gun.get())),
        through,
        tenths: if held.lens.is_some() { held.tenths } else { 0 },
        eye: thousandths(held.shift.abs() * 10.0),
    };
    let changed = HELD_SAID.with(thread, |kept| {
        let changed = kept[end] != Some(said);
        kept[end] = Some(said);
        changed
    });
    if !changed {
        return;
    }
    let at = if end == 0 { "at the hip" } else { "fully aimed" };
    let angle: &[Piece] = if held.lens.is_some() {
        &[Piece::Text("drawn at "), Piece::Dec(said.tenths), Piece::Text(" tenths of a degree")]
    } else {
        &[Piece::Text("drawn at the world's projection")]
    };
    line_of(&[&[Piece::Text("weapon view: gun "), Piece::Dec(said.gun), Piece::Text(" "), Piece::Text(at),
                Piece::Text(" through "), Piece::Text(through), Piece::Text(": ")],
              angle,
              &[Piece::Text(", the eye moved "), Piece::Dec(said.eye), Piece::Text(" tenths of a mm "),
                Piece::Text(if held.shift < 0.0 { "toward the sight" } else { "back" })]]);
}

/// The alignment's move for an eye `shift` metres further along its line
/// (an `aim_offset` that much larger), the camera's line `line` (the Item
/// bone's third row): calculate_aim_alignment gives inverse(T(0, 0, a) x
/// half turn x locator x bone) x Item, and with a + shift that is the same
/// times Item^-1 x T(0, 0, -shift) x Item, the translation -shift x `line`.
fn alignment_move(shift: f32, line: [f32; 3]) -> [f32; 3] {
    line.map(|axis| -shift * axis)
}

/// `hands_ik.aim_alignment` (patch 219, after patch 172): the move of this
/// alignment, when the camera has one for this weapon.
pub(crate) fn eye_shift(ctx: &Context<'_>) {
    let aligning = engine::aligning(ctx);
    let wanted = EYE.with(ctx.thread(), |eye| *eye);
    let by = match (aligning, wanted) {
        (Some((weapon, line)), Some((moved, shift))) if weapon == moved => Some(alignment_move(shift, line)),
        _ => None,
    };
    PENDING.with(ctx.thread(), |pending| *pending = by);
}

/// `hands_ik.aim_aligned`: the alignment just made, moved.
pub(crate) fn eye_aligned(ctx: &Context<'_>) {
    if let Some(by) = PENDING.with(ctx.thread(), |pending| pending.take()) {
        engine::aligned(ctx, by);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gun(optic: Optic, progress: f32) -> HeldGun {
        HeldGun {
            weapon: WeaponId::numbered(1),
            gun: None,
            named: None,
            view: GunView::parse(Profile::parse([1.0, 0.5]).unwrap(), Some(-0.05), None),
            progress,
            optic,
            aim_offset: -0.4789,
        }
    }

    fn focal(degrees: f32) -> f32 {
        1.0 / (degrees.to_radians() / 2.0).tan()
    }

    fn lens(gun: &HeldGun, eyes: Option<(Option<Relief>, Option<Relief>)>, options: ViewOptions) -> Option<Focal> {
        held(gun, aims(gun, eyes, 0.0), options).lens
    }

    /// With the frame warp's margin the lens is the frame's: over the frame's
    /// widened world projection it gives the scale terms of the picture's
    /// lens over the widening, so the gun in the picture is drawn as without
    /// the margin; without one, the same bits.
    #[test]
    fn the_lens_in_a_frame_with_a_margin_is_the_pictures() {
        use crate::frame_warp::margin::{Crop, Margin};
        use crate::vostok::render_size::Size;
        let lens = Focal(focal(52.0));
        let (m00, m11) = (0.881_174_6_f32, 1.566_532_6_f32);
        assert_eq!(lens.in_frame(Crop::Whole).diagonal(m00, m11), lens.diagonal(m00, m11));
        let crop = Margin::DEFAULT.around(Size { width: 2560, height: 1440 }).unwrap();
        let [wide_x, wide_y] = crop.narrow(m00, m11);
        let [x, y] = lens.in_frame(crop).diagonal(wide_x, wide_y);
        let [shown_x, shown_y] = lens.diagonal(m00, m11);
        let [sx, sy] = crop.widening();
        assert!((f64::from(x) * sx - f64::from(shown_x)).abs() < 1e-6 && (f64::from(y) * sy - f64::from(shown_y)).abs() < 1e-6);
    }

    #[test]
    fn the_factors_interpolate_before_the_angle_and_the_aspect_stays() {
        for (progress, angle) in [(0.0, 65.0_f32), (0.5, 48.75), (1.0, 32.5)] {
            let focal = Profile::parse([1.0, 0.5]).unwrap().focal_at(progress, Scale::ONE, Scale::ONE).unwrap();
            assert!((focal.value() - 1.0 / (angle.to_radians() / 2.0).tan()).abs() < 1e-6);
            for aspect in [4.0 / 3.0, 16.0 / 9.0, 21.0 / 9.0] {
                let [x, y] = focal.diagonal(2.0 / aspect, 2.0);
                assert!((x * aspect - y).abs() < 1e-6);
            }
        }
    }

    /// Revision 74's projection, the same floats: the scales are 1 exactly.
    #[test]
    fn the_defaults_are_revision_74_s_lens_bit_for_bit() {
        let rev74 = |profile: Profile, progress: f32| {
            let factor = profile.hip + (profile.aimed - profile.hip) * progress.clamp(0.0, 1.0);
            trig::focal_length(f64::from(factor) * 32.5_f64.to_radians()).unwrap().to_bits()
        };
        for factors in [[1.0, 0.5], [0.75, 0.6], [1.0, 0.35], [0.4, 0.4], [0.65, 0.55]] {
            let profile = Profile::parse(factors).unwrap();
            for progress in [0.0, 0.25, 0.5, 0.9, 1.0] {
                let ours = profile.focal_at(progress, Scale::ONE, Scale::ONE).unwrap().value().to_bits();
                assert_eq!(ours, rev74(profile, progress));
            }
        }
        let magnified = Some((Some(Relief::Own), None));
        for (optic, eyes) in [(Optic::None, None), (Optic::Fitted, magnified)] {
            let held = held(&gun(optic, 0.7), aims(&gun(optic, 0.7), eyes, 0.0), ViewOptions::DEFAULT);
            assert_eq!(held.lens.unwrap().value().to_bits(), rev74(Profile::parse([1.0, 0.5]).unwrap(), 0.7));
            assert_eq!(held.shift.to_bits(), 0.0_f32.to_bits(), "no eye moved");
        }
        assert_eq!(bare_lens(ViewOptions::DEFAULT).unwrap().value().to_bits(), rev74(Profile::NONE, 0.0));
    }

    #[test]
    fn a_gun_with_its_own_optic_keeps_the_world_projection() {
        let aimed = 1.0 / 16.25_f32.to_radians().tan();
        assert!(lens(&gun(Optic::None, 1.0), None, ViewOptions::DEFAULT).is_some_and(|focal| (focal.value() - aimed).abs() < 1e-5));
        let collimator = Some((Some(Relief::InGunPlane { along: -0.2 }), None));
        assert!(lens(&gun(Optic::Fitted, 1.0), collimator, ViewOptions::DEFAULT).is_some_and(|focal| (focal.value() - aimed).abs() < 1e-5));
        assert!(lens(&gun(Optic::Own, 1.0), None, ViewOptions::DEFAULT).is_none());
        let unknown = HeldGun { view: None, ..gun(Optic::None, 1.0) };
        assert!(lens(&unknown, None, ViewOptions::DEFAULT).is_some_and(|focal| (focal.value() - 1.0 / 32.5_f32.to_radians().tan()).abs() < 1e-5));
        assert_eq!(held(&gun(Optic::Own, 1.0), aims(&gun(Optic::Own, 1.0), None, 0.0), ViewOptions::of(65.0, 32.5, 32.5, false, 30.0)).shift, 0.0);
    }

    #[test]
    fn the_settings_scale_each_angle_by_what_is_held() {
        let options = ViewOptions::of(90.0, 52.0, 20.0, false, 0.0);
        let iron = gun(Optic::None, 1.0);
        assert!((lens(&iron, None, options).unwrap().value() - focal(52.0)).abs() < 1e-5);
        assert!((lens(&gun(Optic::None, 0.0), None, options).unwrap().value() - focal(90.0)).abs() < 1e-5);
        let scope = Some((Some(Relief::Own), None));
        assert!((lens(&gun(Optic::Fitted, 1.0), scope, options).unwrap().value() - focal(20.0)).abs() < 1e-5);
        // a pistol keeps its ratio: 0.6 of 65 aimed at 0.69d0's, 52 x 1.2 here
        let pistol = HeldGun { view: GunView::parse(Profile::parse([0.75, 0.6]).unwrap(), None, None), ..iron };
        assert!((lens(&pistol, None, options).unwrap().value() - focal(62.4)).abs() < 1e-4);
        assert!((bare_lens(options).unwrap().value() - focal(90.0)).abs() < 1e-5);
        // the world's projection: no lens at all, for anything held
        let world = ViewOptions::of(65.0, 32.5, 32.5, true, 0.0);
        assert!(lens(&iron, None, world).is_none() && bare_lens(world).is_none());
        // a switch half way from a scope to a collimator: the angle half way
        let both = Some((Some(Relief::Own), Some(Relief::InGunPlane { along: -0.2 })));
        let half = held(&gun(Optic::Fitted, 1.0), aims(&gun(Optic::Fitted, 1.0), both, 0.5), options).lens.unwrap();
        let want = 1.0 / (f64::from((20.0_f32 / 32.5 + 52.0 / 32.5) / 2.0 * 0.5 * 32.5).to_radians()).tan();
        assert!((f64::from(half.value()) - want).abs() < 1e-4);
    }

    /// The checkbox and 100 %: revision 73's eye, for iron sights by the
    /// content's two aim_offsets, in the gun's eye plane by the table's.
    #[test]
    fn the_sight_distance_moves_the_eye_by_its_centimetres_within_the_clamps() {
        let options = |cm: f32| ViewOptions::of(65.0, 32.5, 32.5, false, cm);
        // the PM's iron sights: the content's -0.4789, revision 73's -0.05 nearer by 42.89 cm
        let pm = gun(Optic::None, 1.0);
        let shift = |gun: &HeldGun, eyes, cm| held(gun, aims(gun, eyes, 0.0), options(cm)).shift;
        assert_eq!(shift(&pm, None, 0.0).to_bits(), 0.0_f32.to_bits(), "0: revision 74's eye");
        assert!((shift(&pm, None, 30.0) + 0.30).abs() < 1e-6, "30 cm farther: aim_offset 30 cm less");
        assert!((shift(&pm, None, -20.0) - 0.20).abs() < 1e-6, "20 cm nearer: within revision 73's eye");
        // the MP5's (revision 73's eye 6.7 cm behind the content's): never nearer than the content's
        let mp5 = HeldGun { view: GunView::parse(Profile::parse([1.0, 0.5]).unwrap(), Some(-0.10), None), aim_offset: -0.033, ..pm };
        assert_eq!(shift(&mp5, None, -10.0), 0.0);
        assert!((shift(&mp5, None, 10.0) + 0.10).abs() < 1e-6);
        // a gun without a row: farther only
        let unknown = HeldGun { view: None, ..pm };
        assert_eq!(shift(&unknown, None, -5.0), 0.0);
        assert!((shift(&unknown, None, 5.0) + 0.05).abs() < 1e-6);
        // the M4A1's EOTech, 20.78 cm behind: 10 cm nearer, but never within 6 cm of its reticle
        let m4 = Some((Some(Relief::InGunPlane { along: -0.20781 }), None));
        let fitted = gun(Optic::Fitted, 1.0);
        assert!((shift(&fitted, m4, -10.0) - 0.10).abs() < 1e-6);
        assert!((-0.20781 + shift(&fitted, m4, -20.0) + weapon_modules::LEAST_RELIEF).abs() < 1e-6);
        assert!((shift(&fitted, m4, 50.0) + 0.50).abs() < 1e-6);
        // a magnified scope and an optic of its own: never
        assert_eq!(shift(&fitted, Some((Some(Relief::Own), None)), 30.0), 0.0);
        assert_eq!(shift(&gun(Optic::Own, 1.0), None, 30.0), 0.0);
        // the checkbox leaves the distance as it is
        let world = ViewOptions::of(65.0, 32.5, 32.5, true, 30.0);
        assert!((held(&pm, aims(&pm, None, 0.0), world).shift + 0.30).abs() < 1e-6);
    }

    /// A row-vector affine 4x4 product, as the game's multiply_affine.
    fn product(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
        let mut out = [0.0; 16];
        for row in 0..4 {
            for column in 0..4 {
                out[row * 4 + column] = (0..4).map(|k| a[row * 4 + k] * b[k * 4 + column]).sum();
            }
        }
        out
    }

    fn point(p: [f32; 3], m: &[f32; 16]) -> [f32; 3] {
        let row = [p[0], p[1], p[2], 1.0];
        core::array::from_fn(|c| (0..4).map(|k| row[k] * m[k * 4 + c]).sum())
    }

    /// The TT-33's row of hip_places_069.tsv.
    fn tt33() -> HipPlace {
        HipPlace::parse([-0.061325, 0.035469, 0.029354], [-0.008562, 0.025326, 0.000326, 0.999643]).unwrap()
    }

    #[test]
    fn a_pistol_moves_in_the_eye_s_axes_whole_at_the_hip_and_not_at_all_fully_aimed() {
        // a camera turned and away from the model's origin, the Weapon bone somewhere in front of it
        let item = matrix_of(Pose::new(Quat::from_spline_euler([0.3, -1.1, 0.05]), Vec3::new(0.2, 1.48, -0.4)));
        let weapon = matrix_of(Pose::new(Quat::from_spline_euler([-0.2, 2.9, 0.1]), Vec3::new(0.35, 1.2, 0.1)));
        let eye = pose_of(&item).unwrap().inverse();
        let in_eye = |m: &[f32; 16], p: [f32; 3]| {
            let at = point(p, m);
            let v = eye.apply(Vec3::new(at[0], at[1], at[2]));
            [v.x, v.y, v.z]
        };
        let hip = tt33();
        let moved = hip.placed(0.0, &item, &weapon).unwrap();
        // a gun's point (on the bone) where 0.69d0 has it in the eye's axes: the move of where it was
        for p in [[0.0, 0.0, 0.0], [0.02, -0.05, 0.2], [-0.01, 0.03, 0.36]] {
            let was = in_eye(&weapon, p);
            let want = hip.0.apply(Vec3::new(was[0], was[1], was[2]));
            let got = in_eye(&moved, p);
            assert!((got[0] - want.x).abs() < 1e-5 && (got[1] - want.y).abs() < 1e-5 && (got[2] - want.z).abs() < 1e-5, "{got:?}");
        }
        // half aimed: half the move; fully aimed: the bone as the alignment left it
        let half = hip.placed(0.5, &item, &weapon).unwrap();
        let (was, got) = (in_eye(&weapon, [0.0; 3]), in_eye(&half, [0.0; 3]));
        let whole = in_eye(&moved, [0.0; 3]);
        for k in 0..3 {
            assert!((got[k] - (was[k] + whole[k]) / 2.0).abs() < 2e-3, "{got:?} {was:?} {whole:?}");
        }
        assert_eq!(hip.placed(1.0, &item, &weapon), None);
        // a bone that is no rigid matrix is left
        let scaled = product(&weapon, &[2.0, 0., 0., 0., 0., 2.0, 0., 0., 0., 0., 2.0, 0., 0., 0., 0., 1.]);
        assert_eq!(hip.placed(0.0, &item, &scaled), None);
    }

    #[test]
    fn a_hip_place_is_a_move_of_a_metre_or_less_and_a_unit_turn() {
        assert!(HipPlace::parse([0.0, 0.0, 1.0], [0.0, 0.0, 0.0, 1.0]).is_some());
        assert!(HipPlace::parse([0.0, 0.0, 1.01], [0.0, 0.0, 0.0, 1.0]).is_none());
        assert!(HipPlace::parse([0.0; 3], [0.0, 0.0, 0.1, 1.0]).is_none());
        assert!(HipPlace::parse([f32::NAN, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]).is_none());
        assert_eq!(tt33().part(0.0), Pose::IDENTITY);
    }

    #[test]
    fn the_alignment_moves_back_along_the_camera_s_line() {
        assert_eq!(alignment_move(0.1, [0.0, 0.0, 1.0]), [-0.0, -0.0, -0.1]);
        assert_eq!(alignment_move(0.0, [0.3, 0.4, 0.5]).map(f32::abs), [0.0; 3]);
        assert!(GunView::parse(Profile::NONE, Some(1.5), None).is_none() && GunView::parse(Profile::NONE, Some(f32::NAN), None).is_none());
    }
}
