use super::lanes::LANE_HALF_LIFE_MS;
use super::memory::{DeadPercept, dead_percept};
use super::noticing::{GivenAway, Look, Open};
use super::region_field::REGION_DANGER_HALF_LIFE_S;
use super::super::view::{LoneShown, PlaceView, Standing, TakeRule};
use super::*;
use crate::v026g::bots::body::Carried;
use crate::v026g::bots::side::Party;

/// A throw claim holds against the teammates' rolls, not the thrower's
/// own, for the window the roll asks, and is dropped much later.
#[test]
fn a_throw_claim_holds_against_others_for_its_window() {
    let mut team = TeamKnowledge::default();
    let at = Vec3::new(10.0, 0.0, 20.0);
    team.claim_throw(3, at, 1_000);
    assert_eq!(team.throws_of_others(4, 5_000, 6_000).count(), 1);
    assert_eq!(team.throws_of_others(3, 5_000, 6_000).count(), 0, "his own volley");
    assert_eq!(team.throws_of_others(4, 7_001, 6_000).count(), 0, "after the window");
    team.forget_old(31_001);
    assert_eq!(team.throws_of_others(4, 31_001, 60_000).count(), 0, "dropped");
}

fn seen(who: Place, time: u32) -> Percept {
    Percept {
        who,
        at: Vec3::new(10.0, 0.0, 0.0),
        error_m: 0.0,
        time,
        source: Source::Seen,
        busy: false,
    }
}

/// A carrier the thief cheat places within its 10 m every 3 s is still
/// once 20 s of places lie within their error and 3 m of their middle;
/// one who walks home is not, nor one known for less than 20 s, and a
/// new carry starts afresh.
#[test]
fn a_carrier_is_still_when_his_places_keep_within_their_error() {
    let mut team = TeamKnowledge::default();
    let at = Vec3::new(50.0, 0.0, 30.0);
    let offsets = [(9.0f32, 0.0f32), (-6.0, 6.0), (0.0, -9.0), (5.0, 5.0)];
    for k in 0..8u32 {
        let (dx, dz) = offsets[k as usize % 4];
        team.carrier_at(1, at + Vec3::new(dx, 0.0, dz), 10.0, k * 3_000, |_| true);
    }
    let still = team.carrier_still(1, 21_000, 20_000, 3.0).expect("still");
    assert!(still.distance_xz(at) < 3.0, "{still:?}");
    assert_eq!(team.stays(1, 21_000, 20_000, 3.0), Some(still), "nobody is on every map: the senses' word");
    assert_eq!(team.carrier_still(1, 19_000, 20_000, 3.0), None, "too short");
    assert_eq!(team.carrier_still(2, 21_000, 20_000, 3.0), None);
    // Walking home at 1.5 m/s on the same cheat: not still.
    let mut walking = TeamKnowledge::default();
    for k in 0..8u32 {
        let (dx, dz) = offsets[k as usize % 4];
        let on = Vec3::new(4.5 * k as f32, 0.0, 0.0);
        walking.carrier_at(1, at + on + Vec3::new(dx, 0.0, dz), 10.0, k * 3_000, |_| true);
    }
    assert_eq!(walking.carrier_still(1, 21_000, 20_000, 3.0), None);
    // He no longer carries: the next place starts a new carry.
    team.carrier_at(3, at, 0.0, 22_000, |p| p != 1);
    assert_eq!(team.carrier_still(1, 22_000, 20_000, 3.0), None);
}

/// The noticing delay is asked when a sight begins, not at every report
/// of it (a delay that costs, [`crate::v026g::bots::leaves`], is worked out once).
#[test]
fn the_noticing_delay_is_asked_once_for_a_sight() {
    let asked = std::cell::Cell::new(0);
    let notice = |_: &Percept| {
        asked.set(asked.get() + 1);
        300
    };
    let mut memory = Memory::default();
    memory.update(&[seen(3, 1_000)], 1_000, notice, 3_000, 20_000);
    for k in 1..5u32 {
        memory.update(&[seen(3, 1_000 + 200 * k)], 1_000 + 200 * k, notice, 3_000, 20_000);
    }
    assert_eq!(asked.get(), 1, "one sight, one question");
    // Out of sight for a while, then seen again: a new sight asks again.
    memory.update(&[seen(3, 3_000)], 3_000, notice, 3_000, 20_000);
    assert_eq!(asked.get(), 2);
}

#[test]
fn a_sight_is_a_seen_track_only_after_the_noticing_delay() {
    let mut memory = Memory::default();
    memory.update(&[seen(3, 1_000)], 1_000, |_| 300, 3_000, 20_000);
    assert!(memory.seen(3, 1_000, 1_000).is_none());
    assert!(memory.seen(3, 1_200, 1_200).is_none());
    memory.update(&[seen(3, 1_300)], 1_300, |_| 300, 3_000, 20_000);
    assert_eq!(memory.seen(3, 1_300, 1_300).map(|t| t.who()), Some(3));
    // Out of sight: no seen track, but it is still known.
    memory.update(&[], 2_000, |_| 300, 3_000, 20_000);
    assert!(memory.seen(3, 2_000, 2_000).is_none());
    assert_eq!(memory.tracks().len(), 1);
    // Seen again: a new noticing delay.
    memory.update(&[seen(3, 2_500)], 2_500, |_| 300, 3_000, 20_000);
    assert!(memory.seen(3, 2_600, 2_600).is_none());
    // A heard report does not make a seen track, and old ones go.
    let heard = Percept {
        source: Source::Heard,
        ..seen(4, 3_000)
    };
    memory.update(&[heard], 3_000, |_| 300, 3_000, 20_000);
    assert!(memory.seen(4, 9_000, 9_000).is_none());
    memory.update(&[], 30_000, |_| 300, 3_000, 20_000);
    assert!(memory.tracks().is_empty());
}

fn battery_view(batteries: Vec<BatteryState>) -> MatchView {
    use crate::v026g::bots::objective::{Mode, TeamMode};
    use crate::v026g::bots::view::PlaceView;
    let place = |place: Place, team: u8| PlaceView {
        place,
        side: Side::of_byte(team),
        part: crate::v026g::bots::side::Part::Whole,
        bot: true,
        present: true,
        alive: true,
        feet: Vec3::ZERO,
        yaw: 0.0,
        pitch: 0.0,
        velocity: [0.0, 0.0],
        keys: 0,
        health: 1.0,
        spawned: 0,
        kills: 0,
        deaths: 0,
        streak: 0,
        carried: Carried::Nothing,
        seen_at: 0,
        late_ms: 0,
        known_at: 0,
        quiet_steps: 0.0,
        capsule_crouched: false,
        seat_height_m: None,
        fix_feet: None,
        colliding_with_player: false,
        by_night: Default::default(),
    };
    MatchView {
        mode: Mode::Teams(TeamMode::Batteries),
        batteries,
        world_time: 10_000,
        ..MatchView::for_test(10_000, vec![place(0, 0), place(1, 1)])
    }
}

/// [dead tracks] A percept of a man dead now is dropped, whatever its source; one sensed before his latest death (a
/// callout made then, taken after he respawned) is dropped too; one sensed after his respawn is kept.
#[test]
fn a_dead_man_makes_no_percept() {
    use crate::v026g::bots::view::Death;
    let heard = |time: u32, source: Source| Percept { who: 1, at: Vec3::new(5.0, 0.0, 5.0), error_m: 1.0, time, source, busy: false };
    let mut view = battery_view(vec![]);
    view.places[1].alive = false;
    view.deaths.push(Death { place: 1, at: Vec3::new(5.0, 0.0, 5.0), time: 9_000 });
    assert_eq!(dead_percept(&heard(9_500, Source::Heard), &view), Some(DeadPercept::DeadNow));
    assert!(living(vec![heard(9_500, Source::Heard), heard(9_800, Source::Told { by: 0 })], &view, 0).is_empty());
    // Respawned since: what was sensed before the death is his old self.
    view.places[1].alive = true;
    assert_eq!(dead_percept(&heard(8_900, Source::Told { by: 0 }), &view), Some(DeadPercept::BeforeDeath { died: 9_000 }));
    assert_eq!(dead_percept(&heard(9_600, Source::Heard), &view), None);
    assert_eq!(living(vec![heard(8_900, Source::Heard), heard(9_600, Source::Heard)], &view, 0), vec![heard(9_600, Source::Heard)]);
}

