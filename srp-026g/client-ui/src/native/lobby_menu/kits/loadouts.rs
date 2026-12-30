//! `P2;L;...`: the account's loadouts, why no match may be entered, and the
//! skill builds. The server's writer is `lobby/presets.rs`, `preset_list`.
use super::super::ids::{BranchId, Grade, ItemId, KitId, SkillId};
use super::super::player_info::message::ranks;
use super::super::ranking::Row;
use super::super::wire::{Line, digits};
use std::num::NonZeroU32;
use ui_model::{Fault, Reply, kit::Index};

macro_rules! of_five {
    ($($(#[$doc:meta])* $name:ident)+) => {
        $(
            $(#[$doc])*
            #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
            pub(crate) struct $name(u8);

            impl $name {
                pub const ALL: [Self; 5] = [Self(1), Self(2), Self(3), Self(4), Self(5)];

                pub fn numbered(number: u32) -> Option<Self> {
                    Self::ALL
                        .into_iter()
                        .find(|own| u32::from(own.0) == number)
                }

                /// 1 to 5.
                pub fn number(self) -> u8 {
                    self.0
                }

                /// Its place in a list of the five.
                pub fn index(self) -> usize {
                    usize::from(self.0 - 1)
                }
            }
        )+
    };
}

of_five! {
    /// Three kits kept together.
    Loadout
    /// The ranks a loadout's kits carry.
    Build
}

/// A skill that gives a kit a slot, which the player may decline.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SlotPerk {
    /// A pocket becomes a container.
    ArtefactContainer,
    /// The second weapon's slot becomes a pocket.
    DeepPockets,
}

impl SlotPerk {
    pub fn index(self) -> u32 {
        match self {
            Self::ArtefactContainer => 0,
            Self::DeepPockets => 1,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Choice {
    Taken,
    Declined,
}

impl Choice {
    pub fn code(self) -> u32 {
        match self {
            Self::Taken => 1,
            Self::Declined => 2,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct PerkSwitch {
    pub kit: Index,
    pub perk: SlotPerk,
    pub choice: Choice,
}

impl PerkSwitch {
    /// Its number in the request and in the answer: the kit's ten, then
    /// 1 and 2 for the container, 3 and 4 for the pocket.
    pub fn code(self) -> u32 {
        self.kit as u32 * 10 + self.perk.index() * 2 + self.choice.code()
    }

    fn of_code(code: u32) -> Option<Self> {
        let (perk, choice) = match code % 10 {
            1 => (SlotPerk::ArtefactContainer, Choice::Taken),
            2 => (SlotPerk::ArtefactContainer, Choice::Declined),
            3 => (SlotPerk::DeepPockets, Choice::Taken),
            4 => (SlotPerk::DeepPockets, Choice::Declined),
            _ => return None,
        };
        Some(Self {
            kit: Index::parse((code / 10) as i32)?,
            perk,
            choice,
        })
    }
}

/// What was asked of the loadouts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Asked {
    Choose(Loadout),
    Perk(PerkSwitch),
    QuickKeys(Index),
    Build(Build),
    Icon(Build),
}

/// The list answers every request, and says whether it was done.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Answer {
    pub asked: Asked,
    pub done: bool,
}

/// Why no room may be entered now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Block {
    Locked,
    SharedSlot,
    PocketTwice,
    Ammunition,
    Weapon,
    Maintenance,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) struct Blocks(u8);

impl Blocks {
    const BITS: [(u8, Block); 6] = [
        (1, Block::Locked),
        (2, Block::SharedSlot),
        (4, Block::PocketTwice),
        (8, Block::Ammunition),
        (16, Block::Weapon),
        (32, Block::Maintenance),
    ];

    fn of_bits(bits: u8) -> Option<Self> {
        (bits < 64).then_some(Self(bits))
    }

    pub fn iter(self) -> impl Iterator<Item = Block> {
        Self::BITS
            .into_iter()
            .filter(move |(bit, _)| self.0 & bit != 0)
            .map(|(_, block)| block)
    }

    pub fn none(self) -> bool {
        self.0 == 0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Saved {
    pub loadout: Loadout,
    /// It holds something.
    pub filled: bool,
    /// `None` when none of its kits can play.
    pub grade: Option<Grade>,
    pub build: Build,
}

/// A kit's slots that are up to a skill, `None` without the skill.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct KitPerks {
    pub kit: KitId,
    pub container: Option<Choice>,
    pub pocket: Option<Choice>,
}

/// Which places the six quick keys use, as the `quick-order` crate packs it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct QuickKeys(u32);

impl QuickKeys {
    /// Six digits of fourteen.
    pub const COUNT: u32 = 14u32.pow(6);

    pub fn of_code(code: u32) -> Option<Self> {
        (code < Self::COUNT).then_some(Self(code))
    }

    pub fn code(self) -> u32 {
        self.0
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct BuildRanks {
    pub build: Build,
    /// The skill whose icon names it, when one was chosen.
    pub icon: Option<SkillId>,
    pub ranks: Vec<(SkillId, u8)>,
    /// The ranks bought with the points armour sets give.
    pub set_ranks: Vec<(SkillId, u8)>,
}

/// Points an armour set worn whole gives to a tree.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct SetPoints {
    pub branch: BranchId,
    pub points: u8,
    /// A bit for each of the kits that wear it, in the order of `perks`.
    pub kits: u8,
    /// The set's name, a text's key.
    pub set: String,
}

/// An item the loadouts use.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Use {
    pub item: ItemId,
    uses: u8,
}

impl Use {
    pub fn by(self, loadout: Loadout) -> bool {
        self.uses & 1 << (loadout.0 - 1) != 0
    }

    /// The kit holds it now.
    pub fn held(self, kit: Index) -> bool {
        self.uses & 1 << (Loadout::ALL.len() + kit as usize) != 0
    }
}

/// Of the five loadouts and the five builds there is always one each: the
/// server writes a row for an empty one too.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Loadouts {
    /// `None` when only the list was asked.
    pub answer: Option<Answer>,
    pub active: Loadout,
    pub blocks: Blocks,
    /// Minutes to a planned maintenance.
    pub maintenance: Option<u32>,
    pub saved: [Saved; 5],
    pub perks: Vec<KitPerks>,
    pub quick_keys: Vec<(KitId, QuickKeys)>,
    pub builds: [BuildRanks; 5],
    pub set_points: Vec<SetPoints>,
    pub uses: Vec<Use>,
}

/// The server writes -1 for none here.
fn or_none<T: std::str::FromStr>(text: &str) -> Reply<Option<T>> {
    if text == "-1" {
        Ok(None)
    } else {
        digits(text).map(Some)
    }
}

/// Entries of a row, `,` between them. A row may be empty.
fn entries<'a, T>(text: &'a str, read: impl FnMut(&'a str) -> Reply<T>) -> Reply<Vec<T>> {
    text.split(',')
        .filter(|entry| !entry.is_empty())
        .map(read)
        .collect()
}

fn answer(code: u8, about: u32) -> Reply<Option<Answer>> {
    let loadout = || Loadout::numbered(about).map(Asked::Choose);
    let kit = || {
        let index = i32::try_from(about).ok()?.checked_sub(1)?;
        Index::parse(index).map(Asked::QuickKeys)
    };
    let perk = || PerkSwitch::of_code(about).map(Asked::Perk);
    let build = || Build::numbered(about);
    let (asked, done) = match code {
        0 => return Ok(None),
        1 => (loadout(), true),
        2 => (loadout(), false),
        3 => (perk(), true),
        4 => (perk(), false),
        5 => (kit(), true),
        6 => (kit(), false),
        7 => (build().map(Asked::Build), true),
        8 => (build().map(Asked::Build), false),
        9 => (build().map(Asked::Icon), true),
        10 => (build().map(Asked::Icon), false),
        _ => (None, false),
    };
    let asked = asked.ok_or(Fault::Argument)?;
    Ok(Some(Answer { asked, done }))
}

impl Loadouts {
    pub fn answer(head: &str, rows: &[Row]) -> Reply<Self> {
        let mut line = Line::after(head, "P2")?;
        if line.word()? != "L" {
            return Err(Fault::Argument);
        }
        let mut list = Self {
            answer: answer(line.number()?, line.number()?)?,
            active: Loadout::numbered(line.number()?).ok_or(Fault::Argument)?,
            blocks: Blocks::of_bits(line.number()?).ok_or(Fault::Argument)?,
            // Left out by the shortest header, of none planned.
            maintenance: line.more().map(or_none).transpose()?.flatten(),
            saved: Loadout::ALL.map(Saved::empty),
            perks: Vec::new(),
            quick_keys: Vec::new(),
            builds: Build::ALL.map(BuildRanks::empty),
            set_points: Vec::new(),
            uses: Vec::new(),
        };
        line.end()?;
        for row in rows {
            list.row(&row.line)?;
        }
        Ok(list)
    }

    fn row(&mut self, text: &str) -> Reply<()> {
        let (kind, rest) = text.split_once(';').ok_or(Fault::Argument)?;
        match kind {
            "K" => self.perks = entries(rest, KitPerks::read)?,
            "Q" => {
                self.quick_keys = entries(rest, |entry| {
                    let (kit, code) = entry.split_once(':').ok_or(Fault::Argument)?;
                    let keys = QuickKeys::of_code(digits(code)?).ok_or(Fault::Argument)?;
                    Ok((KitId(digits(kit)?), keys))
                })?;
            }
            "S" => self.build(rest)?,
            "T" => {
                let (build, ranks_) = rest.split_once(';').ok_or(Fault::Argument)?;
                let build = Build::numbered(digits(build)?).ok_or(Fault::Argument)?;
                let more = entries(ranks_, ranks)?;
                self.builds[build.index()].set_ranks.extend(more);
            }
            "P" => self.set_points.push(SetPoints::read(rest)?),
            "U" => self.uses.extend(entries(rest, |entry| {
                let (item, uses) = entry.split_once(':').ok_or(Fault::Argument)?;
                let item = NonZeroU32::new(digits(item)?).ok_or(Fault::Argument)?;
                Ok(Use {
                    item: ItemId(item),
                    uses: digits(uses)?,
                })
            })?),
            _ => {
                let saved = Saved::read(text)?;
                self.saved[saved.loadout.index()] = saved;
            }
        }
        Ok(())
    }

    /// A build of many ranks takes several rows.
    fn build(&mut self, rest: &str) -> Reply<()> {
        let mut line = Line::of(rest);
        let build = Build::numbered(line.number()?).ok_or(Fault::Argument)?;
        let row = &mut self.builds[build.index()];
        row.icon = Some(line.number()?)
            .filter(|&skill| skill != 0)
            .map(SkillId);
        row.ranks.extend(entries(line.word()?, ranks)?);
        line.end()
    }

    /// The build of the loadout worn.
    pub fn worn(&self) -> Build {
        self.saved[self.active.index()].build
    }
}

impl BuildRanks {
    fn empty(build: Build) -> Self {
        Self {
            build,
            icon: None,
            ranks: Vec::new(),
            set_ranks: Vec::new(),
        }
    }
}

impl Saved {
    fn empty(loadout: Loadout) -> Self {
        Self {
            loadout,
            filled: false,
            grade: None,
            build: Build(1),
        }
    }

    fn read(text: &str) -> Reply<Self> {
        let mut line = Line::of(text);
        let saved = Self {
            loadout: Loadout::numbered(line.number()?).ok_or(Fault::Argument)?,
            filled: match line.word()? {
                "0" => false,
                "1" => true,
                _ => return Err(Fault::Argument),
            },
            grade: or_none(line.word()?)?.map(Grade::new),
            build: Build::numbered(line.number()?).ok_or(Fault::Argument)?,
        };
        line.end()?;
        Ok(saved)
    }
}

impl KitPerks {
    /// `<kit>:<container>:<pocket>`.
    fn read(entry: &str) -> Reply<Self> {
        let choice = |code| match code {
            "0" => Ok(None),
            "1" => Ok(Some(Choice::Taken)),
            "2" => Ok(Some(Choice::Declined)),
            _ => Err(Fault::Argument),
        };
        match entry.split(':').collect::<Vec<_>>()[..] {
            [kit, container, pocket] => Ok(Self {
                kit: KitId(digits(kit)?),
                container: choice(container)?,
                pocket: choice(pocket)?,
            }),
            _ => Err(Fault::Argument),
        }
    }
}

impl SetPoints {
    fn read(rest: &str) -> Reply<Self> {
        match rest.splitn(4, ':').collect::<Vec<_>>()[..] {
            [tree, points, kits, set] => Ok(Self {
                // A skill's hundreds: from 1, where the game counts from 0.
                branch: digits::<u32>(tree)?
                    .checked_sub(1)
                    .map(BranchId)
                    .ok_or(Fault::Argument)?,
                points: digits(points)?,
                kits: digits(kits)?,
                set: set.to_owned(),
            }),
            _ => Err(Fault::Argument),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::ids::tests::item;
    use super::*;

    fn read(names: &[&str]) -> Reply<Loadouts> {
        let rows: Vec<_> = names[1..].iter().map(|&line| Row::line(0, line)).collect();
        Loadouts::answer(names[0], &rows)
    }

    /// The list of the server's own test, `lobby/presets.rs`.
    const LIST: [&str; 9] = [
        "P2;L;1;1;1;0;-1",
        "1;1;7;3",
        "2;0;-1;1",
        "3;1;-1;1",
        "4;0;-1;1",
        "5;0;-1;1",
        "K;1:1:0,2:2:1,7:1:2",
        "Q;",
        "U;12:161,40:5",
    ];

    #[test]
    fn the_servers_list_is_read_whole() {
        let list = read(&LIST).unwrap();
        let first = Loadout::numbered(1).unwrap();
        assert_eq!(
            list.answer,
            Some(Answer {
                asked: Asked::Choose(first),
                done: true
            })
        );
        assert_eq!((list.active, list.maintenance), (first, None));
        assert_eq!(list.worn().number(), 3);
        assert!(list.blocks.none());
        assert_eq!(list.saved[0].grade, Some(Grade::new(7)));
        assert_eq!(list.saved[1].grade, None);
        assert_eq!(
            list.perks[1],
            KitPerks {
                kit: KitId(2),
                container: Some(Choice::Declined),
                pocket: Some(Choice::Taken),
            }
        );
        assert_eq!(list.quick_keys, []);
        // 161: loadout 1, and the first and third kit.
        let used = list.uses[0];
        assert_eq!(used.item, item(12));
        assert!(used.by(first) && !used.by(Loadout::numbered(2).unwrap()));
        assert!(used.held(Index::First) && !used.held(Index::Second) && used.held(Index::Third));
    }

    #[test]
    fn a_builds_ranks_go_over_several_rows() {
        let list = read(&[
            "P2;L;0;0;2;0;-1",
            "S;1;0;101.5,203.2",
            "S;2;0;",
            "S;3;301;301.1,302.2",
            "S;3;301;303.4",
            "T;3;301.1",
            "P;3:5:1:st_srp_set_pathfinder",
        ])
        .unwrap();
        assert_eq!(list.builds[0].ranks, [(SkillId(101), 5), (SkillId(203), 2)]);
        assert_eq!((list.builds[1].icon, list.builds[1].ranks.len()), (None, 0));
        assert_eq!(list.builds[2].icon, Some(SkillId(301)));
        assert_eq!(list.builds[2].ranks.len(), 3);
        assert_eq!(list.builds[2].set_ranks, [(SkillId(301), 1)]);
        assert_eq!(list.builds[4].ranks, []);
        assert_eq!(
            list.set_points,
            [SetPoints {
                branch: BranchId(2),
                points: 5,
                kits: 1,
                set: "st_srp_set_pathfinder".to_owned(),
            }]
        );
    }

    #[test]
    fn the_header_says_what_was_asked() {
        let answer = |head: &str| read(&[head]).map(|list| list.answer);
        let asked = |asked, done| Ok(Some(Answer { asked, done }));
        // The one of `lobby_rooms`, without the minutes.
        assert_eq!(answer("P2;L;0;0;1;0"), Ok(None));
        let switch = PerkSwitch {
            kit: Index::Second,
            perk: SlotPerk::DeepPockets,
            choice: Choice::Declined,
        };
        assert_eq!(switch.code(), 14);
        assert_eq!(
            answer("P2;L;4;14;1;0;-1"),
            asked(Asked::Perk(switch), false)
        );
        assert_eq!(
            answer("P2;L;5;3;1;0;-1"),
            asked(Asked::QuickKeys(Index::Third), true)
        );
        assert_eq!(
            answer("P2;L;10;5;1;0;-1"),
            asked(Asked::Icon(Build(5)), false)
        );
        for bad in [
            "P2;L;11;1;1;0;-1",
            "P2;L;1;6;1;0;-1",
            "P2;L;5;0;1;0;-1",
            "P2;L;3;15;1;0;-1",
            "P2;L;0;0;0;0;-1",
            "P2;L;0;0;1;64;-1",
            "P2;L;0;0;1;0;-2",
            "P2;L;0;0;1;0;-1;0",
            "P1;L;0;0;1;0;-1",
            "P2;X;0;0;1;0;-1",
        ] {
            assert_eq!(answer(bad), Err(Fault::Argument), "{bad}");
        }
    }

    #[test]
    fn the_blocks_are_named() {
        let list = read(&["P2;L;0;0;1;40;12"]).unwrap();
        assert_eq!(
            list.blocks.iter().collect::<Vec<_>>(),
            [Block::Ammunition, Block::Maintenance]
        );
        assert_eq!(list.maintenance, Some(12));
    }

    #[test]
    fn a_row_of_no_known_kind_is_refused() {
        for bad in [
            "X;1",
            "6;1;7;3",
            "1;2;7;3",
            "K;1:3:0",
            "Q;1:7529536",
            "U;0:1",
            "S;6;0;",
            "T;6;101.1",
            "P;0:5:1:st_srp_set_pathfinder",
            "",
        ] {
            assert!(read(&["P2;L;0;0;1;0;-1", bad]).is_err(), "{bad}");
        }
    }
}
