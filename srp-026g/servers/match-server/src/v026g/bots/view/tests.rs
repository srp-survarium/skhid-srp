use super::*;
use crate::v026g::bots::objective::{LoneMode, TeamMode};
use crate::v026g::bots::shot_reach::every_reach;
use crate::v026g::bots::side::TEAMS;

fn fix(time: u32, feet: Vec3) -> Fix {
    Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
        time,
        alive: true,
        inserted: 10,
        feet: Some(feet),
        yaw: 0.0,
        pitch: 0.0,
        keys: 0,
        speed: Some(0.0),
    }
}

/// A human's body at place 1 that holds `keys` for `ms` ms from 1.05 s
/// on, then `held_sounds` at its end with `by_body`: the sprint sounds
/// made in all.
fn sprint_sounds(keys: u32, ms: u32, by_body: f32) -> usize {
    sprint_tracker(keys, ms, by_body)
        .sounds
        .iter()
        .filter(|s| s.from == 1 && s.kind == SoundKind::Sprint)
        .count()
}

/// The tracker [`sprint_sounds`] counts in.
fn sprint_tracker(keys: u32, ms: u32, by_body: f32) -> Tracker {
    let kin = Kinematics::default();
    let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
    tracker.entered(1, true);
    assert!(tracker.fixed(1, fix(1_000, Vec3::new(5.0, 0.0, 5.0)), Some(0.8), &kin, None));
    let mut now = 1_000;
    for _ in 0..=ms / 50 {
        now += 50;
        tracker.input(1, now, keys, (0.0, 0.0), 0.0, &kin, None);
    }
    tracker.held_sounds(now, by_body, &kin, None);
    tracker
}

/// A122: the sprint sounds made and the held sprint keys kept quiet by the body are counted for the body's team.
#[test]
fn the_sprint_rule_counts_the_sounds_made_and_the_keys_it_kept_quiet() {
    let sprint = key::SPRINT | key::FORWARD;
    let by = |keys, ms, least| {
        let activity = sprint_tracker(keys, ms, least).sense_activity();
        assert_eq!(activity[0], SenseActivity::default(), "place 1 is on team 1");
        (activity[1].sprint_sounds, activity[1].sprint_quiet)
    };
    assert_eq!(by(sprint, 0, 4.6), (0, 1), "keys held, the body not moving yet");
    assert_eq!(by(sprint, 800, 4.6), (1, 0));
    assert_eq!(by(key::FORWARD, 800, 4.6), (0, 0), "no sprint key held: nothing to keep quiet");
}

/// A122: a carrier guess that reads a use press is counted for the press's team, and again when the press's ray ended
/// short of the battery (the use ray's length decided the miss).
#[test]
fn a_carrier_guess_counts_the_use_presses_it_read_and_those_ended_short() {
    let kin = Kinematics::default();
    let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, false], vec![]).with_use_ray_m(1.8);
    tracker.entered(1, true);
    assert!(tracker.fixed(1, fix(1_000, Vec3::new(0.0, 0.0, 0.0)), Some(0.8), &kin, None));
    tracker.used(
        1,
        UsePress { time: 1_000, feet: Vec3::ZERO, eye: Vec3::new(0.0, 1.5, 0.0), dir: Vec3::new(0.0, 0.0, 1.0) },
    );
    // A battery 1 m ahead is within the ray, one 2.5 m ahead past its 1.8 m.
    for z in [1.0, 2.5] {
        tracker.candidates(Vec3::new(0.0, 1.5, z), None, &[], 1_100);
    }
    let activity = tracker.sense_activity();
    assert_eq!((activity[1].use_judged, activity[1].use_short), (2, 1));
    assert_eq!(activity[0], SenseActivity::default());
}

#[test]
fn the_sprint_sound_follows_the_body_speed() {
    let sprint = key::SPRINT | key::FORWARD;
    // The key rule and the speed (5.0 m/s sprinting after the blend).
    assert_eq!(sprint_sounds(sprint, 0, 4.6), 0, "not moving yet");
    assert_eq!(sprint_sounds(sprint, 800, 4.6), 1, "sprinting");
    // A body that walks (FORWARD alone, 3.5 m/s) or holds FIRE makes none.
    assert_eq!(sprint_sounds(key::FORWARD, 800, 4.6), 0);
    assert_eq!(sprint_sounds(sprint | key::FIRE, 800, 4.6), 0);
    assert_eq!(sprint_sounds(sprint | key::CROUCH, 800, 4.6), 0);
}

/// A man who runs on with no new input is heard where he is seen by then, and not where his last input left him.
#[test]
fn a_sprint_is_heard_where_the_man_is_by_then() {
    let kin = Kinematics::default();
    let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
    tracker.entered(1, true);
    assert!(tracker.fixed(1, fix(1_000, Vec3::new(5.0, 0.0, 5.0)), Some(0.8), &kin, None));
    tracker.input(1, 1_050, key::SPRINT | key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
    let mut heard = Vec::new();
    for now in (1_100..=3_000).step_by(50) {
        tracker.held_sounds(now, 4.6, &kin, None);
        let view = tracker.view(&Clock::running(now, 600.0, 900.0), &kin, None);
        if let Some(sound) = view.sounds.last().filter(|sound| sound.time == now) {
            assert_eq!((sound.kind, sound.at), (SoundKind::Sprint, view.place(1).unwrap().feet));
            heard.push((now, sound.at.z));
        }
    }
    assert!(heard.windows(2).all(|pair| pair[1].0 == pair[0].0 + 500 && pair[1].1 > pair[0].1 + 2.0), "{heard:?}");
    assert!(heard.len() >= 3, "{heard:?}");
}

#[test]
fn weapon_switch_updates_shot_reach_before_next_shot() {
    let kin = Kinematics::default();
    let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
    tracker.entered(1, true);
    tracker.set_shot_reach_of(1, Some(240.0));
    tracker.set_slot_shot_reach_of(1, Some(240.0), Some(80.0));
    assert!(tracker.fixed(1, fix(1_000, Vec3::new(5.0, 0.0, 5.0)), Some(0.8), &kin, None));
    tracker.input(1, 1_050, key::WEAPON_2, (0.0, 0.0), 0.0, &kin, None);
    tracker.input(1, 1_100, key::FIRE, (0.0, 0.0), 0.0, &kin, None);
    let view = tracker.view(&Clock::running(1_100, 600.0, 900.0), &kin, None);
    assert_eq!(view.sounds.last().and_then(|s| s.reach_m), Some(80.0));
    assert_eq!(view.quiet_shots.len(), 1);
    tracker.input(1, 1_150, key::WEAPON_1, (0.0, 0.0), 0.0, &kin, None);
    tracker.input(1, 1_200, key::FIRE, (0.0, 0.0), 0.0, &kin, None);
    let view2 = tracker.view(&Clock::running(1_200, 600.0, 900.0), &kin, None);
    assert_eq!(view2.sounds.last().and_then(|s| s.reach_m), Some(240.0));
}

/// The shots of a silenced gun are kept with the shooter's look, the first of a press and those of the key held; a loud gun's are not. The
/// swing of a stock is a sound.
#[test]
fn a_silenced_guns_shots_are_kept_as_they_were_aimed_and_a_blow_is_heard() {
    let kin = Kinematics::default();
    for (reach_m, is_silenced) in [(Some(80.0), true), (Some(240.0), false), (None, false)] {
        let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
        tracker.entered(1, true);
        tracker.set_shot_reach_of(1, reach_m);
        assert!(tracker.fixed(1, fix(1_000, Vec3::new(5.0, 0.0, 5.0)), Some(0.8), &kin, None));
        tracker.input(1, 1_050, key::FIRE, (0.0, 0.0), 0.0, &kin, None);
        tracker.held_sounds(1_250, 4.6, &kin, None);
        tracker.input(1, 1_300, key::MELEE, (0.0, 0.0), 0.0, &kin, None);
        let view = tracker.view(&Clock::running(1_300, 600.0, 900.0), &kin, None);
        let him = view.place(1).unwrap();
        let kept: Vec<_> = view.quiet_shots.iter().map(|shot| (shot.by, shot.time, shot.eye, shot.yaw, shot.pitch)).collect();
        let as_he_looks = [1_050, 1_250].map(|time| (1, time, him.eye(), him.yaw, him.pitch));
        assert_eq!(kept, if is_silenced { as_he_looks.to_vec() } else { vec![] }, "heard to {reach_m:?}");
        assert_eq!(view.sounds.last().map(|sound| (sound.kind, sound.time)), Some((SoundKind::StockBlow, 1_300)));
    }
}

#[test]
fn a_humans_body_is_reckoned_to_the_clock_and_its_keys_are_heard() {
    let kin = Kinematics::default();
    let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
    tracker.entered(1, true);
    assert!(tracker.fixed(
        1,
        fix(1_000, Vec3::new(5.0, 0.0, 5.0)),
        Some(0.8),
        &kin,
        None
    ));
    tracker.input(
        1,
        1_050,
        key::FORWARD | key::FIRE,
        (0.0, 0.0),
        0.0,
        &kin,
        None,
    );
    tracker.held_sounds(1_100, 4.6, &kin, None);
    let clock = Clock::running(3_000, 600.0, 900.0);
    let view = tracker.view(&clock, &kin, None);
    let human = view.place(1).unwrap();
    assert!(human.alive && human.present);
    // Walking +z from 1.1 s to 3 s: about 6 m on.
    assert!(human.feet.z > 9.0, "{human:?}");
    assert_eq!(human.health, 0.8);
    assert!(
        view.sounds
            .iter()
            .any(|s| s.from == 1 && s.kind == SoundKind::Shot)
    );
    // The bot's place, never seen, is not alive in the view.
    assert!(!view.place(0).unwrap().alive);
}

/// [Gap 8] The enemies a team takes as protected: by the fair rule his life's start (inserted at 10 ms) plus his
/// team's points' time; with the cheat the world's end; teammates and the dead never.
#[test]
fn a_fresh_enemy_is_protected_for_his_points_time() {
    let kin = Kinematics::default();
    let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND, Side::SECOND], &[false; 3], vec![(Team::First, Vec3::ZERO); 3]);
    for place in 0..3 {
        tracker.entered(place, true);
        tracker.fixed(place, fix(1_000, Vec3::new(10.0 * place as f32, 0.0, 10.0)), None, &kin, None);
    }
    tracker.set_spawn_protection(SpawnProtection::Teams([Some(6_000), Some(6_000)]));
    tracker.set_protection(1, Some(9_000), 2_000);
    assert_eq!(tracker.protected_enemies(Side::FIRST, false), [(1, 6_011), (2, 6_011)]);
    assert_eq!(tracker.protected_enemies(Side::FIRST, true), [(1, 9_001)]);
    assert_eq!(tracker.protected_enemies(Side::SECOND, false), [(0, 6_011)]);
}

