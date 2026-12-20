//! Patch 418: the shooting range's sandbox weapon on the lobby's workbench (client_patch.md
//! section 3.156). The lobby movie's sandbox (a mode of its workshop window) builds a weapon the
//! account need not own, with any attachments; it asks the exe to show that build on the
//! workbench, as the workshop shows an owned weapon:
//!
//! - `srp_range_preview(weapon, scope, muzzle, grip, second sight, side, parts mask, owned item)`
//!   when the sandbox opens and after each change; `srp_range_preview_exit()` when it closes.
//!   The arguments are parsed and checked whole ([`Request`], [`build`]) before anything is
//!   written; a call that fails any check does nothing (one line in the patches' log).
//! - The build is shown the way the stash shows a weapon no kit holds (patch 32 grown,
//!   weapon_stash_026g.asm): the game's own start_item_upgrade for an item id no inventory holds
//!   ([`SANDBOX_ITEM`]), patch 32 and 48's finds asking `on_find` for it, which answers with
//!   patch 32's scratch (the account's profile, the build in the chosen kit's hands). The one
//!   step of the start that needs the item in the inventory, place_decal_markers, is the
//!   markers' cave's (range_bench_026g.asm).
//! - While the sandbox is open the workshop's own calls that change the account (the decal
//!   editor, an upgrade dropped or taken off, a second sight's side, a scope's reticle) do
//!   nothing; a real window the movie opens, the stock end of a window and the lobby leaving for
//!   a match close it.
//!
//! The account's profile and its inventory are only read. Nothing a match computes changes.
#![forbid(unsafe_code)]

use weapon_kit::{Logical, Malformed, Side, Slot};
use weapon_modules::Kind;

use crate::part_sets::{MAX_CHOICES, Parts, Sets};
use crate::vostok::log::{self, Piece};
use crate::vostok::range_bench::{NotShown, Owned, Sandbox, SandboxFind, Shown, Window};
use crate::vostok::{Context, Flow, GameCell, LobbyCall, NoExit, RangeBenchOnLobbyCallExit, Reg, Thread};

pub use crate::vostok::range_bench::SANDBOX_ITEM;

const PREVIEW: &[u8] = b"srp_range_preview";
const PREVIEW_EXIT: &[u8] = b"srp_range_preview_exit";
/// The movie's own start and end of an upgrade window.
const STOCK_START: &[u8] = b"start_item_upgrade";
const STOCK_EXIT: &[u8] = b"exit_item_upgrade";
/// The workshop's calls that change the account: none of them while the sandbox is open.
const SWALLOWED: [&[u8]; 6] = [
    b"start_decal_edit",
    b"cancel_decal_edit",
    b"relocate_upgrade_item",
    b"drop_upgrade_item",
    b"srp_set_upgrade_value",
    b"srp_set_reticle",
];
/// The modifier vector's room (an item record's eight inline modifiers).
const MODIFIERS: usize = 8;
/// The attachments' slots, in the request's order.
const ATTACHED: [(Slot, Kind); 4] =
    [(Slot::Scope, Kind::Scope), (Slot::Muzzle, Kind::Muzzle), (Slot::Grip, Kind::Grip), (Slot::SecondSight, Kind::SecondSight)];
/// The record id of the sandbox's attachment in a slot (the slot's byte added): none an item
/// has. A record's id names its upgrade item; nothing the character is made from looks it up.
const ATTACHMENT_ITEM: u32 = SANDBOX_ITEM + 0x10;

/// `srp_range_preview`'s arguments, parsed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    gun: u16,
    /// Scope, muzzle device, grip, second sight: a dict id each, None for none.
    attached: [Option<u16>; 4],
    side: Side,
    /// The parts mask: bit i the i-th of the gun's parts, in their dict ids' order.
    parts: u32,
    owned: Option<u32>,
}

