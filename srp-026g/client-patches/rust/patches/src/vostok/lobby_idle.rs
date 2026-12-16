//! Patch 282's runtime (`patches::lobby_idle`, docs/notes/lobby-dress.md, "The idle over a
//! swap"): the idle clip the lobby's own character plays when its player is swapped, and the new
//! player's picks made that clip, at the same time into it, until its first frame is over; a
//! weapon without that clip takes the held old one for a pick, and blends its own in from it.
//!
//! The lobby plays one random clip of the held weapon's preview list after another
//! (player_logic_preview_state::selected_animations 0x296D00, each blended in over 0.3 s). Most
//! weapons share one list (the AK family's clips), so the clip playing is very often one the new
//! weapon has too.

use core::sync::atomic::{AtomicU32, Ordering};

use super::cell::GameCell;
use super::context::{Context, Reg};
use super::hook::Thread;
use super::log::{Piece, line};
use super::resources::{self, Animation, Arrived, QueryResults, QueryTag};
use super::sync::{Lock, ThreadBound};
use super::ui::c_string;
use crate::raw;

/// A player, by its address: a key to compare with, never turned back into a pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Actor(u32);

impl Actor {
    /// The renderer only compares identities. The actor is never dereferenced.
    pub fn is_player(self, player: &super::world::Player<'_>) -> bool {
        self.0 == player.this.address()
    }
}

/// A clip by the motion in it: the length and a 64-bit hash of its curves, the part of its bytes
/// that is the motion (a key; the clip may be gone when it is compared). The same motion is in
/// several files: a weapon's own folder holds a copy of the AK family's clip
/// (`weapons/ppsh/.../idle_wpn_loby_6` and `weapons/ak/.../idle_wpn_loby_6`), and one list names
/// a clip twice under two spellings (`idle_wpn_lobby_5`, `idle_wpn_loby_5`). The copies' curves
/// are the same bytes; the rest of the file is not: half of each bone record is what the exporter
/// left there, and the events (the hands' correctors and IK, by time) are each weapon's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clip {
    /// Its curves' length in bytes and their hash.
    Curves { bytes: u32, hash: u64 },
    /// Its bytes are not a clip's (none is known): the resource itself, by its address.
    File(u32),
}

impl Clip {
    /// The clip of `file`, the bytes of the resource at `address`.
    fn of(file: &[u8], address: u32) -> Self {
        match curves(file) {
            Some(curves) => Clip::Curves { bytes: curves.len() as u32, hash: hash(curves) },
            None => Clip::File(address),
        }
    }

    /// Whether `file`, the bytes of the resource at `address`, is this clip: its curves are
    /// hashed only when they are as long.
    fn is(&self, file: &[u8], address: u32) -> bool {
        match (*self, curves(file)) {
            (Clip::Curves { bytes, hash: own }, Some(curves)) => curves.len() as u32 == bytes && hash(curves) == own,
            (Clip::File(own), None) => own == address,
            _ => false,
        }
    }
}

const NAME_LIMIT: usize = 200;

/// The curves of a clip file (`.b-spline`, as the engine's cubic_spline_skeleton_animation takes
/// it and `resources-db`'s `clips.rs` reads it): `u16` bones, `u8` events, a byte; a record of
/// 48h bytes a bone and one of 10h an event; then nine channels a bone, each a `u32` count and
/// that many keys of eight bytes (a knot and a value). What follows them is the events' own
/// data. None when `file` does not hold all of that.
fn curves(file: &[u8]) -> Option<&[u8]> {
    const BONE_RECORD: usize = 0x48;
    const EVENT_RECORD: usize = 0x10;
    const CHANNELS: usize = 9;
    const KEY: usize = 8;
    let bones = usize::from(u16::from_le_bytes([*file.first()?, *file.get(1)?]));
    let events = usize::from(*file.get(2)?);
    let start = 4 + bones * BONE_RECORD + events * EVENT_RECORD;
    let mut end = start;
    for _ in 0..bones * CHANNELS {
        let count = file.get(end..end.checked_add(4)?)?;
        let keys = u32::from_le_bytes([count[0], count[1], count[2], count[3]]) as usize;
        end = keys.checked_mul(KEY)?.checked_add(end + 4)?;
    }
    file.get(start..end)
}

/// FNV-1a's 64-bit hash over `bytes`, eight at a time.
fn hash(bytes: &[u8]) -> u64 {
    // its offset basis and prime, of 16-bit parts
    const OFFSET: u64 = 0xcbf2 << 48 | 0x9ce4 << 32 | 0x8422 << 16 | 0x2325;
    const PRIME: u64 = 1 << 40 | 0x1b3;
    let (words, tail) = bytes.as_chunks::<8>();
    let tail = tail.iter().fold(0u64, |word, &byte| word << 8 | u64::from(byte));
    words
        .iter()
        .map(|word| u64::from_le_bytes(*word))
        .chain(core::iter::once(tail))
        .fold(OFFSET, |hash, word| (hash ^ word).wrapping_mul(PRIME))
}

/// What `read` makes of `resource`'s bytes and its address.
///
/// # Safety
/// `resource` is a live managed resource, on the game's thread.
unsafe fn read<R>(resource: raw::ManagedResource, read: impl FnOnce(&[u8], u32) -> R) -> R {
    // SAFETY: the caller's. The resource is pinned while its bytes are read, the game's own way
    // to read one (0x395070): the pinned pointer takes a reference, taken here first, and gives
    // it back; the bytes stay where they are while it is pinned, and `read` keeps none.
    unsafe {
        AtomicU32::from_ptr(resource.references()).fetch_add(1, Ordering::AcqRel);
        let mut pinned = raw::PinnedResourceStorage::zeroed();
        let pinned = pinned.handle();
        raw::engine_pin_resource(Some(pinned), Some(resource));
        let (from, count) = (pinned.bytes(), *pinned.count());
        let file = if from.is_null() { &[][..] } else { core::slice::from_raw_parts(from.cast_const(), count as usize) };
        let made = read(file, resource.address());
        raw::engine_unpin_resource(Some(pinned));
        made
    }
}

