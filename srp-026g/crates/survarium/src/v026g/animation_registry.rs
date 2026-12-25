//! The clip pairs a match's animations registry numbers (`animations_registry`,
//! the game's one object at 0x2247D00; `docs/notes/animation-ids.md`), read from
//! the game data: the table a world's clip ids index.
//!
//! A player's tree in a world names each clip by its id, the rank of its pair
//! among the pairs the match's registry numbered (`saved_mixing_tree.md`). Every
//! game of a match registers the same pairs at the same points, in the same
//! order, so an id is the same clip everywhere, an index into the registry's
//! ids (the resolvers `game_world::animation_resolver` 0x1F18B0,
//! `base_player::animation_resolver` 0x2D7C50): their count bounds it.
//!
//! `register_animation` (0x2EF130) keys a pair by its two clips (a clip is the
//! same resource for every config that names it); a pair met again is the same
//! entry. What registers, at a match's load (`pvp_match_core_cook::
//! on_subresources_loaded` 0x2CBC60):
//!
//! - each match rule (its vtable +28h, 0x2CBE19): the battery rules (gather,
//!   vi_spawn, and the patches' Catch the Battery and Arms Race, which are
//!   gather rules) each battery (0x313FD0, `victory_item_core::
//!   register_animations` 0x3018E0: its `user_animations` set, then its
//!   states); a mission the carried thing, a battery of the gather cook's
//!   (exe patch `mission_thing`), and its own sets (exe patch 607, right
//!   after its rules); the other rules nothing (0x75AF0);
//! - then each place in roster order, each kit it has a player for: the guns of
//!   its slots 7 and 10 (`base_player::register_animations` 0x2D8100 ->
//!   `weapon_core::register_animations` 0x2DF720): the gun's `user_animations`
//!   set (0x3388A0), its states (+1Ch each, 0x2DF739), its recoil clips
//!   (0x330090). A late joiner's kits are registered when a game installs him
//!   (`late_join_install_026g.c`), after the places before him.
//!
//! Every registrator pairs a first view's clip with a third view's: a set's
//! slot with the same slot of its body block, a state's first half of hands
//! clips each with the one half after it, each of a state's own clips with
//! itself (the registrators `animations_registrator<...>::register_animations`,
//! 0x24B700..0x24B920, 0x30D5F0, 0x30F2A0, 0x30FBE0; [`StateClass`]), the first
//! twelve recoil clips each with the one twelve after it. A set is the same
//! pairs in every gun that names it ([`Sets`]).
//!
//! Exe patch 279 (Arms Race) registers each ladder gun past the kits' own as a
//! game cooks it, in ladder order (`arms_race_animations_026g.c`); exe patch
//! 219 registers a pair whose first clip is the 0.21 movement pack's as its
//! body clip twice (`animations.registry_entry`, `vostok/animation_id.rs`).
//!
//! Read against the uploads of 43 live matches of revisions 92 to 94 (19,398
//! worlds of every mode, their trees' 1.8 million intervals): every id is below
//! its match's count, the highest is the count less one in 8 of them, and each
//! id's pair is an item's clip exactly where its node animates the item.

use std::collections::BTreeMap;

use binary_config_parser::tree::ConfigValue;

use srp_validate::world::Clips;

use super::dictionary::Dictionary;
use super::game_data::{GameData, GameDataError, GameFiles, config};
use super::maps::{MapMode, RuleMode};
use super::match_msgs::static_info::{KIT_USABLE, MatchProfile};

/// The config every battery is (`bot_skills::VICTORY_ITEM`).
const VICTORY_ITEM: &str = super::bot_skills::VICTORY_ITEM;

/// The `user_animations` sets of a mission's own, in the order its games ask for them: how its calm men walk, their
/// motions, and a fallen player's clips, for a long gun and each family of pistols (exe patch 607, `calm_walk.md`).
fn mission_sets() -> impl Iterator<Item = &'static str> {
    calm_hold::CLIP_LISTS.as_flattened().iter().map(|path| path.to_str().expect("a set's path is text"))
}

/// The kit slots whose guns a kit player registers (inventory +128h, +134h,
/// 0x2D8106, 0x2D816E).
const GUN_SLOTS: [usize; 2] = [7, 10];

