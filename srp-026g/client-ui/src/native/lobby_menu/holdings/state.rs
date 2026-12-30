//! The player's things: what the server said last, and what waits for its
//! answer. The two are never mixed: what is shown is made of both anew.
use super::super::action::Action as Call;
use super::super::ids::{Grade, ItemId, ModifierId, Silver, ThingId};
use super::super::inventory::Inventory;
use super::super::inventory::action::Action as Items;
use super::super::inventory::owned::Own;
use super::super::item::Modifier;
use super::super::kits::action::Action as Kits;
use super::super::kits::loadouts::Loadout;
use super::super::kits::message::Mark;
use super::super::workshop::action::{Action as Workshop, Choice};
use super::ask::{Ask, Destination, Guess, Moves, Purchase, Request};
use super::event::{Access, Action, Change, Event, Input, Told, Why};
use super::kit::Kit;
use super::known::Known;
use super::names::{GivenName, Names};
use super::register::{Register, Unnamed};
use super::rolls::{Roll, Stage};
use super::shown::{Shown, Thing, Uses};
use std::collections::VecDeque;

/// What was asked and is not answered, the oldest first.
#[derive(Debug)]
struct Waiting {
    /// The server's state at the last answer. What it tells between two
    /// answers may have some of what waits in it already, and is taken with
    /// the next answer.
    base: Known,
    /// Each went out with a mark, and the marks are answered in order.
    asked: VecDeque<Guess>,
    /// Held back behind the first, which names a thing whose purchase is not
    /// answered: the game knows no id for it.
    held: VecDeque<Ask>,
}

impl Waiting {
    fn asked(&self, register: &Register) -> Known {
        let mut known = self.base.clone();
        for guess in &self.asked {
            known.guess(guess, register);
        }
        known
    }

    fn all(&self, register: &Register) -> Known {
        let mut known = self.asked(register);
        for ask in &self.held {
            if let Ask::Guess(guess) = ask {
                known.guess(guess, register);
            }
        }
        known
    }
}

#[derive(Debug)]
pub(crate) struct Holdings {
    server: Known,
    waiting: Option<Waiting>,
    register: Register,
    names: Names<ThingId>,
    loadout_names: Names<Loadout>,
    /// `None` until the server's first list.
    uses: Option<Uses>,
    upgrade_prices: Vec<Silver>,
    /// The item the next words of the modification window are about.
    window: Option<ItemId>,
    access: Access,
    shown: Shown,
}

impl Holdings {
    pub fn new() -> Self {
        Self {
            server: Known::default(),
            waiting: None,
            register: Register::default(),
            names: Names::new(),
            loadout_names: Names::new(),
            uses: None,
            upgrade_prices: Vec::new(),
            window: None,
            access: Access::Account,
            shown: Shown::default(),
        }
    }

    pub fn apply(&mut self, event: Event) -> Vec<Action> {
        let mut actions = Vec::new();
        match event {
            Event::Told(told) => self.told(told, &mut actions),
            Event::Started => actions.push(Action::Call(Call::Inventory(Items::AskNames))),
            Event::Access(access) => self.access = access,
            Event::Input(input) => self.used(input, &mut actions),
        }
        self.show(&mut actions);
        actions
    }

    // The game and the server.

