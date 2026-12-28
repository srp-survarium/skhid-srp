//! Patch 85, dropped-weapon pickup (docs/notes/weapon_pickup.md).
//!
//! The drop: at a death on every client (the same tick everywhere), when
//! the dead player held a gun of its two weapon slots, a copy of that gun
//! alone is cooked (`vostok::gun_cook`) from its recipe in the synced
//! record (`Record::death_drop`: a picked gun's recipe, else the slot's
//! own gun), or a kept idle copy of the recipe re-used: the drop of that body
//! (by place: a place has one body). Untaken (never registered nor in
//! hands), it is kept once its drop has been over for 10 s (past any
//! rollback), at most [`KEPT`], until its donor is destroyed; a copy ever
//! registered or in hands is kept until its last holder is destroyed. Both
//! are re-used for the next drop of their recipe from their donor.
//!
//! What a match computes (the same on every client, in replays, rollbacks
//! and late joins):
//! - the record: each player's `weapon_pickup::Record` (its drop; for each
//!   of its weapon slots 7 and 10, the gun picked into it: its tick and its
//!   recipe) at its state's offset 2 (`pickup.save`, `pickup.load`); kept by
//!   place of the match ([`RECORDS`]); a record that does not decode is
//!   logged and read as empty;
//! - the pickup, at the input's apply point (artefact_carry's `carry.filter`
//!   calls [`on_filter`] with the raw actions first): the command, the rule
//!   (`weapon_pickup::decide`: the weapon slot in hands), the drop's gun
//!   (made, or waited for), registered under the picker's own pending id
//!   (`vostok::pickup::RegistryId::reserved`) as its pending object: the
//!   game's own switch holsters the gun in hands ([`on_tick_active`]: the
//!   pending object changed, a death or a removal cancel it, the gun back
//!   in its drop); at the switch ([`on_switch`]) the install
//!   (`vostok::pickup`): the slot's own gun and ammunition hidden (parked in
//!   the cooked inventory) and the gun in its place under the slot's
//!   reserved id, or a gun picked into the slot before let go for it; the
//!   gun is the picker's from then on;
//! - the restore: at `base_player::remove(1)` (death's respawn, departure)
//!   and the player's destruction each slot gets its own gun back and its
//!   picked gun is let go; a loaded record (a rollback, a late join) makes
//!   each slot what it names, before the native readers: an undone pickup's
//!   gun goes back to its body's drop, a named one is taken back from what
//!   was let go or cooked anew from its recipe;
//! - the crate: the native resupply and its checks see the own guns (a
//!   view); a picked gun's loaded stack is refilled by the game's rule;
//! - the drop's end: the place's next death replaces it; its removal
//!   (`base_player::remove(1)`: a respawn, a departure) leaves it, alone.
//!
//! The local client (what this client draws and sends):
//! - the ragdoll's gun, at artefact_carry's `carry.weapon` ([`ragdoll_gun`]):
//!   the gun in its hands drawn (its own or a picked one); an open drop's gun
//!   kept by place (its transform, its copy's model box: the same gun), a
//!   taken drop's gun hidden as patch 78 hides a carrier's;
//! - the drop's gun ([`draw_drops`], each frame after the ragdolls' step):
//!   its copy drawn at the ragdoll's gun from the death until the drop ends,
//!   the body's own gun hidden; every other copy hidden;
//! - the prompt, at artefact_carry's on_hud after patch 78's own targets
//!   ([`aim`]): the gun the local player looks at (2.2 m, its box padded by
//!   15 cm, in sight) that a pickup would take now, "Pick up <gun> (E)";
//! - the command, at the input builder's end after patch 78's chord step
//!   ([`on_input_end`]): Use's press on that gun sent as its pickup, if the
//!   server's check passes it.
//!
//! Every refusal is logged to `srp_patches.log` (with the process id), never
//! a crash.
#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicBool, Ordering};

use core::ffi::CStr;

use world_frame::Frame;

use weapon_pickup::{DeskBuild, Drop as DropState, Handedness, Hands, Held, LadderGun, Lying, Ms, PairReload, Pending, Pick, Picker, Place, Recipe,
                    Record, WeaponSlot, PLACES};

use crate::vostok::gun_cook::{self, CookId, Cooked, Gun, Refusal, TICKETS};
use crate::vostok::log::Piece::{self, Dec, Hex, Text};
use crate::vostok::breadcrumbs::{self, Crumb, Pickup, Reading};
use crate::vostok::pickup::{self as native, Failure, GunBox, GunPose, Installed, Mode, NameKey, Registered, TreeHands,
                            RegistryId, Role, Select, Site};
use crate::vostok::world::{GameWorld, ItemId, MatchId, NetworkClient, Player, PlayerId, WorldKey};
use crate::vostok::{clock, ActionMask, Context, Flow, GameCell, GameWorldUi, InputHandler, Lock, NoExit, Thread, WorldLoad};
use crate::vostok::{WeaponPickupOnCanUseExit, WeaponPickupOnLoadQuietExit, WeaponPickupOnLoadRecordExit,
                    WeaponPickupOnSaveQuietExit, WeaponPickupOnSwitchExit, WeaponPickupOnUseHintExit};

/// The longest a wait runs the callbacks before it gives up (the pickup is
/// then refused, logged).
const WAIT_CAP_MS: u32 = 2_000;
const SLOTS: [WeaponSlot; 2] = [WeaponSlot::First, WeaponSlot::Second];

/// What the log knows of an entry's cook.
#[derive(Clone, Copy)]
enum Report {
    /// Asked; the address space then (MiB).
    Asked { memory: Option<u32> },
    /// Its outcome logged; the made gun's model box (read once here, on
    /// the logic thread: what the ragdoll's gun is matched against).
    Logged { model: Option<GunBox> },
}

/// A drop a copy is (or was) the gun of: its place, the player object and
/// life of the death that made it (None: a death this client did not see,
/// its copy cooked for a loaded world), and whether it still is the
/// place's drop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DropOf {
    place: Place,
    body: PlayerId,
    life: Option<u32>,
    lies: Lies,
}

/// Whether a drop still is its place's (the owner, 2026-11-02: until that
/// player dies again).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lies {
    /// The place's drop, open or taken, its body in the world or not.
    Current,
    /// It ended at that simulation time: the place's next death replaced
    /// it, or its player left the match. A rollback can still bring it back
    /// (a loaded record with it open), so an untaken copy stays its gun
    /// [`KEEP_GONE_MS`] past it.
    Ended { at: Ms },
}

/// How long an untaken drop's copy stays its drop's after the drop's end
/// (then it is [`At::Kept`]): past any rollback (a client's history is a
/// second, patch 353; 128 items with -debug_hash_mismatch, 6.4 s), so that a
/// pickup replayed by a rollback across the end finds it on every client and
/// never cooks or waits in a tick.
const KEEP_GONE_MS: u32 = 10_000;

/// Where a cooked gun is.
#[derive(Clone, Copy)]
enum At {
    /// A body's drop, not taken.
    Drop(DropOf),
    /// A pickup waiting for the weapon switch, within its deadline.
    Pending(Waiting),
    /// A pickup waiting for the weapon switch past [`SWITCH_DEADLINE_MS`]:
    /// the game is asked to look at the switch each tick (logged once, at
    /// the move here; runtime only).
    Overdue(Waiting),
    /// Picked into `picker`'s weapon slot `slot` (its own gun hidden in the
    /// cooked inventory); `from` the drop it was taken from, where a
    /// rollback undoing the pickup puts it back.
    Held { picker: PlayerId, slot: WeaponSlot, pick: Pick, installed: Installed, from: DropOf },
    /// Let go (its picker died or took another): idle, kept for a rollback
    /// that names it again (the entry's `last` pick) or the donor's next drop
    /// (never freed mid-match).
    LetGo { from: DropOf },
    /// Never registered nor in hands, its drop over `since` (its end) by
    /// [`KEEP_GONE_MS`] or more: past any rollback, in no drop, nothing of the
    /// game ever saw it. The next drop of its recipe from its donor takes it
    /// ([`reuse`]) instead of a cook (the owner, 2026-12-17; freed here
    /// before). No rollback or loaded record reaches it ([`revive`],
    /// [`body_drop`] and [`let_go`] look at drops). Freed past [`KEPT`] (the
    /// longest kept first), for a cook's ticket, with its donor (its departure,
    /// the match's end).
    Kept { since: Ms },
}

/// The most copies [`At::Kept`] at once: 32 of about 80 KiB each (the owner's
/// memory profile: the survarium arena's weapon, profile copy and states, the
/// render arena's model, material-effects and particle instances), 2.5 MiB of
/// arenas committed at the start, no address space. The owner's 100 logs
/// replayed: 45 kept at most in a match (34 recipes); 9,364 deaths' cooks
/// become 2,903 (2,899 with no bound).
const KEPT: usize = 32;

impl At {
    /// An untaken copy's (`history` Fresh) drop's end, once [`KEEP_GONE_MS`]
    /// past it at `now`: the copy leaves its drop then ([`after_move`]: kept,
    /// or freed when it has no gun made).
    fn past_reach(self, history: History, now: Ms) -> Option<Ms> {
        match (self, history) {
            (At::Drop(DropOf { lies: Lies::Ended { at }, .. }), History::Fresh) if now.since(at) >= KEEP_GONE_MS => Some(at),
            _ => None,
        }
    }
}

/// A gun registered as `picker`'s pending object, waiting for the weapon
/// switch into `pending.slot`; `from` the drop it was taken from, where a
/// cancel or a rollback undoing the pickup puts it back.
#[derive(Clone, Copy)]
struct Waiting {
    picker: PlayerId,
    pending: Pending,
    registered: Registered,
    from: DropOf,
}

/// A gun of ours: its cook (the kit and weapon slot of its recipe, the gun's
/// slot in the cooked inventory), where it is and what the log knows.
struct Entry {
    gun: Gun,
    /// The match it was cooked in: its recipe names a place, a kit and a
    /// slot of that match's profiles only (the next match's place 5 is
    /// another player: rev47's 0x5bfde2e7 took an earlier match's copy).
    of: MatchId,
    recipe: Recipe,
    /// The player object it was cooked from (its next drops re-use it).
    donor: PlayerId,
    at: At,
    report: Report,
    history: History,
    /// The picks it went to (registered or installed): a rollback that names
    /// one of them again takes this copy back, as every client that did not
    /// roll back still has it (the live 0x5bfde2e7 at 855000 ms: an older
    /// idle copy was taken instead and the clients split). The engine's own
    /// state does not rest on it: whichever copy a load installs, its
    /// animation tree is bound to it (`on_animation_restored`; the live
    /// 0x648efcd0 at 190700 ms, before that bind).
    served: Served,
}

/// A pick a copy went to: its picker, weapon slot and pick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Taken {
    picker: PlayerId,
    slot: WeaponSlot,
    pick: Pick,
}

/// The picks a copy went to, the latest first. Within a rollback's reach
/// (550 ms for a relayed input, a second for an answer on an own one) a copy goes to a second pick when a respawn takes the copy its
/// removal let go 50 ms before (Arms Race: its new pick at the spawn's
/// time), or another place takes a copy let go; a rollback to before then
/// names the first.
#[derive(Clone, Copy)]
struct Served([Option<Taken>; 2]);

impl Served {
    const NONE: Self = Self([None; 2]);

    fn went_to(&mut self, taken: Taken) {
        if self.0[0] != Some(taken) {
            self.0 = [Some(taken), self.0[0]];
        }
    }

    fn had(&self, taken: Taken) -> bool {
        self.0.contains(&Some(taken))
    }
}

/// What a copy has been on this client: its lifetime follows (the owner's
/// keep-and-reuse model, 2026-11-01).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum History {
    /// Never registered nor in hands: an untaken drop's, kept once its drop
    /// has been over for [`KEEP_GONE_MS`] ([`At::Kept`]; nothing of the game
    /// ever saw it).
    Fresh,
    /// Was registered as `holder`'s pending object.
    Registered { holder: PlayerId },
    /// Was in `holder`'s hands (installed). Kept until its holder is
    /// destroyed.
    Used { holder: PlayerId },
}

impl History {
    /// The player whose destruction frees it (None: freed with its body's drop).
    fn holder(self) -> Option<PlayerId> {
        match self {
            History::Fresh => None,
            History::Registered { holder } | History::Used { holder } => Some(holder),
        }
    }

    /// The same history, `holder` the player whose destruction frees it now.
    fn held_by(self, holder: PlayerId) -> History {
        match self {
            History::Fresh => History::Fresh,
            History::Registered { .. } => History::Registered { holder },
            History::Used { .. } => History::Used { holder },
        }
    }
}

/// Fixed slots, a scan reading those up to the last one in use (`end`:
/// every slot past it is free).
struct Slots<T, const N: usize> {
    slots: [Option<T>; N],
    end: usize,
}

impl<T, const N: usize> Slots<T, N> {
    const fn new() -> Self {
        Slots { slots: [const { None }; N], end: 0 }
    }

    /// The slots up to the last one in use, in order.
    fn iter(&self) -> core::slice::Iter<'_, Option<T>> {
        self.slots[..self.end].iter()
    }

    fn iter_mut(&mut self) -> core::slice::IterMut<'_, Option<T>> {
        self.slots[..self.end].iter_mut()
    }

    /// `value` in the first free slot; given back when there is none.
    fn insert(&mut self, value: T) -> Option<T> {
        let at = self.iter().position(Option::is_none).unwrap_or(self.end);
        let Some(free) = self.slots.get_mut(at) else { return Some(value) };
        *free = Some(value);
        self.end = self.end.max(at + 1);
        None
    }

    /// The first value `gone` holds for, taken out.
    fn take(&mut self, mut gone: impl FnMut(&T) -> bool) -> Option<T> {
        let taken = self.iter_mut().find(|v| v.as_ref().is_some_and(&mut gone))?.take();
        while self.end > 0 && self.slots[self.end - 1].is_none() {
            self.end -= 1;
        }
        taken
    }
}

/// The copies, a cook ticket's slot each: a scan reads a match's few, not
/// all [`TICKETS`] (the records' loads scan them several times for each
/// player state a tick reads).
type Cache = Slots<Entry, TICKETS>;

static CACHE: Lock<Cache> = Lock::new(Cache::new());

/// A player was made (a player cook's completion) since the last move: a
/// late joiner's install may be among the next callbacks.
static PLAYER_MADE: AtomicBool = AtomicBool::new(false);

/// The player object and life whose death this client saw last at a place:
/// its ragdoll holds that death's drop (runtime, not synced; a loaded
/// record leaves it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Body {
    player: PlayerId,
    spawned: u32,
}

/// A place's synced record, of the match (its world core), and its last
/// death's body.
#[derive(Clone, Copy)]
struct Placed {
    world: WorldKey,
    record: Record,
    body: Option<Body>,
}

/// The records by place: what each player state carries (its drop stays
/// with the place when it respawns with another kit).
static RECORDS: Lock<[Option<Placed>; PLACES as usize]> = Lock::new([None; PLACES as usize]);

/// Why a wait gave no gun.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Missing,
    Failed,
    /// A player was made since the last move: a late join's install may be
    /// due, which must not run here.
    LateJoin,
    /// Not made within [`WAIT_CAP_MS`].
    Timeout,
    /// The cook could not be asked for.
    NotAsked(Refusal),
}

impl Refused {
    fn text(self) -> &'static str {
        match self {
            Refused::Missing => "no cook for it",
            Refused::Failed => "its cook failed",
            Refused::LateJoin => "a player was made since the last move (a late join's install may be due)",
            Refused::Timeout => "not made in time",
            Refused::NotAsked(refusal) => refusal.text(),
        }
    }
}

/// Why a pickup command did nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    /// The player has no place or world.
    NoPlace,
    /// The owner's rule (`weapon_pickup::decide`).
    Rule(weapon_pickup::Refusal),
    /// No gun for it on this client.
    Gun(Refused),
    /// The recipe's place has no player to cook from.
    NoDonor,
    Install(native::Refusal),
}

/// Why a pickup waiting for its switch was cancelled (its gun back in its drop).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cancel {
    Death,
    /// base_player::remove(1) (a respawn, a departure).
    Removal,
    Destruction,
    /// The install at the switch was refused.
    Refused(native::Refusal),
    /// A loaded record without it (a rollback undoing the pickup).
    Loaded,
}

impl Cancel {
    fn text(self) -> &'static str {
        match self {
            Cancel::Death => "its death",
            Cancel::Removal => "its removal (a respawn or a departure)",
            Cancel::Destruction => "its destruction",
            Cancel::Refused(refusal) => refusal.text(),
            Cancel::Loaded => "a loaded record without it",
        }
    }
}

impl Why {
    fn text(self) -> &'static str {
        use weapon_pickup::Refusal as R;
        match self {
            Why::NoPlace => "the player has no place, world or profile",
            Why::Rule(R::Dead) => "the picker is dead",
            Why::Rule(R::NoGunInHands) => "no gun of its two weapon slots in its hands",
            Why::Rule(R::Switching) => "a weapon switch under way",
            Why::Rule(R::NotAvailable) => "no drop to take (none, taken, its body gone, or its own)",
            Why::Rule(R::SecondWeaponDisabled) => "its kit carries one gun only, in slot 7 (modifier 64)",
            Why::Rule(R::TwoDoubleHanded) => "a second double-handed gun without modifier 25",
            Why::Gun(refused) => refused.text(),
            Why::NoDonor => "the place to cook it from has no player",
            Why::Install(refusal) => refusal.text(),
        }
    }
}

// ---- the records ------------------------------------------------------------------------------

fn record_at(thread: &Thread, world: WorldKey, place: Place) -> Record {
    placed_at(thread, world, place).0
}

/// Only the acquisition time identifies a borrowed copy. The same
/// model and even the same recipe can be picked up more than once.
pub fn acquired(player: &Player<'_>, slot: WeaponSlot) -> Option<weapon_pickup::reticle::Acquired> {
    use weapon_pickup::reticle::Acquired;
    let (world, place) = located(player)?;
    Some(match record_at(player.thread(), world, place).pick(slot) {
        Some(pick) => Acquired::Pickup(pick.taken),
        None => Acquired::Spawn(Ms(player.spawned())),
    })
}

/// The place's record and its last death's body.
fn placed_at(thread: &Thread, world: WorldKey, place: Place) -> (Record, Option<Body>) {
    RECORDS.with(thread, |records| match records[usize::from(place.get())] {
        Some(p) if p.world == world => (p.record, p.body),
        _ => (Record::EMPTY, None),
    })
}

fn update_placed(thread: &Thread, world: WorldKey, place: Place, f: impl FnOnce(&mut Record, &mut Option<Body>)) {
    RECORDS.with(thread, |records| {
        let slot = &mut records[usize::from(place.get())];
        let (mut record, mut body) = match *slot {
            Some(p) if p.world == world => (p.record, p.body),
            _ => (Record::EMPTY, None),
        };
        f(&mut record, &mut body);
        *slot = Some(Placed { world, record, body });
    });
}

fn update_record(thread: &Thread, world: WorldKey, place: Place, f: impl FnOnce(&mut Record)) {
    update_placed(thread, world, place, |record, _| f(record));
}

/// What stays of the record of a place whose player left the match: its
/// drop (patch 425's note of it).
pub fn kept_record(thread: &Thread, world: WorldKey, place: srp_validate::Place) -> Option<Record> {
    Some(record_at(thread, world, Place::new(place.get())?).respawned())
}

/// The same back at the place, which enters the match again with it. Its
/// last death's body is this game's own, and stays.
pub fn set_kept_record(thread: &Thread, world: WorldKey, place: srp_validate::Place, kept: Record) {
    if let Some(place) = Place::new(place.get()) {
        update_record(thread, world, place, |record| *record = kept);
    }
}

