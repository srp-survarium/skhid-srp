//! Play 10: Health (`player_bots_behaviour.md` §3): a wounded bot that
//! cannot heal falls back to resupply. (Its other half, pushing a wounded
//! enemy, is the reflex's: a wounded target counts nearer.)
//!
//! - **When:** health under `below` and either no medkit left
//!   (`heal::medkits_left`) or under fire (an enemy seen now, or sensed by
//!   sight or hearing within `under_fire_s`). Kept once taken until done.
//! - **Where:** the team's resupply zone (`ZoneKind::Resupply` of its map
//!   side, the nearest if a map has more), else the edge of its own spawn
//!   area on the side it is on (`SPAWN_AREA_M` + `edge_m` from the nearest
//!   own spawn): back toward the base, not into the spawn.
//! - **The way:** an enemy it knows of within `clear_m` of the straight
//!   way puts a waypoint `detour_m` off it, on the side away from him
//!   (the walk itself keeps off hazards and their spawn area).
//! - **There:** `stay_min_s` to `stay_max_s`; in a resupply zone the use
//!   key is held while in it (resupply is use held in the zone); then
//!   done. It runs, and holds fire only if it carries a battery.
//! - **Safe again:** it ends before the zone, medkits or not, once its own
//!   health is back at `safe_at` with no enemy seen within `safe_seen_s`
//!   and none seen or heard within `under_fire_s` ([`safe_again`]).

use super::{
    Candidate, Ctx, Family, Has, Intent, Look, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Vec3, collect,
};
use crate::v026g::bots::curve::{Consideration, Curve, Input};
use crate::v026g::bots::know::Source;
use crate::v026g::bots::tactics::SPAWN_AREA_M;
use crate::v026g::drive::key;
use mapdata::ZoneKind;

super::num::numbers! { Retreat {
    BELOW = 0.35,
    UNDER_FIRE_S = 2.0,
    EDGE_M = 3.0,
    CLEAR_M = 15.0,
    DETOUR_M = 15.0,
    ARRIVE_M = 2.0,
    ZONE_M = 3.0,
    STAY_MIN_S = 5.0,
    STAY_MAX_S = 8.0,
    GIVE_UP_S = 45.0,
    /// [Safe again] Own health at or over which a running Retreat ends with no enemy near, medkits or not (`safe_again`).
    /// The body and head pools mend 0.03 a second up to half and the pain pool 0.10 a second to full, all 8 s after their
    /// last hit (the client's `regeneration_*`, survarium `damage.rs`): a bot with no medkit never mends to the 0.75 of
    /// `HEALED_EXIT_HEALTH`, and before this ended only at its resupply (live 2026-12-04: 88 such Retreats, P50 27.3 s,
    /// no hit taken in the last P50 25.6 s). Humans at own health 0.35-0.50 with the body at or under half (where it
    /// mends to) fire by the next world as often as at 0.50-0.75 and more than at full (15.7 % / 11.9-14.7 % / 8.9 %), and
    /// go 10 m+ toward their spawn in 15 s no more than at any low health (11.4 % / 11.5-14.1 % under 0.35); HvH
    /// extracts, `human_fire_by_health_v1.py`. Over `below` (entry 0.35), so an end here is no new entry.
    SAFE_AT = 0.45,
    /// [Safe again] No enemy seen within this, s, for that end: a bot mended to `safe_at` in sight of an enemy keeps
    /// falling back.
    SAFE_SEEN_S = 5.0,
}}

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Fight,
        considerations: vec![Consideration::new(
            Input::Health,
            0.0,
            1.0,
            Curve::Piecewise {
                points: vec![(0.0, 1.0), (1.0, 0.3)],
            },
        )],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Retreat,
    family: Family::None,
    seeks_fight: false,
    holds_angle: false,
    takes_post: false,
    keeps_alive: true,
    attacks_container: false,
    needs: Has::Base,
    tuning,
    numbers: NUMBERS,
};

/// Whether the resupply zone `index` is used by its box's stands: the
/// Resupply play's switch is on (`resupply::NUMBERS` "on", off by default)
/// and the box has stands. Else Retreat goes to the zone's pivot and holds
/// USE with its chest inside the box, as before the play.
fn on_stands(cx: &Ctx, index: usize) -> bool {
    cx.num(super::resupply::n::ON) > 0.0 && !cx.zone_stands(index).is_empty()
}

/// Under fire: an enemy seen now, or seen or heard within `under_fire_s`.
fn under_fire(cx: &Ctx) -> bool {
    let within = (cx.num(n::UNDER_FIRE_S) * 1000.0) as u32;
    !cx.memory.all_seen(cx.now, cx.view.clock).is_empty()
        || cx
            .memory
            .tracks()
            .iter()
            .any(|t| matches!(t.source, Source::Seen | Source::Heard) && t.time + within >= cx.now)
}

/// [Safe again] A running Retreat may end with its bot not yet at the resupply: own health at or over `safe_at`,
/// not [`under_fire`], and no enemy seen within `safe_seen_s` (a track's `last_seen`, which a later heard or told report
/// does not move). `step` asks it on the way and at a spawn edge, not while staying in a resupply zone.
fn safe_again(cx: &Ctx) -> bool {
    let seen_within = (cx.num(n::SAFE_SEEN_S) * 1000.0) as u32;
    cx.health() >= cx.num(n::SAFE_AT)
        && !under_fire(cx)
        && !cx
            .memory
            .tracks()
            .iter()
            .any(|t| t.last_seen.is_some_and(|seen| seen + seen_within >= cx.now))
}

