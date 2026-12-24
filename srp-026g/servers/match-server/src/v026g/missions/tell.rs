//! What a mission shows its players on the panel of their HUD: the present goal with its pin, the time that is left, what they
//! can use, hints, and what people say.
//!
//! **State, not a backlog.** A panel says its player's language when it is empty: at the start, after its game came back,
//! or after it has missed lines. It gets what it should show at that moment and nothing older: the goal, the time, what
//! its player can use where he looks, and the words that somebody is just saying.
//!
//! A line is `<kind> <field> <field>...|<text>` ([`line`]).

#![forbid(unsafe_code)]

mod line;
pub mod talk;
#[cfg(test)]
mod tests;
mod words;

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use mission::story::Deed;
use mission::{Name, Speaker, Spot, Text, Whereabouts};

use super::run::{Run, Use, World};
use line::{Heard, Line, Pin, Prompt, Voice};
pub(super) use words::{filled, reading_time};

/// A man who is further away, in metres, is heard by radio.
pub(super) const HEARD_WITHIN: f64 = 20.0;

/// Where the story's people are in the match.
pub trait Around {
    /// The character's place in the match; None while he has no body.
    fn place_of(&self, character: &Name) -> Option<usize>;

    /// How far the player at this place is from the character, in metres; None while one of them has no body.
    fn distance(&self, player: usize, character: &Name) -> Option<f64>;
}

/// The story, and the match around it, at this moment.
#[derive(Clone, Copy)]
pub struct Moment<'a> {
    pub run: &'a Run,
    pub world: &'a dyn World,
    pub around: &'a dyn Around,
    /// What the players at these places could use now ([`super::watch::offered`]).
    pub offered: &'a BTreeMap<usize, Use<'a>>,
}

/// A line for the panel of the player at this place in the match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub to: usize,
    pub line: String,
}

#[derive(Default)]
pub struct Teller {
    /// Only a panel that has said its language is told anything.
    panels: BTreeMap<usize, Panel>,
    caption: Option<Caption>,
    /// The players in a talk: its words are all that they are shown of speech.
    talking: BTreeSet<usize>,
}

/// The lines of state that a panel shows.
struct Panel {
    goal: String,
    prompt: String,
}

/// What somebody is just saying.
struct Caption {
    speaker: Speaker,
    words: String,
    until: Duration,
}

impl Teller {
    /// The panel of the player at this place says a line. When it says its language it is told all that it should show.
    pub fn hears(&mut self, from: usize, line: &str, moment: Moment) -> Vec<Told> {
        if !says_language(line) {
            return Vec::new();
        }
        let goal = goal_line(moment);
        let prompt = prompt_line(from, moment);
        let lines = [goal.clone(), time_line(moment), prompt.clone()];
        let lines = lines.into_iter().chain(self.caption_line(from, moment));
        self.panels.insert(from, Panel { goal, prompt });
        lines.map(|line| Told { to: from, line }).collect()
    }

    /// Whether the player at this place has a panel that can be told something.
    pub fn has_panel(&self, place: usize) -> bool {
        self.panels.contains_key(&place)
    }

    pub fn talks_with(&mut self, places: BTreeSet<usize>) {
        self.talking = places;
    }

    /// The player at this place has left the match. Whoever comes into it has a panel that must say its language first.
    pub fn leaves(&mut self, from: usize) {
        self.panels.remove(&from);
    }

    /// What the panels are told after a round of the story from which these deeds came.
    pub fn round(&mut self, deeds: &[Deed], moment: Moment) -> Vec<Told> {
        let mut told = self.changed_state(moment);
        for deed in deeds {
            match deed {
                Deed::Hint(text) => {
                    let text = filled(text, moment);
                    let seconds = reading_time(&text);
                    let line = Line::Hint { seconds, text }.to_string();
                    told.extend(self.to_each(|_| Some(line.clone())));
                }
                Deed::Say { speaker, line } => {
                    self.speaks(speaker, line, moment);
                    told.extend(self.to_each(|to| self.caption_line(to, moment)));
                }
                // The talk itself shows what it has ([`super::scenes`]).
                Deed::Talk(_)
                | Deed::Bring { .. }
                | Deed::Wave { .. }
                | Deed::Order { .. }
                | Deed::Release(_) => {}
            }
        }
        told
    }

    fn changed_state(&mut self, moment: Moment) -> Vec<Told> {
        let goal = goal_line(moment);
        let mut told = Vec::new();
        for (&to, panel) in &mut self.panels {
            let prompt = prompt_line(to, moment);
            let state = [(&mut panel.goal, goal.clone()), (&mut panel.prompt, prompt)];
            for (shown, line) in state {
                if *shown != line {
                    shown.clone_from(&line);
                    told.push(Told { to, line });
                }
            }
        }
        told
    }

