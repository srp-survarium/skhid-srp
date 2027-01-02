//! Patch 473: a body's walk step, by `crates/physics` in place of the game's bullet_character_controller
//! (docs/PLAN-RUST-ENGINE.md, part 1c): updateAction 0x7B730 whole. The same results but for the plan's Differences:
//! check_walk_step_026g.py runs both.

#![forbid(unsafe_code)]

use core::cell::Cell;

use engine_math::Vec3;
use physics::cast::{Cast, Sweep as Moved};
use physics::controller::{
    Footing, Frame, GroundContacts, Hit, Landed, Settings, SmallRound, Surface, Sweep, World,
};
use physics::motion::{IDENTITY, child_hit_rotation, through_quaternion};
use physics::pair_detector::{self, Transform};
use physics::ray::RayFlags;

use crate::convex_cast;
use crate::ray_cast;
use crate::vostok::contact::{self, Touch};
use crate::vostok::controller::SteppedController;
use crate::vostok::convex_cast::TakesSweep;
use crate::vostok::ray_cast::TakesRay;
use crate::vostok::shapes::{Candidate, Met, QueriedObject, QueriedWorld, Shape, Spot};

/// The physics world asks a controller for its step of `dt` seconds.
pub fn on_step(controller: &mut SteppedController<'_>, world: &mut QueriedWorld<'_>, dt: f32) {
    let before = controller.body();
    let mut body = before;
    let settings = controller.settings();
    let around = Around { world, body: controller, settings, underfoot: Cell::new(Underfoot::Unasked) };
    let notes = body.step_as(&around, dt, &settings, controller.sprints());
    match around.underfoot.get() {
        Underfoot::Unasked => {}
        Underfoot::Nothing => contact::keep(controller, None),
        Underfoot::Ground { met, at } => {
            let touch = met.material().map(|material| Touch { material, at: [at.x, at.y, -at.z] });
            contact::keep(controller, touch);
        }
    }
    let told = notes.landing.filter(|landing| {
        controller.landings_over().is_some_and(|least| landing.is_told(&settings, least))
    });
    controller.finish(&before, &body, &notes, told);
}

/// The world as a walking body meets it: everything in it but the body's own object, under the game's settings of a walk
/// as the step finds them.
struct Around<'a, 't> {
    world: &'a QueriedWorld<'t>,
    body: &'a SteppedController<'t>,
    settings: Settings,
    underfoot: Cell<Underfoot<'t>>,
}

/// What a step's last look down to the ground ended on.
#[derive(Clone, Copy)]
enum Underfoot<'t> {
    /// The step looked for no ground.
    Unasked,
    Nothing,
    Ground { met: Met<'t>, at: Vec3 },
}

/// The group a body's sweeps are of, and the one they ask for: what stands in the world, no other body.
const WALKER: u16 = 4;
const STANDING: u16 = 2;

impl<'t> Around<'_, 't> {
    fn sweep(&self, sweep: &Sweep, taker: &mut impl Taker<'t>) {
        let at = |origin: Vec3| Transform { origin: origin.to_array(), ..IDENTITY };
        let (from, to) = (at(sweep.from), at(sweep.to));
        let cast = sweep.shape.cast(Moved::between(&from, &to));
        let around = cast.outline();
        let cast = Cast { shape: cast.shape.into(), margin: cast.margin, sweep: cast.sweep };
        convex_cast::Way { cast, around, from, to }.through(self.world, &mut Hits { body: self.body, sweep, taker });
    }
}

/// What becomes of the contacts a sweep takes.
trait Taker<'t> {
    fn closest(&self) -> f32;
    fn take(&mut self, hit: Hit<Met<'t>>);
}

/// A sweep's hits on their way to its taker: those it takes, on what it asks for.
struct Hits<'a, 't, T> {
    body: &'a SteppedController<'t>,
    sweep: &'a Sweep,
    taker: &'a mut T,
}

impl<'t, T: Taker<'t>> TakesSweep<'t> for Hits<'_, 't, T> {
    fn closest(&self) -> f32 {
        self.taker.closest()
    }

    fn wants(&self, found: &Candidate<'t>) -> bool {
        found.meets(WALKER, STANDING) && !self.body.owns(found)
    }

    fn add(
        &mut self,
        object: &mut QueriedObject<'t>,
        spot: &Spot<'t>,
        normal: pair_detector::Vec3,
        point: pair_detector::Vec3,
        fraction: f32,
    ) {
        let (point, normal) = (Vec3::from_array(point), Vec3::from_array(normal));
        let hit = Hit { t: fraction, point, normal, met: object.met(spot) };
        if self.sweep.takes(&hit) {
            self.taker.take(hit);
        }
    }
}

