//! The reticle table: srp's `A9` (`docs/notes/reticle-choice.md`, "The build's contract";
//! `survarium::v026g::lobby::reticles`), parsed once into a typed [`Table`] kept for the process,
//! and the lobby window's side of it.
//!
//! - **The message.** The lobby sends it before every inventory (`89`): the lists of every scope
//!   type with lists, and the account's scope items' choices. It is taken at the lobby's
//!   dispatcher before its jump table (`lobby_client.dispatch`), whose `A9` case (0.26g's
//!   premium discount) never sees it, and replaces the table whole; a message that does not
//!   parse leaves it empty (one line in the patches' log), so nothing shows a choice the server
//!   did not send.
//! - **The window.** As the inventory comes, setup_inventory_data makes each item's AS3 object
//!   (`lobby_menu.inventory_item`): a scope item the table has gets the member `srp_reticle =
//!   {pattern, size, colour, brightness, patterns: [name], sizes: n, colours: [name]}`. A stepper
//!   calls `srp_set_reticle(item, pattern, size, colour, brightness)` (`lobby.callback`, after
//!   patch 207's own method): checked against the table, it is sent as `46 05 <kit> <item>
//!   <item> <value>` (the value `pattern | size << 8 | colour << 16 | brightness << 24 | 0x52 <<
//!   56`), and the server answers with `A9`, the inventory and the account, from which the
//!   movie redraws.
//! - **The drawing** (`draw`): [`drawn`], the fitted copy and its reticle.
//!
//! Model paths go into a pool that is never rewritten ([`NamePool`]), so a [`Drawn`]'s model is
//! a C string for the process whatever later messages bring. Nothing here changes what a match
//! computes or what a game writes into a world.

#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::vostok::log::{self, Piece};
use crate::vostok::names::NamePool;
use crate::vostok::parse::Reader;
use crate::vostok::scope_reticle::{InventoryItemObject, LobbyMessage, ReticleMember};
use crate::vostok::{
    Context, Flow, LobbyCall, Lock, NoExit, Reg, ReticleOnLobbyCallExit, ReticleOnLobbyMessageExit, Thread,
};

/// srp's lobby message of the scope reticles (0.26g's premium discount's id, which srp never
/// sends).
pub const MESSAGE_ID: u8 = 0xA9;
/// The lobby movie's method.
const METHOD: &[u8] = b"srp_set_reticle";
/// The most of each the table holds (the server's `survarium::v026g::reticles` limits).
pub const MAX_SCOPES: usize = 32;
pub const MAX_PATTERNS: usize = 16;
pub const MAX_SIZES: usize = 8;
pub const MAX_COLOURS: usize = 8;
pub const MAX_ITEMS: usize = 128;
const MAX_SECOND_SIGHTS: usize = 1024;
/// The longest name and model path, without the zero.
const NAME_LIMIT: usize = 23;
const MODEL_LIMIT: usize = 95;
/// The most model paths the process keeps.
const MAX_MODELS: usize = 64;
/// The marker in a `46 05` value's top byte that makes it a reticle ('R').
const VALUE_MARK: u8 = 0x52;

/// A reticle's brightness: 0 to 10 (0.69d0's), 6 the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Brightness(u8);

impl Brightness {
    pub const MAX: u8 = 10;
    pub const DEFAULT: Brightness = Brightness(6);

    pub fn new(value: u8) -> Option<Brightness> {
        (value <= Self::MAX).then_some(Brightness(value))
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// What the aimed view draws for an optic: its reticle model, the size's factor on it, the
/// colour's emission and the brightness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub model: &'static CStr,
    pub scale: f32,
    pub rgb: [f32; 3],
    pub brightness: Brightness,
}

/// At most `N` of `T`, in order.
#[derive(Clone, Copy)]
struct Bounded<T: Copy, const N: usize> {
    items: [T; N],
    len: usize,
}

impl<T: Copy, const N: usize> Bounded<T, N> {
    const fn new(fill: T) -> Self {
        Bounded { items: [fill; N], len: 0 }
    }

    fn push(&mut self, item: T) -> Option<()> {
        *self.items.get_mut(self.len)? = item;
        self.len += 1;
        Some(())
    }

    fn as_slice(&self) -> &[T] {
        self.items.get(..self.len).unwrap_or(&[])
    }

    fn clear(&mut self) {
        self.len = 0;
    }
}

/// A pattern's or a colour's name: 1 to 23 of `[a-z0-9_]`, kept with its zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Name {
    bytes: [u8; NAME_LIMIT + 1],
}

impl Name {
    const EMPTY: Name = Name { bytes: [0; NAME_LIMIT + 1] };

    fn parse(r: &mut Reader<'_>) -> Option<Name> {
        let len = usize::from(r.u8()?);
        let text = r.take(len)?;
        let fits = (1..=NAME_LIMIT).contains(&len)
            && text.iter().all(|&b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        if !fits {
            return None;
        }
        let mut name = Name::EMPTY;
        name.bytes[..len].copy_from_slice(text);
        Some(name)
    }

    fn as_c_str(&self) -> &CStr {
        CStr::from_bytes_until_nul(&self.bytes).unwrap_or(c"")
    }
}

#[derive(Clone, Copy)]
struct Pattern {
    name: Name,
    model: &'static CStr,
}

#[derive(Clone, Copy)]
struct Colour {
    name: Name,
    rgb: [f32; 3],
}

/// One scope type's lists, each 1 to its most.
#[derive(Clone, Copy)]
struct Lists {
    dict: u16,
    patterns: Bounded<Pattern, MAX_PATTERNS>,
    sizes: Bounded<f32, MAX_SIZES>,
    colours: Bounded<Colour, MAX_COLOURS>,
}

/// A choice the lists hold: each index in its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Choice {
    pattern: u8,
    size: u8,
    colour: u8,
    brightness: Brightness,
}

