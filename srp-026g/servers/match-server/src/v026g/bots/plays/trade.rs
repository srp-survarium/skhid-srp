//! Play 21: Trade partner (`player_bots_behaviour.md` §3, §4 "a teammate
//! killed at a spot"): bots go in pairs (`BotFacts::partner`); when one
//! dies, the other gets ~3 s to trade on that spot, then breaks off.
//!
//! The death is the kill feed's (`MatchView::deaths`, fair: the HUD shows
//! it) or the team's danger spot with that victim. The bot goes at the spot
//! looking at the killer's known place (the memory's nearest enemy to the
//! spot), else at the spot; the reflex shoots if a sense gives him. It is
//! an alarm: it beats every other play for its few seconds, except a
//! carrier's (a carrier cannot shoot). Not when the partner called out a
//! hit from a direction alone (a shooter nobody sensed, likely far) and no
//! enemy is known near the spot: going there walks into his lane.

use super::{
    Candidate, Ctx, Explain, Family, Has, Intent, Look, Pace, Place, Play, PlayKind, PlayTuning, Rank, Rng, Score, Step,
    TargetRef, Tuning, Vec3, considerations, default_tuning,
};
use crate::v026g::bots::curve::{Consideration, Curve, Input};
use crate::v026g::bots::group::{Count, NotCover, count, cover_ok};
use crate::v026g::bots::know::Word;
use crate::v026g::bots::nav_log;
use crate::v026g::bots::tactics::SpotQuery;
use crate::v026g::bots::tuning::GroupUp;

super::num::numbers! { Trade {
    /// A death this recent is traded, seconds.
    FRESH_S = 3.0,
    /// The trade lasts this long, seconds.
    TRADE_MIN_S = 2.5,
    TRADE_MAX_S = 3.5,
    /// Past this from the spot, no trade, metres.
    MAX_M = 50.0,
    /// A bot at an objective play (a battery's work) trades only a death
    /// this near it: the killer is near it too, metres.
    OBJECTIVE_M = 20.0,
    /// A known enemy this near the spot is the killer, metres.
    KILLER_M = 30.0,
    /// It runs at the spot until this near, then walks, metres.
    WALK_M = 15.0,
    REACH_M = 3.0,
    /// The partner's "shot from there" callout at most this long before
    /// his death (or after it): no trade, seconds.
    SHOT_FROM_S = 10.0,
}}

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Alarm,
        considerations: vec![
            // Most personalities trade; pushers most.
            Consideration::new(
                Input::Personality,
                0.0,
                2.0,
                Curve::Piecewise {
                    points: vec![(0.0, 0.3), (0.5, 0.8), (1.0, 1.0)],
                },
            ),
            considerations::near(80.0),
            considerations::health_above(0.25),
            considerations::cooldown(5.0),
        ],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Trade,
    family: Family::Push,
    seeks_fight: true,
    holds_angle: false,
    takes_post: false,
    keeps_alive: false,
    attacks_container: false,
    // A mate's death, or his fight, is what it answers.
    needs: Has::Mates,
    tuning,
    numbers: NUMBERS,
};

/// How near the partner's death must be to the bot for it to trade it,
/// metres: `max_m`; at a battery's work (an objective play) `objective_m`,
/// so it keeps at the battery unless the killer is near it too (match
/// 0x5402a730 at 54.7 s: a partner killed 12.5 m off, the bot went on
/// collecting and was killed next).
fn reach(tuning: &Tuning, current: Option<PlayKind>) -> f32 {
    let busy = current.is_some_and(|kind| {
        let rank = tuning
            .plays
            .get(&kind)
            .map_or_else(|| default_tuning(kind).rank, |play| play.rank);
        kind != PlayKind::Trade && rank == Rank::Objective
    });
    tuning.number(if busy { n::OBJECTIVE_M } else { n::MAX_M })
}

/// Where and when the partner died in the last `within_s`, as far as the bot knows: the kill feed, if his team is told by it, and
/// the team's danger spots.
fn partner_deaths(cx: &Ctx, within_s: f32) -> impl Iterator<Item = (Vec3, u32)> {
    let (partner, within_ms) = (cx.bot.partner, (within_s * 1000.0) as u32);
    let told = move |at: Vec3| cx.team.reach(Word::Death, at).reaches(cx.me.feet);
    let feed = cx.view.deaths.iter().filter(move |d| Some(d.place) == partner && told(d.at)).map(|d| (d.at, d.time));
    let danger = cx.team.combat.danger.iter().filter(move |d| Some(d.victim) == partner).map(|d| (d.at, d.time));
    feed.chain(danger).filter(move |&(_, time)| time <= cx.now && cx.now - time <= within_ms)
}

/// The partner was hit from a direction alone around his death at `at`,
/// `time` (his callout), and no enemy is known within `killer_m` of the
/// spot: the shooter is out in his lane, not at the body.
fn shot_from_afar(cx: &Ctx, at: Vec3, time: u32) -> bool {
    let Some(partner) = cx.bot.partner else {
        return false;
    };
    let window = (cx.num(n::SHOT_FROM_S) * 1000.0) as u32;
    let called = cx
        .team
        .shots_told(cx.me.place, cx.me.feet, cx.now)
        .any(|shot| shot.by == partner && shot.time + window >= time);
    let killer_m = cx.num(n::KILLER_M);
    called
        && !cx
            .memory
            .tracks()
            .iter()
            .any(|t| t.at.distance_xz(at) <= killer_m)
}

/// A held spot with at least this many kills is a line no trade goes into
/// (K3): his second kill from one spot proves the lane. One kill keeps the
/// trade on the spot, the fast trade behind 46 % of the live humans' stops
/// of a holder (`an-anticamper.md` §2.5).
const PROVEN_KILLS: usize = 2;

/// A bot this near the partner's death still trades it in a held line, m:
/// the fast trade from close by (the live humans' stopping killer was within
/// 25 m of the 2nd victim in 45-46 % of stops, `an-anticamper.md` §2.5,
/// §8.1). Refusing those too cut the trades that killed the holder by 35 %
/// (p1-bench 631feece, 108 -> 70).
const NEAR_TRADE_M: f32 = 25.0;

/// Whether the trade to `at` is refused for a held line
/// (`ThreatTuning::trade_out_of_lines`): `at` lies in the lanes of a held
/// spot that killed twice or more, and the bot is farther than
/// [`NEAR_TRADE_M`] from it, so it would walk into his lane to get there:
/// the 3 s pair the owner kills (18 % of his kills against 3.5-3.9 % live,
/// `an-anticamper.md` §8.2).
fn in_held_line(cx: &Ctx, at: Vec3) -> bool {
    at.distance_xz(cx.me.feet) > NEAR_TRADE_M
        && cx.team.orders.threat.held.iter().any(|l| l.kills >= PROVEN_KILLS && l.covers(at))
}

/// [A396] A trade reaches the killer from at most this distance to the body, m: the A396 finding's own cut (of 243 trades in
/// the five reference matches, 120 started over 25 m away and 2 of those reached the killer; the A396 row of `TASKS.md`). The
/// finding measured the trader's straight ground distance to the trade's spot at the take (`math.hypot` over x and z,
/// `owner-5/scripts/fights/f9_more.py`), so the bound is that distance, not a path one (`Ctx::path_dist` is at least 1.25
/// times it) nor one to the killer.
const TRADE_REACH_M: f32 = 25.0;

/// [A396] Whether the bot is within [`TRADE_REACH_M`] of the trade's spot `body`, by the straight ground distance as the finding
/// measured it.
fn reaches_in_time(cx: &Ctx, body: Vec3) -> bool {
    cx.me.feet.distance_xz(body) <= TRADE_REACH_M
}

/// [fix-team 3 `threat.support`] The mate whose fight this bot answers, if one is due, and this bot is in no fight itself:
/// the fight the commander gave this bot (`TeamKnowledge::answers`: each fight the nearest free mover within `answer_m`).
///
/// The enemy's place is the bot's own memory's ([`Ctx::known_place`]); not known, no cover (counted).
fn fight_to_answer(cx: &Ctx) -> Option<Place> {
    let fighting = &cx.team.fights.fighting;
    if fighting.iter().any(|f| f.mate == cx.me.place) {
        return None;
    }
    let mate = cx.team.fights.answers.iter().find(|a| a.bot == cx.me.place)?.mate;
    let enemy = answer_enemy(cx, mate)?;
    if cx.known_place(enemy).is_none() {
        count(Count::CoverUnknown);
        return None;
    }
    Some(mate)
}

