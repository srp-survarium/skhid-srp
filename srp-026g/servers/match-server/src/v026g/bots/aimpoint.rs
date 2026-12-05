//! Where on a seen enemy a bot aims, and whether its shot would go clear
//! (the owner, 2026-10-14: never shoot a player through a wall; when only a
//! part of him shows, aim at that part, not at a head or chest behind
//! something).
//!
//! - **Parts** ([`Part`]): points on the body by stance, at the heights of
//!   0.26g's own hit boxes ([`HIT_BOXES`]: `base_character_full`'s
//!   `hit_targets` on the `scavengers_01` skeleton, placed by the rifles'
//!   `on_site_idle` clips with their look clip at pitch 0, the posing of
//!   `srp-0100b` `combat/pose.rs`; two ports of it on the same files agree
//!   to 0.1 mm): the head the `brain` sphere (1.554 m standing, 1.097 m
//!   crouched), the chest and the belly the front `Chest` and `Spin` boxes
//!   (1.220 / 0.767 and 0.928 / 0.474 m), the thighs and the shins the legs'
//!   capsules. PROVEN (data). Each part is its shape's own
//!   centre in the model frame, turned by the body's yaw as the game turns
//!   its hit body ([`BodyAt`]); a leg part is the nearer leg; the edges lie
//!   0.18 m across the line of sight from the chest point, where a level line
//!   meets a hit shape from every yaw ([`EDGE_M`]).
//! - **Sight** ([`any_part_visible`]): an enemy counts as seen when a line
//!   from the bot's eyes reaches some part, so legs on a stair or a head
//!   over a wall are seen.
//! - **The aim** ([`Sight`]): of the parts that show, the first by
//!   [`Part::AIM_ORDER`] (centre mass first, the head last). The motor
//!   turns to it with the aim's own settle, so a part changing (the enemy
//!   steps behind cover) moves the view as any new aim does. With no part
//!   showing it fires not and keeps the view on the last part it saw, where
//!   he went (a pre-aim, [`PRE_AIM_MS`] after he is out of sight).
//! - **Never through the world:** a shot goes only while the line to the
//!   part is clear (where he is and where his speed takes him by the shot)
//!   and the view's own line, the way the bullet flies, meets nothing short
//!   of him: the view now and the view it turns to this tick (the aim and
//!   its error). The view is the base pitch and the weapon's kick, which
//!   lifts the camera and the bullet together (PROVEN, [`super::recoil`]);
//!   the part of this tick's kick the turn does not take back lifts both
//!   lines (`reflex`). The 0.100b replay starts a shot at the camera (`pose.rs`
//!   `head_matrix`); the muzzle's offset is left out. All on the
//!   bullet mesh ([`mapdata::MapData::bullet_triangles`]: what the game's
//!   bullet ray meets, `cgroup & 8`, PROVEN). The game lets some bullets
//!   through thin stuff (`bullet::try_pierce`, 0x32D960; materials' `armor`, ammo's
//!   `bullet_pierce`), but the mesh keeps no material per face and the rule
//!   was not read: everything in it counts as solid.
//! - **Grenades** are not aimed here: they go over cover on purpose.
//!
//! The cost: a target's parts are looked at again every [`LOOK_AGAIN_MS`],
//! when the target changes or when the bot's eye has moved
//! [`LOOK_EYE_MOVED_M`] from where it looked, in order, stopping at the first that shows
//! (at most 8 rays, 16 for one on the move; 1 or 2 for an enemy in the
//! open); the view's lines are two rays, only at a tick it would fire.

use std::sync::Arc;

use mapdata::{RayTree, Vec3, World};

use super::kin::{forward, yaw_of};
use super::smoke::Veil;
use super::tuning::{CoverRule, SmokeTuning};
use super::view::{MatchView, Place, PlaceView, live_eye};

/// A target's parts are looked at again after this, ms.
pub const LOOK_AGAIN_MS: u32 = 100;
/// ... or sooner, when the bot's eye is this far from where it looked
/// from, metres: a look is of the line from that eye (GUESS: a walker's
/// 3 m/s is 0.15 m a tick, and the view's rays run from the eye now; the
/// bots' own error at a shot was 0.15-0.3 m, `fact-own-eye.md` 5).
pub const LOOK_EYE_MOVED_M: f32 = 0.15;
/// The last part seen is looked at this long after the target is out of
/// sight, ms.
pub const PRE_AIM_MS: u32 = 1_500;
/// The view's line must be clear to this short of the part, metres (the
/// body's own half width: what lies within it is the body's cover, and the
/// line to the part says whether that hides it).
const SHORT_M: f32 = 0.3;
/// A target's parts must show where he is and where his speed takes him by
/// the tick's shot and the next look (the view's places are the clock's,
/// a tick is up to 100 ms ahead of it), at most this far ahead, ms.
const AHEAD_MAX_MS: u32 = 300;

/// 0.26g's player hit boxes at rest, standing and crouched, hip and aimed (tab-separated, its header says the
/// columns): the shapes of `models/character/human/base/base_character_full.skinned_model/hit_targets` on
/// `animations/skeletons/scavengers_01`, placed by the rifles' `on_site_idle` and `on_site_idle_look` clips (pitch 0).
pub const HIT_BOXES: &str = include_str!("hitboxes-026g-idle.tsv");

/// The edges' offset across the line of sight from the chest point, metres. A level line through the chest point
/// offset this far to either side meets one of the body's hit shapes from every yaw, standing and crouched (every 2
/// degrees, all the table's shapes; a cylinder taken as its capsule); at the body's upright axis it met none on 56 of
/// the 360 standing lines. Measured on [`HIT_BOXES`] by `body/edge_cover.py` of the exactness notes.
const EDGE_M: f32 = 0.18;

/// A body as its parts are placed: its feet, its stance, and the yaw its model is turned by. The game turns a player's
/// hit body by the world's `rotation_y` (player +490h, saved at 0x2DB021), the yaw the bots read for every place
/// (`driven.rs`, `PlaceView::yaw`). Each step: an input's turn adds to +490h and sets the mixing tree's object transform
/// to `create_rotation_y` 0x15AE50 of it (`apply_rotation` 0x2D8AD0..0x2D8B76); `set_physics_controller_walk_vector`
/// 0x2D9060 sets the controller's transform to that turn at the player's position (0x2D9089..0x2D911A);
/// `assign_physics_transform` 0x2D93A0 copies the controller's to the player transform +40Ch and hands it to the hit body
/// (0x2D942A..0x2D94A9). (`set_transform` 0x2DAB70 builds +40Ch the same way at the initialisation.)
/// `create_rotation_y`'s rows are (cos a, 0, sin a), (0, 1, 0), (-sin a, 0, cos a): the model's +z (its facing) is
/// [`forward`]`(a)` on the ground, its +x (its right) `forward(a - pi/2)`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BodyAt {
    pub feet: Vec3,
    pub crouched: bool,
    pub yaw: f32,
}

impl BodyAt {
    /// A place's body as the view has it.
    pub fn of(body: &PlaceView) -> Self {
        Self { feet: body.feet, crouched: body.crouched(), yaw: body.yaw }
    }

    /// A body at `feet` facing `eye` (tests and tallies that know no yaw of the body).
    #[cfg(test)]
    pub fn facing(feet: Vec3, crouched: bool, eye: Vec3) -> Self {
        Self { feet, crouched, yaw: yaw_of([eye.x - feet.x, eye.z - feet.z]) }
    }

    /// The model-frame point `m` (x its right, y up, z its facing, from its feet) in the map's frame.
    fn to_map(self, m: Vec3) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        self.feet + Vec3::new(m.x * c - m.z * s, m.y, m.x * s + m.z * c)
    }
}

/// [`Part`]'s points in the model frame of one stance (x its right, y up, z its facing, from the feet), the centres of
/// the table's shapes (hip, not aimed).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Points {
    /// The `brain` sphere.
    head: Vec3,
    /// The front `Chest` box.
    chest: Vec3,
    /// The front `Spin` box.
    belly: Vec3,
    /// Halfway between the belly and the mean of the two up legs (no shape of the table is centred there): a level
    /// line through it meets a hit shape from every yaw, standing and crouched (`body/part_cover.py`).
    pelvis: Vec3,
    /// The up legs' capsules, right and left.
    thighs: [Vec3; 2],
    /// The legs' capsules, right and left.
    shins: [Vec3; 2],
}

/// [`Points`] standing and crouched, read once from [`HIT_BOXES`].
#[derive(Clone, Copy, Debug, PartialEq)]
struct PartPlaces {
    stand: Points,
    crouch: Points,
}

impl PartPlaces {
    /// The table's centre of a shape, by stance, hit part and bone (the hip rows), in the model frame.
    fn centre(table: &str, stance: &str, part: &str, bone: &str) -> Vec3 {
        table
            .lines()
            .filter(|l| !l.starts_with('#') && !l.starts_with("stance"))
            .map(|l| l.split('\t').collect::<Vec<_>>())
            .find(|c| c.len() > 7 && c[0] == stance && c[1] == "0" && c[2] == part && c[3] == bone)
            .and_then(|c| Some(Vec3::new(c[5].parse().ok()?, c[6].parse().ok()?, c[7].parse().ok()?)))
            .unwrap_or_else(|| panic!("hit box table: no {stance} {part} on {bone}"))
    }

    /// The points of a stance. Each is a shape's own centre but the pelvis: a level line through any of them meets a
    /// hit shape from every yaw. The two legs' mean, which the parts were before, lies between the legs and met none
    /// on 84 (thighs) and 126 (shins) of 180 standing lines; so a leg part is one leg, the nearer
    /// ([`Part::point_at`]).
    fn of(table: &str, stance: &str) -> Points {
        let at = |part: &str, bone: &str| Self::centre(table, stance, part, bone);
        let belly = at("front", "Spin");
        let thighs = [at("right_hip", "RightUpLeg"), at("left_hip", "LeftUpLeg")];
        Points {
            head: at("brain", "Head"),
            chest: at("front", "Chest"),
            belly,
            pelvis: (belly + (thighs[0] + thighs[1]) * 0.5) * 0.5,
            thighs,
            shins: [at("right_hip", "RightLeg"), at("left_hip", "LeftLeg")],
        }
    }

    fn get() -> &'static PartPlaces {
        static PLACES: std::sync::OnceLock<PartPlaces> = std::sync::OnceLock::new();
        PLACES.get_or_init(|| {
            let p = PartPlaces { stand: Self::of(HIT_BOXES, "stand"), crouch: Self::of(HIT_BOXES, "crouch") };
            log::info!(
                "bots' body parts from 0.26g's hit boxes, model frame (x right, y up, z facing, from the feet), turned by \
                 the body's yaw: standing {:?}, crouched {:?}",
                p.stand, p.crouch
            );
            p
        })
    }

    fn of_stance(crouched: bool) -> &'static Points {
        let p = Self::get();
        if crouched { &p.crouch } else { &p.stand }
    }
}

/// A point on a body that a bot may see and aim at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Head,
    /// The upper body hit box: the chest.
    Chest,
    /// The lower body hit box.
    Belly,
    Pelvis,
    /// The nearer up leg.
    Thighs,
    /// The nearer leg below the knee.
    Shins,
    /// The chest's edges across the line of sight, as the shooter sees
    /// them (a body half behind a corner).
    LeftEdge,
    RightEdge,
}

impl Part {
    /// The aim's preference: centre mass first, then the chest's edges and
    /// the lower body, the legs, and the head only when nothing else shows.
    pub const AIM_ORDER: [Part; 8] = [
        Part::Chest,
        Part::Belly,
        Part::LeftEdge,
        Part::RightEdge,
        Part::Pelvis,
        Part::Thighs,
        Part::Shins,
        Part::Head,
    ];

    /// The sight's order: the parts most often out of cover first; the
    /// pelvis, between the belly and the thighs, is left out.
    pub const SIGHT_ORDER: [Part; 7] = [
        Part::Chest,
        Part::Head,
        Part::Belly,
        Part::Thighs,
        Part::LeftEdge,
        Part::RightEdge,
        Part::Shins,
    ];

    /// Height of the point over the feet, standing or crouched, metres (a leg part: the mean of the two legs').
    pub fn height(self, crouched: bool) -> f32 {
        let p = PartPlaces::of_stance(crouched);
        match self {
            Part::Head => p.head.y,
            Part::Chest | Part::LeftEdge | Part::RightEdge => p.chest.y,
            Part::Belly => p.belly.y,
            Part::Pelvis => p.pelvis.y,
            Part::Thighs => (p.thighs[0].y + p.thighs[1].y) * 0.5,
            Part::Shins => (p.shins[0].y + p.shins[1].y) * 0.5,
        }
    }

    /// The part of `body` as seen from `eye`.
    pub fn point(self, body: &PlaceView, eye: Vec3) -> Vec3 {
        self.point_at(BodyAt::of(body), eye)
    }

