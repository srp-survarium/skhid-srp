//! The Players window without its picture. Its rows come in pages, and each
//! says its own place: that, and not the order of the answers, puts it into
//! the list.
use super::super::player_info::action::Action as Kits;
use super::super::player_menu::Who;
use super::super::rooms::event::Who as Listed;
use super::action::Action as Call;
use super::event::{Action, Event, Input, Tab};
use super::message::{Message, Place, Player};
use std::collections::BTreeMap;
use std::ops::Range;

/// The players of a tab, at most.
const LEAGUE: u32 = 100;
/// Of them before the player's own.
const BEFORE: u32 = 50;
/// The rows in sight.
const SIGHT: u32 = 20;
/// Rows asked for with them, on each side.
const BEYOND: u32 = 5;
/// The list moves by more than this before rows are asked for.
const STEP: u32 = 3;

#[derive(Clone, PartialEq, Eq, Debug)]
enum Line {
    Asked,
    Told(Player),
}

/// What is asked and told since the window opened. Places are counted from
/// 0 here, as pages are asked for.
#[derive(Debug, Default)]
struct Open {
    /// Where the tab's list starts.
    from: u32,
    /// The first row in sight when rows were asked for last.
    sight: u32,
    lines: BTreeMap<Place, Line>,
}

#[derive(Debug, Default)]
pub(crate) struct Players {
    /// All there are. The game tells it at a sign-in, and as they become more.
    count: u32,
    own: Option<Player>,
    /// It stays chosen when the window closes.
    tab: Tab,
    /// `None`: the window is closed, and nothing is asked.
    open: Option<Open>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Row<'a> {
    pub player: &'a Player,
    /// It is lit.
    pub is_own: bool,
}

/// The list of the tab.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Page<'a> {
    /// The window is closed, or nobody is ranked.
    Unasked,
    /// None of its rows has come.
    Waiting,
    /// A line for each place, from the tab's first on. `None`: its row has
    /// not come, or is not in sight and not asked for.
    Shown(Vec<Option<Row<'a>>>),
}

impl Players {
    /// The new state, and what to do then, in order.
    pub fn apply(&mut self, event: Event) -> Vec<Action> {
        match event {
            Event::Told(message) => self.told(message),
            Event::SignedIn => {
                if let Some(open) = &mut self.open {
                    open.lines.retain(|_, line| *line != Line::Asked);
                }
                self.ask_wanted()
            }
            Event::Input(input) => self.used(input),
        }
    }

    fn told(&mut self, message: Message) -> Vec<Action> {
        match message {
            // Whichever ask it answers, its rows are the newest.
            Message::Page(players) => {
                if let Some(open) = &mut self.open {
                    let line = |player: Player| (player.place, Line::Told(player));
                    open.lines.extend(players.into_iter().map(line));
                }
                Vec::new()
            }
            Message::Total(count) => {
                self.count = count;
                self.ask_wanted()
            }
            Message::Own(own) => {
                let place = |player: &Option<Player>| player.as_ref().map(|own| own.place);
                let moved = place(&own) != place(&self.own);
                self.own = own;
                if moved && self.tab == Tab::Mine {
                    self.turn()
                } else {
                    Vec::new()
                }
            }
        }
    }

    fn used(&mut self, input: Input) -> Vec<Action> {
        match input {
            Input::Open => {
                self.open = Some(Open::default());
                // The server answers a page from the first place on with the
                // count and the own row too, so this one is asked whatever
                // the tab.
                let mut actions = self.ask(0..LEAGUE);
                if self.tab == Tab::Mine {
                    actions.extend(self.turn());
                }
                actions
            }
            Input::Close => {
                self.open = None;
                Vec::new()
            }
            Input::Tab(tab) => {
                self.tab = tab;
                self.turn()
            }
            Input::Scroll(row) => match &mut self.open {
                Some(open) if row.abs_diff(open.sight) > STEP => {
                    open.sight = row;
                    self.ask_wanted()
                }
                Some(_) | None => Vec::new(),
            },
            Input::Menu(place) => {
                let open = self.open.as_ref();
                match open.and_then(|open| open.lines.get(&place)) {
                    Some(Line::Told(player)) => vec![menu(player)],
                    Some(Line::Asked) | None => Vec::new(),
                }
            }
            Input::OwnMenu => self.own.iter().map(menu).collect(),
        }
    }

    /// To where the tab's list begins.
    fn turn(&mut self) -> Vec<Action> {
        let count = self.count;
        let Some(open) = &mut self.open else {
            return Vec::new();
        };
        (open.from, open.sight) = match (self.tab, &self.own) {
            (Tab::Mine, Some(own)) => {
                let place = own.place.0.get();
                let from = place
                    .saturating_sub(BEFORE)
                    .min(count.saturating_sub(LEAGUE));
                let last = (count - from).min(LEAGUE).saturating_sub(SIGHT);
                (from, (place - from).saturating_sub(SIGHT / 2).min(last))
            }
            (Tab::Mine, None) | (Tab::Top, _) => (0, 0),
        };
        let scroll = Action::Scroll(open.sight);
        let mut actions = self.ask_wanted();
        actions.push(scroll);
        actions
    }

    fn ask_wanted(&mut self) -> Vec<Action> {
        let Some(Open { from, sight, .. }) = self.open else {
            return Vec::new();
        };
        let league = from..from + LEAGUE;
        self.ask(match self.tab {
            Tab::Top => league,
            Tab::Mine => {
                let first = from + sight;
                let wanted = first.saturating_sub(BEYOND)..first + SIGHT + BEYOND;
                wanted.start.max(league.start)..wanted.end.min(league.end)
            }
        })
    }

    /// One page with all of these that are neither told nor on their way.
    fn ask(&mut self, places: Range<u32>) -> Vec<Action> {
        let Some(open) = &mut self.open else {
            return Vec::new();
        };
        let places = places.start..places.end.min(self.count);
        let is_missing = |index: &u32| !open.lines.contains_key(&Place::at(*index));
        let Some(from) = places.clone().find(is_missing) else {
            return Vec::new();
        };
        let last = places.rev().find(is_missing).unwrap_or(from);
        for index in from..=last {
            open.lines.entry(Place::at(index)).or_insert(Line::Asked);
        }
        // No page is longer than a league.
        let count = (last - from + 1) as u8;
        vec![Action::Call(Call::Ask { from, count })]
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }

    pub fn page(&self) -> Page<'_> {
        let Some(open) = &self.open else {
            return Page::Unasked;
        };
        let league = open.from..self.count.min(open.from + LEAGUE);
        if league.is_empty() {
            return Page::Unasked;
        }
        let row = |index| match open.lines.get(&Place::at(index))? {
            Line::Told(player) => Some(Row {
                player,
                // No two players have the same name.
                is_own: self.own.as_ref().is_some_and(|own| own.name == player.name),
            }),
            Line::Asked => None,
        };
        let rows: Vec<_> = league.map(row).collect();
        if rows.iter().any(Option::is_some) {
            Page::Shown(rows)
        } else {
            Page::Waiting
        }
    }

    /// The box with the player's own place. `None` until it is told.
    pub fn own(&self) -> Option<&Player> {
        self.own.as_ref()
    }

    /// The number of all players, beside it.
    pub fn count(&self) -> u32 {
        self.count
    }
}

fn menu(player: &Player) -> Action {
    Action::Menu(Who::Listed(Listed {
        name: player.name.clone(),
        kits: Kits::Ranked(player.place),
    }))
}