/// The gun of the open drop that `player`'s place came back with, asked for
/// now by a game that has no copy of it (it loaded the match while the place
/// was out). So its pickup finds it made: it neither waits for it in a tick
/// nor is refused there, in this game alone, for a player made just then
/// ([`take`]). Nothing waits here.
pub fn prepare_drop(player: &Player<'_>, thread: &Thread) {
    let Some((world, place)) = located(player) else { return };
    let Some(recipe) = record_at(thread, world, place).drop.available().map(|gun| gun.recipe) else { return };
    if body_drop(thread, place, recipe).is_none()
        && let Some(cook_from) = donor(player, recipe)
    {
        ask(&cook_from, thread, recipe, At::Drop(DropOf { place, body: player.id(), life: None, lies: Lies::Current }));
    }
}

/// A destroyed player's place no longer owns a record. The native world
/// address can be reused by the next match, so leaving even an empty
/// pickup list here would let its old drop become that match's drop.
fn forget_placed(thread: &Thread, world: WorldKey, place: Place) {
    RECORDS.with(thread, |records| {
        let slot = &mut records[usize::from(place.get())];
        if slot.is_some_and(|placed| placed.world == world) {
            *slot = None;
        }
    });
}

/// The player's place and match.
fn located(player: &Player<'_>) -> Option<(WorldKey, Place)> {
    Some((player.world_key()?, Place::new(player.place())?))
}

/// What `player`'s weapon slot `slot` holds picked: its pick and install.
fn held(thread: &Thread, player: PlayerId, slot: WeaponSlot) -> Option<(CookId, Pick, Installed)> {
    CACHE.with(thread, |cache| cache.iter().flatten().find_map(|e| match e.at {
        At::Held { picker, slot: s, pick, installed, .. } if picker == player && s == slot => Some((e.gun.id(), pick, installed)),
        _ => None,
    }))
}

/// `player`'s pickup waiting for its switch: its cook, the pending pickup,
/// its registration and the drop it came from.
fn pending_of(thread: &Thread, player: PlayerId) -> Option<(CookId, Pending, Registered, DropOf)> {
    CACHE.with(thread, |cache| cache.iter().flatten().find_map(|e| match e.at {
        At::Pending(w) | At::Overdue(w) if w.picker == player => Some((e.gun.id(), w.pending, w.registered, w.from)),
        _ => None,
    }))
}

/// Cancels `player`'s pickup waiting for its switch: the gun unregistered
/// (the pending object, if still the gun, the held one again) and back in
/// its drop. Played in a tick (`reopen`), the drop's record is open again
/// while its body is in the world; a loaded record says what it is itself.
fn cancel(player: &Player<'_>, thread: &Thread, why: Cancel) {
    let Some((id, pending, registered, from)) = pending_of(thread, player.id()) else { return };
    native::unregister_pending(player, &registered);
    move_to(thread, id, |_| At::Drop(from));
    if let Some((world, place)) = located(player) {
        update_record(thread, world, place, |r| r.pending = None);
        // Open again from synced state alone (this game's copy may have come
        // from a loaded record): the drop it came from (the pending pickup's
        // place: a picked gun's drop is its last holder's) still taken, of
        // the pick's recipe (its next death replaces it).
        if why != Cancel::Loaded {
            update_record(thread, world, pending.from, |d| {
                if let DropState::Taken(gun) = d.drop && gun.recipe == pending.pick.recipe {
                    d.drop = d.drop.reopened();
                }
            });
        }
    }
    log_pick(Pickup::Cancelled, player, pending.slot, pending.pick, why.text());
}

/// The cook `id`'s gun is `holder`'s now: registered, or (`installed`) in
/// its hands. Kept until `holder` is destroyed.
fn mark_held(thread: &Thread, id: CookId, holder: PlayerId, installed: bool, slot: WeaponSlot, pick: Pick) {
    CACHE.with(thread, |cache| {
        if let Some(e) = cache.iter_mut().flatten().find(|e| e.gun.id() == id) {
            e.served.went_to(Taken { picker: holder, slot, pick });
            e.history = match (installed, e.history) {
                (true, _) | (false, History::Used { .. }) => History::Used { holder },
                (false, _) => History::Registered { holder },
            };
        }
    });
}

/// Moves the cook `id` to `at` (`f` of where it is).
fn move_to(thread: &Thread, id: CookId, f: impl FnOnce(At) -> At) {
    CACHE.with(thread, |cache| {
        if let Some(e) = cache.iter_mut().flatten().find(|e| e.gun.id() == id) {
            e.at = f(e.at);
        }
    });
}

/// Where a slot's picked gun goes when the slot gets its own gun back.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Unpick {
    /// Let go (its picker's destruction): kept until its holder is destroyed.
    LetGo,
    /// Let go at base_player::remove(1) (a respawn, a departure): put away
    /// first (remove would deactivate it after its restore); kept idle, for
    /// a rollback naming it or its donor's next drop.
    Removed,
    /// Back in the drop it came from (a rollback undoing its pickup).
    Undo,
}

/// `player`'s slot `slot` gets its own gun back; its picked gun goes as `how` says.
fn unpick(player: &Player<'_>, thread: &Thread, slot: WeaponSlot, how: Unpick, why: &str) {
    let Some((id, pick, installed)) = held(thread, player.id(), slot) else { return };
    if how != Unpick::LetGo {
        // Undo and Removed: out of the hands and the animation player before
        // it is moved (the native reader and remove then skip it).
        let done = native::put_away(player, &installed);
        log_gun(player, "put away", installed.gun(), Some(installed.id()), slot, done.text());
    }
    log_gun(player, if how == Unpick::Undo { "back to its drop" } else { "let go" }, installed.gun(),
            Some(installed.id()), slot, why);
    let outcome = native::restore(player, &installed);
    move_to(thread, id, |at| match at {
        At::Held { from, .. } if how == Unpick::Undo => At::Drop(from),
        At::Held { from, .. } => At::LetGo { from },
        other => other,
    });
    match outcome {
        Ok(()) => log_pick(if how == Unpick::Undo { Pickup::BackToDrop } else { Pickup::LetGo }, player, slot, pick, why),
        Err(refusal) => log_pick(Pickup::RestoreFailed, player, slot, pick, refusal.text()),
    }
}

/// `pickup.save` (base_player::serialize's start): the player's record.
pub fn on_save(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(player) = native::player(ctx, Site::Save) {
        let thread = ctx.thread();
        let record = located(&player).map_or(Record::EMPTY, |(world, place)| placed_at(thread, world, place).0);
        native::write_record(ctx, &record.encode());
    }
    Flow::Continue
}

/// `pickup.load` (base_player::deserialize's start): the player's record,
/// then its weapon slots made what the record says before the native readers run.
pub fn on_load(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let offset = native::load_offset(ctx);
    let bytes = native::read_record(ctx);
    let Some(player) = native::player(ctx, Site::Load) else { return Flow::Continue };
    if let Some(offset) = offset {
        breadcrumbs::reading(ctx.thread(), Reading::Player { place: player.place(), offset });
    }
    let record = match bytes.and_then(Record::decode) {
        Some(record) => record,
        None => {
            log(&[Text("a player state's record of place "), Dec(u32::from(player.place())),
                  Text(" does not decode (read as empty): "),
                  Text(if bytes.is_some() { "bad bytes" } else { "the state is too short" })]);
            Record::EMPTY
        }
    };
    let thread = ctx.thread();
    if let Some(current) = player.match_id() {
        forget_other_matches(thread, current);
    }
    if let Some((world, place)) = located(&player) {
        update_record(thread, world, place, |r| *r = record);
    }
    // A rollback to before its drop's end: a copy of its gun its drop again.
    if let (Some(gun), Some(place)) = (record.drop.available(), Place::new(player.place())) {
        revive(thread, place, |d| d.body == player.id(), gun.recipe, Ms(player.time()));
    }
    reconcile(&player, thread, record);
    Flow::Continue
}

/// `pickup.animation_restored` (base_player::deserialize after its tree is
/// restored from this game's history and its held object read, before the
/// held object's activate): the tree animates the object that was in those
/// hands then, the held object is the copy [`reconcile`] installed, which
/// another copy may be (its pick's taken by another place, a third pick, a
/// stray copy, a fresh cook). The game keeps the two the same by itself only
/// for a world from the network (resolve_links), and its per-tick
/// set_object_transform of the hands (0x2D904A) writes past the tree's
/// holders when the held object is not among them (the live 0x648efcd0).
/// So the tree's hands are bound to the held object here, as resolve_links
/// binds a world's: after every load that has an object in hands, it is the
/// tree's.
pub fn on_animation_restored(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(tree) = native::restored_tree(ctx) else { return Flow::Continue };
    let player = tree.player();
    let at = [Text("place "), Dec(u32::from(player.place())), Text(" at "), Dec(player.time()), Text(" ms: ")];
    match tree.hands() {
        TreeHands::Bound => {}
        // A refused reinstall (LoadedNotInstalled: the record's gun not had
        // or not installed): the game is out of step until a resync's world
        // (bound by resolve_links); the hands' transform is not written for
        // an empty hand, and the tree is left as restored.
        TreeHands::EmptyHands { names } => log_joined(&[&at, &[
            Text("the restored animation tree animates "), Hex(names.address()),
            Text(" in the hands, which hold nothing (a reinstall refused): left as restored")]]),
        TreeHands::Unbound { held, names } => {
            let written = tree.rebind(held);
            log_joined(&[&at, &[Text("the restored animation tree's hands bound from "),
                                Hex(names.map_or(0, ItemId::address)), Text(" to the held "),
                                Hex(held.id().address()), Text(" ("), Dec(written), Text(" fields)")]]);
        }
        // Only guns' copies change under a registry id: another class's held
        // object has no drivers of a gun's to bind to (never called).
        TreeHands::HeldNotWeapon { held, names } => log_joined(&[&at, &[
            Text("the restored animation tree animates "), Hex(names.map_or(0, ItemId::address)),
            Text(" in the hands, which hold "), Hex(held.address()), Text(", no gun: left as restored")]]),
        TreeHands::NoHandsHolder { held, animated: false } => log_joined(&[&at, &[
            Text("the restored animation tree has no holder for the hands, which hold "), Hex(held.id().address()),
            Text(" (not animated: no transform written)")]]),
        // No holder of the hands for an animated held object: its transform
        // would be written past the holders. A load from this game's history
        // reads the held id it saved with that tree, which names no object
        // when the tree has none.
        TreeHands::NoHandsHolder { held, animated: true } => {
            log_joined(&[&at, &[Text("the restored animation tree has no holder for the hands, which hold "),
                                Hex(held.id().address()), Text(": stopped before its transform is written past the holders")]]);
            panic!("a restored animation tree with no holder for the held object");
        }
    }
    Flow::Continue
}

/// Each weapon slot, and the pickup waiting for its switch, made what
/// `record` says: a picked or pending gun the record does not name goes back
/// to its drop (a rollback undoing its pickup), one it names is installed
/// (without the switch: the native reader switches the held object) or
/// registered (the reader resolves the pending id): taken back from what was
/// let go, or cooked anew from its recipe.
fn reconcile(player: &Player<'_>, thread: &Thread, record: Record) {
    let want = SLOTS.map(|slot| record.pick(slot));
    let pending_differs = pending_of(thread, player.id()).map(|p| p.1) != record.pending;
    if pending_differs {
        cancel(player, thread, Cancel::Loaded);
    }
    let differs: [bool; 2] = SLOTS.map(|s| held(thread, player.id(), s).map(|h| h.1) != want[usize::from(s == WeaponSlot::Second)]);
    for (slot, _) in SLOTS.into_iter().zip(differs).filter(|&(_, d)| d) {
        let back_to_pending = held(thread, player.id(), slot)
            .is_some_and(|h| record.pending.is_some_and(|p| p.slot == slot && p.pick == h.1));
        unpick(player, thread, slot, Unpick::Undo, if back_to_pending {
            "a loaded record from its holster: pending again below"
        } else {
            "a loaded record without it"
        });
    }
    for (slot, _) in SLOTS.into_iter().zip(differs).filter(|&(_, d)| d) {
        let Some(pick) = want[usize::from(slot == WeaponSlot::Second)] else { continue };
        let outcome = (|| {
            let (id, from) = gun_for(player, thread, slot, pick)?;
            let at = RegistryId::reserved(Place::new(player.place()).ok_or(Why::NoPlace)?, Role::Picked(slot));
            let installed = native::install(player, slot, id, pick.recipe.slot(), at, Mode::Load)
                .map_err(|f| Why::Install(f.refusal()))?;
            // Not the copy its pick had (that one in later-read hands, its pick
            // no longer remembered, a stray, a fresh cook): the copy the
            // history's tree names is not this one, which on_animation_restored
            // binds the tree to.
            let this = Taken { picker: player.id(), slot, pick };
            let exact = CACHE.with(thread, |cache| cache.iter().flatten().any(|e| e.gun.id() == id && e.served.had(this)));
            move_to(thread, id, |_| At::Held { picker: player.id(), slot, pick, installed, from });
            mark_held(thread, id, player.id(), true, slot, pick);
            log_gun(player, "a loaded record re-installed", installed.gun(), Some(installed.id()), slot, if exact {
                "no weapon call (the reader set_users it if held)"
            } else {
                "another copy than its pick had: no weapon call, its restored animation tree bound to it"
            });
            Ok::<_, Why>(())
        })();
        match outcome {
            Ok(()) => log_pick(Pickup::Loaded, player, slot, pick, ""),
            Err(why) => log_pick(Pickup::LoadedNotInstalled, player, slot, pick, why.text()),
        }
    }
    // The own gun's wear each pick hides, as the record keeps it.
    for slot in SLOTS {
        if let (Some(h), Some((_, _, installed))) = (record.held(slot), held(thread, player.id(), slot)) {
            native::set_own_wear(player, &installed, h.own);
        }
    }
    let Some(pending) = record.pending.filter(|_| pending_differs) else { return };
    let outcome = (|| {
        let (id, from) = gun_for(player, thread, pending.slot, pending.pick)?;
        let at = RegistryId::reserved(Place::new(player.place()).ok_or(Why::NoPlace)?, Role::Pending);
        let registered = native::register_pending(player, id, pending.pick.recipe.slot(), at, Select::ByReader)
            .map_err(Why::Install)?;
        move_to(thread, id, |_| At::Pending(Waiting { picker: player.id(), pending, registered, from }));
        mark_held(thread, id, player.id(), false, pending.slot, pending.pick);
        Ok::<_, Why>(registered)
    })();
    match outcome {
        Ok(registered) => log_registered("a loaded record: registered", player, pending, registered),
        Err(why) => log_pick(Pickup::PendingNotRegistered, player, pending.slot, pending.pick, why.text()),
    }
}
/// The gun a loaded record names for `player`'s `slot`: one this client has
/// ([`let_go`]). A world sent (0xE8: a late join, a resync) had the guns it
/// names that this client lacked cooked before its load
/// ([`before_world_load`]); a rollback's are this client's own. Else (a
/// replay's key frame, a cook that failed there) cooked anew from its recipe
/// and waited for, refused while a player was made since the last move
/// ([`Dispatch::Guarded`]: a late join's install must not run in a load);
/// so is one found still cooking (not made by [`before_world_load`]'s
/// deadline).
fn gun_for(player: &Player<'_>, thread: &Thread, slot: WeaponSlot, pick: Pick) -> Result<(CookId, DropOf), Why> {
    let world = located(player).map(|(world, _)| world);
    let (id, from) = match let_go(thread, world, player.id(), slot, pick) {
        Some(found) => found,
        None => {
            let cook_from = donor(player, pick.recipe).ok_or(Why::NoDonor)?;
            let from = cooked_from(pick.recipe, &cook_from).ok_or(Why::NoPlace)?;
            let id = ask(&cook_from, thread, pick.recipe, At::Drop(from))
                .ok_or(Why::Gun(Refused::NotAsked(Refusal::NoTicket)))?;
            (id, from)
        }
    };
    let deadline = Deadline::from_now(thread);
    wait_for(thread, id, pick.recipe, Dispatch::Guarded, deadline).map_err(Why::Gun)?;
    if let Recipe::Ladder(gun) = pick.recipe {
        register_ladder_through(player, thread, gun, Some((Dispatch::Guarded, deadline)))?;
    }
    Ok((id, from))
}

/// A gun this client has for `player`'s `slot` that `pick` names: the one it
/// let go, else an untaken drop's of the same recipe whose body left (or one
/// cooked for the world being loaded), else another idle copy of the recipe
/// (let go by another picker), else one lying in a drop in the world (the
/// same gun: a rollback gave it back to its drop), an open drop's last: that
/// copy is its drop's (a dead player holding a picked gun names the recipe
/// its own drop is cooked from).
fn let_go(thread: &Thread, world: Option<WorldKey>, player: PlayerId, slot: WeaponSlot, pick: Pick)
          -> Option<(CookId, DropOf)> {
    // A copy lying in a drop that is open (its body in the world, nobody took
    // it) is that drop's gun: taken for another pick only as the last resort
    // (a rollback that gave a pickup back to its drop finds its gun there).
    let open = |d: DropOf| world.is_some_and(|w| matches!(record_at(thread, w, d.place).drop, DropState::Open(_)));
    let this = Taken { picker: player, slot, pick };
    let idle_drops = CACHE.with(thread, |cache| {
        // A copy holding a gun other than its own is no gun of its recipe.
        let flat = || cache.iter().flatten().filter(|e| !native::stray(thread, e.gun.id(), e.recipe.slot()));
        // The copy this very pick had (let go, or back in its drop: a
        // rollback undoing its switch or its pickup), on every client the
        // copy its command took.
        flat().find_map(|e| match e.at {
            At::LetGo { from, .. } | At::Drop(from) if e.served.had(this) => Some((e.gun.id(), from)),
            _ => None,
        }).or_else(|| flat().find_map(|e| match e.at {
            At::Drop(d) if e.recipe == pick.recipe && d.lies != Lies::Current => Some((e.gun.id(), d)),
            _ => None,
        })).or_else(|| flat().find_map(|e| match e.at {
            At::LetGo { from, .. } if e.recipe == pick.recipe => Some((e.gun.id(), from)),
            _ => None,
        })).map(Ok).or_else(|| {
            // In the world: the ones whose drop is not open first (records read outside this lock).
            let mut lying = [None; 4];
            for (room, e) in lying.iter_mut().zip(flat().filter(|e| e.recipe == pick.recipe && matches!(e.at, At::Drop(_)))) {
                if let At::Drop(d) = e.at {
                    *room = Some((e.gun.id(), d));
                }
            }
            Some(Err(lying))
        })
    })?;
    match idle_drops {
        Ok(found) => Some(found),
        Err(lying) => lying.iter().flatten().find(|&&(_, d)| !open(d)).or_else(|| lying.iter().flatten().next()).copied(),
    }
}

/// The most picks a world can name: each place's two weapon slots and its
/// pickup waiting for its switch.
const NAMED: usize = 3 * PLACES as usize;

