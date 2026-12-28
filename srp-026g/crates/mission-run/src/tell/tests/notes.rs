//! Tab's notes, and the row of the keys that the squad holds.

use super::*;

const PAPERS: &str = "thing letter document at=\"bridge\" title=\"A letter\" {
    page \"Come at dawn.\"
}
thing bill document at=\"bridge\" title=\"A bill\" task=bake {
    page \"Three loaves.\"
}
thing latch key at=\"bridge\" title=\"A latch key\"";

const BAKING: &str = "objective bake order=1 {
    goal \"Bake.\"
}";

const RING: &str = "
    on entered {
        objective show bake
    }
    on enter=bank {
        objective done bake
    }
    on use=bridge prompt=\"Open the hatch\" needs=latch {
        hint \"Open.\"
    }
    on enter=orchard {
        win
    }";

fn papers() -> Show {
    let mut show = Show::of(Play::of(&Bell { tasks: BAKING, things: PAPERS, stages: &[("ring", RING)], ..Bell::default() }));
    show.wait_until(1);
    show.hears(3, "L en");
    show.lines();
    show
}

impl Show {
    /// The player at this place takes what is found, as the match does it: the story first, then the panels.
    fn takes(&mut self, by: usize, second: u64, thing: &str) {
        let used = Happening::Use { spot: Spot::Thing(name(thing)), hold: Some(Seconds(3.0)) };
        self.play.happens(Duration::from_secs(second), used);
        let offered = offered(&self.play, None);
        let told = self.teller.finds(&name(thing), Some(by), moment(&self.play, &*self.around, &offered));
        self.keep(told);
        self.after(|_| {});
    }

    /// The notes' and the keys' lines since the last time, without their seconds.
    fn papers_told(&mut self) -> Vec<String> {
        let lines = self.lines();
        let lines = lines.lines().map(|line| line.trim_start().split_once(' ').expect("a second and a line").1);
        let papers = lines.filter(|line| ["D ", "R ", "Y "].iter().any(|kind| line.contains(kind)));
        papers.map(str::to_owned).collect()
    }
}

#[test]
fn a_note_is_told_before_the_news_of_it_and_the_finder_alone_is_told_that_it_is_his() {
    let mut show = papers();
    show.hears(5, "L en");
    show.lines();
    show.takes(5, 2, "letter");
    let note = "D 2 0|A letter|Come at dawn.";
    let told = [note, "R 2 mate|", &format!("to 5: {note}"), "to 5: R 2 own|"];
    assert_eq!(show.papers_told(), told);
}

#[test]
fn a_panel_that_speaks_later_has_the_notes_in_the_order_of_finding() {
    let mut show = papers();
    show.takes(3, 2, "letter");
    show.takes(3, 3, "bill");
    show.lines();
    show.hears(3, "L en");
    assert_eq!(show.papers_told(), ["D 2 0|A letter|Come at dawn.", "D 0 0|A bill|Three loaves."]);
}

#[test]
fn a_note_is_told_again_once_its_task_is_done() {
    let mut show = papers();
    show.takes(3, 2, "bill");
    show.lines();
    show.after(|play| play.enter(4, "bank"));
    assert_eq!(show.papers_told(), ["D 0 1|A bill|Three loaves."]);
}

#[test]
fn a_key_stands_in_its_row_until_nothing_needs_it() {
    let mut show = papers();
    show.takes(3, 2, "latch");
    assert_eq!(show.papers_told(), ["Y |A latch key"]);
    show.hears(3, "L en");
    assert_eq!(show.papers_told(), ["Y |A latch key"], "a panel that speaks later reads it too");
    let used = Happening::Use { spot: Spot::Point(name("bridge")), hold: None };
    show.after(|play| play.happens(Duration::from_secs(4), used));
    assert_eq!(show.papers_told(), ["Y |"]);
}
