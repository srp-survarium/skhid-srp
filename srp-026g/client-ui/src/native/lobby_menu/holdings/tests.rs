//! Sessions of an account, told by the game's own calls and the server's own
//! lines in the order they come. Many are those of
//! `scripts/lobby-prediction/PredictionHarness.as`, on the old movie.
use super::super::action::{Action as Call, Few};
use super::super::catalogue::Catalogue;
use super::super::catalogue::entry::tests::{kinds, more};
use super::super::catalogue::fit::Place;
use super::super::ids::tests::{dict, item};
use super::super::ids::{KitId, MatchId, ModifierId, Silver, ThingId};
use super::super::inventory::action::Action as Items;
use super::super::inventory::message::Side;
use super::super::inventory::message::tests::{kit as fitted, row};
use super::super::inventory::owned::tests::catalogue;
use super::super::item::tests::modifier_row;
use super::super::kits::action::{Action as Kits, Move, Place as Where};
use super::super::kits::loadouts::Loadout;
use super::super::message::Message;
use super::super::results::action::{Action as Results, CardUse};
use super::super::shell::message::{KitLock, Lock};
use super::super::shop::action::Action as Shop;
use super::super::wire::tests::{object, with};
use super::super::workshop::action::{Action as Workshop, Choice};
use super::ask::{Ask, Destination, Guess, Moves, Purchase, Request, Sale, Step};
use super::event::{Access, Action, Change, Event, Input, Told, Why};
use super::kit::Spot;
use super::names::GivenName;
use super::rolls::Stage;
use super::shown::{Fittings, InUse};
use super::state::Holdings;
use crate::Value;
use ui_model::slots::Slot;

const RIFLE: u16 = 3;
const ROUND: u16 = 7;
const PISTOL: u16 = 18;
/// Three kinds of modifications come on it, three of each.
const HELMET: u16 = 27;
const CARD: u16 = 153;
const SCOPE: u16 = 2101;

const MARK: u32 = 2_097_500_000;
const HEAD: Spot = Spot::Slot(Slot::Head);
const FIRST: Spot = Spot::Slot(Slot::Weapon1);
const SECOND: Spot = Spot::Slot(Slot::Weapon2);
const OPEN_KIT: Action = Action::Lock(Lock::Kit(KitLock::Open));

struct Session {
    own: Holdings,
    items: Catalogue,
    /// The server's.
    things: Vec<Value>,
    silver: u32,
}

fn thing(id: u32) -> ThingId {
    item(id).into()
}

fn call(call: impl Into<Call>) -> Action {
    Action::Call(call.into())
}

impl From<Kits> for Call {
    fn from(action: Kits) -> Self {
        Self::Kits(action)
    }
}

impl From<Shop> for Call {
    fn from(action: Shop) -> Self {
        Self::Shop(action)
    }
}

impl From<Workshop> for Call {
    fn from(action: Workshop) -> Self {
        Self::Workshop(action)
    }
}

impl From<Items> for Call {
    fn from(action: Items) -> Self {
        Self::Inventory(action)
    }
}

/// What goes out, without what the views and the character are told.
fn out(actions: Vec<Action>) -> Vec<Action> {
    let told = |action: &Action| {
        matches!(
            action,
            Action::Changed(_) | Action::Call(Call::Kits(Kits::Shown { .. }))
        )
    };
    let actions = actions.into_iter();
    actions.filter(|action| !told(action)).collect()
}

fn one(actions: Vec<Action>) -> Action {
    let [action] = out(actions).try_into().unwrap();
    action
}

fn changes(actions: Vec<Action>) -> Vec<Change> {
    let changes = actions.into_iter().filter_map(|action| match action {
        Action::Changed(change) => Some(change),
        _ => None,
    });
    changes.collect()
}

impl Session {
    /// A rifle and a helmet worn, a pistol, another helmet and three clips of
    /// rounds not, and a thousand in silver.
    fn new() -> Self {
        let items = catalogue(&[
            kinds::rifle(),
            kinds::round(),
            kinds::pistol(),
            kinds::helmet(),
            kinds::scope(),
            kinds::decal(),
            more(kinds::voucher(), [("voucher_type", 1u32.into())]),
        ]);
        let mut session = Self {
            own: Holdings::new(),
            items,
            things: vec![
                row(1, RIFLE, 100),
                row(2, PISTOL, 100),
                row(3, HELMET, 100),
                row(4, HELMET, 100),
                row(5, ROUND, 90),
            ],
            silver: 1000,
        };
        session.push(&[(1, Slot::Weapon1), (3, Slot::Head)]);
        assert_eq!(session.answer("K1;0"), [call(Workshop::AskRolls)]);
        session
    }

    fn told(&mut self, name: &str, args: &[Value]) -> Vec<Action> {
        let message = Message::parse(name, args).unwrap();
        let told = Told::new(message, &self.items).unwrap().unwrap();
        self.own.apply(Event::Told(told))
    }

    fn lines(&mut self, place: u32, lines: &[&str]) -> Vec<Action> {
        let line = |line: &&str| object([("place", place.into()), ("nickname", (*line).into())]);
        let rows = lines.iter().map(line).collect();
        self.told("ranking_set_data", &[Value::List(rows)])
    }

