//! The small cheats (`player_bots_behaviour.md` §2: "a bit, not too
//! much"), all in this one module (research B9: omniscience must not leak
//! anywhere else). Each gives only [`Source::Cheat`] percepts, which steer
//! routes and where to look; the motor cannot aim at them (`know`).
//!
//! - **The thief:** while a battery of the team is carried by an enemy,
//!   his place with an error, every few seconds.
//! - **A rough radar:** while a bot senses no enemy, the nearest enemy's
//!   place with a large error, every few seconds.
//! - **Every battery's place** is the view's (`MatchView::batteries`) and
//!   is read by the plays only when [`CheatTuning::batteries`] is on.
//! - Hearing ×1.25 and a longer memory are numbers in `sense` and `know`.

use mapdata::Vec3;

use super::know::{CheatKind, Percept, Source, Theft};
use super::rng::Rng;
use super::side::Side;
use super::tuning::CheatTuning;
use super::view::{BatteryState, MatchView, Place};

/// When each cheat last spoke, a side's (`SideState::cheats`).
#[derive(Clone, Debug, Default)]
pub(super) struct CheatClock {
    thief: u32,
    radar: u32,
}

fn blur(at: Vec3, error: f32, rng: &mut Rng) -> Vec3 {
    let angle = rng.range(0.0, std::f32::consts::TAU);
    let r = error * rng.unit().sqrt();
    Vec3::new(at.x + r * angle.cos(), at.y, at.z + r * angle.sin())
}

/// The cheat percepts of `side` at `view.clock`. `thefts` are the batteries stolen from `side`'s container
/// (`TeamKnowledge::thefts`): only enemies carrying one of those are pinged as thieves (not neutral batteries).
/// `quiet`: whether the bot senses no enemy now (the radar speaks only then). `clock`: none for a side that gets no cheat (a
/// lone side's): no percept.
#[allow(clippy::too_many_arguments, reason = "one think's call: the cheats, their clock and what they look at")]
pub(super) fn cheat_percepts(
    side: Side,
    view: &MatchView,
    thefts: &[Theft],
    tuning: &CheatTuning,
    clock: Option<&mut CheatClock>,
    near_to: Vec3,
    quiet: bool,
    rng: &mut Rng,
) -> Vec<Percept> {
    let Some(clock) = clock else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let now = view.clock;
    if tuning.thief_every_ms > 0 && now >= clock.thief + tuning.thief_every_ms {
        let thieves: Vec<Place> = view
            .batteries
            .iter()
            .enumerate()
            .filter_map(|(battery, state)| match state {
                BatteryState::Carried(Some(carrier)) => Some((battery, *carrier)),
                _ => None,
            })
            .filter(|&(_, carrier)| view.place(carrier).is_some_and(|p| view.is_foe(side, p)))
            .filter_map(|(battery, carrier)| {
                if thefts.iter().any(|t| t.battery == battery) {
                    Some(carrier)
                } else {
                    log::debug!(
                        "cheat thief: skipped neutral battery {battery} carried by enemy place {carrier} for {side} at {now} ms"
                    );
                    None
                }
            })
            .collect();
        if !thieves.is_empty() {
            clock.thief = now;
        }
        for thief in thieves {
            if let Some(enemy) = view.place(thief) {
                out.push(Percept {
                    who: thief,
                    at: blur(enemy.feet, tuning.thief_error_m, rng),
                    error_m: tuning.thief_error_m,
                    time: now,
                    source: Source::Cheat(CheatKind::Thief),
                    busy: false,
                });
            }
        }
    }
    if quiet && tuning.radar_every_ms > 0 && now >= clock.radar + tuning.radar_every_ms {
        clock.radar = now;
        if let Some(enemy) = view.enemies_of(side).min_by(|a, b| {
            a.feet
                .distance_xz(near_to)
                .total_cmp(&b.feet.distance_xz(near_to))
        }) {
            out.push(Percept {
                who: enemy.place,
                at: blur(enemy.feet, tuning.radar_error_m, rng),
                error_m: tuning.radar_error_m,
                time: now,
                source: Source::Cheat(CheatKind::Radar),
                busy: false,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::objective::{Mode, TeamMode};
    use crate::v026g::bots::view::{MatchTime, PlaceView};

    #[test]
    fn the_thief_and_the_radar_speak_with_their_errors_and_never_as_sight() {
        let body = |place: Place, team: u8, feet: Vec3| PlaceView {
            place,
            side: Side::of_byte(team),
            part: crate::v026g::bots::side::Part::Whole,
            bot: place == 0,
            present: true,
            alive: true,
            feet,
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
        let thief_at = Vec3::new(50.0, 0.0, 50.0);
        let view = MatchView {
            mode: Mode::Teams(TeamMode::Batteries),
            time: MatchTime::before_the_end(300.0, 900.0),
            batteries: vec![BatteryState::Carried(Some(1))],
            world_time: 9_000,
            ..MatchView::for_test(10_000, vec![body(0, 0, Vec3::ZERO), body(1, 1, thief_at)])
        };
        let tuning = CheatTuning::default();
        let thefts = [Theft { battery: 0, at: Vec3::ZERO, time: 9_000, thief: Some(1) }];
        // Neutral battery carried by an enemy (not in `thefts`): never pinged as a thief.
        let mut neutral_clock = CheatClock::default();
        let neutral = cheat_percepts(Side::FIRST, &view, &[], &tuning, Some(&mut neutral_clock), Vec3::ZERO, false, &mut Rng::new(2));
        assert!(neutral.is_empty(), "neutral enemy carrier must not trigger thief cheat");
        let mut clock = CheatClock::default();
        let percepts = cheat_percepts(
            Side::FIRST,
            &view,
            &thefts,
            &tuning,
            Some(&mut clock),
            Vec3::ZERO,
            true,
            &mut Rng::new(2),
        );
        let kinds: Vec<Source> = percepts.iter().map(|p| p.source).collect();
        assert_eq!(
            kinds,
            [
                Source::Cheat(CheatKind::Thief),
                Source::Cheat(CheatKind::Radar)
            ]
        );
        assert!(percepts[0].at.distance_xz(thief_at) <= tuning.thief_error_m + 1e-3);
        assert!(percepts[1].at.distance_xz(thief_at) <= tuning.radar_error_m + 1e-3);
        // Not again before their periods; never for the thief's own team.
        assert!(
            cheat_percepts(
                Side::FIRST,
                &view,
                &thefts,
                &tuning,
                Some(&mut clock),
                Vec3::ZERO,
                true,
                &mut Rng::new(2)
            )
            .is_empty()
        );
        let mut other = CheatClock::default();
        let theirs = cheat_percepts(
            Side::SECOND,
            &view,
            &thefts,
            &tuning,
            Some(&mut other),
            Vec3::ZERO,
            false,
            &mut Rng::new(2),
        );
        assert!(theirs.is_empty());
        // A side with no clock (a lone side's) gets none, even when both would speak.
        assert!(cheat_percepts(Side::FIRST, &view, &thefts, &tuning, None, Vec3::ZERO, true, &mut Rng::new(2)).is_empty());
    }
}