impl Choice {
    const DEFAULT: Choice = Choice { pattern: 0, size: 0, colour: 0, brightness: Brightness::DEFAULT };

    /// `(pattern, size, colour, brightness)` when `lists` hold it.
    fn of(lists: &Lists, numbers: [u32; 4]) -> Option<Choice> {
        let [pattern, size, colour, brightness] = numbers.map(|n| u8::try_from(n).ok());
        let (pattern, size, colour) = (pattern?, size?, colour?);
        let within = usize::from(pattern) < lists.patterns.len
            && usize::from(size) < lists.sizes.len
            && usize::from(colour) < lists.colours.len;
        within.then_some(())?;
        Some(Choice { pattern, size, colour, brightness: Brightness::new(brightness?)? })
    }

    fn stepped(self, lists: &Lists, step: Step) -> Option<Choice> {
        let mut choice = self;
        match step {
            Step::Pattern => choice.pattern = (choice.pattern + 1) % lists.patterns.len as u8,
            Step::PreviousPattern => {
                choice.pattern = choice.pattern.checked_sub(1).unwrap_or(lists.patterns.len as u8 - 1);
            }
            Step::Size => choice.size = (choice.size + 1) % lists.sizes.len as u8,
            Step::Colour => choice.colour = (choice.colour + 1) % lists.colours.len as u8,
            Step::Brighter => choice.brightness = Brightness::new(choice.brightness.get() + 1)?,
            Step::Dimmer => choice.brightness = Brightness::new(choice.brightness.get().checked_sub(1)?)?,
        }
        if choice == self {
            return None;
        }
        Some(choice)
    }

    fn numbers(self) -> [u8; 4] {
        [self.pattern, self.size, self.colour, self.brightness.0]
    }

    /// The `46 05` value that asks for it.
    fn value(self) -> u64 {
        u64::from_le_bytes([self.pattern, self.size, self.colour, self.brightness.0, 0, 0, 0, VALUE_MARK])
    }

    fn drawn(self, lists: &Lists) -> Option<Drawn> {
        let pattern = lists.patterns.as_slice().get(usize::from(self.pattern))?;
        Some(Drawn {
            model: pattern.model,
            scale: *lists.sizes.as_slice().get(usize::from(self.size))?,
            rgb: lists.colours.as_slice().get(usize::from(self.colour))?.rgb,
            brightness: self.brightness,
        })
    }
}

/// A scope item of the account and its choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Item {
    item: u32,
    dict: u16,
    choice: Choice,
    /// Present only for a copy adjusted during this match. The lobby
    /// and inventory always read the saved choice above.
    playing: Option<Choice>,
}

impl Item {
    fn in_play(&self) -> Choice {
        self.playing.unwrap_or(self.choice)
    }
}

/// Why a message left the table empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Malformed {
    /// It ends early, or has bytes after its last item.
    Length,
    /// A count past the table's room, or an empty list.
    Count,
    /// A name, a model, a size or a colour no data gives.
    Value,
    /// A scope's lists twice, an item twice, an item of a scope it does not list, or a choice its
    /// lists do not hold.
    Reference,
    /// The process keeps no more model paths.
    Models,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Pattern,
    PreviousPattern,
    Size,
    Colour,
    Brighter,
    Dimmer,
}

/// Which copy the local player sees. Only a resolved copy is editable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope {
    item: u32,
    dict: u16,
}

/// A named second sight in a packed kit has only a type. A9 supplies its ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fitted {
    Item(u32),
    SecondOf(u32),
}

/// The table: every scope type's lists and the account's scope items.
pub struct Table {
    lists: Bounded<Lists, MAX_SCOPES>,
    items: Bounded<Item, MAX_ITEMS>,
    seconds: Bounded<(u32, u32), MAX_SECOND_SIGHTS>,
}

const EMPTY_LISTS: Lists = Lists {
    dict: 0,
    patterns: Bounded::new(Pattern { name: Name::EMPTY, model: c"" }),
    sizes: Bounded::new(0.0),
    colours: Bounded::new(Colour { name: Name::EMPTY, rgb: [0.0; 3] }),
};

impl Table {
    pub const fn new() -> Table {
        Table {
            lists: Bounded::new(EMPTY_LISTS),
            seconds: Bounded::new((0, 0)),
            items: Bounded::new(Item { item: 0, dict: 0, choice: Choice::DEFAULT, playing: None }),
        }
    }

    fn lists(&self, dict: u16) -> Option<&Lists> {
        self.lists.as_slice().iter().find(|lists| lists.dict == dict)
    }

    fn item(&self, item: u32) -> Option<&Item> {
        self.items.as_slice().iter().find(|held| held.item == item)
    }