/// Health threshold at which an in-progress Retreat exits early if the bot
/// still has medkits left (e.g. healed in cover while falling back).
const HEALED_EXIT_HEALTH: f32 = 0.75;
/// Tightened Retreat entry threshold under late-clock desperation or close `Push::Commit`.
const URGENT_BELOW: f32 = 0.15;
/// Remaining match time (s) at or below which a trailing team enters final-push urgency.
const FINAL_PUSH_LEFT_S: f32 = 45.0;
/// Distance (m) from `push.target()` within which a `Push::Commit` member holds off retreating.
const PUSH_COMMIT_NEAR_M: f32 = 25.0;
/// Minimum health for the `Push::Commit` proximity override (still retreats below 0.20 outside final 45 s).
const PUSH_COMMIT_MIN_HEALTH: f32 = 0.20;

/// Effective health threshold for entering `Retreat`: normally `below` (`0.35`), tightened to
/// [`URGENT_BELOW`] (`0.15`) during final-45 s trailing desperation (when able to respawn or in
/// Batteries) or while executing `Push::Commit` within 25 m of the push target with `health >= 0.20`.
/// Never overrides survival when `!can_respawn` in TDM.
fn entry_below(cx: &Ctx) -> f32 {
    let base = cx.num(n::BELOW);
    let can_respawn = cx.view.objective().may_respawn(cx.view, cx.me.side);
    if !can_respawn {
        return base;
    }
    let final_push = cx.sig.time_left_s <= FINAL_PUSH_LEFT_S && cx.sig.score_gap.is_some_and(|gap| gap < 0.0);
    let push_commit_near = matches!(cx.team.orders.push, crate::v026g::bots::push::Push::Commit { .. })
        && cx.team.orders.push.role(cx.me.place).is_some()
        && cx
            .team
            .orders.push
            .target()
            .is_some_and(|t| cx.me.feet.distance_xz(t.at()) <= PUSH_COMMIT_NEAR_M)
        && cx.health() >= PUSH_COMMIT_MIN_HEALTH;
    if final_push || push_commit_near {
        base.min(URGENT_BELOW)
    } else {
        base
    }
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    let running = matches!(cx.bot.current, Some((PlayKind::Retreat, _, _)));
    if running && cx.health() >= HEALED_EXIT_HEALTH && super::heal::medkits_left(cx) > 0 {
        return;
    }
    let below = entry_below(cx);
    if !running
        && (cx.health() >= below
            || (super::heal::medkits_left(cx) > 0 && !under_fire(cx)))
    {
        if cx.health() < cx.num(n::BELOW) && cx.health() >= below {
            log::trace!(
                "retreat: bot {} holds fight under urgency (health={:.2}, below={:.2}, time_left={:.1}s, gap={})",
                cx.me.place,
                cx.health(),
                below,
                cx.sig.time_left_s,
                cx.sig.score_gap.map_or("none".to_owned(), |gap| format!("{gap:.1}")),
            );
        }
        return;
    }
    if goal(cx).is_none() {
        return;
    }
    out.extend(cx.candidate(PlayKind::Retreat, TargetRef::None, None));
}

/// Where to fall back to, and the resupply zone's index if it is one.
fn goal(cx: &Ctx) -> Option<(Vec3, Option<usize>)> {
    let side = cx.bot.map_side?;
    let map = &cx.tactics.world.map;
    // The zone's pivot is 1-28 m from its box, and the use needs the ray on
    // the box: the goal is a stand of the box's own list
    // (`resupply`), the pivot only for a zone with no box or stand.
    let zone = map
        .zones
        .iter()
        .enumerate()
        .filter(|(_, z)| z.kind == ZoneKind::Resupply && z.team == side)
        .map(|(index, z)| {
            let at = if cx.num(super::resupply::n::ON) > 0.0 {
                cx.nearest_zone_stand(index, &[])
                    .map_or(z.position, |stand| stand.feet)
            } else {
                z.position
            };
            (index, at)
        })
        .filter(|&(_, at)| cx.tactics.fine_goal(at, cx.now, Some(side)))
        .min_by(|a, b| {
            a.1.distance_xz(cx.me.feet)
                .total_cmp(&b.1.distance_xz(cx.me.feet))
        });
    if let Some((index, at)) = zone {
        return Some((at, Some(index)));
    }
    // The edge of its own spawn area, on its side of it.
    let spawn = cx
        .tactics
        .spawns
        .of_side(Some(side))
        .min_by(|a, b| {
            a.position
                .distance_xz(cx.me.feet)
                .total_cmp(&b.position.distance_xz(cx.me.feet))
        })?
        .position;
    let edge = SPAWN_AREA_M + cx.num(n::EDGE_M);
    let (dx, dz) = (cx.me.feet.x - spawn.x, cx.me.feet.z - spawn.z);
    let d = dx.hypot(dz);
    let at = if d <= edge {
        cx.me.feet
    } else {
        Vec3::new(
            spawn.x + dx / d * edge,
            cx.me.feet.y,
            spawn.z + dz / d * edge,
        )
    };
    cx.tactics
        .fine_goal(at, cx.now, Some(side))
        .then_some((at, None))
}