/// `resource`'s name in the patches' log, after `what`.
///
/// # Safety
/// `resource` is a live managed resource.
unsafe fn say(what: &str, resource: raw::ManagedResource) {
    // SAFETY: the caller's.
    let name = unsafe { resource.name_entry().and_then(|entry| c_string(entry.name(), NAME_LIMIT)) };
    let name = name.and_then(|name| name.to_str().ok()).unwrap_or("?");
    line(&[Piece::Text("lobby idle: "), Piece::Text(what), Piece::Text(name)]);
}

/// Where an idle is: its clip, the interval of it and the time into that interval; and where the
/// clip's hand events had put the held weapon's hands by then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Phase {
    pub clip: Clip,
    interval: u32,
    seconds: f32,
    hands: Option<Hands>,
}

/// The targets a weapon's hands go to, as the clips' channels last gave them: each hand's IK
/// (`left_hand_ik`, `right_hand_ik`: a locator, the gun's hand bone or the hand's own place) and
/// finger set (`left_hand_corrector`, `right_hand_corrector`). They are the weapon's state, not
/// the mixing tree's: a clip sets them only at its knots (the lobby's idles at their first frames:
/// the lobby locator and finger set), and a lexeme started inside a clip never passes the knots
/// before its start (the event iterator skips a knot before the start time,
/// n_ary_tree_animation_event_iterator), so a new player's carried idle would leave its weapon's
/// hands as constructed (the gun's hand bone and the idle finger set) until the clip ends. A world
/// carries them apart from the tree for the same reason (deserialize 0x2988A0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hands {
    ik: [HandTarget; 2],
    fingers: [FingerSet; 2],
}

/// A hand IK target, 0..5 (`hand_ik.target`): the solver indexes its locators by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HandTarget(u8);

/// A finger set, 0..4 (`finger_hand.target`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FingerSet(u8);

impl HandTarget {
    fn of(raw: u32) -> Option<Self> {
        u8::try_from(raw).ok().filter(|&target| target <= 5).map(HandTarget)
    }
}

impl FingerSet {
    fn of(raw: u32) -> Option<Self> {
        u8::try_from(raw).ok().filter(|&set| set <= 4).map(FingerSet)
    }
}

/// The weapon `player` holds, when it has hands to aim (its object at +1820h is the one with a
/// hand IK solver and a finger corrector).
///
/// # Safety
/// `player` is alive, on the lobby's thread.
unsafe fn hands_weapon(player: raw::Player) -> Option<raw::Weapon> {
    // SAFETY: the caller's player; its held item is alive while it holds it, and a client weapon's
    // object at +1820h is built with the weapon (allocate_weapon 0x24A7DF).
    unsafe {
        let held = player.held_item()?;
        if *held.vtable() != raw::image::WEAPON_VTABLE {
            return None;
        }
        let weapon = held.weapon();
        (*weapon.hands_object_vtable() == raw::image::FINGER_CORRECTION_VTABLE).then_some(weapon)
    }
}

/// The hands of the weapon `player` holds (None: no such weapon, or a target out of its range).
///
/// # Safety
/// As [`hands_weapon`].
unsafe fn hands_of(player: raw::Player) -> Option<Hands> {
    // SAFETY: the caller's; the weapon's two hands' records (hand_ik, finger_hand).
    unsafe {
        let weapon = hands_weapon(player)?;
        let ik = |hand: usize| HandTarget::of(*weapon.hand_ik().at(hand).target());
        let fingers = |hand: usize| FingerSet::of(*weapon.hand_fingers().at(hand).target());
        Some(Hands { ik: [ik(0)?, ik(1)?], fingers: [fingers(0)?, fingers(1)?] })
    }
}

/// The weapon `player` holds takes `hands` at once, as a world restores them (deserialize
/// 0x393C20, 0x390D20): each target, the one before it the same, no change running. What its
/// hands were before, when the weapon has them.
///
/// # Safety
/// As [`hands_weapon`] (its tick and draw read these on the same thread).
unsafe fn give_hands(player: raw::Player, hands: &Hands) -> Option<Hands> {
    // SAFETY: the caller's; the weapon's own records, written as its deserialize writes them.
    unsafe {
        let before = hands_of(player)?;
        let weapon = hands_weapon(player)?;
        for hand in 0..2 {
            let ik = weapon.hand_ik().at(hand);
            let target = u32::from(hands.ik[hand].0);
            *ik.target() = target;
            *ik.previous() = target;
            *ik.blend_end() = 0;
            let fingers = weapon.hand_fingers().at(hand);
            let set = u32::from(hands.fingers[hand].0);
            *fingers.target() = set;
            *fingers.previous() = set;
            *fingers.blend_end() = 0;
        }
        Some(before)
    }
}

/// The game's blend between two idles, in seconds (selected_animations 0x296D68: 0.3).
const BLEND_SECONDS: f32 = 0.3;

impl Phase {
    /// The time into the interval, in milliseconds (for a log line).
    pub fn millis(&self) -> u32 {
        (self.seconds.max(0.0) * 1000.0) as u32
    }

    /// Whether an interval `length` seconds long goes on from here: the time is in it with more
    /// than a blend's time left. An idle that close to its end is about to change by itself, and
    /// a lexeme started there would end, and be picked again, many times in one tick.
    fn goes_on(&self, length: f32) -> bool {
        (0.0..length - BLEND_SECONDS).contains(&self.seconds)
    }
}

/// # Safety
/// `character` is a live lobby character, on the lobby's thread.
unsafe fn own(character: raw::LobbyCharacter) -> bool {
    // SAFETY: the caller's; its menu lives with it, and the menu's own character is its field.
    unsafe { character.menu().and_then(|menu| menu.character()) == Some(character) }
}

/// The idle clip each player's preview state picked last, by the player's and the clip's
/// addresses (keys): the lobby's three characters and one more.
static PICKED: GameCell<[Option<(u32, u32)>; 4]> = GameCell::new([None; 4]);

