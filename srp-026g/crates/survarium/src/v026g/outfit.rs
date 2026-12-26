//! A man of the server's who is no common bot: a mission's people. He carries what the bots of his role
//! carry, and his clothes, his tier and his grenades can be his own.

use artefact_carry::keeper::Kind;
use calm_hold::Hold;
use srp_modifier_kinds::{SET_MODIFIER, SetLine, SetLines};
use weapon_modules::DictId;

use super::bot_skills::{self, BotSkillTier};
use super::clothes::{Clothes, Vest};
use super::dictionary::Dictionary;
use super::keeper;
use super::loadouts::{
    self, BOT_BANDAGES, BOT_GRENADE, BOT_MEDKIT, BOT_RADIO, BOT_SMOKE, BOT_TRAP, BotEquipment, BotKitItem,
    BotPocketKit, BotRole, BotTier, Loadout, RusherKits,
};
use super::match_msgs::static_info::MatchProfile;
use super::skills::MODIFIERS;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outfit {
    pub role: BotRole,
    pub tier: GearTier,
    /// The gun in his hands, in place of his role's. It takes the rounds of that one ([`Outfit::can_load_its_gun`]).
    pub gun: Option<OwnGun>,
    pub clothes: Clothes,
    /// Whether he carries hand grenades, as many as his pocket holds. None: as the bots of his role do.
    pub grenades: Option<bool>,
    /// Whether he carries one smoke grenade. None: none, as the bots of his role.
    pub smoke: Option<bool>,
    /// The line that makes him tougher than his gear does ([`srp_modifier_kinds::tough_line`]).
    pub tough: Option<SetLine>,
    /// The artefact that he carries from the match's start, his own.
    pub artefact: Option<Kind>,
}

/// A gun by the dictionary's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnGun(&'static str);

impl OwnGun {
    /// None if the game has none of this name for the first weapon's place.
    pub fn named(name: &str) -> Option<OwnGun> {
        let dictionary = Dictionary::shared();
        let item = dictionary.item_named(name).filter(|item| dictionary.fits(item.dict_id, WEAPON));
        item.map(|item| OwnGun(&item.name))
    }
}

/// The profile slot of the first weapon, and that of its rounds.
const WEAPON: u8 = 7;
const ROUNDS: u8 = 8;

/// The tier of a man's gear in a match that has a tier of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GearTier {
    /// So many above the match's, and the last one if there are not so many.
    Above(i64),
    /// This one in every match.
    Always(BotTier),
}

impl GearTier {
    fn in_match_of(self, tier: BotTier) -> BotTier {
        match self {
            GearTier::Above(tiers) => tier.up(tiers),
            GearTier::Always(own) => own,
        }
    }
}

/// A gun and its rounds by the dictionary's names.
type Arms = (&'static str, &'static str);

/// What a man carries for a role's gun that a calm man cannot hold: his left hand has no place on one that is
/// too short, or that has a grip before it. It is a gun of his level that comes near to the other by its damage
/// through the level's armour, and is heard as far: the silenced ones to 80 m, the others to 240 m.
fn in_place_of(gun: &str, tier: BotTier) -> Arms {
    match (tier, gun) {
        (BotTier::High, "sr3m" | "kriss_vector") => ("val", "ammo_sp6"),
        (BotTier::High, _) => ("ak_12", "ammo_6.5x39"),
        (BotTier::Low | BotTier::Six | BotTier::Mid, _) => ("ump45", "ammo_45acp"),
    }
}

/// Whether a calm man's hands have a place on the gun (docs/notes/calm_walk.md): at another his wrist would fold.
fn has_a_hold(gun: u16) -> bool {
    DictId::new(gun).and_then(Hold::of).is_some()
}

/// The kit's own gun and rounds changed for these, as many bags of rounds as before.
fn take(items: &mut [BotKitItem], (gun, rounds): Arms) {
    for item in items {
        // The upgrades are of the gun that he leaves behind.
        if item.slot == WEAPON {
            (item.name, item.mods) = (gun, &[]);
        } else if item.slot == ROUNDS {
            let bags = item.count / loadouts::ammo_max(item.name, 1).max(1);
            (item.name, item.count) = (rounds, loadouts::ammo_max(rounds, bags));
        }
    }
}

