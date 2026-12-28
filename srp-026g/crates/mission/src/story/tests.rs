use super::Happening;
use crate::{Name, Played, Seconds, Spot, Who};

#[test]
fn of_two_happenings_the_same_one_is_always_the_first() {
    let name = |word: &str| Name::new(word).unwrap();
    let use_of = |point: &str, hold: Option<f64>| Happening::Use {
        spot: Spot::Point(name(point)),
        hold: hold.map(Seconds),
    };
    let in_order = [
        Happening::Enter { area: name("bank"), who: Who::Humans },
        Happening::Enter { area: name("orchard"), who: Who::Humans },
        use_of("bridge", None),
        use_of("bridge", Some(2.0)),
        use_of("bridge", Some(10.0)),
        use_of("tree", None),
        Happening::Seen(name("watch")),
        Happening::Done(Played::Talk(name("chat"))),
    ];
    let mut happenings = in_order.clone();
    happenings.reverse();
    happenings.sort();
    assert_eq!(happenings, in_order);
}
