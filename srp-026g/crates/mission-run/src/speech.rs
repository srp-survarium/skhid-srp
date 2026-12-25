//! Which of the recorded lines are heard: a man whose faction has a voice says a take of the kind that the
//! table of short lines names for what he does. Men speak one at a time: a group has one line at a time,
//! nobody is heard saying the same kind of thing again at once, and no take comes back soon.

use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

use mission::Name;
use mission::map::Position;
use mission::shared::{Said, SaidBy};
use mission::words::Bark;
use mission_rule::{Speaker, TAKES, Take, VoiceKind};

use super::tell::{Does, Moment};

/// After a group's line ends, this much is quiet.
const QUIET: Duration = Duration::from_secs(3);
/// The same kind of thing is not heard again within this, whoever says it.
const AGAIN: Duration = Duration::from_secs(15);
/// How far a line is heard, in metres: the takes' own distance curve ends there.
pub const EARSHOT: f32 = 50.0;
/// So many takes of a kind that were heard last are not the next one.
const HELD_BACK: usize = 3;

/// A line that begins now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Voiced {
    /// His number in the mission's list.
    pub man: usize,
    pub speaker: Speaker,
    pub kind: VoiceKind,
    pub take: Take,
}

/// A line that somebody has to say.
#[derive(Clone, Debug)]
struct Wanted {
    man: usize,
    group: Name,
    event: Bark,
    speaker: Speaker,
    kind: VoiceKind,
    at: Position,
    cooldown: Duration,
    /// Who is not to say it again before the cooldown is over: one man, or all of his group.
    one_of_group: bool,
}

/// The steps by which a man comes to a fight and leaves it. Each has to be heard, so these are said even just
/// after another line of the kind, and wait for their group to be done.
const fn is_of_the_ladder(kind: VoiceKind) -> bool {
    matches!(kind, VoiceKind::Suspicion | VoiceKind::Search | VoiceKind::Calm)
}

/// What has been heard, and what waits to be.
#[derive(Debug, Default)]
pub struct Voices {
    /// Until when each group speaks.
    speaking: BTreeMap<Name, Duration>,
    /// Where and when each kind was said of late.
    heard: Vec<(VoiceKind, Position, Duration)>,
    /// The takes of each kind that were said last.
    taken: BTreeMap<VoiceKind, VecDeque<Take>>,
    /// Who is not to say the same before its time: the man, or his group.
    resting: BTreeMap<(Bark, Option<usize>, Name), Duration>,
    /// A step of the ladder that waits for its group to be done, one a group.
    waiting: BTreeMap<Name, Wanted>,
}

impl Voices {
    /// The lines that begin at this moment: what these people have just done, and what waited.
    pub fn say(&mut self, done: &[Does], moment: Moment) -> Vec<Voiced> {
        let now = moment.run.state().time;
        self.heard.retain(|&(_, _, at)| now.saturating_sub(at) < AGAIN);
        let free = |group: &Name, speaking: &BTreeMap<Name, Duration>| speaking.get(group).is_none_or(|until| *until <= now);
        let due: Vec<Name> = self.waiting.keys().filter(|group| free(group, &self.speaking)).cloned().collect();
        let mut wanted: Vec<Wanted> = due.iter().filter_map(|group| self.waiting.remove(group)).collect();
        wanted.extend(done.iter().filter_map(|does| wanted_of(does, moment)));
        wanted.into_iter().filter_map(|line| self.hears(line, now)).collect()
    }

    /// None: it is not said now, and perhaps never.
    fn hears(&mut self, line: Wanted, now: Duration) -> Option<Voiced> {
        let rests = (line.event, (!line.one_of_group).then_some(line.man), line.group.clone());
        if self.resting.get(&rests).is_some_and(|until| *until > now) {
            return None;
        }
        let ladder = is_of_the_ladder(line.kind);
        if let Some(&until) = self.speaking.get(&line.group) {
            // `until` is the end of the quiet: a step of the ladder waits for the words alone
            let words_end = until.saturating_sub(QUIET);
            if ladder && now < words_end {
                self.waiting.insert(line.group.clone(), line);
                return None;
            }
            if !ladder && now < until {
                return None;
            }
        }
        let is_near = |at: Position| (at.x - line.at.x).hypot(at.z - line.at.z) < 2.0 * f64::from(EARSHOT);
        if !ladder && self.heard.iter().any(|&(kind, at, _)| kind == line.kind && is_near(at)) {
            return None;
        }
        let take = self.next_take(line.kind, line.man, now);
        let said = Voiced { man: line.man, speaker: line.speaker, kind: line.kind, take };
        let lasts = Duration::from_millis(u64::from(line.kind.length_ms(take)));
        self.speaking.insert(line.group.clone(), now + lasts + QUIET);
        self.heard.push((line.kind, line.at, now));
        self.resting.insert(rests, now + line.cooldown);
        Some(said)
    }

    /// One of the takes that were not among the last [`HELD_BACK`] of the kind.
    fn next_take(&mut self, kind: VoiceKind, man: usize, now: Duration) -> Take {
        let taken = self.taken.entry(kind).or_default();
        let free: Vec<Take> = Take::all().filter(|take| !taken.contains(take)).collect();
        // whichever it is, by who speaks and when: the same for the same match
        let pick = (now.as_millis() as usize / 100 + man) % free.len().max(1);
        let take = free.get(pick).copied().unwrap_or_else(|| Take::all().next().expect("a kind has takes"));
        taken.push_back(take);
        if taken.len() > HELD_BACK.min(usize::from(TAKES) - 1) {
            taken.pop_front();
        }
        take
    }
}

/// Whose recordings a faction's voice of this name is; none if nobody has recorded it.
pub fn speaker_named(voice: &str) -> Option<Speaker> {
    match voice {
        "bandit" => Some(Speaker::Bandit),
        "soldier" => Some(Speaker::Soldier),
        _ => None,
    }
}

/// The line that goes with what he does; none if he has no voice, or the table names no take for it.
fn wanted_of(does: &Does, moment: Moment) -> Option<Wanted> {
    let mission = moment.run.mission();
    let man = mission.cast.men().into_iter().nth(does.man)?;
    let faction = &mission.shared.shown_names[&man.person.shown_name].faction;
    let speaker = speaker_named(mission.shared.factions.get(faction)?.voice.as_deref()?)?;
    let by = SaidBy::Faction(faction.clone());
    let rule = mission.shared.barks.iter().find(|rule| rule.event == does.what && rule.by == by)?;
    let Said::Take(take) = &rule.said else { return None };
    Some(Wanted {
        man: does.man,
        group: man.group.clone(),
        event: does.what,
        speaker,
        kind: VoiceKind::named(take)?,
        at: does.at,
        cooldown: rule.cooldown.duration(),
        one_of_group: rule.one_of_group,
    })
}