/// A preview state's lexeme is made (`lobby_idle.start`): a list's place lent at the pick holds
/// its own clip again, and the clip picked is its player's idle. The player's mixing tree also
/// plays the held item's own clip, and during a blend the idle before, so this is how the idle
/// is told among them.
pub fn lexeme_made(ctx: &Context<'_>) {
    let thread = ctx.thread();
    let loan = give_back(thread);
    // SAFETY: the site's EBX and EDI: the preview state and the lexeme parameters
    // animation_lexeme_init just filled with the picked clip's intervals (the first holds it).
    let picked = unsafe {
        let Some(state) = raw::site::lobby_idle_start::state(ctx) else { return };
        let Some(player) = state.selector().and_then(|selector| selector.preview_player()) else { return };
        // A squat never lends its phase to a replacement player, even if the lobby
        // releases its resources before replacing the player.
        if loan == Some(Loan::Rest) {
            PICKED.update(thread, |mut all| {
                for entry in &mut all {
                    if entry.is_some_and(|(who, _)| who == player.address()) {
                        *entry = None;
                    }
                }
                all
            });
            return;
        }
        let Some(parameters) = raw::site::lobby_idle_start::parameters(ctx) else { return };
        if *parameters.count() == 0 {
            return;
        }
        let Some(clip) = parameters.intervals().and_then(|intervals| intervals.at(0).clip()) else { return };
        (player.address(), clip.address())
    };
    let mut all = PICKED.get(thread);
    match all.iter().position(|slot| slot.is_some_and(|(player, _)| player == picked.0)) {
        Some(at) => all[at] = Some(picked),
        None => {
            all.rotate_right(1);
            all[0] = Some(picked);
        }
    }
    PICKED.set(thread, all);
}

/// The idle `player` plays: the state of its tree that plays the clip its preview state picked
/// last (`PICKED`), when it has more than a blend's time left to play ([`Phase::goes_on`]), and
/// that clip.
///
/// # Safety
/// `player` is alive, its animation tree its own (on the lobby's thread, between ticks).
unsafe fn playing(thread: &Thread, player: raw::Player) -> Option<(Phase, raw::ManagedResource)> {
    let idle = PICKED.get(thread).into_iter().flatten().find(|(picked, _)| *picked == player.address())?.1;
    // SAFETY: the caller's; the tree holds animation_count consecutive states while it lives, and
    // each state's node its intervals, the state's +5Ch the one it plays (read the same way at
    // 0x39EE24..0x39EE36).
    unsafe {
        let tree = player.animation_tree()?;
        let states = tree.animations()?;
        (0..*tree.animation_count() as usize).find_map(|at| {
            let state = states.at(at);
            let interval = *state.interval();
            let resource = state.node()?.intervals()?.at(interval as usize).clip()?;
            if resource.address() != idle {
                return None;
            }
            let length = *state.node()?.intervals()?.at(interval as usize).length();
            let phase = Phase { clip: read(resource, Clip::of), interval, seconds: *state.seconds(), hands: hands_of(player) };
            phase.goes_on(length).then_some((phase, resource))
        })
    }
}

/// The old idle's clip, one reference of it ours, from the swap until the new player's first
/// lexeme: the clip a cross-fade starts from, when the new weapon has it not.
static HELD: GameCell<Option<raw::ManagedResource>> = GameCell::new(None);

/// The held clip goes back (the resource goes with our reference when it is the last).
fn let_go(thread: &Thread) {
    let Some(resource) = HELD.get(thread) else { return };
    HELD.set(thread, None);
    let holder = resource.address();
    // SAFETY: one reference of the resource is ours (`hold`); the game's own release of a
    // managed pointer (0x11450), on the game's thread, over a holder of ours it does not clear.
    unsafe { raw::engine_managed_release((&holder as *const u32).cast_mut().cast()) };
}

/// `resource` is held (one reference ours) in place of the clip held before.
///
/// # Safety
/// `resource` is a live managed resource.
unsafe fn hold(thread: &Thread, resource: raw::ManagedResource) {
    let_go(thread);
    // SAFETY: the caller's; a reference taken as the game takes one (lock xadd +DCh, 0x296D51).
    unsafe { AtomicU32::from_ptr(resource.references()).fetch_add(1, Ordering::AcqRel) };
    HELD.set(thread, Some(resource));
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Loan { Swap, Rest, Empty }

/// A preview list's place lent for one pick, and the clip it holds.
#[derive(Clone, Copy)]
struct Lent {
    entry: raw::PreviewClipEntry,
    original: Option<raw::ManagedResource>,
    loan: Loan,
}

static LENT: GameCell<Option<Lent>> = GameCell::new(None);

/// # Safety
/// At a weapon or empty-hand pick, `entry` is the chosen slot of the
/// live list. The caller owns a reference to `clip` through the matching
/// start or empty_taken hook in this same call.
unsafe fn lend(thread: &Thread, entry: raw::PreviewClipEntry, clip: raw::ManagedResource, loan: Loan) -> bool {
    if LENT.get(thread).is_some() {
        return false;
    }
    // SAFETY: this list is read to acquire a reference at 0x296D33..51. No exit
    // intervenes before 0x296E29, where give_back restores the original reference.
    unsafe {
        LENT.set(thread, Some(Lent { entry, original: entry.clip(), loan }));
        entry.set_clip(Some(clip));
    }
    true
}

/// on_player_ready before the shown player is taken out (`lobby_idle.replacing`), for the lobby's
/// own character (None for another): the idle its shown player plays, when a made player is to
/// take its place (None: a cancelled player, no player shown, no idle); its clip is held.
pub fn replacing(ctx: &Context<'_>) -> Option<Option<Phase>> {
    let thread = ctx.thread();
    // SAFETY: the site's EBX, on_player_ready's character, on the lobby's thread; its shown
    // player is still in the scene, untouched by this call so far, its clips alive.
    unsafe {
        let character = raw::site::lobby_idle_replacing::character(ctx).filter(|c| own(*c))?;
        let idle = if *character.cancelled() != 0 { None } else { character.player().and_then(|player| playing(thread, player)) };
        match idle {
            Some((phase, resource)) => {
                hold(thread, resource);
                Some(Some(phase))
            }
            None => {
                let_go(thread);
                Some(None)
            }
        }
    }
}

/// on_player_ready with the made player in place, before its spawn (`lobby_idle.installed`): that
/// player, when the character is the lobby's own.
pub fn installed(ctx: &Context<'_>) -> Option<Actor> {
    // SAFETY: the site's EBX, the character whose new player on_player_ready just put in.
    unsafe {
        let character = raw::site::lobby_idle_installed::character(ctx).filter(|c| own(*c))?;
        character.player().map(|player| Actor(player.address()))
    }
}

/// How a pick of the new player's was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// Its weapon's list has the old idle's clip: picked.
    Same,
    /// It has it not: the held old clip is lent the game's pick's place for this pick.
    Lent,
    /// It has it not, and no clip is held: the game's pick.
    Own,
}

