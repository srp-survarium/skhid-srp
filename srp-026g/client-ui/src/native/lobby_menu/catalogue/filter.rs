//! The tabs of the inventory and the shop, and the filter buttons under them.
use super::attachment::Attachment;
use super::category::{Gun, Piece, Supply};
use super::entry::{Entry, Kind};
use super::fit::Place;
use super::tables::{FILTER_BUTTONS, FilterButton};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tab {
    All,
    Outfits,
    Weapons,
    Items,
    /// Attachments, looks and vouchers.
    Upgrades,
}

impl Tab {
    /// As they stand, from the left.
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Outfits,
        Self::Weapons,
        Self::Items,
        Self::Upgrades,
    ];

    /// Whether the tab shows the item while none of its filters is on. No
    /// list has rounds: they are chosen in the kit's drawer.
    pub fn lists(self, entry: &Entry) -> bool {
        let own = match entry.kind {
            Kind::Round { .. } => return false,
            Kind::Outfit { .. } => Self::Outfits,
            Kind::Weapon { .. } => Self::Weapons,
            Kind::Supply { .. } | Kind::Artefact => Self::Items,
            Kind::Attachment(_)
            | Kind::Camouflage
            | Kind::Decal
            | Kind::Voucher(_)
            | Kind::Silver
            | Kind::Gold => Self::Upgrades,
        };
        self == Self::All || self == own
    }

    /// Its buttons, from the left.
    pub fn filters(self) -> impl Iterator<Item = &'static FilterButton> {
        FILTER_BUTTONS.iter().filter(move |row| row.tab == self)
    }
}

/// What a filter button leaves in the list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Filter {
    Outfit(Piece),
    Weapon(Gun),
    Supply(Supply),
    Decals,
    Camouflages,
    Vouchers,
    Scopes,
    Muzzles,
    Grips,
    /// Weapons' own parts.
    Parts,
}

impl Filter {
    /// The workshop's page of a weapon's attachments sets these.
    pub const ATTACHMENTS: [Self; 4] = [Self::Scopes, Self::Muzzles, Self::Grips, Self::Parts];
    /// Its page of looks, and its only one on a piece, these.
    pub const LOOKS: [Self; 2] = [Self::Camouflages, Self::Decals];

    /// `None` for what no filter leaves: artefacts, money and rounds.
    pub fn of(entry: &Entry) -> Option<Self> {
        Some(match entry.kind {
            Kind::Outfit { piece, .. } => Self::Outfit(piece),
            Kind::Weapon { gun, .. } => Self::Weapon(gun),
            Kind::Supply { supply, .. } => Self::Supply(supply),
            Kind::Attachment(Attachment::Scope | Attachment::BuiltIn) => Self::Scopes,
            Kind::Attachment(Attachment::Muzzle) => Self::Muzzles,
            Kind::Attachment(Attachment::Grip) => Self::Grips,
            Kind::Attachment(Attachment::Part(_)) => Self::Parts,
            Kind::Camouflage => Self::Camouflages,
            Kind::Decal => Self::Decals,
            Kind::Voucher(_) => Self::Vouchers,
            Kind::Round { .. } | Kind::Artefact | Kind::Silver | Kind::Gold => return None,
        })
    }

    /// What a click on a place of the workshop sets.
    pub fn for_place(place: Place) -> Self {
        match place {
            Place::FirstDecal | Place::SecondDecal => Self::Decals,
            Place::WeaponCamouflage | Place::PieceCamouflage => Self::Camouflages,
            Place::Scope | Place::SecondSight => Self::Scopes,
            Place::Muzzle => Self::Muzzles,
            Place::Grip => Self::Grips,
            Place::Part(_) => Self::Parts,
        }
    }
}

/// The names `ShopFilters.tsv` has for the tabs and the filters.
pub(super) mod named {
    use super::*;

    pub const EQUIPMENT: Tab = Tab::Outfits;
    pub const WEAPONS: Tab = Tab::Weapons;
    pub const ITEMS: Tab = Tab::Items;
    pub const UPGRADES: Tab = Tab::Upgrades;

