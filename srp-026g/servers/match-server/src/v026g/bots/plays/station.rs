//! Timed batteries (mode 3) only: be at a charging station when its
//! battery comes. In mode 3 the batteries are not lying about at the
//! start: battery `k` comes `k` periods (60 s) after the start, give or
//! take 10 s, by one of the 2-3 stations in play, which the minimap shows
//! (`docs/notes/rules_and_score.md`). The bots know what a player sees:
//! the stations in play (`MatchView::stations_in_play`) and the clock and
//! the messages so far (`MatchView::battery_clock`, the rule's marks),
//! never the rule's own due time. The players' worlds say what pays
//! there: fights 6-20 m from a station go best, and lives that keep moving
//! bring the most (0.60 batteries a life against 0.00 for those holding in
//! the enemy third), so this is a short wait at a station, not a hold.
//!
//! Steps: a spot 6-20 m from the station with a sight line to it (higher
//! ground preferred), there before the battery is due, crouched and
//! looking at the station until its message comes. Then a waiter at its
//! spot looks whether the battery came to its station (one on its way
//! goes on to its spot and looks there); if it did, it covers
//! the take from its spot as a mate would (facing the way an
//! enemy comes, not the battery) until a mate carries it out of the
//! station's reach, `cover_s` passes, a fight comes to it or the taker
//! falls; else the commander picks again (the new battery makes
//! `collect` the best play for the nearest bot). Two bots a station at
//! most (two slots).

use super::{
    Candidate, Ctx, Family, Has, Intent, Look, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Vec3, considerations,
};
use crate::v026g::bots::curve::{Consideration, Curve, Input};
use crate::v026g::bots::objective::ObjectiveClock;
use crate::v026g::bots::tactics::SpotQuery;

super::num::numbers! { Station {
    SPOT_MIN_M = 6.0,
    SPOT_MAX_M = 20.0,
    /// Offered this long before the battery is due, seconds.
    AHEAD_S = 25.0,
    /// Kept on this long past the mark's give with no battery come, seconds.
    AFTER_S = 4.0,
    /// Once the mark has passed (the battery overdue), a new wait only at a station this near, m: a player does not
    /// start a long walk for a battery that may come any second, he waits near one or does something else.
    OVERDUE_NEAR_M = 25.0,
    GIVE_UP_S = 60.0,
    /// At its spot when its battery came: this long to see whether the battery is at its station, seconds (the message
    /// names no place; the sight of it takes a moment).
    LOOK_S = 2.0,
    /// A battery come to its station: it covers the take from its spot at most this long, seconds.
    COVER_S = 10.0,
    /// On its way when the battery came, it covers the take from this near its station, m (farther, the take is over before
    /// it gets there).
    COVER_FROM_M = 40.0,
}}

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Objective,
        considerations: vec![
            considerations::near(150.0),
            considerations::health_above(0.3),
            considerations::modifier(Input::ObjectiveUrgency, 0.6),
            Consideration::new(Input::FriendsNearTarget, 0.0, 3.0, Curve::Linear).inverted(),
        ],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Station,
    family: Family::None,
    seeks_fight: false,
    holds_angle: false,
    takes_post: false,
    keeps_alive: false,
    attacks_container: false,
    needs: Has::Base,
    tuning,
    numbers: NUMBERS,
};

/// The next battery's mark: its match ms, and seconds until it and its give; `None` outside mode 3, before the rule
/// started or once every battery came.
fn due(cx: &Ctx) -> Option<(u32, f32, f32)> {
    match cx.view.objective().clock(cx.view) {
        ObjectiveClock::Next { at_ms, give_ms } => {
            Some((at_ms, at_ms as f32 / 1000.0 - cx.now as f32 / 1000.0, give_ms as f32 / 1000.0))
        }
        ObjectiveClock::Never | ObjectiveClock::Awaited => None,
    }
}

/// Whether the minimap shows `station` (by index in the map's stations) as in play; every station when the server
/// could not draw them.
fn in_play(cx: &Ctx, station: usize) -> bool {
    cx.view.stations_in_play.is_none_or(|stations| stations.has(station))
}

/// Whether the battery is late: `due` seconds to its mark with `give` seconds of give, past the give and `after_s` more with
/// no message. The play ends there (`step`) and is not offered again until the clock moves (`candidates`): offered, every
/// bot near a station would take it and end it at once, tick after tick.
fn late(cx: &Ctx, due: f32, give: f32) -> bool {
    due < -(give + cx.num(n::AFTER_S))
}

/// The batteries the team knew lying when a wait last looked, before its battery's message (by battery number, the first
/// 64): a battery lying now and not among them is the one that came. An old battery lying by this station or another is
/// none of the news.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct KnownLying(u64);

impl KnownLying {
    /// The batteries the team knows lying now ([`Ctx::battery_lying`]).
    fn now(cx: &Ctx) -> Self {
        Self((0..cx.view.batteries.len().min(64)).filter(|&battery| cx.battery_lying(battery).is_some()).fold(0, |bits, battery| bits | 1 << battery))
    }

