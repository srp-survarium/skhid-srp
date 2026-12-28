use core::num::NonZeroU8;

extern crate std;
use std::vec::Vec;

use super::*;

const HEAD_OF: Head = Head {
    title: "Кур’єр",
    map: "level_01",
    difficulty: Difficulty::Normal,
    lost: Why::Told("Otto slid on the way"),
};
const TIME_OF: Time = Time { seconds: 1060, restarts_used: 2, restarts_allowed: 2 };

fn tasks() -> [Task<'static>; 3] {
    let done = Task { state: State::Done, optional: false, lost_the_mission: false, counted: None, title: "Find the baker", why: Why::Nothing };
    let failed = Task { state: State::Failed, lost_the_mission: true, title: "Walk Otto to the bakery", why: Why::Died("Otto"), ..done };
    let counted = Counted { done: 1, of: NonZeroU8::new(3).unwrap() };
    let open = Task { state: State::Open, optional: true, counted: Some(counted), title: "Find the stashes", ..done };
    [done, failed, open]
}

fn written(tasks: &[Task], stashes: Option<Stashes>) -> Vec<u8> {
    let mut bytes = Vec::new();
    write(0x0102_0304, &HEAD_OF, &TIME_OF, tasks, stashes, &[], &[], &mut |piece| bytes.extend_from_slice(piece));
    bytes
}

#[test]
fn what_is_written_is_read() {
    let stashes = Some(Stashes { found: 2, total: 3 });
    let bytes = written(&tasks(), stashes);
    assert_eq!(bytes[..4], [4, 3, 2, 1]);
    let report = Report::read(&bytes).unwrap();
    assert_eq!(report.match_id, 0x0102_0304);
    assert_eq!(report.head, Some(HEAD_OF));
    assert_eq!(report.time, Some(TIME_OF));
    assert_eq!(report.tasks.iter().collect::<Vec<_>>(), tasks());
    assert_eq!(report.stashes, stashes);
    assert_eq!(Report::read(&written(&[], None)).unwrap().tasks.len(), 0);
}

#[test]
fn a_later_part_and_a_longer_part_are_passed_over() {
    let mut bytes = written(&tasks(), None);
    bytes.extend_from_slice(&[9, 2, 0, 7, 7]);
    // the time's part with a byte more than is known
    let longer = [1, 0, 0, 0, TIME, 7, 0, 10, 0, 0, 0, 1, 2, 99];
    assert_eq!(Report::read(&longer).unwrap().time, Some(Time { seconds: 10, restarts_used: 1, restarts_allowed: 2 }));
    assert_eq!(Report::read(&bytes).unwrap().tasks.len(), 3);
}

#[test]
fn a_cut_message_or_a_value_of_no_kind_is_no_report() {
    let bytes = written(&tasks(), Some(Stashes { found: 1, total: 1 }));
    let body = &bytes[..];
    // cut anywhere but at a part's end it is no report
    let whole = (0..body.len()).filter(|&length| Report::read(&body[..length]).is_some()).count();
    assert_eq!(whole, 4, "after the match's id and after each part but the last");
    let state = [1, 0, 0, 0, TASKS, 10, 0, 1, 7, 0, 3, 0, 0, 0, 0, 0, 0];
    assert!(Report::read(&state).is_none(), "no state 3");
    let many = [1, 0, 0, 0, TASKS, 1, 0, 33];
    assert!(Report::read(&many).is_none(), "too many tasks");
}

#[test]
fn a_long_string_is_cut_at_a_letters_end() {
    let long = "ї".repeat(200);
    let task = Task { title: &long, ..tasks()[0] };
    let bytes = written(&[task], None);
    let title = Report::read(&bytes).unwrap().tasks.iter().next().unwrap().title;
    assert_eq!(title, "ї".repeat(127), "254 bytes: 255 would cut a letter in two");
}

