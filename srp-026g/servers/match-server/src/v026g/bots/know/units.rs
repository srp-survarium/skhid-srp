//! What a team believes of Research's units ([`UnitBeliefs`]): the HUD each world (`view::UnitsShown`), from its own
//! side, with when each unit's activity began and how many enemies advance, read off the timer as a sharp player reads
//! it (decision 8: the whole capture time the ring and the seconds left imply, matched to the mode's table). Nothing
//! else of the enemies inside: their count and roster are not on the HUD.

use std::num::NonZeroU16;

use super::super::view::{CaptureTimes, Ring, Shown, UnitShown, UnitsShown};

/// A side as the team sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Ours,
    Theirs,
}

impl Side {
    fn of(team: u8, mine: u8) -> Self {
        if team & 1 == mine & 1 { Self::Ours } else { Self::Theirs }
    }
}

/// How many enemies advance a unit, as the timer tells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Count {
    One,
    Two,
    ThreeOrMore,
    /// The ring and the seconds fit more than one of these, or none (late in a capture, a jump between updates).
    Unsure,
}

impl Count {
    /// The count the HUD's timer implies for a team advancing a unit: `left_s` the seconds shown (rounded up), `ring`
    /// the ring drawn (none: nobody's progress, or under a thousandth, or a full unit being drained), `by` the advancing
    /// team. Every count whose capture time (the rule's: a millionth of the capture a `FULL / ms` share each ms) can
    /// show those seconds at the progress the ring allows; one bucket if they share one.
    pub(crate) fn read(left_s: NonZeroU16, ring: Option<Ring>, by: u8, captures: CaptureTimes) -> Self {
        const FULL: u32 = research_rule::FULL;
        const STEP: u32 = FULL / 1000;
        // What is left of the capture or the neutralisation, in millionths: least and most.
        let (least, most) = match ring {
            // Its own capture: what is not yet filled.
            Some(Ring { team, permille }) if team & 1 == by & 1 => {
                let low = u32::from(permille) * STEP;
                (FULL - (low + STEP - 1).min(FULL), FULL - low)
            }
            // The other team's progress, drained.
            Some(Ring { permille, .. }) => {
                let low = u32::from(permille) * STEP;
                (low.max(1), (low + STEP - 1).min(FULL))
            }
            // A fresh capture, one under a thousandth, or a full unit being drained.
            None => (FULL - (STEP - 1), FULL),
        };
        let shows = |left: u32, ms: u32| (left.div_ceil(FULL / ms)).div_ceil(1000);
        let fits: Vec<usize> = (1..=research_rule::MAX_CAPTURE)
            .filter(|&n| {
                captures.with(n).is_some_and(|ms| {
                    let s = u32::from(left_s.get());
                    shows(least, ms) <= s && s <= shows(most, ms)
                })
            })
            .collect();
        let bucket = |n: usize| match n {
            1 => Self::One,
            2 => Self::Two,
            _ => Self::ThreeOrMore,
        };
        match fits.split_first() {
            Some((&first, rest)) if rest.iter().all(|&n| bucket(n) == bucket(first)) => bucket(first),
            _ => Self::Unsure,
        }
    }
}

/// Who advances a unit: our own (the roster says how many), or theirs with the count the timer tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Advancer {
    Ours,
    Theirs { count: Count },
}

/// What the HUD shows over and under a unit, from the team's side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Seen {
    Nothing,
    Advancing { left_s: NonZeroU16, by: Advancer },
    /// The swords.
    Contested,
}

impl Seen {
    /// Whether `other` is the same activity (who advances, or the swords), whatever its seconds.
    fn same_activity(self, other: Self) -> bool {
        match (self, other) {
            (Self::Nothing, Self::Nothing) | (Self::Contested, Self::Contested) => true,
            (Self::Advancing { by: a, .. }, Self::Advancing { by: b, .. }) => {
                matches!((a, b), (Advancer::Ours, Advancer::Ours) | (Advancer::Theirs { .. }, Advancer::Theirs { .. }))
            }
            _ => false,
        }
    }
}

/// One unit as the team believes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct UnitBelief {
    /// The unit's letter (`cp_id`).
    pub(crate) cp_id: u32,
    pub(crate) owner: Option<Side>,
    /// The ring: whose capture, in thousandths.
    pub(crate) ring: Option<(Side, u16)>,
    pub(crate) seen: Seen,
    /// When the HUD began to show this activity (match ms).
    pub(crate) since_ms: u32,
    /// Our places inside, by place (the HUD's larger circle for the bot inside, the teammates' markers).
    pub(crate) ours_inside: u32,
    /// The attack on it, while it is ours and the HUD shows the enemies on it ([`Attack`]).
    pub(crate) attack: Option<Attack>,
}

