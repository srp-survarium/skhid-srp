//! What the lists allow in every single line, and is a slip in the mission as a whole.

mod ambushes;
mod answers;
mod bearings;
pub(crate) mod blasts;
mod calm;
mod carries;
mod cast;
mod clocks;
mod doors;
mod draws;
mod encounters;
mod facts;
mod home;
mod light;
mod lengths;
mod players;
mod limits;
mod meetings;
mod men;
mod needed;
mod pairs;
mod props;
mod returns;
mod reveals;
mod quiet;
mod ready;
mod rule;
mod staged;
mod stages;
mod tab;
mod targets;
mod parts;
mod teleport;
mod tasks;
#[cfg(test)]
mod tests;
mod together;
mod tongue;
mod translations;
mod traps;
mod treats;
mod trials;
mod unused;
mod uses;

pub use answers::AnswerSlip;
pub use bearings::BearingSlip;
pub use blasts::UnclearBlast;
pub use calm::CalmSlip;
pub use carries::CarrySlip;
pub use returns::ReturnSlip;
pub use reveals::RevealSlip;
pub use cast::CastSlip;
pub use ambushes::AmbushSlip;
pub use clocks::ClockSlip;
pub use light::LightSlip;
pub use doors::DoorSlip;
pub use encounters::EncounterSlip;
pub use facts::FactMisuse;
pub use home::HomeSlip;
pub use lengths::TooLongScene;
pub use players::PlayerSlip;
pub(crate) use lengths::forms as scene_forms;
pub(crate) use lengths::faults as lengths;
pub use limits::LimitSlip;
pub use needed::NeededSlip;
pub use props::IdleLies;
pub use quiet::QuietSlip;
pub use pairs::NotInTheHand;
pub use rule::RuleSlip;
pub use stages::StageSlip;
pub use staged::StagedSlip;
pub use tab::TabSlip;
pub use targets::TargetSlip;
pub use parts::PartSlip;
pub use teleport::TeleportSlip;

pub(crate) use teleport::slip as teleport_slip;
pub use tasks::TaskSlip;
pub use together::Clash;
pub use translations::TranslationSlip;
pub use traps::TrapSlip;
pub use treats::TreatSlip;
pub use trials::TrialSlip;
pub use uses::UseSlip;

use std::collections::BTreeSet;
use std::fmt;

use mission::{Language, Mission, Text};

use crate::condition::{Settled, Written};
use crate::files::{File, FileFault, Sources};
use crate::game::GameData;
use crate::kdl::Value;
use crate::lists::{Kind, Thing};
use crate::shown_text::{checked, forms};
pub(crate) use cast::without_bodies;
pub(crate) use doors::of_mission as doors_of_mission;
pub(crate) use men::Men;
use tongue::Tongue;

/// What breaks a rule.
#[derive(Clone, Debug, PartialEq)]
pub enum Breach {
    Settled(Settled),
    Ambush(AmbushSlip),
    Fact(FactMisuse),
    Prop(IdleLies),
    Quiet(QuietSlip),
    Pair(NotInTheHand),
    Bearing(BearingSlip),
    Light(LightSlip),
    Rule(RuleSlip),
    Stage(StageSlip),
    Staged(StagedSlip),
    Task(TaskSlip),
    Clash(Clash),
    Blast(UnclearBlast),
    Teleport(TeleportSlip),
    Part(PartSlip),
    Calm(CalmSlip),
    Carry(CarrySlip),
    Cast(CastSlip),
    Clock(ClockSlip),
    Door(DoorSlip),
    Encounter(EncounterSlip),
    Home(HomeSlip),
    Answer(AnswerSlip),
    Limit(LimitSlip),
    SceneLength(TooLongScene),
    Player(PlayerSlip),
    Return(ReturnSlip),
    Reveal(RevealSlip),
    Needed(NeededSlip),
    Tab(TabSlip),
    Target(TargetSlip),
    Use(UseSlip),
    Treat(TreatSlip),
    Trap(TrapSlip),
    Meeting(meetings::MeetingSlip),
    Translation(TranslationSlip),
    Trial(TrialSlip),
    /// What the screen holds in English and not in the lines of this language.
    InLanguage(Language, Box<Breach>),
    /// Letters in a line for players that the match screen's font does not have.
    NoLetters(Vec<char>),
    /// Something that is only there to be named, and that nothing names.
    Unused {
        thing: Thing,
        name: String,
    },
}

