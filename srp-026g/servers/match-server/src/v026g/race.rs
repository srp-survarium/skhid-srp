//! How far each place of a match where every player is alone is toward the
//! goal, by the mode's own count: the one home of this question for the
//! match server.
//!
//! The rules themselves stay where they are, and are asked: who leads is
//! `session::v026g::rewards::ffa_top_kills` in Free for All and the rule
//! crates' `winners` and `leaders` in the two others, the same that name a
//! match's winners. Whether a match is over is not asked here
//! (`Game::observe`): in Arms Race the goal is the battery in the hands, and
//! one more kill, its strike, ends the match.

use session::v026g::rewards::ffa_top_kills;
use survarium::v026g::arms_race::{self, Rung};
use survarium::v026g::catch_battery;
use survarium::v026g::maps::{MapMode, RuleMode};
use survarium::v026g::match_msgs::MAX_PLAYERS;
use survarium::v026g::match_msgs::snapshot::{KillsDeaths, Rules};

/// The race of a match, as one trusted world shows it. The whole roster, as
/// the match's end and its winners count it: a player who left keeps its
/// count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Race {
    /// In the mode's own unit: kills, ms held, ladder kills.
    pub(super) goal: u32,
    /// The leader's count, 0 while nobody has anything.
    pub(super) top: u32,
    /// By place.
    pub(super) runners: Vec<Runner>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Runner {
    pub(super) count: u32,
    /// Nobody has more. Who shares the lead leads; nobody does while nobody
    /// has anything.
    pub(super) leads: bool,
    /// The mode's objective is in its hands: the artefact, or the battery of
    /// the ladder's last rung.
    pub(super) holds: bool,
}

impl Race {
    /// `None`: a mode of two teams, or a world whose rule did not read.
    pub(super) fn of(map: &MapMode, rules: &Rules) -> Option<Self> {
        let places = rules.kills_deaths.len();
        match map.mode.rules() {
            RuleMode::FreeForAll => Some(Self::free_for_all(map.kills_to_win, &rules.kills_deaths)),
            RuleMode::CatchTheBattery => {
                Some(Self::catch_the_battery(map.catch_battery?.limits(), rules.catch_the_battery.as_ref()?, places))
            }
            RuleMode::ArmsRace => Some(Self::arms_race(rules.arms_race.as_ref()?, places)),
            RuleMode::Batteries
            | RuleMode::TimedBatteries
            | RuleMode::TeamDeathmatch
            | RuleMode::Research
            | RuleMode::FreezeTag
            | RuleMode::ArtefactHunt => None,
        }
    }

    fn free_for_all(kills_to_win: u32, records: &[KillsDeaths]) -> Self {
        let top = ffa_top_kills(records.iter().map(|record| record.kills));
        let runner = |record: &KillsDeaths| Runner {
            count: u32::from(record.kills),
            leads: top == Some(record.kills),
            holds: false,
        };
        Self {
            goal: kills_to_win,
            top: top.map_or(0, u32::from),
            runners: records.iter().map(runner).collect(),
        }
    }

    fn catch_the_battery(limits: catch_battery::Limits, rule: &catch_battery::Rule, places: usize) -> Self {
        let leaders = rule.winners();
        let runner = |place: usize| Runner {
            count: rule.held(place).ms(),
            leads: leaders >> place & 1 != 0,
            holds: rule.carriers().any(|by| usize::from(by.get()) == place),
        };
        Self {
            goal: limits.target().ms(),
            top: rule.top().ms(),
            runners: (0..places.min(MAX_PLAYERS)).map(runner).collect(),
        }
    }

    fn arms_race(rule: &arms_race::Rule, places: usize) -> Self {
        let places = places.min(MAX_PLAYERS) as u8;
        let runner = |place: arms_race::Place| Runner {
            count: u32::from(rule.ladder_kills(place)),
            leads: rule.leaders(places).any(|leader| leader == place),
            holds: rule.rung(place) == Rung::Battery,
        };
        Self {
            goal: u32::from(Rung::Battery.progress()),
            top: rule.leaders(places).next().map_or(0, |leader| u32::from(rule.ladder_kills(leader))),
            runners: (0..places).filter_map(arms_race::Place::new).map(runner).collect(),
        }
    }
}

/// Races read from rules made by hand, for the tests of who asks.
#[cfg(test)]
pub(super) mod fixtures {
    use super::*;
    use srp_validate::arms_race_rule::{Event, Gun, KILLS_A_GUN, Weapon};
    use survarium::v026g::maps::{self, GameMode};
    use survarium::v026g::match_msgs::rules::state;
    use survarium::v026g::match_msgs::snapshot::Timelimit;