impl Request {
    /// The eight arguments, each a whole number (None: missing or not one).
    pub fn parse(arguments: [Option<u32>; 8]) -> Option<Request> {
        let [gun, scope, muzzle, grip, second, side, parts, owned] = arguments;
        let dict = |n: Option<u32>| u16::try_from(n?).ok();
        let gun = dict(gun).filter(|gun| *gun != 0)?;
        let mut attached = [None; 4];
        for (place, n) in attached.iter_mut().zip([scope, muzzle, grip, second]) {
            *place = Some(dict(n)?).filter(|d| *d != 0);
        }
        let side = match side? {
            0 => Side::Left,
            1 => Side::Right,
            _ => return None,
        };
        Some(Request { gun, attached, side, parts: parts?, owned: Some(owned?).filter(|id| *id != 0) })
    }
}

/// Why a request was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The weapon's dict id is no item, or no weapon.
    NoWeapon,
    /// An attachment is no item.
    NoItem(u16),
    /// An attachment the weapon does not take in that slot.
    Misfit(u16),
    /// The parts mask names a part the weapon has not, two in one slot, or a modification the
    /// dictionary lacks.
    Parts,
    /// The owned item is not the account's, or not of that weapon.
    NotOwned,
    /// The owned weapon's records are no weapon kit.
    Records(Malformed),
    /// The records cannot hold the attachments (a second sight the kit cannot name).
    Packed,
    /// More modifications than a record holds.
    Modifiers,
}

/// What the game answers the checks with (the vostok [`Sandbox`]; made up in the tests).
pub trait Game {
    fn category(&self, dict: u16) -> Option<u8>;
    fn fits(&self, gun: u16, dict: u16, kind: Kind) -> bool;
    fn owned(&self, item: u32) -> Option<Owned>;
    fn parts_known(&self, gun: u16, parts: Parts) -> bool;
}

impl Game for Sandbox<'_> {
    fn category(&self, dict: u16) -> Option<u8> {
        self.items.category(dict)
    }
    fn fits(&self, gun: u16, dict: u16, kind: Kind) -> bool {
        self.items.fits(gun, dict, kind)
    }
    fn owned(&self, item: u32) -> Option<Owned> {
        Sandbox::owned(self, item)
    }
    fn parts_known(&self, gun: u16, parts: Parts) -> bool {
        self.items.parts_known(gun, parts)
    }
}

/// A weapon's item category (the lobby movie's isWeaponCategory): long guns 8 and
/// 13..=16, pistols 17.
fn is_weapon(category: u8) -> bool {
    category == 8 || (13..=17).contains(&category)
}

/// A preview is made before the match server has checked the request. Require a real gun,
/// ammunition, the bench's module fits and known part modifications before asking the inventory
/// cook to read those ids. The server still checks the exact combination before every switch.
pub fn can_preview(thread: &Thread, build: &range_desk::Build, parts: Parts) -> bool {
    let Some(items) = crate::vostok::range_bench::Fittings::now(thread) else { return false };
    let gun = build.gun.get();
    let modules = [build.scope, build.muzzle, build.grip, build.second_sight.map(|(sight, _)| sight)];
    items.category(gun).is_some_and(is_weapon)
        && matches!(items.category(build.round.get()), Some(9 | 18..=21))
        && ATTACHED.iter().zip(modules).all(|((_, kind), item)| item.is_none_or(|item| {
            items.category(item.get()).is_some() && items.fits(gun, item.get(), *kind)
        }))
        && items.parts_known(gun, parts)
}

/// The parts `mask` names on `gun`: bit i the i-th of the gun's parts in their dict ids' order
/// (the lobby movie's PartMods rows of that gun, which srp writes in that order). None: a bit
/// past them, or two parts of one slot.
pub fn parts_of(sets: &Sets, gun: u16, mask: u32) -> Option<Parts> {
    let mut fits = [None; MAX_CHOICES];
    let mut count = 0;
    for (place, fit) in fits.iter_mut().zip(sets.fits(gun)) {
        *place = Some(fit);
        count += 1;
    }
    let fits = fits.get_mut(..count)?;
    fits.sort_unstable_by_key(|fit| fit.map(|fit| fit.part));
    let mut parts = Parts::default();
    for (bit, fit) in fits.iter().enumerate() {
        if mask & (1 << bit) != 0 {
            parts.insert((*fit)?)?;
        }
    }
    (u64::from(mask) >> count == 0).then_some(parts)
}

