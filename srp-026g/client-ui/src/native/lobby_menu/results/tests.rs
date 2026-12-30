//! Whole sessions, in the order the server and the game bring them.
use super::super::action::Action as Lobby;
use super::super::catalogue::Catalogue;
use super::super::catalogue::entry::tests::{more, rifle, row as entry};
use super::super::ids::tests::{dict, item};
use super::super::ids::{Faction, MatchId, Rarity, Silver};
use super::super::inventory::message::Message as Inventory;
use super::super::item::Prize;
use super::super::message::Message;
use super::super::notifications::event::{Action as Told, Event as Notify, Input as Press};
use super::super::notifications::notice::Notice;
use super::super::notifications::state::Notifications;
use super::super::player_info::action::Action as Kits;
use super::super::player_menu::Who;
use super::super::rooms::event::Who as Listed;
use super::super::rooms::state::Rooms;
use super::super::wire::tests::{object, with};
use super::action::{Action as Call, CardUse};
use super::card::{Cards, Slot};
use super::event::{Action, CardCall, CardFor, Event, Input};
use super::listing::PlayerId;
use super::message::Spent;
use super::message::tests::{player, report};
use super::state::{Results, Shown, View};
use crate::Value;
use chrono::NaiveTime;
use std::time::Duration;

const FIRST: MatchId = MatchId(4242);
const SECOND: MatchId = MatchId(4243);
/// The drop card's kind in the live dictionary, and the account's stack.
const CARD: u16 = 153;
const STACK: u32 = 13;

struct Session {
    results: Results,
    rooms: Rooms,
    catalogue: Catalogue,
}

fn at() -> NaiveTime {
    NaiveTime::from_hms_opt(18, 42, 0).unwrap()
}

fn list(rows: &[Value]) -> Value {
    Value::List(rows.to_vec())
}

fn using(id: MatchId) -> Action {
    let card = item(STACK);
    Action::UseCard(CardUse { id, card })
}

/// Three players of a team battle, the player's own row with its colour.
fn report_of(id: MatchId) -> Value {
    let own = player(3, "[VG] Me", 1, [5, 1, 200, 10]);
    let players = [
        player(1, "[VG] Mate", 1, [1, 0, 100, 5]),
        with(&own, "color", Some(0xF1_E545u32.into())),
        player(2, "Rival", 2, [7, 3, 310, 42]),
    ];
    let row = with(&report(), "match_id", Some(id.0.into()));
    with(&row, "players", Some(list(&players)))
}

impl Session {
    fn new() -> Self {
        let mut catalogue = Catalogue::default();
        let voucher = more(
            entry(CARD.into(), 27, [2, 1]),
            [("is_stack", true.into()), ("voucher_type", 1u32.into())],
        );
        let path = "_itemDescriptor.setItemsDictionary";
        match Message::parse(path, &[list(&[rifle(), voucher])]) {
            Ok(Message::Catalogue(items)) => catalogue.told(items),
            other => panic!("{other:?}"),
        };
        Self {
            results: Results::new(),
            rooms: Rooms::new(),
            catalogue,
        }
    }

    /// As the game calls the lobby, by its router.
    fn call(&mut self, name: &str, args: &[Value]) -> Vec<Action> {
        match Message::parse(name, args) {
            Ok(Message::Results(message)) => {
                self.results.apply(Event::told(message, &self.rooms, at()))
            }
            other => panic!("{other:?}"),
        }
    }

    fn apply(&mut self, event: Event) -> Vec<Action> {
        self.results.apply(event)
    }

    fn input(&mut self, input: Input) -> Vec<Action> {
        self.apply(Event::Input(input))
    }

    /// The inventory with so many cards, and the costs that come with it.
    fn inventory(&mut self, cards: u32, cost: i32) -> Vec<Action> {
        let owned = |id: u32, dict: u32, amount: u32| {
            object([
                ("id", id.into()),
                ("dictId", dict.into()),
                ("faction_id", 0.into()),
                ("condition_or_stack", amount.into()),
                ("modifiers", list(&[])),
                ("rarity_level", 0u32.into()),
                ("is_attached_to", 0u32.into()),
                ("upgrades", list(&[])),
            ])
        };
        let items = list(&[owned(7, 3, 100), owned(STACK, CARD.into(), cards)]);
        let cards = match Message::parse("setup_inventory_data", &[items]) {
            Ok(Message::Inventory(Inventory::All(items))) => Cards::of(&items, &self.catalogue),
            other => panic!("{other:?}"),
        };
        let actions = self.apply(Event::Cards(cards));
        let spent = [object([
            ("dict_id", 369u32.into()),
            ("value", (-cost).into()),
        ])];
        let spent = if cost == 0 { &[][..] } else { &spent };
        let costs = [list(&[]), list(spent), list(&[])];
        let told = self.call("fill_victory_screen_spend_money_detailed", &costs);
        assert_eq!(told, []);
        actions
    }

