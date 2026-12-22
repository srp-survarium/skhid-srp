//! The Speedruns page's bot runs (`/speedruns`, `/api/history/bot-runs`): the fastest
//! wins and the most kills of matches against the server's bots. Each level
//! and mode has one board with runs from all its weathers, drawn from the
//! matches [`MatchHistory::bot_runs`] keeps.
//!
//! A run is a match against the server's bots (Play vs Bots, or a room made
//! with bots) that came to its own end (the mode's rule or the time limit:
//! not deserted, stalled or stopped), whose humans were all on one side and
//! all in it from play's start to its end ([`BotRunner::whole`]): one human
//! is a solo run, two or more a team run. Its time is its play, from the
//! countdown's end to the end; its kills its humans' together. Fastest win
//! counts the runs their side won, Most kills every run (a loss too). A
//! board lists each player's (a team run: each group's) best run once, of
//! either side, of the revision and team size asked for (all by default).
//!
//! [`MatchHistory::bot_runs`]: session::v026g::persist::history::MatchHistory::bot_runs

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU8;

use serde_json::{Value, json};
use session::v026g::persist::history::{BotMatch, KeptMode, Winner};
use survarium::v026g::equipment_level::EquipmentLevel;
use survarium::v026g::maps::{MapId, MatchMap, Sides, weather};
use survarium::v026g::twist::LobbyMode;

use super::named;
use super::plays::{map_fields, mode_fields};
use crate::Lang;

/// How many runs a board's list has.
pub(super) const RUNS: usize = 20;

/// Whose runs a board lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Runners {
    /// One human against the bots.
    Solo,
    /// Two or more humans on one side.
    Team,
}

impl Runners {
    pub(super) fn parse(text: Option<&str>) -> Option<Self> {
        Some(match text {
            None | Some("solo") => Self::Solo,
            Some("team") => Self::Team,
            Some(_) => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Self::Solo => "solo",
            Self::Team => "team",
        }
    }

    fn takes(self, humans: usize) -> bool {
        match self {
            Self::Solo => humans == 1,
            Self::Team => humans >= 2,
        }
    }
}

/// The runs a request asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Filter {
    pub(super) runners: Runners,
    /// `None`: every revision.
    pub(super) revision: Option<NonZeroU8>,
    /// Players a side; `None`: every size.
    pub(super) team_size: Option<u8>,
}

/// A match that is a run.
#[derive(Clone, Copy, Debug)]
pub(super) struct Run<'a> {
    pub(super) of: &'a BotMatch,
    /// Its humans' side, 0 or 1.
    pub(super) side: u8,
    pub(super) won: bool,
    pub(super) kills: u64,
}

impl<'a> Run<'a> {
    /// The run `of` is, if it is one (the module says when).
    pub(super) fn of(of: &'a BotMatch) -> Option<Self> {
        if !of.play.end.is_own_end() {
            return None;
        }
        let side = of.humans.first()?.team;
        if side > 1 || !of.humans.iter().all(|human| human.team == side && human.whole) {
            return None;
        }
        let won = match of.winner {
            Winner::FirstTeam => side == 0,
            Winner::SecondTeam => side == 1,
            Winner::Draw | Winner::Unknown | Winner::Solo => false,
        };
        Some(Self {
            of,
            side,
            won,
            kills: of.humans.iter().map(|human| human.kills).sum(),
        })
    }

    fn takes(&self, filter: &Filter) -> bool {
        filter.runners.takes(self.of.humans.len())
            && filter
                .revision
                .is_none_or(|revision| self.of.play.conditions.revision == Some(revision))
            && filter
                .team_size
                .is_none_or(|size| self.of.play.team_size == size)
    }

    /// Who ran it, whatever their order.
    fn group(&self) -> BTreeSet<u32> {
        self.of
            .humans
            .iter()
            .map(|human| human.player.account_id)
            .collect()
    }

