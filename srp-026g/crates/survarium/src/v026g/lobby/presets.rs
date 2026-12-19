//! Kit presets in the Character panel (`presets.md`): srp's own wire, on
//! the ranking page's request (`3B`) at reserved starts and its reply
//! (`91`), as the rooms are (`lobby.md` §2.16.4). Only srp's changed lobby
//! movie asks; a stock game never does.
//!
//! Every start is from [`PRESETS_FIRST`] to [`PRESETS_LAST`], above the
//! rooms and within an `int`. Every request is answered with the list
//! ([`preset_list`]) at [`PRESETS_FIRST`].

use super::super::loadouts::{PerkSlot, SlotPerk};
use super::super::skills::{BuildId, SKILL_BUILDS};
use quick_order::Order;
use super::push::{Ranked, elo_rows};
use super::rooms::PRESET_COUNT;
use super::{ServerMessage, WireError, limits};

/// The first start: the list of the asker's presets.
pub const PRESETS_FIRST: u32 = 2_090_000_000;
/// `PRESET_CHOOSE_BASE + preset`, preset 1 to [`PRESET_COUNT`]: make that
/// preset the active one (its kits put on).
pub const PRESET_CHOOSE_BASE: u32 = PRESETS_FIRST + 10;
/// `PERK_BASE + kit × 10 + perk × 2 + code`: the kit `kit` (0 to 2, the account's kits in order,
/// as the list's [`PERKS`] row) takes or declines the slot of `perk` ([`SlotPerk::index`]: 0
/// Artifact Container, 1 Deep Pockets), `code` [`PerkSlot::code`] (1 taken, 2
/// declined): 1 the container, 2 the pocket again; 3 the pocket, 4 the second weapon again.
pub const PERK_BASE: u32 = PRESETS_FIRST + 20;
/// `SKILL_BUILD_BASE + build`, build 1 to [`SKILL_BUILDS`]: the active loadout carries that
/// skill build (`skill-loadouts.md`).
pub const SKILL_BUILD_BASE: u32 = PRESETS_FIRST + 50;
/// The last start.
pub const PRESETS_LAST: u32 = PRESETS_FIRST + 99;
/// `SKILL_ICON_BASE + build × 1000 + skill`, build 1 to [`SKILL_BUILDS`]: the skill whose icon
/// names the build in the skills window (`skill-loadouts.md`); skill 0: none chosen (the build's
/// most-ranked skill shows). Past the presets' starts, below the lobby pick's, inside an `int`.
pub const SKILL_ICON_BASE: u32 = 2_090_100_000;
/// The last skill-icon start.
pub const SKILL_ICON_LAST: u32 = SKILL_ICON_BASE + (SKILL_BUILDS as u32 + 1) * 1000 - 1;
/// `QUICK_KEYS_BASE + kit × QUICK_KEYS_KIT + order`: the kit `kit` (0 to 2, as the list's
/// [`QUICK_KEYS`] row) gets the quick keys `order` ([`Order::code`]; `quick-slots.md`), answered
/// with the list. Above the faces, within an `int`.
pub const QUICK_KEYS_BASE: u32 = 2_098_000_000;
/// The orders' count: a kit's span of [`QUICK_KEYS_BASE`]'s starts (14^6).
pub const QUICK_KEYS_KIT: u32 = 7_529_536;
/// The first field of the header's name. P2: no count of slots left empty
/// (the owner's of 2026-10-23: a slot whose item is gone is just empty),
/// and the items the presets use.
pub const PRESETS_VERSION: &str = "P2";
/// The reason bit of the maintenance rule in the list's `<blocks>`: next
/// to the kit's (`session::v026g::rules::PlayBlock`, bits 1 to 16), set by
/// the lobby (`Core::entry_blocks`), not by the kit.
pub const BLOCK_MAINTENANCE: u8 = 32;

