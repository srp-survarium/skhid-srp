//! A talk and a fight. Unless it says `on-fight ignore`, a talk is closed while its speaker or one who hears it is
//! threatened ([`crate::watch::Sight::threatened`]), and does not open then. Once nobody has been threatened for a while it
//! opens, or goes on where it was. `on-fight stop` cuts a talk that is open for good.

use std::collections::BTreeSet;
use std::time::Duration;

use mission::Text;
use mission::story::{Deed, Step};
use mission::talk::Talk;
use mission::words::OnFight;

use super::{Open, Readers, Scenes, Waits, near_to, note, pages, speaker};
use crate::in_play::Scene;
use crate::run::{Round, Run};

/// So long nobody is threatened before a talk that a fight has closed opens again (a choice: longer than a foe is out of
/// sight as he changes his cover).
const QUIET_BEFORE: Duration = Duration::from_secs(5);

/// A talk that a fight keeps closed.
#[derive(Clone, Copy)]
pub(super) struct HeldOff {
    /// Since when nobody has been threatened.
    quiet_since: Duration,
    /// Whether it had been open before: else it opens from its beginning.
    pub had_opened: bool,
}

impl HeldOff {
    pub fn new(at: Duration, had_opened: bool) -> HeldOff {
        HeldOff {
            quiet_since: at,
            had_opened,
        }
    }
}

/// What a fight does to this talk.
fn on_fight(talk: &Talk) -> OnFight {
    talk.on_fight.as_ref().map_or(OnFight::Pause, |fight| fight.does)
}

/// Whether a fight keeps this talk from going on: its speaker or one of these is threatened.
pub(super) fn is_kept_off(talk: &Talk, hearers: &BTreeSet<usize>, scene: &Scene) -> bool {
    let speaker = scene.around.place_of(&talk.with);
    let mut places = speaker.iter().chain(hearers);
    on_fight(talk) != OnFight::Ignore && places.any(|place| scene.sight.threatened.contains(place))
}

impl Scenes {
    /// Closes the open talk when a fight comes near, and opens it again when it has been quiet for a while.
    pub(super) fn heed_the_fight(&mut self, run: &mut Run, scene: &Scene, readers: &Readers, round: &mut Round) {
        // The story's own choices are not a talk with a man: no fight closes them.
        let Some(name) = self.talk_name() else {
            return;
        };
        let Some(open) = &mut self.open else {
            return;
        };
        let mission = run.shared_mission();
        let talk = &mission.talks[&name];
        let Some(held_off) = &mut open.held_off else {
            if is_kept_off(talk, &open.hearers, scene) {
                match on_fight(talk) {
                    OnFight::Stop => self.cut_off(None, run, scene, round),
                    OnFight::Pause | OnFight::Ignore => self.holds_off(scene, round),
                }
            }
            return;
        };
        let near = near_to(&talk.with, scene);
        if is_kept_off(talk, &near, scene) {
            held_off.quiet_since = scene.sight.at;
        } else if !near.is_empty() && scene.sight.at.saturating_sub(held_off.quiet_since) >= QUIET_BEFORE {
            let had_opened = held_off.had_opened;
            open.held_off = None;
            if had_opened {
                let resume = talk.on_fight.as_ref().and_then(|fight| fight.resume.as_ref());
                open.takes_up(resume, talk, scene.sight.at);
            }
            self.shows(near, run, scene, readers, round);
        }
    }

    /// Closes the open talk until the fight is over; it stays where it is.
    fn holds_off(&mut self, scene: &Scene, round: &mut Round) {
        let Some(name) = self.talk_name() else {
            return;
        };
        self.tell_the_end();
        let Some(open) = &mut self.open else {
            return;
        };
        note(round, scene, &name, false);
        open.hearers.clear();
        open.away_since = None;
        open.held_off = Some(HeldOff::new(scene.sight.at, true));
    }
}

impl Open {
    /// Sets the talk to go on where it was: what its speaker says on coming back to it, and the line that he was saying,
    /// before what was still to come. With nothing to say on coming back he says his last line again.
    fn takes_up(&mut self, resume: Option<&Text>, talk: &Talk, at: Duration) {
        let was_reading = matches!(self.waits, Waits::Read(_));
        let last = self.words.take().filter(|_| was_reading || resume.is_none());
        let resume_step = resume.map(|line| say(speaker(talk), line.clone()));
        let last_step = last.map(|said| say(said.speaker, said.line));
        for step in [last_step, resume_step].into_iter().flatten() {
            self.ahead.push_front(step);
        }
        // The question stood over its answer, not over what is said on coming back.
        if resume.is_some() {
            self.question = None;
        }
        self.pages = pages(self.ahead.iter());
        self.page = 0;
        self.rows.clear();
        self.waits = Waits::Read(at);
    }
}

fn say(speaker: mission::Speaker, line: Text) -> Step {
    Step::Deed(Deed::Say {
        speaker,
        line,
        gesture: None,
        shares: Vec::new(),
    })
}