/// The pairs a registry holds at most: its entries come from a pool of 0x800 (0x1F9A60 gives it 0xE000
/// bytes of 0x1C an entry), and the insert reads the empty pool's 0 unchecked (0x2EF764,
/// `animation-ids.md`). The shooting range's desk refuses a build past it.
pub const POOL: usize = 0x800;

/// The first-view clips of the 0.21 movement pack (exe patch 219's `drawn_only`):
/// a pair whose first clip is one is registered as its second clip twice.
const DRAWN_ONLY: &str = "animations/single/weapons/srp_handling_021/";

/// A pair the registry keys: its two clips, by the names the configs give them.
/// Ordered as the registry numbers a batch (`less` 0x2EF060: the first clips'
/// names, then the second clips'), byte by byte.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pair {
    pub first: Box<str>,
    pub second: Box<str>,
}

impl Pair {
    /// The entry `register_animation` keeps for the clips `first` and `second`.
    fn registered(first: &str, second: &str) -> Self {
        let first = match first.strip_prefix("resources/").unwrap_or(first).starts_with(DRAWN_ONLY) {
            true => second,
            false => first,
        };
        Self { first: first.into(), second: second.into() }
    }
}

/// The registrator of a weapon state class (`states.<name>.state_type`): how
/// many hands clips (`user_animations`) and own clips (`animations`) it
/// registers, and the sub-states that register in its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StateClass {
    /// Its first `hands` hands clips, the first half each with the one half
    /// after it, then its first `own` own clips, each with itself.
    Clips { hands: usize, own: usize },
    /// Its three sub-states', each `hands` and `own` of them (`sub_states`).
    SubStates { names: [&'static str; 3], hands: usize, own: usize },
}

impl StateClass {
    fn of_type(state_type: i32) -> Option<Self> {
        Some(match state_type {
            // show, hide (0x24B700); a magazine reload (0x24B760)
            300 | 301 | 303 => Self::Clips { hands: 4, own: 1 },
            // idle (0x30D5F0); the bolt and fire (0x24B7C0)
            302 | 304 | 305 => Self::Clips { hands: 8, own: 1 },
            // the double barrel's idle (0x30F2A0)
            310 => Self::Clips { hands: 8, own: 3 },
            // the double barrel's and pistol's reload and fire (0x24B820), the pistol's idle (0x30FBE0)
            311..=315 => Self::Clips { hands: 8, own: 2 },
            // melee (0x24B920)
            321 => Self::Clips { hands: 4, own: 0 },
            // a reload round by round: its sub-states (0x24B8C0)
            306 => Self::SubStates {
                names: ["start_substate", "reload_one_substate", "finish_substate"],
                hands: 4,
                own: 1,
            },
            // a grenade's throw: its sub-states (0x24B880)
            316 => {
                Self::SubStates { names: ["pull_pin_substate", "idle_substate", "throw_substate"], hands: 4, own: 0 }
            }
            _ => return None,
        })
    }
}

/// The clip names of `config`'s array `key`, its first `count`.
fn names<'c>(config: &'c ConfigValue, key: &str, count: usize) -> Result<Vec<&'c str>, String> {
    let all = config.get(key).map(ConfigValue::children).unwrap_or_default();
    if all.len() < count {
        return Err(format!("`{key}` has {} clips, its registrator reads {count}", all.len()));
    }
    all.into_iter()
        .take(count)
        .map(|clip| clip.as_str().ok_or_else(|| format!("`{key}` holds a clip that is no name")))
        .collect()
}

/// A state's pairs: its first `hands` hands clips, the first half (the first
/// view) each with the one half after it (the third view: the melee's kick with
/// the kick, not with the sprint's), then its first `own` own clips each with itself.
fn clip_pairs(state: &ConfigValue, hands: usize, own: usize, pairs: &mut Vec<Pair>) -> Result<(), String> {
    let hands = names(state, "user_animations", hands)?;
    let (first, third) = hands.split_at(hands.len() / 2);
    pairs.extend(first.iter().zip(third).map(|(first, third)| Pair::registered(first, third)));
    for clip in names(state, "animations", own)? {
        pairs.push(Pair::registered(clip, clip));
    }
    Ok(())
}