/// What is told of a mission that keeps the rules: what may yet leave it stuck.
pub(crate) fn warnings(sources: &Sources) -> Vec<FileFault> {
    let mut warnings = stages::warnings(sources);
    warnings.extend(teleport::warnings(sources));
    warnings.extend(encounters::warnings(sources));
    warnings.extend(meetings::warnings(sources));
    warnings.extend(parts::warnings(sources));
    warnings
}

/// Every breach in the mission and on its map, in the order of the files and their lines.
pub(crate) fn faults(sources: &Sources, game: &dyn GameData) -> Vec<FileFault> {
    let mut faults = facts::faults(sources);
    faults.extend(props::faults(sources));
    faults.extend(quiet::faults(sources));
    faults.extend(pairs::faults(sources));
    faults.extend(rule::faults(sources));
    faults.extend(ready::faults(sources));
    faults.extend(stages::faults(sources));
    faults.extend(staged::faults(sources));
    faults.extend(tasks::faults(sources));
    faults.extend(together::faults(sources));
    faults.extend(blasts::faults(sources));
    faults.extend(calm::faults(sources));
    faults.extend(carries::faults(sources));
    faults.extend(reveals::faults(sources));
    faults.extend(cast::faults(sources));
    faults.extend(needed::faults(sources));
    faults.extend(clocks::faults(sources));
    faults.extend(light::faults(sources));
    faults.extend(encounters::faults(sources));
    faults.extend(home::faults(sources));
    faults.extend(parts::faults(sources));
    faults.extend(Tongue::in_every(sources, |tongue| {
        let mut faults = answers::faults(sources, tongue);
        faults.extend(tab::faults(sources, game, tongue));
        faults
    }));
    faults.extend(trials::faults(sources));
    faults.extend(targets::faults(sources));
    faults.extend(uses::faults(sources));
    faults.extend(treats::faults(sources));
    faults.extend(traps::faults(sources));
    faults.extend(no_letters(sources, game));
    faults.extend(translations::faults(sources, game));
    faults.extend(unused::faults(sources));
    let men = Men::of(sources);
    faults.extend(calm::sites_against_men(sources, &men));
    faults.extend(limits::faults(sources));
    for file in sources.own_files() {
        for (line, text, written) in conditions(file) {
            let seen = sources.seen_from(file);
            let settled = Settled::of(text, &written, seen, sources.head(), &men);
            faults.extend(settled.map(|settled| file.fault(line, Breach::Settled(settled))));
        }
    }
    faults.sort_by(|one, other| (&one.file, one.fault.line).cmp(&(&other.file, other.fault.line)));
    faults
}

/// The breaches that show only once the mission is compiled.
pub(crate) fn of_the_compiled(sources: &Sources, mission: &Mission) -> Vec<FileFault> {
    let mut faults = ambushes::faults(sources, mission);
    faults.extend(players::faults(sources, mission));
    faults.extend(returns::faults(sources, mission));
    faults.extend(bearings::faults(sources, mission));
    faults
}

/// The lines for players that cannot be drawn.
fn no_letters(sources: &Sources, game: &dyn GameData) -> Vec<FileFault> {
    let mut faults = Vec::new();
    for file in sources.files() {
        for (line, text) in shown_texts(file) {
            faults.extend(
                lacks_letters(&forms(&text).concat(), game).map(|breach| file.fault(line, breach)),
            );
        }
    }
    faults
}

