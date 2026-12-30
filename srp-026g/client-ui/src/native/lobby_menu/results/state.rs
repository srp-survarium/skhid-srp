//! The results without their picture: one state, changed by what the game
//! tells, the parts around it and the player.
use super::super::ids::MatchId;
use super::super::notifications::notice::PastMatch;
use super::super::player_info::action::Action as Kits;
use super::super::player_menu::Who;
use super::super::rooms::event::Who as Listed;
use super::action::CardUse;
use super::card::{Cards, Slot, Step, Want};
use super::event::{Action, CardCall, CardFor, Event, Input};
use super::listing::{Player, PlayerId, Whose};
use super::message::{Report, Spent};
use super::totals::Totals;
use std::collections::BTreeMap;

/// A match since the game was started. History opens any of them again.
#[derive(Debug)]
struct Kept {
    report: Report,
    /// On supplies, after the match.
    spent: Vec<Spent>,
    slot: Slot,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Window {
    Closed,
    /// The spinner turns until the report comes.
    Waiting,
    /// One of `Results::reports`. That of the match just over and one of
    /// History are shown the same.
    Shown {
        id: MatchId,
        lit: Option<PlayerId>,
    },
}

#[derive(Debug)]
pub(crate) struct Results {
    reports: BTreeMap<MatchId, Kept>,
    window: Window,
    /// The last told, for the report that may follow.
    spent: Vec<Spent>,
    cards: Option<Cards>,
    /// The match a card was last wanted for: the only one whose slot waits
    /// for something.
    card_for: Option<MatchId>,
}

/// What the window shows of a report.
#[derive(Clone, Debug)]
pub(crate) struct Shown<'a> {
    pub report: &'a Report,
    pub spent: &'a [Spent],
    /// The table's last row, and the three numbers of the corner.
    pub gave: Totals,
    /// The player's own row until another is pressed.
    pub lit: Option<PlayerId>,
    pub slot: &'a Slot,
}

#[derive(Clone, Debug)]
pub(crate) enum View<'a> {
    Closed,
    Waiting,
    Shown(Shown<'a>),
}

impl Results {
    pub fn new() -> Self {
        Self {
            reports: BTreeMap::new(),
            window: Window::Closed,
            spent: Vec::new(),
            cards: None,
            card_for: None,
        }
    }

    /// The new state, and what to do then, in order.
    pub fn apply(&mut self, event: Event) -> Vec<Action> {
        match event {
            Event::Over => self.open(Window::Waiting),
            Event::RangeOver => self.close(),
            Event::Report {
                report,
                takes_card,
                at,
            } => {
                let id = report.id;
                let spent = std::mem::take(&mut self.spent);
                let gave = Totals::of(&report, &spent);
                let line = PastMatch::new(&report, gave, at);
                let slot = if takes_card { Slot::Open } else { Slot::Shut };
                let kept = Kept {
                    report: *report,
                    spent,
                    slot,
                };
                self.reports.insert(id, kept);
                if self.window == Window::Waiting {
                    self.show(id);
                }
                vec![Action::Match(line)]
            }
            Event::Spent(spent) => {
                self.spent = spent;
                Vec::new()
            }
            Event::Reopen(id) => self.show(id),
            Event::Cards(cards) => {
                self.cards = cards;
                self.answered(Step::Inventory)
            }
            Event::CardBought(id) => self.wanted(id, Step::Bought),
            Event::CardCall(CardCall::Sent) => self.answered(Step::Sent),
            Event::CardCall(CardCall::Dropped) => self.answered(Step::Dropped),
            Event::Refused => self.answered(Step::Refused),
            Event::Card(prize) => self.answered(Step::Gave(prize)),
            Event::SignedIn => self.answered(Step::SignedIn),
            Event::Input(input) => self.used(input),
        }
    }

