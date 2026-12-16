#![forbid(unsafe_code)]
// The probe exercises a subset of the pinned renderer.
#![allow(dead_code)]
mod hud_draw;
mod hud_fit;
mod swf;
use hud_draw::scaled;
use hud_draw::{Canvas, Library, Sets};
use swf::{Bitmap, ColorTransform, Pixels};
fn save(c: &Canvas, path: &str) {
    std::fs::write(
        path,
        Bitmap {
            width: c.width as u16,
            height: c.height as u16,
            pixels: Pixels::Rgba(c.rgba8()),
        }
        .png(),
    )
    .unwrap();
}
fn main() {
    let bytes = std::fs::read(std::env::args_os().nth(1).expect("Pass the 0.21d lobby movie")).unwrap();
    let names = [
        "SrvInventoryItem",
        "PaperDollSlotQuick",
        "SrvCategoryTab",
        "LobbyMenu_EquipmentIcons",
    ];
    let m = swf::parse_some(&bytes, &names).unwrap();
    let [card, quick, category, gear] = names.map(|name| m.by_name(name).unwrap());
    for c in m.characters.values() {
        for id in m.references(c) {
            assert!(m.characters.contains_key(&id));
        }
    }
    let lib = Library::new(m);
    let [w, h] = lib.image_size(gear);
    println!("sheet {w} {h}");
    let rows = h as usize / 91;
    let color = ColorTransform::default();
    let mut c = Canvas::new(5 * 198, 154 * 3 + 84 + 94);
    let mut s = Sets::new();
    for key in [
        "price_back",
        "count_text",
        "D1",
        "state_icon",
        "manufacturer_icon",
        "hintModifiers",
        "equppedTextfield",
        "weaponIcon",
        "lock",
        "lock_mc",
        "textFieldLock",
        "textFieldLock2",
        "hintButton",
    ] {
        s.entry(key.into()).or_default().visible = Some(false);
    }
    for (row, (name, i, rank, tint)) in [
        ("Vest", 0, 1, [128, 192, 235]),
        ("Gloves", 3, 2, [155, 215, 146]),
        ("Jacket", 2, 4, [248, 188, 82]),
    ]
    .into_iter()
    .enumerate()
    {
        let title = s.entry("textField".into()).or_default();
        title.text = Some(name.into());
        title.text_color = Some(tint);
        title.align = Some(2);
        title.matrix = Some(scaled(1., 4., 6.));
        title.width = Some(170.);
        s.entry("modifierRank".into()).or_default().frame = Some(rank);
        let (x, y) = (171. * (i / rows) as f32, 91. * (i % rows) as f32);
        for (col, frame) in [9, 19, 29, 38, 9].into_iter().enumerate() {
            let left = 198. * col as f32;
            let top = 154. * row as f32;
            lib.draw(
                &mut c,
                card,
                frame,
                &scaled(1., left + 8., top + 10.),
                &color,
                &s,
            );
            lib.draw_part(
                &mut c,
                gear,
                [x, y, x + 171., y + 83.],
                &scaled(1., left + 13. - x, top + 39. - y),
                &color,
            );
        }
    }
    for col in 0..4 {
        let left = 198. * col as f32;
        let mut tab = Sets::new();
        tab.entry("textField".into()).or_default().text = Some("Equipment".into());
        tab.entry("icon".into()).or_default().frame = Some(if col == 3 { 7 } else { 1 });
        lib.draw(
            &mut c,
            category,
            [9, 19, 29, 69][col],
            &scaled(1., left + 51., 463.),
            &color,
            &tab,
        );
        let mut slot = Sets::new();
        for key in [
            "item_count_unlock",
            "manufacturer_icon",
            "txtCount",
            "keyBind",
        ] {
            slot.entry(key.into()).or_default().visible = Some(false);
        }
        slot.entry("pd_selected".into()).or_default().visible = Some(col == 3);
        let t = slot.entry("_artifact.type_textField".into()).or_default();
        t.text = Some("Artifact".into());
        t.text_color = Some([168, 220, 215]);
        t.width = Some(104.);
        t.align = Some(2);
        t.matrix = Some(scaled(1., 1., 29.));
        lib.draw(
            &mut c,
            quick,
            [19, 39, 59, 179][col],
            &scaled(1., left + 45., 549.),
            &color,
            &slot,
        );
    }
    for row in 0..3 {
        let mut states = Vec::new();
        for y in 10usize..138 {
            for x in 8usize..186 {
                let edge = (x - 8).min(185 - x).min(y - 10).min(137 - y);
                if edge > 1 {
                    continue;
                }
                let px = &mut c.pixels[(row * 154 + y) * c.width + 4 * 198 + x];
                let a = if edge == 0 { 0.92 } else { 0.28 };
                for (v, k) in px.iter_mut().zip([0.87, 0.61, 0.30, 1.0]) {
                    *v = *v * (1. - a) + k * a;
                }
            }
        }
        for col in 0..5 {
            let ink = (row * 154..(row + 1) * 154)
                .flat_map(|y| &c.pixels[y * c.width + col * 198..y * c.width + col * 198 + 198])
                .map(|pixel| pixel.map(|v| (v * 255.).round() as u8))
                .collect::<Vec<_>>();
            states.push(ink);
        }
        assert!(states[2] == states[3]);
        assert!(
            states
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                == 4
        );
        for yy in 12..136 {
            assert!(
                states[0][yy * 198 + 10..yy * 198 + 184]
                    == states[4][yy * 198 + 10..yy * 198 + 184]
            );
        }
        println!("row {row} passed, down == selected, edge preserves interior");
    }
    save(&c, "frames.png");
}