/// A waypoint off the straight way to `goal`, away from the known enemy
/// nearest that way if he is within `clear_m` of it.
fn detour(cx: &Ctx, goal: Vec3) -> Option<Vec3> {
    let me = cx.me.feet;
    let (dx, dz) = (goal.x - me.x, goal.z - me.z);
    let length = dx.hypot(dz);
    if length < 5.0 {
        return None;
    }
    let (ux, uz) = (dx / length, dz / length);
    // The nearest known enemy beside the way: (distance, which side).
    let near = cx
        .memory
        .tracks()
        .iter()
        .filter_map(|t| {
            let (ex, ez) = (t.at.x - me.x, t.at.z - me.z);
            let along = ex * ux + ez * uz;
            let across = ex * -uz + ez * ux;
            (0.0..=length)
                .contains(&along)
                .then_some((across.abs(), across.signum(), along))
        })
        .filter(|(off, _, _)| *off < cx.num(n::CLEAR_M))
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    let (_, side, along) = near;
    let mut offset = cx.num(n::DETOUR_M);
    while offset >= 3.0 {
        // Beside him on the way, off to the other side.
        let via = Vec3::new(
            me.x + ux * along - (-uz) * side * offset,
            me.y,
            me.z + uz * along - ux * side * offset,
        );
        if cx.tactics.fine_goal(via, cx.now, cx.bot.map_side) {
            return Some(via);
        }
        offset *= 0.5;
    }
    None
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    Via {
        via: Vec3,
        goal: Vec3,
        zone: Option<usize>,
    },
    Going {
        goal: Vec3,
        zone: Option<usize>,
    },
    Staying {
        until: u32,
        zone: Option<usize>,
        /// How the use of the box goes (a zone with a box and stands).
        press: Press,
        /// When it began staying.
        since: u32,
    },
    /// No place to fall back to.
    Nowhere,
}

pub(super) fn start(_target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> State {
    match goal(cx) {
        Some((goal, zone)) => match detour(cx, goal) {
            Some(via) => State::Via { via, goal, zone },
            None => State::Going { goal, zone },
        },
        None => State::Nowhere,
    }
}

/// The use of a resupply box in a stay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Press {
    /// The key is not held yet (the view is turning to the box).
    Idle,
    /// Held since this time, ms.
    Holding(u32),
    /// The top-up was given.
    Given,
}

/// Whether the bot stands in the resupply zone `index`: the game's use ray
/// from its eye can meet the zone's box (a zone with a box and stands), else
/// its chest is inside the shape, else it is near the zone's pivot.
fn in_zone(cx: &Ctx, index: usize) -> bool {
    let Some(zone) = cx.tactics.world.map.zones.get(index) else {
        return false;
    };
    if on_stands(cx, index) {
        return cx.zone_press(cx.me.eye(), index).is_some();
    }
    let chest = cx.me.feet + Vec3::new(0.0, 0.9, 0.0);
    if zone.shapes.is_empty() {
        cx.me.feet.distance_xz(zone.position) <= cx.num(n::ZONE_M)
    } else {
        zone.shapes.iter().any(|shape| shape.contains(chest))
    }
}

