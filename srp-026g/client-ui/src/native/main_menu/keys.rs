//! The keys: the actions the game lists, the table of its key binder with
//! patch 258's holds, and what the Bindings window waits for.
//!
//! The game binds the keys and keeps a second set of them until Apply. The
//! menu names an action, the game waits for a key and says which it became.
#![forbid(unsafe_code)]
use super::{call::Call, message::KeysTold, scale::closed};
use crate::Value as Raw;
use ui_model::{Fault, Reply};

pub(super) mod board;
mod table;
use board::{Board, Room, desk, mouse};
use table::Outcome;
pub(super) use table::{Hold, Key, Table};

/// The game's number of an action: jump is 4.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct Action(pub u32);

/// The binder's code of a key. The mouse's are above 255.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct Code(pub u32);

impl Code {
    /// It ends every wait, so nothing can be bound to it.
    pub const ESCAPE: Self = Self(1);

    fn on_keyboard(self) -> bool {
        self.0 <= 255
    }
}

closed! {
    Group { Lobby, Chat, Match }

    /// The kinds of a match's actions, by which the window sorts and
    /// colours them. The words for them are `HudTexts::key_kinds`.
    Kind { Movement, Combat, Items, Talk, Interface }
}

impl Kind {
    /// `None` for an action a later patch adds without sorting it in here:
    /// it goes under a heading of its own.
    pub fn of(Action(action): Action) -> Option<Self> {
        Some(match action {
            0x04..=0x08 | 0x0B..=0x0E => Self::Movement,
            // The weapon, its sights and reticle, melee, use and drop.
            0x09 | 0x0A | 0x1D | 0x1E | 0x21 | 0x23..=0x2A | 0x35 | 0x36 | 0x5A | 0x5C..=0x62 => {
                Self::Combat
            }
            0x20 | 0x39..=0x3E | 0x4A..=0x59 => Self::Items,
            0x22 | 0x37 | 0x3F | 0x47 | 0x5B => Self::Talk,
            0x19..=0x1B => Self::Interface,
            _ => return None,
        })
    }
}

/// A row of `set_keybindings`.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Listed {
    pub action: Action,
    pub group: Group,
    /// The two chat keys are fixed.
    pub bindable: bool,
    pub caption: String,
}

impl Listed {
    pub fn parse(raw: &Raw) -> Reply<Self> {
        use super::{message::uint, scale::Closed};
        let Raw::Object(fields) = raw else {
            return Err(Fault::Argument);
        };
        let number = |name| uint(fields.get(name).ok_or(Fault::Argument)?);
        Ok(Self {
            action: Action(number("action_id")?),
            group: Group::numbered(number("group_id")?)?,
            bindable: match number("type")? {
                0 => false,
                1 => true,
                _ => return Err(Fault::Argument),
            },
            // Two of the game's own labels end in a blank.
            caption: match fields.get("label") {
                Some(Raw::String(label)) => label.trim_end().to_owned(),
                _ => return Err(Fault::Argument),
            },
        })
    }
}

/// An action and the text of its key, "" for none.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Row {
    pub listed: Listed,
    saved: String,
    /// A key given and not applied. It is a change even with the same text:
    /// two keys can read alike.
    given: Option<String>,
}

impl Row {
    pub fn key(&self) -> &str {
        self.given.as_deref().unwrap_or(&self.saved)
    }
}

/// What the window waits for. The game knows of the first two waits.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Wait {
    Nothing,
    /// Any key or button, for this action. The "press a key" box is up.
    Key(Action),
    /// A key of the keyboard, for this action's hold. The next key pressed
    /// is it, or one drawn in the window.
    Hold(Action),
    /// The player's word to move a key from one hold to another.
    Move(Move),
    /// The player's word to take a key from the actions that have it, in
    /// the game's own words.
    Conflict(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Move {
    pub action: Action,
    pub code: Code,
    pub owner: Action,
}

/// What the player does in the window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Event {
    PressRow(Action),
    PressHold(Action),
    /// A key drawn in the window.
    PressKey(Code),
    /// The answer to the question that is up.
    Answer(bool),
    /// The question closed without an answer.
    Dismiss,
}