    fn answer(&mut self, line: &str) -> Vec<Action> {
        out(self.lines(MARK, &[line]))
    }

    fn done(&mut self) -> Vec<Action> {
        self.answer("K1;1")
    }

    /// The server's `push_account`: the inventory, the kit, the silver.
    fn push(&mut self, worn: &[(u32, Slot)]) -> Vec<Action> {
        let things = Value::List(self.things.clone());
        let mut actions = self.told("setup_inventory_data", &[things]);
        let worn = worn.iter().map(|&(id, slot)| {
            object([
                ("itemId", id.into()),
                ("slotId", (slot as u32).into()),
                ("condition_or_stack", 100u32.into()),
            ])
        });
        let kit = object([
            ("profileId", 1u32.into()),
            ("name", "Kit 1".into()),
            ("items", Value::List(worn.collect())),
            ("item_slots", 4u32.into()),
            ("artifact_slots", 0u32.into()),
        ]);
        actions.extend(self.told("fill_player_profile_items", &[kit]));
        let silver = object([("generic_money", self.silver.into())]);
        actions.extend(self.told("set_account_money", &[silver]));
        actions
    }

    fn lose(&mut self, id: u32) {
        let id: Value = id.into();
        self.things
            .retain(|row| !matches!(row, Value::Object(row) if row["id"] == id));
    }

    fn input(&mut self, input: Input) -> Vec<Action> {
        self.own.apply(Event::Input(input))
    }

    fn step(&mut self, id: ThingId, from: Spot, to: Spot) -> Vec<Action> {
        self.input(Input::Move(moves(1, &[self.piece(id, from, to)])))
    }

    fn piece(&self, thing: ThingId, from: Spot, to: Spot) -> Step {
        let dict = self.own.thing(thing).unwrap().owned.entry.dict;
        Step {
            thing,
            dict,
            from,
            to,
            units: 1,
        }
    }

    fn buy(&mut self, kind: u16, count: u32, price: u32, to: Destination) -> Vec<Action> {
        let entry = self.items.entry(dict(kind)).unwrap();
        let purchase = Purchase {
            entry: entry.clone(),
            count,
            price: Silver(price),
            seller: None,
            to,
        };
        self.input(Input::Buy(purchase))
    }

    /// Buys one into the inventory, and its id until the answer.
    fn bought(&mut self, kind: u16) -> ThingId {
        self.buy(kind, 1, 100, Destination::Inventory);
        let last = self.own.things().last().unwrap();
        assert_eq!(last.owned.entry.dict, dict(kind));
        assert_eq!(last.owned.id.known(), None);
        last.owned.id
    }

    fn sell(&mut self, thing: ThingId, count: u32, price: u32) -> Vec<Action> {
        let price = Silver(price);
        self.input(Input::Sell(vec![Sale {
            thing,
            count,
            price,
        }]))
    }

    fn worn(&self) -> Vec<(Slot, ThingId)> {
        let worn = self.own.kit().unwrap().worn();
        worn.map(|(slot, worn)| (slot, worn.thing)).collect()
    }

    fn count(&self, kind: u16) -> usize {
        self.own.inventory().of_kind(dict(kind)).count()
    }

    fn silver(&self) -> u32 {
        self.own.silver().unwrap().0
    }
}

fn moves(kit: u32, steps: &[Step]) -> Moves {
    Moves {
        kit: KitId(kit),
        steps: Few::new(steps.to_vec()).unwrap(),
    }
}

fn mark() -> Action {
    call(Kits::Mark)
}

fn moved(kind: u16, id: Option<u32>, from: Where, to: Where, count: u32) -> Action {
    call(Kits::Move(Few::one(Move {
        kit: KitId(1),
        item: id.map(item),
        dict: dict(kind),
        from,
        to,
        count,
    })))
}

const WORN: [(u32, Slot); 2] = [(1, Slot::Weapon1), (3, Slot::Head)];

#[test]
fn a_move_is_shown_at_once_and_stays_or_goes_with_its_answer() {
    let mut s = Session::new();
    let all = s.step(thing(3), HEAD, Spot::Inventory);
    let shown = Few::new(vec![(Slot::Weapon1, Some(item(1)))]).unwrap();
    let kit = KitId(1);
    let (head, inventory) = (Where::Slot(Slot::Head), Where::Inventory);
    assert_eq!(
        all,
        [
            moved(HELMET, Some(3), head, inventory, 1),
            mark(),
            OPEN_KIT,
            call(Kits::Shown { kit, worn: shown }),
            Action::Changed(Change::Things([thing(3)].into())),
            Action::Changed(Change::Kit),
            Action::Changed(Change::Waits),
        ]
    );
    let armed = [(Slot::Weapon1, thing(1))];
    assert_eq!((s.worn(), s.own.waits()), (armed.to_vec(), true));
    // The server's word with it draws nothing, nor does its answer.
    let off = [(1, Slot::Weapon1)];
    assert_eq!(s.push(&off), []);
    let done = s.lines(MARK, &["K1;1"]);
    assert_eq!(done, [Action::Changed(Change::Waits)]);
    assert_eq!((s.worn(), s.own.waits()), (armed.to_vec(), false));

    // The server does not take this one.
    s.step(thing(2), Spot::Inventory, SECOND);
    let both = [(Slot::Weapon1, thing(1)), (Slot::Weapon2, thing(2))];
    assert_eq!(s.worn(), both);
    s.push(&off);
    assert_eq!(s.worn(), both);
    let refused = one(s.lines(MARK, &["K1;1"]));
    let asked = matches!(
        refused,
        Action::TakenBack(Ask::Guess(Guess::Move(_)), Why::Refused)
    );
    assert!(asked, "{refused:?}");
    assert_eq!(s.worn(), armed);
}