/// A mission's player who came back is taken as protected by the bots of the other side, whose sides have no points.
#[test]
fn a_player_of_a_mission_who_came_back_is_protected_from_the_mission_s_bots() {
    let kin = Kinematics::default();
    let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND, Side::SECOND], &[false; 3], vec![(Team::First, Vec3::ZERO); 3]);
    for place in 0..3 {
        tracker.entered(place, true);
        tracker.fixed(place, fix(1_000, Vec3::new(10.0 * place as f32, 0.0, 10.0)), None, &kin, None);
    }
    tracker.protect_players(&[1], 3_000);
    assert_eq!(tracker.protected_enemies(Side::FIRST, false), [(1, 3_011)]);
}

/// [Gap 13] A world's respawn rule names the waiting places and their respawn times: the tracker keeps the last
/// world's, a place the next world does not list waits for none, and a world without the rule leaves them. The
/// commander's signals count a dead place as back: a teammate at the world's time; an enemy by the kill feed's death
/// and the mode's plain delay, or at the world's time with the cheat.
#[test]
fn the_respawn_times_are_the_last_worlds_and_a_place_due_counts_as_back() {
    let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND, Side::SECOND], &[true, false, false], vec![(Team::First, Vec3::ZERO); 3]);
    assert_eq!(tracker.respawn_at(1), None);
    tracker.facts(WorldFacts { time: 1_000, respawns: Some(vec![(1, 9_000), (2, 12_000)]), ..WorldFacts::default() });
    assert_eq!((tracker.respawn_at(1), tracker.respawn_at(2), tracker.respawn_at(0)), (Some(9_000), Some(12_000), None));
    tracker.facts(WorldFacts { time: 3_000, ..WorldFacts::default() });
    assert_eq!(tracker.respawn_at(2), Some(12_000), "no rule in the world: kept");
    tracker.facts(WorldFacts { time: 5_000, respawns: Some(vec![(2, 12_000)]), ..WorldFacts::default() });
    assert_eq!((tracker.respawn_at(1), tracker.respawn_at(2)), (None, Some(12_000)));
    // Two dead enemies of team 0's (never seen alive): at 13 s the one due at 12 s is back, the other waits for none.
    for place in 0..3 {
        tracker.entered(place, true);
    }
    let clock = Clock::running(13_000, 600.0, 900.0);
    let view = tracker.view(&clock, &Kinematics::default(), None);
    let none = super::super::signals::MatchSignals::read(&view, Scope::FIRST, 1e6, |_| false);
    assert_eq!((none.alive_theirs, none.enemies_dead), (0, 1.0));
    // With the cheat (`cheats.enemy_respawn_exact`) the enemies' world times: the one due is back.
    let exact = super::super::signals::MatchSignals::read(&view, Scope::FIRST, 1e6, |p| tracker.back(&view, Scope::FIRST, p, true));
    assert_eq!((exact.alive_theirs, exact.enemies_dead), (1, 0.5));
    // Without it an enemy is back only by his kill-feed death and the plain delay: none known here.
    tracker.set_plain_respawn_ms(8_000);
    let fair = super::super::signals::MatchSignals::read(&view, Scope::FIRST, 1e6, |p| tracker.back(&view, Scope::FIRST, p, false));
    assert_eq!(fair.alive_theirs, 0);
    // To their own team they are teammates: the world's time, cheat or not.
    let mates = super::super::signals::MatchSignals::read(&view, Scope::SECOND, 1e6, |p| tracker.back(&view, Scope::SECOND, p, false));
    assert_eq!(mates.alive_ours, 1);
    // An enemy's death in the kill feed 8 s ago (the plain delay) is back; 7 s ago is not.
    let mut fed = view.clone();
    fed.deaths = vec![Death { place: 1, at: Vec3::ZERO, time: 5_000 }, Death { place: 2, at: Vec3::ZERO, time: 6_000 }];
    let fed_back: Vec<bool> = fed.places.iter().map(|p| tracker.back(&fed, Scope::FIRST, p, false)).collect();
    assert_eq!(fed_back, [false, true, false]);
}

/// [Gap 9] A victim's one death at an enemy's hand, that enemy's one kill since the last world: the death is dated at his last kill
/// time; two deaths, a kill time outside the interval or a world without the table, at the world's time.
#[test]
fn a_death_is_dated_at_its_one_killers_kill_time() {
    use super::super::tests::kill_feed::table_of;
    let kin = Kinematics::default();
    let run = |by: Option<&[Place]>, kill_times: Vec<u32>| {
        let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND, Side::FIRST], &[false; 3], vec![(Team::First, Vec3::ZERO); 3]);
        for place in 0..3 {
            tracker.entered(place, true);
            tracker.fixed(place, fix(1_000, Vec3::new(10.0 * place as f32, 0.0, 10.0)), None, &kin, None);
        }
        tracker.facts(WorldFacts { time: 1_000, stats: vec![(0, 0, 0); 3], ..WorldFacts::default() });
        let deaths = by.map_or(1, |by| by.len() as u32);
        let kills = by.map(|by| table_of(3, &by.iter().map(|&by| (1, Some(by))).collect::<Vec<_>>()));
        let stats = vec![(0, 0, 0), (0, deaths, 0), (0, 0, 0)];
        let deaths = tracker.facts(WorldFacts { time: 2_000, stats, kills, kill_times, ..WorldFacts::default() }).deaths;
        deaths.iter().map(|death| (death.place, death.time)).collect::<Vec<_>>()
    };
    assert_eq!(run(Some(&[0]), vec![1_350, 0, 0]), [(1, 1_350)]);
    assert_eq!(run(Some(&[0]), vec![900, 0, 0]), [(1, 2_000)], "an older kill");
    assert_eq!(run(Some(&[0]), vec![]), [(1, 2_000)], "no kill times");
    assert_eq!(run(Some(&[0, 2]), vec![1_350, 0, 1_400]), [(1, 2_000)], "two deaths");
    assert_eq!(run(None, vec![1_350, 0, 0]), [(1, 2_000)], "no table");
}

#[test]
fn a_death_in_the_statistics_is_an_event_and_the_user_near_a_battery_carries_it() {
    let kin = Kinematics::default();
    let mut tracker = Tracker::new(
        Mode::Teams(TeamMode::Batteries),
        &[Side::FIRST, Side::SECOND],
        &[false, false],
        vec![(Team::First, Vec3::ZERO), (Team::Second, Vec3::new(50.0, 0.0, 0.0))],
    );
    for place in 0..2 {
        tracker.entered(place, true);
    }
    tracker.fixed(0, fix(1_000, Vec3::new(10.0, 0.0, 10.0)), None, &kin, None);
    tracker.fixed(1, fix(1_000, Vec3::new(30.0, 0.0, 30.0)), None, &kin, None);
    let battery = Vec3::new(30.5, 0.0, 30.0);
    tracker.facts(WorldFacts {
        time: 1_000,
        batteries: vec![BatteryState::Free(battery)],
        stats: vec![(0, 0, 0), (0, 0, 0)],
        ..WorldFacts::default()
    });
    tracker.input(1, 1_100, key::USE, (0.0, 0.0), 0.0, &kin, None);
    tracker.facts(WorldFacts {
        time: 2_000,
        batteries: vec![BatteryState::Carried(None)],
        stats: vec![(1, 0, 1), (0, 1, 0)],
        ..WorldFacts::default()
    });
    let view = tracker.view(
        &Clock::running(2_000, 100.0, 900.0),
        &kin,
        None,
    );
    assert_eq!(
        view.batteries[0],
        BatteryState::Carried(None),
        "the carrier died"
    );
    assert_eq!(view.deaths.len(), 1);
    assert_eq!(view.deaths[0].place, 1);
    assert_eq!(view.place(0).unwrap().kills, 1);
}

