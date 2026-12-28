use super::*;
use crate::v026g::MemoryGameRepository;
use crate::v026g::account::QuestInstance;
use crate::v026g::quests::QUEST_MESSAGE;
use srp_validate::panel::{Line, Said};
use survarium::v026g::lobby::client_model::{Client, Decoded};
use survarium::v026g::lobby::{Level, MissionFacts, MissionPage, PanelSpoke, Reason, ServerId};
use survarium::v026g::item_params::item_params;
use survarium::v026g::modifications::Modifications;
use survarium::v026g::maps::RuleMode;
use survarium::v026g::match_msgs::snapshot;
use survarium::v026g::quests::Quests;

const NOW: u64 = 1_000_000;
const MATCH: u32 = 0x77;

/// The original's pay: the rates of a match's experience, silver and
/// reputation at 1, 100 % and 100 %, the original's kill and no silver for
/// staying to the end (srp's own terms: twice the kill's silver and
/// experience, and 30,000). Every match
/// moves the balance rating, whatever its size (srp's own terms: from four
/// players).
fn terms() -> Terms {
    historical_terms(0)
}

// Reproduce the historic score screens with their original data rows.
// Live matches always take the fixed row in Terms::at.
fn historical_terms(row: usize) -> Terms {
    Terms {
        multipliers: *Dictionary::shared().match_level(row).unwrap(),
        now: NOW,
        experience_rate: 1,
        money_rate: 100,
        reputation_rate: 100,
        score_weights: SCORE_WEIGHTS,
        rated_players: 1,
        kill: pay::KILL,
        finish_silver: 0,
        pvb_min_actions: 0,
        mission_won_min_actions: pay::MISSION_WON_MIN_ACTIONS,
        mission_lost_finish_after_ms: pay::MISSION_LOST_FINISH_AFTER_MS,
        mission_gift: pay::MISSION_GIFT,
        counts: Counts::QuestsAndDailyBonus,
    }
}

/// Counters made with one kit.
fn counters_of(kit: usize, events: &[(usize, u16)]) -> PlayerStatistics {
    let mut statistics = PlayerStatistics::default();
    for &(event, count) in events {
        statistics.events[event][kit] = count;
    }
    statistics
}

/// A player who was in the match to its end.
fn player(place: u8, team: u8, name: &str, statistics: PlayerStatistics) -> PlayerResult {
    PlayerResult {
        place,
        session_id: 100 + u32::from(place),
        account_id: 10 + u32::from(place),
        name: name.to_owned(),
        team,
        driven: false,
        entered: true,
        present_at_end: true,
        left: false,
        time_in_match_ms: 600_000,
        score: snapshot::score(&statistics, &SCORE_WEIGHTS),
        kills: statistics.total(event::KILL) as u16,
        deaths: statistics.total(event::DEATH) as u16,
        longest_killstreak: statistics.longest_killstreak,
        kit_changes: 0,
        round_starts: 0,
        statistics: Some(statistics),
        pay_statistics: None,
        supplies: None,
        weapons: Vec::new(),
        held: None,
        climb: None,
        against_humans: None,
        mission_page: None,
    }
}

/// A battery match team 0 won 3 to 1, vouched for by two clients.
fn result(players: Vec<PlayerResult>) -> MatchResult {
    MatchResult {
        match_id: MATCH,
        replay_id: ReplayId::new(MATCH, std::time::UNIX_EPOCH),
        map_id: survarium::v026g::maps::MapId::new(1),
        mode: GameMode::Batteries,
        twist: None,
        match_level: 0,
        end: MatchEnd::ModeRule,
        winner: Some(0),
        team_points: [3, 1],
        duration_ms: 700_000,
        played_ms: Some(600_000),
        trusted_snapshot_ms: Some(690_000),
        trusted_by: 2,
        players,
        paid_as: PaidAs::Normal,
        story_bonus: 0,
        stashes_found: 0,
    }
}

/// `outcome` as another match's: its id, and the replay id that goes with it.
fn as_match(match_id: u32, outcome: MatchResult) -> MatchResult {
    MatchResult { match_id, replay_id: ReplayId::new(match_id, std::time::UNIX_EPOCH), ..outcome }
}

/// Alice (team 0): three kills, an assist and a death. Bob (team 1): a
/// kill and three deaths.
fn alice_and_bob() -> Vec<PlayerResult> {
    vec![
        player(
            0,
            0,
            "Alice",
            counters_of(
                0,
                &[(event::KILL, 3), (event::ASSIST, 1), (event::DEATH, 1)],
            ),
        ),
        player(
            1,
            1,
            "Bob",
            counters_of(0, &[(event::KILL, 1), (event::DEATH, 3)]),
        ),
    ]
}

/// Experience of an account that has played: past level 0, short of level 1.
const PLAYED: u32 = 251;

/// The accounts of the players, none of them a new player.
fn accounts(players: &[PlayerResult]) -> GameAccounts {
    let store = GameAccounts::new();
    for player in players {
        let account = store.get_or_create(player.account_id, &player.name);
        let mut account = account.locked();
        only_the_pistol(&mut account);
        account.exp_total = PLAYED;
        // The day's three doubled victories are behind it (`bonus`): what
        // the tests below count is a plain match's pay.
        account.extras.bonus = spent_day();
    }
    store
}

/// A daily bonus whose three victories of the day of [`NOW`] are used up.
fn spent_day() -> crate::v026g::extras::DailyBonus {
    crate::v026g::extras::DailyBonus {
        day: 1,
        last_day: crate::v026g::bonus::day_of(NOW),
        wins: [3, 0, 0, 0, 0, 0, 0],
        ..Default::default()
    }
}

/// Of what a new account owns, the TT-33 in weapon slot 1 and its clip
/// only: what the tests below count the wear and the supplies of.
fn only_the_pistol(account: &mut Account) {
    let kept: Vec<u32> = [7, 8]
        .iter()
        .filter_map(|&slot| account.kits[0].slots[slot].map(|held| held.item_id))
        .collect();
    assert_eq!(kept.len(), 2);
    account
        .inventory
        .retain(|item| kept.contains(&item.item_id));
    account.sync_kits();
}

/// Every quest the Scavengers offer a new account rests: none is given.
fn no_new_quests(account: &mut Account) {
    account.quest_cooldowns = Quests::shared()
        .band(1, |_| 0)
        .map(|quest| (quest.id, NOW + 1_000_000))
        .collect();
}

fn account(store: &GameAccounts, account_id: u32) -> Account {
    store.get(account_id).unwrap().locked().clone()
}

/// The silver a reward's drop put in the balance (no drop is gold).
fn dropped_money(reward: &Reward) -> u32 {
    match reward.drop {
        Some(drop) if drop.dict_id == GENERIC_MONEY => drop.count,
        _ => 0,
    }
}

fn columns(full: &FullResult, line: usize) -> (f32, u32, i16, i16) {
    full.components[line].columns[0]
}

#[test]
fn the_winner_and_the_loser_are_paid_by_the_score() {
    let players = alice_and_bob();
    let store = accounts(&players);
    let before = account(&store, 10);
    let report = Results::new()
        .settle(&result(players), &store, &terms(), &mut Rng::new(1))
        .unwrap();

    // Alice: 3 kills at 25 / 3, an assist at 10 / 1, and the fixed part of
    // a match won (82.73 / 122.69): no other score.
    let alice = &report.players[0];
    assert_eq!(alice.player_id, 1);
    assert_eq!(alice.reward.standing, Standing::Finished);
    assert!(alice.reward.won);
    assert_eq!(alice.reward.score, 35);
    assert_eq!(
        alice.full.components[0].name_key,
        "st_statistics_score_kills"
    );
    assert!(alice.full.components[0].show_amount);
    assert_eq!(columns(&alice.full, 0), (3.0, 75, 9, 0));
    assert_eq!(
        alice.full.components[1].name_key,
        "st_statistics_score_help"
    );
    assert_eq!(columns(&alice.full, 1), (1.0, 10, 1, 0));
    assert_eq!(
        alice.full.components[2].name_key,
        "st_statistics_score_game_events"
    );
    assert!(!alice.full.components[2].show_amount);
    assert_eq!(columns(&alice.full, 2), (2.0, 82, 122, 0));
    // The other kits were not used: nothing in their columns.
    for component in &alice.full.components {
        assert_eq!(component.columns[1], (0.0, 0, 0, 0));
        assert_eq!(component.columns[2], (0.0, 0, 0, 0));
    }
    assert_eq!((alice.reward.experience, alice.reward.money), (132, 167));
    // No quest faction: no reputation.
    assert_eq!(
        (alice.reward.reputation_faction, alice.reward.reputation),
        (0, 0)
    );
    assert_eq!(alice.full.faction, 0);
    assert_eq!(alice.full.play_seconds, [600, 0, 0]);

    let after = account(&store, 10);
    let silver = dropped_money(&alice.reward);
    assert_eq!(after.exp_total, before.exp_total + 132);
    assert_eq!(after.generic_money, before.generic_money + 167 + silver);

    // Bob: a kill, and half the fixed part for a match lost and played to
    // its end (41.37 / 61.35).
    let bob = &report.players[1];
    assert!(!bob.reward.won);
    assert_eq!(columns(&bob.full, 0), (1.0, 25, 3, 0));
    assert_eq!(columns(&bob.full, 1), (0.0, 0, 0, 0));
    assert_eq!(columns(&bob.full, 2), (1.0, 41, 61, 0));
    assert_eq!((bob.reward.experience, bob.reward.money), (64, 66));

    // The screen.
    let stats = &report.stats;
    assert_eq!(stats.match_id, MATCH);
    assert_eq!(stats.winner_team, 0);
    assert_eq!(stats.team_scores, [3, 1]);
    assert_eq!(stats.team_params, [1, 1]);
    assert_eq!(stats.game_mode, RuleMode::Batteries.number());
    assert_eq!(stats.best_player.name, "Alice");
    assert_eq!(stats.best_player_score, 35);
    // Nobody fired, helped or found anything the counters show.
    assert_eq!(stats.best_shooter, TitleHolder::default());
    assert_eq!(stats.best_explorer, TitleHolder::default());
    assert_eq!(stats.rows.len(), 2);
    let row = &stats.rows[1];
    assert_eq!(
        (
            row.name.as_str(),
            row.player_id,
            row.score,
            row.kills,
            row.deaths,
            row.team
        ),
        ("Bob", 2, 10, 1, 3, 1)
    );
}

