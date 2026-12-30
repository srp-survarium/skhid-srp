//! One whole call of the executable's closest-point detector, `btGjkPairDetector::getClosestPointsNonVirtual`
//! (0xD6CD0): the detector ([`crate::pair_detector`]) and, where it asks for it, the penetration solver
//! ([`crate::penetration`]), with the contact it reports and everything it leaves in the detector.

use crate::pair_detector::{
    ClosestPointInput, DegenerateSimplex, Detector, LastUsedMethod, Margins, Outcome, Support, Vec3, get_closest_points,
};
use crate::penetration::{Convex, PenMethod, detector_tail};

/// What the detector reports: the result's `addContactPoint(normal, point, distance)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    /// The normal on B, toward A, in the world.
    pub normal_on_b: Vec3,
    /// The point on B, in the world.
    pub point_on_b: Vec3,
    /// The distance between the shapes with their margins; under 0, how deep they are in each other.
    pub distance: f32,
}

/// Which way the answer came (`m_lastUsedMethod`, +48h).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Detector(LastUsedMethod),
    Penetration(PenMethod),
}

impl Method {
    /// The executable's integer.
    pub fn code(self) -> i32 {
        match self {
            Method::Detector(method) => method.code(),
            Method::Penetration(method) => method as i32,
        }
    }
}

/// The detector's fields after the call.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Left {
    /// `m_cachedSeparatingAxis` (+10h, its fourth component 0).
    pub separating_axis: Vec3,
    /// `m_cachedSeparatingDistance` (+44h): the contact's distance, 0 without one.
    pub separating_distance: f32,
    /// `m_lastUsedMethod` (+48h).
    pub method: Method,
    /// `m_curIter` (+4Ch).
    pub iterations: u32,
    /// `m_degenerateSimplex` (+50h).
    pub degenerate: DegenerateSimplex,
}

/// The answer of one call.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Answer {
    pub contact: Option<Contact>,
    pub left: Left,
}

/// 0xD6CD0: the closest points of `a` and `b`. `detector`'s margins are the ones the distance is measured with;
/// each shape's own margin is the penetration solver's.
#[optimize(speed)]
pub fn closest_points<A: Support, B: Support>(
    detector: &Detector,
    a: Convex<A>,
    b: Convex<B>,
    input: &ClosestPointInput,
) -> Answer {
    let found = get_closest_points(detector, a.shape, b.shape, input);
    let state = found.state;
    let mut left = Left {
        separating_axis: state.cached_separating_axis,
        separating_distance: state.cached_separating_distance,
        method: Method::Detector(state.last_used_method),
        iterations: state.cur_iter,
        degenerate: state.degenerate_simplex,
    };
    let contact = match found.outcome {
        Outcome::Contact { normal_on_b, point_on_b, distance } => Some(Contact { normal_on_b, point_on_b, distance }),
        Outcome::NoContact => None,
        Outcome::NeedsPenetration(start) => {
            let margin_b = match detector.margins {
                Margins::Applied { b, .. } => b,
                Margins::Ignored => 0.0,
            };
            let tail = detector_tail(
                a,
                &start.local_a,
                b,
                &start.local_b,
                start.gjk,
                start.margin_sum,
                margin_b,
                start.position_offset,
                input.maximum_distance_squared,
            );
            left.separating_axis = tail.cached_axis;
            left.separating_distance = tail.cached_distance.unwrap_or(left.separating_distance);
            left.method = tail.method.map_or(left.method, Method::Penetration);
            tail.contact.map(|(normal_on_b, point_on_b, distance)| Contact { normal_on_b, point_on_b, distance })
        }
    };
    Answer { contact, left }
}