    fn used(&mut self, input: Input) -> Vec<Action> {
        match (input, self.window) {
            (_, Window::Closed) => Vec::new(),
            (Input::Close, _) => self.close(),
            (_, Window::Waiting) => Vec::new(),
            (Input::Card, Window::Shown { id, .. }) => self.wanted(id, Step::Pressed),
            (Input::BuyCards, _) => vec![Action::BuyCard(CardFor::Keeping)],
            (Input::Row(player), Window::Shown { id, .. }) => {
                if let Some(player) = self.player(id, player) {
                    let lit = Some(player.id);
                    self.window = Window::Shown { id, lit };
                }
                Vec::new()
            }
            (Input::Look(player), Window::Shown { id, .. }) => {
                let listed = |player: &Player| Listed {
                    name: player.name.clone(),
                    kits: Kits::Reported {
                        id,
                        player: player.id,
                    },
                };
                let player = self.player(id, player).map(listed);
                player.map(Action::Information).into_iter().collect()
            }
            (Input::Menu(player), Window::Shown { id, .. }) => match self.player(id, player) {
                Some(player) if player.whose == Whose::Another => {
                    let name = player.name.clone();
                    vec![Action::Menu(Who::Reported { name })]
                }
                Some(_) | None => Vec::new(),
            },
        }
    }

    fn player(&self, id: MatchId, player: PlayerId) -> Option<&Player> {
        self.reports.get(&id)?.report.listing.player(player)
    }

    fn open(&mut self, window: Window) -> Vec<Action> {
        match std::mem::replace(&mut self.window, window) {
            Window::Closed => vec![Action::Opened],
            Window::Waiting | Window::Shown { .. } => Vec::new(),
        }
    }

    /// The game is told also when nothing was open: it takes the range's
    /// results for open.
    fn close(&mut self) -> Vec<Action> {
        match std::mem::replace(&mut self.window, Window::Closed) {
            Window::Closed => vec![Action::Close],
            Window::Waiting | Window::Shown { .. } => vec![Action::Close, Action::Closed],
        }
    }

    fn show(&mut self, id: MatchId) -> Vec<Action> {
        let Some(kept) = self.reports.get(&id) else {
            return Vec::new();
        };
        let lit = kept.report.listing.own().map(|own| own.id);
        if self.card_for != Some(id) {
            self.answered(Step::Left);
        }
        self.open(Window::Shown { id, lit })
    }

    /// Something is done to that match's slot. One waits at a time.
    fn wanted(&mut self, id: MatchId, step: Step) -> Vec<Action> {
        let last = self.card_for.and_then(|id| self.reports.get(&id));
        if last.is_some_and(|kept| kept.slot.is_under_way()) {
            return Vec::new();
        }
        self.card_for = Some(id);
        self.answered(step)
    }

    /// Something happens to the slot that waits, if any does.
    fn answered(&mut self, step: Step) -> Vec<Action> {
        let Some(id) = self.card_for else {
            return Vec::new();
        };
        let Some(kept) = self.reports.get_mut(&id) else {
            return Vec::new();
        };
        let slot = std::mem::replace(&mut kept.slot, Slot::Shut);
        let (slot, want) = slot.step(step, self.cards);
        kept.slot = slot;
        let want = want.map(|want| match want {
            Want::Use(card) => Action::UseCard(CardUse { id, card }),
            Want::Buy => Action::BuyCard(CardFor::Match(id)),
        });
        want.into_iter().collect()
    }

    pub fn view(&self) -> View<'_> {
        match self.window {
            Window::Closed => View::Closed,
            Window::Waiting => View::Waiting,
            Window::Shown { id, lit } => {
                let Kept {
                    report,
                    spent,
                    slot,
                } = &self.reports[&id];
                View::Shown(Shown {
                    report,
                    spent,
                    gave: Totals::of(report, spent),
                    lit,
                    slot,
                })
            }
        }
    }

    /// They cover every window, take Esc, and make dialogs wait.
    pub fn are_open(&self) -> bool {
        self.window != Window::Closed
    }

    /// The number beside the slot.
    pub fn cards(&self) -> u32 {
        self.cards.map_or(0, |cards| cards.count.get())
    }
}
