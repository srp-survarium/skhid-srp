//! The shooting range (`docs/notes/shooting-range.md`): a player tests a gun, owned or not, on
//! the range map, against eight targets that never fire. Its match never runs on the real
//! server: the player's own PC hosts it (`srp_offline range`); the offline server makes it in its
//! own match server.
//!
//! - **The ask** (`4E 06` with `SR1;...`, `lobby::range::RangeAsk`): refused with its code when the
//!   range is off (8), the server has no range map (6), the game is too old (4), the player is
//!   busy (3), or the ask is none (2): a weapon neither offered nor owned, a module or a part that
//!   does not fit, an ammunition the gun does not take ([`tested_gun`]).
//! - **The profile** ([`range_profile`]): the player's active kit, its armour, pockets and
//!   skills, the tested gun as weapon 1 with its ammunition, no weapon 2. It is made of a copy
//!   of the account: nothing of the account is charged, worn or written. An owned gun keeps its
//!   camouflage, decals and rolled modifications; a shop gun is stock. The gun is never changed:
//!   a kit too heavy with it is relieved on its armour, as Arms Race relieves one.
//! - **The setup** (`session::v026g::range_setup`): the profile, a fresh match id, the session
//!   and the range map. [`range_match`] makes the match of it, the offline lobby's and the local
//!   host's alike.
//! - **Online**: the setup is kept under a one-use token (`session::v026g::range_desk`), the game
//!   is sent the link `range <token>` (`9E`, shown off) before the first `R1;prepare`, and the
//!   updater fetches it from the web page and starts the host. When the web page has the host's
//!   `ready` with its port, the game is sent `85` "match found" and `82` to 127.0.0.1 at that port,
//!   with the setup's match id and the session: the player is "at the range". No match is made,
//!   nothing is settled. The setup not fetched in [`FETCH_WAIT`], or no `ready` in [`PREPARE_WAIT`]:
//!   `R1;no;7`; the updater's `failed`: `R1;no;5`.
//! - **Offline**: the offline lobby makes the match in its own match server and answers
//!   `R1;starting`; `85` / `82` as for any match. Its end settles nothing and frees the player.
//! - **The mark** ([`Range`]): it belongs to the session, so a new lobby link of the same session
//!   keeps it. While a player is at the range (or its host is being prepared) it is busy for
//!   rooms, Play, squads and invites, as a player in a match. It ends with the leave (`31`), the
//!   session's end, the offline match's end, or [`MARK_WITHOUT_LINK`] after "ready" while the
//!   session has no lobby link.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use session::v026g::account::{Item, KitSlot, Upgrade};
use session::v026g::range_desk::News;
use session::v026g::range_setup::RangeSetup;
use session::v026g::{Account, quests, rounds};
use session::{LockExt, QueuePool};
use survarium::v026g::dictionary::{BodySlot, Dictionary};
use survarium::v026g::lobby::range::{AskBuild, AskGun, AskSide, BadAsk, RangeAnswer, RangeAsk, RangeCode};
use survarium::v026g::lobby::{self, ClientState, FULL_CONDITION, limits};
use survarium::v026g::loadouts::AMMO_SLOTS;
use survarium::v026g::maps::{self, MapId};
use survarium::v026g::match_msgs::static_info::{KIT_NOT_LOADED, KIT_USABLE, MatchKit, MatchProfile, Notice};
use survarium::v026g::item_params;
use survarium::v026g::twist::Played;
use survarium::v026g::weapon_modules::{Fitted, Kind, Modules, Side};
use survarium::v026g::{bot_skills, modifications::Modifications, roulette, shop_offers, weapon_kit};
use session::v026g::match_kind::MatchKind;

use super::core::{Core, Who};
use super::play::{MatchPlayer, MatchSetup, MatchTicket, match_profile};

/// How long the lobby waits for the updater to fetch the setup (docs/notes/shooting-range.md, code 7): after it, no
/// updater started.
pub const FETCH_WAIT: Duration = Duration::from_secs(60);
/// How long it waits for the local host's "ready", from the ask (code 7). More than the updater's own wait
/// (`READY_WAIT_MS`, 180 s, `client/updater/logic/src/range.rs`), so that a late host is the updater's `failed`
/// (code 5); less than the token's life and the movie's polling (`RangeLaunch.POLLS`, 210 s).
pub const PREPARE_WAIT: Duration = Duration::from_secs(200);
/// How long the mark stays, from "ready", while its session has no lobby link (docs/notes/shooting-range.md).
pub const MARK_WITHOUT_LINK: Duration = Duration::from_secs(600);

/// The weapon slots and weapon 1's ammunition slot.
const WEAPON_1: usize = 7;
const WEAPON_2: usize = 10;
const WEAPON_1_AMMO: usize = 8;
/// The rounds asked for in weapon 1's ammo slot: more than any kit's bags take; the kit's layout
/// keeps what its bags hold.
const ROUNDS_ASKED: u32 = 100_000;