/// The client's world shows a dead body without feet, and its fixes
/// come before its statistics (`game::driven`): the death is still in
/// the kill feed, at the spot the body was last reckoned alive. One
/// spot a life; a body never placed gives none.
#[test]
fn a_death_the_world_shows_without_feet_is_in_the_feed_where_the_body_fell() {
    let kin = Kinematics::default();
    let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::FIRST, Side::SECOND], &[true, true, false], vec![]);
    for place in 0..3 {
        tracker.entered(place, true);
    }
    let dead = |time: u32| Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
        alive: false,
        feet: None,
        ..fix(time, Vec3::ZERO)
    };
    let fell = Vec3::new(12.0, 0.0, 7.0);
    tracker.fixed(0, fix(1_000, fell), None, &kin, None);
    tracker.fixed(1, fix(1_000, Vec3::new(20.0, 0.0, 7.0)), None, &kin, None);
    let stats = |deaths: [u32; 3]| deaths.map(|d| (0, d, 0)).to_vec();
    tracker.facts(WorldFacts {
        time: 1_000,
        stats: stats([0, 0, 0]),
        ..WorldFacts::default()
    });
    // Place 0 dies; place 2 (never placed) too.
    tracker.fixed(0, dead(2_000), None, &kin, None);
    tracker.fixed(2, dead(2_000), None, &kin, None);
    let new = tracker.facts(WorldFacts {
        time: 2_000,
        stats: stats([1, 0, 1]),
        ..WorldFacts::default()
    })
    .deaths;
    let death = Death {
        place: 0,
        at: fell,
        time: 2_000,
    };
    assert_eq!(new, vec![death]);
    let clock = Clock::running(2_000, 100.0, 900.0);
    let view = tracker.view(&clock, &kin, None);
    assert_eq!(view.deaths, vec![death]);
    assert!(!view.place(0).unwrap().alive);
    // A new round tells no more of it.
    tracker.round_began();
    assert_eq!(tracker.view(&clock, &kin, None).deaths, []);
    // A second death in a life no world showed: no spot (the last one
    // is the life before's).
    tracker.fixed(0, dead(3_000), None, &kin, None);
    let new = tracker.facts(WorldFacts {
        time: 3_000,
        stats: stats([2, 0, 1]),
        ..WorldFacts::default()
    })
    .deaths;
    assert!(new.is_empty());
    // A life a world showed, then its death: its own spot.
    let there = Vec3::new(30.0, 0.0, 2.0);
    let respawned = Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
        inserted: 3_500,
        ..fix(4_000, there)
    };
    tracker.fixed(0, respawned, None, &kin, None);
    tracker.fixed(0, dead(5_000), None, &kin, None);
    let new = tracker.facts(WorldFacts {
        time: 5_000,
        stats: stats([3, 0, 1]),
        ..WorldFacts::default()
    })
    .deaths;
    assert_eq!(new.len(), 1);
    assert_eq!(new[0].at, there);
    // Statistics ahead of the body (the world still has it alive):
    // the death is where it stands, and the dead world after it adds
    // none.
    tracker.fixed(1, fix(6_000, Vec3::new(21.0, 0.0, 7.0)), None, &kin, None);
    let new = tracker.facts(WorldFacts {
        time: 6_000,
        stats: stats([3, 1, 1]),
        ..WorldFacts::default()
    })
    .deaths;
    assert_eq!(new.len(), 1);
    assert_eq!(new[0].at, Vec3::new(21.0, 0.0, 7.0));
    tracker.fixed(1, dead(7_000), None, &kin, None);
    let new = tracker.facts(WorldFacts {
        time: 7_000,
        stats: stats([3, 1, 1]),
        ..WorldFacts::default()
    })
    .deaths;
    assert!(new.is_empty());
}

/// A place lent to one man after another: the record goes on counting, and the bots' view of each man has only what was counted
/// since he came. A world from a checkpoint that holds less than he found starts him at what it holds.
#[test]
fn a_new_man_of_a_place_has_none_of_the_earlier_mans_counts() {
    let kin = Kinematics::default();
    let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
    tracker.entered(1, true);
    let world = |tracker: &mut Tracker, time: u32, stats: (u32, u32, u32)| {
        tracker.facts(WorldFacts { time, stats: vec![(0, 0, 0), stats], ..WorldFacts::default() });
        let clock = Clock::running(time, 100.0, 900.0);
        let view = tracker.view(&clock, &kin, None);
        let him = view.place(1).unwrap();
        (him.kills, him.deaths, him.streak)
    };
    assert_eq!(world(&mut tracker, 1_000, (3, 1, 2)), (3, 1, 2));
    tracker.belongs_to(1, Side::SECOND.into());
    assert_eq!(world(&mut tracker, 2_000, (3, 1, 2)), (0, 0, 0));
    assert_eq!(world(&mut tracker, 3_000, (4, 2, 3)), (1, 1, 1));
    // A checkpoint's world.
    assert_eq!(world(&mut tracker, 4_000, (2, 0, 2)), (0, 0, 0));
    assert_eq!(world(&mut tracker, 5_000, (3, 0, 3)), (1, 0, 1));
}

/// A body that died and came back between two worlds: the world that counts the death has it alive in its next life. The death is
/// the old life's, where that was last reckoned before the new one began, and the place lives. The new life's own death is
/// booked too, at its own place.
#[test]
fn a_death_and_a_respawn_between_two_worlds_are_the_old_lifes_death_and_a_living_place() {
    let kin = Kinematics::default();
    let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
    tracker.entered(1, true);
    let world = |tracker: &mut Tracker, fix: Fix, deaths: u32| {
        let time = fix.time;
        tracker.fixed(1, fix, None, &kin, None);
        let new = tracker.facts(WorldFacts { time, stats: vec![(0, 0, 0), (0, deaths, 0)], ..WorldFacts::default() }).deaths;
        let clock = Clock::running(time, 100.0, 900.0);
        (new, tracker.view(&clock, &kin, None).place(1).unwrap().alive)
    };
    let dead = |time: u32| Fix { alive: false, feet: None, ..fix(time, Vec3::ZERO) };
    let life = |time: u32, inserted: u32, x: f32| Fix { inserted, ..fix(time, Vec3::new(x, 0.0, 0.0)) };
    assert_eq!(world(&mut tracker, life(1_000, 10, 12.0), 0), (vec![], true));
    // He walks on, and his inputs go on past the new life's start (he is not told of his death at once).
    for time in (1_050..=2_400).step_by(50) {
        tracker.input(1, time, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
    }
    let fell = tracker.body(1).unwrap().reckoned_at(2_200).unwrap();
    assert!(fell.distance_xz(Vec3::new(12.0, 0.0, 0.0)) > 2.0, "he walked: {fell:?}");
    let (new, alive) = world(&mut tracker, life(2_500, 2_200, 50.0), 1);
    assert_eq!(new, [Death { place: 1, at: fell, time: 2_500 }]);
    assert!(alive, "his new life goes on");
    // It ends in a world's sight, as most do.
    let (new, alive) = world(&mut tracker, dead(3_000), 2);
    assert_eq!((new.len(), alive), (1, false));
    assert!(new[0].at.distance_xz(Vec3::new(50.0, 0.0, 0.0)) < 2.0, "{:?}", new[0].at);
    // The next life begins and ends unseen: no spot of its own, and the one after it lives.
    assert_eq!(world(&mut tracker, life(9_000, 8_800, 70.0), 3), (vec![], true));
    // A new life with no death counted (a round's start) is none.
    assert_eq!(world(&mut tracker, life(10_000, 9_900, 80.0), 3), (vec![], true));
}

/// The audit's match 0x4da3b51d at 206 s, two bots of team 1 at
/// their container (57, 44): one at it, pressing use at its use box;
/// one a metre beside it, crouched, pressing use at a battery lying
/// there, which a world later is carried.
struct AtTheContainer {
    kin: Kinematics,
    tracker: Tracker,
}

const CONTAINER: Vec3 = Vec3::new(57.0, 0.0, 44.0);
/// At the container, facing it (-z).
const AT_IT: Vec3 = Vec3::new(57.0, 0.0, 45.2);
/// Beside it, facing the battery (+z) a metre on.
const BESIDE: Vec3 = Vec3::new(58.5, 0.0, 45.0);
const BATTERY: Vec3 = Vec3::new(58.5, 0.0, 46.0);

impl AtTheContainer {
    /// Places 0 and 1 the two bots, 2 an enemy far off.
    fn new() -> Self {
        let kin = Kinematics::default();
        let mut tracker = Tracker::new(
            Mode::Teams(TeamMode::Batteries),
            &[Side::SECOND, Side::SECOND, Side::FIRST],
            &[true, true, true],
            vec![(Team::First, Vec3::new(12.0, 0.0, 30.0)), (Team::Second, CONTAINER)],
        );
        for place in 0..3 {
            tracker.entered(place, true);
        }
        let mut at = Self { kin, tracker };
        at.stand(
            0,
            1_000,
            AT_IT,
            std::f32::consts::PI,
            (1.0 - 1.6f32).atan2(1.2),
        );
        at.stand(1, 1_000, BESIDE, 0.0, (0.12 - 0.95f32).atan2(1.0));
        at.stand(2, 1_000, Vec3::new(12.0, 0.0, 30.0), 0.0, 0.0);
        at.world(1_000, vec![BatteryState::Free(BATTERY)]);
        at
    }

    fn stand(&mut self, place: Place, time: u32, feet: Vec3, yaw: f32, pitch: f32) {
        let fix = Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
            yaw,
            pitch,
            ..fix(time, feet)
        };
        self.tracker.fixed(place, fix, None, &self.kin, None);
    }

    fn press(&mut self, place: Place, time: u32, keys: u32) {
        let kin = &self.kin;
        self.tracker
            .input(place, time, keys | key::USE, (0.0, 0.0), 0.0, kin, None);
        self.tracker
            .input(place, time + 50, keys, (0.0, 0.0), 0.0, kin, None);
    }

    fn world(&mut self, time: u32, batteries: Vec<BatteryState>) {
        self.tracker.facts(WorldFacts {
            time,
            batteries,
            ..WorldFacts::default()
        });
    }

    /// [Gap 2] A world that also names, by place, who carries a battery.
    fn world_holding(&mut self, time: u32, batteries: Vec<BatteryState>, holders: Vec<Option<Carried>>) {
        self.tracker.facts(WorldFacts { time, batteries, holders, ..WorldFacts::default() });
    }
}