/// The pairs a `user_animations` set registers (0x3388A0): each slot's first
/// view clip with its body clip (stand, aimed_stand, crouch, aimed_crouch 54
/// each, sprint 6, jump 60, stand_hit 8), then each death pair.
fn set_pairs(set: &ConfigValue) -> Result<Vec<Pair>, String> {
    const BLOCKS: [(&str, usize); 7] = [
        ("stand", 54),
        ("aimed_stand", 54),
        ("crouch", 54),
        ("aimed_crouch", 54),
        ("sprint", 6),
        ("jump", 60),
        ("stand_hit", 8),
    ];
    let mut pairs = Vec::new();
    for (block, slots) in BLOCKS {
        let first = names(set, &format!("{block}_hud"), slots)?;
        let body = names(set, block, slots)?;
        pairs.extend(first.iter().zip(&body).map(|(first, body)| Pair::registered(first, body)));
    }
    // The death lists: as many pairs as the body list has (+594h), the first
    // view's beside them.
    let deaths = set.get("death").map(|death| death.children().len()).unwrap_or_default();
    let first = names(set, "death_hud", deaths)?;
    let body = names(set, "death", deaths)?;
    pairs.extend(first.iter().zip(&body).map(|(first, body)| Pair::registered(first, body)));
    Ok(pairs)
}

/// The `user_animations` sets of the data, read once each: many guns name one.
#[derive(Default)]
struct Sets(BTreeMap<String, Vec<Pair>>);

impl Sets {
    fn of<F: GameFiles + ?Sized>(&mut self, data: &F, path: &str) -> Result<&[Pair], String> {
        if !self.0.contains_key(path) {
            let set = config(data, path)
                .map_err(|error| error.0)?
                .ok_or_else(|| format!("its `user_animations` {path} is not in the data"))?;
            let pairs = set_pairs(&set).map_err(|why| format!("{path}: {why}"))?;
            self.0.insert(path.to_owned(), pairs);
        }
        Ok(&self.0[path])
    }
}

/// The pairs a gun registers (`weapon_core::register_animations` 0x2DF720), or
/// `None` for an item that is no gun (no `states`).
fn gun_pairs<F: GameFiles + ?Sized>(data: &F, sets: &mut Sets, gun: &ConfigValue) -> Result<Option<Vec<Pair>>, String> {
    let Some(states) = gun.get("states") else {
        return Ok(None);
    };
    let set = gun.get("user_animations").and_then(ConfigValue::as_str).ok_or("no `user_animations` set")?;
    let mut pairs = sets.of(data, set)?.to_vec();
    for (name, state) in states.entries() {
        let state_type = state.i32_at("state_type").map_err(|error| format!("`states.{name}`: {}", error.0))?;
        let class = StateClass::of_type(state_type)
            .ok_or_else(|| format!("`states.{name}.state_type` {state_type} registers no known clips"))?;
        let read = match class {
            StateClass::Clips { hands, own } => clip_pairs(state, hands, own, &mut pairs),
            StateClass::SubStates { names, hands, own } => names.iter().try_for_each(|sub| {
                let sub_state = state.get(sub).ok_or_else(|| format!("no `{sub}`"))?;
                clip_pairs(sub_state, hands, own, &mut pairs).map_err(|why| format!("`{sub}`: {why}"))
            }),
        };
        read.map_err(|why| format!("`states.{name}`: {why}"))?;
    }
    // The recoil clips (+4BCh): each of the first twelve with the one twelve after it.
    let recoil = names(gun, "recoil_animations", 24)?;
    pairs.extend((0..12).map(|i| Pair::registered(recoil[i], recoil[i + 12])));
    Ok(Some(pairs))
}

/// The pairs the battery registers (`victory_item_core::register_animations`
/// 0x3018E0): its set, then each of its states (+1Ch: 0x339150, 0x338EB0, ...,
/// the battery hit's too) its two hands pairs and its own clips' pair.
fn battery_pairs<F: GameFiles + ?Sized>(data: &F, sets: &mut Sets, battery: &ConfigValue) -> Result<Vec<Pair>, String> {
    let set = battery.get("user_animations").and_then(ConfigValue::as_str).ok_or("no `user_animations` set")?;
    let mut pairs = sets.of(data, set)?.to_vec();
    let states = battery.get("states").map(ConfigValue::children).unwrap_or_default();
    for (index, state) in states.iter().enumerate() {
        let hands = names(state, "user_animations", 4).map_err(|why| format!("`states.{index}`: {why}"))?;
        let own = names(state, "animations", 2).map_err(|why| format!("`states.{index}`: {why}"))?;
        pairs.push(Pair::registered(hands[0], hands[1]));
        pairs.push(Pair::registered(hands[2], hands[3]));
        pairs.push(Pair::registered(own[0], own[1]));
    }
    Ok(pairs)
}