    fn has(self, battery: usize) -> bool {
        battery < 64 && self.0 & (1 << battery) != 0
    }
}

/// A battery the team knows lying within the spots' reach of `station` (`spot_max_m`) that it did not know lying `before`
/// the message: the battery that came, at this station.
fn lying_by(cx: &Ctx, station: Vec3, before: KnownLying) -> Option<usize> {
    let reach = cx.num(n::SPOT_MAX_M);
    (0..cx.view.batteries.len())
        .filter(|&battery| !before.has(battery))
        .find(|&battery| cx.battery_lying(battery).is_some_and(|at| at.distance_xz(station) <= reach))
}

/// Whether the team knows a battery lying out of `station`'s reach that it did not know lying `before` the message: the
/// battery that came, at another station.
fn came_elsewhere(cx: &Ctx, station: Vec3, before: KnownLying) -> bool {
    let reach = cx.num(n::SPOT_MAX_M);
    (0..cx.view.batteries.len())
        .filter(|&battery| !before.has(battery))
        .any(|battery| cx.battery_lying(battery).is_some_and(|at| at.distance_xz(station) > reach))
}

/// The mate carrying `battery`, if one does (the HUD shows a mate's carry).
fn mate_carrying(cx: &Ctx, battery: usize) -> Option<Vec3> {
    cx.view
        .mates_of(cx.me.scope())
        .find(|p| p.place != cx.me.place && p.carried.battery() == Some(battery))
        .map(|p| p.feet)
}

/// Whether a cover ends for a fight: an enemy in sight now, or a hit taken since the cover began (`since`, match ms). The
/// fight's own rules take over.
fn fight_came(cx: &Ctx, since: u32) -> bool {
    !cx.memory.all_seen(cx.now, cx.view.clock).is_empty() || cx.bot.hit.is_some_and(|hit| hit.at >= since)
}

/// Where a coverer looks: the way an enemy comes to the take. The nearest enemy it knows of, else past the station away
/// from its own team (its mates' middle, or its own spot with none alive), at the station's height.
fn watch_point(cx: &Ctx, station: Vec3, spot: Vec3) -> Vec3 {
    if let Some(track) = cx.threats().first() {
        return track.at;
    }
    let mates: Vec<Vec3> = cx.view.mates_of(cx.me.scope()).filter(|p| p.place != cx.me.place).map(|p| p.feet).collect();
    let ours = if mates.is_empty() {
        spot
    } else {
        mates.iter().fold(Vec3::ZERO, |sum, &at| sum + at) * (1.0 / mates.len() as f32)
    };
    let away = Vec3::new(station.x - ours.x, 0.0, station.z - ours.z);
    let length = away.length();
    if length < 1.0 {
        return station;
    }
    station + away * (15.0 / length)
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    let running = matches!(cx.bot.current, Some((PlayKind::Station, ..)));
    if cx.view.objective().carries(cx.me) {
        return;
    }
    // A running wait whose battery came (a message since it began, or no mark left): it looks, covers the take or ends at
    // its own station; another station's wait is the next mark's, for the commander to give afresh.
    let own = match cx.bot.current {
        Some((PlayKind::Station, TargetRef::Point(at), since))
            if due(cx).is_none() || cx.team.loose.announced.is_some_and(|announced| announced.at > since) =>
        {
            Some(at)
        }
        _ => None,
    };
    // Once the last battery came there is no mark: a running wait stays offered, and its step ends it (it looks whether
    // the battery came to its station, and covers the take if it did).
    let due = match due(cx) {
        Some((_, due, give)) => {
            if late(cx, due, give) || (!running && due > cx.num(n::AHEAD_S)) {
                return;
            }
            Some(due)
        }
        None if running => None,
        None => return,
    };
    let overdue_far = |at: Vec3| {
        !running && due.is_some_and(|due| due < 0.0) && cx.me.feet.distance_xz(at) > cx.num(n::OVERDUE_NEAR_M)
    };
    for (index, at) in cx.tactics.world.map.stations.iter().map(|s| s.position).enumerate() {
        if !in_play(cx, index)
            || own.is_some_and(|own| own != at)
            || overdue_far(at)
            || (!cx.tactics.fine_goal(at, cx.now, None) && !cx.tactics.fine_goal(at, cx.now, cx.bot.map_side))
        {
            continue;
        }
        for k in 0..2 {
            out.extend(cx.candidate(
                PlayKind::Station,
                TargetRef::Point(at),
                Some(index as u32 * 2 + k),
            ));
        }
    }
}

