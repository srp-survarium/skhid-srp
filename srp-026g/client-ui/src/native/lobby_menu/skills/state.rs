//! The skills without their picture: one state, changed by the game, the
//! server's list and the player, and the call it makes then.
use super::super::action::Few;
use super::super::ids::{BranchId, Level, SkillId};
use super::super::kits::loadouts::{Asked, Build, BuildRanks, Loadouts, SetPoints};
use super::action::{Action, Points, Ranks as Bought};
use super::board::Board;
use super::event::{Event, Input};
use super::message::{Branch, Message};
use super::ranks::Ranks;
use super::tree::Tree;
use std::borrow::Cow;
use std::time::Duration;

/// A request shown as done, until the server's list answers it.
#[derive(Clone, Copy, Debug)]
struct Pending<T> {
    what: T,
    since: Duration,
}

impl<T: PartialEq> Pending<T> {
    /// What is left of it once a list has come. One without an answer for
    /// so long is lost.
    fn after(self, answered: Option<T>, now: Duration) -> Option<Self> {
        const WAITS: Duration = Duration::from_secs(5);
        let lost = now.saturating_sub(self.since) > WAITS;
        (answered.as_ref() != Some(&self.what) && !lost).then_some(self)
    }
}

/// The icon that names a build, `None` for its highest skill's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Icon {
    build: Build,
    skill: Option<SkillId>,
}

#[derive(Clone, Debug)]
struct Listed {
    builds: [BuildRanks; 5],
    /// The build of the loadout worn.
    worn: Build,
    set_points: Vec<SetPoints>,
    chosen: Option<Pending<Build>>,
    named: Option<Pending<Icon>>,
}

impl Listed {
    fn shown(&self) -> Build {
        self.chosen.map_or(self.worn, |chosen| chosen.what)
    }

    fn icon(&self, build: Build) -> Option<SkillId> {
        match self.named {
            Some(named) if named.what.build == build => named.what.skill,
            _ => self.builds[build.index()].icon,
        }
    }

    fn gives(&self, branch: BranchId) -> bool {
        self.set_points.iter().any(|set| set.branch == branch)
    }
}

#[derive(Clone, Debug)]
enum Builds {
    /// The server has not sent its list. The game has given the ranks of
    /// the build worn, and nothing else is known.
    Unlisted(Vec<(SkillId, u8)>),
    Listed(Box<Listed>),
}

/// What the player did to the build shown.
#[derive(Clone, Debug)]
enum Edit {
    None,
    /// Not confirmed.
    Open(Ranks),
    /// Confirmed. The game's next ranks are the answer.
    Sent(Ranks),
}

/// A point not taken back.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Refusal {
    pub skill: SkillId,
    /// The skills whose row it holds open.
    pub holds: Vec<SkillId>,
}

/// What an edit was made on.
#[derive(PartialEq)]
struct Ground {
    build: Option<Build>,
    ranks: Ranks,
    set_points: Vec<(BranchId, u8)>,
}

/// A build's button.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Button {
    pub build: Build,
    /// The skill the player named it by, outlined in the picker.
    pub named: Option<SkillId>,
    /// The skill whose icon it shows, `None` for a build without ranks.
    pub icon: Option<SkillId>,
    /// Its own points.
    pub spent: u32,
}

pub(crate) struct Skills {
    tree: Tree,
    /// The tabs' names.
    names: Vec<(BranchId, String)>,
    level: Level,
    builds: Builds,
    edit: Edit,
    open: BranchId,
    refusal: Option<Refusal>,
}

impl Skills {
    pub fn new() -> Self {
        Self {
            tree: Tree::default(),
            names: Vec::new(),
            level: Level(0),
            builds: Builds::Unlisted(Vec::new()),
            edit: Edit::None,
            open: BranchId(0),
            refusal: None,
        }
    }

    /// The new state, and the call to make then.
    pub fn apply(&mut self, event: Event<'_>, now: Duration) -> Option<Action> {
        match event {
            Event::Game(message) => {
                self.told(message);
                None
            }
            Event::Level(level) => {
                self.level = level;
                None
            }
            Event::Loadouts(list) => {
                self.listed(list, now);
                None
            }
            Event::Input(input) => self.used(input, now),
        }
    }

    // The game and the server.

