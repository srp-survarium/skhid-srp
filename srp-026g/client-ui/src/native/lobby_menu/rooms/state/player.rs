//! What the player does to the window.
use super::super::super::player_info;
use super::super::action::{Action as Call, Ask};
use super::super::event::{
    Action, CreateInput, Input, ListInput, Make, OfferInput, RoomInput, Scroll, Tab, Who,
};
use super::super::form::{Change, Digits, Form, Settings};
use super::super::list::FriendRoom;
use super::super::refusal::Word;
use super::super::terms::Cap;
use super::{Browse, Maps, Rooms, Target, View, Whereabouts};
use std::time::Duration;
use ui_model::rooms::{self as request, Command, Creation, Join, Key, Origin, Seat};

impl Rooms {
    pub(super) fn used(&mut self, input: Input, now: Duration, out: &mut Vec<Action>) {
        match input {
            Input::Open => {
                if !self.is_shown() {
                    self.open(now, out);
                }
            }
            Input::Hide => {
                if self.is_shown() {
                    self.hide(now, out);
                }
            }
            Input::Escape if self.offer().is_some() => self.offered(OfferInput::Exit, now, out),
            Input::Escape => self.used(Input::Hide, now, out),
            Input::Play => self.play_pressed(now, out),
            Input::NewWithBots => {
                if !self.is_shown() {
                    self.open(now, out);
                }
                let with_bots = |last: &Settings| last.bots.is_some();
                self.new_room_from(with_bots, now, out);
            }
            Input::AskFriends => out.push(Action::Call(Call::Ask(Ask::FRIENDS))),
            Input::JoinFriend(room) => self.join_friend(room, now, out),
            Input::Offer(input) => self.offered(input, now, out),
            // The page under the offer takes nothing.
            Input::Tab(_) | Input::List(_) | Input::Room(_) | Input::Create(_)
                if self.offer().is_some() => {}
            Input::Tab(tab) => self.tab_pressed(tab, now, out),
            Input::List(input) => self.list_used(input, now, out),
            Input::Room(input) => self.room_used(input, now, out),
            Input::Create(input) => self.create_used(input, now, out),
        }
    }

    fn play_pressed(&mut self, now: Duration, out: &mut Vec<Action>) {
        let event = match self.leave() {
            Some((_, leave)) => request::Event::Command(leave),
            // Its seat in the match is free: Play takes it back.
            None if self.room().is_some() => request::Event::Command(Command::Play),
            None if self.is_shown() => request::Event::Play(Origin::Browsing),
            None => request::Event::Play(Origin::OpenedByPlay),
        };
        self.dispatch(event, now, out);
    }

    fn offered(&mut self, input: OfferInput, now: Duration, out: &mut Vec<Action>) {
        let event = match input {
            OfferInput::AsIs => request::Event::AsIs,
            OfferInput::Switch => request::Event::Switch,
            OfferInput::Exit => request::Event::Cancel,
        };
        self.dispatch(event, now, out);
    }

    fn tab_pressed(&mut self, tab: Tab, now: Duration, out: &mut Vec<Action>) {
        let Whereabouts::Member(_, Some(view)) = &mut self.place else {
            return;
        };
        let to = match tab {
            Tab::MyRoom => View::OwnRoom,
            Tab::AllRooms => View::Browse(Browse::List),
        };
        if *view == to {
            return;
        }
        *view = to;
        self.word = Word::None;
        out.extend([Action::Click, Action::Scroll(Scroll::Top)]);
        if tab == Tab::AllRooms {
            self.ask(Ask::LIST, now, out);
        }
        self.ask_members(true, now, out);
    }

    fn list_used(&mut self, input: ListInput, now: Duration, out: &mut Vec<Action>) {
        match input {
            ListInput::Row(key) => {
                out.push(Action::Click);
                self.choose(key, now, out);
                if self.requests.schedule.double_click(key, now) {
                    self.join_chosen(now, out);
                } else {
                    self.ask_members(false, now, out);
                }
            }
            ListInput::Step(step) => {
                if let Some(key) = self.list.step(self.chosen, step) {
                    self.choose(key, now, out);
                    out.extend([Action::Scroll(Scroll::To(key)), Action::Click]);
                    self.ask_members(false, now, out);
                }
            }
            ListInput::Join => self.join_chosen(now, out),
            ListInput::New => self.new_room_from(|_| true, now, out),
            ListInput::Pin(digits) => self.pin = digits,
            ListInput::Member(place) => {
                let member = self.members().and_then(|members| members.at(place));
                out.extend(member.map(|listed| {
                    Action::Menu(Who {
                        name: listed.member.name.clone(),
                        kits: player_info::action::Action::Member(listed.account),
                    })
                }));
            }
        }
    }

    /// Another room: the join on its way and the PIN typed were for the one
    /// before.
    fn choose(&mut self, key: Key, now: Duration, out: &mut Vec<Action>) {
        if self.chosen != Some(key) {
            self.cancel(now, out);
            self.pin = Digits::default();
            self.chosen = Some(key);
        }
    }

    fn join_chosen(&mut self, now: Duration, out: &mut Vec<Action>) {
        if let Some(target) = self.chosen().map(Target::from) {
            self.join_room(target, now, out);
        }
    }