/// Where it waits, and the mark of the battery it waits for (match ms): a later mark means that battery came.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    Going { spot: Vec3, mark: u32, before: KnownLying },
    Waiting { spot: Vec3, mark: u32, before: KnownLying },
    /// Its battery came while it was on its way: on to the spot to see whether the battery is at this station. The
    /// message names no place and a new battery is on no HUD until spotted (`victory_item_core::insert` 0x300900 leaves
    /// the team mask +1A4h, which only `set_spotted` 0x301C40 sets), so a player on his way goes on and looks.
    Looking { spot: Vec3, before: KnownLying },
    /// At its spot when its battery came, or come there after it (match ms `since`): it looks whether the battery is at its
    /// station.
    Glancing { spot: Vec3, since: u32, before: KnownLying },
    /// Its battery came to its station: it covers the take from its spot since `since` (match ms), facing the way an
    /// enemy comes, until a mate carries the battery out of reach.
    Covering { spot: Vec3, battery: usize, since: u32, take: Take },
}

/// The battery a waiter covers: lying by the station, or carried by a mate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Take {
    Lying,
    Carried,
}

pub(super) fn start(target: TargetRef, cx: &Ctx, rng: &mut Rng) -> State {
    let station = cx.point_of(target).unwrap_or(cx.me.feet);
    let query = SpotQuery {
        sight_to: Some(station),
        prefer_high: 0.3,
        side: cx.bot.map_side,
        ..SpotQuery::ring(
            station,
            cx.num(n::SPOT_MIN_M),
            cx.num(n::SPOT_MAX_M),
        )
    };
    let spots = cx.tactics.spots(&query, cx.now, 3, rng);
    let spot = if spots.is_empty() {
        station
    } else {
        spots[rng.below(spots.len())].at
    };
    State::Going { spot, mark: due(cx).map_or(0, |(mark, _, _)| mark), before: KnownLying::now(cx) }
}

pub(super) fn step(state: &mut State, target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let Some(station) = cx.point_of(target) else {
        return Step::Failed("no such station");
    };
    if let Some((_, _, started)) = cx.bot.current
        && cx.now > started + (cx.num(n::GIVE_UP_S) * 1000.0) as u32
    {
        return Step::Done("waited long enough");
    }
    let (spot, mark, before) = match *state {
        State::Looking { spot, before } => {
            // The battery it goes to look for is known by its station (a mate saw it, or it does): it covers the take from
            // its spot, or, too far to, is done. Known at another station: done.
            if let Some(battery) = lying_by(cx, station, before) {
                if cx.me.feet.distance_xz(station) > cx.num(n::COVER_FROM_M) {
                    return Step::Done("the battery came and is seen");
                }
                *state = State::Covering { spot, battery, since: cx.now, take: Take::Lying };
                return cover(spot, station, cx);
            }
            if came_elsewhere(cx, station, before) {
                return Step::Done("the battery came");
            }
            // At its spot: it looks there, as a waiter does at the message.
            if cx.me.feet.distance_xz(spot) < 1.5 {
                return glance(state, station, spot, cx.now, before, cx);
            }
            return Step::Continue(Intent::to(spot, cx.pace_toward(spot)).within(1.0));
        }
        State::Glancing { spot, since, before } => return glance(state, station, spot, since, before, cx),
        State::Covering { spot, battery, since, take } => {
            if cx.now >= since + (cx.num(n::COVER_S) * 1000.0) as u32 {
                return Step::Done("covered the take");
            }
            if fight_came(cx, since) {
                return Step::Done("an enemy came");
            }
            let reach = cx.num(n::SPOT_MAX_M);
            if let Some(carrier) = mate_carrying(cx, battery) {
                if carrier.distance_xz(station) > reach {
                    return Step::Done("the take left the station");
                }
                *state = State::Covering { spot, battery, since, take: Take::Carried };
                return cover(spot, station, cx);
            }
            // Its taker fell with it, or an enemy has it: the commander picks again (a coverer may take it).
            if take == Take::Carried {
                return Step::Done("the taker lost the battery");
            }
            if !cx.battery_lying(battery).is_some_and(|at| at.distance_xz(station) <= reach) {
                return Step::Done("the battery left the station");
            }
            return cover(spot, station, cx);
        }
        State::Going { spot, mark, before } | State::Waiting { spot, mark, before } => (spot, mark, before),
    };
    // The battery came (its message: the next mark is later). At the spot, it looks whether it came to its station, and
    // covers the take if it did. On its way, it goes on to look.
    let Some((_, due, give)) = due(cx).filter(|&(now_mark, _, _)| now_mark == mark) else {
        if let State::Going { .. } = state {
            *state = State::Looking { spot, before };
            return Step::Continue(Intent::to(spot, cx.pace_toward(spot)).within(1.0));
        }
        return glance(state, station, spot, cx.now, before, cx);
    };
    // Past the mark's give and a little more, and no message: wait no longer.
    if late(cx, due, give) {
        return Step::Done("the battery is late");
    }
    // No message yet: what the team knows lying now is old by the message.
    let before = KnownLying::now(cx);
    if matches!(state, State::Going { .. }) {
        *state = if cx.me.feet.distance_xz(spot) < 1.5 {
            State::Waiting { spot, mark, before }
        } else {
            State::Going { spot, mark, before }
        };
        return Step::Continue(Intent::to(spot, cx.pace_toward(spot)).within(1.0));
    }
    *state = State::Waiting { spot, mark, before };
    Step::Continue(Intent::stay().crouched().looking(Look::At(station)))
}