/// The binder's table as the game sent it last.
struct Known {
    table: Table,
    /// A key was set since, and the table does not have it.
    old: bool,
}

/// A line of the window's lists.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Line<'a> {
    Own(&'a Row),
    /// Under its action's own line.
    Hold(&'a Row, &'a Hold),
}

pub(super) struct Section<'a> {
    pub kind: Option<Kind>,
    pub lines: Vec<Line<'a>>,
}

pub(super) struct Keys {
    rows: Vec<Row>,
    known: Option<Known>,
    wait: Wait,
}

impl Keys {
    pub fn new() -> Self {
        Self {
            rows: vec![],
            known: None,
            wait: Wait::Nothing,
        }
    }

    pub fn wait(&self) -> &Wait {
        &self.wait
    }

    fn table(&self) -> Option<&Table> {
        self.known.as_ref().map(|known| &known.table)
    }

    fn row(&self, action: Action) -> Option<&Row> {
        self.rows.iter().find(|row| row.listed.action == action)
    }

    pub fn group(&self, group: Group) -> impl Iterator<Item = &Row> {
        self.rows
            .iter()
            .filter(move |row| row.listed.group == group)
    }

    /// Whether a key or a hold waits for Apply.
    pub fn changed(&self) -> bool {
        self.rows.iter().any(|row| row.given.is_some())
            || self.table().is_some_and(|table| table.holds_changed)
    }

    pub fn told(&mut self, told: KeysTold) -> Reply<()> {
        match told {
            KeysTold::Listed(rows) => {
                self.rows = rows
                    .into_iter()
                    .map(|listed| Row {
                        listed,
                        saved: String::new(),
                        given: None,
                    })
                    .collect();
            }
            KeysTold::Key {
                action,
                text,
                saved,
            } => {
                let mut rows = self.rows.iter_mut();
                let row = rows.find(|row| row.listed.action == action);
                let row = row.ok_or(Fault::Target)?;
                if saved {
                    row.saved = text;
                    row.given = None;
                } else {
                    row.given = Some(text);
                }
                if let Some(known) = &mut self.known {
                    known.old = true;
                }
            }
            KeysTold::WaitOver => {
                if let Wait::Key(_) = self.wait {
                    self.wait = Wait::Nothing;
                }
            }
            // It comes just before the end of the wait it is about.
            KeysTold::Conflict(question) => self.wait = Wait::Conflict(question),
            KeysTold::Table(table) => {
                self.wait = self.wait_told(&table);
                let (table, old) = (*table, false);
                self.known = Some(Known { table, old });
            }
        }
        Ok(())
    }

    /// The table says which hold the game waits for. It says nothing of the
    /// other waits, which stay.
    fn wait_told(&self, table: &Table) -> Wait {
        match (&self.wait, table.outcome, table.waiting) {
            (Wait::Key(_) | Wait::Conflict(_), ..) => self.wait.clone(),
            (
                _,
                Outcome::Taken {
                    action,
                    code,
                    owner,
                },
                _,
            ) => Wait::Move(Move {
                action,
                code,
                owner,
            }),
            (Wait::Move(_), ..) => self.wait.clone(),
            (_, _, Some(action)) => Wait::Hold(action),
            (_, _, None) => Wait::Nothing,
        }
    }

    /// A frame of the open window. The game sends a key for each action a
    /// reset or a conflict touches, and the table is asked for once after
    /// all of them.
    pub fn frame(&mut self) -> bool {
        self.known
            .as_mut()
            .is_some_and(|known| std::mem::take(&mut known.old))
    }

