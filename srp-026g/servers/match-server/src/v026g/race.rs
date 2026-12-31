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

use super::registry::PlayerResult;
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
    /// What the goal, the top and the counts are of.
    counted: Counted,
    pub(super) goal: u32,
    /// The leader's count, 0 while nobody has anything.
    pub(super) top: u32,
    /// By place.
    pub(super) runners: Vec<Runner>,
}

/// A mode's own count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Counted {
    Kills,
    MsHeld,
    LadderKills,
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
            counted: Counted::Kills,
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
            counted: Counted::MsHeld,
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
            counted: Counted::LadderKills,
            goal: u32::from(Rung::Battery.progress()),
            top: rule.leaders(places).next().map_or(0, |leader| u32::from(rule.ladder_kills(leader))),
            runners: (0..places).filter_map(arms_race::Place::new).map(runner).collect(),
        }
    }

    /// A match's end, for its log: a line for each human who was in it, for how hard the bots are to them (the first live week
    /// sets the difficulty dial's band by it). `players` are the result's, by place.
    ///
    /// The place they came in is among those in the match at its end and themselves: a roster place whose player left, for a
    /// late joiner or for good, is nobody's any more. Their kills a minute are of the time they were in the match.
    pub(super) fn human_lines(&self, players: &[PlayerResult]) -> Vec<String> {
        // One of the server's bots has no game to be linked at the end: it was in if it was on the roster.
        let in_at_the_end = |player: &PlayerResult| if player.driven { player.on_roster_at_end } else { player.present_at_end };
        let places = || self.runners.iter().zip(players);
        places()
            .filter(|(_, player)| !player.driven && player.time_in_match_ms > 0)
            .map(|(runner, player)| {
                let field = || places().filter(|(_, other)| other.place == player.place || in_at_the_end(other));
                let ahead = field().filter(|(other, _)| other.count > runner.count).count();
                let minutes = player.time_in_match_ms as f32 / 60_000.0;
                format!(
                    "the human at roster place {}{} came {} of {} with {}: {} kills and {} deaths, {:.2} kills a minute over {minutes:.1} min",
                    player.place,
                    if in_at_the_end(player) { "" } else { ", gone before the end," },
                    ahead + 1,
                    field().count(),
                    self.said(runner.count),
                    player.kills,
                    player.deaths,
                    f32::from(player.kills) / minutes,
                )
            })
            .collect()
    }

    /// A count on the way to the goal, in the mode's unit.
    fn said(&self, count: u32) -> String {
        let goal = self.goal;
        match self.counted {
            Counted::Kills => format!("{count} of {goal} kills"),
            Counted::MsHeld => format!("{} of {} s held", count / 1000, goal / 1000),
            // The battery's strike, which wins, is one more.
            Counted::LadderKills => format!("{count} ladder kills ({goal} give the battery)"),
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

    /// A place of a result, in the match to its end: one of the server's bots, or a player with a game of its own.
    fn player(place: u8, driven: bool, (kills, deaths): (u16, u16), time_in_match_ms: u32) -> PlayerResult {
        PlayerResult {
            place,
            session_id: 0,
            account_id: 0,
            name: String::new(),
            team: place,
            driven,
            entered: true,
            present_at_end: !driven,
            left: false,
            on_roster_at_end: true,
            time_in_match_ms,
            statistics: None,
            pay_statistics: None,
            score: 0,
            kills,
            deaths,
            longest_killstreak: 0,
            kit_changes: 0,
            round_starts: 0,
            supplies: None,
            weapons: Vec::new(),
            held: None,
            climb: None,
            against_humans: None,
        }
    }

    /// The human's place goes by the mode's own count, in its own unit, and not by the kills; a tie shares it.
    #[test]
    fn a_humans_line_goes_by_the_modes_own_count() {
        let players = [
            player(0, false, (6, 3), 240_000),
            player(1, true, (8, 5), 250_000),
            player(2, true, (6, 2), 250_000),
            player(3, true, (2, 9), 250_000),
        ];
        let kills = "6 kills and 3 deaths, 1.50 kills a minute over 4.0 min";
        for (race, came) in [
            (free_for_all(&[6, 8, 6, 2]), "2 of 4 with 6 of 30 kills"),
            (catch_the_battery(&[95_900, 20_000, 100_000, 180_000], None), "3 of 4 with 95 of 180 s held"),
            (arms_race(&[31, 8, 6, 2]), "1 of 4 with 31 ladder kills (30 give the battery)"),
        ] {
            assert_eq!(race.human_lines(&players), [format!("the human at roster place 0 came {came}: {kills}")]);
        }
    }

    /// The roster of a room of four at its end: a late joiner took the place of the bot that left, one human was never in it, and
    /// one left for good. The places nobody is at any more are not counted, and a player who was never in has no line.
    #[test]
    fn a_human_is_placed_among_those_in_the_match_at_its_end() {
        let race = free_for_all(&[9, 12, 3, 0, 5, 7]);
        let never_in = PlayerResult { entered: false, present_at_end: false, ..player(3, false, (0, 0), 0) };
        let players = [
            player(0, false, (9, 4), 600_000),
            PlayerResult { left: true, on_roster_at_end: false, ..player(1, true, (12, 2), 300_000) },
            // One of the server's bots that went and came back.
            PlayerResult { left: true, ..player(2, true, (3, 8), 600_000) },
            never_in,
            PlayerResult { left: true, present_at_end: false, ..player(4, false, (5, 6), 120_000) },
            // It went and came back.
            PlayerResult { left: true, ..player(5, false, (7, 1), 300_000) },
        ];
        assert_eq!(
            race.human_lines(&players),
            [
                "the human at roster place 0 came 1 of 3 with 9 of 30 kills: 9 kills and 4 deaths, 0.90 kills a minute over 10.0 min",
                "the human at roster place 4, gone before the end, came 3 of 4 with 5 of 30 kills: 5 kills and 6 deaths, 2.50 kills a minute \
                 over 2.0 min",
                "the human at roster place 5 came 2 of 3 with 7 of 30 kills: 7 kills and 1 deaths, 1.40 kills a minute over 5.0 min",
            ]
        );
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