/// A set of the data's pairs, bit `i` the pair `i` of [`Registry`]'s table.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct PairSet(Vec<u64>);

impl PairSet {
    fn insert(&mut self, pair: usize) {
        let word = pair / 64;
        if self.0.len() <= word {
            self.0.resize(word + 1, 0);
        }
        self.0[word] |= 1 << (pair % 64);
    }

    /// Adds `other`'s pairs.
    fn union(&mut self, other: &PairSet) {
        if self.0.len() < other.0.len() {
            self.0.resize(other.0.len(), 0);
        }
        for (word, other) in self.0.iter_mut().zip(&other.0) {
            *word |= other;
        }
    }

    /// Takes away `other`'s pairs.
    fn remove(&mut self, other: &PairSet) {
        for (word, other) in self.0.iter_mut().zip(&other.0) {
            *word &= !other;
        }
    }

    /// Its pairs, rising.
    fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().enumerate().flat_map(|(word, &bits)| {
            std::iter::successors(Some(bits).filter(|&bits| bits != 0), |&bits| {
                Some(bits & (bits - 1)).filter(|&bits| bits != 0)
            })
            .map(move |bits| word * 64 + bits.trailing_zeros() as usize)
        })
    }
}

/// Every pair the data's guns, battery and missions register, and which each does.
#[derive(Debug)]
pub struct Registry {
    /// Sorted as [`Pair`] orders them: a batch's new pairs are numbered in
    /// the order of their index here.
    pairs: Vec<Pair>,
    /// Each gun's, by dict id.
    guns: BTreeMap<u16, PairSet>,
    battery: PairSet,
    /// A mission's own; the set that is missing in data made before a mission had all of them.
    mission: MissionSets,
}

#[derive(Debug)]
enum MissionSets {
    Have(PairSet),
    Lack(&'static str),
}

impl Registry {
    /// The pairs of the data's guns (every item with `states`), of its battery and of its missions.
    pub fn derive<F: GameFiles + ?Sized>(data: &F, dictionary: &Dictionary) -> Result<Self, GameDataError> {
        let mut sets = Sets::default();
        let mut guns = Vec::new();
        for item in &dictionary.items {
            let path = item.cfg_name.as_str();
            let Some(gun) = config(data, path)? else {
                continue;
            };
            if let Some(pairs) =
                gun_pairs(data, &mut sets, &gun).map_err(|why| GameDataError(format!("{path}: {why}")))?
            {
                guns.push((item.dict_id, pairs));
            }
        }
        let battery =
            config(data, VICTORY_ITEM)?.ok_or_else(|| GameDataError(format!("{VICTORY_ITEM}: not in the data")))?;
        let battery =
            battery_pairs(data, &mut sets, &battery).map_err(|why| GameDataError(format!("{VICTORY_ITEM}: {why}")))?;
        let mut mission = Ok(Vec::new());
        for path in mission_sets() {
            match (&mut mission, config(data, path)?) {
                (Ok(all), Some(set)) => all.extend(set_pairs(&set).map_err(|why| GameDataError(format!("{path}: {why}")))?),
                (mission @ Ok(_), None) => *mission = Err(path),
                (Err(_), _) => {}
            }
        }
        let guns_pairs = guns.iter().flat_map(|(_, pairs)| pairs);
        let mut pairs: Vec<Pair> = guns_pairs.chain(&battery).chain(mission.iter().flatten()).cloned().collect();
        pairs.sort();
        pairs.dedup();
        let set = |of: &[Pair]| {
            let mut set = PairSet::default();
            for pair in of {
                set.insert(pairs.binary_search(pair).expect("every pair is in the table"));
            }
            set
        };
        let guns = guns.iter().map(|(dict_id, of)| (*dict_id, set(of))).collect();
        let battery = set(&battery);
        let mission = match mission {
            Ok(pairs) => MissionSets::Have(set(&pairs)),
            Err(path) => MissionSets::Lack(path),
        };
        Ok(Self { pairs, guns, battery, mission })
    }

    /// The registry, if it can count the pairs of a match on each of `missions`. Without a mission's own sets every world of
    /// one would be refused, and nobody would know why.
    fn for_missions<'m>(self, missions: impl IntoIterator<Item = &'m MapMode>) -> Result<Self, GameDataError> {
        match (missions.into_iter().next(), &self.mission) {
            (Some(map), MissionSets::Lack(path)) => {
                Err(GameDataError(format!("{path}: not in the data, which has a mission's map ({})", map.id)))
            }
            (Some(_), MissionSets::Have(_)) | (None, _) => Ok(self),
        }
    }

