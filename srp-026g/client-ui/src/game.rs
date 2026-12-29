//! Parse callbacks into owned, typed actions on the view thread. Only the
//! game thread touches game addresses and executes a registered callback.
#![forbid(unsafe_code)]

use crate::{
    Movie, Value,
    screen::{Capture, Reply},
};
mod lobby;
mod menu;
#[cfg(any(test, windows))]
pub(crate) mod registration;
#[cfg(test)]
pub(crate) use lobby::names as lobby_names;
pub use lobby::{Move, Row};
pub use menu::Selection;
use std::{
    ffi::{CStr, CString},
    sync::{
        Arc, Mutex,
        mpsc::{self, SyncSender},
    },
    time::Duration,
};

/// An argument of a known game callback. The native reader selects
/// the layout from the operation, so a Number and a uint are distinct.
#[derive(Debug, PartialEq)]
pub enum Parameter {
    Uint(u32),
    Text(CString),
    Flag(bool),
    Rows(Vec<Row>),
}

#[derive(Debug, PartialEq)]
pub struct Notification {
    pub name: &'static CStr,
    pub args: Vec<Parameter>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabId(pub(crate) u32);

impl TabId {
    pub(crate) fn parse(value: f64) -> Option<Self> {
        uint(value).map(Self)
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

/// System and history channels are receive-only. A private line must
/// identify the conversation that was selected when it was submitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    General,
    Clan,
    Private(TabId),
    Match,
    TeamOne,
    TeamTwo,
    Squad,
    ClanTeam,
    Room,
}

impl Channel {
    fn parse(channel: f64, target: &[Value]) -> Option<Self> {
        Some(match (uint(channel)?, target) {
            (1, []) => Self::General,
            (3, []) => Self::Clan,
            // chat_handler::chat_handler starts private tabs at 6.
            (4, [Value::Number(id)]) => Self::Private(TabId::parse(*id).filter(|n| n.get() >= 6)?),
            (5, []) => Self::Match,
            (6, []) => Self::TeamOne,
            (7, []) => Self::TeamTwo,
            (8, []) => Self::Squad,
            (9, []) => Self::ClanTeam,
            (10, []) => Self::Room,
            _ => return None,
        })
    }