/// The shooting range's settings, read once at start as the lobby's others are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// `SRP_SHOOTING_RANGE` (`on` by default, `off`): off, every ask is refused (code 8).
    pub enabled: bool,
    /// The range map (`maps::range_map`, the one map whose data has stations); none: code 6.
    pub map: Option<MapId>,
    /// The least patch revision of a game sent to the range (code 4): the newest patch of the
    /// server's game data, which carries the range's map and the game's link hook; a game of no
    /// known revision is refused too.
    pub min_revision: u8,
}

impl Default for Config {
    /// On, on the game data's range map, any revision.
    fn default() -> Self {
        Self {
            enabled: true,
            map: maps::range_map().map(|map| map.map().id),
            min_revision: 0,
        }
    }
}

impl Config {
    /// What the environment and the game data say.
    pub fn from_env() -> Self {
        let enabled = match std::env::var("SRP_SHOOTING_RANGE") {
            Ok(value) => match value.trim().to_ascii_lowercase().as_str() {
                "" | "on" => true,
                "off" => false,
                _ => {
                    log::error!("SRP_SHOOTING_RANGE is `{value}`; it must be on or off. Using on");
                    true
                }
            },
            Err(_) => true,
        };
        let config = Self {
            enabled,
            min_revision: super::patch_check::newest_patch_revision(survarium::v026g::game_data::shared()),
            ..Self::default()
        };
        match (config.enabled, config.map) {
            (false, _) => log::info!("The shooting range is off (SRP_SHOOTING_RANGE)"),
            (true, None) => log::info!("The shooting range: the game data has no range map; every ask is refused"),
            (true, Some(map)) => log::info!(
                "The shooting range: map {map}, for games of patch revision {} on",
                config.min_revision
            ),
        }
        config
    }
}

/// Where a session's range start is: the mark and the latest answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Range {
    /// Online: the setup waits under `token` for the player's local host; answered `prepare`.
    Preparing {
        token: String,
        match_id: u32,
        since: Instant,
        link: Link,
    },
    /// The game was sent to its range match: the mark. Answered `starting`.
    Playing { match_id: u32, since: Instant, host: Host },
    /// Refused or failed: answered `no` with its code until the next ask.
    Refused(RangeCode),
}

/// Whether the link (`9E`) of a token was sent: it goes just before the first `prepare`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Link {
    Due,
    Sent,
}

/// Where a range match runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Host {
    /// On the player's PC (online): the real server has no match.
    Local,
    /// In this server's match server (offline), known by the id the game was told.
    Here,
}

impl Range {
    fn answer(&self) -> RangeAnswer {
        match self {
            Self::Preparing { .. } => RangeAnswer::Prepare,
            Self::Playing { .. } => RangeAnswer::Starting,
            Self::Refused(code) => RangeAnswer::No(*code),
        }
    }

    /// Whether its session is busy with it: preparing or at the range.
    pub(super) fn busy(&self) -> bool {
        matches!(self, Self::Preparing { .. } | Self::Playing { .. })
    }
}

/// The tested gun an ask names, checked: what [`range_profile`] makes weapon 1 of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TestedGun {
    pub weapon: u16,
    /// The account's item it is (its camouflage, decals and rolled modifications), or a stock one.
    pub owned: Option<u32>,
    /// Its rolled modifications (none on a stock gun).
    pub modifications: Vec<(u32, bool)>,
    /// What it holds in its logical slots: the owned gun's records it keeps (their own item ids),
    /// then the asked modules and parts (item ids given when the profile is made: 0 here).
    pub upgrades: Vec<Upgrade>,
    /// Its ammunition's dict id (a round).
    pub ammo: u16,
}

/// Why an ask's gun is refused (code 2), for the log.
pub(crate) type Unfit = &'static str;

