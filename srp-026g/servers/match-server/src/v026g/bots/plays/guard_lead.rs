//! Play 18, guard the lead (`player_bots_behaviour.md` §3 play 18; §4
//! "little time left: the winning team defends"): in the battery modes, in
//! the last ~2 minutes, with our side ahead, 1-2 bots hold a spot 12-20 m
//! from our container with a sight line to it, crouched, looking at the
//! container and at the way the enemy comes to it, to stop a late denial
//! (play 16). The only time bots guard their base, and never on top of the
//! container (players within 12 m of their own container fared worst).
//!
//! - Two slots per container, so at most two guards.
//! - The spot: `SpotQuery` round our container with a sight line to it
//!   (one that ends on its box: the box is solid in the sight tree),
//!   off every enemy spawn area, picked at random among the best few and
//!   away from a teammate's. The look turns between the container and its
//!   approach every few seconds (drawn); every 35-60 s (drawn) it moves
//!   to another spot, never the same one (humans learn a spot fast, play
//!   15's rule).
//! - It holds till the end, or until a theft (play 2's alarm answers it),
//!   or the lead is gone.
//!
//! **The container holder** (Cologne CG-1, CG-12): at any time, one more
//! slot ([`HOLDER_SLOT`], [`is_holder`]) for a scored need to hold our
//! container: it holds batteries, and a battery of ours was taken this
//! match (`TeamKnowledge::thefts_match`, by anyone), or one in the last
//! 60 s, or an enemy is known within `holder_near_m` of it. The score is
//! the guard's own (near, personality, health) times the need: the
//! batteries at stake ([`HOLDER_STAKES`]) times the thefts
//! ([`HOLDER_THEFTS`]). Its spot is a guard's, kept within
//! `holder_face_deg` of the way a thief comes: the best of the thieves'
//! lanes near the container (`HumanLanes::thief_lane`), else toward the
//! enemy container. It stays `Rank::Objective`, above every fight-band
//! play (a Crossfire elsewhere does not take it); a theft does not end it
//! (the alarm takes others), and it ends when the need has been off for `holder_off_s`. With
//! 2 or fewer of the team alive and a battery lying loose, no holder (until
//! the commander's role budget, CG-13, decides it).

use super::{
    Candidate, Ctx, Family, Has, Intent, Look, Num, Pace, Play, PlayKind, PlayTuning, Rank, Rng, SlotKey, Step, TargetRef, Vec3,
    considerations,
};
use mapdata::UseStand;
use crate::v026g::bots::curve::{Consideration, Curve, Input, Score};
use crate::v026g::bots::tactics::SpotQuery;

super::num::numbers! { GuardLead {
    SPOT_MIN_M = 12.0,
    SPOT_MAX_M = 20.0,
    SPOT_SAMPLES = 64.0,
    /// Picked at random among this many of the best spots.
    SPOT_PICK = 4.0,
    /// Spots higher than the container weigh this much more per metre.
    PREFER_HIGH = 0.3,
    /// Spots on the storeys over the anchor are looked at up to this many metres
    /// over it (0: only the floor the grid finds, at most 2 m over it). GUESS: 8 m,
    /// a storey or two (the players' heights span 9-18 m a map); V-S2a.
    UP_M = 8.0,
    /// Not within this of a teammate.
    APART_M = 5.0,
    /// The approach watched: this far from the container toward theirs.
    APPROACH_M = 15.0,
    /// The look turns between the container and the approach this often.
    GLANCE_MIN_S = 3.0,
    GLANCE_MAX_S = 7.0,
    /// Another spot this often, at least `move_apart_m` from the last.
    MOVE_MIN_S = 35.0,
    MOVE_MAX_S = 60.0,
    MOVE_APART_M = 6.0,
    REACH_M = 1.5,
    /// A theft this recent keeps guards off (the alarm goes first).
    THEFT_RECENT_S = 30.0,
    /// The container holder (CG-1, CG-12). GUESS (2026-10-25) each:
    /// an enemy known this near our container turns the need on;
    HOLDER_NEAR_M = 20.0,
    /// the thieves' lane cells looked at, within this of the container;
    HOLDER_LANE_M = 30.0,
    /// its spots within this of the way a thief comes, seen from the box;
    HOLDER_FACE_DEG = 60.0,
    /// the need off this long ends the hold;
    HOLDER_OFF_S = 20.0,
    /// quiet window (seconds) after the last theft before holder_need decays off when no enemy is near;
    HOLDER_QUIET_S = 75.0,
    /// F6: above 0 (on by default), a holder's spot must also see a body at the container's use
    /// stand nearest the way a thief comes, not only the box: 43-49 % of the spots that see the
    /// box do not see the stand (`boxprobe ringsee`, Vector Laboratory). Where no spot does, the
    /// box rule stays (`stand_sight::counts`).
    STAND_SIGHT = 1.0,
}}

/// A holder's spots checked against the thief's stand at most per pick (two rays each).
const STAND_CHECKS: usize = 24;
/// The height of a standing thief's chest over his feet, metres (the head is [`still_eye`]'s).
const CHEST_M: f32 = 1.0;