pub(super) fn step(state: &mut State, _target: TargetRef, cx: &Ctx, rng: &mut Rng) -> Step {
    if let Some((_, _, started)) = cx.bot.current
        && cx.now > started + (cx.num(n::GIVE_UP_S) * 1000.0) as u32
    {
        return Step::Failed("took too long");
    }
    if cx.health() >= HEALED_EXIT_HEALTH && super::heal::medkits_left(cx) > 0 {
        log::debug!(
            "retreat: bot {} exits early after healing (health={:.2}, medkits_left={})",
            cx.me.place,
            cx.health(),
            super::heal::medkits_left(cx),
        );
        return Step::Done("healed before resupply");
    }
    // Not once at its resupply zone: the stay is the resupply (the use held on the box), let it end.
    if !matches!(state, State::Staying { zone: Some(_), .. }) && safe_again(cx) {
        let since_s = cx
            .bot
            .current
            .map_or(0.0, |(_, _, started)| cx.now.saturating_sub(started) as f32 / 1000.0);
        log::info!(
            "retreat: bot {} safe again (health {:.2}, medkits {}, {:.1} s since the take)",
            cx.me.place,
            cx.health(),
            super::heal::medkits_left(cx),
            since_s,
        );
        return Step::Done("safe again");
    }
    let carried = cx.me.carried;
    let going = |at: Vec3| {
        let pace = if carried.sprints() { Pace::Run } else { Pace::Walk };
        let intent = Intent::to(at, pace).within(cx.num(n::ARRIVE_M) * 0.75);
        if carried.hands_full() { intent.hold_fire() } else { intent }
    };
    match state {
        State::Nowhere => Step::Failed("nowhere to fall back to"),
        State::Via { via, goal, zone } => {
            let (via, goal, zone) = (*via, *goal, *zone);
            if cx.me.feet.distance_xz(via) < 4.0 || !cx.tactics.fine_goal(via, cx.now, cx.bot.map_side) {
                *state = State::Going { goal, zone };
                return step(state, _target, cx, rng);
            }
            Step::Continue(going(via).within(3.0))
        }
        State::Going { goal, zone } => {
            let (goal, zone) = (*goal, *zone);
            // A box with stands: there is where the ray meets the box (the
            // stand itself at the latest), not near the stand.
            let stands = zone.is_some_and(|zone| on_stands(cx, zone));
            let arrive = if stands { 0.2 } else { cx.num(n::ARRIVE_M) };
            let there = cx.me.feet.distance_xz(goal) <= arrive
                || zone.is_some_and(|zone| in_zone(cx, zone));
            if there {
                let stay = rng.range(cx.num(n::STAY_MIN_S), cx.num(n::STAY_MAX_S));
                *state = State::Staying {
                    until: cx.now + (stay * 1000.0) as u32,
                    zone,
                    press: Press::Idle,
                    since: cx.now,
                };
                return step(state, _target, cx, rng);
            }
            Step::Continue(if stands { going(goal).within(0.15) } else { going(goal) })
        }
        State::Staying {
            until,
            zone,
            press,
            since,
        } => {
            if cx.now >= *until {
                return Step::Done("fell back and resupplied");
            }
            let mut intent = Intent::stay();
            if carried.hands_full() {
                intent = intent.hold_fire();
            }
            let Some(index) = *zone else {
                return Step::Continue(intent);
            };
            // A box with stands: the view on the box, then USE held for
            // the client's time, the Resupply play's (`resupply::hold_ms`, with the
            // bot's Dexterous Hands); the pivot-only zones keep the old hold.
            if on_stands(cx, index) {
                let Some(aim) = cx.zone_press(cx.me.eye(), index) else {
                    *press = Press::Idle;
                    return Step::Continue(intent);
                };
                intent = intent.looking(Look::Use(aim));
                match *press {
                    Press::Idle => {
                        if collect::aimed_at(cx, aim) || cx.now >= *since + 1_500 {
                            *press = Press::Holding(cx.now);
                            intent.hold |= key::USE;
                        }
                    }
                    Press::Holding(from) => {
                        if cx.now >= from + super::resupply::hold_ms(cx) {
                            intent.resupplied = Some(index);
                            *press = Press::Given;
                        } else {
                            intent.hold |= key::USE;
                        }
                    }
                    Press::Given => {}
                }
            } else if in_zone(cx, index) {
                intent.hold |= key::USE;
            }
            Step::Continue(intent)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use std::sync::Arc;

    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::plays::tests::Scenario;
    use crate::v026g::bots::tactics::Tactics;
    use crate::v026g::bots::objective::{Mode, TeamMode};

    /// The field with a resupply zone of side 0 at (20, 0, 35) and one of
    /// side 1 at (60, 0, 35).
    fn with_zones(s: &mut Scenario) {
        let mut world = Arc::try_unwrap(crate::v026g::bots::tactics::tests::field())
            .ok()
            .unwrap();
        for (team, x) in [(0, 20.0), (1, 60.0)] {
            world.map.zones.push(mapdata::Zone {
                kind: ZoneKind::Resupply,
                name: format!("resupply_{team}"),
                team,
                position: Vec3::new(x, 0.0, 35.0),
                protection: None,
                damage_type: String::new(),
                damage: None,
                shapes: Vec::new(),
            });
        }
        s.tactics = Tactics::new(Arc::new(world), 1.0);
    }

    #[test]
    fn under_fire_and_badly_hurt_it_falls_back_to_its_resupply_and_holds_use() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        with_zones(&mut s);
        s.bot(0, 0, Vec3::new(45.0, 0.0, 32.0)).health = 0.3;
        s.enemy(1, 1, Vec3::new(65.0, 0.0, 33.0), Some(Source::Seen));
        let best = s.candidates(0);
        assert_eq!(best[0].kind, PlayKind::Retreat, "{best:#?}");
        assert!(best.iter().all(|c| c.kind != PlayKind::Heal));
        let steps = s.run(0, PlayKind::Retreat, TargetRef::None, 60, 300, 4.0);
        // To its own zone (side 0), not the other's.
        let goals: Vec<Vec3> = steps
            .iter()
            .filter_map(|s| match s {
                Step::Continue(Intent {
                    go: Go::To { at, .. },
                    ..
                }) => Some(*at),
                _ => None,
            })
            .collect();
        assert!(
            goals
                .last()
                .unwrap()
                .distance_xz(Vec3::new(20.0, 0.0, 35.0))
                < 0.5
        );
        let held = steps
            .iter()
            .filter(|s| matches!(s, Step::Continue(i) if i.hold & key::USE != 0))
            .count();
        // 5-8 s of 0.3 s steps holding use in the zone.
        assert!((15..=28).contains(&held), "{held}");
        assert_eq!(steps.last(), Some(&Step::Done("fell back and resupplied")));
        assert!(
            steps
                .iter()
                .all(|s| !matches!(s, Step::Continue(i) if !i.fire)),
            "fire held without a battery"
        );
    }

    /// Back it goes as its body can: a battery's carrier walks and cannot fire, the artefact's walks and fires.
    #[test]
    fn it_falls_back_as_fast_and_as_armed_as_what_it_carries_lets_it() {
        for (carried, pace, fires) in
            [(Carried::Nothing, Pace::Run, true), (Carried::Battery(0), Pace::Walk, false), (Carried::Artefact, Pace::Walk, true)]
        {
            let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
            with_zones(&mut s);
            let me = s.bot(0, 0, Vec3::new(45.0, 0.0, 32.0));
            (me.health, me.carried) = (0.3, carried);
            s.enemy(1, 1, Vec3::new(65.0, 0.0, 33.0), Some(Source::Seen));
            let mut walks = 0;
            for step in s.run(0, PlayKind::Retreat, TargetRef::None, 60, 300, 4.0) {
                let Step::Continue(intent) = step else { continue };
                assert_eq!(intent.fire, fires, "{carried:?}");
                if matches!(intent.go, Go::To { .. }) {
                    assert_eq!(intent.pace, pace, "{carried:?}");
                    walks += 1;
                }
            }
            assert!(walks > 3, "{carried:?}: {walks}");
        }
    }

    #[test]
    fn with_a_medkit_and_not_under_fire_it_does_not_retreat() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        with_zones(&mut s);
        s.bot(0, 0, Vec3::new(45.0, 0.0, 32.0)).health = 0.3;
        assert!(s.candidates(0).iter().all(|c| c.kind != PlayKind::Retreat));
        // Both medkits used this life: it falls back.
        s.pantry.pressed(0, 0);
        s.pantry.pressed(0, 0);
        assert!(s.candidates(0).iter().any(|c| c.kind == PlayKind::Retreat));
        // Healthy enough: not.
        s.view.places[0].health = 0.5;
        assert!(s.candidates(0).iter().all(|c| c.kind != PlayKind::Retreat));
    }

    #[test]
    fn with_no_zone_it_goes_to_the_edge_of_its_spawn_area_round_the_enemy() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(60.0, 0.0, 35.0)).health = 0.2;
        // An enemy heard right on the straight way back.
        s.enemy(1, 1, Vec3::new(45.0, 0.0, 30.0), Some(Source::Heard));
        let (goal, zone) = goal(&s.cx(0)).unwrap();
        assert_eq!(zone, None);
        let spawn = Vec3::new(5.0, 0.0, 20.0);
        let d = goal.distance_xz(spawn);
        assert!(
            (SPAWN_AREA_M..SPAWN_AREA_M + 4.0).contains(&d),
            "{goal:?} {d}"
        );
        assert!(!s.tactics.in_spawn_area(goal, Some(1)));
        let mut rng = Rng::new(3);
        let state = start(TargetRef::None, &s.cx(0), &mut rng);
        let State::Via { via, .. } = state else {
            panic!("{state:?}");
        };
        // The waypoint is off the way, on the far side from him.
        let enemy = Vec3::new(45.0, 0.0, 30.0);
        assert!(via.distance_xz(enemy) >= 7.0, "{via:?}");
        assert!(via.z > enemy.z, "{via:?}");
    }

    #[test]
    fn with_the_resupply_switch_off_retreat_goes_to_the_pivot_and_never_gives_a_top_up() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        let mut world = Arc::try_unwrap(crate::v026g::bots::tactics::tests::field())
            .ok()
            .unwrap();
        world.map.zones.push(mapdata::Zone {
            kind: ZoneKind::Resupply,
            name: "resupply_0".into(),
            team: 0,
            position: Vec3::new(26.0, 0.0, 20.0),
            protection: None,
            damage_type: String::new(),
            damage: None,
            shapes: vec![mapdata::Shape {
                kind: mapdata::ShapeKind::Box,
                center: Vec3::new(20.0, 0.5, 20.0),
                rotation: mapdata::Rotation::IDENTITY,
                half: Vec3::new(0.85, 0.5, 0.65),
            }],
        });
        s.tactics = Tactics::new(Arc::new(world), 1.0);
        s.bot(0, 0, Vec3::new(35.0, 0.0, 22.0)).health = 0.3;
        s.enemy(1, 1, Vec3::new(65.0, 0.0, 33.0), Some(Source::Seen));
        let steps = s.run(0, PlayKind::Retreat, TargetRef::None, 200, 100, 4.0);
        let me = s.view.places[0].feet;
        assert!(me.distance_xz(Vec3::new(26.0, 0.0, 20.0)) < 2.5, "the pivot: {me:?}");
        assert!(
            steps
                .iter()
                .all(|s| !matches!(s, Step::Continue(i) if i.resupplied.is_some())),
            "no top-up with the play off"
        );
    }

    #[test]
    fn to_a_zone_with_a_box_it_goes_to_a_stand_and_holds_use_on_the_box_once_to_the_end() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        let mut world = Arc::try_unwrap(crate::v026g::bots::tactics::tests::field())
            .ok()
            .unwrap();
        // The pivot 6 m off the box, as on most maps.
        world.map.zones.push(mapdata::Zone {
            kind: ZoneKind::Resupply,
            name: "resupply_0".into(),
            team: 0,
            position: Vec3::new(26.0, 0.0, 20.0),
            protection: None,
            damage_type: String::new(),
            damage: None,
            shapes: vec![mapdata::Shape {
                kind: mapdata::ShapeKind::Box,
                center: Vec3::new(20.0, 0.5, 20.0),
                rotation: mapdata::Rotation::IDENTITY,
                half: Vec3::new(0.85, 0.5, 0.65),
            }],
        });
        s.tactics = Tactics::new(Arc::new(world), 1.0);
        s.tuning
            .plays
            .entry(PlayKind::Resupply)
            .or_insert_with(|| crate::v026g::bots::plays::default_tuning(PlayKind::Resupply))
            .numbers
            .insert(super::super::resupply::n::ON.name().into(), 1.0);
        s.bot(0, 0, Vec3::new(35.0, 0.0, 22.0)).health = 0.3;
        s.enemy(1, 1, Vec3::new(65.0, 0.0, 33.0), Some(Source::Seen));
        let steps = s.run(0, PlayKind::Retreat, TargetRef::None, 200, 100, 4.0);
        let me = s.view.places[0].feet;
        assert!(me.distance_xz(Vec3::new(20.0, 0.0, 20.0)) < 3.6, "{me:?}");
        assert!(s.cx(0).zone_press(s.view.places[0].eye(), 0).is_some());
        let held = steps
            .iter()
            .filter(|s| matches!(s, Step::Continue(i) if i.hold & key::USE != 0))
            .count();
        assert!((28..=36).contains(&held), "{held}");
        let given = steps
            .iter()
            .filter(|s| matches!(s, Step::Continue(i) if i.resupplied == Some(0)))
            .count();
        assert_eq!(given, 1);
    }

    /// The rework on: the kit's medkits counted for the match (`stock.rs`) take the place of the tip's count a life.
    #[test]
    fn it_falls_back_when_the_kit_has_no_medkit_left() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        with_zones(&mut s);
        s.bot(0, 0, Vec3::new(45.0, 0.0, 32.0)).health = 0.3;
        assert!(s.candidates(0).iter().all(|c| c.kind != PlayKind::Retreat));
        s.pantry.pressed(0, 0);
        s.pantry.pressed(0, 0);
        assert!(s.candidates(0).iter().any(|c| c.kind == PlayKind::Retreat));
    }

    #[test]
    fn exits_retreat_early_when_healed_with_medkits_left_but_not_when_empty() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        with_zones(&mut s);
        s.bot(0, 0, Vec3::new(45.0, 0.0, 32.0)).health = 0.3;
        s.enemy(1, 1, Vec3::new(65.0, 0.0, 33.0), Some(Source::Seen));
        let mut rng = Rng::new(7);
        let mut state = start(TargetRef::None, &s.cx(0), &mut rng);
        assert!(matches!(state, State::Going { .. } | State::Via { .. }));
        // Still hurt: keeps retreating.
        assert!(matches!(step(&mut state, TargetRef::None, &s.cx(0), &mut rng), Step::Continue(_)));
        // Healed to >= 0.75 with a medkit still left: exits Retreat immediately.
        s.view.places[0].health = 0.80;
        s.pantry.pressed(0, 0);
        assert_eq!(
            step(&mut state, TargetRef::None, &s.cx(0), &mut rng),
            Step::Done("healed before resupply")
        );
        // Healed to >= 0.75 but with 0 medkits left and the enemy in sight: keeps retreating to resupply (not safe
        // again).
        s.pantry.pressed(0, 0);
        assert!(matches!(
            step(&mut state, TargetRef::None, &s.cx(0), &mut rng),
            Step::Continue(_)
        ));
    }

    /// A bot with no medkit, hurt and under fire, that falls back.
    fn no_medkit_retreat(health: f32) -> (Scenario, State, Rng) {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        with_zones(&mut s);
        s.bot(0, 0, Vec3::new(45.0, 0.0, 32.0)).health = health;
        s.enemy(1, 1, Vec3::new(65.0, 0.0, 33.0), Some(Source::Seen));
        s.pantry.pressed(0, 0);
        s.pantry.pressed(0, 0);
        assert_eq!(super::super::heal::medkits_left(&s.cx(0)), 0);
        assert!(s.candidates(0).iter().any(|c| c.kind == PlayKind::Retreat));
        s.current = Some((PlayKind::Retreat, TargetRef::None, s.view.clock));
        let mut rng = Rng::new(7);
        let state = start(TargetRef::None, &s.cx(0), &mut rng);
        assert!(matches!(state, State::Going { .. } | State::Via { .. }));
        (s, state, rng)
    }

    #[test]
    fn with_no_medkit_it_ends_safe_again_at_safe_at_with_no_enemy_near() {
        let (mut s, mut state, mut rng) = no_medkit_retreat(0.15);
        assert!(matches!(step(&mut state, TargetRef::None, &s.cx(0), &mut rng), Step::Continue(_)));
        // 10 s on, nobody sensed since: under `safe_at` it goes on.
        s.view.clock += 10_000;
        s.view.places[0].health = 0.40;
        assert!(!safe_again(&s.cx(0)));
        assert!(matches!(step(&mut state, TargetRef::None, &s.cx(0), &mut rng), Step::Continue(_)));
        // Mended to `safe_at`: it ends before its resupply, with no medkit.
        s.view.places[0].health = 0.45;
        assert_eq!(step(&mut state, TargetRef::None, &s.cx(0), &mut rng), Step::Done("safe again"));
        // Not a new entry: over `below`.
        s.current = None;
        assert!(s.candidates(0).iter().all(|c| c.kind != PlayKind::Retreat));
    }

    #[test]
    fn at_safe_at_in_sight_or_hearing_of_an_enemy_it_keeps_falling_back() {
        let (mut s, mut state, mut rng) = no_medkit_retreat(0.30);
        s.view.places[0].health = 0.45;
        // The enemy in sight now.
        assert!(!safe_again(&s.cx(0)));
        assert!(matches!(step(&mut state, TargetRef::None, &s.cx(0), &mut rng), Step::Continue(_)));
        // Seen 3 s ago: no longer under fire (2 s), but seen within `safe_seen_s` (5 s).
        s.view.clock += 3_000;
        assert!(!under_fire(&s.cx(0)));
        assert!(matches!(step(&mut state, TargetRef::None, &s.cx(0), &mut rng), Step::Continue(_)));
        // 6 s on, another enemy heard now: under fire.
        s.view.clock += 3_000;
        s.enemy(2, 1, Vec3::new(70.0, 0.0, 20.0), Some(Source::Heard));
        assert!(under_fire(&s.cx(0)));
        assert!(matches!(step(&mut state, TargetRef::None, &s.cx(0), &mut rng), Step::Continue(_)));
        // 3 s more and nobody sensed: safe again.
        s.view.clock += 3_000;
        assert_eq!(step(&mut state, TargetRef::None, &s.cx(0), &mut rng), Step::Done("safe again"));
    }

    #[test]
    fn at_its_resupply_zone_it_stays_for_the_resupply_even_when_safe_again() {
        let (mut s, _, mut rng) = no_medkit_retreat(0.30);
        s.view.clock += 10_000;
        s.view.places[0].health = 0.45;
        assert!(safe_again(&s.cx(0)));
        let mut state = State::Staying {
            until: s.view.clock + 5_000,
            zone: Some(0),
            press: Press::Idle,
            since: s.view.clock,
        };
        assert!(matches!(step(&mut state, TargetRef::None, &s.cx(0), &mut rng), Step::Continue(_)));
    }

    /// The review's case: a sight at 0 s, a mate's callout of the same enemy at 0.6 s (a told report replaces a sight
    /// 0.5 s old, `source` and `time` with it). The bot keeps falling back until `safe_seen_s` after the sight, not the
    /// callout's 0.6 s.
    #[test]
    fn a_callout_after_the_sight_does_not_shorten_the_seen_window() {
        use crate::v026g::bots::know::Percept;
        let (mut s, mut state, mut rng) = no_medkit_retreat(0.30);
        s.view.places[0].health = 0.45;
        let sight = s.view.clock;
        let told = sight + 600;
        let at = Vec3::new(65.0, 0.0, 33.0);
        s.memory.update(
            &[Percept { who: 1, at, error_m: 3.0, time: told, source: Source::Told { by: 3 }, busy: false }],
            told,
            |_| 200,
            3_000,
            20_000,
        );
        let track = *s.memory.tracks().iter().find(|t| t.who == 1).unwrap();
        assert_eq!((track.source, track.time, track.last_seen), (Source::Told { by: 3 }, told, Some(sight)));
        for (after_ms, safe) in [(2_100, false), (4_900, false), (5_100, true)] {
            s.view.clock = sight + after_ms;
            assert_eq!(safe_again(&s.cx(0)), safe, "{after_ms} ms after the sight");
        }
        s.view.clock = sight + 4_900;
        assert!(matches!(step(&mut state, TargetRef::None, &s.cx(0), &mut rng), Step::Continue(_)));
        s.view.clock = sight + 5_100;
        assert_eq!(step(&mut state, TargetRef::None, &s.cx(0), &mut rng), Step::Done("safe again"));
    }

    /// No tuning can end a Retreat at `safe_at` into a new entry: `safe_at` at or under `below` is refused.
    #[test]
    fn a_tuning_with_safe_at_not_over_below_is_refused() {
        let mut tuning = crate::v026g::bots::tuning::Tuning::default();
        assert!(tuning.validate().is_ok());
        let retreat = tuning.plays.get_mut(&PlayKind::Retreat).unwrap();
        retreat.numbers.insert(n::SAFE_AT.name().into(), 0.35);
        let err = tuning.validate().unwrap_err();
        assert!(err.contains("safe_at"), "{err}");
        let retreat = tuning.plays.get_mut(&PlayKind::Retreat).unwrap();
        retreat.numbers.insert(n::BELOW.name().into(), 0.30);
        assert!(tuning.validate().is_ok());
    }

    /// Live 7ddf8190 bot 10's shape: taken under fire with own health 0.15 (the pain pool; body 0.33) and no medkit.
    /// Before, it walked on to its resupply (22 s). With the client's mending (body 0.03 a second up to half, pain 0.10 a
    /// second, both 8 s after the last hit), it ends 8-16 s after its last hit, the enemy out of sight.
    #[test]
    fn the_live_long_retreat_ends_8_to_16_s_after_its_last_hit() {
        use crate::v026g::bots::pools::Pools;
        let (mut s, mut state, mut rng) = no_medkit_retreat(0.33);
        let hit = s.view.clock;
        let mut ended = None;
        for tick in 0..60u32 {
            let t = tick as f32 * 0.5;
            let mend = (t - 8.0).max(0.0);
            s.pools = Some(Pools {
                body: (0.326 + 0.03 * mend).min(0.5),
                pain: (0.152 + 0.10 * mend).min(1.0),
                ..Pools::FULL
            });
            s.view.clock = hit + tick * 500;
            if tick == 0 {
                assert!((s.cx(0).health() - 0.152).abs() < 1e-3);
            }
            match step(&mut state, TargetRef::None, &s.cx(0), &mut rng) {
                Step::Continue(_) => {}
                Step::Done(why) => {
                    ended = Some((t, why));
                    break;
                }
                other => panic!("{other:?} at {t} s"),
            }
        }
        let (t, why) = ended.expect("ends");
        assert_eq!(why, "safe again");
        assert!((8.0..=16.0).contains(&t), "{t}");
    }

    #[test]
    fn urgency_tightens_retreat_in_final_45s_and_near_push_commit_but_respects_no_respawn() {
        use crate::v026g::bots::push::{Push, Target};

        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        with_zones(&mut s);
        s.bot(0, 0, Vec3::new(45.0, 0.0, 32.0)).health = 0.25;
        s.pantry.pressed(0, 0);
        s.pantry.pressed(0, 0); // dry on medkits
        s.sig.time_left_s = 30.0;
        s.sig.score_gap = Some(-2.0);

        // Final 45 s while trailing and can_respawn: 0.25 HP holds fight (>= 0.15).
        s.view.standing.set_can_respawn([true, true]);
        assert!(
            s.candidates(0).iter().all(|c| c.kind != PlayKind::Retreat),
            "final 45 s trailing should not retreat at 0.25 HP"
        );

        // Critical < 0.15 HP still retreats even in final 45 s.
        s.view.places[0].health = 0.14;
        assert!(
            s.candidates(0).iter().any(|c| c.kind == PlayKind::Retreat),
            "critical 0.14 HP must still retreat"
        );

        // TDM with !can_respawn: NEVER overrides survival even in final 45 s.
        s.view.places[0].health = 0.25;
        s.view.standing.set_can_respawn([false, true]);
        assert!(
            s.candidates(0).iter().any(|c| c.kind == PlayKind::Retreat),
            "!can_respawn in TDM must keep 0.35 retreat threshold"
        );

        // Push::Commit member within 25 m of push target with health >= 0.20 holds fight.
        let mut b = Scenario::field(Mode::Teams(TeamMode::Batteries));
        with_zones(&mut b);
        b.bot(0, 0, Vec3::new(45.0, 0.0, 32.0)).health = 0.24;
        b.pantry.pressed(0, 0);
        b.pantry.pressed(0, 0);
        b.sig.time_left_s = 300.0;
        b.sig.score_gap = Some(-1.0);
        let target = Target::Container { id: 1, at: Vec3::new(60.0, 0.0, 32.0), batteries: 2 };
        b.team.orders.push = Push::Commit { target, taker: 0, escorts: vec![2], short_since: None, second: None };
        assert!(
            b.candidates(0).iter().all(|c| c.kind != PlayKind::Retreat),
            "Push::Commit member 15 m from target at 0.24 HP stays in fight"
        );

        // Below 0.20 HP (outside final 45 s): retreats even in Push::Commit.
        b.view.places[0].health = 0.18;
        assert!(
            b.candidates(0).iter().any(|c| c.kind == PlayKind::Retreat),
            "Push::Commit member at 0.18 HP (< 0.20) still retreats"
        );

        // Farther than 25 m from push target: normal 0.35 threshold applies.
        b.view.places[0].health = 0.24;
        b.view.places[0].feet = Vec3::new(25.0, 0.0, 32.0); // 35 m from target
        assert!(
            b.candidates(0).iter().any(|c| c.kind == PlayKind::Retreat),
            "Push::Commit member 35 m from target still retreats at 0.24 HP"
        );
    }

    #[test]
    fn state_via_skips_detour_waypoint_shut_by_newly_active_damage_zone() {
        use crate::v026g::bots::live_zones::{FieldId, FieldKind, FieldPhase, WorldField};
        use mapdata::{Rotation, Shape, ShapeKind};
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 20.0)).health = 0.25;
        let via = Vec3::new(30.0, 0.0, 25.0);
        let goal = Vec3::new(10.0, 0.0, 30.0);
        let grid = s.tactics.world.grid.clone();
        s.tactics.hazards.set_fields(
            &[WorldField {
                id: FieldId(1),
                kind: FieldKind::Spring,
                shape: Shape {
                    kind: ShapeKind::Cylinder,
                    center: Vec3::new(via.x, 1.0, via.z),
                    rotation: Rotation::IDENTITY,
                    half: Vec3::new(3.0, 2.0, 3.0),
                },
                phase: FieldPhase::Damaging { until: None },
                hit: crate::v026g::bots::tests::standin_fields::standin_hit(),
            }],
            &grid,
            0,
        );
        let mut rng = Rng::new(1);
        let mut state = State::Via { via, goal, zone: None };
        let stepped = step(&mut state, TargetRef::None, &s.cx(0), &mut rng);
        assert!(matches!(state, State::Going { goal: g, .. } if g == goal), "must skip damaged via waypoint: {state:?}");
        assert!(matches!(stepped, Step::Continue(Intent { go: Go::To { at, .. }, .. }) if at == goal));
    }
}