    /// The game leaves the match, and the server's word on it comes.
    fn over(&mut self, id: MatchId) -> Vec<Action> {
        assert_eq!(self.call("show_victory_screen", &[]), [Action::Opened]);
        self.told(id)
    }

    fn told(&mut self, id: MatchId) -> Vec<Action> {
        assert_eq!(self.call("show_victory_screen", &[]), []);
        self.call("fill_victory_screen", &[report_of(id)])
    }

    /// The results of `FIRST` are up, and the account has so many cards.
    fn up(cards: u32) -> Self {
        let mut session = Self::new();
        session.inventory(cards, 0);
        session.over(FIRST);
        session
    }

    fn drop_item(&mut self) {
        let row = object([
            ("dict_id", 363u32.into()),
            ("item_id", 900u32.into()),
            ("condition_or_stack", 100u32.into()),
            ("rarity_level", 2u32.into()),
            ("modifiers", list(&[])),
        ]);
        assert_eq!(self.call("fill_victory_screen_drop_item", &[row]), []);
    }

    fn shown(&self) -> Shown<'_> {
        match self.results.view() {
            View::Shown(shown) => shown,
            other => panic!("{other:?}"),
        }
    }

    fn slot(&self) -> &Slot {
        self.shown().slot
    }
}

fn done() -> Slot {
    Slot::Done(Prize {
        dict: dict(363),
        amount: 100,
        rarity: Rarity(2),
        modifiers: vec![],
    })
}

const CLOSED: [Action; 2] = [Action::Close, Action::Closed];

#[test]
fn a_match_ends_its_report_comes_and_the_window_is_closed() {
    let mut session = Session::new();
    assert!(matches!(session.results.view(), View::Closed));
    assert_eq!(session.input(Input::Close), []);

    assert_eq!(session.call("show_victory_screen", &[]), [Action::Opened]);
    assert!(matches!(session.results.view(), View::Waiting));
    assert!(session.results.are_open());
    for input in [
        Input::Card,
        Input::BuyCards,
        Input::Row(PlayerId(1)),
        Input::Look(PlayerId(1)),
        Input::Menu(PlayerId(1)),
    ] {
        assert_eq!(session.input(input), [], "{input:?}");
    }
    session.inventory(0, 120);
    let told = session.told(FIRST);
    let [Action::Match(line)] = &told[..] else {
        panic!("{told:?}")
    };
    assert_eq!((line.id, &*line.map, line.at), (FIRST, "Rudnya", at()));
    assert_eq!((line.won, line.score), (true, [4, 8]));
    assert_eq!(line.faction, Some(Faction::Scavengers));

    let shown = session.shown();
    let cost = Spent {
        dict: dict(369),
        cost: Silver(120),
    };
    assert_eq!((shown.report.id, shown.spent), (FIRST, &[cost][..]));
    assert_eq!((shown.gave.silver, line.gave), (1086, shown.gave));
    assert_eq!((shown.lit, shown.slot), (Some(PlayerId(3)), &Slot::Open));

    // The costs of a later inventory are not the match's.
    session.inventory(0, 0);
    assert_eq!(session.shown().gave.silver, 1086);
    assert_eq!(session.input(Input::Close), CLOSED);
    assert!(!session.results.are_open());
    assert_eq!(session.input(Input::Close), []);
    assert_eq!(
        Lobby::Results(Call::Close).call().name,
        "close_victory_screen"
    );
}

#[test]
fn a_wait_can_be_closed_and_the_range_has_no_results() {
    let mut session = Session::new();
    session.call("show_victory_screen", &[]);
    assert_eq!(session.input(Input::Close), CLOSED);
    // The report brings them up again.
    let told = session.over(FIRST);
    assert!(matches!(&told[..], [Action::Match(_)]));
    assert_eq!(session.input(Input::Close), CLOSED);

    assert_eq!(session.apply(Event::RangeOver), [Action::Close]);
    assert!(!session.results.are_open());
}

