//! What the search leaves out to be quick hides no fault: tracks that ride along, answers that are alike, memory that nothing
//! asks.

use mission::story::Happening;
use mission::{Name, Spot};

use super::super::super::meadow::{Bell, name};
use super::tests::needed;
use super::*;

const WIN_AT_THE_BRIDGE: &str = "\n    on enter=bank {\n        win\n    }";

fn only_way(bell: &Bell) -> Way {
    only_way_of(&bell.compiled())
}

fn only_way_of(mission: &Mission) -> Way {
    let mut report = search(mission);
    assert_eq!(report.ways.len(), 1, "{report:?}");
    let way = report.ways.remove(0);
    assert!(!way.cut_short);
    way
}

/// So many side tracks, each of which shows a task of its own at the orchard and ticks it at the tree.
struct Errands {
    head: String,
    tasks: String,
    tracks: Vec<(String, String)>,
}

fn errands(count: usize) -> Errands {
    let names: Vec<String> = (1..=count).map(|place| format!("errand_{place}")).collect();
    let tasks = names.iter().enumerate();
    let tasks = tasks.map(|(place, task)| format!("objective {task} order={} {{\n    goal \"Run.\"\n}}\n", place + 1));
    let rules = |task: &String| {
        format!("\n    on enter=orchard {{\n        objective show {task}\n    }}\n    on use=tree prompt=\"Report\" {{\n        objective done {task}\n    }}")
    };
    Errands {
        head: format!("tracks {}", names.join(" ")),
        tasks: tasks.collect(),
        tracks: names.iter().map(|task| (task.clone(), rules(task))).collect(),
    }
}

impl Errands {
    fn tracks(&self) -> Vec<(&str, &str)> {
        self.tracks.iter().map(|(name, rules)| (name.as_str(), rules.as_str())).collect()
    }
}

/// Searched all together, eight errands of three states each would be thousands of states.
#[test]
fn tracks_that_only_ride_along_do_not_multiply_each_others_states() {
    let errands = errands(8);
    let tracks = errands.tracks();
    let way = only_way(&Bell {
        head: &errands.head,
        tasks: &errands.tasks,
        tracks: &tracks,
        stages: &[("crossing", WIN_AT_THE_BRIDGE)],
        ..Bell::default()
    });
    assert!(way.shut.is_none() && way.states < 100, "{way:?}");
}

#[test]
fn a_mission_that_cannot_be_won_is_told_beside_its_errands() {
    let errands = errands(2);
    let tracks = errands.tracks();
    let stage = "\n    on enter=bank if=\"lamp == 1\" {\n        win\n    }\n    on enter=orchard {\n        set lamp 0\n    }";
    let head = format!("fact lamp 0 min=0 max=1\n    {}", errands.head);
    let bell = Bell { head: &head, tasks: &errands.tasks, tracks: &tracks, stages: &[("crossing", stage)], ..Bell::default() };
    let report = search(&bell.compiled());
    assert_eq!(report.ways[0].shut, Some(Shut::NoWin));
    // The errands' own rules fire: only the win that nothing leads to does not.
    assert_eq!(report.unfired, BTreeSet::from([(name("crossing"), 3)]));
}

/// What five errands show counts together, though no two were searched together.
#[test]
fn the_tasks_of_all_riding_tracks_are_counted_together() {
    let errands = errands(MOST_SIDE_TASKS + 1);
    let tracks = errands.tracks();
    let way = only_way(&Bell {
        head: &errands.head,
        tasks: &errands.tasks,
        tracks: &tracks,
        stages: &[("crossing", WIN_AT_THE_BRIDGE)],
        ..Bell::default()
    });
    let tasks: BTreeSet<Name> = (1..=MOST_SIDE_TASKS + 1).map(|place| name(&format!("errand_{place}"))).collect();
    assert_eq!(way.crowded, Some(Crowd { stage: name("crossing"), tasks }));
}