    fn told(&mut self, message: Message) {
        match message {
            Message::Tree(skills) => {
                self.tree = Tree::new(skills);
                self.drop_edit();
            }
            // The answer to Confirm and to Reset too, taken or refused.
            Message::Ranks(mut ranks) => {
                ranks.retain(|&(_, ranks)| ranks > 0);
                match &mut self.builds {
                    Builds::Unlisted(worn) => *worn = ranks,
                    Builds::Listed(list) => list.builds[list.worn.index()].ranks = ranks,
                }
                self.drop_edit();
            }
            // Their points are the ranks', which come with them.
            Message::Branches(branches) => {
                let name = |branch: Branch| (branch.id, branch.name);
                self.names = branches.into_iter().map(name).collect();
            }
        }
    }

    /// An edit stays while what it was made on does.
    fn listed(&mut self, list: &Loadouts, now: Duration) {
        let before = self.ground();
        let (chosen, named) = match &self.builds {
            Builds::Unlisted(_) => (None, None),
            Builds::Listed(old) => (old.chosen, old.named),
        };
        let asked = list.answer.map(|answer| answer.asked);
        self.builds = Builds::Listed(Box::new(Listed {
            builds: list.builds.clone(),
            worn: list.worn(),
            set_points: list.set_points.clone(),
            chosen: chosen.and_then(|chosen| {
                let answered = match asked {
                    Some(Asked::Build(build)) => Some(build),
                    _ => None,
                };
                chosen.after(answered, now)
            }),
            named: named.and_then(|named| {
                // The list names the build, and has its icon.
                let answered = match asked {
                    Some(Asked::Icon(build)) if build == named.what.build => Some(named.what),
                    _ => None,
                };
                named.after(answered, now)
            }),
        }));
        if self.ground() != before {
            self.drop_edit();
        }
    }

    fn drop_edit(&mut self) {
        self.edit = Edit::None;
        self.refusal = None;
    }

    fn ground(&self) -> Ground {
        let points = |set: &SetPoints| (set.branch, set.points);
        Ground {
            build: self.shown(),
            ranks: self.settled(),
            set_points: self.set_points().iter().map(points).collect(),
        }
    }

    // The player.

    fn used(&mut self, input: Input, now: Duration) -> Option<Action> {
        match input {
            Input::Open(branch) => {
                self.open = branch;
                self.refusal = None;
                None
            }
            Input::Pick(skill) => {
                let picked = self.board().pick(skill);
                if let Some(ranks) = picked {
                    self.change(ranks);
                }
                None
            }
            Input::TakeBack(skill) => {
                let taken = self.board().take_back(skill);
                match taken {
                    None => {}
                    Some(Ok(ranks)) => self.change(ranks),
                    Some(Err(holds)) => self.refusal = Some(Refusal { skill, holds }),
                }
                None
            }
            Input::Leave => {
                self.refusal = None;
                None
            }
            Input::Confirm => self.confirm(),
            Input::Cancel => {
                if self.is_changed() {
                    self.drop_edit();
                }
                None
            }
            Input::Reset => self.can_reset().then_some(Action::Reset(self.open)),
            Input::Choose(build) => self.choose(build, now),
            Input::Name(build, skill) => self.name(build, skill, now),
        }
    }

    fn change(&mut self, ranks: Ranks) {
        self.edit = if ranks == self.settled() {
            Edit::None
        } else {
            Edit::Open(ranks)
        };
    }

    fn confirm(&mut self) -> Option<Action> {
        let Edit::Open(ranks) = &self.edit else {
            return None;
        };
        // A rank costs a point, so there are never more than the call takes.
        let whole = Few::new(self.bought(ranks))?;
        self.edit = Edit::Sent(ranks.clone());
        Some(Action::Apply(whole))
    }

    /// The build whole, as Confirm sends it: the skills in the game's order,
    /// own ranks before a set's, and last the ranks of sets that nobody
    /// wears now, which are not shown and stay as they are.
    fn bought(&self, ranks: &Ranks) -> Vec<Bought> {
        let shown = self.tree.skills().iter().flat_map(|skill| {
            let paid = ranks.of(skill.id);
            [
                (skill.id, paid.own, Points::Own),
                (skill.id, paid.set, Points::Set),
            ]
        });
        let kept = self
            .set_ranks(false)
            .map(|(skill, ranks)| (skill, ranks, Points::Set));
        shown
            .chain(kept)
            .filter(|&(_, ranks, _)| ranks > 0)
            .map(|(skill, ranks, with)| Bought { skill, ranks, with })
            .collect()
    }