/// Whose file of the old idle's clip a carried lexeme plays.
///
/// The hands' targets are the old weapon's clip knots' (`left_hand_ik`, ...: the lobby's AK clips
/// put both hands on the lobby locators). They hold for the new weapon only when it plays the same
/// clip: another weapon's own clips may never set them again (the PKP's two lobby clips have no IK
/// channel at all, so its hands stay on the gun's hand bones as constructed; the TT-33's put the
/// left hand at its own place at frames 4 and 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carried {
    /// The new weapon's own file of the clip ([`Pick::Same`]): its knots are the old one's.
    Own,
    /// The old clip, lent for one pick ([`Pick::Lent`]): the new weapon's own clip comes next.
    Lent,
}

/// The preview state at `lobby_idle.pick`, when it is `actor`'s (None for another's): its pick is
/// `phase`'s clip, its own or the held one. With `log`, the list's clips' names are said.
pub fn pick(ctx: &mut Context<'_>, actor: Actor, phase: &Phase, log: bool) -> Option<Pick> {
    let thread = ctx.thread();
    // SAFETY: the site's EBX, the preview state choosing; its selector's player is the one whose
    // animation player it subscribed to (initialize 0x296B55); its list holds `count` managed
    // clips, indexed by the pick (0x296D1E), each alive while the state holds it. A place lent is
    // given back at `lobby_idle.start` in the same call (0x296D1E..0x296E29 has no way out), which
    // reads it only to take the clip (0x296D33..0x296D51, its own reference).
    unsafe {
        let state = raw::site::lobby_idle_pick::state(ctx)?;
        let player = state.selector()?.preview_player()?;
        if player.address() != actor.0 {
            return None;
        }
        let clips = state.clips()?;
        let count = *state.count() as usize;
        if log {
            for at in 0..count {
                if let Some(resource) = clips.at(at).clip() {
                    say("the new weapon's clip ", resource);
                }
            }
        }
        let own = (0..count).find(|&at| clips.at(at).clip().is_some_and(|resource| read(resource, |file, address| phase.clip.is(file, address))));
        if log && let Some(resource) = own.and_then(|at| clips.at(at).clip()) {
            say("the same clip in the new weapon's list ", resource);
        }
        if let Some(index) = own {
            ctx.set_reg(Reg::Eax, index as u32);
            return Some(Pick::Same);
        }
        let index = ctx.reg(Reg::Eax) as usize;
        match HELD.get(thread) {
            Some(held) if index < count && lend(thread, clips.at(index), held, Loan::Swap) => Some(Pick::Lent),
            _ => Some(Pick::Own),
        }
    }
}

/// The lexeme's parameters at `lobby_idle.start`, after [`lexeme_made`], when the preview state
/// is `actor`'s (None for another's): the picked clip starts in `phase`'s interval at its time,
/// when its intervals are that clip's and the time is within the interval with more than a
/// blend's time left (Some(true)); Some(false) when they are not (the game's start stays). The
/// held clip goes back either way: the lexeme holds its own references. A clip started inside
/// itself passes none of its hand knots before that time, so the new weapon's own file of the
/// clip ([`Carried::Own`]) takes the hands the old player's had there ([`Hands`]); with `log`,
/// what they were and what they are. A lent clip ([`Carried::Lent`]) leaves the hands as the new
/// weapon made them: its own clip, picked next from its start, sets them by its own knots.
pub fn start(ctx: &Context<'_>, actor: Actor, phase: &Phase, carried: Carried, log: bool) -> Option<bool> {
    let thread = ctx.thread();
    // SAFETY: the site's EBX and EDI: the preview state, and the lexeme parameters
    // animation_lexeme_init just filled with the picked clip's `count` intervals; nothing has read
    // their start yet (binary_tree_animation_node at 0x296E33).
    unsafe {
        let state = raw::site::lobby_idle_start::state(ctx)?;
        if state.selector()?.preview_player()?.address() != actor.0 {
            return None;
        }
        let parameters = raw::site::lobby_idle_start::parameters(ctx)?;
        let started = match parameters.intervals() {
            Some(intervals) if phase.interval < *parameters.count() => {
                let interval = intervals.at(phase.interval as usize);
                let same = interval.clip().is_some_and(|resource| read(resource, |file, address| phase.clip.is(file, address)));
                same && phase.goes_on(*interval.length())
            }
            _ => false,
        };
        if started {
            *parameters.start_interval() = phase.interval;
            *parameters.start_seconds() = phase.seconds;
            if carried == Carried::Own
                && let Some(hands) = phase.hands.as_ref()
                && let Some(player) = state.selector().and_then(|selector| selector.preview_player())
                && let Some(before) = give_hands(player, hands)
                && log
            {
                say_hands(&before, hands);
            }
        }
        let_go(thread);
        Some(started)
    }
}

