use super::*;

const PLAYER: usize = 2;
const UNTIL: Duration = Duration::from_secs(20);

fn halves() -> Halves {
    Halves {
        rows: [MotionRow::new(0).unwrap(), MotionRow::new(1).unwrap()],
        lasts: Duration::from_secs(6),
        mark: Duration::from_secs(2),
    }
}

/// The man at the origin, who faces whoever stands ahead of him.
fn man() -> Man {
    Man { feet: [0.0; 3], faces: [0.0, 1.0], is_calm: true, health: 100.0 }
}

fn player_at(metres: f32) -> Player {
    Player::Stands { feet: [0.0, 0.0, metres], health: 100.0, fires: false }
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
        let pair = Handover::new(4, Name::new("friend").unwrap(), part, halves(), UNTIL);
        let mut field = Field { pair, man: Some(man()), player: player_at(1.0), ms: 0 };
        assert_eq!(field.after(0), [Does::Moves, Does::Looks]);
        field
    }

    /// A player has pressed and the man has begun.
    fn playing() -> Field {
        let mut field = Field::waiting(PlayersPart::Takes);
        assert!(field.press(PLAYER));
        assert_eq!(field.after(100), [Does::Begins]);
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
        assert_eq!(Field::waiting(part).pair.row(), halves().rows[row]);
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
        assert_eq!(field.after(late_ms), [Does::Begins]);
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
        assert_eq!(field.after(100), [Does::Begins]);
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
