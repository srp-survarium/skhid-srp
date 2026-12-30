//! Calls about the kits.
use super::super::ids::{Grade, ItemId, KitId, kit_tab, slot};
use super::super::inventory::message::Names;
use super::super::player_info::message::State;
use super::super::ranking::Row;
use super::super::wire::{Fields, Line, bit, flag, narrow, number, one, rows, some_text, uint};
use super::loadouts::{Loadout, Loadouts};
use crate::Value;
use ui_model::{Fault, Reply, kit::Index, slots::Slot};

/// A kit's tab.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Tab {
    pub name: String,
    pub grade: Grade,
    pub fitness: Fitness,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Fitness {
    Complete,
    /// Why no match can be played with it.
    Incomplete(Option<String>),
    /// `State::Unset`.
    Unset,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Worn {
    pub item: ItemId,
    pub slot: Slot,
    /// Units of a stack, or the condition out of a hundred.
    pub amount: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Counts {
    pub pockets: u8,
    pub containers: u8,
}

/// The kit shown.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Kit {
    pub id: KitId,
    pub name: String,
    pub items: Vec<Worn>,
    /// `None` when patch 199 could not put them in: `Counts` comes alone
    /// then, right after.
    pub counts: Option<Counts>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Sprint {
    Allowed,
    TooHeavy,
    /// The Heavyweight skill's own ban.
    Heavyweight,
}

/// What the weight and the skills do, by `weight_ui_026g.c`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Effects {
    /// Of the weight: a share of the speed, 0 or less.
    pub movement: f64,
    pub stamina: f64,
    pub sprint: Sprint,
    /// Of the skills, before the items' own.
    pub skills_speed: f64,
    /// A drawn weapon does not slow.
    pub bear_arms: bool,
    pub base_limit: f64,
    pub skills_limit: f64,
    pub packrat: f64,
    /// Modifiers 19 and 67, of a sprint's stamina.
    pub sprint_stamina: [f64; 2],
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Weight {
    /// Kilograms.
    pub carried: f64,
    pub limit: f64,
    /// `None` until the patch has read its configuration.
    pub effects: Option<Effects>,
}

/// The kit's own player modifiers, by their index in the game.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Modifiers(Box<[f64; Self::COUNT]>);

impl Modifiers {
    const COUNT: usize = 68;

    pub fn get(&self, index: usize) -> Option<f64> {
        self.0.get(index).copied()
    }
}

/// The box over the 3D character that takes a dragged item, in pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Region {
    pub from: (u32, u32),
    pub to: (u32, u32),
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    Tabs(Vec<Tab>),
    Selected(Index),
    Kit(Kit),
    Counts(Counts),
    /// Slots of the ammunition drawer.
    AmmoSlots(u32),
    /// Units a pocket holds.
    PocketSize(u32),
    /// Before each `Weight`.
    Modifiers(Modifiers),
    Weight(Weight),
    /// The second weapon's slot is there.
    SecondWeapon(bool),
    TwoLongWeapons(bool),
    DropRegion(Region),
    /// `P2`, the account's loadouts and what hangs on them.
    Loadouts(Box<Loadouts>),
    /// `N3`: the loadouts the player named.
    LoadoutNames(Names<Loadout>),
    /// `K1`.
    Mark(Mark),
}

/// The answer to what was shown before the server's word.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mark {
    /// The oldest request marked was handled, and its state came before.
    Done,
    /// A sign-in: no mark sent before it is answered any more.
    Reset,
}

impl Weight {
    fn read(args: &[Value]) -> Reply<Self> {
        let [carried, limit, effects @ ..] = args else {
            return Err(Fault::Argument);
        };
        Ok(Self {
            carried: number(carried)?,
            limit: number(limit)?,
            effects: match effects {
                [] => None,
                [
                    movement,
                    stamina,
                    sprint,
                    speed,
                    arms,
                    base,
                    skills,
                    packrat,
                    first,
                    second,
                ] => Some(Effects {
                    movement: number(movement)?,
                    stamina: number(stamina)?,
                    sprint: match uint(sprint)? {
                        0 => Sprint::Allowed,
                        1 => Sprint::TooHeavy,
                        2 => Sprint::Heavyweight,
                        _ => return Err(Fault::Argument),
                    },
                    skills_speed: number(speed)?,
                    bear_arms: bit(arms)?,
                    base_limit: number(base)?,
                    skills_limit: number(skills)?,
                    packrat: number(packrat)?,
                    sprint_stamina: [number(first)?, number(second)?],
                }),
                _ => return Err(Fault::Argument),
            },
        })
    }
}

