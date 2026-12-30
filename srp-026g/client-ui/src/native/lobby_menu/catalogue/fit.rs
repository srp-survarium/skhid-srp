//! What goes on what: the places of the workshop, and which second weapon a
//! kit takes. The server has the same rules (`items_rules`, `weapon_modules`)
//! and refuses what breaks them.
//!
//! It alone knows two more, for the game data the lobby gets does not tell
//! them: a weapon that takes two attachments, but not together, and the side a
//! second sight must be on beside another attachment.
use super::super::ids::DictId;
use super::Catalogue;
use super::attachment::{Attachment, PartPlace};
use super::entry::{Entry, Kind};
use super::tables::{PART_RULES, PartEffect, PartRule, SECOND_SIGHTS, Sides};

/// A place of the workshop's window on an item, in the window's order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Place {
    FirstDecal,
    SecondDecal,
    WeaponCamouflage,
    PieceCamouflage,
    Scope,
    SecondSight,
    Muzzle,
    Grip,
    Part(PartPlace),
}

impl Place {
    /// A weapon's, by the numbers the game and the server have for them.
    pub const WEAPON: [Self; 14] = [
        Self::FirstDecal,
        Self::SecondDecal,
        Self::WeaponCamouflage,
        Self::Scope,
        Self::Muzzle,
        Self::Grip,
        Self::SecondSight,
        Self::Part(PartPlace::Magazine),
        Self::Part(PartPlace::Barrel),
        Self::Part(PartPlace::Bipod),
        Self::Part(PartPlace::Stock),
        Self::Part(PartPlace::Forend),
        Self::Part(PartPlace::PistolGrip),
        Self::Part(PartPlace::Handle),
    ];
    const PIECE: [Self; 3] = [Self::FirstDecal, Self::SecondDecal, Self::PieceCamouflage];

    fn of(host: &Entry) -> &'static [Self] {
        match host.kind {
            Kind::Weapon { .. } => &Self::WEAPON,
            Kind::Outfit { .. } => &Self::PIECE,
            _ => &[],
        }
    }

    pub fn of_weapon(code: u32) -> Option<Self> {
        Self::WEAPON.into_iter().find(|place| place.code() == code)
    }

    /// Of a piece of an outfit.
    pub fn of_piece(code: u32) -> Option<Self> {
        Self::PIECE.into_iter().find(|place| place.code() == code)
    }

    pub fn code(self) -> u32 {
        match self {
            Self::FirstDecal => 0,
            Self::SecondDecal => 1,
            Self::WeaponCamouflage => 2,
            Self::PieceCamouflage | Self::Scope => 3,
            Self::Muzzle => 4,
            Self::Grip => 5,
            Self::SecondSight => 6,
            Self::Part(place) => place as u32,
        }
    }
}

/// What keeps a place of a weapon from holding what is asked of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Obstacle {
    /// The thing asked for does not go with this one (`st_srp_not_with`).
    Clash(DictId),
    /// The part there is needed by this one (`st_srp_stays_with`).
    NeededBy(DictId),
    /// The thing asked for goes on only with this part. No game data has such
    /// a thing yet, and no text says it.
    Needs(DictId),
}

/// What stands in the way of a weapon's place holding `asked`, or nothing,
/// with the rest `held` as it is.
pub(crate) fn obstacle(
    weapon: DictId,
    place: Place,
    asked: Option<DictId>,
    held: impl Fn(Place) -> Option<DictId>,
) -> Option<Obstacle> {
    let mut rules = PART_RULES.iter().filter(|rule| rule.weapon == weapon);
    rules.find_map(|rule| rule.obstacle(place, asked, &held))
}

