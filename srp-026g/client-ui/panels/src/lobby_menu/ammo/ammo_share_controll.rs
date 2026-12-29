//! The kit, inventory and weight callbacks can arrive in either order.
//! Join them on the next layout pass, keeping source order for the drawer.
use super::super::{Slot, controls::inventory_list};
use std::collections::BTreeMap;
use ui_model::{Member::*, Value::*, *};

pub const AMMO_SHARE_CONTROLL: Panel = Panel {
    name: "survarium.ammo.AmmoShareControll",
    base: "Sprite",
    interfaces: &["survarium.interfaces.IAmmoControll"],
    shared: &[],
    instance: &[
        Field("inventory", Kind::Reference),
        Field("kit", Kind::Reference),
        Field("pockets", Kind::Int),
        Field("pending", Kind::Reference),
        Method("registerInventory", register_inventory),
        Method("openSlots", open_slots),
        Method("reflow", reflow),
        Method("update", update),
        Method("updatePaperDollData", update_kit),
        Method("reloadRows", reload),
        Method("refreshCounts", recount),
    ],
    start: None,
    create: None,
};

fn register_inventory(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let source = Value::arg(args, 0);
    let old = u.get(this, "inventory")?;
    if source == old {
        return Ok(Undefined);
    }
    let change = [u.text("change"), u.get(this, "update")?];
    if !old.missing() {
        u.send(old, "removeEventListener", &change)?;
    }
    u.set(this, "inventory", source)?;
    if !source.missing() {
        u.send(source, "addEventListener", &change)?;
    }
    schedule(u, this, Refresh::Rows)?;
    Ok(Undefined)
}

fn open_slots(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let count = u
        .int(Value::arg(args, 0))
        .clamp(0, Slot::POCKETS.len() as i32);
    u.set(this, "pockets", Number(f64::from(count)))?;
    Ok(Undefined)
}

fn reflow(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let default = u.get(
        u.class("survarium.constants.AmmoView")?,
        "USE_PAPERDOLL_SELECTION",
    )?;
    let selection = match args.get(2) {
        Some(&index) if index != default => index,
        _ => u.path(this, &["parent", "selectedIndex"])?,
    };
    let drawer = u.send(u.class("survarium.ammo.AmmoShareLite")?, "getInstance", &[])?;
    u.set(drawer, "activeIndex", selection)?;
    u.send(drawer, "reflowElements", &[])
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Refresh {
    Rows,
    Counts,
}

// The queued listener is the pending operation. An inventory notification
// cannot downgrade a kit replacement that still needs new rows.
fn schedule(u: &dyn Ui, this: Value, change: Refresh) -> Reply<()> {
    let pending = u.get(this, "pending")?;
    let listener = u.get(
        this,
        match change {
            Refresh::Counts => "refreshCounts",
            Refresh::Rows => "reloadRows",
        },
    )?;
    if !pending.missing() {
        if change == Refresh::Counts || pending == listener {
            return Ok(());
        }
        u.send(this, "removeEventListener", &[u.text("render"), pending])?;
    }
    u.set(this, "pending", listener)?;
    u.send(this, "addEventListener", &[u.text("render"), listener])?;
    let stage = u.get(this, "stage")?;
    if !stage.missing() {
        u.send(stage, "invalidate", &[])?;
    }
    Ok(())
}

fn update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let event = Value::arg(args, 0);
    let inventory = !event.missing() && u.get(event, "target")? == u.get(this, "inventory")?;
    schedule(
        u,
        this,
        if inventory {
            Refresh::Counts
        } else {
            Refresh::Rows
        },
    )?;
    Ok(u.text("false"))
}

fn update_kit(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    // The provider can also contain rounds with no slot in this kit.
    // Publishing the new list once drops every position from the old kit.
    let mut positions = [Null; Slot::BINDINGS.len()];
    for item in u.elements(Value::arg(args, 0))? {
        let Some(slot) = Slot::from_index(u.int(u.get(item, "slotId")?)) else {
            continue;
        };
        u.set(item, "index", slot.index())?;
        positions[slot as usize] = item;
    }
    u.set(this, "kit", u.list(&positions))?;
    schedule(u, this, Refresh::Rows)?;
    Ok(Undefined)
}

fn reload(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    refresh(u, this, Refresh::Rows)
}
fn recount(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    refresh(u, this, Refresh::Counts)
}

struct Kit([Value; Slot::BINDINGS.len()]);

impl Kit {
    fn get(&self, slot: Slot) -> Option<Value> {
        let value = self.0[slot as usize];
        (!value.missing()).then_some(value)
    }

    fn weapons(&self, u: &dyn Ui) -> Reply<[Option<Value>; 2]> {
        let mut ids = [None; 2];
        for (out, slot) in ids.iter_mut().zip(Slot::WEAPONS) {
            if let Some(weapon) = self.get(slot) {
                let id = u.get(weapon, "dictId")?;
                *out = u.truth(id).then_some(id);
            }
        }
        Ok(ids)
    }

    fn pockets(&self, u: &dyn Ui) -> Reply {
        let mut items = Vec::new();
        for slot in Slot::POCKETS {
            if let Some(item) = self.get(slot)
                && u.truth(u.get(item, "itemId")?)
            {
                items.push(item);
            }
        }
        Ok(u.list(&items))
    }

    // Both weapons draw from the same eight positions. Count each stack
    // once, using ItemData's normalized units and rounds per clip.
    fn ammunition(&self, u: &dyn Ui) -> Reply<Stacks> {
        let mut stacks = Stacks::default();
        for slot in Slot::AMMO {
            let Some(item) = self.get(slot) else { continue };
            let id = u.int(u.get(item, "itemId")?) as u32;
            if id == 0 {
                continue;
            }
            let amount = u.get(item, "value")?;
            stacks.equipped.entry(id).or_insert((slot, amount));
            let clip = u.number(u.get(item, "clipSize")?);
            let weight = u.number(u.get(item, "weight")?);
            let units = u.number(amount);
            if clip > 0. && weight.is_finite() && units.is_finite() {
                stacks.weight += units / clip * weight;
            }
        }
        Ok(stacks)
    }
}

