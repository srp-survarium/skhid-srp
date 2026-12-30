//! A thing the account owns: a row of the inventory joined with its entry of
//! the dictionary, with what its kind has and nothing else.
use super::super::catalogue::Catalogue;
use super::super::catalogue::attachment::PartPlace;
use super::super::catalogue::entry::{Entry, Kind};
use super::super::catalogue::fit::Place;
use super::super::catalogue::tables::{Magazine, OTHER_FORMS, WEAPON_PARTS};
use super::super::ids::{DictId, Faction, ItemId, NewId, PropertyId, Rarity, ThingId};
use super::super::item::{Modifier, ModifierKind, Property};
use super::message::{self, Reticle, Side, WeaponKit};
use std::collections::BTreeMap;
use std::rc::Rc;
use ui_model::{Fault, Reply};

/// Out of a hundred. Nothing wears, so the server sends whole things.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Condition(u8);

impl Condition {
    const WHOLE: Self = Self(100);

    fn of(amount: u32) -> Reply<Self> {
        let percent = u8::try_from(amount).ok().filter(|&percent| percent <= 100);
        percent.map(Self).ok_or(Fault::Argument)
    }

    pub fn percent(self) -> u8 {
        self.0
    }
}

/// What a weapon has in a place, as the weapon's records tell it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Held {
    Item(ItemId),
    /// Only its kind: any one the account owns (`Inventory::fitted`).
    Kind(DictId),
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Outfit {
    pub condition: Condition,
    /// Its own bonuses, and defects from the time things wore. What every
    /// item of its kind has is the entry's `innate`.
    pub modifiers: Vec<Modifier>,
    pub decals: [Option<ItemId>; 2],
    pub camouflage: Option<ItemId>,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Weapon {
    pub condition: Condition,
    /// As an outfit's. Its parts, which the game sends among them, are not.
    pub modifiers: Vec<Modifier>,
    pub decals: [Option<ItemId>; 2],
    pub camouflage: Option<Held>,
    pub scope: Option<ItemId>,
    pub second_sight: Option<(Held, Side)>,
    pub muzzle: Option<Held>,
    pub grip: Option<Held>,
    /// None in a place is the part the weapon comes with.
    pub parts: BTreeMap<PartPlace, DictId>,
}

/// What an owned thing has by its kind.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Own {
    Outfit(Outfit),
    Weapon(Weapon),
    Attachment {
        /// One of the weapons that have it. The game does not tell a part's.
        on: Option<ItemId>,
        /// A sight whose mark may be chosen.
        reticle: Option<Reticle>,
    },
    /// A camouflage or a decal.
    Look {
        on: Option<ItemId>,
    },
    /// A round, a supply, an artefact, a voucher or money.
    Stack {
        units: u32,
    },
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Owned {
    pub id: ThingId,
    pub entry: Rc<Entry>,
    /// Whose goods it is.
    pub seller: Option<Faction>,
    pub own: Own,
}

/// Properties of a weapon's card that its magazine changes.
const ROUNDS: PropertyId = PropertyId(134);
const RELOAD: PropertyId = PropertyId(138);
/// How many times as long an empty weapon's reload takes.
const EMPTY_RELOAD: PropertyId = PropertyId(162);

impl Owned {
    /// Refuses a row of no entry, and one with something fitted, modified or
    /// attached that cannot be.
    pub fn new(row: message::Item, catalogue: &Catalogue) -> Reply<Self> {
        let entry = catalogue.entry(row.dict).ok_or(Fault::Argument)?;
        Ok(Self {
            id: row.id.into(),
            entry: Rc::clone(entry),
            seller: row.faction,
            own: Own::new(&entry.kind, row)?,
        })
    }

    /// One bought a moment ago, as the game hands a new one over. The units
    /// are a stack's.
    pub fn bought(id: NewId, entry: &Rc<Entry>, seller: Option<Faction>, units: u32) -> Self {
        Self {
            id: ThingId::New(id),
            entry: Rc::clone(entry),
            seller,
            own: Own::bought(&entry.kind, units),
        }
    }

    /// The modifications and defects of its own.
    pub fn modifiers(&self) -> &[Modifier] {
        match &self.own {
            Own::Outfit(Outfit { modifiers, .. }) | Own::Weapon(Weapon { modifiers, .. }) => {
                modifiers
            }
            Own::Attachment { .. } | Own::Look { .. } | Own::Stack { .. } => &[],
        }
    }

    /// `None` of a thing that has none.
    pub fn modifiers_mut(&mut self) -> Option<&mut Vec<Modifier>> {
        match &mut self.own {
            Own::Outfit(Outfit { modifiers, .. }) | Own::Weapon(Weapon { modifiers, .. }) => {
                Some(modifiers)
            }
            Own::Attachment { .. } | Own::Look { .. } | Own::Stack { .. } => None,
        }
    }

    /// `None` of what is no stack.
    pub fn units(&self) -> Option<u32> {
        match self.own {
            Own::Stack { units } => Some(units),
            Own::Outfit(_) | Own::Weapon(_) | Own::Attachment { .. } | Own::Look { .. } => None,
        }
    }

    /// The entry's with its own modifications, as 0x2883CA reckons it. The
    /// game counts a weapon's parts too, so the row's own number is not used.
    pub fn rarity(&self) -> Rarity {
        let modifications = self
            .modifiers()
            .iter()
            .filter(|modifier| modifier.kind == ModifierKind::Modification);
        let rarity = usize::from(self.entry.rarity.0) + modifications.count();
        Rarity(rarity.min(Rarity::FULL.0.into()) as u8)
    }

    /// Whether another may be used up to give it one more modification.
    pub fn can_be_upgraded(&self) -> bool {
        matches!(self.own, Own::Outfit(_) | Own::Weapon(_)) && self.rarity() < Rarity::FULL
    }

    /// Whether the other may be used up for it: one of the same kind, in
    /// either form, with no more modifications.
    pub fn upgrades_with(&self, donor: &Self) -> bool {
        self.id != donor.id
            && self.can_be_upgraded()
            && plain_form(self.entry.dict) == plain_form(donor.entry.dict)
            && donor.rarity() <= self.rarity()
    }

    /// What is on it, in the order of the workshop's places.
    pub fn fitted(&self) -> Vec<(Place, Held)> {
        let mut fitted = Vec::new();
        let mut put = |place, held: Option<Held>| fitted.extend(held.map(|held| (place, held)));
        match &self.own {
            Own::Outfit(outfit) => {
                put(Place::FirstDecal, outfit.decals[0].map(Held::Item));
                put(Place::SecondDecal, outfit.decals[1].map(Held::Item));
                put(Place::PieceCamouflage, outfit.camouflage.map(Held::Item));
            }
            Own::Weapon(weapon) => {
                put(Place::FirstDecal, weapon.decals[0].map(Held::Item));
                put(Place::SecondDecal, weapon.decals[1].map(Held::Item));
                put(Place::WeaponCamouflage, weapon.camouflage);
                put(Place::Scope, weapon.scope.map(Held::Item));
                put(
                    Place::SecondSight,
                    weapon.second_sight.map(|(held, _)| held),
                );
                put(Place::Muzzle, weapon.muzzle);
                put(Place::Grip, weapon.grip);
                for (&place, &part) in &weapon.parts {
                    put(Place::Part(place), Some(Held::Kind(part)));
                }
            }
            Own::Attachment { .. } | Own::Look { .. } | Own::Stack { .. } => {}
        }
        fitted
    }

    /// The card's values: the entry's, but for what a fitted magazine makes
    /// of them.
    pub fn values(&self) -> Vec<Property> {
        let magazine = match &self.own {
            Own::Weapon(weapon) => weapon.magazine(self.entry.dict),
            _ => None,
        };
        let mut values = self.entry.values.clone();
        for Property { id, value } in &mut values {
            match (*id, magazine) {
                (ROUNDS, Some(magazine)) => *value = magazine.rounds.into(),
                (RELOAD, Some(magazine)) => *value = f64::from(magazine.reload_ms) / 1000.,
                (EMPTY_RELOAD, Some(magazine)) => {
                    *value = f64::from(magazine.empty_reload_ms) / f64::from(magazine.reload_ms);
                }
                _ => {}
            }
        }
        values
    }
}

/// The item another form is of, or the item itself.
fn plain_form(dict: DictId) -> DictId {
    let form = OTHER_FORMS.iter().find(|row| row.form == dict);
    form.map_or(dict, |row| row.of)
}

/// Puts a thing in its place, where only one goes.
fn put<T>(place: &mut Option<T>, thing: T) -> Reply<()> {
    match place.replace(thing) {
        None => Ok(()),
        Some(_) => Err(Fault::Argument),
    }
}

impl Own {
    fn new(kind: &Kind, row: message::Item) -> Reply<Self> {
        let plain = row.modifiers.is_empty() && row.fitted.is_empty();
        Ok(match kind {
            Kind::Outfit { .. } if row.host.is_none() => Self::Outfit(Outfit::new(row)?),
            Kind::Weapon { .. } if row.host.is_none() => Self::Weapon(Weapon::new(row)?),
            Kind::Attachment(_) if plain => Self::Attachment {
                on: row.host,
                reticle: row.reticle,
            },
            Kind::Camouflage | Kind::Decal if plain => Self::Look { on: row.host },
            Kind::Round { .. }
            | Kind::Supply { .. }
            | Kind::Artefact
            | Kind::Voucher(_)
            | Kind::Silver
            | Kind::Gold
                if plain && row.host.is_none() =>
            {
                Self::Stack { units: row.amount }
            }
            _ => return Err(Fault::Argument),
        })
    }

    fn bought(kind: &Kind, units: u32) -> Self {
        match kind {
            Kind::Outfit { .. } => Self::Outfit(Outfit::plain(Condition::WHOLE)),
            Kind::Weapon { .. } => Self::Weapon(Weapon::plain(Condition::WHOLE)),
            Kind::Attachment(_) => Self::Attachment {
                on: None,
                reticle: None,
            },
            Kind::Camouflage | Kind::Decal => Self::Look { on: None },
            Kind::Round { .. }
            | Kind::Supply { .. }
            | Kind::Artefact
            | Kind::Voucher(_)
            | Kind::Silver
            | Kind::Gold => Self::Stack { units },
        }
    }
}

impl Outfit {
    fn plain(condition: Condition) -> Self {
        Self {
            condition,
            modifiers: Vec::new(),
            decals: [None; 2],
            camouflage: None,
        }
    }

    fn new(row: message::Item) -> Reply<Self> {
        let mut outfit = Self::plain(Condition::of(row.amount)?);
        outfit.modifiers = row.modifiers;
        for record in row.fitted {
            let message::Fitted::Item { item, slot } = record else {
                return Err(Fault::Argument);
            };
            let place = match Place::of_piece(slot) {
                Some(Place::FirstDecal) => &mut outfit.decals[0],
                Some(Place::SecondDecal) => &mut outfit.decals[1],
                Some(Place::PieceCamouflage) => &mut outfit.camouflage,
                _ => return Err(Fault::Argument),
            };
            put(place, item)?;
        }
        Ok(outfit)
    }
}

impl Weapon {
    fn plain(condition: Condition) -> Self {
        Self {
            condition,
            modifiers: Vec::new(),
            decals: [None; 2],
            camouflage: None,
            scope: None,
            second_sight: None,
            muzzle: None,
            grip: None,
            parts: BTreeMap::new(),
        }
    }

    fn new(row: message::Item) -> Reply<Self> {
        let mut weapon = Self::plain(Condition::of(row.amount)?);
        for modifier in row.modifiers {
            let mut parts = WEAPON_PARTS.iter();
            let part = parts.find(|part| {
                modifier.kind == ModifierKind::Modification
                    && (part.weapon, part.modification) == (row.dict, modifier.id)
            });
            match part {
                Some(part) => weapon.fit(Place::Part(part.place), Held::Kind(part.part))?,
                None => weapon.modifiers.push(modifier),
            }
        }
        for record in row.fitted {
            match record {
                message::Fitted::Item { item, slot } => {
                    let place = Place::of_weapon(slot).ok_or(Fault::Argument)?;
                    weapon.fit(place, Held::Item(item))?;
                }
                message::Fitted::Kit(kit) => weapon.fit_kit(&kit)?,
            }
        }
        // The kit names the second sight's kind alone, and the row the item.
        if let (Some((held, _)), Some(item)) = (&mut weapon.second_sight, row.second_sight) {
            *held = Held::Item(item);
        }
        Ok(weapon)
    }

    fn fit_kit(&mut self, kit: &WeaponKit) -> Reply<()> {
        if let Some((item, place)) = kit.own {
            self.fit(place, Held::Item(item))?;
        }
        for (place, kind) in [
            (Place::WeaponCamouflage, kit.camouflage),
            (Place::Muzzle, kit.muzzle),
            (Place::Grip, kit.grip),
            (Place::SecondSight, kit.second_sight),
        ] {
            if let Some(kind) = kind {
                self.fit(place, Held::Kind(kind))?;
            }
        }
        if let Some((_, side)) = &mut self.second_sight {
            *side = kit.side;
        }
        Ok(())
    }

    fn fit(&mut self, place: Place, held: Held) -> Reply<()> {
        match (place, held) {
            (Place::FirstDecal, Held::Item(item)) => put(&mut self.decals[0], item),
            (Place::SecondDecal, Held::Item(item)) => put(&mut self.decals[1], item),
            (Place::WeaponCamouflage, held) => put(&mut self.camouflage, held),
            (Place::Scope, Held::Item(item)) => put(&mut self.scope, item),
            // On the left until the kit says otherwise, as the server puts it.
            (Place::SecondSight, held) => put(&mut self.second_sight, (held, Side::Left)),
            (Place::Muzzle, held) => put(&mut self.muzzle, held),
            (Place::Grip, held) => put(&mut self.grip, held),
            (Place::Part(place), Held::Kind(part)) => match self.parts.insert(place, part) {
                None => Ok(()),
                Some(_) => Err(Fault::Argument),
            },
            _ => Err(Fault::Argument),
        }
    }

    /// What the magazine fitted in place of its own makes of the weapon.
    fn magazine(&self, weapon: DictId) -> Option<Magazine> {
        let fitted = self.parts.get(&PartPlace::Magazine)?;
        let mut parts = WEAPON_PARTS.iter();
        parts
            .find(|part| (part.weapon, part.part) == (weapon, *fitted))?
            .magazine
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::super::catalogue::entry::tests::{kinds, more, read, row as entry_row};
    use super::super::super::catalogue::message::Message;
    use super::super::super::catalogue::tables::WeaponPart;
    use super::super::super::ids::tests::item;
    use super::super::super::item::tests::modifier_row;
    use super::super::super::wire::tests::{object, with};
    use super::super::message::tests as rows;
    use super::*;
    use crate::Value;

    /// The dictionary of these rows.
    pub(crate) fn catalogue(items: &[Value]) -> Catalogue {
        let entries = items.iter().map(|row| read(row).unwrap()).collect();
        let mut catalogue = Catalogue::default();
        catalogue.told(Message::Items(entries));
        catalogue
    }

    fn of(entry: &Value, row: impl FnOnce(u16) -> Value) -> Reply<Owned> {
        let dict = read(entry).unwrap().dict;
        let row = rows::read(&row(dict.0.get())).unwrap();
        Owned::new(row, &catalogue(std::slice::from_ref(entry)))
    }

    fn list(name: &'static str, rows: Vec<Value>) -> impl Fn(Value) -> Value {
        move |row| with(&row, name, Some(Value::List(rows.clone())))
    }

    fn record(id: u32, slot: u32) -> Value {
        object([("id", id.into()), ("param", slot.into())])
    }

    /// A rifle with parts of its own: the first the game data has.
    fn weapon_with_parts() -> (Value, &'static WeaponPart) {
        let mut parts = WEAPON_PARTS.iter();
        let part = parts.find(|part| part.magazine.is_some()).unwrap();
        let weapon = with(&kinds::rifle(), "dictId", Some(part.weapon.get().into()));
        (weapon, part)
    }

    #[test]
    fn a_piece_has_its_bonuses_condition_and_looks() {
        let bonuses = list("modifiers", vec![modifier_row(9)]);
        let looks = list("upgrades", vec![record(70, 0), record(71, 3)]);
        let row = |dict| looks(bonuses(rows::row(13, dict, 100)));
        let helmet = of(&kinds::helmet(), row).unwrap();
        assert_eq!(
            (helmet.id, helmet.entry.name.as_str()),
            (item(13).into(), "Item 27")
        );
        let Own::Outfit(outfit) = &helmet.own else {
            panic!("{helmet:?}")
        };
        assert_eq!(outfit.condition.percent(), 100);
        assert_eq!(outfit.modifiers.len(), 1);
        assert_eq!(outfit.decals, [Some(item(70)), None]);
        assert_eq!(outfit.camouflage, Some(item(71)));
        let on = [(Place::FirstDecal, 70), (Place::PieceCamouflage, 71)];
        let on = on.map(|(place, id)| (place, Held::Item(item(id))));
        assert_eq!(helmet.fitted(), on);
        assert_eq!(helmet.rarity(), Rarity(1));
    }

    #[test]
    fn a_weapon_has_what_its_kit_says() {
        let named = [("kit_camo", 900), ("kit_muzzle", 2601)];
        let own = rows::kit((71, Place::Scope), &named, Side::Left);
        let kit = list("upgrades", vec![record(70, 1), own]);
        let rifle = of(&kinds::rifle(), |dict| kit(rows::row(13, dict, 100))).unwrap();
        let kind = |id| Held::Kind(DictId(std::num::NonZeroU16::new(id).unwrap()));
        assert_eq!(
            rifle.fitted(),
            [
                (Place::SecondDecal, Held::Item(item(70))),
                (Place::WeaponCamouflage, kind(900)),
                (Place::Scope, Held::Item(item(71))),
                (Place::Muzzle, kind(2601)),
            ]
        );
        assert_eq!(rifle.values(), rifle.entry.values);
    }

    /// The side comes with the kit whether that names the sight or is its
    /// record; the row tells the item of a named one.
    #[test]
    fn a_second_sight_is_an_item_on_a_side() {
        let second = |own, named: &[_], exact: Option<u32>| {
            let kit = list("upgrades", vec![rows::kit(own, named, Side::Right)]);
            let row = |dict| {
                let row = kit(rows::row(13, dict, 100));
                with(&row, "srp_second_item", exact.map(Value::from))
            };
            match of(&kinds::rifle(), row).unwrap().own {
                Own::Weapon(weapon) => weapon.second_sight,
                own => panic!("{own:?}"),
            }
        };
        let is = |held| Some((held, Side::Right));
        let own = second((71, Place::SecondSight), &[], None);
        assert_eq!(own, is(Held::Item(item(71))));
        let named = [("kit_second", 2112)];
        let kind = Held::Kind(DictId(std::num::NonZeroU16::new(2112).unwrap()));
        assert_eq!(second((71, Place::Scope), &named, None), is(kind));
        let exact = second((71, Place::Scope), &named, Some(80));
        assert_eq!(exact, is(Held::Item(item(80))));
    }

    /// Over the first part of the game data that changes its weapon.
    #[test]
    fn a_fitted_part_is_no_modification_and_its_magazine_is_the_cards() {
        let (weapon, part) = weapon_with_parts();
        let values = [("134", "30"), ("138", "2.5"), ("162", "1.5"), ("1", "51")];
        let values = values.map(|(id, value)| {
            let id: u32 = id.parse().unwrap();
            object([("prop_id", id.into()), ("prop_value", value.into())])
        });
        let weapon = more(weapon, [("item_properties", Value::List(values.into()))]);
        let modifiers = vec![modifier_row(9), modifier_row(part.modification.0)];
        let modifiers = list("modifiers", modifiers);
        let gun = of(&weapon, |dict| modifiers(rows::row(13, dict, 100))).unwrap();
        assert_eq!(gun.modifiers().len(), 1);
        assert_eq!(gun.rarity(), Rarity(1));
        let place = Place::Part(PartPlace::Magazine);
        assert_eq!(gun.fitted(), [(place, Held::Kind(part.part))]);
        let magazine = part.magazine.unwrap();
        let values: Vec<_> = gun.values().iter().map(|value| value.value).collect();
        let (reload, empty) = (magazine.reload_ms, magazine.empty_reload_ms);
        let reload = f64::from(reload);
        let changed = [
            magazine.rounds.into(),
            reload / 1000.,
            f64::from(empty) / reload,
            51.,
        ];
        assert_eq!(values, changed);
        assert_eq!(gun.entry.values[0].value, 30.);
    }

    #[test]
    fn attachments_and_looks_say_what_has_them_and_a_stack_how_many() {
        let on = |entry: Value, host: u32| {
            let host = move |row| with(&row, "is_attached_to", Some(host.into()));
            of(&entry, |dict| host(rows::row(13, dict, 100))).map(|owned| owned.own)
        };
        let scope = |on| Own::Attachment { on, reticle: None };
        assert_eq!(on(kinds::scope(), 0), Ok(scope(None)));
        assert_eq!(on(kinds::scope(), 20), Ok(scope(Some(item(20)))));
        for look in [kinds::camouflage(), kinds::decal()] {
            let worn = Own::Look { on: Some(item(20)) };
            assert_eq!(on(look, 20), Ok(worn));
        }
        for stack in [
            kinds::round(),
            kinds::grenade(),
            kinds::artefact(),
            kinds::voucher(),
            kinds::silver(),
        ] {
            let many = of(&stack, |dict| rows::row(13, dict, 4000)).unwrap();
            assert_eq!(many.own, Own::Stack { units: 4000 });
            assert_eq!(on(stack, 20), Err(Fault::Argument));
        }
        assert_eq!(on(kinds::helmet(), 20).err(), Some(Fault::Argument));
        assert_eq!(on(kinds::rifle(), 20).err(), Some(Fault::Argument));
    }

    #[test]
    fn a_row_that_does_not_go_with_its_kind_is_refused() {
        let missing = rows::read(&rows::row(13, 9999, 100)).unwrap();
        let refused = Owned::new(missing, &catalogue(&[kinds::rifle()]));
        assert_eq!(refused, Err(Fault::Argument));

        let plain = |dict| rows::row(13, dict, 100);
        let bonus = list("modifiers", vec![modifier_row(9)]);
        for entry in [kinds::scope(), kinds::decal(), kinds::round()] {
            assert!(of(&entry, |dict| bonus(plain(dict))).is_err());
        }
        assert!(of(&kinds::rifle(), |dict| rows::row(13, dict, 101)).is_err());

        let kit = rows::kit((71, Place::Scope), &[], Side::Left);
        let twice = [("kit_muzzle", 2601)];
        let twice = rows::kit((71, Place::Muzzle), &twice, Side::Left);
        for (entry, records) in [
            (kinds::helmet(), vec![record(70, 2)]),
            (kinds::helmet(), vec![record(70, 0), record(71, 0)]),
            (kinds::helmet(), vec![kit]),
            (kinds::rifle(), vec![record(70, 14)]),
            // Parts come as modifications.
            (kinds::rifle(), vec![record(70, 7)]),
            (kinds::rifle(), vec![twice]),
        ] {
            let records = list("upgrades", records);
            let refused = of(&entry, |dict| records(plain(dict)));
            assert_eq!(refused.err(), Some(Fault::Argument));
        }
    }

    /// `MessageCraftItem`, and the server's `craft`.
    #[test]
    fn a_thing_is_upgraded_with_another_of_its_kind_and_no_more_bonuses() {
        let form = &OTHER_FORMS[0];
        let helmet = |dict: DictId| entry_row(dict.get(), 1, [1, 1]);
        let gloves = kinds::gloves();
        let items = catalogue(&[helmet(form.form), helmet(form.of), gloves, kinds::scope()]);
        let owned = |id, dict: u16, bonuses: u32| {
            let bonuses = (1..=bonuses).map(modifier_row).collect();
            let row = list("modifiers", bonuses)(rows::row(id, dict, 100));
            Owned::new(rows::read(&row).unwrap(), &items).unwrap()
        };
        let [open, closed] = [form.of, form.form].map(|dict| dict.0.get());
        let two = owned(1, open, 2);
        assert!(two.upgrades_with(&owned(2, open, 0)));
        assert!(two.upgrades_with(&owned(2, closed, 2)));
        assert!(owned(2, closed, 2).upgrades_with(&two));
        assert!(!two.upgrades_with(&owned(2, open, 3)), "a finished donor");
        assert!(!owned(2, open, 1).upgrades_with(&two), "a better donor");
        assert!(!owned(2, open, 3).upgrades_with(&two), "nothing to add");
        assert!(!two.upgrades_with(&owned(2, 25, 0)), "another item");
        assert!(!two.upgrades_with(&two), "itself");
        assert!(!owned(3, 2101, 0).can_be_upgraded());
    }
}
