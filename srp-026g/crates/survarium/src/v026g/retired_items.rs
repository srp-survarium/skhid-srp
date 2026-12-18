//! The items no longer in the game (`docs/notes/golden_weapons.md`, "Retired copies"): the golden
//! and premium copies and the paint twins the owner folded into their plain items (2026-12-04 to
//! 2026-12-16), the scope variants made for those copies alone, and the PPSh-41 "Drum", the PPSh
//! with the drum, a magazine part of the PPSh's since 2026-12-17 (`docs/notes/weapon-parts.md`): an
//! owned one goes through the v101 form at load and becomes a PPSh with the drum fitted. Their entries are
//! gone (`scripts/content-edit/retired-items-1.json`, the owner, 2026-12-17; the Drum's, pack
//! weapons-069@20); their ids stay here.
//!
//! What saved data still names a copy by (an account, a preset's slot, a kept results screen, the
//! match history of before) is made its plain item when it is read
//! (`session::v026g::items_rules::retired_items_to_plain`), and its owner gets its look once. An
//! id of this table is never an item again: the start refuses game data that has one ([`check`]).

use super::dictionary::Dictionary;
use super::game_data::GameDataError;

/// A copy no longer in the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Retired {
    pub copy: u16,
    /// Its replacement. For the PPSh drum this is a historical form, subsequently
    /// resolved through the same game data as a v101 gun.
    pub plain: u16,
    /// Its look, the plain item's own camouflage, given once to its owner; none for the first
    /// eleven, retired before the looks were made.
    pub look: Option<u16>,
}

const fn copy(copy: u16, plain: u16, look: Option<u16>) -> Retired {
    Retired { copy, plain, look }
}

