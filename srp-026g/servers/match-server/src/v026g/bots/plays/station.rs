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
//! looking at the station until a few seconds after it came; then the
//! commander picks again (the new battery makes `collect` the best play
//! for the nearest bot). Two bots a station at most (two slots).

use super::{Candidate, Ctx, Intent, Look, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Vec3, considerations};
use crate::v026g::bots::curve::{Consideration, Curve, Input};
use crate::v026g::bots::objective::ObjectiveClock;
use crate::v026g::bots::tactics::SpotQuery;

pub const NUMBERS: &[(&str, f32)] = &[
    ("spot_min_m", 6.0),
    ("spot_max_m", 20.0),
    // Offered this long before the battery is due, seconds.
    ("ahead_s", 25.0),
    // Kept on this long past the mark's give with no battery come, seconds.
    ("after_s", 4.0),
    // Once the mark has passed (the battery overdue), a new wait only at a station this near, m: a player does not
    // start a long walk for a battery that may come any second, he waits near one or does something else.
    ("overdue_near_m", 25.0),
    ("give_up_s", 60.0),
];

pub fn tuning() -> PlayTuning {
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

/// Whether a body may stand at `at` now (its floor walkable and allowed for either side's rules the bot may use).
fn may_stand(cx: &Ctx, at: Vec3) -> bool {
    cx.tactics.fine_goal(at, cx.now, None) || cx.tactics.fine_goal(at, cx.now, cx.bot.side)
}

/// Whether the floor at `at` is off every zone's margin band (`Hazards::in_band`): a wait by a zoned station is at the
/// field's edge, not in its band.
fn out_of_band(cx: &Ctx, at: Vec3) -> bool {
    cx.tactics.world.grid.locate(at, 3.0).is_some_and(|node| !cx.tactics.hazards.in_band(node))
}

/// A floor to wait on by `station`: the station's own, else the first of a ring 6-20 m round it (8 bearings at the
/// ring's near edge, middle and far edge) a body may stand on, off every zone's margin band. A station in a field of
/// zones on all match (level_01's middle one: its floors are reached only across the zones) is waited for from the
/// field's edge, as a player does, while its battery is taken across the zones by the objective's own takes. `None`:
/// nowhere near to wait.
fn wait_floor(cx: &Ctx, station: Vec3) -> Option<Vec3> {
    if may_stand(cx, station) {
        return Some(station);
    }
    let (near, far) = (cx.num(PlayKind::Station, "spot_min_m"), cx.num(PlayKind::Station, "spot_max_m"));
    [near, (near + far) / 2.0, far].into_iter().find_map(|r| {
        (0..8).map(|k| k as f32 * std::f32::consts::FRAC_PI_4).find_map(|bearing| {
            let at = Vec3::new(station.x + r * bearing.cos(), station.y, station.z + r * bearing.sin());
            (may_stand(cx, at) && out_of_band(cx, at)).then_some(at)
        })
    })
}

pub fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    let running = matches!(cx.bot.current, Some((PlayKind::Station, ..)));
    let Some((_, due, _)) = due(cx) else {
        return;
    };
    if cx.me.carrying.is_some() || (!running && due > cx.num(PlayKind::Station, "ahead_s")) {
        return;
    }
    let overdue_far = |at: Vec3| !running && due < 0.0 && cx.me.feet.distance_xz(at) > cx.num(PlayKind::Station, "overdue_near_m");
    for (index, at) in cx.tactics.world.map.stations.iter().map(|s| s.position).enumerate() {
        if !in_play(cx, index) || overdue_far(at) || wait_floor(cx, at).is_none() {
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
pub enum State {
    Going { spot: Vec3, mark: u32 },
    Waiting { spot: Vec3, mark: u32 },
    /// Its battery came while it was on its way: on to the spot to see whether the battery is at this station. The
    /// message names no place and a new battery is on no HUD until spotted (`victory_item_core::insert` 0x300900 leaves
    /// the team mask +1A4h, which only `set_spotted` 0x301C40 sets), so a player on his way goes on and looks.
    Looking { spot: Vec3 },
}

pub fn start(target: TargetRef, cx: &Ctx, rng: &mut Rng) -> State {
    let station = cx.point_of(target).unwrap_or(cx.me.feet);
    // A zoned station (its own floor no goal): a spot that sees it, in cover from the enemy's ways as a hold's, and off
    // every zone's margin band.
    let zoned = !may_stand(cx, station);
    let query = SpotQuery {
        sight_to: Some(station),
        prefer_high: 0.3,
        side: cx.bot.side,
        exposure: zoned.then_some(cx.tuning.cover.hold_exposure),
        ..SpotQuery::ring(
            station,
            cx.num(PlayKind::Station, "spot_min_m"),
            cx.num(PlayKind::Station, "spot_max_m"),
        )
    };
    let mut spots = cx.tactics.spots(&query, cx.now, 3, rng);
    if zoned {
        spots.retain(|spot| !cx.tactics.hazards.in_band(spot.node));
    }
    let spot = if spots.is_empty() {
        wait_floor(cx, station).unwrap_or(station)
    } else {
        spots[rng.below(spots.len())].at
    };
    State::Going { spot, mark: due(cx).map_or(0, |(mark, _, _)| mark) }
}

pub fn step(state: &mut State, target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let Some(station) = cx.point_of(target) else {
        return Step::Failed("no such station");
    };
    if let Some((_, _, started)) = cx.bot.current
        && cx.now > started + (cx.num(PlayKind::Station, "give_up_s") * 1000.0) as u32
    {
        return Step::Done("waited long enough");
    }
    let (spot, mark) = match *state {
        State::Looking { spot } => {
            if cx.me.feet.distance_xz(spot) < 1.5 {
                return Step::Done("looked after the battery came");
            }
            return Step::Continue(Intent::to(spot, cx.pace_toward(spot)).within(1.0));
        }
        State::Going { spot, mark } | State::Waiting { spot, mark } => (spot, mark),
    };
    // The battery came (its message: the next mark is later). At the spot, it sees: the commander picks again. On its
    // way, it goes on to look.
    let Some((_, due, give)) = due(cx).filter(|&(now_mark, _, _)| now_mark == mark) else {
        if let State::Going { .. } = state {
            *state = State::Looking { spot };
            return Step::Continue(Intent::to(spot, cx.pace_toward(spot)).within(1.0));
        }
        return Step::Done("the battery came");
    };
    // Past the mark's give and a little more, and no message: wait no longer.
    if due < -(give + cx.num(PlayKind::Station, "after_s")) {
        return Step::Done("the battery is late");
    }
    match state {
        State::Going { spot, mark } => {
            let (spot, mark) = (*spot, *mark);
            if cx.me.feet.distance_xz(spot) < 1.5 {
                *state = State::Waiting { spot, mark };
            }
            Step::Continue(Intent::to(spot, cx.pace_toward(spot)).within(1.0))
        }
        State::Waiting { .. } | State::Looking { .. } => {
            Step::Continue(Intent::stay().crouched().looking(Look::At(station)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::view::Mode;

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

    /// A station in a zone on all match (its own floor no goal): waited for from a floor outside the zone, 6-20 m off,
    /// not left out (level_01's middle station was never waited at).
    #[test]
    fn a_station_in_a_zone_is_waited_for_from_outside_it() {
        let mut s = Scenario::field(Mode::TimedBatteries);
        let station = Vec3::new(40.0, 0.0, 35.0);
        let world = crate::v026g::bots::tactics::tests::field_with(|map| {
            map.stations = vec![mapdata::project::Station::at(station)];
            map.zones.push(crate::v026g::bots::tactics::tests::box_zone("field", station, Vec3::new(4.0, 3.0, 4.0), 0.5));
        });
        s.tactics = crate::v026g::bots::tactics::Tactics::new(world, 1.0);
        s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
        due_in(&mut s, 15_000);
        let cx = s.cx(0);
        assert!(!may_stand(&cx, station), "the station's floor is in the zone");
        let wait = wait_floor(&cx, station).expect("a floor outside the zone");
        let d = wait.distance_xz(station);
        assert!((6.0..=20.0).contains(&d) && may_stand(&cx, wait), "{wait:?} {d}");
        assert!(s.candidates(0).iter().any(|c| c.kind == PlayKind::Station), "{:#?}", s.candidates(0));
        assert!(out_of_band(&cx, wait), "the wait floor is in the zone's margin band: {wait:?}");
        // The zone has a band round it, and no spot the play starts for lies in it.
        let band = (16..40).flat_map(|r| (0..16).map(move |k| (r, k))).any(|(r, k)| {
            let (r, a) = (r as f32 * 0.25, k as f32 * std::f32::consts::PI / 8.0);
            let at = Vec3::new(station.x + r * a.cos(), 0.0, station.z + r * a.sin());
            cx.tactics.world.grid.locate(at, 3.0).is_some_and(|node| cx.tactics.hazards.in_band(node))
        });
        assert!(band, "the test zone has no margin band");
        for seed in 0..20 {
            let mut rng = crate::v026g::bots::rng::Rng::new(seed);
            let State::Going { spot, .. } = start(TargetRef::Point(station), &s.cx(0), &mut rng) else { panic!() };
            assert!(may_stand(&s.cx(0), spot) && out_of_band(&s.cx(0), spot), "seed {seed}: {spot:?}");
        }
    }

    #[test]
    fn a_station_is_contested_in_timed_batteries_only_when_a_battery_is_due() {
        let mut s = Scenario::field(Mode::TimedBatteries);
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
        // The mark passed 3 s ago (a 10 s give): no new wait from 30 m off; from 10 m, yes.
        s.bot(0, 0, Vec3::new(10.0, 0.0, 30.0));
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
        s.view.mode = Mode::Batteries;
        assert!(s.candidates(0).iter().all(|c| c.kind != PlayKind::Station));
    }

    #[test]
    fn it_waits_by_the_station_and_is_done_once_the_battery_came() {
        let mut s = Scenario::field(Mode::TimedBatteries);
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
            let mut s = Scenario::field(Mode::TimedBatteries);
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
        // On its way: the message names no place, so it goes on to its spot to look, and is done there.
        let mut s = fresh();
        let mut state = start(target, &s.cx(0), &mut rng);
        assert!(matches!(step(&mut state, target, &s.cx(0), &mut rng), Step::Continue(_)));
        let State::Going { spot, mark } = state else { panic!("{state:?}") };
        came(&mut s);
        let goes = step(&mut state, target, &s.cx(0), &mut rng);
        assert!(matches!(goes, Step::Continue(Intent { go: Go::To { .. }, .. })), "{goes:?}");
        assert_eq!(state, State::Looking { spot });
        s.bot(0, 0, spot);
        assert_eq!(step(&mut state, target, &s.cx(0), &mut rng), Step::Done("looked after the battery came"));
        // Waiting at its spot: it sees the station, and is done at once.
        let mut s = fresh();
        let mut waiting = State::Waiting { spot, mark };
        came(&mut s);
        assert_eq!(step(&mut waiting, target, &s.cx(0), &mut rng), Step::Done("the battery came"));
    }
}
