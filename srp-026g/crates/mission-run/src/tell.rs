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

pub mod asked;
mod dictionary;
mod enemy;
mod friend;
mod goal;
mod line;
mod named;
mod notes;
mod pins;
pub(super) mod ready;
mod report;
mod standing;
pub(crate) mod spoken;
mod strikes;
mod things;
pub mod talk;
mod tasks;
mod thing;
pub mod vote;
#[cfg(test)]
mod tests;
mod verdict;
mod waits;
mod words;

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use mission::cast::Person;
use mission::map::Position;
use mission::motions::UNTIE_WORK;
use mission::story::{Deed, PlayersPart};
use mission::things::Found;
use mission::words::{Bark, Relation};
use mission::{Language, Name, Speaker, Spot, Text};
use survarium::v026g::lobby::{MissionFacts, panel_language};

use super::carried::Things;
use super::doors::Turn;
use super::in_play::foes::pause;
use super::run::{Run, Said, UseDoes, World};
use super::speech::EARSHOT;
use super::watch::Offer;
use super::word::Friend;
use dictionary::game_word;
use enemy::News;
pub use enemy::MATES_WITHIN;
pub use enemy::{Does, Pauses};
use goal::{ShownGoal, goal_line};
use line::{Deed as Doing, Heard, Line, Prompt, Voice};
use named::{friend_at_the_key, named_line};
use pins::{no_pins, pins_line};
use standing::{Calls, Shown};
use thing::thing_line;
use things::{circles_line, no_circles};
pub use verdict::VERDICT_SECONDS;
use waits::friend_line;
pub(super) use words::{filled_in, reading_time, time_to_read};

/// A man who is further away, in metres, is heard by radio.
pub(super) const HEARD_WITHIN: f64 = 20.0;
/// And a low voice no further than this, not even by radio.
pub(super) const LOW_WITHIN: f64 = 8.0;

/// The keys of the game's words for what is found: what the use of a stash and of a document is called, what is read when a
/// stash is found, with a place for how many are and one for how many there are, and when a key is, with a place for its
/// name.
const SEARCH_A_STASH: &str = "st_srp_hud_stash_search";
const SEARCH_PAPERS: &str = "st_srp_hud_mission_search_papers";
const STASH_FOUND: &str = "st_srp_hud_stash_found";
const KEY_FOUND: &str = "st_srp_hud_mission_found";

/// So long it is read that something is found.
const FOUND_FOR: Duration = Duration::from_secs(3);

/// Where the story's people are in the match.
pub trait Around {
    /// The character's place in the match; None while he has no body.
    fn place_of(&self, character: &Name) -> Option<usize>;

    /// How far the player at this place is from the character, in metres; None while one of them has no body.
    fn distance(&self, player: usize, character: &Name) -> Option<f64>;

    /// How far the player at this place is from there, in metres; None while he has no body.
    fn away(&self, player: usize, from: Position) -> Option<f64>;

    /// How high over the map's zero the feet of the player at this place are, in metres; None while he has no body,
    /// or where it is not known.
    fn height(&self, _player: usize) -> Option<f64> {
        None
    }

    /// Whether a living foe of the players who knows or suspects that somebody is there stands within so many metres.
    fn is_foe_alarmed_within(&self, from: Position, metres: f64) -> bool;

    /// Whether any living foe of the players stands within so many metres, calm or not.
    fn is_foe_within(&self, from: Position, metres: f64) -> bool;
}

/// The story, and the match around it, at this moment.
#[derive(Clone, Copy)]
pub struct Moment<'a> {
    pub run: &'a Run,
    pub world: &'a dyn World,
    pub around: &'a dyn Around,
    /// What the players at these places could use now ([`super::watch::offered`]).
    pub offered: &'a BTreeMap<usize, Offer<'a>>,
    /// Those who go with the players.
    pub friends: &'a BTreeMap<Name, Friend>,
    pub things: &'a Things,
    /// The things with lives at which a man works, each with the time that his work still takes.
    pub at_work: &'a [(Name, Duration)],
    /// Who of the mission's people works at which of them, by his number in the cast's list.
    pub workers: &'a [(Name, usize)],
    /// Those of them who are calling for help by radio: on the way to it or at it.
    pub calling: &'a [usize],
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
    /// When each enemy last called a line of his remarks, and how much it mattered.
    foes_called: BTreeMap<Name, (Duration, u8)>,
    pauses: Pauses,
    /// Of each short line that a friend can say in several ways, the way that comes next.
    ways: BTreeMap<Bark, usize>,
    /// The panels have been told the verdict.
    has_told_the_end: bool,
    /// The calls for help that have been told of, and go on.
    calls: Calls,
    /// The players in a talk: its words are all that they are shown of speech.
    talking: BTreeSet<usize>,
    /// The documents that were found, in the order of finding.
    found: Vec<Name>,
    /// The recordings that the games are to play, since this was last asked.
    spoken: Vec<Told>,
}