/// The checked gun of `ask` for `account`, its modules fitted by `modules` (the game data's table,
/// `Modules::shared`).
pub(crate) fn tested_gun(account: &Account, ask: &RangeAsk, modules: &Modules) -> Result<TestedGun, Unfit> {
    let dictionary = Dictionary::shared();
    let weapon = ask.weapon;
    let is_gun = dictionary.item(weapon).is_some_and(|item| !item.is_stack)
        && dictionary.fits(weapon, WEAPON_1 as u8)
        && item_params::item_params(weapon).is_some_and(|params| params.gun.is_some());
    if !is_gun {
        return Err("no gun of weapon 1's slot");
    }
    let owns = account.inventory.iter().any(|item| item.dict_id == weapon);
    let offered = shop_offers::price_list().iter().any(|price| price.dict_id == weapon);
    if !owns && !offered {
        return Err("a weapon neither offered nor owned");
    }
    match &ask.gun {
        AskGun::Owned { item } => {
            let owned = owned_item(account, *item, weapon)?;
            Ok(TestedGun {
                weapon,
                owned: Some(owned.item_id),
                modifications: owned.modifications.clone(),
                upgrades: owned.upgrades.clone(),
                ammo: usual_ammo(account, owned.item_id, weapon).ok_or("no round for the gun")?,
            })
        }
        AskGun::Build { item, build } => {
            let owned = item.map(|item| owned_item(account, item, weapon)).transpose()?;
            // An owned gun keeps its cosmetics (decals, camouflage) and rolls; its modules and parts
            // are the ask's, a record it holds of the same one kept with its item id (`keep_held`).
            let kept: Vec<Upgrade> = owned
                .map(|owned| {
                    owned
                        .upgrades
                        .iter()
                        .filter(|held| held.param <= weapon_kit::WEAPON_SLOTS[2])
                        .copied()
                        .collect()
                })
                .unwrap_or_default();
            let modifications = owned.map(|owned| owned.modifications.clone()).unwrap_or_default();
            let asked = build_upgrades(weapon, build, modules)?;
            let asked = match owned {
                Some(owned) => keep_held(&owned.upgrades, asked),
                None => asked,
            };
            let parts = asked.iter().filter(|held| BodySlot::of_byte(held.param).is_some()).count();
            if modifications.len() + parts > limits::MODIFICATIONS {
                return Err("more rolls and parts than the gun's eight places");
            }
            let upgrades: Vec<Upgrade> = kept.into_iter().chain(asked).collect();
            // What the client is sent of them is all of them (the weapon kit's three records).
            let kit: Vec<lobby::Upgrade> = upgrades
                .iter()
                .filter(|held| BodySlot::of_byte(held.param).is_none())
                .enumerate()
                .map(|(n, held)| lobby::Upgrade { id: n as u32 + 1, a: held.a, value: held.value, param: held.param })
                .collect();
            if weapon_kit::unpack(&weapon_kit::pack(&kit)).map(|logical| logical.len()) != Ok(kit.len()) {
                return Err("the weapon kit cannot carry them");
            }
            let ammo = match build.ammo {
                Some(ammo) => takes_round(weapon, ammo).then_some(ammo).ok_or("a round the gun does not take")?,
                None => match owned {
                    Some(owned) => usual_ammo(account, owned.item_id, weapon),
                    None => default_ammo(weapon),
                }
                .ok_or("no round for the gun")?,
            };
            Ok(TestedGun {
                weapon,
                owned: owned.map(|owned| owned.item_id),
                modifications,
                upgrades,
                ammo,
            })
        }
    }
}

/// The account's own item `item`, of `weapon`.
fn owned_item(account: &Account, item: u32, weapon: u16) -> Result<&Item, Unfit> {
    account
        .inventory
        .iter()
        .find(|owned| owned.item_id == item)
        .filter(|owned| owned.dict_id == weapon)
        .ok_or("no item of the account's of that weapon")
}

/// The asked modules and parts of an owned gun's build (`asked`, item ids 0) against the records
/// the gun holds (`held`): where it holds the same module or part in the same slot, that record is
/// kept with its item id (an optic's chosen reticle belongs to its item, a second sight's to the
/// pair of the gun's and the sight's), a second sight taking the asked side as its value; any other
/// is made new, as asked.
fn keep_held(held: &[Upgrade], asked: Vec<Upgrade>) -> Vec<Upgrade> {
    asked
        .into_iter()
        .map(|asked| {
            held.iter().find(|held| held.param == asked.param && held.a == asked.a).map_or(asked, |held| {
                let value = if held.param == weapon_kit::SECOND_SIGHT_SLOT { asked.value } else { held.value };
                Upgrade { value, ..*held }
            })
        })
        .collect()
}