/// The profile of a body that goes by this name in a match of this tier: one kit for each outfit in which somebody has it, by
/// the outfits' order.
pub fn profile(name: &str, team: u8, outfits: &[Outfit], tier: BotTier, rushers: RusherKits) -> MatchProfile {
    let kits: Vec<_> = outfits.iter().map(|outfit| outfit.worn(tier, rushers)).collect();
    let kits = kits.iter().map(|(kit, skills)| (kit, *skills));
    let mut profile = MatchProfile::from_kits(name, team, kits, Dictionary::shared(), 1);
    for (kit, outfit) in profile.kits.iter_mut().zip(outfits) {
        outfit.give_his_own(&mut kit.modifiers);
    }
    profile
}

impl Outfit {
    /// What is his beside the clothes, written into his kit's modifiers. A set that he wears whole may
    /// have taken both lines; [`Self::has_room_to_be_tough`] says so beforehand.
    fn give_his_own(&self, modifiers: &mut [f32; MODIFIERS]) {
        if let Some(line) = self.tough
            && let Ok(set) = SetLines::parse(modifiers[SET_MODIFIER])
            && let Some(both) = set.with(line)
        {
            modifiers[SET_MODIFIER] = both.modifier();
        }
        if let Some(kind) = self.artefact {
            keeper::hand_own(modifiers, kind);
        }
    }

    /// Whether his kit's block has a place for his toughness in a match of every tier.
    pub fn has_room_to_be_tough(&self, rushers: RusherKits) -> bool {
        let Some(line) = self.tough else { return true };
        BotTier::ALL.into_iter().all(|tier| {
            let (kit, skills) = self.worn(tier, rushers);
            let block = loadouts::kit_block(&skills, kit.items.iter().map(|item| item.dict_id));
            SetLines::parse(block[SET_MODIFIER]).is_ok_and(|set| set.with(line).is_some())
        })
    }

    /// The kit of the man who wears it, in a match of this tier: the first of his role's; and the skills of his tier,
    /// whatever the level of a piece of his own is.
    fn worn(&self, tier: BotTier, rushers: RusherKits) -> (Loadout, [f32; MODIFIERS]) {
        let tier = self.tier.in_match_of(tier);
        let equipment = BotEquipment::of(tier, rushers);
        let skills = BotSkillTier::for_gear_level(*tier.levels().end()).modifiers();
        // Whoever would be too heavy to run wears a lighter vest.
        let mut lighter = [Vest::Medium, Vest::Light].into_iter();
        let mut kit = self.kit(equipment, self.clothes.vest);
        while !runs(&kit, &skills)
            && let Some(vest) = lighter.next()
        {
            kit = self.kit(equipment, Some(vest));
        }
        (kit, skills)
    }

    /// Whether his own gun takes the rounds of his kit, whatever tier the match has.
    pub fn can_load_its_gun(&self, rushers: RusherKits) -> bool {
        self.kits(rushers).iter().all(|kit| {
            let [gun, rounds] = [WEAPON, ROUNDS].map(|slot| kit.slot(slot));
            gun.zip(rounds).is_some_and(|(gun, rounds)| Dictionary::shared().compatible(gun.dict_id, rounds.dict_id))
        })
    }

    /// Which of the guns of his kits, whatever tier the match has, a calm man's hands have no place on.
    pub fn guns_without_a_hold(&self, rushers: RusherKits) -> impl Iterator<Item = &'static str> + use<> {
        let guns = self.kits(rushers).into_iter().filter_map(|kit| kit.slot(WEAPON).map(|gun| gun.dict_id));
        guns.filter(|&gun| !has_a_hold(gun)).filter_map(|gun| Dictionary::shared().item(gun).map(|item| item.name.as_str()))
    }

    /// His kit in a match of each tier.
    fn kits(&self, rushers: RusherKits) -> [Loadout; BotTier::ALL.len()] {
        BotTier::ALL.map(|tier| self.kit(BotEquipment::of(self.tier.in_match_of(tier), rushers), None))
    }

    fn kit(&self, equipment: BotEquipment, vest: Option<Vest>) -> Loadout {
        let clothes = Clothes {
            vest,
            ..self.clothes.clone()
        };
        let pockets = BotPocketKit::default();
        let [new, upgrades] = [loadouts::new_kit(), loadouts::upgrades_on()];
        let mut items =
            loadouts::kit_items(equipment, self.role, 0, &clothes, new, upgrades, pockets);
        if let Some(OwnGun(name)) = self.gun {
            // It takes the rounds of his role's gun. The upgrades are of the gun that he leaves behind.
            let gun = items.iter_mut().filter(|item| item.slot == WEAPON);
            gun.for_each(|gun| (gun.name, gun.mods) = (name, &[]));
        } else {
            let own = items.iter().find(|item| item.slot == WEAPON).expect("a kit has a gun").name;
            if !Dictionary::shared().item_named(own).is_some_and(|gun| has_a_hold(gun.dict_id)) {
                take(&mut items, in_place_of(own, equipment.tier));
            }
        }
        match self.grenades {
            Some(true) => give_grenades(&mut items),
            Some(false) => items.retain(|item| !loadouts::is_grenade(item.name)),
            None => {}
        }
        if self.smoke == Some(true) {
            give_a_smoke(&mut items);
        }
        loadouts::bot_loadout(&items, pockets.store)
    }
}