/// A world about to be loaded (0xE8: world_check's `world_load.unpacked` and
/// `world_load.raw`, once it parses; the handler process_dynamic_match_info,
/// outside any tick, before game_world_core::deserialize 0x2D0B70). Every
/// gun its players' records name that this client has no copy for (a late
/// joiner's first world: none) is cooked now from its recipe and waited for,
/// so that the records' readers ([`reconcile`] at `pickup.load`, inside the
/// load) find each one made ([`let_go`]) and never wait. A wait here runs the
/// game's callbacks as its frame's dispatch would ([`Dispatch::BeforeLoad`]):
/// a late join's install among them binds its slot before the world is
/// installed, between simulation updates, as at any frame's dispatch.
/// A named pick is one the reader keeps (the place's player holds it, or has
/// it pending, as the record says) or takes from the idle copies of its recipe
/// (in a drop or let go); the rest of each recipe is cooked.
pub fn before_world_load(load: &WorldLoad<'_>, frame: &Frame<'_>) -> bool {
    let thread = load.thread();
    let client = load.network_client();
    if let Some(current) = client.match_id() {
        forget_other_matches(thread, current);
    }
    let mut named = [None; NAMED];
    let mut count = 0;
    let mut drops = [None; PLACES as usize];
    let mut dropped = 0;
    // The places whose drop the world has open: their copies are those drops' guns, not idle.
    let mut open = [false; PLACES as usize];
    for (slot, state) in frame.states() {
        let Some(place) = Place::new(slot.index()) else { continue };
        let Some(record) = state.get(2..2 + Record::BYTES).and_then(|b| b.try_into().ok()).and_then(Record::decode)
        else { continue };
        open[usize::from(place.get())] = matches!(record.drop, DropState::Open(_));
        // An open drop this client has no copy of (a death it did not see):
        // its gun, so that its pickup never cooks or waits in a tick. A
        // picked gun's is cooked from its recipe's place.
        if let Some(recipe) = record.drop.available().map(|gun| gun.recipe)
            && body_drop(thread, place, recipe).is_none()
            && let Some(body) = client.player(u32::from(place.get()))
            && let Some(cook_from) = donor_in(&client, recipe, place) {
            let from = DropOf { place, body: body.id(), life: None, lies: Lies::Current };
            log_recipe("a world to load has the open drop", recipe, &[Text(" (of place "), Dec(u32::from(place.get())),
                                                                      Text("), which this client has no copy of: cooked \
                                                                            before the load")]);
            if let (Some(id), Some(room)) = (ask(&cook_from, thread, recipe, At::Drop(from)), drops.get_mut(dropped)) {
                *room = Some((id, recipe));
                dropped += 1;
            }
        }
        if record.picks.iter().all(Option::is_none) && record.pending.is_none() {
            continue;
        }
        let holder = client.player(u32::from(place.get())).map(|p| p.id());
        let keeps = |slot: WeaponSlot, pick: Pick| holder.is_some_and(|h| held(thread, h, slot).is_some_and(|(_, p, _)| p == pick));
        let mut needs = SLOTS.map(|slot| record.pick(slot).filter(|&pick| !keeps(slot, pick)).map(|pick| pick.recipe));
        let pending = record.pending
            .filter(|&pending| !holder.is_some_and(|h| pending_of(thread, h).is_some_and(|p| p.1 == pending)))
            .map(|pending| pending.pick.recipe);
        for recipe in needs.iter_mut().map(Option::take).chain([pending]).flatten() {
            if let Some(room) = named.get_mut(count) {
                *room = Some((recipe, place));
                count += 1;
            }
        }
    }
    let mut asked = [None; NAMED];
    let mut n = 0;
    for (k, named_at) in named.iter().enumerate() {
        let Some((recipe, holder)) = *named_at else { continue };
        // Each recipe once, at its first: how many it is named, how many idle copies there are.
        if named[..k].iter().flatten().any(|&(r, _)| r == recipe) {
            continue;
        }
        let wanted = named.iter().flatten().filter(|&&(r, _)| r == recipe).count();
        // An open drop's copy is not idle: it stays its drop's (the dead
        // holder of a picked gun names the same recipe).
        let mut idle = [None; NAMED];
        CACHE.with(thread, |cache| {
            let copies = cache.iter().flatten()
                .filter(|e| e.recipe == recipe && !native::stray(thread, e.gun.id(), recipe.slot()) && match e.at {
                    At::Drop(d) => !(d.lies == Lies::Current && open[usize::from(d.place.get())]),
                    At::LetGo { .. } => true,
                    _ => false,
                });
            for (room, e) in idle.iter_mut().zip(copies) {
                *room = Some(e.gun.id());
            }
        });
        let idle_count = idle.iter().flatten().count();
        // The idle copies the reader will take that are still cooking (Arms
        // Race's copies ahead, asked by the frames before) are waited for here
        // too: never in the load, where a wait is refused while a player was
        // made since the last move (a late joiner's first world).
        for id in idle.iter().flatten().take(wanted) {
            if matches!(gun_cook::cooked(thread, *id), Cooked::Cooking { .. }) && let Some(room) = asked.get_mut(n) {
                *room = Some((*id, recipe));
                n += 1;
            }
        }
        if wanted <= idle_count {
            continue;
        }
        let Some(donor) = donor_in(&client, recipe, holder) else {
            log_recipe("a world to load names", recipe, &[Text(": its place has no player to cook it from (the reader \
                                                                 will not install it)")]);
            continue;
        };
        for _ in idle_count..wanted {
            let Some(from) = cooked_from(recipe, &donor) else { break };
            log_recipe("a world to load names", recipe, &[Text(", which this client has no idle copy of: cooked before \
                                                                 the load")]);
            if let (Some(id), Some(room)) = (ask(&donor, thread, recipe, At::Drop(from)), asked.get_mut(n)) {
                *room = Some((id, recipe));
                n += 1;
            }
        }
    }
    // A late join can start with an advanced gun's animation IDs. Queue all of the named
    // copies first; registration and the remaining cooks then share the load's one deadline.
    let highest = named.iter().flatten().filter_map(|(recipe, holder)| match recipe {
        Recipe::Ladder(gun) => Some((*gun, *holder)),
        Recipe::Kit(_) | Recipe::Desk(_) => None,
    }).max_by_key(|(gun, _)| gun.get());
    let deadline = if highest.is_some() { Deadline::ladder_before_load(thread) } else { Deadline::from_now(thread) };
    if let Some((gun, place)) = highest
        && LAST_REGISTERED_GUN.get(thread) < gun.get()
    {
        // The first snapshot activates the places. Until then their prepared kits supply the guns.
        let Some(donor) = donor_in(&client, Recipe::Ladder(gun), place) else { return false };
        if let Err(why) = register_ladder_through(&donor, thread, gun, Some((Dispatch::BeforeLoad, deadline))) {
            log(&[Text("arms race: waiting to load the world until the ladder animations are ready: "), Text(why.text())]);
            return false;
        }
    }
    for (id, recipe) in asked.iter().flatten().chain(drops.iter().flatten()) {
        if let Err(refused) = wait_for(thread, *id, *recipe, Dispatch::BeforeLoad, deadline) {
            log_recipe("NOT made before the world's load:", *recipe, &[
                Text(" ("), Text(refused.text()), Text("; the record's reader waits for it, refused while a player \
                                                           was made since the last move)")]);
        }
    }
    true
}

/// `pickup.remove` (base_player::remove's entry): the removal of the
/// place's player from the world (flag 1, through player::remove 0x1F2870:
/// the respawn tick's 0x3169A0, a departure's 0x316BE0, a snapshot's kit
/// change 0x2D2A68 before the new kit's state is read) ends its life's
/// pickup state. Each weapon slot gets its own gun back first (so its unload
/// charges the own profile; a picked gun held stays held, and remove
/// deactivates it), its picked gun let go. Its drop stays, the gun alone
/// where it lay (the owner, 2026-11-02: until that player dies again; its
/// last pose kept for the prompt); a departed player's is refused, its place
/// out of the world (`peer`, the same in every game).
pub fn on_remove(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if !native::removing(ctx) {
        return Flow::Continue;
    }
    let Some(player) = native::player(ctx, Site::Remove) else { return Flow::Continue };
    let thread = ctx.thread();
    cancel(&player, thread, Cancel::Removal);
    let installs = SLOTS.map(|slot| held(thread, player.id(), slot).map(|h| h.2));
    let wears = located(&player).map(|(world, place)| {
        let record = record_at(thread, world, place);
        SLOTS.map(|slot| record.held(slot).map(|h| h.own))
    }).unwrap_or([None; 2]);
    for slot in SLOTS {
        unpick(&player, thread, slot, Unpick::Removed, "its removal (a respawn or a departure)");
    }
    // The own kit set aside comes back as the kit gives it, in every game alike.
    for (installed, wear) in installs.iter().zip(wears) {
        if let Some(installed) = installed {
            native::give_back_the_kit(&player, installed, wear);
        }
    }
    let Some((world, place)) = located(&player) else { return Flow::Continue };
    update_record(thread, world, place, |r| *r = r.respawned());
    if let Some(gun) = record_at(thread, world, place).drop.gun()
        && first_line(&REMOVALS_SAID, thread, usize::from(place.get()), player.spawned()) {
        log_recipe("its body left the world: the drop stays, alone,", gun.recipe,
                   &[Text(" of place "), Dec(u32::from(place.get())), Text(" at "), Dec(player.time()), Text(" ms")]);
    }
    Flow::Continue
}

// ---- the death and the pickup -----------------------------------------------------------------

/// The life whose death and whose removal each place's line last said: a
/// rollback runs both hooks again at each tick it simulates again, the same
/// death or removal at another time, and its line is said once a life. A
/// death's breadcrumb is recorded once a life too: recorded at every pass, one
/// death filled the crash report's ring 10 to 18 times (2026-11-26's report:
/// 864 of its 901 events).
static DEATHS_SAID: GameCell<[Option<u32>; PLACES as usize]> = GameCell::new([None; PLACES as usize]);
static REMOVALS_SAID: GameCell<[Option<u32>; PLACES as usize]> = GameCell::new([None; PLACES as usize]);

/// Whether `key` is not what `place`'s last line in `said` said (it is from
/// now on).
fn first_line<K: Copy + PartialEq>(said: &GameCell<[Option<K>; PLACES as usize]>, thread: &Thread, place: usize,
                                    key: K) -> bool {
    let mut lines = said.get(thread);
    let Some(last) = lines.get_mut(place) else { return true };
    if *last == Some(key) {
        return false;
    }
    *last = Some(key);
    said.set(thread, lines);
    true
}

/// The death of a player (composed from artefact_carry's `carry.client_death`,
/// the player still intact): its drop is the gun it held of its two weapon
/// slots, its own or one it picked (the owner, 2026-11-02), none when it held
/// anything else. The drop's gun is a copy of the record's recipe for it
/// ([`Record::death_drop`]: the pick's, the same on every client): a kept
/// idle copy re-used, else cooked from the recipe's place, unless its body's
/// is there (a rollback replaying the death). The ragdoll draws the gun in
/// its hands; the prompt's box is the copy's, the same gun.
pub fn died(player: &Player<'_>, thread: &Thread) {
    if first_line(&DEATHS_SAID, thread, usize::from(player.place()), player.spawned()) {
        breadcrumbs::record(thread, Crumb::Death { place: player.place(), life: player.spawned(), time: player.time() });
        log(&[Text("death hook: place "), Dec(u32::from(player.place())), Text(" life "), Dec(player.spawned()),
              Text(" at "), Dec(player.time()), Text(" ms")]);
    }
    // The only cancel of a pickup waiting for its switch (the gun in hands drawn again).
    cancel(player, thread, Cancel::Death);
    let Some((world, place)) = located(player) else { return };
    if let Some(current) = player.match_id() {
        forget_other_matches(thread, current);
    }
    let body = Body { player: player.id(), spawned: player.spawned() };
    let now = Ms(player.time());
    let holding = gun_cook::held_gun(player).zip(player.kit()).map(|(slot, kit)| {
        (slot, kit, crate::second_sights::dropped(thread, player, slot))
    });
    // Its drop replaces the one before (at most one a place).
    update_placed(thread, world, place, |r, b| {
        r.drop = match holding {
            // Arms Race (mode 20, patch 279) has no drops. In a range match only the desk
            // builds themselves are excluded, by Record::death_drop.
            Some((slot, kit, reload)) if !crate::arms_race::running(thread) =>
                r.death_drop(place, kit, slot, reload),
            _ => DropState::None,
        };
        *b = Some(body);
    });
    let dropped = record_at(thread, world, place).drop.available();
    if let Some(gun) = dropped && let Some(source) = acquired(player, gun.held) && let Some(seed) = player.match_id() {
        crate::reticle::live::dropped(thread, seed.get(), place, body.spawned, gun.held, source);
    }
    let recipe = dropped.map(|gun| gun.recipe);
    let this = |d: DropOf| d.body == body.player && d.life == Some(body.spawned);
    // A rollback replaying the death finds its copy.
    if let Some(recipe) = recipe && body_drop(thread, place, recipe).is_some_and(|(_, d)| this(d)) {
        return;
    }
    end_drop(thread, place, now);
    let Some(recipe) = recipe else { return };
    if revive(thread, place, this, recipe, now) {
        return;
    }
    let from = DropOf { place, body: body.player, life: Some(body.spawned), lies: Lies::Current };
    // Its own gun: from itself; a picked gun's: from the recipe's place.
    let own = matches!(recipe, Recipe::Kit(g) if g.place == place && player.kit() == Some(g.kit));
    let Some(cook_from) = (if own { Some(*player) } else { donor(player, recipe) }) else {
        log_recipe("NO player to cook from: no copy of", recipe, &[Text(" for the drop of place "),
                                                                   Dec(u32::from(place.get()))]);
        return;
    };
    match reuse(thread, cook_from.id(), recipe, from) {
        Some(gun) => log_recipe("re-using a kept copy of", recipe, &[Text(" for the drop of place "),
                                                                   Dec(u32::from(place.get())), Text(": gun "),
                                                                   Hex(gun.address())]),
        None => {
            ask(&cook_from, thread, recipe, At::Drop(from));
        }
    }
}

/// The place's drop ends at `now` (its next death replaced it): its copy,
/// and the drop any other copy came from (pending, held or let go: a
/// cancel or an undone pickup gives it back to that ended drop, not to the
/// place's next one).
fn end_drop(thread: &Thread, place: Place, now: Ms) {
    CACHE.with(thread, |cache| {
        for e in cache.iter_mut().flatten() {
            let (At::Drop(d) | At::Pending(Waiting { from: d, .. }) | At::Overdue(Waiting { from: d, .. })
                 | At::Held { from: d, .. } | At::LetGo { from: d, .. }) = &mut e.at else { continue };
            if d.place == place && d.lies == Lies::Current {
                d.lies = Lies::Ended { at: now };
            }
        }
    });
}

/// Every place's drop ends at `now`, in the match or out of it: no gun is left lying.
pub fn end_every_drop(thread: &Thread, world: WorldKey, now: u32) {
    for place in (0..PLACES).filter_map(Place::new) {
        update_record(thread, world, place, |record| record.drop = DropState::None);
        end_drop(thread, place, Ms(now));
    }
}

/// A copy of `recipe` that was `place`'s drop (`was` of the drop it was)
/// is its drop again (a rollback across its end), any other current one
/// ending; true when the place's drop has a copy of `recipe`.
fn revive(thread: &Thread, place: Place, was: impl Fn(DropOf) -> bool, recipe: Recipe, now: Ms) -> bool {
    let current = |e: &Entry| matches!(e.at, At::Drop(d) if d.place == place && d.lies == Lies::Current);
    let ended = |e: &Entry| matches!(e.at, At::Drop(d) if d.place == place && d.lies != Lies::Current && was(d))
        && !native::stray(thread, e.gun.id(), e.recipe.slot());
    CACHE.with(thread, |cache| {
        // One current copy a place, of its record's recipe.
        for e in cache.iter_mut().flatten().filter(|e| current(e) && e.recipe != recipe) {
            if let At::Drop(d) = &mut e.at {
                d.lies = Lies::Ended { at: now };
            }
        }
        if cache.iter().flatten().any(|e| current(e) && e.recipe == recipe) {
            return true;
        }
        let Some(e) = cache.iter_mut().flatten().find(|e| ended(e) && e.recipe == recipe) else {
            return false;
        };
        if let At::Drop(d) = &mut e.at {
            d.lies = Lies::Current;
        }
        true
    })
}

/// A copy a death's drop of its recipe may take, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Spare {
    /// Once registered or in hands, now idle: let go, or back in an ended
    /// drop (kept until its holder's destruction anyway).
    Idle,
    /// [`At::Kept`].
    Kept,
}

impl At {
    /// Whether a copy here, with `history`, is a [`Spare`]: never one in a
    /// drop still its place's, pending or in hands, nor an untaken drop's
    /// copy before it is kept (a rollback can still bring its drop back).
    fn spare(self, history: History) -> Option<Spare> {
        match (self, history) {
            (At::Kept { .. }, _) => Some(Spare::Kept),
            (At::LetGo { .. } | At::Drop(DropOf { lies: Lies::Ended { .. }, .. }), History::Registered { .. } | History::Used { .. }) =>
                Some(Spare::Idle),
            _ => None,
        }
    }
}

/// A spare copy of `recipe` cooked from `donor` ([`At::spare`]: an idle one
/// first, else a kept one) becomes the drop `from`'s gun; its address. Its
/// magazine and ammunition are set again by the pickup's switch
/// (Ammo::grant), as for a new cook's.
fn reuse(thread: &Thread, donor: PlayerId, recipe: Recipe, from: DropOf) -> Option<ItemId> {
    let id = CACHE.with(thread, |cache| {
        let (_, e) = cache.iter_mut().flatten()
            .filter(|e| e.donor == donor && e.recipe == recipe)
            .filter_map(|e| Some((e.at.spare(e.history)?, e)))
            .filter(|(_, e)| !native::stray(thread, e.gun.id(), recipe.slot()))
            .min_by_key(|&(spare, _)| spare)?;
        e.at = At::Drop(from);
        Some(e.gun.id())
    })?;
    native::gun_id(thread, id, recipe.slot())
}

/// The cook of `place`'s drop, of the recipe its record names, if this
/// client has it.
fn body_drop(thread: &Thread, place: Place, recipe: Recipe) -> Option<(CookId, DropOf)> {
    CACHE.with(thread, |cache| cache.iter().flatten().find_map(|e| match e.at {
        At::Drop(d) if d.place == place && d.lies == Lies::Current && e.recipe == recipe
            && !native::stray(thread, e.gun.id(), recipe.slot()) => Some((e.gun.id(), d)),
        _ => None,
    }))
}

/// The input's apply point (composed from artefact_carry's `carry.filter`,
/// before patch 78 filters the actions): a pickup command is played.
pub fn on_filter(player: &Player<'_>, thread: &Thread) {
    nudge(player, thread);
    if let Some(target) = weapon_pickup::command(player.input_actions()) {
        play(player, thread, target);
    }
}

/// The input's fire (0x20) and reload (0x40) bits.
const FIRE_AND_RELOAD: u32 = 0x20 | 0x40;

/// The owner (2026-11-01): E interrupts the firing. From the pickup's
/// command to its swap the player's fire and reload are cleared from the
/// actions as they are applied (keyed on the synced record's pending
/// pickup: every client, every replay alike). The held gun then ends its
/// current shot (the game's fire -> hide waits for the shot's animation,
/// 0.10b weapon_core.cpp 193/210), starts no other and no reload (reload ->
/// hide does not wait, line 185), is ready to be put away, and the game's
/// switch holsters it and draws the picked one. After the swap the actions
/// are the player's again. Composed from artefact_carry's `carry.filter`
/// after patch 78's filter, which writes the whole mask.
pub fn hold_fire(player: &Player<'_>, thread: &Thread) {
    let Some((world, place)) = located(player) else { return };
    if record_at(thread, world, place).pending.is_some() {
        player.suppress_actions(FIRE_AND_RELOAD);
    }
}

/// A pickup command played (on the input's apply point).
fn play(player: &Player<'_>, thread: &Thread, target: Place) {
    if let Some(current) = player.match_id() {
        forget_other_matches(thread, current);
    }
    match take(player, thread, target) {
        Ok((pending, registered)) => {
            log_registered("took (the gun in hands holstering)", player, pending, registered);
            log_gun(player, "registered pending", registered.gun(), Some(registered.id()), pending.slot, "");
        }
        Err(why) => log(&[Text("place "), Dec(u32::from(player.place())), Text(" asked for the gun of place "),
                          Dec(u32::from(target.get())), Text(" at "), Dec(player.time()), Text(" ms: refused, "),
                          Text(why.text())]),
    }
}

