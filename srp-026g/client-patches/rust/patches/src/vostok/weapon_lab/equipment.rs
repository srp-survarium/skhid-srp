//! The native armour vector is immutable. A spawn builds each pool's total from
//! it. Recompute that total on a switch, using the same vector and slot order.
//! No player, pool or item pointer survives the simulation hook.
use super::{Core, Thread, floats, raw, read};
use crate::vostok::{self, Context, Lock};
use weapon_lab::{
    Stat, Table, Version, WeaponId,
    gear::{PARTS, Sets},
};

#[derive(Clone, Copy)]
struct Kit {
    owner: u32,
    worn: [Option<(u32, WeaponId, f32)>; 7],
    original: [f32; 68],
    applied: Option<Version>,
    // A replacement table can omit a previous override. Only those fields
    // and the new table's fields need to be written on a switch.
    changed: [bool; 68],
    protection: Protection,
}

#[derive(Clone, Copy, Default)]
struct Protection {
    physical: [bool; PARTS.len()],
    anomaly: bool,
}

impl Protection {
    fn under(ids: &[u16], table: &Table) -> Self {
        let changed = |stat| {
            ids.iter()
                .filter_map(|&id| WeaponId::new(id))
                .any(|id| table.get(id, stat).is_some())
        };
        Self {
            physical: PARTS.map(|part| changed(Stat::physical(part))),
            anomaly: changed(Stat::Anomaly),
        }
    }

    fn including(self, other: Self) -> Self {
        let mut both = self;
        for (old, new) in both.physical.iter_mut().zip(other.physical) {
            *old |= new
        }
        both.anomaly |= other.anomaly;
        both
    }

    fn any(self) -> bool {
        self.anomaly || self.physical.contains(&true)
    }
}

type Kits = [[Option<Kit>; 3]; 20];
static KITS: Lock<Kits> = Lock::new([[None; 3]; 20]);

pub fn reset_equipment(thread: &Thread) {
    KITS.with(thread, |kits| {
        for row in kits {
            row.fill(None);
        }
    });
}

/// Spawn and deserialization rebuild the native protection totals. Reapply
/// even if this place chose the same kit under the same version.
pub fn armour_linked(ctx: &Context<'_>) {
    // SAFETY: this is the armour_linked hook, with its holder in EAX.
    let Some(player) = (unsafe { raw::site::srp_armour_linked::player(ctx) }) else {
        return;
    };
    // SAFETY: the live holder's place and current kit.
    let (place, kit) = unsafe { (*player.place(), *player.kit()) };
    KITS.with(ctx.thread(), |kits| {
        if let Some(Some(saved)) = kits
            .get_mut(usize::from(place))
            .and_then(|row| row.get_mut(usize::from(kit)))
        {
            saved.applied = None;
        }
    });
}

impl Core<'_> {
    pub fn equipment(&self, version: Version, table: &Table, sets: &Sets) {
        let roster = vostok::roster::Roster::of(self.thread, Some(self.core));
        KITS.with(self.thread, |kits| {
            for holder in roster.iter() {
                let player = holder.get();
                // SAFETY: the roster borrows this active player for this simulation step.
                let (place, choice, inventory) =
                    unsafe { (*player.place(), *player.kit(), player.inventory()) };
                let Some(slot) = kits
                    .get_mut(usize::from(place))
                    .and_then(|row| row.get_mut(usize::from(choice)))
                else {
                    continue;
                };
                let (Some(inventory), Some(block)) =
                    (inventory, vostok::medical::kit_modifiers(player))
                else {
                    continue;
                };
                if slot
                    .as_ref()
                    .is_some_and(|k| k.owner == block.address() && k.applied == Some(version))
                {
                    continue;
                }
                // SAFETY: the match inventory has 23 slots, of which 0..7 are
                // the profile armour slots. Only the armour vtable has the vector.
                let items: [_; 7] = core::array::from_fn(|i| unsafe {
                    let item = inventory.slots().at(i).item()?;
                    if read(item.vtable()) != raw::image::ARMOUR_VTABLE {
                        return None;
                    }
                    let id = WeaponId::new(read(item.entry()?.dict_id()))?;
                    Some((item, id))
                });
                let saved = match slot {
                    Some(k) if k.owner == block.address() => k,
                    _ => {
                        // SAFETY: the 68 floats before the container's node lists belong to this kit.
                        let original = unsafe { floats(block.lab_base()) };
                        slot.insert(Kit {
                            owner: block.address(),
                            worn: [None; 7],
                            original,
                            applied: None,
                            changed: [false; 68],
                            protection: Protection::default(),
                        })
                    }
                };
                let ids = items.map(|item| item.map_or(0, |(_, id)| id.get()));
                let mut values = saved.original;
                for set in sets.iter().filter(|set| set.worn(&ids)) {
                    set.apply(table, &mut values);
                }
                for (i, ((base, next), changed)) in saved
                    .original
                    .iter()
                    .zip(values)
                    .zip(&mut saved.changed)
                    .enumerate()
                {
                    let edited = base.to_bits() != next.to_bits();
                    if edited || *changed {
                        // SAFETY: i is below the current kit's 68 floats, between simulation steps.
                        unsafe { *block.lab_base().add(i) = next };
                    }
                    *changed = edited;
                }
                let next = Protection::under(&ids, table);
                let update = saved.protection.including(next);
                saved.protection = next;
                let mut totals = [None; PARTS.len()];
                for (baseline, item) in saved.worn.iter_mut().zip(items) {
                    let Some((item, id)) = item else { continue };
                    let weight = match *baseline {
                        Some((at, known, weight)) if at == item.address() && known == id => weight,
                        _ => {
                            // SAFETY: the worn inventory item's weight, before its first edit.
                            let weight = unsafe { read(item.weight()) };
                            *baseline = Some((item.address(), id, weight));
                            weight
                        }
                    };
                    let new = table.get(id, Stat::Weight).unwrap_or(weight);
                    // SAFETY: item is in this inventory. Its next weight update reads this float.
                    unsafe {
                        if read(item.weight()) != new {
                            *item.weight() = new;
                            *inventory.weight_dirty() = 1;
                        }
                    }
                    if update.any() {
                        // SAFETY: the armour vtable was checked and the model belongs to the active player.
                        unsafe { collect(player, item, id, table, &mut totals) };
                    }
                }
                for (part, physical) in totals.into_iter().zip(update.physical) {
                    if let Some((pool, sums)) = part {
                        // SAFETY: the same live model owns its per-hit-type nodes.
                        unsafe { apply_pool(pool, sums, physical, update.anomaly) };
                    }
                }
                saved.applied = Some(version);
            }
        });
    }
}

