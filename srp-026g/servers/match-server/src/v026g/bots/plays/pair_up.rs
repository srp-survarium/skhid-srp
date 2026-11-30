//! Play 13: The top player (`player_bots_behaviour.md` §3, §4 "an enemy on
//! a kill streak"): normal bots never duel the best enemy alone; they pair
//! up.
//!
//! The top player is the enemy with the most kills and streak on the
//! scoreboard (fair: every player sees it). When he is known near (the
//! memory: seen, heard, told), the bot goes to stand within `pair_m` of a
//! teammate who is nearer to him, and stays by that teammate while he is
//! near (the same teammate, though once beside him it may stand the nearer
//! of the two); with no such teammate it waits back, watching where he
//! was, for a drawn while. It never aims or shoots: the reflex does,
//! beside a friend.
//!
//! The slot is the bot pair (the bot and the teammate it joins), so two
//! bots do not run to each other. A hunter squad that goes for the top
//! players on purpose is not built.

use super::*;
use crate::v026g::bots::curve::{Consideration, Curve, Input};
use crate::v026g::bots::tactics::SpotQuery;

/// Out of his sight (F3, `ThreatTuning::pair_up_hidden`): a join spot is
/// looked for again when the teammate moved this far from where it was
/// looked for, m (GUESS: most of `pair_m`, 8 m, so a teammate on the move
/// costs a spot query every few seconds, not every think).
pub const REJOIN_M: f32 = 5.0;
/// A join or wait spot is reached within this, m.
pub const SPOT_REACH_M: f32 = 1.5;
/// A wait spot out of his sight is looked for within this of the bot, m
/// (GUESS: a few seconds' walk back into cover).
pub const HIDE_M: f32 = 10.0;
/// Spot samples a query.
const HIDE_SAMPLES: usize = 32;

pub const NUMBERS: &[(&str, f32)] = &[
    // The scoreboard's worth: kills + this times the streak.
    ("streak_weight", 2.0),
    // The top player's worth is at least this.
    ("top_min", 8.0),
    // And this far over the next enemy's.
    ("top_lead", 3.0),
    // He is near when known within this of the bot, metres.
    ("near_m", 45.0),
    // Stand within this of the teammate, metres.
    ("pair_m", 8.0),
    // A teammate is nearer to him by at least this, metres.
    ("nearer_by_m", 3.0),
    // A teammate farther than this from the bot is not joined, metres.
    ("mate_max_m", 50.0),
    // No teammate: waiting this long, seconds.
    ("wait_min_s", 5.0),
    ("wait_max_s", 10.0),
    ("give_up_s", 40.0),
];

pub fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Fight,
        considerations: vec![
            // Every personality pairs up against him; support most.
            Consideration::new(
                Input::Personality,
                0.0,
                2.0,
                Curve::Piecewise {
                    points: vec![(0.0, 0.5), (0.5, 0.85), (1.0, 1.0)],
                },
            ),
            considerations::cooldown(10.0),
            considerations::runtime(45.0),
        ],
        numbers: Default::default(),
    }
}

/// The rule that names a scoreboard's top: a player's worth is kills + `streak_weight` x streak; the top has at least `top_min` and
/// `top_lead` over the next. One rule for the play and for the bench's counters (`tallies/owner/feel.rs`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TopRule {
    pub streak_weight: f32,
    pub top_min: f32,
    pub top_lead: f32,
}

impl TopRule {
    /// The rule with the numbers `num` gives (a tuning's, or [`NUMBERS`]).
    pub fn of(num: impl Fn(&str) -> f32) -> Self {
        Self { streak_weight: num("streak_weight"), top_min: num("top_min"), top_lead: num("top_lead") }
    }

    /// The rule with the default numbers ([`NUMBERS`]); a missing name is a bug and panics.
    pub fn default_numbers() -> Self {
        Self::of(|name| NUMBERS.iter().find(|(n, _)| *n == name).unwrap_or_else(|| panic!("pair_up has no number {name}")).1)
    }

