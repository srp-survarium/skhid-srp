//! Patch 391's hooks and the one owner of the sets' extras
//! (crate::animation_sets): what a set config names beside its slots, read at
//! the set's cook, asked for in the same query, kept with the set and
//! registered with it. A cook may run on any of the game's resource threads,
//! the registration on the match load's: the table is behind a lock, and a
//! reference is never given back under it (the last one destroys a set,
//! whose destructor asks the table).

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, Ordering};

use super::config::{ConfigTable, ConfigValue};
use super::log::{Piece, line};
use super::world::read;
use super::{Context, Lock, Reg, Thread};
use crate::animation_sets::{Extra, Holder, Other, Refused, Sets, Sibling, chosen};
use crate::srp_modifiers::KitSrp;
use crate::raw;

/// A 0.26 set config's key naming its 0.21 sibling: a set's path.
const SIBLING: &CStr = c"srp_animation_set_021";
/// A 0.21 set config's keys naming its gun-stock hits: the standing hit's
/// and the sprint hit's [first-person clip, body clip].
const MELEE: [&CStr; 2] = [c"srp_melee_hit", c"srp_melee_sprint_hit"];
/// A set's resource class (the gun's cook asks for its `user_animations`
/// with it, 0x30AE17); a clip's (0x2CFC24).
const SET_CLASS: u32 = 0x7A;
const CLIP_CLASS: u32 = 0x31;
/// A set's slots: stand, aimed_stand, crouch, aimed_crouch 54 each, sprint
/// 6, jump 60, stand_hit 8; a request each in each of its two blocks.
const SLOTS: usize = 290;
/// The melee clips in the order a set asks for them: the standing hit's
/// first-person and body clip, then the sprint hit's.
const MELEE_CLIPS: usize = 4;

