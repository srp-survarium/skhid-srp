//! A team's commander (`player_bots_research.md` B1, B2; Killzone's
//! squads): every ~0.5 s it hands each bot of the team a play.
//!
//! - Each bot's candidates are sorted by rank band, then score. An
//!   objective the curves all but rule out (under [`Bands::floor`]) is no
//!   objective: it competes in the roam band by its score ([`Bands`]). So
//!   the bands still put a real objective first, whatever its score
//!   against a fight or a roam.
//! - **One bot does the job:** a second bot on a container a teammate
//!   already has (a second raider, a second guard of the lead) needs
//!   [`Bands::second`] to keep the objective band.
//! - **Behind on points** (the HUD's score), an attack on the enemy's
//!   container ([`attack`]) has [`Bands::behind_floor`] and
//!   [`Bands::behind_second`] instead: it keeps the objective band, and a
//!   second attacker may join it (F0 of the owner's matches 0x652d4e6e,
//!   0x1a0961e2, 0x7298fb57).
//! - **Commitment:** a bot keeps its play unless a candidate of a higher
//!   band comes, or one of the same band beats it by [`MARGIN`] (research
//!   B9: no flapping between near-equal plays).
//! - **Slots:** a candidate with a slot (an ambush on a battery, a battery
//!   to fetch, a guard post) goes to one bot only; bots are served in the
//!   order of their best score, so the best-placed bot gets the slot.
//!   A slot already held stays with its holder while its play is still a
//!   candidate, unless another bot's candidate for it beats the holder's
//!   by [`MARGIN`] (else two bots near one battery swap it every tick,
//!   neither going for it; seen in the soaks).
//! - The commander says why: each assignment carries the winner's score and
//!   the runners-up for the trace.

use super::plays::{Candidate, PlayKind, Rank, SlotKey, TargetRef};
use super::view::Place;

/// A candidate of the same band must beat the running play by this.
pub const MARGIN: f32 = 0.12;

/// How the commander reads a candidate's band (F2 of the owner's matches
/// of 2026-10-16, `player_bots_behaviour.md` §3 "The commander's bands").
/// In those two matches 192 of 226 raids were taken at a score under 0.05,
/// over a roam at 1.00, and gave no steal; half were replaced within
/// 10 s; the two raids that scored were taken at 0.21 and 0.24.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bands {
    /// An objective candidate scoring under this competes in
    /// [`Bands::demote_to`] by its score.
    pub floor: f32,
    /// The band an objective under the floor competes in: roam (in the
    /// fight band a raid at 0.02 still beat every roam; bench, 600 s).
    pub demote_to: Rank,
    /// The bot's running play keeps its band down to this share of the
    /// bars (no flapping across the floor).
    pub keep: f32,
    /// A second bot on the same container (a raid's or a guard's second
    /// slot, a sneak or a late denial a teammate already has) needs this
    /// score to keep the objective band.
    pub second: f32,
    /// While the team is behind on points, an attack on the enemy's
    /// container ([`attack`]) is held to this floor instead of
    /// [`Bands::floor`]: their scores are products of many parts
    /// (enemies dead, near the target, the way, aggression), so most sit
    /// under 0.10. With the floor the team behind took none of those in
    /// three real 7v7 matches (Hold, Group and Roam instead, 2-5 points
    /// down, every battery home); before it, 25-43 % of them, and it came
    /// back from -3 to 0 in one.
    pub behind_floor: f32,
    /// ... and a second attacker on the same container to this bar
    /// instead of [`Bands::second`] (attacks in pairs, not one by one: a
    /// late denial alone died 2.0-2.7 times a minute).
    pub behind_second: f32,
}

impl Default for Bands {
    fn default() -> Self {
        Self {
            floor: 0.10,
            demote_to: Rank::Roam,
            keep: 0.5,
            second: 0.20,
            behind_floor: 0.0,
            behind_second: 0.0,
        }
    }
}

/// An attack on the enemy's container: what a team behind on points
/// needs to win points back (the batteries home are taken only so).
pub fn attack(kind: PlayKind) -> bool {
    matches!(
        kind,
        PlayKind::Raid | PlayKind::Sneak | PlayKind::LateDenial
    )
}

