//! What the dictionary says of an item, by its kind.
use super::super::ids::{DictId, EquipmentLevel, Grade, PropertyId, Rarity, Silver};
use super::super::item::{self, Property};
use super::super::wire::{Fields, int, list, nonzero, some_text, uint};
use super::attachment::Attachment;
use super::category::{Caliber, Category, Group, Gun, Piece, Supply};
use crate::Value;
use std::num::NonZeroU32;
use ui_model::{Fault, Reply};

/// A cell of an icon sheet, both from 1.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct IconCell {
    pub row: NonZeroU32,
    pub column: NonZeroU32,
}

impl IconCell {
    /// The built-in sights have none: row and column 0.
    pub fn or_none(row: &Fields<'_>) -> Reply<Option<Self>> {
        let side = |name| row.read(name, nonzero);
        match (side("icon_row")?, side("icon_column")?) {
            (Some(row), Some(column)) => Ok(Some(Self { row, column })),
            (None, None) => Ok(None),
            _ => Err(Fault::Argument),
        }
    }
}

/// What may be put on a piece or a weapon.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Looks {
    /// Any camouflage. An item without this may still have some of its own.
    pub camouflage: bool,
    pub decals: bool,
}

impl Looks {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            camouflage: row.flag("camo_available")?,
            decals: row.read("decal_available", int)? != 0,
        })
    }
}

/// What one of a supply takes of a pocket.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PocketShare {
    Unit,
    /// The RGD-5.
    TwoUnits,
    /// All of it, however large: a booster.
    Whole,
}

/// The item's `parameters/pocket_units`, which the game gives only as a
/// value of its card.
const POCKET_UNITS: PropertyId = PropertyId(166);

/// A weapon's own change of the movement speed, sent among its values.
const MOVEMENT: PropertyId = PropertyId(105);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Voucher {
    Rename,
    /// Turns one more card of the results.
    DropCard,
    Repair,
    Premium,
}

impl Voucher {
    fn read(value: &Value) -> Reply<Self> {
        match uint(value)? {
            0 => Ok(Self::Rename),
            1 => Ok(Self::DropCard),
            2 => Ok(Self::Repair),
            3 => Ok(Self::Premium),
            _ => Err(Fault::Argument),
        }
    }
}

/// An item's kind with what only that kind has. Which members the game
/// writes goes by the category alone, 0x2869BB to 0x286CE3.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Kind {
    Outfit {
        piece: Piece,
        /// Other pieces' slots it fills: a suit the back's and the legs'.
        covers: Vec<Piece>,
        looks: Looks,
    },
    Weapon {
        gun: Gun,
        two_handed: bool,
        looks: Looks,
        /// Its own change of the speed, a share of it. The card shows it as
        /// a bonus, so it is not among the values.
        movement: Option<f64>,
    },
    Round {
        caliber: Caliber,
        clip: NonZeroU32,
        /// Ammunition bags a clip takes.
        bags: NonZeroU32,
    },
    Supply {
        supply: Supply,
        share: PocketShare,
    },
    Artefact,
    Attachment(Attachment),
    Camouflage,
    Decal,
    Voucher(Voucher),
    Silver,
    Gold,
}

impl Kind {
    /// Of the item `dict` with its `icon` and card's `values`.
    fn read(
        row: &Fields<'_>,
        dict: DictId,
        icon: Option<IconCell>,
        values: &[Property],
    ) -> Reply<Self> {
        let some = |name| row.read(name, nonzero)?.ok_or(Fault::Argument);
        let value = |id| values.iter().find(|value| value.id == id).map(|v| v.value);
        Ok(match row.read("category", Category::read)? {
            Category::Outfit(piece) => Self::Outfit {
                piece,
                covers: row.read("additional_slots", |slots| list(slots, Piece::read))?,
                looks: Looks::read(row)?,
            },
            Category::Weapon(gun) => Self::Weapon {
                gun,
                two_handed: row.flag("double_handed")?,
                looks: Looks::read(row)?,
                movement: value(MOVEMENT).filter(|&share| share != 0.),
            },
            Category::Round(caliber) => Self::Round {
                caliber,
                clip: some("clip_size")?,
                bags: some("required_bags")?,
            },
            Category::Supply(supply) => Self::Supply {
                supply,
                share: match (row.flag("fills_whole_pocket")?, value(POCKET_UNITS)) {
                    (true, _) => PocketShare::Whole,
                    (false, Some(2.)) => PocketShare::TwoUnits,
                    (false, _) => PocketShare::Unit,
                },
            },
            Category::Artefact => Self::Artefact,
            Category::Attachment => Self::Attachment(Attachment::of(dict, icon)),
            Category::Camouflage => Self::Camouflage,
            Category::Decal => Self::Decal,
            Category::Voucher => Self::Voucher(row.read("voucher_type", Voucher::read)?),
            Category::Silver => Self::Silver,
            Category::Gold => Self::Gold,
        })
    }
}