/// The client's HUD mask (`hud_update`): a battery that appears is on
/// no HUD; one our carrier dropped is on ours where it lies, not on
/// theirs; picked up by them it leaves our HUD, and put in it is on
/// none. A battery only seen stays where it was seen.
#[test]
fn the_hud_shows_what_the_team_last_carried_and_drops_it_when_taken() {
    let (a, b) = (Vec3::new(10.0, 0.0, 10.0), Vec3::new(20.0, 0.0, 5.0));
    let mut ours = TeamKnowledge::default();
    let mut theirs = TeamKnowledge::default();
    let step = |ours: &mut TeamKnowledge, theirs: &mut TeamKnowledge, from, to| {
        let (before, after) = (battery_view(from), battery_view(to));
        ours.hud_update(Side::FIRST, &before, &after, 1);
        theirs.hud_update(Side::SECOND, &before, &after, 1);
    };
    // It appears: nobody's HUD.
    step(&mut ours, &mut theirs, vec![], vec![BatteryState::Free(a)]);
    assert!(ours.battery(0).is_none() && theirs.battery(0).is_none());
    // Our carrier (place 0) takes it and drops it at b (he died).
    step(
        &mut ours,
        &mut theirs,
        vec![BatteryState::Free(a)],
        vec![BatteryState::Carried(Some(0))],
    );
    step(
        &mut ours,
        &mut theirs,
        vec![BatteryState::Carried(Some(0))],
        vec![BatteryState::Free(b)],
    );
    assert_eq!(ours.battery(0).map(|k| (k.at, k.hud)), Some((b, true)));
    assert!(theirs.battery(0).is_none());
    // Lying still: still on our HUD.
    step(
        &mut ours,
        &mut theirs,
        vec![BatteryState::Free(b)],
        vec![BatteryState::Free(b)],
    );
    assert!(ours.battery(0).is_some_and(|k| k.hud));
    // Their player takes it: off our HUD; dropped, on theirs.
    step(
        &mut ours,
        &mut theirs,
        vec![BatteryState::Free(b)],
        vec![BatteryState::Carried(Some(1))],
    );
    assert!(ours.battery(0).is_none());
    step(
        &mut ours,
        &mut theirs,
        vec![BatteryState::Carried(Some(1))],
        vec![BatteryState::Free(a)],
    );
    assert!(ours.battery(0).is_none());
    assert!(theirs.battery(0).is_some_and(|k| k.hud && k.at == a));
    // Put in: on no HUD.
    step(
        &mut ours,
        &mut theirs,
        vec![BatteryState::Free(a)],
        vec![BatteryState::Home(1)],
    );
    assert!(theirs.battery(0).is_none());
    // Seen by one of our bots, then taken by them: still believed
    // where it was seen (no HUD said otherwise); taken by our own
    // teammate, known to be his.
    ours.set_battery(
        1,
        Some(KnownBattery {
            at: a,
            time: 1,
            hud: false,
        }),
    );
    let lying = vec![BatteryState::Home(1), BatteryState::Free(a)];
    let taken = vec![BatteryState::Home(1), BatteryState::Carried(Some(1))];
    step(&mut ours, &mut theirs, lying.clone(), taken);
    assert_eq!(ours.battery(1).map(|k| k.at), Some(a));
    let ours_taken = vec![BatteryState::Home(1), BatteryState::Carried(Some(0))];
    step(&mut ours, &mut theirs, lying, ours_taken);
    assert!(ours.battery(1).is_none());
}

/// [take.drop_impossible] Our carrier died and the battery fell through the floor (the owner's match 0x33e42d77, battery 2):
/// the HUD follows it down. Off, the team keeps it known under the map; on, it forgets it there once, looks where it last lay
/// on a floor, does not take it in again while the HUD shows it under the floors, and knows it again when the game puts it
/// back on a floor.
#[test]
fn a_battery_the_hud_shows_under_every_floor_is_forgotten_and_looked_for() {
    let floor = Vec3::new(62.9, 17.4, 43.0);
    let under = Vec3::new(61.6, -21.0, 43.6);
    let deep = Vec3::new(60.5, -91.5, 44.0);
    let back = Vec3::new(63.5, 19.0, 43.5);
    let on_floor = |at: Vec3| at.y >= 17.0 - 5.0;
    let view = |b: BatteryState| {
        let mut v = battery_view(vec![b]);
        v.marks = vec![1];
        v
    };
    for on in [false, true] {
        let mut ours = TeamKnowledge::default();
        let test: Option<&dyn Fn(Vec3) -> bool> = if on { Some(&on_floor) } else { None };
        let step = |ours: &mut TeamKnowledge, from: BatteryState, to: BatteryState, time: u32| {
            ours.hud_update_on(Side::FIRST, &view(from), &view(to), time, test);
        };
        step(&mut ours, BatteryState::Carried(Some(0)), BatteryState::Free(floor), 1_000);
        assert_eq!(ours.battery(0).map(|k| k.at), Some(floor));
        step(&mut ours, BatteryState::Free(floor), BatteryState::Free(under), 2_000);
        step(&mut ours, BatteryState::Free(under), BatteryState::Free(deep), 3_000);
        if !on {
            assert_eq!(ours.battery(0).map(|k| k.at), Some(deep), "off: known under the map");
            assert!(ours.loose.looks.is_empty());
            continue;
        }
        assert!(ours.battery(0).is_none(), "on: forgotten");
        assert_eq!(ours.loose.looks.iter().map(|l| (l.battery, l.at)).collect::<Vec<_>>(), vec![(0, floor)]);
        let dropped = ours.loose.battery_notes.iter().filter(|n| n.contains("no floor holds it")).count();
        assert_eq!(dropped, 1, "{:?}", ours.loose.battery_notes);
        step(&mut ours, BatteryState::Free(deep), BatteryState::Free(deep), 4_000);
        assert!(ours.battery(0).is_none(), "not taken in again under the floors");
        step(&mut ours, BatteryState::Free(deep), BatteryState::Free(back), 5_000);
        assert_eq!(ours.battery(0).map(|k| k.at), Some(back), "put back on a floor: known again");
    }
}

/// Matches 0x1a09…/0x7298… (level_01's floor hole at about (-43.5,
/// 3.8)): team 1's carrier died, the battery fell (y 19.6 -> -86) and
/// the game put it back 2 m away; the world's mask stayed 2 (team 1's
/// HUD) all the while, and so does the team's knowledge. Team 0's HUD
/// never had it. An enemy who picks it up and drops it between two
/// worlds within a metre takes it off our HUD (the mask says his team).
#[test]
fn the_hud_follows_the_worlds_mask_through_a_fall_and_a_reset() {
    let marked = |batteries: Vec<BatteryState>, marks: Vec<u32>| MatchView {
        marks,
        ..battery_view(batteries)
    };
    let mut teams = [TeamKnowledge::default(), TeamKnowledge::default()];
    let mut step = |from: &MatchView, to: &MatchView, time| {
        for (team, knowledge) in teams.iter_mut().enumerate() {
            knowledge.hud_update(Side::of_byte(team as u8), from, to, time);
        }
        teams.clone().map(|k| k.battery(0).copied())
    };
    let dropped = Vec3::new(-43.58, 19.55, 3.80);
    let fallen = Vec3::new(-43.58, -86.0, 3.80);
    let reset = Vec3::new(-41.6, 21.6, 3.5);
    let spawned = marked(vec![BatteryState::Free(Vec3::ZERO)], vec![0]);
    let carried = marked(vec![BatteryState::Carried(Some(1))], vec![0]);
    let lying = |at| marked(vec![BatteryState::Free(at)], vec![2]);
    assert_eq!(step(&spawned, &spawned, 1), [None, None]);
    step(&spawned, &carried, 2);
    let [ours, theirs] = step(&carried, &lying(dropped), 3);
    assert!(ours.is_none());
    assert_eq!(theirs.map(|k| (k.at, k.hud)), Some((dropped, true)));
    // It falls, and the game puts it back 2 m away: still on team 1's
    // HUD, where it lies now.
    step(&lying(dropped), &lying(fallen), 4);
    let [ours, theirs] = step(&lying(fallen), &lying(reset), 5);
    assert!(ours.is_none());
    assert!(dropped.distance_xz(reset) > 1.9);
    assert_eq!(
        theirs.map(|k| (k.at, k.time, k.hud)),
        Some((reset, 5, true))
    );
    let [_, theirs] = step(&lying(reset), &lying(reset), 6);
    assert_eq!(theirs.map(|k| k.at), Some(reset));
    // Team 0's player picks it up and drops it within a metre between
    // two worlds: the mask is team 0's now.
    let near = reset + Vec3::new(0.5, 0.0, 0.0);
    let theirs_now = marked(vec![BatteryState::Free(near)], vec![1]);
    let [ours, theirs] = step(&lying(reset), &theirs_now, 7);
    assert_eq!(ours.map(|k| (k.at, k.hud)), Some((near, true)));
    assert!(theirs.is_none());
    // Put in: on no HUD.
    let home = marked(vec![BatteryState::Home(0)], vec![0]);
    assert_eq!(step(&theirs_now, &home, 8), [None, None]);
}