/// The lines of state that a panel shows, and the language of its player. None: English.
struct Panel {
    language: Option<Language>,
    goal: Option<ShownGoal>,
    /// The small line about a thing with lives.
    thing: String,
    /// The pins beside the goal's.
    pins: String,
    /// The circles to search in.
    circles: String,
    /// Tab's rows of the tasks.
    rows: Vec<String>,
    /// Tab's notes, the oldest first.
    notes: Vec<notes::Listed>,
    /// The line of the keys that the squad holds.
    keys: String,
    prompt: String,
    /// The mission's time runs: the squad has set out.
    has_set_out: bool,
    /// The places of the mission's named friends and neutrals.
    named: String,
    /// The places of the friends who are left behind for this player.
    behind: BTreeSet<usize>,
    /// The deeds that stand in the line with the dart.
    breaking: Shown,
    calling: Shown,
    /// The friend who waits, or comes, by a player's word.
    friend: String,
    /// What the player would be shown of the mission if his part ended now.
    facts: MissionFacts,
}

/// The hint that was given last.
struct Hint {
    says: Says,
    given: Duration,
}

enum Says {
    /// A line of the mission's.
    Told(Text),
    /// So many of the mission's stashes are found.
    Stashes { found: usize, of: usize },
    /// The squad has this key.
    Key(Text),
}

/// What somebody is just saying.
struct Caption {
    by: SpokenBy,
    line: Text,
    since: Duration,
    /// None: everybody hears it.
    heard_by: Option<BTreeSet<usize>>,
    /// Said in a low voice.
    low: bool,
    /// An enemy's remark, with how much it matters and whether it goes over his radio.
    foe: Option<(u8, bool)>,
}

impl Caption {
    /// From how far its speaker is heard himself, in metres: an enemy's shout carries further than talk.
    fn reach(&self) -> f64 {
        match self.foe {
            Some((_, false)) => f64::from(EARSHOT),
            Some((_, true)) | None => HEARD_WITHIN,
        }
    }
}

enum SpokenBy {
    /// It is a line of the story's.
    Story(Speaker),
    /// One of the mission's people, by his number in its list, who stood there.
    Man(usize, Position),
}

impl Teller {
    /// The panel of the player at this place says a line. When it says its language it is told all that it should show.
    pub fn hears(&mut self, from: usize, line: &str, moment: Moment) -> Vec<Told> {
        let Some(language) = said_language(line) else {
            return Vec::new();
        };
        let goal = ShownGoal::of(language, moment);
        let prompt = prompt_line(from, language, moment);
        let friend = friend_line(from, language, moment);
        let mut behind = BTreeSet::new();
        let named = named_line(from, &mut behind, moment);
        let mut breaking = Shown::nothing(Doing::Breaking);
        let breaks = standing::breaking(from, language, &mut breaking, moment);
        let mut calling = Shown::nothing(Doing::Calling);
        let calls = self.calls.line(from, language, &mut calling, moment);
        let pins = pins_line(language, moment);
        let circles = circles_line(language, moment);
        // A panel that shows nothing yet has no such row, and knows of no named man. Who the named are goes first: what
        // follows may be of them.
        let nobody = Line::Named { friends: Vec::new(), neutrals: Vec::new(), behind: Vec::new(), near: Vec::new() };
        let friends = (named != nobody.to_string()).then(|| named.clone());
        let row = (friend != Line::NoFriend.to_string()).then(|| friend.clone());
        let beside = (pins != no_pins()).then(|| pins.clone());
        let around = (circles != no_circles()).then(|| circles.clone());
        let thing = thing_line(language, moment);
        let small = (thing != Line::NoThing.to_string()).then(|| thing.clone());
        let listed = tasks::listed(language, moment);
        let rows = task_lines(&listed);
        let notes = notes::listed(language, &self.found, moment);
        let keys = notes::keys_line(language, moment);
        let held = (keys != Line::Keys(Vec::new()).to_string()).then(|| keys.clone());
        let facts = report::facts(language, moment, &listed);
        let goal_row = goal_line(goal.as_ref(), moment.run.state().time);
        let lines = friends.into_iter().chain([goal_row, time_line(moment), prompt.clone()]).chain(row);
        let lines = lines.chain(beside).chain(around).chain(small).chain(breaks).chain(calls).chain(rows.clone());
        let written: Vec<String> = notes.iter().map(|note| note.line.clone()).collect();
        let lines = lines.chain(written).chain(held);
        let lines = lines.chain(self.hint_line(language, moment));
        let lines = lines.chain(self.caption_line(from, language, moment));
        let panel = Panel {
            language,
            goal,
            thing,
            pins,
            circles,
            rows,
            notes,
            keys,
            prompt,
            has_set_out: moment.run.state().has_set_out(),
            named,
            behind,
            breaking,
            calling,
            friend,
            facts,
        };
        self.panels.insert(from, panel);
        lines.map(|line| Told { to: from, line }).collect()
    }

