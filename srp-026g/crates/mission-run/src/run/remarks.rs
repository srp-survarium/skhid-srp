//! The friends' remarks: which of them are due, and by which line.

use std::time::Duration;

use mission::condition::Reading;
use mission::story::{Event, Gesturing};
use mission::{Name, Text, Whereabouts, Who};

use super::Run;
use super::round::Playing;
use super::state::Remarked;

/// A remark that is due: who makes it, and in which words.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    /// The remark's own name, and the place of this line among its lines.
    pub name: Name,
    pub index: usize,
    pub speaker: Name,
    pub line: Text,
    /// In a low voice.
    pub low: bool,
    /// What he turns to and the sign that he makes, before the line.
    pub face: Option<Whereabouts>,
    pub gesture: Option<Gesturing>,
    /// How long after that the line comes.
    pub after: Duration,
    /// It warns of an ambush: it is said whatever else is on the screen.
    pub is_tell: bool,
}

impl Playing<'_> {
    /// Those that wait for this event. It has happened at `at`.
    pub(super) fn remark_on(&mut self, event: &Event, at: Duration) {
        let mission = self.mission;
        for (name, remark) in &mission.remarks {
            if self.answers(&remark.on, event) {
                self.remark(name, at);
            }
        }
    }

    /// Those that nothing calls: they wait for something that becomes so, or for the story to stand still.
    pub(super) fn remark_on_what_lasts(&mut self, now: Duration) {
        let mission = self.mission;
        for (name, remark) in &mission.remarks {
            let came = match &remark.on {
                Event::When(condition) => {
                    let holds = self.asked().holds(condition);
                    let became = holds && self.state.remarks_held.insert(name.clone());
                    if !holds {
                        self.state.remarks_held.remove(name);
                    }
                    became.then_some(now)
                }
                Event::NoProgress(apart) => self.stands_still(*apart, now),
                Event::Entered | Event::Timer(_) | Event::Happening(_) => None,
            };
            if let Some(at) = came {
                self.remark(name, at);
            }
        }
    }

    /// One that is due counts as made, whether there is room to say it or not. After the end nobody comments.
    fn remark(&mut self, name: &Name, at: Duration) {
        let remark = &self.mission.remarks[name];
        let last = self.state.remarked.get(name);
        let asked = self.asked();
        let is_due = self.state.end.is_none()
            && asked.is_due(last.map(|made| made.at), remark.fires, remark.only_if.as_ref(), at)
            && !(remark.calm && asked.is_fight());
        let speaker = Who::Character(remark.speaker.clone());
        if !is_due || self.world.number(&Reading::Killed(speaker)) > 0.0 {
            return;
        }
        let spent = last.map(|made| &made.said);
        let open: Vec<usize> = (0..remark.lines.len()).filter(|index| spent.is_none_or(|said| !said.contains(index))).collect();
        if open.is_empty() {
            return;
        }
        // Never the line of the last time, unless it is the only one left.
        let not = last.and_then(|made| open.iter().position(|&index| index == made.line));
        let index = open[draw(name, open.len(), not, at)];
        let said = spent.cloned().unwrap_or_default();
        self.state.remarked.insert(name.clone(), Remarked { at, line: index, said });
        self.round.remarks.push(Said {
            name: name.clone(),
            index,
            speaker: remark.speaker.clone(),
            line: remark.lines[index].clone(),
            low: remark.low,
            face: remark.face.clone(),
            gesture: remark.gesture.clone(),
            after: remark.after.duration(),
            is_tell: self.mission.is_tell(name),
        });
    }
}

impl Run {
    /// The line of this remark has been said. One that says each of its lines once does not take it again; a line that was
    /// due and dropped is still to be said.
    pub fn has_said(&mut self, remark: &Name, index: usize) {
        if !self.mission.remarks[remark].each_once {
            return;
        }
        if let Some(made) = self.state.remarked.get_mut(remark) {
            made.said.insert(index);
        }
    }
}

/// One of so many lines, but not `last`. The moment and the remark's name draw it, so that a match that is played again
/// says the same.
fn draw(name: &Name, lines: usize, last: Option<usize>, at: Duration) -> usize {
    let not = last.filter(|_| lines > 1);
    let seed = name.as_str().bytes().fold(at.as_millis() as u64, |seed, byte| {
        seed.wrapping_mul(31).wrapping_add(u64::from(byte))
    });
    let mixed = mixed(seed);
    let open = lines - usize::from(not.is_some());
    let pick = (mixed % open as u64) as usize;
    match not {
        Some(not) if pick >= not => pick + 1,
        _ => pick,
    }
}

/// SplitMix64's mixing, so that seeds close to each other draw apart.
pub(super) fn mixed(seed: u64) -> u64 {
    let mut mixed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    mixed ^ (mixed >> 31)
}

#[cfg(test)]
mod tests;
