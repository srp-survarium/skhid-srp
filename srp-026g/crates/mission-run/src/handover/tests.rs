use super::*;

const PLAYER: usize = 2;
const UNTIL: Duration = Duration::from_secs(20);

fn halves() -> Halves {
    Halves {
        rows: [MotionRow::new(0).unwrap(), MotionRow::new(1).unwrap()],
        lasts: Duration::from_secs(6),
        mark: Duration::from_secs(2),
        waiting: None,
    }
}

fn row(row: u8) -> MotionRow {
    MotionRow::new(row).unwrap()
}

/// Each man's clips to wait by; their rows are apart for the two, and from those of the pair.
fn waiting_clips() -> [Waiting; 2] {
    [10, 20].map(|first| {
        let clip = |at, ms| Clip { row: row(first + at), lasts: Duration::from_millis(ms) };
        Waiting {
            reach: clip(0, 5000),
            reached: Duration::from_millis(3800),
            hold: row(first + 1),
            hand_over: clip(2, 4000),
            mark: Duration::from_millis(400),
            put_away: clip(3, 3000),
        }
    })
}

/// The man at the origin, who faces whoever stands ahead of him.
fn man() -> Man {
    Man { feet: [0.0; 3], faces: [0.0, 1.0], is_calm: true, health: 100.0 }
}

fn player_at(metres: f32) -> Player {
    Player::Stands { feet: [0.0, 0.0, metres], health: 100.0, fires: false }
}

/// The man begins the whole of his half, without clips to wait by.
fn half(of: usize) -> Does {
    Does::Begins(Clip { row: halves().rows[of], lasts: halves().lasts })
}

/// The pair, what is seen of the two, and the time.
struct Field {
    pair: Handover,
    man: Option<Man>,
    player: Player,
    ms: u32,
}

impl Field {
    /// The man waits for a player, who does this part.
    fn waiting(part: PlayersPart) -> Field {
        let mut field = Field::asked(part, halves());
        assert_eq!(field.after(0), [Does::Moves, Does::Looks]);
        field
    }

    /// The man has begun to reach out, his clips to wait by being [`waiting_clips`].
    fn reaching(until: Duration) -> Field {
        let mut field = Field::asked(PlayersPart::Takes, Halves { waiting: Some(waiting_clips()), ..halves() });
        field.pair.until = until;
        let [takes, _] = waiting_clips();
        assert_eq!(field.after(0), [Does::Moves, Does::Looks, Does::Begins(takes.reach)]);
        field
    }

    fn asked(part: PlayersPart, halves: Halves) -> Field {
        let pair = Handover::new(4, Name::new("friend").unwrap(), part, halves, UNTIL);
        Field { pair, man: Some(man()), player: player_at(1.0), ms: 0 }
    }

    /// Looks every `step` ms until something is to be done: when that was, and what.
    fn until_something(&mut self, step: u32) -> (u32, Vec<Does>) {
        loop {
            let does = self.after(step);
            if !does.is_empty() {
                return (self.ms, does);
            }
            assert!(self.ms < 60_000, "nothing comes of it");
        }
    }

    /// A player has pressed and the man has begun.
    fn playing() -> Field {
        let mut field = Field::waiting(PlayersPart::Takes);
        assert!(field.press(PLAYER));
        assert_eq!(field.after(100), [half(0)]);
        field
    }

    fn after(&mut self, ms: u32) -> Vec<Does> {
        self.ms += ms;
        let at = Duration::from_millis(self.ms.into());
        let player = self.pair.player_at().is_some().then_some(self.player);
        self.pair.look(&Seen { at, now_ms: self.ms, man: self.man, player })
    }

    fn press(&mut self, place: usize) -> bool {
        self.pair.joined(place, Duration::from_millis(self.ms.into()))
    }
}

#[test]
fn the_man_plays_the_half_of_whoever_has_the_thing_first_or_second() {
    for (part, row) in [(PlayersPart::Takes, 0), (PlayersPart::Gives, 1)] {
        let mut field = Field::waiting(part);
        assert!(field.press(PLAYER));
        assert_eq!(field.after(100), [half(row)]);
    }
}

#[test]
fn a_player_takes_the_thing_at_the_mark_and_the_man_is_free_at_the_end() {
    let mut field = Field::playing();
    assert_eq!(field.after(1900), []);
    assert_eq!(field.after(200), [Does::Tells]);
    assert_eq!(field.after(4000), [Does::Ends]);
}

#[test]
fn looks_of_any_step_tell_the_story_once_at_the_mark() {
    for step in [20, 25, 50] {
        let mut field = Field::playing();
        let told: Vec<u32> = (1..=200).filter(|_| field.after(step).contains(&Does::Tells)).map(|look| look * step).take(2).collect();
        assert_eq!(told, [2000], "{step} ms");
    }
}

#[test]
fn the_first_who_presses_is_the_one() {
    let mut field = Field::waiting(PlayersPart::Takes);
    assert!(field.press(PLAYER));
    assert!(!field.press(PLAYER + 1));
    assert_eq!(field.pair.player_at(), Some(PLAYER));
    assert!(!field.pair.is_waiting());
}

