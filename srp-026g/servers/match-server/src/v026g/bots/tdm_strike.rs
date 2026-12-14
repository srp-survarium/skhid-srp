//! Coordinated 2–3 bot split-angle strike for trailing teams in Team Deathmatch.
//!
//! `push.rs` only runs in battery modes (`has_items()`), leaving trailing TDM teams
//! under `tdm.behind_holds` with no coordinated offensive play to break an enemy
//! hold before the clock expires. `TdmStrike` fills that gap without feeding solo:
//!
//! - **When:** TDM only (`score() == Tickets`), `may_respawn` (never when tickets
//!   are out), and trailing (`ticket_gap <= -behind_tickets`, or `<= -late_tickets`
//!   with `time_left_s < late_left_s`).
//! - **What:** an active enemy `HeldLine` (`kills >= 1`) not currently under a
//!   `Breach`, else the most recently sensed enemy cluster (`Track::own` within
//!   `sensed_s`, outside enemy spawn).
//! - **Who:** `2..=3` free living bots (not in a fight, not in `zone_walk`, not in a
//!   `Breach`, `health >= min_health`), nearest to the target.
//! - **Flow:** `Idle -> Gather` (stage out of enemy sight until `>= min_group` are
//!   within `gather_m`, max `gather_s`) -> check `local_confidence >= start_confidence`
//!   (never commit 2 into 3+; abort if `< drop_confidence`) -> `Commit` (split-angle
//!   `Trade`/`Flank` offers with `>= bearing_min_deg` separation, max `commit_s`) ->
//!   `Resting { until: now + rest_s }`.

use mapdata::Vec3;
use survarium::v026g::loadouts::BotRole;

use super::plays::{PlayKind, TargetRef};
use super::team::to_segment;
use super::tuning::TdmStrikeTuning;
use super::view::Place;

/// Radius around the target / approach segment counted as local enemies and outcomes, m.
const LOCAL_ENEMY_M: f32 = 30.0;
/// Radius around the strike group within which nearby teammates count toward local strength, m.
const LOCAL_MATE_M: f32 = 18.0;
/// Outcome decay constant for local kills/losses, s (matches `Comeback::fade_s`).
const FADE_S: f32 = 20.0;
/// Grace window (ms) in `Commit` before a momentary confidence dip below `drop_confidence` aborts.
const COMMIT_SHORT_MS: u32 = 3_000;
/// Max distance (m) for live cluster target handoff during `Commit` if primary enemy dies/leaves.
const CLUSTER_HANDOFF_M: f32 = 18.0;

/// What a TDM strike targets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum StrikeTarget {
    /// An active enemy `HeldLine` (`kills >= 1`) not currently in a `Breach`.
    HeldLine { id: u32, shooter: Place, at: Vec3 },
    /// Most recently sensed enemy cluster (`Track::own` within `sensed_s`, outside enemy spawn).
    Cluster { enemy: Place, at: Vec3 },
}

impl StrikeTarget {
    pub(super) fn at(self) -> Vec3 {
        match self {
            Self::HeldLine { at, .. } | Self::Cluster { at, .. } => at,
        }
    }

    pub(super) fn enemy(self) -> Place {
        match self {
            Self::HeldLine { shooter, .. } | Self::Cluster { enemy: shooter, .. } => shooter,
        }
    }

    fn same(self, other: Self) -> bool {
        match (self, other) {
            (Self::HeldLine { id: a, .. }, Self::HeldLine { id: b, .. }) => a == b,
            (Self::Cluster { enemy: a, .. }, Self::Cluster { enemy: b, .. }) => a == b,
            _ => false,
        }
    }

    fn with_at(self, at: Vec3) -> Self {
        match self {
            Self::HeldLine { id, shooter, .. } => Self::HeldLine { id, shooter, at },
            Self::Cluster { enemy, .. } => Self::Cluster { enemy, at },
        }
    }
}

/// One living teammate bot as the TDM strike reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Member {
    pub(super) place: Place,
    pub(super) at: Vec3,
    pub(super) health: f32,
    /// Free to be recruited into a new strike (not in a fight, not in `zone_walk`, not in a `Breach`).
    pub(super) free: bool,
    /// Currently seeing an enemy (or actively exposed in a duel).
    pub(super) in_enemy_sight: bool,
    /// Optional loadout archetype for entry vs overwatch preference (None in standalone tests).
    pub(super) role: Option<BotRole>,
    /// Whether this bot currently carries an unused frag grenade.
    pub(super) has_frag: bool,
}

