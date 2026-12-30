//! The rooms' window without its picture: one state, changed by the
//! server's answers, the lobby around it, its clock and what the player
//! does, and what it asks for then.
use super::super::ids::Grade;
use super::action::{Action as Call, Ask};
use super::barred::Loadouts;
use super::event::{Action, Event, Lobby, Scroll, Squad};
use super::form::{Digits, Form, LastRoom, Settings};
use super::list::{self, Listing, Step};
use super::members::Members;
use super::message::Answer;
use super::own::{Queue, Room, Standing};
use super::pool::{Loaded, Loading, Page as PoolPage, Pool};
use super::refusal::{Refusal, Told, Word};
use super::terms::{Cap, Phase};
use std::time::Duration;
use ui_model::rooms::{
    self as request, Command, Creation, Key, Need, Page, Poll, Report, Requests,
};

mod player;
pub(crate) mod shown;

/// The pages anyone may look at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Browse {
    List,
    Create,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum View {
    OwnRoom,
    Browse(Browse),
}

#[derive(Clone, Debug)]
struct Own {
    room: Box<Room>,
    /// When the room's times were told.
    since: Duration,
    /// Its vote's alert has sounded.
    alerted: bool,
}

impl Own {
    fn passed(&self, now: Duration) -> u32 {
        now.saturating_sub(self.since).as_secs() as u32
    }
}

/// Where the player is, and the page of the window with it. A member's
/// window always opens on its room, any other as it was left.
#[derive(Clone, Debug)]
enum Whereabouts {
    Outside {
        queue: Option<Queue>,
        page: Browse,
        shown: bool,
    },
    /// Its view while it is shown.
    Member(Own, Option<View>),
}

/// What the next room begins with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Start {
    /// The server is asked for it.
    Unknown,
    /// Asked for anew: the player signed in, or its equipment changed.
    Stale(Settings),
    Fresh(Settings),
}

impl Start {
    fn settings(self) -> Option<Settings> {
        match self {
            Self::Unknown => None,
            Self::Stale(settings) | Self::Fresh(settings) => Some(settings),
        }
    }

    fn asked_anew(self) -> Self {
        self.settings().map_or(Self::Unknown, Self::Stale)
    }

    fn made(self, settings: Settings) -> Self {
        match self {
            Self::Unknown | Self::Stale(_) => Self::Stale(settings),
            Self::Fresh(_) => Self::Fresh(settings),
        }
    }
}

#[derive(Clone, Debug)]
enum Maps {
    Loading {
        pages: Loading,
        /// All there is to fill in before the maps are known.
        pin: Digits,
    },
    Ready {
        pool: Box<Pool>,
        start: Start,
        /// The create window's settings. Filled each time it opens.
        draft: Settings,
    },
}

pub(crate) struct Rooms {
    requests: Requests<Settings>,
    /// When its next second is due. None before the lobby takes calls.
    second: Option<Duration>,
    maps: Maps,
    place: Whereabouts,
    list: Listing,
    chosen: Option<Key>,
    /// Typed for the chosen room.
    pin: Digits,
    /// A friend's room whose PIN's field takes the keys when it is drawn.
    pin_asked: Option<(Key, Duration)>,
    /// Those of the room asked for last.
    members: Option<Members>,
    word: Word,
    chat: Option<Key>,
    account: Option<String>,
    grade: Grade,
    game_plays: bool,
    loadouts: Loadouts,
    squad: Squad,
}

const SECOND: Duration = Duration::from_secs(1);

/// What a join needs to know of a room.
struct Target {
    key: Key,
    cap: Cap,
    has_pin: bool,
    is_full: bool,
}

impl From<&list::Room> for Target {
    fn from(room: &list::Room) -> Self {
        Self {
            key: room.key,
            cap: room.cap,
            has_pin: room.kind.has_pin(),
            is_full: room.is_full(),
        }
    }
}

impl Rooms {
    pub fn new() -> Self {
        Self {
            requests: Requests::default(),
            second: None,
            maps: Maps::Loading {
                pages: Loading::default(),
                pin: Digits::default(),
            },
            place: Whereabouts::Outside {
                queue: None,
                page: Browse::List,
                shown: false,
            },
            list: Listing::default(),
            chosen: None,
            pin: Digits::default(),
            pin_asked: None,
            members: None,
            word: Word::None,
            chat: None,
            account: None,
            grade: Grade::new(0),
            game_plays: true,
            loadouts: Loadouts::Unknown,
            squad: Squad::NoneOrLeader,
        }
    }