/// The story waits for what only the track does: without its rules there would be no way to a win.
#[test]
fn a_track_whose_task_the_story_asks_is_searched_with_it() {
    let errands = errands(1);
    let tracks = errands.tracks();
    let stage = "\n    on enter=bank if=\"done(errand_1) == 1\" {\n        win\n    }";
    let way = only_way(&Bell { head: &errands.head, tasks: &errands.tasks, tracks: &tracks, stages: &[("crossing", stage)], ..Bell::default() });
    assert_eq!(way.shut, None);
}

#[test]
fn a_track_whose_cut_radio_the_story_asks_is_searched_with_it() {
    let stage = "\n    on enter=bank if=\"radio(mill) == 0\" {\n        win\n    }";
    let cuts = "\n    on use=tree prompt=\"Cut it\" {\n        cut-radio mill\n    }";
    let way = only_way(&Bell { head: "tracks cable", tracks: &[("cable", cuts)], stages: &[("crossing", stage)], ..Bell::default() });
    assert_eq!(way.shut, None);
}

#[test]
fn a_cut_radio_stays_cut() {
    let stage = "\n    on enter=bank if=\"radio(mill) == 1\" {\n        win\n    }\n    on use=tree prompt=\"Cut it\" {\n        cut-radio mill\n    }";
    let way = only_way(&Bell { stages: &[("crossing", stage)], ..Bell::default() });
    let cut = vec![Move::Comes(Happening::Use { spot: Spot::Point(name("tree")), hold: None })];
    assert_eq!(way.shut, Some(Shut::DeadEnd(cut)));
}

/// Of the answers about his health one is tried for each way the two conditions can take it: below, between and above.
/// His death fails the mission, or it would shut the way to the win.
#[test]
fn an_answer_between_two_that_conditions_ask_is_tried() {
    // His death loses the mission: else it would be a place from which this win cannot be reached.
    let between = "\n    on enter=bank if=\"health(baker) > 30 and health(baker) < 60\" {\n        win\n    }\n    on killed=baker {\n        fail \"He is dead.\"\n    }";
    assert_eq!(only_way_of(&needed(&Bell { stages: &[("crossing", between)], ..Bell::default() })).shut, None);
    // A condition that no health at all meets is refused by the compiler. This one only the search can see through.
    let nowhere = "\n    on enter=bank if=\"health(baker) > 60 and killed(baker) == 1\" {\n        win\n    }";
    assert_eq!(only_way_of(&needed(&Bell { stages: &[("crossing", nowhere)], ..Bell::default() })).shut, Some(Shut::NoWin));
}

#[test]
fn only_a_stash_that_something_asks_about_is_searched() {
    let stage = "\n    on enter=bank if=\"found(box) == 1\" {\n        win\n    }";
    let with = |things| only_way(&Bell { things, stages: &[("crossing", stage)], ..Bell::default() });
    let one = with("thing box stash at=\"tree\"");
    let two = with("thing box stash at=\"tree\"\nthing sack stash at=\"tree\"");
    assert_eq!(one.shut, None);
    assert_eq!((two.shut, two.states), (None, one.states));
}

const GONG: &str = "target gong at=\"tree\" title=\"Gong\" lives=3 hurt-by=work";

/// A pin is only seen: a rule that sets one may have fired or not.
#[test]
fn a_pin_does_not_tell_two_places_apart() {
    let with = |step: &str| {
        let stage = format!("\n    on enter=orchard {{\n        {step}\n    }}{WIN_AT_THE_BRIDGE}");
        only_way(&Bell { stages: &[("crossing", &stage)], ..Bell::default() }).states
    };
    assert_eq!(with("marker at=tree label=\"Here\""), with("hint \"Here.\""));
}

#[test]
fn the_harm_of_a_target_is_searched_only_where_something_asks_about_it() {
    let states = |things, stage| only_way(&Bell { things, stages: &[("crossing", stage)], ..Bell::default() }).states;
    assert_eq!(states(GONG, WIN_AT_THE_BRIDGE), states("", WIN_AT_THE_BRIDGE));
    let stage = "\n    on destroyed=gong {\n        win\n    }";
    assert_eq!(only_way(&Bell { things: GONG, stages: &[("crossing", stage)], ..Bell::default() }).shut, None);
}