/// The modules and parts of a sandbox build as the gun's logical records (item ids 0): each that
/// exists, is of its kind for the gun, and fits beside the others by the game's own rules
/// (`Modules::check`, with the parts `Modules::check_selection`).
fn build_upgrades(weapon: u16, build: &AskBuild, modules: &Modules) -> Result<Vec<Upgrade>, Unfit> {
    let dictionary = Dictionary::shared();
    let asked = [
        (Kind::Scope, build.scope),
        (Kind::Muzzle, build.muzzle),
        (Kind::Grip, build.grip),
        (Kind::SecondSight, build.second_sight.map(|(module, _)| module)),
    ];
    let mut fitted = Fitted::default();
    let mut upgrades = Vec::new();
    for (kind, module) in asked {
        let Some(module) = module else { continue };
        if dictionary.item(module).is_none() {
            return Err("no such module");
        }
        if !modules.takes(weapon, module, kind) {
            return Err("a module the gun does not take as its kind");
        }
        // One item a gun holds once (`weapon_kit::Malformed::DictTwice`).
        if asked.iter().filter(|(_, other)| *other == Some(module)).count() > 1 {
            return Err("one module in two places");
        }
        fitted = fitted.with(kind, Some(module));
        let value = match (kind, build.second_sight) {
            (Kind::SecondSight, Some((_, side))) => {
                let side = match side {
                    AskSide::Left => Side::Left,
                    AskSide::Right => Side::Right,
                };
                fitted = fitted.on_side(side);
                survarium::v026g::weapon_modules::side_value(side)
            }
            _ => 0,
        };
        upgrades.push(Upgrade {
            id: 0,
            a: u32::from(module),
            value,
            param: survarium::v026g::weapon_modules::slot_of(kind),
        });
    }
    let checked = match dictionary.part_set(weapon) {
        Some(set) => {
            for &part in &build.parts {
                let fit = set.fits.get(&part).ok_or("a part the gun does not take")?;
                if dictionary.item(part).is_none() {
                    return Err("no such part");
                }
                upgrades.push(Upgrade {
                    id: 0,
                    a: u32::from(part),
                    value: 0,
                    param: fit.slot as u8,
                });
            }
            modules.check_selection(set, &build.parts, fitted)
        }
        None if build.parts.is_empty() => modules.check(weapon, fitted),
        None => return Err("parts on a gun that takes none"),
    };
    checked.map_err(|_| "modules or parts that do not fit together")?;
    Ok(upgrades)
}

/// Whether `ammo` is a round `weapon` fires from weapon 1's ammo slot.
fn takes_round(weapon: u16, ammo: u16) -> bool {
    let dictionary = Dictionary::shared();
    rounds::of_dict(ammo).is_some()
        && dictionary.compatible(weapon, ammo)
        && dictionary.fits(ammo, WEAPON_1_AMMO as u8)
        && item_params::item_params(ammo).is_some_and(|params| params.clip_size > 0 && params.required_bags > 0)
}

/// The usual ammunition of the account's gun `item`: the round a kit wearing it loads for it
/// (the first such kit, weapon 1's or weapon 2's ammo slots), else the gun's default round.
fn usual_ammo(account: &Account, item: u32, weapon: u16) -> Option<u16> {
    let worn = account.kits.iter().find_map(|kit| {
        let slot = kit.slot_of(item)?;
        let ammo_slots: &[usize] = match slot {
            WEAPON_1 => &[8, 9],
            WEAPON_2 => &[11, 12],
            _ => &[],
        };
        ammo_slots
            .iter()
            .filter_map(|&ammo| kit.slots[ammo])
            .filter_map(|held| account.item(held.item_id))
            .map(|ammo| ammo.dict_id)
            .find(|&ammo| takes_round(weapon, ammo))
    });
    worn.or_else(|| default_ammo(weapon))
}

/// A gun's default round: the lowest level round it fires (the lowest dict id of two alike).
fn default_ammo(weapon: u16) -> Option<u16> {
    rounds::all()
        .iter()
        .map(|round| round.dict_id)
        .filter(|&ammo| takes_round(weapon, ammo))
        .min_by_key(|&ammo| (item_params::item_params(ammo).map_or(u8::MAX, |params| params.match_making_level), ammo))
}

/// The player's profile at the range, of a copy of `account` (never written): its active kit
/// as it is (armour, pockets, skills, quick keys), the tested gun as weapon 1 with as many rounds
/// of its ammunition as the kit's bags take, no weapon 2 and no other ammunition; the kit first
/// and the only one loaded (its others are empty, as Arms Race's are). An overloaded kit is
/// relieved on its armour ([`relieve`]), never on the gun. Refused when the kit could not play
/// (a covered slot, a pocket type twice: the match would not load it).
pub(crate) fn range_profile(account: &Account, gun: &TestedGun, now: u64) -> Result<MatchProfile, Unfit> {
    let mut copy = account.clone();
    let kit_id = copy.active().map(|kit| kit.id).ok_or("no kit")?;
    let index = copy.kit_index(kit_id).ok_or("no kit")?;
    let mut fresh = || {
        let id = copy.next_item_id;
        copy.next_item_id += 1;
        id
    };
    let upgrades: Vec<Upgrade> = gun
        .upgrades
        .iter()
        .map(|held| Upgrade { id: if held.id == 0 { fresh() } else { held.id }, ..*held })
        .collect();
    let gun_id = gun.owned.unwrap_or_else(&mut fresh);
    let item = Item {
        item_id: gun_id,
        dict_id: gun.weapon,
        condition_or_stack: FULL_CONDITION,
        modifications: gun.modifications.clone(),
        upgrades,
        reroll: Default::default(),
        roll_seed: 0,
    };
    copy.inventory.retain(|owned| owned.item_id != gun_id);
    copy.inventory.push(item);
    let round = rounds::of_dict(gun.ammo).ok_or("no round")?.item_id;
    let mut slots = copy.kits[index].slots;
    slots[WEAPON_2] = None;
    for &ammo in &AMMO_SLOTS {
        slots[usize::from(ammo)] = None;
    }
    slots[WEAPON_1] = Some(KitSlot { item_id: gun_id, count: 1 });
    slots[WEAPON_1_AMMO] = Some(KitSlot { item_id: round, count: ROUNDS_ASKED });
    copy.keep_to_layout(index, &mut slots);
    copy.kits[index].slots = slots;
    copy.active_kit = kit_id;
    let mut profile = match_profile(&copy, 0, 0, now);
    let at = profile.kits.iter().position(|kit| kit.id == kit_id).ok_or("no kit")?;
    let kit = profile.kits.remove(at);
    if kit.state != KIT_USABLE {
        return Err("the active kit could not play (a covered slot, a pocket type twice)");
    }
    let others = profile
        .kits
        .drain(..)
        .map(|other| MatchKit::new(KIT_NOT_LOADED, other.id, other.name, [None; survarium::v026g::dictionary::PROFILE_SLOTS], other.modifiers))
        .collect::<Vec<_>>();
    profile.kits = std::iter::once(kit).chain(others).collect();
    profile.drop_unheld();
    relieve(&mut profile);
    profile.team = 0;
    profile.squad = 0;
    // A notice is counted by the account's matches of its mode: the range counts none.
    profile.notice = Notice::Skipped;
    Ok(profile)
}

