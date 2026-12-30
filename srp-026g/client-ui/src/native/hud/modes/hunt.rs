//! Artifact Hunt: one artefact to bring to the own base, in rounds. The
//! game tells the whole state at a change and once a second or so, and
//! every time in it runs on from there.
use super::round;
use super::values::{Goal, Heads, Millis, Points, Span, Standing, goal};
use crate::Value;
use crate::native::hud::{
    ids::{Place, Team},
    maps::Spot,
    read::{at_most, exactly, uint},
};
use crate::ui::Moment;
use ui_model::{Fault, Reply};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Artefact {
    /// The next one has not appeared.
    Nowhere,
    Lying {
        at: Spot,
        life: Span,
    },
    Carried {
        by: Place,
        team: Team,
        /// By the viewed player.
        viewed: bool,
    },
}

/// How the dead come back while a round is hunted.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Respawns {
    /// All together, wave after wave.
    Waves(Span),
    /// They do not: who is still in counts.
    SuddenDeath(Standing),
}

/// What follows a delivery.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum After {
    MatchEnd,
    Round,
    /// A round in sudden death.
    SuddenDeath,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Stage {
    BeforeStart,
    Hunt {
        artefact: Artefact,
        respawns: Respawns,
    },
    Delivered {
        left: Span,
        after: After,
    },
    /// The screen goes black before the next round. `sudden`: in sudden
    /// death already.
    Fade {
        left: Span,
        sudden: Option<Standing>,
    },
    /// Everyone waits at his spawn.
    Countdown {
        left: Span,
        sudden: Option<Standing>,
    },
    Over,
}