#[derive(Default)]
struct Stacks {
    equipped: BTreeMap<u32, (Slot, Value)>,
    weight: f64,
}

fn refresh(u: &dyn Ui, this: Value, change: Refresh) -> Reply {
    let listener = u.get(this, "pending")?;
    u.send(this, "removeEventListener", &[u.text("render"), listener])?;
    u.set(this, "pending", Null)?;
    let parent = u.get(this, "parent")?;
    let data = u.get(this, "kit")?;
    if parent.missing() || data.missing() {
        return Ok(Undefined);
    }
    let profile = u.get(parent, "parent")?;
    if profile.missing() {
        return Ok(Undefined);
    }
    let drawer = u.send(profile, "get_ammo_share", &[])?;
    if drawer.missing() {
        return Ok(Undefined);
    }
    let kit = Kit(u.elements(data)?.try_into().map_err(|_| Fault::Argument)?);
    let factory = u.class("survarium.item.ItemFactory")?;
    let weapons = kit.weapons(u)?;
    let shared = match weapons {
        [Some(first), Some(second)] => u.send(factory, "isSame", &[first, second])?,
        _ => Flag(false),
    };
    let source = u.get(this, "inventory")?;
    let stacks = kit.ammunition(u)?;
    let rounds = if source.missing() {
        u.list(&[])
    } else {
        let items = inventory_list::ammunition(u, source)?;
        matching_rounds(u, factory, weapons, &stacks, items)?
    };
    let player = u.class("survarium.controls.PlayerInfo")?;
    let remaining = u.number(u.get(player, "maxWeight")?) - u.number(u.get(player, "curWeight")?);
    u.set(drawer, "aviableWeight", Number(remaining + stacks.weight))?;
    for field in ["ammoBags", "pocketSize"] {
        u.set(drawer, field, u.get(player, field)?)?;
    }
    u.send(drawer, "setShared", &[shared])?;
    u.send(drawer, "setSlots", &[u.get(this, "pockets")?])?;
    u.send(
        drawer,
        "setData",
        &[
            rounds,
            kit.pockets(u)?,
            Flag(true),
            Flag(change == Refresh::Counts),
        ],
    )?;
    u.send(drawer, "setProfileId", &[u.get(profile, "profileId")?])?;
    let event = u.construct(u.class("Event")?, &[u.text("change"), Flag(true)])?;
    u.send(this, "dispatchEvent", &[event])?;
    Ok(Undefined)
}

fn matching_rounds(
    u: &dyn Ui,
    factory: Value,
    weapons: [Option<Value>; 2],
    stacks: &Stacks,
    inventory: Vec<Value>,
) -> Reply {
    let mut rows = Vec::new();
    let mut seen = BTreeMap::new();
    for item in inventory {
        u.iteration()?;
        let dict_id = u.get(item, "dictId")?;
        let key = u.int(dict_id);
        if let Some(&row) = seen.get(&key) {
            if u.truth(u.get(item, "canBuy")?) {
                u.set(row, "canBuy", Flag(true))?;
            }
            continue;
        }
        for (weapon_index, weapon) in weapons.iter().enumerate() {
            if let Some(weapon) = weapon
                && u.truth(u.send(factory, "getPair", &[dict_id, *weapon])?)
            {
                let id = u.int(u.get(item, "itemId")?) as u32;
                let row = round(u, item, weapon_index, stacks.equipped.get(&id).copied())?;
                rows.push(row);
                seen.insert(key, row);
                break;
            }
        }
    }
    Ok(u.list(&rows))
}

fn round(u: &dyn Ui, item: Value, weapon_index: usize, equipped: Option<(Slot, Value)>) -> Reply {
    let row = u.construct(u.class("survarium.data.ItemData")?, &[])?;
    for key in [
        "name",
        "dictId",
        "category",
        "itemId",
        "isStack",
        "value",
        "itemDescription",
        "properties",
        "weight",
        "cost",
        "lockText",
        "unlockLevelLabel",
        "canBuy",
        "itemLevel",
    ] {
        u.set(row, key, u.get(item, key)?)?;
    }
    let clip = u.get(item, "clipSize")?;
    u.set(
        row,
        "clipSize",
        if u.truth(clip) { clip } else { Number(1.) },
    )?;
    let bag = u.get(item, "clipsInBag")?;
    let size = u.get(item, "quickSlotItemSize")?;
    let units = if u.truth(bag) {
        bag
    } else if u.truth(size) {
        u.send(
            u.class("survarium.controls.PlayerInfo")?,
            "pocketUnits",
            &[u.get(item, "category")?, size],
        )?
    } else {
        Number(1.)
    };
    u.set(row, "clipsInBag", units)?;
    let (slot, count) = equipped.map_or((Number(0.), Number(0.)), |(s, n)| (s.index(), n));
    u.set(row, "slotId", slot)?;
    u.set(row, "slotTarget", slot)?;
    u.set(row, "count", count)?;
    u.set(row, "weaponTarget", Number((weapon_index + 1) as f64))?;
    let icon = u.get(item, "icon")?;
    let icon = if icon.missing() {
        u.construct(u.class("survarium.core.Icon")?, &[])?
    } else {
        u.send(icon, "clone", &[])?
    };
    u.set(row, "icon", icon)?;
    u.set(row, "dragIcon", icon)?;
    Ok(row)
}