/// The build `request` asks for, checked against `game` whole: the weapon, each attachment and
/// its fit, the parts, the owned weapon and its records, the packed records and the room.
pub fn build(request: &Request, game: &impl Game, parts: Option<Parts>) -> Result<Shown, Refusal> {
    let gun = request.gun;
    if !game.category(gun).is_some_and(is_weapon) {
        return Err(Refusal::NoWeapon);
    }
    for ((_, kind), dict) in ATTACHED.iter().zip(request.attached) {
        let Some(dict) = dict else { continue };
        game.category(dict).ok_or(Refusal::NoItem(dict))?;
        if !game.fits(gun, dict, *kind) {
            return Err(Refusal::Misfit(dict));
        }
    }
    let parts = parts.filter(|parts| game.parts_known(gun, *parts)).ok_or(Refusal::Parts)?;
    let (mut logical, rolls) = match request.owned {
        Some(item) => {
            let owned = game.owned(item).filter(|owned| owned.dict == gun).ok_or(Refusal::NotOwned)?;
            (Logical::unpack(owned.records.as_slice()).map_err(Refusal::Records)?, owned.rolls)
        }
        None => (Logical::new(), 0),
    };
    if rolls + parts.len() > MODIFIERS {
        return Err(Refusal::Modifiers);
    }
    for (slot, _) in ATTACHED {
        logical.set(slot, None);
    }
    for ((slot, _), dict) in ATTACHED.iter().zip(request.attached) {
        let Some(dict) = dict else { continue };
        let id = ATTACHMENT_ITEM + u32::from(slot.byte());
        match slot {
            Slot::SecondSight => logical.put_second_sight(id, u32::from(dict), request.side),
            _ => logical.put(*slot, id, u32::from(dict)),
        }
    }
    let records = logical.pack();
    // what the records hold is what was asked: no attachment left out by the packing, and the
    // cook can expand them (each dict id the kit names an item)
    let back = Logical::unpack(records.as_slice()).map_err(|_| Refusal::Packed)?;
    for ((slot, _), dict) in ATTACHED.iter().zip(request.attached) {
        if back.get(*slot).map(|held| held.dict()) != dict.map(u32::from) {
            return Err(Refusal::Packed);
        }
    }
    if weapon_kit::expand(records.as_slice(), |dict| game.category(dict).is_some()).is_err() {
        return Err(Refusal::Packed);
    }
    Ok(Shown { gun, owned: request.owned, records, parts })
}

/// The sandbox: closed, or open on a build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bench {
    Closed,
    Open { shown: Shown },
}

/// What happens to the sandbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    /// A checked build, and the character's window now.
    Preview(Shown, Window),
    /// The movie's end of the sandbox, and the character's window now.
    Exit(Window),
    /// The movie's own start or end of an upgrade window; the lobby leaving for a match.
    Stock,
}

/// What the game is asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    None,
    /// The game's start of a window for the sandbox weapon.
    Start,
    /// The character made again for the open window.
    Refresh,
    /// The game's end of the window.
    End,
    /// A real item's window is open: the request is refused.
    Busy,
}

/// The sandbox's one transition.
fn step(bench: Bench, event: Event) -> (Bench, Action) {
    match (event, bench) {
        (Event::Preview(_, Window::Other), _) => (bench, Action::Busy),
        (Event::Preview(shown, Window::Sandbox), Bench::Open { shown: now }) if now == shown => (bench, Action::None),
        (Event::Preview(shown, Window::Sandbox), _) => (Bench::Open { shown }, Action::Refresh),
        (Event::Preview(shown, Window::Closed), _) => (Bench::Open { shown }, Action::Start),
        (Event::Exit(Window::Sandbox), _) => (Bench::Closed, Action::End),
        (Event::Exit(_) | Event::Stock, _) => (Bench::Closed, Action::None),
    }
}

static BENCH: GameCell<Bench> = GameCell::new(Bench::Closed);

fn take(thread: &Thread, event: Event) -> Action {
    let (next, action) = step(BENCH.get(thread), event);
    BENCH.set(thread, next);
    action
}

fn is_open(thread: &Thread) -> bool {
    matches!(BENCH.get(thread), Bench::Open { .. })
}

