use super::*;

pub const I_DATA_PROVIDER: Panel = Panel {
    name: "scaleform.clik.interfaces.IDataProvider",
    base: "Object",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_DRAG_SLOT: Panel = Panel {
    name: "scaleform.clik.interfaces.IDragSlot",
    base: "Object",
    interfaces: &["scaleform.clik.interfaces.IUIComponent"],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_LIST_ITEM_RENDERER: Panel = Panel {
    name: "scaleform.clik.interfaces.IListItemRenderer",
    base: "Object",
    interfaces: &["scaleform.clik.interfaces.IUIComponent"],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_SCROLL_BAR: Panel = Panel {
    name: "scaleform.clik.interfaces.IScrollBar",
    base: "Object",
    interfaces: &["scaleform.clik.interfaces.IUIComponent"],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_TIP_RENDERER: Panel = Panel {
    name: "scaleform.clik.interfaces.ITipRenderer",
    base: "Object",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const I_TOOL_TIP: Panel = Panel {
    name: "scaleform.clik.interfaces.IToolTip",
    base: "Object",
    interfaces: &["scaleform.clik.interfaces.IUIComponent"],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const IUI_COMPONENT: Panel = Panel {
    name: "scaleform.clik.interfaces.IUIComponent",
    base: "Object",
    interfaces: &["IEventDispatcher"],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};