/// An attack on one of our units as the HUD tells it: from the first world that shows the enemies on it while it is ours
/// (their neutralisation's "!", or the swords), through every change between those two, until it shows neither or the unit
/// is no longer ours. One attack, whatever its timer and swords do: the team answers it once (`unit_answers.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Attack {
    /// When the HUD first showed it (match ms).
    pub(crate) since_ms: u32,
}

impl Attack {
    /// The attack on a unit of `owner` the HUD shows as `seen` now (`now`), going on from `before` (the same unit's last
    /// world): none unless the unit is ours and the enemies are on it.
    fn of(owner: Option<Side>, seen: Seen, before: Option<Attack>, now: u32) -> Option<Self> {
        let on_it = matches!(seen, Seen::Advancing { by: Advancer::Theirs { .. }, .. } | Seen::Contested);
        (owner == Some(Side::Ours) && on_it).then(|| before.unwrap_or(Self { since_ms: now }))
    }
}

/// The team's belief of every unit, in the config's order; empty outside Research.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct UnitBeliefs {
    units: Vec<UnitBelief>,
}

impl UnitBeliefs {
    /// The units as the team believes them now.
    pub(crate) fn units(&self) -> &[UnitBelief] {
        &self.units
    }

    /// `team` reads its HUD at match time `now`.
    pub(crate) fn read(&mut self, team: u8, shown: &UnitsShown, now: u32) {
        let before = std::mem::take(&mut self.units);
        self.units = shown
            .units
            .iter()
            .enumerate()
            .map(|(i, unit)| {
                let seen = seen(team, unit, shown.captures);
                let was = before.get(i).filter(|was| was.cp_id == unit.cp_id);
                let since_ms = match was {
                    Some(was) if was.seen.same_activity(seen) => was.since_ms,
                    _ => now,
                };
                let owner = unit.owner.map(|owner| Side::of(owner, team));
                UnitBelief {
                    cp_id: unit.cp_id,
                    owner,
                    ring: unit.ring.map(|ring| (Side::of(ring.team, team), ring.permille)),
                    seen,
                    since_ms,
                    ours_inside: unit.own_inside(team),
                    attack: Attack::of(owner, seen, was.and_then(|was| was.attack), now),
                }
            })
            .collect();
    }
}

