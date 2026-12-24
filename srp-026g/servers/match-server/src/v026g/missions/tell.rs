//! What a mission shows its players on the panel of their HUD: the present goal with its pin, the time that is left, what they
//! can use, hints, what people say, and what an enemy does.
//!
//! Each player reads in his own language what somebody has translated, and the rest in English.
//!
//! **State, not a backlog.** A panel says its player's language when it is empty: at the start, after its game came back,
//! or after it has missed lines. It gets what it should show at that moment and nothing older: the goal, the time, what
//! its player can use where he looks, and the hint and the words that are just being given.
//!
//! A line is `<kind> <field> <field>...|<text>` ([`line`]).

#![forbid(unsafe_code)]

mod enemy;
mod line;
#[cfg(test)]
mod tests;
mod verdict;
mod words;

use std::collections::BTreeMap;
use std::time::Duration;

use mission::cast::Person;
use mission::map::Position;
use mission::story::Deed;
use mission::{Language, Name, Speaker, Spot, Text, Whereabouts};

use super::run::{Run, Use, World};
use enemy::News;
pub use enemy::{Does, Pauses};
use line::{Heard, Line, Pin, Prompt, Voice};
pub use verdict::VERDICT_SECONDS;
use words::{filled_in, reading_time};

/// A man who is further away, in metres, is heard by radio.
const HEARD_WITHIN: f64 = 20.0;

/// Where the story's people are in the match.
pub trait Around {
    /// The character's place in the match; None while he has no body.
    fn place_of(&self, character: &Name) -> Option<usize>;

    /// How far the player at this place is from the character, in metres; None while one of them has no body.
    fn distance(&self, player: usize, character: &Name) -> Option<f64>;

    /// How far the player at this place is from there, in metres; None while he has no body.
    fn away(&self, player: usize, from: Position) -> Option<f64>;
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
    hint: Option<Hint>,
    caption: Option<Caption>,
    pauses: Pauses,
    /// The panels have been told the verdict.
    has_told_the_end: bool,
}

/// The lines of state that a panel shows, and the language of its player. None: English.
struct Panel {
    language: Option<Language>,
    goal: String,
    prompt: String,
}

/// The hint that was given last.
struct Hint {
    text: Text,
    given: Duration,
}

/// What somebody is just saying.
struct Caption {
    speaker: Speaker,
    line: Text,
    since: Duration,
}

impl Teller {
    /// The panel of the player at this place says a line. When it says its language it is told all that it should show.
    pub fn hears(&mut self, from: usize, line: &str, moment: Moment) -> Vec<Told> {
        let Some(language) = said_language(line) else {
            return Vec::new();
        };
        let goal = goal_line(language, moment);
        let prompt = prompt_line(from, language, moment);
        let lines = [goal.clone(), time_line(moment), prompt.clone()];
        let lines = lines.into_iter().chain(self.hint_line(language, moment));
        let lines = lines.chain(self.caption_line(from, language, moment));
        let panel = Panel {
            language,
            goal,
            prompt,
        };
        self.panels.insert(from, panel);
        lines.map(|line| Told { to: from, line }).collect()
    }

    /// The player at this place has left the match. Whoever comes into it has a panel that must say its language first.
    pub fn leaves(&mut self, from: usize) {
        self.panels.remove(&from);
    }

    /// What the players have read of their enemies lately, so that they do not read it again.
    pub fn pauses(&self) -> &Pauses {
        &self.pauses
    }

    /// Goes on from the moment of this run, with these pauses, when nobody speaks and no hint is up. The panels show what they show: the
    /// next round tells each what of it is so no more.
    pub fn goes_on_from(&mut self, pauses: Pauses, run: &Run) {
        (self.hint, self.caption, self.pauses) = (None, None, pauses);
        // Told of the end if the story that is gone on from has ended: taken back before its end, it is told anew.
        self.has_told_the_end = run.state().end.is_some();
    }

    /// What the panels are told after a round of the story from which these deeds came.
    pub fn round(&mut self, deeds: &[Deed], moment: Moment) -> Vec<Told> {
        let mut told = self.changed_state(moment);
        for deed in deeds {
            match deed {
                // The verdict takes the hint's place: a hint of the round that ends the mission goes unsaid.
                Deed::Hint(_) if moment.run.state().end.is_some() => {}
                Deed::Hint(text) => {
                    self.hints(text, moment);
                    told.extend(self.to_each(|_, language| self.hint_line(language, moment)));
                }
                Deed::Say { speaker, line } => {
                    self.speaks(speaker, line, moment);
                    told.extend(
                        self.to_each(|to, language| self.caption_line(to, language, moment)),
                    );
                }
                Deed::Talk(_)
                | Deed::Bring { .. }
                | Deed::Wave { .. }
                | Deed::Order { .. }
                | Deed::Release(_) => {}
            }
        }
        told.extend(self.tells_the_end(moment));
        told
    }

    /// What the panels are told of these enemies.
    pub fn enemies(&mut self, done: &[Does], moment: Moment) -> Vec<Told> {
        let now = moment.run.state().time;
        let mut all = Vec::new();
        for does in done {
            let Some(news) = News::of(does, moment) else {
                continue;
            };
            let reads = |to| does.concerns(to, moment) && self.pauses.is_over(to, &news, now);
            let told = self.to_each(|to, language| reads(to).then(|| news.line(language, moment)));
            told.iter().for_each(|told| self.pauses.begin(told.to, &news, now));
            all.extend(told);
        }
        all
    }

