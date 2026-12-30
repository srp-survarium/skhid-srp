//! The modes without teams: Catch the Artifact, Arms Race and Free for All.
//! Every player is ranked for himself.
use super::values::{Goal, Millis, Places, Seconds, Span, goal};
use crate::Value;
use crate::native::hud::{
    ids::Place,
    maps::Spot,
    read::{at_most, exactly, uint},
};
use crate::ui::Moment;
use ui_model::{Fault, Reply};

/// The longest goal of Catch the Artifact, and the longest an artefact lies.
const MOST_SECONDS: u32 = 3600;
const MOST_ARTEFACTS: usize = 3;
/// Two kills with each of fifteen guns, one with the battery.
const LADDER: u32 = 31;

fn each_place<T: Copy + Default>(
    args: &[Value],
    read: impl Fn(&Value) -> Reply<T>,
) -> Reply<[T; Place::COUNT]> {
    let args = exactly::<{ Place::COUNT }>(args)?;
    let mut all = [T::default(); Place::COUNT];
    for (slot, value) in all.iter_mut().zip(args) {
        *slot = read(value)?;
    }
    Ok(all)
}

/// How long each place has held an artefact.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) struct Held([Seconds; Place::COUNT]);

impl Held {
    pub(super) fn parse(args: &[Value]) -> Reply<Self> {
        each_place(args, |value| Seconds::parse(value, MOST_SECONDS)).map(Self)
    }

    pub fn of(&self, place: Place) -> Seconds {
        self.0[usize::from(place.get())]
    }
}

/// Each place's kills that count for the ladder of guns.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) struct Ladder([u32; Place::COUNT]);

impl Ladder {
    pub(super) fn parse(args: &[Value]) -> Reply<Self> {
        each_place(args, |value| at_most(value, LADDER)).map(Self)
    }

    pub fn of(&self, place: Place) -> u32 {
        self.0[usize::from(place.get())]
    }
}

/// Free for All's kills. No part shows them: the ranking has them already.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Kills {
    pub own: u32,
    pub top: u32,
    pub goal: Goal,
}

