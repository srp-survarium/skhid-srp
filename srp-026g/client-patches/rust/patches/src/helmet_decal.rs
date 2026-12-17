//! Patch 411: the lobby's decal editor works on a helmet (docs/notes/helmet-decals.md,
//! client_patch.md 3.152).
//!
//! The stock editor knows two surfaces: start_decal_edit (0x2636B0) bakes on the shown kit's
//! trousers when the edited item is them, else on its vest (0x263757..0x26379B, the character's
//! +D52Eh), start_item_upgrade (0x265DE0) looks at the legs or the chest (0.8 or 1.3 m,
//! 0x265E12..0x265E59), and pick_decal_place (0x264960) picks on the base character's collision
//! model, which ends at the shoulders (its top 1.55 m in the decal pose): a helmet's decal went to
//! the vest's surface and no place on the head could be picked. Here one function, [`surface`],
//! says the piece for all three: the helmet, the trousers, else the vest; the camera looks at its
//! height and, for a helmet, the pick is a ray against the head ([`HEAD`]). A place there
//! projects along the normal reversed, 0.75 m each way, onto the first surface it meets, the
//! helmet's shell (client_patch.md 3.44's bake), so the sphere need only be about the helmet.
//! Only the lobby: a match bakes a helmet's `data/decals` as any piece's (0x204E4A..0x204F23).

#![forbid(unsafe_code)]

use ragdoll::math::{Vec3, sqrt};

use crate::vostok::decal_edit::{CameraChoice, Piece, PlacePick, Ray, SurfaceChoice};
use crate::vostok::{Context, Flow, HelmetDecalOnCameraExit, HelmetDecalOnPickExit, HelmetDecalOnSurfaceExit};

/// The piece whose surface the editor bakes an item's decal on, which its camera looks at and
/// its pick picks: the piece of the shown kit the item is, else the vest (the stock's choice for
/// every other item; a weapon's decals are patch 47's).
pub fn surface(worn: Option<Piece>) -> Piece {
    worn.unwrap_or(Piece::Vest)
}

/// The camera's look-at height for a piece (m): the stock's chest and legs, the head's centre.
pub fn look_height(piece: Piece) -> f32 {
    match piece {
        Piece::Vest => 1.3,
        Piece::Trousers => 0.8,
        Piece::Helmet => HEAD.center.y,
    }
}

/// A ball, in the character's place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ball {
    pub center: Vec3,
    pub radius: f32,
}

/// The head in the decal pose (the bind pose), the character at the origin: the helmets' render
/// boxes (`export_properties`) are within x -0.15..0.16, y 1.39..1.88, z -0.21..0.19, most
/// 1.53..1.85 high and 0.13 to a side; their centres on the axis.
pub const HEAD: Ball = Ball { center: Vec3::new(0.0, 1.69, 0.0), radius: 0.19 };

/// The stock's ray's length (m, 0x264983's 20.0 at 0xA2D7E4).
const REACH: f32 = 20.0;

impl Ball {
    /// Where `ray` first meets it within `reach` m, and its outward normal there. None when the
    /// ray passes it, or starts inside it.
    pub fn hit(&self, ray: Ray, reach: f32) -> Option<(Vec3, Vec3)> {
        let to = ray.origin - self.center;
        let along = to.dot(ray.direction);
        let outside = to.length_squared() - self.radius * self.radius;
        let square = along * along - outside;
        if outside <= 0.0 || along >= 0.0 || square < 0.0 {
            return None;
        }
        let distance = -along - sqrt(square);
        (distance <= reach).then(|| {
            let point = ray.origin + ray.direction * distance;
            (point, (point - self.center) * (1.0 / self.radius))
        })
    }
}

/// start_decal_edit's surface.
pub fn on_surface(ctx: &mut Context<'_>) -> Flow<HelmetDecalOnSurfaceExit> {
    let Some(choice) = SurfaceChoice::at(ctx) else { return Flow::Continue };
    let piece = surface(choice.worn);
    choice.choose(piece);
    Flow::Exit(HelmetDecalOnSurfaceExit::Chosen)
}

