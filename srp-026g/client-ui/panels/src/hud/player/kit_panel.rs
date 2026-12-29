//! The equipment is known on hover. The match can answer later with
//! pockets and artefacts. Keep the weapon, ammunition and clothing
//! controls intact when only that last row changes.

use super::*;
use std::num::NonZeroU16;
use ui_model::kit::{
    Action, Artefact, Contents, Event, Gear, Index, POSITIONS, Position, Selection,
};
use ui_model::slots::Slot;

pub const KIT_PANEL: Panel = Panel {
    name: Controller::KIT,
    base: "Sprite",
    interfaces: &[],
    shared: &[Field("WIDTH", Kind::Number), Field("HEIGHT", Kind::Number)],
    instance: &[
        Field("call", Kind::Reference),
        Field("_items", Kind::Reference),
        Field("_format", Kind::Reference),
        Field("_embed", Kind::Boolean),
        Read("_pockets", pockets),
        Read("_containers", containers),
        Method("show", show),
        Method("hide", hide),
        Method("preview", preview),
    ],
    start: Some(init_shared),
    create: Some(build),
};

pub(crate) const WIDTH: f64 = 632.;
pub(crate) const HEIGHT: f64 = 252.;
const PAD: f64 = 10.;
const GAP: f64 = 4.;
const ROW: f64 = 48.;
const GUN_HEIGHT: f64 = 76.;
const ICON: f64 = 150.;
const AMMO_Y: f64 = PAD + GUN_HEIGHT + GAP;
const CLOTHES_Y: f64 = AMMO_Y + ROW + GAP;
const QUICK_Y: f64 = CLOTHES_Y + ROW + GAP;
const TEXT: u32 = 0xd8d8d8;
const DIM: u32 = 0x7c7c7c;
const GOLD: u32 = 0xf2c230;
const CLOTHES: [(Slot, Name); 7] = [
    (Slot::Head, "pd_head"),
    (Slot::Mask, "pd_mask"),
    (Slot::Body, "pd_torso"),
    (Slot::Back, "pd_back"),
    (Slot::Arms, "pd_hands"),
    (Slot::Legs, "pd_legs"),
    (Slot::Foot, "pd_foot"),
];

fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    u.set(this, "WIDTH", Number(WIDTH))?;
    u.set(this, "HEIGHT", Number(HEIGHT))?;
    Ok(Undefined)
}

fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    u.set(this, "call", u.get(u.class("ExternalInterface")?, "call")?)?;
    u.base_init(this, "Sprite", &[])?;
    u.set(this, "_items", Value::arg(args, 0))?;
    let container = u.class("survarium.data.IconContainer")?;
    for (name, width, height, symbol) in [
        ("weapons", 128., 62., "KitWeaponIcons"),
        ("equipment", 86., 42., "KitEquipmentIcons"),
        ("consumables", 86., 42., "KitItemIcons"),
    ] {
        let sheet = u.construct(u.class(symbol)?, &[])?;
        u.construct(
            container,
            &[
                u.text(name),
                Number(width),
                Number(height),
                sheet,
                Flag(true),
                Number(0.),
                Number(0.),
                Number(0.),
                Flag(false),
            ],
        )?;
    }
    let source = u.get(u.construct(u.class("DefaultLabel3")?, &[])?, "textField")?;
    u.set(this, "_embed", u.get(source, "embedFonts")?)?;
    u.set(this, "_format", u.get(source, "defaultTextFormat")?)?;
    for key in ["mouseEnabled", "mouseChildren", "visible"] {
        u.set(this, key, Flag(false))?;
    }
    Ok(Undefined)
}

fn count(u: &dyn Ui, v: Value) -> usize {
    usize::try_from(u.int(v)).unwrap_or_default()
}

fn pockets(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    Ok(match u.controller(this)?.kit(Event::Inspect)? {
        Action::Inspect(c) => Number(c.pockets() as f64),
        _ => Undefined,
    })
}

fn containers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    Ok(match u.controller(this)?.kit(Event::Inspect)? {
        Action::Inspect(c) => Number(c.containers() as f64),
        _ => Undefined,
    })
}

fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let index = Index::parse(u.int(Value::arg(args, 0))).ok_or(Fault::Argument)?;
    let kit = Value::arg(args, 1);
    let contents = Contents::new(
        count(u, u.get(kit, "item_slots")?),
        count(u, u.get(kit, "artifact_slots")?),
    );
    let panel = PanelView::new(u, this)?;
    let slots = panel.equipment(u.get(kit, "items")?)?;
    panel.clear_from(0)?;
    for (slot, cell, label) in fixed_cells() {
        let item = slots[slot as usize].map(Value::Object);
        if Slot::WEAPONS.contains(&slot) {
            panel.weapon(cell, item)?;
        } else {
            panel.slot(cell, label, item, false)?;
        }
    }
    let gear = Gear {
        occupied: slots.map(|item| item.is_some()),
        pockets: Slot::POCKETS.map(|slot| slots[slot as usize]),
        first_quick: count(u, u.get(this, "numChildren")?),
    };
    panel.apply(Event::Show(Selection {
        index,
        gear,
        contents,
    }))
}

fn hide(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    u.controller(this)?.kit(Event::Hide)?;
    u.set(this, "visible", Flag(false))?;
    Ok(Undefined)
}

// The game passes six padded dictionary ids directly. A panel call
// can also pass a shorter list.
pub(in crate::hud) fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let [index, pockets, containers, owned, ids @ ..] = args else {
        return Err(Fault::Argument);
    };
    let Some(index) = Index::parse(u.int(*index)) else {
        return Ok(Undefined);
    };
    let ids = ids
        .iter()
        .take(POSITIONS)
        .filter_map(|&id| NonZeroU16::new(u.int(id).try_into().ok()?));
    let contents = Contents::new(count(u, *pockets), count(u, *containers))
        .with_artefacts(count(u, *owned), ids);
    PanelView::new(u, this)?.apply(Event::Answer(index, contents))
}

fn preview(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let [fields @ .., list] = args else {
        return Err(Fault::Argument);
    };
    if fields.len() != 4 {
        return Err(Fault::Argument);
    }
    let mut values = fields.to_vec();
    values.extend(u.elements(*list)?);
    answer(u, this, &values)
}

#[derive(Clone, Copy)]
struct Cell {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl Cell {
    fn at(row: f64, h: f64, count: usize, i: usize) -> Self {
        let w = (WIDTH - 2. * PAD - (count - 1) as f64 * GAP) / count as f64;
        Self {
            x: PAD + i as f64 * (w + GAP),
            y: row,
            w,
            h,
        }
    }
}

fn fixed_cells() -> impl Iterator<Item = (Slot, Cell, Option<Name>)> {
    let weapons = Slot::WEAPONS.into_iter().enumerate().map(|(i, slot)| {
        (
            slot,
            Cell::at(PAD, GUN_HEIGHT, Slot::WEAPONS.len(), i),
            None,
        )
    });
    let ammo = Slot::AMMO
        .into_iter()
        .enumerate()
        .map(|(i, slot)| (slot, Cell::at(AMMO_Y, ROW, Slot::AMMO.len(), i), None));
    let clothes = CLOTHES
        .into_iter()
        .enumerate()
        .map(|(i, (slot, key))| (slot, Cell::at(CLOTHES_Y, ROW, CLOTHES.len(), i), Some(key)));
    weapons.chain(ammo).chain(clothes)
}

type Slots = [Option<Id>; Slot::BINDINGS.len()];

struct PanelView<'a> {
    u: &'a dyn Ui,
    panel: Value,
    factory: Value,
}

impl<'a> PanelView<'a> {
    fn new(u: &'a dyn Ui, panel: Value) -> Reply<Self> {
        Ok(Self {
            u,
            panel,
            factory: u.get(panel, "_items")?,
        })
    }

    fn apply(&self, event: Event) -> Reply {
        let u = self.u;
        match u.controller(self.panel)?.kit(event)? {
            Action::Ask(selection) => {
                self.draw_row(selection)?;
                u.set(self.panel, "visible", Flag(true))?;
                u.send(
                    self.panel,
                    "call",
                    &[
                        u.text("srp_kit_preview"),
                        u.text(selection.index.argument()),
                    ],
                )?;
            }
            Action::UpdateQuickRow(selection) => {
                self.clear_from(selection.gear.first_quick)?;
                self.draw_row(selection)?;
            }
            _ => {}
        }
        Ok(Undefined)
    }

    fn clear_from(&self, first: usize) -> Reply<()> {
        let u = self.u;
        // Remove backwards to avoid moving the entire child list per row.
        for i in (first..count(u, u.get(self.panel, "numChildren")?)).rev() {
            u.send(self.panel, "removeChildAt", &[Number(i as f64)])?;
        }
        Ok(())
    }

