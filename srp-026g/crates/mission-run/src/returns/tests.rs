use super::*;

const UNUSED: Seat = Seat::Unused;

fn seats(seats: [Seat; 3]) -> Vec<(usize, Seat)> {
    [7, 8, 9].into_iter().zip(seats).collect()
}

#[test]
fn one_sets_out_for_each_death_and_no_more_than_there_are_seats() {
    let out = |dead, now| due(dead, false, &seats(now)).sets_out;
    assert_eq!(out(0, [UNUSED; 3]), [0; 0]);
    assert_eq!(out(1, [UNUSED; 3]), [7]);
    assert_eq!(out(5, [UNUSED; 3]), [7, 8, 9]);
    assert_eq!(out(2, [Seat::Coming, UNUSED, UNUSED]), [8], "one is on his way for the first");
    assert_eq!(out(1, [Seat::Done, UNUSED, UNUSED]), [0; 0], "he who came for him does not come again");
}

#[test]
fn once_they_fight_nobody_sets_out_and_nobody_arrives() {
    let due = due(3, true, &seats([Seat::Done, Seat::Coming, UNUSED]));
    assert_eq!(due, Due { sets_out: Vec::new(), given_up: vec![8, 9] });
}

#[test]
fn each_man_sets_out_after_a_time_of_his_own_inside_the_span() {
    let span = Span { low: 20.0, high: 60.0 };
    let times: Vec<Duration> = (0..8).map(|man| sets_out_after(span, draw(77, man))).collect();
    assert!(times.iter().all(|time| (Duration::from_secs(20)..=Duration::from_secs(60)).contains(time)), "{times:?}");
    assert!(times.windows(2).any(|two| two[0] != two[1]), "{times:?}");
    assert_eq!(sets_out_after(span, draw(77, 3)), times[3], "the same every time it is asked");
}
