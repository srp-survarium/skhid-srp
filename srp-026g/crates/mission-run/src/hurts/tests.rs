use mission::Name;
use mission_rule::{Friendly, Pain};

use super::Hurts;

#[test]
fn a_character_is_hurt_when_a_players_sum_for_his_body_grows_and_is_told_it_once() {
    let bodies = [(Name::new("baker").expect("a name"), 3)];
    let (mut hurts, mut sums) = (Hurts::default(), Friendly::default());
    assert!(hurts.hear(&sums, &bodies).is_empty());
    sums[2][0] = Pain { struck: 40, burst: 0 };
    assert!(hurts.hear(&sums, &bodies).is_empty(), "another body");
    sums[3][1] = Pain { struck: 0, burst: 10 };
    assert_eq!(hurts.hear(&sums, &bodies).len(), 1);
    assert!(hurts.hear(&sums, &bodies).is_empty());
}
