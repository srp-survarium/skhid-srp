//! A mode's one artefact as everyone's maps show it ([`ArtefactOnMap`]), and the rule that takes it where it lies ([`TakeRule`]). The
//! layers above read it by [`super::MatchView::artefact`], which does not say of which mode it is.

use mapdata::Vec3;

use super::Place;

/// A mode's one artefact while everyone's maps show it (`HUD-LEDGER.md`, `ArtefactOnMap`): Catch the Artifact's
/// (`docs/notes/catch-the-battery.md`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ArtefactOnMap {
    /// It lies at `at` until `until`, match ms: the countdown the players see. Left alone it is gone from there then.
    Lying { at: Vec3, until: u32, take: TakeRule },
    /// `by` has it: his dot is marked and shown to all, seen or not. The maps show no height.
    Carried { by: Place },
}

impl ArtefactOnMap {
    /// Who has it, if anyone.
    pub(crate) fn carrier(self) -> Option<Place> {
        match self {
            Self::Lying { .. } => None,
            Self::Carried { by } => Some(by),
        }
    }
}

/// What takes a lying artefact: the map's numbers of its mode, which every player knows, with the test of the mode's own crate. The two
/// crates have the same test and not the same types: the bots ask it here and write none of their own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TakeRule {
    /// Catch the Artifact's.
    Catch(&'static catch_battery_rule::Params),
    /// Artifact Hunt's.
    #[cfg_attr(not(test), expect(dead_code, reason = "the bots do not play Artifact Hunt yet: only a test makes it"))]
    Hunt(&'static artefact_hunt_rule::Params),
}

impl TakeRule {
    /// How far the use key reaches along the view, metres: the game's, the same in both modes (`survarium`'s test holds them equal).
    pub(crate) const REACH_M: f32 = catch_battery_rule::REACH;

    /// Whether USE pressed with the view from `eye` along `forward` (unit) takes the artefact lying at `at`. `level`: how far along the view
    /// the walkers' level is met (`WalkGrid::walkers_level_along`, never the bullet mesh), if within [`Self::REACH_M`].
    pub(crate) fn takes(self, eye: Vec3, forward: Vec3, at: Vec3, level: Option<f32>) -> bool {
        let (eye, forward, at) = (eye.to_array(), forward.to_array(), at.to_array());
        match self {
            Self::Catch(rule) => {
                use catch_battery_rule::{Position, View};
                Position::from_metres(at).is_some_and(|at| rule.takes(&View { eye, forward }, at, level))
            }
            Self::Hunt(rule) => {
                use artefact_hunt_rule::{Position, View};
                Position::from_metres(at).is_some_and(|at| rule.takes(&View { eye, forward }, at, level))
            }
        }
    }
}

#[cfg(test)]
impl TakeRule {
    /// Catch the Artifact's, by every map's numbers ([`super::LoneShown::rule_for_test`]).
    pub(crate) fn for_test() -> Self {
        Self::Catch(super::LoneShown::rule_for_test())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Artifact Hunt's numbers with a sphere of `usable_radius` metres; the others are any that parse.
    fn hunt(usable_radius: f32) -> TakeRule {
        use artefact_hunt_rule::{BaseDef, Params, RawParams, RawShape, Spawner};
        let raw = RawParams {
            match_time: 900,
            time_needed_to_continue_match: 90,
            draw_additional_time: 180,
            time_before_new_round: 3,
            round_countdown_time: 5,
            score: 5,
            respawn_time: 20,
            vi_spawn_time: 60,
            vi_spawn_variation: 10,
            vi_not_picked_ttl: 120,
            vi_dropped_ttl: 60,
            drop_lift: 0.13,
            usable_radius,
        };
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let shape = [RawShape { kind: 1, position: [0.0; 3], axes, half: [0.5; 3] }];
        let bases = [(0, -10.0), (1, 10.0)].map(|(team, x)| BaseDef { team, position: [x, 0.0, 0.0], shapes: &shape });
        let params = Params::parse(&raw, &[Spawner { position: [0.0; 3] }], &bases).expect("a map's numbers");
        TakeRule::Hunt(Box::leak(Box::new(params)))
    }

    /// Each mode's rule takes by its own numbers: a view that passes 0.4 m by the middle enters a sphere of 0.5 m and not one of 0.3 m,
    /// whichever mode has it. Both take nothing past the key's reach, nor behind the walkers' level.
    #[test]
    fn each_modes_rule_takes_by_its_own_numbers() {
        let at = Vec3::new(10.0, 1.0, 5.0);
        // The view goes along x, `off_m` beside the middle, from `away_m` before it.
        let takes = |rule: TakeRule, away_m: f32, off_m: f32, level: Option<f32>| {
            rule.takes(at + Vec3::new(-away_m, 0.0, off_m), Vec3::new(1.0, 0.0, 0.0), at, level)
        };
        let (catch, same, wide) = (TakeRule::for_test(), hunt(0.3), hunt(0.5));
        assert_eq!([catch, same, wide].map(|rule| takes(rule, 1.5, 0.4, None)), [false, false, true], "0.4 m by its middle");
        for rule in [catch, same] {
            assert!(takes(rule, 1.5, 0.0, None) && takes(rule, 1.5, 0.0, Some(1.3)), "{rule:?}: the level behind it");
            assert!(!takes(rule, 1.5, 0.0, Some(1.1)), "{rule:?}: the level before it");
            assert!(!takes(rule, TakeRule::REACH_M + 0.4, 0.0, None), "{rule:?}: too far");
        }
    }
}