#[test]
fn a_burst_never_shows_an_older_state() {
    let mut s = Session::new();
    s.step(thing(4), Spot::Inventory, HEAD);
    s.step(thing(2), Spot::Inventory, SECOND);
    let all = [
        (Slot::Head, thing(4)),
        (Slot::Weapon1, thing(1)),
        (Slot::Weapon2, thing(2)),
    ];
    let first = [(1, Slot::Weapon1), (4, Slot::Head)];
    let both = [first[0], first[1], (2, Slot::Weapon2)];
    assert_eq!(s.worn(), all);
    for pushed in [&first[..], &both] {
        s.push(pushed);
        assert_eq!(s.worn(), all);
        assert_eq!(s.done(), []);
        assert_eq!(s.worn(), all);
    }
    // An answer to nothing changes nothing.
    assert_eq!(s.lines(MARK, &["K1;1"]), []);
}

#[test]
fn what_only_the_server_can_reckon_is_asked_and_not_shown() {
    let mut s = Session::new();
    let before = s.worn();
    // A stack: no mark, and the game's lock stays.
    let rounds = Step {
        units: 30,
        ..s.piece(thing(5), Spot::Inventory, Spot::Slot(Slot::Ammo1))
    };
    let asked = s.input(Input::Move(moves(1, &[rounds])));
    let slot = Where::Slot(Slot::Ammo1);
    let expected = moved(ROUND, Some(5), Where::Inventory, slot, 30);
    assert_eq!(asked, [expected]);
    // A kit that is not shown.
    let pistol = s.piece(thing(2), Spot::Inventory, SECOND);
    let asked = s.input(Input::Move(moves(2, &[pistol])));
    assert_eq!((asked.len(), s.worn(), s.own.waits()), (1, before, false));
    let bundle = super::super::ids::BundleId(4);
    let asked = s.input(Input::Ask(Request::BuyBundle(bundle)));
    assert_eq!(asked, [call(Shop::BuyBundle(bundle))]);
}

#[test]
fn a_purchase_is_shown_once_and_paid_once() {
    let mut s = Session::new();
    let asked = s.buy(PISTOL, 2, 100, Destination::Inventory);
    let buy = |kind, count| {
        call(Shop::Buy {
            dict: dict(kind),
            count,
            seller: None,
        })
    };
    let open_shop = Action::Lock(Lock::Shop(false));
    assert_eq!(out(asked), [buy(PISTOL, 2), mark(), open_shop.clone()]);
    assert_eq!((s.count(PISTOL), s.silver()), (3, 800));
    s.things
        .extend([row(21, PISTOL, 100), row(22, PISTOL, 100)]);
    s.silver = 800;
    s.push(&WORN);
    assert_eq!((s.count(PISTOL), s.silver()), (3, 800));
    assert_eq!(s.done(), []);
    assert_eq!((s.count(PISTOL), s.silver()), (3, 800));
    assert!(s.own.thing(thing(22)).is_some());

    // Rounds go to the stack there is.
    let asked = s.buy(ROUND, 2, 10, Destination::Inventory);
    assert_eq!(out(asked), [buy(ROUND, 2), mark(), open_shop.clone()]);
    let units = |s: &Session, id| s.own.thing(id).unwrap().owned.units();
    assert_eq!((units(&s, thing(5)), s.silver()), (Some(150), 780));
    // Refused: no more rounds came.
    let refused = one(s.done());
    assert!(matches!(refused, Action::TakenBack(_, Why::Refused)));
    assert_eq!((units(&s, thing(5)), s.silver()), (Some(90), 800));

    // The first stack of a kind.
    let card = s.bought(CARD);
    assert_eq!(units(&s, card), Some(1));
    s.buy(CARD, 2, 100, Destination::Inventory);
    assert_eq!((units(&s, card), s.count(CARD)), (Some(3), 1));

    // What cannot be paid for is not asked, nor nothing at all.
    assert_eq!(s.buy(RIFLE, 1, 501, Destination::Inventory), []);
    assert_eq!(s.buy(RIFLE, 0, 1, Destination::Inventory), []);
}

#[test]
fn one_bought_into_a_slot_is_worn_at_once() {
    let mut s = Session::new();
    let to = Destination::Slot(KitId(1), Slot::Weapon2);
    let asked = out(s.buy(PISTOL, 1, 100, to));
    let slot = Where::Slot(Slot::Weapon2);
    let shop = Action::Lock(Lock::Shop(false));
    let expected = moved(PISTOL, None, Where::Shop, slot, 1);
    assert_eq!(asked, [expected, mark(), shop, OPEN_KIT]);
    let (slot, new) = s.worn()[2];
    assert_eq!((slot, new.known()), (Slot::Weapon2, None));
    s.things.push(row(23, PISTOL, 100));
    s.silver = 900;
    s.push(&[WORN[0], WORN[1], (23, Slot::Weapon2)]);
    assert_eq!(s.done(), []);
    assert_eq!(s.worn()[2], (Slot::Weapon2, thing(23)));
    // The drawer asks for a stack in a slot.
    let to = Destination::Slot(KitId(1), Slot::Ammo1);
    assert_eq!(s.buy(ROUND, 1, 10, to), []);
}

