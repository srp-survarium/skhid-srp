use super::*;

const RADIO: Spot = Spot { x: 0.0, z: 0.0 };
const REPORT_MS: u32 = 6_000;

fn man(id: usize, x: f32) -> Man {
    Man { id, at: Spot::new(x, 0.0), is_free: true, is_there: false }
}

/// A camp of five, of whom two stand, and what it knows.
struct Camp {
    order: OrderBack,
    dead: Vec<usize>,
    men: Vec<Man>,
    radio: Option<Spot>,
    has_reported: bool,
    answers: bool,
}

impl Camp {
    fn new() -> Self {
        Self { order: OrderBack::default(), dead: Vec::new(), men: vec![man(3, 9.0), man(4, 2.0)], radio: Some(RADIO), has_reported: false, answers: true }
    }

    fn at(&mut self, now_ms: u32) -> Step {
        let now = Situation { now_ms, dead: &self.dead, men: &self.men, radio: self.radio, has_reported: self.has_reported, answers: self.answers };
        self.order.step(&now, 3, REPORT_MS)
    }

    /// What it does from `from` to `to` in steps of `step_ms`, each change with its time.
    fn goes_through(&mut self, from: u32, to: u32, step_ms: u32) -> Vec<(u32, Step)> {
        (from..=to).step_by(step_ms as usize).map(|now| (now, self.at(now))).collect()
    }
}

#[test]
fn two_deaths_are_not_enough_and_the_third_sends_the_nearest_to_the_radio() {
    let mut camp = Camp::new();
    camp.dead = vec![0, 1];
    assert_eq!(camp.at(1_000), Step::Stays);
    camp.dead.push(2);
    assert_eq!(camp.at(1_050), Step::Reports(4));
    assert!(!camp.order.calls_back(7), "nothing is said yet");
}

#[test]
fn who_has_reported_has_told_every_group_and_they_shout_as_they_go() {
    for step_ms in [20, 25] {
        let mut camp = Camp::new();
        camp.dead = vec![0, 1, 2];
        camp.at(1_000);
        assert_eq!(camp.at(1_000 + step_ms), Step::Reports(4));
        camp.has_reported = true;
        assert_eq!(camp.at(8_000), Step::Leaves { shouts: Some(3) });
        assert_eq!(camp.order.is_told(), Some(true));
        assert!(camp.order.calls_back(7) && camp.order.calls_back(8));
        let shouts = camp.goes_through(8_000 + step_ms, 14_000, step_ms);
        let shouted: Vec<u32> = shouts.iter().filter(|(_, step)| *step != Step::Leaves { shouts: None }).map(|&(at, _)| at).collect();
        assert_eq!(shouted, [11_000, 14_000]);
    }
}

#[test]
fn a_man_stopped_at_the_radio_leaves_them_untold_and_only_who_hears_goes() {
    let mut camp = Camp::new();
    camp.dead = vec![0, 1, 2];
    camp.at(1_000);
    // He is shot before he has spoken.
    camp.men.retain(|man| man.id != 4);
    camp.dead.push(4);
    assert_eq!(camp.at(3_000), Step::Leaves { shouts: Some(3) });
    assert_eq!(camp.order.is_told(), Some(false));
    assert!(!camp.order.calls_back(7));
    camp.order.is_heard_by(7);
    assert!(camp.order.calls_back(7) && !camp.order.calls_back(8));
}

#[test]
fn a_cut_radio_leaves_them_untold_from_the_start_or_while_he_speaks() {
    let mut camp = Camp::new();
    (camp.dead, camp.radio) = (vec![0, 1, 2], None);
    assert_eq!(camp.at(1_000), Step::Leaves { shouts: Some(3) });
    assert_eq!(camp.order.is_told(), Some(false));

    let mut cut = Camp::new();
    cut.dead = vec![0, 1, 2];
    cut.at(1_000);
    cut.radio = None;
    cut.at(2_000);
    assert_eq!(cut.order.is_told(), Some(false));
}

#[test]
fn who_cannot_get_to_the_radio_gives_it_up() {
    let mut camp = Camp::new();
    camp.dead = vec![0, 1, 2];
    camp.at(0);
    assert_eq!(camp.at(REPORT_MS + COMES_WITHIN_MS), Step::Reports(4));
    assert!(matches!(camp.at(REPORT_MS + COMES_WITHIN_MS + 25), Step::Leaves { .. }));
    assert_eq!(camp.order.is_told(), Some(false));
}

#[test]
fn nobody_shouts_who_is_there_already_and_a_shout_before_they_go_says_nothing() {
    let mut camp = Camp::new();
    camp.order.is_heard_by(7);
    camp.radio = None;
    camp.dead = vec![0, 1, 2];
    camp.men.iter_mut().for_each(|man| man.is_there = true);
    assert_eq!(camp.at(1_000), Step::Leaves { shouts: None });
    assert!(!camp.order.calls_back(7));
}

/// Two were known dead at the checkpoint: one more after the restart is the third, and the same two are not counted anew.
#[test]
fn a_kept_order_keeps_its_count_and_who_was_reporting_reports_again() {
    let mut camp = Camp::new();
    camp.dead = vec![0, 1];
    camp.at(1_000);
    camp.order = camp.order.as_kept();
    camp.dead = Vec::new();
    assert_eq!(camp.at(90_000), Step::Stays);
    camp.dead = vec![2];
    assert_eq!(camp.at(91_000), Step::Reports(4));
    camp.order = camp.order.as_kept();
    camp.dead = Vec::new();
    assert_eq!(camp.at(200_000), Step::Reports(4));
}

#[test]
fn a_kept_order_that_was_given_stays_given() {
    let mut camp = Camp::new();
    (camp.dead, camp.radio) = (vec![0, 1, 2], None);
    camp.at(1_000);
    camp.order.is_heard_by(7);
    camp.order = camp.order.as_kept();
    camp.dead = Vec::new();
    assert_eq!(camp.at(90_000), Step::Leaves { shouts: Some(3) });
    assert!(camp.order.calls_back(7) && !camp.order.calls_back(8));
}

#[test]
fn a_place_that_is_another_mans_now_counts_anew() {
    let mut camp = Camp::new();
    camp.radio = None;
    camp.dead = vec![0, 1];
    camp.at(1_000);
    camp.dead = vec![0];
    camp.at(2_000);
    camp.dead = vec![0, 1];
    assert!(matches!(camp.at(3_000), Step::Leaves { .. }));
}

#[test]
fn with_nobody_to_answer_the_report_tells_nobody_and_who_hears_goes() {
    for step_ms in [20, 25] {
        // Gone before the report, or between the report and the answer: a restart in between changes neither.
        for gone_from_the_start in [true, false] {
            let mut camp = Camp::new();
            camp.dead = vec![0, 1, 2];
            camp.answers = !gone_from_the_start;
            camp.at(1_000);
            camp.order = camp.order.as_kept();
            assert_eq!(camp.at(1_000 + step_ms), Step::Reports(4));
            (camp.answers, camp.has_reported) = (false, true);
            assert_eq!(camp.at(8_000), Step::Leaves { shouts: Some(3) });
            assert_eq!(camp.order.is_told(), Some(false));
            assert!(!camp.order.calls_back(7));
            camp.order.is_heard_by(7);
            assert!(camp.order.calls_back(7));
        }
    }
}

#[test]
fn an_order_to_groups_that_have_all_gone_back_already_is_no_news() {
    assert_eq!([vec![], vec![false, false], vec![true, false], vec![true, true]].map(is_news), [true, true, true, false]);
}
