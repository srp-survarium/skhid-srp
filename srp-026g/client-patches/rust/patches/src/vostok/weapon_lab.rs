//! The weapon lab's engine side (docs/notes/weapon-lab.md, "Where a weapon keeps each value"):
//! what a gun holds of its config, read once as a [`Built`] and written back whole; the match's
//! registry of guns; the items dictionary's weapons and their config values; the place tick that
//! plays the lab's switch. Every field is fields_026g.tsv's.

use core::ffi::CStr;

use technical_skills::dead_mans_switch::Tick;

use super::config::{ConfigTable, ConfigValue};
use super::context::Context;
use super::hook::Thread;
use super::second_sight::WeaponId;
use super::world::{floats, read, write_floats};
use crate::raw;

/// What a gun holds of its config, in the exe's own units (the note's table).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Built {
    /// +51Ch: damage, pierce, stopping, stamina damage, near, far, far damage.
    pub damage: [f32; 7],
    /// +544h: the stock's k_damage.
    pub melee: f32,
    /// +3D8h: base, one shot, reload, aim speed, growth, max, hip, aim.
    pub dispersion: [f32; 8],
    /// +430h: left min/max, right min/max (/ 21.48), top min/max (/ 63.735), shake min/max, shake
    /// time, power, P, I, D.
    pub recoil: [f32; 13],
    /// +464h: 60 / rpm.
    pub shot_interval: f32,
    pub aim_time: f32,
    /// +5B4h: 1 / zoom.
    pub fov_factor: f32,
    /// +27Ch: horizontal, vertical, period.
    pub sway: [f32; 3],
    /// The inventory item's +218h.
    pub weight: f32,
    /// The node value +61Ch (the item's modifier 4 is the same number).
    pub movement: f32,
    pub magazine: u8,
    pub states: States,
}

/// The clip scales of a gun's states (none for a state it does not have).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct States {
    pub show: Option<f32>,
    pub hide: Option<f32>,
    pub fire: Option<f32>,
    pub chamber: Option<f32>,
    pub reload: Reload,
    pub idle: Idle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reload {
    None,
    /// One clip for the magazine (+138h).
    Magazine(f32),
    /// A tube's three substates (+14Ch each): the start, one round, the finish.
    Tube { start: f32, round: f32, finish: f32 },
}

/// The idle state's kind: a double barrel's has one clip for each count of rounds loaded, 0..=2
/// (0x30F274 indexes them by the count with no bound), so its magazine holds 2 at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Idle {
    Single,
    Double,
}

/// The most rounds a double barrel's magazine may hold.
pub const DOUBLE_MAGAZINE: u8 = 2;

/// A weapon's items dictionary id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DictId(pub u16);

/// A live gun of the match, borrowed for a hook.
pub struct Gun<'t> {
    weapon: raw::Weapon,
    _thread: &'t Thread,
}