    /// The table of `body`, read in place: what it held is gone either way, and a body that does
    /// not parse leaves it empty.
    fn read(&mut self, body: Reader<'_>, models: &'static NamePool<MAX_MODELS, { MODEL_LIMIT + 1 }>) -> Result<(), Malformed> {
        let read = self.read_all(body, models);
        if read.is_err() {
            self.lists.clear();
            self.items.clear();
            self.seconds.clear();
        }
        read
    }

    fn read_all(&mut self, mut r: Reader<'_>, models: &'static NamePool<MAX_MODELS, { MODEL_LIMIT + 1 }>) -> Result<(), Malformed> {
        use Malformed::{Count, Length, Reference, Value};
        // An inventory refresh can arrive between lives. Carry forward
        // only edits to the same copy that still fit its current lists.
        let previous = self.items;
        self.lists.clear();
        self.items.clear();
        self.seconds.clear();
        let scopes = usize::from(r.u8().ok_or(Length)?);
        if scopes > MAX_SCOPES {
            return Err(Count);
        }
        for _ in 0..scopes {
            let mut lists = EMPTY_LISTS;
            lists.dict = r.u16().ok_or(Length)?;
            if self.lists(lists.dict).is_some() {
                return Err(Reference);
            }
            for _ in 0..count(&mut r, MAX_PATTERNS)? {
                let name = Name::parse(&mut r).ok_or(Value)?;
                let len = usize::from(r.u8().ok_or(Length)?);
                let path = r.take(len).ok_or(Length)?;
                if !(1..=MODEL_LIMIT).contains(&len) || !path.iter().all(u8::is_ascii_graphic) {
                    return Err(Value);
                }
                let model = models.intern(path).ok_or(Malformed::Models)?;
                lists.patterns.push(Pattern { name, model }).ok_or(Count)?;
            }
            for _ in 0..count(&mut r, MAX_SIZES)? {
                let size = r.f32().ok_or(Length)?;
                if !(size.is_finite() && size > 0.0 && size <= 16.0) {
                    return Err(Value);
                }
                lists.sizes.push(size).ok_or(Count)?;
            }
            for _ in 0..count(&mut r, MAX_COLOURS)? {
                let name = Name::parse(&mut r).ok_or(Value)?;
                let rgb = [r.f32().ok_or(Length)?, r.f32().ok_or(Length)?, r.f32().ok_or(Length)?];
                if !rgb.iter().all(|c| c.is_finite() && (0.0..=16.0).contains(c)) {
                    return Err(Value);
                }
                lists.colours.push(Colour { name, rgb }).ok_or(Count)?;
            }
            self.lists.push(lists).ok_or(Count)?;
        }
        let items = usize::from(r.u16().ok_or(Length)?);
        if items > MAX_ITEMS {
            return Err(Count);
        }
        for _ in 0..items {
            let (item, dict) = (r.u32().ok_or(Length)?, r.u16().ok_or(Length)?);
            let numbers = [r.u8(), r.u8(), r.u8(), r.u8()].map(|n| n.map(u32::from));
            let [Some(pattern), Some(size), Some(colour), Some(brightness)] = numbers else { return Err(Length) };
            let lists = self.lists(dict).ok_or(Reference)?;
            let choice = Choice::of(lists, [pattern, size, colour, brightness]).ok_or(Reference)?;
            if self.item(item).is_some() {
                return Err(Reference);
            }
            let playing = previous.as_slice().iter().find(|old| old.item == item && old.dict == dict)
                .and_then(|old| old.playing).filter(|edit| edit.drawn(lists).is_some());
            self.items.push(Item { item, dict, choice, playing }).ok_or(Count)?;
        }
        let seconds = usize::from(r.u16().ok_or(Length)?);
        if seconds > MAX_SECOND_SIGHTS {
            return Err(Count);
        }
        for _ in 0..seconds {
            let (weapon, sight) = (r.u32().ok_or(Length)?, r.u32().ok_or(Length)?);
            if weapon == 0 || sight == 0 || self.item(sight).is_none() || self.second(weapon).is_some() {
                return Err(Reference);
            }
            self.seconds.push((weapon, sight)).ok_or(Count)?;
        }
        if !r.is_empty() {
            return Err(Length);
        }
        Ok(())
    }

    fn second(&self, weapon: u32) -> Option<u32> {
        self.seconds.as_slice().iter().find(|pair| pair.0 == weapon).map(|pair| pair.1)
    }

    fn resolve(&self, dict: u16, fitted: Option<Fitted>) -> Option<Scope> {
        let item = match fitted? {
            Fitted::Item(item) => item,
            Fitted::SecondOf(weapon) => self.second(weapon)?,
        };
        self.item(item).filter(|held| held.dict == dict).map(|_| Scope { item, dict })
    }

    fn finish_match(&mut self) {
        for item in &mut self.items.items[..self.items.len] {
            item.playing = None;
        }
    }

    /// The equipped copy owns its edit across deaths and changes of kit.
    fn step(&mut self, scope: Scope, step: Step) -> Option<Choice> {
        let held = *self.item(scope.item).filter(|item| item.dict == scope.dict)?;
        let lists = self.lists(scope.dict)?;
        let choice = held.in_play().stepped(lists, step)?;
        let item = self.items.items[..self.items.len].iter_mut().find(|row| row.item == held.item)?;
        item.playing = (choice != item.choice).then_some(choice);
        Some(choice)
    }