#[test]
fn a_sale_takes_the_thing_off_the_kit_and_pays() {
    let mut s = Session::new();
    let sold = |id, count| {
        call(Shop::Sell {
            item: item(id),
            count,
        })
    };
    let open = Action::Lock(Lock::Inventory(false));
    let asked = s.sell(thing(3), 1, 25);
    assert_eq!(out(asked), [sold(3, 1), mark(), open.clone()]);
    assert_eq!(s.worn(), [(Slot::Weapon1, thing(1))]);
    assert_eq!((s.own.thing(thing(3)), s.silver()), (None, 1025));
    // Its state and answer never show the clip unsold.
    s.sell(thing(5), 1, 2);
    let rounds = |s: &Session| s.own.thing(thing(5)).and_then(|own| own.owned.units());
    s.lose(3);
    s.silver = 1025;
    s.push(&WORN[..1]);
    assert_eq!((rounds(&s), s.silver()), (Some(60), 1027));
    assert_eq!(s.done(), []);
    assert_eq!((rounds(&s), s.silver()), (Some(60), 1027));
    let refused = one(s.done());
    assert!(matches!(refused, Action::TakenBack(_, Why::Refused)));
    assert_eq!((rounds(&s), s.silver()), (Some(90), 1025));

    // Several at once are drawn once. What is gone is not sold again.
    let sale = |id| Sale {
        thing: thing(id),
        count: 1,
        price: Silver(25),
    };
    let asked = s.input(Input::Sell(vec![sale(2), sale(4), sale(3)]));
    let things = Change::Things([thing(2), thing(4)].into());
    assert_eq!(
        asked,
        [
            sold(2, 1),
            mark(),
            open.clone(),
            sold(4, 1),
            mark(),
            open,
            Action::Changed(things),
            Action::Changed(Change::Silver),
            Action::Changed(Change::Waits),
        ]
    );
    // All of a stack.
    s.sell(thing(5), 3, 2);
    assert_eq!((rounds(&s), s.silver()), (None, 1081));
}

#[test]
fn a_thing_just_bought_is_used_at_once_and_named_before_the_game_hears_of_it() {
    let mut s = Session::new();
    let helmet = s.bought(HELMET);
    let held = s.step(helmet, Spot::Inventory, HEAD);
    assert_eq!(s.worn()[0], (Slot::Head, helmet));
    // The character waits with a bare head.
    let bare = vec![(Slot::Head, None), (Slot::Weapon1, Some(item(1)))];
    let kit = KitId(1);
    let worn = Few::new(bare).unwrap();
    assert_eq!(held[0], call(Kits::Shown { kit, worn }));
    assert_eq!(out(held), []);
    // What is asked after it waits too: the server takes both in this order.
    let asked = s.step(helmet, HEAD, Spot::Inventory);
    assert_eq!(out(asked), []);
    assert_eq!(out(s.step(thing(4), Spot::Inventory, HEAD)), []);
    assert_eq!(s.worn()[0], (Slot::Head, thing(4)));

    s.things.push(row(22, HELMET, 100));
    s.silver = 900;
    s.push(&WORN);
    let (head, inventory) = (Where::Slot(Slot::Head), Where::Inventory);
    let step = |id, from, to| moved(HELMET, Some(id), from, to, 1);
    assert_eq!(
        s.done(),
        [
            step(22, inventory, head),
            mark(),
            OPEN_KIT,
            step(22, head, inventory),
            mark(),
            OPEN_KIT,
            step(4, inventory, head),
            mark(),
            OPEN_KIT,
        ]
    );
    // A window opened on it before still finds it.
    assert_eq!(s.own.thing(helmet).unwrap().owned.id, thing(22));
    let asked = s.input(Input::Ask(Request::CloseWorkshop(helmet)));
    assert_eq!(asked, [call(Workshop::Close(item(22)))]);
}

#[test]
fn what_is_about_a_thing_not_bought_is_never_asked() {
    let mut s = Session::new();
    let rifle = s.bought(RIFLE);
    assert_eq!(out(s.sell(rifle, 1, 25)), []);
    assert_eq!((s.count(RIFLE), s.silver()), (1, 925));
    let id = MatchId(203);
    let card = Request::UseCard { id, card: rifle };
    let asked = s.input(Input::Ask(card.clone()));
    assert_eq!(asked, []);
    let back = s.done();
    let [Action::TakenBack(first, Why::Refused), sale, last] = &back[..] else {
        panic!("{back:?}")
    };
    assert!(matches!(first, Ask::Guess(Guess::Buy { .. })));
    let sold = |action: &Action| {
        matches!(
            action,
            Action::TakenBack(Ask::Guess(Guess::Sell(_)), Why::NotBought)
        )
    };
    assert!(sold(sale), "{sale:?}");
    let never = |card| Action::TakenBack(Ask::Request(card), Why::NotBought);
    assert_eq!(*last, never(card.clone()));
    assert_eq!((s.count(RIFLE), s.silver()), (1, 1000));
    assert!(!s.own.waits());
    // Nor later.
    assert_eq!(s.input(Input::Ask(card.clone())), [never(card)]);

    // The results use a card as soon as it is bought.
    let card = s.bought(CARD);
    let asked = s.input(Input::Ask(Request::UseCard { id, card }));
    assert_eq!(asked, []);
    s.things.push(row(31, CARD, 1));
    s.push(&WORN);
    let card = item(31);
    let used = Action::Call(Call::Results(Results::UseCard(CardUse { id, card })));
    assert_eq!(s.done(), [used]);
}

