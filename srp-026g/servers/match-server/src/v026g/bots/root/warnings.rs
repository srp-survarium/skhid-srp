//! A friend who goes with the players, or before them, says so when he or a player by him comes to a hazard that he knows.

use mapdata::{Shape, Vec3};
use mission::words::Bark;

use super::super::plays::duty::Duty;
use super::super::view::MatchView;
use super::super::Bots;

/// A hazard is come to from so far off its edge, metres (a choice: a step or two more than a walking man needs to stop).
const COMES_BY_M: f32 = 5.0;
/// A player is by him when he is this near, metres: further off, what lies by the player is not what the friend points at.
const BY_HIM_M: f32 = 20.0;

impl Bots {
    /// A step of every poll.
    pub(in super::super) fn friends_warn_of_hazards(&mut self, view: &MatchView) {
        let Some(tactics) = &self.tactics else {
            return;
        };
        for bot in self.bots.iter_mut().flatten() {
            let goes_along = matches!(bot.playing.duty, Some(Duty::Follow(_) | Duty::Lead(_)));
            let Some(me) = view.place(bot.place).filter(|me| goes_along && me.alive && bot.features.alert.is_with_the_players()) else {
                continue;
            };
            let by_him = view.places.iter().filter(|one| {
                !one.bot && one.present && one.alive && !view.is_foe(me.side, one) && me.feet.distance_xz(one.feet) <= BY_HIM_M
            });
            let feet: Vec<Vec3> = by_him.map(|one| one.feet).chain([me.feet]).collect();
            let zones = tactics.hazards.zones.iter().map(|zone| zone.shapes.as_slice());
            if bot.features.alert.comes_by_hazard(come_by(zones, &feet), view.clock) {
                bot.features.alert.says(bot.place, Bark::Hazard, None);
            }
        }
    }
}

/// The first of these zones, each given by its shapes, to which somebody at these places has come.
fn come_by<'a>(zones: impl Iterator<Item = &'a [Shape]>, feet: &[Vec3]) -> Option<usize> {
    let is_by = |shapes: &[Shape]| shapes.iter().any(|shape| feet.iter().any(|&at| shape.distance(at) <= COMES_BY_M));
    zones.enumerate().find(|(_, shapes)| is_by(shapes)).map(|(zone, _)| zone)
}

#[cfg(test)]
mod tests {
    use mapdata::{Rotation, ShapeKind};

    use super::*;

    fn pool(x: f32) -> [Shape; 1] {
        [Shape { kind: ShapeKind::Sphere, center: Vec3::new(x, 0.0, 0.0), rotation: Rotation::IDENTITY, half: Vec3::new(3.0, 3.0, 3.0) }]
    }

    #[test]
    fn a_hazard_is_come_to_from_some_metres_off_its_edge() {
        let zones = [pool(0.0), pool(100.0)];
        let by = |x: f32| come_by(zones.iter().map(|zone| zone.as_slice()), &[Vec3::new(x, 0.0, 0.0)]);
        assert_eq!([7.0, 9.0, 93.0, 50.0].map(by), [Some(0), None, Some(1), None]);
    }
}