impl Bands {
    /// The bands the commander uses: the defaults; in the bench (tests
    /// only) changed by `SRP_BENCH_BANDS=name=value,...` (`floor`, `keep`,
    /// `second`, `behind_floor`, `behind_second`).
    pub fn used() -> Self {
        #[cfg(test)]
        {
            static BANDS: std::sync::OnceLock<Bands> = std::sync::OnceLock::new();
            *BANDS.get_or_init(|| {
                let mut bands = Self::default();
                let given = std::env::var("SRP_BENCH_BANDS").unwrap_or_default();
                for pair in given.split(',').filter(|p| !p.is_empty()) {
                    let (name, value) = pair.split_once('=').expect("SRP_BENCH_BANDS: name=value");
                    let value: f32 = value.parse().expect("SRP_BENCH_BANDS: a number");
                    match name {
                        "floor" => bands.floor = value,
                        "keep" => bands.keep = value,
                        "second" => bands.second = value,
                        "behind_floor" => bands.behind_floor = value,
                        "behind_second" => bands.behind_second = value,
                        _ => panic!("SRP_BENCH_BANDS: no band {name}"),
                    }
                }
                bands
            })
        }
        #[cfg(not(test))]
        Self::default()
    }

    /// The band `c` competes in: its rank, or [`Bands::demote_to`] for an
    /// objective under the floor, or under [`Bands::second`] when a
    /// teammate already has its container (`second`); an attack of a
    /// team `behind` on points has [`Bands::behind_floor`] and
    /// [`Bands::behind_second`] instead. The bot's own running play
    /// (`running`) is held to [`Bands::keep`] of the bar.
    pub fn band(&self, c: &Candidate, running: bool, second: bool, behind: bool) -> Rank {
        if c.rank != Rank::Objective {
            return c.rank;
        }
        let (floor, second_bar) = if behind && attack(c.kind) {
            (self.behind_floor, self.behind_second)
        } else {
            (self.floor, self.second)
        };
        let bar = if second { floor.max(second_bar) } else { floor };
        let bar = if running { bar * self.keep } else { bar };
        if c.score.get() < bar {
            self.demote_to.min(c.rank)
        } else {
            c.rank
        }
    }

    /// The order of a bot's candidates: band, then score; the best first.
    pub fn better(&self, a: &Candidate, b: &Candidate, behind: bool) -> std::cmp::Ordering {
        self.band(b, false, false, behind)
            .cmp(&self.band(a, false, false, behind))
            .then(b.score.get().total_cmp(&a.score.get()))
    }
}

/// A bot's play from the commander.
#[derive(Clone, Debug, PartialEq)]
pub struct Assignment {
    pub kind: PlayKind,
    pub target: TargetRef,
    pub slot: Option<SlotKey>,
    pub score: f32,
    /// Since when (match ms).
    pub since: u32,
    pub reason: &'static str,
}

/// One bot's input to the commander.
pub struct Asking<'a> {
    pub place: Place,
    pub candidates: Vec<Candidate>,
    pub current: Option<&'a Assignment>,
}

/// A command and the candidates considered for it, in the order shown in
/// the trace. The commander's stable ranking preserves ties in play order.
#[derive(Debug)]
pub struct Decision {
    pub place: Place,
    pub assignment: Assignment,
    pub changed: bool,
    pub ranked: Vec<Candidate>,
}

/// The assignments for one commander tick, the score level. A bot with
/// no candidate at all gets none.
pub fn assign(asking: Vec<Asking>, now: u32) -> Vec<Decision> {
    assign_at(asking, now, 0.0)
}

/// [`assign`] for a team at score gap `gap` (the HUD's points, ours less
/// theirs).
pub fn assign_at(asking: Vec<Asking>, now: u32, gap: f32) -> Vec<Decision> {
    assign_with(asking, now, &Bands::used(), gap)
}

/// Whether a teammate's play already goes to this container (one bot
/// there does the job; a second needs [`Bands::second`]).
fn on_container(c: &Candidate, given: &[(PlayKind, TargetRef)]) -> bool {
    matches!(c.target, TargetRef::Container(_)) && given.contains(&(c.kind, c.target))
}