/// The hands a carried idle gave the new weapon, in the patches' log: each target as constructed
/// (4 the gun's hand bone, fingers 0 the idle set) or as before, and as the old player's.
fn say_hands(before: &Hands, given: &Hands) {
    let n = |value: u8| Piece::Dec(u32::from(value));
    line(&[
        Piece::Text("lobby idle: the new weapon's hands take the old player's: left IK "), n(before.ik[0].0), Piece::Text(" -> "),
        n(given.ik[0].0), Piece::Text(", right IK "), n(before.ik[1].0), Piece::Text(" -> "), n(given.ik[1].0),
        Piece::Text(", left fingers "), n(before.fingers[0].0), Piece::Text(" -> "), n(given.fingers[0].0),
        Piece::Text(", right fingers "), n(before.fingers[1].0), Piece::Text(" -> "), n(given.fingers[1].0),
    ]);
}

/// A list's place lent at the pick holds its own clip again (at `lobby_idle.start`, in the same
/// selected_animations call; nothing when none is lent).
fn give_back(thread: &Thread) -> Option<Loan> {
    let Lent { entry, original, loan } = LENT.get(thread)?;
    LENT.set(thread, None);
    // SAFETY: the place was lent in this same call (`pick`); the list holds it and the reference
    // of the clip it is given back, which it never gave up.
    unsafe { entry.set_clip(original) };
    Some(loan)
}

/// The clips are a single asset for the lobby. Loading them separately
/// could let a player sit down before there is a way to get up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestClip { Down, Hold, Up }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carry { Long, Heavy, Sidearm, Empty }

impl RestClip {
    fn select<T>(self, clips: &[T; resources::REST_CLIPS], carry: Carry) -> &T {
        let [down, hold, up, side_down, side_up, empty_down, empty_up, heavy_down, heavy_up] = clips;
        match (self, carry) {
            (Self::Hold, _) => hold,
            (Self::Down, Carry::Heavy) => heavy_down,
            (Self::Up, Carry::Heavy) => heavy_up,
            (Self::Down, Carry::Long) => down,
            (Self::Up, Carry::Long) => up,
            (Self::Down, Carry::Sidearm) => side_down,
            (Self::Up, Carry::Sidearm) => side_up,
            (Self::Down, Carry::Empty) => empty_down,
            (Self::Up, Carry::Empty) => empty_up,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Load<T> {
    Empty,
    Loading,
    /// The lobby went away during its query. Only one query can be outstanding,
    /// so a returning lobby can use it again until its callback runs.
    Discarding,
    Ready(T),
    Missing,
}

enum Request<T> { Prepare, Finished(Option<T>), Unload }

#[derive(Debug, PartialEq, Eq)]
enum Work<T> { Query, Wait, Ready, Release(T) }

fn load<T>(state: &mut Load<T>, event: Request<T>) -> Work<T> {
    let (next, work) = match (core::mem::replace(state, Load::Empty), event) {
        (Load::Empty, Request::Prepare) => (Load::Loading, Work::Query),
        (Load::Ready(clips), Request::Prepare) => (Load::Ready(clips), Work::Ready),
        (Load::Loading | Load::Discarding, Request::Prepare) => (Load::Loading, Work::Wait),
        (Load::Missing, Request::Prepare) => (Load::Missing, Work::Wait),
        (Load::Loading, Request::Finished(result)) => (result.map_or(Load::Missing, Load::Ready), Work::Wait),
        (Load::Discarding, Request::Finished(result)) => (Load::Empty, result.map_or(Work::Wait, Work::Release)),
        (other, Request::Finished(result)) => (other, result.map_or(Work::Wait, Work::Release)),
        (Load::Ready(clips), Request::Unload) => (Load::Empty, Work::Release(clips)),
        (Load::Loading | Load::Discarding, Request::Unload) => (Load::Discarding, Work::Wait),
        (Load::Missing | Load::Empty, Request::Unload) => (Load::Empty, Work::Wait),
    };
    *state = next;
    work
}

type RestSet = ThreadBound<[Animation; resources::REST_CLIPS]>;
static REST: Lock<Load<RestSet>> = Lock::new(Load::Empty);

fn request(thread: &Thread, event: Request<RestSet>) -> bool {
    // Both the engine query and the final releases run outside the lock.
    match REST.with(thread, |state| load(state, event)) {
        Work::Ready => return true,
        Work::Wait => {}
        Work::Query => resources::query_animations(thread, &[
            c"resources/animations/single/human/camp/sit_ground_foot_in",
            c"resources/animations/single/human/camp/sit_ground_foot_idle",
            c"resources/animations/single/human/camp/sit_ground_foot_out",
            c"resources/animations/single/human/camp/sit_ground_foot_in_side",
            c"resources/animations/single/human/camp/sit_ground_foot_out_side",
            c"resources/animations/single/human/camp/sit_ground_foot_in_empty",
            c"resources/animations/single/human/camp/sit_ground_foot_out_empty",
            c"resources/animations/single/human/camp/sit_ground_foot_in_heavy",
            c"resources/animations/single/human/camp/sit_ground_foot_out_heavy",
        ], super::lobby_idle_on_rest_loaded_entry()),
        Work::Release(clips) => drop(clips),
    }
    false
}

/// On the local character's frame. Until all clips arrive, keep playing normal idles.
pub fn prepare_rest(ctx: &Context<'_>) -> bool {
    request(ctx.thread(), Request::Prepare)
}

/// Class 31h returns skeleton_animation_data, already baked by 0x3B4F40.
/// The first seven words describe the bone names, events, bone tracks and
/// animation kind. Each of our four hand events has a single knot.
fn baked_rest(bytes: &[u8]) -> bool {
    const BONES: u32 = 70;
    const HEADER: u32 = 0x1c;
    const TRACKS: u32 = HEADER + BONES * 0x48;
    let Some(header) = bytes.first_chunk::<28>() else { return false };
    let [names, count, events, offset, bones, tracks, kind] =
        core::array::from_fn(|i| u32::from_le_bytes(header.as_chunks::<4>().0[i]));
    // Offsets on the event pair are relative to the pair itself (+8).
    // The four 44-byte descriptors precede one byte and one f32 per cue.
    [names, count, events, bones, tracks, kind] == [HEADER, BONES, 4, BONES, TRACKS, 0]
        && offset as usize >= (TRACKS + BONES * 0x48) as usize - 8
        && bytes.len().checked_sub(8 + 4 * (44 + 5)) == Some(offset as usize)
}

/// The resource system runs this callback on the thread that made the query.
pub fn on_rest_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let thread = results.thread();
    let Arrived::Animations(clips) = results.arrived(tag) else { return };
    let ready = clips.filter(|clips| clips.iter().all(|clip| {
        // SAFETY: the callback took a managed reference for each clip. The lobby
        // expects full, non-additive previews on the same 70-bone skeleton.
        unsafe { read(clip.0, |file, _| baked_rest(file)) }
    }));
    if ready.is_none() {
        line(&[Piece::Text("lobby idle: rest animations unavailable, keeping the standing idles")]);
    }
    request(thread, Request::Finished(ready.map(|clips| ThreadBound::new(thread, clips))));
}

/// The preview tree already owns references for its selected lexemes.
pub fn unload_rest(ctx: &Context<'_>) {
    request(ctx.thread(), Request::Unload);
}

/// A preview slot, valid only during the selecting hook. The native
/// empty-hands selector has no weapon or hand targets to update.
pub struct RestPick<'a> {
    thread: &'a Thread,
    entry: raw::PreviewClipEntry,
    owner: PreviewOwner,
}

enum PreviewOwner {
    Weapon(raw::Player, Carry),
    EmptyHands,
}

impl RestPick<'_> {
    pub fn carry(&self) -> Carry {
        match self.owner {
            PreviewOwner::Weapon(_, carry) => carry,
            PreviewOwner::EmptyHands => Carry::Empty,
        }
    }

