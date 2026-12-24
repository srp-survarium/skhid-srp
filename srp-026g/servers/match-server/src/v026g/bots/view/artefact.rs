//! A mode's one artefact as everyone's maps show it ([`ArtefactOnMap`]), and the rules by which USE takes it where it lies ([`TakeRule`])
//! and puts it into a team's base ([`PutRule`]). The layers above read it by [`super::MatchView::artefact`], which does not say of which
//! mode it is.

use mapdata::Vec3;
use survarium::v026g::maps::MapMode;

use super::Place;
use super::super::side::Team;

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
    Hunt(&'static artefact_hunt_rule::Params),
}

impl TakeRule {
    /// How far the use key reaches along the view, metres: the game's, the same in both modes (`survarium`'s test holds them equal).
    pub(crate) const REACH_M: f32 = catch_battery_rule::REACH;

    /// The rule of `map`; none in a mode without an artefact.
    pub(crate) fn of_map(map: &MapMode) -> Option<Self> {
        map.catch_battery.map(Self::Catch).or_else(|| map.artefact_hunt.map(Self::Hunt))
    }

    /// The places where the artefact appears.
    pub(crate) fn places(self) -> Vec<Vec3> {
        match self {
            Self::Catch(rule) => rule.spawners().iter().map(|place| Vec3::from_array(place.metres())).collect(),
            Self::Hunt(rule) => {
                (0..rule.spawner_count()).filter_map(|k| rule.spawner(k)).map(|place| Vec3::from_array(place.metres())).collect()
            }
        }
    }

    /// The rule by which `team` puts the artefact into its base; none where it is held and brought nowhere.
    pub(crate) fn put_by(self, team: Team) -> Option<PutRule> {
        match self {
            Self::Catch(_) => None,
            Self::Hunt(rule) => Some(PutRule { rule, team }),
        }
    }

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

/// What puts a carried artefact into a team's base: Artifact Hunt's numbers of the map with the test of its crate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PutRule {
    rule: &'static artefact_hunt_rule::Params,
    team: Team,
}

impl PutRule {
    /// Whose base it is.
    pub(crate) fn team(self) -> Team {
        self.team
    }

    /// Where the base stands: the foot of its box.
    pub(crate) fn base(self) -> Vec3 {
        Vec3::from_array(self.rule.base(self.rule_team()).metres())
    }

    /// Whether USE pressed with the view from `eye` along `forward` (unit) puts it in. `level` as for a take ([`TakeRule::takes`]): the game
    /// casts the same ray for both.
    pub(crate) fn puts(self, eye: Vec3, forward: Vec3, level: Option<f32>) -> bool {
        let view = artefact_hunt_rule::View { eye: eye.to_array(), forward: forward.to_array() };
        self.rule.delivers(&view, self.rule_team(), level)
    }

    /// Its team by the rule's own name.
    fn rule_team(self) -> artefact_hunt_rule::Team {
        match self.team {
            Team::First => artefact_hunt_rule::Team::Zero,
            Team::Second => artefact_hunt_rule::Team::One,
        }
    }
}

#[cfg(test)]
impl TakeRule {
    /// Catch the Artifact's, by every map's numbers ([`super::LoneShown::rule_for_test`]).
    pub(crate) fn for_test() -> Self {
        Self::Catch(super::LoneShown::rule_for_test())
    }

    /// Artifact Hunt's, the artefact a sphere of `usable_radius` metres that appears at `places`, and the teams' bases at `bases`: boxes as
    /// the content has them, 1.2 m wide and 1.15 m high. The other numbers are any that parse.
    pub(crate) fn hunt_for_test(usable_radius: f32, places: &[Vec3], bases: [Vec3; 2]) -> Self {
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
        let boxes = bases.map(|at| [RawShape { kind: 1, position: [at.x, at.y + 0.575, at.z], axes, half: [0.6, 0.575, 0.6] }]);
        let [first, second] = [0, 1].map(|k| BaseDef { team: k as u32, position: bases[k].to_array(), shapes: &boxes[k] });
        let places: Vec<Spawner> = places.iter().map(|at| Spawner { position: at.to_array() }).collect();
        Self::Hunt(Box::leak(Box::new(Params::parse(&raw, &places, &[first, second]).expect("a map's numbers"))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hunt with one place, whose bases stand 20 m apart.
    fn hunt(usable_radius: f32) -> TakeRule {
        TakeRule::hunt_for_test(usable_radius, &[Vec3::ZERO], [Vec3::new(-10.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 0.0)])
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

    /// A team puts it into its own base and not into the other's: from 1 m before the box it looks at, not from 3 m. The walkers' level may
    /// be met a little before the box, whose own collision stands there, and not a wall farther before it. Catch the Artifact has no base.
    #[test]
    fn a_team_puts_it_into_its_own_base() {
        let hunt = hunt(0.3);
        let [first, second] = [Team::First, Team::Second].map(|team| hunt.put_by(team).expect("a base a team"));
        assert_eq!([first.base(), second.base()], [Vec3::new(-10.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 0.0)]);
        // The box's side is 0.6 m from its middle; the view goes along x at half its height.
        let puts = |rule: PutRule, before_m: f32, level: Option<f32>| {
            rule.puts(Vec3::new(-10.6 - before_m, 0.6, 0.0), Vec3::new(1.0, 0.0, 0.0), level)
        };
        assert!(puts(first, 1.0, None) && !puts(second, 1.0, None), "its own");
        assert!(!puts(first, 3.0, None), "too far");
        assert!(puts(first, 1.0, Some(0.9)) && !puts(first, 1.0, Some(0.7)), "its own collision, and a wall");
        assert_eq!(TakeRule::for_test().put_by(Team::First), None);
    }

    /// Each mode's artefact appears at its map's places.
    #[test]
    fn the_artefact_appears_at_the_maps_places() {
        let places = [Vec3::new(1.0, 2.0, 3.0), Vec3::new(-4.0, 0.5, 6.0)];
        let hunt = TakeRule::hunt_for_test(0.3, &places, [Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0)]);
        assert_eq!(hunt.places(), places);
        assert_eq!(TakeRule::for_test().places(), [Vec3::ZERO]);
    }
}