/// The first field of a row of the items the presets use.
pub const USES: &str = "U";
/// The first field of the row of the kits' perk slots.
pub const PERKS: &str = "K";
/// The first field of the row of the kits' quick keys.
pub const QUICK_KEYS: &str = "Q";
/// The first field of a row of a skill build's ranks.
pub const SKILL_BUILD: &str = "S";
/// The first field of a row of the ranks a skill build bought with armour sets' skill points.
pub const SET_RANKS: &str = "T";
/// The first field of the row of the active loadout's set skill points.
pub const SET_POINTS: &str = "P";

/// A loadout (a kit preset), 1 to [`PRESET_COUNT`]: what players call one and what its rename
/// names (`46 0D`, `item-names.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Loadout(u8);

impl Loadout {
    pub const ALL: [Loadout; PRESET_COUNT as usize] = [Loadout(1), Loadout(2), Loadout(3), Loadout(4), Loadout(5)];

    /// The loadout of a number, 1 to [`PRESET_COUNT`].
    pub fn from_number(number: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|loadout| u32::from(loadout.0) == number)
    }

    /// 1 to [`PRESET_COUNT`].
    pub fn number(self) -> u8 {
        self.0
    }

    /// 0 to [`PRESET_COUNT`] - 1.
    pub fn index(self) -> usize {
        usize::from(self.0 - 1)
    }
}

/// A presets request, by its start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetRequest {
    List,
    Choose { preset: u8 },
    /// The kit at `kit` (0 to 2) takes or declines `perk`'s slot.
    Perk {
        kit: u8,
        perk: SlotPerk,
        slot: PerkSlot,
    },
    /// The kit at `kit` (0 to 2) gets the quick keys `order`.
    QuickKeys { kit: u8, order: Order },
    /// The active loadout carries skill build `build`.
    SkillBuild { build: BuildId },
    /// Skill build `build` is named by `skill`'s icon; none: its most-ranked skill's.
    SkillIcon { build: BuildId, skill: Option<u16> },
}

impl PresetRequest {
    /// A perk switch's request as the list's header names it: `kit × 10 + perk × 2 + code`
    /// ([`PERK_BASE`]'s offset); none for another request.
    pub fn perk_request(self) -> Option<u8> {
        match self {
            PresetRequest::Perk { kit, perk, slot } => {
                Some(kit * 10 + perk.index() as u8 * 2 + slot.code())
            }
            _ => None,
        }
    }
}

/// The presets request a reserved start is, if it is one.
pub fn preset_request(start: u32) -> Option<PresetRequest> {
    let count = u32::from(PRESET_COUNT);
    let kits = limits::KITS as u32;
    match start {
        PRESETS_FIRST => Some(PresetRequest::List),
        _ if (PRESET_CHOOSE_BASE + 1..=PRESET_CHOOSE_BASE + count).contains(&start) => {
            Some(PresetRequest::Choose {
                preset: (start - PRESET_CHOOSE_BASE) as u8,
            })
        }
        _ if (QUICK_KEYS_BASE..QUICK_KEYS_BASE + QUICK_KEYS_KIT * kits).contains(&start) => {
            let offset = start - QUICK_KEYS_BASE;
            Some(PresetRequest::QuickKeys {
                kit: (offset / QUICK_KEYS_KIT) as u8,
                order: Order::of_code(offset % QUICK_KEYS_KIT)?,
            })
        }
        _ if (SKILL_ICON_BASE + 1000..=SKILL_ICON_LAST).contains(&start) => {
            let offset = start - SKILL_ICON_BASE;
            Some(PresetRequest::SkillIcon {
                build: BuildId::from_number(offset / 1000)?,
                skill: Some((offset % 1000) as u16).filter(|&skill| skill != 0),
            })
        }
        _ if (SKILL_BUILD_BASE + 1..=SKILL_BUILD_BASE + SKILL_BUILDS as u32).contains(&start) => {
            Some(PresetRequest::SkillBuild {
                build: BuildId::from_number(start - SKILL_BUILD_BASE)?,
            })
        }
        _ if (PERK_BASE..PERK_BASE + 10 * kits).contains(&start) => {
            let offset = start - PERK_BASE;
            let perk = *SlotPerk::ALL.get(((offset % 10).checked_sub(1)? / 2) as usize)?;
            let slot = PerkSlot::from_code(offset % 10 - perk.index() as u32 * 2)?;
            Some(PresetRequest::Perk {
                kit: (offset / 10) as u8,
                perk,
                slot,
            })
        }
        _ => None,
    }
}