/// A pickup played (the owner: committed at the command, the holster only
/// its animation): every check of its install made now, the drop taken,
/// the gun the picker's pending object under its own registry id; the
/// game's switch holsters the gun in hands and [`on_switch`] installs it.
fn take(player: &Player<'_>, thread: &Thread, target: Place) -> Result<(Pending, Registered), Why> {
    let (world, place) = located(player).ok_or(Why::NoPlace)?;
    let theirs = record_at(thread, world, target);
    let picker = picker_of(player, place).ok_or(Why::NoPlace)?;
    // The rule without the gun first (a pistol refuses least): no cook is
    // waited for a refusal.
    weapon_pickup::decide(picker, theirs.drop, |_| Handedness::One).map_err(Why::Rule)?;
    let Some(gun) = theirs.drop.available() else { return Err(Why::Rule(weapon_pickup::Refusal::NotAvailable)) };
    let recipe = gun.recipe;
    let body = peer(player, target).ok_or(Why::NoDonor)?;
    let (cook, from) = match body_drop(thread, target, recipe) {
        Some((id, from)) => (wait_for(thread, id, recipe, Dispatch::Guarded, Deadline::from_now(thread)).map_err(Why::Gun)?, from),
        // A death this client did not see (it joined after): cooked now,
        // from the recipe's place (a picked gun's donor).
        None => {
            let from = DropOf { place: target, body: body.id(), life: None, lies: Lies::Current };
            let cook_from = donor(player, recipe).ok_or(Why::NoDonor)?;
            let id = ask(&cook_from, thread, recipe, At::Drop(from)).ok_or(Why::Gun(Refused::NotAsked(Refusal::NoTicket)))?;
            (wait_for(thread, id, recipe, Dispatch::Guarded, Deadline::from_now(thread)).map_err(Why::Gun)?, from)
        }
    };
    // The copy's gun is in its recipe's slot of its cooked inventory; the
    // magazine is the body's gun's, in the slot it held it in, while the
    // body is in the world; a gun alone gets a full one.
    let incoming = native::handedness(thread, cook, recipe.slot()).ok_or(Why::Install(native::Refusal::NoCookedGun))?;
    let into = weapon_pickup::decide(picker, theirs.drop, |_| incoming).map_err(Why::Rule)?;
    let magazine = match gun.lying {
        Lying::OnBody => body.magazine(gun.held),
        Lying::Alone => None,
    };
    // Everything the switch's install needs, checked now: the switch cannot be refused.
    let replaced = held(thread, player.id(), into).map(|h| h.2);
    let ids = (RegistryId::reserved(place, Role::Picked(into)), RegistryId::reserved(place, Role::Pending));
    native::can_install(player, into, cook, recipe.slot(), ids, replaced.as_ref()).map_err(Why::Install)?;
    let registered = native::register_pending(player, cook, recipe.slot(), ids.1, Select::Now).map_err(Why::Install)?;
    // As a weapon key: the switch is looked at this tick (the hide starts now).
    player.select_animations_now();
    let pending = Pending { reload: gun.reload, slot: into, from: target, pick: Pick { taken: Ms(player.time()), recipe }, magazine };
    move_to(thread, cook, |_| At::Pending(Waiting { picker: player.id(), pending, registered, from }));
    mark_held(thread, cook, player.id(), false, pending.slot, pending.pick);
    update_record(thread, world, place, |r| r.pending = Some(pending));
    update_record(thread, world, target, |r| r.drop = r.drop.taken());
    if into == WeaponSlot::First {
        crate::range_desk::picked_primary(thread, place);
    }
    Ok((pending, registered))
}

/// How long a pickup waits for the game's switch before it asks the game,
/// every tick, to look at it again (m_need_to_select_animations): the
/// fallback for a switch the game was never asked to look at. The swap is
/// still the game's own, when the gun in hands is ready to be put away
/// (is_ready_to_be_deactivated): never forced. A gun firing is not ready
/// (the game's fire -> hide transition waits for the trigger and its
/// animation, as for a 1/2 key), and a gun put away before it is ready
/// keeps animation intervals forget_active_object does not drop: their
/// events reached it with no user (the 83Lb41 crashes, both after a forced
/// swap at this deadline).
const SWITCH_DEADLINE_MS: u32 = 3_000;

/// `pickup.tick_active` (tick_active_object's entry, each player each
/// tick): a pickup waiting for its switch keeps the picked gun the pending
/// object (a weapon key, or anything else that set another, is ignored until
/// the swap: the pending object and the inventory's selected slot +170h are
/// put back).
pub fn on_tick_active(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(player) = native::player(ctx, Site::TickActive) else { return Flow::Continue };
    let Some((_, pending, registered, _)) = pending_of(thread, player.id()) else { return Flow::Continue };
    if !player.pending_is(&registered) {
        native::select_pending(&player, &registered, pending.slot);
        log_pick(Pickup::Ignored, &player, pending.slot, pending.pick, "");
    }
    Flow::Continue
}

/// At the input's apply point, each tick: a pickup waiting for its switch
/// past [`SWITCH_DEADLINE_MS`] asks the game to look at the switch this tick
/// (m_need_to_select_animations, as a changed input does); logged once.
fn nudge(player: &Player<'_>, thread: &Thread) {
    let Some((cook, pending, _, _)) = pending_of(thread, player.id()) else { return };
    if Ms(player.time()).since(pending.pick.taken) < SWITCH_DEADLINE_MS {
        return;
    }
    player.select_animations_now();
    let mut first = false;
    move_to(thread, cook, |at| match at {
        At::Pending(waiting) => {
            first = true;
            At::Overdue(waiting)
        }
        other => other,
    });
    if first {
        log_pick(Pickup::Waiting, player, pending.slot, pending.pick, "");
    }
}

/// `pickup.switch` (tick_active_object's switch: the gun in hands is
/// holstered): the picked gun pending takes its slot, the switch's calls
/// made here; on a defensive refusal the pickup is cancelled and the native
/// switch draws the gun in hands again.
pub fn on_switch(ctx: &mut Context<'_>) -> Flow<WeaponPickupOnSwitchExit> {
    let thread = ctx.thread();
    let Some(player) = native::player(ctx, Site::Switch) else { return Flow::Continue };
    match switch(&player, thread) {
        Some(true) => Flow::Exit(WeaponPickupOnSwitchExit::Switched),
        Some(false) | None => Flow::Continue,
    }
}

/// `player`'s pickup waiting for its switch installed now: Some(true)
/// switched (or, refused after the gun in hands was put away, that gun drawn
/// again: done either way), Some(false) refused before anything changed
/// (cancelled: the held object stays, the pending one is it again; the
/// native switch draws it), None no pickup waits.
fn switch(player: &Player<'_>, thread: &Thread) -> Option<bool> {
    let (cook, pending, registered, from) = pending_of(thread, player.id())?;
    let (world, place) = located(player)?;
    let replaced = held(thread, player.id(), pending.slot);
    let mode = match &replaced {
        Some((_, _, installed)) => Mode::Replace(pending.magazine, installed, &registered),
        None => Mode::Switch(pending.magazine, &registered),
    };
    let id = RegistryId::reserved(place, Role::Picked(pending.slot));
    let installed = match native::install(player, pending.slot, cook, pending.pick.recipe.slot(), id, mode) {
        Ok(installed) => installed,
        Err(Failure::Refused(refusal)) => {
            // Nothing changed: the native switch draws the gun in hands again.
            cancel(player, thread, Cancel::Refused(refusal));
            return Some(false);
        }
        Err(Failure::Redrawn(refusal)) => {
            // Drawn again here: the native switch must not run.
            cancel(player, thread, Cancel::Refused(refusal));
            return Some(true);
        }
    };
    log_gun(player, "installed at the switch (put away first: deactivate(1) + forget_active_object)", installed.gun(),
            Some(installed.id()), pending.slot, "");
    log_gun(player, "out of hands at the switch", replaced.as_ref().map_or(installed.own_gun(), |r| r.2.gun()),
            replaced.as_ref().map(|r| r.2.id()), pending.slot, if replaced.is_some() { "the replaced pick, let go" }
            else { "the own gun, hidden" });
    mark_held(thread, cook, player.id(), true, pending.slot, pending.pick);
    if let Some((old, pick, _)) = replaced {
        move_to(thread, old, |at| match at {
            At::Held { from, .. } => At::LetGo { from },
            other => other,
        });
        log_pick(Pickup::Replaced, player, pending.slot, pick, "");
    }
    move_to(thread, cook, |_| At::Held { picker: player.id(), slot: pending.slot, pick: pending.pick, installed, from });
    update_record(thread, world, place, |r| {
        r.set_pick(pending.slot, Some(Held { pick: pending.pick, own: installed.own_wear() }));
        r.pending = None;
    });
    crate::second_sights::picked(thread, player, pending.slot, pending.reload);
    if matches!(pending.pick.recipe, Recipe::Kit(_)) && let Some(seed) = player.match_id() {
        use weapon_pickup::reticle::{Acquired, CopyId};
        let copy = CopyId { slot: pending.slot, acquired: Acquired::Pickup(pending.pick.taken) };
        crate::reticle::live::picked(thread, seed.get(), place, copy, from.place, from.life);
    }
    log_pick(Pickup::Switched, player, pending.slot, pending.pick, "");
    log_installed(player, pending.magazine, &installed);
    // Arms Race's ladder gun: its stack holds the weapon slot's bags at once,
    // as the crate fills it (`arms-race.md`: "as many clips as the kit's ammo
    // bags take"), the magazine granted inside.
    if matches!(pending.pick.recipe, Recipe::Ladder(_) | Recipe::Desk(_)) {
        log_refill(player, &native::refill(player, &installed));
    }
    Some(true)
}

// ---- Arms Race's ladder gun (patch 279, docs/notes/arms-race.md "A gun in the hands") ----------

/// The ladder gun a place's slot 7 holds as its record says (None: the
/// kit's own gun, the ladder's gun 0).
fn ladder_held(record: &Record) -> Option<LadderGun> {
    match record.pick(WeaponSlot::First)?.recipe {
        Recipe::Ladder(gun) => Some(gun),
        Recipe::Kit(_) | Recipe::Desk(_) => None,
    }
}

/// The ladder gun each place's start last waited for in vain: the switch to
/// it takes only a made copy from then on (one stall at most; that game
/// differs, and the resync's world brings the pick).
static LADDER_WAITED: GameCell<[Option<LadderGun>; PLACES as usize]> = GameCell::new([None; PLACES as usize]);

/// The kit registers gun zero. Append subsequent clips in ladder order so IDs in saved
/// animation trees are identical even when clients finish resource requests in different orders.
static LAST_REGISTERED_GUN: GameCell<u8> = GameCell::new(0);

fn register_ladder_through(player: &Player<'_>, thread: &Thread, target: LadderGun, wait: Option<(Dispatch, Deadline)>) -> Result<(), Why> {
    let first = LAST_REGISTERED_GUN.get(thread) + 1;
    if first > target.get() {
        return Ok(());
    }
    let mut cooks = [None; LadderGun::GUNS as usize];
    for gun in (first..=target.get()).filter_map(LadderGun::new) {
        let recipe = Recipe::Ladder(gun);
        let existing = CACHE.with(thread, |cache| cache.iter().flatten()
            .find(|e| e.recipe == recipe && !native::stray(thread, e.gun.id(), WeaponSlot::First))
            .map(|e| e.gun.id()));
        let cook = match existing {
            Some(id) => id,
            None => {
                let from = cooked_from(recipe, player).ok_or(Why::NoDonor)?;
                ask(player, thread, recipe, At::LetGo { from }).ok_or(Why::Gun(Refused::NotAsked(Refusal::NoTicket)))?
            }
        };
        cooks[usize::from(gun.get())] = Some((gun, cook));
    }
    for (gun, cook) in cooks.into_iter().flatten() {
        if let Some((how, deadline)) = wait {
            wait_for(thread, cook, Recipe::Ladder(gun), how, deadline).map_err(Why::Gun)?;
        } else if !matches!(gun_cook::cooked(thread, cook), Cooked::Made { .. }) {
            break;
        }
        let ids = native::register_ladder_clips(player, cook).map_err(Why::Install)?;
        LAST_REGISTERED_GUN.set(thread, gun.get());
        log(&[Text("arms race: registered animations for ladder gun "), Dec(u32::from(gun.get())),
              Text(", registry now has "), Dec(ids), Text(" clips")]);
    }
    Ok(())
}

/// The ladder gun and life whose switch refusal each place last logged (a refusal is met
/// again at each tick: said once).
static LADDER_SAID: GameCell<[Option<(LadderGun, u32)>; PLACES as usize]> = GameCell::new([None; PLACES as usize]);

/// Arms Race's reconcile (`arms_race::on_player_tick`, base_player::tick's
/// entry, each tick of each living player in the world): slot 7 made its
/// rung's gun `want` (None: the kit's own, the ladder's gun 0), from the
/// world alone (the record's pick and pending pickup, the hands), so every
/// game, a rollback's replay and a loaded world's next tick agree. A gun
/// other than the rung's starts the switch to it as a pickup's command does
/// (no drop is taken): the copy registered under the place's pending id and
/// made the pending object, the record's pending pickup set, the switch
/// looked at now; the game's own switch holsters the gun in hands
/// ([`on_tick_active`] keeps the copy pending, [`hold_fire`] lets the
/// trigger go) and [`on_switch`] installs it. Nothing while a switch is under
/// way, or while the hands are not settled on slot 7's gun (a medkit in use:
/// a later tick, the same in every game). No demotion: a ladder gun is never
/// given back for the kit's own.
pub fn ladder_arm(player: &Player<'_>, thread: &Thread, want: Option<LadderGun>) {
    let Some((world, place)) = located(player) else { return };
    let record = record_at(thread, world, place);
    let Some(want) = want.filter(|&want| record.pending.is_none() && ladder_held(&record) != Some(want)) else { return };
    if player.hands() != Hands::Gun(WeaponSlot::First) {
        return;
    }
    let pick = Pick { taken: Ms(player.time()), recipe: Recipe::Ladder(want) };
    match start_ladder(player, thread, world, place, pick) {
        Ok((pending, registered)) => log_registered("arms race: the rung's gun (the gun in hands holstering)", player,
                                                    pending, registered),
        Err(why) if first_line(&LADDER_SAID, thread, usize::from(place.get()), (want, player.spawned())) => log(&[
            Text("place "), Dec(u32::from(place.get())), Text(" at "), Dec(player.time()),
            Text(" ms: arms race: the switch to the ladder's gun "), Dec(u32::from(want.get())), Text(" NOT started, "),
            Text(why.text())]),
        Err(_) => {}
    }
}