/// Commander-tick snapshot for [`TdmStrike::next`].
pub(super) struct Picture<'a> {
    pub(super) now: u32,
    /// True only when `score() == Tickets && may_respawn(view, team)`.
    pub(super) tdm_can_respawn: bool,
    /// Raw TDM ticket gap: `ours - theirs` (negative when trailing).
    pub(super) ticket_gap: f32,
    pub(super) time_left_s: f32,
    /// Team's living bots.
    pub(super) bots: &'a [Member],
    /// Eligible targets in priority order (`HeldLine` first, then sensed clusters), each paired
    /// with a safe gather spot out of enemy sight.
    pub(super) targets: &'a [(StrikeTarget, Vec3)],
    /// Enemies known by the team's own senses (`Track::own` within `sensed_s`).
    pub(super) known_enemies: &'a [(Place, Vec3)],
    /// Recent enemy deaths (our kills) and friendly deaths (our losses): `(at, time_ms)`.
    pub(super) kills: &'a [(Vec3, u32)],
    pub(super) losses: &'a [(Vec3, u32)],
    /// Whether a friendly post-frag flush window is active near the strike target.
    pub(super) target_flushed: bool,
    /// Fair match HUD share of enemy team currently dead on respawn timers (`MatchSignals::enemies_dead`).
    pub(super) enemies_dead_share: f32,
}

impl Picture<'_> {
    fn bot(&self, place: Place) -> Option<&Member> {
        self.bots.iter().find(|b| b.place == place)
    }

    fn refresh_target(&self, target: StrikeTarget) -> Option<StrikeTarget> {
        if let Some((fresh, _)) = self.targets.iter().find(|(t, _)| t.same(target)) {
            return Some(*fresh);
        }
        self.known_enemies
            .iter()
            .find(|&&(enemy, _)| enemy == target.enemy())
            .map(|&(_, at)| target.with_at(at))
    }

    fn handoff_target(&self, dead: StrikeTarget) -> Option<StrikeTarget> {
        let origin = dead.at();
        if let Some((next, _)) = self
            .targets
            .iter()
            .filter(|(t, _)| t.at().distance_xz(origin) <= CLUSTER_HANDOFF_M)
            .min_by(|a, b| a.0.at().distance_xz(origin).total_cmp(&b.0.at().distance_xz(origin)))
        {
            return Some(*next);
        }
        self.known_enemies
            .iter()
            .filter(|&&(_, at)| at.distance_xz(origin) <= CLUSTER_HANDOFF_M)
            .min_by(|a, b| a.1.distance_xz(origin).total_cmp(&b.1.distance_xz(origin)))
            .map(|&(enemy, at)| StrikeTarget::Cluster { enemy, at })
    }
}

/// Team-level coordinated TDM strike state machine.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) enum TdmStrike {
    #[default]
    Idle,
    /// Recruited strikers assemble out of enemy sight at `gather_at`.
    Gather {
        target: StrikeTarget,
        members: Vec<Place>,
        gather_at: Vec3,
        since: u32,
    },
    /// Assembled strikers execute a split-angle push on `target` (`anchor` stays fixed
    /// for stable `TargetRef::Point` identity across commander ticks).
    Commit {
        target: StrikeTarget,
        anchor: Vec3,
        members: Vec<Place>,
        since: u32,
        short_since: Option<u32>,
    },
    /// Cooldown between strikes to prevent trickling (`since`: start, `until`: nominal end).
    Resting {
        since: u32,
        until: u32,
    },
}

/// A member bot's active role in a [`TdmStrike`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Role {
    /// Move to `gather_at` out of enemy sight and stage before committing.
    Gather {
        target: StrikeTarget,
        gather_at: Vec3,
        slot_index: usize,
    },
    /// Execute a split-angle attack on `target`.
    Commit {
        target: StrikeTarget,
        anchor: Vec3,
        slot_index: usize,
        total: usize,
    },
}

impl Role {
    /// The `(PlayKind, TargetRef)` pair assigned to this strike role.
    pub(super) fn play(self) -> (PlayKind, TargetRef) {
        match self {
            Self::Gather { gather_at, .. } => (PlayKind::Trade, TargetRef::Point(gather_at)),
            Self::Commit { target, anchor, slot_index, .. } => {
                if slot_index == 0 {
                    (PlayKind::Trade, TargetRef::Point(anchor))
                } else {
                    (PlayKind::Flank, TargetRef::Place(target.enemy()))
                }
            }
        }
    }
}

/// Why an active TDM strike ended or aborted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AbortReason {
    CannotRespawn,
    NotEnoughMembers,
    GatherTimedOut,
    LowConfidence,
    TargetGone,
    CommitTimedOut,
}