/// What a request did, said in the list's header.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetDone {
    /// Only the list.
    Listed = 0,
    /// The preset asked for is the active one now.
    Chosen = 1,
    /// Nothing changed: the asker is in a match, or a kit rule refused.
    Refused = 2,
    /// The perk switch asked is made (or was so already); `preset` names the request
    /// ([`PresetRequest::perk_request`]), so the movie takes this list as that click's answer and
    /// no other.
    PerkSet = 3,
    /// The perk switch asked is refused (in a match, no such skill); `preset` names it.
    PerkRefused = 4,
    /// The quick keys asked are the kit's (or were so already); `preset` is the kit, 1 the first.
    QuickKeysSet = 5,
    /// The quick keys asked are refused (in a match, no such kit); `preset` is the kit.
    QuickKeysRefused = 6,
    /// The skill build asked is the active loadout's (or was so already); `preset` is the build.
    SkillBuildSet = 7,
    /// The skill build asked is refused (in a match or on its way); `preset` is the build.
    SkillBuildRefused = 8,
    /// The icon asked names the build (or did so already); `preset` is the build.
    SkillIconSet = 9,
    /// The icon asked is refused (no such skill, in a match); `preset` is the build.
    SkillIconRefused = 10,
}

/// One preset of the list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PresetRow {
    /// It holds something (the active one: the kits do).
    pub saved: bool,
    /// Its gear level, as a room's max level is checked; none: none of its
    /// kits can play.
    pub level: Option<u8>,
    /// The skill build its kits carry.
    pub build: BuildId,
}

/// A skill build in the list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BuildRow<'a> {
    /// The skill whose icon names it; none chosen: its most-ranked skill's (the movie's).
    pub icon: Option<u16>,
    /// Its ranks, `(skill id, points)`.
    pub ranks: &'a [(u16, u8)],
    /// The ranks it bought with armour sets' skill points (`set-skill-points.md`).
    pub set_ranks: &'a [(u16, u8)],
}

/// Skill points a set the active loadout's kits wear whole gives (`set-skill-points.md`): one a
/// tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetPool<'a> {
    /// The tree: its skills' branch.
    pub tree: u16,
    pub points: u8,
    /// The kits that wear such a set whole: bit `k` for the account's k-th kit.
    pub kits: u8,
    /// The localization key of the name of the first of those sets.
    pub set: &'a str,
    /// The modifiers atlas's cell of the tree's icon of skill points (`armour_sets::SkillPoints::icon`;
    /// none only in data the table check refuses: an empty field).
    pub icon: Option<u32>,
    /// The tree's skills the points do not buy (`set_skill_points::buyable`).
    pub excluded: &'a [u16],
}

/// Everything the list says ([`preset_list`]).
#[derive(Clone, Copy, Debug)]
pub struct PresetList<'a> {
    /// What the request did.
    pub done: PresetDone,
    /// The preset it was about; 0 for none.
    pub preset: u8,
    /// The active preset.
    pub active: u8,
    /// Why no room may be entered now, a set of bits.
    pub blocks: u8,
    /// To a planned maintenance; none: none planned.
    pub minutes: Option<u32>,
    /// Each preset, 1 first.
    pub rows: &'a [PresetRow],
    /// Each kit's id and its choice of each perk ([`SlotPerk::ALL`]), the account's kits in
    /// order; none: the account lacks that perk.
    /// has no such slot (the account lacks the skill).
    pub perks: &'a [(u32, [Option<PerkSlot>; SlotPerk::ALL.len()])],
    /// Each kit's id and its quick keys, the account's kits in order.
    pub quick_keys: &'a [(u32, Order)],
    /// Each skill build, build 1 first.
    pub builds: &'a [BuildRow<'a>],
    /// The set skill points of the active loadout's kits, a tree each.
    pub set_points: &'a [SetPool<'a>],
    /// The items the presets use, item ids rising.
    pub uses: &'a [PresetUse],
}