/// The state classes whose clip scale is at +138h, by vtable (a class and its sound handler's).
fn state_kind(methods: u32) -> Option<StateKind> {
    use raw::image::*;
    Some(match methods {
        SHOW_STATE | SHOW_STATE_SOUND => StateKind::Show,
        HIDE_STATE | HIDE_STATE_SOUND => StateKind::Hide,
        FIRE_STATE | FIRE_STATE_SOUND | DOUBLE_FIRE_STATE | DOUBLE_FIRE_STATE_SOUND | PISTOL_FIRE_STATE
        | PISTOL_FIRE_STATE_SOUND => StateKind::Fire,
        CHAMBER_STATE | CHAMBER_STATE_SOUND => StateKind::Chamber,
        RELOAD_STATE | RELOAD_STATE_SOUND | DOUBLE_RELOAD_STATE | DOUBLE_RELOAD_STATE_SOUND | PISTOL_RELOAD_STATE
        | PISTOL_RELOAD_STATE_SOUND => StateKind::Reload,
        SHOTGUN_RELOAD_STATE => StateKind::Tube,
        DOUBLE_IDLE_STATE => StateKind::DoubleIdle,
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StateKind {
    Show,
    Hide,
    Fire,
    Chamber,
    Reload,
    Tube,
    DoubleIdle,
}

/// A gun has a state of each kind once; more than this many are no gun of the game's.
const MOST_STATES: usize = 16;
/// A bound on the list's walk: a gun has about ten states.
const MOST_LINKS: usize = 64;

/// The substates of a tube reload, each of its own class.
///
/// # Safety
/// `tube` is a live tube reload state.
unsafe fn tube(tube: raw::ShotgunReloadState) -> Option<[raw::WeaponState; 3]> {
    // SAFETY: the caller's live state; its three substates (owned by it, kept by its pointers).
    unsafe {
        let start = tube.start()?;
        let round = tube.one_round()?;
        let finish = tube.finish()?;
        let is = |state: raw::WeaponState, classes: &[u32]| classes.contains(&read(state.methods()));
        use raw::image::*;
        (is(start, &[SHOTGUN_START_SUBSTATE_SOUND])
            && is(round, &[SHOTGUN_ROUND_SUBSTATE, SHOTGUN_ROUND_SUBSTATE_SOUND])
            && is(finish, &[SHOTGUN_FINISH_SUBSTATE, SHOTGUN_FINISH_SUBSTATE_SOUND]))
        .then_some([start, round, finish])
    }
}

impl<'t> Gun<'t> {
    pub fn id(&self) -> WeaponId {
        WeaponId(self.weapon.address())
    }

    /// Its weapon's dictionary id.
    pub fn dict_id(&self) -> Option<DictId> {
        // SAFETY: a live gun's inventory item and its dictionary entry, kept for the match.
        unsafe { Some(DictId(read(self.weapon.item().entry()?.dict_id()))) }
    }

    /// Its weapon's dictionary entry: the game data it was built from, before its modifications.
    pub fn weapon(&self) -> Option<Weapon<'t>> {
        // SAFETY: as dict_id.
        Weapon::of(unsafe { self.weapon.item().entry()? })
    }

    /// The states of its list that hold a pace, each with its kind; none for a list longer than
    /// a gun's.
    fn states(&self) -> Option<[Option<(StateKind, raw::WeaponState)>; MOST_STATES]> {
        let mut list = [None; MOST_STATES];
        let mut n = 0;
        // SAFETY: the gun's state list, linked by set_states at its cook and kept with it.
        let mut state = unsafe { self.weapon.states_head() };
        for _ in 0..MOST_LINKS {
            let Some(at) = state else { return Some(list) };
            // SAFETY: a state of the live list.
            if let Some(kind) = state_kind(unsafe { read(at.methods()) }) {
                *list.get_mut(n)? = Some((kind, at));
                n += 1;
            }
            // SAFETY: as above.
            state = unsafe { at.next() };
        }
        None
    }

    /// What it holds now; none for a gun whose states are not a gun's (no list, a tube reload
    /// without its three substates).
    pub fn read(&self) -> Option<Built> {
        let w = self.weapon;
        let mut states = States { show: None, hide: None, fire: None, chamber: None, reload: Reload::None,
                                  idle: Idle::Single };
        for (kind, state) in self.states()?.into_iter().flatten() {
            // SAFETY: a live state of the gun, of the class its kind says, its scale its own.
            unsafe {
                match kind {
                    StateKind::Show => states.show = Some(read(state.show_scale())),
                    StateKind::Hide => states.hide = Some(read(state.show_scale())),
                    StateKind::Fire => states.fire = Some(read(state.clip_scale())),
                    StateKind::Chamber => states.chamber = Some(read(state.clip_scale())),
                    StateKind::Reload => states.reload = Reload::Magazine(read(state.clip_scale())),
                    StateKind::Tube => {
                        let [start, round, finish] = tube(state.shotgun())?;
                        states.reload = Reload::Tube {
                            start: read(start.substate_scale()),
                            round: read(round.substate_scale()),
                            finish: read(finish.substate_scale()),
                        };
                    }
                    StateKind::DoubleIdle => states.idle = Idle::Double,
                }
            }
        }
        // SAFETY: the live gun's own fields (the note's table), its item embedded in it.
        unsafe {
            Some(Built {
                damage: floats(w.damage_parameters()),
                melee: read(w.melee_damage()),
                dispersion: floats(w.dispersion()),
                recoil: floats(w.recoil_parameters()),
                shot_interval: read(w.shot_interval()),
                aim_time: read(w.aim_time()),
                fov_factor: read(w.own_fov_factor()),
                sway: floats(w.sway()),
                weight: read(w.item().weight()),
                movement: read(w.movement()),
                magazine: read(w.capacity()),
                states,
            })
        }
    }

    /// Clear the incompatible state at a live V1/V2 switch. Keep the RNG sequence.
    pub fn reset_recoil(&self) {
        // SAFETY: this live gun owns the embedded calculator. The lab switch runs
        // between simulation steps on its thread, as for the other gun writes.
        unsafe {
            let calc = self.weapon.calculator();
            calc.last_shot().write(u32::MAX);
            write_floats(calc.recoil(), [0.0; 3]);
            write_floats(calc.speed(), [0.0; 3]);
            write_floats(calc.error(), [0.0; 3]);
            write_floats(calc.integral(), [0.0; 3]);
        }
    }

    /// Writes `built` into the gun, the copy the game keeps of a value with it: the item's
    /// modifier 4. Its inventory weighs itself again, and its user's movement list is
    /// sorted again at its next read (a node's value changed in place). A state the gun does not
    /// have is not written.
    pub fn write(&self, built: &Built) {
        let w = self.weapon;
        // SAFETY: the live gun's own fields, as `read`; written on the match's thread between its
        // steps (a hook of the simulation), where nothing else holds them.
        unsafe {
            write_floats(w.damage_parameters(), built.damage);
            *w.melee_damage() = built.melee;
            write_floats(w.dispersion(), built.dispersion);
            write_floats(w.recoil_parameters(), built.recoil);
            *w.shot_interval() = built.shot_interval;
            *w.aim_time() = built.aim_time;
            *w.own_fov_factor() = built.fov_factor;
            write_floats(w.sway(), built.sway);
            *w.item().weight() = built.weight;
            *w.item().movement_modifier() = built.movement;
            *w.movement() = built.movement;
            *w.capacity() = built.magazine;
            if let Some(inventory) = w.item().inventory() {
                *inventory.weight_dirty() = 1;
            }
            if let Some(user) = w.user()
                && let Some(modifiers) = super::medical::kit_modifiers(user)
            {
                *modifiers.movement_list().sorted() = 0;
            }
        }
        let Some(list) = self.states() else { return };
        let s = built.states;
        for (kind, state) in list.into_iter().flatten() {
            // SAFETY: as `read`; a scale the gun's own state picks its clip's pace by.
            unsafe {
                match (kind, s.reload) {
                    (StateKind::Show, _) => write_some(state.show_scale(), s.show),
                    (StateKind::Hide, _) => write_some(state.show_scale(), s.hide),
                    (StateKind::Fire, _) => write_some(state.clip_scale(), s.fire),
                    (StateKind::Chamber, _) => write_some(state.clip_scale(), s.chamber),
                    (StateKind::Reload, Reload::Magazine(scale)) => *state.clip_scale() = scale,
                    (StateKind::Tube, Reload::Tube { start, round, finish }) => {
                        if let Some([a, b, c]) = tube(state.shotgun()) {
                            *a.substate_scale() = start;
                            *b.substate_scale() = round;
                            *c.substate_scale() = finish;
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// A magazine holding more than the gun's magazine now holds that many.
    pub fn fit_loaded(&self) {
        // SAFETY: the live gun's two bytes.
        unsafe {
            let capacity = read(self.weapon.capacity());
            if read(self.weapon.loaded()) > capacity {
                *self.weapon.loaded() = capacity;
                if let Some(inventory) = self.weapon.item().inventory() {
                    *inventory.weight_dirty() = 1;
                }
            }
        }
    }
}

/// The most rounds a weapon's states can show loaded: a double barrel's idle has clips for 0..=2,
/// another gun's none by the count. Read at a world's load (`deserialize.magazine`).
pub(super) fn most_loaded(weapon: raw::Weapon, thread: &Thread) -> u8 {
    let gun = Gun { weapon, _thread: thread };
    let double = gun.states().is_none_or(|list| list.iter().flatten().any(|(kind, _)| *kind == StateKind::DoubleIdle));
    if double { DOUBLE_MAGAZINE } else { u8::MAX }
}

/// The match's world core, at a hook of its simulation.
#[derive(Clone, Copy)]
pub struct Core<'t> {
    core: raw::CoreWorld,
    thread: &'t Thread,
}

/// The registry's entries at most (a byte id, 0FFh none).
const REGISTRY: usize = 255;

impl<'t> Core<'t> {
    /// The guns of its registry, by registry id: every gun bound to the match (a place's kits', a
    /// late joiner's, a picked copy's).
    pub fn for_each_gun(&self, mut visit: impl FnMut(u8, Gun<'t>)) {
        // SAFETY: the core's registry vector and its live active objects; an object is read as a
        // gun only after its vtable says it is the client weapon.
        unsafe {
            let (Some(first), Some(end)) = (self.core.objects(), self.core.objects_end()) else { return };
            let count = end.address().wrapping_sub(first.address()) as usize / 4;
            for id in 0..count.min(REGISTRY) {
                let Some(item) = first.at(id).item() else { continue };
                if read(item.vtable()) != raw::image::WEAPON_VTABLE {
                    continue;
                }
                visit(id as u8, Gun { weapon: item.weapon(), _thread: self.thread });
            }
        }
    }

    /// The core's completed time, ms.
    pub fn time(&self) -> u32 {
        // SAFETY: the live core's word.
        unsafe { read(self.core.time()) }
    }

    pub fn thread(&self) -> &'t Thread {
        self.thread
    }
}

/// A gun just bound to the match (`weapon.bound`, bind_to_game_core's end): it and its core.
pub fn bound<'t>(ctx: &'t Context<'_>) -> Option<(Core<'t>, Gun<'t>)> {
    use raw::site::weapon_bound as site;
    // SAFETY: the site's registers: the weapon's inventory item (bind_to_game_core's ECX, a
    // weapon's), its world core.
    unsafe {
        let item = site::item(ctx)?;
        let core = site::core(ctx)?;
        Some((Core { core, thread: ctx.thread() }, Gun { weapon: item.gun(), _thread: ctx.thread() }))
    }
}

/// The core of a world loaded (`keeper.world_loaded`, game_world_core::deserialize's end).
pub fn loaded<'t>(ctx: &'t Context<'_>) -> Option<Core<'t>> {
    // SAFETY: the site's EBP, the core the world was loaded into.
    let core = unsafe { raw::site::keeper_world_loaded::world(ctx) }?;
    Some(Core { core, thread: ctx.thread() })
}

/// A place's tick (`technical.place_tick`, every game, every replay of a tick): its core, and
/// whether its kit-choice list holds a profile input of `value` that this tick takes.
pub struct PlaceTick<'t> {
    pub core: Core<'t>,
    pub place: u8,
    pub now: u32,
    pub input: bool,
}

/// A bound on a place's kit-choice list walk (as patch 180's).
const MOST_NODES: usize = 256;

impl<'t> PlaceTick<'t> {
    pub fn at(ctx: &'t Context<'_>, value: u8) -> Option<PlaceTick<'t>> {
        use raw::site::technical_place_tick as site;
        // SAFETY: the tick's live place, its core and the core's lists.
        unsafe {
            let (slot, frame) = (site::place(ctx)?, site::frame(ctx)?);
            let now = read(frame.time());
            let core = slot.core()?;
            let place = read(slot.place());
            let list = core.kit_choices()?.at(usize::from(place));
            let tick = Tick { now, length: read(core.tick_ms()) };
            let mut node = list.newest();
            let mut input = false;
            for _ in 0..MOST_NODES {
                let Some(at) = node else { break };
                if read(at.value()) == value && tick.takes(read(at.time())) {
                    input = true;
                    break;
                }
                node = at.older();
            }
            Some(PlaceTick { core: Core { core, thread: ctx.thread() }, place, now, input })
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section { Weapon, Armour }

fn armour_entry(entry: raw::ItemEntry) -> bool {
    // SAFETY: cfg_path is the loaded dictionary's NUL-terminated config path.
    let Some(path) = (unsafe { super::ui::c_string(entry.cfg_path(), 260) }) else { return false };
    path.to_bytes().split(|c| matches!(c, b'/' | b'\\')).any(|part| part == b"armour")
}

/// A lab item of the items dictionary.
#[derive(Clone, Copy)]
pub struct Weapon<'t> {
    entry: raw::ItemEntry,
    root: ConfigTable<'t>,
    kind: Section,
}

/// The items dictionary of a game.
pub struct Dictionary<'t> {
    first: raw::ItemEntry,
    count: usize,
    _thread: &'t Thread,
}

/// A bound on the entries walked: an id is a u16 (the dictionary holds a few hundred).
const MOST_ENTRIES: usize = u16::MAX as usize;

impl<'t> Dictionary<'t> {
    /// # Safety
    /// `dictionary` is the game's, alive and loaded, on the game's thread.
    unsafe fn of(dictionary: raw::ItemsDictionary, thread: &'t Thread) -> Option<Dictionary<'t>> {
        // SAFETY: the caller's; the entries' array and its count, as item_by_id reads them.
        unsafe {
            let first = dictionary.entries()?;
            let count = (read(dictionary.entry_count()) as usize).min(MOST_ENTRIES);
            Some(Dictionary { first, count, _thread: thread })
        }
    }

    /// The game's dictionary, at `game.tick` (every frame).
    pub fn at_game_tick(ctx: &'t Context<'_>) -> Option<Dictionary<'t>> {
        // SAFETY: the site's live game and its dictionary, loaded before any match and kept.
        unsafe { Self::of(raw::site::game_tick::game(ctx)?.dictionary()?, ctx.thread()) }
    }

    /// Full path for armour, or a legacy bare name only when unambiguous.
    pub fn named(&self, name: &[u8]) -> Option<Weapon<'t>> {
        let mut found = None;
        for n in 0..self.count {
            // SAFETY: n is below the dictionary's loaded entry count.
            let entry = unsafe { self.first.at(n) };
            let Some(key) = name_of(entry) else { continue };
            if key == name {
                return Weapon::of(entry);
            }
            if !name.contains(&b'/') && key.rsplit(|&c| c == b'/').next() == Some(name) {
                if found.is_some() { return None }
                found = Weapon::of(entry);
            }
        }
        found
    }

    /// The gun of `id`.
    pub fn weapon(&self, id: DictId) -> Option<Weapon<'t>> {
        (0..self.count).find_map(|n| {
            // SAFETY: n is below the dictionary's loaded entry count.
            let entry = unsafe { self.first.at(n) };
            // SAFETY: the live entry's id.
            (unsafe { read(entry.dict_id()) } == id.0).then(|| Weapon::of(entry)).flatten()
        })
    }
}

/// Writes `value` when there is one.
///
/// # Safety
/// `at` is a live field of the hook's to write.
unsafe fn write_some(at: *mut f32, value: Option<f32>) {
    if let Some(value) = value {
        // SAFETY: the caller's.
        unsafe { *at = value };
    }
}

/// Same section key as the build's template, borrowed from the live path.
fn name_of<'t>(entry: raw::ItemEntry) -> Option<&'t [u8]> {
    // SAFETY: the entry's path, a C string kept with the dictionary.
    let path = unsafe { super::ui::c_string(entry.cfg_path(), 260)? }.to_bytes();
    weapon_lab::text::section(path)
}

/// The most bytes of a config key path's part.
const KEY: usize = 64;

/// `part` as a C string in `buffer`.
fn c_key<'b>(part: &str, buffer: &'b mut [u8; KEY]) -> Option<&'b CStr> {
    let bytes = part.as_bytes();
    buffer.get_mut(..bytes.len())?.copy_from_slice(bytes);
    *buffer.get_mut(bytes.len())? = 0;
    CStr::from_bytes_with_nul(buffer.get(..=bytes.len())?).ok()
}

impl<'t> Weapon<'t> {
    /// The entry as a gun: its config is `wpn_*` and has a fire rate.
    fn of(entry: raw::ItemEntry) -> Option<Weapon<'t>> {
        let kind = if name_of(entry)?.starts_with(b"wpn_") {
            Section::Weapon
        } else if armour_entry(entry) {
            Section::Armour
        } else { return None };
        // SAFETY: a live entry of the dictionary, its config holder and root loaded with it and kept.
        let weapon = unsafe {
            let root = entry.config()?.root()?;
            let ConfigValue::Table(root) = ConfigValue::read(root).ok()? else { return None };
            Weapon { entry, root, kind }
        };
        (kind == Section::Armour || weapon.number("parameters", "rounds_per_minute").is_some()).then_some(weapon)
    }

    pub fn armour(&self) -> bool { self.kind == Section::Armour }

    pub fn protection(&self, part: &str, kind: &CStr) -> Option<f32> {
        let mut buffer = [0; KEY];
        self.table("hit_params")?.required(c_key(part, &mut buffer)?).ok()?.table().ok()?
            .required(c"hit_types").ok()?.table().ok()?.required(kind).ok()?.table().ok()?
            .required(c"armor").ok()?.number().ok()
    }

    pub fn dict_id(&self) -> DictId {
        // SAFETY: the live entry's id.
        DictId(unsafe { read(self.entry.dict_id()) })
    }

    /// The lab's section name.
    pub fn name(&self) -> Option<&'t [u8]> {
        name_of(self.entry)
    }

    /// The table at `section` (parts by '/').
    fn table(&self, section: &str) -> Option<ConfigTable<'t>> {
        let mut table = self.root;
        for part in section.split('/') {
            let mut buffer = [0; KEY];
            table = table.get(c_key(part, &mut buffer)?).ok()??.table().ok()?;
        }
        Some(table)
    }

    /// The number at `section`/`key`, none when it has none.
    pub fn number(&self, section: &str, key: &str) -> Option<f32> {
        let mut buffer = [0; KEY];
        self.table(section)?.get(c_key(key, &mut buffer)?).ok()??.number().ok()
    }

    /// Whether `section` has `key` at all.
    pub fn has(&self, section: &str, key: &str) -> bool {
        let mut buffer = [0; KEY];
        let Some(key) = c_key(key, &mut buffer) else { return false };
        self.table(section).is_some_and(|table| table.get(key).ok().flatten().is_some())
    }
}

mod equipment;
pub mod motion;
pub use equipment::{armour_linked, reset_equipment};
