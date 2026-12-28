use std::collections::BTreeMap;

use mission::Text;
use mission::cast::{People, Person};

use super::super::super::meadow::{Bell, Play, name};
use super::super::tests::Nobody;
use super::{Moment, filled, reading_time};

#[test]
fn a_line_says_its_number_as_it_is_now_in_the_form_for_one_or_for_more() {
    let ring = "
    on enter=bank {
        add rung 1
    }
    on when=\"rung == 9\" {
        win
    }";
    let bell = Bell {
        head: "fact rung 0 min=0 max=9",
        stages: &[("ring", ring)],
        ..Bell::default()
    };
    let mut mission = bell.compiled();
    let villagers = &mut mission.cast.groups.get_mut(&name("villagers")).unwrap();
    let person = Person {
        shown_name: name("villager"),
        look: name("villager"),
        profile: name("man"),
    };
    villagers.people.push(People::Unnamed {
        count: 2,
        per_player: None,
        person,
    });
    let mut play = Play::begin(mission);
    let said = |play: &Play, line: &str| {
        let moment = Moment {
            run: &play.run,
            world: &play.world,
            around: &Nobody,
            offered: &BTreeMap::new(),
            friends: &BTreeMap::new(),
            things: &BTreeMap::new(),
            at_work: &[],
            workers: &[],
            calling: &[],
        };
        filled(&Text::read(line).unwrap(), moment)
    };
    let rung = "It rang once.|It rang {now:rung} times.{#bell}";
    assert_eq!(said(&play, rung), "It rang 0 times.");
    play.enter(1, "bank");
    assert_eq!(said(&play, rung), "It rang once.");
    for (line, words) in [
        ("{n:villagers} people live here.", "3 people live here."),
        ("One man.|{n:villagers} men.", "3 men."),
        (
            "One of the group.|{now:villagers} of the group.",
            "One of the group.",
        ),
        (
            "One of the side.|{now:locals} of the side.",
            "2 of the side.",
        ),
        ("Ring \\| rest.", "Ring | rest."),
    ] {
        assert_eq!(said(&play, line), words);
    }
}

#[test]
fn words_stay_as_long_as_it_takes_to_read_them() {
    for (words, seconds) in [(1, 2), (5, 2), (6, 3), (20, 7), (40, 7)] {
        let line = vec!["word"; words].join(" ");
        assert_eq!(reading_time(&line), seconds, "{words}");
    }
}