    /// The part of `body` as seen from `eye`: its shape's centre turned by the body's yaw; a leg part the nearer leg
    /// to `eye`; an edge the chest point moved [`EDGE_M`] across the line of sight.
    pub fn point_at(self, body: BodyAt, eye: Vec3) -> Vec3 {
        let p = PartPlaces::of_stance(body.crouched);
        let nearer = |legs: [Vec3; 2]| {
            let [right, left] = legs.map(|m| body.to_map(m));
            if (left - eye).length() < (right - eye).length() { left } else { right }
        };
        let side = match self {
            Part::Head => return body.to_map(p.head),
            Part::Chest => return body.to_map(p.chest),
            Part::Belly => return body.to_map(p.belly),
            Part::Pelvis => return body.to_map(p.pelvis),
            Part::Thighs => return nearer(p.thighs),
            Part::Shins => return nearer(p.shins),
            Part::LeftEdge => -EDGE_M,
            Part::RightEdge => EDGE_M,
        };
        let at = body.to_map(p.chest);
        // To the shooter's right: the line of sight turned a quarter clockwise seen from above (yaw grows to the left,
        // `kin`).
        let right = forward(yaw_of([at.x - eye.x, at.z - eye.z]) - std::f32::consts::FRAC_PI_2);
        at + Vec3::new(right[0] * side, 0.0, right[1] * side)
    }
}

// Rays cast here by this thread (sight and aim), for the tests' counts.
#[cfg(test)]
thread_local! {
    static RAYS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

// [measure] Aims at a target with no part seen and his body alive (the fallback point), and the summed distance of
// the fallback point from his true chest, metres, this thread.
#[cfg(test)]
thread_local! {
    static FALLBACK: std::cell::Cell<(u64, f64)> = const { std::cell::Cell::new((0, 0.0)) };
}

/// The fallback aims so far on this thread: how many, and the mean distance of the point used from his true chest
/// (0 with `aim_last_known` off: the point is his chest).
#[cfg(test)]
pub fn fallback_aims() -> (u64, f64) {
    FALLBACK.with(|f| f.get())
}

/// The rays this thread cast through this module so far.
#[cfg(test)]
pub fn rays_cast() -> u64 {
    RAYS.with(|r| r.get())
}

/// A clear line from `from` to `to` on the bullet mesh, one ray (counted
/// with the bots' sight and aim rays).
pub fn sight_line(sight: &RayTree, from: Vec3, to: Vec3) -> bool {
    visible(sight, from, to)
}

fn visible(sight: &RayTree, from: Vec3, to: Vec3) -> bool {
    #[cfg(test)]
    RAYS.with(|r| r.set(r.get() + 1));
    super::rays::visible(sight, from, to)
}

fn ray_cast(sight: &RayTree, from: Vec3, dir: Vec3, max_t: f32) -> Option<f32> {
    #[cfg(test)]
    RAYS.with(|r| r.set(r.get() + 1));
    super::rays::ray_cast(sight, from, dir, max_t)
}

fn ray_hits(sight: &RayTree, from: Vec3, dir: Vec3, max_t: f32) -> bool {
    #[cfg(test)]
    RAYS.with(|r| r.set(r.get() + 1));
    super::rays::ray_hits(sight, from, dir, max_t)
}

/// Whether some part of `body` shows from `eye`, in
/// [`Part::SIGHT_ORDER`], stopping at the first that does; each ray first
/// takes one from `budget` (none left: not seen).
#[cfg(test)]
pub fn any_part_visible(
    eye: Vec3,
    body: &PlaceView,
    sight: &RayTree,
    budget: impl FnMut() -> bool,
) -> bool {
    shows(eye, BodyAt::of(body), sight, budget)
}

/// [A324] Whether some part of a body at `feet` (crouched or standing, facing `eye`) shows from `eye` on the bullet mesh, the
/// parts a bot's sight looks at ([`Part::SIGHT_ORDER`], `sense.rs`), stopping at the first that does. No budget and no smoke: a
/// plan's test of a place, not a look.
pub fn body_shows(sight: &RayTree, eye: Vec3, feet: Vec3, crouched: bool) -> bool {
    let body = BodyAt { feet, crouched, yaw: super::kin::yaw_of([eye.x - feet.x, eye.z - feet.z]) };
    Part::SIGHT_ORDER.iter().any(|part| visible(sight, eye, part.point_at(body, eye)))
}

/// What a look at a body's parts came to, smoke read ([`look_parts`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartsLook {
    /// A part shows.
    Shows,
    /// None shows, and smoke hid one or more of them (the others were behind the world, or untested).
    Smoke,
    /// None shows on the bullet mesh.
    Hidden,
}

/// [`any_part_visible`] through `veil`: a part the smoke hides is not looked at (no ray, nothing taken from
/// `budget`); the others as [`shows`] looks at them, in the same order with the same budget. With
/// [`Veil::Clear`] the rays and the answer are [`any_part_visible`]'s.
pub fn look_parts(
    eye: Vec3,
    body: &PlaceView,
    sight: &RayTree,
    veil: Veil<'_>,
    mut budget: impl FnMut() -> bool,
) -> PartsLook {
    let at = BodyAt::of(body);
    let mut smoke = false;
    for part in Part::SIGHT_ORDER {
        let point = part.point_at(at, eye);
        if veil.hides(eye, point) {
            smoke = true;
            continue;
        }
        if budget() && visible(sight, eye, point) {
            return PartsLook::Shows;
        }
    }
    if smoke { PartsLook::Smoke } else { PartsLook::Hidden }
}

/// [`any_part_visible`] for `body`, on the bullet mesh alone (tests and the bench's stand-in, which model a human's
/// eyes; a bot's go through [`look_parts`]).
#[cfg(test)]
pub fn shows(eye: Vec3, body: BodyAt, sight: &RayTree, mut budget: impl FnMut() -> bool) -> bool {
    Part::SIGHT_ORDER.iter().any(|part| budget() && visible(sight, eye, part.point_at(body, eye)))
}

/// The first part of `body` in [`Part::AIM_ORDER`] that shows from `eye`, on the bullet mesh alone (tests: a bot's
/// aim goes through the smoke's veil, [`Sight::update`]).
#[cfg(test)]
pub fn aim_part(eye: Vec3, body: &PlaceView, sight: &RayTree) -> Option<Part> {
    aim_part_moving(eye, body, body.feet, sight, Veil::Clear).0
}

/// The part of a body that may be at `then` by the shot: the part
/// must show both where he is and there. Also whether some part shows
/// where he is, which the rays already cast say: the sight's answer
/// ([`TargetLook::look`]) at no ray more. The pelvis, which the sight's
/// order ([`Part::SIGHT_ORDER`]) leaves out, shows him only when a part
/// is found: it cannot show alone.
///
/// Through `veil`: a part the smoke hides, where he is or there, does not show (no ray for it); a look with none
/// showing and one so hidden is [`PartsLook::Smoke`]. With [`Veil::Clear`] the rays and answers are as with no
/// smoke.
fn aim_part_moving(
    eye: Vec3,
    body: &PlaceView,
    then: Vec3,
    sight: &RayTree,
    veil: Veil<'_>,
) -> (Option<Part>, PartsLook) {
    aim_part_moving_in(&Part::AIM_ORDER, eye, body, then, sight, veil)
}

/// [A302 camper calibration, bench only] The aim's order with the head first: the stand-in camper's head-first targets
/// (`SRP_BENCH_CAMPER_HEAD`).
#[cfg(test)]
const HEAD_FIRST_ORDER: [Part; 8] =
    [Part::Head, Part::Chest, Part::Belly, Part::LeftEdge, Part::RightEdge, Part::Pelvis, Part::Thighs, Part::Shins];

/// [`aim_part_moving`] in the aim's `order`.
fn aim_part_moving_in(
    order: &[Part],
    eye: Vec3,
    body: &PlaceView,
    then: Vec3,
    sight: &RayTree,
    veil: Veil<'_>,
) -> (Option<Part>, PartsLook) {
    let moves = then.distance_xz(body.feet) > 0.05;
    // Where his speed takes him: the same stance and yaw (no turn foreseen).
    let there = BodyAt { feet: then, ..BodyAt::of(body) };
    let mut shown = false;
    let mut smoke = false;
    let mut seen = |point: Vec3| {
        if veil.hides(eye, point) {
            smoke = true;
            return false;
        }
        visible(sight, eye, point)
    };
    let part = order.iter().copied().find(|part| {
        let now = seen(part.point(body, eye));
        shown |= now && *part != Part::Pelvis;
        now && (!moves || seen(part.point_at(there, eye)))
    });
    let look = match (shown || part.is_some(), smoke) {
        (true, _) => PartsLook::Shows,
        (false, true) => PartsLook::Smoke,
        (false, false) => PartsLook::Hidden,
    };
    (part, look)
}

/// What the parts looked like at the last look.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Looked {
    who: Place,
    at: u32,
    /// The bot's eye it looked from.
    eye: Vec3,
    crouched: bool,
    part: Option<Part>,
    /// Whether some part showed where he was, or none, smoke hiding one.
    look: PartsLook,
    /// When point-blank collision dead-reckoning drift fell back to fresh authoritative world-fix
    /// positions inside smoke: `(fix_eye, fix_part - fix_eye)` so aiming turns along the true
    /// relative vector and clear-shot rays start from `fix_eye`.
    fix_aim: Option<(Vec3, Vec3)>,
}

/// What the target's parts looked like at a tick, for the sight (the
/// tick's look, `reflex`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetLook {
    /// Some part of him shows from the eyes; or none, smoke hiding one (the sight is lost to smoke); or none.
    pub look: PartsLook,
    /// Looked at again at this tick (every [`LOOK_AGAIN_MS`]), not the last
    /// look's answer kept.
    pub fresh: bool,
}

/// [measure] What kept a shot from going clear ([`Sight::blocked`]): no
/// part of the target shows; the view's ray, or the aim's, hits the world
/// this far along, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Blocked {
    Hidden,
    View(f32),
    Aim(f32),
}

/// Where the aim goes this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aim {
    /// A part of the target shows: at it. Only this aim may lead him or feed his turn (his body is seen).
    Shows(Vec3),
    /// He went into smoke a moment ago (`SmokeTuning::spray_ms`): at the last part seen of him, where he was.
    /// Only fire already going may use it ([`Aim::sprayed`]); nothing of his body now is read.
    Spray(Vec3),
    /// Nothing shows: at the last part seen, or where he is last known; no shot.
    Hidden(Vec3),
}

impl Aim {
    /// The point the view turns to.
    pub fn point(self) -> Vec3 {
        match self {
            Aim::Shows(at) | Aim::Spray(at) | Aim::Hidden(at) => at,
        }
    }

    /// Whether a shot may go: a part shows, or a spray.
    pub fn may_fire(self) -> bool {
        !matches!(self, Aim::Hidden(_))
    }

    /// Whether his body is seen now: the aim may lead him and follow his turn.
    pub fn sees_body(self) -> bool {
        matches!(self, Aim::Shows(_))
    }

    /// This aim, with a spray into smoke refused unless the fire is `continuing`: then it is hidden.
    pub fn sprayed(self, continuing: bool) -> Self {
        match self {
            Aim::Spray(at) if !continuing => Aim::Hidden(at),
            aim => aim,
        }
    }
}

/// One bot's look at its target's parts, kept between ticks (the
/// reflex's; [`super::reflex::Reflex::look`] fills it before each tick).
#[derive(Clone, Default)]
pub struct Sight {
    /// The map, from the first look: without it (a reflex with no map) the
    /// aim is the chest and nothing holds a shot.
    world: Option<Arc<World>>,
    looked: Option<Looked>,
    /// The bot's eye at the last look.
    eye: Vec3,
    /// How far the target is, here and where his speed takes him, at the
    /// nearer, less [`SHORT_M`]: the view's lines must be clear to this.
    reach: f32,
    /// The last part seen of a target, where it was, and when.
    last_seen: Option<(Place, Vec3, u32)>,
    /// That last target's body then (fire through cover aims low at the place he went down).
    last_body: BodyAt,
    /// The target just went into smoke: the spray at the last part seen of him is open (`SmokeTuning::
    /// spray_ms` from that sight), for this target.
    spray: Option<Place>,
    /// [D8] The part of this target a held burst moved its aim to ([`Sight::reachable_part`]), while the burst lasts
    /// (the reflex lets it go with the burst, [`Sight::release_part`]).
    held_part: Option<(Place, Part)>,
    /// [A302 camper calibration, bench only] The share of his targets the stand-in camper aims at the head first
    /// (`SRP_BENCH_CAMPER_HEAD`), the draw's state, and the last target drawn for and its draw.
    #[cfg(test)]
    head_share: Option<f32>,
    #[cfg(test)]
    head_draws: u64,
    #[cfg(test)]
    head_pick: Option<(Place, bool)>,
}

impl std::fmt::Debug for Sight {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sight")
            .field("map", &self.world.is_some())
            .field("looked", &self.looked)
            .field("last_seen", &self.last_seen)
            .field("spray", &self.spray)
            .finish()
    }
}