fn seen(team: u8, unit: &UnitShown, captures: CaptureTimes) -> Seen {
    match unit.shown {
        Shown::Nothing => Seen::Nothing,
        Shown::Contested => Seen::Contested,
        Shown::Advancing { by, left_s } => Seen::Advancing {
            left_s,
            by: match Side::of(by, team) {
                Side::Ours => Advancer::Ours,
                Side::Theirs => Advancer::Theirs { count: Count::read(left_s, unit.ring, by, captures) },
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::super::view::research::tests::{inside, params, rule};
    use research_rule as rr;

    fn secs(s: u16) -> NonZeroU16 {
        NonZeroU16::new(s).unwrap()
    }

    /// The table every player knows: one 20 s, two 18 s, three or more 15-14.5 s. At a capture's start the timer shows
    /// 20, 19, 16 or 15 s (whole millionths a ms, rounded up): one update tells one, two and three or more apart.
    #[test]
    fn the_timer_tells_the_count_at_a_capture_start() {
        let shown = |n: u8| {
            let mut r = rule([0, 0]);
            inside(&mut r, 0, 1, 0, n);
            r.units[0].taking = 1;
            UnitsShown::of(&r, &params()).unwrap()
        };
        let read = |n: u8| {
            let mut beliefs = UnitBeliefs::default();
            beliefs.read(0, &shown(n), 1_000);
            beliefs.units()[0].seen
        };
        let theirs = |left: u16, count| Seen::Advancing { left_s: secs(left), by: Advancer::Theirs { count } };
        assert_eq!(read(1), theirs(20, Count::One));
        assert_eq!(read(2), theirs(19, Count::Two));
        assert_eq!(read(3), theirs(16, Count::ThreeOrMore));
        assert_eq!(read(6), theirs(15, Count::ThreeOrMore));
    }

    /// A fifth into a capture one, two and three players' timers show 16, 15 and 12-13 s; half way one shows 10 s and two
    /// 9 or 10 s (rounded up), so 10 is unsure; near its end every count shows 1 s: unsure.
    #[test]
    fn the_timer_is_read_through_the_ring_and_unsure_near_the_end() {
        let captures = UnitsShown::of(&rule([0, 0]), &params()).unwrap().captures;
        let fifth = Some(Ring { team: 1, permille: 200 });
        assert_eq!(Count::read(secs(16), fifth, 1, captures), Count::One);
        assert_eq!(Count::read(secs(15), fifth, 1, captures), Count::Two);
        assert_eq!(Count::read(secs(13), fifth, 1, captures), Count::ThreeOrMore);
        let half = Some(Ring { team: 1, permille: 500 });
        assert_eq!(Count::read(secs(10), half, 1, captures), Count::Unsure);
        assert_eq!(Count::read(secs(9), half, 1, captures), Count::Two);
        let end = Some(Ring { team: 1, permille: 960 });
        assert_eq!(Count::read(secs(1), end, 1, captures), Count::Unsure);
        // Draining our 30 % ring: two of them at 18 s a capture leave 5.4 s, shown 6; one would show 6 too (20 s: 6.0).
        let ours = Some(Ring { team: 0, permille: 300 });
        assert_eq!(Count::read(secs(6), ours, 1, captures), Count::Unsure);
        // A full unit drained by three: 16 s.
        assert_eq!(Count::read(secs(16), None, 1, captures), Count::ThreeOrMore);
    }

    /// Our own advance carries no count (the roster has it); the activity's start is kept while it lasts, its seconds
    /// aside, and starts again when it changes.
    #[test]
    fn our_advance_has_no_count_and_the_start_is_kept_while_it_lasts() {
        let mut r = rule([0, 0]);
        inside(&mut r, 2, 0, 0, 1);
        r.units[2].taking = 0;
        let mut beliefs = UnitBeliefs::default();
        beliefs.read(0, &UnitsShown::of(&r, &params()).unwrap(), 1_000);
        r.units[2].progress = rr::FULL / 5;
        beliefs.read(0, &UnitsShown::of(&r, &params()).unwrap(), 5_000);
        let c = beliefs.units()[2];
        assert_eq!(c.seen, Seen::Advancing { left_s: secs(16), by: Advancer::Ours });
        assert_eq!((c.ring, c.since_ms), (Some((Side::Ours, 200)), 1_000));
        assert_eq!((c.cp_id, c.owner, c.ours_inside), (2, None, 1));
        // Team 1 reads the same unit as theirs, one of them.
        let mut other = UnitBeliefs::default();
        other.read(1, &UnitsShown::of(&r, &params()).unwrap(), 5_000);
        assert_eq!(other.units()[2].seen, Seen::Advancing { left_s: secs(16), by: Advancer::Theirs { count: Count::One } });
        assert_eq!(other.units()[2].ring, Some((Side::Theirs, 200)));
        // An enemy joins: the swords, from now.
        inside(&mut r, 2, 1, 5, 1);
        beliefs.read(0, &UnitsShown::of(&r, &params()).unwrap(), 12_000);
        assert_eq!((beliefs.units()[2].seen, beliefs.units()[2].since_ms), (Seen::Contested, 12_000));
    }

    /// An attack on our unit lasts from the first world that shows the enemies on it, through the swords (one of ours
    /// comes in) and back to their "!", until the HUD shows nothing there; a unit not ours is no attack of theirs.
    #[test]
    fn an_attack_on_our_unit_lasts_from_their_first_world_through_the_swords() {
        use survarium::v026g::match_msgs::snapshot::Research;
        let mut r = rule([0, 0]);
        // B ours and full; C nobody's.
        r.units[1].owner = 0;
        r.units[1].taking = 0;
        r.units[1].progress = rr::FULL;
        let mut beliefs = UnitBeliefs::default();
        let mut read = |r: &Research, now: u32| {
            beliefs.read(0, &UnitsShown::of(r, &params()).unwrap(), now);
            (beliefs.units()[1].attack, beliefs.units()[2].attack)
        };
        assert_eq!(read(&r, 1_000), (None, None));
        // One of theirs comes into B (their "!" for us) and one into C.
        inside(&mut r, 1, 1, 5, 1);
        inside(&mut r, 2, 1, 6, 1);
        r.units[2].taking = 1;
        let since = Some(Attack { since_ms: 2_000 });
        assert_eq!(read(&r, 2_000), (since, None));
        // One of ours comes in: the swords, the same attack.
        inside(&mut r, 1, 0, 0, 1);
        assert_eq!(read(&r, 4_000).0, since);
        // Ours dies there: their "!" again, the same attack.
        r.units[1].counts[0] = 0;
        r.units[1].inside[0] = 0;
        assert_eq!(read(&r, 6_000).0, since);
        // They leave: no attack; they come back: a new one.
        r.units[1].counts[1] = 0;
        r.units[1].inside[1] = 0;
        assert_eq!(read(&r, 8_000).0, None);
        inside(&mut r, 1, 1, 5, 1);
        assert_eq!(read(&r, 9_000).0, Some(Attack { since_ms: 9_000 }));
    }

    /// On every recorded Research world (`SRP_RESEARCH_TABLES`: `srp-research-table`'s folders, each with its
    /// `rec_research.csv`), the HUD made from the world's rule, and the count of a team advancing read off its timer by
    /// the other team: never another count than the one inside, at worst unsure. Prints how often it is sure, by count.
    #[test]
    #[ignore = "needs SRP_RESEARCH_TABLES: recording tables (srp-research-table); run alone"]
    fn the_timer_count_on_recorded_worlds() {
        use survarium::v026g::match_msgs::snapshot::{Research, ResearchUnit};
        let dir = std::env::var_os("SRP_RESEARCH_TABLES").expect("SRP_RESEARCH_TABLES");
        let p = params();
        let hex = |v: &str| u32::from_str_radix(v.trim_start_matches("0x"), 16).unwrap();
        // By the true count (1, 2, 3+): sure and right, unsure, wrong.
        let mut tally = [[0u32; 3]; 3];
        let mut worlds = 0;
        for entry in std::fs::read_dir(&dir).unwrap() {
            let Ok(text) = std::fs::read_to_string(entry.unwrap().path().join("rec_research.csv")) else {
                continue;
            };
            let mut by_time: std::collections::BTreeMap<u32, Vec<Vec<String>>> = Default::default();
            for line in text.lines().skip(1) {
                let cols: Vec<String> = line.split(',').map(str::to_owned).collect();
                by_time.entry(cols[1].parse().unwrap()).or_default().push(cols);
            }
            for rows in by_time.values().filter(|rows| rows.len() == 3) {
                let first = &rows[0];
                let points = [first[3].parse().unwrap(), first[4].parse().unwrap()];
                let units = rows
                    .iter()
                    .map(|r| ResearchUnit {
                        progress: r[8].parse().unwrap(),
                        taking: r[9].parse().unwrap(),
                        owner: r[10].parse().unwrap(),
                        counts: [r[11].parse().unwrap(), r[12].parse().unwrap()],
                        inside: [hex(&r[13]), hex(&r[14])],
                        ..ResearchUnit::default()
                    })
                    .collect();
                let rule = Research {
                    points,
                    scores: points.map(|p: u32| ((p + 500_000) / 1_000_000) as u16),
                    end: first[5].parse().ok(),
                    entered: hex(&first[6]),
                    units,
                };
                let Some(shown) = UnitsShown::of(&rule, &p) else { continue };
                worlds += 1;
                for (unit, truth) in shown.units.iter().zip(&rule.units) {
                    let Shown::Advancing { by, left_s } = unit.shown else { continue };
                    let n = usize::from(truth.counts[usize::from(by)]);
                    let bucket = n.min(3) - 1;
                    let count = Count::read(left_s, unit.ring, by, shown.captures);
                    let right = matches!((count, n), (Count::One, 1) | (Count::Two, 2)) || (count == Count::ThreeOrMore && n >= 3);
                    tally[bucket][if right { 0 } else if count == Count::Unsure { 1 } else { 2 }] += 1;
                }
            }
        }
        eprintln!("{worlds} worlds; by the count inside (1, 2, 3+): sure and right / unsure / wrong");
        for (n, [right, unsure, wrong]) in tally.iter().enumerate() {
            let all = (right + unsure + wrong).max(1);
            eprintln!("  {}: {right} ({:.0} %) / {unsure} / {wrong}", n + 1, 100.0 * f64::from(*right) / f64::from(all));
        }
        assert!(worlds > 0);
        assert!(tally.iter().all(|t| t[2] == 0), "a count read wrong: {tally:?}");
    }
}