/// [`assign`] with the bands given.
pub fn assign_with(
    mut asking: Vec<Asking>,
    now: u32,
    bands: &Bands,
    gap: f32,
) -> Vec<Decision> {
    let behind = gap < 0.0;
    for bot in &mut asking {
        bot.candidates.sort_by(|a, b| bands.better(a, b, behind));
    }
    // The best-placed bots first.
    asking.sort_by(|a, b| {
        let best = |x: &Asking| {
            x.candidates.first().map_or((Rank::Roam, 0.0), |c| {
                (bands.band(c, false, false, behind), c.score.get())
            })
        };
        let (ra, sa) = best(a);
        let (rb, sb) = best(b);
        rb.cmp(&ra).then(sb.total_cmp(&sa))
    });
    // Slots held by running plays still asked for: (slot, holder, score).
    let held: Vec<(SlotKey, Place, f32)> = asking
        .iter()
        .filter_map(|bot| {
            let current = bot.current?;
            let slot = current.slot?;
            bot.candidates
                .iter()
                .find(|c| {
                    c.slot == Some(slot) && c.kind == current.kind && c.target == current.target
                })
                .map(|c| (slot, bot.place, c.score.get()))
        })
        .collect();
    let mut taken: Vec<SlotKey> = Vec::new();
    // The plays given this tick, by kind and target.
    let mut given: Vec<(PlayKind, TargetRef)> = Vec::new();
    let mut out = Vec::new();
    for bot in asking {
        let free = |c: &&Candidate| {
            c.slot.is_none_or(|slot| {
                !taken.contains(&slot)
                    && held.iter().all(|&(s, holder, score)| {
                        s != slot || holder == bot.place || c.score.get() >= score + MARGIN
                    })
            })
        };
        let is_running = |c: &Candidate| {
            bot.current
                .is_some_and(|current| c.kind == current.kind && c.target == current.target)
        };
        let band = |c: &Candidate| bands.band(c, is_running(c), on_container(c, &given), behind);
        // The best free candidate, its band read with the plays given so
        // far (the order above is the bands alone).
        let Some(best) = bot
            .candidates
            .iter()
            .filter(free)
            .filter(|c| !is_running(c))
            .fold(None, |best: Option<&Candidate>, c| match best {
                Some(b) if (band(b), b.score.get()) >= (band(c), c.score.get()) => Some(b),
                _ => Some(c),
            })
            .or_else(|| bot.candidates.iter().find(free))
        else {
            continue;
        };
        // The running play, if it is still a candidate and its slot free.
        let running = bot.current.and_then(|current| {
            bot.candidates
                .iter()
                .filter(free)
                .find(|c| c.kind == current.kind && c.target == current.target)
                .map(|c| (current, c))
        });
        let (choice, changed, reason) = match running {
            Some((current, c))
                if band(c) > band(best)
                    || (band(c) == band(best) && best.score.get() < c.score.get() + MARGIN) =>
            {
                (c, false, current.reason)
            }
            Some((_, c)) if band(c) == band(best) => (best, true, "a better play by the margin"),
            _ if bot.current.is_some() => (best, true, "the play ran out or a higher band came"),
            _ => (best, true, "the best play"),
        };
        if let Some(slot) = choice.slot {
            taken.push(slot);
        }
        given.push((choice.kind, choice.target));
        let since = match (changed, bot.current) {
            (false, Some(current)) => current.since,
            _ => now,
        };
        out.push(Decision {
            place: bot.place,
            assignment: Assignment {
                kind: choice.kind,
                target: choice.target,
                slot: choice.slot,
                score: choice.score.get(),
                since,
                reason,
            },
            changed,
            ranked: bot.candidates,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::curve::{Explain, Score};
    use crate::v026g::bots::plays::Rank;

    fn c(kind: PlayKind, rank: Rank, score: f32, slot: Option<u32>, target: usize) -> Candidate {
        Candidate {
            kind,
            target: TargetRef::Battery(target),
            rank,
            score: Score::new(score),
            why: Explain::default(),
            slot: slot.map(|key| SlotKey { kind, key }),
        }
    }

    #[test]
    fn a_slot_goes_to_the_best_placed_bot_and_the_other_takes_its_next_play() {
        let asking = vec![
            Asking {
                place: 1,
                candidates: vec![
                    c(PlayKind::Collect, Rank::Objective, 0.5, Some(0), 0),
                    c(PlayKind::Roam, Rank::Roam, 0.9, None, 9),
                ],
                current: None,
            },
            Asking {
                place: 2,
                candidates: vec![c(PlayKind::Collect, Rank::Objective, 0.8, Some(0), 0)],
                current: None,
            },
        ];
        let out = assign(asking, 1_000);
        let of = |place| out.iter().find(|d| d.place == place).unwrap().assignment.kind;
        assert_eq!(of(2), PlayKind::Collect);
        assert_eq!(
            of(1),
            PlayKind::Roam,
            "the band below once the slot is taken"
        );
    }

    #[test]
    fn a_held_slot_stays_with_its_holder_unless_beaten_by_the_margin() {
        let current = Assignment {
            kind: PlayKind::Collect,
            target: TargetRef::Battery(0),
            slot: Some(SlotKey {
                kind: PlayKind::Collect,
                key: 0,
            }),
            score: 0.5,
            since: 100,
            reason: "the best play",
        };
        let run = |other: f32| {
            let asking = vec![
                Asking {
                    place: 1,
                    candidates: vec![
                        c(PlayKind::Collect, Rank::Objective, 0.5, Some(0), 0),
                        c(PlayKind::Roam, Rank::Roam, 0.9, None, 9),
                    ],
                    current: Some(&current),
                },
                Asking {
                    place: 2,
                    candidates: vec![
                        c(PlayKind::Collect, Rank::Objective, other, Some(0), 0),
                        c(PlayKind::Roam, Rank::Roam, 0.9, None, 8),
                    ],
                    current: None,
                },
            ];
            let out = assign(asking, 1_000);
            let of = |place| out.iter().find(|d| d.place == place).unwrap().assignment.kind;
            (of(1), of(2))
        };
        // A little better placed: the holder keeps it.
        assert_eq!(run(0.55), (PlayKind::Collect, PlayKind::Roam));
        // Much better placed: it goes over.
        assert_eq!(run(0.8), (PlayKind::Roam, PlayKind::Collect));
    }

    #[test]
    fn a_running_play_is_kept_unless_beaten_by_the_margin_or_a_higher_band() {
        let current = Assignment {
            kind: PlayKind::Roam,
            target: TargetRef::Battery(1),
            slot: None,
            score: 0.5,
            since: 100,
            reason: "the best play",
        };
        let ask = |candidates| {
            assign(
                vec![Asking {
                    place: 0,
                    candidates,
                    current: Some(&current),
                }],
                2_000,
            )
        };
        // A slightly better roam: kept, with its start time.
        let out = ask(vec![
            c(PlayKind::Roam, Rank::Roam, 0.5, None, 1),
            c(PlayKind::Roam, Rank::Roam, 0.6, None, 2),
        ]);
        assert!(!out[0].changed && out[0].assignment.since == 100);
        // Much better: changed.
        let out = ask(vec![
            c(PlayKind::Roam, Rank::Roam, 0.3, None, 1),
            c(PlayKind::Roam, Rank::Roam, 0.6, None, 2),
        ]);
        assert!(out[0].changed && out[0].assignment.target == TargetRef::Battery(2));
        // A higher band, however low its score: changed.
        let out = ask(vec![
            c(PlayKind::Roam, Rank::Roam, 0.9, None, 1),
            c(PlayKind::Collect, Rank::Objective, 0.1, None, 3),
        ]);
        assert_eq!(out[0].assignment.kind, PlayKind::Collect);
    }

    #[test]
    fn the_trace_keeps_tied_plays_in_their_original_order() {
        let asks = vec![Asking {
            place: 0,
            candidates: vec![
                c(PlayKind::Roam, Rank::Roam, 0.1, None, 2),
                c(PlayKind::Roam, Rank::Roam, 0.8, None, 9),
                c(PlayKind::Roam, Rank::Roam, 0.8, None, 1),
            ],
            current: None,
        }];
        let decision = assign(asks, 1_000).pop().unwrap();
        assert_eq!(decision.assignment.target, TargetRef::Battery(9));
        assert_eq!(
            decision.ranked.iter().map(|c| c.target).collect::<Vec<_>>(),
            [TargetRef::Battery(9), TargetRef::Battery(1), TargetRef::Battery(2)]
        );
    }

    fn on(kind: PlayKind, score: f32, slot: u32) -> Candidate {
        Candidate {
            target: TargetRef::Container(0),
            ..c(kind, Rank::Objective, score, Some(slot), 0)
        }
    }

    const BANDS: Bands = Bands {
        floor: 0.10,
        demote_to: Rank::Roam,
        keep: 0.5,
        second: 0.2,
        behind_floor: 0.0,
        behind_second: 0.0,
    };

    /// One bot's play: (kind, changed).
    fn one(
        bands: &Bands,
        candidates: Vec<Candidate>,
        current: Option<&Assignment>,
    ) -> (PlayKind, bool) {
        one_at(bands, candidates, current, 0.0)
    }

    /// [`one`] at a score gap.
    fn one_at(
        bands: &Bands,
        candidates: Vec<Candidate>,
        current: Option<&Assignment>,
        gap: f32,
    ) -> (PlayKind, bool) {
        let out = assign_with(
            vec![Asking {
                place: 0,
                candidates,
                current,
            }],
            2_000,
            bands,
            gap,
        );
        (out[0].assignment.kind, out[0].changed)
    }

    #[test]
    fn an_objective_the_curves_all_but_rule_out_is_no_objective() {
        // The owner's match, 15a 593.4: a raid at 0.02 over a roam at 1.00.
        let low = || {
            vec![
                on(PlayKind::Raid, 0.02, 0),
                c(PlayKind::Cut, Rank::Fight, 0.08, None, 1),
                c(PlayKind::Roam, Rank::Roam, 1.0, None, 2),
            ]
        };
        assert_eq!(one(&BANDS, low(), None).0, PlayKind::Cut);
        // Under the floor it is a roam-band play by its score.
        let mut no_fight = low();
        no_fight.remove(1);
        assert_eq!(one(&BANDS, no_fight.clone(), None).0, PlayKind::Roam);
        // In the fight band (tried) it still beat every roam.
        let to_fight = Bands {
            demote_to: Rank::Fight,
            ..BANDS
        };
        assert_eq!(one(&to_fight, no_fight, None).0, PlayKind::Raid);
        // A raid that means it (the two that scored were at 0.21, 0.24).
        let real = vec![
            on(PlayKind::Raid, 0.21, 0),
            c(PlayKind::Cut, Rank::Fight, 0.9, None, 1),
            c(PlayKind::Roam, Rank::Roam, 1.0, None, 2),
        ];
        assert_eq!(one(&BANDS, real, None).0, PlayKind::Raid);
    }

    #[test]
    fn meaningful_objectives_and_alarms_still_win() {
        let fights = || {
            vec![
                c(PlayKind::Cut, Rank::Fight, 0.9, None, 1),
                c(PlayKind::Roam, Rank::Roam, 1.0, None, 2),
            ]
        };
        for (play, score) in [
            (
                c(PlayKind::Collect, Rank::Objective, 0.15, Some(3), 3),
                0.15,
            ),
            (c(PlayKind::Escort, Rank::Objective, 0.3, Some(3), 3), 0.3),
            (
                c(PlayKind::Intercept, Rank::Objective, 0.12, Some(3), 3),
                0.12,
            ),
            (on(PlayKind::LateDenial, 0.12, 0), 0.12),
            // An alarm is never demoted, however low.
            (c(PlayKind::Intercept, Rank::Alarm, 0.01, Some(3), 3), 0.01),
            (c(PlayKind::Collect, Rank::Alarm, 0.02, Some(3), 3), 0.02),
        ] {
            let kind = play.kind;
            let mut all = fights();
            all.push(play);
            assert_eq!(one(&BANDS, all, None).0, kind, "{kind:?} at {score}");
        }
    }

    #[test]
    fn a_running_objective_keeps_its_band_down_to_the_keep_share_of_the_floor() {
        let current = Assignment {
            kind: PlayKind::Raid,
            target: TargetRef::Container(0),
            slot: Some(SlotKey {
                kind: PlayKind::Raid,
                key: 0,
            }),
            score: 0.2,
            since: 100,
            reason: "the best play",
        };
        let with = |raid: f32| {
            vec![
                on(PlayKind::Raid, raid, 0),
                c(PlayKind::Cut, Rank::Fight, 0.5, None, 1),
            ]
        };
        // 0.07: under the floor for a new take, over half of it: kept.
        assert_eq!(
            one(&BANDS, with(0.07), Some(&current)),
            (PlayKind::Raid, false)
        );
        assert_eq!(one(&BANDS, with(0.07), None).0, PlayKind::Cut);
        // 0.03: under both: the fight wins.
        assert_eq!(
            one(&BANDS, with(0.03), Some(&current)),
            (PlayKind::Cut, true)
        );
    }

    #[test]
    fn a_second_bot_on_one_container_needs_the_second_bar() {
        let run = |second: f32| {
            let asking = vec![
                Asking {
                    place: 1,
                    candidates: vec![
                        on(PlayKind::Raid, 0.4, 0),
                        c(PlayKind::Cut, Rank::Fight, 0.3, None, 1),
                    ],
                    current: None,
                },
                Asking {
                    place: 2,
                    candidates: vec![
                        on(PlayKind::Raid, second, 0x100),
                        c(PlayKind::Cut, Rank::Fight, 0.3, None, 2),
                    ],
                    current: None,
                },
            ];
            let out = assign_with(asking, 1_000, &BANDS, 0.0);
            let of = |place| out.iter().find(|d| d.place == place).unwrap().assignment.kind;
            (of(1), of(2))
        };
        assert_eq!(run(0.15), (PlayKind::Raid, PlayKind::Cut));
        assert_eq!(run(0.25), (PlayKind::Raid, PlayKind::Raid));
        // Two guards of the lead the same way.
        let guards = |score: f32| {
            let asking = vec![
                Asking {
                    place: 1,
                    candidates: vec![on(PlayKind::GuardLead, 0.6, 0)],
                    current: None,
                },
                Asking {
                    place: 2,
                    candidates: vec![
                        on(PlayKind::GuardLead, score, 1),
                        c(PlayKind::HoldExit, Rank::Fight, 0.3, None, 2),
                    ],
                    current: None,
                },
            ];
            let out = assign_with(asking, 1_000, &BANDS, 0.0);
            out.iter().find(|d| d.place == 2).unwrap().assignment.kind
        };
        assert_eq!(guards(0.12), PlayKind::HoldExit);
        assert_eq!(guards(0.5), PlayKind::GuardLead);
    }

    #[test]
    fn a_team_behind_attacks_the_enemy_container_whatever_the_score() {
        // 7298 600.9 s, bot 12 at 0-5: LateDenial 0.102 lost to Roam 1.0;
        // most attacks score under 0.05.
        for attack in [PlayKind::Raid, PlayKind::Sneak, PlayKind::LateDenial] {
            let all = || {
                vec![
                    on(attack, 0.03, 0),
                    c(PlayKind::Crossfire, Rank::Fight, 0.85, None, 1),
                    c(PlayKind::Roam, Rank::Roam, 1.0, None, 2),
                ]
            };
            assert_eq!(one_at(&BANDS, all(), None, -2.0).0, attack, "{attack:?}");
            // Level or ahead the floor stands (PR 123's anti-churn).
            assert_eq!(one_at(&BANDS, all(), None, 0.0).0, PlayKind::Crossfire);
            assert_eq!(one_at(&BANDS, all(), None, 1.0).0, PlayKind::Crossfire);
        }
        // Other objectives keep the floor behind too: a hold (an ambush, a
        // guard) gains a team behind nothing.
        let ambush = vec![
            c(PlayKind::Ambush, Rank::Objective, 0.03, Some(4), 4),
            c(PlayKind::Roam, Rank::Roam, 1.0, None, 2),
        ];
        assert_eq!(one_at(&BANDS, ambush, None, -2.0).0, PlayKind::Roam);
    }

    #[test]
    fn a_team_behind_sends_a_second_attacker() {
        let run = |gap: f32| {
            let asking = vec![
                Asking {
                    place: 1,
                    candidates: vec![
                        on(PlayKind::Raid, 0.4, 0),
                        c(PlayKind::Cut, Rank::Fight, 0.3, None, 1),
                    ],
                    current: None,
                },
                Asking {
                    place: 2,
                    candidates: vec![
                        on(PlayKind::Raid, 0.04, 0x100),
                        c(PlayKind::Cut, Rank::Fight, 0.3, None, 2),
                    ],
                    current: None,
                },
            ];
            let out = assign_with(asking, 1_000, &BANDS, gap);
            let of = |place| out.iter().find(|d| d.place == place).unwrap().assignment.kind;
            (of(1), of(2))
        };
        assert_eq!(run(-1.0), (PlayKind::Raid, PlayKind::Raid));
        assert_eq!(run(0.0), (PlayKind::Raid, PlayKind::Cut));
    }

    #[test]
    fn a_floor_of_zero_is_the_old_lexicographic_order() {
        let off = Bands {
            floor: 0.0,
            second: 0.0,
            ..BANDS
        };
        let all = vec![
            on(PlayKind::Raid, 0.01, 0),
            c(PlayKind::Cut, Rank::Fight, 0.9, None, 1),
            c(PlayKind::Roam, Rank::Roam, 1.0, None, 2),
        ];
        assert_eq!(one(&off, all, None).0, PlayKind::Raid);
    }
}