/// What the first kit of `profile` weighs and carries at most: its items' weight and the
/// capacity of its skills and items' carry bonuses (`bot_skills`' rule, the game's).
fn load(profile: &MatchProfile) -> (f32, f32) {
    let Some(kit) = profile.kits.first() else {
        return (0.0, 0.0);
    };
    let (mut weight, mut added) = (0.0, 0.0);
    for &(index, count) in kit.slots.iter().flatten() {
        let Some(item) = profile.items.get(usize::from(index)) else { continue };
        weight += bot_skills::item_weight(item.dict_id, u32::from(count), &item.modifications);
        added += bot_skills::item_added(item.dict_id, &item.modifications, "max_carried_weight_modifier");
    }
    let capacity = item_params::player().max_carried_weight + kit.modifiers[bot_skills::MAX_CARRIED_WEIGHT] + added;
    (weight, capacity)
}

/// An overloaded first kit relieved on its armour, as Arms Race and Roulette relieve one
/// (`roulette::reliefs`): its pieces, the heaviest first, each given the weight relief where its
/// type takes it and it has a free place of its three rolls, then each the carry relief, one at a
/// time until the kit is carried. The gun is never given one. Its copies only: the account's
/// items are not touched.
pub(crate) fn relieve(profile: &mut MatchProfile) {
    let Some((weight_relief, carry_relief)) = roulette::reliefs() else {
        return;
    };
    let Some(kit) = profile.kits.first() else {
        return;
    };
    let mut armour: Vec<usize> = (0..WEAPON_1)
        .filter_map(|slot| kit.slots[slot].map(|(index, _)| usize::from(index)))
        .collect();
    armour.dedup();
    let heft = |index: &usize| item_params::carried_weight(profile.items[*index].dict_id, 1);
    armour.sort_by(|a, b| heft(b).total_cmp(&heft(a)));
    let table = Modifications::shared();
    for (index, relief) in armour
        .iter()
        .map(|&index| (index, weight_relief))
        .chain(armour.iter().map(|&index| (index, carry_relief)))
    {
        let (weight, capacity) = load(profile);
        if weight <= capacity {
            return;
        }
        let item = &mut profile.items[index];
        let held: Vec<u32> = item.modifications.iter().filter(|(_, defect)| !defect).map(|&(id, _)| id).collect();
        if held.len() < survarium::v026g::modifications::MAX_RANK && table.fits(item.dict_id, &held, relief) {
            item.modifications.push((relief, false));
        }
    }
}