impl Stage {
    fn after(self, time: Millis) -> Self {
        match self {
            Self::Hunt {
                artefact: Artefact::Lying { at, life },
                respawns,
            } => Self::Hunt {
                artefact: Artefact::Lying {
                    at,
                    life: life.after(time),
                },
                respawns,
            },
            Self::Delivered { left, after } => Self::Delivered {
                left: left.after(time),
                after,
            },
            Self::Fade { left, sudden } => Self::Fade {
                left: left.after(time),
                sudden,
            },
            Self::Countdown { left, sudden } => Self::Countdown {
                left: left.after(time),
                sudden,
            },
            Self::Hunt { .. } | Self::BeforeStart | Self::Over => self,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Bases {
    pub own: Spot,
    pub enemy: Spot,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Report {
    /// The side shown as the own one: a viewer without a team sees the
    /// first team's.
    pub own: Team,
    pub points: Points,
    pub goal: Goal,
    pub stage: Stage,
    pub bases: Bases,
}

impl Report {
    pub(super) fn parse(args: &[Value]) -> Reply<Self> {
        let [
            own,
            first,
            second,
            to,
            phase,
            left,
            whole,
            after,
            clock_left,
            clock_whole,
            sudden,
            own_alive,
            own_total,
            enemy_alive,
            enemy_total,
            artefact,
            x,
            y,
            carrier,
            carrier_team,
            viewed,
            wave_left,
            wave_whole,
            bases,
            first_base,
            first_x,
            first_y,
            second_base,
            second_x,
            second_y,
        ] = exactly::<30>(args)?;
        let own = match uint(own)? {
            0 | 3 => Team::First,
            1 => Team::Second,
            _ => return Err(Fault::Argument),
        };
        let to = goal(to)?;
        let [own_points, enemy_points] =
            own.first_of([at_most(first, to.get())?, at_most(second, to.get())?]);
        // The match time comes as `set_match_time`'s text.
        Span::parse(clock_left, clock_whole)?;

        let left = Span::parse(left, whole)?;
        let standing = Standing {
            own: Heads::parse(own_alive, own_total)?,
            enemy: Heads::parse(enemy_alive, enemy_total)?,
        };
        let sudden = Sudden::parse(sudden, standing)?;
        let waves = Span::parse(wave_left, wave_whole)?;
        let waves = match (waves.left().get(), waves.whole().get()) {
            (0, 0) => None,
            (0, _) => return Err(Fault::Argument),
            _ => Some(waves),
        };
        let at = Spot::parse(x, y)?;
        let placed = at != (Spot { x: 0., y: 0. });
        let artefact = match (
            uint(artefact)?,
            uint(carrier)?,
            uint(carrier_team)?,
            uint(viewed)?,
        ) {
            (0, 255, 2, 0) if !placed => Artefact::Nowhere,
            (1, 255, 2, 0) => Artefact::Lying { at, life: left },
            (2, by, 0 | 1, viewed @ (0 | 1)) if !placed => Artefact::Carried {
                by: Place::new(by).ok_or(Fault::Argument)?,
                team: Team::one(carrier_team)?,
                viewed: viewed == 1,
            },
            _ => return Err(Fault::Argument),
        };
        let after = match uint(after)? {
            0 => None,
            1 => Some(After::MatchEnd),
            2 => Some(After::Round),
            _ => return Err(Fault::Argument),
        };
        let stage = match (uint(phase)?, artefact, after, sudden, waves) {
            (0, Artefact::Nowhere, None, Sudden::Off, None) => Stage::BeforeStart,
            (2, Artefact::Nowhere, None, sudden, waves)
            | (3 | 5, Artefact::Lying { .. }, None, sudden, waves)
            | (4, Artefact::Carried { .. }, None, sudden, waves) => Stage::Hunt {
                artefact,
                respawns: match (sudden, waves) {
                    (Sudden::Off, Some(waves)) => Respawns::Waves(waves),
                    (Sudden::On(standing), None) => Respawns::SuddenDeath(standing),
                    _ => return Err(Fault::Argument),
                },
            },
            (6, Artefact::Nowhere, Some(after), Sudden::Off, None) => {
                Stage::Delivered { left, after }
            }
            (6, Artefact::Nowhere, Some(After::Round), Sudden::Coming, None) => Stage::Delivered {
                left,
                after: After::SuddenDeath,
            },
            (7, Artefact::Nowhere, None, sudden, None) => Stage::Fade {
                left,
                sudden: sudden.on()?,
            },
            (8, Artefact::Nowhere, None, sudden, None) => Stage::Countdown {
                left,
                sudden: sudden.on()?,
            },
            (10, Artefact::Nowhere, None, Sudden::Off, None) => Stage::Over,
            _ => return Err(Fault::Argument),
        };
        if [uint(bases)?, uint(first_base)?, uint(second_base)?] != [2, 0, 1] {
            return Err(Fault::Argument);
        }
        let [own_base, enemy_base] = own.first_of([
            Spot::parse(first_x, first_y)?,
            Spot::parse(second_x, second_y)?,
        ]);
        Ok(Self {
            own,
            points: Points {
                own: own_points,
                enemy: enemy_points,
            },
            goal: to,
            stage,
            bases: Bases {
                own: own_base,
                enemy: enemy_base,
            },
        })
    }
}

/// Sudden death as it is sent, before it is known where the round is.
#[derive(Clone, Copy)]
enum Sudden {
    Off,
    Coming,
    On(Standing),
}

impl Sudden {
    /// Only sudden death counts who is still in.
    fn parse(value: &Value, standing: Standing) -> Reply<Self> {
        let nobody_counted = standing.own.alive == 0 && standing.enemy.alive == 0;
        match uint(value)? {
            0 if nobody_counted => Ok(Self::Off),
            1 if nobody_counted => Ok(Self::Coming),
            2 => Ok(Self::On(standing)),
            _ => Err(Fault::Argument),
        }
    }

    fn on(self) -> Reply<Option<Standing>> {
        match self {
            Self::Off => Ok(None),
            Self::On(standing) => Ok(Some(standing)),
            Self::Coming => Err(Fault::Argument),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Hunt {
    report: Report,
    told: Moment,
}

impl Hunt {
    pub(super) fn told(report: Report, now: Moment) -> Self {
        Self { report, told: now }
    }

    pub fn own(&self) -> Team {
        self.report.own
    }

    pub fn points(&self) -> Points {
        self.report.points
    }

    pub fn goal(&self) -> Goal {
        self.report.goal
    }

    pub fn bases(&self) -> Bases {
        self.report.bases
    }

    /// Where the round is, its time and a lying artefact's as they are now.
    pub fn stage(&self, now: Moment) -> Stage {
        self.report.stage.after(Millis::between(self.told, now))
    }

    fn artefact(&self) -> Artefact {
        match self.report.stage {
            Stage::Hunt { artefact, .. } => artefact,
            Stage::BeforeStart
            | Stage::Delivered { .. }
            | Stage::Fade { .. }
            | Stage::Countdown { .. }
            | Stage::Over => Artefact::Nowhere,
        }
    }

    /// Where the artefact lies, while it does.
    pub fn lying(&self) -> Option<Spot> {
        match self.artefact() {
            Artefact::Lying { at, .. } => Some(at),
            Artefact::Nowhere | Artefact::Carried { .. } => None,
        }
    }

    pub fn carrier(&self) -> Option<Place> {
        match self.artefact() {
            Artefact::Carried { by, .. } => Some(by),
            Artefact::Nowhere | Artefact::Lying { .. } => None,
        }
    }

    /// The viewed player has it.
    pub fn viewer_carries(&self) -> bool {
        matches!(self.artefact(), Artefact::Carried { viewed: true, .. })
    }

    /// Who is still in, while that decides the round.
    pub fn standing(&self) -> Option<Standing> {
        match self.report.stage {
            Stage::Hunt {
                respawns: Respawns::SuddenDeath(standing),
                ..
            } => Some(standing),
            Stage::Fade { sudden, .. } | Stage::Countdown { sudden, .. } => sudden,
            Stage::BeforeStart | Stage::Hunt { .. } | Stage::Delivered { .. } | Stage::Over => None,
        }
    }

    /// Sudden death is named from the delivery that brings it.
    pub fn names_sudden_death(&self) -> bool {
        self.standing().is_some()
            || matches!(
                self.report.stage,
                Stage::Delivered {
                    after: After::SuddenDeath,
                    ..
                }
            )
    }

    /// Until the next respawn wave. The waves follow one another until a
    /// report has none.
    pub fn wave(&self, now: Moment) -> Option<Millis> {
        let Stage::Hunt {
            respawns: Respawns::Waves(wave),
            ..
        } = self.report.stage
        else {
            return None;
        };
        let gone = Millis::between(self.told, now).get();
        let (left, whole) = (wave.left().get(), wave.whole().get());
        Some(Millis::new(match left.checked_sub(gone) {
            Some(left) if left > 0 => left,
            _ => whole - (gone - left) % whole,
        }))
    }

    pub(super) fn black(&self, now: Moment) -> f64 {
        match self.stage(now) {
            Stage::Fade { left, .. } => round::falling(left),
            Stage::Countdown { left, .. } => round::lifting(left),
            Stage::BeforeStart | Stage::Hunt { .. } | Stage::Delivered { .. } | Stage::Over => 0.,
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::tests::ms;
    use super::*;
    use crate::native::hud::read::testing::numbers;

    /// The sender's 30 values for a round in which none lies yet, with
    /// others in some places.
    pub fn values(changes: &[(usize, f64)]) -> Vec<f64> {
        let mut values = vec![
            0., 1., 2., 5., 2., 0., 0., 0., 512_000., 900_000., 0., 0., 5., 0., 4., 0., 0., 0.,
            255., 2., 0., 8600., 20_000., 2., 0., -60., 20., 1., 80., -60.,
        ];
        for &(at, value) in changes {
            values[at] = value;
        }
        values
    }

    /// No respawn wave comes.
    const STILL: [(usize, f64); 2] = [(21, 0.), (22, 0.)];

    fn parse(changes: &[(usize, f64)]) -> Reply<Report> {
        Report::parse(&numbers(&values(changes)))
    }

    fn still(changes: &[(usize, f64)]) -> Reply<Report> {
        parse(&[&STILL[..], changes].concat())
    }

    pub fn hunt(changes: &[(usize, f64)], at: u64) -> Hunt {
        Hunt::told(parse(changes).unwrap(), ms(at))
    }

    fn stopped(changes: &[(usize, f64)], at: u64) -> Hunt {
        Hunt::told(still(changes).unwrap(), ms(at))
    }

    #[test]
    fn each_stage_carries_what_the_sender_gives_it() {
        let waves = Respawns::Waves(Span::parse(&8600u32.into(), &20_000u32.into()).unwrap());
        let span = |left: u32, whole: u32| Span::parse(&left.into(), &whole.into()).unwrap();
        let stage = |changes: &[(usize, f64)]| parse(changes).unwrap().stage;
        assert_eq!(
            stage(&[]),
            Stage::Hunt {
                artefact: Artefact::Nowhere,
                respawns: waves
            }
        );
        let lying = [(5, 84_000.), (6, 120_000.), (15, 1.), (16, 25.), (17, -5.)];
        for phase in [3., 5.] {
            assert_eq!(
                stage(&[&[(4, phase)], &lying[..]].concat()),
                Stage::Hunt {
                    artefact: Artefact::Lying {
                        at: Spot { x: 25., y: -5. },
                        life: span(84_000, 120_000)
                    },
                    respawns: waves
                }
            );
        }
        assert_eq!(
            stage(&[(4, 4.), (15, 2.), (18, 12.), (19, 1.)]),
            Stage::Hunt {
                artefact: Artefact::Carried {
                    by: Place::new(12).unwrap(),
                    team: Team::Second,
                    viewed: false
                },
                respawns: waves
            }
        );
        let delivered = |after: f64, sudden: f64| {
            let time = [(4, 6.), (5, 2000.), (6, 3000.)];
            still(&[&time[..], &[(7, after), (10, sudden)]].concat())
        };
        for (after, sudden, means) in [
            (1., 0., After::MatchEnd),
            (2., 0., After::Round),
            (2., 1., After::SuddenDeath),
        ] {
            assert_eq!(
                delivered(after, sudden).unwrap().stage,
                Stage::Delivered {
                    left: span(2000, 3000),
                    after: means
                }
            );
        }
        // A match that ends has no sudden death to come, and a delivery in
        // sudden death ends it at once.
        for (after, sudden) in [(0., 0.), (1., 1.), (2., 2.), (3., 0.)] {
            assert_eq!(delivered(after, sudden), Err(Fault::Argument));
        }
        let standing = Standing {
            own: Heads { alive: 3, total: 5 },
            enemy: Heads { alive: 1, total: 4 },
        };
        let sudden = [
            (4, 8.),
            (5, 4000.),
            (6, 5000.),
            (10, 2.),
            (11, 3.),
            (13, 1.),
        ];
        assert_eq!(
            still(&sudden).unwrap().stage,
            Stage::Countdown {
                left: span(4000, 5000),
                sudden: Some(standing)
            }
        );
        assert_eq!(still(&[(4, 0.)]).unwrap().stage, Stage::BeforeStart);
        assert_eq!(still(&[(4, 10.)]).unwrap().stage, Stage::Over);
    }

    #[test]
    fn a_report_outside_the_contract_is_refused() {
        for changes in [
            &[(0, 2.)][..],
            &[(0, 4.)],
            &[(1, 6.)],
            &[(3, 0.)],
            &[(3, 1.)],
            &[(4, 1.)],
            &[(4, 9.)],
            &[(4, 2.5)],
            &[(5, 1.)],
            &[(5, -1.), (6, 1.)],
            &[(7, 2.)],
            &[(8, 900_001.)],
            &[(10, 1.)],
            &[(10, 3.)],
            &[(11, 1.)],
            &[(12, 21.)],
            &[(25, f64::INFINITY)],
            // The phase and the artefact, the carrier and his team, must agree.
            &[(4, 3.)],
            &[(4, 4.)],
            &[(15, 1.)],
            &[(15, 3.)],
            // Only one that lies has a place.
            &[(16, 25.)],
            &[(4, 4.), (15, 2.), (17, 25.), (18, 12.), (19, 1.)],
            &[(18, 4.)],
            &[(19, 1.)],
            &[(20, 1.)],
            &[(4, 4.), (15, 2.), (18, 20.), (19, 1.)],
            &[(4, 4.), (15, 2.), (18, 255.), (19, 2.)],
            &[(4, 4.), (15, 2.), (18, 3.), (19, 1.), (20, 2.)],
            // A wave comes in every hunt out of sudden death and in no other.
            &STILL,
            &[(21, 0.)],
            &[(21, 20_001.)],
            &[(10, 2.)],
            &[(4, 10.)],
            &[(23, 1.)],
            &[(24, 1.)],
            &[(27, 0.)],
        ] {
            assert_eq!(parse(changes), Err(Fault::Argument), "{changes:?}");
        }
        let whole = numbers(&values(&[]));
        assert!(Report::parse(&whole).is_ok());
        assert_eq!(Report::parse(&whole[..29]), Err(Fault::Argument));
        assert_eq!(
            Report::parse(&[&whole[..], &whole[..3]].concat()),
            Err(Fault::Argument)
        );
    }

    #[test]
    fn a_side_is_the_viewers_and_the_first_teams_without_one() {
        let sides = |own: f64| {
            let report = parse(&[(0, own)]).unwrap();
            (report.points, report.bases.own.x)
        };
        let first = (Points { own: 1, enemy: 2 }, -60.);
        assert_eq!(sides(0.), first);
        assert_eq!(sides(3.), first);
        assert_eq!(sides(1.), (Points { own: 2, enemy: 1 }, 80.));
    }

    #[test]
    fn times_run_on_from_the_report_and_the_waves_follow_one_another() {
        let hunt = hunt(&[], 1000);
        let wave = |at| hunt.wave(ms(at)).unwrap().get();
        assert_eq!(wave(1000), 8600);
        assert_eq!(wave(9599), 1);
        assert_eq!(wave(9600), 20_000);
        assert_eq!(wave(29_599), 1);
        assert_eq!(wave(29_600), 20_000);

        let lying = [(4, 3.), (5, 400.), (6, 1000.), (15, 1.)];
        let lying = self::hunt(&lying, 1000);
        let left = |at| match lying.stage(ms(at)) {
            Stage::Hunt {
                artefact: Artefact::Lying { life, .. },
                ..
            } => (life.left().get(), life.part_left()),
            stage => panic!("{stage:?}"),
        };
        assert_eq!(left(1000), (400, 0.4));
        assert_eq!(left(1300), (100, 0.1));
        assert_eq!(left(9000), (0, 0.));

        let sudden = stopped(&[(10, 2.), (11, 5.), (13, 4.)], 0);
        assert_eq!(sudden.wave(ms(0)), None);
        assert!(sudden.standing().is_some() && sudden.names_sudden_death());
        let coming = [(4, 6.), (7, 2.), (10, 1.)];
        let coming = stopped(&coming, 0);
        assert!(coming.standing().is_none() && coming.names_sudden_death());
        assert!(!hunt.names_sudden_death());
    }

    #[test]
    fn the_screen_is_black_between_two_rounds() {
        let black = |phase: f64, left: f64, whole: f64, at: u64| {
            stopped(&[(4, phase), (5, left), (6, whole)], 1000).black(ms(at))
        };
        assert_eq!(black(7., 1000., 1000., 1000), 0.);
        assert_eq!(black(7., 1000., 1000., 1500), 0.5);
        assert_eq!(black(7., 1000., 1000., 2000), 1.);
        assert_eq!(black(7., 250., 1000., 1000), 0.84375);
        assert_eq!(black(7., 0., 0., 1000), 1.);
        // It lifts with the time gone of the countdown, not from its report.
        assert_eq!(black(8., 5000., 5000., 1000), 1.);
        assert_eq!(black(8., 5000., 5000., 1250), 0.5);
        assert_eq!(black(8., 4750., 5000., 1000), 0.5);
        assert_eq!(black(8., 4000., 5000., 1000), 0.);
        assert_eq!(hunt(&[], 0).black(ms(0)), 0.);
    }
}
