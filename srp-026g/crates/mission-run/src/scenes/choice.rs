//! A choice that the story puts to the players, while a sequence waits for it. It is shown as a talk is, with the
//! speaker's name over the question and the answers under it. The squad votes on it, or, where it is not voted on, the
//! first pick decides. When its time ends and no answer has won, the choice's own one is taken.

use std::collections::{BTreeSet, VecDeque};
use std::time::Duration;

use mission::Speaker;
use mission::story::Ask;

use super::super::tell::HEARD_WITHIN;
use super::super::tell::talk::Kind;
use super::super::vote::OPEN_FOR;
use super::*;

impl Scenes {
    /// Puts the choice that the story waits for, if nothing else is open. A speaker who has no body cannot ask: the
    /// story is given the answer of a time that has ended.
    pub(super) fn puts_the_choice(&mut self, run: &mut Run, scene: &Scene, readers: &Readers, round: &mut Round) {
        let is_of_the_world = self.open.as_ref().is_some_and(|open| !open.in_scene && matches!(open.of, Of::Talk { .. }));
        if self.open.is_some() && !(is_of_the_world && run.is_choice_in_scene()) {
            return;
        }
        let Some(ask) = run.choice().cloned() else {
            return;
        };
        if is_missing(&ask.speaker, scene) {
            self.answers_the_story(&ask.question, &ask.no_result, run, scene, round);
            return;
        }
        let in_scene = run.is_choice_in_scene();
        if in_scene {
            // What was open in the world when the scene took the players is off their screens, and would never end.
            self.cut_off(None, run, scene, round);
        }
        self.opened += 1;
        let mut open = shown(ask.clone(), self.opened);
        open.in_scene = in_scene;
        let players = scene.sight.players.keys().copied();
        open.hearers = players.filter(|&place| open.is_in_earshot(place, scene)).collect();
        open.waits = waits_for(&ask, open.now(scene), open.reading(run, scene, readers));
        self.open = Some(open);
        for part in [Part::Opening, Part::Words, Part::Rows] {
            self.tell(part, run, scene, readers);
        }
    }

    /// Closes a choice that the story waits for no more, its sequence having been cut, and answers one whose speaker
    /// is gone.
    pub(super) fn cut_the_choice(&mut self, run: &mut Run, scene: &Scene, round: &mut Round) {
        let Some(Open { of: Of::Choice(ask), .. }) = &self.open else {
            return;
        };
        if run.state().end.is_some() || run.choice() != Some(&**ask) {
            self.tell_the_end();
            self.open = None;
        } else if is_missing(&ask.speaker, scene) {
            let (question, answer) = (ask.question.clone(), ask.no_result.clone());
            self.answers_the_story(&question, &answer, run, scene, round);
        }
    }

    /// The player at this place picks an answer of a choice that is not voted on: the first pick of one who is near
    /// decides.
    pub(super) fn picks_first(&mut self, from: usize, row: usize, scene: &Scene) {
        let Some(open) = &mut self.open else {
            return;
        };
        let answers = open.rows.len();
        if !open.is_in_earshot(from, scene) || !(1..=answers).contains(&row) {
            return;
        }
        if let Waits::First { picked, .. } = &mut open.waits {
            picked.get_or_insert(row);
        }
    }

    /// Takes such a choice on to this moment; whether it is decided. Its time runs from when somebody hears it.
    pub(super) fn holds_first(&mut self, run: &mut Run, scene: &Scene, readers: &Readers, round: &mut Round) -> bool {
        let Some(open) = &self.open else {
            return false;
        };
        let squad = open.squad(scene);
        let at = open.now(scene);
        self.gathers(&squad, !squad.near.is_empty(), run, scene, readers);
        let Some(Open { waits: Waits::First { lasts, otherwise, until, picked }, .. }) = &mut self.open else {
            return false;
        };
        if until.is_none() && !squad.near.is_empty() {
            *until = Some(at + *lasts);
        }
        let is_over = until.is_some_and(|until| until <= at);
        let Some(row) = picked.or(is_over.then_some(*otherwise)) else {
            return false;
        };
        self.decides(row, run, scene, readers, round);
        true
    }

    /// The choice is answered: it leaves the panels, and the story goes on.
    pub(super) fn answers_the_story(&mut self, question: &Name, answer: &Name, run: &mut Run, scene: &Scene, round: &mut Round) {
        self.tell_the_end();
        self.open = None;
        round.append(run.choose(question, answer, scene.sight.at, scene.world));
    }
}

fn is_missing(speaker: &Speaker, scene: &Scene) -> bool {
    match speaker {
        Speaker::Radio | Speaker::Station(_) => false,
        Speaker::Character(speaker) => scene.around.place_of(speaker).is_none(),
    }
}

/// The choice as it stands on a panel: the question as the speaker's words, the answers under it.
fn shown(ask: Ask, number: u32) -> Open {
    let answers = ask.answers.iter().enumerate();
    let answers = answers.map(|(place, offered)| (Kind::Other, offered.answer.label.clone(), Choice::Offered(place)));
    let words = Said {
        speaker: ask.speaker.clone(),
        line: ask.text.clone(),
        page: 1,
        pages: 1,
    };
    Open {
        number,
        speaker: ask.speaker.clone(),
        within: ask.near.map_or(HEARD_WITHIN, |near| near.0),
        hearers: BTreeSet::new(),
        ahead: VecDeque::new(),
        page: words.page,
        pages: words.pages,
        then: Then::Close,
        waits: Waits::Pick,
        question: None,
        words: Some(words),
        rows: rows_of(answers.collect(), 0),
        away_since: None,
        held_off: None,
        in_scene: false,
        of: Of::Choice(Box::new(ask)),
    }
}

/// How the answer of this choice is waited for. `reading`: the time its question takes to read.
fn waits_for(ask: &Ask, at: Duration, reading: Duration) -> Waits {
    // The compiler has seen to it that the answer of a time that has ended is one of them.
    let place = ask.answers.iter().position(|offered| offered.name == ask.no_result);
    let otherwise = place.unwrap_or_default() + 1;
    if ask.is_voted {
        let put = Put {
            answers: ask.answers.len(),
            back: None,
            otherwise: Some(otherwise),
        };
        Waits::Vote(Voting::new(put, at, reading))
    } else {
        Waits::First {
            lasts: OPEN_FOR + reading,
            otherwise,
            until: None,
            picked: None,
        }
    }
}