impl PartRule {
    fn obstacle(
        &self,
        place: Place,
        asked: Option<DictId>,
        held: impl Fn(Place) -> Option<DictId>,
    ) -> Option<Obstacle> {
        let part_place = Place::Part(self.part_place);
        let part_on = held(part_place) == Some(self.part);
        let thing_on = held(self.place) == Some(self.thing);
        let part_asked = place == part_place && asked == Some(self.part);
        let part_leaves = place == part_place && part_on && !part_asked;
        let thing_asked = place == self.place && asked == Some(self.thing);
        match self.effect {
            PartEffect::Excludes if part_asked && !part_on && thing_on => {
                Some(Obstacle::Clash(self.thing))
            }
            PartEffect::Excludes if thing_asked && part_on => Some(Obstacle::Clash(self.part)),
            PartEffect::Carries if part_leaves && thing_on => Some(match asked {
                None => Obstacle::NeededBy(self.thing),
                Some(_) => Obstacle::Clash(self.thing),
            }),
            PartEffect::Carries if thing_asked && !part_on => Some(Obstacle::Needs(self.part)),
            _ => None,
        }
    }
}

/// The sides a weapon takes the sight on as its second one.
pub(crate) fn second_sight(weapon: DictId, sight: DictId) -> Option<Sides> {
    let mut rows = SECOND_SIGHTS.iter();
    rows.find(|row| (row.weapon, row.sight) == (weapon, sight))
        .map(|row| row.sides)
}

impl Catalogue {
    /// The places the workshop has for an item, in its order. It opens on
    /// none that has no place.
    pub fn places(&self, host: &Entry) -> Vec<Place> {
        let of_its_kind = Place::of(host).iter().copied();
        let mut places: Vec<_> = of_its_kind.filter(|&p| self.has(host, p)).collect();
        places.sort_unstable();
        places
    }

    /// Whether anything goes in a place of the item's kind.
    fn has(&self, host: &Entry, place: Place) -> bool {
        match place {
            Place::FirstDecal => host.decal_places() > 0,
            Place::SecondDecal => host.decal_places() > 1,
            Place::WeaponCamouflage | Place::PieceCamouflage => {
                let own = |look: &Entry| look.kind == Kind::Camouflage;
                paintable(host) || self.partners(host.dict).any(own)
            }
            Place::SecondSight => SECOND_SIGHTS.iter().any(|row| row.weapon == host.dict),
            Place::Scope | Place::Muzzle | Place::Grip | Place::Part(_) => self
                .partners(host.dict)
                .any(|attachment| goes_in(attachment, place)),
        }
    }

    /// Whether a place of an item is for the thing, whatever else is fitted
    /// (`obstacle`).
    pub fn holds(&self, host: &Entry, place: Place, thing: &Entry) -> bool {
        Place::of(host).contains(&place)
            && match place {
                Place::FirstDecal => thing.kind == Kind::Decal && host.decal_places() > 0,
                Place::SecondDecal => thing.kind == Kind::Decal && host.decal_places() > 1,
                Place::WeaponCamouflage | Place::PieceCamouflage => {
                    thing.kind == Kind::Camouflage && self.paints(host, thing)
                }
                Place::SecondSight => second_sight(host.dict, thing.dict).is_some(),
                Place::Scope | Place::Muzzle | Place::Grip | Place::Part(_) => {
                    goes_in(thing, place) && self.goes_with(host.dict, thing.dict)
                }
            }
    }

    /// Whether the thing goes on the item at all.
    pub fn fits(&self, host: &Entry, thing: &Entry) -> bool {
        let mut places = Place::of(host).iter();
        places.any(|&place| self.holds(host, place, thing))
    }

    /// A camouflage made for some items goes on them alone, any other on all
    /// that take paint.
    fn paints(&self, host: &Entry, camouflage: &Entry) -> bool {
        if self.is_own_look(camouflage) {
            self.goes_with(host.dict, camouflage.dict)
        } else {
            paintable(host)
        }
    }

    /// What an attachment or a camouflage of some items' own goes on.
    pub fn hosts(&self, thing: &Entry) -> impl Iterator<Item = &Entry> {
        let hosts = self.entries().filter(|host| {
            self.goes_with(host.dict, thing.dict) || second_sight(host.dict, thing.dict).is_some()
        });
        // Their pairs are with their weapons too, but the workshop fits none.
        let built_in = thing.kind == Kind::Attachment(Attachment::BuiltIn);
        hosts.filter(move |_| !built_in)
    }