/// A bonus every item of the entry has.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Innate {
    pub name: String,
    pub icon: u32,
    pub properties: Vec<Property>,
}

/// An entry of the dictionary, `fill_items_dictionary_impl`, 0x286410.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Entry {
    pub dict: DictId,
    pub name: String,
    pub description: Option<String>,
    pub icon: Option<IconCell>,
    pub grade: Grade,
    pub cost: Silver,
    /// Kilograms, a round's by the clip.
    pub weight: f64,
    pub rarity: Rarity,
    pub kind: Kind,
    /// The card's values.
    pub values: Vec<Property>,
    pub innate: Vec<Innate>,
}

impl Entry {
    pub fn read(row: &Fields<'_>) -> Reply<Self> {
        let mut values = row.rows("item_properties", Property::read)?;
        let dict = row.read("dictId", DictId::read)?;
        let icon = IconCell::or_none(row)?;
        let kind = Kind::read(row, dict, icon, &values)?;
        if let Kind::Weapon { .. } = kind {
            values.retain(|value| value.id != MOVEMENT);
        }
        let entry = Self {
            dict,
            name: row.text("name")?,
            description: row.read("descr", some_text)?,
            icon,
            grade: row.read("level", Grade::read)?,
            cost: Silver(row.uint("cost")?),
            weight: row.number("weight")?,
            rarity: item::rarity(row)?,
            kind,
            values,
            innate: row.rows("modifiers", |innate| {
                Ok(Innate {
                    name: innate.text("name")?,
                    icon: innate.uint("icon")?,
                    properties: innate.rows("props", Property::read)?,
                })
            })?,
        };
        // The dictionary flags each item, and says no more than its kind.
        if row.flag("is_stack")? == entry.stacks() {
            Ok(entry)
        } else {
            Err(Fault::Argument)
        }
    }

    pub fn category(&self) -> Category {
        match self.kind {
            Kind::Outfit { piece, .. } => Category::Outfit(piece),
            Kind::Weapon { gun, .. } => Category::Weapon(gun),
            Kind::Round { caliber, .. } => Category::Round(caliber),
            Kind::Supply { supply, .. } => Category::Supply(supply),
            Kind::Artefact => Category::Artefact,
            Kind::Attachment(_) => Category::Attachment,
            Kind::Camouflage => Category::Camouflage,
            Kind::Decal => Category::Decal,
            Kind::Voucher(_) => Category::Voucher,
            Kind::Silver => Category::Silver,
            Kind::Gold => Category::Gold,
        }
    }

    pub fn group(&self) -> Group {
        self.category().group()
    }

    /// `None` for what is no equipment.
    pub fn equipment_level(&self) -> Option<EquipmentLevel> {
        (self.group() != Group::Upgrades).then(|| self.grade.equipment_level())
    }

    /// Whether an owned one is so many units, or one thing in a condition.
    pub fn stacks(&self) -> bool {
        match self.kind {
            Kind::Round { .. }
            | Kind::Supply { .. }
            | Kind::Artefact
            | Kind::Voucher(_)
            | Kind::Silver
            | Kind::Gold => true,
            Kind::Outfit { .. }
            | Kind::Weapon { .. }
            | Kind::Attachment(_)
            | Kind::Camouflage
            | Kind::Decal => false,
        }
    }

    /// Units bought and moved at once: a round's clip.
    pub fn step(&self) -> NonZeroU32 {
        match self.kind {
            Kind::Round { clip, .. } => clip,
            _ => NonZeroU32::MIN,
        }
    }