/// The switch to the ladder pick `pick` started for `player` (every check its
/// install makes, made now, as [`take`]'s).
fn start_ladder(player: &Player<'_>, thread: &Thread, world: WorldKey, place: Place, pick: Pick)
                -> Result<(Pending, Registered), Why> {
    let copy = ladder_copy(player, thread, place, WeaponSlot::First, pick)?;
    start_slot_7(player, thread, world, place, pick, copy)
}

/// The switch to `pick` in slot 7 started with its made copy `cook` (Arms Race's ladder gun, the
/// range desk's build): every check its install makes, made now, as [`take`]'s; the copy the
/// place's pending object, the switch looked at this tick.
fn start_slot_7(player: &Player<'_>, thread: &Thread, world: WorldKey, place: Place, pick: Pick,
                (cook, from): (CookId, DropOf)) -> Result<(Pending, Registered), Why> {
    let slot = WeaponSlot::First;
    let replaced = held(thread, player.id(), slot).map(|h| h.2);
    let ids = (RegistryId::reserved(place, Role::Picked(slot)), RegistryId::reserved(place, Role::Pending));
    native::can_install(player, slot, cook, pick.recipe.slot(), ids, replaced.as_ref()).map_err(Why::Install)?;
    let registered = native::register_pending(player, cook, pick.recipe.slot(), ids.1, Select::Now).map_err(Why::Install)?;
    // As a weapon key: the switch is looked at this tick (the hide starts now).
    player.select_animations_now();
    let pending = Pending { reload: PairReload::Swap, slot, from: place, pick, magazine: None };
    move_to(thread, cook, |_| At::Pending(Waiting { picker: player.id(), pending, registered, from }));
    mark_held(thread, cook, player.id(), false, slot, pick);
    update_record(thread, world, place, |r| r.pending = Some(pending));
    Ok((pending, registered))
}

/// An idle copy of `this` pick's recipe (let go, or in a drop long ended): the
/// one this very pick had (a rollback undoing its start or its switch: on every
/// game the copy its start took), else a made one, else one still cooking.
fn idle_copy(thread: &Thread, this: Taken) -> Option<(CookId, DropOf)> {
    let pick = this.pick;
    CACHE.with(thread, |cache| {
        let idle = |e: &&Entry| e.recipe == pick.recipe && !native::stray(thread, e.gun.id(), pick.recipe.slot())
            && matches!(e.at, At::LetGo { .. } | At::Drop(DropOf { lies: Lies::Ended { .. }, .. }));
        let made = |e: &&Entry| matches!(gun_cook::cooked(thread, e.gun.id()), Cooked::Made { .. });
        let copies = || cache.iter().flatten().filter(idle);
        copies().find(|e| e.served.had(this)).or_else(|| copies().find(made)).or_else(|| copies().next())
            .and_then(|e| match e.at {
                At::LetGo { from } | At::Drop(from) => Some((e.gun.id(), from)),
                _ => None,
            })
    })
}

/// A made copy of the ladder pick `pick` for `player`'s `slot`: an idle one
/// ([`idle_copy`]: the copies ahead make one still cooking the exception, waited
/// for in a tick), else one cooked now from the player's own profile and waited for.
fn ladder_copy(player: &Player<'_>, thread: &Thread, place: Place, slot: WeaponSlot, pick: Pick)
               -> Result<(CookId, DropOf), Why> {
    let Recipe::Ladder(gun) = pick.recipe else { return Err(Why::NoPlace) };
    let (id, from) = match idle_copy(thread, Taken { picker: player.id(), slot, pick }) {
        Some(found) => found,
        None => {
            let from = cooked_from(pick.recipe, player).ok_or(Why::NoPlace)?;
            (ask(player, thread, pick.recipe, At::LetGo { from }).ok_or(Why::Gun(Refused::NotAsked(Refusal::NoTicket)))?, from)
        }
    };
    let mut waited = LADDER_WAITED.get(thread);
    let Some(last) = waited.get_mut(usize::from(place.get())) else { return Err(Why::NoPlace) };
    if *last == Some(gun) && !matches!(gun_cook::cooked(thread, id), Cooked::Made { .. }) {
        return Err(Why::Gun(Refused::Timeout));
    }
    match wait_for(thread, id, pick.recipe, Dispatch::Guarded, Deadline::from_now(thread)) {
        Ok(id) => {
            register_ladder_through(player, thread, gun, Some((Dispatch::Guarded, Deadline::from_now(thread))))?;
            Ok((id, from))
        },
        Err(refused) => {
            *last = Some(gun);
            LADDER_WAITED.set(thread, waited);
            Err(Why::Gun(refused))
        }
    }
}

/// Arms Race's spawn (`arms_race::on_spawn_gun`: base_player::initialize
/// after setup_from_profile, before it takes slot 7's gun in hand): a place
/// on a ladder gun's rung respawns holding it ("at respawn he holds his
/// current rung's gun"). The copy is installed in slot 7 before anything is
/// in hands ([`Mode::Spawn`]: no weapon call of ours, a spawned gun's state),
/// and the spawn takes it in hand as the kit's own gun (inventory::action,
/// set_user, initialize, activate; the spawn's seed). The removal before it
/// (base_player::remove(1)) let the place's last pick go, so the record has
/// none: the pick now, the same in every game (the spawn is the respawn
/// rule's, simulated in every game and again by a rollback).
pub fn ladder_spawn(player: &Player<'_>, thread: &Thread, gun: LadderGun) {
    let pick = Pick { taken: Ms(player.time()), recipe: Recipe::Ladder(gun) };
    spawn_slot_7(player, thread, pick, ("arms race", "arms race: installed at the spawn (taken in hand by the spawn)"),
                 |place| ladder_copy(player, thread, place, WeaponSlot::First, pick));
}

/// The spawn of `player` holding `pick` in slot 7 (Arms Race's ladder gun, the range desk's
/// build; `what` names it and its install in the log): its copy (`copy`) installed before anything is in hands
/// ([`Mode::Spawn`]), the pick the record's, the same in every game.
fn spawn_slot_7(player: &Player<'_>, thread: &Thread, pick: Pick, (what, installed_line): (&str, &str),
                copy: impl FnOnce(Place) -> Result<(CookId, DropOf), Why>) {
    let Some((world, place)) = located(player) else { return };
    let slot = WeaponSlot::First;
    let record = record_at(thread, world, place);
    if record.pick(slot).is_some() || record.pending.is_some() {
        log(&[Text("place "), Dec(u32::from(place.get())), Text(" at "), Dec(player.time()), Text(" ms: "), Text(what),
              Text(": a spawn whose record still has a pick (no removal before it): its gun left")]);
        return;
    }
    let outcome = (|| {
        let (cook, from) = copy(place)?;
        let id = RegistryId::reserved(place, Role::Picked(slot));
        let installed = native::install(player, slot, cook, pick.recipe.slot(), id, Mode::Spawn)
            .map_err(|f| Why::Install(f.refusal()))?;
        move_to(thread, cook, |_| At::Held { picker: player.id(), slot, pick, installed, from });
        mark_held(thread, cook, player.id(), true, slot, pick);
        update_record(thread, world, place, |r| r.set_pick(slot, Some(Held { pick, own: installed.own_wear() })));
        Ok::<_, Why>(installed)
    })();
    match outcome {
        Ok(installed) => {
            log_gun(player, installed_line, installed.gun(), Some(installed.id()), slot, "");
            log_installed(player, None, &installed);
        }
        Err(why) => log(&[Text("place "), Dec(u32::from(place.get())), Text(" at "), Dec(player.time()), Text(" ms: "),
                          Text(what), Text(": the spawn's gun, "), recipe_pieces(pick.recipe)[0], recipe_pieces(pick.recipe)[1],
                          Text(" NOT installed (the kit's own gun in hand), "), Text(why.text())]),
    }
}

// ---- the shooting range desk's build (shooting-range-desk.md, 2.7) ------------------------------

/// The desk build a place's slot 7 holds as its record says (None: the kit's own gun).
fn desk_held(record: &Record) -> Option<DeskBuild> {
    match record.pick(WeaponSlot::First)?.recipe {
        Recipe::Desk(build) => Some(build),
        Recipe::Kit(_) | Recipe::Ladder(_) => None,
    }
}

/// The build and life whose switch refusal each place last logged (met again each tick: said once).
static DESK_SAID: GameCell<[Option<(DeskBuild, u32)>; PLACES as usize]> = GameCell::new([None; PLACES as usize]);

/// The range desk's reconcile (`range_desk::on_player_tick`, base_player::tick's entry, each tick
/// of each living player in the world): slot 7 made the place's chosen build `want` from the world
/// alone (the record's pick and pending pickup, the hands), as [`ladder_arm`] makes the rung's gun:
/// the switch started as a pickup's command starts it, the game's own holster and draw. Nothing
/// while a switch is under way or while the hands are not settled on slot 7's gun (the next tick,
/// the same in every game).
pub fn desk_arm(player: &Player<'_>, thread: &Thread, want: DeskBuild) {
    let Some((world, place)) = located(player) else { return };
    let record = record_at(thread, world, place);
    if record.pending.is_some() || desk_held(&record) == Some(want) || player.hands() != Hands::Gun(WeaponSlot::First) {
        return;
    }
    let pick = Pick { taken: Ms(player.time()), recipe: Recipe::Desk(want) };
    let started = desk_copy(player, thread, WeaponSlot::First, pick)
        .and_then(|copy| start_slot_7(player, thread, world, place, pick, copy));
    match started {
        Ok((pending, registered)) => log_registered("the range desk's build (the gun in hands holstering)", player,
                                                    pending, registered),
        Err(why) if first_line(&DESK_SAID, thread, usize::from(place.get()), (want, player.spawned())) => log(&[
            Text("place "), Dec(u32::from(place.get())), Text(" at "), Dec(player.time()),
            Text(" ms: the switch to the desk's build "), Dec(u32::from(want.get())), Text(" NOT started, "), Text(why.text())]),
        Err(_) => {}
    }
}

/// The range desk's spawn (`range_desk::on_spawn_gun`): a place with a chosen build respawns
/// holding it, as [`ladder_spawn`] a rung's gun.
pub fn desk_spawn(player: &Player<'_>, thread: &Thread, build: DeskBuild) {
    let pick = Pick { taken: Ms(player.time()), recipe: Recipe::Desk(build) };
    spawn_slot_7(player, thread, pick, ("the range desk", "the range desk: installed at the spawn (taken in hand by the spawn)"),
                 |_| desk_copy(player, thread, WeaponSlot::First, pick));
}

/// A made copy of the desk pick `pick` for `player`'s `slot`: an idle one ([`idle_copy`]: listed
/// builds have one from their listing, `desk_listed`), else one cooked now from the player's own
/// profile; waited for in the tick.
fn desk_copy(player: &Player<'_>, thread: &Thread, slot: WeaponSlot, pick: Pick) -> Result<(CookId, DropOf), Why> {
    let (id, from) = match idle_copy(thread, Taken { picker: player.id(), slot, pick }) {
        Some(found) => found,
        None => {
            let from = cooked_from(pick.recipe, player).ok_or(Why::NoPlace)?;
            (ask(player, thread, pick.recipe, At::LetGo { from }).ok_or(Why::Gun(Refused::NotAsked(Refusal::NoTicket)))?, from)
        }
    };
    wait_for(thread, id, pick.recipe, Dispatch::Guarded, Deadline::from_now(thread)).map_err(Why::Gun)?;
    Ok((id, from))
}

/// Only after the server commits this exact build, move the local player's unregistered
/// preview to the same cache and state as a finished listing cook. No extra copy on a
/// repeated choice or a rollback. Registration still happens in the world's list order.
pub fn desk_prepared(player: &Player<'_>, thread: &Thread, build: DeskBuild, gun: Gun) {
    let recipe = Recipe::Desk(build);
    let Some(of) = player.match_id() else { return };
    let Some(from) = cooked_from(recipe, player) else { return };
    forget_other_matches(thread, of);
    let slot = WeaponSlot::First;
    let pick = Pick { taken: Ms(player.time()), recipe };
    if held(thread, player.id(), slot).is_some_and(|(_, p, _)| p.recipe == recipe)
        || idle_copy(thread, Taken { picker: player.id(), slot, pick })
            .is_some_and(|(id, _)| matches!(gun_cook::cooked(thread, id), Cooked::Made { .. }))
    {
        return;
    }
    let entry = Entry { gun, of, recipe, donor: player.id(), at: At::LetGo { from },
                        report: Report::Asked { memory: None }, history: History::Fresh, served: Served::NONE };
    if cache_copy(thread, entry).is_some() {
        log_recipe("reused the prepared gun for", recipe, &[]);
    }
}

/// A build listed at a place's tick (`range_desk::on_place_tick`, every game alike) or named by a
/// world before its load (`how` [`Dispatch::BeforeLoad`]): a copy cooked from `player`'s profile and
/// waited for, then, when `register` (the next build of the list this game has not registered), its
/// gun's clips registered as Arms Race registers a ladder gun's: a world names a clip by its rank in
/// the registry, which every game builds in the list's order (`shooting-range-desk.md`, 2.8). The
/// registry's ids after it.
pub fn desk_listed(player: &Player<'_>, thread: &Thread, build: DeskBuild, register: bool, before_load: bool)
                   -> Result<Option<u32>, &'static str> {
    let recipe = Recipe::Desk(build);
    let (how, deadline) = match before_load {
        true => (Dispatch::BeforeLoad, Deadline::ladder_before_load(thread)),
        false => (Dispatch::Guarded, Deadline::from_now(thread)),
    };
    let existing = CACHE.with(thread, |cache| cache.iter().flatten()
        .find(|e| e.recipe == recipe && !native::stray(thread, e.gun.id(), WeaponSlot::First))
        .map(|e| e.gun.id()));
    let cook = match existing {
        Some(id) => id,
        None => {
            let from = cooked_from(recipe, player).ok_or(Why::NoPlace.text())?;
            ask(player, thread, recipe, At::LetGo { from }).ok_or(Refusal::NoTicket.text())?
        }
    };
    wait_for(thread, cook, recipe, how, deadline).map_err(Refused::text)?;
    if !register {
        return Ok(None);
    }
    native::register_ladder_clips(player, cook).map(Some).map_err(native::Refusal::text)
}

/// A listed build whose clips a listing could not register (its cook not made within the wait):
/// registered now if a copy of it is made, with no wait. The registry's ids after it; None while
/// no copy is made.
pub fn desk_register_made(player: &Player<'_>, thread: &Thread, build: DeskBuild) -> Option<Result<u32, &'static str>> {
    let recipe = Recipe::Desk(build);
    let made = CACHE.with(thread, |cache| cache.iter().flatten()
        .find(|e| e.recipe == recipe && !native::stray(thread, e.gun.id(), WeaponSlot::First)
            && matches!(gun_cook::cooked(thread, e.gun.id()), Cooked::Made { .. }))
        .map(|e| e.gun.id()))?;
    Some(native::register_ladder_clips(player, made).map_err(native::Refusal::text))
}

/// What Arms Race's copies ahead are kept for at a place: the ladder gun its
/// rung puts in slot 7 (`rung`: None for the kit's own, or the battery), and
/// the one it may reach soon (`next`: one kill to go on its rung).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LadderPlace {
    pub place: Place,
    pub rung: Option<LadderGun>,
    pub next: Option<LadderGun>,
}

/// Arms Race's copies ahead (`arms_race::on_after_move`, once a frame,
/// outside any tick): for each ladder gun at least one copy (its models,
/// textures and animations loaded before anyone reaches it: from the match's
/// first frame), and an idle copy for each place that may reach it soon and
/// for each place on its rung without it in slot 7 (nor pending), so that a
/// switch or a spawn takes a made copy and never cooks in a tick. Cooked in
/// the background from the first of `places`' players (every profile holds
/// the ladder alike). Copies are kept to the match's end (keep and reuse:
/// one let go is the next place's), the ones never in hands freed then
/// ([`release_ladder_spares`]).
pub fn ladder_upkeep(client: &NetworkClient<'_>, thread: &Thread, world: WorldKey, places: &[Option<LadderPlace>]) {
    let places = || places.iter().flatten();
    let Some(donor) = places().find_map(|p| client.player(u32::from(p.place.get()))) else { return };
    let holds = |place: Place, gun: LadderGun| {
        let record = record_at(thread, world, place);
        ladder_held(&record) == Some(gun) || record.pending.is_some_and(|p| p.pick.recipe == Recipe::Ladder(gun))
    };
    for gun in (1..LadderGun::GUNS).filter_map(LadderGun::new) {
        let soon = places().filter(|p| p.next == Some(gun)).count();
        let without = places().filter(|p| p.rung == Some(gun) && !holds(p.place, gun)).count();
        let wanted = (soon + without).max(1);
        let recipe = Recipe::Ladder(gun);
        let (idle, any) = CACHE.with(thread, |cache| {
            let copies = || cache.iter().flatten().filter(|e| e.recipe == recipe && !native::stray(thread, e.gun.id(), recipe.slot()));
            (copies().filter(|e| matches!(e.at, At::LetGo { .. } | At::Drop(DropOf { lies: Lies::Ended { .. }, .. }))).count(),
             copies().count())
        });
        // One copy of each gun ever (in hands or not), and the idle ones wanted.
        let more = if any == 0 { wanted } else { (soon + without).saturating_sub(idle) };
        for _ in 0..more {
            let Some(from) = cooked_from(recipe, &donor) else { return };
            if ask(&donor, thread, recipe, At::LetGo { from }).is_none() {
                return;
            }
        }
    }
    if let Some(last) = LadderGun::new(LadderGun::GUNS - 1) {
        let _ = register_ladder_through(&donor, thread, last, None);
    }
}

/// The match's end (`game_world.deactivate`): Arms Race's copies never
/// registered nor in hands (the copies ahead) freed; nothing of the game ever
/// saw them. The others go with their holders (`on_destroy`).
pub fn release_ladder_spares(thread: &Thread) {
    LAST_REGISTERED_GUN.set(thread, 0);
    LADDER_WAITED.set(thread, [None; PLACES as usize]);
    LADDER_SAID.set(thread, [None; PLACES as usize]);
    release_where(thread, &mut |e| matches!(e.recipe, Recipe::Ladder(_)) && e.history == History::Fresh);
}

/// The player to cook `recipe` from: its place's player of its kit, its
/// place in the world or not (a departed donor's: in every game the lookup
/// by place refuses it), else the place's current one.
/// An Arms Race ladder gun's is its holder's own profile (every profile holds
/// the ladder's items alike).
fn donor<'a>(player: &'a Player<'_>, recipe: Recipe) -> Option<Player<'a>> {
    match recipe {
        Recipe::Kit(g) => player.kit_player(g.place, g.kit).or_else(|| peer(player, g.place)),
        Recipe::Ladder(_) | Recipe::Desk(_) => Some(*player),
    }
}

/// [`donor`] before a world's load, in the client's match: a ladder gun's is
/// the player of `holder` (the place whose record names it).
fn donor_in<'a>(client: &'a NetworkClient<'_>, recipe: Recipe, holder: Place) -> Option<Player<'a>> {
    match recipe {
        Recipe::Kit(g) => client.kit_player(g.place, g.kit).or_else(|| client.player(u32::from(g.place.get()))),
        Recipe::Ladder(_) | Recipe::Desk(_) => client.player(u32::from(holder.get()))
            .or_else(|| client.kit_player(holder, weapon_pickup::Kit::new(0)?)),
    }
}

/// The drop a copy cooked for a loaded record (or ahead, Arms Race's) is
/// said to come from: its recipe's place (a ladder gun's: its donor's), a
/// drop long ended, never a current one.
fn cooked_from(recipe: Recipe, donor: &Player<'_>) -> Option<DropOf> {
    let place = match recipe {
        Recipe::Kit(g) => g.place,
        Recipe::Ladder(_) | Recipe::Desk(_) => Place::new(donor.place())?,
    };
    Some(DropOf { place, body: donor.id(), life: None, lies: Lies::Ended { at: Ms(0) } })
}

/// The place's current player, seen from `player`'s world.
fn peer<'a>(player: &'a Player<'_>, place: Place) -> Option<Player<'a>> {
    player.carry_peer(artefact_carry::Place::parse(place.get())?)
}

/// What `player` is for the rule: alive, the slot of the gun in its hands,
/// the other slot's gun, its kit's carry rule (None: no profile).
fn picker_of(player: &Player<'_>, place: Place) -> Option<Picker> {
    let hands = player.hands();
    let other = match hands {
        Hands::Gun(slot) => player.weapon_handedness(slot.other()),
        Hands::Switching | Hands::NoGun => None,
    };
    Some(Picker { place, alive: player.alive(), hands, other, rule: player.carry_rule()? })
}

// ---- the cooked guns --------------------------------------------------------------------------

/// Asks for `recipe`'s gun from `player`'s profile and keeps it at `at`.
fn ask(player: &Player<'_>, thread: &Thread, recipe: Recipe, at: At) -> Option<CookId> {
    let Some(of) = player.match_id() else {
        log_recipe("FAILED to ask for", recipe, &[Text(": no match options")]);
        return None;
    };
    forget_other_matches(thread, of);
    let memory = gun_cook::memory(thread).map(|(used, _)| used);
    let start = || match recipe {
        Recipe::Kit(g) => gun_cook::start(player, g.kit, g.slot),
        // The match's ladder (patch 142's read of the options): the gun's and
        // its ammunition's items in every profile.
        Recipe::Ladder(g) => match crate::free_for_all::ladder(thread).and_then(|ladder| {
            let rung = ladder.gun(srp_validate::arms_race_rule::Gun::new(g.get())?);
            Some((rung.gun_item, rung.ammo_item))
        }) {
            Some((gun, ammo)) => gun_cook::start_ladder(player, gun, ammo),
            None => Err(Refusal::NoContext),
        },
        // The range desk's listed build, written into a copy of the holder's profile.
        Recipe::Desk(b) => match crate::range_desk::cook_of(thread, b) {
            Some(desk) => gun_cook::start_desk(player, &desk),
            None => Err(Refusal::NoContext),
        },
    };
    // A kept copy never costs a cook its ticket.
    let started = loop {
        match start() {
            Err(Refusal::NoTicket) if free_kept_past(thread, Ms(player.time()), 0) => {}
            started => break started,
        }
    };
    let gun = match started {
        Ok(gun) => gun,
        Err(refusal) => {
            log_recipe("FAILED to ask for", recipe, &[Text(": "), Text(refusal.text())]);
            return None;
        }
    };
    let entry = Entry { gun, of, recipe, donor: player.id(), at, report: Report::Asked { memory }, history: History::Fresh,
                        served: Served::NONE };
    let kept = cache_copy(thread, entry);
    log_recipe(if kept.is_some() { "asked for" } else { "no room for" }, recipe, &memory_pieces(memory));
    kept
}

fn cache_copy(thread: &Thread, entry: Entry) -> Option<CookId> {
    let id = entry.gun.id();
    let leftover = CACHE.with(thread, |cache| cache.insert(entry));
    let kept = leftover.is_none();
    // No room (a ticket each, so never): given back outside the lock.
    drop(leftover);
    kept.then_some(id)
}

/// The model box of the made cook of `place`'s drop, of `recipe`.
fn drop_box(thread: &Thread, place: Place, recipe: Recipe) -> Option<GunBox> {
    CACHE.with(thread, |cache| cache.iter().flatten().find_map(|e| match (e.at, e.report) {
        (At::Drop(d), Report::Logged { model }) if d.place == place && d.lies == Lies::Current && e.recipe == recipe => model,
        _ => None,
    }))
}

/// Where a wait for a cook runs the game's callbacks (`dispatch_callbacks`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dispatch {
    /// In a tick (the pickup's command) or inside a world's load (a loaded
    /// record): refused while a player was made since the last move, a late
    /// join's install (which must run between simulation updates, outside a
    /// load) maybe among the callbacks.
    Guarded,
    /// In the 0xE8 handler before its load ([`before_world_load`]): outside
    /// any tick and any load, where the frame's own dispatch could have run
    /// them all.
    BeforeLoad,
}

/// When waits give up: [`WAIT_CAP_MS`] after their start (one wait's, or
/// shared by several).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Deadline {
    since: u64,
    cap_ms: u32,
}

/// How long the 0xE8 handler waits for the Arms Race ladder guns a world to
/// load names ([`before_world_load`]; a drop's gun: [`WAIT_CAP_MS`]): a late
/// joiner loads up to 14 guns it has never cooked (`arms-race.md`, "A gun
/// in the hands"), and a gun not made then is not installed and the world
/// misread (rev57's crash).
/// Under the server's 10 s for a silent peer.
const BEFORE_LOAD_CAP_MS: u32 = 6_000;

impl Deadline {
    fn from_now(thread: &Thread) -> Deadline {
        Deadline { since: clock::counter(thread), cap_ms: WAIT_CAP_MS }
    }

    fn ladder_before_load(thread: &Thread) -> Deadline {
        Deadline { since: clock::counter(thread), cap_ms: BEFORE_LOAD_CAP_MS }
    }

    fn passed(self, thread: &Thread) -> bool {
        elapsed_ms(thread, self.since, clock::counter(thread)) >= self.cap_ms
    }
}

fn wait_for(thread: &Thread, id: CookId, recipe: Recipe, how: Dispatch, deadline: Deadline) -> Result<CookId, Refused> {
    let _awaiting = gun_cook::Awaiting::begin(thread);
    let start = clock::counter(thread);
    let mut waited = false;
    let outcome = loop {
        match gun_cook::cooked(thread, id) {
            Cooked::Made { .. } => break Ok(id),
            Cooked::Failed { .. } => break Err(Refused::Failed),
            Cooked::Gone => break Err(Refused::Missing),
            Cooked::Cooking { .. } => {}
        }
        if how == Dispatch::Guarded && PLAYER_MADE.load(Ordering::Acquire) {
            break Err(Refused::LateJoin);
        }
        if deadline.passed(thread) {
            break Err(Refused::Timeout);
        }
        waited = true;
        // No lock of ours is held: the callbacks reach our hooks.
        gun_cook::dispatch_callbacks(thread);
    };
    if waited || outcome.is_err() {
        let ms = elapsed_ms(thread, start, clock::counter(thread));
        let what = match outcome {
            Ok(_) => "made",
            Err(refused) => refused.text(),
        };
        log_recipe("waited for", recipe, &[Text(": "), Dec(ms), Text(" ms, "), Text(what)]);
    }
    outcome
}