    /// The new state, and what is asked for then, in order.
    pub fn apply(&mut self, event: Event, now: Duration) -> Vec<Action> {
        let mut out = Vec::new();
        match event {
            Event::Answer(answer) => self.answered(answer, now, &mut out),
            Event::Lobby(told) => self.told(told, now, &mut out),
            Event::Input(input) => self.used(input, now, &mut out),
            Event::Clock => self.clock(now, &mut out),
        }
        out
    }

    // Its requests.

    fn ask(&self, ask: Ask, now: Duration, out: &mut Vec<Action>) {
        self.requests.schedule.sent(ask.start(), now);
        out.push(Action::Call(Call::Ask(ask)));
    }

    /// The members are asked for at their own pace: the state's polls do
    /// not wait for them.
    fn ask_members(&self, force: bool, now: Duration, out: &mut Vec<Action>) {
        let key = match self.page() {
            Page::Room => self.room().map(|room| room.key),
            _ => self.chosen().map(|room| room.key),
        };
        if let Some(key) = key
            && self.requests.schedule.request_members(key, now, force)
        {
            out.push(Action::Call(Call::Ask(Ask::members(key))));
        }
    }

    /// One step of the request that is on its way.
    fn dispatch(&mut self, event: request::Event<Settings>, now: Duration, out: &mut Vec<Action>) {
        self.step(event, now, out);
    }

    /// And what came of it, for a room that may be made by it.
    fn step(
        &mut self,
        event: request::Event<Settings>,
        now: Duration,
        out: &mut Vec<Action>,
    ) -> request::Action<Settings> {
        let action = self.requests.dispatch(event, now);
        match action {
            request::Action::Send(address) => {
                self.word = Word::None;
                let plays = matches!(
                    event,
                    request::Event::Play(_) | request::Event::Command(Command::Play)
                );
                if plays && !self.is_shown() {
                    self.open(now, out);
                }
                self.ask(Ask::one(address), now, out);
            }
            request::Action::Close => self.hide(now, out),
            // Their two events are answered where they are made.
            request::Action::Create | request::Action::Created(_) => {}
            // The state says the rest: what is offered, and what waits.
            request::Action::Show(_) | request::Action::Refresh | request::Action::Ignore => {}
        }
        action
    }

    /// A join that is not on its way yet is given up.
    fn cancel(&mut self, now: Duration, out: &mut Vec<Action>) {
        self.requests.schedule.clear_click();
        self.dispatch(request::Event::Cancel, now, out);
    }

    fn clock(&mut self, now: Duration, out: &mut Vec<Action>) {
        // A pause of many seconds is one: missed polls are not made up for.
        if let Some(due) = self.second
            && now >= due
        {
            let late = (now - due).as_secs() + 1;
            self.second = Some(due + SECOND * u32::try_from(late).unwrap_or(u32::MAX));
            self.on_second(now, out);
        }
        if let Whereabouts::Member(own, _) = &mut self.place
            && let Phase::Vote { left } = own.room.phase
            && !own.alerted
            && left.saturating_sub(own.passed(now)) <= 10
        {
            own.alerted = true;
            out.push(Action::Alert);
        }
    }

    /// Also when the window opens.
    fn on_second(&mut self, now: Duration, out: &mut Vec<Action>) {
        self.dispatch(request::Event::Tick, now, out);
        // A PIN counts for the request right after it: nothing goes between.
        let polls = !self.requests.waiting_for_pin();
        if polls && !self.poll(now, out) && matches!(self.page(), Page::List | Page::Room) {
            self.ask_members(false, now, out);
        }
        out.push(Action::Second);
    }

    /// Whether what the create window begins with was asked for: that goes
    /// alone.
    fn poll(&self, now: Duration, out: &mut Vec<Action>) -> bool {
        let need = match &self.maps {
            Maps::Loading { .. } => Need::Pool,
            Maps::Ready {
                start: Start::Fresh(_),
                ..
            } => Need::Ready,
            Maps::Ready { .. } => Need::Form,
        };
        let poll = self
            .requests
            .schedule
            .next(now, self.page(), self.is_marked(), need);
        let (ask, alone) = match poll {
            None => return false,
            Some(Poll::Pool) => (Ask::pool(0), true),
            Some(Poll::Form) => (Ask::LAST_ROOM, true),
            Some(Poll::List) => (Ask::LIST, false),
            Some(Poll::State) => (Ask::STATE, false),
        };
        self.ask(ask, now, out);
        alone
    }

    fn own(&self) -> Option<&Own> {
        match &self.place {
            Whereabouts::Member(own, _) => Some(own),
            Whereabouts::Outside { .. } => None,
        }
    }

    // The window.

    fn open(&mut self, now: Duration, out: &mut Vec<Action>) {
        match &mut self.place {
            Whereabouts::Outside { shown, .. } => *shown = true,
            Whereabouts::Member(_, view) => *view = Some(View::OwnRoom),
        }
        out.push(Action::Opened);
        self.requests.schedule.reveal();
        self.on_second(now, out);
    }