#[test]
fn history_opens_a_report_as_it_was_left() {
    let mut session = Session::new();
    session.inventory(1, 120);
    session.over(FIRST);
    session.input(Input::Row(PlayerId(2)));
    assert_eq!(session.input(Input::Card), [using(FIRST)]);
    session.apply(Event::CardCall(CardCall::Sent));
    session.input(Input::Close);
    // The answer comes with nothing open.
    session.inventory(0, 0);
    session.drop_item();
    session.over(SECOND);
    assert_eq!(session.slot(), &Slot::Open);
    assert_eq!(session.shown().gave.silver, 1206);
    session.input(Input::Close);

    assert_eq!(session.apply(Event::Reopen(FIRST)), [Action::Opened]);
    let shown = session.shown();
    assert_eq!((shown.report.id, shown.gave.silver), (FIRST, 1086));
    assert_eq!((shown.lit, shown.slot), (Some(PlayerId(3)), &done()));
    assert_eq!(session.input(Input::Card), []);
    assert_eq!(session.input(Input::Close), CLOSED);
    assert_eq!(session.apply(Event::Reopen(MatchId(1))), []);
    assert!(!session.results.are_open());
}

#[test]
fn a_row_is_lit_looked_at_or_has_its_menu() {
    let mut session = Session::up(0);
    let (own, rival, nobody) = (PlayerId(3), PlayerId(2), PlayerId(9));
    assert_eq!(session.input(Input::Row(rival)), []);
    assert_eq!(session.shown().lit, Some(rival));
    assert_eq!(session.input(Input::Row(nobody)), []);
    assert_eq!(session.shown().lit, Some(rival));

    for (player, name) in [(rival, "Rival"), (own, "[VG] Me")] {
        let kits = Kits::Reported { id: FIRST, player };
        let name = name.to_owned();
        let window = Action::Information(Listed { name, kits });
        assert_eq!(session.input(Input::Look(player)), [window]);
    }
    let name = "Rival".to_owned();
    let menu = Action::Menu(Who::Reported { name });
    assert_eq!(session.input(Input::Menu(rival)), [menu]);
    // Nothing is said of oneself, whatever the clan's tag makes the name.
    assert_eq!(session.input(Input::Menu(own)), []);
    assert_eq!(session.input(Input::Menu(nobody)), []);
    assert_eq!(session.input(Input::Look(nobody)), []);
}

#[test]
fn a_card_is_used_and_gives_an_item() {
    let mut session = Session::up(2);
    assert_eq!(session.results.cards(), 2);
    assert_eq!(session.input(Input::Card), [using(FIRST)]);
    assert_eq!(session.slot(), &Slot::Held);
    assert_eq!(session.input(Input::Card), []);
    session.apply(Event::CardCall(CardCall::Sent));
    assert_eq!(session.slot(), &Slot::Asked);
    assert_eq!(session.input(Input::Card), []);
    // 0x271AE0: the inventory, then the item.
    assert_eq!(session.inventory(1, 0), []);
    assert_eq!((session.results.cards(), session.slot()), (1, &Slot::Asked));
    session.drop_item();
    assert_eq!(session.slot(), &done());
    assert_eq!(session.input(Input::Card), []);
    // A box that comes later is of something else.
    session.apply(Event::Refused);
    assert_eq!(session.slot(), &done());
}

#[test]
fn a_card_that_is_refused_shuts_the_slot() {
    let mut session = Session::up(1);
    session.input(Input::Card);
    // While the use waits a box is of the buy.
    session.apply(Event::Refused);
    assert_eq!(session.slot(), &Slot::Held);
    session.apply(Event::CardCall(CardCall::Sent));
    session.apply(Event::Refused);
    assert_eq!(session.slot(), &Slot::Shut);
    assert_eq!(session.input(Input::Card), []);
    assert_eq!(session.apply(Event::CardBought(FIRST)), []);
    assert_eq!(session.slot(), &Slot::Shut);
    // The box was of another request, and the card gave an item after all.
    session.drop_item();
    assert_eq!(session.slot(), &done());
}