    fn speaks(&mut self, speaker: &Speaker, line: &Text, moment: Moment) {
        let words = filled(line, moment);
        let until = moment.run.state().time + Duration::from_secs(reading_time(&words));
        let speaker = speaker.clone();
        self.caption = Some(Caption {
            speaker,
            words,
            until,
        });
    }

    fn to_each(&self, line: impl Fn(usize) -> Option<String>) -> Vec<Told> {
        let told = self.panels.keys().filter_map(|to| {
            let (to, line) = (*to, line(*to)?);
            Some(Told { to, line })
        });
        told.collect()
    }

    /// What is just being said, as the player at this place hears it; None while nobody speaks.
    fn caption_line(&self, to: usize, moment: Moment) -> Option<String> {
        let caption = self.caption.as_ref().filter(|_| !self.talking.contains(&to))?;
        let left = caption.until.saturating_sub(moment.run.state().time);
        if left.is_zero() {
            return None;
        }
        let line = Line::Caption {
            seconds: whole_seconds(left),
            voice: voice(&caption.speaker, to, moment),
            words: &caption.words,
        };
        Some(line.to_string())
    }
}

/// `L uk`: the panel is there and shows nothing yet, and its player reads Ukrainian.
pub(super) fn says_language(line: &str) -> bool {
    let language = line.strip_prefix("L ");
    language.is_some_and(|word| word.len() == 2 && word.bytes().all(|b| b.is_ascii_lowercase()))
}

fn goal_line(moment: Moment) -> String {
    let (mission, state) = (moment.run.mission(), moment.run.state());
    let Some(goal) = &mission.stages[&state.stage].goal else {
        return Line::NoGoal.to_string();
    };
    let objective = &goal.objective;
    let line = Line::Goal {
        task: mission.objectives.range(..objective).count(),
        pin: pin(goal.marker.as_ref(), moment),
        text: filled(&mission.objectives[objective].goal, moment),
    };
    line.to_string()
}

fn pin(marker: Option<&Whereabouts>, moment: Moment) -> Pin {
    let map = &moment.run.mission().map;
    let point = |point: &Name| Pin::At(map.points[point].position);
    match marker {
        Some(Whereabouts::At(Spot::Point(name))) => point(name),
        Some(Whereabouts::At(Spot::Crate(name))) => point(&map.crates[name]),
        Some(Whereabouts::At(Spot::Character(name))) => {
            let place = moment.around.place_of(name);
            place.map_or(Pin::Nowhere, Pin::On)
        }
        // No compiled mission has a thing yet.
        Some(Whereabouts::At(Spot::Thing(_)) | Whereabouts::NearestHuman) | None => Pin::Nowhere,
    }
}

fn prompt_line(to: usize, moment: Moment) -> String {
    let offered = moment.offered.get(&to);
    let line = offered.and_then(|offered| {
        let word = match (offered.prompt, offered.spot) {
            (Some(text), _) => Prompt::Own(filled(text, moment)),
            (None, Spot::Character(_)) => Prompt::Talk,
            (None, Spot::Point(_) | Spot::Crate(_) | Spot::Thing(_)) => return None,
        };
        let hold = offered.hold.map(|hold| whole_seconds(hold.duration()));
        Some(Line::Prompt { word, hold })
    });
    line.unwrap_or(Line::NoPrompt).to_string()
}

fn time_line(moment: Moment) -> String {
    let (mission, state) = (moment.run.mission(), moment.run.state());
    let limit = mission.head.time_limit.duration();
    let left = limit.saturating_sub(state.time);
    Line::Time(whole_seconds(left)).to_string()
}

fn voice(speaker: &Speaker, to: usize, moment: Moment) -> Voice {
    let Speaker::Character(name) = speaker else {
        return Voice::NoBody;
    };
    let (shown, emblem) = shown(name, moment);
    let distance = moment.around.distance(to, name);
    Voice::Of {
        name: filled(&shown, moment),
        emblem,
        heard: if distance.is_some_and(|metres| metres <= HEARD_WITHIN) {
            Heard::Himself
        } else {
            Heard::ByRadio
        },
    }
}

/// The name under which a character is seen, and the emblem of the faction that it is of.
fn shown(character: &Name, moment: Moment) -> (Text, Option<String>) {
    let mission = moment.run.mission();
    let shown = &mission.cast.character(character).person.shown_name;
    let shown = &mission.shared.shown_names[shown];
    let emblem = mission.shared.factions[&shown.faction].emblem.clone();
    (shown.shown.clone(), emblem)
}

/// Rounded up: a panel takes no parts of a second.
fn whole_seconds(time: Duration) -> u64 {
    time.as_secs() + u64::from(time.subsec_nanos() > 0)
}