    fn hide(&mut self, now: Duration, out: &mut Vec<Action>) {
        self.cancel(now, out);
        match &mut self.place {
            Whereabouts::Outside { shown, .. } => *shown = false,
            Whereabouts::Member(_, view) => *view = None,
        }
        out.push(Action::Closed);
    }

    /// To a page anyone may look at, opened if it is not.
    fn browse(&mut self, to: Browse, now: Duration, out: &mut Vec<Action>) {
        if !self.is_shown() {
            self.open(now, out);
        }
        match &mut self.place {
            Whereabouts::Outside { page, .. } => *page = to,
            Whereabouts::Member(_, view) => *view = Some(View::Browse(to)),
        }
        self.word = Word::None;
        out.push(Action::Scroll(Scroll::Top));
    }

    // The server's answers.

    fn answered(&mut self, answer: Answer, now: Duration, out: &mut Vec<Action>) {
        match answer {
            Answer::Standing(standing) => self.stands(standing, now, out),
            Answer::List(list) => self.listed(list, now, out),
            Answer::Pool(page) => self.pool_page(page, now, out),
            Answer::LastRoom(last) => self.last_room(&last),
            Answer::Members(members) => {
                if self.requests.schedule.member_key() == Some(members.key) {
                    self.members = Some(members);
                }
            }
            Answer::Friends(friends) => out.push(Action::Friends(friends)),
            Answer::Offer(offer) => self.dispatch(request::Event::Offer(offer), now, out),
            Answer::PinTaken(receipt) => {
                self.dispatch(request::Event::Acknowledged(receipt), now, out);
            }
        }
    }

    fn stands(&mut self, standing: Standing, now: Duration, out: &mut Vec<Action>) {
        self.requests.schedule.received_state();
        match standing {
            Standing::Outside { queue, refused } => self.is_outside(queue, refused, now, out),
            Standing::Member { room, refused } => self.is_member(room, refused, now, out),
        }
        let key = self.room().map(|room| room.key);
        if key != self.chat {
            self.close_chat(out);
            self.open_chat(now, out);
        }
    }

    fn is_outside(
        &mut self,
        queue: Option<Queue>,
        refused: Option<Refusal>,
        now: Duration,
        out: &mut Vec<Action>,
    ) {
        let left_room = self.room().is_some();
        let report = match refused {
            Some(Refusal::KitCannotPlay) => Report::KitRefused,
            Some(_) => Report::Refused,
            None if left_room || queue != self.queue() => Report::MembershipChanged,
            None => Report::Unchanged,
        };
        let shown = self.is_shown();
        self.place = match self.place {
            Whereabouts::Outside { page, .. } => Whereabouts::Outside { queue, page, shown },
            // A room that is gone leaves the list.
            Whereabouts::Member(..) => Whereabouts::Outside {
                queue,
                page: Browse::List,
                shown,
            },
        };
        let told = if left_room {
            Told::OfAnother
        } else {
            Told::OfTheSame
        };
        self.word = self.word.after(refused, told, now);
        self.dispatch(request::Event::State(report), now, out);
    }

    fn is_member(
        &mut self,
        room: Box<Room>,
        refused: Option<Refusal>,
        now: Duration,
        out: &mut Vec<Action>,
    ) {
        let shown = self.is_shown();
        let before = match &self.place {
            Whereabouts::Member(own, view) if own.room.key == room.key => Some((own, *view)),
            _ => None,
        };
        let report = match (before, refused) {
            (None, _) if room.me().owner => Report::NewOwner,
            (None, _) => Report::MembershipChanged,
            (Some(_), Some(_)) => Report::Refused,
            (Some(_), None) => Report::Unchanged,
        };
        // The next vote is alerted of again.
        let alerted = before
            .is_some_and(|(own, _)| own.alerted && matches!(own.room.phase, Phase::Vote { .. }));
        // A room new to the player shows itself.
        let (told, view) = match before {
            Some((_, view)) => (Told::OfTheSame, view),
            None => (Told::OfAnother, shown.then_some(View::OwnRoom)),
        };
        let own = Own {
            room,
            since: now,
            alerted,
        };
        self.place = Whereabouts::Member(own, view);
        self.word = self.word.after(refused, told, now);
        let action = self.step(request::Event::State(report), now, out);
        // The room asked for is made. The server keeps its settings for the
        // next one, and so does the window.
        if let request::Action::Created(creation) = action
            && let Maps::Ready { start, .. } = &mut self.maps
        {
            *start = start.made(creation.form());
        }
        if told == Told::OfAnother && !shown {
            self.open(now, out);
        }
        if let request::Action::Created(Creation::Start(_)) = action {
            self.dispatch(request::Event::Command(Command::Start), now, out);
        }
    }