    fn changed_state(&mut self, moment: Moment) -> Vec<Told> {
        let mut told = Vec::new();
        for (&to, panel) in &mut self.panels {
            let goal = goal_line(panel.language, moment);
            let prompt = prompt_line(to, panel.language, moment);
            let state = [(&mut panel.goal, goal), (&mut panel.prompt, prompt)];
            for (shown, line) in state {
                if *shown != line {
                    shown.clone_from(&line);
                    told.push(Told { to, line });
                }
            }
        }
        told
    }

    /// Once, at the round that ends the mission: the clock stands, and every panel reads how it ended, where its
    /// hint stands. A speaker's caption stands elsewhere and goes on.
    fn tells_the_end(&mut self, moment: Moment) -> Vec<Told> {
        if moment.run.state().end.is_none() || std::mem::replace(&mut self.has_told_the_end, true) {
            return Vec::new();
        }
        let mut told = self.to_each(|_, _| Some(time_line(moment)));
        told.extend(self.to_each(|_, language| self.hint_line(language, moment)));
        told
    }

    fn hints(&mut self, hint: &Text, moment: Moment) {
        self.hint = Some(Hint {
            text: hint.clone(),
            given: moment.run.state().time,
        });
    }

    /// The hint for as long as a player of this language can still read it; None once that time is over. Once the
    /// mission has ended, its verdict.
    fn hint_line(&self, language: Option<Language>, moment: Moment) -> Option<String> {
        if let Some(end) = &moment.run.state().end {
            let text = verdict::verdict(end, language, moment);
            return Some(Line::Hint { seconds: VERDICT_SECONDS, text }.to_string());
        }
        let hint = self.hint.as_ref()?;
        let text = filled_in(&hint.text, language, moment);
        let seconds = seconds_left(&text, hint.given, moment)?;
        Some(Line::Hint { seconds, text }.to_string())
    }

    fn speaks(&mut self, speaker: &Speaker, line: &Text, moment: Moment) {
        self.caption = Some(Caption {
            speaker: speaker.clone(),
            line: line.clone(),
            since: moment.run.state().time,
        });
    }

    fn to_each(&self, line: impl Fn(usize, Option<Language>) -> Option<String>) -> Vec<Told> {
        let told = self.panels.iter().filter_map(|(&to, panel)| {
            let line = line(to, panel.language)?;
            Some(Told { to, line })
        });
        told.collect()
    }

    /// What is just being said, as the player at this place hears and reads it; None while nobody speaks.
    fn caption_line(
        &self,
        to: usize,
        language: Option<Language>,
        moment: Moment,
    ) -> Option<String> {
        let caption = self.caption.as_ref()?;
        let words = filled_in(&caption.line, language, moment);
        let seconds = seconds_left(&words, caption.since, moment)?;
        let line = Line::Caption {
            seconds,
            voice: voice(&caption.speaker, to, language, moment),
            words: &words,
        };
        Some(line.to_string())
    }
}

/// How many seconds these words, shown since this time of the story, still have. None once their reading time is over.
fn seconds_left(words: &str, since: Duration, moment: Moment) -> Option<u64> {
    let until = since + Duration::from_secs(reading_time(words));
    let left = until.saturating_sub(moment.run.state().time);
    (!left.is_zero()).then(|| whole_seconds(left))
}

/// `L uk`: the panel is there and shows nothing yet, and its player reads Ukrainian. None: the line says no language.
/// Some(None): English, or a language into which no mission is translated.
fn said_language(line: &str) -> Option<Option<Language>> {
    let code = line.strip_prefix("L ")?;
    let is_code = code.len() == 2 && code.bytes().all(|b| b.is_ascii_lowercase());
    is_code.then(|| Language::of(code))
}

fn goal_line(language: Option<Language>, moment: Moment) -> String {
    let (mission, state) = (moment.run.mission(), moment.run.state());
    let Some(goal) = &mission.stages[&state.stage].goal else {
        return Line::NoGoal.to_string();
    };
    let objective = &goal.objective;
    let line = Line::Goal {
        task: mission.objectives.range(..objective).count(),
        pin: pin(goal.marker.as_ref(), moment),
        text: filled_in(&mission.objectives[objective].goal, language, moment),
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

fn prompt_line(to: usize, language: Option<Language>, moment: Moment) -> String {
    let offered = moment.offered.get(&to);
    let line = offered.and_then(|offered| {
        let word = match (offered.prompt, offered.spot) {
            (Some(text), _) => Prompt::Own(filled_in(text, language, moment)),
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
    let left = whole_seconds(limit.saturating_sub(state.time));
    Line::Time { left, stands: state.end.is_some() }.to_string()
}

fn voice(speaker: &Speaker, to: usize, language: Option<Language>, moment: Moment) -> Voice {
    let Speaker::Character(name) = speaker else {
        return Voice::NoBody;
    };
    let mission = moment.run.mission();
    let person = &mission.cast.character(name).person;
    let shown = &mission.shared.shown_names[&person.shown_name];
    let emblem = mission.shared.factions[&shown.faction].emblem.clone();
    let distance = moment.around.distance(to, name);
    Voice::Of {
        name: shown_name(person, language, moment),
        emblem,
        heard: if distance.is_some_and(|metres| metres <= HEARD_WITHIN) {
            Heard::Himself
        } else {
            Heard::ByRadio
        },
    }
}

fn shown_name(person: &Person, language: Option<Language>, moment: Moment) -> String {
    let names = &moment.run.mission().shared.shown_names;
    filled_in(&names[&person.shown_name].shown, language, moment)
}

/// Rounded up: a panel takes no parts of a second.
fn whole_seconds(time: Duration) -> u64 {
    time.as_secs() + u64::from(time.subsec_nanos() > 0)
}