/// Where the bots stand whose place says nothing.
const HERE: Vec3 = Vec3::ZERO;

#[test]
fn callouts_reach_teammates_later_and_never_cheats() {
    let mut team = TeamKnowledge::default();
    team.call_out(1, HERE, &seen(5, 1_000), 1_000);
    let cheat = Percept {
        source: Source::Cheat(CheatKind::Radar),
        ..seen(6, 1_000)
    };
    team.call_out(1, HERE, &cheat, 1_000);
    assert!(team.heard_by(2, HERE, 1_500).is_empty());
    let heard = team.heard_by(2, HERE, 2_000);
    assert_eq!(heard.len(), 1);
    assert_eq!(heard[0].source, Source::Told { by: 1 });
    assert!(team.heard_by(1, HERE, 2_000).is_empty(), "not its own");
}

/// Match 0x5402a730: the human's track in the enemy bots' memories was
/// told 252 times, heard 3. A teammate's callout (older, or weaker
/// than a fresh report) does not replace what the bot heard itself; a
/// cheat does not replace a fresh callout; a stale report gives way to
/// a newer one of any kind.
#[test]
fn a_callout_does_not_wipe_the_bots_own_hearing() {
    let at = |x: f32| Vec3::new(x, 0.0, 0.0);
    let report = |source, x, time| Percept {
        source,
        at: at(x),
        ..seen(7, time)
    };
    let told = Source::Told { by: 2 };
    let mut memory = Memory::default();
    let update = |memory: &mut Memory, p: Percept, now| {
        memory.update(&[p], now, |_| 300, 3_000, 20_000);
        let t = memory.tracks()[0];
        (t.source, t.at.x, t.time)
    };
    assert_eq!(
        update(&mut memory, report(Source::Heard, 1.0, 5_000), 5_000),
        (Source::Heard, 1.0, 5_000)
    );
    // A callout of a moment before (its old time and place): kept.
    assert_eq!(
        update(&mut memory, report(told, 2.0, 4_200), 5_200),
        (Source::Heard, 1.0, 5_000)
    );
    // A callout newer but weaker while the hearing is fresh: kept.
    assert_eq!(
        update(&mut memory, report(told, 3.0, 5_100), 5_400),
        (Source::Heard, 1.0, 5_000)
    );
    // Heard again: the newer hearing.
    assert_eq!(
        update(&mut memory, report(Source::Heard, 4.0, 5_500), 5_500),
        (Source::Heard, 4.0, 5_500)
    );
    // The hearing stale (1.5 s): a newer callout takes it.
    assert_eq!(
        update(&mut memory, report(told, 5.0, 6_100), 7_100),
        (told, 5.0, 6_100)
    );
    // A cheat does not replace a fresh callout, then does.
    let radar = Source::Cheat(CheatKind::Radar);
    assert_eq!(
        update(&mut memory, report(radar, 6.0, 7_200), 7_200),
        (told, 5.0, 6_100)
    );
    assert_eq!(
        update(&mut memory, report(radar, 6.0, 7_700), 7_700),
        (radar, 6.0, 7_700)
    );
    // A sight replaces anything; a cheat's newer place keeps no sight
    // alive.
    assert_eq!(
        update(&mut memory, report(Source::Seen, 8.0, 7_800), 7_800),
        (Source::Seen, 8.0, 7_800)
    );
    update(&mut memory, report(Source::Seen, 8.0, 8_100), 8_100);
    assert!(memory.seen(7, 8_150, 8_150).is_some());
    let thief = Source::Cheat(CheatKind::Thief);
    update(&mut memory, report(thief, 9.0, 8_300), 8_300);
    assert!(memory.seen(7, 8_560, 8_560).is_none(), "no sight since 8.1 s");
}

/// What the men of a mission's group know: their shouts carry 34 m (`S-17`).
fn of_a_group() -> TeamKnowledge {
    TeamKnowledge::of(Scope::of_group(Party::numbered(1), 1), &Tuning::default())
}

/// A mission's men have no radio: what one of them senses stays his own, and "shot from there" is a shout, heard by the mates near him.
#[test]
fn men_who_tell_by_voice_hear_a_shout_and_no_callout() {
    let shot = ShotFrom { by: 1, at: Vec3::new(5.0, 0.0, 0.0), bearing: 0.0, time: 1_000 };
    let told = |mut team: TeamKnowledge, ear: Vec3| {
        team.call_out(1, shot.at, &seen(5, 1_000), 0);
        team.call_shot_from(shot);
        (team.heard_by(2, ear, 1_000).len(), team.shots_told(2, ear, 1_000).count())
    };
    let (near, far) = (Vec3::new(38.0, 0.0, 0.0), Vec3::new(40.0, 0.0, 0.0));
    assert_eq!([near, far].map(|ear| told(of_a_group(), ear)), [(0, 1), (0, 0)]);
    assert_eq!([near, far].map(|ear| told(TeamKnowledge::default(), ear)), [(1, 1); 2], "a team's radio carries both everywhere");
}

/// "Shot from there" is for the others, and once the word is out.
#[test]
fn a_shot_from_there_is_told_to_the_others_once_it_is_said() {
    let mut team = TeamKnowledge::default();
    team.call_shot_from(ShotFrom { by: 1, at: HERE, bearing: 0.0, time: 1_000 });
    assert_eq!([(2, 999), (2, 1_000), (1, 1_000)].map(|(me, now)| team.shots_told(me, HERE, now).count()), [0, 1, 0]);
}

/// How they tell each other is theirs for the match.
#[test]
fn men_who_tell_by_voice_still_do_in_the_next_round() {
    let mut team = of_a_group();
    team.round_began();
    team.call_out(1, HERE, &seen(5, 1_000), 0);
    assert!(team.heard_by(2, HERE, 1_000).is_empty());
}

#[test]
fn a_callout_is_heard_once_and_a_dead_enemys_not_at_all() {
    let mut team = TeamKnowledge::default();
    team.call_out(1, HERE, &seen(5, 1_000), 1_000);
    team.call_out(1, HERE, &seen(6, 1_000), 1_000);
    assert_eq!(team.heard_by(2, HERE, 2_000).len(), 2);
    assert!(team.heard_by(2, HERE, 2_200).is_empty(), "taken already");
    assert_eq!(team.heard_by(3, HERE, 2_200).len(), 2, "another bot's own");
    team.forget_callouts(5);
    let left: Vec<Place> = team.heard_by(4, HERE, 2_300).iter().map(|p| p.who).collect();
    assert_eq!(left, vec![6]);
}