/// At its spot since `since` (match ms: its battery's message, or its coming there after it): it looks whether the battery
/// lies by its station, and covers the take if it does (`state` to [`State::Covering`]); a battery seen at another station,
/// or none seen in `look_s`, ends the wait. Else it goes on looking (`state` [`State::Glancing`]). `before`: the batteries
/// known lying before the message, none of them the news.
fn glance(state: &mut State, station: Vec3, spot: Vec3, since: u32, before: KnownLying, cx: &Ctx) -> Step {
    if fight_came(cx, since) {
        return Step::Done("an enemy came");
    }
    if let Some(battery) = lying_by(cx, station, before) {
        *state = State::Covering { spot, battery, since: cx.now, take: Take::Lying };
        return cover(spot, station, cx);
    }
    if came_elsewhere(cx, station, before) {
        return Step::Done("the battery came");
    }
    if cx.now >= since + (cx.num(n::LOOK_S) * 1000.0) as u32 {
        return Step::Done("the battery came elsewhere");
    }
    *state = State::Glancing { spot, since, before };
    Step::Continue(Intent::stay().crouched().looking(Look::At(station)))
}

/// Covering the take: at its spot as it waited (crouched), or on its way there, facing the way an enemy comes
/// ([`watch_point`]).
fn cover(spot: Vec3, station: Vec3, cx: &Ctx) -> Step {
    let watch = Look::At(watch_point(cx, station, spot));
    if cx.me.feet.distance_xz(spot) >= 1.5 {
        return Step::Continue(Intent::to(spot, cx.pace_toward(spot)).within(1.0).looking(watch));
    }
    Step::Continue(Intent::stay().crouched().looking(watch))
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::objective::{Mode, TeamMode};

    /// The next battery's mark `ms` from now (a rule started now with a period of `ms`, 1 s give).
    fn due_in(s: &mut Scenario, ms: u32) {
        s.view.battery_clock = Some(crate::v026g::bots::view::BatteryClock {
            start: s.view.clock,
            every_ms: ms,
            give_ms: 1_000,
            placed: 0,
            total: 10,
        });
    }

    fn with_station(s: &mut Scenario) {
        let world = crate::v026g::bots::tactics::tests::field_with(|map| {
            map.stations = vec![mapdata::project::Station::at(Vec3::new(40.0, 0.0, 35.0))];
        });
        s.tactics = crate::v026g::bots::tactics::Tactics::new(world, 1.0);
    }

    #[test]
    fn a_station_is_contested_in_timed_batteries_only_when_a_battery_is_due() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TimedBatteries));
        with_station(&mut s);
        s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
        // Not due yet: no.
        due_in(&mut s, 50_000);
        assert!(s.candidates(0).iter().all(|c| c.kind != PlayKind::Station));
        // Due in 15 s: the best play.
        due_in(&mut s, 15_000);
        let best = s.candidates(0);
        assert_eq!(best[0].kind, PlayKind::Station, "{best:#?}");
        // A station the minimap does not show is never waited at.
        s.view.stations_in_play = Some(crate::v026g::bots::view::StationsInPlay::of(&[false]));
        assert!(s.candidates(0).iter().all(|c| c.kind != PlayKind::Station));
        s.view.stations_in_play = Some(crate::v026g::bots::view::StationsInPlay::of(&[true]));
        assert_eq!(s.candidates(0)[0].kind, PlayKind::Station);
        // The mark passed 3 s ago (a 10 s give): no new wait from 30 m off; from 10 m, yes. The control: from 30 m off with the
        // battery not due yet, a wait is offered.
        s.bot(0, 0, Vec3::new(10.0, 0.0, 30.0));
        assert_eq!(s.candidates(0)[0].kind, PlayKind::Station, "30 m off, the battery due in 15 s");
        s.view.battery_clock = Some(crate::v026g::bots::view::BatteryClock {
            start: s.view.clock - 63_000,
            every_ms: 60_000,
            give_ms: 10_000,
            placed: 0,
            total: 10,
        });
        assert!(s.candidates(0).iter().all(|c| c.kind != PlayKind::Station));
        s.bot(0, 0, Vec3::new(31.0, 0.0, 33.0));
        assert_eq!(s.candidates(0)[0].kind, PlayKind::Station);
        s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
        due_in(&mut s, 15_000);
        // The plain battery mode has no stations to wait at.
        s.view.mode = Mode::Teams(TeamMode::Batteries);
        assert!(s.candidates(0).iter().all(|c| c.kind != PlayKind::Station));
    }

    #[test]
    fn it_waits_by_the_station_and_is_done_once_the_battery_came() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TimedBatteries));
        with_station(&mut s);
        s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
        due_in(&mut s, 12_000);
        let target = TargetRef::Point(Vec3::new(40.0, 0.0, 35.0));
        let steps = s.run(0, PlayKind::Station, target, 80, 300, 3.5);
        let waited = steps
            .iter()
            .filter(|s| matches!(s, Step::Continue(i) if i.go == Go::Stay && matches!(i.look, Look::At(_))))
            .count();
        assert!(waited > 5, "{steps:?}");
        let d = s.view.places[0]
            .feet
            .distance_xz(Vec3::new(40.0, 0.0, 35.0));
        assert!((5.0..=21.0).contains(&d), "{d}");
        // No message by the mark plus its give and 4 s: it waits no longer.
        assert_eq!(steps.last(), Some(&Step::Done("the battery is late")));
    }

    #[test]
    fn the_message_of_its_battery_ends_the_wait_once_it_sees_the_station() {
        let fresh = || {
            let mut s = Scenario::field(Mode::Teams(TeamMode::TimedBatteries));
            with_station(&mut s);
            s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
            due_in(&mut s, 12_000);
            s
        };
        let came = |s: &mut Scenario| {
            // The battery came 8 s early, before the mark: the next mark is a period on.
            s.view.clock += 4_000;
            if let Some(clock) = s.view.battery_clock.as_mut() {
                clock.placed = 1;
            }
        };
        let target = TargetRef::Point(Vec3::new(40.0, 0.0, 35.0));
        let mut rng = crate::v026g::bots::rng::Rng::new(3);
        // On its way: the message names no place, so it goes on to its spot to look, and looks there as a waiter does
        // (`look_s`): nothing seen, done.
        let mut s = fresh();
        let mut state = start(target, &s.cx(0), &mut rng);
        assert!(matches!(step(&mut state, target, &s.cx(0), &mut rng), Step::Continue(_)));
        let State::Going { spot, mark, before } = state else { panic!("{state:?}") };
        came(&mut s);
        let goes = step(&mut state, target, &s.cx(0), &mut rng);
        assert!(matches!(goes, Step::Continue(Intent { go: Go::To { .. }, .. })), "{goes:?}");
        assert_eq!(state, State::Looking { spot, before });
        s.bot(0, 0, spot);
        assert!(matches!(step(&mut state, target, &s.cx(0), &mut rng), Step::Continue(Intent { go: Go::Stay, .. })));
        assert!(matches!(state, State::Glancing { .. }), "{state:?}");
        s.view.clock += 2_000;
        assert_eq!(step(&mut state, target, &s.cx(0), &mut rng), Step::Done("the battery came elsewhere"));
        // On its way to look, a mate sees the battery by the station: it goes on to its spot covering the take, facing
        // away from the battery; from farther than `cover_from_m`, done at once.
        let mut s = fresh();
        let mut looking = State::Looking { spot, before };
        came(&mut s);
        let lying = Vec3::new(41.0, 0.0, 36.0);
        s.view.batteries = vec![crate::v026g::bots::view::BatteryState::Free(lying)];
        s.team.set_battery(0, Some(crate::v026g::bots::know::KnownBattery { at: lying, time: s.view.clock, hud: false }));
        let covers = step(&mut looking, target, &s.cx(0), &mut rng);
        assert!(matches!(covers, Step::Continue(Intent { go: Go::To { .. }, look: Look::At(at), .. }) if at.distance_xz(lying) > 5.0), "{covers:?}");
        assert!(matches!(looking, State::Covering { battery: 0, take: Take::Lying, .. }), "{looking:?}");
        let mut looking = State::Looking { spot, before };
        s.bot(0, 0, Vec3::new(75.0, 0.0, 70.0));
        assert_eq!(step(&mut looking, target, &s.cx(0), &mut rng), Step::Done("the battery came and is seen"));
        // Waiting at its spot: it looks whether the battery came to its station; none seen there within `look_s`, done.
        let mut s = fresh();
        let mut waiting = State::Waiting { spot, mark, before };
        came(&mut s);
        let glance = step(&mut waiting, target, &s.cx(0), &mut rng);
        assert!(matches!(glance, Step::Continue(Intent { go: Go::Stay, .. })), "{glance:?}");
        assert!(matches!(waiting, State::Glancing { .. }), "{waiting:?}");
        s.view.clock += 2_000;
        assert_eq!(step(&mut waiting, target, &s.cx(0), &mut rng), Step::Done("the battery came elsewhere"));
    }

    /// The battery's mark `overdue_ms` ago (a 60 s period, 10 s give, none placed).
    fn overdue(s: &mut Scenario, overdue_ms: u32) {
        s.view.clock = s.view.clock.max(200_000);
        s.view.battery_clock = Some(crate::v026g::bots::view::BatteryClock {
            start: s.view.clock - 60_000 - overdue_ms,
            every_ms: 60_000,
            give_ms: 10_000,
            placed: 0,
            total: 10,
        });
    }

    /// A battery late past its give and `after_s` (10 + 4 s) with no message: no bot is offered a wait, not even 5 m from the
    /// station. The play ends there ("the battery is late"), so an offer would be taken and ended tick after tick.
    #[test]
    fn a_late_battery_offers_no_wait_even_by_the_station() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TimedBatteries));
        with_station(&mut s);
        s.bot(0, 0, Vec3::new(36.0, 0.0, 33.0));
        overdue(&mut s, 20_000);
        assert!(s.candidates(0).iter().all(|c| c.kind != PlayKind::Station), "{:#?}", s.candidates(0));
    }

    /// The cut-off is the step's own: 13.9 s past the mark (within 10 + 4 s) a wait 5 m off is offered; 14.1 s past it, none.
    #[test]
    fn the_late_cut_off_is_the_give_and_after_s() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TimedBatteries));
        with_station(&mut s);
        s.bot(0, 0, Vec3::new(36.0, 0.0, 33.0));
        overdue(&mut s, 13_900);
        assert_eq!(s.candidates(0)[0].kind, PlayKind::Station, "13.9 s past the mark");
        overdue(&mut s, 14_100);
        assert!(s.candidates(0).iter().all(|c| c.kind != PlayKind::Station), "14.1 s past the mark");
    }

    /// A waiter at its spot 13 m from the station (bot 0) and a mate (bot 1) west of it; the battery due in 12 s.
    fn waiter_and_mate() -> (Scenario, State, TargetRef) {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TimedBatteries));
        with_station(&mut s);
        let spot = Vec3::new(28.0, 0.0, 30.0);
        s.bot(0, 0, spot);
        s.bot(1, 0, Vec3::new(30.0, 0.0, 40.0));
        due_in(&mut s, 12_000);
        let mark = due(&s.cx(0)).map(|(mark, _, _)| mark).unwrap_or_default();
        let before = KnownLying::now(&s.cx(0));
        (s, State::Waiting { spot, mark, before }, TargetRef::Point(Vec3::new(40.0, 0.0, 35.0)))
    }

    /// Its battery's message (8 s before the mark), the battery lying at `at`.
    fn came_at(s: &mut Scenario, at: Vec3) {
        s.view.clock += 4_000;
        if let Some(clock) = s.view.battery_clock.as_mut() {
            clock.placed = 1;
        }
        s.view.batteries = vec![crate::v026g::bots::view::BatteryState::Free(at)];
    }

    /// The battery comes to its station: the waiter stays at its spot, crouched, facing away from its team past the station
    /// (no enemy known), not at the battery, and covers while a mate takes it and goes; the mate out of reach, it is done.
    #[test]
    fn a_waiter_covers_the_take_until_a_mate_carries_the_battery_out_of_reach() {
        let station = Vec3::new(40.0, 0.0, 35.0);
        let (mut s, mut state, target) = waiter_and_mate();
        let mut rng = crate::v026g::bots::rng::Rng::new(3);
        came_at(&mut s, Vec3::new(41.0, 0.0, 36.0));
        let Step::Continue(cover) = step(&mut state, target, &s.cx(0), &mut rng) else { panic!("{state:?}") };
        assert!(matches!(state, State::Covering { battery: 0, take: Take::Lying, .. }), "{state:?}");
        assert_eq!(cover.go, Go::Stay);
        let Look::At(watch) = cover.look else { panic!("{cover:?}") };
        // The mate is west and north of the station: the cover faces east and south of it.
        assert!(watch.x > station.x + 5.0 && watch.z < station.z, "{watch:?}");
        // The mate takes it by the station: it covers on.
        s.view.batteries = vec![crate::v026g::bots::view::BatteryState::Carried(Some(1))];
        let mate = s.bot(1, 0, Vec3::new(38.0, 0.0, 35.0));
        mate.carried = Carried::Battery(0);
        s.view.clock += 1_000;
        assert!(matches!(step(&mut state, target, &s.cx(0), &mut rng), Step::Continue(Intent { go: Go::Stay, .. })));
        assert!(matches!(state, State::Covering { take: Take::Carried, .. }), "{state:?}");
        // Out of the station's reach (20 m): done.
        s.view.places[1].feet = Vec3::new(15.0, 0.0, 35.0);
        s.view.clock += 1_000;
        assert_eq!(step(&mut state, target, &s.cx(0), &mut rng), Step::Done("the take left the station"));
        // A cover lasts `cover_s` at most, and a hit ends it (the fight's rules take over).
        let (mut s, mut state, target) = waiter_and_mate();
        came_at(&mut s, Vec3::new(41.0, 0.0, 36.0));
        assert!(matches!(step(&mut state, target, &s.cx(0), &mut rng), Step::Continue(_)));
        s.view.clock += 9_900;
        assert!(matches!(step(&mut state, target, &s.cx(0), &mut rng), Step::Continue(_)));
        s.view.clock += 100;
        assert_eq!(step(&mut state, target, &s.cx(0), &mut rng), Step::Done("covered the take"));
        let (mut s, mut state, target) = waiter_and_mate();
        came_at(&mut s, Vec3::new(41.0, 0.0, 36.0));
        assert!(matches!(step(&mut state, target, &s.cx(0), &mut rng), Step::Continue(_)));
        s.view.clock += 500;
        s.hit = Some(crate::v026g::bots::concede::Hit { shooter_at: station, from: Vec3::new(28.0, 0.0, 30.0), at: s.view.clock });
        assert_eq!(step(&mut state, target, &s.cx(0), &mut rng), Step::Done("an enemy came"));
    }

    /// The battery is seen at another station, out of reach: the wait ends at once, as with no cover.
    #[test]
    fn a_battery_seen_out_of_reach_ends_the_wait_at_once() {
        let (mut s, mut state, target) = waiter_and_mate();
        let mut rng = crate::v026g::bots::rng::Rng::new(3);
        came_at(&mut s, Vec3::new(5.0, 0.0, 5.0));
        assert_eq!(step(&mut state, target, &s.cx(0), &mut rng), Step::Done("the battery came"));
    }

    /// The taker falls with the battery still by the station: the cover ends and the commander picks again, the battery
    /// a Collect candidate of the coverer (it may be its new taker).
    #[test]
    fn the_takers_fall_ends_the_cover_and_the_battery_gets_a_new_taker() {
        let (mut s, mut state, target) = waiter_and_mate();
        let mut rng = crate::v026g::bots::rng::Rng::new(3);
        came_at(&mut s, Vec3::new(41.0, 0.0, 36.0));
        assert!(matches!(step(&mut state, target, &s.cx(0), &mut rng), Step::Continue(_)));
        s.view.batteries = vec![crate::v026g::bots::view::BatteryState::Carried(Some(1))];
        let mate = s.bot(1, 0, Vec3::new(39.0, 0.0, 36.0));
        mate.carried = Carried::Battery(0);
        s.view.clock += 1_000;
        assert!(matches!(step(&mut state, target, &s.cx(0), &mut rng), Step::Continue(_)));
        // He falls: the battery lies where he fell.
        s.view.places[1].alive = false;
        s.view.places[1].carried = Carried::Nothing;
        s.view.batteries = vec![crate::v026g::bots::view::BatteryState::Free(Vec3::new(39.0, 0.0, 36.0))];
        s.view.clock += 1_000;
        assert_eq!(step(&mut state, target, &s.cx(0), &mut rng), Step::Done("the taker lost the battery"));
        let offered = s.candidates(0);
        assert!(
            offered.iter().any(|c| c.kind == PlayKind::Collect && c.target == TargetRef::Battery(0)),
            "{offered:#?}"
        );
    }

    /// The battery cheat off (the production default): the team knows a battery once a bot of it sees it, and every sight
    /// puts its time right (`KnownBattery::time`).
    fn knows(s: &mut Scenario, battery: usize, at: Vec3) {
        s.team.set_battery(battery, Some(crate::v026g::bots::know::KnownBattery { at, time: s.view.clock, hud: false }));
    }

    /// The waiter and mate with the cheat off and two battery slots, battery 0 lying `old` (known, seen every tick) and
    /// battery 1 to come; one wait step before the message notes what the team knows lying.
    fn fair_waiter(old: Option<Vec3>) -> (Scenario, State, TargetRef, crate::v026g::bots::rng::Rng) {
        use crate::v026g::bots::view::BatteryState;
        let (mut s, mut state, target) = waiter_and_mate();
        s.tuning.cheats.batteries = false;
        s.view.batteries = vec![BatteryState::Home(0), BatteryState::Home(0)];
        if let Some(old) = old {
            s.view.batteries[0] = BatteryState::Free(old);
            knows(&mut s, 0, old);
        }
        let mut rng = crate::v026g::bots::rng::Rng::new(3);
        assert!(matches!(step(&mut state, target, &s.cx(0), &mut rng), Step::Continue(_)));
        (s, state, target, rng)
    }

    /// The message: battery 1 comes at `at`, no bot of the team has seen it yet; the old battery 0 (if any) seen again.
    fn came_unseen(s: &mut Scenario, at: Vec3, old: Option<Vec3>) {
        s.view.clock += 4_000;
        if let Some(clock) = s.view.battery_clock.as_mut() {
            clock.placed = 1;
        }
        s.view.batteries[1] = crate::v026g::bots::view::BatteryState::Free(at);
        if let Some(old) = old {
            knows(s, 0, old);
        }
    }

    /// With the cheat off: at the message it glances (the battery is not known yet); once a bot of the team sees it by the
    /// station, it covers; an old battery at another station, seen afresh every tick, is no news.
    #[test]
    fn with_the_cheat_off_a_waiter_covers_once_the_team_sees_the_battery_by_its_station() {
        let old = Vec3::new(5.0, 0.0, 5.0);
        let new = Vec3::new(41.0, 0.0, 36.0);
        for old in [None, Some(old)] {
            let (mut s, mut state, target, mut rng) = fair_waiter(old);
            came_unseen(&mut s, new, old);
            let glance = step(&mut state, target, &s.cx(0), &mut rng);
            assert!(matches!(glance, Step::Continue(Intent { go: Go::Stay, .. })), "{old:?}: {glance:?}");
            assert!(matches!(state, State::Glancing { .. }), "{old:?}: {state:?}");
            s.view.clock += 500;
            if let Some(old) = old {
                knows(&mut s, 0, old);
            }
            knows(&mut s, 1, new);
            assert!(matches!(step(&mut state, target, &s.cx(0), &mut rng), Step::Continue(Intent { go: Go::Stay, .. })));
            assert!(matches!(state, State::Covering { battery: 1, take: Take::Lying, .. }), "{old:?}: {state:?}");
        }
    }

    /// With the cheat off: the battery seen at another station ends the glance at once; an old battery there does not, and
    /// with none seen the glance ends after `look_s`.
    #[test]
    fn with_the_cheat_off_a_battery_seen_out_of_reach_ends_the_glance_and_an_old_one_does_not() {
        let elsewhere = Vec3::new(5.0, 0.0, 70.0);
        let old = Vec3::new(5.0, 0.0, 5.0);
        let (mut s, mut state, target, mut rng) = fair_waiter(Some(old));
        came_unseen(&mut s, elsewhere, Some(old));
        assert!(matches!(step(&mut state, target, &s.cx(0), &mut rng), Step::Continue(_)), "the old one is no news");
        s.view.clock += 500;
        knows(&mut s, 0, old);
        knows(&mut s, 1, elsewhere);
        assert_eq!(step(&mut state, target, &s.cx(0), &mut rng), Step::Done("the battery came"));
        let (mut s, mut state, target, mut rng) = fair_waiter(Some(old));
        came_unseen(&mut s, elsewhere, Some(old));
        assert!(matches!(step(&mut state, target, &s.cx(0), &mut rng), Step::Continue(_)));
        s.view.clock += 2_000;
        knows(&mut s, 0, old);
        assert_eq!(step(&mut state, target, &s.cx(0), &mut rng), Step::Done("the battery came elsewhere"));
    }

    /// With the cheat off: an old battery lying by its own station is not the one that came: no cover for it. The new one
    /// seen at another station ends the glance; none seen, `look_s` ends it.
    #[test]
    fn with_the_cheat_off_an_old_battery_by_its_own_station_is_not_covered() {
        let old = Vec3::new(42.0, 0.0, 34.0);
        let (mut s, mut state, target, mut rng) = fair_waiter(Some(old));
        came_unseen(&mut s, Vec3::new(5.0, 0.0, 70.0), Some(old));
        assert!(matches!(step(&mut state, target, &s.cx(0), &mut rng), Step::Continue(_)));
        assert!(matches!(state, State::Glancing { .. }), "{state:?}");
        s.view.clock += 2_000;
        knows(&mut s, 0, old);
        assert_eq!(step(&mut state, target, &s.cx(0), &mut rng), Step::Done("the battery came elsewhere"));
        let (mut s, mut state, target, mut rng) = fair_waiter(Some(old));
        let elsewhere = Vec3::new(5.0, 0.0, 70.0);
        came_unseen(&mut s, elsewhere, Some(old));
        knows(&mut s, 1, elsewhere);
        assert_eq!(step(&mut state, target, &s.cx(0), &mut rng), Step::Done("the battery came"));
    }

    /// A running wait whose battery came (a message since it began) or with no mark left is offered at its own station only;
    /// before the message every station in play is.
    #[test]
    fn a_wait_whose_battery_came_is_offered_at_its_own_station_only() {
        let (a, b) = (Vec3::new(40.0, 0.0, 35.0), Vec3::new(25.0, 0.0, 15.0));
        let mut s = Scenario::field(Mode::Teams(TeamMode::TimedBatteries));
        let world = crate::v026g::bots::tactics::tests::field_with(|map| {
            map.stations = vec![mapdata::project::Station::at(a), mapdata::project::Station::at(b)];
        });
        s.tactics = crate::v026g::bots::tactics::Tactics::new(world, 1.0);
        s.bot(0, 0, Vec3::new(30.0, 0.0, 28.0));
        due_in(&mut s, 15_000);
        let since = s.view.clock - 5_000;
        s.current = Some((PlayKind::Station, TargetRef::Point(a), since));
        let stations = |s: &Scenario| {
            let mut at: Vec<TargetRef> = Vec::new();
            for c in s.candidates(0).iter().filter(|c| c.kind == PlayKind::Station) {
                if !at.contains(&c.target) {
                    at.push(c.target);
                }
            }
            at
        };
        s.team.loose.announced = Some(crate::v026g::bots::know::Announced { placed: 0, at: since - 1_000 });
        let both = stations(&s);
        assert!(both.len() == 2 && both.contains(&TargetRef::Point(a)) && both.contains(&TargetRef::Point(b)), "no message since it began: {both:?}");
        s.team.loose.announced = Some(crate::v026g::bots::know::Announced { placed: 1, at: since + 1_000 });
        assert_eq!(stations(&s), vec![TargetRef::Point(a)], "its battery came");
        s.team.loose.announced = None;
        if let Some(clock) = s.view.battery_clock.as_mut() {
            clock.placed = clock.total;
        }
        assert_eq!(stations(&s), vec![TargetRef::Point(a)], "no mark left");
    }
}