#[test]
fn a_draw_pays_no_win() {
    let players = alice_and_bob();
    let store = accounts(&players);
    let mut result = result(players);
    result.winner = Some(DRAW);
    result.team_points = [2, 2];
    let report = Results::new()
        .settle(&result, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    assert_eq!(report.stats.winner_team, DRAW);
    for player in &report.players {
        assert!(!player.reward.won);
        // The fixed part of a match not won.
        assert_eq!(columns(&player.full, 2), (1.0, 41, 61, 0));
    }
    assert_eq!(report.players[0].reward.experience, 9 + 1 + 61);
}

#[test]
fn the_lowest_who_scored_thirty_get_eighty_percent_of_the_median() {
    // Silver of the rows: 12 kills won 300 + 82, 10 won 250 + 82, 9 won
    // 225 + 82, 3 lost 75 + 41, 1 lost 25 + 41. The median is 307: the
    // floor is 245.
    let kills = |place: u8, team: u8, kills: u16| {
        player(
            place,
            team,
            &format!("P{place}"),
            counters_of(0, &[(event::KILL, kills)]),
        )
    };
    let players = vec![
        kills(0, 0, 12),
        kills(1, 0, 10),
        kills(2, 0, 9),
        kills(3, 1, 3),
        kills(4, 1, 1),
    ];
    let store = accounts(&players);
    let report = Results::new()
        .settle(&result(players), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    let money = |place: usize| report.players[place].reward.money;
    assert_eq!((money(0), money(1), money(2)), (382, 332, 307));
    // Score 30: the rest of the floor in its activity cell, 41 + 129.
    let low = &report.players[3];
    assert_eq!(low.reward.score, 30);
    assert_eq!(columns(&low.full, 0), (3.0, 75, 9, 0));
    assert_eq!(columns(&low.full, 2), (1.0, 170, 61, 0));
    assert_eq!(low.reward.money, 245);
    // Score 10: under the floor's score, paid as it was.
    assert_eq!(report.players[4].reward.score, 10);
    assert_eq!(money(4), 66);
}

#[test]
fn the_base_row_multiplies_the_rewards() {
    let players = alice_and_bob();
    let store = accounts(&players);
    let mut result = result(players);
    // Level 2: money 2, experience and reputation 1.05.
    result.match_level = 2;
    let report = Results::new()
        .settle(&result, &store, &historical_terms(2), &mut Rng::new(1))
        .unwrap();
    // Each cell is multiplied and then rounded down: 75 silver becomes
    // 150, 9 experience 9.45; 82.73 silver 165.46, 122.69 experience
    // 128.8.
    assert_eq!(columns(&report.players[0].full, 0), (3.0, 150, 9, 0));
    assert_eq!(columns(&report.players[0].full, 1), (1.0, 20, 1, 0));
    assert_eq!(columns(&report.players[0].full, 2), (2.0, 165, 128, 0));
}

/// A player of team 0 with a quest faction and the counters of a
/// results screen: `kills`, `assists` and an other score of `brought`
/// hundredths of event 6 (a battery's delivery share and progress) × 5.
fn screen_match(
    level: u16,
    kills: u16,
    assists: u16,
    brought: u16,
) -> (GameAccounts, MatchResult) {
    let players = vec![
        player(
            0,
            0,
            "Alice",
            counters_of(
                0,
                &[
                    (event::KILL, kills),
                    (event::ASSIST, assists),
                    (event::DEATH, 9),
                    (event::BRING_VICTORY_ITEM, brought),
                ],
            ),
        ),
        player(1, 1, "Bob", PlayerStatistics::default()),
    ];
    let store = accounts(&players);
    {
        let alice = store.get(10).unwrap();
        let mut alice = alice.locked();
        alice.quest_faction = 1;
        no_new_quests(&mut alice);
    }
    let mut result = result(players);
    result.match_level = level;
    (store, result)
}

/// The owner's second screen (LIKELY 0.27): match level 15, a win, score
/// 289 with 19 kills and 8 helps, premium, no daily bonus. All three rows
/// and the totals come out but for the premium block (5353 / 189 / 28 on
/// the screen), which is empty: there is no premium account, its half is
/// in srp's rates (`pay::DEFAULT_MONEY_RATE`), not these.
#[test]
fn the_second_screen_comes_out() {
    // The other score, 59: 1180 hundredths of event 6 at its weight 5
    // (matched as two artefacts and five and a half batteries while an
    // artefact weighed 2).
    let (store, result) = screen_match(15, 19, 8, 1180);
    assert_eq!(result.players[0].score, 289);
    let report = Results::new()
        .settle(&result, &store, &historical_terms(15), &mut Rng::new(1))
        .unwrap();
    let alice = &report.players[0];
    assert_eq!(alice.reward.score, 289);
    assert_eq!(columns(&alice.full, 0), (19.0, 4830, 96, 32));
    assert_eq!(columns(&alice.full, 1), (8.0, 813, 13, 13));
    let (_, money, experience, reputation) = columns(&alice.full, 2);
    assert_eq!((money, experience, reputation), (5064, 270, 11));
    assert_eq!(alice.full.daily, lobby::BonusBlock::default());
    assert_eq!(
        (alice.full.quest_money, alice.full.quest_reputation),
        (0, 0)
    );
    // The screen's money total, 9784, is these 10707 and its premium's 5353
    // less the 6276 its autobuy and repair spent: the client takes them off
    // itself.
    assert_eq!(
        (
            alice.reward.money,
            alice.reward.experience,
            alice.reward.reputation
        ),
        (10_707, 379, 56)
    );
    assert_eq!(10_707 + 5_353 - 6_276, 9_784);
}

/// The owner's first screen (0.26): match level 1, a win, score 223 with
/// 17 kills and 4 helps, premium, one of the day's doubled victories. The
/// help and activity rows come out; the kills row cannot (seven of its
/// kills were of the full kind and ten of a lesser one, cause unknown:
/// `pay::LESSER_KILL`), and with it the totals' experience and silver. The
/// totals' shape does: the rows and the rows' experience and reputation
/// once more; the screen's premium half of the rows is in srp's rates.
#[test]
fn the_first_screen_comes_out_but_for_its_kills() {
    // The other score, 33: 660 hundredths of event 6 at its weight 5
    // (matched as four artefacts and two and a half batteries while an
    // artefact weighed 2).
    let (store, result) = screen_match(1, 17, 4, 660);
    assert_eq!(result.players[0].score, 223);
    // Her first victory of the day.
    store.get(10).unwrap().locked().extras.bonus = Default::default();
    let report = Results::new()
        .settle(&result, &store, &historical_terms(1), &mut Rng::new(1))
        .unwrap();
    let alice = &report.players[0];
    assert_eq!(columns(&alice.full, 1), (4.0, 58, 4, 4));
    let (_, money, experience, reputation) = columns(&alice.full, 2);
    assert_eq!((money, experience, reputation), (463, 143, 5));
    // 17 kills of the full kind: 624.75, 51, 17 (the screen: 551, 41, 17).
    assert_eq!(columns(&alice.full, 0), (17.0, 624, 51, 17));
    let base = (624 + 58 + 463, 51 + 4 + 143, 17 + 4 + 5);
    // The reputation is the screen's: 26, +26 daily (and +13 premium, 65).
    assert_eq!(base.2, 26);
    assert!(alice.reward.daily_bonus);
    assert_eq!(
        alice.full.daily.columns[0],
        BonusColumn {
            money: 0,
            experience: 198,
            reputation: 26,
            bonus_money: 0,
            bonus_experience: 100,
            bonus_reputation: 100,
        }
    );
    assert_eq!(
        (
            alice.reward.money,
            alice.reward.experience,
            alice.reward.reputation
        ),
        (base.0, base.1 + 198, 52)
    );
    // The history keeps the play's own: the rows, not the daily second pay.
    assert_eq!(alice.reward.daily_experience, 198);
    assert_eq!(alice.reward.played_experience(), base.1);
}

/// srp's own terms (the owner's of 2026-11-13): a kill pays 50 silver and 6
/// experience before the rates, and every player who stays to the end gets
/// 30,000 silver more, flat, in its activity cell; one who left gets none.
#[test]
fn a_finisher_gets_thirty_thousand_and_twice_a_kill_and_one_who_left_does_not() {
    let mut players = alice_and_bob();
    let mut carol = player(2, 0, "Carol", counters_of(0, &[(event::KILL, 1)]));
    carol.present_at_end = false;
    carol.left = true;
    players.push(carol);
    let store = accounts(&players);
    let own = Terms {
        kill: pay::SRP_KILL,
        finish_silver: pay::FINISH_SILVER,
        ..terms()
    };
    let report = Results::new()
        .settle(&result(players), &store, &own, &mut Rng::new(1))
        .unwrap();
    // Alice: 3 kills at 50 / 6, an assist at 10 / 1, the fixed part of a
    // match won (82.73 / 122.69) and the 30,000.
    let alice = &report.players[0];
    assert_eq!(columns(&alice.full, 0), (3.0, 150, 18, 0));
    assert_eq!(columns(&alice.full, 2), (2.0, 82 + 30_000, 122, 0));
    assert_eq!(
        (alice.reward.experience, alice.reward.money),
        (141, 150 + 10 + 82 + 30_000)
    );
    // Bob lost: a kill, half the fixed part, and the same 30,000.
    let bob = &report.players[1];
    assert_eq!(columns(&bob.full, 0), (1.0, 50, 6, 0));
    assert_eq!(columns(&bob.full, 2), (1.0, 41 + 30_000, 61, 0));
    assert_eq!(bob.reward.money, 50 + 41 + 30_000);
    // Carol left: her kill, nothing more.
    let carol = &report.players[2];
    assert_eq!(carol.reward.standing, Standing::Left);
    assert_eq!(columns(&carol.full, 0), (1.0, 50, 6, 0));
    assert_eq!(columns(&carol.full, 2), (0.0, 0, 0, 0));
    assert_eq!((carol.reward.experience, carol.reward.money), (6, 50));
}

#[test]
fn one_who_came_late_moves_the_balance_rating_by_its_share_of_the_match() {
    // Three against two for the whole match, team 0 the winner.
    let whole = |players: Vec<PlayerResult>| {
        let store = accounts(&players);
        Results::new()
            .settle(&result(players), &store, &terms(), &mut Rng::new(1))
            .unwrap();
        store
    };
    let from_the_start = whole(three_and_two());
    // The same, but Erin (team 0) came for the last tenth of it: two
    // against two for most of it, so the win says more of Alice, and
    // little of Erin.
    let mut players = three_and_two();
    players[4].time_in_match_ms /= 10;
    let late = whole(players);
    let alice = |store: &GameAccounts| account(store, 10).balance.rating;
    let erin = |store: &GameAccounts| account(store, 14).balance.rating;
    assert!(alice(&late) > alice(&from_the_start));
    assert!(erin(&late) > 0 && erin(&late) * 5 < alice(&late));
    assert_eq!(erin(&from_the_start), alice(&from_the_start));
    // The match is one more of hers all the same.
    assert_eq!(account(&late, 14).balance.matches, 1);
}

#[test]
fn one_who_left_gets_no_finish_bonus_and_no_drop() {
    // Carol left the winning team early; Dave's game never got in.
    let mut players = alice_and_bob();
    let mut carol = player(2, 0, "Carol", counters_of(0, &[(event::KILL, 1)]));
    carol.present_at_end = false;
    carol.left = true;
    carol.time_in_match_ms = 90_000;
    let mut dave = player(3, 1, "Dave", PlayerStatistics::default());
    dave.entered = false;
    dave.present_at_end = false;
    dave.time_in_match_ms = 0;
    dave.statistics = None;
    players.extend([carol, dave]);
    let store = accounts(&players);
    let dave_before = account(&store, 13);
    // New players: a drop for each who stayed.
    for id in 10..14 {
        store.get(id).unwrap().locked().exp_total = 0;
    }
    let dave_before = Account {
        exp_total: 0,
        ..dave_before
    };
    let report = Results::new()
        .settle(&result(players), &store, &terms(), &mut Rng::new(9))
        .unwrap();

    let carol = &report.players[2].reward;
    assert_eq!(carol.standing, Standing::Left);
    // Its team won, and it left early: its kill, and nothing of the
    // activity row's fixed part.
    assert!(carol.won);
    assert_eq!(columns(&report.players[2].full, 0), (1.0, 25, 3, 0));
    assert_eq!(columns(&report.players[2].full, 2), (0.0, 0, 0, 0));
    assert_eq!((carol.experience, carol.money), (3, 25));
    assert_eq!(carol.drop, None);
    assert_eq!(carol.drop_chance, 0.0);
    assert_eq!(report.players[2].full.dropped, None);
    assert_eq!(report.players[2].full.play_seconds, [90, 0, 0]);

    let dave = &report.players[3];
    assert_eq!(dave.reward.standing, Standing::Absent);
    assert_eq!(
        dave.reward,
        Reward {
            standing: Standing::Absent,
            ..Reward::default()
        }
    );
    assert_eq!(account(&store, 13), dave_before);
    // It is still a row of the screen, and gets one.
    assert_eq!(report.stats.rows.len(), 4);
    assert!(report.stats_screen(13).unwrap().is_ok());

    // Those who stayed found something: a drop card's item, whole.
    for index in [0, 1] {
        let reward = &report.players[index].reward;
        let drop = reward.drop.unwrap();
        assert_eq!(reward.drop_chance, 1.0);
        let owner = account(&store, 10 + index as u32);
        let item = owner.item(drop.item_id).unwrap();
        assert_eq!(
            (item.dict_id, item.condition_or_stack),
            (drop.dict_id, FULL_CONDITION)
        );
        let shown = report.players[index].full.dropped.as_ref().unwrap();
        assert_eq!((shown.item_id, shown.dict_id), (drop.item_id, drop.dict_id));
        assert_eq!(
            report.players[index].full.drop_chances,
            [1.0, 0.0, 0.0, 0.0]
        );
    }
    // Teams of two and two: the leaver counts in its team's average.
    assert_eq!(report.stats.team_params, [2, 2]);
}

/// Bob left the match by his own word (place 1: a kill, three deaths) and
/// came into it again as a new place (place 2), fresh: only that place is
/// his, settled once; the one he left counts for nothing (the owner's of
/// 2026-10-19).
#[test]
fn one_who_left_and_came_again_is_settled_once_by_its_latest_place() {
    let mut players = alice_and_bob();
    players[1].present_at_end = false;
    players[1].left = true;
    players[1].time_in_match_ms = 200_000;
    let mut again = player(2, 1, "Bob", PlayerStatistics::default());
    again.account_id = players[1].account_id;
    again.session_id = players[1].session_id;
    again.time_in_match_ms = 300_000;
    players.push(again);
    let store = accounts(&players);
    let before = account(&store, 11);
    let result = result(players);
    let latest = result.latest_places();
    assert_eq!(
        latest
            .players
            .iter()
            .map(|player| (player.place, player.account_id))
            .collect::<Vec<_>>(),
        [(0, 10), (2, 11)]
    );
    let report = Results::new()
        .settle(&result, &store, &terms(), &mut Rng::new(1))
        .unwrap();

    // One report and one row of the screen each.
    assert_eq!(report.players.len(), 2);
    assert_eq!(report.stats.rows.len(), 2);
    assert_eq!(report.index_of(11), Some(1));
    let bob = &report.players[1];
    assert_eq!(bob.player_id, 3);
    // His latest place stayed to the end and lost: no kill of the place he
    // left, and the fixed part of a match lost to its end, once.
    assert_eq!(bob.reward.standing, Standing::Finished);
    assert_eq!(columns(&bob.full, 0), (0.0, 0, 0, 0));
    assert_eq!(columns(&bob.full, 2), (1.0, 41, 61, 0));
    assert_eq!((bob.reward.experience, bob.reward.money), (61, 41));
    let after = account(&store, 11);
    assert_eq!(after.exp_total, before.exp_total + bob.reward.experience);
    assert_eq!(after.balance.matches, 1);
    assert_eq!(report.stats.team_params, [1, 1]);
}

#[test]
fn a_solo_match_pays_in_full() {
    let players = vec![player(
        0,
        0,
        "Alice",
        // Two artefacts, the first into an empty slot (event 5 and 16),
        // the second with every slot full (event 5 alone).
        counters_of(
            0,
            &[(event::ARTEFACT, 2), (event::WINNING_TEAM_VI_BONUS, 1)],
        ),
    )];
    let store = accounts(&players);
    let mut result = result(players);
    result.trusted_by = 1;
    let report = Results::new()
        .settle(&result, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    let alice = &report.players[0];
    assert!(alice.reward.won);
    // The two artefacts are 15 + 5 points of other score (140.8 silver,
    // 12.3 experience) on the fixed part of a match won.
    assert_eq!(alice.reward.score, 20);
    assert_eq!(columns(&alice.full, 2), (5.0, 223, 135, 0));
    assert_eq!(alice.reward.experience, 135);
    assert_eq!(report.stats.rows.len(), 1);
    assert_eq!(report.stats.best_explorer.name, "Alice");
    assert_eq!(report.stats.explorer_artefacts, 2);
}

#[test]
fn experience_reaches_levels_and_they_pay() {
    let players = alice_and_bob();
    let store = accounts(&players);
    store.get(10).unwrap().locked().exp_total = 400;
    let before = account(&store, 10);
    let report = Results::new()
        .settle(&result(players), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    let reward = &report.players[0].reward;
    // 400 + 132 is past the 500 of level 1, which paid 100 gold: nothing
    // now, but its skill point.
    assert_eq!(reward.levels, [1]);
    assert_eq!(reward.level_money, 0);
    let after = account(&store, 10);
    assert_eq!(after.level(), 1);
    assert_eq!(after.free_skill_points(), 1);
    let silver = dropped_money(reward);
    assert_eq!(
        after.generic_money,
        before.generic_money + 167 + silver
    );
    // Bob reached none.
    assert!(report.players[1].reward.levels.is_empty());
    // Level 2 pays silver.
    let mut account = Account::new("Eve");
    assert_eq!(pay_levels(&mut account, 1250), (vec![1, 2], 500));
    // Level 100 still gives no silver. Levels 101–104 pay the usual
    // maximum, with the fifth step again giving just a skill point.
    let mut account = Account::new("Eve");
    account.exp_total = 1_287_499;
    assert_eq!(account.level(), 99);
    let silver = account.generic_money;
    assert_eq!(pay_levels(&mut account, 1), (vec![100], 0));
    assert_eq!(pay_levels(&mut account, 1_000_000), (vec![101, 102, 103], 15_000));
    assert_eq!(pay_levels(&mut account, 8_165_750), (vec![104, 105], 5_000));
    assert_eq!(account.free_skill_points(), 105);
    assert_eq!(pay_levels(&mut account, u32::MAX), (vec![], 0));
    assert_eq!(account.generic_money, silver + 20_000);
}

#[test]
fn a_quest_the_match_meets_is_paid_and_reputation_goes_to_the_quest_faction() {
    let quests = Quests::shared();
    let players = alice_and_bob();
    let store = accounts(&players);
    // Alice takes the Scavengers' quests and holds their first: win with
    // the base not robbed.
    let quest = quests.quest(10101).unwrap();
    {
        let alice = store.get(10).unwrap();
        let mut alice = alice.locked();
        quests::choose_faction(&mut alice, 1).unwrap();
        alice.quests.push(QuestInstance {
            instance_id: 50,
            quest_id: quest.id,
            games: 0,
            expires_at: NOW + 10_000,
        });
        alice.next_quest_instance = 51;
        // Six points short of the Scavengers' level 1.
        alice.add_reputation(1, 94);
    }
    let before = account(&store, 10);
    let report = Results::new()
        .settle(&result(players), &store, &terms(), &mut Rng::new(5))
        .unwrap();
    let alice = &report.players[0];
    // The rows' reputation (3 kills, an assist, 2.46 of the activity),
    // with the faction chosen.
    assert_eq!(alice.reward.reputation_faction, 1);
    assert_eq!(alice.reward.reputation, 6);
    assert_eq!(columns(&alice.full, 0), (3.0, 75, 9, 3));
    assert_eq!(columns(&alice.full, 1), (1.0, 10, 1, 1));
    assert_eq!(columns(&alice.full, 2), (2.0, 82, 122, 2));
    assert_eq!(alice.full.faction, 1);
    // The quest.
    assert!(alice.reward.quest_money >= quest.money);
    assert_eq!(alice.full.quest_money, alice.reward.quest_money);
    let points: u32 = alice
        .reward
        .quest_reputation
        .iter()
        .filter(|&&(faction, _)| faction == 1)
        .map(|&(_, points)| points)
        .sum();
    assert!(points >= quest.reputation[0].1);
    assert_eq!(u32::from(alice.full.quest_reputation), points);
    assert!(
        alice
            .notices
            .contains(&(QUEST_MESSAGE, "#q![50][10101]".to_owned()))
    );
    // 100 points with the Scavengers is their level 1.
    assert_eq!(alice.reward.reputation_levels, [1]);
    assert!(
        alice
            .notices
            .contains(&(REPUTATION_LEVEL_MESSAGE, "#ru[1:1]".to_owned()))
    );
    let after = account(&store, 10);
    assert_eq!(after.reputation(1), 94 + 6 + points);
    let silver = dropped_money(&alice.reward);
    assert_eq!(
        after.generic_money,
        before.generic_money + 167 + alice.reward.quest_money + silver
    );
    assert!(after.quests.iter().all(|held| held.quest_id != 10101));
    // Bob lost: his quests, had he any, are not met; he has no faction.
    assert_eq!(report.players[1].reward.quest_money, 0);
    assert_eq!(report.players[1].reward.reputation, 0);
}

/// A quest's award is multiplied by the level of the match it was
/// completed in, and its reputation doubled in one of the day's doubled
/// victories.
#[test]
fn a_quests_award_is_independent_of_equipment() {
    let quests = Quests::shared();
    let quest = quests.quest(10101).unwrap();
    let settle = |level: u16, fresh_day: bool| {
        let players = alice_and_bob();
        let store = accounts(&players);
        {
            let alice = store.get(10).unwrap();
            let mut alice = alice.locked();
            quests::choose_faction(&mut alice, 1).unwrap();
            alice.quests.push(QuestInstance {
                instance_id: 50,
                quest_id: quest.id,
                games: 0,
                expires_at: NOW + 10_000,
            });
            alice.next_quest_instance = 51;
            no_new_quests(&mut alice);
            if fresh_day {
                alice.extras.bonus = Default::default();
            }
        }
        let mut result = result(players);
        result.match_level = level;
        let report = Results::new()
            .settle(&result, &store, &terms(), &mut Rng::new(5))
            .unwrap();
        let reward = report.players[0].reward.clone();
        assert_eq!(reward.daily_bonus, fresh_day);
        let points: u32 = reward
            .quest_reputation
            .iter()
            .filter(|&&(faction, _)| faction == 1)
            .map(|&(_, points)| points)
            .sum();
        assert_eq!(u32::from(report.players[0].full.quest_reputation), points);
        assert_eq!(report.players[0].full.quest_money, reward.quest_money);
        (reward.quest_money, points)
    };
    let (money, points) = (quest.money, quest.reputation[0].1);
    assert_eq!(settle(0, false), (money, points));
    let plain = (money, points);
    assert_eq!(settle(2, false), plain);
    assert_eq!(settle(15, false), plain);
    assert_eq!(settle(2, true), (money, 2 * points));
    assert_eq!(settle(0, true), (money, 2 * points));
}

#[test]
fn the_quest_numbers_come_from_the_counters() {
    let terms = terms();
    let mut alice = player(
        0,
        0,
        "Alice",
        counters_of(
            1,
            &[
                (event::KILL, 7),
                (event::DEATH, 2),
                (event::HEADSHOT_KILL, 3),
                (event::MELEE_KILL, 1),
                (GRENADE_KILL, 2),
                (ENTRAP_ENEMY, 4),
                (event::BULLET_FIRE, 200),
                (event::BULLET_HIT, 50),
                (event::ARTEFACT, 5),
                // Five batteries put into the container; two of them found
                // and carried by Alice alone.
                (event::PUT_VICTORY_ITEM_IN_CONTAINER, 5),
                (event::SOLO_DELIVERY, 2),
                // Two and a half batteries' worth of credit for stolen
                // ones; one of them put into the container by Alice.
                (event::STEAL_VICTORY_ITEM, 250),
                (event::STOLEN_AND_DELIVERED, 1),
            ],
        ),
    );
    alice.longest_killstreak = 4;
    let bob = player(1, 1, "Bob", PlayerStatistics::default());
    let result = result(vec![alice, bob]);
    let shared = Shared::of(&result, &terms);
    assert_eq!(
        shared.quest_stats(&result.players[0]),
        QuestStats {
            won: true,
            kills: 7,
            deaths: 2,
            headshots: 3,
            max_killstreak: 4,
            grenade_kills: 2,
            melee_kills: 1,
            trapped: 4,
            shots: 200,
            hits: 50,
            artefacts: 5,
            delivered: 2,
            stolen: 1,
            team_batteries: 3,
            base_robbed: false,
            battery_mode: true,
        }
    );
    // Alice stole from Bob's base.
    let bob = shared.quest_stats(&result.players[1]);
    assert!(bob.base_robbed);
    assert!(!bob.won);
    assert_eq!(bob.team_batteries, 1);
    // Tickets are no batteries.
    let mut deathmatch = result.clone();
    deathmatch.mode = GameMode::TeamDeathmatch;
    let shared = Shared::of(&deathmatch, &terms);
    let alice = shared.quest_stats(&deathmatch.players[0]);
    assert_eq!(alice.team_batteries, 0);
    assert!(!alice.battery_mode);
    // Nor are Research's points, and no base is robbed there.
    let mut research = result.clone();
    research.mode = GameMode::Research;
    let shared = Shared::of(&research, &terms);
    let alice = shared.quest_stats(&research.players[0]);
    assert_eq!(alice.team_batteries, 0);
    assert!(!alice.battery_mode);
    assert!(!shared.quest_stats(&research.players[1]).base_robbed);
    // Nor are Artifact Hunt's artefacts, though its rule counts a delivery
    // in a battery's put event (20) and its shares in event 6.
    let mut hunt = result.clone();
    hunt.mode = GameMode::ArtefactHunt;
    let shared = Shared::of(&hunt, &terms);
    let alice = shared.quest_stats(&hunt.players[0]);
    assert_eq!(alice.team_batteries, 0);
    assert!(!alice.battery_mode);
    assert!(!shared.quest_stats(&hunt.players[1]).base_robbed);
}

/// A Research match (mode 5) team 0 won 100 to 64: Alice captured units
/// worth fifteen whole captures (more than a map has batteries),
/// neutralised one and killed two invaders.
fn research_match(mode: GameMode, weights: &[f32; EVENTS]) -> (GameAccounts, MatchResult) {
    let mut alice = player(
        0,
        0,
        "Alice",
        counters_of(
            0,
            &[
                (event::RESEARCH_CAPTURE, 1500),
                (event::RESEARCH_NEUTRALISE, 100),
                (event::KILL_INVADER, 2),
            ],
        ),
    );
    alice.score = snapshot::score(alice.statistics.as_ref().unwrap(), weights);
    let players = vec![alice, player(1, 1, "Bob", PlayerStatistics::default())];
    let store = accounts(&players);
    let mut result = result(players);
    result.mode = mode;
    result.team_points = [100, 64];
    (store, result)
}

#[test]
fn a_research_match_pays_its_captures_by_research_weights_uncapped() {
    let research_weights = static_info::score_weights(RuleMode::Research);
    // The score the match server sent and counted: 15 × 30 + 30 + 2 × 10.
    let (store, result) = research_match(GameMode::Research, &research_weights);
    assert_eq!(result.players[0].score, 500);
    let report = Results::new()
        .settle(&result, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    let alice = &report.players[0];
    assert!(alice.reward.won);
    assert_eq!(alice.reward.score, 500);
    assert_eq!(report.stats.game_mode, RuleMode::Research.number());
    assert_eq!(
        (report.stats.winner_team, report.stats.team_scores),
        (0, [100, 64])
    );
    // The activity row: the 18 events and the fixed part of a win.
    let activity = columns(&alice.full, 2);
    assert_eq!(activity.0, 20.0);
    // As a match whose terms weigh so pays it: all fifteen captures, at
    // Research's weights and not the batteries'.
    let (store, plain) = research_match(GameMode::Batteries, &research_weights);
    let weighed = Terms {
        score_weights: research_weights,
        ..terms()
    };
    let as_weighed = Results::new()
        .settle(&plain, &store, &weighed, &mut Rng::new(1))
        .unwrap();
    assert_eq!(columns(&as_weighed.players[0].full, 2), activity);
    let (store, batteries) = research_match(GameMode::Batteries, &SCORE_WEIGHTS);
    let at_battery_weights = Results::new()
        .settle(&batteries, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    assert!(columns(&at_battery_weights.players[0].full, 2).1 < activity.1);
}

/// A weapon or an armour piece: what has a condition to lose.
fn is_gear(dict_id: u16) -> bool {
    survarium::v026g::modifications::item_mods(dict_id).is_some_and(|mods| mods.modifications != 0)
}

/// Every finisher finds a drop card's item (the owner's of 2026-11-04):
/// a weapon, an armour piece or a cosmetic, whole, never money or a
/// stack; the screen shows 100 % as the first part, whatever the
/// batteries.
#[test]
fn a_finisher_always_finds_a_drop_cards_item() {
    let players = alice_and_bob();
    let settle = |seed: u64| {
        let store = accounts(&players);
        let before = account(&store, 10);
        let report = Results::new()
            .settle(&result(players.clone()), &store, &terms(), &mut Rng::new(seed))
            .unwrap();
        (report, before, account(&store, 10))
    };
    let (mut gear, mut cosmetic) = (0, 0);
    for seed in 1..=60 {
        let (report, before, after) = settle(seed);
        // The same seed, the same match.
        assert_eq!(*settle(seed).0, *report);
        let alice = &report.players[0];
        assert_eq!(alice.full.drop_chances, [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(alice.reward.drop_chance, 1.0);
        let drop = alice.reward.drop.expect("always a drop");
        assert!(!Dictionary::shared().is_stack(drop.dict_id), "{drop:?}");
        let item = after.item(drop.item_id).unwrap();
        assert_eq!(item.condition_or_stack, FULL_CONDITION);
        let rank = crate::v026g::items_rules::rank(item);
        assert_eq!(usize::from(alice.full.drop_rarity), rank);
        let shown = alice.full.dropped.as_ref().unwrap();
        assert_eq!((shown.dict_id, shown.condition_or_stack), (drop.dict_id, FULL_CONDITION));
        assert_eq!(after.inventory.len(), before.inventory.len() + 1);
        assert_eq!(after.generic_money, before.generic_money + alice.reward.money);
        if is_gear(drop.dict_id) {
            gear += 1;
        } else {
            cosmetic += 1;
            assert_eq!(rank, 0);
        }
    }
    assert!(gear > 20 && cosmetic > 10, "{gear} gear, {cosmetic} cosmetics");

    // The parts are sent as the client reads them: four f32 at the end of
    // the screen.
    let (report, _, _) = settle(1);
    let message = report.stats_screen(10).unwrap().unwrap();
    let body = message.body();
    let sent: Vec<f32> = body[body.len() - 16..]
        .chunks(4)
        .map(|bytes| f32::from_le_bytes(bytes.try_into().unwrap()))
        .collect();
    assert_eq!(sent, [1.0, 0.0, 0.0, 0.0]);
}

#[test]
fn a_stack_dropped_goes_onto_the_stack_owned() {
    let mut account = Account::new("Alice");
    let card = Dictionary::shared()
        .item_named("drop_card")
        .unwrap()
        .dict_id;
    let rolled = drops::Drop {
        dict_id: card,
        count: 2,
        rarity: 0,
    };
    let mut rng = Rng::new(1);
    let (first, shown) = give_drop(&mut account, &rolled, &mut rng);
    assert_eq!(shown, ItemDescr::plain(first.item_id, card, 2));
    let (second, shown) = give_drop(&mut account, &rolled, &mut rng);
    assert_eq!(second.item_id, first.item_id);
    // The message carries what dropped, the inventory the sum.
    assert_eq!(shown.condition_or_stack, 2);
    assert_eq!(account.item(first.item_id).unwrap().condition_or_stack, 4);
}

/// Alice's kit 0 with `own` modifications on its items: its TT-33's, then
/// an AK-74M's in the second weapon slot, a Black Market jacket's and
/// trousers' (the kit's slots 10, 2 and 4); an empty list puts no item on.
fn kit_with(store: &GameAccounts, own: [&[u32]; 4]) {
    let held = |ids: &[u32]| ids.iter().map(|&id| (id, false)).collect::<Vec<_>>();
    let alice = store.get(10).unwrap();
    let mut alice = alice.locked();
    let tt = alice.kits[0].slots[7].unwrap().item_id;
    alice.item_mut(tt).unwrap().modifications = held(own[0]);
    for (name, slot, ids) in [("ak_74m", 10, own[1]), ("bm_torso_4", 2, own[2]), ("bm_legs_4", 4, own[3])] {
        if ids.is_empty() {
            continue;
        }
        let dict_id = Dictionary::shared().item_named(name).unwrap().dict_id;
        let item = alice.add_item(dict_id, survarium::v026g::lobby::FULL_CONDITION);
        alice.item_mut(item).unwrap().modifications = held(ids);
        alice.kits[0].slots[slot] = Some(crate::v026g::account::KitSlot { item_id: item, count: 1 });
    }
}

/// The rolled pay bonuses (the owner, 2026-12-07; `modifications.tsv`): a
/// kit's items add their sum's share of the kit's silver, experience and
/// reputation with the account's faction, the screen's equipment block:
/// two guns' silver +20 %, a jacket's and trousers' experience +40 % and
/// reputation +100 %; none of it of the 30,000 for staying. Against bots
/// the silver is the share of the share the rows pay.
#[test]
fn a_kits_rolled_pay_bonuses_pay_their_share() {
    let settle = |outcome: &MatchResult, terms: &Terms, own: [&[u32]; 4]| {
        let humans: Vec<PlayerResult> =
            outcome.players.iter().filter(|player| player.account_id != 0).cloned().collect();
        let store = accounts(&humans);
        quests::choose_faction(&mut store.get(10).unwrap().locked(), 2).unwrap();
        kit_with(&store, own);
        let report = Results::new().settle(outcome, &store, terms, &mut Rng::new(2)).unwrap();
        report.players[0].clone()
    };
    let staying = Terms {
        finish_silver: pay::FINISH_SILVER,
        ..terms()
    };
    let match_of_players = result(alice_and_bob());
    let plain = settle(&match_of_players, &staying, [&[], &[], &[], &[]]);
    assert_eq!(plain.full.premium_items, lobby::BonusBlock::default());
    let rows = plain.reward.money - pay::FINISH_SILVER;

    // Silver on the pistol: 10 % of the rows' silver, no experience.
    let one = settle(&match_of_players, &staying, [&[1230], &[], &[], &[]]);
    let block = one.full.premium_items.columns[0];
    assert_eq!((block.bonus_money, block.bonus_experience, block.experience), (10, 0, 0));
    assert_eq!(block.money, rows / 10);
    assert_eq!(one.reward.money, plain.reward.money + rows / 10);
    assert_eq!(one.reward.experience, plain.reward.experience);

    // On both guns, and experience and Black Market reputation on the
    // jacket and the trousers.
    let full = settle(&match_of_players, &staying, [&[1230], &[1230], &[1240, 1260], &[1240, 1260]]);
    // (The test data's values are 0.26g's: experience +5 %, reputation +5 %;
    // live's +20 % and +50 %.)
    let value = |id: u32| Modifications::shared().modification(id).unwrap().modifiers[0].value;
    let (experience, reputation) = (value(1240) * 2.0, value(1260) * 2.0);
    let block = full.full.premium_items.columns[0];
    let percent = |sum: f32| (sum * 100.0).round() as u8;
    assert_eq!(
        (block.bonus_money, block.bonus_experience, block.bonus_reputation),
        (20, percent(experience), percent(reputation))
    );
    assert_eq!(block.money, (f64::from(rows) * f64::from(0.1_f32 + 0.1_f32)) as u32);
    let share = |of: u32, sum: f32| (f64::from(of) * f64::from(sum)) as u32;
    assert_eq!(u32::from(block.experience), share(plain.reward.experience, experience));
    assert!(plain.reward.reputation > 0);
    assert_eq!(u32::from(block.reputation), share(plain.reward.reputation, reputation));
    // Another faction's reputation adds nothing for a Black Market account.
    let other = settle(&match_of_players, &staying, [&[], &[], &[1250], &[1270]]);
    assert_eq!(other.full.premium_items, lobby::BonusBlock::default());

    // Against bots the same bonuses apply.
    let common = terms();
    let bots = against_bots(MatchEnd::TimeLimit, true);
    let plain = settle(&bots, &common, [&[], &[], &[], &[]]);
    let one = settle(&bots, &common, [&[1230], &[], &[], &[]]);
    assert!(plain.reward.money > 0);
    assert_eq!(one.reward.money, plain.reward.money + plain.reward.money / 10);
}

/// No premium account: what a match pays is its rows (premium's half is
/// in srp's rates), and the screen's premium block is empty.
#[test]
fn a_match_pays_its_rows_and_no_premium() {
    let players = alice_and_bob();
    let store = accounts(&players);
    quests::choose_faction(&mut store.get(10).unwrap().locked(), 2).unwrap();
    quests::choose_faction(&mut store.get(11).unwrap().locked(), 2).unwrap();
    let results = Results::new();
    let report = results
        .settle(&result(players), &store, &terms(), &mut Rng::new(2))
        .unwrap();
    let alice = &report.players[0];
    assert_eq!(
        (
            alice.reward.money,
            alice.reward.experience,
            alice.reward.reputation
        ),
        (167, 132, 6)
    );
    assert_eq!(columns(&alice.full, 0), (3.0, 75, 9, 3));
    assert_eq!(account(&store, 10).exp_total, PLAYED + 132);
    assert_eq!(alice.full.daily, lobby::BonusBlock::default());
    assert_eq!(alice.full.premium_items, lobby::BonusBlock::default());
    let bob = &report.players[1];
    assert_eq!((bob.reward.money, bob.reward.experience), (66, 64));
    // The premium block goes out empty.
    let screen = report.stats_screen(10).unwrap().unwrap();
    let Decoded::MatchStats { own, .. } = Client::signed_in().receive(&screen).unwrap() else {
        panic!("not the screen");
    };
    assert_eq!(own, alice.full);
    // A match gives Alice's 132 and Bob's 64.
    assert_eq!(
        results.per_match(),
        Some(PerMatch {
            experience: NonZeroU32::new((132 + 64) / 2).unwrap(),
            seconds: NonZeroU32::new((played(&report, 0) + played(&report, 1)) / 2).unwrap(),
        })
    );
}

/// The seconds the player of roster place `place` played in `report`.
fn played(report: &MatchReport, place: usize) -> u32 {
    report.players[place]
        .full
        .play_seconds
        .iter()
        .map(|&s| u32::from(s))
        .sum()
}

#[test]
fn what_a_match_gives_counts_only_finished_paid_matches_against_players() {
    let players = alice_and_bob();
    let store = accounts(&players);
    let results = Results::new();
    let mut room = result(players.clone());
    room.paid_as = PaidAs::PrivateRoom;
    results.settle(&room, &store, &terms(), &mut Rng::new(1));
    let mut bots = as_match(MATCH + 1, result(players.clone()));
    bots.paid_as = PaidAs::WithBots;
    results.settle(&bots, &store, &terms(), &mut Rng::new(1));
    assert_eq!(results.per_match(), None);

    let mut paid = as_match(MATCH + 2, result(players));
    (paid.players[1].left, paid.players[1].present_at_end) = (true, false);
    let report = results
        .settle(&paid, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    let alice = &report.players[0].reward;
    assert_eq!(report.players[1].reward.standing, Standing::Left);
    assert_eq!(
        results.per_match(),
        Some(PerMatch {
            experience: NonZeroU32::new(alice.experience).unwrap(),
            seconds: NonZeroU32::new(played(&report, 0)).unwrap(),
        })
    );
}

#[test]
fn without_a_trusted_snapshot_only_staying_is_paid() {
    let mut players = alice_and_bob();
    for player in &mut players {
        player.statistics = None;
        player.score = 0;
        player.kills = 0;
        player.deaths = 0;
    }
    let store = accounts(&players);
    let mut result = result(players);
    result.winner = None;
    result.team_points = [0, 0];
    result.trusted_snapshot_ms = None;
    result.trusted_by = 0;
    result.end = MatchEnd::TimeLimit;
    let report = Results::new()
        .settle(&result, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    assert_eq!(report.stats.winner_team, NO_WINNER);
    assert_eq!(report.stats.best_player, TitleHolder::default());
    for player in &report.players {
        assert_eq!(player.reward.standing, Standing::Finished);
        assert!(!player.reward.won);
        assert_eq!(player.reward.score, 0);
        assert_eq!(columns(&player.full, 0), (0.0, 0, 0, 0));
        assert_eq!(columns(&player.full, 2), (1.0, 41, 61, 0));
        assert_eq!((player.reward.experience, player.reward.money), (61, 41));
        // No standing known: no part of the drop chance for batteries.
        assert_eq!(player.full.drop_chances[1], 0.0);
        // A drop is still rolled.
        assert!(player.reward.drop_chance > 0.0);
    }

    // Numbers no client vouched for are not used, even if they are there.
    let players = alice_and_bob();
    let store = accounts(&players);
    let mut result = super::tests::result(players);
    result.trusted_by = 0;
    let report = Results::new()
        .settle(&result, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    assert_eq!(report.stats.winner_team, NO_WINNER);
    assert_eq!(report.stats.team_scores, [0, 0]);
    assert_eq!(report.players[0].reward.experience, 61);
    assert_eq!(report.stats.rows[0].kills, 0);
}

#[test]
fn a_match_nobody_reached_or_never_played_pays_nothing() {
    let players = alice_and_bob();
    let store = accounts(&players);
    let before = account(&store, 10);
    let results = Results::new();

    let mut no_show = result(players.clone());
    no_show.end = MatchEnd::NoShow;
    assert!(
        results
            .settle(&no_show, &store, &terms(), &mut Rng::new(1))
            .is_none()
    );
    assert!(!results.has_unseen(10));

    // The match waited for players and never began.
    let mut waited = as_match(MATCH + 1, result(players));
    waited.end = MatchEnd::TimeLimit;
    waited.played_ms = None;
    let report = results
        .settle(&waited, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    for player in &report.players {
        assert_eq!(player.reward.standing, Standing::NotPlayed);
        assert_eq!(player.reward.experience, 0);
        assert_eq!(player.reward.drop, None);
    }
    assert_eq!(account(&store, 10), before);
    assert_eq!(report.stats.winner_team, NO_WINNER);
    // A screen all the same.
    assert!(results.has_unseen(10));
    assert!(report.stats_screen(10).unwrap().is_ok());
}

#[test]
fn an_account_the_store_lacks_is_a_row_and_nothing_else() {
    let players = alice_and_bob();
    let store = GameAccounts::new();
    store.get_or_create(10, "Alice").locked().exp_total = PLAYED;
    let report = Results::new()
        .settle(&result(players), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    assert_eq!(report.stats.rows.len(), 2);
    assert_eq!(report.players[1].reward, Reward::default());
    assert!(store.get(11).is_none());
    assert!(report.stats_screen(11).unwrap().is_ok());
    let mut client = Client::signed_in();
    client
        .receive(&report.player_details(2).unwrap().unwrap())
        .unwrap();
}

/// A mission's report goes before its screen, only to the session whose panel spoke, also once the report was kept
/// and read again. A report kept before missions had one is read as one without.
#[test]
fn a_missions_report_goes_before_the_screen_to_its_session_alone() {
    let mut players = alice_and_bob();
    let spoke = Said::new(1, Line::new("L uk").unwrap()).unwrap();
    let facts = MissionFacts {
        title: "The Courier".to_owned(),
        map: "level_01".to_owned(),
        level: Level::Normal,
        lost: Reason::Nothing,
        seconds: 600,
        restarts_used: 0,
        restarts_allowed: 0,
        tasks: Vec::new(),
        stashes: 0,
        outcomes: Vec::new(),
    };
    let alice = players[0].session_id;
    players[0].mission_page = Some(MissionPage::new(PanelSpoke::by(alice, &spoke).unwrap(), facts));
    let store = accounts(&players);
    let mut outcome = result(players);
    outcome.paid_as = PaidAs::Mission;
    let report = Results::new().settle(&outcome, &store, &terms(), &mut Rng::new(3)).unwrap();
    let body = serde_json::to_string(&*report).unwrap();
    let [kept] = &kept_reports(&[(report_key(MATCH), body)])[..] else {
        panic!("one report kept");
    };
    for report in [&*report, kept] {
        let ids = |account, asking| -> Vec<ServerId> {
            report.screen_for(account, asking).unwrap().unwrap().iter().map(ServerMessage::id).collect()
        };
        assert_eq!(ids(10, alice), [ServerId::MissionReport, ServerId::MatchStats]);
        assert_eq!(ids(10, alice + 500), [ServerId::MatchStats], "another session of the account");
        assert_eq!(ids(11, alice), [ServerId::MatchStats], "Bob's panel never spoke");
    }

    let mut before = serde_json::to_value(&*report).unwrap();
    for player in before["players"].as_array_mut().unwrap() {
        player.as_object_mut().unwrap().remove("mission_page").unwrap();
    }
    let [old] = &kept_reports(&[(report_key(MATCH), before.to_string())])[..] else {
        panic!("one report kept");
    };
    assert!(old.players.iter().all(|player| player.mission_page.is_none()));
}

/// A mission's results list the players alone: its own men are places the match server plays. A match against bots
/// lists its bots.
#[test]
fn a_missions_results_have_no_line_for_its_own_men() {
    let rows = |paid_as| {
        let mut players = alice_and_bob();
        let store = accounts(&players);
        let mut hawk = player(2, 0, "Hawk", counters_of(0, &[(event::KILL, 9)]));
        (hawk.account_id, hawk.driven) = (0, true);
        players.push(hawk);
        let mut outcome = result(players);
        outcome.paid_as = paid_as;
        let report = Results::new().settle(&outcome, &store, &terms(), &mut Rng::new(3)).unwrap();
        let mut names: Vec<String> = report.stats.rows.iter().map(|row| row.name.clone()).collect();
        names.sort();
        (names, report.stats.best_player.name.clone())
    };
    assert_eq!(rows(PaidAs::Mission).0, ["Alice", "Bob"]);
    assert_ne!(rows(PaidAs::Mission).1, "Hawk");
    assert_eq!(rows(PaidAs::WithBots).0, ["Alice", "Bob", "Hawk"]);
}

#[test]
fn reports_are_shown_once_and_kept_for_asking() {
    let players = alice_and_bob();
    let store = accounts(&players);
    quests::choose_faction(&mut store.get(10).unwrap().locked(), 1).unwrap();
    let results = Results::new();
    assert!(results.take_unseen(10).is_none());
    let report = results
        .settle(&result(players.clone()), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    // Alice was given quests and reached a reputation level.
    assert!(!report.notices_for(10).is_empty());
    assert!(report.notices_for(99).is_empty());
    assert!(results.has_unseen(10));
    // A second match before she is shown the first.
    let second = as_match(MATCH + 1, result(players));
    let later = Terms {
        now: NOW + 900,
        ..terms()
    };
    let second = results
        .settle(&second, &store, &later, &mut Rng::new(2))
        .unwrap();
    let unseen = results.take_unseen(10).unwrap();
    // The last screen, and the notices of both.
    assert_eq!(unseen.report.match_id, MATCH + 1);
    let mut notices = report.notices_for(10).to_vec();
    notices.extend(second.notices_for(10).iter().cloned());
    assert_eq!(unseen.notices, notices);
    assert!(results.take_unseen(10).is_none());
    assert!(!results.has_unseen(10));
    // Bob has his own.
    assert_eq!(results.take_unseen(11).unwrap().report.match_id, MATCH + 1);

    // Asked for again.
    let found = results.find(MATCH).unwrap();
    assert_eq!(found.match_id, MATCH);
    assert_eq!(found.index_of(11), Some(1));
    assert!(found.stats_screen(10).unwrap().is_ok());
    assert!(found.stats_screen(99).is_none());
    assert!(found.player_details(2).unwrap().is_ok());
    assert!(found.player_details(9).is_none());
    assert!(results.find(0x999).is_none());

    // Only the last reports are kept.
    for index in 0..KEPT as u32 {
        let next = as_match(0x1000 + index, result(alice_and_bob()));
        results.settle(&next, &store, &later, &mut Rng::new(3));
    }
    assert!(results.find(MATCH).is_none());
    assert!(results.find(0x1000).is_some());
    assert_eq!(
        results.take_unseen(10).unwrap().report.match_id,
        0x1000 + KEPT as u32 - 1
    );
}

#[test]
fn a_drop_card_is_used_for_one_roll() {
    let dictionary = Dictionary::shared();
    let card = dictionary.item_named("drop_card").unwrap().dict_id;
    let mut account = Account::new("Alice");
    let cards = account.add_item(card, 2);
    let pistol = account.kits[0].slots[7].unwrap().item_id;
    let mut client = Client::signed_in();
    client
        .receive_all(&wire::after_change(&account).unwrap())
        .unwrap();
    let mut rng = Rng::new(4);
    // Not a card, not an item.
    assert_eq!(
        use_drop_card(&mut account, pistol, 5, &mut rng).err(),
        Some(DropCardRefusal::NoCard)
    );
    assert!(use_drop_card(&mut account, 999, 5, &mut rng).is_err());

    for left in [1, 0] {
        let before = account.clone();
        let used = use_drop_card(&mut account, cards, 5, &mut rng)
            .unwrap()
            .unwrap();
        assert_eq!(used.cards_left, left);
        // A cosmetic, armour or a weapon, into the inventory.
        let item = dictionary.item(used.dropped.dict_id).unwrap();
        assert!(
            matches!(item.category, 1..=8 | 13..=17 | 25 | 26),
            "{}",
            item.name
        );
        assert!(account.item(used.dropped.item_id).is_some());
        assert_eq!(
            account
                .item(cards)
                .map_or(0, |item| item.condition_or_stack),
            left
        );
        assert_eq!(account.generic_money, before.generic_money);
        // The client takes the message, and then holds what the account
        // does (but for a card stack at 0, which the next inventory drops).
        let Decoded::Drop {
            item: shown,
            card_item_id,
            card_count,
            ..
        } = client.receive(&used.message).unwrap()
        else {
            panic!("not a drop");
        };
        assert_eq!((card_item_id, card_count), (cards, left));
        assert_eq!(shown.dict_id, used.dropped.dict_id);
        assert_eq!(
            client
                .inventory()
                .iter()
                .filter(|item| item.condition_or_stack > 0)
                .count(),
            account.inventory.len() + crate::v026g::rounds::all().len()
        );
        client
            .receive_all(&wire::after_change(&account).unwrap())
            .unwrap();
        assert_eq!(
            client.inventory().len(),
            account.inventory.len() + crate::v026g::rounds::all().len()
        );
    }
    // No card left.
    assert!(use_drop_card(&mut account, cards, 5, &mut rng).is_err());
}

/// Alice and Bob, who finished the match; Carol, who left it at once (the
/// 1-player PIN-room screen of 2026-10-20); Dave, whose game never got in.
fn finishers_and_not() -> Vec<PlayerResult> {
    let mut players = alice_and_bob();
    let mut carol = player(2, 0, "Carol", PlayerStatistics::default());
    carol.present_at_end = false;
    carol.left = true;
    carol.time_in_match_ms = 2_000;
    let mut dave = player(3, 1, "Dave", PlayerStatistics::default());
    dave.entered = false;
    dave.present_at_end = false;
    dave.statistics = None;
    players.extend([carol, dave]);
    players
}

/// Settles `MATCH` (level 7) with [`finishers_and_not`] and gives every
/// player and Erin (account 14, not in the match) three drop cards: the
/// cards' item ids by account.
fn match_with_cards(store: &GameAccounts, results: &Results) -> HashMap<u32, u32> {
    let card = Dictionary::shared().item_named(DROP_CARD).unwrap().dict_id;
    store.get_or_create(14, "Erin");
    let mut cards = HashMap::new();
    for id in 10..=14 {
        cards.insert(id, store.get(id).unwrap().locked().add_item(card, 3));
        store.mark_dirty(id);
    }
    let mut result = result(finishers_and_not());
    result.match_level = 7;
    results
        .settle(&result, store, &at(NOW), &mut Rng::new(3))
        .unwrap();
    store.flush();
    cards
}

/// [`Results::use_drop_card`] on the account as the store has it: `(the
/// match's level, the cards left)`. A refusal changes nothing of it.
fn use_card_of(
    results: &Results,
    store: &GameAccounts,
    match_id: u32,
    id: u32,
    item_id: u32,
    rng: &mut Rng,
) -> Result<(u16, u32), DropCardRefusal> {
    let account = store.get(id).unwrap();
    let mut account = account.locked();
    let before = account.clone();
    let used = results.use_drop_card(match_id, id, &mut account, item_id, rng);
    if used.is_err() {
        assert_eq!(*account, before);
    }
    used.map(|(level, used)| (level, used.unwrap().cards_left))
}

/// One drop card for each player that finished a match, once (the owner's
/// rule of 2026-10-20, `drop_cards.md`): the mark is kept with the account,
/// so a restart does not open the screen again.
#[test]
fn a_drop_card_is_taken_once_for_each_finisher_of_a_match_across_a_restart() {
    let players = finishers_and_not();
    let repository = MemoryGameRepository::default();
    let store = kept_accounts(&players, &repository);
    let results = Results::attached(&store);
    let cards = match_with_cards(&store, &results);
    let mut rng = Rng::new(3);
    let marks = |store: &GameAccounts, id: u32| store.get(id).unwrap().locked().drop_cards.clone();

    // Erin was not in the match; Carol left it at once; Dave never got
    // in; no match is kept under that id; no card has that id.
    assert_eq!(
        use_card_of(&results, &store, MATCH, 14, cards[&14], &mut rng),
        Err(DropCardRefusal::NotAPlayer)
    );
    assert_eq!(
        use_card_of(&results, &store, MATCH, 12, cards[&12], &mut rng),
        Err(DropCardRefusal::NotFinished(Standing::Left))
    );
    assert_eq!(
        use_card_of(&results, &store, MATCH, 13, cards[&13], &mut rng),
        Err(DropCardRefusal::NotFinished(Standing::Absent))
    );
    assert_eq!(
        use_card_of(&results, &store, MATCH + 9, 10, cards[&10], &mut rng),
        Err(DropCardRefusal::NoMatch)
    );
    assert_eq!(
        use_card_of(&results, &store, MATCH, 10, 999, &mut rng),
        Err(DropCardRefusal::NoCard)
    );
    // An id the lobby guessed for a card it bought (rev84's movie sent one).
    assert_eq!(
        use_card_of(&results, &store, MATCH, 10, FIRST_GUESSED_ITEM_ID + 6, &mut rng),
        Err(DropCardRefusal::GuessedId)
    );
    assert!(marks(&store, 10).is_empty());
    // Alice's first card is a roll at the match's level; a second is not.
    assert_eq!(
        use_card_of(&results, &store, MATCH, 10, cards[&10], &mut rng),
        Ok((7, 2))
    );
    assert_eq!(marks(&store, 10), [MATCH]);
    assert_eq!(
        use_card_of(&results, &store, MATCH, 10, cards[&10], &mut rng),
        Err(DropCardRefusal::Used)
    );
    store.mark_dirty(10);
    store.flush();
    drop(results);
    drop(store);

    // srp starts again on the same database: her card stays used, Bob's
    // is still his to use, once.
    let store = kept_accounts(&players, &repository);
    let results = Results::attached(&store);
    assert_eq!(marks(&store, 10), [MATCH]);
    assert_eq!(
        use_card_of(&results, &store, MATCH, 10, cards[&10], &mut rng),
        Err(DropCardRefusal::Used)
    );
    assert_eq!(
        use_card_of(&results, &store, MATCH, 11, cards[&11], &mut rng),
        Ok((7, 2))
    );
    assert_eq!(
        use_card_of(&results, &store, MATCH, 11, cards[&11], &mut rng),
        Err(DropCardRefusal::Used)
    );
}

/// A repository whose results rows stop being written once `stop` is set:
/// srp ending after an account's write and before the results' rows.
struct ResultsStop {
    inner: MemoryGameRepository,
    stop: Arc<std::sync::atomic::AtomicBool>,
}

impl GameRepository for ResultsStop {
    fn load_all(&mut self) -> Result<Vec<(u32, Account)>, crate::persist::PersistError> {
        self.inner.load_all()
    }
    fn save(
        &mut self,
        account_id: u32,
        account: &Account,
    ) -> Result<(), crate::persist::PersistError> {
        self.inner.save(account_id, account)
    }
    fn describe(&self) -> String {
        "results stop".to_owned()
    }
    fn load_results(&mut self) -> Result<Vec<(String, String)>, crate::persist::PersistError> {
        self.inner.load_results()
    }
    fn save_result(&mut self, key: &str, body: &str) -> Result<(), crate::persist::PersistError> {
        if self.stop.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(crate::persist::PersistError::GameData("stopped".to_owned()));
        }
        self.inner.save_result(key, body)
    }
    fn delete_result(&mut self, key: &str) -> Result<(), crate::persist::PersistError> {
        self.inner.delete_result(key)
    }
}

/// srp ends after the account that used a card is written and before the
/// results' rows are: the card taken, the item given and the mark are one
/// write, so after the restart the card is still refused for the match.
#[test]
fn a_crash_after_the_accounts_write_takes_no_second_card() {
    let players = finishers_and_not();
    let repository = MemoryGameRepository::default();
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let store = GameAccounts::with_repository(Box::new(ResultsStop {
        inner: repository.clone(),
        stop: Arc::clone(&stop),
    }))
    .unwrap();
    for player in &players {
        let account = store.get_or_create(player.account_id, &player.name);
        let mut account = account.locked();
        only_the_pistol(&mut account);
        account.exp_total = PLAYED;
        account.extras.bonus = spent_day();
    }
    let results = Results::attached(&store);
    // The report and the state are written.
    let cards = match_with_cards(&store, &results);
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    let mut rng = Rng::new(5);
    assert_eq!(
        use_card_of(&results, &store, MATCH, 10, cards[&10], &mut rng),
        Ok((7, 2))
    );
    let used = store.get(10).unwrap().locked().clone();
    store.mark_dirty(10);
    store.flush();
    // The account is written; the results' rows are not.
    assert_eq!(repository.get(10).unwrap(), used);
    drop(results);
    drop(store);

    let store = kept_accounts(&players, &repository);
    let results = Results::attached(&store);
    assert!(results.find(MATCH).is_some());
    assert_eq!(*store.get(10).unwrap().locked(), used);
    assert_eq!(
        use_card_of(&results, &store, MATCH, 10, cards[&10], &mut rng),
        Err(DropCardRefusal::Used)
    );
}

/// A roll that gives nothing (a broken `drop_card_drop`) is its own
/// refusal: the card is kept and no mark is made, so the next card works.
#[test]
fn a_roll_that_gives_nothing_keeps_the_card_and_the_match() {
    let players = finishers_and_not();
    let store = accounts(&players);
    let results = Results::new();
    let cards = match_with_cards(&store, &results);
    let empty = DropTable {
        categories: Vec::new(),
        ..Drops::shared().drop_card.clone()
    };
    let mut rng = Rng::new(6);
    let alice = store.get(10).unwrap();
    let mut alice = alice.locked();
    let before = alice.clone();
    assert_eq!(
        use_card(&mut alice, cards[&10], EquipmentLevel::Two, &empty, &mut rng).err(),
        Some(DropCardRefusal::NoRoll)
    );
    assert_eq!(
        results
            .use_drop_card_from(&empty, MATCH, 10, &mut alice, cards[&10], &mut rng)
            .err(),
        Some(DropCardRefusal::NoRoll)
    );
    assert_eq!(*alice, before);
    let (level, used) = results
        .use_drop_card(MATCH, 10, &mut alice, cards[&10], &mut rng)
        .unwrap();
    assert_eq!((level, used.unwrap().cards_left), (7, 2));
    assert_eq!(alice.drop_cards, [MATCH]);
}

/// The marks are of kept reports only: one whose report is gone goes with
/// the next card, so the list stays as short as the reports kept.
#[test]
fn the_marks_of_matches_no_longer_kept_go() {
    let players = finishers_and_not();
    let store = accounts(&players);
    let results = Results::new();
    let cards = match_with_cards(&store, &results);
    let mut rng = Rng::new(7);
    assert_eq!(
        use_card_of(&results, &store, MATCH, 10, cards[&10], &mut rng),
        Ok((7, 2))
    );
    for index in 0..KEPT as u32 {
        let next = as_match(0x1000 + index, result(alice_and_bob()));
        results.settle(&next, &store, &at(NOW), &mut Rng::new(3));
    }
    assert!(results.find(MATCH).is_none());
    let last = 0x1000 + KEPT as u32 - 1;
    assert_eq!(
        use_card_of(&results, &store, last, 10, cards[&10], &mut rng),
        Ok((0, 1))
    );
    assert_eq!(store.get(10).unwrap().locked().drop_cards, [last]);
}

/// Every player's pushes, as the lobby sends them, through the client's own
/// reading rules: a client that signed in before the match, then what the
/// match changed, the screen, the notices and a click on every row.
#[test]
fn the_client_takes_every_players_pushes() {
    // Four players: Alice with a quest faction and counters in two
    // kits; Bob with a clan tag; Carol who left; Dave who never got in.
    let mut alice = player(
        0,
        0,
        "Alice",
        counters_of(
            0,
            &[
                (event::KILL, 5),
                (event::ASSIST, 2),
                (event::TEAMMATE_CURE, 1),
                (event::BRING_VICTORY_ITEM, 150),
                (event::BULLET_FIRE, 300),
                (event::BULLET_HIT, 90),
                (event::ARTEFACT, 1),
                (event::VICTORY_ITEM_FOUND, 2),
            ],
        ),
    );
    alice.statistics.as_mut().unwrap().events[event::KILL][1] = 2;
    alice.score = snapshot::score(alice.statistics.as_ref().unwrap(), &SCORE_WEIGHTS);
    let bob = player(1, 1, "Bob", counters_of(2, &[(event::KILL, 1)]));
    let mut carol = player(2, 0, "Carol", counters_of(0, &[(event::ASSIST, 1)]));
    carol.present_at_end = false;
    carol.left = true;
    let mut dave = player(3, 1, "Dave", PlayerStatistics::default());
    dave.entered = false;
    dave.present_at_end = false;
    dave.statistics = None;
    let players = vec![alice, bob, carol, dave];

    for seed in 1..=25 {
        let store = accounts(&players);
        {
            let alice = store.get(10).unwrap();
            let mut alice = alice.locked();
            quests::choose_faction(&mut alice, 1).unwrap();
            quests::refresh(&mut alice, NOW, &mut Rng::new(seed));
            // Close to a level and to a reputation level.
            alice.exp_total = 450;
            alice.add_reputation(1, 90);
        }
        {
            let bob = store.get(11).unwrap();
            let mut bob = bob.locked();
            bob.clan_tag = "SRP".to_owned();
            // A new player: the new player's table.
            bob.exp_total = 0;
        }
        // Each client as it was before the match.
        let mut clients: Vec<Client> = (10..14)
            .map(|id| {
                let mut client = Client::new();
                let account = account(&store, id);
                client
                    .receive_all(&wire::sign_in_push(&account, &wire::SignInInfo::at(NOW)).unwrap())
                    .unwrap();
                client
            })
            .collect();

        let results = Results::new();
        let mut result = result(players.clone());
        result.match_level = (seed % 21) as u16;
        if seed % 5 == 0 {
            result.mode = GameMode::TeamDeathmatch;
            result.team_points = [40, 0];
        }
        let report = results
            .settle(&result, &store, &terms(), &mut Rng::new(seed))
            .unwrap();
        assert_eq!(report.stats.rows.len(), 4);
        assert_eq!(report.stats.rows[1].clan_tag, "SRP");
        assert_eq!(report.stats.best_shooter.name, "Alice");
        assert_eq!(report.stats.shooter_accuracy_percent, 30);
        assert_eq!(report.stats.best_support.name, "Alice");

        let mut message_id = 1;
        for (index, client) in clients.iter_mut().enumerate() {
            let account_id = 10 + index as u32;
            let account = account(&store, account_id);
            let unseen = results.take_unseen(account_id).unwrap();
            let push = unseen
                .report
                .lobby_push(
                    account_id,
                    &account,
                    NOW,
                    Some(wire::OwnRow { place: index as u32 + 1, favourite: None }),
                    7,
                )
                .unwrap()
                .unwrap();
            // srp's scope reticles and the inventory first, the screen last.
            assert_eq!(push[0].id(), lobby::ServerId::ScopeReticles);
            assert_eq!(push[1].id(), lobby::ServerId::Inventory);
            assert_eq!(push.last().unwrap().id(), lobby::ServerId::MatchStats);
            let read = client
                .receive_all(&push)
                .unwrap_or_else(|error| panic!("seed {seed}, player {index}: {error}"));
            assert_eq!(
                client.inventory().len(),
                account.inventory.len() + crate::v026g::rounds::all().len()
            );
            let Some(Decoded::MatchStats { stats, own }) = read.last() else {
                panic!("not the screen");
            };
            assert_eq!(*stats, report.stats);
            assert_eq!(*own, report.players[index].full);
            // The client finds its own row by the full result's id.
            assert_eq!(stats.rows[index].player_id, own.player_id);
            assert_eq!(stats.rows[index].name, account.name);
            // What the screen adds up is what the account got.
            let reward = &report.players[index].reward;
            let mut shown = (0_u32, 0_u32, 0_u32);
            for component in &own.components {
                for &(_, money, experience, reputation) in &component.columns {
                    shown.0 += money;
                    shown.1 += experience as u32;
                    shown.2 += reputation as u32;
                }
            }
            assert_eq!(
                shown,
                (reward.money, reward.experience, reward.reputation),
                "seed {seed}, player {index}"
            );

            // The notices, numbered as the lobby does.
            for (kind, text) in &unseen.notices {
                client
                    .receive(&lobby::important_message(
                        2, 0, "", "", *kind, text, message_id,
                    ))
                    .unwrap();
                message_id += 1;
            }
            // The answer to `3C 00` after the screen, and a click on
            // every row.
            client.receive(&wire::quests(&account, NOW)).unwrap();
            for row in &report.stats.rows {
                let details = report.player_details(row.player_id).unwrap().unwrap();
                let Decoded::PlayerDetails { player, .. } = client.receive(&details).unwrap()
                else {
                    panic!("not the player's details");
                };
                assert_eq!(player.name, row.name);
            }
            // The screen alone, as after a sign-in or `41 00`.
            client
                .receive(&report.stats_screen(account_id).unwrap().unwrap())
                .unwrap();
        }
        // Alice: a level and a reputation level, on two kits' columns.
        let alice = &report.players[0];
        assert!(!alice.reward.levels.is_empty());
        assert!(!alice.reward.reputation_levels.is_empty());
        assert!(columns(&alice.full, 0).0 == 5.0);
        assert_eq!(alice.full.components[0].columns[1].0, 2.0);
        // A battery and a half brought, an artefact, two found, staying
        // and the win.
        assert_eq!(columns(&alice.full, 2).0, 1.5 + 1.0 + 2.0 + 2.0);
        // Bob played his third kit; the bonus is with the kit he has
        // active.
        let bob = &report.players[1];
        assert_eq!(bob.full.components[0].columns[2].0, 1.0);
        assert_eq!(columns(&bob.full, 2).0, 1.0);
        assert!(bob.reward.drop.is_some());
        if result.mode == GameMode::TeamDeathmatch {
            assert_eq!(report.stats.team_scores, [40, 0]);
        }
    }
}

// ---- the daily bonus, the level notice, the supplies and the two boxes ----

#[test]
fn the_days_first_three_victories_pay_double() {
    let players = alice_and_bob();
    // What the match pays with the day's bonus used up.
    let plain_store = accounts(&players);
    plain_store.get(10).unwrap().locked().quest_faction = 3;
    let plain = Results::new()
        .settle(
            &result(players.clone()),
            &plain_store,
            &terms(),
            &mut Rng::new(1),
        )
        .unwrap();
    let plain = &plain.players[0];
    assert_eq!((plain.reward.experience, plain.reward.reputation), (132, 6));
    assert!(!plain.reward.daily_bonus);
    assert_eq!(plain.full.daily, lobby::BonusBlock::default());

    // Neither has played today; Alice takes Renaissance quests.
    let store = accounts(&players);
    for id in [10, 11] {
        let account = store.get(id).unwrap();
        let mut account = account.locked();
        account.extras.bonus = Default::default();
        account.quest_faction = 3;
    }
    let results = Results::new();
    let report = results
        .settle(&result(players.clone()), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    let alice = &report.players[0];
    assert!(alice.reward.daily_bonus);
    // The experience and the reputation once more; the money as it was.
    assert_eq!(alice.reward.experience, 2 * plain.reward.experience);
    assert_eq!(alice.reward.reputation, 2 * plain.reward.reputation);
    assert_eq!(alice.reward.money, plain.reward.money);
    let daily = alice.full.daily.columns[0];
    assert_eq!(u32::from(daily.experience), plain.reward.experience);
    assert_eq!(u32::from(daily.reputation), plain.reward.reputation);
    assert_eq!(
        (
            daily.money,
            daily.bonus_money,
            daily.bonus_experience,
            daily.bonus_reputation
        ),
        (0, 0, 100, 100)
    );
    // The kits she did not play have no column.
    assert_eq!(alice.full.daily.columns[1], lobby::BonusColumn::default());
    // What the screen adds up is what the account got.
    let mut shown = (0_u32, 0_u32);
    for component in &alice.full.components {
        for &(_, _, experience, reputation) in &component.columns {
            shown.0 += experience as u32;
            shown.1 += reputation as u32;
        }
    }
    for column in &alice.full.daily.columns {
        shown.0 += u32::from(column.experience);
        shown.1 += u32::from(column.reputation);
    }
    assert_eq!(shown, (alice.reward.experience, alice.reward.reputation));
    let after = account(&store, 10);
    assert_eq!(after.exp_total, PLAYED + alice.reward.experience);
    assert_eq!(crate::v026g::bonus::progress(&after), 1);
    assert_eq!(after.extras.bonus.day, 1);
    // The screen goes out in a form the client takes.
    let mut client = Client::signed_in();
    assert!(
        client
            .receive(&report.stats_screen(10).unwrap().unwrap())
            .is_ok()
    );

    // Bob lost: no bonus, but his day has begun.
    let bob = &report.players[1];
    assert!(!bob.reward.daily_bonus);
    assert_eq!(bob.full.daily, lobby::BonusBlock::default());
    let bob = account(&store, 11);
    assert_eq!(
        (bob.extras.bonus.day, crate::v026g::bonus::progress(&bob)),
        (1, 0)
    );

    // The second and the third victory too; the fourth is a plain one.
    for win in 2..=4 {
        let next = as_match(MATCH + win, result(players.clone()));
        let report = results
            .settle(&next, &store, &terms(), &mut Rng::new(1))
            .unwrap();
        assert_eq!(report.players[0].reward.daily_bonus, win <= 3, "win {win}");
    }
    assert_eq!(crate::v026g::bonus::progress(&account(&store, 10)), 3);

    // One who left before the end is not counted, whatever its team did.
    let store = accounts(&players);
    store.get(10).unwrap().locked().extras.bonus = Default::default();
    let mut left = players.clone();
    left[0].present_at_end = false;
    left[0].left = true;
    let report = Results::new()
        .settle(&result(left), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    assert!(!report.players[0].reward.daily_bonus);
    assert_eq!(account(&store, 10).extras.bonus.day, 0);
}

#[test]
fn the_third_victory_of_the_seventh_day_completes_the_week() {
    let players = alice_and_bob();
    let store = accounts(&players);
    {
        let alice = store.get(10).unwrap();
        let mut alice = alice.locked();
        // Six days made, and two victories today.
        alice.extras.bonus.day = 7;
        alice.extras.bonus.wins = [3, 3, 3, 3, 3, 3, 2];
        // Past level 1, far from level 2: the match pays no level's silver.
        alice.exp_total = 600;
    }
    let results = Results::new();
    let report = results
        .settle(&result(players.clone()), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    let alice = &report.players[0];
    assert!(alice.reward.daily_bonus);
    // No reward comes with it (its gold is gone, the owner's of 2026-11-08).
    let after = account(&store, 10);
    assert!(after.extras.bonus.completed);
    // The window's message says so: seven days, each made, complete.
    let message = crate::v026g::bonus::message(&after, false)
        .unwrap()
        .unwrap();
    assert_eq!(message.body()[..8], [7, 3, 3, 3, 3, 3, 3, 3]);
    let mut client = Client::signed_in();
    assert!(matches!(
        client.receive(&message).unwrap(),
        Decoded::DailyBonus {
            completed: true,
            ..
        }
    ));
    // Once.
    let next = as_match(MATCH + 1, result(players));
    let report = results
        .settle(&next, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    assert!(!report.players[0].reward.daily_bonus);
}

#[test]
fn a_level_reached_is_told_with_its_reward() {
    let players = alice_and_bob();
    let store = accounts(&players);
    // One point short of level 2 (level 1 paid gold, nothing now).
    store.get(10).unwrap().locked().exp_total = crate::v026g::account::level_start(2) - 1;
    let silver = account(&store, 10).generic_money;
    let report = Results::new()
        .settle(&result(players), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    let alice = &report.players[0];
    assert_eq!(alice.reward.levels, [2]);
    assert_eq!(alice.reward.level_money, 500);
    // Important message type 14: the level, the money's kind twice (silver)
    // and the amount.
    assert!(alice.notices.contains(&(14, "[2][0][0][500]".to_owned())));
    assert!(account(&store, 10).generic_money >= silver + 500);
    // Bob reached none.
    assert!(
        report.players[1]
            .notices
            .iter()
            .all(|notice| notice.0 != 14)
    );
    // The client takes it as any important message.
    let mut client = Client::signed_in();
    let message = lobby::important_message(8, 0, "", "", 14, "[1][1][1][100]", 77);
    assert!(matches!(
        client.receive(&message).unwrap(),
        Decoded::Important { kind: 14, .. }
    ));
}

/// Freeze Tag's restarts respawn everyone with the kit's load: each is a
/// life for the supplies used, a double wipe's replayed round too (its rule
/// counts it, `srp_validate::world::freeze`).
#[test]
fn a_freeze_tag_round_restart_is_a_life_more_for_the_supplies_used() {
    use survarium::v026g::match_msgs::players::{ItemLeft, Supplies};
    let medkit = Dictionary::shared().item_named("medkit").unwrap().dict_id;
    // As below: one death, none of 12 medkits left, a life takes 2.
    let mut players = alice_and_bob();
    players[0].supplies = Some(Supplies {
        alive: false,
        kit: 0,
        inventory_read: false,
        items: vec![ItemLeft {
            dict_id: medkit,
            stack: true,
            stored: 0,
            in_hand: None,
            condition: None,
            magazine: None,
            slot: None,
        }],
        hands_slot: None,
        carried_weight: None,
        carrying: None,
    });
    let used = |round_starts: u16| {
        let store = accounts(&players);
        {
            let alice = store.get(10).unwrap();
            let mut alice = alice.locked();
            let kits = alice.add_item(medkit, 12);
            alice.kits[0].slots[13] = Some(crate::v026g::KitSlot {
                item_id: kits,
                count: 2,
            });
        }
        let mut result = result(players.clone());
        result.mode = GameMode::FreezeTag;
        result.team_points = [3, 1];
        result.players[0].round_starts = round_starts;
        let report = Results::new()
            .settle(&result, &store, &terms(), &mut Rng::new(1))
            .unwrap();
        report.players[0].reward.supplies_used.clone()
    };
    // Without the restarts: two lives, at most 4.
    assert_eq!(used(0), [(medkit, 4)]);
    // 3:1 in four rounds is three restarts (the last round none): five
    // lives, at most 10.
    assert_eq!(used(3), [(medkit, 10)]);
    // With a double wipe replayed among them, four: six lives, all 12.
    assert_eq!(used(4), [(medkit, 12)]);
}

#[test]
fn a_kit_change_before_play_is_a_life_more_for_the_supplies_used() {
    use survarium::v026g::match_msgs::players::{ItemLeft, Supplies};
    let medkit = Dictionary::shared().item_named("medkit").unwrap().dict_id;
    // Alice died once and her block says none of her 5 medkits is left;
    // a life takes 2 out of the store.
    let mut players = alice_and_bob();
    players[0].supplies = Some(Supplies {
        alive: false,
        kit: 0,
        inventory_read: false,
        items: vec![ItemLeft {
            dict_id: medkit,
            stack: true,
            stored: 0,
            in_hand: None,
            condition: None,
            magazine: None,
            slot: None,
        }],
        hands_slot: None,
        carried_weight: None,
        carrying: None,
    });
    let used = |kit_changes: u16| {
        let mut players = players.clone();
        players[0].kit_changes = kit_changes;
        let store = accounts(&players);
        {
            let alice = store.get(10).unwrap();
            let mut alice = alice.locked();
            let kits = alice.add_item(medkit, 5);
            alice.kits[0].slots[13] = Some(crate::v026g::KitSlot {
                item_id: kits,
                count: 2,
            });
        }
        let report = Results::new()
            .settle(&result(players), &store, &terms(), &mut Rng::new(1))
            .unwrap();
        report.players[0].reward.supplies_used.clone()
    };
    // Two lives (one death): at most 4.
    assert_eq!(used(0), [(medkit, 4)]);
    // A kit change before play began, a respawn in place with the new
    // kit's medkits (patch 31): three lives, and all 5 were used.
    assert_eq!(used(1), [(medkit, 5)]);
}

#[test]
fn an_artefact_hunt_round_start_is_a_life_more_for_the_supplies_used() {
    use survarium::v026g::match_msgs::players::{ItemLeft, Supplies};
    let medkit = Dictionary::shared().item_named("medkit").unwrap().dict_id;
    // As above: one death, none of 5 medkits left, a life takes 2.
    let mut players = alice_and_bob();
    players[0].supplies = Some(Supplies {
        alive: false,
        kit: 0,
        inventory_read: false,
        items: vec![ItemLeft {
            dict_id: medkit,
            stack: true,
            stored: 0,
            in_hand: None,
            condition: None,
            magazine: None,
            slot: None,
        }],
        hands_slot: None,
        carried_weight: None,
        carrying: None,
    });
    let used = |team_points: [u16; 2], round_starts: u16| {
        let store = accounts(&players);
        {
            let alice = store.get(10).unwrap();
            let mut alice = alice.locked();
            let kits = alice.add_item(medkit, 5);
            alice.kits[0].slots[13] = Some(crate::v026g::KitSlot {
                item_id: kits,
                count: 2,
            });
        }
        let mut result = result(players.clone());
        result.mode = GameMode::ArtefactHunt;
        result.team_points = team_points;
        result.players[0].round_starts = round_starts;
        let report = Results::new()
            .settle(&result, &store, &terms(), &mut Rng::new(1))
            .unwrap();
        report.players[0].reward.supplies_used.clone()
    };
    // A round started again: everyone respawned with the kit's load, a third
    // life. The rule's count, not the points: the last point ended the match
    // and started none.
    assert_eq!(used([2, 0], 1), [(medkit, 5)]);
    assert_eq!(used([1, 0], 0), [(medkit, 4)]);
}

#[test]
fn the_supplies_used_are_taken_and_autobuy_puts_them_right() {
    use survarium::v026g::match_msgs::players::{ItemLeft, Supplies};
    let dictionary = Dictionary::shared();
    let rounds = dictionary.item_named("ammo_7.62x25").unwrap().dict_id;
    let medkit = dictionary.item_named("medkit").unwrap().dict_id;
    let stack = |dict_id: u16, stored: u32| ItemLeft {
        dict_id,
        stack: true,
        stored,
        in_hand: None,
        condition: None,
        magazine: None,
        slot: None,
    };
    let mut players = alice_and_bob();
    // Alice fired 20 bullets and died once; her block, read when she was
    // dead, says 30 of her round's store and 3 of her 5 medkits are left.
    players[0].statistics.as_mut().unwrap().events[event::BULLET_FIRE][0] = 20;
    players[0].supplies = Some(Supplies {
        alive: false,
        kit: 0,
        inventory_read: false,
        items: vec![stack(rounds, 30), stack(medkit, 3)],
        hands_slot: None,
        carried_weight: None,
        carrying: None,
    });
    let prepare = |store: &GameAccounts| {
        let alice = store.get(10).unwrap();
        let mut alice = alice.locked();
        let kits = alice.add_item(medkit, 5);
        alice.kits[0].slots[13] = Some(crate::v026g::KitSlot {
            item_id: kits,
            count: 2,
        });
        alice.generic_money = 10_000;
        // The rank the factions sell their consumables at.
        for faction in 1..=4 {
            alice.add_reputation(faction, 60_000);
        }
        (alice.kits[0].slots[8].unwrap().item_id, kits)
    };

    // Autobuy, always on: the medkits are bought back (a round is no one's, never used up), and
    // the screen is told. (Too little silver: `autobuy`'s tests.)
    let store = accounts(&players);
    let (ammo, kits) = prepare(&store);
    let report = Results::new()
        .settle(&result(players), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    let reward = &report.players[0].reward;
    assert_eq!(reward.supplies_used, [(medkit, 2)]);
    let price = survarium::v026g::prices::price(medkit).unwrap().cost;
    assert_eq!(reward.spent.autobuy_consumables, [(2 * price, medkit)]);
    assert!(reward.spent.autobuy_ammo.is_empty());
    let alice = account(&store, 10);
    assert_eq!(alice.item(kits).unwrap().condition_or_stack, 5);
    // The round is as it was: no one's, full.
    assert_eq!(alice.item(ammo), crate::v026g::rounds::by_id(ammo));
    assert!(alice.inventory.iter().all(|item| item.dict_id != rounds));
    // Bob's block is not known and he fired nothing: nothing is taken.
    assert!(report.players[1].reward.supplies_used.is_empty());

    // The pushes: the inventory first, with the lists the client reads.
    let push = report
        .lobby_push(10, &alice, NOW, Some(wire::OwnRow { place: 1, favourite: None }), 7)
        .unwrap()
        .unwrap();
    let mut client = Client::signed_in();
    let read = client.receive_all(&push).unwrap();
    let Decoded::Inventory { spent, .. } = &read[1] else {
        panic!("the inventory goes first, after the scope reticles");
    };
    assert_eq!(*spent, reward.spent);
    // For a client that signed in after the match: the inventory again,
    // before the screen.
    let again = report.spent_inventory(10, &alice).unwrap().unwrap();
    assert_eq!(again, push[1]);
}

#[test]
fn a_report_whose_screen_may_be_open_is_kept_past_the_last_ones() {
    let players = alice_and_bob();
    let store = accounts(&players);
    let results = Results::new();
    results
        .settle(&result(players), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    // Alice is shown the screen; Bob is away.
    assert_eq!(results.take_unseen(10).unwrap().report.match_id, MATCH);
    // More matches than are kept end while her screen is open.
    for index in 0..KEPT as u32 + 5 {
        let next = as_match(0x1000 + index, result(alice_and_bob()));
        results.settle(&next, &store, &terms(), &mut Rng::new(3));
    }
    // A click on a row of her screen is still answered (`3D 00`).
    let found = results.find(MATCH).expect("the report of an open screen");
    assert!(found.player(10).is_some());
    assert!(found.player_details(2).unwrap().is_ok());
    // The others went as before: the last ones are kept.
    assert!(results.find(0x1000).is_none());
    assert!(results.find(0x1000 + 4).is_none());
    assert!(results.find(0x1000 + 5).is_some());
    assert_eq!(results.inner.locked().reports.len(), KEPT + 1);

    // A newer screen takes its place (the answer to `41 00` counts too).
    results.shown(10, 0x1000 + 5);
    let next = as_match(0x2000, result(alice_and_bob()));
    results.settle(&next, &store, &terms(), &mut Rng::new(3));
    assert!(results.find(MATCH).is_none());
    assert!(results.find(0x1000 + 5).is_some());
    assert_eq!(results.inner.locked().reports.len(), KEPT + 1);

    // And a screen is not waited for for ever.
    let mut inner = results.inner.locked();
    inner.make_room(quests::now() + SHOWN_FOR_SECONDS + 1);
    assert!(inner.shown.is_empty());
    assert!(inner.find(0x1000 + 5).is_none());
    assert_eq!(inner.reports.len(), KEPT - 1);
}

// ---- test bots (`bots`, `SRP_BOT_ACCOUNTS`) ----

/// `account_id` before its first match of the day, holding one quest, `quest`, and offered no other.
fn hold_a_quest(store: &GameAccounts, account_id: u32, quest: &survarium::v026g::quests::Quest) {
    let account = store.get(account_id).unwrap();
    let mut account = account.locked();
    account.extras.bonus = Default::default();
    quests::choose_faction(&mut account, quest.faction).unwrap();
    account.quests = vec![QuestInstance {
        instance_id: 50,
        quest_id: quest.id,
        games: 0,
        expires_at: NOW + 10_000,
    }];
    account.next_quest_instance = 51;
    no_new_quests(&mut account);
}

/// A match of one player against the server's bots ("Player vs Bots"), played to its end, is settled as the same match
/// of players is, number by number: the pay, the quest it meets, the day's victory and its doubling. Only the balance
/// rating is not moved (a bot of the server's is in it). So is a won mission, its story's bonus aside and with the gift of
/// a match's end turned on for it.
#[test]
fn a_match_against_bots_counts_quests_and_the_daily_bonus_as_any_match() {
    // Win with the base not robbed: this match meets it.
    let quest = Quests::shared().quest(10101).unwrap();
    let settle = |paid_as: PaidAs, fresh_day: bool| {
        let store = accounts(&alice_and_bob()[..1]);
        hold_a_quest(&store, 10, quest);
        if !fresh_day {
            store.get(10).unwrap().locked().extras.bonus = spent_day();
        }
        let outcome = MatchResult { paid_as, ..against_bots(MatchEnd::ModeRule, true) };
        let common = Terms { mission_gift: pay::Gift::AsAgainstBots, ..terms() };
        let report = Results::new()
            .settle(&outcome, &store, &common, &mut Rng::new(1))
            .unwrap();
        // The screen of the player comes out.
        assert!(report.stats_screen(10).unwrap().is_ok());
        (report.players[0].clone(), account(&store, 10))
    };
    let kinds = [PaidAs::WithBots, PaidAs::Mission];
    for (kind, fresh_day) in kinds.into_iter().flat_map(|kind| [(kind, true), (kind, false)]) {
        let (alice, after) = settle(kind, fresh_day);
        let (plain, plain_after) = settle(PaidAs::Normal, fresh_day);
        assert_eq!(alice.reward, plain.reward);
        assert_eq!(alice.full, plain.full);
        assert_eq!(alice.notices, plain.notices);
        assert_eq!(after.extras.bonus, plain_after.extras.bonus);
        assert_eq!(after.quests, plain_after.quests);
        assert_eq!(after.quest_cooldowns, plain_after.quest_cooldowns);
        assert_eq!(
            (after.generic_money, after.exp_total, after.reputation(1)),
            (plain_after.generic_money, plain_after.exp_total, plain_after.reputation(1))
        );
        assert_eq!(after.balance, Default::default());
    }

    let (doubled, after) = settle(PaidAs::WithBots, true);
    let (plain, _) = settle(PaidAs::WithBots, false);
    // The quest: paid in the day's first victory and past its third, its reputation twice in the first.
    let (_, points) = quest.reputation[0];
    for (alice, times) in [(&doubled, 2), (&plain, 1)] {
        assert_eq!(alice.reward.quest_money, quest.money);
        assert_eq!(alice.full.quest_money, quest.money);
        assert_eq!(alice.reward.quest_reputation, [(1, times * points)]);
        assert!(alice.notices.contains(&(QUEST_MESSAGE, "#q![50][10101]".to_owned())));
    }
    // The day's first victory: the rows' experience and reputation once more, no silver.
    assert!(doubled.reward.won && doubled.reward.daily_bonus && !plain.reward.daily_bonus);
    assert_eq!(crate::v026g::bonus::progress(&after), 1);
    assert_eq!(doubled.reward.money, plain.reward.money);
    assert!(plain.reward.experience > 0 && plain.reward.reputation > 0);
    assert_eq!(doubled.reward.experience, 2 * plain.reward.experience);
    assert_eq!(doubled.reward.reputation, 2 * plain.reward.reputation);
}

/// Of a match against bots that did not come to its own end, or that its player was not in at its end, neither the
/// quests nor the daily bonus count anything: no quest is paid or moved on, and the day is not even begun.
#[test]
fn a_match_against_bots_not_played_to_its_end_counts_no_quest_and_no_daily_bonus() {
    let quest = Quests::shared().quest(10101).unwrap();
    let cases = [
        // Left, or removed as idle, with nobody else in it: the match is over at once.
        (MatchEnd::Deserted, false),
        // Stood still (`SRP_PVB_STALL_S`), or its world lost.
        (MatchEnd::Deserted, true),
        // Left, or removed as idle, and the match went on to its end without it.
        (MatchEnd::TimeLimit, false),
        (MatchEnd::ModeRule, false),
    ];
    for (end, present) in cases {
        let case = format!("{end:?}, present {present}");
        let store = accounts(&alice_and_bob()[..1]);
        hold_a_quest(&store, 10, quest);
        let before = account(&store, 10);
        let report = Results::new()
            .settle(&against_bots(end, present), &store, &terms(), &mut Rng::new(1))
            .unwrap();
        let alice = &report.players[0];
        // Its side won, and the base was not robbed.
        assert!(alice.reward.won && alice.reward.forfeited, "{case}");
        assert_eq!((alice.reward.quest_money, alice.full.quest_money), (0, 0), "{case}");
        assert!(alice.reward.quest_reputation.is_empty() && !alice.reward.daily_bonus, "{case}");
        assert!(alice.notices.is_empty(), "{case}");
        let after = account(&store, 10);
        assert_eq!((after.quests, after.quest_cooldowns), (before.quests, before.quest_cooldowns), "{case}");
        assert_eq!(after.extras.bonus, Default::default(), "{case}");
    }
}

/// A room with bots and two people: the one who stayed to the end has its quest and the day's victory, the one who left
/// before has neither, though its side won. In a match of players the quests of one who left count, as they always did.
#[test]
fn of_two_people_against_bots_the_one_who_left_has_no_quest_and_no_daily_bonus() {
    let quest = Quests::shared().quest(10101).unwrap();
    let mut outcome = against_bots(MatchEnd::ModeRule, true);
    let mut carol = player(2, 0, "Carol", counters_of(0, &[(event::KILL, 5)]));
    (carol.left, carol.present_at_end) = (true, false);
    outcome.players.push(carol.clone());
    for paid_as in [PaidAs::WithBots, PaidAs::Normal] {
        let store = accounts(&[outcome.players[0].clone(), carol.clone()]);
        hold_a_quest(&store, 10, quest);
        hold_a_quest(&store, 12, quest);
        let outcome = MatchResult { paid_as, ..outcome.clone() };
        let report = Results::new()
            .settle(&outcome, &store, &terms(), &mut Rng::new(1))
            .unwrap();
        let (alice, carol) = (&report.players[0].reward, &report.players[2].reward);
        assert_eq!((alice.quest_money, alice.daily_bonus), (quest.money, true), "{paid_as:?}");
        assert_eq!((carol.standing, carol.won), (Standing::Left, true), "{paid_as:?}");
        let quests = if paid_as == PaidAs::WithBots { 0 } else { quest.money };
        assert_eq!((carol.quest_money, carol.daily_bonus), (quests, false), "{paid_as:?}");
        assert_eq!(account(&store, 12).extras.bonus, Default::default(), "{paid_as:?}");
    }
}

/// The least number of actions is for the flat silver and the drop alone: a player who did nothing in a match against
/// bots, and stayed to its end, has its quest and the day's victory.
#[test]
fn the_least_number_of_actions_against_bots_is_not_asked_for_quests_and_the_daily_bonus() {
    let quest = Quests::shared().quest(10101).unwrap();
    let store = accounts(&alice_and_bob()[..1]);
    hold_a_quest(&store, 10, quest);
    let mut outcome = against_bots(MatchEnd::ModeRule, true);
    outcome.players[0] = player(0, 0, "Alice", counters_of(0, &[(event::DEATH, 2)]));
    let common = Terms { pvb_min_actions: 8, finish_silver: pay::FINISH_SILVER, ..terms() };
    let report = Results::new().settle(&outcome, &store, &common, &mut Rng::new(1)).unwrap();
    let alice = &report.players[0].reward;
    assert_eq!((alice.score, alice.drop), (0, None));
    assert!(alice.money < pay::FINISH_SILVER, "{alice:?}");
    assert_eq!((alice.quest_money, alice.daily_bonus), (quest.money, true));
}

/// Who came late into a match against bots has its quest and the day's victory only after [`COUNTED_STAY_MS`] in it, over
/// all its stays, a place it left and came back from too; one in it from play's start always. The pay asks for none of
/// it, and a match of players neither.
#[test]
fn a_late_joiner_against_bots_counts_after_three_minutes_in_the_match() {
    let quest = Quests::shared().quest(10101).unwrap();
    // A match `played` seconds long, of which Alice was in for `stays`: each a place of its own, all but the last left.
    let counted = |paid_as: PaidAs, played: u32, stays: &[u32]| {
        let store = accounts(&alice_and_bob()[..1]);
        hold_a_quest(&store, 10, quest);
        let mut outcome = MatchResult {
            paid_as,
            played_ms: Some(played * 1000),
            ..against_bots(MatchEnd::ModeRule, true)
        };
        let alice = outcome.players.remove(0);
        for (index, stay) in stays.iter().enumerate() {
            let last = index + 1 == stays.len();
            outcome.players.push(PlayerResult {
                place: index as u8 + 2,
                time_in_match_ms: stay * 1000,
                present_at_end: last,
                left: !last,
                ..alice.clone()
            });
        }
        let report = Results::new().settle(&outcome, &store, &terms(), &mut Rng::new(1)).unwrap();
        let reward = &report.player(10).unwrap().reward;
        assert!(reward.won && !reward.forfeited && reward.money > 0 && reward.experience > 0);
        assert_eq!(reward.quest_money > 0, reward.daily_bonus, "both or neither: {reward:?}");
        assert_eq!(account(&store, 10).extras.bonus.day, u8::from(reward.daily_bonus));
        reward.daily_bonus
    };
    let bots = |played, stays: &[u32]| counted(PaidAs::WithBots, played, stays);
    assert_eq!(COUNTED_STAY_MS, 180_000);
    assert!(!bots(600, &[30]), "joined half a minute before the end");
    assert!(bots(600, &[240]), "four minutes before");
    assert!(!bots(600, &[179]) && bots(600, &[180]));
    // In it from the start (the countdown is in its time) of a match of two minutes; not who came ten seconds into it.
    assert!(bots(120, &[135]) && !bots(120, &[110]));
    // Left and came back: the time of every stay, none anew.
    assert!(bots(600, &[400, 30]), "a stay made before it left is not lost");
    assert!(bots(600, &[60, 70, 50]) && !bots(600, &[60, 60, 30]));
    assert!(counted(PaidAs::Normal, 600, &[30]), "a match of players asks for no stay");
}

/// On a player's own server ([`Terms::offline`]) the same match counts for neither, and pays what it pays past the day's
/// third victory.
#[test]
fn an_offline_match_against_bots_counts_no_quest_and_no_daily_bonus() {
    let quest = Quests::shared().quest(10101).unwrap();
    let settle = |common: Terms, bonus: crate::v026g::extras::DailyBonus| {
        let store = accounts(&alice_and_bob()[..1]);
        hold_a_quest(&store, 10, quest);
        store.get(10).unwrap().locked().extras.bonus = bonus;
        let before = account(&store, 10);
        let report = Results::new()
            .settle(&against_bots(MatchEnd::ModeRule, true), &store, &common, &mut Rng::new(1))
            .unwrap();
        (report.players[0].reward.clone(), before, account(&store, 10))
    };
    let (offline, before, after) = settle(terms().offline(), Default::default());
    assert!(offline.won && !offline.daily_bonus);
    assert_eq!((offline.quest_money, offline.quest_reputation.len()), (0, 0));
    assert_eq!((after.quests, after.quest_cooldowns), (before.quests, before.quest_cooldowns));
    assert_eq!(after.extras.bonus, Default::default());
    let (online, ..) = settle(terms(), spent_day());
    assert!(!online.daily_bonus && online.quest_money > 0);
    assert_eq!(
        (offline.money, offline.experience, offline.reputation),
        (online.money, online.experience, online.reputation)
    );
}

/// The day's three doubled victories and the run of days are one count for matches of players and matches against bots.
#[test]
fn victories_against_bots_run_through_the_days_as_any_do() {
    let store = accounts(&alice_and_bob()[..1]);
    store.get(10).unwrap().locked().extras.bonus = Default::default();
    let results = Results::new();
    let mut settled = 0;
    let mut settle = |day: u64, outcome: MatchResult| {
        settled += 1;
        let outcome = as_match(MATCH + settled, outcome);
        let common = Terms { now: NOW + day * 86_400, ..terms() };
        let report = results.settle(&outcome, &store, &common, &mut Rng::new(1)).unwrap();
        let after = account(&store, 10);
        let place = after.extras.bonus.day;
        (report.players[0].reward.daily_bonus, place, crate::v026g::bonus::progress(&after))
    };
    let won = |paid_as| MatchResult { paid_as, ..against_bots(MatchEnd::ModeRule, true) };
    // The first day: its three victories, made in either kind, and a fourth that is a plain one.
    assert_eq!(settle(0, won(PaidAs::WithBots)), (true, 1, 1));
    assert_eq!(settle(0, won(PaidAs::Normal)), (true, 1, 2));
    assert_eq!(settle(0, won(PaidAs::WithBots)), (true, 1, 3));
    assert_eq!(settle(0, won(PaidAs::WithBots)), (false, 1, 3));
    // The next day begins with a match against bots played to its end, lost too; not with one left.
    assert_eq!(settle(1, against_bots(MatchEnd::Deserted, false)), (false, 1, 3));
    let lost = MatchResult { winner: Some(1), ..won(PaidAs::WithBots) };
    assert_eq!(settle(1, lost), (false, 2, 0));
    assert_eq!(settle(1, won(PaidAs::WithBots)), (true, 2, 1));
    // Three were not made: the place is played for again.
    assert_eq!(settle(2, won(PaidAs::WithBots)), (true, 2, 1));
}

/// In the modes where every player is alone a quest is met against bots as against players: a victory is the first place
/// by the mode's own measure (the most kills, the longest held battery, the highest climb), the kills are the player's
/// own whatever its place, and the battery goals are met by nobody.
#[test]
fn a_lone_match_against_bots_meets_the_quests_a_lone_match_of_players_meets() {
    use survarium::v026g::quests::kind;
    let of = |wanted: u32| {
        Quests::shared()
            .quests
            .iter()
            .filter(|quest| quest.faction == 1 && quest.kind == wanted)
            .min_by_key(|quest| quest.n)
            .expect("one of the Scavengers'")
    };
    let kills = of(kind::KILL_ENEMIES);
    let enough = u16::try_from(kills.n).unwrap();
    // Alice alone against one bot, first in the mode's own order or not; the kills say it in a free-for-all alone.
    let lone = |mode: GameMode, first: bool, paid_as: PaidAs| {
        let bots = if (mode == GameMode::FreeForAll) == first { enough - 1 } else { enough + 1 };
        let mut players = ffa_players(&[("Alice", enough, 2), ("Bot", bots, 2)]);
        (players[1].driven, players[1].account_id, players[1].session_id) = (true, 0, 0);
        match mode {
            GameMode::CatchTheBattery => {
                let held = |seconds| Some(catch_battery::Limits::new(seconds, 1).unwrap().target());
                players[0].held = held(if first { 60 } else { 20 });
                players[1].held = held(40);
            }
            GameMode::ArmsRace => {
                players[0].climb = Some(if first { Climb::Won } else { Climb::Climbing { progress: 3 } });
                players[1].climb = Some(Climb::Climbing { progress: 9 });
            }
            _ => {}
        }
        MatchResult { mode, paid_as, trusted_by: 1, ..ffa_result(players) }
    };
    for mode in [GameMode::FreeForAll, GameMode::CatchTheBattery, GameMode::ArmsRace] {
        for first in [true, false] {
            for wanted in kind::NAMES.map(|(wanted, _)| wanted) {
                if !Quests::shared().quests.iter().any(|quest| quest.faction == 1 && quest.kind == wanted) {
                    continue;
                }
                let quest = of(wanted);
                let settle = |paid_as: PaidAs| {
                    let outcome = lone(mode, first, paid_as);
                    let store = accounts(&outcome.players[..1]);
                    hold_a_quest(&store, 10, quest);
                    let report = Results::new().settle(&outcome, &store, &terms(), &mut Rng::new(1)).unwrap();
                    let after = account(&store, 10);
                    let games = after.quests.iter().find(|held| held.instance_id == 50).map(|held| held.games);
                    (report.players[0].reward.clone(), games)
                };
                let case = format!("{mode:?}, first {first}, {}", quest.name);
                let (alice, games) = settle(PaidAs::WithBots);
                assert_eq!((alice.clone(), games), settle(PaidAs::Normal), "{case}");
                assert_eq!((alice.won, alice.daily_bonus), (first, first), "{case}");
                let met = alice.quest_money > 0;
                assert_eq!(met, games.is_none(), "{case}");
                match wanted {
                    kind::KILL_ENEMIES => assert!(met, "{case}"),
                    kind::WIN_GAMES => assert!(met == (first && quest.max_games == 1), "{case}"),
                    kind::BRING_ITEMS | kind::STEAL_BOX | kind::WIN_SCORE | kind::DEFEND_ITEMS => assert!(!met, "{case}"),
                    // The others ask for what these two did not do, or for a ratio.
                    _ => assert!(first || !quest.needs_win() || !met, "{case}"),
                }
                if wanted == kind::WIN_GAMES && quest.max_games > 1 {
                    assert_eq!(games, Some(u32::from(first)), "{case}");
                }
            }
        }
    }
}

/// Alice alone against Bob, one of the server's bots: the match against
/// bots of [`a_match_against_bots_counts_quests_and_the_daily_bonus_as_any_match`], ended
/// by `end` with Alice in it at the end or not.
fn against_bots(end: MatchEnd, present_at_end: bool) -> MatchResult {
    let mut players = alice_and_bob();
    players[1].driven = true;
    players[1].account_id = 0;
    players[1].session_id = 0;
    players[0].present_at_end = present_at_end;
    players[0].left = !present_at_end;
    let mut outcome = result(players);
    outcome.trusted_by = 1;
    outcome.paid_as = PaidAs::WithBots;
    outcome.end = end;
    outcome
}

/// Alice's account for [`against_bots`]: a faction chosen (so a match
/// would pay reputation), a drop card in hand.
fn against_bots_account() -> (GameAccounts, u32) {
    let store = accounts(&alice_and_bob()[..1]);
    let alice = store.get(10).unwrap();
    let mut alice = alice.locked();
    quests::choose_faction(&mut alice, 1).unwrap();
    let card = Dictionary::shared().item_named(DROP_CARD).unwrap().dict_id;
    let cards = alice.add_item(card, 3);
    drop(alice);
    (store, cards)
}

/// A match against bots pays only when it came to its own end (the mode's
/// rule or the time limit) with its player in it (the owner's of
/// 2026-10-23): one its player left (the match is over at once, everyone
/// gone: `Deserted`), stood still in (`SRP_PVB_STALL_S`: `Deserted` with
/// the player still in) or left before the end pays nothing, takes no
/// drop card and rolls no drop. One played to its end pays its share.
#[test]
fn a_match_against_bots_pays_only_when_played_to_its_end() {
    let common = terms();
    // Played to its end, by the time limit or by the mode's rule: paid.
    for end in [MatchEnd::TimeLimit, MatchEnd::ModeRule] {
        let (store, _) = against_bots_account();
        let report = Results::new()
            .settle(&against_bots(end, true), &store, &common, &mut Rng::new(1))
            .unwrap();
        let alice = &report.players[0].reward;
        assert!(!alice.forfeited, "{end:?}");
        assert_eq!(alice.standing, Standing::Finished);
        assert!(alice.money > 0 && alice.experience > 0 && alice.reputation > 0);
        assert!(alice.drop_chance > 0.0);
    }

    // Over before its end, or without its player at the end.
    let cases = [
        // Left: the match is over at once, as one everyone left.
        (MatchEnd::Deserted, false),
        // Stood still (or its world lost) with the player in it.
        (MatchEnd::Deserted, true),
        // Left, and the end came before the match was let go.
        (MatchEnd::TimeLimit, false),
        (MatchEnd::ModeRule, false),
    ];
    for (end, present) in cases {
        let (store, cards) = against_bots_account();
        let before = account(&store, 10);
        let results = Results::new();
        let report = results
            .settle(&against_bots(end, present), &store, &common, &mut Rng::new(1))
            .unwrap();
        let case = format!("{end:?}, present {present}");
        let alice = &report.players[0];
        let reward = &alice.reward;
        assert!(reward.forfeited, "{case}");
        assert_eq!(
            (
                reward.experience,
                reward.money,
                reward.reputation,
                reward.quest_money
            ),
            (0, 0, 0, 0),
            "{case}: {reward:?}"
        );
        assert!(reward.levels.is_empty() && reward.reputation_levels.is_empty());
        assert_eq!(reward.level_money, 0);
        assert_eq!((reward.drop, reward.drop_chance), (None, 0.0), "{case}");
        assert!(!reward.daily_bonus);
        assert_eq!(alice.full.dropped, None);
        assert_eq!(alice.full.drop_chances, [0.0; 4]);
        assert!(alice.notices.is_empty());
        // The screen's cells: the counts, and nothing paid for them.
        for component in &alice.full.components {
            for &(_, money, experience, reputation) in &component.columns {
                assert_eq!((money, experience, reputation), (0, 0, 0), "{case}");
            }
        }
        assert!(report.stats_screen(10).is_some());
        let after = account(&store, 10);
        assert_eq!(after.generic_money, before.generic_money, "{case}");
        assert_eq!(after.exp_total, before.exp_total, "{case}");
        assert_eq!(after.reputation(1), before.reputation(1), "{case}");
        // Nor does a drop card turn it into a roll.
        let mut rng = Rng::new(5);
        let refused = use_card_of(&results, &store, MATCH, 10, cards, &mut rng);
        if present {
            assert_eq!(refused, Err(DropCardRefusal::Forfeited), "{case}");
        } else {
            assert_eq!(
                refused,
                Err(DropCardRefusal::NotFinished(Standing::Left)),
                "{case}"
            );
        }
    }
    assert_eq!(
        DropCardRefusal::Forfeited.to_string(),
        "a match against bots not played to its end"
    );
}

#[test]
fn a_match_against_bots_played_to_its_end_pays_the_same_base_rates() {
    let (store, _) = against_bots_account();
    let common = Terms { pvb_min_actions: 0, ..Terms::at(NOW) };
    let report = Results::new()
        .settle(
            &against_bots(MatchEnd::TimeLimit, true),
            &store,
            &common,
            &mut Rng::new(1),
        )
        .unwrap();
    let alice = &report.players[0];

    let (store, _) = against_bots_account();
    let mut reference = against_bots(MatchEnd::TimeLimit, true);
    reference.paid_as = PaidAs::Normal;
    let reference = Results::new()
        .settle(&reference, &store, &common, &mut Rng::new(1))
        .unwrap();
    let reference = &reference.players[0];
    assert!(alice.reward.money > 0 && alice.reward.experience > 0);
    assert_eq!(alice.reward.money, reference.reward.money);
    assert_eq!(alice.reward.experience, reference.reward.experience);
    assert_eq!(alice.reward.reputation, reference.reward.reputation);
    assert_eq!(alice.full.components, reference.full.components);
    assert!(!alice.reward.forfeited && !reference.reward.forfeited);
}

/// A match against bots played to its end gives its drop every time,
/// but none to a player whose score is 0 (the
/// owner's of 2026-12-03). A match of players drops for a score of 0 too.
#[test]
fn a_match_against_bots_always_drops_but_for_a_score_of_0() {
    let common = terms();
    let settle = |paid_as: PaidAs, scored: bool, seed: u64| {
        let (store, _) = against_bots_account();
        let mut outcome = against_bots(MatchEnd::TimeLimit, true);
        outcome.paid_as = paid_as;
        if !scored {
            // Alice did nothing that scores.
            outcome.players[0] = player(0, 0, "Alice", counters_of(0, &[(event::DEATH, 2)]));
        }
        let report = Results::new()
            .settle(&outcome, &store, &common, &mut Rng::new(seed))
            .unwrap();
        report.players[0].clone()
    };
    for seed in 1..=20 {
        let alice = settle(PaidAs::WithBots, true, seed);
        assert!(alice.reward.score > 0);
        assert!(alice.reward.drop.is_some(), "seed {seed}");
        assert!(alice.full.dropped.is_some());
        assert_eq!(alice.full.drop_chances, [1.0, 0.0, 0.0, 0.0]);

        // A score of 0: paid as the match is, and nothing found or shown.
        let alice = settle(PaidAs::WithBots, false, seed);
        assert_eq!(alice.reward.score, 0);
        assert!(!alice.reward.forfeited && alice.reward.money > 0);
        assert_eq!((alice.reward.drop, alice.reward.drop_chance), (None, 0.0), "seed {seed}");
        assert_eq!((&alice.full.dropped, alice.full.drop_chances), (&None, [0.0; 4]));
    }
    assert!(settle(PaidAs::Normal, false, 1).reward.drop.is_some());
}

/// Completion silver uses the same amount in qualifying bot matches.
#[test]
fn a_match_against_bots_pays_the_full_finishers_silver() {
    let settle = |end: MatchEnd, present: bool, finish_silver: u32| {
        let (store, _) = against_bots_account();
        let common = Terms {
            finish_silver,
            ..terms()
        };
        let report = Results::new()
            .settle(&against_bots(end, present), &store, &common, &mut Rng::new(1))
            .unwrap();
        let alice = &report.players[0];
        (alice.reward.clone(), columns(&alice.full, 2))
    };
    let (plain, plain_cell) = settle(MatchEnd::TimeLimit, true, 0);
    let (paid, paid_cell) = settle(MatchEnd::TimeLimit, true, pay::FINISH_SILVER);
    assert!(!paid.forfeited && plain.money > 0);
    assert_eq!(paid.money, plain.money + pay::FINISH_SILVER);
    assert_eq!(paid_cell.1, plain_cell.1 + pay::FINISH_SILVER);
    assert_eq!(paid.experience, plain.experience);
    for (end, present) in [
        (MatchEnd::Deserted, false),
        (MatchEnd::Deserted, true),
        (MatchEnd::TimeLimit, false),
        (MatchEnd::ModeRule, false),
    ] {
        let (reward, cell) = settle(end, present, pay::FINISH_SILVER);
        assert!(reward.forfeited, "{end:?}, present {present}");
        assert_eq!((reward.money, cell.1), (0, 0), "{end:?}, present {present}");
    }
}

/// The rule is for matches against bots only: a match of players that
/// everyone left pays those who left what their counters made, as
/// before, and one that ended by its time pays as before.
#[test]
fn a_match_of_players_left_early_pays_as_before() {
    let mut players = alice_and_bob();
    for player in &mut players {
        player.present_at_end = false;
        player.left = true;
    }
    let mut outcome = result(players.clone());
    outcome.end = MatchEnd::Deserted;
    let store = accounts(&players);
    let report = Results::new()
        .settle(&outcome, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    for player in &report.players {
        let reward = &player.reward;
        assert_eq!(reward.standing, Standing::Left);
        assert!(!reward.forfeited);
        assert!(reward.money > 0 && reward.experience > 0, "{reward:?}");
    }

    let store = accounts(&alice_and_bob());
    let report = Results::new()
        .settle(&result(alice_and_bob()), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    for player in &report.players {
        assert!(!player.reward.forfeited);
        assert!(player.reward.money > 0 && player.reward.experience > 0);
    }
}

/// A report kept before the rule has no `forfeited`: it is read as one
/// that paid.
#[test]
fn a_reward_kept_without_the_forfeited_mark_is_not_forfeited() {
    let (store, _) = against_bots_account();
    let report = Results::new()
        .settle(
            &against_bots(MatchEnd::Deserted, false),
            &store,
            &terms(),
            &mut Rng::new(3),
        )
        .unwrap();
    assert!(report.players[0].reward.forfeited);
    let mut body = serde_json::to_value(&*report).unwrap();
    body["players"][0]["reward"]
        .as_object_mut()
        .unwrap()
        .remove("forfeited")
        .unwrap();
    let rows = vec![(report_key(MATCH), body.to_string())];
    let [kept] = &kept_reports(&rows)[..] else {
        panic!("one report kept");
    };
    assert!(!kept.players[0].reward.forfeited);
}

/// Alice and Bob, and Carol, who came late (two minutes before the end)
/// and stayed: each with the Scavengers' first quest (win with the base not
/// robbed), which the match meets for Alice and Carol, and the day's first
/// victory to come.
fn private_room_players() -> (Vec<PlayerResult>, impl Fn() -> GameAccounts) {
    let mut players = alice_and_bob();
    let mut carol = player(2, 0, "Carol", counters_of(0, &[(event::KILL, 1)]));
    carol.time_in_match_ms = 120_000;
    players.push(carol);
    let fresh = {
        let players = players.clone();
        move || {
            let store = accounts(&players);
            for player in &players {
                let account = store.get(player.account_id).unwrap();
                let mut account = account.locked();
                account.extras.bonus = Default::default();
                quests::choose_faction(&mut account, 1).unwrap();
                account.quests = vec![QuestInstance {
                    instance_id: 50,
                    quest_id: 10101,
                    games: 0,
                    expires_at: NOW + 10_000,
                }];
                account.next_quest_instance = 51;
            }
            store
        }
    };
    (players, fresh)
}

/// A room with a PIN's match pays nobody in it anything, the late joiner
/// neither, and takes nothing (the owner's of 2026-10-20): no experience,
/// silver, reputation, quest, daily bonus or drop, no wear and no
/// supplies; every account is as it was. Its screen still comes out with
/// the match's numbers. The same match of a room without a PIN pays them.
#[test]
fn a_private_rooms_match_pays_nobody_anything() {
    let (players, fresh) = private_room_players();
    let quest = Quests::shared().quest(10101).unwrap();

    let store = fresh();
    let plain = Results::new()
        .settle(&result(players.clone()), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    assert_eq!(plain.paid_as, PaidAs::Normal);
    for player in &plain.players {
        let reward = &player.reward;
        assert!(reward.experience > 0 && reward.money > 0, "{reward:?}");
        assert!(reward.reputation > 0 && reward.drop_chance > 0.0);
    }
    assert!(plain.players[0].reward.quest_money >= quest.money);
    assert!(plain.players[0].reward.daily_bonus);

    let mut private = result(players);
    private.paid_as = PaidAs::PrivateRoom;
    let store = fresh();
    let before: Vec<Account> = (10..=12).map(|id| account(&store, id)).collect();
    let report = Results::new()
        .settle(&private, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    assert_eq!(report.paid_as, PaidAs::PrivateRoom);
    assert_eq!(report.players.len(), 3);
    for (player, before) in report.players.iter().zip(&before) {
        let reward = &player.reward;
        assert_eq!(reward.standing, Standing::Finished);
        assert_eq!(
            (
                reward.experience,
                reward.money,
                reward.reputation,
                reward.quest_money
            ),
            (0, 0, 0, 0),
            "{reward:?}"
        );
        assert!(reward.quest_reputation.is_empty() && reward.levels.is_empty());
        assert_eq!(reward.level_money, 0);
        assert_eq!((reward.drop, reward.drop_chance), (None, 0.0));
        assert!(!reward.daily_bonus);
        assert!(reward.supplies_used.is_empty());
        assert!(player.notices.is_empty());
        assert_eq!(player.full.quest_money, 0);
        assert_eq!(player.full.dropped, None);
        assert_eq!(player.full.drop_chances, [0.0; 4]);
        assert_eq!(account(&store, player.account_id), *before);
    }
    // The screen: who won, the rows and their scores; nothing paid.
    assert_eq!(report.stats.winner_team, 0);
    assert_eq!(report.stats.rows.len(), 3);
    assert!(report.stats.rows[0].score > 0);
    assert_eq!(
        report.players[0].reward.score,
        plain.players[0].reward.score
    );
    for id in 10..=12 {
        assert!(report.stats_screen(id).is_some());
    }
}

/// A room with bots that humans filled has no bot left in it, and is still
/// a match against bots by its kind: paid as one, and nobody's balance rating
/// moves.
#[test]
fn a_room_with_bots_filled_by_humans_moves_no_balance_rating() {
    let (players, fresh) = private_room_players();
    let mut with_bots = result(players);
    with_bots.paid_as = PaidAs::WithBots;
    let store = fresh();
    let before = balances(&store, &with_bots.players);
    let report = Results::new()
        .settle(&with_bots, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    assert_eq!(report.paid_as, PaidAs::WithBots);
    for player in &report.players {
        let reward = &player.reward;
        assert!(reward.experience > 0 && reward.money > 0, "{reward:?}");
    }
    assert_eq!(balances(&store, &with_bots.players), before);
}

/// A room with a PIN's match takes no drop card ("private match"); a
/// match of a room without one does.
#[test]
fn a_private_rooms_match_takes_no_drop_card() {
    let players = alice_and_bob();
    let store = accounts(&players);
    let results = Results::new();
    let card = Dictionary::shared().item_named(DROP_CARD).unwrap().dict_id;
    let cards = store.get(10).unwrap().locked().add_item(card, 3);
    let mut private = result(players.clone());
    private.paid_as = PaidAs::PrivateRoom;
    results
        .settle(&private, &store, &terms(), &mut Rng::new(3))
        .unwrap();
    let mut rng = Rng::new(5);
    assert_eq!(
        use_card_of(&results, &store, MATCH, 10, cards, &mut rng),
        Err(DropCardRefusal::Private)
    );
    assert_eq!(DropCardRefusal::Private.to_string(), "private match");
    // One not in the match is refused as that, private or not.
    let erin_cards = store.get_or_create(14, "Erin").locked().add_item(card, 3);
    assert_eq!(
        use_card_of(&results, &store, MATCH, 14, erin_cards, &mut rng),
        Err(DropCardRefusal::NotAPlayer)
    );

    let plain = as_match(MATCH + 1, result(players));
    results
        .settle(&plain, &store, &terms(), &mut Rng::new(3))
        .unwrap();
    assert_eq!(
        use_card_of(&results, &store, MATCH + 1, 10, cards, &mut rng).map(|(_, left)| left),
        Ok(2)
    );
}

/// A report is kept with the marks `private`, `vs_bots` and `mission`, and read
/// back as it was paid. One kept before missions has no `mission`: it is read as
/// it was. A server from before missions reads a mission's as one that paid
/// nothing. One kept before rooms with a PIN paid nothing has no `private`: it is
/// read as a match that paid. One kept before matches against bots were marked
/// has no `vs_bots`: it is read as PvP.
#[test]
fn a_report_kept_without_the_private_mark_is_not_private() {
    for (paid_as, marks) in [
        (PaidAs::Normal, (false, false, false)),
        (PaidAs::PrivateRoom, (true, false, false)),
        (PaidAs::WithBots, (false, true, false)),
        (PaidAs::Mission, (true, false, true)),
    ] {
        let players = alice_and_bob();
        let store = accounts(&players);
        let mut outcome = result(players);
        outcome.paid_as = paid_as;
        let report = Results::new()
            .settle(&outcome, &store, &terms(), &mut Rng::new(3))
            .unwrap();
        let mut body = serde_json::to_value(&*report).unwrap();
        let kept_marks = (body["private"].as_bool(), body["vs_bots"].as_bool(), body["mission"].as_bool());
        assert_eq!(kept_marks, (Some(marks.0), Some(marks.1), Some(marks.2)));
        let kept = kept_reports(&[(report_key(MATCH), body.to_string())]);
        assert_eq!(kept[0].paid_as, paid_as);
        // The bytes as the server before missions wrote them, and reads them.
        body.as_object_mut().unwrap().remove("mission").unwrap();
        let [old] = &kept_reports(&[(report_key(MATCH), body.to_string())])[..] else {
            panic!("one report kept");
        };
        let before = match paid_as {
            PaidAs::Mission => PaidAs::PrivateRoom,
            PaidAs::Normal | PaidAs::PrivateRoom | PaidAs::WithBots => paid_as,
        };
        assert_eq!(old.paid_as, before);
        body.as_object_mut().unwrap().remove("private").unwrap();
        body.as_object_mut().unwrap().remove("vs_bots").unwrap();
        let [kept] = &kept_reports(&[(report_key(MATCH), body.to_string())])[..] else {
            panic!("one report kept");
        };
        assert_eq!(kept.paid_as, PaidAs::Normal);
        assert_eq!(kept.match_id, MATCH);
    }
}

#[test]
fn a_match_with_a_test_bot_pays_the_bot_no_daily_bonus() {
    // Bob is a bot, and wins: neither has played today.
    let mut players = alice_and_bob();
    players[1].statistics = None;
    players[1].score = 0;
    let mut outcome = result(players.clone());
    outcome.winner = Some(1);
    outcome.trusted_by = 1;
    let fresh = |store: &GameAccounts| {
        for id in [10, 11] {
            store.get(id).unwrap().locked().extras.bonus = Default::default();
        }
    };

    // With the setting off Bob is a player as any other: the day's first
    // victory is doubled for him.
    let store = accounts(&players);
    fresh(&store);
    let plain = Results::new()
        .settle(&outcome, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    assert!(plain.players[1].reward.daily_bonus);
    assert_ne!(account(&store, 11).extras.bonus, Default::default());

    // Named as a bot: no daily bonus and no run of days for him, and the rest is settled as for any account (a bot has
    // no counters: it is paid for staying and for the win).
    let store = accounts(&players);
    fresh(&store);
    store.set_bots(&["bob".to_owned()]);
    let report = Results::new()
        .settle(&outcome, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    let (alice, bob) = (&report.players[0], &report.players[1]);
    assert!(bob.reward.won && !bob.reward.daily_bonus);
    assert_eq!(account(&store, 11).extras.bonus, Default::default());
    assert!(bob.reward.experience > 0 && bob.reward.money > 0);
    assert!(bob.reward.experience < plain.players[1].reward.experience);
    // Alice, a real player, is paid what she was without the setting.
    assert_eq!(alice.reward.experience, plain.players[0].reward.experience);
    assert_eq!(alice.reward.money, plain.players[0].reward.money);
    // The results screen of each still comes out.
    for id in [10, 11] {
        assert!(report.stats_screen(id).is_some());
    }
}

#[test]
fn a_match_with_a_server_bot_leaves_nothing_for_account_0() {
    // Bob's place is the match server's own bot (as against bots): no
    // account, no session.
    let mut players = alice_and_bob();
    let store = accounts(&players);
    players[1].driven = true;
    (players[1].session_id, players[1].account_id) = (0, 0);
    players[1].statistics = None;
    players[1].score = 0;
    let mut outcome = result(players);
    outcome.paid_as = PaidAs::WithBots;
    outcome.winner = Some(0);
    outcome.trusted_by = 1;
    let results = Results::new();
    let report = results
        .settle(&outcome, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    // Alice is paid for her win.
    let alice = &report.players[0];
    assert!(alice.reward.won && alice.reward.money > 0);
    assert!(report.stats_screen(10).is_some());
    // Nothing is kept for an account 0 to be shown.
    assert!(!results.has_unseen(0));
}

/// The players' accounts ([`accounts`]) kept in `repository`.
fn kept_accounts(players: &[PlayerResult], repository: &MemoryGameRepository) -> GameAccounts {
    let store = GameAccounts::with_repository(Box::new(repository.clone())).unwrap();
    for player in players {
        let account = store.get_or_create(player.account_id, &player.name);
        let mut account = account.locked();
        if account.exp_total == 0 {
            only_the_pistol(&mut account);
            account.exp_total = PLAYED;
            account.extras.bonus = spent_day();
        }
    }
    store
}

fn at(now: u64) -> Terms {
    Terms { now, ..terms() }
}

fn match_of(match_id: u32) -> MatchResult {
    as_match(match_id, result(alice_and_bob()))
}

/// An update of the server restarts srp. Until 2026-10-12 that forgot the
/// results screens not shown yet (with their notices) and started every account's play period anew.
#[test]
fn a_restart_keeps_the_screens_not_shown_and_the_play_periods() {
    let players = alice_and_bob();
    let repository = MemoryGameRepository::default();
    // The same matches with no restart in between, to compare with.
    let plain_store = accounts(&players);
    let plain = Arc::new(Results::new());

    let store = kept_accounts(&players, &repository);
    quests::choose_faction(&mut store.get(10).unwrap().locked(), 1).unwrap();
    quests::choose_faction(&mut plain_store.get(10).unwrap().locked(), 1).unwrap();
    let results = Results::attached(&store);
    for (index, now) in [NOW, NOW + 900].into_iter().enumerate() {
        let result = match_of(MATCH + index as u32);
        let seed = 5 + index as u64;
        results
            .settle(&result, &store, &at(now), &mut Rng::new(seed))
            .unwrap();
        plain
            .settle(&result, &plain_store, &at(now), &mut Rng::new(seed))
            .unwrap();
        // The lobby flushes after a match.
        store.flush();
    }
    // Bob is shown his screen; Alice never came back to the lobby.
    for results in [&results, &plain] {
        assert_eq!(results.take_unseen(11).unwrap().report.match_id, MATCH + 1);
    }
    store.flush();
    let first = results.find(MATCH).unwrap();
    let second = results.find(MATCH + 1).unwrap();
    assert!(!first.notices_for(10).is_empty());
    drop(results);
    drop(store);

    // srp starts again on the same database.
    let store = kept_accounts(&players, &repository);
    let results = Results::attached(&store);
    // The reports are what they were, to the last number.
    assert_eq!(results.find(MATCH).unwrap(), first);
    assert_eq!(results.find(MATCH + 1).unwrap(), second);
    assert!(results.find(MATCH + 2).is_none());
    // A row of the screen can be asked for, as before.
    let mut client = Client::signed_in();
    client
        .receive(
            &results
                .find(MATCH)
                .unwrap()
                .stats_screen(10)
                .unwrap()
                .unwrap(),
        )
        .unwrap();
    client
        .receive(
            &results
                .find(MATCH)
                .unwrap()
                .player_details(2)
                .unwrap()
                .unwrap(),
        )
        .unwrap();
    // Bob saw his.
    assert!(!results.has_unseen(11));
    // Alice's third match of the period is her third: the report, with
    // the drop chance's play time part, is the one of no restart.
    let third = match_of(MATCH + 2);
    let kept = results
        .settle(&third, &store, &at(NOW + 1800), &mut Rng::new(7))
        .unwrap();
    let expected = plain
        .settle(&third, &plain_store, &at(NOW + 1800), &mut Rng::new(7))
        .unwrap();
    assert_eq!(
        kept.players[0].full.drop_chances,
        expected.players[0].full.drop_chances
    );
    assert_eq!(kept.players[0].reward, expected.players[0].reward);
    // She is shown the last screen and the notices of all three.
    assert!(results.has_unseen(10));
    let unseen = results.take_unseen(10).unwrap();
    let plain_unseen = plain.take_unseen(10).unwrap();
    assert_eq!(unseen.report.match_id, MATCH + 2);
    assert_eq!(unseen.notices, plain_unseen.notices);
    assert!(unseen.notices.len() >= first.notices_for(10).len());
    store.flush();
    drop(results);
    drop(store);

    // And once more: nothing is shown twice.
    let store = kept_accounts(&players, &repository);
    let results = Results::attached(&store);
    assert!(!results.has_unseen(10));
    assert!(results.take_unseen(10).is_none());
    assert_eq!(results.take_unseen(11).unwrap().report.match_id, MATCH + 2);
    assert_eq!(results.find(MATCH + 2).unwrap(), kept);
}

/// The play period's counter is what a restart reset until 2026-10-12: it
/// went back to its first game at every update.
#[test]
fn the_game_of_the_play_period_is_counted_across_a_restart() {
    let players = alice_and_bob();
    let chance = |restart_after: Option<usize>| {
        let repository = MemoryGameRepository::default();
        let mut store = kept_accounts(&players, &repository);
        let mut results = Results::attached(&store);
        let mut chances = Vec::new();
        for game in 0..4 {
            let report = results
                .settle(
                    &match_of(MATCH + game as u32),
                    &store,
                    &at(NOW + 900 * game as u64),
                    &mut Rng::new(1),
                )
                .unwrap();
            assert!(report.players[0].reward.drop.is_some());
            chances.push(results.inner.locked().periods[&10].1);
            store.flush();
            if restart_after == Some(game) {
                store = kept_accounts(&players, &repository);
                results = Results::attached(&store);
            }
        }
        chances
    };
    let straight = chance(None);
    assert_eq!(straight, [1, 2, 3, 4]);
    assert_eq!(chance(Some(0)), straight);
    assert_eq!(chance(Some(2)), straight);
}

#[test]
fn only_the_reports_kept_stay_in_the_repository() {
    use crate::v026g::persist::GameRepository;
    let players = alice_and_bob();
    let mut repository = MemoryGameRepository::default();
    let store = kept_accounts(&players, &repository);
    let results = Results::attached(&store);
    for index in 0..KEPT as u32 + 3 {
        results
            .settle(
                &match_of(0x1000 + index),
                &store,
                &at(NOW),
                &mut Rng::new(3),
            )
            .unwrap();
        // Not after every match: several changes go in one pass.
        if index % 5 == 0 {
            store.flush();
        }
    }
    store.flush();
    let rows = repository.load_results().unwrap();
    let reports: Vec<&str> = rows
        .iter()
        .filter_map(|(key, _)| key.strip_prefix(REPORT_KEY))
        .collect();
    assert_eq!(reports.len(), KEPT);
    assert!(!reports.contains(&"4096"));
    assert!(reports.contains(&(0x1000 + KEPT as u32 + 2).to_string().as_str()));
    assert_eq!(rows.len(), KEPT + 1);
    // Nothing changed: nothing is written.
    let before = rows.clone();
    store.flush();
    assert_eq!(repository.load_results().unwrap(), before);

    // The notices of a report that went are kept for who has not seen it.
    drop(results);
    let store = kept_accounts(&players, &repository);
    let results = Results::attached(&store);
    assert!(results.find(0x1000).is_none());
    assert_eq!(
        results.take_unseen(10).unwrap().report.match_id,
        0x1000 + KEPT as u32 + 2
    );
}

/// A kept screen that shows an item the game's data lacks (data made
/// without a patch) stops the load, named, and nothing is written.
#[test]
fn a_kept_report_of_an_item_the_data_lacks_stops_the_load() {
    use crate::v026g::persist::GameRepository;
    let players = alice_and_bob();
    let mut repository = MemoryGameRepository::default();
    let store = kept_accounts(&players, &repository);
    let results = Results::attached(&store);
    results
        .settle(&match_of(MATCH), &store, &at(NOW), &mut Rng::new(3))
        .unwrap();
    store.flush();
    drop(results);
    drop(store);
    let key = report_key(MATCH);
    let rows = repository.load_results().unwrap();
    let body = &rows.iter().find(|row| row.0 == key).unwrap().1;
    let mut report: MatchReport = serde_json::from_str(body).unwrap();
    report.players[1].reward.supplies_used.push((9998, 3));
    let body = serde_json::to_string(&report).unwrap();
    repository.save_result(&key, &body).unwrap();
    let saves = repository.saves();

    let error = GameAccounts::with_repository(Box::new(repository.clone()))
        .err()
        .expect("refused")
        .to_string();
    assert!(
        error.contains(&format!("item dict ids 9998 (report {MATCH:#x})")),
        "{error}"
    );
    assert_eq!(repository.saves(), saves);
}

/// Rows written by other code, or damaged: a screen is lost, nothing else.
#[test]
fn rows_that_do_not_read_are_left_out_and_cleaned_up() {
    use crate::v026g::persist::GameRepository;
    let players = alice_and_bob();
    let mut repository = MemoryGameRepository::default();
    let store = kept_accounts(&players, &repository);
    let results = Results::attached(&store);
    for index in 0..3 {
        results
            .settle(&match_of(MATCH + index), &store, &at(NOW), &mut Rng::new(3))
            .unwrap();
    }
    store.flush();
    drop(results);
    drop(store);
    let good = repository.load_results().unwrap();
    let body_of = |key: &str| good.iter().find(|row| row.0 == key).unwrap().1.clone();

    // One report damaged, one another match's, one nothing lists, and a
    // row that is nobody's.
    repository
        .save_result(&report_key(MATCH), "{\"match_id\":")
        .unwrap();
    repository
        .save_result(&report_key(MATCH + 1), &body_of(&report_key(MATCH + 2)))
        .unwrap();
    repository
        .save_result(&report_key(0x9999), &body_of(&report_key(MATCH + 2)))
        .unwrap();
    repository.save_result("other", "kept as it is").unwrap();
    let store = kept_accounts(&players, &repository);
    let results = Results::attached(&store);
    assert!(results.find(MATCH).is_none());
    assert!(results.find(MATCH + 1).is_none());
    assert!(results.find(0x9999).is_none());
    assert_eq!(results.find(MATCH + 2).unwrap().match_id, MATCH + 2);
    // Who had not seen them is shown the one that is left.
    assert_eq!(results.take_unseen(10).unwrap().report.match_id, MATCH + 2);
    store.flush();
    let keys: Vec<String> = repository
        .load_results()
        .unwrap()
        .into_iter()
        .map(|row| row.0)
        .collect();
    assert_eq!(
        keys,
        [
            "other".to_owned(),
            report_key(MATCH + 2),
            STATE_KEY.to_owned()
        ]
    );
    drop(results);
    drop(store);

    // A state that does not read: as a database of before.
    repository.save_result(STATE_KEY, "[]").unwrap();
    let store = kept_accounts(&players, &repository);
    let results = Results::attached(&store);
    assert!(results.find(MATCH + 2).is_none());
    assert!(!results.has_unseen(11));
    store.flush();
    let rows = repository.load_results().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(
        rows.iter()
            .any(|row| row.0 == STATE_KEY && row.1.starts_with('{'))
    );
}

/// Accounts kept in memory keep no results either, and nothing fails.
#[test]
fn results_attached_to_accounts_in_memory_are_plain_ones() {
    let players = alice_and_bob();
    let store = accounts(&players);
    let results = Results::attached(&store);
    results
        .settle(&result(players), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    assert_eq!(store.flush(), 0);
    assert!(results.has_unseen(10));
}

/// Three players of team 0 and two of team 1, all with counters.
fn three_and_two() -> Vec<PlayerResult> {
    [
        (0, "Alice"),
        (1, "Bob"),
        (0, "Carol"),
        (1, "Dave"),
        (0, "Erin"),
    ]
    .into_iter()
    .enumerate()
    .map(|(place, (team, name))| {
        player(
            place as u8,
            team,
            name,
            counters_of(0, &[(event::KILL, 1), (event::DEATH, 1)]),
        )
    })
    .collect()
}

#[test]
fn a_match_moves_the_balance_rating_by_the_sides_sizes() {
    use crate::v026g::balance::Balance;

    // Team 0, the three, wins: what was expected, so it moves little.
    let players = three_and_two();
    let store = accounts(&players);
    Results::new()
        .settle(&result(players.clone()), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    let expected = account(&store, 10).balance;
    assert!(expected.rating > 0 && expected.matches == 1, "{expected:?}");
    assert_eq!(account(&store, 12).balance, expected);
    let loser = account(&store, 11).balance;
    assert_eq!(
        loser,
        Balance {
            rating: -expected.rating,
            matches: 1
        }
    );

    // The two win: an upset, and it moves much further.
    let store = accounts(&players);
    let mut upset = result(players.clone());
    upset.winner = Some(1);
    upset.team_points = [1, 3];
    Results::new()
        .settle(&upset, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    let won = account(&store, 11).balance;
    assert!(won.rating > 5 * expected.rating, "{won:?} {expected:?}");
    assert_eq!(account(&store, 10).balance.rating, -won.rating);
}

/// The owner's of 2026-11-01: a match counts its players' kills and
/// deaths at its equipment level, the highest gear level of its players
/// (late joiners too), when it moves the balance rating, and never
/// otherwise (`docs/notes/kd-balance.md`).
#[test]
fn a_rated_match_counts_kills_and_deaths_at_its_equipment_level() {
    use crate::v026g::level_stats::KillsDeaths;

    let players = three_and_two();
    let store = accounts(&players);
    let results = Results::new();
    // Made at 6, a joiner of 9 came, one of 4 did not lower it.
    assert_eq!(results.record_gear(MATCH, 10, 6), 6);
    assert_eq!(results.record_gear(MATCH, 10, 9), 9);
    assert_eq!(results.record_gear(MATCH, 10, 4), 9);
    assert_eq!(results.match_gear(MATCH), Some(9));
    results
        .settle(&result(players.clone()), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    // Settled, the level is forgotten.
    assert_eq!(results.match_gear(MATCH), None);
    let alice = account(&store, 10).level_stats;
    assert_eq!(alice.rows().len(), 1);
    assert_eq!(
        alice.at(9),
        KillsDeaths {
            kills: 1,
            deaths: 1
        }
    );
    assert_eq!(account(&store, 10).balance.matches, 1);

    // One the balance rating does not move counts nothing: a whole side
    // left, a test bot, no level known (a match made before a restart).
    let store = accounts(&players);
    let results = Results::new();
    results.record_gear(MATCH, 10, 6);
    let mut deserted = result(players.clone());
    deserted.end = MatchEnd::Deserted;
    results
        .settle(&deserted, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    assert!(account(&store, 10).level_stats.rows().is_empty());
    let store = accounts(&players);
    store.set_bots(&["dave".to_owned()]);
    let results = Results::new();
    results.record_gear(MATCH, 10, 6);
    results
        .settle(&result(players.clone()), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    assert!(account(&store, 10).level_stats.rows().is_empty());
    // A match against the server's bots counts none of its kills and deaths
    // as such: its kills of bots, its deaths to them, nor the kills between
    // its humans the match server could not tell apart (Dave is a bot, Bob
    // plays with him; none of them has `against_humans`, as in a room with a
    // PIN's). The history keeps it as against bots.
    let mut vs_bots = players.clone();
    vs_bots[3].driven = true;
    vs_bots[3].account_id = 0;
    vs_bots[3].session_id = 0;
    let store = accounts(&players);
    let results = Results::new();
    results.record_gear(MATCH, 10, 6);
    let mut with_bots = result(vs_bots);
    with_bots.paid_as = PaidAs::WithBots;
    results
        .settle(&with_bots, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    for human in [10, 11, 12, 14] {
        let stats = account(&store, human).level_stats;
        assert!(stats.rows().is_empty(), "{human}: {stats:?}");
        assert_eq!(stats.kd_at(6), crate::v026g::level_stats::DEFAULT_KD);
    }
    assert_eq!(history_of(&results)[0].kind, MatchKind::VsBots);
    let store = accounts(&players);
    Results::new()
        .settle(&result(players), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    assert!(account(&store, 10).level_stats.rows().is_empty());
    assert_eq!(account(&store, 10).balance.matches, 1);
}

/// The owner's of 2026-12-14: people playing each other in a public room's
/// match with bots are represented. Alice killed Bob twice (once by a
/// headshot) and Bob's bot five times, and died once to the bot; the match
/// server's `against_humans` says so. Her K/D counts 2 kills and no death,
/// Bob's 2 deaths; the bot's kills and deaths add nothing, and no balance
/// rating moves. The history keeps her line whole and the part beside it.
#[test]
fn a_match_with_bots_counts_what_its_humans_did_to_each_other() {
    use crate::v026g::level_stats::{AgainstHumans, KillsDeaths};

    let mut alice = player(
        0,
        0,
        "Alice",
        counters_of(0, &[(event::KILL, 7), (event::HEADSHOT_KILL, 1), (event::DEATH, 1)]),
    );
    alice.against_humans = Some(AgainstHumans {
        kills: 2,
        headshots: 1,
        ..AgainstHumans::default()
    });
    let mut bob = player(1, 1, "Bob", counters_of(0, &[(event::DEATH, 2)]));
    bob.against_humans = Some(AgainstHumans {
        deaths: 2,
        ..AgainstHumans::default()
    });
    let mut bot = player(
        2,
        1,
        "Bot",
        counters_of(0, &[(event::KILL, 1), (event::DEATH, 5)]),
    );
    bot.driven = true;
    bot.account_id = 0;
    bot.session_id = 0;
    let players = vec![alice, bob, bot];
    // The bot has no account.
    let store = accounts(&players[..2]);
    let results = Results::new();
    results.record_gear(MATCH, 10, 6);
    let mut with_bots = result(players);
    with_bots.paid_as = PaidAs::WithBots;
    results
        .settle(&with_bots, &store, &terms(), &mut Rng::new(1))
        .unwrap();

    let alice = account(&store, 10);
    assert_eq!(alice.level_stats.rows(), [(6, KillsDeaths { kills: 2, deaths: 0 })]);
    let bob = account(&store, 11);
    assert_eq!(bob.level_stats.rows(), [(6, KillsDeaths { kills: 0, deaths: 2 })]);
    assert_eq!((alice.balance.matches, bob.balance.matches), (0, 0));

    let record = &history_of(&results)[0];
    assert_eq!(record.kind, MatchKind::VsBots);
    let lines: Vec<_> = record
        .players
        .iter()
        .map(|player| (player.account_id, player.line.kills, player.against_humans))
        .collect();
    assert_eq!(
        lines,
        [
            (
                10,
                7,
                Some(AgainstHumans {
                    kills: 2,
                    headshots: 1,
                    ..AgainstHumans::default()
                })
            ),
            (
                11,
                0,
                Some(AgainstHumans {
                    deaths: 2,
                    ..AgainstHumans::default()
                })
            ),
        ]
    );
}

#[test]
fn the_balance_rating_is_not_moved_by_a_match_that_says_nothing() {
    use crate::v026g::balance::Balance;

    let players = three_and_two();
    let untouched =
        |store: &GameAccounts| (10..15).all(|id| account(store, id).balance == Balance::default());

    // A whole side left: the winner is who stayed.
    let store = accounts(&players);
    let mut deserted = result(players.clone());
    deserted.end = MatchEnd::Deserted;
    Results::new()
        .settle(&deserted, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    assert!(untouched(&store));

    // No trusted result.
    let store = accounts(&players);
    let mut unknown = result(players.clone());
    unknown.trusted_by = 0;
    unknown.trusted_snapshot_ms = None;
    Results::new()
        .settle(&unknown, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    assert!(untouched(&store));

    // A test bot in it.
    let store = accounts(&players);
    store.set_bots(&["dave".to_owned()]);
    Results::new()
        .settle(&result(players.clone()), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    assert!(untouched(&store));

    // A draw is a match: it counts, and with equal sides it moves nothing.
    let pair = alice_and_bob();
    let store = accounts(&pair);
    let mut draw = result(pair);
    draw.winner = Some(DRAW);
    draw.team_points = [2, 2];
    Results::new()
        .settle(&draw, &store, &terms(), &mut Rng::new(1))
        .unwrap();
    assert_eq!(
        account(&store, 10).balance,
        Balance {
            rating: 0,
            matches: 1
        }
    );
}

#[test]
fn a_match_of_few_players_moves_no_balance_rating() {
    use crate::v026g::balance::{self, Balance};

    // srp's own terms: a match moves the balance rating from four players.
    assert_eq!(Terms::at(NOW).rated_players, balance::RATED_PLAYERS);
    let own = Terms {
        rated_players: balance::RATED_PLAYERS,
        ..terms()
    };
    let settle = |players: Vec<PlayerResult>| {
        let store = accounts(&players);
        Results::new()
            .settle(&result(players), &store, &own, &mut Rng::new(1))
            .unwrap();
        store
    };
    let untouched = |store: &GameAccounts, ids: std::ops::Range<u32>| {
        ids.clone()
            .all(|id| account(store, id).balance == Balance::default())
    };

    // One against one: no balance rating moves, and it is nobody's match more.
    let duel = settle(alice_and_bob());
    assert!(untouched(&duel, 10..12));
    // The pay is as in any match.
    assert!(account(&duel, 10).exp_total > 0);

    // Two against one.
    let mut three = three_and_two();
    three.truncate(3);
    assert!(untouched(&settle(three), 10..13));

    // Three against two, but two of them came for the last tenth of it:
    // three players for most of it.
    let mut late = three_and_two();
    late[3].time_in_match_ms /= 10;
    late[4].time_in_match_ms /= 10;
    assert!(untouched(&settle(late), 10..15));

    // One of the five came late: four were in it, so it counts, and the
    // one who came late is moved too, by its share.
    let mut grown = three_and_two();
    grown[4].time_in_match_ms /= 10;
    let grown = settle(grown);
    let alice = account(&grown, 10).balance;
    let erin = account(&grown, 14).balance;
    assert!(alice.rating > 0 && alice.matches == 1, "{alice:?}");
    assert!(
        erin.rating > 0 && erin.rating < alice.rating && erin.matches == 1,
        "{erin:?}"
    );

    // Two against two from the start.
    let mut four = three_and_two();
    four.truncate(4);
    assert_eq!(account(&settle(four), 10).balance.matches, 1);
}

#[test]
fn one_who_left_or_never_got_in_and_the_balance_rating() {
    let mut players = three_and_two();
    // Erin (team 0) left before the end; Dave (team 1) never got in.
    players[4].present_at_end = false;
    players[4].left = true;
    players[3].entered = false;
    players[3].present_at_end = false;
    let store = accounts(&players);
    Results::new()
        .settle(&result(players), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    // Three against one, as it was played: Erin has her team's result and
    // nothing more, Dave is not counted and not moved.
    let alice = account(&store, 10).balance;
    assert!(alice.rating > 0);
    assert_eq!(account(&store, 14).balance, alice);
    assert_eq!(account(&store, 13).balance, Default::default());
    let bob = account(&store, 11).balance;
    assert_eq!((bob.rating < 0, bob.matches), (true, 1));
}

/// A release withdraws a scope pair after records of it were kept (round 4f
/// on the local test server, 2026-10-17: a kept results screen named the
/// variant 2432, Kedr + Docter, and srp refused to start). srp starts: the
/// account's record and the report's are taken off, and both are written
/// again; the scope item the player owns stays.
#[test]
fn a_withdrawn_scope_variant_in_the_kept_state_is_taken_off_at_start() {
    const WITHDRAWN: u32 = 2432;
    let players = alice_and_bob();
    let mut repository = MemoryGameRepository::default();
    let store = kept_accounts(&players, &repository);
    let results = Results::attached(&store);
    results
        .settle(&match_of(MATCH), &store, &at(NOW), &mut Rng::new(5))
        .unwrap();
    store.flush();
    drop(results);
    drop(store);
    assert!(Dictionary::shared().item(WITHDRAWN as u16).is_none());

    // The kept report's first item and Alice's weapon name the variant.
    let key = format!("{REPORT_KEY}{MATCH}");
    let rows = repository.load_results().unwrap();
    let body = &rows.iter().find(|(row, _)| *row == key).unwrap().1;
    let mut report: MatchReport = serde_json::from_str(body).unwrap();
    report.players[0].body.items[0]
        .upgrades
        .push(lobby::Upgrade {
            id: 9000,
            a: WITHDRAWN,
            value: 0,
            param: 3,
        });
    repository
        .save_result(&key, &serde_json::to_string(&report).unwrap())
        .unwrap();
    let alice_id = players[0].account_id;
    let mut alice = repository.get(alice_id).unwrap();
    let weapon = [7, 10]
        .into_iter()
        .find_map(|slot| alice.kits[0].slots[slot])
        .unwrap()
        .item_id;
    // 0.26g's Leupold stands for the shop scope the player owns.
    let scope = alice.add_item(69, FULL_CONDITION);
    let record = crate::v026g::account::Upgrade {
        id: scope,
        a: WITHDRAWN,
        value: 0,
        param: 3,
    };
    alice.item_mut(weapon).unwrap().upgrades.push(record);
    repository.save(alice_id, &alice).unwrap();

    // srp starts again: no refusal.
    let store = kept_accounts(&players, &repository);
    assert_eq!(
        items_rules::upgrades_taken_off(&alice, &store.get(alice_id).unwrap().locked()),
        [(weapon, record, "its dict id is no longer in the game data")]
    );
    {
        let account = store.get(alice_id).unwrap();
        let account = account.locked();
        assert!(account.item(weapon).unwrap().upgrades.is_empty());
        assert!(account.item(scope).is_some(), "the scope item stays");
    }
    assert!(store.is_dirty(alice_id));
    let results = Results::attached(&store);
    let kept = results.find(MATCH).unwrap();
    assert!(
        kept.players[0].body.items[0]
            .upgrades
            .iter()
            .all(|upgrade| upgrade.a != WITHDRAWN)
    );
    // Both are written again: the next start has nothing to take off.
    store.flush();
    assert!(repository.get(alice_id).unwrap().item(weapon).unwrap().upgrades.is_empty());
    let rows = repository.load_results().unwrap();
    let body = &rows.iter().find(|(row, _)| *row == key).unwrap().1;
    assert!(!body.contains(&format!("\"a\":{WITHDRAWN}")), "{body}");
    drop(results);
    let store = kept_accounts(&players, &repository);
    assert!(!store.is_dirty(alice_id));
}

/// Blackout (`docs/notes/blackout.md`): every point counts twice, in the
/// score and in what it pays; the counts on the screen are as played. The
/// same match without it pays once.
#[test]
fn a_blackout_match_pays_its_points_twice() {
    let players = alice_and_bob();
    let plain = result(players.clone());
    let mut blackout = result(players.clone());
    blackout.mode = GameMode::Blackout;
    let once = Results::new()
        .settle(&plain, &accounts(&players), &terms(), &mut Rng::new(1))
        .unwrap();
    let twice = Results::new()
        .settle(&blackout, &accounts(&players), &terms(), &mut Rng::new(1))
        .unwrap();
    let (once, twice) = (&once.players[0], &twice.players[0]);
    assert_eq!((once.reward.score, twice.reward.score), (35, 70));
    // Kills 75 / 9, help 10 / 1, the fixed part of a win 82.73 / 122.69:
    // each cell twice before it is rounded down.
    assert_eq!(columns(&once.full, 0), (3.0, 75, 9, 0));
    assert_eq!(columns(&twice.full, 0), (3.0, 150, 18, 0));
    assert_eq!(columns(&once.full, 1), (1.0, 10, 1, 0));
    assert_eq!(columns(&twice.full, 1), (1.0, 20, 2, 0));
    assert_eq!(columns(&once.full, 2), (2.0, 82, 122, 0));
    assert_eq!(columns(&twice.full, 2), (2.0, 165, 245, 0));
    assert_eq!((once.reward.experience, once.reward.money), (132, 167));
    assert_eq!((twice.reward.experience, twice.reward.money), (265, 335));

    blackout.mode = GameMode::FactionWars;
    let wars = Results::new()
        .settle(&blackout, &accounts(&players), &terms(), &mut Rng::new(1))
        .unwrap();
    let reward = &wars.players[0].reward;
    assert_eq!((reward.score, reward.experience, reward.money), (70, 265, 335));
    assert!(reward.supplies_used.is_empty());
    assert!(Shared::of(&blackout, &terms()).kit_items(&Account::new("Alice"), 0).is_empty());
}

#[test]
fn farming_limits_change_payment_without_changing_score_or_quests() {
    let mut p = player(
        0,
        0,
        "Alice",
        counters_of(0, &[(event::KILL, 23), (event::HEADSHOT_KILL, 12)]),
    );
    let original = result(vec![p.clone()]);
    p.pay_statistics = Some(counters_of(
        0,
        &[(event::KILL, 10), (event::HEADSHOT_KILL, 5)],
    ));
    let limited = result(vec![p]);
    let terms = terms();
    let before = Shared::of(&original, &terms);
    let after = Shared::of(&limited, &terms);
    assert!(after.rows_money(&limited.players[0], 0) < before.rows_money(&original.players[0], 0));
    assert_eq!(
        after.score(&limited.players[0]),
        before.score(&original.players[0])
    );
    assert_eq!(
        after.quest_stats(&limited.players[0]),
        before.quest_stats(&original.players[0])
    );
    let mut untrusted = limited;
    untrusted.trusted_by = 0;
    let shared = Shared::of(&untrusted, &terms);
    assert_eq!(shared.lines(&untrusted.players[0], 0)[0][0].0, 0.0);
}

#[test]
fn the_former_level_15_row_applies_to_every_paid_match() {
    let terms = Terms::at(NOW);
    assert_eq!(terms.multipliers, *Dictionary::shared().match_level(15).unwrap());
    assert_eq!(pay::DEFAULT_MONEY_RATE, 330);
    let settle = |level, paid_as| {
        let players = alice_and_bob();
        let store = accounts(&players);
        let mut outcome = result(players);
        outcome.match_level = level;
        outcome.paid_as = paid_as;
        Results::new().settle(&outcome, &store, &terms, &mut Rng::new(1)).unwrap()
    };
    for kind in [PaidAs::Normal, PaidAs::WithBots] {
        let reference = settle(15, kind);
        for grade in [0, 1, 6, 7, 10, 11] {
            let other = settle(grade, kind);
            for (a, b) in reference.players.iter().zip(&other.players) {
                assert_eq!(a.full.components, b.full.components);
                assert_eq!(a.reward.money, b.reward.money);
                assert_eq!(a.reward.experience, b.reward.experience);
                assert_eq!(a.reward.reputation, b.reward.reputation);
            }
        }
    }
}

#[test]
fn cards_and_end_of_match_gear_follow_each_players_entry_level() {
    let card = Dictionary::shared().item_named(DROP_CARD).unwrap().dict_id;
    for kind in [PaidAs::Normal, PaidAs::WithBots] {
        for seed in 1..=64 {
            let players = alice_and_bob();
            let store = accounts(&players);
            let mut outcome = result(players);
            outcome.match_level = 10;
            outcome.paid_as = kind;
            let results = Results::new();
            results.record_gear(MATCH, 10, 1);
            // Rejoining must leave the original entry level intact.
            results.record_gear(MATCH, 10, 15);
            results.record_gear(MATCH, 11, 15);
            let report = results.settle(&outcome, &store, &terms(), &mut Rng::new(seed)).unwrap();
            for (id, played) in [(10, EquipmentLevel::One), (11, EquipmentLevel::Three)] {
                let player = report.player(id).unwrap();
                assert_eq!(player.reward.equipment_level, Some(played));
                let account = store.get(id).unwrap();
                let mut account = account.locked();
                let item = account.add_item(card, 2);
                let (_, used) = results.use_drop_card(MATCH, id, &mut account, item, &mut Rng::new(seed)).unwrap();
                for drop in [player.reward.drop, Some(used.unwrap().dropped)].into_iter().flatten() {
                    if is_gear(drop.dict_id) {
                        let found = item_params(drop.dict_id).unwrap().equipment_level();
                        assert!(found == played || found == played.next());
                    }
                }
            }
        }
    }
}

#[test]
fn bots_and_players_use_the_same_event_weights_in_each_mode() {
    let terms = terms();
    for mode in [GameMode::TeamDeathmatch, GameMode::Batteries, GameMode::TimedBatteries] {
        let mut outcome = against_bots(MatchEnd::TimeLimit, true);
        outcome.mode = mode;
        let expected = static_info::weights_of(mode.rules(), terms.score_weights);
        for kind in [PaidAs::WithBots, PaidAs::Normal] {
            outcome.paid_as = kind;
            assert_eq!(Shared::of(&outcome, &terms).weights, expected);
        }
    }
}

/// [`solo_columns`] of rows that held no battery, as a free-for-all's.
fn ffa_columns(rows: &mut Vec<ResultRow>) {
    let mut ranked: Vec<(ResultRow, HeldMs, Option<Climb>)> = rows.drain(..).map(|row| (row, HeldMs::ZERO, None)).collect();
    solo_columns(&mut ranked);
    rows.extend(ranked.into_iter().map(|(row, _, _)| row));
}

fn ffa_row(player_id: u32, score: u16, kills: u16, deaths: u16) -> ResultRow {
    ResultRow {
        name: format!("p{player_id}"),
        clan_tag: String::new(),
        player_id,
        score,
        kills,
        deaths,
        team: 9,
        level: 1,
    }
}

#[test]
fn a_free_for_all_screen_is_one_ranking_in_two_columns() {
    // Five players: by kills, then score, fewer deaths, the place; the left
    // column takes the odd one.
    let mut rows = vec![
        ffa_row(1, 50, 5, 2),
        ffa_row(2, 120, 12, 3),
        ffa_row(3, 50, 5, 1),
        ffa_row(4, 300, 30, 0),
        // More score than players 1 and 3 (assists), fewer kills: below them.
        ffa_row(5, 60, 4, 9),
    ];
    ffa_columns(&mut rows);
    let order: Vec<(u32, u8)> = rows.iter().map(|row| (row.player_id, row.team)).collect();
    assert_eq!(order, [(4, 0), (2, 0), (3, 0), (1, 1), (5, 1)]);
    let mut even: Vec<ResultRow> = (1..=10).map(|id| ffa_row(id, 10 * id as u16, id as u16, 0)).collect();
    ffa_columns(&mut even);
    assert_eq!(even.iter().filter(|row| row.team == 0).count(), 5);
    assert!(even.iter().all(|row| row.team < 2));
    assert_eq!(even[0].player_id, 10);
    let mut one = vec![ffa_row(1, 0, 0, 0)];
    ffa_columns(&mut one);
    assert_eq!(one[0].team, 0);
}

#[test]
fn a_free_for_all_is_won_by_the_most_kills_ties_sharing() {
    assert_eq!(ffa_top_kills([3, 30, 12, 30]), Some(30));
    assert_eq!(ffa_top_kills([0, 0]), None);
    assert_eq!(ffa_top_kills([]), None);
    let mut rows = vec![ffa_row(1, 300, 30, 1), ffa_row(2, 300, 30, 4), ffa_row(3, 100, 10, 9)];
    ffa_columns(&mut rows);
    let stats = lobby::MatchStats {
        match_id: MATCH,
        unknown: 0,
        winner_team: NO_WINNER,
        team_scores: [0, 0],
        team_params: [0, 0],
        game_mode: RuleMode::FreeForAll.number(),
        best_player: TitleHolder::default(),
        best_player_score: 0,
        best_shooter: TitleHolder::default(),
        shooter_accuracy_percent: 0,
        shooter_shots: 0,
        best_support: TitleHolder::default(),
        support_value: 0,
        best_explorer: TitleHolder::default(),
        explorer_artefacts: 0,
        explorer_items: 0,
        rows,
    };
    // 1 and 2 on the left (team 0), 3 on the right: both winners see their
    // column win, 3 sees the other column win.
    assert_eq!(ffa_screen(&stats, 1).winner_team, 0);
    assert_eq!(ffa_screen(&stats, 2).winner_team, 0);
    assert_eq!(ffa_screen(&stats, 3).winner_team, 0);
    assert_eq!(ffa_screen(&stats, 3).rows.iter().find(|row| row.player_id == 3).unwrap().team, 1);
    assert_eq!(ffa_screen(&stats, 99).winner_team, NO_WINNER);
}

/// A free-for-all's result as the match server gives it: no team that won
/// and no team points (`MatchResult::winner` is `None`).
fn ffa_result(players: Vec<PlayerResult>) -> MatchResult {
    let map = survarium::v026g::maps::playable_in(GameMode::FreeForAll)
        .next()
        .expect("the game data has a free-for-all");
    MatchResult {
        map_id: map.id,
        mode: GameMode::FreeForAll,
        winner: None,
        team_points: [0, 0],
        ..result(players)
    }
}

/// A free-for-all's players by place, each on its own side (4 + the place):
/// `(name, kills, deaths)`.
fn ffa_players(of: &[(&str, u16, u16)]) -> Vec<PlayerResult> {
    of.iter()
        .enumerate()
        .map(|(place, &(name, kills, deaths))| {
            player(
                place as u8,
                survarium::v026g::maps::free_for_all_team(place),
                name,
                counters_of(0, &[(event::KILL, kills), (event::DEATH, deaths)]),
            )
        })
        .collect()
}

/// The results screen of the account's player as its game reads it, and
/// whether the screen calls its match won: its own row's team is the winner
/// team.
fn ffa_screen_read(report: &MatchReport, account_id: u32) -> (lobby::MatchStats, bool) {
    let screen = report.stats_screen(account_id).unwrap().unwrap();
    let Decoded::MatchStats { stats, own } = Client::signed_in().receive(&screen).unwrap() else {
        panic!("not the screen");
    };
    let row = stats
        .rows
        .iter()
        .find(|row| row.player_id == own.player_id)
        .expect("its own row");
    assert!(row.team < 2, "{row:?}");
    let won = row.team == stats.winner_team;
    (stats, won)
}

/// The ratings a match may move: the ranking's and the balance's.
fn balances(store: &GameAccounts, players: &[PlayerResult]) -> Vec<balance::Balance> {
    players
        .iter()
        .map(|player| account(store, player.account_id).balance)
        .collect()
}

/// A whole free-for-all settled (`docs/notes/ffa.md`): Alice and Bob have
/// the most kills, 12 each, and both are paid the match won; Carol and Dave
/// the match lost. No balance rating moves. Each one's
/// screen calls its own match won or lost; its rows are the ranking by
/// kills in two columns, with no team totals.
#[test]
fn a_free_for_all_pays_the_win_to_everyone_with_the_most_kills() {
    let players = ffa_players(&[("Carol", 7, 9), ("Bob", 12, 5), ("Dave", 0, 14), ("Alice", 12, 3)]);
    let store = accounts(&players);
    let before = balances(&store, &players);
    let report = Results::new()
        .settle(&ffa_result(players.clone()), &store, &terms(), &mut Rng::new(1))
        .unwrap();

    let won: Vec<bool> = report.players.iter().map(|player| player.reward.won).collect();
    assert_eq!(won, [false, true, false, true]);
    // The fixed part of a match, as for a team's (82.73 / 122.69 won, half
    // of it lost: `the_winner_and_the_loser_are_paid_by_the_score`).
    for (player, &won) in report.players.iter().zip(&won) {
        assert_eq!(player.reward.standing, Standing::Finished);
        let fixed = if won { (2.0, 82, 122, 0) } else { (1.0, 41, 61, 0) };
        assert_eq!(columns(&player.full, 2), fixed, "account {}", player.account_id);
    }
    // Twelve kills each: the two winners are paid alike, and more than
    // Carol, who is paid more than Dave.
    let paid = |index: usize| {
        let reward = &report.players[index].reward;
        (reward.experience, reward.money)
    };
    assert_eq!(paid(1), paid(3));
    assert!(paid(1) > paid(0) && paid(0) > paid(2), "{:?}", [paid(0), paid(1), paid(2)]);
    assert!(paid(2) > (0, 0), "a match lost and played to its end is paid");
    assert_eq!(balances(&store, &players), before);

    // The screen all are sent has no team that won; each one's own says
    // whether he did.
    assert_eq!(report.stats.winner_team, NO_WINNER);
    assert_eq!(report.stats.game_mode, RuleMode::FreeForAll.number());
    for (player, &won) in players.iter().zip(&won) {
        let (stats, screen_won) = ffa_screen_read(&report, player.account_id);
        assert_eq!(screen_won, won, "{}", player.name);
        // One ranking by kills (then fewer deaths), the upper half the left
        // column (team 0), the rest the right; no team totals.
        let rows: Vec<(&str, u16, u16, u8)> = stats
            .rows
            .iter()
            .map(|row| (row.name.as_str(), row.kills, row.deaths, row.team))
            .collect();
        assert_eq!(
            rows,
            [("Alice", 12, 3, 0), ("Bob", 12, 5, 0), ("Carol", 7, 9, 1), ("Dave", 0, 14, 1)]
        );
        assert_eq!((stats.team_scores, stats.team_params), ([0, 0], [0, 0]));
        assert_eq!(stats.game_mode, RuleMode::FreeForAll.number());
    }
    assert!(report.stats_screen(99).is_none());
}

/// Two alone with as many kills both win, the one in the right column too:
/// each one's screen names its own column the winner.
#[test]
fn a_free_for_all_tied_by_two_alone_is_won_by_both() {
    let players = ffa_players(&[("Alice", 5, 5), ("Bob", 5, 5)]);
    let store = accounts(&players);
    let report = Results::new()
        .settle(&ffa_result(players.clone()), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    assert!(report.players.iter().all(|player| player.reward.won));
    let screens: Vec<(u8, bool)> = players
        .iter()
        .map(|player| {
            let (stats, won) = ffa_screen_read(&report, player.account_id);
            (stats.winner_team, won)
        })
        .collect();
    assert_eq!(screens, [(0, true), (1, true)]);
}

/// Nobody killed, or the result is nobody's word (no trusted snapshot):
/// nobody won, everyone is told the match was lost, and no balance rating
/// moves.
#[test]
fn a_free_for_all_nobody_killed_in_or_not_trusted_has_no_winner() {
    let nobody = ffa_result(ffa_players(&[("Alice", 0, 0), ("Bob", 0, 0), ("Carol", 0, 0)]));
    let mut untrusted = ffa_result(ffa_players(&[("Alice", 30, 2), ("Bob", 3, 20), ("Carol", 1, 12)]));
    untrusted.trusted_by = 0;
    untrusted.trusted_snapshot_ms = None;
    for result in [nobody, untrusted] {
        let store = accounts(&result.players);
        let before = balances(&store, &result.players);
        let report = Results::new()
            .settle(&result, &store, &terms(), &mut Rng::new(1))
            .unwrap();
        for (player, report_of) in result.players.iter().zip(&report.players) {
            assert!(!report_of.reward.won, "{}", player.name);
            let (stats, won) = ffa_screen_read(&report, player.account_id);
            assert!(!won, "{}: {stats:?}", player.name);
            assert!(stats.rows.iter().all(|row| row.kills == 0 && row.team < 2));
            assert_eq!(stats.rows.len(), 3);
            assert_eq!((stats.team_scores, stats.team_params), ([0, 0], [0, 0]));
        }
        assert_eq!(report.stats.winner_team, NO_WINNER);
        assert_eq!(balances(&store, &result.players), before);
    }
}

/// The history's records made so far and not written.
fn history_of(results: &Results) -> Vec<MatchRecord> {
    results
        .inner
        .locked()
        .changes
        .history
        .iter()
        .map(|pending| pending.record.clone())
        .collect()
}

#[test]
fn a_settled_match_is_kept_for_the_history_without_its_bots() {
    let mut players = alice_and_bob();
    // Carol (team 0) scored less than Alice and left; Dan never came in; a
    // server's bot played for team 1.
    let mut carol = player(
        2,
        0,
        "Carol",
        counters_of(1, &[(event::HEADSHOT_KILL, 2), (event::ARTEFACT, 1)]),
    );
    carol.present_at_end = false;
    carol.left = true;
    carol.score = 1;
    let mut dan = player(3, 1, "Dan", PlayerStatistics::default());
    dan.entered = false;
    dan.present_at_end = false;
    let mut bot = player(4, 1, "Bot", counters_of(0, &[(event::KILL, 9)]));
    bot.driven = true;
    bot.account_id = 0;
    players.extend([carol, dan, bot]);
    players[0].statistics = Some(counters_of(
        0,
        &[
            (event::KILL, 3),
            (event::ASSIST, 1),
            (event::DEATH, 1),
            (event::GRENADE_KILL, 1),
            (event::MELEE_KILL, 1),
            (event::PUT_VICTORY_ITEM_IN_CONTAINER, 2),
            (event::ARTEFACT, 2),
            // Patch 80's empty-slot bonus: not an artefact of its own.
            (event::WINNING_TEAM_VI_BONUS, 1),
        ],
    ));
    let store = accounts(&players);
    let results = Results::new();
    let report = results
        .settle(&result(players), &store, &terms(), &mut Rng::new(1))
        .unwrap();

    let records = history_of(&results);
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record.replay_id, result(Vec::new()).replay_id);
    assert_eq!(
        record.kind,
        MatchKind::Public(history::Eligibility::WithBots),
        "a bot played: it counts in no total"
    );
    assert_eq!(
        record.info,
        history::MatchInfo {
            ended_at: NOW,
            duration_ms: 700_000,
            map_id: survarium::v026g::maps::MapId::new(1),
            mode: LobbyMode::Plain(GameMode::Batteries),
            match_level: 0,
            winner: history::Winner::FirstTeam,
            team_points: [3, 1],
        }
    );
    let lines: Vec<(u32, u8, history::Outcome)> = record
        .players
        .iter()
        .map(|player| (player.account_id, player.line.seat, player.line.outcome))
        .collect();
    assert_eq!(
        lines,
        [
            (10, 0, history::Outcome::Won),
            (11, 1, history::Outcome::Lost),
            // She left the match her team won: lost.
            (12, 2, history::Outcome::Lost),
        ],
        "no bot, nobody who never came in; by roster place"
    );
    // Its play, for the site's bot runs: team 1 had Bob, Dan and the bot.
    let play = record.play.expect("play began");
    assert_eq!(
        (play.played_ms, play.end, play.team_size, play.conditions.gear_level),
        (600_000, history::End::ModeRule, 3, None)
    );
    let whole: Vec<bool> = record.players.iter().map(|player| player.whole).collect();
    assert_eq!(whole, [true, true, false], "Carol left");
    let alice = &record.players[0].line;
    assert_eq!(
        (alice.team, alice.place, alice.presence),
        (0, 1, history::Presence::Finished)
    );
    assert_eq!((alice.kills, alice.deaths), (3, 1));
    assert_eq!(
        alice.counters,
        history::Counters {
            assists: 1,
            headshots: 0,
            grenade_kills: 1,
            melee_kills: 1,
            batteries: 2,
            capture_hundredths: 0,
            artefacts: 2,
            shots: 0,
            hits: 0,
        }
    );
    let carol = &record.players[2].line;
    assert_eq!((carol.place, carol.presence), (2, history::Presence::Left));
    assert_eq!(
        (carol.counters.headshots, carol.counters.artefacts),
        (2, 1),
        "every kit counts"
    );
    assert_eq!(record.players[1].line.place, 1);
    assert!(record.players.iter().all(|player| player.clan_id.is_none()));
    // Each line keeps what the match paid for the play, the daily bonus
    // left out.
    for (player, report) in record.players.iter().zip(&report.players) {
        assert_eq!(player.account_id, report.account_id);
        let reward = &report.reward;
        assert_eq!(
            player.line.experience,
            Some(reward.experience - reward.daily_experience)
        );
    }
    assert!(alice.experience.is_some_and(|experience| experience > 0));
}

/// A mission's end with its two players, both on team 0: Alice fought, Bob did nothing that counts (a mission
/// rewards slipping past). Its people are no rows of the result (`servers/srp`); its story's bonus is 4,000.
fn mission_of(winner: u8, played_ms: u32) -> MatchResult {
    let mut players = alice_and_bob();
    players[1] = player(1, 0, "Bob", counters_of(0, &[]));
    MatchResult {
        paid_as: PaidAs::Mission,
        winner: Some(winner),
        played_ms: Some(played_ms),
        story_bonus: 4_000,
        ..result(players)
    }
}

/// Each player of `outcome` with the silver its account got, `finish_silver` being the finishers'.
fn settle_mission(outcome: &MatchResult, finish_silver: u32) -> Vec<(PlayerReport, u32)> {
    let store = accounts(&outcome.players);
    let silver = |account_id| account(&store, account_id).generic_money;
    let before: Vec<u32> = outcome.players.iter().map(|player| silver(player.account_id)).collect();
    let common = Terms { finish_silver, pvb_min_actions: 2, ..terms() };
    let report = Results::new().settle(outcome, &store, &common, &mut Rng::new(3)).unwrap();
    assert!(report.stats_screen(10).expect("a screen").is_ok());
    let got = |(kept, before): (&PlayerReport, u32)| (kept.clone(), silver(kept.account_id) - before);
    report.players.iter().zip(before).map(got).collect()
}

#[test]
fn a_won_mission_pays_everyone_there_and_the_storys_bonus() {
    // Five minutes: a won one has no least time.
    let won = mission_of(0, 300_000);
    let unpromised = MatchResult { story_bonus: 0, ..won.clone() };
    let paid = settle_mission(&won, pay::FINISH_SILVER);
    let plain = settle_mission(&unpromised, pay::FINISH_SILVER);
    let bare = settle_mission(&unpromised, 0);
    for (((kept, got), (without, got_without)), (bare, _)) in paid.iter().zip(&plain).zip(&bare) {
        let reward = &kept.reward;
        assert!(reward.won && !reward.forfeited, "{}", kept.account_id);
        assert_eq!(reward.money, bare.reward.money + pay::FINISH_SILVER, "{}", kept.account_id);
        assert_eq!((reward.story_bonus, without.reward.story_bonus), (4_000, 0));
        // On the screen's quests row, and in the account.
        assert_eq!(kept.full.quest_money, without.full.quest_money + 4_000);
        assert_eq!(*got, got_without + 4_000);
    }
}

/// `outcome` with two stashes found, both players' panels having spoken of a mission with three.
fn with_two_stashes(outcome: MatchResult) -> MatchResult {
    let spoke = Said::new(1, Line::new("L uk").unwrap()).unwrap();
    let facts = MissionFacts {
        title: "The Courier".to_owned(),
        map: "level_01".to_owned(),
        level: Level::Normal,
        lost: Reason::Nothing,
        seconds: 300,
        restarts_used: 0,
        restarts_allowed: 0,
        tasks: Vec::new(),
        stashes: 3,
        outcomes: Vec::new(),
    };
    let mut outcome = MatchResult { stashes_found: 2, ..outcome };
    for player in &mut outcome.players {
        let proof = PanelSpoke::by(player.session_id, &spoke).unwrap();
        player.mission_page = Some(MissionPage::new(proof, facts.clone()));
    }
    outcome
}

/// The ids of the items that the account owns.
fn owned(store: &GameAccounts, account_id: u32) -> Vec<u32> {
    account(store, account_id).inventory.iter().map(|item| item.item_id).collect()
}

/// The ids of the items that the stashes gave each account of `report`, as its page has them.
fn stashed(report: &MatchReport) -> Vec<(u32, Vec<u32>)> {
    let ids = |page: &MissionPage| page.stash_items().iter().map(|stash| stash.item.item_id).collect();
    let player = |kept: &PlayerReport| (kept.account_id, kept.mission_page.as_ref().map_or_else(Vec::new, ids));
    report.players.iter().map(player).collect()
}

#[test]
fn a_won_mission_gives_each_player_there_an_item_of_each_found_stash() {
    let outcome = with_two_stashes(mission_of(0, 300_000));
    let store = accounts(&outcome.players);
    let report = Results::new().settle(&outcome, &store, &terms(), &mut Rng::new(3)).unwrap();
    for (account_id, items) in stashed(&report) {
        assert_eq!(items.len(), 2, "{account_id}");
        let has = owned(&store, account_id);
        assert!(items.iter().all(|id| has.contains(id)), "{account_id}: {items:?}");
    }
}

#[test]
fn a_lost_mission_and_a_player_who_left_get_nothing_from_the_stashes() {
    let lost = with_two_stashes(mission_of(1, 2 * pay::MISSION_LOST_FINISH_AFTER_MS));
    let mut left = with_two_stashes(mission_of(0, 300_000));
    (left.players[1].left, left.players[1].present_at_end) = (true, false);
    let mut unfinished = with_two_stashes(mission_of(0, 300_000));
    unfinished.end = MatchEnd::Deserted;
    for (what, outcome, given) in [("lost", lost, [0, 0]), ("left", left, [2, 0]), ("deserted", unfinished, [0, 0])] {
        let store = accounts(&outcome.players);
        let before: Vec<_> = [10, 11].map(|account_id| owned(&store, account_id)).into();
        let report = Results::new().settle(&outcome, &store, &terms(), &mut Rng::new(3)).unwrap();
        let got: Vec<usize> = stashed(&report).iter().map(|(_, items)| items.len()).collect();
        assert_eq!(got, given, "{what}");
        for (index, account_id) in [10, 11].into_iter().enumerate() {
            assert_eq!(owned(&store, account_id) == before[index], given[index] == 0, "{what}: {account_id}");
        }
    }
}

/// The count is a mission's: no other kind of match gives anything for it.
#[test]
fn no_other_match_gives_an_item_for_stashes() {
    for paid_as in [PaidAs::Normal, PaidAs::PrivateRoom, PaidAs::WithBots] {
        let outcome = MatchResult { paid_as, ..with_two_stashes(mission_of(0, 300_000)) };
        let store = accounts(&outcome.players);
        let report = Results::new().settle(&outcome, &store, &terms(), &mut Rng::new(3)).unwrap();
        assert!(stashed(&report).iter().all(|(_, items)| items.is_empty()), "{paid_as:?}");
    }
}

/// Everything a settlement writes of an account.
fn kept_of(store: &GameAccounts, outcome: &MatchResult) -> Vec<String> {
    outcome.players.iter().map(|player| format!("{:?}", account(store, player.account_id))).collect()
}

/// `outcome` settled twice: the second time gives nobody anything and makes no report.
fn assert_settled_once(outcome: &MatchResult) {
    let store = accounts(&outcome.players);
    let results = Results::new();
    let first = results.settle(outcome, &store, &terms(), &mut Rng::new(3)).unwrap();
    assert!(first.players.iter().all(|player| player.reward.money > 0), "the first one pays");
    let kept = kept_of(&store, outcome);
    assert!(results.take_unseen(10).is_some());

    assert!(results.settle(outcome, &store, &terms(), &mut Rng::new(4)).is_none());
    assert_eq!(kept_of(&store, outcome), kept);
    assert!(!results.has_unseen(10), "no second screen");
    assert_eq!(results.find(MATCH), Some(first), "the screen is the first one's");
}

#[test]
fn a_match_settled_already_pays_nothing() {
    assert_settled_once(&result(alice_and_bob()));
}

#[test]
fn a_mission_settled_already_pays_nothing_and_gives_no_item_of_its_stashes() {
    assert_settled_once(&with_two_stashes(mission_of(0, 300_000)));
}

/// As after a restart, which draws the match ids anew.
#[test]
fn another_match_of_the_same_id_is_paid() {
    let players = alice_and_bob();
    let store = accounts(&players);
    let results = Results::new();
    results.settle(&result(players.clone()), &store, &terms(), &mut Rng::new(1)).unwrap();
    let mut later = result(players);
    later.replay_id = ReplayId::new(MATCH, std::time::UNIX_EPOCH + std::time::Duration::from_secs(1));
    let before = account(&store, 10).generic_money;
    let report = results.settle(&later, &store, &terms(), &mut Rng::new(2)).unwrap();
    assert!(report.players[0].reward.money > 0);
    assert!(account(&store, 10).generic_money > before);
}

/// An account that left and came back has two places in the result, and is one player.
#[test]
fn a_player_who_came_back_gets_the_stashes_items_once() {
    let mut outcome = with_two_stashes(mission_of(0, 300_000));
    let mut back = outcome.players[0].clone();
    (back.place, back.session_id) = (2, back.session_id + 100);
    (outcome.players[0].left, outcome.players[0].present_at_end) = (true, false);
    outcome.players.push(back);
    let store = accounts(&outcome.players);
    let report = Results::new().settle(&outcome, &store, &terms(), &mut Rng::new(3)).unwrap();
    let alice: Vec<usize> =
        stashed(&report).iter().filter(|(account_id, _)| *account_id == 10).map(|(_, items)| items.len()).collect();
    assert_eq!(alice, [2]);
}

/// The gift of a match's end is off in a mission, and one setting turns it on: a won one then asks no score for it.
#[test]
fn a_mission_gives_the_gift_of_a_match_only_when_it_is_set_to() {
    let outcome = mission_of(0, 300_000);
    for (mission_gift, given) in [(pay::MISSION_GIFT, false), (pay::Gift::AsAgainstBots, true)] {
        let store = accounts(&outcome.players);
        let common = Terms { mission_gift, ..terms() };
        let report = Results::new().settle(&outcome, &store, &common, &mut Rng::new(3)).unwrap();
        for kept in &report.players {
            assert_eq!(kept.reward.drop.is_some(), given, "{}: {mission_gift:?}", kept.account_id);
        }
    }
}

/// Everyone there at a won end has the floor too, however little they shot: the quiet one, whom a lost end or another
/// kind of match asks 30 points of.
#[test]
fn a_won_missions_quiet_player_is_topped_up_to_the_floor() {
    let mut won = mission_of(0, 300_000);
    let mut carol = won.players[0].clone();
    (carol.place, carol.session_id, carol.account_id, carol.name) = (2, 102, 12, "Carol".to_owned());
    won.players.push(carol);
    let paid = settle_mission(&won, 0);
    let (alice, bob) = (&paid[0].0.reward, &paid[1].0.reward);
    assert_eq!((bob.score, bob.won), (0, true));
    // The median is one of the two who fought, and they are paid alike.
    assert_eq!(bob.money, (f64::from(alice.money) * pay::FLOOR_OF_MEDIAN) as u32, "{alice:?} {bob:?}");

    let lost = MatchResult { winner: Some(1), ..won };
    let paid = settle_mission(&lost, 0);
    let (alice, bob) = (&paid[0].0.reward, &paid[1].0.reward);
    assert!(f64::from(bob.money) < f64::from(alice.money) * pay::FLOOR_OF_MEDIAN, "{alice:?} {bob:?}");
}

/// The stashes of a mission are what it gives at random: no card is used on its screen, and none is taken.
#[test]
fn a_mission_takes_no_drop_card() {
    let outcome = mission_of(0, 300_000);
    let store = accounts(&outcome.players);
    let card = Dictionary::shared().item_named(DROP_CARD).unwrap().dict_id;
    let cards = store.get(10).unwrap().locked().add_item(card, 3);
    let results = Results::new();
    results.settle(&outcome, &store, &terms(), &mut Rng::new(3)).unwrap();
    let used = use_card_of(&results, &store, MATCH, 10, cards, &mut Rng::new(5));
    assert_eq!(used, Err(DropCardRefusal::Mission));
}

/// A mission can be lost on purpose, again and again: so its finishers' silver asks for eight minutes of play.
#[test]
fn a_lost_mission_pays_its_finishers_silver_only_after_eight_minutes() {
    let after = pay::MISSION_LOST_FINISH_AFTER_MS;
    for (played_ms, silver) in [(after - 1, 0), (after, pay::FINISH_SILVER)] {
        let lost = mission_of(1, played_ms);
        let paid = settle_mission(&lost, pay::FINISH_SILVER);
        let bare = settle_mission(&lost, 0);
        let (alice, bob) = (&paid[0].0.reward, &paid[1].0.reward);
        assert!(!alice.won && !alice.forfeited && alice.story_bonus == 0, "{played_ms}");
        assert_eq!(alice.money, bare[0].0.reward.money + silver, "{played_ms}");
        // As against bots: nothing of these to one who did nothing.
        assert_eq!(bob.money, bare[1].0.reward.money, "{played_ms}");
        assert!(alice.drop.is_none() && bob.drop.is_none(), "{played_ms}");
    }
}

#[test]
fn a_mission_deserted_or_left_pays_nothing() {
    for (end, left) in [(MatchEnd::Deserted, false), (MatchEnd::ModeRule, true)] {
        let mut outcome = MatchResult { end, ..mission_of(0, 600_000) };
        (outcome.players[0].left, outcome.players[0].present_at_end) = (left, !left);
        let (alice, got) = &settle_mission(&outcome, pay::FINISH_SILVER)[0];
        let reward = &alice.reward;
        assert!(reward.forfeited, "{end:?}");
        assert_eq!((reward.money, reward.story_bonus, reward.experience, *got), (0, 0, 0, 0), "{end:?}");
        assert!(reward.drop.is_none(), "{end:?}");
    }
}

/// Paid once: to an account that left a mission and came back, its latest place's pay and one bonus; and a report kept
/// over a restart is shown again as a mission's, with nothing to pay it from.
#[test]
fn a_mission_is_paid_once_to_one_who_came_back_and_once_over_a_restart() {
    let once = mission_of(0, 300_000);
    let mut twice = once.clone();
    let mut back = twice.players[0].clone();
    (back.place, back.session_id) = (2, back.session_id + 100);
    (twice.players[0].left, twice.players[0].present_at_end) = (true, false);
    twice.players.push(back);
    let settle = |outcome: &MatchResult| {
        let store = accounts(&once.players);
        let before = account(&store, 10).generic_money;
        let results = Results::new();
        let report = results.settle(outcome, &store, &terms(), &mut Rng::new(3)).unwrap();
        let alice: Vec<Reward> =
            report.players.iter().filter(|kept| kept.account_id == 10).map(|kept| kept.reward.clone()).collect();
        (alice, account(&store, 10).generic_money - before, results)
    };
    let (plain, plain_silver, _) = settle(&once);
    let (alice, silver, results) = settle(&twice);
    assert_eq!(alice.len(), 1, "one row");
    assert_eq!((alice[0].story_bonus, alice[0].money, silver), (4_000, plain[0].money, plain_silver));

    let mut repository = MemoryGameRepository::default();
    results.save_changes(&mut repository);
    let restored = Results::restored(repository.load_results().unwrap());
    let report = restored.take_unseen(10).expect("its screen").report;
    assert_eq!((report.match_id, report.paid_as), (MATCH, PaidAs::Mission));
    assert!(restored.take_unseen(10).is_none(), "shown once");
}

#[test]
fn a_private_room_and_a_match_against_bots_are_kept_by_their_kind() {
    for (paid_as, kind) in [
        (PaidAs::PrivateRoom, MatchKind::Private),
        (PaidAs::WithBots, MatchKind::VsBots),
    ] {
        let players = alice_and_bob();
        let store = accounts(&players);
        let results = Results::new();
        let mut result = result(players);
        result.paid_as = paid_as;
        results.settle(&result, &store, &terms(), &mut Rng::new(1));
        let records = history_of(&results);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].kind, kind);
    }
}

#[test]
fn a_public_match_counts_with_two_players_no_bot_five_minutes_and_a_trusted_result() {
    use history::Eligibility::{Counted, FewPlayers, NoResult, Short, WithBots};
    let names = ["A", "B", "C", "D"];
    for (humans, bot, played_ms, trusted_by, eligibility) in [
        (2, false, Some(300_000), 2, Counted),
        (1, false, Some(600_000), 1, FewPlayers),
        (2, true, Some(600_000), 2, WithBots),
        (3, true, Some(600_000), 2, WithBots),
        (2, false, Some(299_999), 2, Short),
        (2, false, Some(600_000), 0, NoResult),
    ] {
        let mut players: Vec<PlayerResult> = names[..humans + usize::from(bot)]
            .iter()
            .enumerate()
            .map(|(place, name)| {
                player(
                    place as u8,
                    place as u8 % 2,
                    name,
                    PlayerStatistics::default(),
                )
            })
            .collect();
        if bot {
            players.last_mut().unwrap().driven = true;
        }
        let store = accounts(&players);
        let results = Results::new();
        let mut result = result(players);
        result.played_ms = played_ms;
        result.trusted_by = trusted_by;
        results.settle(&result, &store, &terms(), &mut Rng::new(1));
        let record = &history_of(&results)[0];
        assert_eq!(
            record.kind,
            MatchKind::Public(eligibility),
            "{humans} players, a bot {bot}, {played_ms:?} ms, trusted by {trusted_by}"
        );
        if trusted_by == 0 {
            assert_eq!(record.info.winner, history::Winner::Unknown);
            let line = &record.players[0].line;
            assert_eq!(line.outcome, history::Outcome::Neither);
            assert_eq!(line.counters, history::Counters::default());
        }
    }

    // A match that never began has nobody in it: nothing is kept.
    let players = alice_and_bob();
    let store = accounts(&players);
    let results = Results::new();
    let mut waited = result(players);
    waited.played_ms = None;
    results.settle(&waited, &store, &terms(), &mut Rng::new(1));
    assert!(history_of(&results).is_empty());
}

#[test]
fn the_history_keeps_the_kits_with_a_counter_and_their_shots() {
    let mut players = alice_and_bob();
    // Alice fired with her first kit and her second; Bob only with his
    // third, which he switched to; Carol did nothing at all.
    let mut alice = counters_of(
        0,
        &[
            (event::KILL, 3),
            (event::HEADSHOT_KILL, 1),
            (event::BULLET_FIRE, 100),
            (event::BULLET_HIT, 30),
        ],
    );
    alice.events[event::BULLET_FIRE][1] = 50;
    alice.events[event::BULLET_HIT][1] = 20;
    players[0].statistics = Some(alice);
    players[1].statistics = Some(counters_of(
        2,
        &[(event::DEATH, 3), (event::BULLET_FIRE, 7)],
    ));
    players.push(player(2, 0, "Carol", PlayerStatistics::default()));
    let store = accounts(&players);
    let pistol = {
        let alice = account(&store, 10);
        let held = alice.kits[0].slots[7].unwrap().item_id;
        alice.item(held).unwrap().dict_id
    };
    let results = Results::new();
    results.settle(&result(players), &store, &terms(), &mut Rng::new(1));
    let record = &history_of(&results)[0];

    let alice = &record.players[0];
    assert_eq!(
        (alice.line.counters.shots, alice.line.counters.hits),
        (150, 50)
    );
    assert_eq!(
        alice.kits,
        [
            history::KitLine {
                kit: 0,
                counts: history::KitCounts {
                    kills: 3,
                    headshots: 1,
                    shots: 100,
                    hits: 30,
                },
                // The TT-33 in slot 7; its clip in slot 8 is ammo, not kept.
                items: vec![history::KitItem {
                    slot: history::GearSlot::of(7).unwrap(),
                    dict_id: pistol,
                }],
            },
            history::KitLine {
                kit: 1,
                counts: history::KitCounts {
                    kills: 0,
                    headshots: 0,
                    shots: 50,
                    hits: 20,
                },
                items: Vec::new(),
            },
        ]
    );
    let bob = &record.players[1].kits;
    assert_eq!(bob.len(), 1, "not the kit the account plays");
    assert_eq!((bob[0].kit, bob[0].counts.shots), (2, 7));
    let carol = &record.players[2].kits;
    assert_eq!(carol.len(), 1);
    assert_eq!(carol[0].kit, 0, "nothing counted: the kit it plays");
}

#[test]
fn the_history_keeps_what_the_games_counted_by_weapon() {
    use survarium::v026g::match_msgs::snapshot::WeaponCounts;
    let counted = vec![
        WeaponCounts {
            deaths: 1,
            held_ms: 2_000,
            ..WeaponCounts::default()
        },
        WeaponCounts {
            dict_id: 155,
            kills: 3,
            headshots: 1,
            wall_kills: 1,
            ricochet_kills: 2,
            deaths: 2,
            shots: 100,
            hits: 30,
            damage: 31_000,
            kill_distance_dm: 900,
            longest_kill_dm: 450,
            held_ms: 61_250,
        },
    ];
    for trusted_by in [2, 0] {
        let mut players = alice_and_bob();
        players[0].weapons = counted.clone();
        let store = accounts(&players);
        let results = Results::new();
        let mut result = result(players);
        result.trusted_by = trusted_by;
        results.settle(&result, &store, &terms(), &mut Rng::new(1));
        let record = &history_of(&results)[0];
        let alice = &record.players[0].weapons;
        if trusted_by == 0 {
            assert!(alice.is_empty(), "no trusted result: none of its numbers");
            continue;
        }
        assert_eq!(alice.keys().copied().collect::<Vec<_>>(), [0, 155]);
        assert_eq!(
            alice[&155],
            history::WeaponCounts {
                kills: 3,
                headshots: 1,
                wall_kills: 1,
                ricochet_kills: 2,
                deaths: 2,
                shots: 100,
                hits: 30,
                damage: 31_000,
                kill_distance_dm: 900,
                longest_kill_dm: 450,
                held_ms: 61_250,
            }
        );
        assert_eq!((alice[&0].deaths, alice[&0].held_ms), (1, 2_000));
        assert!(record.players[1].weapons.is_empty());
    }
}

#[test]
fn a_research_match_keeps_captures_not_batteries() {
    let mut players = alice_and_bob();
    players[0].statistics = Some(counters_of(
        0,
        &[
            (event::RESEARCH_CAPTURE, 150),
            (event::PUT_VICTORY_ITEM_IN_CONTAINER, 1),
        ],
    ));
    let store = accounts(&players);
    let results = Results::new();
    let mut result = result(players);
    result.mode = GameMode::Research;
    results.settle(&result, &store, &terms(), &mut Rng::new(1));
    let counters = history_of(&results)[0].players[0].line.counters;
    assert_eq!((counters.capture_hundredths, counters.batteries), (150, 0));
}

/// A repository that cannot write a match to the history (a row that breaks
/// one of its CHECKs would do).
struct HistoryFails {
    inner: MemoryGameRepository,
}

impl GameRepository for HistoryFails {
    fn load_all(&mut self) -> Result<Vec<(u32, Account)>, crate::persist::PersistError> {
        self.inner.load_all()
    }
    fn save(
        &mut self,
        account_id: u32,
        account: &Account,
    ) -> Result<(), crate::persist::PersistError> {
        self.inner.save(account_id, account)
    }
    fn describe(&self) -> String {
        "history fails".to_owned()
    }
    fn load_results(&mut self) -> Result<Vec<(String, String)>, crate::persist::PersistError> {
        self.inner.load_results()
    }
    fn save_result(&mut self, key: &str, body: &str) -> Result<(), crate::persist::PersistError> {
        self.inner.save_result(key, body)
    }
    fn delete_result(&mut self, key: &str) -> Result<(), crate::persist::PersistError> {
        self.inner.delete_result(key)
    }
    fn record_match(
        &mut self,
        _record: &history::MatchRecord,
    ) -> Result<(), crate::persist::PersistError> {
        Err(crate::persist::PersistError::GameData("a CHECK".to_owned()))
    }
}

/// A match that cannot be written is tried again a bounded number of times,
/// then dropped: it does not stay in the changes for ever.
#[test]
fn a_match_the_history_cannot_take_is_dropped_after_its_tries() {
    let players = alice_and_bob();
    let store =
        GameAccounts::with_repository(Box::new(MemoryGameRepository::default())).unwrap();
    for player in &players {
        store.get_or_create(player.account_id, &player.name);
    }
    let results = Results::attached(&store);
    results.settle(&result(players), &store, &terms(), &mut Rng::new(1));
    assert_eq!(history_of(&results).len(), 1);
    let mut repository = HistoryFails {
        inner: MemoryGameRepository::default(),
    };
    for _ in 1..RECORD_TRIES {
        results.save_changes(&mut repository);
        assert_eq!(history_of(&results).len(), 1, "retried");
    }
    results.save_changes(&mut repository);
    assert!(history_of(&results).is_empty(), "dropped");
    assert!(results.inner.locked().changes.is_empty());
}

#[test]
fn the_history_is_written_at_the_next_save() {
    let dir = std::env::temp_dir().join(format!(
        "srp-g26-history-save-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let repository = crate::v026g::SqliteGameRepository::open_in(&dir).unwrap();
    let store = GameAccounts::with_repository(Box::new(repository)).unwrap();
    let players = alice_and_bob();
    for player in &players {
        store.get_or_create(player.account_id, &player.name);
    }
    let results = Results::attached(&store);
    results.settle(&result(players), &store, &terms(), &mut Rng::new(1));
    store.flush();
    assert!(history_of(&results).is_empty());
    let history = store.history().unwrap();
    let matches = history
        .player_matches(10, crate::v026g::persist::history::MatchesPage::newest(10))
        .unwrap();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].line.kills, 3);
    assert_eq!(matches[0].kits.len(), 1);
    assert_eq!(
        history.player(11).unwrap().unwrap().totals.matches,
        1,
        "two players: counted"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A free-for-all's history names who won as the pay does: everyone with
/// the most kills, whatever the column its screen put it in.
#[test]
fn a_free_for_alls_history_keeps_its_winners_by_kills() {
    let players = ffa_players(&[("Carol", 7, 9), ("Bob", 12, 5), ("Dave", 0, 14), ("Alice", 12, 3)]);
    let store = accounts(&players);
    let results = Results::new();
    let report = results
        .settle(&ffa_result(players), &store, &terms(), &mut Rng::new(1))
        .unwrap();
    let record = &history_of(&results)[0];
    assert_eq!(record.info.winner, history::Winner::Solo);
    // Each its own side: placed among everyone, by kills (a tie: the roster's order).
    let places: Vec<u8> = record.players.iter().map(|player| player.line.place).collect();
    assert_eq!(places, [3, 1, 4, 2]);
    for (line, paid) in record.players.iter().zip(&report.players) {
        assert_eq!(line.account_id, paid.account_id);
        let outcome = if paid.reward.won {
            history::Outcome::Won
        } else {
            history::Outcome::Lost
        };
        assert_eq!(line.line.outcome, outcome, "{}", line.account_id);
    }
}

/// An Arms Race match settled (`docs/notes/arms-race.md`): the battery strike's winner alone wins,
/// whatever the kills; the screen ranks by the climb, then Free for all's order, each row's score
/// the kills that counted for the ladder, 0 to 31.
#[test]
fn an_arms_race_pays_the_win_to_the_battery_strike_and_shows_the_ladder_kills() {
    use survarium::v026g::arms_race::Climb;
    let mut players = ffa_players(&[("Carol", 9, 2), ("Bob", 3, 5), ("Dave", 12, 1), ("Alice", 0, 14)]);
    for (player, climb) in players.iter_mut().zip([
        Climb::Climbing { progress: 5 },
        Climb::Won,
        Climb::Climbing { progress: 30 },
        Climb::Climbing { progress: 0 },
    ]) {
        player.climb = Some(climb);
    }
    let store = accounts(&players);
    let result = MatchResult { mode: GameMode::ArmsRace, ..ffa_result(players.clone()) };
    let report = Results::new().settle(&result, &store, &terms(), &mut Rng::new(1)).unwrap();
    let won: Vec<bool> = report.players.iter().map(|player| player.reward.won).collect();
    assert_eq!(won, [false, true, false, false]);
    let (stats, bob_won) = ffa_screen_read(&report, players[1].account_id);
    assert!(bob_won);
    let mut rows: Vec<(String, u16)> = stats.rows.iter().map(|row| (row.name.clone(), row.score)).collect();
    // The kills that counted for the ladder (the owner, 2026-12-03: "enough to just show number of
    // kills"): the strike's winner 31, the battery's holder 30.
    rows.sort_by_key(|(_, kills)| std::cmp::Reverse(*kills));
    assert_eq!(rows[..2].iter().map(|(_, kills)| *kills).collect::<Vec<_>>(), [31, 30]);
    assert_eq!(rows.iter().find(|(name, _)| name == "Carol").map(|(_, kills)| *kills), Some(5));
    assert_eq!(rows.iter().find(|(name, _)| name == "Alice").map(|(_, kills)| *kills), Some(0));
    let (_, carol_won) = ffa_screen_read(&report, players[0].account_id);
    assert!(!carol_won);
    // At the time limit, the highest climb wins, ties share; nobody who made no ladder kill.
    let mut players = ffa_players(&[("Carol", 9, 2), ("Bob", 3, 5), ("Dave", 12, 1)]);
    for (player, progress) in players.iter_mut().zip([7, 7, 4]) {
        player.climb = Some(Climb::Climbing { progress });
    }
    let store = accounts(&players);
    let result = MatchResult { mode: GameMode::ArmsRace, ..ffa_result(players) };
    let report = Results::new().settle(&result, &store, &terms(), &mut Rng::new(1)).unwrap();
    let won: Vec<bool> = report.players.iter().map(|player| player.reward.won).collect();
    assert_eq!(won, [true, true, false]);
}

#[test]
fn pvb_min_actions_soft_floor_finish_silver_and_drop_chance() {
    let base_terms = Terms {
        finish_silver: 20_000,
        pvb_min_actions: 8,
        ..terms()
    };

    let run = |events: &[(usize, u16)], t: &Terms, seed: u64| {
        let (store, _) = against_bots_account();
        let mut outcome = against_bots(MatchEnd::TimeLimit, true);
        outcome.players[0] = player(0, 0, "Alice", counters_of(0, events));
        let report = Results::new()
            .settle(&outcome, &store, t, &mut Rng::new(seed))
            .unwrap();
        report.players[0].clone()
    };

    // Below 8 actions (3 kills + 1 assist = 4): keeps row silver/exp (soft floor),
    // but gets no 20k finish silver and no drop.
    let low = run(&[(event::KILL, 3), (event::ASSIST, 1)], &base_terms, 1);
    let low_no_finish = run(
        &[(event::KILL, 3), (event::ASSIST, 1)],
        &Terms {
            finish_silver: 0,
            pvb_min_actions: 0,
            ..base_terms
        },
        1,
    );
    assert!(!low.reward.forfeited);
    assert!(low.reward.money > 0 && low.reward.experience > 0);
    assert_eq!(low.reward.money, low_no_finish.reward.money);
    assert_eq!((low.reward.drop, low.reward.drop_chance), (None, 0.0));
    assert_eq!(low.full.drop_chances, [0.0; 4]);

    // Exactly 8 actions via Battery Retrieval (2 kills + 2 assists + 2 batteries = 8):
    // qualifies for flat 20,000 finish silver and drop.
    let br_events = [
        (event::KILL, 2),
        (event::ASSIST, 2),
        (event::PUT_VICTORY_ITEM_IN_CONTAINER, 2),
    ];
    let qualified = run(&br_events, &base_terms, 1);
    let qualified_no_finish = run(
        &br_events,
        &Terms {
            finish_silver: 0,
            ..base_terms
        },
        1,
    );
    assert_eq!(qualified.reward.money, qualified_no_finish.reward.money + 20_000);
    assert!(qualified.reward.drop.is_some());
    assert_eq!(qualified.full.drop_chances, [1.0, 0.0, 0.0, 0.0]);
}

/// A late joiner of a match against bots (the BOT room) needs the share of
/// `SRP_PVB_MIN_ACTIONS` it was in for, rounded up: in for a tenth of play,
/// 2 of 12. The same counters over the whole of play stay below the floor.
#[test]
fn pvb_min_actions_of_a_late_joiner_are_its_share_of_play() {
    let terms = Terms {
        finish_silver: 20_000,
        pvb_min_actions: 12,
        ..terms()
    };
    let run = |time_in_match_ms: u32| {
        let (store, _) = against_bots_account();
        let mut outcome = against_bots(MatchEnd::TimeLimit, true);
        outcome.players[0] = player(0, 0, "Alice", counters_of(0, &[(event::KILL, 2)]));
        outcome.players[0].time_in_match_ms = time_in_match_ms;
        let report = Results::new().settle(&outcome, &store, &terms, &mut Rng::new(1)).unwrap();
        report.players[0].reward.clone()
    };
    let whole = run(600_000);
    assert_eq!((whole.drop.is_some(), whole.drop_chance), (false, 0.0));
    let late = run(60_000);
    assert_eq!((late.drop.is_some(), late.drop_chance), (true, 1.0));
    assert_eq!(late.money, whole.money + 20_000);
    let later = run(30_000);
    assert!(later.drop.is_some());
}

#[test]
fn a_kept_reports_packed_record_is_checked_as_a_whole_kit() {
    use survarium::v026g::scopes::fixtures::{self, COBRA, PSO_1};
    use survarium::v026g::weapon_kit::{self, GRIP_SLOT, MUZZLE_SLOT};
    use survarium::v026g::weapon_modules::{self, Kind};

    let dictionary = fixtures::dictionary_of(&fixtures::with_scopes());
    let host = dictionary.item_named("ak_74m").unwrap().dict_id;
    // Two category-22 items as muzzle device and grip. Neither is used as
    // an optic, even though the packed record is held in the scope slot.
    let fits = [(host, PSO_1, Kind::Muzzle), (host, COBRA, Kind::Grip)];
    let modules = weapon_modules::fixtures::modules(&fits);
    let packed = weapon_kit::pack(&[
        lobby::Upgrade { id: 61, a: PSO_1.into(), value: 0, param: MUZZLE_SLOT },
        lobby::Upgrade { id: 62, a: COBRA.into(), value: 0, param: GRIP_SLOT },
    ]);
    assert_eq!(packed.len(), 1);
    assert!(report_kit_fits(&dictionary, &modules, host, &[], packed[0]));
    let lost = weapon_modules::fixtures::modules(&fits[..1]);
    assert!(!report_kit_fits(&dictionary, &lost, host, &[], packed[0]));
}

/// Alice's win in `outcome`, a match with bots on `map`, pays under the most the real server takes for the map from an
/// offline server ([`crate::v026g::offline::Ceiling`]), with the kit's four pay bonuses on.
fn assert_paid_under_the_offline_ceiling(map: &survarium::v026g::maps::MapMode, outcome: &MatchResult) {
    let terms = Terms::at(NOW);
    let store = accounts(&outcome.players[..1]);
    quests::choose_faction(&mut store.get(10).unwrap().locked(), 2).unwrap();
    kit_with(&store, [&[1230], &[1230], &[1240, 1260], &[1240, 1260]]);
    let report = Results::new().settle(outcome, &store, &terms, &mut Rng::new(1)).unwrap();
    let reward = &report.players[0].reward;
    assert!(reward.won && reward.money > pay::FINISH_SILVER && reward.reputation > 0, "{}: {reward:?}", map.id);
    let ceiling = crate::v026g::offline::Ceiling::of(map, &terms);
    let paid = (reward.money, reward.experience, reward.reputation);
    assert!(
        paid.0 <= ceiling.silver && paid.1 <= ceiling.experience && paid.2 <= ceiling.reputation,
        "map {} ({:?}): {paid:?} over {ceiling:?}",
        map.id,
        map.mode
    );
    println!("map {} mode {}: {paid:?} of {ceiling:?}", map.id, map.mode.lobby_number());
}

/// On every map each plays alone, a rich offline win pays under the most the real server takes for that map: thirty kills,
/// all headshots, everything else that scores and the map's whole time. The ceiling is some fifty to a hundred times such a
/// win: this finds one that has lost its measure, not one that is a little low.
fn thirty_kills_are_under_the_offline_ceiling() {
    use survarium::v026g::arms_race::Climb;
    use survarium::v026g::maps::{self, Sides};
    let mut modes = std::collections::BTreeSet::new();
    for map in maps::playable().filter(|map| map.mode.sides() == Sides::Own) {
        let marks = map.catch_battery.map_or(0, |params| catch_battery::marks(params.limits()) as u16);
        let mut players = ffa_players(&[("Alice", 30, 10), ("Bot", 20, 30)]);
        let made = counters_of(
            0,
            &[
                (event::KILL, 30),
                (event::HEADSHOT_KILL, 30),
                (event::ASSIST, 15),
                (event::DEATH, 10),
                (ENTRAP_ENEMY, 10),
                (event::ARTEFACT, 10),
                (event::WINNING_TEAM_VI_BONUS, 10),
                (event::PUT_VICTORY_ITEM_IN_CONTAINER, marks),
            ],
        );
        players[0].score = snapshot::score(&made, &static_info::score_weights(map.mode.rules()));
        players[0].statistics = Some(made);
        players[0].time_in_match_ms = map.match_time * 1000;
        players[0].held = map.catch_battery.map(|params| params.limits().target());
        players[0].climb = (map.mode == GameMode::ArmsRace).then_some(Climb::Won);
        (players[1].driven, players[1].account_id, players[1].session_id) = (true, 0, 0);
        let outcome = MatchResult {
            map_id: map.id,
            mode: map.mode,
            played_ms: Some(map.match_time * 1000),
            trusted_by: 1,
            paid_as: PaidAs::WithBots,
            ..ffa_result(players)
        };
        assert_paid_under_the_offline_ceiling(map, &outcome);
        modes.insert(map.mode.lobby_number());
    }
    assert!(modes.contains(&GameMode::FreeForAll.lobby_number()), "{modes:?}");
}

#[test]
fn an_offline_free_for_all_of_thirty_kills_is_under_the_ceiling() {
    thirty_kills_are_under_the_offline_ceiling();
}

/// The maps of Catch the Battery and Arms Race are in the players' data alone. `SRP_GAME_DATA=<server-game-data.db>
/// cargo test -p session --lib -- --ignored --exact
/// v026g::rewards::tests::an_offline_match_of_every_free_for_all_version_is_under_the_ceiling`.
#[test]
#[ignore = "needs SRP_GAME_DATA: a release's server game data; run alone"]
fn an_offline_match_of_every_free_for_all_version_is_under_the_ceiling() {
    use survarium::v026g::{game_data, maps};
    let path = std::env::var_os(game_data::GAME_DATA_ENV).expect("SRP_GAME_DATA");
    game_data::init_from(std::path::Path::new(&path)).expect("its data, alone");
    for mode in [GameMode::CatchTheBattery, GameMode::ArmsRace] {
        assert!(maps::playable_in(mode).next().is_some(), "{mode:?}");
    }
    thirty_kills_are_under_the_offline_ceiling();
}

/// The same of an Artifact Hunt won 5 to 0 by one player's deliveries, each carried from the take to the base alone, with
/// thirty kills beside them.
fn five_deliveries_are_under_the_offline_ceiling(map: &survarium::v026g::maps::MapMode) {
    let goal = u16::from(map.artefact_hunt.expect("its rule's parameters").goal());
    let made = counters_of(
        0,
        &[
            (event::KILL, 30),
            (event::HEADSHOT_KILL, 30),
            (event::ASSIST, 15),
            (event::DEATH, 10),
            (event::ARTEFACT, 10),
            (event::PUT_VICTORY_ITEM_IN_CONTAINER, goal),
            // A share in hundredths: the whole of each.
            (event::BRING_VICTORY_ITEM, 100 * goal),
        ],
    );
    let mut alice = player(0, 0, "Alice", PlayerStatistics::default());
    alice.score = snapshot::score(&made, &static_info::score_weights(map.mode.rules()));
    (alice.kills, alice.deaths) = (30, 10);
    alice.statistics = Some(made);
    alice.time_in_match_ms = map.match_time * 1000;
    let mut bot = player(1, 1, "Bot", counters_of(0, &[(event::KILL, 10), (event::DEATH, 30)]));
    (bot.driven, bot.account_id, bot.session_id) = (true, 0, 0);
    let outcome = MatchResult {
        map_id: map.id,
        mode: map.mode,
        team_points: [goal, 0],
        played_ms: Some(map.match_time * 1000),
        trusted_by: 1,
        paid_as: PaidAs::WithBots,
        ..result(vec![alice, bot])
    };
    assert_paid_under_the_offline_ceiling(map, &outcome);
}

/// On a map of it made up: the test data has none.
#[test]
fn an_offline_hunt_of_five_deliveries_is_under_the_ceiling() {
    use survarium::v026g::maps::fixtures::{self, AddedMap};
    let hunt = AddedMap::level_12_artefact_hunt();
    let table = fixtures::table_of(&fixtures::with_map(&hunt)).unwrap();
    five_deliveries_are_under_the_offline_ceiling(table.iter().find(|map| map.id == hunt.id).unwrap());
}

/// On the maps offered, with the players' data. `SRP_GAME_DATA=<server-game-data.db> cargo test -p session --lib --
/// --ignored --exact v026g::rewards::tests::an_offline_hunt_on_every_offered_map_is_under_the_ceiling`.
#[test]
#[ignore = "needs SRP_GAME_DATA: a release's server game data; run alone"]
fn an_offline_hunt_on_every_offered_map_is_under_the_ceiling() {
    let path = std::env::var_os(survarium::v026g::game_data::GAME_DATA_ENV).expect("SRP_GAME_DATA");
    survarium::v026g::game_data::init_from(std::path::Path::new(&path)).expect("its data, alone");
    let hunt = |map: &&survarium::v026g::maps::MapMode| map.mode == GameMode::ArtefactHunt;
    let maps: Vec<_> = crate::v026g::pvb::offered_maps().filter(hunt).collect();
    assert_eq!(maps.len(), 8);
    for map in maps {
        five_deliveries_are_under_the_offline_ceiling(map);
    }
}

/// The log names the mode by its number in the lobby, a twist's own, the seconds the pay is of, and the roster place.
#[test]
fn a_reward_is_one_line_of_the_log_with_its_mode_and_time() {
    let mut players = ffa_players(&[("Alice", 12, 3)]);
    players[0].time_in_match_ms = 754_321;
    let reward = Reward { standing: Standing::Finished, money: 41_000, experience: 900, score: 150, ..Reward::default() };
    let line = |twist| {
        let outcome = MatchResult { twist, paid_as: PaidAs::WithBots, ..ffa_result(players.clone()) };
        reward_line(&outcome, &players[0], &reward)
    };
    assert_eq!(
        line(None),
        "Match 0x77: Alice (Finished) gets 900 experience, 41000 money, 0 reputation with faction 0, quests 0 money, \
         drop None (score 150, 12 kills, 754 s in the match; roster place 0, mode 8, paid as WithBots)"
    );
    let saloon = Armed::Cowboy(survarium::v026g::cowboy::Variation::Colt);
    assert!(line(Some(saloon)).ends_with("mode 10, paid as WithBots)"), "{}", line(Some(saloon)));
}

/// What every other kind of match pays, to the coin, is what it paid before missions were paid: the figures were
/// written down by this test on the code of before. Five players: one who fought, one of the other team who did, one who
/// did nothing, one who left, one who came late; in a match against bots a bot besides.
#[test]
fn a_missions_pay_moves_no_other_kinds_by_a_coin() {
    let quest = Quests::shared().quest(10101).unwrap();
    let fought = &[(event::KILL, 12), (event::ASSIST, 3), (event::DEATH, 4)][..];
    let mut players = vec![
        player(0, 0, "Alice", counters_of(0, fought)),
        player(1, 1, "Bob", counters_of(0, &[(event::KILL, 4), (event::DEATH, 12)])),
        player(2, 0, "Carol", counters_of(0, &[(event::DEATH, 2)])),
        player(3, 0, "Dave", counters_of(0, fought)),
        player(4, 1, "Erin", counters_of(0, &[(event::KILL, 3), (event::DEATH, 1)])),
    ];
    (players[3].left, players[3].present_at_end) = (true, false);
    players[4].time_in_match_ms = 100_000;
    let mut got = String::new();
    for paid_as in [PaidAs::Normal, PaidAs::PrivateRoom, PaidAs::WithBots] {
        for (end, winner) in [
            (MatchEnd::ModeRule, Some(0)),
            (MatchEnd::ModeRule, Some(1)),
            (MatchEnd::TimeLimit, Some(2)),
            (MatchEnd::Deserted, None),
        ] {
            let mut players = players.clone();
            if paid_as == PaidAs::WithBots {
                let mut bot = player(5, 1, "Bot", counters_of(0, fought));
                (bot.driven, bot.account_id, bot.session_id) = (true, 0, 0);
                players.push(bot);
            }
            let store = accounts(&players[..5]);
            hold_a_quest(&store, 10, quest);
            hold_a_quest(&store, 12, quest);
            let before: Vec<Account> = (10..15).map(|id| account(&store, id)).collect();
            let outcome = MatchResult { paid_as, end, winner, ..result(players) };
            let report = Results::new().settle(&outcome, &store, &Terms::at(NOW), &mut Rng::new(7)).unwrap();
            got += &format!("{paid_as:?} {end:?} {winner:?}\n");
            for (kept, before) in report.players.iter().filter(|kept| kept.account_id != 0).zip(&before) {
                let (reward, after) = (&kept.reward, account(&store, kept.account_id));
                got += &format!(
                    "  {} money {} quests {}/{} exp {}/{} reputation {}/{} daily {} forfeited {} drop {:?} silver +{}\n",
                    kept.account_id,
                    reward.money,
                    reward.quest_money,
                    kept.full.quest_money,
                    reward.experience,
                    after.exp_total - before.exp_total,
                    reward.reputation,
                    after.reputation(1) - before.reputation(1),
                    reward.daily_bonus,
                    reward.forfeited,
                    reward.drop.map(|drop| (drop.dict_id, drop.count)),
                    after.generic_money - before.generic_money,
                );
            }
        }
    }
    println!("{got}");
    assert_eq!(got, TODAY);
}

/// Written by [`a_missions_pay_moves_no_other_kinds_by_a_coin`] on the code of before missions were paid.
const TODAY: &str = r"Normal ModeRule Some(0)
  10 money 53918 quests 508/508 exp 2014/2014 reputation 104/410 daily true forfeited false drop Some((258, 1)) silver +55426
  11 money 38100 quests 0/0 exp 434/434 reputation 0/0 daily false forfeited false drop Some((59, 1)) silver +38100
  12 money 32776 quests 508/508 exp 1250/1250 reputation 14/320 daily true forfeited false drop Some((155, 1)) silver +33784
  13 money 21142 quests 0/0 exp 382/382 reputation 0/0 daily false forfeited false drop None silver +21142
  14 money 36422 quests 0/0 exp 403/403 reputation 0/0 daily false forfeited false drop Some((258, 1)) silver +36422
Normal ModeRule Some(1)
  10 money 52530 quests 0/0 exp 694/694 reputation 48/48 daily false forfeited false drop Some((40, 1)) silver +52530
  11 money 39488 quests 0/0 exp 747/747 reputation 0/0 daily false forfeited false drop Some((15, 1)) silver +39488
  12 money 31388 quests 0/0 exp 312/312 reputation 3/3 daily false forfeited false drop Some((41, 1)) silver +31388
  13 money 21142 quests 0/0 exp 382/382 reputation 0/0 daily false forfeited false drop None silver +21142
  14 money 37810 quests 0/0 exp 716/716 reputation 0/0 daily false forfeited false drop Some((161, 1)) silver +37810
Normal TimeLimit Some(2)
  10 money 52530 quests 0/0 exp 694/694 reputation 48/48 daily false forfeited false drop Some((40, 1)) silver +52530
  11 money 38100 quests 0/0 exp 434/434 reputation 0/0 daily false forfeited false drop Some((15, 1)) silver +38100
  12 money 31388 quests 0/0 exp 312/312 reputation 3/3 daily false forfeited false drop Some((41, 1)) silver +31388
  13 money 21142 quests 0/0 exp 382/382 reputation 0/0 daily false forfeited false drop None silver +21142
  14 money 36422 quests 0/0 exp 403/403 reputation 0/0 daily false forfeited false drop Some((161, 1)) silver +36422
Normal Deserted None
  10 money 52530 quests 0/0 exp 694/694 reputation 48/48 daily false forfeited false drop Some((40, 1)) silver +52530
  11 money 38100 quests 0/0 exp 434/434 reputation 0/0 daily false forfeited false drop Some((15, 1)) silver +38100
  12 money 31388 quests 0/0 exp 312/312 reputation 3/3 daily false forfeited false drop Some((41, 1)) silver +31388
  13 money 21142 quests 0/0 exp 382/382 reputation 0/0 daily false forfeited false drop None silver +21142
  14 money 36422 quests 0/0 exp 403/403 reputation 0/0 daily false forfeited false drop Some((161, 1)) silver +36422
PrivateRoom ModeRule Some(0)
  10 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited false drop None silver +0
  11 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited false drop None silver +0
  12 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited false drop None silver +0
  13 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited false drop None silver +0
  14 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited false drop None silver +0
PrivateRoom ModeRule Some(1)
  10 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited false drop None silver +0
  11 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited false drop None silver +0
  12 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited false drop None silver +0
  13 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited false drop None silver +0
  14 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited false drop None silver +0
PrivateRoom TimeLimit Some(2)
  10 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited false drop None silver +0
  11 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited false drop None silver +0
  12 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited false drop None silver +0
  13 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited false drop None silver +0
  14 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited false drop None silver +0
PrivateRoom Deserted None
  10 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited false drop None silver +0
  11 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited false drop None silver +0
  12 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited false drop None silver +0
  13 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited false drop None silver +0
  14 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited false drop None silver +0
WithBots ModeRule Some(0)
  10 money 53918 quests 508/508 exp 2014/2014 reputation 104/410 daily true forfeited false drop Some((258, 1)) silver +55426
  11 money 8100 quests 0/0 exp 434/434 reputation 0/0 daily false forfeited false drop None silver +8100
  12 money 2776 quests 508/508 exp 1250/1250 reputation 14/320 daily true forfeited false drop None silver +3784
  13 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited true drop None silver +0
  14 money 36422 quests 0/0 exp 403/403 reputation 0/0 daily false forfeited false drop Some((183, 1)) silver +36422
WithBots ModeRule Some(1)
  10 money 52530 quests 0/0 exp 694/694 reputation 48/48 daily false forfeited false drop Some((40, 1)) silver +52530
  11 money 9488 quests 0/0 exp 747/747 reputation 0/0 daily false forfeited false drop None silver +9488
  12 money 1388 quests 0/0 exp 312/312 reputation 3/3 daily false forfeited false drop None silver +1388
  13 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited true drop None silver +0
  14 money 37810 quests 0/0 exp 716/716 reputation 0/0 daily false forfeited false drop Some((15, 1)) silver +37810
WithBots TimeLimit Some(2)
  10 money 52530 quests 0/0 exp 694/694 reputation 48/48 daily false forfeited false drop Some((40, 1)) silver +52530
  11 money 8100 quests 0/0 exp 434/434 reputation 0/0 daily false forfeited false drop None silver +8100
  12 money 1388 quests 0/0 exp 312/312 reputation 3/3 daily false forfeited false drop None silver +1388
  13 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited true drop None silver +0
  14 money 36422 quests 0/0 exp 403/403 reputation 0/0 daily false forfeited false drop Some((15, 1)) silver +36422
WithBots Deserted None
  10 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited true drop None silver +0
  11 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited true drop None silver +0
  12 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited true drop None silver +0
  13 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited true drop None silver +0
  14 money 0 quests 0/0 exp 0/0 reputation 0/0 daily false forfeited true drop None silver +0
";