#[test]
fn a_match_of_a_room_with_a_pin_takes_no_card() {
    let mut session = Session::up(1);
    let report = match Message::parse("fill_victory_screen", &[report_of(SECOND)]) {
        Ok(Message::Results(super::message::Message::Report(report))) => report,
        other => panic!("{other:?}"),
    };
    session.apply(Event::Over);
    session.apply(Event::Report {
        report,
        takes_card: false,
        at: at(),
    });
    assert_eq!(session.slot(), &Slot::Shut);
    assert_eq!(session.input(Input::Card), []);
}

#[test]
fn a_card_bought_from_the_slot_is_used_once_it_comes() {
    let mut session = Session::up(0);
    let buy = [Action::BuyCard(CardFor::Match(FIRST))];
    assert_eq!(session.input(Input::Card), buy);
    // The dialog's no is told to nobody, and it can be asked again.
    assert_eq!(session.slot(), &Slot::Open);
    assert_eq!(session.input(Input::Card), buy);
    assert_eq!(session.apply(Event::CardBought(FIRST)), []);
    assert_eq!(session.slot(), &Slot::Buying);
    assert_eq!(session.input(Input::Card), []);
    // Shown at once, before the server has named it.
    assert_eq!(session.inventory(1, 0), [using(FIRST)]);
    assert_eq!(session.slot(), &Slot::Held);
    session.apply(Event::CardCall(CardCall::Dropped));
    assert_eq!(session.slot(), &Slot::Open);

    // The inventory may show it before the yes is told.
    assert_eq!(session.apply(Event::CardBought(FIRST)), [using(FIRST)]);
    let keep = Action::BuyCard(CardFor::Keeping);
    assert_eq!(session.input(Input::BuyCards), [keep]);
}

#[test]
fn a_buy_that_fails_or_is_left_opens_the_slot_again() {
    for end in [Event::Refused, Event::SignedIn] {
        let mut session = Session::up(0);
        session.apply(Event::CardBought(FIRST));
        assert_eq!(session.apply(end), []);
        assert_eq!(session.slot(), &Slot::Open);
        assert_eq!(session.inventory(1, 0), []);
    }
    // One for the match before is not used on this one, nor on that.
    let mut session = Session::up(0);
    session.apply(Event::CardBought(FIRST));
    session.input(Input::Close);
    session.over(SECOND);
    assert_eq!(session.inventory(1, 0), []);
    assert_eq!(session.slot(), &Slot::Open);
    session.input(Input::Close);
    session.apply(Event::Reopen(FIRST));
    assert_eq!(session.slot(), &Slot::Open);
    assert_eq!(session.input(Input::Card), [using(FIRST)]);
}

#[test]
fn one_card_is_under_way_at_a_time_until_the_next_sign_in() {
    let mut session = Session::up(2);
    session.input(Input::Card);
    session.apply(Event::CardCall(CardCall::Sent));
    session.input(Input::Close);
    session.over(SECOND);
    assert_eq!(session.input(Input::Card), []);
    assert_eq!(session.slot(), &Slot::Open);
    // The server was started again, and answers nothing it was asked before.
    session.apply(Event::SignedIn);
    assert_eq!(session.input(Input::Card), [using(SECOND)]);
    session.input(Input::Close);
    session.apply(Event::Reopen(FIRST));
    assert_eq!(session.slot(), &Slot::Open);
}

/// The notifications take what is theirs of the actions, and give back the
/// match whose line is pressed.
#[test]
fn a_matchs_line_opens_its_report() {
    let now = Duration::from_secs(60);
    let mut lobby = Notifications::new();
    let notify = |lobby: &mut Notifications, actions: Vec<Action>| {
        for action in actions {
            let event = match action {
                Action::Opened => Notify::ResultsOpened,
                Action::Closed => Notify::ResultsClosed,
                Action::Match(line) => Notify::Match(line),
                Action::Close => continue,
                other => panic!("{other:?}"),
            };
            assert_eq!(lobby.apply(event, now), []);
        }
    };
    let mut session = Session::new();
    notify(&mut lobby, session.over(FIRST));
    notify(&mut lobby, session.input(Input::Close));
    let Some((line, Notice::Match(shown))) = lobby.lines().next() else {
        panic!()
    };
    assert_eq!(shown.id, FIRST);
    let pressed = lobby.apply(Notify::Input(Press::Press(line)), now);
    let [Told::Report(id)] = pressed[..] else {
        panic!("{pressed:?}")
    };
    notify(&mut lobby, session.apply(Event::Reopen(id)));
    assert_eq!(session.shown().report.id, FIRST);
}