/// The closest contact alone.
struct Closest<'t>(Option<Hit<Met<'t>>>);

impl<'t> Taker<'t> for Closest<'t> {
    fn closest(&self) -> f32 {
        self.0.map_or(1.0, |hit| hit.t)
    }

    fn take(&mut self, hit: Hit<Met<'t>>) {
        self.0 = Some(hit);
    }
}

/// The ground: every contact judged as it comes.
struct Grounds<'t, J> {
    contacts: GroundContacts<Met<'t>>,
    judge: J,
}

impl<'t, J: Fn(&Hit<Met<'t>>) -> Footing> Taker<'t> for Grounds<'t, J> {
    fn closest(&self) -> f32 {
        self.contacts.closest()
    }

    fn take(&mut self, hit: Hit<Met<'t>>) {
        self.contacts.offer(hit, &self.judge);
    }
}

/// The normal of the nearest thing on a look.
struct Look {
    nearest: f32,
    normal: Option<pair_detector::Vec3>,
}

impl TakesRay for Look {
    fn closest(&self) -> f32 {
        self.nearest
    }

    fn flags(&self) -> RayFlags {
        RayFlags(0)
    }

    fn number_of(&self, child: u32) -> u32 {
        child
    }

    fn add(&mut self, _: &mut QueriedObject<'_>, _: &Spot<'_>, normal: pair_detector::Vec3, fraction: f32) -> f32 {
        *self = Look { nearest: fraction, normal: Some(normal) };
        fraction
    }
}

impl<'t> World for Around<'_, 't> {
    const FRAME: Frame = Frame::Physics;
    type Met = Met<'t>;

    fn closest(&self, sweep: &Sweep) -> Option<Hit<Met<'t>>> {
        let mut closest = Closest(None);
        self.sweep(sweep, &mut closest);
        closest.0
    }

    fn ground(&self, sweep: &Sweep, judge: impl Fn(&Hit<Met<'t>>) -> Footing) -> Option<Landed<Met<'t>>> {
        let mut grounds = Grounds { contacts: GroundContacts::new(), judge };
        self.sweep(sweep, &mut grounds);
        let landed = grounds.contacts.answer();
        self.underfoot.set(match landed {
            Some(Landed { hit, .. }) => Underfoot::Ground { met: hit.met, at: hit.point },
            None => Underfoot::Nothing,
        });
        landed
    }

    fn surface(&self, met: Met<'t>) -> Surface {
        let object = met.object();
        let turned = object.place().basis;
        let small = self.settings.round_shapes_max_radius;
        let round = match (met.spot().triangle, met.spot().child) {
            (Some(_), _) => None,
            (None, Some(child)) => {
                small_round(&child.shape(), small, || child_hit_rotation(&turned, &child.place.basis))
            }
            (None, None) => small_round(&object.shape(), small, || through_quaternion(&turned)),
        };
        Surface { walker: met.walker(), round }
    }

    fn look(&self, met: Met<'t>, from: Vec3, to: Vec3) -> Option<Vec3> {
        let mut object = met.object();
        let (shape, place) = (object.shape(), object.place());
        let mut look = Look { nearest: 1.0, normal: None };
        ray_cast::Way::between(from.to_array(), to.to_array()).try_at(&mut object, &shape, &place, None, &mut look);
        look.normal.map(Vec3::from_array)
    }

    fn is_ball(&self, met: Met<'t>) -> bool {
        matches!(met.object().shape(), Shape::Primitive(whole) if whole.is_ball())
    }

    fn slide_normal(&self, _: Vec3, wall: Vec3) -> Vec3 {
        // 0x7D88C, 0x7D8AD: the move test writes the wall normal into the slide's own normal.
        wall
    }

    fn face_normal(&self, _: Met<'t>) -> Option<Vec3> {
        // only the first stand-in of the bots' maps asks (WallNormal::FaceMadeHorizontal), which no setting of the game's is
        None
    }
}

fn small_round(met: &Shape<'_>, max_radius: f32, turned: impl FnOnce() -> [[f32; 3]; 3]) -> Option<SmallRound> {
    match met {
        Shape::Primitive(primitive) => SmallRound::of(&primitive.outline(), max_radius, turned),
        Shape::Mesh(_) | Shape::Compound(_) => None,
    }
}