    fn told(&mut self, told: Told, actions: &mut Vec<Action>) {
        let server = &mut self.server;
        match told {
            Told::Inventory(inventory) => server.inventory = inventory,
            Told::Thing(thing) => server.inventory.update(*thing),
            Told::Sold(item) => {
                let host = match server.inventory.item(item).map(|item| &item.own) {
                    Some(Own::Attachment { on, .. } | Own::Look { on }) => *on,
                    _ => None,
                };
                if let Some(host) = host {
                    let (host, thing) = (host.into(), item.into());
                    self.ask(Ask::Request(Request::Remove { host, thing }), actions);
                }
            }
            Told::Kit(kit) => server.kit = Some(Kit::told(kit, server.kit.as_ref())),
            Told::Counts(counts) => {
                if let Some(kit) = &mut server.kit {
                    kit.counts = counts;
                }
            }
            Told::Silver(silver) => server.silver = Some(silver),
            Told::UpgradePrices(prices) => self.upgrade_prices = prices,
            Told::Rolls(rolls) => {
                for roll in rolls {
                    if roll.answers {
                        self.window = Some(roll.item);
                    }
                    let before = server.rolls.remove(&roll.item);
                    server.rolls.insert(roll.item, Roll::told(roll, before));
                }
            }
            Told::Changeable { cost, last } => {
                if let Some(roll) = self.window.and_then(|item| server.rolls.get_mut(&item)) {
                    roll.cost = cost;
                    roll.last = last;
                }
            }
            Told::Offers(offers) => self.offered(offers),
            Told::Names(names) => self.names.told(names),
            Told::LoadoutNames(names) => self.loadout_names.told(names),
            Told::Loadouts(list) => self.uses = Some(Uses::new(&list)),
            Told::Mark(Mark::Done) => self.answered(actions),
            Told::Mark(Mark::Reset) => self.signed_in(actions),
        }
    }

    /// The offers do not say in place of what: of what the change that they
    /// answer asked, or of what the window was told before them.
    fn offered(&mut self, offers: Vec<Modifier>) {
        let asked = self.waiting.as_ref().and_then(|own| own.asked.front());
        let asked = match asked {
            Some(Guess::Change { item, old }) if self.register.find(*item).ok() == self.window => {
                Some(*old)
            }
            _ => None,
        };
        if let Some(roll) = self
            .window
            .and_then(|item| self.server.rolls.get_mut(&item))
            && let Some(old) = asked.or(roll.last)
        {
            roll.last = Some(old);
            roll.stage = Stage::Offered { old, offers };
        }
    }

    /// The oldest guess is done or refused, and the server's state is what
    /// the others are made on.
    fn answered(&mut self, actions: &mut Vec<Action>) {
        let Some(waiting) = &mut self.waiting else {
            return;
        };
        let Some(guess) = waiting.asked.pop_front() else {
            return;
        };
        let before = std::mem::replace(&mut waiting.base, self.server.clone());
        if let Guess::Buy { purchase, bought } = &guess {
            let mut came = self.server.came(purchase, &before).into_iter();
            for &id in bought {
                self.register.answer(id, came.next());
            }
        }
        if !self.server.did(&guess, &before, &self.register) {
            actions.push(Action::TakenBack(Ask::Guess(guess), Why::Refused));
        }
        // The character is told the ids that came before anything is asked
        // with them.
        self.show(actions);
        self.flush(actions);
    }

    /// No mark sent before is answered any more. The windows of
    /// modifications close: where each stands is asked anew.
    fn signed_in(&mut self, actions: &mut Vec<Action>) {
        actions.push(Action::Call(Call::Workshop(Workshop::AskRolls)));
        self.server.rolls.clear();
        self.window = None;
        let Some(waiting) = self.waiting.take() else {
            return;
        };
        let asked = waiting.asked.into_iter().map(Ask::Guess);
        for ask in asked.chain(waiting.held.iter().cloned()) {
            if let Ask::Guess(Guess::Buy { bought, .. }) = ask {
                for id in bought {
                    self.register.answer(id, None);
                }
            }
        }
        for ask in waiting.held {
            self.never(ask, Why::SignedIn, actions);
        }
    }

    // The player.