    pub fn play(self, clip: RestClip) -> bool {
        let carry = self.carry();
        let thread = self.thread;
        let loan = match self.owner {
            PreviewOwner::Weapon(..) => Loan::Rest,
            PreviewOwner::EmptyHands => Loan::Empty,
        };
        let lent = REST.with(thread, |state| match state {
            Load::Ready(set) => set.get(thread).is_some_and(|clips| {
                // SAFETY: the selector owns the slot until its taken hook.
                // The set keeps the resource alive through the acquisition.
                unsafe { lend(thread, self.entry, clip.select(clips, carry).0, loan) }
            }),
            _ => false,
        });
        if lent && let PreviewOwner::Weapon(player, _) = self.owner
            && (clip != RestClip::Down || !matches!(carry, Carry::Long | Carry::Heavy))
        {
            // SAFETY: this selector's player is live throughout the hook.
            // Only a two-handed stow needs staggered hand releases.
            unsafe { give_hands(player, &Hands { ik: [HandTarget(5); 2], fingers: [FingerSet(4); 2] }) };
        }
        lent
    }
}

pub fn weapon_pick<'a>(ctx: &'a Context<'_>, actor: Actor) -> Option<RestPick<'a>> {
    let thread = ctx.thread();
    let index = ctx.reg(Reg::Eax) as usize;
    // SAFETY: lobby_idle.pick, as in pick. The local player owns this preview list
    // until the end of selected_animations. The rest set is held on that same
    // thread until the lobby unloads, after lexeme_made restores the slot.
    unsafe {
        let state = raw::site::lobby_idle_pick::state(ctx)?;
        let player = state.selector()?.preview_player()?;
        if player.address() != actor.0 || index >= *state.count() as usize {
            return None;
        }
        let list = state.clips()?;
        // A kit change can switch preview families while the common loop
        // is playing. Inspect the new player's own slot before lending it.
        // An unnamed resource can still be distinguished by the preview
        // list (four sidearm slots, two heavy slots, nine rifle slots).
        let name = list.at(index).clip().and_then(|clip| clip.name_entry())
            .and_then(|entry| c_string(entry.name(), NAME_LIMIT));
        let path = name.map(|value| value.to_bytes()).unwrap_or_default();
        let carry = if hands_weapon(player).is_none() || path.ends_with(b"/idle_lobby") {
            Carry::Empty
        } else if path.split(|&byte| byte == b'/').any(|part| part == b"tt33") || *state.count() == 4 {
            Carry::Sidearm
        } else if path.split(|&byte| byte == b'/').any(|part| part == b"pkp_pecheneg") || *state.count() == 2 {
            Carry::Heavy
        } else {
            Carry::Long
        };
        Some(RestPick { thread, entry: list.at(index), owner: PreviewOwner::Weapon(player, carry) })
    }
}

/// Frame of the requested rest clip in this player's mixing tree, before
/// the tick. The tree can also contain the item and an outgoing preview.
pub fn rest_frame(ctx: &Context<'_>, actor: Actor, clip: RestClip, carry: Carry) -> Option<u32> {
    let thread = ctx.thread();
    let wanted = REST.with(thread, |state| match state {
        Load::Ready(set) => {
            let clips = set.get(thread)?;
            Some(clip.select(clips, carry).0.address())
        }
        _ => None,
    })?;
    // SAFETY: lobby_dress.frame, the same player and tree lifetime as
    // `frame` and `playing`. The current interval belongs to the state's
    // node and holds a reference to its resource throughout this call.
    unsafe {
        let character = raw::site::lobby_dress_frame::frame(ctx)?.character().filter(|c| own(*c))?;
        let player = character.player().filter(|player| player.address() == actor.0)?;
        let tree = player.animation_tree()?;
        let states = tree.animations()?;
        (0..*tree.animation_count() as usize).find_map(|at| {
            let state = states.at(at);
            let interval = state.node()?.intervals()?.at(*state.interval() as usize);
            let address = interval.clip()?.address();
            (address == wanted).then(|| (*state.seconds() * 30.0) as u32)
        })
    }
}