/// Three falls of the team at a battery within 120 s set it aside for
/// 60 s after the last; one bot's fall is counted once in 5 s, falls at
/// another battery or long ago do not count, and `count` 0 is off.
#[test]
fn falls_at_a_battery_set_it_aside_for_a_while() {
    let mut team = TeamKnowledge::default();
    let at = Vec3::new(5.0, 35.5, 60.0);
    let aside = |team: &TeamKnowledge, now| team.fallen_at(at, now, 3, 120_000, 60_000);
    team.fell_near(1, at, 10_000);
    team.fell_near(1, at, 12_000);
    team.fell_near(2, Vec3::new(20.0, 35.5, 60.0), 13_000);
    team.fell_near(3, at + Vec3::new(0.0, 3.0, 0.0), 14_000);
    team.fell_near(2, at + Vec3::new(1.0, 0.0, 0.0), 20_000);
    assert!(!aside(&team, 21_000), "two falls here: {:?}", team.taking.falls);
    team.fell_near(1, at, 30_000);
    assert!(aside(&team, 31_000));
    assert!(aside(&team, 89_000));
    assert!(!aside(&team, 91_000), "60 s after the last");
    assert!(!team.fallen_at(at, 31_000, 0, 120_000, 60_000), "off");
    // The first fall out of the window: two left.
    assert!(!team.fallen_at(at, 31_000, 3, 15_000, 60_000));
}

/// CG-12: an enemy human's places go into his lanes once a second, in
/// 6 m cells that fade with a 3 minute half-life; a bot's, a
/// teammate's or a sense with too large an error do not.
#[test]
fn an_enemy_humans_places_make_his_lanes_and_fade() {
    let mut view = battery_view(vec![]);
    // Place 2: an enemy human; place 3: a human of ours; place 1: an
    // enemy bot.
    for (place, team) in [(2, 1), (3, 0)] {
        let mut p = view.places[1].clone();
        p.place = place;
        p.side = Side::of_byte(team);
        p.bot = false;
        view.places.push(p);
    }
    let track = |who: Place, x: f32, time: u32, source: Source, error_m: f32| Track {
        who,
        at: Vec3::new(x, 0.0, 1.0),
        error_m,
        time,
        source,
        sight_since: None,
        last_seen: None,
        notice_ms: 0,
        own: None,
        missed: None,
        held_until: 0,
    };
    let mut team = TeamKnowledge::default();
    let tracks = [
        track(2, 1.0, 1_000, Source::Seen, 0.5),
        track(1, 1.0, 1_000, Source::Seen, 0.5),
        track(3, 1.0, 1_000, Source::Seen, 0.5),
        track(2, 30.0, 1_000, Source::Heard, 10.0),
    ];
    team.learn_humans(Side::FIRST, &view, tracks.iter(), 1_000);
    // Another bot's sight 0.4 s later is the same second: not counted.
    let later = [track(2, 3.0, 1_400, Source::Told { by: 4 }, 2.0)];
    team.learn_humans(Side::FIRST, &view, later.iter(), 1_400);
    assert_eq!(team.enemies.humans.humans.len(), 1, "{:?}", team.enemies.humans);
    let him = team.enemies.humans.get(2).unwrap();
    assert_eq!(him.cells.len(), 1);
    assert_eq!(him.cells[0].count, 1.0);
    // A second later in the same cell: counted, at the mean.
    let again = [track(2, 3.0, 2_000, Source::Told { by: 4 }, 2.0)];
    team.learn_humans(Side::FIRST, &view, again.iter(), 2_000);
    let cell = team.enemies.humans.get(2).unwrap().cells[0];
    assert!((cell.count - 2.0).abs() < 0.01, "{cell:?}");
    assert!((cell.at.x - 2.0).abs() < 0.01, "{cell:?}");
    // A cheat's place is not the team's knowledge.
    let cheat = [track(2, 50.0, 4_000, Source::Cheat(CheatKind::Radar), 0.0)];
    team.learn_humans(Side::FIRST, &view, cheat.iter(), 4_000);
    assert_eq!(team.enemies.humans.get(2).unwrap().cells.len(), 1);
    // Half of it 3 minutes on.
    let half = cell.count_at(2_000 + LANE_HALF_LIFE_MS);
    assert!((half - 1.0).abs() < 0.01, "{half}");
}

/// CG-12: the thief's lane near our container, best first; a human
/// who never stole gives none, and his kills are placed at our latest
/// death.
#[test]
fn the_thief_lane_is_his_cells_near_the_container_by_count_and_thefts() {
    let mut lanes = HumanLanes::default();
    for s in 0..5u32 {
        lanes.knew(2, Vec3::new(10.0, 0.0, 1.0), s * 1_000);
    }
    lanes.knew(2, Vec3::new(20.0, 0.0, 1.0), 6_000);
    lanes.knew(2, Vec3::new(200.0, 0.0, 1.0), 7_000);
    lanes.knew(5, Vec3::new(30.0, 0.0, 1.0), 6_000);
    let near = Vec3::new(0.0, 0.0, 0.0);
    assert!(lanes.thief_lane(near, 60.0, 8_000).is_empty());
    lanes.stole(2, 4, 7_500);
    lanes.stole(2, 4, 7_500);
    let lane = lanes.thief_lane(near, 60.0, 8_000);
    assert_eq!(lane.len(), 2, "{lane:?}");
    assert!(
        (lane[0].0.x - 10.0).abs() < 0.01 && lane[1].0.x == 20.0,
        "{lane:?}"
    );
    assert_eq!(lanes.get(2).unwrap().thefts, vec![(4, 7_500)]);
    // Kills: the first showing with none, then one at our death.
    lanes.shown_kills(2, 0, None, 1_000);
    lanes.shown_kills(2, 1, Some(Vec3::new(5.0, 0.0, 5.0)), 9_000);
    lanes.shown_kills(2, 1, Some(Vec3::new(6.0, 0.0, 5.0)), 9_500);
    assert_eq!(lanes.get(2).unwrap().kills, vec![(Vec3::new(5.0, 0.0, 5.0), 9_000)]);
}

/// A memory with `who` seen at `time`, noticed at once, the reflex's
/// target (a target is looked at, never held).
fn sighted(who: Place, time: u32) -> Memory {
    let mut memory = Memory::default();
    memory.set_sight_window(SightWindow::refreshed());
    memory.set_sight_target(Some(who));
    memory.update(&[seen(who, time)], time, |_| 0, 3_000, 20_000);
    memory
}

/// 8.13: a target in plain view is never lost to the think cadence:
/// thinks 200 to 400 ms apart, ticks read 50 or 100 ms ahead of the
/// information, with the ticks' looks and without.
#[test]
fn a_visible_target_never_lapses_with_think_gaps_of_200_to_400_ms() {
    for lead in [50, 100] {
        for gap in [200, 250, 300, 350, 400] {
            for looks in [false, true] {
                let mut memory = sighted(3, 1_000);
                let mut next_think = 1_000 + gap;
                for clock in (1_000..6_000).step_by(50) {
                    if clock >= next_think {
                        memory.update(&[seen(3, clock)], clock, |_| 0, 3_000, 20_000);
                        next_think += gap;
                    } else if looks && clock % 100 == 0 {
                        memory.refresh_sight(3, Vec3::new(10.0, 0.0, 0.0), clock);
                    }
                    assert!(
                        memory.seen(3, clock + lead, clock).is_some(),
                        "gap {gap}, lead {lead}, looks {looks}, clock {clock}"
                    );
                }
                // The noticing delay ran once, at the first sight.
                assert_eq!(memory.tracks()[0].sight_since, Some(1_000));
            }
        }
    }
}

/// The delay of a sight follows what leaves hide of him at each look, as long as it runs: seen in the open and then half hidden he is
/// noticed later than in the open, and later still when they hide more.
#[test]
fn the_delay_of_a_sight_follows_the_leaves() {
    let look = |time, hidden| Look { who: 3, at: Vec3::default(), time, hidden, open: Open::Delay(400), given_away: GivenAway::Not, expected: false, fired: None };
    let noticed_at = |then: f32| {
        let mut memory = Memory::default();
        memory.set_sight_window(SightWindow::refreshed());
        memory.set_sight_target(Some(3));
        for (time, hidden) in [(1_000, 0.0), (1_200, then)] {
            assert!(memory.notices(&look(time, hidden), time, 2.0));
            memory.update(&[seen(3, time)], time, |_| 400, 3_000, 20_000);
        }
        assert_eq!(memory.tracks()[0].sight_since, Some(1_000), "one sight");
        (1_200..1_650).find(|&now| memory.seen(3, now, now).is_some())
    };
    assert_eq!(noticed_at(0.0), Some(1_400));
    // Half of the gauge is left: of 0.4 s and what the leaves add, 200 ms and 300 ms.
    assert_eq!(noticed_at(0.32), Some(1_500));
    assert_eq!(noticed_at(0.33), Some(1_550));
}