fn lacks_letters(shown: &str, game: &dyn GameData) -> Option<Breach> {
    let lacking: BTreeSet<char> = shown
        .chars()
        .filter(|letter| game.width(*letter).is_none())
        .collect();
    (!lacking.is_empty()).then(|| Breach::NoLetters(lacking.into_iter().collect()))
}

/// The lines in a file that players read, each with its place in it.
fn shown_texts(file: &File) -> impl Iterator<Item = (u32, Text)> {
    let values = file.checked.values.iter();
    values.filter_map(|held| match (held.kind, &held.value) {
        (Kind::Text { .. }, Value::Text(text)) => Some((held.line, checked(text))),
        _ => None,
    })
}

/// The conditions in a file, each with its line and as it is written.
fn conditions(file: &File) -> impl Iterator<Item = (u32, &str, Written)> {
    let values = file.checked.values.iter();
    values.filter_map(|held| match (held.kind, &held.value) {
        (Kind::Condition, Value::Text(text)) => {
            Some((held.line, text.as_str(), Written::checked(text)))
        }
        _ => None,
    })
}

impl fmt::Display for Breach {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Breach::Ambush(slip) => slip.fmt(f),
            Breach::Settled(settled) => settled.fmt(f),
            Breach::Fact(misuse) => misuse.fmt(f),
            Breach::Prop(slip) => slip.fmt(f),
            Breach::Quiet(slip) => slip.fmt(f),
            Breach::Home(slip) => slip.fmt(f),
            Breach::Pair(slip) => slip.fmt(f),
            Breach::Bearing(slip) => slip.fmt(f),
            Breach::Rule(slip) => slip.fmt(f),
            Breach::Stage(slip) => slip.fmt(f),
            Breach::Meeting(slip) => slip.fmt(f),
            Breach::Staged(slip) => slip.fmt(f),
            Breach::Task(slip) => slip.fmt(f),
            Breach::Clash(clash) => clash.fmt(f),
            Breach::Blast(slip) => slip.fmt(f),
            Breach::Teleport(slip) => slip.fmt(f),
            Breach::Part(slip) => slip.fmt(f),
            Breach::Calm(slip) => slip.fmt(f),
            Breach::Carry(slip) => slip.fmt(f),
            Breach::SceneLength(slip) => slip.fmt(f),
            Breach::Player(slip) => slip.fmt(f),
            Breach::Reveal(slip) => slip.fmt(f),
            Breach::Cast(slip) => slip.fmt(f),
            Breach::Return(slip) => slip.fmt(f),
            Breach::Clock(slip) => slip.fmt(f),
            Breach::Light(slip) => slip.fmt(f),
            Breach::Door(slip) => slip.fmt(f),
            Breach::Encounter(slip) => slip.fmt(f),
            Breach::Answer(slip) => slip.fmt(f),
            Breach::Limit(slip) => slip.fmt(f),
            Breach::Needed(slip) => slip.fmt(f),
            Breach::Tab(slip) => slip.fmt(f),
            Breach::Target(slip) => slip.fmt(f),
            Breach::Use(slip) => slip.fmt(f),
            Breach::Treat(slip) => slip.fmt(f),
            Breach::Trap(slip) => slip.fmt(f),
            Breach::Translation(slip) => slip.fmt(f),
            Breach::Trial(slip) => slip.fmt(f),
            Breach::InLanguage(language, breach) => {
                write!(f, "in the lines of {}: {breach}", language.code())
            }
            Breach::NoLetters(letters) => {
                let letters: Vec<String> =
                    letters.iter().map(|letter| format!("{letter:?}")).collect();
                write!(f, "the match screen's font has no {}", letters.join(", "))
            }
            Breach::Unused {
                thing: Thing(thing),
                name,
            } => write!(f, "nothing uses the {thing} '{name}'"),
        }
    }
}