impl Sight {
    /// [A302 camper calibration, bench only] The share of targets aimed at the head first (`SRP_BENCH_CAMPER_HEAD`).
    #[cfg(test)]
    pub(crate) fn set_head_share(&mut self, share: Option<f32>) {
        self.head_share = share;
    }

    /// [A302 camper calibration, bench only] Whether `who` is aimed at the head first: drawn once a target taken,
    /// with the share, from a fixed sequence (the same run, the same draws).
    #[cfg(test)]
    fn head_first(&mut self, who: Place) -> bool {
        let Some(share) = self.head_share else {
            return false;
        };
        if let Some((w, head)) = self.head_pick
            && w == who
        {
            return head;
        }
        self.head_draws = self.head_draws.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut x = self.head_draws ^ (who as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        let head = ((x >> 11) as f64 / (1u64 << 53) as f64) < f64::from(share);
        self.head_pick = Some((who, head));
        head
    }

    /// Before a tick: the parts of `target` (the reflex's) that show from
    /// `me`'s eyes on `world`'s bullet mesh, looked at again when due.
    /// What the look found, if there is a target alive. The match's smoke,
    /// as the team's `smoke` tuning reads it ([`super::smoke::Clouds::veil`]),
    /// hides parts behind a cloud; a target lost to it within `spray_ms` of
    /// the last part seen of him opens the spray at that part ([`Aim::Spray`]).
    pub fn update(
        &mut self,
        me: &PlaceView,
        target: Option<Place>,
        view: &MatchView,
        world: &Arc<World>,
        smoke: &SmokeTuning,
        now: u32,
    ) -> Option<TargetLook> {
        let veil = view.smoke.veil(view.clock, smoke);
        if !self.world.as_ref().is_some_and(|w| Arc::ptr_eq(w, world)) {
            self.world = Some(world.clone());
        }
        let sight = &world.sight;
        let eye = me.eye();
        self.eye = eye;
        if let Some((who, _, _)) = self.last_seen
            && view.place(who).is_none_or(|p| !p.alive)
        {
            self.last_seen = None;
        }
        self.spray = None;
        let Some((who, body)) =
            target.and_then(|t| view.place(t).filter(|p| p.alive).map(|p| (t, p)))
        else {
            self.looked = None;
            return None;
        };
        // Where his speed takes him by the shot and the next look.
        let ahead_s =
            (now.saturating_sub(view.clock) + LOOK_AGAIN_MS).min(AHEAD_MAX_MS) as f32 / 1000.0;
        let then = body.feet + Vec3::new(body.velocity[0], 0.0, body.velocity[1]) * ahead_s;
        let due = self.looked.is_none_or(|l| {
            l.who != who
                || l.crouched != body.crouched()
                || now >= l.at + LOOK_AGAIN_MS
                || (live_eye() && (l.eye - eye).length() > LOOK_EYE_MOVED_M)
        });
        if due {
            #[cfg(test)]
            let head_first = self.head_first(who);
            #[cfg(test)]
            let (mut part, mut look) = if head_first {
                aim_part_moving_in(&HEAD_FIRST_ORDER, eye, body, then, sight, veil)
            } else {
                aim_part_moving(eye, body, then, sight, veil)
            };
            #[cfg(not(test))]
            let (mut part, mut look) = aim_part_moving(eye, body, then, sight, veil);
            let mut fix_aim = None;
            if part.is_none()
                && look == PartsLook::Smoke
                && let Some((my_fix, their_fix)) =
                    super::view::close_fix_contact(me, body, view.clock, smoke.thin_m.get())
            {
                let fix_eye = super::view::still_eye(my_fix, me.crouched());
                let fix_body = PlaceView { feet: their_fix, velocity: [0.0, 0.0], ..body.clone() };
                #[cfg(test)]
                let (fp, fl) = if head_first {
                    aim_part_moving_in(&HEAD_FIRST_ORDER, fix_eye, &fix_body, their_fix, sight, veil)
                } else {
                    aim_part_moving(fix_eye, &fix_body, their_fix, sight, veil)
                };
                #[cfg(not(test))]
                let (fp, fl) = aim_part_moving(fix_eye, &fix_body, their_fix, sight, veil);
                if let Some(shown_part) = fp {
                    let fix_point = shown_part.point(&fix_body, fix_eye);
                    fix_aim = Some((fix_eye, fix_point - fix_eye));
                    part = Some(shown_part);
                    look = fl;
                } else {
                    look = fl;
                }
            }
            self.looked = Some(Looked {
                who,
                at: now,
                eye,
                crouched: body.crouched(),
                part,
                look,
                fix_aim,
            });
        }
        let look = self.looked.map_or(PartsLook::Hidden, |l| l.look);
        let Some(part) = self.looked.and_then(|l| l.part) else {
            if look == PartsLook::Smoke
                && self
                    .last_seen
                    .is_some_and(|(seen, _, at)| seen == who && now <= at + smoke.spray_ms)
            {
                self.spray = Some(who);
            }
            return Some(TargetLook { look, fresh: due });
        };
        if let Some((fix_eye, offset)) = self.looked.and_then(|l| l.fix_aim) {
            let fix_point = fix_eye + offset;
            self.last_seen = Some((who, fix_point, now));
            self.last_body = BodyAt {
                feet: body.fix_feet.unwrap_or(body.feet),
                crouched: body.crouched(),
                yaw: body.yaw,
            };
            self.reach = offset.length() - SHORT_M;
        } else {
            let point = part.point(body, eye);
            self.last_seen = Some((who, point, now));
            self.last_body = BodyAt::of(body);
            self.reach = (point - eye)
                .length()
                .min((part.point_at(BodyAt { feet: then, ..BodyAt::of(body) }, eye) - eye).length())
                - SHORT_M;
        }
        Some(TargetLook { look, fresh: due })
    }

    /// The map's bullet mesh from the first look: what a thrown grenade
    /// meets ([`super::arc::Mesh`]); none for a reflex never told a map.
    pub fn ground(&self) -> Option<Arc<RayTree>> {
        self.world.as_ref().map(|world| world.sight.clone())
    }

    /// The aim at `who` (`body`: him now, if alive), `chest` with no map:
    /// the part that shows; a spray at the last part seen while it is open;
    /// with no part showing, the last part seen (where he went), else
    /// `known` (where the memory has him: the caller's choice), hidden.
    pub fn aim(&self, who: Place, body: Option<&PlaceView>, chest: Vec3, known: Vec3) -> Aim {
        if self.world.is_none() {
            return Aim::Shows(chest);
        }
        let looked = self.looked.filter(|l| l.who == who);
        let last_seen = self
            .last_seen
            .filter(|(seen, _, _)| *seen == who)
            .map(|(_, at, _)| at);
        match (looked.and_then(|l| l.part), body, last_seen) {
            (Some(_), Some(_), _) if let Some((_, offset)) = looked.and_then(|l| l.fix_aim) => {
                Aim::Shows(self.eye + offset)
            }
            (Some(_), Some(body), _) if let Some((_, part)) = self.held_part.filter(|(held, _)| *held == who) => {
                Aim::Shows(part.point(body, self.eye))
            }
            (Some(part), Some(body), _) => Aim::Shows(part.point(body, self.eye)),
            (_, _, Some(at)) if self.spray == Some(who) => Aim::Spray(at),
            (_, _, Some(at)) => Aim::Hidden(at),
            (_, _, None) => {
                // [measure] A target with no part seen: where the memory has him (`known`) against his true chest.
                #[cfg(test)]
                if body.is_some() {
                    FALLBACK.with(|f| {
                        let (n, sum) = f.get();
                        f.set((n + 1, sum + f64::from((known - chest).length())));
                    });
                }
                Aim::Hidden(known)
            }
        }
    }

    /// At a tick it would fire at `aim`: whether the bullet would go clear
    /// of the world, along the view of `me` now and along the view it turns
    /// to (`aim`'s point with `error`, yaw and pitch, radians), each up to
    /// the target. Always with no map; never when no part shows.
    pub fn clear_shot(&self, me: &PlaceView, aim: &Aim, error: (f32, f32)) -> bool {
        let Some(world) = &self.world else {
            return true;
        };
        if !aim.may_fire() {
            return false;
        }
        if self.reach <= 0.0 {
            return true;
        }
        let eye = me.eye();
        let cast_eye = self
            .looked
            .and_then(|l| l.fix_aim)
            .map_or(eye, |(fix_eye, _)| fix_eye);
        let along = |yaw: f32, pitch: f32| {
            let [fx, fz] = forward(yaw);
            let (c, s) = (pitch.cos(), pitch.sin());
            Vec3::new(fx * c, s, fz * c)
        };
        let to = aim.point() - eye;
        let (yaw, pitch) = (
            yaw_of([to.x, to.z]) + error.0,
            to.y.atan2(to.x.hypot(to.z)) + error.1,
        );
        [along(me.yaw, me.pitch), along(yaw, pitch)]
            .into_iter()
            .all(|dir| !ray_hits(&world.sight, cast_eye, dir, self.reach))
    }

    /// [measure] What keeps [`Self::clear_shot`] from passing, if anything:
    /// no part shows, or which ray hits the world first and how far along
    /// it, metres (the same rays in the same order).
    pub fn blocked(&self, me: &PlaceView, aim: &Aim, error: (f32, f32)) -> Option<Blocked> {
        let Some(world) = &self.world else {
            return None;
        };
        if !aim.may_fire() {
            return Some(Blocked::Hidden);
        }
        if self.reach <= 0.0 {
            return None;
        }
        let eye = me.eye();
        let cast_eye = self
            .looked
            .and_then(|l| l.fix_aim)
            .map_or(eye, |(fix_eye, _)| fix_eye);
        let along = |yaw: f32, pitch: f32| {
            let [fx, fz] = forward(yaw);
            let (c, s) = (pitch.cos(), pitch.sin());
            Vec3::new(fx * c, s, fz * c)
        };
        let to = aim.point() - eye;
        let (yaw, pitch) = (
            yaw_of([to.x, to.z]) + error.0,
            to.y.atan2(to.x.hypot(to.z)) + error.1,
        );
        if let Some(m) = ray_cast(&world.sight, cast_eye, along(me.yaw, me.pitch), self.reach) {
            return Some(Blocked::View(m));
        }
        ray_cast(&world.sight, cast_eye, along(yaw, pitch), self.reach).map(Blocked::Aim)
    }

    /// [D8] A part of `body` (the target `aim` shows) that a shot of the bot would reach, as it can see it: the line from
    /// its eye to the part, and the lines `margin` radians off it up, down, left and right (the spread it expects of its own
    /// shot at that range, `aim_settle::error_rms_deg`; not this shot's drawn error, which no player knows), meet no world
    /// up to [`SHORT_M`] short of the part. The first in [`Part::AIM_ORDER`]; none through a smoke's close fix (`fix_aim`:
    /// its eye is not this one).
    pub fn reachable_part(&self, me: &PlaceView, body: &PlaceView, margin: f32) -> Option<(Part, Vec3)> {
        let world = self.world.as_ref()?;
        if self.looked.is_some_and(|l| l.fix_aim.is_some()) {
            return None;
        }
        let eye = me.eye();
        let along = |yaw: f32, pitch: f32| {
            let [fx, fz] = forward(yaw);
            let (c, s) = (pitch.cos(), pitch.sin());
            Vec3::new(fx * c, s, fz * c)
        };
        Part::AIM_ORDER.iter().map(|part| (*part, part.point(body, eye))).find(|(_, point)| {
            let to = *point - eye;
            let reach = to.length() - SHORT_M;
            let (yaw, pitch) = (yaw_of([to.x, to.z]), to.y.atan2(to.x.hypot(to.z)));
            [(0.0, 0.0), (0.0, margin), (0.0, -margin), (margin, 0.0), (-margin, 0.0)]
                .into_iter()
                .all(|(y, p)| !ray_hits(&world.sight, eye, along(yaw + y, pitch + p), reach))
        })
    }

    /// [D8] A held burst at `who` aims at `part` from now on, while he shows ([`Self::aim`]); each tick's ray test checks the
    /// part again.
    pub fn hold_part(&mut self, who: Place, part: Part) {
        self.held_part = Some((who, part));
    }

    /// [D8] The burst is over: the aim is the look's part again.
    pub fn release_part(&mut self) {
        self.held_part = None;
    }

    /// [measure] How long ago its target's parts were last looked at, ms.
    pub fn looked_ms(&self, now: u32) -> Option<u32> {
        self.looked.map(|l| now.saturating_sub(l.at))
    }

    /// With no target: the last part seen, for [`PRE_AIM_MS`] after.
    pub fn pre_aim(&self, now: u32) -> Option<Vec3> {
        self.last_seen
            .filter(|(_, _, at)| now <= at + PRE_AIM_MS)
            .map(|(_, at, _)| at)
    }

    /// Who was last seen, his body then, and when, if it is within `within_ms` of `now` (fire through cover goes at the
    /// place he was: the shot is aimed low there, at a belly standing, where a body that ducked or stepped behind a crate is).
    pub fn last_place(&self, now: u32, within_ms: u32) -> Option<(Place, BodyAt, u32)> {
        self.last_seen
            .filter(|(_, _, at)| now <= at + within_ms)
            .map(|(who, _, at)| (who, self.last_body, at))
    }

    /// Cached world point of the last part seen of an enemy target, within `within_ms` of `now` (0 raycasts).
    pub fn last_seen_edge(&self, now: u32, within_ms: u32) -> Option<(Place, Vec3, u32)> {
        self.last_seen.filter(|(_, _, at)| now <= at + within_ms)
    }

    /// The share of a bullet's damage that reaches `to` from the bot's eye (`from`), by the game's rule `rule`: the line followed
    /// through what a bullet pierces, giving up under `floor`; so a share under `floor` is only an upper bound. None: no map.
    pub fn damage_share(&self, from: Vec3, to: Vec3, rule: CoverRule, floor: f32) -> Option<f32> {
        let world = self.world.as_ref()?;
        Some(super::rays::follow(&world.sight, from, to, rule.pierce, floor).share.value())
    }

    /// Whether the straight line from `from` to `to` is clear on the map's bullet mesh (one ray).
    /// Returns `true` when no map is attached (standalone tests without a world).
    pub fn line_clear(&self, from: Vec3, to: Vec3) -> bool {
        let Some(world) = &self.world else {
            return true;
        };
        visible(&world.sight, from, to)
    }
}

#[cfg(test)]
mod tests {
    /// The parts' heights are 0.26g's hit boxes as the table gives them (`hitboxes-026g-idle.tsv`, the hip rows).
    #[test]
    fn the_parts_stand_at_the_hit_boxes_of_the_026g_model() {
        use super::Part;
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        assert!(near(Part::Head.height(false), 1.5535) && near(Part::Head.height(true), 1.0969), "the brain sphere");
        assert!(near(Part::Chest.height(false), 1.2203) && near(Part::Chest.height(true), 0.7670), "the front Chest box");
        assert!(near(Part::Belly.height(false), 0.9277) && near(Part::Belly.height(true), 0.4744), "the front Spin box");
        assert!(near(Part::Thighs.height(false), (0.6011 + 0.6599) / 2.0), "the up legs' capsules");
        assert!(near(Part::Shins.height(false), (0.2582 + 0.3207) / 2.0), "the legs' capsules");
        let pelvis = Part::Pelvis.height(false);
        assert!(Part::Thighs.height(false) < pelvis && pelvis < Part::Belly.height(false));
        assert_eq!(Part::LeftEdge.height(false), Part::Chest.height(false));
    }

