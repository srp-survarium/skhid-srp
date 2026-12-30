//! What a change of a modification offers and what an upgrade adds. The
//! server draws both from a number that each item keeps and tells
//! (`docs/notes/lobby-prediction.md`, "Rerolls and pending changes"), so the
//! same draw here shows them before its answer.
use super::super::catalogue::tables::{ITEM_ROLLS, MODIFICATIONS, Modification};
use super::super::ids::{ModifierId, Silver};
use super::super::inventory::owned::Owned;
use super::super::item::{Modifier, ModifierKind, Property};
use super::super::workshop::action::Choice;
use super::super::workshop::message;

/// The server's `ItemRoll`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Seed(u32);

impl Seed {
    fn next(self) -> Self {
        Self(self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223))
    }

    /// Some of the pool by their weights, each of another kind while there
    /// is one. None of the pool may weigh nothing.
    fn draw(self, mut pool: Vec<&Modification>, count: usize) -> Vec<&Modification> {
        let mut state = Self(self.0 ^ 0xa511_e9b3);
        let mut drawn: Vec<&Modification> = Vec::new();
        while drawn.len() < count {
            let is_new = |row: &&Modification| drawn.iter().all(|other| other.kind != row.kind);
            let mut from: Vec<_> = pool.iter().copied().filter(is_new).collect();
            if from.is_empty() {
                from.clone_from(&pool);
            }
            state = state.next();
            let total: u32 = from.iter().map(|row| row.weight).sum();
            let Some(mut ticket) = state.0.checked_rem(total) else {
                break;
            };
            let won = from.into_iter().find(|row| {
                let won = ticket < row.weight;
                if !won {
                    ticket -= row.weight;
                }
                won
            });
            drawn.extend(won);
            pool.retain(|row| won.is_none_or(|won| won.id != row.id));
        }
        drawn
    }

    /// Of what may come on the item in place of a modification it has, or
    /// beside them all.
    fn offers(self, item: &Owned, replaced: Option<ModifierId>, count: usize) -> Vec<Modifier> {
        let mut rolls = ITEM_ROLLS.iter();
        let kinds = rolls.find(|row| row.item == item.entry.dict);
        let kinds = kinds.map_or(&[][..], |row| row.kinds);
        let stays = |row: &Modification| {
            let mut own = item.modifiers().iter();
            own.any(|own| own.id == row.id && is_changeable(own)) && Some(row.id) != replaced
        };
        let held: Vec<_> = MODIFICATIONS
            .iter()
            .filter(|row| stays(row))
            .map(|row| row.kind)
            .collect();
        let pool = MODIFICATIONS.iter().filter(|row| {
            row.weight > 0
                && Some(row.id) != replaced
                && kinds.contains(&row.kind)
                && !held.contains(&row.kind)
        });
        let drawn = self.draw(pool.collect(), count).into_iter();
        drawn.map(as_told).collect()
    }
}

fn as_told(row: &Modification) -> Modifier {
    Modifier {
        id: row.id,
        kind: ModifierKind::Modification,
        icon: row.icon,
        properties: vec![Property {
            id: row.property,
            value: row.value,
        }],
    }
}

fn is_changeable(modifier: &Modifier) -> bool {
    modifier.kind == ModifierKind::Modification
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Stage {
    /// Nothing is paid for. Any modification may be changed, any number of
    /// times.
    Ready,
    /// A change is paid for, and only the server knows what it offers. It
    /// tells it when the window opens.
    Rolling,
    /// One of up to three may be taken in place of `old`. The item is not
    /// upgraded meanwhile.
    Offered {
        old: ModifierId,
        offers: Vec<Modifier>,
    },
}

/// An item whose modifications can be changed.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Roll {
    seed: Seed,
    /// The silver a change costs.
    pub cost: Silver,
    pub stage: Stage,
    /// The one changed last, which the window opens on.
    pub last: Option<ModifierId>,
}

impl Roll {
    /// The server's word. The offers come after it, or came before.
    pub fn told(row: message::Roll, before: Option<Self>) -> Self {
        let (stage, last) = match before {
            Some(before) => (before.stage, before.last),
            None => (Stage::Ready, None),
        };
        Self {
            seed: Seed(row.seed),
            cost: row.cost,
            stage: match (row.paid, stage) {
                (false, _) => Stage::Ready,
                (true, Stage::Ready) => Stage::Rolling,
                (true, stage) => stage,
            },
            last,
        }
    }

    /// A modification of the item is to be another. `false` when that cannot
    /// be asked.
    pub fn change(&mut self, item: &Owned, old: ModifierId) -> bool {
        let mut own = item.modifiers().iter();
        let has_it = own.any(|own| own.id == old && is_changeable(own));
        if self.stage != Stage::Ready || !has_it {
            return false;
        }
        let offers = self.seed.offers(item, Some(old), 3);
        self.seed = self.seed.next();
        self.last = Some(old);
        self.stage = if offers.is_empty() {
            Stage::Rolling
        } else {
            Stage::Offered { old, offers }
        };
        true
    }

    /// One of the offers takes the old one's place, or none does.
    pub fn choose(&mut self, item: &mut Owned, choice: Choice) {
        let Stage::Offered { old, offers } = std::mem::replace(&mut self.stage, Stage::Ready)
        else {
            return;
        };
        // To keep the old one is the choice past the three.
        let Some(new) = offers.into_iter().nth(choice as usize) else {
            return;
        };
        self.last = Some(new.id);
        let mut own = item.modifiers_mut().into_iter().flatten();
        if let Some(own) = own.find(|own| own.id == old) {
            *own = new;
        }
    }

    /// The modification an upgrade adds. `None` when the lobby cannot say.
    pub fn upgrade(&mut self, item: &mut Owned) -> Option<ModifierId> {
        if self.stage != Stage::Ready {
            return None;
        }
        let new = self.seed.offers(item, None, 1).pop()?;
        let id = new.id;
        item.modifiers_mut()?.push(new);
        self.seed = self.seed.next();
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::catalogue::tables::RollKindId;
    use super::super::super::ids::PropertyId;
    use super::*;

    /// `checkUpgradeReroll` of `scripts/modification-card`: item 91 of a
    /// session, right after its upgrade, and the server's three offers.
    #[test]
    fn the_draw_is_the_servers() {
        let row = |(id, kind, weight)| Modification {
            id: ModifierId(id),
            kind: RollKindId(kind),
            weight,
            icon: 0,
            property: PropertyId(6),
            value: 1.,
        };
        let rows = [
            (1001, 13, 10_000),
            (1003, 13, 8000),
            (1004, 13, 6400),
            (1022, 14, 10_000),
            (1023, 14, 8000),
            (1024, 14, 6400),
            (1062, 18, 10_000),
            (1063, 18, 8000),
            (1064, 18, 6400),
        ]
        .map(row);
        let drawn = |without: &[u32], count| -> Vec<_> {
            let pool = rows.iter().filter(|row| !without.contains(&row.id.0));
            let drawn = Seed(0x82f2_c5b2).draw(pool.collect(), count);
            drawn.into_iter().map(|row| row.id.0).collect()
        };
        assert_eq!(drawn(&[1001], 3), [1024, 1062, 1003]);
        // With one kind left, two of its three are offered.
        let others = [1001, 1022, 1023, 1024, 1062, 1063, 1064];
        let mut left = drawn(&others, 3);
        left.sort_unstable();
        assert_eq!(left, [1003, 1004]);
        assert!(drawn(&rows.map(|row| row.id.0), 1).is_empty());
    }
}
