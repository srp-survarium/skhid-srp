//! The vote on a job's brief: whether the mission is started is the squad's to say. Who comes near hears the talk, who
//! is not near is told that he is waited for, and each panel is told how the vote stands.

use std::collections::BTreeMap;
use std::time::Duration;

use mission::Name;

use super::super::tell::talk::TalkLine;
use super::super::tell::vote::{VoteLine, Voter, Without};
use super::super::vote::{Ballot, May, Outcome, ROOM_OWNER, Squad, Stands};
use super::*;

/// The answers under a brief, in their order.
const START: usize = 1;
const BACK: usize = 2;
const ANSWERS: usize = 2;
/// The panel's row after them, for who may: the vote without those who are not near.
const WITHOUT: usize = ANSWERS + 1;
/// The answer that has won stays lit for so long before it is carried out.
const LIT: Duration = Duration::from_secs(1);

pub(super) struct Voting {
    /// The place of the job among the talk's questions.
    job: usize,
    ballot: Ballot,
    /// The answer that has won, and until when it is shown.
    won: Option<(usize, Duration)>,
    /// What each panel was last told.
    told: BTreeMap<usize, View>,
}

/// What one panel shows of the vote.
#[derive(Clone, Default, PartialEq)]
struct View {
    state: Shows,
    /// Who stands beside each answer.
    picked: [Vec<Voter>; ANSWERS],
}

#[derive(Clone, Default, PartialEq)]
enum Shows {
    #[default]
    Nothing,
    Awaited {
        at: usize,
    },
    Waiting {
        here: usize,
        of: usize,
        without: Without,
        away: Vec<usize>,
    },
    Open {
        until: Duration,
        lasts: Duration,
        decides: Voter,
        voters: usize,
    },
    Won(usize),
}

impl Shows {
    fn line(&self, at: Duration) -> VoteLine {
        let tenths = |time: Duration| time.as_millis().div_ceil(100);
        match self {
            Shows::Nothing => VoteLine::None,
            &Shows::Awaited { at } => VoteLine::Awaited { at },
            Shows::Waiting { here, of, without, away } => VoteLine::Waiting {
                here: *here,
                of: *of,
                without: *without,
                away: away.clone(),
            },
            &Shows::Open { until, lasts, decides, voters } => VoteLine::Open {
                left: tenths(until.saturating_sub(at)),
                whole: tenths(lasts),
                decides,
                voters,
            },
            &Shows::Won(answer) => VoteLine::Won(answer),
        }
    }
}

impl Voting {
    /// The brief of the job at this place is up from now. `reading`: the time it takes to read.
    pub(super) fn new(job: usize, at: Duration, reading: Duration) -> Voting {
        Voting {
            job,
            ballot: Ballot::new(at, reading),
            won: None,
            told: BTreeMap::new(),
        }
    }

    /// The panel of the player at this place has nothing of the vote any more.
    pub(super) fn forget(&mut self, place: usize) {
        self.told.remove(&place);
    }

    /// What the panels are told when the vote is over.
    pub(super) fn ends(&self) -> impl Iterator<Item = Told> {
        let knows = self.told.iter().filter(|(_, view)| view.state != Shows::Nothing);
        knows.map(|(&to, _)| Told {
            to,
            line: VoteLine::None.to_string(),
        })
    }