    pub fn step(&mut self, event: Event) -> Vec<Call> {
        match (event, &self.wait) {
            (Event::PressRow(action), Wait::Nothing | Wait::Hold(_)) => self.wait_for_key(action),
            (Event::PressHold(action), Wait::Hold(waiting)) if action == *waiting => {
                vec![Call::UnbindHold(action)]
            }
            (Event::PressHold(action), Wait::Nothing | Wait::Hold(_)) => {
                vec![Call::WaitForHold(action)]
            }
            (Event::PressKey(Code::ESCAPE), _) => vec![],
            (Event::PressKey(code), Wait::Hold(action)) => vec![Call::BindHold(*action, code)],
            (Event::PressKey(code), Wait::Nothing) => {
                match self.owners(code).first().map(|row| row.listed.action) {
                    Some(action) => self.wait_for_key(action),
                    None => vec![],
                }
            }
            (Event::Answer(yes), Wait::Move(moved)) => {
                let call = Call::MoveHold(moved.action, moved.code);
                self.wait = Wait::Nothing;
                yes.then_some(call).into_iter().collect()
            }
            (Event::Answer(yes), Wait::Conflict(_)) => {
                self.wait = Wait::Nothing;
                vec![if yes { Call::MoveKey } else { Call::LeaveKey }]
            }
            (Event::Dismiss, Wait::Move(_) | Wait::Conflict(_)) => {
                self.wait = Wait::Nothing;
                vec![]
            }
            // While a box is up nothing under it is pressed, and the game
            // itself ends the wait for a key.
            _ => vec![],
        }
    }

    fn wait_for_key(&mut self, action: Action) -> Vec<Call> {
        if !self.row(action).is_some_and(|row| row.listed.bindable) {
            return vec![];
        }
        let mut calls: Vec<Call> = self.stop_hold_wait().into_iter().collect();
        self.wait = Wait::Key(action);
        calls.push(Call::WaitForKey(action));
        calls
    }

    fn stop_hold_wait(&mut self) -> Option<Call> {
        let Wait::Hold(_) = self.wait else {
            return None;
        };
        self.wait = Wait::Nothing;
        Some(Call::StopHoldWait)
    }

    /// The window closes, whatever it waited for.
    pub fn close(&mut self) -> Option<Call> {
        let call = self.stop_hold_wait();
        self.wait = Wait::Nothing;
        call
    }

    /// The game puts the keys and holds in effect.
    pub fn accept(&mut self) {
        for row in &mut self.rows {
            if let Some(key) = row.given.take() {
                row.saved = key;
            }
        }
        self.holds_settled();
    }

    /// The game goes back to the saved ones.
    pub fn cancel(&mut self) {
        for row in &mut self.rows {
            row.given = None;
        }
        self.holds_settled();
    }

    fn holds_settled(&mut self) {
        if let Some(known) = &mut self.known {
            known.table.holds_changed = false;
        }
    }

    /// The key an action has now. A row's text can be newer than the table,
    /// and then the text alone tells the key.
    pub fn key_of(&self, row: &Row) -> Option<&Key> {
        let table = self.table()?;
        if row.key().is_empty() {
            return None;
        }
        let mut bound = table.bound.iter();
        let bound = bound.find(|(action, _)| *action == row.listed.action);
        let named = bound
            .and_then(|(_, name)| table.key(name.as_deref()?))
            .filter(|key| key.text == row.key());
        named.or_else(|| table.keys.iter().find(|key| key.text == row.key()))
    }

    /// The hold an action can have, and the key it has it on.
    fn hold_of(&self, row: &Row) -> Option<(&Hold, Option<&Key>)> {
        let table = self.table()?;
        let hold = table.hold(row.listed.action)?;
        Some((hold, hold.key.as_deref().and_then(|name| table.key(name))))
    }

    /// The match's actions on a key.
    pub fn owners(&self, code: Code) -> Vec<&Row> {
        self.group(Group::Match)
            .filter(|row| self.key_of(row).is_some_and(|key| key.code == code))
            .collect()
    }

    /// The match's actions a key fires when it is held.
    pub fn held(&self, code: Code) -> Vec<&Row> {
        let on = |(_, key): (_, Option<&Key>)| key.is_some_and(|key| key.code == code);
        self.group(Group::Match)
            .filter(|row| self.hold_of(row).is_some_and(on))
            .collect()
    }

    /// The key of a line.
    pub fn line_key(&self, line: Line<'_>) -> Option<&Key> {
        match line {
            Line::Own(row) => self.key_of(row),
            Line::Hold(row, _) => self.hold_of(row)?.1,
        }
    }