    /// The top among `players` (place, kills, streak), if one stands out.
    pub fn top(&self, players: impl Iterator<Item = (Place, u32, u32)>) -> Option<Place> {
        let mut ranked: Vec<(Place, f32)> =
            players.map(|(place, kills, streak)| (place, kills as f32 + self.streak_weight * streak as f32)).collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
        let (top, best) = *ranked.first()?;
        let next = ranked.get(1).map_or(0.0, |e| e.1);
        (best >= self.top_min && best - next >= self.top_lead).then_some(top)
    }
}

/// The scoreboard's top enemy, if he stands out.
fn top_player(cx: &Ctx) -> Option<Place> {
    TopRule::of(|name| cx.num(PlayKind::PairUp, name))
        .top(cx.view.places.iter().filter(|p| p.present && p.team != cx.me.team).map(|p| (p.place, p.kills, p.streak)))
}

/// The teammate to join against him at `at`: alive, nearer to him than
/// the bot, the nearest such to the bot; with `pair_up_hidden`, not one
/// standing in a held spot's lanes (K3: joining him there is walking into
/// the line the team died in).
fn mate<'a>(cx: &Ctx<'a>, at: Vec3) -> Option<&'a PlaceView> {
    mate_where(cx, at, cx.tuning.threat.pair_up_hidden)
}

/// [`mate`], keeping out of the held lines or not (`hidden`).
fn mate_where<'a>(cx: &Ctx<'a>, at: Vec3, hidden: bool) -> Option<&'a PlaceView> {
    let num = |name| cx.num(PlayKind::PairUp, name);
    let mine = cx.me.feet.distance_xz(at);
    cx.view
        .team(cx.me.team)
        .filter(|p| {
            p.place != cx.me.place
                && p.feet.distance_xz(at) + num("nearer_by_m") <= mine
                && p.feet.distance_xz(cx.me.feet) <= num("mate_max_m")
                && !(hidden && cx.team.threat.line_at(p.feet).is_some())
        })
        .min_by(|a, b| {
            a.feet
                .distance_xz(cx.me.feet)
                .total_cmp(&b.feet.distance_xz(cx.me.feet))
        })
}

/// The pair's slot key: the two places, lower first.
fn pair_key(a: Place, b: Place) -> u32 {
    let (lo, hi) = (a.min(b) as u32, a.max(b) as u32);
    lo * 1_024 + hi
}

pub fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    let Some(top) = top_player(cx) else {
        return;
    };
    let target = TargetRef::Place(top);
    let running = matches!(cx.bot.current, Some((PlayKind::PairUp, t, _)) if t == target);
    if !running {
        // Never interrupt an active survival, team-job, or combat play to jog to a teammate.
        if let Some((cur, _, _)) = cx.bot.current
            && matches!(
                cur,
                PlayKind::Retreat
                    | PlayKind::Heal
                    | PlayKind::Breach
                    | PlayKind::Flank
                    | PlayKind::Trade
                    | PlayKind::Crossfire
                    | PlayKind::Cut
                    | PlayKind::HoldExit
            )
        {
            log::debug!(
                "PairUp skipped for bot {} at {} ms: active {:?} not interrupted",
                cx.me.place,
                cx.now,
                cur
            );
            return;
        }
        // Never break off a live duel with another seen enemy to pair up against the top player.
        if cx.memory.tracks().iter().any(|t| {
            t.who != top && t.source == super::super::know::Source::Seen && cx.now <= t.time + SEEN_NOW_MS
        }) {
            log::debug!(
                "PairUp skipped for bot {} at {} ms: currently seeing another live enemy",
                cx.me.place,
                cx.now
            );
            return;
        }
    }
    let Some(at) = cx.known_place(top) else {
        return;
    };
    if !running && at.distance_xz(cx.me.feet) > cx.num(PlayKind::PairUp, "near_m") {
        return;
    }
    let slot = mate(cx, at).map(|m| pair_key(cx.me.place, m.place));
    out.extend(cx.candidate(PlayKind::PairUp, target, slot));
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// By the teammate who was nearer to him when it joined him: kept while
    /// he lives and stays within `mate_max_m`. Asking again for one nearer
    /// ended it as soon as it stood beside him a step ahead (the audit of
    /// three real 7v7 matches: "no teammate nearer to him now" 10-29 times
    /// a match, mostly within the second).
    /// `join`: where it stands by him, out of the top player's sight and
    /// the held lanes (F3), looked for when the teammate stood at `mate_at`;
    /// none looked for yet (or the switch off).
    Pair { mate: Place, join: Option<Join> },
    /// No teammate: back, watching; at `hide`, out of his sight, if one was
    /// found (F3).
    Wait { until: u32, hide: Option<Vec3> },
}