    /// What the panel of the player at `reader`'s place shows now. `speaker`: the place of who asks, in the match.
    fn view(&self, reader: usize, hears: bool, squad: &Squad, speaker: Option<usize>, at: Duration) -> View {
        // Alone there is no vote.
        if squad.standing.len() <= 1 {
            return View::default();
        }
        let state = match (self.won, self.ballot.stands(at, squad)) {
            (Some((answer, _)), _) if hears => Shows::Won(answer),
            (Some(_), _) | (None, Stands::Idle) => Shows::Nothing,
            (None, Stands::Waiting { may }) if squad.near.contains(&reader) => Shows::Waiting {
                here: squad.near.len(),
                of: squad.standing.len(),
                without: match may {
                    May::Nobody => Without::Nobody,
                    May::Owner => Without::Owner(Voter::of(ROOM_OWNER, reader)),
                    May::AnyNear => Without::AnyNear,
                },
                away: squad.standing.difference(&squad.near).copied().collect(),
            },
            (None, Stands::Waiting { .. }) => match speaker {
                Some(at) if squad.standing.contains(&reader) => Shows::Awaited { at },
                _ => Shows::Nothing,
            },
            (None, Stands::Open { until, lasts, decides, voters }) if hears => Shows::Open {
                until,
                lasts,
                decides: Voter::of(decides, reader),
                voters,
            },
            (None, Stands::Open { .. }) => Shows::Nothing,
        };
        let picked = if matches!(state, Shows::Nothing | Shows::Awaited { .. }) {
            Default::default()
        } else {
            std::array::from_fn(|answer| {
                let by = self.ballot.picked(answer + 1);
                by.map(|place| Voter::of(place, reader)).collect()
            })
        };
        View { state, picked }
    }
}

impl View {
    /// The lines that bring a panel which shows `old` to this.
    fn news(&self, old: &View, at: Duration) -> Vec<VoteLine> {
        let mut lines = Vec::new();
        if self.state != old.state {
            lines.push(self.state.line(at));
        }
        // With no vote told, the panel has taken the names away itself.
        if matches!(self.state, Shows::Nothing | Shows::Awaited { .. }) {
            return lines;
        }
        let answers = self.picked.iter().zip(&old.picked).enumerate();
        let changed = answers.filter(|(_, (by, before))| by != before);
        lines.extend(changed.map(|(answer, (by, _))| VoteLine::Picked {
            answer: answer + 1,
            by: by.clone(),
        }));
        lines
    }
}

/// Who stands, and who of them is near enough to the speaker to be asked.
fn squad(speaker: &Name, scene: &Scene) -> Squad {
    let standing = scene.sight.players.keys().copied();
    let is_near = |place: &usize| {
        let distance = scene.around.distance(*place, speaker);
        distance.is_some_and(|metres| metres <= HEARD_WITHIN)
    };
    Squad {
        standing: standing.clone().collect(),
        near: standing.filter(is_near).collect(),
    }
}

impl Open {
    /// The time it takes the slowest of the hearers to read his words and the rows of the brief.
    pub(super) fn reading(&self, run: &Run, scene: &Scene, readers: &Readers) -> Duration {
        let offered = BTreeMap::new();
        let moment = moment(run, scene, &offered);
        let time = |language| {
            let lines = self.worded(Part::Words, language, moment).into_iter();
            let lines = lines.chain(self.worded(Part::Rows, language, moment));
            let text = lines.filter_map(|line| match line {
                TalkLine::Words { words, .. } => Some(words),
                TalkLine::Brief { word, text, .. } => Some(format!("{word} {text}")),
                _ => None,
            });
            time_to_read(&text.collect::<Vec<_>>().join(" "))
        };
        let heard = readers.iter().filter(|(to, _)| self.hearers.contains(to));
        let slowest = heard.map(|(_, &language)| time(language)).max();
        slowest.unwrap_or_else(|| time(None))
    }
}