    fn equipment(&self, items: Value) -> Reply<Slots> {
        let u = self.u;
        let mut worn = [None; Slot::BINDINGS.len()];
        let mut covered = [None; Slot::BINDINGS.len()];
        if items.missing() {
            return Ok(worn);
        }
        for row in u.elements(items)? {
            u.iteration()?;
            let Some(slot) = Slot::from_index(u.int(u.get(row, "slotId")?)) else {
                continue;
            };
            let item = u.send(self.factory, "createItemData", &[row])?;
            u.set(item, "enabled", Flag(true))?;
            if !u.truth(u.get(item, "isStack")?) || u.number(u.get(item, "value")?) > 0. {
                worn[slot as usize] = item.id();
            }
            let additional = u.get(item, "additionalSlots")?;
            if !additional.missing() {
                for entry in u.elements(additional)? {
                    if let Some(other) = Slot::from_index(u.int(entry)) {
                        covered[other as usize] = item.id();
                    }
                }
            }
        }
        // Real items take precedence over a suit covering the same slot,
        // irrespective of the order the game sent them in.
        for (out, part) in worn.iter_mut().zip(covered) {
            if let (None, Some(id)) = (*out, part) {
                let copy = u.send(Object(id), "clone", &[])?;
                u.set(copy, "enabled", Flag(false))?;
                *out = copy.id();
            }
        }
        Ok(worn)
    }

    fn draw_row(&self, selection: Selection) -> Reply<()> {
        let u = self.u;
        let graphics = u.get(self.panel, "graphics")?;
        u.send(graphics, "clear", &[])?;
        frame(
            u,
            graphics,
            Cell {
                x: 0.,
                y: 0.,
                w: WIDTH,
                h: HEIGHT,
            },
            Frame::Panel,
        )?;
        for (slot, cell, _) in fixed_cells() {
            let style = if selection.gear.occupied[slot as usize] {
                Frame::Item
            } else {
                Frame::Empty
            };
            frame(u, graphics, cell, style)?;
        }
        for (i, position) in selection.positions().enumerate() {
            let cell = Cell::at(QUICK_Y, ROW, POSITIONS, i);
            let (item, name, courier) = match position {
                Position::Pocket(item) => (item.map(Object), "filter_items", false),
                Position::Container(None) => (None, "pd_artifact", false),
                Position::Container(Some(artefact)) => {
                    let (id, courier) = match artefact {
                        Artefact::Own(id) => (id, false),
                        Artefact::Courier(id) => (id, true),
                    };
                    let row = u.record(&[("dictId", Number(f64::from(id.get())))]);
                    let item = u.send(self.factory, "createItemData", &[row])?;
                    u.set(item, "enabled", Flag(true))?;
                    (Some(item), "pd_artifact", courier)
                }
            };
            let style = if courier {
                Frame::Courier
            } else if item.is_some() {
                Frame::Item
            } else {
                Frame::Empty
            };
            frame(u, graphics, cell, style)?;
            self.slot(cell, Some(name), item, courier)?;
        }
        Ok(())
    }