    /// Unknown or unowned copies draw the default without an edit target.
    fn drawn(&self, dict: u16, fitted: Option<Fitted>) -> Option<(Drawn, Option<Scope>)> {
        let lists = self.lists(dict)?;
        let scope = self.resolve(dict, fitted);
        let choice = scope.and_then(|scope| self.item(scope.item)).map_or(Choice::DEFAULT, Item::in_play);
        Some((choice.drawn(lists)?, scope))
    }

    /// The `46 05` value of item `item`'s choice `numbers`, when the table has the item and its
    /// lists hold the choice.
    fn request(&self, item: u32, numbers: [u32; 4]) -> Option<u64> {
        let held = self.item(item)?;
        Choice::of(self.lists(held.dict)?, numbers).map(Choice::value)
    }
}

impl Default for Table {
    fn default() -> Self {
        Self::new()
    }
}

/// A list's count: 1 to `most`.
fn count(r: &mut Reader<'_>, most: usize) -> Result<usize, Malformed> {
    let n = usize::from(r.u8().ok_or(Malformed::Length)?);
    if n == 0 || n > most {
        return Err(Malformed::Count);
    }
    Ok(n)
}

/// The table for the process: the lobby's thread writes it, the drawing reads it (on whichever
/// thread draws).
static TABLE: Lock<Table> = Lock::new(Table::new());
/// The model paths of every message the process read.
static MODELS: NamePool<MAX_MODELS, { MODEL_LIMIT + 1 }> = NamePool::new();

/// A packed second slot names its model. The saved table identifies the copy.
pub(super) fn second(thread: &Thread, weapon: u32) -> Option<u32> {
    TABLE.with(thread, |table| table.second(weapon))
}

/// Resolve the visual and the editable item against one account snapshot.
pub fn drawn(thread: &Thread, dict: u16, fitted: Option<Fitted>) -> Option<(Drawn, Option<Scope>)> {
    TABLE.with(thread, |table| table.drawn(dict, fitted))
}

/// lobby_client::on_message_received before its jump table: srp's `A9` read into the table and
/// taken (the table's own case would read it as the premium discount); every other id to the
/// game.
pub fn on_lobby_message(ctx: &mut Context<'_>) -> Flow<ReticleOnLobbyMessageExit> {
    let Some(message) = LobbyMessage::at(ctx) else { return Flow::Continue };
    if message.id() != MESSAGE_ID {
        return Flow::Continue;
    }
    let mut body = message.body();
    if body.u8() == Some(weapon_pickup::reticle::LIVE) {
        super::live::receive(ctx.thread(), body);
        return Flow::Exit(ReticleOnLobbyMessageExit::Done);
    }
    super::preview::acknowledge(ctx.thread());
    let read = TABLE.with(ctx.thread(), |table| table.read(message.body(), &MODELS));
    if let Err(why) = read {
        let why = match why {
            Malformed::Length => "its length",
            Malformed::Count => "a count",
            Malformed::Value => "a name, model, size or colour",
            Malformed::Reference => "a scope or an item named wrongly",
            Malformed::Models => "no room for its models",
        };
        log::refusal(ctx.thread(), &[Piece::Text("reticle: srp's A9 not read ("), Piece::Text(why),
                                     Piece::Text("): no scope shows a choice")]);
    }
    Flow::Exit(ReticleOnLobbyMessageExit::Done)
}

/// setup_inventory_data with an item's AS3 object filled: a scope item of the table gets its
/// `srp_reticle`. The item and its lists are copied out of the table first, so the movie is called
/// with the table's lock free.
pub fn on_inventory_item(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(object) = InventoryItemObject::at(ctx) else { return Flow::Continue };
    let item = object.item_id();
    if let Some(sight) = second(ctx.thread(), item) {
        object.give_second_sight(sight);
    }
    let found = TABLE.with(ctx.thread(), |table| {
        let held = *table.item(item).filter(|held| held.dict == object.dict())?;
        Some((held, *table.lists(held.dict)?, table.items.as_slice().first()?.item == item))
    });
    if let Some((held, lists, first)) = found {
        if !lists.with_member(held.choice, |member| object.give_reticle(member)) {
            log::refusal(ctx.thread(), &[Piece::Text("reticle: scope item "), Piece::Dec(item),
                                         Piece::Text("'s srp_reticle not set (no AS3 object)")]);
        }
        if first {
            give_offers(ctx.thread(), &object);
        }
    }
    Flow::Continue
}

/// Deliver each unowned model once per inventory. The movie intersects these
/// with its unlocked silver offers. Never hold the game lock across GFx calls.
fn give_offers(thread: &Thread, object: &InventoryItemObject<'_>) {
    let mut offers = None;
    for i in 0..MAX_SCOPES {
        let Some((lists, owned)) = TABLE.with(thread, |table| {
            let lists = table.lists.as_slice().get(i)?;
            Some((*lists, table.items.as_slice().iter().any(|item| item.dict == lists.dict)))
        }) else { break };
        if owned {
            continue;
        }
        if offers.is_none() {
            offers = object.offers();
        }
        let Some(array) = offers.as_mut() else { break };
        if !lists.with_member(Choice::DEFAULT, |member| array.add(lists.dict, member)) {
            break;
        }
    }
}