/// The unarmed player uses empty_hands::animation_expression, which
/// chooses a slot directly instead of building a weapon preview state.
pub fn empty_pick<'a>(ctx: &'a Context<'_>, actor: Actor) -> Option<RestPick<'a>> {
    // SAFETY: EBX is the active empty_hands, the user is set at 0x29990E.
    // EDI is its selected slot. Both branches reach empty_taken before
    // another selection can reuse the slot.
    unsafe {
        let hands = raw::site::lobby_idle_empty_pick::hands(ctx)?;
        if hands.user()?.address() != actor.0 {
            return None;
        }
        let entry = raw::site::lobby_idle_empty_pick::slot(ctx)?;
        Some(RestPick { thread: ctx.thread(), entry, owner: PreviewOwner::EmptyHands })
    }
}

pub fn empty_taken(thread: &Thread) {
    if LENT.get(thread).is_some_and(|loan| loan.loan == Loan::Empty) {
        give_back(thread);
    }
}

/// Whether the preview state at `lobby_idle.pick` is `actor`'s.
pub fn picks_for(ctx: &Context<'_>, actor: Actor) -> bool {
    // SAFETY: the site's EBX, the preview state choosing; its selector's player (0x296B55).
    unsafe {
        raw::site::lobby_idle_pick::state(ctx)
            .and_then(|state| state.selector())
            .and_then(|selector| selector.preview_player())
            .is_some_and(|player| player.address() == actor.0)
    }
}

/// The lobby's own character's update begins (`lobby_dress.frame`) and its player is `actor`:
/// its animations are selected again at this frame's tick (base_player::tick_animations
/// 0x2D8EF1: +33Eh), so the preview state picks the weapon's own clip and blends it in over
/// 0.3 s, as it blends every next idle. Nothing when the character or its player is another.
pub fn select_again(ctx: &Context<'_>, actor: Actor) {
    // SAFETY: the site's ESP+4, the character update runs for, on the lobby's thread; its player
    // is alive while it is shown, and the tick that reads +33Eh comes after this hook (update_to
    // 0x284A73).
    unsafe {
        let character = raw::site::lobby_dress_frame::frame(ctx).and_then(|frame| frame.character()).filter(|c| own(*c));
        if let Some(player) = character.and_then(|character| character.player()).filter(|player| player.address() == actor.0) {
            *player.need_to_select_animations() = 1;
        }
    }
}

/// The lobby's own character's update begins (`lobby_dress.frame`): the player it shows (None:
/// none). None for another character.
pub fn frame(ctx: &Context<'_>) -> Option<Option<Actor>> {
    // SAFETY: the site's ESP+4, the character update runs for, on the lobby's thread.
    unsafe {
        let character = raw::site::lobby_dress_frame::frame(ctx)?.character().filter(|c| own(*c))?;
        Some(character.player().map(|player| Actor(player.address())))
    }
}

/// A pick of `actor`'s preview state that nothing carries, in the patches' log: the idle it
/// played and how far into it (an idle at its end is the game's next; one in its middle is
/// selected again). Nothing for another player's pick.
pub fn say_pick(ctx: &Context<'_>, actor: Actor) {
    let thread = ctx.thread();
    // SAFETY: the site's EBX, the preview state choosing (as `pick`); its player is alive and its
    // tree its own while it selects its animations.
    unsafe {
        let Some(state) = raw::site::lobby_idle_pick::state(ctx) else { return };
        let Some(player) = state.selector().and_then(|selector| selector.preview_player()) else { return };
        if player.address() != actor.0 {
            return;
        }
        let picked = PICKED.get(thread).into_iter().flatten().find(|(of, _)| *of == player.address());
        let playing = picked.and_then(|(_, idle)| {
            let tree = player.animation_tree()?;
            let states = tree.animations()?;
            (0..*tree.animation_count() as usize).find_map(|at| {
                let state = states.at(at);
                let interval = state.node()?.intervals()?.at(*state.interval() as usize);
                (interval.clip()?.address() == idle).then(|| (*state.seconds(), *interval.length()))
            })
        });
        let millis = |seconds: f32| (seconds.max(0.0) * 1000.0) as u32;
        match playing {
            Some((seconds, length)) => line(&[
                Piece::Text("lobby idle: the shown player picks an idle, the one before "), Piece::Dec(millis(seconds)),
                Piece::Text(" ms into its "), Piece::Dec(millis(length)), Piece::Text(" ms"),
            ]),
            None => line(&[Piece::Text("lobby idle: the shown player picks an idle, none of its playing")]),
        }
    }
}

/// The shown player's idle (the clip its preview state picked last), in the patches' log.
pub fn say_playing(ctx: &Context<'_>) {
    let thread = ctx.thread();
    // SAFETY: as `replacing`.
    unsafe {
        let Some(character) = raw::site::lobby_idle_replacing::character(ctx).filter(|c| own(*c)) else { return };
        let Some(player) = character.player() else { return };
        let picked = PICKED.get(thread).into_iter().flatten().find(|(of, _)| *of == player.address());
        let Some(tree) = player.animation_tree() else { return };
        let Some(states) = tree.animations() else { return };
        for at in 0..*tree.animation_count() as usize {
            let state = states.at(at);
            let Some(intervals) = state.node().and_then(|node| node.intervals()) else { continue };
            if let Some(resource) = intervals.at(*state.interval() as usize).clip()
                && picked.is_some_and(|(_, idle)| idle == resource.address())
            {
                say("the old player's idle ", resource);
            }
        }
    }
}

#[cfg(test)]
pub fn test_phase(clip: u32, interval: u32, seconds: f32) -> Phase {
    Phase { clip: Clip::File(clip), interval, seconds, hands: None }
}