    /// What the player at this place would be shown of the mission if his part ended now; None without a panel.
    pub fn facts(&self, place: usize) -> Option<&MissionFacts> {
        Some(&self.panels.get(&place)?.facts)
    }

    /// Every panel that can be told something, with the language of its player.
    pub fn readers(&self) -> BTreeMap<usize, Option<Language>> {
        let panels = self.panels.iter();
        panels.map(|(place, panel)| (*place, panel.language)).collect()
    }

    pub fn talks_with(&mut self, places: BTreeSet<usize>) {
        self.talking = places;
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
        // The story's time goes back with it.
        self.foes_called.clear();
        // Told of the end if the story that is gone on from has ended: taken back before its end, it is told anew.
        self.has_told_the_end = run.state().end.is_some();
    }

    /// What the panels are told after a round of the story from which these deeds came.
    /// `near`: of these lines of the deeds, each with who says it, only those near him hear.
    pub fn round(&mut self, deeds: &[Deed], near: &[(Speaker, Text)], moment: Moment) -> Vec<Told> {
        let mut told = self.changed_state(moment);
        for deed in deeds {
            match deed {
                // The verdict takes the hint's place: a hint of the round that ends the mission goes unsaid.
                Deed::Hint(_) if moment.run.state().end.is_some() => {}
                Deed::Hint(text) => {
                    self.hints(text, moment);
                    told.extend(self.to_each(|_, language| self.hint_line(language, moment)));
                }
                Deed::Say { speaker, line, gesture: _, shares: _, low } => {
                    let is_near_only = near.iter().any(|(by, said)| by == speaker && said == line);
                    self.speaks(speaker, line, *low, moment);
                    if *low {
                        self.heard_within(LOW_WITHIN, moment);
                    } else if is_near_only {
                        self.heard_within(HEARD_WITHIN, moment);
                    }
                    self.plays_the_caption(moment);
                    told.extend(
                        self.to_each(|to, language| self.caption_line(to, language, moment)),
                    );
                }
                // The talk itself shows what it has ([`super::scenes`]).
                // They are heard and seen, and no panel says anything of them.
                Deed::Talk(_)
                | Deed::Sound { .. }
                | Deed::SoundOff { .. }
                | Deed::Blast { .. }
                | Deed::Gesture { .. }
                | Deed::Face { .. }
                | Deed::Act { .. }
                | Deed::Pose { .. }
                | Deed::Pair(_)
                | Deed::Pastime { .. }
                | Deed::PastimeFree(_)
                | Deed::Bring { .. }
                | Deed::Teleport { .. }
                | Deed::Wave { .. }
                | Deed::Order { .. }
                | Deed::Release(_)
                | Deed::Go { .. }
                | Deed::Dismiss(_)
                | Deed::EndFight
                | Deed::Spring(_)
                | Deed::Alarm(_)
                | Deed::Door { .. }
                | Deed::Music { .. }
                | Deed::MusicOff { .. }
                | Deed::Light { .. }
                | Deed::NightVision(_)
                | Deed::Goggles { .. }
                | Deed::Wear { .. } => {}
            }
        }
        told.extend(self.tells_the_end(moment));
        told
    }