/// An item the presets use: its presets (bit `n - 1` for preset n) and the kits that hold it now
/// (bit `k` for the account's k-th kit, in the order of the `K` row; the kits are the active
/// preset's, so an item a kit holds has the active preset's bit).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PresetUse {
    pub item_id: u32,
    pub presets: u8,
    pub kits: u8,
}

impl PresetUse {
    /// Where the kits' bits start in an entry's number: past the presets'.
    const KITS_SHIFT: u32 = PRESET_COUNT as u32;

    /// An entry's number: the presets' bits, then the kits'. A movie that reads the presets'
    /// alone (bits 0 to 4) reads it as before.
    pub fn code(self) -> u8 {
        self.presets | self.kits << Self::KITS_SHIFT
    }
}

const _: () = assert!(PRESET_COUNT as usize + limits::KITS <= 8);

/// `91` at [`PRESETS_FIRST`]: the header
/// `P2;L;<done>;<preset>;<active>;<blocks>;<minutes>` (`done` a
/// [`PresetDone`], `preset` the one it was about, 0 for the list; `active`
/// the active preset; `blocks` why no room may be entered now, a set of
/// bits: the kit a match would take can not play
/// (`session::v026g::rules::PlayBlock`), [`BLOCK_MAINTENANCE`]; 0: none.
/// The rooms' entries' rule, by which the movie greys Play and Join and
/// lists the reasons in their tip. `minutes` to a planned maintenance, -1
/// for none: the tip's number, and the movie asks again while one is
/// planned), then a row a preset, 1 first:
/// `<preset>;<saved>;<level>;<build>` (`level` -1: none of its kits can play, or it
/// is empty; `build` the skill build its kits carry, 1 to [`SKILL_BUILDS`]), then the kits' perk slots, `K;<kit id>:<container>:<weapon>,...` (the kits in
/// order; each [`PerkSlot::code`] of [`SlotPerk::ALL`], 0 when the account lacks the perk; a movie
/// before it reads it as no preset), then the kits' quick keys, `Q;<kit id>:<order>,...` (each
/// [`Order::code`]; a movie before it reads it as no preset either), then each skill build's ranks,
/// `S;<build>;<icon>;<skill>.<points>,...` (`icon` the skill whose icon names it, 0: none chosen; a
/// build with no ranks `S;<build>;<icon>;`, a long one in several rows of its number, in order), the
/// ranks each build bought with sets' skill points, `T;<build>;<skill>.<points>,...` (none: no row),
/// the active loadout's set skill points, `P;<tree>:<points>:<kits>:<set>:<icon>:<skill> <skill>...,...`
/// (a tree each; `kits` the bits of the kits that wear such a set whole, the set's name key, the
/// points' icon, then the tree's skills the points do not buy; `set-skill-points.md`), then the items the presets use, `U;<item id>:<uses>,...`
/// (`uses` a [`PresetUse::code`]: bit `n - 1` for preset n, then bit `5 + k` for the account's
/// k-th kit that holds the item now), as many to a row as a name
/// holds, item ids rising. The lobby asks before a sale of one of them
/// (`presets.md`), and shows a kit change at once in the items' loadout marks: the active
/// preset's bit is the kits' (`lobby-prediction.md`). Rows past [`PRESETS_LAST`] are left out:
/// the server sells as ever, only the question is missing.
pub fn preset_list(list: &PresetList<'_>) -> Result<ServerMessage, WireError> {
    let names = list_names(list);
    let rows: Vec<(u32, Ranked)> = names
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            (
                PRESETS_FIRST + index as u32,
                Ranked {
                    name,
                    favourite: None,
                },
            )
        })
        .collect();
    let rows: Vec<(u32, &Ranked)> = rows.iter().map(|(place, row)| (*place, row)).collect();
    elo_rows(&rows)
}