/// A place the bot heard him at is known to it for the leaves; one a mate called out is not.
#[test]
fn a_heard_place_is_known_to_the_leaves_and_a_told_one_is_not() {
    let at = Vec3::new(20.0, 0.0, 0.0);
    let look = |time| Look { who: 3, at, time, hidden: 0.5, open: Open::Delay(400), given_away: GivenAway::Not, expected: false, fired: None };
    let first_sight = |source| {
        let mut memory = Memory::default();
        let report = Percept { who: 3, at, error_m: 1.0, time: 1_000, source, busy: false };
        memory.update(&[report], 1_000, |_| 400, 3_000, 20_000);
        (0..60).map(|k| 3_000 + k * 100).find(|&time| memory.notices(&look(time), time, 2.0)).unwrap() - 3_000
    };
    // The plain delay of 0.4 s is what is left of the gauge at his first sight.
    assert!((1_000..=1_100).contains(&first_sight(Source::Heard)));
    assert!((2_000..=2_100).contains(&first_sight(Source::Told { by: 4 })));
}

/// A sight lost behind leaves ends at once, and the aim's next look, which goes through them, does not bring it back; a wall's does.
#[test]
fn a_sight_lost_behind_leaves_is_not_taken_back_by_the_aims_look() {
    let at = Vec3::new(10.0, 0.0, 0.0);
    for (miss, after_the_look) in [(Miss::Leaves, false), (Miss::Blocked, true)] {
        let mut memory = sighted(3, 1_000);
        memory.set_sight_target(Some(3));
        memory.looked(3, at, LookOutcome::Failed(miss), 1_100);
        assert_eq!(memory.seen(3, 1_100, 1_100).is_some(), after_the_look, "{miss:?}: the grace");
        memory.looked(3, at, LookOutcome::Seen, 1_150);
        assert_eq!(memory.seen(3, 1_150, 1_150).is_some(), after_the_look, "{miss:?}");
        assert_eq!(memory.tracks()[0].at, at, "his last place stays known");
    }
}

/// A failed look ends the sight after exactly the grace on the
/// information clock; later failures do not extend it; a look that
/// finds him inside it takes the failure back.
#[test]
fn a_failed_look_ends_the_sight_after_the_grace() {
    let at = Vec3::new(10.0, 0.0, 0.0);
    let mut memory = sighted(3, 1_000);
    memory.refresh_sight(3, at, 1_100);
    memory.fail_sight(3, Miss::Blocked, 1_150);
    memory.fail_sight(3, Miss::Cone, 1_200);
    let last = 1_150 + SIGHT_GRACE_MS;
    assert!(memory.seen(3, last, last).is_some());
    assert!(memory.seen(3, last + 1, last + 1).is_none());
    // The place stays known.
    assert_eq!(memory.tracks()[0].at, at);
    assert_eq!(memory.tracks()[0].missed, Some((1_150, Miss::Blocked)));
    // Found again inside the grace: no failure, the sight goes on.
    memory.refresh_sight(3, at, 1_250);
    assert_eq!(memory.tracks()[0].missed, None);
    assert!(memory.seen(3, 1_600, 1_600).is_some());
    assert!(memory.seen(3, 1_701, 1_701).is_none(), "450 ms untested");
    // Found again after the grace: a new sight, noticed anew.
    let mut memory = sighted(3, 1_000);
    memory.fail_sight(3, Miss::Range, 1_100);
    memory.update(&[seen(3, 1_400)], 1_400, |_| 300, 3_000, 20_000);
    assert_eq!(memory.tracks()[0].sight_since, Some(1_400));
    assert!(memory.seen(3, 1_500, 1_500).is_none());
    assert!(memory.seen(3, 1_700, 1_700).is_some());
}

/// A look not made keeps the sight up to the untested bound and no
/// longer; only a look that finds him takes the bound further.
#[test]
fn an_untested_sight_is_kept_to_the_bound_and_no_longer() {
    let mut memory = sighted(3, 1_000);
    let last = 1_000 + SIGHT_UNTESTED_MS;
    assert!(memory.seen(3, last + 100, last).is_some());
    assert!(memory.seen(3, last + 100, last + 1).is_none());
    // A look that found him is a test, a stall of the server or not:
    // the sight goes on (a second's stall, the target clear).
    memory.refresh_sight(3, Vec3::new(10.0, 0.0, 0.0), 2_000);
    assert!(memory.seen(3, 2_100, 2_000).is_some());
    assert_eq!(memory.tracks()[0].sight_since, Some(1_000));
    // A failed look at the same stall: the grace, not the bound.
    let mut memory = sighted(3, 1_000);
    memory.fail_sight(3, Miss::Blocked, 2_000);
    assert!(memory.seen(3, 2_000, 2_000).is_none(), "past the bound already");
}

/// A think 50 ms after a tick's look still replaces the place: both
/// are stamped on the information clock.
#[test]
fn a_think_after_a_tick_look_still_replaces_the_place() {
    let mut memory = sighted(3, 1_000);
    memory.refresh_sight(3, Vec3::new(11.0, 0.0, 0.0), 1_100);
    let moved = Percept {
        at: Vec3::new(12.0, 0.0, 0.0),
        ..seen(3, 1_150)
    };
    memory.update(&[moved], 1_150, |_| 0, 3_000, 20_000);
    assert_eq!(memory.tracks()[0].at, Vec3::new(12.0, 0.0, 0.0));
    // A look older than the track leaves it alone.
    memory.refresh_sight(3, Vec3::new(13.0, 0.0, 0.0), 1_120);
    assert_eq!(memory.tracks()[0].at, Vec3::new(12.0, 0.0, 0.0));
    assert_eq!(memory.tracks()[0].time, 1_150);
}

/// A tick's look touches the time and places of its track, nothing
/// else: no fading of the others, no new track, no sight begun.
#[test]
fn a_look_touches_only_its_tracks_time_place_and_own() {
    let mut memory = sighted(3, 1_000);
    memory.update(&[seen(4, 1_000)], 1_000, |_| 0, 3_000, 20_000);
    let before = memory.tracks().to_vec();
    memory.refresh_sight(3, Vec3::new(11.0, 0.0, 0.0), 5_000);
    memory.refresh_sight(9, Vec3::new(11.0, 0.0, 0.0), 5_000);
    let after = memory.tracks();
    assert_eq!(after.len(), 2);
    assert_eq!(after[1], before[1], "the other track is as it was");
    let track = after[0];
    assert_eq!(
        Track {
            time: before[0].time,
            at: before[0].at,
            own: before[0].own,
            held_until: before[0].held_until,
            ..track
        },
        before[0]
    );
    assert_eq!((track.time, track.own), (5_000, Some((track.at, 5_000))));
    // A sight not begun (heard only) is not made by a look.
    let heard = Percept {
        source: Source::Heard,
        ..seen(7, 1_000)
    };
    memory.update(&[heard], 1_000, |_| 0, 3_000, 20_000);
    memory.refresh_sight(7, Vec3::ZERO, 1_100);
    let heard = memory.tracks().iter().find(|t| t.who == 7).unwrap();
    assert_eq!((heard.time, heard.sight_since), (1_000, None));
}

/// A dead enemy ends the sight at once, not after the grace; a new life
/// is noticed anew.
#[test]
fn a_dead_enemy_ends_the_sight_and_the_next_life_begins_another() {
    let mut memory = sighted(3, 1_000);
    memory.fail_sight(3, Miss::Dead, 1_050);
    assert!(memory.seen(3, 1_050, 1_050).is_none());
    memory.update(&[seen(3, 1_100)], 1_100, |_| 300, 3_000, 20_000);
    assert_eq!(memory.tracks()[0].sight_since, Some(1_100));
    assert!(memory.seen(3, 1_200, 1_200).is_none(), "noticed anew");
}