    /// Places for a decal: two, and one on a helmet.
    pub fn decal_places(&self) -> u8 {
        match &self.kind {
            Kind::Outfit { looks, .. } | Kind::Weapon { looks, .. } if !looks.decals => 0,
            Kind::Outfit {
                piece: Piece::Helmet,
                ..
            } => 1,
            Kind::Outfit { .. } | Kind::Weapon { .. } => 2,
            _ => 0,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::super::ids::tests::dict;
    use super::super::super::wire::tests::{object, with};
    use super::*;

    fn property(id: u32, value: &str) -> Value {
        object([("prop_id", id.into()), ("prop_value", value.into())])
    }

    pub(crate) fn more<const N: usize>(row: Value, members: [(&str, Value); N]) -> Value {
        members
            .into_iter()
            .fold(row, |row, (name, value)| with(&row, name, Some(value)))
    }

    /// What the game writes for every item.
    pub(crate) fn row(dict: u32, category: u32, [line, column]: [u32; 2]) -> Value {
        object([
            ("dictId", dict.into()),
            ("name", format!("Item {dict}").into()),
            ("descr", "".into()),
            ("icon_row", line.into()),
            ("icon_column", column.into()),
            ("category", category.into()),
            ("level", 3u32.into()),
            ("match_making_level", 3u32.into()),
            ("cost", 50u32.into()),
            ("weight", 0.5.into()),
            ("is_stack", false.into()),
            ("is_premium", false.into()),
            ("repair_cost_ratio", 0.1.into()),
            ("rarity_level", 0u32.into()),
            ("item_properties", Value::List(vec![property(15, "0.5")])),
            ("modifiers", Value::List(vec![])),
            ("camo_available", false.into()),
            ("decal_available", 0.into()),
            ("additional_slots", Value::List(vec![])),
        ])
    }

    /// The live dictionary's AK-74M, but with a movement.
    pub(crate) fn rifle() -> Value {
        let values = [(1, "51"), (133, "0.225"), (105, "-0.05")];
        more(
            row(3, 8, [10, 2]),
            [
                ("level", 10u32.into()),
                ("cost", 47_500u32.into()),
                ("double_handed", true.into()),
                ("camo_available", true.into()),
                ("decal_available", 2.into()),
                (
                    "item_properties",
                    Value::List(values.map(|(id, value)| property(id, value)).into()),
                ),
            ],
        )
    }

    /// A row of each kind, as the game writes them.
    pub(crate) mod kinds {
        pub(crate) use super::rifle;
        use super::*;

        const PICTURE: [u32; 2] = [1, 1];

        fn stack(dict: u32, category: u32, own: [(&str, Value); 2]) -> Value {
            more(
                with(&row(dict, category, PICTURE), "is_stack", Some(true.into())),
                own,
            )
        }

        fn supply(dict: u32, category: u32) -> Value {
            let units = Value::List(vec![property(166, "1")]);
            let own = [
                ("fills_whole_pocket", false.into()),
                ("item_properties", units),
            ];
            stack(dict, category, own)
        }

        /// Takes paint and one decal.
        pub(crate) fn helmet() -> Value {
            let looks = [
                ("camo_available", true.into()),
                ("decal_available", 1.into()),
            ];
            more(row(27, 1, PICTURE), looks)
        }

        /// Takes neither.
        pub(crate) fn gloves() -> Value {
            row(25, 6, PICTURE)
        }

        /// For one hand, and takes no look.
        pub(crate) fn pistol() -> Value {
            with(&row(18, 17, PICTURE), "double_handed", Some(false.into()))
        }

        pub(crate) fn round() -> Value {
            let own = [("clip_size", 30u32.into()), ("required_bags", 1u32.into())];
            stack(7, 9, own)
        }

        pub(crate) fn grenade() -> Value {
            supply(5, 24)
        }

        pub(crate) fn artefact() -> Value {
            supply(60, 12)
        }

        pub(crate) fn scope() -> Value {
            row(2101, 22, PICTURE)
        }

        pub(crate) fn built_in_sight() -> Value {
            row(69, 22, [0, 0])
        }

        pub(crate) fn camouflage() -> Value {
            row(154, 25, PICTURE)
        }

        pub(crate) fn decal() -> Value {
            row(221, 26, PICTURE)
        }

        pub(crate) fn voucher() -> Value {
            let own = [("voucher_type", 0u32.into()), ("cost", 0u32.into())];
            stack(153, 27, own)
        }

        pub(crate) fn silver() -> Value {
            supply(214, 28)
        }
    }

    pub(crate) fn read(row: &Value) -> Reply<Entry> {
        Entry::read(&Fields::of(row)?)
    }

    fn some(n: u32) -> NonZeroU32 {
        NonZeroU32::new(n).unwrap()
    }

    #[test]
    fn a_weapon_has_hands_looks_and_a_movement_of_its_own() {
        let ak = read(&rifle()).unwrap();
        assert_eq!((ak.dict, ak.cost), (dict(3), Silver(47_500)));
        let (row, column) = (some(10), some(2));
        assert_eq!(ak.icon, Some(IconCell { row, column }));
        assert_eq!(
            ak.kind,
            Kind::Weapon {
                gun: Gun::AssaultRifle,
                two_handed: true,
                looks: Looks {
                    camouflage: true,
                    decals: true
                },
                movement: Some(-0.05),
            }
        );
        let values: Vec<_> = ak.values.iter().map(|v| (v.id.0, v.value)).collect();
        assert_eq!(values, [(1, 51.), (133, 0.225)]);
        assert_eq!(ak.equipment_level(), Some(EquipmentLevel::Second));
        assert_eq!((ak.stacks(), ak.decal_places()), (false, 2));
        assert_eq!((ak.step(), ak.group()), (some(1), Group::Weapons));
    }

    #[test]
    fn a_suit_covers_other_slots() {
        let slots = Value::List(vec![3u32.into(), 4u32.into()]);
        let suit = more(
            row(1805, 3, [1, 6]),
            [("camo_available", true.into()), ("additional_slots", slots)],
        );
        let entry = read(&suit).unwrap();
        assert_eq!(
            entry.kind,
            Kind::Outfit {
                piece: Piece::Torso,
                covers: vec![Piece::Back, Piece::Legs],
                looks: Looks {
                    camouflage: true,
                    decals: false
                },
            }
        );
        assert_eq!(entry.decal_places(), 0);
        let helmet = with(&row(27, 1, [2, 2]), "decal_available", Some(2.into()));
        assert_eq!(read(&helmet).unwrap().decal_places(), 1);
    }

    /// The machine gun's box: a clip in two bags.
    #[test]
    fn a_round_is_bought_by_the_clip() {
        let round = more(
            row(147, 21, [5, 3]),
            [
                ("is_stack", true.into()),
                ("clip_size", 100u32.into()),
                ("required_bags", 2u32.into()),
            ],
        );
        let entry = read(&round).unwrap();
        let (caliber, clip, bags) = (Caliber::MachineGun, some(100), some(2));
        assert_eq!(
            entry.kind,
            Kind::Round {
                caliber,
                clip,
                bags
            }
        );
        assert_eq!((entry.step(), entry.stacks()), (some(100), true));
    }

    #[test]
    fn a_supply_takes_a_unit_two_or_the_whole_pocket() {
        let supply = |category, whole: bool, units| {
            let members = [
                ("is_stack", true.into()),
                ("fills_whole_pocket", whole.into()),
                ("item_properties", Value::List(vec![property(166, units)])),
            ];
            let entry = read(&more(row(5, category, [13, 1]), members));
            entry.unwrap().kind
        };
        let kind = |supply, share| Kind::Supply { supply, share };
        let two = kind(Supply::Grenade, PocketShare::TwoUnits);
        assert_eq!(supply(24, false, "2"), two);
        let one = kind(Supply::Trap, PocketShare::Unit);
        assert_eq!(supply(11, false, "1"), one);
        let whole = kind(Supply::Medicine, PocketShare::Whole);
        assert_eq!(supply(10, true, "1"), whole);
    }

    #[test]
    fn the_other_kinds_have_nothing_of_their_own_but_a_vouchers_use() {
        for (category, stack, kind, level) in [
            (12, true, Kind::Artefact, Some(EquipmentLevel::First)),
            (
                22,
                false,
                Kind::Attachment(Attachment::Scope),
                Some(EquipmentLevel::First),
            ),
            (25, false, Kind::Camouflage, None),
            (26, false, Kind::Decal, None),
            (27, true, Kind::Voucher(Voucher::DropCard), None),
            (28, true, Kind::Silver, None),
            (29, true, Kind::Gold, None),
        ] {
            let item = more(
                row(153, category, [2, 1]),
                [("is_stack", stack.into()), ("voucher_type", 1u32.into())],
            );
            let entry = read(&item).unwrap();
            assert_eq!((&entry.kind, entry.equipment_level()), (&kind, level));
            assert_eq!((entry.stacks(), entry.decal_places()), (stack, 0));
        }
    }

    #[test]
    fn an_entry_that_is_not_as_the_game_writes_it_is_refused() {
        let scope = row(69, 22, [0, 0]);
        assert_eq!(read(&scope).unwrap().icon, None);
        for name in ["dictId", "name", "descr", "category", "is_stack", "cost"] {
            assert_eq!(read(&with(&scope, name, None)), Err(Fault::Argument));
        }
        assert_eq!(
            read(&with(&rifle(), "double_handed", None)),
            Err(Fault::Argument)
        );
        let stack = with(&row(153, 27, [2, 1]), "is_stack", Some(true.into()));
        let members = [("category", 9u32.into()), ("required_bags", 1u32.into())];
        let round = more(stack.clone(), members);
        for (row, name, bad) in [
            (&scope, "is_stack", true.into()),
            (&scope, "icon_row", 1u32.into()),
            (&scope, "category", 23u32.into()),
            (
                &scope,
                "item_properties",
                Value::List(vec![property(1, "many")]),
            ),
            (&stack, "voucher_type", 4u32.into()),
            (&round, "clip_size", 0u32.into()),
        ] {
            let read = read(&with(row, name, Some(bad)));
            assert_eq!(read, Err(Fault::Argument), "{name}");
        }
    }
}