#[test]
fn a_sign_in_answers_nothing_that_waited() {
    let mut s = Session::new();
    s.step(thing(4), Spot::Inventory, HEAD);
    let pistol = s.bought(PISTOL);
    let open = Request::OpenWorkshop(pistol);
    s.input(Input::Ask(open.clone()));
    let never = Action::TakenBack(Ask::Request(open), Why::SignedIn);
    let rolls = call(Workshop::AskRolls);
    assert_eq!(s.answer("K1;0"), [rolls, never]);
    let worn = [(Slot::Head, thing(3)), (Slot::Weapon1, thing(1))];
    assert_eq!((s.worn(), s.silver()), (worn.to_vec(), 1000));
    assert_eq!((s.count(PISTOL), s.own.waits()), (1, false));
    assert!(s.own.thing(pistol).is_none());
}

#[test]
fn nothing_is_asked_of_the_account_while_things_are_tried() {
    let mut s = Session::new();
    let access = |s: &mut Session, access| s.own.apply(Event::Access(access));
    assert_eq!(access(&mut s, Access::Trying), []);
    let before = s.worn();
    let refused = one(s.step(thing(3), HEAD, Spot::Inventory));
    assert!(matches!(refused, Action::TakenBack(_, Why::Trying)));
    let refused = one(s.buy(PISTOL, 1, 100, Destination::Inventory));
    assert!(matches!(refused, Action::TakenBack(_, Why::Trying)));
    assert_eq!((s.worn(), s.own.waits()), (before, false));
    access(&mut s, Access::Account);
    assert_eq!(out(s.step(thing(3), HEAD, Spot::Inventory)).len(), 3);
}

/// 0x229020: the game's answer to the sale of a fitting names it alone, and
/// comes before the inventory without it.
#[test]
fn a_fitting_sold_is_taken_off_its_item() {
    let mut s = Session::new();
    let on = |id, host: u32| {
        let scope = row(id, SCOPE, 100);
        with(&scope, "is_attached_to", Some(host.into()))
    };
    s.things.extend([on(8, 1), row(9, SCOPE, 100)]);
    s.push(&WORN);
    s.sell(thing(8), 1, 25);
    let (host, item_) = (item(1), item(8));
    let remove = call(Workshop::Remove { host, item: item_ });
    assert_eq!(s.told("on_item_sold", &[8u32.into()]), [remove]);
    assert_eq!(s.told("on_item_sold", &[9u32.into()]), []);
    assert_eq!(s.told("on_item_sold", &[2u32.into()]), []);
}

/// The helmet's two modifications, and the server's rows of it.
impl Session {
    fn modified() -> Self {
        let mut s = Self::new();
        s.give(3, &[1001, 1022]);
        s.push(&WORN);
        let prices = [50u32, 60, 70, 80].map(Value::from);
        s.told(
            "setup_item_craft_prices_general",
            &[Value::List(prices.into())],
        );
        s.roll("S2", 0x82f2_c5b2, false);
        s
    }

    fn give(&mut self, id: u32, modifications: &[u32]) -> Value {
        self.lose(id);
        let rows = modifications.iter().map(|&id| modifier_row(id));
        let rows = Value::List(rows.collect());
        let row = with(&row(id, HELMET, 100), "modifiers", Some(rows));
        self.things.push(row.clone());
        row
    }

    fn roll(&mut self, tag: &str, seed: u32, paid: bool) -> Vec<Action> {
        let line = format!("{tag}{:08x}{seed:08x}{:08x}{}", 3, 200, u8::from(paid));
        self.lines(MARK + 1, &[&line])
    }

    /// 0x29F5FB, and 0x29F734 with the offers.
    fn window(&mut self, changed: u32, offers: &[u32]) {
        let modifiers = [1001u32, 1022].map(|id| {
            let flags = [
                ("reroll_available", true.into()),
                ("was_rerolled_before", (id == changed).into()),
            ];
            more(modifier_row(id), flags)
        });
        let data = object([
            ("regular_cost", 200u32.into()),
            ("modifiers", Value::List(modifiers.into())),
        ]);
        self.told("fill_item_reroll_data", &[data]);
        if !offers.is_empty() {
            self.offers(offers);
        }
    }

    fn offers(&mut self, offers: &[u32]) {
        let offers = offers.iter().map(|&id| modifier_row(id)).collect();
        self.told("fill_item_reroll_options", &[Value::List(offers)]);
    }

    fn stage(&self) -> &Stage {
        &self.own.roll(thing(3)).unwrap().stage
    }