#[cfg(test)]
pub fn test_actor(address: u32) -> Actor {
    Actor(address)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_query_covers_all_rest_poses_until_unload() {
        let mut state = Load::Empty;
        assert_eq!(load(&mut state, Request::Prepare), Work::Query);
        assert_eq!(load(&mut state, Request::Prepare), Work::Wait);
        load(&mut state, Request::Finished(Some([3, 5, 7, 9, 11, 13, 15, 19, 21])));
        assert_eq!(load(&mut state, Request::Prepare), Work::Ready);
        let Load::Ready(clips) = &state else { panic!("no clips") };
        assert_eq!(*RestClip::Down.select(clips, Carry::Long), 3);
        assert_eq!(*RestClip::Hold.select(clips, Carry::Long), 5);
        assert_eq!(*RestClip::Up.select(clips, Carry::Long), 7);
        assert_eq!(*RestClip::Down.select(clips, Carry::Sidearm), 9);
        assert_eq!(*RestClip::Up.select(clips, Carry::Sidearm), 11);
        assert_eq!(*RestClip::Down.select(clips, Carry::Empty), 13);
        assert_eq!(*RestClip::Up.select(clips, Carry::Empty), 15);
        assert_eq!(*RestClip::Hold.select(clips, Carry::Sidearm), 5);
        assert_eq!(*RestClip::Down.select(clips, Carry::Heavy), 19);
        assert_eq!(*RestClip::Up.select(clips, Carry::Heavy), 21);
        assert_eq!(load(&mut state, Request::Unload), Work::Release([3, 5, 7, 9, 11, 13, 15, 19, 21]));
        assert_eq!(load(&mut state, Request::Unload), Work::Wait);
        assert_eq!(state, Load::Empty);
    }

    #[test]
    fn a_late_callback_gives_every_clip_back_unless_the_lobby_returned() {
        let mut state = Load::Loading;
        load(&mut state, Request::Unload);
        assert_eq!(load(&mut state, Request::Finished(Some(1))), Work::Release(1));
        assert_eq!(state, Load::Empty);
        assert_eq!(load(&mut state, Request::Prepare), Work::Query);
        load(&mut state, Request::Unload);
        assert_eq!(load(&mut state, Request::Prepare), Work::Wait);
        load(&mut state, Request::Finished(Some(2)));
        assert_eq!(state, Load::Ready(2));
    }

    #[test]
    fn missing_clips_disable_rest_until_the_next_lobby() {
        let mut state = Load::<()>::Loading;
        load(&mut state, Request::Finished(None));
        assert_eq!(load(&mut state, Request::Prepare), Work::Wait);
        assert_eq!(state, Load::Missing);
        load(&mut state, Request::Unload);
        assert_eq!(load(&mut state, Request::Prepare), Work::Query);
    }

    /// A clip file of `bones` bones and `events` events: `records` fills its bone and event
    /// records, every channel holds `keys` keys of `key`, and `tail` follows the curves.
    fn file(bones: u16, events: u8, records: u8, keys: u32, key: u8, tail: &[u8]) -> Vec<u8> {
        let mut file = bones.to_le_bytes().to_vec();
        file.extend([events, 0]);
        file.extend(std::iter::repeat_n(records, usize::from(bones) * 0x48 + usize::from(events) * 0x10));
        for _ in 0..u32::from(bones) * 9 {
            file.extend(keys.to_le_bytes());
            file.extend(std::iter::repeat_n(key, keys as usize * 8));
        }
        file.extend(tail);
        file
    }

    #[test]
    fn the_curves_are_the_channels_between_the_records_and_the_events_data() {
        let clip = file(2, 3, 0xAA, 5, 7, b"left_hand_ik");
        let start = 4 + 2 * 0x48 + 3 * 0x10;
        assert_eq!(curves(&clip), Some(&clip[start..clip.len() - 12]));
        assert_eq!(curves(&clip).map(<[u8]>::len), Some(2 * 9 * (4 + 5 * 8)));
        // no bone: no curve; a file cut inside a channel, its header or its count: no clip
        assert_eq!(curves(&file(0, 1, 0, 0, 0, b"x")), Some(&[][..]));
        assert_eq!(curves(&clip[..clip.len() - 13]), None);
        assert_eq!(curves(&clip[..start + 2]), None);
        assert_eq!(curves(&clip[..3]), None);
        assert_eq!(curves(&[]), None);
        // a count no file holds
        let mut huge = clip.clone();
        huge[start..start + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(curves(&huge), None);
    }

    #[test]
    fn a_copy_with_other_records_and_events_is_the_same_clip_and_other_curves_are_not() {
        let ak = file(2, 4, 0x11, 5, 7, b"left_hand_ik\x001");
        let ppsh = file(2, 4, 0x03, 5, 7, b"right_hand_corrector");
        let clip = Clip::of(&ak, 0x1000);
        assert_eq!(clip, Clip::of(&ppsh, 0x2000));
        assert!(clip.is(&ppsh, 0x2000));
        // one key's value another: another clip, of the same length
        let mut other = ak.clone();
        let last_key = ak.len() - 18;
        other[last_key] ^= 1;
        assert!(!clip.is(&other, 0x1000));
        assert_ne!(clip, Clip::of(&other, 0x1000));
        // more keys: another clip, told by the length alone
        assert!(!clip.is(&file(2, 4, 0x11, 6, 7, b""), 0x1000));
    }

    #[test]
    fn bytes_that_are_no_clip_are_their_own_resource_alone() {
        let clip = Clip::of(b"no", 0x1000);
        assert_eq!(clip, Clip::File(0x1000));
        assert!(clip.is(b"no", 0x1000));
        assert!(!clip.is(b"no", 0x2000));
        assert!(!clip.is(&file(1, 0, 0, 1, 0, b""), 0x1000));
        assert!(!Clip::of(&file(1, 0, 0, 1, 0, b""), 0x1000).is(b"no", 0x1000));
    }

    #[test]
    fn an_idle_goes_on_only_with_more_than_a_blend_left() {
        let at = |seconds| test_phase(1, 0, seconds);
        assert!(at(0.0).goes_on(10.0));
        assert!(at(9.6).goes_on(10.0));
        assert!(!at(9.8).goes_on(10.0));
        assert!(!at(10.5).goes_on(10.0));
        assert!(!at(-0.1).goes_on(10.0));
        assert!(!at(0.0).goes_on(0.2));
    }
}