/// Transition emitted by [`TdmStrike::next`] for structured `log::debug!` tracing.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Event {
    Started {
        target: StrikeTarget,
        members: Vec<Place>,
        gather_at: Vec3,
    },
    Committed {
        target: StrikeTarget,
        members: Vec<Place>,
        ready: usize,
        confidence: f32,
    },
    Ended {
        reason: AbortReason,
    },
}

/// Whether the team's TDM ticket deficit qualifies for launching a strike.
pub(super) fn trailing_for_strike(ticket_gap: f32, time_left_s: f32, rule: &TdmStrikeTuning) -> bool {
    ticket_gap <= -rule.behind_tickets
        || (ticket_gap <= -rule.late_tickets && time_left_s < rule.late_left_s)
}

/// Local strength ratio `(ours + faded_kills) / max(theirs + faded_losses, 1.0)` around
/// `target_at` for the living strike `members`.
fn local_confidence(pic: &Picture, members: &[Place], target_at: Vec3) -> f32 {
    let group: Vec<Vec3> = members
        .iter()
        .filter_map(|&place| pic.bot(place).map(|b| b.at))
        .collect();
    if group.is_empty() {
        return 0.0;
    }
    let ours = pic
        .bots
        .iter()
        .filter(|b| {
            members.contains(&b.place)
                || b.at.distance_xz(target_at) <= LOCAL_MATE_M
                || group.iter().any(|&g| g.distance_xz(b.at) <= LOCAL_MATE_M)
        })
        .count() as f32;
    let there = |at: Vec3| {
        at.distance_xz(target_at) <= LOCAL_ENEMY_M
            || group.iter().any(|&g| to_segment(at, g, target_at) <= LOCAL_ENEMY_M)
    };
    let theirs = pic.known_enemies.iter().filter(|&&(_, at)| there(at)).count() as f32;
    let faded = |events: &[(Vec3, u32)]| -> f32 {
        events
            .iter()
            .filter(|&&(at, time)| time <= pic.now && there(at))
            .map(|&(_, time)| (-((pic.now - time) as f32 / 1000.0) / FADE_S).exp())
            .sum()
    };
    (ours + faded(pic.kills)) / (theirs + faded(pic.losses)).max(1.0)
}

/// Bearing offset in degrees for strike slot `slot_index` out of `total`, keeping each
/// striker separated by at least `min_deg` (clamped to `>= 30°` when `min_deg >= 30`).
pub(super) fn split_bearing_offset_deg(slot_index: usize, _total: usize, min_deg: f32) -> f32 {
    if slot_index == 0 {
        return 0.0;
    }
    let step = min_deg.max(45.0);
    let ring = slot_index.div_ceil(2) as f32;
    let sign = if slot_index % 2 == 1 { 1.0 } else { -1.0 };
    (sign * step * ring).clamp(-150.0, 150.0)
}

impl TdmStrike {
    /// Active role of `place` in this strike, if any.
    pub(super) fn role(&self, place: Place) -> Option<Role> {
        match self {
            Self::Gather { target, members, gather_at, .. } => {
                let slot_index = members.iter().position(|&p| p == place)?;
                Some(Role::Gather { target: *target, gather_at: *gather_at, slot_index })
            }
            Self::Commit { target, anchor, members, .. } => {
                let slot_index = members.iter().position(|&p| p == place)?;
                Some(Role::Commit { target: *target, anchor: *anchor, slot_index, total: members.len() })
            }
            Self::Idle | Self::Resting { .. } => None,
        }
    }

    /// Whether `place` is currently executing `TdmStrike::Commit`.
    pub(super) fn is_committed(&self, place: Place) -> bool {
        matches!(self, Self::Commit { members, .. } if members.contains(&place))
    }

    /// Target position while active (`Gather` or `Commit`).
    pub(super) fn target(&self) -> Option<StrikeTarget> {
        match self {
            Self::Gather { target, .. } | Self::Commit { target, .. } => Some(*target),
            Self::Idle | Self::Resting { .. } => None,
        }
    }