/// # Safety
/// The live player's model and the armour item in its inventory are borrowed for this tick.
unsafe fn collect(
    player: raw::Player,
    item: raw::Item,
    id: WeaponId,
    table: &Table,
    totals: &mut [Option<(raw::MedicalPool, [f32; 8])>; PARTS.len()],
) {
    // SAFETY: the armour's constructed vector and the active player's damage model.
    let (Some(first), Some(end), Some(model)) = (unsafe {
        (
            item.armour_begin(),
            item.armour_end(),
            player.damage_model(),
        )
    }) else {
        return;
    };
    let Some(count) = end.index_from(first).filter(|n| *n <= 21) else {
        return;
    };
    for i in 0..count {
        // SAFETY: this vector element is below the end. Its name is kept by its config.
        let row = unsafe { first.at(i) };
        // SAFETY: a live part's NUL-terminated name.
        let Some(name) = (unsafe { vostok::ui::c_string(row.name(), 64) }) else {
            continue;
        };
        let Some(index) = PARTS
            .iter()
            .position(|part| part.as_bytes() == name.to_bytes())
        else {
            continue;
        };
        let Some((part, total)) = PARTS.get(index).zip(totals.get_mut(index)) else {
            continue;
        };
        let key = name.as_ptr().cast::<u8>();
        // SAFETY: same lookup and model as armor::on_holder_assigned at 0x33F15C.
        let Some(pool) = (unsafe { raw::engine_find_pool(Some(model.pools()), &key) }) else {
            continue;
        };
        let (_, sums) = total.get_or_insert((pool, [0.0; 8]));
        // SAFETY: the row's eight consecutive native resistance floats start at +24h.
        let own: [f32; 8] = unsafe { floats(row.resistance()) };
        let physical = table.get(id, Stat::physical(part));
        let anomaly = table.get(id, Stat::Anomaly);
        for (kind, (sum, original)) in sums.iter_mut().zip(own).enumerate() {
            *sum += match kind {
                1 => original, // no armour config carries a blunt entry
                0 | 2 | 3 => physical.unwrap_or(original),
                _ => anomaly.unwrap_or(original),
            };
        }
    }
}

/// # Safety
/// The active model owns the pool and its eight resistance nodes, with no simultaneous readers.
unsafe fn apply_pool(pool: raw::MedicalPool, sums: [f32; 8], physical: bool, anomaly: bool) {
    // SAFETY: the live pool's resistance list head.
    let mut node = unsafe { pool.resistances() };
    for _ in 0..8 {
        let Some(n) = node else { break };
        // SAFETY: the list owns this node, its type, total and link.
        unsafe {
            let kind = read(n.kind()) as usize;
            if ((physical && matches!(kind, 0 | 2 | 3)) || (anomaly && kind >= 4))
                && let Some(&sum) = sums.get(kind)
            {
                *n.total() = sum;
            }
            node = n.next();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use weapon_lab::Entry;

    #[test]
    fn only_rebuild_worn_protection_that_changes_or_is_restored() {
        let item = WeaponId::new(4).unwrap();
        let mut edits = Table::EMPTY;
        edits
            .insert(Entry::new(item, Stat::Weight, 2.0).unwrap())
            .unwrap();
        assert!(!Protection::under(&[4], &edits).any());
        edits
            .insert(Entry::new(item, Stat::Back, 0.3).unwrap())
            .unwrap();
        assert!(!Protection::under(&[3], &edits).any());
        let worn = Protection::under(&[4], &edits);
        let reset = worn.including(Protection::under(&[4], &Table::EMPTY));
        assert!(!reset.anomaly);
        assert_eq!(reset.physical, PARTS.map(|p| p == "back"));
    }
}