/// The range match of `setup` as the match server makes it (`MatchHost::create`; the local host
/// moves it over to its registry as `servers/srp`'s `RegistryHost` does): kind
/// [`MatchKind::ShootingRange`] on the setup's map, the player at place 0 on team 0 (its session
/// the setup's, its account `account_id`: the offline lobby's account, any non-zero id on a local
/// host, which has no accounts), then the eight targets on team 1, driven by the match server, in
/// the outfit Player vs Bots gives its bots against a player of the tested gun's gear level, the
/// gun alone (`shooting_range::tested_gun`, weapon 1 of the setup's profile;
/// `shooting_range::target_equipment`), each target its role's first kit without its pockets
/// (`shooting_range::target_profile`). The setup carries the player's profile, so the offline lobby
/// and the local host make the same targets of it. A game the range admits speaks the
/// growing-roster dialect (`late_join::spoken_by`): the pool is that. `Err` when the setup's map is
/// no map a match can be played on, or its profile holds no tested gun.
pub fn range_match(setup: &RangeSetup, account_id: u32) -> Result<MatchSetup, String> {
    use survarium::v026g::shooting_range::{TARGETS, target_equipment, target_profile, tested_gun, tested_gun_level};
    let map = maps::MatchMap::of(setup.map).ok_or_else(|| format!("map {} cannot be played", setup.map))?;
    let mut profile = setup.profile.clone();
    profile.team = 0;
    profile.squad = 0;
    let gun = tested_gun(&profile).ok_or("the setup's profile holds no tested gun as weapon 1")?;
    let equipment = target_equipment(gun);
    log::info!(
        "Range match {:#x}: targets in the equipment of level {} (the tested gun {gun}'s gear level is {}), their rusher in the `{}` kit",
        setup.match_id,
        equipment.tier,
        tested_gun_level(gun),
        equipment.rusher.name()
    );
    let player = MatchPlayer {
        session_id: setup.match_session,
        account_id,
        profile,
        bot: false,
        driven: false,
    };
    let targets = (1..=TARGETS).map(|n| MatchPlayer {
        session_id: 0,
        account_id: 0,
        profile: target_profile(n, equipment),
        bot: false,
        driven: true,
    });
    Ok(MatchSetup {
        pool: QueuePool::GrowingRoster,
        played: Played::plain(map),
        match_level: 1,
        players: std::iter::once(player).chain(targets).collect(),
        kind: MatchKind::ShootingRange,
        room_minimum: None,
    })
}

