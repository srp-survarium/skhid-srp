use super::*;

fn slot(stance: &str, name: &str) -> ClipSlot {
    let row = rows(LIST).find(|row| row.stance == stance && row.name == name).expect(name);
    ClipSlot::new(row.slot).expect("a slot")
}

/// The line of the list with this stance and name, from its length on.
fn rest_of(stance: &str, name: &str) -> &'static str {
    let line = LIST.lines().find(|line| line.split('\t').take(2).eq([stance, name])).expect(name);
    line.splitn(3, '\t').nth(2).expect("a length")
}

/// A man who plays the twin must end, move his hand and show his things as the others do at the same fire.
#[test]
fn every_twin_has_its_plain_clip_with_the_same_length_and_marks() {
    let twins = rows(LIST).filter_map(|row| Some((row.stance, row.name.strip_suffix(SUFFIX)?, row.name)));
    let mut count = 0;
    for (stance, plain, name) in twins {
        assert_eq!(rest_of(stance, name), rest_of(stance, plain), "{name}");
        count += 1;
    }
    assert!(count >= 3);
}

#[test]
fn a_list_without_the_twin_gives_the_plain_clip() {
    const PLAIN: &str = "stand\ta\t100\ncrouch\tb\t100\ncrouch\tc\t100\ncrouch\tb_bulky\t100\n";
    let at = |slot| ClipSlot::new(slot).expect("a slot");
    assert_eq!(twin_in(PLAIN, at(OF_A_STANCE)), Some(at(OF_A_STANCE + 2)));
    assert_eq!(twin_in(PLAIN, at(OF_A_STANCE + 1)), None);
    assert_eq!(twin_in(PLAIN, at(0)), None);
}

#[test]
fn a_bulky_man_plays_the_twin_and_any_other_the_plain_clip() {
    let fire = slot("crouch", "srp_fire_hold");
    let twin = slot("crouch", "srp_fire_hold_bulky");
    assert_eq!(worn(&mut None, fire, 7, || true), twin);
    assert_eq!(worn(&mut None, fire, 7, || false), fire);
    let talk = slot("stand", "srp_talk_long");
    assert_eq!(worn(&mut None, talk, 7, || true), talk);
}

#[test]
fn the_choice_is_made_as_the_clip_starts_and_not_again() {
    let fire = slot("crouch", "srp_fire_hold");
    let mut kept = None;
    assert_eq!(worn(&mut kept, fire, 7, || false), fire);
    assert_eq!(worn(&mut kept, fire, 7, || true), fire);
    assert_eq!(worn(&mut kept, fire, 40, || true), slot("crouch", "srp_fire_hold_bulky"));
}