/// Every copy cooked in another match than `current` freed: nothing of this
/// match's game refers to them (that match's players were destroyed with
/// it), and its recipes name this match's places as other players. Called
/// wherever this match first reaches the copies: its frames, a world's
/// load, a record's load, a death and a pickup.
fn forget_other_matches(thread: &Thread, current: MatchId) {
    if CACHE.with(thread, |cache| cache.iter().flatten().any(|e| e.of != current)) {
        log(&[Text("a new match "), Hex(current.get()), Text(": the copies of the match before are freed")]);
        release_where(thread, &mut |e| e.of != current);
    }
}

fn release_where(thread: &Thread, gone: &mut dyn FnMut(&Entry) -> bool) {
    loop {
        // One at a time, each dropped outside the lock (the cooked
        // inventory's own teardown).
        let taken = CACHE.with(thread, |cache| cache.take(&mut *gone));
        match taken {
            Some(entry) => {
                let address = native::gun_id(thread, entry.gun.id(), entry.recipe.slot()).map_or(0, ItemId::address);
                log_recipe("freeing the cook of", entry.recipe, &[Text(": gun "), Hex(address),
                    Text(match entry.history {
                        History::Used { .. } => " (was in hands)",
                        History::Registered { .. } => " (was registered)",
                        History::Fresh => " (never in hands)",
                    })]);
                drop(entry);
            }
            None => break,
        }
    }
}

/// Of `copies` (a key and where it is), the one [`At::Kept`] longest at
/// `now`, when more than `limit` are kept.
fn longest_kept<K: Copy>(copies: impl Iterator<Item = (K, At)>, now: Ms, limit: usize) -> Option<K> {
    let (kept, longest) = copies.fold((0, None), |(n, longest): (usize, Option<(K, u32)>), (key, at)| match at {
        At::Kept { since } if longest.is_none_or(|(_, age)| now.since(since) > age) => (n + 1, Some((key, now.since(since)))),
        At::Kept { .. } => (n + 1, longest),
        _ => (n, longest),
    });
    longest.filter(|_| kept > limit).map(|(key, _)| key)
}

/// The copy kept longest freed when more than `limit` are kept; false when
/// none was.
fn free_kept_past(thread: &Thread, now: Ms, limit: usize) -> bool {
    let Some(id) = CACHE.with(thread, |cache| {
        longest_kept(cache.iter().flatten().map(|e| (e.gun.id(), e.at)), now, limit)
    }) else { return false };
    release_where(thread, &mut |e| e.gun.id() == id);
    true
}

/// Once a frame after the simulation's move (composed from ragdoll's
/// `game_world.after_move`): a late join's install has had its frame's
/// callbacks; finished cooks are logged; a drop's gun that was never
/// registered nor in hands is kept once its drop has been over for
/// [`KEEP_GONE_MS`] (nothing of the game ever saw it), the longest kept
/// freed past [`KEPT`]. No other copy is freed mid-match.
pub fn after_move(ctx: &Context<'_>) {
    let thread = ctx.thread();
    PLAYER_MADE.store(false, Ordering::Release);
    log_finished(thread);
    let world = GameWorld::at_after_move(ctx);
    if let Some(current) = world.as_ref().and_then(GameWorld::match_id) {
        forget_other_matches(thread, current);
    }
    if let Some(key) = world.as_ref().and_then(gun_cook::world_key) {
        diagnose_world(thread, key);
    }
    let Some(now) = world.as_ref().and_then(gun_cook::world_time).map(Ms) else { return };
    CACHE.with(thread, |cache| {
        for e in cache.iter_mut().flatten() {
            if let Some(since) = e.at.past_reach(e.history, now)
                && native::gun_id(thread, e.gun.id(), e.recipe.slot()).is_some() {
                e.at = At::Kept { since };
            }
        }
    });
    // A failed cook or one still running goes, as every untaken copy went here before.
    release_where(thread, &mut |e| e.at.past_reach(e.history, now).is_some());
    while free_kept_past(thread, now, KEPT) {}
}

fn log_finished(thread: &Thread) {
    loop {
        let found = CACHE.with(thread, |cache| {
            cache.iter_mut().flatten().find_map(|e| {
                let Report::Asked { memory } = e.report else { return None };
                let cooked = gun_cook::cooked(thread, e.gun.id());
                if matches!(cooked, Cooked::Cooking { .. }) {
                    return None;
                }
                let model = matches!(cooked, Cooked::Made { .. })
                    .then(|| native::gun_box(thread, e.gun.id(), e.recipe.slot())).flatten();
                e.report = Report::Logged { model };
                Some((e.gun.id(), e.recipe, memory, cooked, model.is_some()))
            })
        });
        let Some((id, recipe, before, cooked, boxed)) = found else { break };
        let after = gun_cook::memory(thread).map(|(used, _)| used);
        let (what, inventory, ms) = match cooked {
            Cooked::Made { inventory, since, at } => ("made", inventory.address(), elapsed_ms(thread, since, at)),
            Cooked::Failed { since, at } => ("FAILED (empty result)", 0, elapsed_ms(thread, since, at)),
            Cooked::Cooking { .. } | Cooked::Gone => ("given back before it was made", 0, 0),
        };
        let address = native::gun_id(thread, id, recipe.slot()).map_or(0, ItemId::address);
        log_recipe("cook of", recipe, &[
            Text(": "), Text(what), Text(", inventory "), Hex(inventory), Text(", gun "), Hex(address), Text(", "), Dec(ms),
            Text(" ms after it was asked for, address space "), Dec(before.unwrap_or(0)), Text(" -> "),
            Dec(after.unwrap_or(0)),
            Text(if boxed || !matches!(cooked, Cooked::Made { .. }) { " MiB" } else { " MiB, its model box UNREAD" })]);
    }
}

/// A player is being made (a player cook's batch is in): a late joiner's
/// install may follow in the next callbacks.
pub fn on_player_made(ctx: &mut Context<'_>) -> Flow<NoExit> {
    breadcrumbs::record(ctx.thread(), Crumb::PlayerMade);
    PLAYER_MADE.store(true, Ordering::Release);
    Flow::Continue
}

/// A player is destroyed (it leaves; every player at the match's teardown):
/// its slots get their own guns back first; its body's untaken drop goes.
pub fn on_destroy(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let Some(player) = native::player(ctx, Site::Destroy) {
        breadcrumbs::record(thread, Crumb::PlayerGone { place: player.place() });
        cancel(&player, thread, Cancel::Destruction);
        for slot in SLOTS {
            unpick(&player, thread, slot, Unpick::LetGo, "its destruction");
        }
        if let Some((world, place)) = located(&player) {
            forget_placed(thread, world, place);
        }
        // Its untaken drops' guns, the kept copies cooked from it, and every
        // copy it was the last holder of (let go, or back in a drop): the game
        // destroys its own objects with it; nothing of it refers to them after.
        let gone = player.id();
        // A copy it last held that now lies in another body's drop (re-used
        // for it) is that drop's: kept, that body's player its holder now.
        CACHE.with(thread, |cache| {
            for e in cache.iter_mut().flatten() {
                if let At::Drop(d) = e.at
                    && e.history.holder() == Some(gone) && d.body != gone && d.lies == Lies::Current {
                    e.history = e.history.held_by(d.body);
                }
            }
        });
        release_where(thread, &mut |e| match (e.history.holder(), e.at) {
            (None, At::Drop(d)) => d.body == gone,
            (None, At::Kept { .. }) => e.donor == gone,
            (Some(holder), At::LetGo { .. } | At::Drop(_)) => holder == gone,
            _ => false,
        });
        if CACHE.with(thread, |cache| cache.iter().all(Option::is_none)) {
            diagnose("the last copy freed (the match's end)", thread, true);
        }
    }
    Flow::Continue
}

/// The local diagnostics (a diagnostics build only): the survarium and ai
/// arenas' allocated bytes and the copies kept, beside the owner's bound
/// (TICKETS: 180 copies, about 9.5 MiB of the survarium arena).
fn diagnose(what: &str, thread: &Thread, statistics: bool) {
    if !crate::vostok::trace::enabled() {
        return;
    }
    let (survarium, ai) = gun_cook::arena_usage(thread);
    let copies = CACHE.with(thread, |cache| cache.iter().flatten().count() as u32);
    log(&[Text("memory ("), Text(what), Text("): survarium arena "), Dec(survarium >> 10), Text(" KiB, ai arena "),
          Dec(ai >> 10), Text(" KiB, copies kept "), Dec(copies), Text(" of "), Dec(TICKETS as u32)]);
    if statistics {
        gun_cook::dump_statistics(thread);
    }
}

/// The world of the last move, for the diagnostics' log at a match's load.
static WORLD_SEEN: GameCell<Option<WorldKey>> = GameCell::new(None);

fn diagnose_world(thread: &Thread, world: WorldKey) {
    if WORLD_SEEN.get(thread) != Some(world) {
        WORLD_SEEN.set(thread, Some(world));
        diagnose("a match loaded", thread, false);
    }
}

// ---- the crate --------------------------------------------------------------------------------

/// The player at `site` and its slots' installs, if a gun is picked into one.
fn picked_at<'t>(ctx: &'t Context<'_>, site: Site) -> Option<(Player<'t>, [Option<Installed>; 2])> {
    let player = native::player(ctx, site)?;
    let installs = SLOTS.map(|s| held(ctx.thread(), player.id(), s).map(|h| h.2));
    installs.iter().any(Option::is_some).then_some((player, installs))
}

/// `pickup.can_use`: a picker's crate is available while a picked gun's
/// stack is below its refill; else the native check sees the own loadout.
pub fn on_can_use(ctx: &mut Context<'_>) -> Flow<WeaponPickupOnCanUseExit> {
    match check(ctx, Site::CanUse) {
        Check::Available => Flow::Exit(WeaponPickupOnCanUseExit::Available),
        Check::View => Flow::Skip,
        Check::Native => Flow::Continue,
    }
}

/// `pickup.use_hint`: as can_use, for the crate's hint.
pub fn on_use_hint(ctx: &mut Context<'_>) -> Flow<WeaponPickupOnUseHintExit> {
    match check(ctx, Site::UseHint) {
        Check::Available => Flow::Exit(WeaponPickupOnUseHintExit::Available),
        Check::View => Flow::Skip,
        Check::Native => Flow::Continue,
    }
}

enum Check {
    Available,
    /// The view is handed to check_resupply in place of the inventory.
    View,
    Native,
}

fn check(ctx: &mut Context<'_>, site: Site) -> Check {
    let Some((player, installs)) = picked_at(ctx, site) else { return Check::Native };
    if installs.iter().flatten().any(|i| native::reserve_low(&player, i)) {
        return Check::Available;
    }
    let Some(view) = native::crate_view(&player, &installs, ctx.thread()) else { return Check::Native };
    native::hand_view(ctx, site, view);
    Check::View
}

/// `pickup.resupply`: the crate's use refills the picked guns by the game's
/// rule for free; the native resupply sees the own loadout.
pub fn on_resupply(ctx: &mut Context<'_>) -> Flow<NoExit> {
    resupply(ctx, Site::Resupply)
}

/// `pickup.client_resupply`: the client's own finish_use, the same.
pub fn on_client_resupply(ctx: &mut Context<'_>) -> Flow<NoExit> {
    resupply(ctx, Site::ClientResupply)
}

fn resupply(ctx: &mut Context<'_>, site: Site) -> Flow<NoExit> {
    let Some((player, installs)) = picked_at(ctx, site) else { return Flow::Continue };
    for installed in installs.iter().flatten() {
        log_refill(&player, &native::refill(&player, installed));
    }
    let Some(view) = native::crate_view(&player, &installs, ctx.thread()) else { return Flow::Continue };
    native::hand_view(ctx, site, view);
    Flow::Skip
}

// ---- stage 2b: the ragdoll's gun, the prompt, the command --------------------------------------

/// The prompt's reach (patch 78's) and how much larger than the gun's model
/// box its target is (metres).
const REACH: f32 = 2.2;
const PAD: f32 = 0.15;

/// A drop's gun as its donor's ragdoll last drew it (by place), or, its
/// copy drawn, as [`draw_drops`] draws it.
#[derive(Clone, Copy)]
struct Seen {
    body: Body,
    pose: GunPose,
}

/// Written at `carry.weapon` (mt_draw, which may run in parallel tasks: a
/// Lock), read by the prompt.
static SEEN: Lock<[Option<Seen>; PLACES as usize]> = Lock::new([None; PLACES as usize]);

/// What a dead player's ragdoll draws of its gun.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RagdollGun {
    Shown,
    /// Out of the scene, as patch 78 hides a carrier's gun.
    Hidden,
}

/// `carry.weapon` for a dead player (composed from artefact_carry's
/// on_weapon; locks only, no GameCell: mt_draw may run in a task): the gun
/// in its hands is drawn, its own or a picked one; hidden where its drop's
/// copy is drawn ([`draw_drops`]) and when the drop is taken; the gun of an open drop is kept for the prompt
/// (the site's transform and its copy's box: the same gun, of the record's
/// recipe), the body being that drop's death's. Nothing of the body's own
/// objects is read.
pub fn ragdoll_gun(ctx: &Context<'_>, player: &Player<'_>) -> RagdollGun {
    let thread = ctx.thread();
    let Some((world, place)) = located(player) else { return RagdollGun::Shown };
    let body = Body { player: player.id(), spawned: player.spawned() };
    let (record, last) = placed_at(thread, world, place);
    if last != Some(body) {
        return RagdollGun::Shown;
    }
    // Its drop's copy is drawn in its place (its pose the prompt's).
    if DRAWN.with(thread, |drawn| drawn[usize::from(place.get())]) == Some(body) {
        return RagdollGun::Hidden;
    }
    match record.drop {
        // Taken: hidden, and nothing left to aim at there.
        DropState::Taken(_) => {
            SEEN.with(thread, |seen| seen[usize::from(place.get())] = None);
            RagdollGun::Hidden
        }
        DropState::Open(gun) => {
            let pose = drop_box(thread, place, gun.recipe).and_then(|model| native::drawn_gun(ctx, model));
            SEEN.with(thread, |seen| seen[usize::from(place.get())] = pose.map(|pose| Seen { body, pose }));
            RagdollGun::Shown
        }
        DropState::None => RagdollGun::Shown,
    }
}

/// Where a place's dropped gun is, as the ragdoll steps it
/// (`ragdoll::corpse::Corpses::gun`: on its ragdoll, or alone once its body
/// went away): the life whose death dropped it and the world transform the
/// game draws the held item at (its `Weapon` bone's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DroppedGun {
    pub life: u32,
    pub transform: [f32; 16],
}

/// Each place's body whose drop's copy [`draw_drops`] drew this frame (its
/// own gun hidden by [`ragdoll_gun`]); read on the draw path (a Lock).
static DRAWN: Lock<[Option<Body>; PLACES as usize]> = Lock::new([None; PLACES as usize]);

/// Once a frame after the ragdolls' step (composed from ragdoll's
/// `game_world.after_move`; `guns` each place's dropped gun): from the death
/// on, a drop's gun is its copy, drawn at the ragdoll's gun (falling until it
/// rests, on the body or alone after its respawn), while the drop is open,
/// or taken with its pickup waiting for the switch (the install hides it
/// then), of the death this client saw and its copy made here; the body's
/// own gun is hidden ([`ragdoll_gun`]) and the prompt's pose is the copy's.
/// Only the place's next death, the pickup and the copy's free end it; a
/// departed place's is hidden (as it is not offered: `peer`), drawn again if
/// the place comes back. Every other copy is hidden. Nothing synced: a
/// rollback just reconciles here.
pub fn draw_drops(ctx: &Context<'_>, guns: &[Option<DroppedGun>; PLACES as usize]) {
    let thread = ctx.thread();
    let world = GameWorld::at_after_move(ctx);
    let key = world.as_ref().and_then(gun_cook::world_key);
    let client = world.as_ref().and_then(GameWorld::network_client);
    let viewer = client.as_ref().and_then(|c| c.local_player()
        .or_else(|| (0..u32::from(PLACES)).find_map(|place| c.player(place))));
    let mut drawn = [None; PLACES as usize];
    let mut bodies = [None; PLACES as usize];
    for (n, (room, body)) in drawn.iter_mut().zip(bodies.iter_mut()).enumerate() {
        let (Some(key), Some(viewer), Some(place), Some(gun)) = (key, viewer.as_ref(), Place::new(n as u8), guns[n])
        else { continue };
        if peer(viewer, place).is_none() {
            continue;
        }
        let Some((cook, slot, reload, of)) = dropped(thread, key, place, gun) else { continue };
        if gun_cook::show(thread, cook, slot, reload, &gun.transform) {
            (*room, *body) = (Some(cook), Some(of));
        }
    }
    DRAWN.with(thread, |all| *all = bodies);
    let copies = CACHE.with(thread, |cache| {
        let mut ids = [None; TICKETS];
        for (id, e) in ids.iter_mut().zip(cache.iter()) {
            *id = e.as_ref().map(|e| e.gun.id());
        }
        ids
    });
    for id in copies.iter().flatten().filter(|id| !drawn.contains(&Some(**id))) {
        gun_cook::hide(thread, *id);
    }
}

/// Whether a pickup of the match waits for its switch with the gun of
/// `place`'s drop (the synced records' pending pickups).
fn switching_from(thread: &Thread, world: WorldKey, place: Place) -> bool {
    RECORDS.with(thread, |records| records.iter().flatten()
        .any(|p| p.world == world && p.record.pending.is_some_and(|w| w.from == place)))
}

/// The copy of `place`'s drop to draw at `gun` (see [`draw_drops`]), its
/// slot and its body; the prompt's pose made that one.
fn dropped(thread: &Thread, world: WorldKey, place: Place, gun: DroppedGun) -> Option<(CookId, WeaponSlot, PairReload, Body)> {
    let (record, last) = placed_at(thread, world, place);
    let body = last.filter(|body| body.spawned == gun.life)?;
    let drop = match record.drop {
        DropState::Open(drop) => drop,
        DropState::Taken(drop) if switching_from(thread, world, place) => drop,
        _ => return None,
    };
    // Its copy: in its drop, or the pending pickup's taken from it.
    let ours = |d: DropOf| d.place == place && d.body == body.player && d.life == Some(body.spawned) && d.lies == Lies::Current;
    let cook = CACHE.with(thread, |cache| cache.iter().flatten().find_map(|e| match e.at {
        At::Drop(d) | At::Pending(Waiting { from: d, .. }) | At::Overdue(Waiting { from: d, .. })
            if e.recipe == drop.recipe && ours(d) && matches!(e.report, Report::Logged { model: Some(_) }) => Some(e.gun.id()),
        _ => None,
    }))?;
    // Taken: nothing to aim at.
    let pose = record.drop.available().and_then(|_| drop_box(thread, place, drop.recipe))
        .and_then(|model| GunPose::at(gun.transform, model));
    SEEN.with(thread, |seen| seen[usize::from(place.get())] = pose.map(|pose| Seen { body, pose }));
    Some((cook, drop.recipe.slot(), drop.reload, body))
}

/// The pickup Use would send now: the place whose gun the local player
/// looks at, its own place and the match's places (the server's check).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Aimed {
    target: Place,
    sender: Place,
    places: u8,
}

/// Set by the prompt every frame; read at the input builder's end.
static AIMED: GameCell<Option<Aimed>> = GameCell::new(None);

/// The prompt (composed from artefact_carry's on_hud, after patch 78's own
/// targets: `viewer` None when one of those is shown or there is no local
/// player): the gun `viewer` looks at, its name key, when a pickup would
/// take it now. The gun is a drop's on its donor's ragdoll as this client
/// drew it: the eye's 2.2 m segment enters its model box (padded by 15 cm),
/// nothing of the level in between (patch 78's ray), the drop open (its body
/// still in the world), its gun made on this client and the rule's
/// (`weapon_pickup::decide`, the carry rules too) yes, and nothing the
/// game's own Use takes now (the use scan, `use_scan::detect`: a battery
/// lying by the gun goes first). Remembered for Use ([`on_input_end`]).
pub fn aim(ctx: &Context<'_>, viewer: Option<&Player<'_>>) -> Option<Prompt> {
    let found = viewer.and_then(|viewer| aimed_at(ctx, viewer));
    AIMED.set(ctx.thread(), found.and_then(|(aimed, _)| aimed));
    found.map(|(_, prompt)| prompt)
}

