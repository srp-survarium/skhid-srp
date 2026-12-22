//! What the HUD shows of a lone rule besides each place's kills ([`LoneShown`]): made once a world, at the boundary, from the world's
//! rule as the game makes its own HUD (exe patches `catch_battery` and `arms_race`; `docs/notes/catch-the-battery.md`, "Always on the
//! map", `docs/notes/arms-race.md`, "The player's screens"). The view holds this and never the rule, so no layer above can read more
//! of it than every player sees (`HUD-LEDGER.md`: `ArtefactOnMap`, `HeldTimes`, `LadderKills`).

use catch_battery_rule::{Artefact, Params};
use mapdata::Vec3;
use srp_validate::arms_race_rule::{BATTERY_PROGRESS, Place as LadderPlace};
use survarium::v026g::match_msgs::snapshot::Rules;
use survarium::v026g::{arms_race, catch_battery};

use super::super::objective::LoneGoal;
use super::Place;

/// What the HUD shows everyone of a lone rule, with the number that wins ([`LoneGoal`]).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum LoneShown {
    /// Free for all: nothing beyond each place's kills; the first to `to_win` wins.
    Kills { to_win: u32 },
    /// Catch the Artifact: the artefact, and by place how long each has held it in all, ms, to the whole second (the Tab list's
    /// m:ss); the first to `to_win_ms` wins.
    Catch { to_win_ms: u32, artefact: ArtefactShown, held_ms: Vec<u32> },
    /// Arms Race: by place its ladder kills (the Tab list). A place with `to_battery` has the battery in its hands, and one
    /// kill with its strike wins.
    Race { to_battery: u8, ladder_kills: Vec<u8> },
}

/// Catch the Artifact's one artefact on everyone's minimap and Tab map (`docs/notes/catch-the-battery.md`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ArtefactShown {
    /// Not in the world yet: play has not begun, or no world said.
    NotYet,
    /// It lies at `at`. Left alone it appears at another place at `returns_at`, match ms: the countdown under the match clock.
    /// `rule`: the map's numbers of the mode, which every player knows; they say what takes it ([`Params::takes`]).
    Lying { at: Vec3, returns_at: u32, rule: &'static Params },
    /// `by` has it: his dot is marked and shown to all, seen or not.
    Carried { by: Place },
}

impl LoneShown {
    /// The picture of a match to `goal` with `places` places before any world: nobody has anything yet.
    pub(super) fn start(goal: LoneGoal, places: usize) -> Self {
        match goal {
            LoneGoal::Kills { to_win } => Self::Kills { to_win },
            LoneGoal::Held { to_win_ms } => {
                Self::Catch { to_win_ms, artefact: ArtefactShown::NotYet, held_ms: vec![0; places] }
            }
            LoneGoal::Ladder { guns, kills_a_gun } => {
                Self::Race { to_battery: guns * kills_a_gun, ladder_kills: vec![0; places] }
            }
        }
    }

    /// What the HUD shows of a world's `rules`; `catch` the map's parameters of Catch the Artifact (`MapMode::catch_battery`).
    /// `None`: no rule that shows more than the kills, or a world whose rule did not read.
    pub(crate) fn of(rules: &Rules, catch: Option<&'static Params>) -> Option<Self> {
        let caught = rules.catch_the_battery.as_ref().zip(catch).and_then(|(state, rule)| Self::of_catch(state, rule));
        caught.or_else(|| rules.arms_race.as_ref().map(Self::of_race))
    }

    /// Of Catch the Artifact in `state` on a map of `rule`: a world's, and the bench's stand-in's, which steps it. `None`: more
    /// artefacts than the one every map plays.
    pub(crate) fn of_catch(state: &catch_battery::Rule, rule: &'static Params) -> Option<Self> {
        let artefact = match *state.artefacts() {
            [] => ArtefactShown::NotYet,
            [Artefact::Lying { at, since }] => ArtefactShown::Lying {
                at: Vec3::from_array(at.metres()),
                returns_at: since.ms().wrapping_add(rule.return_after_ms()),
                rule,
            },
            [Artefact::Carried { by }] => ArtefactShown::Carried { by: by.index() },
            [_, _, ..] => return None,
        };
        let held_ms = state.held_all().iter().map(|held| held.seconds() * 1000).collect();
        Some(Self::Catch { to_win_ms: rule.limits().target().ms(), artefact, held_ms })
    }

    /// Of Arms Race's own `rule`: a world's, and the bench's stand-in's.
    pub(crate) fn of_race(rule: &arms_race::Rule) -> Self {
        Self::Race { to_battery: BATTERY_PROGRESS, ladder_kills: LadderPlace::all().map(|place| rule.ladder_kills(place)).collect() }
    }

    /// Whether the rule puts the battery in `place`'s hands: an Arms Race body that climbed every gun. Catch the Artifact's carrier
    /// keeps his gun.
    pub(in super::super) fn battery_in_hands(&self, place: Place) -> bool {
        match self {
            Self::Kills { .. } | Self::Catch { .. } => false,
            Self::Race { to_battery, ladder_kills } => ladder_kills.get(place).is_some_and(|kills| kills >= to_battery),
        }
    }
}

#[cfg(test)]
impl LoneShown {
    /// Every map's numbers of Catch the Artifact (`scripts/mode-maps/make.py`), on one place at the origin.
    pub(crate) fn rule_for_test() -> &'static Params {
        use catch_battery_rule::{RawItem, RawParams};
        static RULE: std::sync::LazyLock<Params> = std::sync::LazyLock::new(|| {
            let raw = RawParams { seconds_to_win: 180, victory_items_count: 1, players_per_battery: 6, return_after_s: 60 };
            Params::new(raw, RawItem { usable_radius: 0.3, drop_lift: 0.13 }, &[[0.0; 3]]).expect("the maps' numbers")
        });
        &RULE
    }

    /// Catch the Artifact to [`Self::rule_for_test`]'s goal with `artefact` and, by place, the seconds `held`; nobody else held it.
    pub(crate) fn catch_for_test(artefact: ArtefactShown, held: &[(Place, u32)]) -> Self {
        let mut held_ms = vec![0; catch_battery_rule::PLACES];
        for &(place, seconds) in held {
            held_ms[place] = seconds * 1000;
        }
        Self::Catch { to_win_ms: Self::rule_for_test().limits().target().ms(), artefact, held_ms }
    }
}

#[cfg(test)]
mod tests;