impl Kills {
    pub(super) fn parse(args: &[Value]) -> Reply<Self> {
        let [own, top, to] = exactly(args)?;
        let top = uint(top)?;
        Ok(Self {
            own: at_most(own, top)?,
            top,
            goal: goal(to)?,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Lying {
    pub at: Spot,
    /// Until it returns elsewhere. Before play and once the match is
    /// decided none does.
    pub returns: Option<Span>,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Artefacts {
    pub lying: Vec<Lying>,
    pub carriers: Places,
}

impl Artefacts {
    /// The own and the longest held time and the goal, the lying ones'
    /// number and the time after which one returns; three numbers for each
    /// of three artefacts; the carried ones' number and three carriers.
    pub(super) fn parse(args: &[Value]) -> Reply<Self> {
        let [own, top, to, count, whole, rest @ ..] = exactly::<18>(args)?;
        // `catch_battery_held` has the held times of everyone.
        let to = goal(to)?.get();
        if to > MOST_SECONDS {
            return Err(Fault::Argument);
        }
        at_most(own, at_most(top, to)?)?;

        let returns = Millis::parse(whole)?;
        if returns > Millis::new(MOST_SECONDS * 1000) {
            return Err(Fault::Argument);
        }
        let (places, carried) = rest.split_at(3 * MOST_ARTEFACTS);
        let [carried, carriers @ ..] = carried else {
            return Err(Fault::Argument);
        };
        let count = at_most(count, MOST_ARTEFACTS as u32)? as usize;
        let carried = at_most(carried, (MOST_ARTEFACTS - count) as u32)? as usize;

        let mut lying = Vec::with_capacity(count);
        for (i, [x, y, left]) in places.as_chunks::<3>().0.iter().enumerate() {
            let (at, left) = (Spot::parse(x, y)?, Span::parse(left, whole)?);
            if i < count {
                lying.push(Lying {
                    at,
                    returns: (returns > Millis::default()).then_some(left),
                });
            } else if at != (Spot { x: 0., y: 0. }) || left.left() > Millis::default() {
                return Err(Fault::Argument);
            }
        }
        let mut all = Places::default();
        for (i, carrier) in carriers.iter().enumerate() {
            if i < carried {
                let place = Place::parse(carrier)?;
                if all.has(place) {
                    return Err(Fault::Argument);
                }
                all = all.with(place);
            } else if uint(carrier)? != 0 {
                return Err(Fault::Argument);
            }
        }
        Ok(Self {
            lying,
            carriers: all,
        })
    }
}

/// Where the artefacts of Catch the Artifact are. Their returns run on from
/// the report.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Field {
    artefacts: Artefacts,
    told: Moment,
}

impl Field {
    pub(super) fn told(artefacts: Artefacts, now: Moment) -> Self {
        Self {
            artefacts,
            told: now,
        }
    }

    pub fn lying(&self, now: Moment) -> impl Iterator<Item = Lying> {
        let gone = Millis::between(self.told, now);
        self.artefacts.lying.iter().map(move |lying| Lying {
            returns: lying.returns.map(|left| left.after(gone)),
            ..*lying
        })
    }

    /// Where they lie. That does not run on.
    pub fn spots(&self) -> impl Iterator<Item = Spot> {
        self.artefacts.lying.iter().map(|lying| lying.at)
    }

    pub fn carriers(&self) -> Places {
        self.artefacts.carriers
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::ms;
    use super::*;
    use crate::native::hud::read::testing::numbers;

    /// Two lie and place 7 carries one.
    const CATCH: [f64; 18] = [
        12., 40., 180., 2., 60_000., 10., -20., 45_500., -10., 5., 30_500., 0., 0., 0., 1., 7., 0.,
        0.,
    ];

    fn catch(changes: &[(usize, f64)]) -> Reply<Artefacts> {
        let mut values = CATCH;
        for &(at, value) in changes {
            values[at] = value;
        }
        Artefacts::parse(&numbers(&values))
    }

    #[test]
    fn the_artefacts_are_read_whole_or_refused() {
        let good = catch(&[]).unwrap();
        assert_eq!(good.lying.len(), 2);
        assert_eq!(good.lying[1].at, Spot { x: -10., y: 5. });
        assert!(good.carriers.has(Place::new(7).unwrap()));
        assert!(!good.carriers.has(Place::new(0).unwrap()));

        let none = [(4, 0.), (7, 0.), (10, 0.)];
        let still = catch(&none).unwrap();
        assert!(still.lying.iter().all(|lying| lying.returns.is_none()));

        for changes in [
            &[(0, 41.)][..],
            &[(1, 181.)],
            &[(2, 0.)],
            &[(2, 3601.)],
            &[(0, 0.5)],
            &[(3, 4.)],
            &[(3, 3.)],
            &[(4, 45_000.)],
            &[(4, 3_600_001.)],
            &[(5, f64::NAN)],
            // An artefact or a carrier past its count.
            &[(3, 1.)],
            &[(11, 1.)],
            &[(16, 3.)],
            &[(14, 2.)],
            &[(3, 1.), (8, 0.), (9, 0.), (10, 0.), (14, 2.), (16, 7.)],
            &[(15, 20.)],
        ] {
            assert_eq!(catch(changes), Err(Fault::Argument), "{changes:?}");
        }
        assert_eq!(
            Artefacts::parse(&numbers(&CATCH[..14])),
            Err(Fault::Argument)
        );
    }

    #[test]
    fn returns_run_on_from_the_report() {
        let field = Field::told(catch(&[]).unwrap(), ms(500));
        let left = |at| {
            field
                .lying(ms(at))
                .map(|lying| lying.returns.unwrap().left().get())
                .collect::<Vec<_>>()
        };
        assert_eq!(left(500), [45_500, 30_500]);
        assert_eq!(left(40_500), [5500, 0]);
    }

    #[test]
    fn a_ranking_has_every_place_and_nothing_past_its_domain() {
        let mut values = [0.; 20];
        values[19] = 31.;
        let last = Place::new(19).unwrap();
        assert_eq!(Ladder::parse(&numbers(&values)).unwrap().of(last), 31);
        let held = Held::parse(&numbers(&values)).unwrap();
        assert_eq!(held.of(last).short(), "0:31");
        values[19] = 32.;
        assert_eq!(Ladder::parse(&numbers(&values)), Err(Fault::Argument));
        assert!(Held::parse(&numbers(&values)).is_ok());
        values[19] = 3601.;
        assert_eq!(Held::parse(&numbers(&values)), Err(Fault::Argument));
        assert_eq!(Held::parse(&numbers(&values[..19])), Err(Fault::Argument));

        let kills = |values: &[f64]| Kills::parse(&numbers(values));
        assert!(kills(&[3., 7., 30.]).is_ok());
        assert_eq!(kills(&[8., 7., 30.]), Err(Fault::Argument));
        assert_eq!(kills(&[3., 7., 0.]), Err(Fault::Argument));
        assert_eq!(kills(&[3., 7.]), Err(Fault::Argument));
    }
}