/// Whether `at` matches a recent death of `cx.bot.partner` (within `fresh_s + trade_max_s`).
fn has_partner_death_near(cx: &Ctx, at: Vec3) -> bool {
    partner_deaths(cx, cx.num(n::FRESH_S) + cx.num(n::TRADE_MAX_S)).any(|(pos, _)| pos.distance_xz(at) <= 1.0)
}

/// Reachable firing spot covering `target_at` for a `TdmStrike::Commit` lead striker,
/// falling back to `target_at` or `anchor` only when reachable.
fn strike_commit_spot(cx: &Ctx, target_at: Vec3, anchor: Option<Vec3>, samples: usize, rng: &mut Rng) -> Option<Vec3> {
    let query = SpotQuery {
        sight_to: Some(target_at),
        side: cx.bot.map_side,
        samples,
        ..SpotQuery::ring(target_at, 8.0, 20.0)
    };
    cx.tactics
        .spots(&query, cx.now, 12, rng)
        .into_iter()
        .map(|s| s.at)
        .filter(|&at| {
            !cx.tactics.in_spawn_area(at, None)
                && cx.tactics.fine_goal(at, cx.now, cx.bot.map_side)
                && cx.can_go(at)
        })
        .min_by(|a, b| a.distance_xz(cx.me.feet).total_cmp(&b.distance_xz(cx.me.feet)))
        .or_else(|| cx.can_go(target_at).then_some(target_at))
        .or_else(|| anchor.filter(|&a| cx.can_go(a)))
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if !cx.view.objective().free_for_a_job(cx.me) {
        return;
    }
    // Coordinated TDM strike (`tdm.strike`): staging during Gather, lead striker during Commit.
    // Offered in `Rank::Objective` so `Survival` and `Rank::Alarm` (partner death trades) still preempt it.
    let mut strike_owned_target: Option<TargetRef> = None;
    let strike_target = if cx.tuning.tdm.strike.is_some() && !cx.bot.dry {
        match cx.team.orders.tdm_strike.role(cx.me.place) {
            Some(crate::v026g::bots::tdm_strike::Role::Gather { gather_at, .. }) => {
                let target = TargetRef::Point(gather_at);
                strike_owned_target = Some(target);
                if !cx.set_aside(PlayKind::Trade, target)
                    && cx.can_go(gather_at)
                    && cx.tactics.fine_goal(gather_at, cx.now, cx.bot.map_side)
                {
                    out.push(Candidate {
                        kind: PlayKind::Trade,
                        target,
                        rank: Rank::Objective,
                        score: Score::new(0.82),
                        why: Explain::default(),
                        slot: None,
                    });
                    Some(target)
                } else {
                    None
                }
            }
            Some(crate::v026g::bots::tdm_strike::Role::Commit { anchor, slot_index: 0, .. }) => {
                let target = TargetRef::Point(anchor);
                strike_owned_target = Some(target);
                if !cx.set_aside(PlayKind::Trade, target) {
                    out.push(Candidate {
                        kind: PlayKind::Trade,
                        target,
                        rank: Rank::Objective,
                        score: Score::new(0.85),
                        why: Explain::default(),
                        slot: None,
                    });
                    Some(target)
                } else {
                    None
                }
            }
            _ => None,
        }
    } else {
        None
    };
    let running_strike = strike_target.is_some()
        && matches!(cx.bot.current, Some((PlayKind::Trade, t, _)) if Some(t) == strike_target);
    // [fix-team 3 `threat.support`] A mate's fight, answered before his death: the cover goes to a spot
    // with a line on the mate's enemy and looks at him, the target the mate fights; a running cover stays a candidate until
    // its step ends it. Do not churn a running coordinated TDM strike `Trade` with a competing cover offer.
    // [PL1] A new cover is offered only where a spot covers the fight ([`cover_for`], the spot its take then gets): offered with
    // none, it was taken over the bot's running play and failed in the same tick (529 times in 13 live matches, 311 of them
    // ending a hold the bot did not come back to). With no cover offered, a partner's death and a running trade on a spot are
    // offered below as for any other bot.
    if let Some(rules) = cx.tuning.threat.support.filter(|_| !running_strike) {
        let fight_rank = |mut c: Candidate| {
            c.rank = Rank::Fight;
            c
        };
        if let Some((PlayKind::Trade, target @ TargetRef::Place(_), _)) = cx.bot.current {
            out.extend(cx.candidate(PlayKind::Trade, target, None).map(fight_rank));
            return;
        }
        if let Some(mate) = fight_to_answer(cx)
            && let Some(offer) = cx.candidate(PlayKind::Trade, TargetRef::Place(mate), None)
        {
            match cover_for(cx, &rules, mate) {
                Ok(_) => {
                    out.push(fight_rank(offer));
                    return;
                }
                Err(why) => note_no_cover(cx, mate, why),
            }
        }
    }
    let in_committed_push = matches!(cx.team.orders.push, crate::v026g::bots::push::Push::Commit { .. })
        && cx.team.orders.push.role(cx.me.place).is_some();
    let reach = reach(cx.tuning, cx.bot.current.map(|(kind, _, _)| kind));
    if !in_committed_push
        && let Some((at, time)) = partner_deaths(cx, cx.num(n::FRESH_S)).max_by_key(|&(_, time)| time)
        && at.distance_xz(cx.me.feet) <= reach
        && !shot_from_afar(cx, at, time)
    {
        if in_held_line(cx, at) {
            crate::v026g::bots::threat::count(crate::v026g::bots::threat::Count::TradeRefused);
        } else if !reaches_in_time(cx, at) && killer_near(cx, at).is_none() {
            // [A396] Too far to reach in the trade's time, and no known place of the killer to cover: no trade.
            crate::v026g::bots::threat::count(crate::v026g::bots::threat::Count::TradeTooFar);
        } else {
            out.extend(cx.candidate(PlayKind::Trade, TargetRef::Point(at), None));
            return;
        }
    }
    // The running trade stays a candidate until its step ends it, or its
    // spot turns out to be in a held line (skipping the strike point handled above,
    // unreachable points, and stale strike points after phase transitions).
    if !in_committed_push
        && let Some((PlayKind::Trade, target, _)) = cx.bot.current
        && Some(target) != strike_owned_target
        && cx.point_of(target).is_none_or(|at| !in_held_line(cx, at) && cx.can_go(at))
    {
        let stale_strike_point = cx.tuning.tdm.strike.is_some()
            && matches!(target, TargetRef::Point(pt) if !has_partner_death_near(cx, pt))
            && (cx.team.orders.tdm_strike.role(cx.me.place).is_some() || cx.view.objective().has_strikes());
        if !stale_strike_point {
            out.extend(cx.candidate(PlayKind::Trade, target, None));
        }
    }
}

const STRIKE_COMMIT_REPICK_MS: u32 = 3_000;
const STRIKE_COMMIT_DRIFT_M: f32 = 10.0;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// A partner's death traded until `until`; [A297 `tdm.group`] from `from`, a cover spot round the death that sees the
    /// killer's known place, instead of the body's spot.
    Trade { until: u32, from: Option<Vec3> },
    /// [A297 `tdm.group`] The partner `mate`'s fight with `enemy` covered from `spot` (a second bearing), until the fight has
    /// been over `linger_s` (since `quiet_since`), or `until` at most.
    Cover { mate: Place, enemy: Place, spot: Vec3, until: u32, quiet_since: Option<u32> },
    /// [A297 `tdm.group`] No spot covered the partner's fight: the step gives the play up (set aside a while).
    NoCover,
    /// Coordinated TDM strike: staging at `gather_at` out of enemy sight.
    StrikeGather { gather_at: Vec3, target_at: Vec3 },
    /// Coordinated TDM strike commit (lead striker): advancing to firing `spot` covering `target_at`.
    StrikeCommit { enemy: Place, spot: Vec3, target_at: Vec3, repick_at: u32, until: u32 },
}