    /// The parts take the hip rows whether a target aims in or not: the table's aimed rows are its hip rows, every shape
    /// of both stances. The clips (resources.db, `animations/single/weapons/ak/player/`):
    /// - standing, `stand/3rd_view/on_site/aimed_on_site_idle` and `.../aimed_on_site_idle_look` are
    ///   `stand/3rd_view/on_site/on_site_idle` and `.../on_site_idle_look` byte for byte (their `.b-spline` files);
    /// - crouched, `crouch/3rd_view/aimed_on_site_idle` and `..._look` differ from `crouch/3rd_view/on_site_idle` and
    ///   `..._look` in their bytes but pose every hit shape the same (centres and axes) at 7 times over 3 s of the 1.2 s
    ///   loop and looks -1, 0 and +1.
    ///
    /// Posed by the table's own script, `private/pvb-343-check/fighting-record/scripts/hitbox/hbpose.py` (its `CLIPS`),
    /// through `wsl-out/bench/exactness-20261115/body/aimed_vs_hip_t.py` (both under `E:/sur-res-pro`). Should a table
    /// give the aimed pose shapes of its own, this fails and the parts must take the target's aim.
    #[test]
    fn the_aimed_rows_are_the_hip_rows() {
        let rows = |aimed: &str| -> Vec<Vec<&str>> {
            super::HIT_BOXES
                .lines()
                .filter(|l| !l.starts_with('#') && !l.starts_with("stance"))
                .map(|l| l.split('\t').collect::<Vec<_>>())
                .filter(|c| c[1] == aimed)
                .map(|c| [&c[..1], &c[2..]].concat())
                .collect()
        };
        let (hip, aimed) = (rows("0"), rows("1"));
        assert_eq!(hip.len(), 38, "19 shapes a stance");
        assert_eq!(hip, aimed);
    }

    /// [A302 camper calibration] The head-first draw keeps its pick for a target and takes about the share over many.
    #[test]
    fn the_head_first_draw_keeps_its_pick_and_takes_the_share() {
        let mut sight = super::Sight::default();
        assert!(!sight.head_first(3), "no share: never");
        sight.set_head_share(Some(0.25));
        let first = sight.head_first(3);
        assert_eq!(sight.head_first(3), first, "the same target keeps its draw");
        let heads = (0..4000).filter(|&k| sight.head_first(k % 2 + 10 * (k / 2))).count();
        assert!((800..=1200).contains(&heads), "{heads} of 4000");
    }

    use super::*;
    use crate::v026g::bots::know::{Memory, Percept, Source};
    use crate::v026g::bots::reflex::{CombatTuning, Reflex};
    use crate::v026g::bots::rng::Rng;
    use crate::v026g::bots::tuning::{AimTuning, SenseTuning};
    use crate::v026g::bots::view::Mode;
    use crate::v026g::drive::key;

    fn body(place: Place, team: u8, feet: Vec3, crouched: bool) -> PlaceView {
        PlaceView {
            place,
            team,
            bot: true,
            present: true,
            alive: true,
            feet,
            yaw: 0.0,
            pitch: 0.0,
            velocity: [0.0, 0.0],
            keys: if crouched { key::CROUCH } else { 0 },
            health: 1.0,
            spawned: 0,
            kills: 0,
            deaths: 0,
            streak: 0,
            carrying: None,
            seen_at: 0,
            late_ms: 0,
            known_at: 0,
            quiet_steps: 0.0,
            capsule_crouched: false,
            fix_feet: None,
            colliding_with_player: false,
        }
    }

    fn view_of(places: Vec<PlaceView>) -> MatchView {
        MatchView {
            clock: 0,
            mode: Mode::TeamDeathmatch,
            time_left_s: 600.0,
            total_s: 900.0,
            points: [0, 0],
            places,
            batteries: vec![],
            marks: vec![],
            containers: vec![],
            sounds: vec![],
            deaths: vec![],
            world_time: 0,
            can_respawn: [true, true],
            next_battery: None,
            grenades: Vec::new(),
            smoke: Default::default(),
        }
    }

    /// A wall in the plane z = `z` from x = `x0` to `x1`, from `y0` up to
    /// `y1`.
    fn wall(z: f32, x0: f32, x1: f32, y0: f32, y1: f32) -> [[Vec3; 3]; 2] {
        let (a, b) = (Vec3::new(x0, y0, z), Vec3::new(x1, y0, z));
        let (c, d) = (Vec3::new(x1, y1, z), Vec3::new(x0, y1, z));
        [[a, b, c], [a, c, d]]
    }

    /// A map of `walls` alone (its walk grid is not used).
    fn world_of(walls: &[[[Vec3; 3]; 2]]) -> Arc<World> {
        Arc::new(World {
            map: mapdata::MapData::default(),
            grid: Arc::new(mapdata::WalkGrid::build(
                &[],
                [0.0, 0.0, 1.0, 1.0],
                0.25,
                mapdata::Body::default(),
            )),
            sight: Arc::new(RayTree::from_corners(walls.iter().flatten().copied())),
        })
    }

    /// The view of `me` on `point`.
    fn facing(me: &mut PlaceView, point: Vec3) {
        let eye = me.eye();
        let (dx, dz) = (point.x - eye.x, point.z - eye.z);
        me.yaw = super::super::kin::yaw_of([dx, dz]);
        me.pitch = (point.y - eye.y).atan2(dx.hypot(dz));
    }

    /// A bot at the origin facing +z, an enemy at `enemy` (seen and
    /// noticed): one second of ticks with the bot's view kept on where the
    /// reflex aims. Returns the reflex's aim points and whether it fired.
    fn duel(world: &Arc<World>, enemy: PlaceView) -> (Vec<Vec3>, bool) {
        let mut me = body(0, 0, Vec3::ZERO, false);
        let mut view = view_of(vec![me.clone(), enemy.clone()]);
        let aim = AimTuning::default();
        let mut memory = Memory::default();
        let mut reflex = Reflex::default();
        let mut rng = Rng::new(5);
        let seen = |time| Percept {
            who: 1,
            at: enemy.feet,
            error_m: 0.0,
            time,
            source: Source::Seen,
            busy: false,
        };
        memory.update(&[seen(1_000)], 1_000, |_| 300, 3_000, 20_000);
        memory.update(&[seen(1_300)], 1_300, |_| 300, 3_000, 20_000);
        reflex.think(&me, &memory, 1_300, &aim, 1.0, &mut rng);
        assert_eq!(reflex.target(), Some(1));
        let (mut points, mut fired) = (Vec::new(), false);
        for k in 0..20 {
            let now = 1_300 + k * 50;
            memory.update(&[seen(now)], now, |_| 300, 3_000, 20_000);
            view.clock = now;
            reflex.look(&me, &view, world, &mut memory, &SenseTuning::default(), now);
            let o = reflex.tick(&me, &view, &memory, now, true, &aim, 1.0, &mut rng);
            let point = o.look_at.unwrap();
            facing(&mut me, point);
            points.push(point);
            fired |= o.fire;
        }
        (points, fired)
    }