    fn translated(&self, key: Name) -> Reply {
        let u = self.u;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "getName",
            &[u.text(key)],
        )
    }

    fn weapon(&self, cell: Cell, item: Option<Value>) -> Reply<()> {
        let Some(item) = item else {
            return self.label(cell, self.translated("pd_weapon")?, 14, DIM, "center");
        };
        self.icon(
            Cell {
                x: cell.x + 4.,
                w: ICON,
                ..cell
            },
            item,
            Some(ICON),
        )?;
        let area = Cell {
            x: cell.x + ICON + 8.,
            w: cell.w - ICON - 12.,
            ..cell
        };
        self.label(area, self.u.get(item, "name")?, 15, TEXT, "center")
    }

    fn slot(&self, cell: Cell, key: Option<Name>, item: Option<Value>, courier: bool) -> Reply<()> {
        let u = self.u;
        let Some(item) = item else {
            if let Some(key) = key {
                self.label(cell, self.translated(key)?, 12, DIM, "center")?;
            }
            return Ok(());
        };
        let icon = if courier {
            Cell {
                h: cell.h - 10.,
                ..cell
            }
        } else {
            cell
        };
        self.icon(icon, item, None)?;
        if u.truth(u.get(item, "isStack")?) && u.int(u.get(item, "category")?) != 12 {
            let text = u.plus(u.text("x"), u.get(item, "value")?);
            self.label(
                Cell {
                    y: cell.y + ROW - 20.,
                    w: cell.w - 2.,
                    h: 20.,
                    ..cell
                },
                text,
                13,
                TEXT,
                "right",
            )?;
        }
        if courier {
            self.label(
                Cell {
                    y: cell.y + ROW - 16.5,
                    h: 17.,
                    ..cell
                },
                self.translated("st_srp_hud_courier")?,
                11,
                GOLD,
                "center",
            )?;
        }
        Ok(())
    }

    fn icon(&self, cell: Cell, item: Value, width: Option<f64>) -> Reply<()> {
        let u = self.u;
        let icon = u.path(item, &["icon", "bitmap"])?;
        if let Some(width) = width {
            let scale = Number(width / u.number(u.get(icon, "width")?));
            u.set(icon, "scaleX", scale)?;
            u.set(icon, "scaleY", scale)?;
        }
        let x = cell.x + (cell.w - u.number(u.get(icon, "width")?)) / 2.;
        let y = cell.y + (cell.h - u.number(u.get(icon, "height")?)) / 2.;
        u.set(icon, "x", Number(x))?;
        u.set(icon, "y", Number(y))?;
        u.set(
            icon,
            "alpha",
            Number(if u.truth(u.get(item, "enabled")?) {
                1.
            } else {
                0.35
            }),
        )?;
        u.send(self.panel, "addChild", &[icon])?;
        Ok(())
    }

    fn label(&self, cell: Cell, text: Value, size: u8, color: u32, align: Name) -> Reply<()> {
        let u = self.u;
        let field = u.construct(u.class("TextField")?, &[])?;
        u.set(field, "embedFonts", u.get(self.panel, "_embed")?)?;
        u.set(field, "selectable", Flag(false))?;
        u.set(field, "multiline", Flag(true))?;
        u.set(field, "wordWrap", Flag(true))?;
        u.set(field, "width", Number(cell.w))?;
        let format = u.get(self.panel, "_format")?;
        u.set(format, "color", Number(color.into()))?;
        u.set(format, "align", u.text(align))?;
        for next in (8..=size).rev() {
            u.set(format, "size", Number(next.into()))?;
            u.set(field, "defaultTextFormat", format)?;
            if next == size {
                u.set(field, "text", text)?;
            }
            u.send(field, "setTextFormat", &[format])?;
            // The final space of a wrapped line counts in the advance.
            // A legal word boundary alone does not guarantee a fit.
            if u.number(u.get(field, "textHeight")?) <= cell.h - 2.
                && u.number(u.get(field, "textWidth")?) <= cell.w - 2.
                && whole_words(u, field)?
            {
                break;
            }
        }
        let height = u.number(u.get(field, "textHeight")?) + 5.;
        u.set(field, "height", Number(height))?;
        u.set(field, "x", Number(cell.x))?;
        u.set(field, "y", Number(cell.y + (cell.h - height) / 2.))?;
        u.send(self.panel, "addChild", &[field])?;
        Ok(())
    }
}

fn whole_words(u: &dyn Ui, field: Value) -> Reply<bool> {
    let lines = count(u, u.get(field, "numLines")?);
    if lines < 2 {
        return Ok(true);
    }
    let text = u.label(u.get(field, "text")?);
    let mut units = text.encode_utf16().enumerate();
    for line in 1..lines {
        let offset = count(u, u.send(field, "getLineOffset", &[Number(line as f64)])?);
        if !matches!(units.find(|(i, _)| i + 1 == offset), Some((_, 32 | 45))) {
            return Ok(false);
        }
    }
    Ok(true)
}

enum Frame {
    Panel,
    Empty,
    Item,
    Courier,
}

fn frame(u: &dyn Ui, g: Value, rect: Cell, style: Frame) -> Reply<()> {
    let (weight, stroke, opacity, fill, alpha): (f64, u32, f64, u32, f64) = match style {
        Frame::Panel => (1., 0x5e5e5e, 0.8, 0x0c0c0e, 0.88),
        Frame::Empty => (1., 0x333333, 1., 0, 0.35),
        Frame::Item => (1., 0x6a6a6a, 1., 0x26282a, 0.7),
        Frame::Courier => (2., GOLD, 1., 0x26282a, 0.7),
    };
    u.send(
        g,
        "lineStyle",
        &[
            Number(weight),
            Number(stroke.into()),
            Number(opacity),
            Flag(true),
        ],
    )?;
    u.send(g, "beginFill", &[Number(fill.into()), Number(alpha)])?;
    u.send(
        g,
        "drawRect",
        &[
            Number(rect.x),
            Number(rect.y),
            Number(rect.w),
            Number(rect.h),
        ],
    )?;
    u.send(g, "endFill", &[])?;
    Ok(())
}