impl Lists {
    fn with_member(&self, choice: Choice, send: impl FnOnce(&ReticleMember<'_>) -> bool) -> bool {
        let mut patterns = [c""; MAX_PATTERNS];
        for (place, pattern) in patterns.iter_mut().zip(self.patterns.as_slice()) {
            *place = pattern.name.as_c_str();
        }
        let mut colours = [c""; MAX_COLOURS];
        for (place, colour) in colours.iter_mut().zip(self.colours.as_slice()) {
            *place = colour.name.as_c_str();
        }
        let member = ReticleMember {
            pattern: u32::from(choice.pattern),
            size: u32::from(choice.size),
            colour: u32::from(choice.colour),
            brightness: u32::from(choice.brightness.get()),
            patterns: &patterns[..self.patterns.len],
            sizes: self.sizes.len as u32,
            colours: &colours[..self.colours.len],
        };
        send(&member)
    }
}

/// Both a match teardown and returning to the lobby end the temporary edits.
pub fn on_match_close(ctx: &mut Context<'_>) -> Flow<NoExit> {
    super::live::clear(ctx.thread());
    TABLE.with(ctx.thread(), Table::finish_match);
    Flow::Continue
}

/// A bound reticle action edits the selected sight in first person, including at the hip.
/// Hold bindings run first. The six actions have no world input bits.
pub fn on_key(ctx: &mut Context<'_>) -> Flow<NoExit> {
    use crate::vostok::{Action, KeyAction, KeyboardAction};

    let Some(mut key) = KeyAction::at(ctx) else { return Flow::Continue };
    if key.kind() != KeyboardAction::Down {
        return Flow::Continue;
    }
    let step = match key.action() {
        Action::RETICLE_NEXT => Step::Pattern,
        Action::RETICLE_PREVIOUS => Step::PreviousPattern,
        Action::RETICLE_SIZE => Step::Size,
        Action::RETICLE_COLOUR => Step::Colour,
        Action::RETICLE_BRIGHTER => Step::Brighter,
        Action::RETICLE_DIMMER => Step::Dimmer,
        _ => return Flow::Continue,
    };
    if let Some(weapon) = key.handler().live_held_weapon()
        && let Some(scope) = super::draw::selected(ctx.thread(), weapon)
    {
        match scope {
            super::live::Target::Own(scope) => {
                TABLE.with(ctx.thread(), |table| table.step(scope, step));
            }
            super::live::Target::Borrowed(target) => super::live::step(ctx.thread(), target, step),
        }
        // Publish the last press even if the next step is a death.
        if super::live::held(ctx.thread(), weapon).is_some()
            && let Some(client) = key.handler().game_world().and_then(|world| world.network_client())
            && let (Some(seed), Some(local)) = (client.match_id(), client.local_player())
        {
            super::live::publish(&client, &local, seed.get());
        }
    }
    Flow::Continue
}

/// Only known, fitted items can supply an owned mark.
pub(super) fn owned(thread: &Thread, dict: u16, fitted: Fitted) -> Option<[u8; 4]> {
    TABLE.with(thread, |table| {
        let scope = table.resolve(dict, Some(fitted))?;
        Some(table.item(scope.item)?.in_play().numbers())
    })
}

pub(super) fn shared(thread: &Thread, dict: u16, numbers: Option<[u8; 4]>) -> Option<Drawn> {
    TABLE.with(thread, |table| {
        let lists = table.lists(dict)?;
        let choice = match numbers {
            Some(values) => Choice::of(lists, values.map(u32::from))?,
            None => Choice::DEFAULT,
        };
        choice.drawn(lists)
    })
}

pub(super) fn borrowed_step(thread: &Thread, dict: u16, numbers: Option<[u8; 4]>, step: Step) -> Option<[u8; 4]> {
    TABLE.with(thread, |table| {
        let lists = table.lists(dict)?;
        let choice = match numbers {
            Some(values) => Choice::of(lists, values.map(u32::from))?,
            None => Choice::DEFAULT,
        };
        Some(choice.stepped(lists, step)?.numbers())
    })
}

/// A shop preview has no inventory ID. Only a choice from this model's lists can be drawn.
pub(super) fn offer(thread: &Thread, dict: u16, numbers: [u32; 4]) -> Option<Drawn> {
    TABLE.with(thread, |table| {
        let lists = table.lists(dict)?;
        Choice::of(lists, numbers)?.drawn(lists)
    })
}

/// An owned preview uses the item's validated choices.
pub(super) fn inspection(thread: &Thread, item: u32, prediction: Option<[u32; 4]>) -> Option<(u16, Drawn)> {
    TABLE.with(thread, |table| {
        let held = table.item(item)?;
        let lists = table.lists(held.dict)?;
        let choice = prediction.and_then(|values| Choice::of(lists, values)).unwrap_or(held.choice);
        Some((held.dict, choice.drawn(lists)?))
    })
}

/// lobby_menu::scaleform_callback's start: `srp_set_reticle(item, pattern, size, colour,
/// brightness)` sent as `46 05` when the table holds it; every other method to the game.
pub fn on_lobby_call(ctx: &mut Context<'_>) -> Flow<ReticleOnLobbyCallExit> {
    {
        let Some(call) = LobbyCall::at(ctx) else { return Flow::Continue };
        if super::preview::input(&call) {
            ctx.set_reg(Reg::Eax, 1);
            return Flow::Exit(ReticleOnLobbyCallExit::Done);
        }
        if call.method().to_bytes() != METHOD {
            return Flow::Continue;
        }
        let item = call.uint_argument(0);
        let numbers = [1, 2, 3, 4].map(|index| call.uint_argument(index));
        let sent = (|| {
            let (item, [Some(p), Some(s), Some(c), Some(b)]) = (item?, numbers) else { return None };
            let value = TABLE.with(call.thread(), |table| table.request(item, [p, s, c, b]))?;
            let inventory = call.inventory()?;
            inventory.item(item)?;
            super::preview::predict(call.thread(), item, [p, s, c, b]);
            inventory.send_reticle(item, value);
            Some(())
        })();
        if sent.is_none() {
            log::refusal(call.thread(), &[Piece::Text("reticle: srp_set_reticle("), Piece::Dec(item.unwrap_or(0)),
                                          Piece::Text(", ...): no scope item of the table holds it, nothing sent")]);
        }
    }
    // the menu's own handlers answer al 1, handled (GFx's caller drops it)
    ctx.set_reg(Reg::Eax, 1);
    Flow::Exit(ReticleOnLobbyCallExit::Done)
}

#[cfg(test)]
mod tests {
    use super::*;