    /// The modification to be replaced, and how many are offered.
    fn offered(&self) -> (u32, Vec<u32>) {
        match self.stage() {
            Stage::Offered { old, offers } => {
                (old.0, offers.iter().map(|offer| offer.id.0).collect())
            }
            stage => panic!("{stage:?}"),
        }
    }

    fn modifications(&self) -> Vec<u32> {
        let helmet = self.own.thing(thing(3)).unwrap().owned;
        helmet.modifiers().iter().map(|own| own.id.0).collect()
    }

    fn change(&mut self, old: u32) -> Vec<Action> {
        let old = ModifierId(old);
        self.input(Input::Change {
            item: thing(3),
            old,
        })
    }

    fn choose(&mut self, choice: Choice) -> Vec<Action> {
        self.input(Input::Choose {
            item: thing(3),
            choice,
        })
    }
}

#[test]
fn a_change_is_drawn_and_chosen_before_the_server_has_answered_either() {
    let mut s = Session::modified();
    let (helmet, old) = (item(3), ModifierId(1001));
    let asked = out(s.change(1001));
    let change = call(Workshop::Change { item: helmet, old });
    assert_eq!(asked, [change, mark()]);
    let (replaced, offers) = s.offered();
    assert_eq!((replaced, offers.len(), s.silver()), (1001, 3, 800));
    assert!(!offers.contains(&1001));
    // Paid once: another change waits for the choice.
    assert_eq!(s.change(1022), []);

    let choice = Choice::Second;
    let asked = out(s.choose(choice));
    let choose = Workshop::Choose {
        item: helmet,
        old,
        choice,
    };
    assert_eq!(asked, [call(choose), mark()]);
    assert_eq!(s.stage(), &Stage::Ready);
    assert_eq!(s.modifications(), [offers[1], 1022]);
    let roll = s.own.roll(thing(3)).unwrap();
    assert_eq!(roll.last, Some(ModifierId(offers[1])));

    // The answers as they come: `reroll_modifier`, then `choose_modifier`.
    s.silver = 800;
    s.roll("W2", 0x1234_5678, true);
    s.offers(&offers);
    s.push(&WORN);
    assert_eq!(s.done(), []);
    assert_eq!(s.modifications(), [offers[1], 1022]);
    s.roll("W2", 0x1234_5678, false);
    let chosen = s.give(3, &[offers[1], 1022]);
    s.told("update_inventory_item", &[chosen]);
    assert_eq!(s.done(), []);
    assert_eq!((s.stage(), s.silver()), (&Stage::Ready, 800));
    assert_eq!(s.modifications(), [offers[1], 1022]);
}

#[test]
fn a_change_the_server_refuses_gives_the_silver_and_the_old_one_back() {
    let mut s = Session::modified();
    s.change(1001);
    s.choose(Choice::Keep);
    assert_eq!((s.modifications(), s.silver()), (vec![1001, 1022], 800));
    // `refill_reroll_window`: the item as it was.
    s.roll("W2", 0x82f2_c5b2, false);
    s.window(0, &[]);
    let refused = one(s.lines(MARK, &["K1;1"]));
    let change = matches!(
        refused,
        Action::TakenBack(Ask::Guess(Guess::Change { .. }), Why::Refused)
    );
    assert!(change, "{refused:?}");
    assert_eq!((s.stage(), s.silver()), (&Stage::Ready, 1000));
    s.done();

    s.silver = 199;
    s.push(&WORN);
    assert_eq!(s.change(1001), [], "it cannot be paid for");
    assert_eq!(s.change(1003), [], "the helmet does not have it");
    assert_eq!(s.choose(Choice::First), [], "nothing is offered");
}

/// The game was left with the offers open.
#[test]
fn offers_paid_for_before_are_told_when_the_window_opens() {
    let mut s = Session::modified();
    s.roll("S2", 7, true);
    assert_eq!(s.stage(), &Stage::Rolling);
    assert_eq!(s.change(1001), []);
    assert_eq!(s.choose(Choice::First), []);
    let asked = s.input(Input::Ask(Request::OpenChange(thing(3))));
    assert_eq!(asked, [call(Workshop::OpenChange(item(3)))]);
    s.roll("W2", 7, true);
    s.window(1022, &[1023, 1063]);
    assert_eq!(s.offered(), (1022, vec![1023, 1063]));
    // There are two.
    assert_eq!(s.choose(Choice::Third), []);
    s.choose(Choice::First);
    assert_eq!(s.modifications(), [1001, 1023]);
    // Refused, the offers are still there.
    s.roll("W2", 7, true);
    s.window(1022, &[1023, 1063]);
    let refused = one(s.lines(MARK, &["K1;1"]));
    assert!(matches!(refused, Action::TakenBack(_, Why::Refused)));
    assert_eq!(s.offered(), (1022, vec![1023, 1063]));
    assert_eq!(s.modifications(), [1001, 1022]);
    // Another item's words are not this one's: the window is asked anew.
    s.answer("K1;0");
    assert!(s.own.roll(thing(3)).is_none());
}

impl Session {
    fn upgrade(&mut self, donor: u32) -> Vec<Action> {
        self.input(Input::Upgrade {
            item: thing(3),
            donor: thing(donor),
        })
    }
}

