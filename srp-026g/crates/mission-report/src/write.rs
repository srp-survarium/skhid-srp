//! The server's side: a report as bytes.

use crate::{
    HEAD, Head, LOST_THE_MISSION, MOST_ITEM, MOST_ITEMS, MOST_OUTCOMES, MOST_TASKS, MOST_TEXT, OPTIONAL, OUTCOMES,
    Outcome, STASHES, StashItem, Stashes, TASKS, TIME, Task, Time,
};

/// Where the bytes go.
type Sink<'s> = dyn FnMut(&[u8]) + 's;

/// The message's body, past its type ([`crate::MESSAGE`]), given to `out` piece by piece: what [`crate::Report::read`]
/// takes. Tasks past [`MOST_TASKS`] are left out. `items`: what the player got from the stashes, one of each found;
/// an item past [`MOST_ITEMS`] or longer than [`MOST_ITEM`] is left out.
#[allow(clippy::too_many_arguments)]
pub fn write(
    match_id: u32,
    head: &Head,
    time: &Time,
    tasks: &[Task],
    stashes: Option<Stashes>,
    items: &[StashItem],
    outcomes: &[Outcome],
    out: &mut Sink,
) {
    out(&match_id.to_le_bytes());
    part(HEAD, out, &mut |out| {
        text(head.title, out);
        text(head.map, out);
        out(&[head.difficulty as u8]);
        let (code, words) = head.lost.code();
        out(&[code]);
        text(words, out);
    });
    part(TIME, out, &mut |out| {
        out(&time.seconds.to_le_bytes());
        out(&[time.restarts_used, time.restarts_allowed]);
    });
    let tasks = &tasks[..tasks.len().min(MOST_TASKS)];
    part(TASKS, out, &mut |out| {
        out(&[tasks.len() as u8]);
        for task in tasks {
            sized(out, &mut |out| row(task, out));
        }
    });
    if let Some(stashes) = stashes {
        part(STASHES, out, &mut |out| {
            out(&[stashes.found, stashes.total]);
            for stash in items.iter().filter(|stash| stash.item.len() <= MOST_ITEM).take(MOST_ITEMS) {
                sized(out, &mut |out| {
                    out(&[stash.rarity]);
                    out(stash.item);
                });
            }
        });
    }
    if !outcomes.is_empty() {
        let outcomes = &outcomes[..outcomes.len().min(MOST_OUTCOMES)];
        part(OUTCOMES, out, &mut |out| {
            out(&[outcomes.len() as u8]);
            for outcome in outcomes {
                sized(out, &mut |out| {
                    out(&[u8::from(outcome.good)]);
                    text(outcome.label, out);
                    text(outcome.value, out);
                });
            }
        });
    }
}

fn row(task: &Task, out: &mut Sink) {
    let flags = (u8::from(task.optional) * OPTIONAL) | (u8::from(task.lost_the_mission) * LOST_THE_MISSION);
    let (done, of) = task.counted.map_or((0, 0), |counted| (counted.done, counted.of.get()));
    out(&[task.state as u8, flags, done, of]);
    text(task.title, out);
    let (code, words) = task.why.code();
    out(&[code]);
    text(words, out);
}

fn part(tag: u8, out: &mut Sink, body: &mut dyn FnMut(&mut Sink)) {
    out(&[tag]);
    sized(out, body);
}

/// Two bytes with the length of what `body` writes, and then that. It is written twice: the first time only counted.
fn sized(out: &mut Sink, body: &mut dyn FnMut(&mut Sink)) {
    let mut length = 0;
    body(&mut |bytes| length += bytes.len());
    // Every part of a report is far shorter: MOST_TASKS rows of three strings at the most.
    out(&u16::try_from(length).unwrap_or(u16::MAX).to_le_bytes());
    body(out);
}

/// A string: its length and its bytes, no more than [`MOST_TEXT`] of them and no letter cut in two.
fn text(text: &str, out: &mut Sink) {
    let mut end = text.len().min(MOST_TEXT);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    out(&[end as u8]);
    out(&text.as_bytes()[..end]);
}