impl Scenes {
    /// Takes the vote on to this moment; whether the talk goes on at once.
    pub(super) fn holds_vote(&mut self, run: &mut Run, scene: &Scene, readers: &Readers) -> bool {
        let Some(open) = &self.open else {
            return false;
        };
        let speaker = run.mission().talks[&open.name].with.clone();
        let squad = squad(&speaker, scene);
        self.gathers(&squad, run, scene, readers);
        let Some(Open { waits: Waits::Vote(voting), .. }) = &mut self.open else {
            return false;
        };
        let at = scene.sight.at;
        if voting.won.is_none() {
            match voting.ballot.look(at, &squad) {
                Some(Outcome::Won(answer)) => {
                    // Alone there is no vote: the pick is carried out as it is made.
                    let lit = if squad.standing.len() > 1 { LIT } else { Duration::ZERO };
                    voting.won = Some((answer, at + lit));
                }
                Some(Outcome::NoResult) => voting.ballot.lapse(),
                None => {}
            }
        }
        match voting.won {
            Some((answer, until)) if until <= at => {
                self.carries_out(answer, run, scene, readers);
                true
            }
            _ => {
                let speaker = scene.around.place_of(&speaker);
                self.tells_vote(&squad, speaker, at, readers);
                false
            }
        }
    }

    /// The player at this place picks under the brief.
    pub(super) fn votes(&mut self, from: usize, row: usize, run: &Run, scene: &Scene) {
        let Some(Open { name, waits: Waits::Vote(voting), .. }) = &mut self.open else {
            return;
        };
        if voting.won.is_some() {
            return;
        }
        let squad = squad(&run.mission().talks[name].with, scene);
        let at = scene.sight.at;
        match row {
            // While no vote runs, going back is nobody's vote to give.
            BACK if !voting.ballot.is_open() => voting.won = Some((BACK, at)),
            START | BACK => voting.ballot.cast(at, from, row, &squad),
            WITHOUT => voting.ballot.start_without(at, from, &squad),
            _ => {}
        }
    }

    /// Who has come near hears the talk from now on. While no vote runs, who has walked away hears it no more: he is not
    /// there, and is told that he is waited for.
    fn gathers(&mut self, squad: &Squad, run: &Run, scene: &Scene, readers: &Readers) {
        let Some(open) = &mut self.open else {
            return;
        };
        let Waits::Vote(voting) = &open.waits else {
            return;
        };
        // With nobody near, the talk's own rule for those who walk away holds.
        if !voting.ballot.is_open() && !squad.near.is_empty() {
            let far: Vec<usize> = open.hearers.difference(&squad.near).copied().collect();
            open.hearers.retain(|place| squad.near.contains(place));
            let end = TalkLine::End.to_string();
            self.told.extend(far.into_iter().map(|to| Told { to, line: end.clone() }));
        }
        let come: Vec<usize> = squad.near.difference(&open.hearers).copied().collect();
        open.hearers.extend(&come);
        for place in come {
            let language = readers.get(&place).copied().flatten();
            let shown = self.shown_to(place, language, run, scene);
            self.told.extend(shown);
        }
    }

    /// Each panel, what is new to it of the vote.
    fn tells_vote(&mut self, squad: &Squad, speaker: Option<usize>, at: Duration, readers: &Readers) {
        let Some(Open { hearers, waits: Waits::Vote(voting), .. }) = &mut self.open else {
            return;
        };
        for &to in readers.keys() {
            let now = voting.view(to, hearers.contains(&to), squad, speaker, at);
            let old = voting.told.entry(to).or_default();
            let lines = now.news(old, at).into_iter();
            self.told.extend(lines.map(|line| Told {
                to,
                line: line.to_string(),
            }));
            *old = now;
        }
    }

    /// The vote is decided: the talk goes on with what was chosen.
    fn carries_out(&mut self, answer: usize, run: &mut Run, scene: &Scene, readers: &Readers) {
        let Some(open) = &mut self.open else {
            return;
        };
        let Waits::Vote(voting) = &open.waits else {
            return;
        };
        self.told.extend(voting.ends());
        let place = voting.job;
        if answer == START {
            let mission = run.shared_mission();
            let steps = job(&mission.talks[&open.name], place).start.steps.clone();
            open.follows(None, steps, Then::Close, scene.sight.at);
        } else {
            open.follows(None, Vec::new(), Then::Questions, scene.sight.at);
            // The words are told anew: the rows of the brief go with them.
            self.tell(Part::Words, run, scene, readers);
        }
    }
}