    pub const HELMETS: Filter = Filter::Outfit(Piece::Helmet);
    pub const MASKS: Filter = Filter::Outfit(Piece::Mask);
    pub const BODY_ARMOR: Filter = Filter::Outfit(Piece::Torso);
    pub const RIGS: Filter = Filter::Outfit(Piece::Back);
    pub const PANTS: Filter = Filter::Outfit(Piece::Legs);
    pub const GLOVES: Filter = Filter::Outfit(Piece::Gloves);
    pub const BOOTS: Filter = Filter::Outfit(Piece::Boots);
    pub const ASSAULT_RIFLES: Filter = Filter::Weapon(Gun::AssaultRifle);
    pub const SNIPER_RIFLES: Filter = Filter::Weapon(Gun::SniperRifle);
    pub const SHOTGUNS: Filter = Filter::Weapon(Gun::Shotgun);
    pub const SUBMACHINE_GUNS: Filter = Filter::Weapon(Gun::Submachine);
    pub const MACHINE_GUNS: Filter = Filter::Weapon(Gun::Machine);
    pub const PISTOLS: Filter = Filter::Weapon(Gun::Pistol);
    pub const MEDKITS: Filter = Filter::Supply(Supply::Medicine);
    pub const BOOBY_TRAPS: Filter = Filter::Supply(Supply::Trap);
    pub const GRENADES: Filter = Filter::Supply(Supply::Grenade);
    pub const DECALS: Filter = Filter::Decals;
    pub const CAMOUFLAGES: Filter = Filter::Camouflages;
    pub const VOUCHERS: Filter = Filter::Vouchers;
    pub const SCOPES: Filter = Filter::Scopes;
    pub const MUZZLE_DEVICES: Filter = Filter::Muzzles;
    pub const GRIPS: Filter = Filter::Grips;
    pub const OTHER_ATTACHMENTS: Filter = Filter::Parts;
}

#[cfg(test)]
mod tests {
    use super::super::entry::tests::{kinds, read};
    use super::*;

    /// `FiltersWindow.init` and `ItemFactory.filterGroup`.
    #[test]
    fn a_tab_lists_its_kinds_and_all_but_rounds_are_in_the_first() {
        for (row, tab, filter) in [
            (kinds::helmet(), Tab::Outfits, Some(named::HELMETS)),
            (kinds::rifle(), Tab::Weapons, Some(named::ASSAULT_RIFLES)),
            (kinds::grenade(), Tab::Items, Some(named::GRENADES)),
            (kinds::artefact(), Tab::Items, None),
            (kinds::scope(), Tab::Upgrades, Some(Filter::Scopes)),
            (
                kinds::camouflage(),
                Tab::Upgrades,
                Some(Filter::Camouflages),
            ),
            (kinds::decal(), Tab::Upgrades, Some(Filter::Decals)),
            (kinds::voucher(), Tab::Upgrades, Some(Filter::Vouchers)),
            (kinds::silver(), Tab::Upgrades, None),
        ] {
            let entry = read(&row).unwrap();
            let listed: Vec<_> = Tab::ALL.into_iter().filter(|t| t.lists(&entry)).collect();
            assert_eq!(listed, [Tab::All, tab], "{:?}", entry.kind);
            assert_eq!(Filter::of(&entry), filter, "{:?}", entry.kind);
            let button = filter.is_none_or(|filter| tab.filters().any(|b| b.filter == filter));
            assert!(button, "{:?}", entry.kind);
        }
        let round = read(&kinds::round()).unwrap();
        assert!(Tab::ALL.into_iter().all(|tab| !tab.lists(&round)));
        assert_eq!(Filter::of(&round), None);
        assert_eq!(Tab::All.filters().count(), 0);
    }

    #[test]
    fn each_kind_of_attachment_has_a_filter_and_a_place() {
        let filter = |attachment| {
            let mut entry = read(&kinds::scope()).unwrap();
            entry.kind = Kind::Attachment(attachment);
            Filter::of(&entry).unwrap()
        };
        use super::super::attachment::PartPlace::Stock;
        let kinds = [
            (Attachment::Scope, Place::Scope),
            (Attachment::Muzzle, Place::Muzzle),
            (Attachment::Grip, Place::Grip),
            (Attachment::Part(Stock), Place::Part(Stock)),
        ];
        assert_eq!(kinds.map(|(kind, _)| filter(kind)), Filter::ATTACHMENTS);
        let places = kinds.map(|(_, place)| Filter::for_place(place));
        assert_eq!(places, Filter::ATTACHMENTS);
        assert_eq!(filter(Attachment::BuiltIn), Filter::Scopes);
        assert_eq!(Filter::for_place(Place::SecondSight), Filter::Scopes);
        let looks = [Place::PieceCamouflage, Place::SecondDecal].map(Filter::for_place);
        assert_eq!(looks, Filter::LOOKS);
    }
}