impl Core<'_> {
    /// Whether the session is busy with the range: its host being prepared, or at the range.
    pub(super) fn at_range(&self, session_id: u32) -> bool {
        self.ranges.get(&session_id).is_some_and(Range::busy)
    }

    /// [`Self::at_range`] of the account's player in the lobby.
    pub(super) fn account_at_range(&self, account_id: u32) -> bool {
        self.who_is(account_id).is_some_and(|who| self.at_range(who.session_id))
    }

    /// Whether the player is busy for the range (code 3): in a match or sent to one, waiting, in a
    /// room, in a clan team, in a squad with others, or at the range already.
    fn range_busy(&self, who: &Who) -> bool {
        let Some(player) = self.player(who.addr) else {
            return true;
        };
        player.in_match.is_some()
            || player.connect.is_some()
            || player.queued_since.is_some()
            || self.store.matchmaking().pool_of_account(who.account_id).is_some()
            || self.rooms.of(who.account_id).is_some()
            || self.accounts.clans().team_of(who.account_id).is_some()
            || self.store.squads().of(who.account_id).is_some()
            || self.at_range(who.session_id)
    }

    /// `4E 06 SR1;...`: the ask.
    pub(super) fn range_ask(&mut self, who: &Who, ask: Result<RangeAsk, BadAsk>, now: Instant) {
        let config = self.settings.range.clone();
        let refused = if !config.enabled {
            Some(RangeCode::Off)
        } else if config.map.is_none() {
            Some(RangeCode::NoMap)
        } else if self
            .store
            .client_revision(who.session_id)
            .is_none_or(|revision| revision < config.min_revision)
        {
            Some(RangeCode::OldGame)
        } else if self.range_busy(who) {
            Some(RangeCode::Busy)
        } else {
            None
        };
        if let Some(code) = refused {
            // A refusal of a player at the range leaves its mark as it is.
            if !self.at_range(who.session_id) {
                self.range_refuse(who.session_id, &who.name, code, "");
            } else {
                log::info!("{} asked for the shooting range again while at it: refused (busy)", who.name);
            }
            return;
        }
        let Some(map) = config.map else { return };
        let Ok(ask) = ask else {
            self.range_refuse(who.session_id, &who.name, RangeCode::BadAsk, "its text is no ask");
            return;
        };
        let unix = quests::now();
        let made = {
            let account = who.account.locked();
            tested_gun(&account, &ask, Modules::shared()).and_then(|gun| Ok((range_profile(&account, &gun, unix)?, gun)))
        };
        let (profile, gun) = match made {
            Ok(made) => made,
            Err(why) => {
                self.range_refuse(who.session_id, &who.name, RangeCode::BadAsk, why);
                return;
            }
        };
        let setup = RangeSetup {
            match_id: self.fresh_match_id(),
            match_session: who.session_id,
            map,
            profile,
        };
        log::info!(
            "{} asked for the shooting range with weapon {} ({}), round {}: accepted",
            who.name,
            gun.weapon,
            gun.owned.map_or_else(|| "stock".to_owned(), |item| format!("its item {item}")),
            gun.ammo
        );
        match self.settings.profile {
            super::Profile::Online => self.range_prepare(who, &setup, now),
            super::Profile::Offline => self.range_host_here(who, &setup, now),
        }
    }

    /// A match id the game has not just played: random, never 0, never a static info's id (its top
    /// bit), never one of this lobby's matches.
    fn fresh_match_id(&mut self) -> u32 {
        loop {
            let id = self.rng.below(0x7FFF_FFFF) + 1;
            if !self.matches.values().any(|running| running.ticket.match_id == id) {
                return id;
            }
        }
    }

    /// Online: the setup under a token, the link due with the first `prepare`.
    fn range_prepare(&mut self, who: &Who, setup: &RangeSetup, now: Instant) {
        let token = self
            .range_desk
            .and_then(|desk| desk.offer(who.session_id, setup.encode(), now));
        let Some(token) = token else {
            self.range_refuse(who.session_id, &who.name, RangeCode::Off, "no token desk or no randomness");
            return;
        };
        log::info!(
            "{}'s shooting range: match {:#x}, token {}…; waiting for its local host",
            who.name,
            setup.match_id,
            session::v026g::replays::token_tag(&token)
        );
        self.ranges.insert(
            who.session_id,
            Range::Preparing {
                token,
                match_id: setup.match_id,
                since: now,
                link: Link::Due,
            },
        );
    }

    /// Offline: the match in this server's match server, the game sent to it at once.
    fn range_host_here(&mut self, who: &Who, setup: &RangeSetup, now: Instant) {
        let made = range_match(setup, who.account_id).and_then(|made| self.host.create(made));
        let ticket = match made {
            Ok(ticket) => ticket,
            Err(error) => {
                self.range_refuse(who.session_id, &who.name, RangeCode::HostFailed, &error);
                return;
            }
        };
        let host = self.match_host_for(who.addr, &ticket);
        self.ranges.insert(
            who.session_id,
            Range::Playing {
                match_id: ticket.match_id,
                since: now,
                host: Host::Here,
            },
        );
        self.send_to_range(who.session_id, &host, &ticket);
    }

    fn range_refuse(&mut self, session_id: u32, name: &str, code: RangeCode, why: &str) {
        log::info!("{name}'s shooting range: refused with code {} {why}", code as u8);
        if let Some(Range::Preparing { token, .. }) = self.ranges.get(&session_id)
            && let Some(desk) = self.range_desk
        {
            desk.withdraw(token);
        }
        self.ranges.insert(session_id, Range::Refused(code));
    }

    /// `85` "match found", then `82` once it is acked (`play`'s rule), to `ticket`'s match at
    /// `host`, on team 0, with the session.
    fn send_to_range(&mut self, session_id: u32, host: &str, ticket: &MatchTicket) -> bool {
        let Some(addr) = self.players().into_iter().find(|&addr| self.player(addr).is_some_and(|player| player.session_id == session_id))
        else {
            return false;
        };
        let order_id = self.player(addr).map_or(0, |player| player.order_id);
        let found = lobby::client_state(
            &ClientState::InQueue {
                order_id,
                place: 0,
                queue_total: 0,
                current_wait_seconds: 0,
                average_wait_seconds: 0,
                search_step: super::play::SEARCH_STEP,
                search_properties: [0; limits::SEARCH_PROPERTIES],
            },
            None,
        );
        let found = self.send(addr, found);
        // Its game loads a match: from here on it can show a results screen (`show_results`).
        self.sent_to_match.insert(session_id);
        if let Some(player) = self.player_mut(addr) {
            player.connect = Some((
                found,
                lobby::connect_to_match(host, ticket.port, ticket.match_id, 0, session_id),
            ));
            log::info!(
                "{} goes to the shooting range, match {:#x} at {host}:{}",
                player.name,
                ticket.match_id,
                ticket.port
            );
        }
        true
    }

    /// `3B 00 <RANGE_START> <count>`: the asker's session's latest answer, with the link before
    /// the first `prepare`.
    pub(super) fn range_poll(&mut self, who: &Who, now: Instant) {
        self.range_step(who.session_id, now);
        let (answer, link) = match self.ranges.get_mut(&who.session_id) {
            Some(Range::Preparing { token, link, .. }) => {
                let text = (*link == Link::Due).then(|| lobby::range::link_text(token));
                *link = Link::Sent;
                (RangeAnswer::Prepare, text)
            }
            Some(range) => (range.answer(), None),
            None => (RangeAnswer::None, None),
        };
        if let Some(text) = link {
            self.send(who.addr, lobby::video_link(false, &text));
        }
        self.send_made(who.addr, lobby::range::range_answer(answer));
    }

    /// What is due of one session's range: the host's word, the wait's end, the mark's end.
    fn range_step(&mut self, session_id: u32, now: Instant) {
        let Some(range) = self.ranges.get(&session_id).cloned() else {
            return;
        };
        let name = self.store.account_for_session(session_id).map_or_else(String::new, |account| account.locked().name().to_owned());
        match range {
            Range::Preparing { token, match_id, since, .. } => {
                let news = self.range_desk.and_then(|desk| desk.news(&token, now));
                match news {
                    Some(News::Ready { port }) => {
                        let ticket = MatchTicket {
                            match_id,
                            host: "127.0.0.1".to_owned(),
                            port: port.get(),
                        };
                        if self.send_to_range(session_id, "127.0.0.1", &ticket) {
                            if let Some(desk) = self.range_desk {
                                desk.withdraw(&token);
                            }
                            self.ranges.insert(
                                session_id,
                                Range::Playing {
                                    match_id,
                                    since: now,
                                    host: Host::Local,
                                },
                            );
                        } else if now.saturating_duration_since(since) >= PREPARE_WAIT {
                            self.range_refuse(session_id, &name, RangeCode::TimedOut, "(ready, but its lobby link was gone)");
                        }
                    }
                    Some(News::Failed { code }) => {
                        let why = format!("(its updater said failed, code {code})");
                        self.range_refuse(session_id, &name, RangeCode::HostFailed, &why);
                    }
                    None => {
                        let waited = now.saturating_duration_since(since);
                        let fetched = self.range_desk.is_some_and(|desk| desk.served(&token));
                        if waited >= PREPARE_WAIT {
                            self.range_refuse(session_id, &name, RangeCode::TimedOut, "(no ready in time)");
                        } else if waited >= FETCH_WAIT && !fetched {
                            self.range_refuse(session_id, &name, RangeCode::TimedOut, "(its updater did not fetch the setup)");
                        }
                    }
                }
            }
            Range::Playing { match_id, since, host } => {
                let over = match host {
                    Host::Local => {
                        let linked = self.players().iter().any(|&addr| self.player(addr).is_some_and(|player| player.session_id == session_id));
                        !linked && now.saturating_duration_since(since) >= MARK_WITHOUT_LINK
                    }
                    Host::Here => !self.host.is_open(match_id),
                };
                if over {
                    self.range_over(session_id, "its range match is over");
                }
            }
            Range::Refused(_) => {}
        }
    }

    /// The range's pass, on every tick: each session's [`Self::range_step`]; the starts of
    /// sessions that ended are forgotten.
    pub(super) fn range_tick(&mut self, now: Instant) {
        let sessions: Vec<u32> = self.ranges.keys().copied().collect();
        for session_id in sessions {
            if self.store.has_ended(session_id) {
                self.range_session_ended(session_id);
                continue;
            }
            self.range_step(session_id, now);
        }
    }

    /// The mark is over: the player is back in the lobby (`85` state 0 when its link is there).
    fn range_over(&mut self, session_id: u32, why: &str) {
        if self.ranges.remove(&session_id).is_none() {
            return;
        }
        let addr = self
            .players()
            .into_iter()
            .find(|&addr| self.player(addr).is_some_and(|player| player.session_id == session_id));
        if let Some(addr) = addr {
            if let Some(player) = self.player_mut(addr) {
                player.connect = None;
                log::info!("{} is back from the shooting range: {why}", player.name);
            }
            self.send(addr, lobby::client_state(&ClientState::Lobby, None));
            self.squads_dirty = true;
        } else {
            log::info!("Session {session_id:#x} is back from the shooting range: {why}");
        }
    }

    /// The player's leave (`31`): back from the range, if it was there. Answered as any leave by
    /// the caller (`85` state 0).
    pub(super) fn range_left(&mut self, who: &Who) {
        if matches!(self.ranges.get(&who.session_id), Some(Range::Playing { .. })) {
            self.ranges.remove(&who.session_id);
            log::info!("{} left the shooting range", who.name);
        }
    }

    /// The session ended: its start is forgotten, its token withdrawn.
    pub(super) fn range_session_ended(&mut self, session_id: u32) {
        if let Some(Range::Preparing { token, .. }) = self.ranges.remove(&session_id)
            && let Some(desk) = self.range_desk
        {
            desk.withdraw(&token);
        }
    }

    /// A match of this server is over (`Inbox::match_finished`) that the lobby has no record of:
    /// an offline range match's end frees its player.
    pub(super) fn range_match_finished(&mut self, ticket_match_id: u32) -> bool {
        let session = self.ranges.iter().find_map(|(session, range)| match range {
            Range::Playing { match_id, host: Host::Here, .. } if *match_id == ticket_match_id => Some(*session),
            _ => None,
        });
        match session {
            Some(session) => {
                self.range_over(session, "its range match ended");
                true
            }
            None => false,
        }
    }
}

/// The starts by session (`Core::ranges`).
pub(super) type Ranges = HashMap<u32, Range>;

#[cfg(test)]
mod tests;