/// A join spot by the teammate, and where he stood when it was looked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Join {
    /// None: no spot out of his sight there; the teammate's feet, as before.
    pub spot: Option<Vec3>,
    pub mate_at: Vec3,
}

/// A spot within `min_m`-`max_m` of `around` out of his fire at `him`, out
/// of every held spot's lanes, a fine goal, the nearest to the bot. The
/// fire test is the spot query's (`SpotQuery::out_of_fire_of`, #705): no
/// line a bullet of the team's cover rule reaches the spot by (a crate is
/// no cover from a gun that pierces it).
fn hidden_near(cx: &Ctx, around: Vec3, min_m: f32, max_m: f32, him: Vec3, rng: &mut Rng) -> Option<Vec3> {
    let query = SpotQuery {
        out_of_fire_of: Some(him),
        cover: cx.tuning.cover.rule(),
        side: cx.bot.side,
        samples: HIDE_SAMPLES,
        ..SpotQuery::ring(around, min_m, max_m)
    };
    cx.tactics
        .spots(&query, cx.now, 6, rng)
        .into_iter()
        .map(|s| s.at)
        .filter(|at| cx.tactics.fine_goal(*at, cx.now, cx.bot.side) && cx.team.threat.line_at(*at).is_none())
        .min_by(|a, b| a.distance_xz(cx.me.feet).total_cmp(&b.distance_xz(cx.me.feet)))
}

pub fn start(target: TargetRef, cx: &Ctx, rng: &mut Rng) -> State {
    use crate::v026g::bots::threat::{Count, count};
    let him = cx.point_of(target);
    // The bench's count: the teammate it would have joined stands in a held line.
    if let Some(at) = him
        && cx.tuning.threat.pair_up_hidden
        && mate_where(cx, at, false).map(|p| p.place) != mate(cx, at).map(|p| p.place)
    {
        count(Count::PairUpMateRefused);
    }
    if let Some(m) = him.and_then(|at| mate(cx, at)) {
        State::Pair { mate: m.place, join: None }
    } else {
        let s = rng.range(
            cx.num(PlayKind::PairUp, "wait_min_s"),
            cx.num(PlayKind::PairUp, "wait_max_s"),
        );
        let hide = him
            .filter(|_| cx.tuning.threat.pair_up_hidden)
            .and_then(|him| hidden_near(cx, cx.me.feet, 0.0, HIDE_M, him, rng));
        if hide.is_some() {
            count(Count::PairUpWaitHidden);
        }
        State::Wait {
            until: cx.now + (s * 1000.0) as u32,
            hide,
        }
    }
}