    /// The sight the weapon comes with.
    pub fn built_in_sight(&self, weapon: &Entry) -> Option<&Entry> {
        let mut partners = self.partners(weapon.dict);
        partners.find(|partner| partner.kind == Kind::Attachment(Attachment::BuiltIn))
    }
}

fn paintable(host: &Entry) -> bool {
    match &host.kind {
        Kind::Outfit { looks, .. } | Kind::Weapon { looks, .. } => looks.camouflage,
        _ => false,
    }
}

/// Whether it is an attachment for that place.
fn goes_in(thing: &Entry, place: Place) -> bool {
    let Kind::Attachment(attachment) = thing.kind else {
        return false;
    };
    match attachment {
        Attachment::Scope => place == Place::Scope,
        Attachment::Muzzle => place == Place::Muzzle,
        Attachment::Grip => place == Place::Grip,
        Attachment::Part(part) => place == Place::Part(part),
        Attachment::BuiltIn => false,
    }
}

/// What a player may carry in the two weapon slots, by the skills.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CarryRule {
    /// Deep Pockets: no second weapon.
    OneWeapon,
    OneTwoHanded,
    /// Terminator.
    TwoTwoHanded,
}

impl CarryRule {
    /// By `enable_second_weapon` and `allow_use_two_double_handed_weapons`.
    pub fn of(second_weapon: bool, two_long_weapons: bool) -> Self {
        match (second_weapon, two_long_weapons) {
            (false, _) => Self::OneWeapon,
            (true, false) => Self::OneTwoHanded,
            (true, true) => Self::TwoTwoHanded,
        }
    }