/// `ranks` as rows that each start with `start`, `<skill>.<points>,...`, as many to a row as a name
/// holds; one row of `start` alone for none.
fn rank_rows(start: &str, ranks: &[(u16, u8)]) -> Vec<String> {
    let mut rows = Vec::new();
    let mut row = start.to_owned();
    for &(skill, points) in ranks {
        let entry = format!("{skill}.{points}");
        if row.len() > start.len() && row.len() + 1 + entry.len() > limits::NAME {
            rows.push(std::mem::replace(&mut row, start.to_owned()));
        }
        if row.len() > start.len() {
            row.push(',');
        }
        row.push_str(&entry);
    }
    rows.push(row);
    rows
}

fn list_names(list: &PresetList<'_>) -> Vec<String> {
    let minutes = list.minutes.map_or(-1, i64::from);
    let most = (PRESETS_LAST - PRESETS_FIRST + 1) as usize;
    let mut names = vec![format!(
        "{PRESETS_VERSION};L;{};{};{};{};{minutes}",
        list.done as u8, list.preset, list.active, list.blocks
    )];
    for (index, row) in list.rows.iter().take(usize::from(PRESET_COUNT)).enumerate() {
        let level = row.level.map_or(-1, i32::from);
        names.push(format!(
            "{};{};{level};{}",
            index + 1,
            u8::from(row.saved),
            row.build.number()
        ));
    }
    let perks: Vec<String> = list
        .perks
        .iter()
        .take(limits::KITS)
        .map(|(id, slots)| {
            let codes: Vec<String> = slots.iter().map(|slot| slot.map_or(0, PerkSlot::code).to_string()).collect();
            format!("{id}:{}", codes.join(":"))
        })
        .collect();
    names.push(format!("{PERKS};{}", perks.join(",")));
    let quick_keys: Vec<String> = list
        .quick_keys
        .iter()
        .take(limits::KITS)
        .map(|(id, order)| format!("{id}:{}", order.code()))
        .collect();
    names.push(format!("{QUICK_KEYS};{}", quick_keys.join(",")));
    for (build, row) in BuildId::ALL.into_iter().zip(list.builds) {
        let start = format!("{SKILL_BUILD};{};{};", build.number(), row.icon.unwrap_or(0));
        names.extend(rank_rows(&start, row.ranks));
        if !row.set_ranks.is_empty() {
            names.extend(rank_rows(&format!("{SET_RANKS};{};", build.number()), row.set_ranks));
        }
    }
    let pools: Vec<String> = list
        .set_points
        .iter()
        .map(|pool| {
            let excluded: Vec<String> = pool.excluded.iter().map(u16::to_string).collect();
            let icon = pool.icon.map_or_else(String::new, |icon| icon.to_string());
            format!("{}:{}:{}:{}:{icon}:{}", pool.tree, pool.points, pool.kits, pool.set, excluded.join(" "))
        })
        .collect();
    names.push(format!("{SET_POINTS};{}", pools.join(",")));
    let mut row = String::new();
    for used in list.uses {
        let entry = format!("{}:{}", used.item_id, used.code());
        if !row.is_empty() && row.len() + 1 + entry.len() > limits::NAME {
            names.push(std::mem::take(&mut row));
        }
        if row.is_empty() {
            row = format!("{USES};{entry}");
        } else {
            row.push(',');
            row.push_str(&entry);
        }
    }
    if !row.is_empty() {
        names.push(row);
    }
    names.truncate(most);
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn used(item_id: u32, presets: u8, kits: u8) -> PresetUse {
        PresetUse { item_id, presets, kits }
    }

    fn list<'a>(
        done: PresetDone,
        rows: &'a [PresetRow],
        perks: &'a [(u32, [Option<PerkSlot>; 2])],
        uses: &'a [PresetUse],
    ) -> PresetList<'a> {
        PresetList {
            done,
            preset: u8::from(done == PresetDone::Chosen),
            active: 1,
            blocks: 0,
            minutes: None,
            rows,
            perks,
            quick_keys: &[],
            builds: &[],
            set_points: &[],
            uses,
        }
    }

    #[test]
    fn every_start_is_one_request_inside_an_int_past_the_rooms() {
        const {
            assert!(PRESETS_FIRST > super::super::rooms::ROOMS_LAST);
            assert!(PRESETS_LAST <= i32::MAX as u32);
            assert!(PRESETS_LAST < super::super::REPLAY_START);
            assert!(PERK_BASE + 10 * limits::KITS as u32 <= PRESETS_LAST);
        }
        assert_eq!(preset_request(PRESETS_FIRST), Some(PresetRequest::List));
        assert_eq!(preset_request(PRESET_CHOOSE_BASE), None);
        assert_eq!(
            preset_request(PRESET_CHOOSE_BASE + 1),
            Some(PresetRequest::Choose { preset: 1 })
        );
        assert_eq!(
            preset_request(PRESET_CHOOSE_BASE + 5),
            Some(PresetRequest::Choose { preset: 5 })
        );
        assert_eq!(preset_request(PRESET_CHOOSE_BASE + 6), None);
        assert_eq!(preset_request(PRESETS_FIRST + 1), None);
        assert_eq!(
            preset_request(PERK_BASE + 2),
            Some(PresetRequest::Perk {
                kit: 0,
                perk: SlotPerk::ArtifactContainer,
                slot: PerkSlot::Declined
            })
        );
        assert_eq!(
            preset_request(PERK_BASE + 21),
            Some(PresetRequest::Perk {
                kit: 2,
                perk: SlotPerk::ArtifactContainer,
                slot: PerkSlot::Taken
            })
        );
        assert_eq!(
            preset_request(PERK_BASE + 14),
            Some(PresetRequest::Perk {
                kit: 1,
                perk: SlotPerk::WeaponPocket,
                slot: PerkSlot::Declined
            })
        );
        // The list answering a switch names it as it was asked.
        for offset in [1, 4, 12, 21, 24] {
            let request = preset_request(PERK_BASE + offset).unwrap();
            assert_eq!(request.perk_request(), Some(offset as u8));
        }
        assert_eq!(PresetRequest::List.perk_request(), None);
        assert_eq!(preset_request(PERK_BASE), None);
        assert_eq!(preset_request(PERK_BASE + 15), None);
        assert_eq!(preset_request(PERK_BASE + 29), None);
    }

    #[test]
    fn the_list_says_each_preset_the_active_one_and_what_was_done() {
        let rows = [
            PresetRow {
                saved: true,
                level: Some(7),
                build: BuildId::ALL[2],
            },
            PresetRow::default(),
            PresetRow {
                saved: true,
                level: None,
                build: BuildId::FIRST,
            },
            PresetRow::default(),
            PresetRow::default(),
        ];
        let (taken, declined) = (Some(PerkSlot::Taken), Some(PerkSlot::Declined));
        let perks = [(1, [taken, None]), (2, [declined, taken]), (7, [taken, declined])];
        assert_eq!(
            list_names(&list(PresetDone::Chosen, &rows, &perks, &[used(12, 1, 0b101), used(40, 5, 0)])),
            [
                "P2;L;1;1;1;0;-1",
                "1;1;7;3",
                "2;0;-1;1",
                "3;1;-1;1",
                "4;0;-1;1",
                "5;0;-1;1",
                "K;1:1:0,2:2:1,7:1:2",
                "Q;",
                "P;",
                "U;12:161,40:5"
            ]
        );
        let without = [(1, [None; 2]), (2, [None; 2]), (3, [None; 2])];
        assert_eq!(
            list_names(&list(PresetDone::Listed, &rows, &without, &[]))[6],
            "K;1:0:0,2:0:0,3:0:0"
        );
        assert!(preset_list(&list(PresetDone::Listed, &rows, &without, &[])).is_ok());
    }

    #[test]
    fn a_skill_build_is_asked_by_its_number_and_listed_rank_by_rank() {
        const {
            assert!(SKILL_BUILD_BASE >= PERK_BASE + 10 * limits::KITS as u32);
            assert!(SKILL_BUILD_BASE + SKILL_BUILDS as u32 <= PRESETS_LAST);
        }
        assert_eq!(preset_request(SKILL_BUILD_BASE), None);
        for build in BuildId::ALL {
            assert_eq!(
                preset_request(SKILL_BUILD_BASE + u32::from(build.number())),
                Some(PresetRequest::SkillBuild { build })
            );
        }
        assert_eq!(preset_request(SKILL_BUILD_BASE + 6), None);
        // The icon naming a build: skill 0 is none chosen.
        const {
            assert!(SKILL_ICON_BASE > PRESETS_LAST);
            assert!(SKILL_ICON_LAST < super::super::lobby_pick::LOBBY_PICK_BASE);
        }
        assert_eq!(
            preset_request(SKILL_ICON_BASE + 2000 + 209),
            Some(PresetRequest::SkillIcon { build: BuildId::ALL[1], skill: Some(209) })
        );
        assert_eq!(
            preset_request(SKILL_ICON_BASE + 5000),
            Some(PresetRequest::SkillIcon { build: BuildId::ALL[4], skill: None })
        );
        assert_eq!(preset_request(SKILL_ICON_BASE + 999), None);
        assert_eq!(preset_request(SKILL_ICON_BASE + 6000), None);

        // Build 1 short, build 2 empty, build 3 long enough for two rows.
        let long: Vec<(u16, u8)> = (0..14).map(|n| (301 + n, (n % 5 + 1) as u8)).collect();
        let ranks: [&[(u16, u8)]; 5] = [&[(101, 5), (203, 2)], &[], &long, &[], &[(501, 1)]];
        let mut builds = ranks.map(|ranks| BuildRow { icon: None, ranks, set_ranks: &[] });
        builds[4].icon = Some(501);
        let rows = [PresetRow::default(); 5];
        let uses = [used(9, 1, 0)];
        let mut list = list(PresetDone::Listed, &rows, &[], &uses);
        list.builds = &builds;
        let names = list_names(&list);
        let rows: Vec<&str> = names.iter().map(String::as_str).filter(|name| name.starts_with("S;")).collect();
        assert_eq!(rows[0], "S;1;0;101.5,203.2");
        assert_eq!(rows[1], "S;2;0;");
        assert!(rows[2].starts_with("S;3;0;301.1,302.2,") && rows[3].starts_with("S;3;0;"));
        assert_eq!(&rows[4..], ["S;4;0;", "S;5;501;501.1"]);
        assert!(names.iter().all(|name| name.len() <= limits::NAME));
        let third: Vec<String> = rows[2..4]
            .iter()
            .flat_map(|row| row["S;3;0;".len()..].split(','))
            .map(str::to_owned)
            .collect();
        let expected: Vec<String> = long.iter().map(|(id, points)| format!("{id}.{points}")).collect();
        assert_eq!(third, expected);
        // The builds before the items the presets use.
        assert_eq!(names.last().unwrap(), "U;9:1");
    }

    /// The items of five full presets: rows of at most a name each, every
    /// item once, and never a place past the presets' last.
    #[test]
    fn the_items_the_presets_use_fill_rows_of_a_name_each() {
        let uses: Vec<PresetUse> = (0..345).map(|n| used(1_000_000 + n, 31, 0b111)).collect();
        let names = list_names(&list(
            PresetDone::Listed,
            &[PresetRow::default(); 5],
            &[(1, [None; 2]), (2, [None; 2]), (3, [None; 2])],
            &uses,
        ));
        assert!(names.len() <= (PRESETS_LAST - PRESETS_FIRST + 1) as usize);
        assert!(names.iter().all(|name| name.len() <= limits::NAME));
        let listed: Vec<&str> = names[8..]
            .iter()
            .flat_map(|name| name.strip_prefix("U;").unwrap().split(','))
            .collect();
        assert_eq!(listed.len(), uses.len());
        assert_eq!(listed[0], "1000000:255");
        assert_eq!(listed[344], "1000344:255");
    }
}
