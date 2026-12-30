use super::*;

pub const I_ITEM_FACTORY: Panel = Panel {
    name: "survarium.interfaces.IItemFactory",
    base: "Object",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_PAPER_DOLL: Panel = Panel {
    name: "survarium.interfaces.IPaperDoll",
    base: "Object",
    interfaces: &["scaleform.clik.interfaces.IUIComponent"],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_PAPER_DOLL_SLOT: Panel = Panel {
    name: "survarium.interfaces.IPaperDollSlot",
    base: "Object",
    interfaces: &["scaleform.clik.interfaces.IListItemRenderer"],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_PLAYER_PROFILE: Panel = Panel {
    name: "survarium.interfaces.IPlayerProfile",
    base: "Object",
    interfaces: &["scaleform.clik.interfaces.IUIComponent"],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};