/// How the holder's stand-sight picks went (the bench's tally): picks with the rule on, those
/// that kept spots seeing the stand, and those that found none and fell back to the box rule.
#[cfg(test)]
pub(crate) mod stand_sight {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 3] = [AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)];

    pub(super) fn count(kept: bool) {
        COUNTS[0].fetch_add(1, Ordering::Relaxed);
        COUNTS[if kept { 1 } else { 2 }].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> [u64; 3] {
        [0, 1, 2].map(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// The container holder's slot key: `HOLDER_SLOT` plus the container's id
/// (the end-game guards' keys are twice the id and the next).
const HOLDER_SLOT: u32 = 0x100;

/// The holder's need by the batteries at stake in our container (0, 1, 2,
/// 3 or more). GUESS (2026-10-25).
const HOLDER_STAKES: [f32; 4] = [0.0, 0.5, 0.75, 1.0];

/// The holder's need by the batteries of ours taken this match (0, 1, 2 or
/// more): with none, only an enemy by the container or a fresh theft turns
/// it on. GUESS (2026-10-25).
const HOLDER_THEFTS: [f32; 3] = [0.6, 0.85, 1.0];

/// Whether a slot is the container holder's (not one of the end-game
/// guards').
pub(crate) fn is_holder_slot(slot: SlotKey) -> bool {
    slot.kind == PlayKind::GuardLead && slot.key >= HOLDER_SLOT
}

/// Whether a play is the container holder's: GuardLead on a container in
/// a [`HOLDER_SLOT`] key (the end-game guards' keys are below it). Pure,
/// for the commander's role budget (CG-13, at most one holder), which sees
/// only candidates and assignments.
#[cfg(test)]
fn is_holder(kind: PlayKind, target: TargetRef, slot: Option<SlotKey>) -> bool {
    kind == PlayKind::GuardLead
        && matches!(target, TargetRef::Container(_))
        && slot.is_some_and(is_holder_slot)
}

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Objective,
        considerations: vec![
            // Full in the last two minutes, 0 above three.
            Consideration::new(
                Input::TimeLeft,
                0.0,
                180.0,
                Curve::Piecewise {
                    points: vec![(0.0, 1.0), (0.67, 1.0), (0.83, 0.3), (1.0, 0.0)],
                },
            ),
            // Ahead by one or more; never level or behind.
            Consideration::new(Input::ScoreGap, 0.0, 1.0, Curve::Step { at: 1.0 }),
            considerations::near(150.0),
            considerations::personality(),
            considerations::health_above(0.2),
        ],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::GuardLead,
    family: Family::Hold,
    seeks_fight: true,
    holds_angle: true,
    takes_post: false,
    keeps_alive: false,
    attacks_container: false,
    needs: Has::Base,
    tuning,
    numbers: NUMBERS,
};

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if !cx.view.objective().has_items() || cx.view.objective().carries(cx.me) {
        return;
    }
    let Some(ours) = cx.own_container() else {
        return;
    };
    out.extend(holder_candidate(cx, ours.id, ours.at));
    if cx.sig.score_gap.is_none_or(|gap| gap <= 0.0)
        || cx.sig.since_theft_s < cx.num(n::THEFT_RECENT_S)
    {
        return;
    }
    let team_size = cx
        .view
        .places
        .iter()
        .filter(|p| p.present && p.scope() == cx.me.scope())
        .count();
    let max_slots = if (cx.sig.score_gap.is_some_and(|gap| gap >= 3.0) && cx.sig.time_left_s > 60.0) || team_size <= 5 {
        1
    } else {
        2
    };
    let key = u32::from(ours.id) * 2;
    for slot in [key, key + 1].into_iter().take(max_slots) {
        out.extend(cx.candidate(
            PlayKind::GuardLead,
            TargetRef::Container(ours.id),
            Some(slot),
        ));
    }
}

/// The need to hold our container (at `container`), and how much (`None`:
/// none): [`HOLDER_STAKES`] times [`HOLDER_THEFTS`], decaying after
/// `holder_quiet_s` with no recent theft or nearby enemy.
fn holder_need(cx: &Ctx, container: Vec3) -> Option<f32> {
    let ours = cx.own_container()?;
    if ours.batteries == 0 {
        return None;
    }
    let thefts = cx.team.stolen.thefts_match as usize;
    let quiet_ms = (cx.num(n::HOLDER_QUIET_S) * 1000.0) as u32;
    // `TeamKnowledge::thefts` keeps the last 60 s; `last_theft_ms` extends through
    // `holder_quiet_s` without locking a holder for the entire rest of the match.
    let recent_theft = !cx.team.stolen.thefts.is_empty()
        || cx
            .team
            .stolen.last_theft_ms
            .is_some_and(|at| cx.now.saturating_sub(at) <= quiet_ms);
    let near = cx.enemies_near(container, cx.num(n::HOLDER_NEAR_M)) > 0;
    (recent_theft || near)
        .then(|| HOLDER_STAKES[ours.batteries.min(3)] * HOLDER_THEFTS[thefts.min(2)])
}

/// The container holder's candidate for our container `id` at `at`.
fn holder_candidate(cx: &Ctx, id: u8, at: Vec3) -> Option<Candidate> {
    // [fix-team 4 `mods.comeback`] Behind late, the team needs points: no bot is kept at home holding ours (16 local matches
    // at 9694ea576: late and 2-8 behind, 7 of 113 living bots guarded their own container).
    if let Some(rule) = cx.tuning.mods.comeback
        && cx.sig.behind_late() >= rule.holder_off_behind_late
    {
        crate::v026g::bots::team::comeback_counts::add(crate::v026g::bots::team::comeback_counts::Count::HolderOffBehindLate, 1);
        return None;
    }
    let need = holder_need(cx, at)?;
    // Temporary, until the role budget (CG-13) gives the same and a test
    // pins it there: the last two never hold while a battery lies loose.
    let alive = cx.view.mates_of(cx.me.scope()).count();
    let loose = (0..cx.view.batteries.len()).any(|b| cx.battery_lying(b).is_some());
    if alive <= 2 && loose {
        return None;
    }
    // The guard's considerations, its time and lead taken as met.
    let mut candidate = cx.candidate_given(
        PlayKind::GuardLead,
        TargetRef::Container(id),
        Some(HOLDER_SLOT + u32::from(id)),
        &[(Input::TimeLeft, 0.0), (Input::ScoreGap, 1.0)],
    )?;
    candidate.score = Score::new(candidate.score.get() * need);
    (!candidate.score.is_zero()).then_some(candidate)
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    NoSpot,
    Going {
        spot: Vec3,
        move_at: u32,
        hold: Hold,
    },
    Holding {
        spot: Vec3,
        move_at: u32,
        at_container: bool,
        glance_at: u32,
        hold: Hold,
    },
}

/// Whose rules a guard keeps: the end-game guard's, or the container
/// holder's (decided at its start: the need on then), and since when the
/// holder's need is off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Hold {
    EndGame,
    Holder { off_since: Option<u32> },
}