/// An upgrade window's camera.
pub fn on_camera(ctx: &mut Context<'_>) -> Flow<HelmetDecalOnCameraExit> {
    let Some(choice) = CameraChoice::at(ctx) else { return Flow::Continue };
    let height = look_height(surface(choice.worn));
    choice.look_at(height);
    Flow::Exit(HelmetDecalOnCameraExit::Chosen)
}

/// The place's pick: for a helmet, on the head.
pub fn on_pick(ctx: &mut Context<'_>) -> Flow<HelmetDecalOnPickExit> {
    let Some(pick) = PlacePick::at(ctx) else { return Flow::Continue };
    if surface(pick.worn) != Piece::Helmet {
        return Flow::Continue;
    }
    let head = Ball { center: pick.at + HEAD.center, ..HEAD };
    match head.hit(pick.ray, REACH) {
        Some((point, normal)) => {
            pick.hit(point, normal);
            Flow::Exit(HelmetDecalOnPickExit::Hit)
        }
        None => Flow::Exit(HelmetDecalOnPickExit::Miss),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-4
    }

    #[test]
    fn the_piece_is_the_shown_kits_else_the_vest() {
        assert_eq!(surface(Some(Piece::Helmet)), Piece::Helmet);
        assert_eq!(surface(Some(Piece::Trousers)), Piece::Trousers);
        assert_eq!(surface(Some(Piece::Vest)), Piece::Vest);
        assert_eq!(surface(None), Piece::Vest);
        assert_eq!(look_height(Piece::Vest), 1.3);
        assert_eq!(look_height(Piece::Trousers), 0.8);
        assert_eq!(look_height(Piece::Helmet), 1.69);
    }

    #[test]
    fn a_ray_at_the_head_meets_its_near_side_facing_the_eye() {
        // the editor's camera 1.5 m in front at the head's height, looking at it
        let ray = Ray { origin: Vec3::new(0.0, 1.69, 1.5), direction: Vec3::new(0.0, 0.0, -1.0) };
        let (point, normal) = HEAD.hit(ray, REACH).expect("a hit");
        assert!(close(point, Vec3::new(0.0, 1.69, 0.19)));
        assert!(close(normal, Vec3::Z));
        // from above and to the side: on the ball, its normal outward, nearer than the centre
        let from = Vec3::new(0.8, 2.4, 1.0);
        let direction = (Vec3::new(0.05, 1.75, 0.0) - from).direction().expect("a direction");
        let (point, normal) = HEAD.hit(Ray { origin: from, direction }, REACH).expect("a hit");
        assert!(((point - HEAD.center).length() - HEAD.radius).abs() < 1e-4);
        assert!(close(normal, (point - HEAD.center) * (1.0 / HEAD.radius)));
        assert!(normal.dot(direction) < 0.0);
        assert!((point - from).length() < (HEAD.center - from).length());
    }

    #[test]
    fn a_ray_past_behind_or_out_of_reach_misses() {
        let past = Ray { origin: Vec3::new(0.0, 1.69, 1.5), direction: Vec3::new(0.0, 0.6, -0.8) };
        assert_eq!(HEAD.hit(past, REACH), None);
        let away = Ray { origin: Vec3::new(0.0, 1.69, 1.5), direction: Vec3::Z };
        assert_eq!(HEAD.hit(away, REACH), None);
        let far = Ray { origin: Vec3::new(0.0, 1.69, 30.0), direction: Vec3::new(0.0, 0.0, -1.0) };
        assert_eq!(HEAD.hit(far, REACH), None);
        let inside = Ray { origin: HEAD.center, direction: Vec3::Z };
        assert_eq!(HEAD.hit(inside, REACH), None);
        let nan = Ray { origin: Vec3::new(0.0, 1.69, 1.5), direction: Vec3::new(f32::NAN, 0.0, -1.0) };
        assert_eq!(HEAD.hit(nan, REACH), None);
    }

    #[test]
    fn the_head_moves_with_the_character() {
        let head = Ball { center: Vec3::new(1.0, 0.0, 0.5) + HEAD.center, ..HEAD };
        let ray = Ray { origin: Vec3::new(1.0, 1.69, 2.0), direction: Vec3::new(0.0, 0.0, -1.0) };
        let (point, _) = head.hit(ray, REACH).expect("a hit");
        assert!(close(point, Vec3::new(1.0, 1.69, 0.69)));
    }
}
