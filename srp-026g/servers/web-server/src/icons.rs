//! The wiki's icons, from the game's lobby (`lobby_menu.swf`): each item's,
//! each modification's (`ui_desc.icon`), each item group's (the shop's
//! filter buttons), each quest's (`ui.icon`, the quest list's) and each
//! faction's (the quest window's faction tab), each skills tree's (the skills window's tab), and each map's picture as the
//! rooms draw it (its configs' loading screen, whose picture the lobby's table
//! `LoadingPictures.tsv` names: the rooms and the site read the one table), each mode's loading-screen icon, and the
//! wiki index's tile pictures the other sets have too small, and each cell of
//! the camouflage and decal atlases an item names, and each weapon's own camouflage drawn on its
//! weapon (`render_paints.py`, from the paint's content: kept as they are by the release's
//! build). Built per release with the calculator
//! (`srp-026g/scripts/damage-calc/build_site.py`, through
//! `srp-026g/scripts/wiki/build_icons.py`) into `../wiki/icons/`; every file
//! is part of the binary, `../wiki/icons/files.rs` lists them. The
//! modification, group and quest icons are white glyphs on transparent, for
//! the page to tint (CSS masks); a faction's emblem and a mode's icon are in
//! their colours.

use sha2::Digest as _;
use std::collections::HashMap;
use std::sync::OnceLock;

/// The icon sets, each a folder of `../wiki/icons/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IconSet {
    /// By the item's `items_dict` name.
    Item,
    /// By the modification's `ui_desc.icon`.
    Modifier,
    /// By `items_dict`'s `item_category`.
    Group,
    /// By the quest's `ui.icon`.
    Quest,
    /// By the faction's id.
    Faction,
    /// By the skills tree (a skill id's hundreds): the skills window's tab emblem, which a set's
    /// skill points show (`set-skill-points.md`).
    Tree,
    /// By the map's level and weather, `<level>_<weather>`: the rooms'
    /// picture of it.
    Map,
    /// By the loading screen's mode icon frame (`ui.icon` + 1), or
    /// `twist-<lobby mode>` for a free-for-all's twist: `SrvGameModeIcons`.
    Mode,
    /// By the wiki index's section, a tile's picture where the sets above
    /// have none big enough for a tile; `<section>@2x` its copy for screens
    /// of twice the density.
    Tile,
    /// By the cell of the camouflage atlas a camouflage's config names
    /// (`ui_desc.icon`), `<row>_<column>` from 1: items that share a cell share it.
    Camouflage,
    /// By the cell of the decal atlas, as [`Self::Camouflage`].
    Decal,
    /// By a weapon's own camouflage's `items_dict` name: the weapon in that paint, drawn as the
    /// site's weapon pictures (`srp-026g/scripts/wiki/render_paints.py`, not the lobby's).
    Paint,
}

impl IconSet {
    fn folder(self) -> &'static str {
        match self {
            Self::Item => "items",
            Self::Modifier => "mods",
            Self::Group => "groups",
            Self::Quest => "quests",
            Self::Faction => "factions",
            Self::Tree => "trees",
            Self::Map => "maps",
            Self::Mode => "modes",
            Self::Tile => "tiles",
            Self::Camouflage => "camos",
            Self::Decal => "decals",
            Self::Paint => "paints",
        }
    }
}

/// Where the files are served.
const PREFIX: &str = "/wiki/icons/";

macro_rules! files {
    ($($path:literal => $content_type:literal,)*) => {
        &[$((
            $path,
            $content_type,
            // Relative to files.rs, which is included.
            include_bytes!(concat!("../icons/", $path)) as &[u8],
        ),)*]
    };
}

/// The icons: path under [`PREFIX`], content type, bytes.
const FILES: &[(&str, &str, &[u8])] = include!("../wiki/icons/files.rs");

/// Each icon's address with its version, by its path under [`PREFIX`].
fn urls() -> &'static HashMap<&'static str, String> {
    static URLS: OnceLock<HashMap<&'static str, String>> = OnceLock::new();
    URLS.get_or_init(|| {
        FILES
            .iter()
            .map(|&(path, _, bytes)| {
                let version: String = sha2::Sha256::digest(bytes)[..6]
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect();
                (path, format!("{PREFIX}{path}?v={version}"))
            })
            .collect()
    })
}

/// The address of `key`'s icon in `set`, with its version (`?v=`), if the
/// build made one.
pub(crate) fn url(set: IconSet, key: &str) -> Option<String> {
    urls()
        .get(format!("{}/{key}.webp", set.folder()).as_str())
        .cloned()
}

/// The icon file at `path` (the target before any `?`): its content type
/// and bytes.
pub(crate) fn file(path: &str) -> Option<(&'static str, &'static [u8])> {
    let path = path.strip_prefix(PREFIX)?;
    FILES
        .iter()
        .find(|&&(at, _, _)| at == path)
        .map(|&(_, content_type, bytes)| (content_type, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use survarium::v026g::dictionary::Dictionary;
    use survarium::v026g::item_params;
    use survarium::v026g::modifications::{self, Modifications};

    /// The categories the wiki groups items by: the shop's equipment and
    /// weapon filters.
    const GROUPS: [u8; 13] = [1, 2, 3, 4, 5, 6, 7, 8, 13, 14, 15, 16, 17];

    #[test]
    fn every_item_that_takes_a_modification_has_an_icon() {
        let dictionary = Dictionary::shared();
        let mut missing = Vec::new();
        for item in &dictionary.items {
            let rolls =
                modifications::item_mods(item.dict_id).is_some_and(|mods| mods.modifications != 0);
            let built_in = item_params::item_params(item.dict_id)
                .is_some_and(|params| !params.default_modifications.is_empty());
            // a form of a part set is drawn as its gun (kits.rs)
            if (rolls || built_in)
                && GROUPS.contains(&item.category)
                && item.form_of.is_none()
                // the icons' build leaves out a gun the wiki does not show
                && crate::modifiers::in_game(item.dict_id)
                && url(IconSet::Item, &item.name).is_none()
            {
                missing.push(item.name.as_str());
            }
        }
        assert!(missing.is_empty(), "no icon: {missing:?}");
    }

    #[test]
    fn every_modification_and_group_has_an_icon() {
        for modification in &Modifications::shared().modifications {
            let icon = modification.shown.icon;
            assert!(
                url(IconSet::Modifier, &icon.to_string()).is_some(),
                "modification {} shows icon {icon}",
                modification.id
            );
        }
        for category in GROUPS {
            assert!(
                url(IconSet::Group, &category.to_string()).is_some(),
                "category {category}"
            );
        }
    }

    #[test]
    fn an_address_serves_its_file() {
        let address = url(IconSet::Group, "1").unwrap();
        let (path, version) = address.split_once("?v=").unwrap();
        assert_eq!(path, "/wiki/icons/groups/1.webp");
        assert_eq!(version.len(), 12);
        let (content_type, bytes) = file(path).unwrap();
        assert_eq!(content_type, "image/webp");
        assert!(bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP");
        assert!(url(IconSet::Item, "no_such_item").is_none());
        assert!(file("/wiki/icons/groups/0.webp").is_none());
        assert!(file("/wiki/icons/../icons.rs").is_none());
    }
}