/// [Gap 2] The world names who carries a battery: a belief it shows carrying nothing moves to the one it shows
/// carrying, at once (no put-ins to wait for); and a pick-up is never believed of one it shows carrying nothing.
#[test]
fn the_world_names_the_carrier_a_belief_follows_it() {
    let mut at = AtTheContainer::new();
    at.press(1, 1_100, key::CROUCH);
    at.press(0, 1_600, 0);
    at.world(2_000, vec![BatteryState::Carried(None)]);
    assert_eq!(at.tracker.carrier(0), Some(1), "the use that met it, the world silent on its carrier");
    at.tracker.take_notes();
    at.world_holding(3_000, vec![BatteryState::Carried(None)], vec![Some(Carried::Battery(0)), Some(Carried::Nothing)]);
    assert_eq!(at.tracker.carrier(0), Some(0));
    let notes = at.tracker.take_notes();
    assert!(
        notes.iter().any(|n| n
            == "player 1 no longer believed to carry battery 0 (the world shows him carrying none); now player 0"),
        "{notes:?}"
    );
    // The same pick-up with the world naming its carrier: never the one it shows carrying nothing.
    let mut at = AtTheContainer::new();
    at.press(1, 1_100, key::CROUCH);
    at.press(0, 1_600, 0);
    at.world_holding(2_000, vec![BatteryState::Carried(None)], vec![Some(Carried::Battery(0)), Some(Carried::Nothing)]);
    assert_eq!(at.tracker.carrier(0), Some(0));
    // A carried id that names no carried battery fails the world's check: the belief stands, with a note.
    at.tracker.take_notes();
    at.world_holding(3_000, vec![BatteryState::Carried(None)], vec![Some(Carried::Battery(5)), Some(Carried::Nothing)]);
    assert_eq!(at.tracker.carrier(0), Some(0));
    let notes = at.tracker.take_notes();
    assert!(notes.iter().any(|n| n.starts_with("the world's carried ids do not name")), "{notes:?}");
}

/// A believed carrier who died and came back between two worlds has the battery no more, though he lives.
#[test]
fn a_carrier_who_came_back_between_two_worlds_carries_it_no_more() {
    let mut at = AtTheContainer::new();
    at.press(1, 1_100, key::CROUCH);
    at.world(2_000, vec![BatteryState::Carried(None)]);
    assert_eq!(at.tracker.carrier(0), Some(1));
    let back = Fix { inserted: 2_600, ..fix(3_000, Vec3::new(80.0, 0.0, 80.0)) };
    at.tracker.fixed(1, back, None, &at.kin, None);
    at.world(3_000, vec![BatteryState::Carried(None)]);
    assert_eq!(at.tracker.carrier(0), None);
}

/// [Gap 2] The world's carried id is the battery's number: two batteries picked up at once are each its holder's, as
/// the world names them, whatever the presses made of it.
#[test]
fn each_carrier_holds_the_battery_its_carried_id_names() {
    let mut at = AtTheContainer::new();
    at.world(1_000, vec![BatteryState::Free(BATTERY), BatteryState::Free(BATTERY)]);
    at.press(1, 1_100, key::CROUCH);
    at.press(0, 1_600, 0);
    at.world_holding(
        2_000,
        vec![BatteryState::Carried(None), BatteryState::Carried(None)],
        vec![Some(Carried::Battery(1)), Some(Carried::Battery(0))],
    );
    assert_eq!((at.tracker.carrier(0), at.tracker.carrier(1)), (Some(1), Some(0)));
}

/// The bot beside the battery whose use's ray passed through it takes
/// it, not the one at the container who pressed later (the old rule:
/// the latest use within 4 m).
#[test]
fn of_two_bots_at_their_container_the_one_whose_use_met_the_battery_carries_it() {
    let mut at = AtTheContainer::new();
    at.press(1, 1_100, key::CROUCH);
    at.press(0, 1_600, 0);
    at.world(2_000, vec![BatteryState::Carried(None)]);
    assert_eq!(at.tracker.carrier(0), Some(1));
    let notes = at.tracker.take_notes();
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("battery 0 picked up by 1: its use's ray")),
        "{notes:?}"
    );
    let view = at.tracker.view(
        &Clock::running(2_000, 100.0, 900.0),
        &at.kin,
        None,
    );
    assert_eq!(view.place(1).unwrap().carried, Carried::Battery(0));
    assert_eq!(view.place(0).unwrap().carried, Carried::Nothing);
}

/// A player carries one battery: the bot at the container already
/// carrying one is not the taker of a second one beside it, however
/// its use went.
#[test]
fn a_player_believed_to_carry_a_battery_takes_no_second_one() {
    let mut at = AtTheContainer::new();
    // Place 0 brought battery 1 and puts it in: its uses at the
    // container are as near the lying battery as its teammate's.
    at.world(
        1_200,
        vec![BatteryState::Free(BATTERY), BatteryState::Free(AT_IT)],
    );
    at.press(0, 1_300, 0);
    at.world(
        1_400,
        vec![BatteryState::Free(BATTERY), BatteryState::Carried(None)],
    );
    assert_eq!(at.tracker.carrier(1), Some(0));
    // Place 1 presses facing away: its ray misses the battery by more
    // than place 0's, which turned to it.
    at.stand(1, 1_500, BESIDE, std::f32::consts::PI, 0.3);
    at.press(1, 1_600, key::CROUCH);
    let to = BATTERY - AT_IT;
    at.stand(
        0,
        1_650,
        AT_IT,
        (-to.x).atan2(to.z),
        (0.12 - 1.6f32).atan2(to.length()),
    );
    at.press(0, 1_700, 0);
    at.world(
        2_000,
        vec![BatteryState::Carried(None), BatteryState::Carried(None)],
    );
    assert_eq!(at.tracker.carrier(0), Some(1));
    assert_eq!(at.tracker.carrier(1), Some(0));
}

/// Two batteries picked up in one world side by side (0x1b8ee975,
/// 607 s): the one who put his in is no candidate for the other's
/// carry when the other's put-ins fail (the game gives a battery only
/// to a player carrying nothing), so the belief stays with its taker.
#[test]
fn one_who_picked_up_another_battery_is_not_believed_to_carry_this_one() {
    let mut at = AtTheContainer::new();
    at.world(
        1_200,
        vec![BatteryState::Free(BATTERY), BatteryState::Free(AT_IT)],
    );
    at.press(1, 1_300, key::CROUCH);
    at.press(0, 1_300, 0);
    at.world(
        1_400,
        vec![BatteryState::Carried(None), BatteryState::Carried(None)],
    );
    assert_eq!(at.tracker.carrier(0), Some(1));
    assert_eq!(at.tracker.carrier(1), Some(0));
    // Place 0 puts battery 1 in; place 1's uses there put nothing in.
    at.world(
        2_000,
        vec![BatteryState::Carried(None), BatteryState::Home(1)],
    );
    at.tracker.take_notes();
    for time in [2_400, 3_600, 4_800] {
        at.press(1, time, key::CROUCH);
        at.world(
            time + 1_000,
            vec![BatteryState::Carried(None), BatteryState::Home(1)],
        );
    }
    at.world(
        8_000,
        vec![BatteryState::Carried(None), BatteryState::Home(1)],
    );
    assert_eq!(at.tracker.carrier(0), Some(1));
    let notes = at.tracker.take_notes();
    assert!(
        notes
            .iter()
            .any(|n| n.ends_with("now still player 1, no one else whose use met it")),
        "{notes:?}"
    );
}

