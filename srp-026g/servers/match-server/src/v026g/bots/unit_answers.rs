//! Research: which of the team's bots answer an attack on one of its units (the Research bots' design 5.3, `Contest`).
//!
//! The humans' table (N1): of the attacks on an owned unit, an owner was already within 10 m at the start in 27 %; from a
//! not-near start, owners came within 10 m in 55 % (a median 15 s) and got inside in 21 % (a median 23 s). Most of the
//! first figure is ordinary movement; the warning (the HUD's "!" over the unit) changed what owners do once near. So:
//!
//! - **one draw per attack and team** ([`Attack`]: from the HUD's first world of the enemies on the unit): whether the team
//!   answers, at the answer chance, so a team's rate does not grow with its bots alive (a chance a bot would give a team
//!   of eight an answer nearly always);
//! - **a notice delay per bot** for that attack, drawn in the notice span: an answerer goes once it has noticed;
//! - **who:** the bots already answering it keep it, then the nearest of the team's living bots not on a unit's stand nor
//!   answering another, up to the answerers' count, each only if it can be there before the unit falls (its notice and
//!   its way at a run, against the HUD's timer; with the swords nothing runs out). A bot that respawns is one of them
//!   once it lives.
//!
//! The answer chance, the notice span and the answerers' count are the numbers the bench fits to the table, the same for
//! every tier (`plays::contest`'s). The commander makes the answers each pass (`commander/unit_answers.rs`) into
//! `TeamOrders::answers`; the team's Contests read them.

use mapdata::Vec3;

use super::know::{Advancer, Attack, Seen, UnitBelief};
use super::rng::Rng;
use super::side::Team;
use super::view::Place;

/// What the answers read of the team's tuning (`plays::contest::answer_tuning`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AnswerTuning {
    /// The chance the team answers an attack.
    pub(crate) chance: f32,
    /// The span a bot's notice delay is drawn in, ms.
    pub(crate) notice_ms: (u32, u32),
    /// How many bots answer an attack.
    pub(crate) answerers: usize,
    /// A bot's way to a unit: the straight distance at this pace, m/s (Capture's `way_mps`, the plan's too).
    pub(crate) way_mps: f32,
}

/// What the answers are made of: the team's belief of its units and its bots.
pub(crate) struct AnswerInput<'a> {
    pub(crate) team: Team,
    /// The units as the team believes them, in the config's order.
    pub(crate) units: &'a [UnitBelief],
    /// The units' stations, in the config's order.
    pub(crate) stations: &'a [Vec3],
    /// The team's living bots that may answer (none on a unit's stand), with their feet.
    pub(crate) free: &'a [(Place, Vec3)],
    /// The team's bots answering now, each with its unit's index: they keep it.
    pub(crate) answering: &'a [(Place, u8)],
    pub(crate) now: u32,
    pub(crate) tuning: AnswerTuning,
}

/// A bot sent to an attack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sent {
    unit: u8,
    place: Place,
    /// When it notices the attack (match ms): it goes from then.
    notices_ms: u32,
}

/// The team's answers to the attacks on its units.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Answers {
    sent: Vec<Sent>,
}

impl Answers {
    /// Whether the bot at `place` answers the attack on unit `unit` at `now`: sent to it, and it has noticed it.
    pub(crate) fn sends(&self, unit: u8, place: Place, now: u32) -> bool {
        self.sent.iter().any(|s| s.unit == unit && s.place == place && now >= s.notices_ms)
    }

    /// The bots sent, by unit (the log's).
    pub(crate) fn sent(&self) -> impl Iterator<Item = (u8, Place)> + '_ {
        self.sent.iter().map(|s| (s.unit, s.place))
    }
}

/// The draw of `team` for the attack `attack` on the unit `cp_id`: the same at every pass of the attack.
fn draw(team: Team, cp_id: u32, attack: Attack) -> Rng {
    Rng::new(((u64::from(attack.since_ms) << 32) | (u64::from(cp_id) << 1) | team.index() as u64) ^ 0xA55E_EDC0_17E5_7ED0)
}