    fn close_chat(&mut self, out: &mut Vec<Action>) {
        if self.chat.take().is_some() {
            out.push(Action::ChatClosed);
        }
    }

    fn open_chat(&mut self, now: Duration, out: &mut Vec<Action>) {
        self.chat = self.room().map(|room| room.key);
        if let Some(room) = self.chat {
            out.push(Action::ChatOpened(room));
            self.ask(Ask::CHAT, now, out);
        }
    }

    fn listed(&mut self, list: Listing, now: Duration, out: &mut Vec<Action>) {
        self.list = list;
        if self.chosen.is_none() {
            self.chosen = self.list.step(None, Step::Down);
        }
        self.type_pin(now, out);
    }

    /// The PIN's field of a friend's room gets the keys once it is there.
    fn type_pin(&mut self, now: Duration, out: &mut Vec<Action>) {
        const WAITS: Duration = Duration::from_secs(3);
        let Some((key, since)) = self.pin_asked else {
            return;
        };
        if now.saturating_sub(since) > WAITS {
            self.pin_asked = None;
        } else if self.page() == Page::List
            && self
                .chosen()
                .is_some_and(|room| room.key == key && room.kind.has_pin())
        {
            self.pin_asked = None;
            out.push(Action::TypePin);
        }
    }

    fn pool_page(&mut self, page: PoolPage, now: Duration, out: &mut Vec<Action>) {
        let Maps::Loading { pages, pin } = &mut self.maps else {
            return;
        };
        let pin = *pin;
        match pages.take(page) {
            Loaded::Part => {}
            Loaded::Ask(rest) => {
                for page in rest {
                    self.ask(Ask::pool(page), now, out);
                }
            }
            Loaded::Whole(pool) => {
                let mut draft = Form::defaults(&pool).settings;
                draft.pin = pin;
                self.maps = Maps::Ready {
                    pool: Box::new(pool),
                    start: Start::Unknown,
                    draft,
                };
                // It names the maps by their place in the pool.
                self.ask(Ask::LAST_ROOM, now, out);
            }
        }
    }

    /// For the next new room: one being filled in stays as it is.
    fn last_room(&mut self, last: &LastRoom) {
        if let Maps::Ready { pool, start, .. } = &mut self.maps {
            *start = Start::Fresh(Form::of_last_room(pool, last).settings);
        }
    }

    // The lobby around it.

    fn told(&mut self, told: Lobby, now: Duration, out: &mut Vec<Action>) {
        match told {
            Lobby::Account(name) => self.signed_in(name, now, out),
            Lobby::Grade(grade) => {
                if self.grade != grade {
                    self.grade = grade;
                    self.want_last_room(now, out);
                }
            }
            Lobby::Play(on) => {
                self.game_plays = on;
                if self.second.is_none() {
                    self.second = Some(now + SECOND);
                    // It tells the server that this lobby has rooms, and
                    // finds one a game before this one was in.
                    self.ask(Ask::STATE, now, out);
                }
            }
            Lobby::Loadouts(loadouts) => self.loadouts = loadouts,
            Lobby::Squad(squad) => self.squad = squad,
            Lobby::MatchOver => {
                // What was said in the room meanwhile reached the match, not
                // the lobby: its tab comes anew, with its last lines.
                self.close_chat(out);
                if self.room().is_some() && !self.is_shown() {
                    self.open(now, out);
                }
                self.open_chat(now, out);
            }
        }
    }

    fn signed_in(&mut self, name: String, now: Duration, out: &mut Vec<Action>) {
        if self.account.as_ref().is_some_and(|known| *known != name) {
            self.requests.reset();
            if let Maps::Ready { start, .. } = &mut self.maps {
                *start = Start::Unknown;
            }
            self.pin = Digits::default();
            if self.is_shown() {
                self.hide(now, out);
            }
        }
        self.account = Some(name);
        // What was asked before the sign-in reached no one.
        if let Maps::Loading {
            pages: Loading::Asked,
            ..
        } = &self.maps
        {
            self.ask(Ask::pool(0), now, out);
        }
        self.want_last_room(now, out);
    }

    /// The server fits the last room to its maps and the equipment.
    fn want_last_room(&mut self, now: Duration, out: &mut Vec<Action>) {
        if let Maps::Ready { start, .. } = &mut self.maps {
            *start = start.asked_anew();
            if !self.requests.waiting_for_pin() {
                self.ask(Ask::LAST_ROOM, now, out);
            }
        }
    }
}
