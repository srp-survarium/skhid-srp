use super::*;

pub const I_AMMO_CONTROLL: Panel = Panel {
    name: "survarium.interfaces.IAmmoControll",
    base: "Object",
    interfaces: &["IEventDispatcher"],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_AMMO_SHARE: Panel = Panel {
    name: "survarium.interfaces.IAmmoShare",
    base: "Object",
    interfaces: &["scaleform.clik.interfaces.IUIComponent"],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_FRIENDS_LIST: Panel = Panel {
    name: "survarium.interfaces.IFriendsList",
    base: "Object",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_INVENTORY_ITEM_FACTORY: Panel = Panel {
    name: "survarium.interfaces.IInventoryItemFactory",
    base: "Object",
    interfaces: &["survarium.interfaces.IItemFactory"],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_INVENTORY_ITEM_RENDERER: Panel = Panel {
    name: "survarium.interfaces.IInventoryItemRenderer",
    base: "Object",
    interfaces: &["scaleform.clik.interfaces.IUIComponent"],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_LOCAL_PAPER_DOLL: Panel = Panel {
    name: "survarium.interfaces.ILocalPaperDoll",
    base: "Object",
    interfaces: &["survarium.interfaces.IPaperDoll"],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_LOCAL_PLAYER_PROFILE: Panel = Panel {
    name: "survarium.interfaces.ILocalPlayerProfile",
    base: "Object",
    interfaces: &["survarium.interfaces.IPlayerProfile"],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_SKILL_RENDERER: Panel = Panel {
    name: "survarium.interfaces.ISkillRenderer",
    base: "Object",
    interfaces: &["scaleform.clik.interfaces.IUIComponent"],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_SUB_SYSTEM: Panel = Panel {
    name: "survarium.interfaces.ISubSystem",
    base: "Object",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};