    pub fn code(self) -> u32 {
        match self {
            Self::General => 1,
            Self::Clan => 3,
            Self::Private(_) => 4,
            Self::Match => 5,
            Self::TeamOne => 6,
            Self::TeamTwo => 7,
            Self::Squad => 8,
            Self::ClanTeam => 9,
            Self::Room => 10,
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Function {
    Chat { text: CString, channel: Channel },
    Setting { index: usize, selection: Selection },
    Relocate(Vec<Move>),
}

#[derive(Debug, PartialEq)]
pub enum Action {
    Notify(Notification),
    Invoke(Function),
}

// The worker may cancel an as yet unclaimed request, for example when
// the game closes a view mid-call. Once claimed it must see the actual
// answer. Never send a line of chat whose caller already saw a timeout.
enum State {
    Pending(Action, SyncSender<(Value, Vec<Reply>)>),
    Claimed,
    Cancelled,
}

enum Message {
    Notify(Notification),
    Invoke(Arc<Mutex<State>>, Capture),
}

pub struct Request(Message);

impl Request {
    /// Called once on the registered handler's thread. No movie lock
    /// spans the game call. A handler can in turn update its own movie.
    pub fn dispatch(self, call: impl FnOnce(Action) -> Value) {
        match self.0 {
            Message::Notify(action) => {
                call(Action::Notify(action));
            }
            Message::Invoke(slot, capture) => {
                let pending = {
                    let mut state = slot.lock().unwrap_or_else(|e| e.into_inner());
                    std::mem::replace(&mut *state, State::Claimed)
                };
                if let State::Pending(action, response) = pending {
                    let tab = match &action {
                        Action::Invoke(Function::Chat {
                            channel: Channel::Private(id),
                            ..
                        }) => Some(*id),
                        _ => None,
                    };
                    let _ = response.try_send(capture.during(tab, || call(action)));
                }
            }
        }
    }
}

fn uint(value: f64) -> Option<u32> {
    let n = value as u32;
    (value == f64::from(n)).then_some(n)
}

// PlayerRowMenu.call is an indirect ExternalInterface.call. Place::parse
// in the arena reads the row number as one or two decimal bytes.
fn place(text: &str) -> Option<Parameter> {
    if !(1..=2).contains(&text.len())
        || !text.bytes().all(|n| n.is_ascii_digit())
        || text.parse::<u8>().ok()? >= 20
    {
        return None;
    }
    Some(Parameter::Text(CString::new(text).ok()?))
}

fn parse(movie: Movie, name: &str, values: &[Value]) -> Option<Action> {
    use Movie::*;
    use Value::{Number, String};
    let (name, args) = match (movie, name, values) {
        (MainMenu, _, _) => return menu::parse(name, values),
        (Hud, "srp_voice_menu", [String(row)]) => (c"srp_voice_menu", vec![place(row)?]),
        (Hud, "srp_player_menu", [String(row)]) => (c"srp_player_menu", vec![place(row)?]),
        (Hud, "srp_add_friend", [String(row)]) => (c"srp_add_friend", vec![place(row)?]),
        (Hud, "srp_chat_mute" | "srp_voice_mute", [String(row), String(value)]) => {
            let (method, choice) = match (name, value.as_str()) {
                ("srp_chat_mute", "0") => (c"srp_chat_mute", c"0"),
                ("srp_chat_mute", "1") => (c"srp_chat_mute", c"1"),
                ("srp_chat_mute", "2") => (c"srp_chat_mute", c"2"),
                ("srp_voice_mute", "0") => (c"srp_voice_mute", c"0"),
                ("srp_voice_mute", "1") => (c"srp_voice_mute", c"1"),
                _ => return None,
            };
            (
                method,
                vec![place(row)?, Parameter::Text(choice.to_owned())],
            )
        }
        (Hud, "srp_kit_preview", [String(index)]) => {
            // Patch 530 reads a text argument. A later hover can change the
            // selected preview before the pockets and artefacts come back.
            let index = match index.as_str() {
                "0" => c"0",
                "1" => c"1",
                "2" => c"2",
                _ => return None,
            };
            (c"srp_kit_preview", vec![Parameter::Text(index.to_owned())])
        }
        (Hud, "profile_changed", [Number(index)]) => {
            // game_world::select_profile uses the low byte. The match
            // static_info and lobby both allow at most three kits.
            let index = uint(*index).filter(|i| *i < 3)?;
            (c"profile_changed", vec![Parameter::Uint(index)])
        }
        (Hud, "sound_play", [Number(id)]) => {
            let sound = uint(*id).filter(|i| matches!(i, 0 | 1 | 5 | 12))?;
            (c"sound_play", vec![Parameter::Uint(sound)])
        }
        (Hud | LobbyMenu, "skhidChat", [String(text), Number(id), target @ ..]) => {
            let channel = Channel::parse(*id, target)?;
            if text.len() > 4096 {
                return None;
            }
            return Some(Action::Invoke(Function::Chat {
                text: CString::new(text.as_str()).ok()?,
                channel,
            }));
        }
        (LobbyMenu, _, _) => return lobby::parse(name, values),
        // chat_enter_start, chat_enter_cancel and CLIK __handleEvent
        // have no corresponding action in the game's HUD handler.
        _ => return None,
    };
    Some(Action::Notify(Notification { name, args }))
}

pub(crate) struct Game {
    kind: Movie,
    sender: SyncSender<Request>,
    capture: Capture,
}

impl Game {
    pub(crate) fn new(kind: Movie, sender: SyncSender<Request>, capture: Capture) -> Self {
        Self {
            kind,
            sender,
            capture,
        }
    }

    // A synchronous call and its queued writes are one result. In
    // particular, applying a write may call the game again. There is
    // no shared reply slot that the nested call could overwrite.
    pub(crate) fn call(&self, name: &str, args: &[Value]) -> Option<(Value, Vec<Reply>)> {
        let Some(action) = parse(self.kind, name, args) else {
            #[cfg(windows)]
            if !matches!(
                name,
                "__handleEvent" | "chat_enter_start" | "chat_enter_cancel"
            ) {
                crate::trace::UNHANDLED.record();
            }
            return Some((Value::Undefined, Vec::new()));
        };
        match action {
            Action::Notify(ref note)
                if self.kind == Movie::MainMenu
                    && (note.name.to_bytes().starts_with(b"srp_") || note.name == c"uro_fov") =>
            {
                self.request(action, Duration::from_secs(5))
            }
            Action::Notify(action) => {
                self.sender
                    .try_send(Request(Message::Notify(action)))
                    .ok()?;
                self.capture.notify();
                Some((Value::Undefined, Vec::new()))
            }
            Action::Invoke(_) => self.request(action, Duration::from_secs(5)),
        }
    }

    fn request(&self, action: Action, wait: Duration) -> Option<(Value, Vec<Reply>)> {
        let (send, receive) = mpsc::sync_channel(1);
        let slot = Arc::new(Mutex::new(State::Pending(action, send)));
        let pending = Arc::downgrade(&slot);
        self.sender
            .try_send(Request(Message::Invoke(slot, self.capture.clone())))
            .ok()?;
        self.capture.notify();
        match receive.recv_timeout(wait) {
            Ok(answer) => Some(answer),
            Err(_) => {
                if let Some(slot) = pending.upgrade() {
                    let mut state = slot.lock().ok()?;
                    if matches!(*state, State::Pending(..)) {
                        *state = State::Cancelled;
                        #[cfg(windows)]
                        crate::trace::EXPIRED.record();
                        return Some((Value::Undefined, Vec::new()));
                    }
                }
                // Claimed operations hold the channel's only sender
                // until they return or unwind.
                receive.recv().ok()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Value::{Number, String};

    #[test]
    fn tab_menu_dispatches_in_order_and_checks_each_choice() {
        let (tx, rx) = mpsc::sync_channel(5);
        let game = Game::new(Movie::Hud, tx, Capture::default());
        let text = |s: &str| String(s.to_owned());
        for invalid in ["", "+1", "20", "001", "0.", "x"] {
            assert!(parse(Movie::Hud, "srp_player_menu", &[text(invalid)]).is_none());
        }
        assert!(parse(Movie::Hud, "srp_voice_mute", &[text("1"), text("2")]).is_none());
        assert!(parse(Movie::Hud, "srp_chat_mute", &[text("1"), Number(1.)]).is_none());
        let calls = [
            ("srp_voice_menu", vec![text("19")]),
            ("srp_player_menu", vec![text("19")]),
            ("srp_voice_mute", vec![text("19"), text("1")]),
            ("srp_chat_mute", vec![text("19"), text("2")]),
            ("srp_add_friend", vec![text("19")]),
        ];
        for (name, args) in &calls {
            let (value, replies) = game.call(name, args).unwrap();
            assert_eq!(value, Value::Undefined);
            assert!(replies.is_empty());
        }
        for (name, args) in calls {
            rx.try_recv().unwrap().dispatch(|call| {
                let Action::Notify(note) = call else { panic!() };
                assert_eq!(note.name.to_bytes(), name.as_bytes());
                assert_eq!(note.args.len(), args.len());
                assert_eq!(note.args[0], Parameter::Text(c"19".to_owned()));
                Value::Undefined
            });
        }
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn hovering_kits_asks_the_game_for_a_preview_using_one_ascii_digit() {
        let (tx, rx) = mpsc::sync_channel(3);
        let game = Game::new(Movie::Hud, tx, Capture::default());
        for index in ["", "+1", "3", "10", "0.", "x", "2\0"] {
            assert_eq!(parse(Movie::Hud, "srp_kit_preview", &[index.into()]), None);
        }
        assert_eq!(parse(Movie::Hud, "srp_kit_preview", &[Number(2.)]), None);
        assert_eq!(
            parse(Movie::Hud, "srp_kit_preview", &["2".into(), "1".into()]),
            None
        );
        for index in ["0", "2", "1"] {
            game.call("srp_kit_preview", &[index.into()]).unwrap();
        }
        for index in [c"0", c"2", c"1"] {
            rx.try_recv()
                .expect("a preview request for each hover")
                .dispatch(|action| {
                    assert_eq!(
                        action,
                        Action::Notify(Notification {
                            name: c"srp_kit_preview",
                            args: vec![Parameter::Text(index.to_owned())],
                        })
                    );
                    Value::Undefined
                });
        }
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn hud_protocol_is_closed_and_checks_native_argument_domains() {
        for invalid in [3., -1., 0.1, f64::INFINITY, f64::NAN] {
            assert_eq!(
                parse(Movie::Hud, "profile_changed", &[Number(invalid)]),
                None
            );
        }
        assert_eq!(
            parse(Movie::Hud, "profile_changed", &[Number(2.)]),
            Some(Action::Notify(Notification {
                name: c"profile_changed",
                args: vec![Parameter::Uint(2)]
            }))
        );
        for bad in [0., 2., 11., 1.1, f64::NAN] {
            assert_eq!(
                parse(Movie::Hud, "skhidChat", &[String("x".into()), Number(bad)]),
                None
            );
        }
        assert_eq!(
            parse(
                Movie::Hud,
                "skhidChat",
                &[String("a\0b".into()), Number(6.)]
            ),
            None
        );
        assert_eq!(
            parse(
                Movie::LoginMenu,
                "skhidChat",
                &[String("x".into()), Number(5.)]
            ),
            None
        );
        assert_eq!(parse(Movie::Hud, "buy_shop_item", &[Number(1.)]), None);
    }

    #[test]
    fn only_a_private_line_carries_a_recipient_tab() {
        for id in [0., 5., 8.5, -1., f64::NAN] {
            assert_eq!(Channel::parse(4., &[Number(id)]), None);
        }
        assert_eq!(Channel::parse(4., &[]), None);
        assert_eq!(Channel::parse(4., &[Number(7.), Number(8.)]), None);
        assert_eq!(
            Channel::parse(4., &[Number(7.)]),
            Some(Channel::Private(TabId(7)))
        );
        for n in [1, 3, 5, 6, 7, 8, 9, 10] {
            assert_eq!(Channel::parse(f64::from(n), &[]).unwrap().code(), n);
            assert_eq!(Channel::parse(f64::from(n), &[Number(7.)]), None);
        }
    }

    #[test]
    fn functions_wait_for_exactly_one_answer_and_expired_calls_have_no_effect() {
        let (tx, rx) = mpsc::sync_channel(4);
        let game = Game::new(Movie::Hud, tx, Capture::default());
        let line = || Function::Chat {
            text: c"тест".to_owned(),
            channel: Channel::TeamOne,
        };
        let (value, replies) = game
            .request(Action::Invoke(line()), Duration::ZERO)
            .unwrap();
        assert_eq!(value, Value::Undefined);
        assert!(replies.is_empty());
        rx.recv().unwrap().dispatch(|_| panic!("cancelled"));
        std::thread::scope(|s| {
            let worker = s.spawn(|| game.call("skhidChat", &[String("тест".into()), Number(6.)]));
            rx.recv().unwrap().dispatch(|action| {
                assert_eq!(action, Action::Invoke(line()));
                Value::Bool(true)
            });
            let (value, replies) = worker.join().unwrap().unwrap();
            assert_eq!(value, Value::Bool(true));
            assert!(replies.is_empty());
        });
        assert!(rx.try_recv().is_err());
    }
}