fn upgrade(donor: u32, shown: bool) -> Action {
    call(Workshop::Upgrade {
        item: item(3),
        donor: item(donor),
        shown,
    })
}

#[test]
fn an_upgrade_is_drawn_at_once_and_uses_up_the_donor() {
    let mut s = Session::modified();
    // Its donor is worn, and goes off the kit.
    s.step(thing(4), Spot::Inventory, HEAD);
    s.push(&[WORN[0], (4, Slot::Head)]);
    s.done();
    assert_eq!(out(s.upgrade(4)), [upgrade(4, true), mark()]);
    let made = s.modifications();
    assert_eq!((&made[..2], made.len()), (&[1001, 1022][..], 3));
    assert_eq!((s.own.thing(thing(4)), s.silver()), (None, 920));
    assert_eq!(s.worn(), [(Slot::Weapon1, thing(1))]);
    // Nothing to add, and no donor.
    assert_eq!(s.upgrade(4), []);
    s.roll("W2", 9, false);
    s.lose(4);
    s.give(3, &made);
    s.silver = 920;
    s.push(&WORN[..1]);
    assert_eq!(s.done(), []);
    assert_eq!((s.modifications(), s.silver()), (made, 920));
}

#[test]
fn an_upgrade_the_lobby_cannot_draw_waits_for_the_server() {
    let mut s = Session::modified();
    // The server does not upgrade while a change waits for its choice.
    s.roll("S2", 7, true);
    assert_eq!(out(s.upgrade(4)), [upgrade(4, false), mark()]);
    assert_eq!((s.modifications(), s.silver()), (vec![1001, 1022], 1000));
    assert!(s.own.waits() && s.own.thing(thing(4)).is_some());
    let refused = one(s.lines(MARK, &["K1;1"]));
    let expected = Guess::Upgrade {
        item: thing(3),
        donor: thing(4),
        cost: Silver(80),
    };
    let expected = Action::TakenBack(Ask::Guess(expected), Why::Refused);
    assert_eq!(refused, expected);
    assert_eq!(s.upgrade(2), [], "another kind of thing");
    s.silver = 79;
    s.push(&WORN);
    assert_eq!(s.upgrade(4), [], "it cannot be paid for");
}

/// The dictionary's level 3, and one past the list.
#[test]
fn an_upgrade_costs_by_the_items_grade() {
    let s = Session::modified();
    let price = |grade| s.own.upgrade_price(super::super::ids::Grade::new(grade));
    assert_eq!(
        [price(0), price(3), price(16)],
        [50, 80, 80].map(|p| Some(Silver(p)))
    );
}

#[test]
fn a_name_is_shown_when_typed() {
    let mut s = Session::new();
    let names = |s: &mut Session, line, rows: &[(u32, &str)]| {
        let mut all = vec![(2_094_000_000, line)];
        all.extend(rows);
        let row = |(place, line): (u32, &str)| {
            object([("place", place.into()), ("nickname", line.into())])
        };
        let all = all.into_iter().map(row).collect();
        s.told("ranking_set_data", &[Value::List(all)])
    };
    let rename = |thing, name| Request::Rename {
        thing,
        name: GivenName::new(name),
    };
    let sent = |id, name: &str| {
        call(Items::Rename {
            item: item(id),
            name: name.to_owned(),
        })
    };
    assert_eq!(s.own.apply(Event::Started), [call(Items::AskNames)]);
    names(&mut s, "N1;0;0;1", &[(1, "Old")]);
    let name = |s: &Session, id| s.own.thing(id).unwrap().name().to_owned();
    assert_eq!(name(&s, thing(1)), "Old");
    let asked = s.input(Input::Ask(rename(thing(1), " Fang ")));
    let changed = Action::Changed(Change::Things([thing(1)].into()));
    assert_eq!(asked, [sent(1, "Fang"), changed]);
    assert_eq!(name(&s, thing(1)), "Fang");

    // One bought a moment ago keeps the name typed when the server names it.
    let pistol = s.bought(PISTOL);
    assert!(s.own.thing(pistol).unwrap().may_be_named());
    assert_eq!(out(s.input(Input::Ask(rename(pistol, "Quill")))), []);
    assert_eq!(name(&s, pistol), "Quill");
    // The first is refused meanwhile.
    names(&mut s, "N1;1;0;1", &[(1, "Old")]);
    assert_eq!(
        (name(&s, thing(1)), name(&s, pistol)),
        ("Old".into(), "Quill".into())
    );
    s.things.push(row(24, PISTOL, 100));
    s.push(&WORN);
    assert_eq!(s.done(), [sent(24, "Quill")]);
    assert_eq!(name(&s, thing(24)), "Quill");
    names(&mut s, "N1;1;0;1", &[(1, "Old"), (24, "Quill")]);
    assert_eq!(name(&s, thing(24)), "Quill");

    // One not bought takes its rename with it, and the next answer is the
    // next rename's.
    let rifle = s.bought(RIFLE);
    s.input(Input::Ask(rename(rifle, "Never")));
    s.input(Input::Ask(rename(thing(1), "")));
    assert_eq!(name(&s, thing(1)), "Item 3");
    assert_eq!(s.done().len(), 3);
    names(&mut s, "N1;1;0;1", &[(24, "Quill")]);
    assert_eq!(name(&s, thing(1)), "Item 3");

    let loadout = Loadout::numbered(3).unwrap();
    let name = GivenName::new("Snipers");
    let asked = s.input(Input::RenameLoadout {
        loadout,
        name: name.clone(),
    });
    let sent = Kits::RenameLoadout {
        loadout,
        name: "Snipers".to_owned(),
    };
    let changed = Action::Changed(Change::LoadoutNames);
    assert_eq!(asked, [call(sent), changed.clone()]);
    assert_eq!(s.own.loadout_name(loadout), name.as_ref());
    assert_eq!(s.lines(2_094_000_002, &["N3;1;0;1"]), [changed]);
    assert_eq!(s.own.loadout_name(loadout), None);
}