    static POOL: NamePool<MAX_MODELS, { MODEL_LIMIT + 1 }> = NamePool::new();

    const COBRA: u16 = 2108;
    const NCSTAR: u16 = 2113;

    /// A message as the server writes it (`survarium::v026g::lobby::reticles`).
    struct Message(Vec<u8>);

    impl Message {
        fn new(scopes: u8) -> Message {
            Message(vec![scopes])
        }
        fn str(mut self, text: &str) -> Message {
            self.0.push(text.len() as u8);
            self.0.extend(text.as_bytes());
            self
        }
        fn scope(mut self, dict: u16, patterns: &[&str], sizes: &[f32], colours: &[(&str, [f32; 3])]) -> Message {
            self.0.extend(dict.to_le_bytes());
            self.0.push(patterns.len() as u8);
            for pattern in patterns {
                self = self.str(pattern).str(&format!("weapons/reticles_069/{pattern}"));
            }
            self.0.push(sizes.len() as u8);
            for size in sizes {
                self.0.extend(size.to_le_bytes());
            }
            self.0.push(colours.len() as u8);
            for (name, rgb) in colours {
                self = self.str(name);
                for c in rgb {
                    self.0.extend(c.to_le_bytes());
                }
            }
            self
        }
        fn items(mut self, items: &[(u32, u16, [u8; 4])]) -> Vec<u8> {
            self.0.extend((items.len() as u16).to_le_bytes());
            for (item, dict, numbers) in items {
                self.0.extend(item.to_le_bytes());
                self.0.extend(dict.to_le_bytes());
                self.0.extend(numbers);
            }
            self.0.extend(0u16.to_le_bytes());
            self.0
        }
    }

    const RED: (&str, [f32; 3]) = ("red", [1.0, 0.0, 0.0]);
    const GREEN: (&str, [f32; 3]) = ("green", [0.0, 1.0, 0.0]);
    const SIZES: [f32; 4] = [1.0, 0.75, 0.5, 0.35];

    fn two_scopes(items: &[(u32, u16, [u8; 4])]) -> Vec<u8> {
        Message::new(2)
            .scope(COBRA, &["dot", "cobra_cross"], &SIZES, &[RED, GREEN])
            .scope(NCSTAR, &["dot", "ncstar_bullseye", "ncstar_starburst"], &SIZES, &[RED, GREEN, ("blue", [0.0, 0.0, 1.0])])
            .items(items)
    }

    fn table_of(bytes: &[u8]) -> (Table, Result<(), Malformed>) {
        let mut table = Table::new();
        let read = table.read(Reader::new(bytes), &POOL);
        (table, read)
    }

    #[test]
    fn a_message_is_read_into_the_table_and_drawn_by_dict() {
        let bytes = two_scopes(&[(70, COBRA, [1, 2, 1, 9]), (40, NCSTAR, [2, 0, 2, 0]), (41, NCSTAR, [1, 1, 0, 10])]);
        let (table, read) = table_of(&bytes);
        assert_eq!(read, Ok(()));
        let (cobra, _) = table.drawn(COBRA, Some(Fitted::Item(70))).unwrap();
        assert_eq!(cobra.model.to_bytes(), b"weapons/reticles_069/cobra_cross");
        assert_eq!((cobra.scale, cobra.rgb, cobra.brightness.get()), (0.5, [0.0, 1.0, 0.0], 9));
        let (ncstar, _) = table.drawn(NCSTAR, Some(Fitted::Item(40))).unwrap();
        assert_eq!(ncstar.model.to_bytes(), b"weapons/reticles_069/ncstar_starburst");
        assert_eq!((ncstar.rgb, ncstar.brightness.get()), ([0.0, 0.0, 1.0], 0));
        // The same path is one C string for the process.
        let (again, _) = table_of(&bytes).0.drawn(COBRA, Some(Fitted::Item(70))).unwrap();
        assert!(core::ptr::eq(again.model, cobra.model));
        // A scope with no lists draws as it is.
        assert_eq!(table.drawn(2101, None), None);
    }