/// What a set config asks for beside its own clips.
#[derive(Clone, Copy)]
enum Asked<'t> {
    Alone,
    /// A 0.26 set's 0.21 sibling, by its path.
    Sibling(&'t CStr),
    /// A 0.21 set's gun-stock hits, by their paths in [`MELEE_CLIPS`] order.
    Melee([&'t CStr; MELEE_CLIPS]),
}

impl<'t> Asked<'t> {
    /// The requests it adds to the set's query, in their order.
    fn requests(self) -> impl Iterator<Item = (&'t CStr, u32)> {
        let (sibling, melee) = match self {
            Asked::Alone => (None, None),
            Asked::Sibling(path) => (Some((path, SET_CLASS)), None),
            Asked::Melee(paths) => (None, Some(paths.map(|path| (path, CLIP_CLASS)))),
        };
        sibling.into_iter().chain(melee.into_iter().flatten())
    }
}

/// The set config's ask, read from its root. A key that is there and not
/// what it names is a config the game must not run with.
///
/// # Safety
/// `root` is the live root of a set config the cook holds.
unsafe fn asked<'t>(root: raw::EngineCfg) -> Asked<'t> {
    // SAFETY: the caller's; the config's nodes live while the cook holds it.
    let Ok(table) = (unsafe { ConfigValue::read(root) }).and_then(ConfigValue::table) else {
        refuse("a set config's root is no table")
    };
    let sibling = table.get(SIBLING).unwrap_or_else(|_| refuse("a set config's keys are unreadable"));
    let melee = MELEE.map(|key| pair(&table, key));
    match (sibling, melee) {
        (None, [None, None]) => Asked::Alone,
        (Some(value), [None, None]) => match value.text() {
            Ok(path) if !path.is_empty() => Asked::Sibling(path),
            _ => refuse("a set config's srp_animation_set_021 is no path"),
        },
        (None, [Some([hit, hit_body]), Some([sprint, sprint_body])]) => Asked::Melee([hit, hit_body, sprint, sprint_body]),
        (None, _) => refuse("a set config names one of its two gun-stock hits"),
        (Some(_), _) => refuse("a set config names a sibling and its own gun-stock hits"),
    }
}

/// A melee key's [first-person clip, body clip], None without the key.
fn pair<'t>(table: &ConfigTable<'t>, key: &CStr) -> Option<[&'t CStr; 2]> {
    let value = table.get(key).unwrap_or_else(|_| refuse("a set config's keys are unreadable"))?;
    let Ok(entries) = value.entries() else { refuse("a set config's gun-stock hit is no list") };
    let mut paths = entries.iter().map(|entry| entry.and_then(ConfigValue::text));
    match (paths.next(), paths.next(), paths.next()) {
        (Some(Ok(first)), Some(Ok(body)), None) if !first.is_empty() && !body.is_empty() => Some([first, body]),
        _ => refuse("a set config's gun-stock hit is no [first-person clip, body clip]"),
    }
}

/// A set the game must not run with: said, then the patches' panic (the
/// crash reporter takes it).
fn refuse(what: &str) -> ! {
    line(&[Piece::Text("animation sets: "), Piece::Text(what)]);
    panic!("animation sets: a set config breaks its rule");
}

/// `animation_sets.room`: the requests a set config adds, before the cook
/// sizes its requests' room.
pub fn room(ctx: &mut Context<'_>) {
    use raw::site::animation_sets_room as site;
    // SAFETY: the site's ESI is the set config's root, which the cook holds
    // (its resource at [ebp-8]); EAX the requests it will push.
    let (root, count) = unsafe { (site::root(ctx), site::count(ctx)) };
    let Some(root) = root else { return };
    // SAFETY: the cook's live config.
    let more = unsafe { asked(root) }.requests().count() as u32;
    if more != 0 {
        ctx.set_reg(Reg::Eax, count + more);
    }
}

/// `animation_sets.ask`: the requests a set config adds, after the set's
/// own, in the room [`room`] made.
pub fn ask(ctx: &mut Context<'_>) {
    use raw::site::animation_sets_ask as site;
    // SAFETY: the site's ESI is the set config's root and EBP the cook's
    // frame, its requests a live buffer_vector over the cook's alloca, read
    // by query_resources after this (0x2CF31F), which copies each path; the
    // paths are the config's, held by the cook through that call.
    unsafe {
        let (Some(root), Some(frame)) = (site::root(ctx), site::frame(ctx)) else { return };
        let asked = asked(root);
        let more = asked.requests().count();
        if more == 0 {
            return;
        }
        let requests = frame.requests();
        let (Some(begin), Some(end), Some(capacity)) = (requests.begin(), requests.end(), requests.capacity()) else {
            refuse("a set cook's requests have no room");
        };
        let (Some(last), Some(room)) = (end.index_from(begin), capacity.index_from(begin)) else {
            refuse("a set cook's requests have no room");
        };
        if last + more > room {
            refuse("a set cook's requests have no room for its config's");
        }
        for (index, (path, class)) in asked.requests().enumerate() {
            let request = begin.at(last + index);
            request.set_path(path.as_ptr().cast_mut().cast());
            *request.class() = class;
        }
        requests.set_end(Some(begin.at(last + more)));
    }
}

/// A set as the table names it: the game's resource, by its handle (never
/// read through out of the hooks that hold it alive).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Set(raw::LocomotionClips);

// SAFETY: a name of a set, compared and handed back to the hooks, which
// read it only while the set is alive.
unsafe impl Send for Set {}

/// A 0.21 set of ours: one reference of it, taken by [`KeptSet::retain`] and
/// given back once when it drops.
pub struct KeptSet(raw::LocomotionClips);

// SAFETY: the set is the game's resource, alive while this holds its
// reference, handed between the game's threads only inside SETS.
unsafe impl Send for KeptSet {}

impl KeptSet {
    /// # Safety
    /// `set` is a live set (a query's result, which holds it).
    unsafe fn retain(set: raw::LocomotionClips) -> Self {
        // SAFETY: the caller's: the count of a live unmanaged resource.
        unsafe { AtomicU32::from_ptr(set.references()).fetch_add(1, Ordering::AcqRel) };
        Self(set)
    }
}

impl Sibling for KeptSet {
    type Set = Set;
    fn set(&self) -> Set {
        Set(self.0)
    }
}

impl Drop for KeptSet {
    fn drop(&mut self) {
        // SAFETY: this owner holds one reference, given back exactly once; at
        // the last the game's own release (0x30AB21..0x30AB2E does the same).
        unsafe {
            let count = self.0.references();
            if AtomicU32::from_ptr(count).fetch_sub(1, Ordering::AcqRel) == 1 {
                raw::engine_release_locomotion_clips(Some(self.0), count);
            }
        }
    }
}

/// A clip of ours: one reference of it, taken by [`KeptClip::retain`] and
/// given back once when it drops.
pub struct KeptClip(raw::ManagedResource);

// SAFETY: as KeptSet's.
unsafe impl Send for KeptClip {}

impl KeptClip {
    /// # Safety
    /// `clip` is a live managed resource (a query's result, which holds it).
    unsafe fn retain(clip: raw::ManagedResource) -> Self {
        // SAFETY: the caller's; a reference taken as the game takes one (lock xadd +DCh).
        unsafe { AtomicU32::from_ptr(clip.references()).fetch_add(1, Ordering::AcqRel) };
        Self(clip)
    }

    /// A reference the caller hands over (a handle's of the game that we
    /// take out of it).
    ///
    /// # Safety
    /// `clip` is a live managed resource and one of its references is the caller's.
    unsafe fn adopt(clip: raw::ManagedResource) -> Self {
        Self(clip)
    }

    pub fn clip(&self) -> raw::ManagedResource {
        self.0
    }

    /// The reference handed back to the caller (into a handle of the game's).
    fn give_back(self) -> raw::ManagedResource {
        let clip = self.0;
        core::mem::forget(self);
        clip
    }
}

impl Drop for KeptClip {
    fn drop(&mut self) {
        let holder = self.0.address();
        // SAFETY: one reference is ours; the game's own release of a managed
        // pointer (0x11450), over a holder of ours it does not clear.
        unsafe { raw::engine_managed_release((&holder as *const u32).cast_mut().cast()) };
    }
}

/// Room for every set with an extra alive at once: the rifles', the
/// pistols', the PKP's and their 0.21 sets, and a few more.
const ROOM: usize = 16;

type Table = Sets<Set, KeptSet, [KeptClip; MELEE_CLIPS], ROOM>;

static SETS: Lock<Table> = Lock::new(Sets::new());

/// `read` of the 0.26 set of `set`'s family ([`Sets::family`]: a 0.21 set's
/// 0.26 set, any other set itself), under the table's lock: a 0.21 set's
/// 0.26 set is in the table from its cook until its destructor's hook, which
/// takes the lock first, so it lives through `read`.
pub fn with_family<R>(thread: &Thread, set: raw::LocomotionClips, read: impl FnOnce(raw::LocomotionClips) -> R) -> R {
    SETS.with(thread, |sets| read(sets.family(Set(set)).0))
}

/// `animation_sets.made`: a set cooked with what its config added to the
/// query (the results past its own) keeps it; one cooked without, nothing.
pub fn made(ctx: &Context<'_>) {
    use raw::site::animation_sets_made as site;
    // SAFETY: the callback's ESI is the set it made, EDI the queries'
    // results (alive through the callback), EBP its frame: the two death
    // lists' lengths it was bound with. The query asked for both lists, the
    // set's slots, then (ask) its config's: their results come after.
    let (set, extra) = unsafe {
        let (Some(set), Some(queries), Some(frame)) = (site::set(ctx), site::queries(ctx), site::frame(ctx)) else {
            return;
        };
        let own = read(frame.death_count()) as usize + read(frame.death_hud_count()) as usize + 2 * SLOTS;
        let count = read(queries.count()) as usize;
        if count == own {
            return;
        }
        let extra = if count == own + 1 {
            let Some(sibling) = queries.results().at(own).clips() else { refuse("a set's sibling did not come") };
            Extra::Sibling(KeptSet::retain(sibling))
        } else if count == own + MELEE_CLIPS {
            let clip = |at: usize| match queries.loaded().at(own + at).managed() {
                Some(clip) => KeptClip::retain(clip),
                None => refuse("a set's gun-stock hit did not come"),
            };
            Extra::Melee([clip(0), clip(1), clip(2), clip(3)])
        } else {
            refuse("a set's query is not its requests")
        };
        (set, extra)
    };
    if let Err((refused, extra)) = SETS.with(ctx.thread(), |sets| sets.cook(Set(set), extra)) {
        drop(extra);
        refuse(match refused {
            Refused::Itself => "a set names itself",
            Refused::SiblingHasSibling => "a 0.21 set names a sibling",
            Refused::SiblingTaken => "a 0.21 set is two sets' sibling",
            Refused::Twice => "a set is cooked twice, or a 0.21 set names a sibling",
            Refused::Full => "more sets with a sibling or gun-stock hits than the room",
        });
    }
}

/// `animation_sets.unmade`: a set destroyed gives back what it kept, after
/// the lock (a sibling's last reference destroys it, and its destructor asks).
pub fn unmade(ctx: &Context<'_>) {
    // SAFETY: the destructor's argument, the set, alive until it returns.
    let Some(set) = (unsafe { raw::site::animation_sets_unmade::frame(ctx).and_then(|frame| frame.set()) }) else {
        return;
    };
    let extra = SETS.with(ctx.thread(), |sets| sets.uncook(Set(set)));
    drop(extra);
}

/// `animation_sets.register`: before a set's pairs are registered, the
/// other set of its pair has its own registered the same way
/// (register_animations 0x3388AB..0x338919: slot by slot its first-person
/// and body clips, then its death lists entry by entry), and the pair's 0.21
/// set its two gun-stock hits. All of it lands in the kit's batch, which the
/// late join's append sorts and numbers.
pub fn register(ctx: &Context<'_>) {
    use raw::site::animation_sets_register as site;
    // SAFETY: the walk's entry: EDI the set, [esp+4] the registry, both alive
    // through the world's load or the late join's install.
    let (Some(set), Some(registry)) = (unsafe { (site::set(ctx), site::frame(ctx).and_then(|frame| frame.registry())) })
    else {
        return;
    };
    let thread = ctx.thread();
    let Some(other) = SETS.with(thread, |sets| sets.other(Set(set))) else { return };
    let (other, v021) = match other {
        Other::V021(Set(sibling)) => (sibling, sibling),
        Other::V026(Set(own)) => (own, set),
    };
    // SAFETY: both sets of a pair live while the pair does (the 0.26 set is
    // the one walked or holds its sibling, which is the other); a set's
    // blocks hold SLOTS handles each and its death lists their counts.
    unsafe {
        let (first, body) = (other.first_view(), other.body());
        for slot in 0..SLOTS {
            raw::engine_register_animation(Some(registry), Some(first.at(slot)), Some(body.at(slot)));
        }
        if let (Some(death), Some(death_hud)) = (other.death(), other.death_hud()) {
            for entry in 0..read(other.death_count()) as usize {
                raw::engine_register_animation(Some(registry), Some(death.at(entry)), Some(death_hud.at(entry)));
            }
        }
    }
    register_melee(thread, registry, v021);
}

/// The 0.21 set's gun-stock hits registered as the melee state registers
/// its own (0x24B920: its first-person clip with its body clip).
fn register_melee(thread: &Thread, registry: raw::AnimationsRegistry, v021: raw::LocomotionClips) {
    let clips = SETS.with(thread, |sets| sets.melee(Set(v021)).map(|clips| clips.each_ref().map(KeptClip::clip)));
    let Some(clips) = clips else { return };
    for [first, body] in [[clips[0], clips[1]], [clips[2], clips[3]]] {
        let mut handles = [raw::LocomotionClipStorage::zeroed(), raw::LocomotionClipStorage::zeroed()];
        let [first_handle, body_handle] = handles.each_mut().map(|room| room.handle());
        // SAFETY: two handles of ours, alive through the call; the clips are
        // the set's, which the table holds while the set lives; the registry
        // takes its own references of what it keeps (0x2EF130).
        unsafe {
            first_handle.set_clip(Some(first));
            body_handle.set_clip(Some(body));
            raw::engine_register_animation(Some(registry), Some(first_handle), Some(body_handle));
        }
    }
}

/// The holder of a gun, as his current kit carries it (the static info's
/// modifier 37, the same in each of his kits). A kit whose modifier is no
/// packing of srp's is a game srp did not make.
fn holder_of(player: raw::Player) -> Holder {
    let Some(modifiers) = super::medical::kit_modifiers(player) else { return Holder::Lobby };
    // SAFETY: the live player's current kit's modifiers container, its float of modifier 37.
    match KitSrp::parse(unsafe { *modifiers.set_srp_modifiers() }) {
        Ok(srp) => Holder::Match(srp.animations),
        Err(_) => refuse("a holder's kit carries no animation set"),
    }
}

/// `animation_sets.holder`: a gun about to be its holder's takes the set of
/// its pair the holder plays (the game's own installer, only when it is not
/// the one in), then its melee state the installed set's gun-stock hits.
pub fn holder(ctx: &Context<'_>) {
    use raw::site::animation_sets_holder as site;
    // SAFETY: weapon_core::set_user's entry: ECX the gun, [esp+4] its holder,
    // both alive through the call on the game's thread.
    let (Some(weapon), Some(player)) = (unsafe { (site::weapon(ctx), site::frame(ctx).and_then(|frame| frame.player())) })
    else {
        return;
    };
    // SAFETY: the gun's controller (+278h, made with it) and its set (+48h).
    let Some(core) = (unsafe { weapon.user_animations() }) else { return };
    let Some(installed) = (unsafe { core.clips() }) else { return };
    let thread = ctx.thread();
    let other = SETS.with(thread, |sets| sets.other(Set(installed)));
    let set = match chosen(Set(installed), other, holder_of(player)) {
        Some(Set(wanted)) => {
            let mut holder = Some(wanted);
            // SAFETY: the game's installer (0x2DF050: EAX the controller, EDI a holder
            // of the set it takes a reference of); the set lives while its pair does.
            unsafe { raw::engine_set_user_animations(Some(core), &mut holder) };
            wanted
        }
        None => installed,
    };
    let hits = SETS.with(thread, |sets| sets.melee(Set(set)).map(|clips| clips.each_ref().map(KeptClip::clip)));
    melee(thread, weapon, hits);
}

/// A melee state, by its handle (compared, read in the hooks that hold the
/// gun alive).
#[derive(Clone, Copy, PartialEq, Eq)]
struct State(raw::WeaponState);

// SAFETY: a name of a state, read only in the hooks that hold its gun.
unsafe impl Send for State {}

/// A melee state holding a 0.21 set's hits, and the gun's own, ours until
/// they go back.
struct Swap {
    state: State,
    own: [Option<KeptClip>; HITS],
}

/// A melee state's hit handles: the standing hit's first-person and body
/// clips, the sprint hit's.
const HITS: usize = 4;

/// Room for every gun a 0.21 player holds or held in a match's life.
static SWAPPED: Lock<[Option<Swap>; 256]> = Lock::new([const { None }; 256]);

/// The gun's melee state (a gun without one has none to give).
///
/// # Safety
/// `weapon` is a live gun.
unsafe fn melee_state(weapon: raw::Weapon) -> Option<raw::WeaponState> {
    // SAFETY: the caller's; the states' vector and each state live with the gun.
    unsafe {
        let (first, end) = (weapon.states()?, weapon.states_end()?);
        let count = end.index_from(first)?;
        (0..count).filter_map(|at| first.at(at).state()).find(|state| {
            let vtable = read(state.vtable());
            vtable == raw::image::MELEE_STATE_VTABLE || vtable == raw::image::CORE_MELEE_STATE_VTABLE
        })
    }
}

/// The melee state of `weapon` holds `hits` (a 0.21 set's, one reference
/// each the state's), or its gun's own for None. References move, never are
/// lost: the gun's own are ours while the state holds a 0.21 set's, and a
/// 0.21 set's the state's.
fn melee(thread: &super::Thread, weapon: raw::Weapon, hits: Option<[raw::ManagedResource; HITS]>) {
    // SAFETY: the gun is alive through the hook.
    let Some(state) = (unsafe { melee_state(weapon) }) else { return };
    // SAFETY: a melee state's four hit handles.
    let slots = unsafe { state.hits() };
    // SAFETY: each a handle of the state, alive with it.
    let held = |at: usize| unsafe { slots.at(at).clip() };
    let now = [held(0), held(1), held(2), held(3)];
    let given_back = match hits {
        Some(hits) if now == hits.map(Some) => None,
        Some(hits) => {
            let swapped = SWAPPED.with(thread, |swaps| swaps.iter().flatten().any(|swap| swap.state == State(state)));
            if !swapped {
                // SAFETY: the state's references of its own hits move to us.
                let own = now.map(|clip| clip.map(|clip| unsafe { KeptClip::adopt(clip) }));
                let room = SWAPPED.with(thread, |swaps| {
                    let slot = swaps.iter_mut().find(|slot| slot.is_none())?;
                    *slot = Some(Swap { state: State(state), own });
                    Some(())
                });
                if room.is_none() {
                    refuse("more guns with a 0.21 set's hits than the room");
                }
            }
            for (at, clip) in hits.into_iter().enumerate() {
                // SAFETY: a clip the 0.21 set holds (alive with it); the state takes its own reference.
                let kept = unsafe { KeptClip::retain(clip) };
                // SAFETY: one of the state's four handles, the reference just taken moved into it.
                unsafe { slots.at(at).set_clip(Some(kept.give_back())) };
            }
            // another 0.21 set's hits the state held before: the state's references of them go
            // SAFETY: each was the state's, one reference of it the state's.
            swapped.then(|| now.map(|clip| clip.map(|clip| unsafe { KeptClip::adopt(clip) })))
        }
        None => {
            let Some(swap) = SWAPPED.with(thread, |swaps| {
                swaps.iter_mut().find(|slot| slot.as_ref().is_some_and(|swap| swap.state == State(state)))?.take()
            }) else {
                return;
            };
            for (at, own) in swap.own.into_iter().enumerate() {
                // SAFETY: the state's own references back into its handles.
                unsafe { slots.at(at).set_clip(own.map(KeptClip::give_back)) };
            }
            // SAFETY: the 0.21 set's hits it held: the state's references go.
            Some(now.map(|clip| clip.map(|clip| unsafe { KeptClip::adopt(clip) })))
        }
    };
    drop(given_back);
}

/// `animation_sets.melee_gone`: a melee state destroyed while it holds a
/// 0.21 set's hits gives its gun's own back to the game (its destructor
/// releases what it holds).
pub fn melee_gone(ctx: &Context<'_>) {
    // SAFETY: the destructor's argument, the state, alive until it returns.
    let Some(state) = (unsafe { raw::site::animation_sets_melee_gone::frame(ctx).and_then(|frame| frame.state()) }) else {
        return;
    };
    let swap = SWAPPED.with(ctx.thread(), |swaps| {
        swaps.iter_mut().find(|slot| slot.as_ref().is_some_and(|swap| swap.state == State(state)))?.take()
    });
    drop(swap);
}