pub(super) fn start(target: TargetRef, cx: &Ctx, rng: &mut Rng) -> State {
    if let Some(rule) = cx.tuning.tdm.strike {
        match cx.team.orders.tdm_strike.role(cx.me.place) {
            Some(crate::v026g::bots::tdm_strike::Role::Gather { target: st, gather_at, .. })
                if target == TargetRef::Point(gather_at) =>
            {
                return State::StrikeGather { gather_at, target_at: st.at() };
            }
            Some(crate::v026g::bots::tdm_strike::Role::Commit { target: st, anchor, slot_index: 0, .. })
                if target == TargetRef::Point(anchor) =>
            {
                let Some(spot) = strike_commit_spot(cx, st.at(), Some(anchor), 32, rng) else {
                    return State::NoCover;
                };
                return State::StrikeCommit {
                    enemy: st.enemy(),
                    spot,
                    target_at: st.at(),
                    repick_at: cx.now.saturating_add(STRIKE_COMMIT_REPICK_MS),
                    until: cx.now.saturating_add((rule.commit_s * 1000.0) as u32),
                };
            }
            _ => {}
        }
    }
    if let (Some(rules), TargetRef::Place(mate)) = (cx.tuning.threat.support, target) {
        return start_cover(cx, &rules, mate);
    }
    let s = rng.range(
        cx.num(n::TRADE_MIN_S),
        cx.num(n::TRADE_MAX_S),
    );
    // [A396] Too far to reach the killer in the trade's time: from a spot that sees his known place,
    // else where it stands, its view on him.
    let far = cx
        .point_of(target)
        .and_then(|body| killer_near(cx, body).map(|killer| (body, killer)))
        .filter(|&(body, _)| !reaches_in_time(cx, body));
    let from = far.map(|(body, killer)| {
        let rules = GroupUp::default();
        let spot = cover_spot(cx, &rules, body, killer, rng).unwrap_or(cx.me.feet);
        crate::v026g::bots::threat::count(crate::v026g::bots::threat::Count::TradeFromCover);
        log::debug!(
            "player {} (the server's bot) at {} ms: trade too far ({:.0} m to the body, the killer's known place ({:.1}, {:.1})): \
             from ({:.1}, {:.1})",
            cx.me.place,
            cx.now,
            cx.me.feet.distance_xz(body),
            killer.x,
            killer.z,
            spot.x,
            spot.z
        );
        spot
    });
    State::Trade {
        until: cx.now + (s * 1000.0) as u32,
        from,
    }
}

/// The known enemy nearest `spot` within `killer_m`: the killer.
fn killer_near(cx: &Ctx, spot: Vec3) -> Option<Vec3> {
    cx.memory
        .tracks()
        .iter()
        .filter(|t| t.at.distance_xz(spot) <= cx.num(n::KILLER_M))
        .min_by(|a, b| a.at.distance_xz(spot).total_cmp(&b.at.distance_xz(spot)))
        .map(|t| t.at)
}

/// [A297 `tdm.group`] A spot round `mate` (`min_m`..`max_m`) that sees `enemy`, from a second bearing, off fresh deaths and
/// their lanes ([`cover_ok`]), outside the spawn areas: of the query's spots, the nearest to the bot. None: why, by the filter
/// that left the spots out (counted).
fn cover_spot(cx: &Ctx, rules: &GroupUp, mate: Vec3, enemy: Vec3, rng: &mut Rng) -> Result<Vec3, NoCover> {
    let query = SpotQuery {
        sight_to: Some(enemy),
        side: cx.bot.map_side,
        ..SpotQuery::ring(mate, rules.min_m.get(), rules.max_m.get())
    };
    let spots = cx.tactics.spots(&query, cx.now, query.samples, rng);
    let mut why = None;
    let best = spots
        .into_iter()
        .map(|s| s.at)
        .filter(|at| !cx.tactics.in_spawn_area(*at, None))
        .filter(|at| match cover_ok(*at, mate, enemy, &cx.team.combat.losses, cx.now, rules) {
            Ok(()) => true,
            Err(not) => {
                why.get_or_insert(not);
                false
            }
        })
        .min_by(|a, b| a.distance_xz(cx.me.feet).total_cmp(&b.distance_xz(cx.me.feet)));
    best.ok_or_else(|| {
        let (counted, no) = match why {
            Some(NotCover::InFile) => (Count::OnlyInFile, NoCover::OnlyInFile),
            Some(NotCover::OnDeath | NotCover::InKilledLane) => (Count::OnlyDeadLanes, NoCover::OnlyDeadLanes),
            None => (Count::NoSightSpot, NoCover::NoSightSpot),
        };
        count(counted);
        no
    })
}

/// [PL1] Why a bot has no cover of a mate's fight ([`cover_for`]): the note's and the match-end line's reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NoCover {
    /// The fight the commander gave the bot is over (no enemy of the mate's to cover him from).
    FightOver,
    /// The mate is down (his place is no longer known).
    MateUnknown,
    /// The bot's memory has no place for the enemy.
    EnemyUnknown,
    /// No spot of the ring round the mate sees the enemy, out of the spawn areas.
    NoSightSpot,
    /// Spots saw him, but every one lay in file with the mate ([`NotCover::InFile`]).
    OnlyInFile,
    /// Spots saw him, but every one lay on a fresh teammate death or in its lane ([`NotCover::OnDeath`],
    /// [`NotCover::InKilledLane`]).
    OnlyDeadLanes,
}

impl NoCover {
    /// The reason in the note's words.
    fn word(self) -> &'static str {
        match self {
            Self::FightOver => "his fight is over",
            Self::MateUnknown => "he is down",
            Self::EnemyUnknown => "the enemy's place is not known",
            Self::NoSightSpot => "no spot round him sees the enemy",
            Self::OnlyInFile => "every spot that sees the enemy is in file with him",
            Self::OnlyDeadLanes => "every spot that sees the enemy is on a fresh death or in its lane",
        }
    }
}

/// [PL1] A side's cover Trades over the match (decision-neutral; the match-end line `the bots' cover Trades: ...`,
/// [`Bots::cover_trade_report`](crate::v026g::bots::Bots::cover_trade_report)).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct CoverCounts {
    /// Spot searches ([`cover_for`], one per bot, mate and enemy per `memo::COVER_KEEP_MS`): a spot found, or none by the
    /// filter that left the spots out.
    found: u32,
    no_sight_spot: u32,
    only_in_file: u32,
    only_dead_lanes: u32,
    /// Covers taken with their spot, and takes that found none (the play fails in its first step).
    taken: u32,
    none_at_take: u32,
    /// Covers ended: the mate's fight over with his enemy killed since the cover began, over otherwise, the mate down, at
    /// `max_s`.
    enemy_down: u32,
    fight_over: u32,
    mate_down: u32,
    long_enough: u32,
}

impl CoverCounts {
    /// A spot search's answer counted.
    fn searched(&mut self, answer: Result<Vec3, NoCover>) {
        match answer {
            Ok(_) => self.found += 1,
            Err(NoCover::NoSightSpot) => self.no_sight_spot += 1,
            Err(NoCover::OnlyInFile) => self.only_in_file += 1,
            Err(NoCover::OnlyDeadLanes) => self.only_dead_lanes += 1,
            // Not a search's answer (asked before the search).
            Err(NoCover::FightOver | NoCover::MateUnknown | NoCover::EnemyUnknown) => {}
        }
    }

    fn add(&mut self, other: Self) {
        let Self { found, no_sight_spot, only_in_file, only_dead_lanes, taken, none_at_take, enemy_down, fight_over, mate_down, long_enough } = other;
        self.found += found;
        self.no_sight_spot += no_sight_spot;
        self.only_in_file += only_in_file;
        self.only_dead_lanes += only_dead_lanes;
        self.taken += taken;
        self.none_at_take += none_at_take;
        self.enemy_down += enemy_down;
        self.fight_over += fight_over;
        self.mate_down += mate_down;
        self.long_enough += long_enough;
    }

    /// The crew's part of the match-end line.
    fn line(&self) -> String {
        format!(
            "spot searches {}: found {}, none {} (no sight spot {}, only in file {}, only on dead lanes {}); taken {}, no spot at the \
             take {}; ended: enemy down {}, fight over {}, mate down {}, long enough {}",
            self.found + self.no_sight_spot + self.only_in_file + self.only_dead_lanes,
            self.found,
            self.no_sight_spot + self.only_in_file + self.only_dead_lanes,
            self.no_sight_spot,
            self.only_in_file,
            self.only_dead_lanes,
            self.taken,
            self.none_at_take,
            self.enemy_down,
            self.fight_over,
            self.mate_down,
            self.long_enough
        )
    }
}