/// By `copy`; the revision that retired each.
#[rustfmt::skip]
pub const COPIES: &[Retired] = &[
    copy(332, 88, None),         // kiparis_premium -> kiparis, revision 83
    copy(333, 55, None),         // uzi_premium -> uzi, 83
    copy(334, 19, None),         // vityaz_premium -> vityaz, 83
    copy(335, 308, None),        // vss_premium -> vss, 83
    copy(336, 309, Some(3348)),  // sr3m_premium -> sr3m, 88
    copy(337, 108, None),        // izh_27_lancaster_premium -> izh_27_lancaster, 83
    copy(338, 306, None),        // ak_74n_premium -> ak_74n, 83
    copy(345, 325, None),        // scav_torso_4_premium -> scav_torso_4, 83
    copy(346, 326, None),        // scav_legs_4_premium -> scav_legs_4, 83
    copy(352, 351, None),        // bm_torso_4_premium -> bm_torso_4, 83
    copy(354, 353, None),        // bm_legs_4_premium -> bm_legs_4, 83
    copy(905, 824, Some(3400)),  // scav_torso_6_premium -> scav_torso_6, 90
    copy(906, 827, Some(3401)),  // scav_legs_6_premium -> scav_legs_6, 90
    copy(907, 347, Some(3402)),  // bm_torso_5_premium -> bm_torso_5, 90
    copy(908, 349, Some(3403)),  // bm_legs_5_premium -> bm_legs_5, 90
    copy(909, 882, Some(3404)),  // bm_torso_8_premium -> bm_torso_8, 90
    copy(910, 883, Some(3405)),  // bm_legs_8_premium -> bm_legs_8, 90
    copy(911, 754, Some(3406)),  // ren_torso_8_premium -> ren_torso_8, 90
    copy(912, 755, Some(3407)),  // ren_legs_8_premium -> ren_legs_8, 90
    copy(913, 132, Some(3408)),  // ren_torso_3_premium -> ren_torso_3, 90
    copy(914, 130, Some(3409)),  // ren_legs_3_premium -> ren_legs_3, 90
    copy(915, 208, Some(3410)),  // ren_torso_4_premium -> ren_torso_4, 90
    copy(916, 210, Some(3411)),  // ren_legs_4_premium -> ren_legs_4, 90
    copy(917, 83, Some(3412)),   // edge_torso_1_premium -> edge_hunter_torso_1, 90
    copy(918, 84, Some(3413)),   // edge_legs_1_premium -> edge_hunter_legs_1, 90
    copy(919, 203, Some(3414)),  // edge_torso_4_premium -> edge_torso_4, 90
    copy(920, 204, Some(3415)),  // edge_legs_4_premium -> edge_legs_4, 90
    copy(921, 742, Some(3416)),  // edge_torso_7_premium -> edge_torso_7, 90
    copy(922, 743, Some(3417)),  // edge_legs_7_premium -> edge_legs_7, 90
    copy(928, 927, Some(3418)),  // scav_toro_8_premium -> scav_toro_8, 90
    copy(939, 938, Some(3419)),  // scav_legs_8_premium -> scav_legs_8, 90
    copy(977, 196, Some(3420)),  // edge_torso_5_special -> edge_torso_5, 90
    copy(978, 197, Some(3421)),  // edge_legs_5_special -> edge_legs_5, 90
    copy(1863, 351, Some(3422)), // eq046_blackmarket_torso_2_premium -> bm_torso_4, 90
    copy(1878, 1002, Some(3423)), // eq069_snow_20_torso_7 -> eq046_renesanse_torso_7, 100
    copy(1879, 1001, Some(3424)), // eq069_snow_20_legs_7 -> eq046_renesanse_legs_7, 100
    copy(1880, 1000, Some(3425)), // eq069_snow_20_gloves_7 -> eq046_renesanse_gloves_7, 100
    copy(1881, 999, Some(3426)), // eq069_snow_20_boots_7 -> eq046_renesanse_boots_7, 100
    copy(1883, 1003, Some(3427)), // eq069_snow_20_helmet_7 -> eq046_renesanse_helmet_7, 100
    copy(2221, 2220, Some(3361)), // mp7_silencer -> mp7, 90
    copy(2222, 2220, Some(3307)), // wpn_mp7_silencer_special -> mp7, 83
    copy(2226, 2225, Some(3355)), // vepr_12_premium -> vepr_12, 88
    copy(2228, 2227, Some(3359)), // saiga_12_premium -> saiga_12, 88
    copy(2231, 2230, Some(3356)), // neostead -> neostead_2, 88
    copy(2241, 80, Some(3360)),  // akmn_premium -> akmn, 88
    copy(2242, 80, Some(3354)),  // akmn_premium_2 -> akmn, 88
    copy(2243, 13, Some(3353)),  // ak_74u_premium -> ak_74u, 88
    copy(2244, 216, Some(3351)), // vepr_premium -> vepr, 88
    copy(2245, 363, Some(3346)), // ak_12_premium -> ak_12, 88
    copy(2246, 109, Some(3357)), // sks_premium -> sks, 88
    copy(2247, 109, Some(3352)), // sks_premium_2 -> sks, 88
    copy(2248, 305, Some(3347)), // vsk_94_premium -> vsk_94, 88
    copy(2249, 14, Some(3350)),  // rem_700_premium -> rem_700, 88
    copy(2250, 365, Some(3362)), // vssk_camo -> vssk, 90
    copy(2251, 108, Some(3358)), // izh_27_lancaster_premium_2 -> izh_27_lancaster, 88
    copy(2252, 55, Some(3349)),  // uzi_premium_2 -> uzi, 88
    copy(2295, 3853, None),      // ppsh_drum -> ppsh_parts_3853 (the PPSh wearing the drum), 101
];

/// The scope variants of the copies (`fitn_<optic>_<copy>`): no account holds one as an item (a
/// scope's record names its scope item since revision 68), so nothing becomes of them.
#[rustfmt::skip]
pub const VARIANTS: &[u16] = &[
    2412, 2414, 2416, 2420, 2422, 2427, 2429, 2442, 2446, 2447, 2448, 2449, 2450, 2451, 2452, 2453,
    2454, 2455, 2456, 2457, 2458, 2459, 2460, 2461, 2462, 2463, 2464, 2465, 2466, 2467, 2468,
];