impl Kit {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            id: KitId(row.uint("profileId")?),
            name: row.text("name")?,
            items: row.rows("items", |item| {
                Ok(Worn {
                    item: item.read("itemId", ItemId::read)?,
                    slot: item.read("slotId", slot)?,
                    amount: item.uint("condition_or_stack")?,
                })
            })?,
            counts: match row.optional("item_slots", narrow)? {
                None => None,
                Some(pockets) => Some(Counts {
                    pockets,
                    containers: row.read("artifact_slots", narrow)?,
                }),
            },
        })
    }
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "setup_player_profiles" => rows(one(args)?, |row| {
                Ok(Tab {
                    name: row.text("name")?,
                    grade: row.read("level", Grade::read)?,
                    fitness: match row.read("state", State::read)? {
                        State::Complete => Fitness::Complete,
                        State::Incomplete => {
                            Fitness::Incomplete(row.optional("hint_text", some_text)?.flatten())
                        }
                        State::Unset => Fitness::Unset,
                    },
                })
            })
            .map(Self::Tabs),
            "select_player_profile" => kit_tab(one(args)?).map(Self::Selected),
            "fill_player_profile_items" => Kit::read(&Fields::of(one(args)?)?).map(Self::Kit),
            "update_profile_slots_count" => match args {
                [containers, pockets] => Ok(Self::Counts(Counts {
                    pockets: narrow(pockets)?,
                    containers: narrow(containers)?,
                })),
                _ => Err(Fault::Argument),
            },
            "set_ammo_bags_count" => Ok(Self::AmmoSlots(uint(one(args)?)?)),
            "set_quick_slot_size" => Ok(Self::PocketSize(uint(one(args)?)?)),
            "set_kit_modifiers" => {
                let values = args.iter().map(number).collect::<Reply<Vec<_>>>()?;
                let values = values.try_into().map_err(|_| Fault::Argument)?;
                Ok(Self::Modifiers(Modifiers(values)))
            }
            "update_player_items_weight" => Weight::read(args).map(Self::Weight),
            "enable_second_weapon" => Ok(Self::SecondWeapon(flag(one(args)?)?)),
            "allow_use_two_double_handed_weapons" => Ok(Self::TwoLongWeapons(flag(one(args)?)?)),
            "set_player_region" => match args {
                [x, y, right, bottom] => Ok(Self::DropRegion(Region {
                    from: (uint(x)?, uint(y)?),
                    to: (uint(right)?, uint(bottom)?),
                })),
                _ => Err(Fault::Argument),
            },
            _ => Err(Fault::UnknownMethod),
        }
    }

    pub fn loadout_names(head: &str, rows: &[Row]) -> Reply<Self> {
        Names::answer("N3", head, rows, Loadout::numbered).map(Self::LoadoutNames)
    }

    pub fn mark(line: &str) -> Reply<Self> {
        let mut line = Line::after(line, "K1")?;
        let mark = match line.word()? {
            "0" => Mark::Reset,
            "1" => Mark::Done,
            _ => return Err(Fault::Argument),
        };
        line.end()?;
        Ok(Self::Mark(mark))
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::ids::tests::item;
    use super::super::super::wire::tests::{needs_every_member, object, with};
    use super::*;

    fn numbers(values: &[f64]) -> Vec<Value> {
        values.iter().map(|&n| Value::Number(n)).collect()
    }

    /// The kit of `shooting_range`, with the name and icon 0x222330 writes.
    fn kit() -> Value {
        let equipped = |id: u32, slot: u32, value: u32| {
            object([
                ("itemId", id.into()),
                ("slotId", slot.into()),
                ("condition_or_stack", value.into()),
                ("enabled", true.into()),
            ])
        };
        object([
            ("profileId", 1u32.into()),
            ("name", "Kit 1".into()),
            ("icon", 1u32.into()),
            (
                "items",
                Value::List(vec![equipped(13, 7, 100), equipped(14, 8, 30)]),
            ),
            ("item_slots", 4u32.into()),
            ("artifact_slots", 0u32.into()),
        ])
    }

    fn read(row: &Value) -> Reply<Kit> {
        match Message::parse("fill_player_profile_items", std::slice::from_ref(row))? {
            Message::Kit(kit) => Ok(kit),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_kit_comes_with_its_counts_or_they_come_after() {
        let whole = read(&kit()).unwrap();
        assert_eq!((whole.items[1].item, whole.items[1].amount), (item(14), 30));
        let counts = Counts {
            pockets: 4,
            containers: 0,
        };
        assert_eq!(whole.counts, Some(counts));
        let alone = with(&with(&kit(), "item_slots", None), "artifact_slots", None);
        assert_eq!(read(&alone).unwrap().counts, None);
        assert_eq!(
            Message::parse("update_profile_slots_count", &numbers(&[0., 4.])),
            Ok(Message::Counts(counts))
        );
        assert!(read(&with(&kit(), "artifact_slots", None)).is_err());
        needs_every_member(&with(&alone, "icon", None), read);
    }

    #[test]
    fn the_weight_comes_with_all_its_effects_or_none() {
        let weight = |values: &[f64]| {
            Message::parse("update_player_items_weight", &numbers(values)).map(|message| {
                match message {
                    Message::Weight(weight) => weight,
                    other => panic!("{other:?}"),
                }
            })
        };
        assert_eq!(weight(&[20., 30.]).unwrap().effects, None);
        let full = [20., 30., -0.1, 0.75, 1., 0.03, 1., 25., 5., -0.05, -0.1, 0.];
        let effects = weight(&full).unwrap().effects.unwrap();
        assert_eq!(effects.sprint, Sprint::TooHeavy);
        assert!(effects.bear_arms);
        assert_eq!(effects.sprint_stamina, [-0.1, 0.]);
        assert_eq!(weight(&full[..7]), Err(Fault::Argument));
        let mut bad = full;
        bad[4] = 3.;
        assert_eq!(weight(&bad), Err(Fault::Argument));
    }

    #[test]
    fn there_are_exactly_the_games_modifiers() {
        let parse = |n: usize| Message::parse("set_kit_modifiers", &numbers(&vec![0.5; n]));
        let Ok(Message::Modifiers(modifiers)) = parse(68) else {
            panic!()
        };
        assert_eq!((modifiers.get(67), modifiers.get(68)), (Some(0.5), None));
        assert_eq!(parse(67), Err(Fault::Argument));
        assert_eq!(parse(69), Err(Fault::Argument));
    }

    #[test]
    fn a_tab_that_cannot_play_says_why() {
        let tab = object([
            ("name", "Kit 2".into()),
            ("level", 40u32.into()),
            ("state", 1u32.into()),
            ("hint_text", "No rounds".into()),
        ]);
        let parse = |tab: &Value| {
            Message::parse("setup_player_profiles", &[Value::List(vec![tab.clone()])])
        };
        let fitness = |tab: &Value| match parse(tab) {
            Ok(Message::Tabs(mut tabs)) => tabs.remove(0).fitness,
            other => panic!("{other:?}"),
        };
        assert_eq!(fitness(&tab), Fitness::Incomplete(Some("No rounds".into())));
        let fit = with(&with(&tab, "state", Some(0u32.into())), "hint_text", None);
        assert_eq!(fitness(&fit), Fitness::Complete);
        let unset = with(&fit, "state", Some(2u32.into()));
        assert_eq!(fitness(&unset), Fitness::Unset);
        needs_every_member(&fit, parse);
        assert_eq!(
            Message::parse("select_player_profile", &[3u32.into()]),
            Err(Fault::Argument)
        );
    }

    /// The server's `action_answer`.
    #[test]
    fn a_mark_is_done_or_all_are_void() {
        assert_eq!(Message::mark("K1;1"), Ok(Message::Mark(Mark::Done)));
        assert_eq!(Message::mark("K1;0"), Ok(Message::Mark(Mark::Reset)));
        for bad in ["K1;2", "K1;", "K1;1;1", "S2;1"] {
            assert_eq!(Message::mark(bad), Err(Fault::Argument), "{bad}");
        }
    }
}