    /// Whether a weapon may be the second one beside the first.
    pub fn allows(self, first: Option<&Entry>, second: &Entry) -> bool {
        let long = |weapon: &Entry| {
            matches!(
                weapon.kind,
                Kind::Weapon {
                    two_handed: true,
                    ..
                }
            )
        };
        match self {
            Self::OneWeapon => false,
            Self::OneTwoHanded => !(long(second) && first.is_some_and(long)),
            Self::TwoTwoHanded => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::ids::tests::dict;
    use super::super::entry::tests::{kinds, read, row};
    use super::super::message::Message;
    use super::super::tables::{WEAPON_PARTS, WeaponPart};
    use super::*;
    use crate::Value;

    fn entry(row: &Value) -> Entry {
        read(row).unwrap()
    }

    /// The items with what the game pairs, as a loaded lobby has them.
    fn catalogue(items: Vec<Entry>, pairs: &[(&Entry, &Entry)]) -> Catalogue {
        let pairs = pairs.iter().map(|(one, other)| (one.dict, other.dict));
        let pairs = pairs.collect();
        let mut catalogue = Catalogue::default();
        catalogue.told(Message::Items(items));
        catalogue.told(Message::Compatible(pairs));
        catalogue
    }

    #[test]
    fn a_place_is_the_games_number_on_its_kind_of_item() {
        for (code, place) in Place::WEAPON.into_iter().enumerate() {
            assert_eq!(place.code(), code as u32);
            assert_eq!(Place::of_weapon(code as u32), Some(place));
        }
        assert_eq!(Place::of_piece(3), Some(Place::PieceCamouflage));
        assert_eq!(Place::of_weapon(3), Some(Place::Scope));
        assert_eq!((Place::of_piece(2), Place::of_weapon(14)), (None, None));
    }

    #[test]
    fn paint_goes_on_what_takes_it_and_an_own_look_on_its_items_alone() {
        let [helmet, gloves] = [kinds::helmet(), kinds::gloves()].map(|row| entry(&row));
        let [paint, own] = [154, 155].map(|id| entry(&row(id, 25, [1, 1])));
        let items = [&helmet, &gloves, &paint, &own].map(Entry::clone).into();
        let catalogue = catalogue(items, &[(&gloves, &own)]);
        for (host, look, goes) in [
            (&helmet, &paint, true),
            (&helmet, &own, false),
            (&gloves, &paint, false),
            (&gloves, &own, true),
        ] {
            assert_eq!(catalogue.fits(host, look), goes, "{look:?} on {host:?}");
            let place = Place::PieceCamouflage;
            assert_eq!(catalogue.holds(host, place, look), goes);
            assert!(!catalogue.holds(host, Place::WeaponCamouflage, look));
        }
        let decal = entry(&kinds::decal());
        assert!(catalogue.holds(&helmet, Place::FirstDecal, &decal));
        assert!(!catalogue.holds(&helmet, Place::SecondDecal, &decal));
        assert!(!catalogue.fits(&gloves, &decal));
        let camouflage = Place::PieceCamouflage;
        assert_eq!(catalogue.places(&helmet), [Place::FirstDecal, camouflage]);
        // Its own look alone opens the workshop on it.
        assert_eq!(catalogue.places(&gloves), [camouflage]);
        assert!(catalogue.places(&paint).is_empty());
        let hosts =
            |look: &Entry| -> Vec<_> { catalogue.hosts(look).map(|host| host.dict).collect() };
        assert_eq!((hosts(&own), hosts(&paint)), (vec![gloves.dict], vec![]));
    }

    #[test]
    fn a_weapon_takes_the_attachments_it_is_paired_with() {
        let rifle = entry(&kinds::rifle());
        let of = |id, kind| Entry {
            kind: Kind::Attachment(kind),
            ..entry(&row(id, 22, [1, 1]))
        };
        let stock = Attachment::Part(PartPlace::Stock);
        let fitting = [
            (of(3101, Attachment::Scope), Place::Scope),
            (of(3102, Attachment::Muzzle), Place::Muzzle),
            (of(3103, Attachment::Grip), Place::Grip),
            (of(3104, stock), Place::Part(PartPlace::Stock)),
        ];
        let other = of(3105, Attachment::Grip);
        let own = of(3106, Attachment::BuiltIn);
        let mut items = vec![rifle.clone(), other.clone(), own.clone()];
        items.extend(fitting.iter().map(|(thing, _)| thing.clone()));
        let mut pairs = vec![(&rifle, &own)];
        pairs.extend(fitting.iter().map(|(thing, _)| (&rifle, thing)));
        let catalogue = catalogue(items, &pairs);
        for (thing, place) in &fitting {
            assert!(catalogue.holds(&rifle, *place, thing));
            let mut others = Place::WEAPON.into_iter().filter(|other| other != place);
            assert!(!others.any(|other| catalogue.holds(&rifle, other, thing)));
            assert_eq!(catalogue.hosts(thing).next(), Some(&rifle));
        }
        assert!(!catalogue.fits(&rifle, &other));
        assert!(!catalogue.fits(&rifle, &own));
        assert_eq!(catalogue.hosts(&own).count(), 0);
        assert_eq!(catalogue.built_in_sight(&rifle), Some(&own));
        let mut window = vec![
            Place::FirstDecal,
            Place::SecondDecal,
            Place::WeaponCamouflage,
        ];
        window.extend(fitting.map(|(_, place)| place));
        let mut places = catalogue.places(&rifle);
        places.retain(|&place| place != Place::SecondSight);
        assert_eq!(places, window);
    }

    /// Over the game's own table: a second sight needs no pair.
    #[test]
    fn a_second_sight_goes_where_the_table_says() {
        let row = &SECOND_SIGHTS[0];
        let weapon = Entry {
            dict: row.weapon,
            ..entry(&kinds::rifle())
        };
        let sight = Entry {
            dict: row.sight,
            ..entry(&kinds::scope())
        };
        let catalogue = catalogue(vec![weapon.clone(), sight.clone()], &[]);
        assert!(catalogue.holds(&weapon, Place::SecondSight, &sight));
        assert!(!catalogue.holds(&weapon, Place::Scope, &sight));
        assert!(catalogue.places(&weapon).contains(&Place::SecondSight));
        assert_eq!(second_sight(row.weapon, row.sight), Some(row.sides));
        assert_eq!(second_sight(row.sight, row.weapon), None);
        assert_eq!(catalogue.hosts(&sight).next(), Some(&weapon));
    }

    fn rule(effect: PartEffect) -> PartRule {
        PartRule {
            weapon: dict(3),
            part: dict(40),
            part_place: PartPlace::Forend,
            effect,
            thing: dict(50),
            place: Place::Grip,
        }
    }

    #[test]
    fn what_a_part_excludes_is_on_only_without_it() {
        let rule = rule(PartEffect::Excludes);
        let forend = Place::Part(PartPlace::Forend);
        let (part, thing) = (Some(dict(40)), Some(dict(50)));
        let asked = |place, asked, on: [Option<DictId>; 2]| {
            rule.obstacle(place, asked, |place| match place {
                Place::Grip => on[1],
                _ if place == forend => on[0],
                _ => None,
            })
        };
        let clash = |id| Some(Obstacle::Clash(dict(id)));
        assert_eq!(asked(forend, part, [None, thing]), clash(50));
        assert_eq!(asked(Place::Grip, thing, [part, None]), clash(40));
        assert_eq!(asked(forend, part, [None, None]), None);
        assert_eq!(asked(forend, Some(dict(41)), [None, thing]), None);
        assert_eq!(asked(Place::Grip, None, [part, None]), None);
        assert_eq!(asked(Place::Muzzle, thing, [part, None]), None);
    }

    #[test]
    fn what_a_part_carries_is_on_only_with_it() {
        let rule = rule(PartEffect::Carries);
        let forend = Place::Part(PartPlace::Forend);
        let (part, thing) = (Some(dict(40)), Some(dict(50)));
        let asked = |place, asked, on: [Option<DictId>; 2]| {
            rule.obstacle(place, asked, |place| match place {
                Place::Grip => on[1],
                _ if place == forend => on[0],
                _ => None,
            })
        };
        let needed = Some(Obstacle::NeededBy(dict(50)));
        assert_eq!(asked(forend, None, [part, thing]), needed);
        let other = Some(dict(41));
        let clash = Some(Obstacle::Clash(dict(50)));
        assert_eq!(asked(forend, other, [part, thing]), clash);
        let needs = Some(Obstacle::Needs(dict(40)));
        assert_eq!(asked(Place::Grip, thing, [None, None]), needs);
        assert_eq!(asked(Place::Grip, thing, [part, None]), None);
        assert_eq!(asked(forend, None, [part, None]), None);
        assert_eq!(asked(Place::Grip, None, [part, thing]), None);
    }

    /// A weapon's parts stand in no way of each other.
    #[test]
    fn another_weapons_rules_do_not_count() {
        let WeaponPart {
            weapon,
            part,
            place,
            ..
        } = WEAPON_PARTS[0];
        let place = Place::Part(place);
        assert_eq!(obstacle(weapon, place, Some(part), |_| None), None);
        for rule in PART_RULES {
            let on = |place| (place == rule.place).then_some(rule.thing);
            let place = Place::Part(rule.part_place);
            let found = obstacle(rule.weapon, place, Some(rule.part), on);
            let excludes = rule.effect == PartEffect::Excludes;
            assert_eq!(found.is_some(), excludes, "{rule:?}");
            assert_eq!(obstacle(rule.thing, place, Some(rule.part), on), None);
        }
    }

    /// The server's `KitLayout::limit`.
    #[test]
    fn a_second_weapon_is_the_skills_matter() {
        let [long, short] = [kinds::rifle(), kinds::pistol()].map(|row| entry(&row));
        let takes = |rule: CarryRule| {
            [
                rule.allows(Some(&long), &long),
                rule.allows(Some(&long), &short),
                rule.allows(Some(&short), &long),
                rule.allows(None, &long),
            ]
        };
        assert_eq!(takes(CarryRule::of(true, false)), [false, true, true, true]);
        assert_eq!(takes(CarryRule::of(true, true)), [true; 4]);
        assert_eq!(takes(CarryRule::of(false, true)), [false; 4]);
    }
}