#[test]
fn a_reason_of_a_later_number_is_no_reason() {
    // one task: its state, flags, count, an empty title and reason 9 with a word
    let later = [1, 0, 0, 0, TASKS, 10, 0, 1, 7, 0, 2, 0, 0, 0, 0, 9, 0];
    let task = Report::read(&later).unwrap().tasks.iter().next().unwrap();
    assert_eq!((task.state, task.why), (State::Failed, Why::Nothing));
}

#[test]
fn the_longest_report_the_writer_makes_is_read() {
    let long = "a".repeat(MOST_TEXT);
    let head = Head { title: &long, map: &long, difficulty: Difficulty::Hard, lost: Why::Told(&long) };
    let task = Task { title: &long, why: Why::Told(&long), ..tasks()[0] };
    let mut bytes = Vec::new();
    let stashes = Some(Stashes { found: 3, total: 3 });
    write(1, &head, &TIME_OF, &[task; MOST_TASKS + 1], stashes, &[], &[], &mut |piece| bytes.extend_from_slice(piece));
    assert_eq!(Report::read(&bytes).unwrap().tasks.len(), MOST_TASKS);
}

#[test]
fn a_stashs_items_come_after_the_count() {
    let items = [StashItem { rarity: 2, item: &[1, 2, 3] }, StashItem { rarity: 0, item: &[4; MOST_ITEM] }];
    let with = |items: &[StashItem]| {
        let mut bytes = Vec::new();
        let stashes = Some(Stashes { found: 2, total: 3 });
        write(1, &HEAD_OF, &TIME_OF, &[], stashes, items, &[], &mut |piece| bytes.extend_from_slice(piece));
        bytes
    };
    let bytes = with(&items);
    let report = Report::read(&bytes).unwrap();
    assert_eq!(report.stashes, Some(Stashes { found: 2, total: 3 }));
    assert_eq!(report.items.iter().collect::<Vec<_>>(), items);
    // none in a report written without them
    assert!(Report::read(&with(&[])).unwrap().items.is_empty());
    // one too long is left out, not cut
    let long = [StashItem { rarity: 1, item: &[0; MOST_ITEM + 1] }, items[0]];
    assert_eq!(Report::read(&with(&long)).unwrap().items.iter().collect::<Vec<_>>(), [items[0]]);
    assert_eq!(Report::read(&with(&[items[0]; MOST_ITEMS + 1])).unwrap().items.len(), MOST_ITEMS);
    // a row past what is left, a row without its rarity
    let cut = [1, 0, 0, 0, STASHES, 5, 0, 1, 3, 9, 0, 0];
    assert!(Report::read(&cut).is_none());
    let empty = [1, 0, 0, 0, STASHES, 4, 0, 1, 3, 0, 0];
    assert!(Report::read(&empty).is_none());
}

#[test]
fn outcomes_round_trip_and_bound_check() {
    let list = [
        Outcome { good: true, label: "Camp", value: "Quiet" },
        Outcome { good: false, label: "Radio", value: "Called" },
    ];
    let mut bytes = Vec::new();
    write(9, &HEAD_OF, &TIME_OF, &[], None, &[], &list, &mut |piece| bytes.extend_from_slice(piece));
    let report = Report::read(&bytes).unwrap();
    assert_eq!(report.outcomes.iter().collect::<Vec<_>>(), list);
    // Empty outcomes omit the part completely.
    assert!(Report::read(&written(&[], None)).unwrap().outcomes.is_empty());
    // Capped at MOST_OUTCOMES.
    let mut capped = Vec::new();
    let many = [list[0]; MOST_OUTCOMES + 2];
    write(9, &HEAD_OF, &TIME_OF, &[], None, &[], &many, &mut |piece| capped.extend_from_slice(piece));
    assert_eq!(Report::read(&capped).unwrap().outcomes.len(), MOST_OUTCOMES);
    // Invalid count or bool byte rejected.
    let bad_count = [1, 0, 0, 0, OUTCOMES, 1, 0, (MOST_OUTCOMES + 1) as u8];
    assert!(Report::read(&bad_count).is_none());
    let bad_flag = [1, 0, 0, 0, OUTCOMES, 6, 0, 1, 3, 0, 2, 0, 0];
    assert!(Report::read(&bad_flag).is_none());
}
