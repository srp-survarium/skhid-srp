use super::*;

const MEN: [usize; 2] = [0, 1];
const UNTIL: Duration = Duration::from_secs(20);

fn act() -> PairAct {
    PairAct {
        rows: [MotionRow::new(0).unwrap(); 2],
        lasts: Duration::from_secs(6),
        mark: Duration::from_secs(2),
        apart_m: 1.0,
        aside_m: 0.5,
        seated: false,
        waiting: None,
    }
}

fn man(at: Vec3) -> Man {
    Man { feet: at, yaw: 0.0, stands_still: true, is_calm: true, sits: false, health: 100.0 }
}

fn standing(stand: Stand) -> Man {
    Man { yaw: (-stand.way.x).atan2(stand.way.z), ..man(stand.at) }
}

/// The pair, what is seen of it, and the time.
struct Field {
    meetings: Meetings,
    men: Option<[Man; 2]>,
    others: Vec<Vec3>,
    secs: f32,
}

impl Field {
    fn asked() -> Field {
        let mut meetings = Meetings::default();
        let names = ["first", "second"].map(|name| Name::new(name).unwrap());
        meetings.ask(MEN, names, act(), UNTIL);
        Field { meetings, men: Some([man(Vec3::ZERO), man(Vec3::new(0.0, 0.0, 8.0))]), others: Vec::new(), secs: 0.0 }
    }

    fn look(&mut self) -> Vec<Does> {
        let at = Duration::from_secs_f32(self.secs);
        let steps = |_: Vec3, to: Vec3| Some(to);
        let seen = Seen { at, now_ms: at.as_millis() as u32, men: self.men, others: &self.others, steps: &steps };
        self.meetings.look(MEN, &seen)
    }

    fn stands(&self) -> [Stand; 2] {
        MEN.map(|man| self.meetings.stand_of(man).unwrap())
    }

    fn arrive(&mut self) {
        self.men = Some(self.stands().map(standing));
    }

    /// Both walk there and begin.
    fn playing() -> Field {
        let mut field = Field::asked();
        assert_eq!(field.look(), [Does::Moves]);
        field.arrive();
        assert_eq!(field.look(), [Does::Begins]);
        field
    }

    fn after(&mut self, secs: f32) -> Vec<Does> {
        self.secs += secs;
        self.look()
    }

    fn hurt(&mut self) {
        self.men.as_mut().unwrap()[1].health -= 10.0;
    }

    fn is_over(&self) -> bool {
        self.meetings.pairs().next().is_none()
    }
}

#[test]
fn the_two_begin_together_and_only_when_both_stand_right() {
    let mut field = Field::asked();
    assert_eq!(field.look(), [Does::Moves]);
    let [first, second] = field.stands();
    assert!((second.at - first.at - act().offset(first.way)).length() < 1e-5);
    assert!((first.way + second.way).length() < 1e-5);
    let mut men = [first, second].map(standing);
    men[1].feet = men[1].feet + Vec3::new(1.0, 0.0, 0.0);
    field.men = Some(men);
    assert_eq!(field.after(1.0), []);
    men[1] = Man { yaw: standing(second).yaw + 1.0, ..standing(second) };
    field.men = Some(men);
    assert_eq!(field.after(1.0), []);
    let mut walking = [first, second].map(standing);
    walking[0].stands_still = false;
    field.men = Some(walking);
    assert_eq!(field.after(1.0), []);
    field.arrive();
    assert_eq!(field.after(1.0), [Does::Begins]);
}

#[test]
fn the_story_goes_on_at_the_mark_and_the_two_are_free_at_the_end() {
    let mut field = Field::playing();
    assert_eq!(field.after(1.9), []);
    assert_eq!(field.after(0.2), [Does::Tells]);
    assert_eq!(field.after(0.2), []);
    assert_eq!(field.after(4.0), [Does::Tells, Does::Ends]);
    assert!(field.is_over());
}

#[test]
fn a_shot_before_the_mark_has_them_begin_again_from_the_walk() {
    let mut field = Field::playing();
    field.hurt();
    assert_eq!(field.after(1.0), [Does::Breaks, Does::Moves]);
    assert_eq!(field.after(0.1), [Does::Moves]);
    field.arrive();
    assert_eq!(field.after(1.0), [Does::Begins]);
}

#[test]
fn a_fight_after_the_mark_ends_the_pair() {
    let mut field = Field::playing();
    assert_eq!(field.after(2.5), [Does::Tells]);
    field.men.as_mut().unwrap()[0].is_calm = false;
    assert_eq!(field.after(0.5), [Does::Breaks, Does::Tells, Does::Ends]);
    assert!(field.is_over());
}

#[test]
fn a_death_before_or_after_the_mark_ends_the_pair() {
    for secs in [1.0, 3.0] {
        let mut field = Field::playing();
        field.after(secs);
        field.men = None;
        assert_eq!(field.look(), [Does::Breaks, Does::Tells, Does::Ends]);
        assert!(field.is_over());
    }
}

