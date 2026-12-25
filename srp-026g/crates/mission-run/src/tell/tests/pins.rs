//! The pins that steps set beside the goal's.

use super::*;
use crate::meadow::WAY_OUT;

const TASKS: &str = "objective ring_it order=1 {
    short \"The bell\"
    goal \"Ring the bell.\"
}";

const RING: &str = "
    goal ring_it marker=bridge
    on enter=bank {
        marker at=weir label=\"The weir\"
        marker at=bridge label=\"The bridge\"
        marker at=baker label=\"The baker\"
    }
    on enter=orchard {
        marker at=weir label=\"Old weir\"
        unmark at=baker
    }
    on enter=shed {
        unmark at=weir
        unmark at=bridge
    }";

fn marked() -> Show {
    let mut show = Show::of(Play::of(&Bell {
        tasks: TASKS,
        stages: &[("ring", &format!("{RING}{WAY_OUT}"))],
        ..Bell::default()
    }));
    show.around = Box::new(Baker { metres: 30.0 });
    show.wait_until(1);
    show.hears(3, "L en");
    assert!(!show.lines().contains(" I "), "no pin is marked yet");
    show.after(|play| play.enter(2, "bank"));
    show
}

/// The rows of pins that were told since this was last asked.
fn pins(show: &mut Show) -> Vec<String> {
    let lines = show.lines();
    let rows = lines.lines().filter_map(|line| line.split_once(" I "));
    rows.map(|(_, row)| row.to_owned()).collect()
}

#[test]
fn a_marked_place_has_a_pin_until_it_is_taken_away() {
    let mut show = marked();
    // The bridge has the goal's pin, and the baker's follows him.
    assert_eq!(pins(&mut show), ["4000,0,0 @7|The weir|The baker"]);
    show.after(|play| play.enter(3, "orchard"));
    assert_eq!(pins(&mut show), ["4000,0,0|Old weir"]);
    show.after(|play| play.enter(4, "shed"));
    assert_eq!(pins(&mut show), ["-|"]);
}

#[test]
fn a_man_without_a_body_has_no_pin_until_he_has_one() {
    let mut show = marked();
    show.lines();
    show.around = Box::new(Nobody);
    show.wait_until(3);
    assert_eq!(pins(&mut show), ["4000,0,0|The weir"]);
}

#[test]
fn a_panel_that_says_its_language_again_is_told_the_pins() {
    let mut show = marked();
    show.lines();
    show.hears(3, "L en");
    assert_eq!(pins(&mut show), ["4000,0,0 @7|The weir|The baker"]);
}