impl crate::v026g::bots::Bots {
    /// [PL1] The bots' cover Trades over the match as the match-end log line (`the bots' cover Trades: ...`), by crew
    /// ([`CoverCounts::line`]).
    pub(crate) fn cover_trade_report(&self) -> String {
        let counts = self.sides.by_crew(self.memo.cover_counts(), |sum: &mut CoverCounts, one| sum.add(one));
        self.sides.crew_lines(&counts, CoverCounts::line)
    }
}

/// [PL1] The seed of a cover's spot search: the bot, the mate, the enemy and the time, so a bench run repeats.
fn cover_seed(bot: Place, mate: Place, enemy: Place, now: u32) -> u64 {
    ((bot as u64) << 48) ^ ((mate as u64) << 40) ^ ((enemy as u64) << 32) ^ u64::from(now) ^ 0xc0_7e5
}

/// [PL1] The cover this bot would take of `mate`'s fight: the enemy it covers him from ([`answer_enemy`]) and the spot it covers
/// him from ([`cover_spot`]), or why it has none. The spot search goes through the memo (`memo::Memo::cover`): one search per
/// bot, mate and enemy per `memo::COVER_KEEP_MS`, so the offer ([`candidates`]) and the take ([`start_cover`]) read the same
/// answer and the take gets the spot the offer was made on. A kept spot is tested again against the mate's, the enemy's and the
/// fresh deaths' places now ([`cover_ok`], the spawn areas: no sight ray); one that no longer covers the fight is searched
/// again at once.
fn cover_for(cx: &Ctx, rules: &GroupUp, mate: Place) -> Result<(Place, Vec3), NoCover> {
    let enemy = answer_enemy(cx, mate).ok_or(NoCover::FightOver)?;
    let Some(mate_at) = cx.known_place(mate) else {
        count(Count::CoverMateUnknown);
        return Err(NoCover::MateUnknown);
    };
    let enemy_at = cx.known_place(enemy).ok_or(NoCover::EnemyUnknown)?;
    let search = || {
        let mut rng = Rng::new(cover_seed(cx.me.place, mate, enemy, cx.now));
        let answer = cover_spot(cx, rules, mate_at, enemy_at, &mut rng);
        cx.memo.count_cover(cx.me.side, |c| c.searched(answer));
        answer
    };
    let kept = cx.memo.cover(cx.me.place, mate, enemy, cx.now, search)?;
    let covers = !cx.tactics.in_spawn_area(kept, None) && cover_ok(kept, mate_at, enemy_at, &cx.team.combat.losses, cx.now, rules).is_ok();
    if covers {
        return Ok((enemy, kept));
    }
    cx.memo.forget_cover(cx.me.place, mate, enemy);
    let spot = cx.memo.cover(cx.me.place, mate, enemy, cx.now, search)?;
    Ok((enemy, spot))
}

/// [PL1] The note for a cover not offered: `nav: no cover Trade for mate M on enemy E: <why>`, once per bot, fight and reason
/// (`nav_log::Kind::Cover`, rate-limited and capped as the other kinds of its sort, apart from the job roles' lines).
fn note_no_cover(cx: &Ctx, mate: Place, why: NoCover) {
    let enemy = answer_enemy(cx, mate);
    let since = cx.team.fights.fighting.iter().find(|f| f.mate == mate && Some(f.enemy) == enemy).map(|f| f.since);
    let on = enemy.map_or(String::new(), |e| format!(" on enemy {e}"));
    cx.lines.push(
        nav_log::Kind::Cover,
        Some(nav_log::key(("no cover Trade", mate, enemy, since, why.word()))),
        format!("{}no cover Trade for mate {mate}{on}: {}", nav_log::PREFIX, why.word()),
    );
}

/// The enemy this bot covers `mate` from: the one its answer names ([fix-team `threat.support_attackers`]: one of his
/// attackers), else his first fight's; none when that fight is over.
fn answer_enemy(cx: &Ctx, mate: Place) -> Option<Place> {
    let fighting = &cx.team.fights.fighting;
    match cx.team.fights.answers.iter().find(|a| a.bot == cx.me.place && a.mate == mate) {
        Some(a) => fighting.iter().any(|f| f.mate == mate && f.enemy == a.enemy).then_some(a.enemy),
        None => fighting.iter().find(|f| f.mate == mate).map(|f| f.enemy),
    }
}

/// [A297 `tdm.group`] The cover of `mate`'s fight: its spot, picked once. [PL1] The spot the offer was made on ([`cover_for`]);
/// none only when the fight changed between the offer and the take (counted: `Count::NoCoverAtTake`).
fn start_cover(cx: &Ctx, rules: &GroupUp, mate: Place) -> State {
    match cover_for(cx, rules, mate) {
        Ok((enemy, spot)) => {
            count(Count::CoverTaken);
            cx.memo.count_cover(cx.me.side, |c| c.taken += 1);
            State::Cover { mate, enemy, spot, until: cx.now + (rules.max_s.get() * 1000.0) as u32, quiet_since: None }
        }
        Err(why) => {
            count(Count::NoCoverAtTake);
            cx.memo.count_cover(cx.me.side, |c| c.none_at_take += 1);
            log::debug!("player {} (the server's bot) at {} ms: no cover Trade for mate {mate} at the take: {}", cx.me.place, cx.now, why.word());
            State::NoCover
        }
    }
}

/// [A297 `tdm.group`] A cover's step: to the spot (run, then walk the last `walk_m`), the view on the enemy's known place;
/// over when the mate died (his death is the next poll's trade), his fight has been over `linger_s`, or at `max_s`.
fn step_cover(state: &mut State, cx: &Ctx) -> Step {
    let Some(rules) = cx.tuning.threat.support else {
        return Step::Failed("not grouping");
    };
    let State::Cover { mate, enemy, spot, until, quiet_since } = state else {
        return Step::Failed("not a cover");
    };
    if cx.now >= *until {
        cx.memo.count_cover(cx.me.side, |c| c.long_enough += 1);
        return Step::Done("covered long enough");
    }
    if cx.known_place(*mate).is_none() {
        cx.memo.count_cover(cx.me.side, |c| c.mate_down += 1);
        return Step::Done("mate down");
    }
    let fighting = cx.team.fights.fighting.iter().any(|f| f.mate == *mate);
    if fighting {
        *quiet_since = None;
    } else {
        let since = *quiet_since.get_or_insert(cx.now);
        if cx.now.saturating_sub(since) >= (rules.linger_s.get() * 1000.0) as u32 {
            // [PL1] Its enemy killed since the cover began (the kill feed's), for the match-end line.
            let began = until.saturating_sub((rules.max_s.get() * 1000.0) as u32);
            let killed = cx.view.deaths.iter().any(|d| d.place == *enemy && d.time >= began);
            cx.memo.count_cover(cx.me.side, |c| if killed { c.enemy_down += 1 } else { c.fight_over += 1 });
            return Step::Done("mate's fight over");
        }
    }
    let look = Look::At(cx.known_place(*enemy).unwrap_or(*spot));
    let d = cx.me.feet.distance_xz(*spot);
    let reach = cx.num(n::REACH_M);
    if d <= reach {
        if fighting {
            count(Count::CoverHeld);
        }
        return Step::Continue(Intent::stay().looking(look));
    }
    let rush = cx.vulnerable_near(cx.known_place(*enemy).unwrap_or(*spot));
    let pace = if d > rules.walk_m.get() || rush { Pace::Run } else { Pace::Walk };
    Step::Continue(Intent::to(*spot, pace).within(reach * 0.7).looking(look))
}