/// The lobby movie's every call (`lobby.callback`, before every other patch's): the sandbox's
/// two, the stock window's start and end, and the account's changes swallowed while the
/// sandbox is open.
pub fn on_lobby_call(ctx: &mut Context<'_>) -> Flow<RangeBenchOnLobbyCallExit> {
    {
        let Some(call) = LobbyCall::at(ctx) else { return Flow::Continue };
        let thread = call.thread();
        match call.method().to_bytes() {
            PREVIEW => preview(&call),
            PREVIEW_EXIT => {
                let sandbox = Sandbox::of(&call);
                let window = sandbox.as_ref().map_or(Window::Closed, Sandbox::window);
                if take(thread, Event::Exit(window)) == Action::End
                    && let Some(sandbox) = sandbox
                {
                    sandbox.exit();
                }
            }
            STOCK_START | STOCK_EXIT => {
                take(thread, Event::Stock);
                return Flow::Continue;
            }
            method if SWALLOWED.contains(&method) && is_open(thread) => {}
            _ => return Flow::Continue,
        }
    }
    // the menu's own handlers answer al 1, handled (GFx's caller drops it)
    ctx.set_reg(Reg::Eax, 1);
    Flow::Exit(RangeBenchOnLobbyCallExit::Done)
}

fn preview(call: &LobbyCall<'_>) {
    let thread = call.thread();
    let refuse = |why: &str| log::refusal(thread, &[Piece::Text("range bench: srp_range_preview refused: "), Piece::Text(why)]);
    let Some(request) = Request::parse(core::array::from_fn(|n| call.uint_argument(n as u32)))
        .filter(|_| call.argument_count() == 8)
    else {
        return refuse("not eight whole numbers, a weapon and dict ids, a side 0 or 1");
    };
    let Some(sandbox) = Sandbox::of(call) else { return refuse("no lobby") };
    let parts = crate::vostok::part_sets::with(|sets| parts_of(sets, request.gun, request.parts));
    let shown = match build(&request, &sandbox, parts) {
        Ok(shown) => shown,
        Err(why) => return refuse(reason(why)),
    };
    match take(thread, Event::Preview(shown, sandbox.window())) {
        Action::Start => sandbox.start(),
        Action::Refresh => sandbox.refresh(),
        Action::Busy => refuse("a real item's upgrade window is open"),
        Action::None | Action::End => {}
    }
}

fn reason(why: Refusal) -> &'static str {
    match why {
        Refusal::NoWeapon => "the weapon is no weapon of the dictionary",
        Refusal::NoItem(_) => "an attachment is no item of the dictionary",
        Refusal::Misfit(_) => "an attachment the weapon does not take there",
        Refusal::Parts => "the parts mask is none of the weapon's",
        Refusal::NotOwned => "the owned item is not the account's weapon of that dict id",
        Refusal::Records(_) => "the owned weapon's records are no weapon kit",
        Refusal::Packed => "the records cannot hold these attachments",
        Refusal::Modifiers => "more modifications than a record holds",
    }
}

/// Patch 48's find for an item no kit and no stash shows (`range_bench.find`): the sandbox's
/// weapon, while it is open, from patch 32's scratch.
pub fn on_find(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(find) = SandboxFind::at(ctx) else { return Flow::Continue };
    if find.item() != SANDBOX_ITEM {
        return Flow::Continue;
    }
    let thread = find.thread();
    if let Bench::Open { shown } = BENCH.get(thread) {
        match find.show(&shown) {
            Ok(()) | Err(NotShown::NotAccount) => {}
            Err(why) => log::refusal(thread, &[Piece::Text("range bench: the sandbox weapon not shown: "), Piece::Text(match why {
                NotShown::NoLobby => "no lobby",
                NotShown::NoMemory => "no memory for the scratch",
                NotShown::NoOwned => "the owned weapon is gone",
                NotShown::Full => "the item table is full and the chosen kit has no weapon 1",
                NotShown::Record | NotShown::NotAccount => "its record did not take the build",
            })]),
        }
    }
    Flow::Continue
}