    #[test]
    fn two_copies_of_one_model_are_independent_in_either_slot() {
        let mut bytes = two_scopes(&[(40, NCSTAR, [1, 0, 1, 6]), (41, NCSTAR, [2, 1, 2, 4])]);
        let end = bytes.len() - 2;
        bytes.truncate(end);
        bytes.extend([1, 0, 50, 0, 0, 0, 41, 0, 0, 0]);
        let (mut table, read) = table_of(&bytes);
        assert_eq!(read, Ok(()));
        let (first, _) = table.drawn(NCSTAR, Some(Fitted::Item(40))).unwrap();
        let other = table.drawn(NCSTAR, Some(Fitted::Item(41))).unwrap();
        assert_ne!(first, other.0);
        assert_eq!(table.drawn(NCSTAR, Some(Fitted::SecondOf(50))), Some(other));
        let changed = table.step(other.1.unwrap(), Step::Brighter).unwrap();
        assert_eq!(table.item(41).unwrap().in_play(), changed);
        assert_eq!(table.item(40).unwrap().choice.brightness.get(), 6);
        for unknown in [None, Some(Fitted::Item(42)), Some(Fitted::SecondOf(51))] {
            let (default, target) = table.drawn(NCSTAR, unknown).unwrap();
            assert_eq!(target, None);
            assert_eq!(default.model.to_bytes(), b"weapons/reticles_069/dot");
        }
        bytes[end] = 2;
        bytes.extend([50, 0, 0, 0, 40, 0, 0, 0]);
        assert_eq!(table.read(Reader::new(&bytes), &POOL), Err(Malformed::Reference));
        assert_eq!(table.second(50), None);
        bytes[end + 10] = 51;
        bytes[end + 14] = 42;
        assert_eq!(table_of(&bytes).1, Err(Malformed::Reference));
    }

    #[test]
    fn pattern_size_and_colour_cycle_without_changing_brightness() {
        let (mut table, _) = table_of(&two_scopes(&[(41, NCSTAR, [1, 0, 0, 9]), (40, NCSTAR, [2, 3, 2, 7])]));
        let scope = table.resolve(NCSTAR, Some(Fitted::Item(40))).unwrap();
        assert_eq!(table.step(Scope { item: 40, dict: COBRA }, Step::Pattern), None);
        for (step, expected) in [
            (Step::Pattern, [0, 3, 2]),
            (Step::PreviousPattern, [2, 3, 2]),
            (Step::PreviousPattern, [1, 3, 2]),
            (Step::Pattern, [2, 3, 2]),
            (Step::Pattern, [0, 3, 2]),
            (Step::Size, [0, 0, 2]),
            (Step::Colour, [0, 0, 0]),
            (Step::Pattern, [1, 0, 0]),
            (Step::Size, [1, 1, 0]),
            (Step::Colour, [1, 1, 1]),
        ] {
            let choice = table.step(scope, step).unwrap();
            assert_eq!([choice.pattern, choice.size, choice.colour], expected);
            assert_eq!(choice.brightness.get(), 7);
        }
        assert_eq!(table.item(41).unwrap().choice.brightness.get(), 9);
        assert_eq!(table.drawn(NCSTAR, Some(Fitted::Item(40))).unwrap().0.brightness.get(), 7);
    }

    #[test]
    fn match_edits_follow_the_copy_across_refreshes_but_leave_the_lobby_choice_alone() {
        let bytes = two_scopes(&[(41, NCSTAR, [1, 0, 0, 9]), (40, NCSTAR, [2, 3, 2, 7])]);
        let (mut table, _) = table_of(&bytes);
        let scope = table.resolve(NCSTAR, Some(Fitted::Item(40))).unwrap();
        let saved = table.item(40).unwrap().choice;
        for step in [Step::Pattern, Step::Size, Step::Colour, Step::Dimmer] {
            table.step(scope, step).unwrap();
        }
        let edited = table.item(40).unwrap().in_play();
        assert_eq!(edited, Choice::DEFAULT);
        assert_eq!(table.item(40).unwrap().choice, saved);
        let before = table.drawn(NCSTAR, Some(Fitted::Item(40)));
        table.read(Reader::new(&bytes), &POOL).unwrap();
        assert_eq!(table.drawn(NCSTAR, Some(Fitted::Item(40))), before);
        assert_eq!(table.item(41).unwrap().playing, None);
        table.finish_match();
        assert_eq!(table.item(40).unwrap().in_play(), saved);
        assert_ne!(before, table.drawn(NCSTAR, Some(Fitted::Item(40))));
        table.step(scope, Step::Brighter).unwrap();
        table.read(Reader::new(&two_scopes(&[])), &POOL).unwrap();
        table.read(Reader::new(&bytes), &POOL).unwrap();
        assert_eq!(table.item(40).unwrap().in_play(), saved);
    }