impl Ctx<'_> {
    /// A guard spot round `container`, not within `move_apart_m` of `last`.
    fn guard_spot(
        &self,
        container: Vec3,
        last: Option<Vec3>,
        face: Option<Vec3>,
        rng: &mut Rng,
    ) -> Option<Vec3> {
        let num = |number| self.num(number);
        let query = SpotQuery {
            sight_to: Some(container),
            // The container's box is solid in the sight tree: a sight line
            // to it ends on its faces.
            sight_body: self.tactics.container_body(container),
            prefer_high: num(n::PREFER_HIGH),
            up_m: num(n::UP_M),
            side: self.bot.map_side,
            samples: num(n::SPOT_SAMPLES) as usize,
            ..SpotQuery::ring(container, num(n::SPOT_MIN_M), num(n::SPOT_MAX_M))
        };
        let pick = num(n::SPOT_PICK) as usize;
        // Ask up to `query.samples` so unreachable high ledges (`WayTo::Never`) cannot crowd out
        // reachable ground spots when `prefer_high` ranks ledges first.
        let ask = query.samples;
        let found: Vec<Vec3> = self
            .tactics
            .spots(&query, self.now, ask, rng)
            .into_iter()
            .map(|spot| spot.at)
            .filter(|&at| self.reachable_spot(at))
            .filter(|&at| self.friends_near(at, num(n::APART_M)) == 0)
            .filter(|&at| !self.spot_taken(at, super::goals::APART_M))
            .filter(|&at| last.is_none_or(|last| last.distance_xz(at) >= num(n::MOVE_APART_M)))
            .collect();
        // The holder's: those facing the way a thief comes. None facing: any
        // spot for the first, else the one it has (`None`).
        let facing = |at: Vec3| {
            face.is_none_or(|face| {
                let yaw = |p: Vec3| (p.z - container.z).atan2(p.x - container.x);
                let off = (yaw(at) - yaw(face)).rem_euclid(std::f32::consts::TAU);
                off.min(std::f32::consts::TAU - off) <= num(n::HOLDER_FACE_DEG).to_radians()
            })
        };
        let pool: Vec<Vec3> = if found.iter().any(|&at| facing(at)) {
            found.into_iter().filter(|&at| facing(at)).collect()
        } else if face.is_some() && last.is_some() {
            Vec::new()
        } else {
            found
        };
        let stand = face
            .filter(|_| num(n::STAND_SIGHT) > 0.0)
            .and_then(|face| self.thief_stand(container, face));
        let spots: Vec<Vec3> = match stand {
            Some(stand) => {
                let seeing: Vec<Vec3> = pool
                    .iter()
                    .take(STAND_CHECKS)
                    .copied()
                    .filter(|&at| self.sees_stand(at, &stand))
                    .take(pick)
                    .collect();
                #[cfg(test)]
                if !pool.is_empty() {
                    stand_sight::count(!seeing.is_empty());
                }
                if seeing.is_empty() {
                    pool.into_iter().take(pick).collect()
                } else {
                    seeing
                }
            }
            None => pool.into_iter().take(pick).collect(),
        };
        (!spots.is_empty()).then(|| spots[rng.below(spots.len())])
    }

    /// The use stand of the container at `container` nearest `approach`, where a thief coming
    /// that way stands.
    fn thief_stand(&self, container: Vec3, approach: Vec3) -> Option<UseStand> {
        let id = self
            .view
            .containers
            .iter()
            .find(|c| c.at.distance_xz(container) < 0.5)?
            .id;
        self.use_stands(id)
            .iter()
            .min_by(|a, b| {
                a.feet
                    .distance_xz(approach)
                    .total_cmp(&b.feet.distance_xz(approach))
                    .then(a.feet.x.total_cmp(&b.feet.x))
                    .then(a.feet.z.total_cmp(&b.feet.z))
            })
            .copied()
    }

    /// Whether a holder crouched at `spot` sees a body standing at `stand` (head or chest).
    fn sees_stand(&self, spot: Vec3, stand: &UseStand) -> bool {
        use crate::v026g::bots::view::still_eye;
        let eye = still_eye(spot, true);
        self.tactics.sees(eye, still_eye(stand.feet, false))
            || self
                .tactics
                .sees(eye, stand.feet + Vec3::new(0.0, CHEST_M, 0.0))
    }

    /// The way a thief comes to our container: the best of the thieves'
    /// lanes near it, else toward the enemy container.
    fn holder_approach(&self, container: Vec3) -> Vec3 {
        let within = self.num(n::HOLDER_LANE_M);
        self.team
            .enemies.humans
            .thief_lane(container, within, self.now)
            .first()
            .map_or_else(|| self.guard_approach(container), |&(at, _)| at)
    }

    /// The way the enemy comes to our container: toward theirs.
    fn guard_approach(&self, container: Vec3) -> Vec3 {
        let theirs = self
            .view
            .containers
            .iter()
            .find(|c| !c.is_of(self.me.side))
            .map(|c| c.at);
        let Some(theirs) = theirs else {
            return container;
        };
        let d = container.distance_xz(theirs).max(0.1);
        let m = self.num(n::APPROACH_M).min(d);
        container + (theirs - container) * (m / d)
    }
}

fn draw_ms(cx: &Ctx, rng: &mut Rng, lo: Num, hi: Num) -> u32 {
    (rng.range(cx.num(lo), cx.num(hi)) * 1000.0) as u32
}

/// A guard's start. Its rules are the slot's: a holder's slot is a holder
/// whatever the need is at this instant (its own end is the need off for
/// `holder_off_s`), and an end-game guard's slot is never one (the need
/// turning on after it was given the play does not change its end).
pub(super) fn start(target: TargetRef, slot: Option<SlotKey>, cx: &Ctx, rng: &mut Rng) -> State {
    let Some(container) = cx.point_of(target) else {
        return State::NoSpot;
    };
    let hold = if slot.is_some_and(is_holder_slot) {
        Hold::Holder { off_since: None }
    } else {
        Hold::EndGame
    };
    match cx.guard_spot(container, None, face(cx, hold, container), rng) {
        Some(spot) => State::Going {
            spot,
            move_at: cx.now + draw_ms(cx, rng, n::MOVE_MIN_S, n::MOVE_MAX_S),
            hold,
        },
        None => State::NoSpot,
    }
}

/// The way a guard of `hold`'s rules faces: the holder's spots and look
/// face a thief's way; an end-game guard's spots face anywhere.
fn face(cx: &Ctx, hold: Hold, container: Vec3) -> Option<Vec3> {
    matches!(hold, Hold::Holder { .. }).then(|| cx.holder_approach(container))
}

