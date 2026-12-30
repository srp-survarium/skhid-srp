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
const fn is_of_the_ladder(event: Bark) -> bool {
    matches!(event, Bark::Suspicious | Bark::LostSight | Bark::CalmAgain | Bark::Missing)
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
        let wanted = done.iter().filter_map(|does| wanted_of(does, moment)).collect();
        self.turn(wanted, moment.run.state().time)
    }

    /// [`say`](Self::say), with the lines named: those that waited come before the new ones.
    fn turn(&mut self, new: Vec<Wanted>, now: Duration) -> Vec<Voiced> {
        self.heard.retain(|&(_, _, at)| now.saturating_sub(at) < AGAIN);
        // What waits is a step of the ladder: it waits for its group's words, not for the quiet after them.
        let free = |group: &Name, speaking: &BTreeMap<Name, Duration>| {
            speaking.get(group).is_none_or(|until| until.saturating_sub(QUIET) <= now)
        };
        let due: Vec<Name> = self.waiting.keys().filter(|group| free(group, &self.speaking)).cloned().collect();
        let mut wanted: Vec<Wanted> = due.iter().filter_map(|group| self.waiting.remove(group)).collect();
        wanted.extend(new);
        wanted.into_iter().filter_map(|line| self.hears(line, now)).collect()
    }

    /// None: it is not said now, and perhaps never.
    fn hears(&mut self, line: Wanted, now: Duration) -> Option<Voiced> {
        let rests = (line.event, (!line.one_of_group).then_some(line.man), line.group.clone());
        if self.resting.get(&rests).is_some_and(|until| *until > now) {
            return None;
        }
        let ladder = is_of_the_ladder(line.event);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    /// A line of `man` of `group`, who stands `x` metres along.
    fn wants(man: usize, group: &str, event: Bark, kind: VoiceKind, x: f64) -> Wanted {
        let at = Position { x, y: 0.0, z: 0.0 };
        let speaker = Speaker::Bandit;
        Wanted { man, group: name(group), event, speaker, kind, at, cooldown: Duration::from_secs(40), one_of_group: false }
    }

    fn shout(man: usize, group: &str, x: f64) -> Wanted {
        wants(man, group, Bark::Shout, VoiceKind::Fight, x)
    }

    fn men(voices: &mut Voices, second: u64, wanted: Vec<Wanted>) -> Vec<usize> {
        voices.turn(wanted, Duration::from_secs(second)).iter().map(|said| said.man).collect()
    }

    #[test]
    fn a_group_has_one_line_at_a_time_and_a_quiet_after_it() {
        let mut voices = Voices::default();
        assert_eq!(men(&mut voices, 20, vec![shout(0, "a", 0.0), wants(1, "a", Bark::Reloading, VoiceKind::Reload, 0.0)]), [0]);
        // a take of a shout lasts two seconds at least, and three of quiet follow it
        assert_eq!(men(&mut voices, 24, vec![wants(1, "a", Bark::Reloading, VoiceKind::Reload, 0.0)]), [] as [usize; 0]);
        assert_eq!(men(&mut voices, 27, vec![wants(1, "a", Bark::Reloading, VoiceKind::Reload, 0.0)]), [1]);
    }

    #[test]
    fn the_same_kind_is_not_heard_again_at_once_by_those_who_are_near() {
        let mut voices = Voices::default();
        assert_eq!(men(&mut voices, 20, vec![shout(0, "a", 0.0)]), [0]);
        let far = 2.0 * f64::from(EARSHOT) + 1.0;
        assert_eq!(men(&mut voices, 21, vec![shout(1, "b", 10.0), shout(2, "c", far)]), [2]);
        assert_eq!(men(&mut voices, 36, vec![shout(1, "b", 10.0)]), [1]);
    }

    #[test]
    fn a_step_of_the_ladder_waits_for_the_words_and_is_said_although_the_kind_was() {
        let mut voices = Voices::default();
        let searches = |man, group| wants(man, group, Bark::LostSight, VoiceKind::Search, 0.0);
        assert_eq!(men(&mut voices, 20, vec![shout(0, "a", 0.0)]), [0]);
        assert_eq!(men(&mut voices, 21, vec![searches(1, "a")]), [] as [usize; 0]);
        assert_eq!(men(&mut voices, 24, vec![]), [1]);
        assert_eq!(men(&mut voices, 25, vec![searches(2, "b")]), [2]);
    }

    #[test]
    fn chat_with_calm_voice_is_not_treated_as_a_ladder_step() {
        let mut voices = Voices::default();
        let chat = |man, group, x| wants(man, group, Bark::Chat, VoiceKind::Calm, x);
        assert_eq!(men(&mut voices, 20, vec![chat(0, "a", 0.0)]), [0]);
        // Subject to nearby AGAIN suppression (15 s) even though its voice kind is Calm.
        assert_eq!(men(&mut voices, 25, vec![chat(1, "b", 10.0)]), [] as [usize; 0]);
        // Subject to the quiet gap after the group's line ends (2.2 s + 3 s quiet).
        assert_eq!(men(&mut voices, 20, vec![shout(2, "c", 200.0)]), [2]);
        assert_eq!(men(&mut voices, 23, vec![chat(3, "c", 200.0)]), [] as [usize; 0]);
    }

    #[test]
    fn a_man_does_not_say_the_same_before_its_time() {
        let mut voices = Voices::default();
        assert_eq!(men(&mut voices, 20, vec![shout(0, "a", 0.0)]), [0]);
        assert_eq!(men(&mut voices, 40, vec![shout(0, "a", 0.0)]), [] as [usize; 0]);
        assert_eq!(men(&mut voices, 60, vec![shout(0, "a", 0.0)]), [0]);
    }

    #[test]
    fn no_take_of_the_last_three_comes_next() {
        let mut voices = Voices::default();
        let takes: Vec<Take> = (0..40).map(|nth| voices.next_take(VoiceKind::Calm, nth % 3, Duration::from_secs(7 * nth as u64))).collect();
        for four in takes.windows(4) {
            assert!(!four[..3].contains(&four[3]), "{takes:?}");
        }
    }

    #[test]
    fn a_voice_is_one_that_somebody_recorded() {
        assert_eq!((speaker_named("bandit"), speaker_named("soldier"), speaker_named("child")), (Some(Speaker::Bandit), Some(Speaker::Soldier), None));
    }
}