    fn json(&self) -> Value {
        let play = &self.of.play;
        json!({
            "players": self.of.humans.iter().map(|human| named(&human.player)).collect::<Vec<_>>(),
            "time_ms": play.played_ms,
            "kills": self.kills,
            "won": self.won,
            "side": self.side,
            "team_size": play.team_size,
            "party": self.of.humans.len(),
            "revision": play.conditions.revision.map(NonZeroU8::get),
            "gear_level": play.conditions.gear_level.map(|grade| EquipmentLevel::from_grade(grade).number()),
            "ended_at": self.of.ended_at,
        })
    }
}

/// A map's level and the mode actually played. Ported versions have their own levels.
type Board = (u8, u8);

/// A board's two lists.
#[derive(Debug, Default)]
pub(super) struct Lists<'a> {
    /// The playable map ids on this board, including links saved before we pooled weathers.
    map_ids: BTreeSet<MapId>,
    pub(super) fastest: Ranking<'a>,
    pub(super) kills: Ranking<'a>,
}

/// A list: its runs, the best (the record) first, a group's best run once, at most [`RUNS`].
#[derive(Debug, Default)]
pub(super) struct Ranking<'a> {
    pub(super) runs: Vec<Run<'a>>,
    /// Since when the record's group holds the record: the end of their run that took it from
    /// another group (bettering their own record holds it on). `None`: no run, no record.
    pub(super) held_since: Option<u64>,
}

/// `runs` ranked by `key` (the smallest the best).
fn ranked<'a, K: Ord>(mut runs: Vec<Run<'a>>, key: impl Fn(&Run<'a>) -> K) -> Ranking<'a> {
    // The record as the runs took it, one after another: its key, its group and since when.
    runs.sort_by_key(|run| run.of.ended_at);
    let mut record: Option<(K, BTreeSet<u32>, u64)> = None;
    for run in &runs {
        let (beat, group) = (key(run), run.group());
        let since = match &record {
            Some((best, ..)) if *best <= beat => continue,
            Some((_, holder, since)) if *holder == group => *since,
            _ => run.of.ended_at,
        };
        record = Some((beat, group, since));
    }
    runs.sort_by_key(|run| key(run));
    let mut seen = BTreeSet::new();
    Ranking {
        runs: runs
            .into_iter()
            .filter(|run| seen.insert(run.group()))
            .take(RUNS)
            .collect(),
        held_since: record.map(|(.., since)| since),
    }
}

/// Every board's lists of `matches` that `filter` asks for, of the runs
/// whose players `keep` keeps (all of them).
pub(super) fn boards<'a>(
    matches: &'a [BotMatch],
    filter: &Filter,
    keep: &dyn Fn(u32) -> bool,
) -> BTreeMap<Board, Lists<'a>> {
    let mut runs: BTreeMap<Board, Vec<Run<'a>>> = BTreeMap::new();
    for run in matches.iter().filter_map(Run::of) {
        if run.takes(filter) && run.of.humans.iter().all(|human| keep(human.player.account_id)) {
            let Some(map) = MatchMap::of(run.of.map_id) else {
                continue;
            };
            runs.entry((map.map().level, run.of.mode.number()))
                .or_default()
                .push(run);
        }
    }
    runs.into_iter()
        .map(|(board, runs)| {
            let won: Vec<Run> = runs.iter().copied().filter(|run| run.won).collect();
            let lists = Lists {
                map_ids: runs.iter().map(|run| run.of.map_id).collect(),
                // Ties: the earlier.
                fastest: ranked(won, |run| (run.of.play.played_ms, run.of.ended_at)),
                // Ties: the shorter, then the earlier.
                kills: ranked(runs, |run| {
                    (Reverse(run.kills), run.of.play.played_ms, run.of.ended_at)
                }),
            };
            (board, lists)
        })
        .collect()
}