/// Whether the game lets a man with this kit run: at the most that he can carry it does not.
fn runs(kit: &Loadout, skills: &[f32; MODIFIERS]) -> bool {
    let modifiers = loadouts::kit_block(skills, kit.items.iter().map(|item| item.dict_id));
    kit.weight() < bot_skills::carry_capacity(kit, &modifiers)
}

/// It takes the pocket of what he misses least, after his hand grenades: the key that throws takes the first of the two.
fn give_a_smoke(items: &mut [BotKitItem]) {
    let grenade = items.iter().position(|item| item.name == BOT_GRENADE.name);
    let after = grenade.map(|at| items[at].slot);
    let mut least = [BOT_TRAP, BOT_RADIO, BOT_BANDAGES].into_iter();
    let at = least.find_map(|given| {
        items.iter().position(|item| item.name == given.name && after.is_none_or(|grenade| item.slot > grenade))
    });
    if let Some(at) = at {
        items[at] = BotKitItem { slot: items[at].slot, ..BOT_SMOKE };
    }
}

/// If he has none, they take the pocket of what he misses least.
fn give_grenades(items: &mut [BotKitItem]) {
    if items.iter().any(|item| item.name == BOT_GRENADE.name) {
        return;
    }
    let mut least = [BOT_TRAP, BOT_RADIO, BOT_BANDAGES, BOT_MEDKIT].into_iter();
    let at = least.find_map(|given| items.iter().position(|item| item.name == given.name));
    if let Some(at) = at {
        items[at] = BotKitItem {
            slot: items[at].slot,
            count: loadouts::frag_units_in_a_pocket(),
            ..BOT_GRENADE
        };
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use srp_modifier_kinds::{SrpModifier, tough_line};

    use super::*;
    use crate::v026g::skills::modifier_index;
    use crate::v026g::clothes::{BarePart, OwnPiece};
    use crate::v026g::loadouts::{POCKET_SLOTS, RusherKit, SlotItem, bot_profile, category};

    const PACK: usize = 3;
    const GUN: usize = WEAPON as usize;

    fn roles_and_tiers() -> impl Iterator<Item = (BotRole, BotTier)> {
        let roles = BotRole::ALL.into_iter();
        roles.flat_map(|role| BotTier::ALL.map(|tier| (role, tier)))
    }

    /// The outfit of his role with these pieces of his own.
    fn with_own(role: BotRole, own: &[&str]) -> Outfit {
        let own = own.iter().map(|name| OwnPiece::named(name).unwrap());
        Outfit {
            role,
            tier: GearTier::Above(0),
            gun: None,
            clothes: Clothes {
                own: own.collect(),
                ..Clothes::default()
            },
            grenades: None,
            smoke: None,
            tough: None,
            artefact: None,
        }
    }

    fn with_the_gun(role: BotRole, gun: &str) -> Outfit {
        Outfit { gun: Some(OwnGun::named(gun).unwrap()), ..with_own(role, &[]) }
    }

    impl Outfit {
        fn worn_by_scar(&self, tier: BotTier) -> MatchProfile {
            profile("Scar", 1, std::slice::from_ref(self), tier, RusherKits::default())
        }
    }

    fn held(profile: &MatchProfile, slot: usize) -> Option<&'static str> {
        let (index, _) = profile.kits[0].slots[slot]?;
        let item = Dictionary::shared().item(profile.items[usize::from(index)].dict_id)?;
        Some(&item.name)
    }

    #[test]
    fn a_man_has_his_own_name_and_one_kit_with_the_gun_of_his_role() {
        for (role, tier) in roles_and_tiers() {
            let man = with_own(role, &["edge_back_6"]).worn_by_scar(tier);
            assert_eq!(
                (man.name.as_str(), man.team, man.kits.len()),
                ("Scar", 1, 1)
            );
            let equipment = BotEquipment::of(tier, RusherKits::default());
            let bot = bot_profile(1, 1, role, equipment);
            let [his, his_roles] = [&man, &bot].map(|who| held(who, GUN).expect("a gun"));
            let holds_it = has_a_hold(Dictionary::shared().item_named(his_roles).unwrap().dict_id);
            assert_eq!(his == his_roles, holds_it, "{role} {tier}: {his}, {his_roles}");
            assert_eq!(held(&man, PACK), Some("edge_back_6"));
        }
    }

    /// The rifles of these two tiers have the same rounds, and that of the third has others.
    #[test]
    fn a_man_with_a_gun_of_his_own_has_it_if_it_takes_the_rounds_of_his_kit() {
        let with_a_rifle = |tier| Outfit { tier, ..with_the_gun(BotRole::Support, "ak_74n") };
        for tier in [BotTier::Low, BotTier::Six] {
            let man = with_a_rifle(GearTier::Always(tier));
            assert!(man.can_load_its_gun(RusherKits::default()));
            assert_eq!(held(&man.worn_by_scar(BotTier::High), GUN), Some("ak_74n"));
        }
        for tier in [GearTier::Always(BotTier::Mid), GearTier::Above(0)] {
            assert!(!with_a_rifle(tier).can_load_its_gun(RusherKits::default()));
        }
        assert!(with_own(BotRole::Support, &[]).can_load_its_gun(RusherKits::default()), "his role's own");
        assert_eq!([OwnGun::named("ak_74m_of_nobody"), OwnGun::named("edge_back_6")], [None; 2]);
    }

    /// The rushers of a match have the kit that the lobby is set to, and its rounds are what a gun must take.
    #[test]
    fn a_gun_is_loaded_by_the_rushers_kit_that_the_match_gives() {
        let of_mid = |gun| Outfit { tier: GearTier::Always(BotTier::Mid), ..with_the_gun(BotRole::Rusher, gun) };
        let [submachine_gun, shotgun] = ["ump45", "spas_12"].map(of_mid);
        let loads = |kits| [&submachine_gun, &shotgun].map(|man| man.can_load_its_gun(kits));
        assert_eq!(loads(RusherKits::owners()), [true, false]);
        assert_eq!(loads(RusherKits::both(RusherKit::Control)), [false, true]);
    }

    #[test]
    fn the_gun_of_his_role_is_loaded_by_its_own_kit() {
        for (kits, (role, tier)) in
            [RusherKits::owners(), RusherKits::default()].into_iter().flat_map(|kits| roles_and_tiers().map(move |man| (kits, man)))
        {
            let gun = held(&bot_profile(1, 1, role, BotEquipment::of(tier, kits)), GUN).expect("a bot has a gun");
            let man = Outfit { tier: GearTier::Always(tier), ..with_the_gun(role, gun) };
            assert!(man.can_load_its_gun(kits), "{role} {tier} {gun}");
        }
    }

    /// A pack of the highest level on a man of the lowest tier.
    #[test]
    fn a_piece_of_a_higher_level_gives_nobody_the_skills_of_that_level() {
        let skills = |own: &[&str]| {
            let man = with_own(BotRole::Support, own).worn_by_scar(BotTier::Low);
            man.kits[0].modifiers
        };
        assert_eq!(skills(&["edge_back_6"]), skills(&[]));
    }

    #[test]
    fn a_man_a_tier_above_has_its_gun_and_nobody_is_above_the_last_tier() {
        let gun = |tiers, tier| {
            let outfit = Outfit {
                tier: GearTier::Above(tiers),
                ..with_own(BotRole::Support, &[])
            };
            held(&outfit.worn_by_scar(tier), GUN)
        };
        assert_eq!(gun(1, BotTier::Six), gun(0, BotTier::Mid));
        assert_ne!(gun(1, BotTier::Six), gun(0, BotTier::Six));
        assert_eq!(gun(1, BotTier::High), gun(0, BotTier::High));
        assert_eq!(gun(i64::MAX, BotTier::Low), gun(0, BotTier::High));
        assert_eq!(gun(i64::MIN, BotTier::High), gun(0, BotTier::Low));
    }

    #[test]
    fn a_man_with_one_tier_has_the_same_outfit_in_every_match() {
        let of_the_match = with_own(BotRole::Support, &[]);
        let one_tier = Outfit {
            tier: GearTier::Always(BotTier::Mid),
            ..of_the_match.clone()
        };
        let mid = of_the_match.worn_by_scar(BotTier::Mid);
        for tier in BotTier::ALL {
            assert_eq!(one_tier.worn_by_scar(tier), mid, "{tier}");
        }
    }

    #[test]
    fn a_calm_hold_is_made_for_every_gun_of_every_role() {
        let of_matches = RusherKit::ALL.into_iter().filter(|kit| !kit.bench_only()).map(RusherKits::both);
        let without: BTreeSet<_> = of_matches
            .flat_map(|rushers| BotRole::ALL.map(|role| with_own(role, &[]).guns_without_a_hold(rushers)))
            .flatten()
            .collect();
        assert!(without.is_empty(), "no row in crates/calm-hold: {without:?}");
        let with_a_short_one = with_the_gun(BotRole::Support, "sr3m");
        assert_eq!(with_a_short_one.guns_without_a_hold(RusherKits::default()).next(), Some("sr3m"));
    }

    #[test]
    fn a_tough_man_with_an_artefact_has_both_in_his_kit_and_the_clothes_of_anybody() {
        let plain = with_own(BotRole::Support, &[]);
        let tough = Outfit { tough: tough_line(2.0), artefact: Some(Kind::Onyx), ..plain.clone() };
        assert!(tough.has_room_to_be_tough(RusherKits::default()));
        for tier in BotTier::ALL {
            let [plain, tough] = [&plain, &tough].map(|outfit| outfit.worn_by_scar(tier));
            assert_eq!(tough.items, plain.items);
            let [was, is] = [&plain, &tough].map(|who| who.kits[0].modifiers);
            let lines = SetLines::parse(is[SET_MODIFIER]).expect("lines");
            assert_eq!(lines.get(SrpModifier::HitDamage), -0.5, "{tier}");
            let [slots, power] = ["artefact_slots", "artefact_power"].map(|name| modifier_index(name).expect("a modifier"));
            assert_eq!(is[slots], was[slots] + 1.0, "a container of its own");
            assert_eq!(is[power] as u32 >> 9 & 7, u32::from(Kind::Onyx.draw()));
        }
    }

    /// A man of a faction in a heavy vest, with a bare head and hands and nothing on his back.
    #[test]
    fn a_tough_man_in_a_heavy_vest_of_a_faction_with_bare_parts_has_room_and_looks_the_same() {
        let loners = Dictionary::shared().faction_named("loners").expect("a faction");
        let plain = Outfit {
            tier: GearTier::Always(BotTier::of_gear(6)),
            clothes: Clothes {
                faction: Some(loners),
                vest: Some(Vest::Heavy),
                mask: Some(false),
                bare: vec![BarePart::Helmet, BarePart::Back, BarePart::Gloves],
                ..Clothes::default()
            },
            ..with_own(BotRole::Flanker, &[])
        };
        let tough = Outfit { tough: tough_line(2.75), ..plain.clone() };
        assert!(tough.has_room_to_be_tough(RusherKits::default()));
        for tier in BotTier::ALL {
            let [plain, tough] = [&plain, &tough].map(|outfit| outfit.worn_by_scar(tier));
            assert_eq!(tough.items, plain.items, "{tier}");
            let lines = SetLines::parse(tough.kits[0].modifiers[SET_MODIFIER]).expect("lines");
            assert!(lines.get(SrpModifier::HitDamage) < -0.5, "{tier}");
        }
    }

    /// A pistol is held in one hand, so a calm man keeps whichever he was given.
    #[test]
    fn a_calm_man_can_hold_every_pistol() {
        let pistols = Dictionary::shared().items.iter().filter(|item| item.category == category::PISTOLS);
        let without: Vec<_> = pistols.filter(|item| !has_a_hold(item.dict_id)).map(|item| &item.name).collect();
        assert!(without.is_empty(), "no row in crates/calm-hold: {without:?}");
    }

    /// Whatever the rusher of the bots wears.
    #[test]
    fn a_gun_that_a_calm_man_cannot_hold_is_another_of_his_level_with_its_own_rounds() {
        let arms = |role, tier, kit| {
            let man = profile("Scar", 1, &[with_own(role, &[])], tier, RusherKits::both(kit));
            [GUN, usize::from(ROUNDS)].map(|slot| held(&man, slot).expect("a gun and its rounds"))
        };
        let [ump45, val, ak_12] = [["ump45", "ammo_45acp"], ["val", "ammo_sp6"], ["ak_12", "ammo_6.5x39"]];
        assert_eq!(arms(BotRole::Flanker, BotTier::Mid, RusherKit::Control), ump45, "a PP-2000");
        assert_eq!(arms(BotRole::Flanker, BotTier::High, RusherKit::Control), val, "an SR-3M");
        for kit in [RusherKit::Smg, RusherKit::Alt] {
            assert_eq!(arms(BotRole::Rusher, BotTier::Mid, kit), ump45, "{kit:?}");
        }
        assert_eq!(arms(BotRole::Rusher, BotTier::Mid, RusherKit::Pistol)[0], "fort_17", "a pistol is his to keep");
        assert_eq!(in_place_of("fn_p90", BotTier::High).0, "ak_12");
    }

    /// The PP-2000 of his role is exchanged with its rounds, and the Vityaz takes the PP-2000's.
    #[test]
    fn a_gun_of_his_own_has_the_rounds_of_his_role_and_not_of_the_exchange() {
        let man = Outfit { tier: GearTier::Always(BotTier::Mid), ..with_the_gun(BotRole::Flanker, "vityaz") };
        assert!(man.can_load_its_gun(RusherKits::default()));
        let his_roles = bot_profile(1, 1, BotRole::Flanker, BotEquipment::of(BotTier::Mid, RusherKits::default()));
        let rounds = |who: &MatchProfile| held(who, usize::from(ROUNDS));
        assert_eq!(rounds(&man.worn_by_scar(BotTier::Mid)), rounds(&his_roles));
        assert_eq!(man.guns_without_a_hold(RusherKits::default()).next(), None);
    }

    #[test]
    fn a_man_carries_hand_grenades_or_none_as_he_is_told() {
        for (role, tier) in roles_and_tiers() {
            let pockets = |grenades| {
                let outfit = Outfit {
                    grenades,
                    ..with_own(role, &[])
                };
                let man = outfit.worn_by_scar(tier);
                let pockets = POCKET_SLOTS.map(|slot| held(&man, usize::from(slot)));
                let grenades = pockets.iter().flatten();
                grenades.filter(|&&name| name == BOT_GRENADE.name).count()
            };
            assert_eq!([pockets(Some(true)), pockets(Some(false))], [1, 0]);
        }
    }

    /// With the heaviest vest of the Fringe Settlers, of 15 kg, most of their men of the highest tier
    /// would only walk.
    #[test]
    fn nobody_is_dressed_too_heavily_to_run() {
        let factions = Dictionary::shared().factions.iter();
        let weights = [Vest::Light, Vest::Medium, Vest::Heavy].map(Some);
        let vests = || weights.into_iter().chain([None]);
        for (faction, vest) in factions.flat_map(|faction| vests().map(move |vest| (faction, vest)))
        {
            for (role, tier) in roles_and_tiers() {
                let outfit = Outfit {
                    clothes: Clothes {
                        faction: Some(faction),
                        vest,
                        mask: Some(true),
                        ..Clothes::default()
                    },
                    ..with_own(role, &[])
                };
                let man = outfit.worn_by_scar(tier);
                let slots = man.kits[0].slots.iter().zip(0..);
                let items = slots.filter_map(|(held, slot)| {
                    let (index, count) = (*held)?;
                    let item = &man.items[usize::from(index)];
                    let mods = item.modifications.iter().map(|&(id, _)| id);
                    Some(SlotItem {
                        slot,
                        dict_id: item.dict_id,
                        count: count.into(),
                        stored: 1,
                        mods: mods.collect::<Vec<u32>>().leak(),
                    })
                });
                let kit = Loadout {
                    items: items.collect(),
                };
                let capacity = bot_skills::carry_capacity(&kit, &man.kits[0].modifiers);
                let weight = kit.weight();
                assert!(
                    weight < capacity,
                    "{} {role} {tier} {vest:?}: {weight} of {capacity} kg",
                    faction.word()
                );
            }
        }
    }
}