#[test]
fn a_pair_that_never_stands_right_ends_at_the_step_timeout() {
    let mut field = Field::asked();
    assert_eq!(field.look(), [Does::Moves]);
    assert_eq!(field.after(UNTIL.as_secs_f32()), [Does::Tells, Does::Ends]);
    assert!(field.is_over());
}

#[test]
fn a_player_on_their_place_makes_them_stand_elsewhere() {
    let mut field = Field::asked();
    assert_eq!(field.look(), [Does::Moves]);
    let taken = field.stands()[0].at;
    field.others = vec![taken];
    assert_eq!(field.after(1.0), [Does::Moves]);
    assert!(field.stands().iter().all(|stand| (stand.at - taken).length() >= ROOM_M));
}

#[test]
fn where_there_is_no_room_they_wait_where_they_are() {
    let mut field = Field::asked();
    field.others = (-3..=12).flat_map(|z| (-3..=3).map(move |x| Vec3::new(x as f32, 0.0, z as f32))).collect();
    assert_eq!(field.look(), [Does::Moves]);
    assert_eq!(field.stands().map(|stand| stand.at), field.men.unwrap().map(|man| man.feet));
    assert_eq!(field.after(1.0), []);
    field.others.clear();
    assert_eq!(field.after(1.0), [Does::Moves]);
}

#[test]
fn a_new_step_for_one_of_the_two_forgets_the_pair() {
    let mut field = Field::playing();
    let names = ["first", "third"].map(|name| Name::new(name).unwrap());
    assert_eq!(field.meetings.ask([0, 2], names, act(), UNTIL), MEN);
    assert_eq!(field.meetings.pairs().collect::<Vec<_>>(), [[0, 2]]);
}

#[test]
fn a_restart_ends_the_pair_under_way_and_gives_both_men_back() {
    for mut field in [Field::asked(), Field::playing()] {
        field.meetings.end_all();
        assert_eq!(field.meetings.pairs().count(), 0);
        assert!(MEN.iter().all(|&man| field.meetings.stand_of(man).is_none()));
    }
}

fn seated_act() -> PairAct {
    PairAct { apart_m: 0.0, aside_m: 1.0, seated: true, ..act() }
}

/// Two men on seats a metre apart, both looking the same way.
fn seated() -> [Man; 2] {
    let [x, z] = forward(0.0);
    let second = seated_act().offset(Vec3::new(x, 0.0, z));
    [Vec3::ZERO, second].map(|at| Man { sits: true, ..man(at) })
}

/// What a seated pair does when it is looked at every `step_ms` for 40 s, with `men` as they are at each time. With it,
/// that nobody was ever given a place to stand at.
fn seated_pair_over(step_ms: u32, men: impl Fn(u32) -> [Man; 2]) -> Vec<(u32, Does)> {
    let mut meetings = Meetings::default();
    meetings.ask(MEN, ["first", "second"].map(|name| Name::new(name).unwrap()), seated_act(), UNTIL);
    let others = Vec::new();
    let steps = |_: Vec3, to: Vec3| Some(to);
    let mut told = Vec::new();
    for now_ms in (0..40_000).step_by(step_ms as usize) {
        let at = Duration::from_millis(now_ms.into());
        let seen = Seen { at, now_ms, men: Some(men(now_ms)), others: &others, steps: &steps };
        told.extend(meetings.look(MEN, &seen).into_iter().map(|does| (now_ms, does)));
        assert!(MEN.iter().all(|&man| meetings.stand_of(man).is_none()), "at {now_ms} ms");
    }
    told
}

#[test]
fn two_who_sit_make_their_motion_where_they_sit_once_both_do() {
    for step_ms in [20, 25] {
        let told = seated_pair_over(step_ms, |now_ms| {
            let [first, second] = seated();
            [first, Man { sits: now_ms >= 1_000, ..second }]
        });
        assert_eq!(told.first(), Some(&(1_000, Does::Begins)), "{step_ms}: {told:?}");
        // the story goes on at the mark, and the games are told again at the end, as with a standing pair
        let count = |wanted: Does| told.iter().filter(|(_, does)| *does == wanted).count();
        assert_eq!([count(Does::Moves), count(Does::Begins), count(Does::Breaks), count(Does::Tells)], [0, 1, 0, 2], "{step_ms}");
    }
}

#[test]
fn two_who_do_not_sit_side_by_side_the_same_way_make_no_motion() {
    for step_ms in [20, 25] {
        let farther = seated_pair_over(step_ms, |_| {
            let [first, second] = seated();
            [first, Man { feet: second.feet * 1.5, ..second }]
        });
        let turned = seated_pair_over(step_ms, |_| {
            let [first, second] = seated();
            [first, Man { yaw: std::f32::consts::PI, ..second }]
        });
        assert!(!farther.iter().chain(&turned).any(|(_, does)| *does == Does::Begins), "{step_ms}: {farther:?} {turned:?}");
    }
}
