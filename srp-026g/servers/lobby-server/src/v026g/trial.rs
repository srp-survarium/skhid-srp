//! The confirmed-view trial's switch (`docs/notes/confirmed-view-trial.md`): which matches the lobby
//! makes with the trial's view, and its two numbers. One setting, read once at start:
//!
//! | `SRP_CONFIRMED_VIEW` | the matches made with the confirmed view |
//! |---|---|
//! | unset, empty or `off` | none: every match is today's, byte for byte |
//! | `rooms <cap ms> <forward %> <name>[,<name>...]` | a private room's, whose owner is one of the named accounts when its match is made |
//! | `everywhere <cap ms> <forward %>` | every match the lobby makes |
//!
//! The cap is 1 to 150 ms, the forward share 0 to 100 (`rewind::View`). A setting srp cannot read
//! stops it at start, with what it expected. Turning it back off is the setting alone: a match keeps
//! the view it was made with (its static info, a late joiner's and a replay's alike), the next one
//! is made with the setting in force.
//!
//! A private room is one a player made (with a PIN, with bots or both); its owner is its first member
//! (`session::v026g::rooms::Room::owner`). The room window has no tick box for it yet: naming the
//! accounts here is the trial's first form, which needs no change of the lobby movie.

use std::fmt;

use rewind::{Cap, Forward, Rule, View};

/// The setting's name.
pub const ENV: &str = "SRP_CONFIRMED_VIEW";

/// Which matches the lobby makes with the trial's view ([`Trial::view`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Trial {
    /// None: every match is today's.
    #[default]
    Off,
    /// The matches of private rooms owned by `owners` (account names, lower case).
    PrivateRooms { rule: Rule, owners: Vec<String> },
    /// Every match: open rooms', private rooms', against bots, clans'.
    Everywhere { rule: Rule },
}

impl Trial {
    /// The setting's value ([`ENV`]), or why it is not one.
    pub fn parse(value: &str) -> Result<Self, String> {
        let words: Vec<&str> = value.split_whitespace().collect();
        let rule = |cap: &str, forward: &str| -> Result<Rule, String> {
            let cap = cap
                .parse::<u8>()
                .ok()
                .and_then(Cap::new)
                .ok_or_else(|| format!("{ENV}: the cap is `{cap}`; it must be 1 to {} ms", Cap::MAX.age().ms()))?;
            let forward = forward
                .parse::<u8>()
                .ok()
                .and_then(Forward::new)
                .ok_or_else(|| format!("{ENV}: the forward share is `{forward}`; it must be 0 to 100 %"))?;
            Ok(Rule { cap, forward })
        };
        match words.as_slice() {
            [] | ["off"] => Ok(Self::Off),
            ["everywhere", cap, forward] => Ok(Self::Everywhere { rule: rule(cap, forward)? }),
            ["rooms", cap, forward, names @ ..] => {
                let rule = rule(cap, forward)?;
                let mut owners: Vec<String> = names
                    .concat()
                    .split(',')
                    .filter(|name| !name.is_empty())
                    .map(str::to_lowercase)
                    .collect();
                owners.sort();
                owners.dedup();
                if owners.is_empty() {
                    return Err(format!("{ENV}: `rooms` names no account whose private rooms play the trial"));
                }
                Ok(Self::PrivateRooms { rule, owners })
            }
            _ => Err(format!(
                "{ENV} is `{value}`; it must be `off`, `rooms <cap ms> <forward %> <name>[,<name>...]` or \
                 `everywhere <cap ms> <forward %>`"
            )),
        }
    }

    /// What the environment asks for: [`Trial::Off`] when the setting is not there.
    pub fn from_env() -> Result<Self, String> {
        std::env::var(ENV).map_or(Ok(Self::Off), |value| Self::parse(&value))
    }

    /// The view of a match to be made. `private_owner`: the name of the account that owns the
    /// private room it is made for; none for any other match.
    pub fn view(&self, private_owner: Option<&str>) -> View {
        match self {
            Self::Off => View::Present,
            Self::Everywhere { rule } => View::Confirmed(*rule),
            Self::PrivateRooms { rule, owners } => match private_owner {
                Some(owner) if owners.iter().any(|named| named == &owner.to_lowercase()) => View::Confirmed(*rule),
                _ => View::Present,
            },
        }
    }
}

impl fmt::Display for Trial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let numbers = |rule: &Rule| format!("cap {} ms, forward {} %", rule.cap.age().ms(), rule.forward.percent());
        match self {
            Self::Off => f.write_str("off: every match shows the other players as before"),
            Self::PrivateRooms { rule, owners } => {
                write!(f, "on for the private rooms of {} ({})", owners.join(", "), numbers(rule))
            }
            Self::Everywhere { rule } => write!(f, "on for every match ({})", numbers(rule)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(cap: u8, forward: u8) -> Rule {
        Rule { cap: Cap::new(cap).unwrap(), forward: Forward::new(forward).unwrap() }
    }

    #[test]
    fn the_setting_is_off_unless_it_names_its_matches() {
        assert_eq!(Trial::parse(""), Ok(Trial::Off));
        assert_eq!(Trial::parse(" off "), Ok(Trial::Off));
        assert_eq!(Trial::parse("everywhere 150 100"), Ok(Trial::Everywhere { rule: rule(150, 100) }));
        assert_eq!(
            Trial::parse("rooms 90 0 Alice, bob,alice"),
            Ok(Trial::PrivateRooms { rule: rule(90, 0), owners: vec!["alice".into(), "bob".into()] })
        );
    }

    #[test]
    fn a_setting_it_cannot_read_says_what_it_expected() {
        for (value, says) in [
            ("on", "it must be `off`"),
            ("everywhere 150", "it must be `off`"),
            ("everywhere 150 100 extra", "it must be `off`"),
            ("everywhere 0 100", "1 to 150 ms"),
            ("everywhere 151 100", "1 to 150 ms"),
            ("everywhere 300 100", "1 to 150 ms"),
            ("everywhere 150 101", "0 to 100 %"),
            ("everywhere -1 50", "1 to 150 ms"),
            ("rooms 150 100", "names no account"),
            ("rooms 150 100 ,", "names no account"),
        ] {
            let error = Trial::parse(value).unwrap_err();
            assert!(error.starts_with(ENV) && error.contains(says), "{value}: {error}");
        }
    }

    #[test]
    fn a_match_plays_the_trial_only_as_the_setting_names_it() {
        let named = Trial::parse("rooms 150 100 Alice").unwrap();
        assert_eq!(named.view(Some("ALICE")), View::Confirmed(rule(150, 100)));
        assert_eq!(named.view(Some("bob")), View::Present);
        assert_eq!(named.view(None), View::Present, "an open room's, against bots, a clan's");
        let everywhere = Trial::parse("everywhere 60 100").unwrap();
        assert_eq!(everywhere.view(None), View::Confirmed(rule(60, 100)));
        assert_eq!(everywhere.view(Some("bob")), View::Confirmed(rule(60, 100)));
        assert_eq!(Trial::Off.view(Some("alice")), View::Present);
    }
}
