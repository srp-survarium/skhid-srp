//! The chat's state.
use super::super::player_menu::{Heard, Who};
use super::action::Action as Call;
use super::event::{Action, Answer, Event, Input, Part, Seen};
use super::line::{Line, Moment};
use super::message::{Incoming, Message};
use super::tab::{Draft, Kind, Place, Tab, Window};
use crate::game::TabId;
use crate::native::chat::{Channel, Colour};

#[derive(Default)]
pub(crate) struct Chat {
    /// The player's own name.
    own: Option<String>,
    colours: Vec<(Channel, Colour)>,
    /// In the bar's order, one of each place.
    tabs: Vec<Tab>,
    /// The tab whose window has the focus, and where in it. That window is
    /// up. Its tab is lit, and Enter sends what is typed there.
    chosen: Option<(Place, Part)>,
}

/// How the bottom bar shows a tab.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mark {
    Plain,
    Lit,
    Blinking,
}

#[derive(Clone, Copy)]
enum Step {
    Next,
    Previous,
}

impl Chat {
    /// The new state, and what is to be done then, in order.
    pub fn apply(&mut self, event: Event, now: Moment) -> Vec<Action> {
        let mut out = Vec::new();
        let had_keys = self.has_keys();
        match event {
            Event::Game(message) => self.told(message, now, &mut out),
            Event::RoomEntered(room) => {
                self.remove(Place::Room, &mut out);
                self.add(Kind::Room(room), &mut out);
            }
            Event::RoomLeft => self.remove(Place::Room, &mut out),
            Event::Answered(answer) => self.answered(answer, &mut out),
            Event::Input(input) => self.used(input, &mut out),
        }
        // Told in this one place, so that no way out of a window leaves the
        // lobby without its keys. What the game knows already it ignores.
        match (had_keys, self.has_keys()) {
            (false, true) => out.push(Action::Call(Call::Enter)),
            (true, false) => out.push(Action::Call(Call::Leave)),
            _ => {}
        }
        out
    }

    /// The game gives all keys to the chat while a text of it has the focus.
    fn has_keys(&self) -> bool {
        matches!(self.chosen, Some((_, Part::Lines | Part::Input)))
    }

    fn told(&mut self, message: Message, now: Moment, out: &mut Vec<Action>) {
        match message {
            Message::Colours(colours) => self.colours = colours,
            Message::Player(name) => self.own = Some(name),
            Message::Open(kind) => self.add(kind, out),
            Message::Close(place) => self.remove(place, out),
            Message::Line(line) => self.line(line, now, out),
            Message::Show(place) if self.is_chosen(place) => {
                self.enter(place, Part::Input, out);
                out.push(Action::Type(place));
            }
            Message::Show(place) => self.choose(place, out),
            Message::KeysTaken => self.release(out),
            Message::Next => self.step(Step::Next, out),
            Message::Previous => self.step(Step::Previous, out),
            Message::Send => {
                if let Some((place, _)) = self.chosen {
                    self.send(place, out);
                }
            }
        }
    }

    fn used(&mut self, input: Input, out: &mut Vec<Action>) {
        match input {
            Input::Tab(place, Seen::OnTop) | Input::Hide(place) => self.hide(place, out),
            Input::Tab(place, Seen::Hidden | Seen::Covered) => self.choose(place, out),
            Input::Close(talk) => {
                // The tab goes at once: the game breaks when it is asked to
                // close a talk it has not (0x209F60), as by a second click.
                let place = Place::Talk(talk);
                if self.tab(place).is_some() {
                    self.remove(place, out);
                    out.push(Action::Call(Call::Close(talk.tab())));
                }
            }
            Input::Focus(place, part) => self.enter(place, part, out),
            Input::Leave => self.chosen = None,
            Input::Typed(place, text) => {
                if let Some(tab) = self.tab_mut(place) {
                    tab.draft = Draft::Typed(text);
                }
            }
            Input::Send(place) => self.send(place, out),
            Input::Address(place, name) => {
                self.enter(place, Part::Input, out);
                if self.is_chosen(place)
                    && let Some(tab) = self.tab_mut(place)
                {
                    tab.draft = Draft::Typed(format!("{}, ", name.as_str()));
                    out.extend([Action::Write(place), Action::Type(place)]);
                }
            }
            Input::Menu(place, name) => out.push(Action::Menu(Who::Speaker {
                name: name.as_str().to_owned(),
                heard: match place {
                    Place::Talk(_) => Heard::InTalk,
                    _ => Heard::InChannel,
                },
            })),
        }
    }

    // The tabs.

    fn find(&self, place: Place) -> Result<usize, usize> {
        self.tabs.binary_search_by_key(&place, Tab::place)
    }

    fn tab_mut(&mut self, place: Place) -> Option<&mut Tab> {
        let at = self.find(place).ok()?;
        self.tabs.get_mut(at)
    }

    /// One that is there stays as it is.
    fn add(&mut self, kind: Kind, out: &mut Vec<Action>) {
        let place = kind.place();
        if let Err(at) = self.find(place) {
            self.tabs.insert(at, Tab::new(kind));
            out.push(Action::Added(place));
        }
    }

