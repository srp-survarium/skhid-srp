//! An icon of each of the lobby's sheets beside the converted panels': from
//! the game's calls through the item dictionary to the cell on the screen.
#![forbid(unsafe_code)]
#[allow(dead_code, reason = "the module of every test here")]
mod support;

use skhid_ui::{Callbacks, Movie, PanelIcon, Stage, Value, Viewport};

struct Silent;

impl Callbacks for Silent {
    fn call(&self, _: &str, _: &[Value]) -> Value {
        Value::Undefined
    }
}

fn object<const N: usize>(members: [(&str, Value); N]) -> Value {
    Value::Object(members.map(|(name, value)| (name.to_owned(), value)).into())
}

/// An item of a category as 0x286410 writes it, with more than its kind's
/// own members: neither side reads the others.
fn item(dict: u32, category: u32, stack: bool, [row, column]: [u32; 2], bonuses: &[u32]) -> Value {
    let property = |id: u32| object([("prop_id", id.into()), ("prop_value", "1".into())]);
    let bonus = |&icon: &u32| {
        object([
            ("icon", icon.into()),
            ("name", "Bonus".into()),
            ("props", Value::List(vec![property(12)])),
        ])
    };
    object([
        ("dictId", dict.into()),
        ("name", format!("Item {dict}").into()),
        ("descr", "".into()),
        ("icon_row", row.into()),
        ("icon_column", column.into()),
        ("category", category.into()),
        ("level", 10u32.into()),
        ("match_making_level", 10u32.into()),
        ("cost", 500u32.into()),
        ("weight", 0.5.into()),
        ("is_stack", stack.into()),
        ("rarity_level", 0u32.into()),
        ("item_properties", Value::List(vec![property(15)])),
        (
            "modifiers",
            Value::List(bonuses.iter().map(bonus).collect()),
        ),
        ("camo_available", false.into()),
        ("decal_available", 0.into()),
        ("additional_slots", Value::List(vec![])),
        ("double_handed", true.into()),
        ("fills_whole_pocket", false.into()),
        ("voucher_type", 1u32.into()),
    ])
}

/// Two camouflages, the second made for the rifle. The scope's cell is the
/// stock ones', and the boots' second bonus is past the sheet's last.
fn calls() -> Vec<(&'static str, Vec<Value>)> {
    let items = vec![
        item(3, 8, false, [10, 2], &[]),
        item(24, 7, false, [4, 2], &[11, 91]),
        item(65, 10, true, [10, 1], &[]),
        item(69, 22, false, [0, 0], &[]),
        item(153, 27, true, [2, 1], &[]),
        item(154, 25, false, [3, 4], &[]),
        item(155, 25, false, [5, 39], &[]),
        item(221, 26, false, [3, 6], &[]),
    ];
    let own = object([
        ("first_item_dict_id", 3u32.into()),
        ("second_item_dict_id", 155u32.into()),
    ]);
    let bundle = object([
        ("bundle_id", 1u32.into()),
        ("bundle_name", "Bundle".into()),
        ("bundle_descr", "".into()),
        ("cost", 900u32.into()),
        ("currency_type", 0u32.into()),
        ("icon_row", 3u32.into()),
        ("icon_column", 1u32.into()),
        ("bundle_properties", Value::List(vec![])),
        ("bundle_items", Value::List(vec![])),
    ]);
    let seller = object([("faction_id", 3u32.into()), ("name", "Renaissance".into())]);
    vec![
        ("root._itemDescriptor.setItemsDictionary", items),
        ("root.set_items_compatibility", vec![own]),
        ("root.setup_bundle_data", vec![bundle]),
        ("root.shop_list.fillSellers", vec![seller]),
    ]
}

/// The panels' own icons, a place each in the order the screen lays them:
/// an item's in the lists and in the workshop, its bonuses', then the
/// bundle's and the seller's two.
fn of_the_panels() -> Vec<PanelIcon> {
    let kept = |dict: u32| PanelIcon::Kept(format!("root.shop_list._itemsDict.{dict}.icon"));
    // The workshop draws the same but for camouflages. A second look at the
    // one a row keeps would move it, so these are cut again: the number of a
    // cell counts down the columns.
    let again = |sheet, rows: u32, [row, column]: [u32; 2]| {
        PanelIcon::Sheet(sheet, (column - 1) * rows + row - 1)
    };
    let nothing = || PanelIcon::Sheet("consumables", u32::MAX);
    vec![
        kept(3),
        again("weapons", 22, [10, 2]),
        kept(24),
        again("equipment", 22, [4, 2]),
        PanelIcon::Sheet("modifiers", 11),
        PanelIcon::Sheet("modifiers", 91),
        kept(65),
        again("consumables", 22, [10, 1]),
        kept(69),
        nothing(),
        kept(153),
        again("vouchers", 6, [2, 1]),
        kept(154),
        again("camo_big", 15, [3, 4]),
        kept(155),
        again("camo_big", 15, [5, 39]),
        kept(221),
        again("decals", 5, [3, 6]),
        PanelIcon::Kept("root.inventory_list._bundleItems.0.icon".into()),
        PanelIcon::Sheet("factionItemIcons", 3),
        PanelIcon::Sheet("factionIconsBig", 3 * 3 + 2),
    ]
}

#[test]
fn an_icon_of_each_sheet_is_the_panels() {
    let bytes = &support::live_movies(&[Movie::LobbyMenu])[&Movie::LobbyMenu];
    let size = Viewport::new(1920, 1080).unwrap();
    let mut panels = Stage::open(Movie::LobbyMenu, bytes, size, Silent).unwrap();
    let mut screen = Stage::open_in_work(Movie::LobbyMenu, bytes, size, Silent).unwrap();
    for (call, rows) in calls() {
        for stage in [&mut panels, &mut screen] {
            stage.invoke(call, vec![Value::List(rows.clone())]).unwrap();
        }
    }
    for dict in [3u32, 24, 65, 69, 153, 154, 155, 221] {
        panels
            .invoke("root.shop_list.createItem", vec![dict.into()])
            .unwrap();
    }
    let place = |n: usize| [n % 10 * 180, n / 10 * 150];
    let icons = of_the_panels();
    let placed: Vec<_> = icons
        .into_iter()
        .enumerate()
        .map(|(n, icon)| (icon, place(n).map(|side| side as f64)))
        .collect();
    panels.show_icons(&placed).unwrap();
    let (old, new) = (panels.render().unwrap(), screen.render().unwrap());
    support::shot("lobby-icons-panels", &old);
    support::shot("lobby-icons-screen", &new);

    let pixels = |frame: &skhid_ui::Frame, [x, y]: [usize; 2]| -> Vec<u8> {
        let row = |line: usize| {
            let start = (line * 1920 + x) * 4;
            start..start + 180 * 4
        };
        let lines = (y..y + 150).map(row);
        lines
            .flat_map(|range| frame.rgba()[range].to_vec())
            .collect()
    };
    for (n, (icon, _)) in placed.iter().enumerate() {
        let (old, new) = (pixels(&old, place(n)), pixels(&new, place(n)));
        assert!(old == new, "place {n}, {icon:?}");
        // Places 5, 8 and 9 are the bonus past the sheet and the scope.
        let drawn = new.iter().any(|&byte| byte != 0);
        assert_eq!(drawn, ![5, 8, 9].contains(&n), "place {n}, {icon:?}");
    }
    assert!(old.rgba() == new.rgba(), "outside the places");
    assert_eq!(skhid_ui::unhandled_errors(), 0);
}
