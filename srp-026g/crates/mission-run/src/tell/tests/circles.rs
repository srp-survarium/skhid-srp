//! The circles to search in, and the pins of the things whose place is known.

use super::*;
use crate::meadow::WAY_OUT;
use crate::tell::pins::pins_line;
use crate::tell::things::circles_line;

/// A sack that is to be searched for and a stash. Where a match of the tests draws nothing but zeros, a circle's middle
/// is north of its thing, a fifth of the radius away.
fn play() -> Play {
    let ring = "
    goal find marker=thing:sack
    on enter=bank {
        reveal chest area within=5
    }
    on enter=orchard {
        reveal sack exact
        reveal chest exact
        reveal chest area within=9
    }";
    Play::of(&Bell {
        tasks: "objective find order=1 {\n    goal \"Find it.\"\n}",
        things: "thing sack carried at=\"tree\" shown=area within=10 task=find carriers=\"baker\"\n\
                 thing chest stash at=\"bridge\"",
        stages: &[("ring", &format!("{ring}{WAY_OUT}"))],
        ..Bell::default()
    })
}

/// The goal's line, the pins beside it and the circles, while the sack is as this says.
fn shown(play: &Play, sack: ThingAt) -> [String; 3] {
    let offered = BTreeMap::new();
    let things = [(name("sack"), sack)].into();
    let moment = Moment { things: &things, ..moment(play, &Nobody, &offered) };
    let goal = crate::tell::ShownGoal::of(None, moment);
    let goal = crate::tell::goal_line(goal.as_ref(), moment.run.state().time);
    [goal, pins_line(None, moment), circles_line(None, moment)]
}

const ON_THE_GROUND: ThingAt = ThingAt::Ground(Position { x: 1.0, y: 0.5, z: 2.0 });

#[test]
fn a_thing_to_be_searched_for_has_a_circle_beside_it_and_no_pin() {
    let mut play = play();
    assert_eq!(shown(&play, ON_THE_GROUND), ["G 0 - - c|Find it.", "I -|", "O 100,400,1000,50|"]);
    play.enter(1, "bank");
    assert_eq!(shown(&play, ON_THE_GROUND)[2], "O 100,400,1000,50 500,100,500,0||");
    // In somebody's hands it is nowhere to be searched for, and its pin is on him.
    assert_eq!(shown(&play, ThingAt::Hands(7)), ["G 0 - @7|Find it.", "I -|", "O 500,100,500,0|"]);
}

#[test]
fn what_is_revealed_exactly_has_a_pin_and_stays_so() {
    let mut play = play();
    play.enter(1, "bank");
    play.enter(2, "orchard");
    // The sack's is the goal's own, and the stash's is beside it.
    assert_eq!(shown(&play, ON_THE_GROUND), ["G 0 - 100,50,200|Find it.", "I 500,0,0|", "O -|"]);
    let spot = Spot::Thing(name("chest"));
    play.happens(Duration::from_secs(3), Happening::Use { spot, hold: Some(Seconds(3.0)) });
    assert_eq!(shown(&play, ON_THE_GROUND)[1], "I -|");
}

#[test]
fn a_goal_whose_thing_only_its_tasks_text_tells_of_says_to_read_it() {
    let goal_of = |task: &str| {
        let play = Play::of(&Bell {
            tasks: &format!("objective find order=1 {{\n    goal \"Find it.\"\n{task}}}"),
            things: "thing sack carried at=\"tree\" shown=hidden task=find carriers=\"baker\"",
            stages: &[("ring", "\n    goal find\n    on enter=orchard {\n        win\n    }")],
            ..Bell::default()
        });
        shown(&play, ON_THE_GROUND)[0].clone()
    };
    assert_eq!(goal_of("    text \"It lies under the tree.\"\n"), "G 0 - - h|Find it.");
    assert_eq!(goal_of(""), "G 0 - -|Find it.", "nothing to read");
}

#[test]
fn what_is_found_has_a_pin_or_a_circle_as_its_line_says_until_it_is_taken() {
    let things = "thing latch key at=\"bridge\" title=\"A latch key\" shown=exact\n\
                  thing note key at=\"bridge\" title=\"A note\" shown=area within=10\n\
                  thing spare key at=\"bridge\" title=\"A spare key\"";
    let mut play = Play::of(&Bell { things, stages: &[("ring", WAY_OUT)], ..Bell::default() });
    let told = |play: &Play| {
        let offered = BTreeMap::new();
        let things = BTreeMap::new();
        let moment = Moment { things: &things, ..moment(play, &Nobody, &offered) };
        [pins_line(None, moment), circles_line(None, moment)]
    };
    assert_eq!(told(&play), ["I 500,0,0|", "O 500,200,1000,0|A note"]);
    let spot = Spot::Thing(name("latch"));
    play.happens(Duration::from_secs(3), Happening::Use { spot, hold: Some(Seconds(3.0)) });
    assert_eq!(told(&play), ["I -|", "O 500,200,1000,0|A note"]);
}
