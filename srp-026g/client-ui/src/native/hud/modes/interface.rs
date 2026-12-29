//! Who holds the interface's visibility: the player with the key that hides
//! it, or a mode that forces it hidden for the match. Then only what the
//! player asks for shows.
use super::values::{exactly, flag, uint};
use crate::Value;
use ui_model::{Fault, Reply};

/// A faction of Faction Wars.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Faction {
    Scavengers,
    BlackMarket,
    Renaissance,
    Border,
}

impl Faction {
    const ALL: [Self; 4] = [
        Self::Scavengers,
        Self::BlackMarket,
        Self::Renaissance,
        Self::Border,
    ];

    fn parse(value: &Value) -> Reply<Self> {
        match uint(value)? {
            1 => Ok(Self::Scavengers),
            2 => Ok(Self::BlackMarket),
            3 => Ok(Self::Renaissance),
            4 => Ok(Self::Border),
            _ => Err(Fault::Argument),
        }
    }

    /// The dictionary's key of its name.
    pub fn key(self) -> &'static str {
        match self {
            Self::Scavengers => "st_srp_hud_scavengers_faction",
            Self::BlackMarket => "st_srp_hud_black_market_faction",
            Self::Renaissance => "st_srp_hud_renaissance_faction",
            Self::Border => "st_srp_hud_border_faction",
        }
    }

    /// The match gives its players kits named by their faction's key. The
    /// first kit's name says the own side.
    pub fn of_kit(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|faction| faction.key() == name)
    }
}

/// The factions of the two teams, never the same.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Factions([Faction; 2]);

impl Factions {
    pub(super) fn parse(args: &[Value]) -> Reply<Self> {
        let [first, second] = exactly(args)?;
        let both = [Faction::parse(first)?, Faction::parse(second)?];
        if both[0] == both[1] {
            return Err(Fault::Argument);
        }
        Ok(Self(both))
    }

    /// Who the own faction fights.
    pub fn against(self, own: Faction) -> Option<Faction> {
        match self.0 {
            [first, second] if first == own => Some(second),
            [first, second] if second == own => Some(first),
            _ => None,
        }
    }
}

/// What the game says of the interface at a match's first frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Force {
    /// Every mode without a forced interface.
    Free,
    Blackout,
    FactionWars,
}

impl Force {
    pub(super) fn parse(args: &[Value]) -> Reply<Self> {
        match args {
            [forced] => Ok(if flag(forced)? {
                Self::Blackout
            } else {
                Self::Free
            }),
            [Value::Bool(true), Value::Bool(true)] => Ok(Self::FactionWars),
            _ => Err(Fault::Argument),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Interface {
    Player {
        hidden: bool,
    },
    Blackout,
    /// Its factions follow the word that forces it. A recording made before
    /// they were sent has none.
    FactionWars(Option<Factions>),
}

impl Interface {
    /// The key does nothing while a mode holds the interface.
    pub(super) fn key(self, hidden: bool) -> Self {
        match self {
            Self::Player { .. } => Self::Player { hidden },
            Self::Blackout | Self::FactionWars(_) => self,
        }
    }

    pub(super) fn force(self, force: Force) -> Self {
        match force {
            Force::Free => Self::Player { hidden: false },
            Force::Blackout => Self::Blackout,
            Force::FactionWars => Self::FactionWars(None),
        }
    }

    pub(super) fn factions(self, factions: Factions) -> Reply<Self> {
        match self {
            Self::FactionWars(_) => Ok(Self::FactionWars(Some(factions))),
            Self::Player { .. } | Self::Blackout => Err(Fault::Target),
        }
    }

    pub fn forced(self) -> bool {
        !matches!(self, Self::Player { .. })
    }

    /// No ally is on the maps of Faction Wars but the player himself.
    pub fn hides_allies(self) -> bool {
        matches!(self, Self::FactionWars(_))
    }

    /// What heads the Tab list's columns, ours first, instead of the teams'
    /// names: both factions or neither. The kits can come after the match's
    /// factions, so the own one is asked each time.
    pub fn headers(self, own: Option<Faction>) -> Option<[Faction; 2]> {
        let Self::FactionWars(Some(factions)) = self else {
            return None;
        };
        let own = own?;
        Some([own, factions.against(own)?])
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::numbers;
    use super::*;

    #[test]
    fn only_the_three_words_of_the_sender_are_taken() {
        let force = |flags: &[bool]| {
            let args: Vec<_> = flags.iter().map(|&flag| Value::Bool(flag)).collect();
            Force::parse(&args)
        };
        assert_eq!(force(&[false]), Ok(Force::Free));
        assert_eq!(force(&[true]), Ok(Force::Blackout));
        assert_eq!(force(&[true, true]), Ok(Force::FactionWars));
        for flags in [
            &[][..],
            &[false, false],
            &[true, false],
            &[false, true],
            &[true, true, true],
        ] {
            assert_eq!(force(flags), Err(Fault::Argument), "{flags:?}");
        }
        assert_eq!(Force::parse(&numbers(&[1.])), Err(Fault::Argument));

        let factions = |values: &[f64]| Factions::parse(&numbers(values));
        assert!(factions(&[4., 1.]).is_ok());
        for values in [&[0., 1.][..], &[1., 5.], &[2., 2.], &[1.], &[1., 2., 3.]] {
            assert_eq!(factions(values), Err(Fault::Argument), "{values:?}");
        }
    }

    #[test]
    fn a_mode_takes_the_interface_from_the_key_and_gives_it_back_shown() {
        let hidden = Interface::Player { hidden: false }.key(true);
        assert_eq!(hidden, Interface::Player { hidden: true });
        for force in [Force::Blackout, Force::FactionWars] {
            let forced = hidden.force(force);
            assert!(forced.forced());
            assert_eq!(forced.key(false), forced);
            assert_eq!(
                forced.force(Force::Free),
                Interface::Player { hidden: false }
            );
        }
        assert!(!hidden.force(Force::Blackout).hides_allies());
    }

    #[test]
    fn factions_head_the_list_together_or_not_at_all() {
        use Faction::{Border, Renaissance, Scavengers};
        let factions = Factions([Renaissance, Scavengers]);
        let forced = Interface::Blackout.force(Force::FactionWars);
        assert_eq!(forced.headers(Some(Scavengers)), None, "not told yet");
        let war = forced.factions(factions).unwrap();
        assert_eq!(
            war.headers(Some(Scavengers)),
            Some([Scavengers, Renaissance])
        );
        assert_eq!(
            war.headers(Some(Renaissance)),
            Some([Renaissance, Scavengers])
        );
        assert_eq!(war.headers(Some(Border)), None);
        assert_eq!(war.headers(None), None, "a player's own kits");
        // The next match's factions are its own.
        assert_eq!(war.force(Force::FactionWars), Interface::FactionWars(None));
        assert_eq!(Interface::Blackout.factions(factions), Err(Fault::Target));

        assert_eq!(Faction::of_kit("st_srp_hud_border_faction"), Some(Border));
        assert_eq!(Faction::of_kit("Sniper"), None);
    }
}
