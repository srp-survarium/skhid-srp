use super::super::Meetings;
use super::*;

const MAN: usize = 4;
const PLAYER: usize = 2;
const UNTIL: Duration = Duration::from_secs(20);

fn act() -> PairAct {
    PairAct {
        rows: [MotionRow::new(0).unwrap(), MotionRow::new(1).unwrap()],
        lasts: Duration::from_secs(6),
        mark: Duration::from_secs(2),
        apart_m: 1.0,
        aside_m: 0.0,
    }
}

/// The man at the origin, who looks at whoever stands ahead of him.
fn man() -> Man {
    Man { feet: Vec3::ZERO, yaw: 0.0, is_calm: true, health: 100.0 }
}

fn player_at(metres: f32) -> Player {
    let [x, z] = forward(0.0);
    Player::Stands { feet: Vec3::new(x, 0.0, z) * metres, health: 100.0, fires: false }
}

/// The pair, what is seen of the two, and the time.
struct Field {
    meetings: Meetings,
    man: Option<Man>,
    player: Player,
    secs: f32,
}

impl Field {
    /// The man waits for a player, who does this part.
    fn waiting(part: PlayersPart) -> Field {
        let mut meetings = Meetings::default();
        meetings.ask_with_player(MAN, Name::new("friend").unwrap(), part, act(), UNTIL);
        let mut field = Field { meetings, man: Some(man()), player: player_at(1.0), secs: 0.0 };
        assert_eq!(field.after(0.0), [DoesWithPlayer::Moves, DoesWithPlayer::Looks]);
        field
    }

    /// A player has pressed and the man has begun.
    fn playing() -> Field {
        let mut field = Field::waiting(PlayersPart::Takes);
        assert!(field.press(PLAYER));
        assert_eq!(field.after(0.1), [DoesWithPlayer::Begins]);
        field
    }

    fn after(&mut self, secs: f32) -> Vec<DoesWithPlayer> {
        self.secs += secs;
        let at = Duration::from_secs_f32(self.secs);
        let has_pressed = self.meetings.with_player(MAN).is_some_and(|pair| pair.player_at().is_some());
        let player = has_pressed.then_some(self.player);
        self.meetings.look_with_player(MAN, &SeenWithPlayer { at, now_ms: at.as_millis() as u32, man: self.man, player })
    }

    fn press(&mut self, place: usize) -> bool {
        let at = Duration::from_secs_f32(self.secs);
        self.meetings.with_player(MAN).unwrap().joined(place, at)
    }

    fn is_waiting(&self) -> bool {
        self.meetings.waiting().next().is_some()
    }

    fn is_over(&self) -> bool {
        self.meetings.men_with_players().next().is_none()
    }
}

#[test]
fn the_man_plays_the_part_of_whoever_has_the_thing_first_or_second() {
    for (part, row) in [(PlayersPart::Takes, 0), (PlayersPart::Gives, 1)] {
        let mut field = Field::waiting(part);
        assert_eq!(field.meetings.with_player(MAN).unwrap().row(), act().rows[row]);
    }
}

#[test]
fn a_player_takes_the_thing_at_the_mark_and_the_man_is_free_at_the_end() {
    let mut field = Field::playing();
    assert_eq!(field.after(1.9), []);
    assert_eq!(field.after(0.2), [DoesWithPlayer::Tells]);
    assert_eq!(field.after(4.0), [DoesWithPlayer::Ends]);
    assert!(field.is_over());
}

#[test]
fn the_first_who_presses_is_the_one() {
    let mut field = Field::waiting(PlayersPart::Takes);
    assert!(field.press(PLAYER));
    assert!(!field.press(PLAYER + 1));
    assert_eq!(field.meetings.with_player(MAN).unwrap().player_at(), Some(PLAYER));
    assert!(!field.is_waiting());
}

#[test]
fn what_breaks_it_off_before_the_mark_has_him_wait_and_begin_again() {
    for player in [player_at(AWAY_M + 1.0), Player::Out] {
        let mut field = Field::playing();
        field.player = player;
        assert_eq!(field.after(1.0), [DoesWithPlayer::Breaks, DoesWithPlayer::Moves]);
        assert_eq!(field.after(0.1), [DoesWithPlayer::Moves, DoesWithPlayer::Looks]);
        field.player = player_at(1.0);
        assert!(field.press(PLAYER + 1));
        assert_eq!(field.after(0.1), [DoesWithPlayer::Begins]);
    }
}

#[test]
fn a_player_who_leaves_after_the_mark_changes_nothing() {
    let mut field = Field::playing();
    field.after(2.5);
    field.player = Player::Out;
    assert_eq!(field.after(1.0), []);
    assert_eq!(field.after(3.0), [DoesWithPlayer::Ends]);
}

#[test]
fn a_death_of_either_ends_the_step() {
    let mut field = Field::playing();
    field.player = Player::Dead;
    assert_eq!(field.after(1.0), [DoesWithPlayer::Breaks, DoesWithPlayer::Tells, DoesWithPlayer::Ends]);
    let mut field = Field::playing();
    field.man = None;
    assert_eq!(field.after(1.0), [DoesWithPlayer::Breaks, DoesWithPlayer::Tells, DoesWithPlayer::Ends]);
    assert!(field.is_over());
}

#[test]
fn a_man_at_whom_nobody_presses_stops_waiting_at_the_step_timeout() {
    let mut field = Field::waiting(PlayersPart::Takes);
    assert_eq!(field.after(UNTIL.as_secs_f32()), [DoesWithPlayer::Tells, DoesWithPlayer::Ends]);
    assert!(field.is_over());
}

#[test]
fn a_run_that_is_put_back_forgets_the_pair() {
    let mut field = Field::playing();
    field.meetings.end_all();
    assert!(field.is_over());
}