    /// Whether another line has this key as well.
    pub fn shared(&self, key: &Key) -> bool {
        self.owners(key.code).len() + self.held(key.code).len() > 1
    }

    /// Whether a key can take a hold: one of the keyboard, whose own actions
    /// are over with the press.
    pub fn takes_hold(&self, code: Code) -> bool {
        let taps = |row: &&Row| self.hold_of(row).is_some_and(|(hold, _)| hold.tap);
        code != Code::ESCAPE && code.on_keyboard() && self.owners(code).iter().all(taps)
    }

    /// The key the game just would not take for a hold.
    pub fn refused(&self) -> Option<Code> {
        match self.table()?.outcome {
            Outcome::Refused(code) => Some(code),
            Outcome::Settled | Outcome::Taken { .. } => None,
        }
    }

    /// What the key box of a line reads. An action without a key of its own
    /// names the key that fires it when held: "Hold G".
    pub fn reads(&self, line: Line<'_>) -> String {
        match line {
            Line::Own(row) if row.key().is_empty() => {
                let held = self.hold_of(row).and_then(|(_, key)| key);
                match (held, self.table()) {
                    (Some(key), Some(table)) => table.texts.held.replace("%s", &key.text),
                    _ => String::new(),
                }
            }
            Line::Own(row) => row.key().to_owned(),
            Line::Hold(..) => {
                let key = self.line_key(line);
                key.map_or_else(String::new, |key| key.text.clone())
            }
        }
    }

    /// The question before a key is moved, naming the action it leaves.
    pub fn question(&self, moved: Move) -> Option<String> {
        let owner = self.row(moved.owner).map(|row| row.listed.caption.as_str());
        let question = &self.table()?.texts.question;
        Some(question.replace("%s", owner.unwrap_or_default()))
    }

    /// The mark of a hold's line: "(hold)".
    pub fn mark(&self) -> Option<&str> {
        self.table().map(|table| table.texts.mark.as_str())
    }

    /// The keys that have an action and are not among the drawn ones: the
    /// numpad's, the mouse's other buttons.
    pub fn strays(&self) -> Vec<&Key> {
        let drawn = |key: &&Key| {
            let mut spots = desk().into_iter().chain(mouse());
            spots.any(|spot| spot.key == key.name)
        };
        let used =
            |key: &&Key| !self.owners(key.code).is_empty() || !self.held(key.code).is_empty();
        let keys = self.table().map(|table| table.keys.iter());
        let strays = keys.into_iter().flatten();
        strays.filter(|key| !drawn(key) && used(key)).collect()
    }

    /// Every text a key box can come to show, for one width of all boxes.
    pub fn box_texts(&self) -> Vec<String> {
        let keys = self.table().map(|table| table.keys.iter());
        let keys = keys.into_iter().flatten().map(|key| key.text.clone());
        let rows = self.group(Group::Match);
        keys.chain(rows.map(|row| self.reads(Line::Own(row))))
            .collect()
    }

    /// The window laid out for the lines there are.
    pub fn board(&self, room: Room) -> Board {
        let sections = self.sections();
        let sizes: Vec<_> = sections.iter().map(|section| section.lines.len()).collect();
        Board::new(room, &sizes)
    }

    /// The match's lines by kind, in the game's order within one.
    pub fn sections(&self) -> Vec<Section<'_>> {
        use super::scale::Closed;
        let kinds = Kind::ALL.iter().map(|&kind| Some(kind)).chain([None]);
        kinds
            .map(|kind| {
                let mut lines = vec![];
                for row in self.group(Group::Match) {
                    if Kind::of(row.listed.action) == kind {
                        lines.push(Line::Own(row));
                        let hold = self.hold_of(row);
                        lines.extend(hold.map(|(hold, _)| Line::Hold(row, hold)));
                    }
                }
                Section { kind, lines }
            })
            .filter(|section| !section.lines.is_empty())
            .collect()
    }
}

#[cfg(test)]
mod tests;