/// First sight is as it was: the sight begins at the sensing, and the
/// noticing delay runs on the tick clock (the clock the shot's reaction
/// runs on), whatever the lead of the tick over the information.
#[test]
fn first_sight_is_noticed_on_the_tick_clock_as_before() {
    for lead in [50, 100] {
        let memory = sighted_with(3, 1_000, 300);
        let track = memory.tracks()[0];
        assert_eq!((track.sight_since, track.notice_ms), (Some(1_000), 300));
        let noticed = |tick: u32| memory.seen(3, tick, tick - lead).is_some();
        assert!(!noticed(1_000 + 299));
        assert!(noticed(1_000 + 300));
        assert!(noticed(1_000 + 400));
    }
}

fn sighted_with(who: Place, time: u32, notice: u32) -> Memory {
    let mut memory = Memory::default();
    memory.set_sight_window(SightWindow::refreshed());
    memory.set_sight_target(Some(who));
    memory.update(&[seen(who, time)], time, |_| notice, 3_000, 20_000);
    memory
}

/// A memory of a bot that is not looking at `3`: its window, its next
/// think, `3` seen at 1 s.
fn held(window: SightWindow, next_think: Option<u32>) -> Memory {
    let mut memory = Memory::default();
    memory.set_sight_window(window);
    if let Some(next) = next_think {
        memory.set_next_think(next);
    }
    memory.update(&[seen(3, 1_000)], 1_000, |_| 0, 3_000, 20_000);
    memory
}

/// A sight that is not the target's is held, with no test, to the bot's
/// next think and a tick (the test that comes next), never past the hold
/// or the untested bound; at the last tested place only; the target's is
/// not held, it goes to the bound (it is looked at every tick).
#[test]
fn a_sight_that_is_not_the_targets_is_held_to_the_next_think_at_its_last_tested_place() {
    let up_to = |memory: &Memory, last: u32| {
        memory.seen(3, last, last).is_some() && memory.seen(3, last + 1, last + 1).is_none()
    };
    // Think gaps of 200 to 400 ms: held to the next think and a tick.
    for gap in [200, 300, 400] {
        let memory = held(SightWindow::refreshed(), Some(1_000 + gap));
        assert!(up_to(&memory, 1_000 + gap + 50), "gap {gap}");
    }
    // ... never past the hold or the untested bound, however far the
    // think is.
    let memory = held(SightWindow::refreshed(), Some(9_000));
    assert!(up_to(&memory, 1_000 + SIGHT_UNTESTED_MS));
    let short = SightWindow {
        hold_ms: 250,
        ..SightWindow::refreshed()
    };
    assert!(up_to(&held(short, Some(1_400)), 1_250));
    // When the bot's next think is not told: the hold from the test.
    assert!(up_to(&held(SightWindow::refreshed(), None), 1_450));
    let off = SightWindow {
        hold_ms: 0,
        ..short
    };
    assert!(up_to(&held(off, None), 1_000), "up at the test only");
    // The target's goes to the bound whatever the hold.
    let mut memory = held(short, Some(1_100));
    memory.set_sight_target(Some(3));
    assert!(up_to(&memory, 1_450));
    // The place is the last tested one however long it is held.
    let mut memory = held(SightWindow::refreshed(), Some(1_300));
    memory.refresh_sight(3, Vec3::new(11.0, 0.0, 0.0), 1_100);
    assert_eq!(memory.tracks()[0].at, Vec3::new(11.0, 0.0, 0.0));
    assert!(up_to(&memory, 1_350));
}

/// With the refresh off (the default) a sight is the tip's: read on the tick clock, 400 ms after the
/// think that sensed it, whatever the information clock says, and a look changes nothing.
#[test]
fn with_the_refresh_off_a_sight_is_the_tips_and_a_look_changes_nothing() {
    let mut memory = Memory::default();
    memory.update(&[seen(3, 1_000)], 1_000, |_| 0, 3_000, 20_000);
    assert!(memory.seen(3, 1_400, 9_999).is_some(), "the clock of the read is the tick's");
    assert!(memory.seen(3, 1_401, 1_000).is_none());
    let before = memory.tracks().to_vec();
    memory.refresh_sight(3, Vec3::new(11.0, 0.0, 0.0), 1_300);
    memory.fail_sight(3, Miss::Dead, 1_300);
    memory.looked(3, Vec3::ZERO, LookOutcome::Failed(Miss::Blocked), 1_300);
    assert_eq!(memory.tracks(), &before[..]);
    assert_eq!((memory.refreshes(), memory.hold_uses()), (0, 0));
    // A sensing 399 ms on goes on the sight; one 401 ms on is a new one.
    memory.update(&[seen(3, 1_399)], 1_399, |_| 300, 3_000, 20_000);
    assert_eq!(memory.tracks()[0].sight_since, Some(1_000));
    memory.update(&[seen(3, 1_800)], 1_800, |_| 300, 3_000, 20_000);
    assert_eq!(memory.tracks()[0].sight_since, Some(1_800));
}

/// The live sights are the begun ones of `Seen` tracks.
#[test]
fn the_live_sights_are_those_begun_and_seen() {
    let mut memory = sighted(3, 1_000);
    let heard = Percept {
        source: Source::Heard,
        ..seen(4, 1_000)
    };
    memory.update(&[heard], 1_000, |_| 0, 3_000, 20_000);
    assert_eq!(memory.live_sights().collect::<Vec<_>>(), vec![(3, 1_000)]);
    memory.fail_sight(3, Miss::Dead, 1_010);
    assert_eq!(memory.live_sights().count(), 0);
}

/// A mate's planned smoke keeps others off within `claim_m` of its landing or against the same shooter, for its
/// window; a bot's own plan does not.
#[test]
fn a_planned_smoke_is_the_teams_near_its_landing_and_against_its_shooter() {
    let mut team = TeamKnowledge::default();
    let (at, against) = (Vec3::new(10.0, 0.0, 0.0), Vec3::new(40.0, 1.6, 0.0));
    team.claim_smoke(SmokeClaim { who: 1, at, against, time: 1_000 });
    assert!(team.smoke_claimed(2, Vec3::new(15.0, 0.0, 0.0), Vec3::new(0.0, 1.6, 50.0), 2_000, 8.0, 3_000), "near");
    assert!(team.smoke_claimed(2, Vec3::new(60.0, 0.0, 0.0), against, 2_000, 8.0, 3_000), "same shooter");
    assert!(!team.smoke_claimed(2, Vec3::new(30.0, 0.0, 0.0), Vec3::new(0.0, 1.6, 50.0), 2_000, 8.0, 3_000), "apart");
    assert!(!team.smoke_claimed(1, at, against, 2_000, 8.0, 3_000), "its own");
    assert!(!team.smoke_claimed(2, at, against, 4_500, 8.0, 3_000), "after its window");
}