    #[test]
    fn brightness_steps_both_ways_and_stops_at_each_limit() {
        let (mut table, _) = table_of(&two_scopes(&[(41, NCSTAR, [1, 0, 0, 9]), (40, NCSTAR, [0, 3, 2, 0])]));
        let scope = table.resolve(NCSTAR, Some(Fitted::Item(40))).unwrap();
        assert_eq!(table.step(scope, Step::Dimmer), None);
        for b in 1..=10 {
            assert_eq!(table.step(scope, Step::Brighter).unwrap().brightness.get(), b);
        }
        assert_eq!(table.step(scope, Step::Brighter), None);
        assert_eq!(table.drawn(NCSTAR, Some(Fitted::Item(40))).unwrap().0.brightness.get(), 10);
        for b in (0..10).rev() {
            assert_eq!(table.step(scope, Step::Dimmer).unwrap().brightness.get(), b);
        }
        assert_eq!(table.step(scope, Step::Dimmer), None);
        assert_eq!(table.item(40).unwrap().choice.brightness.get(), 0);
        assert_eq!(table.item(41).unwrap().choice.brightness.get(), 9);
    }

    #[test]
    fn a_scope_the_account_lacks_draws_its_default() {
        let (table, read) = table_of(&two_scopes(&[]));
        assert_eq!(read, Ok(()));
        let (cobra, _) = table.drawn(COBRA, None).unwrap();
        assert_eq!(cobra.model.to_bytes(), b"weapons/reticles_069/dot");
        assert_eq!((cobra.scale, cobra.rgb, cobra.brightness), (1.0, [1.0, 0.0, 0.0], Brightness::DEFAULT));
    }

    #[test]
    fn a_request_is_held_to_the_items_lists() {
        let (table, _) = table_of(&two_scopes(&[(70, COBRA, [0, 0, 0, 6])]));
        assert_eq!(table.request(70, [1, 3, 1, 10]), Some(0x5200_0000_0A01_0301));
        assert_eq!(table.request(70, [2, 0, 0, 6]), None);
        assert_eq!(table.request(70, [0, 4, 0, 6]), None);
        assert_eq!(table.request(70, [0, 0, 2, 6]), None);
        assert_eq!(table.request(70, [0, 0, 0, 11]), None);
        assert_eq!(table.request(70, [256, 0, 0, 6]), None);
        assert_eq!(table.request(71, [0, 0, 0, 6]), None);
    }

    #[test]
    fn a_message_that_does_not_parse_leaves_the_table_empty() {
        let good = two_scopes(&[(70, COBRA, [1, 0, 0, 6])]);
        let mut table = Table::new();
        assert_eq!(table.read(Reader::new(&good), &POOL), Ok(()));
        let refused = |bytes: &[u8], why: Malformed| {
            let mut table = Table::new();
            assert_eq!(table.read(Reader::new(&good), &POOL), Ok(()));
            assert_eq!(table.read(Reader::new(bytes), &POOL), Err(why));
            assert_eq!(table.drawn(COBRA, None), None);
            assert!(table.item(70).is_none());
        };
        refused(&good[..good.len() - 1], Malformed::Length);
        refused(&[good.as_slice(), &[0]].concat(), Malformed::Length);
        refused(&two_scopes(&[(70, COBRA, [2, 0, 0, 6])]), Malformed::Reference);
        refused(&two_scopes(&[(70, COBRA, [0, 0, 0, 11])]), Malformed::Reference);
        refused(&two_scopes(&[(70, 2101, [0, 0, 0, 6])]), Malformed::Reference);
        refused(&two_scopes(&[(70, COBRA, [0, 0, 0, 6]), (70, COBRA, [0, 0, 0, 6])]), Malformed::Reference);
        refused(&Message::new(2).scope(COBRA, &["dot"], &SIZES, &[RED]).scope(COBRA, &["dot"], &SIZES, &[RED]).items(&[]),
                Malformed::Reference);
        refused(&Message::new(1).scope(COBRA, &["Dot"], &SIZES, &[RED]).items(&[]), Malformed::Value);
        refused(&Message::new(1).scope(COBRA, &["dot"], &[0.0], &[RED]).items(&[]), Malformed::Value);
        refused(&Message::new(1).scope(COBRA, &["dot"], &[f32::NAN], &[RED]).items(&[]), Malformed::Value);
        refused(&Message::new(1).scope(COBRA, &["dot"], &SIZES, &[("red", [-1.0, 0.0, 0.0])]).items(&[]), Malformed::Value);
        refused(&Message::new(1).scope(COBRA, &[], &SIZES, &[RED]).items(&[]), Malformed::Count);
        refused(&Message::new(MAX_SCOPES as u8 + 1).items(&[]), Malformed::Count);
        let seventeen: Vec<String> = (0..17).map(|i| format!("p{i}")).collect();
        let seventeen: Vec<&str> = seventeen.iter().map(String::as_str).collect();
        refused(&Message::new(1).scope(COBRA, &seventeen, &SIZES, &[RED]).items(&[]), Malformed::Count);
        // None at all: an empty table.
        let (empty, read) = table_of(&[0, 0, 0, 0, 0]);
        assert_eq!(read, Ok(()));
        assert_eq!(empty.drawn(COBRA, None), None);
    }

    #[test]
    fn a_choice_is_its_server_value() {
        let choice = Choice { pattern: 1, size: 2, colour: 3, brightness: Brightness(4) };
        assert_eq!(choice.value(), 0x5200_0000_0403_0201);
        assert_eq!(Brightness::new(10), Some(Brightness(10)));
        assert_eq!(Brightness::new(11), None);
    }
}
