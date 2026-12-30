//! Another player's information without its picture. An answer names nobody,
//! so one ask is on its way at a time, and whom it is about is known here.
use super::super::action::{Action, Sound};
use super::super::ids::{BranchId, SkillId};
use super::super::rooms::event::Who;
use super::super::skills::board::Board;
use super::super::skills::state::Skills;
use super::event::{Event, Input};
use super::message::{Kit, Message};
use std::time::Duration;
use ui_model::slots::Slot;

/// The server answers at once or never: for a place nobody has, or a member
/// who has left the room.
const PATIENCE: Duration = Duration::from_secs(3);

/// The names their owner gave the things in the kits, by the kit's place.
type Names = Vec<(usize, Slot, String)>;

/// Told just before the kits they are of.
#[derive(Default, Debug)]
struct Before {
    names: Names,
    /// `None`: none were told, for a bot of the results.
    ranks: Option<Vec<(SkillId, u8)>>,
}

/// The skills' window beside that of the kits.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Beside {
    Hidden,
    Shown,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Ranks {
    ranks: Vec<(SkillId, u8)>,
    /// The tree whose tab is lit.
    pub branch: BranchId,
    pub beside: Beside,
}

impl Ranks {
    /// `None` when they are not of these trees: there is no Skills button
    /// then.
    pub fn board<'a>(&self, trees: &'a Skills) -> Option<Board<'a>> {
        trees.board_of(&self.ranks)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Information {
    pub name: String,
    /// One at least.
    kits: Vec<Kit>,
    /// The place of the one whose tab is lit.
    chosen: usize,
    names: Names,
    /// `None` for one without skills to show.
    pub skills: Option<Ranks>,
}

impl Information {
    pub fn kits(&self) -> &[Kit] {
        &self.kits
    }

    pub fn chosen(&self) -> usize {
        self.chosen
    }

    /// Whose things are shown.
    pub fn kit(&self) -> &Kit {
        &self.kits[self.chosen]
    }

    /// The name its owner gave what is in that slot of the kit shown.
    /// `None`: it has its own.
    pub fn name_in(&self, slot: Slot) -> Option<&str> {
        let mut names = self.names.iter();
        let name = names.find(|(kit, of, _)| (*kit, *of) == (self.chosen, slot));
        name.map(|(_, _, name)| name.as_str())
    }
}

#[derive(Debug)]
enum Stage {
    Closed,
    Asked {
        who: Who,
        since: Duration,
    },
    /// The answer on its way is not wanted any more. Until it has come no
    /// other could be told from it, so the next ask waits.
    Outdated {
        since: Duration,
        next: Option<Who>,
    },
    Shown(Box<Information>),
}

/// What there is to draw.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Window<'a> {
    Closed,
    /// Asked for, and not told. The old window drew nothing yet.
    Waiting(&'a Who),
    Shown(&'a Information),
}

#[derive(Debug)]
pub(crate) struct PlayerInfo {
    stage: Stage,
    before: Before,
}

impl PlayerInfo {
    pub fn new() -> Self {
        Self {
            stage: Stage::Closed,
            before: Before::default(),
        }
    }

    /// The new state, and what to do then, in order.
    pub fn apply(&mut self, event: Event, now: Duration) -> Vec<Action> {
        let mut actions = self.given_up(now);
        actions.extend(match event {
            Event::Told(message) => self.told(message, now),
            Event::Ask(who) => self.ask(who, now),
            Event::Results => {
                self.unwanted();
                Vec::new()
            }
            Event::Input(input) => {
                self.used(input);
                Vec::new()
            }
            Event::Clock => Vec::new(),
        });
        actions
    }

    /// An ask without an answer for so long never gets one.
    fn given_up(&mut self, now: Duration) -> Vec<Action> {
        match &self.stage {
            Stage::Asked { since, .. } | Stage::Outdated { since, .. }
                if now.saturating_sub(*since) >= PATIENCE => {}
            _ => return Vec::new(),
        }
        match std::mem::replace(&mut self.stage, Stage::Closed) {
            Stage::Outdated {
                next: Some(next), ..
            } => self.send(next, now),
            _ => Vec::new(),
        }
    }

    fn told(&mut self, message: Message, now: Duration) -> Vec<Action> {
        match message {
            Message::Names(page) => {
                if page.page == 0 {
                    self.before.names.clear();
                }
                self.before.names.extend(page.names);
                Vec::new()
            }
            Message::Skills(ranks) => {
                self.before.ranks = Some(ranks);
                Vec::new()
            }
            Message::Kits(kits) => self.answered(kits, now),
        }
    }

    fn answered(&mut self, kits: Vec<Kit>, now: Duration) -> Vec<Action> {
        let Before { names, ranks } = std::mem::take(&mut self.before);
        match std::mem::replace(&mut self.stage, Stage::Closed) {
            Stage::Asked { who, .. } if !kits.is_empty() => {
                self.stage = Stage::Shown(Box::new(Information {
                    name: who.name,
                    kits,
                    chosen: 0,
                    names,
                    skills: ranks.map(|ranks| Ranks {
                        ranks,
                        branch: BranchId(0),
                        beside: Beside::Hidden,
                    }),
                }));
                vec![Action::Sound(Sound::Message)]
            }
            Stage::Outdated {
                next: Some(next), ..
            } => self.send(next, now),
            // It comes too late.
            shown @ Stage::Shown(_) => {
                self.stage = shown;
                Vec::new()
            }
            Stage::Asked { .. } | Stage::Outdated { next: None, .. } | Stage::Closed => Vec::new(),
        }
    }

    fn ask(&mut self, who: Who, now: Duration) -> Vec<Action> {
        match self.stage {
            Stage::Asked { since, .. } | Stage::Outdated { since, .. } => {
                let next = Some(who);
                self.stage = Stage::Outdated { since, next };
                Vec::new()
            }
            Stage::Closed | Stage::Shown(_) => self.send(who, now),
        }
    }

    fn send(&mut self, who: Who, now: Duration) -> Vec<Action> {
        let call = Action::PlayerInfo(who.kits);
        self.stage = Stage::Asked { who, since: now };
        vec![call]
    }

    fn unwanted(&mut self) {
        match self.stage {
            Stage::Asked { since, .. } | Stage::Outdated { since, .. } => {
                self.stage = Stage::Outdated { since, next: None };
            }
            Stage::Closed | Stage::Shown(_) => {}
        }
    }

    fn used(&mut self, input: Input) {
        let Stage::Shown(shown) = &mut self.stage else {
            return;
        };
        match (input, &mut shown.skills) {
            (Input::Kit(place), _) => {
                if place < shown.kits.len() {
                    shown.chosen = place;
                }
            }
            (Input::Skills, Some(skills)) => {
                skills.beside = match skills.beside {
                    Beside::Hidden => Beside::Shown,
                    Beside::Shown => Beside::Hidden,
                };
            }
            (Input::Branch(branch), Some(skills)) => skills.branch = branch,
            (Input::Skills | Input::Branch(_), None) => {}
            (Input::Close, _) => self.stage = Stage::Closed,
        }
    }

    pub fn window(&self) -> Window<'_> {
        match &self.stage {
            Stage::Closed | Stage::Outdated { next: None, .. } => Window::Closed,
            Stage::Asked { who, .. }
            | Stage::Outdated {
                next: Some(who), ..
            } => Window::Waiting(who),
            Stage::Shown(information) => Window::Shown(information),
        }
    }
}
