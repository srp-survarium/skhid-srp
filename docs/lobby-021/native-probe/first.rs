#![forbid(unsafe_code)]
// The probe exercises a subset of the pinned renderer.
#![allow(dead_code)]
mod hud_draw;
mod hud_fit;
mod swf;
use hud_draw::{Canvas, Library, Sets};
use std::collections::BTreeSet;
use swf::{Bitmap, Character, ColorTransform, Matrix, Pixels};
fn main() {
    for (i, p) in std::env::args_os().skip(1).enumerate() {
        let bytes = std::fs::read(p).unwrap();
        let names: &[&str] = if i < 2 {
            &[
                "SrvInventoryItem",
                "PaperDollSlotQuick",
                "SrvCategoryTab",
                "SrvInventoryList",
                "SrvCharWindow",
                "SrvInventoryReskin",
                "InventoryItemHint",
            ]
        } else {
            &["SrvSettingsWndow"]
        };
        for &name in names {
            let m = match swf::parse_some(&bytes, &[name]) {
                Ok(m) => m,
                Err(x) => {
                    println!("{i} {name} ERROR {x}");
                    continue;
                }
            };
            let Some(id) = m.by_name(name) else {
                continue;
            };
            let missing = m
                .characters
                .values()
                .flat_map(|ch| m.references(ch))
                .filter(|n| !m.characters.contains_key(n))
                .collect::<BTreeSet<_>>();
            let labels = if let Some(Character::Sprite(t)) = m.characters.get(&id) {
                format!("{} {:?}", t.frame_count, t.labels)
            } else {
                String::new()
            };
            print!(
                "{i} {name} {id} {} defs missing {missing:?} frames {labels} ",
                m.characters.len()
            );
            let lib = Library::new(m);
            let sets = Sets::new();
            let Some([l, t, r, b]) = lib.bounds(id, 0, &Matrix::default(), &sets) else {
                println!("no bounds");
                continue;
            };
            let (w, h) = (
                (r.ceil() - l.floor()) as usize + 12,
                (b.ceil() - t.floor()) as usize + 12,
            );
            print!("{w}x{h} ");
            if w > 2048 || h > 2048 {
                println!("oversize");
                continue;
            }
            let mut c = Canvas::new(w, h);
            lib.draw(
                &mut c,
                id,
                0,
                &hud_draw::scaled(1.0, 6. - l.floor(), 6. - t.floor()),
                &ColorTransform::default(),
                &sets,
            );
            println!("{} ink", c.pixels.iter().filter(|p| p[3] > 0.01).count());
            std::fs::write(
                format!("{i}-{name}.png"),
                Bitmap {
                    width: w as u16,
                    height: h as u16,
                    pixels: Pixels::Rgba(c.rgba8()),
                }
                .png(),
            )
            .unwrap();
        }
    }
}
