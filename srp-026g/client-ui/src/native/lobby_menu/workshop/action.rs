use super::super::action::Call;
use super::super::action::Few;
use super::super::ids::{DictId, ItemId, ModifierId};
use super::super::inventory::message::Side;
use super::super::ranking::ROLLS;
use super::message::Build;
use crate::Value;

/// A slot of the workshop: two decals, the sight's or the camouflage's by
/// the item, then muzzle, grip, second sight and the parts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Slot(u8);

impl Slot {
    pub fn new(index: u8) -> Option<Self> {
        (index < 14).then_some(Self(index))
    }
}

/// A sight's mark, by the numbers of its lists.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Mark {
    pub pattern: u32,
    pub size: u32,
    pub colour: u32,
    pub brightness: u32,
}

/// Of three offers one, or the modification as it was.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Choice {
    First,
    Second,
    Third,
    Keep,
}

/// Whose build the sandbox shows: with the account's own gun its
/// camouflage and modifications.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Preview {
    pub build: Build,
    pub own: Option<ItemId>,
}

/// No id the movie made up for a thing just bought may be in any of these.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    Open(ItemId),
    Close(ItemId),
    Fit {
        host: ItemId,
        item: ItemId,
        slot: Slot,
    },
    Remove {
        host: ItemId,
        item: ItemId,
    },
    EditDecal {
        host: ItemId,
        decal: ItemId,
    },
    CancelDecalEdit {
        host: ItemId,
        decal: ItemId,
    },
    /// Turns a second sight to the other side of its weapon.
    PlaceSight {
        host: ItemId,
        sight: ItemId,
        side: Side,
    },
    /// What the player may fit next to the open weapon.
    Near {
        weapon: ItemId,
        modules: Few<(ItemId, Slot), 0, 256>,
    },
    /// The modification window opened.
    OpenChange(ItemId),
    Change {
        item: ItemId,
        old: ModifierId,
    },
    Choose {
        item: ItemId,
        old: ModifierId,
        choice: Choice,
    },
    /// The donor is used up.
    Upgrade {
        item: ItemId,
        donor: ItemId,
        /// The result was drawn from the known roll already.
        shown: bool,
    },
    /// Asked again after a mark's `Reset`.
    AskRolls,
    /// The marks of the weapon on the bench.
    BenchReticles {
        gun: DictId,
        scope: Option<ItemId>,
        second: Option<ItemId>,
    },
    Inspect(ItemId),
    /// A sight on sale.
    InspectOffer {
        dict: DictId,
        mark: Mark,
    },
    /// While dragged, `None` when it ends where it began.
    InspectBrightness {
        item: ItemId,
        level: Option<u32>,
    },
    SaveReticle {
        item: ItemId,
        mark: Mark,
    },
    ResetInspection,
    EndInspection,
    Preview(Preview),
    EndPreview,
    /// Where the desk's gun stands, in thousandths of the width.
    DeskView(u32),
    DeskPreview(Build),
    DeskTake(Build),
    CloseDesk,
}

fn dict(dict: Option<DictId>) -> u32 {
    dict.map_or(0, DictId::get)
}

/// The seven numbers of a build before its round.
fn build(build: &Build) -> [u32; 7] {
    [
        build.gun.get(),
        dict(build.scope),
        dict(build.muzzle),
        dict(build.grip),
        dict(build.second_sight),
        match build.second_sight {
            None => 0,
            Some(_) => build.side.code(),
        },
        build.parts,
    ]
}

impl Mark {
    fn numbers(self) -> [u32; 4] {
        [self.pattern, self.size, self.colour, self.brightness]
    }
}

/// The game takes a modification by its id when this bit is set, else by
/// its row in the window.
const BY_ID: u32 = 1 << 31;

impl Action {
    pub fn call(&self) -> Call {
        let numbers =
            |name, numbers: &[u32]| Call::new(name, numbers.iter().copied().map(Value::from));
        let id = |item: &ItemId| item.0.get();
        let some = |item: &Option<ItemId>| item.map_or(0, |item| item.0.get());
        match self {
            Self::Open(item) => numbers("start_item_upgrade", &[id(item)]),
            Self::Close(item) => numbers("exit_item_upgrade", &[id(item)]),
            Self::Fit { host, item, slot } => numbers(
                "relocate_upgrade_item",
                &[id(host), id(item), slot.0.into()],
            ),
            Self::Remove { host, item } => numbers("drop_upgrade_item", &[id(host), id(item)]),
            Self::EditDecal { host, decal } => numbers("start_decal_edit", &[id(host), id(decal)]),
            Self::CancelDecalEdit { host, decal } => {
                numbers("cancel_decal_edit", &[id(host), id(decal)])
            }
            Self::PlaceSight { host, sight, side } => {
                numbers("srp_set_upgrade_value", &[id(host), id(sight), side.code()])
            }
            Self::Near { weapon, modules } => {
                let mut args = vec![id(weapon)];
                for (item, slot) in modules.as_slice() {
                    args.extend([id(item), slot.0.into()]);
                }
                numbers("srp_near_modules", &args)
            }
            Self::OpenChange(item) => numbers("item_reroll_opened", &[id(item)]),
            Self::Change { item, old } => {
                numbers("reroll_item_modifier", &[id(item), BY_ID | old.0, 0])
            }
            Self::Choose { item, old, choice } => numbers(
                "modifier_choosed",
                &[id(item), BY_ID | old.0, *choice as u32],
            ),
            Self::Upgrade { item, donor, shown } => {
                numbers("craft_item", &[id(item), id(donor), 0, u32::from(*shown)])
            }
            Self::AskRolls => Call::ask(ROLLS),
            Self::BenchReticles { gun, scope, second } => numbers(
                "srp_bench_reticles",
                &[gun.get(), some(scope), some(second)],
            ),
            Self::Inspect(item) => numbers("srp_inspect_reticle", &[id(item)]),
            Self::InspectOffer { dict, mark } => {
                let [pattern, size, colour, brightness] = mark.numbers();
                numbers(
                    "srp_inspect_offer",
                    &[dict.get(), pattern, size, colour, brightness],
                )
            }
            Self::InspectBrightness { item, level } => match level {
                None => numbers("srp_inspect_brightness", &[id(item)]),
                Some(level) => numbers("srp_inspect_brightness", &[id(item), *level]),
            },
            Self::SaveReticle { item, mark } => {
                let [pattern, size, colour, brightness] = mark.numbers();
                numbers(
                    "srp_set_reticle",
                    &[id(item), pattern, size, colour, brightness],
                )
            }
            Self::ResetInspection => Call::bare("srp_inspect_reset"),
            Self::EndInspection => Call::bare("srp_end_inspection"),
            Self::Preview(preview) => {
                let mut args = build(&preview.build).to_vec();
                args.push(some(&preview.own));
                numbers("srp_range_preview", &args)
            }
            Self::EndPreview => Call::bare("srp_range_preview_exit"),
            Self::DeskView(centre) => numbers("srp_desk_view", &[*centre]),
            Self::DeskPreview(shown) | Self::DeskTake(shown) => {
                let mut args = build(shown).to_vec();
                args.push(dict(shown.round));
                numbers(
                    match self {
                        Self::DeskTake(_) => "srp_desk_pick",
                        _ => "srp_desk_preview",
                    },
                    &args,
                )
            }
            Self::CloseDesk => Call::bare("srp_desk_close"),
        }
    }
}