/// The copy `dict_id` names, if it is one.
pub fn copy_of(dict_id: u16) -> Option<&'static Retired> {
    COPIES.binary_search_by_key(&dict_id, |retired| retired.copy).ok().map(|at| &COPIES[at])
}

/// Whether `dict_id` is an item no longer in the game.
pub fn is_retired(dict_id: u16) -> bool {
    copy_of(dict_id).is_some() || VARIANTS.binary_search(&dict_id).is_ok()
}

/// `dict_id`, or the plain item of the copy it names.
pub fn current(dict_id: u16) -> u16 {
    copy_of(dict_id).map_or(dict_id, |retired| retired.plain)
}

/// The live id for a copy or historical form. The PPSh drum sold before v101
/// and its v101 form have the same legacy selection and therefore the same base.
pub fn current_in(dictionary: &Dictionary, dict_id: u16) -> u16 {
    let replacement = current(dict_id);
    dictionary.legacy_parts(replacement).map_or(replacement, |(base, _)| base)
}

/// The start's check of the game data's `dictionary`: no entry has a retired id, and each copy's
/// plain item and look are there, the look the plain item's own camouflage.
pub fn check(dictionary: &Dictionary) -> Result<(), GameDataError> {
    check_in(COPIES, VARIANTS, dictionary).map_err(|why| GameDataError(format!("retired items: {why}")))
}

fn check_in(copies: &[Retired], variants: &[u16], dictionary: &Dictionary) -> Result<(), String> {
    if !copies.is_sorted_by_key(|retired| retired.copy) || !variants.is_sorted() {
        return Err("the table is not sorted".into());
    }
    let ids = copies.iter().map(|retired| retired.copy).chain(variants.iter().copied());
    for id in ids {
        if let Some(item) = dictionary.item(id) {
            return Err(format!("item {} `{}` has a retired id: an id is never given again", item.dict_id, item.name));
        }
        if dictionary.legacy_parts(id).is_some() {
            return Err(format!("legacy weapon form {id} conflicts with a retired id"));
        }
    }
    for retired in copies {
        let target = dictionary.legacy_parts(retired.plain).map_or(retired.plain, |(base, _)| base);
        if dictionary.item(target).is_none() || copy_of(retired.plain).is_some() {
            return Err(format!("copy {}: its plain item {} is no item", retired.copy, retired.plain));
        }
        if let Some(look) = retired.look
            && !dictionary.own_camouflages.hosts(look).any(|host| host == retired.plain)
        {
            return Err(format!(
                "copy {}: its look {look} is not item {}'s own camouflage",
                retired.copy, retired.plain
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_is_found_by_its_id_and_becomes_its_plain_item() {
        assert_eq!(copy_of(335).map(|retired| retired.plain), Some(308));
        assert_eq!(current(2242), 80);
        assert_eq!(current(80), 80);
        assert_eq!(copy_of(2412), None);
    }

    /// The test data is the stock dictionary less the copies, as the content makes the players'.
    #[test]
    fn data_that_gives_an_item_a_retired_id_is_refused() {
        let dictionary = Dictionary::shared();
        let kiparis = [copy(332, 88, None)];
        assert_eq!(check_in(&kiparis, &[], dictionary), Ok(()));
        let why = check_in(&kiparis, &[88], dictionary).unwrap_err();
        assert_eq!(why, "item 88 `kiparis` has a retired id: an id is never given again");
        let why = check_in(&[copy(332, 9999, None)], &[], dictionary).unwrap_err();
        assert_eq!(why, "copy 332: its plain item 9999 is no item");
        let not_its_own = [copy(332, 88, Some(156))];
        let why = check_in(&not_its_own, &[], dictionary).unwrap_err();
        assert_eq!(why, "copy 332: its look 156 is not item 88's own camouflage");
        let unsorted = [copy(352, 351, None), copy(345, 325, None)];
        assert_eq!(check_in(&unsorted, &[], dictionary), Err("the table is not sorted".into()));
    }
}
