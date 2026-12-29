//! `srp_keys`: one text, a line a fact, its fields parted by tabs. The
//! sender is `key_bindings.rs` (`tell`), which keeps tabs and line ends out
//! of the fields.
#![forbid(unsafe_code)]
use super::{Action, Code};
use ui_model::{Fault, Reply};

/// A key the game's binder knows.
#[derive(Clone, PartialEq, Debug)]
pub struct Key {
    /// The binder's name: "kSPACE", "mouse1".
    pub name: String,
    pub code: Code,
    /// In the running language: "Space".
    pub text: String,
}

/// An action a held key may fire.
#[derive(Clone, PartialEq, Debug)]
pub struct Hold {
    pub action: Action,
    pub key: Option<String>,
    /// A press of this action is over at once, so a key that has it can
    /// take a hold as well.
    pub tap: bool,
}

/// How the last request about a hold's key ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Settled,
    /// The key cannot take a hold.
    Refused(Code),
    /// The key is the hold of `owner`. The game asks before it moves it.
    Taken {
        action: Action,
        code: Code,
        owner: Action,
    },
}

#[derive(Clone, PartialEq, Debug)]
pub struct Table {
    pub keys: Vec<Key>,
    /// Each listed action's own key.
    pub bound: Vec<(Action, Option<String>)>,
    pub holds: Vec<Hold>,
    /// The hold whose key the game waits for.
    pub waiting: Option<Action>,
    pub outcome: Outcome,
    /// The holds are not the ones in effect until Apply.
    pub holds_changed: bool,
    pub texts: Texts,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Texts {
    /// "(hold)"
    pub mark: String,
    /// The question before a key is moved, `%s` the action it leaves.
    pub question: String,
    /// "Hold %s", the key of an action that only a hold fires.
    pub held: String,
}

fn number(text: &str) -> Reply<u32> {
    let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    text.parse().ok().filter(|_| digits).ok_or(Fault::Argument)
}

fn action(text: &str) -> Reply<Action> {
    number(text).map(Action)
}

fn code(text: &str) -> Reply<Code> {
    number(text).map(Code)
}

fn name(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.to_owned())
}

/// A line that comes at most once.
fn once<T>(slot: &mut Option<T>, value: T) -> Reply<()> {
    match slot.replace(value) {
        None => Ok(()),
        Some(_) => Err(Fault::Argument),
    }
}

impl Table {
    pub fn parse(text: &str) -> Reply<Self> {
        let mut keys: Vec<Key> = vec![];
        let mut bound = vec![];
        let mut holds = vec![];
        let (mut waiting, mut outcome, mut changed) = (None, None, None);
        let (mut mark, mut question, mut held) = (None, None, None);
        for line in text.lines() {
            let fields: Vec<&str> = line.split('\t').collect();
            match fields.as_slice() {
                // The binder's own table has a name twice. It takes the first.
                ["K", key, _, _] if keys.iter().any(|known| known.name == *key) => {}
                ["K", key, number, text] => keys.push(Key {
                    name: name(key).ok_or(Fault::Argument)?,
                    code: code(number)?,
                    text: (*text).to_owned(),
                }),
                ["A", row, key] => bound.push((action(row)?, name(key))),
                ["H", row, key, tap @ ("0" | "1")] => holds.push(Hold {
                    action: action(row)?,
                    key: name(key),
                    tap: *tap == "1",
                }),
                ["W", row] => once(&mut waiting, action(row)?)?,
                ["R", key] => once(&mut outcome, Outcome::Refused(code(key)?))?,
                ["C", row, key, owner] => once(
                    &mut outcome,
                    Outcome::Taken {
                        action: action(row)?,
                        code: code(key)?,
                        owner: action(owner)?,
                    },
                )?,
                ["P"] => once(&mut changed, ())?,
                ["T", "hold", text] => once(&mut mark, (*text).to_owned())?,
                ["T", "move", text] => once(&mut question, (*text).to_owned())?,
                ["T", "key", text] => once(&mut held, (*text).to_owned())?,
                _ => return Err(Fault::Argument),
            }
        }
        Ok(Self {
            keys,
            bound,
            holds,
            waiting,
            outcome: outcome.unwrap_or(Outcome::Settled),
            holds_changed: changed.is_some(),
            texts: Texts {
                mark: mark.ok_or(Fault::Argument)?,
                question: question.ok_or(Fault::Argument)?,
                held: held.ok_or(Fault::Argument)?,
            },
        })
    }

    pub fn key(&self, name: &str) -> Option<&Key> {
        self.keys.iter().find(|key| key.name == name)
    }

    pub fn coded(&self, code: Code) -> Option<&Key> {
        self.keys.iter().find(|key| key.code == code)
    }

    pub fn hold(&self, action: Action) -> Option<&Hold> {
        self.holds.iter().find(|hold| hold.action == action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXTS: &str = "T\thold\t(hold)\nT\tmove\tTake it from %s?\nT\tkey\tHold %s\n";

    #[test]
    fn a_table_says_each_thing_in_a_line_of_its_own() {
        let table = Table::parse(&format!(
            "K\tkSPACE\t57\tSpace\nK\tkG\t34\tG\nK\tkSPACE\t58\tAgain\nA\t4\tkSPACE\nA\t98\t\n\
             {TEXTS}P\nH\t32\tkG\t1\nH\t53\t\t0\nW\t53\nR\t337\n"
        ))
        .unwrap();
        assert_eq!(table.keys.len(), 2);
        assert_eq!(table.key("kSPACE").unwrap().code, Code(57));
        assert_eq!(table.coded(Code(34)).unwrap().text, "G");
        assert_eq!(
            table.bound,
            [(Action(4), Some("kSPACE".into())), (Action(98), None)]
        );
        assert_eq!(table.hold(Action(32)).unwrap().key.as_deref(), Some("kG"));
        assert!(!table.hold(Action(53)).unwrap().tap);
        assert_eq!(table.waiting, Some(Action(53)));
        assert_eq!(table.outcome, Outcome::Refused(Code(337)));
        assert!(table.holds_changed);
        assert_eq!(table.texts.held, "Hold %s");
        let taken = Table::parse(&format!("{TEXTS}C\t32\t34\t53\n")).unwrap();
        assert_eq!(
            taken.outcome,
            Outcome::Taken {
                action: Action(32),
                code: Code(34),
                owner: Action(53)
            }
        );
        assert!(!taken.holds_changed && taken.waiting.is_none());
    }

    #[test]
    fn a_line_out_of_the_format_refuses_the_table() {
        for line in [
            "X",
            "",
            "K\tkSPACE\t57",
            "K\t\t57\tSpace",
            "K\tkSPACE\t+57\tSpace",
            "A\t4",
            "A\t-4\tkSPACE",
            "H\t4\tkSPACE\t2",
            "W\t",
            "W\t4\nW\t5",
            "R\t34\nC\t32\t34\t53",
            "P\t1",
            "T\thold\tagain",
            "T\tother\ttext",
        ] {
            let table = Table::parse(&format!("{TEXTS}{line}\nA\t1\t\n"));
            assert_eq!(table, Err(Fault::Argument), "{line:?}");
        }
        assert_eq!(Table::parse(""), Err(Fault::Argument));
        assert_eq!(
            Table::parse("T\thold\tx\nT\tmove\ty\n"),
            Err(Fault::Argument)
        );
    }
}
