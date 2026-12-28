//! The game's side: a report read once from the message's bytes, which it borrows.

use crate::{
    Counted, Difficulty, HEAD, Head, LOST_THE_MISSION, MOST_BYTES, MOST_ITEM, MOST_ITEMS, MOST_OUTCOMES, MOST_TASKS,
    OPTIONAL, OUTCOMES, Outcome, STASHES, StashItem, State, Stashes, TASKS, TIME, Task, Time, Why,
};

/// A read report. A part the message does not have is None, and no tasks are an empty list.
#[derive(Clone, Copy, Debug)]
pub struct Report<'a> {
    pub match_id: u32,
    pub head: Option<Head<'a>>,
    pub time: Option<Time>,
    pub tasks: Tasks<'a>,
    pub stashes: Option<Stashes>,
    pub items: Items<'a>,
    pub outcomes: Outcomes<'a>,
}

/// A report's story outcomes, in the mission's order. Every one of them was read when the report was.
#[derive(Clone, Copy, Debug)]
pub struct Outcomes<'a> {
    count: usize,
    rows: Bytes<'a>,
}

impl<'a> Outcomes<'a> {
    const NONE: Outcomes<'a> = Outcomes { count: 0, rows: Bytes(&[]) };

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = Outcome<'a>> {
        let mut rows = self.rows;
        (0..self.count).filter_map(move |_| outcome(&mut rows))
    }
}

/// A report's stash items. Every one of them was read when the report was.
#[derive(Clone, Copy, Debug)]
pub struct Items<'a> {
    count: usize,
    rows: Bytes<'a>,
}

impl<'a> Items<'a> {
    const NONE: Items<'a> = Items { count: 0, rows: Bytes(&[]) };

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = StashItem<'a>> {
        let mut rows = self.rows;
        (0..self.count).filter_map(move |_| item(&mut rows))
    }
}

/// A report's tasks, in the mission's order. Every one of them was read when the report was.
#[derive(Clone, Copy, Debug)]
pub struct Tasks<'a> {
    count: usize,
    rows: Bytes<'a>,
}

impl<'a> Tasks<'a> {
    const NONE: Tasks<'a> = Tasks { count: 0, rows: Bytes(&[]) };

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = Task<'a>> {
        let mut rows = self.rows;
        (0..self.count).filter_map(move |_| task(&mut rows))
    }
}

impl<'a> Report<'a> {
    /// The message's body, past its type. None: it is no report: cut short, too long, or a value of none of its
    /// kinds.
    pub fn read(body: &'a [u8]) -> Option<Report<'a>> {
        if body.len() > MOST_BYTES {
            return None;
        }
        let mut body = Bytes(body);
        let mut report = Report {
            match_id: body.number()?,
            head: None,
            time: None,
            tasks: Tasks::NONE,
            stashes: None,
            items: Items::NONE,
            outcomes: Outcomes::NONE,
        };
        while !body.0.is_empty() {
            let tag = body.byte()?;
            let mut part = body.sized()?;
            match tag {
                HEAD => report.head = Some(head(&mut part)?),
                TIME => report.time = Some(time(&mut part)?),
                TASKS => report.tasks = tasks(&mut part)?,
                STASHES => {
                    report.stashes = Some(Stashes { found: part.byte()?, total: part.byte()? });
                    report.items = items(&mut part)?;
                }
                OUTCOMES => report.outcomes = outcomes(&mut part)?,
                _ => {}
            }
        }
        Some(report)
    }
}

fn head<'a>(part: &mut Bytes<'a>) -> Option<Head<'a>> {
    let (title, map) = (part.text()?, part.text()?);
    let difficulty = match part.byte()? {
        0 => Difficulty::Easy,
        1 => Difficulty::Normal,
        2 => Difficulty::Hard,
        _ => return None,
    };
    let lost = why(part)?;
    Some(Head { title, map, difficulty, lost })
}

fn time(part: &mut Bytes) -> Option<Time> {
    Some(Time { seconds: part.number()?, restarts_used: part.byte()?, restarts_allowed: part.byte()? })
}

fn tasks<'a>(part: &mut Bytes<'a>) -> Option<Tasks<'a>> {
    let count = usize::from(part.byte()?);
    if count > MOST_TASKS {
        return None;
    }
    let tasks = Tasks { count, rows: *part };
    for _ in 0..count {
        task(part)?;
    }
    Some(tasks)
}

fn task<'a>(rows: &mut Bytes<'a>) -> Option<Task<'a>> {
    let mut row = rows.sized()?;
    let state = match row.byte()? {
        0 => State::Open,
        1 => State::Done,
        2 => State::Failed,
        _ => return None,
    };
    let flags = row.byte()?;
    let done = row.byte()?;
    let counted = core::num::NonZeroU8::new(row.byte()?).map(|of| Counted { done, of });
    let title = row.text()?;
    let why = why(&mut row)?;
    Some(Task {
        state,
        optional: flags & OPTIONAL != 0,
        lost_the_mission: flags & LOST_THE_MISSION != 0,
        counted,
        title,
        why,
    })
}

/// The items that stand to the part's end: none in a report written without them.
fn items<'a>(part: &mut Bytes<'a>) -> Option<Items<'a>> {
    let rows = *part;
    let mut count = 0;
    while !part.0.is_empty() {
        item(part)?;
        count += 1;
    }
    (count <= MOST_ITEMS).then_some(Items { count, rows })
}

fn item<'a>(rows: &mut Bytes<'a>) -> Option<StashItem<'a>> {
    let mut row = rows.sized()?;
    let rarity = row.byte()?;
    (row.0.len() <= MOST_ITEM).then_some(StashItem { rarity, item: row.0 })
}

fn outcomes<'a>(part: &mut Bytes<'a>) -> Option<Outcomes<'a>> {
    let count = usize::from(part.byte()?);
    if count > MOST_OUTCOMES {
        return None;
    }
    let outcomes = Outcomes { count, rows: *part };
    for _ in 0..count {
        outcome(part)?;
    }
    Some(outcomes)
}

fn outcome<'a>(rows: &mut Bytes<'a>) -> Option<Outcome<'a>> {
    let mut row = rows.sized()?;
    let good = match row.byte()? {
        0 => false,
        1 => true,
        _ => return None,
    };
    let label = row.text()?;
    let value = row.text()?;
    Some(Outcome { good, label, value })
}

fn why<'a>(part: &mut Bytes<'a>) -> Option<Why<'a>> {
    let code = part.byte()?;
    Some(Why::of(code, part.text()?))
}

/// What is left of a message, or of a part of it.
#[derive(Clone, Copy, Debug)]
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, left) = self.0.split_at_checked(count)?;
        self.0 = left;
        Some(taken)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|bytes| bytes[0])
    }

    fn number(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    /// Two bytes of a length, and so many bytes.
    fn sized(&mut self) -> Option<Bytes<'a>> {
        let length = u16::from_le_bytes(self.take(2)?.try_into().ok()?);
        self.take(usize::from(length)).map(Bytes)
    }

    fn text(&mut self) -> Option<&'a str> {
        let length = usize::from(self.byte()?);
        core::str::from_utf8(self.take(length)?).ok()
    }
}