    /// What the panels are told of what these people have done: what an enemy does is read as news, what a friend says as his words.
    pub fn people(&mut self, done: &[Does], moment: Moment) -> Vec<Told> {
        let now = moment.run.state().time;
        let mut all = Vec::new();
        for does in done {
            all.extend(self.friend_says(does, moment));
            let Some(news) = News::of(does, moment) else {
                continue;
            };
            let reads = |to| does.concerns(to, moment) && self.pauses.is_over(to, &news.repeated, now);
            // A call that the server sees go on stands for as long as it does, for those who would read the short line.
            let stands = does.what == Bark::CallsHelp && moment.calling.contains(&does.man);
            let told = self.to_each(|to, language| reads(to).then(|| news.line(language, moment)));
            told.iter().for_each(|told| self.pauses.begin(told.to, &news.repeated, now));
            if stands {
                self.calls.begin(does, told.iter().map(|told| told.to));
                for (&to, panel) in &mut self.panels {
                    let line = self.calls.line(to, panel.language, &mut panel.calling, moment);
                    all.extend(line.map(|line| Told { to, line }));
                }
            } else {
                all.extend(told);
            }
        }
        all
    }

    fn changed_state(&mut self, moment: Moment) -> Vec<Told> {
        self.calls.ends(moment);
        let mut told = Vec::new();
        for (&to, panel) in &mut self.panels {
            let goal = ShownGoal::of(panel.language, moment);
            let goal_news = (panel.goal != goal).then(|| goal_line(goal.as_ref(), moment.run.state().time));
            panel.goal = goal;
            // Who the named friends are goes first: what follows may be of them.
            let news = [
                changed(&mut panel.named, named_line(to, &mut panel.behind, moment)),
                goal_news,
                changed(&mut panel.thing, thing_line(panel.language, moment)),
                changed(&mut panel.pins, pins_line(panel.language, moment)),
                changed(&mut panel.circles, circles_line(panel.language, moment)),
                changed(&mut panel.prompt, prompt_line(to, panel.language, moment)),
                changed(&mut panel.friend, friend_line(to, panel.language, moment)),
                standing::breaking(to, panel.language, &mut panel.breaking, moment),
                self.calls.line(to, panel.language, &mut panel.calling, moment),
            ];
            told.extend(news.into_iter().flatten().map(|line| Told { to, line }));
            // From then on the panel counts the time down by itself.
            let has_set_out = moment.run.state().has_set_out();
            if std::mem::replace(&mut panel.has_set_out, has_set_out) != has_set_out {
                told.push(Told { to, line: time_line(moment) });
            }
            let listed = tasks::listed(panel.language, moment);
            let rows = task_lines(&listed);
            // A task is never taken away, so a row that is new or has changed is all there is to tell.
            let news = rows.iter().filter(|row| !panel.rows.contains(row));
            told.extend(news.map(|line| Told { to, line: line.clone() }));
            panel.rows = rows;
            let notes = notes::listed(panel.language, &self.found, moment);
            let gone = panel.notes.iter().filter(|shown| notes.iter().all(|note| note.number != shown.number));
            let gone = gone.map(|note| Line::NoNote(note.number).to_string());
            let new = notes.iter().filter(|note| !panel.notes.contains(note)).map(|note| note.line.clone());
            let keys = changed(&mut panel.keys, notes::keys_line(panel.language, moment));
            told.extend(gone.chain(new).chain(keys).map(|line| Told { to, line }));
            panel.notes = notes;
            panel.facts = report::facts(panel.language, moment, &listed);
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

    /// What every panel is told in the round in which the player at the place `by` finds something. A stash or a key is
    /// read where the hint stands (a hint of the story's that comes in the same round takes its place); a note goes to
    /// Tab, and each panel is told whether it was its own player who found it.
    pub fn finds(&mut self, thing: &Name, by: Option<usize>, moment: Moment) -> Vec<Told> {
        if matches!(moment.run.mission().finds[thing].what, Found::Document { .. }) {
            // Found anew after a restart, it is the newest again.
            self.found.retain(|found| found != thing);
            self.found.push(thing.clone());
        }
        if moment.run.state().end.is_some() {
            return Vec::new();
        }
        let says = match &moment.run.mission().finds[thing].what {
            Found::Stash { .. } => {
                let found = moment.run.stashes().filter(|&(_, is_found)| is_found).count();
                Says::Stashes { found, of: moment.run.stashes().count() }
            }
            Found::Key(named) => Says::Key(named.title.clone()),
            Found::Document { .. } => return self.tells_of_a_note(thing, by, moment),
        };
        self.hint = Some(Hint { says, given: moment.run.state().time });
        self.to_each(|_, language| self.hint_line(language, moment))
    }

    /// The note's line, before the news that it was found: the panel shows what it has.
    fn tells_of_a_note(&mut self, thing: &Name, by: Option<usize>, moment: Moment) -> Vec<Told> {
        let number = notes::number(thing, moment);
        let mut told = Vec::new();
        for (&to, panel) in &mut self.panels {
            panel.notes = notes::listed(panel.language, &self.found, moment);
            let note = panel.notes.iter().find(|note| note.number == number).map(|note| note.line.clone());
            let news = Line::NoteFound { number, own: by == Some(to) }.to_string();
            told.extend(note.into_iter().chain([news]).map(|line| Told { to, line }));
        }
        told
    }

    fn hints(&mut self, hint: &Text, moment: Moment) {
        self.hint = Some(Hint {
            says: Says::Told(hint.clone()),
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
        let (text, seconds) = match &hint.says {
            Says::Told(line) => {
                let text = filled_in(line, language, moment);
                let seconds = seconds_left(&text, hint.given, moment)?;
                (text, seconds)
            }
            Says::Stashes { found, of } => {
                let words = game_word(language, STASH_FOUND);
                let text = words.replace("%1$s", &found.to_string()).replace("%2$s", &of.to_string());
                (text, seconds_until(hint.given + FOUND_FOR, moment)?)
            }
            Says::Key(title) => {
                let text = game_word(language, KEY_FOUND).replace("%1$s", &filled_in(title, language, moment));
                (text, seconds_until(hint.given + FOUND_FOR, moment)?)
            }
        };
        Some(Line::Hint { seconds, text }.to_string())
    }

    /// Whether a line that an enemy's does not give way to is still being read.
    pub fn is_speaking(&self, moment: Moment) -> bool {
        self.read_now(moment).is_some_and(|caption| caption.foe.is_none())
    }

    /// The caption that is still being read.
    fn read_now(&self, moment: Moment) -> Option<&Caption> {
        self.caption.as_ref().filter(|caption| {
            let words = filled_in(&caption.line, None, moment);
            seconds_left(&words, caption.since, moment).is_some()
        })
    }

    /// An enemy calls a line of his remarks: heard as far as men's shouts carry, or by everybody over his radio. None:
    /// it is not said, then or later, as another line is read or his last is too close behind.
    pub(super) fn foe_says(&mut self, said: &Said, moment: Moment) -> Option<Vec<Told>> {
        let foe = said.foe.as_ref()?;
        let now = moment.run.state().time;
        let is_soon = self.foes_called.get(&said.speaker).is_some_and(|&(at, rank)| now < at + pause(foe.rank, rank));
        // Over another's line never; over one of an enemy's only if it matters more.
        let is_taken = self.read_now(moment).is_some_and(|caption| caption.foe.is_none_or(|(rank, _)| rank >= foe.rank));
        if is_soon || is_taken {
            return None;
        }
        self.foes_called.insert(said.speaker.clone(), (now, foe.rank));
        self.speaks(&Speaker::Character(said.speaker.clone()), &said.line, false, moment);
        if let Some(caption) = &mut self.caption {
            caption.foe = Some((foe.rank, foe.radio));
        }
        if !foe.radio {
            self.heard_within(f64::from(EARSHOT), moment);
        }
        self.plays_the_caption(moment);
        Some(self.to_each(|to, language| self.caption_line(to, language, moment)))
    }

    fn speaks(&mut self, speaker: &Speaker, line: &Text, low: bool, moment: Moment) {
        self.caption = Some(Caption {
            by: SpokenBy::Story(speaker.clone()),
            line: line.clone(),
            since: moment.run.state().time,
            heard_by: None,
            low,
            foe: None,
        });
    }

    /// Only the players near its speaker hear what is just being said. A line with no body to be near reaches all.
    fn heard_within(&mut self, within: f64, moment: Moment) {
        let Some(caption) = &mut self.caption else {
            return;
        };
        let SpokenBy::Story(Speaker::Character(name)) = &caption.by else {
            return;
        };
        let is_near = |to: &usize| moment.around.distance(*to, name).is_some_and(|metres| metres <= within);
        caption.heard_by = Some(self.panels.keys().copied().filter(is_near).collect());
    }

    /// Those who are shown what is just being said are to hear it too.
    fn plays_the_caption(&mut self, moment: Moment) {
        let Some(caption) = &self.caption else {
            return;
        };
        let speaker = match &caption.by {
            SpokenBy::Story(speaker) => Some(speaker.clone()),
            SpokenBy::Man(man, _) => {
                let man = moment.run.mission().cast.men().into_iter().nth(*man);
                man.and_then(|man| man.character).map(|character| Speaker::Character(character.name.clone()))
            }
        };
        let Some(speaker) = speaker else {
            return;
        };
        let hears = |to: &usize| !self.talking.contains(to) && caption.heard_by.as_ref().is_none_or(|heard_by| heard_by.contains(to));
        let told = self.panels.keys().copied().filter(hears);
        let within = caption.reach();
        let told = told.map(|to| Told { to, line: spoken::play_line(&speaker, &caption.line, to, within, moment) });
        self.spoken.extend(told);
    }

    /// The recordings that the games are to play, since this was last asked.
    pub(super) fn spoken(&mut self) -> Vec<Told> {
        std::mem::take(&mut self.spoken)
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
        if self.talking.contains(&to) {
            return None;
        }
        let hears = |caption: &&Caption| caption.heard_by.as_ref().is_none_or(|heard_by| heard_by.contains(&to));
        let caption = self.caption.as_ref().filter(hears)?;
        let words = filled_in(&caption.line, language, moment);
        let seconds = seconds_left(&words, caption.since, moment)?;
        let line = Line::Caption {
            seconds,
            voice: match voice(&caption.by, caption.reach(), to, language, moment) {
                Voice::Of { name, emblem, .. } if caption.low => Voice::Of { name, emblem, heard: Heard::Low },
                voice => voice,
            },
            words: &words,
        };
        Some(line.to_string())
    }
}

/// How many seconds these words, shown since this time of the story, still have. None once their reading time is over.
fn seconds_left(words: &str, since: Duration, moment: Moment) -> Option<u64> {
    seconds_until(since + Duration::from_secs(reading_time(words)), moment)
}

/// The whole seconds from the story's time until `until`; None once it has come.
fn seconds_until(until: Duration, moment: Moment) -> Option<u64> {
    let left = until.saturating_sub(moment.run.state().time);
    (!left.is_zero()).then(|| whole_seconds(left))
}

/// `L uk`: the panel is there and shows nothing yet, and its player reads Ukrainian. None: the line says no language.
/// Some(None): English, or a language into which no mission is translated.
pub(super) fn said_language(line: &str) -> Option<Option<Language>> {
    panel_language(line).map(Language::of)
}

/// The line, if the panel does not show it yet.
fn changed(shown: &mut String, line: String) -> Option<String> {
    (*shown != line).then(|| {
        shown.clone_from(&line);
        line
    })
}

fn task_lines(listed: &[tasks::Listed]) -> Vec<String> {
    listed.iter().map(|task| Line::Task(task).to_string()).collect()
}

fn prompt_line(to: usize, language: Option<Language>, moment: Moment) -> String {
    let offered = moment.offered.get(&to);
    let whom = || friend_at_the_key(to, moment).map(|name| shown_name(moment.run.person(name), language, moment));
    let line = offered.and_then(|offered| {
        let offered = match offered {
            Offer::Use(one) => one,
            Offer::Word(_, word) => {
                let word = Prompt::Tell(*word);
                return Some(Line::Prompt { word, hold: None, whom: whom() });
            }
        };
        if let Some(thing) = offered.lacks {
            let title = &moment.run.mission().finds[thing].named()?.title;
            let word = Prompt::Needs(filled_in(title, language, moment));
            return Some(Line::Prompt { word, hold: None, whom: None });
        }
        let word = match offered.does {
            UseDoes::Mends(_) => Prompt::Repair,
            UseDoes::TakesUp(_) => Prompt::Take,
            UseDoes::PutsDown(_) => Prompt::PutDown,
            UseDoes::Pulls(levers) => Prompt::Own(filled_in(&moment.run.mission().levers[levers].title, language, moment)),
            UseDoes::Turns(_, Turn::Open) => Prompt::Open,
            UseDoes::Turns(_, Turn::Shut) => Prompt::Shut,
            UseDoes::Turns(_, Turn::Locked) => Prompt::Locked,
            UseDoes::Joins(PlayersPart::Takes) => Prompt::Take,
            UseDoes::Joins(PlayersPart::Gives) => Prompt::Give,
            UseDoes::Fires(Some(text)) => Prompt::Own(filled_in(text, language, moment)),
            UseDoes::Fires(None) => match offered.spot {
                Spot::Character(_) if offered.motion.is_some_and(|work| work.as_str() == UNTIE_WORK) => Prompt::Untie,
                Spot::Character(_) => Prompt::Talk,
                Spot::Thing(name) => thing_word(name, language, moment)?,
                Spot::Point(_) | Spot::Crate(_) | Spot::Door(_) => return None,
            },
        };
        let hold = offered.hold.map(|hold| whole_seconds(hold.duration()));
        let is_of_a_man = matches!(word, Prompt::Talk | Prompt::Untie | Prompt::Take | Prompt::Give);
        let whom = is_of_a_man.then(&whom).flatten();
        Some(Line::Prompt { word, hold, whom })
    });
    line.unwrap_or(Line::NoPrompt).to_string()
}

/// What the use of a thing is called where no rule says it.
fn thing_word(name: &Name, language: Option<Language>, moment: Moment) -> Option<Prompt> {
    let mission = moment.run.mission();
    Some(match mission.finds.get(name).map(|find| &find.what) {
        Some(Found::Stash { .. }) => Prompt::Own(game_word(language, SEARCH_A_STASH).to_owned()),
        Some(Found::Document { .. }) => Prompt::Own(game_word(language, SEARCH_PAPERS).to_owned()),
        Some(Found::Key(_)) => Prompt::Take,
        None => Prompt::Own(filled_in(mission.carried.get(name)?.title.as_ref()?, language, moment)),
    })
}

fn time_line(moment: Moment) -> String {
    let (mission, state) = (moment.run.mission(), moment.run.state());
    let limit = mission.head.time_limit.duration();
    let left = whole_seconds(limit.saturating_sub(state.mission_time()));
    let stands = state.end.is_some() || !state.has_set_out();
    Line::Time { left, stands }.to_string()
}

fn voice(by: &SpokenBy, reach: f64, to: usize, language: Option<Language>, moment: Moment) -> Voice {
    let mission = moment.run.mission();
    let (person, distance) = match by {
        SpokenBy::Story(Speaker::Radio) => return Voice::NoBody,
        SpokenBy::Story(Speaker::Station(name)) => {
            let shown = &mission.shared.shown_names[name];
            return Voice::Of {
                name: filled_in(&shown.shown, language, moment),
                emblem: mission.shared.factions[&shown.faction].emblem.clone(),
                heard: Heard::ByRadio,
            };
        }
        SpokenBy::Story(Speaker::Character(name)) => {
            let person = moment.run.person(name);
            (person, moment.around.distance(to, name))
        }
        SpokenBy::Man(man, at) => (
            mission.cast.men()[*man].person,
            moment.around.away(to, *at),
        ),
    };
    let shown = &mission.shared.shown_names[&person.shown_name];
    let emblem = mission.shared.factions[&shown.faction].emblem.clone();
    Voice::Of {
        name: shown_name(person, language, moment),
        emblem,
        heard: match (is_foe(by, moment), distance.is_some_and(|metres| metres <= reach)) {
            (false, true) => Heard::Himself,
            (false, false) => Heard::ByRadio,
            (true, true) => Heard::Foe,
            (true, false) => Heard::FoeByRadio,
        },
    }
}

/// Whether whoever speaks is an enemy of the players now.
fn is_foe(by: &SpokenBy, moment: Moment) -> bool {
    let cast = &moment.run.mission().cast;
    let men = cast.men();
    let man = match by {
        SpokenBy::Story(Speaker::Radio | Speaker::Station(_)) => None,
        SpokenBy::Story(Speaker::Character(name)) => {
            men.iter().find(|man| man.character.is_some_and(|character| character.name == *name))
        }
        SpokenBy::Man(man, _) => men.get(*man),
    };
    man.is_some_and(|man| moment.run.relation(&cast.players, &cast.groups[man.group].side) == Relation::Hostile)
}

fn shown_name(person: &Person, language: Option<Language>, moment: Moment) -> String {
    let names = &moment.run.mission().shared.shown_names;
    filled_in(&names[&person.shown_name].shown, language, moment)
}

/// Rounded up: a panel takes no parts of a second.
fn whole_seconds(time: Duration) -> u64 {
    time.as_secs() + u64::from(time.subsec_nanos() > 0)
}