#[test]
fn region_field_decays_at_20s_half_life_bleeds_neighbors_and_throttles_tracks() {
    let tactics = super::super::tactics::Tactics::new(super::super::tactics::tests::field(), 1.0);
    let grid = &tactics.world.grid;
    let regions = tactics.regions();
    let at_a = Vec3::new(20.0, 0.0, 20.0);
    let r_a = regions.of(grid.locate(at_a, 3.0).unwrap());
    let nbr = regions
        .out(r_a)
        .iter()
        .map(|&(n, _)| n)
        .find(|&n| n != r_a)
        .expect("neighbor region on field");

    let mut field = RegionField::default();
    let friendlies = [at_a];
    let fresh_track = [(5, at_a, 1_000)];
    let losses = [Loss { at: at_a, time: 1_000, spawner: None }];
    let hits = [(at_a, 1_000)];
    field.update(&tactics, 1_000, &friendlies, &fresh_track, &losses, &hits);

    // Loss (1.5) + heavy hit (0.9) + fresh Track::own (0.6) = 3.0; neighbor bleed: 0.5 + 0.3 + 0.2 = 1.0.
    assert!((field.region_danger(r_a) - 3.0).abs() < 1e-4, "{}", field.region_danger(r_a));
    assert!((field.region_danger(nbr) - 1.0).abs() < 1e-4, "{}", field.region_danger(nbr));
    assert!((field.friendly_presence[r_a as usize] - 1.0).abs() < 1e-4);
    assert!((field.friendly_presence[nbr as usize] - 0.35).abs() < 1e-4);
    assert!((field.weak_side_score(r_a) - 2.5).abs() < 1e-4);

    // 400 ms later, same enemy track is throttled (< 1_000 ms interval) and loss/hit are not double-counted;
    // exponential decay applies cleanly over 400 ms.
    let dt_400 = 0.5_f32.powf(0.4 / REGION_DANGER_HALF_LIFE_S);
    field.update(&tactics, 1_400, &[], &[(5, at_a, 1_400)], &losses, &hits);
    assert!((field.region_danger(r_a) - 3.0 * dt_400).abs() < 1e-4, "{}", field.region_danger(r_a));
    assert_eq!(field.friendly_presence[r_a as usize], 0.0, "presence rebuilt each tick");

    // At +20 s (half-life) with stale track (> 12 s): enemy_danger halves and enemy_presence clears.
    let before_decay = field.region_danger(r_a);
    field.update(&tactics, 21_400, &[], &[(5, at_a, 1_400)], &losses, &hits);
    assert!((field.region_danger(r_a) - before_decay * 0.5).abs() < 1e-3, "{} vs {}", field.region_danger(r_a), before_decay * 0.5);
    assert_eq!(field.enemy_presence[r_a as usize], 0.0);
}

#[test]
fn has_stolen_carrier_ignores_neutral_spawner_batteries_and_dead_thieves() {
    let mut view = battery_view(vec![
        BatteryState::Carried(Some(1)), // battery 0: neutral spawner pickup by enemy 1
        BatteryState::Free(Vec3::new(10.0, 0.0, 10.0)), // battery 1: not yet stolen
    ]);
    let mut team = TeamKnowledge::default();
    // Even if we saw enemy 1 carrying neutral battery 0, it is NOT a stolen carrier.
    team.carriers.carriers_seen.push(CarrierSeen { who: 1, battery: 0, at: Vec3::new(30.0, 0.0, 30.0), time: 9_000 });
    assert!(!team.has_stolen_carrier(&view, Side::FIRST));

    // Theft of battery 1 from our container while still carried by living enemy 1 -> true.
    team.stolen.thefts.push(Theft {
        battery: 1,
        at: Vec3::new(12.0, 0.0, 30.0),
        time: 9_500,
        thief: Some(1),
    });
    view.batteries[1] = BatteryState::Carried(Some(1));
    assert!(team.has_stolen_carrier(&view, Side::FIRST));

    // Enemy 1 died or battery carried by our teammate 0 or dropped -> false.
    view.places[1].alive = false;
    assert!(!team.has_stolen_carrier(&view, Side::FIRST));
    view.batteries[1] = BatteryState::Carried(Some(0));
    assert!(!team.has_stolen_carrier(&view, Side::FIRST));
    view.batteries[1] = BatteryState::Free(Vec3::new(20.0, 0.0, 20.0));
    assert!(!team.has_stolen_carrier(&view, Side::FIRST));
    // Unattributed enemy carrier on a known theft -> true.
    view.batteries[1] = BatteryState::Carried(None);
    assert!(team.has_stolen_carrier(&view, Side::FIRST));
}

#[test]
fn flushed_zones_keeps_four_slots_respects_post_blast_window_and_expires() {
    let mut team = TeamKnowledge::default();
    let blast = 10_000;
    let a = Vec3::new(10.0, 0.0, 10.0);
    let b = Vec3::new(30.0, 0.0, 10.0);
    let c = Vec3::new(50.0, 0.0, 10.0);
    let d = Vec3::new(70.0, 0.0, 10.0);
    let e = Vec3::new(90.0, 0.0, 10.0);

    team.note_flushed_zone(a, blast);
    // Never before detonation + safety margin; active inside [blast + SAFETY, blast + POST_BLAST).
    assert!(!team.zone_flushed(a, blast, 15.0));
    assert!(!team.zone_flushed(a, blast + super::super::threat::FLUSH_SAFETY_MS - 1, 15.0));
    assert!(team.zone_flushed(a, blast + super::super::threat::FLUSH_SAFETY_MS, 15.0));
    assert!(team.zone_flushed(a + Vec3::new(8.0, 0.0, 0.0), blast + 1_000, 15.0));
    assert!(!team.zone_flushed(b, blast + 1_000, 15.0));
    assert!(!team.zone_flushed(a, blast + super::super::threat::FLUSH_POST_BLAST_MS, 15.0));

    // Fill remaining 3 slots and push a 5th zone -> earliest-expiring (a) gets overwritten.
    team.note_flushed_zone(b, blast + 500);
    team.note_flushed_zone(c, blast + 600);
    team.note_flushed_zone(d, blast + 700);
    team.note_flushed_zone(e, blast + 800);
    assert!(!team.zone_flushed(a, blast + 1_500, 5.0), "5th zone evicts earliest-expiring slot");
    for &z in &[b, c, d, e] {
        assert!(team.zone_flushed(z, blast + 1_500, 5.0));
    }
    team.forget_old(blast + super::super::threat::FLUSH_POST_BLAST_MS + 1_000);
    assert_eq!(team.combat.flushed_zones, [(Vec3::ZERO, 0, 0); 4]);
}

#[test]
fn vulnerable_cues_respect_callout_delay_expiry_and_forget() {
    let mut team = TeamKnowledge::default();
    let at = Vec3::new(40.0, 0.0, 25.0);
    team.note_vulnerable(
        VulnerableCue {
            who: 7,
            at,
            kind: VulnerableKind::PinPull,
            ready_at: 2_300,
            until: 3_500,
        },
        2_000,
    );
    // Fair callout delay: invisible before ready_at, active in [ready_at, until), gone at until.
    assert!(team.vulnerable_for(7, 2_250).is_none());
    assert_eq!(team.vulnerable_for(7, 2_300).map(|c| c.kind), Some(VulnerableKind::PinPull));
    assert!(team.nearest_vulnerable(at + Vec3::new(5.0, 0.0, 0.0), 2_400, 10.0).is_some());
    assert!(team.nearest_vulnerable(at + Vec3::new(15.0, 0.0, 0.0), 2_400, 10.0).is_none());
    assert!(team.vulnerable_for(7, 3_500).is_none());

    // `forget_callouts` clears the cue on disconnect/death.
    team.note_vulnerable(
        VulnerableCue {
            who: 8,
            at,
            kind: VulnerableKind::Reload,
            ready_at: 3_000,
            until: 5_500,
        },
        3_000,
    );
    team.forget_callouts(8);
    assert!(team.vulnerable_for(8, 3_100).is_none());
}