    fn choose(&mut self, build: Build, now: Duration) -> Option<Action> {
        let Builds::Listed(list) = &mut self.builds else {
            return None;
        };
        if list.shown() == build {
            return None;
        }
        list.chosen = Some(Pending {
            what: build,
            since: now,
        });
        self.drop_edit();
        Some(Action::Choose(build))
    }

    fn name(&mut self, build: Build, skill: SkillId, now: Duration) -> Option<Action> {
        let Builds::Listed(list) = &mut self.builds else {
            return None;
        };
        let skill = Some(skill).filter(|_| list.icon(build) != Some(skill));
        list.named = Some(Pending {
            what: Icon { build, skill },
            since: now,
        });
        Some(Action::Icon { build, skill })
    }

    // What is shown.

    fn set_points(&self) -> &[SetPoints] {
        match &self.builds {
            Builds::Unlisted(_) => &[],
            Builds::Listed(list) => &list.set_points,
        }
    }

    /// The ranks the build shown has bought with sets' points, in the trees
    /// that a set worn gives points to, or in the others.
    fn set_ranks(&self, given: bool) -> impl Iterator<Item = (SkillId, u8)> {
        let list = match &self.builds {
            Builds::Unlisted(_) => None,
            Builds::Listed(list) => Some(list),
        };
        list.into_iter().flat_map(move |list| {
            let is_given = move |id| {
                self.tree
                    .skill(id)
                    .is_some_and(|skill| list.gives(skill.branch))
            };
            let ranks = &list.builds[list.shown().index()].set_ranks;
            ranks
                .iter()
                .copied()
                .filter(move |&(skill, _)| is_given(skill) == given)
        })
    }

    /// The ranks shown without an edit.
    fn settled(&self) -> Ranks {
        let own = match &self.builds {
            Builds::Unlisted(worn) => worn,
            Builds::Listed(list) => &list.builds[list.shown().index()].ranks,
        };
        Ranks::new(own.iter().copied(), self.set_ranks(true))
    }

    /// The trees as they are to be drawn, an edit in them.
    pub fn board(&self) -> Board<'_> {
        let ranks = match &self.edit {
            Edit::None => Cow::Owned(self.settled()),
            Edit::Open(ranks) | Edit::Sent(ranks) => Cow::Borrowed(ranks),
        };
        Board::own(&self.tree, ranks, self.level, self.set_points())
    }

    /// The trees with another player's ranks, `None` when they are not of
    /// these trees.
    pub fn board_of(&self, skills: &[(SkillId, u8)]) -> Option<Board<'_>> {
        Board::of_another(&self.tree, skills)
    }

    /// The tree whose tab is open.
    pub fn open(&self) -> BranchId {
        self.open
    }

    pub fn names(&self) -> &[(BranchId, String)] {
        &self.names
    }

    /// Shown until the pointer leaves its skill.
    pub fn refusal(&self) -> Option<&Refusal> {
        self.refusal.as_ref()
    }

    /// Confirm and Cancel can be pressed.
    pub fn is_changed(&self) -> bool {
        matches!(self.edit, Edit::Open(_))
    }

    /// Reset can be pressed: the server resets a tree with points of the
    /// account's own in it.
    pub fn can_reset(&self) -> bool {
        let settled = self.settled();
        self.tree
            .branch(self.open)
            .any(|skill| settled.of(skill.id).own > 0)
    }

    /// `None` before the server's list, with every build's button grey.
    pub fn shown(&self) -> Option<Build> {
        match &self.builds {
            Builds::Unlisted(_) => None,
            Builds::Listed(list) => Some(list.shown()),
        }
    }

    /// `None` as with `shown`.
    pub fn buttons(&self) -> Option<[Button; 5]> {
        let Builds::Listed(list) = &self.builds else {
            return None;
        };
        Some(Build::ALL.map(|build| {
            let ranks = &list.builds[build.index()].ranks;
            let named = list.icon(build);
            Button {
                build,
                named,
                icon: named.or_else(|| self.highest(ranks)),
                spent: ranks.iter().map(|&(_, ranks)| u32::from(ranks)).sum(),
            }
        }))
    }

    /// The skill with the most ranks, of two alike the one of the deeper
    /// row, then of the lower id.
    fn highest(&self, ranks: &[(SkillId, u8)]) -> Option<SkillId> {
        let row = |skill| self.tree.skill(skill).map(|skill| skill.row);
        ranks
            .iter()
            .max_by_key(|&&(skill, ranks)| (ranks, row(skill), std::cmp::Reverse(skill)))
            .map(|&(skill, _)| skill)
    }
}
