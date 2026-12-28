//! How enemies treat a friend of the players in a way of his own: by his profile at first, and as a step sets it.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use mission::Name;
use mission::shared::{Fight, Heeds};

use super::Breach;
use super::draws::Draws;
use crate::files::{FileFault, Sources};
use crate::forms::{EventKind, StepKind};
use crate::read::{Given, Mention};
use crate::shared;

/// What only a friend of the players has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Unnoticed,
    ChosenLast,
}

/// A step that changes nothing, or a man whom enemies cannot treat so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreatSlip {
    /// Somebody with this profile, which has the setting, is no friend.
    ProfileOfAFriend {
        profile: Name,
        setting: Setting,
    },
    NoSetting,
    /// Somebody with this profile, which says what he heeds, is no friend.
    ProfileThatHeeds {
        profile: Name,
    },
    /// The character is no friend.
    NoFriend {
        character: Name,
    },
    /// It turns this on as he takes this thing, and whoever carries one has neither.
    AsHeTakes {
        character: Name,
        setting: Setting,
        thing: Name,
    },
}

impl Setting {
    const ALL: [Setting; 2] = [Setting::Unnoticed, Setting::ChosenLast];

    /// As a step and a profile say it.
    fn key(self) -> &'static str {
        match self {
            Setting::Unnoticed => "unnoticed",
            Setting::ChosenLast => "chosen-last",
        }
    }

    fn is_on(self, fight: &Fight) -> bool {
        match self {
            Setting::Unnoticed => fight.unnoticed,
            Setting::ChosenLast => fight.chosen_last,
        }
    }
}

/// Everything that names a character in a list of people: his own name, his group's and his side's.
struct Friend([Name; 3]);

impl Friend {
    /// None: he is no friend of the players.
    fn of(sources: &Sources, character: &Name) -> Option<Friend> {
        let mut groups = sources.groups().map(|(_, group)| group);
        let own = groups.find(|group| {
            let mut people = group.block().all("character");
            people.any(|line| line.one::<Name>("id") == *character)
        })?;
        let side: Name = own.one("side");
        let is_friend = sources.is_players_side(&side);
        is_friend.then(|| Friend([character.clone(), own.one("id"), side]))
    }

    fn is_among(&self, people: &[Mention], draws: Draws) -> bool {
        let Friend(names) = self;
        let mut people = people.iter();
        people.any(|Mention(who)| {
            let meant = draws.names(who);
            names.iter().any(|name| meant.contains(name.as_str()))
        })
    }
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = of_profiles(sources);
    for file in sources.own_files() {
        let lines = file.checked.lines().deep();
        let mut fault = |step: Given, slip: Option<TreatSlip>| {
            let line = step.node.line;
            faults.extend(slip.map(|slip| file.fault(line, Breach::Treat(slip))));
        };
        for step in treats(&lines) {
            fault(step, of_step(sources, step));
        }
        for rule in lines.iter().filter(|line| line.word() == "on") {
            for step in treats(&rule.block().deep()) {
                fault(step, as_he_takes(sources, rule.event(), step));
            }
        }
    }
    faults
}

/// The people who are no friends, and whose profile says that enemies treat them so.
fn of_profiles(sources: &Sources) -> Vec<FileFault> {
    let profiles = shared::profiles(&mut sources.definitions());
    let settings: BTreeMap<_, _> = profiles
        .iter()
        .map(|(name, profile)| {
            let own = Setting::ALL.into_iter();
            let own = own.filter(|setting| setting.is_on(&profile.fight));
            (name, own.collect::<Vec<_>>())
        })
        .collect();
    let heeding: BTreeSet<&Name> =
        profiles.iter().filter(|(_, profile)| profile.heeds != Heeds::default()).map(|(name, _)| name).collect();
    let mut faults = Vec::new();
    let groups = sources.groups();
    for (file, group) in groups.filter(|(_, group)| !sources.is_players_side(&group.one("side"))) {
        for line in group.block().in_order(&["character", "characters", "mix"]) {
            let profile: Name = line.one("profile");
            // A profile that is refused by itself is not here, and it has been told.
            let own = settings.get(&profile).into_iter().flatten();
            if heeding.contains(&profile) {
                let slip = TreatSlip::ProfileThatHeeds { profile: profile.clone() };
                faults.push(file.fault(line.node.line, Breach::Treat(slip)));
            }
            faults.extend(own.map(|setting| {
                let slip = TreatSlip::ProfileOfAFriend {
                    profile: profile.clone(),
                    setting: *setting,
                };
                file.fault(line.node.line, Breach::Treat(slip))
            }));
        }
    }
    faults
}

fn treats<'a>(lines: &[Given<'a>]) -> Vec<Given<'a>> {
    let steps = lines.iter().copied();
    let treats = steps.filter(|line| line.step() == Some(StepKind::Treat));
    treats.collect()
}

fn of_step(sources: &Sources, step: Given) -> Option<TreatSlip> {
    let character: Name = step.one("c");
    if Friend::of(sources, &character).is_none() {
        return Some(TreatSlip::NoFriend { character });
    }
    let has_one = Setting::ALL.iter().any(|setting| step.has(setting.key()));
    (!has_one).then_some(TreatSlip::NoSetting)
}

/// The `step` of a rule on this `event`, if that is the taking of a thing by the same man.
fn as_he_takes(sources: &Sources, event: Given, step: Given) -> Option<TreatSlip> {
    if EventKind::of(event.word()) != Some(EventKind::Taken) {
        return None;
    }
    let mut settings = Setting::ALL.into_iter();
    let setting = settings.find(|setting| step.flag(setting.key()))?;
    let character: Name = step.one("c");
    let friend = Friend::of(sources, &character)?;
    let thing: Name = event.one("taken");
    let takers = match event.at_most_one::<Mention>("who") {
        Some(who) => vec![who],
        None => {
            let carriers = sources.thing(&thing).at_most_one("carriers");
            carriers.unwrap_or_default()
        }
    };
    let draws = Draws(&sources.head().variants);
    friend
        .is_among(&takers, draws)
        .then_some(TreatSlip::AsHeTakes {
            character,
            setting,
            thing,
        })
}

impl fmt::Display for TreatSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TreatSlip::ProfileOfAFriend { profile, setting } => {
                match setting {
                    Setting::Unnoticed => write!(f, "calm enemies do not notice a '{profile}'"),
                    Setting::ChosenLast => write!(f, "enemies pick a '{profile}' last"),
                }?;
                f.write_str(": only a friend of the players may be one")
            }
            TreatSlip::ProfileThatHeeds { profile } => {
                write!(f, "'{profile}' says what he heeds: only a friend of the players does so, an enemy has his alarm")
            }
            TreatSlip::NoSetting => {
                f.write_str("'treat' changes nothing: it needs unnoticed= or chosen-last=")
            }
            TreatSlip::NoFriend { character } => write!(
                f,
                "'{character}' is no friend of the players, and enemies treat nobody else in a way of their own"
            ),
            TreatSlip::AsHeTakes {
                character,
                setting,
                thing,
            } => write!(
                f,
                "{}=#true as '{character}' takes '{thing}': whoever carries a thing is noticed and aimed at as a player is (say who=humans if a player takes it)",
                setting.key()
            ),
        }
    }
}