#[test]
fn a_tile_tells_what_uses_the_thing_and_what_is_on_it() {
    let mut s = Session::new();
    let on = |row: &Value, host: u32| with(row, "is_attached_to", Some(host.into()));
    let decal = on(&row(9, 221, 100), 2);
    let record = object([("id", 9u32.into()), ("param", 0u32.into())]);
    let kit = fitted((8, Place::Scope), &[], Side::Left);
    let upgrades = |row, records: Vec<Value>| with(&row, "upgrades", Some(Value::List(records)));
    s.things[0] = upgrades(row(1, RIFLE, 100), vec![kit]);
    s.things[1] = upgrades(row(2, PISTOL, 100), vec![record]);
    s.things.extend([on(&row(8, SCOPE, 100), 1), decal]);
    s.push(&[WORN[0], WORN[1], (5, Slot::Ammo1)]);
    let marks = |id| {
        let marks = s.own.thing(thing(id)).unwrap().marks;
        (marks.in_use, marks.fittings)
    };
    let scope = Fittings::Scope(dict(SCOPE));
    assert_eq!(marks(1), (InUse::Worn(Slot::Weapon1), scope));
    assert_eq!(marks(2), (InUse::No, Fittings::Some));
    assert_eq!(marks(3), (InUse::Worn(Slot::Head), Fittings::None));
    assert_eq!(marks(5), (InUse::No, Fittings::None));
    assert_eq!(marks(8), (InUse::On(item(1)), Fittings::None));
    assert_eq!(marks(9), (InUse::On(item(2)), Fittings::None));
    assert!(!s.own.thing(thing(8)).unwrap().may_be_named());
    let kit = s.own.kit().unwrap();
    let amounts: Vec<_> = kit.worn().map(|(_, worn)| worn.amount).collect();
    assert_eq!(amounts, [1, 1, 100]);
}

/// The harness's `differences`: the first loadout is the active one, and the
/// account's one kit is shown.
#[test]
fn the_loadouts_of_a_thing_follow_the_kit_shown() {
    let mut s = Session::new();
    let used = |s: &Session, id| -> Vec<u8> {
        let loadouts = &s.own.thing(thing(id)).unwrap().marks.loadouts;
        loadouts.iter().map(|loadout| loadout.number()).collect()
    };
    let marks = |s: &Session| [1, 3, 4].map(|id| used(s, id));
    assert_eq!(marks(&s), <[Vec<u8>; 3]>::default());
    let list = |s: &mut Session, uses| {
        let rows = ["P2;L;0;0;1;0;-1", "K;1:0:0,2:0:0", uses];
        s.lines(2_090_000_000, &rows)
    };
    list(&mut s, "U;1:33,3:33,4:2");
    assert_eq!(marks(&s), [vec![1], vec![1], vec![2]]);
    s.step(thing(4), Spot::Inventory, HEAD);
    let moved = [vec![1], vec![], vec![1, 2]];
    assert_eq!(marks(&s), moved);
    s.push(&[WORN[0], (4, Slot::Head)]);
    s.done();
    // The list that comes then says the same, and draws nothing.
    assert_eq!(list(&mut s, "U;1:33,4:35"), []);
    assert_eq!(marks(&s), moved);

    // Another kit of the active loadout has the rifle too.
    list(&mut s, "U;1:97,4:35");
    s.step(thing(1), FIRST, Spot::Inventory);
    assert_eq!(used(&s, 1), [1]);
    // A refusal puts them back.
    s.step(thing(3), Spot::Inventory, HEAD);
    assert_eq!(marks(&s), [vec![1], vec![1], vec![2]]);
    s.push(&[(4, Slot::Head)]);
    s.done();
    s.done();
    assert_eq!(marks(&s), moved);
}

#[test]
fn the_same_told_again_draws_nothing() {
    let mut s = Session::modified();
    assert_eq!(s.push(&WORN), []);
    // One thing changed is that one.
    let row = s.give(4, &[1001]);
    let changed = s.told("update_inventory_item", &[row]);
    assert_eq!(changes(changed), [Change::Things([thing(4)].into())]);
    assert_eq!(s.push(&WORN), []);
    // The counts alone, as without patch 199.
    let counts = [Value::from(1u32), Value::from(3u32)];
    let changed = s.told("update_profile_slots_count", &counts);
    assert_eq!(changes(changed), [Change::Kit]);
    let counts = s.own.kit().unwrap().counts;
    assert_eq!((counts.pockets, counts.containers), (3, 1));
}