/// What the prompt shows for the gun aimed at (in reach and in sight).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Prompt {
    /// "Pick up <gun> (E)": Use takes it (its name once its cook is made
    /// here; until then the pickup waits for it).
    Take(NameKey),
    /// Why a pickup cannot happen: a dictionary key (Use does nothing).
    Cannot(&'static CStr),
}

/// The line for each refusal of the rule: none is silent.
fn refusal_key(why: weapon_pickup::Refusal) -> &'static CStr {
    use weapon_pickup::Refusal as R;
    match why {
        R::TwoDoubleHanded => c"st_weapon_cannot_carry",
        R::SecondWeaponDisabled => c"st_weapon_one_gun_only",
        R::NoGunInHands => c"st_weapon_no_gun_in_hands",
        R::Switching => c"st_weapon_switching",
        // A dead viewer has no prompt.
        R::Dead | R::NotAvailable => c"st_weapon_cannot_pick_up",
    }
}

/// The line for a gun aimed at that cannot be taken.
fn cannot_key(why: Sight) -> &'static CStr {
    match why {
        Sight::Refused { why, .. } => refusal_key(why),
        Sight::Taken => c"st_weapon_already_taken",
        // Not a drop the prompt can name (and the untargeted ones, never here).
        Sight::NotItsBody | Sight::NoDrop | Sight::NoPicker | Sight::OutOfReach | Sight::NotAimedAt
        | Sight::Blocked | Sight::Offered => c"st_weapon_cannot_pick_up",
    }
}

fn aimed_at(ctx: &Context<'_>, viewer: &Player<'_>) -> Option<(Option<Aimed>, Prompt)> {
    let thread = ctx.thread();
    if !viewer.alive() || !viewer.inserted() {
        return None;
    }
    // Most frames see no drop: nothing else is read then.
    let seen = SEEN.with(thread, |seen| *seen);
    if seen.iter().all(Option::is_none) {
        return None;
    }
    // What Use takes in the game now (a battery by a body's gun, a
    // container, a crate, a trap: patch 23's scan) is the game's: no gun
    // prompt, and Use goes to the game.
    if crate::use_key::is_the_games(viewer) {
        return None;
    }
    let (world, sender) = located(viewer)?;
    let physics = viewer.physics_world()?;
    let (eye, forward) = viewer.carry_eye();
    let forward = unit(forward)?;
    // The nearest gun aimed at (in reach, in sight): taken, or why not.
    let mut best: Option<(f32, Place, Offered)> = None;
    let mut sights = [None; PLACES as usize];
    for (n, seen) in seen.iter().enumerate() {
        let (Some(Seen { body, pose }), Some(target)) = (*seen, Place::new(n as u8)) else { continue };
        // A departed place's drop (core_active_player refuses its place, as
        // the pickup's `peer` does): no prompt at all.
        if peer(viewer, target).is_none() {
            continue;
        }
        let sight = match enters(&pose, eye, forward, REACH, PAD) {
            None if within(&pose, eye, REACH, PAD) => Err(Sight::NotAimedAt),
            None => Err(Sight::OutOfReach),
            Some(distance) if distance > 0.01 && physics.ray_test(eye, forward, distance, 0x24, 2).is_some() => {
                Err(Sight::Blocked)
            }
            Some(distance) => Ok((distance, offer(thread, viewer, world, sender, target, body))),
        };
        let logged = match sight {
            Ok((distance, offered)) => {
                if !best.is_some_and(|(nearest, ..)| nearest <= distance) {
                    best = Some((distance, target, offered));
                }
                offered.err().unwrap_or(Sight::Offered)
            }
            Err(why) => why,
        };
        sights[n] = Some((body, logged, pose));
    }
    log_sights(thread, viewer, sights);
    let (_, target, offered) = best?;
    let gun = match offered {
        Ok(gun) => gun,
        Err(why) => return Some((None, Prompt::Cannot(cannot_key(why)))),
    };
    let places = GameWorldUi::at_update_icons(ctx)?.places()?;
    weapon_pickup::allowed(target, places).then_some(())?;
    let name = gun.and_then(|(cook, slot)| native::gun_name(thread, cook, slot)).unwrap_or(NameKey::EMPTY);
    Some((Some(Aimed { target, sender, places }), Prompt::Take(name)))
}

/// What the prompt makes of a drop's gun it sees on its ragdoll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sight {
    /// Farther than the reach from the eye.
    OutOfReach,
    /// Within reach, the eye's segment misses the gun's box.
    NotAimedAt,
    /// The body drawn is not the drop's death's.
    NotItsBody,
    Taken,
    /// The place has no drop (its record's).
    NoDrop,
    /// The viewer has no place, profile or kit.
    NoPicker,
    /// The rule says no: the picker's held slot and its gun's handedness,
    /// the other slot's gun's, its kit's carry rule and the gun's handedness.
    Refused { why: weapon_pickup::Refusal, held: Option<(WeaponSlot, Option<Handedness>)>,
              other: Option<Handedness>, rule: weapon_pickup::CarryRule, incoming: Handedness },
    /// The level's ray is not clear up to the gun.
    Blocked,
    /// It would be taken (the nearest such one is the prompt's).
    Offered,
}

impl Sight {
    /// Its kind's bit in a [`SightsLogged`] (a refusal's by its reason).
    fn kind(self) -> u16 {
        use weapon_pickup::Refusal as R;
        1 << match self {
            Sight::OutOfReach => 0,
            Sight::NotAimedAt => 1,
            Sight::NotItsBody => 2,
            Sight::Taken => 3,
            Sight::NoDrop => 4,
            Sight::NoPicker => 5,
            Sight::Blocked => 6,
            Sight::Offered => 7,
            Sight::Refused { why: R::Dead, .. } => 8,
            Sight::Refused { why: R::NoGunInHands, .. } => 9,
            Sight::Refused { why: R::Switching, .. } => 10,
            Sight::Refused { why: R::NotAvailable, .. } => 11,
            Sight::Refused { why: R::SecondWeaponDisabled, .. } => 12,
            Sight::Refused { why: R::TwoDoubleHanded, .. } => 13,
        }
    }
}

/// The kinds of sight logged of one drop body (a set of [`Sight::kind`]s).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SightsLogged(u16);

impl SightsLogged {
    /// Adds `sight`'s kind: whether it is new.
    fn add(&mut self, sight: Sight) -> bool {
        let new = self.0 & sight.kind() == 0;
        self.0 |= sight.kind();
        new
    }
}

/// The drop bodies of a place the log remembers, the newest first: the
/// body seen at a place can flip between its objects, and each flip would
/// otherwise be logged as a new body.
const BODIES_KEPT: usize = 4;

/// A place's last drop bodies, each with the sights logged of it.
type BodiesLogged = [Option<(Body, SightsLogged)>; BODIES_KEPT];

/// Each place's drop bodies logged.
static SIGHTS: GameCell<[BodiesLogged; PLACES as usize]> = GameCell::new([[None; BODIES_KEPT]; PLACES as usize]);

/// A line for each kind of sight a drop body gets, once a body: the prompt
/// runs every frame, and a viewer moving or turning by a drop flips between
/// sights (in reach or not, aimed at or not) many times a second. A body's
/// gun box is logged with its first sight (its world centre and half sizes).
fn log_sights(thread: &Thread, viewer: &Player<'_>, now: [Option<(Body, Sight, GunPose)>; PLACES as usize]) {
    let mut kept = SIGHTS.get(thread);
    for (n, (bodies, is)) in kept.iter_mut().zip(now).enumerate() {
        let Some((body, sight, pose)) = is else { continue };
        if !bodies.iter().flatten().any(|&(b, _)| b == body) {
            bodies.rotate_right(1);
            bodies[0] = Some((body, SightsLogged(0)));
            log_box(viewer, n as u8, &pose);
        }
        let logged = bodies.iter_mut().flatten().find(|(b, _)| *b == body);
        if logged.is_some_and(|(_, logged)| logged.add(sight)) {
            log_sight(viewer, n as u8, sight);
        }
    }
    SIGHTS.set(thread, kept);
}

/// `place P: the gun box of place T at (x, y, z), half sizes (a, b, c) mm` (world).
fn log_box(viewer: &Player<'_>, target: u8, pose: &GunPose) {
    let (centre, half) = world_box(pose);
    let mm = |v: f32| [Text(if v < 0.0 { "-" } else { "" }), Dec((v.abs() * 1000.0) as u32)];
    let [c0, c1, c2] = centre.map(mm);
    let [h0, h1, h2] = half.map(mm);
    log_joined(&[&[Text("place "), Dec(u32::from(viewer.place())), Text(": the gun box of place "), Dec(u32::from(target)),
                   Text(" at (")], &c0, &[Text(", ")], &c1, &[Text(", ")], &c2, &[Text("), half sizes (")],
                 &h0, &[Text(", ")], &h1, &[Text(", ")], &h2, &[Text(") mm")]]);
}

fn slot_text(slot: Option<(WeaponSlot, Option<Handedness>)>) -> &'static str {
    match slot {
        Some((WeaponSlot::First, _)) => "7 ",
        Some((WeaponSlot::Second, _)) => "10 ",
        None => "none",
    }
}

fn hand_text(hand: Option<Handedness>) -> &'static str {
    match hand {
        Some(Handedness::One) => "one-handed",
        Some(Handedness::Two) => "two-handed",
        None => "none",
    }
}

fn log_sight(viewer: &Player<'_>, target: u8, sight: Sight) {
    let head = [Text("place "), Dec(u32::from(viewer.place())), Text(" sees the gun of place "), Dec(u32::from(target)),
                Text(": ")];
    let text = match sight {
        Sight::OutOfReach => "out of reach (2.2 m)",
        Sight::NotAimedAt => "in reach, not aimed at its box",
        Sight::NotItsBody => "not offered, the body drawn is not its drop's",
        Sight::Taken => "not offered, already taken",
        Sight::NoDrop => "not offered, no drop in its record",
        Sight::NoPicker => "not offered, the viewer has no place, profile or kit",
        Sight::Blocked => "not offered, no line of sight (the level's ray)",
        Sight::Offered => "offered",
        Sight::Refused { why, held, other, rule, incoming } => {
            let rule = match rule {
                weapon_pickup::CarryRule::OneWeapon => "1 gun (mod 64)",
                weapon_pickup::CarryRule::OneDoubleHanded => "1 two-handed",
                weapon_pickup::CarryRule::TwoDoubleHanded => "2 two-handed (mod 25)",
            };
            return log_joined(&[&head, &[Text("not offered, "), Text(Why::Rule(why).text()), Text("; held "),
                                         Text(slot_text(held)), Text(held.map_or("", |(_, own)| hand_text(own))),
                                         Text(", other "), Text(hand_text(other)),
                                         Text(", gun "), Text(hand_text(Some(incoming))), Text(", rule "), Text(rule)]]);
        }
    };
    log_joined(&[&head, &[Text(text)]]);
}

/// What a pickup of `target`'s drop by `viewer` would take now: its cook
/// and its gun's slot in the cooked inventory once made here (None until
/// then: offered all the same, the pickup waits for it); else why not
/// (`body` not that drop's dead body, the drop not open, the rule).
type Offered = Result<Option<(CookId, WeaponSlot)>, Sight>;

fn offer(thread: &Thread, viewer: &Player<'_>, world: WorldKey, place: Place, target: Place, body: Body) -> Offered {
    let (theirs, last) = placed_at(thread, world, target);
    if last != Some(body) {
        return Err(Sight::NotItsBody);
    }
    // Open until the body leaves the world (the record ends it there).
    let recipe = match theirs.drop {
        DropState::Open(gun) => gun.recipe,
        DropState::Taken(_) => return Err(Sight::Taken),
        DropState::None => return Err(Sight::NoDrop),
    };
    // The copy's gun, in its recipe's slot of its cooked inventory.
    let gun = body_drop(thread, target, recipe).map(|(cook, _)| (cook, recipe.slot()))
        .filter(|&(cook, _)| matches!(gun_cook::cooked(thread, cook), Cooked::Made { .. }));
    let picker = picker_of(viewer, place).ok_or(Sight::NoPicker)?;
    // Not made yet: the rule as for a pistol (the pickup asks it again).
    let incoming = gun.and_then(|(cook, slot)| native::handedness(thread, cook, slot)).unwrap_or(Handedness::One);
    weapon_pickup::decide(picker, theirs.drop, |_| incoming)
        .map_err(|why| Sight::Refused { why, held: match picker.hands {
                                            Hands::Gun(slot) => Some((slot, viewer.weapon_handedness(slot))),
                                            Hands::Switching | Hands::NoGun => None,
                                        },
                                        other: picker.other, rule: picker.rule, incoming })?;
    Ok(gun)
}

/// Whether `viewer` aims at `pose`'s box (padded by [`PAD`]) within [`REACH`], the level's ray
/// clear up to it, and nothing the game's own Use takes there first (patch 23's scan): the
/// shooting range desk's prompt (`range_desk::aims`), by a gun's own rule.
pub fn aims_at(viewer: &Player<'_>, pose: &GunPose) -> bool {
    if crate::use_key::is_the_games(viewer) {
        return false;
    }
    let Some(physics) = viewer.physics_world() else { return false };
    let (eye, forward) = viewer.carry_eye();
    let Some(forward) = unit(forward) else { return false };
    match enters(pose, eye, forward, REACH, PAD) {
        Some(distance) => distance <= 0.01 || physics.ray_test(eye, forward, distance, 0x24, 2).is_none(),
        None => false,
    }
}

/// Whether the gun's box (padded by `pad`) is within `reach` of `eye`: its
/// centre nearer than the reach and the box's half diagonal.
fn within(pose: &GunPose, eye: [f32; 3], reach: f32, pad: f32) -> bool {
    let (centre, half) = world_box(pose);
    let radius: f32 = half.iter().map(|h| (h + pad) * (h + pad)).sum();
    let d = [centre[0] - eye[0], centre[1] - eye[1], centre[2] - eye[2]];
    let limit = reach + ragdoll::math::sqrt(radius);
    dot(d, d) <= limit * limit
}

/// The gun's box in the world: its centre, and its half sizes along its
/// own axes (the model box's, times each axis's scale), metres.
fn world_box(pose: &GunPose) -> ([f32; 3], [f32; 3]) {
    let m = &pose.transform;
    let mut centre = [m[12], m[13], m[14]];
    let mut half = [0.0f32; 3];
    for axis in 0..3 {
        let row = [m[axis * 4], m[axis * 4 + 1], m[axis * 4 + 2]];
        let middle = (pose.model.lo[axis] + pose.model.hi[axis]) * 0.5;
        for (c, r) in centre.iter_mut().zip(row) {
            *c += middle * r;
        }
        half[axis] = (pose.model.hi[axis] - pose.model.lo[axis]) * 0.5 * ragdoll::math::sqrt(dot(row, row));
    }
    (centre, half)
}

fn unit([x, y, z]: [f32; 3]) -> Option<[f32; 3]> {
    let length = ragdoll::math::sqrt(x * x + y * y + z * z);
    (length > 1e-6).then(|| [x / length, y / length, z / length])
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// How far along the segment from `eye` along the unit `forward`, `reach`
/// long, it enters the gun's box padded by `pad` (world metres); None when
/// it misses. The transform's rows are taken as orthogonal (a rotation and
/// a scale per axis): a world point w is at ((w - t) . r_i) / |r_i|^2.
fn enters(pose: &GunPose, eye: [f32; 3], forward: [f32; 3], reach: f32, pad: f32) -> Option<f32> {
    let m = &pose.transform;
    let offset = [eye[0] - m[12], eye[1] - m[13], eye[2] - m[14]];
    let (mut near, mut far) = (0.0f32, reach);
    for axis in 0..3 {
        let row = [m[axis * 4], m[axis * 4 + 1], m[axis * 4 + 2]];
        let squared = dot(row, row);
        if squared < 1e-8 {
            return None;
        }
        let origin = dot(offset, row) / squared;
        let step = dot(forward, row) / squared;
        let grow = pad / ragdoll::math::sqrt(squared);
        let (lo, hi) = (pose.model.lo[axis] - grow, pose.model.hi[axis] + grow);
        if step.abs() < 1e-9 {
            if origin < lo || origin > hi {
                return None;
            }
            continue;
        }
        let (a, b) = ((lo - origin) / step, (hi - origin) / step);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
        if near > far {
            return None;
        }
    }
    Some(near)
}

/// Use at the input builder: up, held (the game's), or a press sent as a
/// pickup, held still (the game sees no Use until it is let go, as patch 78
/// keeps a consumed Use).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UseKey {
    Up,
    Held,
    Picked,
}

static USE_KEY: GameCell<UseKey> = GameCell::new(UseKey::Up);

/// One input's Use: on its down edge while a gun is the prompt's (and the
/// input carries no carry command of patch 78), the input's actions become
/// the pickup command (`weapon_pickup::encode`, Use and the quick bits out)
/// if the server's check (`weapon_pickup::sane`) passes it; then the press
/// stays the pickup's until Use is let go.
fn press(key: UseKey, aimed: Option<Aimed>, actions: u32) -> (UseKey, u32) {
    if actions & weapon_pickup::USE == 0 {
        return (UseKey::Up, actions);
    }
    match key {
        UseKey::Picked => (UseKey::Picked, actions & !weapon_pickup::USE),
        UseKey::Held => (UseKey::Held, actions),
        UseKey::Up => {
            let command = aimed.filter(|_| actions & weapon_pickup::CHORD == 0)
                .map(|a| (a, weapon_pickup::encode(actions, a.target)))
                .filter(|&(a, sent)| weapon_pickup::sane(sent, a.places));
            match command {
                Some((_, sent)) => (UseKey::Picked, sent),
                None => (UseKey::Held, actions),
            }
        }
    }
}

/// The input builder's end (composed from artefact_carry's on_input_end,
/// after patch 78's chord step): Use's press on a gun is sent as its pickup.
pub fn on_input_end(handler: &mut InputHandler<'_>, thread: &Thread) {
    let actions = handler.actions().bits();
    let before = USE_KEY.get(thread);
    let aimed = AIMED.get(thread);
    let (key, sent) = press(before, aimed, actions);
    USE_KEY.set(thread, key);
    if sent != actions {
        handler.set_actions(ActionMask::from_bits(sent));
    }
    if let (UseKey::Up, UseKey::Picked, Some(a)) = (before, key, aimed) {
        log(&[Text("place "), Dec(u32::from(a.sender.get())), Text(" sends a pickup of the gun of place "),
              Dec(u32::from(a.target.get()))]);
    }
}

// ---- the log ----------------------------------------------------------------------------------

fn elapsed_ms(thread: &Thread, since: u64, now: u64) -> u32 {
    let frequency = clock::frequency(thread);
    if frequency == 0 {
        return 0;
    }
    (now.wrapping_sub(since) as f32 * 1000.0 / frequency as f32) as u32
}

fn memory_pieces(memory: Option<u32>) -> [Piece<'static>; 3] {
    [Text(": address space "), Dec(memory.unwrap_or(0)), Text(" MiB")]
}

fn log(rest: &[Piece<'_>]) {
    log_joined(&[rest]);
}

/// `place P at T ms <what>: slot S's picked gun (taken at T', cooked from place P' kit K slot S'')`.
/// What [`log_pick`] says of each step.
fn pick_text(event: Pickup) -> &'static str {
    match event {
        Pickup::Cancelled => "CANCELLED the switch to",
        Pickup::BackToDrop => "gave back to its drop",
        Pickup::LetGo => "let go",
        Pickup::RestoreFailed => "FAILED to restore (its copy, holding the own gun, is never handed out again)",
        Pickup::Loaded => "a loaded record: installed",
        Pickup::LoadedNotInstalled => "a loaded record's pick NOT installed (the state will not match)",
        Pickup::PendingNotRegistered => "a loaded record's pending pickup NOT registered (the state will not match)",
        Pickup::Ignored => "ignored another weapon switch while holstering for",
        Pickup::Waiting => "still waiting for the gun in hands to be put away (no switch within the deadline; the game \
                            is asked to look at it each tick, never forced) for",
        Pickup::Replaced => "let go, replaced",
        Pickup::Switched => "switched (the gun in hands holstered)",
    }
}