/// The lobby leaves for a match: the sandbox is closed (the movie's window is gone with it; the
/// game's window ends the stock way, at the movie's next end of a window).
pub fn on_deactivate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    take(ctx.thread(), Event::Stock);
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use weapon_kit::Record;

    const GUN: u16 = 2296;
    const SCOPE: u16 = 640;
    const MUZZLE: u16 = 700;
    const RED_DOT: u16 = 641;
    const DECAL: u32 = 900;

    struct Made {
        owned: Option<Owned>,
    }

    impl Game for Made {
        fn category(&self, dict: u16) -> Option<u8> {
            match dict {
                GUN => Some(15),
                SCOPE | RED_DOT | MUZZLE => Some(22),
                77 => Some(3),
                _ => None,
            }
        }
        fn fits(&self, gun: u16, dict: u16, kind: Kind) -> bool {
            gun == GUN
                && matches!((dict, kind), (SCOPE, Kind::Scope) | (MUZZLE, Kind::Muzzle) | (RED_DOT, Kind::SecondSight))
        }
        fn owned(&self, item: u32) -> Option<Owned> {
            self.owned.filter(|_| item == 5)
        }
        fn parts_known(&self, _: u16, _: Parts) -> bool {
            true
        }
    }

    fn request(attached: [u32; 4], side: u32, parts: u32, owned: u32) -> Option<Request> {
        let [a, b, c, d] = attached.map(Some);
        Request::parse([Some(u32::from(GUN)), a, b, c, d, Some(side), Some(parts), Some(owned)])
    }

    #[test]
    fn the_sandbox_id_is_the_markers_caves() {
        // range_bench_026g.asm RANGE_BENCH_ITEM
        assert_eq!(SANDBOX_ITEM, 0xFFFF_FE00);
        assert_eq!(ATTACHMENT_ITEM + u32::from(Slot::SecondSight.byte()), 0xFFFF_FE16);
    }

    #[test]
    fn the_arguments_parse_whole_or_not_at_all() {
        assert!(request([0; 4], 0, 0, 0).is_some());
        assert_eq!(request([0; 4], 2, 0, 0), None);
        assert_eq!(request([70_000, 0, 0, 0], 0, 0, 0), None);
        assert_eq!(Request::parse([Some(0), Some(0), Some(0), Some(0), Some(0), Some(0), Some(0), Some(0)]), None);
        assert_eq!(Request::parse([Some(1), Some(0), None, Some(0), Some(0), Some(0), Some(0), Some(0)]), None);
    }

    #[test]
    fn a_stock_gun_with_a_scope_a_muzzle_and_a_second_sight_on_the_right() {
        let made = Made { owned: None };
        let shown = build(&request([u32::from(SCOPE), u32::from(MUZZLE), 0, u32::from(RED_DOT)], 1, 0, 0).unwrap(), &made, Some(Parts::default())).unwrap();
        assert_eq!((shown.gun, shown.owned), (GUN, None));
        let back = Logical::unpack(shown.records.as_slice()).unwrap();
        assert_eq!(back.get(Slot::Scope).map(|h| h.dict()), Some(u32::from(SCOPE)));
        assert_eq!(back.get(Slot::Muzzle).map(|h| h.dict()), Some(u32::from(MUZZLE)));
        assert_eq!(back.get(Slot::SecondSight).map(|h| (h.dict(), h.value())), Some((u32::from(RED_DOT), Side::Right.value())));
        assert_eq!(shown.records.as_slice().len(), 1);
    }

    #[test]
    fn bad_requests_are_refused_before_anything() {
        let made = Made { owned: None };
        let none = Some(Parts::default());
        let refused = |attached, owned| build(&request(attached, 0, 0, owned).unwrap(), &made, none);
        assert_eq!(refused([u32::from(MUZZLE), 0, 0, 0], 0), Err(Refusal::Misfit(MUZZLE)));
        assert_eq!(refused([999, 0, 0, 0], 0), Err(Refusal::NoItem(999)));
        assert_eq!(refused([0; 4], 5), Err(Refusal::NotOwned));
        assert_eq!(build(&request([0; 4], 0, 0, 0).unwrap(), &made, None), Err(Refusal::Parts));
        let armour = Request { gun: 77, ..request([0; 4], 0, 0, 0).unwrap() };
        assert_eq!(build(&armour, &made, none), Err(Refusal::NoWeapon));
        let unknown = Request { gun: 78, ..armour };
        assert_eq!(build(&unknown, &made, none), Err(Refusal::NoWeapon));
    }

    #[test]
    fn an_owned_gun_keeps_its_decal_and_camouflage_and_takes_the_requests_attachments() {
        let magic = 0xA7u64 << 56;
        let records = [
            Record { id: 11, dict: DECAL, value: 0x1234, slot: 0 },
            Record { id: 12, dict: 650, value: magic | 3 << 48 | 901, slot: 3 },
        ];
        let owned = Owned { dict: GUN, records: crate::vostok::Records::of(&records).unwrap(), rolls: 2 };
        let made = Made { owned: Some(owned) };
        let shown = build(&request([0, u32::from(MUZZLE), 0, 0], 0, 0, 5).unwrap(), &made, Some(Parts::default())).unwrap();
        let back = Logical::unpack(shown.records.as_slice()).unwrap();
        assert_eq!(back.get(Slot::Decal0).map(|h| (h.dict(), h.value())), Some((DECAL, 0x1234)));
        assert_eq!(back.get(Slot::Camo).map(|h| h.dict()), Some(901));
        assert_eq!(back.get(Slot::Scope), None);
        assert_eq!(back.get(Slot::Muzzle).map(|h| h.dict()), Some(u32::from(MUZZLE)));
        assert_eq!(shown.owned, Some(5));
        // six parts after two rolls do not fit eight modifiers
        let full = crate::part_sets::stk2_and_rpd();
        let mut many = Parts::default();
        for part in [2682, 2683, 2685, 2686] {
            many.insert(full.fit(2296, part).unwrap()).unwrap();
        }
        assert!(build(&request([0; 4], 0, 0, 5).unwrap(), &made, Some(many)).is_ok());
        let tight = Made { owned: Some(Owned { rolls: 5, ..owned }) };
        assert_eq!(build(&request([0; 4], 0, 0, 5).unwrap(), &tight, Some(many)), Err(Refusal::Modifiers));
    }

    #[test]
    fn the_parts_mask_counts_the_guns_parts_by_dict_id() {
        let sets = crate::part_sets::stk2_and_rpd();
        // STK2's parts 2682 (slot 7), 2683 (8), 2685 (9), 2686 (10): bits 0..3 in that order
        let parts = parts_of(&sets, 2296, 0b1001).unwrap();
        assert_eq!(sets.ids(2296, parts), Some([12682, 12686, 0, 0, 0]));
        assert_eq!(parts_of(&sets, 2296, 1 << 4), None);
        assert_eq!(parts_of(&sets, 2296, 0), Some(Parts::default()));
        assert!(parts_of(&sets, 77, 0b1).is_some_and(|parts| parts.len() == 1));
        assert_eq!(parts_of(&sets, 77, 0b10), None);
        // two parts of one slot
        let mut two = sets;
        two.add_fit(2296, 2690, 7, 12690).unwrap();
        assert_eq!(parts_of(&two, 2296, 0b10001), None);
    }

    #[test]
    fn the_sandbox_opens_refreshes_and_closes() {
        let shown = Shown { gun: GUN, owned: None, records: Default::default(), parts: Parts::default() };
        let other = Shown { gun: 2297, ..shown };
        let (given, action) = step(Bench::Closed, Event::Preview(shown, Window::Closed));
        assert_eq!((given, action), (Bench::Open { shown }, Action::Start));
        // the same build again: nothing; another: made again
        assert_eq!(step(given, Event::Preview(shown, Window::Sandbox)), (given, Action::None));
        assert_eq!(step(given, Event::Preview(other, Window::Sandbox)), (Bench::Open { shown: other }, Action::Refresh));
        // a real window open: refused, the state as it was
        assert_eq!(step(given, Event::Preview(other, Window::Other)), (given, Action::Busy));
        // the movie's real window, the stock end, the lobby leaving: closed, nothing called
        assert_eq!(step(given, Event::Stock), (Bench::Closed, Action::None));
        // the sandbox's end: the game's end of the window only while it is the sandbox's
        assert_eq!(step(given, Event::Exit(Window::Sandbox)), (Bench::Closed, Action::End));
        assert_eq!(step(Bench::Closed, Event::Exit(Window::Sandbox)), (Bench::Closed, Action::End));
        assert_eq!(step(given, Event::Exit(Window::Other)), (Bench::Closed, Action::None));
    }
}
