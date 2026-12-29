//! Research: the units both teams take.
use super::values::{Goal, Millis, goal};
use crate::Value;
use crate::native::hud::{
    ids::Team,
    maps::Spot,
    read::{at_most, bit, number, uint},
};
use crate::native::motion::Pulse;
use crate::ui::Moment;
use ui_model::{Fault, Reply};

const MOST_UNITS: usize = 3;
/// The alert fades out and in again once in this time.
const PULSE: u32 = 2000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Letter {
    A,
    B,
    C,
}

/// Whose capture of a unit has come how far. During a neutralisation it is
/// still the team that loses the unit.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Capture {
    pub team: Team,
    /// 0 to 1.
    pub part: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Inside {
    Nobody,
    Only(Team),
    Both,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Unit {
    /// The unit's id in the match, one mark on the maps each.
    pub id: u32,
    pub at: Spot,
    pub owner: Option<Team>,
    pub capture: Option<Capture>,
    pub inside: Inside,
    /// The game's own player is inside.
    pub here: bool,
    /// Until the running capture or neutralisation ends. In whole seconds:
    /// it does not run between two reports.
    pub left: Option<Millis>,
}

impl Unit {
    pub fn letter(&self) -> Letter {
        match self.id {
            0 => Letter::A,
            1 => Letter::B,
            _ => Letter::C,
        }
    }

    /// The capture's ring: none before it starts and once the unit is its
    /// team's.
    pub fn ring(&self) -> Option<Capture> {
        self.capture.filter(|capture| {
            capture.part > 0. && (self.owner != Some(capture.team) || capture.part < 1.)
        })
    }

    fn alarm(&self, own: Team) -> Option<Alarm> {
        match self.inside {
            Inside::Both => Some(Alarm::Contested),
            Inside::Only(team) if team != own && self.left.is_some() => Some(Alarm::EnemyTakes),
            Inside::Only(_) | Inside::Nobody => None,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Report {
    /// The game says the first team also for a viewer without one.
    pub own: Team,
    pub goal: Goal,
    pub units: Vec<Unit>,
}

impl Report {
    /// The own team, both teams' points, the goal and the number of units,
    /// nine numbers a unit, then the time left of each.
    pub(super) fn parse(args: &[Value]) -> Reply<Self> {
        const ROW: usize = 9;
        let [own, first, second, to, count, rest @ ..] = args else {
            return Err(Fault::Argument);
        };
        // The bar's points come with `set_game_progress`.
        uint(first)?;
        uint(second)?;
        let count = at_most(count, MOST_UNITS as u32)? as usize;
        let (rows, left) = rest
            .split_at_checked(ROW * count)
            .filter(|(_, left)| left.len() == count)
            .ok_or(Fault::Argument)?;
        Ok(Self {
            own: Team::one(own)?,
            goal: goal(to)?,
            units: rows
                .as_chunks::<ROW>()
                .0
                .iter()
                .zip(left)
                .map(|(row, left)| unit(row, left))
                .collect::<Reply<_>>()?,
        })
    }
}

fn unit(row: &[Value; 9], left: &Value) -> Reply<Unit> {
    let [id, x, y, owner, team, percent, first, second, here] = row;
    let percent = number(percent)?;
    if !(0. ..=100.).contains(&percent) {
        return Err(Fault::Argument);
    }
    let left = Millis::parse(left)?;
    Ok(Unit {
        id: uint(id)?,
        at: Spot::parse(x, y)?,
        owner: Team::or_nobody(owner)?,
        capture: Team::or_nobody(team)?.map(|team| Capture {
            team,
            part: percent / 100.,
        }),
        inside: match (uint(first)?, uint(second)?) {
            (0, 0) => Inside::Nobody,
            (_, 0) => Inside::Only(Team::First),
            (0, _) => Inside::Only(Team::Second),
            _ => Inside::Both,
        },
        here: bit(here)?,
        left: (left > Millis::default()).then_some(left),
    })
}

/// What pulses over a unit, one at a time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Alarm {
    Contested,
    /// The enemy alone is inside and takes it, from us or from nobody.
    EnemyTakes,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Alert {
    pub alarm: Alarm,
    pulse: Pulse,
}

impl Alert {
    /// 1 at its start, 0 half a pulse later.
    pub fn alpha(self, now: Moment) -> f64 {
        self.pulse.alpha(now)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Research {
    report: Report,
    /// One a unit.
    alerts: Vec<Option<Alert>>,
}

impl Research {
    /// An alert goes on pulsing through the reports that repeat it.
    pub(super) fn told(before: Option<&Self>, report: Report, now: Moment) -> Self {
        let running = |unit: usize| before.and_then(|old| *old.alerts.get(unit)?);
        let alerts = report
            .units
            .iter()
            .enumerate()
            .map(|(i, unit)| {
                let alarm = unit.alarm(report.own)?;
                Some(
                    running(i)
                        .filter(|alert| alert.alarm == alarm)
                        .unwrap_or(Alert {
                            alarm,
                            pulse: Pulse::new(now, PULSE),
                        }),
                )
            })
            .collect();
        Self { report, alerts }
    }

    pub fn own(&self) -> Team {
        self.report.own
    }

    pub fn goal(&self) -> Goal {
        self.report.goal
    }

    pub fn units(&self) -> impl Iterator<Item = (&Unit, Option<Alert>)> {
        self.report.units.iter().zip(self.alerts.iter().copied())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::ms;
    use super::*;
    use crate::native::hud::read::testing::numbers;

    const UNIT: [f64; 9] = [1., 12.5, -40., 2., 0., 50.5, 2., 0., 1.];

    fn report(units: &[([f64; 9], f64)]) -> Vec<f64> {
        let mut values = vec![1., 30., 45., 100., units.len() as f64];
        values.extend(units.iter().flat_map(|(row, _)| row));
        values.extend(units.iter().map(|(_, left)| left));
        values
    }

    fn parse(values: &[f64]) -> Reply<Report> {
        Report::parse(&numbers(values))
    }

    #[test]
    fn a_report_is_read_whole_or_refused() {
        let good = parse(&report(&[(UNIT, 7000.), ([2.; 9], 0.)]));
        assert_eq!(good, Err(Fault::Argument), "2 is no flag");
        let good = parse(&report(&[(UNIT, 7000.)])).unwrap();
        assert_eq!((good.own, good.goal.get()), (Team::Second, 100));
        let [unit] = good.units[..] else {
            panic!("one unit")
        };
        assert_eq!(
            unit,
            Unit {
                id: 1,
                at: Spot { x: 12.5, y: -40. },
                owner: None,
                capture: Some(Capture {
                    team: Team::First,
                    part: 0.505
                }),
                inside: Inside::Only(Team::First),
                here: true,
                left: Some(Millis::new(7000)),
            }
        );
        assert_eq!(unit.letter(), Letter::B);
        assert!(parse(&report(&[])).unwrap().units.is_empty());

        let with = |at: usize, value: f64| {
            let mut values = report(&[(UNIT, 7000.)]);
            values[at] = value;
            parse(&values)
        };
        // A viewer without a team is sent as the first one's, never as 2.
        for (at, value) in [
            (0, 2.),
            (1, -1.),
            (3, 0.),
            (4, 0.),
            (4, 2.),
            (5, 0.5),
            (6, f64::NAN),
            (8, 3.),
            (9, 3.),
            (10, 100.1),
            (10, -1.),
            (11, -1.),
            (14, 0.5),
        ] {
            assert_eq!(with(at, value), Err(Fault::Argument), "#{at} {value}");
        }
        assert_eq!(
            parse(&report(&[(UNIT, 0.); 4])),
            Err(Fault::Argument),
            "a match has three at most"
        );
        let whole = report(&[(UNIT, 7000.)]);
        assert_eq!(parse(&whole[..14]), Err(Fault::Argument), "no time left");
        assert_eq!(parse(&whole[..4]), Err(Fault::Argument));
        assert_eq!(parse(&[&whole[..], &[0.]].concat()), Err(Fault::Argument));
    }

    #[test]
    fn a_ring_is_a_capture_under_way() {
        let mut unit = unit(&numbers(&UNIT).try_into().unwrap(), &Value::Number(0.)).unwrap();
        assert_eq!(unit.ring(), unit.capture);
        let capture = |part| {
            Some(Capture {
                team: Team::First,
                part,
            })
        };
        unit.capture = capture(0.);
        assert_eq!(unit.ring(), None);
        unit.capture = capture(1.);
        assert_eq!(unit.ring(), capture(1.));
        unit.owner = Some(Team::First);
        assert_eq!(unit.ring(), None, "held");
        // The enemy drains it: the owner's part, less every report.
        unit.capture = capture(0.75);
        assert_eq!(unit.ring(), capture(0.75));
    }

    #[test]
    fn an_alert_pulses_on_while_it_lasts_and_begins_anew_when_it_changes() {
        // Ours is the second team.
        let inside = |first: f64, second: f64, left: f64| {
            let mut row = UNIT;
            (row[6], row[7]) = (first, second);
            parse(&report(&[(row, left)])).unwrap()
        };
        let alert = |research: &Research| research.units().next().unwrap().1;
        let step = |before: &Research, report, at| Research::told(Some(before), report, ms(at));

        let taken = Research::told(None, inside(1., 0., 5000.), ms(100));
        assert_eq!(alert(&taken).unwrap().alarm, Alarm::EnemyTakes);
        let on = step(&taken, inside(2., 0., 4000.), 600);
        let alpha = |research, at| alert(research).unwrap().alpha(ms(at));
        assert_eq!(alpha(&on, 100), 1.);
        assert_eq!(alpha(&on, 600), 0.5);
        assert_eq!(alpha(&on, 1100), 0.);
        assert_eq!(alpha(&on, 1600), 0.5);
        assert_eq!(alpha(&on, 2100), 1.);

        let contested = step(&on, inside(1., 1., 0.), 1100);
        assert_eq!(alert(&contested).unwrap().alarm, Alarm::Contested);
        assert_eq!(alpha(&contested, 1100), 1.);

        // Our own capture and an enemy in a unit he holds need no alarm.
        assert_eq!(alert(&step(&contested, inside(0., 2., 5000.), 1200)), None);
        assert_eq!(alert(&step(&contested, inside(2., 0., 0.), 1200)), None);
        assert_eq!(alert(&step(&contested, inside(0., 0., 0.), 1200)), None);

        // A unit that was not in the last report has no pulse to go on with.
        let none = step(&contested, parse(&report(&[])).unwrap(), 1300);
        let again = step(&none, inside(1., 1., 0.), 1400);
        assert_eq!(alpha(&again, 1400), 1.);
    }
}