/// The belief went to the wrong teammate: place 1's use met the battery
/// a while before the world showed it lying (stale), place 0's later
/// one too, from nearer. Place 0's uses at its own container put
/// nothing in, judged after the put and the world's lag, so place 1 has
/// it; and a believed carrier who died while the battery stayed carried
/// did not carry it.
#[test]
fn a_belief_moves_on_when_put_ins_fail_or_its_carrier_dies_with_it_still_carried() {
    let mut at = AtTheContainer::new();
    at.press(1, 1_050, key::CROUCH);
    at.world(2_100, vec![BatteryState::Free(BATTERY)]);
    // Place 0 turns to the battery, standing at the container.
    at.stand(
        0,
        2_150,
        AT_IT,
        (-1.5f32).atan2(0.8),
        (0.12 - 1.6f32).atan2(1.7),
    );
    at.press(0, 2_200, 0);
    at.world(2_500, vec![BatteryState::Carried(None)]);
    assert_eq!(at.tracker.carrier(0), Some(0), "the fresher, nearer use");
    at.tracker.take_notes();
    for (i, time) in [2_700, 3_900, 5_100].into_iter().enumerate() {
        at.press(0, time, 0);
        at.world(time + 1_000, vec![BatteryState::Carried(None)]);
        assert_eq!(at.tracker.carrier(0), Some(0), "use {i} not yet judged");
    }
    // 2 s after the third use: the put (0.6 s) may still show.
    at.world(7_100, vec![BatteryState::Carried(None)]);
    assert_eq!(
        at.tracker.carrier(0),
        Some(0),
        "the third use not judged yet"
    );
    at.world(8_200, vec![BatteryState::Carried(None)]);
    assert_eq!(at.tracker.carrier(0), Some(1));
    let notes = at.tracker.take_notes();
    assert!(
        notes.iter().any(|n| n
            == "player 0 no longer believed to carry battery 0 (3 uses at his container put nothing in); now player 1"),
        "{notes:?}"
    );
    // Place 1 dies; the battery stays carried: place 0 has it after
    // all (the only other one near, ruled out before, is not taken
    // again), so the belief is nobody.
    let mut dead = fix(9_000, BESIDE);
    dead.alive = false;
    dead.feet = None;
    at.tracker.fixed(1, dead, None, &at.kin, None);
    at.world(9_000, vec![BatteryState::Carried(None)]);
    assert_eq!(at.tracker.carrier(0), None);
    at.world(12_000, vec![BatteryState::Carried(None)]);
    assert_eq!(at.tracker.carrier(0), None);
}

/// Cologne 2026-10-24: failed put-ins move the belief only to one whose
/// own use met the battery; a teammate who was only near it is not
/// believed the carrier (bot 4, 8 m off, had pressed nothing).
#[test]
fn failed_put_ins_move_no_belief_to_a_teammate_who_pressed_nothing() {
    let mut at = AtTheContainer::new();
    at.press(0, 1_600, 0);
    at.world(2_000, vec![BatteryState::Carried(None)]);
    assert_eq!(at.tracker.carrier(0), Some(0), "the only use near it");
    at.tracker.take_notes();
    for time in [2_400, 3_600, 4_800] {
        at.press(0, time, 0);
        at.world(time + 1_000, vec![BatteryState::Carried(None)]);
    }
    at.world(8_000, vec![BatteryState::Carried(None)]);
    assert_eq!(at.tracker.carrier(0), Some(0));
    let notes = at.tracker.take_notes();
    assert!(
        notes
            .iter()
            .any(|n| n.ends_with("now still player 0, no one else whose use met it")),
        "{notes:?}"
    );
}

/// The bench's ping jitter is a bounded random walk: within its bound
/// either way (a spike of 150 ms is the live 90th percentile), a step of
/// at most the live 99th percentile of the lateness's change a tick, the
/// same for a place and a seed however it is asked, different from place
/// to place and seed to seed, and none when it is 0.
#[test]
fn the_bench_jitter_is_a_seeded_bounded_walk_with_small_steps() {
    let tracker = |seed| {
        let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, true], vec![]);
        tracker.seen_jitter = (150, seed);
        tracker
    };
    let walk = |tracker: &Tracker, place| -> Vec<i32> {
        (0..2_000).map(|k| tracker.jitter(place, 1_000 + k * 50)).collect()
    };
    let mut off = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, true], vec![]);
    assert_eq!(off.jitter(0, 1_000), 0);
    off.seen_jitter = (0, 7);
    assert_eq!(off.jitter(0, 2_000), 0);
    let one = tracker(7);
    let draws = walk(&one, 0);
    assert!(draws.iter().all(|d| d.abs() <= 150));
    assert!(draws.windows(2).all(|w| (w[1] - w[0]).abs() <= JITTER_STEP_MS));
    // It wanders: both sides of the bound are reached in 100 s.
    assert!(draws.iter().any(|&d| d > 100) && draws.iter().any(|&d| d < -100));
    // The same tick asked again, or within it, gives the same.
    assert_eq!(one.jitter(0, 1_000 + 1_999 * 50), draws[1_999]);
    assert_eq!(one.jitter(0, 1_000 + 1_999 * 50 + 49), draws[1_999]);
    assert_eq!(walk(&tracker(7), 0), draws);
    assert_ne!(walk(&one, 1), draws);
    assert_ne!(walk(&tracker(8), 0), draws);
}

/// A player's lateness is the running mean of his accepted inputs'; a
/// bot has none.
#[test]
fn a_players_lateness_is_the_running_mean_of_his_inputs() {
    let kin = Kinematics::default();
    let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
    tracker.entered(1, true);
    tracker.fixed(1, fix(1_000, Vec3::ZERO), None, &kin, None);
    let clock = Clock::running(1_100, 600.0, 900.0);
    assert_eq!(tracker.view(&clock, &kin, None).place(1).unwrap().late_ms, 0);
    for _ in 0..200 {
        tracker.lateness(1, 100);
    }
    let late = |tracker: &Tracker| tracker.view(&clock, &kin, None).place(1).unwrap().late_ms;
    assert_eq!(late(&tracker), 100);
    // A spike moves the mean by a sixteenth of it; a run of them, all.
    tracker.lateness(1, 420);
    assert_eq!(late(&tracker), 120);
    for _ in 0..200 {
        tracker.lateness(1, 20);
    }
    assert_eq!(late(&tracker), 20);
    assert_eq!(tracker.view(&clock, &kin, None).place(0).unwrap().late_ms, 0);
}

