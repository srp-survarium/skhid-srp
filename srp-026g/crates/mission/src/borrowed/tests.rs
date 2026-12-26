use super::*;

#[test]
fn in_play_a_borrowed_man_comes_and_before_a_scenes_picture_he_does_not() {
    assert!(Screen::Play.lets_in(0));
    assert!(!Screen::Picture.lets_in(0));
}

/// Whatever the length of a tick, he is in before the black ends or not at all.
#[test]
fn under_a_black_he_comes_only_if_he_stands_there_before_it_ends() {
    for step in [25, 20] {
        let black = Screen::Black { since: 10_000 };
        let last = (10_000u32..20_000).step_by(step).take_while(|&enters| black.lets_in(enters)).last();
        assert_eq!(last, Some(11_400));
    }
}