    #[test]
    fn behind_a_waist_high_wall_it_aims_at_the_chest_and_fires() {
        // 1.1 m at 18 m; him at 20 m: the belly is hidden, the chest shows.
        let world = world_of(&[wall(18.0, -3.0, 3.0, 0.0, 1.1)]);
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 20.0), false);
        let eye = body(0, 0, Vec3::ZERO, false).eye();
        assert_eq!(aim_part(eye, &enemy, &world.sight), Some(Part::Chest));
        let (points, fired) = duel(&world, enemy);
        assert!(fired);
        assert!(
            points.iter().all(|p| (p.y - Part::Chest.height(false)).abs() < 1e-3),
            "{points:?}"
        );
    }

    /// The parts are looked at from the eye of the moment, so a look stands only while the eye
    /// is near where it looked from: a step of the bot (the tick's 0.15 m and more) or a
    /// crouch looks again within the 100 ms, the view's pitch (0.13 m at most) does not.
    #[test]
    fn the_parts_are_looked_at_again_when_the_eye_has_moved() {
        let world = world_of(&[]);
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 20.0), false);
        let me = body(0, 0, Vec3::ZERO, false);
        let view = view_of(vec![me.clone(), enemy]);
        let mut sight = Sight::default();
        sight.update(&me, Some(1), &view, &world, &SmokeTuning::default(), 1_000);
        assert_eq!(sight.looked_ms(1_000), Some(0));
        // 50 ms on, the eye 0.1 m along: the look stands.
        let mut then = me.clone();
        then.feet = Vec3::new(0.1, 0.0, 0.0);
        sight.update(&then, Some(1), &view, &world, &SmokeTuning::default(), 1_050);
        assert_eq!(sight.looked_ms(1_050), Some(50));
        // The view up a radian (feet back) lifts the eye 0.13 m: still.
        then.feet = Vec3::ZERO;
        then.pitch = 1.0;
        sight.update(&then, Some(1), &view, &world, &SmokeTuning::default(), 1_050);
        assert_eq!(sight.looked_ms(1_050), Some(50));
        // 0.3 m along: looked at again, from there.
        then.pitch = 0.0;
        then.feet = Vec3::new(0.3, 0.0, 0.0);
        sight.update(&then, Some(1), &view, &world, &SmokeTuning::default(), 1_050);
        assert_eq!(sight.looked_ms(1_050), Some(0));
        // A crouch drops the eye 0.3 m (idle 1.04 against 1.46 m): looked at again.
        then.keys = key::CROUCH;
        sight.update(&then, Some(1), &view, &world, &SmokeTuning::default(), 1_100);
        assert_eq!(sight.looked_ms(1_100), Some(0));
        // And the look is as old as ever when nothing moved: 100 ms on, again.
        sight.update(&then, Some(1), &view, &world, &SmokeTuning::default(), 1_150);
        assert_eq!(sight.looked_ms(1_150), Some(50));
        sight.update(&then, Some(1), &view, &world, &SmokeTuning::default(), 1_200);
        assert_eq!(sight.looked_ms(1_200), Some(0));
    }

    /// `CombatTuning::live_eye` off: a look stands its whole 100 ms whatever the eye did (the step and the crouch that
    /// look again with the switch on, `the_parts_are_looked_at_again_when_the_eye_has_moved`); it is looked at
    /// again at its time.
    #[test]
    fn with_the_switch_off_a_moved_eye_does_not_look_again() {
        use crate::v026g::bots::view::set_live_eye;
        struct On;
        impl Drop for On {
            fn drop(&mut self) {
                set_live_eye(true);
            }
        }
        set_live_eye(false);
        let _on = On;
        let world = world_of(&[]);
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 20.0), false);
        let me = body(0, 0, Vec3::ZERO, false);
        let view = view_of(vec![me.clone(), enemy]);
        let mut sight = Sight::default();
        sight.update(&me, Some(1), &view, &world, &SmokeTuning::default(), 1_000);
        assert_eq!(sight.looked_ms(1_000), Some(0));
        // 0.3 m along: the look stands.
        let mut then = me.clone();
        then.feet = Vec3::new(0.3, 0.0, 0.0);
        sight.update(&then, Some(1), &view, &world, &SmokeTuning::default(), 1_050);
        assert_eq!(sight.looked_ms(1_050), Some(50));
        // A crouch (the old eye 1.6 to 0.95 m): still.
        then.keys = key::CROUCH;
        sight.update(&then, Some(1), &view, &world, &SmokeTuning::default(), 1_050);
        assert_eq!(sight.looked_ms(1_050), Some(50));
        // 100 ms on: looked at again.
        sight.update(&then, Some(1), &view, &world, &SmokeTuning::default(), 1_100);
        assert_eq!(sight.looked_ms(1_100), Some(0));
    }

    #[test]
    fn over_a_high_wall_only_the_head_shows_and_is_aimed_at() {
        let world = world_of(&[wall(19.0, -3.0, 3.0, 0.0, 1.45)]);
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 20.0), false);
        let eye = body(0, 0, Vec3::ZERO, false).eye();
        assert_eq!(aim_part(eye, &enemy, &world.sight), Some(Part::Head));
        let (points, fired) = duel(&world, enemy);
        assert!(fired);
        assert!(points.iter().all(|p| (p.y - Part::Head.height(false)).abs() < 1e-3));
    }

    /// A bot at the origin facing +z, an enemy at `enemy` (seen and
    /// noticed), four seconds of ticks: the bot's view is its base pitch
    /// and its weapon's kick as the client moves it (`recoil`); each tick
    /// the view is turned onto where the reflex aims, with the reflex's
    /// pull. Returns the longest run of ticks it fired, and the ticks it fired with the view's line (the shot's, kick and all)
    /// meeting the world short of the enemy.
    fn kicked_burst(world: &Arc<World>, enemy: PlaceView, aim: &AimTuning) -> (u32, u32) {
        let mut me = body(0, 0, Vec3::ZERO, false);
        let mut view = view_of(vec![me.clone(), enemy.clone()]);
        let mut memory = Memory::default();
        let mut reflex = Reflex::default();
        assert!(reflex.hands().held().gun.auto);
        let mut rng = Rng::new(5);
        let seen = |time| Percept {
            who: 1,
            at: enemy.feet,
            error_m: 0.0,
            time,
            source: Source::Seen,
            busy: false,
        };
        memory.update(&[seen(1_000)], 1_000, |_| 300, 3_000, 20_000);
        memory.update(&[seen(1_300)], 1_300, |_| 300, 3_000, 20_000);
        reflex.think(&me, &memory, 1_300, aim, 1.0, &mut rng);
        let mut base = 0.0;
        let (mut run, mut longest, mut into_world) = (0, 0, 0);
        let reach = (enemy.chest() - body(0, 0, Vec3::ZERO, false).eye()).length();
        for k in 0..80 {
            let now = 1_300 + k * 50;
            memory.update(&[seen(now)], now, |_| 300, 3_000, 20_000);
            view.clock = now;
            let kick = reflex.weapon_tick(&me, now);
            me.pitch = base + kick;
            reflex.look(&me, &view, world, &mut memory, &SenseTuning::default(), now);
            let o = reflex.tick(&me, &view, &memory, now, true, aim, 1.0, &mut rng);
            if o.fire {
                let [fx, fz] = forward(me.yaw);
                let (c, s) = (me.pitch.cos(), me.pitch.sin());
                into_world += u32::from(ray_cast(&world.sight, me.eye(), Vec3::new(fx * c, s, fz * c), reach).is_some());
            }
            let before = me.pitch;
            facing(&mut me, o.look_at.unwrap());
            let turn = me.pitch - before + o.pull;
            let keys = if o.fire { key::FIRE } else { 0 };
            base += turn + reflex.sent(now, keys, turn);
            run = if o.fire { run + 1 } else { 0 };
            longest = longest.max(run);
        }
        (longest, into_world)
    }

    #[test]
    fn a_burst_through_a_slit_stays_in_it_as_the_turns_take_back_the_kick() {
        // Only the head shows, between a wall up to 1.35 m and a beam from
        // 1.85 m, 19 m out: the line has a quarter metre either way. The
        // kick lifts the view and the shot with it (PROVEN, `recoil`), and
        // the wall test is on the view. With the kick taken back by the
        // turns, the view stays on the head and a burst runs its length.
        let world = world_of(&[
            wall(19.0, -3.0, 3.0, 0.0, 1.35),
            wall(19.0, -3.0, 3.0, 1.85, 4.0),
        ]);
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 20.0), false);
        let eye = body(0, 0, Vec3::ZERO, false).eye();
        assert_eq!(aim_part(eye, &enemy, &world.sight), Some(Part::Head));
        let (longest, into_world) = kicked_burst(&world, enemy.clone(), &AimTuning::default());
        // Bursts are 500-1000 ms: at least 400 ms of them held, every shot through the slit.
        assert!(longest >= 8, "longest burst {} ms", longest * 50);
        assert_eq!(into_world, 0, "shots into the wall or the beam");
        // Left to lift the view, the kick of the first shot takes the line
        // into the beam by the next tick. [D8] The client fires whatever the ray (`fire_pred` 0x2E3CB0): held on there (#2218),
        // the burst's shots went into the beam. A view whose own ray is closed lets go: no shot into the world, the burst cut
        // at the beam (`reflex::ray_stops`).
        let lifted = AimTuning {
            combat: CombatTuning {
                recoil_pull: 0.0,
                recoil_pull_low: 0.0,
                ..CombatTuning::default()
            },
            ..AimTuning::default()
        };
        let (longest, into_world) = kicked_burst(&world, enemy, &lifted);
        assert!(longest <= 2, "let go at the beam: longest burst {} ms", longest * 50);
        assert_eq!(into_world, 0, "no shot into the beam");
    }

    /// A duel in the open at 20 m with a smoke cloud between from `hides_at` (its puffs dense enough then),
    /// read by `smoke`: the ticks it fired.
    ///
    /// As the live think: the memory is given a `Seen` sensing only while no cloud covers his chest (the defaults'
    /// sight window: the refresh on, its grace and hold), and the reflex looks through the cloud. With `turning`,
    /// he walks across at 5 m/s, back and forth every 200 ms, from the moment the cloud hides him. Returns the
    /// ticks it fired and the view's points at its spray ticks.
    fn smoke_duel(
        smoke: &crate::v026g::bots::tuning::SmokeTuning,
        hides_at: u32,
        turning: bool,
    ) -> (Vec<u32>, Vec<Vec3>) {
        use crate::v026g::bots::know::SightWindow;
        use crate::v026g::bots::smoke::{Cloud, Clouds, MatchMs, SmokeGrenade};
        use crate::v026g::bots::tuning::Tuning;
        let world = world_of(&[]);
        let mut enemy = body(1, 1, Vec3::new(0.0, 0.0, 20.0), false);
        let mut me = body(0, 0, Vec3::ZERO, false);
        let mut view = view_of(vec![me.clone(), enemy.clone()]);
        let shape = SmokeGrenade::RDG_M.cloud;
        // Hiding by `hides_at`, or from the blast when that is sooner than its forming (smoke from the start).
        let pours = MatchMs(hides_at.saturating_sub(crate::v026g::bots::smoke::Forming::of(smoke).ms(&shape)));
        view.smoke = Clouds::new(vec![Cloud {
            by: 1,
            team: 1,
            placed: crate::v026g::bots::smoke::Placed::Arc,
            centre: Vec3::new(0.0, 0.0, 10.0),
            thrown: MatchMs(pours.0.saturating_sub(shape.fuse_ms)),
            pours,
            shape,
        }]);
        let tuning = Tuning::default();
        let (mut aim, sense) = (tuning.aim.clone(), tuning.sense.clone());
        // Hold a single long burst so fire is going when the cloud comes; the burst draw is tested in `reflex.rs`.
        let steady = crate::v026g::bots::reflex::HeldGroups {
            typical: vec![crate::v026g::bots::reflex::HeldPoint { at_m: 20.0, q: [3_000; 13] }],
            best: vec![crate::v026g::bots::reflex::HeldPoint { at_m: 20.0, q: [3_000; 13] }],
        };
        aim.combat.fire.burst_human = crate::v026g::bots::reflex::HumanBursts { smg: steady.clone(), rifle: steady };
        let mut memory = Memory::default();
        memory.set_sight_window(SightWindow::of(&sense, &tuning.cheats));
        let mut reflex = Reflex::default();
        let mut rng = Rng::new(5);
        let seen = |at: Vec3, time| Percept {
            who: 1,
            at,
            error_m: 0.0,
            time,
            source: Source::Seen,
            busy: false,
        };
        memory.update(&[seen(enemy.feet, 1_000)], 1_000, |_| 300, 3_000, 20_000);
        memory.update(&[seen(enemy.feet, 1_300)], 1_300, |_| 300, 3_000, 20_000);
        reflex.think(&me, &memory, 1_300, &aim, 1.0, &mut rng);
        let (mut fired, mut sprayed) = (Vec::new(), Vec::new());
        for k in 0..60 {
            let now = 1_300 + k * 50;
            if turning && now >= hides_at {
                let way = if ((now - hides_at) / 200).is_multiple_of(2) { 5.0 } else { -5.0 };
                enemy.velocity = [way, 0.0];
                enemy.feet.x += way * 0.05;
            }
            view.places[1] = enemy.clone();
            view.clock = now;
            // A sensing only through clear air, as the think's look gives it.
            let percepts: Vec<Percept> = if view.smoke.covers(now, smoke, me.eye(), enemy.chest()) {
                Vec::new()
            } else {
                vec![seen(enemy.feet, now)]
            };
            memory.update(&percepts, now, |_| 300, 3_000, 20_000);
            reflex.look_through(&me, &view, &world, &mut memory, &sense, smoke, now);
            let o = reflex.tick(&me, &view, &memory, now, true, &aim, 1.0, &mut rng);
            // No view of its own once the memory let him go (no target, nothing to pre-aim).
            let Some(look_at) = o.look_at else {
                continue;
            };
            facing(&mut me, look_at);
            if o.fire {
                fired.push(now);
                if now >= hides_at {
                    sprayed.push(look_at);
                }
            }
        }
        (fired, sprayed)
    }

    #[test]
    fn smoke_hides_him_and_only_fire_already_going_sprays_his_last_spot_for_a_moment() {
        use crate::v026g::bots::tuning::SmokeTuning;
        let on = SmokeTuning::default();
        let no_spray = SmokeTuning {
            spray_ms: 0,
            ..SmokeTuning::default()
        };
        let hides_at = 2_500;
        // It fires before the smoke, sprays at most `spray_ms` after it last saw him, then stops. With the live
        // sight window the memory lets him go once its grace after the failed look ends, so the spray is shorter
        // than `spray_ms`: its length is printed.
        let (fired, _) = smoke_duel(&on, hides_at, false);
        assert!(fired.iter().any(|&t| t < hides_at), "{fired:?}");
        let last = *fired.last().unwrap();
        assert!(last >= hides_at && last <= hides_at + on.spray_ms, "sprayed to {last}: {fired:?}");
        println!("smoke duel: the spray ran {} ms past the cloud", last - hides_at);
        // No spray: it stops once the look finds the smoke (a look every 100 ms).
        let (stopped, _) = smoke_duel(&no_spray, hides_at, false);
        assert!(stopped.iter().all(|&t| t < hides_at + LOOK_AGAIN_MS), "{stopped:?}");
        // Smoke from the start: it never saw him, so nothing is going and nothing is sprayed.
        assert!(smoke_duel(&on, 1_000, false).0.is_empty());
    }

    /// A spray is at the last part seen of him and nothing of his body now: he turns back and forth inside the
    /// cloud and the view's point does not move (no lead, no turn feed: `Aim::Spray`).
    #[test]
    fn a_spray_does_not_follow_a_target_turning_inside_the_cloud() {
        use crate::v026g::bots::tuning::SmokeTuning;
        let (fired, sprayed) = smoke_duel(&SmokeTuning::default(), 2_500, true);
        assert!(!sprayed.is_empty(), "no spray: {fired:?}");
        assert!(sprayed.iter().all(|p| (*p - sprayed[0]).length() < 1e-4), "{sprayed:?}");
    }

    /// A duel at 20 m in the open that a crate (armor `armor`, 2 m high) comes between from `shut_at`, the enemy no longer sensed
    /// (he went behind it): the ticks the bot fired from then on, the reflex's through-fire counts and the share at the crate.
    fn through_duel(armor: f32, tuning: &AimTuning, shut_at: u32) -> (Vec<(u32, Vec3)>, crate::v026g::bots::reflex::ThroughStats, f32) {
        use crate::v026g::bots::know::SightWindow;
        use crate::v026g::bots::tuning::{CoverRule, SmokeTuning, Tuning};
        use mapdata::{Armor, FaceArmor};
        let open = world_of(&[]);
        // Wound to face the bot: the pierce meets front faces.
        let crate_tris = wall(10.0, -3.0, 3.0, 0.0, 2.0);
        let shut = Arc::new(World {
            map: mapdata::MapData::default(),
            grid: open.grid.clone(),
            sight: Arc::new(RayTree::from_armored_corners(
                crate_tris.iter().flatten().copied().collect::<Vec<_>>().chunks(3).map(|t| ([t[0], t[2], t[1]], FaceArmor::Material(Armor::new(armor).unwrap()))),
            )),
        });
        let rule = CoverRule {
            pierce: mapdata::Pierce::new(0.3125).unwrap(),
            max_share: 0.5,
            spot_cost: crate::v026g::bots::tuning::SpotCost::of(0.5),
        };
        let eye = body(0, 0, Vec3::ZERO, false).eye();
        let share = shut.sight.follow(eye, Vec3::new(0.0, Part::Belly.height(false), 20.0), rule.pierce, 0.0).share.value();
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 20.0), false);
        let mut me = body(0, 0, Vec3::ZERO, false);
        let view = view_of(vec![me.clone(), enemy.clone()]);
        let full = Tuning::default();
        let sense = full.sense.clone();
        let mut memory = Memory::default();
        memory.set_sight_window(SightWindow::of(&sense, &full.cheats));
        let mut reflex = Reflex::default();
        reflex.set_cover_rule(Some(rule));
        let mut rng = Rng::new(5);
        let seen = |time| Percept { who: 1, at: enemy.feet, error_m: 0.0, time, source: Source::Seen, busy: false };
        memory.update(&[seen(1_000)], 1_000, |_| 300, 3_000, 20_000);
        memory.update(&[seen(1_300)], 1_300, |_| 300, 3_000, 20_000);
        reflex.think(&me, &memory, 1_300, tuning, 1.0, &mut rng);
        let mut fired = Vec::new();
        let smoke = SmokeTuning::default();
        for k in 0..60 {
            let now = 1_300 + k * 50;
            let shut_now = now >= shut_at;
            let mut view = view.clone();
            view.clock = now;
            if !shut_now {
                memory.update(&[seen(now)], now, |_| 300, 3_000, 20_000);
            } else {
                memory.update(&[], now, |_| 300, 3_000, 20_000);
            }
            reflex.look_through(&me, &view, if shut_now { &shut } else { &open }, &mut memory, &sense, &smoke, now);
            let o = reflex.tick(&me, &view, &memory, now, true, tuning, 1.0, &mut rng);
            if let Some(look_at) = o.look_at {
                facing(&mut me, look_at);
            }
            if o.fire && shut_now {
                fired.push((now, o.look_at.unwrap_or(Vec3::ZERO)));
            }
        }
        (fired, reflex.through_stats(), share)
    }

    #[test]
    fn a_bot_goes_on_firing_a_moment_through_cover_that_lets_its_bullets_pass() {
        use crate::v026g::bots::reflex::CombatTuning;
        let on = AimTuning::default();
        let off = AimTuning { combat: CombatTuning { fire_through_ms: 0, ..CombatTuning::default() }, ..AimTuning::default() };
        let shut_at = 2_500;
        // A thin crate: most of the damage reaches him. It fires on after the sight is lost, no longer than the window.
        let (fired, stats, share) = through_duel(0.05, &on, shut_at);
        assert!(share >= 0.8, "the premise: share {share}");
        assert!(!fired.is_empty() && stats.ticks as usize == fired.len(), "{fired:?} {stats:?}");
        assert!(stats.bursts >= 1 && stats.refused_share == 0, "{stats:?}");
        let last = fired.last().unwrap().0;
        assert!(last <= shut_at + on.combat.fire_through_ms, "fired to {last}: {fired:?}");
        // Aimed low at the place he went down (his belly standing, turned by his yaw there), not at the chest it last saw
        // over the crate.
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 20.0), false);
        let belly = Part::Belly.point_at(BodyAt::of(&enemy), body(0, 0, Vec3::ZERO, false).eye());
        assert!(fired.iter().all(|(_, at)| (*at - belly).length() < 0.01), "{belly:?} {fired:?}");
        // One burst a gap: the bursts begun are no closer than the gap.
        assert!(stats.bursts <= 1 + on.combat.fire_through_ms / on.combat.fire_through_gap_ms, "{stats:?}");
        // Switched off: it does not fire at what it does not see.
        let (blind, none, _) = through_duel(0.05, &off, shut_at);
        assert!(blind.is_empty() && none.total() == 0, "{blind:?} {none:?}");
        // A wall that stops the bullet: nothing goes, and the refusal is counted.
        let (stopped, refused, share) = through_duel(50.0, &on, shut_at);
        assert!(share < 0.8, "the premise: share {share}");
        assert!(stopped.is_empty() && refused.refused_share > 0 && refused.ticks == 0, "{stopped:?} {refused:?}");
    }

    #[test]
    fn fully_behind_a_wall_it_does_not_fire_though_its_memory_says_seen() {
        // He just stepped behind 3 m of wall; the memory's sight lasts.
        let world = world_of(&[wall(18.0, -3.0, 3.0, 0.0, 3.0)]);
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 20.0), false);
        let eye = body(0, 0, Vec3::ZERO, false).eye();
        assert_eq!(aim_part(eye, &enemy, &world.sight), None);
        let (_, fired) = duel(&world, enemy);
        assert!(!fired);
        // The same without the wall fires.
        let (_, fired) = duel(&world_of(&[]), body(1, 1, Vec3::new(0.0, 0.0, 20.0), false));
        assert!(fired);
    }

    #[test]
    fn half_behind_a_corner_it_aims_at_the_side_that_shows() {
        // A wall's end at x = 0.05, 15 m out; him at 20 m on the line
        // (facing +z, the shooter's right is +x): his middle and the
        // shooter's left of him are behind it, the right edge shows.
        let world = world_of(&[wall(15.0, -6.0, 0.05, 0.0, 3.0)]);
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 20.0), false);
        let eye = body(0, 0, Vec3::ZERO, false).eye();
        let part = aim_part(eye, &enemy, &world.sight).unwrap();
        assert_eq!(part, Part::RightEdge);
        let at = part.point(&enemy, eye);
        assert!(at.x > 0.1, "the side out of cover: {at:?}");
        let (points, fired) = duel(&world, enemy.clone());
        assert!(fired);
        assert!(points.iter().all(|p| p.x > 0.1));
        // The other way round the corner: the other edge.
        let world = world_of(&[wall(15.0, -0.05, 6.0, 0.0, 3.0)]);
        assert_eq!(aim_part(eye, &enemy, &world.sight), Some(Part::LeftEdge));
        let at = Part::LeftEdge.point(&enemy, eye);
        assert!(at.x < -0.1, "{at:?}");
    }

    #[test]
    fn a_crouched_enemy_behind_a_low_wall_is_not_shot_standing_up_he_is() {
        let world = world_of(&[wall(19.0, -3.0, 3.0, 0.0, 1.15)]);
        let eye = body(0, 0, Vec3::ZERO, false).eye();
        let crouched = body(1, 1, Vec3::new(0.0, 0.0, 20.0), true);
        assert_eq!(aim_part(eye, &crouched, &world.sight), None);
        assert!(!any_part_visible(eye, &crouched, &world.sight, || true));
        let (_, fired) = duel(&world, crouched);
        assert!(!fired);
        let standing = body(1, 1, Vec3::new(0.0, 0.0, 20.0), false);
        assert_eq!(aim_part(eye, &standing, &world.sight), Some(Part::Chest));
        let (_, fired) = duel(&world, standing);
        assert!(fired);
    }

    #[test]
    fn legs_under_a_screen_are_seen_and_aimed_at() {
        // A screen from 0.8 m up hides all but the legs.
        let world = world_of(&[wall(19.0, -3.0, 3.0, 0.8, 4.0)]);
        let eye = body(0, 0, Vec3::ZERO, false).eye();
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 20.0), false);
        assert!(any_part_visible(eye, &enemy, &world.sight, || true));
        assert!(!world.sight.visible(eye, enemy.eye()) && !world.sight.visible(eye, enemy.chest()));
        assert_eq!(aim_part(eye, &enemy, &world.sight), Some(Part::Thighs));
        let (points, fired) = duel(&world, enemy);
        assert!(fired);
        assert!(points.iter().all(|p| p.y < 0.8));
    }

    /// [D8] The part a held burst moves to, by what the bot sees: legs under a screen, the thighs' lines within the expected
    /// spread of the screen's edge, the next part clear by it (the shins); the head over a wall, its lines within the spread
    /// of the wall's top, none.
    #[test]
    fn a_held_bursts_aim_moves_to_a_part_clear_by_its_expected_spread() {
        let screen_from = 0.8;
        let world = world_of(&[wall(19.0, -3.0, 3.0, screen_from, 4.0)]);
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 20.0), false);
        let me = body(0, 0, Vec3::ZERO, false);
        let view = view_of(vec![me.clone(), enemy.clone()]);
        let mut look = Sight::default();
        look.update(&me, Some(1), &view, &world, &SmokeTuning::default(), 1_000);
        let aim = look.aim(1, Some(&enemy), enemy.chest(), enemy.chest());
        assert!(aim.sees_body() && aim.point().y < screen_from, "{aim:?}");
        // The angle from the aim's line up to the screen's edge, at the wall.
        let eye = me.eye();
        let gap = |point: Vec3, edge: f32| {
            let to = point - eye;
            let at_wall = eye.y + to.y * (19.0 - eye.z) / to.z;
            ((edge - at_wall) / (19.0 - eye.z)).atan().abs()
        };
        let margin = gap(aim.point(), screen_from) + 0.01;
        assert_eq!(look.reachable_part(&me, &enemy, 0.0), Some((Part::Thighs, aim.point())), "no margin: the aim's part");
        let (part, point) = look.reachable_part(&me, &enemy, margin).expect("a lower part clears the margin");
        assert!(point.y < aim.point().y && gap(point, screen_from) > margin, "{part:?} at {point:?}");
        // A held part is the aim while he shows.
        look.hold_part(1, part);
        assert_eq!(look.aim(1, Some(&enemy), enemy.chest(), enemy.chest()), Aim::Shows(point));
        look.release_part();
        assert_eq!(look.aim(1, Some(&enemy), enemy.chest(), enemy.chest()), aim);
        // Only the head shows over a wall, its line within the margin of the wall's top: no part.
        let wall_top = 1.45;
        let world = world_of(&[wall(19.0, -3.0, 3.0, 0.0, wall_top)]);
        let mut look = Sight::default();
        look.update(&me, Some(1), &view, &world, &SmokeTuning::default(), 1_000);
        let aim = look.aim(1, Some(&enemy), enemy.chest(), enemy.chest());
        assert!(aim.sees_body() && aim.point().y > wall_top, "{aim:?}");
        assert_eq!(look.reachable_part(&me, &enemy, 0.0).map(|(part, _)| part), Some(Part::Head));
        assert_eq!(look.reachable_part(&me, &enemy, gap(aim.point(), wall_top) + 0.01), None);
    }

    #[test]
    fn the_view_off_the_part_into_a_wall_holds_the_shot() {
        // The head shows over a wall; the view, on the chest behind it, is
        // not clear: no shot until it is on the head.
        let world = world_of(&[wall(19.0, -3.0, 3.0, 0.0, 1.45)]);
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 20.0), false);
        let mut me = body(0, 0, Vec3::ZERO, false);
        let view = view_of(vec![me.clone(), enemy.clone()]);
        let mut look = Sight::default();
        facing(&mut me, enemy.chest());
        look.update(&me, Some(1), &view, &world, &SmokeTuning::default(), 1_000);
        let aim = look.aim(1, Some(&enemy), enemy.chest(), enemy.chest());
        assert!(aim.may_fire() && (aim.point().y - Part::Head.height(false)).abs() < 1e-3);
        assert!(!look.clear_shot(&me, &aim, (0.0, 0.0)));
        facing(&mut me, aim.point());
        assert!(look.clear_shot(&me, &aim, (0.0, 0.0)));
        // On the head, but turning a degree low this tick: into the wall.
        assert!(!look.clear_shot(&me, &aim, (0.0, -1f32.to_radians())));
        // Out of sight altogether: no shot, the view stays where he was
        // last seen, for a while after the target is gone too.
        let hidden = world_of(&[wall(19.0, -3.0, 3.0, 0.0, 3.0)]);
        look.update(&me, Some(1), &view, &hidden, &SmokeTuning::default(), 1_200);
        let aim = look.aim(1, Some(&enemy), enemy.chest(), enemy.chest());
        assert!(!aim.may_fire() && (aim.point().y - Part::Head.height(false)).abs() < 1e-3);
        assert!(!look.clear_shot(&me, &aim, (0.0, 0.0)));
        look.update(&me, None, &view, &hidden, &SmokeTuning::default(), 1_300);
        assert!(look.pre_aim(1_300).is_some());
        assert!(look.pre_aim(1_000 + PRE_AIM_MS + 1).is_none());
    }

    #[test]
    fn a_target_about_to_step_behind_cover_is_not_shot() {
        // He shows at the wall's end, running behind it at 5 m/s: in 0.2 s
        // he is hidden, so the shot is held.
        let world = world_of(&[wall(15.0, -6.0, 0.4, 0.0, 3.0)]);
        let eye = body(0, 0, Vec3::ZERO, false).eye();
        let mut enemy = body(1, 1, Vec3::new(1.2, 0.0, 20.0), false);
        assert_eq!(aim_part(eye, &enemy, &world.sight), Some(Part::Chest));
        let view = view_of(vec![body(0, 0, Vec3::ZERO, false), enemy.clone()]);
        let mut look = Sight::default();
        look.update(&view.places[0], Some(1), &view, &world, &SmokeTuning::default(), 100);
        assert!(look.aim(1, Some(&enemy), enemy.chest(), enemy.chest()).may_fire());
        enemy.velocity = [-5.0, 0.0];
        let view = view_of(vec![body(0, 0, Vec3::ZERO, false), enemy.clone()]);
        let mut look = Sight::default();
        look.update(&view.places[0], Some(1), &view, &world, &SmokeTuning::default(), 100);
        let aim = look.aim(1, Some(&enemy), enemy.chest(), enemy.chest());
        assert!(!aim.may_fire(), "{aim:?}");
    }

    #[test]
    fn an_enemy_in_the_open_costs_one_ray_to_see_and_two_to_fire() {
        let sight = RayTree::from_corners([]);
        let eye = body(0, 0, Vec3::ZERO, false).eye();
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 20.0), false);
        let before = rays_cast();
        assert!(any_part_visible(eye, &enemy, &sight, || true));
        assert_eq!(rays_cast() - before, 1);
        // Hidden: every part of the sight's order, once.
        let hidden = world_of(&[wall(18.0, -3.0, 3.0, 0.0, 3.0)]);
        let before = rays_cast();
        assert!(!any_part_visible(eye, &enemy, &hidden.sight, || true));
        assert_eq!(rays_cast() - before, Part::SIGHT_ORDER.len() as u64);
        // Within the budget only.
        let mut left = 2;
        let before = rays_cast();
        assert!(!any_part_visible(eye, &enemy, &hidden.sight, || {
            left -= 1;
            left >= 0
        }));
        assert_eq!(rays_cast() - before, 2);
        // The aim: the parts once per look; the view's two lines only at a
        // tick it would fire.
        let me = body(0, 0, Vec3::ZERO, false);
        let view = view_of(vec![me.clone(), enemy.clone()]);
        let open = world_of(&[]);
        let mut look = Sight::default();
        let before = rays_cast();
        for k in 0..4 {
            look.update(&me, Some(1), &view, &open, &SmokeTuning::default(), 1_000 + k * 50);
        }
        // Looks at 1000 and 1100.
        assert_eq!(rays_cast() - before, 2);
        let aim = look.aim(1, Some(&enemy), enemy.chest(), enemy.chest());
        let before = rays_cast();
        assert!(look.clear_shot(&me, &aim, (0.0, 0.0)));
        assert_eq!(rays_cast() - before, 2);
    }

    /// The cost on the real maps, only with `SRP_MAPDATA_DIR=<mapdata-dump
    /// files>`: the sight test between floors 5-80 m apart, and the aim's
    /// look, per call and per ray.
    ///
    /// ```text
    /// SRP_MAPDATA_DIR=<dir> cargo test -p match-server --release real_sight_cost -- --ignored --nocapture
    /// ```
    #[test]
    #[ignore = "a measurement; needs SRP_MAPDATA_DIR"]
    fn real_sight_cost() {
        let Some(dir) = crate::v026g::bots::tests::real_maps::dir() else {
            eprintln!("skipping: SRP_MAPDATA_DIR is not set");
            return;
        };
        for level in 1..=8 {
            let project = format!("level_{level:02}/day_4");
            let map =
                mapdata::MapData::read(&dir.join(mapdata::format::file_name(&project))).unwrap();
            let world = World::build(map, mapdata::CELL, mapdata::Body::default());
            let grid = &world.grid;
            let mut rng = Rng::new(level);
            let mut pairs = Vec::new();
            while pairs.len() < 20_000 {
                let a = grid.position(rng.below(grid.len()) as mapdata::NodeId);
                let b = grid.position(rng.below(grid.len()) as mapdata::NodeId);
                let d = a.distance_xz(b);
                if (5.0..=80.0).contains(&d) {
                    pairs.push((a, b, rng.unit() < 0.3));
                }
            }
            let (rays, started) = (rays_cast(), std::time::Instant::now());
            let seen = pairs
                .iter()
                .filter(|(a, b, crouched)| {
                    let eye = body(0, 0, *a, false).eye();
                    any_part_visible(eye, &body(1, 1, *b, *crouched), &world.sight, || true)
                })
                .count();
            let took = started.elapsed().as_secs_f64();
            let sight_rays = rays_cast() - rays;
            let (rays, started) = (rays_cast(), std::time::Instant::now());
            let aimed = pairs
                .iter()
                .filter(|(a, b, crouched)| {
                    let eye = body(0, 0, *a, false).eye();
                    aim_part(eye, &body(1, 1, *b, *crouched), &world.sight).is_some()
                })
                .count();
            let aim_took = started.elapsed().as_secs_f64();
            let aim_rays = rays_cast() - rays;
            // The aim also tries the pelvis.
            assert!(aimed >= seen, "{aimed} {seen}");
            eprintln!(
                "{project}: {} bullet triangles; {:.1} % of pairs show a part; sight {:.1} rays \
                 and {:.1} us a pair ({:.2} us a ray); aim's look {:.1} rays and {:.1} us a pair",
                world.sight.triangle_count(),
                100.0 * seen as f64 / pairs.len() as f64,
                sight_rays as f64 / pairs.len() as f64,
                took * 1e6 / pairs.len() as f64,
                took * 1e6 / sight_rays as f64,
                aim_rays as f64 / pairs.len() as f64,
                aim_took * 1e6 / pairs.len() as f64,
            );
        }
    }

    /// Where the enemy of a [`fight`] is at a poll.
    #[derive(Clone, Copy)]
    struct Enemy {
        feet: Vec3,
        alive: bool,
        spawned: u32,
    }

    fn at(feet: Vec3) -> Enemy {
        Enemy {
            feet,
            alive: true,
            spawned: 0,
        }
    }

    /// What a [`fight`] came to, by tick.
    struct Fought {
        /// (tick time, the clock it was read on, the reflex's target, the
        /// target seen).
        ticks: Vec<(u32, u32, Option<Place>, bool)>,
        /// The ticks a target's sight ended on (not his death).
        lapses: Vec<u32>,
    }

    impl Fought {
        /// The first tick, from `from` on, with no target.
        fn lost_at(&self, from: u32) -> Option<(u32, u32)> {
            self.ticks
                .iter()
                .find(|(now, _, target, _)| *now >= from && target.is_none())
                .map(|(now, clock, _, _)| (*now, *clock))
        }
    }

    /// A bot at the origin (turned to `yaw_at`) against one enemy (`enemy_at`,
    /// by the information clock) over `world`, polled every 50 ms from 1 s
    /// to `until`: a think every `gap` ms senses him, the ticks run `lead`
    /// ms ahead of the clock as the encoder's do, each with its look.
    /// `stall` = (clock, ms): the poll after `clock` comes `ms` later and
    /// its ticks all at once, on one view.
    fn fight(
        world: &Arc<World>,
        gap: u32,
        lead: u32,
        until: u32,
        stall: Option<(u32, u32)>,
        enemy_at: &dyn Fn(u32) -> Enemy,
        yaw_at: &dyn Fn(u32) -> f32,
    ) -> Fought {
        use crate::v026g::bots::sense::{RayBudget, sense};
        use crate::v026g::bots::tuning::CheatTuning;
        let aim = AimTuning::default();
        let senses = SenseTuning::default();
        let mut memory = Memory::default();
        memory.set_sight_window(crate::v026g::bots::know::SightWindow::refreshed());
        let mut reflex = Reflex::default();
        let mut rng = Rng::new(5);
        let mut fought = Fought {
            ticks: Vec::new(),
            lapses: Vec::new(),
        };
        let (mut clock, mut next_think, mut last_tick) = (1_000, 1_000, 1_000 + lead - 50);
        while clock < until {
            let e = enemy_at(clock);
            let mut me = body(0, 0, Vec3::ZERO, false);
            me.yaw = yaw_at(clock);
                let mut foe = body(1, 1, e.feet, false);
            (foe.alive, foe.spawned) = (e.alive, e.spawned);
            let mut view = view_of(vec![me.clone(), foe]);
            view.clock = clock;
            if clock >= next_think {
                next_think = clock + gap;
                let percepts = sense(
                    &me,
                    &view,
                    &world.sight,
                    &senses,
                    &CheatTuning::default(),
                    clock,
                    &[1],
                    &mut RayBudget::new(400),
                    &mut rng,
                );
                memory.update(&percepts, clock, |_| 300, 3_000, 20_000);
                reflex.think(&me, &memory, clock, &aim, 1.0, &mut rng);
            }
            while last_tick < clock + lead {
                last_tick += 50;
                let now = last_tick;
                reflex.look(&me, &view, world, &mut memory, &senses, now);
                reflex.tick(&me, &view, &memory, now, true, &aim, 1.0, &mut rng);
                if reflex.take_lapse().is_some() {
                    fought.lapses.push(now);
                }
                let target = reflex.target();
                let seen = target.is_some_and(|t| memory.seen(t, now, clock).is_some());
                fought.ticks.push((now, clock, target, seen));
            }
            clock += match stall {
                Some((at, ms)) if clock == at => ms,
                _ => 50,
            };
        }
        fought
    }

    /// 8.13: a target in plain view is never lost to the think cadence,
    /// whatever the think gap (200-400 ms) and the input's lead (50-100 ms):
    /// before, 19 times a bot-minute.
    #[test]
    fn a_target_in_the_open_is_never_lost_between_thinks() {
        let world = world_of(&[]);
        for lead in [50, 100] {
            for gap in [200, 250, 300, 350, 400] {
                let f = fight(
                    &world,
                    gap,
                    lead,
                    8_000,
                    None,
                    &|_| at(Vec3::new(0.0, 0.0, 20.0)),
                    &|_| 0.0,
                );
                let taken = f.ticks.iter().position(|t| t.2.is_some()).expect("taken");
                // First sight is as before: sensed at the first think (1 s),
                // taken at the first tick after his noticing delay (300 ms)
                // on the tick clock, whatever the lead.
                assert_eq!(f.ticks[taken].0, 1_300, "gap {gap}, lead {lead}");
                assert!(
                    f.ticks[taken..].iter().all(|t| t.2 == Some(1) && t.3),
                    "gap {gap}, lead {lead}: lost {:?}",
                    f.lost_at(f.ticks[taken].0)
                );
                assert!(f.lapses.is_empty());
            }
        }
    }

    /// A target that steps behind a wall is lost [`SIGHT_GRACE_MS`] after the
    /// look that failed, on the information clock: not before, and not later
    /// than the next tick.
    #[test]
    fn a_target_behind_a_wall_is_lost_after_the_grace() {
        use crate::v026g::bots::know::SIGHT_GRACE_MS;
        let world = world_of(&[wall(10.0, 1.0, 8.0, 0.0, 3.0)]);
        let hide = 3_000;
        let f = fight(
            &world,
            300,
            100,
            6_000,
            None,
            &|clock| {
                at(Vec3::new(if clock < hide { 0.0 } else { 4.0 }, 0.0, 20.0))
            },
            &|_| 0.0,
        );
        let (now, clock) = f.lost_at(hide).expect("lost");
        // The failed look is the first one after he hid, a look every 100 ms
        // (every other tick): the clock it was read on is within 100 ms.
        assert!(clock > hide + SIGHT_GRACE_MS, "lost at {clock}");
        assert!(clock <= hide + 100 + SIGHT_GRACE_MS + 50, "lost at {clock} (tick {now})");
        assert_eq!(f.lapses, vec![now]);
        // Until then he was seen at every tick.
        assert!(f.ticks.iter().take_while(|t| t.0 < now).skip(30).all(|t| t.3));
    }

    /// A target reckoned behind a wall for a moment (a late input, then the
    /// snap back) stays seen while the moment is inside the grace, and is
    /// lost when it is longer: the numbers behind the ping bands.
    #[test]
    fn a_snap_inside_the_grace_keeps_the_target_and_a_longer_one_loses_it() {
        let world = world_of(&[wall(10.0, 1.0, 8.0, 0.0, 3.0)]);
        let overshoot = |ms: u32| {
            fight(
                &world,
                300,
                100,
                6_000,
                None,
                &|clock| {
                    let behind = (3_000..3_000 + ms).contains(&clock);
                    at(Vec3::new(if behind { 4.0 } else { 0.0 }, 0.0, 20.0))
                },
                &|_| 0.0,
            )
        };
        // An overshoot of up to 200 ms: a look finds him back in the grace.
        for ms in [50, 100, 150, 200] {
            let f = overshoot(ms);
            assert_eq!(f.lost_at(3_000), None, "{ms} ms");
        }
        // 300 ms of false-blocked picture: lost. Here the picture is moved by
        // hand; what a late input does to it, and the discard of one past the
        // relay's reach, is `a_players_late_stop_input_...` (a lateness of 300
        // ms is a ping of about 670: the live server shows no such snap).
        let f = overshoot(300);
        assert!(f.lost_at(3_000).is_some());
        assert_eq!(f.lapses.len(), 1);
    }

    /// A bot that turns its back on its target loses him after the grace,
    /// not at once; a glance away shorter than that does not.
    #[test]
    fn a_target_out_of_the_view_is_lost_after_the_grace() {
        let world = world_of(&[]);
        let turned = |ms: u32| {
            fight(
                &world,
                300,
                100,
                6_000,
                None,
                &|_| at(Vec3::new(0.0, 0.0, 20.0)),
                &|clock| {
                    if (3_000..3_000 + ms).contains(&clock) {
                        std::f32::consts::PI
                    } else {
                        0.0
                    }
                },
            )
        };
        assert_eq!(turned(100).lost_at(3_000), None);
        let f = turned(1_000);
        let (_, clock) = f.lost_at(3_000).expect("lost");
        let grace = crate::v026g::bots::know::SIGHT_GRACE_MS;
        assert!(clock > 3_000 + grace && clock <= 3_000 + grace + 50, "{clock}");
    }

    /// A dead target is lost at once, no grace; after he spawns again he
    /// is a new sight, noticed anew, not the old one carried over.
    #[test]
    fn a_dead_target_ends_the_sight_and_a_respawn_does_not_carry_it_over() {
        let world = world_of(&[]);
        let f = fight(
            &world,
            300,
            100,
            7_000,
            None,
            &|clock| Enemy {
                feet: Vec3::new(0.0, 0.0, 20.0),
                alive: !(3_000..3_100).contains(&clock),
                // Back at 3.1 s, a new life.
                spawned: if clock >= 3_100 { 3_100 } else { 0 },
            },
            &|_| 0.0,
        );
        let (now, clock) = f.lost_at(3_000).expect("lost");
        assert!(clock <= 3_000 + 50, "at once, not after the grace: {clock}");
        assert_eq!(now, clock + 100);
        // The new life is taken again only after the next think senses
        // him and his noticing delay is out: a few hundred ms.
        let back = f.ticks.iter().find(|t| t.0 > now && t.2.is_some()).expect("taken again");
        assert!(back.0 >= 3_100 + 300, "noticed anew: {}", back.0);
    }

    /// A rare stall of the server (1 s between polls): a clear target is
    /// not dropped by it, and one that hid during it is not kept past the
    /// bound for untested time.
    #[test]
    fn a_second_long_stall_neither_drops_a_clear_target_nor_keeps_a_hidden_one() {
        let world = world_of(&[wall(10.0, 1.0, 8.0, 0.0, 3.0)]);
        let clear = fight(
            &world,
            300,
            100,
            7_000,
            Some((3_000, 1_000)),
            &|_| at(Vec3::new(0.0, 0.0, 20.0)),
            &|_| 0.0,
        );
        let taken = clear.ticks.iter().position(|t| t.2.is_some()).expect("taken");
        assert!(clear.ticks[taken..].iter().all(|t| t.2 == Some(1) && t.3));
        assert!(clear.lapses.is_empty());
        // He steps behind the wall in the stall: the first look after it
        // finds him gone, and the sight (450 ms untested at the most) is over
        // with that tick.
        let hidden = fight(
            &world,
            300,
            100,
            7_000,
            Some((3_000, 1_000)),
            &|clock| at(Vec3::new(if clock > 3_000 { 4.0 } else { 0.0 }, 0.0, 20.0)),
            &|_| 0.0,
        );
        let (_, clock) = hidden.lost_at(3_000).expect("lost");
        assert_eq!(clock, 4_000, "at the first tick after the stall");
    }

    /// A player walking at +z along x = 4 from `z = 6` at 1.05 s, who lets go
    /// of the key at the tick `stop`: the real [`Tracker`] is given his
    /// inputs `late` ms after their ticks and reckons him on as the bots'
    /// view does. Returns his place at the information clock, and the
    /// tracker's place count's feet where the stop puts him at rest.
    fn walker_through_the_tracker(
        world: &Arc<World>,
        stop: u32,
        late: u32,
    ) -> impl Fn(u32) -> Enemy {
        use crate::v026g::bots::body::Fix;
        use crate::v026g::bots::kin::Kinematics;
        use crate::v026g::bots::view::{Clock, Tracker};
        let kin = Kinematics::default();
        let mut tracker = Tracker::new(crate::v026g::bots::objective::Mode::Batteries, &[0, 1], &[true, false], vec![]);
        tracker.entered(1, true);
        let start = Fix { fall: None, controller: None, gates: None, jump: None, carrying: None,
            time: 1_000,
            alive: true,
            inserted: 10,
            feet: Some(Vec3::new(4.0, 0.0, 6.0)),
            yaw: 0.0,
            pitch: 0.0,
            keys: 0,
            speed: Some(0.0),
        };
        tracker.fixed(1, start, None, &kin, Some(world));
        // (arrival, tick, keys): a client sends an input at every tick; he
        // walks from 1.05 s and lets go of the key at `stop`.
        let mut sent: Vec<(u32, u32, u32)> = (1_050..stop)
            .step_by(50)
            .map(|tick| (tick + late, tick, key::FORWARD))
            .collect();
        sent.push((stop + late, stop, 0));
        let inputs = std::cell::RefCell::new(sent);
        let tracker = std::cell::RefCell::new(tracker);
        let world = world.clone();
        move |clock| {
            let mut tracker = tracker.borrow_mut();
            let mut inputs = inputs.borrow_mut();
            while let Some(&(arrival, tick, keys)) = inputs.first() {
                if arrival > clock {
                    break;
                }
                inputs.remove(0);
                tracker.input(1, tick, keys, (0.0, 0.0), 0.0, &kin, Some(&world));
            }
            let clock = Clock {
                clock,
                time_left_s: 600.0,
                total_s: 900.0,
                playing: true,
            };
            let view = tracker.view(&clock, &kin, Some(&world));
            let body = view.place(1).unwrap();
            Enemy {
                feet: body.feet,
                alive: body.alive,
                spawned: body.spawned,
            }
        }
    }

    /// Where a walker who stops at the tick 4 s rests, with his input on
    /// time: the z of his rearmost aim point.
    fn rest_z(stop: u32) -> f32 {
        let world = world_of(&[]);
        let at = walker_through_the_tracker(&world, stop, 0);
        let feet = at(8_000).feet;
        // The parts trail his feet (the idle stance's hit shapes lie behind the feet, the right shin farthest): where
        // he rests for sight is the rearmost of the points a bot at the origin looks for.
        let rest = BodyAt::of(&body(1, 1, feet, false));
        let eye = body(0, 0, Vec3::ZERO, false).eye();
        Part::AIM_ORDER.iter().map(|p| p.point_at(rest, eye).z).fold(f32::INFINITY, f32::min)
    }

    /// A player stops at the edge of cover, his stop input `late` ms late
    /// (the real [`Tracker`] reckons him on past the edge until it comes),
    /// at two phases of the 100 ms looks: the target stays seen through
    /// 300 ms (the false-blocked run is `late` less 100 ms, and three failed
    /// looks are needed to lose a sight past the 250 ms grace), is lost at
    /// 400 by phase, and at 1000 always. The relay discards an input later
    /// than its reach, 425 ms less the largest round trip of the other
    /// players: the longer rows are what the live server never shows
    /// (`tests/sight.rs` takes the intake).
    #[test]
    fn a_players_late_stop_input_keeps_the_target_to_300_ms_and_loses_him_by_400() {
        let lost = |stop: u32, late: u32| {
            let rest = rest_z(stop);
            // The wall's face is where he rests: any run-on is behind it.
            let world = world_of(&[wall(rest + 0.001, 3.0, 8.0, 0.0, 3.0)]);
            let enemy = walker_through_the_tracker(&world, stop, late);
            let f = fight(&world, 300, 100, 9_000, None, &enemy, &|_| 0.0);
            // He was taken long before the stop, and at rest is seen.
            let taken = f.ticks.iter().position(|t| t.2.is_some()).expect("taken");
            assert!(f.ticks[taken].0 < stop, "taken at {}", f.ticks[taken].0);
            f.lost_at(stop - 100)
        };
        for late in [0, 50, 100, 150, 200, 250, 300] {
            for stop in [4_000, 4_050] {
                assert_eq!(lost(stop, late), None, "late {late}, stop {stop}");
            }
        }
        assert!(lost(4_000, 450).is_some() || lost(4_050, 450).is_some());
        assert!(lost(4_000, 1_000).is_some() && lost(4_050, 1_000).is_some());
    }

    #[test]
    fn point_blank_colliding_drift_in_smoke_aims_along_fix_vector_and_clears_shot() {
        use crate::v026g::bots::smoke::{Clouds, Forming, MatchMs, SmokeGrenade, SmokeThrow};
        use crate::v026g::bots::tuning::SmokeTuning;
        use crate::v026g::bots::view::Mode;

        let smoke_tuning = SmokeTuning::default();
        let c = SmokeThrow {
            by: 0,
            team: 0,
            press: MatchMs(1_000),
            keys: 0,
            release: None,
            grenade: SmokeGrenade::RDG_M,
        }
        .cloud_at(Vec3::ZERO, |_| None);
        let full = c.pours.0 + Forming::of(&smoke_tuning).ms(&c.shape) + 200;
        let clouds = Clouds::new(vec![c]);

        let me = PlaceView {
            feet: Vec3::new(0.0, 0.0, 2.2),
            yaw: 0.0,
            fix_feet: Some(Vec3::new(0.0, 0.0, 0.0)),
            colliding_with_player: true,
            seen_at: full - 400,
            velocity: [0.0, 3.0],
            ..body(0, 0, Vec3::new(0.0, 0.0, 2.2), false)
        };
        let enemy = PlaceView {
            feet: Vec3::new(0.0, 0.0, -1.6),
            fix_feet: Some(Vec3::new(0.0, 0.0, 0.78)),
            colliding_with_player: true,
            seen_at: full - 400,
            velocity: [0.0, -3.0],
            ..body(1, 1, Vec3::new(0.0, 0.0, -1.6), false)
        };
        let view = MatchView {
            clock: full,
            mode: Mode::Batteries,
            time_left_s: 600.0,
            total_s: 600.0,
            points: [0, 0],
            places: vec![me.clone(), enemy.clone()],
            batteries: Vec::new(),
            marks: Vec::new(),
            containers: Vec::new(),
            sounds: Vec::new(),
            deaths: Vec::new(),
            world_time: full,
            can_respawn: [true, true],
            next_battery: None,
            grenades: Vec::new(),
            smoke: clouds,
        };

        // Open world in smoke: Sight::update recovers the target via fix_feet and aims forward (+z).
        let open = world_of(&[]);
        let mut sight = Sight::default();
        sight.update(&me, Some(1), &view, &open, &smoke_tuning, full);
        let aim = sight.aim(1, Some(&enemy), enemy.chest(), enemy.chest());
        match aim {
            Aim::Shows(pt) => {
                assert!(pt.z > me.eye().z, "must aim forward along fix vector, not drifted -z: {pt:?}");
            }
            other => panic!("expected Aim::Shows for colliding point-blank enemy in smoke, got {other:?}"),
        }
        assert!(sight.clear_shot(&me, &aim, (0.0, 0.0)));
        assert_eq!(sight.blocked(&me, &aim, (0.0, 0.0)), None);

        // Solid wall at z = 0.4 between authoritative fix_feet: Sight hides the target (no wallhack).
        let walled = world_of(&[wall(0.4, -4.0, 4.0, 0.0, 3.0)]);
        let mut sight_w = Sight::default();
        sight_w.update(&me, Some(1), &view, &walled, &smoke_tuning, full);
        let aim_w = sight_w.aim(1, Some(&enemy), enemy.chest(), enemy.chest());
        assert!(!aim_w.may_fire(), "wall between fix_feet must block aimpoint: {aim_w:?}");
        assert!(!sight_w.clear_shot(&me, &aim_w, (0.0, 0.0)));
    }
}