/// The answer: every map of two teams the server's bots play (their order: Play vs
/// Bots'; a match where every player is alone is no [`Run`]), and any other the server offers ([`MatchMap`]) that a kept run
/// was on, each with its two lists (empty: no run yet); the revisions of all
/// runs and every team size a match against bots can have, to filter by. A
/// retired map has no board: its runs are on none.
pub(super) fn answer(
    matches: &[BotMatch],
    filter: &Filter,
    keep: &dyn Fn(u32) -> bool,
    lang: Lang,
) -> Value {
    let mut boards = boards(matches, filter, keep);
    // Visit the menu first, including its empty boards, then other playable maps with runs.
    let mut order = Vec::new();
    for map in session::v026g::pvb::offered_maps().filter(|map| map.mode.sides() == Sides::Teams) {
        let board = (map.level, LobbyMode::Plain(map.mode).number());
        boards.entry(board).or_default().map_ids.insert(map.id);
        order.push(board);
    }
    order.extend(boards.keys().copied());
    let list = |ranking: &Ranking| ranking.runs.iter().map(Run::json).collect::<Vec<_>>();
    let maps: Vec<Value> = order
        .into_iter()
        .filter_map(|board @ (_, mode)| {
            // The first weather takes the whole board, so later ids produce no extra rows.
            let lists = boards.remove(&board)?;
            // Day first, even when the evening variant has a lower dictionary id.
            let map = lists
                .map_ids
                .iter()
                .filter_map(|&id| MatchMap::of(id))
                .map(MatchMap::map)
                .min_by_key(|map| weather::list_place(map.weather))?;
            let mut value = json!({
                "map_id": map.id.get(),
                "map_ids": lists.map_ids.iter().map(|id| id.get()).collect::<Vec<_>>(),
                "fastest": list(&lists.fastest),
                "kills": list(&lists.kills),
                "held_since": {
                    "fastest": lists.fastest.held_since,
                    "kills": lists.kills.held_since,
                },
            });
            super::extend(&mut value, map_fields(map, lang));
            super::extend(&mut value, mode_fields(KeptMode::of_number(mode), lang));
            Some(value)
        })
        .collect();
    let all: Vec<Run> = matches.iter().filter_map(Run::of).collect();
    let revisions: BTreeSet<Reverse<u8>> = all
        .iter()
        .filter_map(|run| run.of.play.conditions.revision)
        .map(|revision| Reverse(revision.get()))
        .collect();
    // Every size a match against bots can have (Play vs Bots' and a room's with bots: the game
    // data's `pvb/sizes`), and any other a run was of.
    let sizes: BTreeSet<u8> = survarium::v026g::lobby::rooms::rules()
        .pvb
        .sizes
        .iter()
        .copied()
        .chain(all.iter().map(|run| run.of.play.team_size))
        .collect();
    json!({
        "runners": filter.runners.name(),
        "revision": filter.revision.map(NonZeroU8::get),
        "team_size": filter.team_size,
        "revisions": revisions.into_iter().map(|Reverse(revision)| revision).collect::<Vec<_>>(),
        "team_sizes": sizes,
        "maps": maps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use session::v026g::persist::history::{BotRunner, Conditions, End, Named, Play};
    use survarium::v026g::maps;

    const MAP: MapId = MapId::new(61);

    fn human(account_id: u32, team: u8, kills: u64) -> BotRunner {
        BotRunner {
            player: Named {
                account_id,
                name: format!("p{account_id}"),
                clan: None,
            },
            team,
            kills,
            whole: true,
        }
    }

    /// A match on [`MAP`] team 0 won by its mode's rule in `played_ms`, of
    /// revision 88, 6 a side.
    fn played(played_ms: u32, ended_at: u64, humans: Vec<BotRunner>) -> BotMatch {
        BotMatch {
            ended_at,
            map_id: MAP,
            mode: KeptMode::Known(LobbyMode::Plain(maps::GameMode::Batteries)),
            winner: Winner::FirstTeam,
            play: Play {
                played_ms,
                end: End::ModeRule,
                team_size: 6,
                conditions: Conditions {
                    revision: NonZeroU8::new(88),
                    gear_level: Some(12),
                },
            },
            humans,
        }
    }

    const SOLO: Filter = Filter {
        runners: Runners::Solo,
        revision: None,
        team_size: None,
    };
    const TEAM: Filter = Filter {
        runners: Runners::Team,
        ..SOLO
    };

    fn times(lists: &Lists) -> (Vec<u32>, Vec<u64>) {
        (
            lists.fastest.runs.iter().map(|run| run.of.play.played_ms).collect(),
            lists.kills.runs.iter().map(|run| run.kills).collect(),
        )
    }

    fn board<'a>(matches: &'a [BotMatch], filter: &Filter) -> Lists<'a> {
        let map = MatchMap::of(MAP).unwrap();
        boards(matches, filter, &|_| true)
            .remove(&(map.map().level, LobbyMode::Plain(map.mode()).number()))
            .unwrap_or_default()
    }

    #[test]
    fn a_run_is_one_side_of_humans_there_all_along_to_its_own_end() {
        let solo = played(300_000, 1, vec![human(1, 0, 20)]);
        assert!(Run::of(&solo).is_some_and(|run| run.won && run.side == 0));
        // By the time limit: its own end too.
        let timed = BotMatch {
            play: Play { end: End::TimeLimit, ..solo.play },
            ..solo.clone()
        };
        assert!(Run::of(&timed).is_some());
        let deserted = BotMatch {
            play: Play { end: End::Deserted, ..solo.play },
            ..solo.clone()
        };
        assert!(Run::of(&deserted).is_none(), "deserted or stalled");
        let late = played(300_000, 1, vec![BotRunner { whole: false, ..human(1, 0, 20) }]);
        assert!(Run::of(&late).is_none(), "joined late, or was away");
        let both_sides = played(300_000, 1, vec![human(1, 0, 20), human(2, 1, 3)]);
        assert!(Run::of(&both_sides).is_none(), "a human on the bots' side");
        let lost = BotMatch {
            winner: Winner::SecondTeam,
            ..solo.clone()
        };
        assert!(Run::of(&lost).is_some_and(|run| !run.won));
        // Team 1's humans won it.
        let other_side = BotMatch {
            winner: Winner::SecondTeam,
            humans: vec![human(1, 1, 9)],
            ..solo.clone()
        };
        assert!(Run::of(&other_side).is_some_and(|run| run.won && run.side == 1));
        let draw = BotMatch {
            winner: Winner::Draw,
            ..solo
        };
        assert!(Run::of(&draw).is_some_and(|run| !run.won));
    }

    #[test]
    fn a_board_ranks_each_player_best_once_wins_by_time_all_by_kills() {
        let lost = BotMatch {
            winner: Winner::SecondTeam,
            ..played(200_000, 5, vec![human(3, 0, 40)])
        };
        let matches = vec![
            played(400_000, 1, vec![human(1, 0, 30)]),
            played(300_000, 2, vec![human(1, 0, 10)]),
            played(350_000, 3, vec![human(2, 0, 30)]),
            lost,
            // A team run: on the Team board alone.
            played(100_000, 4, vec![human(1, 0, 50), human(2, 0, 50)]),
        ];
        // Player 1's faster win once; the loss in Most kills alone; equal
        // kills: the shorter first.
        assert_eq!(
            times(&board(&matches, &SOLO)),
            (vec![300_000, 350_000], vec![40, 30, 30])
        );
        let kills = board(&matches, &SOLO).kills.runs;
        let first: Vec<u32> = kills.iter().map(|run| run.of.humans[0].player.account_id).collect();
        assert_eq!(first, [3, 2, 1], "player 1's 30 kills in 400 s after player 2's in 350 s");
        assert_eq!(times(&board(&matches, &TEAM)), (vec![100_000], vec![100]));
    }

    #[test]
    fn a_group_counts_once_whatever_its_order_and_the_filters_narrow() {
        let mut other = played(500_000, 3, vec![human(2, 0, 1), human(1, 0, 1)]);
        other.play.conditions.revision = NonZeroU8::new(87);
        other.play.team_size = 8;
        let matches = vec![
            played(600_000, 1, vec![human(1, 0, 5), human(2, 0, 5)]),
            other,
            played(700_000, 2, vec![human(1, 0, 5), human(3, 0, 5)]),
        ];
        assert_eq!(times(&board(&matches, &TEAM)).0, [500_000, 700_000]);
        let rev88 = Filter {
            revision: NonZeroU8::new(88),
            ..TEAM
        };
        assert_eq!(times(&board(&matches, &rev88)).0, [600_000, 700_000]);
        let eight = Filter {
            team_size: Some(8),
            ..TEAM
        };
        assert_eq!(times(&board(&matches, &eight)).0, [500_000]);
        // A banned player's runs are on no board.
        let kept = boards(&matches, &TEAM, &|account_id| account_id != 3);
        assert_eq!(kept.values().next().map(|lists| lists.fastest.runs.len()), Some(1));
    }

    #[test]
    fn a_record_is_held_since_its_holder_took_it_from_another() {
        let matches = vec![
            played(400_000, 1, vec![human(1, 0, 10)]),
            played(450_000, 2, vec![human(2, 0, 20)]),
            // Player 1 betters their own record: still theirs since 1.
            played(350_000, 3, vec![human(1, 0, 15)]),
            played(300_000, 4, vec![human(2, 0, 20)]),
            // As many kills as player 2, slower: no record.
            played(360_000, 5, vec![human(3, 0, 20)]),
        ];
        let lists = board(&matches, &SOLO);
        assert_eq!((lists.fastest.held_since, lists.kills.held_since), (Some(4), Some(2)));
        let kept = boards(&matches, &SOLO, &|account_id| account_id != 2);
        let lists = kept.values().next().unwrap();
        assert_eq!((lists.fastest.held_since, lists.kills.held_since), (Some(1), Some(5)));
        assert_eq!(board(&[], &SOLO).fastest.held_since, None);
    }

    #[test]
    fn weathers_share_records_and_each_runner_has_one_personal_best() {
        let evening = MapId::new(63);
        let rain = MapId::new(65);
        let matches = [
            played(300_000, 1, vec![human(1, 0, 30)]),
            BotMatch { map_id: evening, ..played(200_000, 2, vec![human(1, 0, 10)]) },
            BotMatch { map_id: rain, ..played(250_000, 3, vec![human(2, 0, 40)]) },
        ];
        let lists = board(&matches, &SOLO);
        assert_eq!(times(&lists), (vec![200_000, 250_000], vec![40, 30]));
        assert_eq!((lists.fastest.held_since, lists.kills.held_since), (Some(1), Some(3)));
        let answer = answer(&matches, &SOLO, &|_| true, Lang::En);
        let rudnya = &answer["maps"][0];
        assert_eq!(rudnya["map_id"], MAP.get());
        assert_eq!(rudnya["map_ids"], json!([MAP.get(), evening.get(), rain.get()]));
        assert_eq!(rudnya["fastest"][0]["time_ms"], 200_000);
        assert_eq!(rudnya["kills"][0]["kills"], 40);
    }

    /// A board is a map the server offers: a run on one it does not (Cologne
    /// at night, 107: its config kept, its project gone) is on none.
    #[test]
    fn a_map_the_server_does_not_offer_has_no_board() {
        let retired = MapId::new(107);
        assert!(maps::map_mode(retired).is_some() && MatchMap::of(retired).is_none());
        let run = |map_id| BotMatch { map_id, ..played(60_000, 1, vec![human(1, 0, 5)]) };
        let answer = answer(&[run(retired), run(MAP)], &SOLO, &|_| true, Lang::En);
        let boards = answer["maps"].as_array().unwrap();
        let mut seen = BTreeSet::new();
        let offered: Vec<_> = session::v026g::pvb::offered_maps()
            .filter(|map| map.mode.sides() == Sides::Teams)
            .map(|map| (map.level, map.mode.lobby_number()))
            .filter(|&key| seen.insert(key))
            .collect();
        let shown: Vec<_> = boards
            .iter()
            .map(|board| {
                let id = MapId::new(board["map_id"].as_u64().unwrap().try_into().unwrap());
                let map = MatchMap::of(id).unwrap().map();
                (map.level, map.mode.lobby_number())
            })
            .collect();
        assert_eq!(shown, offered, "one board per level and mode in bot menu order");
        assert!(boards.iter().all(|map| map["map"].is_string() && map["map_key"].is_string()));
        assert_eq!(boards[0]["fastest"].as_array().unwrap().len(), 1);
    }
}
