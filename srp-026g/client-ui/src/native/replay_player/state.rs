//! The replay player without its picture: one state, changed by the game's
//! calls and by what the viewer does, and what it asks of the game then.
use super::message::{Key, Message, Playback};
use super::roster::{self, Followed, Row, Seats, Watching};
use super::seek::{Along, Length, SeekBar};
use super::speed::Speed;
use ui_abi::{ButtonSound, Perspective, Position, ReplayAction};

/// The buttons under the seek bar and the one under the list. The two
/// marker buttons are not among them: they are always grey.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Button {
    Start,
    PreviousFrame,
    PlayPause,
    NextFrame,
    End,
    SmoothCamera,
    FreeView,
}

/// The arrows of the speed box.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Arrow {
    Slower,
    Faster,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Press {
    Click,
    /// Held down, it asks again.
    Repeat,
    /// Let go over it after it repeated: heard as a click, and no step.
    RepeatEnd,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Thumb {
    Pressed,
    /// Where the thumb's centre is now, with the offset it was pressed at.
    Dragged(Along),
    /// Let go anywhere. Over the thumb it is heard as a click.
    Released {
        over_thumb: bool,
    },
}

/// What of a player's row was clicked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum RowPart {
    /// The row itself.
    Name,
    /// `1st` or `3rd`. The row sees that click too and says nothing of it.
    View(Perspective),
}

/// What the viewer did to a control. A greyed button says nothing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Input {
    /// The pointer came over a button, an arrow, `1st`, `3rd` or the thumb.
    /// The track and the rows are silent.
    Hovered,
    Clicked(Button),
    Arrow(Arrow, Press),
    /// The track pressed at this place.
    Track(Along),
    Thumb(Thumb),
    /// A row by its own seats, `Row::seats`.
    Row(Seats, RowPart),
}

#[derive(Clone, PartialEq, Debug)]
pub(super) enum Event {
    Game(Message),
    Input(Input),
}

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Replay {
    bar: SeekBar,
    playback: Playback,
    speed: Speed,
    smooth: bool,
    rows: Vec<Row>,
    present: Seats,
    watching: Watching,
}

/// Left, Right, A and D, in milliseconds.
const SEEK_KEY: f64 = 5000.;
/// The comma and the full stop: the game's tick.
const TICK_KEY: f64 = 50.;
/// The frame buttons, which the game's release has at one millisecond.
const FRAME_BUTTON: f64 = 1.;

const CLICK: ReplayAction = ReplayAction::Sound(ButtonSound::Click);
const HOVER: ReplayAction = ReplayAction::Sound(ButtonSound::Hover);

fn sought(to: Option<Position>) -> Vec<ReplayAction> {
    to.map(ReplayAction::Seek).into_iter().collect()
}

fn asked(row: Followed) -> Vec<ReplayAction> {
    row.seats
        .places()
        .map(|place| ReplayAction::Follow(place, row.view))
        .collect()
}

impl Replay {
    pub fn new() -> Self {
        Self {
            bar: SeekBar::at_start_of(Length::from_millis(0)),
            playback: Playback::Playing,
            speed: Speed::NORMAL,
            smooth: false,
            rows: Vec::new(),
            present: Seats::NONE,
            watching: Watching::Player(None),
        }
    }

    pub fn bar(&self) -> &SeekBar {
        &self.bar
    }

    pub fn playback(&self) -> Playback {
        self.playback
    }

    pub fn speed(&self) -> Speed {
        self.speed
    }