#[test]
fn the_man_begins_once_he_faces_the_player_or_has_had_his_time_to_turn() {
    for (turns_to_him, late_ms) in [(true, 100), (false, 1500)] {
        let mut field = Field::waiting(PlayersPart::Takes);
        field.man = Some(Man { faces: [1.0, 0.0], ..man() });
        assert!(field.press(PLAYER));
        assert_eq!(field.after(75), []);
        if turns_to_him {
            field.man = Some(man());
        }
        assert_eq!(field.after(late_ms), [half(0)]);
    }
}

#[test]
fn what_breaks_it_off_before_the_mark_has_him_wait_and_begin_again() {
    for player in [player_at(AWAY_M + 1.0), Player::Out] {
        let mut field = Field::playing();
        field.player = player;
        assert_eq!(field.after(1000), [Does::Breaks, Does::Moves]);
        assert_eq!(field.after(100), [Does::Moves, Does::Looks]);
        field.player = player_at(1.0);
        assert!(field.press(PLAYER + 1));
        assert_eq!(field.after(100), [half(0)]);
    }
}

#[test]
fn a_player_who_leaves_after_the_mark_changes_nothing() {
    let mut field = Field::playing();
    field.after(2500);
    field.player = Player::Out;
    assert_eq!(field.after(1000), []);
    assert_eq!(field.after(3000), [Does::Ends]);
}

#[test]
fn a_death_of_either_ends_the_step() {
    let mut field = Field::playing();
    field.player = Player::Dead;
    assert_eq!(field.after(1000), [Does::Breaks, Does::Tells, Does::Ends]);
    let mut field = Field::playing();
    field.man = None;
    assert_eq!(field.after(1000), [Does::Breaks, Does::Tells, Does::Ends]);
}

#[test]
fn a_man_at_whom_nobody_presses_stops_waiting_at_the_step_timeout() {
    let mut field = Field::waiting(PlayersPart::Takes);
    assert_eq!(field.after(20_000), [Does::Tells, Does::Ends]);
}

/// The clip that holds the thing out, which keeps the man as long as the step waits and until he has put it away.
fn holds(at_ms: u32, until: Duration) -> Does {
    let [takes, _] = waiting_clips();
    let lasts = until - Duration::from_millis(at_ms.into()) + takes.put_away.lasts;
    Does::Begins(Clip { row: takes.hold, lasts })
}

#[test]
fn a_man_with_clips_to_wait_by_reaches_out_then_holds_it_out_and_hands_it_over_from_there() {
    let [takes, _] = waiting_clips();
    for step in [20, 25, 50] {
        let mut field = Field::reaching(UNTIL);
        assert_eq!(field.until_something(step), (3800, vec![holds(3800, UNTIL)]), "{step} ms");
        assert!(field.press(PLAYER));
        assert_eq!(field.after(step), [Does::Begins(takes.hand_over)]);
        let pressed = field.ms;
        assert_eq!(field.until_something(step), (pressed + 400, vec![Does::Tells]), "{step} ms");
        assert_eq!(field.until_something(step), (pressed + 4000, vec![Does::Ends]), "{step} ms");
    }
}

#[test]
fn a_press_while_he_reaches_out_waits_until_he_has() {
    let [takes, _] = waiting_clips();
    for step in [20, 25, 50] {
        let mut field = Field::reaching(UNTIL);
        field.after(1000);
        assert!(field.press(PLAYER));
        assert_eq!(field.until_something(step), (3800, vec![Does::Begins(takes.hand_over)]), "{step} ms");
    }
}

#[test]
fn at_the_step_timeout_he_puts_it_away_and_is_free_once_he_has() {
    let [takes, _] = waiting_clips();
    for step in [20, 25, 50] {
        let until = Duration::from_millis(6000);
        let mut field = Field::reaching(until);
        assert_eq!(field.until_something(step), (3800, vec![holds(3800, until)]), "{step} ms");
        assert_eq!(field.until_something(step), (6000, vec![Does::Begins(takes.put_away), Does::Tells]), "{step} ms");
        assert!(!field.press(PLAYER));
        assert_eq!(field.until_something(step), (9000, vec![Does::Ends]), "{step} ms");
    }
}

#[test]
fn a_timeout_while_he_reaches_out_lets_him_end_that_first() {
    let [takes, _] = waiting_clips();
    let mut field = Field::reaching(Duration::from_millis(1000));
    assert_eq!(field.until_something(50), (3800, vec![Does::Begins(takes.put_away), Does::Tells]));
}

#[test]
fn a_fight_takes_the_thing_out_of_his_hand_and_he_reaches_out_again_after_it() {
    let [takes, _] = waiting_clips();
    let mut field = Field::reaching(UNTIL);
    field.man = Some(Man { is_calm: false, ..man() });
    assert_eq!(field.after(1000), [Does::Breaks, Does::Moves]);
    field.man = Some(man());
    assert_eq!(field.after(1000), [Does::Moves, Does::Looks, Does::Begins(takes.reach)]);
}

#[test]
fn a_player_who_stops_before_the_mark_leaves_him_holding_it_out() {
    let mut field = Field::reaching(UNTIL);
    field.until_something(50);
    assert!(field.press(PLAYER));
    field.after(50);
    field.player = Player::Out;
    assert_eq!(field.after(100), [holds(3950, UNTIL), Does::Looks]);
    assert!(field.pair.is_waiting());
}