    /// What the rule of a match on `map` registers: a battery rule (gather, vi_spawn, and the patches' rules made of a
    /// gather rule: their vtable +28h is 0x313FD0) its batteries, a mission the carried thing, which
    /// is the game's battery in the game, and its own sets, any other nothing.
    fn rule(&self, map: &MapMode) -> PairSet {
        let battery = || if map.victory_items_count > 0 { self.battery.clone() } else { PairSet::default() };
        match map.mode.rules() {
            RuleMode::Batteries | RuleMode::TimedBatteries | RuleMode::CatchTheBattery | RuleMode::ArmsRace => battery(),
            RuleMode::Mission => {
                let mut set = battery();
                if let MissionSets::Have(own) = &self.mission {
                    set.union(own);
                }
                set
            }
            RuleMode::TeamDeathmatch
            | RuleMode::Research
            | RuleMode::FreeForAll
            | RuleMode::FreezeTag
            | RuleMode::ArtefactHunt => PairSet::default(),
        }
    }

    /// The registry of a match on `map` at its load, before its places: its
    /// rule's pairs, which get their ids with the first kit's.
    pub fn at_load(&self, map: &MapMode) -> Registered<'_> {
        let unnumbered = self.rule(map);
        Registered { registry: self, numbered: PairSet::default(), ids: Vec::new(), unnumbered }
    }

    /// What a world of a match on `map` names its clips among, for each count
    /// of its `places` (in roster order) a game has installed, none to all
    /// (item `k`: the first `k`): the pairs of its load, those places' kits
    /// and every gun registered past the kits, in their order (`past_kits`:
    /// the Arms Race ladder's guns, exe patch 279, each registered when a game
    /// reaches it; a shooting range's listed desk builds' guns, each when its
    /// build is listed: a world is of a game that registered any of them).
    pub fn clips_by_places(&self, map: &MapMode, places: &[MatchProfile], past_kits: &[u16]) -> Vec<Clips> {
        let with_ladder = |registered: &Registered<'_>| {
            let mut climbed = registered.clone();
            for &gun in past_kits {
                climbed.gun(gun);
            }
            climbed.clips()
        };
        let mut registered = self.at_load(map);
        let mut clips = vec![with_ladder(&registered)];
        for place in places {
            registered.place(place);
            clips.push(with_ladder(&registered));
        }
        clips
    }
}

/// A match's registry as its games number it: the pairs registered so far,
/// and the ids' vector (`animations_registry` +E044h), each batch's new pairs
/// after the ids before, in [`Pair`] order (the late-join cave's
/// `lj_native_animations`, `append_animations_026g.h`).
#[derive(Clone, Debug)]
pub struct Registered<'r> {
    registry: &'r Registry,
    numbered: PairSet,
    /// By id, each its index in the [`Registry`]'s table.
    ids: Vec<usize>,
    /// Registered and not yet numbered: the load's rules', until the first
    /// kit's batch numbers them with its own.
    unnumbered: PairSet,
}

impl<'r> Registered<'r> {
    /// The next place's kits, `profile`'s: each kit it has a player for, a
    /// batch each, its slot 7 and 10 guns' pairs (an item in them that is no
    /// gun registers nothing).
    pub fn place(&mut self, profile: &MatchProfile) {
        for kit in profile.kits.iter().take(3).filter(|kit| kit.state == KIT_USABLE) {
            let mut batch = PairSet::default();
            for slot in GUN_SLOTS {
                let gun = kit
                    .slots
                    .get(slot)
                    .copied()
                    .flatten()
                    .and_then(|(index, _)| self.registry.guns.get(&profile.items.get(usize::from(index))?.dict_id));
                if let Some(gun) = gun {
                    batch.union(gun);
                }
            }
            self.batch(batch);
        }
    }

    /// The gun `dict_id` registered past the kits, a batch of its own (Arms
    /// Race's ladder, exe patch 279).
    pub fn gun(&mut self, dict_id: u16) {
        self.batch(self.registry.guns.get(&dict_id).cloned().unwrap_or_default());
    }