    fn remove(&mut self, place: Place, out: &mut Vec<Action>) {
        if let Ok(at) = self.find(place) {
            self.tabs.remove(at);
            out.push(Action::Removed(place));
            if self.is_chosen(place) {
                self.release(out);
            }
        }
    }

    /// A line of no tab there is is lost: the clan's of one who is in none,
    /// the room's of one who has just left.
    fn line(&mut self, line: Incoming, now: Moment, out: &mut Vec<Action>) {
        let Some(place) = Place::showing(line.channel) else {
            return;
        };
        let channel = line.channel.kind();
        let colour = self.colours.iter().find(|(of, _)| *of == channel);
        let colour = colour.map_or(Colour::default(), |(_, colour)| *colour);
        let line = Line::new(line, self.own.as_deref(), colour, now);
        let Some(tab) = self.tab_mut(place) else {
            return;
        };
        tab.add(line);
        out.push(Action::Line(place));
        if matches!(place, Place::Talk(_)) && !self.is_chosen(place) {
            out.push(Action::Alert);
        }
    }

    // The windows.

    fn is_chosen(&self, place: Place) -> bool {
        self.chosen.is_some_and(|(chosen, _)| chosen == place)
    }

    /// By its tab: its window comes up over all others, to type a new line.
    fn choose(&mut self, place: Place, out: &mut Vec<Action>) {
        let Some(tab) = self.tab_mut(place) else {
            return;
        };
        out.push(if tab.is_up() {
            Action::Raised(place)
        } else {
            Action::Opened(place)
        });
        tab.window = Window::Up;
        tab.draft = Draft::default();
        self.chosen = Some((place, Part::Input));
        out.extend([Action::Write(place), Action::Type(place)]);
    }

    /// By a press in its window, which a hidden one cannot get.
    fn enter(&mut self, place: Place, part: Part, out: &mut Vec<Action>) {
        if self.tab(place).is_some_and(Tab::is_up) {
            if !self.is_chosen(place) {
                out.push(Action::Raised(place));
            }
            self.chosen = Some((place, part));
        }
    }

    fn release(&mut self, out: &mut Vec<Action>) {
        if self.chosen.take().is_some() {
            out.push(Action::Release);
        }
    }

    fn hide(&mut self, place: Place, out: &mut Vec<Action>) {
        if let Some(tab) = self.tab_mut(place)
            && tab.is_up()
        {
            tab.window = Window::Hidden;
            out.push(Action::Hidden(place));
            self.release(out);
        }
    }

    /// Round the bar. The game asks while the chat has the keys.
    fn step(&mut self, step: Step, out: &mut Vec<Action>) {
        let count = self.tabs.len();
        let at = self.chosen.and_then(|(place, _)| self.find(place).ok());
        let to = match (step, at) {
            (Step::Next, None) => 0,
            (Step::Next, Some(at)) => (at + 1) % count,
            (Step::Previous, None | Some(0)) => count.saturating_sub(1),
            (Step::Previous, Some(at)) => at - 1,
        };
        if let Some(tab) = self.tabs.get(to)
            && at != Some(to)
        {
            self.choose(tab.place(), out);
        }
    }

    // What is typed.

    fn send(&mut self, place: Place, out: &mut Vec<Action>) {
        if let Some(tab) = self.tab_mut(place)
            && let Draft::Typed(text) = &tab.draft
            && !text.is_empty()
        {
            let text = text.clone();
            tab.draft = Draft::Sent(text.clone());
            out.push(Action::Call(Call::Say {
                text,
                channel: place.says(),
            }));
        }
    }

    /// The line itself comes as any other, before this.
    fn answered(&mut self, answer: Answer, out: &mut Vec<Action>) {
        for tab in &mut self.tabs {
            if let Draft::Sent(text) = &mut tab.draft {
                let text = std::mem::take(text);
                tab.draft = match answer {
                    Answer::Taken => {
                        out.push(Action::Write(tab.kind.place()));
                        Draft::default()
                    }
                    Answer::Refused => Draft::Typed(text),
                };
            }
        }
    }

    // What the picture shows.

    /// In the order of the bottom bar.
    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn tab(&self, place: Place) -> Option<&Tab> {
        self.tabs.get(self.find(place).ok()?)
    }

    pub fn mark(&self, tab: &Tab) -> Mark {
        match tab.window {
            Window::Unread => Mark::Blinking,
            Window::Up if self.is_chosen(tab.place()) => Mark::Lit,
            Window::Up | Window::Hidden => Mark::Plain,
        }
    }

    /// The tab that is lit, and what of its window has the focus: with the
    /// input the arrow beside it is bright.
    pub fn chosen(&self) -> Option<(&Tab, Part)> {
        let (place, part) = self.chosen?;
        Some((self.tab(place)?, part))
    }

    /// The answer to `Question::ActiveTab`.
    pub fn active_tab(&self) -> Option<TabId> {
        self.chosen.map(|(place, _)| place.tab())
    }

    /// Whether the chat has the text box `Question::Typing` asks of.
    pub fn is_typing(&self) -> bool {
        matches!(self.chosen, Some((_, Part::Input)))
    }
}
