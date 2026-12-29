//! The match's tasks and, with Tab, their texts. Not written: HC12.
#![forbid(unsafe_code)]
use super::read::{Row, exactly, flag, list, number, text, uint};
use crate::Value;
use ui_model::{Fault, Reply};

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Task {
    pub icon: u32,
    pub done: f64,
    pub needed: f64,
    /// The numbers are shares of one, shown in per cent.
    pub share: bool,
    pub texts: Vec<String>,
}

#[derive(Clone, PartialEq, Debug)]
pub(super) enum Message {
    /// A setting, like the next.
    Show(bool),
    Alpha(f64),
    Tasks(Vec<Task>),
}

fn task(value: &Value) -> Reply<Task> {
    let row = Row::of(value)?;
    Ok(Task {
        icon: uint(row.get("quest_icon")?)?,
        done: number(row.get("current_progress")?)?,
        needed: number(row.get("required")?)?,
        share: flag(row.get("is_ratio")?)?,
        texts: list(row.get("tasks")?, |task| text(Row::of(task)?.get("text")?))?,
    })
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "show_quests_progress" => {
                let [shown] = exactly(args)?;
                flag(shown).map(Self::Show)
            }
            "set_quests_alpha" => {
                let [alpha] = exactly(args)?;
                number(alpha).map(Self::Alpha)
            }
            "set_quests_progress" => {
                let [tasks] = exactly(args)?;
                list(tasks, task).map(Self::Tasks)
            }
            _ => Err(Fault::UnknownMethod),
        }
    }
}