    fn join_room(&mut self, target: Target, now: Duration, out: &mut Vec<Action>) {
        if self.queues_for(target.key) {
            let leave = request::Event::Command(Command::LeaveQueue);
            return self.dispatch(leave, now, out);
        }
        if !self.is_way_to(&target) || !self.may_enter(target.cap) {
            return;
        }
        let pin = if target.has_pin {
            let Some(pin) = self.pin.pin() else {
                self.word = Word::PinNotFourDigits;
                return;
            };
            Some(pin)
        } else {
            None
        };
        let join = Join {
            key: target.key,
            seat: if target.is_full {
                Seat::Queue
            } else {
                Seat::Join
            },
            pin,
        };
        self.dispatch(request::Event::Join(join), now, out);
    }

    fn join_friend(&mut self, room: FriendRoom, now: Duration, out: &mut Vec<Action>) {
        self.browse(Browse::List, now, out);
        self.choose(room.key, now, out);
        if room.has_pin {
            // Typed first, then joined.
            self.pin = Digits::default();
            self.pin_asked = Some((room.key, now));
            self.ask(Ask::LIST, now, out);
            self.type_pin(now, out);
            return;
        }
        let target = Target {
            key: room.key,
            // It is not told: the server says if it keeps the player out.
            cap: Cap::Any,
            has_pin: false,
            is_full: room.is_full(),
        };
        self.join_room(target, now, out);
    }

    /// The create window, with the settings of the last room if they are
    /// `wanted`, else the defaults.
    fn new_room_from(
        &mut self,
        wanted: impl Fn(&Settings) -> bool,
        now: Duration,
        out: &mut Vec<Action>,
    ) {
        if !self.may_make() {
            return;
        }
        self.cancel(now, out);
        self.browse(Browse::Create, now, out);
        match &mut self.maps {
            Maps::Loading { pin, .. } => *pin = Digits::default(),
            Maps::Ready { pool, start, draft } => {
                let last = start.settings().filter(wanted);
                *draft = last.unwrap_or_else(|| Form::defaults(pool).settings);
            }
        }
    }

    fn create_used(&mut self, input: CreateInput, now: Duration, out: &mut Vec<Action>) {
        match (input, &mut self.maps) {
            // A room asked for is made all the same.
            (CreateInput::Back, _) => self.browse(Browse::List, now, out),
            (CreateInput::Change(Change::Pin(digits)), Maps::Loading { pin, .. }) => *pin = digits,
            (_, Maps::Loading { .. }) => {}
            (CreateInput::Change(change), Maps::Ready { pool, draft, .. }) => {
                let mut form = Form {
                    pool,
                    settings: *draft,
                };
                form.change(change);
                *draft = form.settings;
                // The buttons and the PIN's field are heard as themselves.
                let silent = matches!(
                    change,
                    Change::Pin(_)
                        | Change::AllModes
                        | Change::NoModes
                        | Change::AllMaps
                        | Change::NoMaps
                );
                out.extend((!silent).then_some(Action::Click));
            }
            (CreateInput::Make(make), Maps::Ready { pool, draft, .. }) => {
                let form = Form {
                    pool,
                    settings: *draft,
                };
                let Ok(room) = form.create() else {
                    return;
                };
                let creation = match make {
                    Make::Open => Creation::Open(form.made()),
                    Make::PlayNow => Creation::Start(form.made()),
                };
                let event = request::Event::Create(creation);
                if self.requests.dispatch(event, now) == request::Action::Create {
                    self.word = Word::None;
                    out.push(Action::Call(Call::Create(room)));
                }
            }
        }
    }

    fn room_used(&mut self, input: RoomInput, now: Duration, out: &mut Vec<Action>) {
        let Some(room) = self.room() else {
            return;
        };
        let serial = room.serial;
        let command = match input {
            RoomInput::Leave => Command::Leave,
            RoomInput::JoinMatch => Command::JoinMatch,
            RoomInput::Start if room.may_start() => Command::Start,
            RoomInput::Start => return,
            RoomInput::Switch => match &room.switch {
                Some(switch) => Command::Switch(switch.key),
                None => return,
            },
            RoomInput::Vote(card) => return self.press(Ask::vote(card), now, out),
            RoomInput::Kick(place) => return self.press(Ask::kick(serial.of(place)), now, out),
            RoomInput::Move(place) => {
                return self.press(Ask::change_team(serial.of(place)), now, out);
            }
            RoomInput::Member(place) => {
                let seen = self.members.as_ref().filter(|seen| seen.key == room.key);
                let seen = seen.and_then(|seen| seen.at(place));
                let whole = seen.map(|listed| &*listed.member.name);
                out.extend(room.whole_name(place, whole).map(|name| {
                    Action::Menu(Who {
                        name,
                        kits: player_info::action::Action::RoomMate(serial.of(place)),
                    })
                }));
                return;
            }
        };
        self.dispatch(request::Event::Command(command), now, out);
    }

    /// Done at once, and answered with the state like any other.
    fn press(&mut self, ask: Ask, now: Duration, out: &mut Vec<Action>) {
        out.push(Action::Click);
        self.ask(ask, now, out);
    }
}