    fn used(&mut self, input: Input, actions: &mut Vec<Action>) {
        match input {
            Input::Move(moves) => {
                let ask = if self.may_show(&moves) {
                    Ask::Guess(Guess::Move(moves))
                } else {
                    Ask::Request(Request::Move(moves))
                };
                self.ask(ask, actions);
            }
            Input::Buy(purchase) => self.buy(purchase, actions),
            Input::Sell(sales) => {
                for sale in sales {
                    if sale.count > 0 && self.thing(sale.thing).is_some() {
                        self.ask(Ask::Guess(Guess::Sell(sale)), actions);
                    }
                }
            }
            Input::Change { item, old } => {
                let can = |roll: &Roll| roll.stage == Stage::Ready && self.affords(roll.cost);
                let has = |thing: Thing<'_>| {
                    let mut own = thing.owned.modifiers().iter();
                    own.any(|own| own.id == old)
                };
                if self.roll(item).is_some_and(can) && self.thing(item).is_some_and(has) {
                    self.ask(Ask::Guess(Guess::Change { item, old }), actions);
                }
            }
            Input::Choose { item, choice } => {
                if let Some(old) = self.offered_for(item, choice) {
                    self.ask(Ask::Guess(Guess::Choose { item, old, choice }), actions);
                }
            }
            Input::Upgrade { item, donor } => {
                if let (Some(owned), Some(other)) = (self.thing(item), self.thing(donor))
                    && owned.owned.upgrades_with(other.owned)
                    && let Some(cost) = self.upgrade_price(owned.owned.entry.grade)
                    && self.affords(cost)
                {
                    let guess = Guess::Upgrade { item, donor, cost };
                    self.ask(Ask::Guess(guess), actions);
                }
            }
            Input::RenameLoadout { loadout, name } => {
                let sent = GivenName::sent(name.as_ref());
                self.loadout_names.ask(loadout, name);
                let call = Kits::RenameLoadout {
                    loadout,
                    name: sent,
                };
                actions.push(Action::Call(Call::Kits(call)));
            }
            Input::Ask(request) => self.ask(Ask::Request(request), actions),
        }
    }

    /// Moves of things that are no stack, in the kit shown.
    fn may_show(&self, moves: &Moves) -> bool {
        let here = self.kit().is_some_and(|kit| kit.id == moves.kit);
        let single = |thing| {
            let thing = self.thing(thing);
            thing.is_some_and(|thing| thing.owned.units().is_none())
        };
        let mut steps = moves.steps.as_slice().iter();
        here && steps.all(|step| single(step.thing))
    }

    fn buy(&mut self, purchase: Purchase, actions: &mut Vec<Action>) {
        let pieces = match (purchase.entry.stacks(), purchase.to) {
            (true, Destination::Inventory) => purchase.count.min(1),
            (true, Destination::Slot(..)) => 0,
            (false, _) => purchase.count,
        };
        if pieces > 0 && self.affords(purchase.cost()) {
            let bought = (0..pieces).map(|_| self.register.buy()).collect();
            self.ask(Ask::Guess(Guess::Buy { purchase, bought }), actions);
        }
    }

    fn offered_for(&self, item: ThingId, choice: Choice) -> Option<ModifierId> {
        let Stage::Offered { old, offers } = &self.roll(item)?.stage else {
            return None;
        };
        let is_one = choice == Choice::Keep || (choice as usize) < offers.len();
        is_one.then_some(*old)
    }

    // What waits.

    /// The one way anything about the account's things goes out.
    fn ask(&mut self, ask: Ask, actions: &mut Vec<Action>) {
        if self.access == Access::Trying {
            actions.push(Action::TakenBack(ask, Why::Trying));
            return;
        }
        if let Ask::Request(Request::Rename { thing, name }) = &ask {
            self.names.ask(*thing, name.clone());
        }
        let waiting = self.waiting.get_or_insert_with(|| Waiting {
            base: self.server.clone(),
            asked: VecDeque::new(),
            held: VecDeque::new(),
        });
        waiting.held.push_back(ask);
        self.flush(actions);
    }

    /// Sends what was held back, in the order it was asked, up to the first
    /// that names a thing whose purchase is not answered.
    fn flush(&mut self, actions: &mut Vec<Action>) {
        while let Some(waiting) = &mut self.waiting {
            let Some(ask) = waiting.held.pop_front() else {
                if waiting.asked.is_empty() {
                    self.waiting = None;
                }
                return;
            };
            let call = match &ask {
                Ask::Request(request) => request.call(&self.register),
                Ask::Guess(guess) => {
                    let drawn = matches!(guess, Guess::Upgrade { .. }) && {
                        let before = waiting.asked(&self.register);
                        let mut after = before.clone();
                        after.guess(guess, &self.register);
                        after.did(guess, &before, &self.register)
                    };
                    guess.call(&self.register, drawn)
                }
            };
            match call {
                Ok(call) => {
                    actions.push(Action::Call(call));
                    if let Ask::Guess(guess) = ask {
                        actions.push(Action::Call(Call::Kits(Kits::Mark)));
                        actions.extend(guess.opens().iter().copied().map(Action::Lock));
                        waiting.asked.push_back(guess);
                    }
                }
                Err(Unnamed::Waits) => {
                    waiting.held.push_front(ask);
                    return;
                }
                Err(Unnamed::Never) => self.never(ask, Why::NotBought, actions),
            }
        }
    }

    fn never(&mut self, ask: Ask, why: Why, actions: &mut Vec<Action>) {
        if let Ask::Request(Request::Rename { thing, .. }) = &ask {
            self.names.forget(*thing);
        }
        actions.push(Action::TakenBack(ask, why));
    }

    fn show(&mut self, actions: &mut Vec<Action>) {
        let (known, waits) = match &self.waiting {
            None => (self.server.clone(), false),
            Some(waiting) => (waiting.all(&self.register), true),
        };
        let shown = Shown::new(
            known,
            self.uses.as_ref(),
            self.names.shown(|thing| self.register.now(thing)),
            self.loadout_names.shown(|loadout| loadout),
            waits,
        );
        let changes = shown.since(&self.shown);
        self.shown = shown;
        if changes.contains(&Change::Kit)
            && let Some(kit) = self.kit()
        {
            actions.push(Action::Call(Call::Kits(kit.told_character())));
        }
        actions.extend(changes.into_iter().map(Action::Changed));
    }

    // What the views read.

    /// `None` of what the account does not have. A thing bought a moment ago
    /// is found by either id once it has the server's.
    pub fn thing(&self, id: ThingId) -> Option<Thing<'_>> {
        self.shown.thing(self.register.now(id))
    }

    /// By their ids, what was bought a moment ago last.
    pub fn things(&self) -> impl Iterator<Item = Thing<'_>> {
        self.shown.things()
    }

    pub fn inventory(&self) -> &Inventory {
        &self.shown.inventory
    }

    /// The kit shown, `None` until the game tells one.
    pub fn kit(&self) -> Option<&Kit> {
        self.shown.kit.as_ref()
    }

    pub fn silver(&self) -> Option<Silver> {
        self.shown.silver
    }

    pub fn affords(&self, cost: Silver) -> bool {
        self.silver().is_some_and(|silver| silver >= cost)
    }

    /// Where the changes of an item's modifications stand. `None` closes
    /// their window: it has none that can be changed, or the server has not
    /// told of it since the sign-in.
    pub fn roll(&self, id: ThingId) -> Option<&Roll> {
        let item = self.register.find(id).ok()?;
        self.shown.rolls.get(&item)
    }

    /// Of an item of this grade, as the server takes it: one past the list
    /// costs as the last.
    pub fn upgrade_price(&self, grade: Grade) -> Option<Silver> {
        let prices = &self.upgrade_prices;
        prices
            .get(usize::from(grade.get()))
            .or(prices.last())
            .copied()
    }

    /// `None` for one the player has not named.
    pub fn loadout_name(&self, loadout: Loadout) -> Option<&GivenName> {
        self.shown.loadout_names.get(&loadout)
    }

    /// Whether something shown is not answered yet: the clock by the silver.
    pub fn waits(&self) -> bool {
        self.shown.waits
    }
}
