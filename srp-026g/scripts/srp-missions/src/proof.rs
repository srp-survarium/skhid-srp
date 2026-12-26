//! Whether a mission may be offered as far as its story tells: it can be won in every order of play, and never shows
//! more tasks than there is room for. The story is searched, and what was found is told in words.

use mission::Mission;
use mission_run::run::{Busy, MOST_SIDE_TASKS, MOST_STATES, Move, Report, Shut, Way, search};

/// Gives remarks on what may not be meant, or what keeps the mission from being offered.
pub fn proof(mission: &Mission) -> Result<Vec<String>, Vec<String>> {
    let report = search(mission);
    let faults = faults(&report);
    if faults.is_empty() { Ok(warnings(&report)) } else { Err(faults) }
}

/// Each kind of fault once, of the first way to draw and play the mission that has it.
fn faults(report: &Report) -> Vec<String> {
    let shut = report.ways.iter().find_map(|way| way.shut.as_ref().map(|shut| (way, shut)));
    let shut = shut.map(|(way, shut)| match shut {
        Shut::NoWin => format!("{}: no order of play ends in a win", named(way)),
        Shut::DeadEnd(moves) => format!("{}: the mission can no longer be won {}", named(way), after(moves)),
    });
    let crowded = report.ways.iter().find_map(|way| way.crowded.as_ref().map(|crowd| (way, crowd)));
    let crowded = crowded.map(|(way, crowd)| {
        let way = named(way);
        let tasks: Vec<String> = crowd.tasks.iter().map(|task| format!("'{task}'")).collect();
        let (stage, tasks) = (&crowd.stage, tasks.join(", "));
        format!("{way}: in stage '{stage}' more than {MOST_SIDE_TASKS} tasks can be open beside the goal: {tasks}")
    });
    let cut_short = report.ways.iter().find(|way| way.cut_short).map(|way| {
        let way = named(way);
        let worst = report.ways.iter().find(|way| way.cut_short).map_or_else(String::new, |way| busiest(&way.busiest));
        format!("{way}: the story has more than {MOST_STATES} states, so it is not proven that it can always be won{worst}")
    });
    [shut, crowded, cut_short].into_iter().flatten().collect()
}

/// What the states of a search that stopped are multiplied by the most.
fn busiest(busiest: &[Busy]) -> String {
    if busiest.is_empty() {
        return String::new();
    }
    let worst: Vec<String> = busiest.iter().map(|one| format!("{} (x{:.2})", one.what, one.times)).collect();
    format!("; most of its states come from: {}", worst.join(", "))
}

/// The rules that no order of play comes to, and those that can fire before their time.
fn warnings(report: &Report) -> Vec<String> {
    let rules = report.unfired.iter();
    let unfired = rules.map(|(stage, line)| format!("stage '{stage}', line {line}: no order of play fires this rule"));
    let early = report.early.iter().map(|early| {
        let (within, line, stage, thing) = (&early.within, early.line, &early.stage, &early.thing);
        format!("stage '{within}', line {line}: '{thing}' can be delivered before '{stage}' begins, though the stage has it carried itself: the rule then fires as the stage begins")
    });
    unfired.chain(early).collect()
}

fn named(way: &Way) -> String {
    let players = if way.players == 1 { "1 player".to_owned() } else { format!("{} players", way.players) };
    let options = way.options.iter().map(|(variant, option)| format!(", {variant}={option}"));
    format!("at level '{}' with {players}{}", way.level, options.collect::<String>())
}

fn after(moves: &[Move]) -> String {
    if moves.is_empty() {
        return "from the start".to_owned();
    }
    let moves: Vec<String> = moves.iter().map(ToString::to_string).collect();
    format!("after this: {}", moves.join("; "))
}