    /// One batch (a kit player's registration, or a ladder gun's): `pairs`
    /// registered, then every pair not yet numbered numbered after the ids
    /// before, in [`Pair`] order.
    fn batch(&mut self, pairs: PairSet) {
        let mut new = std::mem::take(&mut self.unnumbered);
        new.union(&pairs);
        new.remove(&self.numbered);
        self.ids.extend(new.iter());
        self.numbered.union(&new);
    }

    /// What its worlds' clip ids index: its numbered pairs.
    pub fn clips(&self) -> Clips {
        Clips::registered(self.ids.len())
    }

    /// The pair of each id, in id order.
    pub fn numbered(&self) -> impl Iterator<Item = &'r Pair> + '_ {
        let registry = self.registry;
        self.ids.iter().map(move |&pair| &registry.pairs[pair])
    }
}

static SHARED: std::sync::OnceLock<Registry> = std::sync::OnceLock::new();

/// The pairs of this process's game data, read once.
pub fn shared() -> &'static Registry {
    SHARED.get_or_init(|| {
        Registry::derive(super::game_data::shared(), Dictionary::shared()).expect("the animation sets read")
    })
}

/// The game data's load (`game_data::init`): every gun's, the battery's and
/// a mission's own clips read, so a config the registry cannot be read from
/// refuses the data at the start.
pub(super) fn check(data: &GameData) -> Result<(), GameDataError> {
    let registry = Registry::derive(data, Dictionary::shared())?.for_missions(super::maps::missions())?;
    SHARED.get_or_init(|| registry);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::loadouts::Loadout;
    use crate::v026g::maps::{self, GameMode};
    use crate::v026g::skills::MODIFIERS;

    fn profile(guns: &[(u8, &str)]) -> MatchProfile {
        let dictionary = Dictionary::shared();
        let loadout = Loadout::from_names(dictionary, guns.iter().copied()).expect("a loadout");
        MatchProfile::from_loadouts("p", 0, &[&loadout], [0.0; MODIFIERS], dictionary, 100)
    }

    fn gun(name: &str) -> &'static PairSet {
        let item = Dictionary::shared().item_named(name).expect("in the dictionary");
        shared().guns.get(&item.dict_id).expect("a gun")
    }

    /// A gun's pairs: its set's 290 slots and deaths, its states', its recoil's; one pair once.
    #[test]
    fn a_gun_registers_its_set_its_states_and_its_recoil() {
        let ak = gun("ak_74n");
        let pairs: Vec<&Pair> = ak.iter().map(|pair| &shared().pairs[pair]).collect();
        let has = |first: &str, second: &str| {
            pairs.iter().any(|pair| pair.first.ends_with(first) && pair.second.ends_with(second))
        };
        // A set's slot: its first view's clip with its body's (one clip in the stock rifles set).
        assert!(has("on_site/on_site_idle", "on_site/on_site_idle"));
        // A state's own clip with itself; its hands clips by halves (melee: the kick with the kick).
        assert!(has("hands_only/kick", "hands_only/kick"));
        assert!(has("hands_only/kick_sprint", "hands_only/kick_sprint"));
        assert!(!has("hands_only/kick", "hands_only/kick_sprint"));
        // The recoil clips, each of the first twelve with the one twelve after it.
        assert!(has("recoil_vert", "recoil_vert"));
    }

    #[test]
    fn a_match_numbers_each_kit_after_the_ones_before() {
        let registry = shared();
        let tdm = maps::playable_in(GameMode::TeamDeathmatch).next().expect("a TDM map");
        let ak = profile(&[(7, "ak_74n"), (10, "pm")]);
        let svd = profile(&[(7, "svd"), (10, "pm")]);
        let mut registered = registry.at_load(tdm);
        assert_eq!(registered.clips(), Clips::registered(0));
        registered.place(&ak);
        let first = registered.clips().count();
        let mut both: Vec<&Pair> =
            gun("ak_74n").iter().chain(gun("pm").iter()).map(|pair| &registry.pairs[pair]).collect();
        both.sort();
        both.dedup();
        // The first kit's batch: its two guns' pairs, in pair order.
        assert_eq!(registered.numbered().collect::<Vec<_>>(), both);
        // The same kit again registers nothing; another gun's new pairs come after.
        registered.place(&ak);
        assert_eq!(registered.clips().count(), first);
        registered.place(&svd);
        let numbered: Vec<&Pair> = registered.numbered().collect();
        assert!(numbered.len() > first);
        assert!(numbered[first..].windows(2).all(|two| two[0] < two[1]));
        assert!(numbered[first..].iter().all(|pair| !both.contains(pair)));
        assert_eq!(registry.clips_by_places(tdm, &[ak.clone(), ak.clone(), svd.clone()], &[])[3], registered.clips());
    }

    #[test]
    fn a_battery_rule_registers_the_battery_with_the_first_kit() {
        let registry = shared();
        let batteries = maps::playable_in(GameMode::Batteries).find(|map| map.victory_items_count > 0).expect("a map");
        let tdm = maps::playable_in(GameMode::TeamDeathmatch).next().expect("a TDM map");
        let ak = profile(&[(7, "ak_74n"), (10, "pm")]);
        let with = registry.clips_by_places(batteries, std::slice::from_ref(&ak), &[])[1].count();
        let without = registry.clips_by_places(tdm, std::slice::from_ref(&ak), &[])[1].count();
        let battery = registry
            .battery
            .iter()
            .filter(|&pair| !gun("ak_74n").iter().chain(gun("pm").iter()).any(|other| other == pair));
        assert_eq!(with, without + battery.count());
        // Before a kit, nothing is numbered.
        assert_eq!(registry.at_load(batteries).clips(), Clips::registered(0));
    }

    /// A mission's own sets are the rifles' but for clips of their own, so beside a rifle those and the carried thing's
    /// are all that is new. A clip that the server did not count has every world of the game's that plays it refused.
    #[test]
    fn a_mission_registers_the_carried_thing_and_its_own_clips_with_the_first_kit() {
        let registry = shared();
        let mission = maps::missions().next().expect("a mission's map");
        let tdm = maps::playable_in(GameMode::TeamDeathmatch).next().expect("a TDM map");
        let numbered = |map| {
            let mut registered = registry.at_load(map);
            assert_eq!(registered.clips(), Clips::registered(0));
            registered.place(&profile(&[(7, "ak_74n"), (10, "pm")]));
            registered.numbered().collect::<Vec<_>>()
        };
        let (mut with, without) = (numbered(mission), numbered(tdm));
        assert!(with.is_sorted());
        with.retain(|pair| !without.contains(pair));
        let folders = ["/srp_calm/", "/srp_motions/", "/srp_downed/", "/srp_pistols/"];
        let of_calm = |pair: &&Pair| folders.iter().any(|folder| pair.second.contains(folder));
        assert!(with.iter().all(of_calm), "{with:?}");
        for folder in folders {
            assert!(with.iter().any(|pair| pair.second.contains(folder)), "{folder}: {with:?}");
        }
        assert!(mission.victory_items_count > 0, "the carried thing");
        let MissionSets::Have(sets) = &registry.mission else { panic!("the test data has the sets") };
        let mut own: Vec<&Pair> = registry.battery.iter().chain(sets.iter()).map(|pair| &registry.pairs[pair]).collect();
        own.sort();
        own.dedup();
        own.retain(|pair| !without.contains(pair));
        assert_eq!(with, own);
    }

    #[test]
    fn data_with_a_missions_map_that_lacks_one_of_its_own_sets_is_refused() {
        struct Older(&'static GameData, &'static str);
        impl GameFiles for Older {
            fn file(&self, path: &str) -> Option<&[u8]> {
                self.0.file(path).filter(|_| path != self.1)
            }
            fn has_project(&self, project: &str) -> bool {
                self.0.has_project(project)
            }
        }
        for missing in mission_sets() {
            let data = Older(crate::v026g::game_data::shared(), missing);
            let registry = || Registry::derive(&data, Dictionary::shared()).expect("the other clips read");
            assert!(registry().for_missions([]).is_ok());
            let refused = registry().for_missions(maps::missions()).expect_err("a mission's match cannot be counted");
            assert!(refused.0.starts_with(missing), "{refused}");
        }
    }

    #[test]
    fn a_pack_clip_first_is_registered_as_its_body_clip_twice() {
        let pack = "resources/animations/single/weapons/srp_handling_021/rifles/stand/run/aimed_forward";
        let body = "resources/animations/single/weapons/ak/player/stand/3rd_view/run/aimed_forward";
        assert_eq!(Pair::registered(pack, body), Pair { first: body.into(), second: body.into() });
        assert_eq!(Pair::registered(body, pack), Pair { first: body.into(), second: pack.into() });
    }
}