/// Catch the Artifact's carrier: his dot is everyone's but his own, from the HUD, on his place; nobody's while the artefact lies, he is
/// dead, or in a match of two teams. It makes a track that is no sense's and no sight, whatever its age.
#[test]
fn the_artefacts_carrier_is_known_to_all_by_his_dot_and_never_seen_by_it() {
    let tactics = super::super::tactics::Tactics::new(super::super::tactics::tests::field(), 1.0);
    let at = Vec3::new(30.0, 0.0, 12.0);
    let body = |place, feet| PlaceView::for_test(place, Side::Lone(place), feet);
    let held = |artefact| Standing::Lone(LoneShown::catch_for_test(artefact, &[]));
    let dot_of = |view: &MatchView, reader: Place| {
        let (mut team, me) = (TeamKnowledge::default(), &view.places[reader]);
        team.mark(me.side, view.artefact(), view, view.clock);
        team.carrier_dot(view, me, &tactics, &[], |_| false, |_| 0)
    };
    let mut view = MatchView { standing: held(Some(ArtefactOnMap::Carried { by: 2 })), ..MatchView::for_test(9_000, vec![body(0, Vec3::ZERO), body(1, Vec3::ZERO), body(2, at)]) };
    let dot = dot_of(&view, 0).expect("a dot");
    assert_eq!((dot.who, dot.at, dot.time, dot.source, dot.busy), (2, at, 9_000, Source::Hud, false));
    assert_eq!(dot_of(&view, 2), None, "his own arrow");
    let mut memory = Memory::default();
    for now in (9_000..12_000).step_by(300) {
        memory.update(&[Percept { time: now, ..dot }], now, |_| 0, 3_000, 20_000);
        assert_eq!(memory.seen(2, now, now), None);
    }
    let track = memory.tracks()[0];
    assert_eq!((track.at, track.source, track.own, track.last_seen), (at, Source::Hud, None, None));
    view.places[2].alive = false;
    assert_eq!(dot_of(&view, 0), None, "he drops it");
    view.places[2].alive = true;
    for standing in [held(None), held(Some(ArtefactOnMap::Lying { at, until: 60_000, take: TakeRule::for_test() })), Standing::Lone(LoneShown::Kills { to_win: 30 })] {
        view.standing = standing;
        assert_eq!(dot_of(&view, 0), None, "{:?}", view.standing);
    }
    let teams = MatchView::for_test(9_000, vec![PlaceView::for_test(0, Side::FIRST, at), PlaceView::for_test(1, Side::SECOND, at)]);
    assert_eq!(dot_of(&teams, 0), None);
}

/// A side of single players on a field with a deck 3 m up and a ramp to it, and the man with the artefact, whose dot it reads.
struct Dot {
    tactics: super::super::tactics::Tactics,
    team: TeamKnowledge,
}

impl Dot {
    const HE: Place = 1;

    /// He took the artefact at `taken`, if a world showed it lying.
    fn new(taken: Option<Vec3>) -> Self {
        use super::super::body::tests::floor;
        use super::super::tactics::Tactics;
        use super::super::tactics::tests::field_with_solids;
        let ramp = |a, b, c| mapdata::Triangle { v: [a, b, c], walker: mapdata::WalkerBehaviour::BySlope };
        let (up, down) = (|z| Vec3::new(20.0, 3.0, z), |z| Vec3::new(30.0, 0.0, z));
        let mut solids = floor(10.0, 14.0, 20.0, 24.0, 3.0).to_vec();
        solids.extend([ramp(up(16.0), up(22.0), down(22.0)), ramp(up(16.0), down(22.0), down(16.0))]);
        let mut dot = Self { tactics: Tactics::new(field_with_solids(&solids, |_| {}), 1.0), team: TeamKnowledge::default() };
        let before = taken.map(|at| ArtefactOnMap::Lying { at, until: 60_000, take: TakeRule::for_test() });
        dot.team.mark(Side::Lone(0), before, &Self::view(0, 15.0), 0);
        dot
    }

    /// He is at `x`, at a height of his no floor is near: the guess would show it if it were read.
    fn view(time: u32, x: f32) -> MatchView {
        let body = |place, feet| PlaceView::for_test(place, Side::Lone(place), feet);
        let places = vec![body(0, Vec3::new(5.0, 0.0, 35.0)), body(Self::HE, Vec3::new(x, 7.0, 19.0))];
        let standing = Standing::Lone(LoneShown::catch_for_test(Some(ArtefactOnMap::Carried { by: Self::HE }), &[]));
        MatchView { standing, ..MatchView::for_test(time, places) }
    }

    /// The height a think at `time` has him at, with his dot at `x`: what it `sensed` of him and the heights it has `in_sight`. It takes
    /// 300 ms to notice him.
    fn read(&mut self, time: u32, x: f32, sensed: Option<(Source, f32)>, in_sight: impl Fn(f32) -> bool) -> f32 {
        let view = Self::view(time, x);
        let sensed = sensed.map(|(source, y)| Percept { who: Self::HE, at: Vec3::new(x, y, 19.0), error_m: 0.0, time, source, busy: false });
        let dot = self.team.carrier_dot(&view, &view.places[0], &self.tactics, sensed.as_slice(), |at| in_sight(at.y), |_| 300);
        let at = dot.expect("a dot").at;
        assert_eq!((at.x, at.z), (x, 19.0));
        at.y
    }

    /// The same looks from `from` ms on, one every 200 ms, `looks` of them: the last height.
    fn look_on(&mut self, from: u32, looks: u32, in_sight: impl Fn(f32) -> bool) -> f32 {
        (0..looks).map(|k| self.read(from + 200 * k, 15.0, None, &in_sight)).last().expect("a look")
    }
}

/// A height within a hand of another.
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.15
}

const fn never(_: f32) -> bool {
    false
}

/// The map is flat, so the floor of a dot is the side's guess: the height the artefact was taken at, with none known the lowest; the one
/// he was sensed on; up and down the ramp with his dot from there. His own height is never read.
#[test]
fn the_floor_of_a_dot_is_the_sides_own_guess() {
    assert!(near(Dot::new(None).read(0, 15.0, None, never), 0.0), "the lowest first");
    assert!(near(Dot::new(Some(Vec3::new(15.0, 3.1, 19.0))).read(0, 15.0, None, never), 3.0), "where he took it");
    let mut dot = Dot::new(None);
    assert!(near(dot.read(0, 15.0, Some((Source::Seen, 3.0)), never), 3.0));
    let xs = [15.0, 19.0, 21.5, 24.0, 26.5, 29.0, 33.0, 15.0];
    let heights = xs.map(|x| dot.read(2_000, x, None, never));
    let on_the_way = |x: f32| (3.0 - 0.3 * (x - 20.0)).clamp(0.0, 3.0);
    for (height, want) in heights.iter().zip([3.0, 3.0, on_the_way(21.5), on_the_way(24.0), on_the_way(26.5), on_the_way(29.0), 0.0, 0.0]) {
        assert!((height - want).abs() < 0.3, "{heights:?}");
    }
    // Over no floor at all: where it last had him.
    assert_eq!(dot.read(3_000, 200.0, None, never), heights[7]);
}

/// A floor is empty once the side's bot has had it in sight for as long as it takes to notice a man there; then he is taken to be on the
/// next. The look counts from its own beginning, and a sound of his from the empty floor brings him back there.
#[test]
fn a_floor_in_sight_without_him_gives_way_to_the_next() {
    let ground = |height: f32| height < 1.0;
    let mut dot = Dot::new(Some(Vec3::new(15.0, 0.1, 19.0)));
    assert!(near(dot.look_on(1_000, 2, ground), 0.0), "200 ms");
    // It looks away and back: from the beginning.
    assert!(near(dot.look_on(1_400, 1, never), 0.0));
    assert!(near(dot.look_on(1_600, 2, ground), 0.0), "200 ms again");
    assert!(near(dot.look_on(2_000, 1, ground), 3.0), "400 ms");
    assert!(near(dot.look_on(2_200, 1, never), 3.0), "it keeps that in mind");
    assert!(near(dot.read(2_400, 15.0, Some((Source::Heard, 0.0)), ground), 0.0));
    assert!(near(dot.look_on(2_600, 2, ground), 0.0), "and looks anew");
    // Both in sight without him: the one after the other, and none is shut for good.
    let mut both = Dot::new(None);
    let heights: Vec<f32> = (0..8).map(|k| both.look_on(1_000 + 200 * k, 1, |_| true)).collect();
    assert!(near(heights[1], 0.0) && near(heights[2], 3.0), "{heights:?}");
}

/// One look past the crate he sits behind does not shut his floor for as long as he stays: it is looked at again after 15 s.
#[test]
fn a_floor_seen_empty_is_forgotten_after_a_while() {
    let ground = |height: f32| height < 1.0;
    let mut dot = Dot::new(None);
    assert!(near(dot.look_on(1_000, 3, ground), 3.0));
    // Nobody up there either, which is seen later; so the ground is the first to come back.
    assert!(near(dot.look_on(9_000, 3, |_| true), 3.0), "both are empty: where it had him last");
    assert!(near(dot.look_on(16_200, 1, never), 3.0), "14.8 s");
    assert!(near(dot.look_on(16_400, 1, never), 0.0), "15 s");
}