    pub(in crate::v026g) fn map(mode: GameMode) -> &'static MapMode {
        maps::playable_in(mode).next().expect("a map of the mode")
    }

    /// A world's rules, `kills` by place and no rule of a mode's own.
    pub(in crate::v026g) fn rules_of(kills: &[u16]) -> Rules {
        Rules {
            timelimit: Timelimit { start: Some(0), current: 60_000, players_mask: 0, state: state::IN_PROCESS },
            respawn: None,
            gather: None,
            tdm: None,
            research: None,
            free_for_all: None,
            freeze_tag: None,
            artefact_hunt: None,
            catch_the_battery: None,
            arms_race: None,
            kills_deaths: kills.iter().map(|&kills| KillsDeaths { kills, ..KillsDeaths::default() }).collect(),
            team_respawn: [true, true],
        }
    }

    pub(in crate::v026g) fn free_for_all(kills: &[u16]) -> Race {
        Race::of(map(GameMode::FreeForAll), &rules_of(kills)).expect("a free-for-all's race")
    }

    /// Catch the Battery with these times held, in ms, `carrier` with the
    /// artefact, to the 180 s of its maps' configs (the tests' data has
    /// none of them): read from the rule's own bytes.
    pub(in crate::v026g) fn catch_the_battery(held: &[u32], carrier: Option<u8>) -> Race {
        let mut bytes = match carrier {
            Some(place) => vec![1, 1, place],
            None => vec![0],
        };
        for place in 0..MAX_PLAYERS {
            bytes.extend(held.get(place).copied().unwrap_or(0).to_le_bytes());
        }
        let limits = catch_battery::Limits::new(180, 1).expect("the configs' limits");
        let (rule, _) = catch_battery::Rule::read_head(limits, &bytes).expect("the rule");
        assert_eq!(rule.carriers().next().map(|by| by.get()), carrier);
        Race::catch_the_battery(limits, &rule, held.len())
    }

    /// Arms Race's rule after these ladder kills by place; the 31st of a
    /// place is the battery's strike.
    pub(in crate::v026g) fn ladder(kills: &[u8]) -> arms_race::Rule {
        let place = |raw: usize| arms_race::Place::new(raw as u8).unwrap();
        let mut rule = arms_race::Rule::NEW;
        for (killer, &made) in kills.iter().enumerate() {
            for kill in 0..made {
                let weapon = Gun::new(kill / KILLS_A_GUN).map_or(Weapon::BatteryStrike, Weapon::Ladder);
                let victim = place((killer + 1) % kills.len());
                rule = rule.step(Event::Kill { killer: place(killer), victim, weapon }).0;
            }
        }
        rule
    }

    pub(in crate::v026g) fn arms_race(kills: &[u8]) -> Race {
        Race::arms_race(&ladder(kills), kills.len())
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;
    use survarium::v026g::maps::GameMode;

    fn leaders(race: &Race) -> Vec<usize> {
        (0..race.runners.len()).filter(|&place| race.runners[place].leads).collect()
    }

    /// The goals are the maps' own and the ladder's.
    #[test]
    fn each_mode_counts_its_own_toward_its_goal() {
        for (race, goal, unit) in [
            (free_for_all(&[7, 2, 9, 0]), 30, 1),
            (catch_the_battery(&[7_000, 2_000, 9_000, 0], None), 180_000, 1_000),
            (arms_race(&[7, 2, 9, 0]), 30, 1),
        ] {
            assert_eq!((race.goal, race.top), (goal, 9 * unit));
            let counts: Vec<u32> = race.runners.iter().map(|runner| runner.count).collect();
            assert_eq!(counts, [7 * unit, 2 * unit, 9 * unit, 0]);
            assert_eq!(leaders(&race), [2]);
        }
    }

    #[test]
    fn who_shares_the_lead_leads_and_nobody_does_with_nothing() {
        for race in [
            free_for_all(&[4, 1, 4]),
            catch_the_battery(&[4_000, 1_000, 4_000], None),
            arms_race(&[4, 1, 4]),
        ] {
            assert_eq!(leaders(&race), [0, 2]);
        }
        for race in [free_for_all(&[0, 0]), catch_the_battery(&[0, 0], Some(1)), arms_race(&[0, 0])] {
            assert_eq!((race.top, leaders(&race).len()), (0, 0));
        }
    }

    #[test]
    fn the_objective_is_the_artefact_or_the_ladders_battery() {
        let holds = |race: &Race| race.runners.iter().map(|runner| runner.holds).collect::<Vec<_>>();
        assert_eq!(holds(&free_for_all(&[30, 2])), [false, false]);
        assert_eq!(holds(&catch_the_battery(&[50_000, 0], Some(1))), [false, true]);
        assert_eq!(holds(&arms_race(&[29, 30])), [false, true]);
        // The strike ends the match one past the goal.
        let won = arms_race(&[29, 31]);
        assert_eq!((won.goal, won.top, leaders(&won)), (30, 31, vec![1]));
    }

    /// The mode picks the count: a world has kills in every mode.
    #[test]
    fn a_maps_mode_says_what_is_counted() {
        let ladder = Rules { arms_race: Some(ladder(&[3, 8])), ..rules_of(&[12, 1]) };
        let plain = map(GameMode::FreeForAll);
        let race = |mode: GameMode, rules: &Rules| Race::of(&MapMode { mode, ..*plain }, rules);
        assert_eq!(race(GameMode::FreeForAll, &ladder), Some(free_for_all(&[12, 1])));
        assert_eq!(race(GameMode::ArmsRace, &ladder), Some(arms_race(&[3, 8])));
        // Its rule did not read.
        assert_eq!(race(GameMode::ArmsRace, &rules_of(&[12, 1])), None);
        assert_eq!(race(GameMode::CatchTheBattery, &rules_of(&[12, 1])), None);
        for mode in [GameMode::Batteries, GameMode::TeamDeathmatch, GameMode::Research, GameMode::Blackout] {
            assert_eq!(race(mode, &ladder), None, "{mode:?}");
        }
    }
}