/// When the bot at `place` notices `attack` (match ms): its own draw in the notice span.
fn notices_ms(team: Team, cp_id: u32, attack: Attack, place: Place, span: (u32, u32)) -> u32 {
    let mut rng = Rng::new(draw(team, cp_id, attack).next_u64() ^ (place as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    attack.since_ms + rng.range(span.0 as f32, span.1.max(span.0) as f32) as u32
}

/// The team's answers now.
pub(crate) fn answers(input: &AnswerInput) -> Answers {
    let AnswerInput { team, units, stations, free, answering, now, tuning } = *input;
    let mut sent = Vec::new();
    for (index, (unit, &station)) in units.iter().zip(stations).enumerate() {
        let Some(attack) = unit.attack else { continue };
        if draw(team, unit.cp_id, attack).unit() >= tuning.chance {
            continue;
        }
        let index = index as u8;
        let notices = |place: Place| notices_ms(team, unit.cp_id, attack, place, tuning.notice_ms);
        // Those answering it keep it.
        let keep: Vec<Place> = answering.iter().filter(|&&(_, u)| u == index).map(|&(place, _)| place).take(tuning.answerers).collect();
        // The seconds before the unit falls: none with the swords.
        let left_s = match unit.seen {
            Seen::Advancing { by: Advancer::Theirs, left_s } => Some(f32::from(left_s.get())),
            _ => None,
        };
        let in_time = |place: Place, at: Vec3| {
            let ready_s = notices(place).saturating_sub(now) as f32 / 1000.0 + at.distance_xz(station) / tuning.way_mps;
            left_s.is_none_or(|left_s| ready_s <= left_s)
        };
        let mut others: Vec<(Place, f32)> = free
            .iter()
            .filter(|&&(place, at)| {
                let taken = answering.iter().any(|&(p, _)| p == place) || sent.iter().any(|s: &Sent| s.place == place);
                !taken && in_time(place, at)
            })
            .map(|&(place, at)| (place, at.distance_xz(station)))
            .collect();
        others.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        let more = tuning.answerers.saturating_sub(keep.len());
        for place in keep.into_iter().chain(others.into_iter().take(more).map(|(place, _)| place)) {
            sent.push(Sent { unit: index, place, notices_ms: notices(place) });
        }
    }
    Answers { sent }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::know::TeamKnowledge;
    use crate::v026g::bots::view::UnitsShown;
    use crate::v026g::bots::view::research::tests::{inside, params, rule};
    use research_rule as rr;

    const TUNING: AnswerTuning = AnswerTuning { chance: 1.0, notice_ms: (1_000, 5_000), answerers: 2, way_mps: 4.0 };
    /// A notice of none: the way alone against the timer.
    const NO_NOTICE: AnswerTuning = AnswerTuning { notice_ms: (0, 0), ..TUNING };
    /// A, B and C: B at x 100.
    const STATIONS: [Vec3; 3] = [Vec3::new(0.0, 0.0, 0.0), Vec3::new(100.0, 0.0, 0.0), Vec3::new(-100.0, 0.0, 0.0)];

    /// The team's belief at 10 s of its HUD: our B at `permille` of full with one of theirs inside (20 s on the timer
    /// full, 6 s at 300), and with `swords` one of ours inside too.
    fn attacked(permille: u32, swords: bool) -> Vec<UnitBelief> {
        let mut r = rule([0, 0]);
        r.units[1].owner = 0;
        r.units[1].taking = 0;
        r.units[1].progress = rr::FULL / 1000 * permille;
        inside(&mut r, 1, 1, 5, 1);
        if swords {
            inside(&mut r, 1, 0, 0, 1);
        }
        let mut team = TeamKnowledge::default();
        team.units.read(Team::First, &UnitsShown::of(&r, &params()).unwrap(), 10_000);
        team.units.units().to_vec()
    }

    fn input<'a>(units: &'a [UnitBelief], free: &'a [(Place, Vec3)], answering: &'a [(Place, u8)], now: u32, tuning: AnswerTuning) -> AnswerInput<'a> {
        AnswerInput { team: Team::First, units, stations: &STATIONS, free, answering, now, tuning }
    }

    fn sent(answers: &Answers) -> Vec<(u8, Place)> {
        answers.sent().collect()
    }

    /// The nearest two that can be there in time are sent, each from its own notice, a draw that does not change from pass to
    /// pass; a bot too far for the timer is not; the swords stop no one.
    #[test]
    fn the_nearest_in_time_answer_each_from_its_own_notice() {
        let units = attacked(1000, false);
        assert_eq!(units[1].attack, Some(Attack { since_ms: 10_000 }));
        let x = |x: f32| Vec3::new(x, 0.0, 0.0);
        // 10, 30, 60 m and 99 m from B: the one 99 m off needs 25 s at a run.
        let free = [(1, x(90.0)), (2, x(70.0)), (3, x(40.0)), (4, x(1.0))];
        let made = answers(&input(&units, &free, &[], 10_000, TUNING));
        assert_eq!(sent(&made), [(1, 1), (1, 2)]);
        assert_eq!(answers(&input(&units, &free, &[], 12_000, TUNING)), made, "one draw per attack");
        // Each has its own notice, in the span.
        let noticed = |place: Place| (9_000..=16_000).step_by(50).find(|&t| made.sends(1, place, t)).unwrap();
        assert!((11_000..=15_000).contains(&noticed(1)) && (11_000..=15_000).contains(&noticed(2)), "{} {}", noticed(1), noticed(2));
        assert!(!made.sends(0, 1, 20_000), "unit A is not attacked");
        // With 6 s left only the one 10 m off makes it; with the swords all may.
        assert_eq!(sent(&answers(&input(&attacked(300, false), &free, &[], 10_000, NO_NOTICE))), [(1, 1)]);
        let far = [(4, x(1.0))];
        assert_eq!(sent(&answers(&input(&attacked(1000, true), &far, &[], 10_000, TUNING))), [(1, 4)]);
    }

    /// The draw decides for the team, once: at a chance of none nobody answers; at a half, about half the attacks are
    /// answered (each attack its own start). A bot answering keeps its attack over a nearer one, and is no answerer of
    /// another.
    #[test]
    fn the_team_draws_once_an_attack_and_answerers_keep_it() {
        let free = [(1, Vec3::new(90.0, 0.0, 0.0)), (2, Vec3::new(95.0, 0.0, 0.0)), (3, Vec3::new(98.0, 0.0, 0.0))];
        let units = attacked(1000, false);
        let never = AnswerTuning { chance: 0.0, ..TUNING };
        assert_eq!(answers(&input(&units, &free, &[], 10_000, never)), Answers::default());
        let half = AnswerTuning { chance: 0.5, ..TUNING };
        let answered = (0..1_000u32)
            .filter(|&k| {
                let mut units = attacked(1000, false);
                units[1].attack = Some(Attack { since_ms: 10_000 + k * 50 });
                answers(&input(&units, &free, &[], 10_000 + k * 50, half)).sent().next().is_some()
            })
            .count();
        assert!((430..=570).contains(&answered), "{answered}");
        // The nearest two: 3 (2 m off) and 2 (5 m).
        assert_eq!(sent(&answers(&input(&units, &free, &[], 10_000, TUNING))), [(1, 3), (1, 2)]);
        // Bot 1 answers it: it keeps it, and the nearest other joins it.
        assert_eq!(sent(&answers(&input(&units, &free, &[(1, 1)], 10_000, TUNING))), [(1, 1), (1, 3)]);
        // Bot 3 answers another attack: B takes the next two.
        assert_eq!(sent(&answers(&input(&units, &free, &[(3, 0)], 10_000, TUNING))), [(1, 2), (1, 1)]);
    }
}
