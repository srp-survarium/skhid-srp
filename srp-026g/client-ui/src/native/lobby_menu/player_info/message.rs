//! Another player's kits, and what our lines say of them just before.
use super::super::ids::{DictId, Grade, Rarity, SkillId, slot};
use super::super::item::{self, Modifier};
use super::super::ranking::Row;
use super::super::wire::{self, Fields, Line, narrow, one};
use crate::Value;
use ui_model::{Fault, Reply, slots::Slot};

/// The skills that change what a pocket holds (patch 308).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct PocketSkills {
    pub additional_medicine: bool,
    pub heavy_grenades: bool,
    pub heavy_traps: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Worn {
    pub slot: Slot,
    pub dict: DictId,
    pub goods: Goods,
}

/// A stack has no bonuses and no rarity, and the condition of a piece is
/// not told.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Goods {
    Stack(u32),
    Piece {
        rarity: Rarity,
        modifiers: Vec<Modifier>,
    },
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Kit {
    pub name: String,
    pub grade: Grade,
    pub state: State,
    pub pockets: u8,
    pub containers: u8,
    /// Units a pocket holds.
    pub pocket_size: u32,
    pub skills: PocketSkills,
    pub items: Vec<Worn>,
}

impl Worn {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            slot: row.read("slotId", slot)?,
            dict: row.read("dictId", DictId::read)?,
            goods: match row.optional("condition_or_stack", wire::uint)? {
                Some(count) => Goods::Stack(count),
                None => Goods::Piece {
                    rarity: item::rarity(row)?,
                    modifiers: row.read("modifiers", Modifier::list)?,
                },
            },
        })
    }
}

/// The same number for the account's own kits.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum State {
    Complete,
    /// It lacks something a match needs.
    Incomplete,
    /// As the game makes a kit, and once a premium account's third one,
    /// which our server never says.
    Unset,
}

impl State {
    pub fn read(value: &Value) -> Reply<Self> {
        match wire::uint(value)? {
            0 => Ok(Self::Complete),
            1 => Ok(Self::Incomplete),
            2 => Ok(Self::Unset),
            _ => Err(Fault::Argument),
        }
    }
}

impl Kit {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            name: row.text("name")?,
            grade: row.read("level", Grade::read)?,
            state: row.read("state", State::read)?,
            pockets: row.read("item_slots", narrow)?,
            containers: row.read("artifact_slots", narrow)?,
            pocket_size: row.uint("pocket_size")?,
            skills: PocketSkills {
                additional_medicine: row.flag("additional_medicine")?,
                heavy_grenades: row.flag("heavy_grenades")?,
                heavy_traps: row.flag("heavy_traps")?,
            },
            items: row.rows("items", Worn::read)?,
        })
    }
}

/// A page of the names the player gave the things in the next kits.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Names {
    pub page: u8,
    pub pages: u8,
    pub names: Vec<(usize, Slot, String)>,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    /// The kits asked. Who asked is not said: one ask is under way.
    Kits(Vec<Kit>),
    /// `N2`, before the kits it names.
    Names(Names),
    /// `G1`, before them too: the player's skills with points.
    Skills(Vec<(SkillId, u8)>),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "fill_victory_screen_player" => wire::rows(one(args)?, Kit::read).map(Self::Kits),
            _ => Err(Fault::UnknownMethod),
        }
    }

    pub fn names(head: &str, rows: &[Row]) -> Reply<Self> {
        let mut line = Line::after(head, "N2")?;
        let (page, pages) = (line.number()?, line.number()?);
        line.end()?;
        let names = rows
            .iter()
            .map(|row| {
                let slot = Slot::from_index((row.place & 0xFF) as i32).ok_or(Fault::Argument)?;
                Ok(((row.place >> 8) as usize, slot, row.line.clone()))
            })
            .collect::<Reply<_>>()?;
        Ok(Self::Names(Names { page, pages, names }))
    }

    pub fn skills(head: &str, rows: &[Row]) -> Reply<Self> {
        let mut line = Line::after(head, "G1")?;
        let count: usize = line.number()?;
        line.end()?;
        let skills = rows
            .iter()
            .flat_map(|row| row.line.split(','))
            .map(ranks)
            .collect::<Reply<Vec<_>>>()?;
        if skills.len() == count {
            Ok(Self::Skills(skills))
        } else {
            Err(Fault::Argument)
        }
    }
}

/// `<skill>.<points>`.
pub(crate) fn ranks(entry: &str) -> Reply<(SkillId, u8)> {
    let (skill, points) = entry.split_once('.').ok_or(Fault::Argument)?;
    let number = |_| Fault::Argument;
    Ok((
        SkillId(skill.parse().map_err(number)?),
        points.parse().map_err(number)?,
    ))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::super::item::tests::modifier_row;
    use super::super::super::wire::tests::{needs_every_member, object, with};
    use super::*;

    pub(crate) fn kit() -> Value {
        object([
            ("name", "Kit 1".into()),
            ("level", 40u32.into()),
            ("state", 0u32.into()),
            ("item_slots", 4u32.into()),
            ("artifact_slots", 2u32.into()),
            ("pocket_size", 5u32.into()),
            ("additional_medicine", false.into()),
            ("heavy_grenades", true.into()),
            ("heavy_traps", false.into()),
            (
                "items",
                Value::List(vec![
                    object([
                        ("dictId", 363u32.into()),
                        ("slotId", 7u32.into()),
                        ("modifiers", Value::List(vec![modifier_row(3)])),
                        ("rarity_level", 3u32.into()),
                    ]),
                    object([
                        ("dictId", 369u32.into()),
                        ("slotId", 8u32.into()),
                        ("condition_or_stack", 90u32.into()),
                    ]),
                ]),
            ),
        ])
    }

    /// 0x29E2A0, and the members of patch 308.
    #[test]
    fn a_kit_has_pieces_and_stacks() {
        let parse = |kit: &Value| {
            Message::parse(
                "fill_victory_screen_player",
                &[Value::List(vec![kit.clone()])],
            )
        };
        needs_every_member(&kit(), parse);
        let Ok(Message::Kits(kits)) = parse(&kit()) else {
            panic!()
        };
        assert_eq!(kits[0].state, State::Complete);
        assert!(kits[0].skills.heavy_grenades);
        assert_eq!(kits[0].items[1].goods, Goods::Stack(90));
        assert!(matches!(
            kits[0].items[0].goods,
            Goods::Piece {
                rarity: Rarity(3),
                ..
            }
        ));
        assert!(parse(&with(&kit(), "state", Some(3u32.into()))).is_err());
    }
}