    /// Advance the state machine by one commander tick.
    pub(super) fn next(self, pic: &Picture, rule: &TdmStrikeTuning) -> (Self, Option<Event>) {
        let rest_ms = (rule.rest_s.max(0.0) * 1000.0) as u32;
        let gather_ms = (rule.gather_s.max(0.0) * 1000.0) as u32;
        let commit_ms = (rule.commit_s.max(0.0) * 1000.0) as u32;
        let min_group = usize::from(rule.min_group);
        let max_group = usize::from(rule.max_group).max(min_group);
        let rest = |reason: AbortReason| {
            (Self::Resting { since: pic.now, until: pic.now.saturating_add(rest_ms) }, Some(Event::Ended { reason }))
        };

        match self {
            Self::Resting { since, until } => {
                let nominal_ms = until.saturating_sub(since);
                let effective_ms = if pic.enemies_dead_share >= super::tuning::PushRule::WIPE_DEAD_SHARE {
                    ((nominal_ms as f32) * super::tuning::PushRule::WIPE_REST_FACTOR) as u32
                } else {
                    nominal_ms
                };
                if pic.now >= since.saturating_add(effective_ms) {
                    (Self::Idle, None)
                } else {
                    (Self::Resting { since, until }, None)
                }
            }
            Self::Idle => {
                if !pic.tdm_can_respawn || !trailing_for_strike(pic.ticket_gap, pic.time_left_s, rule) {
                    return (Self::Idle, None);
                }
                let Some(&(target, gather_at)) = pic.targets.first() else {
                    return (Self::Idle, None);
                };
                let mut eligible: Vec<&Member> = pic
                    .bots
                    .iter()
                    .filter(|b| b.free && b.health >= rule.min_health)
                    .collect();
                eligible.sort_by(|a, b| {
                    let recruit_d = |m: &Member| {
                        let raw = m.at.distance_xz(target.at());
                        let bias = if m.role == Some(BotRole::Rusher) || (m.role == Some(BotRole::Support) && m.has_frag) {
                            -3.5
                        } else {
                            0.0
                        };
                        (raw + bias).max(0.0)
                    };
                    recruit_d(a)
                        .total_cmp(&recruit_d(b))
                        .then(a.place.cmp(&b.place))
                });
                eligible.truncate(max_group);
                if eligible.len() < min_group {
                    return (Self::Idle, None);
                }
                let entry_idx = (0..eligible.len())
                    .min_by(|&a, &b| {
                        let entry_d = |m: &Member| {
                            let raw = m.at.distance_xz(target.at());
                            let bias = match (m.role, m.has_frag) {
                                (Some(BotRole::Rusher), _) => -5.0,
                                (Some(BotRole::Support), true) => 3.0,
                                _ => 0.0,
                            };
                            (raw + bias).max(0.0)
                        };
                        entry_d(eligible[a])
                            .total_cmp(&entry_d(eligible[b]))
                            .then(eligible[a].place.cmp(&eligible[b].place))
                    })
                    .unwrap_or(0);
                let entry = eligible.remove(entry_idx);
                eligible.sort_by(|a, b| {
                    let flank_d = |m: &Member| {
                        let raw = m.at.distance_xz(target.at());
                        let bias = if matches!(m.role, Some(BotRole::Flanker)) || (m.role == Some(BotRole::Support) && m.has_frag) {
                            -3.5
                        } else {
                            0.0
                        };
                        (raw + bias).max(0.0)
                    };
                    flank_d(a)
                        .total_cmp(&flank_d(b))
                        .then(a.place.cmp(&b.place))
                });
                let mut members = Vec::with_capacity(eligible.len() + 1);
                members.push(entry.place);
                members.extend(eligible.into_iter().map(|b| b.place));
                let conf = local_confidence(pic, &members, target.at());
                if conf < rule.drop_confidence {
                    return (Self::Idle, None);
                }
                let event = Event::Started { target, members: members.clone(), gather_at };
                (Self::Gather { target, members, gather_at, since: pic.now }, Some(event))
            }
            Self::Gather { target, mut members, gather_at, since } => {
                if !pic.tdm_can_respawn {
                    return rest(AbortReason::CannotRespawn);
                }
                members.retain(|&place| pic.bot(place).is_some());
                if members.len() < min_group {
                    return rest(AbortReason::NotEnoughMembers);
                }
                let Some(target) = pic.refresh_target(target) else {
                    return rest(AbortReason::TargetGone);
                };
                let conf = local_confidence(pic, &members, target.at());
                if conf < rule.drop_confidence {
                    return rest(AbortReason::LowConfidence);
                }
                let ready = members
                    .iter()
                    .filter_map(|&place| pic.bot(place))
                    .filter(|b| b.at.distance_xz(gather_at) <= rule.gather_m && !b.in_enemy_sight)
                    .count();
                let flushed_go = pic.target_flushed && ready >= 1 && conf >= rule.drop_confidence;
                if (ready >= min_group && conf >= rule.start_confidence) || flushed_go {
                    let event = Event::Committed {
                        target,
                        members: members.clone(),
                        ready,
                        confidence: conf,
                    };
                    return (
                        Self::Commit { target, anchor: target.at(), members, since: pic.now, short_since: None },
                        Some(event),
                    );
                }
                if pic.now.saturating_sub(since) >= gather_ms {
                    return rest(AbortReason::GatherTimedOut);
                }
                (Self::Gather { target, members, gather_at, since }, None)
            }
            Self::Commit { target, anchor, mut members, since, short_since } => {
                if !pic.tdm_can_respawn {
                    return rest(AbortReason::CannotRespawn);
                }
                members.retain(|&place| pic.bot(place).is_some());
                if members.is_empty() {
                    return rest(AbortReason::NotEnoughMembers);
                }
                let Some(target) = pic.refresh_target(target).or_else(|| pic.handoff_target(target)) else {
                    return rest(AbortReason::TargetGone);
                };
                let conf = local_confidence(pic, &members, target.at());
                let short_since = if conf < rule.drop_confidence {
                    let s = short_since.unwrap_or(pic.now);
                    if pic.now >= s.saturating_add(COMMIT_SHORT_MS) {
                        return rest(AbortReason::LowConfidence);
                    }
                    Some(s)
                } else {
                    None
                };
                if pic.now.saturating_sub(since) >= commit_ms {
                    return rest(AbortReason::CommitTimedOut);
                }
                (Self::Commit { target, anchor, members, since, short_since }, None)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bot(place: Place, x: f32, z: f32) -> Member {
        Member {
            place,
            at: Vec3::new(x, 0.0, z),
            health: 1.0,
            free: true,
            in_enemy_sight: false,
            role: None,
            has_frag: false,
        }
    }

    fn held_target() -> StrikeTarget {
        StrikeTarget::HeldLine { id: 1, shooter: 10, at: Vec3::new(50.0, 0.0, 50.0) }
    }

    fn gather_spot() -> Vec3 {
        Vec3::new(30.0, 0.0, 50.0)
    }

    fn pic<'a>(
        now: u32,
        tdm_can_respawn: bool,
        ticket_gap: f32,
        time_left_s: f32,
        bots: &'a [Member],
        targets: &'a [(StrikeTarget, Vec3)],
        known_enemies: &'a [(Place, Vec3)],
    ) -> Picture<'a> {
        Picture {
            now,
            tdm_can_respawn,
            ticket_gap,
            time_left_s,
            bots,
            targets,
            known_enemies,
            kills: &[],
            losses: &[],
            target_flushed: false,
            enemies_dead_share: 0.0,
        }
    }

    #[test]
    fn does_not_fire_when_cannot_respawn_or_ahead_or_small_early_deficit() {
        let rule = TdmStrikeTuning::default();
        let bots = [bot(0, 20.0, 50.0), bot(1, 22.0, 50.0)];
        let targets = [(held_target(), gather_spot())];
        let enemies = [(10, Vec3::new(50.0, 0.0, 50.0))];

        // Cannot respawn: never fires even when far behind.
        let p = pic(10_000, false, -5.0, 120.0, &bots, &targets, &enemies);
        let (state, event) = TdmStrike::Idle.next(&p, &rule);
        assert_eq!(state, TdmStrike::Idle);
        assert!(event.is_none());

        // Ahead or level: never fires.
        for gap in [3.0, 0.0, -1.0] {
            let p = pic(10_000, true, gap, 100.0, &bots, &targets, &enemies);
            let (state, event) = TdmStrike::Idle.next(&p, &rule);
            assert_eq!(state, TdmStrike::Idle, "gap {gap} must not fire");
            assert!(event.is_none());
        }

        // -2 tickets early (>= 180 s left): does not fire yet.
        let p = pic(10_000, true, -2.0, 300.0, &bots, &targets, &enemies);
        let (state, _) = TdmStrike::Idle.next(&p, &rule);
        assert_eq!(state, TdmStrike::Idle);

        // -2 tickets late (< 180 s left): fires into Gather!
        let p = pic(10_000, true, -2.0, 170.0, &bots, &targets, &enemies);
        let (state, event) = TdmStrike::Idle.next(&p, &rule);
        assert!(matches!(state, TdmStrike::Gather { .. }));
        assert!(matches!(event, Some(Event::Started { .. })));
    }

    #[test]
    fn requires_gather_within_14m_out_of_sight_before_commit() {
        let rule = TdmStrikeTuning::default();
        let targets = [(held_target(), gather_spot())];
        let enemies = [(10, Vec3::new(50.0, 0.0, 50.0))];

        // Recruit two bots far from gather_at (30, 50): bot 0 at x=0 (30 m away), bot 1 at x=5 (25 m away).
        let far_bots = [bot(0, 0.0, 50.0), bot(1, 5.0, 50.0)];
        let p = pic(10_000, true, -3.0, 400.0, &far_bots, &targets, &enemies);
        let (state, event) = TdmStrike::Idle.next(&p, &rule);
        assert!(matches!(state, TdmStrike::Gather { .. }));
        assert!(matches!(event, Some(Event::Started { .. })));

        // Only one bot arrived within 14 m: stays in Gather.
        let one_ready = [bot(0, 28.0, 50.0), bot(1, 10.0, 50.0)];
        let p = pic(12_000, true, -3.0, 398.0, &one_ready, &targets, &enemies);
        let (state, event) = state.next(&p, &rule);
        assert!(matches!(state, TdmStrike::Gather { .. }), "only 1 within 14 m must stay in Gather");
        assert!(event.is_none());

        // Both within 14 m, but one is in enemy sight: stays in Gather.
        let seen_bots = [
            Member { in_enemy_sight: true, ..bot(0, 28.0, 50.0) },
            bot(1, 26.0, 50.0),
        ];
        let p = pic(13_000, true, -3.0, 397.0, &seen_bots, &targets, &enemies);
        let (state, event) = state.next(&p, &rule);
        assert!(matches!(state, TdmStrike::Gather { .. }), "striker in enemy sight must not commit yet");
        assert!(event.is_none());

        // Both within 14 m and out of sight with confidence >= 1.0: transitions to Commit!
        let ready_bots = [bot(0, 28.0, 50.0), bot(1, 26.0, 52.0)];
        let p = pic(14_000, true, -3.0, 396.0, &ready_bots, &targets, &enemies);
        let (state, event) = state.next(&p, &rule);
        assert!(matches!(state, TdmStrike::Commit { .. }));
        assert!(matches!(event, Some(Event::Committed { ready: 2, .. })));
    }

    #[test]
    fn aborts_on_low_local_confidence_and_never_commits_2_into_3() {
        let rule = TdmStrikeTuning::default();
        let targets = [(held_target(), gather_spot())];
        let bots = [bot(0, 28.0, 50.0), bot(1, 27.0, 52.0)];

        // Start against 1 enemy -> enters Gather.
        let one_enemy = [(10, Vec3::new(50.0, 0.0, 50.0))];
        let p = pic(10_000, true, -3.0, 300.0, &bots, &targets, &one_enemy);
        let (state, _) = TdmStrike::Idle.next(&p, &rule);
        assert!(matches!(state, TdmStrike::Gather { .. }));

        // 2 vs 5 enemies (confidence 0.40 < 0.45 drop_confidence): aborts to Resting!
        let five_enemies = [
            (10, Vec3::new(50.0, 0.0, 50.0)),
            (11, Vec3::new(52.0, 0.0, 48.0)),
            (12, Vec3::new(48.0, 0.0, 52.0)),
            (13, Vec3::new(51.0, 0.0, 53.0)),
            (14, Vec3::new(49.0, 0.0, 47.0)),
        ];
        let p = pic(11_000, true, -3.0, 299.0, &bots, &targets, &five_enemies);
        let (state, event) = state.next(&p, &rule);
        assert_eq!(state, TdmStrike::Resting { since: 11_000, until: 23_000 });
        assert_eq!(event, Some(Event::Ended { reason: AbortReason::LowConfidence }));

        // 2 strikers vs 4 enemies (confidence 0.50: >= 0.45 drop, < 0.75 start): holds in Gather!
        let two_bots = [bot(0, 28.0, 50.0), bot(1, 27.0, 52.0)];
        let four_enemies = &five_enemies[..4];
        let p = pic(30_000, true, -3.0, 280.0, &two_bots, &targets, four_enemies);
        let (state, _) = TdmStrike::Idle.next(&p, &rule);
        assert!(matches!(state, TdmStrike::Gather { .. }));
        let p = pic(31_000, true, -3.0, 279.0, &two_bots, &targets, four_enemies);
        let (state, event) = state.next(&p, &rule);
        assert!(matches!(state, TdmStrike::Gather { .. }), "confidence 0.50 < 0.75 must not commit");
        assert!(event.is_none());

        // 3 strikers vs 4 enemies (confidence 0.75 >= 0.75 start_confidence): commits!
        let three_bots = [bot(0, 28.0, 50.0), bot(1, 27.0, 52.0), bot(2, 29.0, 48.0)];
        let p = pic(40_000, true, -3.0, 270.0, &three_bots, &targets, four_enemies);
        let (state, _) = TdmStrike::Idle.next(&p, &rule);
        assert!(matches!(state, TdmStrike::Gather { .. }));
        let p = pic(41_000, true, -3.0, 269.0, &three_bots, &targets, four_enemies);
        let (state, event) = state.next(&p, &rule);
        assert!(matches!(state, TdmStrike::Commit { .. }), "confidence 0.75 >= 0.75 should launch 3v4 commit: {state:?}");
        assert!(matches!(event, Some(Event::Committed { ready: 3, .. })));
    }

    #[test]
    fn enforces_resting_cooldown_and_commit_timeout() {
        let rule = TdmStrikeTuning::default();
        let targets = [(held_target(), gather_spot())];
        let bots = [bot(0, 28.0, 50.0), bot(1, 27.0, 52.0)];
        let enemies = [(10, Vec3::new(50.0, 0.0, 50.0))];

        let p = pic(10_000, true, -3.0, 300.0, &bots, &targets, &enemies);
        let (state, _) = TdmStrike::Idle.next(&p, &rule);
        let p = pic(11_000, true, -3.0, 299.0, &bots, &targets, &enemies);
        let (state, _) = state.next(&p, &rule);
        assert!(matches!(state, TdmStrike::Commit { since: 11_000, .. }));

        // At +15 s commit expires -> Resting for 12 s (until 38_000).
        let p = pic(26_000, true, -3.0, 284.0, &bots, &targets, &enemies);
        let (state, event) = state.next(&p, &rule);
        assert_eq!(state, TdmStrike::Resting { since: 26_000, until: 38_000 });
        assert_eq!(event, Some(Event::Ended { reason: AbortReason::CommitTimedOut }));

        // Before 38_000: stays Resting even though trailing and bots are ready.
        let p = pic(37_500, true, -4.0, 272.0, &bots, &targets, &enemies);
        let (state, event) = state.next(&p, &rule);
        assert_eq!(state, TdmStrike::Resting { since: 26_000, until: 38_000 });
        assert!(event.is_none());

        // At 38_000: transitions back to Idle, then next tick can recruit again.
        let p = pic(38_000, true, -4.0, 272.0, &bots, &targets, &enemies);
        let (state, event) = state.next(&p, &rule);
        assert_eq!(state, TdmStrike::Idle);
        assert!(event.is_none());
    }

    #[test]
    fn split_bearing_offsets_maintain_at_least_30_deg_separation() {
        let a = split_bearing_offset_deg(0, 3, 30.0);
        let b = split_bearing_offset_deg(1, 3, 30.0);
        let c = split_bearing_offset_deg(2, 3, 30.0);
        assert!((a - b).abs() >= 30.0);
        assert!((a - c).abs() >= 30.0);
        assert!((b - c).abs() >= 30.0);
    }

    #[test]
    fn handles_4v5_launch_commit_short_grace_cluster_handoff_and_role_priority() {
        let rule = TdmStrikeTuning::default();
        assert_eq!(rule.max_group, 4);
        assert!((rule.start_confidence - 0.75).abs() < 1e-4);
        assert!((rule.drop_confidence - 0.45).abs() < 1e-4);

        let targets = [(held_target(), gather_spot())];
        let four_bots = [
            Member { role: Some(BotRole::Support), has_frag: true, ..bot(0, 29.0, 50.0) },
            Member { role: Some(BotRole::Flanker), ..bot(1, 27.0, 50.0) },
            Member { role: Some(BotRole::Rusher), ..bot(2, 26.0, 50.0) },
            Member { role: Some(BotRole::Camper), ..bot(3, 25.0, 50.0) },
        ];
        let five_enemies = [
            (10, Vec3::new(50.0, 0.0, 50.0)),
            (11, Vec3::new(52.0, 0.0, 48.0)),
            (12, Vec3::new(48.0, 0.0, 52.0)),
            (13, Vec3::new(51.0, 0.0, 53.0)),
            (14, Vec3::new(49.0, 0.0, 47.0)),
        ];

        // 1. 4v5 (confidence 0.80 >= 0.75) launches into Commit, preferring Rusher as entry (members[0]).
        let p = pic(10_000, true, -3.0, 300.0, &four_bots, &targets, &five_enemies);
        let (st, _) = TdmStrike::Idle.next(&p, &rule);
        let TdmStrike::Gather { members, .. } = &st else { panic!("{st:?}") };
        assert_eq!(members.len(), 4);
        assert_eq!(members[0], 2, "Rusher preferred as Commit entry: {members:?}");
        let p = pic(11_000, true, -3.0, 299.0, &four_bots, &targets, &five_enemies);
        let (st, ev) = st.next(&p, &rule);
        let TdmStrike::Commit { anchor, .. } = st else { panic!("{st:?}") };
        assert!(matches!(ev, Some(Event::Committed { ready: 4, .. })));

        // 2. Cluster handoff within 18.0 m keeps Commit alive & preserves fixed anchor when primary enemy 10 dies.
        let cluster_target = StrikeTarget::Cluster { enemy: 10, at: Vec3::new(50.0, 0.0, 50.0) };
        let mut st_cluster = TdmStrike::Commit {
            target: cluster_target,
            anchor,
            members: vec![2, 0, 1, 3],
            since: 11_000,
            short_since: None,
        };
        let near_backup = [(11, Vec3::new(62.0, 0.0, 50.0))]; // 12 m <= 18 m handoff
        let p_handoff = pic(12_000, true, -3.0, 298.0, &four_bots, &[], &near_backup);
        (st_cluster, _) = st_cluster.next(&p_handoff, &rule);
        assert!(matches!(
            st_cluster,
            TdmStrike::Commit { target: StrikeTarget::Cluster { enemy: 11, .. }, anchor: a, .. } if a == anchor
        ), "cluster handoff should switch enemy while preserving fixed anchor: {st_cluster:?}");

        // 3. Commit confidence drop (< 0.45) uses 3_000 ms grace: holds briefly, resets if strength returns, else aborts.
        let one_alive = [four_bots[0]];
        let p_dip = pic(13_000, true, -3.0, 297.0, &one_alive, &[], &five_enemies[..3]); // 1/3 = 0.33 < 0.45
        let (st_short, ev_dip) = st_cluster.next(&p_dip, &rule);
        assert!(ev_dip.is_none() && matches!(st_short, TdmStrike::Commit { short_since: Some(13_000), .. }));
        // Aborts after >= 3_000 ms short grace.
        let p_abort = pic(16_000, true, -3.0, 294.0, &one_alive, &[], &five_enemies[..3]);
        let (st_rest, ev_abort) = st_short.next(&p_abort, &rule);
        assert_eq!(ev_abort, Some(Event::Ended { reason: AbortReason::LowConfidence }));
        assert!(matches!(st_rest, TdmStrike::Resting { .. }));
    }

    #[test]
    fn target_flushed_commits_gather_early_within_drop_confidence() {
        let rule = TdmStrikeTuning::default();
        let targets = [(held_target(), gather_spot())];
        // 2 striker members vs 4 defenders (confidence 0.50 >= 0.45 drop, < 0.75 start) and only 1 gathered.
        let one_ready = [bot(0, 28.0, 50.0), bot(1, 5.0, 5.0)];
        let four_enemies = [
            (10, Vec3::new(50.0, 0.0, 50.0)),
            (11, Vec3::new(52.0, 0.0, 48.0)),
            (12, Vec3::new(48.0, 0.0, 52.0)),
            (13, Vec3::new(51.0, 0.0, 53.0)),
        ];
        let gather = TdmStrike::Gather {
            target: held_target(),
            members: vec![0, 1],
            gather_at: gather_spot(),
            since: 10_000,
        };
        let (stay, _) = gather.clone().next(&pic(11_000, true, -3.0, 280.0, &one_ready, &targets, &four_enemies), &rule);
        assert!(matches!(stay, TdmStrike::Gather { .. }), "unflushed stays in Gather: {stay:?}");

        let flushed_pic = Picture {
            target_flushed: true,
            ..pic(11_000, true, -3.0, 280.0, &one_ready, &targets, &four_enemies)
        };
        let (commit, ev) = gather.next(&flushed_pic, &rule);
        assert!(matches!(commit, TdmStrike::Commit { .. }), "flushed target commits early with 1 ready: {commit:?}");
        assert!(matches!(ev, Some(Event::Committed { ready: 1, .. })));
    }

    #[test]
    fn enemy_wipe_window_halves_tdm_strike_resting_cooldown() {
        let rule = TdmStrikeTuning::default(); // rest_s = 12.0
        let targets = [(held_target(), gather_spot())];
        let bots = [bot(0, 28.0, 50.0), bot(1, 27.0, 52.0)];
        let enemies = [(10, Vec3::new(50.0, 0.0, 50.0))];
        let resting = TdmStrike::Resting { since: 10_000, until: 22_000 };

        // Below 0.35 dead share at +6 s: stays Resting.
        let calm = Picture {
            enemies_dead_share: 0.34,
            ..pic(16_000, true, -3.0, 280.0, &bots, &targets, &enemies)
        };
        assert_eq!(resting.clone().next(&calm, &rule).0, resting);

        // At 0.50 dead share at +5.999 s: still Resting (doesn't bypass half cooldown).
        let wipe_early = Picture {
            enemies_dead_share: 0.50,
            ..pic(15_999, true, -3.0, 280.0, &bots, &targets, &enemies)
        };
        assert_eq!(resting.clone().next(&wipe_early, &rule).0, resting);

        // At 0.35 dead share at +6.0 s: wakes into Idle immediately!
        let wipe_ready = Picture {
            enemies_dead_share: 0.35,
            ..pic(16_000, true, -3.0, 280.0, &bots, &targets, &enemies)
        };
        let (woken, ev) = resting.next(&wipe_ready, &rule);
        assert_eq!(woken, TdmStrike::Idle);
        assert!(ev.is_none());
    }
}