    pub fn smooth(&self) -> bool {
        self.smooth
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The row the list lights.
    pub fn is_lit(&self, row: &Row) -> bool {
        self.watching.lit() == Some(row.seats)
    }

    /// A button that is not enabled is grey.
    pub fn enabled(&self, button: Button) -> bool {
        match button {
            Button::Start | Button::PreviousFrame => self.bar.can_go_back(),
            Button::NextFrame | Button::End => self.bar.can_go_on(),
            Button::PlayPause | Button::SmoothCamera | Button::FreeView => true,
        }
    }

    pub fn arrow_enabled(&self, arrow: Arrow) -> bool {
        self.next_speed(arrow).is_some()
    }

    fn next_speed(&self, arrow: Arrow) -> Option<Speed> {
        match arrow {
            Arrow::Slower => self.speed.slower(),
            Arrow::Faster => self.speed.faster(),
        }
    }

    /// The new state, and what to ask of the game, in order.
    pub fn apply(&mut self, event: Event) -> Vec<ReplayAction> {
        match event {
            Event::Game(message) => self.told(message),
            Event::Input(input) => self.used(input),
        }
    }

    fn told(&mut self, message: Message) -> Vec<ReplayAction> {
        match message {
            Message::Data(length) => {
                self.bar = SeekBar::at_start_of(length);
                self.speed = Speed::NORMAL;
                // The rate is the game's own and outlives a replay: the one
                // watched before may have left another.
                return vec![ReplayAction::Rate(self.speed.rate())];
            }
            Message::Smooth(smooth) => self.smooth = smooth,
            Message::Players(listed) => self.rows = roster::rows(listed),
            Message::Length(length) => self.bar.set_length(length),
            Message::Position(position) => self.bar.follow(position),
            Message::Playback(playback) => self.playback = playback,
            Message::Key(key) => return self.key(key),
            Message::Places(present) => {
                let came = present.without(self.present);
                self.present = present;
                return self.watching.returning(came).map(asked).unwrap_or_default();
            }
        }
        Vec::new()
    }

    fn key(&mut self, key: Key) -> Vec<ReplayAction> {
        let flying = matches!(self.watching, Watching::Free(_));
        let step = match key {
            Key::StrafeBack | Key::StrafeForward if flying => return Vec::new(),
            Key::Back | Key::StrafeBack => -SEEK_KEY,
            Key::Forward | Key::StrafeForward => SEEK_KEY,
            Key::TickBack => -TICK_KEY,
            Key::TickForward => TICK_KEY,
            Key::Pause => return vec![self.toggle_playback()],
            Key::Followed => {
                self.watching = self.watching.player_key();
                return Vec::new();
            }
            Key::FreeView => {
                self.watching = self.watching.free_key();
                return Vec::new();
            }
            Key::Another => {
                self.watching = self.watching.another_key();
                return Vec::new();
            }
        };
        sought(self.bar.seek_by(step))
    }

    /// Shown at once. The game says the same with its next position.
    fn toggle_playback(&mut self) -> ReplayAction {
        self.playback = match self.playback {
            Playback::Playing => Playback::Paused,
            Playback::Paused => Playback::Playing,
        };
        ReplayAction::Toggle(self.playback == Playback::Playing)
    }

    fn used(&mut self, input: Input) -> Vec<ReplayAction> {
        match input {
            Input::Hovered => vec![HOVER],
            Input::Clicked(button) => {
                let mut actions = self.click(button);
                // One that its own click greyed is as silent as a grey one.
                if self.enabled(button) {
                    actions.push(CLICK);
                }
                actions
            }
            Input::Arrow(arrow, press) => self.arrow(arrow, press),
            Input::Track(along) => sought(self.bar.seek_along(along)),
            Input::Thumb(Thumb::Pressed) => {
                self.bar.grab();
                Vec::new()
            }
            Input::Thumb(Thumb::Dragged(along)) => {
                self.bar.drag(along);
                Vec::new()
            }
            Input::Thumb(Thumb::Released { over_thumb }) => {
                let mut actions = sought(self.bar.release());
                actions.extend(over_thumb.then_some(CLICK));
                actions
            }
            Input::Row(seats, part) => {
                let (view, sound) = match part {
                    RowPart::Name => (Perspective::FirstPerson, None),
                    RowPart::View(view) => (view, Some(CLICK)),
                };
                let row = Followed { seats, view };
                self.watching = Watching::Player(Some(row));
                // The game follows the place that is in the match and does
                // nothing for the player's others.
                let mut actions = asked(row);
                actions.extend(sound);
                actions
            }
        }
    }

    fn click(&mut self, button: Button) -> Vec<ReplayAction> {
        match button {
            Button::Start => sought(self.bar.seek_to_start()),
            Button::PreviousFrame => sought(self.bar.seek_by(-FRAME_BUTTON)),
            Button::NextFrame => sought(self.bar.seek_by(FRAME_BUTTON)),
            Button::End => sought(self.bar.seek_to_end()),
            Button::PlayPause => vec![self.toggle_playback()],
            Button::SmoothCamera => {
                self.smooth = !self.smooth;
                vec![ReplayAction::Smooth(self.smooth)]
            }
            Button::FreeView => {
                self.watching = Watching::Free(None);
                vec![ReplayAction::FreeView]
            }
        }
    }

    fn arrow(&mut self, arrow: Arrow, press: Press) -> Vec<ReplayAction> {
        let (stepped, sound) = match press {
            Press::Click => (self.next_speed(arrow), Some(CLICK)),
            Press::Repeat => (self.next_speed(arrow), None),
            Press::RepeatEnd => (None, Some(CLICK)),
        };
        let rate = stepped.map(|speed| {
            self.speed = speed;
            ReplayAction::Rate(speed.rate())
        });
        rate.into_iter().chain(sound).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Value;
    use ui_abi::{REPLAY_SEATS, ReplayPlace};

    /// The state as the game's own calls set it up: the load, then the
    /// match's start, then a frame.
    fn replay(length: u32, position: u32) -> Replay {
        let mut replay = Replay::new();
        let data = Value::Object([("match_time".to_owned(), 1_000_000u32.into())].into());
        assert_eq!(call(&mut replay, "set_data", vec![data]), [rate(1.)]);
        call(&mut replay, "set_camera_smooth", vec![true.into()]);
        call(&mut replay, "set_match_time", vec![length.into()]);
        call(&mut replay, "set_position", vec![position.into()]);
        call(&mut replay, "set_play_state", vec![false.into()]);
        replay
    }

    fn call(replay: &mut Replay, path: &str, args: Vec<Value>) -> Vec<ReplayAction> {
        replay.apply(Event::Game(Message::parse(path, &args).unwrap()))
    }

    fn key(replay: &mut Replay, name: &str) -> Vec<ReplayAction> {
        call(replay, "srp_key", vec![name.into()])
    }

    fn input(replay: &mut Replay, input: Input) -> Vec<ReplayAction> {
        replay.apply(Event::Input(input))
    }

    fn click(replay: &mut Replay, button: Button) -> Vec<ReplayAction> {
        input(replay, Input::Clicked(button))
    }

    fn present(replay: &mut Replay, places: &[usize]) -> Vec<ReplayAction> {
        let flags = (0..REPLAY_SEATS).map(|place| places.contains(&place).into());
        call(replay, "srp_places", flags.collect())
    }

    fn seek(ms: u32) -> ReplayAction {
        ReplayAction::Seek(Position::from_millis(ms))
    }

    fn rate(value: f64) -> ReplayAction {
        ReplayAction::Rate(ui_abi::PlaybackRate::new(value).unwrap())
    }

    const FIRST: Perspective = Perspective::FirstPerson;
    const THIRD: Perspective = Perspective::ThirdPerson;

    fn follow(place: u32, view: Perspective) -> ReplayAction {
        ReplayAction::Follow(ReplayPlace::new(place).unwrap(), view)
    }

    /// `replay_roster` of tests/movies.rs: the last place belongs to replay
    /// 8, who came back.
    fn roster() -> Replay {
        let row = |place: u32, who: u32| {
            Value::Object(
                [
                    ("team".to_owned(), (1 + who % 2).into()),
                    ("id".to_owned(), place.into()),
                    ("name".to_owned(), format!("row {who}").into()),
                ]
                .into(),
            )
        };
        let mut seats: Vec<_> = (0..16).map(|place| row(place, place)).collect();
        seats.push(row(16, 8));
        let mut replay = replay(60_000, 0);
        call(&mut replay, "set_players_list", vec![seats.into()]);
        replay
    }

    fn choose(replay: &mut Replay, row: usize, part: RowPart) -> Vec<ReplayAction> {
        let seats = replay.rows()[row].seats;
        input(replay, Input::Row(seats, part))
    }

    fn lit(replay: &Replay) -> Vec<usize> {
        let rows = replay.rows().iter().enumerate();
        rows.filter(|(_, row)| replay.is_lit(row))
            .map(|(index, _)| index)
            .collect()
    }

    #[test]
    fn keys_play_and_seek() {
        // `interactive_replay` of tests/movies.rs.
        let mut replay = replay(60_000, 5000);
        call(&mut replay, "set_play_state", vec![true.into()]);
        assert_eq!(key(&mut replay, "pause"), [ReplayAction::Toggle(true)]);
        assert_eq!(replay.playback(), Playback::Playing);
        assert_eq!(key(&mut replay, "tick_forward"), [seek(5050)]);
        assert_eq!(key(&mut replay, "tick_back"), [seek(5000)]);
        assert_eq!(key(&mut replay, "forward"), [seek(10_000)]);
        assert_eq!(key(&mut replay, "strafe_forward"), [seek(15_000)]);
        assert_eq!(key(&mut replay, "strafe_back"), [seek(10_000)]);
        assert_eq!(key(&mut replay, "back"), [seek(5000)]);
        assert_eq!(key(&mut replay, "pause"), [ReplayAction::Toggle(false)]);
    }

    #[test]
    fn a_key_stops_at_the_ends_and_asks_nothing_there() {
        let mut replay = replay(7000, 3000);
        assert_eq!(key(&mut replay, "back"), [seek(0)]);
        assert_eq!(key(&mut replay, "back"), []);
        assert_eq!(key(&mut replay, "tick_back"), []);
        assert_eq!(key(&mut replay, "forward"), [seek(5000)]);
        assert_eq!(key(&mut replay, "forward"), [seek(7000)]);
        assert_eq!(key(&mut replay, "forward"), []);
        assert_eq!(key(&mut replay, "tick_forward"), []);
    }

    #[test]
    fn buttons_ask_once_and_then_click() {
        // `replay_transport` of tests/movies.rs, whose sounds go elsewhere.
        let mut replay = replay(3600, 1500);
        call(&mut replay, "set_camera_smooth", vec![false.into()]);
        for (button, asked) in [
            (Button::PlayPause, ReplayAction::Toggle(false)),
            (Button::NextFrame, seek(1501)),
            (Button::PreviousFrame, seek(1500)),
            (Button::SmoothCamera, ReplayAction::Smooth(true)),
            (Button::SmoothCamera, ReplayAction::Smooth(false)),
        ] {
            assert_eq!(click(&mut replay, button), [asked, CLICK], "{button:?}");
        }
        assert_eq!(input(&mut replay, Input::Hovered), [HOVER]);
    }

    #[test]
    fn a_button_its_own_click_greys_is_silent() {
        // ButtonClick plays its sound after the click's handler, `if(enabled)`.
        let mut replay = replay(1000, 1);
        assert_eq!(click(&mut replay, Button::PreviousFrame), [seek(0)]);
        assert!(!replay.enabled(Button::Start) && !replay.enabled(Button::PreviousFrame));
        assert!(replay.enabled(Button::End) && replay.enabled(Button::NextFrame));
        assert_eq!(click(&mut replay, Button::Start), []);
        assert_eq!(click(&mut replay, Button::End), [seek(1000)]);
        assert!(!replay.enabled(Button::End) && !replay.enabled(Button::NextFrame));
        assert_eq!(click(&mut replay, Button::Start), [seek(0)]);
        assert_eq!(click(&mut replay, Button::NextFrame), [seek(1), CLICK]);
    }

    #[test]
    fn the_track_asks_once_and_the_thumb_when_let_go() {
        let mut replay = replay(1000, 200);
        let along = |share| Along::nearest(share);
        assert_eq!(input(&mut replay, Input::Track(along(0.6005))), [seek(600)]);
        assert_eq!(input(&mut replay, Input::Thumb(Thumb::Pressed)), []);
        let drag = Input::Thumb(Thumb::Dragged(along(0.25)));
        assert_eq!(input(&mut replay, drag), []);
        assert_eq!(call(&mut replay, "set_position", vec![650u32.into()]), []);
        assert_eq!(replay.bar().along(), along(0.25));
        let over = Input::Thumb(Thumb::Released { over_thumb: true });
        assert_eq!(input(&mut replay, over), [seek(250), CLICK]);
        input(&mut replay, Input::Thumb(Thumb::Pressed));
        let away = Input::Thumb(Thumb::Released { over_thumb: false });
        assert_eq!(input(&mut replay, away), [seek(250)]);
        // A key took the drag's place.
        input(&mut replay, Input::Thumb(Thumb::Pressed));
        assert_eq!(key(&mut replay, "tick_forward"), [seek(300)]);
        assert_eq!(input(&mut replay, away), []);
    }

    #[test]
    fn an_arrow_steps_on_a_click_and_while_held() {
        let mut replay = replay(1000, 0);
        let faster = |press| Input::Arrow(Arrow::Faster, press);
        let slower = |press| Input::Arrow(Arrow::Slower, press);
        assert_eq!(input(&mut replay, faster(Press::Click)), [rate(1.1), CLICK]);
        assert_eq!(input(&mut replay, faster(Press::Repeat)), [rate(0.1 * 12.)]);
        assert_eq!(input(&mut replay, faster(Press::RepeatEnd)), [CLICK]);
        assert_eq!(replay.speed().to_string(), "1.2");
        for _ in 0..19 {
            input(&mut replay, slower(Press::Repeat));
        }
        assert_eq!(replay.speed().to_string(), "0.02");
        assert!(replay.arrow_enabled(Arrow::Slower));
        // The arrows' sound does not ask whether they are still enabled.
        assert_eq!(
            input(&mut replay, slower(Press::Click)),
            [rate(0.01), CLICK]
        );
        assert!(!replay.arrow_enabled(Arrow::Slower) && replay.arrow_enabled(Arrow::Faster));
        assert_eq!(input(&mut replay, slower(Press::Repeat)), []);
    }

    #[test]
    fn a_row_follows_every_place_and_again_the_one_that_returns() {
        // `replay_roster` of tests/movies.rs, with the sounds.
        let mut replay = roster();
        assert_eq!(present(&mut replay, &[8]), []);
        for view in [FIRST, THIRD] {
            assert_eq!(
                choose(&mut replay, 1, RowPart::View(view)),
                [follow(8, view), follow(16, view), CLICK]
            );
        }
        assert_eq!(lit(&replay), [1]);
        assert_eq!(present(&mut replay, &[16]), [follow(16, THIRD)]);
        assert_eq!(present(&mut replay, &[16]), []);
        assert_eq!(present(&mut replay, &[3, 16]), []);
        assert_eq!(
            click(&mut replay, Button::FreeView),
            [ReplayAction::FreeView, CLICK]
        );
        assert!(lit(&replay).is_empty());
        assert_eq!(present(&mut replay, &[8]), []);
        assert_eq!(
            choose(&mut replay, 0, RowPart::Name),
            [follow(0, FIRST)],
            "a row is silent and in first person"
        );
        assert_eq!(lit(&replay), [0]);
    }

    #[test]
    fn a_and_d_seek_only_while_a_player_is_watched() {
        let mut replay = roster();
        assert_eq!(key(&mut replay, "strafe_forward"), [seek(5000)]);
        assert_eq!(key(&mut replay, "free_view"), []);
        assert_eq!(key(&mut replay, "strafe_forward"), []);
        assert_eq!(key(&mut replay, "strafe_back"), []);
        assert_eq!(key(&mut replay, "forward"), [seek(10_000)]);
        assert_eq!(key(&mut replay, "followed"), []);
        assert_eq!(key(&mut replay, "strafe_forward"), [seek(15_000)]);
        click(&mut replay, Button::FreeView);
        assert_eq!(key(&mut replay, "strafe_forward"), []);
        choose(&mut replay, 0, RowPart::Name);
        assert_eq!(key(&mut replay, "strafe_forward"), [seek(20_000)]);
    }

    #[test]
    fn the_free_view_key_keeps_the_row_and_the_next_player_drops_it() {
        let mut replay = roster();
        present(&mut replay, &[0]);
        choose(&mut replay, 0, RowPart::View(THIRD));
        key(&mut replay, "free_view");
        assert_eq!(lit(&replay), [0]);
        // Not followed in the free view, nor when it ends: nobody came in.
        present(&mut replay, &[]);
        assert_eq!(present(&mut replay, &[0]), []);
        // The game has no next player there.
        key(&mut replay, "another");
        assert_eq!(key(&mut replay, "followed"), []);
        present(&mut replay, &[]);
        assert_eq!(present(&mut replay, &[0]), [follow(0, THIRD)]);
        key(&mut replay, "another");
        assert!(lit(&replay).is_empty());
        present(&mut replay, &[]);
        assert_eq!(present(&mut replay, &[0]), []);
    }

    #[test]
    fn loading_starts_at_the_beginning_at_normal_speed() {
        let mut replay = replay(60_000, 5000);
        input(&mut replay, Input::Arrow(Arrow::Faster, Press::Click));
        let length = Length::from_millis(1_000_000);
        assert_eq!(replay.apply(Event::Game(Message::Data(length))), [rate(1.)]);
        assert_eq!(replay.speed(), Speed::NORMAL);
        assert_eq!(*replay.bar(), SeekBar::at_start_of(length));
        assert!(replay.smooth());
    }
}