pub(super) fn step(state: &mut State, target: TargetRef, cx: &Ctx, rng: &mut Rng) -> Step {
    let num = |number| cx.num(number);
    let (until, from) = match state {
        State::Trade { until, from } => (*until, *from),
        State::Cover { .. } => return step_cover(state, cx),
        State::NoCover => return Step::Failed("no spot covers the mate's fight"),
        State::StrikeGather { gather_at, target_at } => {
            match cx.team.orders.tdm_strike.role(cx.me.place) {
                Some(crate::v026g::bots::tdm_strike::Role::Gather { target: st, .. }) => {
                    *target_at = st.at();
                }
                _ => return Step::Done("tdm strike gather ended"),
            }
            if !cx.can_go(*gather_at) || !cx.tactics.fine_goal(*gather_at, cx.now, cx.bot.map_side) {
                log::debug!(
                    "trade: bot {} strike gather spot ({:.1}, {:.1}) shut at {} ms",
                    cx.me.place,
                    gather_at.x,
                    gather_at.z,
                    cx.now
                );
                return Step::Failed("strike gather spot shut");
            }
            let d = cx.me.feet.distance_xz(*gather_at);
            let look = Look::At(*target_at);
            if d <= 2.5 {
                return Step::Continue(Intent::stay().crouched().looking(look));
            }
            let pace = if d > 10.0 { Pace::Cruise } else { Pace::Walk };
            return Step::Continue(Intent::to(*gather_at, pace).within(2.0).looking(look));
        }
        State::StrikeCommit { enemy, spot, target_at, repick_at, until } => {
            if cx.now >= *until || !cx.team.orders.tdm_strike.is_committed(cx.me.place) {
                return Step::Done("tdm strike commit ended");
            }
            if let Some(st) = cx.team.orders.tdm_strike.target() {
                *enemy = st.enemy();
            }
            let look_at = cx
                .known_place(*enemy)
                .or_else(|| cx.team.orders.tdm_strike.target().map(|t| t.at()))
                .unwrap_or(*target_at);
            let drifted = cx.now >= *repick_at && look_at.distance_xz(*target_at) > STRIKE_COMMIT_DRIFT_M;
            if !cx.can_go(*spot) {
                match strike_commit_spot(cx, look_at, None, 16, rng) {
                    Some(alt) => {
                        log::debug!(
                            "trade: bot {} strike commit repicked reachable spot ({:.1}, {:.1}) at {} ms",
                            cx.me.place,
                            alt.x,
                            alt.z,
                            cx.now
                        );
                        *spot = alt;
                        *target_at = look_at;
                        *repick_at = cx.now.saturating_add(STRIKE_COMMIT_REPICK_MS);
                    }
                    None => return Step::Failed("no reachable strike commit spot"),
                }
            } else if drifted {
                *target_at = look_at;
                *repick_at = cx.now.saturating_add(STRIKE_COMMIT_REPICK_MS);
                if let Some(alt) = strike_commit_spot(cx, look_at, None, 16, rng) {
                    log::debug!(
                        "trade: bot {} strike commit repicked spot ({:.1}, {:.1}) after >10 m target drift at {} ms",
                        cx.me.place,
                        alt.x,
                        alt.z,
                        cx.now
                    );
                    *spot = alt;
                }
            }
            let look = Look::At(look_at);
            let d = cx.me.feet.distance_xz(*spot);
            if d <= num(n::REACH_M) {
                return Step::Continue(Intent::stay().looking(look));
            }
            let rush = cx.vulnerable_near(look_at) || cx.flushed_near(look_at);
            let pace = if rush {
                Pace::Run
            } else if d > num(n::WALK_M) {
                Pace::Cruise
            } else {
                Pace::Walk
            };
            return Step::Continue(
                Intent::to(*spot, pace)
                    .within(num(n::REACH_M) * 0.7)
                    .looking(look),
            );
        }
    };
    if cx.now >= until {
        return Step::Done("traded or broke off");
    }
    let Some(body) = cx.point_of(target) else {
        return Step::Failed("no spot to trade on");
    };
    // [A297 `tdm.group`, A302 `threat.trade_cover`] From the cover spot when one was found (or where it stood), else on the body's
    // spot.
    let spot = from.unwrap_or(body);
    // The killer: the known enemy nearest the body's spot.
    let killer = killer_near(cx, body);
    let look = Look::At(killer.unwrap_or(body));
    let d = cx.me.feet.distance_xz(spot);
    if d <= num(n::REACH_M) {
        return Step::Continue(Intent::stay().looking(look));
    }
    let rush = cx.vulnerable_near(killer.unwrap_or(body));
    let pace = if d > num(n::WALK_M) || rush {
        Pace::Run
    } else {
        Pace::Walk
    };
    Step::Continue(
        Intent::to(spot, pace)
            .within(num(n::REACH_M) * 0.7)
            .looking(look),
    )
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::know::{DangerSpot, Memory, ShotFrom, Source, TeamKnowledge};
    use crate::v026g::bots::objective::{Mode, TeamMode};
    use crate::v026g::bots::side::{Party, Scope};
    use crate::v026g::bots::view::Death;

    const SPOT: Vec3 = Vec3::new(38.0, 0.0, 33.0);

    /// Bot 0 at (28, 0, 35), its partner 2 died at `SPOT` `ago` ms back;
    /// the killer, enemy 1, heard at (48, 0, 34).
    fn widowed(ago: u32) -> Scenario {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, Vec3::new(28.0, 0.0, 35.0));
        s.bot(2, 0, SPOT).alive = false;
        s.enemy(1, 1, Vec3::new(48.0, 0.0, 34.0), Some(Source::Heard));
        s.partner = Some(2);
        let time = s.view.clock - ago;
        s.view.deaths.push(Death {
            place: 2,
            at: SPOT,
            time,
        });
        s
    }

    fn trades(s: &Scenario) -> Vec<Candidate> {
        let mut out = Vec::new();
        candidates(&s.cx(0), &mut out);
        out
    }

    #[test]
    fn a_fresh_partner_death_is_an_alarm_and_an_old_one_or_a_strangers_is_not() {
        let s = widowed(1_000);
        let out = trades(&s);
        assert_eq!(out.len(), 1, "{out:#?}");
        assert_eq!(out[0].rank, Rank::Alarm);
        assert_eq!(out[0].target, TargetRef::Point(SPOT));
        assert_eq!(s.candidates(0)[0].kind, PlayKind::Trade);
        assert!(trades(&widowed(5_000)).is_empty(), "too old");
        let mut s = widowed(1_000);
        s.partner = Some(3);
        assert!(trades(&s).is_empty(), "not its partner");
        let mut s = widowed(1_000);
        s.view.places[0].carried = Carried::Battery(0);
        assert!(trades(&s).is_empty(), "a carrier");
        // The team's danger spot says it as well as the feed.
        let mut s = widowed(1_000);
        s.view.deaths.clear();
        let time = s.view.clock - 500;
        s.team.combat.danger.push(DangerSpot {
            at: SPOT,
            time,
            victim: 2,
        });
        assert_eq!(trades(&s).len(), 1);
    }

    /// Men who tell each other by voice alone read no kill feed: the partner's death is traded once they know of it by themselves.
    #[test]
    fn a_partners_death_nobody_told_of_is_not_traded() {
        let mut s = widowed(1_000);
        s.team = TeamKnowledge::of(Scope::of_group(Party::numbered(1), 1), &Tuning::default());
        assert!(trades(&s).is_empty());
        let time = s.view.clock - 500;
        s.team.combat.danger.push(DangerSpot { at: SPOT, time, victim: 2 });
        assert_eq!(trades(&s).len(), 1);
    }

    /// The partner called out a hit from a direction alone (a shooter
    /// nobody sensed, match report section 10): his death is not traded
    /// into that lane, unless an enemy is known near the spot.
    #[test]
    fn a_partner_shot_from_afar_is_not_traded_into_his_lane() {
        let called = |s: &mut Scenario, by: Place, ago: u32| {
            let time = s.view.clock - ago;
            s.team.call_shot_from(ShotFrom {
                by,
                at: SPOT,
                bearing: 1.5,
                time,
            });
        };
        // The killer heard 10 m from the spot: traded as before.
        let mut s = widowed(1_000);
        called(&mut s, 2, 1_500);
        assert_eq!(trades(&s).len(), 1, "an enemy known near the spot");
        // Nobody known near it: no trade.
        let mut s = widowed(1_000);
        s.memory = Memory::default();
        called(&mut s, 2, 1_500);
        assert!(trades(&s).is_empty());
        // Another teammate's callout, or one long before the death: traded.
        let mut s = widowed(1_000);
        s.memory = Memory::default();
        called(&mut s, 3, 1_500);
        assert_eq!(trades(&s).len(), 1, "not the partner's");
        let mut s = widowed(1_000);
        s.memory = Memory::default();
        called(&mut s, 2, 12_000);
        assert_eq!(trades(&s).len(), 1, "too old");
    }

    /// At a battery's work a bot trades only a death near it (20 m); at
    /// any other play out to 50 m.
    #[test]
    fn at_a_batterys_work_only_a_near_death_is_traded() {
        let at = |d: f32, current: Option<(PlayKind, TargetRef, u32)>| {
            let mut s = widowed(1_000);
            s.view.places[0].feet = SPOT + Vec3::new(-d, 0.0, 0.0);
            s.current = current;
            trades(&s).len()
        };
        let since = Some(1_000);
        let collect = since.map(|t| (PlayKind::Collect, TargetRef::Battery(0), t));
        let crossfire = since.map(|t| (PlayKind::Crossfire, TargetRef::None, t));
        assert_eq!(at(15.0, collect), 1, "near: traded");
        assert_eq!(at(30.0, collect), 0, "far: it keeps at the battery");
        assert_eq!(at(30.0, crossfire), 1, "no battery's work: traded");
        assert_eq!(at(30.0, None), 1);
        assert_eq!(at(60.0, None), 0, "past max_m");
    }

    #[test]
    fn it_trades_alike_in_every_mode() {
        let score = |mode| {
            let mut s = widowed(1_000);
            s.view.mode = mode;
            trades(&s)[0].score.get()
        };
        let batteries = score(Mode::Teams(TeamMode::Batteries));
        assert_eq!(batteries, score(Mode::Teams(TeamMode::TeamDeathmatch)));
        assert_eq!(batteries, score(Mode::Teams(TeamMode::TimedBatteries)));
    }

    #[test]
    fn it_goes_at_the_spot_looking_at_the_killer_and_breaks_off_in_about_three_seconds() {
        let mut s = widowed(500);
        let killer = Vec3::new(48.0, 0.0, 34.0);
        let steps = s.run(0, PlayKind::Trade, TargetRef::Point(SPOT), 30, 250, 4.0);
        assert!(
            matches!(&steps[0], Step::Continue(i) if matches!(i.go, Go::To { at, .. } if at == SPOT) && i.look == Look::At(killer)),
            "{steps:?}"
        );
        assert_eq!(steps.last(), Some(&Step::Done("traded or broke off")));
        let ms = (steps.len() - 1) as f32 * 250.0;
        assert!((2_500.0..=3_750.0).contains(&ms), "{ms}");
        assert!(s.view.places[0].feet.distance_xz(SPOT) < 6.0);
    }

    /// [A396] The bound is the straight ground distance to the body (the finding's measure): bot 0 10.2 m from it (20.0 m from
    /// the killer, 25.0 m of `path_dist`) walks onto the body; 30 m off it starts from a spot that sees the killer, and with
    /// the killer not known it does not trade; with `threat.trade_reach` off, as before.
    #[test]
    fn a_trade_over_25_m_from_the_body_starts_off_it_or_is_not_taken() {
        let from = |s: &Scenario| match start(TargetRef::Point(SPOT), &s.cx(0), &mut Rng::new(3)) {
            State::Trade { from, .. } => from,
            other => panic!("{other:?}"),
        };
        let near = widowed(1_000);
        assert_eq!(from(&near), None, "10.2 m from the body: onto it");
        let mut far = widowed(1_000);
        far.view.places[0].feet = SPOT + Vec3::new(-30.0, 0.0, 0.0);
        assert_eq!(trades(&far).len(), 1, "the killer known: taken");
        let spot = from(&far).expect("from a spot off the body");
        assert!(spot.distance_xz(SPOT) > 1.0, "{spot:?}");
        far.memory = Memory::default();
        assert!(trades(&far).is_empty(), "the killer not known: no trade");
    }

    /// Bot 0 at (28, 0, 35), its partner 2 at (38, 0, 33) fighting enemy 1, whom bot 0 heard at (58, 0, 34).
    fn covering() -> Scenario {
        use crate::v026g::bots::know::Fighting;
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(28.0, 0.0, 35.0));
        s.bot(2, 0, SPOT);
        s.enemy(1, 1, Vec3::new(58.0, 0.0, 34.0), Some(Source::Heard));
        s.partner = Some(2);
        s.team.fights.fighting = vec![Fighting { mate: 2, enemy: 1, since: s.view.clock - 500 }];
        s.team.fights.answers = vec![crate::v026g::bots::know::Answer { mate: 2, enemy: 1, bot: 0 }];
        s.tuning.threat.support = None;
        s
    }

    /// [fix-team 3] With `threat.support` (the default) the fight is answered in every mode, in the fight band, by the bot the
    /// commander gave it; off, no cover before a death.
    #[test]
    fn the_support_answers_a_mates_fight_in_every_mode_in_the_fight_band() {
        assert!(trades(&covering()).is_empty(), "off: no trade before a death");
        for mode in [Mode::Teams(TeamMode::Batteries), Mode::Teams(TeamMode::TeamDeathmatch)] {
            let mut s = covering();
            s.view.mode = mode;
            s.tuning.threat.support = crate::v026g::bots::tuning::Tuning::default().threat.support;
            assert!(s.tuning.threat.support.is_some(), "on by default");
            let out = trades(&s);
            assert_eq!(out.len(), 1, "{mode:?}: {out:#?}");
            assert_eq!((out[0].target, out[0].rank), (TargetRef::Place(2), Rank::Fight), "{mode:?}");
            // Its start: a cover spot with a line on the mate's enemy, the shared target; [PL1] the spot the offer was made on.
            let offered = cover_for(&s.cx(0), &GroupUp::default(), 2).expect("offered with a spot");
            let mut rng = Rng::new(7);
            match start(TargetRef::Place(2), &s.cx(0), &mut rng) {
                State::Cover { mate: 2, enemy: 1, spot, .. } => assert_eq!((1, spot), offered, "{mode:?}"),
                other => panic!("{mode:?}: {other:?}"),
            }
            // Given to another bot: none.
            s.team.fights.answers = vec![crate::v026g::bots::know::Answer { mate: 2, enemy: 1, bot: 3 }];
            assert!(trades(&s).is_empty());
        }
    }

    /// [PL1] The live case (match 0e44747b, bot 1 at 687,714 ms; 529 such takes in 13 logged matches): the commander gave bot
    /// 1, on a Cut, mate 14's fight; `Trade Place(14)` was offered in the fight band with no spot covering it, taken over the
    /// Cut, and ended in its first step (`ends Trade: no spot covers the mate's fight`), the Cut on its 30 s cooldown. Here bot
    /// 0 holds a Crossfire and answers mate 2's fight with enemy 1, heard behind the field's wall (x = 40, z 0-25): no spot of
    /// the ring round the mate (6-15 m) sees him. No cover is offered, so nothing outranks the hold (the commander's idle-hold
    /// pivot needs a Trade candidate on the mate, `commander.rs`); the note says why, once. Before PL1 the offer was made and
    /// its take failed at once, as live.
    #[test]
    fn pl1_no_cover_trade_is_offered_where_no_spot_covers_the_mates_fight() {
        use crate::v026g::bots::group;
        use crate::v026g::bots::know::{Answer, Fighting};
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.tuning.threat.support = crate::v026g::bots::tuning::Tuning::default().threat.support;
        s.bot(0, 0, Vec3::new(20.0, 0.0, 22.0));
        s.bot(2, 0, Vec3::new(20.0, 0.0, 10.0));
        s.enemy(1, 1, Vec3::new(60.0, 0.0, 10.0), Some(Source::Heard));
        s.team.fights.fighting = vec![Fighting { mate: 2, enemy: 1, since: s.view.clock - 500 }];
        s.team.fights.answers = vec![Answer { mate: 2, enemy: 1, bot: 0 }];
        s.current = Some((PlayKind::Crossfire, TargetRef::Exit(0), s.view.clock - 8_000));
        let before = group::counted();
        let cx = s.cx(0);
        let mut out = Vec::new();
        candidates(&cx, &mut out);
        assert!(!out.iter().any(|c| c.kind == PlayKind::Trade && c.target == TargetRef::Place(2)), "no cover offered: {out:#?}");
        let lines: Vec<(nav_log::Kind, String)> = cx.lines.take().into_iter().map(|(kind, _, text, _)| (kind, text)).collect();
        assert_eq!(lines, [(nav_log::Kind::Cover, "nav: no cover Trade for mate 2 on enemy 1: no spot round him sees the enemy".to_string())]);
        let no_sight = |c: [u64; group::COUNTS.len()]| c[group::Count::NoSightSpot as usize];
        assert_eq!(no_sight(group::counted()) - no_sight(before), 1);
        // The commander's assignment (`team::assign`) over the bot's own candidates and its running hold's: the Crossfire stays,
        // unchanged, so `Bot::give_way` starts no cooldown. The idle-hold pivot (`commander.rs`) demotes the hold only for a Trade
        // candidate on the mate (`has_support`), which there is none of; the fight itself cannot be staged through a whole commander
        // pass here (the fights are the reflexes' targets).
        let running = crate::v026g::bots::team::Assignment {
            kind: PlayKind::Crossfire,
            target: TargetRef::Exit(0),
            slot: None,
            score: 0.45,
            since: s.view.clock - 8_000,
            reason: "running",
        };
        out.push(Candidate {
            kind: PlayKind::Crossfire,
            target: TargetRef::Exit(0),
            rank: Rank::Fight,
            score: Score::new(0.45),
            why: Explain::default(),
            slot: None,
        });
        let asking = crate::v026g::bots::team::Asking {
            place: 0,
            candidates: out,
            current: Some(&running),
            commit: crate::v026g::bots::team::Commit::Free,
        };
        let decided = crate::v026g::bots::team::assign(vec![asking], s.view.clock);
        assert_eq!(decided.len(), 1);
        assert_eq!((decided[0].assignment.kind, decided[0].assignment.target, decided[0].changed), (PlayKind::Crossfire, TargetRef::Exit(0), false));
        // Were it taken, its first step would fail: the instant Trade of the live matches (the same search, read from the memo).
        let mut taken = start(TargetRef::Place(2), &s.cx(0), &mut Rng::new(1));
        assert_eq!(taken, State::NoCover);
        assert_eq!(step(&mut taken, TargetRef::Place(2), &s.cx(0), &mut Rng::new(1)), Step::Failed("no spot covers the mate's fight"));
        assert_eq!(no_sight(group::counted()) - no_sight(before), 1, "one search");
        let counts = s.memo.cover_counts()[0].1;
        assert_eq!((counts.no_sight_spot, counts.none_at_take, counts.found), (1, 1, 0));
        // A wall's end moves into the ring: a spot round him now sees the enemy (bot 0's search 2 s on), and the cover is offered.
        s.enemy(1, 1, Vec3::new(55.0, 0.0, 30.0), Some(Source::Heard));
        s.view.clock += crate::v026g::bots::plays::memo::COVER_KEEP_MS;
        assert!(trades(&s).iter().any(|c| c.target == TargetRef::Place(2) && c.rank == Rank::Fight));
    }

    /// [PL1] A bot the commander names a fight's answerer with no cover for it trades as any other bot: its partner's fresh death
    /// is offered, and a running trade on a spot stays a candidate (the commander counts a bot on such a trade as free to answer,
    /// so it is named again at every pass while the fight lasts).
    #[test]
    fn pl1_an_answerer_with_no_cover_still_trades_a_partners_death() {
        use crate::v026g::bots::know::{Answer, Fighting};
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.tuning.threat.support = crate::v026g::bots::tuning::Tuning::default().threat.support;
        s.bot(0, 0, Vec3::new(20.0, 0.0, 22.0));
        s.bot(2, 0, Vec3::new(20.0, 0.0, 10.0));
        s.enemy(1, 1, Vec3::new(60.0, 0.0, 10.0), Some(Source::Heard));
        s.team.fights.fighting = vec![Fighting { mate: 2, enemy: 1, since: s.view.clock - 500 }];
        s.team.fights.answers = vec![Answer { mate: 2, enemy: 1, bot: 0 }];
        // Its partner 3 died 12 m off a second ago; the killer is the enemy heard near.
        let body = Vec3::new(30.0, 0.0, 30.0);
        s.bot(3, 0, body).alive = false;
        s.enemy(4, 1, Vec3::new(36.0, 0.0, 34.0), Some(Source::Heard));
        s.partner = Some(3);
        let time = s.view.clock - 1_000;
        s.view.deaths.push(Death { place: 3, at: body, time });
        let out = trades(&s);
        assert!(!out.iter().any(|c| c.target == TargetRef::Place(2)), "no cover: {out:#?}");
        assert!(out.iter().any(|c| c.target == TargetRef::Point(body) && c.rank == Rank::Alarm), "the partner's death: {out:#?}");
        // Running that trade: it stays a candidate.
        s.current = Some((PlayKind::Trade, TargetRef::Point(body), s.view.clock - 500));
        assert!(trades(&s).iter().any(|c| c.target == TargetRef::Point(body)), "the running trade");
    }

    /// [PL1] The offer's spot search is made once per bot, mate and enemy per `memo::COVER_KEEP_MS`: the commander's passes
    /// within it and the take read the same answer; after it, a new search.
    #[test]
    fn pl1_the_cover_spot_is_searched_once_per_keep_and_the_take_gets_it() {
        let mut s = covering();
        s.tuning.threat.support = crate::v026g::bots::tuning::Tuning::default().threat.support;
        let searches = |s: &Scenario| {
            let c = s.memo.cover_counts()[0].1;
            c.found + c.no_sight_spot + c.only_in_file + c.only_dead_lanes
        };
        for _ in 0..3 {
            assert_eq!(trades(&s).len(), 1);
            s.view.clock += 500;
        }
        assert_eq!(searches(&s), 1, "three passes in 1.5 s, one search");
        let offered = cover_for(&s.cx(0), &GroupUp::default(), 2).expect("a spot");
        let State::Cover { spot, .. } = start(TargetRef::Place(2), &s.cx(0), &mut Rng::new(9)) else {
            panic!("a cover");
        };
        assert_eq!(spot, offered.1, "the take gets the offer's spot");
        assert_eq!((searches(&s), s.memo.cover_counts()[0].1.taken), (1, 1));
        // A teammate killed on the kept spot since: the take tests it again and searches anew, off the death.
        let rules = GroupUp::default();
        s.team.combat.losses.push(crate::v026g::bots::know::Loss { at: spot, time: s.view.clock, spawner: None });
        let State::Cover { spot: fresh, .. } = start(TargetRef::Place(2), &s.cx(0), &mut Rng::new(9)) else {
            panic!("a cover off the death");
        };
        assert!(fresh.distance_xz(spot) > rules.dead_m.get(), "{fresh:?} against {spot:?}");
        assert_eq!(searches(&s), 2, "searched again for the death");
        s.team.combat.losses.clear();
        s.memo.forget_cover(0, 2, 1);
        assert_eq!(trades(&s).len(), 1);
        assert_eq!(searches(&s), 3);
        s.view.clock += crate::v026g::bots::plays::memo::COVER_KEEP_MS;
        assert_eq!(trades(&s).len(), 1);
        assert_eq!(searches(&s), 4, "searched again after the keep");
    }

    #[test]
    fn tdm_strike_trade_skips_unreachable_gather_and_does_not_churn_with_answering() {
        use crate::v026g::bots::know::{Answer, Fighting};
        use crate::v026g::bots::tdm_strike::{StrikeTarget, TdmStrike};
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.tuning.tdm.strike = Some(crate::v026g::bots::tuning::TdmStrikeTuning::default());
        s.tuning.threat.support = crate::v026g::bots::tuning::Tuning::default().threat.support;
        s.bot(0, 0, Vec3::new(25.0, 0.0, 32.0));
        s.bot(2, 0, Vec3::new(38.0, 0.0, 33.0));
        let enemy_at = Vec3::new(58.0, 0.0, 34.0);
        s.enemy(1, 1, enemy_at, Some(Source::Heard));
        let gather_at = Vec3::new(35.0, 0.0, 30.0);
        s.team.orders.tdm_strike = TdmStrike::Gather {
            target: StrikeTarget::Cluster { enemy: 1, at: enemy_at },
            members: vec![0, 2],
            gather_at,
            since: s.view.clock,
        };
        // Reachable gather spot is offered at Rank::Objective.
        let out = trades(&s);
        assert!(
            out.iter().any(|c| c.target == TargetRef::Point(gather_at) && c.rank == Rank::Objective),
            "{out:#?}"
        );

        // Once running the strike Gather, `answering(cx)` must NOT emit a competing Trade candidate.
        s.current = Some((PlayKind::Trade, TargetRef::Point(gather_at), s.view.clock));
        s.team.fights.fighting = vec![Fighting { mate: 2, enemy: 1, since: s.view.clock - 500 }];
        s.team.fights.answers = vec![Answer { mate: 2, enemy: 1, bot: 0 }];
        let out = trades(&s);
        assert_eq!(out.len(), 1, "must not churn running strike Trade with answering(): {out:#?}");
        assert_eq!(out[0].target, TargetRef::Point(gather_at));
        assert_eq!(out[0].rank, Rank::Objective);

        // Unreachable gather spot is NOT offered and must NOT leak through as Rank::Alarm.
        s.no_way_to = vec![(gather_at, s.view.clock + 10_000)];
        s.team.fights.fighting.clear();
        s.team.fights.answers.clear();
        let out = trades(&s);
        assert!(
            out.is_empty(),
            "unreachable gather_at must not be offered or leaked to Rank::Alarm: {out:#?}"
        );
    }

    /// Once the strike is over the walk to its point is no trade any more, and the bot is free for what comes next.
    #[test]
    fn a_strikes_point_is_left_when_the_strike_is_over() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.tuning.tdm.strike = Some(crate::v026g::bots::tuning::TdmStrikeTuning::default());
        s.bot(0, 0, Vec3::new(25.0, 0.0, 32.0));
        s.current = Some((PlayKind::Trade, TargetRef::Point(Vec3::new(35.0, 0.0, 30.0)), s.view.clock));
        assert!(trades(&s).is_empty());
    }

    #[test]
    fn committed_push_suppresses_new_and_running_non_strike_trades() {
        use crate::v026g::bots::push::{Push, Target};
        let target = Target::Container { id: 1, at: Vec3::new(68.0, 0.0, 30.0), batteries: 2 };
        let mut s = widowed(1_000);
        assert_eq!(trades(&s).len(), 1, "baseline partner death offers Trade");

        // During Push::Gather: new partner death Trade still fires.
        s.team.orders.push = Push::Gather { target, taker: 0, escorts: vec![4], since: s.view.clock };
        assert_eq!(trades(&s).len(), 1);

        // During Push::Commit when bot 0 is in Push: both new and running partner Trades are suppressed!
        s.team.orders.push = Push::Commit { target, taker: 0, escorts: vec![4], short_since: None, second: None };
        assert!(trades(&s).is_empty(), "new partner death Trade suppressed in Push::Commit");
        s.current = Some((PlayKind::Trade, TargetRef::Point(SPOT), s.view.clock - 500));
        assert!(trades(&s).is_empty(), "running non-strike Trade continuation suppressed in Push::Commit");

        // Non-member bot keeps partner death Trade.
        s.team.orders.push = Push::Commit { target, taker: 4, escorts: vec![6], short_since: None, second: None };
        assert_eq!(trades(&s).len(), 1, "non-member still trades partner");
    }

    #[test]
    fn strike_commit_ignores_unroutable_anchor_and_repicks_after_target_drift() {
        use crate::v026g::bots::tdm_strike::{StrikeTarget, TdmStrike};
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.tuning.tdm.strike = Some(crate::v026g::bots::tuning::TdmStrikeTuning::default());
        s.bot(0, 0, Vec3::new(25.0, 0.0, 32.0));
        let enemy_at = Vec3::new(50.0, 0.0, 32.0);
        s.enemy(1, 1, enemy_at, Some(Source::Seen));
        let offgrid_anchor = Vec3::new(500.0, 0.0, 500.0);
        s.team.orders.tdm_strike = TdmStrike::Commit {
            target: StrikeTarget::Cluster { enemy: 1, at: enemy_at },
            anchor: offgrid_anchor,
            members: vec![0, 2],
            since: s.view.clock,
            short_since: None,
        };
        s.no_way_to = vec![(offgrid_anchor, s.view.clock + 10_000)];
        let out = trades(&s);
        assert!(
            out.iter().any(|c| c.target == TargetRef::Point(offgrid_anchor) && c.rank == Rank::Objective),
            "fixed strike Commit anchor must bypass no_way/grid gate: {out:#?}"
        );

        let mut rng = Rng::new(3);
        let mut st = start(TargetRef::Point(offgrid_anchor), &s.cx(0), &mut rng);
        let State::StrikeCommit { repick_at, target_at, .. } = st else {
            panic!("expected StrikeCommit, got {st:?}");
        };
        assert_eq!(target_at, enemy_at);

        // Enemy drifts > 10 m; before repick_at it holds, at repick_at it updates target_at & repick_at.
        let drifted = Vec3::new(62.0, 0.0, 32.0);
        s.enemy(1, 1, drifted, Some(Source::Seen));
        let _ = step(&mut st, TargetRef::Point(offgrid_anchor), &s.cx(0), &mut rng);
        assert!(matches!(st, State::StrikeCommit { target_at: t, .. } if t == enemy_at));
        s.view.clock = repick_at;
        let _ = step(&mut st, TargetRef::Point(offgrid_anchor), &s.cx(0), &mut rng);
        assert!(matches!(st, State::StrikeCommit { target_at: t, repick_at: next, .. } if t == drifted && next > repick_at));
    }

    #[test]
    fn trade_and_strike_commit_upgrade_pace_to_run_when_vulnerable_or_flushed_near() {
        use crate::v026g::bots::know::{VulnerableCue, VulnerableKind};
        use crate::v026g::bots::tdm_strike::{StrikeTarget, TdmStrike};
        let mut s = widowed(500);
        let me_at = Vec3::new(28.0, 0.0, 35.0);
        // Short trade step (8 m <= walk_m): walks normally, runs once killer is vulnerable <= 14 m.
        let spot = me_at + Vec3::new(7.0, 0.0, 0.0);
        s.enemy(1, 1, spot + Vec3::new(3.0, 0.0, 0.0), Some(Source::Heard));
        let mut rng = Rng::new(4);
        let mut st = State::Trade { until: s.view.clock + 4_000, from: Some(spot) };
        let Step::Continue(walk_i) = step(&mut st, TargetRef::Point(SPOT), &s.cx(0), &mut rng) else {
            panic!("expected Continue");
        };
        assert_eq!(walk_i.pace, Pace::Walk);
        let now = s.view.clock;
        s.team.note_vulnerable(
            VulnerableCue {
                who: 1,
                at: spot + Vec3::new(3.0, 0.0, 0.0),
                kind: VulnerableKind::Reload,
                ready_at: now,
                until: now + 2_500,
            },
            now,
        );
        let Step::Continue(run_i) = step(&mut st, TargetRef::Point(SPOT), &s.cx(0), &mut rng) else {
            panic!("expected Continue");
        };
        assert_eq!(run_i.pace, Pace::Run);

        // StrikeCommit runs inside walk_m on flushed_zones post-blast too.
        let mut s2 = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s2.tuning.tdm.strike = Some(crate::v026g::bots::tuning::TdmStrikeTuning::default());
        s2.bot(0, 0, me_at);
        let him = me_at + Vec3::new(10.0, 0.0, 0.0);
        s2.enemy(1, 1, him, Some(Source::Seen));
        s2.team.orders.tdm_strike = TdmStrike::Commit {
            target: StrikeTarget::Cluster { enemy: 1, at: him },
            anchor: him,
            members: vec![0, 2],
            since: s2.view.clock,
            short_since: None,
        };
        let spot_short = me_at + Vec3::new(6.0, 0.0, 0.0);
        let mut st_strike = State::StrikeCommit {
            enemy: 1,
            spot: spot_short,
            target_at: him,
            repick_at: s2.view.clock + 5_000,
            until: s2.view.clock + 10_000,
        };
        let Step::Continue(base_s) = step(&mut st_strike, TargetRef::Point(him), &s2.cx(0), &mut rng) else {
            panic!("expected Continue");
        };
        assert_eq!(base_s.pace, Pace::Walk);
        let blast = s2.view.clock - 500;
        s2.team.note_flushed_zone(him, blast);
        let Step::Continue(flush_s) = step(&mut st_strike, TargetRef::Point(him), &s2.cx(0), &mut rng) else {
            panic!("expected Continue");
        };
        assert_eq!(flush_s.pace, Pace::Run);
    }
}