pub(super) fn step(state: &mut State, target: TargetRef, cx: &Ctx, rng: &mut Rng) -> Step {
    let num = |number| cx.num(number);
    let Some(container) = cx.point_of(target) else {
        return Step::Failed("no container of ours");
    };
    let hold = match state {
        State::NoSpot => return Step::Failed("no spot with a sight line"),
        State::Going { hold, .. } | State::Holding { hold, .. } => hold,
    };
    match hold {
        Hold::EndGame => {
            let started = cx.bot.current.map_or(cx.now, |(_, _, since)| since);
            if cx.team.stolen.thefts.iter().any(|t| t.time >= started) {
                return Step::Done("a theft: the alarm answers it");
            }
            if cx.sig.score_gap.is_none_or(|gap| gap <= 0.0) {
                return Step::Done("the lead is gone");
            }
        }
        Hold::Holder { off_since } => {
            let started = cx.bot.current.map_or(cx.now, |(_, _, since)| since);
            if cx.team.stolen.thefts.iter().any(|t| t.time >= started) {
                log::debug!(
                    "guard_lead: bot {} ends holder on fresh theft at {} ms",
                    cx.me.place,
                    cx.now
                );
                return Step::Done("a theft: the alarm answers it");
            }
            if holder_need(cx, container).is_some() {
                *off_since = None;
            } else {
                let since = *off_since.get_or_insert(cx.now);
                if cx.now >= since + (num(n::HOLDER_OFF_S) * 1000.0) as u32 {
                    log::debug!(
                        "guard_lead: bot {} ends holder after quiet/no-need window at {} ms",
                        cx.me.place,
                        cx.now
                    );
                    return Step::Done("no need to hold the container");
                }
            }
        }
    }
    let hold = *hold;
    // Time to move on: another spot (none found: this one a while more).
    if let State::Going { spot, move_at, .. } | State::Holding { spot, move_at, .. } = *state
        && cx.now >= move_at
    {
        let next = cx.guard_spot(container, Some(spot), face(cx, hold, container), rng);
        let move_at = cx.now + draw_ms(cx, rng, n::MOVE_MIN_S, n::MOVE_MAX_S);
        *state = State::Going {
            spot: next.unwrap_or(spot),
            move_at,
            hold,
        };
    }
    match *state {
        State::NoSpot => Step::Failed("no spot with a sight line"),
        State::Going { spot, move_at, .. } => {
            if cx.me.feet.distance_xz(spot) <= num(n::REACH_M) {
                *state = State::Holding {
                    spot,
                    move_at,
                    at_container: true,
                    glance_at: cx.now + draw_ms(cx, rng, n::GLANCE_MIN_S, n::GLANCE_MAX_S),
                    hold,
                };
                return Step::Continue(Intent::stay().crouched().looking(Look::At(container)));
            }
            Step::Continue(Intent::to(spot, cx.pace_toward(spot)).within(num(n::REACH_M) * 0.7))
        }
        State::Holding {
            spot,
            move_at,
            mut at_container,
            mut glance_at,
            ..
        } => {
            if cx.now >= glance_at {
                at_container = !at_container;
                glance_at = cx.now + draw_ms(cx, rng, n::GLANCE_MIN_S, n::GLANCE_MAX_S);
                *state = State::Holding {
                    spot,
                    move_at,
                    at_container,
                    glance_at,
                    hold,
                };
            }
            let look = if at_container {
                container
            } else {
                face(cx, hold, container).unwrap_or_else(|| cx.guard_approach(container))
            };
            let intent = if cx.me.feet.distance_xz(spot) > num(n::REACH_M) * 2.0 {
                Intent::to(spot, Pace::Walk).within(num(n::REACH_M) * 0.7)
            } else {
                Intent::stay()
            };
            Step::Continue(intent.crouched().looking(Look::At(look)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Go, Place, default_tuning};
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::know::{Source, Theft};
    use crate::v026g::bots::side::Scope;
    use crate::v026g::bots::team::{Asking, Commit, assign};
    use crate::v026g::bots::objective::{Mode, TeamMode};
    use crate::v026g::bots::view::{BatteryState, MatchTime, still_eye};

    const OURS: Vec3 = Vec3::new(12.0, 0.0, 30.0);

    /// Ahead 3 to 2 with 90 s left; 6 team-0 bots (8v8-scale team size, `team_size > 5`).
    fn scene() -> Scenario {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, Vec3::new(30.0, 0.0, 35.0));
        s.bot(2, 0, Vec3::new(32.0, 0.0, 30.0));
        s.bot(4, 0, Vec3::new(34.0, 0.0, 36.0));
        s.bot(6, 0, Vec3::new(2.0, 0.0, 4.0));
        s.bot(8, 0, Vec3::new(4.0, 0.0, 4.0));
        s.bot(10, 0, Vec3::new(6.0, 0.0, 4.0));
        s.time_left(90.0).points(3, 2);
        s
    }

    fn guards(s: &Scenario, place: Place) -> Vec<Candidate> {
        let mut out = Vec::new();
        candidates(&s.cx(place), &mut out);
        out
    }

    #[test]
    fn guards_only_late_ahead_and_with_no_fresh_theft() {
        let found = guards(&scene(), 0);
        assert_eq!(found.len(), 2, "{found:#?}");
        assert!(found.iter().all(|c| c.target == TargetRef::Container(0)));
        let mut s = scene();
        s.points(2, 3);
        assert!(guards(&s, 0).is_empty(), "behind");
        s.points(2, 2);
        assert!(guards(&s, 0).is_empty(), "level");
        let mut s = scene();
        s.time_left(400.0);
        assert!(guards(&s, 0).is_empty(), "too early");
        let mut s = scene();
        s.sig.since_theft_s = 5.0;
        assert!(guards(&s, 0).is_empty(), "a theft first");
        let mut s = scene();
        s.view.mode = Mode::Teams(TeamMode::TeamDeathmatch);
        assert!(guards(&s, 0).is_empty());
    }

    #[test]
    fn at_most_two_guards() {
        let s = scene();
        let asking = [0, 2, 4]
            .into_iter()
            .map(|place| Asking {
                place,
                candidates: guards(&s, place),
                current: None,
                commit: Commit::Free,
            })
            .collect();
        assert_eq!(assign(asking, s.view.clock).len(), 2);
    }

    #[test]
    fn it_holds_a_spot_in_sight_of_the_container_looks_about_and_moves_on() {
        let mut s = scene();
        let steps = s.run(
            0,
            PlayKind::GuardLead,
            TargetRef::Container(0),
            300,
            300,
            3.5,
        );
        assert!(
            steps.iter().all(|s| matches!(s, Step::Continue(_))),
            "{:?}",
            steps.last()
        );
        // The spots it went to: 12-20 m off, seeing the container.
        let mut spots: Vec<Vec3> = Vec::new();
        for step in &steps {
            if let Step::Continue(Intent {
                go: Go::To { at, .. },
                ..
            }) = step
                && spots.last().is_none_or(|last| last.distance_xz(*at) > 0.1)
            {
                spots.push(*at);
            }
        }
        assert!(spots.len() >= 2, "it moved on: {spots:?}");
        for spot in &spots {
            let d = spot.distance_xz(OURS);
            assert!((11.5..=20.5).contains(&d), "{spot:?}");
            let eye = still_eye(*spot, true);
            assert!(s.tactics.sees(eye, OURS + Vec3::new(0.0, 1.0, 0.0)));
        }
        assert!(spots[1].distance_xz(spots[0]) >= 6.0);
        // Crouched, still, looking at the container and at its approach.
        let looks: Vec<Vec3> = steps
            .iter()
            .filter_map(|s| match s {
                Step::Continue(Intent {
                    go: Go::Stay,
                    crouch: true,
                    look: Look::At(at),
                    ..
                }) => Some(*at),
                _ => None,
            })
            .collect();
        assert!(looks.contains(&OURS));
        assert!(looks.iter().any(|at| at.x > OURS.x + 10.0), "{looks:?}");
    }

    /// The 12 triangles of a solid box.
    fn solid_box(center: Vec3, half: Vec3) -> Vec<mapdata::Triangle> {
        let corner = |i: usize| {
            let pick = |bit: usize, h: f32| if i >> bit & 1 == 1 { h } else { -h };
            center + Vec3::new(pick(0, half.x), pick(1, half.y), pick(2, half.z))
        };
        let faces = [
            [0, 1, 3, 2],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 3, 7, 6],
            [0, 2, 6, 4],
            [1, 3, 7, 5],
        ];
        faces
            .iter()
            .flat_map(|&[a, b, c, d]| {
                [[a, b, c], [a, c, d]].map(|v| mapdata::Triangle {
                    v: v.map(corner),
                    walker: mapdata::WalkerBehaviour::BySlope,
                })
            })
            .collect()
    }

    /// On the real maps the container's box is solid in the sight tree,
    /// and the sight line goes to its middle: a line that ends on the box
    /// sees it. (Before, no spot on any real map ever did; the play failed
    /// at once and was taken again at the next think, ~670 times in a
    /// 180 s bench match.)
    #[test]
    fn a_solid_container_box_is_seen_on_its_faces() {
        use crate::v026g::bots::tactics::{SpotQuery, Tactics, tests::field_with_solids};
        use mapdata::{Container, Rotation, Shape, ShapeKind};
        let middle = OURS + Vec3::new(0.0, 1.0, 0.0);
        let half = Vec3::new(1.0, 0.85, 0.65);
        let body = Shape {
            kind: ShapeKind::Box,
            center: middle,
            rotation: Rotation::IDENTITY,
            half,
        };
        let world = field_with_solids(&solid_box(middle, half), |map| {
            map.containers.push(Container {
                position: OURS,
                team: 0,
                id: 0,
                use_shapes: vec![body],
            });
        });
        let mut s = scene();
        s.tactics = Tactics::new(world, 1.0);
        assert_eq!(s.tactics.container_body(OURS), Some(body));
        let eye = still_eye(Vec3::new(28.0, 0.0, 30.0), true);
        assert!(!s.tactics.sees(eye, middle), "its own faces block the line");
        assert!(s.tactics.sees_body(eye, middle, &body));
        // Behind the wall across x = 40: not seen.
        let behind = still_eye(Vec3::new(50.0, 0.0, 10.0), true);
        assert!(!s.tactics.sees_body(behind, middle, &body));
        // A plain sight line finds no spot round it.
        let plain = SpotQuery {
            sight_to: Some(OURS),
            ..SpotQuery::ring(OURS, 12.0, 20.0)
        };
        let mut rng = Rng::new(3);
        assert!(
            s.tactics
                .spots(&plain, s.view.clock, 8, &mut rng)
                .is_empty()
        );
        // The play finds one and holds it.
        let steps = s.run(
            0,
            PlayKind::GuardLead,
            TargetRef::Container(0),
            100,
            300,
            3.5,
        );
        assert!(
            steps.iter().all(|s| matches!(s, Step::Continue(_))),
            "{:?}",
            steps.last()
        );
        assert!(steps.iter().any(|s| matches!(
            s,
            Step::Continue(Intent {
                go: Go::Stay,
                crouch: true,
                ..
            })
        )));
    }

    /// The holder's spot with the stand-sight rule (F6): a wall north of the way a thief comes
    /// (z = 32, from x = 16 on) hides the stand east of the box from the spots behind it, which
    /// still see the box. Off, the holder takes such a spot; on, every spot it takes sees the
    /// stand, and where no spot does it falls back to the box rule.
    #[test]
    fn a_holders_spot_sees_the_stand_a_thief_comes_to_when_the_rule_is_on() {
        use crate::v026g::bots::tactics::{Tactics, tests::field_with_solids};
        use mapdata::{Container, Rotation, Shape, ShapeKind};
        let middle = OURS + Vec3::new(0.0, 1.0, 0.0);
        let half = Vec3::new(1.0, 0.85, 0.65);
        let body = Shape {
            kind: ShapeKind::Box,
            center: middle,
            rotation: Rotation::IDENTITY,
            half,
        };
        let mut solids = solid_box(middle, half);
        solids.extend(solid_box(
            Vec3::new(28.0, 1.5, 32.0),
            Vec3::new(12.0, 1.5, 0.1),
        ));
        let world = field_with_solids(&solids, |map| {
            map.containers.push(Container {
                position: OURS,
                team: 0,
                id: 0,
                use_shapes: vec![body],
            });
        });
        let pick = |on: f32, seed: u64| {
            let mut s = holder_scene();
            s.team.stolen.thefts_match = 1;
            s.team.stolen.last_theft_ms = Some(s.view.clock);
            s.tactics = Tactics::new(world.clone(), 1.0);
            s.tuning
                .plays
                .entry(PlayKind::GuardLead)
                .or_insert_with(|| default_tuning(PlayKind::GuardLead))
                .numbers
                .insert(n::STAND_SIGHT.name().into(), on);
            let cx = s.cx(0);
            let approach = cx.holder_approach(OURS);
            let stand = cx.thief_stand(OURS, approach).expect("a stand");
            let spot = cx
                .guard_spot(OURS, None, Some(approach), &mut Rng::new(seed))
                .expect("a spot");
            (spot, cx.sees_stand(spot, &stand), stand)
        };
        let (mut off_blind, mut on_blind) = (0, 0);
        for seed in 1..=40 {
            off_blind += usize::from(!pick(0.0, seed).1);
            on_blind += usize::from(!pick(1.0, seed).1);
        }
        let stand = pick(1.0, 1).2;
        assert!(stand.feet.x > OURS.x, "the stand east of the box: {stand:?}");
        assert!(off_blind > 0, "the wall hides the stand from some spots the box rule takes");
        assert_eq!(on_blind, 0, "every spot the rule takes sees the stand");
        assert!(
            holder_scene().cx(0).num(n::STAND_SIGHT) > 0.0,
            "stand_sight should be enabled by default"
        );
    }

    /// Level, mid-match, our container holding 2 batteries; bots 0, 2 and
    /// 4 of team 0 out in the field.
    fn holder_scene() -> Scenario {
        let mut s = scene();
        s.time_left(500.0).points(2, 2);
        s.container_count(0, 2);
        s.slot = Some(SlotKey {
            kind: PlayKind::GuardLead,
            key: HOLDER_SLOT,
        });
        s
    }

    fn holders(s: &Scenario, place: Place) -> Vec<Candidate> {
        guards(s, place)
            .into_iter()
            .filter(|c| is_holder(c.kind, c.target, c.slot))
            .collect()
    }

    #[test]
    fn a_holder_only_with_a_need() {
        let mut s = holder_scene();
        assert!(guards(&s, 0).is_empty(), "no theft, no enemy by it");
        s.team.stolen.thefts_match = 1;
        s.team.stolen.last_theft_ms = Some(s.view.clock);
        let found = holders(&s, 0);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(found[0].target, TargetRef::Container(0));
        assert!(is_holder_slot(found[0].slot.unwrap()));
        assert!(is_holder(
            PlayKind::GuardLead,
            TargetRef::Container(0),
            found[0].slot
        ));
        assert_eq!(found[0].rank, Rank::Objective);
        // Nothing at stake: no need.
        s.container_count(0, 0);
        assert!(holders(&s, 0).is_empty());
        // An enemy known by the container turns it on with no theft.
        let mut s = holder_scene();
        s.enemy(1, 1, OURS + Vec3::new(8.0, 0.0, 0.0), Some(Source::Seen));
        assert_eq!(holders(&s, 0).len(), 1);
        let mut s = holder_scene();
        s.view.mode = Mode::Teams(TeamMode::TeamDeathmatch);
        s.team.stolen.thefts_match = 1;
        s.team.stolen.last_theft_ms = Some(s.view.clock);
        assert!(holders(&s, 0).is_empty());
    }

    #[test]
    fn the_need_grows_with_the_stakes_and_the_thefts() {
        let score = |batteries: usize, thefts: u32| {
            let mut s = holder_scene();
            s.container_count(0, batteries);
            s.team.stolen.thefts_match = thefts;
            s.team.stolen.last_theft_ms = Some(s.view.clock);
            holders(&s, 0)[0].score.get()
        };
        assert!(score(1, 1) < score(3, 1));
        assert!(score(2, 1) < score(2, 2));
        assert_eq!(score(3, 2), score(5, 9));
    }

    #[test]
    fn one_holder_beside_the_end_game_guards() {
        let mut s = holder_scene();
        s.team.stolen.thefts_match = 2;
        s.team.stolen.last_theft_ms = Some(s.view.clock);
        let asking = [0, 2, 4]
            .into_iter()
            .map(|place| Asking {
                place,
                candidates: guards(&s, place),
                current: None,
                commit: Commit::Free,
            })
            .collect();
        let given = assign(asking, s.view.clock);
        let holding = given
            .iter()
            .filter(|d| is_holder(d.assignment.kind, d.assignment.target, d.assignment.slot));
        assert_eq!(holding.count(), 1, "{given:#?}");
        // Late and ahead: the two end-game guards and the holder.
        s.time_left(90.0).points(3, 2);
        let found = guards(&s, 0);
        assert_eq!(found.len(), 3, "{found:#?}");
        let holding = |c: &&Candidate| is_holder(c.kind, c.target, c.slot);
        assert_eq!(found.iter().filter(holding).count(), 1);
        // The end-game guards' slots are not the holder's.
        for c in found.iter().filter(|c| !holding(c)) {
            assert!(!is_holder(c.kind, c.target, c.slot), "{c:?}");
            assert!(c.slot.is_some_and(|k| k.key < HOLDER_SLOT));
        }
    }

    #[test]
    fn the_last_two_do_not_hold_while_a_battery_lies_loose() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, Vec3::new(30.0, 0.0, 35.0));
        s.bot(2, 0, Vec3::new(32.0, 0.0, 30.0));
        s.time_left(500.0).container_count(0, 2);
        s.team.stolen.thefts_match = 1;
        s.team.stolen.last_theft_ms = Some(s.view.clock);
        assert_eq!(holders(&s, 0).len(), 1, "nothing loose");
        s.battery(BatteryState::Free(Vec3::new(45.0, 0.0, 20.0)));
        assert!(holders(&s, 0).is_empty());
        s.bot(4, 0, Vec3::new(34.0, 0.0, 36.0));
        assert_eq!(holders(&s, 0).len(), 1, "three alive");
    }

    #[test]
    fn the_holders_spot_faces_the_thiefs_lane() {
        let mut s = holder_scene();
        s.team.stolen.thefts_match = 1;
        s.team.stolen.last_theft_ms = Some(s.view.clock);
        // A human thief came to our container from the north (+z); the
        // enemy container is east (+x).
        s.human(7, 1, Vec3::new(60.0, 0.0, 50.0));
        let lane = OURS + Vec3::new(0.0, 0.0, 16.0);
        for i in 0..6u32 {
            s.team
                .enemies.humans
                .knew(7, lane, s.view.clock - 60_000 + i * 1_000);
        }
        s.team.enemies.humans.stole(7, 0, s.view.clock - 50_000);
        let steps = s.run(
            0,
            PlayKind::GuardLead,
            TargetRef::Container(0),
            300,
            300,
            3.5,
        );
        assert!(
            steps.iter().all(|s| matches!(s, Step::Continue(_))),
            "{:?}",
            steps.last()
        );
        let spots: Vec<Vec3> = steps
            .iter()
            .filter_map(|s| match s {
                Step::Continue(Intent {
                    go: Go::To { at, .. },
                    ..
                }) => Some(*at),
                _ => None,
            })
            .collect();
        assert!(!spots.is_empty());
        for spot in &spots {
            let off = (spot.x - OURS.x).atan2(spot.z - OURS.z).abs();
            assert!(off <= 61f32.to_radians(), "{spot:?} faces the lane");
        }
        // It looks at the lane, not toward their container.
        let looks: Vec<Vec3> = steps
            .iter()
            .filter_map(|s| match s {
                Step::Continue(Intent {
                    go: Go::Stay,
                    look: Look::At(at),
                    ..
                }) => Some(*at),
                _ => None,
            })
            .collect();
        assert!(
            looks.iter().any(|at| at.distance_xz(lane) < 3.0),
            "{looks:?}"
        );
    }

    #[test]
    fn a_fresh_theft_ends_the_holder_immediately_and_the_need_gone_ends_after_off_window() {
        let mut s = holder_scene();
        s.team.stolen.thefts_match = 1;
        s.team.stolen.last_theft_ms = Some(s.view.clock - 5_000);
        let mut rng = Rng::new(2);
        let target = TargetRef::Container(0);
        s.current = Some((PlayKind::GuardLead, target, s.view.clock));
        let slot = Some(SlotKey {
            kind: PlayKind::GuardLead,
            key: HOLDER_SLOT,
        });
        let mut state = start(target, slot, &s.cx(0), &mut rng);
        assert!(matches!(
            state,
            State::Going {
                hold: Hold::Holder { .. },
                ..
            }
        ));
        // A fresh theft after the holder started exits immediately so the guard can intercept.
        s.team.record_theft(1, OURS, s.view.clock + 1, None);
        s.view.clock += 300;
        assert_eq!(
            step(&mut state, target, &s.cx(0), &mut rng),
            Step::Done("a theft: the alarm answers it")
        );

        // Without a fresh theft, when the container empties the need drops and ends after holder_off_s.
        let mut s = holder_scene();
        s.team.stolen.thefts_match = 1;
        s.team.stolen.last_theft_ms = Some(s.view.clock - 5_000);
        s.current = Some((PlayKind::GuardLead, target, s.view.clock));
        let mut state = start(target, slot, &s.cx(0), &mut rng);
        s.container_count(0, 0);
        s.view.clock += 300;
        assert!(matches!(
            step(&mut state, target, &s.cx(0), &mut rng),
            Step::Continue(_)
        ));
        s.view.clock += 19_000;
        assert!(matches!(
            step(&mut state, target, &s.cx(0), &mut rng),
            Step::Continue(_)
        ));
        s.view.clock += 1_500;
        assert_eq!(
            step(&mut state, target, &s.cx(0), &mut rng),
            Step::Done("no need to hold the container")
        );
    }

    #[test]
    fn holder_need_decays_after_quiet_window_instead_of_locking_all_match() {
        let mut s = holder_scene();
        let theft_at = s.view.clock;
        s.team.stolen.thefts_match = 1;
        s.team.stolen.last_theft_ms = Some(theft_at);
        let target = TargetRef::Container(0);
        s.current = Some((PlayKind::GuardLead, target, theft_at));
        let slot = Some(SlotKey {
            kind: PlayKind::GuardLead,
            key: HOLDER_SLOT,
        });
        let mut rng = Rng::new(3);
        let mut state = start(target, slot, &s.cx(0), &mut rng);
        // Within the 75 s quiet window: holder need remains active.
        s.view.clock = theft_at + 70_000;
        assert_eq!(holders(&s, 0).len(), 1);
        assert!(matches!(
            step(&mut state, target, &s.cx(0), &mut rng),
            Step::Continue(_)
        ));
        // Past 75 s with no fresh theft or nearby enemy: need decays to None.
        s.view.clock = theft_at + 76_000;
        assert!(holders(&s, 0).is_empty(), "quiet window elapsed: no holder candidate");
        // Running holder begins its off_since countdown and finishes after holder_off_s (20 s).
        assert!(matches!(
            step(&mut state, target, &s.cx(0), &mut rng),
            Step::Continue(_)
        ));
        s.view.clock += 20_500;
        assert_eq!(
            step(&mut state, target, &s.cx(0), &mut rng),
            Step::Done("no need to hold the container")
        );
        // If an enemy re-approaches our container later, holder need re-activates.
        s.enemy(1, 1, OURS + Vec3::new(10.0, 0.0, 0.0), Some(Source::Seen));
        assert_eq!(holders(&s, 0).len(), 1);
    }

    #[test]
    fn the_slot_not_the_need_at_the_start_gives_the_hold() {
        let target = TargetRef::Container(0);
        let hold_of = |state: &State| match state {
            State::Going { hold, .. } | State::Holding { hold, .. } => *hold,
            State::NoSpot => panic!("no spot"),
        };
        // An end-game guard's slot with the holder's need on is still an
        // end-game guard: a theft after it started ends it.
        let mut s = holder_scene();
        s.team.stolen.thefts_match = 1;
        s.team.stolen.last_theft_ms = Some(s.view.clock);
        let mut rng = Rng::new(2);
        s.current = Some((PlayKind::GuardLead, target, s.view.clock));
        let guard = Some(SlotKey {
            kind: PlayKind::GuardLead,
            key: 0,
        });
        let mut state = start(target, guard, &s.cx(0), &mut rng);
        assert_eq!(hold_of(&state), Hold::EndGame);
        s.team.stolen.thefts.push(Theft {
            battery: 1,
            at: OURS,
            time: s.view.clock + 1,
            thief: None,
        });
        s.view.clock += 300;
        assert_eq!(
            step(&mut state, target, &s.cx(0), &mut rng),
            Step::Done("a theft: the alarm answers it")
        );
        // A holder's slot with the need off at the start is still a holder
        // (its end is the need off for `holder_off_s`).
        let mut s = holder_scene();
        s.container_count(0, 0);
        let holder = Some(SlotKey {
            kind: PlayKind::GuardLead,
            key: HOLDER_SLOT,
        });
        let state = start(target, holder, &s.cx(0), &mut rng);
        assert!(matches!(hold_of(&state), Hold::Holder { .. }));
    }

    #[test]
    fn a_theft_or_a_lost_lead_ends_it() {
        let mut s = scene();
        let mut rng = Rng::new(2);
        s.current = Some((PlayKind::GuardLead, TargetRef::Container(0), s.view.clock));
        let mut state = start(
            TargetRef::Container(0),
            Some(SlotKey {
                kind: PlayKind::GuardLead,
                key: 0,
            }),
            &s.cx(0),
            &mut rng,
        );
        assert!(matches!(state, State::Going { .. }));
        assert!(matches!(
            step(&mut state, TargetRef::Container(0), &s.cx(0), &mut rng),
            Step::Continue(_)
        ));
        s.team.stolen.thefts.push(Theft {
            battery: 0,
            at: OURS,
            time: s.view.clock + 1,
            thief: None,
        });
        s.view.clock += 300;
        assert_eq!(
            step(&mut state, TargetRef::Container(0), &s.cx(0), &mut rng),
            Step::Done("a theft: the alarm answers it")
        );
        s.team.stolen.thefts.clear();
        s.points(3, 3);
        assert_eq!(
            step(&mut state, TargetRef::Container(0), &s.cx(0), &mut rng),
            Step::Done("the lead is gone")
        );
    }

    /// `GuardLead` skips high spots with `WayTo::Never` (disconnected platforms) and picks reachable ground spots
    /// without spamming `goal refused` nav lines.
    #[test]
    fn guard_spot_skips_unreachable_way_to_never_platforms() {
        use mapdata::{RayTree, Triangle, WalkGrid, WalkerBehaviour, World};

        let mut s = scene();
        let quad = |x0: f32, z0: f32, x1: f32, z1: f32, y: f32| {
            let tri = |a, b, c| Triangle { v: [a, b, c], walker: WalkerBehaviour::BySlope };
            [
                tri(Vec3::new(x0, y, z0), Vec3::new(x1, y, z0), Vec3::new(x1, y, z1)),
                tri(Vec3::new(x0, y, z0), Vec3::new(x1, y, z1), Vec3::new(x0, y, z1)),
            ]
        };
        let mut triangles = quad(0.0, 0.0, 80.0, 60.0, 0.0).to_vec();
        // Elevated disconnected roof 4 m above ground across the guard ring (12-20 m east of OURS at x=12, z=30):
        // `prefer_high` ranks roof spots strictly above ground spots, but there is no way up (`WayTo::Never`).
        triangles.extend(quad(24.0, 20.0, 32.0, 40.0, 4.0));
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 80.0, 60.0], 1.0, mapdata::Body::default());
        let map = s.tactics.world.map.clone();
        let world = std::sync::Arc::new(World::assemble(
            map,
            grid.into(),
            RayTree::build(&triangles).into(),
        ));
        s.tactics = crate::v026g::bots::tactics::Tactics::new(world, 1.0);
        s.bot(0, 0, Vec3::new(16.0, 0.0, 30.0));

        let cx = s.cx(0);
        let roof = Vec3::new(28.0, 4.0, 30.0);
        let ground = Vec3::new(28.0, 0.0, 30.0);
        assert!(!cx.reachable_spot(roof), "disconnected 4 m roof must be WayTo::Never");
        assert!(cx.reachable_spot(ground), "ground floor must be reachable");
        assert!(cx.lines.take().is_empty(), "reachable_spot must not spam nav_log");

        for seed in 1..=8 {
            let mut rng = Rng::new(seed);
            let state = start(
                TargetRef::Container(0),
                Some(SlotKey { kind: PlayKind::GuardLead, key: 0 }),
                &s.cx(0),
                &mut rng,
            );
            match state {
                State::Going { spot, .. } => {
                    assert!(spot.y < 1.0, "seed {seed}: picked unreachable roof spot {spot:?}");
                    assert!(s.cx(0).reachable_spot(spot), "seed {seed}: picked spot must be reachable");
                }
                other => panic!("seed {seed}: expected reachable guard spot, got {other:?}"),
            }
        }
    }

    #[test]
    fn guard_lead_caps_end_game_slots_on_comfortable_lead_and_small_teams() {
        // 8v8-scale team (6+ present players):
        // - +2 lead with > 60 s left: 2 slots
        let mut s_two = scene();
        s_two.time_left(90.0).points(4, 2);
        assert_eq!(guards(&s_two, 0).len(), 2);

        // - +3 comfortable lead with > 60 s left: capped to 1 slot (container never left unguarded).
        let mut s_comfy = scene();
        s_comfy.time_left(61.0).points(4, 1);
        assert_eq!(guards(&s_comfy, 0).len(), 1);

        // - +3 comfortable lead in final <= 60 s (8v8): allows 2 slots again.
        let mut s_final = scene();
        s_final.time_left(60.0).points(4, 1);
        assert_eq!(guards(&s_final, 0).len(), 2);

        // - Symmetric when team 1 leads by +3 with > 60 s left.
        let mut s_t1 = Scenario::field(Mode::Teams(TeamMode::Batteries));
        for (i, x) in [50.0, 52.0, 54.0, 72.0, 74.0, 76.0].into_iter().enumerate() {
            s_t1.bot(i * 2, 1, Vec3::new(x, 0.0, 10.0));
        }
        s_t1.view.time = MatchTime::before_the_end(90.0, 900.0);
        s_t1.view.standing.set_points([1, 4]);
        s_t1.sig = crate::v026g::bots::signals::MatchSignals::read(&s_t1.view, Scope::SECOND, 1e6, |_| false);
        let mut t1_out = Vec::new();
        candidates(&s_t1.cx(0), &mut t1_out);
        assert_eq!(t1_out.len(), 1, "symmetric +3 cap for team 1");

        // 4v4 / 5v5 small team (team_size <= 5): always capped to 1 end-game slot (even at +1 and <= 60 s).
        for n in [4usize, 5usize] {
            let mut s_small = Scenario::field(Mode::Teams(TeamMode::Batteries));
            for i in 0..n {
                s_small.bot(i * 2, 0, Vec3::new(28.0 + i as f32 * 2.0, 0.0, 30.0));
            }
            s_small.time_left(45.0).points(2, 1);
            assert_eq!(guards(&s_small, 0).len(), 1, "team_size {n} <= 5 caps GuardLead to 1 slot");
        }
    }
}