#[test]
fn human_projection_reuses_cache_within_a_tick_and_invalidates_on_change() {
    let kin = Kinematics::default();
    let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
    tracker.entered(1, true);
    tracker.fixed(1, fix(1_000, Vec3::new(0.0, 0.0, 0.0)), Some(1.0), &kin, None);
    tracker.input(1, 1_050, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
    let mk_clock = |ms| Clock::running(ms, 600.0, 900.0);
    // Repeated polls within the same 50 ms tick (1_200..=1_245) evaluate BodyTrack::at only once.
    let first = tracker.view(&mk_clock(1_200), &kin, None).place(1).unwrap().feet;
    assert_eq!(tracker.human_at_calls(), 1);
    for offset in (5..50).step_by(5) {
        let feet = tracker.view(&mk_clock(1_200 + offset), &kin, None).place(1).unwrap().feet;
        assert_eq!(feet, first);
    }
    assert_eq!(tracker.human_at_calls(), 1);
    // Advancing into the next 50 ms tick recomputes.
    let next = tracker.view(&mk_clock(1_250), &kin, None).place(1).unwrap().feet;
    assert_eq!(tracker.human_at_calls(), 2);
    assert!(next.z > first.z, "{next:?} vs {first:?}");
    // Mutating body gates invalidates the cached projection immediately.
    tracker.set_low_stamina(1, true);
    let _ = tracker.view(&mk_clock(1_250), &kin, None);
    assert_eq!(tracker.human_at_calls(), 3);
}

#[test]
fn reconnecting_human_clears_stale_alive_body() {
    let kin = Kinematics::default();
    let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
    tracker.entered(1, true);
    tracker.fixed(1, fix(1_000, Vec3::new(10.0, 0.0, 20.0)), Some(1.0), &kin, None);
    tracker.input(1, 1_050, key::FORWARD | key::FIRE, (0.0, 0.0), 0.0, &kin, None);
    let clock = Clock::running(1_100, 600.0, 900.0);
    assert!(tracker.view(&clock, &kin, None).place(1).unwrap().alive);
    // Disconnect then reconnect before the next world: no ghost alive body or stuck keys.
    tracker.entered(1, false);
    tracker.entered(1, true);
    let view = tracker.view(&clock, &kin, None);
    let human = view.place(1).unwrap();
    assert!(human.present);
    assert!(!human.alive);
    assert_eq!(human.keys, 0);
    assert!(tracker.body(1).unwrap().estimate().is_none());
}

#[test]
fn human_low_stamina_gates_sprint_projection() {
    let kin = Kinematics::default();
    let run = |low_stamina: bool| {
        let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
        tracker.entered(1, true);
        tracker.set_low_stamina(1, low_stamina);
        tracker.fixed(1, fix(1_000, Vec3::ZERO), Some(1.0), &kin, None);
        tracker.input(1, 1_050, key::FORWARD | key::SPRINT, (0.0, 0.0), 0.0, &kin, None);
        let clock = Clock::running(2_550, 600.0, 900.0);
        tracker.view(&clock, &kin, None).place(1).unwrap().feet.z
    };
    let sprinting_z = run(false);
    let walking_z = run(true);
    assert!(
        sprinting_z > walking_z + 1.0,
        "low stamina should prevent sprint projection: sprinting={sprinting_z}, walking={walking_z}"
    );
}

#[test]
fn hand_cooked_smoke_creates_cloud_at_fuse_expiry_and_ignores_late_release() {
    use super::super::live_grenades::Pockets;
    let kin = Kinematics::default();
    let pockets = Pockets::new([Some((Pocketed::Smoke, 2)), None, None, None, None, None]);
    let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
    tracker.entered(1, true);
    tracker.fixed(1, fix(500, Vec3::new(8.0, 0.0, 4.0)), Some(1.0), &kin, None);
    tracker.set_throws(vec![Throws::Unknown, Throws::Human(pockets.into())]);
    let fuse_ms = SmokeGrenade::of_game_data().cloud.fuse_ms;

    // First smoke: held past fuse expiry without releasing.
    tracker.input(1, 1_000, key::GRENADE, (0.0, 0.0), 0.0, &kin, None);
    tracker.launch_grenades(1_000 + fuse_ms - 50, None);
    assert!(tracker.clouds().is_empty(), "not expired yet");
    tracker.launch_grenades(1_000 + fuse_ms, None);
    assert_eq!(tracker.clouds().len(), 1);
    assert_eq!(tracker.clouds()[0].pours, MatchMs(1_000 + fuse_ms));
    assert!(tracker.clouds()[0].centre.distance_xz(Vec3::new(8.0, 0.0, 4.0)) < 0.1);
    assert_eq!(tracker.smoke_columns().map(|c| c.clouds), [0, 1]);
    // Late release after fuse expiry does not spawn a second cloud.
    tracker.input(1, 1_000 + fuse_ms + 200, 0, (0.0, 0.0), 0.0, &kin, None);
    tracker.launch_grenades(1_000 + fuse_ms + 800, None);
    assert_eq!(tracker.clouds().len(), 1);

    // Second smoke: released too late to launch before fuse expiry (`launch_at >= press + fuse_ms`).
    let t2 = 10_000;
    tracker.input(1, t2, key::GRENADE, (0.0, 0.0), 0.0, &kin, None);
    tracker.input(1, t2 + fuse_ms - 200, 0, (0.0, 0.0), 0.0, &kin, None);
    tracker.launch_grenades(t2 + fuse_ms, None);
    assert_eq!(tracker.clouds().len(), 2);
    assert_eq!(tracker.clouds()[1].pours, MatchMs(t2 + fuse_ms));
    assert_eq!(tracker.smoke_columns().map(|c| c.clouds), [0, 2]);
    assert_eq!(tracker.smoke_columns().map(|c| c.dropped), [0, 0]);
}

#[test]
fn cooked_airburst_frag_and_smoke_resolve_midair_position() {
    use super::super::live_grenades::Pockets;
    let (a, b) = (Vec3::new(-100.0, 0.0, -100.0), Vec3::new(100.0, 0.0, -100.0));
    let (c, d) = (Vec3::new(100.0, 0.0, 100.0), Vec3::new(-100.0, 0.0, 100.0));
    let world = Arc::new(World {
        map: mapdata::MapData::default(),
        grid: Arc::new(mapdata::WalkGrid::build(&[], [0.0, 0.0, 1.0, 1.0], 0.25, mapdata::Body::default())),
        sight: Arc::new(mapdata::RayTree::from_corners(vec![[a, b, c], [a, c, d]])),
    });
    let kin = Kinematics::default();
    let pockets = Pockets::new([
        Some((Pocketed::Frag, 1)),
        Some((Pocketed::Smoke, 1)),
        None,
        None,
        None,
        None,
    ]);
    let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
    tracker.entered(1, true);
    // Pitch slightly upward (+0.3) so a heavily cooked grenade explodes in mid-air before hitting the floor.
    let mut human_fix = fix(500, Vec3::ZERO);
    human_fix.pitch = 0.3;
    tracker.fixed(1, human_fix, Some(1.0), &kin, Some(&*world));
    tracker.set_throws(vec![Throws::Unknown, Throws::Human(pockets.into())]);

    // Cooked frag: press at 1_000, release at 4_200 -> launch at 4_700 with ~0.3 s fuse left -> mid-air burst.
    tracker.input(1, 1_000, key::QUICK[0], (0.0, 0.0), 0.0, &kin, Some(&*world));
    tracker.input(1, 4_200, 0, (0.0, 0.0), 0.0, &kin, Some(&*world));
    tracker.launch_grenades(4_700, Some(&*world));
    assert_eq!(tracker.throw_counts().launched, 1);
    assert_eq!(tracker.throw_counts().unplaced, 0);
    let Phase::Flying { launched, lands, rest } = tracker.live_grenades()[0].phase else {
        panic!("expected airburst frag in Flying phase, got {:?}", tracker.live_grenades());
    };
    assert_eq!(launched, 4_700);
    assert_eq!(lands, 5_000);
    assert!(rest.z > 3.0 && rest.y > 1.5, "expected mid-air detonation ahead of thrower: {rest:?}");

    // Cooked smoke: press at 10_000, release at 13_200 -> launch at 13_700 with ~0.3 s fuse left -> mid-air burst projected to floor.
    tracker.input(1, 10_000, key::QUICK[1], (0.0, 0.0), 0.0, &kin, Some(&*world));
    tracker.input(1, 13_200, 0, (0.0, 0.0), 0.0, &kin, Some(&*world));
    tracker.launch_grenades(13_700, Some(&*world));
    assert_eq!(tracker.clouds().len(), 1);
    assert!(tracker.clouds()[0].centre.z > 3.0 && tracker.clouds()[0].centre.y.abs() < 0.1, "{:?}", tracker.clouds()[0]);
    assert_eq!(tracker.smoke_columns().map(|c| c.clouds), [0, 1]);
    assert_eq!(tracker.smoke_columns().map(|c| c.dropped), [0, 0]);
}

#[test]
fn pin_pull_sound_emits_once_for_frag_and_smoke_quick_keys() {
    use super::super::live_grenades::Pockets;
    let kin = Kinematics::default();
    let pockets = Pockets::new([
        Some((Pocketed::Frag, 1)),
        Some((Pocketed::Smoke, 1)),
        None,
        None,
        None,
        None,
    ]);
    let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
    tracker.entered(1, true);
    tracker.fixed(1, fix(500, Vec3::new(5.0, 0.0, 5.0)), Some(1.0), &kin, None);
    tracker.set_throws(vec![Throws::Unknown, Throws::Human(pockets.into())]);

    let clock = Clock::running(1_100, 600.0, 900.0);
    tracker.input(1, 1_000, key::QUICK[0], (0.0, 0.0), 0.0, &kin, None);
    let v1 = tracker.view(&clock, &kin, None);
    let pins_after_frag: Vec<_> = v1.sounds.iter().filter(|s| s.kind == SoundKind::PinPull && s.from == 1).collect();
    assert_eq!(pins_after_frag.len(), 1);
    assert_eq!(pins_after_frag[0].time, 1_000);

    // Smoke pull emits PinPull cleanly too.
    tracker.input(1, 2_000, 0, (0.0, 0.0), 0.0, &kin, None);
    tracker.input(1, 3_000, key::QUICK[1], (0.0, 0.0), 0.0, &kin, None);
    let clock2 = Clock { clock: 3_100, ..clock };
    let v2 = tracker.view(&clock2, &kin, None);
    let pins_total: Vec<_> = v2.sounds.iter().filter(|s| s.kind == SoundKind::PinPull && s.from == 1).collect();
    assert_eq!(pins_total.len(), 2);
    assert_eq!(pins_total[1].time, 3_000);
}

#[test]
fn fix_carrying_updates_hands_and_strips_sprint_before_facts_and_entered_preserves_none_level() {
    let kin = Kinematics::default();
    let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
    tracker.entered(0, true);
    tracker.set_speed_candidates(0, vec![1.05]);
    tracker.set_none_speed_level(0, Some(0.986));

    // The world's place block names the battery BEFORE facts() has updated self.carries.
    let mut carrying_fix = fix(1_000, Vec3::new(5.0, 0.0, 5.0));
    carrying_fix.keys = key::FORWARD | key::SPRINT;
    carrying_fix.carried = Some(Carried::Battery(0));
    tracker.fixed(0, carrying_fix, Some(1.0), &kin, None);

    let body = tracker.body(0).expect("place 0 body");
    assert_eq!(body.estimate().expect("estimate").keys, key::FORWARD, "SPRINT stripped immediately on carrying world");
    if let Some(term) = survarium::v026g::bot_skills::carried_battery_term() {
        let expected = (0.986 + term).max(0.0);
        assert!((body.level() - expected).abs() < 1e-6, "got {}, expected {expected}", body.level());
    }

    // Disconnect/reconnect resets BodyTrack while preserving none_speed_level.
    tracker.entered(0, false);
    tracker.entered(0, true);
    let mut carrying_again = fix(2_000, Vec3::new(5.0, 0.0, 5.0));
    carrying_again.carried = Some(Carried::Battery(0));
    tracker.fixed(0, carrying_again, Some(1.0), &kin, None);
    if let Some(term) = survarium::v026g::bot_skills::carried_battery_term() {
        let expected = (0.986 + term).max(0.0);
        assert!((tracker.body(0).unwrap().level() - expected).abs() < 1e-6);
    }
}

/// [Timed clock] The clock a player reads off the rule's fields: its start, period, give and the batteries announced, with
/// the batteries the mode has from the map; none before the rule started. The marks follow: battery `placed + 1` at
/// `start + every × (placed + 1)`, none once all came.
#[test]
fn the_battery_clock_is_read_off_the_rule_with_the_maps_battery_count() {
    use survarium::v026g::match_msgs::snapshot::Timed;
    let timed = Timed { available: 2, match_start: 5_000, next_spawn: 0, spawn_time: 60_000, spawn_variation: 10_000, started: true };
    let clock = BatteryClock::of_rule(&timed, 10).expect("started");
    assert_eq!(clock, BatteryClock { start: 5_000, every_ms: 60_000, give_ms: 10_000, placed: 2, total: 10 });
    assert_eq!(clock.next_mark(), Some(185_000));
    assert_eq!(BatteryClock::of_rule(&Timed { available: 10, ..timed }, 10).and_then(BatteryClock::next_mark), None);
    assert_eq!(BatteryClock::of_rule(&Timed { started: false, ..timed }, 10), None);
}

/// [enemy pair reset] Two bodies 2 m apart walk at each other for 2 s in the reckoning. Enemies stop at the world's two radii
/// (`bullet_physics_world::tick` 0x75730..0x7586C puts a pair back that its tick brings under 0.76 m), so the view keeps them
/// where the game's worlds would show them; friends pass through each other.
#[test]
fn reckoned_enemies_stop_at_the_two_radii_and_friends_pass() {
    let walk = |teams: [u8; 2]| {
        let kin = Kinematics::default();
        let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &Side::of_bytes(&teams), &[false, false], vec![]);
        for place in 0..2 {
            tracker.entered(place, true);
        }
        let mut facing = fix(1_000, Vec3::new(0.0, 0.0, 0.0));
        assert!(tracker.fixed(0, facing.clone(), Some(1.0), &kin, None));
        facing.feet = Some(Vec3::new(0.0, 0.0, 2.0));
        facing.yaw = std::f32::consts::PI;
        assert!(tracker.fixed(1, facing, Some(1.0), &kin, None));
        let (mut now, mut closest) = (1_000, f32::MAX);
        for _ in 0..40 {
            now += 50;
            for place in 0..2 {
                tracker.input(place, now, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
            }
            let feet = |place| tracker.body(place).and_then(|body| body.estimate()).map(|e| e.feet).expect("reckoned");
            closest = closest.min(feet(0).distance_xz(feet(1)));
        }
        closest
    };
    let enemies = walk([0, 1]);
    // Never under the two radii; a tick's walk (up to 0.4 m of closing between the two) may stop them short of them.
    assert!((0.76..1.2).contains(&enemies), "enemies came {enemies} m apart");
    let friends = walk([0, 0]);
    assert!(friends < 0.4, "friends came {friends} m apart");
}

/// [enemy pair reset] An enemy's track from a world's tick on ([`BodyTrack::feet_track`] `since` the tick before it) answers
/// every tick a replay from that world asks as the whole trail does.
#[test]
fn an_enemys_track_from_the_world_on_answers_the_replay_as_the_whole_trail() {
    let kin = Kinematics::default();
    let mut tracker = Tracker::new(Mode::Teams(TeamMode::Batteries), &[Side::FIRST, Side::SECOND], &[false, false], vec![]);
    tracker.entered(1, true);
    assert!(tracker.fixed(1, fix(1_000, Vec3::new(0.0, 0.0, 0.0)), Some(1.0), &kin, None));
    for now in (1_050..=2_000).step_by(50) {
        // A tick missed now and then: the track has gaps a replay fills with the last before.
        if now % 350 != 0 {
            tracker.input(1, now, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
        }
    }
    let body = tracker.body(1).expect("placed");
    let whole = body.feet_track(0);
    assert!(whole.len() > 10, "{whole:?}");
    for world in (1_000..=2_000).step_by(25) {
        let mut all = body::EnemyFeet::of(vec![whole.clone()]);
        let mut from = body::EnemyFeet::of(vec![body.feet_track(world - survarium::v026g::match_msgs::TICK_MS)]);
        for tick in (world + 25..=2_100).step_by(25) {
            assert_eq!(all.at(tick), from.at(tick), "world {world} tick {tick}");
        }
    }
}

/// The standing a match starts with is its mode's: two teams level and both may respawn; none in a mission; every player alone, the rule's own
/// picture with nothing in it yet, a number a place.
#[test]
fn every_mode_starts_its_matchs_standing() {
    for mode in Mode::ALL {
        let tracker = Tracker::new(mode, &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
        let view = tracker.view(&Clock::running(0, 0.0, 0.0), &Kinematics::default(), None);
        let want = match mode {
            Mode::Teams(_) => Standing::Teams { points: [0, 0], can_respawn: [true, true] },
            Mode::Mission => Standing::Mission,
            Mode::Lone(LoneMode::FreeForAll) => Standing::Lone(LoneShown::Kills { to_win: 30 }),
            Mode::Lone(LoneMode::CatchTheBattery) => {
                Standing::Lone(LoneShown::Catch { to_win_ms: 180_000, artefact: None, held_ms: vec![0; 2] })
            }
            Mode::Lone(LoneMode::ArmsRace) => Standing::Lone(LoneShown::Race { to_battery: 30, ladder_kills: vec![0; 2] }),
        };
        assert_eq!(view.standing, want, "{mode:?}");
    }
}

/// A world's word on the score stands until another says otherwise, each of the two apart; a lone match's standing takes none.
#[test]
fn the_standing_keeps_each_worlds_last_word() {
    let mut standing = Standing::start(&Mode::Teams(TeamMode::TeamDeathmatch).into(), 2);
    standing.read(Some([3, 1]), None, None);
    standing.read(None, Some([false, true]), None);
    assert_eq!(standing, Standing::Teams { points: [3, 1], can_respawn: [false, true] });
    standing.read(None, None, None);
    assert_eq!(standing, Standing::Teams { points: [3, 1], can_respawn: [false, true] });
    let start = Standing::start(&Mode::Lone(LoneMode::FreeForAll).into(), 2);
    let mut lone = start.clone();
    lone.read(Some([3, 1]), Some([false, false]), None);
    assert_eq!(lone, start);
}

/// What the bots follow of a match of Artifact Hunt between two teams of one.
fn hunt_tracker() -> Tracker {
    let mut tracker = Tracker::new(Mode::Teams(TeamMode::ArtefactHunt), &[Side::FIRST, Side::SECOND], &[true, false], vec![]);
    tracker.set_hunt(HuntMap::for_test([Vec3::new(-30.0, 0.0, 0.0), Vec3::new(30.0, 0.0, 0.0)]));
    tracker
}

/// A round of Artifact Hunt that is played.
fn hunt_played(of: HuntArtefact) -> RoundShown<HuntArtefact> {
    RoundShown::Play { clock: RoundClock::Regular { next_wave: 20_000, every_ms: 20_000 }, of }
}

/// A body moves as the artefact's carrier from the world that says he has it, or, where a world does not say, while the maps name him; and
/// at its kit's own speed from the world that says he has not.
#[test]
fn the_artefacts_carrier_is_slowed_by_the_worlds_word_or_the_maps() {
    let mut tracker = hunt_tracker();
    for place in [0, 1] {
        tracker.entered(place, true);
        tracker.set_speed_candidates(place, vec![1.02]);
    }
    let kin = Kinematics::default();
    let level = |tracker: &mut Tracker, time: u32, place: Place, carried: Option<Carried>| {
        tracker.fixed(place, Fix { carried, keys: key::FORWARD | key::SPRINT, ..fix(time, Vec3::ZERO) }, Some(1.0), &kin, None);
        let body = tracker.body(place).expect("a body");
        assert_eq!(body.estimate().expect("reckoned").keys & key::SPRINT == 0, body.level() < 1.0, "no sprint with it");
        body.level()
    };
    let near = |level: f32, want: f32| assert!((level - want).abs() < 1e-5, "{level}, not {want}");
    near(level(&mut tracker, 1_000, 0, Some(Carried::Artefact)), 0.82);
    near(level(&mut tracker, 2_000, 0, Some(Carried::Nothing)), 1.02);
    let hunt = Some(hunt_played(HuntArtefact::OnMap(ArtefactOnMap::Carried { by: 1 })));
    tracker.facts(WorldFacts { time: 2_000, hunt, ..WorldFacts::default() });
    near(level(&mut tracker, 3_000, 1, None), 0.82);
    near(level(&mut tracker, 3_000, 0, None), 1.02);
    near(level(&mut tracker, 4_000, 1, Some(Carried::Nothing)), 1.02);
}

/// Artifact Hunt shows its artefact as Catch the Artifact does, where it lies or who has it, while a round is played; keeps the last picture
/// where a world gives none; and has the teams' bases before any world.
#[test]
fn the_hunts_artefact_is_read_as_catchs_is() {
    let mut tracker = hunt_tracker();
    let clock = Clock::running(3_000, 0.0, 0.0);
    let mut read = |time: u32, hunt: Option<RoundShown<HuntArtefact>>| {
        tracker.facts(WorldFacts { time, points: Some([2, 1]), hunt, ..WorldFacts::default() });
        let view = tracker.view(&clock, &Kinematics::default(), None);
        assert_eq!(view.standing.points(Side::FIRST), Some(TeamPoints { ours: 2, theirs: 1 }));
        assert_eq!(TEAMS.map(|team| view.put_by(team).map(PutRule::team)), TEAMS.map(Some));
        // The man the maps name is the one who has taken it up, and no other.
        for place in [0, 1] {
            let has_it = view.artefact_carrier() == Some(place);
            assert_eq!(view.places[place].carried, if has_it { Carried::Artefact } else { Carried::Nothing }, "{place} at {time}");
        }
        (view.artefact(), view.artefact_carrier())
    };
    let rule = HuntShown::rule_for_test();
    let played = |of| Some(hunt_played(of));
    let lying = ArtefactOnMap::Lying { at: Vec3::new(1.0, 0.0, 0.0), until: 9_000, take: TakeRule::Hunt(rule) };
    let carried = ArtefactOnMap::Carried { by: 1 };
    let restart = RestartShown { step: RestartStep::Fade, until: 9_000 };
    assert_eq!(read(500, None), (None, None), "no world said");
    assert_eq!(read(1_000, Some(RoundShown::NotBegun)), (None, None));
    assert_eq!(read(1_500, played(HuntArtefact::Awaited)), (None, None));
    assert_eq!(read(2_000, played(HuntArtefact::OnMap(lying))), (Some(lying), None));
    assert_eq!(read(2_500, played(HuntArtefact::OnMap(carried))), (Some(carried), Some(1)));
    assert_eq!(read(3_000, None), (Some(carried), Some(1)), "kept");
    assert_eq!(read(3_500, Some(RoundShown::Restart(restart))), (None, None));
    assert_eq!(read(4_000, Some(RoundShown::Over)), (None, None));
}

/// The time left is the clock on the screen: the match's, but sudden death's own from the countdown in which the sides open it.
#[test]
fn the_time_left_is_sudden_deaths_own_from_its_countdown_on() {
    let mut tracker = hunt_tracker();
    let clock = Clock::running(830_000, 70.0, 900.0);
    let countdown = |next| RoundShown::Restart(RestartShown { step: RestartStep::Countdown { next }, until: 832_000 });
    let sudden_death = RoundShown::Play { clock: RoundClock::SuddenDeath { until: 1_010_000 }, of: HuntArtefact::Awaited };
    for (round, left_s, out) in [
        (hunt_played(HuntArtefact::Awaited), 70.0, false),
        (countdown(NextRound::Regular), 70.0, false),
        (countdown(NextRound::SuddenDeath { left_ms: 180_000 }), 180.0, true),
        (sudden_death, 180.0, true),
    ] {
        tracker.facts(WorldFacts { time: 829_900, hunt: Some(round), ..WorldFacts::default() });
        let view = tracker.view(&clock, &Kinematics::default(), None);
        assert_eq!((view.time.left_s(), view.sudden_death()), (left_s, out), "{round:?}");
    }
}

/// A team reads its points against the other team's and its own right to respawn; a lone side has no one enemy and always
/// respawns; a party reads nothing of it, whatever the mode.
#[test]
fn a_side_reads_the_standing_as_its_own() {
    let standing = Standing::Teams { points: [3, 7], can_respawn: [false, true] };
    assert_eq!(standing.points(Side::FIRST), Some(TeamPoints { ours: 3, theirs: 7 }));
    assert_eq!(standing.points(Side::SECOND), Some(TeamPoints { ours: 7, theirs: 3 }));
    assert_eq!([Side::FIRST, Side::SECOND].map(|side| standing.points(side).map(TeamPoints::gap)), [Some(-4.0), Some(4.0)]);
    assert_eq!([Side::FIRST, Side::SECOND].map(|side| standing.may_respawn(side)), [false, true]);
    let lone = Standing::Lone(LoneShown::Kills { to_win: 30 });
    assert_eq!(lone.points(Side::Lone(4)), None);
    assert!(lone.may_respawn(Side::Lone(4)));
    for standing in [standing, lone] {
        assert_eq!((standing.points(Side::party(4)), standing.may_respawn(Side::party(4))), (None, false));
    }
}

#[test]
#[should_panic(expected = "place 2 came to the standing of a match of another shape")]
fn a_side_of_another_shape_stops_the_match() {
    Standing::start(&Mode::Teams(TeamMode::Batteries).into(), 4).points(Side::Lone(2));
}

/// What a lone rule shows reaches the view by the worlds' facts, and a world that says nothing of it leaves the last word. On Arms
/// Race's battery rung the battery, a place its own, is in the hands; Catch the Artifact's carrier has his gun.
#[test]
fn a_lone_rules_picture_reaches_the_view_with_the_battery_in_the_hands() {
    let sides = [Side::Lone(0), Side::Lone(1), Side::Lone(2)];
    let mut tracker = Tracker::new(Mode::Lone(LoneMode::ArmsRace), &sides, &[true, false, false], vec![]);
    let clock = Clock::running(3_000, 0.0, 0.0);
    let carrying = |view: &MatchView| [0, 1, 2].map(|place| view.places[place].carried.battery());
    let race = LoneShown::Race { to_battery: 30, ladder_kills: vec![0, 30, 29] };
    tracker.facts(WorldFacts { time: 1_000, lone: Some(race.clone()), ..WorldFacts::default() });
    tracker.facts(WorldFacts { time: 2_000, points: Some([1, 2]), ..WorldFacts::default() });
    let view = tracker.view(&clock, &Kinematics::default(), None);
    assert_eq!(view.standing, Standing::Lone(race));
    assert_eq!(carrying(&view), [None, Some(1), None]);
    let mut tracker = Tracker::new(Mode::Lone(LoneMode::CatchTheBattery), &sides, &[true, false, false], vec![]);
    let catch = LoneShown::catch_for_test(Some(ArtefactOnMap::Carried { by: 1 }), &[]);
    tracker.facts(WorldFacts { time: 3_000, lone: Some(catch), ..WorldFacts::default() });
    let view = tracker.view(&clock, &Kinematics::default(), None);
    assert_eq!((view.artefact_carrier(), carrying(&view)), (Some(1), [None; 3]));
}

/// The view gives the mode's artefact as everyone's maps show it, and who has it; none in a mode without one, and before a world showed it.
#[test]
fn the_view_gives_the_artefact_the_maps_show() {
    let view_of = |standing| MatchView { standing, ..MatchView::for_test(0, vec![]) };
    let lies = ArtefactOnMap::Lying { at: Vec3::new(1.0, 2.0, 3.0), until: 60_000, take: TakeRule::for_test() };
    for (shown, carrier) in [(None, None), (Some(lies), None), (Some(ArtefactOnMap::Carried { by: 2 }), Some(2))] {
        let view = view_of(Standing::Lone(LoneShown::catch_for_test(shown, &[])));
        assert_eq!((view.artefact(), view.artefact_carrier()), (shown, carrier));
        assert_eq!([1, 2].map(|place| view.standing.holds_the_prize(place)), [false, carrier == Some(2)], "{shown:?}");
    }
    for mode in Mode::ALL {
        let view = view_of(Standing::start(&mode.into(), 3));
        assert_eq!((view.artefact(), view.artefact_carrier()), (None, None), "{mode:?}");
    }
}

/// A gun with the game's distant sound is heard 240 m away; a silenced one has none.
#[test]
fn a_shot_is_quiet_when_its_gun_is_known_to_have_no_distant_sound() {
    let is_quiet = |reach_m| Sound { from: 0, kind: SoundKind::Shot, at: Vec3::ZERO, time: 0, reach_m }.is_quiet_shot();
    for (name, reach_m) in every_reach() {
        assert_eq!(is_quiet(Some(reach_m)), reach_m != 240.0, "{name}: {reach_m} m");
    }
    assert!(!is_quiet(None));
}
