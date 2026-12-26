use super::*;

const TABLE: Position = Position { x: 1.0, y: 0.8, z: 2.0 };

fn things(is: ThingAt) -> Things {
    Things::from([(Name::new("case").expect("a name"), is)])
}

#[test]
fn what_was_set_down_is_taken_up_again_and_what_was_delivered_never() {
    let delivered = ThingAt::Delivered { at: TABLE, by: 3 };
    assert_eq!((ThingAt::SetDown(TABLE).to_take(), delivered.to_take()), (Some(TABLE), None));
    assert_eq!((ThingAt::SetDown(TABLE).lies(), ThingAt::SetDown(TABLE).carrier()), (Some(TABLE), None));
}

#[test]
fn setting_a_thing_down_is_no_fall_and_taking_it_up_again_is_a_taking() {
    let name = || Name::new("case").expect("a name");
    let (held, set) = (things(ThingAt::Hands(3)), things(ThingAt::SetDown(TABLE)));
    assert_eq!(changes(&held, &set).count(), 0);
    let taken: Vec<_> = changes(&set, &held).collect();
    assert_eq!(taken, [Happening::Taken { thing: name(), by: None }]);
}