pub fn step(state: &mut State, target: TargetRef, cx: &Ctx, rng: &mut Rng) -> Step {
    let num = |name| cx.num(PlayKind::PairUp, name);
    if let Some((_, _, started)) = cx.bot.current
        && cx.now > started + (num("give_up_s") * 1000.0) as u32
    {
        return Step::Done("paired long enough");
    }
    let Some(him) = cx.point_of(target) else {
        return Step::Done("he is gone from the memory");
    };
    if him.distance_xz(cx.me.feet) > num("near_m") * 1.5 {
        return Step::Done("he is far now");
    }
    match state {
        State::Pair { mate, join } => {
            let Some(mate) = cx
                .view
                .team(cx.me.team)
                .find(|p| p.place == *mate)
                .map(|p| p.feet)
                .filter(|at| at.distance_xz(cx.me.feet) <= num("mate_max_m"))
            else {
                return Step::Done("its teammate is down or gone");
            };
            let pair = num("pair_m");
            // [F3] By him, out of the top player's sight and the held lanes.
            if cx.tuning.threat.pair_up_hidden {
                if join.is_none_or(|j| j.mate_at.distance_xz(mate) > REJOIN_M) {
                    use crate::v026g::bots::threat::{Count, count};
                    let spot = hidden_near(cx, mate, 0.0, pair, him, rng);
                    count(if spot.is_some() { Count::PairUpJoinHidden } else { Count::PairUpJoinNone });
                    *join = Some(Join { spot, mate_at: mate });
                }
                if let Some(Join { spot: Some(spot), .. }) = *join {
                    if cx.me.feet.distance_xz(spot) <= SPOT_REACH_M {
                        return Step::Continue(Intent::stay().looking(Look::At(him)));
                    }
                    return Step::Continue(
                        Intent::to(spot, cx.pace_toward(spot))
                            .within(SPOT_REACH_M * 0.7)
                            .looking(Look::At(him)),
                    );
                }
                // [F3] No covered spot near this teammate: do not walk onto his exposed feet.
                log::debug!(
                    "PairUp bot {} at {} ms: no covered join spot near teammate at ({:.1}, {:.1}, {:.1}); ending pair",
                    cx.me.place,
                    cx.now,
                    mate.x,
                    mate.y,
                    mate.z
                );
                return Step::Done("no hidden join spot by teammate");
            }
            if cx.me.feet.distance_xz(mate) <= pair {
                return Step::Continue(Intent::stay().looking(Look::At(him)));
            }
            Step::Continue(
                Intent::to(mate, cx.pace_toward(mate))
                    .within(pair * 0.6)
                    .looking(Look::At(him)),
            )
        }
        State::Wait { until, hide } => {
            if let Some(m) = mate(cx, him) {
                *state = State::Pair { mate: m.place, join: None };
                return Step::Continue(Intent::stay().looking(Look::At(him)));
            }
            if cx.now >= *until {
                return Step::Done("no one came");
            }
            // [F3] Back into its spot out of his sight first.
            if let Some(spot) = *hide
                && cx.me.feet.distance_xz(spot) > SPOT_REACH_M
            {
                return Step::Continue(
                    Intent::to(spot, Pace::Walk).within(SPOT_REACH_M * 0.7).looking(Look::At(him)),
                );
            }
            Step::Continue(Intent::stay().crouched().looking(Look::At(him)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::know::Source;
    use crate::v026g::bots::view::Mode;

    /// Bot 0 at (20, 0, 35); teammate bot 2 at (32, 0, 33); the top enemy
    /// 1 (12 kills, streak 4) known at (50, 0, 32); a plain enemy 3.
    fn top() -> Scenario {
        let mut s = Scenario::field(Mode::TeamDeathmatch);
        s.bot(0, 0, Vec3::new(20.0, 0.0, 35.0));
        s.bot(2, 0, Vec3::new(32.0, 0.0, 33.0));
        s.enemy(1, 1, Vec3::new(50.0, 0.0, 32.0), Some(Source::Seen));
        s.enemy(3, 1, Vec3::new(60.0, 0.0, 35.0), None);
        let p = &mut s.view.places[1];
        p.kills = 12;
        p.streak = 4;
        s.view.places[3].kills = 3;
        s
    }

    fn pair_ups(s: &Scenario, place: Place) -> Vec<Candidate> {
        let mut out = Vec::new();
        candidates(&s.cx(place), &mut out);
        out
    }

    #[test]
    fn the_top_player_known_near_makes_a_pair_slot() {
        let s = top();
        let out = pair_ups(&s, 0);
        assert_eq!(out.len(), 1, "{out:#?}");
        assert_eq!(out[0].target, TargetRef::Place(1));
        assert_eq!(out[0].rank, Rank::Fight);
        assert_eq!(out[0].slot.map(|k| k.key), Some(pair_key(0, 2)));
        // The nearer bot has no one nearer: a candidate to wait, no slot.
        let out = pair_ups(&s, 2);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].slot, None);
    }

    #[test]
    fn it_pairs_up_alike_in_every_mode() {
        let score = |mode| {
            let mut s = top();
            s.view.mode = mode;
            pair_ups(&s, 0)[0].score.get()
        };
        let tdm = score(Mode::TeamDeathmatch);
        assert_eq!(tdm, score(Mode::Batteries));
        assert_eq!(tdm, score(Mode::TimedBatteries));
    }

    #[test]
    fn no_pair_up_without_a_standout_or_when_he_is_unknown_or_far() {
        let mut s = top();
        s.view.places[1].kills = 4;
        s.view.places[1].streak = 0;
        assert!(pair_ups(&s, 0).is_empty(), "no standout");
        let mut s = Scenario::field(Mode::TeamDeathmatch);
        s.bot(0, 0, Vec3::new(20.0, 0.0, 35.0));
        s.enemy(1, 1, Vec3::new(50.0, 0.0, 32.0), None);
        s.view.places[1].kills = 12;
        assert!(pair_ups(&s, 0).is_empty(), "not known");
        let mut s = top();
        s.view.places[0].feet = Vec3::new(2.0, 0.0, 38.0);
        s.view.places[2].feet = Vec3::new(4.0, 0.0, 38.0);
        assert!(pair_ups(&s, 0).is_empty(), "far");
    }

    #[test]
    fn it_joins_the_nearer_teammate_and_waits_when_there_is_none() {
        // With pair_up_hidden off, joins the nearer teammate directly even on an open field.
        let mut s = top();
        s.tuning.threat.pair_up_hidden = false;
        let steps = s.run(0, PlayKind::PairUp, TargetRef::Place(1), 20, 300, 3.5);
        let mate = Vec3::new(32.0, 0.0, 33.0);
        assert!(s.view.places[0].feet.distance_xz(mate) <= 8.0, "{steps:?}");
        assert!(
            matches!(steps.last(), Some(Step::Continue(i)) if i.go == Go::Stay && i.look == Look::At(Vec3::new(50.0, 0.0, 32.0))),
            "{steps:?}"
        );
        // With pair_up_hidden on and no covered spot on an open field: refuses walking onto exposed mate.feet.
        let mut s = top();
        s.tuning.threat.pair_up_hidden = true;
        let mut rng = Rng::new(1);
        let mut state = start(TargetRef::Place(1), &s.cx(0), &mut rng);
        assert_eq!(state, State::Pair { mate: 2, join: None });
        let st = step(&mut state, TargetRef::Place(1), &s.cx(0), &mut rng);
        assert_eq!(st, Step::Done("no hidden join spot by teammate"));
        // Beside him a step nearer the top player than he is (pair_up_hidden off): kept.
        let mut s = top();
        s.tuning.threat.pair_up_hidden = false;
        let mut rng = Rng::new(1);
        let mut state = start(TargetRef::Place(1), &s.cx(0), &mut rng);
        assert_eq!(state, State::Pair { mate: 2, join: None });
        s.view.places[0].feet = Vec3::new(34.0, 0.0, 34.0);
        assert!(super::mate(&s.cx(0), Vec3::new(50.0, 0.0, 32.0)).is_none());
        let st = step(&mut state, TargetRef::Place(1), &s.cx(0), &mut rng);
        assert!(matches!(st, Step::Continue(i) if i.go == Go::Stay), "{st:?}");
        // He dies: done.
        s.view.places[2].alive = false;
        let st = step(&mut state, TargetRef::Place(1), &s.cx(0), &mut rng);
        assert_eq!(st, Step::Done("its teammate is down or gone"));
        // Alone: it waits back, crouched, then is done.
        let mut s = top();
        s.view.places[2].alive = false;
        let steps = s.run(0, PlayKind::PairUp, TargetRef::Place(1), 60, 300, 3.5);
        assert!(
            steps
                .iter()
                .all(|st| !matches!(st, Step::Continue(i) if i.go != Go::Stay)),
            "{steps:?}"
        );
        assert_eq!(steps.last(), Some(&Step::Done("no one came")));
    }

    #[test]
    fn pair_up_does_not_interrupt_active_fight_or_retreat() {
        let mut s = top();
        s.current = Some((PlayKind::Retreat, TargetRef::None, 0));
        assert!(pair_ups(&s, 0).is_empty(), "Retreat must not be preempted by PairUp");
        s.current = Some((PlayKind::Cut, TargetRef::Place(3), 0));
        assert!(pair_ups(&s, 0).is_empty(), "Cut must not be preempted by PairUp");
        let mut s = top();
        s.enemy(4, 1, Vec3::new(25.0, 0.0, 35.0), Some(Source::Seen));
        assert!(pair_ups(&s, 0).is_empty(), "live duel with another seen enemy must not be interrupted by PairUp");
    }
}