/// A pick's step: its line in `srp_patches.log` and its crash-report breadcrumb.
fn log_pick(event: Pickup, player: &Player<'_>, slot: WeaponSlot, pick: Pick, why: &str) {
    let (from, kit) = crumb_of(pick.recipe);
    breadcrumbs::record(player.thread(), Crumb::Pickup {
        event,
        place: player.place(),
        slot: slot.slot(),
        from,
        kit,
        time: player.time(),
    });
    let what = pick_text(event);
    let [a, b, c, d, e, f] = recipe_pieces(pick.recipe);
    log(&[Text("place "), Dec(u32::from(player.place())), Text(" at "), Dec(player.time()), Text(" ms "), Text(what),
          Text(": slot "), Dec(u32::from(slot.slot())), Text("'s picked gun (taken at "), Dec(pick.taken.0),
          Text(" ms, "), a, b, c, d, e, f, Text(")"), Text(if why.is_empty() { "" } else { " (" }),
          Text(why), Text(if why.is_empty() { "" } else { ")" })]);
}

/// A recipe for the log: `the gun of place P kit K slot S`, or Arms Race's
/// `the ladder's gun N (its holder's)`.
fn recipe_pieces(recipe: Recipe) -> [Piece<'static>; 6] {
    match recipe {
        Recipe::Kit(g) => [Text("the gun of place "), Dec(u32::from(g.place.get())), Text(" kit "), Dec(u32::from(g.kit.get())),
                           Text(" slot "), Dec(u32::from(g.slot.slot()))],
        Recipe::Ladder(g) => [Text("the ladder's gun "), Dec(u32::from(g.get())), Text(" (its holder's)"), Text(""), Text(""),
                              Text("")],
        Recipe::Desk(b) => [Text("the desk's build "), Dec(u32::from(b.get())), Text(" (its holder's)"), Text(""), Text(""),
                            Text("")],
    }
}

/// A recipe in a breadcrumb's two bytes: a kit gun's place and kit, a ladder
/// gun's index and 3 (no kit's).
fn crumb_of(recipe: Recipe) -> (u8, u8) {
    match recipe {
        Recipe::Kit(g) => (g.place.get(), g.kit.get()),
        Recipe::Ladder(g) => (g.get(), 3),
        Recipe::Desk(b) => (b.get(), 4),
    }
}

/// D (the owner, 2026-11-01): every picked gun's object address at each
/// step, to match a crash's registers: `place P at T ms gun 0x...: <what>,
/// registry id N, slot S (why)`.
fn log_gun(player: &Player<'_>, what: &str, gun: ItemId, id: Option<RegistryId>, slot: WeaponSlot, why: &str) {
    let id = id.map_or(0xFF, |id| u32::from(id.get()));
    log(&[Text("place "), Dec(u32::from(player.place())), Text(" at "), Dec(player.time()), Text(" ms gun "), Hex(gun.address()),
          Text(": "), Text(what), Text(", registry id "), Dec(id), Text(", slot "), Dec(u32::from(slot.slot())),
          Text(if why.is_empty() { "" } else { " (" }), Text(why), Text(if why.is_empty() { "" } else { ")" })]);
}

/// `place P at T ms <what>: slot S's pending gun (...), registry id N`.
fn log_registered(what: &str, player: &Player<'_>, pending: Pending, registered: Registered) {
    let [a, b, c, d, e, f] = recipe_pieces(pending.pick.recipe);
    log(&[Text("place "), Dec(u32::from(player.place())), Text(" at "), Dec(player.time()), Text(" ms "), Text(what),
          Text(": slot "), Dec(u32::from(pending.slot.slot())), Text("'s pending gun (taken at "), Dec(pending.pick.taken.0),
          Text(" ms, "), a, b, c, d, e, f, Text("), registry id "), Dec(u32::from(registered.id().get()))]);
}

/// `parts` as one line `pid P pickup: ...` of `srp_patches.log` (the first
/// 34 pieces: the line's room; `vostok::log` appends it at once).
fn log_joined(parts: &[&[Piece<'_>]]) {
    let mut pieces = [Text(""); 34];
    let head = [Text("pid "), Dec(gun_cook::process_id()), Text(" pickup: ")];
    let mut at = 0;
    for piece in head.iter().chain(parts.iter().flat_map(|part| part.iter())) {
        if let Some(slot) = pieces.get_mut(at) {
            *slot = *piece;
            at += 1;
        }
    }
    crate::vostok::log::line(&pieces[..at]);
}

/// A pickup's ammunition: the donor's magazine and chamber, then a line for
/// each borrowed stack placed (its slot, ammunition, count, the cooked slot
/// it came from) and the own stack parked from that slot.
fn log_installed(player: &Player<'_>, magazine: Option<(u8, bool)>, installed: &Installed) {
    let place = [Text("place "), Dec(u32::from(player.place())), Text(" pickup: ")];
    match magazine {
        Some((loaded, chamber)) => log_joined(&[&place, &[Text("the donor's magazine "), Dec(u32::from(loaded)),
                                                          Text(", chamber "), Dec(u32::from(chamber))]]),
        None => log_joined(&[&place, &[Text("the donor's gun not there: a full magazine")]]),
    }
    let dict = |s: native::StackSeen| s.dict_id.map_or(0xFFFF, u32::from);
    for p in installed.placed(player).iter().flatten() {
        let stack = [Text("slot "), Dec(u32::from(p.slot)), Text(" ammo "), Dec(dict(p.stack)), Text(" x "),
                     Dec(u32::from(p.stack.count)), Text(" (cooked slot "), Dec(u32::from(p.from)), Text(")")];
        match p.parked {
            Some(own) => log_joined(&[&place, &stack, &[Text("; own ammo "), Dec(dict(own)), Text(" x "),
                                                        Dec(u32::from(own.count)), Text(" parked")]]),
            None => log_joined(&[&place, &stack, &[Text("; no own stack there")]]),
        }
    }
}

/// A crate's refill of the borrowed gun: a line for each own ammunition of
/// its weapon slot in the kit (its bags), then one for each borrowed stack
/// (its count before and after; the loaded one with the target's inputs:
/// the bags, the rounds of its ammunition they carry, the magazine and
/// chamber inside).
fn log_refill(player: &Player<'_>, c: &native::Crate) {
    let place = [Text("place "), Dec(u32::from(player.place())), Text(" crate: ")];
    for o in c.own.iter().flatten() {
        let (clip, required, bags) = o.ammo.bags.map_or((0, 0, 0), |b| (b.clip_size(), b.required_bags(), b.bags(o.rounds)));
        log_joined(&[&place, &[Text("the weapon slot's own ammo: slot "), Dec(u32::from(o.slot)), Text(", the kit's "),
                               Dec(u32::from(o.rounds)), Text(" of ammo "), Dec(u32::from(o.ammo.dict_id)),
                               Text(" (clip "), Dec(clip), Text("/"), Dec(required), Text(") = "), Dec(bags),
                               Text(" bags")]]);
    }
    for s in c.stacks.iter().flatten() {
        let head = [Text("slot "), Dec(u32::from(s.slot)), Text(" ammo "), Dec(u32::from(s.ammo.dict_id)), Text(" "),
                    Dec(u32::from(s.before)), Text(" -> "), Dec(u32::from(s.after()))];
        match (s.refill, s.ammo.bags, s.held) {
            (Some(refill), Some(bags), Some((loaded, chamber))) => log_joined(&[&place, &head, &[
                Text("; the weapon slot's "), Dec(refill.bags), Text(" bags = "), Dec(u32::from(refill.total)),
                Text(" (clip "), Dec(bags.clip_size()), Text("/"), Dec(bags.required_bags()), Text(") less "),
                Dec(u32::from(loaded) + u32::from(chamber))]]),
            (_, None, Some(_)) => log_joined(&[&place, &head, &[Text(" (its config has no clip_size and required_bags: left)")]]),
            _ => log_joined(&[&place, &head, &[Text(" (not the gun's loaded stack: left)")]]),
        }
    }
}

fn log_recipe(what: &str, recipe: Recipe, rest: &[Piece<'_>]) {
    log_joined(&[&[Text(what), Text(" ")], &recipe_pieces(recipe), rest]);
}

// ---- a bullet's record (vostok::pickup's "a bullet's record") --------------------------------

/// `bullet.save_quiet`: the quiet byte always written, whatever the ammo.
pub fn on_save_quiet(_: &mut Context<'_>) -> Flow<WeaponPickupOnSaveQuietExit> {
    Flow::Exit(WeaponPickupOnSaveQuietExit::Write)
}

/// `bullet.load_quiet`: the quiet byte always read, whatever the ammo
/// the record's slot resolves to now.
pub fn on_load_quiet(ctx: &mut Context<'_>) -> Flow<WeaponPickupOnLoadQuietExit> {
    native::load_quiet(ctx);
    Flow::Exit(WeaponPickupOnLoadQuietExit::Read)
}

/// `bullet.load_ordinal`: an ordinal past the resolved gun's ammo is none.
pub fn on_load_ordinal(ctx: &mut Context<'_>) -> Flow<NoExit> {
    native::clamp_bullet_ordinal(ctx);
    Flow::Continue
}

/// `bullets.load_record`: a bullet whose shooter has no gun in its slot is
/// not made ([`native::load_record`]), with a line saying so.
pub fn on_load_record(ctx: &mut Context<'_>) -> Flow<WeaponPickupOnLoadRecordExit> {
    match native::load_record(ctx) {
        native::BulletRecord::Armed => Flow::Continue,
        native::BulletRecord::Unarmed { place, slot } => {
            log(&[Text("a loaded bullet of place "), Dec(u32::from(place)), Text(" names its slot "),
                  Dec(u32::from(slot)), Text(", which has no gun: not made")]);
            Flow::Exit(WeaponPickupOnLoadRecordExit::Skip)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_fill_the_first_free_and_scan_up_to_the_last_in_use() {
        let mut slots: Slots<u32, 4> = Slots::new();
        assert_eq!(slots.iter().count(), 0);
        for v in 1..=4 {
            assert_eq!(slots.insert(v), None);
        }
        assert_eq!(slots.insert(5), Some(5), "full: given back");
        assert_eq!(slots.take(|&v| v == 2), Some(2));
        assert_eq!(slots.iter().count(), 4, "a hole below the last in use");
        assert_eq!(slots.insert(6), None);
        assert_eq!(slots.iter().flatten().copied().collect::<std::vec::Vec<_>>(), [1, 6, 3, 4]);
        assert_eq!(slots.take(|&v| v == 4), Some(4));
        assert_eq!(slots.take(|&v| v == 3), Some(3));
        assert_eq!(slots.iter().count(), 2, "the free slots at the end are not scanned");
        assert_eq!(slots.take(|&v| v == 9), None);
        *slots.iter_mut().next().unwrap() = None;
        assert_eq!(slots.iter().flatten().copied().collect::<std::vec::Vec<_>>(), [6]);
        assert_eq!(slots.insert(7), None, "the first free slot, below the end");
        assert_eq!(slots.iter().flatten().copied().collect::<std::vec::Vec<_>>(), [7, 6]);
        assert_eq!(slots.take(|_| true), Some(7));
        assert_eq!(slots.take(|_| true), Some(6));
        assert_eq!(slots.iter().count(), 0);
        assert!(slots.slots.iter().all(Option::is_none));
    }

    fn drop_of(lies: Lies) -> DropOf {
        DropOf { place: Place::new(5).unwrap(), body: PlayerId::for_test(0x5000), life: Some(4_000), lies }
    }

    #[test]
    fn an_untaken_copy_is_kept_once_its_drop_is_past_any_rollback() {
        let end = Ms(u32::MAX - 5);
        let at = |ms: u32| Ms(end.0.wrapping_add(ms));
        let ended = At::Drop(drop_of(Lies::Ended { at: end }));
        assert_eq!(ended.past_reach(History::Fresh, at(KEEP_GONE_MS - 1)), None,
                   "a rollback can still bring its drop back: still its drop's");
        assert_eq!(ended.past_reach(History::Fresh, at(KEEP_GONE_MS)), Some(end), "kept since its drop's end");
        let current = At::Drop(drop_of(Lies::Current));
        assert_eq!(current.past_reach(History::Fresh, at(600_000)), None,
                   "a drop still its place's (its body respawned or not) is never kept");
        let used = History::Used { holder: PlayerId::for_test(0x6000) };
        assert_eq!(ended.past_reach(used, at(600_000)), None, "a copy once in hands stays (idle until its holder's end)");
        assert_eq!(At::Kept { since: Ms(7) }.past_reach(History::Fresh, at(600_000)), None, "kept once");
    }

    #[test]
    fn a_death_takes_an_idle_copy_then_a_kept_one_never_one_in_use() {
        let used = History::Used { holder: PlayerId::for_test(0x6000) };
        let registered = History::Registered { holder: PlayerId::for_test(0x6000) };
        let ended = At::Drop(drop_of(Lies::Ended { at: Ms(100) }));
        let current = At::Drop(drop_of(Lies::Current));
        let let_go = At::LetGo { from: drop_of(Lies::Ended { at: Ms(100) }) };
        assert_eq!(At::Kept { since: Ms(100) }.spare(History::Fresh), Some(Spare::Kept));
        assert_eq!(let_go.spare(used), Some(Spare::Idle));
        assert_eq!(ended.spare(registered), Some(Spare::Idle));
        assert_eq!(ended.spare(History::Fresh), None, "untaken, its drop ended inside a rollback's reach");
        assert_eq!(current.spare(History::Fresh), None, "a live drop's gun");
        assert_eq!(current.spare(used), None, "a live drop's gun (a cancelled pickup's)");
        assert!(Spare::Idle < Spare::Kept, "today's idle copies first");
    }

    #[test]
    fn past_the_bound_the_longest_kept_goes() {
        let now = Ms(100_000);
        let copies = [(1, At::Kept { since: Ms(50_000) }), (2, At::Drop(drop_of(Lies::Current))),
                      (3, At::Kept { since: Ms(u32::MAX - 20_000) }), (4, At::Kept { since: Ms(80_000) })];
        let longest = |limit| longest_kept(copies.iter().copied(), now, limit);
        assert_eq!(longest(3), None, "three kept: within the bound");
        assert_eq!(longest(2), Some(3), "its drop ended before the clock wrapped: the longest");
        assert_eq!(longest(0), Some(3), "a cook's ticket");
        assert_eq!(longest_kept(copies[1..2].iter().copied(), now, 0), None, "none kept");
    }

    const IDENTITY: [f32; 16] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];

    fn pose(transform: [f32; 16]) -> GunPose {
        // A rifle 1 m long along its model's z, 10 cm thick.
        GunPose::at(transform, GunBox::parse([-0.05, -0.05, -0.5, 0.05, 0.05, 0.5]).unwrap()).unwrap()
    }

    #[test]
    fn the_segment_enters_the_padded_box() {
        let mut at = IDENTITY;
        (at[12], at[13], at[14]) = (0.0, 0.2, 2.0);
        let gun = pose(at);
        // Looking along z from the origin: the box's near face is 1.5 m away.
        let hit = enters(&gun, [0., 0.2, 0.], [0., 0., 1.], REACH, PAD).unwrap();
        assert!((hit - (1.5 - PAD)).abs() < 1e-4, "{hit}");
        assert_eq!(enters(&gun, [0., 0.2, 0.], [0., 0., -1.], REACH, PAD), None, "behind");
        assert_eq!(enters(&gun, [0., 0.2, -1.], [0., 0., 1.], REACH, PAD), None, "beyond the reach");
        // Just off its side: 15 cm of padding catches 19 cm off the centre.
        assert!(enters(&gun, [0.19, 0.2, 0.], [0., 0., 1.], REACH, PAD).is_some());
        assert_eq!(enters(&gun, [0.21, 0.2, 0.], [0., 0., 1.], REACH, PAD), None);
        // Inside it: at once.
        assert_eq!(enters(&gun, [0., 0.2, 2.], [1., 0., 0.], REACH, PAD), Some(0.0));
    }

    #[test]
    fn the_segment_follows_the_guns_turn() {
        // The gun lying across x (turned a quarter about y: its z along x).
        let at = [0., 0., -1., 0., 0., 1., 0., 0., 1., 0., 0., 0., 1.0, 0.0, 0.0, 1.];
        let gun = pose(at);
        // Looking down at x = 1.4 (0.4 m along the gun from its centre).
        assert!(enters(&gun, [1.4, 1.0, 0.], [0., -1., 0.], REACH, PAD).is_some());
        assert_eq!(enters(&gun, [1.0, 1.0, 0.4], [0., -1., 0.], REACH, PAD), None, "its thickness is across z");
    }

    #[test]
    fn a_missed_gun_is_out_of_reach_or_not_aimed_at() {
        let mut at = IDENTITY;
        (at[12], at[13], at[14]) = (0.0, 0.2, 2.0);
        let gun = pose(at);
        // Its centre 2.01 m away, its box's half diagonal (padded) 0.6 m.
        assert!(within(&gun, [0., 0., 0.], REACH, PAD), "looking away from it in reach");
        assert!(within(&gun, [0., 0.2, -0.75], REACH, PAD), "its centre 2.75 m away");
        assert!(!within(&gun, [0., 0.2, -1.0], REACH, PAD));
        // Turned across x, at (1, 0, 0).
        let turned = pose([0., 0., -1., 0., 0., 1., 0., 0., 1., 0., 0., 0., 1.0, 0.0, 0.0, 1.]);
        assert!(within(&turned, [-1.5, 0., 0.], REACH, PAD) && !within(&turned, [-2.0, 0., 0.], REACH, PAD));
    }

    fn aimed(target: u8) -> Option<Aimed> {
        Some(Aimed { target: Place::new(target).unwrap(), sender: Place::new(3).unwrap(), places: 8 })
    }

    #[test]
    fn no_refusal_is_silent() {
        use weapon_pickup::Refusal as R;
        for why in [R::Dead, R::NoGunInHands, R::Switching, R::NotAvailable, R::SecondWeaponDisabled, R::TwoDoubleHanded] {
            assert!(refusal_key(why).to_bytes().starts_with(b"st_weapon_"), "{why:?}");
        }
        assert_eq!(cannot_key(Sight::Taken), c"st_weapon_already_taken");
    }

    #[test]
    fn a_press_on_a_gun_is_sent_once_as_its_pickup() {
        let (fire, use_) = (0x20, weapon_pickup::USE);
        let (key, sent) = press(UseKey::Up, aimed(5), use_ | fire | 0x4000);
        assert_eq!(key, UseKey::Picked);
        assert_eq!(weapon_pickup::command(sent), Place::new(5));
        assert_eq!(sent & (use_ | fire), fire);
        // Held: the game sees no Use until it is let go.
        assert_eq!(press(key, aimed(5), use_ | fire), (UseKey::Picked, fire));
        assert_eq!(press(key, None, fire), (UseKey::Up, fire));
        // Held from before the gun was aimed at: the game's.
        assert_eq!(press(UseKey::Held, aimed(5), use_), (UseKey::Held, use_));
        assert_eq!(press(UseKey::Up, None, use_), (UseKey::Held, use_));
    }

    #[test]
    fn the_server_check_and_a_carry_command_keep_use_the_games() {
        let use_ = weapon_pickup::USE;
        assert_eq!(press(UseKey::Up, aimed(3), use_).0, UseKey::Picked, "its own place's drop");
        assert_eq!(press(UseKey::Up, aimed(9), use_), (UseKey::Held, use_), "no such place in the match");
        let chord = weapon_pickup::CHORD | 0x4000 | use_;
        assert_eq!(press(UseKey::Up, aimed(5), chord), (UseKey::Held, chord), "patch 78's carry command");
    }
}
